// Draws VexClient cosmetics (hats, wings, pets) from the mod's own models, with one shared WebGL canvas.
// Same rules as the mod's CosmeticRenderer: skin pixels, y up, front -z, +x the player's left; parts turn
// about their pivot, then their parent's; mirrored parts are a flipped copy; tinted parts take the item's tint.
(function () {
  const M = window.VEX_MESHES;
  if (!M) return;
  const SHEET = M.sheet || 680;
  const byId = new Map(M.items.map((i) => [i.id, i]));
  const decoded = new Map();

  function bytes(b64) {
    const s = atob(b64);
    const out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return new DataView(out.buffer);
  }
  function tinted(r, g, b, rgb) {
    const k = b / 255 / 0.82; // the grey says how light the ribbon is there
    return [16, 8, 0].map((sh) => {
      const t = Math.max(((rgb >> sh) & 255) / 255, 36 / 255);
      return Math.min(1, t * Math.min(k, 1) + Math.max(0, k - 1) * 1.4);
    });
  }
  function decode(item) {
    if (decoded.has(item.id)) return decoded.get(item.id);
    const tint = item.tint ? parseInt(String(item.tint).slice(1), 16) : -1;
    const d2r = Math.PI / 180;
    const parts = item.parts.map((p) => {
      const pb = bytes(p.pos), nb = bytes(p.nrm), ub = bytes(p.uv), cb = bytes(p.col), ib = bytes(p.idx);
      const n = pb.byteLength / 6;
      const pos = new Float32Array(n * 3), nrm = new Float32Array(n * 3), uv = new Float32Array(n * 2), col = new Float32Array(n * 3);
      for (let i = 0; i < n * 3; i++) { pos[i] = pb.getInt16(i * 2, true) / 100; nrm[i] = nb.getInt8(i) / 127; }
      for (let i = 0; i < n * 2; i++) uv[i] = ub.getUint16(i * 2, true) / 8 / SHEET;
      for (let i = 0; i < n; i++) {
        const r = cb.getUint8(i * 3), g = cb.getUint8(i * 3 + 1), b = cb.getUint8(i * 3 + 2);
        const c = p.tint && tint >= 0 ? tinted(r, g, b, tint) : [r / 255, g / 255, b / 255];
        col.set(c, i * 3);
      }
      const idx = new Uint16Array(ib.byteLength / 2);
      for (let i = 0; i < idx.length; i++) idx[i] = ib.getUint16(i * 2, true);
      const pv = p.pivot || [0, 0, 0], rot = p.rot || [0, 0, 0];
      return { anim: p.anim || "none", px: pv[0], py: pv[1], pz: pv[2], rx: rot[0] * d2r, ry: rot[1] * d2r, rz: rot[2] * d2r,
        phase: p.phase || 0, speed: p.speed || 1, amount: p.amount == null ? 1 : p.amount, mirror: !!p.mirror, parent: p.parent, n, pos, nrm, uv, col, idx };
    });
    parts.forEach((p) => (p.parentPart = p.parent != null && p.parent >= 0 ? parts[p.parent] : null));
    const out = { kind: item.kind, parts };
    decoded.set(item.id, out);
    return out;
  }

  const sin = Math.sin, cos = Math.cos;
  function rotX(d, a) { const c = cos(a), s = sin(a), y = d[1], z = d[2]; d[1] = y * c - z * s; d[2] = y * s + z * c; }
  function rotY(d, a) { const c = cos(a), s = sin(a), x = d[0], z = d[2]; d[0] = x * c - z * s; d[2] = x * s + z * c; }
  function rotZ(d, a) { const c = cos(a), s = sin(a), x = d[0], y = d[1]; d[0] = x * c - y * s; d[1] = x * s + y * c; }
  // The mod's part animations, standing still (no walking).
  function jointed(p, part, side, t) {
    const px = part.px * side, py = part.py, pz = part.pz;
    const d = [p[0] - px, p[1] - py, p[2] - pz];
    switch (part.anim) {
      case "bob": d[1] += sin(t * 2.2) * 0.35; break;
      case "wingInner": rotY(d, sin(t * 2.2) * 0.16 * side); rotZ(d, sin(t * 2.2) * 0.1 * side); break;
      case "wingOuter": rotY(d, sin(t * 2.2 - 0.7) * 0.24 * side); rotZ(d, sin(t * 2.2 - 0.7) * 0.08 * side); break;
      case "wing": rotY(d, (0.15 + sin(t * 2.4) * 0.15) * side); break;
      case "flap": rotZ(d, (0.25 + sin(t * 8) * 0.55) * side); break;
      case "tail": rotY(d, sin(t * 3) * 0.35); break;
      case "head": rotY(d, sin(t * 0.45) * 0.35); rotX(d, sin(t * 1.3) * 0.06); break;
      case "peck": { const c = t % 3.2; rotY(d, sin(t * 0.6) * 0.3); rotX(d, c < 0.5 ? -sin((c / 0.5) * Math.PI) * 0.7 : 0); break; }
      case "ear": rotX(d, sin(t * 2.3) * 0.08); rotZ(d, (t % 2.9 < 0.15 ? 0.25 : 0) * side); break;
      case "flipper": rotZ(d, (0.1 + sin(t * 1.5) * 0.05) * side); break;
      case "spin": rotY(d, t * 1.6 * part.speed * side); break;
      case "orbit": { const a = t * 1.4 * part.speed; d[0] += sin(a) * 1.5 * part.amount * side; d[1] += sin(a * 2) * 0.3 * part.amount; d[2] += (cos(a) - 1) * 1.5 * part.amount; break; }
      case "sway": rotZ(d, sin(t * 1.8 * part.speed) * 0.18 * part.amount * side); break;
      case "pulse": { const k = 1 + sin(t * 3 * part.speed) * 0.06 * part.amount; d[0] *= k; d[1] *= k; d[2] *= k; break; }
      case "float": d[1] += sin(t * 1.5 * part.speed) * 0.5 * part.amount; rotZ(d, sin(t * 0.9 * part.speed) * 0.06 * part.amount * side); rotX(d, cos(t * 1.1 * part.speed) * 0.05 * part.amount); break;
      case "flutter": rotY(d, (0.2 + sin(t * 18 * part.speed) * 0.45) * part.amount * side); break;
      case "wag": rotY(d, sin(t * 9 * part.speed) * 0.5 * part.amount); break;
      default: break;
    }
    rotX(d, part.rx); rotY(d, part.ry * side); rotZ(d, part.rz * side);
    const q = [px + d[0], py + d[1], pz + d[2]];
    return part.parentPart ? jointed(q, part.parentPart, side, t) : q;
  }

  // ---------- WebGL ----------
  let gl = null, prog = null, tex = null, glCanvas = null, texReady = false;
  const VS = `attribute vec3 p; attribute vec2 uv; attribute vec3 col; attribute vec3 n;
    varying vec2 vUv; varying vec3 vCol; varying vec3 vN;
    void main() { gl_Position = vec4(p, 1.0); vUv = uv; vCol = col; vN = n; }`;
  const FS = `precision mediump float; varying vec2 vUv; varying vec3 vCol; varying vec3 vN; uniform sampler2D tex;
    void main() {
      vec4 t = texture2D(tex, vUv);
      if (t.a < 0.1) discard;
      vec3 L = normalize(vec3(-0.35, 0.55, -0.75));
      float lit = 0.58 + 0.42 * abs(dot(normalize(vN), L));
      gl_FragColor = vec4(t.rgb * vCol * lit, 1.0);
    }`;
  function setup() {
    if (gl) return true;
    glCanvas = document.createElement("canvas");
    gl = glCanvas.getContext("webgl", { preserveDrawingBuffer: true, premultipliedAlpha: false, antialias: true, alpha: true });
    if (!gl) return false;
    const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
    prog = gl.createProgram();
    gl.attachShader(prog, sh(gl.VERTEX_SHADER, VS));
    gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FS));
    gl.linkProgram(prog);
    gl.useProgram(prog);
    tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
    const img = new Image();
    img.onload = () => {
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      texReady = true;
      document.dispatchEvent(new Event("vex-cosmetics-ready"));
    };
    img.src = "cosmetics/materials.png";
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.disable(gl.CULL_FACE);
    return true;
  }

  const fits = new Map(); // id -> scale from its first drawing
  const VIEW = { hat: [-32, 14], pet: [-35, 10], wings: [150, 8] }; // [yaw, pitch] in degrees
  /** Draws an item into a 2D canvas. t: seconds of animation; spin: extra yaw in degrees. */
  function draw(id, canvas, t = 0.8, spin = 0) {
    const item = byId.get(id);
    if (!item || !setup()) return false;
    const m = decode(item);
    const [yawD, pitchD] = VIEW[m.kind] || [-30, 10];
    const yaw = ((yawD + spin) * Math.PI) / 180, pitch = (pitchD * Math.PI) / 180;
    // Place every point (and its normal) in view space.
    const tris = [];
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity, minZ = Infinity, maxZ = -Infinity;
    for (const part of m.parts) {
      for (let side = 1; side >= -1; side -= 2) {
        if (side < 0 && !part.mirror) break;
        const P = new Float32Array(part.n * 3), N = new Float32Array(part.n * 3);
        for (let i = 0; i < part.n; i++) {
          const x = part.pos[i * 3] * side, y = part.pos[i * 3 + 1], z = part.pos[i * 3 + 2];
          const a = jointed([x, y, z], part, side, t);
          const b = jointed([x + part.nrm[i * 3] * side * 0.05, y + part.nrm[i * 3 + 1] * 0.05, z + part.nrm[i * 3 + 2] * 0.05], part, side, t);
          const nv = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
          P.set(a, i * 3); N.set(nv, i * 3);
          if (a[0] < minX) minX = a[0]; if (a[0] > maxX) maxX = a[0];
          if (a[1] < minY) minY = a[1]; if (a[1] > maxY) maxY = a[1];
          if (a[2] < minZ) minZ = a[2]; if (a[2] > maxZ) maxZ = a[2];
        }
        tris.push({ part, P, N });
      }
    }
    if (!tris.length || minX === Infinity) return false;
    const w = canvas.width, h = canvas.height;
    if (glCanvas.width !== w || glCanvas.height !== h) { glCanvas.width = w; glCanvas.height = h; }
    gl.viewport(0, 0, w, h);
    // Turn everything about the model's middle; size it by its first pose so it doesn't wobble while spinning.
    const c = [(minX + maxX) / 2, (minY + maxY) / 2, (minZ + maxZ) / 2];
    let r = 0.01, ex = 0.01, ey = 0.01;
    for (const t of tris) for (let i = 0; i < t.part.n; i++) {
      const v = [t.P[i * 3] - c[0], t.P[i * 3 + 1] - c[1], t.P[i * 3 + 2] - c[2]], nv = [t.N[i * 3], t.N[i * 3 + 1], t.N[i * 3 + 2]];
      rotY(v, yaw); rotX(v, pitch); rotY(nv, yaw); rotX(nv, pitch);
      t.P.set(v, i * 3); t.N.set(nv, i * 3);
      r = Math.max(r, Math.hypot(v[0], v[1], v[2]));
      ex = Math.max(ex, Math.abs(v[0])); ey = Math.max(ey, Math.abs(v[1]));
    }
    if (!fits.has(id)) fits.set(id, Math.max(Math.min((0.88 * w) / h / ex, 0.88 / ey) * 0.82, Math.min(0.97 / r, (0.97 * w) / h / r)));
    const k = fits.get(id);
    const kx = k * (h / w), ky = k, dz = r * 2, cx = 0, cy = 0, minZ0 = -r;
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const loc = (n) => gl.getAttribLocation(prog, n);
    const buf = (data, name, size) => {
      const b = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
      const l = loc(name);
      gl.enableVertexAttribArray(l);
      gl.vertexAttribPointer(l, size, gl.FLOAT, false, 0, 0);
      return b;
    };
    gl.bindTexture(gl.TEXTURE_2D, tex);
    for (const { part, P, N } of tris) {
      const clip = new Float32Array(part.n * 3);
      for (let i = 0; i < part.n; i++) {
        clip[i * 3] = (P[i * 3] - cx) * kx;
        clip[i * 3 + 1] = (P[i * 3 + 1] - cy) * ky;
        clip[i * 3 + 2] = ((P[i * 3 + 2] - minZ0) / dz) * 1.8 - 0.9; // nearer (smaller z) wins
      }
      const bs = [buf(clip, "p", 3), buf(part.uv, "uv", 2), buf(part.col, "col", 3), buf(N, "n", 3)];
      const ib = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, part.idx, gl.STREAM_DRAW);
      gl.drawElements(gl.TRIANGLES, part.idx.length, gl.UNSIGNED_SHORT, 0);
      bs.forEach((b) => gl.deleteBuffer(b));
      gl.deleteBuffer(ib);
    }
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, w, h);
    ctx.drawImage(glCanvas, 0, 0);
    return true;
  }

  window.VexCosmetics = {
    has: (id) => byId.has(id),
    draw,
    ready: () => texReady || (setup() && texReady),
  };
})();
