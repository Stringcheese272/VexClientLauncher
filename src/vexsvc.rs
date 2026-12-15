//! Talks to the VexClient service (the same server the mod uses) for the Wardrobe: coins, which
//! cosmetics the player owns, buying and equipping. It signs in the way the mod does: the server hands
//! out a challenge, the launcher joins it on Mojang's session server with the player's Minecraft token,
//! and the server checks that with Mojang. Offline accounts can't do this, so the Wardrobe needs Microsoft.

use crate::auth::Account;
use crate::net::client;
use anyhow::{anyhow, bail, Result};
use futures::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

/// The VexClient backend answers on all of these names; they're tried in order (starting with the
/// last one that worked) so one name being unreachable doesn't take the online features down.
pub const HOSTS: [&str; 5] = ["service.vexclient.dev", "backend.vexclient.dev", "backendsvr.vexclient.dev", "vexsvr.cheesework.dev", "vexbackend.cheesework.dev"];
static PREFERRED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The hosts in the order to try them: the last one that worked first.
pub fn hosts() -> Vec<&'static str> {
    let p = PREFERRED.load(std::sync::atomic::Ordering::Relaxed) % HOSTS.len();
    (0..HOSTS.len()).map(|i| HOSTS[(p + i) % HOSTS.len()]).collect()
}

/// Remembers which host answered, so the next connection starts there.
pub fn worked(host: &str) {
    if let Some(i) = HOSTS.iter().position(|h| *h == host) {
        PREFERRED.store(i, std::sync::atomic::Ordering::Relaxed);
    }
}

async fn open() -> Result<Ws> {
    let mut last = String::new();
    for host in hosts() {
        match tokio::time::timeout(Duration::from_secs(8), tokio_tungstenite::connect_async(format!("wss://{host}"))).await {
            Ok(Ok((ws, _))) => {
                worked(host);
                return Ok(ws);
            }
            Ok(Err(e)) => last = e.to_string(),
            Err(_) => last = "timed out".into(),
        }
    }
    bail!("Couldn't reach the VexClient server: {last}")
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub struct Session {
    ws: Ws,
    next: u64,
}

impl Session {
    async fn call(&mut self, method: &str, data: Value) -> Result<Value> {
        self.next += 1;
        let id = self.next;
        let msg = json!({ "type": "request", "id": id, "method": method, "data": data });
        self.ws.send(Message::Text(msg.to_string().into())).await?;
        let wait = async {
            while let Some(frame) = self.ws.next().await {
                let text = match frame? {
                    Message::Text(t) => t.to_string(),
                    Message::Close(_) => break,
                    _ => continue,
                };
                let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
                if v["id"].as_u64() != Some(id) {
                    continue; // notifications and other answers
                }
                return match v["type"].as_str() {
                    Some("response") => Ok(v["result"].clone()),
                    _ => Err(anyhow!("{}", v["error"].as_str().unwrap_or("The VexClient server refused that"))),
                };
            }
            bail!("The VexClient server closed the connection")
        };
        tokio::time::timeout(Duration::from_secs(20), wait).await.map_err(|_| anyhow!("The VexClient server didn't answer"))?
    }

    pub async fn close(mut self) {
        let _ = self.ws.close(None).await;
    }
}

impl Session {
    /// Stays connected and hands every notification to `on` until the server closes the connection or
    /// `still_wanted` says stop (checked every few seconds).
    pub async fn listen(mut self, mut on: impl FnMut(&str, &Value), still_wanted: impl Fn() -> bool) -> Result<()> {
        let mut tick = tokio::time::interval(Duration::from_secs(5));
        loop {
            tokio::select! {
                frame = self.ws.next() => match frame {
                    None | Some(Ok(Message::Close(_))) => return Ok(()),
                    Some(Err(e)) => return Err(e.into()),
                    Some(Ok(Message::Text(t))) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&t) {
                            if v["type"] == "notification" {
                                on(v["method"].as_str().unwrap_or_default(), &v["data"]);
                            }
                        }
                    }
                    Some(Ok(_)) => {}
                },
                _ = tick.tick() => {
                    if !still_wanted() {
                        let _ = self.ws.close(None).await;
                        return Ok(());
                    }
                }
            }
        }
    }
}

/// Connects and signs in as this (Microsoft) account.
pub async fn connect(acc: &Account) -> Result<Session> {
    if acc.is_offline() || acc.access_token.is_empty() {
        bail!("The Wardrobe needs a Microsoft account. Offline accounts can't use VexClient's online features.");
    }
    let ws = open().await?;
    let mut s = Session { ws, next: 0 };
    let server_id = s.call("auth_challenge", json!(acc.name)).await?;
    let server_id = server_id.as_str().ok_or_else(|| anyhow!("bad challenge"))?;
    let resp = client()
        .post("https://sessionserver.mojang.com/session/minecraft/join")
        .json(&json!({ "accessToken": acc.access_token, "selectedProfile": acc.id.replace('-', ""), "serverId": server_id }))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("Mojang didn't accept the sign-in ({}). Try signing in with Microsoft again.", resp.status().as_u16());
    }
    s.call("auth_verify", Value::Null).await.map_err(|e| {
        let m = e.to_string();
        match m.strip_prefix("blacklisted:") {
            Some(r) => anyhow!("This account is blocked from VexClient's online features{}", if r.is_empty() { String::new() } else { format!(": {r}") }),
            None => e,
        }
    })?;
    Ok(s)
}

/// One request on a fresh signed-in connection.
pub async fn request(acc: &Account, method: &str, data: Value) -> Result<Value> {
    let mut s = connect(acc).await?;
    let out = s.call(method, data).await;
    s.close().await;
    out
}

#[cfg(test)]
mod host_tests {
    /// Network test: connects through the first backend name that answers from here.
    #[test]
    #[ignore]
    fn falls_back_to_a_working_host() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let t = std::time::Instant::now();
            let r = super::open().await;
            println!("connected={} via {} after {:.1}s", r.is_ok(), super::hosts()[0], t.elapsed().as_secs_f32());
            assert!(r.is_ok(), "{:?}", r.err());
        });
    }
}
