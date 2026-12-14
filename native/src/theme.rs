//! The launcher's look: the same colours, fonts and shapes as the old web UI (app.css), drawn natively.

use egui::{epaint, Color32, CornerRadius, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0).round() as u8)
}
pub fn white(a: f32) -> Color32 {
    rgba(255, 255, 255, a)
}
pub fn black(a: f32) -> Color32 {
    rgba(0, 0, 0, a)
}

pub const BG: Color32 = rgb(0x10, 0x15, 0x1c);
pub const SURFACE: Color32 = rgb(0x15, 0x1b, 0x23);
pub const CARD: Color32 = rgb(0x17, 0x1d, 0x26);
pub const CARD_H: Color32 = rgb(0x1c, 0x23, 0x30);
pub const FG: Color32 = rgb(0xf2, 0xf4, 0xf8);
pub const FG2: Color32 = rgb(0xc4, 0xca, 0xd4);
pub const MUTED: Color32 = rgb(0x7d, 0x86, 0x96);
pub const ACCENT: Color32 = rgb(0x97, 0xd3, 0xf7);
pub const ACCENT_H: Color32 = rgb(0xb9, 0xe3, 0xfb);
pub const ON_ACCENT: Color32 = rgb(0x0b, 0x1b, 0x26);
pub const ACCENT_TEXT: Color32 = rgb(0xbf, 0xe6, 0xfc);
pub const GREEN: Color32 = rgb(0x2f, 0xcf, 0x7c);
pub const RED: Color32 = rgb(0xf0, 0x44, 0x4f);
pub const YELLOW: Color32 = rgb(0xff, 0xc2, 0x4b);
pub const PINK: Color32 = rgb(0xff, 0x8a, 0x98);
pub fn line() -> Color32 {
    white(0.07)
}
pub fn line2() -> Color32 {
    white(0.12)
}
pub fn accent_soft() -> Color32 {
    rgba(151, 211, 247, 0.16)
}

/// Font weights. 400 is egui's Proportional family; the rest are named families.
#[derive(Clone, Copy)]
pub enum W {
    Regular,
    Medium,
    Semi,
    Bold,
    Black,
}
pub fn font(size: f32, w: W) -> FontId {
    let fam = match w {
        W::Regular => FontFamily::Proportional,
        W::Medium => FontFamily::Name("medium".into()),
        W::Semi => FontFamily::Name("semi".into()),
        W::Bold => FontFamily::Name("bold".into()),
        W::Black => FontFamily::Name("black".into()),
    };
    FontId::new(size, fam)
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Segoe UI Variable Display, the font the old UI ended up with (Poppins isn't installed on Windows),
/// at the CSS weights. Its weight axis stops at 700, like the browser. Older Windows: the Segoe UI files.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
    let load = |f: &str| std::fs::read(dir.join(f)).ok();
    let var: Option<&'static [u8]> = load("SegUIVar.ttf").map(|d| &*Box::leak(d.into_boxed_slice()));
    let sym = load("seguisym.ttf");
    if let Some(d) = sym {
        defs.font_data.insert("vex-sym".into(), egui::FontData::from_owned(d).into());
    }
    let base: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut fam = |name: &str, wght: f32, old: &str, old2: &str| -> Vec<String> {
        let key = format!("vex-{name}");
        let data = match var {
            Some(v) => Some(egui::FontData::from_static(v).tweak(egui::FontTweak { coords: egui::epaint::text::VariationCoords::new([(b"wght", wght), (b"opsz", 36.0)]), y_offset_factor: -0.1, ..Default::default() })),
            None => load(old).or_else(|| load(old2)).map(egui::FontData::from_owned),
        };
        let mut list = Vec::new();
        if let Some(d) = data {
            defs.font_data.insert(key.clone(), d.into());
            list.push(key);
        }
        if defs.font_data.contains_key("vex-sym") {
            list.push("vex-sym".into());
        }
        list.extend(base.iter().filter(|f| !f.starts_with("vex-")).cloned());
        list
    };
    let regular = fam("regular", 400.0, "segoeui.ttf", "arial.ttf");
    let medium = fam("medium", 500.0, "seguisb.ttf", "segoeui.ttf");
    let semi = fam("semi", 600.0, "seguisb.ttf", "segoeuib.ttf");
    let bold = fam("bold", 700.0, "segoeuib.ttf", "arialbd.ttf");
    let black = fam("black", 700.0, "segoeuib.ttf", "arialbd.ttf");
    defs.families.insert(FontFamily::Proportional, regular);
    defs.families.insert(FontFamily::Name("medium".into()), medium);
    defs.families.insert(FontFamily::Name("semi".into()), semi);
    defs.families.insert(FontFamily::Name("bold".into()), bold);
    defs.families.insert(FontFamily::Name("black".into()), black);
    if let Some(d) = load("CascadiaMono.ttf").or_else(|| load("consola.ttf")) {
        defs.font_data.insert("vex-mono".into(), egui::FontData::from_owned(d).into());
        defs.families.entry(FontFamily::Monospace).or_default().insert(0, "vex-mono".into());
    }
    ctx.set_fonts(defs);
}

pub fn install_style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.global_style_mut(|s| {
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = SURFACE;
        s.visuals.extreme_bg_color = white(0.04);
        s.visuals.override_text_color = Some(FG);
        s.visuals.selection.bg_fill = rgba(151, 211, 247, 0.35);
        s.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        s.visuals.text_cursor.stroke = Stroke::new(1.5, ACCENT);
        s.visuals.widgets.inactive.bg_fill = white(0.05);
        s.visuals.widgets.inactive.weak_bg_fill = white(0.05);
        s.visuals.widgets.hovered.bg_fill = white(0.09);
        s.visuals.widgets.hovered.weak_bg_fill = white(0.09);
        s.visuals.widgets.active.bg_fill = white(0.12);
        s.visuals.widgets.active.weak_bg_fill = white(0.12);
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, line());
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, line2());
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, white(0.22));
        s.visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active, &mut s.visuals.widgets.open] {
            w.corner_radius = CornerRadius::same(9);
            w.fg_stroke = Stroke::new(1.0, FG);
        }
        s.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, FG2);
        s.visuals.slider_trailing_fill = true;
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.bar_width = 6.0;
        s.spacing.scroll.floating_allocated_width = 0.0;
        s.text_styles.insert(egui::TextStyle::Body, font(14.0, W::Regular));
        s.text_styles.insert(egui::TextStyle::Button, font(13.0, W::Medium));
        s.text_styles.insert(egui::TextStyle::Small, font(12.0, W::Regular));
        s.text_styles.insert(egui::TextStyle::Monospace, mono(12.0));
        s.interaction.tooltip_delay = 0.4;
        // a launcher, not a document: text can't be highlighted
        s.interaction.selectable_labels = false;
        s.animation_time = 0.18;
        s.visuals.popup_shadow = egui::Shadow { offset: [0, 20], blur: 50, spread: 0, color: black(0.5) };
        s.visuals.window_shadow = egui::Shadow { offset: [0, 30], blur: 80, spread: 0, color: black(0.55) };
        s.visuals.window_stroke = Stroke::new(1.0, line2());
        s.visuals.menu_corner_radius = CornerRadius::same(12);
        s.visuals.window_corner_radius = CornerRadius::same(14);
    });
}

// ---------- painting helpers ----------

/// A linear gradient over a rect: `stops` are (0..1 position, colour); vertical goes top to bottom.
pub fn gradient(p: &Painter, rect: Rect, vertical: bool, stops: &[(f32, Color32)]) {
    if stops.len() < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    for (i, (t, c)) in stops.iter().enumerate() {
        let (a, b) = if vertical {
            let y = rect.top() + rect.height() * t;
            (Pos2::new(rect.left(), y), Pos2::new(rect.right(), y))
        } else {
            let x = rect.left() + rect.width() * t;
            (Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()))
        };
        mesh.colored_vertex(a, *c);
        mesh.colored_vertex(b, *c);
        if i > 0 {
            let k = (i as u32) * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// A soft drop shadow under a rounded rect (CSS box-shadow).
pub fn shadow(p: &Painter, rect: Rect, radius: f32, offset_y: f32, blur: f32, color: Color32) {
    let s = epaint::Shadow { offset: [0, offset_y as i8], blur: blur.min(255.0) as u8, spread: 0, color };
    p.add(s.as_shape(rect, CornerRadius::same(radius as u8)));
}

/// A rounded box with fill and a 1px border inside it.
pub fn boxed(p: &Painter, rect: Rect, radius: f32, fill: Color32, border: Color32) {
    p.rect(rect, CornerRadius::same(radius as u8), fill, Stroke::new(1.0, border), StrokeKind::Inside);
}

/// Text with a dark shadow behind it, for text over pictures.
pub fn text_shadowed(p: &Painter, pos: Pos2, anchor: egui::Align2, text: &str, f: FontId, color: Color32) -> Rect {
    // text-shadow: 0 2px 10px rgba(0,0,0,.6)
    let g = p.layout_no_wrap(text.to_string(), f.clone(), color);
    let r = anchor.anchor_size(pos, g.size());
    soft_shadow(p, r.min, &g, 2.0, 10.0, 0.6 * (color.a() as f32 / 255.0));
    p.galley(r.min, g, color);
    r
}

/// A blurred CSS text-shadow: copies of the text spread over a disc, faint enough to add up to `alpha`.
pub fn soft_shadow(p: &Painter, at: Pos2, g: &std::sync::Arc<egui::Galley>, dy: f32, blur: f32, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let mut pts = vec![(0.0f32, 0.0f32)];
    for (ring, n) in [(0.2f32, 6), (0.4, 10), (0.6, 14)] {
        for k in 0..n {
            let ang = k as f32 / n as f32 * std::f32::consts::TAU + ring;
            pts.push((ang.cos() * blur * ring, ang.sin() * blur * ring));
        }
    }
    let per = 1.0 - (1.0 - alpha.min(0.95)).powf(1.0 / (pts.len() as f32 * 0.45));
    for (dx, ddy) in pts {
        p.galley_with_override_text_color(at + Vec2::new(dx, dy + ddy), g.clone(), black(per));
    }
}

/// Draws a texture over `rect` the way CSS `background: center/cover` does.
pub fn cover_uv(tex: Vec2, rect: Rect) -> Rect {
    let ar_t = tex.x / tex.y.max(1.0);
    let ar_r = rect.width() / rect.height().max(1.0);
    if ar_t > ar_r {
        let w = ar_r / ar_t;
        Rect::from_min_max(Pos2::new(0.5 - w / 2.0, 0.0), Pos2::new(0.5 + w / 2.0, 1.0))
    } else {
        let h = ar_t / ar_r;
        Rect::from_min_max(Pos2::new(0.0, 0.5 - h / 2.0), Pos2::new(1.0, 0.5 + h / 2.0))
    }
}

/// An image laid over a rounded rect, cropped like `background-size: cover`, optionally zoomed.
pub fn cover_image(p: &Painter, tex: &egui::TextureHandle, rect: Rect, radius: f32, zoom: f32, tint: Color32) {
    let uv = cover_uv(tex.size_vec2(), rect);
    let uv = if zoom > 1.0 { Rect::from_center_size(uv.center(), uv.size() / zoom) } else { uv };
    let shape = epaint::RectShape::filled(rect, CornerRadius::same(radius as u8), tint).with_texture(tex.id(), uv);
    p.add(shape);
}

/// CSS cubic-bezier(x1, y1, x2, y2) at time t.
fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    let c = |a: f32, b: f32, s: f32| 3.0 * a * s * (1.0 - s) * (1.0 - s) + 3.0 * b * s * s * (1.0 - s) + s * s * s;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if c(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    c(y1, y2, (lo + hi) / 2.0)
}

/// The old UI's `--ease`: cubic-bezier(0.22, 1, 0.36, 1).
pub fn ease_out(t: f32) -> f32 {
    bezier(0.22, 1.0, 0.36, 1.0, t)
}

/// CSS `ease`, for plain fades.
pub fn ease_css(t: f32) -> f32 {
    bezier(0.25, 0.1, 0.25, 1.0, t)
}

/// A CSS transition on a number: when `target` changes, glide from where it is now with `--ease`.
pub fn tween(ctx: &egui::Context, id: egui::Id, target: f32, secs: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let st = ctx.data_mut(|d| d.get_temp::<(f32, f32, f64, f32)>(id));
    let (from, to, start, cur) = match st {
        None => (target, target, now, target),
        Some((from, to, start, _)) => {
            let k = ease_out(((now - start) / secs as f64) as f32);
            let cur = from + (to - from) * k;
            if (to - target).abs() > 0.01 {
                (cur, target, now, cur)
            } else {
                (from, to, start, cur)
            }
        }
    };
    ctx.data_mut(|d| d.insert_temp(id, (from, to, start, cur)));
    if now - start < secs as f64 {
        ctx.request_repaint();
    }
    cur
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}
