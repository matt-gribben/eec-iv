//! The UI settings remembered across launches (the theme), in a small `key = value` file:
//! `EEC_UI_SETTINGS` if set, else `ui-settings` in the app's folder beside the routines
//! (`~/Library/Application Support/eec-emu` on macOS, `$XDG_DATA_HOME/eec-emu` elsewhere).

use crate::theme::ThemeKind;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeKind,
}

/// The settings file, or `None` without a home folder.
pub fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("EEC_UI_SETTINGS") {
        return Some(PathBuf::from(p));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from)
    };
    Some(base.join("eec-emu").join("ui-settings"))
}

/// The saved settings; the defaults when there is no file or a value is not known.
pub fn load() -> Settings {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map_or_else(Settings::default, |t| parse(&t))
}

/// Saves `s`, creating the folder. Failures are ignored: the setting then lasts this session.
pub fn save(s: &Settings) {
    if let Some(p) = path() {
        let _ = write(&p, s);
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
    use super::{Settings, format, parse, write};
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
}
