//! Right column, in three segments: State (outputs, timer, interrupts, HSO, A/D, watchdog), Inputs
//! (A/D sliders, HSI switches, STI) and Codes (Run KOEO / KOER, the MIL and the trouble codes
//! decoded from the STO line). Data comes from `Machine::periph_view` and `Machine::sto_blocks`.

use crate::app::{EecApp, RightPane};
use crate::glossary::{self, Port};
use crate::labels::{INT65_SOURCES, INT_BITS, IOS65_BITS, IOS_BITS};
use crate::machine::{MilLamp, PeriphView};
use crate::panels::toolbar::group;
use crate::controls::{self, Driver, Kind};
use crate::theme::{self, NO_VALUE};
use eec_emu::sto::{PulseClass, StoBlock};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;


/// Width of the peripherals column.
pub const PERIPH_W: f32 = 360.0;
/// Width of a State / Inputs / Codes segment.
pub const PANE_SEG_W: f32 = 64.0;

/// The width inside the peripherals column for content: less its left border, the padding and
/// the scrollbar gutter (pin rows must fit it).
#[cfg(test)]
pub fn periph_content_w(t: &theme::Tokens) -> f32 {
    PERIPH_W - 1.0 - 2.0 * t.pad_pane - theme::SCROLL_GUTTER
}

impl EecApp {
    pub(crate) fn render_periph(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let border = theme::border();
        let t = theme::tok();
        // The segments, remembered for the session; one click reaches each.
        let segments = RightPane::ALL.iter().map(|(label, _)| theme::Segment::new(*label).about(glossary::text(&format!("pane.{label}")))).collect();
        let select = theme::segmented(
            "right-pane",
            segments,
            Some(self.right as usize),
            true,
            PANE_SEG_W,
            cx.listener(|this: &mut EecApp, ix: &usize, window, cx| {
                if let Some(&(_, pane)) = RightPane::ALL.get(*ix) {
                    this.right = pane;
                }
                this.refocus(window, cx);
                cx.notify();
            }),
        );
        let header = theme::header_row().child(theme::probe(div().flex_none().child(select), "right-select"));
        let column = theme::probe(v_flex().w(px(PERIPH_W)).flex_none().h_full().border_l_1().border_color(border).child(header), "periph");
        // Clear of the overlay scrollbar on the right, so no value sits under it.
        let panel = v_flex().id(("periph-panel", self.right as usize)).flex_1().min_h_0().pl(px(t.pad_pane)).pr(px(t.pad_pane + theme::SCROLL_GUTTER)).pb_2().gap_1();
        // Live peripheral state; with no ROM the pane is empty.
        let Some(view) = self.machine.periph_view() else { return column.into_any_element() };
        let body = match self.right {
            RightPane::State => panel.child(self.render_periph_state(&view)),
            RightPane::Inputs => panel.child(self.render_inputs(cx)),
            RightPane::Codes => panel.child(self.render_codes(cx)),
        };
        // A scroll position of its own per segment: each opens where the user left it.
        column.child(body.overflow_y_scrollbar().id(("periph-scroll", self.right as usize))).into_any_element()
    }

    /// The A/D sliders, the HSI switches and STI.
    fn render_inputs(&mut self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = theme::muted();
        let labels = self.labels.clone();
        // A channel the bench or the engine drives is a read-only bar of the live value (the
        // slider's thumb would move by itself); the slider returns when it lets go.
        let ad_rows = (0..16usize).map(|ch| {
            let c = controls::ad(&self.machine, ch);
            let about = glossary::pin(Port::Ad, ch, &labels.ad[ch]);
            let (control, raw, dim) = match c.kind {
                Kind::Meter { value, frac } => {
                    let meter = theme::meter(("ad-driven", ch), frac, c.by.unwrap_or(Driver::Bench), &about);
                    // The tooltip shots rest on channel 8's meter.
                    (if ch == 8 { theme::probe(meter, "@ad-meter-8") } else { meter }.into_any_element(), value, false)
                }
                Kind::Slider { value, enabled } => (Slider::new(&self.ad_sliders[ch]).disabled(!enabled).into_any_element(), value, !enabled),
                _ => (div().into_any_element(), 0.0, true),
            };
            theme::slider_row(format!("{ch:X} {}", &labels.ad[ch]), control, format!("{raw:.0}"), dim, about, glossary::text("inputs.counts"))
                .text_size(px(t.t_note))
                .child(div().id(("ad-volts", ch)).w(px(48.)).flex_none().font_family(t.mono).text_right().text_color(muted).child(format!("{:.3} V", raw * 5.0 / 1023.0)).tooltip(theme::gloss("inputs.counts")))
        });
        let ad = v_flex().gap_1().w_full().child(theme::section_tip("A/D inputs", "ad-section", glossary::text("inputs.A/D inputs"))).children(ad_rows);
        let hsi = self.render_hsi(&labels, cx);
        v_flex().gap_1().w_full().child(ad).child(hsi)
    }

    /// Run KOEO and Run KOER, the MIL, then the trouble codes decoded from the STO line since the
    /// last load, reset or key cycle.
    fn render_codes(&mut self, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let has_rom = self.has_rom();
        let busy = self.routine_running();
        let note = |text: String| div().text_size(px(theme::tok().t_note)).text_color(muted).child(text);
        // Each button runs its built-in routine; the routine's own gate gives the tooltip (no
        // self-test profile, or KOER with a vehicle that is not Engine).
        let run = |id: &'static str, label: &'static str, file: &'static str, this: &EecApp, cx: &mut Context<EecApp>| {
            let gate = builtin_gate(&this.machine, file);
            let about = glossary::with(&format!("codes.{label}"), gate.err().filter(|t| has_rom && !t.is_empty()).unwrap_or(""));
            theme::probe(
                div().id((id, 0usize)).flex_none().tooltip(theme::tip(about)).child(theme::button(
                    Button::new(id)
                        .xsmall()
                        .label(label)
                        .tab_stop(false)
                        .disabled(!has_rom || busy || gate.is_err())
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.run_builtin(file, window, cx);
                            this.refocus(window, cx);
                            cx.notify();
                        })),
                    false,
                )),
                if id == "run-koeo" { "@run-koeo" } else { "@run-koer" },
            )
        };
        let buttons = h_flex().gap_2().pt_2().child(run("run-koeo", "Run KOEO", "koeo.routine", self, cx)).child(run("run-koer", "Run KOER", "koer.routine", self, cx));

        // Gate: CONSUMERS[self_test] "ui Codes": without a self-test profile the section stays,
        // every field shows NO_VALUE and the header carries the tooltip.
        let off = self.machine.gate(crate::gates::Control::Codes).err().filter(|_| has_rom);
        let header = theme::section_tip("Trouble codes", "codes-header", glossary::with("codes.Trouble codes", off.unwrap_or("")));
        let mut panel = v_flex().gap_1().w_full().child(buttons).children(self.render_mil()).child(header).child(self.render_stored(has_rom));
        if off.is_some() {
            return panel.children(CODE_CLASSES.map(|label| {
                h_flex()
                    .gap_2()
                    .child(div().id(ElementId::Name(format!("code-class-off-{label}").into())).w(px(CODE_LABEL_W)).font_weight(FontWeight::SEMIBOLD).child(label).tooltip(theme::tip(glossary::text(&format!("codes.{label}")))))
                    .child(div().id(ElementId::Name(format!("code-kinds-off-{label}").into())).font_family(theme::mono()).child(format!("On demand {NO_VALUE}   Memory {NO_VALUE}")).tooltip(theme::gloss("codes.codes")))
            }));
        }
        let full_at = self.machine.sto_log_full_at();
        let blocks = self.machine.sto_blocks();
        let latest = |class: PulseClass| blocks.iter().rev().find(|b| b.class == class && !b.codes.is_empty());
        let (fast, slow) = (latest(PulseClass::Fast).cloned(), latest(PulseClass::Slow).cloned());
        if fast.is_none() && slow.is_none() {
            panel = panel.child(note("None".into()));
        }
        let text = |c: &str| self.machine.code_text(c);
        for (label, block) in CODE_CLASSES.into_iter().zip([fast, slow]) {
            if let Some(b) = block {
                panel = panel.child(code_row(label, &b, &text));
            }
        }
        if let Some(t) = full_at {
            panel = panel.child(
                div()
                    .id("codes-log-full")
                    .text_size(px(theme::tok().t_note))
                    .text_color(theme::tok().c.warn)
                    .child(format!("Log full at {t:.1} s"))
                    .tooltip(theme::gloss("codes.Log full")),
            );
        }
        panel
    }

    /// The Stored row (EEC-V V4f): the codes the strategy keeps in RAM, through its ledger's code
    /// table, whatever the self-test; disabled with the reason without the OBD capability.
    // Gate: CONSUMERS[obd] "ui stored codes".
    fn render_stored(&self, has_rom: bool) -> Stateful<Div> {
        let gate = self.machine.gate(crate::gates::Control::Obd);
        let codes = gate.ok().and_then(|_| self.machine.stored_codes());
        let text = match &codes {
            Some(c) if c.is_empty() => "None".to_string(),
            Some(c) => c.iter().map(|c| c.code.as_str()).collect::<Vec<_>>().join(" "),
            None => NO_VALUE.to_string(),
        };
        let about = glossary::with("codes.Stored", gate.err().filter(|_| has_rom).unwrap_or(""));
        let list: Vec<String> = codes.iter().flatten().map(|c| c.code.clone()).collect();
        v_flex()
            .id("codes-stored")
            .when(codes.is_none(), |d| d.opacity(theme::DISABLED_ALPHA))
            .child(h_flex().gap_2().child(div().w(px(CODE_LABEL_W)).flex_none().font_weight(FontWeight::SEMIBOLD).child("Stored")).child(div().flex_1().min_w_0().font_family(theme::mono()).child(text)))
            .child(described(&list, &|c: &str| self.machine.code_text(c)))
            .tooltip(theme::tip(about))
    }

    /// The MIL row: the self-test profile's lamp bit; gated, off and `--` with the reason; for a
    /// self-test profile that names no lamp, off, `--` and disabled, with
    /// [`crate::gates::NO_LAMP`].
    fn render_mil(&self) -> Option<AnyElement> {
        let muted = theme::muted();
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        match self.machine.mil_lamp() {
            MilLamp::Bit(b) => {
                let on = self.machine.lso_lit(self.lamp_since) >> b & 1 == 1;
                Some(
                    div()
                        .id("mil")
                        .py_1()
                        .child(theme::indicator_sized("MIL", on, theme::Role::Warn, theme::MIL_DOT))
                        .tooltip(theme::tip(glossary::with("status.MIL", &glossary::identity(Port::Lso, b as usize))))
                        .into_any_element(),
                )
            }
            // The lamp on another output (a device bit): lit as the module drives it now.
            MilLamp::Pin(_) => {
                let on = self.machine.mil_lit(self.lamp_since).unwrap_or(false);
                Some(
                    div()
                        .id("mil")
                        .py_1()
                        .child(theme::indicator_sized("MIL", on, theme::Role::Warn, theme::MIL_DOT))
                        .tooltip(theme::tip(glossary::with("status.MIL", &self.machine.mil_about().unwrap_or_default())))
                        .into_any_element(),
                )
            }
            // Without a self-test profile the lamp shows NO_VALUE, with the gate's tooltip.
            MilLamp::Gated(tip) => Some(
                h_flex()
                    .id("mil-off")
                    .gap_2()
                    .py_1()
                    .child(theme::indicator_sized("MIL", false, theme::Role::Warn, theme::MIL_DOT))
                    .child(div().font_family(theme::mono()).text_color(muted).child(NO_VALUE))
                    .tooltip(theme::tip(glossary::with("status.MIL", tip)))
                    .into_any_element(),
            ),
            // A self-test profile that names no lamp: drawn disabled.
            MilLamp::NoLamp => Some(
                h_flex()
                    .id("mil-none")
                    .gap_2()
                    .py_1()
                    .opacity(theme::DISABLED_ALPHA)
                    .child(theme::indicator_sized("MIL", false, theme::Role::Warn, theme::MIL_DOT))
                    .child(div().font_family(theme::mono()).text_color(muted).child(NO_VALUE))
                    .tooltip(theme::tip(glossary::with("status.MIL", crate::gates::NO_LAMP)))
                    .into_any_element(),
            ),
        }
    }

    /// Outputs, timer and interrupts, HSO, A/D and watchdog, from a live [`PeriphView`].
    fn render_periph_state(&self, v: &PeriphView) -> Div {
        let muted = theme::muted();
        let labels = self.labels.clone();
        let note = |text: &'static str| div().text_size(px(theme::tok().t_note)).text_color(muted).child(text);
        // One chip per bit, its definition in the tooltip (`prefix.NAME`); `id` keeps the rows apart.
        let bits = |id: &'static str, prefix: &'static str, names: [&'static str; 8], value: u8| {
            h_flex().flex_wrap().gap_1().children(
                names.into_iter().enumerate().map(move |(b, n)| theme::chip(n, value >> b & 1 == 1).id((id, b)).tooltip(theme::tip(glossary::text(&format!("{prefix}.{n}"))))),
            )
        };

        let mil = self.machine.mil_bit();
        // The lamps light for a bit high at any time since the last draw; the LSO (02) readout
        // above them is the latch, so a bit the strategy pulses (ISC, DOL) can be lit and clear
        // there. Each lamp's tooltip says so.
        let lit = self.machine.lso_lit(self.lamp_since);
        let lso_lamps = h_flex().flex_wrap().gap_x_3().gap_y_1().children(labels.lso.iter().enumerate().map(|(b, n)| {
            let about = glossary::join(&glossary::pin(Port::Lso, b, n), glossary::text("state.lso lamp"));
            theme::indicator(format!("{b} {n}"), lit >> b & 1 == 1, lso_role(b as u8, mil)).id(("lso-bit", b)).tooltip(theme::tip(about))
        }));
        let bidi_lamps = h_flex().flex_wrap().gap_x_3().gap_y_1().children(
            labels.bidi.iter().enumerate().map(|(b, n)| {
                let lamp = theme::indicator(format!("{b} {n}"), v.bidi_out >> b & 1 == 1, theme::Role::Ok).id(("bidi-bit", b)).tooltip(theme::tip(glossary::pin(Port::Bidi, b, n)));
                // The tooltip shots rest on BIDI bit 3.
                if b == 3 { theme::probe(lamp, "@bidi-3") } else { lamp }
            }),
        );

        // DUCE channels, where the strategy's labels name one (a module without the chip has
        // none): each lit while its duty is above zero, with the duty.
        // Gate: CONSUMERS[labels] "ui Labels".
        let generic = crate::labels::generic();
        let duce = labels.dco.iter().zip(generic.dco.iter()).any(|(n, g)| n != g).then(|| {
            v_flex()
                .gap_1()
                .pt_1()
                .child(theme::probe(theme::kv_tip("state-duce", "DUCE", "", glossary::text("state.DUCE")), "state-duce"))
                .child(h_flex().flex_wrap().gap_x_3().gap_y_1().children(labels.dco.iter().enumerate().map(|(n, name)| {
                    let duty = v.duce[n];
                    let about = glossary::pin(Port::Dco, n, name);
                    theme::indicator(format!("{n} {name} {:.0}%", duty * 100.0), duty > 0.0, theme::Role::Ok).id(("dco-ch", n)).tooltip(theme::tip(about))
                })))
        });
        // An 8065's I/O expander: LSO A-D and LSI A-D, eight lamps each, drawn disabled while
        // memory expansion is off; and the input model, a host setting shown as an indicator.
        let expander = v.expander.as_ref().map(|e| {
            let off = (!e.enabled).then(|| glossary::text("state.Expander off"));
            let row = |dir: &'static str, i: usize, byte: u8| {
                let name = format!("{dir} {}", ["A", "B", "C", "D"][i]);
                let about = glossary::join(glossary::text(&format!("state.{name}")), off.unwrap_or(""));
                let lamps = h_flex().gap_1().children((0..8).rev().map(move |b| theme::lamp_dot(byte >> b & 1 == 1, theme::DOT, theme::Role::Ok, false)));
                h_flex()
                    .gap_2()
                    .when(off.is_some(), |d| d.opacity(theme::DISABLED_ALPHA))
                    .id(SharedString::from(format!("exp-{dir}-{i}")))
                    .child(div().w(px(44.)).text_size(px(theme::tok().t_note)).text_color(muted).child(name))
                    .child(div().w(px(18.)).font_family(theme::mono()).text_size(px(theme::tok().t_note)).child(format!("{byte:02X}")))
                    .child(lamps)
                    .tooltip(theme::tip(about))
            };
            v_flex()
                .gap_1()
                .pt_1()
                .child(theme::probe(theme::kv_tip("state-expander", "Expander", if e.enabled { "On" } else { "Off" }, glossary::text("state.Expander")), "state-expander"))
                .children((0..4).map(|i| row("LSO", i, e.lso[i])))
                .children((0..4).map(|i| row("LSI", i, e.lsi[i])))
                .child(theme::kv_tip("state-lsi-model", "LSI model", e.model.clone(), glossary::text("state.LSI model")))
        });
        let taken: Vec<String> = match &v.irq65 {
            Some(q) => q.taken.iter().enumerate().filter(|(_, n)| **n > 0).map(|(p, n)| format!("{} {}", INT65_SOURCES[p], group(*n))).collect(),
            None => v.interrupts.iter().enumerate().filter(|(_, n)| **n > 0).map(|(b, n)| format!("{} {}", INT_BITS[b], group(*n))).collect(),
        };
        // An 8065: the 40 sources, each with its pending (P) and mask (M) bits and the times it
        // was taken; no in-service level.
        let is65 = v.irq65.is_some();
        let in_service = if is65 {
            theme::kv_tip("state-in-service", "In service", NO_VALUE, glossary::text("state.In service 8065")).opacity(theme::DISABLED_ALPHA)
        } else {
            theme::kv_tip("state-in-service", "In service", v.in_service.to_string(), glossary::text("state.In service"))
        };
        let list65 = v.irq65.as_ref().map(|q| {
            v_flex()
                .pt_1()
                .child(theme::probe(theme::kv_tip("state-int65", "Interrupts", "40 sources", glossary::text("state.Interrupts 8065")), "state-int65"))
                .children((0..INT65_SOURCES.len()).map(|p| {
                    let name = INT65_SOURCES[p];
                    h_flex()
                        .gap_2()
                        .text_size(px(theme::tok().t_note))
                        .child(div().w(px(18.)).font_family(theme::mono()).text_color(muted).child(format!("{p}")))
                        .child(div().w(px(110.)).child(name))
                        .child(theme::chip("P", q.pending >> p & 1 == 1))
                        .child(theme::chip("M", q.mask >> p & 1 == 1))
                        .child(div().text_color(muted).child(group(q.taken[p])))
                        .id(("int65", p))
                        .tooltip(theme::tip(glossary::text(&format!("int65.{name}"))))
                }))
        });
        let kind = if is65 { eec_emu::CpuKind::I8065 } else { eec_emu::CpuKind::I8061 };
        let ios = theme::kv_tip(("sfr-row", 0x0Ausize), "I/O status (0A)", format!("{:02X}", v.io_status), glossary::sfr_for(kind, 0x0A)).pt_1();

        let cam = if v.hso_cam.is_empty() {
            note("Empty").into_any_element()
        } else {
            v_flex()
                .id("hso-cam")
                .font_family(theme::mono())
                .text_size(px(theme::tok().t_note))
                .children(v.hso_cam.iter().enumerate().map(|(i, e)| format!("{i}: time {:04X}  cmd {:02X} ({:08b})", e.time, e.cmd, e.cmd)))
                .when(v.irq65.is_some(), |d| d.child("30: alternate timer (reserved)").child("31: master timer (reserved)"))
                .tooltip(theme::gloss("state.cam"))
                .into_any_element()
        };
        let fired = if v.hso_log_full && v.hso_log_limit > 0 {
            format!("{} (log full)", group(v.hso_fired as u64))
        } else {
            group(v.hso_fired as u64)
        };

        v_flex()
            .gap_1()
            .w_full()
            .child(theme::section_tip("Outputs", "state-outputs", glossary::text("state.Outputs")))
            .child(theme::kv_tip("state-lso", "LSO (02)", format!("{:02X}  {:08b}", v.lso, v.lso), glossary::sfr(0x02)))
            .child(lso_lamps)
            .child(theme::kv_tip("state-bidi", "BIDI (03)", format!("latch {:02X}  pins {:02X}", v.bidi_out, v.bidi), glossary::join(&glossary::sfr(0x03), glossary::text("state.latch"))).pt_1())
            .child(bidi_lamps)
            .children(duce)
            .children(v.irq65.as_ref().map(|q| {
                let (count, armed, entered) = q.hlos;
                let text = match (armed, entered) {
                    (_, true) => "Entered".to_string(),
                    (false, _) => "Not armed".to_string(),
                    (true, false) => format!("{count} cycles left"),
                };
                h_flex()
                    .gap_2()
                    .child(theme::kv_tip("state-hlos", "HLOS", text, glossary::text("state.HLOS")))
                    .child(theme::indicator("Limp home", entered, theme::Role::Error).id("state-hlos-lamp").tooltip(theme::gloss("state.HLOS")))
            }))
            .children(expander)
            .child(theme::section_tip("Timer and interrupts", "state-timer-section", glossary::text("state.Timer and interrupts")))
            .child(
                h_flex()
                    .gap_4()
                    .child(match &v.irq65 {
                        Some(q) => theme::kv_tip("state-timer", "Timer", format!("{:06X}", q.timer), glossary::text("state.Timer 8065")),
                        None => theme::kv_tip("state-timer", "Timer", format!("{:04X}", v.timer), glossary::text("state.Timer")),
                    })
                    .children(v.irq65.as_ref().map(|q| theme::kv_tip("state-alt-timer", "Alt timer", format!("{:04X}", q.alt_timer), glossary::text("state.Alternate timer"))))
                    .child(in_service),
            )
            .when(!is65, |d| {
                d.child(row_label("Mask (08)", 0x08, v.int_mask))
                    .child(bits("int-mask", "int", INT_BITS, v.int_mask))
                    .child(row_label("Pending (09)", 0x09, v.int_pending))
                    .child(bits("int-pending", "int", INT_BITS, v.int_pending))
            })
            .child(ios)
            .child(if is65 { bits("io-status", "ios65", IOS65_BITS, v.io_status) } else { bits("io-status", "ios", IOS_BITS, v.io_status) })
            .children(list65)
            .child(
                h_flex()
                    .gap_4()
                    .child(theme::kv_tip("state-hsi-sample", "HSI sample (0B)", format!("{:02X}", v.hsi_pins), glossary::sfr(0x0B)))
                    .child(theme::kv_tip("state-hsi-mask", "HSI mask (0C)", format!("{:02X}", v.hsi_mask), glossary::sfr(0x0C))),
            )
            .child(theme::kv_tip("state-taken", "Taken", if taken.is_empty() { NO_VALUE.to_string() } else { taken.join(", ") }, glossary::text("state.Taken")))
            .child(theme::section_tip("HSO", "state-hso-section", glossary::text("state.HSO")))
            .child(theme::kv_tip("state-cam", "CAM entries", format!("{} / {}", v.hso_cam.len(), v.hso_cam_depth), glossary::text(if v.irq65.is_some() { "state.CAM entries 8065" } else { "state.CAM entries" })))
            .child(cam)
            .child(theme::kv_tip("state-fired", "Fired", fired, glossary::text("state.Fired")))
            .child(theme::kv_tip("state-overflows", "CAM overflows", group(v.hso_overflows), glossary::text("state.CAM overflows")))
            // Each channel's activity from its edge ring: lit while it switches, with frequency
            // and duty (a level sampled per frame would alias).
            .child(h_flex().flex_wrap().pt_1().children((0..controls::HSO_CHANNELS).filter_map(|ch| {
                let c = controls::hso_channel(&self.machine, ch)?;
                let Kind::Pulse(a) = c.kind else { return None };
                // Gate: CONSUMERS[labels] "ui Labels" (the channel's signal name, generic without one).
                let name = &labels.hso[ch];
                let about = if *name == crate::labels::generic().hso[ch] {
                    format!("{} ({})", glossary::text("state.hso"), glossary::identity(Port::Hso, ch))
                } else {
                    glossary::pin(Port::Hso, ch, name)
                };
                Some(theme::pulse(("hso-ch", ch), name.to_string(), a, None, theme::tok().row, &about))
            })))
            .child(theme::section_tip("A/D and watchdog", "state-ad-section", glossary::text("state.A/D and watchdog")))
            .child(theme::kv_tip("state-last-ad", "Last A/D", ad_text(v, &labels.ad), glossary::text("state.Last A/D")))
            .children(v.irq65.as_ref().map(|q| {
                let (ch, r) = q.timed_ad;
                theme::kv_tip("state-timed-ad", "Timed A/D", format!("{ch:X} {} = {r} ({r:03X})", &labels.ad[ch as usize & 15]), glossary::text("state.Timed A/D"))
            }))
            .child(match &v.irq65 {
                Some(q) => {
                    let state = match (v.watchdog_enabled, q.watchdog_running) {
                        (false, _) => "Disabled".to_string(),
                        (true, false) => "Not started".to_string(),
                        (true, true) => format!("{} / 16", q.watchdog_count),
                    };
                    let state = if q.watchdog_reset { format!("{state}, last reset by it") } else { state };
                    theme::kv_tip("state-watchdog", "Watchdog", state, glossary::text("state.Watchdog 8065"))
                }
                None => theme::kv_tip("state-watchdog", "Watchdog", if v.watchdog_enabled { "Enabled" } else { "Disabled" }.to_string(), glossary::text("state.Watchdog")),
            })
    }
}

/// Whether Run may start the built-in routine `file` (Run KOEO, Run KOER): its gate's tooltip
/// otherwise (empty for a routine that is not there).
pub fn builtin_gate(m: &crate::machine::Machine, file: &str) -> Result<(), &'static str> {
    crate::routines::builtin_file(file).and_then(|(_, text)| eec_emu::routine::parse(text).ok()).map_or(Err(""), |r| m.routine_run_gate(&r))
}

/// Width of the Slow / Fast label of a code row (its second line is indented past it and the gap).
const CODE_LABEL_W: f32 = 48.0;

/// One block of codes, split at the separator (10) into on-demand and continuous-memory codes.
/// The lamp role of LSO bit `b`: WARN for the bit the self-test profile names as the MIL (one
/// look with the MIL lamps of the status bar and Codes), OK for the rest.
pub fn lso_role(b: u8, mil: Option<u8>) -> theme::Role {
    if mil == Some(b) { theme::Role::Warn } else { theme::Role::Ok }
}

/// The code classes, in the order their rows show.
pub const CODE_CLASSES: [&str; 2] = ["Fast", "Slow"];

/// Each code once, with its description where the strategy's `[codes]` gives one, under the row
/// that lists it (owner, 2026-11-28: every code carries its human translation).
fn described(codes: &[String], text: &dyn Fn(&str) -> Option<String>) -> Div {
    let mut seen: Vec<&String> = Vec::new();
    let mut col = v_flex().pl(px(CODE_LABEL_W + 8.0)).text_size(px(theme::tok().t_note));
    for c in codes {
        if seen.contains(&c) {
            continue;
        }
        seen.push(c);
        let mut line = h_flex().gap_2().child(div().w(px(CODE_TEXT_W)).flex_none().font_family(theme::mono()).child(c.clone()));
        if let Some(t) = text(c) {
            line = line.child(div().flex_1().min_w_0().child(t));
        }
        col = col.child(line);
    }
    col
}

/// The width of a code in its description line (P0340, five characters).
const CODE_TEXT_W: f32 = 48.0;

pub(crate) fn code_row(label: &'static str, b: &StoBlock, text: &dyn Fn(&str) -> Option<String>) -> Div {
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
                .child(div().id(ElementId::Name(format!("code-class-{label}").into())).w(px(CODE_LABEL_W)).font_weight(FontWeight::SEMIBOLD).child(label).tooltip(theme::tip(glossary::text(&format!("codes.{label}")))))
                // Memory goes to its own line when both do not fit the column (seven three-digit
                // codes on demand); on one line it reads as one text, the gap three spaces.
                .child(
                    h_flex()
                        .id(ElementId::Name(format!("code-kinds-{label}").into()))
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .font_family(theme::mono())
                        .child(div().child(format!("On demand {}   ", join(&demand))))
                        .child(div().whitespace_nowrap().child(format!("Memory {}", join(&memory))))
                        .tooltip(theme::gloss("codes.codes")),
                ),
        )
        .child(described(&demand.iter().chain(&memory).map(|c| c.to_string()).collect::<Vec<_>>(), text))
        .child(div().id(ElementId::Name(format!("code-sent-{label}").into())).pl(px(CODE_LABEL_W + 8.0)).text_size(px(theme::tok().t_note)).font_family(theme::mono()).child(format!(
            "Sent {:.1}-{:.1} s, {} pulses",
            b.start, b.end, b.pulses
        )).tooltip(theme::gloss("codes.Sent")))
}

/// A register's label and value, the register's definition in the tooltip.
fn row_label(label: &'static str, addr: usize, value: u8) -> Stateful<Div> {
    let row = theme::kv_tip(("sfr-row", addr), label, format!("{value:02X}"), glossary::sfr(addr)).pt_1();
    // The tooltip shots rest on the interrupt mask.
    if addr == 0x08 { theme::probe(row, "@mask-08") } else { row }
}

fn ad_text(v: &PeriphView, names: &crate::labels::Names<16>) -> String {
    format!("{:X} {} = {} ({:03X})", v.ad_channel, &names[v.ad_channel as usize & 15], v.ad_result, v.ad_result)
}

#[cfg(test)]
mod tests {
    use super::{builtin_gate, lso_role, periph_content_w};
    use crate::machine::{Machine, Plant, REQUIRES_ENGINE, Rom};
    use crate::theme::{self, THEMES};
    use std::path::PathBuf;

    /// L5: Run KOEO runs with any vehicle (the bench, or none); Run KOER needs the Engine vehicle;
    /// a strategy with no self-test profile disables both with the profile's tooltip.
    #[test]
    fn koeo_runs_on_any_vehicle_and_koer_needs_the_engine() {
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/GUFB/roms/A9L.bin"));
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(path).expect("the A9L ROM is in the repository")).expect("A9L loads");
        for plant in [Plant::None, Plant::Bench] {
            m.set_inputs(|i| i.plant = plant);
            assert_eq!(builtin_gate(&m, "koeo.routine"), Ok(()), "{plant:?}");
            assert_eq!(builtin_gate(&m, "koer.routine"), Err(REQUIRES_ENGINE), "{plant:?}");
        }
        m.set_inputs(|i| i.plant = Plant::Engine);
        assert_eq!(builtin_gate(&m, "koeo.routine"), Ok(()));
        assert_eq!(builtin_gate(&m, "koer.routine"), Ok(()));
        assert_eq!(builtin_gate(&m, "missing.routine"), Err(""));
        let mut other = Machine::default();
        other.load(crate::machine::tests::spin_rom()).expect("a synthetic image loads");
        assert_eq!(builtin_gate(&other, "koeo.routine"), Err("Unknown strategy"));
    }

    /// The MIL's LSO bit lights in WARN, as the MIL lamps do; the other bits in OK.
    #[test]
    fn the_mil_bit_lights_as_the_mil() {
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/GUFB/roms/A9L.bin"));
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(path).expect("the A9L ROM is in the repository")).expect("A9L loads");
        let mil = m.mil_bit();
        assert_eq!(mil, Some(5));
        assert_eq!(lso_role(5, mil), theme::Role::Warn);
        assert!((0..8).filter(|&b| b != 5).all(|b| lso_role(b, mil) == theme::Role::Ok));
        assert!((0..8).all(|b| lso_role(b, None) == theme::Role::Ok));
    }

    /// The CHECK ENGINE lamp's three arms: A9L's lamp is its LSO bit; ANY1 has a self-test but
    /// names no lamp output, so its lamp is drawn disabled with NO_LAMP; an image with no strategy
    /// is gated off with the gate's reason. The status bar, the Codes MIL row and the dashboard
    /// all pick their arm here.
    #[test]
    fn a_self_test_without_a_lamp_shows_it_disabled() {
        use crate::machine::MilLamp;
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/");
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(PathBuf::from(format!("{root}GUFB/roms/A9L.bin"))).expect("A9L")).expect("A9L loads");
        assert_eq!(m.mil_lamp(), MilLamp::Bit(5));
        let any1 = PathBuf::from(format!("{root}58665f2f/roms/ANY1.bin"));
        m.load(Rom::from_path(any1).expect("ANY1")).expect("ANY1 loads");
        assert_eq!(m.gate(crate::gates::Control::Codes), Ok(()));
        assert_eq!(m.mil_lamp(), MilLamp::NoLamp);
        assert_eq!(crate::gates::NO_LAMP, "No lamp output for this strategy");
        // Its Routines: KOEO runs; KOER drives the engine ANY1 declares (EDIS E4 S8), so it waits
        // only for the Engine vehicle.
        assert_eq!(builtin_gate(&m, "koeo.routine"), Ok(()));
        assert_eq!(builtin_gate(&m, "koer.routine"), Err(crate::machine::REQUIRES_ENGINE));
        let mut other = Machine::default();
        other.load(crate::machine::tests::spin_rom()).expect("a synthetic image loads");
        assert_eq!(other.mil_lamp(), MilLamp::Gated("Unknown strategy"));
    }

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
