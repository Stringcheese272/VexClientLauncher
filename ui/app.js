// VexClient Launcher UI. Talks to the Rust side through Tauri's invoke().
const T = window.__TAURI__;
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const STEVE = "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" shape-rendering="crispEdges"><rect width="8" height="8" fill="#6b4a2f"/><rect y="2" width="8" height="6" fill="#c69680"/><rect x="1" y="4" width="2" height="1" fill="#fff"/><rect x="2" y="4" width="1" height="1" fill="#4a3cb3"/><rect x="5" y="4" width="2" height="1" fill="#fff"/><rect x="5" y="4" width="1" height="1" fill="#4a3cb3"/><rect x="3" y="6" width="2" height="1" fill="#8a5a44"/></svg>');
const head = (acc) => (acc && acc.kind === "microsoft" ? `https://mc-heads.net/avatar/${acc.id}/64` : STEVE);
const ICON = {
  file: '<svg viewBox="0 0 24 24"><path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6"/></svg>',
  folder: '<svg viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>',
  gear: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-2.82 1.17V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-2.82-1.17l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 3.29 14H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.17-2.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 10 3.09V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 2.82 1.17l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 20.91 10H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>',
  edit: '<svg viewBox="0 0 24 24"><path d="M12 20h9M16.5 3.5a2.1 2.1 0 1 1 3 3L7 19l-4 1 1-4z"/></svg>',
  mem: '<svg viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" rx="2"/><path d="M9 9h6v6H9zM9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"/></svg>',
  java: '<svg viewBox="0 0 24 24"><path d="M4 17V7l8-4 8 4v10l-8 4z"/><path d="M12 12v9M4 7l8 5 8-5"/></svg>',
  screen: '<svg viewBox="0 0 24 24"><rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></svg>',
  image: '<svg viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.1-3.1a2 2 0 0 0-2.8 0L6 21"/></svg>',
  layers: '<svg viewBox="0 0 24 24"><path d="M12 2 2 7l10 5 10-5z"/><path d="m2 17 10 5 10-5M2 12l10 5 10-5"/></svg>',
  refresh: '<svg viewBox="0 0 24 24"><path d="M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5"/></svg>',
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  check: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/></svg>',
  dl: '<svg viewBox="0 0 24 24"><path d="M12 3v12m0 0-4-4m4 4 4-4M4 21h16"/></svg>',
  modrinth: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M8 13.5c1 2 3 3 5 2.5M15.5 8.5A5 5 0 0 0 7.2 11"/></svg>',
  warn: '<svg viewBox="0 0 24 24"><path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01"/></svg>',
  globe: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg>',
  x: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18"/></svg>',
  dots: '<svg viewBox="0 0 24 24"><circle cx="5" cy="5" r="1"/><circle cx="12" cy="5" r="1"/><circle cx="19" cy="5" r="1"/><circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="19" r="1"/><circle cx="12" cy="19" r="1"/><circle cx="19" cy="19" r="1"/></svg>',
  list: '<svg viewBox="0 0 24 24"><path d="M3 6h18M3 12h12M3 18h8"/></svg>',
  search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>',
  left: '<svg viewBox="0 0 24 24"><path d="m15 18-6-6 6-6"/></svg>',
  right: '<svg viewBox="0 0 24 24"><path d="m9 18 6-6-6-6"/></svg>',
  first: '<svg viewBox="0 0 24 24"><path d="m11 17-5-5 5-5M18 17l-5-5 5-5"/></svg>',
  last: '<svg viewBox="0 0 24 24"><path d="m13 17 5-5-5-5M6 17l5-5-5-5"/></svg>',
};

let S = { config: {}, accounts: [], instances: [], running: [], vex_versions: [] };
let modules = [];
let busy = null; // instance id being prepared
let currentInst = null;
let instTab = "overview";
let instFrom = "versions";
let page = "home";
const liveLog = {}; // instance id -> lines from the running game
const notes = [];

// ---------- helpers ----------
function toast(msg, bad = false) {
  const t = $("#toast");
  t.textContent = msg;
  t.className = "toast" + (bad ? " bad" : "");
  clearTimeout(toast.h);
  toast.h = setTimeout(() => t.classList.add("hidden"), bad ? 7000 : 3500);
}
function note(text, bad = false) {
  notes.unshift({ text, bad, time: Date.now() });
  notes.length = Math.min(notes.length, 50);
  $("#bellDot").classList.remove("hidden");
}
const fmt = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + "M" : n >= 1e3 ? (n / 1e3).toFixed(1) + "K" : String(n));
function dur(s) {
  s = Math.round(s || 0);
  if (s < 60) return s ? "<1m" : "0m";
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h}h${m ? " " + m + "m" : ""}` : `${m}m`;
}
function ago(sec) {
  if (!sec) return "Never";
  const d = Date.now() / 1000 - sec;
  if (d < 90) return "Just now";
  if (d < 3600) return `${Math.round(d / 60)}m ago`;
  if (d < 86400) return `${Math.round(d / 3600)}h ago`;
  if (d < 86400 * 30) return `${Math.round(d / 86400)}d ago`;
  return new Date(sec * 1000).toLocaleDateString();
}
const loaderName = (i) => (i.loader === "fabric" ? "Fabric" : "Vanilla");
const title = (i) => `${i.mc_version} ${loaderName(i)}`; // "26.3 Fabric"
const titleRev = (i) => (i.vex ? `${loaderName(i)} ${i.mc_version}` : i.name); // "Fabric 26.3"
const stagger = (n) => `style="--i:${Math.min(n, 20)}"`;

async function refresh() {
  S = await invoke("get_state");
  loadCustomCovers();
  render();
}
function account() {
  return S.accounts.find((a) => a.id === S.config.selected_account) || S.accounts[0] || null;
}
function selectedInstance() {
  return S.instances.find((i) => i.id === S.config.selected_instance) || S.instances.find((i) => i.vex) || S.instances[0] || null;
}
async function selectInstance(id) {
  S.config.selected_instance = id;
  await invoke("save_config", { config: S.config }).catch(() => {});
  render();
}

// ---------- cover art ----------
// The four VexClient covers are the defaults; every instance can pick another one or upload its own.
const COVERS = ["covers/cover-1.webp", "covers/cover-2.jpg", "covers/cover-3.jpg", "covers/cover-4.webp"];
const EXTRA = ["sky-vex.jpg", "sky-aurora.jpg", "sky-synthwave.jpg", "sky-ocean.jpg", "sky-sunset.jpg", "sky-galaxy.jpg", "sky-crimson.jpg", "sky-candy.jpg"];
const FIXED = { "1.21.11": COVERS[0], "26.1": COVERS[1], "26.2": COVERS[2], "26.3": COVERS[3] };
function defaultCover(mc) {
  const key = Object.keys(FIXED).find((k) => mc === k || (k.startsWith("26.") && mc.startsWith(k + ".")));
  if (key) return FIXED[key];
  let h = 0;
  for (const c of mc) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return COVERS[h % COVERS.length];
}
const customCovers = {}; // "id|cover" -> data URL
function coverFor(i) {
  if (!i) return COVERS[0];
  if (i.cover && i.cover.startsWith("file:")) return customCovers[i.id + "|" + i.cover] || defaultCover(i.mc_version);
  return i.cover || defaultCover(i.mc_version);
}
function loadCustomCovers() {
  S.instances.filter((i) => i.cover && i.cover.startsWith("file:") && !(i.id + "|" + i.cover in customCovers)).forEach((i) => {
    const key = i.id + "|" + i.cover;
    customCovers[key] = "";
    invoke("read_cover", { id: i.id }).then((url) => { customCovers[key] = url; render(); }).catch(() => {});
  });
}
const pic = (i) => `<span class="pic" style="background-image:url('${coverFor(i)}')"></span>`;
let bgFront = "bgA", bgUrl = "";
function setBg(inst) {
  const url = coverFor(inst);
  if (url === bgUrl) return;
  bgUrl = url;
  const next = bgFront === "bgA" ? "bgB" : "bgA";
  $("#" + next).style.backgroundImage = `url('${url}')`;
  $("#" + next).classList.add("on");
  $("#" + bgFront).classList.remove("on");
  bgFront = next;
}
function describe(i) {
  if (i.modpack) return `The ${i.modpack} modpack on ${loaderName(i)} ${i.mc_version}.`;
  if (i.vex) return `VexClient on Fabric ${i.mc_version}, with 80+ built-in modules for HUD, visuals and utility, all in one in-game menu.`;
  return `${loaderName(i)} ${i.mc_version}.${i.loader === "fabric" ? " Add any Fabric mods from Browse." : ""}`;
}

// ---------- sliding indicators ----------
function moveInd(container, ind) {
  const a = $("button.active", container);
  if (!a || !ind) return;
  ind.style.left = a.offsetLeft + "px";
  ind.style.width = a.offsetWidth + "px";
}
function syncInds() {
  moveInd($("#nav"), $("#navInd"));
  $$(".ul").forEach((u) => moveInd(u, $(".ul-ind", u)));
}
window.addEventListener("resize", syncInds);

// ---------- navigation ----------
function go(p) {
  page = p;
  document.body.classList.toggle("on-home", p === "home");
  $$(".page").forEach((el) => el.classList.toggle("hidden", el.id !== "page-" + p));
  const navKey = p === "instance" ? "versions" : p;
  $$("#nav [data-page]").forEach((b) => b.classList.toggle("active", b.dataset.page === navKey));
  if (p === "instance" && currentInst) setBg(currentInst);
  else if (p !== "browse") setBg(selectedInstance());
  if (p === "browse") openBrowse();
  if (p === "versions") renderVersions();
  if (p === "wardrobe") renderWardrobe();
  requestAnimationFrame(syncInds);
}
$$("#nav [data-page]").forEach((b) => (b.onclick = () => { if (b.dataset.page === "browse") browse.from = null; go(b.dataset.page); }));
document.addEventListener("click", (e) => {
  const g = e.target.closest("[data-goto]");
  if (g) go(g.dataset.goto);
  if (!e.target.closest("#accountMenu, #accountPill")) $("#accountMenu").classList.add("hidden");
  if (!e.target.closest("#friendsMenu, #accountsBtn")) $("#friendsMenu").classList.add("hidden");
  if (!e.target.closest("#notesMenu, #bellBtn")) $("#notesMenu").classList.add("hidden");
  if (!e.target.closest("#sortMenu, #vSortBtn, #pkSort")) $("#sortMenu").classList.add("hidden");
});
function setTab(container, btn) {
  $$("button", container).forEach((x) => x.classList.toggle("active", x === btn));
  moveInd(container, $(".ul-ind", container));
}

// ---------- window ----------
const win = T.window.getCurrentWindow();
$("#wMin").onclick = () => win.minimize();
$("#wMax").onclick = () => win.toggleMaximize();
$("#wClose").onclick = () => win.close();

// ---------- render ----------
function render() {
  const acc = account();
  $("#pillHead").src = acc ? head(acc) : STEVE;
  $("#pillState").className = "st" + (acc && acc.kind !== "microsoft" ? " off" : "") + (liveOn ? " live" : "");
  renderWelcome();
  renderHome();
  if (page === "versions") renderVersions();
  if (currentInst) {
    currentInst = S.instances.find((i) => i.id === currentInst.id) || null;
    if (currentInst) renderInstanceHead();
    else if (page === "instance") go("versions");
  }
  if (page === "instance" && currentInst) setBg(currentInst);
  else if (page !== "browse") setBg(selectedInstance());
  if (page === "wardrobe" && !ward.loading && (ward.data?._acc || "") !== (account()?.kind === "microsoft" ? account().id : "")) renderWardrobe();
}

// ---------- home ----------
let heroShown = null;
function renderHome() {
  const inst = selectedInstance();
  const hero = $("#hero");
  if (heroShown !== (inst && inst.id)) {
    heroShown = inst && inst.id;
    hero.classList.remove("swap");
    void hero.offsetWidth; // restart the entrance animation
    hero.classList.add("swap");
  }
  $("#heroTitle").textContent = inst ? title(inst) : "No version yet";
  $("#heroSub").textContent = inst ? (inst.vex ? `VexClient · ${inst.name}` : inst.modpack ? `Modpack · ${inst.name}` : inst.name) : "Create one in the Library.";
  renderLaunch();
  const acc = account();
  const off = acc && acc.kind !== "microsoft";
  $("#offlineNote").classList.toggle("hidden", !off);
  if (off) $("#offlineNote").innerHTML = `${ICON.warn}<span><b>Offline mode.</b> No cosmetics, roles or online presence from the Vex servers, and online-mode servers won't let you join.</span>`;
  const list = S.instances.slice(0, 4);
  const row = $("#homeVersions");
  const sig = list.map((i) => i.id + coverFor(i) + S.running.includes(i.id)).join() + (inst && inst.id);
  if (row.dataset.sig === sig) return;
  const first = !row.dataset.sig;
  row.dataset.sig = sig;
  row.innerHTML = list.map((i, n) => `<button class="hcard ${first ? "anim" : ""} ${inst && inst.id === i.id ? "sel" : ""}" ${stagger(n)} data-id="${esc(i.id)}" title="${esc(i.name)}">
      <span class="art" style="background-image:url('${coverFor(i)}')"></span>
      ${i.vex ? '<img class="hl" src="logo.png" alt="">' : ""}${S.running.includes(i.id) ? '<span class="badge ok hr">Running</span>' : ""}<span class="ht">${esc(title(i))}</span></button>`).join("")
    + `${"<div></div>".repeat(Math.max(0, 4 - list.length))}<button class="hmore ${first ? "anim" : ""}" ${stagger(4)} data-goto="versions" title="Library">${ICON.dots}</button>`;
  $$("#homeVersions .hcard").forEach((c) => {
    c.onclick = () => selectInstance(c.dataset.id);
    c.ondblclick = () => openInstance(c.dataset.id, "overview", "home");
  });
}
function renderLaunch() {
  const inst = selectedInstance();
  const btn = $("#launchBtn");
  const running = inst && S.running.includes(inst.id);
  btn.classList.toggle("running", !!running);
  btn.classList.toggle("busy", busy === inst?.id);
  btn.disabled = !!busy;
  if (busy) return;
  $("#launchTitle").textContent = running ? "Close game" : "Launch";
}
$("#launchBtn").onclick = () => {
  const inst = selectedInstance();
  if (!inst) return go("versions");
  if (S.running.includes(inst.id)) return invoke("stop_game", { id: inst.id });
  play(inst.id);
};
$("#heroOpts").onclick = () => { const i = selectedInstance(); if (i) openInstance(i.id, "settings", "home"); };

async function play(id) {
  if (!account()) return toast("Add an account first", true);
  if (busy) return;
  busy = id;
  S.config.selected_instance = id;
  invoke("save_config", { config: S.config });
  const inst = S.instances.find((i) => i.id === id);
  liveLog[id] = [];
  render();
  $("#launchTitle").textContent = "Preparing…";
  $("#launchBar").style.width = "0%";
  showTask(`Preparing ${inst ? title(inst) : "game"}`, "", 0);
  try {
    await invoke("launch", { id });
  } catch (e) {
    toast(String(e), true);
    note(`Couldn't start ${inst ? inst.name : "the game"}: ${e}`, true);
    logLine(id, `[launcher] ${e}`);
  }
  busy = null;
  hideTask();
  await refresh();
}
function showTask(t, sub, pct) {
  $("#task").classList.remove("hidden");
  $("#taskTitle").textContent = t;
  $("#taskSub").textContent = sub;
  $("#taskBar").style.width = pct + "%";
}
const hideTask = () => $("#task").classList.add("hidden");

// ---------- versions ----------
let vFilter = "all", vView = "grid", vSel = null, vSort = "default";
$$("#vFilter button").forEach((b) => (b.onclick = () => { vFilter = b.dataset.f; setTab($("#vFilter"), b); renderVersions(true); }));
$$("#vView button").forEach((b) => (b.onclick = () => { vView = b.dataset.view; $$("#vView button").forEach((x) => x.classList.toggle("active", x === b)); renderVersions(true); }));
$("#vQ").oninput = () => renderVersions();
$("#newInstance").onclick = () => newInstance();
$("#importBtn").onclick = () => openImport();
$("#vSortBtn").onclick = (e) => {
  const m = $("#sortMenu");
  const opts = [["default", "Default order"], ["name", "Name"], ["played", "Last played"], ["playtime", "Most played"], ["version", "Minecraft version"]];
  m.innerHTML = `<div class="mh">Sort by</div>` + opts.map(([k, l]) => `<button data-sort="${k}">${l}<span class="sel">${vSort === k ? "✓" : ""}</span></button>`).join("");
  m.classList.remove("top");
  placeMenu(m, e.currentTarget, 0);
  m.classList.toggle("hidden");
  $$("[data-sort]", m).forEach((b) => (b.onclick = () => { vSort = b.dataset.sort; m.classList.add("hidden"); renderVersions(true); }));
};
const verKey = (v) => v.split(".").map((n) => String(+n || 0).padStart(4, "0")).join(".");
function sorted(list) {
  const l = [...list];
  if (vSort === "name") l.sort((a, b) => a.name.localeCompare(b.name));
  if (vSort === "played") l.sort((a, b) => (b.last_played || 0) - (a.last_played || 0));
  if (vSort === "playtime") l.sort((a, b) => (b.play_seconds || 0) - (a.play_seconds || 0));
  if (vSort === "version") l.sort((a, b) => verKey(b.mc_version).localeCompare(verKey(a.mc_version)));
  return l;
}
function vcard(i, n, anim) {
  return `<button class="vcard ${anim ? "anim" : ""} ${vSel === i.id ? "sel" : ""}" ${stagger(n)} data-id="${esc(i.id)}">
    <span class="art" style="background-image:url('${coverFor(i)}')"></span>
    ${S.running.includes(i.id) ? '<span class="badge ok vr">Running</span>' : ""}
    <span class="vt">${esc(i.vex ? i.mc_version : i.name)}</span><span class="vs">${esc(i.mc_version)} · ${loaderName(i)}</span></button>`;
}
function renderVersions(anim = false) {
  if (!S.instances.some((i) => i.id === vSel)) vSel = selectedInstance()?.id || null;
  const q = $("#vQ").value.trim().toLowerCase();
  const match = (i) => !q || i.name.toLowerCase().includes(q) || i.mc_version.includes(q);
  const kindOf = (i) => (i.vex ? "vex" : i.modpack ? "modpacks" : "custom");
  const ungrouped = (i) => !i.group && match(i);
  const groups = [
    ["vex", "VexClient", "Grouped by Minecraft version", sorted(S.instances.filter((i) => i.vex && ungrouped(i))), null],
    ["custom", "Custom", "Your own instances", sorted(S.instances.filter((i) => !i.vex && !i.modpack && ungrouped(i))), null],
    ["modpacks", "Modpacks", "Installed from Modrinth", sorted(S.instances.filter((i) => i.modpack && ungrouped(i))), null],
    ...allGroups().map((g) => ["group", g, "Group", sorted(S.instances.filter((i) => i.group === g && match(i) && (vFilter === "all" || kindOf(i) === vFilter))), g]),
  ].filter(([k, , , l, g]) => (k === "group" ? vFilter === "all" || l.length : (vFilter === "all" || vFilter === k) && l.length) && (l.length || !q));
  const box = $("#versionGroups");
  const firstPaint = !box.dataset.done;
  box.dataset.done = "1";
  let n = 0;
  box.innerHTML = groups.map(([, h, s, l, g]) => `<div class="group-h" ${g ? `data-group="${esc(g)}" title="Right-click to rename or delete"` : ""}>${esc(h)} <span>${s}${g ? ` · ${l.length}` : ""}</span></div><div class="vgrid ${vView}">${l.map((i) => vcard(i, n++, anim || firstPaint)).join("") || (g ? '<div class="empty small" style="grid-column:1/-1">Empty. Right-click an instance and choose Move to ' + esc(g) + '.</div>' : "")}</div>`).join("")
    || `<div class="empty">${q ? "No instances match." : vFilter === "modpacks" ? "No modpacks yet. Find one under Browse › Modpacks." : "No instances here yet. Press New instance to make one."}</div>`;
  $$("#versionGroups .vcard").forEach((c) => {
    c.onclick = () => { if (vSel === c.dataset.id) return; vSel = c.dataset.id; $$("#versionGroups .vcard").forEach((x) => x.classList.toggle("sel", x === c)); renderSide(true); };
    c.ondblclick = () => openInstance(c.dataset.id);
  });
  renderSide(false);
}
function renderSide(swap) {
  const i = S.instances.find((x) => x.id === vSel);
  const side = $("#vSide");
  if (!i) { side.innerHTML = `<div class="empty">Pick a version</div>`; return; }
  const running = S.running.includes(i.id);
  side.classList.toggle("swap", swap);
  if (swap) { side.style.animation = "none"; void side.offsetWidth; side.style.animation = ""; }
  side.innerHTML = `<div class="art"><span class="img" style="background-image:url('${coverFor(i)}')"></span><span class="chip">${i.vex ? "VexClient" : i.modpack ? "Modpack" : "Custom"}</span></div>
    <div class="inf"><h2>${esc(i.name)}</h2><div class="sub">${esc(i.mc_version)} · ${loaderName(i)}</div>
      <div class="kv"><div>Minecraft<b>${esc(i.mc_version)}</b></div><div>Loader<b>${loaderName(i)}</b></div><div>Play time<b>${dur(i.play_seconds)}</b></div><div>Last played<b>${ago(i.last_played)}</b></div></div>
      <div class="desc">${esc(describe(i))}</div>
      <div class="acts"><button class="btn ${running ? "danger" : "primary"}" id="sideLaunch" ${busy ? "disabled" : ""}>${busy === i.id ? "Preparing…" : running ? "Close game" : "Launch"}</button>
        <button class="sq-btn sm" id="sideOpen" title="Open">${ICON.gear}</button><button class="sq-btn sm" id="sideFolder" title="Open folder">${ICON.folder}</button></div></div>`;
  $("#sideLaunch").onclick = () => (running ? invoke("stop_game", { id: i.id }) : play(i.id));
  $("#sideOpen").onclick = () => openInstance(i.id);
  $("#sideFolder").onclick = () => invoke("open_folder", { id: i.id });
}

// ---------- instance page ----------
function openInstance(id, tab = "overview", from = page === "home" ? "home" : "versions") {
  currentInst = S.instances.find((i) => i.id === id);
  if (!currentInst) return;
  instTab = tab;
  instFrom = from;
  $("#instBack span").textContent = from === "home" ? "Back to Home" : "Back to Library";
  renderInstanceHead();
  go("instance");
  setTab($("#instTabs"), $(`#instTabs [data-tab="${tab}"]`));
  renderInstBody();
}
$("#instBack").onclick = () => go(instFrom);
function renderInstanceHead() {
  const i = currentInst;
  $("#instName").textContent = titleRev(i);
  $("#instSub").textContent = describe(i);
  const running = S.running.includes(i.id);
  const b = $("#instPlay");
  b.textContent = busy === i.id ? "Preparing…" : running ? "Close game" : "Launch";
  b.className = "btn big " + (running ? "danger" : "primary");
  b.disabled = !!busy;
}
$("#instFolder").onclick = () => invoke("open_folder", { id: currentInst.id });
$("#instCover").onclick = () => openCoverPicker(currentInst);
$("#instPlay").onclick = () => (S.running.includes(currentInst.id) ? invoke("stop_game", { id: currentInst.id }) : play(currentInst.id));
$$("#instTabs button").forEach((b) => (b.onclick = () => { instTab = b.dataset.tab; setTab($("#instTabs"), b); renderInstBody(); }));

function renderInstBody() {
  const body = $("#instBody");
  const i = currentInst;
  if (instTab === "overview") return renderOverview(body, i);
  if (instTab === "logs") return renderLogs(body, i);
  if (instTab === "screenshots") return renderShots(body, i);
  if (instTab === "worlds") return renderWorlds(body, i);
  if (instTab === "datapacks") return renderDatapacks(body, i);
  if (instTab === "settings") return renderInstSettings(body, i);
  return renderContent(body, i, instTab);
}

// ---------- overview ----------
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
let whenMode = "day", rangeDays = 14;
const dayKey = (d) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
function streaks(ss) {
  const days = new Set(ss.map((s) => dayKey(new Date(s.start * 1000))));
  const d = new Date(); d.setHours(0, 0, 0, 0);
  if (!days.has(dayKey(d))) d.setDate(d.getDate() - 1); // a streak still counts until today ends
  let cur = 0;
  while (days.has(dayKey(d))) { cur++; d.setDate(d.getDate() - 1); }
  const sortedDays = [...new Set(ss.map((s) => { const x = new Date(s.start * 1000); x.setHours(0, 0, 0, 0); return x.getTime(); }))].sort((a, b) => a - b);
  let best = 0, run = 0, prev = null;
  for (const t of sortedDays) { run = prev !== null && Math.round((t - prev) / 86400000) === 1 ? run + 1 : 1; best = Math.max(best, run); prev = t; }
  return { cur, best, days: days.size };
}
function renderOverview(body, i) {
  const ss = (i.sessions || []).map(([start, len]) => ({ start, len }));
  const sum = ss.reduce((a, s) => a + s.len, 0);
  const st = streaks(ss);
  const tiles = [
    ["wide", "Total playtime", `${dur(i.play_seconds)}<small>over ${ss.length} session${ss.length === 1 ? "" : "s"}</small>`],
    ["", "Sessions", ss.length], ["", "Avg / session", ss.length ? dur(sum / ss.length) : "0m"],
    ["", "Longest session", dur(Math.max(0, ...ss.map((s) => s.len)))], ["", "Day streak", st.cur + "d"], ["", "Best streak", st.best + "d"], ["", "Days played", st.days],
  ];
  body.innerHTML = `<div class="tb-head"><div><h3>Overview</h3><div class="sub">Play history for ${esc(title(i))}</div></div></div>
    ${ss.length ? "" : '<div class="banner">No sessions recorded for this instance yet. Launch it and come back!</div>'}
    <div class="tiles">${tiles.map(([c, l, v], n) => `<div class="tile ${c} anim" ${stagger(n)}><div class="tl">${l}</div><div class="tv">${v}</div></div>`).join("")}</div>
    <div class="chart" id="cDaily"></div>
    <div class="chart" id="cWhen"></div>`;
  drawDaily(ss);
  drawWhen(ss);
}
function bars(values, labels, everyN = 1) {
  const max = Math.max(...values, 0);
  const top = max <= 0 ? 60 : max <= 3600 ? Math.ceil(max / 600) * 600 : Math.ceil(max / 3600) * 3600;
  const grid = [1, 0.5, 0].map((f) => `<div class="gl" style="bottom:${f * 100}%"><span>${dur(top * f)}</span></div>`).join("");
  const cols = values.map((v, n) => `<div class="b ${v ? "" : "zero"}" title="${esc(labels[n])}: ${dur(v)}"><i data-h="${top ? (v / top) * 100 : 0}" style="height:0"></i></div>`).join("");
  const xl = labels.map((l, n) => `<span>${n % everyN === 0 ? esc(l) : ""}</span>`).join("");
  return `<div class="bars">${grid}${cols}</div><div class="xl">${xl}</div>`;
}
const growBars = (el) => requestAnimationFrame(() => requestAnimationFrame(() => $$(".b i", el).forEach((b) => (b.style.height = b.dataset.h + "%"))));
function drawWhen(ss) {
  const el = $("#cWhen");
  const day = Array(7).fill(0), hour = Array(24).fill(0);
  ss.forEach((s) => { const d = new Date(s.start * 1000); day[d.getDay()] += s.len; hour[d.getHours()] += s.len; });
  const best = day.indexOf(Math.max(...day));
  const vals = whenMode === "day" ? day : hour;
  el.innerHTML = `<div class="chart-head"><div><h4>When you play</h4><p>${ss.length ? `Most active on ${DAYS[best]}` : "No sessions yet"}</p></div><div class="grow"></div>
    <div class="seg"><button data-w="day" class="${whenMode === "day" ? "active" : ""}">Day</button><button data-w="hour" class="${whenMode === "hour" ? "active" : ""}">Hour</button></div></div>
    ${bars(vals, whenMode === "day" ? DAYS : hour.map((_, h) => `${h}:00`), whenMode === "day" ? 1 : 3)}`;
  $$("[data-w]", el).forEach((b) => (b.onclick = () => { whenMode = b.dataset.w; drawWhen(ss); }));
  growBars(el);
}
function drawDaily(ss) {
  const el = $("#cDaily");
  const today = new Date(); today.setHours(0, 0, 0, 0);
  const days = [...Array(rangeDays)].map((_, n) => { const d = new Date(today); d.setDate(d.getDate() - (rangeDays - 1 - n)); return d; });
  const idx = new Map(days.map((d, n) => [dayKey(d), n]));
  const vals = Array(rangeDays).fill(0);
  ss.forEach((s) => { const n = idx.get(dayKey(new Date(s.start * 1000))); if (n != null) vals[n] += s.len; });
  const sum = vals.reduce((a, b) => a + b, 0);
  const f = (d) => d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
  el.innerHTML = `<div class="chart-head"><div><h4>Daily playtime</h4><p>${dur(sum)} · ${f(days[0])} – ${f(days[days.length - 1])}</p></div><div class="grow"></div>
    <div class="seg">${[[14, "2W"], [30, "1M"], [90, "3M"]].map(([n, l]) => `<button data-r="${n}" class="${rangeDays === n ? "active" : ""}">${l}</button>`).join("")}</div></div>
    <div class="legend"><i></i>Total <b>${dur(sum)}</b></div>
    ${bars(vals, days.map(f), rangeDays <= 14 ? 2 : rangeDays <= 30 ? 5 : 15)}`;
  $$("[data-r]", el).forEach((b) => (b.onclick = () => { rangeDays = +b.dataset.r; drawDaily(ss); }));
  growBars(el);
}

// ---------- logs ----------
let logSel = null, logLevel = "all", logText = "";
const LEVEL = { errors: /\bERROR\b|Exception|\bFATAL\b/, warnings: /\bWARN\b/, info: /\bINFO\b/, debug: /\bDEBUG\b|\bTRACE\b/ };
function colorize(lines) {
  const q = $("#logQ")?.value.trim().toLowerCase() || "";
  return lines
    .filter((l) => (logLevel === "all" || LEVEL[logLevel].test(l)) && (!q || l.toLowerCase().includes(q)))
    .map((l) => { const e = esc(l); return LEVEL.errors.test(l) ? `<span class="e">${e}</span>` : LEVEL.warnings.test(l) ? `<span class="w">${e}</span>` : LEVEL.debug.test(l) ? `<span class="d">${e}</span>` : e; })
    .join("\n");
}
function showLog() {
  const v = $("#logView");
  if (!v) return;
  const lines = logSel === "live" ? liveLog[currentInst.id] || [] : logText ? logText.split("\n") : [];
  v.innerHTML = colorize(lines) || '<span class="d">Nothing to show.</span>';
  v.scrollTop = v.scrollHeight;
}
async function renderLogs(body, i) {
  const files = await invoke("list_logs", { id: i.id }).catch(() => []);
  const hasLive = (liveLog[i.id] || []).length > 0;
  if (!logSel || (logSel === "live" && !hasLive) || (logSel !== "live" && !files.some((f) => f.name === logSel))) logSel = hasLive ? "live" : files[0]?.name || null;
  const sel = files.find((f) => f.name === logSel);
  body.innerHTML = `<div class="tb-head">
      <select id="logPick">${hasLive ? `<option value="live">Live output</option>` : ""}${files.map((f) => `<option value="${esc(f.name)}">${esc(f.name)}</option>`).join("")}${!hasLive && !files.length ? "<option>No logs</option>" : ""}</select>
      <span class="muted small">${logSel === "live" ? "Streaming from the running game" : sel ? new Date(sel.modified * 1000).toLocaleString() : "No logs recorded yet"}</span>
      <div class="grow"></div>
      <button class="sq-btn sm" id="logFolder" title="Open folder">${ICON.folder}</button>
      <button class="btn" id="logRefresh">${ICON.refresh}Refresh</button></div>
    <div class="logbox"><div class="logbar"><div class="search">${ICON.search}<input id="logQ" placeholder="Search the log"></div>
      <div class="seg" id="logLv">${["all", "errors", "warnings", "info", "debug"].map((l) => `<button data-lv="${l}" class="${logLevel === l ? "active" : ""}">${l[0].toUpperCase() + l.slice(1)}</button>`).join("")}</div></div>
      <pre class="console" id="logView"></pre></div>`;
  if (logSel) $("#logPick").value = logSel;
  $("#logPick").onchange = () => { logSel = $("#logPick").value; renderLogs(body, i); };
  $("#logFolder").onclick = () => invoke("open_folder", { id: i.id });
  $("#logRefresh").onclick = () => renderLogs(body, i);
  $("#logQ").oninput = showLog;
  $$("[data-lv]", body).forEach((b) => (b.onclick = () => { logLevel = b.dataset.lv; $$("[data-lv]", body).forEach((x) => x.classList.toggle("active", x === b)); showLog(); }));
  logText = logSel && logSel !== "live" ? await invoke("read_log", { id: i.id, name: logSel }).catch((e) => String(e)) : "";
  showLog();
}
function logLine(id, line) {
  const l = (liveLog[id] = liveLog[id] || []);
  l.push(line);
  if (l.length > 5000) l.splice(0, l.length - 4000);
  if (page === "instance" && currentInst?.id === id && instTab === "logs") {
    if (logSel !== "live" || !$("#logView")) return renderLogs($("#instBody"), currentInst);
    clearTimeout(logLine.t);
    logLine.t = setTimeout(showLog, 120);
  }
}

// ---------- screenshots ----------
const shotCache = new Map();
async function renderShots(body, i) {
  const shots = await invoke("list_screenshots", { id: i.id }).catch(() => []);
  body.innerHTML = `<div class="tb-head"><div><h3>Screenshots</h3><div class="sub">${shots.length} screenshot${shots.length === 1 ? "" : "s"} · press F2 in game to take one</div></div><div class="grow"></div><button class="sq-btn sm" id="shotFolder" title="Open folder">${ICON.folder}</button></div>
    ${shots.length ? `<div class="shots">${shots.map((s, n) => `<div class="shot anim" ${stagger(n)} data-shot="${esc(s.name)}"><span>${new Date(s.modified * 1000).toLocaleString()}</span></div>`).join("")}</div>` : '<div class="empty">No screenshots yet.</div>'}`;
  $("#shotFolder").onclick = () => invoke("open_folder", { id: i.id });
  const load = async (el) => {
    const key = i.id + "/" + el.dataset.shot;
    if (!shotCache.has(key)) shotCache.set(key, await invoke("read_screenshot", { id: i.id, name: el.dataset.shot }).catch(() => ""));
    el.style.backgroundImage = `url(${shotCache.get(key)})`;
  };
  const io = new IntersectionObserver((entries) => entries.forEach((e) => { if (e.isIntersecting) { io.unobserve(e.target); load(e.target); } }));
  $$(".shot", body).forEach((el) => {
    io.observe(el);
    el.onclick = async () => {
      await load(el);
      const name = el.dataset.shot;
      openModal(`<div class="ins-head"><h3>${esc(name)}</h3><button class="x" data-close title="Close">${ICON.x}</button></div><img src="${shotCache.get(i.id + "/" + name)}" alt="">
        <div class="modal-foot"><button class="btn danger" id="shotDel">Delete</button><button class="btn" id="shotOpen">Open folder</button></div>`, "viewer");
      $("#shotOpen").onclick = () => invoke("open_folder", { id: i.id });
      $("#shotDel").onclick = () => confirmModal("Delete this screenshot?", `${name} will be removed from this PC. This can't be undone.`, "Delete", async () => {
        await invoke("delete_screenshot", { id: i.id, name }).catch((e) => toast(String(e), true));
        shotCache.delete(i.id + "/" + name);
        renderShots(body, i);
      });
    };
  });
}

// ---------- worlds ----------
async function renderWorlds(body, i) {
  const worlds = await invoke("list_worlds", { id: i.id }).catch(() => []);
  body.innerHTML = `<div class="tb-head"><div><h3>Worlds</h3><div class="sub">${worlds.length} world${worlds.length === 1 ? "" : "s"} saved in this instance</div></div><div class="grow"></div><button class="sq-btn sm" id="wFolder" title="Open folder">${ICON.folder}</button></div>
    ${worlds.length ? `<div class="wgrid">${worlds.map((w, n) => `<div class="wcard anim" ${stagger(n)}>
        <div class="wi" style="${w.icon ? `background-image:url(${w.icon})` : ""}">${w.icon ? "" : ICON.globe}</div>
        <div style="flex:1;min-width:0"><div class="wt">${esc(w.folder)}</div><div class="wm">Played ${ago(w.modified)} · ${w.datapacks} data pack${w.datapacks === 1 ? "" : "s"}</div></div>
        <button class="x" data-world="${esc(w.folder)}" title="Delete world">${ICON.x}</button></div>`).join("")}</div>` : '<div class="empty">No worlds yet. Make one in game.</div>'}`;
  $("#wFolder").onclick = () => invoke("open_folder", { id: i.id });
  $$("[data-world]", body).forEach((b) => (b.onclick = () => confirmModal(`Delete ${b.dataset.world}?`, "This world and everything built in it will be removed from this PC. This can't be undone.", "Delete world", async () => {
    await invoke("delete_world", { id: i.id, folder: b.dataset.world }).catch((e) => toast(String(e), true));
    renderWorlds(body, i);
  })));
}

// ---------- data packs ----------
let dpWorld = null;
async function renderDatapacks(body, i) {
  const worlds = await invoke("list_worlds", { id: i.id }).catch(() => []);
  if (!worlds.length) {
    body.innerHTML = `<div class="tb-head"><div><h3>Data packs</h3><div class="sub">Data packs belong to a world</div></div></div><div class="empty">No worlds yet. Make a world in game, then add data packs to it here.</div>`;
    return;
  }
  if (!worlds.some((w) => w.folder === dpWorld)) dpWorld = worlds[0].folder;
  const files = await invoke("list_content", { id: i.id, kind: "datapack:" + dpWorld }).catch(() => []);
  body.innerHTML = `<div class="tb-head"><select id="dpWorld">${worlds.map((w) => `<option value="${esc(w.folder)}">${esc(w.folder)}</option>`).join("")}</select>
      <span class="muted small">${files.length} data pack${files.length === 1 ? "" : "s"}</span><div class="grow"></div>
      <button class="btn primary" id="dpAdd">${ICON.plus}Add Content</button></div>
    ${files.length ? `<div class="cgrid">${files.map((f, n) => contentCard(f, n)).join("")}</div>` : '<div class="empty">No data packs in this world yet.</div>'}`;
  $("#dpWorld").value = dpWorld;
  $("#dpWorld").onchange = () => { dpWorld = $("#dpWorld").value; renderDatapacks(body, i); };
  $("#dpAdd").onclick = () => { browse.kind = "datapack"; browse.target = i.id; browse.from = i.id; browse.world = dpWorld; go("browse"); };
  bindContent(body, i, "datapack:" + dpWorld, () => renderDatapacks(body, i));
}

// ---------- mods / shaders / textures ----------
let cFilter = "all", cView = "grid";
function contentCard(f, n) {
  return `<div class="ccard anim ${f.enabled ? "" : "off"}" ${stagger(n)} data-toggle="${esc(f.file)}" data-managed="${f.managed ? 1 : ""}" title="${f.managed ? "Installed by the launcher" : f.enabled ? "Click to disable" : "Click to enable"}">
    <div class="ct"><div class="ci">${ICON.file}</div><div style="min-width:0"><div class="cn">${esc(f.name)}</div><div class="cm">${f.managed ? "Bundled · " : "Local · "}${(f.size / 1048576).toFixed(1)} MB${f.enabled ? "" : " · Disabled"}</div></div></div>
    ${f.managed ? "" : `<button class="cx" data-del="${esc(f.file)}" title="Remove">${ICON.x}</button>`}</div>`;
}
function bindContent(body, i, kind, redraw) {
  $$("[data-toggle]", body).forEach((c) => (c.onclick = async (e) => {
    const del = e.target.closest("[data-del]");
    if (del) {
      await invoke("delete_content", { id: i.id, kind, file: del.dataset.del }).catch((er) => toast(String(er), true));
      return redraw();
    }
    if (c.dataset.managed) return toast("VexClient and Fabric API are kept up to date by the launcher");
    await invoke("toggle_content", { id: i.id, kind, file: c.dataset.toggle }).catch((er) => toast(String(er), true));
    redraw();
  }));
}
const moduleCard = (m, n) => `<div class="ccard mod-b anim" ${stagger(n)} title="Turn it on in game from the VexClient menu"><div class="ct"><div class="ci"><svg viewBox="0 0 24 24">${m.icon}</svg></div><div style="min-width:0"><div class="cn">${esc(m.name)}</div><div class="cm">by VexClient · Built-in</div></div></div><div class="cd">${esc(m.desc)}</div></div>`;
async function renderContent(body, i, kind) {
  const files = await invoke("list_content", { id: i.id, kind }).catch(() => []);
  const what = { mod: "mods", resourcepack: "resource packs", shader: "shader packs" }[kind];
  // VexClient instances list their built-in modules in the Mods tab, filtered like OneClient's bundled mods.
  const withModules = kind === "mod" && i.vex;
  const chips = withModules ? [["all", "All"], ["HUD", "HUD"], ["Visuals", "Visuals"], ["Utility", "Utility"], ["local", "Local"]] : [["all", "All"], ["on", "Enabled"], ["off", "Disabled"]];
  if (!chips.some(([k]) => k === cFilter)) cFilter = "all";
  body.innerHTML = `<div class="tb-head">
      <div class="chips-f">${chips.map(([k, l]) => `<button data-cf="${k}" class="${cFilter === k ? "active" : ""}">${l}</button>`).join("")}</div>
      <div class="grow"></div>
      <div class="search">${ICON.search}<input id="cQ" placeholder="Search…"></div>
      <div class="seg icons"><button data-cv="list" class="${cView === "list" ? "active" : ""}" title="List">${ICON.list}</button><button data-cv="grid" class="${cView === "grid" ? "active" : ""}" title="Grid">${ICON.dots}</button></div>
      <button class="sq-btn sm" id="cFolder" title="Open folder">${ICON.folder}</button>
      <button class="btn primary" id="cBrowse">${ICON.plus}Add Content</button></div>
    <div id="cList"></div>`;
  const draw = () => {
    const q = $("#cQ").value.trim().toLowerCase();
    const hit = (s) => !q || s.toLowerCase().includes(q);
    let html = "", n = 0;
    if (withModules && cFilter !== "local") html += modules.filter((m) => (cFilter === "all" || m.cat === cFilter) && (hit(m.name) || hit(m.desc))).map((m) => moduleCard(m, n++)).join("");
    if (!withModules || cFilter === "all" || cFilter === "local") html += files.filter((f) => (withModules || cFilter === "all" || (cFilter === "on") === f.enabled) && hit(f.name)).map((f) => contentCard(f, n++)).join("");
    $("#cList").innerHTML = html ? `<div class="cgrid ${cView}">${html}</div>` : `<div class="empty">${files.length ? "Nothing matches." : `No ${what} yet.`}</div>`;
    bindContent(body, i, kind, () => renderContent(body, i, kind));
  };
  $("#cQ").oninput = draw;
  $$("[data-cf]", body).forEach((b) => (b.onclick = () => { cFilter = b.dataset.cf; $$("[data-cf]", body).forEach((x) => x.classList.toggle("active", x === b)); draw(); }));
  $$("[data-cv]", body).forEach((b) => (b.onclick = () => { cView = b.dataset.cv; $$("[data-cv]", body).forEach((x) => x.classList.toggle("active", x === b)); draw(); }));
  $("#cFolder").onclick = () => invoke("open_folder", { id: i.id });
  $("#cBrowse").onclick = () => { browse.kind = kind; browse.target = i.id; browse.from = i.id; go("browse"); };
  draw();
}

// ---------- instance settings ----------
async function renderInstSettings(body, i) {
  const row = (icon, t, d, ctl) => `<div class="srow">${icon}<div class="stx"><b>${t}</b><span>${d}</span></div><div class="sctl">${ctl}</div></div>`;
  body.innerHTML = `<div class="set-h">Instance</div>
    ${row(ICON.edit, "Instance Details", "Change this instance's name and cover image, or remove it from your list.", `<button class="btn sm" id="isEdit">Edit</button><button class="btn sm danger" id="isDel">Delete</button>`)}
    ${row(ICON.refresh, "Check for Updates", "Run the same update checks as pressing Launch: the loader, VexClient and Fabric API.", `<button class="btn sm" id="isUpd">Check for Updates</button>`)}
    ${row(ICON.folder, "Game Directory", "Worlds, mods, screenshots and settings for this instance live in its own folder.", `<button class="btn sm" id="isDir">Open folder</button>`)}
    ${row(ICON.layers, "Fabric Loader", i.loader === "fabric" ? "Which Fabric Loader version to run." : "Vanilla instances don't use a loader.", `<select id="isLoader" ${i.loader !== "fabric" ? "disabled" : ""}><option value="">Newest stable</option></select>`)}
    <div class="set-h">Java &amp; Memory</div>
    ${row(ICON.mem, "Memory", `How much RAM this instance may use. 0 uses the launcher default (${S.config.memory_mb} MB).`, `<input type="range" id="isMem" min="0" max="16384" step="512" value="${i.memory_mb || 0}"><span class="muted small" id="isMemV" style="width:70px;text-align:right"></span>`)}
    ${row(ICON.java, "Java Arguments", "Extra arguments added when the game starts.", `<input type="text" id="isJvm" value="${esc(i.jvm_args)}" placeholder="-XX:+UseZGC">`)}
    <div class="set-h">Window</div>
    ${row(ICON.screen, "Window Size", "0 × 0 uses the launcher default.", `<input type="number" id="isW" min="0" value="${i.width || 0}"><span class="muted">×</span><input type="number" id="isH" min="0" value="${i.height || 0}">`)}`;
  $$(".srow", body).forEach((r, n) => { r.classList.add("anim"); r.style.setProperty("--i", n); });
  const memV = () => ($("#isMemV").textContent = +$("#isMem").value ? `${$("#isMem").value} MB` : "Default");
  memV();
  const save = async (patch) => {
    try { await invoke("update_instance", { instance: { ...currentInst, ...patch } }); await refresh(); toast("Saved"); } catch (e) { toast(String(e), true); }
  };
  $("#isMem").oninput = memV;
  $("#isMem").onchange = () => save({ memory_mb: +$("#isMem").value });
  $("#isJvm").onchange = () => save({ jvm_args: $("#isJvm").value });
  $("#isW").onchange = $("#isH").onchange = () => save({ width: +$("#isW").value, height: +$("#isH").value });
  $("#isLoader").onchange = () => save({ loader_version: $("#isLoader").value });
  $("#isDir").onclick = () => invoke("open_folder", { id: i.id });
  $("#isUpd").onclick = () => toast("Updates are checked every time you press Launch: VexClient, Fabric API and the loader are kept current then.");
  if (i.loader === "fabric") {
    invoke("fabric_loaders", { mc: i.mc_version }).then((ls) => {
      $("#isLoader").innerHTML += ls.slice(0, 30).map((l) => `<option ${l.version === i.loader_version ? "selected" : ""}>${esc(l.version)}</option>`).join("");
    }).catch(() => {});
  }
  $("#isEdit").onclick = () => openCoverPicker(i, true);
  $("#isDel").onclick = () => confirmModal(`Delete ${i.name}?`, "This removes its worlds, mods and settings from this PC. It can't be undone.", "Delete", async () => {
    try { await invoke("delete_instance", { id: i.id }); currentInst = null; await refresh(); go("versions"); } catch (e) { toast(String(e), true); }
  });
}

/** Instance details: name and cover art (the four defaults, the extra skies, or a picture from this PC). */
function openCoverPicker(i, withName = true) {
  let pickedName = i.name;
  openModal(`<h3>Instance details</h3>
    ${withName ? `<div class="field"><label>Name</label><input id="edName" value="${esc(i.name)}"></div>` : ""}
    <div class="field"><label>Cover image</label><div class="cov-prev" id="covPrev" style="background-image:url('${coverFor(i)}')"></div></div>
    <div class="covers">${[...COVERS, ...EXTRA].map((c) => `<div class="cov ${i.cover === c || (!i.cover && c === defaultCover(i.mc_version)) ? "sel" : ""}" data-cov="${c}" style="background-image:url('${c}')"></div>`).join("")}</div>
    <div class="modal-foot" style="justify-content:space-between"><div style="display:flex;gap:8px"><button class="btn" id="covUp">${ICON.image}Upload your own</button><button class="btn" id="covReset">Use default</button></div>
      <div style="display:flex;gap:8px"><button class="btn" data-close>Close</button>${withName ? '<button class="btn primary" id="edSave">Save</button>' : ""}</div></div>`, true);
  $("#modal").style.width = "min(560px, calc(100vw - 60px))";
  const apply = async (cover) => {
    try {
      await invoke("set_cover", { id: i.id, cover });
      await refresh();
      i = S.instances.find((x) => x.id === i.id) || i;
      $("#covPrev").style.backgroundImage = `url('${coverFor(i)}')`;
      $$("[data-cov]").forEach((c) => c.classList.toggle("sel", c.dataset.cov === (cover || defaultCover(i.mc_version))));
    } catch (e) { toast(String(e), true); }
  };
  $$("[data-cov]").forEach((c) => (c.onclick = () => apply(c.dataset.cov === defaultCover(i.mc_version) ? "" : c.dataset.cov)));
  $("#covReset").onclick = () => apply("");
  $("#covUp").onclick = () => {
    const input = $("#coverFile");
    input.value = "";
    input.onchange = () => {
      const f = input.files[0];
      if (!f) return;
      if (f.size > 15 * 1048576) return toast("That picture is over 15 MB", true);
      const reader = new FileReader();
      reader.onload = async () => {
        const data = String(reader.result).split(",")[1] || "";
        const ext = (f.name.split(".").pop() || "png").toLowerCase();
        try {
          await invoke("upload_cover", { id: i.id, ext, data });
          await refresh();
          i = S.instances.find((x) => x.id === i.id) || i;
          const url = await invoke("read_cover", { id: i.id });
          customCovers[i.id + "|" + i.cover] = url;
          $("#covPrev").style.backgroundImage = `url('${url}')`;
          $$("[data-cov]").forEach((c) => c.classList.remove("sel"));
          render();
          toast("Cover updated");
        } catch (e) { toast(String(e), true); }
      };
      reader.readAsDataURL(f);
    };
    input.click();
  };
  if (withName) $("#edSave").onclick = async () => {
    pickedName = $("#edName").value.trim() || i.name;
    try { await invoke("update_instance", { instance: { ...i, name: pickedName } }); closeModal(); await refresh(); toast("Saved"); } catch (e) { toast(String(e), true); }
  };
}

// ---------- new instance ----------
/** New instance dialog. With `hit` (from the install popup) only versions the project supports are offered,
 *  and `after` runs once it exists (or on Cancel). */
async function newInstance(after, hit) {
  openModal(`<h3>New ${hit ? "instance for " + esc(hit.title) : "instance"}</h3>
    <div class="field"><label>Name</label><input id="niName" placeholder="My instance"></div>
    <div class="field"><label class="check"><input type="checkbox" id="niVex" checked> Install VexClient</label><span class="hint">VexClient runs on Fabric for ${S.vex_versions.join(", ")}.</span></div>
    <div class="field-row">
      <div class="field"><label>Minecraft version</label><select id="niMc"></select></div>
      <div class="field"><label>Loader</label><select id="niLoader"><option value="fabric">Fabric</option><option value="vanilla">Vanilla</option></select></div>
    </div>
    <div class="modal-foot"><button class="btn" id="niCancel">Cancel</button><button class="btn primary" id="niCreate">Create</button></div>`, true);
  let all = [];
  const fill = () => {
    const vex = $("#niVex").checked;
    $("#niLoader").disabled = vex || (hit && browse.kind === "mod");
    if (vex || (hit && browse.kind === "mod")) $("#niLoader").value = "fabric";
    let list = vex ? all.filter((v) => S.vex_versions.some((b) => v === b || (b.startsWith("26.") && v.startsWith(b + ".")))) : all;
    if (hit) list = list.filter((v) => (hit.versions || []).includes(v));
    $("#niMc").innerHTML = list.map((v) => `<option>${esc(v)}</option>`).join("") || `<option value="">No matching version</option>`;
  };
  try { all = await invoke("mc_versions"); } catch (e) { all = ["26.3", "26.2", "26.1.2", "1.21.11"]; }
  fill();
  $("#niVex").onchange = fill;
  $("#niCancel").onclick = () => (after ? after() : closeModal());
  $("#niCreate").onclick = async () => {
    if (!$("#niMc").value) return toast("Pick a Minecraft version", true);
    try {
      const inst = await invoke("create_instance", { name: $("#niName").value || `${$("#niVex").checked ? "VexClient" : "Minecraft"} ${$("#niMc").value}`, mc: $("#niMc").value, loader: $("#niLoader").value, loaderVersion: "", vex: $("#niVex").checked });
      await refresh();
      if (after) return after(inst);
      closeModal();
      openInstance(inst.id, "overview", "versions");
    } catch (e) { toast(String(e), true); }
  };
}

// ---------- browse (Modrinth) ----------
const PER = 24;
const browse = { kind: "mod", offset: 0, total: 0, target: null, from: null, world: null, cats: new Set(), view: "grid", hits: [], installed: new Set() };
const catCache = {};
const KIND_TITLE = { mod: "Mods", resourcepack: "Textures", shader: "Shaders", datapack: "Data packs", modpack: "Modpacks" };
const targetInst = () => S.instances.find((i) => i.id === browse.target) || null;

function openBrowse() {
  if (browse.target === null || (browse.target && !targetInst())) browse.target = selectedInstance()?.id || "";
  $("#browseBackLabel").textContent = browse.from ? "Back to Instance" : "Back to Home";
  targetLabel();
  $(".for").classList.toggle("hidden", browse.kind === "modpack");
  setTab($("#kindSeg"), $(`#kindSeg [data-kind="${browse.kind}"]`));
  $("#browseTitle").textContent = `Browse ${KIND_TITLE[browse.kind]}`;
  setBg(targetInst() || selectedInstance());
  loadCats();
  newSearch();
}
$("#browseBack").onclick = () => (browse.from && S.instances.some((i) => i.id === browse.from) ? openInstance(browse.from, browse.kind.startsWith("datapack") ? "datapacks" : browse.kind) : go("home"));
function targetLabel() {
  const t = targetInst();
  $("#targetLabel").textContent = t ? `${title(t)} · ${t.name}` : "Choose when installing";
}
function setTarget(id) {
  browse.target = id;
  browse.installed.clear();
  targetLabel();
  setBg(targetInst() || selectedInstance());
  newSearch();
}
$("#target").onclick = () => pickInstance(browse.target, (id) => setTarget(id), true);

/** Big instance picker with cover cards, like OneClient's. onPick(id) gets "" for "choose when installing". */
let pkTab = "all", pkSort = "default";
function pickInstance(current, onPick, allowAsk = false) {
  const tabs = [["all", "All"], ["vex", "VexClient"], ["custom", "Custom"], ["modpacks", "Modpacks"]]
    .filter(([k]) => k === "all" || S.instances.some((i) => (k === "vex" ? i.vex : k === "modpacks" ? i.modpack : !i.vex && !i.modpack)));
  if (!tabs.some(([k]) => k === pkTab)) pkTab = "all";
  openModal(`<div class="pk-head"><div class="ul" id="pkTabs"><i class="ul-ind"></i>${tabs.map(([k, l]) => `<button data-pk="${k}" class="${pkTab === k ? "active" : ""}">${l}</button>`).join("")}</div>
      <div class="grow"></div><div class="search">${ICON.search}<input id="pkQ" placeholder="Search instances"></div>
      <button class="sq-btn sm" id="pkSort" title="Sort"><svg viewBox="0 0 24 24"><path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/></svg></button>
      <button class="x" data-close title="Close">${ICON.x}</button></div>
    <div class="pk-body"><div class="pk-grid" id="pkGrid"></div></div>`, "picker");
  const draw = () => {
    const q = $("#pkQ").value.trim().toLowerCase();
    const prev = vSort; vSort = pkSort;
    const list = sorted(S.instances.filter((i) => (pkTab === "all" || (pkTab === "vex" ? i.vex : pkTab === "modpacks" ? i.modpack : !i.vex && !i.modpack))
      && (!q || i.name.toLowerCase().includes(q) || i.mc_version.includes(q))));
    vSort = prev;
    $("#pkGrid").innerHTML = list.map((i, n) => `<button class="vcard anim ${i.id === current ? "sel" : ""}" ${stagger(n)} data-pick="${esc(i.id)}" title="${esc(i.name)}">
        <span class="art" style="background-image:url('${coverFor(i)}')"></span>${S.running.includes(i.id) ? '<span class="badge ok vr">Running</span>' : ""}
        <span class="vt">${esc(i.vex ? title(i) : i.name)}</span><span class="vs">${esc(i.mc_version)} · ${loaderName(i)}${i.vex ? "" : " · " + esc(title(i))}</span></button>`).join("")
      + (allowAsk && !q ? `<button class="pk-ask anim ${current ? "" : "sel"}" ${stagger(list.length)} data-pick=""><div><b>Choose when installing</b>Pick the instance each time you press Install</div></button>` : "")
      || '<div class="empty" style="grid-column:1/-1">No instances match.</div>';
    $$("[data-pick]", $("#pkGrid")).forEach((b) => (b.onclick = () => { closeModal(); onPick(b.dataset.pick); }));
  };
  $$("[data-pk]").forEach((b) => (b.onclick = () => { pkTab = b.dataset.pk; setTab($("#pkTabs"), b); draw(); }));
  $("#pkQ").oninput = draw;
  $("#pkSort").onclick = (e) => {
    const m = $("#sortMenu");
    const opts = [["default", "Default order"], ["name", "Name"], ["played", "Last played"], ["playtime", "Most played"], ["version", "Minecraft version"]];
    m.innerHTML = `<div class="mh">Sort by</div>` + opts.map(([k, l]) => `<button data-sort="${k}">${l}<span class="sel">${pkSort === k ? "✓" : ""}</span></button>`).join("");
    m.classList.add("top");
    placeMenu(m, e.currentTarget, 0);
    m.classList.toggle("hidden");
    $$("[data-sort]", m).forEach((b) => (b.onclick = () => { pkSort = b.dataset.sort; m.classList.add("hidden"); draw(); }));
  };
  draw();
  requestAnimationFrame(() => moveInd($("#pkTabs"), $("#pkTabs .ul-ind")));
}
$$("#kindSeg button").forEach((b) => (b.onclick = () => {
  browse.kind = b.dataset.kind;
  browse.cats.clear();
  setTab($("#kindSeg"), b);
  $(".for").classList.toggle("hidden", browse.kind === "modpack");
  $("#browseTitle").textContent = `Browse ${KIND_TITLE[browse.kind]}`;
  loadCats();
  newSearch();
}));
$$("#viewSeg button").forEach((b) => (b.onclick = () => {
  browse.view = b.dataset.view;
  $$("#viewSeg button").forEach((x) => x.classList.toggle("active", x === b));
  $("#results").className = "results " + browse.view;
}));
$("#sort").onchange = newSearch;
let qTimer;
$("#q").oninput = () => { clearTimeout(qTimer); qTimer = setTimeout(newSearch, 300); };

async function loadCats() {
  const kind = browse.kind;
  const box = $("#cats");
  if (!catCache[kind]) {
    box.innerHTML = `<h5>Categories</h5><div class="muted small">Loading…</div>`;
    catCache[kind] = await invoke("modrinth_categories", { kind }).catch(() => []);
  }
  if (browse.kind !== kind) return;
  const groups = {};
  catCache[kind].forEach((c) => (groups[c.header] = groups[c.header] || []).push(c.name));
  const nice = (s) => s.charAt(0).toUpperCase() + s.slice(1);
  box.innerHTML = Object.entries(groups).map(([h, names]) => `<h5>${esc(h)}</h5>${names.sort().map((n) => `<button data-cat="${esc(n)}" class="${browse.cats.has(n) ? "on" : ""}">${esc(nice(n))}</button>`).join("")}`).join("")
    + (browse.cats.size ? `<button class="clear" id="catClear">Clear filters</button>` : "");
  $$("[data-cat]", box).forEach((b) => (b.onclick = () => {
    browse.cats.has(b.dataset.cat) ? browse.cats.delete(b.dataset.cat) : browse.cats.add(b.dataset.cat);
    loadCats();
    newSearch();
  }));
  if ($("#catClear")) $("#catClear").onclick = () => { browse.cats.clear(); loadCats(); newSearch(); };
}

function newSearch() { browse.offset = 0; runSearch(); }
let searchSeq = 0;
async function runSearch() {
  const box = $("#results");
  const seq = ++searchSeq;
  box.className = "results " + browse.view;
  box.innerHTML = `<div class="empty" style="grid-column:1/-1">Searching…</div>`;
  $("#pager").innerHTML = "";
  const t = browse.kind === "modpack" ? null : targetInst();
  if (t && browse.kind === "mod" && t.loader !== "fabric") {
    box.innerHTML = `<div class="empty" style="grid-column:1/-1">${esc(t.name)} is a vanilla instance, so it can't run mods. Pick a Fabric instance above.</div>`;
    $("#pageInfo").textContent = "";
    return;
  }
  try {
    const r = await invoke("modrinth_search", { query: $("#q").value, kind: browse.kind, mc: t ? t.mc_version : "", loader: browse.kind === "mod" ? "fabric" : "", categories: [...browse.cats], offset: browse.offset, sort: $("#sort").value });
    if (seq !== searchSeq) return;
    browse.hits = r.hits || [];
    browse.total = r.total_hits || 0;
    const pages = Math.max(1, Math.ceil(browse.total / PER)), cur = Math.floor(browse.offset / PER) + 1;
    $("#pageInfo").textContent = browse.total ? `${fmt(browse.total)} results · page ${cur} of ${fmt(pages)}` : "";
    box.innerHTML = browse.hits.map(projectCard).join("") || `<div class="empty" style="grid-column:1/-1">Nothing found.</div>`;
    bindResults(box);
    drawPager(cur, pages);
    $("#page-browse").scrollTop = 0;
  } catch (e) {
    if (seq === searchSeq) box.innerHTML = `<div class="empty" style="grid-column:1/-1">Couldn't reach Modrinth: ${esc(e)}</div>`;
  }
}
function drawPager(cur, pages) {
  if (pages <= 1) return;
  const nums = [...new Set([1, cur - 1, cur, cur + 1, pages].filter((n) => n >= 1 && n <= pages))].sort((a, b) => a - b);
  let html = `<button data-pg="1" ${cur === 1 ? "disabled" : ""} title="First">${ICON.first}</button><button data-pg="${cur - 1}" ${cur === 1 ? "disabled" : ""} title="Previous">${ICON.left}</button>`;
  nums.forEach((n, k) => {
    if (k && n - nums[k - 1] > 1) html += "<span>…</span>";
    html += `<button data-pg="${n}" class="${n === cur ? "cur" : ""}">${n}</button>`;
  });
  html += `<button data-pg="${cur + 1}" ${cur === pages ? "disabled" : ""} title="Next">${ICON.right}</button><button data-pg="${pages}" ${cur === pages ? "disabled" : ""} title="Last">${ICON.last}</button>`;
  $("#pager").innerHTML = html;
  $$("#pager [data-pg]").forEach((b) => (b.onclick = () => { browse.offset = (+b.dataset.pg - 1) * PER; runSearch(); }));
}
function projectCard(h, n) {
  const gal = h.featured_gallery || "";
  const icon = h.icon_url || "logo.png";
  const done = browse.target && browse.installed.has(browse.target + "/" + h.project_id);
  const label = browse.kind === "modpack" ? "Create instance" : "Install";
  return `<div class="pc anim" ${stagger(n)} data-n="${n}">
    <div class="bn ${gal ? "gal" : ""}"><i style="background-image:url(${esc(gal || icon)})"></i></div>
    <img class="ic" src="${esc(icon)}" alt="" loading="lazy">
    <div class="pb"><div><div class="pt">${esc(h.title)}</div><div class="pa">by ${esc(h.author)} · ${fmt(h.downloads)} downloads ${ICON.modrinth}</div><div class="pd">${esc(h.description)}</div></div>
      <button class="ins ${done ? "done" : ""}" data-install="${n}">${done ? ICON.check + "Installed" : ICON.dl + label}</button></div></div>`;
}
function bindResults(box) {
  $$(".pc", box).forEach((c) => (c.onclick = (e) => {
    const h = browse.hits[+c.dataset.n];
    const b = e.target.closest("[data-install]");
    if (b) return installHit(h, b);
    invoke("open_url", { url: `https://modrinth.com/${h.project_type}/${h.slug}` });
  }));
}
async function installHit(h, btn) {
  if (browse.kind === "modpack") return installModpack(h);
  const t = targetInst();
  if (!t) return openInstall(h);
  if (btn.classList.contains("done")) return;
  let kind = browse.kind;
  if (kind === "datapack") {
    const world = await pickWorld(t);
    if (!world) return;
    kind = "datapack:" + world;
  }
  btn.disabled = true;
  btn.textContent = "Installing…";
  try {
    await invoke("modrinth_install", { id: t.id, project: h.project_id, kind });
    browse.installed.add(t.id + "/" + h.project_id);
    btn.innerHTML = ICON.check + "Installed";
    btn.classList.add("done");
    note(`Installed ${h.title} into ${t.name}`);
  } catch (e) {
    btn.innerHTML = ICON.dl + "Install";
    toast(String(e), true);
  }
  btn.disabled = false;
}
/** Data packs go into one world: ask which (or use the one picked in the Data packs tab). */
async function pickWorld(t) {
  const worlds = await invoke("list_worlds", { id: t.id }).catch(() => []);
  if (!worlds.length) { toast(`${t.name} has no worlds yet. Make one in game first.`, true); return null; }
  return new Promise((resolve) => {
    openModal(`<h3>Add to which world?</h3><div class="ins-list">${worlds.map((w) => `<button class="ins-row" data-wsel="${esc(w.folder)}"><span class="pic" style="background-image:url(${w.icon || coverFor(t)})"></span><span class="nm">${esc(w.folder)}</span><span class="meta">Played ${ago(w.modified)}</span></button>`).join("")}</div>
      <div class="modal-foot"><button class="btn" id="wsCancel">Cancel</button></div>`, true);
    $$("[data-wsel]").forEach((b) => (b.onclick = () => { closeModal(); resolve(b.dataset.wsel); }));
    $("#wsCancel").onclick = () => { closeModal(); resolve(null); };
  });
}
function installModpack(h) {
  confirmModal(`Create an instance from ${h.title}?`, "The launcher downloads the newest Fabric version of this modpack and makes a new instance for it. Your other instances aren't changed.", "Create instance", async () => {
    showTask(`Installing ${h.title}`, "", 0);
    busy = busy || "modpack";
    try {
      const inst = await invoke("install_modpack", { project: h.project_id, title: h.title });
      note(`Created ${inst.name} from the ${h.title} modpack`);
      toast(`${h.title} is ready`);
      await refresh();
      openInstance(inst.id, "overview", "versions");
    } catch (e) { toast(String(e), true); note(`Couldn't install ${h.title}: ${e}`, true); }
    if (busy === "modpack") busy = null;
    hideTask();
    render();
  }, false);
}

/** "Install <project>" when no instance is picked: choose the one it goes into. */
function openInstall(hit) {
  const kind = browse.kind;
  const fits = (i) => (hit.versions || []).includes(i.mc_version) && (kind !== "mod" || (i.loader === "fabric" && (hit.categories || []).includes("fabric")));
  const done = new Set();
  let showGood = true, showOther = false;
  openModal(`<div class="ins-head"><img src="${esc(hit.icon_url || "logo.png")}" alt=""><h3>Install ${esc(hit.title)}</h3><button class="x" data-close title="Close">${ICON.x}</button></div>
    <div class="ins-bar"><div class="search">${ICON.search}<input id="insQ" placeholder="Search ${S.instances.length} instances"></div><button class="btn" id="insCreate">${ICON.plus}Create</button></div>
    <div id="insBody"></div>`, "install");
  const row = (i, ok) => `<button class="ins-row ${ok ? "" : "bad"}" data-ins="${esc(i.id)}" ${ok ? "" : "disabled"}>${pic(i)}<span class="nm">${esc(i.name)}</span>
      <span class="meta">${esc(title(i))}</span>
      <span class="state ${done.has(i.id) ? "ok" : ""}">${done.has(i.id) ? "Installed" : ok ? "" : "Not compatible"}</span></button>`;
  const draw = () => {
    const q = $("#insQ").value.trim().toLowerCase();
    const list = S.instances.filter((i) => !q || i.name.toLowerCase().includes(q) || i.mc_version.includes(q));
    const good = list.filter(fits), other = list.filter((i) => !fits(i));
    const arrow = '<svg viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg>';
    $("#insBody").innerHTML = `<div class="ins-group ${showGood ? "" : "closed"}" id="gGood">Compatible instances (${good.length})${arrow}</div>
      <div class="ins-list ${showGood ? "" : "hidden"}">${good.map((i) => row(i, true)).join("") || '<div class="empty">None of your instances can run this. Press Create to make one.</div>'}</div>
      ${other.length ? `<div class="ins-group ${showOther ? "" : "closed"}" id="gOther">Other instances (${other.length})${arrow}</div>
      <div class="ins-list ${showOther ? "" : "hidden"}">${other.map((i) => row(i, false)).join("")}</div>` : ""}`;
    $("#gGood").onclick = () => { showGood = !showGood; draw(); };
    if ($("#gOther")) $("#gOther").onclick = () => { showOther = !showOther; draw(); };
    $$("#insBody [data-ins]:not([disabled])").forEach((b) => (b.onclick = async () => {
      const id = b.dataset.ins;
      if (done.has(id)) return;
      const inst = S.instances.find((i) => i.id === id);
      let k = kind;
      if (k === "datapack") {
        const world = await pickWorld(inst);
        if (!world) return openInstall(hit);
        k = "datapack:" + world;
        openInstall(hit);
      }
      const st = $(`[data-ins="${CSS.escape(id)}"] .state`);
      if (st) st.textContent = "Installing…";
      try {
        await invoke("modrinth_install", { id, project: hit.project_id, kind: k });
        done.add(id);
        note(`Installed ${hit.title} into ${inst ? inst.name : id}`);
        toast(`Installed ${hit.title}`);
        if ($("#insBody")) draw();
      } catch (e) { if (st) st.textContent = ""; toast(String(e), true); }
    }));
  };
  $("#insQ").oninput = draw;
  $("#insCreate").onclick = () => newInstance(() => openInstall(hit), hit);
  draw();
}

// ---------- wardrobe ----------
// Coins, owned and not-owned cosmetics come from the VexClient server (Microsoft accounts only).
// Cape pictures ship with the launcher (animated ones play their frames); hats, wings and pets get an icon.
const CAPE_ANIM = { cape_aurora: [12, 140], cape_disco_ball: [8, 160], cape_rubber_duck: [12, 150], cape_starry_night: [8, 220] };
const LOCAL_CAPES = ["vexplus_gold", "vexplus_frost", "vexplus_midnight", "cape_pizza", "cape_rubber_duck", "cape_starry_night", "cape_aurora", "cape_disco_ball"];
const KIND_ICON = {
  hat: '<svg viewBox="0 0 24 24"><path d="m2 17 3-11 5 5 2-6 2 6 5-5 3 11z"/><path d="M2 20h20"/></svg>',
  wings: '<svg viewBox="0 0 24 24"><path d="M12 8C9 3 3 3 2 6c2 0 4 1 5 3-2 0-4 1-5 3 2 0 4 1 5 3-1 1-2 3-1 5 3-1 6-5 6-12z"/><path d="M12 8c3-5 9-5 10-2-2 0-4 1-5 3 2 0 4 1 5 3-2 0-4 1-5 3 1 1 2 3 1 5-3-1-6-5-6-12z"/></svg>',
  pet: '<svg viewBox="0 0 24 24"><circle cx="5.5" cy="10" r="2"/><circle cx="9.5" cy="5.5" r="2"/><circle cx="14.5" cy="5.5" r="2"/><circle cx="18.5" cy="10" r="2"/><path d="M12 12c-3 0-6 4-6 6.5S8 21 12 19.5c4 1.5 6 1 6-1.5S15 12 12 12z"/></svg>',
  cape: '<svg viewBox="0 0 24 24"><path d="M6 3h12l1 18-7-3-7 3z"/></svg>',
};
const KIND_NAME = { cape: "Cape", hat: "Hat", wings: "Wings", pet: "Pet" };
let ward = { data: null, error: "", loading: false, tab: "all", own: "all", busy: null };
let wardTimer = null;
$$("#wardTabs button").forEach((b) => (b.onclick = () => { ward.tab = b.dataset.w; setTab($("#wardTabs"), b); drawWardrobe(true); }));
$$("#wardOwn button").forEach((b) => (b.onclick = () => { ward.own = b.dataset.o; $$("#wardOwn button").forEach((x) => x.classList.toggle("active", x === b)); drawWardrobe(true); }));
$("#wardQ").oninput = () => drawWardrobe(false);
$("#wardGet").onclick = async () => {
  try { await invoke("wardrobe_store"); toast("The VexClient store is opening in your browser"); }
  catch (e) { toast(String(e), true); }
};

async function renderWardrobe(force = false) {
  const acc = account();
  if (!acc || acc.kind !== "microsoft") {
    ward.data = null;
    ward.error = "offline";
    return drawWardrobe(true);
  }
  if (ward.data && !force && ward.data._acc === acc.id) return drawWardrobe(true);
  ward.loading = true;
  ward.error = "";
  drawWardrobe(true);
  try {
    const d = await invoke("wardrobe_get");
    d._acc = acc.id;
    ward.data = d;
  } catch (e) {
    ward.error = String(e);
  }
  ward.loading = false;
  if (page === "wardrobe") drawWardrobe(true);
}

/** Everything in one list: { id, kind, name, description, price, free, owned, vexPlus }. */
function wardItems() {
  const d = ward.data;
  if (!d) {
    // Not signed in to the service: show what ships with the launcher, without ownership.
    return LOCAL_CAPES.map((id) => ({ id, kind: "cape", name: id.replace(/^(cape|vexplus)_/, "").replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase()), description: "", price: null, free: false, owned: false, vexPlus: id.startsWith("vexplus"), unknown: true }));
  }
  const capes = (d.capes || []).map((c) => ({ id: c.id, kind: "cape", name: c.name, description: c.description, price: c.priceCoins, free: c.free, owned: !!c.unlocked, vexPlus: !!c.vexPlus, image: c.image }));
  const items = (d.items || []).map((c) => ({ id: c.id, kind: c.kind, name: c.name, description: c.description, price: c.priceCoins, free: c.free, owned: !!c.unlocked, vexPlus: false }));
  return [...capes, ...items];
}
function equippedSlot(it) {
  const o = (ward.data && ward.data.outfit) || {};
  if (it.kind === "pet") return o.pet === it.id ? "pet" : o.pet2 === it.id ? "pet2" : null;
  return o[it.kind] === it.id ? it.kind : null;
}

function drawWardrobe(anim) {
  clearInterval(wardTimer);
  const d = ward.data;
  $("#wardCoinN").textContent = d ? Number(d.coins || 0).toLocaleString() : "–";
  $("#wardCoins").classList.toggle("off", !d);
  const note = $("#wardNote");
  if (ward.error === "offline") note.innerHTML = `<div class="banner">${ICON.warn} Sign in with a Microsoft account to see your coins, which cosmetics you own, and to buy them. Offline accounts can't use VexClient's online features.</div>`;
  else if (ward.error) note.innerHTML = `<div class="banner bad">Couldn't load your cosmetics: ${esc(ward.error)} <button class="btn sm" id="wardRetry">Try again</button></div>`;
  else if (ward.loading) note.innerHTML = `<div class="banner">Loading your cosmetics…</div>`;
  else note.innerHTML = "";
  if ($("#wardRetry")) $("#wardRetry").onclick = () => renderWardrobe(true);

  const q = $("#wardQ").value.trim().toLowerCase();
  const list = wardItems().filter((it) => (ward.tab === "all" || it.kind === ward.tab)
    && (ward.own === "all" || (ward.own === "owned") === it.owned)
    && (!q || it.name.toLowerCase().includes(q) || (it.description || "").toLowerCase().includes(q)));
  const coins = d ? Number(d.coins || 0) : 0;
  const coin = (n) => `<span class="price"><i class="coin"></i>${Number(n).toLocaleString()}</span>`;
  $("#wardGrid").innerHTML = list.map((it, n) => {
    const slot = equippedSlot(it);
    let tag = "", action = "";
    if (it.unknown) tag = it.vexPlus ? '<span class="badge ms">Vex+</span>' : "";
    else if (slot) { tag = '<span class="badge ok">Equipped</span>'; action = `<button class="btn sm" data-off="${esc(it.id)}">Take off</button>`; }
    else if (it.owned) { tag = `<span class="badge">${it.free ? "Free" : "Owned"}</span>`; action = `<button class="btn sm primary" data-equip="${esc(it.id)}">Equip</button>`; }
    else if (it.vexPlus) { tag = '<span class="badge ms">Vex+</span>'; action = `<span class="muted small">Vex+ members only</span>`; }
    else if (it.price != null) {
      const short = it.price - coins;
      action = coin(it.price) + (short > 0 ? `<button class="btn sm" data-buy="${esc(it.id)}" title="You need ${short.toLocaleString()} more coins">Get coins</button>` : `<button class="btn sm primary" data-buy="${esc(it.id)}">Buy</button>`);
    }
    const art = it.kind === "cape" ? `<canvas width="10" height="16" data-cape="${esc(it.id)}" data-img="${esc(it.image || "")}"></canvas>`
      : `<div class="kind-ic k-${it.kind}"><canvas class="c3d" width="240" height="300" data-model="${esc(it.id)}"></canvas><span class="ki">${KIND_ICON[it.kind] || ""}</span></div>`;
    return `<div class="cape ${anim ? "anim" : ""} ${it.owned || it.unknown ? "" : "locked"} ${slot ? "on" : ""}" ${stagger(n)} title="${esc(it.description || it.name)}">
      <div class="tags">${tag}</div>${art}
      <div class="cn">${esc(it.name)}</div><div class="ck">${KIND_NAME[it.kind] || ""}${slot === "pet2" ? " · right shoulder" : slot === "pet" ? " · left shoulder" : ""}</div>
      <div class="ca">${action}</div></div>`;
  }).join("") || `<div class="empty" style="grid-column:1/-1">${ward.loading ? "" : "Nothing here."}</div>`;

  const byId = Object.fromEntries(wardItems().map((x) => [x.id, x]));
  $$("[data-buy]").forEach((b) => (b.onclick = () => buyCosmetic(byId[b.dataset.buy])));
  $$("[data-equip]").forEach((b) => (b.onclick = () => equipCosmetic(byId[b.dataset.equip], true)));
  $$("[data-off]").forEach((b) => (b.onclick = () => equipCosmetic(byId[b.dataset.off], false)));
  drawCapes();
  drawModels();
}

// ---------- 3D previews for hats, wings and pets ----------
let modelsLoading = null;
function loadModels() {
  if (window.VexCosmetics) return Promise.resolve(true);
  if (modelsLoading) return modelsLoading;
  const add = (src) => new Promise((res) => { const el = document.createElement("script"); el.src = src; el.onload = () => res(true); el.onerror = () => res(false); document.head.appendChild(el); });
  modelsLoading = add("cosmetics/meshes.js").then((ok) => ok && add("cosmetics3d.js"));
  return modelsLoading;
}
document.addEventListener("vex-cosmetics-ready", () => { if (page === "wardrobe") drawModels(); });
let hoverAnim = null;
async function drawModels() {
  const list = $$("#wardGrid canvas.c3d");
  if (!list.length) return;
  await loadModels();
  const V = window.VexCosmetics;
  if (!V) return;
  V.ready();
  for (const cv of list) {
    if (!cv.isConnected || !V.has(cv.dataset.model)) continue;
    if (V.draw(cv.dataset.model, cv, 0.8, 0)) cv.parentElement.classList.add("has3d");
    const card = cv.closest(".cape");
    card.onmouseenter = () => {
      cancelAnimationFrame(hoverAnim);
      const start = performance.now();
      const step = (now) => {
        if (!cv.isConnected) return;
        const t = (now - start) / 1000;
        V.draw(cv.dataset.model, cv, 0.8 + t, Math.sin(t * 0.9) * 40);
        hoverAnim = requestAnimationFrame(step);
      };
      hoverAnim = requestAnimationFrame(step);
    };
    card.onmouseleave = () => { cancelAnimationFrame(hoverAnim); V.draw(cv.dataset.model, cv, 0.8, 0); };
    await new Promise((r) => setTimeout(r, 0)); // keep the page responsive while drawing many
  }
}

function buyCosmetic(it) {
  const coins = Number(ward.data?.coins || 0);
  if (it.price > coins) {
    return confirmModal(`Not enough coins for ${it.name}`, `It costs ${it.price.toLocaleString()} coins and you have ${coins.toLocaleString()}. Get more coins in the VexClient store?`, "Open the store", () => $("#wardGet").click(), false);
  }
  confirmModal(`Buy ${it.name}?`, `${it.price.toLocaleString()} coins. You'll have ${(coins - it.price).toLocaleString()} left.`, `Buy for ${it.price.toLocaleString()}`, async () => {
    try {
      await invoke("wardrobe_buy", { id: it.id });
      note(`Bought ${it.name}`);
      toast(`${it.name} is yours`);
      await renderWardrobe(true);
    } catch (e) { toast(String(e), true); }
  }, false);
}
async function equipCosmetic(it, on) {
  let slot = it.kind;
  if (it.kind === "pet") slot = on ? (ward.data?.outfit?.pet && ward.data.outfit.pet !== it.id ? "pet2" : "pet") : equippedSlot(it) || "pet";
  try {
    await invoke("wardrobe_equip", { slot, id: on ? it.id : "" });
    toast(on ? `Wearing ${it.name}` : `Took off ${it.name}`);
    await renderWardrobe(true);
  } catch (e) { toast(String(e), true); }
}

function drawCapes() {
  const imgs = {};
  const load = (src) => imgs[src] || (imgs[src] = new Promise((res) => { const im = new Image(); im.onload = () => res(im); im.onerror = () => res(null); im.src = src; }));
  const paint = (cv, src, fallback) => load(src).then((im) => {
    if (!im) return fallback ? paint(cv, fallback) : null;
    const s = im.width / 64; // cape textures are 64×32 at scale s; the front is 10×16 at (1,1)
    cv.width = 10 * s; cv.height = 16 * s;
    const ctx = cv.getContext("2d");
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(im, s, s, 10 * s, 16 * s, 0, 0, 10 * s, 16 * s);
  });
  const local = (id) => LOCAL_CAPES.includes(id);
  $$("#wardGrid canvas").forEach((cv) => {
    const id = cv.dataset.cape;
    paint(cv, local(id) ? `capes/${id}.png` : cv.dataset.img, cv.dataset.img);
  });
  const frames = {}, start = Date.now();
  wardTimer = setInterval(() => {
    if (page !== "wardrobe") return clearInterval(wardTimer);
    $$("#wardGrid canvas").forEach((cv) => {
      const a = CAPE_ANIM[cv.dataset.cape];
      if (!a) return;
      const f = Math.floor((Date.now() - start) / a[1]) % a[0];
      if (frames[cv.dataset.cape + cv.dataset.i] === f) return;
      frames[cv.dataset.cape + cv.dataset.i] = f;
      paint(cv, `capes/${cv.dataset.cape}_${f}.png`);
    });
  }, 40);
}

// ---------- right-click menu ----------
// Replaces the web view's own menu (Back, Refresh, Print, Inspect) everywhere. Text fields keep it for copy and paste.
const CTX_ICON = {
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  group: '<svg viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3"/><path d="M12 8v8M8 12h8"/></svg>',
  play: '<svg viewBox="0 0 24 24"><path d="M7 4v16l13-8z"/></svg>',
  stop: '<svg viewBox="0 0 24 24"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>',
  open: '<svg viewBox="0 0 24 24"><path d="M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>',
  folder: ICON.folder, image: ICON.image, gear: ICON.gear, edit: ICON.edit,
  import: '<svg viewBox="0 0 24 24"><path d="M12 3v12M7 10l5 5 5-5M5 21h14"/></svg>',
  move: '<svg viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="m12 11 3 3-3 3M9 14h6"/></svg>',
  trash: '<svg viewBox="0 0 24 24"><path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14"/></svg>',
  out: '<svg viewBox="0 0 24 24"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9"/></svg>',
  refresh: ICON.refresh,
};
function showCtx(x, y, items) {
  const m = $("#ctxMenu");
  m.innerHTML = items.map((it, n) => (it === "-" ? "<hr>" : `<button data-ci="${n}" class="${it.danger ? "danger" : ""}">${CTX_ICON[it.icon] || ""}<span>${esc(it.label)}</span></button>`)).join("");
  m.classList.remove("hidden");
  const r = m.getBoundingClientRect();
  m.style.left = Math.min(x, window.innerWidth - r.width - 8) + "px";
  m.style.top = Math.min(y, window.innerHeight - r.height - 8) + "px";
  m.style.right = "auto";
  $$("[data-ci]", m).forEach((b) => (b.onclick = () => { m.classList.add("hidden"); items[+b.dataset.ci].run(); }));
}
const hideCtx = () => $("#ctxMenu").classList.add("hidden");
document.addEventListener("mousedown", (e) => { if (!e.target.closest("#ctxMenu")) hideCtx(); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape") hideCtx(); });
window.addEventListener("blur", hideCtx);
window.addEventListener("resize", hideCtx);
document.addEventListener("contextmenu", (e) => {
  if (e.target.closest("input:not([type=range]):not([type=checkbox]), textarea")) return; // copy & paste stay
  e.preventDefault();
  ddClose && ddClose();
  const card = e.target.closest("[data-id], [data-pick]");
  const id = card && (card.dataset.id || card.dataset.pick);
  const inst = id && S.instances.find((i) => i.id === id);
  if (inst) return showCtx(e.clientX, e.clientY, instanceMenu(inst));
  const gh = e.target.closest("[data-group]");
  if (gh) return showCtx(e.clientX, e.clientY, groupMenu(gh.dataset.group));
  if (!$("#welcome").classList.contains("hidden")) return;
  showCtx(e.clientX, e.clientY, [
    { icon: "plus", label: "New instance", run: () => newInstance() },
    { icon: "import", label: "Import…", run: () => openImport() },
    { icon: "group", label: "New group", run: () => newGroup() },
  ]);
});
function instanceMenu(i) {
  const running = S.running.includes(i.id);
  const groups = allGroups().filter((g) => g !== i.group);
  return [
    running ? { icon: "stop", label: "Close game", run: () => invoke("stop_game", { id: i.id }) } : { icon: "play", label: "Launch", run: () => play(i.id) },
    { icon: "open", label: "Open", run: () => openInstance(i.id, "overview", page === "home" ? "home" : "versions") },
    { icon: "folder", label: "Open folder", run: () => invoke("open_folder", { id: i.id }) },
    { icon: "image", label: "Change cover", run: () => openCoverPicker(i) },
    { icon: "gear", label: "Settings", run: () => openInstance(i.id, "settings", page === "home" ? "home" : "versions") },
    "-",
    ...groups.map((g) => ({ icon: "move", label: `Move to ${g}`, run: () => setGroup(i, g) })),
    ...(i.group ? [{ icon: "out", label: `Remove from ${i.group}`, run: () => setGroup(i, "") }] : []),
    { icon: "group", label: "Move to new group", run: () => newGroup(i) },
    "-",
    { icon: "trash", label: "Delete", danger: true, run: () => confirmModal(`Delete ${i.name}?`, "This removes its worlds, mods and settings from this PC. It can't be undone.", "Delete", async () => {
      try { await invoke("delete_instance", { id: i.id }); if (currentInst?.id === i.id) currentInst = null; await refresh(); } catch (e) { toast(String(e), true); }
    }) },
  ];
}

// ---------- groups ----------
// A group is a heading on the Library page. Instances remember their group; empty groups are kept here.
const savedGroups = () => { try { return JSON.parse(localStorage.getItem("vexGroups") || "[]"); } catch { return []; } };
const saveGroups = (g) => localStorage.setItem("vexGroups", JSON.stringify([...new Set(g)]));
function allGroups() {
  return [...new Set([...savedGroups(), ...S.instances.map((i) => i.group).filter(Boolean)])];
}
async function setGroup(i, g) {
  try {
    await invoke("update_instance", { instance: { ...i, group: g } });
    if (g) saveGroups([...savedGroups(), g]);
    await refresh();
    renderVersions(true);
  } catch (e) { toast(String(e), true); }
}
function newGroup(inst) {
  openModal(`<h3>New group</h3><div class="field"><label>Name</label><input id="ngName" maxlength="40" placeholder="PvP, Survival, Modpacks…"></div>
    <div class="modal-foot"><button class="btn" data-close>Cancel</button><button class="btn primary" id="ngOk">Create</button></div>`, true);
  $("#ngName").focus();
  $("#ngName").onkeydown = (e) => { if (e.key === "Enter") $("#ngOk").click(); };
  $("#ngOk").onclick = async () => {
    const name = $("#ngName").value.trim();
    if (!name) return toast("Give the group a name", true);
    saveGroups([...savedGroups(), name]);
    closeModal();
    if (inst) await setGroup(inst, name);
    if (page !== "versions") go("versions"); else renderVersions(true);
    toast(`Made the ${name} group. Right-click an instance to move it in.`);
  };
}
function groupMenu(g) {
  return [
    { icon: "edit", label: "Rename group", run: () => {
      openModal(`<h3>Rename ${esc(g)}</h3><div class="field"><label>Name</label><input id="rgName" maxlength="40" value="${esc(g)}"></div>
        <div class="modal-foot"><button class="btn" data-close>Cancel</button><button class="btn primary" id="rgOk">Rename</button></div>`, true);
      $("#rgOk").onclick = async () => {
        const n = $("#rgName").value.trim();
        if (!n || n === g) return closeModal();
        saveGroups(savedGroups().map((x) => (x === g ? n : x)));
        for (const i of S.instances.filter((x) => x.group === g)) await invoke("update_instance", { instance: { ...i, group: n } }).catch(() => {});
        closeModal();
        await refresh();
        renderVersions(true);
      };
    } },
    { icon: "trash", label: "Delete group", danger: true, run: async () => {
      saveGroups(savedGroups().filter((x) => x !== g));
      for (const i of S.instances.filter((x) => x.group === g)) await invoke("update_instance", { instance: { ...i, group: "" } }).catch(() => {});
      await refresh();
      renderVersions(true);
      toast(`Deleted the ${g} group. Its instances are still here.`);
    } },
  ];
}

// ---------- accounts & notifications ----------
function placeMenu(m, anchor, shift = 80) {
  const r = anchor.getBoundingClientRect();
  m.style.top = r.bottom + 10 + "px";
  m.style.right = Math.max(12, window.innerWidth - r.right - shift) + "px";
}
function accountMenu(e) {
  const m = $("#accountMenu");
  const cur = account();
  m.innerHTML = `<div class="mh">Accounts</div>` + S.accounts.map((a) => `<button data-acc="${esc(a.id)}"><img src="${head(a)}" alt="">${esc(a.name)}<span class="sel">${cur && cur.id === a.id ? "Active" : a.kind === "microsoft" ? "Microsoft" : "Offline"}</span></button>`).join("")
    + `<hr><button id="mAdd">${ICON.plus}Add account</button><button id="mSettings">${ICON.gear}Settings</button>${cur ? `<hr><button id="mOut" class="danger">Sign out ${esc(cur.name)}</button>` : ""}`;
  placeMenu(m, e.currentTarget);
  m.classList.toggle("hidden");
  $$("[data-acc]", m).forEach((b) => (b.onclick = async () => { await invoke("select_account", { id: b.dataset.acc }); m.classList.add("hidden"); refresh(); }));
  $("#mAdd").onclick = () => { m.classList.add("hidden"); openAddAccount(); };
  $("#mSettings").onclick = () => { m.classList.add("hidden"); openSettings("game"); };
  if (cur) $("#mOut").onclick = async () => { await invoke("remove_account", { id: cur.id }); m.classList.add("hidden"); refresh(); };
}
$("#accountPill").onclick = accountMenu;
$("#accountsBtn").onclick = (e) => {
  const m = $("#friendsMenu");
  $("#accountMenu").classList.add("hidden");
  placeMenu(m, e.currentTarget);
  m.classList.toggle("hidden");
};
$("#bellBtn").onclick = (e) => {
  const m = $("#notesMenu");
  $("#bellDot").classList.add("hidden");
  m.innerHTML = `<div class="mh">Notifications</div>` + (notes.map((n) => `<div class="note ${n.bad ? "bad" : ""}">${esc(n.text)}<small>${new Date(n.time).toLocaleTimeString()}</small></div>`).join("") || '<div class="note muted">Nothing new.</div>');
  placeMenu(m, e.currentTarget);
  m.classList.toggle("hidden");
};

function openAddAccount() {
  openModal(`<h3>Add account</h3>
    <button class="w-btn ms" id="aaMs" ${S.msa_ready ? "" : "disabled"}>${MS_LOGO}Login with Microsoft Account</button>
    <div class="field"><label>Offline account</label><input id="aaName" maxlength="16" placeholder="Username"><span class="hint">Any name. Singleplayer and offline-mode servers only; VexClient's online features (cosmetics, roles, presence) stay off.</span></div>
    <div class="modal-foot"><button class="btn" data-close>Cancel</button><button class="btn" id="aaOff">Add offline account</button></div>`, true);
  $("#aaOff").onclick = async () => {
    try { await invoke("add_offline_account", { name: $("#aaName").value }); closeModal(); refresh(); } catch (e) { toast(String(e), true); }
  };
  $("#aaName").onkeydown = (e) => { if (e.key === "Enter") $("#aaOff").click(); };
  $("#aaMs").onclick = msLogin;
}
async function msLogin() {
  openModal(`<h3>Login with Microsoft</h3>
    <p class="muted">Finish signing in in the Microsoft window. It closes by itself when you're done.</p>
    <p class="muted small" id="msStatus">Waiting for you to sign in…</p>
    <div class="modal-foot"><button class="btn" data-close>Close</button></div>`, true);
  try {
    const acc = await invoke("ms_login");
    closeModal();
    toast(`Signed in as ${acc.name}`);
    refresh();
  } catch (e) {
    if (!$("#modalBg").classList.contains("hidden") && $("#msStatus")) $("#msStatus").textContent = String(e);
    if (!/cancelled/i.test(String(e))) toast(String(e), true);
  }
}

// ---------- settings ----------
async function openSettings(tab) {
  const c = S.config;
  openModal(`<div class="side"><div class="sh">Settings</div>
      <button data-st="game">Game</button><button data-st="accounts">Accounts</button><button data-st="about">About &amp; updates</button>
    </div><div class="content" id="stBody"></div>`);
  const body = $("#stBody");
  const show = async (t) => {
    $$("[data-st]").forEach((b) => b.classList.toggle("active", b.dataset.st === t));
    if (t === "game") {
      body.innerHTML = `<h3>Game</h3><div class="form">
        <div class="field"><label>Memory: <span id="sMemV">${c.memory_mb} MB</span></label><input type="range" id="sMem" min="1024" max="16384" step="512" value="${c.memory_mb}"><span class="hint">How much RAM Minecraft may use. 4096 MB suits most setups.</span></div>
        <div class="field-row"><div class="field"><label>Width</label><input type="number" id="sW" value="${c.width}"></div><div class="field"><label>Height</label><input type="number" id="sH" value="${c.height}"></div></div>
        <label class="check"><input type="checkbox" id="sFs" ${c.fullscreen ? "checked" : ""}> Start in fullscreen</label>
        <label class="check"><input type="checkbox" id="sClose" ${c.close_on_launch ? "checked" : ""}> Minimize the launcher when the game starts</label>
        <div class="field"><label>Java executable</label><input id="sJava" value="${esc(c.java_path)}" placeholder="Automatic (downloads the right Java)"></div>
        <div class="field"><label>Extra Java arguments</label><input id="sJvm" value="${esc(c.jvm_args)}"></div>
        <button class="btn" id="sRoot" style="align-self:flex-start">Open launcher folder</button>
      </div>`;
      $("#sMem").oninput = () => ($("#sMemV").textContent = $("#sMem").value + " MB");
      $("#sRoot").onclick = () => invoke("open_folder", { id: "" });
    } else if (t === "accounts") {
      body.innerHTML = `<h3>Accounts</h3><div class="form">
        <div class="rows">${S.accounts.map((a) => `<div class="row"><img src="${head(a)}" width="28" height="28" style="border-radius:6px;image-rendering:pixelated" alt=""><div class="name">${esc(a.name)}</div><span class="badge ${a.kind === "microsoft" ? "ms" : "off"}">${a.kind === "microsoft" ? "Microsoft" : "Offline"}</span><button class="btn sm danger" data-rm="${esc(a.id)}">Remove</button></div>`).join("") || '<div class="muted">No accounts yet.</div>'}</div>
        <button class="btn" id="sAdd" style="align-self:flex-start">+ Add account</button>
      </div>`;
      $("#sAdd").onclick = () => { closeModal(); openAddAccount(); };
      $$("[data-rm]", body).forEach((b) => (b.onclick = async () => { await invoke("remove_account", { id: b.dataset.rm }); await refresh(); show("accounts"); }));
    } else {
      body.innerHTML = `<h3>About &amp; updates</h3><div class="form">
        <div class="notice">VexClient Launcher <b style="color:var(--fg)">${esc(S.launcher_version)}</b><br>VexClient mod: <b style="color:var(--fg)" id="sVexVer">checking…</b> <span class="muted small">(downloaded from vexclient.dev)</span><br>Data folder: ${esc(S.root)}</div>
        <button class="btn" id="sCheck" style="align-self:flex-start">Check for updates</button><span class="muted small" id="sUpd"></span>
      </div>`;
      invoke("vex_info").then((v) => { const el = $("#sVexVer"); if (el) el.textContent = v.site_version || "website unreachable"; });
      $("#sCheck").onclick = async () => {
        $("#sUpd").textContent = "Checking…";
        try {
          const r = await invoke("check_update");
          $("#sUpd").textContent = r ? `Version ${r.version} is ready. Press Update in the top bar.` : "You're on the newest version.";
          if (r) showUpdate(r);
        } catch (e) { $("#sUpd").textContent = `Couldn't check: ${e}`; }
      };
    }
  };
  $$("[data-st]").forEach((b) => (b.onclick = async () => { await saveSettings(); show(b.dataset.st); }));
  // Save whatever tab is open when the dialog closes.
  closeModal.before = saveSettings;
  show(tab);
}
async function saveSettings() {
  const c = S.config;
  const v = (id) => $("#" + id)?.value;
  if ($("#sMem")) Object.assign(c, { memory_mb: +v("sMem"), width: +v("sW"), height: +v("sH"), fullscreen: $("#sFs").checked, close_on_launch: $("#sClose").checked, java_path: v("sJava"), jvm_args: v("sJvm") });
  if ($("#sCid")) c.msa_client_id = v("sCid").trim();
  await invoke("save_config", { config: c }).catch((e) => toast(String(e), true));
  S = await invoke("get_state");
}

// ---------- modal helpers ----------
function openModal(html, style = false) {
  closeModal.before = null;
  const m = $("#modal");
  m.className = "modal" + (style === true ? " narrow" : style ? " " + style : "");
  m.style.width = "";
  m.innerHTML = html;
  $("#modalBg").classList.remove("hidden");
  $$("[data-close]", m).forEach((b) => (b.onclick = closeModal));
}
async function closeModal() {
  if (closeModal.before) { const f = closeModal.before; closeModal.before = null; await f(); render(); }
  $("#modalBg").classList.add("hidden");
}
$("#modalBg").onmousedown = (e) => { if (e.target.id === "modalBg") closeModal(); };
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("#modalBg").classList.contains("hidden")) closeModal(); });
function confirmModal(t, text, ok, fn, danger = true) {
  openModal(`<h3>${esc(t)}</h3><p class="muted">${esc(text)}</p><div class="modal-foot"><button class="btn" data-close>Cancel</button><button class="btn ${danger ? "danger" : "primary"}" id="cmOk">${esc(ok)}</button></div>`, true);
  $("#cmOk").onclick = async () => { closeModal(); await fn(); };
}

// ---------- events from Rust ----------
T.event.listen("progress", ({ payload: p }) => {
  if (!busy) return;
  const pct = p.total ? Math.round((p.done / p.total) * 100) : 0;
  if (busy !== "modpack") {
    $("#launchTitle").textContent = p.label;
    $("#launchBar").style.width = pct + "%";
  }
  showTask(p.label, p.total > 1 ? `${p.done} / ${p.total}` : "", pct);
});
// ---------- Import from other launchers / modpack files ----------
const SRC_ICON = {
  "Modrinth App": "M12 2 3 7v10l9 5 9-5V7z",
  CurseForge: "M4 8h16l-2 5h-5l1 5H9l1-5H6z",
  "Prism Launcher": "M12 2 2 20h20z",
  PolyMC: "M12 2 2 20h20z",
  OneClient: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
  OneLauncher: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
  ATLauncher: "M3 12h18M12 3v18",
  "Minecraft Launcher": "M4 4h16v16H4z",
};
const imp = { list: null, tab: "launchers", worlds: true, q: "" };
async function importRun(label, fn) {
  closeModal();
  showTask(label, "", 0);
  busy = busy || "modpack";
  try {
    const inst = await fn();
    note(`${label}: done (${inst.name})`);
    toast(`${inst.name} imported`);
    imp.list = null;
    await refresh();
    openInstance(inst.id, "overview", "versions");
  } catch (e) {
    toast(String(e), true);
    note(`${label} failed: ${e}`, true);
  }
  if (busy === "modpack") busy = null;
  hideTask();
  render();
}
function openImport(tab) {
  if (tab) imp.tab = tab;
  openModal(`<div class="ins-head"><span class="imp-ic">${CTX_ICON.import}</span><h3>Import</h3><button class="x" data-close title="Close">${ICON.x}</button></div>
    <div class="ul imp-tabs" id="impTabs"><i class="ul-ind"></i><button data-it="launchers">Other launchers</button><button data-it="file">Modpack file</button></div>
    <div id="impBody" class="imp-body"></div>`, "install import");
  $$("[data-it]").forEach((b) => (b.onclick = () => { imp.tab = b.dataset.it; drawImport(); }));
  drawImport();
  if (!imp.list) invoke("import_scan").then((l) => { imp.list = l; drawImport(); }).catch((e) => { imp.list = []; imp.err = String(e); drawImport(); });
}
function drawImport() {
  const body = $("#impBody");
  if (!body) return;
  $$("[data-it]").forEach((b) => b.classList.toggle("active", b.dataset.it === imp.tab));
  if (typeof syncInds === "function") syncInds();
  if (imp.tab === "file") {
    body.innerHTML = `<button class="imp-drop" id="impPick">
        <span class="imp-drop-ic">${CTX_ICON.import}</span>
        <b>Choose a modpack file</b>
        <span>Modrinth modpacks (.mrpack). You can also drop the file anywhere on the launcher.</span>
      </button>
      <p class="muted small imp-note">Exported a pack from the Modrinth App? That's a .mrpack. CurseForge zips list their mods by CurseForge id, which needs CurseForge's API, so install those in the CurseForge app and import them from <a href="#" id="impToL">Other launchers</a> instead.</p>`;
    $("#impPick").onclick = () => $("#packFile").click();
    $("#impToL").onclick = (e) => { e.preventDefault(); imp.tab = "launchers"; drawImport(); };
    return;
  }
  if (!imp.list) { body.innerHTML = `<div class="imp-empty">Looking for other launchers…</div>`; return; }
  if (!imp.list.length) {
    body.innerHTML = `<div class="imp-empty">No other launchers found.<br><span class="muted small">Supports the Modrinth App, CurseForge, Prism Launcher, OneClient, ATLauncher and the Minecraft Launcher.${imp.err ? "<br>" + esc(imp.err) : ""}</span></div>`;
    return;
  }
  const q = imp.q.toLowerCase();
  const rows = imp.list.filter((f) => !q || (f.name + " " + f.source + " " + f.mc_version).toLowerCase().includes(q));
  const groups = [...new Set(rows.map((f) => f.source))];
  const loaderName = (l) => ({ fabric: "Fabric", vanilla: "Vanilla", forge: "Forge", neoforge: "NeoForge", quilt: "Quilt", legacyfabric: "Legacy Fabric" }[l] || l);
  body.innerHTML = `<div class="ins-bar"><div class="search">${ICON.search}<input id="impQ" placeholder="Search ${imp.list.length} instances" value="${esc(imp.q)}"></div>
      <label class="imp-chk"><input type="checkbox" id="impWorlds" ${imp.worlds ? "checked" : ""}><span>Copy worlds</span></label></div>
    <div class="imp-list">${groups.map((g) => `<div class="imp-src"><svg viewBox="0 0 24 24"><path d="${SRC_ICON[g] || "M4 4h16v16H4z"}"/></svg>${esc(g)}<span>${rows.filter((f) => f.source === g).length}</span></div>` +
      rows.filter((f) => f.source === g).map((f, i) => `<div class="imp-row ${f.supported ? "" : "bad"}" style="--i:${i}">
        <div class="imp-main"><b>${esc(f.name)}</b><span class="meta">${esc(f.mc_version || "?")} · ${esc(loaderName(f.loader))}${f.mods ? ` · ${f.mods} mod${f.mods === 1 ? "" : "s"}` : ""}${f.worlds ? ` · ${f.worlds} world${f.worlds === 1 ? "" : "s"}` : ""}</span></div>
        ${f.supported ? `<button class="btn sm primary" data-imp="${esc(f.key)}">Import</button>` : `<span class="imp-why" title="${esc(f.reason)}">${esc(f.reason.split(";")[0])}</span>`}
      </div>`).join("")).join("") || `<div class="imp-empty">Nothing matches.</div>`}</div>`;
  const qi = $("#impQ");
  qi.oninput = () => { imp.q = qi.value; const pos = qi.selectionStart; drawImport(); const n = $("#impQ"); n.focus(); n.setSelectionRange(pos, pos); };
  $("#impWorlds").onchange = (e) => (imp.worlds = e.target.checked);
  $$("[data-imp]").forEach((b) => (b.onclick = () => {
    const f = imp.list.find((x) => x.key === b.dataset.imp);
    importRun(`Importing ${f.name}`, () => invoke("import_instance", { key: f.key, name: f.name, worlds: imp.worlds }));
  }));
}
$("#packFile").onchange = async (e) => {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  const bytes = new Uint8Array(await file.arrayBuffer());
  importRun(`Importing ${file.name}`, () => invoke("import_file_bytes", bytes, { headers: { "x-name": encodeURIComponent(file.name) } }));
};
// Modpack files dropped on the window.
T.event.listen("tauri://drag-drop", ({ payload }) => {
  const p = (payload.paths || []).find((x) => /\.(mrpack|zip)$/i.test(x));
  if (!p) { if ((payload.paths || []).length) toast("Drop a Modrinth modpack (.mrpack) to import it", true); return; }
  const name = p.split(/[\\/]/).pop();
  confirmModal(`Import ${name}?`, "The launcher makes a new instance from this modpack and downloads its mods. Your other instances aren't changed.", "Import", () =>
    importRun(`Importing ${name}`, () => invoke("import_file_path", { path: p })), false);
});

// ---------- News (posted from the VexClient server console) ----------
const news = { posts: null, error: "", seen: Number(localStorage.getItem("vexNewsSeen") || 0) };
function newsWhen(iso) {
  const t = Date.parse(iso);
  return isNaN(t) ? "" : ago(t / 1000);
}
function drawNews() {
  const list = $("#newsList");
  if (!list) return;
  if (!news.posts) {
    list.innerHTML = news.error ? `<div class="news-empty">Couldn't load the news.<br>${esc(news.error)}</div>` : `<div class="news-empty">Loading news…</div>`;
    return;
  }
  if (!news.posts.length) {
    list.innerHTML = `<div class="news-empty">No news yet. Check back soon.</div>`;
    return;
  }
  list.innerHTML = news.posts
    .map((p, i) => `<button class="news-item${p.url ? " link" : ""}${Number(p.id) > news.seen ? " new" : ""}" style="--i:${i}" data-url="${esc(p.url || "")}"${p.url ? ` title="${esc(p.url)}"` : ""}>
      <div class="nt"><b>${esc(p.title)}</b><time>${esc(newsWhen(p.at))}</time></div>
      ${p.body ? `<p>${esc(p.body)}</p>` : ""}
      ${p.url ? `<span class="more">Read more<svg viewBox="0 0 24 24"><path d="M7 17 17 7M8 7h9v9"/></svg></span>` : ""}
    </button>`)
    .join("");
  $("#newsDot").classList.toggle("hidden", !news.posts.some((p) => Number(p.id) > news.seen));
}
async function loadNews() {
  $("#newsRefresh").classList.add("spin");
  try {
    news.posts = await invoke("get_news");
    news.error = "";
  } catch (e) {
    news.error = String(e);
  }
  $("#newsRefresh").classList.remove("spin");
  drawNews();
}
function markNewsSeen() {
  if (!news.posts || !news.posts.length) return;
  const top = Math.max(...news.posts.map((p) => Number(p.id) || 0));
  if (top > news.seen) {
    news.seen = top;
    localStorage.setItem("vexNewsSeen", String(top));
    setTimeout(drawNews, 2500);
  }
}
$("#newsList").addEventListener("click", (e) => {
  const b = e.target.closest(".news-item");
  if (b && b.dataset.url) invoke("open_url", { url: b.dataset.url }).catch(() => {});
});
$("#newsRefresh").addEventListener("click", loadNews);
$("#news").addEventListener("mouseenter", markNewsSeen);
T.event.listen("news-changed", async () => {
  const before = news.posts ? news.posts.length && news.posts[0].id : null;
  await loadNews();
  if (news.posts && news.posts.length && news.posts[0].id !== before && Number(news.posts[0].id) > news.seen) toast("News: " + news.posts[0].title);
});
loadNews();
setInterval(loadNews, 10 * 60 * 1000);

// Live link to the VexClient server: changes made in game or in the store show up here straight away.
let liveOn = false, wardTimerReload = null;
T.event.listen("vex-live", ({ payload }) => {
  liveOn = !!payload;
  $("#pillState").classList.toggle("live", liveOn);
  $("#accountPill").title = liveOn ? "Account & settings · connected to VexClient" : "Account & settings";
});
T.event.listen("wardrobe-changed", ({ payload }) => {
  if (!ward.data && payload === "connected") return;
  clearTimeout(wardTimerReload);
  wardTimerReload = setTimeout(async () => {
    if (page !== "wardrobe") { ward.data = null; return; }
    const before = ward.data ? JSON.stringify([ward.data.coins, ward.data.outfit]) : "";
    await renderWardrobe(true);
    const after = ward.data ? JSON.stringify([ward.data.coins, ward.data.outfit]) : "";
    if (before && after && before !== after && payload !== "connected") toast("Your cosmetics were updated");
  }, 400);
});
T.event.listen("game-log", ({ payload }) => logLine(payload.id, payload.line));
T.event.listen("game-started", ({ payload }) => {
  const inst = S.instances.find((i) => i.id === payload.id);
  logLine(payload.id, "[launcher] Minecraft started");
  note(`${inst ? title(inst) : "Minecraft"} started`);
  refresh();
});
T.event.listen("game-exit", ({ payload }) => {
  const inst = S.instances.find((i) => i.id === payload.id);
  logLine(payload.id, `[launcher] Minecraft closed${payload.code != null ? ` (exit code ${payload.code})` : ""}`);
  if (payload.code && payload.code !== 0) {
    toast("Minecraft closed with an error. See the instance's Logs tab.", true);
    note(`${inst ? title(inst) : "Minecraft"} closed with exit code ${payload.code}`, true);
  }
  refresh().then(() => { if (page === "instance" && currentInst?.id === payload.id && instTab === "overview") renderInstBody(); });
});

// ---------- updates ----------
let pendingUpdate = null;
function showUpdate(r) {
  pendingUpdate = r;
  const b = $("#updateBtn");
  b.textContent = `Update to ${r.version}`;
  b.classList.remove("hidden");
  note(`Launcher ${r.version} is ready to install`);
}
$("#updateBtn").onclick = () => {
  if (!pendingUpdate) return;
  confirmModal(`Update to ${pendingUpdate.version}?`, (pendingUpdate.notes || "A new launcher version is ready.") + " The launcher restarts to finish.", "Update now", async () => {
    try { await invoke("install_update"); } catch (e) { toast(String(e), true); }
  }, false);
};

// ---------- welcome (first run) ----------
// Shown whenever there is no account. There is no way past it except signing in or choosing offline mode.
const MS_LOGO = `<span class="ms-logo"><i style="background:#f25022"></i><i style="background:#7fba00"></i><i style="background:#00a4ef"></i><i style="background:#ffb900"></i></span>`;
function renderWelcome() {
  const w = $("#welcome");
  const need = !S.accounts.length;
  const wasHidden = w.classList.contains("hidden");
  w.classList.toggle("hidden", !need);
  if (!need) return;
  if (wasHidden && w.dataset.ready) welcomeChoice();
  if (!w.dataset.ready) {
    w.dataset.ready = "1";
    $("#wModCount").textContent = "80+ built-in modules";
    const pickIds = ["freelook", "keystrokes", "cps", "zoom", "hitboxes", "armor"];
    $("#wChips").innerHTML = pickIds.map((id) => modules.find((m) => m.id === id)).filter(Boolean).map((m) => `<span>${esc(m.name)}</span>`).join("") + "<span>+ 74 more</span>";
    $("#wVers").innerHTML = S.vex_versions.map((v) => `<span style="background-image:url('${defaultCover(v)}')">${esc(v)}</span>`).join("");
    $$("[data-win]", w).forEach((b) => (b.onclick = () => ({ min: () => win.minimize(), max: () => win.toggleMaximize(), close: () => win.close() })[b.dataset.win]()));
    welcomeChoice();
  }
}
function welcomeChoice(msg = "", bad = false) {
  $("#wActions").innerHTML = `<button class="w-btn ms" id="wMs">${MS_LOGO}Login with Microsoft Account</button>
    <button class="w-btn off" id="wOff">Use Offline Mode</button>
    ${msg ? `<div class="w-msg ${bad ? "bad" : ""}">${esc(msg)}</div>` : '<div class="w-msg">Offline mode is for singleplayer and offline-mode servers. VexClient\'s online features stay off.</div>'}`;
  $("#wMs").onclick = welcomeMicrosoft;
  $("#wOff").onclick = welcomeOffline;
}
function welcomeOffline() {
  $("#wActions").innerHTML = `<div class="field"><label>Offline username</label><input id="wName" maxlength="16" placeholder="Steve"></div>
    <div class="w-msg">Singleplayer and offline-mode servers only. VexClient's online features (cosmetics, roles, presence) stay off.</div>
    <button class="w-btn ms" id="wGo">Continue offline</button>
    <button class="w-btn off" id="wBack">Back</button>`;
  $("#wName").focus();
  $("#wName").onkeydown = (e) => { if (e.key === "Enter") $("#wGo").click(); };
  $("#wBack").onclick = () => welcomeChoice();
  $("#wGo").onclick = async () => {
    try { await invoke("add_offline_account", { name: $("#wName").value }); await refresh(); toast("Offline mode on"); }
    catch (e) { toast(String(e), true); }
  };
}
async function welcomeMicrosoft() {
  if (!S.msa_ready) return welcomeChoice("Microsoft sign-in isn't set up in this build yet. Use offline mode for now.", true);
  $("#wActions").innerHTML = `<button class="w-btn ms" disabled>${MS_LOGO}Signing in…</button>
    <div class="w-msg">Finish signing in in the Microsoft window. It closes by itself when you're done.</div>`;
  try {
    const acc = await invoke("ms_login");
    toast(`Signed in as ${acc.name}`);
    await refresh();
  } catch (e) {
    welcomeChoice(/cancelled/i.test(String(e)) ? "" : String(e), true);
  }
}

// ---------- custom dropdowns ----------
// Every <select> gets a styled button and an animated menu; the real select stays in the page and
// still fires "change", so the rest of the code keeps using it as before.
const CHEV = '<svg viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg>';
let ddOpen = null;
function ddSync(sel) {
  const b = sel._dd;
  if (!b) return;
  const o = sel.options[sel.selectedIndex];
  b.querySelector("span").textContent = o ? o.textContent : "";
  b.disabled = sel.disabled;
}
function ddClose() {
  if (!ddOpen) return;
  ddOpen._dd.classList.remove("open");
  ddOpen = null;
  $("#ddMenu").classList.add("hidden");
}
function ddEnhance(sel) {
  if (sel._dd) return;
  const b = document.createElement("button");
  b.type = "button";
  b.className = "dd-btn";
  b.title = sel.title || "";
  b.innerHTML = `<span></span>${CHEV}`;
  sel._dd = b;
  sel.classList.add("dd-native");
  sel.after(b);
  ddSync(sel);
  sel.addEventListener("change", () => ddSync(sel));
  new MutationObserver(() => ddSync(sel)).observe(sel, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled"] });
  b.onclick = (e) => {
    e.stopPropagation();
    if (ddOpen === sel) return ddClose();
    ddClose();
    ddOpen = sel;
    b.classList.add("open");
    const m = $("#ddMenu");
    m.innerHTML = [...sel.options].map((o, n) => `<button data-o="${n}" class="${n === sel.selectedIndex ? "on" : ""}">${esc(o.textContent)}</button>`).join("");
    const r = b.getBoundingClientRect();
    m.style.minWidth = r.width + "px";
    m.style.left = r.left + "px";
    m.classList.remove("hidden");
    const below = window.innerHeight - r.bottom - 12;
    const h = Math.min(m.scrollHeight, 320);
    m.style.top = (below >= h || below > r.top ? r.bottom + 6 : r.top - h - 6) + "px";
    const mr = m.getBoundingClientRect();
    if (mr.right > window.innerWidth - 8) m.style.left = Math.max(8, window.innerWidth - 8 - mr.width) + "px";
    $(".on", m)?.scrollIntoView({ block: "nearest" });
    $$("[data-o]", m).forEach((x) => (x.onclick = () => {
      const n = +x.dataset.o;
      ddClose();
      if (n === sel.selectedIndex) return;
      sel.selectedIndex = n;
      sel.dispatchEvent(new Event("change", { bubbles: true }));
    }));
  };
}
// Keep the button text right when code sets .value or .selectedIndex directly.
for (const prop of ["value", "selectedIndex"]) {
  const d = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, prop);
  Object.defineProperty(HTMLSelectElement.prototype, prop, { ...d, set(v) { d.set.call(this, v); ddSync(this); } });
}
new MutationObserver(() => $$("select:not(.dd-native)").forEach(ddEnhance)).observe(document.body, { childList: true, subtree: true });
$$("select").forEach(ddEnhance);
document.addEventListener("mousedown", (e) => { if (ddOpen && !e.target.closest("#ddMenu, .dd-btn")) ddClose(); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape") ddClose(); });
window.addEventListener("resize", ddClose);
document.addEventListener("scroll", (e) => { if (ddOpen && !e.target.closest?.("#ddMenu")) ddClose(); }, true);

// ---------- start ----------
(async () => {
  modules = window.VEX_MODULES || [];
  await refresh();
  requestAnimationFrame(syncInds);
  invoke("check_update").then((r) => r && showUpdate(r)).catch(() => {});
})();
