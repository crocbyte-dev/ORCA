//! Real pseudo-terminals running the `claude` CLI, streamed to xterm.js in the UI.

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

struct Term {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

/// Every live terminal, keyed by a terminal id the UI generates fresh for each spawn.
#[derive(Default)]
pub struct Ptys(Mutex<HashMap<String, Term>>);

#[derive(Clone, Serialize)]
struct DataEvent {
    id: String,
    data: String,
}

#[derive(Clone, Serialize)]
struct ExitEvent {
    id: String,
    code: Option<u32>,
}

/// Environment variables a running Claude Code session sets for its own children.
pub(crate) const SESSION_MARKERS: [&str; 12] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SSE_PORT",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_EFFORT",
    "CLAUDE_PID",
];

/// Prefer the user-local install so it works even when launched from the desktop menu,
/// where ~/.local/bin is often not on PATH.
pub(crate) fn claude_bin() -> String {
    if let Some(p) = crate::store::load_settings().claude_path {
        return p; // chosen in Settings
    }
    if let Some(home) = dirs::home_dir() {
        // npm's own `claude` is a .cmd script on Windows, which can't be started directly: use the program behind it
        const NPM: &str = "AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe";
        let names: &[&str] = if cfg!(windows) { &[".local/bin/claude.exe", NPM] } else { &[".local/bin/claude"] };
        for name in names {
            let p = home.join(name);
            if p.exists() {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    "claude".into()
}

/// Yeacrew has no console on Windows, so every console program it starts would open a window of its own.
pub(crate) fn no_window(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Why claude could not be started, with what to do about it when it simply isn't there.
pub(crate) fn start_error(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        return "Claude Code was not found. Install it (claude.com/claude-code), or set its path in Settings › Sessions.".into();
    }
    format!("could not run claude: {e}")
}

/// Length of the longest prefix of `bytes` that does not end inside a multi-byte UTF-8
/// character, so a character split across two reads is never mangled.
pub(crate) fn utf8_safe_len(bytes: &[u8]) -> usize {
    match std::str::from_utf8(bytes) {
        Ok(_) => bytes.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(_) => bytes.len(), // genuinely invalid bytes: let lossy decoding handle them
    }
}

#[tauri::command]
pub fn pty_spawn(
    app: AppHandle,
    ptys: State<Ptys>,
    id: String,
    cwd: String,
    args: Vec<String>,
    cols: u16,
    rows: u16,
    provider: Option<String>,
    phone: Option<crate::phonelock::Follow>,
) -> Result<(), String> {
    let cwd = crate::paths::launch_dir(&cwd)?;
    let pair = native_pty_system()
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;

    let mut cmd = CommandBuilder::new(claude_bin());
    let mut args = args;
    if let Some(f) = &phone {
        args.extend(crate::phonelock::launch_args(f)?);
    }
    cmd.args(crate::kit::with_skills(args, &cwd));
    cmd.cwd(&cwd);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    // If the app itself was started from inside a Claude Code session, its markers must not reach
    // the chats: they'd think they are nested in it (CLAUDE_CODE_CHILD_SESSION even turns transcript
    // saving off). User config such as CLAUDE_CODE_MAX_OUTPUT_TOKENS is left alone.
    for k in SESSION_MARKERS {
        cmd.env_remove(k);
    }
    // A test copy of Yeacrew runs with its own XDG folders; its sessions must still use the user's real ones
    // (Claude Code's updater installs into XDG_DATA_HOME and relinks ~/.local/bin/claude there).
    if std::env::var_os("YEACREW_TEST_ISOLATION").is_some() {
        for k in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "YEACREW_TEST_ISOLATION"] {
            cmd.env_remove(k);
        }
    }

    if let Some(pid) = provider.filter(|p| !p.is_empty()) {
        for (k, v) in crate::providers::env_for(&pid).ok_or("that provider no longer exists")? {
            cmd.env(k, v);
        }
    }

    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

    ptys.0
        .lock()
        .unwrap()
        .insert(id.clone(), Term { master: pair.master, writer, child });

    std::thread::spawn(move || {
        let mut buf = [0u8; 32 * 1024];
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    let ok = utf8_safe_len(&pending);
                    if ok == 0 {
                        continue;
                    }
                    let data = String::from_utf8_lossy(&pending[..ok]).into_owned();
                    pending.drain(..ok);
                    let _ = app.emit("pty-data", DataEvent { id: id.clone(), data });
                }
            }
        }
        // Reader hit EOF: the process is gone (or its terminal was closed).
        let code = {
            let state = app.state::<Ptys>();
            let mut map = state.0.lock().unwrap();
            let code = map
                .get_mut(&id)
                .and_then(|t| t.child.try_wait().ok().flatten())
                .map(|s| s.exit_code());
            map.remove(&id);
            code
        };
        let _ = app.emit("pty-exit", ExitEvent { id, code });
    });
    Ok(())
}

#[tauri::command]
pub fn pty_write(ptys: State<Ptys>, id: String, data: String) -> Result<(), String> {
    let mut map = ptys.0.lock().unwrap();
    let t = map.get_mut(&id).ok_or("terminal not running")?;
    t.writer.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    t.writer.flush().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pty_resize(ptys: State<Ptys>, id: String, cols: u16, rows: u16) -> Result<(), String> {
    let map = ptys.0.lock().unwrap();
    if let Some(t) = map.get(&id) {
        t.master
            .resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn pty_kill(ptys: State<Ptys>, id: String) -> Result<(), String> {
    // Only signal here; the reader thread sees EOF and cleans up + emits pty-exit.
    let mut map = ptys.0.lock().unwrap();
    if let Some(t) = map.get_mut(&id) {
        let _ = t.child.kill();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::utf8_safe_len;

    #[test]
    fn transcript_breaking_markers_are_stripped() {
        for k in ["CLAUDE_CODE_CHILD_SESSION", "CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_MESSAGING_TOKEN"] {
            assert!(super::SESSION_MARKERS.contains(&k), "{k}");
        }
        assert!(!super::SESSION_MARKERS.contains(&"CLAUDE_CODE_MAX_OUTPUT_TOKENS"), "user config is kept");
    }

    #[test]
    fn ascii_is_all_safe() {
        assert_eq!(utf8_safe_len(b"hello"), 5);
    }

    #[test]
    fn empty_input() {
        assert_eq!(utf8_safe_len(b""), 0);
    }

    #[test]
    fn complete_multibyte_is_safe() {
        let s = "héllo ✓ 🙂";
        assert_eq!(utf8_safe_len(s.as_bytes()), s.len());
    }

    #[test]
    fn split_character_is_held_back() {
        // "✓" is 3 bytes; a read that ends after 2 of them must stop before it
        let s = "ok ✓".as_bytes();
        assert_eq!(utf8_safe_len(&s[..s.len() - 1]), 3);
        let emoji = "🙂".as_bytes(); // 4 bytes
        for cut in 1..4 {
            assert_eq!(utf8_safe_len(&emoji[..cut]), 0, "cut after {cut} bytes");
        }
    }

    #[test]
    fn invalid_bytes_are_passed_through_not_stuck() {
        // a byte that can never start valid UTF-8 must not stall the stream forever
        assert_eq!(utf8_safe_len(&[b'a', 0xFF, b'b']), 3);
    }

    #[test]
    fn terminal_escape_sequences_are_plain_ascii() {
        let s = b"\x1b[31mred\x1b[0m";
        assert_eq!(utf8_safe_len(s), s.len());
    }
}
