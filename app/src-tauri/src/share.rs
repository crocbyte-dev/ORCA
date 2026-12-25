//! Same chats on both systems (dual boot): every chat is also kept in one folder that both can open.
//!
//! `<hub>/chats/<id>/transcript.jsonl` + `files/` (the chat's sidecar folder), `<hub>/machines.json`
//! (how each system names its drives), `<hub>/deleted/<id>` (never copied back), `<hub>/replaced/…`.
//!
//! Transcripts only ever grow, so the longer one wins when the shorter is its exact beginning, and only the
//! missing end is appended. If a chat was continued separately on both systems neither side is touched: it is
//! reported as a conflict and the user picks one. Bytes are copied as they are; `claude --resume <id>` does not
//! mind the other system's paths in them.

use crate::chats::valid_id;
use crate::paths::{self, Machine};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

const HUB_NAME: &str = "Yeacrew-chats";
static RUNNING: Mutex<()> = Mutex::new(());

pub(crate) fn hub_dir() -> Option<PathBuf> {
    crate::store::load_settings().share_dir.map(PathBuf::from)
}

pub(crate) fn machines(hub: &Path) -> BTreeMap<String, Machine> {
    crate::store::read_json(&hub.join("machines.json")).unwrap_or_default()
}

/// Tell the other system how this one names things (only written when it changed).
fn introduce(hub: &Path) -> Result<(), String> {
    let me = paths::this_machine(Some(hub));
    let mut all = machines(hub);
    let key = format!("{} {}", me.os, me.home);
    if all.get(&key) != Some(&me) {
        all.insert(key, me);
        crate::store::write_json(&hub.join("machines.json"), &all)?;
    }
    Ok(())
}

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// chats copied to the shared folder / from it
    sent: u32,
    received: u32,
    /// all chats in the shared folder
    shared: u32,
    /// continued separately on both systems: the user has to pick one
    conflicts: Vec<String>,
    errors: Vec<String>,
    /// skills, agents, rules and crews (kitsync.rs)
    kit: crate::kitsync::KitReport,
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Did {
    Nothing,
    Sent,
    Received,
    Conflict,
}

type Res<T> = std::io::Result<T>;

fn stat(p: &Path) -> Option<(u64, SystemTime)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Same size and time (2 s: file systems round differently).
fn same(a: (u64, SystemTime), b: (u64, SystemTime)) -> bool {
    let d = a.1.duration_since(b.1).unwrap_or_else(|e| e.duration());
    a.0 == b.0 && d.as_secs() < 2
}

fn set_time(p: &Path, t: SystemTime) {
    if let Ok(f) = OpenOptions::new().append(true).open(p) {
        let _ = f.set_modified(t);
    }
}

/// Length up to and including the last newline: a line still being written is left for next time.
fn whole_lines(p: &Path) -> Res<u64> {
    let mut f = File::open(p)?;
    let mut end = f.metadata()?.len();
    let mut buf = vec![0u8; 64 * 1024];
    while end > 0 {
        let start = end.saturating_sub(buf.len() as u64);
        let n = (end - start) as usize;
        f.seek(SeekFrom::Start(start))?;
        f.read_exact(&mut buf[..n])?;
        if let Some(i) = memchr::memrchr(b'\n', &buf[..n]) {
            return Ok(start + i as u64 + 1);
        }
        end = start;
    }
    Ok(0)
}

fn same_start(a: &Path, b: &Path, mut n: u64) -> Res<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    while n > 0 {
        let k = n.min(x.len() as u64) as usize;
        a.read_exact(&mut x[..k])?;
        b.read_exact(&mut y[..k])?;
        if x[..k] != y[..k] {
            return Ok(false);
        }
        n -= k as u64;
    }
    Ok(true)
}

/// Copy the first `len` bytes to a new file: it appears complete or not at all.
fn copy_new(from: &Path, to: &Path, len: u64, time: SystemTime) -> Res<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut name = to.file_name().unwrap_or_default().to_owned();
    name.push(".yeacrew-tmp");
    let tmp = to.with_file_name(name);
    let mut out = File::create(&tmp)?;
    let done = std::io::copy(&mut File::open(from)?.take(len), &mut out).and_then(|n| {
        if n != len {
            return Err(std::io::Error::other("the file changed while it was copied"));
        }
        out.set_modified(time)?;
        out.sync_all()
    });
    drop(out);
    let done = done.and_then(|_| std::fs::rename(&tmp, to));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// Append `from[have..len]` to `to`, which must be exactly `have` long. Undone if it fails midway.
fn append(from: &Path, to: &Path, have: u64, len: u64, time: SystemTime) -> Res<()> {
    let mut src = File::open(from)?;
    src.seek(SeekFrom::Start(have))?;
    let mut more = Vec::with_capacity((len - have) as usize);
    src.take(len - have).read_to_end(&mut more)?;
    let mut out = OpenOptions::new().append(true).open(to)?;
    if out.metadata()?.len() != have || more.len() as u64 != len - have {
        return Err(std::io::Error::other("the chat changed while it was copied"));
    }
    if let Err(e) = out.write_all(&more).and_then(|_| out.sync_all()) {
        if let Ok(f) = OpenOptions::new().write(true).open(to) {
            let _ = f.set_len(have);
        }
        return Err(e);
    }
    let _ = out.set_modified(time);
    Ok(())
}

/// Bring one append-only file up to date on both sides. `receive` = the local file may be written.
fn sync_log(local: &Path, hub: &Path, receive: bool) -> Res<Did> {
    match (stat(local), stat(hub)) {
        (None, None) => Ok(Did::Nothing),
        (Some(l), None) => {
            let n = whole_lines(local)?;
            if n == 0 {
                return Ok(Did::Nothing);
            }
            copy_new(local, hub, n, l.1).map(|_| Did::Sent)
        }
        (None, Some(_)) if !receive => Ok(Did::Nothing),
        (None, Some(h)) => {
            let n = whole_lines(hub)?;
            if n == 0 {
                return Ok(Did::Nothing);
            }
            copy_new(hub, local, n, h.1).map(|_| Did::Received)
        }
        (Some(l), Some(h)) if same(l, h) => Ok(Did::Nothing),
        (Some(l), Some(h)) => {
            let (nl, nh) = (whole_lines(local)?, whole_lines(hub)?);
            if !same_start(local, hub, nl.min(nh))? {
                return Ok(Did::Conflict);
            }
            if nl > nh {
                if h.0 != nh {
                    // an interrupted copy of ours left half a line
                    OpenOptions::new().write(true).open(hub)?.set_len(nh)?;
                }
                append(local, hub, nh, nl, l.1).map(|_| Did::Sent)
            } else if nh > nl {
                if !receive {
                    return Ok(Did::Nothing);
                }
                if l.0 != nl {
                    return Ok(Did::Conflict); // an unfinished local line: never cut the user's own file
                }
                append(hub, local, nl, nh, h.1).map(|_| Did::Received)
            } else {
                set_time(hub, l.1); // same text: next time size and time are enough
                Ok(Did::Nothing)
            }
        }
    }
}

/// Any other small file: the newer one wins.
fn sync_plain(local: &Path, hub: &Path, receive: bool) -> Res<()> {
    let (l, h) = (stat(local), stat(hub));
    match (l, h) {
        (Some(l), Some(h)) if same(l, h) => Ok(()),
        (Some(l), h) if h.is_none_or(|h| l.1 >= h.1) => copy_new(local, hub, l.0, l.1),
        (_, Some(h)) if receive => copy_new(hub, local, h.0, h.1),
        _ => Ok(()),
    }
}

/// Files under `dir`, relative. Never follows symlinks.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(t) if t.is_file() && e.path().extension().is_none_or(|x| x != "yeacrew-tmp" && x != "orca-tmp" && x != "tmp") => {
                    out.extend(e.path().strip_prefix(dir).ok().map(Path::to_path_buf));
                }
                _ => {}
            }
        }
    }
    out
}

fn sync_side(local: &Path, hub: &Path, receive: bool) -> Res<()> {
    let all: HashSet<PathBuf> = files_in(local).into_iter().chain(files_in(hub)).collect();
    for f in all {
        let (l, h) = (local.join(&f), hub.join(&f));
        if f.extension().is_some_and(|x| x == "jsonl") {
            sync_log(&l, &h, receive)?;
        } else {
            sync_plain(&l, &h, receive)?;
        }
    }
    Ok(())
}

fn first_cwd(transcript: &Path) -> Option<String> {
    let r = BufReader::new(File::open(transcript).ok()?);
    r.lines().take(200).map_while(Result::ok).find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(&l).ok()?;
        v.get("cwd")?.as_str().map(str::to_owned)
    })
}

/// Folder under `~/.claude/projects` for a chat that arrives from the other system.
fn folder_for(transcript: &Path) -> String {
    let home = || dirs::home_dir().map(|h| h.to_string_lossy().into_owned()).unwrap_or_default();
    let name = paths::mangle(&first_cwd(transcript).and_then(|c| paths::localize(&c)).unwrap_or_else(home));
    // Claude Code shortens very long names its own way; resuming by id works from any folder
    if name.len() > 200 { paths::mangle(&home()) } else { name }
}

/// `busy`: chats that are open here; they are sent but never written to. `receive` = false only sends.
fn sync_in(projects: &Path, hub: &Path, busy: &HashSet<String>, receive: bool) -> Report {
    let mut rep = Report::default();
    let chats = hub.join("chats");
    let mut local: BTreeMap<String, PathBuf> = BTreeMap::new();
    for d in std::fs::read_dir(projects).into_iter().flatten().flatten() {
        for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let p = f.path();
            if p.extension().is_some_and(|x| x == "jsonl") {
                let id = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                if valid_id(&id) {
                    local.entry(id).or_insert(p);
                }
            }
        }
    }
    let mut ids: HashSet<String> = local.keys().cloned().collect();
    for d in std::fs::read_dir(&chats).into_iter().flatten().flatten() {
        let id = d.file_name().to_string_lossy().into_owned();
        if valid_id(&id) {
            ids.insert(id);
        }
    }
    for id in ids {
        if hub.join("deleted").join(&id).exists() {
            continue;
        }
        let dir = chats.join(&id);
        let there = dir.join("transcript.jsonl");
        let here = local.get(&id).cloned().unwrap_or_else(|| projects.join(folder_for(&there)).join(format!("{id}.jsonl")));
        let recv = receive && !busy.contains(&id);
        let did = sync_log(&here, &there, recv).and_then(|d| {
            if d != Did::Conflict && here.exists() && there.exists() {
                sync_side(&here.with_extension(""), &dir.join("files"), recv)?;
            }
            Ok(d)
        });
        match did {
            Ok(Did::Sent) => rep.sent += 1,
            Ok(Did::Received) => rep.received += 1,
            Ok(Did::Conflict) => rep.conflicts.push(id.clone()),
            Ok(Did::Nothing) => {}
            Err(e) => rep.errors.push(format!("{id}: {e}")),
        }
        rep.shared += there.exists() as u32;
    }
    rep.conflicts.sort();
    rep
}

/// Move a chat's shared copy aside (`deleted` also stops it from ever being copied again).
fn set_aside(hub: &Path, id: &str, to: &str) -> Res<()> {
    let dir = hub.join(to);
    std::fs::create_dir_all(&dir)?;
    let from = hub.join("chats").join(id);
    let dest = if to == "deleted" { dir.join(id) } else { dir.join(format!("{id}-{}", crate::store::now_ms())) };
    if from.exists() && !dest.exists() {
        std::fs::rename(from, dest)
    } else if to == "deleted" {
        std::fs::create_dir_all(dest)
    } else {
        Ok(())
    }
}

/// Chats deleted while the shared drive was not connected.
fn pending_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("agentic-sandbox/share-deleted.json"))
}

/// Called after a chat was moved to the Trash here, so the next sync does not bring it back.
pub(crate) fn on_deleted(id: &str) {
    let (Some(hub), Some(pending)) = (hub_dir(), pending_path()) else { return };
    let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if hub.is_dir() && set_aside(&hub, id, "deleted").is_ok() {
        return;
    }
    let mut ids: Vec<String> = crate::store::read_json(&pending).unwrap_or_default();
    ids.push(id.to_owned());
    let _ = crate::store::write_json(&pending, &ids);
}

fn sync_now(open: Vec<String>, receive: bool) -> Result<Option<Report>, String> {
    let Some(hub) = hub_dir() else { return Ok(None) };
    let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if !hub.is_dir() {
        return Err(format!("The shared chats folder is not there: {} — is the drive connected?", hub.display()));
    }
    let projects = crate::chats::projects_root().ok_or("no home folder")?;
    introduce(&hub)?;
    if let Some(p) = pending_path().filter(|p| p.exists()) {
        for id in crate::store::read_json::<Vec<String>>(&p).unwrap_or_default().iter().filter(|i| valid_id(i)) {
            set_aside(&hub, id, "deleted").map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file(&p);
    }
    let mut busy: HashSet<String> = open.into_iter().collect();
    busy.extend(crate::live::list_live().into_iter().filter_map(|l| l.session_id));
    let mut rep = sync_in(&projects, &hub, &busy, receive);
    rep.kit = crate::kitsync::sync(&crate::kit::places()?, &hub, receive, &crate::chats::to_trash).unwrap_or_else(|e| crate::kitsync::KitReport { notes: vec![e], ..Default::default() });
    Ok(Some(rep))
}

/// On quitting: whatever was said last must be there for the other system.
pub(crate) fn send_all() {
    if let Err(e) = sync_now(vec![], false) {
        eprintln!("shared chats: {e}");
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareStatus {
    dir: Option<String>,
    connected: bool,
    /// "windows" / "linux" / …: systems that use this folder
    systems: Vec<String>,
}

#[tauri::command]
pub fn share_status() -> ShareStatus {
    let hub = hub_dir();
    ShareStatus {
        connected: hub.as_ref().is_some_and(|h| h.is_dir()),
        systems: hub.as_ref().map(|h| machines(h).into_values().map(|m| m.os).collect()).unwrap_or_default(),
        dir: hub.map(|h| h.to_string_lossy().into_owned()),
    }
}

/// The hub for a folder the user picked: the folder itself if it already is one, else `Yeacrew-chats` in it, so
/// picking the same drive on both systems ends up in the same place.
fn hub_in(picked: &Path) -> PathBuf {
    let is_hub = picked.join("machines.json").is_file() || picked.file_name().is_some_and(|n| n == HUB_NAME);
    if is_hub {
        return picked.to_path_buf();
    }
    // made when the app was still called ORCA: keep using it, or the two systems would end up in different folders
    let old = picked.join("ORCA-chats");
    if old.join("machines.json").is_file() { old } else { picked.join(HUB_NAME) }
}

/// Turn sharing on with a folder (None = off; nothing is deleted).
#[tauri::command]
pub fn share_set(dir: Option<String>) -> Result<ShareStatus, String> {
    let hub = match dir {
        Some(d) => {
            let picked = Path::new(&d);
            if !picked.is_absolute() || !picked.is_dir() {
                return Err(format!("not a folder: {d}"));
            }
            if crate::chats::claude_dir().is_some_and(|c| picked.starts_with(c)) {
                return Err("pick a folder outside Claude Code's own".into());
            }
            let hub = hub_in(picked);
            std::fs::create_dir_all(hub.join("chats")).map_err(|e| format!("{}: {e}", hub.display()))?;
            introduce(&hub)?;
            Some(hub.to_string_lossy().into_owned())
        }
        None => None,
    };
    crate::store::save_share_dir(hub)?;
    paths::forget();
    Ok(share_status())
}

/// Copy both ways. `open`: chats that have a tab running here. None when sharing is off.
#[tauri::command]
pub async fn share_sync(open: Vec<String>) -> Result<Option<Report>, String> {
    tauri::async_runtime::spawn_blocking(move || sync_now(open, true)).await.map_err(|e| e.to_string())?
}

/// Settle a conflict. "mine": this system's version becomes the shared one (the old one is kept in
/// `replaced`). "shared": this system's version goes to the Trash and the shared one takes its place.
#[tauri::command]
pub async fn share_resolve(session_id: String, keep: String, open: Vec<String>) -> Result<Option<Report>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !valid_id(&session_id) {
            return Err("not a chat id".to_string());
        }
        let hub = hub_dir().filter(|h| h.is_dir()).ok_or("the shared chats folder is not there")?;
        match keep.as_str() {
            "mine" => {
                let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
                set_aside(&hub, &session_id, "replaced").map_err(|e| e.to_string())?;
            }
            "shared" if open.contains(&session_id) => return Err("this chat is open — close its tab first".into()),
            "shared" if !hub.join("chats").join(&session_id).join("transcript.jsonl").is_file() => {
                return Err("the shared version is gone".into());
            }
            "shared" => {
                crate::chats::trash_chat(&session_id)?;
            }
            _ => return Err(format!("unknown choice {keep}")),
        }
        sync_now(open, true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
#[path = "tests/share_tests.rs"]
mod tests;
