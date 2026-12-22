//! Claude account + live option lists. ORCA stores nothing: sign-in is Claude Code's own (`claude auth …`),
//! and the model / agent lists come straight from Claude Code's `initialize` answer (which costs no tokens).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn claude() -> Command {
    let mut cmd = Command::new(crate::pty::claude_bin());
    for k in crate::pty::SESSION_MARKERS {
        cmd.env_remove(k);
    }
    if std::env::var_os("ORCA_TEST_ISOLATION").is_some() {
        for k in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "ORCA_TEST_ISOLATION"] {
            cmd.env_remove(k);
        }
    }
    cmd
}

/// `claude auth status --json` as-is (loggedIn, email, subscription …), or {"loggedIn":false}.
#[tauri::command]
pub async fn auth_status() -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(|| {
        let out = claude().args(["auth", "status", "--json"]).stdin(Stdio::null()).output();
        match out {
            Ok(o) => serde_json::from_slice(&o.stdout).unwrap_or_else(|_| serde_json::json!({ "loggedIn": false })),
            Err(e) => serde_json::json!({ "loggedIn": false, "error": format!("could not run claude: {e}") }),
        }
    })
    .await
    .unwrap_or_default()
}

/// Starts `claude auth login` (it opens the browser itself). Returns at once; the UI polls `auth_status`.
#[tauri::command]
pub fn auth_login() -> Result<(), String> {
    let mut c = claude().args(["auth", "login"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("could not run claude: {e}"))?;
    std::thread::spawn(move || {
        let _ = c.wait();
    });
    Ok(())
}

#[tauri::command]
pub async fn auth_logout() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        let o = claude().args(["auth", "logout"]).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Starts Claude Code headless, asks `initialize`, returns {models, agents, account, version}, and ends it.
#[tauri::command]
pub async fn claude_info(cwd: Option<String>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = dirs::home_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        let dir = cwd.filter(|c| std::path::Path::new(c).is_dir()).unwrap_or(home);
        let mut child = claude()
            .args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"])
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("could not run claude: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        writeln!(stdin, "{}", serde_json::json!({ "type": "control_request", "request_id": "info-1", "request": { "subtype": "initialize" } })).map_err(|e| e.to_string())?;
        stdin.flush().ok();
        // read on a thread so a stuck claude can't hang us
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                    if v["type"] == "control_response" {
                        let _ = tx.send(v);
                        return;
                    }
                }
            }
        });
        let started = Instant::now();
        let got = rx.recv_timeout(Duration::from_secs(20));
        let _ = child.kill();
        let _ = child.wait();
        let v = got.map_err(|_| format!("Claude Code did not answer ({}s)", started.elapsed().as_secs()))?;
        let r = &v["response"];
        if r["subtype"] == "error" {
            return Err(r["error"].as_str().unwrap_or("error").to_string());
        }
        let d = &r["response"];
        Ok(serde_json::json!({
            "models": d["models"],
            "agents": d["agents"],
            "account": d["account"],
            "version": claude_version(),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The newest published Claude Code version (public npm registry; nothing about you is sent), or "" if unreachable.
#[tauri::command]
pub async fn claude_latest() -> String {
    tauri::async_runtime::spawn_blocking(|| {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(8)).user_agent("orca").build();
        agent
            .get("https://registry.npmjs.org/@anthropic-ai/claude-code/latest")
            .call()
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .and_then(|v| v["version"].as_str().map(String::from))
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

/// Runs `claude update` (Claude Code's own updater) and returns what it printed.
#[tauri::command]
pub async fn claude_update() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let o = claude().arg("update").stdin(Stdio::null()).output().map_err(|e| format!("could not run claude: {e}"))?;
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        if o.status.success() { Ok(text.trim().to_string()) } else { Err(text.trim().to_string()) }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn claude_version() -> String {
    claude().arg("--version").stdin(Stdio::null()).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}
