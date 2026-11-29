//! Breeze for Minecraft on phones (Android first).
//!
//! Every request to the Breeze API and every file the app saves happens
//! here, in Rust; the page only calls the commands below and never sees the
//! account token or the Microsoft sign-in session. Sign-in is the API's
//! device-code flow (`POST /auth/device/start` and `/poll`, the website's
//! flow): the player approves on Microsoft's own page and the API mints the
//! Breeze token, so no Microsoft token and no secret ever reach the phone.

mod addon;
mod api;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::PathBuf, sync::Mutex, time::Duration};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_handoff::HandoffExt;
use tauri_plugin_opener::OpenerExt;

const OFFLINE: &str = "Could not reach Breeze. Check your connection.";

struct AppState {
    http: reqwest::Client,
    base: String,
    pending: Mutex<Option<PendingSignIn>>,
}

/// The device-code session, held here so the page never sees it.
struct PendingSignIn {
    session: String,
    verification_uri: String,
}

#[derive(Serialize, Deserialize)]
struct StoredSession {
    token: String,
}

/// What the page may know about the account.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Account {
    username: String,
    uuid: String,
    role: String,
}

fn session_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("session.json"))
}

fn stored_token(app: &AppHandle) -> Option<String> {
    let text = std::fs::read_to_string(session_file(app).ok()?).ok()?;
    serde_json::from_str::<StoredSession>(&text).ok().map(|s| s.token).filter(|t| !t.is_empty())
}

fn store_token(app: &AppHandle, token: &str) -> Result<(), String> {
    let path = session_file(app)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(&StoredSession { token: token.to_string() }).unwrap_or_default())
        .map_err(|_| "Could not save the sign-in on this phone.".to_string())?;
    std::fs::rename(&tmp, &path).map_err(|_| "Could not save the sign-in on this phone.".to_string())
}

fn forget_token(app: &AppHandle) {
    if let Ok(path) = session_file(app) {
        let _ = std::fs::remove_file(path);
    }
}

fn account_from(user: &Value) -> Option<Account> {
    Some(Account {
        username: user.get("username")?.as_str()?.to_string(),
        uuid: user.get("uuid")?.as_str()?.to_string(),
        role: user.get("role").and_then(Value::as_str).unwrap_or("user").to_string(),
    })
}

async fn get_json(state: &AppState, path: &str, token: Option<&str>) -> Result<(u16, Value), String> {
    let mut req = state.http.get(format!("{}{}", state.base, path));
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    let res = req.send().await.map_err(|_| OFFLINE.to_string())?;
    let status = res.status().as_u16();
    let body = res.json::<Value>().await.unwrap_or(Value::Null);
    Ok((status, body))
}

fn api_error(body: &Value, fallback: &str) -> String {
    body.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| fallback.to_string())
}

/// The signed-in account, or null. A token the API no longer accepts is
/// forgotten.
#[tauri::command]
async fn account(app: AppHandle, state: State<'_, AppState>) -> Result<Option<Account>, String> {
    let Some(token) = stored_token(&app) else { return Ok(None) };
    let (status, body) = get_json(&state, "/users/me", Some(&token)).await?;
    if status == 401 || status == 403 || status == 404 {
        forget_token(&app);
        return Ok(None);
    }
    if status != 200 {
        return Err("Breeze could not load your account. Try again later.".into());
    }
    Ok(body.get("user").and_then(account_from))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SignInCode {
    user_code: String,
    verification_uri: String,
    interval: u64,
    expires_in: u64,
}

#[tauri::command]
async fn sign_in_start(state: State<'_, AppState>) -> Result<SignInCode, String> {
    let res = state
        .http
        .post(format!("{}/auth/device/start", state.base))
        .json(&serde_json::json!({}))
        .send()
        .await
        .map_err(|_| OFFLINE.to_string())?;
    let ok = res.status().is_success();
    let body = res.json::<Value>().await.unwrap_or(Value::Null);
    if !ok {
        return Err(api_error(&body, "Could not start Microsoft sign-in. Try again shortly."));
    }
    let session = body.get("session").and_then(Value::as_str).unwrap_or_default().to_string();
    let user_code = body.get("user_code").and_then(Value::as_str).unwrap_or_default().to_string();
    let uri = body.get("verification_uri").and_then(Value::as_str).unwrap_or("https://www.microsoft.com/link").to_string();
    if session.is_empty() || user_code.is_empty() || !api::sign_in_page_ok(&uri) {
        return Err("Breeze sent a sign-in answer the app does not understand.".into());
    }
    let interval = body.get("interval").and_then(Value::as_u64).unwrap_or(5).clamp(3, 30);
    let expires_in = body.get("expires_in").and_then(Value::as_u64).unwrap_or(900);
    *state.pending.lock().unwrap() = Some(PendingSignIn { session, verification_uri: uri.clone() });
    Ok(SignInCode { user_code, verification_uri: uri, interval, expires_in })
}

/// Opens Microsoft's sign-in page (the one the API named, checked again) in
/// the phone's browser.
#[tauri::command]
fn open_sign_in_page(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let uri = state.pending.lock().unwrap().as_ref().map(|p| p.verification_uri.clone());
    let Some(uri) = uri.filter(|u| api::sign_in_page_ok(u)) else {
        return Err("Start the sign-in first.".into());
    };
    app.opener().open_url(uri, None::<&str>).map_err(|_| "Could not open the browser.".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SignInPoll {
    status: &'static str,
    interval: Option<u64>,
    account: Option<Account>,
}

#[tauri::command]
async fn sign_in_poll(app: AppHandle, state: State<'_, AppState>) -> Result<SignInPoll, String> {
    let session = state.pending.lock().unwrap().as_ref().map(|p| p.session.clone());
    let Some(session) = session else { return Err("Start the sign-in first.".into()) };
    let res = state
        .http
        .post(format!("{}/auth/device/poll", state.base))
        .json(&serde_json::json!({ "session": session }))
        .send()
        .await
        .map_err(|_| OFFLINE.to_string())?;
    let status = res.status().as_u16();
    let body = res.json::<Value>().await.unwrap_or(Value::Null);
    if status != 200 {
        *state.pending.lock().unwrap() = None;
        let msg = api_error(&body, "Sign-in failed. Start again.");
        // The API makes a Breeze account from the Minecraft: Java Edition
        // profile; an account without one gets this from Minecraft's servers.
        if msg.contains("Minecraft token") || msg.contains("Minecraft profile") {
            return Err("This Microsoft account has no Minecraft: Java Edition profile, which Breeze accounts use. You can still install the add-on and play.".into());
        }
        return Err(msg);
    }
    if body.get("pending").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(SignInPoll { status: "pending", interval: body.get("interval").and_then(Value::as_u64), account: None });
    }
    let token = body.get("token").and_then(Value::as_str).unwrap_or_default();
    let account = body.get("user").and_then(account_from);
    if token.is_empty() || account.is_none() {
        *state.pending.lock().unwrap() = None;
        return Err("Breeze sent a sign-in answer the app does not understand.".into());
    }
    store_token(&app, token)?;
    *state.pending.lock().unwrap() = None;
    log::info!("BREEZE signed in");
    Ok(SignInPoll { status: "done", interval: None, account })
}

#[tauri::command]
fn sign_out(app: AppHandle, state: State<'_, AppState>) {
    forget_token(&app);
    *state.pending.lock().unwrap() = None;
}

/// The team's announcements (GET /announcements, what the launcher shows).
#[tauri::command]
async fn news(state: State<'_, AppState>) -> Result<Vec<Value>, String> {
    let (status, body) = get_json(&state, "/announcements", None).await?;
    if status != 200 {
        return Err("Breeze could not load the news. Try again later.".into());
    }
    let items = body.get("announcements").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(items
        .into_iter()
        .take(10)
        .map(|a| {
            serde_json::json!({
                "id": a.get("id"), "title": a.get("title"), "body": a.get("body"),
                "from": a.get("from"), "role": a.get("role"), "createdAt": a.get("created_at"),
            })
        })
        .collect())
}

/// Release notes (GET /changelog, what breezeclient.net shows).
#[tauri::command]
async fn changelog(state: State<'_, AppState>) -> Result<Vec<Value>, String> {
    let (status, body) = get_json(&state, "/changelog", None).await?;
    if status != 200 || body.get("fallback").and_then(Value::as_bool).unwrap_or(false) {
        return Err("Breeze could not load the changelog. Try again later.".into());
    }
    let items = body.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(items
        .into_iter()
        .take(10)
        .map(|e| {
            serde_json::json!({
                "id": e.get("id"), "version": e.get("version"), "title": e.get("title"),
                "changes": e.get("changes"), "createdAt": e.get("created_at"),
            })
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddonStatus {
    available: bool,
    version: Option<String>,
    size: Option<u64>,
    game_installed: bool,
}

async fn fetch_addon_info(state: &AppState) -> Result<addon::AddonInfo, String> {
    let res = state.http.get(format!("{}/bedrock/addon", state.base)).send().await.map_err(|_| OFFLINE.to_string())?;
    if !res.status().is_success() {
        return Err("Breeze could not say which add-on is current. Try again later.".into());
    }
    res.json::<addon::AddonInfo>().await.map_err(|_| "Breeze sent an answer the app does not understand.".to_string())
}

#[tauri::command]
async fn addon_status(app: AppHandle, state: State<'_, AppState>) -> Result<AddonStatus, String> {
    let info = fetch_addon_info(&state).await?;
    let ok = addon::expected(&info).is_ok();
    Ok(AddonStatus {
        available: ok,
        version: info.version.filter(|_| ok),
        size: info.size.filter(|_| ok),
        game_installed: app.handoff().game_installed().unwrap_or(false),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddonInstall {
    version: Option<String>,
    sha256: String,
    /// True when Minecraft took the file; then the game shows its own import.
    handed_over: bool,
    /// Why not, when it did not: `not_installed` or `game_refused`.
    reason: Option<String>,
}

/// Downloads the add-on the API names, checks its size and SHA-256, saves it
/// in the app's own cache and hands it to Minecraft. Nothing reaches the game
/// unless every check passed.
#[tauri::command]
async fn addon_install(app: AppHandle, state: State<'_, AppState>) -> Result<AddonInstall, String> {
    let info = fetch_addon_info(&state).await?;
    let want = addon::expected(&info)?;
    let res = state
        .http
        .get(format!("{}/bedrock/addon/{}", state.base, want.file))
        .send()
        .await
        .map_err(|_| "Could not download the Breeze add-on. Check your connection.".to_string())?;
    if !res.status().is_success() {
        return Err("Could not download the Breeze add-on. Try again later.".into());
    }
    if res.content_length().unwrap_or(0) > addon::MAX_ADDON_BYTES {
        return Err("The Breeze add-on download is larger than expected.".into());
    }
    let bytes = res.bytes().await.map_err(|_| "The Breeze add-on download was cut off. Try again.".to_string())?;
    let sha = addon::verify(&bytes, &want)?;
    log::info!("BREEZE addon verified file={} size={} sha256={}", want.file, bytes.len(), sha);

    let dir = app.handoff().addon_dir()?;
    // Only the newest add-on is kept in the shared folder.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let path = dir.join(&want.file);
    let tmp = dir.join(format!("{}.part", want.file));
    std::fs::write(&tmp, &bytes).map_err(|_| "Could not save the add-on on this phone.".to_string())?;
    std::fs::rename(&tmp, &path).map_err(|_| "Could not save the add-on on this phone.".to_string())?;

    let outcome = app.handoff().share_addon(&want.file)?;
    log::info!("BREEZE addon handoff ok={} reason={}", outcome.ok, outcome.reason.as_deref().unwrap_or("-"));
    Ok(AddonInstall { version: info.version, sha256: sha, handed_over: outcome.ok, reason: outcome.reason })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameOpen {
    opened: bool,
    reason: Option<String>,
}

#[tauri::command]
fn game_installed(app: AppHandle) -> bool {
    app.handoff().game_installed().unwrap_or(false)
}

#[tauri::command]
fn open_game(app: AppHandle) -> Result<GameOpen, String> {
    let o = app.handoff().open_game()?;
    log::info!("BREEZE open game ok={} reason={}", o.ok, o.reason.as_deref().unwrap_or("-"));
    Ok(GameOpen { opened: o.ok, reason: o.reason })
}

/// The page says which screen it shows (one word); logged for the emulator
/// test, which reads it from logcat.
#[tauri::command]
fn ui_ready(screen: String) {
    let screen: String = screen.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(32).collect();
    log::info!("BREEZE_UI screen={screen}");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "android")]
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("Breeze"));

    let http = reqwest::Client::builder()
        .user_agent(concat!("BreezeMobile/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("http client");
    let base = api::api_base();
    log::info!("BREEZE start version={} api={}", env!("CARGO_PKG_VERSION"), base);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_handoff::init())
        .manage(AppState { http, base, pending: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![
            account,
            sign_in_start,
            open_sign_in_page,
            sign_in_poll,
            sign_out,
            news,
            changelog,
            addon_status,
            addon_install,
            game_installed,
            open_game,
            ui_ready
        ])
        .run(tauri::generate_context!())
        .expect("error while running Breeze");
}
