//! Settings shared by every instance: Minecraft's options.txt (video, sound, controls and every
//! keybind, mods' included) and VexClient's vex.json. When a game closes, its settings are saved to
//! `<data>/shared`; when an instance starts, they're copied into it. Resource packs stay per
//! instance, since each instance has its own packs folder.
use crate::config;
use crate::instances::{self, Instance};
use std::path::{Path, PathBuf};

/// options.txt keys that belong to one instance and are never shared.
const OWN_KEYS: &[&str] = &["resourcePacks", "incompatibleResourcePacks"];

fn dir() -> PathBuf {
    let d = config::dir("shared");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn read(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn key(line: &str) -> Option<&str> {
    line.split_once(':').map(|(k, _)| k).filter(|k| !k.is_empty())
}

fn version(text: &str) -> Option<i64> {
    text.lines().find_map(|l| l.strip_prefix("version:")).and_then(|v| v.trim().parse().ok())
}

/// `base` with every shareable value from `over`; keys only `over` has are added at the end.
fn merge(base: &str, over: &str) -> Vec<String> {
    let mut vals: Vec<(&str, &str)> = Vec::new();
    for l in over.lines() {
        if let Some(k) = key(l) {
            if k != "version" && !OWN_KEYS.contains(&k) {
                vals.retain(|(o, _)| *o != k);
                vals.push((k, l));
            }
        }
    }
    let mut out = Vec::new();
    let mut used = std::collections::HashSet::new();
    for l in base.lines() {
        match key(l).and_then(|k| vals.iter().find(|(o, _)| *o == k)) {
            Some((k, v)) => {
                used.insert(*k);
                out.push(v.to_string());
            }
            None if !l.trim().is_empty() => out.push(l.to_string()),
            None => {}
        }
    }
    out.extend(vals.iter().filter(|(k, _)| !used.contains(k)).map(|(_, v)| v.to_string()));
    out
}

fn set_version(lines: &mut Vec<String>, v: Option<i64>) {
    lines.retain(|l| !l.starts_with("version:"));
    if let Some(v) = v {
        lines.insert(0, format!("version:{v}"));
    }
}

fn write(p: &Path, text: &str) {
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

const FILES: [&str; 2] = ["options.txt", "vex.json"];

/// When each instance's settings files last matched the shared ones (by modified time), so changes
/// the launcher never saw saved can be found: a game that closed while the launcher was closed, or a
/// PC that restarted with the game open.
fn stamps_path() -> PathBuf {
    dir().join("synced.json")
}

fn stamps() -> std::collections::HashMap<String, Vec<String>> {
    std::fs::read(stamps_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn file_stamps(inst: &Instance) -> Vec<String> {
    let game = inst.game_dir();
    FILES
        .iter()
        .map(|f| mtime(&game.join(f)).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos().to_string()).unwrap_or_default())
        .collect()
}

fn stamp(inst: &Instance) {
    let mut all = stamps();
    all.insert(inst.id.clone(), file_stamps(inst));
    if let Ok(text) = serde_json::to_vec(&all) {
        write(&stamps_path(), &String::from_utf8_lossy(&text));
    }
}

/// Saves the settings of every instance changed since it was last synced, oldest change first, so
/// the newest settings win. An instance never synced counts as changed when its file is newer than
/// the shared one.
fn rescue_unsaved() {
    let shared = dir();
    let all = stamps();
    let mut changed: Vec<(std::time::SystemTime, Instance)> = instances::list()
        .into_iter()
        .filter_map(|i| {
            let game = i.game_dir();
            let newest = FILES.iter().filter_map(|f| mtime(&game.join(f))).max()?;
            let unsaved = match all.get(&i.id) {
                Some(s) => *s != file_stamps(&i),
                None => FILES.iter().any(|f| match (mtime(&game.join(f)), mtime(&shared.join(f))) {
                    (Some(a), Some(b)) => a > b,
                    _ => false,
                }),
            };
            unsaved.then_some((newest, i))
        })
        .collect();
    changed.sort_by_key(|(t, _)| *t);
    for (_, i) in changed {
        save_from(&i);
    }
}

/// Saves an instance's settings as the shared ones (after its game closed).
pub fn save_from(inst: &Instance) {
    let game = inst.game_dir();
    let shared = dir();
    if let Some(mine) = read(&game.join("options.txt")) {
        let path = shared.join("options.txt");
        let mut lines = merge(&read(&path).unwrap_or_default(), &mine);
        // Remember which game version wrote these values, so an older or newer game can convert them.
        set_version(&mut lines, version(&mine));
        write(&path, &(lines.join("\n") + "\n"));
    }
    if let Ok(vex) = std::fs::read(game.join("vex.json")) {
        if serde_json::from_slice::<serde_json::Value>(&vex).is_ok() {
            let _ = std::fs::write(shared.join("vex.json"), vex);
        }
    }
    stamp(inst);
}

/// Copies the shared settings into an instance (before its game starts).
pub fn load_into(inst: &Instance) {
    seed();
    rescue_unsaved();
    let game = inst.game_dir();
    let _ = std::fs::create_dir_all(&game);
    let shared = dir();
    if let Some(sh) = read(&shared.join("options.txt")) {
        let path = game.join("options.txt");
        let mine = read(&path).unwrap_or_default();
        let mut lines = merge(&mine, &sh);
        // Minecraft upgrades settings written by an older version when it reads them, so mark the
        // file with the older of the two versions.
        let v = match (version(&mine), version(&sh)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        set_version(&mut lines, v);
        let text = lines.join("\n") + "\n";
        if text != mine {
            write(&path, &text);
        }
    }
    if let Ok(vex) = std::fs::read(shared.join("vex.json")) {
        let path = game.join("vex.json");
        if std::fs::read(&path).ok().as_deref() != Some(&vex[..]) {
            let _ = std::fs::write(path, vex);
        }
    }
    stamp(inst);
}

/// The first time, start from the instance whose settings were changed most recently, so nobody's
/// keybinds are replaced by a fresh instance's defaults.
fn seed() {
    let shared = dir();
    for file in FILES {
        if shared.join(file).exists() {
            continue;
        }
        let newest = instances::list()
            .into_iter()
            .filter_map(|i| {
                let t = std::fs::metadata(i.game_dir().join(file)).and_then(|m| m.modified()).ok()?;
                Some((t, i))
            })
            .max_by_key(|(t, _)| *t);
        if let Some((_, i)) = newest {
            let src = i.game_dir().join(file);
            if file == "options.txt" {
                if let Some(t) = read(&src) {
                    let mut lines = merge("", &t);
                    set_version(&mut lines, version(&t));
                    write(&shared.join(file), &(lines.join("\n") + "\n"));
                }
            } else {
                let _ = std::fs::copy(&src, shared.join(file));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_packs_and_adds_new_keys() {
        let inst = "version:4440\nfov:0.0\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\nkey_key.jump:key.keyboard.space\n";
        let sh = "version:4671\nfov:0.75\nresourcePacks:[\"vanilla\"]\nkey_key.jump:key.keyboard.c\nkey_key.zoom:key.keyboard.z\n";
        let mut l = merge(inst, sh);
        set_version(&mut l, Some(4440));
        assert_eq!(l, vec![
            "version:4440",
            "fov:0.75",
            "resourcePacks:[\"vanilla\",\"file/A.zip\"]",
            "key_key.jump:key.keyboard.c",
            "key_key.zoom:key.keyboard.z",
        ]);
    }

    #[test]
    fn flow_between_instances() {
        let tmp = std::env::temp_dir().join(format!("vexsharetest-{}", std::process::id()));
        std::env::set_var("USERPROFILE", &tmp);
        std::env::set_var("HOME", &tmp);
        let mk = |id: &str| {
            let i = Instance { id: id.into(), ..Default::default() };
            std::fs::create_dir_all(i.game_dir()).unwrap();
            i.save().unwrap();
            i
        };
        let opts = |i: &Instance| std::fs::read_to_string(i.game_dir().join("options.txt")).unwrap();
        // A: the player's old instance with their binds and a pack switched on
        let a = mk("a");
        std::fs::write(a.game_dir().join("options.txt"), "version:4671\nfov:0.9\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\nkey_key.jump:key.keyboard.c\n").unwrap();
        std::fs::write(a.game_dir().join("vex.json"), "{\"theme\":\"red\"}").unwrap();
        // B: a brand new instance gets A's settings but not A's packs
        let b = mk("b");
        load_into(&b);
        assert_eq!(opts(&b), "version:4671\nfov:0.9\nkey_key.jump:key.keyboard.c\n");
        assert_eq!(std::fs::read_to_string(b.game_dir().join("vex.json")).unwrap(), "{\"theme\":\"red\"}");
        // B (an older game) changes a bind and adds its own pack, then closes
        std::fs::write(b.game_dir().join("options.txt"), "version:4440\nfov:0.9\nresourcePacks:[\"vanilla\",\"file/B.zip\"]\nkey_key.jump:key.keyboard.v\nkey_key.zoom:key.keyboard.z\n").unwrap();
        std::fs::write(b.game_dir().join("vex.json"), "{\"theme\":\"blue\"}").unwrap();
        save_from(&b);
        // A starts again: B's changes arrive, A keeps its own pack, version marks the older writer
        load_into(&a);
        assert_eq!(opts(&a), "version:4440\nfov:0.9\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\nkey_key.jump:key.keyboard.v\nkey_key.zoom:key.keyboard.z\n");
        assert_eq!(std::fs::read_to_string(a.game_dir().join("vex.json")).unwrap(), "{\"theme\":\"blue\"}");
        // A changes a bind, but the launcher never sees it close (closed launcher, or a restart)...
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(a.game_dir().join("options.txt"), "version:4671\nfov:0.9\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\nkey_key.jump:key.keyboard.x\nkey_key.zoom:key.keyboard.z\n").unwrap();
        // ...so starting B or A again still keeps that change instead of the old shared one.
        load_into(&b);
        assert!(opts(&b).contains("key_key.jump:key.keyboard.x"), "{}", opts(&b));
        load_into(&a);
        assert!(opts(&a).contains("key_key.jump:key.keyboard.x"), "{}", opts(&a));
        // Nothing changed since: B's next start doesn't bring back anything older.
        load_into(&b);
        assert!(opts(&b).contains("key_key.jump:key.keyboard.x"), "{}", opts(&b));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
