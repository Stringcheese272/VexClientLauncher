//! First run: sign in with Microsoft or choose offline mode. Shown until an account exists.

use crate::app::{Apply, App};
use crate::dialogs::{self, wide_btn};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, hover_t};
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};

#[derive(Default)]
pub struct WelcomeState {
    offline: bool,
    name: String,
    msg: String,
    bad: bool,
    signing_in: bool,
    focus: bool,
}

pub struct Module {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub cat: String,
    pub icon: String,
}

pub fn modules() -> &'static Vec<Module> {
    static M: std::sync::OnceLock<Vec<Module>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let src = include_str!("../../ui/modules.js");
        let json = src.find('[').and_then(|a| src.rfind(']').map(|b| &src[a..=b])).unwrap_or("[]");
        let v: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
        v.iter()
            .map(|m| Module {
                id: m["id"].as_str().unwrap_or("").into(),
                name: m["name"].as_str().unwrap_or("").into(),
                desc: m["desc"].as_str().unwrap_or("").into(),
                cat: m["cat"].as_str().unwrap_or("").into(),
                icon: m["icon"].as_str().unwrap_or("").into(),
            })
            .collect()
    })
}

impl App {
    pub fn welcome_page(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        if let Some(t) = self.img.get(&self.br, "asset:sky-vex.jpg") {
            cover_image(&p, &t, full, 0.0, 1.0, egui::Color32::WHITE);
        } else {
            p.rect_filled(full, CornerRadius::ZERO, BG);
        }
        gradient(&p, full, false, &[(0.0, rgba(10, 14, 20, 0.94)), (0.35, rgba(10, 14, 20, 0.94)), (1.0, rgba(10, 14, 20, 0.6))]);

        // top bar: drag, wordmark, window buttons
        let top = Rect::from_min_size(full.min, Vec2::new(full.width(), 64.0));
        let drag = ui.interact(top, Id::new("w-drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        self.wordmark(ui, Pos2::new(top.left() + 34.0, top.center().y));
        let mut rx = top.right() - 22.0;
        for (i, ic) in ["x", "max", "min"].iter().enumerate() {
            let r = Rect::from_center_size(Pos2::new(rx - 17.0, top.center().y), Vec2::splat(34.0));
            let resp = ui.interact(r, Id::new(("wwin", i)), Sense::click());
            widgets::paint_ghost(ui, r, &resp, ic, 17.0, FG2);
            if resp.clicked() {
                let ctx = ui.ctx();
                match *ic {
                    "x" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    "min" => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    _ => {
                        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                    }
                }
            }
            rx -= 36.0;
        }

        let body = Rect::from_min_max(Pos2::new(full.left() + 70.0, top.bottom()), Pos2::new(full.right() - 70.0, full.bottom() - 50.0));
        let narrow = full.width() < 1150.0;
        let card_w = 390.0;
        let card_x = if narrow { body.center().x - card_w / 2.0 } else { body.right() - card_w };
        if !narrow {
            let left = Rect::from_min_max(body.min, Pos2::new(card_x - 50.0, body.bottom()));
            self.welcome_left(ui, left);
        }
        // the card
        let card_h = ui.ctx().data(|d| d.get_temp::<f32>(Id::new("w-card-h"))).unwrap_or(300.0);
        let card = Rect::from_min_size(Pos2::new(card_x, body.center().y - card_h / 2.0), Vec2::new(card_w, card_h));
        shadow(&p, card, 16.0, 30.0, 80.0, black(0.5));
        p.rect(card, CornerRadius::same(16), rgba(21, 27, 35, 0.92), Stroke::new(1.0, line2()), StrokeKind::Inside);
        let mut child = ui.new_child(UiBuilder::new().max_rect(card.shrink(28.0)).layout(egui::Layout::top_down(egui::Align::Min)));
        child.spacing_mut().item_spacing.y = 10.0;
        child.label(egui::RichText::new("Sign in").font(font(24.0, W::Bold)).color(FG));
        child.add_space(-6.0);
        child.label(egui::RichText::new("Choose how you want to play.").font(font(13.0, W::Regular)).color(MUTED));
        child.add_space(10.0);
        self.welcome_actions(&mut child);
        let h = child.min_rect().height() + 56.0;
        if (h - card_h).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(Id::new("w-card-h"), h));
            ui.ctx().request_repaint();
        }
    }

    fn welcome_actions(&mut self, ui: &mut Ui) {
        let w = &mut self.welcome;
        let msg_ui = |ui: &mut Ui, msg: &str, bad: bool| {
            ui.label(egui::RichText::new(msg).font(font(12.0, W::Regular)).color(if bad { PINK } else { MUTED }));
        };
        if w.signing_in {
            wide_btn(ui, "Signing in…", true, true, false);
            msg_ui(ui, "Finish signing in in the Microsoft window. It closes by itself when you're done.", false);
            return;
        }
        if w.offline {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                dialogs::field_label(ui, "Offline username");
                let wd = ui.available_width();
                let r = widgets::input(ui, &mut self.welcome.name, "Steve", wd);
                if !self.welcome.focus {
                    r.request_focus();
                    self.welcome.focus = true;
                }
                if self.welcome.name.chars().count() > 16 {
                    self.welcome.name = self.welcome.name.chars().take(16).collect();
                }
            });
            msg_ui(ui, "Singleplayer and offline-mode servers only. VexClient's online features (cosmetics, roles, presence) stay off.", false);
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if wide_btn(ui, "Continue offline", false, true, true).clicked() || enter {
                let name = self.welcome.name.clone();
                if !dialogs::add_offline(self, &name) {
                    self.toast("Offline mode on", false);
                    self.welcome = Default::default();
                }
            }
            if wide_btn(ui, "Back", false, false, true).clicked() {
                self.welcome.offline = false;
            }
            return;
        }
        if wide_btn(ui, "Login with Microsoft Account", true, true, true).clicked() {
            self.welcome.signing_in = true;
            self.run(async {
                let r = crate::live::ms_login().await;
                Box::new(move |app: &mut App| {
                    app.welcome.signing_in = false;
                    match r {
                        Ok(acc) => {
                            app.toast(format!("Signed in as {}", acc.name), false);
                            app.refresh();
                        }
                        Err(e) => {
                            app.welcome.bad = true;
                            app.welcome.msg = if e.to_lowercase().contains("cancelled") { String::new() } else { e };
                        }
                    }
                }) as Apply
            });
        }
        if wide_btn(ui, "Use Offline Mode", false, false, true).clicked() {
            self.welcome.offline = true;
            self.welcome.focus = false;
        }
        let (msg, bad) = (self.welcome.msg.clone(), self.welcome.bad);
        if msg.is_empty() {
            msg_ui(ui, "Offline mode is for singleplayer and offline-mode servers. VexClient's online features stay off.", false);
        } else {
            msg_ui(ui, &msg, bad);
        }
    }

    fn welcome_left(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let feats_h = 2.0 * 96.0 + 12.0;
        let block_h = 50.0 + 14.0 + 48.0 + 30.0 + feats_h;
        let y0 = r.center().y - block_h / 2.0;
        let mut job = egui::text::LayoutJob::default();
        job.append("Welcome to ", 0.0, egui::TextFormat { font_id: font(46.0, W::Regular), color: FG, ..Default::default() });
        job.append("VexClient", 0.0, egui::TextFormat { font_id: font(46.0, W::Black), color: FG, ..Default::default() });
        let g = p.layout_job(job);
        p.galley(Pos2::new(r.left(), y0), g, FG);
        let lead = p.layout("A lightweight Fabric client for modern Minecraft. Sign in to get started.".into(), font(16.0, W::Regular), FG2, 520.0f32.min(r.width()));
        p.galley(Pos2::new(r.left(), y0 + 50.0 + 14.0), lead, FG2);
        let fy = y0 + 50.0 + 14.0 + 48.0 + 30.0;
        let fw = ((r.width().min(640.0)) - 12.0) / 2.0;
        let mods = modules();
        let picks: Vec<String> = ["freelook", "keystrokes", "cps", "zoom", "hitboxes", "armor"].iter().filter_map(|id| mods.iter().find(|m| m.id == *id)).map(|m| m.name.clone()).chain(std::iter::once("+ 74 more".to_string())).collect();
        let feats: [(&str, &str, &str); 4] = [
            ("bolt", "Built for performance", "A lean client that stays out of the way of your frame rate."),
            ("pic", "Cosmetics & roles", "Show off cosmetics and see other VexClient players in game."),
            ("grid4", "80+ built-in modules", ""),
            ("layers", "Multi version", ""),
        ];
        for (i, (ic, h, d)) in feats.iter().enumerate() {
            let fr = Rect::from_min_size(Pos2::new(r.left() + (i % 2) as f32 * (fw + 12.0), fy + (i / 2) as f32 * 108.0), Vec2::new(fw, 96.0));
            p.rect(fr, CornerRadius::same(12), rgba(23, 29, 38, 0.8), Stroke::new(1.0, line()), StrokeKind::Inside);
            let icr = Rect::from_min_size(fr.min + Vec2::new(16.0, 16.0), Vec2::splat(38.0));
            p.rect_filled(icr, CornerRadius::same(10), accent_soft());
            icons::paint(&p, ic, icr.center(), 18.0, ACCENT_TEXT);
            let tx = icr.right() + 12.0;
            let tw = fr.right() - 16.0 - tx;
            p.text(Pos2::new(tx, fr.top() + 16.0), Align2::LEFT_TOP, *h, font(14.0, W::Semi), FG);
            let cy = fr.top() + 16.0 + 22.0;
            if !d.is_empty() {
                let g = p.layout(d.to_string(), font(12.0, W::Regular), MUTED, tw);
                p.galley_with_override_text_color(Pos2::new(tx, cy), g, MUTED);
            } else if i == 2 {
                chips_row(&p, Pos2::new(tx, cy), tw, &picks, None, self);
            } else {
                let vers: Vec<String> = crate::config::VEX_VERSIONS.iter().map(|s| s.to_string()).collect();
                let covers: Vec<String> = vers.iter().map(|v| format!("asset:{}", crate::covers::default_cover(v))).collect();
                chips_row(&p, Pos2::new(tx, cy), tw, &vers, Some(&covers), self);
            }
        }
        let _ = hover_t;
    }
}

fn chips_row(p: &egui::Painter, at: Pos2, width: f32, items: &[String], covers: Option<&Vec<String>>, app: &mut App) {
    let mut x = at.x;
    let mut y = at.y;
    for (i, s) in items.iter().enumerate() {
        let f = font(11.0, if covers.is_some() { W::Bold } else { W::Regular });
        let g = p.layout_no_wrap(s.clone(), f, FG2);
        let w = g.size().x + 14.0;
        if x + w > at.x + width && x > at.x {
            x = at.x;
            y += 22.0;
        }
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0));
        match covers.and_then(|c| c.get(i)) {
            Some(k) => {
                if let Some(t) = app.img.get(&app.br, k) {
                    cover_image(p, &t, r, 6.0, 1.0, egui::Color32::WHITE);
                }
                text_shadowed(p, r.center(), Align2::CENTER_CENTER, s, font(11.0, W::Bold), egui::Color32::WHITE);
            }
            None => {
                p.rect_filled(r, CornerRadius::same(6), white(0.07));
                p.galley(r.center() - g.size() / 2.0, g, FG2);
            }
        }
        x += w + 4.0;
    }
}
