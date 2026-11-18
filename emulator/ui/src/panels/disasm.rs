//! Centre panel: virtualized disassembly (uniform_list over the listing's row addresses).
//! Rows are decoded with `Cpu::decode_at` (peek-based) while rendering. Click the gutter to
//! toggle a breakpoint; "Follow PC" keeps the current instruction in view.

use crate::app::{EecApp, display_path};
use crate::theme::{self, BP_RED, MONO, PC_BG, ROW_H};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::fmt::Write as _;
use std::ops::Range;

impl EecApp {
    pub(crate) fn render_disasm(&mut self, cx: &mut Context<Self>) -> Div {
        let border = theme::border(cx);
        let muted = theme::muted(cx);
        let has_rom = self.has_rom();

        let header = h_flex()
            .flex_wrap()
            .gap_2()
            .px_2()
            .py(px(6.))
            .border_b_1()
            .border_color(border)
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Disassembly"))
            .child(div().w(px(130.)).flex_none().child(Input::new(&self.goto_input).small().font_family(MONO).disabled(!has_rom)))
            .child(
                Checkbox::new("follow")
                    .label("Follow PC")
                    .checked(self.follow_pc)
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        this.follow_pc = *on;
                        if *on {
                            this.follow_now();
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("clear-bps")
                    .xsmall()
                    .ghost()
                    .label(format!("Clear breakpoints ({})", self.machine.breakpoints.len()))
                    .tab_stop(false)
                    .disabled(self.machine.breakpoints.is_empty())
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.machine.breakpoints.clear();
                        this.refocus(window, cx);
                        cx.notify();
                    })),
            );

        let tried_default = self.tried_default.as_deref().map(display_path);
        let body = if has_rom {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list("disasm", self.listing.rows.len(), cx.processor(Self::disasm_rows))
                        .track_scroll(&self.disasm_scroll)
                        .size_full(),
                )
                .vertical_scrollbar(&self.disasm_scroll)
                .into_any_element()
        } else {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .text_color(muted)
                .child(div().text_size(px(15.)).child("No ROM loaded"))
                .child("Open a ROM image with Open ROM... (Cmd-O) or pass it on the command line:")
                .child(div().font_family(MONO).child("eec-ui path/to/rom.bin"))
                .children(tried_default.map(|p| {
                    div().w_full().px_4().text_center().text_size(px(theme::T_NOTE)).child(format!("Default looked for: {p}"))
                }))
                .into_any_element()
        };

        v_flex().flex_1().min_w_0().h_full().child(header).child(body)
    }

    fn disasm_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let Some(cpu) = self.machine.cpu.as_ref() else { return Vec::new() };
        let muted = theme::muted(cx);
        let pc = cpu.pc;
        let mut out = Vec::with_capacity(range.len());
        for i in range {
            let Some(&addr) = self.listing.rows.get(i) else { break };
            let ins = cpu.decode_at(addr);
            let mut bytes = String::with_capacity(24);
            for k in 0..ins.len.min(7) as u16 {
                let _ = write!(bytes, "{:02X} ", cpu.bus.peek8(addr.wrapping_add(k)));
            }
            let here = addr == pc;
            let bp = self.machine.breakpoints.contains(addr);
            out.push(
                h_flex()
                    .id(("dis", i))
                    .h(px(ROW_H))
                    .w_full()
                    .font_family(MONO)
                    .text_size(px(theme::T_UI))
                    .whitespace_nowrap()
                    .when(here, |d| d.bg(rgb(PC_BG)).text_color(rgb(0xFFFFFF)))
                    .child(
                        div()
                            .id(("gutter", i))
                            .w(px(20.))
                            .h_full()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(0xFFFFFF14)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                    this.machine.breakpoints.toggle(addr);
                                    // Stopping propagation also skips the root's focus-on-click.
                                    this.refocus(window, cx);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .when(bp, |d| d.child(div().size(px(9.)).rounded_full().bg(rgb(BP_RED)))),
                    )
                    .child(div().w(px(14.)).child(if here { "\u{25B6}" } else { "" }))
                    .child(div().w(px(44.)).child(format!("{addr:04X}")))
                    .child(div().w(px(150.)).when(!here, |d| d.text_color(muted)).child(bytes))
                    .child(ins.to_string()),
            );
        }
        out
    }

    /// Scrolls PC into view at once (used when Follow PC is switched back on).
    fn follow_now(&mut self) {
        let Some(cpu) = self.machine.cpu.as_ref() else { return };
        let pc = cpu.pc;
        let row = if self.running {
            self.listing.nearest_row(pc)
        } else {
            Some(self.listing.ensure(pc, |a| cpu.decode_at(a).len))
        };
        if let Some(r) = row {
            self.disasm_scroll.scroll_to_item_strict(r, ScrollStrategy::Center);
        }
    }
}
