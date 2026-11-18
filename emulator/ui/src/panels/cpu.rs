//! Left panel: PC / SP / PSW and flags, then the register file 00-FF as a 16x16 hex grid with
//! the SFRs labelled. Bytes that differ from the register file when the last run / step started
//! are highlighted. All reads are peeks (no side effects).

use crate::app::EecApp;
use crate::labels;
use crate::theme::{self, CHANGED, MONO, SFR_BG};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const CELL_W: f32 = 20.0;
const CELL_H: f32 = 16.0;

impl EecApp {
    pub(crate) fn render_cpu(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let border = theme::border(cx);
        let muted = theme::muted(cx);
        let panel = v_flex().id("cpu-panel").w(px(372.)).flex_none().h_full().px_2().pb_2().border_r_1().border_color(border);
        let Some(cpu) = self.machine.cpu.as_ref() else {
            return panel.child(theme::section("CPU", cx)).child(div().text_color(muted).child("No ROM")).into_any_element();
        };

        let f = cpu.f;
        let flags = [("Z", f.z), ("N", f.n), ("V", f.v), ("VT", f.vt), ("C", f.c), ("ST", f.st), ("I", f.i)];
        let regs = self.machine.regs();
        let base = self.machine.baseline;

        let header = h_flex()
            .h(px(CELL_H))
            .font_family(MONO)
            .text_size(px(theme::T_NOTE))
            .text_color(muted)
            .child(div().w(px(28.)))
            .children((0..16).map(|c| div().w(px(CELL_W)).text_center().child(format!("{c:X}"))));

        let grid_rows = (0..16usize).map(|r| {
            h_flex()
                .h(px(CELL_H))
                .font_family(MONO)
                .text_size(px(theme::T_NOTE))
                .child(div().w(px(28.)).text_color(muted).child(format!("{:X}0", r)))
                .children((0..16usize).map(|c| {
                    let a = r * 16 + c;
                    let changed = regs[a] != base[a];
                    let cell = div()
                        .id(("reg", a))
                        .w(px(CELL_W))
                        .h_full()
                        .text_center()
                        .when(a < 2, |d| d.text_color(muted))
                        .when(changed, |d| d.text_color(rgb(CHANGED)).font_weight(FontWeight::BOLD))
                        .child(format!("{:02X}", regs[a]));
                    match labels::sfr_name(a) {
                        Some(name) => {
                            let tip: SharedString = format!("{a:02X} {name}").into();
                            cell.bg(rgb(SFR_BG)).tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        }
                        None if a < 2 => cell.tooltip(|window, cx| Tooltip::new("00-01 zero register").build(window, cx)),
                        None if a == 0x10 || a == 0x11 => {
                            cell.tooltip(|window, cx| Tooltip::new("10-11 stack pointer").build(window, cx))
                        }
                        None => cell,
                    }
                }))
        });

        let sfrs = (0x02..=0x0Fusize).map(|a| {
            let changed = regs[a] != base[a];
            h_flex()
                .h(px(CELL_H))
                .gap_2()
                .font_family(MONO)
                .text_size(px(theme::T_NOTE))
                .child(div().w(px(20.)).text_color(muted).child(format!("{a:02X}")))
                .child(div().w(px(150.)).child(labels::sfr_name(a).unwrap_or("")))
                .child(
                    div()
                        .w(px(22.))
                        .when(changed, |d| d.text_color(rgb(CHANGED)).font_weight(FontWeight::BOLD))
                        .child(format!("{:02X}", regs[a])),
                )
                .child(div().text_color(muted).child(format!("{:08b}", regs[a])))
        });

        panel
            .child(theme::section("CPU", cx))
            .child(
                h_flex()
                    .gap_4()
                    .child(theme::kv("PC", format!("{:04X}", cpu.pc), cx))
                    .child(theme::kv("SP", format!("{:04X}", cpu.sp()), cx))
                    .child(theme::kv("PSW", format!("{:04X}", f.psw()), cx)),
            )
            .child(h_flex().gap_1().pt_1().children(flags.into_iter().map(|(n, on)| theme::chip(n, on, cx))))
            .child(theme::kv("machine states", crate::panels::toolbar::group(cpu.states), cx).pt_1())
            .child(theme::section("Register file 00-FF", cx))
            .child(header)
            .children(grid_rows)
            .child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .text_size(px(theme::T_NOTE))
                    .text_color(muted)
                    .child(div().size(px(9.)).bg(rgb(SFR_BG)))
                    .child("SFR")
                    .child(div().text_color(rgb(CHANGED)).child("XX"))
                    .child("changed since the last run / step"),
            )
            .child(theme::section("SFRs (peek)", cx))
            .children(sfrs)
            .overflow_y_scrollbar()
            .into_any_element()
    }
}
