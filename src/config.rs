//! Launcher settings and folders. Everything lives in %USERPROFILE%\.vexlauncher.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The Minecraft versions VexClient is built for.
pub const VEX_VERSIONS: [&str; 4] = ["1.21.11", "26.1", "26.2", "26.3"];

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
            width: 1280,
            height: 720,
            fullscreen: false,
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
        let cfg: Config = read_json(&path).unwrap_or_default();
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
