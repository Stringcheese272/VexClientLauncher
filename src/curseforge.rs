//! CurseForge project search through the VexClient backend proxy.

use crate::instances::{self, Instance};
use crate::net::{self, Dl};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::time::Duration;

const API: &str = "https://service.vexclient.dev/curseforge/search";
const FILES_API: &str = "https://service.vexclient.dev/curseforge/files";
const DOWNLOAD_API: &str = "https://service.vexclient.dev/curseforge/download-url";
const WEBSITE_API: &str = "https://www.curseforge.com/api/v1/mods";

fn trusted_download_url(url: &reqwest::Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    url.scheme() == "https" && (host == "forgecdn.net" || host.ends_with(".forgecdn.net"))
}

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

async fn website_download(project_id: &str, file_id: &str, file: &Value) -> Result<Value> {
    let base = format!("{WEBSITE_API}/{project_id}/files/{file_id}");
    let metadata: Value = net::client()
        .get(&base)
        .send()
        .await
        .context("requesting public CurseForge file metadata")?
        .error_for_status()
        .context("public CurseForge file metadata request failed")?
        .json()
        .await
        .context("reading public CurseForge file metadata")?;
    let metadata = metadata
        .get("data")
        .ok_or_else(|| anyhow!("public CurseForge metadata has no file data"))?;
    if metadata["id"].as_u64().map(|id| id.to_string()).as_deref() != Some(file_id)
        || metadata["projectId"].as_u64().map(|id| id.to_string()).as_deref() != Some(project_id)
    {
        bail!("public CurseForge metadata does not match the requested file");
    }

    let response = net::client()
        .head(format!("{base}/download"))
        .send()
        .await
        .context("resolving public CurseForge download redirect")?
        .error_for_status()
        .context("public CurseForge download redirect failed")?;
    let url = response.url();
    if !trusted_download_url(url) {
        bail!("CurseForge redirected the download to an untrusted host");
    }

    let mut resolved = file.clone();
    for field in ["fileName", "fileLength", "sha1"] {
        if resolved.get(field).map_or(true, Value::is_null)
            || resolved[field].as_str().is_some_and(str::is_empty)
            || (field == "fileLength" && resolved[field].as_u64().unwrap_or_default() == 0)
        {
            if let Some(value) = metadata.get(field).filter(|value| !value.is_null()) {
                resolved[field] = value.clone();
            }
        }
    }
    let filename = resolved["fileName"]
        .as_str()
        .filter(|name| {
            !name.is_empty()
                && !name.contains(['/', '\\'])
                && !name.contains("..")
        })
        .ok_or_else(|| anyhow!("public CurseForge metadata has no safe file name"))?;
    let filename = filename.to_string();
    if resolved["fileLength"].as_u64().unwrap_or_default() == 0 {
        if let Some(length) = response.content_length().filter(|length| *length > 0) {
            resolved["fileLength"] = length.into();
        }
    }
    resolved["fileName"] = filename.into();
    resolved["downloadUrl"] = url.as_str().into();
    Ok(resolved)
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
    let file_id = file["id"]
        .as_str()
        .ok_or_else(|| anyhow!("CurseForge returned an invalid file id"))?;
    if file_id.is_empty() || !file_id.bytes().all(|byte| byte.is_ascii_digit()) {
        bail!("CurseForge returned an invalid file id");
    }
    let mut last_error = None;
    for attempt in 0..3 {
        let response = match net::client()
            .get(DOWNLOAD_API)
            .query(&[("projectId", project_id), ("fileId", file_id)])
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                last_error = Some(error.into());
                if attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
                    continue;
                }
                break;
            }
        };
        if response.status().is_success() {
            let data: Value = response
                .json()
                .await
                .context("reading CurseForge download link")?;
            let url = data["downloadUrl"].as_str().unwrap_or_default();
            if !url.starts_with("https://") {
                bail!("CurseForge does not allow this file to be downloaded directly");
            }
            return Ok(data);
        }

        let status = response.status();
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .map(|seconds| Duration::from_secs(seconds.min(3)));
        let message = response.text().await.unwrap_or_default();
        let retryable =
            status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS;
        last_error = Some(anyhow!(
            "CurseForge download-link service returned {status}: {}",
            response_error(&message)
        ));
        if retryable && attempt < 2 {
            tokio::time::sleep(
                retry_after.unwrap_or_else(|| Duration::from_millis(300 * (attempt + 1))),
            )
            .await;
            continue;
        }
        break;
    }
    let last_error = last_error.unwrap_or_else(|| anyhow!("CurseForge couldn't provide a download link"));
    if let Ok(listed_files) = files(project_id, "mod", "", "").await {
        if let Some(file) = listed_files.into_iter().find(|listed| {
            listed["id"].as_str() == Some(file_id)
                && listed["downloadUrl"]
                    .as_str()
                    .is_some_and(|url| url.starts_with("https://"))
        }) {
            return Ok(file);
        }
    }
    match website_download(project_id, file_id, file).await {
        Ok(file) => Ok(file),
        Err(website_error) => Err(last_error.context(format!(
            "requesting a CurseForge download link; the public website fallback also failed: {website_error:#}"
        ))),
    }
}

fn response_error(body: &str) -> String {
    let from_json = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value["error"].as_str().map(str::to_string));
    let message = from_json.unwrap_or_else(|| body.trim().to_string());
    if message.is_empty() {
        "no details returned".to_string()
    } else {
        message.chars().take(200).collect()
    }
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

#[cfg(test)]
mod tests {
    use super::{response_error, trusted_download_url};

    #[test]
    fn download_error_uses_service_message() {
        assert_eq!(
            response_error(r#"{"error":"CurseForge download is temporarily unavailable"}"#),
            "CurseForge download is temporarily unavailable"
        );
    }

    #[test]
    fn download_error_limits_unstructured_response() {
        let message = response_error(&"x".repeat(300));
        assert_eq!(message.len(), 200);
    }

    #[test]
    fn public_download_redirect_only_trusts_https_forgecdn_hosts() {
        assert!(trusted_download_url(
            &reqwest::Url::parse("https://mediafilez.forgecdn.net/files/123/456/mod.zip").unwrap()
        ));
        assert!(trusted_download_url(
            &reqwest::Url::parse("https://edge.forgecdn.net/files/123/456/mod.zip").unwrap()
        ));
        assert!(!trusted_download_url(
            &reqwest::Url::parse("http://mediafilez.forgecdn.net/files/123/456/mod.zip").unwrap()
        ));
        assert!(!trusted_download_url(
            &reqwest::Url::parse("https://forgecdn.net.evil.example/mod.zip").unwrap()
        ));
    }

    #[tokio::test]
    #[ignore]
    async fn resolves_file_when_backend_link_api_is_unavailable() {
        let file = super::file_download(
            "1893644",
            &serde_json::json!({ "id": "10518189", "sha1": "718cf14d653ca9685a0cd1e675af1c8a55dc8b9f" }),
        )
        .await
        .unwrap();
        assert_eq!(file["fileName"], "Create-Galosphere-Fix-1.0.0.zip");
        assert_eq!(file["fileLength"], 21786);
        assert_eq!(file["sha1"], "718cf14d653ca9685a0cd1e675af1c8a55dc8b9f");
        assert!(trusted_download_url(
            &reqwest::Url::parse(file["downloadUrl"].as_str().unwrap()).unwrap()
        ));
        let bytes = crate::net::client()
            .get(file["downloadUrl"].as_str().unwrap())
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(crate::net::sha1_hex(&bytes), file["sha1"]);
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("pack.mcmeta").is_ok());
        assert!(archive.by_name("manifest.json").is_err());
    }
}
