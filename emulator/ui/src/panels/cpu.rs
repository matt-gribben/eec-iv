//! Left panel: PC / SP / PSW and flags, then the register file 00-FF as a 16x16 hex grid with
//! the SFRs labelled. Bytes that differ from the register file when the last run / step started
//! are highlighted. All reads are peeks (no side effects).

use crate::app::EecApp;
use crate::labels;
use crate::theme;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const CELL_W: f32 = 20.0;

impl EecApp {
    pub(crate) fn render_cpu(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let border = theme::border();
        let muted = theme::muted();
        let pal = theme::tok().c;
        let column = theme::probe(v_flex().w(px(372.)).flex_none().h_full().border_r_1().border_color(border).child(theme::header_bar("CPU")), "cpu");
        let panel = v_flex().id("cpu-panel").flex_1().min_h_0().px(px(theme::tok().pad_pane)).pb_2();
        // With no ROM the pane is empty.
        let Some(cpu) = self.machine.cpu.as_ref() else {
            return column.into_any_element();
        };

        let f = cpu.f;
        let flags = [("Z", f.z), ("N", f.n), ("V", f.v), ("VT", f.vt), ("C", f.c), ("ST", f.st), ("I", f.i)];
        let regs = self.machine.regs();
        let base = self.machine.baseline;

        let header = h_flex()
            .h(px(theme::tok().row_dense))
            .font_family(theme::mono())
            .text_size(px(theme::tok().t_note))
            .text_color(muted)
            .child(div().w(px(28.)))
            .children((0..16).map(|c| div().w(px(CELL_W)).text_center().child(format!("{c:X}"))));

        let grid_rows = (0..16usize).map(|r| {
            h_flex()
                .h(px(theme::tok().row_dense))
                .font_family(theme::mono())
                .text_size(px(theme::tok().t_note))
                // The SFRs end in row 00: a rule under it marks the boundary.
                .when(r == 0, |d| d.border_b_1().border_color(pal.border_strong))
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
                        .when(changed, |d| d.text_color(pal.live).font_weight(FontWeight::SEMIBOLD))
                        .child(format!("{:02X}", regs[a]));
                    match labels::sfr_name(a) {
                        Some(name) => {
                            let tip: SharedString = format!("{a:02X} {name}").into();
                            cell.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        }
                        None if a < 2 => cell.tooltip(|window, cx| Tooltip::new("00-01 Zero register").build(window, cx)),
                        None if a == 0x10 || a == 0x11 => {
                            cell.tooltip(|window, cx| Tooltip::new("10-11 SP").build(window, cx))
                        }
                        None => cell,
                    }
                }))
        });

        let body = panel
            .child(
                h_flex()
                    .pt_2()
                    .gap_4()
                    .child(theme::kv("PC", format!("{:04X}", cpu.pc)))
                    .child(theme::kv("SP", format!("{:04X}", cpu.sp())))
                    .child(theme::kv("PSW", format!("{:04X}", f.psw()))),
            )
            .child(h_flex().gap_1().pt_1().children(flags.into_iter().map(|(n, on)| theme::chip(n, on))))
            .child(theme::kv("States", crate::panels::toolbar::group(cpu.states)).pt_1())
            .child(theme::section("Registers"))
            .child(header)
            .children(grid_rows)
            .child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .text_size(px(theme::tok().t_note))
                    .text_color(muted)
                    .child(div().font_family(theme::mono()).text_color(pal.live).child("XX"))
                    .child("Changed"),
            )
            .overflow_y_scrollbar();
        column.child(body).into_any_element()
    }
}
