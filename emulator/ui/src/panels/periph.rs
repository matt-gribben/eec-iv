//! Right panel: peripheral state (outputs, timer, interrupts, HSO, A/D, watchdog) and the harness
//! inputs (A/D sliders, HSI placeholders, STO placeholder). Data comes from `Machine::periph_view`.

use crate::app::EecApp;
use crate::labels::{INT_BITS, IOS_BITS};
use crate::machine::PeriphView;
use crate::panels::toolbar::group;
use crate::theme::{self, LAMP_ON, MIL_ON, MONO};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

impl EecApp {
    pub(crate) fn render_periph(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let border = theme::border(cx);
        let muted = theme::muted(cx);
        let labels = self.labels;
        let has_rom = self.has_rom();
        let note = |text: &'static str| div().text_size(px(theme::T_NOTE)).text_color(muted).child(text);

        // Live peripheral state. With no CPU there is nothing to show, so one note stands in for
        // it rather than zeros that look like register values.
        let state = match self.machine.periph_view() {
            Some(v) => self.render_periph_state(&v, cx).into_any_element(),
            None => v_flex()
                .child(theme::section("Peripherals", cx))
                .child(note("No ROM: outputs, timer, interrupts, HSO, A/D and watchdog show once a ROM is loaded."))
                .into_any_element(),
        };

        let hsi = self.render_hsi(labels, cx);

        let ad_rows = (0..16usize).map(|ch| {
            let raw = self.machine.ad_values[ch];
            h_flex()
                .gap_2()
                .h(px(20.))
                .text_size(px(theme::T_NOTE))
                .child(div().w(px(18.)).font_family(MONO).text_color(muted).child(format!("{ch:X}")))
                .child(div().w(px(40.)).child(labels.ad[ch]))
                .child(div().flex_1().child(Slider::new(&self.ad_sliders[ch]).disabled(!has_rom)))
                .child(div().w(px(30.)).font_family(MONO).text_right().child(format!("{raw}")))
                .child(div().w(px(42.)).font_family(MONO).text_right().text_color(muted).child(format!("{:.3}V", raw as f32 * 5.0 / 1023.0)))
        });

        v_flex()
            .id("periph-panel")
            .w(px(360.))
            .flex_none()
            .h_full()
            .px_2()
            .pb_2()
            .gap_1()
            .border_l_1()
            .border_color(border)
            .child(state)
            .child(theme::section("A/D inputs (0-1023)", cx))
            .child(note("Volts assume a 5 V reference: value * 5 / 1023"))
            .children(ad_rows)
            .child(hsi)
            .child(theme::section("STO codes", cx))
            .child(note("Placeholder: decoded trouble codes are not shown yet (the core's STO decoder is not wired in)."))
            .overflow_y_scrollbar()
            .into_any_element()
    }

    /// Outputs, timer and interrupts, HSO, A/D and watchdog, from a live [`PeriphView`].
    fn render_periph_state(&self, v: &PeriphView, cx: &mut Context<Self>) -> Div {
        let border = theme::border(cx);
        let muted = theme::muted(cx);
        let labels = self.labels;
        let note = |text: &'static str| div().text_size(px(theme::T_NOTE)).text_color(muted).child(text);
        let bits = |names: [&'static str; 8], value: u8, cx: &App| {
            h_flex().flex_wrap().gap_1().children(names.into_iter().enumerate().map(|(b, n)| theme::chip(n, value >> b & 1 == 1, cx)))
        };

        // Outputs
        let mil = labels.mil_bit.map(|b| {
            let on = v.lso >> b & 1 == 1;
            h_flex()
                .gap_2()
                .py_1()
                .child(div().size(px(26.)).flex_none().rounded_full().border_2().border_color(border).bg(rgb(if on { MIL_ON } else { theme::LAMP_OFF })))
                .child(
                    v_flex()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("MIL  LSO bit {b} = {}", on as u8)))
                        .child(note("self-test output / check engine (raw bit, polarity unknown)")),
                )
        });
        let lso_lamps = h_flex().flex_wrap().gap_x_3().gap_y_1().children(
            labels.lso.iter().enumerate().map(|(b, n)| theme::lamp(format!("{b} {n}"), v.lso >> b & 1 == 1, 10.0, LAMP_ON, cx)),
        );
        let bidi_lamps = h_flex().flex_wrap().gap_x_3().gap_y_1().children(
            labels.bidi.iter().enumerate().map(|(b, n)| theme::lamp(format!("{b} {n}"), v.bidi_out >> b & 1 == 1, 10.0, LAMP_ON, cx)),
        );

        let taken: Vec<String> =
            v.interrupts.iter().enumerate().filter(|(_, n)| **n > 0).map(|(b, n)| format!("{} {}", INT_BITS[b], group(*n))).collect();

        let cam = if v.hso_cam.is_empty() {
            note("(empty)").into_any_element()
        } else {
            v_flex()
                .font_family(MONO)
                .text_size(px(theme::T_NOTE))
                .children(v.hso_cam.iter().enumerate().map(|(i, e)| format!("{i}: time {:04X}  cmd {:02X} ({:08b})", e.time, e.cmd, e.cmd)))
                .into_any_element()
        };
        let fired = if v.hso_fired >= v.hso_log_limit && v.hso_log_limit > 0 {
            format!("{} (log full, capped at {})", group(v.hso_fired as u64), group(v.hso_log_limit as u64))
        } else {
            group(v.hso_fired as u64)
        };

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("Outputs", cx))
            .child(theme::kv("LSO port (02)", format!("{:02X}  {:08b}  raw", v.lso, v.lso), cx))
            .children(mil)
            .child(lso_lamps)
            .child(theme::kv("BIDI port (03)", format!("latch {:02X}  reads {:02X}  raw", v.bidi_out, v.bidi), cx).pt_1())
            .child(bidi_lamps)
            .child(note("Lamps show the output latch. The core models only b0-1 as pins (b2-7 read as 1)."))
            .child(theme::section("Timer and interrupts", cx))
            .child(
                h_flex()
                    .gap_4()
                    .child(theme::kv("master timer", format!("{:04X}", v.timer), cx))
                    .child(theme::kv("in service", v.in_service.to_string(), cx)),
            )
            .child(row_label("mask (08)", v.int_mask, cx))
            .child(bits(INT_BITS, v.int_mask, cx))
            .child(row_label("pending (09)", v.int_pending, cx))
            .child(bits(INT_BITS, v.int_pending, cx))
            .child(row_label("I/O status (0A)", v.io_status, cx))
            .child(bits(IOS_BITS, v.io_status, cx))
            .child(
                h_flex()
                    .gap_4()
                    .child(theme::kv("HSI pins (0B)", format!("{:02X}", v.hsi_pins), cx))
                    .child(theme::kv("HSI mask (0C)", format!("{:02X}", v.hsi_mask), cx)),
            )
            .child(note_owned(if taken.is_empty() { "interrupts taken: none".into() } else { format!("taken: {}", taken.join(", ")) }, muted))
            .child(theme::section("HSO", cx))
            .child(theme::kv("CAM entries", format!("{} / {}", v.hso_cam.len(), v.hso_cam_depth), cx))
            .child(cam)
            .child(theme::kv("events fired", fired, cx))
            .child(theme::kv("CAM overflows", group(v.hso_overflows), cx))
            .child(theme::section("A/D and watchdog", cx))
            .child(theme::kv("last conversion", ad_text(v, labels.ad), cx))
            .child(theme::kv("watchdog", watchdog_text(v), cx))
            .child(theme::kv("watchdog age", "n/a (no core getter)", cx))
    }
}

fn row_label(label: &'static str, value: u8, cx: &App) -> Div {
    theme::kv(label, format!("{value:02X}"), cx).pt_1()
}

fn note_owned(text: String, muted: Hsla) -> Div {
    div().text_size(px(theme::T_NOTE)).text_color(muted).child(text)
}

fn ad_text(v: &PeriphView, names: [&'static str; 16]) -> String {
    format!("ch {:X} {}  = {} ({:03X})", v.ad_channel, names[v.ad_channel as usize & 15], v.ad_result, v.ad_result)
}

fn watchdog_text(v: &PeriphView) -> String {
    format!("{}  kicks {}", if v.watchdog_enabled { "enabled" } else { "disabled" }, group(v.watchdog_kicks))
}
