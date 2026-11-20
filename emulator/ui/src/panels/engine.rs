//! Engine tab: drive the simulated engine and vehicle (start, stop, throttle, gear, brake, or a
//! dyno with RPM held) and compare it with what the module computes from it (its own RAM, through
//! the strategy's dashboard profile).

use crate::app::EecApp;
use crate::gates::Control;
use crate::machine::Plant;
use crate::controls::{self, Driver, EngineSlider, Kind};
use crate::theme::{self, NO_VALUE, table};
use eec_emu::engine::{A9lReadings, EngineMode, EngineSim, IgnitionChoice};
use eec_emu::ignition::IgnitionKind;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

fn f(c: f64) -> f64 {
    c * 1.8 + 32.0
}

impl EecApp {
    pub(crate) fn render_engine(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = theme::muted();
        let Some(e) = self.machine.engine() else {
            // Gate: CONSUMERS[engine] "ui Engine tab".
            let gate = if self.has_rom() { self.machine.gate(Control::EngineTab) } else { Err("") };
            return v_flex()
                .p_2()
                .gap_2()
                .child(
                    h_flex().child(theme::probe(div().flex_none().child(
                        theme::main_action(Button::new("use-engine")
                            .xsmall()
                            .label("Use Engine")
                            .tab_stop(false)
                            .when_some(gate.err().filter(|t| !t.is_empty()), |b, tip| b.tooltip(tip))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.set_inputs(|i| i.plant = Plant::Engine);
                                this.refocus(window, cx);
                                cx.notify();
                            })), gate.is_ok())
                    ), "@use-engine")),
                )
                .into_any_element();
        };
        // Gate: CONSUMERS[dashboard] "ui Dashboard" (the module column).
        let rom = self.machine.readings();
        let controls = self.render_engine_controls(e, cx);
        let readouts = render_readouts(e, rom.as_ref(), muted);
        h_flex()
            .id("engine-tab")
            .flex_1()
            .min_h_0()
            .w_full()
            .items_start()
            .gap_4()
            .px_2()
            .py_1()
            .child(controls)
            .child(readouts)
            .overflow_y_scrollbar()
            .into_any_element()
    }

    /// Cranks the engine, running the emulator if it was paused.
    pub(crate) fn start_engine(&mut self) {
        if let Some(e) = self.machine.engine_mut() {
            e.ctl.mode = EngineMode::Crank;
        }
        if !self.running {
            self.start_run();
        }
    }

    /// Whether a running routine drives the engine (its controls are then the routine's).
    pub(crate) fn routine_drives_engine(&self) -> bool {
        self.routine.as_ref().is_some_and(|r| r.is_running() && r.routine.needs_engine())
    }

    /// The engine's controls as [`controls::engine`] draws them: sliders, switches and choices the
    /// user owns; while a routine drives the engine, a read-only meter, lamp or value for each.
    fn render_engine_controls(&self, e: &EngineSim, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = theme::muted();
        let sl = &self.engine_sliders;
        let has_rom = self.has_rom();
        // Gate: CONSUMERS[engine] "ui Start".
        let start_gate = self.machine.gate(Control::Start);
        let scripted = self.routine_drives_engine();
        let slider_entity = |s: EngineSlider| match s {
            EngineSlider::Throttle => &sl.throttle,
            EngineSlider::Brake => &sl.brake,
            EngineSlider::Rpm => &sl.rpm,
            EngineSlider::Rollers => &sl.mph,
            EngineSlider::Ambient => &sl.ambient,
        };
        let row = |s: EngineSlider, label: &'static str, fmt: &dyn Fn(f64) -> String| {
            let c = controls::engine_slider(e, s, scripted);
            match c.kind {
                Kind::Meter { value, frac } => theme::slider_row(label, theme::meter(SharedString::from(format!("driven-{}", s.id())), frac, Driver::Routine).into_any_element(), fmt(value), false),
                Kind::Slider { value, enabled } => theme::slider_row(label, Slider::new(slider_entity(s)).disabled(!enabled).into_any_element(), fmt(value), !enabled),
                _ => div(),
            }
        };
        let mode = e.ctl.mode;
        let mode_text = match mode {
            EngineMode::Off if e.state.stalled => "Stalled".to_string(),
            EngineMode::Off => "Off".to_string(),
            EngineMode::Crank => format!("Cranking {:.1} s", e.state.mode_s),
            EngineMode::Run => format!("Running {:.0} s", e.state.mode_s),
        };
        // A switch the user owns, or (while a routine runs) a lamp of its state.
        let switches: Vec<AnyElement> = controls::engine_switches(e)
            .into_iter()
            .map(|(id, label, on)| match controls::engine_switch(id.clone(), on, scripted).kind {
                Kind::Switch { on, .. } => Switch::new(SharedString::from(id.clone()))
                    .xsmall()
                    .tab_stop(false)
                    .label(label)
                    .checked(on)
                    .on_click(cx.listener(move |this: &mut EecApp, on: &bool, window, cx| {
                        let on = *on;
                        let free = !this.routine_drives_engine();
                        if let Some(e) = this.machine.engine_mut().filter(|_| free) {
                            set_switch(e, &id, on);
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
                _ => theme::driven_lamp(SharedString::from(id), label, on, Driver::Routine).into_any_element(),
            })
            // A fixed cell each, so the switches and the lamps that stand in for them take the
            // same rows (rows below never move when a routine takes the engine).
            .map(|el| div().w(px(SWITCH_CELL_W)).h(px(t.row_ctrl)).flex_none().flex().items_center().overflow_hidden().child(el).into_any_element())
            .collect();
        // A choice the user owns: segments of `w` px; while a routine runs, its value.
        let choice = |id: &'static str, labels: Vec<String>, c: controls::Ctl, w: f32, set: fn(&mut EngineSim, usize), cx: &mut Context<EecApp>| -> AnyElement {
            let n = labels.len();
            match c.kind {
                Kind::Choice { index, enabled } => theme::segmented(
                    id,
                    labels.into_iter().map(theme::Segment::new).collect(),
                    index,
                    enabled,
                    w,
                    cx.listener(move |this: &mut EecApp, ix: &usize, window, cx| {
                        let free = !this.routine_drives_engine();
                        if let Some(e) = this.machine.engine_mut().filter(|_| free) {
                            set(e, *ix);
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    }),
                )
                .into_any_element(),
                Kind::Value { text } => theme::driven_value(SharedString::from(format!("driven-{id}")), text, w * n as f32, Driver::Routine).into_any_element(),
                _ => div().into_any_element(),
            }
        };
        let all = controls::engine(e, scripted);
        let find = |id: &str| all.iter().find(|c| c.id == id).cloned().unwrap_or_else(|| controls::engine_choice(id.to_string(), None, String::new(), false, scripted));
        let gear = choice("gear", controls::GEARS.iter().map(|g| g.to_string()).collect(), find("gear"), 22.0, |e, g| e.ctl.gear = g as u8, cx);
        let ignition = choice("ignition", IgnitionChoice::ALL.iter().map(|&c| controls::ignition_label(c)).collect(), find("ignition"), 52.0, |e, i| e.ctl.ignition = IgnitionChoice::ALL[i], cx);
        let warmup = choice("warmup", controls::WARMUP_RATES.iter().map(|r| format!("{r}x")).collect(), find("warmup"), 40.0, |e, i| e.ctl.warmup_rate = controls::WARMUP_RATES[i], cx);
        let labelled = |label: &'static str, control: AnyElement| h_flex().gap_2().h(px(t.row_ctrl)).child(div().w(px(theme::SLIDER_LABEL_W)).flex_none().text_color(muted).child(label)).child(control);

        let column = v_flex()
            .gap_1()
            .flex_none()
            .w(px(CONTROLS_W))
            .child(
                h_flex()
                    .gap_2()
                    .h(px(t.row_ctrl))
                    .child(
                        theme::main_action(Button::new("engine-start")
                            .xsmall()
                            .label("Start")
                            .when_some(start_gate.err(), |b, tip| b.tooltip(tip))
                            .tab_stop(false)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.start_engine();
                                this.refocus(window, cx);
                                cx.notify();
                            })), mode == EngineMode::Off && has_rom && start_gate.is_ok() && !scripted)
                    )
                    .child(
                        theme::button(Button::new("engine-stop")
                            .xsmall()
                            .label("Stop")
                            .tab_stop(false)
                            .disabled(mode == EngineMode::Off || !has_rom || scripted)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                if let Some(e) = this.machine.engine_mut() {
                                    e.ctl.mode = EngineMode::Off;
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            })), false)
                    )
                    .child(div().font_family(t.mono).child(mode_text)),
            )
            .child(row(EngineSlider::Throttle, "Throttle", &|v| format!("{v:.0} %")))
            .child(labelled("Gear", gear).child(div().font_family(t.mono).text_color(muted).whitespace_nowrap().child(format!("Clutch {:.0} %", e.state.clutch * 100.0))))
            .child(row(EngineSlider::Brake, "Brake", &|v| format!("{v:.0} %")))
            .child(theme::probe(h_flex().w_full().flex_wrap().children(switches), "engine-switches"))
            .child(labelled("Ignition", ignition))
            .child(row(EngineSlider::Rpm, "RPM", &|v| format!("{v:.0}")))
            .child(row(EngineSlider::Rollers, "Rollers", &|v| format!("{v:.0} mph")))
            .child(row(EngineSlider::Ambient, "Ambient", &|v| format!("{:.0} °F", f(v))))
            .child(
                labelled("Warm-up", warmup)
                    .child(theme::button(Button::new("engine-cold").xsmall().label("Cold").tooltip("Ambient").tab_stop(false).disabled(scripted).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            if let Some(e) = this.machine.engine_mut() {
                                let a = e.ctl.ambient_c;
                                e.set_temperature(a);
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        },
                    )), false))
                    .child(theme::button(Button::new("engine-hot").xsmall().label("Hot").tooltip("194 °F").tab_stop(false).disabled(scripted).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            if let Some(e) = this.machine.engine_mut() {
                                e.state.ect_c = 90.0;
                                e.state.act_c = e.ctl.ambient_c + 15.0;
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        },
                    )), false)),
            );
        theme::probe(column, "engine-controls")
    }
}

/// Width of the Engine tab's controls column.
const CONTROLS_W: f32 = 350.0;
/// Width of one engine switch cell: two to a row.
const SWITCH_CELL_W: f32 = CONTROLS_W / 2.0;

/// What flipping the engine switch `id` does.
fn set_switch(e: &mut EngineSim, id: &str, on: bool) {
    match id {
        "hold-rpm" => e.ctl.hold_rpm = on,
        "sig-pip" => e.ctl.signature_pip = on,
        "spark-out-open" => e.ctl.faults.spark_out_open = on,
        _ => {
            if let Some(c) = id.strip_prefix("coil-open-").and_then(|c| c.parse::<u8>().ok()) {
                if on {
                    e.ctl.faults.coil_open |= 1 << c;
                } else {
                    e.ctl.faults.coil_open &= !(1 << c);
                }
            }
        }
    }
}

/// The ignition and why: "EDIS-8 (Hphidres 1, PIPsC 8)" or "TFI (forced)", with the selector and
/// PIPs-per-cycle scalars named as the engine profile names them. A synthetic EDIS-4 or EDIS-6 on
/// a V8 strategy keeps its fuel side, so it checks spark only.
fn ignition_kind(e: &EngineSim) -> String {
    let src = e.ignition_source();
    let kind = e.ignition.kind().name().to_uppercase();
    let ign = &e.cfg.ledger.engine().ignition;
    let why = match (src.from_calibration, src.hphidres, src.pipsc) {
        (true, Some(h), Some(p)) => format!("{} {h}, {} {p}{}", ign.selector.name, ign.pips_per_cycle.name, if src.pipsc_ignored { " ignored" } else { "" }),
        (true, _, _) => "configured".into(),
        (false, _, _) => "forced".into(),
    };
    let spark_only = e.cfg.geometry.cylinders() as usize != e.cfg.io.inj_hso.len();
    format!("{kind} ({why}){}", if spark_only { ", spark only" } else { "" })
}

/// The module's spark output as the ignition reads it: a SAW width for an EDIS (`-` before the
/// first read and after the crank stops), SPOUT for a TFI.
fn spark_output(st: &eec_emu::ignition::IgnitionStatus) -> String {
    let decoded = st.decoded_adv.map_or(NO_VALUE.into(), |a| format!("{a:.2}°"));
    match (st.kind, st.saw_us) {
        (IgnitionKind::Edis(_), Some(w)) => format!("SAW {w:.1} µs = {decoded}"),
        (IgnitionKind::Edis(_), None) => format!("SAW {NO_VALUE} = {decoded}"),
        (IgnitionKind::Tfi, _) => format!("SPOUT = {decoded}"),
    }
}

fn ignition_state(st: &eec_emu::ignition::IgnitionStatus) -> String {
    let mut v = Vec::new();
    if !st.synced {
        v.push("no sync".to_string());
    }
    if st.los {
        v.push(format!("LOS ({} fired)", st.los_fires));
    }
    if st.bad_reads > 0 {
        v.push(format!("{} bad reads", st.bad_reads));
    }
    if st.msd {
        v.push("multi-spark".into());
    }
    if st.misses > 0 {
        v.push(format!("{} misfired (open coil)", st.misses));
    }
    if v.is_empty() { NO_VALUE.to_string() } else { v.join(", ") }
}

/// Simulated engine against the module's own readings.
fn render_readouts(e: &EngineSim, rom: Option<&A9lReadings>, muted: Hsla) -> Div {
    let s = &e.state;
    let ign = e.ignition_status();
    let o = &e.out;
    let opt = |v: Option<String>| v.unwrap_or_else(|| NO_VALUE.into());
    let r = rom;
    let flags = r.map(|r| {
        let mut v = Vec::new();
        if r.cranking {
            v.push("Cranking");
        }
        if r.underspeed {
            v.push("Underspeed");
        }
        if r.synced {
            v.push("Synced");
        }
        if r.fuel_in_sync {
            v.push("Sequential");
        }
        if r.closed_loop {
            v.push("Closed loop");
        }
        if v.is_empty() { NO_VALUE.to_string() } else { v.join(", ") }
    });
    let lam = |l: f64| if l > 0.0 { format!("{l:.3}") } else { NO_VALUE.into() };
    let rows: Vec<(&str, String, String)> = vec![
        ("RPM", format!("{:.0}", s.rpm), opt(r.map(|r| format!("{:.0}", r.rpm)))),
        ("Speed", format!("{:.1} mph", s.mph), NO_VALUE.into()),
        ("Torque", format!("{:.0} N·m", s.torque_nm), NO_VALUE.into()),
        ("ECT", format!("{:.1} °F", f(s.ect_c)), opt(r.map(|r| format!("{:.0} °F", r.ect_f)))),
        ("ACT", format!("{:.1} °F", f(s.act_c)), opt(r.map(|r| format!("{:.0} °F", r.act_f)))),
        ("MAF", format!("{:.1} kg/h ({:.0})", s.airflow_kgh, s.airflow_kgh / e.cfg.maf_kgh_per_unit), opt(r.map(|r| format!("{}", r.maf)))),
        ("MAP", format!("{:.0} % baro", s.map_ratio * 100.0), NO_VALUE.into()),
        ("Fuel", format!("{:.2} g/s", s.fuel_gps), NO_VALUE.into()),
        ("λ L/R", s.lambda.iter().map(|&l| lam(l)).collect::<Vec<_>>().join(" / "), opt(r.map(|r| format!("{:.3} target", r.lambse1)))),
        ("EGO", format!("{} V", s.ego_v.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" / ")), NO_VALUE.into()),
        ("Ignition", ignition_kind(e), NO_VALUE.into()),
        ("Spark", opt(o.spark_adv.map(|a| format!("{a:.1}°"))), opt(r.map(|r| format!("{:.1}°", r.spark_adv)))),
        ("Spark output", spark_output(&ign), NO_VALUE.into()),
        ("Ignition state", ignition_state(&ign), NO_VALUE.into()),
        ("Coil firings", ign.coil_fires.iter().enumerate().map(|(i, n)| format!("{}:{n}", (b'A' + i as u8) as char)).collect::<Vec<_>>().join(" "), NO_VALUE.into()),
        ("Injector PW", format!("{:.2} ms", o.inj_pw_ms.first().copied().unwrap_or(0.0)), opt(r.map(|r| format!("{:.2} ms", r.pw_ms)))),
        ("ISC duty", format!("{:.0} %", o.isc_duty * 100.0), NO_VALUE.into()),
        ("EGR duty", format!("{:.0} %", o.evr_duty * 100.0), NO_VALUE.into()),
        ("Battery", format!("{:.2} V", s.vbat), opt(r.map(|r| format!("{:.2} V", r.vbat)))),
        ("Baro", format!("{:.1} inHg", e.cfg.baro_kpa / 3.386389), opt(r.map(|r| format!("{:.1} inHg", r.bp_inhg)))),
        ("Thermostat", format!("{:.0} % open", s.thermostat * 100.0), NO_VALUE.into()),
        ("Flags", NO_VALUE.into(), opt(flags)),
    ];
    v_flex()
        .flex_1()
        .min_w_0()
        .child(table::row().child(table::header_cell("", 100., false)).child(table::header_cell("Engine", 190., true)).child(table::header_cell("ECU", 170., true)))
        .children(rows.into_iter().map(|(label, sim, ecu)| {
            let none = |v: &str| v == NO_VALUE;
            table::row()
                .child(table::label_cell(label, 100.))
                .child(table::num_cell(sim.clone(), 190.).when(none(&sim), |d| d.text_color(muted)))
                .child(table::num_cell(ecu.clone(), 170.).when(none(&ecu), |d| d.text_color(muted)))
        }))
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::spark_output;
    use eec_emu::ignition::{EdisModel, EdisParams, EdisVariant, Ignition, IgnitionKind, TfiParams};

    /// An EDIS reads "SAW" whether or not it has read one yet (at key-on, while cranking before
    /// the first read, after a stall); a TFI reads "SPOUT".
    #[test]
    fn spark_output_names_the_edis_saw_before_the_first_read() {
        let fresh = Ignition::Edis(Box::new(EdisModel::new(EdisParams::new(EdisVariant::Edis8)))).status();
        assert_eq!(fresh.saw_us, None);
        assert_eq!(spark_output(&fresh), "SAW -- = --");
        let mut read = fresh.clone();
        (read.saw_us, read.decoded_adv) = (Some(1100.0), Some(17.03));
        assert_eq!(spark_output(&read), "SAW 1100.0 µs = 17.03°");
        let tfi = Ignition::new(IgnitionKind::Tfi, TfiParams::default()).status();
        assert_eq!(spark_output(&tfi), "SPOUT = --");
    }
}
