//! CurseForge project search through the VexClient backend proxy.

use crate::instances::{self, Instance};
use crate::net::{self, Dl};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;

const API: &str = "https://service.vexclient.dev/curseforge/search";
const FILES_API: &str = "https://service.vexclient.dev/curseforge/files";
const DOWNLOAD_API: &str = "https://service.vexclient.dev/curseforge/download-url";

/// Search Minecraft mods and modpacks without exposing the CurseForge key to the launcher.
pub async fn search(
    query: &str,
    kind: &str,
    mc: &str,
    loader: &str,
    offset: u32,
    sort: &str,
) -> Result<Value> {
    if !matches!(kind, "mod" | "modpack") {
        bail!("CurseForge browsing supports mods and modpacks");
    }

    let mut params = vec![
        ("kind", kind.to_string()),
        ("query", query.trim().to_string()),
        ("offset", offset.to_string()),
        ("sort", sort.to_string()),
    ];
    if kind == "mod" {
        params.push(("mc", mc.to_string()));
        params.push(("loader", loader.to_string()));
    }

    let response = crate::net::client()
        .get(API)
        .query(&params)
        .send()
        .await
        .context("requesting CurseForge search through the VexClient service")?;
    if !response.status().is_success() {
        bail!("CurseForge search service returned {}", response.status());
    }
    response
        .json()
        .await
        .context("reading CurseForge search results from the VexClient service")
}

/// The newest available CurseForge files matching the selected Minecraft version and loader.
pub async fn files(project_id: &str, kind: &str, mc: &str, loader: &str) -> Result<Vec<Value>> {
    if !project_id.bytes().all(|b| b.is_ascii_digit()) || project_id.is_empty() {
        bail!("CurseForge returned an invalid project id");
    }
    let response = crate::net::client()
        .get(FILES_API)
        .query(&[("projectId", project_id), ("kind", kind), ("mc", mc), ("loader", loader)])
        .send()
        .await
        .context("requesting compatible CurseForge files")?;
    if !response.status().is_success() {
        bail!("CurseForge file service returned {}", response.status());
    }
    let data: Value = response.json().await.context("reading CurseForge files")?;
    data["files"].as_array().cloned().ok_or_else(|| anyhow!("CurseForge returned an invalid file list"))
}

/// Resolves an individual file on the backend so the CurseForge credential stays server-side.
pub async fn file_download(project_id: &str, file: &Value) -> Result<Value> {
    if !project_id.bytes().all(|b| b.is_ascii_digit()) || project_id.is_empty() {
        bail!("CurseForge returned an invalid project id");
    }
    let direct = file["downloadUrl"].as_str().unwrap_or_default();
    if direct.starts_with("https://") {
        return Ok(file.clone());
    }
    let file_id = file["id"].as_str().ok_or_else(|| anyhow!("CurseForge returned an invalid file id"))?;
    let response = net::client()
        .get(DOWNLOAD_API)
        .query(&[("projectId", project_id), ("fileId", file_id)])
        .send()
        .await
        .context("requesting a CurseForge download link")?;
    if !response.status().is_success() {
        let message = response.text().await.unwrap_or_default();
        bail!("CurseForge couldn't provide a download link: {message}");
    }
    let data: Value = response.json().await.context("reading CurseForge download link")?;
    let url = data["downloadUrl"].as_str().unwrap_or_default();
    if !url.starts_with("https://") {
        bail!("CurseForge does not allow this file to be downloaded directly");
    }
    Ok(data)
}

/// Installs the newest compatible CurseForge mod file into an existing modded instance.
pub async fn install_mod(inst: &Instance, project_id: &str) -> Result<Vec<String>> {
    if inst.loader == "vanilla" {
        bail!("Mods need a modded instance (Fabric, Quilt, Forge or NeoForge)");
    }
    let candidates = files(project_id, "mod", &inst.mc_version, &inst.loader).await?;
    let file = candidates.first().ok_or_else(|| {
        anyhow!("This CurseForge mod has no file for {} on {}", crate::loaders::name(&inst.loader), inst.mc_version)
    })?;
    let filename = file["fileName"].as_str().unwrap_or_default();
    if filename.is_empty() || filename.contains(['/', '\\']) || !filename.ends_with(".jar") {
        bail!("CurseForge returned an invalid mod filename");
    }
    let download = file_download(project_id, file).await?;
    net::download(&Dl {
        url: download["downloadUrl"].as_str().unwrap_or_default().to_string(),
        path: instances::content_dir(inst, "mod").join(filename),
        sha1: download["sha1"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
        size: download["fileLength"].as_u64().filter(|n| *n > 0),
    })
    .await?;
    Ok(vec![filename.to_string()])
}
