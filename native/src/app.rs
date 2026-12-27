//! The launcher window: state, the top bar, the background art, menus, toasts and dialogs.
//! Each page lives in its own file as more `impl App` blocks.

use crate::auth::{self, Account};
use crate::bridge::{Bridge, Ev, EvSender, Promise};
use crate::config::{self, Config};
use crate::icons;
use crate::images::Images;
use crate::instances::{self, Instance};
use crate::theme::*;
use crate::widgets::{self, hover_t};
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

pub type Apply = Box<dyn FnOnce(&mut App) + Send>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Home,
    Library,
    Instance,
    Browse,
    Wardrobe,
    Skin,
}

/// A dialog over the window. `show` returns false to close it.
pub trait Modal {
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool;
    /// Width of the dialog box.
    fn width(&self) -> f32 {
        460.0
    }
    /// Dialogs with their own layout (settings, pickers) draw edge to edge.
    fn padded(&self) -> bool {
        true
    }
    fn height(&self) -> Option<f32> {
        None
    }
    /// A picture behind the dialog's contents: the autumn lake for every pop-up.
    fn backdrop(&self) -> Option<&'static str> {
        Some("asset:update-bg.webp")
    }
}

pub struct Note {
    pub text: String,
    pub bad: bool,
    pub at: std::time::SystemTime,
}

/// What the old UI kept in localStorage.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct UiState {
    pub news_seen: u64,
    pub groups: Vec<String>,
    /// The Library's own order (instance ids), set by dragging cards.
    pub lib_order: Vec<String>,
    pub lib_view: String,
    pub browse_view: String,
    /// Off by default: updates install by themselves. On: only the Update button installs them.
    pub manual_updates: bool,
    /// The version that last ran, to say "Updated to …" once after an update.
    pub last_version: String,
    /// The downloaded update's version and patch notes, shown as "What's new" once it is installed.
    pub pending_notes: Option<(String, String)>,
}

impl UiState {
    fn path() -> std::path::PathBuf {
        config::root().join("launcher-ui.json")
    }
    pub fn load() -> UiState {
        config::read_json(&Self::path()).unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = config::write_json(&Self::path(), self);
    }
}

pub struct App {
    pub br: Bridge,
    pub ev: EvSender,
    pub img: Images,
    pub cfg: Config,
    pub accounts: Vec<Account>,
    pub instances: Vec<Instance>,
    pub games: Arc<Mutex<HashMap<String, tokio::sync::oneshot::Sender<()>>>>,
    pub ui_state: UiState,
    pub page: Page,
    pub page_changed: f64,
    jobs: Vec<Promise<Apply>>,
    pub busy: Option<String>,
    pub progress: Option<(String, usize, usize)>,
    toast: Option<(String, bool, f64)>,
    pub notes: Vec<Note>,
    pub bell_dot: bool,
    pub live: bool,
    pub modal: Option<Box<dyn Modal>>,
    modal_opened: f64,
    pub live_log: HashMap<String, Vec<String>>,
    pub update: Option<crate::updater::Release>,
    pub update_checked_at: f64,
    pub update_checking: bool,
    /// install_update has asked for the newest release (set for the second pass).
    pub update_latest_asked: bool,
    pub last_input: f64,
    bg_now: String,
    bg_prev: String,
    bg_changed: f64,
    pub home: crate::home::HomeState,
    pub lib: crate::library::LibState,
    pub inst: crate::instance::InstState,
    pub browse: crate::browse::BrowseState,
    pub ward: crate::wardrobe::WardState,
    pub skin: crate::skin::SkinState,
    pub welcome: crate::welcome::WelcomeState,
    pub ctx_menu: Option<(Pos2, Vec<CtxItem>)>,
    pub gl: Option<Arc<eframe::glow::Context>>,
    pub cosmetics: Option<crate::gl3d::Renderer>,
    /// What's playing on this PC, for the Home media card.
    pub media: crate::media::Media,
    pub media_art: Option<(u64, egui::TextureHandle)>,
    pub media_last: crate::media::Now,
}

/// A row in the right-click menu.
pub enum CtxItem {
    Item { icon: &'static str, label: String, danger: bool, run: Option<Apply> },
    Sep,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        install_fonts(&cc.egui_ctx);
        install_style(&cc.egui_ctx);
        let br = Bridge::new(cc.egui_ctx.clone());
        let ev = br.sender();
        let ev2 = ev.clone();
        crate::net::set_sink(move |_, label, done, total| ev2.send(Ev::Progress { label: label.to_string(), done, total }));
        let ui_state = UiState::load();
        let mut app = App {
            media: crate::media::Media::start(cc.egui_ctx.clone()),
            media_art: None,
            media_last: Default::default(),
            ev,
            img: Images::default(),
            cfg: Config::load(),
            accounts: auth::load_accounts(),
            instances: instances::list(),
            games: Default::default(),
            page: Page::Home,
            page_changed: 0.0,
            jobs: Vec::new(),
            busy: None,
            progress: None,
            toast: None,
            notes: Vec::new(),
            bell_dot: false,
            live: false,
            modal: None,
            modal_opened: 0.0,
            live_log: HashMap::new(),
            update: None,
            update_checked_at: 0.0,
            update_checking: false,
            update_latest_asked: false,
            last_input: 0.0,
            bg_now: String::new(),
            bg_prev: String::new(),
            bg_changed: -10.0,
            home: Default::default(),
            lib: crate::library::LibState::new(&ui_state),
            inst: Default::default(),
            browse: crate::browse::BrowseState::new(&ui_state),
            ward: Default::default(),
            skin: Default::default(),
            welcome: Default::default(),
            ctx_menu: None,
            gl: cc.gl.clone(),
            cosmetics: None,
            ui_state,
            br,
        };
        // background work that runs for the whole session
        let ev = app.ev.clone();
        app.br.rt.spawn(crate::live::live_sync(ev));
        app.load_news();
        app.adopt_running();
        app.check_updates();
        let cur = crate::updater::current().to_string();
        // test builds share the settings file: they leave "what was last run" to the installed launcher
        if app.ui_state.last_version != cur && !cfg!(debug_assertions) {
            // a new version may bring a new icon: have Windows redraw pinned and Start menu shortcuts
            #[cfg(windows)]
            unsafe {
                use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
                SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
            }
            if !app.ui_state.last_version.is_empty() && crate::updater::is_newer(&cur, &app.ui_state.last_version) {
                app.note(format!("The launcher updated to {cur}"), false);
                let notes = app.ui_state.pending_notes.take().filter(|(v, _)| *v == cur).map(|(_, n)| n).unwrap_or_default();
                let rel = crate::updater::Release { version: cur.clone(), notes, ..Default::default() };
                app.open_modal(crate::dialogs::UpdateDialog { rel, after: true });
            }
            app.ui_state.last_version = cur;
            app.ui_state.save();
        }
        app
    }

    // ---------- updates ----------

    /// Looks for a newer launcher and downloads it in the background (signed and checked).
    pub fn check_updates(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_checked_at = self.now();
        self.run(async {
            let r = match crate::updater::check().await {
                Ok(Some(rel)) => crate::updater::download(&rel).await.map(|_| Some(rel)),
                other => other,
            };
            Box::new(move |app: &mut App| {
                app.update_checking = false;
                if let Ok(Some(rel)) = r {
                    // a newer release replaces one that was waiting
                    if app.update.as_ref().map(|u| crate::updater::is_newer(&rel.version, &u.version)).unwrap_or(true) {
                        app.update_ready(rel);
                    }
                }
            }) as Apply
        });
    }

    /// A newer launcher is downloaded: remember its patch notes for after the restart.
    pub fn update_ready(&mut self, rel: crate::updater::Release) {
        self.note(format!("Launcher {} is ready to install", rel.version), false);
        self.ui_state.pending_notes = Some((rel.version.clone(), rel.notes_since(crate::updater::current())));
        self.ui_state.save();
        #[cfg(debug_assertions)]
        if std::env::var("VEX_DEV_PAGE").as_deref() == Ok("update") {
            self.open_modal(crate::dialogs::UpdateDialog { rel: rel.clone(), after: false });
        }
        self.update = Some(rel);
    }

    /// Every frame: check every 30 minutes, and once an update is downloaded, restart into it when the
    /// launcher isn't in use (no game, no task, nothing open, no input for 2 minutes).
    fn update_tick(&mut self, ctx: &egui::Context) {
        let now = self.now();
        if ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving()) {
            self.last_input = now;
        }
        // keep looking every 30 minutes, also while an update waits, so the newest one is what installs
        if now - self.update_checked_at > 30.0 * 60.0 {
            self.check_updates();
        }
        if self.update.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_secs(60));
            return;
        }
        if self.ui_state.manual_updates {
            return;
        }
        #[cfg(debug_assertions)]
        let wait = std::env::var("VEX_UPDATE_IDLE").ok().and_then(|s| s.parse().ok()).unwrap_or(120.0);
        #[cfg(not(debug_assertions))]
        let wait = 120.0;
        let idle = now - self.last_input >= wait;
        let free = self.games.lock().unwrap().is_empty() && self.busy.is_none() && self.modal.is_none() && self.progress.is_none();
        if idle && free {
            if let Some(rel) = self.update.clone() {
                self.install_update(rel, true);
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs(15));
        }
    }

    /// Installs a downloaded update and restarts. If the downloaded file has gone missing, it is
    /// fetched again first.
    pub fn install_update(&mut self, rel: crate::updater::Release, auto: bool) {
        // ask once more for the newest release, so several releases in a row are one restart
        if !self.update_latest_asked {
            self.update_latest_asked = true;
            self.update_checking = true;
            self.run(async move {
                let newest = crate::updater::check().await.ok().flatten().filter(|n| crate::updater::is_newer(&n.version, &rel.version));
                let r = match newest {
                    Some(n) => crate::updater::download(&n).await.map(|_| n),
                    None => Ok(rel),
                };
                Box::new(move |a: &mut App| {
                    a.update_checking = false;
                    match r {
                        Ok(rel) => {
                            a.update = Some(rel.clone());
                            a.ui_state.pending_notes = Some((rel.version.clone(), rel.notes_since(crate::updater::current())));
                            a.ui_state.save();
                            a.install_update(rel, auto);
                        }
                        Err(e) => a.update_failed("", &format!("{e:#}"), auto),
                    }
                    a.update_latest_asked = false;
                }) as Apply
            });
            return;
        }
        if let Some(path) = crate::updater::staged_file(&rel) {
            if let Err(e) = crate::updater::install_and_restart(&path) {
                self.update_failed(&rel.version, &format!("{e:#}"), auto);
            }
            return;
        }
        if !auto {
            self.toast(format!("Downloading launcher {}…", rel.version), false);
        }
        // no second automatic try while this one downloads
        self.ui_state.manual_updates |= auto;
        self.run(async move {
            let r = crate::updater::download(&rel).await;
            Box::new(move |a: &mut App| match r {
                Ok(path) => {
                    if let Err(e) = crate::updater::install_and_restart(&path) {
                        a.update_failed(&rel.version, &format!("{e:#}"), auto);
                    }
                }
                Err(e) => a.update_failed(&rel.version, &format!("{e:#}"), auto),
            }) as Apply
        });
    }

    fn update_failed(&mut self, version: &str, e: &str, auto: bool) {
        self.note(format!("Couldn't install launcher {version}: {e}"), true);
        if auto {
            self.ui_state.manual_updates = true; // stop retrying; the Update button still works
        } else {
            self.toast(format!("Couldn't update: {e}"), true);
        }
    }

    // ---------- shared helpers ----------

    /// Runs async work; its result changes the app on the UI thread when it's done.
    pub fn run(&mut self, fut: impl Future<Output = Apply> + Send + 'static) {
        let p = self.br.spawn(fut);
        self.jobs.push(p);
    }

    pub fn run_blocking(&mut self, f: impl FnOnce() -> Apply + Send + 'static) {
        let p = self.br.spawn_blocking(f);
        self.jobs.push(p);
    }

    pub fn refresh(&mut self) {
        self.cfg = Config::load();
        self.accounts = auth::load_accounts();
        self.instances = instances::list();
    }

    pub fn save_config(&mut self) {
        let _ = self.cfg.save();
    }

    pub fn toast(&mut self, msg: impl Into<String>, bad: bool) {
        self.toast = Some((msg.into(), bad, self.now()));
    }

    pub fn note(&mut self, text: impl Into<String>, bad: bool) {
        self.notes.insert(0, Note { text: text.into(), bad, at: std::time::SystemTime::now() });
        self.notes.truncate(50);
        self.bell_dot = true;
    }

    pub fn now(&self) -> f64 {
        self.br.ctx.input(|i| i.time)
    }

    pub fn account(&self) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == self.cfg.selected_account).or_else(|| self.accounts.first())
    }

    pub fn selected_instance(&self) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == self.cfg.selected_instance).or_else(|| self.instances.iter().find(|i| i.vex)).or_else(|| self.instances.first())
    }

    pub fn instance(&self, id: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.games.lock().unwrap().contains_key(id)
    }

    pub fn open_modal(&mut self, m: impl Modal + 'static) {
        self.modal = Some(Box::new(m));
        self.modal_opened = self.now();
    }

    /// After a modpack or another launcher's instance is imported: when it runs on a Fabric version
    /// VexClient supports and doesn't have VexClient yet, ask whether to add it.
    pub fn offer_vex(&mut self, inst: &crate::instances::Instance) {
        if !wants_vex_offer(inst) {
            return;
        }
        let id = inst.id.clone();
        let name = inst.name.clone();
        self.confirm(
            &format!("Add VexClient to {name}?"),
            &format!("{name} runs on Fabric {}, which VexClient supports. Adding it gives you VexClient's modules, HUD, cosmetics and in-game menu on top of the modpack's own mods. You can remove it later from the Mods tab.", inst.mc_version),
            "Add VexClient",
            false,
            move |a| a.add_vex(id),
        );
    }

    /// Turns an existing Fabric instance into a VexClient one and installs the mod and Fabric API now.
    pub fn add_vex(&mut self, id: String) {
        let mut inst = match crate::instances::get(&id) {
            Ok(i) => i,
            Err(e) => return self.toast(format!("{e:#}"), true),
        };
        inst.vex = true;
        if let Err(e) = inst.save() {
            return self.toast(format!("{e:#}"), true);
        }
        let cfg = self.cfg.clone();
        self.progress = Some(("Adding VexClient".into(), 0, 0));
        self.run(async move {
            let r = async {
                crate::vex::install(&cfg, &inst).await?;
                crate::modrinth::ensure_fabric_api(&inst).await?;
                anyhow::Ok(inst.name.clone())
            }
            .await;
            Box::new(move |a: &mut App| {
                a.progress = None;
                a.refresh();
                match r {
                    Ok(n) => a.toast(format!("VexClient added to {n}"), false),
                    // The flag stays on: the next launch installs it.
                    Err(e) => a.toast(format!("VexClient will be added when you launch: {e:#}"), true),
                }
            }) as Apply
        });
    }

    pub fn confirm(&mut self, title: &str, text: &str, ok: &str, danger: bool, run: impl FnOnce(&mut App) + Send + 'static) {
        self.open_modal(crate::dialogs::Confirm { title: title.into(), text: text.into(), ok: ok.into(), danger, run: Some(Box::new(run)) });
    }

    pub fn go(&mut self, p: Page) {
        if self.page != p {
            self.page = p;
            self.page_changed = self.now();
        }
        match p {
            Page::Library => self.lib.on_open(),
            Page::Wardrobe => self.wardrobe_open(),
            Page::Skin => self.skin_open(),
            _ => {}
        }
    }

    /// The picture behind the window: the selected (or open) instance's cover.
    fn bg_key(&self) -> String {
        match self.page {
            Page::Instance => self.instance(&self.inst.id).map(crate::covers::cover_key),
            Page::Browse => self.browse.target.as_deref().and_then(|t| self.instance(t)).map(crate::covers::cover_key),
            _ => None,
        }
        .or_else(|| self.selected_instance().map(crate::covers::cover_key))
        .unwrap_or_else(|| "asset:covers/cover-1.webp".into())
    }

    // ---------- the frame ----------

    fn pump(&mut self) {
        let done: Vec<Apply> = {
            let mut out = Vec::new();
            self.jobs.retain(|p| match p.take() {
                Some(f) => {
                    out.push(f);
                    false
                }
                None => true,
            });
            out
        };
        for f in done {
            f(self);
        }
        for ev in self.br.drain() {
            match ev {
                Ev::Progress { label, done, total } => {
                    if label == "__minimize" {
                        self.br.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    } else if self.busy.is_some() {
                        self.progress = Some((label, done, total));
                    }
                }
                Ev::GameLog { id, line } => self.log_line(&id, line),
                Ev::GameStarted { id } => {
                    let name = self.instance(&id).map(crate::covers::title).unwrap_or_else(|| "Minecraft".into());
                    self.log_line(&id, "[launcher] Minecraft started".into());
                    self.note(format!("{name} started"), false);
                    self.refresh();
                }
                Ev::GameExit { id, code } => {
                    let name = self.instance(&id).map(crate::covers::title).unwrap_or_else(|| "Minecraft".into());
                    self.log_line(&id, format!("[launcher] Minecraft closed{}", code.map(|c| format!(" (exit code {c})")).unwrap_or_default()));
                    if let Some(c) = code.filter(|c| *c != 0) {
                        self.toast("Minecraft closed with an error. See the instance's Logs tab.", true);
                        self.note(format!("{name} closed with exit code {c}"), true);
                    }
                    self.refresh();
                }
                Ev::Live(on) => self.live = on,
                Ev::WardrobeChanged => self.wardrobe_changed(),
                Ev::NewsChanged => self.news_changed(),
            }
        }
        self.img.pump(&self.br.ctx);
    }

    pub fn log_line(&mut self, id: &str, line: String) {
        let l = self.live_log.entry(id.to_string()).or_default();
        l.push(line);
        if l.len() > 5000 {
            l.drain(..1000);
        }
    }

    pub fn frame(&mut self, ui: &mut Ui) {
        self.pump();
        let full = ui.max_rect();
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(full, CornerRadius::ZERO, BG);
        self.paint_bg(&p, full);

        let need_welcome = self.accounts.is_empty();
        if need_welcome {
            let mut child = ui.new_child(UiBuilder::new().max_rect(full));
            self.welcome_page(&mut child);
        } else {
            let top = Rect::from_min_size(full.min, Vec2::new(full.width(), 64.0));
            let body = Rect::from_min_max(Pos2::new(full.left(), top.bottom()), full.max);
            {
                let mut child = ui.new_child(UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center)));
                self.topbar(&mut child);
            }
            // .page: fadeIn 0.25s ease (no slide)
            let t = ((self.now() - self.page_changed) / 0.25).clamp(0.0, 1.0) as f32;
            if t < 1.0 {
                ctx.request_repaint();
            }
            let k = ease_css(t);
            let shifted = body;
            let mut child = ui.new_child(UiBuilder::new().max_rect(shifted).id_salt(("page", self.page as u8)));
            child.set_clip_rect(body);
            child.multiply_opacity(k);
            match self.page {
                Page::Home => self.home_page(&mut child),
                Page::Library => self.library_page(&mut child),
                Page::Instance => self.instance_page(&mut child),
                Page::Browse => self.browse_page(&mut child),
                Page::Wardrobe => self.wardrobe_page(&mut child),
                Page::Skin => self.skin_page(&mut child),
            }
            self.task_card(ui, full);
        }
        self.context_menu(ui);
        self.modal_layer(ui, full);
        self.toast_layer(ui, full);
        self.resize_edges(ui, full);
    }

    /// backdrop-filter: blur(): the blurred background under `r`, lined up with the real one.
    pub fn glass(&mut self, p: &egui::Painter, r: Rect, radius: f32) {
        let key = self.bg_now.clone();
        let Some(tex) = crate::covers::frost(self, &key) else { return };
        let full = p.ctx().content_rect();
        let uv = cover_uv(tex.size_vec2(), full);
        let fx = |x: f32| uv.left() + (x - full.left()) / full.width() * uv.width();
        let fy = |y: f32| uv.top() + (y - full.top()) / full.height() * uv.height();
        let sub = Rect::from_min_max(Pos2::new(fx(r.left()), fy(r.top())), Pos2::new(fx(r.right()), fy(r.bottom())));
        p.add(egui::epaint::RectShape::filled(r, CornerRadius::same(radius as u8), egui::Color32::WHITE).with_texture(tex.id(), sub));
        // the page shade lies over the background too, so the glass gets it as well (sampled at the middle)
        let c = r.center();
        for (vertical, stops) in self.shade_layers(full) {
            let t = if vertical { (c.y - full.top()) / full.height() } else { (c.x - full.left()) / full.width() };
            let mut col = stops[0].1;
            for w in stops.windows(2) {
                if t >= w[0].0 && t <= w[1].0 {
                    col = lerp_color(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0).max(1e-4));
                }
            }
            if t > stops[stops.len() - 1].0 {
                col = stops[stops.len() - 1].1;
            }
            p.rect_filled(r, CornerRadius::same(radius as u8), col);
        }
    }

    /// The shade over the background art: sharp on Home, dimmed everywhere else. (vertical, stops) layers.
    fn shade_layers(&self, full: Rect) -> Vec<(bool, Vec<(f32, egui::Color32)>)> {
        let on_home = self.page == Page::Home && !self.accounts.is_empty();
        let h = self.br.ctx.animate_bool_with_time_and_easing(Id::new("shade-home"), on_home, 0.5, crate::theme::ease_out);
        let mut out = Vec::new();
        if h < 1.0 {
            let a = 1.0 - h;
            let k = (340.0 / full.height()).min(1.0);
            out.push((true, vec![(0.0, rgba(16, 21, 28, 0.82 * a)), (k, rgba(16, 21, 28, 0.97 * a)), (1.0, BG.gamma_multiply(a))]));
        }
        if h > 0.0 {
            out.push((false, vec![(0.0, rgba(10, 14, 20, 0.72 * h)), (0.6, rgba(10, 14, 20, 0.15 * h)), (1.0, rgba(10, 14, 20, 0.15 * h))]));
            out.push((true, vec![(0.0, rgba(10, 14, 20, 0.0)), (0.55, rgba(10, 14, 20, 0.0)), (1.0, rgba(10, 14, 20, 0.85 * h))]));
        }
        out
    }

    fn paint_bg(&mut self, p: &egui::Painter, full: Rect) {
        let key = self.bg_key();
        if key != self.bg_now {
            self.bg_prev = std::mem::replace(&mut self.bg_now, key);
            self.bg_changed = self.now();
        }
        let t = ((self.now() - self.bg_changed) / 0.6).clamp(0.0, 1.0) as f32;
        let zoom_t = ((self.now() - self.bg_changed) / 8.0).clamp(0.0, 1.0) as f32;
        if t < 1.0 || zoom_t < 1.0 {
            p.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        let (now, prev) = (self.bg_now.clone(), self.bg_prev.clone());
        if t < 1.0 && !prev.is_empty() {
            if let Some(tex) = crate::covers::texture(self, &prev) {
                cover_image(p, &tex, full, 0.0, 1.0, white(1.0 - t));
            }
        }
        if let Some(tex) = crate::covers::texture(self, &now) {
            let zoom = 1.04 - 0.04 * ease_out(zoom_t);
            cover_image(p, &tex, full, 0.0, zoom, white(t));
        }
        for (vertical, stops) in self.shade_layers(full) {
            gradient(p, full, vertical, &stops);
        }
    }

    // ---------- top bar ----------

    pub fn wordmark(&mut self, ui: &mut Ui, at: Pos2) {
        let p = ui.painter();
        if let Some(logo) = self.img.get(&self.br, "asset:logo.png") {
            let h = 38.0;
            let w = h * logo.size_vec2().x / logo.size_vec2().y;
            let r = Rect::from_min_size(Pos2::new(at.x - 6.0, at.y - h / 2.0), Vec2::new(w, h));
            shadow(p, r.shrink(8.0), 6.0, 2.0, 12.0, black(0.25));
            p.image(logo.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
            let mut job = egui::text::LayoutJob::default();
            job.append("VEXCLIENT", 0.0, egui::TextFormat { font_id: font(22.0, W::Bold), color: rgb(0xe8, 0xec, 0xf4), extra_letter_spacing: 2.6, ..Default::default() });
            let g = p.layout_job(job);
            p.galley(Pos2::new(r.right() + 10.0, at.y - g.size().y / 2.0), g, FG);
        }
    }

    fn topbar(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        // dragging the empty bar moves the window; double-click maximises
        let drag = ui.interact(rect, Id::new("topbar-drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        self.wordmark(ui, Pos2::new(rect.left() + 34.0, rect.center().y));

        // centre nav with the sliding pill
        let items = [(Page::Home, "Home"), (Page::Library, "Library"), (Page::Browse, "Browse"), (Page::Wardrobe, "Wardrobe"), (Page::Skin, "Skin")];
        let active = if self.page == Page::Instance { Page::Library } else { self.page };
        let p = ui.painter().clone();
        let widths: Vec<(f32, std::sync::Arc<egui::Galley>)> = items
            .iter()
            .map(|(pg, l)| {
                let g = p.layout_no_wrap(l.to_string(), font(14.0, if *pg == active { W::Semi } else { W::Medium }), FG);
                (g.size().x + 24.0, g)
            })
            .collect();
        let total: f32 = widths.iter().map(|w| w.0).sum::<f32>() + 8.0 * (items.len() as f32 - 1.0);
        let mut x = rect.center().x - total / 2.0;
        let mut rects = Vec::new();
        for (i, (w, _)) in widths.iter().enumerate() {
            rects.push(Rect::from_min_size(Pos2::new(x, rect.center().y - 17.0), Vec2::new(*w, 34.0)));
            x += w + 8.0;
            let _ = i;
        }
        if let Some(ai) = items.iter().position(|(pg, _)| *pg == active) {
            let r = rects[ai];
            let l = crate::theme::tween(ui.ctx(), Id::new("nav-l"), r.left(), 0.35);
            let w = crate::theme::tween(ui.ctx(), Id::new("nav-w"), r.width(), 0.35);
            let pill = Rect::from_min_size(Pos2::new(l, r.top()), Vec2::new(w, r.height()));
            self.glass(&p, pill, 9.0);
            p.rect(pill, CornerRadius::same(9), rgba(14, 18, 25, 0.72), Stroke::new(1.0, white(0.14)), StrokeKind::Inside);
        }
        for (i, (pg, _)) in items.iter().enumerate() {
            let r = rects[i];
            let resp = ui.interact(r, Id::new(("nav", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let t = hover_t(ui, resp.id, resp.hovered());
            let on = *pg == active;
            let col = if on { egui::Color32::WHITE } else { lerp_color(rgba(236, 240, 247, 0.66), egui::Color32::WHITE, t) };
            let g = widths[i].1.clone();
            let pos = r.center() - g.size() / 2.0;
            soft_shadow(&p, pos, &g, 1.0, 8.0, 0.55);
            p.galley_with_override_text_color(pos, g, col);
            if resp.clicked() {
                if *pg == Page::Browse {
                    self.browse.from = None;
                }
                self.go(*pg);
            }
        }

        // right side, laid out from the right edge
        let mut rx = rect.right() - 22.0;
        let cy = rect.center().y;
        for (i, (ic, tip)) in [("x", "Close"), ("max", "Maximize"), ("min", "Minimize")].iter().enumerate() {
            let r = Rect::from_center_size(Pos2::new(rx - 17.0, cy), Vec2::splat(34.0));
            let resp = ui.interact(r, Id::new(("win", i)), Sense::click()).on_hover_text(*tip);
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
        rx -= 6.0;
        // account head
        let head_r = Rect::from_center_size(Pos2::new(rx - 8.0 - 15.0, cy), Vec2::splat(30.0));
        let head_resp = ui.interact(head_r, Id::new("account-pill"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if self.live { "Account & settings · connected to VexClient" } else { "Account & settings" });
        let acc = self.account().cloned();
        if let Some(tex) = crate::covers::head(self, acc.as_ref()) {
            p.add(egui::epaint::RectShape::filled(head_r, CornerRadius::same(7), egui::Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
        }
        if head_resp.hovered() {
            p.rect_stroke(head_r.expand(1.0), CornerRadius::same(8), Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        let dot = if acc.as_ref().map(|a| a.is_offline()).unwrap_or(false) { YELLOW } else if self.live { GREEN } else { rgb(0x6b, 0x74, 0x80) };
        let dc = head_r.right_bottom() + Vec2::new(-2.0, -2.0);
        p.circle_filled(dc, 6.0, BG);
        p.circle_filled(dc, 4.0, dot);
        egui::Popup::menu(&head_resp).align(egui::RectAlign::BOTTOM_END).gap(10.0).width(250.0).frame(widgets::menu_frame(12, 6)).show(|ui| self.account_menu(ui));
        rx = head_r.left() - 6.0;
        // bell
        let bell_r = Rect::from_center_size(Pos2::new(rx - 17.0, cy), Vec2::splat(34.0));
        let bell = ui.interact(bell_r, Id::new("bell"), Sense::click()).on_hover_text("Notifications");
        widgets::paint_ghost(ui, bell_r, &bell, "bell", 17.0, FG2);
        if self.bell_dot {
            p.circle_filled(bell_r.right_top() + Vec2::new(-11.5, 10.5), 3.5, ACCENT);
        }
        if bell.clicked() {
            self.bell_dot = false;
        }
        egui::Popup::menu(&bell).align(egui::RectAlign::BOTTOM_END).gap(10.0).width(340.0).frame(widgets::menu_frame(12, 6)).show(|ui| self.notes_menu(ui));
        rx -= 36.0;
        // friends (coming soon)
        let fr = Rect::from_center_size(Pos2::new(rx - 17.0, cy), Vec2::splat(34.0));
        let friends = ui.interact(fr, Id::new("friends"), Sense::click()).on_hover_text("Friends (coming soon)");
        widgets::paint_ghost(ui, fr, &friends, "friends", 17.0, FG2);
        egui::Popup::menu(&friends).align(egui::RectAlign::BOTTOM_END).gap(10.0).width(250.0).frame(widgets::menu_frame(12, 18)).show(|ui| friends_card(ui));
        rx -= 36.0;
        // client settings, then links: Discord, GitHub, the website, CheeseWork Studios
        let nav_right = rect.center().x + total / 2.0 + 10.0;
        // room the Update button needs, so the links make way for it rather than it covering the tabs
        let upd_ver = self.update.as_ref().map(|r| r.version.clone());
        let upd_label = |short: bool| match &upd_ver { Some(rel) if !short => format!("Update to {rel}"), Some(_) => "Update".to_string(), None => String::new() };
        let upd_w = |s: &str| if s.is_empty() { 0.0 } else { p.layout_no_wrap(s.to_string(), font(12.0, W::Bold), FG).size().x + 24.0 + 6.0 };
        let need = upd_w(&upd_label(true));
        for (id, icon, tip) in [("tb-settings", "gear", "Settings"), ("tb-discord", "discord", "Discord"), ("tb-github", "github", "VexClient on GitHub"), ("tb-site", "globe", "VexClient website"), ("tb-cheese", "cheese", "CheeseWork Studios")] {
            let r = Rect::from_center_size(Pos2::new(rx - 17.0, cy), Vec2::splat(34.0));
            // in a narrow window the links make way for the page tabs
            if r.left() - need < nav_right {
                break;
            }
            let resp = ui.interact(r, Id::new(id), Sense::click()).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
            widgets::paint_ghost(ui, r, &resp, icon, 17.0, FG2);
            if resp.clicked() {
                match id {
                    "tb-settings" => self.open_settings("game"),
                    "tb-discord" => { let _ = open::that_detached("https://dc.vexclient.dev"); }
                    "tb-github" => { let _ = open::that_detached("https://github.com/Stringcheese272/VexClient"); }
                    "tb-site" => { let _ = open::that_detached("https://vexclient.dev"); }
                    _ => { let _ = open::that_detached("https://cheesework.dev"); }
                }
            }
            rx -= 36.0;
        }
        // update
        if let Some(rel) = self.update.clone() {
            let full = upd_label(false);
            let label = if rx - upd_w(&full) < nav_right { upd_label(true) } else { full };
            let g = p.layout_no_wrap(label.clone(), font(12.0, W::Bold), rgb(5, 32, 20));
            let r = Rect::from_min_max(Pos2::new(rx - 6.0 - g.size().x - 24.0, cy - 14.0), Pos2::new(rx - 6.0, cy + 14.0));
            let resp = ui.interact(r, Id::new("update"), Sense::click()).on_hover_text("See what's new and update").on_hover_cursor(egui::CursorIcon::PointingHand);
            p.rect_filled(r, CornerRadius::same(8), if resp.hovered() { rgb(0x45, 0xdc, 0x8e) } else { GREEN });
            p.galley_with_override_text_color(r.center() - g.size() / 2.0, g, rgb(5, 32, 20));
            if resp.clicked() {
                self.open_modal(crate::dialogs::UpdateDialog { rel, after: false });
            }
        }
    }

    fn account_menu(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        section_head(ui, "Accounts");
        let cur = self.account().map(|a| a.id.clone());
        let accounts = self.accounts.clone();
        for a in &accounts {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
            let t = hover_t(ui, resp.id, resp.hovered());
            let p = ui.painter();
            if t > 0.0 {
                p.rect_filled(r, CornerRadius::same(8), white(0.06 * t));
            }
            let hr = Rect::from_center_size(Pos2::new(r.left() + 23.0, r.center().y), Vec2::splat(26.0));
            if let Some(tex) = crate::covers::head(self, Some(a)) {
                ui.painter().add(egui::epaint::RectShape::filled(hr, CornerRadius::same(6), egui::Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
            }
            let p = ui.painter();
            p.text(Pos2::new(hr.right() + 10.0, r.center().y), Align2::LEFT_CENTER, &a.name, font(13.0, W::Regular), FG);
            let tag = if cur.as_deref() == Some(a.id.as_str()) { "Active" } else if a.is_offline() { "Offline" } else { "Microsoft" };
            p.text(Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, tag, font(11.0, W::Regular), MUTED);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.cfg.selected_account = a.id.clone();
                self.save_config();
                self.refresh();
                ui.close();
            }
        }
        sep(ui);
        if widgets::menu_item(ui, "Add account", Some("plus"), false, false).clicked() {
            ui.close();
            self.open_modal(crate::dialogs::AddAccount::default());
        }
        if widgets::menu_item(ui, "Settings", Some("gear"), false, false).clicked() {
            ui.close();
            self.open_settings("game");
        }
        if let Some(a) = self.account().cloned() {
            sep(ui);
            if widgets::menu_item(ui, &format!("Sign out {}", a.name), None, false, true).clicked() {
                ui.close();
                let mut all = auth::load_accounts();
                all.retain(|x| x.id != a.id);
                let _ = auth::save_accounts(&all);
                self.refresh();
            }
        }
    }

    fn notes_menu(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        section_head(ui, "Notifications");
        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
            if self.notes.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("   Nothing new.").color(MUTED).font(font(13.0, W::Regular)));
                ui.add_space(8.0);
            }
            for n in &self.notes {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(&n.text).color(if n.bad { PINK } else { FG2 }).font(font(13.0, W::Regular)));
                    ui.label(egui::RichText::new(crate::covers::clock(n.at)).color(MUTED).font(font(11.0, W::Regular)));
                });
            }
        });
    }

    // ---------- overlays ----------

    fn task_card(&mut self, ui: &mut Ui, full: Rect) {
        let Some(busy) = self.busy.clone() else { return };
        let (label, done, total) = self.progress.clone().unwrap_or_else(|| (format!("Preparing {}", self.instance(&busy).map(crate::covers::title).unwrap_or_else(|| "game".into())), 0, 0));
        let r = Rect::from_min_size(Pos2::new(full.right() - 22.0 - 300.0, full.bottom() - 22.0 - 62.0), Vec2::new(300.0, 62.0));
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("task")));
        shadow(&p, r, 12.0, 20.0, 50.0, black(0.5));
        boxed(&p, r, 12.0, SURFACE, line2());
        let w = widgets::ellipsize(&p, &label, &font(13.0, W::Semi), 270.0);
        p.text(r.min + Vec2::new(14.0, 12.0), Align2::LEFT_TOP, w, font(13.0, W::Semi), FG);
        if total > 1 {
            p.text(r.min + Vec2::new(14.0, 32.0), Align2::LEFT_TOP, format!("{done} / {total}"), font(12.0, W::Regular), MUTED);
        }
        let bar = Rect::from_min_size(Pos2::new(r.left() + 1.0, r.bottom() - 4.0), Vec2::new(r.width() - 2.0, 3.0));
        p.rect_filled(bar, CornerRadius::ZERO, white(0.08));
        let pct = if total > 0 { done as f32 / total as f32 } else { 0.0 };
        let pw = crate::theme::tween(ui.ctx(), Id::new("task-pct"), pct, 0.25);
        p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * pw, 3.0)), CornerRadius::ZERO, ACCENT);
    }

    fn toast_layer(&mut self, ui: &mut Ui, full: Rect) {
        let Some((msg, bad, at)) = self.toast.clone() else { return };
        let life = if bad { 7.0 } else { 3.5 };
        let age = self.now() - at;
        if age > life {
            self.toast = None;
            return;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        let a = ((age / 0.2).min(1.0).min((life - age) / 0.25)) as f32;
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("toast")));
        let maxw = full.width() * 0.7 - 32.0;
        let g = p.layout(msg, font(13.0, W::Medium), if bad { rgb(0xff, 0xb3, 0xbd) } else { FG }, maxw);
        let size = g.size() + Vec2::new(32.0, 20.0);
        let r = Rect::from_center_size(Pos2::new(full.center().x, full.bottom() - 24.0 - size.y / 2.0 + (1.0 - a) * 8.0), size);
        shadow(&p, r, 10.0, 14.0, 40.0, black(0.5 * a));
        let (bg, bd) = if bad { (rgb(0x2a, 0x15, 0x20), rgba(255, 84, 104, 0.4)) } else { (rgb(0x1c, 0x23, 0x30), line2()) };
        p.rect(r, CornerRadius::same(10), bg.gamma_multiply(a), Stroke::new(1.0, bd.gamma_multiply(a)), StrokeKind::Inside);
        p.galley_with_override_text_color(r.min + Vec2::new(16.0, 10.0), g, FG);
    }

    fn modal_layer(&mut self, ui: &mut Ui, full: Rect) {
        let Some(mut m) = self.modal.take() else { return };
        let t = ease_out(((self.now() - self.modal_opened) / 0.22) as f32);
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        // a click on the dim area closes the dialog, like Esc
        let mut keep = true;
        let mut box_rect = Rect::NOTHING;
        let w = m.width().min(full.width() - 60.0);
        let max_h = full.height() - 80.0;
        let id = Id::new("modal");
        let area = egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).interactable(true);
        area.show(ui.ctx(), |ui| {
            // Claim the whole window: it blocks the page, and it gives the dialog's layer a size, without
            // which egui thinks the page is under the pointer and scroll areas in the dialog ignore the wheel.
            let _ = ui.allocate_rect(full, Sense::click_and_drag());
            let prev_h = ui.ctx().data(|d| d.get_temp::<f32>(id.with("h"))).unwrap_or(200.0);
            let h = m.height().unwrap_or(prev_h).min(max_h);
            let scale = 0.96 + 0.04 * t;
            let rect = Rect::from_center_size(full.center() + Vec2::new(0.0, (1.0 - t) * 8.0), Vec2::new(w, h) * scale);
            box_rect = rect;
            let p = ui.painter().clone();
            // the dim behind the dialog, in the dialog's own layer so it never covers the dialog
            p.rect_filled(full, CornerRadius::ZERO, rgba(4, 7, 12, 0.66 * t));
            shadow(&p, rect, 14.0, 30.0, 80.0, black(0.55 * t));
            boxed(&p, rect, 14.0, SURFACE, line2());
            if let Some(tex) = m.backdrop().and_then(|k| self.img.get(&self.br, k)) {
                cover_image(&p, &tex, rect.shrink(1.0), 13.0, 1.0, egui::Color32::WHITE.gamma_multiply(t));
                // darker towards the text so it stays readable
                let clip = p.with_clip_rect(rect.shrink(1.0));
                gradient(&clip, rect, true, &[(0.0, rgba(10, 13, 18, 0.55 * t)), (0.5, rgba(10, 13, 18, 0.8 * t)), (1.0, rgba(10, 13, 18, 0.9 * t))]);
                p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, line2()), StrokeKind::Inside);
            }
            let inner = if m.padded() { rect.shrink(22.0) } else { rect };
            // Auto-height dialogs lay out in the tallest space they may take, then the box fits what they used.
            let pad = if m.padded() { 44.0 } else { 0.0 };
            let layout = if m.height().is_some() { inner } else { Rect::from_min_size(inner.min, Vec2::new(inner.width(), max_h - pad)) };
            let mut child = ui.new_child(UiBuilder::new().max_rect(layout).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(rect);
            child.multiply_opacity(t);
            child.spacing_mut().item_spacing.y = 14.0;
            let used = if m.height().is_some() {
                keep = m.show(self, &mut child);
                h
            } else {
                egui::ScrollArea::vertical().max_height(max_h - pad).auto_shrink([false, true]).show(&mut child, |ui| {
                    keep = m.show(self, ui);
                });
                let used = child.min_rect().height() + pad;
                used.min(max_h)
            };
            if (used - prev_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(id.with("h"), used));
                ui.ctx().request_repaint();
            }
        });
        if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
            keep = false;
        }
        // Only a click that both starts and ends on the dim itself: not one in a drop-down that hangs
        // outside the dialog (its own layer is on top), and not a drag that began inside the dialog.
        let ctx = ui.ctx().clone();
        let layer = egui::LayerId::new(egui::Order::Foreground, id);
        let on_dim = |p: Pos2| !box_rect.contains(p) && ctx.layer_id_at(p) == Some(layer);
        let (pressed, released, pos) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.interact_pos()));
        let press_key = id.with("dim-press");
        if pressed {
            let dim = pos.map(on_dim).unwrap_or(false);
            ctx.data_mut(|d| d.insert_temp(press_key, dim));
        }
        if released {
            let began = ctx.data_mut(|d| d.remove_temp::<bool>(press_key)).unwrap_or(false);
            if began && pos.map(on_dim).unwrap_or(false) && t >= 1.0 {
                keep = false;
            }
        }
        if keep && self.modal.is_none() {
            self.modal = Some(m);
        } else if !keep {
            ui.ctx().data_mut(|d| d.remove::<f32>(id.with("h")));
        }
    }

    fn context_menu(&mut self, ui: &mut Ui) {
        let Some((pos, _)) = &self.ctx_menu else { return };
        let pos = *pos;
        let mut close = false;
        let mut chosen = None;
        let resp = egui::Area::new(Id::new("ctx-menu")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(rgb(0x16, 0x19, 0x1f)).stroke(Stroke::new(1.0, white(0.1))).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(6)).shadow(egui::Shadow { offset: [0, 14], blur: 36, spread: 0, color: black(0.5) }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let items = &self.ctx_menu.as_ref().unwrap().1;
                // as wide as its longest label, not the whole window
                let widest = items.iter().filter_map(|it| if let CtxItem::Item { label, .. } = it { Some(ui.painter().layout_no_wrap(label.clone(), font(13.0, W::Medium), FG).size().x) } else { None }).fold(0.0f32, f32::max);
                ui.set_width((widest + 64.0).clamp(150.0, 280.0));
                for (i, it) in items.iter().enumerate() {
                    match it {
                        CtxItem::Sep => sep(ui),
                        CtxItem::Item { icon, label, danger, .. } => {
                            if widgets::menu_item(ui, label, Some(icon), false, *danger).clicked() {
                                chosen = Some(i);
                            }
                        }
                    }
                }
            });
        });
        let outside = ui.ctx().input(|i| (i.pointer.any_pressed() && i.pointer.interact_pos().map(|p| !resp.response.rect.contains(p)).unwrap_or(false)) || i.key_pressed(egui::Key::Escape));
        if outside {
            close = true;
        }
        if let Some(i) = chosen {
            if let Some((_, mut items)) = self.ctx_menu.take() {
                if let CtxItem::Item { run: Some(f), .. } = items.swap_remove(i) {
                    f(self);
                }
            }
            return;
        }
        if close {
            self.ctx_menu = None;
        }
    }

    pub fn show_ctx(&mut self, pos: Pos2, items: Vec<CtxItem>) {
        self.ctx_menu = Some((pos, items));
    }

    /// Edges of the borderless window that resize it.
    fn resize_edges(&mut self, ui: &mut Ui, full: Rect) {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        if max {
            return;
        }
        use egui::{CursorIcon as C, ResizeDirection as D};
        let e = 5.0;
        let edges = [
            (Rect::from_min_max(full.min, Pos2::new(full.left() + e * 2.0, full.top() + e * 2.0)), D::NorthWest, C::ResizeNorthWest),
            (Rect::from_min_max(Pos2::new(full.right() - e * 2.0, full.top()), Pos2::new(full.right(), full.top() + e * 2.0)), D::NorthEast, C::ResizeNorthEast),
            (Rect::from_min_max(Pos2::new(full.left(), full.bottom() - e * 2.0), Pos2::new(full.left() + e * 2.0, full.bottom())), D::SouthWest, C::ResizeSouthWest),
            (Rect::from_min_max(full.max - Vec2::splat(e * 2.0), full.max), D::SouthEast, C::ResizeSouthEast),
            (Rect::from_min_max(full.min, Pos2::new(full.right(), full.top() + e)), D::North, C::ResizeVertical),
            (Rect::from_min_max(Pos2::new(full.left(), full.bottom() - e), full.max), D::South, C::ResizeVertical),
            (Rect::from_min_max(full.min, Pos2::new(full.left() + e, full.bottom())), D::West, C::ResizeHorizontal),
            (Rect::from_min_max(Pos2::new(full.right() - e, full.top()), full.max), D::East, C::ResizeHorizontal),
        ];
        let layer = egui::LayerId::new(egui::Order::Tooltip, Id::new("resize"));
        let mut child = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(full));
        for (i, (r, dir, cur)) in edges.into_iter().enumerate() {
            let resp = child.interact(r, Id::new(("resize", i)), Sense::drag()).on_hover_cursor(cur);
            if resp.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
        }
    }
}

pub fn section_head(ui: &mut Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
    let mut job = egui::text::LayoutJob::default();
    job.append(&text.to_uppercase(), 0.0, egui::TextFormat { font_id: font(11.0, W::Semi), color: MUTED, extra_letter_spacing: 0.9, ..Default::default() });
    let g = ui.painter().layout_job(job);
    ui.painter().galley_with_override_text_color(Pos2::new(r.left() + 10.0, r.bottom() - g.size().y - 4.0), g, MUTED);
}

pub fn sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 11.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, line()));
}

fn friends_card(ui: &mut Ui) {
    ui.set_width(214.0);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(12), accent_soft());
        icons::paint(ui.painter(), "friends", r.center(), 22.0, ACCENT);
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Friends").font(font(15.0, W::Semi)).color(FG));
        ui.add_space(6.0);
        let g = ui.painter().layout_no_wrap("COMING SOON".into(), font(11.0, W::Semi), ACCENT);
        let (r, _) = ui.allocate_exact_size(g.size() + Vec2::new(18.0, 4.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(99), accent_soft());
        ui.painter().galley(r.center() - g.size() / 2.0, g, ACCENT);
        ui.add_space(10.0);
        ui.label(egui::RichText::new("See who's online, what they're playing and join them, right from the launcher.").font(font(12.5, W::Regular)).color(FG2));
    });
}

impl eframe::App for App {
    /// Debug builds only: VEX_DEV_SCROLL=x,y moves a pretend pointer there and turns the wheel down
    /// between 8 and 11 seconds after start (ignoring the real mouse), to test scrolling.
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some((x, y)) = std::env::var("VEX_DEV_SCROLL").ok().and_then(|s| s.split_once(',').and_then(|(a, b)| Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?)))) else { return };
        let t = self.now();
        if t < 6.0 || t > 12.0 {
            ctx.request_repaint();
            return;
        }
        raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone | egui::Event::MouseWheel { .. }));
        raw.events.push(egui::Event::PointerMoved(Pos2::new(x, y)));
        if t > 8.0 && t < 11.0 {
            raw.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() });
        }
        ctx.request_repaint();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        static DEV_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        // Debug builds only: VEX_DEV_PAGE=library|browse|wardrobe|instance:<tab> opens that page at start.
        #[cfg(debug_assertions)]
        if let Some(p) = std::env::var("VEX_DEV_PAGE").ok().filter(|_| !self.accounts.is_empty() && !DEV_DONE.swap(true, std::sync::atomic::Ordering::Relaxed)) {
            match p.split_once(':') {
                Some(("newspreview", _)) => {
                    let body = "This has been a highly requested thing to be added, and it is finally here. The launcher keeps VexClient up to date, imports your other launchers and shows what you are listening to.".to_string();
                    let posts = (0..4).map(|n| ("Welcome to VexClient's Launcher!".to_string(), body.clone(), if n == 0 { "https://vexclient.dev".to_string() } else { String::new() }, format!("{n}h ago"))).collect();
                    self.open_modal(crate::dialogs::NewsPost { posts, focus: 2, scrolled: false });
                }
                Some(("updpreview", v)) => {
                    let notes = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../notes.md")).unwrap_or_default();
                    let rel = crate::updater::Release { version: v.to_string(), notes, ..Default::default() };
                    self.update = Some(rel.clone());
                    self.open_modal(crate::dialogs::UpdateDialog { rel, after: false });
                }
                Some(("settings", tab)) => {
                    self.go(Page::Home);
                    self.open_settings(tab);
                }
                Some(("newinst", rest)) => {
                    // newinst:<loader>:<mc>, e.g. newinst:neoforge:1.21.11 (VEX_DEV_OPEN=ni-mc opens a dropdown)
                    self.go(Page::Library);
                    let (loader, mc) = rest.split_once(':').unwrap_or((rest, ""));
                    self.open_modal(crate::library::NewInstance::dev(loader, mc));
                }
                _ if p == "import" => {
                    self.go(Page::Library);
                    self.open_import("");
                }
                Some(("instance", tab)) => {
                    if let Some(id) = self.selected_instance().map(|i| i.id.clone()) {
                        self.open_instance(&id, tab, Page::Library);
                    }
                }
                _ => self.go(match p.as_str() {
                    "library" => Page::Library,
                    "browse" => Page::Browse,
                    "wardrobe" => Page::Wardrobe,
                    "skin" => Page::Skin,
                    _ => Page::Home,
                }),
            }
        }
        self.handle_drops(&ui.ctx().clone());
        self.update_tick(&ui.ctx().clone());
        self.frame(ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.063, 0.082, 0.11, 1.0]
    }
}

#[cfg(test)]
mod dim_tests {
    use egui::{Id, Pos2, Rect, Sense, Vec2};

    /// A click on the dim around a dialog lands on the dialog's own layer (so it closes it), but one
    /// on a drop-down shown over the dim lands on the drop-down's layer (so it doesn't).
    #[test]
    fn dim_clicks_hit_the_modal_layer() {
        let ctx = egui::Context::default();
        let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1180.0, 720.0));
        let id = Id::new("modal");
        let frame = |ctx: &egui::Context| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(full), ..Default::default() }, |ui| {
                egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).interactable(true).show(ui.ctx(), |ui| {
                    let _ = ui.allocate_rect(full, Sense::click_and_drag());
                });
                egui::Area::new(Id::new("dropdown")).order(egui::Order::Foreground).fixed_pos(Pos2::new(900.0, 300.0)).show(ui.ctx(), |ui| {
                    let _ = ui.allocate_exact_size(Vec2::new(200.0, 150.0), Sense::click());
                });
            });
            out.textures_delta.clear();
        };
        frame(&ctx);
        frame(&ctx);
        let modal = egui::LayerId::new(egui::Order::Foreground, id);
        assert_eq!(ctx.layer_id_at(Pos2::new(40.0, 650.0)), Some(modal));
        assert_ne!(ctx.layer_id_at(Pos2::new(950.0, 350.0)), Some(modal));
    }
}

/// Whether an imported instance should be offered VexClient: a version and loader VexClient runs on,
/// and no VexClient in it yet.
pub fn wants_vex_offer(inst: &crate::instances::Instance) -> bool {
    !inst.vex && crate::instances::vex_supports(&inst.mc_version, &inst.loader) && !crate::vex::has_jar(inst)
}

#[cfg(test)]
mod vex_offer_tests {
    use std::io::Write;

    fn mrpack(dir: &std::path::Path, mc: &str) -> std::path::PathBuf {
        let p = dir.join(format!("pack-{mc}.mrpack"));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("modrinth.index.json", zip::write::SimpleFileOptions::default()).unwrap();
        let idx = serde_json::json!({ "formatVersion": 1, "game": "minecraft", "versionId": "1", "name": format!("Test Pack {mc}"), "files": [],
            "dependencies": { "minecraft": mc, "fabric-loader": "0.17.2" } });
        z.write_all(idx.to_string().as_bytes()).unwrap();
        z.finish().unwrap();
        p
    }

    /// Network test: imports a pack on a supported and an unsupported version, then adds VexClient
    /// the way the dialog's button does.
    #[test]
    #[ignore]
    fn imported_pack_gets_vex() {
        let tmp = std::env::temp_dir().join(format!("vexoffertest-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::env::set_var("USERPROFILE", &tmp);
        std::env::set_var("HOME", &tmp);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let old = crate::import::import_file(&mrpack(&tmp, "1.20.1"), "").await.unwrap();
            assert!(!super::wants_vex_offer(&old), "1.20.1 isn't a VexClient version");

            let inst = crate::import::import_file(&mrpack(&tmp, "26.1.2"), "").await.unwrap();
            println!("imported {} ({} {}), vex={}", inst.name, inst.loader, inst.mc_version, inst.vex);
            assert!(super::wants_vex_offer(&inst), "a 26.1 Fabric pack should be offered VexClient");

            // what App::add_vex does
            let mut inst = crate::instances::get(&inst.id).unwrap();
            inst.vex = true;
            inst.save().unwrap();
            let jar = crate::vex::install(&crate::config::Config::default(), &inst).await.unwrap();
            crate::modrinth::ensure_fabric_api(&inst).await.unwrap();
            let mods: Vec<String> = std::fs::read_dir(inst.game_dir().join("mods")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            println!("mods now: {mods:?}");
            assert!(mods.contains(&jar));
            assert!(mods.iter().any(|m| m.starts_with("fabric-api")));
            let again = crate::instances::get(&inst.id).unwrap();
            assert!(again.vex && !again.modpack.is_empty());
            assert!(!super::wants_vex_offer(&again), "no second offer once it has VexClient");
        });
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
