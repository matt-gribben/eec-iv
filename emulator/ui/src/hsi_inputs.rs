//! HSI inputs (pins, STI self-test ground, PIP/RPM generator): the whole hook-up point.
//!
//! The controls render disabled with "HSI model pending" and [`HsiInputs::apply`] does nothing.
//! The core's HSI model was still being written when this UI was built; it now exposes
//! `Periph::set_hsi_pins(u8)` (bit n = HSIn, 1 = high; A9L idle 0xFF, STI grounded clears bit 3)
//! and `Periph::set_hsi_square_wave(pin, half_period_states)`. To wire it up: set
//! [`HSI_MODEL_AVAILABLE`] to true and make `apply` call those each tick (pins from `pins` with
//! STI forced low when `sti_grounded`; PIP as a square wave from `pip_rpm`); the panel then
//! enables itself.

use crate::app::EecApp;
use crate::labels::Labels;
use crate::theme;
use eec_emu::Cpu;
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Flip once the core exposes HSI inputs.
pub const HSI_MODEL_AVAILABLE: bool = false;

/// User-requested HSI levels; kept even while the model is pending.
#[derive(Clone, Debug)]
pub struct HsiInputs {
    /// Pin levels, true = high. Default all high: the core's idle state (SFR 0B reads FF), so
    /// wiring `apply` up does not ground STI (self-test) or make HSI edges on the first tick.
    pub pins: [bool; 8],
    pub sti_grounded: bool,
    pub pip_rpm: f32,
}

impl Default for HsiInputs {
    fn default() -> Self {
        HsiInputs { pins: [true; 8], sti_grounded: false, pip_rpm: 0.0 }
    }
}

impl HsiInputs {
    /// Pushes the inputs into the CPU. No-op until the HSI hook-up is done (see the module docs).
    pub fn apply(&self, _cpu: &mut Cpu) {}
}

pub fn rpm_slider(cx: &mut App) -> Entity<SliderState> {
    cx.new(|_| SliderState::new().max(8000.0).min(0.0).step(50.0).default_value(0.0))
}

impl EecApp {
    pub(crate) fn render_hsi(&mut self, labels: &'static Labels, cx: &mut Context<Self>) -> Div {
        let pending = !HSI_MODEL_AVAILABLE;
        let muted = theme::muted(cx);
        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("HSI inputs", cx))
            .when(pending, |d| d.child(div().text_color(rgb(theme::WARN)).text_size(px(11.)).child("HSI model pending: these inputs are not connected to the core yet")))
            .child(h_flex().flex_wrap().gap_2().children(labels.hsi.iter().enumerate().map(|(i, name)| {
                Switch::new(("hsi", i))
                    .xsmall()
                    .label(format!("{i} {name}"))
                    .checked(self.hsi.pins[i])
                    .disabled(pending)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.hsi.pins[i] = *on;
                        this.refocus(window, cx);
                        cx.notify();
                    }))
            })))
            .child(
                Switch::new("sti")
                    .small()
                    .label("STI grounded (self-test)")
                    .checked(self.hsi.sti_grounded)
                    .disabled(pending)
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        this.hsi.sti_grounded = *on;
                        this.refocus(window, cx);
                        cx.notify();
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .w_full()
                    .child(div().w(px(58.)).child("PIP RPM"))
                    .child(div().flex_1().child(Slider::new(&self.rpm_slider).disabled(pending)))
                    .child(div().w(px(44.)).font_family(theme::MONO).text_color(muted).child(format!("{:.0}", self.hsi.pip_rpm))),
            )
    }
}

