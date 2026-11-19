//! Engine tab: drive the simulated engine and vehicle (start, stop, throttle, gear, brake, or a
//! dyno with RPM held) and compare it with what the module computes from it (A9L's own RAM,
//! `A9lReadings`).

use crate::app::EecApp;
use crate::machine::Plant;
use crate::theme::{self, MONO};
use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const WARMUP_RATES: [f64; 4] = [1.0, 10.0, 60.0, 300.0];
const GEARS: [&str; 6] = ["N", "1", "2", "3", "4", "5"];

fn f(c: f64) -> f64 {
    c * 1.8 + 32.0
}

impl EecApp {
    pub(crate) fn render_engine(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = theme::muted(cx);
        let note = |text: &'static str| div().text_size(px(theme::T_NOTE)).text_color(muted).child(text);
        let Some(e) = self.machine.engine() else {
            let allowed = self.labels.a9l_bench && self.has_rom();
            return v_flex()
                .p_2()
                .gap_2()
                .child(note(if allowed {
                    "The engine simulator is not the vehicle. Switch to it to start and drive a simulated 5.0 Mustang:"
                } else {
                    "The engine simulator models the A9L (Mustang 5.0) strategy; load an A9L image to use it."
                }))
                .when(allowed, |d| {
                    d.child(h_flex().child(Button::new("use-engine").small().primary().label("Use the engine simulator").tab_stop(false).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.set_inputs(|i| i.plant = Plant::Engine);
                            this.refocus(window, cx);
                            cx.notify();
                        }),
                    )))
                })
                .into_any_element();
        };
        let rom = self.machine.cpu.as_ref().map(A9lReadings::read);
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
        let muted = theme::muted(cx);
        let s = &self.engine_sliders;
        // While a routine drives the engine its sliders follow the routine and can't be moved.
        let scripted = self.routine_running();
        let row = |label: &'static str, slider: &Entity<SliderState>, value: String, enabled: bool| {
            let enabled = enabled && !scripted;
            h_flex()
                .gap_2()
                .h(px(22.))
                .child(div().w(px(64.)).when(!enabled, |d| d.text_color(muted)).child(label))
                .child(div().w(px(180.)).child(Slider::new(slider).disabled(!enabled)))
                .child(div().w(px(80.)).font_family(MONO).text_color(muted).child(value))
        };
        let mode = e.ctl.mode;
        let hold = e.ctl.hold_rpm;
        let mode_text = match mode {
            EngineMode::Off if e.state.stalled => "stalled".to_string(),
            EngineMode::Off => "stopped".to_string(),
            EngineMode::Crank => format!("cranking {:.1} s", e.state.mode_s),
            EngineMode::Run => format!("running {:.0} s", e.state.mode_s),
        };
        let rate_ix = WARMUP_RATES.iter().position(|&r| r == e.ctl.warmup_rate);
        let gear = e.ctl.gear.min(5) as usize;
        let switch = |id: &'static str, label: &'static str, on: bool, f: fn(&mut EngineSim, bool)| {
            Switch::new(id).xsmall().label(label).checked(on).on_click(cx.listener(move |this: &mut EecApp, on: &bool, window, cx| {
                let on = *on;
                if let Some(e) = this.machine.engine_mut() {
                    f(e, on);
                }
                this.refocus(window, cx);
                cx.notify();
            }))
        };
        let hold_switch = switch("hold-rpm", "Hold RPM (dyno)", hold, |e, on| e.ctl.hold_rpm = on);
        let sig_switch = switch("sig-pip", "Signature PIP", e.ctl.signature_pip, |e, on| e.ctl.signature_pip = on);

        v_flex()
            .gap_1()
            .flex_none()
            .w(px(350.))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("engine-start")
                            .small()
                            .primary()
                            .label("Start")
                            .tooltip("Crank; it starts by itself once the module fires injectors and spark")
                            .tab_stop(false)
                            .disabled(mode != EngineMode::Off || !self.has_rom())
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
                            .small()
                            .label("Stop")
                            .tooltip("Switch the engine off; it spins down with the module still powered")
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
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(mode_text)),
            )
            .child(row("Throttle", &s.throttle, format!("{:.0} %", e.ctl.throttle * 100.0), true))
            .child(
                h_flex()
                    .gap_2()
                    .h(px(24.))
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
                    .child(div().font_family(MONO).text_color(muted).child(format!("clutch {:.0} %", e.state.clutch * 100.0))),
            )
            .child(row("Brake", &s.brake, format!("{:.0} %", e.ctl.brake * 100.0), !hold))
            .child(h_flex().gap_3().child(hold_switch).child(sig_switch))
            .child(row("RPM", &s.rpm, format!("{:.0}", e.ctl.rpm), hold))
            .child(row("Rollers", &s.mph, format!("{:.0} mph", e.ctl.mph), hold))
            .child(row("Ambient", &s.ambient, format!("{:.0} °C", e.ctl.ambient_c), true))
            .child(
                h_flex()
                    .gap_2()
                    .h(px(24.))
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
                    .child(Button::new("engine-cold").xsmall().label("Cold").tooltip("Engine at ambient temperature").tab_stop(false).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            if let Some(e) = this.machine.engine_mut() {
                                let a = e.ctl.ambient_c;
                                e.set_temperature(a);
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(Button::new("engine-hot").xsmall().label("Hot").tooltip("Engine at 90 °C").tab_stop(false).on_click(cx.listener(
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
            .child(div().text_size(px(theme::T_NOTE)).text_color(muted).child(if hold {
                "Dyno: RPM and road speed are held at the sliders; the engine ignores idle air and spark."
            } else {
                "Free running: the module's idle air, spark and fuel set the torque; the gear and clutch couple it to a 1,550 kg car."
            }))
    }
}

/// Simulated engine against the module's own readings.
fn render_readouts(e: &EngineSim, rom: Option<&A9lReadings>, muted: Hsla) -> Div {
    let s = &e.state;
    let o = &e.out;
    let opt = |v: Option<String>| v.unwrap_or_else(|| "-".into());
    let r = rom;
    let flags = r.map(|r| {
        let mut v = Vec::new();
        if r.cranking {
            v.push("cranking");
        }
        if r.underspeed {
            v.push("underspeed");
        }
        if r.synced {
            v.push("synced");
        }
        if r.fuel_in_sync {
            v.push("sequential");
        }
        if r.closed_loop {
            v.push("closed loop");
        }
        if v.is_empty() { "-".to_string() } else { v.join(", ") }
    });
    let lam = |l: f64| if l > 0.0 { format!("{l:.3}") } else { "-".into() };
    let rows: Vec<(&str, String, String)> = vec![
        ("RPM", format!("{:.0}", s.rpm), opt(r.map(|r| format!("{:.0}", r.rpm)))),
        ("Road speed", format!("{:.1} mph", s.mph), "-".into()),
        ("Torque", format!("{:.0} N·m", s.torque_nm), "-".into()),
        ("Coolant", format!("{:.1} °F", f(s.ect_c)), opt(r.map(|r| format!("{:.0} °F", r.ect_f)))),
        ("Intake air", format!("{:.1} °F", f(s.act_c)), opt(r.map(|r| format!("{:.0} °F", r.act_f)))),
        (
            "Airflow",
            format!("{:.1} kg/h ({:.0} u)", s.airflow_kgh, s.airflow_kgh / e.cfg.maf_kgh_per_unit),
            opt(r.map(|r| format!("{} u", r.maf))),
        ),
        ("Manifold", format!("{:.0} % of baro", s.map_ratio * 100.0), "-".into()),
        ("Fuel", format!("{:.2} g/s", s.fuel_gps), "-".into()),
        ("λ (banks)", s.lambda.iter().map(|&l| lam(l)).collect::<Vec<_>>().join(" / "), opt(r.map(|r| format!("{:.3} wanted", r.lambse1)))),
        ("EGO sensors", format!("{} V", s.ego_v.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" / ")), "-".into()),
        ("Spark advance", opt(o.spark_adv.map(|a| format!("{a:.1}° (fired)"))), opt(r.map(|r| format!("{:.1}°", r.spark_adv)))),
        ("Injector PW", format!("{:.2} ms (cyl 1)", o.inj_pw_ms[0]), opt(r.map(|r| format!("{:.2} ms", r.pw_ms)))),
        ("Idle air duty", format!("{:.0} %", o.isc_duty * 100.0), "-".into()),
        ("EGR duty", format!("{:.0} %", o.evr_duty * 100.0), "-".into()),
        ("Battery", format!("{:.2} V", s.vbat), opt(r.map(|r| format!("{:.2} V", r.vbat)))),
        ("Barometer", "29.9 inHg".into(), opt(r.map(|r| format!("{:.1} inHg", r.bp_inhg)))),
        ("Thermostat", format!("{:.0} % open", s.thermostat * 100.0), "-".into()),
        ("Module flags", "".into(), opt(flags)),
    ];
    let cell = |w: f32, t: String| div().w(px(w)).font_family(MONO).whitespace_nowrap().child(t);
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            h_flex()
                .text_color(muted)
                .child(div().w(px(100.)).child(""))
                .child(cell(190., "simulated engine".into()))
                .child(cell(170., "module (A9L RAM)".into())),
        )
        .children(rows.into_iter().map(|(label, sim, ecu)| {
            h_flex().h(px(17.)).child(div().w(px(100.)).text_color(muted).child(label)).child(cell(190., sim)).child(cell(170., ecu))
        }))
}
