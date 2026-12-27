//! Mod loaders: which Minecraft versions each one supports, and the launch profile for an instance.
//!
//! Fabric and Quilt publish ready-made launch profiles. Forge and NeoForge ship an installer that patches
//! Minecraft, so their installer runs once per loader version (into the launcher's own versions/ and
//! libraries/ folders) and the profile it writes is used from then on.

use crate::config;
use crate::net::{self, Dl};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
pub const QUILT_META: &str = "https://meta.quiltmc.org/v3";
pub const LEGACY_FABRIC_META: &str = "https://meta.legacyfabric.net/v2";
const NEOFORGE_VERSIONS: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const FORGE_PROMOS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";

/// Every loader the launcher can run, in the order they're offered.
pub const ALL: [(&str, &str); 6] = [("vanilla", "Vanilla"), ("fabric", "Fabric"), ("quilt", "Quilt"), ("forge", "Forge"), ("neoforge", "NeoForge"), ("legacyfabric", "Legacy Fabric")];

/// The meta server for the loaders that publish ready-made profiles.
fn meta_url(loader: &str) -> &'static str {
    match loader {
        "quilt" => QUILT_META,
        "legacyfabric" => LEGACY_FABRIC_META,
        _ => FABRIC_META,
    }
}

/// Modrinth's names for the loaders a mod can be made for. A Quilt instance also runs Fabric mods.
pub fn modrinth_loaders(loader: &str) -> Vec<&'static str> {
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        "legacyfabric" => vec!["legacy-fabric"],
        _ => vec![],
    }
}

pub fn name(loader: &str) -> &'static str {
    ALL.iter().find(|(k, _)| *k == loader).map(|(_, n)| *n).unwrap_or("Vanilla")
}

/// Which Minecraft versions each loader runs on. Vanilla runs on all of them.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Support {
    pub fabric: Vec<String>,
    pub quilt: Vec<String>,
    /// Legacy Fabric: Fabric for old Minecraft (1.13.2 and older).
    pub legacyfabric: Vec<String>,
    /// Minecraft version -> Forge versions for it, best first (recommended, then latest).
    pub forge: BTreeMap<String, Vec<String>>,
    /// Minecraft version -> NeoForge versions for it, newest first (stable before beta).
    pub neoforge: BTreeMap<String, Vec<String>>,
}

impl Support {
    pub fn supports(&self, loader: &str, mc: &str) -> bool {
        match loader {
            "vanilla" | "" => true,
            "fabric" => self.fabric.iter().any(|v| v == mc),
            "quilt" => self.quilt.iter().any(|v| v == mc),
            "legacyfabric" => self.legacyfabric.iter().any(|v| v == mc),
            "forge" => self.forge.contains_key(mc),
            "neoforge" => self.neoforge.contains_key(mc),
            _ => false,
        }
    }
    /// True once at least one loader list has arrived (the support lists load in the background).
    pub fn known(&self) -> bool {
        !self.fabric.is_empty() || !self.forge.is_empty() || !self.neoforge.is_empty() || !self.quilt.is_empty()
    }
}

static SUPPORT: Mutex<Option<Support>> = Mutex::new(None);

fn cache_path() -> std::path::PathBuf {
    config::dir("versions").join("loader-support.json")
}

/// What is known right now: this run's lists, else the copy saved last time, else nothing.
pub fn cached() -> Support {
    if let Some(s) = SUPPORT.lock().unwrap().clone() {
        return s;
    }
    config::read_json(&cache_path()).unwrap_or_default()
}

/// Fetches all the loader lists (once per run) and saves them for offline use. A loader whose list
/// can't be fetched keeps last time's.
pub async fn support() -> Support {
    if let Some(s) = SUPPORT.lock().unwrap().clone() {
        return s;
    }
    let old: Support = config::read_json(&cache_path()).unwrap_or_default();
    let (fabric, quilt, legacyfabric, forge, neoforge) = tokio::join!(game_list(FABRIC_META), game_list(QUILT_META), game_list(LEGACY_FABRIC_META), forge_list(), neoforge_list());
    let s = Support {
        fabric: fabric.unwrap_or(old.fabric),
        quilt: quilt.unwrap_or(old.quilt),
        legacyfabric: legacyfabric.unwrap_or(old.legacyfabric),
        forge: forge.unwrap_or(old.forge),
        neoforge: neoforge.unwrap_or(old.neoforge),
    };
    let _ = config::write_json(&cache_path(), &s);
    *SUPPORT.lock().unwrap() = Some(s.clone());
    s
}

async fn game_list(meta: &str) -> Result<Vec<String>> {
    let v: Value = net::get_json(&format!("{meta}/versions/game")).await?;
    let list: Vec<String> = v.as_array().into_iter().flatten().filter(|g| g["stable"].as_bool() == Some(true)).filter_map(|g| g["version"].as_str().map(String::from)).collect();
    if list.is_empty() {
        bail!("empty game list from {meta}");
    }
    Ok(list)
}

async fn forge_list() -> Result<BTreeMap<String, Vec<String>>> {
    let v: Value = net::get_json(FORGE_PROMOS).await?;
    let promos = v["promos"].as_object().ok_or_else(|| anyhow!("no Forge promotions"))?;
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // Recommended builds first, then latest.
    for kind in ["recommended", "latest"] {
        for (k, ver) in promos {
            let Some(mc) = k.strip_suffix(&format!("-{kind}")) else { continue };
            let Some(ver) = ver.as_str() else { continue };
            if !forge_installable(mc) {
                continue;
            }
            let full = format!("{mc}-{ver}");
            let e = out.entry(mc.to_string()).or_default();
            if !e.contains(&full) {
                e.push(full);
            }
        }
    }
    Ok(out)
}

/// Forge's installer only installs a client from the command line (and the launcher only runs its
/// modern profiles) from Minecraft 1.13 on.
fn forge_installable(mc: &str) -> bool {
    let mut p = mc.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    match (p.next(), p.next()) {
        (Some(1), Some(minor)) => minor >= 13,
        (Some(major), _) => major >= 26,
        _ => false,
    }
}

/// The Minecraft version a NeoForge version is for: 21.11.48 -> 1.21.11, 21.0.5 -> 1.21,
/// 26.1.0.12 -> 26.1, 26.1.2.3 -> 26.1.2. None for snapshot builds and very old (1.20.1) ones.
pub fn neoforge_mc(v: &str) -> Option<String> {
    let base = v.split('-').next()?;
    let parts: Vec<u32> = base.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<_>>>()?;
    match parts.as_slice() {
        [a, b, c, _] if *a >= 26 => Some(if *c == 0 { format!("{a}.{b}") } else { format!("{a}.{b}.{c}") }),
        [a, b, _] if (20..26).contains(a) => Some(if *b == 0 { format!("1.{a}") } else { format!("1.{a}.{b}") }),
        _ => None,
    }
}

async fn neoforge_list() -> Result<BTreeMap<String, Vec<String>>> {
    let v: Value = net::get_json(NEOFORGE_VERSIONS).await?;
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ver in v["versions"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
        if let Some(mc) = neoforge_mc(ver) {
            out.entry(mc).or_default().push(ver.to_string());
        }
    }
    // Newest first, stable before beta.
    for list in out.values_mut() {
        list.reverse();
        list.sort_by_key(|v| v.contains("beta") || v.contains("alpha"));
    }
    Ok(out)
}

/// Fabric/Quilt loader versions for a Minecraft version (newest first): {version, stable}.
pub async fn meta_loaders(loader: &str, mc: &str) -> Result<Vec<Value>> {
    let meta = meta_url(loader);
    let v: Value = net::get_json(&format!("{meta}/versions/loader/{mc}")).await?;
    let mut list: Vec<Value> = v
        .as_array()
        .map(|a| a.iter().map(|x| serde_json::json!({ "version": x["loader"]["version"], "stable": x["loader"]["stable"].as_bool().unwrap_or(!is_prerelease(x["loader"]["version"].as_str().unwrap_or(""))) })).collect())
        .unwrap_or_default();
    // Quilt's list isn't in order: newest first.
    list.sort_by(|a, b| version_key(b["version"].as_str().unwrap_or("")).cmp(&version_key(a["version"].as_str().unwrap_or(""))));
    Ok(list)
}

fn is_prerelease(v: &str) -> bool {
    v.contains("beta") || v.contains("alpha") || v.contains("-pre") || v.contains("-rc")
}

/// Sorts loader versions: 0.30.2 > 0.30.2-beta.3 > 0.30.1 > 0.24.0.
fn version_key(v: &str) -> (Vec<u64>, bool, Vec<u64>) {
    let (base, pre) = v.split_once('-').unwrap_or((v, ""));
    let nums = |s: &str| s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(0)).collect::<Vec<u64>>();
    (nums(base), pre.is_empty(), nums(pre))
}

/// Every loader version offered for this instance's loader and Minecraft version, best first.
pub async fn versions(loader: &str, mc: &str) -> Result<Vec<String>> {
    match loader {
        "fabric" | "quilt" | "legacyfabric" => Ok(meta_loaders(loader, mc).await?.iter().filter_map(|l| l["version"].as_str().map(String::from)).collect()),
        "forge" => Ok(support().await.forge.get(mc).cloned().unwrap_or_default()),
        "neoforge" => Ok(support().await.neoforge.get(mc).cloned().unwrap_or_default()),
        _ => Ok(vec![]),
    }
}

/// The launch profile (libraries, main class, arguments) for a modded instance; None for vanilla.
/// `id` in the result is the profile's version id.
pub async fn profile(loader: &str, mc: &str, loader_version: &str) -> Result<Option<Value>> {
    match loader {
        "fabric" | "quilt" | "legacyfabric" => meta_profile(loader, mc, loader_version).await.map(Some),
        "forge" | "neoforge" => installed_profile(loader, mc, loader_version).await.map(Some),
        _ => Ok(None),
    }
}

async fn meta_profile(loader: &str, mc: &str, loader_version: &str) -> Result<Value> {
    let lname = name(loader);
    let version = if loader_version.is_empty() {
        let list = meta_loaders(loader, mc).await.with_context(|| format!("{lname} doesn't support Minecraft {mc}"))?;
        list.iter()
            .find(|l| l["stable"].as_bool() == Some(true))
            .or_else(|| list.first())
            .and_then(|l| l["version"].as_str())
            .map(String::from)
            .ok_or_else(|| anyhow!("{lname} doesn't support Minecraft {mc}"))?
    } else {
        loader_version.to_string()
    };
    let id = format!("{loader}-loader-{version}-{mc}");
    let path = config::dir("versions").join(&id).join(format!("{id}.json"));
    if let Some(v) = config::read_json::<Value>(&path) {
        return Ok(v);
    }
    let meta = meta_url(loader);
    let v: Value = net::get_json(&format!("{meta}/versions/loader/{mc}/{version}/profile/json")).await?;
    config::write_json(&path, &v)?;
    Ok(v)
}

/// The version id a Forge/NeoForge installer writes into versions/.
fn installed_id(loader: &str, mc: &str, version: &str) -> String {
    match loader {
        // "1.21.11-61.2.6" -> "1.21.11-forge-61.2.6"
        "forge" => format!("{mc}-forge-{}", version.strip_prefix(&format!("{mc}-")).unwrap_or(version)),
        _ => format!("neoforge-{version}"),
    }
}

async fn installed_profile(loader: &str, mc: &str, loader_version: &str) -> Result<Value> {
    let lname = name(loader);
    let version = if loader_version.is_empty() {
        versions(loader, mc).await?.into_iter().next().ok_or_else(|| anyhow!("{lname} doesn't support Minecraft {mc}"))?
    } else {
        loader_version.to_string()
    };
    let id = installed_id(loader, mc, &version);
    let json = config::dir("versions").join(&id).join(format!("{id}.json"));
    if json.exists() {
        if let Some(v) = config::read_json::<Value>(&json) {
            return Ok(v);
        }
    }

    // Download and run the installer into the launcher's folder. It needs the vanilla version files
    // there (the caller has fetched them) and a launcher_profiles.json, which it adds its profile to.
    let root = config::root();
    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, r#"{"profiles":{},"selectedProfile":"","clientToken":"vexclientlauncher"}"#)?;
    }
    let url = match loader {
        "forge" => format!("{FORGE_MAVEN}/{version}/forge-{version}-installer.jar"),
        _ => format!("{NEOFORGE_MAVEN}/{version}/neoforge-{version}-installer.jar"),
    };
    let installer = config::dir("tmp").join(format!("{loader}-{version}-installer.jar"));
    net::progress(&format!("Downloading {lname} {version}"), 0, 1);
    net::download(&Dl { url, path: installer.clone(), sha1: None, size: None }).await.with_context(|| format!("downloading the {lname} installer"))?;

    // The installer's own steps need a recent Java; the one this Minecraft version runs on works.
    let major = crate::game::java_major(mc).await.unwrap_or(21).max(17);
    let java = crate::java::ensure(major).await?;
    net::progress(&format!("Installing {lname} {version} (first launch only, takes a minute)"), 0, 1);
    let out = tokio::process::Command::new(&java)
        .arg("-jar")
        .arg(&installer)
        .arg("--installClient")
        .arg(&root)
        .current_dir(config::dir("tmp"))
        .creation_flags_no_window()
        .output()
        .await
        .with_context(|| format!("running the {lname} installer"))?;
    let _ = std::fs::remove_file(&installer);
    let _ = std::fs::remove_file(config::dir("tmp").join(format!("{loader}-{version}-installer.jar.log")));
    if !out.status.success() || !json.exists() {
        let log = String::from_utf8_lossy(&out.stdout);
        let tail: Vec<&str> = log.lines().rev().take(6).collect();
        bail!("The {lname} installer failed: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" | "));
    }
    config::read_json(&json).ok_or_else(|| anyhow!("{lname} installed, but its profile can't be read"))
}

trait NoWindow {
    fn creation_flags_no_window(&mut self) -> &mut Self;
}

impl NoWindow for tokio::process::Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            self.creation_flags(0x0800_0000);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_versions_map_to_minecraft() {
        assert_eq!(neoforge_mc("21.11.48").as_deref(), Some("1.21.11"));
        assert_eq!(neoforge_mc("21.0.167").as_deref(), Some("1.21"));
        assert_eq!(neoforge_mc("21.5.12-beta").as_deref(), Some("1.21.5"));
        assert_eq!(neoforge_mc("26.1.0.12").as_deref(), Some("26.1"));
        assert_eq!(neoforge_mc("26.1.2.3-beta").as_deref(), Some("26.1.2"));
        assert_eq!(neoforge_mc("0.25w14craftmine.3-beta"), None);
        assert_eq!(neoforge_mc("47.1.82"), None);
    }

    #[test]
    fn loader_versions_sort_newest_first() {
        let mut v = vec!["0.20.0-beta.9", "0.24.0", "0.30.2", "0.30.2-beta.1", "0.9.1"];
        v.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
        assert_eq!(v, ["0.30.2", "0.30.2-beta.1", "0.24.0", "0.20.0-beta.9", "0.9.1"]);
    }

    #[test]
    fn forge_only_from_1_13() {
        assert!(!forge_installable("1.12.2"));
        assert!(forge_installable("1.13.2"));
        assert!(forge_installable("1.21.5"));
        assert!(forge_installable("26.1"));
    }

    #[test]
    fn support_checks() {
        let mut s = Support::default();
        s.fabric = vec!["1.21.11".into()];
        s.neoforge.insert("1.21.5".into(), vec!["21.5.1".into()]);
        assert!(s.supports("vanilla", "1.0"));
        assert!(!s.supports("fabric", "1.0"));
        assert!(s.supports("fabric", "1.21.11"));
        assert!(s.supports("neoforge", "1.21.5"));
        assert!(!s.supports("forge", "1.21.5"));
        assert!(!s.supports("quilt", "1.21.11"));
        s.legacyfabric = vec!["1.8.9".into()];
        assert!(s.supports("legacyfabric", "1.8.9"));
        assert!(!s.supports("fabric", "1.8.9"));
        assert_eq!(installed_id("forge", "1.21.11", "1.21.11-61.2.6"), "1.21.11-forge-61.2.6");
        assert_eq!(installed_id("neoforge", "1.21.11", "21.11.48"), "neoforge-21.11.48");
    }
}
