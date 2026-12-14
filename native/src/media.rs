//! What's playing on this PC (Spotify, a browser, anything in Windows' media flyout), from Windows' own
//! media controls, plus the playing app's volume from the volume mixer. Same sources as the mod's in-game
//! player. One background thread owns all of it; the UI reads a snapshot and sends commands.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Default)]
pub struct Now {
    pub active: bool,
    pub playing: bool,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub position_ms: i64,
    pub duration_ms: i64,
    /// When `position_ms` was true, in unix ms (Windows only updates it now and then).
    pub updated_ms: i64,
    /// 0..1, or negative when the app isn't in the mixer.
    pub volume: f32,
    /// Changes whenever new cover art bytes arrive.
    pub art_id: u64,
    pub art: Option<Arc<Vec<u8>>>,
}

impl Now {
    /// Where the song is now, estimated from the last update.
    pub fn position_now(&self) -> i64 {
        let mut p = self.position_ms;
        if self.playing && self.updated_ms > 0 {
            p += unix_ms() - self.updated_ms;
        }
        p.clamp(0, self.duration_ms.max(0))
    }
}

pub enum Cmd {
    Toggle,
    Next,
    Prev,
    Seek(i64),
    Volume(f32),
}

pub struct Media {
    pub now: Arc<Mutex<Now>>,
    tx: Sender<Cmd>,
}

pub fn unix_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl Media {
    pub fn start(ctx: egui::Context) -> Media {
        let now = Arc::new(Mutex::new(Now::default()));
        let (tx, rx) = channel();
        let n2 = now.clone();
        let _ = std::thread::Builder::new().name("media".into()).spawn(move || worker(n2, rx, ctx));
        Media { now, tx }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    pub fn get(&self) -> Now {
        self.now.lock().unwrap().clone()
    }
}

#[cfg(windows)]
fn worker(out: Arc<Mutex<Now>>, rx: Receiver<Cmd>, ctx: egui::Context) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let mut manager = None;
    let mut last_key = String::new();
    let mut art_tries = 0u32;
    let mut art_checked = Instant::now();
    let mut key_changed: Option<Instant> = None;
    let mut art_id = 0u64;
    let mut art: Option<Arc<Vec<u8>>> = None;
    loop {
        // commands, or a poll every second
        let cmd = rx.recv_timeout(Duration::from_millis(1000));
        if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = cmd {
            return;
        }
        if manager.is_none() {
            manager = Manager::RequestAsync().ok().and_then(|op| op.join().ok());
        }
        let Some(m) = &manager else { continue };
        let session = m.GetCurrentSession().ok();
        if let (Ok(c), Some(s)) = (&cmd, &session) {
            let _ = match c {
                Cmd::Toggle => s.TryTogglePlayPauseAsync().and_then(|o| o.join()),
                Cmd::Next => s.TrySkipNextAsync().and_then(|o| o.join()),
                Cmd::Prev => s.TrySkipPreviousAsync().and_then(|o| o.join()),
                Cmd::Seek(ms) => s.TryChangePlaybackPositionAsync(ms * 10_000).and_then(|o| o.join()),
                Cmd::Volume(v) => {
                    if let Ok(app) = s.SourceAppUserModelId() {
                        mixer::set(&app.to_string(), *v);
                    }
                    Ok(true)
                }
            };
        }
        let Some(s) = session else {
            let mut o = out.lock().unwrap();
            if o.active {
                *o = Now::default();
                ctx.request_repaint();
            }
            continue;
        };
        let snap = (|| -> windows::core::Result<Now> {
            let props = s.TryGetMediaPropertiesAsync()?.join()?;
            let tl = s.GetTimelineProperties()?;
            let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
            let app = s.SourceAppUserModelId()?.to_string();
            let title = props.Title()?.to_string();
            // Spotify tells Windows only the main artist; its window title ("A, B - Song") has them all.
            let artist = mixer::full_artists(&app, &title, &props.Artist()?.to_string());
            let key = format!("{app}|{title}|{artist}");
            // Cover art, the way the mod gets it: browsers often report a song before its cover is
            // ready (keep asking for a while), and can show the previous cover for a moment (ask again).
            let now_i = Instant::now();
            let mut fetch = false;
            if key != last_key {
                last_key = key;
                key_changed = Some(now_i);
                art_tries = 0;
                art_checked = now_i;
                art = None;
                fetch = true;
            } else if art.is_none() && art_tries < 30 && now_i.duration_since(art_checked) >= Duration::from_millis(1500) {
                art_tries += 1;
                art_checked = now_i;
                fetch = true;
            } else if key_changed.map(|k| now_i.duration_since(k) >= Duration::from_secs(4)).unwrap_or(false) {
                key_changed = None;
                fetch = true;
            }
            if fetch {
                if let Some(bytes) = read_art(&props) {
                    art = Some(Arc::new(bytes));
                    art_id += 1;
                }
            }
            let ticks_to_ms = |t: i64| t / 10_000;
            let updated = tl.LastUpdatedTime()?.UniversalTime;
            Ok(Now {
                active: !title.is_empty() || playing,
                playing,
                volume: mixer::get(&app),
                app,
                title,
                artist,
                position_ms: ticks_to_ms(tl.Position()?.Duration),
                duration_ms: ticks_to_ms(tl.EndTime()?.Duration),
                // DateTime ticks count from 1601
                updated_ms: if updated > 0 { (updated - 116_444_736_000_000_000) / 10_000 } else { 0 },
                art_id,
                art: art.clone(),
            })
        })();
        let snap = snap.unwrap_or_default();
        let mut o = out.lock().unwrap();
        let changed = o.active != snap.active || o.playing != snap.playing || o.title != snap.title || o.artist != snap.artist || o.art_id != snap.art_id || (o.volume - snap.volume).abs() > 0.005 || (o.position_ms - snap.position_ms).abs() > 1500;
        *o = snap;
        if changed {
            ctx.request_repaint();
        }
    }
}

#[cfg(windows)]
fn read_art(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    use windows::Storage::Streams::DataReader;
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 20_000_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

#[cfg(not(windows))]
fn worker(_out: Arc<Mutex<Now>>, rx: Receiver<Cmd>, _ctx: egui::Context) {
    while rx.recv().is_ok() {}
}

/// The playing app's own volume, as in Windows' volume mixer (the media controls have none).
#[cfg(windows)]
mod mixer {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

    /// "Spotify.exe", "chrome.exe" or a store app's "Publisher.App_id!Spotify": the process name to look for.
    fn process_name(app: &str) -> String {
        let n = app.rsplit('!').next().unwrap_or(app);
        n.strip_suffix(".exe").or_else(|| n.strip_suffix(".EXE")).unwrap_or(n).to_lowercase()
    }

    fn exe_of(pid: u32) -> Option<String> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = windows::Win32::Foundation::CloseHandle(h);
            if !ok {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let file = path.rsplit('\\').next()?.to_string();
            Some(file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(&file).to_lowercase())
        }
    }

    fn find(app: &str) -> Vec<ISimpleAudioVolume> {
        let name = process_name(app);
        let mut out = Vec::new();
        if name.is_empty() {
            return out;
        }
        unsafe {
            let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
            let Ok(device) = devices.GetDefaultAudioEndpoint(eRender, eConsole) else { return out };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return out };
            let Ok(sessions) = manager.GetSessionEnumerator() else { return out };
            let n = sessions.GetCount().unwrap_or(0);
            for i in 0..n {
                let Ok(s) = sessions.GetSession(i) else { continue };
                let Ok(s2) = s.cast::<IAudioSessionControl2>() else { continue };
                let pid = s2.GetProcessId().unwrap_or(0);
                if pid == 0 || exe_of(pid).as_deref() != Some(name.as_str()) {
                    continue;
                }
                if let Ok(v) = s.cast::<ISimpleAudioVolume>() {
                    out.push(v);
                }
            }
        }
        out
    }

    /// The artists from the app's window title when it reads "<artists> - <title>" and starts with
    /// the artist Windows gave; otherwise that artist.
    pub fn full_artists(app: &str, title: &str, artist: &str) -> String {
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
        if title.is_empty() || artist.is_empty() {
            return artist.to_string();
        }
        let name = process_name(app);
        let mut titles: Vec<String> = Vec::new();
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
            let out = &mut *(l.0 as *mut Vec<(u32, String)>);
            if IsWindowVisible(h).as_bool() {
                let mut buf = [0u16; 512];
                let n = GetWindowTextW(h, &mut buf);
                if n > 0 {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    out.push((pid, String::from_utf16_lossy(&buf[..n as usize])));
                }
            }
            true.into()
        }
        let mut all: Vec<(u32, String)> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
        }
        for (pid, t) in all {
            if t.contains(title) && exe_of(pid).as_deref() == Some(name.as_str()) {
                titles.push(t);
            }
        }
        let suffix = format!(" - {title}");
        for t in titles {
            if let Some(a) = t.strip_suffix(&suffix) {
                if a.starts_with(artist) && a.len() > artist.len() {
                    return a.to_string();
                }
            }
        }
        artist.to_string()
    }

    pub fn get(app: &str) -> f32 {
        for v in find(app) {
            if let Ok(l) = unsafe { v.GetMasterVolume() } {
                return l;
            }
        }
        -1.0
    }

    pub fn set(app: &str, level: f32) {
        for v in find(app) {
            let _ = unsafe { v.SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null()) };
        }
    }
}
