//! 3D previews of hats, wings and pets from the mod's own models, drawn straight into the window with
//! OpenGL. Same rules as the mod's CosmeticRenderer: skin pixels, y up, front -z, +x the player's left;
//! parts turn about their pivot, then their parent's; mirrored parts are a flipped copy; tinted parts take
//! the item's tint. Vertex data stays packed (i16/i8/u16/u8) until a pose is built.

use base64::Engine;
use eframe::glow::{self, HasContext};
use egui::{Rect, Ui};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Deserialize)]
struct RawFile {
    sheet: Option<f32>,
    items: Vec<RawItem>,
}

#[derive(Deserialize)]
struct RawItem {
    id: String,
    kind: String,
    tint: Option<String>,
    parts: Vec<RawPart>,
}

#[derive(Deserialize)]
struct RawPart {
    pos: String,
    nrm: String,
    uv: String,
    col: String,
    idx: String,
    anim: Option<String>,
    pivot: Option<[f32; 3]>,
    rot: Option<[f32; 3]>,
    parent: Option<i32>,
    mirror: Option<bool>,
    speed: Option<f32>,
    amount: Option<f32>,
    tint: Option<bool>,
}

struct Part {
    anim: String,
    pivot: [f32; 3],
    rot: [f32; 3],
    speed: f32,
    amount: f32,
    mirror: bool,
    parent: Option<usize>,
    pos: Vec<i16>,
    nrm: Vec<i8>,
    uv: Vec<u16>,
    col: Vec<u8>,
    idx: Vec<u16>,
}

struct Model {
    kind: String,
    parts: Vec<Part>,
}

/// One pose ready for the GPU: 11 floats a vertex (clip xyz, uv, colour, normal) and indices.
pub struct Geom {
    verts: Vec<f32>,
    idx: Vec<u32>,
}

pub struct Renderer {
    models: HashMap<String, Model>,
    sheet: f32,
    fits: Mutex<HashMap<String, f32>>,
    still: Mutex<HashMap<(String, u32, u32), Arc<Geom>>>,
    gl: Arc<Mutex<Option<GlRes>>>,
}

struct GlRes {
    prog: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    tex: glow::Texture,
}

fn b64(s: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(s).unwrap_or_default()
}

fn tinted(b: u8, rgb: u32) -> [u8; 3] {
    let k = b as f32 / 255.0 / 0.82; // the grey says how light the ribbon is there
    let ch = |sh: u32| {
        let t = (((rgb >> sh) & 255) as f32 / 255.0).max(36.0 / 255.0);
        ((t * k.min(1.0) + (k - 1.0).max(0.0) * 1.4).min(1.0) * 255.0).round() as u8
    };
    [ch(16), ch(8), ch(0)]
}

impl Renderer {
    /// Parses the embedded meshes.js. Slow-ish: run it off the UI thread.
    pub fn load() -> Option<Renderer> {
        let js = std::str::from_utf8(crate::images::asset("cosmetics/meshes.js")?).ok()?;
        let json = &js[js.find("window.VEX_MESHES")?..];
        let json = &json[json.find('{')?..json.rfind('}')? + 1];
        let raw: RawFile = serde_json::from_str(json).map_err(|e| eprintln!("meshes: {e}")).ok()?;
        let d2r = std::f32::consts::PI / 180.0;
        let mut models = HashMap::new();
        for it in raw.items {
            let tint = it.tint.as_deref().and_then(|t| u32::from_str_radix(t.trim_start_matches('#'), 16).ok());
            let parts = it
                .parts
                .iter()
                .map(|p| {
                    let mut col = b64(&p.col);
                    if let (true, Some(t)) = (p.tint.unwrap_or(false), tint) {
                        for c in col.chunks_exact_mut(3) {
                            let n = tinted(c[2], t);
                            c.copy_from_slice(&n);
                        }
                    }
                    let r = p.rot.unwrap_or([0.0; 3]);
                    Part {
                        anim: p.anim.clone().unwrap_or_else(|| "none".into()),
                        pivot: p.pivot.unwrap_or([0.0; 3]),
                        rot: [r[0] * d2r, r[1] * d2r, r[2] * d2r],
                        speed: p.speed.unwrap_or(1.0),
                        amount: p.amount.unwrap_or(1.0),
                        mirror: p.mirror.unwrap_or(false),
                        parent: p.parent.filter(|x| *x >= 0).map(|x| x as usize),
                        pos: b64(&p.pos).chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(),
                        nrm: b64(&p.nrm).into_iter().map(|b| b as i8).collect(),
                        uv: b64(&p.uv).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(),
                        col,
                        idx: b64(&p.idx).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(),
                    }
                })
                .collect();
            models.insert(it.id, Model { kind: it.kind, parts });
        }
        Some(Renderer { models, sheet: raw.sheet.unwrap_or(680.0), fits: Mutex::new(HashMap::new()), still: Mutex::new(HashMap::new()), gl: Arc::new(Mutex::new(None)) })
    }

    #[cfg(debug_assertions)]
    pub fn ids(&self) -> Vec<(String, String)> {
        self.models.iter().map(|(k, m)| (k.clone(), m.kind.clone())).collect()
    }

    pub fn has(&self, id: &str) -> bool {
        self.models.contains_key(id)
    }

    /// Paints `id` into `rect`. `t`: seconds of animation; `spin`: extra yaw in degrees.
    pub fn paint(&self, ui: &Ui, rect: Rect, id: &str, t: f32, spin: f32) -> bool {
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let still = t == 0.8 && spin == 0.0;
        let key = (id.to_string(), w as u32, h as u32);
        let cached = if still { self.still.lock().unwrap().get(&key).cloned() } else { None };
        let geom = match cached {
            Some(g) => g,
            None => {
                let Some(g) = self.pose(id, w, h, t, spin).map(Arc::new) else { return false };
                if still {
                    self.still.lock().unwrap().insert(key, g.clone());
                }
                g
            }
        };
        let res = self.gl.clone();
        let atlas = crate::images::asset("cosmetics/materials.png");
        let cb = egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let mut slot = res.lock().unwrap();
            if slot.is_none() {
                *slot = unsafe { GlRes::new(gl, atlas) };
            }
            if let Some(r) = slot.as_ref() {
                unsafe { r.draw(gl, &info, &geom) };
            }
        });
        ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });
        true
    }

    fn pose(&self, id: &str, w: f32, h: f32, t: f32, spin: f32) -> Option<Geom> {
        let m = self.models.get(id)?;
        let (yaw_d, pitch_d) = match m.kind.as_str() {
            "hat" => (-32.0, 14.0),
            "pet" => (-35.0, 10.0),
            "wings" => (150.0, 8.0),
            _ => (-30.0, 10.0),
        };
        let yaw = (yaw_d + spin) * std::f32::consts::PI / 180.0;
        let pitch = pitch_d * std::f32::consts::PI / 180.0;
        let mut posed: Vec<(usize, Vec<[f32; 3]>, Vec<[f32; 3]>)> = Vec::new();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (pi, part) in m.parts.iter().enumerate() {
            for side in [1.0f32, -1.0] {
                if side < 0.0 && !part.mirror {
                    break;
                }
                let n = part.pos.len() / 3;
                let mut pts = Vec::with_capacity(n);
                let mut nrs = Vec::with_capacity(n);
                for i in 0..n {
                    let p = [part.pos[i * 3] as f32 / 100.0 * side, part.pos[i * 3 + 1] as f32 / 100.0, part.pos[i * 3 + 2] as f32 / 100.0];
                    let nv = [part.nrm[i * 3] as f32 / 127.0, part.nrm[i * 3 + 1] as f32 / 127.0, part.nrm[i * 3 + 2] as f32 / 127.0];
                    let a = jointed(p, m, pi, side, t, 0);
                    let b = jointed([p[0] + nv[0] * side * 0.05, p[1] + nv[1] * 0.05, p[2] + nv[2] * 0.05], m, pi, side, t, 0);
                    for k in 0..3 {
                        lo[k] = lo[k].min(a[k]);
                        hi[k] = hi[k].max(a[k]);
                    }
                    pts.push(a);
                    nrs.push([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
                }
                posed.push((pi, pts, nrs));
            }
        }
        if posed.is_empty() || lo[0] == f32::MAX {
            return None;
        }
        // Turn about the middle; size by the first pose so it doesn't wobble while spinning.
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let (mut r, mut ex, mut ey) = (0.01f32, 0.01f32, 0.01f32);
        for (_, pts, nrs) in posed.iter_mut() {
            for (p, nv) in pts.iter_mut().zip(nrs.iter_mut()) {
                let mut v = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
                rot_y(&mut v, yaw);
                rot_x(&mut v, pitch);
                rot_y(nv, yaw);
                rot_x(nv, pitch);
                *p = v;
                r = r.max((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
                ex = ex.max(v[0].abs());
                ey = ey.max(v[1].abs());
            }
        }
        let k = *self.fits.lock().unwrap().entry(id.to_string()).or_insert_with(|| ((0.88 * w / h / ex).min(0.88 / ey) * 0.82).max((0.97 / r).min(0.97 * w / h / r)));
        let (kx, ky, dz) = (k * (h / w), k, r * 2.0);
        let mut verts = Vec::new();
        let mut idx = Vec::new();
        for (pi, pts, nrs) in &posed {
            let part = &m.parts[*pi];
            let base = (verts.len() / 11) as u32;
            for i in 0..pts.len() {
                let p = pts[i];
                verts.extend_from_slice(&[p[0] * kx, p[1] * ky, (p[2] + r) / dz * 1.8 - 0.9]);
                verts.extend_from_slice(&[part.uv[i * 2] as f32 / 8.0 / self.sheet, part.uv[i * 2 + 1] as f32 / 8.0 / self.sheet]);
                verts.extend_from_slice(&[part.col[i * 3] as f32 / 255.0, part.col[i * 3 + 1] as f32 / 255.0, part.col[i * 3 + 2] as f32 / 255.0]);
                verts.extend_from_slice(&nrs[i]);
            }
            idx.extend(part.idx.iter().map(|x| base + *x as u32));
        }
        Some(Geom { verts, idx })
    }
}

fn rot_x(d: &mut [f32; 3], a: f32) {
    let (s, c) = a.sin_cos();
    let (y, z) = (d[1], d[2]);
    d[1] = y * c - z * s;
    d[2] = y * s + z * c;
}
fn rot_y(d: &mut [f32; 3], a: f32) {
    let (s, c) = a.sin_cos();
    let (x, z) = (d[0], d[2]);
    d[0] = x * c - z * s;
    d[2] = x * s + z * c;
}
fn rot_z(d: &mut [f32; 3], a: f32) {
    let (s, c) = a.sin_cos();
    let (x, y) = (d[0], d[1]);
    d[0] = x * c - y * s;
    d[1] = x * s + y * c;
}

/// The mod's part animations, standing still (no walking).
fn jointed(p: [f32; 3], m: &Model, pi: usize, side: f32, t: f32, depth: u8) -> [f32; 3] {
    let part = &m.parts[pi];
    let (px, py, pz) = (part.pivot[0] * side, part.pivot[1], part.pivot[2]);
    let mut d = [p[0] - px, p[1] - py, p[2] - pz];
    let (sp, am) = (part.speed, part.amount);
    let sin = f32::sin;
    match part.anim.as_str() {
        "bob" => d[1] += sin(t * 2.2) * 0.35,
        "wingInner" => {
            rot_y(&mut d, sin(t * 2.2) * 0.16 * side);
            rot_z(&mut d, sin(t * 2.2) * 0.1 * side);
        }
        "wingOuter" => {
            rot_y(&mut d, sin(t * 2.2 - 0.7) * 0.24 * side);
            rot_z(&mut d, sin(t * 2.2 - 0.7) * 0.08 * side);
        }
        "wing" => rot_y(&mut d, (0.15 + sin(t * 2.4) * 0.15) * side),
        "flap" => rot_z(&mut d, (0.25 + sin(t * 8.0) * 0.55) * side),
        "tail" => rot_y(&mut d, sin(t * 3.0) * 0.35),
        "head" => {
            rot_y(&mut d, sin(t * 0.45) * 0.35);
            rot_x(&mut d, sin(t * 1.3) * 0.06);
        }
        "peck" => {
            let c = t % 3.2;
            rot_y(&mut d, sin(t * 0.6) * 0.3);
            rot_x(&mut d, if c < 0.5 { -sin(c / 0.5 * std::f32::consts::PI) * 0.7 } else { 0.0 });
        }
        "ear" => {
            rot_x(&mut d, sin(t * 2.3) * 0.08);
            rot_z(&mut d, if t % 2.9 < 0.15 { 0.25 * side } else { 0.0 });
        }
        "flipper" => rot_z(&mut d, (0.1 + sin(t * 1.5) * 0.05) * side),
        "spin" => rot_y(&mut d, t * 1.6 * sp * side),
        "orbit" => {
            let a = t * 1.4 * sp;
            d[0] += sin(a) * 1.5 * am * side;
            d[1] += sin(a * 2.0) * 0.3 * am;
            d[2] += (a.cos() - 1.0) * 1.5 * am;
        }
        "sway" => rot_z(&mut d, sin(t * 1.8 * sp) * 0.18 * am * side),
        "pulse" => {
            let k = 1.0 + sin(t * 3.0 * sp) * 0.06 * am;
            d = [d[0] * k, d[1] * k, d[2] * k];
        }
        "float" => {
            d[1] += sin(t * 1.5 * sp) * 0.5 * am;
            rot_z(&mut d, sin(t * 0.9 * sp) * 0.06 * am * side);
            rot_x(&mut d, (t * 1.1 * sp).cos() * 0.05 * am);
        }
        "flutter" => rot_y(&mut d, (0.2 + sin(t * 18.0 * sp) * 0.45) * am * side),
        "wag" => rot_y(&mut d, sin(t * 9.0 * sp) * 0.5 * am),
        _ => {}
    }
    rot_x(&mut d, part.rot[0]);
    rot_y(&mut d, part.rot[1] * side);
    rot_z(&mut d, part.rot[2] * side);
    let q = [px + d[0], py + d[1], pz + d[2]];
    match part.parent {
        Some(pp) if pp < m.parts.len() && depth < 16 => jointed(q, m, pp, side, t, depth + 1),
        _ => q,
    }
}

impl GlRes {
    unsafe fn new(gl: &glow::Context, atlas: Option<&[u8]>) -> Option<GlRes> {
        unsafe {
            let sv = egui_glow::ShaderVersion::get(gl);
            let new = sv.is_new_shader_interface();
            let (a, vo, fi, fo, tx, out) = if new { ("in", "out", "in", "out vec4 outColor;", "texture", "outColor") } else { ("attribute", "varying", "varying", "", "texture2D", "gl_FragColor") };
            let prec = if sv.is_embedded() { "precision mediump float;\n" } else { "" };
            let vs = format!(
                "{}{prec}{a} vec3 p; {a} vec2 uv; {a} vec3 col; {a} vec3 n;\n{vo} vec2 vUv; {vo} vec3 vCol; {vo} vec3 vN;\nvoid main() {{ gl_Position = vec4(p, 1.0); vUv = uv; vCol = col; vN = n; }}\n",
                sv.version_declaration()
            );
            let fs = format!(
                "{}{prec}{fi} vec2 vUv; {fi} vec3 vCol; {fi} vec3 vN; uniform sampler2D tex; {fo}\nvoid main() {{ vec4 t = {tx}(tex, vUv); if (t.a < 0.1) discard; vec3 L = normalize(vec3(-0.35, 0.55, -0.75)); float lit = 0.58 + 0.42 * abs(dot(normalize(vN), L)); {out} = vec4(t.rgb * vCol * lit, 1.0); }}\n",
                sv.version_declaration()
            );
            let prog = gl.create_program().ok()?;
            let mut shaders = Vec::new();
            for (ty, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                let s = gl.create_shader(ty).ok()?;
                gl.shader_source(s, &src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    eprintln!("cosmetic shader: {}", gl.get_shader_info_log(s));
                    return None;
                }
                gl.attach_shader(prog, s);
                shaders.push(s);
            }
            for (i, n) in ["p", "uv", "col", "n"].iter().enumerate() {
                gl.bind_attrib_location(prog, i as u32, n);
            }
            gl.link_program(prog);
            for s in shaders {
                gl.detach_shader(prog, s);
                gl.delete_shader(s);
            }
            if !gl.get_program_link_status(prog) {
                eprintln!("cosmetic program: {}", gl.get_program_info_log(prog));
                return None;
            }
            let vao = gl.create_vertex_array().ok()?;
            let vbo = gl.create_buffer().ok()?;
            let ebo = gl.create_buffer().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            for (i, (size, off)) in [(3, 0), (2, 3), (3, 5), (3, 8)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, size, glow::FLOAT, false, 11 * 4, off * 4);
            }
            gl.bind_vertex_array(None);
            let tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            let img = atlas.and_then(|b| image::load_from_memory(b).ok()).map(|i| i.to_rgba8());
            let white = [255u8; 4];
            let (w, h, px): (i32, i32, &[u8]) = match &img {
                Some(i) => (i.width() as i32, i.height() as i32, i.as_raw()),
                None => (1, 1, &white),
            };
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(px)));
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            Some(GlRes { prog, vao, vbo, ebo, tex })
        }
    }

    unsafe fn draw(&self, gl: &glow::Context, info: &egui::PaintCallbackInfo, g: &Geom) {
        unsafe {
            // Only this card's pixels: the depth clear and the drawing are scissored to it.
            let vp = info.viewport_in_pixels();
            let cl = info.clip_rect_in_pixels();
            let x0 = vp.left_px.max(cl.left_px);
            let y0 = vp.from_bottom_px.max(cl.from_bottom_px);
            let x1 = (vp.left_px + vp.width_px).min(cl.left_px + cl.width_px);
            let y1 = (vp.from_bottom_px + vp.height_px).min(cl.from_bottom_px + cl.height_px);
            if x1 <= x0 || y1 <= y0 {
                return;
            }
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(x0, y0, x1 - x0, y1 - y0);
            gl.depth_mask(true);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.prog));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            if let Some(l) = gl.get_uniform_location(self.prog, "tex") {
                gl.uniform_1_i32(Some(&l), 0);
            }
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(&g.verts), glow::STREAM_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes_of(&g.idx), glow::STREAM_DRAW);
            gl.draw_elements(glow::TRIANGLES, g.idx.len() as i32, glow::UNSIGNED_INT, 0);
            gl.bind_vertex_array(None);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::SCISSOR_TEST);
        }
    }
}

fn bytes_of<T: Copy>(v: &[T]) -> &[u8] {
    // Only used for f32 and u32, which have no padding.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}
