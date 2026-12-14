//! HTTP helpers: one shared client, checked downloads, and parallel downloads with progress.

use anyhow::{anyhow, bail, Context, Result};
use futures::StreamExt;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

pub fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("VexClientLauncher/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .expect("http client")
    })
}

pub async fn get_json<T: DeserializeOwned>(url: &str) -> Result<T> {
    let resp = client().get(url).send().await.with_context(|| format!("GET {url}"))?;
    if !resp.status().is_success() {
        bail!("GET {url} returned {}", resp.status());
    }
    Ok(resp.json().await.with_context(|| format!("reading {url}"))?)
}

pub async fn get_text(url: &str) -> Result<String> {
    let resp = client().get(url).send().await.with_context(|| format!("GET {url}"))?;
    if !resp.status().is_success() {
        bail!("GET {url} returned {}", resp.status());
    }
    Ok(resp.text().await?)
}

#[derive(Clone, Debug)]
pub struct Dl {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    sha1_smol::Sha1::from(bytes).digest().to_string()
}

/// Present and the right size (and, when `deep`, the right SHA-1).
pub fn is_current(path: &Path, sha1: Option<&str>, size: Option<u64>, deep: bool) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if let Some(size) = size {
        if meta.len() != size {
            return false;
        }
    }
    if deep {
        if let Some(want) = sha1 {
            return std::fs::read(path).map(|b| sha1_hex(&b).eq_ignore_ascii_case(want)).unwrap_or(false);
        }
    }
    true
}

pub async fn download(dl: &Dl) -> Result<()> {
    if is_current(&dl.path, dl.sha1.as_deref(), dl.size, dl.size.is_none()) {
        return Ok(());
    }
    let mut last = anyhow!("no attempt");
    for attempt in 0..3 {
        match fetch(dl).await {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
        tokio::time::sleep(std::time::Duration::from_millis(500 * (attempt + 1))).await;
    }
    Err(last)
}

async fn fetch(dl: &Dl) -> Result<()> {
    let resp = client().get(&dl.url).send().await.with_context(|| format!("GET {}", dl.url))?;
    if !resp.status().is_success() {
        bail!("GET {} returned {}", dl.url, resp.status());
    }
    let bytes = resp.bytes().await?;
    if let Some(want) = &dl.sha1 {
        let got = sha1_hex(&bytes);
        if !got.eq_ignore_ascii_case(want) {
            bail!("{} failed its checksum", dl.url);
        }
    }
    if let Some(parent) = dl.path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = dl.path.with_extension("part");
    tokio::fs::write(&tmp, &bytes).await?;
    tokio::fs::rename(&tmp, &dl.path).await?;
    Ok(())
}

type Sink = Box<dyn Fn(&str, &str, usize, usize) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

/// Where progress goes: the window once the app is running (any UI), else the console.
/// The sink gets (event, label, done, total); the event is "progress".
pub fn set_sink(f: impl Fn(&str, &str, usize, usize) + Send + Sync + 'static) {
    let _ = SINK.set(Box::new(f));
}

pub fn progress(label: &str, done: usize, total: usize) {
    match SINK.get() {
        Some(f) => f("progress", label, done, total),
        None => println!("[{done}/{total}] {label}"),
    }
}

/// Downloads everything, 16 at a time, reporting progress under `label`.
pub async fn download_all(label: &str, dls: Vec<Dl>) -> Result<()> {
    let total = dls.len();
    let done = std::sync::Arc::new(AtomicUsize::new(0));
    progress(label, 0, total);
    let label = label.to_string();
    let results: Vec<Result<()>> = futures::stream::iter(dls.into_iter())
        .map(|dl| {
            let done = done.clone();
            let label = label.clone();
            async move {
                let r = download(&dl).await;
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                if n % 25 == 0 || n == total {
                    progress(&label, n, total);
                }
                r
            }
        })
        .buffer_unordered(16)
        .collect()
        .await;
    for r in results {
        r?;
    }
    Ok(())
}
