//! Harness input controls: HSI pin switches, STI ground, the PIP generator and the plant.
//! The state lives in [`crate::machine::Inputs`]; every control goes through
//! [`EecApp::set_inputs`], which pushes the change into the CPU at once (paused or running).
//! STI and the plants are allowed by the strategy's profile ([`crate::machine::Machine::gate`]).

use crate::app::EecApp;
use crate::gates::Control;
use crate::labels::Labels;
use crate::machine::Plant;
use crate::theme::{self, Driver};
use eec_emu::periph::STATES_PER_SECOND;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn rpm_slider(cx: &mut App) -> Entity<SliderState> {
    cx.new(|_| SliderState::new().max(8000.0).min(0.0).step(50.0).default_value(0.0))
}

/// Edges within this many machine states make a pin "active"; its rate is measured over them.
const RATE_WINDOW: u64 = STATES_PER_SECOND / 2;

impl EecApp {
    /// One HSI pin: a switch while the user owns it; while the engine, the bench or a generator
    /// drives it, a lamp lit while edges arrive (or at its level, at rest) with the frequency and
    /// duty from the pin's edge ring. A pin switching at crank rate is never drawn as a switch.
    fn hsi_row(&self, i: usize, name: &'static str, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let has_rom = self.has_rom();
        let inputs = self.machine.inputs();
        let owned = self.machine.owned_hsi() >> i & 1 == 1;
        let generated = self.machine.generator_pins() >> i & 1 == 1;
        let sti = self.machine.sti_level_pin() == i as u8 && inputs.sti_grounded;
        let p = self.machine.cpu.as_ref().map(|c| &c.bus.periph);
        let level = p.is_some_and(|p| p.hsi_pins() >> i & 1 == 1);
        let rate = p.and_then(|p| p.hsi_edges[i].rate(p.states, RATE_WINDOW));
        let driver = if owned {
            Some(if self.machine.engine().is_some() { Driver::Engine } else { Driver::Bench })
        } else if generated {
            Some(if i == 0 && inputs.pip_rpm > 0.0 { Driver::Generator } else { Driver::Bench })
        } else {
            None
        };
        let control = match driver {
            Some(by) => theme::driven_lamp(("hsi", i), "", rate.is_some() || level, by).into_any_element(),
            None if sti => theme::lamp("", level, 10.0, theme::tok().c.ok).into_any_element(),
            None => Switch::new(("hsi", i))
                .xsmall()
                .checked(inputs.pins[i])
                .disabled(!has_rom)
                .on_click(cx.listener(move |this, on: &bool, window, cx| {
                    let on = *on;
                    this.set_inputs(|inp| inp.pins[i] = on);
                    this.refocus(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
        };
        let text = match rate {
            Some((f, d)) if driver.is_some() => format!("{:.1} Hz  {:.0} %", f * STATES_PER_SECOND as f64, d * 100.0),
            _ => String::new(),
        };
        h_flex()
            .w(px(168.))
            .h(px(theme::tok().row_ctrl))
            .gap_1()
            .text_size(px(theme::tok().t_note))
            .child(div().w(px(28.)).flex_none().flex().items_center().child(control))
            .child(div().w(px(42.)).flex_none().child(name))
            .child(div().font_family(theme::mono()).text_color(muted).whitespace_nowrap().child(text))
    }

    pub(crate) fn render_hsi(&mut self, labels: &'static Labels, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let has_rom = self.has_rom();
        let inputs = self.machine.inputs().clone();
        // While a routine that grounds STI runs, STI is the routine's.
        let sti_by_routine = self.routine.as_ref().is_some_and(|r| r.is_running() && r.routine.uses_self_test());
        let plant = self.machine.plant();
        let engine_pip = self.machine.owned_hsi() & 1 != 0;
        // Gate: CONSUMERS[self_test] "ui STI switch".
        let sti_gate = self.machine.gate(Control::StiSwitch);
        // Gate: CONSUMERS[bench] "ui Vehicle: Bench", CONSUMERS[engine] "ui Vehicle: Engine".
        let plants = [
            (Plant::None, "Manual", Ok(())),
            (Plant::Bench, "Bench", self.machine.gate(Control::VehicleBench)),
            (Plant::Engine, "Engine", self.machine.gate(Control::VehicleEngine)),
        ];

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("HSI inputs"))
            .child(h_flex().flex_wrap().children((0..8usize).map(|i| self.hsi_row(i, labels.hsi[i], cx))))
            .child(if sti_by_routine {
                // A routine grounds and opens STI itself: an indicator while it runs.
                div().h(px(theme::tok().row_ctrl)).flex().items_center().child(theme::driven_lamp("sti", "STI grounded", inputs.sti_grounded, theme::Driver::Routine)).into_any_element()
            } else {
                Switch::new("sti")
                    .xsmall()
                    .label("STI grounded")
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
                    }))
                    .into_any_element()
            })
            .child(
                h_flex()
                    .gap_2()
                    .w_full()
                    .child(div().w(px(58.)).child("PIP"))
                    .child(div().flex_1().min_w_0().child(Slider::new(&self.rpm_slider).disabled(!has_rom || engine_pip)))
                    .child(div().w(px(56.)).flex_none().font_family(theme::mono()).text_right().text_color(muted).child(format!("{:.0} rpm", inputs.pip_rpm))),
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
