//! Who made each mod / pack file in an instance, its icon and version, and whether there's a newer one.
//! Files are matched to Modrinth by their SHA-1 (Modrinth's public API); files Modrinth doesn't know fall
//! back to the jar's own fabric.mod.json. What's learned per file is cached in cache/modmeta.json.

use crate::config;
use crate::instances::{self, Instance};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

const API: &str = "https://api.modrinth.com/v2";

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Meta {
    pub sha1: String,
    pub project_id: String,
    pub version_id: String,
    pub title: String,
    pub author: String,
    /// https URL, or a data: URL for an icon read from the jar.
    pub icon: String,
    pub version: String,
    /// Looked up on Modrinth already (found or not), so it isn't asked again.
    pub checked: bool,
}

/// A newer file for a mod: (version number, download url, file name, sha1, size).
#[derive(Clone, Debug)]
pub struct Update {
    pub version: String,
    pub url: String,
    pub filename: String,
    pub sha1: String,
    pub size: u64,
}

fn cache_path() -> std::path::PathBuf {
    config::dir("cache").join("modmeta.json")
}

fn load_cache() -> HashMap<String, Meta> {
    std::fs::read(cache_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_cache(c: &HashMap<String, Meta>) {
    let p = cache_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(b) = serde_json::to_vec(c) {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}

fn sha1_of(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = sha1_smol::Sha1::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.digest().to_string())
}

/// Name, version, author and icon from a Fabric jar's own fabric.mod.json.
fn from_jar(path: &Path) -> Meta {
    let mut m = Meta::default();
    let Ok(f) = std::fs::File::open(path) else { return m };
    let Ok(mut zip) = zip::ZipArchive::new(f) else { return m };
    let j: Value = match zip.by_name("fabric.mod.json") {
        Ok(mut e) => {
            let mut s = String::new();
            let _ = e.read_to_string(&mut s);
            serde_json::from_str(&s).unwrap_or(Value::Null)
        }
        Err(_) => return m,
    };
    m.title = j["name"].as_str().unwrap_or_default().to_string();
    m.version = j["version"].as_str().unwrap_or_default().to_string();
    m.author = j["authors"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|a| a.as_str().map(str::to_string).or_else(|| a["name"].as_str().map(str::to_string)))
        .unwrap_or_default();
    let icon = match &j["icon"] {
        Value::String(s) => s.clone(),
        Value::Object(o) => o.iter().max_by_key(|(k, _)| k.parse::<u32>().unwrap_or(0)).and_then(|(_, v)| v.as_str().map(str::to_string)).unwrap_or_default(),
        _ => String::new(),
    };
    if !icon.is_empty() && icon.ends_with(".png") {
        if let Ok(mut e) = zip.by_name(icon.trim_start_matches('/')) {
            let mut b = Vec::new();
            if e.size() < 2_000_000 && e.read_to_end(&mut b).is_ok() {
                use base64::Engine;
                m.icon = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&b));
            }
        }
    }
    m
}

async fn post(url: &str, body: Value) -> Result<Value> {
    let r = crate::net::client().post(url).json(&body).timeout(std::time::Duration::from_secs(20)).send().await?;
    if !r.status().is_success() {
        anyhow::bail!("Modrinth answered {}", r.status());
    }
    Ok(r.json().await?)
}

/// Meta for every content file of a kind in an instance, keyed by file name (as on disk, with .disabled).
/// Works offline from the cache; new files are looked up on Modrinth.
pub async fn lookup(inst: &Instance, kind: &str) -> HashMap<String, Meta> {
    let dir = instances::content_dir(inst, kind);
    let files: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(&dir)
        .map(|rd| rd.flatten().filter(|e| e.path().is_file()).map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect())
        .unwrap_or_default();
    let hashed: Vec<(String, std::path::PathBuf, String)> = tokio::task::spawn_blocking(move || files.into_iter().filter_map(|(n, p)| sha1_of(&p).map(|h| (n, p, h))).collect())
        .await
        .unwrap_or_default();
    let mut cache = load_cache();
    let missing: Vec<String> = hashed.iter().filter(|(_, _, h)| !cache.get(h).map(|m| m.checked).unwrap_or(false)).map(|(_, _, h)| h.clone()).collect();
    if !missing.is_empty() {
        if let Ok(found) = from_modrinth(&missing).await {
            for (h, m) in found {
                cache.insert(h, m);
            }
            for (_, p, h) in &hashed {
                if missing.contains(h) && !cache.contains_key(h) {
                    // not on Modrinth: what the jar says about itself
                    let p = p.clone();
                    let mut m = tokio::task::spawn_blocking(move || from_jar(&p)).await.unwrap_or_default();
                    m.sha1 = h.clone();
                    m.checked = true;
                    cache.insert(h.clone(), m);
                }
            }
            save_cache(&cache);
        }
    }
    hashed.into_iter().filter_map(|(n, _, h)| cache.get(&h).cloned().map(|m| (n, m))).collect()
}

async fn from_modrinth(hashes: &[String]) -> Result<HashMap<String, Meta>> {
    let mut out = HashMap::new();
    let versions = post(&format!("{API}/version_files"), json!({ "hashes": hashes, "algorithm": "sha1" })).await?;
    let Some(vs) = versions.as_object() else { return Ok(out) };
    let pids: Vec<String> = vs.values().filter_map(|v| v["project_id"].as_str().map(str::to_string)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let mut projects: HashMap<String, Value> = HashMap::new();
    let mut teams: HashMap<String, String> = HashMap::new();
    if !pids.is_empty() {
        let url = format!("{API}/projects?ids={}", urlenc(&json!(pids).to_string()));
        let ps: Value = crate::net::get_json(&url).await?;
        for p in ps.as_array().cloned().unwrap_or_default() {
            projects.insert(p["id"].as_str().unwrap_or_default().to_string(), p);
        }
        let tids: Vec<String> = projects.values().filter_map(|p| p["team"].as_str().map(str::to_string)).collect();
        if !tids.is_empty() {
            let url = format!("{API}/teams?ids={}", urlenc(&json!(tids).to_string()));
            if let Ok(ts) = crate::net::get_json::<Value>(&url).await {
                for members in ts.as_array().cloned().unwrap_or_default() {
                    let ms = members.as_array().cloned().unwrap_or_default();
                    let owner = ms.iter().find(|m| m["is_owner"].as_bool() == Some(true) || m["role"] == "Owner").or_else(|| ms.first());
                    if let Some(o) = owner {
                        teams.insert(o["team_id"].as_str().unwrap_or_default().to_string(), o["user"]["username"].as_str().unwrap_or_default().to_string());
                    }
                }
            }
        }
    }
    for (h, v) in vs {
        let pid = v["project_id"].as_str().unwrap_or_default().to_string();
        let p = projects.get(&pid).cloned().unwrap_or(Value::Null);
        out.insert(
            h.clone(),
            Meta {
                sha1: h.clone(),
                project_id: pid,
                version_id: v["id"].as_str().unwrap_or_default().to_string(),
                title: p["title"].as_str().unwrap_or_default().to_string(),
                author: p["team"].as_str().and_then(|t| teams.get(t).cloned()).unwrap_or_default(),
                icon: p["icon_url"].as_str().unwrap_or_default().to_string(),
                version: v["version_number"].as_str().unwrap_or_default().to_string(),
                checked: true,
            },
        );
    }
    Ok(out)
}

/// Newer versions for the given files (by sha1), for this instance's loader and Minecraft version.
pub async fn updates(inst: &Instance, kind: &str, metas: &[Meta]) -> HashMap<String, Update> {
    let mut out = HashMap::new();
    let hashes: Vec<&str> = metas.iter().filter(|m| !m.project_id.is_empty()).map(|m| m.sha1.as_str()).collect();
    if hashes.is_empty() {
        return out;
    }
    let mut body = json!({ "hashes": hashes, "algorithm": "sha1", "game_versions": [inst.mc_version] });
    if kind == "mod" {
        body["loaders"] = json!([inst.loader]);
    }
    let Ok(v) = post(&format!("{API}/version_files/update"), body).await else { return out };
    for m in metas {
        let Some(nv) = v.get(&m.sha1) else { continue };
        if nv["id"].as_str() == Some(m.version_id.as_str()) {
            continue;
        }
        let files = nv["files"].as_array().cloned().unwrap_or_default();
        let Some(f) = files.iter().find(|f| f["primary"].as_bool() == Some(true)).or_else(|| files.first()) else { continue };
        let filename = f["filename"].as_str().unwrap_or_default().to_string();
        if filename.is_empty() || filename.contains(['/', '\\']) {
            continue;
        }
        out.insert(
            m.sha1.clone(),
            Update {
                version: nv["version_number"].as_str().unwrap_or_default().to_string(),
                url: f["url"].as_str().unwrap_or_default().to_string(),
                filename,
                sha1: f["hashes"]["sha1"].as_str().unwrap_or_default().to_string(),
                size: f["size"].as_u64().unwrap_or(0),
            },
        );
    }
    out
}

/// Swaps a file for its newer version, keeping it disabled if it was.
pub async fn apply_update(inst: &Instance, kind: &str, file: &str, u: &Update) -> Result<()> {
    if file.contains(['/', '\\']) || file.contains("..") {
        anyhow::bail!("bad file name");
    }
    let dir = instances::content_dir(inst, kind);
    let disabled = file.ends_with(".disabled");
    let tmp = dir.join(format!("{}.download", u.filename));
    crate::net::download(&crate::net::Dl { url: u.url.clone(), path: tmp.clone(), sha1: Some(u.sha1.clone()), size: Some(u.size) }).await?;
    // The old file has to go first; if Windows won't let it (Minecraft has it open), stop here
    // rather than leaving two versions of the same mod.
    let old = dir.join(file);
    if old.exists() {
        if let Err(e) = std::fs::remove_file(&old) {
            let _ = std::fs::remove_file(&tmp);
            return Err(in_use(file, e));
        }
    }
    let name = if disabled { format!("{}.disabled", u.filename) } else { u.filename.clone() };
    std::fs::rename(tmp, dir.join(&name))?;
    remove_other_versions(inst, kind, &[name]).await?;
    Ok(())
}

fn is_locked(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32)
}

fn in_use(file: &str, e: std::io::Error) -> anyhow::Error {
    if is_locked(&e) {
        anyhow::anyhow!("{file} is in use. Close Minecraft first, then try again.")
    } else {
        anyhow::anyhow!("couldn't remove {file}: {e}")
    }
}

/// Deletes every other file that is a version of the same Modrinth project as one of `keep`
/// (so installing or updating a mod never leaves two copies of it). Returns what was removed.
pub async fn remove_other_versions(inst: &Instance, kind: &str, keep: &[String]) -> Result<Vec<String>> {
    let metas = lookup(inst, kind).await;
    let base = |n: &str| n.strip_suffix(".disabled").unwrap_or(n).to_string();
    let keep_base: Vec<String> = keep.iter().map(|k| base(k)).collect();
    let projects: std::collections::HashSet<String> = metas
        .iter()
        .filter(|(n, m)| keep_base.contains(&base(n)) && !m.project_id.is_empty())
        .map(|(_, m)| m.project_id.clone())
        .collect();
    let dir = instances::content_dir(inst, kind);
    if kind == "mod" {
        instances::keep_mods(inst, keep);
    }
    let mut removed = Vec::new();
    for (n, m) in &metas {
        if projects.contains(&m.project_id) && !keep_base.contains(&base(n)) {
            if let Err(e) = std::fs::remove_file(dir.join(n)) {
                // The running game has it open: it goes before the next start instead.
                if kind != "mod" || !is_locked(&e) || instances::remove_mod_later(inst, n).is_err() {
                    return Err(in_use(n, e));
                }
            }
            removed.push(n.clone());
        }
    }
    Ok(removed)
}

fn urlenc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(all(test, windows))]
mod pending_tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn a_locked_old_mod_is_removed_at_the_next_start() {
        let id = format!("pending-test-{}", std::process::id());
        let inst = Instance { id, mc_version: "1.21.11".into(), loader: "fabric".into(), ..Default::default() };
        let dir = instances::content_dir(&inst, "mod");
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old.jar");
        std::fs::write(&old, b"x").unwrap();
        // Open the way Java opens a jar: others may read and write it, but not delete it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(3).open(&old).unwrap();
        assert!(is_locked(&std::fs::remove_file(&old).unwrap_err()));
        instances::remove_mod_later(&inst, "old.jar").unwrap();
        instances::apply_pending_removals(&inst);
        assert!(old.exists(), "still open, so it stays queued");
        drop(held);
        instances::apply_pending_removals(&inst);
        assert!(!old.exists());
        let _ = std::fs::remove_dir_all(inst.game_dir());
    }
}

#[cfg(test)]
mod dupe_tests {
    use super::*;

    /// Network test: an old BadOptimizations is replaced, not duplicated, when the mod is installed again.
    #[test]
    #[ignore]
    fn install_replaces_old_version() {
        let tmp = std::env::temp_dir().join(format!("vexdupetest-{}", std::process::id()));
        std::env::set_var("USERPROFILE", &tmp);
        std::env::set_var("HOME", &tmp);
        let inst = Instance { id: "d".into(), mc_version: "1.21.11".into(), loader: "fabric".into(), ..Default::default() };
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let dir = instances::content_dir(&inst, "mod");
            std::fs::create_dir_all(&dir).unwrap();
            let v: serde_json::Value = reqwest::get("https://api.modrinth.com/v2/project/badoptimizations/version?game_versions=%5B%221.21.11%22%5D&loaders=%5B%22fabric%22%5D").await.unwrap().json().await.unwrap();
            let old = v.as_array().unwrap().iter().find(|x| x["version_number"] == "2.4.1").unwrap()["files"][0].clone();
            let bytes = reqwest::get(old["url"].as_str().unwrap()).await.unwrap().bytes().await.unwrap();
            std::fs::write(dir.join(old["filename"].as_str().unwrap()), &bytes).unwrap();
            let files = crate::modrinth::install(&inst, "badoptimizations", "mod").await.unwrap();
            let removed = remove_other_versions(&inst, "mod", &files).await.unwrap();
            let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            println!("installed {files:?} removed {removed:?} left {left:?}");
            assert_eq!(removed, vec!["BadOptimizations-2.4.1-1.21.11.jar".to_string()]);
            assert_eq!(left, files);
        });
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
