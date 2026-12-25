//! Attachments for sessions: a clipboard image saved as a PNG, files dropped from a browser saved as-is,
//! and a native multi-file picker. Yeacrew then types the file paths into the session (Claude Code turns
//! image paths into [Image #n] and reads other files).
//!
//! Saved files live in `<cache>/yeacrew/attachments/` and are deleted after 7 days.

use std::path::{Path, PathBuf};
use tauri_plugin_dialog::DialogExt;

const KEEP_DAYS: u64 = 7;
const MAX_BYTES: usize = 50 * 1024 * 1024;

pub(crate) fn dir() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(p) = TEST_DIR.with(|t| t.borrow().clone()) {
        return Ok(p);
    }
    Ok(dirs::cache_dir().ok_or("no cache folder")?.join("yeacrew/attachments"))
}

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Keep only letters, digits, '.', '-', '_' (no folders, no hidden files); fall back to "file".
pub(crate) fn safe_name(name: &str) -> String {
    let base = Path::new(name).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    while out.starts_with('.') {
        out.remove(0);
    }
    out.truncate(80);
    if out.is_empty() { "file".into() } else { out }
}

/// Delete attachments older than KEEP_DAYS (best effort).
pub(crate) fn cleanup(d: &Path) {
    let Ok(entries) = std::fs::read_dir(d) else { return };
    let limit = std::time::Duration::from_secs(KEEP_DAYS * 86_400);
    for e in entries.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > limit);
        if old && e.path().is_file() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S%3f").to_string()
}

/// Write bytes to a new file in the attachments folder; returns its absolute path.
pub(crate) fn store(name: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err("file is larger than 50 MB".into());
    }
    let d = dir()?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    cleanup(&d);
    let path = d.join(format!("{}-{}", stamp(), safe_name(name)));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// RGBA pixels → PNG bytes.
pub(crate) fn encode_png(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return Err("bad image data".into());
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width as u32, height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// The image on the clipboard saved as a PNG (None when the clipboard holds no image).
#[tauri::command]
pub async fn clipboard_image() -> Result<Option<String>, String> {
    let img = crate::files::with_clipboard(|cb| match cb.get_image() {
        Ok(i) => Ok(Some(i)),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(e) => Err(e.to_string()),
    })?;
    let Some(img) = img else { return Ok(None) };
    let png = encode_png(img.width, img.height, &img.bytes)?;
    store("pasted-image.png", &png).map(Some)
}

/// What a paste should insert: clipboard text if there is any, else an image saved as a PNG.
#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Paste {
    Text { text: String },
    Image { path: String },
    None,
}

#[tauri::command]
pub async fn clipboard_paste() -> Result<Paste, String> {
    let (text, image) = crate::files::with_clipboard(|cb| Ok((cb.get_text(), cb.get_image())))?;
    if let Ok(t) = text {
        if !t.is_empty() {
            return Ok(Paste::Text { text: t });
        }
    }
    match image {
        Ok(img) => {
            let png = encode_png(img.width, img.height, &img.bytes)?;
            Ok(Paste::Image { path: store("pasted-image.png", &png)? })
        }
        Err(_) => Ok(Paste::None),
    }
}

/// A file dropped from somewhere without a path on disk (e.g. an image dragged out of a browser).
#[tauri::command]
pub fn save_attachment(name: String, bytes: Vec<u8>) -> Result<String, String> {
    store(&name, &bytes)
}

/// Native picker for one or more files.
#[tauri::command]
pub async fn pick_files(app: tauri::AppHandle) -> Vec<String> {
    app.dialog()
        .file()
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("shot 1.png"), "shot_1.png");
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name(".hidden"), "hidden");
        assert_eq!(safe_name(""), "file");
        assert_eq!(safe_name("ü.txt"), "_.txt");
        assert!(safe_name(&"a".repeat(300)).len() <= 80);
    }

    #[test]
    fn png_roundtrip_header_and_bad_data() {
        let px = [255u8, 0, 0, 255, 0, 255, 0, 255];
        let png = encode_png(2, 1, &px).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(encode_png(2, 2, &px).is_err());
        assert!(encode_png(0, 1, &[]).is_err());
    }

    #[test]
    fn store_writes_into_the_attachments_folder_and_cleans_old_files() {
        let tmp = tempfile::TempDir::new().unwrap();
        TEST_DIR.with(|t| *t.borrow_mut() = Some(tmp.path().to_path_buf()));
        let p = store("../x y.txt", b"hello").unwrap();
        assert!(p.starts_with(tmp.path().to_str().unwrap()));
        assert!(p.ends_with("-x_y.txt"));
        assert_eq!(std::fs::read(&p).unwrap(), b"hello");
        // an 8-day-old file is removed on the next store
        let old = tmp.path().join("old.png");
        std::fs::write(&old, b"x").unwrap();
        let f = std::fs::File::options().write(true).open(&old).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(8 * 86_400)).unwrap();
        store("b.txt", b"b").unwrap();
        assert!(!old.exists());
        assert!(store("big", &vec![0u8; MAX_BYTES + 1]).is_err());
    }
}
