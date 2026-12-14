//! Skin: change the Minecraft skin and vanilla cape on the signed-in Microsoft account, through
//! Mojang's own profile API. Skins you have worn or uploaded are kept in <data>/skins so you can
//! switch back to them with one click.

use crate::app::{Apply, App};
use crate::auth::Account;
use crate::theme::*;
use crate::widgets::{self, hover_t, Kind, Size};
use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;

const API: &str = "https://api.minecraftservices.com/minecraft/profile";

// ---------- saved skins ----------

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Saved {
    sha: String,
    variant: String,
    added: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Index {
    skins: Vec<Saved>,
    /// texture URL -> the saved skin it shows, so a skin Mojang re-encoded isn't saved twice
    urls: HashMap<String, String>,
}

fn dir() -> PathBuf {
    let d = crate::config::dir("skins");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn file(sha: &str) -> PathBuf {
    dir().join(format!("{sha}.png"))
}

fn load_index() -> Index {
    std::fs::read_to_string(dir().join("index.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_index(ix: &Index) {
    if let Ok(s) = serde_json::to_string_pretty(ix) {
        let _ = std::fs::write(dir().join("index.json"), s);
    }
}

/// Keeps a copy of a skin; returns its id (sha1 of the file).
fn keep(bytes: &[u8], variant: &str, url: Option<&str>) -> String {
    let sha = sha1_smol::Sha1::from(bytes).digest().to_string();
    let _ = std::fs::write(file(&sha), bytes);
    let mut ix = load_index();
    match ix.skins.iter_mut().find(|s| s.sha == sha) {
        Some(s) => s.variant = variant.to_string(),
        None => ix.skins.insert(0, Saved { sha: sha.clone(), variant: variant.to_string(), added: crate::instances::now() }),
    }
    if let Some(u) = url {
        ix.urls.insert(u.to_string(), sha.clone());
    }
    save_index(&ix);
    sha
}

/// A skin file must be a 64x64 (or old-style 64x32) PNG.
fn check_png(bytes: &[u8]) -> Result<(), String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|_| "Skins have to be PNG pictures.".to_string())?;
    match (img.width(), img.height()) {
        (64, 64) | (64, 32) => Ok(()),
        (w, h) => Err(format!("That picture is {w}×{h}. Skins are 64×64 (or 64×32).")),
    }
}

// ---------- Mojang ----------

async fn mc_account() -> anyhow::Result<Account> {
    let cfg = crate::config::Config::load();
    let accounts = crate::auth::load_accounts();
    let acc = accounts.iter().find(|a| a.id == cfg.selected_account).or_else(|| accounts.first()).cloned().ok_or_else(|| anyhow::anyhow!("Add an account first"))?;
    if acc.is_offline() {
        anyhow::bail!("Changing your skin needs a Microsoft account.");
    }
    let fresh = crate::auth::ensure_fresh(&cfg, &acc).await?;
    if fresh.access_token != acc.access_token {
        let _ = crate::auth::upsert(fresh.clone());
    }
    Ok(fresh)
}

async fn answer(r: reqwest::Response) -> anyhow::Result<Value> {
    let status = r.status();
    let body: Value = r.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = body["errorMessage"].as_str().or(body["error"].as_str()).unwrap_or("").to_string();
        if status.as_u16() == 429 {
            anyhow::bail!("Minecraft says to slow down. Wait a minute and try again.");
        }
        anyhow::bail!("Minecraft answered {status}{}", if msg.is_empty() { String::new() } else { format!(": {msg}") });
    }
    Ok(body)
}

async fn profile() -> anyhow::Result<Value> {
    let acc = mc_account().await?;
    answer(crate::net::client().get(API).bearer_auth(&acc.access_token).send().await?).await
}

async fn upload(bytes: Vec<u8>, variant: String) -> anyhow::Result<Value> {
    let acc = mc_account().await?;
    let boundary = format!("----vexskin{}", uuid::Uuid::new_v4().simple());
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n").as_bytes());
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
    body.extend_from_slice(&bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let r = crate::net::client()
        .post(format!("{API}/skins"))
        .bearer_auth(&acc.access_token)
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .send()
        .await?;
    answer(r).await?;
    profile().await
}

async fn reset_skin() -> anyhow::Result<Value> {
    let acc = mc_account().await?;
    answer(crate::net::client().delete(format!("{API}/skins/active")).bearer_auth(&acc.access_token).send().await?).await?;
    profile().await
}

async fn set_cape(id: Option<String>) -> anyhow::Result<Value> {
    let acc = mc_account().await?;
    let c = crate::net::client();
    let r = match id {
        Some(id) => c.put(format!("{API}/capes/active")).bearer_auth(&acc.access_token).json(&json!({ "capeId": id })).send().await?,
        None => c.delete(format!("{API}/capes/active")).bearer_auth(&acc.access_token).send().await?,
    };
    answer(r).await?;
    profile().await
}

/// The active skin's URL and variant ("classic" / "slim").
fn active_skin(p: &Value) -> Option<(String, String)> {
    let s = p["skins"].as_array()?.iter().find(|s| s["state"] == "ACTIVE")?;
    Some((s["url"].as_str()?.to_string(), s["variant"].as_str().unwrap_or("CLASSIC").to_lowercase()))
}

/// Owned capes: (id, name, url, active).
fn capes(p: &Value) -> Vec<(String, String, String, bool)> {
    p["capes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| Some((c["id"].as_str()?.to_string(), c["alias"].as_str().unwrap_or("Cape").replace('_', " "), c["url"].as_str().unwrap_or("").to_string(), c["state"] == "ACTIVE")))
                .collect()
        })
        .unwrap_or_default()
}

// ---------- page ----------

#[derive(Default)]
pub struct SkinState {
    profile: Option<Value>,
    acc: String,
    loading: bool,
    error: String,
    offline: bool,
    busy: Option<String>,
    saved: Vec<Saved>,
    /// the saved skin that is being worn
    current: String,
    shown_at: f64,
    view: crate::skin3d::SkinView,
    /// decoded skins and capes for the 3D view (None while loading or if it failed)
    pics: HashMap<String, Option<std::sync::Arc<crate::skin3d::Pic>>>,
    yaw: f32,
    /// how far the automatic turning has got; it pauses while you drag
    spin: f32,
    last_frame: f64,
}

impl App {
    /// A skin or cape picture for the 3D view, loaded in the background the first time.
    fn skin_pic(&mut self, url: &str, cape: bool) -> Option<std::sync::Arc<crate::skin3d::Pic>> {
        if let Some(p) = self.skin.pics.get(url) {
            return p.clone();
        }
        self.skin.pics.insert(url.to_string(), None);
        let url = url.to_string();
        self.run(async move {
            let bytes = async { crate::net::client().get(&url).send().await.ok()?.bytes().await.ok() }.await;
            Box::new(move |a: &mut App| {
                let pic = bytes.and_then(|b| if cape { crate::skin3d::cape_pic(&url, &b) } else { crate::skin3d::skin_pic(&url, &b) });
                a.skin.pics.insert(url, pic.map(std::sync::Arc::new));
            }) as Apply
        });
        None
    }

    pub fn skin_open(&mut self) {
        self.skin.saved = load_index().skins;
        self.skin_load(false);
    }

    fn skin_load(&mut self, force: bool) {
        let Some(acc) = self.account().cloned() else { return };
        if acc.is_offline() {
            self.skin.profile = None;
            self.skin.offline = true;
            self.skin.error.clear();
            return;
        }
        self.skin.offline = false;
        if self.skin.loading || (self.skin.profile.is_some() && !force && self.skin.acc == acc.id) {
            return;
        }
        self.skin.loading = true;
        self.skin.error.clear();
        self.run(async move {
            let r = profile().await;
            Box::new(move |a: &mut App| {
                a.skin.loading = false;
                match r {
                    Ok(p) => {
                        a.skin.acc = acc.id;
                        a.skin_profile(p);
                    }
                    Err(e) => a.skin.error = format!("{e:#}"),
                }
            }) as Apply
        });
    }

    /// A fresh profile from Mojang: show it, and keep a copy of the skin being worn.
    fn skin_profile(&mut self, p: Value) {
        if self.skin.profile.is_none() {
            self.skin.shown_at = self.now();
        }
        if let Some((url, variant)) = active_skin(&p) {
            match load_index().urls.get(&url) {
                Some(sha) if file(sha).exists() => self.skin.current = sha.clone(),
                _ => {
                    self.run(async move {
                        let bytes = async { crate::net::client().get(&url).send().await.ok()?.bytes().await.ok() }.await;
                        Box::new(move |a: &mut App| {
                            if let Some(b) = bytes {
                                a.skin.current = keep(&b, &variant, Some(&url));
                                a.skin.saved = load_index().skins;
                            }
                        }) as Apply
                    });
                }
            }
        }
        self.skin.profile = Some(p);
    }

    /// Runs a change against Mojang with the page locked and a label showing.
    fn skin_do(&mut self, label: &str, done: &'static str, job: impl std::future::Future<Output = anyhow::Result<Value>> + Send + 'static, after: impl FnOnce(&mut App, &Value) + Send + 'static) {
        if self.skin.busy.is_some() {
            return;
        }
        self.skin.busy = Some(label.to_string());
        self.run(async move {
            let r = job.await;
            Box::new(move |a: &mut App| {
                a.skin.busy = None;
                match r {
                    Ok(p) => {
                        after(a, &p);
                        a.skin_profile(p);
                        a.toast(done, false);
                    }
                    Err(e) => a.toast(format!("{e:#}"), true),
                }
            }) as Apply
        });
    }

    fn skin_wear(&mut self, bytes: Vec<u8>, variant: String) {
        if let Err(e) = check_png(&bytes) {
            return self.toast(e, true);
        }
        let sha = keep(&bytes, &variant, None);
        self.skin.saved = load_index().skins;
        self.skin_do("Changing your skin…", "Skin changed", upload(bytes, variant), move |a, p| {
            // remember which saved skin Mojang's new texture URL shows, so it isn't saved twice
            if let Some((url, _)) = active_skin(p) {
                let mut ix = load_index();
                ix.urls.insert(url, sha.clone());
                save_index(&ix);
            }
            a.skin.current = sha;
        });
    }

    fn skin_upload(&mut self) {
        let variant = self.skin_variant();
        let Some(path) = rfd::FileDialog::new().add_filter("Skin (PNG)", &["png"]).pick_file() else { return };
        match std::fs::read(&path) {
            Ok(b) => self.skin_wear(b, variant),
            Err(e) => self.toast(format!("Couldn't read that file: {e}"), true),
        }
    }

    fn skin_variant(&self) -> String {
        self.skin.profile.as_ref().and_then(active_skin).map(|(_, v)| v).unwrap_or_else(|| "classic".into())
    }

    pub fn skin_page(&mut self, ui: &mut Ui) {
        // follow account switches
        if let Some(acc) = self.account() {
            let off = acc.is_offline();
            if off != self.skin.offline || (!off && !self.skin.loading && self.skin.profile.is_some() && self.skin.acc != acc.id) {
                self.skin_load(true);
            }
        }
        let area = ui.max_rect();
        let inner = Rect::from_min_max(area.min + Vec2::new(34.0, 16.0), area.max - Vec2::new(34.0, 0.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.y = 0.0;
        crate::library::page_head(ui, "Skin", "Change the skin and cape everyone sees you wearing in Minecraft.");
        ui.add_space(18.0);
        let p = ui.painter().clone();
        let msg = if self.skin.offline {
            Some(("Changing your skin needs a Microsoft account. Offline accounts can't change skins.".to_string(), false))
        } else if !self.skin.error.is_empty() {
            Some((format!("Couldn't load your skin: {}", self.skin.error), true))
        } else if self.skin.profile.is_none() {
            Some(("Loading your skin…".to_string(), false))
        } else {
            None
        };
        if let Some((m, bad)) = msg {
            let w = ui.available_width();
            let g = p.layout(m, font(13.5, W::Regular), if bad { rgb(0xff, 0xb4, 0xb4) } else { FG2 }, w - 160.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y + 28.0), Sense::hover());
            boxed(&p, r, 12.0, if bad { rgba(120, 30, 30, 0.25) } else { white(0.04) }, line());
            p.galley(Pos2::new(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, FG2);
            if bad {
                let br = Rect::from_min_size(Pos2::new(r.right() - 120.0, r.center().y - 17.0), Vec2::new(106.0, 34.0));
                let mut b = ui.new_child(UiBuilder::new().max_rect(br));
                if widgets::btn(&mut b, "Try again", None, Kind::Normal, Size::Md, true).clicked() {
                    self.skin_load(true);
                }
            }
            return;
        }
        let prof = self.skin.profile.clone().unwrap_or_default();
        let busy = self.skin.busy.clone();
        let top = ui.cursor().min.y;
        let left = Rect::from_min_max(Pos2::new(inner.left(), top), Pos2::new(inner.left() + 290.0, inner.bottom() - 24.0));
        let right = Rect::from_min_max(Pos2::new(left.right() + 26.0, top), Pos2::new(inner.right(), inner.bottom()));

        // ---- the skin you're wearing ----
        self.glass(&p, left, 16.0);
        p.rect(left, CornerRadius::same(16), rgba(16, 21, 28, 0.62), Stroke::new(1.0, line2()), StrokeKind::Inside);
        let variant = self.skin_variant();
        let slim = variant == "slim";
        let stage = Rect::from_min_max(left.min + Vec2::new(16.0, 16.0), Pos2::new(left.right() - 16.0, left.bottom() - 190.0));
        radial(&p, stage, stage.width() * 0.55);
        // the 3D player: moves on its own, drag to turn it
        let drag = ui.interact(stage, ui.id().with("skin-stage"), Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab);
        let now = self.now();
        let dt = ((now - self.skin.last_frame) as f32).clamp(0.0, 0.1);
        self.skin.last_frame = now;
        if drag.dragged() {
            self.skin.yaw += drag.drag_delta().x * 0.012;
        } else {
            // let go: it keeps turning on its own from wherever you left it
            self.skin.spin += dt;
        }
        let url = active_skin(&prof).map(|(u, _)| u);
        let cape_url = capes(&prof).into_iter().find(|c| c.3).map(|c| c.2).filter(|u| !u.is_empty());
        let skin_pic = url.as_deref().and_then(|u| self.skin_pic(u, false));
        let cape_pic = cape_url.as_deref().and_then(|u| self.skin_pic(u, true));
        if let Some(sp) = skin_pic {
            let t = (self.now() - self.skin.shown_at) as f32;
            let sway = (self.skin.spin * 0.45).sin() * 0.35 - 0.35;
            #[cfg(debug_assertions)]
            let sway = sway + std::env::var("VEX_DEV_SKIN_YAW").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            self.skin.view.paint(ui, stage, sp, cape_pic, slim, t, self.skin.yaw + sway);
            ui.ctx().request_repaint();
        }
        let name = self.account().map(|a| a.name.clone()).unwrap_or_default();
        let ng = p.layout_no_wrap(name, font(18.0, W::Bold), FG);
        p.galley(Pos2::new(left.center().x - ng.size().x / 2.0, stage.bottom() + 8.0), ng, FG);
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(left.left() + 18.0, stage.bottom() + 44.0), Pos2::new(left.right() - 18.0, left.bottom() - 16.0))).layout(egui::Layout::top_down(egui::Align::Center)));
        c.spacing_mut().item_spacing.y = 10.0;
        c.label(egui::RichText::new("ARM STYLE").font(font(11.0, W::Semi)).color(MUTED));
        if let Some(v) = widgets::chips(&mut c, "skin-arms", &[("classic", "Classic"), ("slim", "Slim")], &variant) {
            if v != variant && busy.is_none() {
                match std::fs::read(file(&self.skin.current)) {
                    Ok(b) if !self.skin.current.is_empty() => self.skin_wear(b, v),
                    _ => self.toast("Your skin is still loading. Try again in a moment.", true),
                }
            }
        }
        let bw = left.width() - 36.0;
        c.allocate_ui_with_layout(Vec2::new(bw, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if widgets::btn(ui, "Upload skin", Some("import"), Kind::Primary, Size::Md, busy.is_none()).on_hover_text("Pick a 64×64 PNG skin file").clicked() {
                self.skin_upload();
            }
            if widgets::btn(ui, "Reset", None, Kind::Normal, Size::Md, busy.is_none()).on_hover_text("Go back to a default Minecraft skin").clicked() {
                self.confirm("Reset your skin?", "You'll wear one of Minecraft's default skins. Your current skin stays in Your skins, so you can switch back.", "Reset", false, |a| {
                    a.skin_do("Resetting your skin…", "Skin reset", reset_skin(), |a, _| a.skin.current.clear());
                });
            }
        });
        if let Some(b) = &busy {
            c.label(egui::RichText::new(b).font(font(12.5, W::Medium)).color(ACCENT));
        }

        // ---- saved skins and capes ----
        let mut r_ui = ui.new_child(UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
        let age = (self.now() - self.skin.shown_at) as f32;
        egui::ScrollArea::vertical().id_salt("skin-scroll").auto_shrink([false, false]).show(&mut r_ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            section(ui, "Your skins", "Skins you've worn or uploaded. Click one to wear it.");
            let saved = self.skin.saved.clone();
            let w = ui.available_width();
            let (cw, ch, gap) = (128.0, 176.0, 12.0);
            let cols = ((w + gap) / (cw + gap)).floor().max(1.0) as usize;
            let rows = saved.len().div_ceil(cols).max(1);
            let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + gap) - gap), Sense::hover());
            if saved.is_empty() {
                let g = p.layout_no_wrap("Upload a skin and it shows up here.".into(), font(13.0, W::Regular), MUTED);
                ui.painter().galley(grid.min + Vec2::new(0.0, 8.0), g, MUTED);
            }
            let mut remove = None;
            for (n, s) in saved.iter().enumerate() {
                let a = ease_out((age - n as f32 * 0.03) / 0.35);
                let r = Rect::from_min_size(Pos2::new(grid.left() + (n % cols) as f32 * (cw + gap), grid.top() + (n / cols) as f32 * (ch + gap) + (1.0 - a) * 8.0), Vec2::new(cw, ch));
                let on = s.sha == self.skin.current;
                let resp = ui.interact(r, ui.id().with(("skin", &s.sha)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                card(ui, r, &resp, on, if on { "Wearing" } else { "" });
                let path = file(&s.sha);
                let tex = self.img.get_with(&self.br, &format!("skinfile:{}", s.sha), true, move || std::fs::read(path).map_err(|e| e.to_string()));
                if let Some(tex) = tex {
                    let fr = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 76.0), Vec2::new(52.0, 104.0));
                    paint_figure(ui.painter(), &tex, fr, s.variant == "slim", a);
                }
                let lg = p.layout_no_wrap(if s.variant == "slim" { "Slim arms".into() } else { "Classic arms".into() }, font(12.0, W::Medium), MUTED);
                ui.painter().galley(Pos2::new(r.center().x - lg.size().x / 2.0, r.bottom() - 30.0), lg, MUTED);
                if !on && resp.hovered() {
                    let tr = Rect::from_center_size(Pos2::new(r.right() - 18.0, r.top() + 18.0), Vec2::splat(24.0));
                    let tresp = ui.interact(tr, ui.id().with(("skin-del", &s.sha)), Sense::click()).on_hover_text("Remove from Your skins");
                    widgets::paint_ghost(ui, tr, &tresp, "trash", 13.0, FG2);
                    if tresp.clicked() {
                        remove = Some(s.sha.clone());
                        continue;
                    }
                }
                if resp.clicked() && !on && busy.is_none() {
                    match std::fs::read(file(&s.sha)) {
                        Ok(b) => self.skin_wear(b, s.variant.clone()),
                        Err(e) => self.toast(format!("Couldn't read that skin: {e}"), true),
                    }
                }
            }
            if let Some(sha) = remove {
                let mut ix = load_index();
                ix.skins.retain(|s| s.sha != sha);
                ix.urls.retain(|_, v| *v != sha);
                save_index(&ix);
                let _ = std::fs::remove_file(file(&sha));
                self.skin.saved = ix.skins;
            }

            ui.add_space(30.0);
            section(ui, "Capes", "Capes on your Minecraft account. Click one to wear it.");
            let caps = capes(&prof);
            let any_on = caps.iter().any(|c| c.3);
            let mut items: Vec<(Option<String>, String, String, bool)> = vec![(None, "No cape".into(), String::new(), !any_on)];
            items.extend(caps.into_iter().map(|(id, n, u, on)| (Some(id), n, u, on)));
            let rows = items.len().div_ceil(cols);
            let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + gap) - gap), Sense::hover());
            for (n, (id, label, url, on)) in items.iter().enumerate() {
                let a = ease_out((age - 0.15 - n as f32 * 0.03) / 0.35);
                let r = Rect::from_min_size(Pos2::new(grid.left() + (n % cols) as f32 * (cw + gap), grid.top() + (n / cols) as f32 * (ch + gap) + (1.0 - a) * 8.0), Vec2::new(cw, ch));
                let resp = ui.interact(r, ui.id().with(("cape", n)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                card(ui, r, &resp, *on, if *on { "Wearing" } else { "" });
                let art = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 74.0), Vec2::new(55.0, 88.0));
                if url.is_empty() {
                    ui.painter().rect_stroke(art, CornerRadius::same(4), Stroke::new(1.5, white(0.18 * a)), StrokeKind::Inside);
                    ui.painter().line_segment([art.left_bottom() + Vec2::new(8.0, -8.0), art.right_top() + Vec2::new(-8.0, 8.0)], Stroke::new(1.5, white(0.18 * a)));
                } else if let Some(tex) = self.img.get(&self.br, url) {
                    let [tw, th] = tex.size();
                    let (sx, sy) = (64.0 / tw as f32, 32.0 / th as f32);
                    let uv = Rect::from_min_size(Pos2::new(1.0 / 64.0 * sx, 1.0 / 32.0 * sy), Vec2::new(10.0 / 64.0 * sx, 16.0 / 32.0 * sy));
                    ui.painter().add(egui::epaint::RectShape::filled(art, CornerRadius::same(3), white(a)).with_texture(tex.id(), uv));
                }
                let lg = p.layout(label.clone(), font(12.5, W::Semi), FG, cw - 16.0);
                ui.painter().galley(Pos2::new(r.center().x - lg.size().x / 2.0, r.bottom() - 34.0), lg, FG);
                if resp.clicked() && !on && busy.is_none() {
                    let id = id.clone();
                    let (l, d) = if id.is_some() { ("Changing your cape…", "Cape changed") } else { ("Taking your cape off…", "Cape hidden") };
                    self.skin_do(l, d, set_cape(id), |_, _| {});
                }
            }
            ui.add_space(30.0);
        });
        if age < 1.2 {
            ui.ctx().request_repaint();
        }
    }
}

fn section(ui: &mut Ui, title: &str, sub: &str) {
    ui.label(egui::RichText::new(title).font(font(17.0, W::Bold)).color(FG));
    ui.add_space(3.0);
    ui.label(egui::RichText::new(sub).font(font(12.5, W::Regular)).color(MUTED));
    ui.add_space(12.0);
}

fn card(ui: &Ui, r: Rect, resp: &egui::Response, on: bool, tag: &str) {
    let ht = hover_t(ui, resp.id, resp.hovered());
    let p = ui.painter();
    p.rect(r, CornerRadius::same(12), white(0.035 + 0.03 * ht), if on { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, line()) }, StrokeKind::Inside);
    if !tag.is_empty() {
        let g = p.layout_no_wrap(tag.to_string(), font(10.5, W::Bold), rgb(0x0b, 0x12, 0x1a));
        let pr = Rect::from_min_size(r.min + Vec2::new(8.0, 8.0), g.size() + Vec2::new(12.0, 6.0));
        p.rect_filled(pr, CornerRadius::same(8), ACCENT);
        p.galley(pr.min + Vec2::new(6.0, 3.0), g, rgb(0x0b, 0x12, 0x1a));
    }
}

fn radial(p: &egui::Painter, r: Rect, radius: f32) {
    for i in 0..10 {
        let t = i as f32 / 10.0;
        p.circle_filled(r.center(), radius * (1.0 - t), rgba(120, 180, 255, 0.012 + 0.006 * t));
    }
}

/// The front of a Minecraft player drawn from its skin, filling `fr` (1 wide : 2 tall).
/// Handles 64x64 skins (with their second layer) and old 64x32 ones.
pub fn paint_figure(p: &egui::Painter, tex: &TextureHandle, fr: Rect, slim: bool, alpha: f32) {
    let [tw, th] = tex.size();
    let (tw, th) = (tw as f32, th as f32);
    let old = th < tw; // 64x32
    let s = fr.height() / 32.0;
    let o = Pos2::new(fr.center().x - 8.0 * s, fr.top());
    let aw = if slim { 3.0 } else { 4.0 };
    let tint = white(alpha);
    // (x, y, w, h on the figure) from (u, v) on the skin, mirrored, inflated (second layer)
    let part = |x: f32, y: f32, w: f32, h: f32, u: f32, v: f32, mirror: bool, grow: f32| {
        let r = Rect::from_min_size(o + Vec2::new(x * s, y * s), Vec2::new(w * s, h * s)).expand(grow * s);
        let (u0, u1) = if mirror { ((u + w) / tw, u / tw) } else { (u / tw, (u + w) / tw) };
        let uv = Rect::from_min_max(Pos2::new(u0, v / th), Pos2::new(u1, (v + h) / th));
        p.add(egui::epaint::RectShape::filled(r, CornerRadius::ZERO, tint).with_texture(tex.id(), uv));
    };
    let ax = 4.0 - aw;
    // first layer
    part(4.0, 0.0, 8.0, 8.0, 8.0, 8.0, false, 0.0);
    part(4.0, 8.0, 8.0, 12.0, 20.0, 20.0, false, 0.0);
    part(ax, 8.0, aw, 12.0, 44.0, 20.0, false, 0.0);
    part(4.0, 20.0, 4.0, 12.0, 4.0, 20.0, false, 0.0);
    if old {
        part(12.0, 8.0, aw, 12.0, 44.0, 20.0, true, 0.0);
        part(8.0, 20.0, 4.0, 12.0, 4.0, 20.0, true, 0.0);
    } else {
        part(12.0, 8.0, aw, 12.0, 36.0, 52.0, false, 0.0);
        part(8.0, 20.0, 4.0, 12.0, 20.0, 52.0, false, 0.0);
        // second layer
        part(4.0, 8.0, 8.0, 12.0, 20.0, 36.0, false, 0.25);
        part(ax, 8.0, aw, 12.0, 44.0, 36.0, false, 0.25);
        part(12.0, 8.0, aw, 12.0, 52.0, 52.0, false, 0.25);
        part(4.0, 20.0, 4.0, 12.0, 4.0, 36.0, false, 0.25);
        part(8.0, 20.0, 4.0, 12.0, 4.0, 52.0, false, 0.25);
    }
    part(4.0, 0.0, 8.0, 8.0, 40.0, 8.0, false, 0.5);
}
