//! The UI settings remembered across launches (the theme, the cluster look, the units, the bottom panel's height,
//! the library folders of ledgers), in a small `key = value` file:
//! `EEC_UI_SETTINGS` if set, else `ui-settings` in the app's folder beside the routines
//! (`~/Library/Application Support/eec-emu` on macOS, `$XDG_DATA_HOME/eec-emu` elsewhere).

use crate::cluster::ClusterKind;
use crate::theme::ThemeKind;
use crate::units::UnitSystem;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: ThemeKind,
    /// The Dashboard's cluster look (View > Cluster).
    pub cluster: ClusterKind,
    /// The display units (View > Units).
    pub units: UnitSystem,
    /// The bottom panel's height, px (clamped to the window when it is laid out).
    pub bottom: f32,
    /// The library folders: folders of strategy folders whose ledgers the app reads when it
    /// starts, in the order given (one `library = <path>` line each).
    pub library: Vec<PathBuf>,
    /// The main window's tab strip, in order, by name (`tabs = Emulator, Hex, ...`); empty for
    /// the built-in order (workspace-tabs.md W2).
    pub tabs: Vec<String>,
    /// The tabs torn off into windows of their own, with each window's bounds (x, y, width,
    /// height, screen points): one `torn = <name> x y w h` line each.
    pub torn: Vec<(String, [f32; 4])>,
}

/// The bottom panel's height before the user drags the split: 300 px, and the Vehicle tab's
/// start-phase strip under its header, so the engine's controls stay above the fold.
pub const BOTTOM_DEFAULT: f32 = 300.0 + crate::panels::engine::PHASE_ROW_H + crate::panels::engine::PLANT_FILES_H;

impl Default for Settings {
    fn default() -> Settings {
        Settings { theme: ThemeKind::default(), cluster: ClusterKind::default(), units: UnitSystem::default(), bottom: BOTTOM_DEFAULT, library: Vec::new(), tabs: Vec::new(), torn: Vec::new() }
    }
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
    Some(eec_emu::library::app_dir(env)?.join("ui-settings"))
}

/// The saved settings; the defaults when there is no file or a value is not known.
pub fn load() -> Settings {
    load_from(path().as_deref())
}

fn load_from(p: Option<&Path>) -> Settings {
    p.and_then(|p| eec_emu::bounded::read_text(p, eec_emu::bounded::MAX_TEXT_BYTES).ok()).map_or_else(Settings::default, |t| parse(&t))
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
        match k.trim() {
            "theme" => s.theme = ThemeKind::from_key(v.trim()).unwrap_or_default(),
            "cluster" => s.cluster = ClusterKind::from_key(v.trim()).unwrap_or_default(),
            "units" => s.units = UnitSystem::from_key(v.trim()).unwrap_or_default(),
            "bottom" => {
                if let Some(h) = v.trim().parse::<f32>().ok().filter(|h| h.is_finite() && *h > 0.0) {
                    s.bottom = h;
                }
            }
            "tabs" => s.tabs = v.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
            "torn" => {
                let mut f = v.split_whitespace();
                let name = f.next().unwrap_or_default().to_string();
                let n: Vec<f32> = f.filter_map(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).collect();
                if let (false, &[x, y, w, h]) = (name.is_empty(), n.as_slice())
                    && w > 0.0
                    && h > 0.0
                    && !s.torn.iter().any(|(t, _)| *t == name)
                {
                    s.torn.push((name, [x, y, w, h]));
                }
            }
            "library" => {
                let p = PathBuf::from(v.trim());
                if !v.trim().is_empty() && !s.library.contains(&p) {
                    s.library.push(p);
                }
            }
            _ => {}
        }
    }
    s
}

pub fn format(s: &Settings) -> String {
    let mut out = format!("theme = {}\ncluster = {}\nunits = {}\nbottom = {}\n", s.theme.key(), s.cluster.key(), s.units.key(), s.bottom.round());
    for p in &s.library {
        out += &format!("library = {}\n", p.display());
    }
    if !s.tabs.is_empty() {
        out += &format!("tabs = {}\n", s.tabs.join(", "));
    }
    for (name, [x, y, w, h]) in &s.torn {
        out += &format!("torn = {name} {} {} {} {}\n", x.round(), y.round(), w.round(), h.round());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Settings, format, load_from, parse, path_in, save_to, write};
    use std::ffi::OsString;
    use std::path::PathBuf;
    use crate::theme::ThemeKind;

    /// The tab order and the torn-off windows round-trip; a torn line that does not parse is
    /// dropped, and a tab named twice keeps its first window.
    #[test]
    fn tabs_and_torn_windows_round_trip() {
        let s = Settings { tabs: vec!["Hex".into(), "Emulator".into()], torn: vec![("Instruments".into(), [10.0, 20.0, 1240.0, 760.0])], ..Settings::default() };
        assert_eq!(parse(&format(&s)), s);
        let p = parse("torn = Hex 1 2 3\ntorn = Hex 1 2 3 4\ntorn = Hex 5 6 7 8\ntorn = Authoring 0 0 0 10\n");
        assert_eq!(p.torn, vec![("Hex".to_string(), [1.0, 2.0, 3.0, 4.0])]);
        assert!(parse("theme = retro\n").tabs.is_empty(), "an older file keeps the built-in order");
    }

    #[test]
    fn theme_round_trips_and_unknown_values_fall_back() {
        for theme in ThemeKind::ALL {
            assert_eq!(parse(&format(&Settings { theme, ..Settings::default() })).theme, theme);
        }
        assert_eq!(parse("theme = retro\n").theme, ThemeKind::Retro);
        assert_eq!(parse("  theme=retro  \nother = 1\n").theme, ThemeKind::Retro);
        assert_eq!(parse("theme = beige\n").theme, ThemeKind::Modern);
        assert_eq!(parse("").theme, ThemeKind::Modern);
    }

    /// The cluster look round-trips, and an older file or an unknown word gives Standard.
    #[test]
    fn cluster_round_trips_and_unknown_values_fall_back() {
        use crate::cluster::ClusterKind;
        for cluster in ClusterKind::ALL {
            assert_eq!(parse(&format(&Settings { cluster, ..Settings::default() })).cluster, cluster);
        }
        assert_eq!(parse("theme = retro\n").cluster, ClusterKind::Standard);
        assert_eq!(parse("cluster = beige\n").cluster, ClusterKind::Standard);
        assert_eq!(parse("cluster = classic\n").cluster, ClusterKind::Classic);
    }

    /// The units round-trip, and an older file or an unknown word gives Imperial.
    #[test]
    fn units_round_trip_and_unknown_values_fall_back() {
        use crate::units::UnitSystem;
        for units in UnitSystem::ALL {
            assert_eq!(parse(&format(&Settings { units, ..Settings::default() })).units, units);
        }
        assert_eq!(parse("theme = retro\n").units, UnitSystem::Imperial);
        assert_eq!(parse("units = furlongs\n").units, UnitSystem::Imperial);
        assert_eq!(parse("units = uk\n").units, UnitSystem::Uk);
    }

    /// The bottom panel's height is kept with the theme, and a bad value falls back.
    #[test]
    fn bottom_height_round_trips() {
        let s = Settings { theme: ThemeKind::Retro, bottom: 412.0, ..Settings::default() };
        assert_eq!(parse(&format(&s)), s);
        assert_eq!(parse("theme = retro\n").bottom, super::BOTTOM_DEFAULT, "an older file keeps the default");
        for bad in ["bottom = x", "bottom = -5", "bottom = NaN", "bottom = inf"] {
            assert_eq!(parse(bad).bottom, super::BOTTOM_DEFAULT, "{bad}");
        }
    }

    /// The library folders round-trip in order, a repeated folder is kept once, and an older
    /// file has none.
    #[test]
    fn library_folders_round_trip() {
        let s = Settings { library: vec![PathBuf::from("/a/ledgers"), PathBuf::from("/b/with space/ledgers")], ..Settings::default() };
        assert_eq!(parse(&format(&s)), s);
        assert_eq!(parse("theme = retro\n").library, Vec::<PathBuf>::new());
        assert_eq!(parse("library = /x\nlibrary = /x\nlibrary =  \n").library, vec![PathBuf::from("/x")]);
    }

    #[test]
    fn saved_settings_are_read_back() {
        let dir = std::env::temp_dir().join(format!("eec-ui-settings-{}", std::process::id()));
        let p = dir.join("nested").join("ui-settings");
        write(&p, &Settings { theme: ThemeKind::Retro, ..Settings::default() }).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&p).unwrap()).theme, ThemeKind::Retro);
        write(&p, &Settings { theme: ThemeKind::Modern, ..Settings::default() }).unwrap();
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
        save_to(p.as_deref(), &Settings { theme: ThemeKind::Retro, ..Settings::default() });
        assert!(file.is_file(), "save wrote the named file");
        assert_eq!(load_from(p.as_deref()).theme, ThemeKind::Retro);
        save_to(p.as_deref(), &Settings { theme: ThemeKind::Modern, ..Settings::default() });
        assert_eq!(load_from(p.as_deref()).theme, ThemeKind::Modern);
        let _ = std::fs::remove_dir_all(dir);
    }
}
