//! Centre panel: virtualized disassembly (uniform_list over the listing's row addresses).
//! Rows are decoded with `Cpu::decode_at` (peek-based) while rendering. Click the gutter to
//! toggle a breakpoint; "Follow PC" keeps the current instruction in view.

use crate::app::EecApp;
use crate::machine::BreakOn;
use crate::theme;
use eec_emu::program::loc_of;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::fmt::Write as _;
use std::ops::Range;

/// References an address's tooltip lists (the count is always given).
const REFS_SHOWN: usize = 16;

impl EecApp {
    pub(crate) fn render_disasm(&mut self, cx: &mut Context<Self>) -> Div {
        let has_rom = self.has_rom();

        let header = theme::header_bar_tip("Disassembly", "disasm-title", crate::glossary::text("disasm.Disassembly"))
            .child(theme::goto_input("goto", &self.goto_input, self.goto_invalid, has_rom))
            .child(theme::probe(
                theme::tipped(
                    "follow-tip",
                    theme::checkbox(
                        Checkbox::new("follow")
                            .xsmall()
                            .tab_stop(false)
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
                        self.follow_pc,
                    ),
                    theme::gloss("disasm.Follow PC"),
                ),
                "@follow",
            ))
            .child(div().flex_1())
            .child(theme::probe(div().id("break-on-tip").flex_none().child(self.render_break_on(cx)).tooltip(theme::gloss("disasm.Break on")), "@break-on"))
            .child(theme::tipped(
                "clear-bps-tip",
                Button::new("clear-bps")
                    .xsmall()
                    .ghost()
                    .child(h_flex().gap_1().child("Clear breakpoints").child(div().font_family(theme::mono()).child(self.machine.breakpoints().len().to_string())))
                    .tab_stop(false)
                    .disabled(self.machine.breakpoints().is_empty())
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.machine.breakpoints_mut().clear();
                        this.refocus(window, cx);
                        cx.notify();
                    })),
                theme::gloss("disasm.Clear breakpoints"),
            ));

        let body = if has_rom {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .bg(theme::tok().c.list)
                .child(
                    uniform_list("disasm", self.listing.rows.len(), cx.processor(Self::disasm_rows))
                        .track_scroll(&self.disasm_scroll)
                        .size_full(),
                )
                .vertical_scrollbar(&self.disasm_scroll)
                .children(theme::bevel(theme::Frame::Sunken))
                .into_any_element()
        } else {
            let open = Button::new("open-empty").xsmall().label("Open ROM").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.refocus(window, cx);
                this.open_rom_dialog(window, cx);
            }));
            theme::empty("No ROM", Some(theme::tipped("open-empty-tip", theme::main_action(open, true), theme::gloss("tb.Open ROM")).into_any_element())).into_any_element()
        };

        theme::probe(v_flex().flex_1().min_w_0().h_full().child(header).child(body), "disasm")
    }

    /// `Break on` with the number of events that stop a run; its menu checks Breakpoints, Illegal
    /// and Watchdog.
    fn render_break_on(&self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity().downgrade();
        let menu_button = Button::new("break-on")
            .xsmall()
            .tab_stop(false)
            .child(h_flex().gap_1().child("Break on").child(div().font_family(theme::mono()).child(break_on_count(self.machine.break_on()).to_string())))
            .dropdown_menu(move |menu, _, cx| {
                let Some(on) = app.upgrade().map(|a| a.read(cx).machine.break_on()) else { return menu };
                let item = |label: &'static str, checked: bool, set: fn(&mut BreakOn, bool)| {
                    let app = app.clone();
                    // The label at the control size (the kit's menu text is a step larger).
                    PopupMenuItem::element(move |_, _| div().id(label).text_size(px(theme::tok().t_ui)).child(label).tooltip(theme::tip(crate::glossary::text(&format!("break.{label}"))))).checked(checked).on_click(move |_, window, cx| {
                        let _ = app.update(cx, |this, cx| {
                            set(this.machine.break_on_mut(), !checked);
                            this.refocus(window, cx);
                            cx.notify();
                        });
                    })
                };
                menu.item(item("Breakpoints", on.breakpoints, |b, v| b.breakpoints = v))
                    .item(item("Illegal", on.illegal, |b, v| b.illegal = v))
                    .item(item("Watchdog", on.watchdog, |b, v| b.watchdog = v))
            });
        match theme::bevel(theme::Frame::Raised) {
            Some(frame) => div().relative().flex_none().child(menu_button).child(frame).into_any_element(),
            None => menu_button.into_any_element(),
        }
    }

    fn disasm_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let Some(cpu) = self.machine.cpu() else { return Vec::new() };
        let muted = theme::muted();
        let c = theme::tok().c;
        // Running, the row marked is the PC at the last re-centre (see `EecApp::pc_mark`), in
        // the bank the listing shows only when it is the fetch bank.
        let pc = shown_pc(self.running(), self.pc_mark, cpu.pc);
        let bank = self.listing.bank;
        let pc_here = bank == self.machine.fetch_bank();
        let prog = self.machine.program();
        let banked = prog.is_some_and(|p| p.banked);
        // The coverage strip: executions since the load on a log scale against the busiest row
        // in view (View > Coverage).
        let executed = self.machine.executed();
        let busiest = if self.coverage_on {
            range.clone().filter_map(|i| self.listing.rows.get(i)).map(|&a| executed.get(loc_of(banked.then_some(bank), a) as usize).copied().unwrap_or(0)).max().unwrap_or(0)
        } else {
            0
        };
        let mut out = Vec::with_capacity(range.len());
        for i in range {
            let Some(&addr) = self.listing.rows.get(i) else { break };
            let Some(ins) = self.machine.decode(bank, addr) else { break };
            let mut bytes = String::with_capacity(24);
            for k in 0..ins.len.min(7) as u16 {
                let _ = write!(bytes, "{:02X} ", self.machine.peek(bank, addr.wrapping_add(k)));
            }
            let here = pc_here && addr == pc;
            let selected = self.disasm_sel == Some((bank, addr)) && !here;
            let bp = self.machine.breakpoints().contains_at(bank, addr);
            let shown = self.machine.loc(bank, addr).to_string();
            let (fill, fg) = pc_row_fill(self.running(), here, selected);
            // The gutter stays outside the row's fill, so a breakpoint dot always sits on the
            // list's own background.
            let gutter = div()
                .id(("gutter", i))
                .w(px(20.))
                .h_full()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(c.hover))
                .active(|s| s.bg(c.selected))
                .tooltip(theme::gloss("disasm.gutter"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.machine.breakpoints_mut().toggle_at(bank, addr);
                        // Stopping propagation also skips the root's focus-on-click.
                        this.refocus(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .when(bp, |d| d.child(div().size(px(9.)).rounded_full().bg(c.error)));
            let line = h_flex()
                .id(("dis-line", i))
                .flex_1()
                .min_w_0()
                .h_full()
                .map(|d| match fill {
                    Some(bg) => d.bg(bg),
                    None => d.hover(|s| s.bg(c.hover)),
                })
                .when_some(fg, |d, fg| d.text_color(fg))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.disasm_sel = Some((bank, addr));
                        this.refocus(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(div().id("pc-mark").w(px(14.)).child(if here { "\u{25B6}" } else { "" }).when(here, |d| d.tooltip(theme::gloss("cpu.PC"))))
                .child({
                    // The references to this address (calls, jumps, reads), marked with an arrow
                    // and listed in the tooltip; with a bank, its definition first.
                    let refs = prog.map_or(&[][..], |p| p.xrefs_to(loc_of(p.banked.then_some(bank), addr), 1));
                    let w = theme::mono_w(shown.len() + 3, theme::tok().t_ui);
                    let mut tip = if shown.len() > 4 { crate::glossary::text("disasm.Bank").to_string() } else { String::new() };
                    if !refs.is_empty() {
                        let p = prog.expect("refs come from the program database");
                        let mut list = format!("{} reference{} to {shown}", refs.len(), if refs.len() == 1 { "" } else { "s" });
                        for x in refs.iter().take(REFS_SHOWN) {
                            let at = p.addr(x.from);
                            let _ = write!(list, "\n{} from {}", x.kind.name(), at.bank.map_or_else(|| format!("{:04X}", at.addr), |b| format!("{b}:{:04X}", at.addr)));
                        }
                        if refs.len() > REFS_SHOWN {
                            let _ = write!(list, "\n{} more", refs.len() - REFS_SHOWN);
                        }
                        tip = crate::glossary::join(&tip, &list);
                    }
                    let cell = div().id(("dis-addr", i)).w(px(w)).flex_none().child(format!("{shown}{}", if refs.is_empty() { "" } else { " \u{2190}" }));
                    if tip.is_empty() { cell } else { cell.tooltip(theme::tip(tip)) }
                })
                .child(div().w(px(150.)).when(fg.is_none(), |d| d.text_color(muted)).child(bytes))
                .child(ins.to_string());
            out.push(
                h_flex()
                    .id(("dis", i))
                    .h(px(theme::tok().row))
                    .w_full()
                    .font_family(theme::mono())
                    .text_size(px(theme::tok().t_ui))
                    .whitespace_nowrap()
                    .child(if here { theme::probe(gutter, "pc-gutter") } else { gutter })
                    .when(self.coverage_on, |d| {
                        let n = executed.get(loc_of(banked.then_some(bank), addr) as usize).copied().unwrap_or(0);
                        let bar = div().w(px(4.)).h_full().flex_none();
                        d.child(if n > 0 { bar.bg(theme::tok().heat(((n as f64).ln_1p() / (busiest.max(1) as f64).ln_1p()).clamp(0.0, 1.0))) } else { bar })
                    })
                    .child(if here { theme::probe(line, "pc-fill") } else { line }),
            );
        }
        out
    }

    /// Scrolls PC into view at once (used when Follow PC is switched back on).
    fn follow_now(&mut self) {
        let Some(pc) = self.machine.cpu().map(|c| c.pc) else { return };
        let running = self.running();
        let row = self.listing_row(self.machine.fetch_bank(), pc, !running);
        if let Some(r) = row {
            self.disasm_scroll.scroll_to_item_strict(r, ScrollStrategy::Center);
        }
    }
}

/// The fill and text colour of a disassembly row: the PC row in the accent (at 40 % while
/// running, so the moving row is quieter, with the theme's text on it; full while paused, with
/// ON_ACCENT); a selected row in SELECTED; any other row unfilled.
pub fn pc_row_fill(running: bool, pc: bool, selected: bool) -> (Option<Hsla>, Option<Hsla>) {
    pc_row_fill_in(theme::tok(), running, pc, selected)
}

/// [`pc_row_fill`] in the theme `t`.
pub fn pc_row_fill_in(t: &theme::Tokens, running: bool, pc: bool, selected: bool) -> (Option<Hsla>, Option<Hsla>) {
    let c = t.c;
    match (pc, running, selected) {
        (true, true, _) => (Some(Hsla::from(c.accent).opacity(RUNNING_PC_ALPHA)), Some(c.text.into())),
        (true, false, _) => (Some(c.accent.into()), Some(c.on_accent.into())),
        (false, _, true) => (Some(c.selected.into()), Some(c.on_selected.into())),
        (false, _, false) => (None, None),
    }
}

/// The PC every PC display shows (the disassembly's PC row and the CPU column's PC): while
/// running, the PC at the last re-centre `mark`, so the two agree in every frame; paused, the
/// live PC.
pub fn shown_pc(running: bool, mark: Option<u16>, live: u16) -> u16 {
    if running { mark.unwrap_or(live) } else { live }
}

/// The PC row's accent alpha while running.
pub const RUNNING_PC_ALPHA: f32 = 0.4;

/// How many kinds of event stop a run.
pub fn break_on_count(b: BreakOn) -> usize {
    [b.breakpoints, b.illegal, b.watchdog].into_iter().filter(|on| *on).count()
}

#[cfg(test)]
mod tests {
    use super::{break_on_count, shown_pc};
    use crate::machine::BreakOn;

    /// Running, the PC shown is the re-centre's (both displays stale together); paused, live.
    #[test]
    fn the_pc_shown_is_one_pc() {
        assert_eq!(shown_pc(true, Some(0x2159), 0x216E), 0x2159);
        assert_eq!(shown_pc(true, None, 0x216E), 0x216E);
        assert_eq!(shown_pc(false, Some(0x2159), 0x216E), 0x216E);
    }

    #[test]
    fn break_on_counts_the_checked_events() {
        assert_eq!(break_on_count(BreakOn { breakpoints: true, illegal: true, watchdog: true, ..BreakOn::default() }), 3);
        assert_eq!(break_on_count(BreakOn { breakpoints: true, illegal: false, watchdog: true, ..BreakOn::default() }), 2);
        assert_eq!(break_on_count(BreakOn { breakpoints: false, illegal: false, watchdog: false, ..BreakOn::default() }), 0);
    }
}
