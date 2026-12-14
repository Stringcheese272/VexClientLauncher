//! Small dialogs: confirm, add account, Microsoft sign-in, and a one-field text prompt.

use crate::app::{Apply, App, Modal};
use crate::theme::*;
use crate::widgets::{self, Kind, Size};
use egui::{CornerRadius, Pos2, Rect, Sense, Ui, Vec2};

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(font(19.0, W::Bold)).color(FG));
}

pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(font(13.0, W::Regular)).color(MUTED));
}

pub fn field_label(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(font(12.0, W::Semi)).color(FG2));
}

/// Right-aligned buttons at the bottom of a dialog. Returns the index clicked.
pub fn foot(ui: &mut Ui, buttons: &[(&str, Kind, bool)]) -> Option<usize> {
    let mut out = None;
    ui.add_space(6.0);
    // one row tall, so auto-height dialogs end right under their buttons
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 36.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        for (i, (label, kind, enabled)) in buttons.iter().enumerate().rev() {
            if widgets::btn(ui, label, None, *kind, Size::Md, *enabled).clicked() {
                out = Some(i);
            }
        }
    });
    out
}

/// The Microsoft four squares.
pub fn ms_logo(p: &egui::Painter, c: Pos2) {
    let cols = [rgb(0xf2, 0x50, 0x22), rgb(0x7f, 0xba, 0x00), rgb(0x00, 0xa4, 0xef), rgb(0xff, 0xb9, 0x00)];
    for (i, col) in cols.iter().enumerate() {
        let x = c.x - 9.0 + (i % 2) as f32 * 10.0;
        let y = c.y - 9.0 + (i / 2) as f32 * 10.0;
        p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::splat(8.0)), CornerRadius::ZERO, *col);
    }
}

/// `.w-btn`: the tall full-width buttons on the welcome card and Add account.
pub fn wide_btn(ui: &mut Ui, label: &str, ms: bool, primary: bool, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), if enabled { Sense::click() } else { Sense::hover() });
    let t = widgets::hover_t(ui, resp.id, resp.hovered() && enabled);
    let press = if resp.is_pointer_button_down_on() && enabled { 0.97 } else { 1.0 };
    let r = Rect::from_center_size(r.center(), r.size() * press);
    let p = ui.painter();
    let a = if enabled { 1.0 } else { 0.6 };
    if primary {
        p.rect_filled(r, CornerRadius::same(10), lerp_color(ACCENT, ACCENT_H, t).gamma_multiply(a));
    } else {
        p.rect(r, CornerRadius::same(10), lerp_color(white(0.05), white(0.1), t), egui::Stroke::new(1.0, line2()), egui::StrokeKind::Inside);
    }
    let fg = if primary { ON_ACCENT } else { FG };
    let g = p.layout_no_wrap(label.to_string(), font(14.0, W::Semi), fg);
    let lw = if ms { 28.0 } else { 0.0 };
    let x0 = r.center().x - (g.size().x + lw) / 2.0;
    if ms {
        ms_logo(p, Pos2::new(x0 + 9.0, r.center().y));
    }
    p.galley_with_override_text_color(Pos2::new(x0 + lw, r.center().y - g.size().y / 2.0), g, fg.gamma_multiply(a));
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

// ---------- confirm ----------

pub struct Confirm {
    pub title: String,
    pub text: String,
    pub ok: String,
    pub danger: bool,
    pub run: Option<Box<dyn FnOnce(&mut App) + Send>>,
}

impl Modal for Confirm {
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        title(ui, &self.title);
        ui.label(egui::RichText::new(&self.text).font(font(13.0, W::Regular)).color(FG2));
        match foot(ui, &[("Cancel", Kind::Normal, true), (&self.ok, if self.danger { Kind::Danger } else { Kind::Primary }, true)]) {
            Some(0) => false,
            Some(_) => {
                if let Some(f) = self.run.take() {
                    f(app);
                }
                false
            }
            None => true,
        }
    }
}

// ---------- text prompt (new group, rename) ----------

pub struct Prompt {
    pub title: String,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub ok: String,
    pub focus: bool,
    pub run: Option<Box<dyn FnOnce(&mut App, String) + Send>>,
}

impl Modal for Prompt {
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        title(ui, &self.title);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            field_label(ui, &self.label);
            let w = ui.available_width();
            let r = widgets::input(ui, &mut self.value, &self.hint, w);
            if !self.focus {
                r.request_focus();
                self.focus = true;
            }
        });
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        match foot(ui, &[("Cancel", Kind::Normal, true), (&self.ok, Kind::Primary, true)]) {
            Some(0) => false,
            Some(_) => self.finish(app),
            None if enter => self.finish(app),
            None => true,
        }
    }
}

impl Prompt {
    fn finish(&mut self, app: &mut App) -> bool {
        if let Some(f) = self.run.take() {
            f(app, self.value.trim().to_string());
        }
        false
    }
}

// ---------- accounts ----------

#[derive(Default)]
pub struct AddAccount {
    name: String,
}

impl Modal for AddAccount {
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        title(ui, "Add account");
        if wide_btn(ui, "Login with Microsoft Account", true, true, true).clicked() {
            app.ms_login_dialog();
            return true;
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            field_label(ui, "Offline account");
            let w = ui.available_width();
            widgets::input(ui, &mut self.name, "Username", w);
            if self.name.chars().count() > 16 {
                self.name = self.name.chars().take(16).collect();
            }
            ui.label(egui::RichText::new("Any name. Singleplayer and offline-mode servers only; VexClient's online features (cosmetics, roles, presence) stay off.").font(font(12.0, W::Regular)).color(MUTED));
        });
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        match foot(ui, &[("Cancel", Kind::Normal, true), ("Add offline account", Kind::Normal, true)]) {
            Some(0) => false,
            Some(_) => add_offline(app, &self.name),
            None if enter => add_offline(app, &self.name),
            None => true,
        }
    }
}

/// Returns whether the dialog stays open (it closes when the account was added).
pub fn add_offline(app: &mut App, name: &str) -> bool {
    match crate::auth::offline(name).and_then(|acc| {
        crate::auth::upsert(acc.clone())?;
        Ok(acc)
    }) {
        Ok(acc) => {
            app.cfg = crate::config::Config::load();
            app.cfg.selected_account = acc.id.clone();
            app.save_config();
            app.refresh();
            false
        }
        Err(e) => {
            app.toast(format!("{e:#}"), true);
            true
        }
    }
}

pub struct MsLogin {
    pub status: String,
}

impl Modal for MsLogin {
    fn show(&mut self, _app: &mut App, ui: &mut Ui) -> bool {
        title(ui, "Login with Microsoft");
        muted(ui, "Finish signing in in the Microsoft window. It closes by itself when you're done.");
        ui.label(egui::RichText::new(&self.status).font(font(12.0, W::Regular)).color(MUTED));
        foot(ui, &[("Close", Kind::Normal, true)]).is_none()
    }
}

impl App {
    /// Opens the Microsoft window and waits; `then` runs on the result (the welcome card uses its own).
    pub fn ms_login_dialog(&mut self) {
        self.open_modal(MsLogin { status: "Waiting for you to sign in…".into() });
        self.run(async {
            let r = crate::live::ms_login().await;
            Box::new(move |app: &mut App| match r {
                Ok(acc) => {
                    app.modal = None;
                    app.toast(format!("Signed in as {}", acc.name), false);
                    app.refresh();
                }
                Err(e) => {
                    app.modal = Some(Box::new(MsLogin { status: e.clone() }));
                    if !e.to_lowercase().contains("cancelled") {
                        app.toast(e, true);
                    }
                }
            }) as Apply
        });
    }
}

// ---------- launcher update: what changes ----------

pub struct UpdateDialog {
    pub rel: crate::updater::Release,
    /// Shown once after the launcher updated itself.
    pub after: bool,
}

impl Modal for UpdateDialog {
    fn width(&self) -> f32 {
        520.0
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let cur = crate::updater::current();
        title(ui, &if self.after { format!("What's new in {}", self.rel.version) } else { format!("Update to {}", self.rel.version) });
        // version line: 0.1.0 → 0.2.0
        let mut job = egui::text::LayoutJob::default();
        let reg = egui::TextFormat { font_id: font(13.0, W::Regular), color: FG2, ..Default::default() };
        let bold = egui::TextFormat { font_id: font(13.0, W::Bold), color: FG, ..Default::default() };
        if self.after {
            job.append("The launcher updated itself to ", 0.0, reg.clone());
            job.append(&self.rel.version, 0.0, bold);
            job.append(".", 0.0, reg);
        } else {
            job.append("VexClient Launcher ", 0.0, reg.clone());
            job.append(cur, 0.0, bold.clone());
            job.append("  →  ", 0.0, egui::TextFormat { color: MUTED, ..reg.clone() });
            job.append(&self.rel.version, 0.0, egui::TextFormat { color: GREEN, ..bold });
        }
        ui.label(job);
        crate::app::section_head(ui, "Patch notes");
        let notes = self.rel.notes.trim();
        egui::ScrollArea::vertical().id_salt("upd-notes").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if notes.is_empty() {
                ui.label(egui::RichText::new("No patch notes for this version.").font(font(13.0, W::Regular)).color(MUTED));
            }
            let w = ui.available_width();
            for line in notes.lines().map(str::trim).filter(|l| !l.is_empty()) {
                if let Some(h) = line.strip_prefix("## ").or_else(|| line.strip_prefix("# ")) {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(h).font(font(13.5, W::Semi)).color(FG));
                    continue;
                }
                let (bullet, text) = match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).or_else(|| line.strip_prefix("• ")) {
                    Some(t) => (true, t),
                    None => (false, line),
                };
                let x = if bullet { 16.0 } else { 0.0 };
                let g = ui.painter().layout(text.to_string(), font(13.0, W::Regular), FG2, w - x);
                let (r, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y), Sense::hover());
                if bullet {
                    ui.painter().circle_filled(Pos2::new(r.left() + 5.0, r.top() + 9.0), 2.5, ACCENT);
                }
                ui.painter().galley(Pos2::new(r.left() + x, r.top()), g, FG2);
            }
        });
        if self.after {
            return foot(ui, &[("Got it", Kind::Primary, true)]).is_none();
        }
        let game_open = !app.games.lock().unwrap().is_empty();
        if game_open {
            ui.label(egui::RichText::new("Close the game first: the launcher restarts to update.").font(font(12.0, W::Regular)).color(YELLOW));
        } else if !app.ui_state.manual_updates {
            ui.label(egui::RichText::new("If you don't update now, it installs by itself when you're not using the launcher.").font(font(12.0, W::Regular)).color(MUTED));
        }
        match foot(ui, &[("Later", Kind::Normal, true), ("Update now", Kind::Primary, !game_open)]) {
            Some(0) => false,
            Some(_) => {
                app.install_update(self.rel.clone(), false);
                false
            }
            None => true,
        }
    }
}

/// Every news post in full, newest first, scrolled to the one that was clicked.
pub struct NewsPost {
    /// (title, body, url, when)
    pub posts: Vec<(String, String, String, String)>,
    pub focus: usize,
    pub scrolled: bool,
}

impl Modal for NewsPost {
    fn width(&self) -> f32 {
        540.0
    }
    fn show(&mut self, _app: &mut App, ui: &mut Ui) -> bool {
        title(ui, "News");
        let max_h = (ui.ctx().content_rect().height() - 240.0).clamp(200.0, 520.0);
        egui::ScrollArea::vertical().id_salt("news-all").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (k, (t, body, url, when)) in self.posts.iter().enumerate() {
                let top = ui.cursor().min.y;
                if k > 0 {
                    ui.add_space(8.0);
                    let y = ui.cursor().min.y;
                    ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(1.0, line()));
                    ui.add_space(12.0);
                }
                ui.add(egui::Label::new(egui::RichText::new(t).font(font(16.0, W::Bold)).color(FG)).wrap());
                if !when.is_empty() {
                    ui.label(egui::RichText::new(format!("Posted {when}")).font(font(12.0, W::Regular)).color(MUTED));
                }
                if !body.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(body).font(font(13.5, W::Regular)).color(FG2)).wrap());
                }
                if url.starts_with("https://") || url.starts_with("http://") {
                    let r = ui.add(egui::Label::new(egui::RichText::new("Read more ↗").font(font(12.5, W::Semi)).color(ACCENT)).sense(Sense::click()));
                    if r.on_hover_text(url.as_str()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        let _ = open::that_detached(url);
                    }
                }
                if k == self.focus && !self.scrolled {
                    let r = Rect::from_min_max(Pos2::new(ui.max_rect().left(), top), Pos2::new(ui.max_rect().right(), ui.cursor().min.y));
                    ui.scroll_to_rect(r, Some(egui::Align::TOP));
                    self.scrolled = true;
                }
            }
        });
        !matches!(foot(ui, &[("Close", Kind::Primary, true)]), Some(_))
    }
}
