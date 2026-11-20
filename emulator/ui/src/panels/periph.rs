//! Right panel: peripheral state (outputs, timer, interrupts, HSO, A/D, watchdog) and the harness
//! inputs (A/D sliders, HSI controls) and the trouble codes decoded from the STO line. Data comes
//! from `Machine::periph_view` and `Machine::sto_blocks`.

use crate::app::EecApp;
use crate::labels::{INT_BITS, IOS_BITS};
use crate::machine::PeriphView;
use crate::panels::toolbar::group;
use crate::controls::{self, Driver, Kind};
use crate::theme::{self, NO_VALUE};
use eec_emu::sto::{PulseClass, StoBlock};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;


/// Width of the peripherals column.
pub const PERIPH_W: f32 = 360.0;

/// The width inside the peripherals column for content: less its left border, the padding and
/// the scrollbar gutter (pin rows must fit it).
#[cfg(test)]
pub fn periph_content_w(t: &theme::Tokens) -> f32 {
    PERIPH_W - 1.0 - 2.0 * t.pad_pane - theme::SCROLL_GUTTER
}

impl EecApp {
    pub(crate) fn render_periph(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let border = theme::border();
        let muted = theme::muted();
        let labels = self.labels;

        let column = theme::probe(v_flex().w(px(PERIPH_W)).flex_none().h_full().border_l_1().border_color(border).child(theme::header_bar("Peripherals")), "periph");
        // Clear of the overlay scrollbar on the right, so no value sits under it.
        let panel = v_flex().id("periph-panel").flex_1().min_h_0().pl(px(theme::tok().pad_pane)).pr(px(theme::tok().pad_pane + theme::SCROLL_GUTTER)).pb_2().gap_1();
        // Live peripheral state; with no ROM the pane is empty.
        let Some(view) = self.machine.periph_view() else { return column.into_any_element() };
        let state = self.render_periph_state(&view);

        let hsi = self.render_hsi(labels, cx);
        let codes = self.render_codes();

        let t = theme::tok();
        // A channel the bench or the engine drives is a read-only bar of the live value (the
        // slider's thumb would move by itself); the slider returns when it lets go.
        let ad_rows = (0..16usize).map(|ch| {
            let c = controls::ad(&self.machine, ch);
            let (control, raw, dim) = match c.kind {
                Kind::Meter { value, frac } => (theme::meter(("ad-driven", ch), frac, c.by.unwrap_or(Driver::Bench)).into_any_element(), value, false),
                Kind::Slider { value, enabled } => (Slider::new(&self.ad_sliders[ch]).disabled(!enabled).into_any_element(), value, !enabled),
                _ => (div().into_any_element(), 0.0, true),
            };
            theme::slider_row(format!("{ch:X} {}", labels.ad[ch]), control, format!("{raw:.0}"), dim)
                .text_size(px(t.t_note))
                .child(div().w(px(48.)).flex_none().font_family(t.mono).text_right().text_color(muted).child(format!("{:.3} V", raw * 5.0 / 1023.0)))
        });

        let body = panel
            .child(state)
            .child(theme::section("A/D inputs"))
            .children(ad_rows)
            .child(hsi)
            .child(codes)
            .overflow_y_scrollbar();
        column.child(body).into_any_element()
    }

    /// Trouble codes decoded from the STO line since the last load, reset or key cycle.
    fn render_codes(&mut self) -> Div {
        let muted = theme::muted();
        let note = |text: String| div().text_size(px(theme::tok().t_note)).text_color(muted).child(text);
        // Gate: CONSUMERS[self_test] "ui Codes": without a self-test profile the section stays,
        // every field shows NO_VALUE and the header carries the tooltip.
        let off = self.machine.gate(crate::gates::Control::Codes).err().filter(|_| self.has_rom());
        let header = theme::section("Trouble codes").id("codes-header").when_some(off, |h, tip| h.tooltip(move |window, cx| Tooltip::new(tip).build(window, cx)));
        let mut panel = v_flex().gap_1().w_full().child(header);
        if off.is_some() {
            return panel.children(["Slow", "Fast"].map(|label| {
                h_flex()
                    .gap_2()
                    .child(div().w(px(CODE_LABEL_W)).font_weight(FontWeight::SEMIBOLD).child(label))
                    .child(div().font_family(theme::mono()).child(format!("On demand {NO_VALUE}   Memory {NO_VALUE}")))
            }));
        }
        let full_at = self.machine.sto_log_full_at();
        let blocks = self.machine.sto_blocks();
        let latest = |class: PulseClass| blocks.iter().rev().find(|b| b.class == class && !b.codes.is_empty());
        let (fast, slow) = (latest(PulseClass::Fast).cloned(), latest(PulseClass::Slow).cloned());
        if fast.is_none() && slow.is_none() {
            panel = panel.child(note("None".into()));
        }
        for (label, block) in [("Slow", slow), ("Fast", fast)] {
            if let Some(b) = block {
                panel = panel.child(code_row(label, &b));
            }
        }
        if let Some(t) = full_at {
            panel = panel.child(
                div()
                    .text_size(px(theme::tok().t_note))
                    .text_color(theme::tok().c.warn)
                    .child(format!("Log full at {t:.1} s")),
            );
        }
        panel
    }

    /// Outputs, timer and interrupts, HSO, A/D and watchdog, from a live [`PeriphView`].
    fn render_periph_state(&self, v: &PeriphView) -> Div {
        let muted = theme::muted();
        let labels = self.labels;
        let note = |text: &'static str| div().text_size(px(theme::tok().t_note)).text_color(muted).child(text);
        let bits = |names: [&'static str; 8], value: u8| {
            h_flex().flex_wrap().gap_1().children(names.into_iter().enumerate().map(|(b, n)| theme::chip(n, value >> b & 1 == 1)))
        };

        // Outputs
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        let mil = match (self.machine.mil_bit(), self.machine.gate(crate::gates::Control::Codes)) {
            (Some(b), _) => {
                let on = v.lso >> b & 1 == 1;
                let tip: SharedString = format!("LSO {b}").into();
                Some(
                    div()
                        .id("mil")
                        .py_1()
                        .child(theme::indicator_sized("MIL", on, theme::Role::Warn, theme::MIL_DOT))
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        .into_any_element(),
                )
            }
            // Without a self-test profile the lamp shows NO_VALUE, with the gate's tooltip.
            (None, Err(tip)) => Some(
                h_flex()
                    .id("mil-off")
                    .gap_2()
                    .py_1()
                    .child(theme::indicator_sized("MIL", false, theme::Role::Warn, theme::MIL_DOT))
                    .child(div().font_family(theme::mono()).text_color(muted).child(NO_VALUE))
                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                    .into_any_element(),
            ),
            // A self-test profile that names no lamp.
            (None, Ok(())) => None,
        };
        let lso_lamps = h_flex().flex_wrap().gap_x_3().gap_y_1().children(
            labels.lso.iter().enumerate().map(|(b, n)| theme::indicator(format!("{b} {n}"), v.lso >> b & 1 == 1, theme::Role::Ok)),
        );
        let bidi_lamps = h_flex().flex_wrap().gap_x_3().gap_y_1().children(
            labels.bidi.iter().enumerate().map(|(b, n)| theme::indicator(format!("{b} {n}"), v.bidi_out >> b & 1 == 1, theme::Role::Ok)),
        );

        let taken: Vec<String> =
            v.interrupts.iter().enumerate().filter(|(_, n)| **n > 0).map(|(b, n)| format!("{} {}", INT_BITS[b], group(*n))).collect();

        let cam = if v.hso_cam.is_empty() {
            note("Empty").into_any_element()
        } else {
            v_flex()
                .font_family(theme::mono())
                .text_size(px(theme::tok().t_note))
                .children(v.hso_cam.iter().enumerate().map(|(i, e)| format!("{i}: time {:04X}  cmd {:02X} ({:08b})", e.time, e.cmd, e.cmd)))
                .into_any_element()
        };
        let fired = if v.hso_fired >= v.hso_log_limit && v.hso_log_limit > 0 {
            format!("{} (log full)", group(v.hso_fired as u64))
        } else {
            group(v.hso_fired as u64)
        };

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section("Outputs"))
            .child(theme::kv("LSO (02)", format!("{:02X}  {:08b}", v.lso, v.lso)))
            .children(mil)
            .child(lso_lamps)
            .child(theme::kv("BIDI (03)", format!("latch {:02X}  pins {:02X}", v.bidi_out, v.bidi)).pt_1())
            .child(bidi_lamps)
            .child(theme::section("Timer and interrupts"))
            .child(
                h_flex()
                    .gap_4()
                    .child(theme::kv("Timer", format!("{:04X}", v.timer)))
                    .child(theme::kv("In service", v.in_service.to_string())),
            )
            .child(row_label("Mask (08)", v.int_mask))
            .child(bits(INT_BITS, v.int_mask))
            .child(row_label("Pending (09)", v.int_pending))
            .child(bits(INT_BITS, v.int_pending))
            .child(row_label("I/O status (0A)", v.io_status))
            .child(bits(IOS_BITS, v.io_status))
            .child(
                h_flex()
                    .gap_4()
                    .child(theme::kv("HSI sample (0B)", format!("{:02X}", v.hsi_pins)))
                    .child(theme::kv("HSI mask (0C)", format!("{:02X}", v.hsi_mask))),
            )
            .child(theme::kv("Taken", if taken.is_empty() { NO_VALUE.to_string() } else { taken.join(", ") }))
            .child(theme::section("HSO"))
            .child(theme::kv("CAM entries", format!("{} / {}", v.hso_cam.len(), v.hso_cam_depth)))
            .child(cam)
            .child(theme::kv("Fired", fired))
            .child(theme::kv("CAM overflows", group(v.hso_overflows)))
            // Each channel's activity from its edge ring: lit while it switches, with frequency
            // and duty (a level sampled per frame would alias).
            .child(h_flex().flex_wrap().pt_1().children((0..controls::HSO_CHANNELS).filter_map(|ch| {
                let c = controls::hso_channel(&self.machine, ch)?;
                let Kind::Pulse(a) = c.kind else { return None };
                Some(theme::pulse(("hso-ch", ch), format!("HSO{ch}"), a, None, theme::tok().row))
            })))
            .child(theme::section("A/D and watchdog"))
            .child(theme::kv("Last A/D", ad_text(v, labels.ad)))
            .child(theme::kv("Watchdog", if v.watchdog_enabled { "Enabled" } else { "Disabled" }))
    }
}

/// Width of the Slow / Fast label of a code row (its second line is indented past it and the gap).
const CODE_LABEL_W: f32 = 36.0;

/// One block of codes, split at the separator (10) into on-demand and continuous-memory codes.
fn code_row(label: &'static str, b: &StoBlock) -> Div {
    let (mut demand, mut memory) = b.split_at_separator();
    if b.class == PulseClass::Slow {
        // Slow codes are each sent twice.
        demand.dedup();
        memory.dedup();
    }
    let join = |c: &[u16]| if c.is_empty() { NO_VALUE.to_string() } else { c.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ") };
    v_flex()
        .child(
            h_flex()
                .gap_2()
                .child(div().w(px(CODE_LABEL_W)).font_weight(FontWeight::SEMIBOLD).child(label))
                .child(div().font_family(theme::mono()).child(format!("On demand {}   Memory {}", join(&demand), join(&memory)))),
        )
        .child(div().pl(px(CODE_LABEL_W + 8.0)).text_size(px(theme::tok().t_note)).font_family(theme::mono()).child(format!(
            "Sent {:.1}-{:.1} s, {} pulses",
            b.start, b.end, b.pulses
        )))
}

fn row_label(label: &'static str, value: u8) -> Div {
    theme::kv(label, format!("{value:02X}")).pt_1()
}

fn ad_text(v: &PeriphView, names: [&'static str; 16]) -> String {
    format!("{:X} {} = {} ({:03X})", v.ad_channel, names[v.ad_channel as usize & 15], v.ad_result, v.ad_result)
}

#[cfg(test)]
mod tests {
    use super::periph_content_w;
    use crate::theme::{self, THEMES};

    /// A pin row (control, name, frequency and duty slots) fits the peripherals column clear of
    /// the scrollbar, in every theme.
    #[test]
    fn pin_rows_fit_the_column() {
        for t in THEMES {
            let (row, room) = (theme::pin_row_w(t.t_note), periph_content_w(t));
            assert!(row <= room, "pin row {row} px in {room} px ({})", t.mono);
        }
    }
}
