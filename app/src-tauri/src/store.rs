//! Projects and nodes on disk.
//!
//! - App registry: `~/.config/agentic-sandbox/projects.json` (which project roots exist)
//! - Per project:  `<root>/.sandbox/project.json` and `<root>/.sandbox/nodes/<id>/node.json`
//!
//! Linking a chat only records its id here; transcripts are never touched.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) root: String,
    /// opt-in: nodes with a budget are told about it and nudged to fit (see PLAN "Budget-aware nodes")
    #[serde(default)]
    pub(crate) budget_aware: bool,
    /// project colour on panels and in the sidebar, "#rrggbb"; None = default accent
    #[serde(default)]
    pub(crate) accent: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Registry {
    pub(crate) projects: Vec<ProjectMeta>,
}

/// One chat attached to a node. `cwd` is where `claude --resume` must run.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SessionRef {
    id: String,
    cwd: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub(crate) id: String,
    pub(crate) label: String,
    /// Oldest first; the last one is the active chat.
    sessions: Vec<SessionRef>,
    /// Folder new chats for this node start in.
    launch_cwd: String,
    #[serde(default)]
    model: Option<String>,
    created: u64,
    /// daily token budget; None = no limit
    #[serde(default)]
    budget: Option<Budget>,
    /// local day ("2026-11-21") on which the user chose to ignore the budget
    #[serde(default)]
    override_day: Option<String>,
    /// team size: 0/1 = one session; 2..=4 = that many sessions work as a team (see `members`)
    #[serde(default)]
    pub(crate) team: u32,
    /// the team's sessions, lead first (a subset of `sessions`)
    #[serde(default)]
    pub(crate) members: Vec<String>,
    /// model for the team lead only (None = same as `model`)
    #[serde(default)]
    lead_model: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    /// effective tokens per day (see the UI for how cache reads are weighted)
    daily_tokens: u64,
    /// "warn" = only show it, "block" = stop the node at 100%
    mode: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeView {
    #[serde(flatten)]
    node: Node,
    /// ROLE.md exists and isn't empty
    has_role: bool,
    /// this node's own subagents (passed to its chats with `claude --agents`)
    agents: Vec<AgentDef>,
}

/// One subagent definition, in the shape `claude --agents` takes (keyed by name there).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentDef {
    name: String,
    /// when the main chat should use it — Claude decides delegation from this
    description: String,
    prompt: String,
    /// None = all tools
    #[serde(default)]
    tools: Option<Vec<String>>,
    /// "inherit", "haiku", "sonnet", "opus", "fable" or a full model id
    #[serde(default = "inherit")]
    model: String,
}

fn inherit() -> String {
    "inherit".into()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    #[serde(flatten)]
    meta: ProjectMeta,
    nodes: Vec<NodeView>,
    /// Set when the project folder can't be read (e.g. drive not mounted).
    error: Option<String>,
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_REGISTRY: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn registry_path() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(p) = TEST_REGISTRY.with(|t| t.borrow().clone()) {
        return Ok(p);
    }
    Ok(dirs::config_dir().ok_or("no config dir")?.join("agentic-sandbox/projects.json"))
}

pub(crate) fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn load_registry() -> Result<Registry, String> {
    let p = registry_path()?;
    if !p.exists() {
        return Ok(Registry::default());
    }
    read_json(&p)
}

pub(crate) fn find_project(id: &str) -> Result<ProjectMeta, String> {
    load_registry()?
        .projects
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("unknown project {id}"))
}

/// (project id, role id) of a chat: the role it is linked to, else the project its folder is in.
pub(crate) fn place_of(session: Option<&str>, cwd: &str) -> (Option<String>, Option<String>) {
    let projects = load_registry().map(|r| r.projects).unwrap_or_default();
    if let Some(sid) = session {
        for p in &projects {
            if let Some(n) = load_nodes(&p.root).unwrap_or_default().iter().find(|n| n.sessions.iter().any(|s| s.id == sid)) {
                return (Some(p.id.clone()), Some(n.id.clone()));
            }
        }
    }
    // the deepest folder wins when one project is inside another
    let best = projects.iter().filter(|p| Path::new(cwd).starts_with(&p.root)).max_by_key(|p| p.root.len());
    (best.map(|p| p.id.clone()), None)
}

pub(crate) fn nodes_dir(root: &str) -> PathBuf {
    Path::new(root).join(".sandbox/nodes")
}

fn node_path(root: &str, node_id: &str) -> PathBuf {
    nodes_dir(root).join(node_id).join("node.json")
}

pub(crate) fn load_nodes(root: &str) -> Result<Vec<Node>, String> {
    let dir = nodes_dir(root);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut nodes = vec![];
    for e in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        let p = e.path().join("node.json");
        if p.exists() {
            let mut n = read_json::<Node>(&p)?;
            // folders saved on the other system (dual boot) -> their name here
            n.launch_cwd = crate::paths::localize_in_project(&n.launch_cwd, root);
            for s in &mut n.sessions {
                s.cwd = crate::paths::localize_in_project(&s.cwd, root);
            }
            nodes.push(n);
        }
    }
    nodes.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.id.cmp(&b.id)));
    Ok(nodes)
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').chars().take(32).collect::<String>();
    if out.is_empty() { "node".into() } else { out }
}

fn unique_node_id(root: &str, label: &str) -> String {
    let base = slug(label);
    let mut id = base.clone();
    let mut i = 2;
    while nodes_dir(root).join(&id).exists() {
        id = format!("{base}-{i}");
        i += 1;
    }
    id
}

fn create_node(root: &str, label: &str, launch_cwd: Option<String>) -> Result<Node, String> {
    // `created` orders the nodes, so it must be strictly increasing even when several
    // nodes are made within the same millisecond (otherwise their order depends on the
    // directory listing and can flip between refreshes).
    let newest = load_nodes(root).ok().and_then(|ns| ns.iter().map(|n| n.created).max());
    let created = newest.map_or(now_ms(), |m| now_ms().max(m + 1));
    let node = Node {
        id: unique_node_id(root, label),
        label: label.trim().to_owned(),
        sessions: vec![],
        launch_cwd: launch_cwd.unwrap_or_else(|| root.to_owned()),
        model: None,
        created,
        budget: None,
        override_day: None,
        team: 0,
        members: vec![],
        lead_model: None,
    };
    write_json(&node_path(root, &node.id), &node)?;
    Ok(node)
}

#[tauri::command]
pub fn list_projects() -> Result<Vec<ProjectView>, String> {
    Ok(load_registry()?
        .projects
        .into_iter()
        .map(|meta| match load_nodes(&meta.root) {
            Ok(nodes) => {
                let nodes = nodes
                    .into_iter()
                    .map(|node| {
                        let has_role = std::fs::read_to_string(role_path(&meta.root, &node.id))
                            .is_ok_and(|s| !s.trim().is_empty());
                        let agents = load_agents(&meta.root, &node.id);
                        NodeView { node, has_role, agents }
                    })
                    .collect();
                ProjectView { meta, nodes, error: None }
            }
            Err(e) => ProjectView { meta, nodes: vec![], error: Some(e) },
        })
        .collect())
}

#[tauri::command]
pub fn add_project(root: String, name: Option<String>) -> Result<ProjectMeta, String> {
    let trimmed = root.trim_end_matches(if cfg!(windows) { &['/', '\\'][..] } else { &['/'][..] });
    // "E:" alone is not the drive's top folder on Windows: keep "E:\"
    let root = if trimmed.ends_with(':') { root.clone() } else { trimmed.to_owned() };
    if !Path::new(&root).is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    let mut reg = load_registry()?;
    if let Some(p) = reg.projects.iter().find(|p| p.root == root) {
        return Ok(p.clone());
    }
    // Re-adding a folder that already has .sandbox keeps its id and name.
    let sandbox = Path::new(&root).join(".sandbox/project.json");
    let meta = match read_json::<ProjectMeta>(&sandbox) {
        Ok(mut m) => {
            m.root = root.clone();
            m
        }
        Err(_) => {
            let name = name
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| Path::new(&root).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or(root.clone()));
            let id = format!("{}-{}", slug(&name), &uuid::Uuid::new_v4().simple().to_string()[..6]);
            ProjectMeta { id, name, root: root.clone(), budget_aware: false, accent: None }
        }
    };
    write_json(&sandbox, &meta)?;
    reg.projects.push(meta.clone());
    write_json(&registry_path()?, &reg)?;
    Ok(meta)
}

/// Only forgets the project in the app; its `.sandbox/` folder stays on disk.
#[tauri::command]
pub fn remove_project(id: String) -> Result<(), String> {
    let mut reg = load_registry()?;
    reg.projects.retain(|p| p.id != id);
    write_json(&registry_path()?, &reg)
}

#[tauri::command]
pub fn add_node(project_id: String, label: String, launch_cwd: Option<String>) -> Result<Node, String> {
    let p = find_project(&project_id)?;
    create_node(&p.root, &label, launch_cwd)
}

#[tauri::command]
pub fn rename_node(project_id: String, node_id: String, label: String) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let path = node_path(&p.root, &node_id);
    let mut n: Node = read_json(&path)?;
    n.label = label.trim().to_owned();
    write_json(&path, &n)
}

/// Deletes only the node's sandbox data (and its links); the chats themselves stay in history.
#[tauri::command]
pub fn delete_node(project_id: String, node_id: String) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let dir = nodes_dir(&p.root).join(&node_id);
    if dir.join("node.json").exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    let mut g = load_graph(&p.root)?;
    g.positions.remove(&node_id);
    g.windows.remove(&node_id);
    g.links.retain(|l| l.from != node_id && l.to != node_id);
    write_json(&graph_path(&p.root), &g)
}

// ---------- graph (canvas positions + links) ----------

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Pos {
    x: f64,
    y: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Link {
    pub(crate) id: String,
    pub(crate) from: String,
    pub(crate) to: String,
    /// deliver new notes automatically once the receiving chat is open and idle
    #[serde(default)]
    pub(crate) auto: bool,
}

/// A role's panel on the Board: open window (with size) or collapsed bar.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Win {
    #[serde(default)]
    open: bool,
    w: f64,
    h: f64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Graph {
    #[serde(default)]
    positions: std::collections::BTreeMap<String, Pos>,
    #[serde(default)]
    pub(crate) links: Vec<Link>,
    /// Board windows per role (missing = collapsed bar, default size)
    #[serde(default)]
    windows: std::collections::BTreeMap<String, Win>,
}

fn graph_path(root: &str) -> PathBuf {
    Path::new(root).join(".sandbox/graph.json")
}

pub(crate) fn load_graph(root: &str) -> Result<Graph, String> {
    let p = graph_path(root);
    if !p.exists() {
        return Ok(Graph::default());
    }
    read_json(&p)
}

#[tauri::command]
pub fn get_graph(project_id: String) -> Result<Graph, String> {
    load_graph(&find_project(&project_id)?.root)
}

#[tauri::command]
pub fn save_graph(project_id: String, graph: Graph) -> Result<(), String> {
    let p = find_project(&project_id)?;
    write_json(&graph_path(&p.root), &graph)
}

// ---------- role prompt per node ----------

fn role_path(root: &str, node_id: &str) -> PathBuf {
    nodes_dir(root).join(node_id).join("ROLE.md")
}

#[tauri::command]
pub fn get_role(project_id: String, node_id: String) -> Result<String, String> {
    let p = find_project(&project_id)?;
    match std::fs::read_to_string(role_path(&p.root, &node_id)) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn set_role(project_id: String, node_id: String, text: String) -> Result<(), String> {
    let p = find_project(&project_id)?;
    if !nodes_dir(&p.root).join(&node_id).join("node.json").exists() {
        return Err(format!("unknown node {node_id}"));
    }
    let path = role_path(&p.root, &node_id);
    let tmp = path.with_extension("md.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Attach a chat to an existing node, or to a new node when `node_id` is None.
/// A chat belongs to at most one node: it is detached from any other node first.
/// Re-linking a chat already on this node moves it to the end (makes it active).
#[tauri::command]
pub fn link_session(
    project_id: String,
    node_id: Option<String>,
    new_label: Option<String>,
    session_id: String,
    cwd: String,
) -> Result<Node, String> {
    let reg = load_registry()?;
    for proj in &reg.projects {
        if let Ok(nodes) = load_nodes(&proj.root) {
            for mut n in nodes {
                let same = proj.id == project_id && Some(&n.id) == node_id.as_ref();
                if !same && n.sessions.iter().any(|s| s.id == session_id) {
                    n.sessions.retain(|s| s.id != session_id);
                    n.members.retain(|m| m != &session_id);
                    write_json(&node_path(&proj.root, &n.id), &n)?;
                }
            }
        }
    }
    let p = find_project(&project_id)?;
    let mut node = match node_id {
        Some(id) => read_json::<Node>(&node_path(&p.root, &id))?,
        None => create_node(&p.root, new_label.as_deref().unwrap_or("Node"), None)?,
    };
    node.sessions.retain(|s| s.id != session_id);
    node.sessions.push(SessionRef { id: session_id, cwd });
    write_json(&node_path(&p.root, &node.id), &node)?;
    Ok(node)
}

#[tauri::command]
pub fn unlink_session(project_id: String, node_id: String, session_id: String) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let path = node_path(&p.root, &node_id);
    let mut n: Node = read_json(&path)?;
    n.sessions.retain(|s| s.id != session_id);
    n.members.retain(|m| m != &session_id);
    write_json(&path, &n)
}

// ---------- teams ----------

pub(crate) const MAX_TEAM: u32 = 4;

/// How many sessions work in this role (1 = a single session, up to MAX_TEAM).
#[tauri::command]
pub fn set_team(project_id: String, node_id: String, size: u32) -> Result<(), String> {
    if !(1..=MAX_TEAM).contains(&size) {
        return Err(format!("team size must be 1 to {MAX_TEAM}"));
    }
    update_node(&project_id, &node_id, |n| {
        n.team = size;
        n.members.truncate(size as usize);
    })
}

/// The team's sessions, lead first. Each must already be one of the role's sessions.
#[tauri::command]
pub fn set_members(project_id: String, node_id: String, members: Vec<String>) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let path = node_path(&p.root, &node_id);
    let mut n: Node = read_json(&path)?;
    let mut out: Vec<String> = vec![];
    for m in members {
        if !n.sessions.iter().any(|s| s.id == m) {
            return Err(format!("{m} is not a session of {}", n.label));
        }
        if !out.contains(&m) {
            out.push(m);
        }
    }
    if out.len() > n.team.max(1) as usize {
        return Err(format!("{} has room for {} member(s)", n.label, n.team.max(1)));
    }
    n.members = out;
    write_json(&path, &n)
}

// ---------- budgets ----------

fn update_node(project_id: &str, node_id: &str, f: impl FnOnce(&mut Node)) -> Result<(), String> {
    let p = find_project(project_id)?;
    let path = node_path(&p.root, node_id);
    let mut n: Node = read_json(&path)?;
    f(&mut n);
    write_json(&path, &n)
}

#[tauri::command]
pub fn set_budget(project_id: String, node_id: String, budget: Option<Budget>) -> Result<(), String> {
    if let Some(b) = &budget {
        if b.daily_tokens == 0 {
            return Err("budget must be above 0 (or no limit)".into());
        }
        if b.mode != "warn" && b.mode != "block" {
            return Err(format!("unknown budget mode {}", b.mode));
        }
    }
    update_node(&project_id, &node_id, |n| n.budget = budget)
}

/// Let a blocked node run anyway for the given day (None clears it).
#[tauri::command]
pub fn set_budget_override(project_id: String, node_id: String, day: Option<String>) -> Result<(), String> {
    update_node(&project_id, &node_id, |n| n.override_day = day)
}

// ---------- per-node subagents + model ----------

fn agents_path(root: &str, node_id: &str) -> PathBuf {
    nodes_dir(root).join(node_id).join("agents.json")
}

fn load_agents(root: &str, node_id: &str) -> Vec<AgentDef> {
    read_json(&agents_path(root, node_id)).unwrap_or_default()
}

fn valid_model(m: &str) -> bool {
    matches!(m, "inherit" | "haiku" | "sonnet" | "opus" | "fable")
        || (m.starts_with("claude-") && m.len() < 60 && m.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'))
}

fn valid_agent_name(n: &str) -> bool {
    let b = n.as_bytes();
    (2..=40).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

#[tauri::command]
pub fn set_agents(project_id: String, node_id: String, agents: Vec<AgentDef>) -> Result<(), String> {
    let p = find_project(&project_id)?;
    if !node_path(&p.root, &node_id).exists() {
        return Err(format!("unknown node {node_id}"));
    }
    let mut seen = std::collections::HashSet::new();
    for a in &agents {
        if !valid_agent_name(&a.name) {
            return Err(format!("\"{}\": names use lowercase letters, digits and dashes (2-40, starting with a letter)", a.name));
        }
        if !seen.insert(a.name.clone()) {
            return Err(format!("two subagents are named \"{}\"", a.name));
        }
        if a.description.trim().is_empty() {
            return Err(format!("\"{}\" needs a description (Claude uses it to decide when to delegate)", a.name));
        }
        if a.prompt.trim().is_empty() {
            return Err(format!("\"{}\" needs a prompt", a.name));
        }
        if !valid_model(&a.model) {
            return Err(format!("\"{}\": unknown model {}", a.name, a.model));
        }
        if a.tools.as_ref().is_some_and(|t| t.is_empty()) {
            return Err(format!("\"{}\": pick at least one tool, or all tools", a.name));
        }
    }
    write_json(&agents_path(&p.root, &node_id), &agents)
}

/// Main model for this node's chats (None = Claude Code's default).
#[tauri::command]
pub fn set_node_model(project_id: String, node_id: String, model: Option<String>) -> Result<(), String> {
    if let Some(m) = &model {
        if m == "inherit" || !valid_model(m) {
            return Err(format!("unknown model {m}"));
        }
    }
    update_node(&project_id, &node_id, |n| n.model = model)
}

/// A team lead's own model (None = the role's model).
#[tauri::command]
pub fn set_lead_model(project_id: String, node_id: String, model: Option<String>) -> Result<(), String> {
    if let Some(m) = &model {
        if m == "inherit" || !valid_model(m) {
            return Err(format!("unknown model {m}"));
        }
    }
    update_node(&project_id, &node_id, |n| n.lead_model = model)
}

// ---------- project notes ----------

fn notes_path(root: &str) -> PathBuf {
    Path::new(root).join(".sandbox/NOTES.md")
}

#[tauri::command]
pub fn get_notes(project_id: String) -> Result<String, String> {
    let p = find_project(&project_id)?;
    match std::fs::read_to_string(notes_path(&p.root)) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn set_notes(project_id: String, text: String) -> Result<(), String> {
    let p = find_project(&project_id)?;
    let path = notes_path(&p.root);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("md.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

// ---------- archived chats (app-wide, next to the registry) ----------

fn archive_path() -> Result<PathBuf, String> {
    Ok(registry_path()?.with_file_name("archive.json"))
}

#[tauri::command]
pub fn get_archived() -> Result<Vec<String>, String> {
    let p = archive_path()?;
    if !p.exists() {
        return Ok(vec![]);
    }
    read_json(&p)
}

/// Archive (hide) or unarchive chats. Nothing is deleted.
#[tauri::command]
pub fn set_archived(session_ids: Vec<String>, archived: bool) -> Result<Vec<String>, String> {
    let mut list = get_archived()?;
    for id in session_ids {
        if !crate::chats::valid_id(&id) {
            return Err(format!("not a chat id: {id}"));
        }
        list.retain(|x| x != &id);
        if archived {
            list.push(id);
        }
    }
    write_json(&archive_path()?, &list)?;
    Ok(list)
}

// ---------- project settings ----------

/// Turn budget-aware nodes on/off for a project (kept in the registry and in .sandbox/project.json).
#[tauri::command]
pub fn set_budget_aware(project_id: String, on: bool) -> Result<(), String> {
    update_project(&project_id, |p| p.budget_aware = on)
}

// ---------- app settings (backend side: things Rust needs) ----------

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// full path to the `claude` program; None = find it automatically
    #[serde(default)]
    pub(crate) claude_path: Option<String>,
    /// folder both systems keep their chats in (see share.rs); None = off
    #[serde(default)]
    pub(crate) share_dir: Option<String>,
}

pub(crate) fn save_share_dir(dir: Option<String>) -> Result<(), String> {
    write_json(&settings_path()?, &Settings { share_dir: dir, ..load_settings() })
}

fn settings_path() -> Result<PathBuf, String> {
    Ok(registry_path()?.with_file_name("settings.json"))
}

pub(crate) fn load_settings() -> Settings {
    settings_path().ok().and_then(|p| read_json(&p).ok()).unwrap_or_default()
}

#[tauri::command]
pub fn get_settings() -> Settings {
    load_settings()
}

#[tauri::command]
pub fn set_settings(settings: Settings) -> Result<(), String> {
    if let Some(p) = settings.claude_path.as_deref() {
        let path = Path::new(p);
        if !path.is_absolute() || !path.is_file() {
            return Err(format!("not a program file: {p}"));
        }
    }
    let clean = Settings { claude_path: settings.claude_path.filter(|p| !p.trim().is_empty()), ..load_settings() };
    write_json(&settings_path()?, &clean)
}

// ---------- project name / colour ----------

fn update_project(project_id: &str, f: impl FnOnce(&mut ProjectMeta)) -> Result<(), String> {
    let mut reg = load_registry()?;
    let p = reg.projects.iter_mut().find(|p| p.id == project_id).ok_or_else(|| format!("unknown project {project_id}"))?;
    f(p);
    let meta = p.clone();
    write_json(&registry_path()?, &reg)?;
    write_json(&Path::new(&meta.root).join(".sandbox/project.json"), &meta)
}

#[tauri::command]
pub fn rename_project(project_id: String, name: String) -> Result<(), String> {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err("a project needs a name".into());
    }
    update_project(&project_id, |p| p.name = name)
}

/// Project colour "#rrggbb", or None for the default accent.
#[tauri::command]
pub fn set_project_accent(project_id: String, accent: Option<String>) -> Result<(), String> {
    if let Some(a) = &accent {
        let ok = a.len() == 7 && a.starts_with('#') && a[1..].chars().all(|c| c.is_ascii_hexdigit());
        if !ok {
            return Err(format!("not a colour: {a}"));
        }
    }
    update_project(&project_id, |p| p.accent = accent.map(|a| a.to_ascii_lowercase()))
}

#[cfg(test)]
#[path = "tests/store_tests.rs"]
mod tests;
