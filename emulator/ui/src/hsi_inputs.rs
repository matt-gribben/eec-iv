//! Harness input controls: HSI pin switches, STI ground, the PIP generator and the A9L bench.
//! The state lives in [`crate::machine::Inputs`]; every control goes through
//! [`EecApp::set_inputs`], which pushes the change into the CPU at once (paused or running).

use crate::app::EecApp;
use crate::labels::Labels;
use crate::machine::{pips_per_rev, Plant};
use crate::theme;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn rpm_slider(cx: &mut App) -> Entity<SliderState> {
    cx.new(|_| SliderState::new().max(8000.0).min(0.0).step(50.0).default_value(0.0))
}

impl EecApp {
    pub(crate) fn render_hsi(&mut self, labels: &'static Labels, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted(cx);
        let has_rom = self.has_rom();
        let inputs = self.machine.inputs().clone();
        let gen_pins = self.machine.generator_pins();
        let live = self.machine.cpu.as_ref().map(|c| c.bus.periph.hsi_pins());
        let plant = self.machine.plant();
        let engine_pip = self.machine.owned_hsi() & 1 != 0;
        let note = |text: String| div().text_size(px(theme::T_NOTE)).text_color(muted).child(text);

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("HSI inputs", cx))
            .child(note("Switch on = pin high. A pin a generator drives shows its live level.".into()))
            .child(h_flex().flex_wrap().gap_2().children(labels.hsi.iter().enumerate().map(|(i, name)| {
                let driven = gen_pins >> i & 1 == 1;
                let sti = i == 3 && inputs.sti_grounded;
                let level = if driven || sti { live.is_some_and(|p| p >> i & 1 == 1) } else { inputs.pins[i] };
                Switch::new(("hsi", i))
                    .xsmall()
                    .label(if driven { format!("{i} {name} ~") } else { format!("{i} {name}") })
                    .checked(level)
                    .disabled(!has_rom || driven || sti)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        let on = *on;
                        this.set_inputs(|inp| inp.pins[i] = on);
                        this.refocus(window, cx);
                        cx.notify();
                    }))
            })))
            .child(
                Switch::new("sti")
                    .small()
                    .label("STI grounded (self-test)")
                    .checked(inputs.sti_grounded)
                    .disabled(!has_rom)
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        let on = *on;
                        this.set_inputs(|inp| inp.sti_grounded = on);
                        this.refocus(window, cx);
                        cx.notify();
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .w_full()
                    .child(div().w(px(58.)).child("PIP RPM"))
                    .child(div().flex_1().child(Slider::new(&self.rpm_slider).disabled(!has_rom || engine_pip)))
                    .child(div().w(px(44.)).font_family(theme::MONO).text_color(muted).child(format!("{:.0}", inputs.pip_rpm))),
            )
            .child(note(if engine_pip {
                "PIP comes from the engine simulator (Engine tab below).".to_string()
            } else {
                format!(
                    "PIP square wave on HSI0, {} pulses per rev (one per cylinder event of the default engine, a V8). Keep it at 0 for KOEO: the self-test aborts once the engine counts as running.",
                    pips_per_rev()
                )
            }))
            .when(labels.a9l_bench, |d| {
                const PLANTS: [(Plant, &str); 3] = [(Plant::None, "None"), (Plant::Bench, "Bench"), (Plant::Engine, "Engine")];
                d.child(
                    h_flex()
                        .gap_2()
                        .pt_1()
                        .child(div().w(px(58.)).child("Vehicle"))
                        .child(
                            ButtonGroup::new("plant")
                                .xsmall()
                                .disabled(!has_rom)
                                .children(PLANTS.iter().enumerate().map(|(i, (p, label))| {
                                    Button::new(("plant", i)).label(*label).tab_stop(false).when(*p == plant, |b| b.primary())
                                }))
                                .on_click(cx.listener(|this, clicked: &Vec<usize>, window, cx| {
                                    if let Some(&(p, _)) = clicked.first().and_then(|&i| PLANTS.get(i)) {
                                        this.set_inputs(|inp| inp.plant = p);
                                        if p == Plant::Engine {
                                            this.tab = crate::app::BottomTab::Engine;
                                        }
                                    }
                                    this.refocus(window, cx);
                                    cx.notify();
                                })),
                        ),
                )
                .child(note(
                    match plant {
                        Plant::None => "Nothing reacts to the outputs; every input is what the controls here say.",
                        Plant::Bench => "Bench: BP pulses on HSI2, OCC (A/D 3) and the fuel-pump monitor follow the outputs, and turning it on sets TP, NDS and EVP in range. Enough for KOEO; without it KOEO reports output-circuit codes.",
                        Plant::Engine => "Engine: the simulated engine (the A9L's 5.0 V8, with the ignition its calibration selects) drives PIP, IDM, VSS, BP and every sensor. Start and drive it from the Engine tab below. With it stopped, KOEO runs as on the bench.",
                    }
                    .into(),
                ))
            })
    }
}
