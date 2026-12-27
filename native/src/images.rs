//! Pictures: the ones built into the exe, ones from the web (Modrinth icons, player heads) and local files.
//! Everything is decoded off the UI thread and turned into a texture the first frame after.

use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub fn asset(name: &str) -> Option<&'static [u8]> {
    ASSETS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

enum Slot {
    Loading,
    Ready(TextureHandle),
    Failed,
}

type Loaded = Arc<Mutex<Vec<(String, Option<ColorImage>, bool)>>>;

/// Decodes and shrinks to fit `max` pixels on the long side (screenshot thumbnails, big covers).
pub fn decode_max(bytes: &[u8], max: u32) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width().max(img.height()) > max { img.resize(max, max, image::imageops::FilterType::Triangle) } else { img };
    let img = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

pub struct Images {
    map: HashMap<String, Slot>,
    done: Loaded,
}

impl Default for Images {
    fn default() -> Self {
        Images { map: HashMap::new(), done: Arc::new(Mutex::new(Vec::new())) }
    }
}

pub fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

/// A blurred copy, for Modrinth card banners (CSS `filter: blur(18px)`).
pub fn decode_blurred(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = img.thumbnail(64, 64).blur(5.0).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw()))
}

/// The window background as seen through frosted glass (backdrop-filter: blur(14px)).
pub fn decode_frost(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = img.thumbnail(200, 200).blur(2.2).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw()))
}

impl Images {
    pub fn get_frost(&mut self, br: &crate::bridge::Bridge, key: &str, load: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) -> Option<TextureHandle> {
        match self.map.get(key) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(_) => return None,
            None => {}
        }
        self.map.insert(key.to_string(), Slot::Loading);
        let done = self.done.clone();
        let key = key.to_string();
        let ctx = br.ctx.clone();
        br.rt.spawn_blocking(move || {
            let img = load().ok().and_then(|b| decode_frost(&b));
            done.lock().unwrap().push((key, img, false));
            ctx.request_repaint();
        });
        None
    }

    /// Turns finished decodes into textures. Call once per frame.
    pub fn pump(&mut self, ctx: &egui::Context) {
        let done: Vec<_> = std::mem::take(&mut *self.done.lock().unwrap());
        for (key, img, nearest) in done {
            let slot = match img {
                Some(img) => {
                    let opts = if nearest { TextureOptions::NEAREST } else { TextureOptions::LINEAR };
                    Slot::Ready(ctx.load_texture(key.clone(), img, opts))
                }
                None => Slot::Failed,
            };
            self.map.insert(key, slot);
        }
    }

    pub fn failed(&self, key: &str) -> bool {
        matches!(self.map.get(key), Some(Slot::Failed))
    }

    /// `key` is "asset:<path in ui/>", an https URL, or anything else with a `load` given to `get_with`.
    pub fn get(&mut self, br: &crate::bridge::Bridge, key: &str) -> Option<TextureHandle> {
        let k = key.to_string();
        if let Some(name) = key.strip_prefix("asset:") {
            let name = name.to_string();
            let nearest = name.starts_with("capes/");
            return self.get_with(br, &k, nearest, move || asset(&name).map(|b| b.to_vec()).ok_or_else(|| "missing".into()));
        }
        if key.starts_with("https://") || key.starts_with("http://") {
            let url = key.to_string();
            let nearest = url.contains("mc-heads.net") || url.contains("textures.minecraft.net");
            return self.get_async(br, &k, nearest, false, url);
        }
        None
    }

    /// A web picture shown blurred.
    pub fn get_blurred(&mut self, br: &crate::bridge::Bridge, url: &str) -> Option<TextureHandle> {
        let k = format!("blur:{url}");
        self.get_async(br, &k, false, true, url.to_string())
    }

    fn get_async(&mut self, br: &crate::bridge::Bridge, key: &str, nearest: bool, blur: bool, url: String) -> Option<TextureHandle> {
        match self.map.get(key) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(_) => return None,
            None => {}
        }
        self.map.insert(key.to_string(), Slot::Loading);
        let done = self.done.clone();
        let key = key.to_string();
        let ctx = br.ctx.clone();
        br.rt.spawn(async move {
            let bytes = async {
                let r = crate::net::client().get(&url).timeout(std::time::Duration::from_secs(20)).send().await.ok()?;
                if !r.status().is_success() {
                    return None;
                }
                r.bytes().await.ok()
            }
            .await;
            let img = tokio::task::spawn_blocking(move || bytes.and_then(|b| if blur { decode_blurred(&b) } else { decode(&b) })).await.ok().flatten();
            done.lock().unwrap().push((key, img, nearest));
            ctx.request_repaint();
        });
        None
    }

    /// Loads bytes with `load` on a background thread the first time `key` is asked for.
    pub fn get_with(&mut self, br: &crate::bridge::Bridge, key: &str, nearest: bool, load: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) -> Option<TextureHandle> {
        self.get_with_max(br, key, nearest, 1920, load)
    }

    pub fn get_with_max(&mut self, br: &crate::bridge::Bridge, key: &str, nearest: bool, max: u32, load: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) -> Option<TextureHandle> {
        match self.map.get(key) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(_) => return None,
            None => {}
        }
        self.map.insert(key.to_string(), Slot::Loading);
        let done = self.done.clone();
        let key = key.to_string();
        let ctx = br.ctx.clone();
        br.rt.spawn_blocking(move || {
            let img = load().ok().and_then(|b| decode_max(&b, max));
            done.lock().unwrap().push((key, img, nearest));
            ctx.request_repaint();
        });
        None
    }

    /// Forget a picture so it is loaded again (a cover that changed).
    pub fn forget(&mut self, key: &str) {
        self.map.remove(key);
    }

    pub fn forget_prefix(&mut self, prefix: &str) {
        self.map.retain(|k, _| !k.starts_with(prefix));
    }
}

/// Decodes a `data:image/...;base64,` URL's bytes.
pub fn data_url_bytes(url: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let b64 = url.split_once("base64,").map(|(_, b)| b).ok_or("not a data url")?;
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| e.to_string())
}
