//! The Pinout tab (EEC-V build plan V4h, D16): the module's connector as you would probe it. The
//! face (rows of pins, the supplies and grounds every chart agrees on) is the definitions file's
//! (`definitions/connectors/`, chosen by the processor and the bank count); which pin carries which
//! of the strategy's signals is its ledger's (`[signals] <id>.connector`); each pin's state is the
//! machine's now. Signals the ledger places on no pin are listed under the face, so a strategy with
//! no connector data still shows every pin it uses. Read-only: inputs are driven from Inputs.

use crate::app::EecApp;
use crate::glossary;
use crate::machine::Machine;
use crate::theme;
use eec_emu::connector::{Face, face_for, faces_near};
use eec_emu::cpu::CpuKind;
use eec_emu::ledger::{Pin, Signal};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::sync::{Arc, OnceLock};

/// Width and height of a pin cell, px.
const CELL_W: f32 = 30.0;
const CELL_H: f32 = 22.0;

/// The faces in the definitions folder above the working folder or the program, read once.
pub fn faces() -> &'static [Arc<Face>] {
    static FACES: OnceLock<Vec<Arc<Face>>> = OnceLock::new();
    FACES.get_or_init(|| {
        let cwd = std::env::current_dir().unwrap_or_default();
        let exe = std::env::current_exe().unwrap_or_default();
        faces_near(&[cwd.as_path(), exe.as_path()]).0
    })
}

/// The face for the machine now: by its processor and its image's bank count.
pub fn face_of(m: &Machine) -> Option<Arc<Face>> {
    let cpu = m.cpu()?;
    let kind = if cpu.bus.x65.is_some() { CpuKind::I8065 } else { CpuKind::I8061 };
    let banks = cpu.bus.image.as_ref().map_or(1, |i| i.bank_map.len().max(1));
    face_for(faces(), kind, banks)
}

/// One cell of the face.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Gap,
    /// A supply or ground every chart agrees on (`conn.<kind>`).
    Fixed { pin: u16, kind: String },
    /// One of the strategy's signals: its name, whether it is active and its state as text.
    Signal { pin: u16, name: String, on: bool, state: String },
    /// No signal known on the pin.
    Unmapped { pin: u16 },
}

/// The face filled in: its rows and the signals on no pin of it.
#[derive(Clone, Debug, PartialEq)]
pub struct PinoutModel {
    pub face: String,
    pub rows: Vec<Vec<Cell>>,
    /// (name, active, state) of each signal with no connector pin, in ledger order.
    pub unplaced: Vec<(String, bool, String)>,
}

/// A signal's name as the UI shows it.
fn name_of(s: &Signal) -> String {
    s.display.clone().unwrap_or_else(|| s.name.clone())
}

/// The face filled in from `signals`, each signal's state from `state`.
pub fn model(face: &Face, signals: &[Signal], state: &dyn Fn(Pin) -> (bool, String)) -> PinoutModel {
    let on_pin = |pin: u16| signals.iter().find(|s| s.connector.as_ref().is_some_and(|c| c.pin == pin));
    let rows = face
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| match *c {
                    None => Cell::Gap,
                    Some(pin) => match (on_pin(pin), face.fixed_at(pin)) {
                        (Some(s), _) => {
                            let (on, st) = state(s.pin);
                            Cell::Signal { pin, name: name_of(s), on, state: st }
                        }
                        (None, Some(f)) => Cell::Fixed { pin, kind: f.kind.clone() },
                        (None, None) => Cell::Unmapped { pin },
                    },
                })
                .collect()
        })
        .collect();
    let unplaced = signals
        .iter()
        .filter(|s| s.connector.as_ref().is_none_or(|c| c.pin > face.pins))
        .map(|s| {
            let (on, st) = state(s.pin);
            (name_of(s), on, st)
        })
        .collect();
    PinoutModel { face: face.name.clone(), rows, unplaced }
}

/// A pin's state on the machine now: active, and as text (a level, counts or a duty).
pub fn pin_state(m: &Machine, pin: Pin) -> (bool, String) {
    let Some(cpu) = m.cpu() else { return (false, String::new()) };
    let (bus, p) = (&cpu.bus, &cpu.bus.periph);
    let level = |b: bool| (b, if b { "high".to_string() } else { "low".to_string() });
    let duty = |d: f64| (d > 0.0, format!("{:.0} %", d * 100.0));
    match pin {
        Pin::Hsi(n) => level(p.hsi_pins() >> n & 1 == 1),
        Pin::Hso(n) => level(p.hso_pins >> n & 1 == 1),
        Pin::Lso(n) => level(p.lso >> n & 1 == 1),
        Pin::Bidi(n) => level(p.bidir_out >> n & 1 == 1),
        Pin::Ad(n) => {
            let c = p.ad_inputs.get(n as usize).copied().unwrap_or(0);
            (c > 0, format!("{c} counts"))
        }
        Pin::Ext(n) => {
            let c = bus.x65.as_deref().and_then(|x| x.converter.get(n as usize).copied()).unwrap_or(0);
            (c > 0, format!("{c} counts"))
        }
        Pin::Dco(n) => duty(Pin::duce_duty(bus, n)),
        Pin::Dev { addr, ch } => duty(Pin::device_duty(bus, addr, ch)),
        Pin::PortIn { addr, bit } => level(bus.input_port(addr) >> bit & 1 == 1),
        Pin::PortOut { addr, bit } => level(bus.peek8(addr) >> bit & 1 == 1),
    }
}

impl EecApp {
    /// The Pinout tab: the face, then the signals on no pin of it.
    pub(crate) fn render_pinout(&mut self) -> AnyElement {
        let t = theme::tok();
        let Some(face) = face_of(&self.machine) else {
            return div().p_2().text_color(t.c.muted).child("No connector face for this machine").into_any_element();
        };
        let signals = self.machine.ledger.as_ref().map(|l| l.signals.clone()).unwrap_or_default();
        let m = &self.machine;
        let model = model(&face, &signals, &|pin| pin_state(m, pin));
        let cell = |c: &Cell, i: usize, j: usize| -> AnyElement {
            let base = div().id(("pin", i * 1000 + j)).w(px(CELL_W)).h(px(CELL_H)).flex_none().flex().items_center().justify_center().rounded(px(t.r_sm)).border_1().font_family(t.mono).text_size(px(t.t_note));
            match c {
                Cell::Gap => div().w(px(CELL_W / 2.0)).flex_none().into_any_element(),
                Cell::Fixed { pin, kind } => base.border_color(t.c.border_strong).text_color(t.c.text).child(pin.to_string()).tooltip(theme::tip(glossary::with(&format!("conn.{kind}"), &format!("Pin {pin}")))).into_any_element(),
                Cell::Signal { pin, name, on, state } => {
                    let about = format!("{name}, pin {pin}\n{state}");
                    let d = base.border_color(t.c.accent).child(pin.to_string()).tooltip(theme::tip(about));
                    if *on { d.bg(t.c.fill(theme::Role::Ok)).text_color(t.c.on_status) } else { d.text_color(t.c.text) }.into_any_element()
                }
                Cell::Unmapped { pin } => base.border_color(t.c.border).text_color(t.c.faint).child(pin.to_string()).tooltip(theme::tip(glossary::with("conn.unmapped", &format!("Pin {pin}")))).into_any_element(),
            }
        };
        let rows = v_flex().gap_1().children(model.rows.iter().enumerate().map(|(i, row)| h_flex().gap_1().children(row.iter().enumerate().map(|(j, c)| cell(c, i, j)))));
        let header = h_flex()
            .gap_2()
            .child(div().id("pinout-face").font_weight(FontWeight::SEMIBOLD).child(model.face.clone()).tooltip(theme::tip(glossary::with("pinout.Face", &format!("Layout {}: {}", face.layout_label, face.layout_src)))));
        let unplaced = (!model.unplaced.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .child(div().id("pinout-unplaced").text_color(t.c.muted).child("Signals on no pin").tooltip(theme::gloss("pinout.Unplaced")))
                .child(h_flex().flex_wrap().gap_x_3().gap_y_1().children(model.unplaced.iter().enumerate().map(|(i, (name, on, state))| {
                    theme::indicator(name.clone(), *on, theme::Role::Ok).id(("unplaced", i)).tooltip(theme::tip(format!("{name}\n{state}")))
                })))
        });
        theme::probe(v_flex().id("pinout").size_full().p_2().gap_3().overflow_y_scrollbar().child(header).child(rows).children(unplaced), "pinout").into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: the glob would bring gpui's own `test` attribute over the standard one.
    use super::{Cell, Pin, PinoutModel, face_of, faces, model};

    /// V4h: the face follows the processor and the bank count, not the strategy: an 8061 image
    /// gets the 60-pin face, a four-bank 8065 image the 104-pin face, each pin once.
    #[test]
    fn pinout_face_by_kind() {
        use crate::machine::Rom;
        let Some(a9l) = crate::machine::tests::a9l_engine() else { return };
        assert_eq!(face_of(&a9l).map(|f| f.id.clone()).as_deref(), Some("eec-iv-60"));
        let corpus = eec_emu::library::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(corpus.join("NGIC9/roms/12AF_NGIC9A5.256k.bin")).unwrap()).unwrap();
        let f = face_of(&m).expect("a face");
        assert_eq!(f.id, "eec-v-104");
        let mut pins: Vec<u16> = f.rows.iter().flatten().flatten().copied().collect();
        pins.sort_unstable();
        assert_eq!(pins, (1..=104).collect::<Vec<_>>());
    }

    /// V4h: a signal with a connector pin shows on it by its ledger name, and moves with the
    /// ledger: swapping two signals' names swaps the cells; a signal with no pin is listed under
    /// the face; a pin with neither a signal nor a fixed kind is unmapped.
    #[test]
    fn pins_follow_the_ledger_labels() {
        let face = faces().iter().find(|f| f.id == "eec-v-104").expect("the 104-pin face").clone();
        let l = crate::test_library::library().ledgers.iter().find(|l| l.strategy == "CDAN4-1ade4466").expect("FTE1's ledger").clone();
        let off = |_: Pin| (false, String::new());
        let pin_of = |c: &Cell| match c {
            Cell::Signal { pin, .. } | Cell::Fixed { pin, .. } | Cell::Unmapped { pin } => Some(*pin),
            Cell::Gap => None,
        };
        let at = |m: &PinoutModel, pin: u16| m.rows.iter().flatten().find(|c| pin_of(c) == Some(pin)).cloned();
        let name = |m: &PinoutModel, pin: u16| match at(m, pin) {
            Some(Cell::Signal { name, .. }) => name,
            other => panic!("pin {pin}: {other:?}"),
        };
        let mut signals = l.signals.clone();
        let m = model(&face, &signals, &off);
        assert_eq!((name(&m, 75), name(&m, 101)), ("INJ1".to_string(), "INJ2".to_string()));
        assert_eq!(at(&m, 55), Some(Cell::Fixed { pin: 55, kind: "kapwr".into() }));
        assert_eq!(at(&m, 2), Some(Cell::Unmapped { pin: 2 }));
        assert!(m.unplaced.iter().any(|(n, ..)| n == "TP"), "TP has no pin: {:?}", m.unplaced);
        let (a, b) = (signals.iter().position(|s| s.name == "inj1").unwrap(), signals.iter().position(|s| s.name == "inj2").unwrap());
        let (da, db) = (signals[a].display.clone(), signals[b].display.clone());
        signals[a].display = db;
        signals[b].display = da;
        let swapped = model(&face, &signals, &off);
        assert_eq!((name(&swapped, 75), name(&swapped, 101)), ("INJ2".to_string(), "INJ1".to_string()));
        signals[a].connector = None;
        let moved = model(&face, &signals, &off);
        assert_eq!(at(&moved, 75), Some(Cell::Unmapped { pin: 75 }));
        assert!(moved.unplaced.iter().any(|(n, ..)| n == "INJ2"));
    }
}
