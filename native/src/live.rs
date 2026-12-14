//! Long-running work: the live link to the VexClient server, starting and watching the game,
//! and Microsoft sign-in through the small helper window.

use crate::app::{Apply, App};
use crate::auth::{self, Account};
use crate::bridge::{Ev, EvSender};
use crate::config::Config;
use crate::{game, instances, vexsvc};
use tokio::io::{AsyncBufReadExt, BufReader};

fn selected(cfg: &Config) -> Option<Account> {
    let all = auth::load_accounts();
    all.iter().find(|a| a.id == cfg.selected_account).or_else(|| all.first()).cloned()
}

/// Keeps the launcher signed in to the VexClient server while a Microsoft account is selected, the same
/// way the game is. Coins, locker and outfit changes made anywhere show up here straight away.
pub async fn live_sync(ev: EvSender) {
    let mut wait = 3u64;
    loop {
        let cfg = Config::load();
        let Some(acc) = selected(&cfg).filter(|a| !a.is_offline()) else {
            ev.send(Ev::Live(false));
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
                ev.send(Ev::Live(true));
                let me = acc.id.replace('-', "").to_lowercase();
                let id = acc.id.clone();
                let ev2 = ev.clone();
                let _ = s
                    .listen(
                        |method, data| {
                            let mine = data["uuid"].as_str().map(|u| u.replace('-', "").to_lowercase() == me).unwrap_or(false);
                            if method == "news" {
                                ev2.send(Ev::NewsChanged);
                            }
                            if method == "locker" || (method == "player" && mine) {
                                ev2.send(Ev::WardrobeChanged);
                            }
                        },
                        || selected(&Config::load()).map(|a| a.id == id).unwrap_or(false),
                    )
                    .await;
                ev.send(Ev::Live(false));
            }
            Err(_) => {
                ev.send(Ev::Live(false));
                wait = (wait * 2).min(120);
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
    }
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

impl App {
    /// Launch, or the Close game button when it's running.
    pub fn play_or_stop(&mut self, id: &str) {
        if self.is_running(id) {
            if let Some(tx) = self.games.lock().unwrap().remove(id) {
                let _ = tx.send(());
            }
            return;
        }
        self.play(id);
    }

    pub fn play(&mut self, id: &str) {
        if self.account().is_none() {
            return self.toast("Add an account first", true);
        }
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(id.to_string());
        self.progress = None;
        self.cfg.selected_instance = id.to_string();
        self.save_config();
        self.live_log.insert(id.to_string(), Vec::new());
        let id = id.to_string();
        let ev = self.ev.clone();
        let games = self.games.clone();
        let name = self.instance(&id).map(|i| i.name.clone()).unwrap_or_else(|| "the game".into());
        self.run(async move {
            let r = launch(id.clone(), ev, games).await;
            Box::new(move |app: &mut App| {
                if let Err(e) = r {
                    app.toast(e.clone(), true);
                    app.note(format!("Couldn't start {name}: {e}"), true);
                    app.log_line(&id, format!("[launcher] {e}"));
                }
                app.busy = None;
                app.progress = None;
                app.refresh();
            }) as Apply
        });
    }
}

async fn launch(id: String, ev: EvSender, games: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, tokio::sync::oneshot::Sender<()>>>>) -> Result<(), String> {
    let err = |e: anyhow::Error| format!("{e:#}");
    if games.lock().unwrap().contains_key(&id) {
        return Err("This instance is already running".into());
    }
    let cfg = Config::load();
    let mut inst = instances::get(&id).map_err(err)?;
    let account = selected(&cfg).ok_or("Add an account first")?;
    let account = auth::ensure_fresh(&cfg, &account).await.map_err(err)?;
    let prepared = game::prepare(&cfg, &inst, &account).await.map_err(err)?;
    if cfg.sync_settings {
        crate::shared::load_into(&inst);
    }
    crate::net::progress("Starting Minecraft", 1, 1);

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
    if let Some(pid) = child.id() {
        crate::running::remember(&id, pid);
    }

    let log_path = inst.dir().join("latest-launch.log");
    let _ = std::fs::write(&log_path, format!("{} {}\n", prepared.java.display(), redact(&prepared.args).join(" ")));
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|s| Box::new(s) as _)].into_iter().flatten() {
        let ev = ev.clone();
        let id = id.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                ev.send(Ev::GameLog { id: id.clone(), line });
            }
        });
    }

    let (tx, rx) = tokio::sync::oneshot::channel();
    games.lock().unwrap().insert(id.clone(), tx);
    inst.last_played = instances::now();
    let _ = inst.save();
    ev.send(Ev::GameStarted { id: id.clone() });
    if cfg.close_on_launch {
        // handled by the UI: minimise
        ev.send(Ev::Progress { label: "__minimize".into(), done: 0, total: 0 });
    }

    let started = std::time::Instant::now();
    tokio::spawn(async move {
        let code = tokio::select! {
            status = child.wait() => status.ok().and_then(|s| s.code()),
            _ = rx => { let _ = child.kill().await; None }
        };
        games.lock().unwrap().remove(&id);
        crate::running::forget(&id);
        add_play_time(&id, started.elapsed().as_secs());
        save_shared(&id);
        ev.send(Ev::GameExit { id, code });
    });
    Ok(())
}

/// After a game closes, its settings become the ones every instance starts with.
fn save_shared(id: &str) {
    if Config::load().sync_settings {
        if let Ok(inst) = instances::get(id) {
            crate::shared::save_from(&inst);
        }
    }
}

fn add_play_time(id: &str, secs: u64) {
    {
        if let Ok(mut inst) = instances::get(id) {
            inst.play_seconds += secs;
            if secs >= 5 {
                inst.sessions.push([instances::now().saturating_sub(secs), secs]);
                let extra = inst.sessions.len().saturating_sub(1000);
                inst.sessions.drain(..extra);
            }
            let _ = inst.save();
        }
    }
}

impl App {
    /// Games that kept running while the launcher was closed: show them as running again, let
    /// Close game end them, and count their play time when they exit. (Not in test builds, which
    /// share the data folder with the installed launcher.)
    pub fn adopt_running(&mut self) {
        if cfg!(debug_assertions) && std::env::var("VEX_DEV_ADOPT").is_err() {
            return;
        }
        for (id, rec) in crate::running::still_running() {
            if self.instance(&id).is_none() || self.games.lock().unwrap().contains_key(&id) {
                continue;
            }
            let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();
            self.games.lock().unwrap().insert(id.clone(), tx);
            self.log_line(&id, "[launcher] Minecraft is still running from before the launcher restarted (its log continues in the game folder)".into());
            let games = self.games.clone();
            let ev = self.ev.clone();
            self.br.rt.spawn(async move {
                loop {
                    tokio::select! {
                        _ = tokio::time::sleep(std::time::Duration::from_secs(2)) => {
                            if !crate::running::alive(&rec) { break; }
                        }
                        _ = &mut rx => { crate::running::kill(&rec); break; }
                    }
                }
                games.lock().unwrap().remove(&id);
                crate::running::forget(&id);
                add_play_time(&id, instances::now().saturating_sub(rec.started));
                save_shared(&id);
                ev.send(Ev::GameExit { id, code: None });
            });
        }
    }
}

/// Microsoft sign-in: the Microsoft page opens in a small helper window (this exe with `--signin`),
/// which is the only time a web view runs. It prints where Microsoft sent it back, then closes.
pub async fn ms_login() -> Result<Account, String> {
    let cfg = Config::load();
    let req = auth::login_request(&cfg).map_err(|e| format!("{e:#}"))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = tokio::process::Command::new(exe)
        .arg("--signin")
        .arg(&req.url)
        .stdout(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Couldn't open the sign-in window: {e}"))?;
    let mut lines = BufReader::new(child.stdout.take().ok_or("no output")?).lines();
    let mut redirect = None;
    while let Ok(Some(line)) = lines.next_line().await {
        if let Some(u) = line.strip_prefix("REDIRECT ") {
            redirect = Some(u.trim().to_string());
            break;
        }
    }
    let _ = child.wait().await;
    let url = redirect.ok_or("Sign-in was cancelled.")?;
    let code = auth::read_redirect(&url, &req.state).map_err(|e| e.to_string())?;
    let acc = auth::redeem_code(&cfg, &code, &req.verifier).await.map_err(|e| format!("{e:#}"))?;
    auth::upsert(acc.clone()).map_err(|e| format!("{e:#}"))?;
    let mut c = Config::load();
    c.selected_account = acc.id.clone();
    let _ = c.save();
    Ok(acc)
}
