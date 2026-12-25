//! Admin visits: your own Yeacrew password opens the computer's system files and a root terminal for a few minutes.
//!
//! Setup (once, at the computer): you type your sudo password and choose a separate, longer Yeacrew password. The sudo
//! password is stored only encrypted (XChaCha20-Poly1305) with a key made from the Yeacrew password (Argon2id), so
//! the file is useless without it, and no sudo rule is changed. From the phone you type only the Yeacrew password.
//!
//! A visit belongs to the phone that opened it, lasts ten minutes, and ends by itself if that phone disappears for a
//! minute. While it is open the sudo password is held in memory and handed to one `sudo` command at a time
//! (`sudo -k`: no ticket is left behind for other programs, so Claude's own commands can't ride along).
//! Every file is copied before it is replaced, and what happened is written to admin.log.
//!
//! Windows has no way to answer its admin prompt from afar: a visit there has the rights Yeacrew was started with.

use crate::remote::{self, Device};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

const VISIT: Duration = Duration::from_secs(600);
const GRACE: Duration = Duration::from_secs(60); // the phone lost its connection
const MAX_TEXT: u64 = 1024 * 1024;
const MIN_PASSWORD: usize = 10;
const MAX_TRIES: u32 = 10;

type Secret = Zeroizing<String>;

// ---------- the stored secret ----------
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Vault {
    salt: String,
    nonce: String,
    data: String,
    /// Argon2id cost, kept with the data so it can be raised later
    mem: u32,
    time: u32,
}

fn key(password: &str, salt: &[u8], mem: u32, time: u32) -> Result<Zeroizing<[u8; 32]>, String> {
    let p = argon2::Params::new(mem, time, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut k = Zeroizing::new([0u8; 32]);
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(password.as_bytes(), salt, &mut *k).map_err(|e| e.to_string())?;
    Ok(k)
}

pub(crate) fn seal(password: &str, secret: &str) -> Result<Vault, String> {
    let (salt, nonce) = (remote::random::<16>(), remote::random::<24>());
    let (mem, time) = (64 * 1024, 3);
    let k = key(password, &salt, mem, time)?;
    let data = XChaCha20Poly1305::new((&*k).into()).encrypt(XNonce::from_slice(&nonce), secret.as_bytes()).map_err(|_| "could not encrypt")?;
    Ok(Vault { salt: B64.encode(salt), nonce: B64.encode(nonce), data: B64.encode(data), mem, time })
}

/// None = wrong password.
pub(crate) fn unseal(v: &Vault, password: &str) -> Option<Secret> {
    let (salt, nonce, data) = (B64.decode(&v.salt).ok()?, B64.decode(&v.nonce).ok()?, B64.decode(&v.data).ok()?);
    if nonce.len() != 24 {
        return None;
    }
    let k = key(password, &salt, v.mem, v.time).ok()?;
    let plain = Zeroizing::new(XChaCha20Poly1305::new((&*k).into()).decrypt(XNonce::from_slice(&nonce), data.as_slice()).ok()?);
    String::from_utf8(plain.to_vec()).ok().map(Zeroizing::new)
}

/// Wrong passwords, remembered across restarts: a wait that doubles, then a lock only the computer itself can lift.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Guard {
    pub fails: u32,
    pub until: u64,
}

impl Guard {
    pub(crate) fn locked(&self) -> bool {
        self.fails >= MAX_TRIES
    }
    /// Counts the try before the password is looked at, so cutting Yeacrew off in between wins nothing.
    pub(crate) fn begin(&mut self, now: u64) -> Result<(), String> {
        if self.locked() {
            return Err("Locked after too many wrong passwords. Unlock it in Yeacrew on the computer: Settings › Phone & admin.".into());
        }
        if now < self.until {
            return Err(format!("Wait {} s before trying again.", (self.until - now).div_ceil(1000)));
        }
        self.fails += 1;
        if self.fails >= 3 {
            self.until = now + (15_000u64 << (self.fails - 3).min(8));
        }
        Ok(())
    }
}

// ---------- log ----------
pub(crate) fn log(line: &str) {
    let Ok(d) = remote::dir() else { return };
    let _ = std::fs::create_dir_all(&d);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("admin.log")) {
        let clean: String = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let _ = writeln!(f, "{}  {clean}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

// ---------- a visit ----------
struct Visit {
    n: u64,
    device: String,
    name: String,
    until: Instant,
    until_ms: u64,
    /// when the phone's last connection went away
    gone: Option<Instant>,
    sudo: Secret,
}

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

fn type_in(w: &Writer, data: &[u8]) -> std::io::Result<()> {
    let mut w = w.lock().unwrap();
    w.write_all(data)?;
    w.flush()
}

struct Term {
    device: String,
    root: bool,
    master: Box<dyn MasterPty + Send>,
    /// outside the list of terminals: a write can wait for the program to read, and must not hold up its output
    writer: Writer,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    /// recent output, so a phone that comes back sees where it was
    tail: String,
}

#[derive(Default)]
pub struct Admin {
    visit: Mutex<Option<Visit>>,
    terms: Mutex<HashMap<String, Term>>,
    /// one password check at a time
    checking: Mutex<u64>,
}

fn view(app: &AppHandle) -> Value {
    let c = remote::load();
    let a = app.state::<Admin>();
    let v = a.visit.lock().unwrap();
    json!({
        "ready": c.vault.is_some(),
        "locked": c.guard.locked(),
        "root": cfg!(unix),
        "visit": v.as_ref().map(|v| json!({ "device": v.device, "name": v.name, "until": v.until_ms, "now": crate::store::now_ms() })),
    })
}

/// Everyone sees a visit begin and end: the Yeacrew window and every phone.
fn announce(app: &AppHandle) {
    let v = view(app);
    let _ = app.emit("admin-changed", v.clone());
    remote::push(app, None, "admin", v);
}

fn open(app: &AppHandle, dev: &Device, password: &str) -> Result<(), String> {
    let a = app.state::<Admin>();
    let mut n = a.checking.lock().unwrap();
    let vault = remote::load().vault.ok_or("No admin password yet. Set one in Yeacrew on the computer: Settings › Phone & admin.")?;
    remote::update(|c| c.guard.begin(crate::store::now_ms()))??;
    let Some(sudo) = unseal(&vault, password) else {
        log(&format!("wrong password from {}", dev.name));
        let left = MAX_TRIES.saturating_sub(remote::load().guard.fails);
        return Err(if left == 0 { "Wrong password. Locked: unlock it in Yeacrew on the computer.".into() } else { format!("Wrong password. {left} tries left.") });
    };
    remote::update(|c| c.guard = Guard::default())?;
    if cfg!(unix) {
        run_sudo(&sudo, &["true"], &[]).map_err(|e| if e == BAD_SUDO { "Your sudo password has changed. Set up admin access again in Yeacrew on the computer.".into() } else { e })?;
    }
    // the same phone renews its time; another phone takes over
    let renew = a.visit.lock().unwrap().as_ref().is_some_and(|v| v.device == dev.id);
    if !renew {
        end(app, "another phone took over");
    }
    *n += 1;
    let me = *n;
    *a.visit.lock().unwrap() = Some(Visit {
        n: me,
        device: dev.id.clone(),
        name: dev.name.clone(),
        until: Instant::now() + VISIT,
        until_ms: crate::store::now_ms() + VISIT.as_millis() as u64,
        gone: None,
        sudo,
    });
    log(&format!("{} {}", dev.name, if renew { "renewed the visit" } else { "opened a visit" }));
    announce(app);
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let over = match app.state::<Admin>().visit.lock().unwrap().as_ref() {
            Some(v) if v.n == me => {
                // both clocks: one of them stands still while the computer sleeps
                if Instant::now() >= v.until || crate::store::now_ms() >= v.until_ms {
                    "time is up"
                } else if v.gone.is_some_and(|t| t.elapsed() > GRACE) {
                    "the phone lost its connection"
                } else {
                    continue;
                }
            }
            _ => return,
        };
        return end(&app, over);
    });
    Ok(())
}

/// Ends the visit, if there is one: the password leaves memory and its terminals close.
pub(crate) fn end(app: &AppHandle, why: &str) {
    if let Some(terms) = close_visit(app, why) {
        announce(app);
        drop(terms); // they close on their own threads
    }
}

/// Yeacrew is closing: end the visit and give its terminals a moment to go (leaving in the middle of that can hang on
/// Windows, and would leave a root shell to itself on Linux). Nobody is told: the window is already gone, and
/// sending it something now would wait for ever.
pub(crate) fn quit(app: &AppHandle) {
    let busy = close_visit(app, "Yeacrew was closed").unwrap_or_default();
    let t = Instant::now();
    while busy.iter().any(|h| !h.is_finished()) && t.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn close_visit(app: &AppHandle, why: &str) -> Option<Vec<std::thread::JoinHandle<()>>> {
    let a = app.state::<Admin>();
    let v = a.visit.lock().unwrap().take()?;
    let terms: Vec<Term> = a.terms.lock().unwrap().drain().map(|(_, t)| t).collect();
    log(&format!("visit ended: {why}"));
    Some(terms.into_iter().map(|t| stop_term(t, &v.sudo)).collect())
}

pub(crate) fn connection(app: &AppHandle, device: &str, here: bool) {
    if let Some(v) = app.state::<Admin>().visit.lock().unwrap().as_mut().filter(|v| v.device == device) {
        v.gone = if here { None } else { Some(Instant::now()) };
    }
}

pub(crate) fn device_gone(app: &AppHandle, device: &str) {
    if app.state::<Admin>().visit.lock().unwrap().as_ref().is_some_and(|v| v.device == device) {
        end(app, "the phone was removed");
    }
}

/// The sudo password, if this phone has a visit open right now.
fn visiting(app: &AppHandle, dev: &Device) -> Option<Secret> {
    app.state::<Admin>().visit.lock().unwrap().as_ref().filter(|v| v.device == dev.id && Instant::now() < v.until && crate::store::now_ms() < v.until_ms).map(|v| v.sudo.clone())
}
const NEED: &str = "admin"; // the page asks for the password when it sees this

// ---------- sudo ----------
const BAD_SUDO: &str = "sudo did not accept the password";
/// Input after this line is the command's own. Without it, a sudo that needs no password would hand the password
/// line to the command as if it were data.
const MARK: &str = "--yeacrew--";

fn run_sudo(sudo: &str, cmd: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    let mut c = std::process::Command::new("sudo");
    c.args(["-k", "-S", "-p", "", "--"]).args(cmd).current_dir("/").env("LC_ALL", "C");
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("sudo: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let mut lead = Zeroizing::new(Vec::with_capacity(sudo.len() + 16));
    lead.extend_from_slice(sudo.as_bytes());
    lead.extend_from_slice(format!("\n{MARK}\n").as_bytes());
    let input = input.to_vec();
    let feed = std::thread::spawn(move || {
        let _ = stdin.write_all(&lead).and_then(|_| stdin.write_all(&input));
    });
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = feed.join();
    if out.status.success() {
        return Ok(out.stdout);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    if err.contains("incorrect password") || err.contains("Sorry, try again") || err.contains("no password was provided") {
        return Err(BAD_SUDO.into());
    }
    Err(err.lines().last().map(str::trim).filter(|l| !l.is_empty()).unwrap_or("that did not work").to_owned())
}

// ---------- files ----------
#[derive(Serialize, Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub name: String,
    pub dir: bool,
    pub link: bool,
    pub size: u64,
    pub time: u64,
}

fn sort(mut v: Vec<Entry>) -> Vec<Entry> {
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

fn list_own(p: &Path) -> std::io::Result<Vec<Entry>> {
    let mut out = vec![];
    for e in std::fs::read_dir(p)?.flatten() {
        let link = e.file_type().is_ok_and(|t| t.is_symlink());
        let m = std::fs::metadata(e.path()).or_else(|_| e.metadata());
        let Ok(m) = m else { continue };
        let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
        out.push(Entry { name: e.file_name().to_string_lossy().into_owned(), dir: m.is_dir(), link, size: m.len(), time });
    }
    Ok(sort(out))
}

/// `find -printf '%y\t%Y\t%s\t%T@\t%f\0'` → entries
pub(crate) fn parse_find(out: &[u8]) -> Vec<Entry> {
    let one = |r: &[u8]| {
        let s = String::from_utf8_lossy(r).into_owned();
        let mut f = s.splitn(5, '\t');
        let (y, target, size, time, name) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
        Some(Entry { name: name.into(), dir: target == "d", link: y == "l", size: size.parse().ok()?, time: (time.parse::<f64>().ok()? * 1000.0) as u64 })
    };
    sort(out.split(|b| *b == 0).filter_map(one).collect())
}

/// The real place of a path (links followed, `..` resolved). For a new file: its folder's real place plus the name.
pub(crate) fn real(p: &str) -> std::io::Result<PathBuf> {
    let p = Path::new(p);
    if !p.is_absolute() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a full path"));
    }
    match std::fs::canonicalize(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::fs::symlink_metadata(p).is_err() => {
            let (dir, name) = p.parent().zip(p.file_name()).ok_or(e)?;
            Ok(std::fs::canonicalize(dir)?.join(name))
        }
        r => r,
    }
}

/// Without a visit a phone sees your projects' folders and nothing else.
pub(crate) fn inside(p: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| p.starts_with(r))
}
fn project_roots() -> Vec<PathBuf> {
    crate::store::load_registry().map(|r| r.projects).unwrap_or_default().iter().filter_map(|p| std::fs::canonicalize(&p.root).ok()).collect()
}

/// `\\?\C:\x` (what Windows' own lookup gives) as people write it.
fn shown(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").filter(|r| r.as_bytes().get(1) == Some(&b':')).unwrap_or(&s).to_owned()
}

fn denied(e: &std::io::Error) -> bool {
    cfg!(unix) && e.kind() == std::io::ErrorKind::PermissionDenied
}

/// Where a request may go: the real path, plus the sudo password when a visit is open.
fn reach(app: &AppHandle, dev: &Device, path: &str) -> Result<(PathBuf, Option<Secret>), String> {
    let sudo = visiting(app, dev);
    match real(path) {
        Ok(p) if sudo.is_some() || inside(&p, &project_roots()) => Ok((p, sudo)),
        Ok(_) => Err(NEED.into()),
        // folders you can't even look into need root to be resolved
        Err(e) if denied(&e) && sudo.is_some() => Ok((PathBuf::from(path), sudo)),
        Err(e) if sudo.is_some() => Err(e.to_string()),
        Err(_) => Err(NEED.into()),
    }
}

fn digest(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn read_any(p: &Path, sudo: Option<&Secret>, max: u64) -> Result<(Vec<u8>, bool), String> {
    let own = || -> std::io::Result<Vec<u8>> {
        let f = std::fs::File::open(p)?;
        if !f.metadata()?.is_file() {
            return Err(std::io::Error::other("not a regular file"));
        }
        let mut b = vec![];
        f.take(max + 1).read_to_end(&mut b)?;
        Ok(b)
    };
    let (b, root) = match own() {
        Ok(b) => (b, false),
        Err(e) if denied(&e) && sudo.is_some() => {
            let n = (max + 1).to_string();
            (run_sudo(sudo.unwrap(), &["sh", "-c", r#"[ -f "$1" ] || { echo "not a regular file" >&2; exit 1; }; head -c "$2" -- "$1""#, "yeacrew", &p.to_string_lossy(), &n], &[])?, true)
        }
        Err(e) => return Err(e.to_string()),
    };
    if b.len() as u64 > max {
        return Err("This file is too big to open here.".into());
    }
    Ok((b, root))
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S%3f").to_string()
}
const CHANGED: &str = "The file changed since you opened it. Open it again first.";

/// Replace a file you own: refuse if it changed since it was opened, keep a copy, then swap the new one in whole.
/// `want` = the opened version's digest, "" = a new file.
pub(crate) fn write_own(p: &Path, text: &[u8], want: &str, backups: &Path) -> std::io::Result<()> {
    let other = |s: &str| std::io::Error::other(s.to_owned());
    let old = match std::fs::read(p) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if old.as_deref().map(digest).unwrap_or_default() != want {
        return Err(other(CHANGED));
    }
    let name = p.file_name().ok_or_else(|| other("no file name"))?.to_string_lossy().into_owned();
    let tmp = p.with_file_name(format!(".{name}.yeacrew-{}", stamp()));
    let write = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(text)?;
        f.sync_all()?;
        if let Some(b) = &old {
            std::fs::create_dir_all(backups)?;
            std::fs::write(backups.join(format!("{}-{name}", stamp())), b)?;
            std::fs::set_permissions(&tmp, std::fs::metadata(p)?.permissions())?;
        }
        drop(f);
        std::fs::rename(&tmp, p)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The same for system files, run by root: $1 file, $2 wanted digest, $3 time stamp, $4 length of the new text.
pub(crate) const WRITE_ROOT: &str = r#"set -eu
while IFS= read -r l; do [ "$l" = "--yeacrew--" ] && break; done
umask 077
f="$(readlink -f -- "$1")" # a link stays a link: the file it leads to is changed
t="$(dirname -- "$f")/.yeacrew-$3.tmp"
trap 'rm -f -- "$t"' EXIT
cat > "$t"
[ "$(wc -c < "$t")" -eq "$4" ] || { echo "the new text did not arrive whole" >&2; exit 1; }
if [ -e "$f" ]; then
  [ "$(sha256sum < "$f" | cut -d' ' -f1)" = "$2" ] || { echo "changed" >&2; exit 1; }
  mkdir -p -m 700 /var/backups/yeacrew
  cp -a -- "$f" "/var/backups/yeacrew/$3-$(basename -- "$f")"
  cp --attributes-only --preserve=all -- "$f" "$t"
else
  [ -z "$2" ] || { echo "changed" >&2; exit 1; }
  chmod 644 "$t"
fi
touch -- "$t" # attributes were copied, but the file did change now
sync -- "$t" 2>/dev/null || true
mv -f -- "$t" "$f"
"#;

fn write_any(p: &Path, sudo: Option<&Secret>, text: &str, want: &str) -> Result<bool, String> {
    let backups = remote::dir()?.join("backups");
    match write_own(p, text.as_bytes(), want, &backups) {
        Ok(()) => Ok(false),
        Err(e) if denied(&e) && sudo.is_some() => {
            let n = text.len().to_string();
            run_sudo(sudo.unwrap(), &["sh", "-c", WRITE_ROOT, "yeacrew", &p.to_string_lossy(), want, &stamp(), &n], text.as_bytes()).map_err(|e| if e == "changed" { CHANGED.into() } else { e })?;
            Ok(true)
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(windows)]
fn drives() -> Vec<String> {
    (b'A'..=b'Z').map(|c| format!("{}:\\", c as char)).filter(|d| Path::new(d).exists()).collect()
}
#[cfg(not(windows))]
fn drives() -> Vec<String> {
    vec!["/".into()]
}

// ---------- terminals ----------
/// How many bytes at the end of `text` could be the beginning of `q` (which is plain ASCII).
pub(crate) fn half(text: &str, q: &str) -> usize {
    (1..q.len().min(text.len() + 1)).rev().find(|&n| text.is_char_boundary(text.len() - n) && q.starts_with(&text[text.len() - n..])).unwrap_or(0)
}

fn open_term(app: &AppHandle, dev: &Device, sudo: &Secret, root: bool, cols: u16, rows: u16) -> Result<String, String> {
    let pair = native_pty_system().openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
    // sudo's question is made recognisable, so the password is typed only when sudo itself asks for it
    let ask: String = format!("[yeacrew:{}]", digest(&remote::random::<16>()).get(..24).unwrap_or("x"));
    let mut cmd = if root {
        let mut c = CommandBuilder::new("sudo");
        c.args(["-k", "-p", &ask, "-i"]);
        c
    } else if cfg!(windows) {
        CommandBuilder::new("powershell.exe")
    } else {
        let mut c = CommandBuilder::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()));
        c.arg("-l");
        c
    };
    if let Some(h) = dirs::home_dir() {
        cmd.cwd(h);
    }
    cmd.env("TERM", "xterm-256color");
    for k in crate::pty::SESSION_MARKERS {
        cmd.env_remove(k);
    }
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer: Writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| e.to_string())?));
    let id = uuid::Uuid::new_v4().simple().to_string();
    app.state::<Admin>().terms.lock().unwrap().insert(id.clone(), Term { device: dev.id.clone(), root, master: pair.master, writer: writer.clone(), child, tail: String::new() });
    log(&format!("{} opened a {}terminal", dev.name, if root { "root " } else { "" }));

    let (app, device, tid) = (app.clone(), dev.id.clone(), id.clone());
    let mut asked = root.then(|| (ask, sudo.clone()));
    std::thread::spawn(move || {
        let mut buf = [0u8; 16 * 1024];
        let mut held: Vec<u8> = vec![];
        loop {
            let n = match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            held.extend_from_slice(&buf[..n]);
            let ok = crate::pty::utf8_safe_len(&held);
            let mut text = String::from_utf8_lossy(&held[..ok]).into_owned();
            held.drain(..ok);
            if let Some((q, pw)) = &asked {
                if let Some(i) = text.find(q.as_str()) {
                    let mut line = Zeroizing::new(pw.as_bytes().to_vec());
                    line.push(b'\n');
                    let _ = type_in(&writer, &line);
                    text.replace_range(i..i + q.len(), "");
                    asked = None; // once: if sudo asks again, you see it and can answer yourself
                } else {
                    // the question may arrive in two pieces: keep back an end that could be its beginning
                    let keep = half(&text, q);
                    held.splice(0..0, text.split_off(text.len() - keep).into_bytes());
                }
            }
            if text.is_empty() {
                continue;
            }
            if let Some(t) = app.state::<Admin>().terms.lock().unwrap().get_mut(&tid) {
                t.tail.push_str(&text);
                if t.tail.len() > 200_000 {
                    let cut = (t.tail.len() - 150_000..).find(|&i| t.tail.is_char_boundary(i)).unwrap_or(0);
                    t.tail.drain(..cut);
                }
            }
            remote::push(&app, Some(&device), "term", json!({ "id": tid, "data": text }));
        }
        let over = app.state::<Admin>().terms.lock().unwrap().remove(&tid);
        drop(over); // after the list is free again
        remote::push(&app, Some(&device), "term-end", json!({ "id": tid }));
    });
    Ok(id)
}

/// On its own thread: closing a terminal can wait for the program in it, and nothing else should wait for that.
fn stop_term(mut t: Term, sudo: &Secret) -> std::thread::JoinHandle<()> {
    let sudo = sudo.clone();
    std::thread::spawn(move || {
        // a root shell can't be signalled by you, only by root
        if let (true, Some(pid)) = (t.root && cfg!(unix), t.child.process_id()) {
            let _ = run_sudo(&sudo, &["sh", "-c", r#"kill -HUP "$1"; sleep 2; kill -KILL "$1" 2>/dev/null || true"#, "yeacrew", &pid.to_string()], &[]);
            let _ = t.child.wait();
        } else {
            if cfg!(windows) {
                // a new Windows console first asks where the cursor is and cannot be closed until someone answers;
                // if the phone went away before it could, answer here
                let _ = type_in(&t.writer, b"\x1b[1;1R");
            }
            let _ = t.child.kill();
        }
    })
}

// ---------- what a phone may ask ----------
pub(crate) fn handle(app: &AppHandle, dev: &Device, method: &str, a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("");
    let a_ = app.state::<Admin>();
    match method {
        "admin.status" => {
            let mut v = view(app);
            v["me"] = dev.id.clone().into(); // so the phone knows whether an open visit is its own
            Ok(v)
        }
        "admin.open" => {
            let pw = Zeroizing::new(s("password").to_owned());
            open(app, dev, &pw)?;
            Ok(view(app))
        }
        // any paired phone may end a visit, not only the one that opened it
        "admin.end" => {
            end(app, &format!("ended on {}", dev.name));
            Ok(view(app))
        }
        "fs.places" => {
            let projects: Vec<Value> = crate::store::load_registry().map(|r| r.projects).unwrap_or_default().iter().map(|p| json!({ "name": p.name, "path": p.root })).collect();
            let more = if visiting(app, dev).is_some() { dirs::home_dir().map(|h| h.to_string_lossy().into_owned()).into_iter().chain(drives()).collect() } else { vec![] };
            Ok(json!({ "projects": projects, "system": more }))
        }
        "fs.list" => {
            let (p, sudo) = reach(app, dev, s("path"))?;
            let list = match list_own(&p) {
                Err(e) if denied(&e) && sudo.is_some() => {
                    let out = run_sudo(sudo.as_ref().unwrap(), &["find", &p.to_string_lossy(), "-mindepth", "1", "-maxdepth", "1", "-printf", r"%y\t%Y\t%s\t%T@\t%f\0"], &[])?;
                    parse_find(&out)
                }
                r => r.map_err(|e| e.to_string())?,
            };
            let up = p.parent().filter(|u| sudo.is_some() || inside(u, &project_roots())).map(shown);
            let more = list.len().saturating_sub(2000);
            Ok(json!({ "path": shown(&p), "up": up, "entries": list.into_iter().take(2000).collect::<Vec<_>>(), "more": more }))
        }
        "fs.read" => {
            let (p, sudo) = reach(app, dev, s("path"))?;
            let name = p.to_string_lossy().into_owned();
            if let Some(mt) = crate::chat::media_type(&name) {
                let (b, _) = read_any(&p, sudo.as_ref(), 5 * MAX_TEXT)?;
                return Ok(json!({ "path": shown(&p), "image": format!("data:{mt};base64,{}", B64.encode(b)) }));
            }
            let (b, root) = read_any(&p, sudo.as_ref(), MAX_TEXT)?;
            if root {
                log(&format!("{} read {}", dev.name, shown(&p)));
            }
            let hash = digest(&b);
            match String::from_utf8(b) {
                Ok(t) if !t.contains('\0') => Ok(json!({ "path": shown(&p), "text": t, "hash": hash, "root": root })),
                _ => Err("This is not a text file.".into()),
            }
        }
        "fs.write" => {
            let (p, sudo) = reach(app, dev, s("path"))?;
            let text = s("text");
            if text.len() as u64 > MAX_TEXT {
                return Err("This is too long to save from here.".into());
            }
            let root = write_any(&p, sudo.as_ref(), text, s("hash"))?;
            log(&format!("{} changed {}{}", dev.name, shown(&p), if root { " (as root)" } else { "" }));
            Ok(json!({ "hash": digest(text.as_bytes()) }))
        }
        "term.open" => {
            let sudo = visiting(app, dev).ok_or(NEED)?;
            let root = a["root"].as_bool().unwrap_or(false);
            if root && !cfg!(unix) {
                return Err("Windows has no root terminal.".into());
            }
            let dim = |k: &str, d: u64| a[k].as_u64().unwrap_or(d).clamp(10, 500) as u16;
            open_term(app, dev, &sudo, root, dim("cols", 60), dim("rows", 24)).map(|id| json!({ "id": id }))
        }
        "term.list" => {
            visiting(app, dev).ok_or(NEED)?;
            Ok(a_.terms.lock().unwrap().iter().filter(|(_, t)| t.device == dev.id).map(|(id, t)| json!({ "id": id, "root": t.root, "tail": t.tail })).collect())
        }
        "term.write" | "term.resize" | "term.close" => {
            let sudo = visiting(app, dev).ok_or(NEED)?;
            if method == "term.write" {
                let w = a_.terms.lock().unwrap().get(s("id")).filter(|t| t.device == dev.id).map(|t| t.writer.clone()).ok_or("That terminal has closed.")?;
                return type_in(&w, s("data").as_bytes()).map(|_| Value::Null).map_err(|e| e.to_string());
            }
            let mut terms = a_.terms.lock().unwrap();
            let t = terms.get_mut(s("id")).filter(|t| t.device == dev.id).ok_or("That terminal has closed.")?;
            match method {
                "term.resize" => {
                    let dim = |k: &str, d: u64| a[k].as_u64().unwrap_or(d).clamp(10, 500) as u16;
                    t.master.resize(PtySize { rows: dim("rows", 24), cols: dim("cols", 60), pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
                }
                _ => {
                    let t = terms.remove(s("id"));
                    drop(terms);
                    if let Some(t) = t {
                        stop_term(t, &sudo);
                    }
                }
            }
            Ok(Value::Null)
        }
        _ => Err("unknown request".into()),
    }
}

// ---------- settings, from the Yeacrew window ----------
#[tauri::command]
pub fn admin_status(app: AppHandle) -> Value {
    let mut v = view(&app);
    let text = remote::dir().ok().and_then(|d| std::fs::read_to_string(d.join("admin.log")).ok()).unwrap_or_default();
    v["log"] = text.lines().rev().take(30).collect::<Vec<_>>().into();
    v
}

pub(crate) fn password_ok(password: &str, sudo: &str) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(format!("Use at least {MIN_PASSWORD} characters. A few words in a row are easy to type on a phone."));
    }
    if !sudo.is_empty() && password == sudo {
        return Err("Choose something different from your sudo password.".into());
    }
    Ok(())
}

/// Set or change the admin password. On Linux your sudo password is checked first; on Windows, where there is none,
/// changing an existing password needs the old one.
#[tauri::command]
pub async fn admin_set(app: AppHandle, password: String, sudo: String, old: String) -> Result<(), String> {
    let (password, sudo, old) = (Zeroizing::new(password), Zeroizing::new(sudo), Zeroizing::new(old));
    password_ok(&password, &sudo)?;
    if cfg!(unix) {
        if sudo.is_empty() {
            return Err("Type your sudo password too: it is what the admin password unlocks.".into());
        }
        run_sudo(&sudo, &["true"], &[]).map_err(|e| if e == BAD_SUDO { "sudo did not accept that password.".into() } else { e })?;
    } else if let Some(v) = remote::load().vault {
        if unseal(&v, &old).is_none() {
            return Err("The current admin password is not right.".into());
        }
    }
    end(&app, "the password was changed");
    let vault = seal(&password, if cfg!(unix) { &sudo } else { "" })?;
    remote::update(|c| {
        c.vault = Some(vault);
        c.guard = Guard::default();
    })?;
    log("admin password set");
    announce(&app);
    Ok(())
}

#[tauri::command]
pub fn admin_clear(app: AppHandle) -> Result<(), String> {
    end(&app, "admin access switched off");
    remote::update(|c| {
        c.vault = None;
        c.guard = Guard::default();
    })?;
    log("admin access switched off");
    announce(&app);
    Ok(())
}

#[tauri::command]
pub fn admin_end(app: AppHandle) {
    end(&app, "ended on the computer");
}

#[tauri::command]
pub fn admin_unlock(app: AppHandle) -> Result<(), String> {
    remote::update(|c| c.guard = Guard::default())?;
    log("wrong-password lock lifted on the computer");
    announce(&app);
    Ok(())
}


#[cfg(test)]
#[path = "tests/admin_tests.rs"]
mod tests;
