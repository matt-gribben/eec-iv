//! Harness input controls: HSI pin switches and STI ground (the PIP generator and the vehicle are
//! in the Vehicle tab). The state lives in [`crate::machine::Inputs`]; every control goes through
//! [`EecApp::set_inputs`], which pushes the change into the CPU at once (paused or running).
//! STI is allowed by the strategy's profile ([`crate::machine::Machine::gate`]).

use crate::app::EecApp;
use crate::gates::Control;
use crate::glossary::{self, Port};
use crate::labels::Labels;
use crate::controls::{self, Driver, Kind};
use crate::theme;
use gpui_kit::component::slider::SliderState;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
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
    /// frequency and duty from the pin's edge ring); the STI pin a lamp of its level while
    /// grounded (with the routine's mark and tooltip while a routine grounds it). A pin switching
    /// at crank rate is never drawn as a switch or as a level.
    fn hsi_row(&self, i: usize, name: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let h = theme::tok().row_ctrl;
        let c = controls::hsi_pin(&self.machine, i, self.routine_drives_sti());
        let about = glossary::pin(Port::Hsi, i, &name);
        let control = match c.kind {
            Kind::Pulse(a) => {
                let row = theme::pulse(("hsi", i), name.clone(), a, c.by, h, &about);
                // The tooltip shots rest on HSI pin 0 while the engine drives it.
                return if i == 0 { theme::probe(row, "@hsi-0") } else { row }.into_any_element();
            }
            Kind::Lamp { on } => {
                let lamp = theme::lamp_dot(on, theme::DOT, theme::Role::Ok, c.by.is_some()).into_any_element();
                return theme::pin(("hsi", i), lamp, name, h, glossary::join(&about, c.by.map_or("", |by| by.tooltip()))).into_any_element();
            }
            Kind::Switch { on, enabled } => Switch::new(("hsi-switch", i))
                .xsmall()
                .tab_stop(false)
                .checked(on)
                .disabled(!enabled)
                .on_click(cx.listener(move |this, on: &bool, window, cx| {
                    let on = *on;
                    // A click lands only while the pin is still the user's.
                    if controls::hsi_pin(&this.machine, i, this.routine_drives_sti()).kind.user_owned() {
                        this.set_inputs(|inp| inp.pins[i] = on);
                    }
                    this.refocus(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
            _ => div().into_any_element(),
        };
        theme::pin(("hsi", i), control, name, h, about).into_any_element()
    }

    pub(crate) fn render_hsi(&mut self, labels: &Labels, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let has_rom = self.has_rom();
        // Gate: CONSUMERS[self_test] "ui STI switch".
        let sti_gate = self.machine.gate(Control::StiSwitch);
        let sti = match controls::sti(&self.machine, self.routine_drives_sti()).kind {
            // A routine grounds and opens STI itself: an indicator while it runs.
            Kind::Lamp { on } => theme::driven_lamp("sti", "STI grounded", on, Driver::Routine, glossary::text("inputs.STI grounded")).into_any_element(),
            Kind::Switch { on, enabled } => {
                let sw = Switch::new("sti")
                    .xsmall()
                    .tab_stop(false)
                    .label("STI grounded")
                    .checked(on)
                    .disabled(!enabled)
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        let on = *on;
                        if this.machine.gate(Control::StiSwitch).is_ok() && !this.routine_drives_sti() {
                            this.set_inputs(|inp| inp.sti_grounded = on);
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    }))
                    .into_any_element();
                theme::tipped_about("sti-tip", sw, glossary::text("inputs.STI grounded"), sti_gate.err().filter(|_| has_rom))
            }
            _ => div().into_any_element(),
        };
        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section_tip("HSI inputs", "hsi-section", glossary::text("inputs.HSI inputs")))
            .child(h_flex().flex_wrap().children((0..8usize).map(|i| self.hsi_row(i, SharedString::from(labels.hsi.0[i].clone()), cx))))
            // The shots click the switch here.
            .child(div().h(px(t.row_ctrl)).flex().items_center().child(theme::probe(div().flex_none().child(sti), "@sti")))
    }
}
