//! Faults tab (faults plan F2): every analogue input the ledger names, each with its wire-fault
//! switches (OK, Open, Gnd, Vref) and a fixed reading on a slider; the raw A/D and converter
//! channels on request; the strategy's pulse inputs and outputs, listed with the step that brings
//! their faults; and what the ECU has stored. Every change goes through the session's
//! `fault_add` and `fault_clear` (the one validator) and the command log. A fault is the user's
//! (a switch); what the ECU stores is the strategy's (an indicator).

use crate::app::{BannerKind, EecApp};
use crate::machine::Origin;
use crate::theme::{self, Segment};
use eec_emu::faults::{Clear, Fault, FaultKind, FaultSpec, FaultState, TargetMap, input_name, target_of, wire_level};
use eec_emu::ledger::{AnalogIn, Pin};
use eec_emu::session::Command as SessionCommand;
use gpui_kit::component::button::Button;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

/// The wire-fault choices, in segment order: the wire mended, then each wire fault.
pub const CHOICES: [(&str, Option<FaultKind>); 4] = [("OK", None), ("Open", Some(FaultKind::Open)), ("Gnd", Some(FaultKind::ShortGround)), ("Vref", Some(FaultKind::ShortVref))];

/// The columns: (header, width px, glossary key).
pub const COLUMNS: [(&str, f32, &str); 7] = [
    ("Sensor", 76., "fault.Sensor"),
    ("Pin", 52., "fault.Pin"),
    ("Reads", 104., "fault.Reads"),
    ("Wire", 184., "fault.Wire"),
    ("Fixed", 56., "fault.Fixed"),
    ("Reading", 230., "fault.Reading"),
    ("State", 72., "fault.State"),
];

/// One input's row: what it is, what the module reads on it, which wire faults its ledger gives
/// a level for, and the fault on it now.
#[derive(Clone, Debug, PartialEq)]
pub struct SensorRow {
    /// The signal's name, or the raw input's (`ad:5`).
    pub name: String,
    pub input: AnalogIn,
    /// What the module reads now, a fault included.
    pub reads: Option<u16>,
    /// Open, Gnd and Vref: available, or the session's reason it is refused.
    pub wires: [Result<(), String>; 3],
    /// The fault that sets the input now (the latest active one), else the next pending one.
    pub fault: Option<(FaultKind, FaultState)>,
    /// Some fault on the input has not expired (Clear has something to clear).
    pub faulted: bool,
}

impl SensorRow {
    /// The selected wire segment: OK with no fault, the fault's kind, none for a fixed reading.
    pub fn selected(&self) -> Option<usize> {
        match self.fault {
            None => Some(0),
            Some((k, _)) => CHOICES.iter().position(|(_, c)| *c == Some(k)),
        }
    }

    /// The fixed reading on the input now, if that is its fault.
    pub fn fixed(&self) -> Option<u16> {
        match self.fault {
            Some((FaultKind::Counts(n), _)) => Some(n),
            _ => None,
        }
    }
}

/// Whether the machine converts `input` (an 8061 has 13 A/D channels and no converter).
fn converted(map: &TargetMap, input: AnalogIn) -> bool {
    match input {
        AnalogIn::Ad(n) => n < map.ad_channels as usize,
        AnalogIn::Ext(n) => n < map.ext_channels as usize,
    }
}

/// The rows: each named input the machine converts, then (with `raw`) every other A/D and
/// converter channel. `reads` gives what the module reads on an input now.
pub fn sensor_rows(map: &TargetMap, faults: &[Fault], now: u64, raw: bool, reads: impl Fn(AnalogIn) -> Option<u16>) -> Vec<SensorRow> {
    let row = |name: String, input: AnalogIn, wires: [Result<(), String>; 3]| {
        let live: Vec<&Fault> = faults.iter().filter(|f| f.input == input && f.state(now) != FaultState::Expired).collect();
        let pick = |s: FaultState| live.iter().rev().find(|f| f.state(now) == s).map(|f| (f.kind, s));
        SensorRow { name, input, reads: reads(input), wires, fault: pick(FaultState::Active).or_else(|| pick(FaultState::Pending)), faulted: !live.is_empty() }
    };
    let mut rows: Vec<SensorRow> = map
        .targets
        .iter()
        .filter(|t| converted(map, t.input))
        .map(|t| {
            let wire = |k: FaultKind| wire_level(Some(t), &t.name, k).map(|_| ()).map_err(|e| e.to_string());
            row(t.name.clone(), t.input, [wire(FaultKind::Open), wire(FaultKind::ShortGround), wire(FaultKind::ShortVref)])
        })
        .collect();
    if raw {
        let named: Vec<AnalogIn> = map.targets.iter().map(|t| t.input).collect();
        let inputs = (0..map.ad_channels as usize).map(AnalogIn::Ad).chain((0..map.ext_channels as usize).map(AnalogIn::Ext));
        for input in inputs.filter(|i| !named.contains(i)) {
            let name = input_name(input);
            let why = || Err(format!("{name} has no signal in the ledger, so no wiring: only a fixed reading"));
            rows.push(row(name.clone(), input, [why(), why(), why()]));
        }
    }
    rows
}

/// A ledger signal on a pin that is not an analogue input, with why it cannot be faulted yet.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceRow {
    pub name: String,
    pub pin: String,
    pub why: &'static str,
}

/// The ledger's other signals: pulse and switch inputs, then outputs.
pub fn device_rows(map: &TargetMap) -> Vec<DeviceRow> {
    let mut rows: Vec<(u8, DeviceRow)> = map
        .others
        .iter()
        .map(|(name, pin)| {
            let (order, why) = match pin {
                Pin::Hsi(_) | Pin::Cap { .. } => (0, "Pulse input: missing pulses and stuck faults come with faults step F3."),
                Pin::PortIn { .. } | Pin::LsiX { .. } => (1, "Switch input: stuck faults come with faults step F3."),
                _ => (2, "Output: open-load and stuck faults come with the engine-fault step (FE)."),
            };
            (order, DeviceRow { name: name.clone(), pin: pin.to_string(), why })
        })
        .collect();
    rows.sort_by_key(|(o, _)| *o);
    rows.into_iter().map(|(_, r)| r).collect()
}

/// The commands that put `choice` on input `name`: its faults cleared (when it has any), then the
/// new fault, open-ended. `None` mends the wire.
pub fn set_commands(name: &str, faulted: bool, choice: Option<FaultKind>) -> Vec<SessionCommand> {
    let mut out = Vec::new();
    if faulted {
        out.push(SessionCommand::FaultClear { which: Clear::Target(name.to_string()) });
    }
    if let Some(kind) = choice {
        out.push(SessionCommand::FaultAdd { spec: FaultSpec { target: target_of(name), kind, at_s: None, for_s: None, label: None } });
    }
    out
}

/// What an input reads, as the column shows it: counts, and volts on an A/D channel (5 V
/// reference). A converter word has no volts here: the converter's scale is the ledger's.
pub fn reads_text(input: AnalogIn, counts: u16) -> String {
    match input {
        AnalogIn::Ad(_) => format!("{counts} · {:.2} V", counts as f64 * 5.0 / 1023.0),
        AnalogIn::Ext(_) => format!("{counts}"),
    }
}

impl EecApp {
    /// Runs `cmds` through the logged fault path; the first refusal stops them and shows why.
    fn fault_commands(&mut self, cmds: Vec<SessionCommand>, cx: &mut Context<Self>) {
        for cmd in cmds {
            if let Err(e) = self.machine.fault_command(cmd, Origin::Ui) {
                self.toast(BannerKind::Error, e);
                break;
            }
        }
        cx.notify();
    }

    /// The row of input `name` as it stands now.
    fn fault_row(&self, name: &str) -> Option<SensorRow> {
        let map = self.machine.fault_target_map()?;
        let (faults, now) = self.machine.faults();
        sensor_rows(&map, &faults, now, true, |a| self.machine.input_counts(a)).into_iter().find(|r| r.name == name)
    }

    /// Puts `choice` on input `name` (see [`set_commands`]).
    fn set_fault(&mut self, name: &str, choice: Option<FaultKind>, cx: &mut Context<Self>) {
        let faulted = self.fault_row(name).is_some_and(|r| r.faulted);
        self.fault_commands(set_commands(name, faulted, choice), cx);
    }

    /// The slider of input `name`, made the first time its row draws, starting at what the input
    /// reads. Released while the input's reading is fixed, it fixes the new reading.
    fn fault_slider(&mut self, row: &SensorRow, cx: &mut Context<Self>) -> Entity<SliderState> {
        if let Some(s) = self.fault_sliders.get(&row.name) {
            return s.clone();
        }
        let max = row.input.max_counts() as f32;
        let step = if max > 1023.0 { 16.0 } else { 1.0 };
        let start = row.fixed().or(row.reads).unwrap_or(0) as f32;
        let s = cx.new(|_| SliderState::new().max(max).min(0.0).step(step).default_value(start));
        let name = row.name.clone();
        let sub = cx.subscribe(&s, move |this: &mut EecApp, _, ev: &SliderEvent, cx| {
            if let SliderEvent::Release(v) = ev {
                let n = v.start().round().clamp(0.0, max) as u16;
                if this.fault_row(&name).is_some_and(|r| r.fixed().is_some_and(|f| f != n)) {
                    this.set_fault(&name, Some(FaultKind::Counts(n)), cx);
                }
            }
            cx.notify();
        });
        self._subs.push(sub);
        self.fault_sliders.insert(row.name.clone(), s.clone());
        s
    }

    // Gate: CONSUMERS[faults] "ui Faults tab".
    pub(crate) fn render_faults(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme::tok();
        let muted = theme::muted();
        let Some(map) = self.machine.fault_target_map() else {
            return div().p_2().text_color(muted).child("Load a ROM to fault its sensors.").into_any_element();
        };
        let (faults, now) = self.machine.faults();
        let rows = sensor_rows(&map, &faults, now, self.fault_show_raw, |a| self.machine.input_counts(a));
        let devices = device_rows(&map);
        let any_fault = faults.iter().any(|f| f.state(now) != FaultState::Expired);

        let raw_switch = Switch::new("fault-raw")
            .xsmall()
            .tab_stop(false)
            .label("Raw channels")
            .checked(self.fault_show_raw)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.fault_show_raw = *on;
                cx.notify();
            }));
        let clear_all = theme::button(
            Button::new("fault-clear-all")
                .xsmall()
                .label("Clear all")
                .tab_stop(false)
                .disabled(!any_fault)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.fault_commands(vec![SessionCommand::FaultClear { which: Clear::All }], cx))),
            false,
        );
        // What the ECU has stored (the strategy's indicator, read from its RAM).
        let stored = self.machine.stored_codes().map(|codes| if codes.is_empty() { "none".to_string() } else { codes.into_iter().map(|c| c.code).collect::<Vec<_>>().join(" ") });
        let bar = h_flex()
            .gap_3()
            .child(theme::tipped("fault-raw-tip", raw_switch.into_any_element(), theme::gloss("fault.Raw channels")))
            .child(theme::tipped("fault-clear-all-tip", clear_all, theme::gloss("fault.Clear all")))
            .children(stored.map(|s| theme::kv_tip("fault-stored", "Stored codes", s, crate::glossary::text("fault.Stored codes"))));

        let header = theme::table::row().children(COLUMNS.iter().map(|(h, w, key)| div().id(*key).child(theme::table::header_cell(*h, *w, false)).tooltip(theme::gloss(key))));

        let mut list: Vec<AnyElement> = Vec::with_capacity(rows.len());
        for r in &rows {
            let slider = self.fault_slider(r, cx);
            let at = slider.read(cx).value().start().round() as u16;
            let name = r.name.clone();
            let segs = CHOICES
                .iter()
                .enumerate()
                .map(|(i, (label, _))| {
                    let seg = Segment::new(*label).about(crate::glossary::text(&format!("fault.{label}")));
                    match r.wires.get(i.wrapping_sub(1)) {
                        Some(Err(why)) => {
                            let text = crate::glossary::join(seg.tooltip.as_deref().unwrap_or(""), why);
                            Segment { disabled: true, tooltip: Some(text.into()), ..seg }
                        }
                        _ => seg,
                    }
                })
                .collect();
            let wire = {
                let name = name.clone();
                theme::segmented(SharedString::from(format!("fault-wire-{name}")), segs, r.selected(), true, 44.0, cx.listener(move |this, i: &usize, _, cx| this.set_fault(&name, CHOICES[*i].1, cx)))
            };
            let fixed = {
                let name = name.clone();
                Switch::new(SharedString::from(format!("fault-fix-{name}")))
                    .xsmall()
                    .tab_stop(false)
                    .checked(r.fixed().is_some())
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        let n = this.fault_sliders.get(&name).map_or(0, |s| s.read(cx).value().start().round() as u16);
                        this.set_fault(&name, on.then_some(FaultKind::Counts(n)), cx);
                    }))
            };
            let state = match r.fault {
                Some((_, s)) => theme::chip(s.name(), s == FaultState::Active).into_any_element(),
                None => div().into_any_element(),
            };
            let reads = r.reads.map_or(String::new(), |c| reads_text(r.input, c));
            list.push(
                theme::table::row()
                    .h(px(t.row + 8.))
                    .child(theme::table::label_cell(r.name.clone(), COLUMNS[0].1))
                    .child(theme::table::label_cell(input_name(r.input), COLUMNS[1].1))
                    .child(div().w(px(COLUMNS[2].1)).flex_none().font_family(t.mono).text_color(if r.fault.is_some() { t.c.warn } else { t.c.text }).child(reads))
                    .child(div().w(px(COLUMNS[3].1)).flex_none().child(wire))
                    .child(div().w(px(COLUMNS[4].1)).flex_none().child(fixed))
                    .child(
                        h_flex()
                            .w(px(COLUMNS[5].1))
                            .flex_none()
                            .gap_2()
                            .child(div().flex_1().child(Slider::new(&slider)))
                            .child(div().w(px(52.)).flex_none().font_family(t.mono).text_right().text_color(muted).child(at.to_string())),
                    )
                    .child(div().w(px(COLUMNS[6].1)).flex_none().px_1().child(state))
                    .into_any_element(),
            );
        }
        if list.is_empty() {
            list.push(div().py_2().text_color(muted).child("The strategy's ledger names no analogue sensors. Turn on Raw channels to fault an input by its pin.").into_any_element());
        }

        let device_list = devices.into_iter().enumerate().map(|(i, d)| {
            h_flex()
                .id(("fault-device", i))
                .h(px(t.row))
                .text_color(t.c.faint)
                .child(div().w(px(COLUMNS[0].1)).flex_none().child(d.name))
                .child(div().w(px(COLUMNS[1].1 + 40.)).flex_none().font_family(t.mono).child(d.pin))
                .child(div().child(d.why))
                .tooltip(theme::tip(d.why))
        });

        v_flex()
            .id("faults-tab")
            .flex_1()
            .min_h_0()
            .w_full()
            .gap_1()
            .px_2()
            .py_1()
            .overflow_y_scroll()
            .child(bar)
            .child(theme::section_tip("Sensors", "fault-sensors", crate::glossary::text("fault.Sensors")))
            .child(header)
            .children(list)
            .child(theme::section_tip("Devices", "fault-devices", crate::glossary::text("fault.Devices")))
            .children(device_list)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{CHOICES, device_rows, reads_text, sensor_rows, set_commands};
    use eec_emu::defs::Label;
    use eec_emu::faults::{Clear, FaultKind, FaultSet, FaultTarget, Target, TargetMap, parse_spec};
    use eec_emu::ledger::{AnalogIn, InputClass, Pin, WireLevel, Wiring};
    use eec_emu::session::Command;

    fn map() -> TargetMap {
        let lvl = |counts, label| Some(WireLevel { counts, label, src: "test".into() });
        let wiring = Wiring {
            class: InputClass::Thermistor,
            class_label: Label::Fact,
            class_src: "test".into(),
            open: lvl(1023, Label::Fact),
            short_ground: lvl(0, Label::Fact),
            short_vref: lvl(1023, Label::Unknown),
            expect: None,
        };
        let ect = Target { name: "ect".into(), aliases: vec![], pin: Pin::Ad(8), input: AnalogIn::Ad(8), wiring: Some(wiring) };
        let tp = Target { name: "tp".into(), aliases: vec![], pin: Pin::Ad(3), input: AnalogIn::Ad(3), wiring: None };
        TargetMap { targets: vec![ect, tp], ad_channels: 16, ext_channels: 2, others: vec![("isc".into(), Pin::Lso(3)), ("pip".into(), Pin::Hsi(0))] }
    }

    #[test]
    fn a_row_offers_only_the_wire_faults_its_ledger_gives_a_level_for() {
        let rows = sensor_rows(&map(), &[], 0, false, |_| Some(500));
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["ect", "tp"]);
        let ect = &rows[0];
        assert!(ect.wires[0].is_ok() && ect.wires[1].is_ok(), "open and ground have FACT levels");
        assert!(ect.wires[2].is_err(), "an UNKNOWN level is refused");
        assert!(rows[1].wires.iter().all(|w| w.is_err()), "no wiring, no wire faults");
        assert_eq!((ect.selected(), ect.fixed(), ect.faulted), (Some(0), None, false), "mended: OK selected");
    }

    #[test]
    fn raw_channels_add_every_unnamed_input() {
        let rows = sensor_rows(&map(), &[], 0, true, |_| None);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names.len(), 2 + 14 + 2, "16 A/D less the 2 named, and 2 converter channels");
        assert!(!names.contains(&"ad:8") && names.contains(&"ad:0") && names.contains(&"ext:1"));
    }

    #[test]
    fn the_row_shows_the_fault_that_sets_the_input() {
        let m = map();
        let mut set = FaultSet::default();
        set.add(&m, &parse_spec("ect open").unwrap(), 0, 1000.0).unwrap();
        set.add(&m, &parse_spec("tp counts 600 at 5").unwrap(), 0, 1000.0).unwrap();
        let rows = sensor_rows(&m, set.faults(), 0, false, |_| None);
        assert_eq!((rows[0].selected(), rows[0].faulted), (Some(1), true), "ect: Open selected");
        assert_eq!((rows[1].selected(), rows[1].fixed()), (None, Some(600)), "tp: a pending fixed reading, no wire segment");
        assert_eq!(rows[1].fault.unwrap().1, eec_emu::faults::FaultState::Pending);
    }

    #[test]
    fn a_choice_clears_the_input_then_adds_the_fault() {
        assert_eq!(set_commands("ect", false, None), vec![], "nothing to mend");
        assert_eq!(set_commands("ect", true, None), vec![Command::FaultClear { which: Clear::Target("ect".into()) }]);
        let cmds = set_commands("ad:5", true, Some(FaultKind::Counts(300)));
        assert_eq!(cmds.len(), 2);
        let Command::FaultAdd { spec } = &cmds[1] else { panic!("{cmds:?}") };
        assert_eq!((&spec.target, spec.kind, spec.for_s), (&FaultTarget::Raw(AnalogIn::Ad(5)), FaultKind::Counts(300), None));
        assert_eq!(CHOICES[2].1, Some(FaultKind::ShortGround));
    }

    #[test]
    fn devices_list_pulse_inputs_before_outputs() {
        let d = device_rows(&map());
        assert_eq!(d.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["pip", "isc"]);
        assert!(d[0].why.contains("F3") && d[1].why.contains("FE"));
        assert_eq!(reads_text(AnalogIn::Ad(3), 1023), "1023 · 5.00 V");
        assert_eq!(reads_text(AnalogIn::Ext(1), 4800), "4800");
    }
}
