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
    /// "fabric" or "vanilla"
    pub loader: String,
    /// Fabric loader version; empty = newest stable.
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
    if vex && (loader != "fabric" || vex_build_for(mc).is_none()) {
        bail!("VexClient needs Fabric on {}", VEX_VERSIONS.join(", "));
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
    let defaults = [("VexClient 1.21.11", "1.21.11"), ("VexClient 26.1", "26.1.2"), ("VexClient 26.2", "26.2"), ("VexClient 26.3", "26.3")];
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

pub fn list_content(inst: &Instance, kind: &str) -> Vec<ContentFile> {
    let mut out: Vec<ContentFile> = std::fs::read_dir(content_dir(inst, kind))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_file())
                .filter_map(|e| {
                    let file = e.file_name().to_string_lossy().into_owned();
                    let enabled = !file.ends_with(".disabled");
                    let base = file.trim_end_matches(".disabled");
                    if !(base.ends_with(".jar") || base.ends_with(".zip")) {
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
    std::fs::remove_file(path)?;
    Ok(())
}
