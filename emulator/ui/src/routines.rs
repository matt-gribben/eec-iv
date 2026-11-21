//! The routine library: the built-ins shipped in the binary (`eec_emu::routine::BUILTIN`) and the
//! user's own, saved as `.routine` files in the app's data folder. GPUI-free and unit-tested.

use crate::machine::io_cause;
use eec_emu::routine::BUILTIN;
use std::path::{Path, PathBuf};

/// What a new routine starts as.
pub const TEMPLATE: &str = "name Untitled
ambient 20
warmup 1
engine-temp 88
start
wait 5
expect rpm 600..950
";

pub struct Entry {
    pub name: String,
    pub text: String,
    /// Saved file; `None` for a built-in.
    pub path: Option<PathBuf>,
}

impl Entry {
    pub fn builtin(&self) -> bool {
        self.path.is_none()
    }
}

pub struct Library {
    /// Built-ins first, then the user's routines by file name.
    pub entries: Vec<Entry>,
    /// Where the user's routines live (`None` if no home folder could be found).
    pub dir: Option<PathBuf>,
}

/// The folder for the user's routines: `EEC_ROUTINES_DIR` if set, else
/// `~/Library/Application Support/eec-emu/routines` on macOS and
/// `$XDG_DATA_HOME/eec-emu/routines` (or `~/.local/share/...`) elsewhere.
pub fn user_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("EEC_ROUTINES_DIR") {
        return Some(PathBuf::from(d));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from)
    };
    Some(base.join("eec-emu").join("routines"))
}

/// The routine's `name` line, or `fallback`.
pub fn name_of(text: &str, fallback: &str) -> String {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .find_map(|l| l.strip_prefix("name ").map(|n| n.trim().to_string()))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// A file name from a routine name: lower case, letters and digits, hyphens between words.
fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() { "routine".into() } else { s }
}

/// The built-in routine shipped as `file` (`koeo.routine`): its index in a [`Library`] (built-ins
/// come first, in this order) and its text.
pub fn builtin_file(file: &str) -> Option<(usize, &'static str)> {
    BUILTIN.iter().position(|(f, _)| *f == file).map(|i| (i, BUILTIN[i].1))
}

impl Library {
    pub fn load(dir: Option<PathBuf>) -> Library {
        let mut entries: Vec<Entry> = BUILTIN
            .iter()
            .map(|(file, text)| Entry { name: name_of(text, file), text: text.to_string(), path: None })
            .collect();
        if let Some(d) = &dir {
            let mut files: Vec<PathBuf> = std::fs::read_dir(d)
                .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "routine")).collect())
                .unwrap_or_default();
            files.sort();
            for p in files {
                if let Ok(text) = std::fs::read_to_string(&p) {
                    let stem = p.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                    entries.push(Entry { name: name_of(&text, &stem), text, path: Some(p) });
                }
            }
        }
        Library { entries, dir }
    }

    /// Saves `text`: over entry `index` if it is the user's, otherwise (a built-in, or a new
    /// routine) as a new file named after its `name` line. Returns the saved entry's index.
    pub fn save(&mut self, index: Option<usize>, text: &str) -> Result<usize, String> {
        let name = name_of(text, "Untitled");
        if let Some(i) = index
            && let Some(path) = self.entries.get(i).and_then(|e| e.path.clone())
        {
            write(&path, text)?;
            let e = &mut self.entries[i];
            e.text = text.to_string();
            e.name = name;
            return Ok(i);
        }
        let dir = self.dir.clone().ok_or("Can't save: no home folder")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Can't create folder: {}", io_cause(&e)))?;
        let base = slug(&name);
        let path = (1..)
            .map(|n| dir.join(if n == 1 { format!("{base}.routine") } else { format!("{base}-{n}.routine") }))
            .find(|p| !p.exists())
            .expect("an unused name");
        write(&path, text)?;
        self.entries.push(Entry { name, text: text.to_string(), path: Some(path) });
        Ok(self.entries.len() - 1)
    }

    /// Deletes the user's routine `index` (built-ins cannot be deleted).
    pub fn delete(&mut self, index: usize) -> Result<(), String> {
        let path = self.entries.get(index).and_then(|e| e.path.clone()).ok_or("Can't delete a built-in routine")?;
        std::fs::remove_file(&path).map_err(|e| format!("Can't delete {}: {}", file_name(&path), io_cause(&e)))?;
        self.entries.remove(index);
        Ok(())
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("Can't save {}: {}", file_name(path), io_cause(&e)))
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |f| f.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("eec-ui-routines-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn names_and_slugs() {
        assert_eq!(name_of("# c\nname  City drive  # x\nstart", "f"), "City drive");
        assert_eq!(name_of("start", "file"), "file");
        assert_eq!(slug("My WOT pull (2nd)!"), "my-wot-pull-2nd");
        assert_eq!(slug("  ***  "), "routine");
    }

    /// The built-ins' descriptions, shown in the editor, follow the UI text rules (§8): one
    /// short line, no hedge, no strategy name, no `0x` hex, no trailing period.
    #[test]
    fn builtin_descriptions_follow_the_text_rules() {
        for (file, text) in BUILTIN {
            let r = eec_emu::routine::parse(text).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            let a = r.about.as_str();
            assert_eq!(text.lines().filter(|l| l.starts_with("about")).count(), 1, "{file}: one line");
            assert!(!a.is_empty() && a.len() <= 100, "{file}: {a}");
            let words: Vec<&str> = a.split(|c: char| !c.is_alphanumeric()).collect();
            for bad in ["about", "A9L", "GUFB", "TFI", "EDIS", "bench"] {
                assert!(!words.contains(&bad), "{file}: {bad:?} in {a:?}");
            }
            assert!(!words.iter().any(|w| w.starts_with("0x")) && !a.ends_with('.'), "{file}: {a:?}");
        }
    }

    #[test]
    fn builtins_are_listed_first_and_cannot_be_deleted() {
        let mut lib = Library::load(None);
        assert_eq!(lib.entries.len(), BUILTIN.len());
        assert!(lib.entries.iter().all(Entry::builtin));
        assert!(lib.entries.iter().any(|e| e.name == "City drive"));
        assert!(lib.delete(0).is_err());
        assert!(lib.save(Some(0), "name X\n").is_err(), "no folder to save into");
    }

    #[test]
    fn save_new_overwrite_copy_and_delete() {
        let dir = temp_dir("lib");
        let mut lib = Library::load(Some(dir.clone()));
        let n = lib.entries.len();
        // A new routine is saved under its name.
        let i = lib.save(None, "name Track day\nstart\n").unwrap();
        assert_eq!((i, lib.entries[i].name.as_str()), (n, "Track day"));
        assert!(dir.join("track-day.routine").is_file());
        // Saving it again overwrites the same file.
        assert_eq!(lib.save(Some(i), "name Track day 2\nstart\nwait 1\n").unwrap(), i);
        assert_eq!(std::fs::read_to_string(dir.join("track-day.routine")).unwrap(), "name Track day 2\nstart\nwait 1\n");
        // Saving a built-in makes a copy; the built-in is untouched.
        let builtin_text = lib.entries[0].text.clone();
        let j = lib.save(Some(0), "name Track day\nstop\n").unwrap();
        assert_eq!(j, n + 1);
        assert!(dir.join("track-day-2.routine").is_file(), "a free name");
        assert_eq!(lib.entries[0].text, builtin_text);
        // A fresh load finds both; delete removes the file.
        let lib2 = Library::load(Some(dir.clone()));
        assert_eq!(lib2.entries.len(), n + 2);
        lib.delete(i).unwrap();
        assert!(!dir.join("track-day.routine").exists());
        assert_eq!(lib.entries.len(), n + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
