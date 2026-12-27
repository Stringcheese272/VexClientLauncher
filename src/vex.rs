//! Keeps the VexClient mod jar in an instance up to date, from the VexClient website.

use crate::config::Config;
use crate::instances::{self, Instance};
use crate::net::{self, Dl};
use anyhow::{anyhow, bail, Result};

/// Where the release jars live: <SITE>/jars/<mc>/vexclient-<version>+<mc>.jar
pub const SITE: &str = "https://vexclient.dev";

/// The release the website offers: (CLIENT_VERSION, JAR_BUILD).
pub async fn site_release() -> Result<(String, String)> {
    let html = net::get_text(&format!("{SITE}/?t={}", instances::now())).await?;
    let grab = |name: &str| {
        regex_lite::Regex::new(&format!(r#"const {name}\s*=\s*"([^"]+)""#))
            .ok()
            .and_then(|re| re.captures(&html).map(|c| c[1].to_string()))
    };
    let version = grab("CLIENT_VERSION").ok_or_else(|| anyhow!("The website shows no VexClient version"))?;
    Ok((version, grab("JAR_BUILD").unwrap_or_default()))
}

/// Puts the website's VexClient jar in the instance's mods folder and removes older ones. Returns the file name.
pub async fn install(_cfg: &Config, inst: &Instance) -> Result<String> {
    let build = instances::vex_build_for(&inst.mc_version)
        .ok_or_else(|| anyhow!("VexClient isn't built for Minecraft {}", inst.mc_version))?;
    let mods = instances::content_dir(inst, "mod");
    std::fs::create_dir_all(&mods)?;

    let (version, jar_build) = match site_release().await {
        Ok(r) => r,
        Err(e) => {
            // Offline or site down: keep whatever jar is already installed.
            if let Some(existing) = installed(inst) {
                return Ok(existing);
            }
            bail!("Couldn't reach the VexClient website to get the mod: {e:#}");
        }
    };
    // Fabric and Quilt share one jar; NeoForge and Forge each have their own.
    let suffix = match inst.loader.as_str() {
        "neoforge" => "-neoforge",
        "forge" => "-forge",
        _ => "",
    };
    let label = crate::config::vex_jar_label(build, &inst.mc_version, &inst.loader);
    let name = format!("vexclient-{version}+{label}{suffix}.jar");
    let path = mods.join(&name);
    // The site can replace a jar under the same name (JAR_BUILD goes up): remember which one we have.
    let marker = inst.dir().join("vexclient-jar.txt");
    let want = format!("{name} build {jar_build}");
    let have = std::fs::read_to_string(&marker).unwrap_or_default();
    if have.trim() != want || !path.exists() {
        // Download beside it first: if the site doesn't have it, the jar already installed stays.
        let part = mods.join(format!("{name}.part"));
        let _ = std::fs::remove_file(&part);
        let url = format!("{SITE}/jars/{build}/vexclient-{version}%2B{label}{suffix}.jar?b={jar_build}");
        if let Err(e) = net::download(&Dl { url, path: part.clone(), sha1: None, size: None }).await {
            let _ = std::fs::remove_file(&part);
            if let Some(existing) = installed(inst) {
                eprintln!("couldn't update VexClient, keeping {existing}: {e:#}");
                return Ok(existing);
            }
            return Err(e);
        }
        std::fs::rename(&part, &path)?;
        std::fs::write(&marker, &want)?;
    }

    for e in std::fs::read_dir(&mods)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with("vexclient-") && n != name {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(name)
}

/// Whether the instance already has a VexClient jar in its mods folder.
pub fn has_jar(inst: &Instance) -> bool {
    installed(inst).is_some()
}

fn installed(inst: &Instance) -> Option<String> {
    std::fs::read_dir(instances::content_dir(inst, "mod"))
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("vexclient-") && n.ends_with(".jar"))
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    #[ignore]
    async fn installs_from_site() {
        let cfg = crate::config::Config::load();
        let inst = crate::instances::create("Jar test", "26.2", "fabric", "", true).unwrap();
        let name = super::install(&cfg, &inst).await.unwrap();
        let path = crate::instances::content_dir(&inst, "mod").join(&name);
        let m1 = std::fs::metadata(&path).unwrap();
        println!("{name} {} bytes; marker: {}", m1.len(), std::fs::read_to_string(inst.dir().join("vexclient-jar.txt")).unwrap());
        super::install(&cfg, &inst).await.unwrap();
        let m2 = std::fs::metadata(&path).unwrap();
        println!("second install re-downloaded: {}", m1.modified().unwrap() != m2.modified().unwrap());
        crate::instances::delete(&inst.id).unwrap();
    }
}
