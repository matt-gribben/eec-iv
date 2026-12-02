//! eec-ui: a debugger-style GPUI front-end for the eec-emu Ford EEC-IV (Intel 8061) emulator.
//!
//! `eec-ui [rom.bin] [--run] [--speed 1x|10x|max]`. With no ROM argument it opens the openEEC
//! A9L image from the research corpus if it is there, otherwise it starts empty.
//!
//! Layout: the tab strip in the title bar (`panels/view_tabs.rs`); toolbar; CPU and register file (left, `panels/cpu.rs`); disassembly
//! (centre, `panels/disasm.rs`); peripherals and harness inputs (right, `panels/periph.rs`,
//! `hsi_inputs.rs`); Memory / HSO log / Trace / Engine / Routines tabs (bottom, `panels/bottom.rs`,
//! `panels/engine.rs`, `panels/routines.rs`), below a split the user drags; the status bar at the
//! bottom edge (`panels/toolbar.rs`). Saved routines: `routines.rs`.
//!
//! Keys and the native menu bar (`menus.rs`, bindings in `app::key_bindings`): Space run/pause,
//! S or F10 step, Cmd-R power-on reset (KAM lost), Cmd-K key cycle (KAM kept), Cmd-O open, Cmd-I
//! Instruments window (dashboard, tables and curves: `instruments.rs`), Ctrl-1/2/3 speed,
//! Cmd-1..5 bottom tabs, Alt-Cmd-1..3 State / Inputs / Codes, Cmd-L go to, F9 breakpoint, [ and ]
//! the ignition key one step, C held the starter (`key_switch.rs`), Esc back to the window, Cmd-W
//! close, Cmd-Q quit.
//! The emulator session and its stepping logic (`machine.rs`, `run_loop.rs`, `listing.rs`) are
//! GPUI-free and unit-tested.

mod app;
mod cluster;
mod authoring;
mod authoring_window;
mod constants_view;
mod edits_view;
mod controls;
#[cfg(test)]
mod copy_lint;
mod gates;
mod engine_bay;
mod scan_tool;
mod gauge;
mod glossary;
mod hex_window;
mod hexmodel;
mod instruments;
mod kam_store;
mod hsi_inputs;
mod key_switch;
mod labels;
mod listing;
mod machine;
mod menus;
mod panels;
mod phase_strip;
mod program_window;
mod routines;
mod run_loop;
mod settings;
mod sound_out;
mod surface;
#[cfg(test)]
mod test_library;
#[cfg(all(test, feature = "shots"))]
mod shots;
mod theme;
mod torn_window;
mod units;

use app::{Args, EecApp, Quit};
use gpui_kit::*;

/// The main window's least size, points.
pub const MIN_SIZE: (f32, f32) = (1100., 640.);

fn main() {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    // .with_assets: without it every component icon (Alert close X, toast icon, checkbox tick) is blank
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx: &mut App| {
        gpui_kit::init(cx);
        theme::install(cx);
        app::bind_keys(cx);
        // Quit asks first when the image has unsaved edits.
        cx.on_action(|_: &Quit, cx: &mut App| app::quit(cx));
        // Quit when the emulator window closes (the Instruments window goes with it), or when the
        // last window does (macOS keeps the process alive otherwise).
        let main_window: std::rc::Rc<std::cell::Cell<Option<WindowId>>> = Default::default();
        let main_id = main_window.clone();
        cx.on_window_closed(move |cx, id| {
            if cx.windows().is_empty() || main_id.get() == Some(id) {
                app::set_quitting();
                cx.quit();
            }
        })
        .detach();

        // The title bar is the app's own, with the tab strip in it (`panels/view_tabs.rs`).
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(820.)), cx))),
            window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
            ..panels::view_tabs::window_options(app::window_title(None, false))
        };
        let args = args.clone();
        match gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| EecApp::new(args, window, cx))) {
            Ok((handle, _)) => main_window.set(Some(handle.window_id())),
            Err(e) => {
                eprintln!("can't open the window: {e:#}");
                cx.quit();
            }
        }
        cx.activate(true);
    });
}
