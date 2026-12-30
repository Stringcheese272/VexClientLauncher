//! Cover art, player heads and the small text helpers every page uses (titles, "3h ago", play time).

use crate::app::App;
use crate::auth::Account;
use crate::instances::Instance;
use egui::{Color32, ColorImage, TextureHandle};

pub const COVERS: [&str; 4] = ["covers/cover-1.webp", "covers/cover-2.jpg", "covers/cover-3.jpg", "covers/cover-4.webp"];
pub const EXTRA: [&str; 8] = ["sky-vex.jpg", "sky-aurora.jpg", "sky-synthwave.jpg", "sky-ocean.jpg", "sky-sunset.jpg", "sky-galaxy.jpg", "sky-crimson.jpg", "sky-candy.jpg"];

pub fn default_cover(mc: &str) -> &'static str {
    let fixed = [("1.21.11", 0), ("26.1", 1), ("26.2", 2), ("26.3", 3)];
    for (k, i) in fixed {
        if mc == k || (k.starts_with("26.") && mc.starts_with(&format!("{k}."))) {
            return COVERS[i];
        }
    }
    let mut h: u32 = 0;
    for c in mc.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as u32);
    }
    COVERS[(h % COVERS.len() as u32) as usize]
}

/// The image key for an instance's cover (see `texture`).
pub fn cover_key(i: &Instance) -> String {
    if i.cover.starts_with("file:") {
        return format!("cover:{}|{}", i.id, i.cover);
    }
    if i.cover.is_empty() {
        return format!("asset:{}", default_cover(&i.mc_version));
    }
    format!("asset:{}", i.cover)
}

pub fn texture(app: &mut App, key: &str) -> Option<TextureHandle> {
    if let Some(rest) = key.strip_prefix("cover:") {
        let (id, _) = rest.split_once('|')?;
        let inst = app.instance(id)?.clone();
        let fallback = format!("asset:{}", default_cover(&inst.mc_version));
        let got = app.img.get_with(&app.br, key, false, move || crate::worlds::read_cover(&inst).map_err(|e| e.to_string()).and_then(|u| crate::images::data_url_bytes(&u)));
        if got.is_none() {
            return app.img.get(&app.br, &fallback);
        }
        return got;
    }
    app.img.get(&app.br, key)
}

/// A blurred copy of a background, for glass panels.
pub fn frost(app: &mut App, key: &str) -> Option<TextureHandle> {
    let fk = format!("frost:{key}");
    if let Some(rest) = key.strip_prefix("cover:") {
        let (id, _) = rest.split_once('|')?;
        let inst = app.instance(id)?.clone();
        let def = default_cover(&inst.mc_version).to_string();
        return app.img.get_frost(&app.br, &fk, move || match crate::worlds::read_cover(&inst).map_err(|e| e.to_string()).and_then(|u| crate::images::data_url_bytes(&u)) {
            Ok(b) => Ok(b),
            Err(_) => crate::images::asset(&def).map(|b| b.to_vec()).ok_or_else(|| "missing".to_string()),
        });
    }
    let name = key.strip_prefix("asset:")?.to_string();
    app.img.get_frost(&app.br, &fk, move || crate::images::asset(&name).map(|b| b.to_vec()).ok_or_else(|| "missing".to_string()))
}

pub fn cover(app: &mut App, i: &Instance) -> Option<TextureHandle> {
    let k = cover_key(i);
    texture(app, &k)
}

/// The account's face: from mc-heads for Microsoft accounts, Steve for offline ones.
pub fn head(app: &mut App, acc: Option<&Account>) -> Option<TextureHandle> {
    match acc {
        Some(a) if !a.is_offline() => {
            let url = format!("https://mc-heads.net/avatar/{}/64", a.id);
            app.img.get(&app.br, &url).or_else(|| Some(steve(&app.br.ctx)))
        }
        _ => Some(steve(&app.br.ctx)),
    }
}

fn steve(ctx: &egui::Context) -> TextureHandle {
    static T: std::sync::OnceLock<TextureHandle> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let hair = Color32::from_rgb(0x6b, 0x4a, 0x2f);
        let skin = Color32::from_rgb(0xc6, 0x96, 0x80);
        let mut px = vec![hair; 64];
        for y in 2..8 {
            for x in 0..8 {
                px[y * 8 + x] = skin;
            }
        }
        for (x, y, c) in [(1, 4, Color32::WHITE), (2, 4, Color32::from_rgb(0x4a, 0x3c, 0xb3)), (5, 4, Color32::from_rgb(0x4a, 0x3c, 0xb3)), (6, 4, Color32::WHITE), (3, 6, Color32::from_rgb(0x8a, 0x5a, 0x44)), (4, 6, Color32::from_rgb(0x8a, 0x5a, 0x44))] {
            px[y * 8 + x] = c;
        }
        ctx.load_texture("steve", ColorImage::new([8, 8], px), egui::TextureOptions::NEAREST)
    })
    .clone()
}

pub fn loader_name(i: &Instance) -> &'static str {
    crate::loaders::name(&i.loader)
}
/// "26.3 Fabric"
pub fn title(i: &Instance) -> String {
    format!("{} {}", i.mc_version, loader_name(i))
}
/// "Fabric 26.3" for VexClient instances, the name otherwise.
pub fn title_rev(i: &Instance) -> String {
    if i.vex && i.modpack.is_empty() { format!("{} {}", loader_name(i), i.mc_version) } else { i.name.clone() }
}
pub fn describe(i: &Instance) -> String {
    if !i.modpack.is_empty() {
        return format!("The {} modpack on {} {}.", i.modpack, loader_name(i), i.mc_version);
    }
    if i.vex {
        return format!("VexClient on Fabric {}, with 80+ built-in modules for HUD, visuals and utility, all in one in-game menu.", i.mc_version);
    }
    format!("{} {}.{}", loader_name(i), i.mc_version, if i.loader != "vanilla" && !i.loader.is_empty() { " Add mods from Browse." } else { "" })
}

pub fn fmt_num(n: f64) -> String {
    if n >= 1e6 {
        format!("{:.1}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1}K", n / 1e3)
    } else {
        format!("{}", n as u64)
    }
}

pub fn dur(s: u64) -> String {
    if s < 60 {
        return if s > 0 { "<1m".into() } else { "0m".into() };
    }
    let (h, m) = (s / 3600, (s % 3600) / 60);
    if h > 0 {
        if m > 0 { format!("{h}h {m}m") } else { format!("{h}h") }
    } else {
        format!("{m}m")
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn ago(sec: u64) -> String {
    if sec == 0 {
        return "Never".into();
    }
    let d = now_secs().saturating_sub(sec) as f64;
    if d < 90.0 {
        return "Just now".into();
    }
    if d < 3600.0 {
        return format!("{}m ago", (d / 60.0).round());
    }
    if d < 86400.0 {
        return format!("{}h ago", (d / 3600.0).round());
    }
    if d < 86400.0 * 30.0 {
        return format!("{}d ago", (d / 86400.0).round());
    }
    date(sec)
}

/// Days since 1970 to y-m-d (local time is close enough: dates only).
pub fn ymd(sec: u64) -> (i64, u32, u32) {
    let days = (sec as i64 + local_offset()) / 86400;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn date(sec: u64) -> String {
    let (y, m, d) = ymd(sec);
    format!("{m}/{d}/{y}")
}

/// Seconds east of UTC, from Windows.
pub fn local_offset() -> i64 {
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| {
        #[cfg(windows)]
        unsafe {
            #[repr(C)]
            struct Tzi {
                bias: i32,
                _rest: [u8; 168],
            }
            #[link(name = "kernel32")]
            extern "system" {
                fn GetTimeZoneInformation(tz: *mut Tzi) -> u32;
            }
            let mut tz = Tzi { bias: 0, _rest: [0; 168] };
            let r = GetTimeZoneInformation(&mut tz);
            // daylight bias is in the rest of the struct; read it when in daylight time (r == 2)
            let mut bias = tz.bias;
            if r == 2 {
                let daylight_bias = i32::from_le_bytes([tz._rest[164], tz._rest[165], tz._rest[166], tz._rest[167]]);
                bias += daylight_bias;
            }
            return -(bias as i64) * 60;
        }
        #[allow(unreachable_code)]
        0
    })
}

/// "4:05:12 PM" for notifications.
pub fn clock(t: std::time::SystemTime) -> String {
    let s = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + local_offset();
    let (h, m, sec) = ((s / 3600) % 24, (s / 60) % 60, s % 60);
    let (h12, ap) = if h == 0 { (12, "AM") } else if h < 12 { (h, "AM") } else if h == 12 { (12, "PM") } else { (h - 12, "PM") };
    format!("{h12}:{m:02}:{sec:02} {ap}")
}

pub fn size(b: u64) -> String {
    let b = b as f64;
    if b >= 1048576.0 {
        format!("{:.1} MB", b / 1048576.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{b} B")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_picker_cover_can_be_saved_and_shown() {
        for c in super::COVERS.iter().chain(super::EXTRA.iter()) {
            assert!(crate::worlds::valid_cover(c), "{c} is refused when selected");
            assert!(crate::images::asset(c).is_some(), "{c} is not built into the launcher");
        }
        assert!(!crate::worlds::valid_cover("sky-../../x.jpg"));
    }
}
