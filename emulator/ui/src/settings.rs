//! The UI settings remembered across launches (the theme), in a small `key = value` file:
//! `EEC_UI_SETTINGS` if set, else `ui-settings` in the app's folder beside the routines
//! (`~/Library/Application Support/eec-emu` on macOS, `$XDG_DATA_HOME/eec-emu` elsewhere).

use crate::theme::ThemeKind;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeKind,
}

/// The settings file, or `None` without a home folder.
pub fn path() -> Option<PathBuf> {
    path_in(|k| std::env::var_os(k))
}

/// [`path`] with the environment given as a lookup (tests pass their own).
fn path_in(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(p) = env("EEC_UI_SETTINGS") {
        return Some(PathBuf::from(p));
    }
    let home = PathBuf::from(env("HOME")?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from)
    };
    Some(base.join("eec-emu").join("ui-settings"))
}

/// The saved settings; the defaults when there is no file or a value is not known.
pub fn load() -> Settings {
    load_from(path().as_deref())
}

fn load_from(p: Option<&Path>) -> Settings {
    p.and_then(|p| std::fs::read_to_string(p).ok()).map_or_else(Settings::default, |t| parse(&t))
}

/// Saves `s`, creating the folder. Failures are ignored: the setting then lasts this session.
pub fn save(s: &Settings) {
    save_to(path().as_deref(), s);
}

fn save_to(p: Option<&Path>, s: &Settings) {
    if let Some(p) = p {
        let _ = write(p, s);
    }
}

fn write(p: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(p, format(s))
}

pub fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        if k.trim() == "theme" {
            s.theme = ThemeKind::from_key(v.trim()).unwrap_or_default();
        }
    }
    s
}

pub fn format(s: &Settings) -> String {
    format!("theme = {}\n", s.theme.key())
}

#[cfg(test)]
mod tests {
    use super::{Settings, format, load_from, parse, path_in, save_to, write};
    use std::ffi::OsString;
    use std::path::PathBuf;
    use crate::theme::ThemeKind;

    #[test]
    fn theme_round_trips_and_unknown_values_fall_back() {
        for theme in ThemeKind::ALL {
            assert_eq!(parse(&format(&Settings { theme })).theme, theme);
        }
        assert_eq!(parse("theme = retro\n").theme, ThemeKind::Retro);
        assert_eq!(parse("  theme=retro  \nother = 1\n").theme, ThemeKind::Retro);
        assert_eq!(parse("theme = beige\n").theme, ThemeKind::Modern);
        assert_eq!(parse("").theme, ThemeKind::Modern);
    }

    #[test]
    fn saved_settings_are_read_back() {
        let dir = std::env::temp_dir().join(format!("eec-ui-settings-{}", std::process::id()));
        let p = dir.join("nested").join("ui-settings");
        write(&p, &Settings { theme: ThemeKind::Retro }).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&p).unwrap()).theme, ThemeKind::Retro);
        write(&p, &Settings { theme: ThemeKind::Modern }).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&p).unwrap()).theme, ThemeKind::Modern);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `EEC_UI_SETTINGS` names the file outright (the screenshot harness relies on it, so the
    /// user's own file is never touched); without it the file is in the app's folder under HOME.
    /// What `save` writes there, `load` reads back.
    #[test]
    fn the_settings_variable_overrides_the_home_folder() {
        let dir = std::env::temp_dir().join(format!("eec-ui-settings-env-{}", std::process::id()));
        let file = dir.join("given").join("settings");
        let env = |vars: Vec<(&'static str, OsString)>| move |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        let p = path_in(env(vec![("EEC_UI_SETTINGS", file.clone().into()), ("HOME", "/nonexistent-home".into())]));
        assert_eq!(p.as_deref(), Some(file.as_path()));
        let home = path_in(env(vec![("HOME", "/h".into()), ("XDG_DATA_HOME", "/x".into())])).unwrap();
        let want = if cfg!(target_os = "macos") { "/h/Library/Application Support/eec-emu/ui-settings" } else { "/x/eec-emu/ui-settings" };
        assert_eq!(home, PathBuf::from(want));
        assert_eq!(path_in(env(vec![])), None);

        assert_eq!(load_from(p.as_deref()).theme, ThemeKind::Modern, "no file yet: the defaults");
        save_to(p.as_deref(), &Settings { theme: ThemeKind::Retro });
        assert!(file.is_file(), "save wrote the named file");
        assert_eq!(load_from(p.as_deref()).theme, ThemeKind::Retro);
        save_to(p.as_deref(), &Settings { theme: ThemeKind::Modern });
        assert_eq!(load_from(p.as_deref()).theme, ThemeKind::Modern);
        let _ = std::fs::remove_dir_all(dir);
    }
}
