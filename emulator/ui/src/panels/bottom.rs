//! Bottom tabs: Memory (hex dump of 0000-FFFF, peek reads), HSO event log, instruction trace,
//! the vehicle (`panels/engine.rs`), routines (`panels/routines.rs`) and the connector
//! (`panels/pinout.rs`).

use crate::app::{BottomTab, EecApp};
use crate::glossary;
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

/// The bottom tabs, in order. The labels never change (counts and state go in each tab's own
/// header row and the status bar), so the tabs never move.
pub const TABS: [(&str, BottomTab); 7] = [
    ("Memory", BottomTab::Memory),
    ("HSO log", BottomTab::HsoLog),
    ("Trace", BottomTab::Trace),
    ("Vehicle", BottomTab::Vehicle),
    ("Routines", BottomTab::Routines),
    ("Pinout", BottomTab::Pinout),
    ("Faults", BottomTab::Faults),
];

impl EecApp {
    /// Shows a bottom tab; logs open at their newest entries.
    pub(crate) fn select_tab(&mut self, tab: BottomTab) {
        self.tab = tab;
        match tab {
            BottomTab::HsoLog => self.hso_scroll.scroll_to_bottom(),
            BottomTab::Trace => self.trace_scroll.scroll_to_bottom(),
            BottomTab::Memory | BottomTab::Vehicle | BottomTab::Pinout | BottomTab::Faults => {}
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
                if let Some(&(_, tab)) = TABS.get(*ix) {
                    this.select_tab(tab);
                }
                this.refocus(window, cx);
                cx.notify();
            }))
            .children(TABS.map(|(label, _)| Tab::new().label(label).tooltip(theme::gloss(&format!("tab.{label}")))));

        // With no ROM every tab is empty.
        if !has_rom {
            return v_flex()
                .size_full()
                .child(theme::probe(h_flex().pl_1().pr_2().bg(theme::tok().c.surface).border_b_1().border_color(border).child(div().flex_1().child(tabs)), "bottom-tabs"));
        }
        if matches!(self.tab, BottomTab::Vehicle | BottomTab::Routines | BottomTab::Pinout | BottomTab::Faults) {
            let body = match self.tab {
                BottomTab::Vehicle => self.render_vehicle(cx),
                BottomTab::Pinout => self.render_pinout(),
                BottomTab::Faults => self.render_faults(cx),
                _ => self.render_routines(window, cx),
            };
            return v_flex()
                .size_full()
                .child(theme::probe(h_flex().pl_1().pr_2().bg(theme::tok().c.surface).border_b_1().border_color(border).child(div().flex_1().child(tabs)), "bottom-tabs"))
                .child(body);
        }

        let count_label = |key: &'static str, text: String| div().id(key).font_family(theme::mono()).text_color(muted).whitespace_nowrap().child(text).tooltip(theme::gloss(key));
        let extra = match self.tab {
            BottomTab::Vehicle | BottomTab::Routines | BottomTab::Pinout | BottomTab::Faults => unreachable!("rendered above"),
            BottomTab::Memory => h_flex().gap_2().child(self.render_mem_bank(cx)).child(theme::goto_input("mem-goto", &self.mem_input, self.mem_invalid, true)),
            BottomTab::HsoLog => h_flex().child(count_label("log.events", format!("{} events", group(hso_len as u64)))),
            BottomTab::Trace => h_flex()
                .gap_3()
                .child(theme::probe(
                    theme::tipped(
                        "trace-record-tip",
                        theme::checkbox(
                            Checkbox::new("trace-record")
                                .xsmall()
                                .tab_stop(false)
                                .label("Record")
                                .checked(self.machine.trace_on)
                                .on_click(cx.listener(|this, on: &bool, window, cx| {
                                    this.machine.trace_on = *on;
                                    this.refocus(window, cx);
                                    cx.notify();
                                })),
                            self.machine.trace_on,
                        ),
                        theme::tip(glossary::with("trace.Record", "Last 1,000 instructions")),
                    ),
                    "@trace-record",
                ))
                .child(count_label("trace.count", format!("{} instructions", group(trace_len as u64)))),
        };

        let (id, count, scroll): (&'static str, usize, UniformListScrollHandle) = match self.tab {
            BottomTab::Memory | BottomTab::Vehicle | BottomTab::Routines | BottomTab::Pinout | BottomTab::Faults => ("mem", 0x1000, self.mem_scroll.clone()),
            BottomTab::HsoLog => ("hso", hso_len, self.hso_scroll.clone()),
            BottomTab::Trace => ("trace", trace_len, self.trace_scroll.clone()),
        };
        let list = match self.tab {
            BottomTab::Memory | BottomTab::Vehicle | BottomTab::Routines | BottomTab::Pinout | BottomTab::Faults => uniform_list(id, count, cx.processor(Self::mem_rows)),
            BottomTab::HsoLog => uniform_list(id, count, cx.processor(Self::hso_rows)),
            BottomTab::Trace => uniform_list(id, count, cx.processor(Self::trace_rows)),
        };
        // The column headers, one span per column with its definition.
        let header: Vec<(String, &'static str)> = match self.tab {
            BottomTab::Memory | BottomTab::Vehicle | BottomTab::Routines | BottomTab::Pinout | BottomTab::Faults => {
                let mut h = String::new();
                for i in 0..16 {
                    let _ = write!(h, " {i:X} ");
                }
                vec![("Addr  ".to_string(), "mem.Addr"), (h, "mem.cols")]
            }
            BottomTab::HsoLog => vec![
                (format!("{:>6}", "#"), "log.#"),
                (format!("  {:>14}", "States"), "log.States"),
                (format!("  {:>12}", "t ms"), "log.t ms"),
                (format!("  {:>4}", "Time"), "log.Time"),
                (format!("  {:>3}", "Cmd"), "log.Cmd"),
                (format!("  {:>8}", "Bits"), "log.Bits"),
            ],
            BottomTab::Trace => vec![
                (format!("{:>12}", "#"), "trace.#"),
                (format!("  {:>6}", "PC"), "trace.PC"),
                (format!("  {:<28}", "Instruction"), "trace.Instruction"),
                (format!(" {:>4}", "SP"), "trace.SP"),
                (format!("  {:>4}", "PSW"), "trace.PSW"),
                (format!("  {:>14}", "States"), "trace.States"),
            ],
        };
        // The header is drawn as one string (so it lines up with the rows); each column's tooltip
        // is an invisible box over its span, placed by character count.
        let advance = theme::tok().t_ui * theme::MONO_ADVANCE;
        let mut at = 0usize;
        let mut boxes = Vec::new();
        for (text, key) in &header {
            let n = text.chars().count();
            boxes.push(div().id(*key).absolute().top_0().h_full().left(px(at as f32 * advance)).w(px(n as f32 * advance)).tooltip(theme::gloss(key)));
            at += n;
        }
        let header = div().relative().h_full().child(header.into_iter().map(|(text, _)| text).collect::<String>()).children(boxes);

        v_flex()
            .size_full()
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

    /// The Memory tab's bank choice: the image's ROM banks, for reads above 0x2000; drawn
    /// disabled on a one-bank image.
    fn render_mem_bank(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let banks = mem_banks(&self.machine);
        let banked = banks.len() > 1;
        let shown = if banked { banks.clone() } else { vec![crate::machine::BOOT_BANK] };
        let segments = shown.iter().map(|b| theme::Segment::new(format!("{b:X}")).about(glossary::text("mem.Bank"))).collect();
        let selected = shown.iter().position(|b| *b == self.mem_bank).or(Some(0));
        theme::segmented("mem-bank", segments, selected, banked, 22.0, cx.listener(move |this: &mut EecApp, ix: &usize, window, cx| {
            if let Some(b) = banks.get(*ix) {
                this.mem_bank = *b;
            }
            this.refocus(window, cx);
            cx.notify();
        }))
    }

    fn mono_row(i: usize, id: &'static str, text: String) -> Stateful<Div> {
        div().id((id, i)).h(px(theme::tok().row)).w_full().font_family(theme::mono()).text_size(px(theme::tok().t_ui)).whitespace_nowrap().child(text)
    }

    fn mem_rows(&mut self, range: Range<usize>, _: &mut Window, _: &mut Context<Self>) -> Vec<Stateful<Div>> {
        if self.machine.cpu().is_none() {
            return Vec::new();
        }
        // Above 0x2000 a multi-bank image reads the chosen bank (below it the common space).
        let bank = if self.machine.banked() { self.mem_bank } else { crate::machine::BOOT_BANK };
        range
            .map(|row| {
                let base = (row * 16) as u16;
                let mut s = format!("{base:04X}  ");
                let mut ascii = String::with_capacity(16);
                for k in 0..16u16 {
                    let b = self.machine.peek(bank, base.wrapping_add(k));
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
                let ms = state as f64 / self.machine.states_per_second() as f64 * 1000.0;
                // An 8065 command decodes by code and S/R bit (HWREF Table 6-11).
                let what = if self.machine.cpu().is_some_and(|c| c.bus.x65.is_some()) {
                    format!("  code {:02X} {}{}", cmd & 0x1F, if cmd & 0x20 != 0 { "set" } else { "clr" }, if cmd & 0x80 != 0 { " T" } else { "" })
                } else {
                    String::new()
                };
                Some(Self::mono_row(i, "hso", format!("{i:>6}  {state:>14}  {ms:>12.3}  {time:04X}  {hex:>3}  {cmd:08b}{what}", hex = format!("{cmd:02X}"))))
            })
            .collect()
    }

    fn trace_rows(&mut self, range: Range<usize>, _: &mut Window, _: &mut Context<Self>) -> Vec<Stateful<Div>> {
        range
            .filter_map(|i| {
                let t = self.machine.trace.get(i)?;
                let text = format!(
                    "{:>12}  {:>6}  {:<28} {:04X}  {:04X}  {:>14}",
                    t.n,
                    t.at.to_string(),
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

/// The banks the Memory tab offers: the image's ROM banks in order (one on a one-bank image).
pub fn mem_banks(m: &crate::machine::Machine) -> Vec<u8> {
    let mut b: Vec<u8> = m.cpu().and_then(|c| c.bus.image.as_ref()).map_or_else(Vec::new, |i| i.bank_map.clone());
    b.sort_unstable();
    b
}

#[cfg(test)]
mod tests {
    use super::{TABS, mem_banks};

    /// V2c: the Memory tab reads the chosen bank: NGIC9A5's bank 0 at 0x2000 is file slot 0's
    /// first bytes there, not the boot bank's.
    #[test]
    fn memory_tab_reads_the_chosen_bank() {
        let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
        if !corpus.is_dir() {
            return;
        }
        let rom = crate::machine::Rom::from_path(corpus.join("NGIC9/roms/12AF_NGIC9A5.256k.bin")).expect("in the corpus");
        let file = rom.image.clone();
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        let info = m.cpu().unwrap().bus.image.clone().unwrap();
        assert_eq!(mem_banks(&m), { let mut b = info.bank_map.clone(); b.sort_unstable(); b });
        let slot = info.bank_map.iter().position(|&b| b == 0).expect("bank 0 is held");
        let at = |a: u16| file[slot * info.slot_size + a as usize];
        let bytes: Vec<u8> = (0x2000..0x2010).map(|a| m.peek(0, a)).collect();
        assert_eq!(bytes, (0x2000..0x2010).map(at).collect::<Vec<_>>());
        assert_ne!(bytes, (0x2000..0x2010).map(|a| m.peek(8, a)).collect::<Vec<_>>(), "another bank reads otherwise");
    }

    /// Each tab sits at its index (`selected_index(tab as usize)`), with a fixed label.
    #[test]
    fn tabs_are_fixed_and_in_order() {
        for (i, (label, tab)) in TABS.iter().enumerate() {
            assert_eq!(*tab as usize, i, "{label}");
            assert!(!label.chars().any(|c| c.is_ascii_digit()), "{label}: no counts in a tab label");
        }
    }
}
