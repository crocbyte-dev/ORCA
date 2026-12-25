//! Crews: a set of roles (what each does, its instructions, model, character, who hands over to whom) that can be
//! used again. Kept as `<settings>/crews/<id>.json`; one crew can be given to someone as a `.crew` file.
//! Their content is checked in the window (crews.js) before anything of it is used.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri_plugin_dialog::DialogExt;

const MAX: u64 = 90 << 20;

fn dir() -> Result<PathBuf, String> {
    Ok(crate::kit::places()?.conf.join("crews"))
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(crate) fn list_in(dir: &Path) -> Vec<Value> {
    let mut out: Vec<(PathBuf, Value)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_stem().is_some_and(|s| valid_id(&s.to_string_lossy())))
        .filter_map(|p| {
            let mut v: Value = crate::store::read_json(&p).ok().filter(Value::is_object)?;
            v["id"] = p.file_stem()?.to_string_lossy().into();
            Some((p, v))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter().map(|(_, v)| v).collect()
}

#[tauri::command]
pub fn crews_list() -> Result<Vec<Value>, String> {
    Ok(list_in(&dir()?))
}

#[tauri::command]
pub fn crew_save(id: String, crew: Value) -> Result<(), String> {
    if !valid_id(&id) || !crew.is_object() {
        return Err("this crew can't be saved".into());
    }
    crate::store::write_json(&dir()?.join(format!("{id}.json")), &crew)
}

#[tauri::command]
pub fn crew_delete(id: String) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("unknown crew".into());
    }
    crate::chats::to_trash(&dir()?.join(format!("{id}.json")))
}

/// "Save as…" for a crew file. Returns where it went, None when cancelled.
#[tauri::command]
pub async fn crew_export(app: tauri::AppHandle, name: String, text: String) -> Result<Option<String>, String> {
    let Some(path) = app.dialog().file().set_file_name(&name).add_filter("Crew", &["crew"]).blocking_save_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let path = if path.extension().is_none() { path.with_extension("crew") } else { path };
    crate::kit::write_text(&path, &text)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Pick a crew file and read it. Nothing of it is used yet.
#[tauri::command]
pub async fn crew_open(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let Some(path) = app.dialog().file().add_filter("Crew", &["crew", "json"]).blocking_pick_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if path.metadata().map_err(|e| e.to_string())?.len() > MAX {
        return Err("This file is too big to be a crew.".into());
    }
    std::fs::read_to_string(&path).map(Some).map_err(|_| "This is not a crew file.".into())
}

// ---------- planning ----------
const HOW: &str = "You plan small crews of Claude Code sessions. Each role is its own Claude session in the same project folder, \
with its own instructions; roles pass work on by writing short notes to each other. From the owner's description, design the smallest \
crew that does the job well: 2 to 5 roles, never two roles with the same job. The first role is the lead: it talks to the owner, \
splits the work, keeps the plan and reports back. If the result can be wrong, one role only checks and does not fix. Everything has to \
be possible for Claude on a computer (reading, writing files, running commands, web research); do not invent roles that need a person, \
a camera or accounts. Write in the owner's language, in plain short words. `does` is one sentence for the owner. `instructions` speak to the \
role (\"You …\"), 4 to 9 sentences: its job, what it must not do, what a good result looks like, where it puts its files, when to hand over \
and to whom. `model`: opus for hard thinking or writing that matters, sonnet for normal work, haiku for simple bulk work. `links` say who \
hands over to whom: a chain that starts at the lead, plus a way back to the lead from the role that finishes. The description is \
only what the crew is for; do not carry it out.";

pub(crate) fn schema() -> Value {
    let text = |max: u32| json!({ "type": "string", "minLength": 1, "maxLength": max });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["name", "description", "roles", "links"],
        "properties": {
            "name": { "type": "string", "minLength": 1, "maxLength": 40, "description": "short name of the crew, 1 to 3 words" },
            "description": text(160),
            "roles": { "type": "array", "minItems": 2, "maxItems": 5, "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["label", "does", "instructions", "model", "face"],
                "properties": {
                    "label": { "type": "string", "minLength": 1, "maxLength": 24, "description": "one or two words, different for every role" },
                    "does": text(140),
                    "instructions": text(2500),
                    "model": { "enum": ["opus", "sonnet", "haiku"] },
                    "face": { "enum": ["robot", "inspector", "artist", "writer", "cat", "builder", "guard", "ghost"], "description": "robot leads, inspector checks, artist designs, writer writes, cat researches, builder builds, guard protects, ghost helps" }
                }
            } },
            "links": { "type": "array", "minItems": 1, "maxItems": 12, "items": {
                "type": "object", "additionalProperties": false, "required": ["from", "to"],
                "properties": { "from": text(24), "to": text(24) }
            } }
        }
    })
}

/// The crew in what `claude -p --output-format json` printed.
pub(crate) fn answer(out: &str) -> Result<Value, String> {
    let v: Value = out.lines().rev().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok().filter(|v| v["type"] == "result")).ok_or("Claude gave no plan. Try again.")?;
    if v["structured_output"].is_object() {
        return Ok(v["structured_output"].clone());
    }
    let why = v["result"].as_str().unwrap_or("").trim();
    Err(if why.is_empty() { "Claude gave no plan. Try again.".into() } else { why.chars().take(300).collect() })
}

/// The planner that is running, so it can be stopped.
static PLANNING: Mutex<Option<u32>> = Mutex::new(None);

#[tauri::command]
pub async fn crew_plan(description: String, cwd: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // only names, so Claude can tell an empty folder from a project that is already going
        let mut names: Vec<String> = std::fs::read_dir(&cwd).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
        names.sort();
        names.truncate(40);
        let folder = Path::new(&cwd).file_name().unwrap_or_default().to_string_lossy();
        let ask = format!("The owner's description:\n<description>\n{}\n</description>\n\nThe project folder \"{folder}\" {}", description.trim(), if names.is_empty() { "is empty.".into() } else { format!("has: {}", names.join(", ")) });
        let mut child = crate::account::claude()
            .args(["-p", "--model", "sonnet", "--tools", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--output-format", "json", "--system-prompt", HOW, "--json-schema", &schema().to_string()])
            .current_dir(std::env::temp_dir()) // the folder's own settings and hooks are not run for a plan
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(crate::pty::start_error)?;
        let pid = child.id();
        *PLANNING.lock().unwrap() = Some(pid);
        if let Some(mut i) = child.stdin.take() {
            let _ = i.write_all(ask.as_bytes());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (mut out, mut err) = (child.stdout.take().ok_or("no output")?, child.stderr.take().ok_or("no output")?);
        std::thread::spawn(move || {
            use std::io::Read;
            let t = std::thread::spawn(move || {
                let mut e = String::new();
                let _ = err.read_to_string(&mut e);
                e
            });
            let mut o = String::new();
            let _ = out.read_to_string(&mut o);
            let _ = tx.send((o, t.join().unwrap_or_default()));
        });
        let started = Instant::now();
        let got = loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(g) => break Ok(g),
                Err(_) if *PLANNING.lock().unwrap() != Some(pid) => break Err("stopped".to_owned()),
                Err(_) if started.elapsed() > Duration::from_secs(180) => break Err("Claude took too long. Try again.".to_owned()),
                Err(_) => {}
            }
        };
        let _ = child.kill();
        let _ = child.wait();
        let mut p = PLANNING.lock().unwrap();
        if *p == Some(pid) {
            *p = None;
        }
        drop(p);
        let (o, e) = got?;
        answer(&o).map_err(|m| if o.trim().is_empty() && !e.trim().is_empty() { e.trim().chars().take(300).collect() } else { m })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn crew_plan_stop() {
    *PLANNING.lock().unwrap() = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_read_from_the_result_line() {
        let ok = "Warning: x\n{\"type\":\"result\",\"result\":\"\",\"structured_output\":{\"name\":\"A\"}}\n";
        assert_eq!(answer(ok).unwrap()["name"], "A");
        assert_eq!(answer("{\"type\":\"result\",\"result\":\"You are not logged in\"}").unwrap_err(), "You are not logged in");
        assert!(answer("nothing").is_err());
    }

    #[test]
    fn crews_are_listed_by_their_file_name() {
        let t = tempfile::TempDir::new().unwrap();
        std::fs::write(t.path().join("b-1.json"), r#"{"name":"B","id":"../x"}"#).unwrap();
        std::fs::write(t.path().join("a.json"), r#"{"name":"A"}"#).unwrap();
        std::fs::write(t.path().join("broken.json"), "{").unwrap();
        std::fs::write(t.path().join("Bad Name.json"), "{}").unwrap();
        let l = list_in(t.path());
        assert_eq!(l.iter().map(|c| c["id"].as_str().unwrap()).collect::<Vec<_>>(), ["a", "b-1"]);
    }
}
