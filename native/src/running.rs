//! Remembers which games are running, so a launcher that was closed and opened again while
//! Minecraft kept going still shows them as running, can close them, and counts their play time.
//! One small file per game in <data>/running: the process id, the process's creation time (so a
//! reused process id is never mistaken for the game) and when the game started.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Rec {
    pub pid: u32,
    pub created: u64,
    pub started: u64,
}

fn path(id: &str) -> PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let d = crate::config::dir("running");
    let _ = std::fs::create_dir_all(&d);
    d.join(format!("{safe}.json"))
}

/// The game for instance `id` just started as process `pid`.
pub fn remember(id: &str, pid: u32) {
    let Some(created) = win::created(pid) else { return };
    let rec = Rec { pid, created, started: crate::instances::now() };
    if let Ok(s) = serde_json::to_string(&rec) {
        let _ = std::fs::write(path(id), s);
    }
}

pub fn forget(id: &str) {
    let _ = std::fs::remove_file(path(id));
}

/// Games from an earlier launcher that are still running: (instance id, record).
/// Records whose game has ended are cleaned up.
pub fn still_running() -> Vec<(String, Rec)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(crate::config::dir("running")) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
        let rec = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str::<Rec>(&s).ok());
        match rec {
            Some(r) if alive(&r) => out.push((id, r)),
            _ => {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    out
}

/// Still the same process, and it hasn't exited.
pub fn alive(r: &Rec) -> bool {
    win::created(r.pid) == Some(r.created) && win::active(r.pid)
}

pub fn kill(r: &Rec) {
    if win::created(r.pid) == Some(r.created) {
        win::terminate(r.pid);
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Threading::{GetExitCodeProcess, GetProcessTimes, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};

    pub fn created(pid: u32) -> Option<u64> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            let r = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
            let _ = CloseHandle(h);
            r.ok()?;
            Some(((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64)
        }
    }

    pub fn active(pid: u32) -> bool {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
            let mut code = 0u32;
            let r = GetExitCodeProcess(h, &mut code);
            let _ = CloseHandle(h);
            r.is_ok() && code == 259 // STILL_ACTIVE
        }
    }

    pub fn terminate(pid: u32) {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn created(_: u32) -> Option<u64> {
        None
    }
    pub fn active(_: u32) -> bool {
        false
    }
    pub fn terminate(_: u32) {}
}
