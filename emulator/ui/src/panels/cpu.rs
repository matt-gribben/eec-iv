//! Left panel: PC / SP / PSW, flags and states, pinned, then the register file 00-FF as a 16x16
//! hex grid with the SFRs labelled, which scrolls on its own. Paused, the bytes that differ from
//! the register file when the last run or step started are highlighted; running, the bytes that
//! changed in the last [`CHANGE_WINDOW`]. All reads are peeks (no side effects).

use crate::app::EecApp;
use crate::glossary;
use crate::labels;
use crate::theme;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::{Duration, Instant};

const CELL_W: f32 = 20.0;

/// The PSW flags shown as chips, in order.
pub const FLAGS: [&str; 7] = ["Z", "N", "V", "VT", "C", "ST", "I"];

/// The CPU column's pinned values: the stack pointer and the registers it lives in, an 8065's
/// alternate stack pointer, the PSW in the processor's own layout, and an 8065's program and
/// register banks (PSW.MB, PSW.RB).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pinned {
    pub sp: u16,
    pub sp_regs: usize,
    pub asp: Option<u16>,
    pub psw: u16,
    pub banks: Option<(u8, u8)>,
}

/// [`Pinned`] for `cpu`: SP at 10-11 on an 8061; SP at 20-21 and ASP at 22-23 on an 8065.
pub fn pinned(cpu: &eec_emu::Cpu) -> Pinned {
    match cpu.kind() {
        eec_emu::CpuKind::I8061 => Pinned { sp: cpu.sp(), sp_regs: 0x10, asp: None, psw: cpu.psw(), banks: None },
        eec_emu::CpuKind::I8065 => {
            let word = |a: u16| cpu.bus.peek65(8, a) as u16 | (cpu.bus.peek65(8, a + 1) as u16) << 8;
            Pinned { sp: cpu.sp(), sp_regs: 0x20, asp: Some(word(0x22)), psw: cpu.psw(), banks: Some((cpu.r65.mb, cpu.r65.rb)) }
        }
    }
}

/// The glossary keys of the CPU column's header, SP and PSW on a CPU of `kind`.
fn keys(kind: eec_emu::CpuKind) -> [&'static str; 3] {
    match kind {
        eec_emu::CpuKind::I8061 => ["cpu.CPU", "cpu.SP", "cpu.PSW"],
        eec_emu::CpuKind::I8065 => ["cpu65.CPU", "cpu65.SP", "cpu65.PSW"],
    }
}

/// While running, a register byte is highlighted when it changed within one window this long.
pub const CHANGE_WINDOW: Duration = Duration::from_millis(250);

/// The bytes that changed in the last whole [`CHANGE_WINDOW`] of a run (no fade: a byte is lit
/// for the window after the one it changed in, then not).
#[derive(Clone, Debug, Default)]
pub struct ChangeWindow {
    /// When the current window started, and the register file then.
    start: Option<(Instant, [u8; 256])>,
    changed: Option<[bool; 256]>,
}

impl ChangeWindow {
    /// Once per running frame at `now`: closes the window once it is [`CHANGE_WINDOW`] old.
    pub fn track(&mut self, now: Instant, regs: &[u8; 256]) {
        match self.start {
            None => self.start = Some((now, *regs)),
            Some((t, base)) if now.duration_since(t) >= CHANGE_WINDOW => {
                self.changed = Some(std::array::from_fn(|i| regs[i] != base[i]));
                self.start = Some((now, *regs));
            }
            Some(_) => {}
        }
    }

    /// A run starts: nothing is lit until its first window closes.
    pub fn restart(&mut self) {
        *self = ChangeWindow::default();
    }

    /// The bytes lit now.
    pub fn changed(&self) -> [bool; 256] {
        self.changed.unwrap_or([false; 256])
    }
}

impl EecApp {
    /// The register bytes to highlight: running, those changed in the last [`CHANGE_WINDOW`];
    /// paused, those that differ from the register file when the last run or step started.
    pub(crate) fn changed_regs(&self) -> [bool; 256] {
        if self.running() {
            return self.reg_changes.changed();
        }
        let (regs, base) = (self.machine.regs(), self.machine.baseline);
        std::array::from_fn(|i| regs[i] != base[i])
    }

    pub(crate) fn render_cpu(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let border = theme::border();
        let muted = theme::muted();
        let pal = theme::tok().c;
        let kind = self.machine.cpu().map_or(eec_emu::CpuKind::I8061, |c| c.kind());
        let column = theme::probe(
            v_flex().w(px(372.)).flex_none().h_full().border_r_1().border_color(border).child(theme::header_bar_tip("CPU", "cpu-title", glossary::text(keys(kind)[0]))),
            "cpu",
        );
        let panel = v_flex().id("cpu-panel").flex_1().min_h_0().px(px(theme::tok().pad_pane)).pb_2();
        // With no ROM the pane is empty.
        let Some(cpu) = self.machine.cpu() else {
            return column.into_any_element();
        };

        let f = cpu.f;
        let flags = FLAGS.into_iter().zip([f.z, f.n, f.v, f.vt, f.c, f.st, f.i]);
        let pin = pinned(cpu);
        // The SFRs end in row 00 on an 8061, row 20 on an 8065 (the stack pointers).
        let last_sfr_row = pin.sp_regs >> 4;
        // An 8065 shows one of its four register banks; the changed bytes are tracked in bank 0.
        let rb = if kind == eec_emu::CpuKind::I8065 { self.reg_bank & 3 } else { 0 };
        let regs = self.machine.regs_in(rb);
        let changed = if rb == 0 { self.changed_regs() } else { [false; 256] };
        let hover = pal.hover;

        let header = h_flex()
            .h(px(theme::tok().row_dense))
            .font_family(theme::mono())
            .text_size(px(theme::tok().t_note))
            .text_color(muted)
            .child(div().w(px(28.)))
            .children((0..16usize).map(|c| div().id(("reg-col", c)).w(px(CELL_W)).text_center().child(format!("{c:X}")).tooltip(theme::gloss("cpu.col"))));

        let grid_rows = (0..16usize).map(|r| {
            h_flex()
                .h(px(theme::tok().row_dense))
                .font_family(theme::mono())
                .text_size(px(theme::tok().t_note))
                // The SFRs end in row 00: a rule under it marks the boundary.
                .when(r == last_sfr_row, |d| d.border_b_1().border_color(pal.border_strong))
                .child(div().id(("reg-row", r)).w(px(28.)).text_color(muted).child(if rb == 0 { format!("{:X}0", r) } else { format!("{rb:X}{r:X}0") }).tooltip(theme::gloss("cpu.row")))
                .children((0..16usize).map(|c| {
                    let a = r * 16 + c;
                    let cell = div()
                        .id(("reg", a))
                        .w(px(CELL_W))
                        .h_full()
                        .text_center()
                        .hover(|s| s.bg(hover))
                        .when(a < 2, |d| d.text_color(muted))
                        .when(changed[a], |d| d.text_color(pal.live).font_weight(FontWeight::SEMIBOLD))
                        .child(format!("{:02X}", regs[a]));
                    // The SFRs, the zero register and the stack pointer: definition, then address.
                    if rb > 0 {
                        return if a < 2 { cell.tooltip(theme::tip(glossary::with("cpu.zero", &format!("{rb:X}00-{rb:X}01")))) } else { cell };
                    }
                    match labels::sfr_name_for(kind, a) {
                        Some(_) => cell.tooltip(theme::tip(glossary::sfr_for(kind, a))),
                        None if a < 2 => cell.tooltip(theme::tip(glossary::with("cpu.zero", "00-01"))),
                        None if a == 0x10 || a == 0x11 => cell.tooltip(theme::tip(glossary::with("cpu.SP", "10-11"))),
                        None => cell,
                    }
                }))
        });

        // PC, SP, PSW, the flags and the states stay put; only the register grid scrolls.
        let pinned = v_flex()
            .flex_none()
            .px(px(theme::tok().pad_pane))
            .child(
                h_flex()
                    .pt_2()
                    .gap_4()
                    // The PC the disassembly marks (while running, both at the last re-centre).
                    .child(theme::kv_tip("cpu-pc", "PC", format!("{:04X}", crate::panels::disasm::shown_pc(self.running(), self.pc_mark, cpu.pc)), glossary::text("cpu.PC")))
                    .child(theme::kv_tip("cpu-sp", "SP", format!("{:04X}", pin.sp), glossary::text(keys(kind)[1])))
                    .children(pin.asp.map(|asp| theme::kv_tip("cpu-asp", "ASP", format!("{asp:04X}"), glossary::text("cpu65.ASP"))))
                    .child(theme::kv_tip("cpu-psw", "PSW", format!("{:04X}", pin.psw), glossary::text(keys(kind)[2]))),
            )
            .children(pin.banks.map(|(mb, rb)| {
                h_flex()
                    .gap_4()
                    .pt_1()
                    .child(theme::kv_tip("cpu-mb", "MB", format!("{mb:X}"), glossary::text("cpu65.MB")))
                    .child(theme::kv_tip("cpu-rb", "RB", format!("{rb}"), glossary::text("cpu65.RB")))
            }))
            .child(h_flex().gap_1().pt_1().children(flags.enumerate().map(|(i, (n, on))| {
                theme::chip(n, on).id(("flag", i)).tooltip(theme::tip(glossary::text(&format!("flag.{n}"))))
            })))
            .child(theme::kv_tip("cpu-states", "States", crate::panels::toolbar::group(cpu.states), glossary::text("cpu.States")).pt_1());
        let bank_choice = (kind == eec_emu::CpuKind::I8065).then(|| {
            let segments = (0..4).map(|b| theme::Segment::new(format!("RB{b}")).about(glossary::text("cpu65.Register bank"))).collect();
            h_flex().pt_1().child(theme::segmented("reg-bank", segments, Some(rb as usize), true, 36.0, _cx.listener(|this: &mut EecApp, ix: &usize, _, cx| {
                this.reg_bank = *ix as u8;
                cx.notify();
            })))
        });
        let body = panel
            .child(theme::probe(v_flex().child(theme::section_tip("Registers", "cpu-registers-tip", glossary::text("cpu.Registers"))), "cpu-registers"))
            .children(bank_choice)
            .child(header)
            .children(grid_rows)
            .child(
                h_flex()
                    .id("cpu-changed")
                    .gap_2()
                    .pt_1()
                    .text_size(px(theme::tok().t_note))
                    .text_color(muted)
                    .child(div().font_family(theme::mono()).text_color(pal.live).child("XX"))
                    .child("Changed")
                    .tooltip(theme::gloss("cpu.Changed")),
            )
            .overflow_y_scrollbar();
        let column = column.child(theme::probe(pinned, "cpu-pinned"));
        column.child(body).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{CHANGE_WINDOW, ChangeWindow, pinned};
    use std::time::{Duration, Instant};

    /// V2a: an 8065's CPU column shows SP at 20-21 and ASP at 22-23, and the PSW with MB = 8 and
    /// RB = 0 after reset (PSW 0x6000, HWREF §6-5.3.7); an 8061's SP stays at 10-11.
    #[test]
    fn cpu_column_on_an_8065() {
        let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
        if !corpus.is_dir() {
            return;
        }
        let rom = std::fs::read(corpus.join("CQAB1/roms/XDT2.BIN")).expect("XDT2 is in the corpus");
        let mut cpu = eec_emu::machine_with_rom(&rom).unwrap();
        cpu.bus.mem[0x20] = 0x34;
        cpu.bus.mem[0x21] = 0x12;
        cpu.bus.mem[0x22] = 0x78;
        cpu.bus.mem[0x23] = 0x56;
        let p = pinned(&cpu);
        assert_eq!((p.sp, p.sp_regs, p.asp, p.banks), (0x1234, 0x20, Some(0x5678), Some((8, 0))));
        assert_eq!(p.psw & 0x3F00, 8 << 10, "MB 8, RB 0 in the PSW");
        assert!(crate::labels::sfr_name_for(eec_emu::CpuKind::I8065, 0x23).is_some() && crate::labels::sfr_name_for(eec_emu::CpuKind::I8061, 0x23).is_none());
        let a9l = std::fs::read(corpus.join("GUFB/roms/A9L.bin")).expect("A9L is in the corpus");
        let p = pinned(&eec_emu::machine_with_rom(&a9l).unwrap());
        assert_eq!((p.sp_regs, p.asp, p.banks), (0x10, None, None));
    }

    /// L6: running, a byte is lit for the whole window after the one it changed in, and only
    /// then; nothing is lit before the first window closes or after a restart.
    #[test]
    fn bytes_light_for_the_window_after_they_change() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut regs = [0u8; 256];
        let mut w = ChangeWindow::default();
        w.track(at(0), &regs);
        regs[0x40] = 1;
        w.track(at(100), &regs);
        assert!(!w.changed()[0x40], "the first window is still open");
        w.track(at(CHANGE_WINDOW.as_millis() as u64), &regs);
        assert_eq!(w.changed().iter().filter(|c| **c).count(), 1);
        assert!(w.changed()[0x40]);
        // Unchanged through the next window: it goes out when that window closes, not before.
        w.track(at(400), &regs);
        assert!(w.changed()[0x40]);
        w.track(at(500), &regs);
        assert!(!w.changed()[0x40]);
        regs[0x41] = 7;
        w.track(at(750), &regs);
        assert!(w.changed()[0x41]);
        w.restart();
        assert!(!w.changed().iter().any(|c| *c));
    }
}
