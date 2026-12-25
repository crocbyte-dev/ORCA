//! Yeacrew was called ORCA up to 1.14. At its first start it takes over what ORCA kept under its old name: the
//! window's own storage (look, layout, open tabs) and the voice model. The settings folder never had the old name.

use std::path::Path;

const OLD_ID: &str = "com.crocz.orca";
const NEW_ID: &str = "com.crocbyte.yeacrew";
/// Caches the web view builds again by itself.
const SKIP: [&str; 7] = ["Cache", "Code Cache", "GPUCache", "WebKitCache", "CacheStorage", "Crashpad", "ShaderCache"];

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let kind = e.file_type()?;
        if kind.is_dir() {
            if !SKIP.iter().any(|s| e.file_name() == *s) {
                copy_dir(&e.path(), &to.join(e.file_name()))?;
            }
        } else if kind.is_file() {
            std::fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// Copied, not moved: ORCA may still be open, and it keeps working if someone goes back to it. The copy gets its
/// final name last, so a copy that was cut off is started again next time.
pub(crate) fn take_window(base: &Path) -> std::io::Result<bool> {
    let (old, new, half) = (base.join(OLD_ID), base.join(NEW_ID), base.join(format!("{NEW_ID}.half")));
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    let _ = std::fs::remove_dir_all(&half);
    copy_dir(&old, &half)?;
    std::fs::rename(&half, &new)?;
    Ok(true)
}

/// Moved: it is over 600 MB and either program can download it again.
pub(crate) fn take_voice(data: &Path) -> std::io::Result<bool> {
    let (old, new) = (data.join("orca/voice"), data.join("yeacrew/voice"));
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    std::fs::create_dir_all(data.join("yeacrew"))?;
    std::fs::rename(&old, &new)?;
    let _ = std::fs::remove_dir(data.join("orca")); // only goes when empty
    Ok(true)
}

/// Before the window opens. Nothing here may stop the app from starting.
pub fn take_over() {
    if let Some(Err(e)) = dirs::data_local_dir().map(|d| take_window(&d)) {
        eprintln!("settings from ORCA: {e}");
    }
    if let Some(Err(e)) = dirs::data_dir().map(|d| take_voice(&d)) {
        eprintln!("voice model from ORCA: {e}");
    }
    // pasted files ORCA saved still get deleted after their 7 days
    if let Some(c) = dirs::cache_dir() {
        crate::attach::cleanup(&c.join("orca/attachments"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, read_to_string, write};

    #[test]
    fn the_window_storage_is_copied_once() {
        let t = tempfile::TempDir::new().unwrap();
        let old = t.path().join(OLD_ID);
        create_dir_all(old.join("localstorage")).unwrap();
        create_dir_all(old.join("WebKitCache")).unwrap();
        write(old.join("localstorage/a.db"), "look").unwrap();
        create_dir_all(t.path().join(format!("{NEW_ID}.half/junk"))).unwrap(); // cut off last time
        assert!(take_window(t.path()).unwrap());
        let new = t.path().join(NEW_ID);
        assert_eq!(read_to_string(new.join("localstorage/a.db")).unwrap(), "look");
        assert!(old.join("localstorage/a.db").exists() && !new.join("WebKitCache").exists() && !new.join("junk").exists());
        write(new.join("localstorage/a.db"), "newer").unwrap();
        assert!(!take_window(t.path()).unwrap());
        assert_eq!(read_to_string(new.join("localstorage/a.db")).unwrap(), "newer");
    }

    #[test]
    fn the_voice_model_moves_and_other_things_stay() {
        let t = tempfile::TempDir::new().unwrap();
        assert!(!take_voice(t.path()).unwrap());
        create_dir_all(t.path().join("orca/voice/parakeet-v3")).unwrap();
        write(t.path().join("orca/keep.txt"), "x").unwrap();
        assert!(take_voice(t.path()).unwrap());
        assert!(t.path().join("yeacrew/voice/parakeet-v3").is_dir() && t.path().join("orca/keep.txt").exists());
        assert!(!take_voice(t.path()).unwrap());
    }
}
