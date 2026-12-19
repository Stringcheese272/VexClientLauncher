// VexClient Launcher. Closed source: do not publish this folder.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod config;
mod files;
mod game;
mod instances;
mod java;
mod loaders;
mod modrinth;
mod net;
mod updater;
mod vex;
mod worlds;
mod vexsvc;
mod import;

use auth::Account;
use config::Config;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};

type R<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[derive(Default)]
struct Running {
    /// instance id -> sender that stops the game
    games: Mutex<HashMap<String, tokio::sync::oneshot::Sender<()>>>,
    update: Mutex<Option<updater::Release>>,
}

// ---------- state & settings ----------

#[tauri::command]
fn get_state(running: State<Running>) -> Value {
    let cfg = Config::load();
    let accounts: Vec<Value> = auth::load_accounts().iter().map(Account::public).collect();
    let instances = instances::list();
    let games: Vec<String> = running.games.lock().unwrap().keys().cloned().collect();
    json!({
        "config": cfg,
        "msa_ready": !cfg.client_id().is_empty(),
        "accounts": accounts,
        "instances": instances,
        "running": games,
        "vex_versions": config::VEX_VERSIONS,
        "launcher_version": updater::current(),
        "root": config::root(),
    })
}

#[tauri::command]
fn save_config(config: Config) -> R<()> {
    config.save().map_err(err)
}

// ---------- accounts ----------

#[tauri::command]
fn add_offline_account(name: String) -> R<Value> {
    let acc = auth::offline(&name).map_err(err)?;
    auth::upsert(acc.clone()).map_err(err)?;
    select(&acc.id);
    Ok(acc.public())
}

fn select(id: &str) {
    let mut cfg = Config::load();
    cfg.selected_account = id.to_string();
    let _ = cfg.save();
}

#[tauri::command]
async fn ms_login_start() -> R<auth::DeviceCode> {
    auth::start_device_code(&Config::load()).await.map_err(err)
}

#[tauri::command]
async fn ms_login_poll(device_code: String, interval: u64) -> R<Value> {
    let acc = auth::poll_device_code(&Config::load(), &device_code, interval).await.map_err(err)?;
    auth::upsert(acc.clone()).map_err(err)?;
    select(&acc.id);
    Ok(acc.public())
}

/// Opens a Microsoft sign-in window inside the launcher. When Microsoft sends it back to the
/// desktop redirect, the window closes and the code is traded for a Minecraft account.
#[tauri::command]
async fn ms_login(app: AppHandle) -> R<Value> {
    let cfg = Config::load();
    let req = auth::login_request(&cfg).map_err(err)?;
    if let Some(old) = app.get_webview_window("mslogin") {
        let _ = old.destroy();
    }
    let (tx, rx) = tokio::sync::oneshot::channel::<Result<String, String>>();
    let tx = std::sync::Arc::new(Mutex::new(Some(tx)));
    let state = req.state.clone();
    let nav_tx = tx.clone();
    let nav_app = app.clone();
    let url: tauri::Url = req.url.parse().map_err(|e| format!("{e}"))?;
    let win = tauri::WebviewWindowBuilder::new(&app, "mslogin", tauri::WebviewUrl::External(url))
        .title("Sign in with Microsoft")
        .inner_size(500.0, 680.0)
        .resizable(true)
        .center()
        .on_navigation(move |u| {
            let s = u.as_str();
            if !s.starts_with(auth::NATIVE_REDIRECT) {
                return true;
            }
            if let Some(tx) = nav_tx.lock().unwrap().take() {
                let _ = tx.send(auth::read_redirect(s, &state).map_err(|e| e.to_string()));
            }
            if let Some(w) = nav_app.get_webview_window("mslogin") {
                let _ = w.close();
            }
            false
        })
        .build()
        .map_err(|e| format!("Couldn't open the sign-in window: {e}"))?;
    let close_tx = tx.clone();
    win.on_window_event(move |e| {
        if matches!(e, tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. }) {
            if let Some(tx) = close_tx.lock().unwrap().take() {
                let _ = tx.send(Err("Sign-in was cancelled.".into()));
            }
        }
    });
    let code = rx.await.map_err(|_| "Sign-in was cancelled.".to_string())??;
    let acc = auth::redeem_code(&cfg, &code, &req.verifier).await.map_err(err)?;
    auth::upsert(acc.clone()).map_err(err)?;
    select(&acc.id);
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_focus();
    }
    Ok(acc.public())
}

/// The selected account, with a fresh Minecraft token (the Wardrobe signs in with it).
async fn wardrobe_account() -> Result<Account, String> {
    let cfg = Config::load();
    let accounts = auth::load_accounts();
    let acc = accounts.iter().find(|a| a.id == cfg.selected_account).or_else(|| accounts.first()).cloned().ok_or("Add an account first")?;
    if acc.is_offline() {
        return Err("The Wardrobe needs a Microsoft account. Offline accounts can't use VexClient's online features.".into());
    }
    let fresh = auth::ensure_fresh(&cfg, &acc).await.map_err(err)?;
    if fresh.access_token != acc.access_token {
        let _ = auth::upsert(fresh.clone());
    }
    Ok(fresh)
}

/// Coins, every cosmetic (owned or not) and what is equipped.
#[tauri::command]
async fn wardrobe_get() -> R<Value> {
    let acc = wardrobe_account().await?;
    vexsvc::request(&acc, "cosmetics_get", Value::Null).await.map_err(err)
}

#[tauri::command]
async fn wardrobe_buy(id: String) -> R<Value> {
    let acc = wardrobe_account().await?;
    vexsvc::request(&acc, "cosmetics_buy", json!({ "id": id })).await.map_err(err)
}

/// slot: cape, hat, wings, pet or pet2; id "" takes it off.
#[tauri::command]
async fn wardrobe_equip(slot: String, id: String) -> R<Value> {
    let acc = wardrobe_account().await?;
    vexsvc::request(&acc, "cosmetics_equip", json!({ "slot": slot, "id": id })).await.map_err(err)
}

/// News posted from the VexClient server console, for the home page. Public, so offline accounts see it too.
#[tauri::command]
async fn get_news() -> R<Value> {
    let res = net::client()
        .get("https://service.vexclient.dev/news")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    // A server without news yet answers 404: same as no posts.
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(json!([]));
    }
    if !res.status().is_success() {
        return Err(format!("The news server answered {}", res.status()));
    }
    let v: Value = res.json().await.map_err(|e| e.to_string())?;
    Ok(v["posts"].clone())
}

/// Opens the VexClient store (to get coins), signed in as this player.
#[tauri::command]
async fn wardrobe_store() -> R<()> {
    let acc = wardrobe_account().await?;
    let link = vexsvc::request(&acc, "store_link", Value::Null).await.map_err(err)?;
    let url = link["url"].as_str().ok_or("The store didn't send a link")?;
    if !url.starts_with("https://") {
        return Err("The store sent a bad link".into());
    }
    open::that(url).map_err(|e| e.to_string())
}

/// Keeps the launcher signed in to the VexClient server while a Microsoft account is selected, the same
/// way the game is. When the player's coins, locker or outfit change anywhere (in game, in the store or
/// here), the server tells both, and the launcher passes it to the page as "wardrobe-changed".
async fn live_sync(app: AppHandle) {
    let mut wait = 3u64;
    loop {
        let cfg = Config::load();
        let accounts = auth::load_accounts();
        let acc = accounts.iter().find(|a| a.id == cfg.selected_account).or_else(|| accounts.first()).cloned();
        let Some(acc) = acc.filter(|a| !a.is_offline()) else {
            let _ = app.emit("vex-live", false);
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            continue;
        };
        let session = match auth::ensure_fresh(&cfg, &acc).await {
            Ok(fresh) => {
                if fresh.access_token != acc.access_token {
                    let _ = auth::upsert(fresh.clone());
                }
                vexsvc::connect(&fresh).await
            }
            Err(e) => Err(e),
        };
        match session {
            Ok(s) => {
                wait = 3;
                let _ = app.emit("vex-live", true);
                let _ = app.emit("wardrobe-changed", "connected");
                let me = acc.id.replace('-', "").to_lowercase();
                let id = acc.id.clone();
                let ev = app.clone();
                let _ = s
                    .listen(
                        |method, data| {
                            let mine = data["uuid"].as_str().map(|u| u.replace('-', "").to_lowercase() == me).unwrap_or(false);
                            if method == "news" {
                                let _ = ev.emit("news-changed", ());
                            }
                            if method == "locker" || (method == "player" && mine) {
                                let _ = ev.emit("wardrobe-changed", method);
                            }
                        },
                        || {
                            let c = Config::load();
                            let all = auth::load_accounts();
                            all.iter().find(|a| a.id == c.selected_account).or_else(|| all.first()).map(|a| a.id == id).unwrap_or(false)
                        },
                    )
                    .await;
                let _ = app.emit("vex-live", false);
            }
            Err(_) => {
                let _ = app.emit("vex-live", false);
                wait = (wait * 2).min(120);
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
    }
}

/// Tauri only sets the small window icon, so the taskbar showed Windows' saved copy of the exe icon (which
/// can be an old one). Set the large icon too, straight from the exe's own icon resource.
#[cfg(windows)]
fn set_taskbar_icon(w: &tauri::WebviewWindow) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let Ok(hwnd) = w.hwnd() else { return };
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            // 32512: the id tauri-build gives the app icon in the exe.
            let icon = LoadImageW(module, 32512 as _, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            if !icon.is_null() {
                SendMessageW(hwnd.0 as _, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

#[tauri::command]
fn select_account(id: String) {
    select(&id);
}

#[tauri::command]
fn remove_account(id: String) -> R<()> {
    let mut all = auth::load_accounts();
    all.retain(|a| a.id != id);
    auth::save_accounts(&all).map_err(err)
}

// ---------- versions & instances ----------

#[tauri::command]
async fn mc_versions() -> R<Vec<String>> {
    game::releases().await.map_err(err)
}

#[tauri::command]
async fn fabric_loaders(mc: String) -> R<Vec<Value>> {
    game::fabric_loaders(&mc).await.map_err(err)
}

#[tauri::command]
fn create_instance(name: String, mc: String, loader: String, loader_version: String, vex: bool) -> R<instances::Instance> {
    instances::create(&name, &mc, &loader, &loader_version, vex).map_err(err)
}

#[tauri::command]
fn update_instance(instance: instances::Instance) -> R<()> {
    let mut current = instances::get(&instance.id).map_err(err)?;
    current.name = instance.name;
    current.memory_mb = instance.memory_mb;
    current.jvm_args = instance.jvm_args;
    current.width = instance.width;
    current.height = instance.height;
    current.loader_version = instance.loader_version;
    current.group = instance.group.trim().chars().take(40).collect();
    current.save().map_err(err)
}

#[tauri::command]
fn delete_instance(id: String, running: State<Running>) -> R<()> {
    if running.games.lock().unwrap().contains_key(&id) {
        return Err("Close the game first".into());
    }
    instances::delete(&id).map_err(err)
}

#[tauri::command]
fn open_folder(id: String) -> R<()> {
    let path = if id.is_empty() { config::root() } else { instances::get(&id).map_err(err)?.game_dir() };
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    open::that_detached(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_url(url: String) -> R<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("not a web link".into());
    }
    open::that_detached(url).map_err(|e| e.to_string())
}

// ---------- content ----------

#[tauri::command]
async fn modrinth_search(query: String, kind: String, mc: String, loader: String, categories: Vec<String>, offset: u32, sort: String) -> R<Value> {
    modrinth::search(&query, &kind, &mc, &loader, &categories, offset, &sort).await.map_err(err)
}

#[tauri::command]
async fn modrinth_install(id: String, project: String, kind: String) -> R<Vec<String>> {
    let inst = instances::get(&id).map_err(err)?;
    modrinth::install(&inst, &project, &kind).await.map_err(err)
}

#[tauri::command]
fn list_content(id: String, kind: String) -> R<Vec<instances::ContentFile>> {
    Ok(instances::list_content(&instances::get(&id).map_err(err)?, &kind))
}

#[tauri::command]
fn toggle_content(id: String, kind: String, file: String) -> R<()> {
    instances::toggle_content(&instances::get(&id).map_err(err)?, &kind, &file).map_err(err)
}

#[tauri::command]
fn delete_content(id: String, kind: String, file: String) -> R<()> {
    instances::delete_content(&instances::get(&id).map_err(err)?, &kind, &file).map_err(err)
}

#[tauri::command]
async fn modrinth_categories(kind: String) -> R<Vec<Value>> {
    modrinth::categories(&kind).await.map_err(err)
}

#[tauri::command]
fn list_screenshots(id: String) -> R<Vec<files::Entry>> {
    Ok(files::screenshots(&instances::get(&id).map_err(err)?))
}

#[tauri::command]
fn read_screenshot(id: String, name: String) -> R<String> {
    files::screenshot_data(&instances::get(&id).map_err(err)?, &name).map_err(err)
}

#[tauri::command]
fn delete_screenshot(id: String, name: String) -> R<()> {
    files::delete_screenshot(&instances::get(&id).map_err(err)?, &name).map_err(err)
}

#[tauri::command]
fn list_logs(id: String) -> R<Vec<files::Entry>> {
    Ok(files::logs(&instances::get(&id).map_err(err)?))
}

#[tauri::command]
fn read_log(id: String, name: String) -> R<String> {
    files::read_log(&instances::get(&id).map_err(err)?, &name).map_err(err)
}

#[tauri::command]
fn list_worlds(id: String) -> R<Vec<worlds::World>> {
    Ok(worlds::worlds(&instances::get(&id).map_err(err)?))
}

#[tauri::command]
fn delete_world(id: String, folder: String, running: State<Running>) -> R<()> {
    if running.games.lock().unwrap().contains_key(&id) {
        return Err("Close the game first".into());
    }
    worlds::delete_world(&instances::get(&id).map_err(err)?, &folder).map_err(err)
}

#[tauri::command]
fn set_cover(id: String, cover: String) -> R<()> {
    worlds::set_cover(&mut instances::get(&id).map_err(err)?, &cover).map_err(err)
}

#[tauri::command]
fn upload_cover(id: String, ext: String, data: String) -> R<()> {
    worlds::upload_cover(&mut instances::get(&id).map_err(err)?, &ext, &data).map_err(err)
}

#[tauri::command]
fn read_cover(id: String) -> R<String> {
    worlds::read_cover(&instances::get(&id).map_err(err)?).map_err(err)
}

#[tauri::command]
async fn install_modpack(project: String, title: String) -> R<instances::Instance> {
    worlds::install_modpack(&project, &title).await.map_err(err)
}

// ---------- importing from other launchers ----------

#[tauri::command]
async fn import_scan() -> R<Vec<import::Found>> {
    tokio::task::spawn_blocking(import::scan).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_instance(key: String, name: String, worlds: bool) -> R<instances::Instance> {
    import::import(&key, &name, worlds).await.map_err(err)
}

/// A modpack file the player dropped on the window (the drop gives its real path).
#[tauri::command]
async fn import_file_path(path: String) -> R<instances::Instance> {
    import::import_file(std::path::Path::new(&path), "").await.map_err(err)
}

/// A modpack file picked in the page: its bytes, with the file name in the "x-name" header.
#[tauri::command]
async fn import_file_bytes(request: tauri::ipc::Request<'_>) -> R<instances::Instance> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("No file was sent".into());
    };
    let name = request.headers().get("x-name").and_then(|v| v.to_str().ok()).unwrap_or("modpack.mrpack");
    let name = name.rsplit(['/', '\\']).next().unwrap_or("modpack.mrpack").to_string();
    let ext = std::path::Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext != "mrpack" && ext != "zip" {
        return Err("Pick a Modrinth modpack (.mrpack)".into());
    }
    let tmp = config::dir("tmp").join(format!("import-{}.{ext}", instances::now()));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let result = import::import_file(&tmp, "").await;
    let _ = std::fs::remove_file(&tmp);
    result.map_err(err)
}

// ---------- launching ----------

#[tauri::command]
async fn launch(app: AppHandle, id: String) -> R<()> {
    {
        let running = app.state::<Running>();
        if running.games.lock().unwrap().contains_key(&id) {
            return Err("This instance is already running".into());
        }
    }
    let cfg = Config::load();
    let mut inst = instances::get(&id).map_err(err)?;
    let accounts = auth::load_accounts();
    let account = accounts
        .iter()
        .find(|a| a.id == cfg.selected_account)
        .or_else(|| accounts.first())
        .cloned()
        .ok_or("Add an account first")?;
    let account = auth::ensure_fresh(&cfg, &account).await.map_err(err)?;

    let prepared = game::prepare(&cfg, &inst, &account).await.map_err(err)?;
    net::progress("Starting Minecraft", 1, 1);

    let mut cmd = tokio::process::Command::new(&prepared.java);
    cmd.args(&prepared.args)
        .current_dir(&prepared.game_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .kill_on_drop(false);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start Java: {e}"))?;
    let pid = child.id().unwrap_or(0);

    let log_path = inst.dir().join("latest-launch.log");
    let _ = std::fs::write(&log_path, format!("{} {}\n", prepared.java.display(), redact(&prepared.args).join(" ")));
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|s| Box::new(s) as _)]
        .into_iter()
        .flatten()
    {
        let app = app.clone();
        let id = id.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit("game-log", json!({ "id": id, "line": line }));
            }
        });
    }

    let (tx, rx) = tokio::sync::oneshot::channel();
    app.state::<Running>().games.lock().unwrap().insert(id.clone(), tx);
    inst.last_played = instances::now();
    let _ = inst.save();
    let _ = app.emit("game-started", json!({ "id": id, "pid": pid }));
    if cfg.close_on_launch {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.minimize();
        }
    }

    let started = std::time::Instant::now();
    let app2 = app.clone();
    tokio::spawn(async move {
        let code = tokio::select! {
            status = child.wait() => status.ok().and_then(|s| s.code()),
            _ = rx => { let _ = child.kill().await; None }
        };
        app2.state::<Running>().games.lock().unwrap().remove(&id);
        if let Ok(mut inst) = instances::get(&id) {
            let secs = started.elapsed().as_secs();
            inst.play_seconds += secs;
            if secs >= 5 {
                inst.sessions.push([instances::now().saturating_sub(secs), secs]);
                let extra = inst.sessions.len().saturating_sub(1000);
                inst.sessions.drain(..extra);
            }
            let _ = inst.save();
        }
        let _ = app2.emit("game-exit", json!({ "id": id, "code": code }));
    });
    Ok(())
}

/// Hides the access token in the saved command line.
fn redact(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut hide = false;
    for a in args {
        out.push(if hide { "<hidden>".to_string() } else { a.clone() });
        hide = a == "--accessToken";
    }
    out
}

#[tauri::command]
fn stop_game(id: String, running: State<Running>) {
    if let Some(tx) = running.games.lock().unwrap().remove(&id) {
        let _ = tx.send(());
    }
}

// ---------- VexClient & updates ----------

/// The VexClient release on the website, for About.
#[tauri::command]
async fn vex_info() -> Value {
    json!({ "site_version": vex::site_release().await.ok().map(|(v, _)| v) })
}

#[tauri::command]
async fn check_update(running: State<'_, Running>) -> R<Option<updater::Release>> {
    let release = updater::check().await.map_err(err)?;
    if let Some(r) = &release {
        updater::download(r).await.map_err(err)?;
    }
    *running.update.lock().unwrap() = release.clone();
    Ok(release)
}

#[tauri::command]
fn install_update(running: State<Running>) -> R<()> {
    if !running.games.lock().unwrap().is_empty() {
        return Err("Close the game first".into());
    }
    let release = running.update.lock().unwrap().clone().ok_or("No update is ready")?;
    let path = config::dir("updates").join(format!("VexClientLauncher-{}.exe", release.version));
    updater::install_and_restart(&path).map_err(err)
}

/// `vexlauncher --launch <instance-id> [--offline <name>]`: start an instance without the window
/// (desktop shortcuts, testing). Uses the selected account unless --offline is given.
fn cli_launch(args: &[String]) -> i32 {
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let Some(id) = arg("--launch") else { return 2 };
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async move {
        let run = async {
            let cfg = Config::load();
            let inst = instances::get(&id)?;
            let account = match arg("--offline") {
                Some(name) => auth::offline(&name)?,
                None => {
                    let all = auth::load_accounts();
                    let acc = all.iter().find(|a| a.id == cfg.selected_account).or_else(|| all.first()).cloned();
                    auth::ensure_fresh(&cfg, &acc.ok_or_else(|| anyhow::anyhow!("no account; pass --offline <name>"))?).await?
                }
            };
            let p = game::prepare(&cfg, &inst, &account).await?;
            println!("Starting {} as {} ({})", inst.name, account.name, account.kind);
            let status = tokio::process::Command::new(&p.java).args(&p.args).current_dir(&p.game_dir).status().await?;
            anyhow::Ok(status.code().unwrap_or(1))
        };
        match run.await {
            Ok(code) => code,
            Err(e) => {
                eprintln!("error: {e:#}");
                1
            }
        }
    })
}

fn main() {
    updater::apply_staged_on_start();
    instances::ensure_defaults();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--launch") {
        std::process::exit(cli_launch(&args));
    }

    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            net::set_sink(move |ev, label, done, total| {
                let _ = handle.emit(ev, json!({ "label": label, "done": done, "total": total }));
            });
            tauri::async_runtime::spawn(live_sync(app.handle().clone()));
            #[cfg(windows)]
            if let Some(w) = app.get_webview_window("main") {
                set_taskbar_icon(&w);
            }
            Ok(())
        })
        .manage(Running::default())
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_config,
            add_offline_account,
            ms_login_start,
            ms_login_poll,
            ms_login,
            wardrobe_get,
            get_news,
            wardrobe_buy,
            wardrobe_equip,
            wardrobe_store,
            select_account,
            remove_account,
            mc_versions,
            fabric_loaders,
            create_instance,
            update_instance,
            delete_instance,
            open_folder,
            open_url,
            modrinth_search,
            modrinth_install,
            list_content,
            toggle_content,
            delete_content,
            modrinth_categories,
            list_screenshots,
            read_screenshot,
            delete_screenshot,
            list_logs,
            read_log,
            list_worlds,
            delete_world,
            set_cover,
            upload_cover,
            read_cover,
            install_modpack,
            import_scan,
            import_instance,
            import_file_path,
            import_file_bytes,
            launch,
            stop_game,
            vex_info,
            check_update,
            install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}
