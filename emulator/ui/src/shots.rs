//! Headless screenshot harness: drives the app through the screenshot views and writes a PNG and
//! the probed panel bounds for each, in both themes, with no window on the desktop.
//!
//! GPUI's test platform holds the windows; Metal renders them offscreen
//! (`current_headless_renderer`) and CoreText shapes the text, so the pictures are the real app.
//! The run loop is driven in simulated wall time (`EecApp::run_for`), so both themes see the same
//! machine state at every shot. Run it with `evidence/ui-shots/shoot.sh` (see the README there):
//!
//! ```sh
//! EEC_ROUTINES_DIR=... EEC_UI_SETTINGS=... EEC_SHOTS_ROM=.../A9L.BIN \
//!     cargo test --release -p eec-ui --features shots shots -- --ignored --nocapture
//! ```
//!
//! - `EEC_ROUTINES_DIR`, `EEC_UI_SETTINGS`: required, so the user's saved routines and settings are
//!   never read or written.
//! - `EEC_LEDGER_INDEX`: required, so the user's own index of ledgers is never read or written.
//! - `EEC_SHOTS_LIBRARY`: the library folder each launch's settings name (`shoot.sh` gives the
//!   repository's; `EEC_LEDGERS_DIR` is left empty); no ledger is compiled into the app.
//! - `EEC_SHOTS_DCL_ROM`: a ROM of a strategy that declares DCL only (shot 58, skipped without).
//! - `EEC_SHOTS_EDIS_ROM`: ANY1.bin, the native EDIS-6 strategy (shots 63-67 and 76-91, skipped
//!   without);
//!   `EEC_SHOTS_DIFFERS_ROM`: KIP0.bin, a member its ledger withholds the definition from (shots
//!   68-69, skipped without); `EEC_SHOTS_VET1_ROM`: VET1.BIN on its engine profile (shots 92-93,
//!   skipped without); `EEC_SHOTS_T4J1_ROM`: T4J1.BIN on its engine profile (shots 94-95, skipped
//!   without); `EEC_SHOTS_ANTI_ROM`: ANTI.bin on its engine profile (shots 96-97, skipped
//!   without).
//! - `EEC_SHOTS_ROM`: the image to open; `EEC_SHOTS_OTHER_ROM`: a ROM of a strategy whose ledger
//!   declares no capability (shots 27-29 and 57, skipped without it).
//! - `EEC_SHOTS_OUT`: the evidence folder (default `docs/plans/evidence`); Modern shots go to
//!   `ui-after/`, Retro to `ui-retro/shots/`, each with `bounds/NAME.txt` beside the PNGs.
//! - `EEC_SHOTS`: shot numbers to keep (`"01 12"`); `EEC_SHOTS_THEMES`: `modern`, `retro` or both.
//! - `EEC_SHOTS_UNITS`: `imperial` (the default), `metric` or `uk`.

use crate::app::{Args, BannerKind, BottomTab, EecApp, Goto, RightPane, RunState, run_chip};
use crate::panels::engine::PLANT_SEG_W;
use crate::panels::periph::PANE_SEG_W;
use crate::machine::{Loc, StopReason};
use crate::instruments::{Instruments, Pick};
use crate::machine::Plant;
use eec_emu::session::EngineSettings;
use crate::run_loop::Speed;
use crate::theme::{self, ThemeKind};
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const MAIN_SIZE: (f32, f32) = (1280., 820.);

/// One shot's panels: `name x y w h` per probed box, in window points.
type Panels = BTreeMap<&'static str, [i32; 4]>;

fn bounds_text(b: &Panels) -> String {
    b.iter().map(|(n, [x, y, w, h])| format!("{n} {x} {y} {w} {h}\n")).collect()
}

/// Where the shots of one theme go and which are kept.
struct Out {
    dir: PathBuf,
    keep: Option<Vec<String>>,
    bounds: BTreeMap<String, Panels>,
    /// The machine at each main-window shot: its state count and the PC the panels show.
    machine: BTreeMap<String, (u64, u16)>,
}

impl Out {
    fn wanted(&self, name: &str) -> bool {
        let num = name.split('-').next().unwrap_or(name);
        self.keep.as_ref().is_none_or(|k| k.iter().any(|n| n == num))
    }
}

/// One launch of the app: a headless GPUI context with the main window.
struct Session {
    cx: HeadlessAppContext,
    app: Entity<EecApp>,
    main: AnyWindowHandle,
}

impl Session {
    /// A launch with fresh settings (the default split) and the harness's library folder, so
    /// every launch starts the same.
    fn launch(kind: ThemeKind, rom: &Path) -> Session {
        Session::launch_with(kind, rom, shots_library().as_deref(), MAIN_SIZE)
    }

    /// A [`Session::launch`] with a main window `size` points.
    fn launch_sized(kind: ThemeKind, rom: &Path, size: (f32, f32)) -> Session {
        Session::launch_with(kind, rom, shots_library().as_deref(), size)
    }

    /// A launch with fresh settings whose one library folder is `library` (none: a fresh
    /// install's), and a main window `size` points.
    fn launch_with(kind: ThemeKind, rom: &Path, library: Option<&Path>, size: (f32, f32)) -> Session {
        if let Some(p) = crate::settings::path() {
            let _ = std::fs::remove_file(&p);
            if let Some(l) = library {
                crate::settings::save(&crate::settings::Settings { library: vec![l.to_path_buf()], ..Default::default() });
            }
        }
        Session::open(kind, rom, size)
    }

    /// A launch that reads the settings the last one saved.
    fn relaunch(kind: ThemeKind, rom: &Path) -> Session {
        Session::open(kind, rom, MAIN_SIZE)
    }

    fn open(kind: ThemeKind, rom: &Path, main_size: (f32, f32)) -> Session {
        let mut cx = HeadlessAppContext::with_platform(
            Arc::new(gpui_headless_apple::AppleTextSystem::new()),
            Arc::new(gpui_kit::assets::Assets),
            gpui_headless_platform::current_headless_renderer,
        );
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::bind_keys(cx);
            // Springs (the tab bars' underline) read the test clock, which only moves when the
            // harness advances it: with reduced motion they land on their target at once, so a
            // shot shows the selected tab's underline under that tab.
            cx.set_reduce_motion(true);
            // Not `theme::install`: that reads the settings file.
            theme::apply(kind, cx);
        });
        let args = Args { rom: Some(rom.to_path_buf()), run: false, speed: Speed::X1 };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: Point::default(), size: size(px(main_size.0), px(main_size.1)) })),
            focus: false,
            show: false,
            ..Default::default()
        };
        let (main, app) = cx
            .update(|cx| gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| EecApp::new(args, window, cx))))
            .expect("the main window opens");
        let s = Session { cx, app, main };
        s.cx.run_until_parked();
        s
    }

    /// Runs `f` on the app as an event handler would, then lets deferred work (window opens) run.
    fn app<R>(&mut self, f: impl FnOnce(&mut EecApp, &mut Window, &mut Context<EecApp>) -> R) -> R {
        let app = self.app.clone();
        let r = self.cx.update_window(self.main, |_, window, cx| app.update(cx, |a, cx| f(a, window, cx))).expect("main window");
        self.cx.run_until_parked();
        r
    }

    /// Lets `secs` of wall time pass at the app's speed.
    fn run(&mut self, secs: f64) {
        self.app(|a, window, cx| a.run_for(Duration::from_secs_f64(secs), window, cx));
    }

    /// Brings the Emulator tab forward (workspace-tabs.md W1): the main-panel helpers below act on
    /// its panels, wherever the last step left the tab strip.
    fn emulator(&mut self) {
        if self.app(|a, _, _| a.view) != crate::app::ViewTab::Emulator {
            self.app(|a, _, cx| a.select_view(crate::app::ViewTab::Emulator, cx));
            self.cx.run_until_parked();
        }
    }

    fn tab(&mut self, tab: BottomTab) {
        self.emulator();
        self.app(|a, _, cx| {
            a.select_tab(tab);
            cx.notify();
        });
        self.run(1.0);
    }

    /// Draws `win` as a platform frame would (twice, so list scrolls requested while drawing
    /// settle) and returns the panels of the last frame.
    fn draw(&mut self, win: AnyWindowHandle) -> Panels {
        for _ in 0..2 {
            self.cx.update_window(win, |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            })
            .expect("window");
        }
        theme::take_bounds();
        self.cx.update_window(win, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .expect("window");
        theme::take_bounds()
    }

    /// Scroll-wheel `lines` (negative scrolls the content up, as the wheel moving down) over the
    /// middle of the probed panel `panel`, `dy` points below its centre.
    fn scroll(&mut self, panel: &'static str, dy: f32, lines: f32) {
        self.emulator();
        let b = self.draw(self.main);
        let [x, y, w, h] = *b.get(panel).unwrap_or_else(|| panic!("no panel {panel}"));
        let at = point(px(x as f32 + w as f32 / 2.), px(y as f32 + h as f32 / 2. + dy));
        self.cx
            .update_window(self.main, |_, w, cx| {
                w.dispatch_event(MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input(), cx);
                w.dispatch_event(ScrollEvent { position: at, delta: ScrollDelta::Lines(point(0., lines)), ..Default::default() }.to_platform_input(), cx);
            })
            .expect("main window");
        self.cx.run_until_parked();
    }

    /// The centre of the probed box `name` in the main window.
    fn centre(&mut self, name: &'static str) -> (f32, f32) {
        self.emulator();
        let main = self.main;
        self.centre_in(main, name)
    }

    /// The centre of the probed box `name` in window `win`.
    fn centre_in(&mut self, win: AnyWindowHandle, name: &'static str) -> (f32, f32) {
        let b = self.draw(win);
        let [x, y, w, h] = *b.get(name).unwrap_or_else(|| panic!("no probe {name}"));
        (x as f32 + w as f32 / 2., y as f32 + h as f32 / 2.)
    }

    /// Presses `keys` (one keystroke, as `Keystroke::parse` reads it) in window `win`.
    fn key(&mut self, win: AnyWindowHandle, keys: &'static str) {
        self.draw(win);
        let k = Keystroke::parse(keys).expect("keystroke");
        self.cx.update_window(win, move |_, w, cx| w.dispatch_keystroke(k, cx)).expect("window");
        self.cx.run_until_parked();
    }

    /// Lets `keys` up (one keystroke) in window `win`: the raw key-up a held key ends with.
    fn key_up(&mut self, win: AnyWindowHandle, keys: &'static str) {
        self.draw(win);
        let keystroke = Keystroke::parse(keys).expect("keystroke");
        self.cx.update_window(win, move |_, w, cx| w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx)).expect("window");
        self.cx.run_until_parked();
    }

    /// The left button goes down (`down`) or up at `at` in the main window, with the mouse moved
    /// there first, drawing before each event as frames would.
    fn button(&mut self, at: (f32, f32), down: bool) {
        let p = point(px(at.0), px(at.1));
        let main = self.main;
        let pressed = (!down).then_some(MouseButton::Left);
        let ev = if down {
            MouseDownEvent { button: MouseButton::Left, position: p, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }.to_platform_input()
        } else {
            MouseUpEvent { button: MouseButton::Left, position: p, modifiers: Modifiers::default(), click_count: 1 }.to_platform_input()
        };
        for ev in [MouseMoveEvent { position: p, pressed_button: pressed, modifiers: Modifiers::default() }.to_platform_input(), ev] {
            self.draw(main);
            self.cx.update_window(main, |_, w, cx| {
                w.dispatch_event(ev, cx);
            })
            .expect("main window");
            self.cx.run_until_parked();
        }
        self.draw(main);
    }

    /// Presses the left button at `from`, drags to `to` in steps and releases it, drawing between
    /// events as frames would.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let p = |(x, y): (f32, f32)| point(px(x), px(y));
        let main = self.main;
        let send = |s: &mut Session, ev: PlatformInput| {
            s.draw(main);
            s.cx.update_window(main, |_, w, cx| {
                w.dispatch_event(ev, cx);
            })
            .expect("main window");
            s.cx.run_until_parked();
        };
        send(self, MouseMoveEvent { position: p(from), pressed_button: None, modifiers: Modifiers::default() }.to_platform_input());
        send(self, MouseDownEvent { button: MouseButton::Left, position: p(from), modifiers: Modifiers::default(), click_count: 1, first_mouse: false }.to_platform_input());
        for i in 1..=8 {
            let f = i as f32 / 8.;
            let at = (from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
            send(self, MouseMoveEvent { position: p(at), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() }.to_platform_input());
        }
        send(self, MouseUpEvent { button: MouseButton::Left, position: p(to), modifiers: Modifiers::default(), click_count: 1 }.to_platform_input());
        self.draw(main);
    }

    /// A left click at `at`, drawing before each event.
    fn click(&mut self, at: (f32, f32)) {
        let main = self.main;
        self.click_in(main, at);
    }

    /// A left click at `at` in window `win`.
    fn click_in(&mut self, win: AnyWindowHandle, at: (f32, f32)) {
        let p = point(px(at.0), px(at.1));
        let main = win;
        for ev in [
            MouseMoveEvent { position: p, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input(),
            MouseDownEvent { button: MouseButton::Left, position: p, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            MouseUpEvent { button: MouseButton::Left, position: p, modifiers: Modifiers::default(), click_count: 1 }.to_platform_input(),
        ] {
            self.draw(main);
            self.cx.update_window(main, |_, w, cx| {
                w.dispatch_event(ev, cx);
            })
            .expect("main window");
            self.cx.run_until_parked();
        }
        self.draw(main);
    }

    /// The centre of segment `i` (each `seg_w` wide) of the segmented control probed as `probe`.
    fn segment_centre(&mut self, probe: &'static str, i: usize, seg_w: f32) -> (f32, f32) {
        self.emulator();
        let b = self.draw(self.main);
        let [x, y, _, h] = *b.get(probe).unwrap_or_else(|| panic!("no probe {probe}"));
        (x as f32 + seg_w * i as f32 + seg_w / 2., y as f32 + h as f32 / 2.)
    }

    /// A click on segment `i` of a segmented control.
    fn click_segment(&mut self, probe: &'static str, i: usize, seg_w: f32) {
        let at = self.segment_centre(probe, i, seg_w);
        self.click(at);
    }

    /// Moves the mouse off the window, so no hover state shows in a shot.
    fn mouse_away(&mut self, win: AnyWindowHandle) {
        self.cx
            .update_window(win, |_, w, cx| {
                w.dispatch_event(MouseMoveEvent { position: point(px(-10.), px(-10.)), pressed_button: None, modifiers: Modifiers::default() }.to_platform_input(), cx);
            })
            .expect("window");
    }

    /// Rests the mouse on `at` until its tooltip shows. The tooltip's delay runs on the test
    /// clock, which also wakes the run-loop timer: take hover shots last in a session.
    fn hover(&mut self, at: (f32, f32)) {
        let main = self.main;
        self.hover_in(main, at);
    }

    /// [`Session::hover`] in window `win`.
    fn hover_in(&mut self, win: AnyWindowHandle, at: (f32, f32)) {
        let at = point(px(at.0), px(at.1));
        self.draw(win);
        self.cx
            .update_window(win, |_, w, cx| {
                w.dispatch_event(MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input(), cx);
            })
            .expect("window");
        self.cx.run_until_parked();
        self.cx.advance_clock(Duration::from_secs(2));
        self.cx.run_until_parked();
        // The tooltip fades in on the wall clock.
        std::thread::sleep(Duration::from_millis(500));
    }

    fn shot(&mut self, out: &mut Out, name: &str, win: AnyWindowHandle) {
        self.mouse_away(win);
        self.snap(out, name, win);
    }

    /// A shot with the mouse where it is (hover states and tooltips).
    fn snap(&mut self, out: &mut Out, name: &str, win: AnyWindowHandle) {
        if !out.wanted(name) {
            return;
        }
        let bounds = self.draw(win);
        let img = self.cx.capture_screenshot(win).unwrap_or_else(|e| panic!("{name}: offscreen capture failed: {e:#}"));
        let img = half(&img);
        std::fs::create_dir_all(out.dir.join("bounds")).expect("shot folder");
        let path = out.dir.join(format!("{name}.png"));
        save_png(&img, &path);
        std::fs::write(out.dir.join("bounds").join(format!("{name}.txt")), bounds_text(&bounds)).expect("bounds file");
        println!("{} ({}x{})", path.display(), img.width(), img.height());
        out.bounds.insert(name.to_string(), bounds);
        if win == self.main {
            let at = self.app(|a, _, _| a.machine.cpu().map(|c| (c.states, crate::panels::disasm::shown_pc(a.running(), a.pc_mark, c.pc))));
            if let Some(at) = at {
                out.machine.insert(name.to_string(), at);
            }
        }
    }

    fn shot_main(&mut self, out: &mut Out, name: &str) {
        self.emulator();
        let main = self.main;
        self.shot(out, name, main);
    }

    /// The Instruments tab, shown as its tab (or Cmd-I) shows it.
    /// The Instruments tab, shown in the main window (workspace-tabs.md W1): the main window's
    /// handle and the tab's view, built on the draw after the tab is selected.
    fn instruments(&mut self) -> (AnyWindowHandle, Entity<Instruments>) {
        self.app(|a, _, cx| a.open_instruments(cx));
        self.cx.run_until_parked();
        let _ = self.draw(self.main);
        self.cx.run_until_parked();
        let view = self.app(|a, _, _| a.instruments_view()).expect("the Instruments tab's view");
        (self.main, view)
    }

    /// The Tables or Curves tab, shown in the main window (workspace-tabs.md W3), and its view.
    fn ins_tab(&mut self, t: crate::app::ViewTab) -> Entity<Instruments> {
        self.app(|a, _, cx| a.select_view(t, cx));
        self.cx.run_until_parked();
        let _ = self.draw(self.main);
        self.cx.run_until_parked();
        self.app(|a, _, _| a.views.instruments_of(t).and_then(|v| v.clone())).expect("the tab's view")
    }

    /// Shows Instruments' tab `tab` (0 Dashboard, 1 Tables, 2 Curves) with these picks, as the
    /// clicks would. Tables and Curves are tabs of the main window of their own (W3): they show
    /// there, the table pick in Tables and the curve pick in Curves.
    fn show(&mut self, win: AnyWindowHandle, view: &Entity<Instruments>, tab: usize, table: Pick, func: Pick, afr: bool) {
        use crate::app::ViewTab;
        let (view, table, func) = match tab {
            1 => (self.ins_tab(ViewTab::Tables), table, Pick::Default),
            2 => (self.ins_tab(ViewTab::Curves), Pick::Default, func),
            _ => {
                if win == self.main {
                    self.app(|a, _, cx| a.select_view(ViewTab::Instruments, cx));
                }
                (view.clone(), table, func)
            }
        };
        self.cx.update_window(win, |_, _, cx| view.update(cx, |v, cx| v.show(tab, table, func, afr, cx))).expect("Instruments");
        self.run(1.0);
    }
}

/// The 2x render as a 1x image (2x2 box average), the size of the window in points.
fn half(img: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = (img.width() / 2, img.height() / 2);
    image::RgbaImage::from_fn(w, h, |x, y| {
        let mut sum = [0u32; 4];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let p = img.get_pixel(2 * x + dx, 2 * y + dy).0;
            for c in 0..4 {
                sum[c] += p[c] as u32;
            }
        }
        image::Rgba(sum.map(|v| ((v + 2) / 4) as u8))
    })
}

/// Writes `img` as an RGB PNG at the best compression (the shots are opaque and live in git).
fn save_png(img: &image::RgbaImage, path: &Path) {
    use image::ImageEncoder as _;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let rgb: Vec<u8> = img.pixels().flat_map(|p| [p.0[0], p.0[1], p.0[2]]).collect();
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    PngEncoder::new_with_quality(file, CompressionType::Best, FilterType::Adaptive)
        .write_image(&rgb, img.width(), img.height(), image::ExtendedColorType::Rgb8)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

fn routine_index(a: &EecApp, name: &str) -> usize {
    a.library.entries.iter().position(|e| e.name == name).unwrap_or_else(|| panic!("no routine {name:?}"))
}

fn run_routine(s: &mut Session, name: &'static str) {
    s.app(|a, window, cx| {
        let i = routine_index(a, name);
        a.select_routine(Some(i), window, cx);
    });
    s.app(|a, _, cx| a.run_routine(cx));
}

/// Drives one theme through every view.
fn shoot_all(kind: ThemeKind, rom: &Path, other: Option<&Path>, out: &mut Out) {
    // Main window, the ROM at 1x.
    let mut s = Session::launch(kind, rom);
    s.shot_main(out, "01-main-paused-memory");
    s.app(|a, _, _| a.start_run());
    s.run(12.0); // the HSO log fills, so count-bearing tab labels stop moving
    s.shot_main(out, "02-main-running-memory");
    // L6: running, only the bytes changed in the last window are lit (not every byte the run
    // has touched).
    let (lit, since_run) = s.app(|a, _, _| {
        let regs = a.machine.regs();
        (a.changed_regs().iter().filter(|c| **c).count(), regs.iter().zip(a.machine.baseline).filter(|(r, b)| **r != *b).count())
    });
    println!("02: {lit} of 256 register bytes lit ({since_run} changed since the run started)");
    assert!(lit * 5 < 256, "{lit} of 256 lit while running");
    // L8: running with Follow PC, the PC row is in view (at 40 % accent) with the gutter clear.
    let b = s.draw(s.main);
    assert!(b.contains_key("pc-fill") && b["pc-fill"][0] >= b["pc-gutter"][0] + b["pc-gutter"][2], "the PC row while running");
    let memory_tab = s.draw(s.main);
    s.tab(BottomTab::HsoLog);
    s.shot_main(out, "03-tab-hso-log");
    let hso_tab = s.draw(s.main);
    s.tab(BottomTab::Trace);
    s.shot_main(out, "04-tab-trace");
    let trace_tab = s.draw(s.main);
    // L4: the Vehicle tab in Manual, the PIP generator its one RPM control.
    s.tab(BottomTab::Vehicle);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Bench, "the bench at launch");
    s.click_segment("vehicle-select", 0, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::None, "Manual, by a click");
    s.run(1.0);
    s.shot_main(out, "05-tab-vehicle-manual");
    let manual = s.draw(s.main);
    assert!(manual.contains_key("pip-row") && !manual.contains_key("rpm-row"), "Manual: the PIP control only");
    // L5: the right column's segments, each one click away.
    s.scroll("periph", 0., -100.);
    s.shot_main(out, "06-right-state");
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    assert_eq!(s.app(|a, _, _| a.right), RightPane::Inputs);
    s.shot_main(out, "07-right-inputs");
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    assert_eq!(s.app(|a, _, _| a.right), RightPane::Codes, "Codes in one click");
    s.shot_main(out, "08-right-codes");
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.scroll("periph", 0., 120.);
    s.scroll("cpu", 0., -30.);
    s.shot_main(out, "09-left-panel-scrolled");
    s.scroll("cpu", 0., 40.);
    // Engine, chosen with a click in the Vehicle tab's own selector (the only one).
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine);
    s.run(1.0);
    s.shot_main(out, "10-vehicle-engine-stopped");
    s.app(|a, _, _| a.start_engine());
    s.shot_main(out, "11-engine-cranking");
    s.run(8.0);
    s.shot_main(out, "12-engine-running");
    let owned = s.draw(s.main);
    assert!(owned.contains_key("rpm-row") && !owned.contains_key("pip-row"), "Engine: the RPM control only");
    // At the default height the controls (Ambient to Hot) and every readout row are inside the
    // bottom panel: nothing hides below the fold.
    let [_, by, _, bh] = owned["bottom"];
    for probe in ["engine-controls", "engine-switches", "@engine-hot", "vehicle-readouts"] {
        let [_, y, _, h] = owned[probe];
        assert!(y + h <= by + bh, "{probe} ends at {} below the bottom panel's {}", y + h, by + bh);
    }
    // The engine drives the HSI pins: indicators with their edge rates in place of the switches.
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    s.scroll("periph", 0., -100.);
    s.shot_main(out, "30-engine-running-inputs");
    s.scroll("periph", 0., 120.);
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    // The dyno holds the RPM: the RPM and Rollers sliders take over from Brake.
    s.app(|a, _, cx| {
        a.engine_ui(EngineSettings { hold: Some(true), ..EngineSettings::default() });
        cx.notify();
    });
    s.run(1.0);
    s.shot_main(out, "13-vehicle-dyno");
    s.app(|a, _, cx| {
        a.engine_ui(EngineSettings { hold: Some(false), ..EngineSettings::default() });
        cx.notify();
    });
    s.tab(BottomTab::Routines);
    s.shot_main(out, "14-tab-routines");
    let routines_tab = s.draw(s.main);
    // L13: a click on the routine list gives it the keys; Down and Up move the selection.
    let first = s.app(|a, _, _| a.routine_sel).expect("a routine selected at launch");
    let at = s.centre("@routine-sel");
    s.click(at);
    let main = s.main;
    s.key(main, "down");
    assert_eq!(s.app(|a, _, _| a.routine_sel), Some(first + 1), "Down selects the next routine");
    s.key(main, "end");
    let last = s.app(|a, _, _| a.library.entries.len() - 1);
    assert_eq!(s.app(|a, _, _| a.routine_sel), Some(last), "End selects the last");
    s.key(main, "home");
    assert_eq!(s.app(|a, _, _| a.routine_sel), Some(0), "Home selects the first");
    run_routine(&mut s, "Cold start and warm-up");
    s.run(6.0);
    s.shot_main(out, "15-routine-running");
    let running = s.draw(s.main);
    // L1, L2: every tab, running or not, has the same panel heights and the same tab bar.
    for (name, b) in [("HSO log", &hso_tab), ("Trace", &trace_tab), ("Routines", &routines_tab), ("Routines, running", &running)] {
        for panel in ["bottom", "bottom-tabs", "disasm", "status"] {
            assert_eq!(b.get(panel), memory_tab.get(panel), "{panel} moved on the {name} tab");
        }
    }
    // L3 with every segment (the Engine vehicle, the MIL and a running routine): the status bar
    // is one row at the bottom edge, and the counters sit inside the window, clear of the routine.
    let [_, sy, _, sh] = running["status"];
    // (The probe sits inside the bar's 1 px top rule.)
    assert_eq!((sy + sh, sh + 1), (MAIN_SIZE.1 as i32, crate::panels::toolbar::STATUS_H as i32), "the status bar is the bottom 22 px");
    let [cx_, _, cw, _] = running["status-counters"];
    let [rx, _, rw, _] = running["status-routine"];
    assert!(cx_ >= rx + rw && cx_ + cw <= MAIN_SIZE.0 as i32, "counters {cx_}+{cw} against the routine {rx}+{rw}");
    // The engine's controls while the routine drives them (indicators in place of the switches
    // and sliders, in the same footprint).
    s.tab(BottomTab::Vehicle);
    s.shot_main(out, "25-engine-during-routine");
    // §5.3: the indicators standing in for the switches take the switches' place.
    let driven = s.draw(s.main);
    for panel in ["engine-controls", "engine-switches"] {
        let (a, b) = (owned.get(panel), driven.get(panel));
        assert!(a.is_some() && a == b, "{panel}: owned {a:?}, driven by the routine {b:?}");
    }
    s.tab(BottomTab::Routines);

    // Instruments, while the routine runs.
    let (win, ins) = s.instruments();
    s.run(2.0);
    s.shot(out, "16-instruments-dashboard", win);
    s.show(win, &ins, 1, Pick::Default, Pick::Default, false);
    s.shot(out, "17-instruments-tables", win);
    s.show(win, &ins, 2, Pick::Default, Pick::Default, false);
    s.shot(out, "18-instruments-curves", win);
    s.show(win, &ins, 2, Pick::Default, Pick::Named("Closed-throttle spark vs RPM"), false);
    s.shot(out, "19-curves-live", win);
    s.show(win, &ins, 1, Pick::Named("Open-loop fuel (λ)"), Pick::Named("Closed-throttle spark vs RPM"), false);
    s.shot(out, "20-tables-live-lambda", win);
    s.show(win, &ins, 1, Pick::Named("Open-loop fuel (λ)"), Pick::Named("Closed-throttle spark vs RPM"), true);
    s.shot(out, "21-tables-live-afr", win);
    // The same table as a 3-D surface, then back to the grid for the shots after.
    let tables = s.ins_tab(crate::app::ViewTab::Tables);
    s.cx.update_window(win, |_, _, cx| tables.update(cx, |v, cx| v.show_3d(true, cx))).expect("Tables");
    s.shot(out, "151-tables-3d", win);
    s.cx.update_window(win, |_, _, cx| tables.update(cx, |v, cx| v.show_3d(false, cx))).expect("Tables");
    s.show(win, &ins, 1, Pick::FirstUndefined, Pick::Named("Closed-throttle spark vs RPM"), true);
    s.shot(out, "22-tables-found", win);
    copy_details_checks(&mut s, out, win, &ins);
    instruments_checks(&mut s, win, &ins);
    drop(s);

    // A short routine to its end ("Stall and restart", about 15 s emulated, at 10x).
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(12.0);
    s.tab(BottomTab::Vehicle);
    s.app(|a, _, cx| {
        a.set_inputs(|i| i.plant = Plant::Engine);
        cx.notify();
    });
    s.run(1.0);
    // The user's slider values, which the routine overrides while it runs.
    let user = |a: &EecApp, cx: &App| [a.engine_sliders.brake.read(cx).value().start(), a.engine_sliders.mph.read(cx).value().start()];
    s.app(|a, window, cx| {
        a.engine_sliders.brake.update(cx, |st, cx| st.set_value(5.0, window, cx));
        a.engine_sliders.mph.update(cx, |st, cx| st.set_value(3.0, window, cx));
        a.set_inputs(|_| {}); // the engine takes the sliders' values
    });
    s.tab(BottomTab::Routines);
    run_routine(&mut s, "Stall and restart");
    s.run(1.0);
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    s.run(25.0);
    s.shot_main(out, "23-main-after-routine");
    let done = s.app(|a, _, _| !a.routine_running());
    let back = s.app(|a, _, cx| user(a, cx));
    let engine = s.app(|a, _, _| a.machine.engine().map(|e| (e.ctl.brake, e.ctl.mph)));
    assert!(done, "the routine finished");
    assert_eq!(back, [5.0, 3.0], "the user's slider values are back after the routine");
    assert_eq!(engine, Some((0.05, 3.0)), "and the engine follows them");
    // Stopped by a click mid-run: the user's controls are back on the very next draw (gear N, no
    // dyno, the sliders), with no frame between.
    let gear_hold = |s: &mut Session| s.app(|a, _, _| a.machine.engine().map(|e| (e.ctl.gear, e.ctl.hold_rpm)));
    let before = gear_hold(&mut s);
    run_routine(&mut s, "Stall and restart");
    s.run(0.5); // 5 s emulated at 10x: in first, pulling away
    assert!(s.app(|a, _, _| a.routine_running()) && gear_hold(&mut s) != before, "the routine has the engine in gear");
    s.app(|a, _, cx| {
        a.cancel_routine("Stopped");
        cx.notify();
    });
    let main = s.main;
    s.draw(main);
    assert_eq!(gear_hold(&mut s), before, "gear and dyno are the user's on the draw after Stop");
    assert_eq!(s.app(|a, _, cx| user(a, cx)), [5.0, 3.0], "and the sliders");
    drop(s);

    // No ROM: a path that does not exist.
    let mut s = Session::launch(kind, Path::new("/nonexistent/rom.bin"));
    s.shot_main(out, "24-no-rom-error");
    // Shortcuts never bypass a disabled control: Cmd-I and Cmd-R do nothing with no ROM.
    s.cx.update_window(s.main, |_, w, cx| w.dispatch_action(Box::new(crate::app::OpenInstruments), cx)).expect("main window");
    s.cx.update_window(s.main, |_, w, cx| w.dispatch_action(Box::new(crate::app::ResetMachine), cx)).expect("main window");
    s.cx.run_until_parked();
    assert!(s.app(|a, _, _| a.view == crate::app::ViewTab::Emulator && !a.has_rom() && a.banner.is_some()), "a shortcut acted with no ROM");
    // Tooltips that show the real key binding.
    let at = s.centre("@tb-open");
    s.hover(at); // Open ROM
    let main = s.main;
    s.snap(out, "26-open-rom-tooltip", main);
    drop(s);

    // Another strategy, whose ledger declares no capability: the gated controls are disabled.
    if let Some(other) = other {
        let mut s = Session::launch(kind, other);
        s.app(|a, _, _| a.start_run());
        s.run(3.0);
        s.tab(BottomTab::Vehicle);
        s.shot_main(out, "27-other-strategy");
        // Paused, so the timer the tooltip delay wakes runs nothing and the shots repeat.
        s.app(|a, _, _| a.pause());
        let main = s.main;
        let at = s.centre("@tb-key-cycle");
        s.hover(at);
        s.snap(out, "28-other-strategy-key-cycle-tooltip", main);
        // The Engine segment of the Vehicle choice, disabled with the profile's tooltip.
        let at = s.segment_centre("vehicle-select", 2, PLANT_SEG_W);
        s.hover(at);
        s.snap(out, "29-other-strategy-engine-tooltip", main);
        // Cmd-K with no key-cycle profile does nothing: a running routine keeps running.
        let wait = eec_emu::routine::parse("name Wait\nwait 60\n").expect("parses");
        assert!(s.app(|a, _, _| a.start_routine(wait)), "a routine that needs no profile runs");
        let generation = s.app(|a, _, _| a.machine.generation());
        s.cx.update_window(s.main, |_, w, cx| w.dispatch_action(Box::new(crate::app::KeyCycle), cx)).expect("main window");
        s.cx.run_until_parked();
        assert!(s.app(|a, _, _| a.routine_running() && a.machine.generation() == generation), "Cmd-K acted with no key-cycle profile");
    }

    tooltips(kind, rom, out);
    shortcuts(kind, rom);
    messages(kind, rom, out);
    koeo(kind, rom, out);
    split(kind, rom, out);
    banner_narrow(kind, rom, out);
    slow_pip(kind, rom, out);
    koeo_mil(kind, rom, out);
    break_on(kind, rom, out);
    checkboxes(kind, rom);
    key_switch(kind, rom, out);
    phases(kind, rom, out);
    identity(kind, rom, other, out);
    edis(kind, out);
    edis_codes(kind, out);
    edis_bench(kind, out);
    edis_dashboard(kind, out);
    edis_engine(kind, out);
    edis_own_engine(kind, out);
    edis_phases(kind, out);
    definitions(kind, out);
    vet1_profile(kind, out);
    t4j1_profile(kind, out);
    anti_profile(kind, out);
    t4j1_boost(kind, out);
    natural_boost(kind, rom, out);
    anti_boost(kind, out);
    faults_tab(kind, rom, out);
    clusters(kind, rom, out);
    view_tabs(kind, rom, out);
    torn_tabs(kind, rom, out);
    constants_and_edits(kind, rom, out);
}

/// The calibration editor CE1 (constants-editor.md): on A9L, the Constants tab stores a value
/// typed in its units, rounded to what the bytes hold and read back (183); the Edits tab lists the
/// change by its entry (184); Revert all puts the image back, and Undo takes the revert back.
fn constants_and_edits(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::app::ViewTab;
    let mut s = Session::launch(kind, rom);
    run_paused(&mut s, 2.0);
    let main = s.main;
    s.app(|a, _, cx| a.select_view(ViewTab::Constants, cx));
    s.cx.run_until_parked();
    s.draw(main);
    s.cx.run_until_parked();
    let view = s.app(|a, _, _| a.views.constants.clone()).expect("the Constants tab's view");
    s.draw(main);
    let row = |s: &mut Session, key: &str| {
        let view = view.clone();
        s.cx.update(|cx| view.read(cx).rows().iter().find(|r| format!("{}#{}", r.entry, r.index.unwrap_or(0)) == key).cloned()).expect(key)
    };
    let before = row(&mut s, "scalar.ct_spark_add#0");
    assert!(before.locked.is_none() && before.was.is_none(), "{before:?}");
    s.cx
        .update_window(main, |_, w, cx| {
            view.update(cx, |v, cx| {
                v.select("scalar.ct_spark_add#0".into(), w, cx);
                v.type_value("-3.6", w, cx);
                v.apply(w, cx);
            })
        })
        .expect("main");
    s.cx.run_until_parked();
    let after = row(&mut s, "scalar.ct_spark_add#0");
    assert_eq!((after.value, after.was), (Some(-3.5), before.value), "stored as the nearest x0.25 and read back");
    assert!(row(&mut s, "scalar.pump_timeout#0").locked.is_some(), "a constant inside the code is locked");
    s.draw(main);
    s.shot(out, "183-constants-edited", main);
    // The Edits tab lists it by its entry.
    s.app(|a, _, cx| a.select_view(ViewTab::Edits, cx));
    s.cx.run_until_parked();
    s.draw(main);
    s.cx.run_until_parked();
    let edits = s.app(|a, _, _| a.views.edits.clone()).expect("the Edits tab's view");
    s.draw(main);
    let entries = |s: &mut Session| {
        let e = edits.clone();
        s.cx.update(|cx| e.read(cx).rows().iter().map(|r| r.entry.clone().unwrap_or_default()).collect::<Vec<_>>())
    };
    assert_eq!(entries(&mut s), vec!["scalar.ct_spark_add".to_string()]);
    s.shot(out, "184-edits", main);
    // Revert all, then Undo the revert.
    s.cx.update_window(main, |_, _, cx| edits.update(cx, |v, cx| v.revert_all(cx))).expect("main");
    s.draw(main);
    assert!(entries(&mut s).is_empty(), "reverted");
    s.app(|a, _, _| a.machine.undo_edits(Some(1)).map(|_| ())).expect("undo");
    s.draw(main);
    s.draw(main);
    assert_eq!(entries(&mut s), vec!["scalar.ct_spark_add".to_string()], "the revert undone");
    // CE2: the edit marks the image unsaved (the title, the Edits tab's count); a save with the
    // checksum fixed clears them and makes the file the image's; an undo marks it unsaved again.
    assert!(s.app(|a, _, _| a.unsaved_now()), "edited");
    assert_eq!(s.app(|a, _, _| a.net_count()), 1);
    let name = s.app(|a, _, _| a.machine.rom().map(|r| r.name.clone())).expect("a ROM");
    assert_eq!(crate::app::window_title(Some(&name), true), format!("{name}, edited"));
    let dir = std::env::temp_dir().join(format!("eec-shots-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let tuned = format!("tuned-{name}");
    let file = dir.join(&tuned);
    assert!(s.app(|a, _, _| a.write_save(&file, true)), "saved");
    s.draw(main);
    assert!(s.app(|a, _, _| !a.unsaved_now() && a.net_count() == 0), "saved: nothing differs from the file");
    assert_eq!(s.app(|a, _, _| a.machine.rom().map(|r| r.name.clone())), Some(tuned.clone()), "the file is the image's");
    assert!(entries(&mut s).is_empty(), "the Edits tab measures from the file");
    let saved = std::fs::read(&file).expect("the saved file");
    let stock = std::fs::read(rom).expect("the ROM");
    assert_eq!(saved.len(), stock.len());
    let words = |b: &[u8]| (0..0x8000).step_by(2).fold(0u16, |acc, i| acc.wrapping_add(u16::from_le_bytes([b[i], b[i + 1]])));
    assert_eq!(words(&saved), 0, "the checksum balanced at the strategy's word");
    s.app(|a, _, _| a.machine.undo_edits(Some(1)).map(|_| ())).expect("undo the fix");
    s.draw(main);
    assert!(s.app(|a, _, _| a.unsaved_now()), "an undo after the save differs from the file");
    let _ = std::fs::remove_dir_all(dir);
}

/// Workspace tabs W2 (workspace-tabs.md): a tab torn off into its own window keeps what was
/// chosen in it (182, the Tables tab), the settings keep the window, Window > Dock and Cmd-W dock it back with its
/// state, the strip reorders, and a drag of a tab onto the content tears it off.
fn torn_tabs(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::app::ViewTab;
    use crate::torn_window::{TornView, TornWindow};
    let mut s = Session::launch(kind, rom);
    run_paused(&mut s, 2.0);
    let (main, ins) = s.instruments();
    s.show(main, &ins, 1, Pick::Named("Open-loop fuel (λ)"), Pick::Default, true);
    let tables = s.ins_tab(ViewTab::Tables);
    let row = s.cx.update_window(main, |_, _, cx| tables.read(cx).table_row(cx)).expect("main");
    drop(tables);
    let windows = s.cx.update(|cx| cx.windows().len());
    s.app(|a, _, cx| a.tear_off(ViewTab::Tables, None, cx));
    s.cx.run_until_parked();
    s.run(1.0);
    let torn = s.app(|a, _, _| a.torn.first().copied()).expect("Tables torn off");
    assert_eq!((torn.tab, s.cx.update(|cx| cx.windows().len())), (ViewTab::Tables, windows + 1), "a window of its own");
    assert!(s.app(|a, _, _| !a.docked_tabs().contains(&ViewTab::Tables) && a.view != ViewTab::Tables), "the tab left the strip");
    assert_eq!(s.app(|a, _, _| a.settings.torn.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()), vec!["Tables".to_string()], "the settings keep the window");
    let torn_view = |s: &mut Session| {
        s.cx.update_window(torn.window, |_, w, cx| gpui_kit::base::Root::read(w, cx).view().clone().downcast::<TornWindow>()).expect("window").expect("torn view")
    };
    let tv = torn_view(&mut s);
    let ins2 = s.cx.update(|cx| match tv.read(cx).view() {
        TornView::Instruments(v) => v.clone(),
        _ => panic!("Tables in the window"),
    });
    assert_eq!(s.cx.update_window(torn.window, |_, _, cx| ins2.read(cx).table_row(cx)).expect("torn"), row, "the table chosen came with it");
    let b = s.draw(torn.window);
    assert!(b.contains_key("torn-line") && b.contains_key("torn-run-chip") && b.contains_key("torn-body"), "Dock and the transport above the view");
    s.shot(out, "182-torn-tables", torn.window);
    // The strip reorders by a drop: Authoring before Hex.
    s.app(|a, _, cx| a.move_tab(ViewTab::Authoring, ViewTab::Hex, cx));
    assert_eq!(s.app(|a, _, _| a.docked_tabs()), vec![ViewTab::Emulator, ViewTab::Instruments, ViewTab::Curves, ViewTab::Constants, ViewTab::Edits, ViewTab::Authoring, ViewTab::Hex]);
    // Window > Dock Tables: the window closes, the tab is back and shown, with its table.
    // (The views are let go first: the torn-off view docks when it is released.)
    drop((tv, ins2));
    let i = ViewTab::ALL.iter().position(|&t| t == ViewTab::Tables).expect("listed");
    s.cx.update_window(main, |_, w, cx| w.dispatch_action(Box::new(crate::app::DockTab(i)), cx)).expect("main window");
    s.cx.run_until_parked();
    s.draw(main);
    s.cx.run_until_parked();
    assert_eq!((s.cx.update(|cx| cx.windows().len()), s.app(|a, _, _| (a.torn.len(), a.view))), (windows, (0, ViewTab::Tables)), "docked back and shown");
    assert!(s.app(|a, _, _| a.settings.torn.is_empty()), "the settings drop the window");
    let ins3 = s.ins_tab(ViewTab::Tables);
    assert_eq!(s.cx.update_window(main, |_, _, cx| ins3.read(cx).table_row(cx)).expect("main"), row, "and its table with it");
    // Cmd-W in a torn-off window docks it too.
    s.app(|a, _, cx| a.tear_off(ViewTab::Hex, None, cx));
    s.cx.run_until_parked();
    let hex = s.app(|a, _, _| a.torn.first().map(|x| x.window)).expect("Hex torn off");
    s.draw(hex);
    s.key(hex, "cmd-w");
    s.cx.run_until_parked();
    assert_eq!(s.app(|a, _, _| (a.torn.len(), a.view)), (0, ViewTab::Hex), "Cmd-W docked Hex");
    // A drag of the Instruments tab onto the content tears it off at the release point.
    let from = s.centre_in(main, ViewTab::Instruments.probe());
    let to = s.centre_in(main, "view-body");
    let (p0, p1) = (point(px(from.0), px(from.1)), point(px(to.0), px(to.1)));
    let events = [
        MouseMoveEvent { position: p0, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input(),
        MouseDownEvent { button: MouseButton::Left, position: p0, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }.to_platform_input(),
        MouseMoveEvent { position: point(p0.x, p0.y + px(20.)), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() }.to_platform_input(),
        MouseMoveEvent { position: p1, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() }.to_platform_input(),
        MouseUpEvent { button: MouseButton::Left, position: p1, modifiers: Modifiers::default(), click_count: 1 }.to_platform_input(),
    ];
    for ev in events {
        s.draw(main);
        s.cx.update_window(main, |_, w, cx| {
            w.dispatch_event(ev, cx);
        })
        .expect("main window");
        s.cx.run_until_parked();
    }
    s.cx.run_until_parked();
    assert_eq!(s.app(|a, _, _| a.torn.iter().map(|x| x.tab).collect::<Vec<_>>()), vec![ViewTab::Instruments], "the drag tore Instruments off");
    // Quit with it torn off: the next launch opens it again, where it was.
    let kept = s.app(|a, _, _| a.settings.torn.clone());
    crate::app::set_quitting();
    drop(s);
    crate::app::clear_quitting();
    let mut s = Session::relaunch(kind, rom);
    run_paused(&mut s, 1.0);
    s.cx.run_until_parked();
    let main = s.main;
    assert_eq!(s.app(|a, _, _| (a.torn.iter().map(|x| x.tab).collect::<Vec<_>>(), a.settings.torn.clone())), (vec![ViewTab::Instruments], kept), "the next launch re-opens it");
    // Docked again so the settings end as they began.
    let i = ViewTab::ALL.iter().position(|&t| t == ViewTab::Instruments).expect("listed");
    s.cx.update_window(main, |_, w, cx| w.dispatch_action(Box::new(crate::app::DockTab(i)), cx)).expect("main window");
    s.cx.run_until_parked();
    assert!(s.app(|a, _, _| a.torn.is_empty() && a.settings.torn.is_empty()), "Window > Dock docked it");
    s.app(|a, _, cx| a.move_tab(ViewTab::Hex, ViewTab::Authoring, cx));
}

/// Workspace tabs W1 (workspace-tabs.md): Hex and Authoring are tabs of the main window (180,
/// 181), their shortcuts select them and open no window, a bottom-panel item of the View menu
/// brings the Emulator back, and with no ROM the tabs cannot be selected.
fn view_tabs(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::app::ViewTab;
    let mut s = Session::launch(kind, rom);
    run_paused(&mut s, 2.0);
    let windows = s.cx.update(|cx| cx.windows().len());
    let main = s.main;
    for (action, tab, name) in [(Box::new(crate::app::OpenHex) as Box<dyn Action>, ViewTab::Hex, "180-tab-hex"), (Box::new(crate::app::OpenAuthoring), ViewTab::Authoring, "181-tab-authoring")] {
        s.cx.update_window(main, |_, w, cx| w.dispatch_action(action, cx)).expect("main window");
        s.cx.run_until_parked();
        s.draw(main);
        s.cx.run_until_parked();
        s.run(1.0);
        assert_eq!(s.app(|a, _, _| a.view), tab, "{name}: the shortcut selects the tab");
        let b = s.draw(main);
        assert!(b.contains_key("view-tabs") && b.contains_key("view-body") && !b.contains_key("cpu"), "{name}: the strip and the tab's view, not the Emulator's panels");
        s.shot(out, name, main);
    }
    assert!(s.app(|a, _, _| a.views.hex.is_some() && a.views.authoring.is_some()), "each view built once, kept");
    assert_eq!(s.cx.update(|cx| cx.windows().len()), windows, "no window opened");
    s.cx.update_window(main, |_, w, cx| w.dispatch_action(Box::new(crate::app::ShowMemory), cx)).expect("main window");
    s.cx.run_until_parked();
    assert_eq!(s.app(|a, _, _| (a.view, a.tab)), (ViewTab::Emulator, BottomTab::Memory), "View > Memory brings the Emulator back");
    drop(s);
    let mut s = Session::launch(kind, Path::new("/nonexistent/rom.bin"));
    let main = s.main;
    for action in [Box::new(crate::app::OpenHex) as Box<dyn Action>, Box::new(crate::app::OpenAuthoring), Box::new(crate::app::OpenInstruments)] {
        s.cx.update_window(main, |_, w, cx| w.dispatch_action(action, cx)).expect("main window");
    }
    s.cx.run_until_parked();
    assert_eq!(s.app(|a, _, _| a.view), ViewTab::Emulator, "with no ROM no tab but the Emulator is selected");
}

/// The Faults tab (faults plan F2) on the main ROM, the engine idling hot.
/// - 152: the ECT connector pulled and TP shorted to ground for 30 s, added through the tab's
///   command path; the Faults tab lists both, active.
/// - 153: the Dashboard from 152: the FAULT badge on the ECT and Load dials.
fn faults_tab(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use eec_emu::faults::parse_spec;
    use eec_emu::session::Command as C;
    let mut s = Session::launch(kind, rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    let at = s.centre("@engine-hot");
    s.click(at);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 30.0, "152: idling", |a| a.machine.engine().is_some_and(|e| e.state.rpm > 600.0));
    run_paused(&mut s, 1.0);
    s.app(|a, _, _| {
        for spec in ["ect open", "tps counts 600 for 30"] {
            a.machine.fault_command(C::FaultAdd { spec: parse_spec(spec).unwrap() }, crate::machine::Origin::Ui).unwrap();
        }
    });
    run_paused(&mut s, 0.5);
    s.tab(BottomTab::Faults);
    s.shot_main(out, "152-faults-tab");
    let (win, ins) = s.instruments();
    s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
    s.snap(out, "153-faults-dash-badge", win);
    drop(s);
}

/// T4J1 (`EEC_SHOTS_T4J1_ROM`) with its Roots supercharger (boost plan B2).
/// - 142: Engine, Hot, State, Start, 10x until the engine runs, the dyno at 3000 rpm with the
///   throttle at 100 %, 15 s, paused: the Boost group (MAP with the Engine column, Boost, Blower
///   speed, Bypass 0 % open, Charge temp, Boost solenoid 100 %) and the State pane's LSO lamps
///   with SBS lit.
/// - 143: 142 with the throttle at 20 %, 10 s: MAP below baro, Bypass open, Boost solenoid 0 %.
fn t4j1_boost(kind: ThemeKind, out: &mut Out) {
    let Some(rom) = env_rom("EEC_SHOTS_T4J1_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "142: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 30.0, "142: running", |a| a.machine.engine().is_some_and(|e| e.state.rpm > 600.0));
    // The dyno at 3000 rpm and the throttle, from the Vehicle tab's sliders.
    let set = |s: &mut Session, throttle: f32| {
        s.app(|a, window, cx| {
            a.engine_sliders.rpm.update(cx, |st, cx| st.set_value(3000.0, window, cx));
            a.engine_sliders.throttle.update(cx, |st, cx| st.set_value(throttle, window, cx));
            a.set_inputs(|_| {});
            a.engine_ui(EngineSettings { hold: Some(true), ..EngineSettings::default() });
            cx.notify();
        });
    };
    set(&mut s, 100.0);
    run_paused(&mut s, 15.0);
    let (boost, bypass, duty, sbs) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("142: the engine");
        let b = e.out.boost.expect("142: a charged engine");
        let sbs = a.machine.cpu().map_or(0, |c| c.bus.periph.lso >> 4 & 1);
        (b.boost_kpa, b.bypass, e.out.boost_duty, sbs)
    });
    assert!(boost > 40.0 && bypass < 0.01 && duty.is_some_and(|d| d > 0.9) && sbs == 1, "142: boost {boost:.1} kPa, bypass {bypass:.2}, SBS {duty:?}");
    println!("142: {:.1} s emulated, boost {boost:.1} kPa", emulated_s(&mut s));
    s.shot_main(out, "142-t4j1-boost-wot");
    set(&mut s, 20.0);
    run_paused(&mut s, 10.0);
    let (boost, bypass, duty) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("143: the engine");
        let b = e.out.boost.expect("143: a charged engine");
        (b.boost_kpa, b.bypass, e.out.boost_duty)
    });
    assert!(boost < 0.0 && bypass > 0.9 && duty.is_some_and(|d| d < 0.1), "143: boost {boost:.1} kPa, bypass {bypass:.2}, SBS {duty:?}");
    s.shot_main(out, "143-t4j1-boost-part");
    drop(s);
}

/// A naturally aspirated engine (`EEC_SHOTS_ROM`, A9L by default) on the Engine plant at idle.
/// - 144: the Boost group drawn disabled, the mouse on Boost (its definition and "Naturally
///   aspirated").
fn natural_boost(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "144: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 30.0, "144: idling", |a| a.machine.engine().is_some_and(|e| e.state.rpm > 600.0));
    run_paused(&mut s, 3.0);
    assert!(s.app(|a, _, _| a.machine.engine().is_some_and(|e| e.out.boost.is_none())), "144: naturally aspirated");
    let at = s.centre("@readout-boost");
    s.hover(at);
    s.shot_main(out, "144-natural-boost-disabled");
    // B5: A9L maps no MAP or duty reading: the dial and the bar dimmed, the dial's reason.
    let (win, ins) = s.instruments();
    s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
    let at = s.centre_in(win, "@dash-map");
    s.hover_in(win, at);
    s.snap(out, "151-natural-dash-map-disabled", win);
    drop(s);
}

/// ANTI (`EEC_SHOTS_ANTI_ROM`) closing its own boost loop on its turbo (boost plan B4).
/// - 145: Engine, Hot, State, Start, 10x until it runs, the dyno at 4500 rpm with the rollers at
///   60 mph and the throttle at 100 %, 15 s, paused: the MAP row with its Engine and ECU columns,
///   Boost, Turbo speed, Wastegate, Boost solenoid, Charge temp.
/// - 146: 145 with the Inputs pane (HSI2 lit at its frequency).
/// - 147: Instruments from 145, Tables: the boost target (0xC5E0) with its live cursor.
/// - 148: 145 with "Wastegate stuck shut" on, 10x until the overboost cut (Reb.6), paused, the
///   Codes pane: code 353 stored.
fn anti_boost(kind: ThemeKind, out: &mut Out) {
    let Some(rom) = env_rom("EEC_SHOTS_ANTI_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "145: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 40.0, "145: running", |a| a.machine.engine().is_some_and(|e| e.state.rpm > 600.0));
    s.app(|a, window, cx| {
        a.engine_sliders.rpm.update(cx, |st, cx| st.set_value(4500.0, window, cx));
        a.engine_sliders.throttle.update(cx, |st, cx| st.set_value(100.0, window, cx));
        a.set_inputs(|_| {});
        a.engine_ui(EngineSettings { hold: Some(true), mph: Some(60.0), ..EngineSettings::default() });
        cx.notify();
    });
    run_paused(&mut s, 15.0);
    let (plant, ecu, target, codes) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("145: the engine");
        let r = a.machine.readings().expect("145: the dashboard");
        let target = a.machine.cpu().map_or(0, |c| c.bus.peek16(0x02E4));
        let codes = a.machine.cpu().map_or(vec![], |c| (0..11u16).map(|i| c.bus.peek8(0x0758 + i)).collect::<Vec<_>>());
        (e.out.boost.map_or(0.0, |b| b.map_kpa), r.map_inhg.unwrap_or(0.0) * 3.386389, (target as f64 + 1211.0) / 897.55 * 3.386389, codes)
    });
    assert!(plant > 160.0 && (plant - ecu).abs() < 3.0 && (plant - target).abs() < 10.0, "145: MAP {plant:.1} kPa, the module's {ecu:.1}, target {target:.1}");
    assert!(codes.iter().all(|&c| c == 0), "145: no code");
    println!("145: {:.1} s emulated, MAP {plant:.1} kPa against {target:.1}", emulated_s(&mut s));
    s.shot_main(out, "145-anti-boost-wot");
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    s.shot_main(out, "146-anti-boost-inputs");
    let (win, ins) = s.instruments();
    s.show(win, &ins, 1, Pick::Named("Boost target (TP x RPM)"), Pick::Default, false);
    s.shot(out, "147-anti-boost-target-live", win);
    // B5: the Dashboard's MAP dial and the solenoid's duty bar (WGCV), live.
    s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
    let b = s.draw(win);
    assert!(b.contains_key("@dash-map") && b.contains_key("@dash-duty"), "149: the MAP dial and the duty bar");
    s.shot(out, "149-anti-dash-map-duty", win);
    let at = s.centre_in(win, "@dash-map");
    s.hover_in(win, at);
    s.snap(out, "150-anti-dash-map-tip", win);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    s.app(|a, _, _| a.engine_ui(EngineSettings { wastegate_shut: Some(true), ..EngineSettings::default() }));
    s.app(|a, _, _| {
        a.start_run();
        a.rebase_clock();
    });
    run_until(&mut s, 30.0, "148: the overboost cut", |a| a.machine.cpu().is_some_and(|c| c.bus.peek8(0xEB) & 0x40 != 0));
    run_paused(&mut s, 2.0);
    let stored = s.app(|a, _, _| a.machine.cpu().map_or(0, |c| c.bus.peek8(0x0760)));
    assert_eq!(stored & 8, 8, "148: code 353 (index 67) stored");
    s.shot_main(out, "148-anti-overboost-cut");
    drop(s);
}

/// Runs the emulator a frame at a time until `done` holds of the app (at most `wall` seconds of
/// wall time), then pauses it. Panics if it never holds, naming `what`.
fn run_until(s: &mut Session, wall: f64, what: &str, done: impl Fn(&EecApp) -> bool) {
    let step = crate::run_loop::TICK.as_secs_f64();
    let mut waited = 0.0;
    while !s.app(|a, _, _| done(a)) {
        assert!(waited < wall, "{what}: not reached in {wall} s");
        s.run(step);
        waited += step;
    }
    s.app(|a, _, _| a.pause());
}

/// The start-phase strip on the dashboard (49-51), from the key Off: priming after the key goes
/// On, cranking on Start, and warming up with its checklist.
fn phases(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use eec_emu::phase::StartPhase;
    use eec_emu::power::KeyPosition;
    let phase = |a: &EecApp| a.machine.phase().map(|r| r.phase);
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(2.0);
    s.app(|a, _, cx| {
        a.set_inputs(|i| i.plant = Plant::Engine);
        cx.notify();
    });
    s.run(0.5);
    // The Dashboard, shown with no time run (show() runs a second, longer than the prime).
    let (win, ins) = s.instruments();
    let view = ins.clone();
    s.cx.update_window(win, |_, _, cx| view.update(cx, |v, cx| v.show(0, Pick::Default, Pick::Default, false, cx))).expect("Instruments");
    s.app(|a, _, _| a.set_key(KeyPosition::Off));
    s.run(0.5);
    assert_eq!(s.app(|a, _, _| phase(a)), Some(StartPhase::Unpowered), "the key Off");
    s.app(|a, _, _| a.set_key(KeyPosition::On));
    run_until(&mut s, 2.0, "priming", |a| a.machine.phase().is_some_and(|r| r.phase == StartPhase::Prime && r.prime_left_s.is_some_and(|l| l < 0.5)));
    let b = s.draw(win);
    assert!(b.contains_key("dash-key-row") && b.contains_key("@dash-key"), "the dashboard's key row");
    let ([_, ly, _, lh], [_, ky, _, _]) = (b["dash-lamps"], b["dash-key-row"]);
    assert!(ky >= ly + lh, "the key row under the lamps");
    s.shot(out, "49-dash-prime", win);
    // Start until the engine runs; the strip while it cranks.
    s.app(|a, _, _| a.start_engine());
    run_until(&mut s, 2.0, "cranking", |a| phase(a) == Some(StartPhase::Crank));
    s.shot(out, "50-dash-crank", win);
    // Through the crank, a frame at a time: every HSO channel that switches with a period up to
    // `max_period` is lit with its rate. (A9L fires its injectors every PIP while cranking, 13.3 Hz
    // at 200 rpm, so they are lit at any window; the slow cases are the unit tests'.)
    let hso = |a: &EecApp| {
        let p = &a.machine.cpu().expect("ROM").bus.periph;
        (0..crate::controls::HSO_CHANNELS)
            .map(|ch| {
                let r = &p.hso_edges[ch];
                let act = crate::controls::Activity::of(r, p.states, p.states_per_second);
                (ch, r.last_period().filter(|&t| t <= crate::controls::max_period(p.states_per_second)), act.lit && act.rate.is_some())
            })
            .collect::<Vec<_>>()
    };
    // The HSO lamps while cranking (State, scrolled to its end), shot 10 frames in.
    s.scroll("periph", 0., -100.);
    s.app(|a, _, _| a.start_run());
    let mut frames = 0;
    while s.app(|a, _, _| phase(a) == Some(StartPhase::Crank)) && frames < 60 {
        if frames == 10 {
            s.app(|a, _, _| a.pause());
            s.shot_main(out, "53-crank-hso");
            s.app(|a, _, _| a.start_run());
        }
        let chans = s.app(|a, _, _| hso(a));
        if frames == 0 {
            let periods: Vec<String> = chans.iter().filter_map(|(ch, t, _)| t.map(|t| format!("HSO{ch} {:.2} Hz", eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64 / t as f64))).collect();
            println!("crank: {}", periods.join(", "));
        }
        let unlit: Vec<usize> = chans.iter().filter(|(_, t, lit)| t.is_some() && !lit).map(|c| c.0).collect();
        assert!(unlit.is_empty(), "crank frame {frames}: HSO {unlit:?} switching but unlit");
        s.run(crate::run_loop::TICK.as_secs_f64());
        frames += 1;
    }
    println!("crank: {frames} frames checked");
    assert!(frames > 10, "the crank lasted {frames} frames");
    // At 10x until warm-up, after the after-start enrichment.
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
        a.start_run();
    });
    run_until(&mut s, 20.0, "warm-up", |a| a.machine.phase().is_some_and(|r| r.phase == StartPhase::WarmUp && r.atmr1.is_some_and(|t| t >= 50.0)));
    s.shot(out, "51-dash-warm-up", win);
    // The main window's strip and status segment, with the Vehicle tab.
    s.tab(BottomTab::Vehicle);
    let b = s.draw(s.main);
    assert!(b.contains_key("veh-phase") && b.contains_key("status-phase"), "the Vehicle tab's strip and the status bar's phase");
}

/// The cluster looks (154-165, View > Cluster): the engine started and run at 10x to closed loop,
/// then the Dashboard in Standard, Sport, Digital and Classic at idle, on the dyno and in the red
/// zone. Every look keeps the dashboard's panels where they are (Digital's strip tachometer
/// paints over the centre column's top, which its gear row leaves empty).
fn clusters(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::cluster::{self, ClusterKind};
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, cx| {
        a.set_inputs(|i| i.plant = Plant::Engine);
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
        a.start_run();
        cx.notify();
    });
    run_until(&mut s, 60.0, "closed loop", |a| a.machine.readings().is_some_and(|r| r.closed_loop));
    s.run(1.0);
    s.app(|a, _, _| a.pause());
    let (win, ins) = s.instruments();
    s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
    let mut first: Option<Panels> = None;
    for (n, k) in (154..).zip(ClusterKind::ALL) {
        s.app(|a, _, cx| a.set_cluster(k, cx));
        let mut b = s.draw(win);
        b.retain(|name, _| !name.starts_with('@'));
        match &first {
            None => first = Some(b),
            Some(f) => assert_eq!(f, &b, "{}: the same layout as Standard", k.key()),
        }
        s.shot(out, &format!("{n}-cluster-{}", k.key()), win);
    }
    // On the dyno (a test cell holding the engine speed, the rollers turning): at 4500 rpm and
    // 60 mph every look with its sweeps lit (158-161), then at 6300 rpm and 95 mph in the red
    // zone (162-165). Each look's draw is timed over 20 frames.
    for (first_shot, rpm, mph) in [(158, 4500.0, 60.0), (162, 6300.0, 95.0)] {
        s.app(|a, window, cx| {
            a.engine_sliders.rpm.update(cx, |st, cx| st.set_value(rpm, window, cx));
            a.engine_sliders.throttle.update(cx, |st, cx| st.set_value(45.0, window, cx));
            a.engine_sliders.mph.update(cx, |st, cx| st.set_value(mph, window, cx));
            a.set_inputs(|_| {});
            a.engine_ui(EngineSettings { hold: Some(true), mph: Some(mph as f64), gear: Some(4), ..EngineSettings::default() });
            cx.notify();
        });
        run_paused(&mut s, 4.0);
        s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
        for (n, k) in (first_shot..).zip(ClusterKind::ALL) {
            s.app(|a, _, cx| a.set_cluster(k, cx));
            let t0 = std::time::Instant::now();
            for _ in 0..20 {
                s.draw(win);
            }
            println!("{}: {:.1} ms a frame", k.key(), t0.elapsed().as_secs_f64() * 1000.0 / 20.0);
            s.shot(out, &format!("{n}-cluster-{}-{rpm:.0}", k.key()), win);
        }
    }
    s.app(|a, _, cx| a.set_cluster(ClusterKind::Standard, cx));
    assert_eq!(cluster::kind(), ClusterKind::Standard);
}

/// The ignition key (47, 48): the toolbar's key and the Vehicle header's rotary, by clicks, a
/// pointer held on Start and let go outside it, C down and up, and `[` and `]`; then Start to a
/// running engine (47) and the tooltip of the rotary's Start (48).
fn key_switch(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::key_switch::KEY_SEG_W;
    use eec_emu::power::KeyPosition::{self, *};
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(2.0);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine);
    let b = s.draw(s.main);
    assert!(b.contains_key("@tb-key") && b.contains_key("@veh-key"), "the toolbar's key and the Vehicle header's");
    let key = |s: &mut Session| -> (KeyPosition, bool) { s.app(|a, _, _| (a.machine.power().key(), a.machine.power().module_on())) };
    // Off and back to On by clicks on the toolbar's key.
    s.click_segment("@tb-key", 0, KEY_SEG_W);
    assert_eq!(key(&mut s), (Off, false), "Off by a click");
    s.run(0.5);
    s.click_segment("@tb-key", 2, KEY_SEG_W);
    assert_eq!(key(&mut s), (On, true), "On by a click");
    s.run(0.5);
    // Start held on the toolbar: the starter turns while the pointer is down, and a pointer let
    // go outside the control lets it go.
    let start = s.segment_centre("@tb-key", 3, KEY_SEG_W);
    s.button(start, true);
    assert_eq!(key(&mut s).0, Start, "held while the pointer is down");
    s.run(0.2);
    assert_eq!(key(&mut s).0, Start, "still held");
    s.button((640., 300.), false);
    assert_eq!(key(&mut s).0, On, "a pointer let go outside lets the starter go");
    // C held: the starter turns until C comes up.
    let main = s.main;
    s.key(main, "c");
    assert_eq!(key(&mut s).0, Start, "C presses the starter");
    s.run(0.2);
    s.key_up(main, "c");
    assert_eq!(key(&mut s).0, On, "C up lets it go");
    s.key(main, "[");
    assert_eq!(key(&mut s), (Acc, false), "[ steps to Acc");
    s.key(main, "]");
    assert_eq!(key(&mut s), (On, true), "] steps back to On");
    // Start until the engine runs; the key springs back to On.
    s.run(1.0);
    s.app(|a, _, _| a.start_engine());
    s.run(6.0);
    let running = s.app(|a, _, _| a.machine.engine().map(|e| e.mode()));
    assert_eq!((key(&mut s), running), ((On, true), Some(eec_emu::engine::EngineMode::Run)), "running, the key back at On");
    s.app(|a, _, _| a.pause());
    s.shot_main(out, "47-vehicle-key");
    let at = s.centre("@key-start");
    s.hover(at);
    s.snap(out, "48-key-tooltip", main);
}

/// Copy details: the Copy button of a table and of a curve puts its lookup details on the
/// clipboard and toasts in the Instruments window.
fn copy_details_checks(s: &mut Session, out: &mut Out, win: AnyWindowHandle, ins: &Entity<Instruments>) {
    let notes = |s: &mut Session| s.cx.update_window(win, |_, w, cx| w.notifications(cx).len()).expect("Instruments");
    s.show(win, ins, 1, Pick::Named("Injector timing (end of injection)"), Pick::Named("Closed-throttle spark vs RPM"), false);
    let (shown, before) = (s.app(|a, _, _| a.toasts_shown), notes(s));
    let at = s.centre_in(win, "@copy-details-table");
    s.click_in(win, at);
    let text = s.cx.update(|cx| cx.read_from_clipboard()).and_then(|c| c.text()).expect("text on the clipboard");
    assert!(text.starts_with("# Table 0x9160\n") && text.contains("[table.inj_timing]"), "{text}");
    assert_eq!(s.app(|a, _, _| a.toasts_shown), shown + 1, "the copy was toasted");
    assert!(notes(s) > before, "in the Instruments window");
    s.shot(out, "46-tables-copy-details", win);
    // The toast sits over the Copy buttons until it times out, which the test clock never lets
    // it do: dismiss it, as the time would.
    s.cx.update_window(win, |_, w, cx| w.clear_notifications(cx)).expect("Instruments");
    s.show(win, ins, 2, Pick::Named("Injector timing (end of injection)"), Pick::Named("Closed-throttle spark vs RPM"), false);
    let at = s.centre_in(win, "@copy-details-curve");
    s.click_in(win, at);
    let text = s.cx.update(|cx| cx.read_from_clipboard()).and_then(|c| c.text()).expect("text on the clipboard");
    assert!(text.starts_with("# Curve 0x94AC\n"), "{text}");
}

/// L9, L11, L13 in the Instruments window (with the emulator running a routine).
fn instruments_checks(s: &mut Session, win: AnyWindowHandle, ins: &Entity<Instruments>) {
    // L11: the dashboard's lamps are one row across the top.
    s.show(win, ins, 0, Pick::Default, Pick::Default, false);
    let b = s.draw(win);
    let ([_, ly, lw, lh], [_, by, bw, _]) = (b["dash-lamps"], b["ins-body"]);
    assert_eq!(lh, crate::instruments::DASH_LAMPS_H as i32, "one lamp row");
    assert!(ly < by + 20 && lw > bw / 2, "the lamps across the top: {:?}", b["dash-lamps"]);
    // L9: the transport and the app's keys work in Instruments. As a tab of the main window its
    // own transport is not drawn: the toolbar above carries it (workspace-tabs.md W1).
    assert!(!b.contains_key("ins-run-chip") && b.contains_key("@tb-open"), "the toolbar's transport, not the tab's own");
    assert!(s.app(|a, _, _| a.running()), "running at the start");
    s.key(win, "space");
    assert!(s.app(|a, _, _| !a.running()), "Space in Instruments pauses");
    let n = s.app(|a, _, _| a.machine.cpu().expect("ROM").stats.instructions);
    s.key(win, "s");
    assert_eq!(s.app(|a, _, _| a.machine.cpu().expect("ROM").stats.instructions), n + 1, "S in Instruments steps");
    s.key(win, "f10");
    assert_eq!(s.app(|a, _, _| a.machine.cpu().expect("ROM").stats.instructions), n + 2, "F10 in Instruments steps");
    s.key(win, "space");
    assert!(s.app(|a, _, _| a.running()), "Space in Instruments runs");
    let windows = s.cx.update(|cx| cx.windows().len());
    s.key(win, "cmd-i");
    assert_eq!((s.cx.update(|cx| cx.windows().len()), s.app(|a, _, _| a.view)), (windows, crate::app::ViewTab::Instruments), "Cmd-I in Instruments opens no second window");
    // L13: a click on the Tables list gives it the keys; the arrows, Home and End move the
    // selection.
    s.show(win, ins, 1, Pick::Default, Pick::Default, false);
    let tables = s.ins_tab(crate::app::ViewTab::Tables);
    let row = |s: &mut Session| s.cx.update_window(win, |_, _, cx| tables.read(cx).table_row(cx)).expect("Tables");
    let rows = s.cx.update_window(win, |_, _, cx| tables.read(cx).table_rows(cx)).expect("Tables");
    assert_eq!(row(s), Some(0), "the top row by default");
    let at = s.centre_in(win, "@list-sel");
    s.click_in(win, at);
    s.key(win, "down");
    assert_eq!(row(s), Some(1), "Down selects the next table");
    s.key(win, "end");
    assert_eq!(row(s), Some(rows - 1), "End selects the last");
    s.key(win, "up");
    assert_eq!(row(s), Some(rows - 2), "Up selects the one above");
    s.key(win, "home");
    assert_eq!(row(s), Some(0), "Home selects the first");
}

/// L10 and §5.4: the menu bar is set with every menu and its check marks, and the new keys act
/// (tabs, right column, speed, go-to focus, Esc, theme).
fn shortcuts(kind: ThemeKind, rom: &Path) {
    let mut s = Session::launch(kind, rom);
    let main = s.main;
    let names = s.cx.update(|cx| cx.get_menus()).expect("the menu bar is set").iter().map(|m| m.name.to_string()).collect::<Vec<_>>();
    assert_eq!(names, ["EEC-IV", "File", "Run", "View", "Window"]);
    for (keys, tab) in [("cmd-2", BottomTab::HsoLog), ("cmd-3", BottomTab::Trace), ("cmd-4", BottomTab::Vehicle), ("cmd-5", BottomTab::Routines), ("cmd-1", BottomTab::Memory)] {
        s.key(main, keys);
        assert_eq!(s.app(|a, _, _| a.tab), tab, "{keys}");
    }
    for (keys, pane) in [("alt-cmd-2", RightPane::Inputs), ("alt-cmd-3", RightPane::Codes), ("alt-cmd-1", RightPane::State)] {
        s.key(main, keys);
        assert_eq!(s.app(|a, _, _| a.right), pane, "{keys}");
    }
    for (keys, speed) in [("ctrl-2", Speed::X10), ("ctrl-3", Speed::Max), ("ctrl-1", Speed::X1)] {
        s.key(main, keys);
        assert_eq!(s.app(|a, _, _| a.speed), speed, "{keys}");
    }
    // Cmd-L puts the keys in go-to (Space then types, and does not run); Esc gives them back.
    s.key(main, "cmd-l");
    assert!(s.app(|a, window, cx| a.goto_input.read(cx).focus_handle(cx).is_focused(window)), "Cmd-L focuses go-to");
    s.key(main, "space");
    assert!(s.app(|a, _, _| !a.running()), "Space in go-to does not run");
    s.key(main, "escape");
    assert!(s.app(|a, window, _| a.focus.is_focused(window)), "Esc returns the keys to the window");
    s.key(main, "space");
    assert!(s.app(|a, _, _| a.running()), "and Space runs again");
    // View > Theme: the theme changes and its check mark follows.
    let other = if kind == ThemeKind::Modern { ThemeKind::Retro } else { ThemeKind::Modern };
    let action: Box<dyn Action> = if other == ThemeKind::Retro { Box::new(crate::app::ThemeRetro) } else { Box::new(crate::app::ThemeModern) };
    s.cx.update_window(main, |_, w, cx| w.dispatch_action(action, cx)).expect("main window");
    s.cx.run_until_parked();
    s.draw(main);
    assert_eq!(theme::kind(), other, "View > Theme");
    let checked = |s: &mut Session, name: &str| {
        let menus = s.cx.update(|cx| cx.get_menus()).expect("menus");
        let view = menus.iter().find(|m| m.name.as_ref() == "View").expect("View");
        let theme = view.items.iter().find_map(|i| match i { OwnedMenuItem::Submenu(m) if m.name.as_ref() == "Theme" => Some(m), _ => None }).expect("Theme");
        theme.items.iter().any(|i| matches!(i, OwnedMenuItem::Action { name: n, checked: true, .. } if n.as_str() == name))
    };
    assert!(checked(&mut s, if other == ThemeKind::Retro { "Retro" } else { "Modern" }), "the menu marks the new theme");
    // The next launches draw in this run's theme again.
    s.cx.update(|cx| theme::apply(kind, cx));
}

/// Definition tooltips (38-45), with the engine running and the emulator paused: the interrupt
/// mask (a register), BIDI bit 3 (a pin by its signal name, then its port and bit), the Vehicle
/// tab's ECT row (a readout), an A/D meter the engine drives (the definition, then the source),
/// the rightmost status counter, the PIP pin the engine drives and its frequency and duty, and a
/// dashboard lamp in the Instruments window.
fn tooltips(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(2.0);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine);
    s.app(|a, _, _| a.start_engine());
    s.run(6.0);
    s.app(|a, _, _| a.pause());
    let main = s.main;
    let at = s.centre("@mask-08");
    s.hover(at);
    s.snap(out, "38-tooltip-mask", main);
    let at = s.centre("@bidi-3");
    s.hover(at);
    s.snap(out, "39-tooltip-bidi-pin", main);
    let at = s.centre("@readout-ect");
    s.hover(at);
    s.snap(out, "40-tooltip-vehicle-ect", main);
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    let at = s.centre("@ad-meter-8");
    s.hover(at);
    s.snap(out, "41-tooltip-driven-meter", main);
    // The rightmost status counter: a tooltip at the window's bottom right corner.
    let b = s.draw(main);
    let [x, y, w, h] = *b.get("status-counters").expect("the status counters");
    s.hover((x as f32 + w as f32 - 12., y as f32 + h as f32 / 2.));
    s.snap(out, "43-tooltip-status-counter", main);
    // A pin the engine drives: on its lamp and name, the definition with the pin, and the source;
    // on its frequency and duty, what they show.
    s.scroll("periph", 0., -30.);
    let b = s.draw(main);
    let [x, y, _, h] = *b.get("@hsi-0").expect("HSI pin 0");
    let mid = y as f32 + h as f32 / 2.;
    s.hover((x as f32 + theme::PIN_CONTROL_W + theme::PIN_NAME_W / 2., mid));
    s.snap(out, "44-tooltip-driven-pin", main);
    s.hover((x as f32 + theme::pin_row_w(theme::tok().t_note) - 30., mid));
    s.snap(out, "45-tooltip-pin-rate", main);
    let (win, view) = s.instruments();
    s.show(win, &view, 0, Pick::Default, Pick::Default, false);
    let at = s.centre_in(win, "@dash-lamp");
    s.hover_in(win, at);
    s.snap(out, "42-tooltip-dash-lamp", win);
}

/// L5: Run KOEO in the Codes segment runs the built-in self-test, shows its log, and the codes
/// it reads show in the Codes segment.
fn koeo(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(3.0);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 1, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Bench);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    assert_eq!(s.app(|a, _, _| a.right), RightPane::Codes);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running() && a.tab == BottomTab::Routines), "Run KOEO runs the self-test and shows its log");
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    for _ in 0..30 {
        if !s.app(|a, _, _| a.routine_running()) {
            break;
        }
        s.run(1.0);
    }
    let (status, failed) = s.app(|a, _, _| a.routine.as_ref().map(|r| (r.status.clone(), r.failed)).expect("the KOEO run"));
    assert_eq!((status, failed), (eec_emu::routine::RunStatus::Finished, 0), "KOEO passed");
    let codes = s.app(|a, _, _| a.machine.sto_blocks().iter().filter(|b| !b.codes.is_empty()).count());
    assert!(codes > 0, "the Codes segment has codes to show");
    s.app(|a, _, _| a.pause());
    s.shot_main(out, "36-koeo-codes");
}

/// The PIP generator at its lowest step (50 rpm), a signal slower than the least window: from
/// the second rise on, HSI0 is lit with its rate on every frame across several periods, where a
/// fixed 0.5 s window would lose the rate between rises (55, Inputs).
fn slow_pip(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::controls::{Activity, Kind, max_period, rate_window};
    use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
    let mut s = Session::launch(kind, rom);
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    s.scroll("periph", 0., -100.);
    // No vehicle: the PIP control's generator drives HSI0.
    s.app(|a, _, cx| {
        a.set_inputs(|i| {
            i.plant = Plant::None;
            i.pip_rpm = 50.0;
        });
        a.start_run();
        cx.notify();
    });
    s.run(1.0);
    assert!(s.app(|a, _, _| a.machine.pip_generated()), "the PIP generator drives HSI0");
    let pin = |a: &EecApp| {
        let p = &a.machine.cpu().expect("ROM").bus.periph;
        let ring = &p.hsi_edges[0];
        let act = match crate::controls::hsi_pin(&a.machine, 0, false).kind {
            Kind::Pulse(act) => act,
            k => panic!("HSI0 under the PIP generator: {k:?}"),
        };
        (act, ring.last_period(), ring.rate(p.states, rate_window(p.states_per_second)).is_some())
    };
    let period = s.app(|a, _, _| pin(a).1).expect("HSI0 has a period");
    assert!(period > rate_window(DEFAULT_STATES_PER_SECOND) / 2 && period <= max_period(DEFAULT_STATES_PER_SECOND), "a period of {period} states: slower than half the least window, at most max_period");
    println!("slow PIP: {:.2} Hz", eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64 / period as f64);
    let frames = (3 * period / (eec_emu::periph::DEFAULT_STATES_PER_SECOND * crate::run_loop::TICK.as_millis() as u64 / 1000)) as usize;
    let mut fixed_missed = 0;
    for f in 0..frames {
        let (act, _, fixed): (Activity, _, _) = s.app(|a, _, _| pin(a));
        assert!(act.lit && act.rate.is_some(), "frame {f}: HSI0 at 50 rpm unlit or without its rate: {act:?}");
        fixed_missed += usize::from(!fixed);
        if f == frames / 2 {
            s.app(|a, _, _| a.pause());
            s.shot_main(out, "55-pip-slow");
            s.app(|a, _, _| a.start_run());
        }
        s.run(crate::run_loop::TICK.as_secs_f64());
    }
    println!("slow PIP: lit with its rate in {frames} frames; a fixed 0.5 s window had no rate in {fixed_missed}");
    assert!(fixed_missed > 0, "the case is slow enough that a fixed 0.5 s window loses the rate");
}

/// KOEO at 10x, a frame at a time: the status bar's MIL lights for a pulse that began and ended
/// inside one frame (lit while the latch is already clear) during code output (56).
fn koeo_mil(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(3.0);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 1, PLANT_SEG_W);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running()), "Run KOEO runs the self-test");
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    let bit = s.app(|a, _, _| a.machine.mil_bit()).expect("the self-test profile names the MIL");
    let (mut lit, mut after_latch, mut shot) = (0, 0, false);
    let step = crate::run_loop::TICK.as_secs_f64();
    let mut frames = 0;
    while s.app(|a, _, _| a.routine_running()) {
        assert!(frames < 3000, "KOEO at 10x: not finished in {frames} frames");
        s.run(step);
        frames += 1;
        let (on, latch) = s.app(|a, _, _| (a.machine.lso_lit(a.lamp_since) >> bit & 1 == 1, a.machine.cpu().expect("ROM").bus.periph.lso >> bit & 1 == 1));
        lit += usize::from(on);
        if on && !latch {
            after_latch += 1;
            if !shot {
                // Running, so the lamps count from this frame's start (a pause shows the latch).
                s.shot_main(out, "56-koeo-mil-10x");
                shot = true;
            }
        }
    }
    println!("KOEO 10x: MIL lit in {lit} of {frames} frames, {after_latch} of them with the latch already clear");
    assert!(after_latch > 0, "the MIL lit for a pulse that ended inside a frame");
}

/// L7: the Break on menu in the disassembly header opens on a click, and its first item turns
/// breaking on breakpoints off (the count follows).
fn break_on(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    let on = s.app(|a, _, _| a.machine.break_on());
    assert!(on.breakpoints && on.illegal && on.watchdog, "all three on at launch");
    let (x, y) = s.centre("@break-on");
    s.click((x, y));
    let main = s.main;
    s.snap(out, "35-break-on-menu", main);
    // The menu opens under the button; its first row is Breakpoints.
    let b = s.draw(s.main)["@break-on"];
    s.click((x, (b[1] + b[3]) as f32 + 16.));
    let after = s.app(|a, _, _| a.machine.break_on());
    assert!(!after.breakpoints && after.illegal && after.watchdog, "the first item turned breakpoints off: {after:?}");
    assert_eq!(crate::panels::disasm::break_on_count(after), 2);

    // L8: a click selects a disassembly row; F9 toggles a breakpoint there, and at the PC with
    // no row selected.
    let pc = s.app(|a, _, _| a.machine.cpu().expect("ROM").pc);
    let d = s.draw(s.main)["disasm"];
    s.click((d[0] as f32 + 200., d[1] as f32 + 28. + 18. * 3. + 9.));
    let sel = s.app(|a, _, _| a.disasm_sel).expect("a click selects the row");
    assert_ne!(sel.1, pc);
    let f9 = |s: &mut Session| {
        s.cx.update_window(s.main, |_, w, cx| w.dispatch_keystroke(Keystroke::parse("f9").expect("keystroke"), cx)).expect("main window");
        s.cx.run_until_parked();
    };
    f9(&mut s);
    assert!(s.app(|a, _, _| a.machine.breakpoints().contains_at(sel.0, sel.1)), "F9 set a breakpoint on the selected row");
    s.snap(out, "37-disasm-selected-breakpoint", main);
    f9(&mut s);
    assert!(s.app(|a, _, _| !a.machine.breakpoints().contains_at(sel.0, sel.1)), "F9 again cleared it");
    s.app(|a, _, _| a.disasm_sel = None);
    f9(&mut s);
    assert!(s.app(|a, _, _| a.machine.breakpoints().contains(pc) && a.machine.breakpoints().len() == 1), "F9 with no row selected: the PC");
}

/// The colour of the main window's pixel at `at` (points), from the 2x render.
fn pixel(s: &mut Session, at: (f32, f32)) -> [u8; 3] {
    let main = s.main;
    s.draw(main);
    let img = s.cx.capture_screenshot(main).expect("offscreen capture");
    let p = img.get_pixel((at.0 * 2.0).round() as u32, (at.1 * 2.0).round() as u32).0;
    [p[0], p[1], p[2]]
}

fn rgb(c: Rgba) -> [u8; 3] {
    [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8)
}

/// The two checkboxes (Follow PC, Record) in the theme's frame: in Retro a white well in the
/// sunken bevel (never the accent fill), in Modern the kit's accent box; a click on the box or on
/// its label toggles it through the well drawn over it.
fn checkboxes(kind: ThemeKind, rom: &Path) {
    let mut s = Session::launch(kind, rom);
    assert!(s.app(|a, _, _| a.follow_pc), "Follow PC is on at launch");
    let [x, y, w, h] = s.draw(s.main)["@follow"];
    let (x, y) = (x as f32, y as f32);
    let t = theme::tok();
    let accent = rgb(t.c.accent);
    let centre = pixel(&mut s, (x + 6.0, y + 7.5));
    // The middle of the tick's column `i`, row `r` of its 3, and a point inside the well clear of
    // the tick (above column 0).
    let tick_at = |i: usize, r: f32| (x + theme::TICK_AT.0 + i as f32 + 0.5, y + theme::CHECKBOX_TOP + theme::TICK_AT.1 + theme::TICK_COLUMNS[i] + r + 0.5);
    let clear_at = (x + theme::TICK_AT.0 + 0.5, y + theme::CHECKBOX_TOP + theme::TICK_AT.1 + 0.5);
    match t.bevel {
        Some(b) => {
            assert_ne!(centre, accent, "Retro: the checked box is not the accent fill");
            assert_eq!(pixel(&mut s, (x + 0.25, y + 1.75)), rgb(b.shadow), "Retro: the well's outer top-left edge");
            assert_eq!(pixel(&mut s, clear_at), rgb(t.c.list), "Retro: the well clear of the tick");
            for (i, r) in [(0, 1.), (2, 1.), (2, 2.), (4, 0.), (6, 1.)] {
                let p = pixel(&mut s, tick_at(i, r));
                assert_eq!(p, rgb(t.c.text), "Retro: the tick at column {i} row {r}");
            }
        }
        // Clear of the tick (8 px from the box's top-left corner).
        None => assert_eq!(pixel(&mut s, (x + 10.0, y + 11.0)), accent, "Modern: the checked box is the accent"),
    }
    // A click on the box, then on the middle of the label, each toggles Follow PC.
    s.click((x + 6.0, y + 7.5));
    assert!(s.app(|a, _, _| !a.follow_pc), "a click on the box turned Follow PC off");
    s.click((x + 20.0 + (w as f32 - 20.0) / 2.0, y + h as f32 / 2.0));
    assert!(s.app(|a, _, _| a.follow_pc), "a click on the label turned it back on");
    // Record, on the Trace tab.
    s.tab(BottomTab::Trace);
    assert!(s.app(|a, _, _| !a.machine.trace_on), "Record is off at launch");
    let [x, y, _, _] = s.draw(s.main)["@trace-record"];
    let (x, y) = (x as f32, y as f32);
    if t.bevel.is_some() {
        assert_eq!(pixel(&mut s, (x + 6.0, y + 7.5)), rgb(t.c.list), "Retro: the unchecked well is the list colour");
        let at = (x + theme::TICK_AT.0 + 2.5, y + theme::CHECKBOX_TOP + theme::TICK_AT.1 + theme::TICK_COLUMNS[2] + 1.5);
        assert_eq!(pixel(&mut s, at), rgb(t.c.list), "Retro: no tick in the unchecked well");
    }
    s.click((x + 6.0, y + 7.5));
    assert!(s.app(|a, _, _| a.machine.trace_on), "a click on the box turned Record on");
}

/// L1: drag the split between the columns and the bottom panel; every tab keeps the new height,
/// and the next launch opens with it.
fn split(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    let before = s.draw(s.main)["bottom"];
    assert_eq!(before[3], crate::settings::BOTTOM_DEFAULT as i32, "the default height");
    let x = MAIN_SIZE.0 / 2.;
    s.drag((x, before[1] as f32), (x, before[1] as f32 - 120.));
    let dragged = s.draw(s.main)["bottom"];
    assert!((dragged[3] - before[3] - 120).abs() <= 2, "dragged 120 px up: {before:?} to {dragged:?}");
    for (_, tab) in crate::panels::bottom::TABS {
        s.tab(tab);
        assert_eq!(s.draw(s.main)["bottom"], dragged, "the height held on another tab");
    }
    s.tab(BottomTab::Memory);
    s.shot_main(out, "34-split-dragged");
    // L6: with the columns this short the register grid scrolls; PC, SP, PSW, the flags and the
    // states stay put.
    let before = s.draw(s.main);
    s.scroll("cpu", 40., -30.);
    let after = s.draw(s.main);
    assert_eq!(before["cpu-pinned"], after["cpu-pinned"], "the pinned block moved");
    assert!(after["cpu-registers"][1] < before["cpu-registers"][1], "the grid scrolled: {:?} to {:?}", before["cpu-registers"], after["cpu-registers"]);
    s.scroll("cpu", 40., 30.);
    // At most 60 % of the window, whatever the drag.
    let top = s.draw(s.main)["bottom"][1] as f32;
    s.drag((x, top), (x, 40.));
    let max = s.draw(s.main)["bottom"];
    let cap = crate::app::bottom_range(MAIN_SIZE.1).end;
    assert!(max[3] as f32 <= cap + 1.0 && max[3] as f32 >= cap - 1.0, "dragged to the top: {max:?}, cap {cap}");
    s.drag((x, max[1] as f32), (x, dragged[1] as f32));
    let back = s.draw(s.main)["bottom"];
    let saved = s.app(|a, _, _| a.settings.bottom);
    assert_eq!(saved as i32, back[3], "the settings hold the dragged height");
    drop(s);
    let mut s = Session::relaunch(kind, rom);
    assert_eq!(s.draw(s.main)["bottom"][3], back[3], "the next launch opens with the dragged height");
}

/// §3.1 message channels, in a launch of their own (a stop, a bad address and a toast change
/// what the other views would show).
fn messages(kind: ThemeKind, rom: &Path, out: &mut Out) {
    let mut s = Session::launch(kind, rom);
    s.app(|a, _, _| a.start_run());
    s.run(2.0);
    // A banner is a chip in the toolbar's free space: no panel moves and nothing is covered. Each
    // comes from Open ROM on a file that is not there, while the loaded ROM runs on.
    let before = s.draw(s.main);
    open_missing(&mut s, "base-tune.bin");
    assert!(s.app(|a, _, _| a.running() && a.banner.as_ref().is_some_and(|b| b.kind == BannerKind::Error)), "a failed open: an error banner, the ROM still running");
    s.shot_main(out, "52-banner-with-rom");
    // A long message is cut short on its one line; the close button stays in the toolbar.
    open_missing(&mut s, "a_very_long_rom_image_name_from_a_forum_dump_of_a_strategy.bin");
    let mut with = s.draw(s.main);
    let banner = with.remove("@banner").expect("the banner shows");
    let close = with.remove("@banner-close").expect("its close button shows");
    let slot = with.remove("@banner-slot").expect("its slot shows");
    let inside = |b: [i32; 4], o: [i32; 4]| b[0] >= o[0] && b[1] >= o[1] && b[0] + b[2] <= o[0] + o[2] && b[1] + b[3] <= o[1] + o[3];
    let tb = with["toolbar"];
    assert!(inside(banner, slot) && inside(slot, tb) && inside(close, banner), "the banner {banner:?} in its slot {slot:?} and its close button {close:?} inside the toolbar {tb:?}");
    let meets = |a: [i32; 4], b: [i32; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
    let covered: Vec<_> = with.iter().filter(|(n, b)| **n != "toolbar" && meets(**b, banner)).map(|(n, _)| *n).collect();
    assert!(covered.is_empty(), "the banner {banner:?} meets {covered:?}");
    assert_eq!(before, with, "a banner moved the panels");
    // The controls under the toolbar still take clicks, and the close button clears the banner.
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    assert_eq!(s.app(|a, _, _| a.right), RightPane::Inputs, "a click on Inputs with the banner up");
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    let at = s.centre("@banner-close");
    s.click(at);
    assert!(s.app(|a, _, _| a.banner.is_none()), "the close button clears the banner");

    // A breakpoint stop: the run chip says so, no banner.
    s.app(|a, _, _| a.pause());
    let pc = s.app(|a, _, _| {
        let pc = a.machine.cpu().expect("ROM").pc;
        a.machine.breakpoints_mut().toggle(pc);
        pc
    });
    s.app(|a, _, _| a.start_run());
    s.run(2.0);
    let (run, chip, banner) = s.app(|a, _, _| (a.run, run_chip(a.has_rom(), a.run).0, a.banner.is_some()));
    assert_eq!(run, RunState::Stopped(StopReason::Breakpoint(Loc::at(pc))), "the strategy came back to {pc:04X}");
    assert_eq!(chip, format!("Stopped  Breakpoint at {pc:04X}"));
    assert!(!banner, "a stop raised a banner");
    s.shot_main(out, "31-breakpoint-stop");
    // L8: the PC row's fill starts after the gutter, so the breakpoint dot sits on the list.
    let b = s.draw(s.main);
    let (g, f) = (b["pc-gutter"], b["pc-fill"]);
    assert!(f[0] >= g[0] + g[2], "the PC fill {f:?} covers the gutter {g:?}");

    // A bad address in go-to: the field is marked, no banner, nothing moves.
    let before = s.draw(s.main);
    s.app(|a, window, cx| {
        a.goto_input.update(cx, |st, cx| st.set_value("zz", window, cx));
        a.submit_goto(Goto::Disasm, window, cx);
    });
    let after = s.draw(s.main);
    assert!(s.app(|a, _, _| a.goto_invalid && a.banner.is_none()), "zz: the field is marked and no banner shows");
    assert_eq!(before, after, "the go-to error moved the panels");
    s.shot_main(out, "32-goto-invalid");
    // The text stayed selected in the field, so typing replaces it, and that edit clears the mark.
    s.cx.update_window(s.main, |_, w, cx| w.dispatch_keystroke(Keystroke::parse("2").expect("keystroke"), cx)).expect("main window");
    s.cx.run_until_parked();
    let (text, marked) = s.app(|a, _, cx| (a.goto_input.read(cx).value().to_string(), a.goto_invalid));
    assert_eq!(text, "2", "the bad text was kept selected in the field");
    assert!(!marked, "an edit clears the mark");

    // A routine's result is a toast while its log is out of view.
    let shown = s.app(|a, _, _| a.toasts_shown);
    s.app(|a, window, cx| {
        a.machine.breakpoints_mut().toggle(pc);
        a.routine_editor.update(cx, |t, cx| t.set_value("name Short check\nwait 1\n", window, cx));
        a.run_routine(cx);
    });
    assert!(s.app(|a, _, _| a.routine_running()), "the routine runs");
    s.run(3.0);
    let (done, toasts, notes) = s.app(|a, window, cx| (!a.routine_running(), a.toasts_shown, window.notifications(cx).len()));
    assert!(done, "the routine finished");
    assert_eq!(toasts, shown + 1, "its result was toasted (Memory tab in view)");
    assert!(notes >= 1, "the toast is in the window's notification list");
    assert!(s.app(|a, _, _| a.banner.is_none()), "and no banner");
    s.shot_main(out, "33-routine-toast");
}

/// Open ROM on `name` in the scratch folder, where no such file is (the dialog's read, then
/// [`EecApp::opened`]).
fn open_missing(s: &mut Session, name: &str) {
    let path = scratch_dir().join("missing").join(name);
    assert!(!path.exists(), "{} is there", path.display());
    s.app(|a, _, cx| {
        let rom = crate::machine::Rom::from_path(path.clone());
        a.opened(&path, rom);
        cx.notify();
    });
}

/// The harness's scratch folder (the one the settings file is in).
fn scratch_dir() -> PathBuf {
    env_path("EEC_UI_SETTINGS").and_then(|p| p.parent().map(Path::to_path_buf)).expect("EEC_UI_SETTINGS in a scratch folder")
}

/// The window's least width (main.rs) with a ROM whose file name is long, as many forum images'
/// are, and a failed open of another: the ROM chip's name is cut short, so the toolbar stays one
/// row and the banner keeps its least width, its close button inside it (54).
fn banner_narrow(kind: ThemeKind, rom: &Path, out: &mut Out) {
    use crate::panels::toolbar::{BANNER_MIN, ROM_NAME_MAX};
    let dir = beside_dir("long-names");
    let long = dir.join("12NC AU1 Ded LPG Sedan-FORD UPDATED maybe(NGIC9Z4).bin");
    std::fs::copy(rom, &long).expect("a copy of the ROM under a long name");
    let mut s = Session::launch_sized(kind, &long, crate::MIN_SIZE);
    s.app(|a, _, _| a.start_run());
    s.run(2.0);
    let before = s.draw(s.main);
    open_missing(&mut s, "12KD(updated to 22UA) Dedicated LPG Wagon(NGICA2X).bin");
    s.shot_main(out, "54-banner-narrow");
    let mut with = s.draw(s.main);
    let banner = with.remove("@banner").expect("the banner shows");
    let close = with.remove("@banner-close").expect("its close button shows");
    let chip = with["@rom-name"];
    let slot = with["@banner-slot"];
    let tb = with["toolbar"];
    let inside = |b: [i32; 4], o: [i32; 4]| b[0] >= o[0] && b[1] >= o[1] && b[0] + b[2] <= o[0] + o[2] && b[1] + b[3] <= o[1] + o[3];
    assert_eq!(tb[2], crate::MIN_SIZE.0 as i32, "the window's least width");
    assert!(tb[3] < 2 * banner[3], "the toolbar {tb:?} is one row");
    assert!(inside(banner, slot) && inside(slot, tb) && inside(close, banner) && inside(chip, tb), "the banner {banner:?} in its slot {slot:?}, its close button {close:?} and the ROM chip {chip:?} inside the toolbar {tb:?}");
    assert!(banner[2] >= BANNER_MIN as i32 - 1, "the banner {banner:?} at least {BANNER_MIN} wide");
    assert!(banner[0] + banner[2] <= chip[0], "the banner {banner:?} left of the ROM chip {chip:?}");
    assert!((chip[2] as f32) < ROM_NAME_MAX + 160.0, "the ROM chip {chip:?}: its name cut short");
    with.retain(|n, _| !n.starts_with('@'));
    let mut before = before;
    before.retain(|n, _| !n.starts_with('@'));
    assert_eq!(before, with, "a banner moved the panels");
}

/// The harness's library folder (`EEC_SHOTS_LIBRARY`; `shoot.sh` gives the repository's).
fn shots_library() -> Option<PathBuf> {
    env_path("EEC_SHOTS_LIBRARY")
}

/// An empty folder `name` under the scratch folder's `shots-beside/` for copies of the ROM: what
/// a ledger written beside an earlier copy left there is gone (made writable first).
fn beside_dir(name: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch_dir().join("shots-beside").join(name);
    if dir.exists() {
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        std::fs::remove_dir_all(&dir).expect("an earlier copy's folder");
    }
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A copy of `rom`, under its own file name, in the empty folder `dir` ([`beside_dir`]).
fn copy_rom(rom: &Path, dir: &str) -> PathBuf {
    let to = beside_dir(dir).join(rom.file_name().expect("a file name"));
    std::fs::copy(rom, &to).expect("a copy of the ROM");
    to
}

/// The file `<stem>.<ext>` beside the ROM copy `rom` (what the app writes there).
fn beside_file(rom: &Path, ext: &str) -> PathBuf {
    rom.with_file_name(format!("{}.{ext}", rom.file_stem().expect("a stem").to_string_lossy()))
}

/// Opens the identity card and lets a frame draw it.
fn card(s: &mut Session) {
    s.app(|a, _, cx| {
        a.show_identity(true);
        cx.notify();
    });
    s.run(0.1);
}

/// The identity card (57-60), and the strategy file's states the chip marks (61) or toasts (62).
fn identity(kind: ThemeKind, rom: &Path, other: Option<&Path>, out: &mut Out) {
    use crate::machine::LedgerState;
    let state = |s: &mut Session| s.app(|a, _, _| (a.machine.found.state, crate::gates::identity_rows(&a.machine)));
    // A strategy whose ledger declares no capability: every capability row is off.
    if let Some(other) = other {
        let mut s = Session::launch(kind, other);
        // A click on the chip opens the card, and one outside it closes it.
        let at = s.centre("@rom-name");
        s.click(at);
        s.run(0.1);
        assert!(s.app(|a, _, _| a.identity_open), "57: a click on the chip opens the card");
        let b = s.draw(s.main);
        assert!(b.contains_key("@identity-card"), "57: the card is drawn");
        let [x, y, w, h] = b["bottom"];
        s.click(((x + w / 2) as f32, (y + h / 2) as f32));
        s.run(0.1);
        assert!(!s.app(|a, _, _| a.identity_open), "57: a click outside closes it");
        card(&mut s);
        let (st, rows) = state(&mut s);
        assert_eq!(st, LedgerState::Beside, "57: the stub beside its ROM");
        assert!(rows[4..].iter().all(|r| r.value == crate::theme::NO_VALUE), "57: {rows:?}");
        s.shot_main(out, "57-identity-stub");
    }
    // A strategy that declares DCL only, run 3 s.
    if let Some(dcl) = env_path("EEC_SHOTS_DCL_ROM").filter(|p| p.is_file()) {
        let mut s = Session::launch(kind, &dcl);
        s.app(|a, _, _| a.start_run());
        s.run(3.0);
        s.app(|a, _, _| a.pause());
        card(&mut s);
        let (_, rows) = state(&mut s);
        let dcl_row = rows.iter().find(|r| r.label == "DCL").expect("a DCL row");
        assert_eq!(dcl_row.value, crate::gates::HAS, "58: {rows:?}");
        s.shot_main(out, "58-identity-dcl");
    }
    // A fresh install (no library folder, an empty index): a base ledger is written beside a
    // copy of the ROM. The index has recorded the ledgers read beside the repository's ROMs.
    if let Some(index) = env_path("EEC_LEDGER_INDEX") {
        let _ = std::fs::remove_file(index);
    }
    let fresh = copy_rom(rom, "fresh");
    let mut s = Session::launch_with(kind, &fresh, None, MAIN_SIZE);
    card(&mut s);
    let (st, rows) = state(&mut s);
    assert_eq!(st, LedgerState::Written, "59: {rows:?}");
    assert!(beside_file(&fresh, "ledger.toml").is_file() && beside_file(&fresh, "code.sig").is_file(), "59: the base ledger and its signature");
    s.shot_main(out, "59-identity-written-base");
    // A library folder added now is read at once: the next copy opened extends its ledger.
    if let Some(lib) = shots_library() {
        let next = copy_rom(rom, "fresh-then-library");
        s.app(|a, _, cx| {
            a.add_library_folder(lib);
            a.opened(&next, crate::machine::Rom::from_path(next.clone()));
            cx.notify();
        });
        let (st, roots) = s.app(|a, _, _| (a.machine.found.state, a.machine.library_roots().len()));
        assert_eq!((st, roots), (LedgerState::Written, 1), "59: the folder added");
        let text = std::fs::read_to_string(beside_file(&next, "ledger.toml")).expect("a ledger beside the next copy");
        assert!(text.contains("extends = "), "59: an extends ledger: {text}");
    }
    drop(s);
    // With the library: an extends ledger is written, and the copy gets the library's profile.
    let copy = copy_rom(rom, "copy");
    let mut s = Session::launch(kind, &copy);
    s.tab(BottomTab::Vehicle);
    card(&mut s);
    let (st, rows) = state(&mut s);
    assert_eq!(st, LedgerState::Written, "60: {rows:?}");
    assert!(rows.iter().all(|r| r.label == "DCL" || !r.value.starts_with('-')), "60: the library's profile: {rows:?}");
    s.shot_main(out, "60-identity-written-extends");
    drop(s);
    // Another strategy's ledger beside the ROM: the chip's mark, the mouse on it.
    if let Some(stub) = other.and_then(|o| o.parent()?.parent().map(|d| d.join("ledger.toml"))).filter(|p| p.is_file()) {
        let copy = copy_rom(rom, "mismatch");
        std::fs::copy(&stub, copy.with_file_name("ledger.toml")).expect("a copy of the other ledger");
        let mut s = Session::launch(kind, &copy);
        assert_eq!(s.app(|a, _, _| a.machine.found.state), LedgerState::Mismatch, "61");
        let at = s.centre("@rom-mark");
        s.hover(at);
        let main = s.main;
        s.snap(out, "61-ledger-mismatch", main);
        drop(s);
    }
    // A folder that cannot be written: the ledger is kept for the session, and toasted once.
    {
        use std::os::unix::fs::PermissionsExt as _;
        let copy = copy_rom(rom, "read-only");
        let dir = copy.parent().expect("its folder").to_path_buf();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).expect("a read-only folder");
        let mut s = Session::launch(kind, &copy);
        s.run(0.1);
        let (st, toasts) = s.app(|a, _, _| (a.machine.found.state, a.toasts_shown));
        assert_eq!((st, toasts), (LedgerState::Memory, 1), "62");
        assert!(!beside_file(&copy, "ledger.toml").exists(), "62: nothing written");
        s.shot_main(out, "62-ledger-in-memory");
        drop(s);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("writable again");
    }
}

/// The ROM file a shot variable names, when it names one.
fn env_rom(name: &str) -> Option<PathBuf> {
    env_path(name).filter(|p| p.is_file())
}

/// Runs the loaded ROM for `secs` and pauses it.
fn run_paused(s: &mut Session, secs: f64) {
    s.app(|a, _, _| a.start_run());
    s.run(secs);
    s.app(|a, _, _| a.pause());
}

/// The native EDIS-6 strategy ANY1 opened beside its ledger: its identity card (63); Manual with
/// the PIP control at 1500 rpm and the A/D inputs of run `lookups_1500`, its pins under its own
/// names (64, 65); its tables and curves live (66, 67). Then KIP0, which the same ledger withholds
/// its definition from: the card's Definition row (68) and its tables read raw (69).
fn edis(kind: ThemeKind, out: &mut Out) {
    use crate::machine::LedgerState;
    let row_at = |s: &mut Session, i: usize| {
        let b = s.draw(s.main);
        let [x, y, w, h] = b["@identity-card"];
        (x as f32 + w as f32 / 4., y as f32 + h as f32 * (i as f32 + 0.5) / (4 + crate::gates::CARD_CAPABILITIES.len()) as f32)
    };
    if let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") {
        let mut s = Session::launch(kind, &rom);
        run_paused(&mut s, 3.0);
        card(&mut s);
        let (st, rows) = s.app(|a, _, _| (a.machine.found.state, crate::gates::identity_rows(&a.machine)));
        assert_eq!(st, LedgerState::Beside, "63");
        let value = |label: &str| rows.iter().find(|r| r.label == label).map(|r| r.value.clone()).unwrap_or_default();
        assert_eq!((value("Strategy").as_str(), value("Ledger").as_str()), ("ANY1 (58665f2f)", "Beside ROM"), "63: {rows:?}");
        assert_eq!((value("Definition").as_str(), value("Key cycle").as_str(), value("Self-test").as_str()), (crate::gates::HAS, crate::gates::HAS, crate::gates::HAS), "63");
        assert_eq!((value("Dashboard").as_str(), value("Engine").as_str()), (crate::gates::HAS, crate::gates::HAS), "63: Dashboard (S5), Engine (S8)");
        assert_eq!(value("DCL"), crate::theme::NO_VALUE, "63: DCL");
        s.shot_main(out, "63-edis-identity");
        s.app(|a, _, cx| {
            a.show_identity(false);
            cx.notify();
        });
        // Manual, the A/D inputs of run lookups_1500 and the PIP control at 1500 rpm. ANY1 opened
        // on its bench (S4), whose KOEO presets moved TP and NDS: back to the run's 0x200.
        s.app(|a, _, cx| {
            for (ch, v) in [(6, 0x180), (7, 0x200), (8, 0x100), (9, 0x180), (10, 0x200)] {
                a.machine.set_ad(ch, v);
            }
            a.set_inputs(|i| {
                i.plant = Plant::None;
                i.pip_rpm = 1500.0;
            });
            cx.notify();
        });
        s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
        s.tab(BottomTab::Vehicle);
        run_paused(&mut s, 10.0);
        let (pips, pip) = s.app(|a, _, _| {
            let p = &a.machine.cpu().unwrap().bus.periph;
            (a.machine.pips_per_rev(), crate::controls::Activity::of(&p.hsi_edges[0], p.states, p.states_per_second).rate.map(|r| r.0))
        });
        assert_eq!(pips, 3.0, "64: 3 PIPs per revolution");
        assert!(pip.is_some_and(|hz| (hz - 75.0).abs() < 1.0), "64: 1500 rpm is 75 Hz: {pip:?}");
        // Scrolled to the HSI pins (PIP lit with its rate), below the A/D channels.
        s.scroll("periph", 0., -100.);
        s.shot_main(out, "64-edis-inputs");
        s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
        s.scroll("periph", 0., -100.);
        assert_eq!(s.app(|a, _, _| a.right), RightPane::State, "65: State");
        s.shot_main(out, "65-edis-hso");
        let (win, ins) = s.instruments();
        s.show(win, &ins, 1, Pick::Named("Load-management spark, sea level"), Pick::Default, false);
        let confirmed = s.app(|a, _, _| {
            let t = a.machine.definition.as_ref().and_then(|d| d.table_at(0xD0EE)).cloned();
            t.and_then(|t| eec_emu::tables::confirmed(&t, &a.machine.cursor()))
        });
        assert_eq!(confirmed, Some(true), "66: 0xD0EE confirmed by its lookup");
        s.shot(out, "66-edis-tables", win);
        // The first defined curve the run has read.
        let curve = s.app(|a, _, _| {
            let d = a.machine.definition.as_ref().unwrap();
            d.functions.iter().find(|f| a.machine.cursor().get_fn(f.addr).is_some()).map(|f| f.name.clone()).expect("67: a defined curve read")
        });
        s.show(win, &ins, 2, Pick::Default, Pick::Named(Box::leak(curve.into_boxed_str())), false);
        s.shot(out, "67-edis-curves", win);
        drop(s);
    }
    if let Some(rom) = env_rom("EEC_SHOTS_DIFFERS_ROM") {
        let mut s = Session::launch(kind, &rom);
        run_paused(&mut s, 3.0);
        card(&mut s);
        let rows = s.app(|a, _, _| crate::gates::identity_rows(&a.machine));
        assert_eq!(rows[4].label, "Definition");
        assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::theme::NO_VALUE, crate::gates::NO_DEFINITION_FOR_ROM), "68");
        assert!(s.app(|a, _, _| a.machine.definition.is_none()), "68: no definition");
        let at = row_at(&mut s, 4);
        s.hover(at);
        let main = s.main;
        s.snap(out, "68-edis-withheld", main);
        s.app(|a, _, cx| {
            a.show_identity(false);
            cx.notify();
        });
        let (win, ins) = s.instruments();
        s.show(win, &ins, 1, Pick::FirstUndefined, Pick::Default, false);
        s.shot(out, "69-edis-withheld-tables", win);
        drop(s);
    }
}

/// ANY1's self-test, its STO on HSO 9 (EDIS E4 S3): Manual, STI grounded by a click on its
/// switch, 70 s emulated at 10x and on to the end of the slow code then being sent, paused,
/// Codes: the fast block, its digits put back in order
/// (159 121 522 539 226 565 556, then 512), and the MIL row disabled, since ANY1 names no lamp
/// output (76); the mouse on the status bar's MIL (77); the HSO log tab, its log not full (78).
fn edis_codes(kind: ThemeKind, out: &mut Out) {
    use crate::machine::MilLamp;
    use eec_emu::sto::PulseClass;
    let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 0, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::None, "76: Manual");
    // ANY1 opened on its bench (S4): its KOEO presets (MAF, TP, NDS) back to 0x200, so nothing
    // but STI is driven.
    s.app(|a, _, cx| {
        for ch in [6, 7, 10] {
            a.machine.set_ad(ch, 0x200);
        }
        cx.notify();
    });
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    s.scroll("periph", 0., -100.);
    let at = s.centre("@sti");
    s.click(at);
    assert!(s.app(|a, _, _| a.machine.inputs().sti_grounded), "76: STI grounded by a click");
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    s.app(|a, _, _| {
        a.start_run();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    let secs = |s: &mut Session| s.app(|a, _, _| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64);
    while secs(&mut s) < 70.0 {
        s.run(0.5);
    }
    // On to the end of the slow code being sent (the next-code gap after its last pulse), so the
    // slow row shows whole codes.
    let quiet = |s: &mut Session| {
        s.app(|a, _, _| {
            let now = a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64;
            a.machine.sto_blocks().iter().rev().find(|b| b.class == PulseClass::Slow).is_none_or(|b| now - b.end >= PulseClass::Slow.code_gap().unwrap_or(0.0))
        })
    };
    while !quiet(&mut s) {
        s.run(0.05);
    }
    s.app(|a, _, _| a.pause());
    let (fast, full, lamp) = s.app(|a, _, _| {
        let fast = a.machine.sto_blocks().iter().find(|b| b.class == PulseClass::Fast && b.codes.len() > 1).map(|b| b.split_at_separator());
        (fast, a.machine.sto_log_full_at(), a.machine.mil_lamp())
    });
    assert_eq!(fast, Some((vec![159, 121, 522, 539, 226, 565, 556], vec![512])), "76: the fast block");
    assert_eq!((full, lamp), (None, MilLamp::NoLamp), "76");
    println!("76: {:.1} s emulated", secs(&mut s));
    s.shot_main(out, "76-edis-codes");
    let at = s.centre("@status-mil");
    s.hover(at);
    let main = s.main;
    s.snap(out, "77-edis-no-lamp", main);
    s.tab(BottomTab::HsoLog);
    let v = s.app(|a, _, _| a.machine.periph_view()).expect("a ROM");
    assert!(!v.hso_log_full && v.hso_fired > 10_000, "78: the log raised, not full: {} fired", v.hso_fired);
    s.shot_main(out, "78-edis-hso-log");
    drop(s);
}

/// ANY1's KOEO on its bench (EDIS E4 S4): Bench (a click), 3 s, Codes, a click on Run KOEO, 10x
/// until the routine ends, paused: 111, separator, 111 and the routine's pass (79); then Inputs,
/// scrolled to the HSI pins: IDM (HSI 7) lit at 2 kHz and A/C (HSI 4) held low, both driven by the
/// bench (80).
fn edis_bench(kind: ThemeKind, out: &mut Out) {
    use crate::controls::Driver;
    use eec_emu::sto::PulseClass;
    let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 1, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Bench, "79: Bench");
    s.app(|a, _, _| a.start_run());
    s.run(3.0);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running() && a.tab == BottomTab::Routines), "79: Run KOEO runs the self-test");
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    for _ in 0..30 {
        if !s.app(|a, _, _| a.routine_running()) {
            break;
        }
        s.run(1.0);
    }
    s.app(|a, _, _| a.pause());
    let (status, passed, failed) = s.app(|a, _, _| a.routine.as_ref().map(|r| (r.status.clone(), r.passed, r.failed)).expect("the KOEO run"));
    assert_eq!((status, passed, failed), (eec_emu::routine::RunStatus::Finished, 1, 0), "79: KOEO passed");
    let fast = s.app(|a, _, _| a.machine.sto_blocks().iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.clone()));
    assert_eq!(fast, Some(vec![111, 10, 111]), "79");
    s.shot_main(out, "79-edis-koeo-bench");
    s.click_segment("right-select", RightPane::Inputs as usize, PANE_SEG_W);
    s.scroll("periph", 0., -100.);
    let (drivers, ac, idm) = s.app(|a, _, _| {
        let p = &a.machine.cpu().expect("ROM").bus.periph;
        ((a.machine.hsi_driver(4), a.machine.hsi_driver(7)), p.hsi_pins() >> 4 & 1, crate::controls::Activity::of(&p.hsi_edges[7], p.states, p.states_per_second).rate.map(|r| r.0))
    });
    assert_eq!((drivers, ac), ((Some(Driver::Bench), Some(Driver::Bench)), 0), "80: A/C held low by the bench");
    assert!(idm.is_some_and(|hz| (hz - 2000.0).abs() < 20.0), "80: IDM at 2 kHz: {idm:?}");
    s.shot_main(out, "80-edis-bench-inputs");
    drop(s);
}

/// ANY1's dashboard (EDIS E4 S5): Manual, the PIP control at 2000 rpm and the A/D inputs of run
/// `closed_loop` (ECT 0x8C counts, a hot start; A/C low as in the run), 10x to 25 s emulated,
/// paused, Instruments on the Dashboard: the module's RPM, CLOSED LOOP lit through the inverted
/// open-loop flag, SEQUENTIAL disabled (81); the mouse on SEQUENTIAL (82).
fn edis_dashboard(kind: ThemeKind, out: &mut Out) {
    let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 0, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::None, "81: Manual");
    // Every A/D channel set (the bench's KOEO presets stay on the sliders), then the run's values.
    s.app(|a, _, cx| {
        for ch in 0..16 {
            a.machine.set_ad(ch, 0x200);
        }
        for (ch, v) in [(3, 0x100), (4, 0x20), (6, 0xA0), (7, 0xC0), (8, 0x8C), (9, 0x268), (10, 0x100), (11, 0x20), (12, 0x60)] {
            a.machine.set_ad(ch, v);
        }
        a.set_inputs(|i| {
            i.plant = Plant::None;
            i.pip_rpm = 2000.0;
            i.pins[4] = false;
        });
        a.start_run();
        a.speed = Speed::X10;
        a.rebase_clock();
        cx.notify();
    });
    let secs = |s: &mut Session| s.app(|a, _, _| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64);
    while secs(&mut s) < 25.0 {
        s.run(0.25);
    }
    s.app(|a, _, _| a.pause());
    let (r, seq) = s.app(|a, _, _| (a.machine.readings().expect("81: the dashboard"), a.machine.reading_role("fuel_in_sync")));
    assert!(r.closed_loop && (r.rpm - 1998.0).abs() <= 4.0 && !seq, "81: {r:?}");
    println!("81: {:.1} s emulated, {} rpm", secs(&mut s), r.rpm);
    let (win, ins) = s.instruments();
    s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
    s.shot(out, "81-edis-dashboard", win);
    let at = s.centre_in(win, "@dash-sequential");
    s.hover_in(win, at);
    s.snap(out, "82-edis-no-sequential", win);
    drop(s);
}

/// ANY1 on its own engine (EDIS E4 S8): Engine (a click), Start, 8 s emulated, paused, the Vehicle
/// tab: the fault switches SAW disconnected and Coil A-C (no Signature PIP), the readouts'
/// Ignition EDIS-6, Spark output SAW, Coil firings A B C, and the ECU lamps, Synced off (83).
/// Then the dyno at 2500 rpm, 3 s, State scrolled to the HSO chips: SAW, INJ1, INJ2 and ISC lit
/// with their rates (84); Instruments on the Dashboard: the spark readout with the commanded and
/// fired advance (85).
fn edis_engine(kind: ThemeKind, out: &mut Out) {
    use eec_emu::engine::EngineMode;
    let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "83: Engine by a click");
    s.app(|a, _, _| a.start_engine());
    let secs = |s: &mut Session| s.app(|a, _, _| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64);
    while secs(&mut s) < 8.0 {
        s.run(0.25);
    }
    s.app(|a, _, _| a.pause());
    let (running, switches, own, synced) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("83: the engine");
        let switches: Vec<String> = crate::controls::engine_switches(e).into_iter().map(|(_, l, _)| l).collect();
        let (_, own) = crate::panels::engine::readouts(Some(e), a.machine.readings().as_ref());
        let own: Vec<(String, String)> = own.iter().map(|r| (r.label.to_string(), r.engine.clone())).collect();
        (e.mode() == EngineMode::Run && e.state.rpm > 500.0, switches, own, a.machine.readings().map(|r| r.synced))
    });
    let shown = |label: &str| own.iter().find(|r| r.0 == label).map(|r| r.1.clone()).unwrap_or_default();
    assert!(running, "83: running");
    // ANY1 names the converter clutch (tcc, its automatic members'), so the gearbox switch is there.
    assert_eq!(&switches[1..], ["Gearbox unplugged", "SAW disconnected", "Coil A open", "Coil B open", "Coil C open"], "83");
    assert_eq!(shown("Ignition"), "EDIS-6", "83");
    assert!(shown("Spark output").starts_with("SAW ") && shown("Spark output").contains(" µs"), "83: {}", shown("Spark output"));
    assert_eq!(shown("Coil firings").split(' ').map(|c| &c[..2]).collect::<Vec<_>>(), ["A:", "B:", "C:"], "83");
    assert_eq!(synced, Some(false), "83: Synced off (D9)");
    println!("83: {:.1} s emulated, {}", secs(&mut s), shown("Spark output"));
    s.shot_main(out, "83-edis-engine");
    // The dyno at 2500 rpm.
    s.app(|a, _, cx| {
        a.engine_ui(EngineSettings { hold: Some(true), rpm: Some(2500.0), ..EngineSettings::default() });
        a.start_run();
        cx.notify();
    });
    let until = secs(&mut s) + 3.0;
    while secs(&mut s) < until {
        s.run(0.25);
    }
    s.app(|a, _, _| a.pause());
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.scroll("periph", 0., -100.);
    let lit = s.app(|a, _, _| [5, 6, 7, 8].map(|ch| crate::controls::hso_channel(&a.machine, ch).map(|c| matches!(c.kind, crate::controls::Kind::Pulse(p) if p.lit && p.rate.is_some()))));
    assert_eq!(lit, [Some(true); 4], "84: SAW, INJ1, INJ2 and ISC lit");
    let rpm = s.app(|a, _, _| a.machine.readings().map(|r| r.rpm));
    assert!(rpm.is_some_and(|r| (r - 2500.0).abs() <= 25.0), "84: the module reads 2500 rpm: {rpm:?}");
    s.shot_main(out, "84-edis-dyno-hso");
    let (win, ins) = s.instruments();
    s.show(win, &ins, 0, Pick::Default, Pick::Default, false);
    let fired = s.app(|a, _, _| a.machine.engine().and_then(|e| e.ignition_status().fired_adv));
    assert!(fired.is_some(), "85: a fired advance");
    s.shot(out, "85-edis-dashboard-spark", win);
    drop(s);
}

/// ANY1's start phase from its own flags (EDIS E4 S10), on its own engine, hot.
/// - 89: Engine (a click), Hot (a click), Instruments on the Dashboard, Start, a frame at a time
///   to Warm-up: the key row's strip (Crank and Underspeed passed, no After-start) and its
///   warm-up detail, the EGO item disabled (ANY1 has no EGO switch count).
/// - 90: on at 10x to Closed loop (Atmr1 20, the hot band): the same window.
/// - 91: the dyno at 2500 rpm and the throttle at 60 % (the step of run `hltmr_step`, which the
///   RPM window Re5.6 takes as high load once its warm flag is set), 10x until the loop opens,
///   paused: the main window's Vehicle tab, its strip Open loop with the reason High load and the
///   timer against its limit (11 s, [0xC4FD] = 88 eighths), and the status bar's phase.
fn edis_phases(kind: ThemeKind, out: &mut Out) {
    use eec_emu::phase::{OpenLoopReason, StartPhase};
    let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") else { return };
    let phase = |a: &EecApp| a.machine.phase().map(|r| r.phase);
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "89: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    let (win, ins) = s.instruments();
    let view = ins.clone();
    s.cx.update_window(win, |_, _, cx| view.update(cx, |v, cx| v.show(0, Pick::Default, Pick::Default, false, cx))).expect("Instruments");
    s.app(|a, _, _| a.start_engine());
    run_until(&mut s, 20.0, "warm-up", |a| a.machine.phase().is_some_and(|r| r.phase == StartPhase::WarmUp && r.atmr1.is_some_and(|t| t >= 3.0)));
    let strip = s.app(|a, _, _| crate::phase_strip::of(&a.machine)).expect("89: the strip");
    assert!(!strip.estimated, "89: the strategy's own phase");
    let ego = strip.detail.iter().find(|d| d.label == "EGO").expect("89: the EGO item");
    assert_eq!(ego.disabled, Some(crate::gates::NO_FLAG), "89");
    let seen: Vec<StartPhase> = s.app(|a, _, _| a.machine.phase_since_power_on().into_iter().map(|(_, p)| p).collect());
    assert!(!seen.contains(&StartPhase::AfterStart), "89: no after-start on ANY1: {seen:?}");
    let b = s.draw(win);
    assert!(b.contains_key("dash-key-row") && b.contains_key("@dash-key"), "89: the dashboard's key row");
    println!("89: {:.1} s emulated, {seen:?}", emulated_s(&mut s));
    s.shot(out, "89-edis-dash-warm-up", win);
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
        a.start_run();
    });
    run_until(&mut s, 10.0, "closed loop", |a| phase(a) == Some(StartPhase::ClosedLoop));
    let atmr1 = s.app(|a, _, _| a.machine.phase().and_then(|r| r.atmr1));
    assert!(atmr1.is_some_and(|t| (20.0..=21.0).contains(&t)), "90: closed loop at Atmr1 {atmr1:?}");
    println!("90: {:.1} s emulated, Atmr1 {atmr1:?}", emulated_s(&mut s));
    s.shot(out, "90-edis-dash-closed-loop", win);
    // The throttle step on the dyno at 2500 rpm.
    s.app(|a, _, cx| {
        a.engine_ui(EngineSettings { hold: Some(true), rpm: Some(2500.0), throttle: Some(60.0), ..EngineSettings::default() });
        a.speed = Speed::X10;
        a.rebase_clock();
        a.start_run();
        cx.notify();
    });
    run_until(&mut s, 20.0, "open loop", |a| phase(a) == Some(StartPhase::OpenLoop));
    let r = s.app(|a, _, _| a.machine.phase()).expect("91: a reading");
    assert_eq!(r.open_reason, Some(OpenLoopReason::HighLoad), "91");
    let (t, limit) = r.open_operands.expect("91: the timer and its limit");
    assert!(limit == 11.0 && (11.0..=11.5).contains(&t), "91: the RPM window's timer at its limit: {t} against {limit}");
    s.tab(BottomTab::Vehicle);
    let b = s.draw(s.main);
    assert!(b.contains_key("veh-phase") && b.contains_key("status-phase"), "91: the Vehicle tab's strip and the status bar's phase");
    println!("91: {:.1} s emulated", emulated_s(&mut s));
    s.shot_main(out, "91-edis-open-loop-high-load");
    drop(s);
}

/// Emulated seconds since the launch.
fn emulated_s(s: &mut Session) -> f64 {
    s.app(|a, _, _| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64)
}

/// Runs at 10x until the routine the app runs has ended (at most `wall` seconds of wall time),
/// then pauses; the routine's status, passes and the lines that failed.
fn routine_to_end(s: &mut Session, wall: usize, what: &str) -> (eec_emu::routine::RunStatus, usize, Vec<usize>) {
    use eec_emu::routine::LogKind;
    s.app(|a, _, _| {
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    for _ in 0..wall {
        if !s.app(|a, _, _| a.routine_running()) {
            break;
        }
        s.run(1.0);
    }
    s.app(|a, _, _| a.pause());
    assert!(!s.app(|a, _, _| a.routine_running()), "{what}: the routine ended");
    s.app(|a, _, _| {
        let r = a.routine.as_ref().expect("the routine");
        (r.status.clone(), r.passed, r.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect())
    })
}

/// ANY1 on its own engine, the 4.0 OHV (EDIS E4 S9).
/// - 86: Engine (a click), Hot (a click), Start, 10x to 30 s emulated, paused: idling on its own,
///   CLOSED LOOP lit, the readouts' Engine and ECU columns.
/// - 87: a fresh launch, Engine, Start, 6 s, Codes, a click on Run KOER, 10x until it ends: the
///   routine's log with both checks passed, as `engine_any1`'s `routines_any1_koer` pins it:
///   the codes a pass (L17, after the routine's dynamic-response goose) and the engine still
///   running (L18) when the routine ends. The shot is taken up to 10 s later: about 4.1 s after
///   the routine opens STI the strategy starts over by itself (self-test state 27 at 0x422B,
///   then 0x44A3: no watchdog reset or power cycle; ANY1.md section 11.14) and fuels as at a
///   start while the engine still turns; the engine dies there (the plant's rich limit,
///   INFERENCE), so the status bar reads 0 rpm, Key-on. The routine is polled on its 20 ms grid
///   (`machine::RoutineClock`), so its steps land where
///   `machine::tests::the_koer_routine_runs_on_a_running_any1_in_the_ui`'s do, and that test
///   pins the restart and the Crank phase above 600 rpm.
/// - 88: a fresh launch, Engine with the engine stopped and the key on, Codes, a click on Run
///   KOEO, 10x until it ends: 226, separator, 111, as `any1_koeo_with_the_engine_plant` pins it.
fn edis_own_engine(kind: ThemeKind, out: &mut Out) {
    use eec_emu::engine::EngineMode;
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = env_rom("EEC_SHOTS_EDIS_ROM") else { return };
    let fast = |s: &mut Session| s.app(|a, _, _| a.machine.sto_blocks().iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.clone()));

    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "86: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    while emulated_s(&mut s) < 30.0 {
        s.run(0.25);
    }
    s.app(|a, _, _| a.pause());
    let (running, rpm, ect, closed) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("86: the engine");
        (e.mode() == EngineMode::Run && !e.state.stalled, e.state.rpm, e.state.ect_c, a.machine.readings().map(|r| r.closed_loop))
    });
    assert!(running && rpm > 650.0 && rpm < 1500.0 && ect > 85.0, "86: idling hot: {rpm:.0} rpm, {ect:.1} °C");
    assert_eq!(closed, Some(true), "86: CLOSED LOOP");
    println!("86: {:.1} s emulated, {rpm:.0} rpm", emulated_s(&mut s));
    s.shot_main(out, "86-edis-own-engine");
    drop(s);

    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    s.app(|a, _, _| a.start_engine());
    while emulated_s(&mut s) < 6.0 {
        s.run(0.25);
    }
    assert!(s.app(|a, _, _| a.machine.engine().is_some_and(|e| e.mode() == EngineMode::Run)), "87: running");
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koer");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running() && a.tab == BottomTab::Routines), "87: Run KOER runs the self-test");
    let (status, passed, fails) = routine_to_end(&mut s, 300, "87");
    assert_eq!((status, passed, fails), (RunStatus::Finished, 2, vec![]), "87: KOER passes, the engine still running");
    assert_eq!(fast(&mut s), Some(vec![111]), "87");
    println!("87: {:.1} s emulated", emulated_s(&mut s));
    s.shot_main(out, "87-edis-koer");
    drop(s);

    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    s.app(|a, _, _| a.start_run());
    s.run(1.0);
    assert!(s.app(|a, _, _| a.machine.engine().is_some_and(|e| e.mode() == EngineMode::Off) && a.machine.power().module_on()), "88: key on, engine stopped");
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running() && a.tab == BottomTab::Routines), "88: Run KOEO runs the self-test");
    let (status, passed, fails) = routine_to_end(&mut s, 120, "88");
    assert_eq!((status, passed, fails), (RunStatus::Finished, 0, vec![9]), "88: KOEO as routines_any1_koeo pins it (its expect on line 9, after answer prompts)");
    assert_eq!(fast(&mut s), Some(vec![226, 10, 111]), "88");
    println!("88: {:.1} s emulated", emulated_s(&mut s));
    s.shot_main(out, "88-edis-koeo-engine");
    drop(s);
}

/// The native EDIS strategies whose definitions apply from EDIS E4 S1b, T4J1, VET1 and ANTI in
/// turn (`EEC_SHOTS_DEF_ROMS`, colon-separated, in that order): each one's identity card, with
/// every capability but DCL ticked since their engine profiles (73-75); then Manual with the census's warm
/// A/D inputs and the PIP control at 1500 rpm, 5 s, and Instruments on the first defined table it
/// looked up, with its live cursor (70-72).
fn definitions(kind: ThemeKind, out: &mut Out) {
    use crate::machine::LedgerState;
    let Some(list) = std::env::var_os("EEC_SHOTS_DEF_ROMS") else { return };
    let roms: Vec<PathBuf> = std::env::split_paths(&list).filter(|p| p.is_file()).collect();
    for (i, rom) in roms.iter().enumerate().take(3) {
        let mut s = Session::launch(kind, rom);
        run_paused(&mut s, 3.0);
        card(&mut s);
        let (st, catch, rows) = s.app(|a, _, _| {
            let catch = a.machine.ledger.as_ref().and_then(|l| l.reference_member().catch.clone()).unwrap_or_default();
            (a.machine.found.state, catch, crate::gates::identity_rows(&a.machine))
        });
        let n = 73 + i;
        assert_eq!(st, LedgerState::Beside, "{n}");
        // VET1, T4J1 and ANTI have had their engine profiles since (every capability but DCL).
        let full = catch == "VET1" || catch == "T4J1" || catch == "ANTI";
        for r in &rows[4..] {
            let want = if r.label == "Definition" || (full && r.label != "DCL") { crate::gates::HAS } else { crate::theme::NO_VALUE };
            assert_eq!(r.value, want, "{n}: {}", r.label);
        }
        let name = |n: usize, what: &str| format!("{n}-def-{}-{what}", catch.to_lowercase());
        s.shot_main(out, &name(n, "identity"));
        s.app(|a, _, cx| {
            a.show_identity(false);
            // Manual, the census's warm A/D inputs and the PIP control at 1500 rpm.
            for (ch, v) in [(1, 512), (2, 700), (6, 130), (7, 180), (8, 130), (9, 560), (11, 200)] {
                a.machine.set_ad(ch, v);
            }
            a.set_inputs(|i| {
                i.plant = Plant::None;
                i.pip_rpm = 1500.0;
            });
            cx.notify();
        });
        s.tab(BottomTab::Vehicle);
        run_paused(&mut s, 5.0);
        let table = s.app(|a, _, _| {
            let d = a.machine.definition.as_ref().expect("a definition");
            d.tables.iter().find(|t| eec_emu::tables::confirmed(t, &a.machine.cursor()) == Some(true)).map(|t| t.name.clone())
        });
        let n = 70 + i;
        let table = table.unwrap_or_else(|| panic!("{n}: a defined table looked up and confirmed"));
        let (win, ins) = s.instruments();
        s.show(win, &ins, 1, Pick::Named(Box::leak(table.into_boxed_str())), Pick::Default, false);
        s.shot(out, &name(n, "tables"), win);
        drop(s);
    }
}

/// VET1 (`EEC_SHOTS_VET1_ROM`), the 1994 Explorer's sequential EDIS-6 strategy, on its own
/// engine profile.
/// - 92: Engine (a click), Hot (a click), Start, 10x until the module closes the loop and 40 s
///   past it, paused: CLOSED LOOP lit, synced on the camshaft signal, the MIL off, the readouts'
///   Engine and ECU columns, the State pane with the six injector channels and the SAW pulsing
///   and the DUCE row (ISC, EVR, CANP, TCC) with ISC's duty.
/// - 93: a fresh launch on the Bench, Codes (a click), a click on Run KOEO, 10x until the routine
///   ends: passed, 111, separator, 111 (STI on its A/D line, ad11, held by the switch).
fn vet1_profile(kind: ThemeKind, out: &mut Out) {
    use eec_emu::engine::EngineMode;
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = env_rom("EEC_SHOTS_VET1_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "92: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 30.0, "92: closed loop", |a| a.machine.readings().is_some_and(|r| r.closed_loop));
    let closed = emulated_s(&mut s);
    s.app(|a, _, _| {
        a.start_run();
        a.rebase_clock();
    });
    let past = move |a: &EecApp| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64 >= closed + 40.0;
    run_until(&mut s, 30.0, "92: 40 s past the loop closing", past);
    let (running, rpm, isc, synced, mil) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("92: the engine");
        let r = a.machine.readings().expect("92: the dashboard");
        let mil = a.machine.cpu().map_or(1, |c| c.bus.periph.lso >> 5 & 1);
        (e.mode() == EngineMode::Run && !e.state.stalled && r.closed_loop, e.state.rpm, e.out.isc_duty, r.synced, mil)
    });
    assert!(running && rpm > 650.0 && rpm < 1500.0 && isc > 0.05, "92: idling in closed loop: {rpm:.0} rpm, ISC {isc:.2}");
    assert!(synced && mil == 0, "92: synced on CID, the MIL off");
    let b = s.draw(s.main);
    assert!(b.contains_key("state-duce"), "92: the DUCE row");
    println!("92: {:.1} s emulated, {rpm:.0} rpm, ISC {isc:.2}", emulated_s(&mut s));
    s.shot_main(out, "92-vet1-own-engine");
    drop(s);

    let mut s = Session::launch(kind, &rom);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Bench, "93: the Bench");
    run_paused(&mut s, 3.0);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running()), "93: Run KOEO runs the self-test");
    let (status, passed, fails) = routine_to_end(&mut s, 120, "93");
    assert_eq!((status, passed, fails), (RunStatus::Finished, 1, vec![]), "93: KOEO passes on the bench");
    let fast = s.app(|a, _, _| a.machine.sto_blocks().iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.clone()));
    assert_eq!(fast, Some(vec![111, 10, 111]), "93");
    println!("93: {:.1} s emulated", emulated_s(&mut s));
    s.shot_main(out, "93-vet1-koeo-bench");
    drop(s);
}

/// T4J1 (`EEC_SHOTS_T4J1_ROM`), the 1994-95 Thunderbird 3.8's sequential EDIS-6 strategy with no
/// ignition selector, on its own engine profile.
/// - 94: Engine (a click), Hot (a click), Start, 10x until the module closes the loop and 40 s
///   past it, paused: CLOSED LOOP lit, synced on the camshaft signal, the MIL off, the readouts'
///   Engine and ECU columns, the State pane with the six injector channels and the SAW pulsing
///   and the DUCE row (ISC, EVR, CANP, HEDF) with ISC's duty.
/// - 95: a fresh launch on the Bench, Codes (a click), a click on Run KOEO, 10x until the routine
///   ends: passed, 111, separator, 111 (STI on its A/D line, ad11, held by the switch; the
///   EDIS key-on IDM pulse on HSI 7; OCC following two fans on HSO 6 and 7).
fn t4j1_profile(kind: ThemeKind, out: &mut Out) {
    use eec_emu::engine::EngineMode;
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = env_rom("EEC_SHOTS_T4J1_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "94: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 30.0, "94: closed loop", |a| a.machine.readings().is_some_and(|r| r.closed_loop));
    let closed = emulated_s(&mut s);
    s.app(|a, _, _| {
        a.start_run();
        a.rebase_clock();
    });
    let past = move |a: &EecApp| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64 >= closed + 40.0;
    run_until(&mut s, 30.0, "94: 40 s past the loop closing", past);
    let (running, rpm, isc, synced, mil) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("94: the engine");
        let r = a.machine.readings().expect("94: the dashboard");
        let mil = a.machine.cpu().map_or(1, |c| c.bus.periph.lso >> 5 & 1);
        (e.mode() == EngineMode::Run && !e.state.stalled && r.closed_loop, e.state.rpm, e.out.isc_duty, r.synced, mil)
    });
    assert!(running && rpm > 650.0 && rpm < 1500.0 && isc > 0.05, "94: idling in closed loop: {rpm:.0} rpm, ISC {isc:.2}");
    assert!(synced && mil == 0, "94: synced on CID, the MIL off");
    let b = s.draw(s.main);
    assert!(b.contains_key("state-duce"), "94: the DUCE row");
    println!("94: {:.1} s emulated, {rpm:.0} rpm, ISC {isc:.2}", emulated_s(&mut s));
    s.shot_main(out, "94-t4j1-own-engine");
    drop(s);

    let mut s = Session::launch(kind, &rom);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Bench, "95: the Bench");
    run_paused(&mut s, 3.0);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running()), "95: Run KOEO runs the self-test");
    let (status, passed, fails) = routine_to_end(&mut s, 120, "95");
    assert_eq!((status, passed, fails), (RunStatus::Finished, 1, vec![]), "95: KOEO passes on the bench");
    let fast = s.app(|a, _, _| a.machine.sto_blocks().iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.clone()));
    assert_eq!(fast, Some(vec![111, 10, 111]), "95");
    println!("95: {:.1} s emulated", emulated_s(&mut s));
    s.shot_main(out, "95-t4j1-koeo-bench");
    drop(s);
}

/// ANTI (`EEC_SHOTS_ANTI_ROM`), the 1994-96 Escort RS Cosworth's sequential EDIS-4 strategy, on
/// its own engine profile.
/// - 96: Engine (a click), Hot (a click), State (a click), Start, 10x until the module closes the
///   loop and 40 s past it, paused: CLOSED LOOP lit, synced on the camshaft signal, the MIL off,
///   the readouts' Engine and ECU columns, the State pane with the four injector channels and the
///   SAW pulsing and the DUCE row (ISC, EVR, CANP) with ISC's duty.
/// - 97: a fresh launch on the Bench, Codes (a click), a click on Run KOEO, 10x until the routine
///   ends: passed, 111, separator, 111 (STI on its A/D line, ad11, held by the switch; the EDIS
///   key-on IDM pulse on HSI 7; MAP on HSI 2; OCC following the wastegate valve on HSO 6).
fn anti_profile(kind: ThemeKind, out: &mut Out) {
    use eec_emu::engine::EngineMode;
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = env_rom("EEC_SHOTS_ANTI_ROM") else { return };
    let mut s = Session::launch(kind, &rom);
    s.tab(BottomTab::Vehicle);
    s.click_segment("vehicle-select", 2, PLANT_SEG_W);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Engine, "96: Engine by a click");
    let at = s.centre("@engine-hot");
    s.click(at);
    s.click_segment("right-select", RightPane::State as usize, PANE_SEG_W);
    s.app(|a, _, _| {
        a.start_engine();
        a.speed = Speed::X10;
        a.rebase_clock();
    });
    run_until(&mut s, 40.0, "96: closed loop", |a| a.machine.readings().is_some_and(|r| r.closed_loop));
    let closed = emulated_s(&mut s);
    s.app(|a, _, _| {
        a.start_run();
        a.rebase_clock();
    });
    let past = move |a: &EecApp| a.machine.cpu().map_or(0, |c| c.states) as f64 / eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64 >= closed + 40.0;
    run_until(&mut s, 30.0, "96: 40 s past the loop closing", past);
    let (running, rpm, isc, synced, mil) = s.app(|a, _, _| {
        let e = a.machine.engine().expect("96: the engine");
        let r = a.machine.readings().expect("96: the dashboard");
        let mil = a.machine.cpu().map_or(1, |c| c.bus.periph.lso >> 5 & 1);
        (e.mode() == EngineMode::Run && !e.state.stalled && r.closed_loop, e.state.rpm, e.out.isc_duty, r.synced, mil)
    });
    assert!(running && rpm > 780.0 && rpm < 1500.0 && isc > 0.05, "96: idling in closed loop: {rpm:.0} rpm, ISC {isc:.2}");
    assert!(synced && mil == 0, "96: synced on CID, the MIL off");
    let b = s.draw(s.main);
    assert!(b.contains_key("state-duce"), "96: the DUCE row");
    println!("96: {:.1} s emulated, {rpm:.0} rpm, ISC {isc:.2}", emulated_s(&mut s));
    s.shot_main(out, "96-anti-own-engine");
    drop(s);

    let mut s = Session::launch(kind, &rom);
    assert_eq!(s.app(|a, _, _| a.machine.plant()), Plant::Bench, "97: the Bench");
    run_paused(&mut s, 3.0);
    s.click_segment("right-select", RightPane::Codes as usize, PANE_SEG_W);
    let at = s.centre("@run-koeo");
    s.click(at);
    assert!(s.app(|a, _, _| a.routine_running()), "97: Run KOEO runs the self-test");
    let (status, passed, fails) = routine_to_end(&mut s, 120, "97");
    assert_eq!((status, passed, fails), (RunStatus::Finished, 1, vec![]), "97: KOEO passes on the bench");
    let fast = s.app(|a, _, _| a.machine.sto_blocks().iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.clone()));
    assert_eq!(fast, Some(vec![111, 10, 111]), "97");
    println!("97: {:.1} s emulated", emulated_s(&mut s));
    s.shot_main(out, "97-anti-koeo-bench");
    drop(s);
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

#[::core::prelude::v1::test]
#[ignore = "writes the screenshot sets; run through evidence/ui-shots/shoot.sh"]
fn shots() {
    for var in ["EEC_ROUTINES_DIR", "EEC_UI_SETTINGS", "EEC_LEDGER_INDEX", "EEC_SHOTS_ROM"] {
        assert!(env_path(var).is_some(), "set {var} to a scratch path, so the user's own files are never read or written");
    }
    // shoot.sh names the image (no image is built in).
    let rom = env_path("EEC_SHOTS_ROM").expect("checked above");
    assert!(rom.is_file(), "no ROM at {}", rom.display());
    let other = env_path("EEC_SHOTS_OTHER_ROM").filter(|p| p.is_file());
    let base = env_path("EEC_SHOTS_OUT").unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/plans/evidence"));
    let keep = std::env::var("EEC_SHOTS").ok().filter(|v| !v.trim().is_empty()).map(|v| v.split_whitespace().map(String::from).collect::<Vec<_>>());
    let themes = std::env::var("EEC_SHOTS_THEMES").unwrap_or_else(|_| "modern retro".into());
    crate::units::set(std::env::var("EEC_SHOTS_UNITS").ok().and_then(|u| crate::units::UnitSystem::from_key(u.trim())).unwrap_or_default());
    theme::probe_on();

    let mut sets = Vec::new();
    for kind in ThemeKind::ALL {
        if !themes.split_whitespace().any(|t| t == kind.key()) {
            continue;
        }
        let dir = match kind {
            ThemeKind::Modern => base.join("ui-after"),
            ThemeKind::Retro => base.join("ui-retro/shots"),
        };
        let mut out = Out { dir, keep: keep.clone(), bounds: BTreeMap::new(), machine: BTreeMap::new() };
        shoot_all(kind, &rom, other.as_deref(), &mut out);
        sets.push((kind, out));
    }

    // Same window size, same panel bounds: the themes differ in paint only. Probes named `@...`
    // are hover targets (a button sized by its label in the theme's face), not panels.
    for (_, out) in &mut sets {
        for b in out.bounds.values_mut() {
            b.retain(|name, _| !name.starts_with('@'));
        }
    }
    if let [(_, modern), (_, retro)] = sets.as_slice() {
        // A part of a set updates its shots' entries and keeps the others.
        let file = retro.dir.join("bounds-compare.txt");
        let mut entries = if keep.is_some() { read_entries(&std::fs::read_to_string(&file).unwrap_or_default()) } else { BTreeMap::new() };
        let mut differ = Vec::new();
        for (name, m) in &modern.bounds {
            let Some(r) = retro.bounds.get(name) else { continue };
            let entry = if m == r {
                format!("{name}: same ({} panels)\n", m.len())
            } else {
                differ.push(name.clone());
                format!("{name}: DIFFERENT\n  modern:\n{}  retro:\n{}", indent(&bounds_text(m)), indent(&bounds_text(r)))
            };
            print!("{entry}");
            entries.insert(name.clone(), entry);
        }
        std::fs::write(&file, entries.into_values().collect::<String>()).expect("comparison file");
        // The run is driven in simulated time only, so both themes reach every main-window shot
        // with the same machine: the same state count and the same PC shown.
        let mut machine = Vec::new();
        for (name, m) in &modern.machine {
            if let Some(r) = retro.machine.get(name).filter(|r| *r != m) {
                let line = format!("{name}: states {} PC {:04X} (Modern), states {} PC {:04X} (Retro)", m.0, m.1, r.0, r.1);
                println!("{line}");
                machine.push(line);
            }
        }
        assert!(differ.is_empty() && machine.is_empty(), "panel bounds differ between the themes in {differ:?}; the machine differs in {machine:?}");
    }
}

/// The entries of a `bounds-compare.txt`, by shot (an entry is its `NAME: ...` line and the
/// indented lines under it).
fn read_entries(text: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut current = None;
    for line in text.lines() {
        if !line.starts_with(' ') {
            current = line.split_once(':').map(|(n, _)| n.to_string());
        }
        if let Some(name) = &current {
            out.entry(name.clone()).or_default().push_str(&format!("{line}\n"));
        }
    }
    out
}

fn indent(text: &str) -> String {
    text.lines().map(|l| format!("    {l}\n")).collect()
}

#[::core::prelude::v1::test]
#[ignore = "writes the cluster look shots; run with the variables shoot.sh sets"]
fn cluster_shots() {
    // The cluster looks alone (154-157), in the themes `EEC_SHOTS_THEMES` names, under
    // `EEC_SHOTS_OUT`: the same variables as `shots`.
    for var in ["EEC_ROUTINES_DIR", "EEC_UI_SETTINGS", "EEC_LEDGER_INDEX", "EEC_SHOTS_ROM"] {
        assert!(env_path(var).is_some(), "set {var} to a scratch path, so the user's own files are never read or written");
    }
    let rom = env_path("EEC_SHOTS_ROM").expect("checked above");
    let base = env_path("EEC_SHOTS_OUT").unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/plans/evidence"));
    let themes = std::env::var("EEC_SHOTS_THEMES").unwrap_or_else(|_| "modern retro".into());
    theme::probe_on();
    for kind in ThemeKind::ALL.into_iter().filter(|k| themes.split_whitespace().any(|t| t == k.key())) {
        let dir = match kind {
            ThemeKind::Modern => base.join("ui-after"),
            ThemeKind::Retro => base.join("ui-retro/shots"),
        };
        let mut out = Out { dir, keep: None, bounds: BTreeMap::new(), machine: BTreeMap::new() };
        clusters(kind, &rom, &mut out);
    }
}


