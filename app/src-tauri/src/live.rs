//! Which Claude Code sessions are running right now, wherever they were started.
//!
//! Claude Code writes `~/.claude/sessions/<pid>.json` for each running session
//! (pid, sessionId, cwd, procStart). We read those and confirm the pid is still the
//! same process via /proc/<pid>/stat field 22 (start time), so a stale file or a
//! recycled pid is never reported as live. Runs as the normal user; no root needed.
//! The sibling `*.key` files hold peer tokens and are never read.

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionFile {
    pid: u32,
    session_id: Option<String>,
    cwd: Option<String>,
    started_at: Option<u64>,
    proc_start: Option<String>,
    kind: Option<String>,
    entrypoint: Option<String>,
    /// "busy" while Claude is working, "idle" while waiting for the user
    status: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pid: u32,
    pub(crate) session_id: Option<String>,
    cwd: Option<String>,
    started_at: Option<u64>,
    kind: Option<String>,
    entrypoint: Option<String>,
    status: Option<String>,
    name: Option<String>,
}

/// Field 22 of /proc/<pid>/stat. The comm field (2) can contain spaces, so split after ')'.
fn proc_start(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = &stat[stat.rfind(')')? + 1..];
    // after ')' the next field is #3, so #22 is index 19
    after.split_whitespace().nth(19).map(str::to_owned)
}

#[tauri::command]
pub fn list_live() -> Vec<Live> {
    match dirs::home_dir() {
        Some(h) => list_live_in(&h.join(".claude/sessions")),
        None => vec![],
    }
}

fn list_live_in(dir: &std::path::Path) -> Vec<Live> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out = vec![];
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let Ok(f) = serde_json::from_str::<SessionFile>(&text) else { continue };
        let Some(now) = proc_start(f.pid) else { continue }; // process gone
        if f.proc_start.as_deref().is_some_and(|s| s != now) {
            continue; // pid recycled by another process
        }
        out.push(Live {
            pid: f.pid,
            session_id: f.session_id,
            cwd: f.cwd,
            started_at: f.started_at,
            kind: f.kind,
            entrypoint: f.entrypoint,
            status: f.status,
            name: f.name,
        });
    }
    out
}

#[cfg(test)]
#[path = "tests/live_tests.rs"]
mod tests;
