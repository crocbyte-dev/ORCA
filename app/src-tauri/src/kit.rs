//! Skills & rules: what every Claude chat on this computer knows. The files stay where Claude Code keeps them
//! (`~/.claude/skills/<name>/`, `~/.claude/agents/<name>.md`, `~/.claude/CLAUDE.md`). Yeacrew only adds where a skill
//! is used (`kit.json` in its own settings folder):
//!
//! - everywhere: nothing to do, Claude Code finds it by itself
//! - off, or only in some projects / roles: `skillOverrides: { name: "off" }` in `~/.claude/settings.json`, and
//!   `--settings '{"skillOverrides":{"name":"on"}}'` for the chats that may use it
//!
//! Things from outside (a folder, a file, a GitHub link, a crew file) are first put in a waiting folder and shown;
//! only what the user picks is copied to Claude Code.

use crate::store::{read_json, write_json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_FILES: usize = 3000;
const MAX_BYTES: u64 = 60 << 20;
/// Downloaded by Claude Code from the claude.ai account: shown, never changed.
const SYNCED: &str = "synced";

// ---------- where things are ----------
pub(crate) struct Places {
    /// ~/.claude
    pub(crate) claude: PathBuf,
    /// Yeacrew's settings folder
    pub(crate) conf: PathBuf,
}

pub(crate) fn places() -> Result<Places, String> {
    Ok(Places {
        claude: crate::chats::claude_dir().ok_or("no home folder")?,
        conf: dirs::config_dir().ok_or("no config folder")?.join("agentic-sandbox"),
    })
}

impl Places {
    pub(crate) fn skills(&self) -> PathBuf {
        self.claude.join("skills")
    }
    pub(crate) fn agents(&self) -> PathBuf {
        self.claude.join("agents")
    }
    pub(crate) fn rules(&self) -> PathBuf {
        self.claude.join("CLAUDE.md")
    }
    pub(crate) fn state(&self) -> PathBuf {
        self.conf.join("kit.json")
    }
    fn settings(&self) -> PathBuf {
        self.claude.join("settings.json")
    }
}

/// Where a skill is used. No projects and no roles = everywhere.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Scope {
    pub(crate) on: bool,
    /// project ids (the same on both systems: they are in the project's folder)
    pub(crate) projects: Vec<String>,
    /// "<project id>/<role id>"
    pub(crate) roles: Vec<String>,
    /// "linux" | "windows": only there; None = on both
    pub(crate) system: Option<String>,
    /// link or file it came from
    pub(crate) from: Option<String>,
}

impl Default for Scope {
    fn default() -> Self {
        Scope { on: true, projects: vec![], roles: vec![], system: None, from: None }
    }
}

impl Scope {
    fn here(&self) -> bool {
        self.on && self.system.as_deref().is_none_or(|s| s == std::env::consts::OS)
    }
    fn limited(&self) -> bool {
        !self.projects.is_empty() || !self.roles.is_empty()
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub(crate) struct State {
    pub(crate) skills: BTreeMap<String, Scope>,
}

pub(crate) fn load_state(p: &Places) -> State {
    read_json(&p.state()).unwrap_or_default()
}

/// A name that is safe as a file name on Linux and on Windows.
pub(crate) fn valid_name(n: &str) -> bool {
    let stem = n.split('.').next().unwrap_or("").to_ascii_lowercase();
    let reserved = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.as_bytes()[3].is_ascii_digit());
    (1..=64).contains(&n.len()) && !n.starts_with(['.', '-']) && !n.ends_with('.') && n != SYNCED && !reserved && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn name_from(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(60);
    out.trim_end_matches('-').to_owned()
}

// ---------- reading a skill or agent file ----------
/// The lines between the two `---` at the top, as key -> text (lists and folded text joined), and the rest.
pub(crate) fn front(text: &str) -> (BTreeMap<String, String>, &str) {
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---").and_then(|r| r.split_once('\n')).filter(|(a, _)| a.trim().is_empty()).map(|(_, r)| r) else {
        return (BTreeMap::new(), text);
    };
    let mut head = BTreeMap::new();
    let (mut key, mut at) = (String::new(), 0);
    for line in rest.split_inclusive('\n') {
        at += line.len();
        let l = line.trim_end();
        if l == "---" {
            return (head, rest[at..].trim_start_matches(['\r', '\n']));
        }
        let top = !l.starts_with([' ', '\t', '-', '#']);
        if let Some((k, v)) = l.split_once(':').filter(|_| top) {
            key = k.trim().to_owned();
            let v = v.trim();
            let v = if matches!(v, ">" | "|" | ">-" | "|-" | ">+" | "|+") { "" } else { v };
            head.insert(key.clone(), unquote(v).to_owned());
        } else if !l.trim().is_empty() && !key.is_empty() && !l.starts_with('#') {
            let more = l.trim();
            let (sep, more) = match more.strip_prefix("- ") {
                Some(m) => (", ", m),
                None => (" ", more),
            };
            let cur = head.entry(key.clone()).or_default();
            if !cur.is_empty() {
                cur.push_str(sep);
            }
            cur.push_str(unquote(more));
        }
    }
    (BTreeMap::new(), text) // never closed: not a header
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    for q in ['"', '\''] {
        if s.len() >= 2 && s.starts_with(q) && s.ends_with(q) {
            return &s[1..s.len() - 1];
        }
    }
    s
}

/// Regular files under `dir`, relative, sorted. Links are not followed.
pub(crate) fn walk(dir: &Path) -> Vec<PathBuf> {
    let (mut out, mut stack) = (vec![], vec![dir.to_path_buf()]);
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = e.file_name();
            match e.file_type() {
                Ok(t) if t.is_dir() && name != ".git" && name != "node_modules" && name != "__pycache__" => stack.push(e.path()),
                Ok(t) if t.is_file() => out.extend(e.path().strip_prefix(dir).ok().map(Path::to_path_buf)),
                _ => {}
            }
            if out.len() > MAX_FILES {
                return out;
            }
        }
    }
    out.sort();
    out
}

fn slashes(p: &Path) -> String {
    p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn read_text(p: &Path) -> String {
    let mut b = vec![];
    if let Ok(f) = std::fs::File::open(p) {
        let _ = f.take(400_000).read_to_end(&mut b);
    }
    String::from_utf8_lossy(&b).into_owned()
}

fn is_program(p: &Path) -> bool {
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if matches!(ext.as_str(), "sh" | "bash" | "zsh" | "fish" | "py" | "js" | "mjs" | "cjs" | "ts" | "ps1" | "bat" | "cmd" | "exe" | "msi" | "rb" | "pl" | "php" | "lua" | "jar" | "so" | "dll" | "dylib" | "appimage" | "vbs") {
        return true;
    }
    let mut b = [0u8; 4];
    let n = std::fs::File::open(p).and_then(|mut f| f.read(&mut b)).unwrap_or(0);
    b[..n].starts_with(b"#!") || &b[..n] == b"\x7fELF" || b[..n].starts_with(b"MZ")
}

/// Commands a skill runs by itself while it is being read (`` !`command` `` and ```` ```! ```` blocks).
pub(crate) fn self_run(text: &str) -> Vec<String> {
    let mut out = vec![];
    for part in text.split("!`").skip(1) {
        if let Some((cmd, _)) = part.split_once('`') {
            if !cmd.trim().is_empty() && !cmd.contains('\n') {
                out.push(cmd.trim().to_owned());
            }
        }
    }
    for part in text.split("```!").skip(1) {
        if let Some((cmd, _)) = part.split_once("```") {
            out.push(cmd.trim().to_owned());
        }
    }
    out.truncate(20);
    out
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// "skill" | "agent"
    kind: &'static str,
    /// folder name / file name without .md
    name: String,
    title: String,
    description: String,
    /// the whole SKILL.md or agent file
    text: String,
    /// an agent's instructions (without the header)
    prompt: String,
    model: String,
    tools: String,
    /// files that are programs, relative
    programs: Vec<String>,
    /// commands that run by themselves
    runs: Vec<String>,
    /// tools it may use without asking
    allowed: String,
    hooks: bool,
    files: usize,
    bytes: u64,
    /// place inside the waiting folder (staged things only)
    rel: String,
    /// something with this name is already there (staged things only)
    exists: bool,
    /// a link to a folder somewhere else
    linked: bool,
    scope: Scope,
}

fn skill_item(dir: &Path, name: &str) -> Item {
    let text = read_text(&dir.join("SKILL.md"));
    let (h, _) = front(&text);
    let files = walk(dir);
    let mut runs = vec![];
    for f in files.iter().filter(|f| f.extension().is_some_and(|x| x == "md")) {
        runs.extend(self_run(&read_text(&dir.join(f))));
    }
    let get = |k: &str| h.get(k).cloned().unwrap_or_default();
    Item {
        kind: "skill",
        name: name.into(),
        title: h.get("name").filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| name.into()),
        description: get("description"),
        programs: files.iter().filter(|f| is_program(&dir.join(f))).map(|f| slashes(f)).collect(),
        runs,
        allowed: get("allowed-tools"),
        hooks: h.contains_key("hooks"),
        model: get("model"),
        files: files.len(),
        bytes: files.iter().filter_map(|f| dir.join(f).metadata().ok()).map(|m| m.len()).sum(),
        text,
        ..Default::default()
    }
}

/// None = not an agent file (Claude Code needs a name and a description).
fn agent_item(file: &Path) -> Option<Item> {
    let text = read_text(file);
    let (h, body) = front(&text);
    let title = h.get("name").filter(|n| !n.is_empty())?.clone();
    let description = h.get("description").filter(|n| !n.is_empty())?.clone();
    let get = |k: &str| h.get(k).cloned().unwrap_or_default();
    Some(Item {
        kind: "agent",
        name: file.file_stem()?.to_string_lossy().into_owned(),
        title,
        description,
        prompt: body.trim().to_owned(),
        model: get("model"),
        tools: get("tools"),
        allowed: if matches!(get("permissionMode").as_str(), "bypassPermissions" | "acceptEdits" | "dontAsk" | "auto") { get("permissionMode") } else { String::new() },
        hooks: h.contains_key("hooks") || h.contains_key("mcpServers"),
        files: 1,
        bytes: text.len() as u64,
        text,
        ..Default::default()
    })
}

fn installed_skills(p: &Places) -> Vec<(String, PathBuf, bool)> {
    let mut out = vec![];
    for e in std::fs::read_dir(p.skills()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name != SYNCED && !name.starts_with('.') && e.path().join("SKILL.md").is_file() {
            out.push((name, e.path(), e.file_type().is_ok_and(|t| t.is_symlink())));
        }
    }
    out.sort();
    out
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kit {
    skills: Vec<Item>,
    agents: Vec<Item>,
    /// from the claude.ai account
    synced: Vec<Item>,
    rules: String,
    folder: String,
    os: &'static str,
}

pub(crate) fn list_in(p: &Places) -> Kit {
    let state = load_state(p);
    let off: HashSet<String> = read_json::<Value>(&p.settings())
        .ok()
        .and_then(|v| v["skillOverrides"].as_object().map(|o| o.iter().filter(|(_, v)| *v == "off").map(|(k, _)| k.clone()).collect()))
        .unwrap_or_default();
    let skills = installed_skills(p)
        .into_iter()
        .map(|(name, dir, linked)| {
            let mut i = skill_item(&dir, &name);
            i.linked = linked;
            // switched off outside Yeacrew
            i.scope = state.skills.get(&name).cloned().unwrap_or(Scope { on: !off.contains(&name), ..Default::default() });
            i
        })
        .collect();
    let mut agents: Vec<Item> = walk(&p.agents()).into_iter().filter(|f| f.extension().is_some_and(|x| x == "md")).filter_map(|f| agent_item(&p.agents().join(&f)).map(|i| Item { rel: slashes(&f), ..i })).collect();
    agents.sort_by(|a, b| a.name.cmp(&b.name));
    let base = p.skills().join(SYNCED);
    let mut synced: Vec<Item> = walk(&base)
        .into_iter()
        .filter(|f| f.file_name().is_some_and(|n| n == "SKILL.md"))
        .filter_map(|f| f.parent().map(|d| Item { text: String::new(), ..skill_item(&base.join(d), &d.file_name().unwrap_or_default().to_string_lossy()) }))
        .collect();
    synced.sort_by(|a, b| a.title.cmp(&b.title));
    Kit { skills, agents, synced, rules: std::fs::read_to_string(p.rules()).unwrap_or_default(), folder: p.claude.to_string_lossy().into_owned(), os: std::env::consts::OS }
}

#[tauri::command]
pub async fn kit_list() -> Result<Kit, String> {
    let p = places()?;
    tauri::async_runtime::spawn_blocking(move || list_in(&p)).await.map_err(|e| e.to_string())
}

// ---------- rules ----------
pub(crate) fn write_text(path: &Path, text: &str) -> Result<(), String> {
    // a link stays a link: its target is written
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut tmp = path.clone().into_os_string();
    tmp.push(".yeacrew-tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))
}

fn rules_path(project: Option<String>) -> Result<PathBuf, String> {
    match project {
        Some(id) => Ok(Path::new(&crate::store::find_project(&id)?.root).join("CLAUDE.md")),
        None => Ok(places()?.rules()),
    }
}

/// The CLAUDE.md of a project, or the one for every chat.
#[tauri::command]
pub fn rules_get(project_id: Option<String>) -> Result<String, String> {
    match std::fs::read_to_string(rules_path(project_id)?) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        r => r.map_err(|e| e.to_string()),
    }
}

/// `was`: the text the user started from. If the file changed meanwhile (Claude or another program), nothing is written.
#[tauri::command]
pub fn rules_set(project_id: Option<String>, text: String, was: String) -> Result<(), String> {
    let now = rules_get(project_id.clone())?;
    if now != was {
        return Err("The rules were changed somewhere else meanwhile. Nothing was saved; open them again.".into());
    }
    write_text(&rules_path(project_id)?, &text)
}

// ---------- where a skill is used ----------
/// Write `skillOverrides` for the skills Yeacrew knows; every other setting stays as it is.
pub(crate) fn apply(p: &Places) -> Result<(), String> {
    let path = std::fs::canonicalize(p.settings()).unwrap_or_else(|_| p.settings());
    let mut v: Value = match std::fs::read_to_string(&path) {
        Ok(t) if !t.trim().is_empty() => serde_json::from_str(&t).map_err(|e| format!("Claude Code's settings file has an error, so nothing was changed ({}: {e})", path.display()))?,
        _ => json!({}),
    };
    let was = v.clone();
    let root = v.as_object_mut().ok_or("Claude Code's settings file is not what it should be")?;
    let mut over = root.get("skillOverrides").and_then(Value::as_object).cloned().unwrap_or_default();
    for (name, s) in &load_state(p).skills {
        if !s.here() || s.limited() {
            over.insert(name.clone(), "off".into());
        } else if over.get(name).is_some_and(|x| x == "off") {
            over.shift_remove(name);
        }
    }
    if over.is_empty() {
        root.shift_remove("skillOverrides");
    } else {
        root.insert("skillOverrides".into(), Value::Object(over));
    }
    if v == was { Ok(()) } else { write_json(&path, &v) }
}

pub(crate) fn scope_in(p: &Places, name: &str, scope: Option<Scope>) -> Result<(), String> {
    if !valid_name(name) {
        return Err(format!("{name}: this name can't be managed here"));
    }
    if scope.as_ref().and_then(|s| s.system.as_deref()).is_some_and(|s| s != "linux" && s != "windows" && s != "macos") {
        return Err("unknown system".into());
    }
    let mut st = load_state(p);
    let was = st.clone();
    match scope {
        Some(s) => st.skills.insert(name.to_owned(), s),
        None => {
            // forgotten: Claude Code's own setting must not stay behind
            st.skills.insert(name.to_owned(), Scope::default());
            write_json(&p.state(), &st)?;
            apply(p)?;
            st.skills.remove(name)
        }
    };
    write_json(&p.state(), &st)?;
    apply(p).inspect_err(|_| {
        let _ = write_json(&p.state(), &was);
    })
}

#[tauri::command]
pub fn kit_scope(name: String, scope: Scope) -> Result<(), String> {
    scope_in(&places()?, &name, Some(scope))
}

/// The limited skills this chat may use. `args`: how it is started (has its session id).
pub(crate) fn skills_for(state: &State, project: Option<&str>, role: Option<&str>) -> Vec<String> {
    let Some(pid) = project else { return vec![] };
    let role = role.map(|r| format!("{pid}/{r}"));
    state.skills.iter().filter(|(_, s)| s.here() && s.limited() && (s.projects.iter().any(|p| p == pid) || role.as_ref().is_some_and(|r| s.roles.contains(r)))).map(|(n, _)| n.clone()).collect()
}

fn session_of(args: &[String]) -> Option<&str> {
    args.windows(2).find(|w| w[0] == "--session-id" || w[0] == "--resume").map(|w| w[1].as_str())
}

/// `args` with the skills of this chat's role and project switched on, all `--settings` joined into one.
pub(crate) fn with_skills(args: Vec<String>, cwd: &str) -> Vec<String> {
    let on = places().map(|p| load_state(&p)).ok().filter(|s| s.skills.values().any(Scope::limited)).map(|s| {
        let (pid, role) = crate::store::place_of(session_of(&args), cwd);
        skills_for(&s, pid.as_deref(), role.as_deref())
    });
    let extra = on.filter(|o| !o.is_empty()).map(|o| json!({ "skillOverrides": o.into_iter().map(|n| (n, "on".into())).collect::<serde_json::Map<_, Value>>() }));
    join_settings(args, extra)
}

/// Claude Code takes one `--settings`: several become one.
pub(crate) fn join_settings(args: Vec<String>, extra: Option<Value>) -> Vec<String> {
    let mut all = serde_json::Map::new();
    let mut out = vec![];
    let mut it = args.into_iter().peekable();
    while let Some(a) = it.next() {
        if a == "--settings" {
            if let Some(Ok(Value::Object(o))) = it.peek().map(|v| serde_json::from_str::<Value>(v)) {
                all.extend(o);
                it.next();
                continue;
            }
        }
        out.push(a);
    }
    if let Some(Value::Object(o)) = extra {
        all.extend(o);
    }
    if !all.is_empty() {
        out.extend(["--settings".into(), Value::Object(all).to_string()]);
    }
    out
}

// ---------- removing ----------
#[tauri::command]
pub fn kit_delete(kind: String, name: String) -> Result<(), String> {
    let p = places()?;
    match kind.as_str() {
        "skill" if valid_name(&name) => {
            let path = p.skills().join(&name);
            if path.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?; // only the link; the folder it points to stays
            } else {
                crate::chats::to_trash(&path)?;
            }
            scope_in(&p, &name, None)
        }
        "agent" => {
            let rel = Path::new(&name);
            if rel.components().any(|c| !matches!(c, Component::Normal(_))) || rel.extension().is_none_or(|x| x != "md") {
                return Err("not an agent file".into());
            }
            crate::chats::to_trash(&p.agents().join(rel))
        }
        _ => Err("nothing to delete".into()),
    }
}

// ---------- from outside: look first ----------
#[derive(Serialize, Debug)]
pub struct Staged {
    id: String,
    source: String,
    items: Vec<Item>,
}

fn stage_root() -> Result<PathBuf, String> {
    Ok(dirs::cache_dir().ok_or("no cache folder")?.join("yeacrew/waiting"))
}

/// Copy a folder's regular files (links are left out).
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let files = walk(from);
    let size: u64 = files.iter().filter_map(|f| from.join(f).metadata().ok()).map(|m| m.len()).sum();
    if files.len() > MAX_FILES || size > MAX_BYTES {
        return Err("This folder is very big. Choose the folder of the skill itself.".into());
    }
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for f in files {
        let dest = to.join(&f);
        if let Some(d) = dest.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::copy(from.join(&f), &dest).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(())
}

/// Unpack only what is under `inside` ("" = all), without the archive's own top folder when `strip`.
pub(crate) fn unzip(data: Vec<u8>, to: &Path, strip: bool, inside: &str) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("can't open this archive: {e}"))?;
    let (mut n, mut left) = (0, MAX_BYTES);
    let want: Vec<&str> = inside.split('/').filter(|s| !s.is_empty()).collect();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() || f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            continue;
        }
        let Some(path) = f.enclosed_name() else { continue }; // "../" and absolute names
        let parts: Vec<String> = path.components().skip(strip as usize).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        if parts.is_empty() || parts.len() < want.len() || !want.iter().zip(&parts).all(|(a, b)| a == b) || parts.iter().any(|p| p == ".git" || p == "node_modules") {
            continue;
        }
        n += 1;
        if n > MAX_FILES {
            return Err("There are too many files in this. Use a link to the skill's own folder.".into());
        }
        let dest = parts.iter().fold(to.to_path_buf(), |d, p| d.join(p));
        std::fs::create_dir_all(dest.parent().unwrap_or(to)).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
        // counted while unpacking: the size written in the archive can lie
        let got = std::io::copy(&mut (&mut f).take(left + 1), &mut out).map_err(|e| e.to_string())?;
        if got > left {
            return Err("This is too big (over 60 MB unpacked).".into());
        }
        left -= got;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct Repo {
    pub(crate) owner: String,
    pub(crate) name: String,
    pub(crate) at: String,
    pub(crate) path: String,
}

/// github.com/owner/repo, …/tree/<branch>/<folder>, …/blob/<branch>/<file>, or just owner/repo
pub(crate) fn github(link: &str) -> Option<Repo> {
    let l = link.trim().trim_end_matches('/');
    let l = l.split(['?', '#']).next()?;
    let l = l.strip_prefix("https://").or_else(|| l.strip_prefix("http://")).unwrap_or(l);
    let l = l.strip_prefix("www.").unwrap_or(l);
    let had_host = l.starts_with("github.com/");
    let parts: Vec<&str> = l.strip_prefix("github.com/").unwrap_or(l).split('/').collect();
    let ok = |s: &str| !s.is_empty() && !s.starts_with('.') && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if parts.len() < 2 || (!had_host && parts.len() != 2) || !ok(parts[0]) || (!had_host && parts[0].contains('.')) {
        return None;
    }
    let name = parts[1].strip_suffix(".git").unwrap_or(parts[1]);
    if !ok(name) {
        return None;
    }
    let (at, path) = match parts.get(2) {
        None => ("HEAD".to_owned(), String::new()),
        Some(&("tree" | "blob")) if parts.len() > 3 && ok(parts[3]) => {
            let rest = &parts[4..];
            if rest.iter().any(|p| p.is_empty() || p.starts_with("..") || p.contains(['\\', '%'])) {
                return None;
            }
            // a link to SKILL.md means its folder
            let rest = if rest.last() == Some(&"SKILL.md") { &rest[..rest.len() - 1] } else { rest };
            (parts[3].to_owned(), rest.join("/"))
        }
        _ => return None,
    };
    Some(Repo { owner: parts[0].into(), name: name.into(), at, path })
}

fn download(r: &Repo) -> Result<Vec<u8>, String> {
    let url = format!("https://codeload.github.com/{}/{}/zip/{}", r.owner, r.name, r.at);
    let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(8)).timeout(std::time::Duration::from_secs(60)).user_agent("yeacrew").build();
    let res = agent.get(&url).call().map_err(|e| match e {
        ureq::Error::Status(404, _) => "GitHub has nothing public at this link.".to_owned(),
        ureq::Error::Status(c, _) => format!("GitHub answered with error {c}."),
        _ => "GitHub can't be reached. Is the computer online?".to_owned(),
    })?;
    let mut b = vec![];
    res.into_reader().take(MAX_BYTES + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
    if b.len() as u64 > MAX_BYTES { Err("This project is too big (over 60 MB). Ask its maker for the skill as a file.".into()) } else { Ok(b) }
}

/// Skills (folders with a SKILL.md) and agents (`agents/*.md`, or a single .md with a name and description).
pub(crate) fn find_items(dir: &Path, fallback: &str, p: &Places) -> Vec<Item> {
    let files = walk(dir);
    let mut out: Vec<Item> = vec![];
    let mut roots: Vec<PathBuf> = files.iter().filter(|f| f.file_name().is_some_and(|n| n == "SKILL.md")).filter_map(|f| f.parent().map(Path::to_path_buf)).collect();
    roots.sort_by_key(|r| r.components().count());
    let mut taken: Vec<PathBuf> = vec![];
    let mut names = HashSet::new();
    for r in roots {
        if taken.iter().any(|t| r.starts_with(t)) {
            continue; // an example inside another skill
        }
        let folder = r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| fallback.to_owned());
        let mut i = skill_item(&dir.join(&r), &folder);
        i.name = if valid_name(&folder) { folder } else { name_from(&i.title) };
        if !valid_name(&i.name) || !names.insert(i.name.clone()) {
            continue;
        }
        i.rel = slashes(&r);
        i.exists = p.skills().join(&i.name).exists();
        taken.push(r);
        out.push(i);
    }
    let md: Vec<&PathBuf> = files.iter().filter(|f| f.extension().is_some_and(|x| x == "md") && !taken.iter().any(|t| f.starts_with(t))).collect();
    for f in &md {
        let in_agents = f.parent().and_then(Path::file_name).is_some_and(|n| n == "agents");
        if !in_agents && md.len() != 1 {
            continue;
        }
        if let Some(mut i) = agent_item(&dir.join(f)) {
            if !valid_name(&i.name) {
                i.name = name_from(&i.title);
            }
            if valid_name(&i.name) && names.insert(format!("agent:{}", i.name)) {
                i.rel = slashes(f);
                i.exists = p.agents().join(format!("{}.md", i.name)).exists();
                out.push(i);
            }
        }
    }
    out
}

/// A file of a skill inside a crew file.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Packed {
    path: String,
    data: String,
}

pub(crate) fn unpack(skills: &BTreeMap<String, Vec<Packed>>, to: &Path) -> Result<(), String> {
    use base64::Engine;
    let (mut n, mut size) = (0, 0u64);
    for (name, files) in skills {
        if !valid_name(name) {
            return Err(format!("\"{name}\" is not a name for a skill"));
        }
        for f in files {
            let rel = Path::new(&f.path);
            if f.path.contains(['\\', ':']) || f.path.is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
                return Err(format!("the skill {name} has a file with a bad name"));
            }
            let data = base64::engine::general_purpose::STANDARD.decode(&f.data).map_err(|_| format!("the skill {name} is damaged"))?;
            n += 1;
            size += data.len() as u64;
            if n > MAX_FILES || size > MAX_BYTES {
                return Err("The skills in this file are too big.".into());
            }
            let dest = to.join(name).join(rel);
            std::fs::create_dir_all(dest.parent().unwrap_or(to)).map_err(|e| e.to_string())?;
            std::fs::write(dest, data).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn stage(fill: impl FnOnce(&Path) -> Result<(String, String), String>) -> Result<Staged, String> {
    let root = stage_root()?;
    let _ = std::fs::remove_dir_all(&root); // what was looked at before and not added
    let id = uuid::Uuid::new_v4().simple().to_string();
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (source, fallback) = fill(&dir)?;
    let items = find_items(&dir, &fallback, &places()?);
    if items.is_empty() {
        return Err("No skill or agent was found there. A skill is a folder with a file called SKILL.md.".into());
    }
    Ok(Staged { id, source, items })
}

/// Look at a folder, a file (.md, .zip, .skill) or a GitHub link. Nothing is added yet.
#[tauri::command]
pub async fn kit_look(source: String) -> Result<Staged, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(source.trim());
        stage(|dir| {
            let stem = name_from(&path.file_stem().unwrap_or_default().to_string_lossy());
            if path.is_absolute() && path.is_dir() {
                copy_tree(&path, dir)?;
            } else if path.is_absolute() && path.is_file() {
                let size = path.metadata().map(|m| m.len()).unwrap_or(0);
                if size > MAX_BYTES {
                    return Err("This file is too big.".into());
                }
                let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                match ext.as_str() {
                    "zip" | "skill" => unzip(std::fs::read(&path).map_err(|e| e.to_string())?, dir, false, "")?,
                    "md" => {
                        std::fs::copy(&path, dir.join(path.file_name().unwrap_or_default())).map_err(|e| e.to_string())?;
                    }
                    _ => return Err("Choose a folder, or a .md, .zip or .skill file.".into()),
                }
            } else {
                let r = github(&source).ok_or("This is not a GitHub link. It looks like https://github.com/name/project")?;
                unzip(download(&r)?, dir, true, &r.path)?;
                let place = if r.path.is_empty() { String::new() } else { format!("/tree/{}/{}", r.at, r.path) };
                let last = r.path.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(&r.name);
                return Ok((format!("https://github.com/{}/{}{place}", r.owner, r.name), name_from(last)));
            }
            Ok((path.to_string_lossy().into_owned(), stem))
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The skills inside a crew file, to look at.
#[tauri::command]
pub async fn kit_look_packed(skills: BTreeMap<String, Vec<Packed>>, source: String) -> Result<Staged, String> {
    tauri::async_runtime::spawn_blocking(move || stage(|dir| unpack(&skills, dir).map(|_| (source, "skill".into())))).await.map_err(|e| e.to_string())?
}

/// A skill's files, to put into a crew file.
#[tauri::command]
pub async fn kit_pack(name: String) -> Result<Vec<Packed>, String> {
    use base64::Engine;
    if !valid_name(&name) {
        return Err("not a skill".into());
    }
    let dir = places()?.skills().join(&name);
    let files = walk(&dir);
    let size: u64 = files.iter().filter_map(|f| dir.join(f).metadata().ok()).map(|m| m.len()).sum();
    if size > 8 << 20 {
        return Err(format!("The skill {name} is too big to put into a crew file."));
    }
    files.iter().map(|f| Ok(Packed { path: slashes(f), data: base64::engine::general_purpose::STANDARD.encode(std::fs::read(dir.join(f)).map_err(|e| e.to_string())?) })).collect()
}

/// Put one waiting thing in its place. The version that was there goes to the Trash.
pub(crate) fn add_in(p: &Places, waiting: &Path, item: &Item, source: &str, bin: impl Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    let from = if item.rel.is_empty() { waiting.to_path_buf() } else { waiting.join(&item.rel) };
    if item.kind == "agent" {
        let to = p.agents().join(format!("{}.md", item.name));
        if to.exists() {
            bin(&to)?;
        }
        return write_text(&to, &item.text);
    }
    let to = p.skills().join(&item.name);
    let half = p.skills().join(format!(".{}.yeacrew-tmp", item.name));
    let _ = std::fs::remove_dir_all(&half);
    copy_tree(&from, &half)?;
    if to.exists() {
        bin(&to)?;
    }
    std::fs::rename(&half, &to).map_err(|e| e.to_string())?;
    let mut s = load_state(p).skills.get(&item.name).cloned().unwrap_or_default();
    s.from = Some(source.to_owned());
    s.on = true;
    scope_in(p, &item.name, Some(s))
}

#[tauri::command]
pub async fn kit_add(id: String, source: String, rels: Vec<String>) -> Result<Vec<String>, String> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("nothing is waiting".into());
    }
    let dir = stage_root()?.join(&id);
    if !dir.is_dir() {
        return Err("This is no longer waiting. Look at it again.".into());
    }
    let p = places()?;
    let fallback = name_from(Path::new(&source).file_stem().unwrap_or_default().to_string_lossy().as_ref());
    let mut done = vec![];
    for i in find_items(&dir, &fallback, &p).iter().filter(|i| rels.contains(&i.rel)) {
        add_in(&p, &dir, i, &source, crate::chats::to_trash)?;
        done.push(i.name.clone());
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(done)
}

// ---------- plugins ----------
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    id: String,
    version: String,
    on: bool,
    skills: Vec<Item>,
    agents: Vec<Item>,
    commands: Vec<String>,
    /// runs programs at certain moments / connects a tool server / a language server
    hooks: bool,
    mcp: bool,
    lsp: bool,
}

pub(crate) fn plugin_from(v: &Value) -> Option<Plugin> {
    let id = v["id"].as_str()?.to_owned();
    if id.ends_with("@builtin") {
        return None; // part of Claude Code itself
    }
    let dir = PathBuf::from(v["installPath"].as_str().unwrap_or_default());
    let manifest: Value = read_json(&dir.join(".claude-plugin/plugin.json")).unwrap_or_default();
    let mds = |sub: &str| -> Vec<PathBuf> { walk(&dir.join(sub)).into_iter().filter(|f| f.extension().is_some_and(|x| x == "md")).map(|f| dir.join(sub).join(f)).collect() };
    let mut skills: Vec<Item> = std::fs::read_dir(dir.join("skills")).into_iter().flatten().flatten().filter(|e| e.path().join("SKILL.md").is_file()).map(|e| skill_item(&e.path(), &e.file_name().to_string_lossy())).collect();
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Some(Plugin {
        version: v["version"].as_str().unwrap_or_default().into(),
        on: v["enabled"].as_bool().unwrap_or(false),
        skills,
        agents: mds("agents").iter().filter_map(|f| agent_item(f)).collect(),
        commands: mds("commands").iter().filter_map(|f| f.file_stem().map(|s| s.to_string_lossy().into_owned())).collect(),
        hooks: dir.join("hooks/hooks.json").is_file() || !manifest["hooks"].is_null(),
        mcp: dir.join(".mcp.json").is_file() || !manifest["mcpServers"].is_null(),
        lsp: dir.join(".lsp.json").is_file() || !manifest["lspServers"].is_null() || id.contains("-lsp@"),
        id,
    })
}

#[tauri::command]
pub async fn kit_plugins() -> Vec<Plugin> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = crate::account::claude().args(["plugin", "list", "--json"]).stdin(std::process::Stdio::null()).output();
        let list: Vec<Value> = out.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
        list.iter().filter_map(plugin_from).collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub async fn kit_plugin_set(id: String, on: bool) -> Result<(), String> {
    if id.starts_with('-') || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.@".contains(&b)) {
        return Err("unknown plugin".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let o = crate::account::claude().args(["plugin", if on { "enable" } else { "disable" }, &id]).stdin(std::process::Stdio::null()).output().map_err(crate::pty::start_error)?;
        if o.status.success() { Ok(()) } else { Err(format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_owned()) }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
#[path = "tests/kit_tests.rs"]
mod tests;
