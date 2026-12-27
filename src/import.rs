//! Importing instances and modpacks from other launchers.
//!
//! Finds instances made by the Modrinth App, CurseForge, Prism Launcher, OneClient / OneLauncher,
//! ATLauncher, Lunar Client and the vanilla Minecraft Launcher, and copies one into a new instance here. Other
//! launchers' files are only read, never changed (their databases are read from a copy).
//! Also imports Modrinth modpack files (.mrpack).

use crate::instances::{self, Instance};
use crate::{config, net};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
pub struct Found {
    /// Stable id for this instance: "<launcher>|<folder>".
    pub key: String,
    /// Launcher it comes from, e.g. "Modrinth App".
    pub source: String,
    pub name: String,
    pub mc_version: String,
    /// "fabric", "vanilla", "forge", "neoforge", "quilt", ...
    pub loader: String,
    pub loader_version: String,
    /// Can this launcher run it (Fabric or vanilla)?
    pub supported: bool,
    /// Why not, when it can't.
    pub reason: String,
    pub mods: usize,
    pub worlds: usize,
    pub last_played: u64,
    #[serde(skip)]
    pub dir: PathBuf,
    /// Lunar Client: its Fabric mods live apart from the game folder.
    #[serde(skip)]
    pub mods_dir: Option<PathBuf>,
}

fn roaming() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default()
}
fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

fn count(dir: &Path, ext: Option<&str>) -> usize {
    std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter(|e| match ext {
                    Some(x) => e.path().extension().map(|e| e.eq_ignore_ascii_case(x)).unwrap_or(false),
                    None => e.path().is_dir(),
                })
                .count()
        })
        .unwrap_or(0)
}

fn found(source: &str, name: &str, dir: PathBuf, mc: &str, loader: &str, loader_version: &str, last_played: u64) -> Found {
    let loader = loader.to_lowercase();
    let (supported, reason) = match loader.as_str() {
        "fabric" | "vanilla" | "quilt" | "forge" | "neoforge" | "legacyfabric" if !mc.is_empty() => (true, String::new()),
        "fabric" | "vanilla" | "quilt" | "forge" | "neoforge" | "legacyfabric" => (false, "Its Minecraft version isn't known".to_string()),
        "" => (false, "Its mod loader isn't known".to_string()),
        other => (false, format!("{} isn't supported", nice_loader(other))),
    };
    let saves = if dir.join("saves").is_dir() { dir.join("saves") } else { dir.join("worlds") };
    Found {
        key: format!("{source}|{}", dir.display()),
        source: source.to_string(),
        name: name.to_string(),
        mc_version: mc.to_string(),
        mods: count(&dir.join("mods"), Some("jar")),
        worlds: count(&saves, None),
        loader,
        loader_version: loader_version.to_string(),
        supported,
        reason,
        last_played,
        dir,
    mods_dir: None,
    }
}

fn nice_loader(l: &str) -> String {
    match l {
        "forge" => "Forge".into(),
        "neoforge" => "NeoForge".into(),
        "quilt" => "Quilt".into(),
        "fabric" => "Fabric".into(),
        "vanilla" => "Vanilla".into(),
        o => o.to_string(),
    }
}

/// Opens a copy of another launcher's SQLite database (with its write-ahead log), read-only.
fn open_copy(db: &Path) -> Result<rusqlite::Connection> {
    let tmp = config::dir("tmp").join(format!("import-{}-{}", instances::now(), std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    let name = db.file_name().ok_or_else(|| anyhow!("bad database path"))?;
    std::fs::copy(db, tmp.join(name))?;
    for ext in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{ext}", db.display()));
        if side.exists() {
            let _ = std::fs::copy(&side, tmp.join(format!("{}{ext}", name.to_string_lossy())));
        }
    }
    let conn = rusqlite::Connection::open(tmp.join(name))?;
    // The copy is ours; remove the folder once SQLite has the file open (Windows keeps it until closed).
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(conn)
}

// ---------- launchers ----------

fn modrinth_app(out: &mut Vec<Found>) -> Result<()> {
    for app in ["ModrinthApp", "com.modrinth.theseus"] {
        let root = roaming().join(app);
        let db = root.join("app.db");
        if !db.exists() {
            continue;
        }
        let conn = open_copy(&db)?;
        // Current Modrinth App: instances + content sets.
        let rows: Vec<(String, String, String, String, String, u64)> = conn
            .prepare(
                "select i.name, i.path, coalesce(s.game_version,''), coalesce(s.loader,''), coalesce(s.loader_version,''), coalesce(i.last_played,0)
                 from instances i left join instance_content_sets s on s.id = i.applied_content_set_id
                 where i.install_stage = 'installed'",
            )
            .and_then(|mut st| st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get::<_, i64>(5)? as u64)))?.collect())
            .or_else(|_| {
                // Older Modrinth App: one "profiles" table.
                conn.prepare("select name, path, game_version, mod_loader, coalesce(mod_loader_version,''), coalesce(last_played,0) from profiles")
                    .and_then(|mut st| st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get::<_, i64>(5)? as u64)))?.collect())
            })
            .unwrap_or_default();
        for (name, path, mc, loader, lv, played) in rows {
            let dir = root.join("profiles").join(&path);
            if dir.is_dir() {
                out.push(found("Modrinth App", &name, dir, &mc, &loader, &lv, played));
            }
        }
    }
    Ok(())
}

fn curseforge(out: &mut Vec<Found>) {
    let root = home().join("curseforge").join("minecraft").join("Instances");
    let Ok(dirs) = std::fs::read_dir(&root) else { return };
    for d in dirs.flatten() {
        let dir = d.path();
        let Ok(text) = std::fs::read_to_string(dir.join("minecraftinstance.json")) else { continue };
        let Ok(j) = serde_json::from_str::<Value>(&text) else { continue };
        let mc = j["gameVersion"].as_str().unwrap_or_default().to_string();
        // baseModLoader.name: "forge-47.4.0", "neoforge-21.1.2", "fabric-0.16.10-1.21.1"
        let base = j["baseModLoader"]["name"].as_str().unwrap_or_default();
        let (loader, lv) = if base.is_empty() {
            ("vanilla".to_string(), String::new())
        } else {
            let mut parts = base.splitn(2, '-');
            let l = parts.next().unwrap_or_default().to_string();
            let rest = parts.next().unwrap_or_default();
            let v = rest.strip_suffix(&format!("-{mc}")).unwrap_or(rest).to_string();
            (l, v)
        };
        let name = j["name"].as_str().map(str::to_string).unwrap_or_else(|| d.file_name().to_string_lossy().into_owned());
        let played = j["lastPlayed"].as_str().and_then(parse_iso).unwrap_or(0);
        out.push(found("CurseForge", &name, dir, &mc, &loader, &lv, played));
    }
}

fn prism(out: &mut Vec<Found>) {
    for (app, label) in [("PrismLauncher", "Prism Launcher"), ("PolyMC", "PolyMC")] {
        let Ok(dirs) = std::fs::read_dir(roaming().join(app).join("instances")) else { continue };
        for d in dirs.flatten() {
            let inst = d.path();
            let Ok(pack) = std::fs::read_to_string(inst.join("mmc-pack.json")) else { continue };
            let Ok(pack) = serde_json::from_str::<Value>(&pack) else { continue };
            let mut mc = String::new();
            let (mut loader, mut lv) = ("vanilla".to_string(), String::new());
            for c in pack["components"].as_array().cloned().unwrap_or_default() {
                let v = c["version"].as_str().unwrap_or_default().to_string();
                match c["uid"].as_str().unwrap_or_default() {
                    "net.minecraft" => mc = v,
                    "net.fabricmc.fabric-loader" => (loader, lv) = ("fabric".into(), v),
                    "org.quiltmc.quilt-loader" => (loader, lv) = ("quilt".into(), v),
                    "net.minecraftforge" => (loader, lv) = ("forge".into(), v),
                    "net.neoforged" => (loader, lv) = ("neoforge".into(), v),
                    _ => {}
                }
            }
            let cfg = std::fs::read_to_string(inst.join("instance.cfg")).unwrap_or_default();
            let name = cfg.lines().find_map(|l| l.strip_prefix("name=")).map(str::to_string).unwrap_or_else(|| d.file_name().to_string_lossy().into_owned());
            let game = if inst.join(".minecraft").is_dir() { inst.join(".minecraft") } else { inst.join("minecraft") };
            if game.is_dir() {
                out.push(found(label, &name, game, &mc, &loader, &lv, 0));
            }
        }
    }
}

fn oneclient(out: &mut Vec<Found>) -> Result<()> {
    // OneLauncher's GameLoader numbers.
    const LOADERS: [&str; 6] = ["vanilla", "forge", "neoforge", "quilt", "fabric", "legacyfabric"];
    for (app, label) in [("OneClient", "OneClient"), ("OneLauncher", "OneLauncher")] {
        let root = roaming().join("Polyfrost").join(app);
        let db = root.join("user_data.db");
        if !db.exists() {
            continue;
        }
        let conn = open_copy(&db)?;
        let rows: Vec<(String, String, String, i64, String)> = conn
            .prepare("select name, folder_name, mc_version, mc_loader, coalesce(mc_loader_version,'') from clusters")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (name, folder, mc, loader, lv) in rows {
            let dir = root.join("clusters").join(&folder);
            if dir.is_dir() {
                let l = LOADERS.get(loader as usize).copied().unwrap_or("");
                out.push(found(label, &name, dir, &mc, l, &lv, 0));
            }
        }
    }
    Ok(())
}

fn atlauncher(out: &mut Vec<Found>) {
    let Ok(dirs) = std::fs::read_dir(roaming().join("ATLauncher").join("instances")) else { return };
    for d in dirs.flatten() {
        let dir = d.path();
        let Ok(text) = std::fs::read_to_string(dir.join("instance.json")) else { continue };
        let Ok(j) = serde_json::from_str::<Value>(&text) else { continue };
        let mc = j["id"].as_str().unwrap_or_default();
        let lv = &j["launcher"]["loaderVersion"];
        let loader = lv["type"].as_str().unwrap_or("vanilla").to_lowercase();
        let name = j["launcher"]["name"].as_str().map(str::to_string).unwrap_or_else(|| d.file_name().to_string_lossy().into_owned());
        out.push(found("ATLauncher", &name, dir, mc, &loader, lv["version"].as_str().unwrap_or_default(), 0));
    }
}

fn vanilla(out: &mut Vec<Found>) {
    let mc_dir = roaming().join(".minecraft");
    let Ok(text) = std::fs::read_to_string(mc_dir.join("launcher_profiles.json")) else { return };
    let Ok(j) = serde_json::from_str::<Value>(&text) else { return };
    let Some(profiles) = j["profiles"].as_object() else { return };
    for p in profiles.values() {
        let id = p["lastVersionId"].as_str().unwrap_or_default();
        // "latest-release" / "latest-snapshot" don't name a version.
        if id.is_empty() || id.starts_with("latest-") {
            continue;
        }
        let (loader, lv, mc) = if let Some(rest) = id.strip_prefix("fabric-loader-") {
            match rest.split_once('-') {
                Some((lv, mc)) => ("fabric", lv.to_string(), mc.to_string()),
                None => ("fabric", String::new(), String::new()),
            }
        } else if id.contains("forge") {
            ("forge", String::new(), id.split('-').next().unwrap_or_default().to_string())
        } else {
            ("vanilla", String::new(), id.to_string())
        };
        let dir = p["gameDir"].as_str().map(PathBuf::from).unwrap_or_else(|| mc_dir.clone());
        let name = match p["name"].as_str() {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("Minecraft {mc}"),
        };
        let played = p["lastUsed"].as_str().and_then(parse_iso).unwrap_or(0);
        if dir.is_dir() {
            out.push(found("Minecraft Launcher", &name, dir, &mc, loader, &lv, played));
        }
    }
}

/// Lunar Client: one instance per Fabric version it has mods for (profiles/<group>/mods/fabric-<mc>/).
/// Worlds, packs and options come from Lunar's game folder (set in its launcher, usually .minecraft).
fn lunar(out: &mut Vec<Found>) {
    let root = home().join(".lunarclient");
    let game = std::fs::read_to_string(root.join("settings").join("launcher.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|j| j["gameDirectory"].as_str().map(PathBuf::from))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| roaming().join(".minecraft"));
    let Ok(groups) = std::fs::read_dir(root.join("profiles")) else { return };
    for g in groups.flatten() {
        let Ok(packs) = std::fs::read_dir(g.path().join("mods")) else { continue };
        for p in packs.flatten() {
            let name = p.file_name().to_string_lossy().into_owned();
            let Some(mc) = name.strip_prefix("fabric-") else { continue };
            let mods = count(&p.path(), Some("jar"));
            if mods == 0 {
                continue;
            }
            let played = std::fs::metadata(g.path().join("logs")).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            let mut f = found("Lunar Client", &format!("Lunar {mc}"), game.clone(), mc, "fabric", "", played);
            f.key = format!("Lunar Client|{}", p.path().display());
            f.mods = mods;
            f.mods_dir = Some(p.path());
            out.push(f);
        }
    }
}

/// What a Lunar import takes from the shared game folder (the rest belongs to other launchers).
const LUNAR_KEEP: &[&str] = &["saves", "resourcepacks", "shaderpacks", "config", "options.txt", "servers.dat"];

/// "2026-12-13T19:04:17.385Z" -> unix seconds (UTC, good enough for sorting).
fn parse_iso(s: &str) -> Option<u64> {
    let d = s.get(0..10)?;
    let t = s.get(11..19).unwrap_or("00:00:00");
    let mut ymd = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (ymd.next()??, ymd.next()??, ymd.next()??);
    let mut hms = t.split(':').map(|x| x.parse::<i64>().ok());
    let (h, mi, se) = (hms.next()??, hms.next()??, hms.next()??);
    // days from civil (Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400 + h * 3600 + mi * 60 + se;
    (secs > 0).then_some(secs as u64)
}

/// Every instance other launchers on this PC have: importable ones first, most recently played first.
pub fn scan() -> Vec<Found> {
    let mut out = Vec::new();
    let _ = modrinth_app(&mut out);
    curseforge(&mut out);
    prism(&mut out);
    let _ = oneclient(&mut out);
    atlauncher(&mut out);
    lunar(&mut out);
    vanilla(&mut out);
    out.sort_by(|a, b| b.supported.cmp(&a.supported).then(b.last_played.cmp(&a.last_played)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

// ---------- copying ----------

/// Top-level folders that are caches, logs or the other launcher's own game files, not the player's.
const SKIP: &[&str] = &[
    "logs", "crash-reports", ".fabric", ".mixin.out", "natives", "versions", "libraries", "assets", "runtime", "bin",
    "webcache", "webcache2", "downloads", ".cache", "debug", "jfr", "launcher_accounts.json", "launcher_profiles.json",
    "launcher_log.txt", "launcher_msa_credentials.bin", "minecraftinstance.json", "instance.json", "usercache.json",
    "usernamecache.json", "command_history.txt", ".curseclient", "profileImage", "essential/cache",
];

fn plan(src: &Path, worlds: bool) -> Vec<(PathBuf, PathBuf)> {
    let mut files = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(src.join(&rel)) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let r = rel.join(&name);
            let top = rel.as_os_str().is_empty();
            if top && (SKIP.iter().any(|s| s.eq_ignore_ascii_case(&name)) || name.ends_with(".log")) {
                continue;
            }
            // OneClient keeps worlds in "worlds"; Minecraft wants "saves".
            let dest = if top && name.eq_ignore_ascii_case("worlds") && !src.join("saves").exists() { PathBuf::from("saves") } else { r.clone() };
            if top && !worlds && (name.eq_ignore_ascii_case("saves") || dest == Path::new("saves")) {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if dest != r {
                    // walk under the renamed folder
                    for (s, d) in plan(&src.join(&r), true) {
                        files.push((r.join(&s), dest.join(&d)));
                    }
                } else {
                    stack.push(r);
                }
            } else {
                files.push((r, dest));
            }
        }
    }
    files
}

/// Copies another launcher's instance into a new instance here.
pub async fn import(key: &str, name: &str, worlds: bool) -> Result<Instance> {
    // Look the instance up again rather than trusting a path from the page.
    let f = scan().into_iter().find(|f| f.key == key).ok_or_else(|| anyhow!("That instance isn't there anymore"))?;
    if !f.supported {
        bail!("{}", f.reason);
    }
    let name = if name.trim().is_empty() { f.name.clone() } else { name.trim().to_string() };
    // Loader versions are kept in each loader's own format; Forge's is "<mc>-<forge>".
    let lv = match f.loader.as_str() {
        "forge" if !f.loader_version.is_empty() && !f.loader_version.starts_with(&format!("{}-", f.mc_version)) => format!("{}-{}", f.mc_version, f.loader_version),
        _ => f.loader_version.clone(),
    };
    let mut inst = instances::create(&name, &f.mc_version, &f.loader, &lv, false)?;
    inst.modpack = format!("Imported from {}", f.source);
    inst.save()?;

    let src = f.dir.clone();
    let mods_dir = f.mods_dir.clone();
    let dst = inst.game_dir();
    let copy = tokio::task::spawn_blocking(move || -> Result<()> {
        let mut files = plan(&src, worlds);
        if let Some(md) = &mods_dir {
            files.retain(|(from, _)| from.components().next().map(|c| LUNAR_KEEP.iter().any(|k| c.as_os_str().eq_ignore_ascii_case(k))).unwrap_or(false));
            for e in std::fs::read_dir(md).into_iter().flatten().flatten() {
                if e.path().extension().map(|x| x.eq_ignore_ascii_case("jar")).unwrap_or(false) {
                    files.push((e.path(), PathBuf::from("mods").join(e.file_name())));
                }
            }
        }
        let total = files.len();
        net::progress("Importing instance", 0, total);
        for (i, (from, to)) in files.iter().enumerate() {
            let out = dst.join(to);
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::copy(src.join(from), &out).with_context(|| format!("couldn't copy {}", from.display()))?;
            if i % 25 == 0 || i + 1 == total {
                net::progress("Importing instance", i + 1, total);
            }
        }
        Ok(())
    })
    .await?;
    if let Err(e) = copy {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    Ok(inst)
}

/// Imports a modpack file: a Modrinth .mrpack. (A CurseForge zip only lists its mods by CurseForge id,
/// which needs CurseForge's API to download; import those from the CurseForge app instead.)
pub async fn import_file(path: &Path, title: &str) -> Result<Instance> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mrpack" => crate::worlds::unpack(path, title).await,
        "zip" => {
            let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?).context("That file isn't a zip")?;
            if zip.by_name("modrinth.index.json").is_ok() {
                return crate::worlds::unpack(path, title).await;
            }
            if zip.by_name("manifest.json").is_ok() {
                bail!("CurseForge modpack zips can't be imported here. Install it in the CurseForge app, then import it from \"Other launchers\".");
            }
            bail!("That zip isn't a modpack this launcher knows");
        }
        _ => bail!("Pick a Modrinth modpack (.mrpack)"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scan_this_pc() {
        for f in super::scan() {
            println!("{:<18} {:<40} {:<8} {:<8} {:<8} ok={} mods={} worlds={} {}", f.source, f.name, f.mc_version, f.loader, f.loader_version, f.supported, f.mods, f.worlds, f.reason);
        }
    }

    #[test]
    fn iso_dates() {
        assert_eq!(super::parse_iso("1970-01-02T00:00:00Z"), Some(86400));
        assert_eq!(super::parse_iso("2026-12-13T19:04:17.385Z"), Some(1797188657));
    }
}

#[cfg(test)]
mod real_import {
    #[tokio::test]
    #[ignore]
    async fn import_one() {
        let f = super::scan().into_iter().find(|f| f.source == "Modrinth App" && f.name == "Fabric 26.3").expect("found");
        let inst = super::import(&f.key, "Import test", true).await.expect("import");
        let mods: Vec<_> = std::fs::read_dir(inst.game_dir().join("mods")).unwrap().flatten().map(|e| e.file_name()).collect();
        let top: Vec<_> = std::fs::read_dir(inst.game_dir()).unwrap().flatten().map(|e| e.file_name()).collect();
        println!("instance {} mc={} loader={} lv={} modpack={:?}", inst.id, inst.mc_version, inst.loader, inst.loader_version, inst.modpack);
        println!("mods: {mods:?}");
        println!("top: {top:?}");
        crate::instances::delete(&inst.id).unwrap();
        println!("deleted test instance: {}", !inst.dir().exists());
    }
}
