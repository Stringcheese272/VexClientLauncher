//! The launcher's line icons (the same 24x24 strokes the old UI used), rasterised once per size with resvg.

use egui::{Color32, Pos2, Rect, TextureHandle, Vec2};
use std::collections::HashMap;

pub fn svg(name: &str) -> &'static str {
    match name {
        "file" => r#"<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6"/>"#,
        "folder" => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#,
        "gear" => r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-2.82 1.17V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-2.820-1.17l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 3.29 14H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.17-2.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 10 3.09V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 2.82 1.17l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 20.91 10H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#,
        "edit" => r#"<path d="M12 20h9M16.5 3.5a2.1 2.1 0 1 1 3 3L7 19l-4 1 1-4z"/>"#,
        "mem" => r#"<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M9 9h6v6H9zM9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"/>"#,
        "java" => r#"<path d="M4 17V7l8-4 8 4v10l-8 4z"/><path d="M12 12v9M4 7l8 5 8-5"/>"#,
        "screen" => r#"<rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>"#,
        "image" => r#"<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.1-3.1a2 2 0 0 0-2.8 0L6 21"/>"#,
        "layers" => r#"<path d="M12 2 2 7l10 5 10-5z"/><path d="m2 17 10 5 10-5M2 12l10 5 10-5"/>"#,
        "refresh" => r#"<path d="M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5"/>"#,
        "plus" => r#"<path d="M12 5v14M5 12h14"/>"#,
        "check" => r#"<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>"#,
        "tick" => r#"<path d="m5 12 5 5 9-10"/>"#,
        "dl" => r#"<path d="M12 3v12m0 0-4-4m4 4 4-4M4 21h16"/>"#,
        "modrinth" => r#"<circle cx="12" cy="12" r="9"/><path d="M8 13.5c1 2 3 3 5 2.5M15.5 8.5A5 5 0 0 0 7.2 11"/>"#,
        "warn" => r#"<path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01"/>"#,
        "globe" => r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>"#,
        "x" => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        "dots" => r#"<circle cx="5" cy="5" r="1"/><circle cx="12" cy="5" r="1"/><circle cx="19" cy="5" r="1"/><circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="19" r="1"/><circle cx="12" cy="19" r="1"/><circle cx="19" cy="19" r="1"/>"#,
        "list" => r#"<path d="M3 6h18M3 12h12M3 18h8"/>"#,
        "rows" => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 10h18"/>"#,
        "search" => r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#,
        "left" => r#"<path d="m15 18-6-6 6-6"/>"#,
        "right" => r#"<path d="m9 18 6-6-6-6"/>"#,
        "first" => r#"<path d="m11 17-5-5 5-5M18 17l-5-5 5-5"/>"#,
        "last" => r#"<path d="m13 17 5-5-5-5M6 17l5-5-5-5"/>"#,
        "back" => r#"<path d="M19 12H5M12 19l-7-7 7-7"/>"#,
        "chev" => r#"<path d="m6 9 6 6 6-6"/>"#,
        "chevup" => r#"<path d="m18 15-6-6-6 6"/>"#,
        "friends" => r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.870M16 3.13a4 4 0 0 1 0 7.75"/>"#,
        "bell" => r#"<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>"#,
        "min" => r#"<path d="M5 12h14"/>"#,
        "max" => r#"<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>"#,
        "sliders" => r#"<path d="M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4"/>"#,
        "news" => r#"<path d="M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-4 0v-9c0-1.1.9-2 2-2h2"/><path d="M18 14h-8M15 18h-5M10 6h8v4h-8z"/>"#,
        "sort" => r#"<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>"#,
        "import" => r#"<path d="M12 3v12M7 10l5 5 5-5M5 21h14"/>"#,
        "group" => r#"<rect x="3" y="3" width="18" height="18" rx="3"/><path d="M12 8v8M8 12h8"/>"#,
        "play" => r#"<path d="M7 4v16l13-8z"/>"#,
        "books" => r#"<path d="M4 19V5a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1zM9 19V7a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1zM14.5 7.3l2.9-.8a1 1 0 0 1 1.2.7l2.6 10.6a1 1 0 0 1-.7 1.2l-2.9.8a1 1 0 0 1-1.2-.7L13.8 8.5a1 1 0 0 1 .7-1.2z"/>"#,
        "pause" => r#"<path d="M6 4h4v16H6zM14 4h4v16h-4z"/>"#,
        "prev" => r#"<path d="M19 20 9 12l10-8zM5 19V5"/>"#,
        "next" => r#"<path d="m5 4 10 8-10 8zM19 5v14"/>"#,
        "vol" => r#"<path d="M11 5 6 9H2v6h4l5 4zM15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/>"#,
        "vol-off" => r#"<path d="M11 5 6 9H2v6h4l5 4zM22 9l-6 6M16 9l6 6"/>"#,
        "stop" => r#"<rect x="6" y="6" width="12" height="12" rx="2"/>"#,
        "open" => r#"<path d="M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#,
        "move" => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="m12 11 3 3-3 3M9 14h6"/>"#,
        "github" => r#"<path stroke="none" d="M12 .5C5.65.5.5 5.65.5 12a11.5 11.5 0 0 0 7.86 10.92c.58.1.79-.25.79-.56v-2c-3.2.7-3.87-1.37-3.87-1.37-.52-1.33-1.28-1.69-1.28-1.69-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.7 1.26 3.36.96.1-.75.4-1.26.73-1.55-2.56-.29-5.25-1.28-5.25-5.69 0-1.26.45-2.29 1.19-3.1-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.84 1.19 3.1 0 4.42-2.7 5.39-5.27 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5z"/>"#,
        "discord" => r#"<path stroke="none" d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.865-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.74 19.74 0 0 0 3.677 4.37a.07.07 0 0 0-.032.028C.533 9.046-.32 13.58.099 18.058a.082.082 0 0 0 .031.056 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.042-.106 13.1 13.1 0 0 1-1.872-.892.077.077 0 0 1-.008-.128c.126-.094.252-.192.372-.291a.074.074 0 0 1 .078-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.3 12.3 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.84 19.84 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.03zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/>"#,
        "cheese" => r#"<path d="M3 18v-6.5L15 6l6 5.5V18zM3 11.5h18"/><circle cx="8" cy="15" r="1.3"/><circle cx="15" cy="15.5" r="1"/><circle cx="12.5" cy="9" r=".9"/>"#,
        "dots-v" => r#"<path d="M12 5h.01M12 12h.01M12 19h.01"/>"#,
        "box" => r#"<path d="M21 8 12 3 3 8v8l9 5 9-5zM3 8l9 5 9-5M12 13v8"/>"#,
        "trash" => r#"<path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14"/>"#,
        "out" => r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9"/>"#,
        "hat" => r#"<path d="m2 17 3-11 5 5 2-6 2 6 5-5 3 11z"/><path d="M2 20h20"/>"#,
        "wings" => r#"<path d="M12 8C9 3 3 3 2 6c2 0 4 1 5 3-2 0-4 1-5 3 2 0 4 1 5 3-1 1-2 3-1 5 3-1 6-5 6-12z"/><path d="M12 8c3-5 9-5 10-2-2 0-4 1-5 3 2 0 4 1 5 3-2 0-4 1-5 3 1 1 2 3 1 5-3-1-6-5-6-12z"/>"#,
        "pet" => r#"<circle cx="5.5" cy="10" r="2"/><circle cx="9.5" cy="5.5" r="2"/><circle cx="14.5" cy="5.5" r="2"/><circle cx="18.5" cy="10" r="2"/><path d="M12 12c-3 0-6 4-6 6.5S8 21 12 19.5c4 1.5 6 1 6-1.5S15 12 12 12z"/>"#,
        "cape" => r#"<path d="M6 3h12l1 18-7-3-7 3z"/>"#,
        "bolt" => r#"<path d="M13 2 3 14h9l-1 8 10-12h-9z"/>"#,
        "pic" => r#"<path d="M20.4 14.5 16 10 4 20"/><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/>"#,
        "grid4" => r#"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>"#,
        "user" => r#"<path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>"#,
        "info" => r#"<circle cx="12" cy="12" r="9"/><path d="M12 16v-4M12 8h.01"/>"#,
        "clock" => r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
        "world" => r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>"#,
        "link" => r#"<path d="M7 17 17 7M8 7h9v9"/>"#,
        "coin" => r#"<circle cx="12" cy="12" r="9"/>"#,
        "src-modrinth" => r#"<path d="M12 2 3 7v10l9 5 9-5V7z"/>"#,
        "src-curseforge" => r#"<path d="M4 8h16l-2 5h-5l1 5H9l1-5H6z"/>"#,
        "src-prism" => r#"<path d="M12 2 2 20h20z"/>"#,
        "src-one" => r#"<path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z"/>"#,
        "src-at" => r#"<path d="M3 12h18M12 3v18"/>"#,
        "src-mc" => r#"<path d="M4 4h16v16H4z"/>"#,
        _ => r#"<circle cx="12" cy="12" r="9"/>"#,
    }
}

#[derive(Default)]
pub struct Icons {
    cache: HashMap<(String, u32, u32), TextureHandle>,
}

impl Icons {
    /// The icon as a white texture `px` pixels square (tint it when painting).
    pub fn tex(&mut self, ctx: &egui::Context, name: &str, px: u32, stroke_w: f32) -> TextureHandle {
        self.tex_markup(ctx, name, svg(name), px, stroke_w)
    }

    pub fn tex_markup(&mut self, ctx: &egui::Context, name: &str, markup: &str, px: u32, stroke_w: f32) -> TextureHandle {
        let key = (name.to_string(), px, (stroke_w * 10.0) as u32);
        if let Some(t) = self.cache.get(&key) {
            return t.clone();
        }
        let filled = matches!(name, "play" | "coin" | "pause" | "prev" | "next" | "discord" | "github");
        let doc = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="{px}" height="{px}" fill="{}" stroke="white" stroke-width="{stroke_w}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            if filled { "white" } else { "none" },
            markup
        );
        let img = rasterize(&doc, px).unwrap_or_else(|| egui::ColorImage::new([px as usize, px as usize], vec![Color32::TRANSPARENT; (px * px) as usize]));
        let t = ctx.load_texture(format!("icon-{name}-{px}"), img, egui::TextureOptions::LINEAR);
        self.cache.insert(key, t.clone());
        t
    }

    /// Paints the icon centred in `rect` at `size` points.
    pub fn paint(&mut self, p: &egui::Painter, name: &str, center: Pos2, size: f32, color: Color32) {
        self.paint_w(p, name, center, size, color, 2.0)
    }

    pub fn paint_w(&mut self, p: &egui::Painter, name: &str, center: Pos2, size: f32, color: Color32, stroke_w: f32) {
        let ppp = p.ctx().pixels_per_point();
        let px = (size * ppp).round().max(8.0) as u32;
        let t = self.tex(p.ctx(), name, px, stroke_w);
        let r = Rect::from_center_size(center, Vec2::splat(size));
        p.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), color);
    }
}

pub fn rasterize(doc: &str, px: u32) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_str(doc, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    let s = px as f32 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pixmap.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

static ICONS: std::sync::OnceLock<std::sync::Mutex<Icons>> = std::sync::OnceLock::new();

/// Paints a named icon centred at `center`, `size` points square.
pub fn paint(p: &egui::Painter, name: &str, center: Pos2, size: f32, color: Color32) {
    ICONS.get_or_init(Default::default).lock().unwrap().paint(p, name, center, size, color)
}

pub fn paint_w(p: &egui::Painter, name: &str, center: Pos2, size: f32, color: Color32, stroke_w: f32) {
    ICONS.get_or_init(Default::default).lock().unwrap().paint_w(p, name, center, size, color, stroke_w)
}

/// Paints icon markup that isn't in the list above (module icons), cached under `key`.
pub fn paint_markup(p: &egui::Painter, key: &str, markup: &str, center: Pos2, size: f32, color: Color32) {
    let ppp = p.ctx().pixels_per_point();
    let px = (size * ppp).round().max(8.0) as u32;
    let t = ICONS.get_or_init(Default::default).lock().unwrap().tex_markup(p.ctx(), key, markup, px, 2.0);
    let r = Rect::from_center_size(center, Vec2::splat(size));
    p.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), color);
}
