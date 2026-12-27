//! CurseForge project search through the VexClient backend proxy.

use anyhow::{bail, Context, Result};
use serde_json::Value;

const API: &str = "https://service.vexclient.dev/curseforge/search";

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
