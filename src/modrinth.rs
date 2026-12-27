//! Mod, resource pack and shader browser backed by the public Modrinth API (https://docs.modrinth.com).

use crate::instances::{self, Instance};
use crate::net::{self, Dl};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::HashSet;

const API: &str = "https://api.modrinth.com/v2";

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub async fn search(query: &str, kind: &str, mc: &str, loader: &str, categories: &[String], offset: u32, sort: &str) -> Result<Value> {
    // Data packs are "mod" projects with the datapack loader; modpacks are limited to Fabric ones.
    let mut facets = match kind {
        "datapack" => vec![json!(["project_type:mod"]), json!(["categories:datapack"])],
        "modpack" => vec![json!(["project_type:modpack"]), json!(["categories:fabric", "categories:quilt", "categories:forge", "categories:neoforge"])],
        _ => vec![json!([format!("project_type:{kind}")])],
    };
    if !mc.is_empty() && kind != "modpack" {
        facets.push(json!([format!("versions:{mc}")]));
    }
    if kind == "mod" && !loader.is_empty() && loader != "vanilla" {
        // One facet group: any of the loader's names (a Quilt instance also takes Fabric mods).
        facets.push(json!(crate::loaders::modrinth_loaders(loader).iter().map(|l| format!("categories:{l}")).collect::<Vec<_>>()));
    }
    // Each chosen category must match (separate facet groups are ANDed).
    for c in categories.iter().take(8) {
        facets.push(json!([format!("categories:{c}")]));
    }
    let index = match sort {
        "downloads" | "follows" | "newest" | "updated" => sort,
        _ => "relevance",
    };
    let url = format!(
        "{API}/search?query={}&facets={}&index={index}&offset={offset}&limit=24",
        enc(query),
        enc(&Value::Array(facets).to_string())
    );
    net::get_json(&url).await
}

/// Modrinth's categories for one project type (mod, resourcepack, shader), loaders left out.
pub async fn categories(kind: &str) -> Result<Vec<Value>> {
    let kind = if kind == "datapack" { "mod" } else { kind };
    let all: Value = net::get_json(&format!("{API}/tag/category")).await?;
    Ok(all
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| c["project_type"] == kind && c["header"] != "resolutions" && c["header"] != "performance impact")
                .map(|c| json!({ "name": c["name"], "header": c["header"] }))
                .collect()
        })
        .unwrap_or_default())
}

/// Picks the newest version of a project that fits the instance.
async fn pick_version(project: &str, kind: &str, inst: &Instance) -> Result<Value> {
    let mut url = format!("{API}/project/{}/version?game_versions={}", enc(project), enc(&json!([inst.mc_version]).to_string()));
    if kind == "mod" {
        url.push_str(&format!("&loaders={}", enc(&json!(crate::loaders::modrinth_loaders(&inst.loader)).to_string())));
    } else if kind.starts_with("datapack:") {
        url.push_str(&format!("&loaders={}", enc(&json!(["datapack"]).to_string())));
    }
    let versions: Value = net::get_json(&url).await?;
    versions
        .as_array()
        .and_then(|v| v.first().cloned())
        .ok_or_else(|| anyhow!("No version of this project works with {} {}", crate::loaders::name(&inst.loader), inst.mc_version))
}

/// Installs a project into the instance, with its required dependencies when it is a mod.
pub async fn install(inst: &Instance, project: &str, kind: &str) -> Result<Vec<String>> {
    if kind == "mod" && inst.loader == "vanilla" {
        bail!("Mods need a modded instance (Fabric, Quilt, Forge or NeoForge)");
    }
    let mut installed = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = vec![project.to_string()];
    while let Some(id) = queue.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let version = pick_version(&id, kind, inst).await?;
        let files = version["files"].as_array().cloned().unwrap_or_default();
        let file = files
            .iter()
            .find(|f| f["primary"].as_bool() == Some(true))
            .or_else(|| files.first())
            .ok_or_else(|| anyhow!("That version has no files"))?;
        let filename = file["filename"].as_str().unwrap_or_default();
        if filename.is_empty() || filename.contains(['/', '\\']) {
            bail!("bad file name from Modrinth");
        }
        let dir = instances::content_dir(inst, kind);
        net::download(&Dl {
            url: file["url"].as_str().unwrap_or_default().to_string(),
            path: dir.join(filename),
            sha1: file["hashes"]["sha1"].as_str().map(str::to_string),
            size: file["size"].as_u64(),
        })
        .await?;
        installed.push(filename.to_string());
        if kind == "mod" {
            for dep in version["dependencies"].as_array().cloned().unwrap_or_default() {
                if dep["dependency_type"] == "required" {
                    if let Some(pid) = dep["project_id"].as_str() {
                        // Fabric API is kept up to date by the launcher on VexClient instances.
                        let already = pid == "P7dR8mSH" && inst.vex;
                        if !already {
                            queue.push(pid.to_string());
                        }
                    }
                }
            }
        }
    }
    Ok(installed)
}

/// The newest Fabric API for this Minecraft version (VexClient depends on it).
pub async fn ensure_fabric_api(inst: &Instance) -> Result<()> {
    let mods = instances::content_dir(inst, "mod");
    let has = std::fs::read_dir(&mods)
        .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with("fabric-api")))
        .unwrap_or(false);
    if has {
        return Ok(());
    }
    install(inst, "P7dR8mSH", "mod").await.map(|_| ())
}
