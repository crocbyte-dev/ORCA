//! Yeacrew on your phone: a small web server inside Yeacrew that shows the phone page and carries its messages.
//!
//! Off until you switch it on. It listens on this computer only (127.0.0.1): your phone reaches it through your own
//! private Tailscale network, which also encrypts it, so nothing is ever open to the internet or the local Wi-Fi.
//! A phone must be paired once with a code shown on this computer; it then holds a random key (only its hash is
//! stored here) that you can take back at any time.
//!
//! The Yeacrew window stays the one place where chats run. The phone asks the window (`remote-call` →
//! `remote_reply`), and the window tells the phone what changed (`remote_push`), so both always show the same thing.

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State as AxState};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{broadcast, oneshot};

pub(crate) const PORT: u16 = 4747;
const CODE_TTL: Duration = Duration::from_secs(600);
const CODE_TRIES: u32 = 5;
const MAX_MESSAGE: usize = 24 * 1024 * 1024; // a photo, base64

// ---------- what is stored (remote.json, readable by you only) ----------
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub enabled: bool,
    /// do not go to sleep while plugged in (awake.rs)
    pub awake: bool,
    pub devices: Vec<Device>,
    pub vault: Option<crate::admin::Vault>,
    pub guard: crate::admin::Guard,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// SHA-256 of the key the phone holds; the key itself is never stored here
    pub hash: String,
    pub added: u64,
    pub seen: u64,
}

pub(crate) fn dir() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(p) = TEST_DIR.with(|t| t.borrow().clone()) {
        return Ok(p);
    }
    Ok(dirs::config_dir().ok_or("no config dir")?.join("agentic-sandbox"))
}

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

static CONFIG: Mutex<()> = Mutex::new(());

pub(crate) fn load() -> Config {
    dir().ok().and_then(|d| crate::store::read_json(&d.join("remote.json")).ok()).unwrap_or_default()
}

/// Change the stored settings (one writer at a time; written whole, then swapped in).
pub(crate) fn update<T>(f: impl FnOnce(&mut Config) -> T) -> Result<T, String> {
    let _one = CONFIG.lock().unwrap();
    let path = dir()?.join("remote.json");
    // a file that is there but unreadable must not be replaced with an empty one
    let mut c: Config = if path.exists() { crate::store::read_json(&path)? } else { Config::default() };
    let out = f(&mut c);
    write_private(&path, &serde_json::to_vec_pretty(&c).map_err(|e| e.to_string())?)?;
    Ok(out)
}

/// Write a file only you can read (0600 on Linux / macOS; on Windows your profile folder is already private).
pub(crate) fn write_private(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    std::fs::create_dir_all(path.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(&tmp).map_err(|e| e.to_string())?;
    f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

// ---------- keys ----------
pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the system's random source works");
    b
}
fn hash(token: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(token.as_bytes()))
}
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}
/// Letters and digits that can't be mistaken for each other; 32 of them, so every one is equally likely.
const CODE_CHARS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
fn new_code() -> String {
    random::<8>().iter().map(|b| CODE_CHARS[(b % 32) as usize] as char).collect()
}
pub(crate) fn clean_code(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase()
}

pub(crate) struct Code {
    code: String,
    until: Instant,
    tries: u32,
}

/// Is this the code on screen? A wrong guess counts, and after a few the code is gone.
pub(crate) fn try_code(slot: &mut Option<Code>, given: &str) -> Result<(), String> {
    const GONE: &str = "No code is waiting. Press “Add a phone” in Yeacrew on the computer for a new one.";
    let Some(c) = slot else { return Err(GONE.into()) };
    if Instant::now() > c.until {
        *slot = None;
        return Err(GONE.into());
    }
    if same(&c.code, &clean_code(given)) {
        *slot = None; // works once
        return Ok(());
    }
    c.tries += 1;
    if c.tries >= CODE_TRIES {
        *slot = None;
        return Err(GONE.into());
    }
    Err("That code is not right.".into())
}

/// The device whose key this cookie holds (phones paired before 1.15 have it under the old name).
pub(crate) fn device_of<'a>(devices: &'a [Device], cookie: &str) -> Option<&'a Device> {
    let v = cookie.split(';').find_map(|p| p.trim().strip_prefix("yeacrew_dev=").or(p.trim().strip_prefix("orca_dev=")))?;
    let (id, token) = v.split_once('.')?;
    devices.iter().find(|d| d.id == id && same(&d.hash, &hash(token)))
}

/// Only this computer's own address and your Tailscale name are answered: a web page that points its own name at
/// 127.0.0.1 (DNS rebinding) gets nothing.
pub(crate) fn host_ok(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(n, p)| if p.chars().all(|c| c.is_ascii_digit()) { n } else { host }).to_ascii_lowercase();
    name == "localhost" || name == "127.0.0.1" || (name.ends_with(".ts.net") && name.len() > 7)
}
/// Messages are only taken from Yeacrew's own page.
pub(crate) fn origin_ok(headers: &HeaderMap) -> bool {
    let get = |k| headers.get(k).and_then(|v: &header::HeaderValue| v.to_str().ok());
    match (get(header::ORIGIN), get(header::HOST)) {
        (Some(o), Some(h)) => o.split_once("://").is_some_and(|(_, rest)| rest.eq_ignore_ascii_case(h)),
        _ => false,
    }
}

// ---------- running state ----------
#[derive(Clone)]
enum Out {
    /// text for one device, or for all
    Text(Option<String>, Arc<str>),
    /// this device was removed
    Kick(String),
    Stop,
}

pub struct Remote {
    out: broadcast::Sender<Out>,
    code: Mutex<Option<Code>>,
    waiting: Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>,
    next: AtomicU64,
    online: Mutex<HashMap<String, u32>>,
    stop: Mutex<Option<oneshot::Sender<()>>>,
    error: Mutex<String>,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            out: broadcast::channel(2048).0,
            code: Mutex::default(),
            waiting: Mutex::default(),
            next: AtomicU64::new(1),
            online: Mutex::default(),
            stop: Mutex::default(),
            error: Mutex::default(),
        }
    }
}

/// Tell the phones (or one phone) that something happened.
pub(crate) fn push(app: &AppHandle, device: Option<&str>, event: &str, data: Value) {
    let text = json!({ "e": event, "d": data }).to_string();
    let _ = app.state::<Remote>().out.send(Out::Text(device.map(str::to_owned), text.into()));
}

/// Ask the Yeacrew window to do something and wait for its answer.
async fn ask_window(app: &AppHandle, method: &str, args: Value) -> Result<Value, String> {
    let r = app.state::<Remote>();
    let id = r.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    r.waiting.lock().unwrap().insert(id, tx);
    let _ = app.emit_to("main", "remote-call", json!({ "id": id, "method": method, "args": args }));
    let got = tokio::time::timeout(Duration::from_secs(40), rx).await;
    r.waiting.lock().unwrap().remove(&id);
    match got {
        Ok(Ok(v)) => v,
        _ => Err("The Yeacrew window on the computer did not answer.".into()),
    }
}

#[tauri::command]
pub fn remote_reply(remote: State<Remote>, id: u64, ok: bool, value: Value) {
    if let Some(tx) = remote.waiting.lock().unwrap().remove(&id) {
        let _ = tx.send(if ok { Ok(value) } else { Err(value.as_str().unwrap_or("That did not work.").to_owned()) });
    }
}

#[tauri::command]
pub fn remote_push(app: AppHandle, event: String, data: Value) {
    push(&app, None, &event, data);
}

// ---------- the server ----------
pub fn start(app: &AppHandle) {
    let r = app.state::<Remote>();
    let mut stop = r.stop.lock().unwrap();
    if stop.is_some() {
        return;
    }
    let (tx, rx) = oneshot::channel::<()>();
    *stop = Some(tx);
    r.error.lock().unwrap().clear();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let router = Router::new()
            .route("/api/pair", post(pair))
            .route("/ws", get(socket))
            .fallback(get(page))
            .layer(axum::middleware::from_fn(guard))
            .with_state(app.clone());
        let run = async {
            let port = port();
            let l = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.map_err(|e| format!("port {port} is not free: {e}"))?;
            axum::serve(l, router).with_graceful_shutdown(async { let _ = rx.await; }).await.map_err(|e| e.to_string())
        };
        // the window sends phones what changed on this beat; its own timers nearly stop while it is minimised
        let beat = async {
            let mut t = tokio::time::interval(Duration::from_millis(300));
            loop {
                t.tick().await;
                let someone = !app.state::<Remote>().online.lock().unwrap().is_empty();
                if someone {
                    let _ = app.emit_to("main", "remote-tick", ());
                }
            }
        };
        let ended = tokio::select! { r = run => r, _ = beat => Ok(()) };
        if let Err(e) = ended {
            let r = app.state::<Remote>();
            *r.error.lock().unwrap() = e;
            *r.stop.lock().unwrap() = None;
            let _ = app.emit("remote-changed", ());
        }
    });
}

fn port() -> u16 {
    std::env::var("YEACREW_PHONE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT)
}

fn halt(app: &AppHandle) {
    let r = app.state::<Remote>();
    let _ = r.out.send(Out::Stop);
    let stop = r.stop.lock().unwrap().take();
    if let Some(tx) = stop {
        let _ = tx.send(());
    }
}

/// Every answer: right address only, and headers that keep the page from being framed or loading anything foreign.
async fn guard(req: Request, next: Next) -> Response {
    let ok = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).is_some_and(host_ok);
    if !ok {
        return (StatusCode::MISDIRECTED_REQUEST, "wrong address").into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    for (k, v) in [
        ("content-security-policy", "default-src 'self'; connect-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-cache"),
    ] {
        h.insert(k, v.parse().unwrap());
    }
    res
}

/// The phone page and its parts, from Yeacrew's own built-in files. Nothing else can be asked for.
async fn page(AxState(app): AxState<AppHandle>, uri: Uri) -> Response {
    let name = match uri.path() {
        "/" => "phone.html",
        p if p.starts_with("/assets/") && !p.contains("..") => &p[1..],
        "/phone.webmanifest" => "phone.webmanifest",
        "/phone-sw.js" => "phone-sw.js",
        "/phone-icon.png" => "phone-icon.png",
        "/yeacrew-mark.svg" => "yeacrew-mark.svg",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    match app.asset_resolver().get(name.to_owned()) {
        Some(a) => ([(header::CONTENT_TYPE, if name.ends_with(".webmanifest") { "application/manifest+json".into() } else { a.mime_type })], a.bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct PairBody {
    code: String,
    #[serde(default)]
    name: String,
}

async fn pair(AxState(app): AxState<AppHandle>, headers: HeaderMap, Json(b): Json<PairBody>) -> Response {
    if !origin_ok(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let checked = try_code(&mut app.state::<Remote>().code.lock().unwrap(), &b.code);
    if let Err(e) = checked {
        return (StatusCode::FORBIDDEN, e).into_response();
    }
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random::<32>());
    let name: String = b.name.chars().filter(|c| !c.is_control()).take(40).collect();
    let now = crate::store::now_ms();
    let d = Device { id: uuid::Uuid::new_v4().simple().to_string(), name: if name.trim().is_empty() { "Phone".into() } else { name.trim().into() }, hash: hash(&token), added: now, seen: now };
    let id = d.id.clone();
    crate::admin::log(&format!("paired: {}", d.name));
    if let Err(e) = update(|c| c.devices.push(d)) {
        return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
    }
    let _ = app.emit("remote-changed", ());
    let secure = headers.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let cookie = format!("yeacrew_dev={id}.{token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=34560000{}", if secure { "; Secure" } else { "" });
    ([(header::SET_COOKIE, cookie)], "ok").into_response()
}

async fn socket(AxState(app): AxState<AppHandle>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    if !origin_ok(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let cookie = headers.get(header::COOKIE).and_then(|c| c.to_str().ok()).unwrap_or("");
    let device = device_of(&load().devices, cookie).cloned();
    ws.max_message_size(MAX_MESSAGE).on_upgrade(move |s| async move {
        match device {
            Some(d) => serve(app, s, d).await,
            None => {
                // told apart from "computer unreachable", so the page can ask for a code
                let mut s = s;
                let _ = s.send(Message::Text(json!({ "e": "unpaired" }).to_string().into())).await;
            }
        }
    })
}

#[derive(Deserialize)]
struct Call {
    id: u64,
    m: String,
    #[serde(default)]
    a: Value,
}

async fn serve(app: AppHandle, mut ws: WebSocket, dev: Device) {
    let mut out = app.state::<Remote>().out.subscribe();
    let (done, mut answers) = tokio::sync::mpsc::unbounded_channel::<String>();
    count(&app, &dev.id, true);
    let mut beat = tokio::time::interval(Duration::from_secs(15));
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            m = ws.recv() => {
                let Some(Ok(m)) = m else { break };
                heard = Instant::now();
                let Message::Text(t) = m else { if matches!(m, Message::Close(_)) { break } else { continue } };
                let Ok(call) = serde_json::from_str::<Call>(&t) else { continue };
                let (app, dev, done) = (app.clone(), dev.clone(), done.clone());
                // keystrokes must arrive in the order they were typed; everything else runs side by side
                if call.m == "term.write" {
                    let _ = done.send(answer(call.id, handle(&app, &dev, &call.m, call.a).await));
                } else {
                    tokio::spawn(async move { let _ = done.send(answer(call.id, handle(&app, &dev, &call.m, call.a).await)); });
                }
            }
            Some(t) = answers.recv() => if ws.send(Message::Text(t.into())).await.is_err() { break },
            o = out.recv() => match o {
                Ok(Out::Text(to, t)) => if to.is_none_or(|d| d == dev.id) && ws.send(Message::Text(t.to_string().into())).await.is_err() { break },
                Ok(Out::Kick(id)) => if id == dev.id {
                    let _ = ws.send(Message::Text(json!({ "e": "unpaired" }).to_string().into())).await;
                    break;
                },
                Ok(Out::Stop) => break,
                // too much at once for a slow connection: the page asks for everything again
                Err(broadcast::error::RecvError::Lagged(_)) => if ws.send(Message::Text(json!({ "e": "resync" }).to_string().into())).await.is_err() { break },
                Err(_) => break,
            },
            _ = beat.tick() => {
                if heard.elapsed() > Duration::from_secs(50) || ws.send(Message::Ping(Default::default())).await.is_err() { break }
            }
        }
    }
    count(&app, &dev.id, false);
}

fn answer(id: u64, r: Result<Value, String>) -> String {
    match r {
        Ok(v) => json!({ "id": id, "ok": v }),
        Err(e) => json!({ "id": id, "err": e }),
    }
    .to_string()
}

fn count(app: &AppHandle, id: &str, up: bool) {
    let r = app.state::<Remote>();
    let n = {
        let mut o = r.online.lock().unwrap();
        let n = o.entry(id.to_owned()).or_insert(0);
        *n = if up { *n + 1 } else { n.saturating_sub(1) };
        let left = *n;
        if left == 0 {
            o.remove(id);
        }
        left
    };
    crate::admin::connection(app, id, n > 0);
    let now = crate::store::now_ms();
    let _ = update(|c| c.devices.iter_mut().filter(|d| d.id == id).for_each(|d| d.seen = now));
    let _ = app.emit("remote-changed", ());
}

async fn handle(app: &AppHandle, dev: &Device, method: &str, a: Value) -> Result<Value, String> {
    // removed while this connection was still open
    if !load().devices.iter().any(|d| d.id == dev.id) {
        return Err("This phone was removed.".into());
    }
    match method.split('.').next().unwrap_or("") {
        "admin" | "fs" | "term" => {
            let (app, dev, method) = (app.clone(), dev.clone(), method.to_owned());
            tokio::task::spawn_blocking(move || crate::admin::handle(&app, &dev, &method, &a)).await.map_err(|e| e.to_string())?
        }
        "upload" => {
            let data = base64::engine::general_purpose::STANDARD.decode(a["data"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
            crate::attach::store(a["name"].as_str().unwrap_or("photo.jpg"), &data).map(Value::from)
        }
        "device" if method == "device.forget" => {
            forget(app, &dev.id)?;
            Ok(Value::Null)
        }
        "home" | "chat" | "project" => ask_window(app, method, a).await,
        _ => Err("unknown request".into()),
    }
}

// ---------- settings, from the Yeacrew window ----------
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    awake: bool,
    /// the system is being kept awake right now
    holding: bool,
    plugged: bool,
    running: bool,
    error: String,
    port: u16,
    online: usize,
    devices: Vec<DeviceView>,
}
#[derive(Serialize)]
struct DeviceView {
    id: String,
    name: String,
    added: u64,
    seen: u64,
    online: bool,
}

#[tauri::command]
pub fn remote_status(remote: State<Remote>, awake: State<crate::awake::Awake>) -> Status {
    let c = load();
    let online = remote.online.lock().unwrap();
    let running = remote.stop.lock().unwrap().is_some();
    let error = remote.error.lock().unwrap().clone();
    Status {
        enabled: c.enabled,
        awake: c.awake,
        plugged: crate::awake::plugged_in(),
        holding: awake.holding.load(Ordering::Relaxed),
        running,
        error,
        port: port(),
        online: online.len(),
        devices: c.devices.into_iter().map(|d| DeviceView { online: online.contains_key(&d.id), id: d.id, name: d.name, added: d.added, seen: d.seen }).collect(),
    }
}

#[tauri::command]
pub fn remote_enable(app: AppHandle, on: bool) -> Result<(), String> {
    update(|c| c.enabled = on)?;
    crate::awake::look(&app);
    if on {
        start(&app);
    } else {
        crate::admin::end(&app, "phone access switched off");
        *app.state::<Remote>().code.lock().unwrap() = None;
        halt(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn remote_awake(app: AppHandle, on: bool) -> Result<(), String> {
    update(|c| c.awake = on)?;
    crate::awake::look(&app);
    Ok(())
}

#[derive(Serialize)]
pub struct Pairing {
    code: String,
    url: String,
    qr: String,
    minutes: u64,
}

/// A new one-time code, with a QR code that opens the page with the code filled in.
#[tauri::command]
pub fn remote_pair(remote: State<Remote>, address: String) -> Result<Pairing, String> {
    let code = new_code();
    let url = format!("{}/#{code}", address.trim_end_matches('/'));
    let qr = qrcode::QrCode::new(url.as_bytes()).map_err(|e| e.to_string())?.render::<qrcode::render::svg::Color>().min_dimensions(200, 200).build();
    *remote.code.lock().unwrap() = Some(Code { code: code.clone(), until: Instant::now() + CODE_TTL, tries: 0 });
    Ok(Pairing { code: format!("{}-{}", &code[..4], &code[4..]), url, qr, minutes: CODE_TTL.as_secs() / 60 })
}

#[tauri::command]
pub fn remote_forget(app: AppHandle, id: String) -> Result<(), String> {
    forget(&app, &id)
}

fn forget(app: &AppHandle, id: &str) -> Result<(), String> {
    let name = update(|c| {
        let name = c.devices.iter().find(|d| d.id == id).map(|d| d.name.clone());
        c.devices.retain(|d| d.id != id);
        name
    })?;
    if let Some(n) = name {
        crate::admin::log(&format!("removed: {n}"));
    }
    crate::admin::device_gone(app, id);
    let _ = app.state::<Remote>().out.send(Out::Kick(id.to_owned()));
    let _ = app.emit("remote-changed", ());
    Ok(())
}

// ---------- Tailscale ----------
fn tailscale(args: &[&str]) -> std::process::Command {
    let installed = std::path::Path::new(r"C:\Program Files\Tailscale\tailscale.exe");
    let mut c = if cfg!(windows) && installed.exists() { std::process::Command::new(installed) } else { std::process::Command::new("tailscale") };
    crate::pty::no_window(&mut c).args(args);
    c
}

#[derive(Serialize, Default)]
pub struct Tail {
    installed: bool,
    connected: bool,
    /// https://<this computer>.<your tailnet>.ts.net:4747
    address: String,
    /// the address already leads to Yeacrew
    serving: bool,
}

#[tauri::command]
pub async fn remote_tailscale() -> Tail {
    let Ok(o) = tailscale(&["status", "--json"]).output() else { return Tail::default() };
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
    let name = v["Self"]["DNSName"].as_str().unwrap_or("").trim_end_matches('.').to_owned();
    let connected = v["BackendState"] == "Running" && !name.is_empty();
    let serving = tailscale(&["serve", "status", "--json"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("127.0.0.1:{}", port())));
    Tail { installed: true, connected, address: if connected { format!("https://{name}:{}", port()) } else { String::new() }, serving }
}

/// Lead your Tailscale address to Yeacrew (or stop that). Only devices signed in to your own Tailscale can reach it.
#[tauri::command]
pub async fn remote_serve(on: bool) -> Result<String, String> {
    use std::io::Read;
    let (https, to) = (format!("--https={}", port()), format!("http://127.0.0.1:{}", port()));
    let args: Vec<&str> = if on { vec!["serve", "--bg", &https, &to] } else { vec!["serve", &https, "off"] };
    let mut child = tailscale(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|_| "Tailscale is not installed.".to_owned())?;
    // it can wait for you to switch something on in the browser: keep what it said instead of hanging
    let said = Arc::new(Mutex::new(String::new()));
    let pipes: Vec<Box<dyn Read + Send>> = vec![Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
    for mut p in pipes {
        let said = said.clone();
        std::thread::spawn(move || {
            let mut b = [0u8; 2048];
            while let Ok(n @ 1..) = p.read(&mut b) {
                said.lock().unwrap().push_str(&String::from_utf8_lossy(&b[..n]));
            }
        });
    }
    let t = Instant::now();
    let done = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s.success()),
            Ok(None) if t.elapsed() < Duration::from_secs(20) => tokio::time::sleep(Duration::from_millis(100)).await,
            _ => {
                let _ = child.kill();
                break None;
            }
        }
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    let text = said.lock().unwrap().trim().to_owned();
    if done == Some(true) { Ok(text) } else { Err(if text.is_empty() { "Tailscale did not answer.".into() } else { text }) }
}

#[cfg(test)]
#[path = "tests/remote_tests.rs"]
mod tests;
