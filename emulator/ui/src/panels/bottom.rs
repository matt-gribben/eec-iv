//! Bottom tabs: Memory (hex dump of 0000-FFFF, peek reads), HSO event log, instruction trace,
//! the engine simulator (`panels/engine.rs`) and routines (`panels/routines.rs`).

use crate::app::{BottomTab, EecApp};
use crate::run_loop::SECS_PER_STATE;
use crate::theme;
use crate::panels::toolbar::group;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::fmt::Write as _;
use std::ops::Range;

const HEIGHT: f32 = 210.0;

impl EecApp {
    /// Shows a bottom tab; logs open at their newest entries.
    pub(crate) fn select_tab(&mut self, tab: BottomTab) {
        self.tab = tab;
        match tab {
            BottomTab::HsoLog => self.hso_scroll.scroll_to_bottom(),
            BottomTab::Trace => self.trace_scroll.scroll_to_bottom(),
            BottomTab::Memory | BottomTab::Engine => {}
            BottomTab::Routines => self.routine_log_scroll.scroll_to_bottom(),
        }
    }

    pub(crate) fn render_bottom(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let border = theme::border();
        let has_rom = self.has_rom();
        let hso_len = self.machine.hso_len();
        let trace_len = self.machine.trace.len();

        let tabs = TabBar::new("bottom-tabs")
            .underline()
            .xsmall()
            .selected_index(self.tab as usize)
            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                this.select_tab(match ix {
                    1 => BottomTab::HsoLog,
                    2 => BottomTab::Trace,
                    3 => BottomTab::Engine,
                    4 => BottomTab::Routines,
                    _ => BottomTab::Memory,
                });
                this.refocus(window, cx);
                cx.notify();
            }))
            .child(Tab::new().label("Memory"))
            .child(Tab::new().label("HSO log"))
            .child(Tab::new().label("Trace"))
            .child(Tab::new().label("Engine"))
            .child(Tab::new().label("Routines"));

        // With no ROM every tab is empty.
        if !has_rom {
            return v_flex()
                .h(px(HEIGHT))
                .flex_none()
                .w_full()
                .child(theme::probe(h_flex().pl_1().pr_2().bg(theme::tok().c.surface).border_b_1().border_color(border).child(div().flex_1().child(tabs)), "bottom-tabs"));
        }
        if matches!(self.tab, BottomTab::Engine | BottomTab::Routines) {
            let (height, body) = if self.tab == BottomTab::Engine {
                (HEIGHT, self.render_engine(cx))
            } else {
                (super::routines::HEIGHT, self.render_routines(window, cx))
            };
            return v_flex()
                .h(px(height))
                .flex_none()
                .w_full()
                .child(theme::probe(h_flex().pl_1().pr_2().bg(theme::tok().c.surface).border_b_1().border_color(border).child(div().flex_1().child(tabs)), "bottom-tabs"))
                .child(body);
        }

        let count_label = |text: String| div().font_family(theme::mono()).text_color(muted).whitespace_nowrap().child(text);
        let extra = match self.tab {
            BottomTab::Engine | BottomTab::Routines => unreachable!("rendered above"),
            BottomTab::Memory => h_flex().child(theme::goto_input("mem-goto", &self.mem_input, self.mem_invalid, true)),
            BottomTab::HsoLog => h_flex().child(count_label(format!("{} events", group(hso_len as u64)))),
            BottomTab::Trace => h_flex()
                .gap_3()
                .child(
                    Checkbox::new("trace-record")
                        .xsmall()
                        .tab_stop(false)
                        .label("Record")
                        .checked(self.machine.trace_on)
                        .tooltip("Last 1,000 instructions")
                        .on_click(cx.listener(|this, on: &bool, window, cx| {
                            this.machine.trace_on = *on;
                            this.refocus(window, cx);
                            cx.notify();
                        })),
                )
                .child(count_label(format!("{} instructions", group(trace_len as u64)))),
        };

        let (id, count, scroll): (&'static str, usize, UniformListScrollHandle) = match self.tab {
            BottomTab::Memory | BottomTab::Engine | BottomTab::Routines => ("mem", 0x1000, self.mem_scroll.clone()),
            BottomTab::HsoLog => ("hso", hso_len, self.hso_scroll.clone()),
            BottomTab::Trace => ("trace", trace_len, self.trace_scroll.clone()),
        };
        let list = match self.tab {
            BottomTab::Memory | BottomTab::Engine | BottomTab::Routines => uniform_list(id, count, cx.processor(Self::mem_rows)),
            BottomTab::HsoLog => uniform_list(id, count, cx.processor(Self::hso_rows)),
            BottomTab::Trace => uniform_list(id, count, cx.processor(Self::trace_rows)),
        };
        let header = match self.tab {
            BottomTab::Memory | BottomTab::Engine | BottomTab::Routines => {
                let mut h = String::from("Addr  ");
                for i in 0..16 {
                    let _ = write!(h, " {i:X} ");
                }
                h
            }
            BottomTab::HsoLog => format!("{:>6}  {:>14}  {:>12}  {:>4}  {:>3}  {:>8}", "#", "States", "t ms", "Time", "Cmd", "Bits"),
            BottomTab::Trace => format!("{:>12}  {:>4}  {:<28} {:>4}  {:>4}  {:>14}", "#", "PC", "Instruction", "SP", "PSW", "States"),
        };

        v_flex()
            .h(px(HEIGHT))
            .flex_none()
            .w_full()
            .child(theme::probe(h_flex().pl_1().pr_2().bg(theme::tok().c.surface).border_b_1().border_color(border).child(div().flex_1().child(tabs)).child(extra), "bottom-tabs"))
            .child(div().px_2().h(px(theme::tok().row)).font_family(theme::mono()).text_size(px(theme::tok().t_ui)).text_color(muted).whitespace_nowrap().child(header))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .px_2()
                    .bg(theme::tok().c.list)
                    .when(count == 0, |d| {
                        let empty = match self.tab {
                            BottomTab::Trace if !self.machine.trace_on => "Trace off",
                            BottomTab::Trace => "No instructions",
                            _ => "No events",
                        };
                        d.child(div().text_color(muted).child(empty))
                    })
                    .child(list.track_scroll(&scroll).size_full())
                    .vertical_scrollbar(&scroll)
                    .children(theme::bevel(theme::Frame::Sunken)),
            )
    }

    fn mono_row(i: usize, id: &'static str, text: String) -> Stateful<Div> {
        div().id((id, i)).h(px(theme::tok().row)).w_full().font_family(theme::mono()).text_size(px(theme::tok().t_ui)).whitespace_nowrap().child(text)
    }

    fn mem_rows(&mut self, range: Range<usize>, _: &mut Window, _: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let Some(cpu) = self.machine.cpu.as_ref() else { return Vec::new() };
        range
            .map(|row| {
                let base = (row * 16) as u16;
                let mut s = format!("{base:04X}  ");
                let mut ascii = String::with_capacity(16);
                for k in 0..16u16 {
                    let b = cpu.bus.peek8(base.wrapping_add(k));
                    let _ = write!(s, " {b:02X}");
                    ascii.push(if (0x20..0x7F).contains(&b) { b as char } else { '.' });
                }
                let _ = write!(s, "   {ascii}");
                Self::mono_row(row, "mem", s)
            })
            .collect()
    }

    fn hso_rows(&mut self, range: Range<usize>, _: &mut Window, _: &mut Context<Self>) -> Vec<Stateful<Div>> {
        range
            .filter_map(|i| {
                let (time, cmd, state) = self.machine.hso_event(i)?;
                let ms = state as f64 * SECS_PER_STATE * 1000.0;
                Some(Self::mono_row(i, "hso", format!("{i:>6}  {state:>14}  {ms:>12.3}  {time:04X}  {hex:>3}  {cmd:08b}", hex = format!("{cmd:02X}"))))
            })
            .collect()
    }

    fn trace_rows(&mut self, range: Range<usize>, _: &mut Window, _: &mut Context<Self>) -> Vec<Stateful<Div>> {
        range
            .filter_map(|i| {
                let t = self.machine.trace.get(i)?;
                let text = format!(
                    "{:>12}  {:04X}  {:<28} {:04X}  {:04X}  {:>14}",
                    t.n,
                    t.instr.addr,
                    t.instr.to_string(),
                    t.sp,
                    t.psw,
                    t.states
                );
                Some(Self::mono_row(i, "trace", text))
            })
            .collect()
    }
}
