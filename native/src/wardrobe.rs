//! Wardrobe: coins, every cosmetic, buy / equip / take off. Capes show their front (animated ones play
//! their frames); hats, wings and pets get a 3D preview that moves while hovered.

use crate::app::{Apply, App};
use crate::auth::Account;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, hover_t, Kind, Size};
use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};
use serde_json::{json, Value};

const LOCAL_CAPES: [&str; 8] = ["vexplus_gold", "vexplus_frost", "vexplus_midnight", "cape_pizza", "cape_rubber_duck", "cape_starry_night", "cape_aurora", "cape_disco_ball"];

fn cape_anim(id: &str) -> Option<(u32, u32)> {
    match id {
        "cape_aurora" => Some((12, 140)),
        "cape_disco_ball" => Some((8, 160)),
        "cape_rubber_duck" => Some((12, 150)),
        "cape_starry_night" => Some((8, 220)),
        _ => None,
    }
}

#[derive(Default)]
pub struct WardState {
    data: Option<Value>,
    data_acc: String,
    error: String,
    offline: bool,
    loading: bool,
    tab: String,
    own: String,
    q: String,
    shown_at: f64,
    models_loading: bool,
    hover: Option<(String, f64)>,
}

#[derive(Clone)]
struct Item {
    id: String,
    kind: String,
    name: String,
    desc: String,
    price: Option<i64>,
    free: bool,
    owned: bool,
    vex_plus: bool,
    image: String,
    unknown: bool,
}

fn title_case(id: &str) -> String {
    let s = id.trim_start_matches("cape_").trim_start_matches("vexplus_").replace('_', " ");
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The signed-in Microsoft account, refreshed if its token ran out.
async fn ward_account() -> anyhow::Result<Account> {
    let cfg = crate::config::Config::load();
    let accounts = crate::auth::load_accounts();
    let acc = accounts.iter().find(|a| a.id == cfg.selected_account).or_else(|| accounts.first()).cloned().ok_or_else(|| anyhow::anyhow!("Add an account first"))?;
    if acc.is_offline() {
        anyhow::bail!("The Wardrobe needs a Microsoft account. Offline accounts can't use VexClient's online features.");
    }
    let fresh = crate::auth::ensure_fresh(&cfg, &acc).await?;
    if fresh.access_token != acc.access_token {
        let _ = crate::auth::upsert(fresh.clone());
    }
    Ok(fresh)
}

async fn svc(method: &'static str, data: Value) -> anyhow::Result<Value> {
    let acc = ward_account().await?;
    crate::vexsvc::request(&acc, method, data).await
}

impl App {
    pub fn wardrobe_open(&mut self) {
        if self.ward.tab.is_empty() {
            self.ward.tab = "all".into();
            self.ward.own = "all".into();
        }
        if self.cosmetics.is_none() && !self.ward.models_loading {
            self.ward.models_loading = true;
            self.run_blocking(|| {
                let r = crate::gl3d::Renderer::load();
                Box::new(move |a: &mut App| a.cosmetics = r) as Apply
            });
        }
        self.ward_load(false);
    }

    /// The server says coins or cosmetics changed (bought on the website, say).
    pub fn wardrobe_changed(&mut self) {
        if self.ward.data.is_some() {
            self.ward_load(true);
        }
    }

    fn ward_load(&mut self, force: bool) {
        let Some(acc) = self.account().cloned() else { return };
        if acc.is_offline() {
            self.ward.data = None;
            self.ward.offline = true;
            self.ward.error.clear();
            return;
        }
        self.ward.offline = false;
        if self.ward.data.is_some() && !force && self.ward.data_acc == acc.id {
            return;
        }
        if self.ward.loading {
            return;
        }
        self.ward.loading = true;
        self.ward.error.clear();
        self.run(async move {
            let r = svc("cosmetics_get", Value::Null).await;
            Box::new(move |a: &mut App| {
                a.ward.loading = false;
                match r {
                    Ok(d) => {
                        if a.ward.data.is_none() {
                            a.ward.shown_at = a.now();
                        }
                        a.ward.data = Some(d);
                        a.ward.data_acc = acc.id;
                    }
                    Err(e) => {
                        a.ward.error = if e.to_string() == "Unknown method" {
                            "The Wardrobe shop isn't configured on the VexClient server yet. Cosmetics are unavailable right now.".into()
                        } else {
                            format!("{e:#}")
                        };
                    }
                }
            }) as Apply
        });
    }

    fn ward_items(&self) -> Vec<Item> {
        #[cfg(debug_assertions)]
        if self.ward.data.is_none() && std::env::var("VEX_DEV_MODELS").is_ok() {
            if let Some(c) = &self.cosmetics {
                let mut ids = c.ids();
                ids.sort();
                return ids.into_iter().map(|(id, kind)| Item { name: title_case(&id), id, kind, desc: String::new(), price: Some(500), free: false, owned: false, vex_plus: false, image: String::new(), unknown: false }).collect();
            }
        }
        let Some(d) = &self.ward.data else {
            return LOCAL_CAPES.iter().map(|id| Item { id: id.to_string(), kind: "cape".into(), name: title_case(id), desc: String::new(), price: None, free: false, owned: false, vex_plus: id.starts_with("vexplus"), image: String::new(), unknown: true }).collect();
        };
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let mut out: Vec<Item> = d["capes"].as_array().into_iter().flatten().map(|c| Item { id: s(c, "id"), kind: "cape".into(), name: s(c, "name"), desc: s(c, "description"), price: c["priceCoins"].as_i64(), free: c["free"].as_bool().unwrap_or(false), owned: c["unlocked"].as_bool().unwrap_or(false), vex_plus: c["vexPlus"].as_bool().unwrap_or(false), image: s(c, "image"), unknown: false }).collect();
        out.extend(d["items"].as_array().into_iter().flatten().map(|c| Item { id: s(c, "id"), kind: s(c, "kind"), name: s(c, "name"), desc: s(c, "description"), price: c["priceCoins"].as_i64(), free: c["free"].as_bool().unwrap_or(false), owned: c["unlocked"].as_bool().unwrap_or(false), vex_plus: false, image: String::new(), unknown: false }));
        out
    }

    fn equipped_slot(&self, it: &Item) -> Option<&'static str> {
        let o = &self.ward.data.as_ref()?["outfit"];
        let is = |k: &str| o[k].as_str() == Some(it.id.as_str());
        match it.kind.as_str() {
            "pet" if is("pet") => Some("pet"),
            "pet" if is("pet2") => Some("pet2"),
            "cape" if is("cape") => Some("cape"),
            "hat" if is("hat") => Some("hat"),
            "wings" if is("wings") => Some("wings"),
            _ => None,
        }
    }

    fn coins(&self) -> i64 {
        self.ward.data.as_ref().and_then(|d| d["coins"].as_i64()).unwrap_or(0)
    }

    fn open_store(&mut self) {
        self.run(async move {
            let r = async {
                let link = svc("store_link", Value::Null).await?;
                let url = link["url"].as_str().ok_or_else(|| anyhow::anyhow!("The store didn't send a link"))?.to_string();
                if !url.starts_with("https://") {
                    anyhow::bail!("The store sent a bad link");
                }
                open::that_detached(url)?;
                Ok(())
            }
            .await;
            Box::new(move |a: &mut App| match r {
                Ok(()) => a.toast("The VexClient store is opening in your browser", false),
                Err(e) => a.toast(format!("{e:#}"), true),
            }) as Apply
        });
    }

    fn buy(&mut self, it: Item) {
        let coins = self.coins();
        let price = it.price.unwrap_or(0);
        if price > coins {
            return self.confirm(&format!("Not enough coins for {}", it.name), &format!("It costs {} coins and you have {}. Get more coins in the VexClient store?", fmt_int(price), fmt_int(coins)), "Open the store", false, |a| a.open_store());
        }
        self.confirm(&format!("Buy {}?", it.name), &format!("{} coins. You'll have {} left.", fmt_int(price), fmt_int(coins - price)), &format!("Buy for {}", fmt_int(price)), false, move |a| {
            let (id, name) = (it.id.clone(), it.name.clone());
            a.run(async move {
                let r = svc("cosmetics_buy", json!({ "id": id })).await;
                Box::new(move |a: &mut App| match r {
                    Ok(_) => {
                        a.note(format!("Bought {name}"), false);
                        a.toast(format!("{name} is yours"), false);
                        a.ward_load(true);
                    }
                    Err(e) => a.toast(format!("{e:#}"), true),
                }) as Apply
            });
        });
    }

    fn equip(&mut self, it: Item, on: bool) {
        let mut slot = it.kind.clone();
        if it.kind == "pet" {
            let cur = self.ward.data.as_ref().and_then(|d| d["outfit"]["pet"].as_str().map(String::from)).unwrap_or_default();
            slot = if on { if !cur.is_empty() && cur != it.id { "pet2".into() } else { "pet".into() } } else { self.equipped_slot(&it).unwrap_or("pet").to_string() };
        }
        let id = if on { it.id.clone() } else { String::new() };
        let name = it.name.clone();
        // A cape and wings don't go together: wearing one takes the other off.
        let other = match it.kind.as_str() {
            "cape" if on => Some("wings"),
            "wings" if on => Some("cape"),
            _ => None,
        };
        let other = other.filter(|k| self.ward.data.as_ref().and_then(|d| d["outfit"][*k].as_str()).map(|s| !s.is_empty()).unwrap_or(false));
        let other_name = other.and_then(|k| {
            let cur = self.ward.data.as_ref()?["outfit"][k].as_str()?.to_string();
            self.ward_items().into_iter().find(|i| i.id == cur).map(|i| i.name)
        });
        self.run(async move {
            let r = async {
                if let Some(k) = other {
                    svc("cosmetics_equip", json!({ "slot": k, "id": "" })).await?;
                }
                svc("cosmetics_equip", json!({ "slot": slot, "id": id })).await
            }
            .await;
            Box::new(move |a: &mut App| match r {
                Ok(_) => {
                    let msg = match (&other_name, on) {
                        (Some(o), true) => format!("Wearing {name} (took off {o})"),
                        (None, true) => format!("Wearing {name}"),
                        _ => format!("Took off {name}"),
                    };
                    a.toast(msg, false);
                    a.ward_load(true);
                }
                Err(e) => a.toast(format!("{e:#}"), true),
            }) as Apply
        });
    }

    pub fn wardrobe_page(&mut self, ui: &mut Ui) {
        if self.ward.tab.is_empty() {
            self.wardrobe_open();
        }
        // follow account switches
        if let Some(acc) = self.account() {
            let off = acc.is_offline();
            if off != self.ward.offline || (!off && !self.ward.loading && self.ward.data.is_some() && self.ward.data_acc != acc.id) {
                self.ward_load(true);
            }
        }
        let area = ui.max_rect();
        let inner = Rect::from_min_max(area.min + Vec2::new(34.0, 16.0), area.max - Vec2::new(34.0, 0.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.y = 0.0;
        let have = self.ward.data.is_some();
        ui.horizontal(|ui| {
            crate::library::page_head(ui, "Wardrobe", "Every VexClient cosmetic. Buy them with coins and wear them in game.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if widgets::btn(ui, "Get coins", Some("plus"), Kind::Primary, Size::Md, true).clicked() {
                    self.open_store();
                }
                let n = if have { fmt_int(self.coins()) } else { "–".into() };
                coins_pill(ui, &n, have);
            });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if let Some(t) = widgets::ul_tabs(ui, "ward-tabs", &[("all", "All"), ("cape", "Capes"), ("hat", "Hats"), ("wings", "Wings"), ("pet", "Pets")], &self.ward.tab.clone(), 6.0) {
                self.ward.tab = t;
                self.ward.shown_at = self.now();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::search(ui, &mut self.ward.q, "Search cosmetics", 210.0, 34.0);
                if let Some(o) = widgets::chips(ui, "ward-own", &[("all", "All"), ("owned", "Owned"), ("locked", "Not owned")], &self.ward.own.clone()) {
                    self.ward.own = o;
                    self.ward.shown_at = self.now();
                }
            });
        });
        let y = ui.cursor().min.y + 2.0;
        ui.painter().hline(inner.x_range(), y, Stroke::new(1.0, line()));
        ui.add_space(18.0);
        // banner
        if self.ward.offline {
            ward_banner(ui, "Sign in with a Microsoft account to see your coins, which cosmetics you own, and to buy them. Offline accounts can't use VexClient's online features.", false, None);
        } else if !self.ward.error.is_empty() {
            let e = format!("Couldn't load your cosmetics: {}", self.ward.error);
            if ward_banner(ui, &e, true, Some("Try again")) {
                self.ward_load(true);
            }
        } else if self.ward.loading && !have {
            ward_banner(ui, "Loading your cosmetics…", false, None);
        }
        let q = self.ward.q.trim().to_lowercase();
        let (tab, own) = (self.ward.tab.clone(), self.ward.own.clone());
        let list: Vec<Item> = self.ward_items().into_iter().filter(|it| (tab == "all" || it.kind == tab) && (own == "all" || (own == "owned") == it.owned) && (q.is_empty() || it.name.to_lowercase().contains(&q) || it.desc.to_lowercase().contains(&q))).collect();
        egui::ScrollArea::vertical().id_salt("ward-scroll").auto_shrink([false, false]).show(ui, |ui| {
            if list.is_empty() {
                if !self.ward.loading {
                    crate::instance::empty(ui, "Nothing here.");
                }
                return;
            }
            let w = ui.available_width();
            let cols = ((w + 14.0) / (190.0 + 14.0)).floor().max(1.0) as usize;
            let cw = (w - 14.0 * (cols as f32 - 1.0)) / cols as f32;
            let ch = 268.0;
            let rows = list.len().div_ceil(cols);
            let (grid, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * (ch + 14.0) - 14.0), Sense::hover());
            let age = (self.now() - self.ward.shown_at) as f32;
            let mut hovered_any = None;
            for (n, it) in list.iter().enumerate() {
                let a = ease_out((age - n as f32 * 0.025) / 0.35);
                let r = Rect::from_min_size(Pos2::new(grid.left() + (n % cols) as f32 * (cw + 14.0), grid.top() + (n / cols) as f32 * (ch + 14.0) + (1.0 - a) * 8.0), Vec2::new(cw, ch));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                if self.ward_card(ui, r, it, a) {
                    hovered_any = Some(it.id.clone());
                }
            }
            match (&hovered_any, &self.ward.hover) {
                (Some(h), Some((cur, _))) if h == cur => {}
                (Some(h), _) => self.ward.hover = Some((h.clone(), self.now())),
                (None, _) => self.ward.hover = None,
            }
            if age < 1.2 || self.ward.hover.is_some() {
                ui.ctx().request_repaint();
            } else {
                // animated capes
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
            }
            ui.add_space(30.0);
        });
    }

    /// One `.cape` card; returns whether it's hovered.
    fn ward_card(&mut self, ui: &mut Ui, r: Rect, it: &Item, alpha: f32) -> bool {
        let resp = ui.interact(r, Id::new(("ward", &it.id)), Sense::hover());
        if !it.desc.is_empty() {
            resp.clone().on_hover_text(&it.desc);
        }
        let t = hover_t(ui, resp.id, resp.hovered());
        let slot = self.equipped_slot(it);
        let locked = !(it.owned || it.unknown);
        let p = ui.painter().clone();
        let fade = |c: egui::Color32| c.gamma_multiply(alpha);
        let border = if slot.is_some() { rgba(47, 207, 124, 0.55) } else { lerp_color(line(), rgba(151, 211, 247, 0.55), t) };
        p.rect(r, CornerRadius::same(12), fade(lerp_color(CARD, CARD_H, t)), Stroke::new(1.0, fade(border)), StrokeKind::Inside);
        // art
        let dim = if locked { 0.8 } else { 1.0 };
        if it.kind == "cape" {
            let ar = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 16.0 + 75.0), Vec2::new(80.0, 128.0) * (1.0 + 0.05 * t));
            let key = match cape_anim(&it.id) {
                Some((frames, ms)) => {
                    let f = ((self.now() * 1000.0) as u64 / ms as u64) % frames as u64;
                    format!("asset:capes/{}_{f}.png", it.id)
                }
                None if LOCAL_CAPES.contains(&it.id.as_str()) => format!("asset:capes/{}.png", it.id),
                None => it.image.clone(),
            };
            let tex = if key.is_empty() { None } else { self.img.get(&self.br, &key) }.or_else(|| if it.image.is_empty() { None } else { self.img.get(&self.br, &it.image) });
            shadow(&p, ar, 3.0, 10.0, 24.0, black(0.45 * alpha));
            match tex {
                Some(tex) => {
                    // the front of a 64×32 cape texture is 10×16 at (1,1)
                    let uv = Rect::from_min_size(Pos2::new(1.0 / 64.0, 1.0 / 32.0), Vec2::new(10.0 / 64.0, 16.0 / 32.0));
                    p.add(egui::epaint::RectShape::filled(ar, CornerRadius::same(3), fade(white(dim))).with_texture(tex.id(), uv));
                }
                None => {
                    p.rect_filled(ar, CornerRadius::same(3), fade(rgb(0x22, 0x2a, 0x36)));
                }
            }
        } else {
            let kr = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 16.0 + 75.0), Vec2::new(120.0, 150.0));
            let (c0, ic_col) = match it.kind.as_str() {
                "wings" => ((180, 90, 255), rgb(0xdc, 0xb8, 0xff)),
                "pet" => ((47, 207, 124), rgb(0xa6, 0xf0, 0xc8)),
                _ => ((151, 211, 247), rgb(0xbf, 0xe6, 0xfc)),
            };
            radial(&p, kr, 12.0, c0, alpha * dim);
            let has3d = self.cosmetics.as_ref().map(|c| c.has(&it.id)).unwrap_or(false);
            let drew = if has3d {
                let (tm, spin) = match &self.ward.hover {
                    Some((h, since)) if *h == it.id => {
                        let s = (self.now() - since) as f32;
                        (0.8 + s, (s * 0.9).sin() * 40.0)
                    }
                    _ => (0.8, 0.0),
                };
                let clip = ui.clip_rect().intersect(kr);
                let mut cu = ui.new_child(UiBuilder::new().max_rect(kr));
                cu.set_clip_rect(clip);
                self.cosmetics.as_ref().map(|c| c.paint(&cu, kr, &it.id, tm, spin)).unwrap_or(false)
            } else {
                false
            };
            if !drew {
                let icon = match it.kind.as_str() {
                    "wings" => "wings",
                    "pet" => "pet",
                    _ => "hat",
                };
                let s = 1.0 + 0.06 * t;
                icons::paint_w(&p, icon, kr.center(), 54.0 * s, fade(ic_col), 1.4);
            }
        }
        // tags
        let (tag, kind) = if it.unknown {
            (if it.vex_plus { "Vex+" } else { "" }, widgets::Badge::Ms)
        } else if slot.is_some() {
            ("Equipped", widgets::Badge::Ok)
        } else if it.owned {
            (if it.free { "Free" } else { "Owned" }, widgets::Badge::Plain)
        } else if it.vex_plus {
            ("Vex+", widgets::Badge::Ms)
        } else {
            ("", widgets::Badge::Plain)
        };
        if !tag.is_empty() {
            widgets::badge(&p, Pos2::new(r.right() - 10.0, r.top() + 10.0), true, tag, kind);
        }
        let ny = r.top() + 16.0 + 150.0 + 10.0;
        let name = widgets::ellipsize(&p, &it.name, &font(13.0, W::Semi), r.width() - 20.0);
        p.text(Pos2::new(r.center().x, ny), Align2::CENTER_TOP, name, font(13.0, W::Semi), fade(FG));
        let kname = match it.kind.as_str() {
            "cape" => "Cape",
            "hat" => "Hat",
            "wings" => "Wings",
            "pet" => "Pet",
            _ => "",
        };
        let side = match slot {
            Some("pet2") => " · right shoulder",
            Some("pet") => " · left shoulder",
            _ => "",
        };
        p.text(Pos2::new(r.center().x, ny + 20.0), Align2::CENTER_TOP, format!("{kname}{side}"), font(11.0, W::Regular), fade(MUTED));
        // action row
        let row = Rect::from_center_size(Pos2::new(r.center().x, r.bottom() - 14.0 - 15.0), Vec2::new(r.width() - 20.0, 30.0));
        let mut au = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        au.multiply_opacity(alpha);
        if it.unknown {
        } else if slot.is_some() {
            centered(&mut au, row, 90.0, |ui| {
                if widgets::btn(ui, "Take off", None, Kind::Normal, Size::Sm, true).clicked() {
                    self.equip(it.clone(), false);
                }
            });
        } else if it.owned {
            centered(&mut au, row, 64.0, |ui| {
                if widgets::btn(ui, "Equip", None, Kind::Primary, Size::Sm, true).clicked() {
                    self.equip(it.clone(), true);
                }
            });
        } else if it.vex_plus {
            p.text(row.center(), Align2::CENTER_CENTER, "Vex+ members only", font(12.0, W::Regular), fade(MUTED));
        } else if let Some(price) = it.price {
            let short = price - self.coins();
            let label = if short > 0 { "Get coins" } else { "Buy" };
            let pg = p.layout_no_wrap(fmt_int(price), font(13.0, W::Bold), rgb(0xff, 0xd7, 0x6a));
            let bw = p.layout_no_wrap(label.into(), font(12.0, W::Semi), FG).size().x + 24.0;
            let total = 13.0 + 6.0 + pg.size().x + 10.0 + bw;
            let x0 = row.center().x - total / 2.0;
            coin(&p, Pos2::new(x0 + 6.5, row.center().y), 6.5, alpha);
            p.galley_with_override_text_color(Pos2::new(x0 + 19.0, row.center().y - pg.size().y / 2.0), pg.clone(), fade(rgb(0xff, 0xd7, 0x6a)));
            let br = Rect::from_min_size(Pos2::new(x0 + 19.0 + pg.size().x + 10.0, row.center().y - 15.0), Vec2::new(bw, 30.0));
            let bresp = ui.interact(br, Id::new(("buy", &it.id)), Sense::click());
            if short > 0 {
                bresp.clone().on_hover_text(format!("You need {} more coins", fmt_int(short)));
            }
            widgets::paint_btn(ui, br, &bresp, label, None, if short > 0 { Kind::Normal } else { Kind::Primary }, font(12.0, W::Semi), 8.0, 13.0, true);
            if bresp.clicked() {
                self.buy(it.clone());
            }
        }
        resp.hovered()
    }
}

fn centered(ui: &mut Ui, row: Rect, w: f32, f: impl FnOnce(&mut Ui)) {
    let r = Rect::from_center_size(row.center(), Vec2::new(w, row.height()));
    let mut c = ui.new_child(UiBuilder::new().max_rect(r).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    c.horizontal_centered(f);
}

fn fmt_int(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// The gold `.coin`.
fn coin(p: &egui::Painter, c: Pos2, r: f32, alpha: f32) {
    let steps = 6;
    for k in 0..steps {
        let f = k as f32 / steps as f32;
        let col = lerp_color(rgb(0xd9, 0x94, 0x00), rgb(0xff, 0xf3, 0xb0), f);
        let rr = r * (1.0 - f * 0.75);
        let off = Vec2::new(-0.3, -0.4) * r * f;
        p.circle_filled(c + off, rr, col.gamma_multiply(alpha));
    }
    p.circle_stroke(c, r - 0.6, Stroke::new(1.2, rgba(150, 95, 0, 0.55 * alpha)));
}

fn coins_pill(ui: &mut Ui, n: &str, on: bool) {
    let g = ui.painter().layout_no_wrap(n.to_string(), font(15.0, W::Bold), FG);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 28.0 + 24.0, 38.0), Sense::hover());
    resp.on_hover_text("Your coins");
    let a = if on { 1.0 } else { 0.5 };
    let p = ui.painter();
    p.rect(r, CornerRadius::same(10), rgba(255, 196, 0, 0.08 * a), Stroke::new(1.0, rgba(255, 196, 0, 0.25 * a)), StrokeKind::Inside);
    coin(p, Pos2::new(r.left() + 14.0 + 8.0, r.center().y), 8.0, a);
    p.galley_with_override_text_color(Pos2::new(r.left() + 14.0 + 24.0, r.center().y - g.size().y / 2.0), g, FG.gamma_multiply(a));
}

/// `.kind-ic` background: a soft radial glow.
fn radial(p: &egui::Painter, r: Rect, radius: f32, (cr, cg, cb): (u8, u8, u8), alpha: f32) {
    p.rect_filled(r, CornerRadius::same(radius as u8), rgba(cr, cg, cb, 0.04 * alpha));
    let c = Pos2::new(r.center().x, r.top() + r.height() * 0.35);
    let clip = p.with_clip_rect(r.intersect(p.clip_rect()));
    let max = r.width().max(r.height()) * 0.7;
    for k in (1..=14).rev() {
        let f = k as f32 / 14.0;
        clip.circle_filled(c, max * f, rgba(cr, cg, cb, 0.022 * alpha));
    }
}

fn ward_banner(ui: &mut Ui, text: &str, bad: bool, button: Option<&str>) -> bool {
    let w = ui.available_width();
    let bw = if button.is_some() { 100.0 } else { 0.0 };
    let g = ui.painter().layout(text.to_string(), font(13.0, W::Regular), FG2, w - 60.0 - bw);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y + 28.0), Sense::hover());
    let (fill, border) = if bad { (rgba(240, 68, 79, 0.08), rgba(240, 68, 79, 0.35)) } else { (rgba(255, 194, 75, 0.07), rgba(255, 194, 75, 0.3)) };
    ui.painter().rect(r, CornerRadius::same(10), fill, Stroke::new(1.0, border), StrokeKind::Inside);
    if !bad {
        icons::paint(ui.painter(), "warn", Pos2::new(r.left() + 24.0, r.center().y), 16.0, YELLOW);
    }
    ui.painter().galley_with_override_text_color(Pos2::new(r.left() + if bad { 16.0 } else { 42.0 }, r.center().y - g.size().y / 2.0), g, FG2);
    let mut clicked = false;
    if let Some(b) = button {
        let mut bu = ui.new_child(UiBuilder::new().max_rect(r.shrink2(Vec2::new(12.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        clicked = widgets::btn(&mut bu, b, None, Kind::Normal, Size::Sm, true).clicked();
    }
    ui.add_space(16.0);
    clicked
}
