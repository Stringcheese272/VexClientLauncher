//! Instances (profiles): each has its own game folder, version, loader and settings.

use crate::config::{self, VEX_VERSIONS};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Instance {
    pub id: String,
    pub name: String,
    /// Minecraft version id, e.g. "1.21.11" or "26.1.2".
    pub mc_version: String,
    /// "vanilla", "fabric", "quilt", "forge", "neoforge" or "legacyfabric" (see loaders::ALL)
    pub loader: String,
    /// Loader version; empty = the newest stable (Forge: recommended).
    pub loader_version: String,
    /// Install and keep VexClient up to date in this instance.
    pub vex: bool,
    /// 0 = use the launcher default.
    pub memory_mb: u32,
    pub jvm_args: String,
    pub width: u32,
    pub height: u32,
    pub created: u64,
    pub last_played: u64,
    pub play_seconds: u64,
    /// Recent play sessions: [start unix seconds, length in seconds], newest last.
    pub sessions: Vec<[u64; 2]>,
    /// Cover art: empty = the default for the version, "covers/..." = a built-in picture,
    /// "file:cover.png" = a picture the player picked, stored in the instance folder.
    pub cover: String,
    /// Title of the Modrinth modpack this instance was made from, if any.
    pub modpack: String,
    /// Group shown on the Versions page ("" = none).
    pub group: String,
}

pub fn instances_dir() -> PathBuf {
    config::dir("instances")
}

impl Instance {
    pub fn dir(&self) -> PathBuf {
        instances_dir().join(&self.id)
    }
    pub fn game_dir(&self) -> PathBuf {
        self.dir().join("minecraft")
    }
    pub fn save(&self) -> Result<()> {
        config::write_json(&self.dir().join("instance.json"), self)
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The VexClient build that fits a Minecraft version: 1.21.11 -> "1.21.11", 26.1.2 -> "26.1".
pub fn vex_build_for(mc: &str) -> Option<&'static str> {
    if let Some(v) = VEX_VERSIONS.iter().find(|v| **v == mc) {
        return Some(v);
    }
    let mut parts = mc.split('.');
    let minor = format!("{}.{}", parts.next()?, parts.next()?);
    VEX_VERSIONS.iter().copied().find(|v| *v == minor && v.starts_with("26."))
}

/// Whether VexClient runs on this Minecraft version with this loader.
pub fn vex_supports(mc: &str, loader: &str) -> bool {
    vex_build_for(mc).is_some_and(|b| {
        config::vex_loaders(b).contains(&loader)
            // NeoForge and Forge on 26.1 only run on 26.1.2; 26.4 has a jar for each patch release.
            && (!matches!(loader, "neoforge" | "forge") || b != "26.1" || mc == "26.1.2")
    })
}

pub fn list() -> Vec<Instance> {
    let mut out: Vec<Instance> = std::fs::read_dir(instances_dir())
        .map(|rd| rd.flatten().filter_map(|e| config::read_json(&e.path().join("instance.json"))).collect())
        .unwrap_or_default();
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.created.cmp(&b.created)));
    out
}

pub fn get(id: &str) -> Result<Instance> {
    match config::read_json(&instances_dir().join(id).join("instance.json")) {
        Some(i) => Ok(i),
        None => bail!("That instance no longer exists"),
    }
}

fn slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "instance".into() } else { s }
}

pub fn create(name: &str, mc: &str, loader: &str, loader_version: &str, vex: bool) -> Result<Instance> {
    let name = name.trim();
    if name.is_empty() {
        bail!("Give the instance a name");
    }
    if vex && vex_build_for(mc).is_none() {
        bail!("VexClient is made for Minecraft {}", config::vex_range());
    }
    if vex && !vex_supports(mc, loader) {
        bail!("VexClient doesn't run on {} for Minecraft {mc}", crate::loaders::name(loader));
    }
    let base = slug(name);
    let mut id = base.clone();
    let mut n = 2;
    while instances_dir().join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    let inst = Instance {
        id,
        name: name.to_string(),
        mc_version: mc.to_string(),
        loader: loader.to_string(),
        loader_version: loader_version.to_string(),
        vex,
        created: now(),
        ..Default::default()
    };
    std::fs::create_dir_all(inst.game_dir().join("mods"))?;
    inst.save()?;
    Ok(inst)
}

/// First run: one VexClient instance per supported version, like Lunar's version list.
pub fn ensure_defaults() {
    if instances_dir().exists() {
        return;
    }
    let defaults = [("VexClient 1.21.11", "1.21.11"), ("VexClient 26.1", "26.1.2"), ("VexClient 26.2", "26.2"), ("VexClient 26.3", "26.3"), ("VexClient 26.4", "26.4.1")];
    for (i, (name, mc)) in defaults.iter().enumerate() {
        if let Ok(mut inst) = create(name, mc, "fabric", "", true) {
            inst.created += i as u64;
            let _ = inst.save();
        }
    }
}

pub fn delete(id: &str) -> Result<()> {
    let dir = instances_dir().join(id);
    if !dir.join("instance.json").is_file() {
        bail!("That instance no longer exists");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

// ---------- installed content (mods, resource packs, shaders) ----------

/// Content folder for a kind. Data packs live per world: kind "datapack:<world folder>".
/// Old mod files Windows wouldn't let go of because the game had them open; deleted before the next start.
fn pending_file(inst: &Instance) -> PathBuf {
    inst.game_dir().join("vex-remove-on-start.txt")
}

fn pending_removals(inst: &Instance) -> Vec<String> {
    let text = std::fs::read_to_string(pending_file(inst)).unwrap_or_default();
    text.lines().filter(|l| !l.is_empty() && !l.contains(['/', '\\']) && !l.contains("..")).map(str::to_string).collect()
}

fn save_pending(inst: &Instance, names: &[String]) -> std::io::Result<()> {
    if names.is_empty() {
        match std::fs::remove_file(pending_file(inst)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        std::fs::write(pending_file(inst), names.join("\n"))
    }
}

/// Queues a mod file for deletion at the next start.
pub fn remove_mod_later(inst: &Instance, file: &str) -> std::io::Result<()> {
    let mut names = pending_removals(inst);
    if !names.iter().any(|n| n == file) {
        names.push(file.to_string());
    }
    save_pending(inst, &names)
}

/// Takes files that were just installed again off the queue.
pub fn keep_mods(inst: &Instance, files: &[String]) {
    let mut names = pending_removals(inst);
    names.retain(|n| !files.contains(n));
    let _ = save_pending(inst, &names);
}

/// Deletes the queued files (also if disabled since). Whatever is still locked stays queued.
pub fn apply_pending_removals(inst: &Instance) {
    let dir = content_dir(inst, "mod");
    let mut left = pending_removals(inst);
    left.retain(|name| {
        let base = name.strip_suffix(".disabled").unwrap_or(name);
        [base.to_string(), format!("{base}.disabled")]
            .iter()
            .any(|n| matches!(std::fs::remove_file(dir.join(n)), Err(e) if e.kind() != std::io::ErrorKind::NotFound))
    });
    let _ = save_pending(inst, &left);
}

pub fn content_dir(inst: &Instance, kind: &str) -> PathBuf {
    if let Some(world) = kind.strip_prefix("datapack:") {
        let world = if world.is_empty() || world.contains(['/', '\\', ':']) || world.contains("..") { "_" } else { world };
        return inst.game_dir().join("saves").join(world).join("datapacks");
    }
    let sub = match kind {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => "mods",
    };
    inst.game_dir().join(sub)
}

#[derive(Serialize)]
pub struct ContentFile {
    pub file: String,
    pub name: String,
    pub enabled: bool,
    pub size: u64,
    /// Managed by the launcher (VexClient jar, Fabric API): shown but not removable.
    pub managed: bool,
}

// Resource packs are switched on in Minecraft's own options.txt ("resourcePacks":["vanilla","file/<name>"]),
// not by renaming them: a renamed pack is just hidden, and Minecraft keeps a pack it uses open.

fn options_txt(inst: &Instance) -> PathBuf {
    inst.game_dir().join("options.txt")
}

/// The packs Minecraft has switched on, lowest priority first.
pub fn active_packs(inst: &Instance) -> Vec<String> {
    let text = std::fs::read_to_string(options_txt(inst)).unwrap_or_default();
    text.lines().find_map(|l| l.strip_prefix("resourcePacks:")).and_then(|v| serde_json::from_str(v.trim()).ok()).unwrap_or_default()
}

fn set_active_packs(inst: &Instance, packs: &[String]) -> Result<()> {
    let path = options_txt(inst);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let line = format!("resourcePacks:{}", serde_json::to_string(packs)?);
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| {
            if l.starts_with("resourcePacks:") {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(line);
    }
    std::fs::create_dir_all(inst.game_dir())?;
    std::fs::write(&path, lines.join("\n") + "\n")?;
    Ok(())
}

fn toggle_pack(inst: &Instance, file: &str) -> Result<()> {
    let dir = content_dir(inst, "resourcepack");
    // packs an older launcher hid by renaming: bring the file back, then switch it on
    let (name, was_hidden) = match file.strip_suffix(".disabled") {
        Some(base) => {
            std::fs::rename(dir.join(file), dir.join(base))?;
            (base.to_string(), true)
        }
        None => (file.to_string(), false),
    };
    let key = format!("file/{name}");
    let mut packs = active_packs(inst);
    if packs.contains(&key) && !was_hidden {
        packs.retain(|p| *p != key);
    } else if !packs.contains(&key) {
        if packs.is_empty() {
            packs.push("vanilla".into());
        }
        // last in the list is on top
        packs.push(key);
    }
    set_active_packs(inst, &packs)
}

pub fn list_content(inst: &Instance, kind: &str) -> Vec<ContentFile> {
    let packs = if kind == "resourcepack" { active_packs(inst) } else { Vec::new() };
    let mut out: Vec<ContentFile> = std::fs::read_dir(content_dir(inst, kind))
        .map(|rd| {
            rd.flatten()
                // resource packs can also be plain folders
                .filter(|e| e.path().is_file() || (kind == "resourcepack" && e.path().join("pack.mcmeta").is_file()))
                .filter_map(|e| {
                    let file = e.file_name().to_string_lossy().into_owned();
                    let is_dir = e.path().is_dir();
                    let mut enabled = !file.ends_with(".disabled");
                    if kind == "resourcepack" {
                        enabled = enabled && packs.iter().any(|p| *p == format!("file/{file}"));
                    }
                    let base = file.trim_end_matches(".disabled");
                    if !(is_dir || base.ends_with(".jar") || base.ends_with(".zip")) {
                        return None;
                    }
                    let managed = kind == "mod" && inst.vex && (base.starts_with("vexclient-") || base.starts_with("fabric-api"));
                    Some(ContentFile {
                        name: base.trim_end_matches(".jar").trim_end_matches(".zip").to_string(),
                        size: e.metadata().map(|m| m.len()).unwrap_or(0),
                        file,
                        enabled,
                        managed,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn safe_name(file: &str) -> Result<&str> {
    if file.contains(['/', '\\']) || file.contains("..") {
        bail!("bad file name");
    }
    Ok(file)
}

pub fn toggle_content(inst: &Instance, kind: &str, file: &str) -> Result<()> {
    let dir = content_dir(inst, kind);
    let file = safe_name(file)?;
    if kind == "resourcepack" {
        return toggle_pack(inst, file);
    }
    let from = dir.join(file);
    let to = match file.strip_suffix(".disabled") {
        Some(base) => dir.join(base),
        None => dir.join(format!("{file}.disabled")),
    };
    std::fs::rename(from, to)?;
    Ok(())
}

pub fn delete_content(inst: &Instance, kind: &str, file: &str) -> Result<()> {
    let path = content_dir(inst, kind).join(safe_name(file)?);
    if path.is_dir() {
        std::fs::remove_dir_all(&path)?;
    } else {
        std::fs::remove_file(&path)?;
    }
    if kind == "resourcepack" {
        let key = format!("file/{}", file.trim_end_matches(".disabled"));
        let mut packs = active_packs(inst);
        if packs.contains(&key) {
            packs.retain(|p| *p != key);
            set_active_packs(inst, &packs)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    #[test]
    fn packs_switch_in_options_txt() {
        let tmp = std::env::temp_dir().join(format!("vexpacktest-{}", std::process::id()));
        std::env::set_var("USERPROFILE", &tmp);
        std::env::set_var("HOME", &tmp);
        let inst = Instance { id: "t".into(), ..Default::default() };
        let rp = content_dir(&inst, "resourcepack");
        std::fs::create_dir_all(rp.join("Folder Pack")).unwrap();
        std::fs::write(rp.join("Folder Pack").join("pack.mcmeta"), "{}").unwrap();
        std::fs::write(rp.join("A.zip"), b"x").unwrap();
        std::fs::write(rp.join("Old.zip.disabled"), b"x").unwrap();
        std::fs::write(inst.game_dir().join("options.txt"), "fov:0.5\nresourcePacks:[\"vanilla\"]\nlang:en_us\n").unwrap();
        let on = |n: &str| list_content(&inst, "resourcepack").into_iter().find(|f| f.file == n).map(|f| f.enabled);
        assert_eq!(on("A.zip"), Some(false));
        assert_eq!(on("Folder Pack"), Some(false));
        toggle_content(&inst, "resourcepack", "A.zip").unwrap();
        toggle_content(&inst, "resourcepack", "Folder Pack").unwrap();
        toggle_content(&inst, "resourcepack", "Old.zip.disabled").unwrap();
        assert_eq!(active_packs(&inst), vec!["vanilla", "file/A.zip", "file/Folder Pack", "file/Old.zip"]);
        assert_eq!(on("A.zip"), Some(true));
        assert_eq!(on("Old.zip"), Some(true));
        toggle_content(&inst, "resourcepack", "A.zip").unwrap();
        assert_eq!(on("A.zip"), Some(false));
        delete_content(&inst, "resourcepack", "Folder Pack").unwrap();
        assert_eq!(active_packs(&inst), vec!["vanilla", "file/Old.zip"]);
        let txt = std::fs::read_to_string(inst.game_dir().join("options.txt")).unwrap();
        assert!(txt.starts_with("fov:0.5\nresourcePacks:") && txt.contains("lang:en_us"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod vex_tests {
    use super::*;

    #[test]
    fn which_versions_and_loaders_run_vexclient() {
        assert_eq!(vex_build_for("26.4.1"), Some("26.4"));
        assert!(vex_supports("26.4", "fabric") && vex_supports("26.4.1", "fabric"));
        for mc in ["1.21.9", "1.21.10", "1.21.11", "26.1", "26.1.1", "26.1.2", "26.2", "26.3", "26.4", "26.4.1"] {
            for l in ["fabric", "quilt", "neoforge", "forge"] {
                // Quilt has no 26.4 release; NeoForge and Forge on 26.1 run on 26.1.2 only.
                let no = (l == "quilt" && mc.starts_with("26.4")) || (matches!(l, "neoforge" | "forge") && matches!(mc, "26.1" | "26.1.1"));
                assert_eq!(vex_supports(mc, l), !no, "{mc} {l}");
            }
        }
        assert!(!vex_supports("1.21.8", "fabric"));
        // NeoForge and Forge get a jar per patch release where the build's own doesn't fit.
        assert_eq!(config::vex_jar_label("26.4", "26.4", "neoforge"), "26.4.0");
        assert_eq!(config::vex_jar_label("26.4", "26.4.1", "forge"), "26.4");
        assert_eq!(config::vex_jar_label("26.4", "26.4", "fabric"), "26.4");
        assert_eq!(config::vex_jar_label("26.1", "26.1.2", "forge"), "26.1");
        assert_eq!(config::vex_jar_label("26.2", "26.2", "forge"), "26.2");
        assert_eq!(config::vex_range(), "1.21.9-26.4");
    }
}
