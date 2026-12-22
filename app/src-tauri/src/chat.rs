//! Chat sessions: `claude` in streaming-JSON mode, drawn by ORCA's own chat UI.
//!
//! claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages
//!        --permission-prompt-tool stdio  (+ the session's own args: --resume / --session-id, --model, …)
//!
//! Every stdout line is one JSON event and goes to the UI as `chat-event` { id, event }. The UI writes
//! JSON lines back (user messages, permission answers, interrupts) with `chat_send`. Same session files as
//! the terminal, so a session can switch between Chat and Terminal (one at a time).

use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

struct Proc {
    stdin: ChildStdin,
    child: Child,
}

#[derive(Default)]
pub struct Chats(Mutex<HashMap<String, Proc>>);

#[derive(Clone, Serialize)]
struct ChatEvent {
    id: String,
    event: serde_json::Value,
}

#[derive(Clone, Serialize)]
struct ChatExit {
    id: String,
    code: Option<i32>,
    stderr: String,
}

pub(crate) const STREAM_ARGS: [&str; 12] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--include-partial-messages",
    "--permission-prompt-tool",
    "stdio",
    // our own messages come back with their transcript id, so a sent prompt can be edited (fork at it)
    "--replay-user-messages",
    // Claude's predicted next prompt after each turn, when the account has it
    "--prompt-suggestions",
    "true",
];

/// The session's own args (from the UI) after the streaming flags; interactive-only flags are dropped.
pub(crate) fn chat_args(args: &[String]) -> Vec<String> {
    let mut out: Vec<String> = STREAM_ARGS.iter().map(|s| s.to_string()).collect();
    out.extend(args.iter().cloned());
    out
}

#[tauri::command]
pub fn chat_start(app: AppHandle, chats: State<Chats>, id: String, cwd: String, args: Vec<String>, provider: Option<String>) -> Result<(), String> {
    if !std::path::Path::new(&cwd).is_dir() {
        return Err(format!("folder does not exist: {cwd}"));
    }
    let mut cmd = Command::new(crate::pty::claude_bin());
    cmd.args(chat_args(&args)).current_dir(&cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for k in crate::pty::SESSION_MARKERS {
        cmd.env_remove(k);
    }
    if std::env::var_os("ORCA_TEST_ISOLATION").is_some() {
        for k in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "ORCA_TEST_ISOLATION"] {
            cmd.env_remove(k);
        }
    }
    if let Some(pid) = provider.filter(|p| !p.is_empty()) {
        let env = crate::providers::env_for(&pid).ok_or("that provider no longer exists")?;
        cmd.envs(env);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start claude: {e}"))?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let mut stderr = child.stderr.take().ok_or("no stderr")?;
    chats.0.lock().unwrap().insert(id.clone(), Proc { stdin, child });

    // stderr is kept (last 4 KB) for the exit message
    let err_buf = std::sync::Arc::new(Mutex::new(String::new()));
    let eb = err_buf.clone();
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        let keep = s.len().saturating_sub(4096);
        *eb.lock().unwrap() = s[s.char_indices().map(|(i, _)| i).find(|&i| i >= keep).unwrap_or(0)..].to_string();
    });

    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            let event = serde_json::from_str(&line).unwrap_or_else(|_| serde_json::json!({ "type": "raw", "text": line }));
            let _ = app.emit("chat-event", ChatEvent { id: id.clone(), event });
        }
        let code = {
            let state = app.state::<Chats>();
            let mut map = state.0.lock().unwrap();
            let code = map.get_mut(&id).and_then(|p| p.child.wait().ok()).and_then(|s| s.code());
            map.remove(&id);
            code
        };
        std::thread::sleep(std::time::Duration::from_millis(50));
        let stderr = err_buf.lock().unwrap().clone();
        let _ = app.emit("chat-exit", ChatExit { id, code, stderr });
    });
    Ok(())
}

/// Write one JSON line (a user message, a permission answer, an interrupt) to the session.
#[tauri::command]
pub fn chat_send(chats: State<Chats>, id: String, line: String) -> Result<(), String> {
    if line.contains('\n') {
        return Err("one JSON object per line".into());
    }
    let mut map = chats.0.lock().unwrap();
    let p = map.get_mut(&id).ok_or("chat not running")?;
    p.stdin.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    p.stdin.write_all(b"\n").map_err(|e| e.to_string())?;
    p.stdin.flush().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_kill(chats: State<Chats>, id: String) -> Result<(), String> {
    let mut map = chats.0.lock().unwrap();
    if let Some(p) = map.get_mut(&id) {
        let _ = p.child.kill();
    }
    Ok(())
}

/// The messages of a session's transcript (user / assistant lines, newest `limit`), to show history in Chat.
/// `until`: stop after the line with that uuid (an edited prompt resumes the conversation from there).
pub(crate) fn history_in(path: &std::path::Path, limit: usize, until: Option<&str>) -> std::io::Result<Vec<serde_json::Value>> {
    let text = std::fs::read_to_string(path)?;
    let cut = until.and_then(|u| {
        let needle = format!("\"uuid\":\"{u}\"");
        text.lines().position(|l| l.contains(&needle))
    });
    let mut out: Vec<serde_json::Value> = text
        .lines()
        .take(cut.map_or(usize::MAX, |i| i + 1))
        .filter(|l| l.contains("\"type\":\"user\"") || l.contains("\"type\":\"assistant\""))
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| {
            let t = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
            (t == "user" || t == "assistant")
                && !v.get("isSidechain").and_then(|b| b.as_bool()).unwrap_or(false)
                && !v.get("isMeta").and_then(|b| b.as_bool()).unwrap_or(false)
                && v.get("message").is_some()
        })
        .collect();
    if out.len() > limit {
        out.drain(..out.len() - limit);
    }
    Ok(out)
}

#[tauri::command]
pub async fn chat_history(session_id: String, limit: Option<usize>, until: Option<String>) -> Result<Vec<serde_json::Value>, String> {
    let root = crate::chats::projects_root().ok_or("no home folder")?;
    let Some(path) = crate::chats::find_transcript(&root, &session_id) else { return Ok(vec![]) };
    history_in(&path, limit.unwrap_or(400), until.as_deref()).map_err(|e| e.to_string())
}

/// An image attachment for a chat message: { mediaType, data } (base64), at most 5 MB.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageData {
    media_type: String,
    data: String,
}

pub(crate) fn media_type(path: &str) -> Option<&'static str> {
    let l = path.to_ascii_lowercase();
    if l.ends_with(".png") {
        Some("image/png")
    } else if l.ends_with(".jpg") || l.ends_with(".jpeg") {
        Some("image/jpeg")
    } else if l.ends_with(".gif") {
        Some("image/gif")
    } else if l.ends_with(".webp") {
        Some("image/webp")
    } else {
        None
    }
}

#[tauri::command]
pub fn read_image(path: String) -> Result<ImageData, String> {
    use base64::Engine;
    let mt = media_type(&path).ok_or("not a png, jpg, gif or webp image")?;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() > 5 * 1024 * 1024 {
        return Err("image is larger than 5 MB".into());
    }
    Ok(ImageData { media_type: mt.into(), data: base64::engine::general_purpose::STANDARD.encode(bytes) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_flags_come_first_then_the_session_args() {
        let a = chat_args(&["--resume".into(), "abc".into()]);
        assert_eq!(&a[..2], &["-p", "--input-format"]);
        assert!(a.windows(2).any(|w| w == ["--permission-prompt-tool", "stdio"]));
        assert_eq!(&a[a.len() - 2..], &["--resume", "abc"]);
    }

    #[test]
    fn history_keeps_only_main_conversation_lines() {
        let tmp = tempfile::TempDir::new().unwrap();
        let p = tmp.path().join("s.jsonl");
        std::fs::write(
            &p,
            [
                r#"{"type":"summary","summary":"x"}"#,
                r#"{"type":"user","message":{"role":"user","content":"hi"}}"#,
                r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"meta"}}"#,
                r#"{"type":"assistant","isSidechain":true,"message":{"role":"assistant","content":[]}}"#,
                r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"hello"}]}}"#,
                "not json",
            ]
            .join("\n"),
        )
        .unwrap();
        let h = history_in(&p, 10, None).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[1]["message"]["content"][0]["text"], "hello");
        assert_eq!(history_in(&p, 1, None).unwrap().len(), 1, "newest kept");
    }

    #[test]
    fn history_can_stop_at_a_message() {
        let tmp = tempfile::TempDir::new().unwrap();
        let p = tmp.path().join("s.jsonl");
        std::fs::write(
            &p,
            [
                r#"{"type":"user","uuid":"u1","message":{"role":"user","content":"one"}}"#,
                r#"{"type":"assistant","uuid":"a1","message":{"role":"assistant","content":[{"type":"text","text":"1"}]}}"#,
                r#"{"type":"user","uuid":"u2","message":{"role":"user","content":"two"}}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        assert_eq!(history_in(&p, 10, Some("a1")).unwrap().len(), 2);
        assert_eq!(history_in(&p, 10, Some("missing")).unwrap().len(), 3, "unknown uuid: everything");
    }

    #[test]
    fn image_types() {
        assert_eq!(media_type("/a/B.PNG"), Some("image/png"));
        assert_eq!(media_type("x.jpeg"), Some("image/jpeg"));
        assert_eq!(media_type("x.md"), None);
    }
}
