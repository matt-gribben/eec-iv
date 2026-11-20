//! Engine tab: drive the simulated engine and vehicle (start, stop, throttle, gear, brake, or a
//! dyno with RPM held) and compare it with what the module computes from it (its own RAM, through
//! the strategy's dashboard profile).

use crate::app::EecApp;
use crate::gates::Control;
use crate::machine::Plant;
use crate::theme::{self, Driver, NO_VALUE};
use eec_emu::engine::{A9lReadings, EngineMode, EngineSim, IgnitionChoice};
use eec_emu::ignition::IgnitionKind;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// What an engine switch does when the user flips it.
type SetSwitch = Box<dyn Fn(&mut EngineSim, bool)>;

const WARMUP_RATES: [f64; 4] = [1.0, 10.0, 60.0, 300.0];
const GEARS: [&str; 6] = ["N", "1", "2", "3", "4", "5"];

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
                    h_flex().child(
                        Button::new("use-engine")
                            .xsmall()
                            .primary()
                            .label("Use Engine")
                            .tab_stop(false)
                            .disabled(gate.is_err())
                            .when_some(gate.err().filter(|t| !t.is_empty()), |b, tip| b.tooltip(tip))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.set_inputs(|i| i.plant = Plant::Engine);
                                this.refocus(window, cx);
                                cx.notify();
                            })),
                    ),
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

    fn render_engine_controls(&self, e: &EngineSim, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let s = &self.engine_sliders;
        // Gate: CONSUMERS[engine] "ui Start".
        let start_gate = self.machine.gate(Control::Start);
        // While a routine drives the engine its controls are the routine's: each slider is a
        // read-only bar of the value and each switch a lamp, until the routine ends.
        let scripted = self.routine_running();
        let row = |label: &'static str, slider: &Entity<SliderState>, value: String, frac: f64, enabled: bool| {
            h_flex()
                .gap_2()
                .h(px(theme::tok().row_ctrl))
                .child(div().w(px(64.)).when(!enabled || scripted, |d| d.text_color(muted)).child(label))
                .child(div().w(px(180.)).child(if scripted {
                    theme::meter(SharedString::from(format!("driven-{label}")), frac as f32, Driver::Routine).into_any_element()
                } else {
                    Slider::new(slider).disabled(!enabled).into_any_element()
                }))
                .child(div().w(px(80.)).font_family(theme::mono()).text_color(muted).child(value))
        };
        let mode = e.ctl.mode;
        let hold = e.ctl.hold_rpm;
        let mode_text = match mode {
            EngineMode::Off if e.state.stalled => "Stalled".to_string(),
            EngineMode::Off => "Off".to_string(),
            EngineMode::Crank => format!("Cranking {:.1} s", e.state.mode_s),
            EngineMode::Run => format!("Running {:.0} s", e.state.mode_s),
        };
        let rate_ix = WARMUP_RATES.iter().position(|&r| r == e.ctl.warmup_rate);
        let gear = e.ctl.gear.min(5) as usize;
        // A switch the user owns, or (while a routine runs) a lamp of its state.
        let switch = |id: ElementId, label: SharedString, on: bool, f: SetSwitch| {
            if scripted {
                return div().h(px(theme::tok().row_ctrl)).flex().items_center().child(theme::driven_lamp(id, label, on, Driver::Routine)).into_any_element();
            }
            Switch::new(id)
                .xsmall()
                .label(label)
                .checked(on)
                .on_click(cx.listener(move |this: &mut EecApp, on: &bool, window, cx| {
                    let on = *on;
                    if let Some(e) = this.machine.engine_mut() {
                        f(e, on);
                    }
                    this.refocus(window, cx);
                    cx.notify();
                }))
                .into_any_element()
        };
        let hold_switch = switch("hold-rpm".into(), "Dyno".into(), hold, Box::new(|e, on| e.ctl.hold_rpm = on));
        let sig_switch = switch("sig-pip".into(), "Signature PIP".into(), e.ctl.signature_pip, Box::new(|e, on| e.ctl.signature_pip = on));
        let tfi = e.ignition.kind() == IgnitionKind::Tfi;
        let out_name = if tfi { "SPOUT disconnected" } else { "SAW disconnected" };
        let spark_out_switch = switch("spark-out-open".into(), out_name.into(), e.ctl.faults.spark_out_open, Box::new(|e, on| e.ctl.faults.spark_out_open = on));
        let coils = e.ignition_status().coil_fires.len();
        let coil_switches: Vec<AnyElement> = (0..coils as u8)
            .map(|c| {
                let name = format!("Coil {} open", (b'A' + c) as char);
                switch(
                    ("coil-open", c as usize).into(),
                    name.into(),
                    e.ctl.faults.coil_open >> c & 1 == 1,
                    Box::new(move |e, on| {
                        if on {
                            e.ctl.faults.coil_open |= 1 << c;
                        } else {
                            e.ctl.faults.coil_open &= !(1 << c);
                        }
                    }),
                )
            })
            .collect();
        let ign_ix = IgnitionChoice::ALL.iter().position(|&i| i == e.ctl.ignition);

        v_flex()
            .gap_1()
            .flex_none()
            .w(px(350.))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("engine-start")
                            .xsmall()
                            .primary()
                            .label("Start")
                            .when_some(start_gate.err(), |b, tip| b.tooltip(tip))
                            .tab_stop(false)
                            .disabled(mode != EngineMode::Off || !self.has_rom() || start_gate.is_err())
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                if let Some(e) = this.machine.engine_mut() {
                                    e.ctl.mode = EngineMode::Crank;
                                }
                                if !this.running {
                                    this.start_run();
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("engine-stop")
                            .xsmall()
                            .label("Stop")
                            .tab_stop(false)
                            .disabled(mode == EngineMode::Off)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                if let Some(e) = this.machine.engine_mut() {
                                    e.ctl.mode = EngineMode::Off;
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(div().font_family(theme::mono()).child(mode_text)),
            )
            .child(row("Throttle", &s.throttle, format!("{:.0} %", e.ctl.throttle * 100.0), e.ctl.throttle, true))
            .child(
                h_flex()
                    .gap_2()
                    .h(px(theme::tok().row_ctrl))
                    .child(div().w(px(64.)).child("Gear"))
                    .child(
                        ButtonGroup::new("gear")
                            .xsmall()
                            .disabled(hold)
                            .children(GEARS.iter().enumerate().map(|(i, g)| Button::new(("gear", i)).label(*g).tab_stop(false).when(i == gear, |b| b.primary())))
                            .on_click(cx.listener(|this, clicked: &Vec<usize>, window, cx| {
                                if let (Some(e), Some(&g)) = (this.machine.engine_mut(), clicked.first()) {
                                    e.ctl.gear = g as u8;
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(div().font_family(theme::mono()).text_color(muted).child(format!("Clutch {:.0} %", e.state.clutch * 100.0))),
            )
            .child(row("Brake", &s.brake, format!("{:.0} %", e.ctl.brake * 100.0), e.ctl.brake, !hold))
            .child(h_flex().gap_3().child(hold_switch).when(tfi, |d| d.child(sig_switch)))
            .child(
                h_flex()
                    .gap_2()
                    .h(px(theme::tok().row_ctrl))
                    .child(div().w(px(64.)).child("Ignition"))
                    .child(
                        ButtonGroup::new("ignition")
                            .xsmall()
                            .disabled(scripted)
                            .children(IgnitionChoice::ALL.iter().enumerate().map(|(i, c)| {
                                let label = match c {
                                    IgnitionChoice::Auto => "Auto".to_string(),
                                    c => c.name().to_uppercase(),
                                };
                                Button::new(("ignition", i)).label(label).tab_stop(false).when(Some(i) == ign_ix, |b| b.primary())
                            }))
                            .on_click(cx.listener(|this, clicked: &Vec<usize>, window, cx| {
                                if let (Some(e), Some(&c)) = (this.machine.engine_mut(), clicked.first().and_then(|&i| IgnitionChoice::ALL.get(i))) {
                                    e.ctl.ignition = c;
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(h_flex().flex_wrap().gap_3().child(spark_out_switch).children(coil_switches))
            .child(row("RPM", &s.rpm, format!("{:.0} rpm", e.ctl.rpm), (e.ctl.rpm - 300.0) / 6100.0, hold))
            .child(row("Rollers", &s.mph, format!("{:.0} mph", e.ctl.mph), e.ctl.mph / 120.0, hold))
            .child(row("Ambient", &s.ambient, format!("{:.0} °F", f(e.ctl.ambient_c)), (e.ctl.ambient_c + 20.0) / 65.0, true))
            .child(
                h_flex()
                    .gap_2()
                    .h(px(theme::tok().row_ctrl))
                    .child(div().w(px(64.)).child("Warm-up"))
                    .child(
                        ButtonGroup::new("warmup")
                            .xsmall()
                            .children(WARMUP_RATES.iter().enumerate().map(|(i, r)| {
                                Button::new(("warmup", i)).label(format!("{r}x")).tab_stop(false).when(Some(i) == rate_ix, |b| b.primary())
                            }))
                            .on_click(cx.listener(|this, clicked: &Vec<usize>, window, cx| {
                                if let (Some(e), Some(&r)) = (this.machine.engine_mut(), clicked.first().and_then(|&i| WARMUP_RATES.get(i))) {
                                    e.ctl.warmup_rate = r;
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(Button::new("engine-cold").xsmall().label("Cold").tooltip("Ambient").tab_stop(false).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            if let Some(e) = this.machine.engine_mut() {
                                let a = e.ctl.ambient_c;
                                e.set_temperature(a);
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(Button::new("engine-hot").xsmall().label("Hot").tooltip("194 °F").tab_stop(false).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            if let Some(e) = this.machine.engine_mut() {
                                e.state.ect_c = 90.0;
                                e.state.act_c = e.ctl.ambient_c + 15.0;
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        },
                    ))),
            )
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
    let cell = |w: f32, t: String| div().w(px(w)).font_family(theme::mono()).whitespace_nowrap().child(t);
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            h_flex()
                .text_color(muted)
                .child(div().w(px(100.)).child(""))
                .child(cell(190., "Engine".into()))
                .child(cell(170., "ECU".into())),
        )
        .children(rows.into_iter().map(|(label, sim, ecu)| {
            h_flex().h(px(theme::tok().row)).child(div().w(px(100.)).text_color(muted).child(label)).child(cell(190., sim)).child(cell(170., ecu))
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
