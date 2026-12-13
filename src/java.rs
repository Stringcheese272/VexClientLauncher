//! Java runtimes: downloads Eclipse Temurin JREs from Adoptium on demand.

use crate::config;
use crate::net::{self, client};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn find_java(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("bin").join("java.exe");
    if direct.is_file() {
        return Some(direct);
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let candidate = entry.path().join("bin").join("java.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// java.exe for the given major version, downloading it the first time.
pub async fn ensure(major: u32) -> Result<PathBuf> {
    let dir = config::dir("runtimes").join(format!("java-{major}"));
    if let Some(java) = find_java(&dir) {
        return Ok(java);
    }
    net::progress(&format!("Finding Java {major}"), 0, 1);
    let api = format!(
        "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?os=windows&architecture=x64&image_type=jre&vendor=eclipse"
    );
    let assets: Value = net::get_json(&api).await?;
    let package = assets
        .as_array()
        .and_then(|a| a.iter().find(|x| x["binary"]["package"]["link"].as_str().map_or(false, |l| l.ends_with(".zip"))))
        .map(|x| &x["binary"]["package"])
        .ok_or_else(|| anyhow!("Adoptium has no Java {major} for Windows x64"))?;
    let link = package["link"].as_str().unwrap_or_default();
    let checksum = package["checksum"].as_str().unwrap_or_default().to_lowercase();

    let label = format!("Downloading Java {major}");
    let mut resp = client().get(link).send().await.context("downloading Java")?;
    if !resp.status().is_success() {
        bail!("Java download returned {}", resp.status());
    }
    let total = resp.content_length().unwrap_or(0) as usize;
    let mut bytes = Vec::with_capacity(total);
    let mut last = 0;
    while let Some(chunk) = resp.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() - last > 1 << 20 {
            last = bytes.len();
            net::progress(&label, bytes.len() >> 20, total >> 20);
        }
    }
    if !checksum.is_empty() {
        let got = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
        if got != checksum {
            bail!("The Java download failed its checksum");
        }
    }

    net::progress(&format!("Unpacking Java {major}"), 0, 1);
    let tmp = config::dir("runtimes").join(format!("java-{major}.tmp"));
    let _ = std::fs::remove_dir_all(&tmp);
    let tmp2 = tmp.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        zip.extract(&tmp2)?;
        Ok(())
    })
    .await??;
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&tmp, &dir)?;
    find_java(&dir).ok_or_else(|| anyhow!("Java {major} unpacked without bin\\java.exe"))
}
