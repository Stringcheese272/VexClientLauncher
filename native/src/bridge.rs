//! Runs the launcher's async work (downloads, sign-in, the game) on tokio and hands results back to the UI.

use std::future::Future;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Things that happen in the background that the UI reacts to.
pub enum Ev {
    Progress { label: String, done: usize, total: usize },
    GameLog { id: String, line: String },
    GameStarted { id: String },
    GameExit { id: String, code: Option<i32> },
    Live(bool),
    WardrobeChanged,
    NewsChanged,
}

/// A result that arrives later. Poll it each frame with `take()`.
pub struct Promise<T>(Arc<Mutex<Option<T>>>);

impl<T> Promise<T> {
    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap().take()
    }
}

pub struct Bridge {
    pub rt: tokio::runtime::Runtime,
    pub tx: Sender<Ev>,
    rx: Receiver<Ev>,
    pub ctx: egui::Context,
}

impl Bridge {
    pub fn new(ctx: egui::Context) -> Bridge {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("tokio");
        let (tx, rx) = channel();
        Bridge { rt, tx, rx, ctx }
    }

    pub fn spawn<T: Send + 'static>(&self, fut: impl Future<Output = T> + Send + 'static) -> Promise<T> {
        let slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            let v = fut.await;
            *out.lock().unwrap() = Some(v);
            ctx.request_repaint();
        });
        Promise(slot)
    }

    /// Blocking work (file copies, scans) on tokio's blocking pool.
    pub fn spawn_blocking<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Promise<T> {
        self.spawn(async move { tokio::task::spawn_blocking(f).await.expect("task") })
    }

    pub fn sender(&self) -> EvSender {
        EvSender { tx: self.tx.clone(), ctx: self.ctx.clone() }
    }

    pub fn drain(&self) -> Vec<Ev> {
        self.rx.try_iter().collect()
    }
}

#[derive(Clone)]
pub struct EvSender {
    tx: Sender<Ev>,
    ctx: egui::Context,
}

impl EvSender {
    pub fn send(&self, ev: Ev) {
        let _ = self.tx.send(ev);
        self.ctx.request_repaint();
    }
}
