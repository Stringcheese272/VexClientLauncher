// VexClient Launcher (native UI). Closed source: do not publish this folder.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src/auth.rs"]
mod auth;
#[path = "../../src/config.rs"]
mod config;
#[path = "../../src/curseforge.rs"]
mod curseforge;
#[path = "../../src/files.rs"]
mod files;
#[path = "../../src/game.rs"]
mod game;
#[path = "../../src/import.rs"]
mod import;
#[path = "../../src/instances.rs"]
mod instances;
#[path = "../../src/java.rs"]
mod java;
#[path = "../../src/loaders.rs"]
mod loaders;
#[path = "../../src/modrinth.rs"]
mod modrinth;
#[path = "../../src/net.rs"]
mod net;
#[path = "../../src/updater.rs"]
mod updater;
#[path = "../../src/vex.rs"]
mod vex;
#[path = "../../src/vexsvc.rs"]
mod vexsvc;
#[path = "../../src/worlds.rs"]
mod worlds;

mod app;
mod running;
mod shared;
mod skin;
mod skin3d;
mod bridge;
mod browse;
mod covers;
mod dialogs;
mod discord;
mod gl3d;
mod home;
mod icons;
mod images;
mod instance;
mod library;
mod live;
mod media;
mod modmeta;
mod settings;
mod signin;
mod theme;
mod wardrobe;
mod welcome;
mod widgets;

use config::Config;

/// `--launch <instance-id> [--offline <name>]`: start an instance without the window (desktop shortcuts).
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

/// The window's own icon (title bar, taskbar, Alt+Tab). The exe and shortcuts keep icons/icon.ico.
fn icon() -> Option<egui::IconData> {
    let bytes = images::asset("window-icon.png")?;
    let img = image::load_from_memory(bytes).ok()?.thumbnail(256, 256).to_rgba8();
    Some(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--signin") {
        std::process::exit(signin::run(args.get(i + 1).map(String::as_str).unwrap_or("")));
    }
    updater::apply_staged_on_start();
    instances::ensure_defaults();
    if args.iter().any(|a| a == "--launch") {
        std::process::exit(cli_launch(&args));
    }
    discord::start();
    let mut vp = egui::ViewportBuilder::default()
        .with_title("VexClient Launcher")
        .with_inner_size([1180.0, 720.0])
        .with_min_inner_size([980.0, 600.0])
        .with_decorations(false)
        .with_resizable(true);
    if let Some(i) = icon() {
        vp = vp.with_icon(std::sync::Arc::new(i));
    }
    let opts = eframe::NativeOptions { viewport: vp, centered: true, renderer: eframe::Renderer::Glow, multisampling: 4, depth_buffer: 24, ..Default::default() };
    let _ = eframe::run_native("VexClient Launcher", opts, Box::new(|cc| {
        #[cfg(windows)]
        round_corners(cc);
        Ok(Box::new(app::App::new(cc)))
    }));
}

/// Windows 11 rounds borderless windows only when asked.
#[cfg(windows)]
fn round_corners(cc: &eframe::CreationContext) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    let Ok(h) = cc.window_handle() else { return };
    if let RawWindowHandle::Win32(w) = h.as_raw() {
        let pref = DWMWCP_ROUND;
        unsafe {
            DwmSetWindowAttribute(w.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const _ as _, 4);
        }
    }
}
