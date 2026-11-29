//! The Pinout tab (EEC-V build plan V4h, D16): the module's connector as you would probe it. The
//! face (rows of pins, the supplies and grounds every chart agrees on) is the definitions file's
//! (`definitions/connectors/`, chosen by the processor and the bank count); which pin carries which
//! of the strategy's signals is its ledger's (`[signals] <id>.connector`), and what the harness
//! carries on a pin with no traced signal is its ledger's too (`[connector]`: a return, a bus, a
//! coil the module's own ignition stage drives); each pin's state is the machine's now. Signals
//! the ledger places on no pin are listed under the face, so a strategy with no connector data
//! still shows every pin it uses. Read-only: inputs are driven from Inputs.

use crate::app::EecApp;
use crate::glossary;
use crate::machine::Machine;
use crate::theme;
use eec_emu::connector::{Face, FaceSet, face_for, faces_near};
use eec_emu::cpu::CpuKind;
use eec_emu::ledger::{HarnessPin, Pin, Signal};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::sync::{Arc, OnceLock};

/// Width and height of a pin cell, px.
const CELL_W: f32 = 30.0;
const CELL_H: f32 = 22.0;

/// The faces in the first definitions folder holding any, above the working folder or the
/// program, read once (a change to the files is seen at the next start).
pub fn faces() -> &'static FaceSet {
    static FACES: OnceLock<FaceSet> = OnceLock::new();
    FACES.get_or_init(|| {
        let cwd = std::env::current_dir().unwrap_or_default();
        let exe = std::env::current_exe().unwrap_or_default();
        faces_near(&[cwd.as_path(), exe.as_path()])
    })
}

/// The face for the machine now: by its processor and its image's bank count.
pub fn face_of(m: &Machine) -> Option<Arc<Face>> {
    let cpu = m.cpu()?;
    let kind = if cpu.bus.x65.is_some() { CpuKind::I8065 } else { CpuKind::I8061 };
    let banks = cpu.bus.image.as_ref().map_or(1, |i| i.bank_map.len().max(1));
    face_for(&faces().faces, kind, banks)
}

/// One cell of the face.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Gap,
    /// A supply or ground every chart agrees on (`conn.<kind>`).
    Fixed { pin: u16, kind: String },
    /// One of the strategy's signals: its name and resource (`hso:0`), whether it is active, its
    /// state as text, and the connector pin's own label and source.
    Signal { pin: u16, name: String, resource: String, on: bool, state: String, pin_label: String, pin_src: String },
    /// A pin the harness uses with no traced signal of the module behind it (`[connector]`):
    /// what it carries, and the label and source of that.
    Harness { pin: u16, function: String, label: String, src: String },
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

/// The face filled in from `signals` and the harness pins `harness`, each signal's state from
/// `state`. A signal's pin wins over a harness pin, and either over the face's fixed pin.
pub fn model(face: &Face, signals: &[Signal], harness: &[HarnessPin], state: &dyn Fn(Pin) -> (bool, String)) -> PinoutModel {
    let on_face = |s: &&Signal| s.connector.as_ref().is_some_and(|c| (1..=face.pins).contains(&c.pin));
    let on_pin = |pin: u16| signals.iter().find(|s| s.connector.as_ref().is_some_and(|c| c.pin == pin));
    let rows = face
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| match *c {
                    None => Cell::Gap,
                    Some(pin) => match (on_pin(pin), harness.iter().find(|h| h.pin == pin), face.fixed_at(pin)) {
                        (None, Some(h), _) => Cell::Harness { pin, function: h.function.clone(), label: h.meta.label.as_str().to_string(), src: h.meta.src.clone().unwrap_or_default() },
                        (Some(s), _, _) => {
                            let (on, st) = state(s.pin);
                            let c = s.connector.as_ref().expect("on a pin");
                            Cell::Signal { pin, name: name_of(s), resource: s.pin.to_string(), on, state: st, pin_label: c.label.as_str().to_string(), pin_src: c.src.clone() }
                        }
                        (None, None, Some(f)) => Cell::Fixed { pin, kind: f.kind.clone() },
                        (None, None, None) => Cell::Unmapped { pin },
                    },
                })
                .collect()
        })
        .collect();
    let unplaced = signals
        .iter()
        .filter(|s| !on_face(s))
        .map(|s| {
            let (on, st) = state(s.pin);
            (name_of(s), on, st)
        })
        .collect();
    PinoutModel { face: face.name.clone(), rows, unplaced }
}

/// A pin's state on the machine now ([`Pin::reading`], the core's): active, and as text.
pub fn pin_state(m: &Machine, pin: Pin) -> (bool, String) {
    m.cpu().map_or((false, String::new()), |cpu| {
        let r = pin.reading(&cpu.bus);
        (r.active(), r.to_string())
    })
}

impl EecApp {
    /// The Pinout tab: the face, then the signals on no pin of it.
    pub(crate) fn render_pinout(&mut self) -> AnyElement {
        let t = theme::tok();
        let set = faces();
        // Why there is no face: no definitions folder, files that did not read, or none for this
        // processor and bank count.
        let Some(face) = face_of(&self.machine) else {
            let why = match (&set.folder, set.errors.first()) {
                (None, _) => "No connector definitions folder found (definitions/connectors)".to_string(),
                (Some(_), Some(e)) => format!("A connector definition did not read: {e}"),
                (Some(_), None) => "No connector face for this processor and bank count".to_string(),
            };
            return div().id("pinout-none").p_2().text_color(t.c.muted).child(why).into_any_element();
        };
        let m = &self.machine;
        let signals: &[Signal] = m.ledger.as_deref().map_or(&[], |l| &l.signals);
        let harness: &[HarnessPin] = m.ledger.as_deref().map_or(&[], |l| &l.harness);
        let model = model(&face, signals, harness, &|pin| pin_state(m, pin));
        let cell = |c: &Cell, i: usize, j: usize| -> AnyElement {
            let base = div().id(("pin", i * 1000 + j)).w(px(CELL_W)).h(px(CELL_H)).flex_none().flex().items_center().justify_center().rounded(px(t.r_sm)).border_1().font_family(t.mono).text_size(px(t.t_note));
            match c {
                Cell::Gap => div().w(px(CELL_W / 2.0)).flex_none().into_any_element(),
                Cell::Fixed { pin, kind } => base.border_color(t.c.border_strong).text_color(t.c.text).child(pin.to_string()).tooltip(theme::tip(glossary::with(&format!("conn.{kind}"), &format!("Pin {pin}")))).into_any_element(),
                Cell::Signal { pin, name, resource, on, state, pin_label, pin_src } => {
                    let about = format!("{name} ({resource}), pin {pin}: {state}\nPin {pin_label}: {pin_src}");
                    let d = base.border_color(t.c.accent).child(pin.to_string()).tooltip(theme::tip(about));
                    if *on { d.bg(t.c.fill(theme::Role::Ok)).text_color(t.c.on_status) } else { d.text_color(t.c.text) }.into_any_element()
                }
                Cell::Harness { pin, function, label, src } => {
                    let about = format!("{function}, pin {pin}\nNo ECU signal traced to this pin\nPin {label}: {src}");
                    base.border_color(t.c.border_strong).border_dashed().text_color(t.c.muted).child(pin.to_string()).tooltip(theme::tip(glossary::with("conn.harness", &about))).into_any_element()
                }
                Cell::Unmapped { pin } => base.border_color(t.c.border).text_color(t.c.faint).child(pin.to_string()).tooltip(theme::tip(glossary::with("conn.unmapped", &format!("Pin {pin}")))).into_any_element(),
            }
        };
        let rows = v_flex().gap_1().children(model.rows.iter().enumerate().map(|(i, row)| h_flex().gap_1().children(row.iter().enumerate().map(|(j, c)| cell(c, i, j)))));
        let errors = set.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>();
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
        let errors = (!errors.is_empty()).then(|| div().id("pinout-errors").text_color(t.c.warn).child(format!("Connector definitions that did not read: {}", errors.join("; "))));
        theme::probe(v_flex().id("pinout").size_full().p_2().gap_3().overflow_y_scrollbar().child(header).child(rows).children(unplaced).children(errors), "pinout").into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: the glob would bring gpui's own `test` attribute over the standard one.
    use super::{Cell, Pin, PinoutModel, face_of, faces, model};

    /// V4h: the face follows the processor and the bank count, not the strategy: an 8061 image
    /// gets the 60-pin face, a four-bank 8065 image the 104-pin face, each pin once.
    #[test]
    fn pinout_face_by_kind_8061() {
        let Some(a9l) = crate::machine::tests::a9l_engine() else { return };
        assert_eq!(face_of(&a9l).map(|f| f.id.clone()).as_deref(), Some("eec-iv-60"));
    }

    #[test]
    fn pinout_face_by_kind() {
        use crate::machine::Rom;
        assert!(faces().errors.is_empty() && faces().faces.len() == 2, "{:?}", faces());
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
        let face = faces().faces.iter().find(|f| f.id == "eec-v-104").expect("the 104-pin face").clone();
        let l = crate::test_library::library().ledgers.iter().find(|l| l.strategy == "CDAN4-1ade4466").expect("FTE1's ledger").clone();
        let off = |_: Pin| (false, String::new());
        let pin_of = |c: &Cell| match c {
            Cell::Signal { pin, .. } | Cell::Fixed { pin, .. } | Cell::Harness { pin, .. } | Cell::Unmapped { pin } => Some(*pin),
            Cell::Gap => None,
        };
        let at = |m: &PinoutModel, pin: u16| m.rows.iter().flatten().find(|c| pin_of(c) == Some(pin)).cloned();
        let name = |m: &PinoutModel, pin: u16| match at(m, pin) {
            Some(Cell::Signal { name, .. }) => name,
            other => panic!("pin {pin}: {other:?}"),
        };
        let mut signals = l.signals.clone();
        let m = model(&face, &signals, &l.harness, &off);
        assert_eq!((name(&m, 75), name(&m, 101)), ("INJ1".to_string(), "INJ2".to_string()));
        assert_eq!(at(&m, 55), Some(Cell::Fixed { pin: 55, kind: "kapwr".into() }));
        assert_eq!(at(&m, 2), Some(Cell::Unmapped { pin: 2 }));
        assert!(m.unplaced.iter().any(|(n, ..)| n == "TP"), "TP has no pin: {:?}", m.unplaced);
        let (a, b) = (signals.iter().position(|s| s.name == "inj1").unwrap(), signals.iter().position(|s| s.name == "inj2").unwrap());
        let (da, db) = (signals[a].display.clone(), signals[b].display.clone());
        signals[a].display = db;
        signals[b].display = da;
        let swapped = model(&face, &signals, &l.harness, &off);
        assert_eq!((name(&swapped, 75), name(&swapped, 101)), ("INJ2".to_string(), "INJ1".to_string()));
        signals[a].connector = None;
        let moved = model(&face, &signals, &l.harness, &off);
        assert_eq!(at(&moved, 75), Some(Cell::Unmapped { pin: 75 }));
        assert!(moved.unplaced.iter().any(|(n, ..)| n == "INJ2"));
    }

    /// RUTH's connector-c421.md: a `[connector]` pin shows what the harness carries there, with
    /// its label; a signal placed on the same pin takes it over; RUTH's 104-pin face is filled
    /// but for the pins with no circuit in the chart.
    #[test]
    fn harness_pins_fill_the_face() {
        let face = faces().faces.iter().find(|f| f.id == "eec-v-104").expect("the 104-pin face").clone();
        let l = crate::test_library::library().ledgers.iter().find(|l| l.strategy == "ATAFF").expect("RUTH's ledger").clone();
        let off = |_: Pin| (false, String::new());
        let m = model(&face, &l.signals, &l.harness, &off);
        let cells: Vec<&Cell> = m.rows.iter().flatten().collect();
        let find = |pin: u16| cells.iter().find(|c| matches!(c, Cell::Signal { pin: p, .. } | Cell::Harness { pin: p, .. } | Cell::Fixed { pin: p, .. } | Cell::Unmapped { pin: p } if *p == pin)).copied().cloned();
        match find(15) {
            Some(Cell::Harness { function, label, .. }) => assert!(function.starts_with("SCP") && label == "FACT", "{function} {label}"),
            other => panic!("pin 15: {other:?}"),
        }
        assert!(matches!(find(70), Some(Cell::Signal { ref name, .. }) if name == "INJ1"));
        assert_eq!(find(3), Some(Cell::Unmapped { pin: 3 }));
        assert_eq!(cells.iter().filter(|c| matches!(c, Cell::Unmapped { .. })).count(), 30);
        assert_eq!(cells.iter().filter(|c| matches!(c, Cell::Gap)).count(), 4, "each row split 13 and 13");
        let mut signals = l.signals.clone();
        let i = signals.iter().position(|s| s.name == "tp").unwrap();
        signals[i].connector.as_mut().unwrap().pin = 90;
        let over = model(&face, &signals, &l.harness, &off);
        assert!(over.rows.iter().flatten().any(|c| matches!(c, Cell::Signal { pin: 90, name, .. } if name == "TP")), "a signal wins over a harness pin");
    }
}
