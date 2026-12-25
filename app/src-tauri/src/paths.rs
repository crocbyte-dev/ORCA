//! Folder paths from "the other system". A project on a drive that both Linux and Windows open has two
//! names (`/media/me/DATA/app` and `E:\app`), and chats and roles remember the one they were made under.
//! `localize` turns such a path into this system's name for the same folder.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What a system writes about itself in the shared folder, so the other one can translate its paths.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Machine {
    pub os: String,
    /// where this system sees the shared folder
    pub hub: String,
    pub home: String,
    /// Windows only: drive letter -> volume label
    #[serde(default)]
    pub drives: BTreeMap<String, String>,
}

fn is_windows_path(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || b[2] == b'\\' || b[2] == b'/')
}

/// Written by the other kind of system?
pub(crate) fn is_foreign(p: &str) -> bool {
    if cfg!(windows) { p.starts_with('/') } else { is_windows_path(p) }
}

fn parts(p: &str) -> Vec<&str> {
    let win = is_windows_path(p);
    p.split(|c| c == '/' || (win && c == '\\')).filter(|s| !s.is_empty()).collect()
}

/// Components -> a path in the style asked for.
fn build(parts: &[&str], windows: bool) -> String {
    if windows {
        if parts.len() == 1 { format!("{}\\", parts[0]) } else { parts.join("\\") }
    } else {
        format!("/{}", parts.join("/"))
    }
}

/// `path` under `from` -> the same place under `to` (each in its own system's style).
fn swap(path: &str, from: &[&str], to: &[&str], to_windows: bool) -> Option<String> {
    let p = parts(path);
    let ci = is_windows_path(path);
    let same = |a: &str, b: &str| if ci { a.eq_ignore_ascii_case(b) } else { a == b };
    if from.is_empty() || p.len() < from.len() || !from.iter().zip(&p).all(|(a, b)| same(a, b)) {
        return None;
    }
    let mut out = to.to_vec();
    out.extend(&p[from.len()..]);
    Some(build(&out, to_windows))
}

/// Every name `path` could have here, best first. Pure, so both directions are testable on either system.
/// `mount` finds the local folder of a volume label.
pub(crate) fn candidates(path: &str, me: &Machine, others: &[Machine], mount: &dyn Fn(&str) -> Vec<String>) -> Vec<String> {
    let win = me.os == "windows";
    let mut out = vec![];
    // the shared folder is the same place on both: what is left after its common tail is the drive
    for o in others.iter().filter(|o| !o.hub.is_empty() && !me.hub.is_empty()) {
        let (mut a, mut b) = (parts(&o.hub), parts(&me.hub));
        while a.len() > 1 && b.len() > 1 && a.last() == b.last() {
            a.pop();
            b.pop();
        }
        out.extend(swap(path, &a, &b, win));
    }
    // drives by name: /media/<user>/<label>/… <-> <letter>:\…
    let p = parts(path);
    if win {
        let at = match p.as_slice() {
            ["media", _, _, ..] => Some(2),
            ["run", "media", _, _, ..] => Some(3),
            ["mnt", _, ..] | ["media", _] => Some(1),
            _ => None,
        };
        if let Some(i) = at {
            for m in mount(p[i]) {
                out.extend(swap(path, &p[..=i], &parts(&m), true));
            }
        }
    } else if let Some(letter) = p.first().map(|d| d.trim_end_matches(':').to_ascii_uppercase()) {
        for label in others.iter().filter_map(|o| o.drives.get(&letter)) {
            for m in mount(label) {
                out.extend(swap(path, &p[..1], &parts(&m), false));
            }
        }
    }
    for o in others.iter().filter(|o| !o.home.is_empty() && !me.home.is_empty()) {
        out.extend(swap(path, &parts(&o.home), &parts(&me.home), win));
    }
    out
}

#[cfg(windows)]
pub(crate) fn drives() -> BTreeMap<String, String> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    let mask = unsafe { GetLogicalDrives() };
    let mut out = BTreeMap::new();
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i) as char;
        let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
        // removable (2) and fixed (3) only: network and CD drives can hang
        if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3) {
            continue;
        }
        let mut name = [0u16; 261];
        let null = std::ptr::null_mut();
        let ok = unsafe { GetVolumeInformationW(root.as_ptr(), name.as_mut_ptr(), name.len() as u32, null, null, null, null as *mut u16, 0) };
        let len = name.iter().position(|c| *c == 0).unwrap_or(0);
        if ok != 0 && len > 0 {
            out.insert(letter.to_string(), String::from_utf16_lossy(&name[..len]));
        }
    }
    out
}

#[cfg(not(windows))]
pub(crate) fn drives() -> BTreeMap<String, String> {
    BTreeMap::new()
}

/// Local folders that a volume with this label is mounted at.
fn mounts(label: &str) -> Vec<String> {
    if cfg!(windows) {
        return drives().into_iter().filter(|(_, l)| l == label).map(|(d, _)| format!("{d}:\\")).collect();
    }
    let mut out = vec![];
    for base in ["/media", "/run/media"] {
        for user in std::fs::read_dir(base).into_iter().flatten().flatten() {
            out.push(user.path().join(label));
        }
    }
    out.push(Path::new("/mnt").join(label));
    out.push(Path::new("/media").join(label));
    out.into_iter().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()).collect()
}

pub(crate) fn this_machine(hub: Option<&Path>) -> Machine {
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    Machine {
        os: std::env::consts::OS.into(),
        hub: hub.map(|h| s(h.to_path_buf())).unwrap_or_default(),
        home: dirs::home_dir().map(s).unwrap_or_default(),
        drives: drives(),
    }
}

static SEEN: Mutex<Option<HashMap<String, (Instant, Option<String>)>>> = Mutex::new(None);

/// Forget cached answers (the shared folder changed).
pub(crate) fn forget() {
    *SEEN.lock().unwrap() = None;
}

/// This system's name for a folder the other system wrote down; None = it isn't reachable here.
/// Paths of this system come back unchanged.
pub(crate) fn localize(path: &str) -> Option<String> {
    if !is_foreign(path) {
        return Some(path.to_owned());
    }
    // asked for every chat on every refresh: remember the answer for a minute
    if let Some((at, hit)) = SEEN.lock().unwrap().get_or_insert_default().get(path) {
        if at.elapsed() < Duration::from_secs(60) {
            return hit.clone();
        }
    }
    let hub = crate::share::hub_dir();
    let me = this_machine(hub.as_deref());
    let others: Vec<Machine> = hub.map(|h| crate::share::machines(&h)).unwrap_or_default().into_values().filter(|m| m.os != me.os).collect();
    let hit = candidates(path, &me, &others, &mounts).into_iter().find(|c| Path::new(c).is_dir());
    SEEN.lock().unwrap().get_or_insert_default().insert(path.to_owned(), (Instant::now(), hit.clone()));
    hit
}

/// A folder saved inside a project's own `.sandbox`: the project may have been moved or be seen from the
/// other system, but its last folder name still marks where the project starts.
pub(crate) fn localize_in_project(path: &str, root: &str) -> String {
    if !is_foreign(path) {
        return path.to_owned();
    }
    if let Some(p) = localize(path) {
        return p;
    }
    let (p, r) = (parts(path), parts(root));
    if let Some(i) = r.last().and_then(|name| p.iter().rposition(|c| c == name)) {
        let c = build(&[&r[..], &p[i + 1..]].concat(), cfg!(windows));
        if Path::new(&c).is_dir() {
            return c;
        }
    }
    root.to_owned()
}

/// Where to start claude for a saved folder. A chat from the other system whose folder doesn't exist here
/// still opens, in the home folder; a missing folder of this system is an error as before.
pub(crate) fn launch_dir(cwd: &str) -> Result<String, String> {
    if Path::new(cwd).is_dir() {
        return Ok(cwd.to_owned());
    }
    if is_foreign(cwd) {
        if let Some(p) = localize(cwd).or_else(|| dirs::home_dir().map(|h| h.to_string_lossy().into_owned())) {
            return Ok(p);
        }
    }
    Err(format!("folder does not exist: {cwd}"))
}

/// The folder name Claude Code uses under `~/.claude/projects` for a working folder.
pub(crate) fn mangle(cwd: &str) -> String {
    cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

#[cfg(test)]
#[path = "tests/paths_tests.rs"]
mod tests;
