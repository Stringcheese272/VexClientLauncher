//! Screenshots and game logs of an instance, for the instance pages.

use crate::instances::Instance;
use anyhow::{bail, Result};
use base64::Engine;
use serde::Serialize;
use std::io::Read;
use std::path::PathBuf;

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

fn list_dir(dir: PathBuf, keep: impl Fn(&str) -> bool) -> Vec<Entry> {
    let mut out: Vec<Entry> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = e.metadata().ok()?;
            (meta.is_file() && keep(&name)).then(|| Entry {
                name,
                size: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

/// Only a plain file name inside the folder (no paths).
fn safe(name: &str) -> Result<()> {
    if name.is_empty() || name.contains(['/', '\\', ':']) || name.starts_with('.') {
        bail!("bad file name");
    }
    Ok(())
}

pub fn screenshots(inst: &Instance) -> Vec<Entry> {
    list_dir(inst.game_dir().join("screenshots"), |n| n.to_ascii_lowercase().ends_with(".png"))
}

pub fn screenshot_data(inst: &Instance, name: &str) -> Result<String> {
    safe(name)?;
    let bytes = std::fs::read(inst.game_dir().join("screenshots").join(name))?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub fn delete_screenshot(inst: &Instance, name: &str) -> Result<()> {
    safe(name)?;
    Ok(std::fs::remove_file(inst.game_dir().join("screenshots").join(name))?)
}

pub fn logs(inst: &Instance) -> Vec<Entry> {
    let mut all = list_dir(inst.game_dir().join("logs"), |n| n.ends_with(".log") || n.ends_with(".log.gz"));
    all.truncate(60);
    all
}

/// Reads a log (gzipped ones too), keeping the last 2 MB.
pub fn read_log(inst: &Instance, name: &str) -> Result<String> {
    safe(name)?;
    let path = inst.game_dir().join("logs").join(name);
    let mut bytes = Vec::new();
    if name.ends_with(".gz") {
        flate2::read::GzDecoder::new(std::fs::File::open(path)?).take(64 << 20).read_to_end(&mut bytes)?;
    } else {
        bytes = std::fs::read(path)?;
    }
    let start = bytes.len().saturating_sub(2 << 20);
    Ok(String::from_utf8_lossy(&bytes[start..]).into_owned())
}
