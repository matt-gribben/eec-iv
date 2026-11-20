//! Toolbar (ROM, run control, speed, break-on toggles) and the status line under it.

use crate::app::{EecApp, KeyCycle, OpenInstruments, OpenRom, ResetMachine, RunPause, StepOnce};
use crate::machine::Command;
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
            .child(
                theme::button(Button::new("open")
                    .xsmall()
                    .label("Open ROM")
                    .tooltip_with_action("Open ROM", &OpenRom, Some("EecUi"))
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        refocus(this, window, cx);
                        this.open_rom_dialog(cx);
                    })), false)
            )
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
            .child(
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
            )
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
            .child(theme::vsep())
            .child(div().text_color(muted).child("Break on"))
            .child(
                Checkbox::new("break-bp")
                    .xsmall()
                    .tab_stop(false)
                    .label("Breakpoints")
                    .checked(self.machine.break_on.breakpoints)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.break_on.breakpoints = *on;
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Checkbox::new("break-illegal")
                    .xsmall()
                    .tab_stop(false)
                    .label("Illegal")
                    .checked(self.machine.break_on.illegal)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.break_on.illegal = *on;
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Checkbox::new("break-wd")
                    .xsmall()
                    .tab_stop(false)
                    .label("Watchdog")
                    .checked(self.machine.break_on.watchdog)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.break_on.watchdog = *on;
                        refocus(this, window, cx);
                    })),
            )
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
                        crate::settings::save(&crate::settings::Settings { theme });
                        refocus(this, window, cx);
                    })),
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

    /// The run chip: `No ROM`, `Running`, `Paused`, or `Stopped` and the reason (ERROR for a
    /// breakpoint or an illegal opcode, WARN for a watchdog reset), in a fixed-width slot.
    fn render_run_chip(&self) -> Stateful<Div> {
        let t = theme::tok();
        let (text, role) = crate::app::run_chip(self.has_rom(), self.running, self.stop.as_ref());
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
                .id("run-chip")
                .w(px(RUN_CHIP_W))
                .flex_none()
                .gap_2()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_color(colour)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(state))
                .children(reason.map(|r| div().font_family(t.mono).child(r))),
            "run-chip",
        )
    }

    pub(crate) fn render_status(&mut self, _cx: &mut Context<Self>) -> Div {
        let border = theme::border();
        let muted = theme::muted();
        let t = theme::tok();
        // Each value sits in a fixed-width, right-aligned mono slot of `chars` characters, so the
        // line never shifts as the numbers change.
        let slot = move |chars: usize| px((chars as f32 * t.t_note * MONO_ADVANCE).ceil());
        let item = move |label: &'static str, value: String, chars: usize| {
            h_flex().gap_1().child(div().text_color(muted).child(label)).child(div().w(slot(chars)).flex_none().text_right().font_family(t.mono).whitespace_nowrap().child(value))
        };
        let chip = self.render_run_chip();
        let Some(cpu) = self.machine.cpu.as_ref() else {
            return h_flex()
                .px_2()
                .py_1()
                .bg(t.c.surface)
                .border_b_1()
                .border_color(border)
                .text_size(px(theme::tok().t_note))
                .child(chip);
        };
        let eff = match self.effective_speed() {
            Some(r) => format!("{r:.2}x"),
            None => NO_VALUE.into(),
        };
        let interrupts: u64 = cpu.stats.interrupts.iter().sum();
        let status = h_flex()
            .w_full()
            .flex_wrap()
            .gap_4()
            .px_2()
            .py_1()
            .bg(t.c.surface)
            .border_b_1()
            .border_color(border)
            .text_size(px(theme::tok().t_note))
            .child(chip)
            .child(item("Instructions", group(cpu.stats.instructions), 13))
            .child(item("Time", emulated_time(cpu.states), 11))
            .child(
                div()
                    .id("eff")
                    .child(item("Speed", format!("{eff} ({})", self.speed.label()), 13))
                    .tooltip(|window, cx| Tooltip::new("Emulated / wall, 1 s").build(window, cx)),
            )
            .child(item("WD kicks", group(cpu.bus.periph.watchdog_kicks), 11))
            .child(item("WD resets", group(cpu.stats.watchdog_resets), 5))
            .child(item("Illegal", group(cpu.stats.illegal), 5))
            .child(item("Interrupts", group(interrupts), 11))
            .child(item("Breakpoints", group(self.machine.breakpoints.len() as u64), 3));
        theme::probe(status, "status")
    }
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

    #[test]
    fn rom_sizes() {
        assert_eq!(super::rom_size(0x8000), "32 KB");
        assert_eq!(super::rom_size(0xE000), "56 KB");
        assert_eq!(super::rom_size(1000), "1,000 bytes");
        assert_eq!(super::rom_size(0x8001), "32,769 bytes");
    }
}
