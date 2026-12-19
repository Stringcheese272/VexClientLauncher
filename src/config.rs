//! Launcher settings and folders. Everything lives in %USERPROFILE%\.vexlauncher.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The Minecraft versions VexClient is built for.
pub const VEX_VERSIONS: [&str; 6] = ["1.21.9", "1.21.10", "1.21.11", "26.1", "26.2", "26.3"];

/// The versions as people read them: "1.21.9-26.3".
pub fn vex_range() -> String {
    format!("{}-{}", VEX_VERSIONS[0], VEX_VERSIONS[VEX_VERSIONS.len() - 1])
}

/// The loaders a VexClient build runs on. Quilt runs the Fabric jar; NeoForge and Forge have their own
/// jars (vexclient-<v>+<mc>-neoforge.jar, ...-forge.jar).
pub fn vex_loaders(_build: &str) -> &'static [&'static str] {
    &["fabric", "quilt", "neoforge", "forge"]
}

/// The one Minecraft version a build's NeoForge and Forge jars run on, when the build covers several:
/// the 26.1 build is made against 26.1.2, and NeoForge and Forge changed too much between 26.1.x releases.
pub fn vex_forge_only(build: &str) -> Option<&'static str> {
    match build {
        "26.1" => Some("26.1.2"),
        _ => None,
    }
}

/// Azure app (client) ID used for Microsoft sign-in when config.json leaves it empty.
/// Put your own here, or in config.json as "msa_client_id".
pub const DEFAULT_MSA_CLIENT_ID: &str = "1148af7a-f795-40a7-a4dd-6a7a0eb5540e";

pub fn root() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".vexlauncher")
}

pub fn dir(sub: &str) -> PathBuf {
    root().join(sub)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Azure app ID for Microsoft sign-in (see MICROSOFT_AUTH.md).
    pub msa_client_id: String,
    pub memory_mb: u32,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// The window size default became Minecraft's own 854 × 480 (it was 1280 × 720); false in older settings files.
    #[serde(default)]
    pub size_v2: bool,
    /// Java executable to use instead of the one the launcher downloads. Empty = automatic.
    pub java_path: String,
    pub jvm_args: String,
    pub close_on_launch: bool,
    /// Every instance uses the same Minecraft options, keybinds and VexClient settings.
    pub sync_settings: bool,
    pub selected_instance: String,
    pub selected_account: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            msa_client_id: String::new(),
            memory_mb: 4096,
            width: 854,
            height: 480,
            fullscreen: false,
            size_v2: true,
            java_path: String::new(),
            jvm_args: String::new(),
            close_on_launch: false,
            sync_settings: true,
            selected_instance: String::new(),
            selected_account: String::new(),
        }
    }
}

impl Config {
    pub fn load() -> Config {
        let path = root().join("config.json");
        let mut cfg: Config = read_json(&path).unwrap_or_default();
        if !cfg.size_v2 {
            // still on the old default size: move to the new one (a size someone picked stays)
            if cfg.width == 1280 && cfg.height == 720 {
                cfg.width = 854;
                cfg.height = 480;
            }
            cfg.size_v2 = true;
            let _ = cfg.save();
        }
        if !path.exists() {
            let _ = cfg.save();
        }
        cfg
    }

    pub fn save(&self) -> anyhow::Result<()> {
        write_json(&root().join("config.json"), self)
    }

    pub fn client_id(&self) -> String {
        let id = self.msa_client_id.trim();
        if id.is_empty() { DEFAULT_MSA_CLIENT_ID.to_string() } else { id.to_string() }
    }
}

pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Writes through a temp file so a crash never leaves half a file.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
