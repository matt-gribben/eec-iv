//! The native menu bar (spec L10): the app menu, File, Run, View and Window. Every item runs an
//! action, so an item shows the action's key binding and does what the key does. The bar is set
//! again whenever a check mark or an enabled state in it changes ([`MenuState`]).

use crate::app::*;
use crate::cluster::ClusterKind;
use crate::machine::BreakOn;
use crate::run_loop::Speed;
use crate::theme::ThemeKind;
use crate::units::UnitSystem;
use gpui_kit::*;

/// What the menus show besides their fixed items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    pub has_rom: bool,
    /// The image differs from its file (File > Save).
    pub unsaved: bool,
    pub can_key_cycle: bool,
    /// The strategy has KAM to clear (a key-cycle profile) and a ROM is open.
    pub can_clear_kam: bool,
    /// The key may go to Off and Acc (the key-cycle profile, no routine running).
    pub can_key_off: bool,
    /// The key may go to On (a ROM, no routine running).
    pub can_key_on: bool,
    /// The key may go to Start (the engine profile and vehicle, no routine running).
    pub can_crank: bool,
    pub speed: Speed,
    pub break_on: BreakOn,
    pub trace: bool,
    /// View > Coverage: the disassembly shows how often each instruction ran.
    pub coverage: bool,
    pub theme: ThemeKind,
    /// The Dashboard's cluster look.
    pub cluster: ClusterKind,
    pub units: UnitSystem,
    /// The library folders' names, in order (File > Library Folders: one item each, which
    /// removes it).
    pub library: Vec<String>,
    /// The tabs torn off into windows of their own: (index in `ViewTab::ALL`, name), one
    /// Window > Dock item each.
    pub torn: Vec<(usize, &'static str)>,
}

/// The menu bar for `s`. The first menu is the application menu.
pub fn menus(s: &MenuState) -> Vec<Menu> {
    fn item(name: &'static str, action: impl Action) -> MenuItem {
        MenuItem::action(name, action)
    }
    let speed = |label: &'static str, action: Box<dyn Action>, v: Speed| MenuItem::Action { name: label.into(), action, os_action: None, checked: s.speed == v, disabled: false };
    vec![
        Menu::new("EEC-IV").items([item("Quit", Quit)]),
        Menu::new("File").items([
            item("Open ROM…", OpenRom),
            item("Save", Save).disabled(!s.has_rom || !s.unsaved),
            item("Save As…", SaveAs).disabled(!s.has_rom),
            MenuItem::separator(),
            item("Add Library Folder…", AddLibraryFolder),
            MenuItem::submenu(Menu::new("Library Folders").items(s.library.iter().enumerate().map(|(i, name)| MenuItem::action(name.clone(), RemoveLibraryFolder(i))))),
            MenuItem::separator(),
            item("Close window", CloseWindow),
        ]),
        Menu::new("Run").items([
            item("Run/Pause", RunPause).disabled(!s.has_rom),
            item("Step", StepOnce).disabled(!s.has_rom),
            item("Step over", StepOver).disabled(!s.has_rom),
            item("Step out", StepOut).disabled(!s.has_rom),
            item("Reset", ResetMachine).disabled(!s.has_rom),
            item("Key cycle", KeyCycle).disabled(!s.can_key_cycle),
            item("Clear KAM", ClearKam).disabled(!s.can_clear_kam),
            MenuItem::separator(),
            item("Key off", KeyOff).disabled(!s.can_key_off),
            item("Key acc", KeyAcc).disabled(!s.can_key_off),
            item("Key on", KeyOn).disabled(!s.can_key_on),
            item("Crank (hold)", CrankHold).disabled(!s.can_crank),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new("Speed").items([
                speed(Speed::X1.label(), Box::new(SpeedX1), Speed::X1),
                speed(Speed::X10.label(), Box::new(SpeedX10), Speed::X10),
                speed(Speed::Max.label(), Box::new(SpeedMax), Speed::Max),
            ])),
            MenuItem::submenu(Menu::new("Break on").items([
                item("Breakpoints", BreakOnBreakpoints).checked(s.break_on.breakpoints),
                item("Watchpoints", BreakOnWatchpoints).checked(s.break_on.watchpoints),
                item("Illegal", BreakOnIllegal).checked(s.break_on.illegal),
                item("Watchdog", BreakOnWatchdog).checked(s.break_on.watchdog),
            ])),
            item("Record trace", ToggleTrace).checked(s.trace),
        ]),
        Menu::new("View").items([
            item("Memory", ShowMemory),
            item("HSO log", ShowHsoLog),
            item("Trace", ShowTrace),
            item("Vehicle", ShowVehicle),
            item("Routines", ShowRoutines),
            MenuItem::separator(),
            item("State", ShowState),
            item("Inputs", ShowInputs),
            item("Codes", ShowCodes),
            MenuItem::separator(),
            item("Go to address", GoToAddress).disabled(!s.has_rom),
            item("Toggle breakpoint", ToggleBreakpoint).disabled(!s.has_rom),
            MenuItem::separator(),
            item("Instruments", OpenInstruments).disabled(!s.has_rom),
            item("Hex", OpenHex).disabled(!s.has_rom),
            item("Authoring", OpenAuthoring).disabled(!s.has_rom),
            item("Program", OpenProgram).disabled(!s.has_rom),
            item("Coverage", ToggleCoverage).checked(s.coverage).disabled(!s.has_rom),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new("Theme").items([
                item("Modern", ThemeModern).checked(s.theme == ThemeKind::Modern),
                item("Retro", ThemeRetro).checked(s.theme == ThemeKind::Retro),
            ])),
            MenuItem::submenu(Menu::new("Cluster").items([
                item("Standard", ClusterStandard).checked(s.cluster == ClusterKind::Standard),
                item("Sport", ClusterSport).checked(s.cluster == ClusterKind::Sport),
                item("Digital", ClusterDigital).checked(s.cluster == ClusterKind::Digital),
                item("Classic", ClusterClassic).checked(s.cluster == ClusterKind::Classic),
            ])),
            MenuItem::submenu(Menu::new("Units").items([
                item("Imperial", UnitsImperial).checked(s.units == UnitSystem::Imperial),
                item("Metric", UnitsMetric).checked(s.units == UnitSystem::Metric),
                item("UK", UnitsUk).checked(s.units == UnitSystem::Uk),
            ])),
        ]),
        Menu::new("Window").items([item("Minimize", Minimize), item("Zoom", Zoom)].into_iter().chain(s.torn.iter().map(|&(i, name)| MenuItem::action(format!("Dock {name}"), crate::app::DockTab(i))))),
    ]
}

#[cfg(test)]
mod tests {
    use super::{MenuState, menus};
    use crate::app::key_bindings;
    use crate::machine::BreakOn;
    use crate::run_loop::Speed;
    use crate::theme::ThemeKind;
    use crate::units::UnitSystem;
    use gpui_kit::{Keymap, Keystroke, Menu, MenuItem};

    /// Every action item of `menu` (submenus included) as (path, item).
    fn items<'a>(menu: &'a Menu, path: &str, out: &mut Vec<(String, &'a MenuItem)>) {
        for it in &menu.items {
            match it {
                MenuItem::Action { name, .. } => out.push((format!("{path} > {name}"), it)),
                MenuItem::Submenu(m) => items(m, &format!("{path} > {}", m.name), out),
                _ => {}
            }
        }
    }

    fn state() -> MenuState {
        MenuState { has_rom: true, unsaved: true, can_key_cycle: true, can_clear_kam: true, can_key_off: true, can_key_on: true, can_crank: true, speed: Speed::X10, break_on: BreakOn { breakpoints: true, illegal: false, watchdog: true, ..BreakOn::default() }, trace: true, coverage: false, theme: ThemeKind::Retro, cluster: crate::cluster::ClusterKind::Digital, units: UnitSystem::Uk, library: vec!["ledgers".into(), "mine".into()], torn: Vec::new() }
    }

    /// L10: the menus as the spec lists them, each item with the binding the spec gives it. macOS
    /// shows an action's first binding in the menu (no `EecUi` context matches there) and the
    /// tooltips its last: both are checked.
    #[test]
    fn every_menu_item_shows_its_binding() {
        let want: &[(&str, Option<&str>)] = &[
            ("EEC-IV > Quit", Some("cmd-q")),
            ("File > Open ROM…", Some("cmd-o")),
            ("File > Save", Some("cmd-s")),
            ("File > Save As…", Some("cmd-shift-s")),
            ("File > Add Library Folder…", None),
            ("File > Library Folders > ledgers", None),
            ("File > Library Folders > mine", None),
            ("File > Close window", Some("cmd-w")),
            ("Run > Run/Pause", Some("space")),
            ("Run > Step", Some("f10")),
            ("Run > Step over", Some("shift-f10")),
            ("Run > Step out", Some("shift-f11")),
            ("Run > Reset", Some("cmd-r")),
            ("Run > Key cycle", Some("cmd-k")),
            ("Run > Clear KAM", None),
            ("Run > Key off", None),
            ("Run > Key acc", None),
            ("Run > Key on", None),
            ("Run > Crank (hold)", None),
            ("Run > Speed > 1x", Some("ctrl-1")),
            ("Run > Speed > 10x", Some("ctrl-2")),
            ("Run > Speed > Max", Some("ctrl-3")),
            ("Run > Break on > Breakpoints", None),
            ("Run > Break on > Watchpoints", None),
            ("Run > Break on > Illegal", None),
            ("Run > Break on > Watchdog", None),
            ("Run > Record trace", None),
            ("View > Memory", Some("cmd-1")),
            ("View > HSO log", Some("cmd-2")),
            ("View > Trace", Some("cmd-3")),
            ("View > Vehicle", Some("cmd-4")),
            ("View > Routines", Some("cmd-5")),
            ("View > State", Some("alt-cmd-1")),
            ("View > Inputs", Some("alt-cmd-2")),
            ("View > Codes", Some("alt-cmd-3")),
            ("View > Go to address", Some("cmd-l")),
            ("View > Toggle breakpoint", Some("f9")),
            ("View > Instruments", Some("cmd-i")),
            ("View > Hex", Some("cmd-shift-h")),
            ("View > Authoring", None),
            ("View > Program", None),
            ("View > Coverage", None),
            ("View > Theme > Modern", None),
            ("View > Theme > Retro", None),
            ("View > Cluster > Standard", None),
            ("View > Cluster > Sport", None),
            ("View > Cluster > Digital", None),
            ("View > Cluster > Classic", None),
            ("View > Units > Imperial", None),
            ("View > Units > Metric", None),
            ("View > Units > UK", None),
            ("Window > Minimize", Some("cmd-m")),
            ("Window > Zoom", None),
        ];
        let keymap = Keymap::new(key_bindings());
        let bar = menus(&state());
        assert_eq!(bar.iter().map(|m| m.name.to_string()).collect::<Vec<_>>(), ["EEC-IV", "File", "Run", "View", "Window"]);
        let mut all = Vec::new();
        for m in &bar {
            items(m, &m.name, &mut all);
        }
        assert_eq!(all.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), want.iter().map(|(p, _)| *p).collect::<Vec<_>>());
        for ((path, it), (_, key)) in all.iter().zip(want) {
            let MenuItem::Action { action, .. } = it else { unreachable!() };
            let bindings: Vec<_> = keymap.bindings_for_action(action.as_ref()).collect();
            let first = bindings.first().map(|b| b.keystrokes()[0].inner().clone());
            let last = bindings.last().map(|b| b.keystrokes()[0].inner().clone());
            let want_key = key.map(|k| Keystroke::parse(k).expect("keystroke"));
            assert_eq!(first, want_key, "{path}: the menu's binding");
            assert_eq!(last, want_key, "{path}: the tooltip's binding");
        }
    }

    /// The key's items, which run what the key controls do, have definitions (`menu.NAME`).
    #[test]
    fn key_items_have_definitions() {
        let bar = menus(&state());
        let run = bar.iter().find(|m| m.name.as_ref() == "Run").expect("Run");
        let mut all = Vec::new();
        items(run, "Run", &mut all);
        let keys: Vec<_> = all.iter().filter_map(|(p, _)| p.strip_prefix("Run > ")).filter(|n| n.starts_with("Key ") || n.starts_with("Crank")).collect();
        assert_eq!(keys, ["Key cycle", "Key off", "Key acc", "Key on", "Crank (hold)"]);
        for name in &keys[1..] {
            assert!(crate::glossary::def(&format!("menu.{name}")).is_some(), "{name}");
        }
    }

    /// The library items have definitions, and each folder's item removes that folder.
    #[test]
    fn library_items_name_their_folders() {
        for name in ["Add Library Folder…", "Library Folders"] {
            assert!(crate::glossary::def(&format!("menu.{name}")).is_some(), "{name}");
        }
        let bar = menus(&state());
        let file = bar.iter().find(|m| m.name.as_ref() == "File").expect("File");
        let Some(MenuItem::Submenu(lib)) = file.items.iter().find(|i| matches!(i, MenuItem::Submenu(m) if m.name.as_ref() == "Library Folders")) else { panic!("no Library Folders") };
        for (i, it) in lib.items.iter().enumerate() {
            let MenuItem::Action { action, .. } = it else { panic!("{i}") };
            assert!(action.partial_eq(&crate::app::RemoveLibraryFolder(i)), "{i}");
        }
    }

    /// The check marks and enabled states follow the state.
    #[test]
    fn menus_follow_the_state() {
        let marks = |s: &MenuState| {
            let bar = menus(s);
            let mut all = Vec::new();
            for m in &bar {
                items(m, &m.name, &mut all);
            }
            all.iter()
                .filter_map(|(p, it)| match it {
                    MenuItem::Action { checked, disabled, .. } => Some((p.clone(), *checked, *disabled)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let find = |v: &[(String, bool, bool)], p: &str| v.iter().find(|(q, _, _)| q == p).map(|(_, c, d)| (*c, *d)).unwrap_or_else(|| panic!("no item {p}"));
        let on = marks(&state());
        assert_eq!(find(&on, "Run > Speed > 10x"), (true, false));
        assert_eq!(find(&on, "Run > Speed > 1x"), (false, false));
        assert_eq!(find(&on, "Run > Break on > Illegal"), (false, false));
        assert_eq!(find(&on, "Run > Break on > Watchdog"), (true, false));
        assert_eq!(find(&on, "Run > Record trace"), (true, false));
        assert_eq!(find(&on, "View > Theme > Retro"), (true, false));
        assert_eq!(find(&on, "View > Theme > Modern"), (false, false));
        assert_eq!(find(&on, "View > Cluster > Digital"), (true, false));
        assert_eq!(find(&on, "View > Cluster > Standard"), (false, false));
        assert_eq!(find(&on, "View > Units > UK"), (true, false));
        assert_eq!(find(&on, "View > Units > Imperial"), (false, false));
        let off = marks(&MenuState { library: Vec::new(), has_rom: false, can_key_cycle: false, can_clear_kam: false, can_key_off: false, can_key_on: false, can_crank: false, speed: Speed::Max, trace: false, theme: ThemeKind::Modern, units: UnitSystem::Metric, ..state() });
        for p in ["Run > Run/Pause", "Run > Step", "Run > Step over", "Run > Step out", "Run > Reset", "Run > Key cycle", "Run > Clear KAM", "Run > Key off", "Run > Key acc", "Run > Key on", "Run > Crank (hold)", "View > Go to address", "View > Toggle breakpoint", "View > Instruments", "View > Hex", "View > Authoring", "View > Program", "View > Coverage"] {
            assert!(find(&off, p).1, "{p} is disabled with no ROM");
        }
        assert_eq!(find(&off, "File > Open ROM…"), (false, false));
        assert!(find(&off, "File > Save").1 && find(&off, "File > Save As…").1, "nothing to save with no ROM");
        // Save waits for an edit; Save As… writes the image whenever there is one.
        let saved = marks(&MenuState { unsaved: false, ..state() });
        assert!(find(&saved, "File > Save").1 && !find(&saved, "File > Save As…").1);
        assert!(!find(&on, "File > Save").1);
        // A ROM whose strategy has no key-cycle profile: only Key cycle and Clear KAM are disabled.
        let no_kam = marks(&MenuState { can_key_cycle: false, can_clear_kam: false, ..state() });
        assert!(!off.iter().any(|(p, _, _)| p.starts_with("File > Library Folders >")), "no folder, no item");
        assert!(find(&no_kam, "Run > Key cycle").1, "Key cycle follows its own gate");
        assert!(find(&no_kam, "Run > Clear KAM").1, "no KAM to clear");
        // Clear KAM needs no power: it is a reset, and the key may be off.
        assert!(!find(&marks(&MenuState { can_key_cycle: false, ..state() }), "Run > Clear KAM").1);
        for p in ["Run > Run/Pause", "Run > Step", "Run > Reset", "View > Instruments"] {
            assert!(!find(&no_kam, p).1, "{p} stays enabled with a ROM");
        }
        // The key items follow their own gates: Off and Acc together, On, and the crank.
        let key = marks(&MenuState { can_key_off: false, can_crank: false, ..state() });
        assert!(find(&key, "Run > Key off").1 && find(&key, "Run > Key acc").1 && find(&key, "Run > Crank (hold)").1);
        assert!(!find(&key, "Run > Key on").1, "On needs no profile");
        assert_eq!(find(&off, "Run > Speed > Max"), (true, false));
        assert_eq!(find(&off, "Run > Record trace"), (false, false));
        assert_eq!(find(&off, "View > Theme > Modern"), (true, false));
        assert_eq!(find(&off, "View > Units > Metric"), (true, false));
    }
}
