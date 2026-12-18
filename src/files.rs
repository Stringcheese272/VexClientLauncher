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

/// A VexClient clip: an .mp4 in the instance's clips folder.
pub struct Clip {
    pub name: String,
    pub size: u64,
    pub modified: u64,
    /// Length in milliseconds, read from the file's header.
    pub ms: Option<u64>,
}

pub fn clips_dir(inst: &Instance) -> PathBuf {
    inst.game_dir().join("clips")
}

pub fn clips(inst: &Instance) -> Vec<Clip> {
    let dir = clips_dir(inst);
    list_dir(dir.clone(), |n| n.to_ascii_lowercase().ends_with(".mp4"))
        .into_iter()
        .map(|e| Clip { ms: mp4_duration_ms(&dir.join(&e.name)), name: e.name, size: e.size, modified: e.modified })
        .collect()
}

/// The thumbnail VexClient makes for a clip, if it has made one yet.
pub fn clip_thumb(inst: &Instance, name: &str) -> PathBuf {
    clips_dir(inst).join(".thumbnails").join(format!("{name}.jpg"))
}

/// Deletes a clip and its thumbnail.
pub fn delete_clip(inst: &Instance, name: &str) -> Result<()> {
    safe(name)?;
    std::fs::remove_file(clips_dir(inst).join(name))?;
    let _ = std::fs::remove_file(clip_thumb(inst, name));
    Ok(())
}

/// An MP4's length from its moov/mvhd box, without reading the video.
pub fn mp4_duration_ms(path: &std::path::Path) -> Option<u64> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    // Walks the boxes between start and end; returns the body offset and size of the first `want` box.
    let mut find = |f: &mut std::fs::File, mut pos: u64, end: u64, want: &[u8; 4]| -> Option<(u64, u64)> {
        while pos + 8 <= end {
            f.seek(SeekFrom::Start(pos)).ok()?;
            let mut h = [0u8; 8];
            f.read_exact(&mut h).ok()?;
            let mut size = u32::from_be_bytes(h[0..4].try_into().ok()?) as u64;
            let mut head = 8;
            if size == 1 {
                let mut b = [0u8; 8];
                f.read_exact(&mut b).ok()?;
                size = u64::from_be_bytes(b);
                head = 16;
            } else if size == 0 {
                size = end - pos;
            }
            if size < head {
                return None;
            }
            if &h[4..8] == want {
                return Some((pos + head, size - head));
            }
            pos += size;
        }
        None
    };
    let (moov, moov_len) = find(&mut f, 0, len, b"moov")?;
    let (mvhd, _) = find(&mut f, moov, moov + moov_len, b"mvhd")?;
    f.seek(SeekFrom::Start(mvhd)).ok()?;
    let mut b = [0u8; 32];
    f.read_exact(&mut b).ok()?;
    let (scale, dur) = if b[0] == 1 {
        (u32::from_be_bytes(b[20..24].try_into().ok()?) as u64, u64::from_be_bytes(b[24..32].try_into().ok()?))
    } else {
        (u32::from_be_bytes(b[12..16].try_into().ok()?) as u64, u32::from_be_bytes(b[16..20].try_into().ok()?) as u64)
    };
    (scale > 0).then(|| dur * 1000 / scale)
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

#[cfg(test)]
mod clip_tests {
    /// Reads the lengths of the clips in VEX_CLIP_DIR (made with ffmpeg for the test).
    #[test]
    #[ignore]
    fn reads_mp4_lengths() {
        let dir = std::path::PathBuf::from(std::env::var("VEX_CLIP_DIR").unwrap());
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            if e.path().extension().map(|x| x == "mp4").unwrap_or(false) {
                println!("{} -> {:?} ms", e.file_name().to_string_lossy(), super::mp4_duration_ms(&e.path()));
            }
        }
        assert_eq!(super::mp4_duration_ms(&dir.join("notes.txt")), None);
    }
}
