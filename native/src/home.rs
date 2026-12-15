//! Home: the selected version big on the left, the news panel on the right, and four instance cards.

use crate::app::{Apply, App, Page};
use crate::covers;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, hover_t};
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde_json::Value;

const MEDIA_H: f32 = 156.0;
const MEDIA_GAP: f32 = 14.0;

#[derive(Default)]
pub struct HomeState {
    pub hero_for: Option<String>,
    pub hero_changed: f64,
    pub news: Option<Vec<Value>>,
    pub news_error: String,
    pub news_loading: bool,
    pub news_loaded_at: f64,
    pub news_seen_pending: Option<(u64, f64)>,
    pub news_h: f32,
}

impl App {
    pub fn load_news(&mut self) {
        if self.home.news_loading {
            return;
        }
        self.home.news_loading = true;
        self.home.news_loaded_at = self.now();
        self.run(async {
            let r = fetch_news().await;
            Box::new(move |app: &mut App| {
                app.home.news_loading = false;
                match r {
                    Ok(p) => {
                        app.home.news = Some(p);
                        app.home.news_error.clear();
                    }
                    Err(e) => app.home.news_error = e,
                }
            }) as Apply
        });
    }

    pub fn news_changed(&mut self) {
        let before = self.home.news.as_ref().and_then(|p| p.first()).map(|p| p["id"].to_string());
        self.home.news_loading = false;
        self.run(async {
            let r = fetch_news().await;
            Box::new(move |app: &mut App| {
                if let Ok(p) = r {
                    if let Some(top) = p.first() {
                        let id = news_id(top);
                        if Some(top["id"].to_string()) != before && id > app.ui_state.news_seen {
                            app.toast(format!("News: {}", top["title"].as_str().unwrap_or("")), false);
                        }
                    }
                    app.home.news = Some(p);
                }
            }) as Apply
        });
    }

    pub fn home_page(&mut self, ui: &mut Ui) {
        // news refreshes every 10 minutes
        if self.now() - self.home.news_loaded_at > 600.0 {
            self.load_news();
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(60));
        let area = ui.max_rect();
        let inner = Rect::from_min_max(area.min + Vec2::new(34.0, 16.0), area.max - Vec2::new(34.0, 34.0));
        let row_h = 160.0;
        let top = Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.bottom() - row_h - 16.0));
        let news_w = if inner.width() < 1000.0 { 280.0 } else { 340.0 };
        let hero_r = Rect::from_min_max(top.min, Pos2::new(top.right() - news_w - 28.0, top.bottom()));
        // .news: centred beside the hero, as tall as its posts (margin 20 top, 30 bottom)
        let slot = Rect::from_min_max(Pos2::new(top.right() - news_w, top.top() + 20.0), Pos2::new(top.right(), top.bottom() - 30.0));
        let want = 49.0 + 12.0 + if self.home.news_h > 0.0 { self.home.news_h } else { 61.0 };
        let nh = want.min(slot.height());
        // While something plays, the media card sits under the news and the pair stays centred, so the
        // news moves up; when it stops the card fades out and the news settles back.
        let now_playing = self.media.get();
        if now_playing.active {
            self.media_last = now_playing.clone();
        }
        let mt = ui.ctx().animate_bool_with_time_and_easing(Id::new("media-shown"), now_playing.active, 0.35, ease_out);
        let extra = mt * (MEDIA_GAP + MEDIA_H);
        let nh = nh.min((slot.height() - extra).max(61.0 + 49.0));
        let ny = slot.top() + (slot.height() - nh - extra) / 2.0 - 5.0;
        let news_r = Rect::from_min_size(Pos2::new(slot.left(), ny.max(slot.top())), Vec2::new(news_w, nh));
        self.hero(ui, hero_r);
        self.news_panel(ui, news_r);
        if mt > 0.0 {
            let mr = Rect::from_min_size(Pos2::new(slot.left(), news_r.bottom() + MEDIA_GAP + (1.0 - mt) * 10.0), Vec2::new(news_w, MEDIA_H));
            self.media_card(ui, mr, mt);
        }
        let row = Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - row_h), inner.max);
        self.home_cards(ui, row);
    }

    fn hero(&mut self, ui: &mut Ui, r: Rect) {
        let inst = self.selected_instance().cloned();
        let id = inst.as_ref().map(|i| i.id.clone());
        if self.home.hero_for != id {
            self.home.hero_for = id.clone();
            self.home.hero_changed = self.now();
        }
        // .hero.swap: heroIn 0.5s, from 14px left, sub and actions 50ms / 100ms later
        let age = (self.now() - self.home.hero_changed) as f32;
        let step = |d: f32| ease_out((age - d) / 0.5);
        let (t, t_sub, t_act) = (step(0.0), step(0.05), step(0.1));
        if t_act < 1.0 {
            ui.ctx().request_repaint();
        }
        let p = ui.painter().clone();
        // the instance's own name big, its version under it
        let title = inst.as_ref().map(|i| widgets::ellipsize(&p, &i.name, &font(56.0, W::Black), r.width() - 10.0)).unwrap_or_else(|| "No version yet".into());
        let sub = match &inst {
            Some(i) if i.vex && !i.modpack.is_empty() => format!("Modpack · VexClient · {}", covers::title(i)),
            Some(i) if i.vex => format!("VexClient · {}", covers::title(i)),
            Some(i) if !i.modpack.is_empty() => format!("Modpack · {}", covers::title(i)),
            Some(i) => covers::title(i),
            None => "Create one in the Library.".into(),
        };
        let acc_off = self.account().map(|a| a.is_offline()).unwrap_or(false);
        // block height: title 59 + sub 8+21+18 + buttons 40 (+ note)
        let block_h = 59.0 + 47.0 + 40.0 + if acc_off { 18.0 + 40.0 } else { 0.0 };
        let y0 = r.center().y - block_h / 2.0;
        let tx = r.left() - (1.0 - t) * 14.0;
        let tg = p.layout_no_wrap(title, font(56.0, W::Black), FG);
        // CSS line-height 1.05: the glyphs sit in a 59px box, centred
        let ty = y0 - (tg.size().y - 59.0) / 2.0 + 0.1 * 56.0; // the font tweak already lifts glyphs 0.1em
        soft_shadow(&p, Pos2::new(tx, ty), &tg, 4.0, 24.0, 0.45 * t);
        p.galley_with_override_text_color(Pos2::new(tx, ty), tg, FG.gamma_multiply(t));
        let sy = y0 + 59.0 + 8.0;
        text_shadowed(&p, Pos2::new(r.left() - (1.0 - t_sub) * 14.0, sy), Align2::LEFT_TOP, &sub, font(15.0, W::Medium), FG2.gamma_multiply(t_sub));
        let a = t_act;
        let r = r.translate(Vec2::new(-(1.0 - t_act) * 14.0, 0.0));
        let by = sy + 21.0 + 18.0;

        // Launch button
        let running = id.as_deref().map(|i| self.is_running(i)).unwrap_or(false);
        let busy_here = self.busy.is_some() && self.busy == id;
        let label = if busy_here {
            self.progress.as_ref().map(|p| p.0.clone()).unwrap_or_else(|| "Preparing…".into())
        } else if running {
            "Close game".into()
        } else {
            "Launch".to_string()
        };
        let lg = p.layout_no_wrap(label.clone(), font(15.0, W::Semi), ON_ACCENT);
        let lw = (lg.size().x + 44.0).max(110.0);
        let lr = Rect::from_min_size(Pos2::new(r.left(), by), Vec2::new(lw, 40.0));
        let enabled = self.busy.is_none();
        let resp = ui.interact(lr, Id::new("launch"), if enabled { Sense::click() } else { Sense::hover() });
        let ht = hover_t(ui, resp.id, resp.hovered() && enabled);
        let press = if resp.is_pointer_button_down_on() && enabled { 0.96 } else { 1.0 };
        let lr2 = Rect::from_center_size(lr.center(), lr.size() * press);
        let (fill, fg) = if running { (lerp_color(RED, rgb(0xff, 0x5a, 0x64), ht), egui::Color32::WHITE) } else { (lerp_color(ACCENT, ACCENT_H, ht), ON_ACCENT) };
        if !running && ht > 0.0 {
            shadow(&p, lr2.translate(Vec2::new(0.0, 2.0)), 9.0, 6.0, 22.0, rgba(151, 211, 247, 0.45 * ht * a));
        }
        p.rect_filled(lr2, CornerRadius::same(9), fill.gamma_multiply(a));
        p.galley_with_override_text_color(lr2.center() - lg.size() / 2.0, lg, fg.gamma_multiply(a));
        if busy_here {
            let (_, d, tot) = self.progress.clone().unwrap_or_default();
            let pct = if tot > 0 { d as f32 / tot as f32 } else { 0.0 };
            let pw = crate::theme::tween(ui.ctx(), Id::new("launch-pct"), pct, 0.25);
            let bar = Rect::from_min_size(Pos2::new(lr2.left(), lr2.bottom() - 3.0), Vec2::new(lr2.width(), 3.0));
            p.rect_filled(bar, CornerRadius { nw: 0, ne: 0, sw: 9, se: 9 }, white(0.2));
            p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * pw, 3.0)), CornerRadius { nw: 0, ne: 0, sw: 9, se: 0 }, rgba(11, 27, 38, 0.35));
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            match &id {
                None => self.go(Page::Library),
                Some(i) => self.play_or_stop(i),
            }
        }
        // instance settings
        let or = Rect::from_min_size(Pos2::new(lr.right() + 12.0, by + 3.0), Vec2::splat(34.0));
        let oresp = ui.interact(or, Id::new("hero-opts"), Sense::click()).on_hover_text("Instance settings");
        widgets::paint_ghost(ui, or, &oresp, "sliders", 18.0, FG2);
        if oresp.clicked() {
            if let Some(i) = &id {
                self.open_instance(i, "settings", Page::Home);
            }
        }
        if acc_off {
            let txt = "Offline mode. No cosmetics, roles or online presence from the Vex servers, and online-mode servers won't let you join.";
            let maxw = (r.width() - 40.0).min(620.0) - 47.0;
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = maxw;
            job.append("Offline mode.", 0.0, egui::TextFormat { font_id: font(12.0, W::Bold), color: rgb(0xff, 0xd9, 0x8a), ..Default::default() });
            job.append(&txt["Offline mode.".len()..], 0.0, egui::TextFormat { font_id: font(12.0, W::Regular), color: rgb(0xff, 0xd9, 0x8a), ..Default::default() });
            let g = p.layout_job(job);
            let nr = Rect::from_min_size(Pos2::new(r.left(), by + 40.0 + 18.0), Vec2::new(g.size().x + 47.0, g.size().y + 16.0));
            p.rect(nr, CornerRadius::same(9), rgba(20, 16, 6, 0.7 * a), Stroke::new(1.0, rgba(255, 194, 75, 0.3 * a)), StrokeKind::Inside);
            icons::paint(&p, "warn", Pos2::new(nr.left() + 12.0 + 7.5, nr.center().y), 15.0, rgb(0xff, 0xd9, 0x8a));
            p.galley(Pos2::new(nr.left() + 35.0, nr.top() + 8.0), g, egui::Color32::WHITE);
        }
    }

    fn news_panel(&mut self, ui: &mut Ui, r: Rect) {
        // fadeUp 0.45s, 0.1s after the page shows
        let k = ease_out(((self.now() - self.page_changed - 0.1) / 0.45) as f32);
        if k < 1.0 {
            ui.ctx().request_repaint();
        }
        let r = r.translate(Vec2::new(0.0, (1.0 - k) * 10.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r));
        ui.multiply_opacity(k);
        let ui = &mut ui;
        let p = ui.painter().clone();
        shadow(&p, r.translate(Vec2::new(0.0, 18.0)), 14.0, 0.0, 40.0, black(0.35 * k));
        self.glass(&p, r, 14.0);
        p.rect(r, CornerRadius::same(14), rgba(16, 21, 28, 0.62), Stroke::new(1.0, line2()), StrokeKind::Inside);
        let head = Rect::from_min_size(r.min, Vec2::new(r.width(), 49.0));
        // the header opens all the news (the refresh button keeps its own click)
        let hr = Rect::from_min_max(head.min, Pos2::new(head.right() - 44.0, head.bottom()));
        let hresp = ui.interact(hr, Id::new("news-all"), Sense::click()).on_hover_text("See all news").on_hover_cursor(egui::CursorIcon::PointingHand);
        let ht = hover_t(ui, hresp.id, hresp.hovered());
        if ht > 0.0 {
            p.rect_filled(head.shrink(1.0), CornerRadius { nw: 13, ne: 13, sw: 0, se: 0 }, white(0.04 * ht));
        }
        if hresp.clicked() {
            self.open_all_news(0);
        }
        icons::paint(&p, "news", Pos2::new(head.left() + 16.0 + 8.0, head.center().y), 16.0, ACCENT);
        let g = p.layout_no_wrap("News".into(), font(13.0, W::Semi), FG);
        p.galley(Pos2::new(head.left() + 48.0, head.center().y - g.size().y / 2.0), g.clone(), FG);
        let seen = self.ui_state.news_seen;
        let posts = self.home.news.clone();
        let unseen = posts.as_ref().map(|ps| ps.iter().any(|p| news_id(p) > seen)).unwrap_or(false);
        if unseen {
            let c = Pos2::new(head.left() + 48.0 + g.size().x + 10.0, head.center().y);
            p.circle_filled(c, 6.5, accent_soft());
            p.circle_filled(c, 3.5, ACCENT);
        }
        let ag = p.layout_no_wrap("See all".into(), font(12.0, W::Medium), MUTED);
        p.galley(Pos2::new(head.right() - 44.0 - ag.size().x, head.center().y - ag.size().y / 2.0), ag, lerp_color(MUTED, FG, ht));
        let rr = Rect::from_center_size(Pos2::new(head.right() - 12.0 - 13.0, head.center().y), Vec2::splat(26.0));
        let rresp = ui.interact(rr, Id::new("news-refresh"), Sense::click()).on_hover_text("Refresh");
        widgets::paint_ghost(ui, rr, &rresp, "refresh", 14.0, FG2);
        if rresp.clicked() {
            self.home.news_loading = false;
            self.load_news();
        }
        p.hline(r.x_range(), head.bottom(), Stroke::new(1.0, line()));
        // hovering the panel marks posts as read (after a moment)
        let hovered = ui.rect_contains_pointer(r);
        if hovered {
            if let Some(ps) = &posts {
                let top = ps.iter().map(news_id).max().unwrap_or(0);
                if top > self.ui_state.news_seen {
                    self.home.news_seen_pending.get_or_insert((top, self.now() + 2.5));
                }
            }
        }
        if let Some((top, at)) = self.home.news_seen_pending {
            if self.now() >= at {
                self.ui_state.news_seen = top;
                self.ui_state.save();
                self.home.news_seen_pending = None;
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
        let list_r = Rect::from_min_max(Pos2::new(r.left() + 6.0, head.bottom() + 6.0), Pos2::new(r.right() - 6.0, r.bottom() - 6.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_r).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(list_r);
        let empty = |ui: &mut Ui, text: &str| -> f32 {
            let top = ui.cursor().min.y;
            ui.add_space(22.0);
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(text).font(font(12.5, W::Regular)).color(MUTED)));
            ui.add_space(22.0);
            ui.cursor().min.y - top
        };
        match posts {
            None if !self.home.news_error.is_empty() => {
                let e = format!("Couldn't load the news.\n{}", self.home.news_error);
                self.home.news_h = empty(&mut child, &e);
            }
            None => self.home.news_h = empty(&mut child, "Loading news…"),
            Some(ps) if ps.is_empty() => self.home.news_h = empty(&mut child, "No news yet. Check back soon."),
            Some(ps) => {
                let out = egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (i, post) in ps.iter().enumerate() {
                        self.news_item(ui, i, post, seen);
                    }
                });
                self.home.news_h = out.content_size.y;
            }
        }
    }

    fn news_item(&mut self, ui: &mut Ui, i: usize, post: &Value, seen: u64) {
        let w = ui.available_width();
        let title = post["title"].as_str().unwrap_or("");
        let body = post["body"].as_str().unwrap_or("");
        let url = post["url"].as_str().unwrap_or("").to_string();
        let when = post["at"].as_str().and_then(parse_iso).map(covers::ago).unwrap_or_default();
        let new = news_id(post) > seen;
        let p = ui.painter().clone();
        let pad = 10.0;
        let tw = p.layout_no_wrap(when.clone(), font(11.0, W::Regular), MUTED);
        let title_w = w - pad * 2.0 - tw.size().x - 8.0 - if new { 13.0 } else { 0.0 };
        let tg = p.layout(title.to_string(), font(13.5, W::Semi), FG, title_w);
        let bg = (!body.is_empty()).then(|| p.layout(body.to_string(), font(12.5, W::Regular), FG2, w - pad * 2.0));
        let h = pad + tg.size().y + bg.as_ref().map(|g| 4.0 + g.size().y).unwrap_or(0.0) + if url.is_empty() { 0.0 } else { 6.0 + 16.0 } + pad;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let ht = hover_t(ui, resp.id.with(i), resp.hovered());
        if ht > 0.0 {
            p.rect(r, CornerRadius::same(10), white(0.05 * ht), Stroke::new(1.0, line().gamma_multiply(ht)), StrokeKind::Inside);
        }
        let mut x = r.left() + pad;
        let y = r.top() + pad;
        if new {
            p.circle_filled(Pos2::new(x + 3.0, y + 9.0), 3.0, ACCENT);
            x += 13.0;
        }
        p.galley_with_override_text_color(Pos2::new(x, y), tg.clone(), FG);
        p.galley(Pos2::new(r.right() - pad - tw.size().x, y + 3.0), tw, MUTED);
        let mut yy = y + tg.size().y;
        if let Some(g) = bg {
            p.galley_with_override_text_color(Pos2::new(r.left() + pad, yy + 4.0), g.clone(), FG2);
            yy += 4.0 + g.size().y;
        }
        if !url.is_empty() {
            let mg = p.layout_no_wrap("Read more".into(), font(12.0, W::Medium), ACCENT);
            p.galley(Pos2::new(r.left() + pad, yy + 6.0), mg.clone(), ACCENT);
            icons::paint_w(&p, "link", Pos2::new(r.left() + pad + mg.size().x + 10.0, yy + 6.0 + mg.size().y / 2.0), 12.0, ACCENT, 2.2);
        }
        // the whole post in a pop-up
        if resp.clicked() {
            self.open_all_news(i);
        }
    }

    /// Every post in one scrollable pop-up, scrolled to post `focus`.
    fn open_all_news(&mut self, focus: usize) {
        let posts = self.home.news.clone().unwrap_or_default().iter().map(|p| {
            let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
            (s("title"), s("body"), s("url"), p["at"].as_str().and_then(parse_iso).map(covers::ago).unwrap_or_default())
        }).collect();
        self.open_modal(crate::dialogs::NewsPost { posts, focus, scrolled: false });
    }

    fn home_cards(&mut self, ui: &mut Ui, row: Rect) {
        let list: Vec<_> = self.instances.iter().take(4).cloned().collect();
        let sel = self.selected_instance().map(|i| i.id.clone());
        let gap = 16.0;
        let cw = (row.width() - gap * 3.0) / 4.0;
        for (n, inst) in list.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(row.left() + n as f32 * (cw + gap), row.top()), Vec2::new(cw, row.height()));
            let resp = ui.interact(r, Id::new(("hcard", &inst.id)), Sense::click()).on_hover_text(&inst.name).on_hover_cursor(egui::CursorIcon::PointingHand);
            let t = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("h"), resp.hovered(), 0.25, crate::theme::ease_out);
            let is_sel = sel.as_deref() == Some(inst.id.as_str());
            let st = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("s"), is_sel, 0.2, crate::theme::ease_out);
            let tz = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("z"), resp.hovered(), 0.6, crate::theme::ease_out);
            let r = r.translate(Vec2::new(0.0, -4.0 * t));
            let p = ui.painter().clone();
            if t > 0.0 {
                shadow(&p, r, 12.0, 14.0, 30.0, black(0.45 * t));
            }
            if st > 0.0 {
                shadow(&p, r, 12.0, 10.0, 30.0, rgba(151, 211, 247, 0.25 * st));
            }
            p.rect_filled(r, CornerRadius::same(12), CARD);
            if let Some(tex) = covers::cover(self, inst) {
                let bright = if is_sel { 1.0 } else { 0.82 + 0.18 * t };
                cover_image(&p, &tex, r, 12.0, 1.0 + 0.07 * tz, egui::Color32::from_gray((255.0 * bright) as u8));
            }
            let clip = p.with_clip_rect(r);
            gradient(&clip, Rect::from_min_max(Pos2::new(r.left(), r.top() + r.height() * 0.4), r.max), true, &[(0.0, rgba(8, 11, 16, 0.0)), (1.0, rgba(8, 11, 16, 0.75))]);
            let border = lerp_color(lerp_color(white(0.08), white(0.2), t), ACCENT, st);
            p.rect_stroke(r, CornerRadius::same(12), Stroke::new(1.5 + st * 0.5, border), StrokeKind::Inside);
            if inst.vex {
                if let Some(logo) = self.img.get(&self.br, "asset:logo.png") {
                    let h = 34.0;
                    let w = h * logo.size_vec2().x / logo.size_vec2().y;
                    p.image(logo.id(), Rect::from_min_size(r.min + Vec2::new(10.0, 8.0), Vec2::new(w, h)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
                }
            }
            if self.is_running(&inst.id) {
                widgets::badge(&p, Pos2::new(r.right() - 12.0, r.top() + 12.0), true, "Running", widgets::Badge::Ok);
            }
            let title = widgets::ellipsize(&p, &inst.name, &font(22.0, W::Bold), r.width() - 30.0);
            text_shadowed(&p, Pos2::new(r.left() + 18.0, r.bottom() - 32.0), Align2::LEFT_BOTTOM, &title, font(22.0, W::Bold), FG);
            text_shadowed(&p, Pos2::new(r.left() + 18.0, r.bottom() - 13.0), Align2::LEFT_BOTTOM, &format!("{} · {}", inst.mc_version, covers::loader_name(inst)), font(12.5, W::Medium), FG2);
            if resp.double_clicked() {
                self.open_instance(&inst.id, "overview", Page::Home);
            } else if resp.clicked() {
                self.cfg.selected_instance = inst.id.clone();
                self.save_config();
            }
            if resp.secondary_clicked() {
                let pos = ui.ctx().pointer_interact_pos().unwrap_or(r.center());
                let items = self.instance_menu(&inst.id);
                self.show_ctx(pos, items);
            }
        }
        // the Library button, above the cards at their left
        let lg = ui.painter().layout_no_wrap("Library".into(), font(14.0, W::Semi), FG);
        let mr = Rect::from_min_size(Pos2::new(row.left(), row.top() - 12.0 - 38.0), Vec2::new(lg.size().x + 28.0 + 32.0, 38.0));
        let resp = ui.interact(mr, Id::new("hmore"), Sense::click()).on_hover_text("All your instances").on_hover_cursor(egui::CursorIcon::PointingHand);
        let t = ui.ctx().animate_bool_with_time_and_easing(resp.id, resp.hovered(), 0.25, crate::theme::ease_out);
        let mr = mr.translate(Vec2::new(0.0, -2.0 * t));
        let p = ui.painter().clone();
        self.glass(&p, mr, 10.0);
        p.rect(mr, CornerRadius::same(10), lerp_color(rgba(16, 21, 28, 0.62), rgba(40, 48, 60, 0.8), t), Stroke::new(1.0, line2()), StrokeKind::Inside);
        // icon and label centred together
        let gx = mr.center().x - (20.0 + 8.0 + lg.size().x) / 2.0;
        let col = lerp_color(rgb(0xcf, 0xd5, 0xde), FG, t);
        icons::paint(&p, "books", Pos2::new(gx + 10.0, mr.center().y), 18.0, col);
        p.galley_with_override_text_color(Pos2::new(gx + 28.0, mr.center().y - lg.size().y / 2.0), lg, col);
        if resp.clicked() {
            self.go(Page::Library);
        }
    }

    /// Now playing: cover, song, previous / play-pause / next, the app's volume and a seek bar.
    fn media_card(&mut self, ui: &mut Ui, r: Rect, k: f32) {
        use crate::media::Cmd;
        let m = self.media_last.clone();
        // cover art, decoded once per new picture
        if let Some(bytes) = &m.art {
            if self.media_art.as_ref().map(|(id, _)| *id) != Some(m.art_id) {
                if let Ok(img) = image::load_from_memory(bytes) {
                    let img = img.thumbnail(160, 160).to_rgba8();
                    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    self.media_art = Some((m.art_id, ui.ctx().load_texture("media-art", ci, egui::TextureOptions::LINEAR)));
                }
            }
        }
        if m.playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r));
        ui.multiply_opacity(k);
        let ui = &mut ui;
        let p = ui.painter().clone();
        shadow(&p, r.translate(Vec2::new(0.0, 18.0)), 14.0, 0.0, 40.0, black(0.35 * k));
        self.glass(&p, r, 14.0);
        p.rect(r, CornerRadius::same(14), rgba(16, 21, 28, 0.62), Stroke::new(1.0, line2()), StrokeKind::Inside);

        // cover
        let ar = Rect::from_min_size(r.min + Vec2::new(14.0, 14.0), Vec2::splat(52.0));
        match self.media_art.as_ref().filter(|_| m.art.is_some()) {
            Some((_, tex)) => cover_image(&p, tex, ar, 9.0, 1.0, egui::Color32::WHITE),
            None => {
                p.rect_filled(ar, CornerRadius::same(9), white(0.06));
                icons::paint(&p, "play", ar.center(), 22.0, MUTED);
            }
        }
        // song
        let x0 = ar.right() + 12.0;
        let tw = r.right() - 14.0 - x0;
        let title = if m.title.is_empty() { "Something is playing".to_string() } else { m.title.clone() };
        let tg = p.layout_no_wrap(widgets::ellipsize(&p, &title, &font(13.5, W::Semi), tw), font(13.5, W::Semi), FG);
        let th = tg.size().y;
        let has_artist = !m.artist.is_empty();
        let block = th + if has_artist { 19.0 } else { 0.0 };
        let ty = ar.center().y - block / 2.0;
        p.galley(Pos2::new(x0, ty), tg, FG);
        if !m.artist.is_empty() {
            let ag = p.layout_no_wrap(widgets::ellipsize(&p, &m.artist, &font(12.0, W::Regular), tw), font(12.0, W::Regular), FG2);
            p.galley(Pos2::new(x0, ty + th + 3.0), ag, FG2);
        }

        // previous, play / pause, next
        let cy = r.bottom() - 14.0 - 16.0;
        let prev_r = Rect::from_center_size(Pos2::new(r.left() + 10.0 + 14.0, cy), Vec2::splat(28.0));
        let play_r = Rect::from_center_size(Pos2::new(prev_r.right() + 6.0 + 16.0, cy), Vec2::splat(32.0));
        let next_r = Rect::from_center_size(Pos2::new(play_r.right() + 6.0 + 14.0, cy), Vec2::splat(28.0));
        let pr = ui.interact(prev_r, Id::new("media-prev"), Sense::click()).on_hover_text("Previous");
        widgets::paint_ghost(ui, prev_r, &pr, "prev", 13.0, FG);
        if pr.clicked() {
            self.media.send(Cmd::Prev);
        }
        let pl = ui.interact(play_r, Id::new("media-play"), Sense::click()).on_hover_text(if m.playing { "Pause" } else { "Play" }).on_hover_cursor(egui::CursorIcon::PointingHand);
        let ht = hover_t(ui, pl.id, pl.hovered());
        let press = if pl.is_pointer_button_down_on() { 0.94 } else { 1.0 };
        p.circle_filled(play_r.center(), 16.0 * press, lerp_color(ACCENT, ACCENT_H, ht));
        let nudge = if m.playing { 0.0 } else { 1.5 };
        icons::paint(&p, if m.playing { "pause" } else { "play" }, play_r.center() + Vec2::new(nudge, 0.0), 13.0, ON_ACCENT);
        if pl.clicked() {
            self.media.send(Cmd::Toggle);
            self.media_last.playing = !m.playing;
        }
        let nx = ui.interact(next_r, Id::new("media-next"), Sense::click()).on_hover_text("Next");
        widgets::paint_ghost(ui, next_r, &nx, "next", 13.0, FG);
        if nx.clicked() {
            self.media.send(Cmd::Next);
        }

        // the playing app's volume (when Windows' mixer has it)
        if m.volume >= 0.0 {
            let vx = next_r.right() + 14.0;
            let vid = Id::new("media-vol");
            let held: Option<f32> = ui.ctx().data(|d| d.get_temp(vid));
            let vol = held.unwrap_or(m.volume);
            icons::paint(&p, if vol <= 0.001 { "vol-off" } else { "vol" }, Pos2::new(vx + 8.0, cy), 15.0, FG2);
            let bar = Rect::from_min_max(Pos2::new(vx + 24.0, cy - 2.0), Pos2::new(r.right() - 16.0, cy + 2.0));
            if bar.width() > 20.0 {
                let hit = ui.interact(bar.expand2(Vec2::new(4.0, 9.0)), vid, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let hv = hover_t(ui, hit.id, hit.hovered() || hit.dragged());
                if let Some(pos) = hit.interact_pointer_pos().filter(|_| hit.dragged() || hit.clicked() || hit.is_pointer_button_down_on()) {
                    let v = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                    if (v - vol).abs() > 0.004 || held.is_none() {
                        self.media.send(Cmd::Volume(v));
                    }
                    ui.ctx().data_mut(|d| d.insert_temp(vid, v));
                    self.media_last.volume = v;
                } else if held.is_some() {
                    ui.ctx().data_mut(|d| d.remove::<f32>(vid));
                }
                let vol = ui.ctx().data(|d| d.get_temp::<f32>(vid)).unwrap_or(vol);
                p.rect_filled(bar, CornerRadius::same(2), white(0.14));
                p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * vol, bar.height())), CornerRadius::same(2), ACCENT);
                p.circle_filled(Pos2::new(bar.left() + bar.width() * vol, bar.center().y), 4.0 + 1.5 * hv, FG);
            }
        }

        // seek bar and times
        let sb = Rect::from_min_max(Pos2::new(r.left() + 14.0, ar.bottom() + 14.0), Pos2::new(r.right() - 14.0, ar.bottom() + 18.0));
        if m.duration_ms > 0 {
            let sid = Id::new("media-seek");
            let hit = ui.interact(sb.expand2(Vec2::new(0.0, 7.0)), sid, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let hv = hover_t(ui, hit.id, hit.hovered() || hit.dragged());
            let mut pos_ms = m.position_now();
            let mut preview = None;
            if let Some(pt) = hit.interact_pointer_pos().filter(|_| hit.dragged() || hit.is_pointer_button_down_on() || hit.clicked() || hit.drag_stopped()) {
                let f = ((pt.x - sb.left()) / sb.width()).clamp(0.0, 1.0);
                preview = Some((f as f64 * m.duration_ms as f64) as i64);
            }
            if let Some(ms) = preview {
                pos_ms = ms;
                if hit.clicked() || hit.drag_stopped() {
                    self.media.send(Cmd::Seek(ms));
                    self.media_last.position_ms = ms;
                    self.media_last.updated_ms = crate::media::unix_ms();
                }
            }
            let f = (pos_ms as f32 / m.duration_ms as f32).clamp(0.0, 1.0);
            p.rect_filled(sb, CornerRadius::same(2), white(0.14));
            p.rect_filled(Rect::from_min_size(sb.min, Vec2::new(sb.width() * f, sb.height())), CornerRadius::same(2), ACCENT);
            if hv > 0.0 {
                p.circle_filled(Pos2::new(sb.left() + sb.width() * f, sb.center().y), 5.0 * hv, FG);
            }
            let t = |ms: i64| {
                let s = (ms / 1000).max(0);
                if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
            };
            p.text(Pos2::new(sb.left(), sb.bottom() + 6.0), Align2::LEFT_TOP, t(pos_ms), font(11.0, W::Medium), MUTED);
            p.text(Pos2::new(sb.right(), sb.bottom() + 6.0), Align2::RIGHT_TOP, t(m.duration_ms), font(11.0, W::Medium), MUTED);
        } else {
            p.rect_filled(sb, CornerRadius::same(2), white(0.08));
        }
    }
}

pub fn news_id(p: &Value) -> u64 {
    p["id"].as_u64().or_else(|| p["id"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

async fn fetch_news() -> Result<Vec<Value>, String> {
    let mut res = Err(String::new());
    for host in crate::vexsvc::hosts() {
        match crate::net::client().get(format!("https://{host}/news")).timeout(std::time::Duration::from_secs(8)).send().await {
            Ok(r) => {
                crate::vexsvc::worked(host);
                res = Ok(r);
                break;
            }
            Err(e) => res = Err(e.to_string()),
        }
    }
    let res = res?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    if !res.status().is_success() {
        return Err(format!("The news server answered {}", res.status()));
    }
    let v: Value = res.json().await.map_err(|e| e.to_string())?;
    Ok(v["posts"].as_array().cloned().unwrap_or_default())
}

/// "2026-12-13T17:04:05.123Z" to unix seconds.
pub fn parse_iso(s: &str) -> Option<u64> {
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (d.next()??, d.next()??, d.next()??);
    let t: Vec<f64> = time.trim_end_matches('Z').split(':').filter_map(|x| x.parse().ok()).collect();
    if t.len() < 2 {
        return None;
    }
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some((days * 86400 + (t[0] * 3600.0) as i64 + (t[1] * 60.0) as i64 + t.get(2).copied().unwrap_or(0.0) as i64) as u64)
}
