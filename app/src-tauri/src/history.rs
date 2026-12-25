//! Every Claude Code session on this machine, read from
//! `~/.claude/projects/<mangled-cwd>/<sessionId>.jsonl`.
//!
//! Transcripts can be 100+ MB, so each file is parsed once and then only the bytes
//! appended since the last scan are read. Transcripts are never written to.

use memchr::memmem;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    id: String,
    title: String,
    /// "custom" (user /rename), "ai" (auto title), "prompt" (first message) or "none"
    title_source: &'static str,
    cwd: Option<String>,
    first_ts: Option<String>,
    /// when the last real message was written, ms since epoch (opening a chat also changes its file, so not the file's time)
    last_at: u64,
    /// the chat that continues this one: a sent message was edited, and nothing was written here since
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced_by: Option<String>,
    size: u64,
    /// real user prompts (not tool results, not slash-command noise)
    prompts: u32,
    folder: String,
    /// tokens per local day for the last 7 days, own work and subagents separately
    usage: Vec<DayUsage>,
}

/// Token counts as Claude Code records them on each reply.
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Tokens {
    #[serde(default, rename(serialize = "input"))]
    input_tokens: u64,
    #[serde(default, rename(serialize = "cacheCreate"))]
    cache_creation_input_tokens: u64,
    #[serde(default, rename(serialize = "cacheRead"))]
    cache_read_input_tokens: u64,
    #[serde(default, rename(serialize = "output"))]
    output_tokens: u64,
}

impl Tokens {
    fn max(self, o: Tokens) -> Tokens {
        Tokens {
            input_tokens: self.input_tokens.max(o.input_tokens),
            cache_creation_input_tokens: self.cache_creation_input_tokens.max(o.cache_creation_input_tokens),
            cache_read_input_tokens: self.cache_read_input_tokens.max(o.cache_read_input_tokens),
            output_tokens: self.output_tokens.max(o.output_tokens),
        }
    }
    fn add(&mut self, o: Tokens) {
        self.input_tokens += o.input_tokens;
        self.cache_creation_input_tokens += o.cache_creation_input_tokens;
        self.cache_read_input_tokens += o.cache_read_input_tokens;
        self.output_tokens += o.output_tokens;
    }
    /// `self - o`, for replacing an earlier count of the same reply with a bigger one
    fn sub(&mut self, o: Tokens) {
        self.input_tokens -= o.input_tokens;
        self.cache_creation_input_tokens -= o.cache_creation_input_tokens;
        self.cache_read_input_tokens -= o.cache_read_input_tokens;
        self.output_tokens -= o.output_tokens;
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayUsage {
    day: String,
    /// true = spent by this chat's subagents
    sub: bool,
    /// subagent type (from `agent-*.meta.json`), e.g. "sbx-searcher"; None for the chat itself
    #[serde(skip_serializing_if = "Option::is_none")]
    agent: Option<String>,
    /// model of the last reply counted, e.g. "claude-haiku-5-5"
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(flatten)]
    tokens: Tokens,
}

/// Only the fields needed from an assistant line; the (large) content is skipped unparsed.
#[derive(Deserialize)]
struct AssistantLine {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    message: Option<AssistantMsg>,
}

#[derive(Deserialize)]
struct AssistantMsg {
    id: Option<String>,
    usage: Option<Tokens>,
    model: Option<String>,
}

/// Local calendar day of an RFC 3339 timestamp, e.g. "2026-11-21".
fn local_day(ts: &str) -> Option<String> {
    let t = chrono::DateTime::parse_from_rfc3339(ts).ok()?;
    Some(t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
}

fn today_minus(days: i64) -> String {
    (chrono::Local::now().date_naive() - chrono::Duration::days(days)).format("%Y-%m-%d").to_string()
}

#[derive(Default)]
struct Parsed {
    offset: u64,
    cwd: Option<String>,
    first_ts: Option<String>,
    custom_title: Option<String>,
    ai_title: Option<String>,
    first_prompt: Option<String>,
    prompts: u32,
    /// reply id -> (day, tokens) already counted; one reply is often written on several lines
    replies: HashMap<String, (String, Tokens)>,
    days: BTreeMap<String, Tokens>,
    model: Option<String>,
    /// time of the newest prompt or reply
    last_ts: Option<String>,
    /// (uuid, time) of every real prompt; a copy made by an edit keeps both
    asked: Vec<(String, String)>,
    /// the chats this one was copied from, oldest first
    parents: Vec<String>,
}

impl Parsed {
    fn seen_at(&mut self, ts: Option<&str>) {
        if let Some(ts) = ts.filter(|t| self.last_ts.as_deref().is_none_or(|l| *t > l)) {
            self.last_ts = Some(ts.to_owned());
        }
    }
}

#[derive(Default)]
pub struct Cache(Mutex<HashMap<PathBuf, Parsed>>);

fn str_field(v: &serde_json::Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(str::to_owned)
}

/// Text of a user message if it is a real prompt typed by the user.
pub(crate) fn prompt_text(v: &serde_json::Value) -> Option<String> {
    if v.get("isMeta").and_then(|x| x.as_bool()) == Some(true)
        || v.get("isCompactSummary").and_then(|x| x.as_bool()) == Some(true)
        || v.get("isSidechain").and_then(|x| x.as_bool()) == Some(true)
    {
        return None;
    }
    let content = v.get("message")?.get("content")?;
    let text = match content {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(blocks) => {
            if blocks.iter().any(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_result")) {
                return None;
            }
            blocks
                .iter()
                .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join(" ")
        }
        _ => return None,
    };
    let t = text.trim();
    // slash commands, command output, system reminders, interrupts
    if t.is_empty() || t.starts_with('<') || t.starts_with("[Request interrupted") {
        return None;
    }
    Some(t.to_owned())
}

/// Count one assistant reply's tokens, once per reply id (later lines may only raise the numbers).
fn record_usage(p: &mut Parsed, line: &[u8]) {
    let Ok(a) = serde_json::from_slice::<AssistantLine>(line) else { return };
    if a.kind.as_deref() != Some("assistant") {
        return;
    }
    let Some(msg) = a.message else { return };
    if msg.model.as_deref().is_none_or(|m| !m.starts_with('<')) {
        p.seen_at(a.timestamp.as_deref());
    }
    if let Some(m) = msg.model.as_deref().filter(|m| !m.starts_with('<')) {
        p.model = Some(m.to_owned()); // skip placeholders like "<synthetic>"
    }
    let Some(tokens) = msg.usage else { return };
    let Some(day) = a.timestamp.as_deref().and_then(local_day) else { return };
    let key = msg.id.unwrap_or_else(|| format!("@{}", p.offset));
    match p.replies.get(&key).cloned() {
        Some((old_day, old)) => {
            let new = old.max(tokens);
            if new == old {
                return;
            }
            if let Some(d) = p.days.get_mut(&old_day) {
                d.sub(old);
            }
            p.days.entry(old_day.clone()).or_default().add(new);
            p.replies.insert(key, (old_day, new));
        }
        None => {
            p.days.entry(day.clone()).or_default().add(tokens);
            p.replies.insert(key, (day, tokens));
        }
    }
}

fn parse_line(p: &mut Parsed, line: &[u8]) {
    let f = |needle: &str| memmem::find(line, needle.as_bytes()).is_some();
    let want_meta = p.cwd.is_none() || p.first_ts.is_none();
    // Inside JSON strings quotes are escaped, so a raw `"usage":{` is always a real key.
    if f(r#""usage":{"#) && f(r#""type":"assistant""#) {
        record_usage(p, line);
        if !want_meta {
            return;
        }
    }
    let is_title = line.starts_with(br#"{"type":"custom-title""#) || line.starts_with(br#"{"type":"ai-title""#);
    if line.starts_with(br#"{"type":"derived-from""#) {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(line) {
            p.parents = v["sessions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|s| s["via"] == "fork")
                .filter_map(|s| str_field(s, "id"))
                .collect();
        }
        return;
    }
    let maybe_user = f(r#""type":"user""#);
    if !(is_title || maybe_user || (want_meta && (f(r#""cwd":""#) || f(r#""timestamp":""#)))) {
        return;
    }
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(line) else { return };
    if p.cwd.is_none() {
        p.cwd = str_field(&v, "cwd");
    }
    if p.first_ts.is_none() {
        p.first_ts = str_field(&v, "timestamp");
    }
    match v.get("type").and_then(|t| t.as_str()) {
        Some("custom-title") => p.custom_title = str_field(&v, "customTitle").or(p.custom_title.take()),
        Some("ai-title") => p.ai_title = str_field(&v, "aiTitle").or(p.ai_title.take()),
        Some("user") => {
            if let Some(t) = prompt_text(&v) {
                p.prompts += 1;
                let ts = str_field(&v, "timestamp");
                p.seen_at(ts.as_deref());
                if let (Some(id), Some(ts)) = (str_field(&v, "uuid"), ts) {
                    p.asked.push((id, ts));
                }
                if p.first_prompt.is_none() {
                    p.first_prompt = Some(t.chars().take(120).collect());
                }
            }
        }
        _ => {}
    }
}

/// Read complete lines from `p.offset` to EOF; a half-written last line is left for next time.
fn advance(p: &mut Parsed, path: &Path) -> std::io::Result<()> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(p.offset))?;
    let mut r = BufReader::with_capacity(1 << 20, file);
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = r.read_until(b'\n', &mut line)?;
        if n == 0 || line.last() != Some(&b'\n') {
            break;
        }
        parse_line(p, &line);
        p.offset += n as u64;
    }
    Ok(())
}

fn sidecar_title(path: &Path) -> Option<String> {
    let dir = path.with_extension("");
    let text = std::fs::read_to_string(dir.join("custom-title.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    str_field(&v, "customTitle").filter(|s| !s.trim().is_empty())
}

fn scan(cache: &Cache) -> Vec<SessionInfo> {
    match crate::chats::claude_dir() {
        Some(c) => scan_root(cache, &c.join("projects")),
        None => vec![],
    }
}

fn is_jsonl(p: &Path) -> bool {
    p.extension().and_then(|x| x.to_str()) == Some("jsonl")
}

/// Bring a file's parse state up to date (only new bytes are read). Returns (size, mtime ms).
fn refresh(map: &mut HashMap<PathBuf, Parsed>, path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let size = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let p = map.entry(path.to_path_buf()).or_default();
    if size < p.offset {
        *p = Parsed::default(); // file was rewritten
    }
    if size > p.offset {
        let _ = advance(p, path);
    }
    Some((size, mtime))
}

fn recent_days(p: &Parsed, days: &BTreeMap<String, Tokens>, from: &str, agent: Option<(String, Option<String>)>, out: &mut Vec<DayUsage>) {
    let (name, meta_model) = agent.map_or((None, None), |(n, m)| (Some(n), m));
    // the subagent's own meta file knows its model best; the transcript can hold other models' lines too
    let model = meta_model.or_else(|| p.model.clone());
    for (day, t) in days.range(from.to_owned()..) {
        if *t != Tokens::default() {
            out.push(DayUsage { day: day.clone(), sub: name.is_some(), agent: name.clone(), model: model.clone(), tokens: *t });
        }
    }
}

/// Subagent type and model from the `agent-x.meta.json` next to `agent-x.jsonl`
/// ("subagent" / None if unknown).
fn agent_info(transcript: &Path) -> (String, Option<String>) {
    let meta = std::fs::read_to_string(transcript.with_extension("meta.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let get = |k: &str| meta.as_ref().and_then(|v| v.get(k)).and_then(|a| a.as_str()).map(str::to_owned);
    (get("agentType").unwrap_or_else(|| "subagent".into()), get("model"))
}

fn millis(ts: &str) -> Option<u64> {
    u64::try_from(chrono::DateTime::parse_from_rfc3339(ts).ok()?.timestamp_millis()).ok()
}

/// `new` was copied from `old`: true when it took over, i.e. nothing was asked in `old` after `new` went its own way.
fn took_over(old: &Parsed, new: &Parsed) -> bool {
    let Some((_, split)) = new.asked.iter().find(|(id, _)| !old.asked.iter().any(|(o, _)| o == id)) else {
        return false; // nothing of its own yet
    };
    !old.asked.iter().any(|(_, ts)| ts >= split)
}

/// Older version -> the chat that continues it. Of several copies, the last used one.
fn replaced(chats: &HashMap<String, &Parsed>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    for (id, p) in chats {
        // the nearest parent that still exists (one in between may be deleted)
        let Some((old, from)) = p.parents.iter().rev().filter(|x| *x != id).find_map(|x| chats.get(x).map(|c| (x, c))) else { continue };
        if !took_over(from, p) {
            continue;
        }
        let better = out.get(old).is_none_or(|cur| (&p.last_ts, id) > (&chats[cur].last_ts, cur));
        if better {
            out.insert(old.clone(), id.clone());
        }
    }
    out
}

/// Tokens per day without the replies that came along from an earlier version: those count there, where they were spent.
fn own_days(p: &Parsed, id: &str, chats: &HashMap<String, &Parsed>) -> BTreeMap<String, Tokens> {
    let from: Vec<&&Parsed> = p.parents.iter().filter(|x| *x != id).filter_map(|x| chats.get(x)).collect();
    let mut days = p.days.clone();
    if from.is_empty() {
        return days;
    }
    // "@…" = a reply without an id: cannot be told apart, so it stays
    for (_, (day, t)) in p.replies.iter().filter(|(k, _)| !k.starts_with('@') && from.iter().any(|o| o.replies.contains_key(*k))) {
        if let Some(d) = days.get_mut(day) {
            d.sub(*t);
        }
    }
    days
}

fn scan_root(cache: &Cache, root: &Path) -> Vec<SessionInfo> {
    let mut files = vec![];
    // session id -> its subagent transcripts (`<id>/subagents/*.jsonl`)
    let mut subs: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if !dir.path().is_dir() {
            continue;
        }
        for f in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let p = f.path();
            if is_jsonl(&p) {
                files.push(p);
            } else if p.is_dir() {
                let id = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                for s in std::fs::read_dir(p.join("subagents")).into_iter().flatten().flatten() {
                    if is_jsonl(&s.path()) {
                        subs.entry(id.clone()).or_default().push(s.path());
                    }
                }
            }
        }
    }

    let from = today_minus(6);
    let mut map = cache.0.lock().unwrap();
    map.retain(|k, _| files.contains(k) || subs.values().any(|v| v.contains(k)));
    let mut out = Vec::with_capacity(files.len());
    for path in files {
        let id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut usage = vec![];
        for sp in subs.get(&id).into_iter().flatten() {
            if refresh(&mut map, sp).is_some() && !map[sp].days.is_empty() {
                recent_days(&map[sp], &map[sp].days, &from, Some(agent_info(sp)), &mut usage);
            }
        }
        let Some((size, mtime)) = refresh(&mut map, &path) else { continue };
        let p = &map[&path];
        let (title, title_source) = if let Some(t) = sidecar_title(&path).or(p.custom_title.clone()) {
            (t, "custom")
        } else if let Some(t) = p.ai_title.clone() {
            (t, "ai")
        } else if let Some(t) = p.first_prompt.clone() {
            (t, "prompt")
        } else {
            ("(empty session)".into(), "none")
        };
        out.push(SessionInfo {
            id,
            title,
            title_source,
            // a chat from the other system: this system's name for the same folder, if it is reachable
            cwd: p.cwd.as_deref().map(|c| crate::paths::localize(c).unwrap_or_else(|| c.to_owned())),
            first_ts: p.first_ts.clone(),
            last_at: p.last_ts.as_deref().or(p.first_ts.as_deref()).and_then(millis).unwrap_or(mtime),
            replaced_by: None,
            size,
            prompts: p.prompts,
            folder: path
                .parent()
                .and_then(|d| d.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            usage,
        });
    }
    let by_id: HashMap<String, &Parsed> =
        map.iter().filter_map(|(k, p)| Some((k.file_stem()?.to_str()?.to_owned(), p))).collect();
    let replaced = replaced(&by_id);
    for s in &mut out {
        s.replaced_by = replaced.get(&s.id).cloned();
        if let Some(p) = by_id.get(&s.id) {
            recent_days(p, &own_days(p, &s.id, &by_id), &from, None, &mut s.usage);
        }
    }
    out.sort_by(|a, b| b.last_at.cmp(&a.last_at));
    out
}

/// Async so the first (full) scan of hundreds of MB never blocks the UI thread.
#[tauri::command]
pub async fn list_history(app: tauri::AppHandle) -> Vec<SessionInfo> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || scan(&app.state::<Cache>()))
        .await
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "tests/history_tests.rs"]
mod tests;
