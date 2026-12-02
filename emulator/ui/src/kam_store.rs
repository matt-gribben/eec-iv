//! Keep-Alive Memory between launches: a car's module keeps its KAM (and an 8065 its register
//! file) while the battery stays connected, so what the module learned on one drive is there on
//! the next. The app saves the kept bytes ([`crate::machine::Machine::kam_bytes`]) when it quits or
//! another image replaces this one, and puts them back when the same image (strategy and
//! calibration) opens again. Clear KAM deletes the file: the battery disconnected.
//!
//! One file per image in the `kam` folder beside the settings file (`EEC_UI_SETTINGS`'s folder,
//! else the app's folder): `<strategy>-<calibration>.kam`, the format line `kam/1`, then the bytes
//! as hex on one line.

use std::path::{Path, PathBuf};

/// The format line.
const FORMAT: &str = "kam/1";
/// The largest file read (an 8065 keeps under 8 KB: hex doubles it).
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// The folder the files live in, or `None` without a settings location. Under test, only with
/// `EEC_UI_SETTINGS` set, so no test reads or writes the user's own.
pub fn dir() -> Option<PathBuf> {
    if cfg!(test) && std::env::var_os("EEC_UI_SETTINGS").is_none() {
        return None;
    }
    Some(crate::settings::path()?.parent()?.join("kam"))
}

/// The file for image `key` in `dir`; `None` for a key that is not a plain file name.
fn file(dir: &Path, key: &str) -> Option<PathBuf> {
    let plain = !key.is_empty() && key.len() <= 128 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    plain.then(|| dir.join(format!("{key}.kam")))
}

/// The bytes saved for `key`, or `None` with no file or one that does not read as this format.
pub fn load(key: &str) -> Option<Vec<u8>> {
    load_in(&dir()?, key)
}

fn load_in(dir: &Path, key: &str) -> Option<Vec<u8>> {
    let path = file(dir, key)?;
    if std::fs::metadata(&path).ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    parse(&std::fs::read_to_string(&path).ok()?)
}

/// The file's text as bytes: the format line, then hex digit pairs.
fn parse(text: &str) -> Option<Vec<u8>> {
    let mut lines = text.lines();
    if lines.next()?.trim() != FORMAT {
        return None;
    }
    let hex: String = lines.next()?.chars().filter(|c| !c.is_whitespace()).collect();
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect()
}

fn format(bytes: &[u8]) -> String {
    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    format!("{FORMAT}\n{hex}\n")
}

/// Saves `bytes` for `key` (written beside and renamed over, so a quit mid-write leaves the old
/// file); the reason when it could not.
pub fn save(key: &str, bytes: &[u8]) -> Result<(), String> {
    let Some(dir) = dir() else { return Ok(()) };
    save_in(&dir, key, bytes)
}

fn save_in(dir: &Path, key: &str, bytes: &[u8]) -> Result<(), String> {
    let path = file(dir, key).ok_or_else(|| format!("not a file name: {key}"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = path.with_extension("kam.tmp");
    std::fs::write(&tmp, format(bytes)).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Deletes what is saved for `key` (nothing saved is not an error).
pub fn clear(key: &str) -> Result<(), String> {
    let Some(dir) = dir() else { return Ok(()) };
    clear_in(&dir, key)
}

fn clear_in(dir: &Path, key: &str) -> Result<(), String> {
    let Some(path) = file(dir, key) else { return Ok(()) };
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{clear_in, file, load_in, parse, save_in};

    /// Saved bytes read back as they were; a cleared image has nothing saved; a file in another
    /// format or with a broken hex line reads as nothing; a key that is not a plain name is never
    /// a path.
    #[test]
    fn kept_memory_round_trips_and_clears() {
        let dir = std::env::temp_dir().join(format!("eec-kam-test-{}", std::process::id()));
        let key = "v4-7e0aa9cc7544d2ae-c552c8d9d5a7dbd1";
        let bytes: Vec<u8> = (0..2218u32).map(|i| (i * 7) as u8).collect();
        save_in(&dir, key, &bytes).unwrap();
        assert_eq!(load_in(&dir, key), Some(bytes.clone()));
        save_in(&dir, key, &bytes[..10]).unwrap();
        assert_eq!(load_in(&dir, key), Some(bytes[..10].to_vec()), "a new save replaces the old");
        clear_in(&dir, key).unwrap();
        assert_eq!(load_in(&dir, key), None);
        clear_in(&dir, key).unwrap();
        assert_eq!(parse("kam/2\n00\n"), None);
        assert_eq!(parse("kam/1\n0G\n"), None);
        assert_eq!(parse("kam/1\n001\n"), None);
        assert_eq!(parse("kam/1\n00 FF\n"), Some(vec![0x00, 0xFF]));
        assert!(file(&dir, "../settings").is_none() && file(&dir, "").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
