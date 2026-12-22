//! Team channel: the sessions of one role talk to each other through one append-only file.
//!
//! - `<root>/.sandbox/nodes/<id>/TEAM.md`        entries start with `## <time> · from <name>`
//! - `<root>/.sandbox/nodes/<id>/team-read.json` { sessionId: byte offset already delivered to that member }
//!
//! Who gets what (lead ↔ members) is decided in the UI; this side only stores text and offsets.
//! Node ids always come from the project's node list, never straight from input.

use crate::handoff::{file_for, floor_boundary, load_delivered, stamp};
use crate::store::{find_project, load_graph, load_nodes, nodes_dir, read_json, write_json, Node};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

type ReadMap = BTreeMap<String, u64>;

fn team_node(root: &str, node_id: &str) -> Result<Node, String> {
    load_nodes(root)?
        .into_iter()
        .find(|n| n.id == node_id)
        .ok_or_else(|| format!("unknown role {node_id}"))
}

fn channel(root: &str, node_id: &str) -> PathBuf {
    nodes_dir(root).join(node_id).join("TEAM.md")
}

fn read_path(root: &str, node_id: &str) -> PathBuf {
    nodes_dir(root).join(node_id).join("team-read.json")
}

fn load_read(root: &str, node_id: &str) -> ReadMap {
    read_json(&read_path(root, node_id)).unwrap_or_default()
}

fn size_of(p: &PathBuf) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn read_text(p: &PathBuf) -> Result<String, String> {
    match std::fs::read_to_string(p) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.to_string()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamState {
    node_id: String,
    path: String,
    size: u64,
    /// member session id → bytes already delivered to it
    read: ReadMap,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTeams {
    project_id: String,
    teams: Vec<TeamState>,
}

pub(crate) fn team_states(root: &str) -> Result<Vec<TeamState>, String> {
    Ok(load_nodes(root)?
        .into_iter()
        .filter(|n| n.team > 1)
        .map(|n| {
            let path = channel(root, &n.id);
            TeamState { size: size_of(&path), read: load_read(root, &n.id), path: path.to_string_lossy().into_owned(), node_id: n.id }
        })
        .collect())
}

/// Channel sizes and read offsets of every team role (polled; never reads the text).
#[tauri::command]
pub fn list_teams() -> Vec<ProjectTeams> {
    let Ok(reg) = crate::store::load_registry() else { return vec![] };
    reg.projects
        .into_iter()
        .filter_map(|p| team_states(&p.root).ok().map(|teams| ProjectTeams { project_id: p.id, teams }))
        .filter(|p| !p.teams.is_empty())
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamText {
    text: String,
    /// size the text was read at; pass back to `mark_team_read`
    size: u64,
    path: String,
    read: ReadMap,
}

#[tauri::command]
pub fn read_team(project_id: String, node_id: String) -> Result<TeamText, String> {
    let p = find_project(&project_id)?;
    let n = team_node(&p.root, &node_id)?;
    let path = channel(&p.root, &n.id);
    let text = read_text(&path)?;
    Ok(TeamText { size: text.len() as u64, read: load_read(&p.root, &n.id), path: path.to_string_lossy().into_owned(), text })
}

/// Absolute path of the channel (created empty if missing), for the members' prompts.
#[tauri::command]
pub fn team_path(project_id: String, node_id: String) -> Result<String, String> {
    let p = find_project(&project_id)?;
    let n = team_node(&p.root, &node_id)?;
    let path = channel(&p.root, &n.id);
    if !path.exists() {
        std::fs::write(&path, "").map_err(|e| e.to_string())?;
    }
    Ok(path.to_string_lossy().into_owned())
}

/// A member has been given the channel up to `upto` bytes (the `size` from `read_team`).
#[tauri::command]
pub fn mark_team_read(project_id: String, node_id: String, member: String, upto: u64) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let n = team_node(&p.root, &node_id)?;
    if !n.members.contains(&member) {
        return Err(format!("{member} is not on the {} team", n.label));
    }
    let size = size_of(&channel(&p.root, &n.id));
    let mut r = load_read(&p.root, &n.id);
    r.insert(member, upto.min(size));
    write_json(&read_path(&p.root, &n.id), &r)
}

/// Post to the channel from the app (you talking to the team).
#[tauri::command]
pub fn append_team(project_id: String, node_id: String, author: String, text: String) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("empty message".into());
    }
    let p = find_project(&project_id)?;
    let n = team_node(&p.root, &node_id)?;
    let path = channel(&p.root, &n.id);
    let gap = size_of(&path) > 0;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| e.to_string())?;
    let author = author.trim().replace('\n', " ");
    let entry = format!("{}## {} · from {}\n\n{}\n", if gap { "\n" } else { "" }, stamp(), author, text);
    f.write_all(entry.as_bytes()).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvLink {
    id: String,
    from: String,
    to: String,
    text: String,
    delivered: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvTeam {
    node_id: String,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    links: Vec<ConvLink>,
    teams: Vec<ConvTeam>,
}

/// Everything the project's sessions wrote to each other: every link's handoff file and every team channel.
#[tauri::command]
pub fn conversation(project_id: String) -> Result<Conversation, String> {
    let p = find_project(&project_id)?;
    let nodes = load_nodes(&p.root)?;
    let ids: Vec<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    let delivered = load_delivered(&p.root);
    let mut links = vec![];
    for l in load_graph(&p.root)?.links.iter().filter(|l| ids.contains(&l.from.as_str()) && ids.contains(&l.to.as_str())) {
        let text = read_text(&file_for(&p.root, l))?;
        let d = delivered.get(&l.id).copied().unwrap_or(0) as usize;
        let d = floor_boundary(&text, d) as u64;
        links.push(ConvLink { id: l.id.clone(), from: l.from.clone(), to: l.to.clone(), text, delivered: d });
    }
    let mut teams = vec![];
    for n in &nodes {
        let path = channel(&p.root, &n.id);
        if path.exists() {
            teams.push(ConvTeam { node_id: n.id.clone(), text: read_text(&path)? });
        }
    }
    Ok(Conversation { links, teams })
}

#[cfg(test)]
#[path = "tests/team_tests.rs"]
mod tests;
