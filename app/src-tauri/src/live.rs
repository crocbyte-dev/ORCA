//! Which Claude Code sessions are running right now, wherever they were started.
//!
//! Claude Code writes `~/.claude/sessions/<pid>.json` for each running session
//! (pid, sessionId, cwd, procStart). We read those and confirm the pid is still the
//! same process by its start time (/proc/<pid>/stat field 22, or GetProcessTimes on Windows), so a stale file or a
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

#[cfg(not(windows))]
/// Field 22 of /proc/<pid>/stat. The comm field (2) can contain spaces, so split after ')'.
fn proc_start(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = &stat[stat.rfind(')')? + 1..];
    // after ')' the next field is #3, so #22 is index 19
    after.split_whitespace().nth(19).map(str::to_owned)
}

/// Windows: the process's creation time (FILETIME), which is what Claude Code writes as procStart there.
#[cfg(windows)]
fn proc_start(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut born, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
        let mut code = 0;
        // an ended process stays openable while someone holds a handle to it
        let ok = GetProcessTimes(h, &mut born, &mut exit, &mut kernel, &mut user) != 0 && GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        (ok && code == STILL_ACTIVE).then(|| ((u64::from(born.dwHighDateTime) << 32) | u64::from(born.dwLowDateTime)).to_string())
    }
}

#[tauri::command]
pub fn list_live() -> Vec<Live> {
    match crate::chats::claude_dir() {
        Some(c) => list_live_in(&c.join("sessions")),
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
