//! Toolbar (ROM, run control, speed, break-on toggles) and the status line under it.

use crate::app::EecApp;
use crate::run_loop::{Speed, emulated_time};
use crate::theme::{self, MONO};
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl EecApp {
    pub(crate) fn render_toolbar(&mut self, cx: &mut Context<Self>) -> Div {
        let has_rom = self.has_rom();
        let border = theme::border(cx);
        let muted = theme::muted(cx);
        let rom = match &self.machine.rom {
            Some(r) if self.machine.ledger.is_some() => Some(format!("{}  ({} bytes, {})", r.name, r.image.len(), self.labels.name)),
            Some(r) => Some(format!("{}  ({} bytes)", r.name, r.image.len())),
            None => None,
        };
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

        h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .px_2()
            .py(px(6.))
            .border_b_1()
            .border_color(border)
            .child(
                Button::new("open")
                    .small()
                    .label("Open ROM...")
                    .tooltip("Open a ROM image (Cmd-O)")
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        refocus(this, window, cx);
                        this.open_rom_dialog(cx);
                    })),
            )
            .child(
                Button::new("run")
                    .small()
                    .primary()
                    .w(px(64.))
                    .label(if self.running { "Pause" } else { "Run" })
                    .tooltip("Run / Pause  (Space)")
                    .tab_stop(false)
                    .disabled(!has_rom)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.toggle_run();
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Button::new("step")
                    .small()
                    .label("Step")
                    .tooltip("Execute one instruction  (F10 or S)")
                    .tab_stop(false)
                    .disabled(!has_rom)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_once();
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Button::new("reset")
                    .small()
                    .label("Reset")
                    .tooltip("Power-on reset: reload the ROM image, Keep-Alive Memory is lost (Cmd-R)")
                    .tab_stop(false)
                    .disabled(!has_rom)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.reset();
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Button::new("key-cycle")
                    .small()
                    .label("Key cycle")
                    .tooltip(key_gate.err().filter(|_| has_rom).unwrap_or("Key off and on: RAM is lost, Keep-Alive Memory is kept (Cmd-K)"))
                    .tab_stop(false)
                    .disabled(!has_rom || key_gate.is_err())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.key_cycle();
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Button::new("instruments")
                    .small()
                    .label("Instruments")
                    .tooltip("Dashboard, live tables and curves in a separate window (Cmd-I)")
                    .tab_stop(false)
                    .disabled(!has_rom)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_instruments(cx);
                        refocus(this, window, cx);
                    })),
            )
            .child(div().w(px(1.)).h(px(18.)).bg(border))
            .child(
                ButtonGroup::new("speed")
                    .small()
                    .children(Speed::ALL.iter().enumerate().map(|(i, s)| {
                        Button::new(("speed", i)).label(s.label()).tab_stop(false).when(*s == self.speed, |b| b.primary())
                    }))
                    .on_click(cx.listener(move |this, clicked: &Vec<usize>, window, cx| {
                        if let Some(&s) = clicked.first().and_then(|&i| Speed::ALL.get(i)) {
                            this.speed = s;
                            this.rebase_clock(); // re-anchor the pacer: no catch-up burst
                        }
                        refocus(this, window, cx);
                    })),
            )
            .child(div().w(px(1.)).h(px(18.)).bg(border))
            .child(div().text_color(muted).child("Break on"))
            .child(
                Checkbox::new("break-bp")
                    .label("Breakpoints")
                    .checked(self.machine.break_on.breakpoints)
                    .tooltip("Stop when PC reaches a breakpoint")
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.break_on.breakpoints = *on;
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Checkbox::new("break-illegal")
                    .label("Illegal")
                    .checked(self.machine.break_on.illegal)
                    .tooltip("Stop on an opcode the 8061 does not define")
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.break_on.illegal = *on;
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Checkbox::new("break-wd")
                    .label("Watchdog")
                    .checked(self.machine.break_on.watchdog)
                    .tooltip("Stop when the watchdog resets the CPU")
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.break_on.watchdog = *on;
                        refocus(this, window, cx);
                    })),
            )
            .child(
                Switch::new("trace")
                    .small()
                    .label("Trace")
                    .checked(self.machine.trace_on)
                    .tooltip("Record the last 1000 instructions (slows Max)")
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.machine.trace_on = *on;
                        refocus(this, window, cx);
                    })),
            )
            .child(div().flex_1())
            .when_some(rom, |d, rom| {
                d.child(
                    div()
                        .id("rom-name")
                        .text_color(muted)
                        .whitespace_nowrap()
                        .child(rom)
                        .when_some(rom_path, |d, p| d.tooltip(move |window, cx| Tooltip::new(p.clone()).build(window, cx))),
                )
            })
    }

    pub(crate) fn render_status(&mut self, cx: &mut Context<Self>) -> Div {
        let border = theme::border(cx);
        let muted = theme::muted(cx);
        let item = |label: &'static str, value: String| {
            h_flex().gap_1().child(div().text_color(muted).child(label)).child(div().font_family(MONO).child(value))
        };
        let Some(cpu) = self.machine.cpu.as_ref() else {
            return h_flex()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(border)
                .text_size(px(theme::T_NOTE))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("No ROM"));
        };
        let state = if self.running { "running" } else { "paused" };
        let eff = match self.effective_speed() {
            Some(r) => format!("{r:.2}x"),
            None if self.running => "measuring".into(),
            None => "-".into(),
        };
        let interrupts: u64 = cpu.stats.interrupts.iter().sum();
        h_flex()
            .w_full()
            .flex_wrap()
            .gap_4()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(border)
            .text_size(px(theme::T_NOTE))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(state))
            .child(item("instructions", group(cpu.stats.instructions)))
            .child(item("emulated", emulated_time(cpu.states)))
            .child(
                div()
                    .id("eff")
                    .child(item("speed", format!("{eff} ({})", self.speed.label())))
                    .tooltip(|window, cx| Tooltip::new("Emulated time / wall time over the last second").build(window, cx)),
            )
            .child(item("WD kicks", group(cpu.bus.periph.watchdog_kicks)))
            .child(item("WD resets", group(cpu.stats.watchdog_resets)))
            .child(item("illegal", group(cpu.stats.illegal)))
            .child(item("interrupts", group(interrupts)))
            .child(item("breakpoints", self.machine.breakpoints.len().to_string()))
            .when(self.running, |d| d.child(item("frame", format!("{:.1} ms", self.frame_ms))))
    }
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
}
