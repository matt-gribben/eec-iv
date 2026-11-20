//! eec-ui: a debugger-style GPUI front-end for the eec-emu Ford EEC-IV (Intel 8061) emulator.
//!
//! `eec-ui [rom.bin] [--run] [--speed 1x|10x|max]`. With no ROM argument it opens the openEEC
//! A9L image from the research corpus if it is there, otherwise it starts empty.
//!
//! Layout: toolbar and status line; CPU and register file (left, `panels/cpu.rs`); disassembly
//! (centre, `panels/disasm.rs`); peripherals and harness inputs (right, `panels/periph.rs`,
//! `hsi_inputs.rs`); Memory / HSO log / Trace / Engine / Routines tabs (bottom, `panels/bottom.rs`,
//! `panels/engine.rs`, `panels/routines.rs`). Saved routines: `routines.rs`.
//!
//! Keys: Space run/pause, S or F10 step, Cmd-R power-on reset (KAM lost), Cmd-K key cycle (KAM
//! kept), Cmd-O open, Cmd-I Instruments
//! window (dashboard, tables and curves: `instruments.rs`), Cmd-Q quit.
//! The emulator session and its stepping logic (`machine.rs`, `run_loop.rs`, `listing.rs`) are
//! GPUI-free and unit-tested.

mod app;
mod controls;
#[cfg(test)]
mod copy_lint;
mod gates;
mod gauge;
mod instruments;
mod hsi_inputs;
mod labels;
mod listing;
mod machine;
mod panels;
mod routines;
mod run_loop;
mod settings;
#[cfg(all(test, feature = "shots"))]
mod shots;
mod theme;

use app::{Args, EecApp, KeyCycle, OpenInstruments, OpenRom, Quit, ResetMachine, RunPause, StepOnce};
use gpui_kit::*;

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
        // Single-key shortcuts must not fire while an Input has focus (they would swallow typing).
        cx.bind_keys([
            KeyBinding::new("space", RunPause, Some("EecUi && !Input")),
            // F10 after S: the last binding is the one tooltips and menus show.
            KeyBinding::new("s", StepOnce, Some("EecUi && !Input")),
            KeyBinding::new("f10", StepOnce, Some("EecUi && !Input")),
            KeyBinding::new("cmd-r", ResetMachine, Some("EecUi")),
            KeyBinding::new("cmd-k", KeyCycle, Some("EecUi")),
            KeyBinding::new("cmd-o", OpenRom, Some("EecUi")),
            KeyBinding::new("cmd-i", OpenInstruments, Some("EecUi")),
            KeyBinding::new("cmd-q", Quit, None),
        ]);
        cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
        // Quit when the emulator window closes (the Instruments window goes with it), or when the
        // last window does (macOS keeps the process alive otherwise).
        let main_window: std::rc::Rc<std::cell::Cell<Option<WindowId>>> = Default::default();
        let main_id = main_window.clone();
        cx.on_window_closed(move |cx, id| {
            if cx.windows().is_empty() || main_id.get() == Some(id) {
                cx.quit();
            }
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(820.)), cx))),
            window_min_size: Some(size(px(1100.), px(640.))),
            titlebar: Some(TitlebarOptions { title: Some(app::window_title(None).into()), ..Default::default() }),
            ..Default::default()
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
