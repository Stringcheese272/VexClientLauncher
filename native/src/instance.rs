//! One instance: header with Launch, and tabs for overview (play history), logs, screenshots, mods,
//! shaders, textures, worlds, data packs and settings.

use crate::app::{Apply, App, Modal, Page};
use crate::covers::{self, ago, dur};
use crate::dialogs;
use crate::files::Entry;
use crate::icons;
use crate::instances::{self, ContentFile, Instance};
use crate::theme::*;
use crate::widgets::{self, hover_t, Kind, Size};
use crate::worlds::World;
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};

pub struct InstState {
    pub id: String,
    pub tab: String,
    pub from: Page,
    pub opened: f64,
    // overview
    when_mode: String,
    range_days: usize,
    // logs
    log_sel: Option<String>,
    log_level: String,
    log_q: String,
    log_text: String,
    log_files: Vec<Entry>,
    log_follow: bool,
    // lists (reloaded every few seconds while shown)
    loaded_key: String,
    loaded_at: f64,
    shots: Vec<Entry>,
    clips: Vec<crate::files::Clip>,
    worlds: Vec<World>,
    content: Vec<ContentFile>,
    pub dp_world: String,
    c_filter: String,
    c_view: String,
    c_q: String,
    /// Modrinth / jar details per file, which file list they are for, and newer versions (by sha1).
    meta: std::collections::HashMap<String, crate::modmeta::Meta>,
    meta_for: String,
    updates: std::collections::HashMap<String, crate::modmeta::Update>,
    updating: std::collections::HashSet<String>,
    picked: std::collections::HashSet<String>,
    // settings
    loaders: Option<Vec<String>>,
    loaders_for: String,
    jvm: String,
    win_w: String,
    win_h: String,
    mem: f32,
    settings_for: String,
}

impl Default for InstState {
    fn default() -> Self {
        InstState {
            id: String::new(),
            tab: "overview".into(),
            from: Page::Library,
            opened: 0.0,
            when_mode: "day".into(),
            range_days: 14,
            log_sel: None,
            log_level: "all".into(),
            log_q: String::new(),
            log_text: String::new(),
            log_files: Vec::new(),
            log_follow: true,
            loaded_key: String::new(),
            loaded_at: -100.0,
            shots: Vec::new(),
            clips: Vec::new(),
            worlds: Vec::new(),
            content: Vec::new(),
            dp_world: String::new(),
            c_filter: "all".into(),
            c_view: "grid".into(),
            c_q: String::new(),
            meta: Default::default(),
            meta_for: String::new(),
            updates: Default::default(),
            updating: Default::default(),
            picked: Default::default(),
            loaders: None,
            loaders_for: String::new(),
            jvm: String::new(),
            win_w: String::new(),
            win_h: String::new(),
            mem: 0.0,
            settings_for: String::new(),
        }
    }
}

impl InstState {
    /// Re-read the shown list on the next frame (after an install from Browse).
    pub fn reload_soon(&mut self) {
        self.loaded_key.clear();
    }
}

const TABS: [(&str, &str); 10] = [("overview", "Overview"), ("logs", "Logs"), ("screenshots", "Screenshots"), ("clips", "Clips"), ("mod", "Mods"), ("shader", "Shaders"), ("resourcepack", "Textures"), ("worlds", "Worlds"), ("datapacks", "Data packs"), ("settings", "Settings")];

fn level_of(l: &str) -> &'static str {
    if l.contains("ERROR") || l.contains("Exception") || l.contains("FATAL") {
        "errors"
    } else if l.contains("WARN") {
        "warnings"
    } else if l.contains("DEBUG") || l.contains("TRACE") {
        "debug"
    } else if l.contains("INFO") {
        "info"
    } else {
        ""
    }
}

impl App {
    pub fn open_instance(&mut self, id: &str, tab: &str, from: Page) {
        if self.instance(id).is_none() {
            return;
        }
        self.inst.id = id.to_string();
        self.inst.tab = tab.to_string();
        self.inst.from = from;
        self.inst.loaded_key.clear();
        self.inst.settings_for.clear();
        self.inst.opened = self.now();
        self.go(Page::Instance);
    }

    pub fn instance_page(&mut self, ui: &mut Ui) {
        let Some(i) = self.instance(&self.inst.id).cloned() else {
            self.go(Page::Library);
            return;
        };
        let area = ui.max_rect();
        let inner = Rect::from_min_max(area.min + Vec2::new(34.0, 16.0), area.max - Vec2::new(34.0, 0.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.y = 0.0;
        // back
        let back = if self.inst.from == Page::Home { "Back to Home" } else { "Back to Library" };
        if back_link(ui, back).clicked() {
            let f = self.inst.from;
            self.go(f);
            return;
        }
        ui.add_space(14.0);
        // head
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let w = ui.available_width() - 42.0 * 2.0 - 10.0 * 3.0 - 150.0;
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(egui::RichText::new(covers::title_rev(&i)).font(font(28.0, W::Black)).color(FG));
                ui.label(egui::RichText::new(covers::describe(&i)).font(font(13.0, W::Regular)).color(MUTED));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let running = self.is_running(&i.id);
                let label = if self.busy.as_deref() == Some(&i.id) { "Preparing…" } else if running { "Close game" } else { "Launch" };
                if widgets::btn(ui, label, None, if running { Kind::Danger } else { Kind::Primary }, Size::Big, self.busy.is_none()).clicked() {
                    self.play_or_stop(&i.id);
                }
                if widgets::sq_btn(ui, "image", false, "Change cover").clicked() {
                    self.open_modal(crate::library::CoverPicker::new(&i.id, true));
                }
                if widgets::sq_btn(ui, "folder", false, "Open folder").clicked() {
                    crate::library::open_folder(&i);
                }
            });
        });
        ui.add_space(14.0);
        let top = ui.cursor().min.y;
        if let Some(t) = widgets::ul_tabs(ui, "inst-tabs", &TABS, &self.inst.tab.clone(), 8.0) {
            self.inst.tab = t;
            self.inst.loaded_key.clear();
        }
        let _ = top;
        let y = ui.cursor().min.y;
        ui.painter().hline(inner.x_range(), y - 1.0, Stroke::new(1.0, line()));
        ui.add_space(16.0);

        egui::ScrollArea::vertical().id_salt(("inst-scroll", self.inst.tab.clone())).auto_shrink([false, false]).stick_to_bottom(false).show(ui, |ui| {
            let w = ui.available_width();
            let body_top = ui.cursor().min;
            // the .tab-body card around everything
            let bg_idx = ui.painter().add(egui::Shape::Noop);
            let mut body = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(body_top + Vec2::splat(18.0), Vec2::new(w - 36.0, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
            body.spacing_mut().item_spacing.y = 12.0;
            match self.inst.tab.as_str() {
                "overview" => self.tab_overview(&mut body, &i),
                "logs" => self.tab_logs(&mut body, &i),
                "screenshots" => self.tab_shots(&mut body, &i),
                "clips" => self.tab_clips(&mut body, &i),
                "worlds" => self.tab_worlds(&mut body, &i),
                "datapacks" => self.tab_datapacks(&mut body, &i),
                "settings" => self.tab_settings(&mut body, &i),
                k => {
                    let k = k.to_string();
                    self.tab_content(&mut body, &i, &k)
                }
            }
            let h = (body.min_rect().height() + 36.0).max(300.0);
            let r = Rect::from_min_size(body_top, Vec2::new(w, h));
            ui.painter().set(bg_idx, egui::epaint::RectShape::new(r, CornerRadius::same(14), SURFACE, Stroke::new(1.0, line()), StrokeKind::Inside));
            ui.allocate_rect(r, Sense::hover());
            ui.add_space(30.0);
        });
    }

    /// Reload directory listings when the tab or instance changes, and every 3 s while shown.
    fn reload(&mut self, key: &str, i: &Instance) -> bool {
        let k = format!("{}|{}|{key}", i.id, self.inst.tab);
        if self.inst.loaded_key != k || self.now() - self.inst.loaded_at > 3.0 {
            self.inst.loaded_key = k;
            self.inst.loaded_at = self.now();
            return true;
        }
        false
    }

    // ---------- overview ----------
    fn tab_overview(&mut self, ui: &mut Ui, i: &Instance) {
        let ss: Vec<(u64, u64)> = i.sessions.iter().map(|s| (s[0], s[1])).collect();
        let sum: u64 = ss.iter().map(|s| s.1).sum();
        let off = covers::local_offset();
        let day_of = |t: u64| (t as i64 + off).div_euclid(86400);
        let mut days: Vec<i64> = ss.iter().map(|s| day_of(s.0)).collect();
        days.sort();
        days.dedup();
        let today = day_of(covers::now_secs());
        let mut d = if days.contains(&today) { today } else { today - 1 };
        let mut cur = 0;
        while days.contains(&d) {
            cur += 1;
            d -= 1;
        }
        let (mut best, mut run, mut prev) = (0, 0, None::<i64>);
        for &x in &days {
            run = if prev.map(|p| x - p == 1).unwrap_or(false) { run + 1 } else { 1 };
            best = best.max(run);
            prev = Some(x);
        }
        tb_head(ui, "Overview", &format!("Play history for {}", covers::title(i)));
        if ss.is_empty() {
            banner(ui, "No sessions recorded for this instance yet. Launch it and come back!");
        }
        let n = ss.len();
        let tiles: Vec<(bool, &str, String, String)> = vec![
            (true, "Total playtime", dur(i.play_seconds), format!("over {n} session{}", if n == 1 { "" } else { "s" })),
            (false, "Sessions", n.to_string(), String::new()),
            (false, "Avg / session", if n > 0 { dur(sum / n as u64) } else { "0m".into() }, String::new()),
            (false, "Longest session", dur(ss.iter().map(|s| s.1).max().unwrap_or(0)), String::new()),
            (false, "Day streak", format!("{cur}d"), String::new()),
            (false, "Best streak", format!("{best}d"), String::new()),
            (false, "Days played", days.len().to_string(), String::new()),
        ];
        let w = ui.available_width();
        let cols = if w < 760.0 { 2 } else { 4 };
        let cw = (w - 12.0 * (cols as f32 - 1.0)) / cols as f32;
        let th = 84.0;
        let mut slots = Vec::new();
        let (mut c, mut r) = (0usize, 0usize);
        for t in &tiles {
            let span = if t.0 && cols == 4 { 2 } else { 1 };
            if c + span > cols {
                c = 0;
                r += 1;
            }
            slots.push((c, r, span));
            c += span;
        }
        let rows = r + 1;
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (th + 12.0) - 12.0), Sense::hover());
        let p = ui.painter();
        let age = ((self.now() - self.inst.opened) as f32).max(0.0);
        for (k, (wide, label, v, small)) in tiles.iter().enumerate() {
            let (c, r, span) = slots[k];
            let a = ease_out((age - k as f32 * 0.04) / 0.4);
            let tr = Rect::from_min_size(Pos2::new(grid.left() + c as f32 * (cw + 12.0), grid.top() + r as f32 * (th + 12.0) + (1.0 - a) * 8.0), Vec2::new(cw * span as f32 + 12.0 * (span as f32 - 1.0), th));
            if *wide {
                p.rect_filled(tr, CornerRadius::same(10), CARD);
                gradient(&p.with_clip_rect(tr.shrink(1.0)), tr, false, &[(0.0, rgba(151, 211, 247, 0.12)), (0.7, rgba(151, 211, 247, 0.0)), (1.0, rgba(151, 211, 247, 0.0))]);
                p.rect_stroke(tr, CornerRadius::same(10), Stroke::new(1.0, rgba(151, 211, 247, 0.25)), StrokeKind::Inside);
            } else {
                boxed(p, tr, 10.0, CARD, line());
            }
            p.text(tr.min + Vec2::new(18.0, 16.0), Align2::LEFT_TOP, *label, font(12.0, W::Regular), MUTED);
            let g = p.layout_no_wrap(v.clone(), font(24.0, W::Bold), FG);
            let gw = g.size().x;
            p.galley_with_override_text_color(tr.min + Vec2::new(18.0, 38.0), g, FG.gamma_multiply(a));
            if !small.is_empty() {
                p.text(tr.min + Vec2::new(18.0 + gw + 6.0, 38.0 + 22.0), Align2::LEFT_BOTTOM, small, font(12.0, W::Regular), MUTED);
            }
        }
        if age < 1.0 {
            ui.ctx().request_repaint();
        }
        // daily chart
        let rd = self.inst.range_days;
        let first = today - rd as i64 + 1;
        let mut vals = vec![0u64; rd];
        for s in &ss {
            let k = day_of(s.0) - first;
            if k >= 0 && (k as usize) < rd {
                vals[k as usize] += s.1;
            }
        }
        let total: u64 = vals.iter().sum();
        let fmt_day = |d: i64| {
            let (_, m, dd) = covers::ymd((d * 86400 - off).max(0) as u64);
            format!("{} {dd}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m as usize).saturating_sub(1).min(11)])
        };
        let labels: Vec<String> = (0..rd).map(|k| fmt_day(first + k as i64)).collect();
        let sub = format!("{} · {} – {}", dur(total), labels[0], labels[rd - 1]);
        let mut pick = None;
        chart(ui, "Daily playtime", &sub, &[("14", "2W"), ("30", "1M"), ("90", "3M")], &rd.to_string(), &mut pick, Some(total), &vals, &labels, if rd <= 14 { 2 } else if rd <= 30 { 5 } else { 15 }, "daily");
        if let Some(p) = pick {
            self.inst.range_days = p.parse().unwrap_or(14);
        }
        // when
        let mut day = [0u64; 7];
        let mut hour = [0u64; 24];
        for s in &ss {
            let t = s.0 as i64 + off;
            let dow = ((t.div_euclid(86400) + 4).rem_euclid(7)) as usize; // 1970-01-01 was a Thursday
            day[dow] += s.1;
            hour[(t.rem_euclid(86400) / 3600) as usize] += s.1;
        }
        let dn = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let best_day = (0..7).max_by_key(|&k| (day[k], std::cmp::Reverse(k))).unwrap_or(0);
        let sub = if ss.is_empty() { "No sessions yet".to_string() } else { format!("Most active on {}", dn[best_day]) };
        let by_day = self.inst.when_mode == "day";
        let (vals, labels): (Vec<u64>, Vec<String>) = if by_day { (day.to_vec(), dn.iter().map(|s| s.to_string()).collect()) } else { (hour.to_vec(), (0..24).map(|h| format!("{h}:00")).collect()) };
        let mut pick = None;
        chart(ui, "When you play", &sub, &[("day", "Day"), ("hour", "Hour")], &self.inst.when_mode.clone(), &mut pick, None, &vals, &labels, if by_day { 1 } else { 3 }, "when");
        if let Some(p) = pick {
            self.inst.when_mode = p;
        }
    }

    // ---------- logs ----------
    fn tab_logs(&mut self, ui: &mut Ui, i: &Instance) {
        if self.reload("", i) {
            self.inst.log_files = crate::files::logs(i);
            let has_live = self.live_log.get(&i.id).map(|l| !l.is_empty()).unwrap_or(false);
            let ok = match &self.inst.log_sel {
                Some(s) if s == "live" => has_live,
                Some(s) => self.inst.log_files.iter().any(|f| &f.name == s),
                None => false,
            };
            if !ok {
                self.inst.log_sel = if has_live { Some("live".into()) } else { self.inst.log_files.first().map(|f| f.name.clone()) };
                self.inst.log_text.clear();
            }
            if let Some(s) = self.inst.log_sel.clone().filter(|s| s != "live") {
                self.inst.log_text = crate::files::read_log(i, &s).unwrap_or_else(|e| format!("{e:#}"));
            }
        }
        let has_live = self.live_log.get(&i.id).map(|l| !l.is_empty()).unwrap_or(false);
        let mut opts: Vec<(String, String)> = Vec::new();
        if has_live {
            opts.push(("live".into(), "Live output".into()));
        }
        opts.extend(self.inst.log_files.iter().map(|f| (f.name.clone(), f.name.clone())));
        if opts.is_empty() {
            opts.push((String::new(), "No logs".into()));
        }
        ui.horizontal(|ui| {
            let mut sel = self.inst.log_sel.clone().unwrap_or_default();
            if widgets::dropdown(ui, "log-pick", &mut sel, &opts, 220.0) {
                self.inst.log_sel = Some(sel.clone());
                self.inst.loaded_key.clear();
                self.inst.log_text.clear();
            }
            let info = match self.inst.log_sel.as_deref() {
                Some("live") => "Streaming from the running game".to_string(),
                Some(s) => self.inst.log_files.iter().find(|f| f.name == s).map(|f| format!("{} {}", covers::date(f.modified), covers::clock(std::time::UNIX_EPOCH + std::time::Duration::from_secs(f.modified)))).unwrap_or_default(),
                None => "No logs recorded yet".into(),
            };
            ui.label(egui::RichText::new(info).font(font(12.0, W::Regular)).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::btn(ui, "Refresh", Some("refresh"), Kind::Normal, Size::Md, true).clicked() {
                    self.inst.loaded_key.clear();
                }
                if widgets::sq_btn(ui, "folder", true, "Open folder").clicked() {
                    crate::library::open_folder(i);
                }
            });
        });
        let w = ui.available_width();
        let h = (ui.ctx().content_rect().height() - 380.0).max(280.0);
        let (box_r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        ui.painter().rect(box_r, CornerRadius::same(10), black(0.18), Stroke::new(1.0, line()), StrokeKind::Inside);
        let mut b = ui.new_child(UiBuilder::new().max_rect(box_r.shrink(10.0)).layout(egui::Layout::top_down(egui::Align::Min)));
        b.horizontal(|ui| {
            let sw = ui.available_width() - 330.0;
            widgets::search(ui, &mut self.inst.log_q, "Search the log", sw, 34.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(l) = seg_text(ui, "log-lv", &[("all", "All"), ("errors", "Errors"), ("warnings", "Warnings"), ("info", "Info"), ("debug", "Debug")], &self.inst.log_level.clone()) {
                    self.inst.log_level = l;
                }
            });
        });
        let bar_y = b.cursor().min.y + 2.0;
        ui.painter().hline(box_r.x_range(), bar_y, Stroke::new(1.0, line()));
        b.add_space(10.0);
        let lines: Vec<String> = if self.inst.log_sel.as_deref() == Some("live") { self.live_log.get(&i.id).cloned().unwrap_or_default() } else { self.inst.log_text.lines().map(|s| s.to_string()).collect() };
        let q = self.inst.log_q.trim().to_lowercase();
        let lv = self.inst.log_level.clone();
        let shown: Vec<&String> = lines.iter().filter(|l| (lv == "all" || level_of(l) == lv) && (q.is_empty() || l.to_lowercase().contains(&q))).collect();
        let row_h = 18.6;
        egui::ScrollArea::both().id_salt("logview").auto_shrink([false, false]).stick_to_bottom(true).show_rows(&mut b, row_h, shown.len().max(1), |ui, range| {
            if shown.is_empty() {
                ui.label(egui::RichText::new("Nothing to show.").font(mono(12.0)).color(MUTED));
                return;
            }
            for l in &shown[range] {
                let col = match level_of(l) {
                    "errors" => PINK,
                    "warnings" => rgb(0xff, 0xd2, 0x7a),
                    "debug" => MUTED,
                    _ => rgb(0xc9, 0xd1, 0xdd),
                };
                ui.add(egui::Label::new(egui::RichText::new(l.as_str()).font(mono(12.0)).color(col)).extend().selectable(true));
            }
        });
    }

    // ---------- screenshots ----------
    fn tab_shots(&mut self, ui: &mut Ui, i: &Instance) {
        if self.reload("", i) {
            self.inst.shots = crate::files::screenshots(i);
        }
        let n = self.inst.shots.len();
        let folder = tb_head_with(ui, "Screenshots", &format!("{n} screenshot{} · press F2 in game to take one", if n == 1 { "" } else { "s" }));
        if folder {
            crate::library::open_folder(i);
        }
        if n == 0 {
            empty(ui, "No screenshots yet.");
            return;
        }
        let w = ui.available_width();
        let cols = ((w + 10.0) / 230.0).floor().max(1.0) as usize;
        let cw = (w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
        let ch = cw * 9.0 / 16.0;
        let shots: Vec<(String, u64)> = self.inst.shots.iter().map(|s| (s.name.clone(), s.modified)).collect();
        let rows = n.div_ceil(cols);
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + 10.0) - 10.0), Sense::hover());
        for (k, (name, modified)) in shots.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(grid.left() + (k % cols) as f32 * (cw + 10.0), grid.top() + (k / cols) as f32 * (ch + 10.0)), Vec2::new(cw, ch));
            if !ui.is_rect_visible(r) {
                continue;
            }
            let resp = ui.interact(r, Id::new(("shot", name)), Sense::click()).on_hover_cursor(egui::CursorIcon::ZoomIn);
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(9), white(0.04));
            let key = format!("shot:{}/{}", i.id, name);
            let path = i.game_dir().join("screenshots").join(name);
            if let Some(t) = self.img.get_with_max(&self.br, &key, false, 480, move || std::fs::read(&path).map_err(|e| e.to_string())) {
                cover_image(ui.painter(), &t, r, 9.0, 1.0, egui::Color32::WHITE);
            }
            let p = ui.painter();
            gradient(&p.with_clip_rect(r.shrink(1.0)), Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 36.0), r.max), true, &[(0.0, black(0.0)), (1.0, black(0.75))]);
            p.text(Pos2::new(r.left() + 10.0, r.bottom() - 7.0), Align2::LEFT_BOTTOM, format!("{} {}", covers::date(*modified), covers::clock(std::time::UNIX_EPOCH + std::time::Duration::from_secs(*modified))), font(11.0, W::Regular), FG2);
            p.rect_stroke(r, CornerRadius::same(9), Stroke::new(1.0, if resp.hovered() { line2() } else { line() }), StrokeKind::Inside);
            if resp.clicked() {
                self.open_modal(Viewer { id: i.id.clone(), name: name.clone() });
            }
        }
    }

    // ---------- clips ----------
    fn tab_clips(&mut self, ui: &mut Ui, i: &Instance) {
        if self.reload("", i) {
            self.inst.clips = crate::files::clips(i);
        }
        let n = self.inst.clips.len();
        let folder = tb_head_with(ui, "Clips", &format!("{n} clip{} · press F8 in game with VexClient to save one", if n == 1 { "" } else { "s" }));
        if folder {
            let d = crate::files::clips_dir(i);
            let _ = std::fs::create_dir_all(&d);
            let _ = open::that_detached(d);
        }
        if n == 0 {
            empty(ui, if i.vex { "No clips yet. Turn on instant replay in VexClient's Clips menu, then press F8 in game." } else { "No clips yet. Clips are saved by VexClient: add it to this instance to record them." });
            return;
        }
        let w = ui.available_width();
        let cols = ((w + 10.0) / 260.0).floor().max(1.0) as usize;
        let cw = (w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
        let ch = cw * 9.0 / 16.0;
        let clips: Vec<(String, u64, Option<u64>, u64)> = self.inst.clips.iter().map(|c| (c.name.clone(), c.modified, c.ms, c.size)).collect();
        let rows = n.div_ceil(cols);
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + 10.0) - 10.0), Sense::hover());
        for (k, (name, modified, ms, size)) in clips.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(grid.left() + (k % cols) as f32 * (cw + 10.0), grid.top() + (k / cols) as f32 * (ch + 10.0)), Vec2::new(cw, ch));
            if !ui.is_rect_visible(r) {
                continue;
            }
            let resp = ui.interact(r, Id::new(("clip", name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let t = hover_t(ui, resp.id, resp.hovered());
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(9), rgb(0x16, 0x1b, 0x24));
            let thumb = crate::files::clip_thumb(i, name);
            let key = format!("clip:{}/{}/{}", i.id, name, modified);
            if thumb.is_file() {
                if let Some(tex) = self.img.get_with_max(&self.br, &key, false, 480, move || std::fs::read(&thumb).map_err(|e| e.to_string())) {
                    cover_image(ui.painter(), &tex, r, 9.0, 1.0 + 0.04 * t, egui::Color32::WHITE);
                }
            }
            let p = ui.painter();
            gradient(&p.with_clip_rect(r.shrink(1.0)), Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 46.0), r.max), true, &[(0.0, black(0.0)), (1.0, black(0.8))]);
            // play button
            let c = r.center() - Vec2::new(0.0, 6.0);
            p.circle_filled(c, 20.0 + 3.0 * t, black(0.45 + 0.2 * t));
            p.circle_stroke(c, 20.0 + 3.0 * t, Stroke::new(1.5, white(0.5 + 0.4 * t)));
            icons::paint(p, "play", c + Vec2::new(1.5, 0.0), 18.0, FG);
            let title = widgets::ellipsize(p, name.trim_end_matches(".mp4"), &font(12.0, W::Semi), r.width() - 20.0);
            p.text(Pos2::new(r.left() + 10.0, r.bottom() - 22.0), Align2::LEFT_BOTTOM, title, font(12.0, W::Semi), FG);
            p.text(
                Pos2::new(r.left() + 10.0, r.bottom() - 7.0),
                Align2::LEFT_BOTTOM,
                format!("{} {} · {:.1} MB", covers::date(*modified), covers::clock(std::time::UNIX_EPOCH + std::time::Duration::from_secs(*modified)), *size as f64 / 1_000_000.0),
                font(11.0, W::Regular),
                FG2,
            );
            if let Some(ms) = ms {
                let s = ms / 1000;
                let g = p.layout_no_wrap(format!("{}:{:02}", s / 60, s % 60), font(11.0, W::Semi), FG);
                let br = Rect::from_min_size(Pos2::new(r.right() - 9.0 - g.size().x - 14.0, r.top() + 9.0), Vec2::new(g.size().x + 14.0, 20.0));
                p.rect_filled(br, CornerRadius::same(6), black(0.7));
                p.galley(Pos2::new(br.left() + 7.0, br.center().y - g.size().y / 2.0), g, FG);
            }
            p.rect_stroke(r, CornerRadius::same(9), Stroke::new(1.0, lerp_color(line(), line2(), t)), StrokeKind::Inside);
            // delete, top-left, while hovered
            let xr = Rect::from_min_size(r.min + Vec2::new(6.0, 6.0), Vec2::splat(28.0));
            let xresp = ui.interact(xr, Id::new(("clipdel", name)), Sense::click()).on_hover_text("Delete clip");
            if resp.hovered() || xresp.hovered() {
                ui.painter().circle_filled(xr.center(), 14.0, black(0.55));
                widgets::paint_ghost(ui, xr, &xresp, "trash", 14.0, FG2);
            }
            if xresp.clicked() {
                let (id, nm) = (i.id.clone(), name.clone());
                self.confirm(&format!("Delete {}?", name.trim_end_matches(".mp4")), "The clip is deleted from this PC. This can't be undone.", "Delete", true, move |a| {
                    match instances::get(&id).and_then(|inst| crate::files::delete_clip(&inst, &nm)) {
                        Ok(()) => a.toast("Clip deleted", false),
                        Err(e) => a.toast(format!("{e:#}"), true),
                    }
                    a.inst.reload_soon();
                });
            } else if resp.clicked() {
                // Plays in the PC's own video player.
                let _ = open::that_detached(crate::files::clips_dir(i).join(name));
            }
        }
    }

    // ---------- worlds ----------
    fn tab_worlds(&mut self, ui: &mut Ui, i: &Instance) {
        if self.reload("", i) {
            self.inst.worlds = crate::worlds::worlds(i);
        }
        let n = self.inst.worlds.len();
        if tb_head_with(ui, "Worlds", &format!("{n} world{} saved in this instance", if n == 1 { "" } else { "s" })) {
            crate::library::open_folder(i);
        }
        if n == 0 {
            empty(ui, "No worlds yet. Make one in game.");
            return;
        }
        let w = ui.available_width();
        let cols = ((w + 10.0) / 270.0).floor().max(1.0) as usize;
        let cw = (w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
        let ch = 78.0;
        let rows = n.div_ceil(cols);
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + 10.0) - 10.0), Sense::hover());
        let worlds: Vec<(String, u64, String, usize)> = self.inst.worlds.iter().map(|w| (w.folder.clone(), w.modified, w.icon.clone(), w.datapacks)).collect();
        for (k, (folder, modified, icon, dps)) in worlds.into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(grid.left() + (k % cols) as f32 * (cw + 10.0), grid.top() + (k / cols) as f32 * (ch + 10.0)), Vec2::new(cw, ch));
            let resp = ui.interact(r, Id::new(("world", &folder)), Sense::hover());
            let t = hover_t(ui, resp.id, resp.hovered());
            let p = ui.painter().clone();
            p.rect(r, CornerRadius::same(10), lerp_color(CARD, CARD_H, t), Stroke::new(1.0, lerp_color(line(), line2(), t)), StrokeKind::Inside);
            let ir = Rect::from_min_size(r.min + Vec2::new(12.0, 12.0), Vec2::splat(54.0));
            p.rect_filled(ir, CornerRadius::same(8), rgb(0x22, 0x2a, 0x36));
            let key = format!("world:{}/{}", i.id, folder);
            let tex = if icon.is_empty() { None } else { self.img.get_with(&self.br, &key, true, move || crate::images::data_url_bytes(&icon)) };
            match tex {
                Some(t) => {
                    p.add(egui::epaint::RectShape::filled(ir, CornerRadius::same(8), egui::Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
                }
                None => icons::paint(&p, "globe", ir.center(), 18.0, MUTED),
            }
            let tx = ir.right() + 12.0;
            let tw = r.right() - 42.0 - tx;
            let name = widgets::ellipsize(&p, &folder, &font(14.0, W::Semi), tw);
            p.text(Pos2::new(tx, r.center().y - 2.0), Align2::LEFT_BOTTOM, name, font(14.0, W::Semi), FG);
            p.text(Pos2::new(tx, r.center().y + 2.0), Align2::LEFT_TOP, format!("Played {} · {dps} data pack{}", ago(modified), if dps == 1 { "" } else { "s" }), font(11.0, W::Regular), MUTED);
            let xr = Rect::from_center_size(Pos2::new(r.right() - 12.0 - 15.0, r.center().y), Vec2::splat(30.0));
            let xresp = ui.interact(xr, Id::new(("wdel", &folder)), Sense::click()).on_hover_text("Delete world");
            widgets::paint_ghost(ui, xr, &xresp, "x", 16.0, MUTED);
            if xresp.clicked() {
                let id = i.id.clone();
                let f2 = folder.clone();
                self.confirm(&format!("Delete {folder}?"), "This world and everything built in it will be removed from this PC. This can't be undone.", "Delete world", true, move |a| {
                    if a.is_running(&id) {
                        return a.toast("Close the game first", true);
                    }
                    if let Err(e) = instances::get(&id).and_then(|inst| crate::worlds::delete_world(&inst, &f2)) {
                        a.toast(format!("{e:#}"), true);
                    }
                    a.inst.loaded_key.clear();
                });
            }
        }
    }

    // ---------- data packs ----------
    fn tab_datapacks(&mut self, ui: &mut Ui, i: &Instance) {
        if self.reload(&self.inst.dp_world.clone(), i) {
            self.inst.worlds = crate::worlds::worlds(i);
            if !self.inst.worlds.iter().any(|w| w.folder == self.inst.dp_world) {
                self.inst.dp_world = self.inst.worlds.first().map(|w| w.folder.clone()).unwrap_or_default();
            }
            self.inst.content = if self.inst.dp_world.is_empty() { Vec::new() } else { instances::list_content(i, &format!("datapack:{}", self.inst.dp_world)) };
        }
        if self.inst.worlds.is_empty() {
            tb_head(ui, "Data packs", "Data packs belong to a world");
            empty(ui, "No worlds yet. Make a world in game, then add data packs to it here.");
            return;
        }
        let n = self.inst.content.len();
        ui.horizontal(|ui| {
            let opts: Vec<(String, String)> = self.inst.worlds.iter().map(|w| (w.folder.clone(), w.folder.clone())).collect();
            let mut sel = self.inst.dp_world.clone();
            if widgets::dropdown(ui, "dp-world", &mut sel, &opts, 220.0) {
                self.inst.dp_world = sel;
                self.inst.loaded_key.clear();
            }
            ui.label(egui::RichText::new(format!("{n} data pack{}", if n == 1 { "" } else { "s" })).font(font(12.0, W::Regular)).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::btn(ui, "Add Content", Some("plus"), Kind::Primary, Size::Md, true).clicked() {
                    let world = self.inst.dp_world.clone();
                    self.browse_for(&i.id, "datapack", Some(world));
                }
            });
        });
        if n == 0 {
            empty(ui, "No data packs in this world yet.");
            return;
        }
        let kind = format!("datapack:{}", self.inst.dp_world);
        let files: Vec<(String, String, bool, u64, bool)> = self.inst.content.iter().map(|f| (f.file.clone(), f.name.clone(), f.enabled, f.size, f.managed)).collect();
        self.content_grid(ui, i, &kind, &files, false);
    }

    // ---------- mods / shaders / textures ----------
    fn tab_content(&mut self, ui: &mut Ui, i: &Instance, kind: &str) {
        if self.reload("", i) {
            self.inst.content = instances::list_content(i, kind);
            // look the files up again when the set of files changes
            let sig = format!("{}|{kind}|{}", i.id, self.inst.content.iter().map(|c| c.file.as_str()).collect::<Vec<_>>().join("/"));
            if sig != self.inst.meta_for {
                if !self.inst.meta_for.starts_with(&format!("{}|{kind}|", i.id)) {
                    self.inst.meta.clear();
                    self.inst.updates.clear();
                    self.inst.picked.clear();
                }
                self.inst.meta_for = sig.clone();
                let inst = i.clone();
                let k = kind.to_string();
                self.run(async move {
                    let meta = crate::modmeta::lookup(&inst, &k).await;
                    let list: Vec<_> = meta.values().cloned().collect();
                    let ups = crate::modmeta::updates(&inst, &k, &list).await;
                    Box::new(move |a: &mut App| {
                        if a.inst.meta_for == sig {
                            a.inst.meta = meta;
                            a.inst.updates = ups;
                        }
                    }) as Apply
                });
            }
        }
        let with_modules = kind == "mod" && i.vex;
        let chips: Vec<(&str, &str)> = if with_modules { vec![("all", "All"), ("HUD", "HUD"), ("Visuals", "Visuals"), ("Utility", "Utility"), ("local", "Local")] } else { vec![("all", "All"), ("on", "Enabled"), ("off", "Disabled")] };
        if !chips.iter().any(|(k, _)| *k == self.inst.c_filter) {
            self.inst.c_filter = "all".into();
        }
        ui.horizontal(|ui| {
            if let Some(f) = widgets::chips(ui, "cf", &chips, &self.inst.c_filter.clone()) {
                self.inst.c_filter = f;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::btn(ui, "Add Content", Some("plus"), Kind::Primary, Size::Md, true).clicked() {
                    self.browse_for(&i.id, kind, None);
                }
                if widgets::sq_btn(ui, "folder", true, "Open folder").clicked() {
                    let dir = instances::content_dir(i, kind);
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = open::that_detached(dir);
                }
                widgets::search(ui, &mut self.inst.c_q, "Search…", 210.0, 34.0);
            });
        });
        let q = self.inst.c_q.trim().to_lowercase();
        let hit = |s: &str| q.is_empty() || s.to_lowercase().contains(&q);
        let f = self.inst.c_filter.clone();
        let mods: Vec<&crate::welcome::Module> = if with_modules && f != "local" { crate::welcome::modules().iter().filter(|m| (f == "all" || m.cat == f) && (hit(&m.name) || hit(&m.desc))).collect() } else { Vec::new() };
        let files: Vec<(String, String, bool, u64, bool)> = if !with_modules || f == "all" || f == "local" {
            self.inst.content.iter().filter(|c| (with_modules || f == "all" || (f == "on") == c.enabled) && (hit(&c.name) || self.inst.meta.get(&c.file).map(|m| hit(&m.title) || hit(&m.author)).unwrap_or(false))).map(|c| (c.file.clone(), c.name.clone(), c.enabled, c.size, c.managed)).collect()
        } else {
            Vec::new()
        };
        if mods.is_empty() && files.is_empty() {
            let what = match kind {
                "mod" => "mods",
                "resourcepack" => "resource packs",
                _ => "shader packs",
            };
            empty(ui, &if self.inst.content.is_empty() { format!("No {what} yet.") } else { "Nothing matches.".into() });
            return;
        }
        let list = false;
        // modules first, as cards with descriptions
        if !mods.is_empty() {
            let w = ui.available_width();
            let cols = if list { 1 } else { ((w + 10.0) / 230.0).floor().max(1.0) as usize };
            let cw = (w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
            let ch = 92.0;
            let rows = mods.len().div_ceil(cols);
            let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + 10.0) - 10.0), Sense::hover());
            for (k, m) in mods.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(grid.left() + (k % cols) as f32 * (cw + 10.0), grid.top() + (k / cols) as f32 * (ch + 10.0)), Vec2::new(cw, ch));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                ui.interact(r, Id::new(("mod", &m.id)), Sense::hover()).on_hover_text("Turn it on in game from the VexClient menu");
                let p = ui.painter();
                p.rect(r, CornerRadius::same(9), rgba(30, 46, 120, 0.55), Stroke::new(1.0, rgba(151, 211, 247, 0.55)), StrokeKind::Inside);
                let ir = Rect::from_min_size(r.min + Vec2::new(14.0, 12.0), Vec2::splat(30.0));
                p.rect_filled(ir, CornerRadius::same(6), accent_soft());
                icons::paint_markup(p, &format!("mod-{}", m.id), &m.icon, ir.center(), 15.0, ACCENT_TEXT);
                let tx = ir.right() + 10.0;
                let nm = widgets::ellipsize(p, &m.name, &font(13.0, W::Semi), r.right() - 14.0 - tx);
                p.text(Pos2::new(tx, ir.top() - 1.0), Align2::LEFT_TOP, nm, font(13.0, W::Semi), FG);
                p.text(Pos2::new(tx, ir.bottom() + 1.0), Align2::LEFT_BOTTOM, "by VexClient · Built-in", font(11.0, W::Regular), MUTED);
                widgets::wrapped(p, Pos2::new(r.left() + 14.0, ir.bottom() + 8.0), &m.desc, font(11.0, W::Regular), FG2, r.width() - 28.0, 2);
            }
            ui.add_space(0.0);
        }
        if !files.is_empty() {
            let kind = kind.to_string();
            self.content_table(ui, i, &kind, &files);
        }
    }


    /// The Modrinth App's content table: pick boxes, icon, name and author, version and file, and
    /// update / on-off / remove / more on the right.
    fn content_table(&mut self, ui: &mut Ui, i: &Instance, kind: &str, files: &[(String, String, bool, u64, bool)]) {
        let w = ui.available_width();
        let row_h = 64.0;
        let head_h = 46.0;
        let (all, _) = ui.allocate_exact_size(Vec2::new(w, head_h + row_h * files.len() as f32), Sense::hover());
        let p = ui.painter().clone();
        p.rect(all, CornerRadius::same(12), rgba(12, 15, 20, 0.72), Stroke::new(1.0, line()), StrokeKind::Inside);
        let ver_x = all.left() + (all.width() * 0.46).max(300.0);
        let act_w = 4.0 * 34.0 + 22.0;

        // a pick box
        let pick = |ui: &mut Ui, c: Pos2, on: bool, id: Id| -> bool {
            let b = Rect::from_center_size(c, Vec2::splat(18.0));
            let r = ui.interact(b.expand(4.0), id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let p = ui.painter();
            if on {
                p.rect_filled(b, CornerRadius::same(5), ACCENT);
                icons::paint_w(p, "tick", b.center(), 12.0, ON_ACCENT, 3.0);
            } else {
                p.rect(b, CornerRadius::same(5), white(if r.hovered() { 0.08 } else { 0.03 }), Stroke::new(1.0, white(0.25)), StrokeKind::Inside);
            }
            r.clicked()
        };

        // header, or what to do with the picked files
        let head = Rect::from_min_size(all.min, Vec2::new(w, head_h));
        let picked: Vec<String> = files.iter().filter(|f| self.inst.picked.contains(&f.0)).map(|f| f.0.clone()).collect();
        let all_on = !files.is_empty() && picked.len() == files.len();
        if pick(ui, Pos2::new(head.left() + 26.0, head.center().y), all_on, Id::new(("pick-all", kind))) {
            if all_on {
                self.inst.picked.clear();
            } else {
                self.inst.picked = files.iter().map(|f| f.0.clone()).collect();
            }
        }
        if picked.is_empty() {
            p.text(Pos2::new(head.left() + 52.0, head.center().y), Align2::LEFT_CENTER, "Project", font(13.0, W::Semi), FG2);
            p.text(Pos2::new(ver_x, head.center().y), Align2::LEFT_CENTER, "Version", font(13.0, W::Semi), FG2);
            p.text(Pos2::new(head.right() - 18.0, head.center().y), Align2::RIGHT_CENTER, "Actions", font(13.0, W::Semi), FG2);
        } else {
            p.text(Pos2::new(head.left() + 52.0, head.center().y), Align2::LEFT_CENTER, format!("{} selected", picked.len()), font(13.0, W::Semi), FG);
            let mut x = head.right() - 14.0;
            for (label, what) in [("Remove", 2), ("Disable", 1), ("Enable", 0)] {
                let g = p.layout_no_wrap(label.into(), font(12.5, W::Semi), FG);
                let br = Rect::from_min_max(Pos2::new(x - g.size().x - 24.0, head.center().y - 15.0), Pos2::new(x, head.center().y + 15.0));
                x = br.left() - 8.0;
                let r = ui.interact(br, Id::new(("bulk", label)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let t = hover_t(ui, r.id, r.hovered());
                let danger = what == 2;
                p.rect_filled(br, CornerRadius::same(8), if danger { lerp_color(rgba(255, 90, 100, 0.14), rgba(255, 90, 100, 0.24), t) } else { lerp_color(white(0.07), white(0.13), t) });
                p.galley_with_override_text_color(br.center() - g.size() / 2.0, g, if danger { rgb(0xff, 0x8a, 0x92) } else { FG });
                if r.clicked() {
                    let mut err = None;
                    for f in files.iter().filter(|f| picked.contains(&f.0) && !f.4) {
                        let res = match what {
                            0 if !f.2 => toggle(i, kind, self.is_running(&i.id), &f.0),
                            1 if f.2 => toggle(i, kind, self.is_running(&i.id), &f.0),
                            2 => instances::delete_content(i, kind, &f.0),
                            _ => Ok(()),
                        };
                        if let Err(e) = res {
                            err = Some(format!("{e:#}"));
                        }
                    }
                    if let Some(e) = err {
                        self.toast(e, true);
                    }
                    self.inst.picked.clear();
                    self.inst.loaded_key.clear();
                }
            }
        }
        p.hline(all.x_range(), head.bottom(), Stroke::new(1.0, line()));

        for (k, (file, name, enabled, _size, managed)) in files.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(all.left(), head.bottom() + k as f32 * row_h), Vec2::new(w, row_h));
            if k > 0 {
                p.hline(r.x_range().shrink(1.0), r.top(), Stroke::new(1.0, white(0.04)));
            }
            if !ui.is_rect_visible(r) {
                continue;
            }
            let meta = self.inst.meta.get(file).cloned().unwrap_or_default();
            let hov = ui.rect_contains_pointer(r);
            if hov {
                p.rect_filled(r.shrink(1.0), CornerRadius::ZERO, white(0.025));
            }
            let a = if *enabled { 1.0 } else { 0.5 };
            if pick(ui, Pos2::new(r.left() + 26.0, r.center().y), self.inst.picked.contains(file), Id::new(("pick", kind, file))) {
                if !self.inst.picked.remove(file) {
                    self.inst.picked.insert(file.clone());
                }
            }
            // icon
            let ir = Rect::from_min_size(Pos2::new(r.left() + 52.0, r.center().y - 20.0), Vec2::splat(40.0));
            let tex = if meta.icon.starts_with("http") {
                self.img.get(&self.br, &meta.icon)
            } else if meta.icon.starts_with("data:") {
                let icon = meta.icon.clone();
                self.img.get_with(&self.br, &format!("modicon:{}", meta.sha1), false, move || crate::images::data_url_bytes(&icon))
            } else {
                None
            };
            match tex {
                Some(t) => cover_image(&p, &t, ir, 9.0, 1.0, egui::Color32::WHITE.gamma_multiply(a)),
                None => {
                    p.rect_filled(ir, CornerRadius::same(9), white(0.06 * a));
                    icons::paint(&p, "box", ir.center(), 19.0, MUTED.gamma_multiply(a));
                }
            }
            // name and author
            let tx = ir.right() + 12.0;
            let name_w = ver_x - 16.0 - tx;
            let title = if meta.title.is_empty() { name.clone() } else { meta.title.clone() };
            let ng = p.layout_no_wrap(widgets::ellipsize(&p, &title, &font(14.0, W::Semi), name_w), font(14.0, W::Semi), FG);
            let has_author = !meta.author.is_empty() || *managed;
            let ty = if has_author { r.center().y - ng.size().y - 1.0 } else { r.center().y - ng.size().y / 2.0 };
            p.galley_with_override_text_color(Pos2::new(tx, ty), ng, FG.gamma_multiply(a));
            if has_author {
                let by = if *managed { "Kept up to date by the launcher".to_string() } else { meta.author.clone() };
                p.text(Pos2::new(tx, r.center().y + 2.0), Align2::LEFT_TOP, widgets::ellipsize(&p, &by, &font(12.0, W::Regular), name_w), font(12.0, W::Regular), MUTED.gamma_multiply(a));
            }
            // version and file
            let vw = all.right() - act_w - 16.0 - ver_x;
            let ver = if meta.version.is_empty() { "Unknown version".to_string() } else { meta.version.clone() };
            let vg = p.layout_no_wrap(widgets::ellipsize(&p, &ver, &font(13.5, W::Semi), vw), font(13.5, W::Semi), FG);
            p.galley_with_override_text_color(Pos2::new(ver_x, r.center().y - vg.size().y - 1.0), vg, FG.gamma_multiply(a));
            p.text(Pos2::new(ver_x, r.center().y + 2.0), Align2::LEFT_TOP, widgets::ellipsize(&p, file.trim_end_matches(".disabled"), &font(12.0, W::Regular), vw), font(12.0, W::Regular), MUTED.gamma_multiply(a));

            // actions, right to left: more, remove, on/off, update
            let cy = r.center().y;
            let more_r = Rect::from_center_size(Pos2::new(r.right() - 14.0 - 14.0, cy), Vec2::splat(28.0));
            let mresp = ui.interact(more_r, Id::new(("cmore", kind, file)), Sense::click()).on_hover_text("More");
            widgets::paint_ghost(ui, more_r, &mresp, "dots-v", 16.0, FG2);
            if mresp.clicked() {
                let dir = instances::content_dir(i, kind);
                let path = dir.join(file);
                let mut items = vec![crate::app::CtxItem::Item {
                    icon: "folder",
                    label: "Show in folder".into(),
                    danger: false,
                    run: Some(Box::new(move |_a: &mut App| {
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
                    })),
                }];
                if !meta.project_id.is_empty() {
                    let url = format!("https://modrinth.com/project/{}", meta.project_id);
                    items.push(crate::app::CtxItem::Item { icon: "modrinth", label: "Open on Modrinth".into(), danger: false, run: Some(Box::new(move |_a: &mut App| { let _ = open::that_detached(url); })) });
                }
                let pos = more_r.left_bottom();
                self.show_ctx(pos, items);
            }
            let del_r = Rect::from_center_size(Pos2::new(more_r.left() - 6.0 - 14.0, cy), Vec2::splat(28.0));
            if !managed {
                let dresp = ui.interact(del_r, Id::new(("cdel", kind, file)), Sense::click()).on_hover_text("Remove");
                widgets::paint_ghost(ui, del_r, &dresp, "trash", 16.0, FG2);
                if dresp.clicked() {
                    if let Err(e) = instances::delete_content(i, kind, file) {
                        self.toast(format!("{e:#}"), true);
                    }
                    self.inst.picked.remove(file);
                    self.inst.loaded_key.clear();
                }
            }
            let sw = Rect::from_center_size(Pos2::new(del_r.left() - 8.0 - 20.0, cy), Vec2::new(40.0, 22.0));
            let sresp = ui.interact(sw, Id::new(("csw", kind, file)), Sense::click()).on_hover_text(if *managed { "Kept on by the launcher" } else if *enabled { "Disable" } else { "Enable" }).on_hover_cursor(egui::CursorIcon::PointingHand);
            let t = ui.ctx().animate_bool_with_time_and_easing(sresp.id, *enabled, 0.18, crate::theme::ease_out);
            p.rect_filled(sw, CornerRadius::same(11), lerp_color(white(0.12), ACCENT, t).gamma_multiply(if *managed { 0.5 } else { 1.0 }));
            p.circle_filled(Pos2::new(sw.left() + 11.0 + t * 18.0, cy), 8.0, if *enabled { ON_ACCENT } else { FG });
            if sresp.clicked() {
                if *managed {
                    self.toast("VexClient and Fabric API are kept up to date by the launcher", false);
                } else {
                    if let Err(e) = toggle(i, kind, self.is_running(&i.id), file) {
                        self.toast(format!("{e:#}"), true);
                    }
                    self.inst.loaded_key.clear();
                }
            }
            let up_r = Rect::from_center_size(Pos2::new(sw.left() - 8.0 - 14.0, cy), Vec2::splat(28.0));
            if let Some(u) = self.inst.updates.get(&meta.sha1).cloned().filter(|_| !managed) {
                let busy = self.inst.updating.contains(file);
                let uresp = ui.interact(up_r, Id::new(("cup", kind, file)), Sense::click()).on_hover_text(if busy { "Updating…".to_string() } else { format!("Update to {}", u.version) });
                let ut = hover_t(ui, uresp.id, uresp.hovered());
                if ut > 0.0 {
                    p.rect_filled(up_r, CornerRadius::same(7), rgba(62, 207, 142, 0.15 * ut));
                }
                icons::paint(&p, if busy { "refresh" } else { "dl" }, up_r.center(), 16.0, rgb(0x3e, 0xcf, 0x8e));
                if uresp.clicked() && !busy && self.is_running(&i.id) {
                    self.toast("Close Minecraft first: Windows won't let the launcher replace a mod the game is using.", true);
                } else if uresp.clicked() && !busy {
                    self.inst.updating.insert(file.clone());
                    let (inst, k, f) = (i.clone(), kind.to_string(), file.clone());
                    let title2 = title.clone();
                    self.run(async move {
                        let r = crate::modmeta::apply_update(&inst, &k, &f, &u).await;
                        Box::new(move |a: &mut App| {
                            a.inst.updating.remove(&f);
                            match r {
                                Ok(()) => a.toast(format!("Updated {title2} to {}", u.version), false),
                                Err(e) => a.toast(format!("Couldn't update {title2}: {e:#}"), true),
                            }
                            a.inst.loaded_key.clear();
                        }) as Apply
                    });
                }
            }
        }
        ui.add_space(20.0);
    }

    #[allow(dead_code)]
    fn content_grid(&mut self, ui: &mut Ui, i: &Instance, kind: &str, files: &[(String, String, bool, u64, bool)], list: bool) {
        let w = ui.available_width();
        let cols = if list { 1 } else { ((w + 10.0) / 230.0).floor().max(1.0) as usize };
        let gap = if list { 6.0 } else { 10.0 };
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = 56.0;
        let rows = files.len().div_ceil(cols);
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + gap) - gap), Sense::hover());
        for (k, (file, name, enabled, size, managed)) in files.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(grid.left() + (k % cols) as f32 * (cw + gap), grid.top() + (k / cols) as f32 * (ch + gap)), Vec2::new(cw, ch));
            if !ui.is_rect_visible(r) {
                continue;
            }
            let tip = if *managed { "Installed by the launcher" } else if *enabled { "Click to disable" } else { "Click to enable" };
            let resp = ui.interact(r, Id::new(("cc", kind, file)), Sense::click()).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
            let t = hover_t(ui, resp.id, resp.hovered());
            let p = ui.painter().clone();
            if *enabled {
                p.rect(r, CornerRadius::same(9), lerp_color(rgba(30, 46, 120, 0.55), rgba(38, 56, 140, 0.6), t), Stroke::new(1.0, rgba(151, 211, 247, 0.55)), StrokeKind::Inside);
            } else {
                p.rect(r, CornerRadius::same(9), CARD.gamma_multiply(0.55), Stroke::new(1.0, line().gamma_multiply(0.55)), StrokeKind::Inside);
            }
            let a = if *enabled { 1.0 } else { 0.55 };
            let ir = Rect::from_min_size(Pos2::new(r.left() + 14.0, r.center().y - 15.0), Vec2::splat(30.0));
            p.rect_filled(ir, CornerRadius::same(6), white(0.07 * a));
            icons::paint(&p, "file", ir.center(), 15.0, FG2.gamma_multiply(a));
            let tx = ir.right() + 10.0;
            let nm = widgets::ellipsize(&p, name, &font(13.0, W::Semi), r.right() - 40.0 - tx);
            p.text(Pos2::new(tx, r.center().y - 1.0), Align2::LEFT_BOTTOM, nm, font(13.0, W::Semi), FG.gamma_multiply(a));
            let meta = format!("{}{:.1} MB{}", if *managed { "Bundled · " } else { "Local · " }, *size as f64 / 1048576.0, if *enabled { "" } else { " · Disabled" });
            p.text(Pos2::new(tx, r.center().y + 1.0), Align2::LEFT_TOP, meta, font(11.0, W::Regular), MUTED.gamma_multiply(a));
            let mut deleted = false;
            if !managed {
                let xr = Rect::from_min_size(Pos2::new(r.right() - 30.0, r.top() + 6.0), Vec2::splat(24.0));
                let xresp = ui.interact(xr, Id::new(("ccx", kind, file)), Sense::click()).on_hover_text("Remove");
                let xt = hover_t(ui, xresp.id, xresp.hovered());
                if xt > 0.0 {
                    p.rect_filled(xr, CornerRadius::same(6), white(0.1 * xt));
                }
                icons::paint(&p, "x", xr.center(), 13.0, lerp_color(MUTED, FG, xt));
                if xresp.clicked() {
                    deleted = true;
                    if let Err(e) = instances::delete_content(i, kind, file) {
                        self.toast(format!("{e:#}"), true);
                    }
                    self.inst.loaded_key.clear();
                }
            }
            if resp.clicked() && !deleted {
                if *managed {
                    self.toast("VexClient and Fabric API are kept up to date by the launcher", false);
                } else {
                    if let Err(e) = toggle(i, kind, self.is_running(&i.id), file) {
                        self.toast(format!("{e:#}"), true);
                    }
                    self.inst.loaded_key.clear();
                }
            }
        }
    }

    // ---------- settings ----------
    fn tab_settings(&mut self, ui: &mut Ui, i: &Instance) {
        if self.inst.settings_for != i.id {
            self.inst.settings_for = i.id.clone();
            self.inst.jvm = i.jvm_args.clone();
            self.inst.win_w = i.width.to_string();
            self.inst.win_h = i.height.to_string();
            self.inst.mem = i.memory_mb as f32;
        }
        let modded = i.loader != "vanilla" && !i.loader.is_empty();
        let key = format!("{}|{}", i.loader, i.mc_version);
        if modded && self.inst.loaders_for != key {
            self.inst.loaders_for = key;
            self.inst.loaders = None;
            let (mc, loader) = (i.mc_version.clone(), i.loader.clone());
            self.run(async move {
                let r = crate::loaders::versions(&loader, &mc).await;
                Box::new(move |a: &mut App| {
                    a.inst.loaders = Some(r.map(|l| l.into_iter().take(30).collect()).unwrap_or_default());
                }) as Apply
            });
        }
        set_h(ui, "Instance");
        srow(ui, "edit", "Instance Details", "Change this instance's name and cover image, or remove it from your list.", |ui| {
            if widgets::btn(ui, "Delete", None, Kind::Danger, Size::Sm, true).clicked() {
                let id = i.id.clone();
                self.confirm(&format!("Delete {}?", i.name), "This removes its worlds, mods and settings from this PC. It can't be undone.", "Delete", true, move |a| {
                    if a.is_running(&id) {
                        return a.toast("Close the game first", true);
                    }
                    match instances::delete(&id) {
                        Ok(()) => {
                            a.refresh();
                            a.go(Page::Library);
                        }
                        Err(e) => a.toast(format!("{e:#}"), true),
                    }
                });
            }
            if widgets::btn(ui, "Edit", None, Kind::Normal, Size::Sm, true).clicked() {
                self.open_modal(crate::library::CoverPicker::new(&i.id, true));
            }
        });
        srow(ui, "refresh", "Check for Updates", "Run the same update checks as pressing Launch: the loader, VexClient and Fabric API.", |ui| {
            if widgets::btn(ui, "Check for Updates", None, Kind::Normal, Size::Sm, true).clicked() {
                self.toast("Updates are checked every time you press Launch: VexClient, Fabric API and the loader are kept current then.", false);
            }
        });
        srow(ui, "folder", "Game Directory", "Worlds, mods, screenshots and settings for this instance live in its own folder.", |ui| {
            if widgets::btn(ui, "Open folder", None, Kind::Normal, Size::Sm, true).clicked() {
                crate::library::open_folder(i);
            }
        });
        let lname = crate::loaders::name(&i.loader);
        let title = if modded { format!("{lname} Version") } else { "Mod Loader".to_string() };
        let about = if modded { format!("Which {lname} version to run. Changing it installs that version on the next launch.") } else { "Vanilla instances don't use a loader.".to_string() };
        srow(ui, "layers", &title, &about, |ui| {
            let mut opts = vec![(String::new(), if i.loader == "forge" { "Recommended".to_string() } else { "Newest stable".to_string() })];
            opts.extend(self.inst.loaders.clone().unwrap_or_default().into_iter().map(|v| (v.clone(), v)));
            let mut v = i.loader_version.clone();
            let changed = ui.add_enabled_ui(modded, |ui| widgets::dropdown(ui, "is-loader", &mut v, &opts, 180.0)).inner;
            if changed {
                save_inst(self, &i.id, |x| x.loader_version = v.clone());
            }
        });
        set_h(ui, "Java & Memory");
        let default_mem = self.cfg.memory_mb;
        srow(ui, "mem", "Memory", &format!("How much RAM this instance may use. Leave the box empty to use the launcher default ({default_mem} MB)."), |ui| {
            let mut m = self.inst.mem as u32;
            if widgets::mem_slider(ui, Id::new(("inst-mem", &i.id)), &mut m, Some(default_mem), 420.0) {
                save_inst(self, &i.id, |x| x.memory_mb = m);
            }
            self.inst.mem = m as f32;
        });
        srow(ui, "java", "Java Arguments", "Extra arguments added when the game starts.", |ui| {
            let r = widgets::input(ui, &mut self.inst.jvm, "-XX:+UseZGC", 260.0);
            if r.lost_focus() && self.inst.jvm != i.jvm_args {
                let v = self.inst.jvm.clone();
                save_inst(self, &i.id, |x| x.jvm_args = v.clone());
            }
        });
        set_h(ui, "Window");
        srow(ui, "screen", "Window Size", "0 × 0 uses the launcher default.", |ui| {
            let rh = widgets::input(ui, &mut self.inst.win_h, "0", 90.0);
            ui.label(egui::RichText::new("×").color(MUTED));
            let rw = widgets::input(ui, &mut self.inst.win_w, "0", 90.0);
            if rw.lost_focus() || rh.lost_focus() {
                let (w, h) = (self.inst.win_w.trim().parse().unwrap_or(0), self.inst.win_h.trim().parse().unwrap_or(0));
                if w != i.width || h != i.height {
                    save_inst(self, &i.id, |x| {
                        x.width = w;
                        x.height = h;
                    });
                }
            }
        });
    }

    /// "Add Content" from an instance: Browse with this instance as the target.
    pub fn browse_for(&mut self, id: &str, kind: &str, world: Option<String>) {
        self.browse.kind = kind.to_string();
        self.browse.target = Some(id.to_string());
        self.browse.from = Some(id.to_string());
        self.browse.world = world;
        self.browse.reset();
        self.go(Page::Browse);
    }
}

fn save_inst(app: &mut App, id: &str, f: impl FnOnce(&mut Instance)) {
    match instances::get(id).and_then(|mut i| {
        f(&mut i);
        i.save()
    }) {
        Ok(()) => {
            app.refresh();
            app.toast("Saved", false);
        }
        Err(e) => app.toast(format!("{e:#}"), true),
    }
}

pub fn back_link(ui: &mut Ui, text: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), font(13.0, W::Regular), FG2);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 20.0, 20.0), Sense::click());
    let t = hover_t(ui, resp.id, resp.hovered());
    let c = lerp_color(FG2, FG, t);
    icons::paint(ui.painter(), "back", Pos2::new(r.left() + 7.0, r.center().y), 14.0, c);
    ui.painter().galley_with_override_text_color(Pos2::new(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, c);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn tb_head(ui: &mut Ui, title: &str, sub: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(egui::RichText::new(title).font(font(18.0, W::Bold)).color(FG));
        ui.label(egui::RichText::new(sub).font(font(13.0, W::Regular)).color(MUTED));
    });
}

/// A tab heading with an Open folder button on the right; returns whether it was clicked.
fn tb_head_with(ui: &mut Ui, title: &str, sub: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        tb_head(ui, title, sub);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            clicked = widgets::sq_btn(ui, "folder", true, "Open folder").clicked();
        });
    });
    clicked
}

pub fn banner(ui: &mut Ui, text: &str) {
    let w = ui.available_width();
    let g = ui.painter().layout(text.to_string(), font(13.0, W::Regular), FG2, w - 32.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y + 32.0), Sense::hover());
    boxed(ui.painter(), r, 10.0, CARD, line());
    ui.painter().galley_with_override_text_color(Pos2::new(r.center().x - g.size().x / 2.0, r.top() + 16.0), g, FG2);
}

pub fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| ui.label(egui::RichText::new(text).font(font(14.0, W::Regular)).color(MUTED)));
    ui.add_space(40.0);
}

fn set_h(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    let mut job = egui::text::LayoutJob::default();
    job.append(&text.to_uppercase(), 0.0, egui::TextFormat { font_id: font(11.0, W::Semi), color: MUTED, extra_letter_spacing: 0.9, ..Default::default() });
    ui.label(job);
}

/// `.srow`: icon, title and text on the left, controls on the right.
pub fn srow(ui: &mut Ui, icon: &str, title: &str, text: &str, ctl: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 66.0), Sense::hover());
    boxed(ui.painter(), r, 10.0, CARD, line());
    icons::paint(ui.painter(), icon, Pos2::new(r.left() + 16.0 + 10.0, r.center().y), 20.0, FG2);
    let tx = r.left() + 16.0 + 20.0 + 16.0;
    let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(tx, r.top()), Pos2::new(r.right() - 16.0, r.bottom()))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    ctl(&mut c);
    let ctl_w = c.min_rect().width();
    let tw = (r.right() - 16.0 - ctl_w - 16.0 - tx).max(80.0);
    let p = ui.painter();
    let g1 = p.layout(title.to_string(), font(14.0, W::Semi), FG, tw);
    let g2 = p.layout(text.to_string(), font(12.0, W::Regular), MUTED, tw);
    let th = g1.size().y + g2.size().y;
    let y = r.center().y - th / 2.0;
    p.galley_with_override_text_color(Pos2::new(tx, y), g1.clone(), FG);
    p.galley_with_override_text_color(Pos2::new(tx, y + g1.size().y), g2, MUTED);
}

/// `.seg` with text buttons.
pub fn seg_text(ui: &mut Ui, id: &str, items: &[(&str, &str)], current: &str) -> Option<String> {
    let p = ui.painter().clone();
    let gs: Vec<_> = items.iter().map(|(_, l)| p.layout_no_wrap(l.to_string(), font(12.0, W::Medium), FG)).collect();
    let total: f32 = gs.iter().map(|g| g.size().x + 20.0).sum::<f32>() + 2.0 * (items.len() as f32 - 1.0) + 6.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, 30.0), Sense::hover());
    p.rect(rect, CornerRadius::same(9), white(0.04), Stroke::new(1.0, line2()), StrokeKind::Inside);
    let mut x = rect.left() + 3.0;
    let mut out = None;
    for (k, (key, _)) in items.iter().enumerate() {
        let w = gs[k].size().x + 20.0;
        let r = Rect::from_min_size(Pos2::new(x, rect.top() + 3.0), Vec2::new(w, 24.0));
        let resp = ui.interact(r, Id::new((id, *key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = *key == current;
        let t = hover_t(ui, resp.id, resp.hovered());
        if on {
            p.rect_filled(r, CornerRadius::same(6), white(0.1));
        }
        p.galley(r.center() - gs[k].size() / 2.0, gs[k].clone(), if on { FG } else { lerp_color(MUTED, FG, t) });
        if resp.clicked() && !on {
            out = Some(key.to_string());
        }
        x += w + 2.0;
    }
    out
}

/// A bar chart card like the old `.chart`.
#[allow(clippy::too_many_arguments)]
fn chart(ui: &mut Ui, title: &str, sub: &str, seg: &[(&str, &str)], seg_cur: &str, pick: &mut Option<String>, legend: Option<u64>, vals: &[u64], labels: &[String], every: usize, id: &str) {
    let w = ui.available_width();
    let h = 16.0 + 40.0 + if legend.is_some() { 30.0 } else { 0.0 } + 170.0 + 22.0 + 16.0;
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    boxed(ui.painter(), r, 10.0, CARD, line());
    let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(Vec2::new(18.0, 16.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    c.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(egui::RichText::new(title).font(font(16.0, W::Semi)).color(FG));
            ui.label(egui::RichText::new(sub).font(font(12.0, W::Regular)).color(MUTED));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if let Some(k) = seg_text(ui, id, seg, seg_cur) {
                *pick = Some(k);
            }
        });
    });
    let p = ui.painter().clone();
    let mut y = r.top() + 16.0 + 46.0;
    if let Some(total) = legend {
        let g = p.layout_no_wrap(format!("Total {}", dur(total)), font(11.0, W::Regular), FG2);
        let lr = Rect::from_min_size(Pos2::new(r.left() + 18.0, y), Vec2::new(g.size().x + 31.0, 20.0));
        p.rect_filled(lr, CornerRadius::same(6), white(0.05));
        p.rect_filled(Rect::from_center_size(Pos2::new(lr.left() + 12.0, lr.center().y), Vec2::splat(7.0)), CornerRadius::same(2), ACCENT);
        p.galley(Pos2::new(lr.left() + 22.0, lr.center().y - g.size().y / 2.0), g, FG2);
        y += 30.0;
    }
    let plot = Rect::from_min_max(Pos2::new(r.left() + 18.0 + 36.0, y + 8.0), Pos2::new(r.right() - 18.0, y + 170.0));
    let max = vals.iter().copied().max().unwrap_or(0);
    let top = if max == 0 { 60 } else if max <= 3600 { max.div_ceil(600) * 600 } else { max.div_ceil(3600) * 3600 };
    for f in [1.0f32, 0.5, 0.0] {
        let gy = plot.bottom() - plot.height() * f;
        p.hline(plot.x_range(), gy, Stroke::new(1.0, line()));
        p.text(Pos2::new(plot.left() - 6.0, gy), Align2::RIGHT_CENTER, dur((top as f32 * f) as u64), font(10.0, W::Regular), MUTED);
    }
    let n = vals.len().max(1);
    let bw = (plot.width() - 4.0 * (n as f32 - 1.0)) / n as f32;
    let grow = crate::theme::tween(ui.ctx(), Id::new((id, "grow", seg_cur)), 1.0, 0.5);
    let hover = ui.ctx().pointer_hover_pos();
    for (k, v) in vals.iter().enumerate() {
        let x = plot.left() + k as f32 * (bw + 4.0);
        let col_r = Rect::from_min_max(Pos2::new(x, plot.top()), Pos2::new(x + bw, plot.bottom()));
        let hov = hover.map(|h| col_r.contains(h)).unwrap_or(false);
        if *v == 0 {
            p.rect_filled(Rect::from_min_max(Pos2::new(x, plot.bottom() - 3.0), Pos2::new(x + bw, plot.bottom())), CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, white(0.07));
        } else {
            let hgt = plot.height() * (*v as f32 / top as f32) * grow;
            p.rect_filled(Rect::from_min_max(Pos2::new(x, plot.bottom() - hgt), Pos2::new(x + bw, plot.bottom())), CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, if hov { ACCENT_H } else { ACCENT });
        }
        if hov {
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), Id::new((id, "tip")), egui::PopupAnchor::Pointer).show(|ui| {
                ui.label(format!("{}: {}", labels[k], dur(*v)));
            });
        }
        if k % every == 0 {
            p.text(Pos2::new(x + bw / 2.0, plot.bottom() + 6.0), Align2::CENTER_TOP, &labels[k], font(10.0, W::Regular), MUTED);
        }
    }
    if grow < 1.0 {
        ui.ctx().request_repaint();
    }
}

// ---------- screenshot viewer ----------

struct Viewer {
    id: String,
    name: String,
}

impl Modal for Viewer {
    fn width(&self) -> f32 {
        1000.0
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let mut keep = true;
        ui.horizontal(|ui| {
            dialogs::title(ui, &self.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_ic(ui, "x", 30.0, 16.0, "Close").clicked() {
                    keep = false;
                }
            });
        });
        let Some(inst) = app.instance(&self.id).cloned() else { return false };
        let path = inst.game_dir().join("screenshots").join(&self.name);
        let key = format!("shotfull:{}/{}", self.id, self.name);
        let w = ui.available_width();
        let max_h = ui.ctx().content_rect().height() * 0.64;
        if let Some(t) = app.img.get_with_max(&app.br, &key, false, 2560, move || std::fs::read(&path).map_err(|e| e.to_string())) {
            let s = t.size_vec2();
            let k = (w / s.x).min(max_h / s.y);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, s.y * k), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(10), egui::Color32::BLACK);
            let ir = Rect::from_center_size(r.center(), s * k);
            ui.painter().add(egui::epaint::RectShape::filled(ir, CornerRadius::same(10), egui::Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
        } else {
            ui.allocate_exact_size(Vec2::new(w, max_h * 0.6), Sense::hover());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::btn(ui, "Open folder", None, Kind::Normal, Size::Md, true).clicked() {
                crate::library::open_folder(&inst);
            }
            if widgets::btn(ui, "Delete", None, Kind::Danger, Size::Md, true).clicked() {
                let (id, name) = (self.id.clone(), self.name.clone());
                app.confirm("Delete this screenshot?", &format!("{name} will be removed from this PC. This can't be undone."), "Delete", true, move |a| {
                    if let Err(e) = instances::get(&id).and_then(|i| crate::files::delete_screenshot(&i, &name)) {
                        a.toast(format!("{e:#}"), true);
                    }
                    a.img.forget(&format!("shot:{id}/{name}"));
                    a.inst.loaded_key.clear();
                });
            }
        });
        keep
    }
}

/// Switches content on or off. Resource packs are switched in the game's options.txt, which Minecraft
/// rewrites while it runs, so while it is running they are switched in game instead.
fn toggle(i: &crate::instances::Instance, kind: &str, running: bool, file: &str) -> anyhow::Result<()> {
    if running && kind == "resourcepack" {
        anyhow::bail!("Minecraft is running: switch resource packs in game (Options › Resource Packs), or close the game first.");
    }
    instances::toggle_content(i, kind, file)
}
