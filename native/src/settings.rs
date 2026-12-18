//! Settings dialog (game, accounts, about) and the Import dialog, plus modpack files dropped on the window.

use crate::app::{Apply, App, Modal, Page};
use crate::dialogs;
use crate::icons;
use crate::import::Found;
use crate::theme::*;
use crate::widgets::{self, hover_t, Kind, Size};
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};
use std::sync::{Arc, Mutex};

impl App {
    pub fn open_settings(&mut self, tab: &str) {
        let c = &self.cfg;
        self.open_modal(Settings {
            tab: if tab.is_empty() { "game".into() } else { tab.to_string() },
            mem: c.memory_mb as f32,
            w: c.width.to_string(),
            h: c.height.to_string(),
            java: c.java_path.clone(),
            jvm: c.jvm_args.clone(),
            site: None,
        });
    }

    pub fn open_import(&mut self, tab: &str) {
        self.open_modal(Import { tab: tab.to_string(), list: None, slot: None, q: String::new(), worlds: true, opened: None });
    }

    /// Runs an import with the task card showing, then opens the new instance.
    fn import_run(&mut self, label: String, fut: impl std::future::Future<Output = anyhow::Result<crate::instances::Instance>> + Send + 'static) {
        if self.busy.is_none() {
            self.busy = Some("modpack".into());
        }
        self.progress = Some((label.clone(), 0, 0));
        self.run(async move {
            let r = fut.await;
            Box::new(move |a: &mut App| {
                if a.busy.as_deref() == Some("modpack") {
                    a.busy = None;
                }
                a.progress = None;
                match r {
                    Ok(inst) => {
                        a.note(format!("{label}: done ({})", inst.name), false);
                        a.toast(format!("{} imported", inst.name), false);
                        a.refresh();
                        a.open_instance(&inst.id, "overview", Page::Library);
                        a.offer_vex(&inst);
                    }
                    Err(e) => {
                        a.toast(format!("{e:#}"), true);
                        a.note(format!("{label} failed: {e:#}"), true);
                    }
                }
            }) as Apply
        });
    }

    fn import_path(&mut self, path: std::path::PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.import_run(format!("Importing {name}"), async move { crate::import::import_file(&path, "").await });
    }

    /// Files dropped on the window: mods, packs and worlds go into the open instance, modpacks become a new one.
    pub fn handle_drops(&mut self, ctx: &egui::Context) {
        let target = if self.page == Page::Instance { self.instance(&self.inst.id).cloned() } else { None };
        // While files are dragged over an open instance, show where they'll go.
        if let Some(i) = &target {
            if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                let r = ctx.content_rect().shrink(10.0);
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("dropzone")));
                p.rect_filled(r, CornerRadius::same(16), rgba(8, 10, 14, 0.78));
                p.rect_stroke(r, CornerRadius::same(16), Stroke::new(2.0, ACCENT), StrokeKind::Inside);
                p.text(r.center() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, format!("Drop to add to {}", i.name), font(22.0, W::Bold), FG);
                p.text(r.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Mods, resource packs, shader packs, data packs, worlds or a modpack", font(13.0, W::Regular), FG2);
            }
        }
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if dropped.is_empty() || self.accounts.is_empty() {
            return;
        }
        let mut packs = Vec::new();
        let mut items: Vec<(std::path::PathBuf, String)> = Vec::new();
        let mut unknown = 0;
        for p in dropped {
            match drop_kind(&p) {
                Some("modpack") => packs.push(p),
                Some(k) => items.push((p, k.to_string())),
                None => unknown += 1,
            }
        }
        if !items.is_empty() {
            let Some(inst) = target else {
                return self.toast("Open an instance, then drop mods, packs or worlds on it to add them", true);
            };
            if items.iter().any(|(_, k)| k == "mod") && self.is_running(&inst.id) {
                return self.toast(format!("{} is running. Close Minecraft first, then drop the mods again.", inst.name), true);
            }
            let (dps, rest): (Vec<_>, Vec<_>) = items.into_iter().partition(|(_, k)| k == "datapack");
            if !rest.is_empty() {
                self.drop_into(inst.clone(), rest);
            }
            if !dps.is_empty() {
                // Data packs belong to one world: the one picked on the Data packs tab, or ask.
                let preset = Some(self.inst.dp_world.clone()).filter(|w| !w.is_empty());
                let i2 = inst.clone();
                self.pick_world(&inst, preset, Box::new(move |a: &mut App, w: Option<String>| {
                    if let Some(w) = w {
                        a.drop_into(i2, dps.into_iter().map(|(p, _)| (p, format!("datapack:{w}"))).collect());
                    }
                }));
            }
        } else if let Some(p) = packs.into_iter().next() {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            self.confirm(&format!("Import {name}?"), "The launcher makes a new instance from this modpack and downloads its mods. Your other instances aren't changed.", "Import", false, move |a| a.import_path(p));
        } else if unknown > 0 {
            self.toast("Drop mods (.jar), resource, shader or data packs, worlds, or a Modrinth modpack (.mrpack)", true);
        }
    }

    /// Copies dropped files and folders into an instance off the UI thread, then reports what landed.
    fn drop_into(&mut self, inst: crate::instances::Instance, items: Vec<(std::path::PathBuf, String)>) {
        self.progress = Some((format!("Adding to {}", inst.name), 0, 0));
        self.run(async move {
            let i2 = inst.clone();
            let results = tokio::task::spawn_blocking(move || items.iter().map(|(p, k)| place(&i2, p, k).map(|n| (n, k.clone())).map_err(|e| format!("{}: {e:#}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))).collect::<Vec<_>>())
                .await
                .unwrap_or_default();
            let added: Vec<(String, String)> = results.iter().filter_map(|r| r.as_ref().ok().cloned()).collect();
            let mods: Vec<String> = added.iter().filter(|(_, k)| k == "mod").map(|(n, _)| n.clone()).collect();
            // A newer copy of a mod that's already installed replaces the old file, like an update does.
            let replaced = if mods.is_empty() { Vec::new() } else { crate::modmeta::remove_other_versions(&inst, "mod", &mods).await.unwrap_or_default() };
            Box::new(move |a: &mut App| {
                a.progress = None;
                for e in results.iter().filter_map(|r| r.as_ref().err()) {
                    a.toast(format!("Couldn't add {e}"), true);
                }
                if !added.is_empty() {
                    let label = |k: &str| match k {
                        "mod" => "mod",
                        "resourcepack" => "resource pack",
                        "shader" => "shader pack",
                        "world" => "world",
                        _ => "data pack",
                    };
                    let msg = if added.len() == 1 {
                        format!("Added {} to {}", added[0].0, inst.name)
                    } else {
                        let kinds: std::collections::BTreeSet<&str> = added.iter().map(|(_, k)| label(k)).collect();
                        let noun = if kinds.len() == 1 { format!("{}s", label(&added[0].1)) } else { "files".into() };
                        format!("Added {} {noun} to {}", added.len(), inst.name)
                    };
                    a.toast(msg, false);
                    a.note(format!("Dropped into {}: {}", inst.name, added.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")), false);
                }
                if !replaced.is_empty() {
                    a.toast(format!("Replaced the older {}", replaced.join(", ")), false);
                }
                a.inst.reload_soon();
            }) as Apply
        });
    }
}

/// What a dropped file or folder is: "mod", "resourcepack", "shader", "datapack", "world" or "modpack".
fn drop_kind(p: &std::path::Path) -> Option<&'static str> {
    if p.is_dir() {
        let has = |n: &str| p.join(n).exists();
        return if has("level.dat") {
            Some("world")
        } else if has("shaders") {
            Some("shader")
        } else if has("pack.mcmeta") {
            Some(if has("data") && !has("assets") { "datapack" } else { "resourcepack" })
        } else {
            None
        };
    }
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "jar" => Some("mod"),
        "mrpack" => Some("modpack"),
        "zip" => {
            let zip = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
            let names: Vec<&str> = zip.file_names().collect();
            let any = |f: &dyn Fn(&str) -> bool| names.iter().any(|n| f(n));
            if any(&|n| n == "modrinth.index.json") {
                Some("modpack")
            } else if any(&|n| n == "level.dat" || (n.ends_with("/level.dat") && n.matches('/').count() == 1)) {
                Some("world")
            } else if any(&|n| n.starts_with("shaders/")) {
                Some("shader")
            } else if any(&|n| n == "pack.mcmeta") {
                Some(if any(&|n| n.starts_with("data/")) && !any(&|n| n.starts_with("assets/")) { "datapack" } else { "resourcepack" })
            } else {
                None
            }
        }
        _ => None,
    }
}

/// A free name in `dir`: `name`, else "name (2)", "name (3)"...
fn free_name(dir: &std::path::Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} ({n})")).find(|n| !dir.join(n).exists()).unwrap()
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_dir() { copy_dir(&src, &dst)? } else { std::fs::copy(&src, &dst).map(|_| ())? }
    }
    Ok(())
}

/// Puts one dropped file or folder where it belongs in the instance. Returns the name it got there.
fn place(inst: &crate::instances::Instance, p: &std::path::Path, kind: &str) -> anyhow::Result<String> {
    use anyhow::Context;
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).context("no file name")?;
    if kind == "world" {
        let saves = inst.game_dir().join("saves");
        std::fs::create_dir_all(&saves)?;
        if p.is_dir() {
            let n = free_name(&saves, &name);
            copy_dir(p, &saves.join(&n))?;
            return Ok(n);
        }
        // A zipped world: level.dat sits at the top or inside one folder.
        let mut zip = zip::ZipArchive::new(std::fs::File::open(p)?)?;
        let level = zip.file_names().find(|n| *n == "level.dat" || (n.ends_with("/level.dat") && n.matches('/').count() == 1)).context("no level.dat")?.to_string();
        let prefix = level.strip_suffix("level.dat").unwrap_or("").to_string();
        let base = if prefix.is_empty() { p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "World".into()) } else { prefix.trim_end_matches('/').to_string() };
        let n = free_name(&saves, &base);
        let out = saves.join(&n);
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            let Some(rel) = f.enclosed_name() else { continue };
            let Ok(rel) = rel.strip_prefix(&prefix) else { continue };
            let dst = out.join(rel);
            if f.is_dir() {
                std::fs::create_dir_all(&dst)?;
            } else {
                if let Some(d) = dst.parent() {
                    std::fs::create_dir_all(d)?;
                }
                std::io::copy(&mut f, &mut std::fs::File::create(&dst)?)?;
            }
        }
        return Ok(n);
    }
    let dir = crate::instances::content_dir(inst, kind);
    std::fs::create_dir_all(&dir)?;
    if p.is_dir() {
        copy_dir(p, &dir.join(&name))?;
    } else {
        std::fs::copy(p, dir.join(&name))?;
    }
    Ok(name)
}

// ---------- settings ----------

type TextSlot = Arc<Mutex<Option<String>>>;

struct Settings {
    tab: String,
    mem: f32,
    w: String,
    h: String,
    java: String,
    jvm: String,
    site: Option<TextSlot>,
}

impl Modal for Settings {
    fn width(&self) -> f32 {
        760.0
    }
    fn padded(&self) -> bool {
        false
    }
    fn height(&self) -> Option<f32> {
        Some(520.0)
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let full = ui.max_rect();
        let side = Rect::from_min_size(full.min, Vec2::new(190.0, full.height()));
        let p = ui.painter();
        p.rect_filled(side, CornerRadius { nw: 16, sw: 16, ne: 0, se: 0 }, white(0.02));
        p.vline(side.right(), full.y_range(), Stroke::new(1.0, line()));
        let mut su = ui.new_child(UiBuilder::new().max_rect(side.shrink2(Vec2::new(10.0, 18.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        su.spacing_mut().item_spacing.y = 2.0;
        let mut job = egui::text::LayoutJob::default();
        job.append("SETTINGS", 10.0, egui::TextFormat { font_id: font(11.0, W::Semi), color: MUTED, extra_letter_spacing: 0.9, ..Default::default() });
        su.label(job);
        su.add_space(6.0);
        for (k, l) in [("game", "Game"), ("accounts", "Accounts"), ("about", "About & updates")] {
            let w = su.available_width();
            let (r, resp) = su.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
            let on = self.tab == k;
            let t = hover_t(&su, resp.id, resp.hovered());
            if on {
                su.painter().rect_filled(r, CornerRadius::same(8), white(0.07));
            }
            su.painter().text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, l, font(13.0, W::Medium), if on { FG } else { lerp_color(MUTED, FG, t) });
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = k.into();
            }
        }
        let content = Rect::from_min_max(Pos2::new(side.right() + 26.0, full.top() + 24.0), full.max - Vec2::new(26.0, 24.0));
        let mut cu = ui.new_child(UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut keep = true;
        cu.horizontal(|ui| {
            let t = match self.tab.as_str() {
                "accounts" => "Accounts",
                "about" => "About & updates",
                _ => "Game",
            };
            dialogs::title(ui, t);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_ic(ui, "x", 30.0, 16.0, "Close").clicked() {
                    keep = false;
                }
            });
        });
        cu.add_space(12.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut cu, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;
            match self.tab.as_str() {
                "accounts" => self.accounts(app, ui),
                "about" => self.about(app, ui),
                _ => self.game(app, ui),
            }
        });
        keep
    }
}

impl Settings {
    fn game(&mut self, app: &mut App, ui: &mut Ui) {
        let mut save = false;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            dialogs::field_label(ui, "Memory allocation");
            let mut m = self.mem as u32;
            let w = ui.available_width();
            if widgets::mem_slider(ui, egui::Id::new("set-mem"), &mut m, None, w) {
                app.cfg.memory_mb = m;
                save = true;
            }
            self.mem = m as f32;
            hint(ui, "How much RAM Minecraft may use, in MB. 4096 suits most setups.");
        });
        ui.columns(2, |c| {
            for (k, (label, v)) in [("Width", &mut self.w), ("Height", &mut self.h)].into_iter().enumerate() {
                c[k].spacing_mut().item_spacing.y = 6.0;
                dialogs::field_label(&mut c[k], label);
                let w = c[k].available_width();
                if widgets::input(&mut c[k], v, "", w).lost_focus() {
                    let n = v.trim().parse().unwrap_or(0);
                    if k == 0 {
                        app.cfg.width = n;
                    } else {
                        app.cfg.height = n;
                    }
                    save = true;
                }
            }
        });
        if widgets::check(ui, &mut app.cfg.fullscreen, "Start in fullscreen").changed() {
            save = true;
        }
        if widgets::check(ui, &mut app.cfg.close_on_launch, "Minimize the launcher when the game starts").changed() {
            save = true;
        }
        if widgets::check(ui, &mut app.cfg.sync_settings, "Share settings and keybinds between instances").changed() {
            save = true;
        }
        if app.cfg.sync_settings {
            ui.label(egui::RichText::new("Minecraft options, keybinds and VexClient settings carry over to every instance. Resource packs stay per instance.").size(12.0).color(crate::theme::MUTED));
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            dialogs::field_label(ui, "Java executable");
            let w = ui.available_width();
            if widgets::input(ui, &mut self.java, "Automatic (downloads the right Java)", w).lost_focus() {
                app.cfg.java_path = self.java.trim().to_string();
                save = true;
            }
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            dialogs::field_label(ui, "Extra Java arguments");
            let w = ui.available_width();
            if widgets::input(ui, &mut self.jvm, "", w).lost_focus() {
                app.cfg.jvm_args = self.jvm.trim().to_string();
                save = true;
            }
        });
        if widgets::btn(ui, "Open launcher folder", None, Kind::Normal, Size::Md, true).clicked() {
            let _ = open::that_detached(crate::config::root());
        }
        if save {
            app.save_config();
        }
    }

    fn accounts(&mut self, app: &mut App, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 6.0;
        if app.accounts.is_empty() {
            ui.label(egui::RichText::new("No accounts yet.").color(MUTED));
        }
        let mut remove = None;
        for a in app.accounts.clone() {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::hover());
            boxed(ui.painter(), r, 10.0, CARD, line());
            let hr = Rect::from_min_size(Pos2::new(r.left() + 12.0, r.center().y - 14.0), Vec2::splat(28.0));
            if let Some(t) = crate::covers::head(app, Some(&a)) {
                ui.painter().add(egui::epaint::RectShape::filled(hr, CornerRadius::same(6), egui::Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
            }
            let ms = a.kind == "microsoft";
            let mut bu = ui.new_child(UiBuilder::new().max_rect(r.shrink2(Vec2::new(12.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            if widgets::btn(&mut bu, "Remove", None, Kind::Danger, Size::Sm, true).clicked() {
                remove = Some(a.id.clone());
            }
            let br = bu.min_rect();
            let badge = widgets::badge(ui.painter(), Pos2::new(br.left() - 12.0, r.center().y - 10.0), true, if ms { "Microsoft" } else { "Offline" }, if ms { widgets::Badge::Ms } else { widgets::Badge::Off });
            let nx = hr.right() + 12.0;
            let nm = widgets::ellipsize(ui.painter(), &a.name, &font(14.0, W::Semi), badge.left() - 12.0 - nx);
            ui.painter().text(Pos2::new(nx, r.center().y), Align2::LEFT_CENTER, nm, font(14.0, W::Semi), FG);
        }
        if let Some(id) = remove {
            let mut all = crate::auth::load_accounts();
            all.retain(|a| a.id != id);
            if let Err(e) = crate::auth::save_accounts(&all) {
                app.toast(format!("{e:#}"), true);
            }
            app.refresh();
        }
        ui.add_space(8.0);
        if widgets::btn(ui, "+ Add account", None, Kind::Normal, Size::Md, true).clicked() {
            app.open_modal(dialogs::AddAccount::default());
        }
    }

    fn about(&mut self, app: &mut App, ui: &mut Ui) {
        if self.site.is_none() {
            let slot: TextSlot = Default::default();
            let s2 = slot.clone();
            app.run(async move {
                let v = crate::vex::site_release().await.ok().map(|(v, _)| v).unwrap_or_else(|| "website unreachable".into());
                *s2.lock().unwrap() = Some(v);
                Box::new(|_: &mut App| {}) as Apply
            });
            self.site = Some(slot);
        }
        let site = self.site.as_ref().and_then(|s| s.lock().unwrap().clone()).unwrap_or_else(|| "checking…".into());
        let w = ui.available_width();
        let mut job = egui::text::LayoutJob::default();
        let reg = |c| egui::TextFormat { font_id: font(13.0, W::Regular), color: c, line_height: Some(21.0), ..Default::default() };
        let bold = egui::TextFormat { font_id: font(13.0, W::Bold), color: FG, line_height: Some(21.0), ..Default::default() };
        job.append("VexClient Launcher ", 0.0, reg(FG2));
        job.append(crate::updater::current(), 0.0, bold.clone());
        job.append("\nVexClient mod: ", 0.0, reg(FG2));
        job.append(&site, 0.0, bold);
        job.append(" (downloaded from vexclient.dev)", 0.0, reg(MUTED));
        job.append(&format!("\nData folder: {}", crate::config::root().display()), 0.0, reg(FG2));
        job.wrap.max_width = w - 28.0;
        let g = ui.painter().layout_job(job);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y + 24.0), Sense::hover());
        boxed(ui.painter(), r, 10.0, white(0.04), line());
        ui.painter().galley(r.min + Vec2::new(14.0, 12.0), g, FG2);
        let mut auto = !app.ui_state.manual_updates;
        if widgets::check(ui, &mut auto, "Update automatically").changed() {
            app.ui_state.manual_updates = !auto;
            app.ui_state.save();
        }
        hint(ui, "New versions download in the background and install when the launcher isn't in use (never while a game is running).");
        ui.add_space(10.0);
        // the app's own flag: cleared when the check comes back (this page's copy never was)
        let busy = app.update_checking;
        if widgets::btn(ui, if busy { "Checking…" } else { "Check for updates" }, None, Kind::Normal, Size::Md, !busy).clicked() {
            app.update_checking = true;
            app.update_checked_at = app.now();
            app.run(async move {
                let r = match crate::updater::check().await {
                    Ok(Some(rel)) => crate::updater::download(&rel).await.map(|_| Some(rel)),
                    Ok(None) => Ok(None),
                    Err(e) => Err(e),
                };
                Box::new(move |a: &mut App| {
                    a.update_checking = false;
                    match r {
                        Ok(Some(rel)) => {
                            a.update_ready(rel.clone());
                            a.open_modal(crate::dialogs::UpdateDialog { rel, after: false });
                        }
                        Ok(None) => a.toast("You're on the newest version.", false),
                        Err(e) => a.toast(format!("Couldn't check: {e:#}"), true),
                    }
                }) as Apply
            });
        }
    }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(font(12.0, W::Regular)).color(MUTED));
}

// ---------- import ----------

type Slot = Arc<Mutex<Option<Vec<Found>>>>;

struct Import {
    tab: String,
    list: Option<Vec<Found>>,
    slot: Option<Slot>,
    q: String,
    worlds: bool,
    opened: Option<f64>,
}

fn src_path(src: &str) -> &'static str {
    match src {
        "Modrinth App" => "M12 2 3 7v10l9 5 9-5V7z",
        "CurseForge" => "M4 8h16l-2 5h-5l1 5H9l1-5H6z",
        "Prism Launcher" | "PolyMC" => "M12 2 2 20h20z",
        "OneClient" | "OneLauncher" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
        "ATLauncher" => "M3 12h18M12 3v18",
        "Lunar Client" => "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z",
        _ => "M4 4h16v16H4z",
    }
}

fn loader_nice(l: &str) -> String {
    match l {
        "fabric" => "Fabric",
        "vanilla" => "Vanilla",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "quilt" => "Quilt",
        "legacyfabric" => "Legacy Fabric",
        x => x,
    }
    .to_string()
}

impl Modal for Import {
    fn width(&self) -> f32 {
        600.0
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        if self.tab.is_empty() {
            self.tab = "launchers".into();
            #[cfg(debug_assertions)]
            if let Ok(q) = std::env::var("VEX_DEV_IMPORT_Q") {
                self.q = q;
            }
        }
        if self.list.is_none() && self.slot.is_none() {
            let slot: Slot = Default::default();
            let s2 = slot.clone();
            app.run_blocking(move || {
                *s2.lock().unwrap() = Some(crate::import::scan());
                Box::new(|_: &mut App| {}) as Apply
            });
            self.slot = Some(slot);
        }
        if self.list.is_none() {
            if let Some(v) = self.slot.as_ref().and_then(|s| s.lock().unwrap().take()) {
                self.list = Some(v);
                self.opened = Some(app.now());
            }
        }
        let opened = self.opened.unwrap_or(0.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            ui.painter().rect_filled(ir, CornerRadius::same(8), accent_soft());
            icons::paint(ui.painter(), "import", ir.center(), 17.0, ACCENT);
            dialogs::title(ui, "Import");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_ic(ui, "x", 30.0, 16.0, "Close").clicked() {
                    keep = false;
                }
            });
        });
        if let Some(t) = widgets::ul_tabs(ui, "imp-tabs", &[("launchers", "Other launchers"), ("file", "Modpack file")], &self.tab.clone(), 6.0) {
            self.tab = t;
        }
        ui.vertical(|ui| {
            ui.set_min_height(300.0);
            if self.tab == "file" {
                self.file_tab(app, ui, &mut keep);
            } else {
                self.launchers_tab(app, ui, &mut keep, opened);
            }
        });
        keep
    }
}

impl Import {
    fn file_tab(&mut self, app: &mut App, ui: &mut Ui, keep: &mut bool) {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 190.0), Sense::click());
        let t = hover_t(ui, resp.id, resp.hovered());
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(14), white(0.02 + 0.03 * t));
        let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.5, lerp_color(line2(), ACCENT, t)), 7.0, 5.0));
        let ic = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 50.0), Vec2::splat(46.0));
        p.rect_filled(ic, CornerRadius::same(12), accent_soft());
        icons::paint(p, "import", ic.center(), 20.0, ACCENT);
        p.text(Pos2::new(r.center().x, ic.bottom() + 16.0), Align2::CENTER_TOP, "Choose a modpack file", font(15.0, W::Semi), FG);
        let g = p.layout("Modrinth modpacks (.mrpack). You can also drop the file anywhere on the launcher.".into(), font(12.0, W::Regular), MUTED, w - 80.0);
        p.galley_with_override_text_color(Pos2::new(r.center().x - g.size().x / 2.0, ic.bottom() + 42.0), g, MUTED);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Modrinth modpack", &["mrpack", "zip"]).pick_file() {
                *keep = false;
                app.import_path(path);
            }
        }
        ui.add_space(10.0);
        let mut job = egui::text::LayoutJob::default();
        let f = |c| egui::TextFormat { font_id: font(12.0, W::Regular), color: c, line_height: Some(18.0), ..Default::default() };
        job.append("Exported a pack from the Modrinth App? That's a .mrpack. CurseForge zips list their mods by CurseForge id, which needs CurseForge's API, so install those in the CurseForge app and import them from ", 0.0, f(MUTED));
        job.append("Other launchers", 0.0, egui::TextFormat { underline: Stroke::new(1.0, ACCENT_TEXT), ..f(ACCENT_TEXT) });
        job.append(" instead.", 0.0, f(MUTED));
        job.wrap.max_width = w;
        if ui.add(egui::Label::new(job).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.tab = "launchers".into();
        }
    }

    fn launchers_tab(&mut self, app: &mut App, ui: &mut Ui, keep: &mut bool, opened: f64) {
        const SUPPORTS: &str = "Supports the Modrinth App, CurseForge, Prism Launcher, OneClient, ATLauncher, Lunar Client and the Minecraft Launcher.";
        let list = match &self.list {
            None => return empty(ui, "Looking for other launchers…", ""),
            Some(l) if l.is_empty() => return empty(ui, "No other launchers found.", SUPPORTS),
            Some(l) => l.clone(),
        };
        ui.horizontal(|ui| {
            let w = ui.available_width() - 130.0;
            widgets::search(ui, &mut self.q, &format!("Search {} instances", list.len()), w, 36.0);
            ui.add_space(8.0);
            widgets::check(ui, &mut self.worlds, "Copy worlds");
        });
        let q = self.q.to_lowercase();
        let rows: Vec<&Found> = list.iter().filter(|f| q.is_empty() || format!("{} {} {}", f.name, f.source, f.mc_version).to_lowercase().contains(&q)).collect();
        let mut groups: Vec<&str> = Vec::new();
        for f in &rows {
            if !groups.contains(&f.source.as_str()) {
                groups.push(&f.source);
            }
        }
        let mut go = None;
        let age = (app.now() - opened) as f32;
        egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if rows.is_empty() {
                return empty(ui, "Nothing matches.", "");
            }
            for (gk, g) in groups.iter().enumerate() {
                let n = rows.iter().filter(|f| f.source == *g).count();
                ui.add_space(if gk == 0 { 2.0 } else { 10.0 });
                let w = ui.available_width();
                let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::hover());
                let p = ui.painter();
                icons::paint_markup(p, &format!("src-{g}"), &format!("<path d=\"{}\"/>", src_path(g)), Pos2::new(hr.left() + 8.0, hr.center().y), 13.0, ACCENT);
                let mut job = egui::text::LayoutJob::default();
                job.append(&g.to_uppercase(), 0.0, egui::TextFormat { font_id: font(11.5, W::Semi), color: MUTED, extra_letter_spacing: 0.5, ..Default::default() });
                let gal = p.layout_job(job);
                p.galley(Pos2::new(hr.left() + 22.0, hr.center().y - gal.size().y / 2.0), gal, MUTED);
                p.text(Pos2::new(hr.right() - 2.0, hr.center().y), Align2::RIGHT_CENTER, n.to_string(), font(11.5, W::Medium), MUTED);
                for (i, f) in rows.iter().filter(|f| f.source == *g).enumerate() {
                    let a = ease_out((age - i as f32 * 0.025) / 0.3);
                    let (r0, resp) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::hover());
                    let r = r0.translate(Vec2::new(0.0, (1.0 - a) * 6.0));
                    let t = hover_t(ui, resp.id, resp.hovered());
                    let al = a * if f.supported { 1.0 } else { 0.55 };
                    ui.painter().rect(r, CornerRadius::same(10), white(0.025 + 0.025 * t).gamma_multiply(al), Stroke::new(1.0, lerp_color(line(), line2(), t).gamma_multiply(al)), StrokeKind::Inside);
                    let mut right = r.right() - 10.0;
                    if f.supported {
                        let br = Rect::from_min_max(Pos2::new(right - 70.0, r.center().y - 15.0), Pos2::new(right, r.center().y + 15.0));
                        let bresp = ui.interact(br, ui.id().with(("imp", &f.key)), Sense::click());
                        widgets::paint_btn(ui, br, &bresp, "Import", None, Kind::Primary, font(12.0, W::Semi), 8.0, 13.0, true);
                        if bresp.clicked() {
                            go = Some((*f).clone());
                        }
                        right = br.left() - 12.0;
                    } else {
                        let why = f.reason.split(';').next().unwrap_or("").trim().to_string();
                        let g = ui.painter().layout(why, font(11.5, W::Regular), MUTED, 170.0);
                        let gw = g.size().x;
                        ui.painter().galley_with_override_text_color(Pos2::new(right - gw, r.center().y - g.size().y / 2.0), g, MUTED.gamma_multiply(al));
                        ui.interact(Rect::from_min_max(Pos2::new(right - gw, r.top()), Pos2::new(right, r.bottom())), ui.id().with(("why", &f.key)), Sense::hover()).on_hover_text(&f.reason);
                        right -= gw + 12.0;
                    }
                    let tx = r.left() + 12.0;
                    let p = ui.painter();
                    let nm = widgets::ellipsize(p, &f.name, &font(13.5, W::Semi), right - tx);
                    p.text(Pos2::new(tx, r.center().y - 1.0), Align2::LEFT_BOTTOM, nm, font(13.5, W::Semi), FG.gamma_multiply(al));
                    let mut meta = format!("{} · {}", if f.mc_version.is_empty() { "?" } else { &f.mc_version }, loader_nice(&f.loader));
                    if f.mods > 0 {
                        meta += &format!(" · {} mod{}", f.mods, if f.mods == 1 { "" } else { "s" });
                    }
                    if f.worlds > 0 {
                        meta += &format!(" · {} world{}", f.worlds, if f.worlds == 1 { "" } else { "s" });
                    }
                    p.text(Pos2::new(tx, r.center().y + 1.0), Align2::LEFT_TOP, meta, font(12.0, W::Regular), MUTED.gamma_multiply(al));
                }
            }
            if age < 1.0 {
                ui.ctx().request_repaint();
            }
        });
        if let Some(f) = go {
            *keep = false;
            let worlds = self.worlds;
            app.import_run(format!("Importing {}", f.name), async move { crate::import::import(&f.key, &f.name, worlds).await });
        }
    }
}

fn empty(ui: &mut Ui, title: &str, sub: &str) {
    ui.add_space(70.0);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(title).font(font(14.0, W::Regular)).color(FG2));
        if !sub.is_empty() {
            ui.label(egui::RichText::new(sub).font(font(12.0, W::Regular)).color(MUTED));
        }
    });
}

#[cfg(test)]
mod drop_tests {
    use std::io::Write;

    fn zip_with(dir: &std::path::Path, name: &str, entries: &[&str]) -> std::path::PathBuf {
        let p = dir.join(name);
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for e in entries {
            z.start_file(*e, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"{}").unwrap();
        }
        z.finish().unwrap();
        p
    }

    #[test]
    fn sorts_and_places_dropped_files() {
        let d = std::env::temp_dir().join(format!("vexdroptest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("USERPROFILE", d.join("home"));
        std::env::set_var("HOME", d.join("home"));
        let jar = zip_with(&d, "sodium-0.6.jar", &["fabric.mod.json"]);
        let rp = zip_with(&d, "Faithful.zip", &["pack.mcmeta", "assets/minecraft/x.png"]);
        let sh = zip_with(&d, "Complementary.zip", &["shaders/final.fsh"]);
        let dp = zip_with(&d, "Terralith.zip", &["pack.mcmeta", "data/t/worldgen/x.json"]);
        let w1 = zip_with(&d, "Skyblock.zip", &["Skyblock/level.dat", "Skyblock/region/r.0.0.mca"]);
        let w2 = zip_with(&d, "flat.zip", &["level.dat", "region/r.0.0.mca"]);
        let mp = zip_with(&d, "pack.zip", &["modrinth.index.json"]);
        let mr = zip_with(&d, "pack.mrpack", &["modrinth.index.json"]);
        let junk = zip_with(&d, "photos.zip", &["a.jpg", "deep/x/level.dat"]);
        let txt = d.join("notes.txt");
        std::fs::write(&txt, "hi").unwrap();
        let rpdir = d.join("MyPack");
        std::fs::create_dir_all(rpdir.join("assets")).unwrap();
        std::fs::write(rpdir.join("pack.mcmeta"), "{}").unwrap();
        let wdir = d.join("Old World");
        std::fs::create_dir_all(wdir.join("region")).unwrap();
        std::fs::write(wdir.join("level.dat"), "x").unwrap();
        std::fs::write(wdir.join("region/r.0.0.mca"), "x").unwrap();
        let k = |p: &std::path::Path| super::drop_kind(p);
        assert_eq!(k(&jar), Some("mod"));
        assert_eq!(k(&rp), Some("resourcepack"));
        assert_eq!(k(&sh), Some("shader"));
        assert_eq!(k(&dp), Some("datapack"));
        assert_eq!(k(&w1), Some("world"));
        assert_eq!(k(&w2), Some("world"));
        assert_eq!(k(&mp), Some("modpack"));
        assert_eq!(k(&mr), Some("modpack"));
        assert_eq!(k(&junk), None);
        assert_eq!(k(&txt), None);
        assert_eq!(k(&rpdir), Some("resourcepack"));
        assert_eq!(k(&wdir), Some("world"));

        let inst = crate::instances::Instance { id: "droptest".into(), ..Default::default() };
        let g = inst.game_dir();
        for (p, kind) in [(&jar, "mod"), (&rp, "resourcepack"), (&sh, "shader"), (&rpdir, "resourcepack"), (&w1, "world"), (&dp, "datapack:Skyblock"), (&w2, "world"), (&wdir, "world"), (&w1, "world")] {
            let n = super::place(&inst, p, kind).unwrap();
            println!("{kind:<20} -> {n}");
        }
        assert!(g.join("mods/sodium-0.6.jar").is_file());
        assert!(g.join("resourcepacks/Faithful.zip").is_file());
        assert!(g.join("resourcepacks/MyPack/pack.mcmeta").is_file());
        assert!(g.join("shaderpacks/Complementary.zip").is_file());
        assert!(g.join("saves/Skyblock/level.dat").is_file() && g.join("saves/Skyblock/region/r.0.0.mca").is_file());
        assert!(g.join("saves/Skyblock/datapacks/Terralith.zip").is_file());
        assert!(g.join("saves/flat/level.dat").is_file());
        assert!(g.join("saves/Old World/region/r.0.0.mca").is_file());
        assert!(g.join("saves/Skyblock (2)/level.dat").is_file(), "a second copy gets its own folder");
        let _ = std::fs::remove_dir_all(&d);
    }
}
