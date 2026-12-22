//! Handoffs: notes that travel along a canvas link, e.g. Dev → Test.
//!
//! - One append-only markdown file per link: `<root>/.sandbox/handoffs/<from>__<to>.md`
//! - `<root>/.sandbox/handoffs/delivered.json` = { linkId: byte offset already delivered }
//!
//! Everything after the delivered offset is "unread". Delivering marks up to the size that was
//! read (not the size at marking time), so a note appended in between stays unread.
//! File paths are only ever built from node ids that exist in the project, never from raw input.

use crate::store::{find_project, load_graph, load_nodes, now_ms, read_json, write_json, Link};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

type Delivered = BTreeMap<String, u64>;

fn dir(root: &str) -> PathBuf {
    Path::new(root).join(".sandbox/handoffs")
}

pub(crate) fn file_for(root: &str, link: &Link) -> PathBuf {
    dir(root).join(format!("{}__{}.md", link.from, link.to))
}

fn delivered_path(root: &str) -> PathBuf {
    dir(root).join("delivered.json")
}

pub(crate) fn load_delivered(root: &str) -> Delivered {
    read_json(&delivered_path(root)).unwrap_or_default()
}

/// The link from the project's graph, only if both ends are real nodes.
fn find_link(root: &str, link_id: &str) -> Result<Link, String> {
    let link = load_graph(root)?
        .links
        .into_iter()
        .find(|l| l.id == link_id)
        .ok_or_else(|| format!("unknown link {link_id}"))?;
    let nodes = load_nodes(root)?;
    for end in [&link.from, &link.to] {
        if !nodes.iter().any(|n| &n.id == end) {
            return Err(format!("link {link_id} points to a missing node"));
        }
    }
    Ok(link)
}

/// Largest char boundary <= i (the offset may land mid-character if the file was edited by hand).
pub(crate) fn floor_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Number of notes in a chunk: one per `## ` heading line, at least 1 if there's any text.
pub(crate) fn count_notes(text: &str) -> u32 {
    // "## <time> · from <who>" starts a note; other "## " lines are headings inside a note
    // (files written before that convention: every "## " line counts)
    let is_from = |l: &&str| l.starts_with("## ") && l.contains("· from ");
    let from = text.lines().filter(is_from).count() as u32;
    let heads = if from > 0 { from } else { text.lines().filter(|l| l.starts_with("## ")).count() as u32 };
    if heads == 0 && !text.trim().is_empty() { 1 } else { heads }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkState {
    id: String,
    from: String,
    to: String,
    path: String,
    size: u64,
    delivered: u64,
    /// notes not yet delivered to the `to` node
    unread: u32,
    /// deliver automatically (auto-talk); comes from the graph link
    auto: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectHandoffs {
    project_id: String,
    links: Vec<LinkState>,
}

fn link_states(root: &str) -> Result<Vec<LinkState>, String> {
    let graph = load_graph(root)?;
    let node_ids: Vec<String> = load_nodes(root)?.into_iter().map(|n| n.id).collect();
    let delivered = load_delivered(root);
    let mut out = vec![];
    for link in graph.links.iter().filter(|l| node_ids.contains(&l.from) && node_ids.contains(&l.to)) {
        let path = file_for(root, link);
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let done = delivered.get(&link.id).copied().unwrap_or(0).min(size);
        let unread = if size > done {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            count_notes(&text[floor_boundary(&text, done as usize)..])
        } else {
            0
        };
        out.push(LinkState {
            id: link.id.clone(),
            from: link.from.clone(),
            to: link.to.clone(),
            path: path.to_string_lossy().into_owned(),
            size,
            delivered: done,
            unread,
            auto: link.auto,
        });
    }
    Ok(out)
}

/// Handoff state of every link in every project (polled by the UI; only stats files
/// unless there is unread text to count).
#[tauri::command]
pub fn list_handoffs() -> Vec<ProjectHandoffs> {
    let Ok(reg) = crate::store::load_registry() else { return vec![] };
    reg.projects
        .into_iter()
        .filter_map(|p| link_states(&p.root).ok().map(|links| ProjectHandoffs { project_id: p.id, links }))
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffText {
    /// already delivered part
    read: String,
    /// not yet delivered part
    unread: String,
    /// file size this text was read at; pass back to `mark_delivered`
    size: u64,
    path: String,
}

#[tauri::command]
pub fn read_handoff(project_id: String, link_id: String) -> Result<HandoffText, String> {
    let p = find_project(&project_id)?;
    let link = find_link(&p.root, &link_id)?;
    let path = file_for(&p.root, &link);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let done = load_delivered(&p.root).get(&link.id).copied().unwrap_or(0) as usize;
    let cut = floor_boundary(&text, done);
    Ok(HandoffText {
        read: text[..cut].to_owned(),
        unread: text[cut..].to_owned(),
        size: text.len() as u64,
        path: path.to_string_lossy().into_owned(),
    })
}

pub(crate) fn stamp() -> String {
    // local time isn't available without a date crate; UTC keeps it unambiguous
    stamp_at(now_ms() / 1000)
}

fn stamp_at(secs: u64) -> String {
    let (d, s) = (secs / 86_400, secs % 86_400);
    // civil-from-days (Howard Hinnant), for a dependency-free UTC date
    let z = d as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", s / 3600, (s % 3600) / 60)
}

/// Append a note written in the app (by the user) to a link's file.
#[tauri::command]
pub fn append_handoff(project_id: String, link_id: String, author: String, text: String) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("empty note".into());
    }
    let p = find_project(&project_id)?;
    let link = find_link(&p.root, &link_id)?;
    let path = file_for(&p.root, &link);
    std::fs::create_dir_all(dir(&p.root)).map_err(|e| e.to_string())?;
    let needs_gap = std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| e.to_string())?;
    let author = author.trim().replace('\n', " ");
    let note = format!("{}## {} · from {}\n\n{}\n", if needs_gap { "\n" } else { "" }, stamp(), author, text);
    f.write_all(note.as_bytes()).map_err(|e| e.to_string())
}

/// Mark a link's notes as delivered up to `upto` bytes (the `size` from `read_handoff`).
#[tauri::command]
pub fn mark_delivered(project_id: String, link_id: String, upto: u64) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let link = find_link(&p.root, &link_id)?;
    let size = std::fs::metadata(file_for(&p.root, &link)).map(|m| m.len()).unwrap_or(0);
    let mut d = load_delivered(&p.root);
    d.insert(link.id, upto.min(size));
    write_json(&delivered_path(&p.root), &d)
}

/// Absolute path of a link's file (created empty if missing), for prompts that ask Claude to write to it.
#[tauri::command]
pub fn handoff_path(project_id: String, link_id: String) -> Result<String, String> {
    let p = find_project(&project_id)?;
    let link = find_link(&p.root, &link_id)?;
    std::fs::create_dir_all(dir(&p.root)).map_err(|e| e.to_string())?;
    let path = file_for(&p.root, &link);
    if !path.exists() {
        std::fs::write(&path, "").map_err(|e| e.to_string())?;
    }
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
#[path = "tests/handoff_tests.rs"]
mod tests;
