//! Reading what was said in a chat without starting claude: preview (last messages) and
//! full-text search across all transcripts. Read-only; transcripts are never modified here.

use memchr::memmem;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Msg {
    /// "user" | "assistant" | "tool"
    role: &'static str,
    text: String,
    ts: Option<String>,
}

/// Claude Code's own folder: ~/.claude, or where CLAUDE_CONFIG_DIR says (Claude Code follows it too).
pub(crate) fn claude_dir() -> Option<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => dirs::home_dir().map(|h| h.join(".claude")),
    }
}

pub(crate) fn projects_root() -> Option<PathBuf> {
    claude_dir().map(|c| c.join("projects"))
}

/// Session ids are UUIDs; anything else is refused so it can never become a path trick.
pub(crate) fn valid_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// `<root>/<any project folder>/<id>.jsonl`
pub(crate) fn find_transcript(root: &Path, id: &str) -> Option<PathBuf> {
    if !valid_id(id) {
        return None;
    }
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|d| d.path().join(format!("{id}.jsonl")))
        .find(|p| p.is_file())
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

/// One-line summary of a tool call, e.g. "Bash: cargo test" or "Edit: src/main.rs".
fn tool_summary(b: &serde_json::Value) -> String {
    let name = b.get("name").and_then(|n| n.as_str()).unwrap_or("tool");
    let input = b.get("input");
    let field = |k: &str| input.and_then(|i| i.get(k)).and_then(|v| v.as_str());
    let detail = field("command")
        .or_else(|| field("file_path"))
        .or_else(|| field("description"))
        .or_else(|| field("pattern"))
        .or_else(|| field("query"))
        .or_else(|| field("url"))
        .or_else(|| field("skill"))
        .unwrap_or("");
    let first = detail.lines().next().unwrap_or("");
    if first.is_empty() { name.to_owned() } else { format!("{name}: {}", cut(first, 120)) }
}

/// The readable messages in one transcript line (user prompts, Claude's text, tool calls).
/// Thinking, tool output, meta lines and subagent lines are skipped.
pub(crate) fn messages_of(v: &serde_json::Value) -> Vec<Msg> {
    let ts = v.get("timestamp").and_then(|t| t.as_str()).map(str::to_owned);
    let mut out = vec![];
    match v.get("type").and_then(|t| t.as_str()) {
        Some("user") => {
            if let Some(t) = crate::history::prompt_text(v) {
                out.push(Msg { role: "user", text: t, ts });
            }
        }
        Some("assistant") => {
            if v.get("isSidechain").and_then(|x| x.as_bool()) == Some(true) {
                return out;
            }
            let blocks = v.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_array());
            for b in blocks.into_iter().flatten() {
                match b.get("type").and_then(|t| t.as_str()) {
                    Some("text") => {
                        let t = b.get("text").and_then(|t| t.as_str()).unwrap_or("").trim();
                        if !t.is_empty() {
                            out.push(Msg { role: "assistant", text: t.to_owned(), ts: ts.clone() });
                        }
                    }
                    Some("tool_use") => out.push(Msg { role: "tool", text: tool_summary(b), ts: ts.clone() }),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    out
}

/// Last `limit` messages of a file, reading backwards in growing chunks so a 150 MB
/// transcript costs about as much as a small one.
pub(crate) fn preview_file(path: &Path, limit: usize, max_chars: usize) -> std::io::Result<Vec<Msg>> {
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    let mut chunk: u64 = 512 * 1024;
    loop {
        let start = size.saturating_sub(chunk);
        f.seek(SeekFrom::Start(start))?;
        let mut buf = Vec::with_capacity((size - start) as usize);
        f.by_ref().take(size - start).read_to_end(&mut buf)?;
        // a chunk that doesn't start at 0 begins mid-line: drop that partial line
        let body = if start == 0 {
            &buf[..]
        } else {
            match memchr::memchr(b'\n', &buf) {
                Some(i) => &buf[i + 1..],
                None => &[][..],
            }
        };
        let mut msgs = vec![];
        for line in body.split(|b| *b == b'\n') {
            if line.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(line) {
                msgs.extend(messages_of(&v));
            }
        }
        if msgs.len() >= limit || start == 0 {
            let skip = msgs.len().saturating_sub(limit);
            return Ok(msgs
                .into_iter()
                .skip(skip)
                .map(|m| Msg { text: cut(&m.text, max_chars), ..m })
                .collect());
        }
        chunk *= 4;
    }
}

#[tauri::command]
pub async fn chat_preview(session_id: String, limit: Option<usize>) -> Result<Vec<Msg>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = projects_root().ok_or("no home folder")?;
        let path = find_transcript(&root, &session_id).ok_or("chat not found (no messages yet?)")?;
        preview_file(&path, limit.unwrap_or(14).clamp(1, 200), 1500).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------- full-text search ----------

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    role: &'static str,
    ts: Option<String>,
    /// text around the match; `[start, end)` of the match inside it (in chars)
    snippet: String,
    at: [usize; 2],
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChatHits {
    session_id: String,
    /// number of messages that matched
    count: u32,
    hits: Vec<Hit>,
    mtime: u64,
}

fn snippet(text: &str, lower: &str, q: &str) -> Option<Hit> {
    let pos = lower.find(q)?; // byte index in `lower`; same as in `text` for ASCII-lowercased input
    let before: String = text[..pos].chars().rev().take(70).collect::<Vec<_>>().into_iter().rev().collect();
    let matched = &text[pos..pos + q.len()];
    let after: String = text[pos + q.len()..].chars().take(110).collect();
    let lead = if before.chars().count() == 70 { "…" } else { "" };
    let s = format!("{lead}{before}{matched}{after}").replace('\n', " ");
    let start = lead.chars().count() + before.chars().count();
    Some(Hit { role: "", ts: None, snippet: s, at: [start, start + matched.chars().count()] })
}

/// Case-insensitive (ASCII) search of user prompts and Claude's replies in every transcript.
pub(crate) fn search_in(root: &Path, query: &str, max_chats: usize) -> Vec<ChatHits> {
    let q = query.trim().to_ascii_lowercase();
    if q.chars().count() < 2 {
        return vec![];
    }
    let finder = memmem::Finder::new(q.as_bytes());
    let mut out = vec![];
    let mut lower = Vec::new();
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten() {
        for f in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let path = f.path();
            if path.extension().and_then(|x| x.to_str()) != Some("jsonl") {
                continue;
            }
            let Ok(file) = File::open(&path) else { continue };
            let mut r = BufReader::with_capacity(1 << 20, file);
            let mut line = Vec::new();
            let mut chat = ChatHits {
                session_id: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                count: 0,
                hits: vec![],
                mtime: f
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0),
            };
            while r.read_until(b'\n', &mut line).unwrap_or(0) > 0 {
                lower.clear();
                lower.extend_from_slice(&line);
                lower.make_ascii_lowercase();
                let cheap_hit = finder.find(&lower).is_some()
                    && (memmem::find(&line, br#""type":"user""#).is_some() || memmem::find(&line, br#""type":"assistant""#).is_some());
                if cheap_hit {
                    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&line) {
                        for m in messages_of(&v).into_iter().filter(|m| m.role != "tool") {
                            let low = m.text.to_ascii_lowercase();
                            if let Some(mut h) = snippet(&m.text, &low, &q) {
                                chat.count += 1;
                                if chat.hits.len() < 3 {
                                    h.role = m.role;
                                    h.ts = m.ts.clone();
                                    chat.hits.push(h);
                                }
                            }
                        }
                    }
                }
                line.clear();
            }
            if chat.count > 0 {
                out.push(chat);
            }
        }
    }
    out.sort_by(|a, b| b.count.cmp(&a.count).then(b.mtime.cmp(&a.mtime)));
    out.truncate(max_chats);
    out
}

#[tauri::command]
pub async fn search_chats(query: String) -> Result<Vec<ChatHits>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = projects_root().ok_or("no home folder")?;
        Ok(search_in(&root, &query, 60))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Used by tests and by future callers that already hold a map of known chats.
#[allow(dead_code)]
pub(crate) fn hits_by_session(hits: &[ChatHits]) -> HashMap<&str, u32> {
    hits.iter().map(|h| (h.session_id.as_str(), h.count)).collect()
}

// ---------- delete (to Trash) ----------

#[cfg(not(windows))]
/// The user's Trash (freedesktop spec): $XDG_DATA_HOME/Trash or ~/.local/share/Trash.
fn trash_root() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
        .map(|d| d.join("Trash"))
}

#[cfg(any(test, not(windows)))]
fn percent_encode_path(p: &Path) -> String {
    let mut out = String::new();
    for b in p.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(any(test, not(windows)))]
/// Move one file or folder into the Trash with a .trashinfo, so a file manager can restore it
/// to its original place. Returns where it went.
pub(crate) fn move_to_trash(path: &Path, trash: &Path) -> std::io::Result<PathBuf> {
    let files = trash.join("files");
    let info = trash.join("info");
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let abs = std::fs::canonicalize(path)?;
    let base = abs.file_name().unwrap_or_default().to_string_lossy().into_owned();
    // claim a free name by creating its .trashinfo first (create_new = no race with others)
    let mut n = 1;
    let (name, mut info_file) = loop {
        let name = if n == 1 { base.clone() } else { format!("{base}.{n}") };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(info.join(format!("{name}.trashinfo"))) {
            Ok(f) if !files.join(&name).exists() => break (name, f),
            Ok(_) => {
                let _ = std::fs::remove_file(info.join(format!("{name}.trashinfo")));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        n += 1;
    };
    let date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    use std::io::Write;
    write!(info_file, "[Trash Info]\nPath={}\nDeletionDate={date}\n", percent_encode_path(&abs))?;
    let dest = files.join(&name);
    let moved = std::fs::rename(&abs, &dest).or_else(|e| {
        if e.kind() != std::io::ErrorKind::CrossesDevices {
            return Err(e);
        }
        // another disk: a full copy first, and only then is the original removed
        copy_whole(&abs, &dest).inspect_err(|_| remove_whole(&dest).unwrap_or(()))
    });
    if let Err(e) = moved {
        let _ = std::fs::remove_file(info.join(format!("{name}.trashinfo")));
        return Err(e);
    }
    if abs.symlink_metadata().is_ok() {
        remove_whole(&abs)?; // if this stops halfway, everything is in the Trash already
    }
    Ok(dest)
}

#[cfg(any(test, not(windows)))]
fn remove_whole(path: &Path) -> std::io::Result<()> {
    if path.symlink_metadata()?.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }
}

#[cfg(any(test, not(windows)))]
/// A file or a folder with everything in it; links stay links.
fn copy_whole(from: &Path, to: &Path) -> std::io::Result<()> {
    let kind = from.symlink_metadata()?.file_type();
    if kind.is_dir() {
        std::fs::create_dir(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_whole(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    #[cfg(unix)]
    if kind.is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
    }
    if !kind.is_file() {
        return Err(std::io::Error::other("this is not a normal file"));
    }
    std::fs::copy(from, to)?;
    if let (Ok(m), Ok(f)) = (from.metadata().and_then(|m| m.modified()), std::fs::OpenOptions::new().append(true).open(to)) {
        let _ = f.set_modified(m);
    }
    Ok(())
}

/// Everything Claude Code keeps for one chat, under `claude_dir` (~/.claude).
pub(crate) fn chat_paths(claude_dir: &Path, id: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Some(t) = find_transcript(&claude_dir.join("projects"), id) {
        out.push(t.with_extension("")); // sidecar folder: subagents, tool results, titles
        out.push(t);
    }
    out.push(claude_dir.join("file-history").join(id));
    out.push(claude_dir.join("session-env").join(id));
    out.into_iter().filter(|p| p.exists()).collect()
}

#[cfg(any(test, not(windows)))]
pub(crate) fn delete_chat_in(claude_dir: &Path, trash: &Path, id: &str, running: bool) -> Result<usize, String> {
    delete_chat_with(claude_dir, id, running, |p| move_to_trash(p, trash).map(|_| ()).map_err(|e| e.to_string()))
}

fn delete_chat_with(claude_dir: &Path, id: &str, running: bool, bin: impl Fn(&Path) -> Result<(), String>) -> Result<usize, String> {
    if !valid_id(id) {
        return Err("not a chat id".into());
    }
    if running {
        return Err("this chat is running — close it first".into());
    }
    let paths = chat_paths(claude_dir, id);
    if paths.is_empty() {
        return Err("chat not found".into());
    }
    // transcript last: if anything fails midway, the chat itself still exists
    let (transcript, rest): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| p.extension().is_some_and(|x| x == "jsonl"));
    let mut n = 0;
    for p in rest.iter().chain(transcript.iter()) {
        bin(p).map_err(|e| format!("{}: {e}", p.display()))?;
        n += 1;
    }
    Ok(n)
}

/// Delete a chat from Claude Code by moving its files to the Trash (restorable).
#[tauri::command]
pub fn delete_chat(session_id: String) -> Result<usize, String> {
    let n = trash_chat(&session_id)?;
    crate::share::on_deleted(&session_id);
    Ok(n)
}

/// This system's files of a chat -> Trash / Recycle Bin.
pub(crate) fn trash_chat(id: &str) -> Result<usize, String> {
    let claude = claude_dir().ok_or("no home folder")?;
    let running = crate::live::list_live().iter().any(|l| l.session_id.as_deref() == Some(id));
    #[cfg(windows)]
    return delete_chat_with(&claude, id, running, |p| {
        // the Recycle Bin wants plain back-slash paths
        trash::delete(p.to_string_lossy().replace('/', "\\")).map_err(|e| e.to_string())
    });
    #[cfg(not(windows))]
    return delete_chat_in(&claude, &trash_root().ok_or("no Trash folder")?, id, running);
}

/// Any file or folder -> Trash / Recycle Bin. On another disk than the Trash it is refused, never deleted.
pub(crate) fn to_trash(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return trash::delete(path.to_string_lossy().replace('/', "\\")).map_err(|e| e.to_string());
    #[cfg(not(windows))]
    return move_to_trash(path, &trash_root().ok_or("no Trash folder")?).map(|_| ()).map_err(|e| format!("{}: {e}", path.display()));
}

/// Rename a chat the way Claude Code does: its title file beside the transcript (that one wins and is safe while
/// the session runs). A session that isn't running also gets the "custom-title" line, so `claude --resume` agrees.
pub(crate) fn rename_chat_in(root: &Path, id: &str, title: &str, running: bool) -> Result<(), String> {
    let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    if title.is_empty() {
        return Err("a chat needs a name".into());
    }
    let path = find_transcript(root, id).ok_or("this chat has no messages yet — send one first")?;
    let dir = path.with_extension("");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let side = dir.join("custom-title.json");
    // keep any other fields Claude Code stores there
    let mut v = std::fs::read_to_string(&side)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    v["customTitle"] = title.clone().into();
    let tmp = dir.join("custom-title.json.tmp");
    std::fs::write(&tmp, v.to_string()).and_then(|_| std::fs::rename(&tmp, &side)).map_err(|e| e.to_string())?;
    if !running && std::fs::read(&path).is_ok_and(|b| b.last() == Some(&b'\n')) {
        use std::io::Write;
        let line = serde_json::json!({ "type": "custom-title", "customTitle": title, "sessionId": id });
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).map_err(|e| e.to_string())?;
        f.write_all(format!("{line}\n").as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn rename_chat(session_id: String, title: String) -> Result<(), String> {
    let root = projects_root().ok_or("no home folder")?;
    let running = crate::live::list_live().iter().any(|l| l.session_id.as_deref() == Some(session_id.as_str()));
    rename_chat_in(&root, &session_id, &title, running)
}

#[cfg(test)]
#[path = "tests/chats_tests.rs"]
mod tests;
