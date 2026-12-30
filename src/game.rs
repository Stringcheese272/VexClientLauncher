//! Installing and launching Minecraft: Mojang version files, Fabric, libraries, assets, arguments.

use crate::auth::Account;
use crate::config::{self, Config};
use crate::instances::Instance;
use crate::net::{self, Dl};
use crate::{java, modrinth, vex};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

pub async fn manifest() -> Result<Value> {
    let cache = config::dir("versions").join("version_manifest_v2.json");
    match net::get_json::<Value>(MANIFEST).await {
        Ok(v) => {
            let _ = config::write_json(&cache, &v);
            Ok(v)
        }
        Err(e) => config::read_json(&cache).ok_or(e),
    }
}

/// Release versions, newest first.
pub async fn releases() -> Result<Vec<String>> {
    let m = manifest().await?;
    Ok(m["versions"]
        .as_array()
        .map(|a| a.iter().filter(|v| v["type"] == "release").filter_map(|v| v["id"].as_str().map(String::from)).collect())
        .unwrap_or_default())
}

pub async fn fabric_loaders(mc: &str) -> Result<Vec<Value>> {
    crate::loaders::meta_loaders("fabric", mc).await
}

/// The Java version a Minecraft version runs on.
pub async fn java_major(mc: &str) -> Result<u32> {
    Ok(version_json(mc).await?["javaVersion"]["majorVersion"].as_u64().unwrap_or(21) as u32)
}

async fn version_json(mc: &str) -> Result<Value> {
    let path = config::dir("versions").join(mc).join(format!("{mc}.json"));
    if let Some(v) = config::read_json::<Value>(&path) {
        return Ok(v);
    }
    let m = manifest().await?;
    let entry = m["versions"]
        .as_array()
        .and_then(|a| a.iter().find(|v| v["id"] == mc))
        .ok_or_else(|| anyhow!("Mojang has no Minecraft {mc}"))?;
    let url = entry["url"].as_str().unwrap_or_default();
    let text = net::get_text(url).await?;
    if let Some(sha) = entry["sha1"].as_str() {
        if !net::sha1_hex(text.as_bytes()).eq_ignore_ascii_case(sha) {
            bail!("The Minecraft {mc} version file failed its checksum");
        }
    }
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, &text)?;
    Ok(serde_json::from_str(&text)?)
}

// ---------- rules ----------

fn rule_matches(rule: &Value, features: &HashMap<&str, bool>) -> bool {
    if let Some(os) = rule.get("os") {
        if let Some(name) = os["name"].as_str() {
            if name != "windows" {
                return false;
            }
        }
        if let Some(arch) = os["arch"].as_str() {
            if arch != "x86_64" && arch != "x64" {
                return false;
            }
        }
    }
    if let Some(f) = rule.get("features").and_then(|f| f.as_object()) {
        for (k, v) in f {
            if features.get(k.as_str()).copied().unwrap_or(false) != v.as_bool().unwrap_or(false) {
                return false;
            }
        }
    }
    true
}

fn allowed(rules: Option<&Value>, features: &HashMap<&str, bool>) -> bool {
    let Some(rules) = rules.and_then(|r| r.as_array()) else { return true };
    let mut ok = false;
    for rule in rules {
        if rule_matches(rule, features) {
            ok = rule["action"] == "allow";
        }
    }
    ok
}

// ---------- libraries ----------

struct Lib {
    key: String,
    path: PathBuf,
    dl: Option<Dl>,
    native: bool,
}

/// group:artifact:version[:classifier] -> relative maven path, plus the dedupe key (group:artifact:classifier).
fn maven(name: &str) -> Option<(String, String)> {
    let mut parts = name.split(':');
    let (group, artifact, version) = (parts.next()?, parts.next()?, parts.next()?);
    let classifier = parts.next();
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    let path = format!("{}/{artifact}/{version}/{file}", group.replace('.', "/"));
    Some((path, format!("{group}:{artifact}:{}", classifier.unwrap_or(""))))
}

fn collect_libs(version: &Value, fabric: Option<&Value>, features: &HashMap<&str, bool>) -> Vec<Lib> {
    let libdir = config::dir("libraries");
    let mut out: Vec<Lib> = Vec::new();
    for lib in version["libraries"].as_array().into_iter().flatten() {
        if !allowed(lib.get("rules"), features) {
            continue;
        }
        let name = lib["name"].as_str().unwrap_or_default();
        let Some((rel, key)) = maven(name) else { continue };
        let art = &lib["downloads"]["artifact"];
        let path = libdir.join(art["path"].as_str().unwrap_or(&rel));
        let dl = art["url"].as_str().filter(|u| !u.is_empty()).map(|url| Dl {
            url: url.to_string(),
            path: path.clone(),
            sha1: art["sha1"].as_str().map(String::from),
            size: art["size"].as_u64(),
        });
        let native = name.contains(":natives-windows") && !name.contains("arm64") && !name.contains("x86");
        out.push(Lib { key, path, dl, native });
        // Old-style natives (pre-1.19): a classifier jar next to the main one.
        if let Some(cls) = lib["natives"]["windows"].as_str() {
            let cls = cls.replace("${arch}", "64");
            let n = &lib["downloads"]["classifiers"][cls.as_str()];
            if let Some(url) = n["url"].as_str() {
                let path = libdir.join(n["path"].as_str().unwrap_or_default());
                out.push(Lib {
                    key: format!("{name}:{cls}"),
                    path: path.clone(),
                    dl: Some(Dl { url: url.into(), path, sha1: n["sha1"].as_str().map(String::from), size: n["size"].as_u64() }),
                    native: true,
                });
            }
        }
    }
    // The loader's libraries (Fabric, Quilt, Forge, NeoForge profile).
    if let Some(fabric) = fabric {
        for lib in fabric["libraries"].as_array().into_iter().flatten() {
            if !allowed(lib.get("rules"), features) {
                continue;
            }
            let name = lib["name"].as_str().unwrap_or_default();
            // Natives the loader brings (Legacy Fabric's own LWJGL 2): the Windows classifier jar,
            // replacing vanilla's natives for the same library.
            if let Some(cls) = lib["natives"]["windows"].as_str() {
                let cls = cls.replace("${arch}", "64");
                let Some((rel, _)) = maven(&format!("{name}:{cls}")) else { continue };
                let ga: String = name.split(':').take(2).collect::<Vec<_>>().join(":");
                out.retain(|l| !(l.native && l.key.starts_with(&format!("{ga}:"))));
                let base = lib["url"].as_str().unwrap_or("https://libraries.minecraft.net/");
                let path = libdir.join(&rel);
                let dl = Dl { url: format!("{}/{rel}", base.trim_end_matches('/')), path: path.clone(), sha1: None, size: None };
                out.push(Lib { key: format!("{name}:{cls}"), path, dl: Some(dl), native: true });
                continue;
            }
            let Some((rel, key)) = maven(name) else { continue };
            let art = &lib["downloads"]["artifact"];
            let (path, dl) = if art.is_object() {
                // Forge/NeoForge style. An empty url means the installer made the file itself.
                let path = libdir.join(art["path"].as_str().unwrap_or(&rel));
                let dl = art["url"].as_str().filter(|u| !u.is_empty()).map(|url| Dl {
                    url: url.to_string(),
                    path: path.clone(),
                    sha1: art["sha1"].as_str().map(String::from),
                    size: art["size"].as_u64(),
                });
                (path, dl)
            } else {
                // Fabric/Quilt style: a maven repository and the artifact's name.
                let base = lib["url"].as_str().unwrap_or("https://maven.fabricmc.net/");
                let path = libdir.join(&rel);
                let dl = Dl { url: format!("{}/{rel}", base.trim_end_matches('/')), path: path.clone(), sha1: lib["sha1"].as_str().map(String::from), size: lib["size"].as_u64() };
                (path, Some(dl))
            };
            // The loader's copy wins (e.g. a newer ASM): drop the vanilla one with the same key.
            out.retain(|l| l.key != key);
            out.push(Lib { key, path, dl, native: false });
        }
    }
    out
}

fn extract_natives(libs: &[Lib], dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for lib in libs.iter().filter(|l| l.native) {
        let Ok(file) = std::fs::File::open(&lib.path) else { continue };
        let mut zip = zip::ZipArchive::new(file)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().to_string();
            if !name.ends_with(".dll") || name.contains("..") {
                continue;
            }
            let file_name = Path::new(&name).file_name().unwrap().to_owned();
            let out = dir.join(file_name);
            if out.exists() {
                continue;
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            std::fs::write(out, bytes)?;
        }
    }
    Ok(())
}

// ---------- assets ----------

async fn asset_downloads(version: &Value) -> Result<(String, Vec<Dl>)> {
    let idx = &version["assetIndex"];
    let id = idx["id"].as_str().ok_or_else(|| anyhow!("no asset index"))?.to_string();
    let assets = config::dir("assets");
    let index_path = assets.join("indexes").join(format!("{id}.json"));
    net::download(&Dl {
        url: idx["url"].as_str().unwrap_or_default().into(),
        path: index_path.clone(),
        sha1: idx["sha1"].as_str().map(String::from),
        size: idx["size"].as_u64(),
    })
    .await?;
    let index: Value = config::read_json(&index_path).ok_or_else(|| anyhow!("unreadable asset index"))?;
    let mut dls = Vec::new();
    for obj in index["objects"].as_object().into_iter().flat_map(|o| o.values()) {
        let Some(hash) = obj["hash"].as_str() else { continue };
        let sub = &hash[..2];
        dls.push(Dl {
            url: format!("https://resources.download.minecraft.net/{sub}/{hash}"),
            path: assets.join("objects").join(sub).join(hash),
            sha1: Some(hash.into()),
            size: obj["size"].as_u64(),
        });
    }
    Ok((id, dls))
}

// ---------- launch ----------

pub struct Prepared {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub game_dir: PathBuf,
}

fn expand(arg: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = arg.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

fn push_args(list: &Value, features: &HashMap<&str, bool>, vars: &HashMap<&str, String>, out: &mut Vec<String>) {
    for a in list.as_array().into_iter().flatten() {
        if let Some(s) = a.as_str() {
            out.push(expand(s, vars));
        } else if allowed(a.get("rules"), features) {
            match &a["value"] {
                Value::String(s) => out.push(expand(s, vars)),
                Value::Array(v) => out.extend(v.iter().filter_map(|x| x.as_str()).map(|s| expand(s, vars))),
                _ => {}
            }
        }
    }
}

/// Downloads everything the instance needs and builds the java command line.
pub async fn prepare(cfg: &Config, inst: &Instance, account: &Account) -> Result<Prepared> {
    let mc = inst.mc_version.as_str();
    net::progress(&format!("Getting Minecraft {mc}"), 0, 1);
    let version = version_json(mc).await?;
    let fabric = if inst.loader != "vanilla" && !inst.loader.is_empty() {
        let support = crate::loaders::support().await;
        let lname = crate::loaders::name(&inst.loader);
        if support.known() && !support.supports(&inst.loader, mc) {
            bail!("{lname} doesn't support Minecraft {mc}. Pick another loader or version in the instance's settings.");
        }
        // Forge/NeoForge installers need the vanilla game files first.
        if matches!(inst.loader.as_str(), "forge" | "neoforge") {
            let client = &version["downloads"]["client"];
            net::download(&Dl {
                url: client["url"].as_str().unwrap_or_default().into(),
                path: config::dir("versions").join(mc).join(format!("{mc}.jar")),
                sha1: client["sha1"].as_str().map(String::from),
                size: client["size"].as_u64(),
            })
            .await?;
        }
        net::progress(&format!("Getting {lname}"), 0, 1);
        crate::loaders::profile(&inst.loader, mc, &inst.loader_version).await?
    } else {
        None
    };
    // Forge/NeoForge expect the game jar under their own version id (their arguments name it).
    let profile_id = fabric.as_ref().and_then(|f| f["id"].as_str()).map(String::from);
    let jar_id = match (&profile_id, inst.loader.as_str()) {
        (Some(id), "forge" | "neoforge") => id.clone(),
        _ => mc.to_string(),
    };

    let java = if !cfg.java_path.trim().is_empty() {
        PathBuf::from(cfg.java_path.trim())
    } else {
        let major = version["javaVersion"]["majorVersion"].as_u64().unwrap_or(21) as u32;
        java::ensure(major).await?
    };

    let width = if inst.width > 0 { inst.width } else { cfg.width };
    let height = if inst.height > 0 { inst.height } else { cfg.height };
    let mut features: HashMap<&str, bool> = HashMap::new();
    features.insert("has_custom_resolution", !cfg.fullscreen);

    // Files
    let libs = collect_libs(&version, fabric.as_ref(), &features);
    let client = &version["downloads"]["client"];
    let vanilla_jar = config::dir("versions").join(mc).join(format!("{mc}.jar"));
    let client_jar = config::dir("versions").join(&jar_id).join(format!("{jar_id}.jar"));
    let mut dls: Vec<Dl> = libs.iter().filter_map(|l| l.dl.clone()).collect();
    dls.push(Dl {
        url: client["url"].as_str().unwrap_or_default().into(),
        path: vanilla_jar.clone(),
        sha1: client["sha1"].as_str().map(String::from),
        size: client["size"].as_u64(),
    });
    // Mojang's launcher log config prints XML events; without it the game logs plain text, which the
    // launcher shows as-is in Game output (and still writes logs/latest.log).
    let log_arg: Option<String> = None;
    net::download_all("Downloading libraries", dls).await?;
    if client_jar != vanilla_jar && std::fs::metadata(&client_jar).map(|m| m.len()) .ok() != std::fs::metadata(&vanilla_jar).map(|m| m.len()).ok() {
        std::fs::create_dir_all(client_jar.parent().unwrap())?;
        std::fs::copy(&vanilla_jar, &client_jar)?;
    }
    let (asset_index, asset_dls) = asset_downloads(&version).await?;
    net::download_all("Downloading assets", asset_dls).await?;

    // A loader with its own natives (Legacy Fabric) gets its own folder, so they don't mix with vanilla's.
    let natives_id = if libs.iter().any(|l| l.native && l.key.contains("legacyfabric")) { profile_id.clone().unwrap_or_else(|| mc.to_string()) } else { mc.to_string() };
    let natives = config::dir("versions").join(&natives_id).join("natives");
    extract_natives(&libs, &natives)?;

    // Mods
    let game_dir = inst.game_dir();
    std::fs::create_dir_all(game_dir.join("mods"))?;
    // Old versions replaced while the game was running.
    crate::instances::apply_pending_removals(inst);
    if inst.vex {
        net::progress("Updating VexClient", 0, 1);
        vex::install(cfg, inst).await.context("installing VexClient")?;
        if matches!(inst.loader.as_str(), "fabric" | "quilt") {
            net::progress("Checking Fabric API", 0, 1);
            if let Err(e) = modrinth::ensure_fabric_api(inst).await {
                // Fine offline if it is already there; ensure_fabric_api only downloads when missing.
                return Err(e.context("installing Fabric API"));
            }
        }
    }
    // Instances made elsewhere (imported, modpacks) that carry the VexClient jar get it kept current too.
    else if crate::instances::vex_supports(&inst.mc_version, &inst.loader) && vex::has_jar(inst) {
        net::progress("Updating VexClient", 0, 1);
        if let Err(e) = vex::install(cfg, inst).await {
            eprintln!("couldn't update VexClient in {}: {e:#}", inst.id);
        }
    }

    // Arguments
    let mut cp: Vec<String> = libs.iter().map(|l| l.path.to_string_lossy().into_owned()).collect();
    cp.push(client_jar.to_string_lossy().into_owned());
    let classpath = cp.join(";");
    let tmp = config::dir("tmp");
    std::fs::create_dir_all(&tmp)?;

    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", account.name.clone()),
        ("version_name", profile_id.clone().filter(|_| jar_id != mc).unwrap_or_else(|| mc.to_string())),
        ("game_directory", game_dir.to_string_lossy().into_owned()),
        ("assets_root", config::dir("assets").to_string_lossy().into_owned()),
        ("assets_index_name", asset_index),
        ("auth_uuid", account.id.clone()),
        ("auth_access_token", if account.is_offline() { "0".into() } else { account.access_token.clone() }),
        ("clientid", String::new()),
        ("auth_xuid", account.xuid.clone()),
        ("user_type", if account.is_offline() { "legacy".into() } else { "msa".into() }),
        ("version_type", "VexClient".into()),
        ("resolution_width", width.to_string()),
        ("resolution_height", height.to_string()),
        ("natives_directory", natives.to_string_lossy().into_owned()),
        ("launcher_name", "VexClientLauncher".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", classpath),
        ("classpath_separator", ";".into()),
        ("library_directory", config::dir("libraries").to_string_lossy().into_owned()),
        ("user_properties", "{}".into()),
    ]);

    let memory = if inst.memory_mb > 0 { inst.memory_mb } else { cfg.memory_mb };
    let mut args = vec![format!("-Xmx{memory}m"), "-Xms512m".into()];
    // Short temp dir for Java's internal loopback sockets (long %TEMP% paths break them).
    args.push(format!("-Djdk.net.unixdomain.tmpdir={}", tmp.to_string_lossy()));
    if account.is_offline() {
        // VexClient checks this and never connects to the Vex servers (presence, roles, cosmetics).
        args.push("-Dvexclient.offline=true".into());
    }
    args.extend(cfg.jvm_args.split_whitespace().map(String::from));
    args.extend(inst.jvm_args.split_whitespace().map(String::from));
    if let Some(a) = log_arg {
        args.push(a);
    }
    if version["arguments"]["jvm"].is_array() {
        push_args(&version["arguments"]["jvm"], &features, &vars, &mut args);
    } else {
        // Minecraft before 1.13 lists no JVM arguments: these are what its launcher always added.
        args.push(expand("-Djava.library.path=${natives_directory}", &vars));
        args.push("-cp".into());
        args.push(expand("${classpath}", &vars));
    }
    if let Some(f) = &fabric {
        push_args(&f["arguments"]["jvm"], &features, &vars, &mut args);
    }
    let main_class = fabric
        .as_ref()
        .and_then(|f| f["mainClass"].as_str())
        .or_else(|| version["mainClass"].as_str())
        .ok_or_else(|| anyhow!("no main class"))?;
    args.push(main_class.to_string());
    push_args(&version["arguments"]["game"], &features, &vars, &mut args);
    // Minecraft before 1.13: one string of game arguments.
    if let Some(old) = version["minecraftArguments"].as_str() {
        args.extend(old.split_whitespace().map(|a| expand(a, &vars)));
        if !cfg.fullscreen {
            args.extend(["--width".into(), width.to_string(), "--height".into(), height.to_string()]);
        }
    }
    if let Some(f) = &fabric {
        push_args(&f["arguments"]["game"], &features, &vars, &mut args);
    }
    if cfg.fullscreen {
        args.push("--fullscreen".into());
    }
    Ok(Prepared { java, args, game_dir })
}

#[cfg(test)]
mod loader_launch_tests {
    use super::*;
    use std::io::BufRead;

    /// Installs and starts the game for each "loader:mc" in VEX_LOADER_CASES (default: one of each
    /// loader) in a separate launcher home, and passes when every one reaches its sound engine
    /// (the game is up and showing its menus). Run with:
    /// VEX_TEST_HOME=C:/gtmp/vexloadertest cargo test loader_launch -- --ignored --nocapture
    fn copy_dir(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                copy_dir(&e.path(), &dst.join(e.file_name()))?;
            } else {
                std::fs::copy(e.path(), dst.join(e.file_name()))?;
            }
        }
        Ok(())
    }

    #[test]
    #[ignore]
    fn every_loader_starts() {
        let home = std::env::var("VEX_TEST_HOME").unwrap_or_else(|_| "C:/gtmp/vexloadertest".into());
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("USERPROFILE", &home);
        let cases = std::env::var("VEX_LOADER_CASES").unwrap_or_else(|_| "vanilla:1.8.9,legacyfabric:1.8.9,fabric:1.21.5,quilt:1.21.11,neoforge:1.21.11,forge:1.21.11".into());
        let rt = tokio::runtime::Runtime::new().unwrap();
        let account = crate::auth::offline("LoaderTest").unwrap();
        let cfg = Config::default();
        let mut failed = Vec::new();
        for case in cases.split(',') {
            let (loader, mc) = case.split_once(':').unwrap();
            let name = format!("t-{loader}-{mc}");
            let inst = crate::instances::list().into_iter().find(|i| i.name == name).unwrap_or_else(|| crate::instances::create(&name, mc, loader, "", false).unwrap());
            let t0 = std::time::Instant::now();
            let prepared = match rt.block_on(prepare(&cfg, &inst, &account)) {
                Ok(p) => p,
                Err(e) => {
                    println!("{case}: PREPARE FAILED: {e:#}");
                    failed.push(case.to_string());
                    continue;
                }
            };
            println!("{case}: prepared in {:.0}s", t0.elapsed().as_secs_f32());
            // VEX_TEST_WORLD=<world folder>: copy it in fresh and open it, and pass only once the player is in it.
            let world = std::env::var("VEX_TEST_WORLD").ok().filter(|w| !w.is_empty());
            let mut args = prepared.args.clone();
            if let Some(src) = &world {
                let dst = prepared.game_dir.join("saves").join("VexTest");
                let _ = std::fs::remove_dir_all(&dst);
                copy_dir(std::path::Path::new(src), &dst).unwrap();
                args.extend(["--quickPlaySingleplayer".to_string(), "VexTest".to_string()]);
            }
            let mut child = std::process::Command::new(&prepared.java)
                .args(&args)
                .current_dir(&prepared.game_dir)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::inherit())
                .spawn()
                .unwrap();
            let pid = child.id();
            let out = child.stdout.take().unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
            let started = std::time::Instant::now();
            let home = home.clone();
            let mut ok = false;
            let mut last = Vec::new();
            while started.elapsed().as_secs() < 300 {
                match rx.recv_timeout(std::time::Duration::from_secs(1)) {
                    Ok(line) => {
                        if if world.is_some() { line.contains("LoaderTest joined the game") } else { line.contains("Sound engine started") } {
                            ok = true;
                            // VEX_TEST_LINGER=<seconds> keeps the game open a little longer (to reach the title screen).
                            let linger = std::env::var("VEX_TEST_LINGER").ok().and_then(|v| v.parse().ok()).unwrap_or(0u64);
                            std::thread::sleep(std::time::Duration::from_secs(linger));
                            // VEX_TEST_SNAP=<script> takes a screenshot of the game window: <script> <pid> <png>.
                            if let Ok(snap) = std::env::var("VEX_TEST_SNAP") {
                                let png = format!("{home}/snap-{}.png", case.replace(':', "-"));
                                let _ = std::process::Command::new("powershell").args(["-NoProfile", "-File", &snap, &pid.to_string(), &png]).output();
                            }
                            break;
                        }
                        last.push(line);
                        if last.len() > 12 {
                            last.remove(0);
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if let Ok(Some(_)) = child.try_wait() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            // Stop only the game this test started, by its PID.
            let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output();
            let _ = child.wait();
            if ok {
                println!("{case}: STARTED in {:.0}s (pid {pid})", started.elapsed().as_secs_f32());
            } else {
                println!("{case}: DID NOT START. Last output:\n  {}", last.join("\n  "));
                failed.push(case.to_string());
            }
        }
        assert!(failed.is_empty(), "failed: {failed:?}");
    }
}
