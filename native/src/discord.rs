use serde_json::{json, Value};
#[cfg(windows)]
use std::{
    io::{self, Read, Write},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const APPLICATION_ID: &str = "1580931600412184579";

#[cfg(windows)]
pub fn start() {
    thread::Builder::new()
        .name("VexClient launcher Discord presence".into())
        .spawn(run)
        .expect("failed to start Discord presence thread");
}

#[cfg(not(windows))]
pub fn start() {}

#[cfg(windows)]
fn run() {
    let mut logged_failure = false;
    loop {
        match connect_and_set_activity() {
            Ok(()) => logged_failure = false,
            Err(error) => {
                if !logged_failure {
                    eprintln!("Discord launcher presence unavailable: {error}");
                    logged_failure = true;
                }
            }
        }
        thread::sleep(Duration::from_secs(15));
    }
}

#[cfg(windows)]
fn connect_and_set_activity() -> io::Result<()> {
    let mut pipe = open_pipe()?;
    write_frame(
        &mut pipe,
        0,
        &json!({ "v": 1, "client_id": APPLICATION_ID }),
    )?;
    read_frame(&mut pipe)?;

    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    write_frame(
        &mut pipe,
        1,
        &json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": launcher_activity(started)
            },
            "nonce": started.to_string()
        }),
    )?;
    read_frame(&mut pipe)?;

    loop {
        read_frame(&mut pipe)?;
    }
}

fn launcher_activity(started: u64) -> Value {
    json!({
        "details": "Chilling In The Launcher",
        "timestamps": { "start": started },
        "assets": {
            "large_image": "logo",
            "large_text": "VexClient"
        },
        "buttons": [{
            "label": "Get VexClient",
            "url": "https://vexclient.dev"
        }]
    })
}

#[cfg(windows)]
fn open_pipe() -> io::Result<std::fs::File> {
    let mut last_error = None;
    for index in 0..10 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\discord-ipc-{index}"))
        {
            Ok(pipe) => return Ok(pipe),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| io::Error::other("Discord IPC pipe not found")))
}

#[cfg(windows)]
fn write_frame(pipe: &mut std::fs::File, opcode: u32, payload: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(payload).map_err(io::Error::other)?;
    let length = u32::try_from(body.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "Discord RPC payload too large")
    })?;
    pipe.write_all(&opcode.to_le_bytes())?;
    pipe.write_all(&length.to_le_bytes())?;
    pipe.write_all(&body)?;
    pipe.flush()
}

#[cfg(windows)]
fn read_frame(pipe: &mut std::fs::File) -> io::Result<()> {
    let mut header = [0; 8];
    pipe.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes(header[..4].try_into().expect("four-byte opcode"));
    let length = u32::from_le_bytes(header[4..].try_into().expect("four-byte length"));
    if length > 1 << 20 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Discord RPC response too large",
        ));
    }
    let mut body = vec![0; length as usize];
    pipe.read_exact(&mut body)?;
    if opcode == 2 {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionAborted,
            "Discord closed the IPC connection",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_activity_has_the_requested_details() {
        let activity = launcher_activity(1);
        assert_eq!(activity["details"], "Chilling In The Launcher");
        assert_eq!(activity["assets"]["large_image"], "logo");
        assert_eq!(activity["buttons"][0]["url"], "https://vexclient.dev");
    }
}
