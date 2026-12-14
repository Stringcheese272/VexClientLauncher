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
const FABRIC_META: &str = "https://meta.fabricmc.net/v2";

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
    let v: Value = net::get_json(&format!("{FABRIC_META}/versions/loader/{mc}")).await?;
    Ok(v.as_array()
        .map(|a| a.iter().map(|x| serde_json::json!({ "version": x["loader"]["version"], "stable": x["loader"]["stable"] })).collect())
        .unwrap_or_default())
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

async fn fabric_profile(mc: &str, loader: &str) -> Result<Value> {
    let loader = if loader.is_empty() {
        let list = fabric_loaders(mc).await?;
        list.iter()
            .find(|l| l["stable"].as_bool() == Some(true))
            .or_else(|| list.first())
            .and_then(|l| l["version"].as_str())
            .map(String::from)
            .ok_or_else(|| anyhow!("Fabric doesn't support Minecraft {mc} yet"))?
    } else {
        loader.to_string()
    };
    let id = format!("fabric-loader-{loader}-{mc}");
    let path = config::dir("versions").join(&id).join(format!("{id}.json"));
    if let Some(v) = config::read_json::<Value>(&path) {
        return Ok(v);
    }
    let v: Value = net::get_json(&format!("{FABRIC_META}/versions/loader/{mc}/{loader}/profile/json")).await?;
    config::write_json(&path, &v)?;
    Ok(v)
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
    if let Some(fabric) = fabric {
        for lib in fabric["libraries"].as_array().into_iter().flatten() {
            let name = lib["name"].as_str().unwrap_or_default();
            let Some((rel, key)) = maven(name) else { continue };
            let base = lib["url"].as_str().unwrap_or("https://maven.fabricmc.net/");
            let path = libdir.join(&rel);
            let dl = Dl {
                url: format!("{}/{rel}", base.trim_end_matches('/')),
                path: path.clone(),
                sha1: lib["sha1"].as_str().map(String::from),
                size: lib["size"].as_u64(),
            };
            // Fabric's copy wins (e.g. a newer ASM): drop the vanilla one with the same key.
            out.retain(|l| l.key != key);
            out.push(Lib { key, path, dl: Some(dl), native: false });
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
    let fabric = if inst.loader == "fabric" {
        net::progress("Getting Fabric", 0, 1);
        Some(fabric_profile(mc, &inst.loader_version).await?)
    } else {
        None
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
    let client_jar = config::dir("versions").join(mc).join(format!("{mc}.jar"));
    let mut dls: Vec<Dl> = libs.iter().filter_map(|l| l.dl.clone()).collect();
    dls.push(Dl {
        url: client["url"].as_str().unwrap_or_default().into(),
        path: client_jar.clone(),
        sha1: client["sha1"].as_str().map(String::from),
        size: client["size"].as_u64(),
    });
    // Mojang's launcher log config prints XML events; without it the game logs plain text, which the
    // launcher shows as-is in Game output (and still writes logs/latest.log).
    let log_arg: Option<String> = None;
    net::download_all("Downloading libraries", dls).await?;
    let (asset_index, asset_dls) = asset_downloads(&version).await?;
    net::download_all("Downloading assets", asset_dls).await?;

    let natives = config::dir("versions").join(mc).join("natives");
    extract_natives(&libs, &natives)?;

    // Mods
    let game_dir = inst.game_dir();
    std::fs::create_dir_all(game_dir.join("mods"))?;
    if inst.vex {
        net::progress("Updating VexClient", 0, 1);
        vex::install(cfg, inst).await.context("installing VexClient")?;
        net::progress("Checking Fabric API", 0, 1);
        if let Err(e) = modrinth::ensure_fabric_api(inst).await {
            // Fine offline if it is already there; ensure_fabric_api only downloads when missing.
            return Err(e.context("installing Fabric API"));
        }
    }
    // Instances made elsewhere (imported, modpacks) that carry the VexClient jar get it kept current too.
    else if inst.loader == "fabric" && crate::instances::vex_build_for(&inst.mc_version).is_some() && vex::has_jar(inst) {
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
        ("version_name", mc.to_string()),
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
    push_args(&version["arguments"]["jvm"], &features, &vars, &mut args);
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
    if let Some(f) = &fabric {
        push_args(&f["arguments"]["game"], &features, &vars, &mut args);
    }
    if cfg.fullscreen {
        args.push("--fullscreen".into());
    }
    Ok(Prepared { java, args, game_dir })
}
