//! Harness input controls: HSI pin switches, STI ground, the PIP generator and the plant.
//! The state lives in [`crate::machine::Inputs`]; every control goes through
//! [`EecApp::set_inputs`], which pushes the change into the CPU at once (paused or running).
//! STI and the plants are allowed by the strategy's profile ([`crate::machine::Machine::gate`]).

use crate::app::EecApp;
use crate::gates::Control;
use crate::labels::Labels;
use crate::machine::Plant;
use crate::controls::{self, Driver, Kind};
use crate::theme;
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn rpm_slider(cx: &mut App) -> Entity<SliderState> {
    cx.new(|_| SliderState::new().max(8000.0).min(0.0).step(50.0).default_value(0.0))
}

impl EecApp {
    /// Whether a running routine grounds and opens STI itself.
    pub(crate) fn routine_drives_sti(&self) -> bool {
        self.routine.as_ref().is_some_and(|r| r.is_running() && r.routine.uses_self_test())
    }

    /// One HSI pin, as [`controls::hsi_pin`] says: a switch while the user owns it; while the
    /// engine, the bench or the PIP generator drives it, its activity (lit while edges arrive,
    /// frequency and duty from the pin's edge ring). A pin switching at crank rate is never drawn
    /// as a switch or as a level.
    fn hsi_row(&self, i: usize, name: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let t = theme::tok();
        const NAME_W: f32 = 42.0;
        let c = controls::hsi_pin(&self.machine, i);
        let control = match c.kind {
            Kind::Pulse(a) => return theme::pulse(("hsi", i), name, a, c.by, NAME_W).w(px(168.)).h(px(t.row_ctrl)).into_any_element(),
            Kind::Lamp { on } => theme::lamp_dot(on, 10.0, theme::Role::Ok).into_any_element(),
            Kind::Switch { on, enabled } => Switch::new(("hsi", i))
                .xsmall()
                .tab_stop(false)
                .checked(on)
                .disabled(!enabled)
                .on_click(cx.listener(move |this, on: &bool, window, cx| {
                    let on = *on;
                    // A click lands only while the pin is still the user's.
                    if controls::hsi_pin(&this.machine, i).kind.user_owned() {
                        this.set_inputs(|inp| inp.pins[i] = on);
                    }
                    this.refocus(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
            _ => div().into_any_element(),
        };
        h_flex()
            .w(px(168.))
            .h(px(t.row_ctrl))
            .gap_1()
            .text_size(px(t.t_note))
            .child(div().w(px(theme::PIN_CONTROL_W)).flex_none().flex().items_center().child(control))
            .child(div().w(px(NAME_W)).flex_none().whitespace_nowrap().child(name))
            .into_any_element()
    }

    pub(crate) fn render_hsi(&mut self, labels: &'static Labels, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let has_rom = self.has_rom();
        let plant = self.machine.plant();
        // Gate: CONSUMERS[self_test] "ui STI switch".
        let sti_gate = self.machine.gate(Control::StiSwitch);
        // Gate: CONSUMERS[bench] "ui Vehicle: Bench", CONSUMERS[engine] "ui Vehicle: Engine".
        let plants = [
            (Plant::None, "Manual", Ok(())),
            (Plant::Bench, "Bench", self.machine.gate(Control::VehicleBench)),
            (Plant::Engine, "Engine", self.machine.gate(Control::VehicleEngine)),
        ];
        let sti = match controls::sti(&self.machine, self.routine_drives_sti()).kind {
            // A routine grounds and opens STI itself: an indicator while it runs.
            Kind::Lamp { on } => theme::driven_lamp("sti", "STI grounded", on, Driver::Routine).into_any_element(),
            Kind::Switch { on, enabled } => Switch::new("sti")
                .xsmall()
                .tab_stop(false)
                .label("STI grounded")
                .checked(on)
                .disabled(!enabled)
                .when_some(sti_gate.err().filter(|_| has_rom), |sw, tip| sw.tooltip(tip))
                .on_click(cx.listener(|this, on: &bool, window, cx| {
                    let on = *on;
                    if this.machine.gate(Control::StiSwitch).is_ok() && !this.routine_drives_sti() {
                        this.set_inputs(|inp| inp.sti_grounded = on);
                    }
                    this.refocus(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
            _ => div().into_any_element(),
        };
        // The PIP generator's rate, or the engine's speed read from the PIP pin while it drives it.
        let pip = controls::pip(&self.machine);
        let pip_row = match pip.kind {
            Kind::Meter { value, frac } => theme::slider_row("PIP", theme::meter("pip-driven", frac, pip.by.unwrap_or(Driver::Engine)).into_any_element(), format!("{value:.0} rpm"), false),
            Kind::Slider { value, enabled } => theme::slider_row("PIP", Slider::new(&self.rpm_slider).disabled(!enabled).into_any_element(), format!("{value:.0} rpm"), !enabled),
            _ => div(),
        };
        let plant_ix = plants.iter().position(|(p, _, _)| *p == plant);
        let segments = plants.iter().map(|(_, label, gate)| theme::Segment::new(*label).gated(if has_rom { *gate } else { Ok(()) })).collect();

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("HSI inputs"))
            .child(h_flex().flex_wrap().children((0..8usize).map(|i| self.hsi_row(i, labels.hsi[i], cx))))
            .child(div().h(px(t.row_ctrl)).flex().items_center().child(sti))
            .child(pip_row.text_size(px(t.t_note)))
            .child(
                h_flex().gap_2().pt_1().child(div().w(px(theme::SLIDER_LABEL_W)).text_color(t.c.muted).child("Vehicle")).child(theme::segmented(
                    "plant",
                    segments,
                    plant_ix,
                    has_rom,
                    64.0,
                    cx.listener(move |this, ix: &usize, window, cx| {
                        if let Some(&(p, _, _)) = plants.get(*ix).filter(|(_, _, gate)| gate.is_ok()) {
                            this.set_inputs(|inp| inp.plant = p);
                            if p == Plant::Engine {
                                this.tab = crate::app::BottomTab::Engine;
                            }
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    }),
                )),
            )
    }
}
