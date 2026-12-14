//! Accounts: offline (any name, no Vex server features) and Microsoft
//! (device code -> MSA token -> Xbox Live -> XSTS -> Minecraft services -> profile).

use crate::config::{self, Config};
use crate::net::client;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Account {
    /// Minecraft profile UUID without dashes (offline: derived from the name).
    pub id: String,
    pub name: String,
    /// "offline" or "microsoft"
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub access_token: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub refresh_token: String,
    /// Unix seconds when the Minecraft token stops working.
    pub expires_at: u64,
    pub xuid: String,
}

impl Account {
    pub fn is_offline(&self) -> bool {
        self.kind != "microsoft"
    }

    /// What the UI may see: no tokens.
    pub fn public(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "kind": self.kind })
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn load_accounts() -> Vec<Account> {
    config::read_json(&config::root().join("accounts.json")).unwrap_or_default()
}

pub fn save_accounts(accounts: &[Account]) -> Result<()> {
    config::write_json(&config::root().join("accounts.json"), &accounts)
}

pub fn upsert(account: Account) -> Result<()> {
    let mut all = load_accounts();
    all.retain(|a| !(a.id == account.id && a.kind == account.kind));
    all.insert(0, account);
    save_accounts(&all)
}

/// The same UUID vanilla servers give an offline player: UUID v3 of "OfflinePlayer:<name>".
pub fn offline_uuid(name: &str) -> String {
    let mut hash = md5::compute(format!("OfflinePlayer:{name}")).0;
    hash[6] = (hash[6] & 0x0f) | 0x30;
    hash[8] = (hash[8] & 0x3f) | 0x80;
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn offline(name: &str) -> Result<Account> {
    let name = name.trim();
    if name.is_empty() || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!("Use 1-16 letters, numbers or underscores");
    }
    Ok(Account { id: offline_uuid(name), name: name.to_string(), kind: "offline".into(), ..Default::default() })
}

// ---------- Microsoft ----------

#[derive(Serialize, Deserialize, Debug)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

fn require_client_id(cfg: &Config) -> Result<String> {
    let id = cfg.client_id();
    if id.is_empty() {
        bail!("Microsoft sign-in isn't set up yet: add your Azure app's client ID in Settings > Accounts (see MICROSOFT_AUTH.md).");
    }
    Ok(id)
}

pub async fn start_device_code(cfg: &Config) -> Result<DeviceCode> {
    let client_id = require_client_id(cfg)?;
    let resp = client().post(DEVICE_CODE_URL).form(&[("client_id", client_id.as_str()), ("scope", SCOPE)]).send().await?;
    let status = resp.status();
    let body: Value = resp.json().await?;
    if !status.is_success() {
        bail!("Microsoft refused the sign-in request: {}", body["error_description"].as_str().unwrap_or("unknown error"));
    }
    Ok(serde_json::from_value(body)?)
}

/// Waits until the user finishes signing in on the Microsoft page, then gets the Minecraft account.
pub async fn poll_device_code(cfg: &Config, device_code: &str, interval: u64) -> Result<Account> {
    let client_id = require_client_id(cfg)?;
    let mut wait = interval.max(1);
    let deadline = now() + 900;
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
        if now() > deadline {
            bail!("The sign-in code expired. Try again.");
        }
        let resp = client()
            .post(TOKEN_URL)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id.as_str()),
                ("device_code", device_code),
            ])
            .send()
            .await?;
        let body: Value = resp.json().await?;
        match body["error"].as_str() {
            None => {
                let access = body["access_token"].as_str().ok_or_else(|| anyhow!("no access token"))?;
                let refresh = body["refresh_token"].as_str().unwrap_or_default();
                return minecraft_login(access, refresh).await;
            }
            Some("authorization_pending") => {}
            Some("slow_down") => wait += 5,
            Some("authorization_declined") => bail!("Sign-in was declined."),
            Some("expired_token") => bail!("The sign-in code expired. Try again."),
            Some(other) => bail!("Microsoft sign-in failed: {}", body["error_description"].as_str().unwrap_or(other)),
        }
    }
}

// ---------- sign-in window (authorization code + PKCE) ----------

const AUTHORIZE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
/// Microsoft's redirect for desktop apps: the launcher's sign-in window stops when it gets here.
pub const NATIVE_REDIRECT: &str = "https://login.microsoftonline.com/common/oauth2/nativeclient";

pub struct LoginRequest {
    pub url: String,
    pub verifier: String,
    pub state: String,
}

fn b64url(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

pub fn login_request(cfg: &Config) -> Result<LoginRequest> {
    use sha2::Digest;
    let client_id = require_client_id(cfg)?;
    let mut raw = [0u8; 48];
    getrandom::getrandom(&mut raw).map_err(|e| anyhow!("no randomness: {e}"))?;
    let verifier = b64url(&raw);
    let mut st = [0u8; 16];
    getrandom::getrandom(&mut st).map_err(|e| anyhow!("no randomness: {e}"))?;
    let state = b64url(&st);
    let challenge = b64url(&sha2::Sha256::digest(verifier.as_bytes()));
    let url = format!(
        "{AUTHORIZE_URL}?client_id={}&response_type=code&redirect_uri={}&scope={}&code_challenge={challenge}&code_challenge_method=S256&state={state}&prompt=select_account",
        enc(&client_id),
        enc(NATIVE_REDIRECT),
        enc(SCOPE)
    );
    Ok(LoginRequest { url, verifier, state })
}

/// Reads the code (or the error) from the URL Microsoft sent the sign-in window to.
pub fn read_redirect(url: &str, state: &str) -> Result<String> {
    let query = url.split_once('?').map(|(_, q)| q).unwrap_or_default();
    let query = query.split('#').next().unwrap_or_default();
    let mut code = None;
    let mut got_state = None;
    let mut error = None;
    let mut desc = None;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let v = decode(v);
        match k {
            "code" => code = Some(v),
            "state" => got_state = Some(v),
            "error" => error = Some(v),
            "error_description" => desc = Some(v),
            _ => {}
        }
    }
    if let Some(e) = error {
        if e == "access_denied" {
            bail!("Sign-in was cancelled.");
        }
        bail!("Microsoft sign-in failed: {}", desc.unwrap_or(e));
    }
    if got_state.as_deref() != Some(state) {
        bail!("Sign-in answer didn't match. Try again.");
    }
    code.filter(|c| !c.is_empty()).ok_or_else(|| anyhow!("Microsoft didn't send a sign-in code"))
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Trades the code from the sign-in window for tokens, then gets the Minecraft account.
pub async fn redeem_code(cfg: &Config, code: &str, verifier: &str) -> Result<Account> {
    let client_id = require_client_id(cfg)?;
    let resp = client()
        .post(TOKEN_URL)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id.as_str()),
            ("code", code),
            ("redirect_uri", NATIVE_REDIRECT),
            ("code_verifier", verifier),
            ("scope", SCOPE),
        ])
        .send()
        .await?;
    let body: Value = resp.json().await?;
    if let Some(e) = body["error"].as_str() {
        bail!("Microsoft sign-in failed: {}", body["error_description"].as_str().unwrap_or(e));
    }
    let access = body["access_token"].as_str().ok_or_else(|| anyhow!("no access token"))?;
    let refresh = body["refresh_token"].as_str().unwrap_or_default();
    minecraft_login(access, refresh).await
}

/// Gets a fresh Minecraft token when the stored one is close to expiring.
pub async fn ensure_fresh(cfg: &Config, account: &Account) -> Result<Account> {
    if account.is_offline() || account.expires_at > now() + 300 {
        return Ok(account.clone());
    }
    if account.refresh_token.is_empty() {
        bail!("This Microsoft account needs to sign in again.");
    }
    let client_id = require_client_id(cfg)?;
    let resp = client()
        .post(TOKEN_URL)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id.as_str()),
            ("refresh_token", account.refresh_token.as_str()),
            ("scope", SCOPE),
        ])
        .send()
        .await?;
    let body: Value = resp.json().await?;
    if let Some(err) = body["error"].as_str() {
        bail!("Couldn't refresh the Microsoft sign-in ({err}). Sign in again.");
    }
    let access = body["access_token"].as_str().ok_or_else(|| anyhow!("no access token"))?;
    let refresh = body["refresh_token"].as_str().unwrap_or(&account.refresh_token);
    let fresh = minecraft_login(access, refresh).await?;
    upsert(fresh.clone())?;
    Ok(fresh)
}

async fn post_json(url: &str, body: Value, bearer: Option<&str>) -> Result<(u16, Value)> {
    let mut req = client().post(url).header("Accept", "application/json").json(&body);
    if let Some(token) = bearer {
        req = req.bearer_auth(token);
    }
    let resp = req.send().await.with_context(|| format!("POST {url}"))?;
    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

async fn minecraft_login(msa_access: &str, msa_refresh: &str) -> Result<Account> {
    // Xbox Live
    let (status, xbl) = post_json(
        "https://user.auth.xboxlive.com/user/authenticate",
        json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={msa_access}") },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }),
        None,
    )
    .await?;
    if status != 200 {
        bail!("Xbox Live sign-in failed (HTTP {status})");
    }
    let xbl_token = xbl["Token"].as_str().ok_or_else(|| anyhow!("Xbox Live gave no token"))?;
    let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or_else(|| anyhow!("Xbox Live gave no user hash"))?;

    // XSTS for Minecraft
    let (status, xsts) = post_json(
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }),
        None,
    )
    .await?;
    if status != 200 {
        let why = match xsts["XErr"].as_u64() {
            Some(2148916233) => "This Microsoft account has no Xbox profile. Sign in once at minecraft.net to create one.",
            Some(2148916235) => "Xbox Live isn't available in this account's country.",
            Some(2148916236) | Some(2148916237) => "This account needs adult verification on xbox.com.",
            Some(2148916238) => "This is a child account: an adult has to add it to a Microsoft family first.",
            _ => "Xbox sign-in (XSTS) failed.",
        };
        bail!("{why}");
    }
    let xsts_token = xsts["Token"].as_str().ok_or_else(|| anyhow!("XSTS gave no token"))?;
    let xuid = String::new();

    // Minecraft services
    let (status, mc) = post_json(
        "https://api.minecraftservices.com/authentication/login_with_xbox",
        json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }),
        None,
    )
    .await?;
    if status != 200 {
        if status == 403 || status == 401 {
            bail!("Minecraft services refused the login (HTTP {status}). New Azure apps must be approved by Mojang first: see MICROSOFT_AUTH.md, step 3.");
        }
        bail!("Minecraft login failed (HTTP {status})");
    }
    let mc_token = mc["access_token"].as_str().ok_or_else(|| anyhow!("Minecraft gave no token"))?;
    let expires_in = mc["expires_in"].as_u64().unwrap_or(86400);

    // Profile
    let resp = client().get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(mc_token).send().await?;
    if resp.status().as_u16() == 404 {
        bail!("This Microsoft account doesn't own Minecraft: Java Edition.");
    }
    if !resp.status().is_success() {
        bail!("Couldn't read the Minecraft profile (HTTP {})", resp.status());
    }
    let profile: Value = resp.json().await?;
    Ok(Account {
        id: profile["id"].as_str().unwrap_or_default().to_string(),
        name: profile["name"].as_str().unwrap_or_default().to_string(),
        kind: "microsoft".into(),
        access_token: mc_token.to_string(),
        refresh_token: msa_refresh.to_string(),
        expires_at: now() + expires_in,
        xuid,
    })
}
