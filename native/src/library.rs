//! Library: every instance in groups, with a details panel on the right. Also the instance and group
//! right-click menus, the New instance dialog and the cover picker.

use crate::app::{Apply, App, CtxItem, Modal, Page, UiState};
use crate::covers::{self, ago, dur, loader_name};
use crate::dialogs::{self, foot};
use crate::instances::{self, Instance};
use crate::theme::*;
use crate::widgets::{self, Kind, Size};
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};

pub struct LibState {
    pub filter: String,
    pub view: String,
    pub sort: String,
    pub q: String,
    pub sel: Option<String>,
    pub sel_changed: f64,
    /// The card being dragged and where it was grabbed, relative to its corner.
    pub drag: Option<(String, Vec2)>,
}

impl LibState {
    pub fn new(s: &UiState) -> Self {
        LibState { filter: "all".into(), view: if s.lib_view == "list" { "list".into() } else { "grid".into() }, sort: "default".into(), q: String::new(), sel: None, sel_changed: 0.0, drag: None }
    }
    pub fn on_open(&mut self) {}
}

fn ver_key(v: &str) -> String {
    v.split('.').map(|n| format!("{:04}", n.parse::<u32>().unwrap_or(0))).collect::<Vec<_>>().join(".")
}

pub fn sort_by(mut l: Vec<Instance>, sort: &str) -> Vec<Instance> {
    match sort {
        "name" => l.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        "played" => l.sort_by(|a, b| b.last_played.cmp(&a.last_played)),
        "playtime" => l.sort_by(|a, b| b.play_seconds.cmp(&a.play_seconds)),
        "version" => l.sort_by(|a, b| ver_key(&b.mc_version).cmp(&ver_key(&a.mc_version))),
        _ => {}
    }
    l
}

/// Page heading: big title, muted line under it.
pub fn page_head(ui: &mut Ui, title: &str, sub: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(egui::RichText::new(title).font(font(30.0, W::Black)).color(FG));
        ui.label(egui::RichText::new(sub).font(font(13.0, W::Regular)).color(MUTED));
    });
}

impl App {
    pub fn all_groups(&self) -> Vec<String> {
        let mut g = self.ui_state.groups.clone();
        for i in &self.instances {
            if !i.group.is_empty() && !g.contains(&i.group) {
                g.push(i.group.clone());
            }
        }
        g
    }

    /// Every instance, in the Library's order: your own (dragged) order, or the chosen sort.
    pub fn ordered(&self) -> Vec<Instance> {
        let pos = |id: &str| self.ui_state.lib_order.iter().position(|x| x == id).unwrap_or(usize::MAX);
        let mut l = self.instances.clone();
        // instances not placed yet (new ones) go last, newest last
        l.sort_by(|a, b| pos(&a.id).cmp(&pos(&b.id)).then(a.created.cmp(&b.created)));
        sort_by(l, &self.lib.sort)
    }

    /// Puts the shown instances in this order, keeping the hidden ones (other filters, search) in their places.
    fn set_order(&mut self, shown: &[String]) {
        // the whole list as it shows now (your order or a sort), with the shown cards in their new places
        let mut full: Vec<String> = self.ordered().into_iter().map(|i| i.id).collect();
        let spots: Vec<usize> = full.iter().enumerate().filter(|(_, id)| shown.contains(id)).map(|(n, _)| n).collect();
        for (spot, id) in spots.into_iter().zip(shown.iter()) {
            full[spot] = id.clone();
        }
        // dragging after sorting makes that sorted order your order
        self.lib.sort = "default".into();
        self.ui_state.lib_order = full;
        self.ui_state.save();
    }

    pub fn library_page(&mut self, ui: &mut Ui) {
        if !self.instances.iter().any(|i| Some(&i.id) == self.lib.sel.as_ref()) {
            self.lib.sel = self.selected_instance().map(|i| i.id.clone());
        }
        let area = ui.max_rect();
        let inner = Rect::from_min_max(area.min + Vec2::new(34.0, 16.0), area.max - Vec2::new(34.0, 0.0));
        let side_on = area.width() >= 1150.0;
        let main_r = if side_on { Rect::from_min_max(inner.min, Pos2::new(inner.right() - 300.0 - 26.0, inner.bottom())) } else { inner };
        if side_on {
            let side = Rect::from_min_max(Pos2::new(inner.right() - 300.0, inner.top()), Pos2::new(inner.right(), inner.bottom() - 30.0));
            self.lib_side(ui, side);
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(main_r).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(Rect::from_min_max(Pos2::new(area.left(), main_r.top()), Pos2::new(main_r.right() + 8.0, area.bottom())));
        child.horizontal(|ui| {
            page_head(ui, "Library", "All your instances. Drag them to put them in your own order.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if widgets::btn(ui, "New instance", Some("plus"), Kind::Primary, Size::Md, true).clicked() {
                    self.open_modal(NewInstance::new(None));
                }
                if widgets::btn(ui, "Import", Some("import"), Kind::Normal, Size::Md, true).on_hover_text("Import from other launchers or a modpack file").clicked() {
                    self.open_import("launchers");
                }
            });
        });
        child.add_space(10.0);
        child.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(v) = widgets::seg_icons(ui, "vview", &[("list", "list", "List"), ("grid", "dots", "Grid")], &self.lib.view.clone()) {
                    self.lib.view = v.clone();
                    self.ui_state.lib_view = v;
                    self.ui_state.save();
                }
                let sresp = widgets::sq_btn(ui, "sort", true, "Sort");
                let cur = self.lib.sort.clone();
                egui::Popup::menu(&sresp).align(egui::RectAlign::BOTTOM_END).gap(8.0).width(220.0).frame(widgets::menu_frame(12, 6)).show(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    crate::app::section_head(ui, "Sort by");
                    for (k, l) in [("default", "Your order"), ("name", "Name"), ("played", "Last played"), ("playtime", "Most played"), ("version", "Minecraft version")] {
                        if widgets::menu_item(ui, l, None, cur == k, false).clicked() {
                            self.lib.sort = k.into();
                            ui.close();
                        }
                    }
                });
                widgets::search(ui, &mut self.lib.q, "Search instances", 210.0, 34.0);
            });
        });
        let row_bottom = child.cursor().min.y + 2.0;
        child.painter().hline(main_r.x_range(), row_bottom, Stroke::new(1.0, line()));
        child.add_space(18.0);

        let q = self.lib.q.trim().to_lowercase();
        let matches = |i: &Instance| q.is_empty() || i.name.to_lowercase().contains(&q) || i.mc_version.contains(&q);
        let list: Vec<Instance> = self.ordered().into_iter().filter(|i| matches(i)).collect();

        let list_view = self.lib.view == "list";
        let mut drop: Option<Vec<String>> = None;
        egui::ScrollArea::vertical().id_salt("lib-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.set_width(main_r.width());
            if list.is_empty() {
                ui.add_space(50.0);
                let t = if !q.is_empty() { "No instances match." } else { "No instances here yet. Press New instance to make one." };
                ui.vertical_centered(|ui| ui.label(egui::RichText::new(t).color(MUTED)));
                return;
            }
            let w = ui.available_width();
            let (cols, cw, ch) = if list_view {
                (1usize, w, 58.0)
            } else {
                let cols = ((w + 12.0) / (190.0 + 12.0)).floor().max(1.0) as usize;
                let cw = (w - 12.0 * (cols as f32 - 1.0)) / cols as f32;
                (cols, cw, cw * 8.3 / 16.0)
            };
            let gap = if list_view { 6.0 } else { 12.0 };
            let rows = list.len().div_ceil(cols);
            let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + gap) - gap), Sense::hover());
            let slot = |n: usize| Rect::from_min_size(Pos2::new(grid.left() + (n % cols) as f32 * (cw + gap), grid.top() + (n / cols) as f32 * (ch + gap)), Vec2::new(cw, ch));

            // While a card is dragged the others make room where it would land.
            let pointer = ui.ctx().pointer_interact_pos();
            let dragging = self.lib.drag.clone().filter(|(id, _)| list.iter().any(|i| &i.id == id));
            let mut shown: Vec<&Instance> = list.iter().collect();
            let mut landing = None;
            if let (Some((did, grab)), Some(pt)) = (&dragging, pointer) {
                let from = shown.iter().position(|i| &i.id == did).unwrap();
                let d = shown.remove(from);
                let c = pt - *grab + Vec2::new(cw, ch) / 2.0;
                let col = (((c.x - grid.left()) / (cw + gap)).floor().max(0.0) as usize).min(cols - 1);
                let row = ((c.y - grid.top()) / (ch + gap)).floor().max(0.0) as usize;
                let at = (row * cols + col).min(shown.len());
                shown.insert(at, d);
                landing = Some(at);
            }
            let mut drag_resp = None;
            for (n, inst) in shown.iter().enumerate() {
                let is_dragged = dragging.as_ref().map(|(d, _)| d == &inst.id).unwrap_or(false);
                let target = slot(n);
                // slide to the new place when the order, filter or sort changes
                let x = crate::theme::tween(ui.ctx(), Id::new(("lib-x", &inst.id)), target.left(), 0.3);
                let y = crate::theme::tween(ui.ctx(), Id::new(("lib-y", &inst.id)), target.top(), 0.3);
                let r = Rect::from_min_size(Pos2::new(x, y), target.size());
                if is_dragged {
                    continue;
                }
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let sel = self.lib.sel.as_deref() == Some(inst.id.as_str());
                let resp = self.vcard(ui, r, inst, sel, list_view, false);
                if resp.drag_started() {
                    if let Some(pt) = resp.interact_pointer_pos() {
                        self.lib.drag = Some((inst.id.clone(), pt - r.min));
                    }
                }
                if resp.double_clicked() {
                    self.open_instance(&inst.id, "overview", Page::Library);
                } else if resp.clicked() && !sel {
                    self.lib.sel = Some(inst.id.clone());
                    self.lib.sel_changed = self.now();
                }
                if resp.secondary_clicked() {
                    let pos = ui.ctx().pointer_interact_pos().unwrap_or(r.center());
                    let items = self.instance_menu(&inst.id);
                    self.show_ctx(pos, items);
                }
            }
            // the dragged card, on top, under the pointer
            if let (Some((did, grab)), Some(pt), Some(at)) = (&dragging, pointer, landing) {
                let inst = shown[at].clone();
                let r = Rect::from_min_size(pt - *grab, Vec2::new(cw, ch));
                let p = ui.painter().clone();
                shadow(&p, r.translate(Vec2::new(0.0, 12.0)), 10.0, 0.0, 30.0, black(0.5));
                let resp = self.vcard(ui, r, &inst, self.lib.sel.as_deref() == Some(did.as_str()), list_view, false);
                // keep the card where it lands when it is let go
                ui.ctx().data_mut(|d| {
                    d.insert_temp(Id::new(("lib-x", did)), (r.left(), r.left(), 0.0f64, r.left()));
                    d.insert_temp(Id::new(("lib-y", did)), (r.top(), r.top(), 0.0f64, r.top()));
                });
                ui.ctx().request_repaint();
                drag_resp = Some(resp);
                if !ui.ctx().input(|i| i.pointer.primary_down()) {
                    drop = Some(shown.iter().map(|i| i.id.clone()).collect());
                }
            }
            let _ = drag_resp;
            ui.add_space(30.0);
        });
        if self.lib.drag.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
            self.lib.drag = None;
        }
        if let Some(new) = drop {
            self.lib.drag = None;
            self.set_order(&new);
        }
        if self.ctx_menu.is_none() && ui.ctx().input(|i| i.pointer.secondary_clicked()) {
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                if main_r.contains(pos) && ui.ctx().layer_id_at(pos).map(|l| l.order == egui::Order::Background).unwrap_or(true) {
                    let items = self.space_menu();
                    self.show_ctx(pos, items);
                }
            }
        }
    }

    /// `.vcard`: an instance tile with its cover. `big` is the instance picker's larger card.
    pub fn vcard(&mut self, ui: &mut Ui, r: Rect, inst: &Instance, sel: bool, list: bool, big: bool) -> egui::Response {
        let resp = ui.interact(r, Id::new(("vcard", &inst.id, big)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let t = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("h"), resp.hovered(), 0.25, crate::theme::ease_out);
        let st = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("s"), sel, 0.2, crate::theme::ease_out);
        let rad = if big { 12.0 } else { 10.0 };
        let p = ui.painter().clone();
        if big && st > 0.0 {
            shadow(&p, r, rad, 10.0, 30.0, rgba(151, 211, 247, 0.25 * st));
        }
        p.rect_filled(r, CornerRadius::same(rad as u8), CARD);
        if let Some(tex) = covers::cover(self, inst) {
            cover_image(&p, &tex, r, rad, 1.0 + 0.07 * ui.ctx().animate_bool_with_time_and_easing(resp.id.with("z"), resp.hovered(), 0.6, crate::theme::ease_out), egui::Color32::WHITE);
        }
        let clip = p.with_clip_rect(r.shrink(1.0));
        if list {
            gradient(&clip, r, false, &[(0.0, rgba(8, 11, 16, 0.92)), (0.4, rgba(8, 11, 16, 0.92)), (1.0, rgba(8, 11, 16, 0.4))]);
        } else {
            gradient(&clip, r, true, &[(0.0, rgba(8, 11, 16, 0.05)), (0.25, rgba(8, 11, 16, 0.05)), (1.0, rgba(8, 11, 16, 0.85))]);
        }
        let border = lerp_color(lerp_color(line(), white(0.22), t), ACCENT, st);
        p.rect_stroke(r, CornerRadius::same(rad as u8), Stroke::new(1.5, border), StrokeKind::Inside);
        if self.is_running(&inst.id) {
            widgets::badge(&p, Pos2::new(r.right() - 9.0, r.top() + 9.0), true, "Running", widgets::Badge::Ok);
        }
        let (ts, tb, sb) = if big { (24.0, 30.0, 12.0) } else if list { (16.0, 22.0, 6.0) } else { (21.0, 26.0, 9.0) };
        let name = if inst.vex && inst.modpack.is_empty() { inst.mc_version.clone() } else { inst.name.clone() };
        let name = widgets::ellipsize(&p, &name, &font(ts, W::Bold), r.width() - 24.0);
        text_shadowed(&p, Pos2::new(r.left() + 12.0, r.bottom() - tb), Align2::LEFT_BOTTOM, &name, font(ts, W::Bold), FG);
        p.text(Pos2::new(r.left() + 12.0, r.bottom() - sb), Align2::LEFT_BOTTOM, format!("{} · {}", inst.mc_version, loader_name(inst)), font(11.0, W::Regular), FG2);
        resp
    }

    fn lib_side(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        boxed(&p, r, 14.0, SURFACE, line());
        let Some(i) = self.lib.sel.clone().and_then(|id| self.instance(&id).cloned()) else {
            p.text(r.center(), Align2::CENTER_CENTER, "Pick a version", font(14.0, W::Regular), MUTED);
            return;
        };
        let t = ease_out(((self.now() - self.lib.sel_changed) / 0.3) as f32);
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let art = Rect::from_min_size(r.min, Vec2::new(r.width(), 150.0));
        if let Some(tex) = covers::cover(self, &i) {
            let uv = cover_uv(tex.size_vec2(), art);
            p.add(egui::epaint::RectShape::filled(art.shrink(1.0), CornerRadius { nw: 13, ne: 13, sw: 0, se: 0 }, white(t)).with_texture(tex.id(), uv));
        }
        gradient(&p, art, true, &[(0.0, rgba(21, 27, 35, 0.0)), (0.45, rgba(21, 27, 35, 0.0)), (1.0, SURFACE)]);
        widgets::chip(&p, art.min + Vec2::new(12.0, 12.0), if !i.modpack.is_empty() { "Modpack" } else if i.vex { "VexClient" } else { "Custom" });
        let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(r.left() + 16.0, art.bottom() + 6.0), r.max - Vec2::new(16.0, 16.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        child.multiply_opacity(t);
        child.spacing_mut().item_spacing.y = 2.0;
        child.label(egui::RichText::new(&i.name).font(font(21.0, W::Bold)).color(FG));
        child.label(egui::RichText::new(format!("{} · {}", i.mc_version, loader_name(&i))).font(font(13.0, W::Regular)).color(MUTED));
        child.add_space(14.0);
        for (k, v) in [("Minecraft", i.mc_version.clone()), ("Loader", loader_name(&i).to_string()), ("Play time", dur(i.play_seconds)), ("Last played", ago(i.last_played))] {
            let (rr, _) = child.allocate_exact_size(Vec2::new(child.available_width(), 34.0), Sense::hover());
            let pp = child.painter();
            pp.text(Pos2::new(rr.left(), rr.center().y), Align2::LEFT_CENTER, k, font(12.0, W::Regular), MUTED);
            pp.text(Pos2::new(rr.right(), rr.center().y), Align2::RIGHT_CENTER, v, font(12.0, W::Semi), FG);
            pp.hline(rr.x_range(), rr.bottom(), Stroke::new(1.0, line()));
        }
        child.add_space(14.0);
        child.label(egui::RichText::new(covers::describe(&i)).font(font(12.0, W::Regular)).color(MUTED).line_height(Some(19.0)));
        let acts = Rect::from_min_max(Pos2::new(r.left() + 16.0, r.bottom() - 16.0 - 34.0), r.max - Vec2::new(16.0, 16.0));
        let mut a = ui.new_child(UiBuilder::new().max_rect(acts).layout(egui::Layout::right_to_left(egui::Align::Center)));
        a.spacing_mut().item_spacing.x = 8.0;
        if widgets::sq_btn(&mut a, "folder", true, "Open folder").clicked() {
            open_folder(&i);
        }
        if widgets::sq_btn(&mut a, "gear", true, "Open").clicked() {
            self.open_instance(&i.id, "overview", Page::Library);
        }
        let running = self.is_running(&i.id);
        let label = if self.busy.as_deref() == Some(&i.id) { "Preparing…" } else if running { "Close game" } else { "Launch" };
        let w = a.available_width();
        let (br, bresp) = a.allocate_exact_size(Vec2::new(w, 34.0), if self.busy.is_some() { Sense::hover() } else { Sense::click() });
        widgets::paint_btn(&a, br, &bresp, label, None, if running { Kind::Danger } else { Kind::Primary }, font(13.0, W::Semi), 9.0, 15.0, self.busy.is_none());
        if bresp.clicked() {
            self.play_or_stop(&i.id);
        }
    }

    pub fn instance_menu(&mut self, id: &str) -> Vec<CtxItem> {
        let Some(i) = self.instance(id).cloned() else { return Vec::new() };
        let from = if self.page == Page::Home { Page::Home } else { Page::Library };
        let mut items = Vec::new();
        let id = i.id.clone();
        let item = |icon: &'static str, label: &str, danger: bool, f: Apply| CtxItem::Item { icon, label: label.to_string(), danger, run: Some(f) };
        let id2 = id.clone();
        if self.is_running(&id) {
            items.push(item("stop", "Close game", false, Box::new(move |a: &mut App| a.play_or_stop(&id2))));
        } else {
            items.push(item("play", "Launch", false, Box::new(move |a: &mut App| a.play(&id2))));
        }
        let id2 = id.clone();
        items.push(item("open", "Open", false, Box::new(move |a: &mut App| a.open_instance(&id2, "overview", from))));
        let i2 = i.clone();
        items.push(item("folder", "Open folder", false, Box::new(move |_a: &mut App| open_folder(&i2))));
        let id2 = id.clone();
        items.push(item("image", "Change cover", false, Box::new(move |a: &mut App| a.open_modal(CoverPicker::new(&id2, true)))));
        let id2 = id.clone();
        items.push(item("gear", "Settings", false, Box::new(move |a: &mut App| a.open_instance(&id2, "settings", from))));
        items.push(CtxItem::Sep);
        let name = i.name.clone();
        items.push(item(
            "trash",
            "Delete",
            true,
            Box::new(move |a: &mut App| {
                a.confirm(&format!("Delete {name}?"), "This removes its worlds, mods and settings from this PC. It can't be undone.", "Delete", true, move |a| {
                    if a.is_running(&id) {
                        return a.toast("Close the game first", true);
                    }
                    match instances::delete(&id) {
                        Ok(()) => {
                            if a.inst.id == id && a.page == Page::Instance {
                                a.go(Page::Library);
                            }
                            a.refresh();
                        }
                        Err(e) => a.toast(format!("{e:#}"), true),
                    }
                })
            }),
        ));
        items
    }

    pub fn space_menu(&mut self) -> Vec<CtxItem> {
        vec![
            CtxItem::Item { icon: "plus", label: "New instance".into(), danger: false, run: Some(Box::new(|a: &mut App| a.open_modal(NewInstance::new(None)))) },
            CtxItem::Item { icon: "import", label: "Import…".into(), danger: false, run: Some(Box::new(|a: &mut App| a.open_import("launchers"))) },
        ]
    }

    pub fn set_group(&mut self, id: &str, g: &str) {
        match instances::get(id).and_then(|mut i| {
            i.group = g.trim().chars().take(40).collect();
            i.save()
        }) {
            Ok(()) => {
                if !g.is_empty() && !self.ui_state.groups.iter().any(|x| x == g) {
                    self.ui_state.groups.push(g.to_string());
                    self.ui_state.save();
                }
                self.refresh();
            }
            Err(e) => self.toast(format!("{e:#}"), true),
        }
    }

    pub fn new_group(&mut self, inst: Option<String>) {
        self.open_modal(dialogs::Prompt {
            title: "New group".into(),
            label: "Name".into(),
            hint: "PvP, Survival, Modpacks…".into(),
            value: String::new(),
            ok: "Create".into(),
            focus: false,
            run: Some(Box::new(move |a: &mut App, name: String| {
                if name.is_empty() {
                    return a.toast("Give the group a name", true);
                }
                let name: String = name.chars().take(40).collect();
                if !a.ui_state.groups.contains(&name) {
                    a.ui_state.groups.push(name.clone());
                    a.ui_state.save();
                }
                if let Some(id) = inst {
                    a.set_group(&id, &name);
                }
                if a.page != Page::Library {
                    a.go(Page::Library);
                }
                a.toast(format!("Made the {name} group. Right-click an instance to move it in."), false);
            })),
        });
    }

    fn group_menu(&mut self, g: &str) -> Vec<CtxItem> {
        let g1 = g.to_string();
        let g2 = g.to_string();
        vec![
            CtxItem::Item {
                icon: "edit",
                label: "Rename group".into(),
                danger: false,
                run: Some(Box::new(move |a: &mut App| {
                    let old = g1.clone();
                    a.open_modal(dialogs::Prompt {
                        title: format!("Rename {old}"),
                        label: "Name".into(),
                        hint: String::new(),
                        value: old.clone(),
                        ok: "Rename".into(),
                        focus: false,
                        run: Some(Box::new(move |a: &mut App, n: String| {
                            if n.is_empty() || n == old {
                                return;
                            }
                            for x in a.ui_state.groups.iter_mut() {
                                if *x == old {
                                    *x = n.clone();
                                }
                            }
                            a.ui_state.save();
                            for i in a.instances.clone().into_iter().filter(|i| i.group == old) {
                                if let Ok(mut cur) = instances::get(&i.id) {
                                    cur.group = n.clone();
                                    let _ = cur.save();
                                }
                            }
                            a.refresh();
                        })),
                    })
                })),
            },
            CtxItem::Item {
                icon: "trash",
                label: "Delete group".into(),
                danger: true,
                run: Some(Box::new(move |a: &mut App| {
                    a.ui_state.groups.retain(|x| *x != g2);
                    a.ui_state.save();
                    for i in a.instances.clone().into_iter().filter(|i| i.group == g2) {
                        if let Ok(mut cur) = instances::get(&i.id) {
                            cur.group.clear();
                            let _ = cur.save();
                        }
                    }
                    a.refresh();
                    a.toast(format!("Deleted the {g2} group. Its instances are still here."), false);
                })),
            },
        ]
    }
}

pub fn open_folder(i: &Instance) {
    let path = i.game_dir();
    let _ = std::fs::create_dir_all(&path);
    let _ = open::that_detached(path);
}

// ---------- New instance ----------

type After = Box<dyn FnOnce(&mut App, Option<Instance>) + Send>;
type Slot = std::sync::Arc<std::sync::Mutex<Option<Vec<String>>>>;

pub struct NewInstance {
    name: String,
    vex: bool,
    mc: String,
    loader: String,
    all: Option<Vec<String>>,
    slot: Option<Slot>,
    /// Which versions each loader supports (fetched in the background; last run's copy until then).
    support: crate::loaders::Support,
    support_slot: Option<std::sync::Arc<std::sync::Mutex<Option<crate::loaders::Support>>>>,
    /// From the Browse install popup: only versions the project supports, and what to do after.
    pub only: Option<Vec<String>>,
    /// From Browse when installing a mod: the loaders the mod is made for (the others are grayed out).
    pub allowed: Option<Vec<String>>,
    pub title: Option<String>,
    pub after: Option<After>,
}

impl NewInstance {
    pub fn new(after: Option<After>) -> Self {
        NewInstance { name: String::new(), vex: false, mc: String::new(), loader: "fabric".into(), all: None, slot: None, support: crate::loaders::cached(), support_slot: None, only: None, allowed: None, title: None, after }
    }

    /// The version and loader to start on (the dialog still moves off them if they can't be picked).
    pub fn prefer(&mut self, mc: String, loader: String) {
        self.mc = mc;
        self.loader = loader;
    }

    #[cfg(debug_assertions)]
    /// "vex-<loader>" starts with Install VexClient ticked.
    pub fn dev(loader: &str, mc: &str) -> Self {
        let mut n = Self::new(None);
        n.vex = loader.starts_with("vex-");
        let loader = loader.trim_start_matches("vex-");
        n.loader = loader.into();
        n.mc = mc.into();
        n
    }

    /// Why this loader can't be picked right now, or None if it can.
    fn loader_off(&self, loader: &str) -> Option<String> {
        let name = crate::loaders::name(loader);
        if self.vex && !self.vex_runs(loader, &self.mc) {
            return Some(if self.mc.is_empty() || crate::instances::vex_build_for(&self.mc).is_none() {
                format!("VexClient doesn't run on {name}")
            } else {
                format!("VexClient doesn't run on {name} for {}", self.mc)
            });
        }
        if let Some(allowed) = &self.allowed {
            if !allowed.iter().any(|a| a == loader) {
                return Some(format!("This mod isn't made for {name}"));
            }
        }
        if !self.mc.is_empty() && self.support.known() && !self.support.supports(loader, &self.mc) {
            return Some(format!("{name} doesn't support Minecraft {}", self.mc));
        }
        None
    }

    /// Why this Minecraft version can't be picked with the chosen loader, or None if it can.
    fn version_off(&self, mc: &str) -> Option<String> {
        if self.vex && !self.vex_runs(&self.loader, mc) {
            return Some(format!("VexClient doesn't run on {} for {mc}", crate::loaders::name(&self.loader)));
        }
        if self.support.known() && !self.support.supports(&self.loader, mc) {
            return Some(format!("{} doesn't support Minecraft {mc}", crate::loaders::name(&self.loader)));
        }
        None
    }

    /// Whether VexClient runs on the loader for that version (any version, when none is picked yet).
    fn vex_runs(&self, loader: &str, mc: &str) -> bool {
        if mc.is_empty() || crate::instances::vex_build_for(mc).is_none() {
            return crate::config::VEX_VERSIONS.iter().any(|b| crate::config::vex_loaders(b).contains(&loader));
        }
        crate::instances::vex_supports(mc, loader)
    }

    fn list(&self) -> Vec<String> {
        let all = self.all.clone().unwrap_or_default();
        let mut l: Vec<String> = if self.vex { all.into_iter().filter(|v| crate::config::VEX_VERSIONS.iter().any(|b| v == b || (b.starts_with("26.") && v.starts_with(&format!("{b}."))))).collect() } else { all };
        if let Some(only) = &self.only {
            l.retain(|v| only.contains(v));
        }
        l
    }
}

impl Modal for NewInstance {
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        if self.slot.is_none() {
            let slot: Slot = Default::default();
            let s2 = slot.clone();
            app.run(async move {
                let v = crate::game::releases().await.unwrap_or_else(|_| vec!["26.4.1".into(), "26.3".into(), "26.2".into(), "26.1.2".into(), "1.21.11".into()]);
                *s2.lock().unwrap() = Some(v);
                Box::new(|_: &mut App| {}) as Apply
            });
            self.slot = Some(slot);
        }
        if self.all.is_none() {
            if let Some(v) = self.slot.as_ref().and_then(|s| s.lock().unwrap().take()) {
                self.all = Some(v);
            }
        }
        if self.support_slot.is_none() {
            let slot: std::sync::Arc<std::sync::Mutex<Option<crate::loaders::Support>>> = Default::default();
            let s2 = slot.clone();
            app.run(async move {
                *s2.lock().unwrap() = Some(crate::loaders::support().await);
                Box::new(|_: &mut App| {}) as Apply
            });
            self.support_slot = Some(slot);
        }
        if let Some(s) = self.support_slot.as_ref().and_then(|s| s.lock().unwrap().take()) {
            self.support = s;
        }
        if self.vex && !self.vex_runs(&self.loader, &self.mc) {
            self.loader = "fabric".into();
        }
        if let Some(allowed) = &self.allowed {
            if !allowed.contains(&self.loader) {
                self.loader = allowed.first().cloned().unwrap_or_else(|| "fabric".into());
            }
        }
        let list = self.list();
        // Keep the picked pair valid: the newest version that works with the loader.
        if self.all.is_some() && (!list.contains(&self.mc) || self.version_off(&self.mc).is_some()) {
            self.mc = list.iter().find(|v| self.version_off(v).is_none()).or(list.first()).cloned().unwrap_or_default();
        }
        dialogs::title(ui, &match &self.title {
            Some(t) => format!("New instance for {t}"),
            None => "New instance".into(),
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            dialogs::field_label(ui, "Name");
            let w = ui.available_width();
            widgets::input(ui, &mut self.name, "My instance", w);
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            widgets::check(ui, &mut self.vex, "Install VexClient");
            ui.label(egui::RichText::new(format!("VexClient runs on {} with Fabric, Quilt, NeoForge and Forge.", crate::config::vex_range())).font(font(12.0, W::Regular)).color(MUTED));
        });
        ui.columns(2, |c| {
            c[0].spacing_mut().item_spacing.y = 6.0;
            c[1].spacing_mut().item_spacing.y = 6.0;
            dialogs::field_label(&mut c[0], "Minecraft version");
            let opts: Vec<(String, String, Option<String>)> = if self.all.is_none() {
                vec![(String::new(), "Loading…".into(), None)]
            } else if list.is_empty() {
                vec![(String::new(), "No matching version".into(), None)]
            } else {
                list.iter().map(|v| (v.clone(), v.clone(), self.version_off(v))).collect()
            };
            let w = c[0].available_width();
            widgets::dropdown_with(&mut c[0], "ni-mc", &mut self.mc, &opts, w);
            dialogs::field_label(&mut c[1], "Loader");
            let w = c[1].available_width();
            let loaders: Vec<(String, String, Option<String>)> = crate::loaders::ALL.iter().map(|(k, n)| (k.to_string(), n.to_string(), self.loader_off(k))).collect();
            widgets::dropdown_with(&mut c[1], "ni-loader", &mut self.loader, &loaders, w);
        });
        match foot(ui, &[("Cancel", Kind::Normal, true), ("Create", Kind::Primary, true)]) {
            Some(0) => {
                if let Some(f) = self.after.take() {
                    f(app, None);
                }
                false
            }
            Some(_) => {
                if self.mc.is_empty() {
                    app.toast("Pick a Minecraft version", true);
                    return true;
                }
                if let Some(why) = self.loader_off(&self.loader).or_else(|| self.version_off(&self.mc)) {
                    app.toast(why, true);
                    return true;
                }
                let name = if self.name.trim().is_empty() { format!("{} {}", if self.vex { "VexClient" } else { "Minecraft" }, self.mc) } else { self.name.trim().to_string() };
                match instances::create(&name, &self.mc, &self.loader, "", self.vex) {
                    Ok(inst) => {
                        app.refresh();
                        if let Some(f) = self.after.take() {
                            f(app, Some(inst));
                        } else {
                            app.open_instance(&inst.id, "overview", Page::Library);
                        }
                        false
                    }
                    Err(e) => {
                        app.toast(format!("{e:#}"), true);
                        true
                    }
                }
            }
            None => true,
        }
    }
}

// ---------- cover picker ----------

pub struct CoverPicker {
    id: String,
    name: String,
    with_name: bool,
}

impl CoverPicker {
    pub fn new(id: &str, with_name: bool) -> Self {
        CoverPicker { id: id.into(), name: String::new(), with_name }
    }
}

impl Modal for CoverPicker {
    fn width(&self) -> f32 {
        560.0
    }
    fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let Some(i) = app.instance(&self.id).cloned() else { return false };
        if self.name.is_empty() {
            self.name = i.name.clone();
        }
        dialogs::title(ui, "Instance details");
        if self.with_name {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                dialogs::field_label(ui, "Name");
                let w = ui.available_width();
                widgets::input(ui, &mut self.name, "", w);
            });
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            dialogs::field_label(ui, "Cover image");
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 7.0 / 16.0), Sense::hover());
            if let Some(t) = covers::cover(app, &i) {
                cover_image(ui.painter(), &t, r, 10.0, 1.0, egui::Color32::WHITE);
            }
            ui.painter().rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, line2()), StrokeKind::Inside);
        });
        let all: Vec<&str> = covers::COVERS.iter().chain(covers::EXTRA.iter()).copied().collect();
        let w = ui.available_width();
        let cw = (w - 24.0) / 4.0;
        let ch = cw * 9.0 / 16.0;
        let (grid, _) = ui.allocate_exact_size(Vec2::new(w, ch * 3.0 + 16.0), Sense::hover());
        let current = if i.cover.is_empty() { covers::default_cover(&i.mc_version).to_string() } else { i.cover.clone() };
        for (n, c) in all.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(grid.left() + (n % 4) as f32 * (cw + 8.0), grid.top() + (n / 4) as f32 * (ch + 8.0)), Vec2::new(cw, ch));
            let resp = ui.interact(r, Id::new(("cov", n)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let t = ui.ctx().animate_bool_with_time_and_easing(resp.id, resp.hovered(), 0.2, crate::theme::ease_out);
            let r2 = Rect::from_center_size(r.center(), r.size() * (1.0 + 0.04 * t));
            if let Some(tex) = app.img.get(&app.br, &format!("asset:{c}")) {
                cover_image(ui.painter(), &tex, r2, 8.0, 1.0, egui::Color32::WHITE);
            }
            if current == *c {
                ui.painter().rect_stroke(r2, CornerRadius::same(8), Stroke::new(2.0, ACCENT), StrokeKind::Inside);
            }
            if resp.clicked() {
                let cover = if *c == covers::default_cover(&i.mc_version) { "" } else { c };
                set_cover(app, &self.id, cover);
            }
        }
        ui.add_space(6.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if widgets::btn(ui, "Upload your own", Some("image"), Kind::Normal, Size::Md, true).clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif"]).pick_file() {
                    upload_cover(app, &self.id, &path);
                }
            }
            if widgets::btn(ui, "Use default", None, Kind::Normal, Size::Md, true).clicked() {
                set_cover(app, &self.id, "");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.with_name && widgets::btn(ui, "Save", None, Kind::Primary, Size::Md, true).clicked() {
                    let name = if self.name.trim().is_empty() { i.name.clone() } else { self.name.trim().to_string() };
                    match instances::get(&self.id).and_then(|mut cur| {
                        cur.name = name;
                        cur.save()
                    }) {
                        Ok(()) => {
                            app.refresh();
                            app.toast("Saved", false);
                            close = true;
                        }
                        Err(e) => app.toast(format!("{e:#}"), true),
                    }
                }
                if widgets::btn(ui, "Close", None, Kind::Normal, Size::Md, true).clicked() {
                    close = true;
                }
            });
        });
        !close
    }
}

fn set_cover(app: &mut App, id: &str, cover: &str) {
    match instances::get(id).and_then(|mut i| crate::worlds::set_cover(&mut i, cover)) {
        Ok(()) => app.refresh(),
        Err(e) => app.toast(format!("{e:#}"), true),
    }
}

pub fn upload_cover(app: &mut App, id: &str, path: &std::path::Path) {
    use base64::Engine;
    let Ok(bytes) = std::fs::read(path) else { return app.toast("Couldn't read that picture", true) };
    if bytes.len() > 15 * 1048576 {
        return app.toast("That picture is over 15 MB", true);
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
    let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
    match instances::get(id).and_then(|mut i| crate::worlds::upload_cover(&mut i, &ext, &data)) {
        Ok(()) => {
            app.img.forget_prefix(&format!("cover:{id}|"));
            app.refresh();
            app.toast("Cover updated", false);
        }
        Err(e) => app.toast(format!("{e:#}"), true),
    }
}
