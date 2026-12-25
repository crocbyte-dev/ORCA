//! Skills, agents, rules and crews, the same on both systems: `<hub>/kit/…` next to the shared chats.
//!
//! These files get edited and deleted, so three states are compared: here, in the shared folder, and at the last
//! sync (`kit-base.json`, one per system). Only one side changed: it is copied (a deletion too). Both changed: the
//! newer one is used, the other goes to `<hub>/replaced/kit`. What is replaced here goes to the Trash.

use crate::kit::{self, Places};
use crate::store::{read_json, write_json};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// What was the same on both sides last time: thing -> its hash.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Base {
    hub: String,
    items: BTreeMap<String, String>,
}

#[derive(Serialize, Default, Debug)]
pub struct KitReport {
    pub(crate) sent: u32,
    pub(crate) received: u32,
    pub(crate) notes: Vec<String>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Act {
    Nothing,
    Send,
    Receive,
    DeleteThere,
    DeleteHere,
    Both,
}

/// here / there / last time
pub(crate) fn decide(l: Option<&str>, h: Option<&str>, b: Option<&str>) -> Act {
    if l == h {
        return Act::Nothing;
    }
    match (l, h) {
        (Some(_), None) if b == l => Act::DeleteHere,
        (None, Some(_)) if b == h => Act::DeleteThere,
        (Some(_), None) => Act::Send,
        (None, Some(_)) => Act::Receive,
        _ if b == h => Act::Send,
        _ if b == l => Act::Receive,
        _ => Act::Both,
    }
}

type Print = Vec<(PathBuf, u64, Option<SystemTime>)>;
/// Hashes are kept while sizes and times stay the same (this runs every 20 seconds).
static SEEN: Mutex<Option<HashMap<PathBuf, (Print, String)>>> = Mutex::new(None);

fn files(p: &Path) -> Vec<PathBuf> {
    if p.is_file() {
        return vec![p.to_path_buf()];
    }
    kit::walk(p).into_iter().filter(|f| !f.to_string_lossy().contains(".yeacrew-tmp")).map(|f| p.join(f)).collect()
}

fn hash(p: &Path) -> Option<String> {
    let list = files(p);
    if list.is_empty() {
        return None;
    }
    let print: Print = list.iter().filter_map(|f| f.metadata().ok().map(|m| (f.clone(), m.len(), m.modified().ok()))).collect();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    if let Some((_, h)) = seen.get(p).filter(|(old, _)| *old == print) {
        return Some(h.clone());
    }
    let mut d = Sha256::new();
    for f in &list {
        let rel = f.strip_prefix(p).unwrap_or(Path::new(""));
        d.update(rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        let data = std::fs::read(f).ok()?;
        d.update([0]);
        d.update((data.len() as u64).to_le_bytes());
        d.update(&data);
    }
    let h: String = d.finalize().iter().map(|b| format!("{b:02x}")).collect();
    seen.insert(p.to_path_buf(), (print, h.clone()));
    Some(h)
}

fn newest(p: &Path) -> Option<SystemTime> {
    files(p).iter().filter_map(|f| f.metadata().ok()?.modified().ok()).max()
}

fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    let e = |e: std::io::Error| format!("{}: {e}", from.display());
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(e)?;
    }
    // a link (e.g. rules kept in a dotfiles folder) stays a link
    let to = std::fs::canonicalize(to).unwrap_or_else(|_| to.to_path_buf());
    let mut tmp = to.clone().into_os_string();
    tmp.push(".yeacrew-tmp");
    std::fs::copy(from, &tmp).map_err(e)?;
    if let (Ok(m), Ok(f)) = (from.metadata().and_then(|m| m.modified()), std::fs::OpenOptions::new().append(true).open(&tmp)) {
        let _ = f.set_modified(m);
    }
    std::fs::rename(&tmp, &to).map_err(e)
}

/// `from` takes the place of `to`; what was there goes through `bin` first.
fn put(from: &Path, to: &Path, bin: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    if from.is_file() {
        return copy_file(from, to);
    }
    let half = to.with_file_name(format!(".{}.yeacrew-tmp", to.file_name().unwrap_or_default().to_string_lossy()));
    let _ = std::fs::remove_dir_all(&half);
    for f in files(from) {
        copy_file(&f, &half.join(f.strip_prefix(from).unwrap_or(&f)))?;
    }
    if to.exists() {
        bin(to)?;
    }
    std::fs::rename(&half, to).map_err(|e| format!("{}: {e}", to.display()))
}

/// Everything there is, by key: "rules", "where", "skill/<name>", "agent/<file>", "crew/<file>".
fn list(rules: &Path, state: &Path, skills: &Path, agents: &Path, crews: &Path) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    for (k, p) in [("rules", rules), ("where", state)] {
        if p.is_file() {
            out.insert(k.to_owned(), p.to_path_buf());
        }
    }
    for e in std::fs::read_dir(skills).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        // a skill that is only a link belongs to whatever it links to
        if kit::valid_name(&n) && e.file_type().is_ok_and(|t| t.is_dir()) && e.path().join("SKILL.md").is_file() {
            out.insert(format!("skill/{n}"), e.path());
        }
    }
    for (k, dir, ext) in [("agent", agents, "md"), ("crew", crews, "json")] {
        for f in kit::walk(dir).into_iter().filter(|f| f.extension().is_some_and(|x| x == ext)) {
            let rel = f.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            out.insert(format!("{k}/{rel}"), dir.join(&f));
        }
    }
    out
}

struct Side {
    rules: PathBuf,
    state: PathBuf,
    skills: PathBuf,
    agents: PathBuf,
    crews: PathBuf,
}

impl Side {
    fn list(&self) -> BTreeMap<String, PathBuf> {
        list(&self.rules, &self.state, &self.skills, &self.agents, &self.crews)
    }
    fn path(&self, key: &str) -> PathBuf {
        match key.split_once('/') {
            Some(("skill", n)) => self.skills.join(n),
            Some(("agent", n)) => self.agents.join(n),
            Some((_, n)) => self.crews.join(n),
            None if key == "rules" => self.rules.clone(),
            None => self.state.clone(),
        }
    }
}

fn say(key: &str) -> String {
    match key.split_once('/') {
        Some((k, n)) => format!("The {k} \"{}\" was", n.trim_end_matches(".md").trim_end_matches(".json")),
        None => "The rules were".into(),
    }
}

pub(crate) fn sync(p: &Places, hub: &Path, receive: bool, bin: &dyn Fn(&Path) -> Result<(), String>) -> Result<KitReport, String> {
    let root = hub.join("kit");
    let here = Side { rules: p.rules(), state: p.state(), skills: p.skills(), agents: p.agents(), crews: p.conf.join("crews") };
    let there = Side { rules: root.join("CLAUDE.md"), state: root.join("kit.json"), skills: root.join("skills"), agents: root.join("agents"), crews: root.join("crews") };
    let base_path = p.conf.join("kit-base.json");
    let mut base: Base = read_json(&base_path).unwrap_or_default();
    let (l, h) = (here.list(), there.list());
    // another shared folder, one that was emptied, or a new home folder: nothing was "deleted", start fresh
    let gone = |m: &BTreeMap<String, PathBuf>| base.items.len() > 1 && !base.items.keys().any(|k| m.contains_key(k));
    if base.hub != hub.to_string_lossy() || !root.is_dir() || gone(&l) || gone(&h) {
        base = Base { hub: hub.to_string_lossy().into_owned(), items: BTreeMap::new() };
    }
    let mut rep = KitReport::default();
    let mut next = base.items.clone();
    let mut state_came = false;
    let keys: BTreeSet<String> = l.keys().chain(h.keys()).chain(base.items.keys()).cloned().collect();
    // where skills are used comes first: it says which skills belong only to the other system
    let keys = keys.iter().filter(|k| *k == "where").chain(keys.iter().filter(|k| *k != "where"));
    for key in keys {
        let (lp, hp) = (here.path(key), there.path(key));
        // symlinked skills were left out of the list: leave them alone here as well
        if !l.contains_key(key) && lp.symlink_metadata().is_ok() {
            continue;
        }
        let (lh, hh) = (l.contains_key(key).then(|| hash(&lp)).flatten(), h.contains_key(key).then(|| hash(&hp)).flatten());
        let mut act = decide(lh.as_deref(), hh.as_deref(), base.items.get(key).map(String::as_str));
        if act == Act::Receive && lh.is_none() {
            let other = key.strip_prefix("skill/").and_then(|n| kit::load_state(p).skills.get(n).and_then(|s| s.system.clone())).is_some_and(|s| s != std::env::consts::OS);
            if other {
                continue;
            }
        }
        let aside = |from: &Path| -> Result<(), String> {
            let to = hub.join("replaced/kit").join(format!("{}-{}", key.replace('/', "-"), crate::store::now_ms()));
            std::fs::create_dir_all(to.parent().unwrap_or(hub)).map_err(|e| e.to_string())?;
            std::fs::rename(from, &to).map_err(|e| e.to_string())
        };
        if act == Act::Both {
            if !receive {
                continue; // decided at the next start
            }
            let mine = newest(&lp) >= newest(&hp);
            if key != "where" {
                if !mine {
                    put(&lp, &hub.join("replaced/kit").join(format!("{}-{}", key.replace('/', "-"), crate::store::now_ms())), &|_| Ok(()))?;
                } else if hp.is_file() {
                    aside(&hp)?; // a folder is set aside by `put`
                }
                rep.notes.push(format!("{} changed on both systems. The newer version is used; the other is in the shared folder under replaced/kit.", say(key)));
            }
            act = if mine { Act::Send } else { Act::Receive };
        }
        let did = match act {
            Act::Send => put(&lp, &hp, &aside).map(|_| rep.sent += 1),
            Act::DeleteThere => aside(&hp).map(|_| rep.sent += 1),
            Act::Receive if receive => put(&hp, &lp, bin).map(|_| {
                rep.received += 1;
                state_came |= key == "where";
            }),
            Act::DeleteHere if receive => bin(&lp).map(|_| rep.received += 1),
            Act::Nothing => Ok(()),
            _ => continue,
        };
        match did {
            // both sides are now the same: that is what the next sync compares with
            Ok(()) => match if act == Act::Receive { hh } else if act == Act::DeleteHere { None } else { lh } {
                Some(x) => next.insert(key.clone(), x),
                None => next.remove(key),
            },
            Err(e) => {
                rep.notes.push(e);
                continue;
            }
        };
    }
    if next != base.items || !base_path.exists() {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        write_json(&base_path, &Base { hub: base.hub, items: next })?;
    }
    if state_came {
        kit::apply(p)?;
    }
    Ok(rep)
}

#[cfg(test)]
#[path = "tests/kitsync_tests.rs"]
mod tests;
