//! Toolbar (ROM, run control, speed, Instruments, the ROM chip) and the status bar at the bottom
//! edge.

use crate::app::{EecApp, KeyCycle, OpenInstruments, OpenRom, ResetMachine, RunPause, StepOnce};
use crate::machine::{Command, Plant};
use crate::run_loop::{Speed, emulated_time};
use crate::theme::{self, NO_VALUE, ThemeKind};
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl EecApp {
    pub(crate) fn render_toolbar(&mut self, cx: &mut Context<Self>) -> Div {
        let has_rom = self.has_rom();
        let border = theme::border();
        let muted = theme::muted();
        // The ROM chip: name, size and strategy (when known), the full path in its tooltip.
        let rom = self.machine.rom.as_ref().map(|r| (r.name.clone(), rom_size(r.image.len()), self.machine.ledger.map(|_| self.labels.name)));
        // Gate: CONSUMERS[key_cycle] "ui toolbar Key cycle".
        let key_gate = self.machine.gate(crate::gates::Control::KeyCycle);
        let rom_path: Option<SharedString> =
            self.machine.rom.as_ref().and_then(|r| r.path.as_ref()).map(|p| p.display().to_string().into());
        // gpui-component buttons and checkboxes prevent the root's focus-on-mouse-down, so each
        // control hands focus back itself (otherwise Space / S could land in a go-to box).
        let refocus = |this: &mut EecApp, window: &mut Window, cx: &mut Context<EecApp>| {
            this.refocus(window, cx);
            cx.notify();
        };

        let retro = theme::kind() == ThemeKind::Retro;
        let toolbar = h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .px(px(theme::tok().pad_pane))
            .py(px(theme::tok().header_py))
            .bg(theme::tok().c.surface)
            .border_b_1()
            .border_color(border)
            .child(theme::probe(div().flex_none().child(
                theme::button(Button::new("open")
                    .xsmall()
                    .label("Open ROM")
                    .tooltip_with_action("Open ROM", &OpenRom, Some("EecUi"))
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        refocus(this, window, cx);
                        this.open_rom_dialog(cx);
                    })), false)
            ), "@tb-open"))
            .child(theme::vsep())
            .child(
                theme::main_action(Button::new("run")
                    .xsmall()
                    .w(px(64.))
                    .label(if self.running { "Pause" } else { "Run" })
                    .tooltip_with_action(if self.running { "Pause" } else { "Run" }, &RunPause, Some("EecUi"))
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.toggle_run();
                        refocus(this, window, cx);
                    })), self.machine.enabled(Command::RunPause))
            )
            .child(
                theme::button(Button::new("step")
                    .xsmall()
                    .label("Step")
                    .tooltip_with_action("Step", &StepOnce, Some("EecUi"))
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Step))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_once();
                        refocus(this, window, cx);
                    })), false)
            )
            .child(
                theme::button(Button::new("reset")
                    .xsmall()
                    .label("Reset")
                    .tooltip_with_action("Reset, clears KAM", &ResetMachine, Some("EecUi"))
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Reset))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.reset();
                        refocus(this, window, cx);
                    })), false)
            )
            .child(theme::probe(div().flex_none().child(
                theme::button(Button::new("key-cycle")
                    .xsmall()
                    .label("Key cycle")
                    .map(|b| match key_gate.err().filter(|_| has_rom) {
                        Some(tip) => b.tooltip(tip),
                        None => b.tooltip_with_action("Key cycle, keeps KAM", &KeyCycle, Some("EecUi")),
                    })
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::KeyCycle))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.key_cycle();
                        refocus(this, window, cx);
                    })), false)
            ), "@tb-key-cycle"))
            .child(theme::vsep())
            .child(theme::segmented(
                "speed",
                Speed::ALL.iter().map(|s| theme::Segment::new(s.label())).collect(),
                Speed::ALL.iter().position(|s| *s == self.speed),
                true,
                36.0,
                cx.listener(move |this, ix: &usize, window, cx| {
                    if let Some(&s) = Speed::ALL.get(*ix) {
                        this.speed = s;
                        this.rebase_clock(); // re-anchor the pacer: no catch-up burst
                    }
                    refocus(this, window, cx);
                }),
            ))
            .child(div().flex_1())
            .child(
                Checkbox::new("theme-retro")
                    .xsmall()
                    .tab_stop(false)
                    .label("Retro")
                    .checked(retro)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        let theme = if *on { ThemeKind::Retro } else { ThemeKind::Modern };
                        theme::apply(theme, cx);
                        this.settings.theme = theme;
                        crate::settings::save(&this.settings);
                        refocus(this, window, cx);
                    })),
            )
            .child(theme::vsep())
            .child(
                theme::button(Button::new("instruments")
                    .xsmall()
                    .label("Instruments")
                    .tooltip_with_action("Instruments", &OpenInstruments, Some("EecUi"))
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Instruments))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_instruments(cx);
                        refocus(this, window, cx);
                    })), false)
            )
            .when_some(rom, |d, (name, size, strategy)| {
                d.child(
                    h_flex()
                        .id("rom-name")
                        .gap_3()
                        .text_color(muted)
                        .whitespace_nowrap()
                        .child(name)
                        .child(div().font_family(theme::mono()).child(size))
                        .when_some(strategy, |d, s| d.child(div().font_family(theme::mono()).child(s)))
                        .when_some(rom_path, |d, p| d.tooltip(move |window, cx| Tooltip::new(p.clone()).build(window, cx))),
                )
            });
        theme::probe(toolbar, "toolbar")
    }

    fn render_run_chip(&self) -> Stateful<Div> {
        run_chip_view(self.has_rom(), self.running, self.stop.as_ref(), "run-chip")
    }

    /// The status bar at the bottom edge, one 22 px row of fixed slots: the run chip, Time and
    /// Speed; with the Engine vehicle a strip of RPM, λ, spark, load and the loop; the MIL; the
    /// running routine (a click shows it); then, right aligned, the debugger counters. Counters
    /// that do not fit `window_w` are left out, the least used first.
    pub(crate) fn render_status(&mut self, window_w: f32, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = theme::muted();
        let slot = move |chars: usize| (chars as f32 * t.t_note * MONO_ADVANCE).ceil();
        let item = move |label: &'static str, value: String, chars: usize| {
            h_flex()
                .flex_none()
                .gap_1()
                .when(!label.is_empty(), |d| d.child(div().w(px(label_width(label, t.t_note))).flex_none().text_color(muted).whitespace_nowrap().child(label)))
                .child(div().w(px(slot(chars))).flex_none().text_right().font_family(t.mono).whitespace_nowrap().child(value))
        };
        let width = move |label: &str, chars: usize| status_item_width(label, chars, t.t_note);
        let bar = h_flex()
            .h(px(STATUS_H))
            .flex_none()
            .w_full()
            .overflow_hidden()
            .gap(px(STATUS_GAP))
            .px_2()
            .bg(t.c.surface)
            .border_t_1()
            .border_color(theme::border())
            .text_size(px(t.t_note))
            .child(self.render_run_chip());
        let Some(cpu) = self.machine.cpu.as_ref() else {
            return theme::probe(bar, "status");
        };

        let eff = match self.effective_speed() {
            Some(r) => format!("{r:.2}x"),
            None => NO_VALUE.into(),
        };
        let mut left = RUN_CHIP_W;
        let mut bar = bar
            .child(item("Time", emulated_time(cpu.states), 11))
            .child(
                div()
                    .id("eff")
                    .child(item("Speed", format!("{eff} ({})", self.speed.label()), 13))
                    .tooltip(|window, cx| Tooltip::new("Emulated / wall, 1 s").build(window, cx)),
            );
        left += width("Time", 11) + width("Speed", 13) + 2.0 * STATUS_GAP;

        // The vehicle strip: the engine's RPM and λ, the ECU's target, spark, load and loop.
        if let (Plant::Engine, Some(e)) = (self.machine.plant(), self.machine.engine()) {
            let r = self.machine.readings();
            let lam = e.state.lambda.iter().next().copied().filter(|l| *l > 0.0).map_or(NO_VALUE.to_string(), |l| format!("{l:.2}"));
            let target = r.as_ref().map_or(NO_VALUE.to_string(), |r| format!("{:.2}", r.lambse1));
            let ecu = |f: &dyn Fn(&eec_emu::engine::A9lReadings) -> String| r.as_ref().map_or(NO_VALUE.to_string(), f);
            bar = bar.child(
                h_flex()
                    .id("vehicle-strip")
                    .flex_none()
                    .gap(px(STATUS_GAP))
                    .child(item("", format!("{:.0} rpm", e.state.rpm), 8))
                    .child(item("λ", format!("{lam}/{target}"), 9))
                    .child(item("Spark", ecu(&|r| format!("{:.1}°", r.spark_adv)), 6))
                    .child(item("Load", ecu(&|r| format!("{:.0} %", r.load * 100.0)), 5))
                    .child(item("", ecu(&|r| if r.closed_loop { "CL".into() } else { "OL".into() }), 2)),
            );
            left += STATUS_GAP + vehicle_strip_width(t.t_note);
        }

        // The MIL, where the self-test profile names its bit (gated: off, with the reason).
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        let lso = cpu.bus.periph.lso;
        match (self.machine.mil_bit(), self.machine.gate(crate::gates::Control::Codes)) {
            (Some(b), _) => {
                bar = bar.child(div().id("status-mil").flex_none().child(theme::indicator_sized("MIL", lso >> b & 1 == 1, theme::Role::Warn, theme::MIL_DOT)).tooltip(theme::tip(format!("LSO {b}"))));
                left += STATUS_GAP + MIL_W;
            }
            (None, Err(tip)) => {
                bar = bar.child(div().id("status-mil").flex_none().child(theme::indicator_sized("MIL", false, theme::Role::Warn, theme::MIL_DOT)).tooltip(theme::tip(tip)));
                left += STATUS_GAP + MIL_W;
            }
            (None, Ok(())) => {}
        }

        // The running routine; a click shows its log.
        if let Some(r) = self.routine.as_ref().filter(|r| r.is_running()) {
            let n = r.routine.steps.len();
            bar = bar.child(theme::probe(
                h_flex()
                    .id("status-routine")
                    .w(px(ROUTINE_W))
                    .flex_none()
                    .gap_2()
                    .cursor_pointer()
                    .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(r.routine.name.clone()))
                    .child(div().flex_none().font_family(t.mono).whitespace_nowrap().child(format!("Step {}/{n}", r.next.min(n))))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.select_tab(crate::app::BottomTab::Routines);
                        this.refocus(window, cx);
                        cx.notify();
                    })),
                "status-routine",
            ));
            left += STATUS_GAP + ROUTINE_W;
        }

        // The debugger counters, right aligned, in the order of COUNTERS.
        let interrupts: u64 = cpu.stats.interrupts.iter().sum();
        let values = [
            group(cpu.stats.instructions),
            group(cpu.bus.periph.watchdog_kicks),
            group(cpu.stats.watchdog_resets),
            group(cpu.stats.illegal),
            group(interrupts),
            group(self.machine.breakpoints.len() as u64),
        ];
        let widths = COUNTERS.map(|(label, chars, _)| width(label, chars));
        let avail = window_w - 16.0 - left - STATUS_GAP;
        let shown = fit_counters(avail, &widths, &COUNTERS.map(|c| c.2), STATUS_GAP);
        let counters = h_flex().id("status-counters").flex_none().gap(px(STATUS_GAP)).children(
            COUNTERS.iter().zip(values).zip(shown).filter(|(_, on)| *on).map(|(((label, chars, _), v), _)| item(label, v, *chars)),
        );
        theme::probe(bar.child(div().flex_1()).child(theme::probe(counters, "status-counters")), "status")
    }
}

/// The run chip: `No ROM`, `Running`, `Paused`, or `Stopped` and the reason (ERROR for a
/// breakpoint or an illegal opcode, WARN for a watchdog reset), in a fixed-width slot. The status
/// bar and the Instruments tab bar show it, probed as `probe`.
pub fn run_chip_view(has_rom: bool, running: bool, stop: Option<&crate::machine::StopReason>, probe: &'static str) -> Stateful<Div> {
    let t = theme::tok();
    let (text, role) = crate::app::run_chip(has_rom, running, stop);
    let colour: Hsla = match role {
        Some(theme::Role::Error) => t.c.error.into(),
        Some(theme::Role::Warn) => t.c.warn.into(),
        Some(theme::Role::Ok) => t.c.ok.into(),
        Some(theme::Role::Info) => t.c.info.into(),
        None => t.c.text.into(),
    };
    // "Stopped" in the UI face, the reason (with its hex) in mono.
    let (state, reason) = match text.split_once("  ") {
        Some((s, r)) => (s.to_string(), Some(r.to_string())),
        None => (text, None),
    };
    theme::probe(
        h_flex()
            .id(probe)
            .w(px(RUN_CHIP_W))
            .flex_none()
            .gap_2()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_color(colour)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(state))
            .children(reason.map(|r| div().font_family(t.mono).child(r))),
        probe,
    )
}

/// Height of the status bar, px.
pub const STATUS_H: f32 = 22.0;
/// Space between the status bar's slots, px.
const STATUS_GAP: f32 = 12.0;
/// Width of the MIL indicator in the status bar, px.
const MIL_W: f32 = 36.0;
/// Width of the routine segment (name, then `Step a/b`), px.
const ROUTINE_W: f32 = 200.0;
/// Advance of a UI-face character for a label's fixed width, as a fraction of the font size (a
/// little over the average of either theme's face, so a label always fits its box, and the box
/// is the same in both themes).
const LABEL_ADVANCE: f32 = 0.55;

/// The fixed width of a status label, px.
fn label_width(label: &str, size: f32) -> f32 {
    (label.chars().count() as f32 * size * LABEL_ADVANCE).ceil()
}

/// The debugger counters, in display order: label, value slot in characters, and the order they
/// give way in when the bar is short (lowest first).
pub const COUNTERS: [(&str, usize, u8); 6] = [
    ("Instructions", 13, 5),
    ("WD kicks", 11, 2),
    ("WD resets", 5, 4),
    ("Illegal", 5, 1),
    ("Interrupts", 11, 3),
    ("Breakpoints", 3, 0),
];

/// The estimated width of a status item: its label, a 4 px gap and a mono slot of `chars`.
pub fn status_item_width(label: &str, chars: usize, size: f32) -> f32 {
    let label_w = if label.is_empty() { 0.0 } else { label_width(label, size) + 4.0 };
    label_w + (chars as f32 * size * MONO_ADVANCE).ceil()
}

/// The estimated width of the vehicle strip.
fn vehicle_strip_width(size: f32) -> f32 {
    let items = [("", 8), ("λ", 9), ("Spark", 6), ("Load", 5), ("", 2)];
    items.iter().map(|(l, c)| status_item_width(l, *c, size)).sum::<f32>() + STATUS_GAP * (items.len() - 1) as f32
}

/// Which counters fit in `avail` px, given their `widths` and the order they give way in
/// (`yield_order`, lowest first): drops counters until the rest, with `gap` between them, fit.
pub fn fit_counters<const N: usize>(avail: f32, widths: &[f32; N], yield_order: &[u8; N], gap: f32) -> [bool; N] {
    let mut shown = [true; N];
    let total = |shown: &[bool; N]| {
        let n = shown.iter().filter(|s| **s).count();
        widths.iter().zip(shown).filter(|(_, s)| **s).map(|(w, _)| w).sum::<f32>() + gap * n.saturating_sub(1) as f32
    };
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by_key(|&i| yield_order[i]);
    for i in order {
        if total(&shown) <= avail {
            break;
        }
        shown[i] = false;
    }
    shown
}

/// Width of the run chip: `Stopped` and the longest reason (`Illegal opcode C1 at 2001`).
pub const RUN_CHIP_W: f32 = 232.0;

/// Advance of one fixed-pitch character, as a fraction of the font size (Menlo 0.602, Courier
/// New 0.600).
const MONO_ADVANCE: f32 = 0.61;

/// A ROM size for the chip: "32 KB", or the bytes when it is not a whole KB ("1,000 bytes").
pub fn rom_size(n: usize) -> String {
    if n > 0 && n.is_multiple_of(1024) { format!("{} KB", n / 1024) } else { format!("{} bytes", group(n as u64)) }
}

/// 1234567 -> "1,234,567".
pub fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn digit_grouping() {
        assert_eq!(super::group(0), "0");
        assert_eq!(super::group(999), "999");
        assert_eq!(super::group(1000), "1,000");
        assert_eq!(super::group(1234567), "1,234,567");
    }

    /// Counters give way in their order, lowest first, until the rest fit; all fit when there
    /// is room.
    #[test]
    fn counters_give_way_in_order() {
        use super::{COUNTERS, STATUS_GAP, fit_counters, status_item_width};
        let widths = COUNTERS.map(|(l, c, _)| status_item_width(l, c, 11.0));
        let order = COUNTERS.map(|c| c.2);
        let total = widths.iter().sum::<f32>() + STATUS_GAP * 5.0;
        assert_eq!(fit_counters(total, &widths, &order, STATUS_GAP), [true; 6]);
        // Breakpoints (its count is also in the disassembly header) goes first, then Illegal.
        assert_eq!(fit_counters(total - 1.0, &widths, &order, STATUS_GAP), [true, true, true, true, true, false]);
        let without_two = total - widths[5] - widths[3] - 2.0 * STATUS_GAP;
        assert_eq!(fit_counters(without_two, &widths, &order, STATUS_GAP), [true, true, true, false, true, false]);
        // Instructions stays to the last.
        assert_eq!(fit_counters(widths[0], &widths, &order, STATUS_GAP), [true, false, false, false, false, false]);
        assert_eq!(fit_counters(0.0, &widths, &order, STATUS_GAP), [false; 6]);
    }

    /// The status bar at the main window's default width (1280 px) with the MIL: every counter
    /// but Breakpoints fits.
    #[test]
    fn status_bar_fits_the_default_window() {
        use super::{COUNTERS, MIL_W, RUN_CHIP_W, STATUS_GAP, fit_counters, status_item_width};
        let w = |l: &str, c: usize| status_item_width(l, c, 11.0);
        let left = RUN_CHIP_W + w("Time", 11) + w("Speed", 13) + 2.0 * STATUS_GAP + STATUS_GAP + MIL_W;
        let avail = 1280.0 - 16.0 - left - STATUS_GAP;
        let shown = fit_counters(avail, &COUNTERS.map(|(l, c, _)| w(l, c)), &COUNTERS.map(|c| c.2), STATUS_GAP);
        assert_eq!(shown, [true, true, true, true, true, false]);
    }

    #[test]
    fn rom_sizes() {
        assert_eq!(super::rom_size(0x8000), "32 KB");
        assert_eq!(super::rom_size(0xE000), "56 KB");
        assert_eq!(super::rom_size(1000), "1,000 bytes");
        assert_eq!(super::rom_size(0x8001), "32,769 bytes");
    }
}
