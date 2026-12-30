//! Browse: Modrinth search for mods, textures, shaders, data packs and modpacks, with the install
//! dialogs (instance picker, world picker, "Install into…").

use crate::app::{Apply, App, Modal, Page, UiState};
use crate::covers::{self, ago, fmt_num};
use crate::dialogs;
use crate::icons;
use crate::instances::Instance;
use crate::theme::*;
use crate::widgets::{self, hover_t, Kind, Size};
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};
use futures::StreamExt;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

const PER: u32 = 24;

pub struct BrowseState {
    pub provider: String,
    pub kind: String,
    /// None: not chosen yet (use the selected instance). Some(""): choose when installing.
    pub target: Option<String>,
    pub from: Option<String>,
    pub world: Option<String>,
    offset: u32,
    total: u64,
    cats: BTreeSet<String>,
    view: String,
    q: String,
    q_changed: Option<f64>,
    sort: String,
    hits: Vec<Value>,
    installed: HashSet<String>,
    /// (instance|kind, when) the installed list was last read from the instance's files.
    installed_for: (String, f64),
    installing: HashSet<String>,
    cat_cache: HashMap<String, Vec<Value>>,
    cats_loading: HashSet<String>,
    searching: bool,
    error: String,
    seq: u64,
    need: bool,
    seen_open: f64,
    shown_at: f64,
}

impl BrowseState {
    pub fn new(s: &UiState) -> Self {
        BrowseState {
            provider: "modrinth".into(),
            kind: "mod".into(),
            target: None,
            from: None,
            world: None,
            offset: 0,
            total: 0,
            cats: BTreeSet::new(),
            view: if s.browse_view == "list" { "list".into() } else { "grid".into() },
            q: String::new(),
            q_changed: None,
            sort: "relevance".into(),
            hits: Vec::new(),
            installed: HashSet::new(),
            installed_for: (String::new(), -100.0),
            installing: HashSet::new(),
            cat_cache: HashMap::new(),
            cats_loading: HashSet::new(),
            searching: false,
            error: String::new(),
            seq: 0,
            need: true,
            seen_open: -1.0,
            shown_at: 0.0,
        }
    }
    /// Start over from page 1 on the next frame.
    pub fn reset(&mut self) {
        self.cats.clear();
        self.offset = 0;
        self.need = true;
    }
}

fn kind_title(k: &str) -> &'static str {
    match k {
        "mod" => "Mods",
        "resourcepack" => "Textures",
        "shader" => "Shaders",
        "datapack" => "Data packs",
        _ => "Modpacks",
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn installed_key(provider: &str, instance: &str, project: &str) -> String {
    format!("{provider}:{instance}/{project}")
}

fn curseforge_filename_key(filename: &str) -> String {
    filename.strip_suffix(".disabled").unwrap_or(filename).to_ascii_lowercase()
}

fn has_curseforge_file(installed: &HashSet<String>, candidate: &str) -> bool {
    !candidate.is_empty() && installed.contains(&curseforge_filename_key(candidate))
}

fn is_curseforge_project_id(project: &str) -> bool {
    !project.is_empty() && project.bytes().all(|byte| byte.is_ascii_digit())
}

impl App {
    fn target_inst(&self) -> Option<Instance> {
        self.browse.target.as_deref().and_then(|t| self.instance(t)).cloned()
    }

    fn new_search(&mut self) {
        self.browse.offset = 0;
        self.browse.need = true;
        if self.browse.provider == "modrinth" {
            self.refresh_installed();
        }
    }

    /// Marks what the target instance already has (read from its files, so it survives restarts).
    fn refresh_installed(&mut self) {
        let Some(inst) = self.browse.target.as_ref().and_then(|t| self.instance(t)).cloned() else { return };
        let kind = self.browse.kind.clone();
        if !matches!(kind.as_str(), "mod" | "resourcepack" | "shader") {
            return;
        }
        let key = format!("modrinth|{}|{kind}", inst.id);
        if self.browse.installed_for.0 == key && self.now() - self.browse.installed_for.1 < 15.0 {
            return;
        }
        self.browse.installed_for = (key, self.now());
        self.run(async move {
            let metas = crate::modmeta::lookup(&inst, &kind).await;
            Box::new(move |a: &mut App| {
                for m in metas.values().filter(|m| !m.project_id.is_empty()) {
                    a.browse.installed.insert(installed_key("modrinth", &inst.id, &m.project_id));
                }
            }) as Apply
        });
    }

    /// Matches CurseForge projects against the filenames already in the selected instance.
    fn refresh_curseforge_installed(&mut self) {
        if self.browse.kind != "mod" || self.browse.need || self.browse.searching || self.browse.hits.is_empty() {
            return;
        }
        let Some(inst) = self.browse.target.as_ref().and_then(|id| self.instance(id)).cloned() else { return };
        let projects: Vec<String> = self
            .browse
            .hits
            .iter()
            .map(|hit| s(hit, "project_id").to_string())
            .filter(|id| is_curseforge_project_id(id))
            .collect();
        if projects.is_empty() {
            return;
        }
        let key = format!("curseforge|{}|mod|{}", inst.id, projects.join(","));
        if self.browse.installed_for.0 == key && self.now() - self.browse.installed_for.1 < 15.0 {
            return;
        }
        self.browse.installed_for = (key.clone(), self.now());
        let seq = self.browse.seq;
        let folder = crate::instances::content_dir(&inst, "mod");
        self.run(async move {
            let local_files = std::fs::read_dir(&folder)
                .map_err(|error| format!("couldn't read the instance's mods folder: {error}"))
                .map(|entries| {
                    entries
                        .flatten()
                        .filter(|entry| entry.path().is_file())
                        .map(|entry| curseforge_filename_key(&entry.file_name().to_string_lossy()))
                        .collect::<HashSet<_>>()
                });
            let (local_files, mut errors) = match local_files {
                Ok(files) => (files, Vec::new()),
                Err(error) => (HashSet::new(), vec![error]),
            };
            let checks = futures::stream::iter(projects.into_iter().map(|project| {
                let inst = inst.clone();
                let local_files = local_files.clone();
                async move {
                    let result = crate::curseforge::files(&project, "mod", &inst.mc_version, &inst.loader)
                        .await
                        .map(|files| {
                            files.iter().any(|file| {
                                file["fileName"].as_str().is_some_and(|name| has_curseforge_file(&local_files, name))
                            })
                        })
                        .map_err(|error| format!("{project}: {error:#}"));
                    (project, result)
                }
            }))
            .buffer_unordered(6)
            .collect::<Vec<_>>()
            .await;
            let mut installed = Vec::new();
            for (project, result) in checks {
                match result {
                    Ok(true) => installed.push(installed_key("curseforge", &inst.id, &project)),
                    Ok(false) => {}
                    Err(error) => errors.push(error),
                }
            }
            Box::new(move |a: &mut App| {
                if a.browse.provider != "curseforge"
                    || a.browse.kind != "mod"
                    || a.browse.target.as_deref() != Some(&inst.id)
                    || a.browse.seq != seq
                    || a.browse.need
                    || a.browse.installed_for.0 != key
                {
                    return;
                }
                a.browse.installed.extend(installed);
                if let Some(error) = errors.first() {
                    a.toast(format!("Couldn't check CurseForge installs: {error}"), true);
                }
            }) as Apply
        });
    }

    fn run_search(&mut self) {
        self.browse.need = false;
        self.browse.seq += 1;
        let seq = self.browse.seq;
        self.browse.error.clear();
        let provider = self.browse.provider.clone();
        let kind = self.browse.kind.clone();
        let t = if kind == "modpack" { None } else { self.target_inst() };
        if let Some(t) = &t {
            if kind == "mod" && crate::loaders::modrinth_loaders(&t.loader).is_empty() {
                self.browse.hits.clear();
                self.browse.total = 0;
                self.browse.searching = false;
                self.browse.error = format!("{} is a vanilla instance, so it can't run mods. Pick a modded instance above.", t.name);
                return;
            }
        }
        self.browse.searching = true;
        let loader = if kind == "mod" {
            t.as_ref().map(|t| t.loader.clone()).unwrap_or_else(|| if provider == "curseforge" { String::new() } else { "fabric".into() })
        } else {
            String::new()
        };
        let mc = t.map(|t| t.mc_version).unwrap_or_default();
        let (q, cats, offset, sort) = (self.browse.q.clone(), self.browse.cats.iter().cloned().collect::<Vec<_>>(), self.browse.offset, self.browse.sort.clone());
        self.run(async move {
            let r = if provider == "curseforge" {
                crate::curseforge::search(&q, &kind, &mc, &loader, offset, &sort).await
            } else {
                crate::modrinth::search(&q, &kind, &mc, &loader, &cats, offset, &sort).await
            };
            Box::new(move |a: &mut App| {
                if a.browse.seq != seq {
                    return;
                }
                a.browse.searching = false;
                a.browse.shown_at = a.now();
                match r {
                    Ok(v) => {
                        a.browse.hits = v["hits"].as_array().cloned().unwrap_or_default();
                        a.browse.total = v["total_hits"].as_u64().unwrap_or(0);
                    }
                    Err(e) => {
                        a.browse.hits.clear();
                        a.browse.total = 0;
                        let source = if provider == "curseforge" { "CurseForge" } else { "Modrinth" };
                        a.browse.error = format!("Couldn't reach {source}: {e:#}");
                    }
                }
            }) as Apply
        });
    }

    fn set_target(&mut self, id: String) {
        self.browse.target = Some(id);
        self.browse.installed.clear();
        self.browse.installed_for.0.clear();
        self.new_search();
    }

    pub fn browse_page(&mut self, ui: &mut Ui) {
        match self.browse.provider.as_str() {
            "modrinth" => self.refresh_installed(),
            "curseforge" => self.refresh_curseforge_installed(),
            _ => {}
        }
        if self.browse.seen_open != self.page_changed {
            self.browse.seen_open = self.page_changed;
            self.browse.installed_for.0.clear();
            let valid = match &self.browse.target {
                None => false,
                Some(t) if t.is_empty() => true,
                Some(t) => self.instance(t).is_some(),
            };
            if !valid {
                self.browse.target = Some(self.selected_instance().map(|i| i.id.clone()).unwrap_or_default());
            }
            self.browse.need = true;
        }
        if let Some(t) = self.browse.q_changed {
            if self.now() - t > 0.3 {
                self.browse.q_changed = None;
                self.new_search();
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        if self.browse.need {
            self.run_search();
        }
        let kind = self.browse.kind.clone();
        if self.browse.provider == "modrinth" && !self.browse.cat_cache.contains_key(&kind) && !self.browse.cats_loading.contains(&kind) {
            self.browse.cats_loading.insert(kind.clone());
            let k = kind.clone();
            self.run(async move {
                let r = crate::modrinth::categories(&k).await.unwrap_or_default();
                Box::new(move |a: &mut App| {
                    a.browse.cats_loading.remove(&k);
                    a.browse.cat_cache.insert(k, r);
                }) as Apply
            });
        }

        let area = ui.max_rect();
        let inner = Rect::from_min_max(area.min + Vec2::new(34.0, 16.0), area.max - Vec2::new(34.0, 0.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.y = 0.0;
        let from_inst = self.browse.from.as_ref().filter(|f| self.instance(f).is_some()).cloned();
        if crate::instance::back_link(ui, if from_inst.is_some() { "Back to Instance" } else { "Back to Home" }).clicked() {
            match from_inst {
                Some(id) => {
                    let tab = if kind.starts_with("datapack") { "datapacks".to_string() } else { kind.clone() };
                    self.open_instance(&id, &tab, Page::Library);
                }
                None => self.go(Page::Home),
            }
            return;
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(egui::RichText::new(format!("Browse {}", kind_title(&kind))).font(font(32.0, W::Black)).color(FG));
                if kind != "modpack" {
                    let label = match self.target_inst() {
                        Some(t) => format!("{} · {}", covers::title(&t), t.name),
                        None => "Choose when installing".into(),
                    };
                    if target_btn(ui, &label).clicked() {
                        let cur = self.browse.target.clone().unwrap_or_default();
                        self.open_modal(PickInstance::new(cur, true, Box::new(|a: &mut App, id: String| a.set_target(id))));
                    }
                }
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if let Some(provider) = provider_seg(ui, &self.browse.provider) {
                self.browse.provider = provider;
                self.browse.cats.clear();
                if self.browse.provider == "curseforge" && !matches!(self.browse.kind.as_str(), "mod" | "modpack") {
                    self.browse.kind = "mod".into();
                }
                self.new_search();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = widgets::search(ui, &mut self.browse.q, "Search for content", 300.0, 44.0);
                if r.changed() {
                    self.browse.q_changed = Some(self.now());
                }
            });
        });
        ui.add_space(10.0);
        let kinds = if self.browse.provider == "curseforge" {
            vec![("mod", "Mods"), ("modpack", "Modpacks")]
        } else {
            vec![("mod", "Mods"), ("resourcepack", "Textures"), ("shader", "Shaders"), ("datapack", "Data packs"), ("modpack", "Modpacks")]
        };
        if let Some(k) = widgets::ul_tabs(ui, "kind-seg", &kinds, &kind, 8.0) {
            self.browse.kind = k;
            self.browse.cats.clear();
            self.new_search();
        }
        let y = ui.cursor().min.y;
        ui.painter().hline(inner.x_range(), y - 1.0, Stroke::new(1.0, line()));
        ui.add_space(16.0);
        let body = Rect::from_min_max(ui.cursor().min, inner.max);
        let main = if self.browse.provider == "curseforge" {
            body
        } else {
            let cats_r = Rect::from_min_max(body.min, Pos2::new(body.left() + 170.0, body.bottom() - 20.0));
            let mut cu = ui.new_child(UiBuilder::new().max_rect(cats_r).layout(egui::Layout::top_down(egui::Align::Min)));
            egui::ScrollArea::vertical().id_salt("cats").auto_shrink([false, false]).show(&mut cu, |ui| self.cats_column(ui));
            Rect::from_min_max(Pos2::new(cats_r.right() + 20.0, body.top()), body.max)
        };
        let mut mu = ui.new_child(UiBuilder::new().max_rect(main).layout(egui::Layout::top_down(egui::Align::Min)));
        mu.horizontal(|ui| {
            let pages = ((self.browse.total as f64) / PER as f64).ceil().max(1.0);
            let cur = (self.browse.offset / PER) as f64 + 1.0;
            let info = if self.browse.total > 0 { format!("{} results · page {cur} of {}", fmt_num(self.browse.total as f64), fmt_num(pages)) } else { String::new() };
            ui.label(egui::RichText::new(info).font(font(12.0, W::Regular)).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(v) = widgets::seg_icons(ui, "br-view", &[("list", "rows", "List"), ("grid", "grid4", "Grid")], &self.browse.view.clone()) {
                    self.browse.view = v.clone();
                    self.ui_state.browse_view = v;
                    self.ui_state.save();
                }
                let opts: Vec<(String, String)> = [("relevance", "Relevance"), ("downloads", "Downloads"), ("follows", "Follows"), ("newest", "Newest"), ("updated", "Updated")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                if widgets::dropdown(ui, "br-sort", &mut self.browse.sort, &opts, 150.0) {
                    self.new_search();
                }
            });
        });
        mu.add_space(12.0);
        egui::ScrollArea::vertical().id_salt(("results", self.browse.seq)).auto_shrink([false, false]).show(&mut mu, |ui| {
            if self.browse.searching && self.browse.hits.is_empty() {
                crate::instance::empty(ui, "Searching…");
            } else if !self.browse.error.is_empty() {
                let e = self.browse.error.clone();
                crate::instance::empty(ui, &e);
            } else if self.browse.hits.is_empty() {
                crate::instance::empty(ui, "Nothing found.");
            } else {
                self.results(ui);
                self.pager(ui);
            }
            ui.add_space(30.0);
        });
    }

    fn cats_column(&mut self, ui: &mut Ui) {
        let kind = self.browse.kind.clone();
        let Some(list) = self.browse.cat_cache.get(&kind).cloned() else {
            cat_head(ui, "Categories", true);
            ui.label(egui::RichText::new("Loading…").font(font(12.0, W::Regular)).color(MUTED));
            return;
        };
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for c in &list {
            let h = s(c, "header").to_string();
            let n = s(c, "name").to_string();
            match groups.iter_mut().find(|(g, _)| *g == h) {
                Some((_, v)) => v.push(n),
                None => groups.push((h, vec![n])),
            }
        }
        let mut changed = false;
        for (k, (h, mut names)) in groups.into_iter().enumerate() {
            cat_head(ui, &h, k == 0);
            names.sort();
            for n in names {
                let on = self.browse.cats.contains(&n);
                let mut label = n.clone();
                if let Some(f) = label.get_mut(0..1) {
                    f.make_ascii_uppercase();
                }
                let w = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
                let t = hover_t(ui, resp.id, resp.hovered());
                let p = ui.painter();
                if on {
                    p.rect_filled(r, CornerRadius::same(7), accent_soft());
                } else if t > 0.0 {
                    p.rect_filled(r, CornerRadius::same(7), white(0.05 * t));
                }
                p.text(Pos2::new(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, label, font(13.0, W::Regular), if on { egui::Color32::WHITE } else { lerp_color(FG2, FG, t) });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    if on {
                        self.browse.cats.remove(&n);
                    } else {
                        self.browse.cats.insert(n);
                    }
                    changed = true;
                }
            }
        }
        if !self.browse.cats.is_empty() {
            ui.add_space(6.0);
            let r = ui.add(egui::Label::new(egui::RichText::new("Clear filters").font(font(12.0, W::Regular)).color(rgb(0x8e, 0xa2, 0xff))).sense(Sense::click()));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.browse.cats.clear();
                changed = true;
            }
        }
        if changed {
            self.new_search();
        }
    }

    fn results(&mut self, ui: &mut Ui) {
        let hits = self.browse.hits.clone();
        let list = self.browse.view == "list";
        let w = ui.available_width();
        let (cols, cw, ch, gap) = if list {
            (1usize, w, 78.0, 8.0)
        } else {
            let cols = ((w + 14.0) / (210.0 + 14.0)).floor().max(1.0) as usize;
            (cols, (w - 14.0 * (cols as f32 - 1.0)) / cols as f32, 236.0, 14.0)
        };
        let rows = hits.len().div_ceil(cols);
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + gap) - gap), Sense::hover());
        let age = (self.now() - self.browse.shown_at) as f32;
        for (n, h) in hits.iter().enumerate() {
            let a = ease_out((age - n as f32 * 0.025) / 0.35);
            let r = Rect::from_min_size(Pos2::new(grid.left() + (n % cols) as f32 * (cw + gap), grid.top() + (n / cols) as f32 * (ch + gap) + (1.0 - a) * 8.0), Vec2::new(cw, ch));
            if !ui.is_rect_visible(r) {
                continue;
            }
            self.project_card(ui, r, h, list, a);
        }
        if age < 1.2 {
            ui.ctx().request_repaint();
        }
    }

    fn project_card(&mut self, ui: &mut Ui, r: Rect, h: &Value, list: bool, alpha: f32) {
        let pid = s(h, "project_id").to_string();
        let curseforge = self.browse.provider == "curseforge";
        let resp = ui.interact(r, Id::new(("pc", &pid)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let t = hover_t(ui, resp.id, resp.hovered());
        let p = ui.painter().clone();
        let fade = |c: egui::Color32| c.gamma_multiply(alpha);
        p.rect(r, CornerRadius::same(11), fade(lerp_color(CARD, CARD_H, t)), Stroke::new(1.0, fade(lerp_color(line(), line2(), t))), StrokeKind::Inside);
        let icon_url = s(h, "icon_url").to_string();
        let gal = s(h, "featured_gallery").to_string();
        let icon_tex = if icon_url.is_empty() { self.img.get(&self.br, "asset:logo.png") } else { self.img.get(&self.br, &icon_url) };
        let provider = if curseforge { "curseforge" } else { "modrinth" };
        let installed = self.browse.target.as_ref().map(|t| self.browse.installed.contains(&installed_key(provider, t, &pid))).unwrap_or(false);
        let busy = self.browse.installing.contains(&pid);
        let label = if busy { "Installing…" } else if installed { "Installed" } else if self.browse.kind == "modpack" { "Create instance" } else { "Install" };
        let bg = p.layout_no_wrap(label.to_string(), font(12.0, W::Semi), FG);
        let bw = bg.size().x + 24.0 + if busy || installed { 0.0 } else { 19.0 };
        let (ic_r, text_x, text_top, text_w, btn_r);
        if list {
            ic_r = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 28.0), Vec2::splat(56.0));
            text_x = ic_r.right() + 12.0;
            btn_r = Rect::from_min_size(Pos2::new(r.right() - 14.0 - bw, r.center().y - 13.0), Vec2::new(bw, 26.0));
            text_w = btn_r.left() - 14.0 - text_x;
            text_top = r.center().y - 26.0;
        } else {
            let bn = Rect::from_min_size(r.min, Vec2::new(r.width(), 82.0));
            let bp = p.with_clip_rect(bn.shrink(1.0).intersect(p.clip_rect()));
            bp.rect_filled(bn, CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 }, fade(rgb(0x1d, 0x24, 0x30)));
            if !gal.is_empty() {
                if let Some(tex) = self.img.get(&self.br, &gal) {
                    let uv = cover_uv(tex.size_vec2(), bn);
                    bp.add(egui::epaint::RectShape::filled(bn.shrink(1.0), CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, fade(egui::Color32::WHITE)).with_texture(tex.id(), uv));
                }
            } else if !icon_url.is_empty() {
                if let Some(tex) = self.img.get_blurred(&self.br, &icon_url) {
                    let big = bn.expand(30.0);
                    let uv = cover_uv(tex.size_vec2(), big);
                    bp.add(egui::epaint::RectShape::filled(big, CornerRadius::ZERO, fade(white(0.7))).with_texture(tex.id(), uv));
                }
            }
            ic_r = Rect::from_min_size(Pos2::new(r.left() + 14.0, bn.bottom() - 34.0), Vec2::splat(46.0));
            p.rect_filled(ic_r.expand(2.0), CornerRadius::same(11), fade(lerp_color(CARD, CARD_H, t)));
            text_x = r.left() + 14.0;
            text_w = r.width() - 28.0;
            text_top = ic_r.bottom() + 8.0;
            btn_r = Rect::from_min_size(Pos2::new(r.left() + 14.0, r.bottom() - 14.0 - 26.0), Vec2::new(bw, 26.0));
        }
        p.rect_filled(ic_r, CornerRadius::same(9), fade(rgb(0x1d, 0x24, 0x30)));
        if let Some(tex) = icon_tex {
            p.add(egui::epaint::RectShape::filled(ic_r, CornerRadius::same(9), fade(egui::Color32::WHITE)).with_texture(tex.id(), cover_uv(tex.size_vec2(), ic_r)));
        }
        let title = widgets::ellipsize(&p, s(h, "title"), &font(15.0, W::Semi), text_w);
        p.text(Pos2::new(text_x, text_top), Align2::LEFT_TOP, title, font(15.0, W::Semi), fade(FG));
        let by = format!("by {} · {} downloads", s(h, "author"), fmt_num(h["downloads"].as_f64().unwrap_or(0.0)));
        let by = widgets::ellipsize(&p, &by, &font(11.0, W::Regular), text_w - 16.0);
        let byr = p.text(Pos2::new(text_x, text_top + 21.0), Align2::LEFT_TOP, by, font(11.0, W::Regular), fade(MUTED));
        if curseforge {
            p.text(Pos2::new(byr.right() + 9.0, byr.center().y), Align2::LEFT_CENTER, "CF", font(10.0, W::Semi), fade(rgb(0xff, 0x91, 0x2d)));
        } else {
            icons::paint(&p, "modrinth", Pos2::new(byr.right() + 9.0, byr.center().y), 11.0, fade(rgb(0x1b, 0xd9, 0x6a)));
        }
        widgets::wrapped(&p, Pos2::new(text_x, text_top + if list { 38.0 } else { 42.0 }), s(h, "description"), font(12.0, W::Regular), fade(FG2), text_w, if list { 1 } else { 2 });
        let bresp = ui.interact(btn_r, Id::new(("pci", &pid)), Sense::click());
        let bt = hover_t(ui, bresp.id, bresp.hovered());
        if installed {
            p.rect_stroke(btn_r, CornerRadius::same(7), Stroke::new(1.0, fade(line2())), StrokeKind::Inside);
        } else {
            p.rect_filled(btn_r, CornerRadius::same(7), fade(lerp_color(ACCENT, ACCENT_H, bt)).gamma_multiply(if busy { 0.7 } else { 1.0 }));
        }
        let fg = if installed { FG2 } else { ON_ACCENT };
        if !busy {
            icons::paint(&p, if installed { "check" } else { "dl" }, Pos2::new(btn_r.left() + 12.0 + 6.5, btn_r.center().y), 13.0, fade(fg));
        }
        p.galley_with_override_text_color(Pos2::new(btn_r.left() + 12.0 + if busy || installed { 0.0 } else { 19.0 }, btn_r.center().y - bg.size().y / 2.0), bg, fade(fg));
        if bresp.clicked() {
            if !installed && !busy {
                self.install_hit(h.clone());
            }
        } else if resp.clicked() {
            if curseforge {
                if self.browse.kind == "modpack" {
                    self.install_hit(h.clone());
                } else {
                    self.open_curseforge_hit(h);
                }
            } else {
                let _ = open::that_detached(format!("https://modrinth.com/{}/{}", s(h, "project_type"), s(h, "slug")));
            }
        }
    }

    fn open_curseforge_hit(&mut self, hit: &Value) {
        let url = s(hit, "website_url");
        if !url.starts_with("https://www.curseforge.com/minecraft/") {
            return self.toast("CurseForge returned an invalid project link", true);
        }
        if let Err(e) = open::that_detached(url) {
            self.toast(format!("Couldn't open the CurseForge project: {e}"), true);
        }
    }

    fn pager(&mut self, ui: &mut Ui) {
        let pages = ((self.browse.total as f64) / PER as f64).ceil().max(1.0) as u32;
        let cur = self.browse.offset / PER + 1;
        if pages <= 1 {
            return;
        }
        let mut nums: Vec<u32> = [1, cur.saturating_sub(1), cur, cur + 1, pages].into_iter().filter(|n| *n >= 1 && *n <= pages).collect();
        nums.sort();
        nums.dedup();
        enum B {
            Ic(&'static str, u32, bool),
            N(u32),
            Gap,
        }
        let mut items = vec![B::Ic("first", 1, cur > 1), B::Ic("left", cur.saturating_sub(1).max(1), cur > 1)];
        for (k, n) in nums.iter().enumerate() {
            if k > 0 && n - nums[k - 1] > 1 {
                items.push(B::Gap);
            }
            items.push(B::N(*n));
        }
        items.push(B::Ic("right", (cur + 1).min(pages), cur < pages));
        items.push(B::Ic("last", pages, cur < pages));
        let p = ui.painter().clone();
        let widths: Vec<f32> = items
            .iter()
            .map(|b| match b {
                B::Gap => 14.0,
                B::N(n) => p.layout_no_wrap(n.to_string(), font(13.0, W::Semi), FG).size().x.max(18.0) + 16.0,
                _ => 34.0,
            })
            .collect();
        let total = widths.iter().sum::<f32>() + 6.0 * (items.len() as f32 - 1.0);
        ui.add_space(20.0);
        let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let mut x = row.center().x - total / 2.0;
        let mut go = None;
        for (k, b) in items.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::new(widths[k], 34.0));
            x += widths[k] + 6.0;
            let (target, enabled, is_cur) = match b {
                B::Gap => {
                    p.text(r.center(), Align2::CENTER_CENTER, "…", font(13.0, W::Regular), MUTED);
                    continue;
                }
                B::N(n) => (*n, true, *n == cur),
                B::Ic(_, n, e) => (*n, *e, false),
            };
            let resp = ui.interact(r, Id::new(("pg", k)), if enabled { Sense::click() } else { Sense::hover() });
            let t = hover_t(ui, resp.id, resp.hovered() && enabled);
            let a = if enabled { 1.0 } else { 0.35 };
            p.rect(r, CornerRadius::same(8), if is_cur { accent_soft() } else { white(0.03 + 0.05 * t) }, Stroke::new(1.0, if is_cur { ACCENT } else { line2() }.gamma_multiply(a)), StrokeKind::Inside);
            let col = (if is_cur { egui::Color32::WHITE } else { FG2 }).gamma_multiply(a);
            match b {
                B::N(n) => {
                    p.text(r.center(), Align2::CENTER_CENTER, n.to_string(), font(13.0, W::Semi), col);
                }
                B::Ic(ic, ..) => icons::paint(&p, ic, r.center(), 15.0, col),
                B::Gap => {}
            }
            if resp.clicked() && enabled && !is_cur {
                go = Some(target);
            }
        }
        if let Some(n) = go {
            self.browse.offset = (n - 1) * PER;
            self.browse.need = true;
        }
    }

    fn install_hit(&mut self, h: Value) {
        if self.browse.kind == "modpack" {
            if s(&h, "provider") == "curseforge" {
                return self.install_curseforge_modpack(h);
            }
            return self.install_modpack(h);
        }
        let Some(t) = self.target_inst() else {
            return self.open_modal(InstallInto::new(h, self.browse.kind.clone()));
        };
        let kind = self.browse.kind.clone();
        if kind == "datapack" {
            let world = self.browse.world.clone();
            let id = t.id.clone();
            return self.pick_world(
                &t,
                world,
                Box::new(move |a: &mut App, w: Option<String>| {
                    if let Some(w) = w {
                        a.install_into(&id, h, format!("datapack:{w}"));
                    }
                }),
            );
        }
        self.install_into(&t.id, h, kind);
    }

    /// Installs a project into an instance.
    pub fn install_into(&mut self, id: &str, h: Value, kind: String) {
        let Some(inst) = self.instance(id).cloned() else { return };
        let pid = s(&h, "project_id").to_string();
        let title = s(&h, "title").to_string();
        let provider = if s(&h, "provider") == "curseforge" { "curseforge" } else { "modrinth" };
        self.browse.installing.insert(pid.clone());
        let provider = provider.to_string();
        self.run(async move {
            let curseforge = s(&h, "provider") == "curseforge";
            let r = match if curseforge {
                crate::curseforge::install_mod(&inst, &pid).await
            } else {
                crate::modrinth::install(&inst, &pid, &kind).await
            } {
                // A mod (or a dependency) that was already there in another version: keep only the new one.
                Ok(files) if !curseforge && !kind.starts_with("datapack") => {
                    crate::modmeta::remove_other_versions(&inst, &kind, &files).await.map(|_| files)
                }
                r => r,
            };
            Box::new(move |a: &mut App| {
                a.browse.installing.remove(&pid);
                match r {
                    Ok(_) => {
                        a.browse.installed.insert(installed_key(&provider, &inst.id, &pid));
                        a.note(format!("Installed {title} into {}", inst.name), false);
                        let restart = if kind == "mod" && a.is_running(&inst.id) { ". Restart Minecraft to use it" } else { "" };
                        a.toast(format!("Installed {title}{restart}"), false);
                        a.inst.reload_soon();
                    }
                    Err(e) => a.toast(format!("{e:#}"), true),
                }
            }) as Apply
        });
    }

    fn install_modpack(&mut self, h: Value) {
        let title = s(&h, "title").to_string();
        let pid = s(&h, "project_id").to_string();
        self.confirm(&format!("Create an instance from {title}?"), "The launcher downloads the newest Fabric version of this modpack and makes a new instance for it. Your other instances aren't changed.", "Create instance", false, move |a| {
            if a.busy.is_none() {
                a.busy = Some("modpack".into());
            }
            a.progress = Some((format!("Installing {title}"), 0, 0));
            a.browse.installing.insert(pid.clone());
            a.run(async move {
                let r = crate::worlds::install_modpack(&pid, &title).await;
                Box::new(move |a: &mut App| {
                    a.browse.installing.remove(&pid);
                    if a.busy.as_deref() == Some("modpack") {
                        a.busy = None;
                    }
                    a.progress = None;
                    match r {
                        Ok(inst) => {
                            a.note(format!("Created {} from the {title} modpack", inst.name), false);
                            a.toast(format!("{title} is ready"), false);
                            a.refresh();
                            a.open_instance(&inst.id, "overview", Page::Library);
                            a.offer_vex(&inst);
                        }
                        Err(e) => {
                            a.toast(format!("{e:#}"), true);
                            a.note(format!("Couldn't install {title}: {e:#}"), true);
                        }
                    }
                }) as Apply
            });
        });
    }

    fn install_curseforge_modpack(&mut self, h: Value) {
        let title = s(&h, "title").to_string();
        let pid = s(&h, "project_id").to_string();
        self.confirm(
            &format!("Create an instance from {title}?"),
            "The launcher downloads the newest CurseForge version and its required files, then creates an instance using the modpack's Minecraft version and loader. Your other instances aren't changed.",
            "Create instance",
            false,
            move |a| {
                if a.busy.is_none() {
                    a.busy = Some("modpack".into());
                }
                a.progress = Some((format!("Installing {title}"), 0, 0));
                a.browse.installing.insert(pid.clone());
                a.run(async move {
                    let r = crate::worlds::install_curseforge_modpack(&pid, &title).await;
                    Box::new(move |a: &mut App| {
                        a.browse.installing.remove(&pid);
                        if a.busy.as_deref() == Some("modpack") {
                            a.busy = None;
                        }
                        a.progress = None;
                        match r {
                            Ok(inst) => {
                                a.note(format!("Created {} from the {title} modpack", inst.name), false);
                                a.toast(format!("{title} is ready"), false);
                                a.refresh();
                                a.open_instance(&inst.id, "overview", Page::Library);
                                a.offer_vex(&inst);
                            }
                            Err(e) => {
                                a.toast(format!("{e:#}"), true);
                                a.note(format!("Couldn't install {title}: {e:#}"), true);
                            }
                        }
                    }) as Apply
                });
            },
        );
    }

    /// Data packs go into one world: use `preset` if it's still there, otherwise ask.
    pub fn pick_world(&mut self, t: &Instance, preset: Option<String>, then: Box<dyn FnOnce(&mut App, Option<String>) + Send>) {
        let worlds = crate::worlds::worlds(t);
        if worlds.is_empty() {
            self.toast(format!("{} has no worlds yet. Make one in game first.", t.name), true);
            return then(self, None);
        }
        if let Some(p) = preset.filter(|p| worlds.iter().any(|w| &w.folder == p)) {
            return then(self, Some(p));
        }
        self.open_modal(WorldPick { inst: t.clone(), worlds, then: Some(then) });
    }
}

fn cat_head(ui: &mut Ui, text: &str, first: bool) {
    ui.add_space(if first { 4.0 } else { 18.0 });
    let mut job = egui::text::LayoutJob::default();
    job.append(&text.to_uppercase(), 0.0, egui::TextFormat { font_id: font(11.0, W::Semi), color: MUTED, extra_letter_spacing: 1.1, ..Default::default() });
    ui.label(job);
    ui.add_space(6.0);
}

fn target_btn(ui: &mut Ui, label: &str) -> egui::Response {
    let label = widgets::ellipsize(ui.painter(), label, &font(13.0, W::Medium), 340.0);
    let g = ui.painter().layout_no_wrap(label, font(13.0, W::Medium), FG2);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 44.0, 32.0), Sense::click());
    let t = hover_t(ui, resp.id, resp.hovered());
    let p = ui.painter();
    p.rect(r, CornerRadius::same(8), white(0.04 + 0.04 * t), Stroke::new(1.0, line2()), StrokeKind::Inside);
    p.galley_with_override_text_color(Pos2::new(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, lerp_color(FG2, FG, t));
    icons::paint(p, "chev", Pos2::new(r.right() - 16.0, r.center().y), 14.0, FG2);
    resp.on_hover_text("Instance to install into").on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn provider_seg(ui: &mut Ui, provider: &str) -> Option<String> {
    widgets::ul_tabs(
        ui,
        "browse-provider",
        &[("modrinth", "Modrinth"), ("curseforge", "CurseForge")],
        provider,
        8.0,
    )
}

// ---------- instance picker ----------

type OnPick = Box<dyn FnOnce(&mut App, String) + Send>;

pub struct PickInstance {
    current: String,
    allow_ask: bool,
    on_pick: Option<OnPick>,
    tab: String,
    sort: String,
    q: String,
    opened: Option<f64>,
}

impl PickInstance {
    pub fn new(current: String, allow_ask: bool, on_pick: OnPick) -> Self {
        PickInstance { current, allow_ask, on_pick: Some(on_pick), tab: "all".into(), sort: "default".into(), q: String::new(), opened: None }
    }
}

impl Modal for PickInstance {
    fn width(&self) -> f32 {
        900.0
    }
    fn padded(&self) -> bool {
        false
    }
    fn height(&self) -> Option<f32> {
        Some(600.0)
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let opened = *self.opened.get_or_insert(app.now());
        let mut keep = true;
        let kind_of = |i: &Instance| if i.vex { "vex" } else if !i.modpack.is_empty() { "modpacks" } else { "custom" };
        let tabs: Vec<(&str, &str)> = [("all", "All"), ("vex", "VexClient"), ("custom", "Custom"), ("modpacks", "Modpacks")].into_iter().filter(|(k, _)| *k == "all" || app.instances.iter().any(|i| kind_of(i) == *k)).collect();
        if !tabs.iter().any(|(k, _)| *k == self.tab) {
            self.tab = "all".into();
        }
        let full = ui.max_rect();
        let head = Rect::from_min_size(full.min, Vec2::new(full.width(), 62.0));
        ui.painter().hline(full.x_range(), head.bottom(), Stroke::new(1.0, line()));
        let mut hu = ui.new_child(UiBuilder::new().max_rect(head.shrink2(Vec2::new(20.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if let Some(t) = widgets::ul_tabs(&mut hu, "pk-tabs", &tabs, &self.tab.clone(), 20.0) {
            self.tab = t;
        }
        hu.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::ghost_ic(ui, "x", 30.0, 16.0, "Close").clicked() {
                keep = false;
            }
            let sresp = widgets::sq_btn(ui, "sort", true, "Sort");
            let cur = self.sort.clone();
            egui::Popup::menu(&sresp).align(egui::RectAlign::BOTTOM_END).gap(8.0).width(220.0).frame(widgets::menu_frame(12, 6)).show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                crate::app::section_head(ui, "Sort by");
                for (k, l) in [("default", "Default order"), ("name", "Name"), ("played", "Last played"), ("playtime", "Most played"), ("version", "Minecraft version")] {
                    if widgets::menu_item(ui, l, None, cur == k, false).clicked() {
                        self.sort = k.into();
                        ui.close();
                    }
                }
            });
            widgets::search(ui, &mut self.q, "Search instances", 220.0, 34.0);
        });
        let body = Rect::from_min_max(Pos2::new(full.left(), head.bottom() + 1.0), full.max);
        let mut bu = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        let q = self.q.trim().to_lowercase();
        let list: Vec<Instance> = app.instances.iter().filter(|i| (self.tab == "all" || kind_of(i) == self.tab) && (q.is_empty() || i.name.to_lowercase().contains(&q) || i.mc_version.contains(&q))).cloned().collect();
        let list = crate::library::sort_by(list, &self.sort);
        let mut picked = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut bu, |ui| {
            ui.add_space(20.0);
            let w = ui.available_width() - 40.0;
            let cols = ((w + 14.0) / (250.0 + 14.0)).floor().max(1.0) as usize;
            let cw = (w - 14.0 * (cols as f32 - 1.0)) / cols as f32;
            let ch = cw * 9.0 / 16.0;
            let n = list.len() + usize::from(self.allow_ask && q.is_empty());
            if n == 0 {
                crate::instance::empty(ui, "No instances match.");
                return;
            }
            let rows = n.div_ceil(cols);
            let (grid, _) = ui.allocate_exact_size(Vec2::new(w + 40.0, rows as f32 * (ch + 14.0) - 14.0), Sense::hover());
            let age = (app.now() - opened) as f32;
            for k in 0..n {
                let a = ease_out((age - k as f32 * 0.03) / 0.35);
                let r = Rect::from_min_size(Pos2::new(grid.left() + 20.0 + (k % cols) as f32 * (cw + 14.0), grid.top() + (k / cols) as f32 * (ch + 14.0) + (1.0 - a) * 8.0), Vec2::new(cw, ch));
                if let Some(i) = list.get(k) {
                    let resp = app.vcard(ui, r, i, i.id == self.current, false, true);
                    if resp.clicked() {
                        picked = Some(i.id.clone());
                    }
                } else {
                    let resp = ui.interact(r, Id::new("pk-ask"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let t = hover_t(ui, resp.id, resp.hovered());
                    let sel = self.current.is_empty();
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(12), white(0.02 + 0.03 * t));
                    let stroke = Stroke::new(1.5, if sel { ACCENT } else { lerp_color(line2(), white(0.25), t) });
                    dashed_rect(p, r, stroke);
                    p.text(r.center() - Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, "Choose when installing", font(14.0, W::Semi), FG);
                    p.text(r.center() + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, "Pick the instance each time you press Install", font(12.0, W::Regular), MUTED);
                    if resp.clicked() {
                        picked = Some(String::new());
                    }
                }
            }
            if age < 1.0 {
                ui.ctx().request_repaint();
            }
            ui.add_space(20.0);
        });
        if let Some(id) = picked {
            if let Some(f) = self.on_pick.take() {
                f(app, id);
            }
            return false;
        }
        keep
    }
}

fn dashed_rect(p: &egui::Painter, r: Rect, s: Stroke) {
    let r = r.shrink(1.0);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, s, 6.0, 4.0));
}

// ---------- world picker ----------

struct WorldPick {
    inst: Instance,
    worlds: Vec<crate::worlds::World>,
    then: Option<Box<dyn FnOnce(&mut App, Option<String>) + Send>>,
}

impl Modal for WorldPick {
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        dialogs::title(ui, "Add to which world?");
        let mut picked: Option<Option<String>> = None;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for w in &self.worlds {
                let key = format!("world:{}/{}", self.inst.id, w.folder);
                let icon = w.icon.clone();
                let tex = if icon.is_empty() { covers::cover(app, &self.inst) } else { app.img.get_with(&app.br, &key, true, move || crate::images::data_url_bytes(&icon)) };
                if ins_row(ui, tex, &w.folder, &format!("Played {}", ago(w.modified)), "", true, false).clicked() {
                    picked = Some(Some(w.folder.clone()));
                }
            }
        });
        if let Some(0) = dialogs::foot(ui, &[("Cancel", Kind::Normal, true)]) {
            picked = Some(None);
        }
        if let Some(p) = picked {
            if let Some(f) = self.then.take() {
                f(app, p);
            }
            return false;
        }
        true
    }
}

/// `.ins-row`: picture, name, meta and a state on the right.
fn ins_row(ui: &mut Ui, tex: Option<egui::TextureHandle>, name: &str, meta: &str, state: &str, ok: bool, state_ok: bool) -> egui::Response {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 48.0), if ok { Sense::click() } else { Sense::hover() });
    let t = hover_t(ui, resp.id, resp.hovered() && ok);
    let p = ui.painter();
    let a = if ok { 1.0 } else { 0.45 };
    if t > 0.0 {
        p.rect(r, CornerRadius::same(10), white(0.05 * t), Stroke::new(1.0, line().gamma_multiply(t)), StrokeKind::Inside);
    }
    let pic = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 16.0), Vec2::new(52.0, 32.0));
    p.rect_filled(pic, CornerRadius::same(7), rgb(0x22, 0x2a, 0x36).gamma_multiply(a));
    if let Some(tex) = tex {
        p.add(egui::epaint::RectShape::filled(pic, CornerRadius::same(7), white(a)).with_texture(tex.id(), cover_uv(tex.size_vec2(), pic)));
    }
    let sc = if state_ok { GREEN } else { MUTED };
    let sg = p.layout_no_wrap(state.to_string(), font(12.0, W::Semi), sc);
    let mg = p.layout_no_wrap(meta.to_string(), font(12.0, W::Regular), MUTED);
    let sx = r.right() - 12.0 - sg.size().x;
    let mx = sx - if state.is_empty() { 0.0 } else { 14.0 } - mg.size().x;
    p.galley_with_override_text_color(Pos2::new(sx, r.center().y - sg.size().y / 2.0), sg, sc.gamma_multiply(a));
    p.galley_with_override_text_color(Pos2::new(mx, r.center().y - mg.size().y / 2.0), mg, MUTED.gamma_multiply(a));
    let nx = pic.right() + 12.0;
    let nm = widgets::ellipsize(p, name, &font(14.0, W::Semi), mx - 12.0 - nx);
    p.text(Pos2::new(nx, r.center().y), Align2::LEFT_CENTER, nm, font(14.0, W::Semi), FG.gamma_multiply(a));
    resp.on_hover_cursor(if ok { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default })
}

// ---------- "Install <project>" ----------

struct InstallInto {
    hit: Value,
    kind: String,
    q: String,
    show_good: bool,
    show_other: bool,
}

impl InstallInto {
    fn new(hit: Value, kind: String) -> Self {
        InstallInto { hit, kind, q: String::new(), show_good: true, show_other: false }
    }
    fn fits(&self, i: &Instance) -> bool {
        if s(&self.hit, "provider") == "curseforge" {
            return self.kind != "mod" || matches!(i.loader.as_str(), "fabric" | "quilt" | "forge" | "neoforge");
        }
        let has = |k: &str, v: &str| self.hit[k].as_array().map(|a| a.iter().any(|x| x.as_str() == Some(v))).unwrap_or(false);
        has("versions", &i.mc_version) && (self.kind != "mod" || crate::loaders::modrinth_loaders(&i.loader).iter().any(|l| has("categories", l)))
    }
}

impl Modal for InstallInto {
    fn width(&self) -> f32 {
        560.0
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let mut keep = true;
        let title = s(&self.hit, "title").to_string();
        let pid = s(&self.hit, "project_id").to_string();
        let icon_url = s(&self.hit, "icon_url").to_string();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            let tex = if icon_url.is_empty() { app.img.get(&app.br, "asset:logo.png") } else { app.img.get(&app.br, &icon_url) };
            ui.painter().rect_filled(ir, CornerRadius::same(10), rgb(0x1d, 0x24, 0x30));
            if let Some(t) = tex {
                ui.painter().add(egui::epaint::RectShape::filled(ir, CornerRadius::same(10), egui::Color32::WHITE).with_texture(t.id(), cover_uv(t.size_vec2(), ir)));
            }
            dialogs::title(ui, &format!("Install {title}"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_ic(ui, "x", 30.0, 16.0, "Close").clicked() {
                    keep = false;
                }
            });
        });
        let mut create = false;
        let provider = if s(&self.hit, "provider") == "curseforge" { "curseforge" } else { "modrinth" };
        ui.horizontal(|ui| {
            let w = ui.available_width() - 110.0;
            widgets::search(ui, &mut self.q, &format!("Search {} instances", app.instances.len()), w, 36.0);
            if widgets::btn(ui, "Create", Some("plus"), Kind::Normal, Size::Md, true).clicked() {
                create = true;
            }
        });
        let q = self.q.trim().to_lowercase();
        let list: Vec<Instance> = app.instances.iter().filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q) || i.mc_version.contains(&q)).cloned().collect();
        let (good, other): (Vec<Instance>, Vec<Instance>) = list.into_iter().partition(|i| self.fits(i));
        let good_title = if provider == "curseforge" { "Modded instances" } else { "Compatible instances" };
        let mut clicked = None;
        egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if group_head(ui, &format!("{good_title} ({})", good.len()), self.show_good) {
                self.show_good = !self.show_good;
            }
            if self.show_good {
                if good.is_empty() {
                    let message = if provider == "curseforge" {
                        "None of your modded instances can run mods. Press Create to make one."
                    } else {
                        "None of your instances can run this. Press Create to make one."
                    };
                    ui.label(egui::RichText::new(message).font(font(13.0, W::Regular)).color(MUTED));
                }
                for i in &good {
                    let state = if app.browse.installed.contains(&installed_key(provider, &i.id, &pid)) {
                        "Installed"
                    } else if app.browse.installing.contains(&pid) {
                        "Installing…"
                    } else {
                        ""
                    };
                    let tex = covers::cover(app, i);
                    if ins_row(ui, tex, &i.name, &covers::title(i), state, true, state == "Installed").clicked() && state.is_empty() {
                        clicked = Some(i.clone());
                    }
                }
            }
            if !other.is_empty() {
                ui.add_space(6.0);
                if group_head(ui, &format!("Other instances ({})", other.len()), self.show_other) {
                    self.show_other = !self.show_other;
                }
                if self.show_other {
                    for i in &other {
                        let tex = covers::cover(app, i);
                        ins_row(ui, tex, &i.name, &covers::title(i), "Not compatible", false, false);
                    }
                }
            }
        });
        if let Some(i) = clicked {
            let hit = self.hit.clone();
            let id = i.id.clone();
            if self.kind == "datapack" {
                app.pick_world(
                    &i,
                    None,
                    Box::new(move |a: &mut App, w: Option<String>| {
                        if let Some(w) = w {
                            a.install_into(&id, hit.clone(), format!("datapack:{w}"));
                        }
                        a.open_modal(InstallInto::new(hit, "datapack".into()));
                    }),
                );
                return false;
            }
            app.install_into(&id, hit, self.kind.clone());
        }
        if create {
            let hit = self.hit.clone();
            let kind = self.kind.clone();
            let mut ni = crate::library::NewInstance::new(Some(Box::new(move |a: &mut App, _: Option<Instance>| a.open_modal(InstallInto::new(hit, kind)))));
            ni.title = Some(title);
            let (only, allowed) = new_instance_limits(&self.hit, &self.kind);
            ni.only = only;
            ni.allowed = allowed;
            if provider != "curseforge" {
                app.open_modal(ni);
                return false;
            }
            // CurseForge search results don't list versions, so start on what the newest file is made for.
            app.run(async move {
                let newest = crate::curseforge::files(&pid, "mod", "", "").await.ok().and_then(|f| newest_target(&f));
                Box::new(move |a: &mut App| {
                    if let Some((mc, loader)) = newest {
                        ni.prefer(mc, loader);
                    }
                    a.open_modal(ni);
                }) as Apply
            });
            return false;
        }
        keep
    }
}

/// Which Minecraft versions and loaders a new instance for this project may use (None: any).
fn new_instance_limits(hit: &Value, kind: &str) -> (Option<Vec<String>>, Option<Vec<String>>) {
    if s(hit, "provider") == "curseforge" {
        // Nothing to narrow by; installing still picks only a file that matches the instance.
        let modded = ["fabric", "quilt", "forge", "neoforge"].map(String::from).to_vec();
        return (None, (kind == "mod").then_some(modded));
    }
    let only = hit["versions"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
    let has = |v: &str| hit["categories"].as_array().map(|a| a.iter().any(|x| x.as_str() == Some(v))).unwrap_or(false);
    let allowed = (kind == "mod").then(|| crate::loaders::ALL.iter().map(|(k, _)| k.to_string()).filter(|k| crate::loaders::modrinth_loaders(k).iter().any(|l| has(l))).collect());
    (Some(only), allowed)
}

/// The newest release version among a project's files, and a loader it has a file for (Fabric first).
fn newest_target(files: &[Value]) -> Option<(String, String)> {
    let mut best: Option<(Vec<u32>, usize, String, String)> = None;
    for file in files {
        let tags: Vec<&str> = file["gameVersions"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        for (rank, loader) in ["fabric", "neoforge", "forge", "quilt"].iter().enumerate() {
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(loader)) {
                continue;
            }
            for tag in &tags {
                let Ok(number) = tag.split('.').map(str::parse).collect::<Result<Vec<u32>, _>>() else { continue };
                if number.len() < 2 {
                    continue;
                }
                if best.as_ref().map_or(true, |b| number > b.0 || (number == b.0 && rank < b.1)) {
                    best = Some((number, rank, tag.to_string(), loader.to_string()));
                }
            }
        }
    }
    best.map(|b| (b.2, b.3))
}

#[cfg(test)]
mod curseforge_new_instance_tests {
    use super::{new_instance_limits, newest_target};
    use serde_json::json;

    #[test]
    fn curseforge_results_do_not_empty_the_version_list() {
        let (only, allowed) = new_instance_limits(&json!({ "provider": "curseforge" }), "mod");
        assert!(only.is_none());
        assert_eq!(allowed.unwrap(), ["fabric", "quilt", "forge", "neoforge"]);
    }

    #[test]
    fn modrinth_results_still_limit_versions_and_loaders() {
        let hit = json!({ "versions": ["1.21.11"], "categories": ["forge"] });
        let (only, allowed) = new_instance_limits(&hit, "mod");
        assert_eq!(only.unwrap(), ["1.21.11"]);
        assert_eq!(allowed.unwrap(), ["forge"]);
    }

    #[tokio::test]
    #[ignore]
    async fn finds_a_starting_version_on_curseforge() {
        let files = crate::curseforge::files("388172", "mod", "", "").await.unwrap(); // GeckoLib
        let target = newest_target(&files).unwrap();
        println!("GeckoLib starts on {target:?}");
    }

    #[test]
    fn starts_on_the_newest_version_and_prefers_fabric() {
        let files = [
            json!({ "gameVersions": ["Client", "NeoForge", "26.4.1"] }),
            json!({ "gameVersions": ["Fabric", "26.4.1", "Server"] }),
            json!({ "gameVersions": ["Fabric", "1.21.11"] }),
        ];
        assert_eq!(newest_target(&files), Some(("26.4.1".into(), "fabric".into())));
        assert_eq!(newest_target(&[json!({ "gameVersions": ["Forge", "1.8.9"] })]), Some(("1.8.9".into(), "forge".into())));
        assert_eq!(newest_target(&[]), None);
    }
}

#[cfg(test)]
mod curseforge_installed_tests {
    use super::{curseforge_filename_key, has_curseforge_file, is_curseforge_project_id};
    use std::collections::HashSet;

    #[test]
    fn installed_curseforge_file_matches_case_and_disabled_extension() {
        let local = HashSet::from([curseforge_filename_key("Example-Mod-1.0.jar.disabled")]);
        assert!(has_curseforge_file(&local, "example-mod-1.0.jar"));
        assert!(!has_curseforge_file(&local, "another-mod.jar"));
        assert!(!has_curseforge_file(&local, ""));
    }

    #[test]
    fn rejects_modrinth_project_ids_for_curseforge_lookup() {
        assert!(is_curseforge_project_id("123456"));
        assert!(!is_curseforge_project_id("P7dR8mSH"));
        assert!(!is_curseforge_project_id(""));
    }
}

fn group_head(ui: &mut Ui, text: &str, open: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let p = ui.painter();
    let mut job = egui::text::LayoutJob::default();
    job.append(&text.to_uppercase(), 0.0, egui::TextFormat { font_id: font(12.0, W::Semi), color: MUTED, extra_letter_spacing: 0.7, ..Default::default() });
    let g = p.layout_job(job);
    p.galley_with_override_text_color(Pos2::new(r.left() + 2.0, r.center().y - g.size().y / 2.0), g, MUTED);
    let ang = ui.ctx().animate_bool_with_time_and_easing(resp.id, open, 0.15, crate::theme::ease_out);
    let c = Pos2::new(r.right() - 10.0, r.center().y);
    let rot = egui::emath::Rot2::from_angle(-std::f32::consts::FRAC_PI_2 * (1.0 - ang));
    let pts: Vec<Pos2> = [Vec2::new(-4.5, -2.0), Vec2::new(0.0, 2.5), Vec2::new(4.5, -2.0)].iter().map(|v| c + rot * *v).collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.8, MUTED)));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
