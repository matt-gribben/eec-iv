//! The ignition key in the window: the hold-to-crank starter that the Start controls, the C key
//! and the window's focus share.
//!
//! Every key change goes through [`Machine::key_command`], logged as the UI's. The starter is
//! held while a pointer is down on a Start control or C is down, and let go when that pointer or
//! key comes up, when the window loses focus, or when a routine starts. Only the source that
//! pressed it can let it go, so a stray mouse-up or a key-up in a text field never drops a START
//! that something else holds.

use crate::glossary;
use crate::machine::{Machine, Origin};
use crate::theme;
use eec_emu::power::{Hold, KeyCommand, KeyPosition, Release};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

/// The tooltip of a key control while a routine runs: the routine drives the key.
pub const ROUTINE_RUNNING: &str = "Routine running";

/// What pressed the starter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// A pointer held down on a Start control.
    Pointer,
    /// The C key.
    Key,
}

/// Why the starter is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Let {
    /// The pointer came up, on the control or outside it.
    PointerUp,
    /// The C key came up.
    KeyUp,
    /// The window lost focus.
    Blur,
    /// A routine starts, and drives the key from now on.
    Routine,
}

/// The window's hold on START: who pressed it, while the machine still holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Starter {
    by: Option<Press>,
}

/// Whether the machine's key is at START held until the next key command (the window's hold).
pub fn held(m: &Machine) -> bool {
    m.power().key() == KeyPosition::Start && m.power().hold() == Some(Hold::Held)
}

impl Starter {
    /// What pressed the starter, while the window holds it.
    #[cfg(test)]
    pub fn by(&self) -> Option<Press> {
        self.by
    }

    /// Turns the key to START, held until let go. A second press while it is held (key repeat,
    /// or the pointer and C together) changes and logs nothing. Returns whether the key moved.
    pub fn press(&mut self, by: Press, m: &mut Machine) -> Result<bool, String> {
        if self.by.is_some() && held(m) {
            return Ok(false);
        }
        m.key_command(KeyCommand { position: KeyPosition::Start, release: Release::Held }, Origin::Ui)?;
        self.by = Some(by);
        Ok(true)
    }

    /// Lets the starter go for `why`: the key springs back to On. A pointer-up lets go only a
    /// pointer's press and a key-up only the key's; losing focus and a routine starting let go
    /// either. Nothing happens unless the window pressed the starter and the machine still holds
    /// it (a reset, a key cycle or another position may have moved the key since). Returns
    /// whether the key moved.
    pub fn release(&mut self, why: Let, m: &mut Machine) -> Result<bool, String> {
        let Some(by) = self.by else { return Ok(false) };
        let ours = match why {
            Let::PointerUp => by == Press::Pointer,
            Let::KeyUp => by == Press::Key,
            Let::Blur | Let::Routine => true,
        };
        if !ours {
            return Ok(false);
        }
        self.by = None;
        if !held(m) {
            return Ok(false);
        }
        m.key_command(KeyCommand { position: KeyPosition::On, release: Release::None }, Origin::Ui)?;
        Ok(true)
    }
}

/// The key's positions and their labels, in the switch's order. Each label's definition is
/// `key.LABEL`.
pub const POSITIONS: [(KeyPosition, &str); 4] = [(KeyPosition::Off, "Off"), (KeyPosition::Acc, "Acc"), (KeyPosition::On, "On"), (KeyPosition::Start, "Start")];

/// Width of a segment of the toolbar's key, px.
pub const KEY_SEG_W: f32 = 40.0;

/// The key's transponder answers and their labels (EEC-V V4d). Each label's definition is
/// `transponder.LABEL`; the choice's own is `key.Transponder`.
pub const TRANSPONDERS: [(eec_emu::power::Transponder, &str); 3] =
    [(eec_emu::power::Transponder::Valid, "Valid"), (eec_emu::power::Transponder::None, "None"), (eec_emu::power::Transponder::Wrong, "Wrong")];

/// The glossary key of a transponder segment's tooltip. A valid key under a route that does not
/// check the key says which real condition stands in for it: route `switch` is a calibration with
/// the immobiliser switched off (a tune), route `state` the key-accepted state held in memory.
/// Under route `module` the strategy asks the PATS module about every key, so each says that.
pub fn transponder_key(label: &str, route: Option<eec_emu::ledger::PatsRoute>) -> String {
    use eec_emu::ledger::PatsRoute;
    match (label, route) {
        ("Valid", Some(PatsRoute::Switch)) => "transponder.Valid.switch".into(),
        ("Valid", Some(PatsRoute::State)) => "transponder.Valid.state".into(),
        (_, Some(PatsRoute::Module)) => format!("transponder.{label}.module"),
        _ => format!("transponder.{label}"),
    }
}

/// Width of a segment of the transponder choice, px.
pub const TRANSPONDER_SEG_W: f32 = 44.0;

/// The definition of a position's label, then `why` it is disabled (when it is).
fn about(label: &str, why: Option<&str>) -> String {
    glossary::with(&format!("key.{label}"), why.unwrap_or(""))
}

/// The toolbar's key: `Off | Acc | On | Start`, the key's position selected. `gates[i]` says
/// whether position `i` of [`POSITIONS`] may be chosen (else the tooltip line why not).
/// `on_select` gets Off, Acc or On on a click; Start is momentary: `on_start(true)` when the
/// pointer goes down on it, `on_start(false)` when a pointer comes up anywhere (on it or
/// outside it), so the starter is let go however the press ends.
pub fn segments(
    at: KeyPosition,
    gates: [Result<(), &'static str>; 4],
    on_select: impl Fn(&KeyPosition, &mut Window, &mut App) + 'static,
    on_start: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = "key".into();
    let (on_select, on_start) = (Rc::new(on_select), Rc::new(on_start));
    let n = POSITIONS.len();
    theme::segment_group(id.clone()).children(POSITIONS.iter().zip(gates).enumerate().map(move |(i, (&(pos, label), gate))| {
        let (sel, live) = (pos == at, gate.is_ok());
        let cell = theme::segment_cell(&id, i, n, label.into(), sel, live, KEY_SEG_W);
        let text = about(label, gate.err());
        if pos == KeyPosition::Start {
            let (down, up, out) = (on_start.clone(), on_start.clone(), on_start.clone());
            // Live, the tooltip also shows the hold-to-crank key.
            let cell = if live { cell.tooltip(theme::tip_action(text, Box::new(crate::app::StarterPress))) } else { cell.tooltip(theme::tip(text)) };
            cell.when(live, |d| d.on_mouse_down(MouseButton::Left, move |_, window, cx| down(&true, window, cx)))
                .on_mouse_up(MouseButton::Left, move |_, window, cx| up(&false, window, cx))
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| out(&false, window, cx))
        } else {
            let f = on_select.clone();
            cell.tooltip(theme::tip(text)).when(live && !sel, |d| d.on_click(move |_, window, cx| f(&pos, window, cx)))
        }
    }))
}

/// The angle of each of [`POSITIONS`] on the rotary key, degrees clockwise from straight up.
const ANGLES: [f32; 4] = [-60.0, -20.0, 20.0, 60.0];
/// The rotary key's box is this many times its dial's size wide: the dial in the middle, and
/// four hit strips of equal width, one per position, each under its position's mark.
const ROTARY_SPAN: f32 = 1.5;
/// Width of the VPWR lamp's cell, px (fixed, so what follows lays out alike in either theme).
const VPWR_W: f32 = 48.0;
/// The rotary key's dial in the Vehicle tab's header, px.
pub const ROTARY_HEADER: f32 = 24.0;
/// The rotary key's dial in the dashboard's key row, px: large enough for its labels.
pub const ROTARY_DASH: f32 = 32.0;
/// From this dial size up the positions are labelled, in a row under the dial, px.
const LABELLED_FROM: f32 = 32.0;
/// Height of the labels' row, and the width of each position's strip when labelled, px.
const LABEL_H: f32 = 12.0;
const LABEL_STRIP_W: f32 = 26.0;

/// Whether a dial `size` px across has its positions labelled.
fn labelled(size: f32) -> bool {
    size >= LABELLED_FROM
}

/// The rotary key's width (its strips side by side) for a dial `size` px across.
pub fn rotary_w(size: f32) -> f32 {
    if labelled(size) { LABEL_STRIP_W * POSITIONS.len() as f32 } else { size * ROTARY_SPAN }
}

/// The rotary key's height for a dial `size` px across: the dial, and the labels' row when
/// labelled.
pub fn rotary_h(size: f32) -> f32 {
    if labelled(size) { size + LABEL_H } else { size }
}

/// The rotary key and its VPWR lamp, side by side: their width, px.
#[cfg(test)]
pub fn switch_w(size: f32) -> f32 {
    rotary_w(size) + 4.0 + VPWR_W
}

/// The point `frac` of the radius out along `deg` (clockwise from up) from `c`.
fn polar(c: Point<Pixels>, r: f32, deg: f32, frac: f32) -> Point<Pixels> {
    let a = deg.to_radians();
    point(c.x + px(r * frac * a.sin()), c.y - px(r * frac * a.cos()))
}

/// The rotary key, a dial `size` px across, then the VPWR lamp (lit while the ECU has VPWR).
/// The barrel points at the key's position (in WARN at Start); each position has a mark on the
/// rim (Start's in WARN), faint where `gates` disables it. Under each mark is a hit strip with
/// the position's definition: a click on Off, Acc or On calls `on_select`, and Start is held as
/// on the toolbar ([`segments`]). From 32 px up each strip is wider and has its position's label
/// under the dial. While a routine runs (`locked`) the key is an indicator: an
/// INFO rim, no strips, and the tooltip `Routine running`.
pub fn rotary(
    at: KeyPosition,
    module_on: bool,
    size: f32,
    gates: [Result<(), &'static str>; 4],
    locked: bool,
    on_select: impl Fn(&KeyPosition, &mut Window, &mut App) + 'static,
    on_start: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let t = theme::tok();
    let pal = t.c;
    let r = size / 2.0;
    let w = rotary_w(size);
    let h = rotary_h(size);
    let current = POSITIONS.iter().position(|(p, _)| *p == at).unwrap_or(2);
    let live: [bool; 4] = std::array::from_fn(|i| !locked && gates[i].is_ok());
    let dial = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let c = point(bounds.origin.x + px(w / 2.0), bounds.origin.y + px(r));
            let line = |window: &mut Window, a: Point<Pixels>, b: Point<Pixels>, width: f32, colour: Hsla| {
                let mut p = PathBuilder::stroke(px(width));
                p.move_to(a);
                p.line_to(b);
                if let Ok(path) = p.build() {
                    window.paint_path(path, colour);
                }
            };
            // The face, drawn as the gauges draw theirs: a disc and its rim (INFO while locked).
            let ring = |frac: f32| (0..=48).map(move |k| polar(c, r, k as f32 * 7.5, frac));
            let mut face = PathBuilder::fill();
            for (k, pt) in ring(1.0).enumerate() {
                if k == 0 { face.move_to(pt) } else { face.line_to(pt) }
            }
            face.close();
            if let Ok(path) = face.build() {
                window.paint_path(path, pal.gauge_face);
            }
            let mut rim = PathBuilder::stroke(px(1.0));
            for (k, pt) in ring(0.96).enumerate() {
                if k == 0 { rim.move_to(pt) } else { rim.line_to(pt) }
            }
            if let Ok(path) = rim.build() {
                window.paint_path(path, if locked { pal.info } else { pal.border_strong });
            }
            for (i, deg) in ANGLES.iter().enumerate() {
                let colour: Hsla = match (live[i], i == 3) {
                    (false, _) => pal.faint.into(),
                    (true, true) => pal.warn.into(),
                    (true, false) => pal.text_2.into(),
                };
                line(window, polar(c, r, *deg, 0.62), polar(c, r, *deg, 0.9), 1.5, colour);
            }
            let barrel: Hsla = if at == KeyPosition::Start { pal.warn.into() } else { pal.text.into() };
            let deg = ANGLES[current];
            line(window, polar(c, r, deg, -0.4), polar(c, r, deg, 0.55), (size * 0.16).max(3.0), barrel);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w(px(w))
    .h(px(size));
    let (on_select, on_start) = (Rc::new(on_select), Rc::new(on_start));
    let strip_w = w / POSITIONS.len() as f32;
    // From LABELLED_FROM up, each position's label under its strip: the key's position in TEXT,
    // Start in WARN, the others MUTED, faint where disabled.
    let labels = POSITIONS.iter().enumerate().filter(|_| labelled(size)).map(move |(i, (_, label))| {
        let colour: Hsla = match (live[i] || locked, i == current, i == 3) {
            (_, true, _) => pal.text.into(),
            (false, _, _) => pal.faint.into(),
            (true, _, true) => pal.warn.into(),
            (true, _, false) => pal.muted.into(),
        };
        div()
            .absolute()
            .top(px(size))
            .left(px(strip_w * i as f32))
            .w(px(strip_w))
            .h(px(LABEL_H))
            .flex()
            .justify_center()
            .text_size(px(t.t_micro))
            .line_height(px(LABEL_H))
            .whitespace_nowrap()
            .text_color(colour)
            .child(*label)
    });
    let strips = POSITIONS.iter().zip(gates).enumerate().filter(|_| !locked).map(move |(i, (&(pos, label), gate))| {
        let strip = div()
            .id(("key-strip", i))
            .absolute()
            .top_0()
            .left(px(strip_w * i as f32))
            .w(px(strip_w))
            .h(px(h))
            .when(live[i], |d| d.cursor_pointer());
        let text = about(label, gate.err());
        if pos == KeyPosition::Start {
            let (down, up, out) = (on_start.clone(), on_start.clone(), on_start.clone());
            let strip = if live[i] { strip.tooltip(theme::tip_action(text, Box::new(crate::app::StarterPress))) } else { strip.tooltip(theme::tip(text)) };
            theme::probe(
                strip
                    .when(live[i], |d| d.on_mouse_down(MouseButton::Left, move |_, window, cx| down(&true, window, cx)))
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| up(&false, window, cx))
                    .on_mouse_up_out(MouseButton::Left, move |_, window, cx| out(&false, window, cx)),
                "@key-start",
            )
        } else {
            let f = on_select.clone();
            strip.tooltip(theme::tip(text)).when(live[i] && i != current, |d| d.on_click(move |_, window, cx| f(&pos, window, cx)))
        }
    });
    let dial_box = div().id("key-rotary").relative().flex_none().w(px(w)).h(px(h)).child(dial).children(labels).children(strips);
    let dial_box = if locked { dial_box.tooltip(theme::tip(glossary::with("tb.Key", ROUTINE_RUNNING))) } else { dial_box };
    h_flex()
        .id("key-switch")
        .flex_none()
        .gap_1()
        .child(dial_box)
        .child(
            div()
                .id("key-vpwr")
                .w(px(VPWR_W))
                .flex_none()
                .child(theme::indicator("VPWR", module_on, theme::Role::Ok))
                .tooltip(theme::gloss("key.VPWR")),
        )
}

/// The key one step from `from` towards Off (`dir` < 0) or On (`dir` > 0): Off, Acc and On, never
/// into Start (the starter is held, not stepped into). Start steps as On.
pub fn step(from: KeyPosition, dir: i8) -> KeyPosition {
    const LINE: [KeyPosition; 3] = [KeyPosition::Off, KeyPosition::Acc, KeyPosition::On];
    let at = LINE.iter().position(|p| *p == from).unwrap_or(2);
    let to = if dir < 0 { at.saturating_sub(1) } else if dir > 0 { (at + 1).min(2) } else { at };
    LINE[to]
}

#[cfg(test)]
mod tests {
    use super::{Let, Press, Starter, held, step};
    use crate::machine::tests::a9l_engine;
    use crate::machine::{Machine, Origin};
    use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
    use eec_emu::power::{KeyCommand, KeyPosition, Release};

    fn run(m: &mut Machine, s: f64) {
        m.run((s * DEFAULT_STATES_PER_SECOND as f64) as u64, u64::MAX, || false);
    }

    fn key(m: &Machine) -> KeyPosition {
        m.power().key()
    }

    /// A pointer held on Start cranks until it comes up, whether on the control or outside it
    /// (`on_mouse_up_out`); a key-up or a press repeated while held does nothing.
    #[test]
    fn a_pointer_holds_the_starter_until_it_comes_up() {
        let Some(mut m) = a9l_engine() else { return };
        run(&mut m, 0.2);
        let mut s = Starter::default();
        let logged = m.log.len();
        assert_eq!(s.press(Press::Pointer, &mut m), Ok(true));
        assert!(held(&m) && s.by() == Some(Press::Pointer));
        assert_eq!(s.press(Press::Pointer, &mut m), Ok(false), "a repeat while held");
        assert_eq!(s.press(Press::Key, &mut m), Ok(false), "C while the pointer holds it");
        assert_eq!(m.log.len(), logged + 1, "one entry for the press");
        run(&mut m, 0.3);
        assert_eq!(key(&m), KeyPosition::Start, "held while the pointer is down");
        assert_eq!(s.release(Let::KeyUp, &mut m), Ok(false), "a key-up does not let a pointer's press go");
        assert_eq!(key(&m), KeyPosition::Start);
        // The pointer comes up outside the control.
        assert_eq!(s.release(Let::PointerUp, &mut m), Ok(true));
        assert_eq!((key(&m), s.by()), (KeyPosition::On, None));
        assert_eq!(m.log.len(), logged + 2, "and one for the release");
        assert_eq!(s.release(Let::PointerUp, &mut m), Ok(false), "a second mouse-up does nothing");
        assert_eq!(m.log.len(), logged + 2);
    }

    /// C held cranks until C comes up; a pointer-up elsewhere does not let it go.
    #[test]
    fn the_c_key_holds_the_starter_until_it_comes_up() {
        let Some(mut m) = a9l_engine() else { return };
        run(&mut m, 0.2);
        let mut s = Starter::default();
        assert_eq!(s.press(Press::Key, &mut m), Ok(true));
        assert_eq!(s.release(Let::PointerUp, &mut m), Ok(false), "a click elsewhere");
        run(&mut m, 0.1);
        assert_eq!(key(&m), KeyPosition::Start);
        assert_eq!(s.release(Let::KeyUp, &mut m), Ok(true));
        assert_eq!(key(&m), KeyPosition::On);
    }

    /// Losing focus lets go whatever pressed the starter.
    #[test]
    fn losing_focus_lets_the_starter_go() {
        let Some(mut m) = a9l_engine() else { return };
        for by in [Press::Pointer, Press::Key] {
            let mut s = Starter::default();
            assert_eq!(s.press(by, &mut m), Ok(true));
            run(&mut m, 0.1);
            assert_eq!(s.release(Let::Blur, &mut m), Ok(true), "{by:?}");
            assert_eq!((key(&m), s.by()), (KeyPosition::On, None), "{by:?}");
        }
    }

    /// A routine starting lets go whatever pressed the starter, and once let go no late key-up
    /// or mouse-up touches a START the routine holds.
    #[test]
    fn a_routine_starting_lets_the_starter_go() {
        let Some(mut m) = a9l_engine() else { return };
        let mut s = Starter::default();
        assert_eq!(s.press(Press::Key, &mut m), Ok(true));
        assert_eq!(s.release(Let::Routine, &mut m), Ok(true));
        assert_eq!(key(&m), KeyPosition::On);
        // The routine turns the key to START itself, held.
        m.with_host(|h| eec_emu::routine::RoutineHost::set_key(h, KeyPosition::Start, Release::Held)).unwrap();
        assert_eq!(s.release(Let::KeyUp, &mut m), Ok(false));
        assert_eq!(s.release(Let::Blur, &mut m), Ok(false));
        assert_eq!(key(&m), KeyPosition::Start, "the routine's START is left alone");
    }

    /// A START the window did not hold (the Start button's until-running crank) is not let go by
    /// a stray release, and a key the machine moved since the press leaves nothing to let go.
    #[test]
    fn only_the_windows_hold_is_let_go() {
        let Some(mut m) = a9l_engine() else { return };
        let mut s = Starter::default();
        m.key_command(KeyCommand { position: KeyPosition::Start, release: Release::Running { max_s: 10.0 } }, Origin::Ui).unwrap();
        for why in [Let::PointerUp, Let::KeyUp, Let::Blur, Let::Routine] {
            assert_eq!(s.release(why, &mut m), Ok(false), "{why:?}");
        }
        assert_eq!(key(&m), KeyPosition::Start, "the crank goes on until the engine runs");
        m.key_command(KeyCommand { position: KeyPosition::On, release: Release::None }, Origin::Ui).unwrap();
        // Pressed, then the key moved by another control: the release finds nothing held.
        assert_eq!(s.press(Press::Pointer, &mut m), Ok(true));
        m.key_command(KeyCommand { position: KeyPosition::On, release: Release::None }, Origin::Ui).unwrap();
        let logged = m.log.len();
        assert_eq!(s.release(Let::PointerUp, &mut m), Ok(false));
        assert_eq!((s.by(), m.log.len()), (None, logged));
    }

    /// `[` and `]` step between Off, Acc and On, never into Start.
    #[test]
    fn key_steps_stop_at_off_and_on() {
        use KeyPosition::*;
        assert_eq!(step(On, -1), Acc);
        assert_eq!(step(Acc, -1), Off);
        assert_eq!(step(Off, -1), Off);
        assert_eq!(step(Off, 1), Acc);
        assert_eq!(step(Acc, 1), On);
        assert_eq!(step(On, 1), On, "never into Start");
        assert_eq!(step(Start, -1), Acc, "Start steps as On");
        assert_eq!(step(Start, 1), On);
    }
}
