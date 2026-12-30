//! Worlds, data packs, cover art and Modrinth modpacks for instances.

use crate::instances::{self, Instance};
use crate::net::{self, Dl};
use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use serde::Serialize;
use serde_json::Value;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn plain(name: &str) -> Result<()> {
    if name.is_empty() || name.contains(['/', '\\', ':']) || name.contains("..") {
        bail!("bad name");
    }
    Ok(())
}

// ---------- worlds ----------

#[derive(Serialize)]
pub struct World {
    pub folder: String,
    pub modified: u64,
    /// icon.png as a data URL, if the world has one.
    pub icon: String,
    pub datapacks: usize,
}

pub fn worlds(inst: &Instance) -> Vec<World> {
    let saves = inst.game_dir().join("saves");
    let mut out: Vec<World> = std::fs::read_dir(&saves)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .map(|e| {
            let p = e.path();
            World {
                folder: e.file_name().to_string_lossy().into_owned(),
                modified: mtime(&p.join("level.dat")),
                icon: std::fs::read(p.join("icon.png")).map(|b| format!("data:image/png;base64,{}", b64(&b))).unwrap_or_default(),
                datapacks: std::fs::read_dir(p.join("datapacks")).map(|rd| rd.count()).unwrap_or(0),
            }
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

pub fn delete_world(inst: &Instance, folder: &str) -> Result<()> {
    plain(folder)?;
    let dir = inst.game_dir().join("saves").join(folder);
    if !dir.join("level.dat").is_file() {
        bail!("That world no longer exists");
    }
    Ok(std::fs::remove_dir_all(dir)?)
}

// ---------- cover art ----------

/// A built-in picture ("covers/..." or one of the "sky-*.jpg" skies), or "" for the version's default.
pub fn valid_cover(cover: &str) -> bool {
    let plain_sky = cover.starts_with("sky-") && cover.ends_with(".jpg") && !cover.contains(['/', '\\']);
    cover.is_empty() || plain_sky || (cover.starts_with("covers/") && !cover.contains(".."))
}

pub fn set_cover(inst: &mut Instance, cover: &str) -> Result<()> {
    if !valid_cover(cover) {
        bail!("bad cover");
    }
    inst.cover = cover.to_string();
    inst.save()
}

/// A picture the player picked, sent from the UI as base64.
pub fn upload_cover(inst: &mut Instance, ext: &str, data: &str) -> Result<()> {
    let ext = ext.to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "webp", "gif"].contains(&ext.as_str()) {
        bail!("Pick a PNG, JPG, WebP or GIF picture");
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.trim()).context("couldn't read the picture")?;
    if bytes.len() > 15 << 20 {
        bail!("That picture is over 15 MB");
    }
    for old in ["png", "jpg", "jpeg", "webp", "gif"] {
        let _ = std::fs::remove_file(inst.dir().join(format!("cover.{old}")));
    }
    let name = format!("cover.{ext}");
    std::fs::write(inst.dir().join(&name), bytes)?;
    inst.cover = format!("file:{name}");
    inst.save()
}

pub fn read_cover(inst: &Instance) -> Result<String> {
    let name = inst.cover.strip_prefix("file:").ok_or_else(|| anyhow!("no custom cover"))?;
    plain(name)?;
    let bytes = std::fs::read(inst.dir().join(name))?;
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    };
    Ok(format!("data:{mime};base64,{}", b64(&bytes)))
}

// ---------- modpacks (.mrpack) ----------

const API: &str = "https://api.modrinth.com/v2";

/// A safe relative path inside the game folder (no "..", no drive letters).
fn inside(root: &Path, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        bail!("the modpack has a bad file path: {rel}");
    }
    Ok(root.join(p))
}

/// Makes a new instance from the newest version of a Modrinth modpack (Fabric, Quilt, Forge or NeoForge).
pub async fn install_modpack(project: &str, title: &str) -> Result<Instance> {
    let url = format!("{API}/project/{project}/version?loaders=%5B%22fabric%22,%22quilt%22,%22forge%22,%22neoforge%22%5D");
    let versions: Value = net::get_json(&url).await?;
    let version = versions.as_array().and_then(|v| v.first()).ok_or_else(|| anyhow!("This modpack has no version the launcher can run"))?;
    let files = version["files"].as_array().cloned().unwrap_or_default();
    let file = files
        .iter()
        .find(|f| f["primary"].as_bool() == Some(true))
        .or_else(|| files.first())
        .ok_or_else(|| anyhow!("That version has no files"))?;

    let tmp = crate::config::dir("tmp").join(format!("pack-{}.mrpack", instances::now()));
    net::progress("Downloading modpack", 0, 1);
    net::download(&Dl {
        url: file["url"].as_str().unwrap_or_default().to_string(),
        path: tmp.clone(),
        sha1: file["hashes"]["sha1"].as_str().map(str::to_string),
        size: file["size"].as_u64(),
    })
    .await?;
    let result = unpack(&tmp, title).await;
    let _ = std::fs::remove_file(&tmp);
    result
}

/// Installs a CurseForge modpack from its manifest, resolving mod downloads through the key-hiding service.
pub async fn install_curseforge_modpack(project: &str, title: &str) -> Result<Instance> {
    let candidates = crate::curseforge::files(project, "modpack", "", "").await?;
    if candidates.is_empty() {
        bail!("This CurseForge modpack has no downloadable files");
    }
    let mut archive_file = None;
    let mut last_link_error = None;
    for (index, file) in candidates.iter().take(8).enumerate() {
        let has_direct_link = file["downloadUrl"]
            .as_str()
            .is_some_and(|url| url.starts_with("https://"));
        if index > 0 && !has_direct_link {
            continue;
        }
        match crate::curseforge::file_download(project, file).await {
            Ok(download)
                if download["downloadUrl"]
                    .as_str()
                    .is_some_and(|url| url.starts_with("https://")) =>
            {
                archive_file = Some(download);
                break;
            }
            Ok(_) => {
                last_link_error = Some(anyhow!("CurseForge did not return a valid download URL"));
            }
            Err(error) => {
                last_link_error = Some(error);
            }
        }
        if index == 0 {
            net::progress("Latest CurseForge file unavailable; trying an earlier release", 0, 1);
        }
    }
    let archive_file = archive_file.ok_or_else(|| {
        last_link_error
            .unwrap_or_else(|| anyhow!("This CurseForge modpack has no downloadable files"))
            .context("couldn't resolve a download link for the latest CurseForge modpack files")
    })?;
    let archive_url = archive_file["downloadUrl"].as_str().unwrap_or_default().to_string();
    if archive_url.is_empty() {
        bail!("CurseForge didn't provide a modpack download");
    }
    let tmp = crate::config::dir("tmp").join(format!("curseforge-pack-{}.zip", instances::now()));
    net::progress("Downloading CurseForge modpack", 0, 1);
    let download = net::download(&Dl {
        url: archive_url,
        path: tmp.clone(),
        sha1: archive_file["sha1"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
        size: archive_file["fileLength"].as_u64().filter(|n| *n > 0),
    })
    .await;
    if let Err(error) = download {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    let result = unpack_curseforge(&tmp, title).await;
    let _ = std::fs::remove_file(&tmp);
    result
}

fn curseforge_loader(id: &str, mc: &str) -> Result<(&'static str, String)> {
    let (loader, version) = id
        .split_once('-')
        .filter(|(_, version)| !version.is_empty())
        .ok_or_else(|| anyhow!("The CurseForge modpack uses an unsupported mod loader"))?;
    let loader = match loader {
        "fabric" => "fabric",
        "quilt" => "quilt",
        "forge" => "forge",
        "neoforge" => "neoforge",
        _ => bail!("The CurseForge modpack uses an unsupported mod loader"),
    };
    let version = if loader == "forge" && !version.starts_with(&format!("{mc}-")) {
        format!("{mc}-{version}")
    } else {
        version.to_string()
    };
    Ok((loader, version))
}

async fn unpack_curseforge(archive_path: &Path, title: &str) -> Result<Instance> {
    const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
    const MAX_FILES: usize = 500;
    const MAX_ARCHIVE_ENTRIES: usize = 20_000;
    const MAX_OVERRIDE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive_path)?)?;
    if zip.len() > MAX_ARCHIVE_ENTRIES {
        bail!("The CurseForge modpack contains too many files");
    }
    let has_pack_metadata = zip.file_names().any(|name| name == "pack.mcmeta");
    let manifest: Value = {
        let entry = match zip.by_name("manifest.json") {
            Ok(entry) => entry,
            Err(_) if has_pack_metadata => {
                bail!("This CurseForge download is a datapack or resource pack, not a modpack. Choose a modpack file to create an instance.")
            }
            Err(_) => bail!("This CurseForge download is not an installable modpack (manifest.json is missing)"),
        };
        if entry.size() > MAX_MANIFEST_BYTES {
            bail!("The CurseForge modpack manifest is too large");
        }
        let mut text = String::new();
        entry.take(MAX_MANIFEST_BYTES + 1).read_to_string(&mut text)?;
        serde_json::from_str(&text).context("reading CurseForge modpack manifest")?
    };
    let mc = manifest["minecraft"]["version"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("The CurseForge modpack doesn't specify a Minecraft version"))?;
    let loaders = manifest["minecraft"]["modLoaders"].as_array().ok_or_else(|| anyhow!("The CurseForge modpack doesn't specify a mod loader"))?;
    let loader_entry = loaders
        .iter()
        .find(|l| l["primary"].as_bool() == Some(true))
        .or_else(|| loaders.first())
        .ok_or_else(|| anyhow!("The CurseForge modpack doesn't specify a mod loader"))?;
    let id = loader_entry["id"].as_str().ok_or_else(|| anyhow!("The CurseForge modpack has an invalid mod loader"))?;
    let (loader, loader_version) = curseforge_loader(id, mc)?;
    let pack_name = if title.trim().is_empty() {
        manifest["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("CurseForge Modpack")
    } else {
        title.trim()
    };
    let mut inst = instances::create(pack_name, mc, loader, &loader_version, false)?;
    inst.modpack = pack_name.to_string();
    inst.save()?;
    let root = inst.game_dir();

    let install = async {
        let files = manifest["files"].as_array().ok_or_else(|| anyhow!("The CurseForge modpack manifest has no file list"))?;
        if files.len() > MAX_FILES {
            bail!("The CurseForge modpack lists too many downloadable files");
        }
        let required: Vec<_> = files.iter().filter(|f| f["required"].as_bool() != Some(false)).collect();
        let mut downloads = Vec::with_capacity(required.len());
        for (index, item) in required.into_iter().enumerate() {
            let project_id = item["projectID"].as_u64().ok_or_else(|| anyhow!("The CurseForge modpack has an invalid project id"))?;
            let file_id = item["fileID"].as_u64().ok_or_else(|| anyhow!("The CurseForge modpack has an invalid file id"))?;
            net::progress("Resolving CurseForge modpack files", index, files.len());
            let download = crate::curseforge::file_download(
                &project_id.to_string(),
                &serde_json::json!({ "id": file_id.to_string() }),
            )
            .await
            .with_context(|| format!("resolving CurseForge project {project_id}, file {file_id}"))?;
            let filename = download["fileName"].as_str().unwrap_or_default();
            if filename.is_empty() || filename.contains(['/', '\\']) {
                bail!("CurseForge returned an invalid modpack filename");
            }
            let url = download["downloadUrl"].as_str().unwrap_or_default();
            if !url.starts_with("https://") {
                bail!("CurseForge didn't provide a modpack file download");
            }
            downloads.push(Dl {
                url: url.to_string(),
                path: instances::content_dir(&inst, "mod").join(filename),
                sha1: download["sha1"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
                size: download["fileLength"].as_u64().filter(|n| *n > 0),
            });
        }
        net::download_all("Downloading CurseForge modpack files", downloads).await?;

        let override_prefix = manifest["overrides"].as_str().filter(|s| !s.is_empty()).unwrap_or("overrides");
        if override_prefix.contains(['/', '\\', ':']) || override_prefix == "." || override_prefix == ".." {
            bail!("The CurseForge modpack has an invalid overrides directory");
        }
        let prefix = format!("{override_prefix}/");
        let mut total_override_bytes = 0u64;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            let Some(relative) = entry.name().strip_prefix(&prefix).map(str::to_string) else { continue };
            if relative.is_empty() || entry.is_dir() {
                continue;
            }
            total_override_bytes = total_override_bytes.saturating_add(entry.size());
            if total_override_bytes > MAX_OVERRIDE_BYTES {
                bail!("The CurseForge modpack overrides are too large");
            }
            let out = inside(&root, &relative)?;
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut file = std::fs::File::create(out)?;
            std::io::copy(&mut entry, &mut file)?;
        }
        anyhow::Ok(())
    };
    if let Err(error) = install.await {
        let _ = instances::delete(&inst.id);
        return Err(error);
    }
    Ok(inst)
}

#[cfg(test)]
mod curseforge_pack_tests {
    use super::curseforge_loader;

    #[test]
    fn forge_manifest_version_is_qualified_with_minecraft_version() {
        assert_eq!(curseforge_loader("forge-47.2.0", "1.20.1").unwrap(), ("forge", "1.20.1-47.2.0".into()));
        assert_eq!(curseforge_loader("forge-1.20.1-47.2.0", "1.20.1").unwrap(), ("forge", "1.20.1-47.2.0".into()));
    }

    #[test]
    fn non_forge_loader_version_is_unchanged() {
        assert_eq!(curseforge_loader("fabric-0.16.9", "1.20.1").unwrap(), ("fabric", "0.16.9".into()));
    }
}

/// The loader a .mrpack's dependencies name, as (loader, version in the launcher's format).
fn pack_loader(deps: &Value, mc: &str) -> Option<(&'static str, String)> {
    if let Some(v) = deps["fabric-loader"].as_str() {
        return Some(("fabric", v.into()));
    }
    if let Some(v) = deps["quilt-loader"].as_str() {
        return Some(("quilt", v.into()));
    }
    if let Some(v) = deps["neoforge"].as_str() {
        return Some(("neoforge", v.into()));
    }
    // Forge versions are kept as "<mc>-<forge>", the way Forge's own files name them.
    deps["forge"].as_str().map(|v| ("forge", if v.starts_with(&format!("{mc}-")) { v.into() } else { format!("{mc}-{v}") }))
}

pub async fn unpack(mrpack: &Path, title: &str) -> Result<Instance> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(mrpack)?)?;
    let index: Value = {
        let mut s = String::new();
        zip.by_name("modrinth.index.json").context("not a Modrinth modpack")?.read_to_string(&mut s)?;
        serde_json::from_str(&s)?
    };
    let deps = &index["dependencies"];
    let mc = deps["minecraft"].as_str().ok_or_else(|| anyhow!("the modpack doesn't say its Minecraft version"))?;
    let (loader, loader_version) = pack_loader(deps, mc).ok_or_else(|| anyhow!("The modpack doesn't say which mod loader it uses"))?;

    let name = if title.trim().is_empty() { index["name"].as_str().unwrap_or("Modpack") } else { title };
    let mut inst = instances::create(name, mc, loader, &loader_version, false)?;
    inst.modpack = name.to_string();
    inst.save()?;
    let root = inst.game_dir();

    let run = async {
        // files listed in the index, downloaded from their mirrors
        let mut dls = Vec::new();
        for f in index["files"].as_array().cloned().unwrap_or_default() {
            if f["env"]["client"] == "unsupported" {
                continue;
            }
            let path = inside(&root, f["path"].as_str().unwrap_or_default())?;
            let url = f["downloads"].as_array().and_then(|d| d.first()).and_then(|u| u.as_str()).unwrap_or_default();
            if !url.starts_with("https://") {
                bail!("the modpack has a file without a safe download link");
            }
            dls.push(Dl { url: url.to_string(), path, sha1: f["hashes"]["sha1"].as_str().map(str::to_string), size: f["fileSize"].as_u64() });
        }
        net::download_all("Downloading modpack files", dls).await?;

        // overrides, then client-overrides on top
        for prefix in ["overrides/", "client-overrides/"] {
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i)?;
                let Some(rel) = entry.name().strip_prefix(prefix).map(str::to_string) else { continue };
                if rel.is_empty() || entry.is_dir() {
                    continue;
                }
                let out = inside(&root, &rel)?;
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf)?;
                std::fs::write(out, buf)?;
            }
        }
        anyhow::Ok(())
    };
    if let Err(e) = run.await {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    Ok(inst)
}
