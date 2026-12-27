//! A 3D player from a Minecraft skin (and cape), drawn with OpenGL into the window: idle animation
//! (breathing, arms swaying, a look around, the cape moving) and turnable by dragging.
//! Units are skin pixels; +x is the viewer's right, +y up, +z towards the viewer (the player faces you).

use eframe::glow::{self, HasContext};
use egui::{Rect, Ui};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A decoded picture ready to upload (skins are always made 64x64).
pub struct Pic {
    pub key: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// Decodes a skin, turning an old 64x32 one into 64x64 (left arm and leg copied from the right).
pub fn skin_pic(key: &str, bytes: &[u8]) -> Option<Pic> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w != 64 || (h != 64 && h != 32) {
        return None;
    }
    let mut out = image::RgbaImage::new(64, 64);
    image::imageops::overlay(&mut out, &img, 0, 0);
    if h == 32 {
        let leg = image::imageops::crop_imm(&img, 0, 16, 16, 16).to_image();
        let arm = image::imageops::crop_imm(&img, 40, 16, 16, 16).to_image();
        image::imageops::overlay(&mut out, &leg, 16, 48);
        image::imageops::overlay(&mut out, &arm, 32, 48);
    }
    Some(Pic { key: key.to_string(), w: 64, h: 64, rgba: out.into_raw() })
}

pub fn cape_pic(key: &str, bytes: &[u8]) -> Option<Pic> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(Pic { key: key.to_string(), w, h, rgba: img.into_raw() })
}

struct Geom {
    verts: Vec<f32>,
    idx: Vec<u32>,
}

#[derive(Default)]
pub struct SkinView {
    gl: Arc<Mutex<Option<GlRes>>>,
}

struct GlRes {
    prog: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    tex: HashMap<String, glow::Texture>,
}

/// One box of the model: size, where its lowest corner sits, its spot on the texture, how much it is
/// blown up (second layer), and the joint it turns about.
struct Cuboid {
    size: [f32; 3],
    at: [f32; 3],
    uv: [f32; 2],
    grow: f32,
}

struct Pose {
    yaw: f32,
    pitch: f32,
    /// per part: (pivot, rot x, rot z)
    joint: [f32; 3],
    pivot: [f32; 3],
    turn_y: f32,
}

impl SkinView {
    /// Draws the player into `rect`. `t`: seconds (animation); `yaw`: turn in radians.
    pub fn paint(&self, ui: &Ui, rect: Rect, skin: Arc<Pic>, cape: Option<Arc<Pic>>, slim: bool, t: f32, yaw: f32) {
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let pitch = 0.12;
        let aw = if slim { 3.0 } else { 4.0 };
        let sin = f32::sin;
        // idle: breathing arms, a slow look around, a cape that drifts
        let arm_z = 0.05 + sin(t * 1.3) * 0.04;
        let arm_x = sin(t * 0.9) * 0.06;
        let head_y = sin(t * 0.37) * 0.35;
        let head_x = sin(t * 0.53) * 0.08 - 0.03;
        let cape_x = 0.12 + sin(t * 1.1) * 0.06;
        let pose = |pivot: [f32; 3], rx: f32, rz: f32, ry: f32| Pose { yaw, pitch, joint: [rx, 0.0, rz], pivot, turn_y: ry };
        let mut skin_g = Geom { verts: Vec::new(), idx: Vec::new() };
        let head = pose([0.0, 24.0, 0.0], head_x, 0.0, head_y);
        let body = pose([0.0, 0.0, 0.0], 0.0, 0.0, 0.0);
        let r_arm = pose([-4.0 - aw / 2.0 + 0.5, 22.0, 0.0], arm_x, -arm_z, 0.0);
        let l_arm = pose([4.0 + aw / 2.0 - 0.5, 22.0, 0.0], -arm_x, arm_z, 0.0);
        let r_leg = pose([-2.0, 12.0, 0.0], 0.0, 0.0, 0.0);
        let l_leg = pose([2.0, 12.0, 0.0], 0.0, 0.0, 0.0);
        let parts: [(&Pose, [f32; 3], [f32; 3], [f32; 2], [f32; 2]); 6] = [
            (&head, [8.0, 8.0, 8.0], [-4.0, 24.0, -4.0], [0.0, 0.0], [32.0, 0.0]),
            (&body, [8.0, 12.0, 4.0], [-4.0, 12.0, -2.0], [16.0, 16.0], [16.0, 32.0]),
            (&r_arm, [aw, 12.0, 4.0], [-4.0 - aw, 12.0, -2.0], [40.0, 16.0], [40.0, 32.0]),
            (&l_arm, [aw, 12.0, 4.0], [4.0, 12.0, -2.0], [32.0, 48.0], [48.0, 48.0]),
            (&r_leg, [4.0, 12.0, 4.0], [-4.0, 0.0, -2.0], [0.0, 16.0], [0.0, 32.0]),
            (&l_leg, [4.0, 12.0, 4.0], [0.0, 0.0, -2.0], [16.0, 48.0], [0.0, 48.0]),
        ];
        let scale = (1.75f32 / 34.0).min(1.75 * w / h / 22.0);
        let (kx, ky) = (scale * h / w, scale);
        for (n, (p, size, at, uv, uv2)) in parts.iter().enumerate() {
            add_box(&mut skin_g, &Cuboid { size: *size, at: *at, uv: *uv, grow: 0.0 }, p, (64.0, 64.0), kx, ky, false);
            let grow = if n == 0 { 0.5 } else { 0.25 };
            add_box(&mut skin_g, &Cuboid { size: *size, at: *at, uv: *uv2, grow }, p, (64.0, 64.0), kx, ky, false);
        }
        let cape_g = cape.as_ref().map(|c| {
            let mut g = Geom { verts: Vec::new(), idx: Vec::new() };
            let p = pose([0.0, 24.0, -2.0], cape_x, 0.0, 0.0);
            // the cape's outside (its "front" on the texture) faces away from the player
            add_box(&mut g, &Cuboid { size: [10.0, 16.0, 1.0], at: [-5.0, 8.0, -3.2], uv: [0.0, 0.0], grow: 0.0 }, &p, (64.0, 32.0), kx, ky, true);
            g
        });
        let res = self.gl.clone();
        let mut draws = vec![(skin, Arc::new(skin_g))];
        if let (Some(c), Some(g)) = (cape, cape_g) {
            draws.push((c, Arc::new(g)));
        }
        let cb = egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let mut slot = res.lock().unwrap();
            if slot.is_none() {
                *slot = unsafe { GlRes::new(gl) };
            }
            if let Some(r) = slot.as_mut() {
                unsafe { r.draw(gl, &info, &draws) };
            }
        });
        ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });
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
    d[0] = x * c + z * s;
    d[2] = -x * s + z * c;
}
fn rot_z(d: &mut [f32; 3], a: f32) {
    let (s, c) = a.sin_cos();
    let (x, y) = (d[0], d[1]);
    d[0] = x * c - y * s;
    d[1] = x * s + y * c;
}

/// Model point -> view: the part's joint turn, then the whole player's turn and tilt.
fn place(p: [f32; 3], pose: &Pose) -> [f32; 3] {
    let mut d = [p[0] - pose.pivot[0], p[1] - pose.pivot[1], p[2] - pose.pivot[2]];
    rot_y(&mut d, pose.turn_y);
    rot_x(&mut d, pose.joint[0]);
    rot_z(&mut d, pose.joint[2]);
    let mut v = [d[0] + pose.pivot[0], d[1] + pose.pivot[1] - 16.0, d[2] + pose.pivot[2]];
    rot_y(&mut v, pose.yaw);
    rot_x(&mut v, pose.pitch);
    v
}

fn turn(n: [f32; 3], pose: &Pose) -> [f32; 3] {
    let mut d = n;
    rot_y(&mut d, pose.turn_y);
    rot_x(&mut d, pose.joint[0]);
    rot_z(&mut d, pose.joint[2]);
    rot_y(&mut d, pose.yaw);
    rot_x(&mut d, pose.pitch);
    d
}

/// Adds a box with Minecraft's texture layout. `flip`: turn it round (the cape).
fn add_box(g: &mut Geom, c: &Cuboid, pose: &Pose, (tw, th): (f32, f32), kx: f32, ky: f32, flip: bool) {
    let [w, h, d] = c.size;
    let [u, v] = c.uv;
    let e = c.grow;
    let (x0, y0, z0) = (c.at[0] - e, c.at[1] - e, c.at[2] - e);
    let (x1, y1, z1) = (c.at[0] + w + e, c.at[1] + h + e, c.at[2] + d + e);
    // each face: corners top-left, top-right, bottom-right, bottom-left; its texture rect; its normal
    let faces: [([[f32; 3]; 4], [f32; 4], [f32; 3]); 6] = [
        ([[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], [u + d, v + d, w, h], [0.0, 0.0, 1.0]),
        ([[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], [u + 2.0 * d + w, v + d, w, h], [0.0, 0.0, -1.0]),
        ([[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], [u, v + d, d, h], [-1.0, 0.0, 0.0]),
        ([[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], [u + d + w, v + d, d, h], [1.0, 0.0, 0.0]),
        ([[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], [u + d, v, w, d], [0.0, 1.0, 0.0]),
        ([[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], [u + d + w, v, w, d], [0.0, -1.0, 0.0]),
    ];
    for (corners, [fu, fv, fw, fh], nrm) in faces {
        let base = (g.verts.len() / 11) as u32;
        let uvs = [[fu, fv], [fu + fw, fv], [fu + fw, fv + fh], [fu, fv + fh]];
        let n = turn(if flip { [-nrm[0], nrm[1], -nrm[2]] } else { nrm }, pose);
        for (k, q) in corners.iter().enumerate() {
            // the cape is built facing you, then turned round about its own middle
            let q = if flip { [-q[0], q[1], 2.0 * (c.at[2] + d / 2.0) - q[2]] } else { *q };
            let p = place(q, pose);
            g.verts.extend_from_slice(&[p[0] * kx, p[1] * ky, -p[2] / 40.0 * 0.9]);
            g.verts.extend_from_slice(&[uvs[k][0] / tw, uvs[k][1] / th]);
            g.verts.extend_from_slice(&[1.0, 1.0, 1.0]);
            g.verts.extend_from_slice(&n);
        }
        g.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

impl GlRes {
    unsafe fn new(gl: &glow::Context) -> Option<GlRes> {
        unsafe {
            let sv = egui_glow::ShaderVersion::get(gl);
            let new = sv.is_new_shader_interface();
            let (a, vo, fi, fo, tx, out) = if new { ("in", "out", "in", "out vec4 outColor;", "texture", "outColor") } else { ("attribute", "varying", "varying", "", "texture2D", "gl_FragColor") };
            let prec = if sv.is_embedded() { "precision mediump float;\n" } else { "" };
            let vs = format!(
                "{}{prec}{a} vec3 p; {a} vec2 uv; {a} vec3 col; {a} vec3 n;\n{vo} vec2 vUv; {vo} vec3 vN;\nvoid main() {{ gl_Position = vec4(p, 1.0); vUv = uv; vN = n; }}\n",
                sv.version_declaration()
            );
            let fs = format!(
                "{}{prec}{fi} vec2 vUv; {fi} vec3 vN; uniform sampler2D tex; {fo}\nvoid main() {{ vec4 t = {tx}(tex, vUv); if (t.a < 0.1) discard; vec3 L = normalize(vec3(-0.35, 0.6, 0.75)); float lit = 0.62 + 0.38 * max(dot(normalize(vN), L), 0.0); {out} = vec4(t.rgb * lit, 1.0); }}\n",
                sv.version_declaration()
            );
            let prog = gl.create_program().ok()?;
            let mut shaders = Vec::new();
            for (ty, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                let s = gl.create_shader(ty).ok()?;
                gl.shader_source(s, &src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    eprintln!("skin shader: {}", gl.get_shader_info_log(s));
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
                eprintln!("skin program: {}", gl.get_program_info_log(prog));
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
            Some(GlRes { prog, vao, vbo, ebo, tex: HashMap::new() })
        }
    }

    unsafe fn texture(&mut self, gl: &glow::Context, pic: &Pic) -> Option<glow::Texture> {
        unsafe {
            if let Some(t) = self.tex.get(&pic.key) {
                return Some(*t);
            }
            // keep only a handful of skins on the GPU
            if self.tex.len() > 8 {
                for (_, t) in self.tex.drain() {
                    gl.delete_texture(t);
                }
            }
            let tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, pic.w as i32, pic.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&pic.rgba)));
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            self.tex.insert(pic.key.clone(), tex);
            Some(tex)
        }
    }

    unsafe fn draw(&mut self, gl: &glow::Context, info: &egui::PaintCallbackInfo, draws: &[(Arc<Pic>, Arc<Geom>)]) {
        unsafe {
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
            if let Some(l) = gl.get_uniform_location(self.prog, "tex") {
                gl.uniform_1_i32(Some(&l), 0);
            }
            gl.bind_vertex_array(Some(self.vao));
            for (pic, g) in draws {
                let Some(tex) = self.texture(gl, pic) else { continue };
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(&g.verts), glow::STREAM_DRAW);
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
                gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes_of(&g.idx), glow::STREAM_DRAW);
                gl.draw_elements(glow::TRIANGLES, g.idx.len() as i32, glow::UNSIGNED_INT, 0);
            }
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
