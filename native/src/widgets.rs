//! Controls styled like the old UI's CSS: buttons, search boxes, tab bars with a sliding underline,
//! segmented toggles, chips, badges and dropdowns.

use crate::icons;
use crate::theme::*;
use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

pub fn hover_t(ui: &Ui, id: Id, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time_and_easing(id.with("hov"), on, 0.15, crate::theme::ease_out)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Normal,
    Primary,
    Danger,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    Sm,
    Md,
    Big,
}

/// `.btn`: an optional icon and a label.
pub fn btn(ui: &mut Ui, label: &str, icon: Option<&str>, kind: Kind, size: Size, enabled: bool) -> Response {
    let (pad, fs, r, isz) = match size {
        Size::Sm => (Vec2::new(10.0, 5.0), 12.0, 7.0, 13.0),
        Size::Md => (Vec2::new(15.0, 8.0), 13.0, 9.0, 15.0),
        Size::Big => (Vec2::new(40.0, 10.0), 16.0, 10.0, 17.0),
    };
    let f = font(fs, if kind == Kind::Normal { W::Medium } else { W::Semi });
    let g = ui.painter().layout_no_wrap(label.to_string(), f.clone(), FG);
    let iw = if icon.is_some() { isz + 7.0 } else { 0.0 };
    let size_v = Vec2::new(g.size().x + iw + pad.x * 2.0, (g.size().y.max(isz) + pad.y * 2.0).max(match size {
        Size::Sm => 28.0,
        Size::Md => 36.0,
        Size::Big => 44.0,
    }));
    let (rect, resp) = ui.allocate_exact_size(size_v, if enabled { Sense::click() } else { Sense::hover() });
    paint_btn(ui, rect, &resp, label, icon, kind, f, r, isz, enabled);
    if enabled {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Paints a `.btn` into a given rect (for buttons that must fill a width).
#[allow(clippy::too_many_arguments)]
pub fn paint_btn(ui: &Ui, rect: Rect, resp: &Response, label: &str, icon: Option<&str>, kind: Kind, f: egui::FontId, r: f32, isz: f32, enabled: bool) {
    let t = hover_t(ui, resp.id, resp.hovered() && enabled);
    let press = if resp.is_pointer_button_down_on() && enabled { 0.96 } else { 1.0 };
    let rect = Rect::from_center_size(rect.center(), rect.size() * press);
    let p = ui.painter();
    let alpha = if enabled { 1.0 } else { 0.5 };
    let (fill, border, fg) = match kind {
        Kind::Normal => (lerp_color(white(0.05), white(0.09), t), line2(), FG),
        Kind::Primary => (lerp_color(ACCENT, ACCENT_H, t), Color32::TRANSPARENT, ON_ACCENT),
        Kind::Danger => (lerp_color(RED, rgb(0xff, 0x5a, 0x64), t), Color32::TRANSPARENT, Color32::WHITE),
    };
    if kind == Kind::Primary && t > 0.0 && enabled {
        shadow(p, rect.translate(Vec2::new(0.0, 2.0)), r, 6.0, 22.0, rgba(151, 211, 247, 0.45 * t));
    }
    p.rect(rect, CornerRadius::same(r as u8), fill.gamma_multiply(alpha), Stroke::new(1.0, border), StrokeKind::Inside);
    let g = p.layout_no_wrap(label.to_string(), f, fg.gamma_multiply(if enabled { 1.0 } else { 0.7 }));
    let iw = if icon.is_some() { isz + 7.0 } else { 0.0 };
    let x0 = rect.center().x - (g.size().x + iw) / 2.0;
    if let Some(ic) = icon {
        icons::paint(p, ic, Pos2::new(x0 + isz / 2.0, rect.center().y), isz, fg);
    }
    p.galley_with_override_text_color(Pos2::new(x0 + iw, rect.center().y - g.size().y / 2.0), g, fg);
}

/// `.sq-btn`: a square icon button with a border (42px, or 34px when small).
pub fn sq_btn(ui: &mut Ui, icon: &str, small: bool, tip: &str) -> Response {
    let s = if small { 34.0 } else { 42.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(s), Sense::click());
    let t = hover_t(ui, resp.id, resp.hovered());
    let p = ui.painter();
    let r = if small { 8.0 } else { 10.0 };
    p.rect(rect, CornerRadius::same(r as u8), lerp_color(white(0.04), white(0.09), t), Stroke::new(1.0, line2()), StrokeKind::Inside);
    icons::paint(p, icon, rect.center(), if small { 15.0 } else { 18.0 }, lerp_color(FG2, FG, t));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// `.ghost-ic` / `.tb-ic`: a borderless icon button that lights up on hover.
pub fn ghost_ic(ui: &mut Ui, icon: &str, size: f32, icon_size: f32, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_ghost(ui, rect, &resp, icon, icon_size, FG2);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

pub fn paint_ghost(ui: &Ui, rect: Rect, resp: &Response, icon: &str, icon_size: f32, color: Color32) {
    let t = hover_t(ui, resp.id, resp.hovered());
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(8), white(0.08 * t));
    }
    icons::paint(p, icon, rect.center(), icon_size, lerp_color(color, FG, t));
}

/// `.search`: a magnifier and a borderless text field in a rounded box.
pub fn search(ui: &mut Ui, text: &mut String, hint: &str, width: f32, height: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let id = ui.id().with(("search", hint));
    let focused = ui.memory(|m| m.focused()) == Some(id);
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(9), white(0.04), Stroke::new(1.0, if focused { ACCENT } else { line2() }), StrokeKind::Inside);
    icons::paint(p, "search", Pos2::new(rect.left() + 11.0 + 7.0, rect.center().y), 14.0, MUTED);
    let inner = Rect::from_min_max(Pos2::new(rect.left() + 34.0, rect.top()), Pos2::new(rect.right() - 8.0, rect.bottom()));
    let edit = egui::TextEdit::singleline(text).id(id).hint_text(egui::RichText::new(hint).color(MUTED)).frame(egui::Frame::NONE).font(font(13.0, W::Regular)).vertical_align(egui::Align::Center).desired_width(inner.width());
    ui.place(inner, edit)
}

/// A plain text field styled like the old inputs.
pub fn input(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    input_at(ui, rect, text, hint)
}

pub fn input_at(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str) -> Response {
    let id = ui.id().with(("input", rect.min.x as i32, rect.min.y as i32, hint));
    let focused = ui.memory(|m| m.focused()) == Some(id);
    ui.painter().rect(rect, CornerRadius::same(9), white(0.04), Stroke::new(1.0, if focused { ACCENT } else { line2() }), StrokeKind::Inside);
    let inner = rect.shrink2(Vec2::new(12.0, 0.0));
    let edit = egui::TextEdit::singleline(text).id(id).hint_text(egui::RichText::new(hint).color(MUTED)).frame(egui::Frame::NONE).font(font(13.0, W::Regular)).vertical_align(egui::Align::Center).desired_width(inner.width());
    ui.place(inner, edit)
}

/// `.ul`: underline tabs with an underline that slides to the active one. Returns the clicked key.
pub fn ul_tabs(ui: &mut Ui, id: &str, items: &[(&str, &str)], current: &str, pad_y: f32) -> Option<String> {
    let mut clicked = None;
    let mut active_rect = None;
    let start = ui.cursor().min;
    let h = 14.0 + pad_y * 2.0 + 4.0;
    let mut x = start.x;
    for (key, label) in items {
        let on = *key == current;
        let f = font(14.0, if on { W::Semi } else { W::Medium });
        let g = ui.painter().layout_no_wrap(label.to_string(), f, FG);
        let r = Rect::from_min_size(Pos2::new(x, start.y), Vec2::new(g.size().x, h));
        let resp = ui.interact(r, ui.id().with((id, *key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let t = hover_t(ui, resp.id, resp.hovered());
        let col = if on { FG } else { lerp_color(MUTED, FG, t) };
        ui.painter().galley_with_override_text_color(Pos2::new(x, r.center().y - g.size().y / 2.0), g.clone(), col);
        if resp.clicked() && !on {
            clicked = Some(key.to_string());
        }
        if on {
            active_rect = Some(r);
        }
        x += g.size().x + 26.0;
    }
    ui.allocate_rect(Rect::from_min_max(start, Pos2::new(x - 26.0, start.y + h)), Sense::hover());
    if let Some(r) = active_rect {
        let ctx = ui.ctx();
        let l = crate::theme::tween(ctx, Id::new((id, "ul-l")), r.left(), 0.3);
        let w = crate::theme::tween(ctx, Id::new((id, "ul-w")), r.width(), 0.3);
        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(l, r.bottom() - 2.0), Vec2::new(w, 2.0)), CornerRadius::same(1), FG);
    }
    clicked
}

/// `.seg.icons`: a small group of icon toggles.
pub fn seg_icons(ui: &mut Ui, id: &str, items: &[(&str, &str, &str)], current: &str) -> Option<String> {
    let n = items.len() as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(n * 28.0 + (n - 1.0) * 2.0 + 6.0, 34.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(9), white(0.04), Stroke::new(1.0, line2()), StrokeKind::Inside);
    let mut out = None;
    for (i, (key, icon, tip)) in items.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + 3.0 + i as f32 * 30.0, rect.top() + 3.0), Vec2::new(28.0, 28.0));
        let resp = ui.interact(r, ui.id().with((id, *key)), Sense::click()).on_hover_text(*tip);
        let on = *key == current;
        let t = hover_t(ui, resp.id, resp.hovered());
        if on {
            ui.painter().rect_filled(r, CornerRadius::same(6), white(0.1));
        }
        icons::paint(ui.painter(), icon, r.center(), 14.0, if on { FG } else { lerp_color(MUTED, FG, t) });
        if resp.clicked() {
            out = Some(key.to_string());
        }
    }
    out
}

/// `.chips-f`: pill toggles; the active one is filled with the accent.
pub fn chips(ui: &mut Ui, id: &str, items: &[(&str, &str)], current: &str) -> Option<String> {
    // One rect for the whole row, so the order stays left to right inside right-to-left rows too.
    let f = font(12.0, W::Semi);
    let gs: Vec<_> = items.iter().map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), f.clone(), FG)).collect();
    let total = gs.iter().map(|g| g.size().x + 26.0).sum::<f32>() + 6.0 * (items.len() as f32 - 1.0).max(0.0);
    let (row, _) = ui.allocate_exact_size(Vec2::new(total, 30.0), Sense::hover());
    let mut out = None;
    let mut x = row.left();
    for (k, (key, _)) in items.iter().enumerate() {
        let g = gs[k].clone();
        let r = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::new(g.size().x + 26.0, 30.0));
        x = r.right() + 6.0;
        let resp = ui.interact(r, ui.id().with((id, *key)), Sense::click());
        let on = *key == current;
        let t = hover_t(ui, resp.id, resp.hovered());
        let (fill, border, fg) = if on { (ACCENT, ACCENT, ON_ACCENT) } else { (lerp_color(white(0.04), white(0.08), t), line2(), FG2) };
        ui.painter().rect(r, CornerRadius::same(8), fill, Stroke::new(1.0, border), StrokeKind::Inside);
        ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, fg);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            out = Some(key.to_string());
        }
    }
    out
}

#[derive(Clone, Copy)]
pub enum Badge {
    Plain,
    Ms,
    Off,
    Ok,
}

/// `.badge`, painted with its top-left (or top-right when `right`) at `pos`. Returns its rect.
pub fn badge(p: &egui::Painter, pos: Pos2, right: bool, text: &str, kind: Badge) -> Rect {
    let (bg, fg) = match kind {
        Badge::Plain => (white(0.07), FG2),
        Badge::Ms => (accent_soft(), ACCENT_TEXT),
        Badge::Off => (rgba(255, 194, 75, 0.14), YELLOW),
        Badge::Ok => (rgba(47, 207, 124, 0.15), GREEN),
    };
    let g = p.layout_no_wrap(text.to_string(), font(11.0, W::Semi), fg);
    let size = Vec2::new(g.size().x + 16.0, 20.0);
    let min = if right { Pos2::new(pos.x - size.x, pos.y) } else { pos };
    let r = Rect::from_min_size(min, size);
    p.rect_filled(r, CornerRadius::same(6), bg);
    p.galley(r.center() - g.size() / 2.0, g, fg);
    r
}

/// `.chip`: dark translucent label over pictures.
pub fn chip(p: &egui::Painter, pos: Pos2, text: &str) -> Rect {
    let g = p.layout_no_wrap(text.to_string(), font(11.0, W::Semi), FG2);
    let r = Rect::from_min_size(pos, Vec2::new(g.size().x + 18.0, 22.0));
    p.rect(r, CornerRadius::same(6), rgba(10, 14, 20, 0.7), Stroke::new(1.0, line2()), StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, FG2);
    r
}

/// The old UI's custom dropdown: a button showing the choice, and a menu under it.
pub fn dropdown(ui: &mut Ui, id: &str, value: &mut String, options: &[(String, String)], width: f32) -> bool {
    let opts: Vec<(String, String, Option<String>)> = options.iter().map(|(k, l)| (k.clone(), l.clone(), None)).collect();
    dropdown_with(ui, id, value, &opts, width)
}

/// A dropdown whose options can be unavailable: (value, label, Some(why)) is shown grayed out and
/// can't be picked; hovering it says why.
pub fn dropdown_with(ui: &mut Ui, id: &str, value: &mut String, options: &[(String, String, Option<String>)], width: f32) -> bool {
    let label = options.iter().find(|(k, _, _)| k == value).map(|(_, l, _)| l.clone()).unwrap_or_else(|| value.clone());
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    let pid = ui.id().with(("dd", id));
    #[cfg(debug_assertions)]
    if std::env::var("VEX_DEV_OPEN").ok().as_deref() == Some(id) && options.len() > 2 && ui.ctx().cumulative_frame_nr() > 90 && !ui.ctx().data(|d| d.get_temp::<bool>(pid.with("dev")).unwrap_or(false)) {
        ui.ctx().data_mut(|d| d.insert_temp(pid.with("dev"), true));
        egui::Popup::open_id(ui.ctx(), pid);
    }
    let open = egui::Popup::is_id_open(ui.ctx(), pid);
    let t = hover_t(ui, resp.id, resp.hovered());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(8), lerp_color(white(0.05), white(0.09), t), Stroke::new(1.0, if open { ACCENT } else { lerp_color(line2(), white(0.22), t) }), StrokeKind::Inside);
    let txt_r = Rect::from_min_max(rect.min + Vec2::new(12.0, 0.0), rect.max - Vec2::new(30.0, 0.0));
    let g = p.layout(label, font(13.0, W::Regular), FG, f32::INFINITY);
    p.with_clip_rect(txt_r).galley_with_override_text_color(Pos2::new(txt_r.left(), rect.center().y - g.size().y / 2.0), g, FG);
    icons::paint(p, if open { "chevup" } else { "chev" }, Pos2::new(rect.right() - 17.0, rect.center().y), 14.0, MUTED);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut changed = false;
    egui::Popup::menu(&resp).id(pid).width(width.max(140.0)).frame(menu_frame(10, 5)).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (k, l, off) in options {
                let on = k == value;
                if let Some(why) = off {
                    disabled_item(ui, l, on).on_hover_text(why.as_str());
                    continue;
                }
                if menu_item(ui, l, None, on, false).clicked() {
                    *value = k.clone();
                    changed = true;
                    ui.close();
                }
            }
        });
    });
    changed
}

/// A menu row that can't be picked: dimmed, no hover highlight, the normal cursor.
fn disabled_item(ui: &mut Ui, label: &str, on: bool) -> Response {
    let w = ui.available_width().max(150.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    let p = ui.painter();
    p.text(Pos2::new(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, label, font(13.0, W::Regular), white(0.26));
    if on {
        p.text(Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, "✓", font(12.0, W::Semi), white(0.26));
    }
    resp.on_hover_cursor(egui::CursorIcon::NotAllowed)
}

pub fn menu_frame(radius: u8, pad: i8) -> egui::Frame {
    egui::Frame::new().fill(SURFACE).stroke(Stroke::new(1.0, line2())).corner_radius(CornerRadius::same(radius)).inner_margin(egui::Margin::same(pad)).shadow(egui::Shadow { offset: [0, 18], blur: 44, spread: 0, color: black(0.55) })
}

/// A row in a menu: optional icon, label, a ✓ when `on`, red when `danger`.
pub fn menu_item(ui: &mut Ui, label: &str, icon: Option<&str>, on: bool, danger: bool) -> Response {
    let w = ui.available_width().max(150.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let t = hover_t(ui, resp.id, resp.hovered());
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(r, CornerRadius::same(7), white(0.06 * t));
    }
    let fg = if danger { PINK } else if on { FG } else { lerp_color(FG2, FG, t) };
    let mut x = r.left() + 10.0;
    if let Some(ic) = icon {
        icons::paint(p, ic, Pos2::new(x + 8.5, r.center().y), 17.0, if danger { PINK } else { rgb(0xc9, 0xce, 0xd8) });
        x += 29.0;
    }
    p.text(Pos2::new(x, r.center().y), Align2::LEFT_CENTER, label, font(13.0, if on || icon.is_some() { W::Semi } else { W::Regular }), fg);
    if on {
        p.text(Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, "✓", font(12.0, W::Semi), ACCENT_TEXT);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A switch for settings rows.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time_and_easing(resp.id, *on, 0.18, crate::theme::ease_out);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), lerp_color(white(0.12), ACCENT, t));
    let x = rect.left() + 11.0 + t * 18.0;
    p.circle_filled(Pos2::new(x, rect.center().y), 8.0, if *on { ON_ACCENT } else { FG });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `.check`: a checkbox with a label.
pub fn check(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_string(), font(13.0, W::Regular), FG);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(16.0 + 9.0 + g.size().x, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let b = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 8.0), Vec2::splat(16.0));
    let p = ui.painter();
    if *on {
        p.rect_filled(b, CornerRadius::same(4), ACCENT);
        icons::paint_w(p, "tick", b.center(), 12.0, ON_ACCENT, 3.0);
    } else {
        p.rect(b, CornerRadius::same(4), white(0.04), Stroke::new(1.0, white(0.3)), StrokeKind::Inside);
    }
    p.galley(Pos2::new(b.right() + 9.0, rect.center().y - g.size().y / 2.0), g, FG);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Text cut short with "…" to fit `max_w`.
pub fn ellipsize(p: &egui::Painter, text: &str, f: &egui::FontId, max_w: f32) -> String {
    let w = |s: &str| p.layout_no_wrap(s.to_string(), f.clone(), FG).size().x;
    if w(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if w(&s) <= max_w { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

/// Paints wrapped text in a box, at most `lines` lines, the last ending in "…" if cut.
pub fn wrapped(p: &egui::Painter, pos: Pos2, text: &str, f: egui::FontId, color: Color32, width: f32, lines: usize) -> f32 {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), f, color, width);
    job.wrap.max_rows = lines;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley_with_override_text_color(pos, g, color);
    h
}

/// The computer's total memory in MB (for the memory slider's upper end).
pub fn total_ram_mb() -> u32 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut s: MEMORYSTATUSEX = std::mem::zeroed();
        s.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut s) != 0 {
            return (s.ullTotalPhys / (1024 * 1024)) as u32;
        }
    }
    16384
}

fn mem_text(mb: u32) -> String {
    if mb >= 1024 {
        format!("{:.1} GB", mb as f32 / 1024.0).replace(".0 GB", " GB")
    } else {
        format!("{mb} MB")
    }
}

/// Memory: a track from 512 MB to all of this PC's memory, with marks at 2, 4, 8 and 16 GB that
/// the thumb snaps to, and a box to type an exact amount in MB. With `default` set, 0 means "use
/// the default" (an empty box; the thumb shows the default faded). Returns true when a new value is
/// chosen (drag released, click, or a typed value entered), not on every step of a drag.
pub fn mem_slider(ui: &mut Ui, id: Id, mb: &mut u32, default: Option<u32>, width: f32) -> bool {
    const MIN: u32 = 512;
    let max = total_ram_mb().max(MIN + 512);
    let ticks: Vec<u32> = [2048, 4096, 8192, 16384].into_iter().filter(|t| *t < max).collect();
    let mut chosen = false;
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
    let p = ui.painter().clone();
    let small = font(12.0, W::Regular);
    let lo = p.layout_no_wrap(mem_text(MIN), small.clone(), MUTED);
    let hi = p.layout_no_wrap(mem_text(max), small, MUTED);
    let box_w = 86.0;
    let box_r = Rect::from_min_size(Pos2::new(row.right() - box_w, row.top() + 1.0), Vec2::new(box_w, 36.0));
    p.galley(Pos2::new(row.left(), row.center().y - lo.size().y / 2.0), lo.clone(), MUTED);
    let hi_x = box_r.left() - 14.0 - hi.size().x;
    p.galley(Pos2::new(hi_x, row.center().y - hi.size().y / 2.0), hi, MUTED);
    let track = Rect::from_min_max(Pos2::new(row.left() + lo.size().x + 16.0, row.top()), Pos2::new(hi_x - 16.0, row.bottom()));

    // the track
    let to_x = |v: u32| track.left() + (v.clamp(MIN, max) - MIN) as f32 / (max - MIN) as f32 * track.width();
    let resp = ui.interact(track, id.with("track"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(pt) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked() || resp.drag_started()) {
        let f = ((pt.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let mut v = MIN as f32 + f * (max - MIN) as f32;
        v = (v / 256.0).round() * 256.0;
        if let Some(t) = ticks.iter().find(|t| (to_x(**t) - pt.x).abs() < 7.0) {
            v = *t as f32;
        }
        *mb = (v as u32).clamp(MIN, max);
    }
    if resp.drag_stopped() || resp.clicked() {
        chosen = true;
    }
    let shown = if *mb == 0 { default.unwrap_or(MIN) } else { *mb };
    let faded = *mb == 0;
    let cy = track.center().y;
    let x = to_x(shown);
    let on = if faded { ACCENT.gamma_multiply(0.45) } else { ACCENT };
    let hover = hover_t(ui, resp.id, resp.hovered() || resp.dragged());
    p.line_segment([Pos2::new(track.left(), cy), Pos2::new(track.right(), cy)], Stroke::new(6.0, white(0.1)));
    p.line_segment([Pos2::new(track.left(), cy), Pos2::new(x, cy)], Stroke::new(6.0, on));
    for t in &ticks {
        let tx = to_x(*t);
        let c = if tx <= x { on } else { white(0.22) };
        p.rect_filled(Rect::from_center_size(Pos2::new(tx, cy), Vec2::new(4.0, 16.0)), CornerRadius::same(2), c);
    }
    p.rect_filled(Rect::from_center_size(Pos2::new(x, cy), Vec2::new(7.0 + hover, 26.0)), CornerRadius::same(4), on);
    if resp.hovered() || resp.dragged() {
        resp.clone().on_hover_text(if faded { format!("Default: {}", mem_text(shown)) } else { mem_text(shown) });
    }

    // the box: the value in MB, typed in and entered with Enter or by clicking elsewhere
    let key = id.with("txt");
    let mut buf: String = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
    let editing = ui.data(|d| d.get_temp::<bool>(key.with("ed"))).unwrap_or(false);
    if !editing {
        buf = if *mb == 0 { String::new() } else { mb.to_string() };
    }
    let hint = default.map(|d| d.to_string()).unwrap_or_default();
    let tr = input_at(ui, box_r, &mut buf, &hint);
    buf.retain(|c| c.is_ascii_digit());
    buf.truncate(6);
    if tr.lost_focus() {
        let v: u32 = buf.trim().parse().unwrap_or(0);
        *mb = if v == 0 && default.is_some() { 0 } else { v.clamp(MIN, max) };
        chosen = true;
    }
    let focused = tr.has_focus();
    ui.data_mut(|d| {
        d.insert_temp(key, buf);
        d.insert_temp(key.with("ed"), focused);
    });
    chosen
}

#[cfg(test)]
mod mem_tests {
    #[test]
    fn mem_slider_draws() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::install_style(&ctx);
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() }, |ui| {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    let mut m = 4096;
                    let w = ui.available_width();
                    super::mem_slider(ui, egui::Id::new("t"), &mut m, None, w);
                });
            });
            out.textures_delta.clear();
        }
        println!("ram {}", super::total_ram_mb());
    }
}
