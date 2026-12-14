//! Self-update. The launcher reads UPDATE_URL (a small JSON file you host), downloads a newer build,
//! checks its Ed25519 signature against the public key built into this exe, and swaps itself in:
//! right away when the user presses Update, or on the next start.
//!
//! latest.json: { "version": "0.2.0", "url": "https://.../VexClientLauncher-0.2.0.exe",
//!                "sha256": "<hex>", "signature": "<hex ed25519 signature of the exe>", "notes": "..." }
//! Make it with `cargo run --release --bin vexrelease -- sign <exe> <version> <url>` (see RELEASING.md).

use crate::config;
use crate::net::{self, client};
use anyhow::{anyhow, bail, Result};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub const UPDATE_URL: &str = "https://vexclient.dev/launcher/latest.json";
const PUBLIC_KEY_HEX: &str = include_str!("../release-key/public.key");

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub signature: String,
    pub notes: String,
    /// Earlier releases' notes, newest first, so a jump over several versions can show them all.
    pub history: Vec<PastRelease>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PastRelease {
    pub version: String,
    pub notes: String,
}

impl Release {
    /// The notes for everything newer than `from`: this release's, then each skipped one's under its version.
    pub fn notes_since(&self, from: &str) -> String {
        let skipped: Vec<&PastRelease> = self.history.iter().filter(|h| is_newer(&h.version, from) && is_newer(&self.version, &h.version)).collect();
        if skipped.is_empty() {
            return self.notes.clone();
        }
        let strip = |n: &str| n.lines().filter(|l| !l.trim_start().starts_with("# ")).collect::<Vec<_>>().join("\n");
        let mut out = format!("## {}\n{}", self.version, strip(&self.notes));
        for h in skipped {
            out.push_str(&format!("\n## {}\n{}", h.version, strip(&h.notes)));
        }
        out
    }
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn parse(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split(['.', '-', '+']).map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn is_newer(candidate: &str, than: &str) -> bool {
    parse(candidate) > parse(than)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Result<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        bail!("bad hex");
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| anyhow!(e))).collect()
}

fn verify(bytes: &[u8], release: &Release) -> Result<()> {
    if !hex(&Sha256::digest(bytes)).eq_ignore_ascii_case(release.sha256.trim()) {
        bail!("the update failed its checksum");
    }
    let key: [u8; 32] = unhex(PUBLIC_KEY_HEX)?.try_into().map_err(|_| anyhow!("bad public key"))?;
    let sig: [u8; 64] = unhex(&release.signature)?.try_into().map_err(|_| anyhow!("bad signature"))?;
    VerifyingKey::from_bytes(&key)?
        .verify(bytes, &Signature::from_bytes(&sig))
        .map_err(|_| anyhow!("the update isn't signed by VexClient"))
}

fn updates_dir() -> PathBuf {
    config::dir("updates")
}

/// The newest release, if it is newer than this build.
pub async fn check() -> Result<Option<Release>> {
    // Test builds only look for updates when pointed at a test server (VEX_UPDATE_URL).
    if cfg!(debug_assertions) && std::env::var("VEX_UPDATE_URL").is_err() {
        return Ok(None);
    }
    // Debug builds only: VEX_UPDATE_URL points at a test latest.json (e.g. on localhost).
    #[cfg(debug_assertions)]
    let url = std::env::var("VEX_UPDATE_URL").unwrap_or_else(|_| UPDATE_URL.to_string());
    #[cfg(not(debug_assertions))]
    let url = UPDATE_URL.to_string();
    let resp = net::client().get(&url).send().await?;
    // Nothing published yet: there is no newer version.
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        anyhow::bail!("the update server answered {}", resp.status());
    }
    let release: Release = resp.json().await?;
    Ok(if is_newer(&release.version, current()) { Some(release) } else { None })
}

/// Downloads and verifies the release, and remembers it so the next start installs it.
pub async fn download(release: &Release) -> Result<PathBuf> {
    let dir = updates_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("VexClientLauncher-{}.exe", release.version));
    let bytes = match std::fs::read(&path) {
        Ok(b) if verify(&b, release).is_ok() => b,
        _ => {
            let resp = client().get(&release.url).send().await?;
            if !resp.status().is_success() {
                bail!("update download returned {}", resp.status());
            }
            let b = resp.bytes().await?.to_vec();
            verify(&b, release)?;
            std::fs::write(&path, &b)?;
            b
        }
    };
    drop(bytes);
    config::write_json(&dir.join("staged.json"), release)?;
    Ok(path)
}

/// The downloaded exe for this release, if it is still there and passes its signature check.
pub fn staged_file(release: &Release) -> Option<PathBuf> {
    let path = updates_dir().join(format!("VexClientLauncher-{}.exe", release.version));
    let bytes = std::fs::read(&path).ok()?;
    verify(&bytes, release).ok()?;
    Some(path)
}

/// Replaces the running exe with the new one and starts it. Does not return on success.
pub fn install_and_restart(new_exe: &PathBuf) -> Result<()> {
    let exe = std::env::current_exe()?;
    let old = exe.with_extension("old");
    let _ = std::fs::remove_file(&old);
    // Windows lets a running exe be renamed, not overwritten.
    std::fs::rename(&exe, &old)?;
    if let Err(e) = std::fs::copy(new_exe, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(e.into());
    }
    let _ = std::fs::remove_file(updates_dir().join("staged.json"));
    std::process::Command::new(&exe).spawn()?;
    std::process::exit(0);
}

/// The newest published version, asked for at start with a short timeout (None when offline).
fn quick_latest() -> Option<String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    rt.block_on(async {
        let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(4)).build().ok()?;
        let r: Release = c.get(UPDATE_URL).send().await.ok()?.json().await.ok()?;
        Some(r.version)
    })
}

/// On start: delete the previous exe, and install a downloaded update if there is one.
pub fn apply_staged_on_start() {
    // Test builds share the data folder with the installed launcher: they leave its updates alone.
    if cfg!(debug_assertions) {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        // Right after an update the previous exe may still be closing: keep trying for a few seconds.
        let old = exe.with_extension("old");
        if old.exists() {
            std::thread::spawn(move || {
                for _ in 0..20 {
                    if std::fs::remove_file(&old).is_ok() || !old.exists() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            });
        }
    }
    let staged = updates_dir().join("staged.json");
    let Some(release) = config::read_json::<Release>(&staged) else { return };
    if !is_newer(&release.version, current()) {
        let _ = std::fs::remove_file(&staged);
        let _ = std::fs::remove_dir_all(updates_dir());
        return;
    }
    // A newer release may have come out since this one was downloaded: then skip it (the launcher
    // fetches the newest after starting), rather than restarting twice.
    if let Some(latest) = quick_latest() {
        if is_newer(&latest, &release.version) {
            let _ = std::fs::remove_file(&staged);
            return;
        }
    }
    let path = updates_dir().join(format!("VexClientLauncher-{}.exe", release.version));
    match std::fs::read(&path) {
        Ok(bytes) if verify(&bytes, &release).is_ok() => {
            let _ = install_and_restart(&path);
        }
        _ => {
            let _ = std::fs::remove_file(&staged);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn versions_compare() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }

    /// Signs with release-key/private.key (only on the release machine) and checks the exe's public key accepts it.
    #[test]
    fn signature_roundtrip() {
        let Ok(seed) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/release-key/private.key")) else { return };
        let seed: [u8; 32] = unhex(&seed).unwrap().try_into().unwrap();
        let key = SigningKey::from_bytes(&seed);
        let bytes = b"pretend this is an exe".to_vec();
        let release = Release {
            version: "9.9.9".into(),
            sha256: hex(&Sha256::digest(&bytes)),
            signature: hex(&key.sign(&bytes).to_bytes()),
            ..Default::default()
        };
        assert!(verify(&bytes, &release).is_ok());
        let mut tampered = bytes.clone();
        tampered[0] ^= 1;
        assert!(verify(&tampered, &release).is_err());
        let forged = Release { sha256: hex(&Sha256::digest(&tampered)), ..release.clone() };
        assert!(verify(&tampered, &forged).is_err());
    }
}

#[cfg(test)]
mod check_test {
    #[tokio::test]
    #[ignore]
    async fn missing_file_is_up_to_date() {
        println!("check: {:?}", super::check().await.map(|r| r.map(|r| r.version)));
    }
}

#[cfg(test)]
mod tests_notes {
    use super::*;

    #[test]
    fn notes_since_joins_skipped_releases() {
        let rel = Release {
            version: "0.1.7".into(),
            notes: "# What's new\n- seven".into(),
            history: vec![
                PastRelease { version: "0.1.6".into(), notes: "# What's new\n- six".into() },
                PastRelease { version: "0.1.5".into(), notes: "# What's new\n- five".into() },
                PastRelease { version: "0.1.4".into(), notes: "- four".into() },
            ],
            ..Default::default()
        };
        assert_eq!(rel.notes_since("0.1.6"), "# What's new\n- seven");
        assert_eq!(rel.notes_since("0.1.4"), "## 0.1.7\n- seven\n## 0.1.6\n- six\n## 0.1.5\n- five");
    }
}
