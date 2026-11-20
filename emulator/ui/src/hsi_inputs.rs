//! Harness input controls: HSI pin switches, STI ground, the PIP generator and the plant.
//! The state lives in [`crate::machine::Inputs`]; every control goes through
//! [`EecApp::set_inputs`], which pushes the change into the CPU at once (paused or running).
//! STI and the plants are allowed by the strategy's profile ([`crate::machine::Machine::gate`]).

use crate::app::EecApp;
use crate::gates::Control;
use crate::labels::Labels;
use crate::machine::Plant;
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
        // Gate: CONSUMERS[self_test] "ui STI switch".
        let sti_gate = self.machine.gate(Control::StiSwitch);
        let sti_pin = self.machine.sti_level_pin();
        // Gate: CONSUMERS[bench] "ui Vehicle: Bench", CONSUMERS[engine] "ui Vehicle: Engine".
        let plants = [
            (Plant::None, "None", Ok(())),
            (Plant::Bench, "Bench", self.machine.gate(Control::VehicleBench)),
            (Plant::Engine, "Engine", self.machine.gate(Control::VehicleEngine)),
        ];

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("HSI inputs", cx))
            .child(note("Switch on = pin high. A pin a generator drives shows its live level.".into()))
            .child(h_flex().flex_wrap().gap_2().children(labels.hsi.iter().enumerate().map(|(i, name)| {
                let driven = gen_pins >> i & 1 == 1;
                let sti = sti_pin == i as u8 && inputs.sti_grounded;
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
                    .checked(inputs.sti_grounded && sti_gate.is_ok())
                    .disabled(!has_rom || sti_gate.is_err())
                    .when_some(sti_gate.err().filter(|_| has_rom), |sw, tip| sw.tooltip(tip))
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        let on = *on;
                        if this.machine.gate(Control::StiSwitch).is_ok() {
                            this.set_inputs(|inp| inp.sti_grounded = on);
                        }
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
            .child(
                h_flex().gap_2().pt_1().child(div().w(px(58.)).child("Vehicle")).child(
                    ButtonGroup::new("plant")
                        .xsmall()
                        .disabled(!has_rom)
                        .children(plants.iter().enumerate().map(|(i, (p, label, gate))| {
                            Button::new(("plant", i))
                                .label(*label)
                                .tab_stop(false)
                                .disabled(!has_rom || gate.is_err())
                                .when_some(gate.err().filter(|_| has_rom), |b, tip| b.tooltip(tip))
                                .when(*p == plant, |b| b.primary())
                        }))
                        .on_click(cx.listener(move |this, clicked: &Vec<usize>, window, cx| {
                            if let Some(&(p, _, gate)) = clicked.first().and_then(|&i| plants.get(i))
                                && gate.is_ok()
                            {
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
    }
}
