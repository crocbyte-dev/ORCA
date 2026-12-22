//! Live-session detection against fake `~/.claude/sessions/<pid>.json` files.
//! Uses this test process's own pid as a "running Claude" so no real session is needed.

use super::*;
use tempfile::TempDir;

fn write(dir: &std::path::Path, name: &str, body: serde_json::Value) {
    std::fs::write(dir.join(name), body.to_string()).unwrap();
}

fn me() -> (u32, String) {
    let pid = std::process::id();
    (pid, proc_start(pid).expect("own /proc entry"))
}

#[test]
fn proc_start_reads_own_process() {
    let (_, start) = me();
    assert!(start.parse::<u64>().is_ok(), "start time is a number: {start}");
}

#[test]
fn proc_start_of_dead_pid_is_none() {
    assert!(proc_start(u32::MAX - 1).is_none());
}

#[test]
fn running_session_is_listed_with_status() {
    let tmp = TempDir::new().unwrap();
    let (pid, start) = me();
    write(
        tmp.path(),
        &format!("{pid}.json"),
        serde_json::json!({ "pid": pid, "sessionId": "abc", "cwd": "/home/u", "procStart": start,
                            "status": "busy", "name": "dev", "kind": "interactive" }),
    );
    let live = list_live_in(tmp.path());
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].session_id.as_deref(), Some("abc"));
    assert_eq!(live[0].status.as_deref(), Some("busy"));
    assert_eq!(live[0].cwd.as_deref(), Some("/home/u"));
}

#[test]
fn recycled_pid_is_not_live() {
    let tmp = TempDir::new().unwrap();
    let (pid, _) = me();
    // same pid, but a different start time = a different process now owns that pid
    write(tmp.path(), &format!("{pid}.json"), serde_json::json!({ "pid": pid, "sessionId": "old", "procStart": "1" }));
    assert!(list_live_in(tmp.path()).is_empty());
}

#[test]
fn dead_process_is_not_live() {
    let tmp = TempDir::new().unwrap();
    write(tmp.path(), "999.json", serde_json::json!({ "pid": u32::MAX - 1, "sessionId": "gone" }));
    assert!(list_live_in(tmp.path()).is_empty());
}

#[test]
fn missing_proc_start_still_counts_if_pid_alive() {
    let tmp = TempDir::new().unwrap();
    let (pid, _) = me();
    write(tmp.path(), "x.json", serde_json::json!({ "pid": pid, "sessionId": "older-format" }));
    assert_eq!(list_live_in(tmp.path()).len(), 1);
}

#[test]
fn key_files_and_junk_are_ignored() {
    let tmp = TempDir::new().unwrap();
    let (pid, start) = me();
    // .key files hold peer tokens: must never be read as sessions
    std::fs::write(tmp.path().join(format!("{pid}.abc.key")), format!(r#"{{"pid":{pid},"procStart":"{start}"}}"#)).unwrap();
    std::fs::write(tmp.path().join("broken.json"), "{ nope").unwrap();
    std::fs::write(tmp.path().join("other.json"), r#"{"hello":"world"}"#).unwrap();
    assert!(list_live_in(tmp.path()).is_empty());
}

#[test]
fn missing_sessions_folder_gives_empty_list() {
    let tmp = TempDir::new().unwrap();
    assert!(list_live_in(&tmp.path().join("nope")).is_empty());
}
