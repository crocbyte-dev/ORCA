//! Files for the chat UI: the file viewer (Markdown / PDF / text / images), `@` file mentions,
//! "open with the system app" and copying text to the clipboard.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Largest file the viewer loads (PDFs can be big; text is cut much earlier in the UI).
pub(crate) const VIEW_MAX: u64 = 200 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    path: String,
    size: u64,
    is_dir: bool,
    exists: bool,
}

#[tauri::command]
pub fn file_info(path: String) -> FileInfo {
    match std::fs::metadata(&path) {
        Ok(m) => FileInfo { path, size: m.len(), is_dir: m.is_dir(), exists: true },
        Err(_) => FileInfo { path, size: 0, is_dir: false, exists: false },
    }
}

pub(crate) fn read_capped(path: &Path) -> Result<Vec<u8>, String> {
    let m = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if m.is_dir() {
        return Err("that is a folder, not a file".into());
    }
    if m.len() > VIEW_MAX {
        return Err(format!("the file is {} MB — too big to show here (limit {} MB)", m.len() / 1_048_576, VIEW_MAX / 1_048_576));
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// The raw bytes of a file (sent as binary, not JSON, so big PDFs stay fast).
#[tauri::command]
pub async fn read_file(path: String) -> Result<tauri::ipc::Response, String> {
    let bytes = tauri::async_runtime::spawn_blocking(move || read_capped(Path::new(&path))).await.map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Open a file or folder with the desktop's default app.
#[tauri::command]
pub fn open_external(path: String) -> Result<(), String> {
    if !Path::new(&path).exists() {
        return Err(format!("not found: {path}"));
    }
    #[cfg(target_os = "windows")]
    // not `cmd /C start`: a shell would read characters like & in a file name as commands
    let (mut cmd, path) = (std::process::Command::new("explorer.exe"), path.replace('/', "\\"));
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(&path).spawn().map(|_| ()).map_err(|e| format!("could not open it: {e}"))
}

#[tauri::command]
pub fn clipboard_copy(text: String) -> Result<(), String> {
    with_clipboard(|cb| cb.set_text(text).map_err(|e| e.to_string()))
}

/// One clipboard handle for the app's whole life. On Linux (X11) copied text only stays on the clipboard
/// while the handle that set it is alive: a new handle per copy, dropped right after, lost the text most of
/// the time.
pub(crate) fn with_clipboard<T>(f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, String>) -> Result<T, String> {
    static CB: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);
    let mut g = CB.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
    }
    f(g.as_mut().expect("clipboard set above"))
}

const SKIP_DIRS: [&str; 12] = [".git", "node_modules", "target", "dist", "build", ".gradle", ".idea", ".venv", "venv", "__pycache__", ".svelte-kit", ".next"];

/// Files under `root` (relative paths, sorted, at most `max`), for `@` mentions. Skips build / VCS folders
/// and hidden folders, and never follows symlinks.
pub(crate) fn walk(root: &Path, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_string();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    stack.push(e.path());
                }
            } else if let Ok(rel) = e.path().strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
                if out.len() >= max {
                    out.sort();
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

#[tauri::command]
pub async fn list_files(root: String) -> Result<Vec<String>, String> {
    let p = PathBuf::from(&root);
    if !p.is_dir() {
        return Err(format!("folder does not exist: {root}"));
    }
    tauri::async_runtime::spawn_blocking(move || walk(&p, 5000)).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_skips_build_and_hidden_folders() {
        let t = tempfile::TempDir::new().unwrap();
        let r = t.path();
        for d in ["src/lib", "node_modules/x", ".git", "target", ".hidden"] {
            std::fs::create_dir_all(r.join(d)).unwrap();
        }
        for f in ["README.md", "src/main.rs", "src/lib/a.js", "node_modules/x/i.js", ".git/HEAD", "target/o", ".hidden/s", ".env"] {
            std::fs::write(r.join(f), "x").unwrap();
        }
        let files = walk(r, 100);
        assert_eq!(files, vec![".env", "README.md", "src/lib/a.js", "src/main.rs"]);
        assert_eq!(walk(r, 2).len(), 2, "capped");
    }

    #[test]
    fn read_refuses_folders_and_missing_files() {
        let t = tempfile::TempDir::new().unwrap();
        assert!(read_capped(t.path()).unwrap_err().contains("folder"));
        assert!(read_capped(&t.path().join("nope")).is_err());
        std::fs::write(t.path().join("a.md"), "# hi").unwrap();
        assert_eq!(read_capped(&t.path().join("a.md")).unwrap(), b"# hi");
    }
}
