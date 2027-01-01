//! EEC-V build plan V2a: the I/O expander's loopback rule (D7), the device windows and
//! data-bank-1 RAM (D8), the ROM-write log (X5) and the side-effect-free SFR peeks, on the
//! public banked images. The addresses come from the family notes in
//! `research/02-processors/8065/v2-groundwork/` (FACT rows cited per test).
//!
//! Images live in the research corpus. A test skips only when the corpus directory is absent;
//! with the corpus present, a missing image fails it (`common::required`).
mod common;

use eec_emu::bus65::{CONVERTER_CHANNELS, window_at, HostNote, LsiModel, Space, WindowKind, BANK1_RAM, EXPANDER_REFRESH_STATES};
use eec_emu::{machine_with_rom, Cpu, CpuKind, Event};

const BBS4: &str = "CDAN4/roms/BBS4.BIN";
const JJE1: &str = "CDAN6/roms/JJE1.BIN";
const XDT2: &str = "CQAB1/roms/XDT2.BIN";
const A4X2: &str = "CCAQA/roms/A4X2.BIN";
const NGIC9A5: &str = "NGIC9/roms/12AF_NGIC9A5.256k.bin";
const CBR2: &str = "RZAU1/roms/CBR2.bin";
const MPON: &str = "RZASA/roms/MPON_200601b3b2.bin";

fn machine(rel: &str) -> Option<Cpu> {
    let rom = common::required(rel)?;
    let cpu = machine_with_rom(&rom).unwrap_or_else(|e| panic!("{rel}: {e}"));
    assert_eq!(cpu.kind(), CpuKind::I8065, "{rel} must load as an 8065 image");
    Some(cpu)
}

/// Steps until the next instruction is `bank:pc`, with no illegal opcode on the way; returns the
/// steps taken and whether `via` (bank, pc) was executed before it.
fn run_to(cpu: &mut Cpu, bank: u8, pc: u16, via: Option<(u8, u16)>, limit: u64, rel: &str) -> (u64, bool) {
    let mut seen = via.is_none();
    for n in 0..limit {
        if cpu.pc == pc && cpu.fetch_bank() == bank {
            return (n, seen);
        }
        if via == Some((cpu.fetch_bank(), cpu.pc)) {
            seen = true;
        }
        let ev = cpu.step();
        assert!(!matches!(ev, Event::Illegal { .. }), "{rel}: illegal opcode {ev:?} before {bank:x}:{pc:04x}");
        let x = cpu.bus.x65.as_deref().unwrap();
        assert_eq!(x.stats.first_bad_fetch, None, "{rel}: a fetch outside the code before {bank:x}:{pc:04x}");
    }
    panic!("{rel}: {bank:x}:{pc:04x} not reached in {limit} steps (now at {:x}:{:04x})", cpu.fetch_bank(), cpu.pc);
}

/// H1-H3 (README §f.1, CDAN4-67): the rule answers every traced LSI A check; LSI D echoes the
/// low 7 bits of LSO D (Hx-D); B and C read 0.
#[test]
fn loopback_meets_every_traced_lsi_check() {
    let a = |lso: u8| LsiModel::Loopback.inputs([lso, 0x55, 0xAA, 0x0C], &NO_CONVERTER)[0];
    // H1: the tick loopback.
    assert_eq!(a(0xE4), 0x64);
    // H2: 0xE5 gives low 7 bits 0x65; code|0x40 gives code|0xC0; 0xE7 gives 0x67; 0xE1 gives 0xE1.
    assert_eq!(a(0xE5) & 0x7F, 0x65);
    for code in 0..0x40u8 {
        assert_eq!(a(code | 0x40), code | 0xC0, "code {code:#04x}");
    }
    assert_eq!(a(0xE7), 0x67);
    assert_eq!(a(0xE1), 0xE1);
    assert_eq!(&LsiModel::Loopback.inputs([0xE4, 0x55, 0xAA, 0x0C], &NO_CONVERTER)[1..], &[0, 0, 0x0C]);
    // Hx-D and NGIC9's expander check (8:D153: LSO A = 0x70, LSO D = 0x10, both read back in
    // their low 7 bits).
    let i = LsiModel::Loopback.inputs([0x70, 0, 0, 0x10], &NO_CONVERTER);
    assert_eq!((i[0] & 0x7F, i[3] & 0x7F), (0x70, 0x10));
    assert_eq!(LsiModel::Loopback.inputs([0, 0, 0, 0x90], &NO_CONVERTER)[3], 0x10);
    // Hx-AD (ATAFF-v4r §2): a converter start 0x40 | ch is done at once (A = 0xC0 | ch) and
    // C:B carry the channel's value; the MAF re-read 0xE1 reads channel 1; other commands 0.
    let mut conv = NO_CONVERTER;
    (conv[1], conv[2]) = (0x12C0, 0xABCD);
    assert_eq!(LsiModel::Loopback.inputs([0x42, 0, 0, 0], &conv), [0xC2, 0xCD, 0xAB, 0]);
    assert_eq!(LsiModel::Loopback.inputs([0x41, 0, 0, 0], &conv), [0xC1, 0xC0, 0x12, 0]);
    assert_eq!(LsiModel::Loopback.inputs([0xE1, 0, 0, 0], &conv), [0xE1, 0xC0, 0x12, 0]);
    assert_eq!(LsiModel::Loopback.inputs([0xE4, 0, 0, 0], &conv)[1..3], [0, 0]);
    // The names round-trip.
    for m in [LsiModel::Loopback, LsiModel::EchoA, LsiModel::Fixed([0xFF, 0, 0x7F, 1])] {
        assert_eq!(LsiModel::parse(&m.name()), Ok(m));
    }
    assert!(LsiModel::parse("fixed:FF,FF").is_err() && LsiModel::parse("chip").is_err());
}

/// On a machine the rule is the default, and an LSO write reaches LSI at the next expander
/// refresh, not at once.
#[test]
fn an_lso_write_reaches_lsi_at_the_next_refresh() {
    let Some(mut cpu) = machine(BBS4) else { return };
    assert_eq!(cpu.bus.x65.as_deref().unwrap().lsi_model(), LsiModel::Loopback);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().log.first(), Some(&HostNote::Lsi(LsiModel::Loopback)));
    cpu.bus.write65(0x15, 0xE4, Space::Data);
    let before = cpu.bus.read65(0x15, Space::Data);
    assert_ne!(before, 0x64, "not before the shift has run");
    for _ in 0..EXPANDER_REFRESH_STATES {
        cpu.tick_halted(1);
    }
    assert_eq!(cpu.bus.read65(0x15, Space::Data), 0x64);
}

/// V2a's goal: with the watchdog off, each family's reference image runs from reset past its
/// boot expander checks to the first EI that leaves I set (README §"First EI"), with no illegal
/// opcode and no fetch outside the code; the CDAN and CQAB1 boot loopback is 8:21C6, NGIC's
/// 8:21F3.
#[test]
fn banked_images_pass_the_boot_expander_checks() {
    let cases: [(&str, u16, Option<u16>); 7] = [
        (BBS4, 0x23FF, Some(0x21C6)),
        (JJE1, 0x23FF, Some(0x21C6)),
        (XDT2, 0x23DC, Some(0x21C6)),
        (NGIC9A5, 0x24FA, Some(0x21F3)),
        (CBR2, 0x2384, None),
        (MPON, 0x2384, None),
        (A4X2, 0x2281, None),
    ];
    for (rel, ei, loopback) in cases {
        let Some(mut cpu) = machine(rel) else { return };
        cpu.bus.periph.watchdog_enabled = false;
        let (steps, seen) = run_to(&mut cpu, 8, ei, loopback.map(|a| (8, a)), 20_000_000, rel);
        eprintln!("{rel}: first EI 8:{ei:04X} after {steps} steps, {} expander reads", cpu.bus.x65.as_deref().unwrap().stats.lsi_reads);
        assert!(seen, "{rel}: the boot loopback 8:{:04X} was not run", loopback.unwrap());
        assert!(!cpu.f.i, "{rel}: interrupts enabled before the first EI");
    }
}

/// NGIC9's EEPROM poll at 8:F3F2 spins with interrupts off on 0x0C8A bit 3 (H13,
/// `research/06-diagnostics/pats.md:114`): the window's default 0x00 lets it out at once.
#[test]
fn ngic_passes_the_eeprom_poll() {
    let Some(mut cpu) = machine(NGIC9A5) else { return };
    cpu.bus.periph.watchdog_enabled = false;
    run_to(&mut cpu, 8, 0xF3F2, None, 20_000_000, NGIC9A5);
    for n in 0..100 {
        if !(cpu.fetch_bank() == 8 && (0xF3F2..0xF400).contains(&cpu.pc)) {
            assert!(cpu.bus.x65.as_deref().unwrap().stats.windows.keys().any(|&(a, w)| a == 0x0C8A && !w), "the poll read 0x0C8A");
            return;
        }
        assert!(!matches!(cpu.step(), Event::Illegal { .. }), "illegal opcode at step {n}");
    }
    panic!("still in the EEPROM poll after 100 instructions (at 8:{:04X})", cpu.pc);
}

/// C5 (README §f.2, RZASA-h1-2, -h1-5): data-bank-1 RAM kept by the content rule carries RZASA's
/// boot through 9:2128 on the RAM path. The init table writes 0x01 to 0xF310 (the file holds
/// 0xFF there), so 9:2128 takes the bit-0 arm, its DIVW overflows and sets V, and 0xFFFF is
/// stored to 0xF2F8. The first boot expander frame (8:221C `scall 243a`) then sends D = 0x7A
/// (CBR2) and 0x64 (MPON) and C = 0x02. The trace's D = 0x08 and C = 0x00 (RZASA-h1-7, -h1-8) read
/// 9:21B7 `a3,cf,8e,00,3a` as a short index (`[Rce-72]`, 1:AC1C); its mode byte 0xCF is odd, so it
/// is a long index (`[Rce+008E]`, 1:AD1C = 0xA4CB in CBR2), as the notes' own rule says (FACT,
/// bytes re-read; the build plan's V2a note records the correction).
#[test]
fn rzasa_first_frame_follows_bank1_ram() {
    for (rel, d) in [(CBR2, 0x7A), (MPON, 0x64)] {
        let Some(mut cpu) = machine(rel) else { return };
        assert!(cpu.bus.x65.as_deref().unwrap().bank1_ram.is_some(), "{rel}: bank 1 is 0xFF over {BANK1_RAM:04X?}");
        cpu.bus.periph.watchdog_enabled = false;
        // 8:221C `scall 243a` sends the frame (A, then D, C, B, then A again); LSO D and C hold
        // its D and C bytes once it returns.
        run_to(&mut cpu, 8, 0x221C, None, 20_000_000, rel);
        run_to(&mut cpu, 8, 0x221E, None, 100_000, rel);
        let x = cpu.bus.x65.as_deref().unwrap();
        let ram = x.bank1_ram.as_ref().unwrap();
        let at = |a: u16| ram[(a - BANK1_RAM.start()) as usize];
        assert_eq!(at(0xF310), 0x01, "{rel}: the init table's write kept");
        assert_eq!((at(0xF2F8), at(0xF2F9)), (0xFF, 0xFF), "{rel}: DIVW set V");
        assert_eq!((x.lso_exp[3], x.lso_exp[2], x.lso_exp[1]), (d, 0x02, 0x24), "{rel}: the frame's D, C and B");
        assert!(x.log.iter().any(|n| matches!(n, HostNote::Bank1RamWritten { .. })), "{rel}: the boot wrote bank-1 RAM");
    }
}

/// D8: CDAN4, CDAN6 and CQAB1 hold code or data at 1:F000-F4FF, so the rule keeps no RAM there.
#[test]
fn the_bank1_ram_rule_follows_the_image() {
    for (rel, ram) in [(BBS4, false), (JJE1, false), (XDT2, false), (CBR2, true), (MPON, true), (NGIC9A5, true), (A4X2, true)] {
        let Some(cpu) = machine(rel) else { return };
        assert_eq!(cpu.bus.x65.as_deref().unwrap().bank1_ram.is_some(), ram, "{rel}");
    }
}

/// H6: 1:E002 does not keep a write (a writable 0xE002 makes the background call RAM at
/// 0x1F1C); the write is in the ROM-write log by bank and address.
#[test]
fn e002_keeps_no_write() {
    let Some(mut cpu) = machine(BBS4) else { return };
    cpu.bus.write65(0x0A, 0x10, Space::Data); // memory expansion on
    cpu.bus.write65(0x11, 0x01, Space::Data); // data bank 1
    let before = cpu.bus.read65(0xE002, Space::Data);
    cpu.bus.write65(0xE002, before ^ 0xFF, Space::Data);
    assert_eq!(cpu.bus.read65(0xE002, Space::Data), before);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.rom_write_log.get(&(1, 0xE002)), Some(&1));
}

/// X5: every ROM write is counted by (bank, address), whichever bank the data space selects.
#[test]
fn rom_writes_are_logged_by_bank_and_address() {
    let Some(mut cpu) = machine(XDT2) else { return };
    cpu.bus.write65(0x3000, 1, Space::Data); // expansion off: bank 8
    cpu.bus.write65(0x0A, 0x10, Space::Data);
    cpu.bus.write65(0x11, 0x01, Space::Data);
    cpu.bus.write65(0x3000, 2, Space::Data);
    cpu.bus.write65(0x3000, 3, Space::Data);
    let s = &cpu.bus.x65.as_deref().unwrap().stats;
    assert_eq!((s.rom_write_log.get(&(8, 0x3000)), s.rom_write_log.get(&(1, 0x3000)), s.rom_writes), (Some(&1), Some(&2), 3));
    assert_eq!(s.last_rom_write, Some((1, 0x3000, 3)));
}

/// D8: the device windows read the host default and count every access; a write there does
/// not come back (DUCE and HLOS keep theirs until V2g); 0x1F1C and 0x0D01 stay RAM.
#[test]
fn device_windows_read_the_default_and_count() {
    let Some(mut cpu) = machine(NGIC9A5) else { return };
    for a in [0x0C00u16, 0x0C8A, 0x0C9F, 0x0F00, 0x0F01, 0x0F3F, 0x1F00, 0x1FFF] {
        cpu.bus.write65(a, 0x5A, Space::Data);
        assert_eq!(cpu.bus.read65(a, Space::Data), 0x00, "{a:04X}");
        assert_eq!(cpu.bus.peek65(8, a), 0x00, "{a:04X} peek");
        let w = &cpu.bus.x65.as_deref().unwrap().stats.windows;
        assert_eq!((w.get(&(a, true)), w.get(&(a, false))), (Some(&1), Some(&1)), "{a:04X}");
    }
    assert_eq!((window_at(0x0F3F), window_at(0x0F40)), (Some(WindowKind::Companion), Some(WindowKind::DuceHlos)));
    cpu.bus.write65(0x0F61, 0x29, Space::Data);
    assert_eq!(cpu.bus.read65(0x0F61, Space::Data), 0x29, "DUCE and HLOS keep their writes until V2g");
    for a in [0x1F1Cu16, 0x0D01, 0x0CA0, 0x0EFF, 0x0F80] {
        assert_eq!(window_at(a), None, "{a:04X}");
        cpu.bus.write65(a, 0x77, Space::Data);
        assert_eq!(cpu.bus.read65(a, Space::Data), 0x77, "{a:04X} is RAM");
    }
}

/// A peek of an SFR returns what a CPU read would, without its side effects: every SFR below
/// 0x24 but 0x05 (a read services the watchdog), 0x0D (a read pops the HSI FIFO) and 0x1B (a
/// read clears the watchdog-reset flag), checked before and after a run.
#[test]
fn peek_equals_read_below_0x24() {
    let Some(mut cpu) = machine(CBR2) else { return };
    cpu.bus.periph.watchdog_enabled = false;
    for round in 0..2 {
        for a in (0x00u8..0x24).filter(|a| ![0x05, 0x0D, 0x1B].contains(a)) {
            let peek = cpu.bus.peek65(8, a as u16);
            assert_eq!(cpu.bus.read65(a as u16, Space::Data), peek, "SFR {a:02X}, round {round}");
        }
        for _ in 0..200_000 {
            cpu.step();
        }
    }
    // The three with side effects still peek their value.
    let flag = cpu.bus.peek65(8, 0x1B);
    assert_eq!(cpu.bus.read65(0x1B, Space::Data), flag);
}

// ------------------------------------------------------------------------- V2b: interrupts

const CODE: u16 = 0x2100;

/// The vector of priority `p`: 0x3000 + 0x10p in bank 8, 0x3800 + 0x10p in bank 1.
fn handler(bank: u8, p: u8) -> u16 {
    if bank == 1 { 0x3800 + 0x10 * p as u16 } else { 0x3000 + 0x10 * p as u16 }
}

/// A synthetic [1, 8] image: the bank-8 stub runs nop; di; ljmp 2100, where `code` is (in both
/// banks); every vector points at its handler, and each handler is `handler_code`.
fn irq_machine(code: &[u8], handler_code: &[u8]) -> Cpu {
    let img = irq_image(code, handler_code);
    // The bank-1 header stays valid: its vectors at 1:2010 overwrite nothing at 1:2000-2003.
    let mut cpu = machine_with_rom(&img).unwrap();
    assert_eq!(cpu.kind(), CpuKind::I8065);
    for _ in 0..3 {
        cpu.step();
    }
    assert_eq!(cpu.pc, CODE);
    cpu.bus.mem[0x20] = 0x00; // SP = 0x0200, on chip
    cpu.bus.mem[0x21] = 0x02;
    cpu
}

/// The image [`irq_machine`] runs.
fn irq_image(code: &[u8], handler_code: &[u8]) -> Vec<u8> {
    let mut img = vec![0xFFu8; 0x1C000];
    let (b1, b8) = img.split_at_mut(0xE000);
    b1[..4].copy_from_slice(&[0x27, 0xFE, 0x0C, 0x20]);
    b8[..5].copy_from_slice(&[0xFF, 0xFA, 0xE7, 0xFB, 0x00]);
    let at = |a: u16| a as usize - 0x2000;
    for (bank, mem) in [(1u8, &mut *b1), (8, &mut *b8)] {
        mem[at(CODE)..at(CODE) + code.len()].copy_from_slice(code);
        for p in 0..40u8 {
            let h = handler(bank, p);
            mem[at(0x2010 + 2 * p as u16)..][..2].copy_from_slice(&h.to_le_bytes());
            mem[at(h)..at(h) + handler_code.len()].copy_from_slice(handler_code);
        }
    }
    img
}

fn raise(cpu: &mut Cpu, ps: &[u8]) {
    let irq = &mut cpu.bus.x65.as_deref_mut().unwrap().irq;
    for &p in ps {
        irq.raise(p);
        irq.mask |= 1 << p;
    }
}

fn sp(cpu: &Cpu) -> u16 {
    cpu.bus.mem[0x20] as u16 | (cpu.bus.mem[0x21] as u16) << 8
}

fn taken(ev: Event) -> Option<u8> {
    match ev {
        Event::Interrupt { bit, .. } => Some(bit),
        _ => None,
    }
}

/// Steps `n` instructions and returns which of them ended in an interrupt entry.
fn steps(cpu: &mut Cpu, n: usize) -> Vec<Option<u8>> {
    (0..n).map(|_| taken(cpu.step())).collect()
}

const NOP: u8 = 0xFF;
const EI: u8 = 0xFB;
const DI: u8 = 0xFA;

/// H10 (RZASA-76, the CBR2 window 8:304E ei; nop; di): EI itself takes no interrupt, the
/// instruction after it does.
#[test]
fn ei_then_one_instruction() {
    let mut cpu = irq_machine(&[EI, NOP, DI, NOP], &[NOP]);
    raise(&mut cpu, &[31]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(31)]);
    // The CBR2 pattern with the source raised only after the NOP: the DI shuts the window.
    let mut cpu = irq_machine(&[EI, NOP, DI, NOP], &[NOP]);
    assert_eq!(steps(&mut cpu, 2), [None, None]);
    raise(&mut cpu, &[31]);
    assert_eq!(steps(&mut cpu, 2), [None, None], "DI takes effect at once");
}

/// Entry (HWREF 6-5.15.1): PC pushed on SP, PSW.I cleared, the pending bit cleared, the count.
#[test]
fn entry_pushes_pc_on_sp_and_clears_i() {
    let mut cpu = irq_machine(&[EI, NOP, NOP], &[NOP]);
    raise(&mut cpu, &[30]);
    cpu.step();
    let states = cpu.states;
    let ev = cpu.step();
    assert_eq!(ev, Event::Interrupt { bit: 30, vector: handler(8, 30) });
    assert_eq!((cpu.pc, sp(&cpu), cpu.f.i), (handler(8, 30), 0x01FE, false));
    assert_eq!(cpu.bus.mem[0x1FE] as u16 | (cpu.bus.mem[0x1FF] as u16) << 8, CODE + 2, "the return address");
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.irq.pending >> 30 & 1, x.stats.interrupts[30]), (0, 1));
    assert!(cpu.states - states >= 21, "the entry's 21 states (stack on chip)");
}

/// The vector comes from the current program bank.
#[test]
fn vector_is_in_the_current_program_bank() {
    let mut cpu = irq_machine(&[EI, NOP, NOP], &[NOP]);
    {
        let x = cpu.bus.x65.as_deref_mut().unwrap();
        x.expand = true;
        x.fetch_bank = 1;
    }
    raise(&mut cpu, &[30]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(30)]);
    assert_eq!((cpu.fetch_bank(), cpu.pc), (1, handler(1, 30)));
}

/// Priority is fixed, 0 highest.
#[test]
fn priority_is_fixed_0_highest() {
    let mut cpu = irq_machine(&[EI, NOP, NOP], &[NOP]);
    raise(&mut cpu, &[39, 30, 17, 5]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(5)]);
}

/// No in-service level: a handler that sets I again takes a lower priority at once.
#[test]
fn no_in_service_level() {
    let mut cpu = irq_machine(&[EI, NOP, NOP], &[EI, NOP, NOP]);
    raise(&mut cpu, &[30, 39]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(30)]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(39)], "p39 inside p30's handler");
}

/// RETEI is RET + EI: one instruction runs before the next interrupt.
#[test]
fn retei_then_one_instruction() {
    let mut cpu = irq_machine(&[EI, NOP, NOP, NOP], &[0xF1]);
    raise(&mut cpu, &[30, 31]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(30)]);
    assert_eq!(steps(&mut cpu, 2), [None, Some(31)], "RETEI, then one instruction, then p31");
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.retei, 1);
}

/// With I set and a source pending: steps `code` and reports which steps ended in an entry.
fn holdoff(code: &[u8], n: usize, setup: impl FnOnce(&mut Cpu)) -> Vec<Option<u8>> {
    let mut cpu = irq_machine(code, &[NOP]);
    setup(&mut cpu);
    cpu.f.i = true;
    raise(&mut cpu, &[30]);
    steps(&mut cpu, n)
}

/// POP, PUSHP, POPP and RET take no interrupt, nor does the instruction after.
#[test]
fn pop_pushp_popp_ret_hold_off_and_the_next() {
    let both = [None, None, Some(30)];
    assert_eq!(holdoff(&[0xF2, NOP, NOP], 3, |_| {}), both, "PUSHP");
    assert_eq!(holdoff(&[0xCC, 0x40, NOP, NOP], 3, |_| {}), both, "POP R40");
    // POPP of a PSW with I set (0xE000: I, MB 8).
    let popp = |c: &mut Cpu| {
        c.bus.mem[0x20] = 0xFE;
        c.bus.mem[0x21] = 0x01;
        c.bus.mem[0x1FE] = 0x00;
        c.bus.mem[0x1FF] = 0xE0;
    };
    assert_eq!(holdoff(&[0xF3, NOP, NOP], 3, popp), both, "POPP, with no DI before it");
    // RET to the NOP after it.
    let ret = |c: &mut Cpu| {
        c.bus.mem[0x20] = 0xFE;
        c.bus.mem[0x21] = 0x01;
        c.bus.mem[0x1FE..0x200].copy_from_slice(&(CODE + 1).to_le_bytes());
    };
    assert_eq!(holdoff(&[0xF0, NOP, NOP], 3, ret), both, "RET");
    // A plain instruction holds nothing off.
    assert_eq!(holdoff(&[NOP, NOP], 1, |_| {}), [Some(30)]);
}

/// A ROMBANK-prefixed instruction takes no interrupt, nor the instruction after.
#[test]
fn rombank_holds_off_and_the_next() {
    assert_eq!(holdoff(&[0x10, 0x08, 0xA0, 0x40, 0x42, NOP, NOP], 3, |_| {}), [None, None, Some(30)]);
}

/// A ROMBANK-prefixed SCALL: none during it, nor the instruction after (at its target).
#[test]
fn rombank_call_holdoff() {
    // 2100: rombank 8; scall 2104 (disp 0); 2104: nop; nop.
    assert_eq!(holdoff(&[0x10, 0x08, 0x28, 0x00, NOP, NOP], 3, |_| {}), [None, None, Some(30)]);
}

/// An ALT- or SIGND-prefixed instruction takes no interrupt; the one after it may.
#[test]
fn alt_prefixed_instruction_holds_off() {
    // ALT PUSH R40 (fe c8 40), then a NOP.
    assert_eq!(holdoff(&[0xFE, 0xC8, 0x40, NOP], 2, |_| {}), [None, Some(30)], "ALT");
    // SIGND ML2W R40,R42 (fe 6c 42 40), then a NOP.
    assert_eq!(holdoff(&[0xFE, 0x6C, 0x42, 0x40, NOP], 2, |_| {}), [None, Some(30)], "SIGND");
}

/// A word read of the master timer (0x06) takes no interrupt, nor the instruction after (the
/// `ldb R13; ldw R6; cmpb R13` retry idiom).
#[test]
fn timer_low_word_read_holdoff() {
    assert_eq!(holdoff(&[0xA0, 0x06, 0x40, NOP, NOP], 3, |_| {}), [None, None, Some(30)]);
    // A byte read of 0x06 is not the idiom's word read.
    assert_eq!(holdoff(&[0xB0, 0x06, 0x40, NOP], 1, |_| {}), [Some(30)]);
}

/// DI takes effect at once (no DI;NOP as on the 8061), and POPP needs no DI before it.
#[test]
fn di_is_immediate_and_popp_needs_no_di() {
    assert_eq!(holdoff(&[DI, NOP, NOP], 3, |_| {}), [None, None, None]);
}

/// Reset leaves pending and mask as they were (HWREF: indeterminate; the ROMs clear them).
#[test]
fn pending_and_mask_survive_reset() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    raise(&mut cpu, &[30, 17]);
    let before = cpu.bus.x65.as_deref().unwrap().irq;
    cpu.reset();
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq, before);
}

/// H9: a byte read of 0x10 returns the low byte; the pairs read as words and take a
/// sign-extended byte write. Byte 0x18 reads the HSO output state (HWREF Table 6-5), not RAM.
#[test]
fn byte_reads_of_0x10_and_0x18_give_the_low_byte() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65w(0x10, 0x1234, Space::Data);
    assert_eq!((cpu.bus.read65(0x10, Space::Data), cpu.bus.read65w(0x10, Space::Data)), (0x34, 0x1234));
    cpu.bus.mem[0x18] = 0x56;
    cpu.bus.periph.hso_pins = 0x1_A5;
    assert_eq!(cpu.bus.read65(0x18, Space::Data), 0xA5, "the HSO pins 0-7, not the RAM byte");
    assert_eq!(cpu.bus.read65w(0x18, Space::Data) & 0xFF, 0xA5);
    cpu.bus.write65(0x16, 0x80, Space::Data);
    assert_eq!(cpu.bus.read65w(0x16, Space::Data), 0xFF80, "sign-extended");
    cpu.bus.write65(0x09, 0x06, Space::Data);
    let irq = cpu.bus.x65.as_deref().unwrap().irq;
    assert_eq!((irq.pending >> 16 & 0xFF, irq.mask >> 24 & 0xFFFF), (0x06, 0xFF80));
}

/// IOS (0x0A): bit 4 (memory expansion) is the only writable bit.
#[test]
fn ios_bit4_is_the_only_writable_bit() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    let idle = cpu.bus.read65(0x0A, Space::Data);
    cpu.bus.write65(0x0A, 0xFF, Space::Data);
    assert_eq!(cpu.bus.read65(0x0A, Space::Data), idle | 0x10);
    cpu.bus.write65(0x0A, 0x00, Space::Data);
    assert_eq!(cpu.bus.read65(0x0A, Space::Data), idle & !0x10);
}

/// C24: b5 and b6 read 1 at idle (the real modules' 0x68).
#[test]
fn ios_b5_b6_idle_high() {
    let cpu = irq_machine(&[NOP], &[NOP]);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x60, 0x60);
}

/// The health verdict reads the 8065's own interrupt counts; on an 8061 it is the regression
/// test's (tests/eec_iv_regression.rs) list.
#[test]
fn the_health_verdict_reads_by_kind() {
    let mut cpu = irq_machine(&[EI, NOP, NOP], &[NOP]);
    assert!(eec_emu::health::verdict(&cpu).contains(&"no-interrupts"));
    raise(&mut cpu, &[30]);
    steps(&mut cpu, 2);
    assert!(!eec_emu::health::verdict(&cpu).contains(&"no-interrupts"));
    let Some(a9l) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&a9l).unwrap();
    for _ in 0..2_000_000 {
        cpu.step();
    }
    assert_eq!(eec_emu::health::verdict(&cpu), Vec::<&str>::new(), "A9L runs healthy for 2M instructions");
}

// ------------------------------------------------------------------------- V2d: the clock

/// The master I/O timer counts once per 32 states, 24 bits wide (HWREF Fig 6-34).
#[test]
fn master_timer_counts_every_32_states_to_24_bits() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    let x = cpu.bus.x65.as_deref_mut().unwrap();
    let t0 = x.master_timer();
    x.timer_states += 32 * 100;
    assert_eq!(x.master_timer().wrapping_sub(t0) & 0xFF_FFFF, 100);
    x.timer_states = 32 * 0x00FF_FFFF;
    assert_eq!(x.master_timer(), 0xFF_FFFF);
    x.timer_states += 32;
    assert_eq!(x.master_timer(), 0, "24 bits: it wraps");
}

/// Word 0x06 is the low 16 bits and byte 0x13 the high 8 of the one timer.
#[test]
fn word_06_and_byte_13_read_one_timer() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.x65.as_deref_mut().unwrap().timer_states = 32 * 0x12_3456;
    assert_eq!(cpu.bus.read65w(0x06, Space::Data), 0x3456);
    assert_eq!(cpu.bus.read65(0x13, Space::Data), 0x12);
    assert_eq!(cpu.bus.peek65(8, 0x06), 0x56);
    cpu.tick_halted(32 * 0x10);
    assert_eq!(cpu.bus.read65w(0x06, Space::Data), 0x3466, "the clock runs on");
}

/// D3 (M4's Crash{Halt}): a halted CPU's clock still runs, so a running watchdog it does not
/// service resets it.
#[test]
fn watchdog_ticks_when_the_cpu_is_halted_but_clocked() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x05, 0, Space::Data); // the first write starts the watchdog
    let mut reset = None;
    for n in 0..200 {
        if cpu.tick_halted(1024) == Event::WatchdogReset {
            reset = Some(n);
            break;
        }
    }
    let n = reset.expect("the watchdog fired");
    assert!((120..=129).contains(&n), "after 122,880-131,072 states (HWREF Table 6-8): {n} x 1024");
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x40, 0x40, "the watchdog-reset flag");
}

/// An unpowered module's timer and watchdog stand still (`Cpu::idle`): no count, no reset.
#[test]
fn watchdog_stops_when_unpowered() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x05, 0, Space::Data);
    let t0 = cpu.bus.x65.as_deref().unwrap().master_timer();
    let resets = cpu.stats.watchdog_resets;
    for _ in 0..1000 {
        cpu.idle(1024);
    }
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.master_timer(), cpu.stats.watchdog_resets), (t0, resets));
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x40, 0);
}

/// The alternate timer counts with the master timer and raises priority 23 when it overflows.
#[test]
fn alternate_timer_overflow_raises_its_source() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.x65.as_deref_mut().unwrap().alt_timer = 0xFFFE;
    cpu.tick_halted(32);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending >> 23 & 1, 0);
    cpu.tick_halted(32);
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.alt_timer, x.irq.pending >> 23 & 1), (0, 1));
}

/// The 8065's external terms: an indexed operand at 0x0400 or above costs 5 states more than
/// one on chip (SM ch. 3, V2-R item 11).
#[test]
fn an_external_operand_costs_five_more_states() {
    // ldb R40,[R30+0] with R30 on chip (0x0200), then with R30 external (0x0800).
    let run = |ptr: u16| {
        let mut cpu = irq_machine(&[0xB3, 0x30, 0x00, 0x00, 0x40], &[NOP]);
        cpu.bus.mem[0x30..0x32].copy_from_slice(&ptr.to_le_bytes());
        let s = cpu.states;
        cpu.step();
        cpu.states - s
    };
    assert_eq!(run(0x0800) - run(0x0200), 5);
}

/// A session over the repository's ledgers, with `rel` loaded from its real path (so the ledger
/// beside it or the library's applies).
fn session_with(rel: &str) -> Option<eec_emu::session::Session> {
    use eec_emu::session::{Command, Session};
    let bytes = common::required(rel)?;
    let reg = eec_emu::ledger::Registry::load_dir(&common::corpus()).unwrap_or_else(|r| panic!("{r:?}"));
    let mut s = Session::with_registry((reg).clone());
    s.execute(Command::Load { path: common::corpus().join(rel).display().to_string(), image: bytes, layout: None }).unwrap();
    Some(s)
}

/// V2d: P3M's ledger sets the odd word-direct rule to "ignored" (the module's own logs) and its
/// 18 MHz crystal; both survive a reset.
#[test]
fn p3m_runs_with_its_ledgers_a0_rule() {
    use eec_emu::bus65::WordDirectA0;
    use eec_emu::session::Command;
    let Some(mut s) = session_with("P3MA/roms/P3M.bin") else { return };
    let check = |s: &eec_emu::session::Session| {
        let cpu = s.cpu().unwrap();
        assert_eq!((cpu.bus.x65.as_deref().unwrap().word_direct_a0, cpu.states_per_second()), (WordDirectA0::IgnoredEvenBank, 6_000_000));
    };
    check(&s);
    s.execute(Command::Reset).unwrap();
    check(&s);
}

/// V2d (D6): W4D2's ledger gives its 18 MHz crystal, so the session runs it at 6,000,000 states
/// per second and a PIP generator for 1500 rpm has the period 1500 rpm has at that rate.
#[test]
fn w4d2_runs_at_six_million() {
    use eec_emu::session::{Command, Value};
    let Some(mut s) = session_with("CZAW0-8c36ca25/roms/W4D2.bin") else { return };
    assert_eq!(s.cpu().unwrap().states_per_second(), 6_000_000);
    let out = s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(4) }).unwrap();
    // 1500 rpm x 4 PIPs = 100 Hz: half a period is 30,000 states at 6 MHz (25,000 at 5 MHz).
    assert_eq!(out.get("half_period_states").and_then(Value::as_i64), Some(30_000));
}

// ------------------------------------------------------------------------- V2e: the HSO CAM

use eec_emu::periph65::{hso_priority, Cam65, CAM_SLOTS};

/// Loads `cmd` at `time` through the SFRs, as the ROMs do (time word 0x0E, then command 0x0D).
fn hso(cpu: &mut Cpu, time: u16, cmd: u8) {
    cpu.bus.write65w(0x0E, time, Space::Data);
    cpu.bus.write65(0x0D, cmd, Space::Data);
}

/// Runs the clock until the master timer's low word is `t` (and one count past).
fn clock_to(cpu: &mut Cpu, t: u16) {
    for _ in 0..0x20000 {
        if cpu.bus.x65.as_deref().unwrap().master_timer() as u16 == t.wrapping_add(1) {
            return;
        }
        cpu.tick_halted(32);
    }
    panic!("timer never reached {t:04x}");
}

#[test]
fn cam_has_30_usable_slots() {
    let mut c = Cam65::default();
    for i in 0..CAM_SLOTS + 1 {
        c.write_command(i as u8);
    }
    c.load();
    assert_eq!((c.used(), c.full(), c.hold.is_some()), (30, true, true), "30 slots, the 31st waits in the buffer");
}

/// T (bit 7) raises the code's priority: 0x96 raises p30, 0x16 does not.
#[test]
fn t_bit_raises_the_codes_priority() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hso(&mut cpu, 0x0040, 0x16);
    hso(&mut cpu, 0x0050, 0x96);
    clock_to(&mut cpu, 0x0045);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending >> 30 & 1, 0, "0x16 raised nothing");
    clock_to(&mut cpu, 0x0050);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending >> 30 & 1, 1, "0x96 raised p30");
    assert_eq!(cpu.bus.periph.hso_fired, 2, "both executed and logged");
}

/// The boot reservation writes command = slot number with no T (0x11, 0x13, 0x15, 0x17,
/// CDAN6-53): nothing pending.
#[test]
fn boot_reservation_codes_without_t_leave_pending_clear() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    for (i, cmd) in [0x11u8, 0x13, 0x15, 0x17].into_iter().enumerate() {
        hso(&mut cpu, 0x0020 + i as u16, cmd);
    }
    clock_to(&mut cpu, 0x0030);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending, 0);
}

/// An injector start 0xA0+n (S/R and T) raises pn and sets pin n; 0x20+n raises nothing.
#[test]
fn an_a0_plus_n_start_raises_p_n() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hso(&mut cpu, 0x0040, 0xA3);
    hso(&mut cpu, 0x0040, 0x24);
    clock_to(&mut cpu, 0x0040);
    let p = cpu.bus.x65.as_deref().unwrap().irq.pending;
    assert_eq!((p >> 3 & 1, p >> 4 & 1), (1, 0));
    assert_eq!(cpu.bus.periph.hso_pins & 0x18, 0x18, "both pins set (bit 5)");
    assert_eq!(hso_priority(0x09), 9, "CCAQA's 0x89 raises p9");
}

/// C4's default: T also raises the priority of codes 0x10-0x15 (24-29) as they do their function.
#[test]
fn c4_t_on_0x10_to_0x15_as_logged() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hso(&mut cpu, 0x0040, 0x90);
    hso(&mut cpu, 0x0040, 0xB2);
    clock_to(&mut cpu, 0x0040);
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.irq.pending >> 24 & 1, x.irq.pending >> 26 & 1), (1, 1));
    assert_eq!((x.timed_ad_starts, x.cam.counting[0]), (1, true), "the timed A/D started, counter 1 started");
}

/// Bit 5 is set/reset; the CAM keeps bits 6 and 7 (no 0x3F mask).
#[test]
fn set_reset_is_bit_5_and_the_cam_keeps_bits_6_and_7() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hso(&mut cpu, 0x0100, 0xE5);
    cpu.tick_halted(32);
    let slot = cpu.bus.x65.as_deref().unwrap().cam.slots.iter().flatten().next().copied().unwrap();
    assert_eq!(slot.cmd, 0xE5, "the full command byte is stored");
    hso(&mut cpu, 0x0040, 0x25);
    clock_to(&mut cpu, 0x0040);
    assert_eq!(cpu.bus.periph.hso_pins >> 5 & 1, 1);
    hso(&mut cpu, 0x0050, 0x05);
    clock_to(&mut cpu, 0x0050);
    assert_eq!(cpu.bus.periph.hso_pins >> 5 & 1, 0);
}

/// Codes 0x0A-0x0F drive the expander pins HSOA-F.
#[test]
fn expander_codes_drive_hsoa_to_f() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hso(&mut cpu, 0x0040, 0x2A);
    hso(&mut cpu, 0x0040, 0x2F);
    clock_to(&mut cpu, 0x0040);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().hso_exp, 0b10_0001);
    hso(&mut cpu, 0x0050, 0x0A);
    clock_to(&mut cpu, 0x0050);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().hso_exp, 0b10_0000);
}

/// Back-to-back command writes with no IOS b7 wait both land (CQAB1, GW:187); IOS b7 shows the
/// holding buffer until the next carousel turn; b5 stays at its idle 1.
#[test]
fn back_to_back_writes_and_the_holding_buffer() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hso(&mut cpu, 0x0100, 0x16);
    hso(&mut cpu, 0x0101, 0x17);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0xA0, 0xA0, "b7 holding buffer full, b5 idle high");
    cpu.tick_halted(32);
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.cam.used(), x.cam.hold), (2, None));
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x80, 0);
}

/// The alternate timer is selected by bit 6; code 0x11 resets it.
#[test]
fn the_alternate_timer_matches_bit_6_commands() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.x65.as_deref_mut().unwrap().alt_timer = 0x0100;
    hso(&mut cpu, 0x0110, 0xD6); // T, alt timer, code 0x16
    for _ in 0..0x20 {
        cpu.tick_halted(32);
    }
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending >> 30 & 1, 1);
    hso(&mut cpu, 0x0000, 0x11);
    hso(&mut cpu, 0x0000, 0x11);
    cpu.bus.x65.as_deref_mut().unwrap().timer_states = 0xFFFF * 32;
    cpu.tick_halted(32);
    assert!(cpu.bus.x65.as_deref().unwrap().alt_timer < 2, "0x11 reset it");
}

/// The HSO log decodes by the processor that wrote it: the 8061 byte 0x13 and the 8065 byte 0x23
/// both set pin 3; the 8065's 0x13 is code 0x13 (event counter 2), no pin.
#[test]
fn hso_log_decodes_by_cpu_kind() {
    use eec_emu::periph::HsoEvent;
    use eec_emu::sto::hso_changes_of;
    use eec_emu::CpuKind;
    let e = |cmd: u8, state: u64| HsoEvent { time: 0, cmd, state };
    assert_eq!(e(0x13, 0).pin(CpuKind::I8061), (3, true));
    assert_eq!(e(0x23, 0).pin(CpuKind::I8065), (3, true));
    assert_eq!(e(0x13, 0).pin(CpuKind::I8065), (0x13, false));
    let mut out = Vec::new();
    hso_changes_of(&[e(0x23, 10), e(0x03, 20), e(0x13, 30)], CpuKind::I8065, 3, &mut false, &mut out);
    assert_eq!(out.iter().map(|c| (c.state, c.value)).collect::<Vec<_>>(), [(10, 1), (20, 0)]);
}

/// V2.4 (RZASA-79): CBR2's dispatcher loop 8:3055 runs again and again with I = 0 (DI at
/// 8:3050), and the NOP at 8:304F runs with I = 1, the window p31-33 enter by.
#[test]
fn cbr2_dispatcher_runs_with_tasks_under_ei() {
    let Some(mut cpu) = machine(CBR2) else { return };
    let (mut at_3055, mut nop_with_i) = (0, 0);
    for _ in 0..400_000 {
        if cpu.fetch_bank() == 8 {
            match cpu.pc {
                0x3055 => {
                    assert!(!cpu.f.i, "8:3055 runs with I = 0");
                    at_3055 += 1;
                }
                0x304F if cpu.f.i => nop_with_i += 1,
                _ => {}
            }
        }
        cpu.step();
    }
    assert!(at_3055 >= 5 && nop_with_i >= 5, "8:3055 x{at_3055}, the NOP at 8:304F with I set x{nop_with_i}");
}

// ------------------------------------------------------------------------- V2f: HSI and A/D

use eec_emu::periph65::{AD_STATES, HSI_FIFO_DEPTH};

/// Drives HSI pin `pin` to `level` and runs one 32-state clock (the capture queue drains).
fn hsi_edge(cpu: &mut Cpu, pins: u8) {
    cpu.bus.periph.set_hsi_pins(pins);
    cpu.tick_halted(32);
}

#[test]
fn fifo_is_15_deep() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x0C, 0x01, Space::Data); // HSI0 enabled
    for i in 0..20 {
        hsi_edge(&mut cpu, if i % 2 == 0 { 0xFE } else { 0xFF });
    }
    let h = &cpu.bus.x65.as_deref().unwrap().hsi;
    assert_eq!((h.fifo.len(), h.hold.is_some(), h.lost), (HSI_FIFO_DEPTH, true, 20 - 1 - HSI_FIFO_DEPTH as u64));
}

#[test]
fn ios_b1_at_three_free() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x0C, 0x01, Space::Data);
    for i in 0..12 {
        assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x02, 0, "{i} queued");
        hsi_edge(&mut cpu, if i % 2 == 0 { 0xFE } else { 0xFF });
    }
    // One in the holding registers, 11 in the FIFO: one more leaves 3 free.
    hsi_edge(&mut cpu, 0xFE);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x02, 0x02);
}

#[test]
fn half_full_raises_its_source_and_hsi0_raises_18() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    hsi_edge(&mut cpu, 0xFE);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending >> 18 & 1, 1, "an HSI0 edge raises p18 even masked");
    cpu.bus.write65(0x0C, 0x01, Space::Data);
    for i in 0..9 {
        hsi_edge(&mut cpu, if i % 2 == 0 { 0xFF } else { 0xFE });
    }
    let p = cpu.bus.x65.as_deref().unwrap().irq.pending;
    assert_eq!((p >> 16 & 1, p >> 19 & 1), (1, 1), "half full (p16), data available (p19)");
}

/// H8: a read of 0x0D alone pops the FIFO; IOS b2 clears when it empties.
#[test]
fn lone_0x0d_read_pops() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x0C, 0x01, Space::Data);
    hsi_edge(&mut cpu, 0xFE);
    hsi_edge(&mut cpu, 0xFF);
    // Only HSI0 is enabled: the masked channels store 0 (HWREF 6-5.8.2).
    assert_eq!(cpu.bus.read65(0x0D, Space::Data), 0x00);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x04, 0x04, "the second capture moved up");
    assert_eq!(cpu.bus.read65(0x0D, Space::Data), 0x01);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x04, 0);
}

/// Pops every capture waiting: its data bytes, oldest first.
fn hsi_drain_data(cpu: &mut Cpu) -> Vec<u8> {
    let mut out = Vec::new();
    while cpu.bus.peek65(8, 0x0A) & 0x04 != 0 {
        let _ = cpu.bus.read65w(0x0E, Space::Data);
        out.push(cpu.bus.read65(0x0D, Space::Data));
    }
    out
}

/// The data byte a capture stores (FACT: HWREF 6-5.8.2, PDF 161, Table 6-9): a masked channel 0,
/// an either-edge channel its level, a rising-edge channel 1 only in the capture of its own rise.
/// A rising-edge pin held high reads 0 in the captures other pins make, and its fall makes no
/// capture: a strategy that counts captures with that bit set counts one per rise.
#[test]
fn a_rising_edge_channel_reads_1_only_in_its_own_capture() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x0C, 0x23, Space::Data); // HSI0, HSI1 and HSI5 enabled
    cpu.bus.write65(0x1A, 0x20, Space::Data); // HSI5 rising-edge (C23's reading of 0x1A)
    // The pins rest high: HSI5 falls (no capture), rises, stays high while HSI0 moves, falls.
    for pins in [0xDF, 0xFF, 0xFE, 0xFF, 0xDF, 0xDE] {
        hsi_edge(&mut cpu, pins);
    }
    // HSI1 (enabled, either edge) reads its level 1; HSI7 (masked, high) reads 0.
    assert_eq!(hsi_drain_data(&mut cpu), [0x23, 0x02, 0x03, 0x02], "the rise, HSI0 down, HSI0 up, HSI0 down");
}

/// Two edges in one clock on different lines (the road speed's rise and another pin's edge at
/// the same machine state): the rising-edge channel's 1 goes to one capture only, in time order.
#[test]
fn coincident_edges_count_a_rising_edge_channel_once() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x0C, 0x29, Space::Data); // HSI0, HSI3 and HSI5
    cpu.bus.write65(0x1A, 0x20, Space::Data);
    hsi_edge(&mut cpu, 0xDF); // HSI5 rests low
    let at = cpu.bus.periph.states + 10;
    for (pin, level) in [(3, false), (5, true), (0, false)] {
        cpu.bus.periph.schedule_hsi_edge(at, pin, level);
    }
    cpu.tick_halted(32);
    let data = hsi_drain_data(&mut cpu);
    assert_eq!(data, [0x01, 0x21, 0x00], "HSI3 down, HSI5 up, HSI0 down");
    assert_eq!(data.iter().filter(|d| *d & 0x20 != 0).count(), 1);
}

/// A capture's time tag is the master timer (32-state counts) at its edge.
#[test]
fn time_tags_are_32_states() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x0C, 0x01, Space::Data);
    cpu.bus.x65.as_deref_mut().unwrap().timer_states = 32 * 0x1234;
    hsi_edge(&mut cpu, 0xFE);
    let t = cpu.bus.read65w(0x0E, Space::Data);
    assert!((0x1234..=0x1235).contains(&t), "{t:04x}");
}

/// The immediate A/D takes 174 states, echoes its channel in 0x04's low nibble and reads through
/// `Periph::ad_sample`.
#[test]
fn immediate_ad_takes_174_states() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.periph.ad_inputs[11] = 0x2C5;
    cpu.bus.write65(0x04, 0x0B, Space::Data);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x08, 0, "busy");
    cpu.tick_halted(AD_STATES - 1);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x08, 0, "still busy");
    cpu.tick_halted(1);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x08, 0x08);
    assert_eq!(cpu.bus.read65(0x04, Space::Data) & 0x0F, 0x0B, "the channel echo");
    let w = cpu.bus.read65w(0x04, Space::Data);
    assert_eq!(w >> 6, 0x2C5, "left-justified 10 bits");
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq.pending >> 21 & 1, 1);
}

/// A timed conversion is started by HSO code 0x10 on the channel 0x07 names; its result is at
/// bytes 0x07 and 0x0F; IOS b6 is 0 while it runs.
#[test]
fn timed_ad_reads_at_07_and_0f() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.periph.ad_inputs[3] = 0x155;
    cpu.bus.write65(0x07, 0x03, Space::Data);
    hso(&mut cpu, 0x0040, 0x10);
    clock_to(&mut cpu, 0x0040);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x40, 0, "converting");
    cpu.tick_halted(AD_STATES);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x40, 0x40);
    let r = (cpu.bus.read65(0x0F, Space::Data) as u16) << 2 | (cpu.bus.read65(0x07, Space::Data) >> 6) as u16;
    assert_eq!(r, 0x155);
}

/// The 8061 internals stay idle on an 8065: its FIFO and pending register take nothing from an
/// HSI edge, its A/D does not convert.
#[test]
fn periph_8061_internals_idle_on_an_8065() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.periph.hsi_mask = 0xFF;
    hsi_edge(&mut cpu, 0xFE);
    cpu.bus.write65(0x04, 0x02, Space::Data);
    cpu.tick_halted(1000);
    let p = &cpu.bus.periph;
    assert_eq!((p.hsi_queued(), p.int_pending, p.hsi_capture_queue.len()), (0, 0, 0));
    assert_eq!(cpu.bus.x65.as_deref().unwrap().hsi.hold.map(|e| e.pins), Some(0xFE), "the 8065's FIFO took it");
}

/// V2.1 (P3M-69, -70, H5, H11): with the INT pin low and A/D channel 11 high, P3M's health
/// verdict is empty over 2M instructions: no illegal opcode, no watchdog reset, the watchdog
/// serviced, interrupts taken (`Stats65`). With the 112 healthy 8061 images that is 113 of 113.
#[test]
fn p3m_passes_the_health_verdict() {
    let Some(rom) = common::required("P3MA/roms/P3M.bin") else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.periph.ad_inputs[11] = 0x3FF;
    cpu.bus.x65.as_deref_mut().unwrap().set_int_pin(false);
    cpu.bus.x65.as_deref_mut().unwrap().irq.pending = 0;
    for _ in 0..2_000_000 {
        cpu.step();
    }
    assert_eq!(eec_emu::health::verdict(&cpu), Vec::<&str>::new());
}

// ------------------------------------------------------------------------- V2g: companions, KAM

/// D15: each traced family writes the HLOS count the notes give (io-timing §2.8, CCAQA-81,
/// CDAN6-83, CQAB1-72; P3M 0x15B3), and HLOS is never entered in a run.
#[test]
fn hlos_counts_are_the_roms() {
    for (rel, count) in [("P3MA/roms/P3M.bin", 0x15B3), (A4X2, 0x29AB), ("CCAQA-50155a0f/roms/VML0.BIN", 0x29B5), (BBS4, 0x29AB), (JJE1, 0x29AB), (XDT2, 0x29AB)] {
        let Some(mut cpu) = machine(rel) else { return };
        if rel.starts_with("P3MA") {
            cpu.bus.periph.ad_inputs[11] = 0x3FF; // H11
        }
        for _ in 0..2_000_000 {
            cpu.step();
        }
        let h = cpu.bus.x65.as_deref().unwrap().hlos;
        assert_eq!((h.last_written, h.entries), (count, 0), "{rel}: the count written, HLOS never entered");
        assert!(!eec_emu::health::verdict(&cpu).contains(&"hlos-entered"));
    }
}

/// A stop of the HLOS writes enters HLOS after count x 18 DUCE states (BBS4's count).
#[test]
fn hlos_counts_down_and_is_rewritten() {
    let Some(mut cpu) = machine(BBS4) else { return };
    for _ in 0..500_000 {
        cpu.step();
    }
    let h = cpu.bus.x65.as_deref().unwrap().hlos;
    assert!(h.armed && h.entries == 0 && h.count > 0, "{h:?}");
    // The CPU halts: no more writes (the watchdog off, or it would reset the halted CPU first).
    cpu.bus.periph.watchdog_enabled = false;
    let left = h.count as u32;
    cpu.tick_halted(left * 18 - 18);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().hlos.entries, 0);
    cpu.tick_halted(36);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().hlos.entries, 1);
    assert!(eec_emu::health::verdict(&cpu).contains(&"hlos-entered"));
}

/// X4: the EBC/CART window never answers (H4): every read is 0 whatever was written.
#[test]
fn ebc_never_receives() {
    let Some(mut cpu) = machine(NGIC9A5) else { return };
    for a in 0x0F00..=0x0F3Fu16 {
        cpu.bus.write65(a, 0x5A, Space::Data);
        assert_eq!(cpu.bus.read65(a, Space::Data), 0, "{a:04x}");
    }
    cpu.bus.write65w(0x0F02, 0x2081, Space::Data);
    assert_eq!(cpu.bus.read65w(0x0F02, Space::Data), 0);
}

/// X6 (D14): a key cycle on an 8065 keeps its register file 0x0024-0x03FF and the KAM range,
/// and loses the rest of external RAM and the data-bank-1 RAM.
#[test]
fn key_cycle_keeps_the_8065_register_file() {
    let Some(mut cpu) = machine(CBR2) else { return };
    cpu.bus.mem[0x0130] = 0x11;
    cpu.bus.mem[0x0350] = 0x22;
    cpu.bus.mem[0x0500] = 0x33;
    cpu.bus.mem[0x0900] = 0x44;
    cpu.bus.mem[0x1500] = 0x55;
    cpu.bus.x65.as_deref_mut().unwrap().bank1_ram.as_mut().unwrap()[0x10] = 0x66;
    eec_emu::harness::key_cycle(&mut cpu, &(0x0800..=0x0BFF).into());
    let m = &cpu.bus.mem;
    assert_eq!((m[0x0130], m[0x0350], m[0x0900]), (0x11, 0x22, 0x44), "the register banks and KAM kept");
    assert_eq!((m[0x0500], m[0x1500]), (0, 0), "external RAM outside KAM lost");
    assert_eq!(cpu.bus.x65.as_deref().unwrap().bank1_ram.as_ref().unwrap()[0x10], 0xFF);
}

/// The 8061 path is unchanged: RAM from 0x0002 to the ROM is lost but the KAM range.
#[test]
fn key_cycle_on_an_8061_is_unchanged() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.mem[0x0130] = 0x11;
    cpu.bus.mem[0x0750] = 0x22;
    eec_emu::harness::key_cycle(&mut cpu, &(0x0700..=0x07FF).into());
    assert_eq!((cpu.bus.mem[0x0130], cpu.bus.mem[0x0750]), (0, 0x22));
}

/// No external converter values (the default with no plant).
const NO_CONVERTER: [u16; CONVERTER_CHANNELS] = [0; CONVERTER_CHANNELS];

/// V4a: a ledger's window map (`[machine] mmio`) replaces the default: a device window reads its
/// fill and counts its accesses, an address the map leaves out is plain RAM, and the companion
/// window is gone.
#[test]
fn a_window_map_replaces_the_default() {
    use eec_emu::bus65::{Window, WindowMap};
    let Some(mut cpu) = machine(BBS4) else { return };
    let map = WindowMap::new(vec![Window { range: 0x0C80..=0x0C8F, kind: WindowKind::Device, fill: 0x08 }, Window { range: 0x0F40..=0x0F7F, kind: WindowKind::DuceHlos, fill: 0 }]).unwrap();
    cpu.bus.x65.as_deref_mut().unwrap().set_windows(map);
    assert_eq!(cpu.bus.read65(0x0C85, Space::Data), 0x08, "the window's fill");
    cpu.bus.write65(0x0C85, 0x33, Space::Data);
    assert_eq!(cpu.bus.read65(0x0C85, Space::Data), 0x08, "a device keeps no write");
    cpu.bus.write65(0x0C10, 0x44, Space::Data);
    assert_eq!(cpu.bus.read65(0x0C10, Space::Data), 0x44, "outside the map: RAM");
    cpu.bus.write65(0x0F10, 0x55, Space::Data);
    assert_eq!((cpu.bus.read65(0x0F10, Space::Data), cpu.bus.peek65(8, 0x0F10)), (0x55, 0x55), "no companion window: RAM");
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.stats.windows.get(&(0x0C85, true)), x.stats.windows.get(&(0x0C85, false))), (Some(&1), Some(&2)));
    assert!(x.log.iter().any(|n| matches!(n, HostNote::Windows(2))), "the map is logged");
}

/// V4a: a CART on page 0x0F00 answers in an 8065's companion window (a `[dcl] page` of 0x0F00);
/// without it the window reads the host default.
#[test]
fn a_cart_answers_in_the_companion_window() {
    let Some(mut cpu) = machine(BBS4) else { return };
    let regs: Vec<u16> = (0x0F00..=0x0F3F).collect();
    assert!(regs.iter().all(|&a| cpu.bus.read65(a, Space::Data) == 0), "silent without a CART");
    cpu.bus.attach_cart(0x0F00);
    let answers: Vec<(u16, u8)> = regs.iter().filter_map(|&a| cpu.bus.cart().and_then(|c| c.peek(a)).map(|v| (a, v))).collect();
    assert!(!answers.is_empty(), "the CART has registers on its page");
    for &(a, v) in &answers {
        assert_eq!(cpu.bus.peek65(8, a), v, "{a:04X}");
        assert_eq!(cpu.bus.read65(a, Space::Data), cpu.bus.cart().and_then(|c| c.peek(a)).unwrap_or(v), "{a:04X}");
    }
}

/// V4a (review): the CART runs on an 8065's time: a byte the host sends over its UART is taken in
/// while the machine runs, where before nothing stepped it (the 8061 tick alone advanced it).
#[test]
fn a_cart_runs_on_the_8065s_time() {
    let Some(mut cpu) = machine(BBS4) else { return };
    cpu.bus.attach_cart(0x0F00);
    cpu.bus.cart_mut().unwrap().host_send_uart(&[0x55]);
    assert_eq!(cpu.bus.cart().unwrap().host_uart_queued(), 1);
    for _ in 0..400_000 {
        if cpu.bus.cart().unwrap().host_uart_queued() == 0 {
            break;
        }
        cpu.step();
    }
    assert_eq!(cpu.bus.cart().unwrap().host_uart_queued(), 0, "the byte went out on the line");
}

/// Automatics T2: a select register keys a device channel. The strategy writes the channel's
/// select code to one register and the data word with a zero high byte (as FTE1's 0x0C80 device:
/// research/05-hardware-io/boards/eec-v/fte1-transmission-v4r.md §1), so the odd-byte rule would
/// put every channel on channel 0; with a `DeviceSelect` each lands on its own.
#[test]
fn a_select_register_keys_device_channels() {
    use eec_emu::bus65::DeviceSelect;
    use eec_emu::ledger::{Pin, PinReading};
    let mut cpu = irq_machine(&[], &[]);
    let sel = DeviceSelect::parse("0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB 0xF7").unwrap();
    assert_eq!((sel.data, sel.select, sel.codes.clone()), (0x0C82, 0x0C8B, vec![0xFE, 0xFD, 0xFB, 0xF7]));
    cpu.bus.x65.as_deref_mut().unwrap().device_select = vec![sel];
    let put = |cpu: &mut Cpu, code: u8, data: u8| {
        cpu.bus.write65(0x0C8B, code, Space::Data);
        cpu.bus.write65(0x0C82, data, Space::Data);
        cpu.bus.write65(0x0C83, 0, Space::Data);
        // The strategy moves the select on after the write; nothing is stored then.
        cpu.bus.write65(0x0C8B, 0xFF, Space::Data);
        cpu.bus.write65(0x0C82, 0x55, Space::Data);
    };
    put(&mut cpu, 0xFB, 0x01);
    put(&mut cpu, 0xFE, 0xCC);
    let ch = &cpu.bus.x65.as_deref().unwrap().dev_channels;
    let data: Vec<_> = ch.iter().filter(|(k, _)| k.0 == 0x0C82).map(|(k, v)| (k.1, *v)).collect();
    assert_eq!(data, [(0, 0xCC), (2, 0x01)], "{ch:?}");
    let bit = |b: u8| Pin::DevBit { addr: 0x0C82, ch: 2, bit: b }.reading(&cpu.bus);
    assert_eq!((bit(0), bit(1)), (PinReading::Level(true), PinReading::Level(false)));
    put(&mut cpu, 0xFB, 0x03);
    assert_eq!(Pin::DevBit { addr: 0x0C82, ch: 2, bit: 1 }.reading(&cpu.bus), PinReading::Level(true));
    assert!(Pin::DevBit { addr: 0x0C82, ch: 2, bit: 1 }.output_on(0, 0, &cpu.bus));
    for bad in [
        "0x0C83 select 0x0C8B codes 0xFE",
        "0x0C82 select 0x0C83 codes 0xFE",
        "0x0C82 select 0x2000 codes 0xFE",
        "0x0C82 select 0x0C8B codes",
        "0x0C82 select 0x0C8B codes 0xFE 0xFE",
        "0x0C82 select 0x0C8B codes 0x100",
        "0x0C82 0x0C8B 0xFE",
    ] {
        assert!(DeviceSelect::parse(bad).is_err(), "{bad}");
    }
}

/// Automatics T2: without a select, a device word's odd byte is its channel (RUTH's idle-air
/// valve at 0x0C82 channel 2: ATAFF-v5r §2.4).
#[test]
fn the_odd_byte_rule_stands_without_a_select() {
    use eec_emu::ledger::Pin;
    let mut cpu = irq_machine(&[], &[]);
    cpu.bus.write65(0x0C8B, 0xFB, Space::Data);
    cpu.bus.write65(0x0C82, 0x80, Space::Data);
    cpu.bus.write65(0x0C83, 2, Space::Data);
    let ch = &cpu.bus.x65.as_deref().unwrap().dev_channels;
    // (The select write is itself a word's odd byte: key (0x0C8A, 0xFB), as before.)
    assert_eq!(ch.iter().filter(|(k, _)| k.0 == 0x0C82).map(|(k, v)| (*k, *v)).collect::<Vec<_>>(), [((0x0C82, 2), 0x80)]);
    assert!((Pin::device_duty(&cpu.bus, 0x0C82, 2) - 128.0 / 255.0).abs() < 1e-12);
}

/// Automatics T3: a capture's stamp and periods follow from machine time and the frequency the
/// plant sets; a word read at an even register gives its low 16 bits and a byte read of the odd
/// address after it bits 16-23 (FTE1's OSS at 0x0C2C: research/05-hardware-io/boards/eec-v/
/// fte1-transmission-v4r.md §3, read at 8:B72B-8:B737).
#[test]
fn a_capture_reads_stamp_and_24_bit_period() {
    use eec_emu::bus65::{Capture, CaptureSpec};
    use eec_emu::ledger::{Pin, PinReading};
    let mut cpu = irq_machine(&[], &[]);
    let spec = CaptureSpec::parse("0x0C2C periods 1 count_hz 900900").unwrap();
    assert_eq!((spec.base, spec.periods, spec.bits, spec.count_hz), (0x0C2C, 1, 24, 900_900));
    cpu.bus.x65.as_deref_mut().unwrap().captures = vec![Capture::new(spec)];
    let sps = cpu.bus.periph.states_per_second as f64;
    let at = |cpu: &mut Cpu, secs: f64| cpu.bus.x65.as_deref_mut().unwrap().expander_states = (secs * sps).round() as u64;
    let regs = |cpu: &mut Cpu| {
        let stamp = cpu.bus.read65w(0x0C2C, Space::Data) as u32 | (cpu.bus.read65(0x0C2D, Space::Data) as u32) << 16;
        let period = cpu.bus.read65w(0x0C2E, Space::Data) as u32 | (cpu.bus.read65(0x0C2F, Space::Data) as u32) << 16;
        assert_eq!(cpu.bus.peek65(8, 0x0C2F), cpu.bus.read65(0x0C2F, Space::Data), "a peek equals a read");
        (stamp, period)
    };
    assert_eq!(regs(&mut cpu), (0, 0), "no edges before a frequency");
    at(&mut cpu, 0.0);
    assert!(cpu.bus.set_capture_freq(0x0C2C, 60.0));
    assert!(!cpu.bus.set_capture_freq(0x0C30, 60.0), "no capture there");
    at(&mut cpu, 0.1);
    // 60 Hz: an edge every 15015 counts, six by 0.1 s.
    assert_eq!(regs(&mut cpu), (6 * 15015, 15015));
    assert_eq!(Pin::Cap { addr: 0x0C2C }.reading(&cpu.bus), PinReading::Hz(60.0));
    // 10 Hz: a period past 16 bits; the edges so far keep the old frequency.
    cpu.bus.set_capture_freq(0x0C2C, 10.0);
    at(&mut cpu, 0.15);
    assert_eq!(regs(&mut cpu), (6 * 15015, 15015), "no new edge yet");
    at(&mut cpu, 0.2);
    assert_eq!(regs(&mut cpu), (6 * 15015 + 90090, 90090));
    assert_eq!(regs(&mut cpu).1 >> 16, 1, "bits 16-23 in the odd byte");
    // Stopped: the stamp and period stand still.
    cpu.bus.set_capture_freq(0x0C2C, 0.0);
    at(&mut cpu, 2.0);
    assert_eq!(regs(&mut cpu), (6 * 15015 + 90090, 90090));
    // The stamp wraps at 24 bits.
    cpu.bus.set_capture_freq(0x0C2C, 1000.0);
    at(&mut cpu, 2.0 + 20.0);
    let (stamp, period) = regs(&mut cpu);
    assert_eq!((stamp < 1 << 24, period), (true, 900), "900.9 counts, whole counts only");
    for bad in ["0x0C2D periods 1 count_hz 900900", "0x0C2C periods 0 count_hz 900900", "0x0C2C periods 1", "0x0C9C periods 2 count_hz 900900", "0x0C2C periods 1 count_hz 900900 bits 12", "0x0C2C count_hz 900900 periods"] {
        assert!(CaptureSpec::parse(bad).is_err(), "{bad}");
    }
}

/// Automatics T3: a register pin reads the byte the module wrote (FTE1's EPC command at 0x0F63,
/// in the DUCE window).
#[test]
fn a_register_pin_reads_its_byte() {
    use eec_emu::ledger::{Pin, PinReading};
    let mut cpu = irq_machine(&[], &[]);
    cpu.bus.write65(0x0F63, 0xA6, Space::Data);
    assert_eq!(Pin::Reg { addr: 0x0F63 }.reading(&cpu.bus), PinReading::Counts(0xA6));
    assert_eq!(Pin::parse("reg:0x0F63"), Ok(Pin::Reg { addr: 0x0F63 }));
    assert_eq!(Pin::parse("cap:0x0C2C"), Ok(Pin::Cap { addr: 0x0C2C }));
    assert_eq!((Pin::Reg { addr: 0x0F63 }.to_string(), Pin::Cap { addr: 0x0C2C }.to_string()), ("reg:0x0F63".to_string(), "cap:0x0C2C".to_string()));
    for bad in ["reg:0x2000", "reg:0x0010", "reg:1:0x0F63", "cap:0x0C2D", "cap:0x0D00"] {
        assert!(Pin::parse(bad).is_err(), "{bad}");
    }
}

/// Review fixes (automatics T3): a stop and a start make no edge; a period too long for a 16-bit
/// register reads as its largest value; two periods keep their order; the odd byte gives what the
/// word read latched.
#[test]
fn capture_edges_follow_stops_and_long_periods() {
    use eec_emu::bus65::{Capture, CaptureSpec};
    let mut cpu = irq_machine(&[], &[]);
    let specs = ["0x0C18 periods 2 count_hz 900900", "0x0C40 periods 1 count_hz 900900 bits 16"];
    cpu.bus.x65.as_deref_mut().unwrap().captures = specs.iter().map(|s| Capture::new(CaptureSpec::parse(s).unwrap())).collect();
    let sps = cpu.bus.periph.states_per_second as f64;
    let at = |cpu: &mut Cpu, secs: f64| cpu.bus.x65.as_deref_mut().unwrap().expander_states = (secs * sps).round() as u64;
    let r24 = |cpu: &mut Cpu, a: u16| cpu.bus.read65w(a, Space::Data) as u32 | (cpu.bus.read65(a + 1, Space::Data) as u32) << 16;
    at(&mut cpu, 0.0);
    cpu.bus.set_capture_freq(0x0C18, 100.0);
    at(&mut cpu, 0.105);
    assert_eq!((r24(&mut cpu, 0x0C18), r24(&mut cpu, 0x0C1A), r24(&mut cpu, 0x0C1C)), (10 * 9009, 9009, 9009));
    // Stop, then start again 0.3 s later: no edge from the start itself, and the first new
    // period runs from the last edge.
    cpu.bus.set_capture_freq(0x0C18, 0.0);
    at(&mut cpu, 0.4);
    cpu.bus.set_capture_freq(0x0C18, 100.0);
    assert_eq!(r24(&mut cpu, 0x0C18), 10 * 9009, "a start makes no edge");
    at(&mut cpu, 0.415);
    let stamp = r24(&mut cpu, 0x0C18);
    assert_eq!(stamp, (0.41 * 900_900.0_f64).floor() as u32);
    assert_eq!((r24(&mut cpu, 0x0C1A), r24(&mut cpu, 0x0C1C)), (stamp - 10 * 9009, 9009), "newest first");
    // 10 Hz on a 16-bit register: 90090 counts saturate at 0xFFFF rather than wrap.
    at(&mut cpu, 1.0);
    cpu.bus.set_capture_freq(0x0C40, 10.0);
    at(&mut cpu, 1.25);
    assert_eq!(cpu.bus.read65w(0x0C42, Space::Data), 0xFFFF);
    // The odd byte answers from the word read's latch, whatever time has passed since.
    cpu.bus.set_capture_freq(0x0C18, 2.0);
    at(&mut cpu, 2.0);
    let lo = cpu.bus.read65w(0x0C18, Space::Data);
    let peek_hi = cpu.bus.peek65(8, 0x0C19);
    at(&mut cpu, 30.0);
    assert_eq!((cpu.bus.read65(0x0C19, Space::Data), lo), (peek_hi, lo));
}

/// RUTH R5: a capture with a divider register times every N-th edge; the register reads back;
/// a write restarts the measure, the stamp standing still and the periods reading 0 until both
/// hold a full period on the new count (RUTH's road speed at 0x0C18 with its count at 0x0C14,
/// research/05-hardware-io/ataff-definition/r5-engine-vehicle.md section 5).
#[test]
fn a_capture_divider_widens_the_measure() {
    use eec_emu::bus65::{Capture, CaptureSpec};
    let mut cpu = irq_machine(&[], &[]);
    let spec = CaptureSpec::parse("0x0C18 periods 2 count_hz 900000 divider 0x0C14").unwrap();
    assert_eq!(spec.divider, Some(0x0C14));
    cpu.bus.x65.as_deref_mut().unwrap().captures = vec![Capture::new(spec)];
    let sps = cpu.bus.periph.states_per_second as f64;
    let at = |cpu: &mut Cpu, secs: f64| cpu.bus.x65.as_deref_mut().unwrap().expander_states = (secs * sps).round() as u64;
    let r24 = |cpu: &mut Cpu, a: u16| cpu.bus.read65w(a, Space::Data) as u32 | (cpu.bus.read65(a + 1, Space::Data) as u32) << 16;
    at(&mut cpu, 0.0);
    cpu.bus.set_capture_freq(0x0C18, 100.0);
    at(&mut cpu, 0.105);
    assert_eq!((r24(&mut cpu, 0x0C18), r24(&mut cpu, 0x0C1A), r24(&mut cpu, 0x0C1C)), (10 * 9000, 9000, 9000));
    assert_eq!(cpu.bus.read65w(0x0C14, Space::Data), 0, "nothing written yet");
    // The module asks for four edges a period: nothing shows until two such periods have passed.
    cpu.bus.write65w(0x0C14, 4, Space::Data);
    assert_eq!((cpu.bus.read65w(0x0C14, Space::Data), cpu.bus.read65(0x0C14, Space::Data), cpu.bus.peek65(8, 0x0C15)), (4, 4, 0), "the register reads back");
    at(&mut cpu, 0.105 + 0.075);
    assert_eq!((r24(&mut cpu, 0x0C18), r24(&mut cpu, 0x0C1A), r24(&mut cpu, 0x0C1C)), (10 * 9000, 0, 0), "the measure restarted");
    at(&mut cpu, 0.105 + 0.085);
    let stamp = r24(&mut cpu, 0x0C18);
    assert_ne!(stamp, 10 * 9000, "a new stamp");
    assert_eq!((r24(&mut cpu, 0x0C1A), r24(&mut cpu, 0x0C1C)), (36000, 36000), "both periods span four edges");
    // The plant's updates in between do not disturb it, and the next capture is 40 ms on.
    cpu.bus.set_capture_freq(0x0C18, 100.0);
    at(&mut cpu, 0.105 + 0.125);
    assert_eq!((r24(&mut cpu, 0x0C18), r24(&mut cpu, 0x0C1A), r24(&mut cpu, 0x0C1C)), (stamp + 36000, 36000, 36000));
    for bad in ["0x0C18 periods 2 count_hz 900000 divider 0x0C1A", "0x0C18 periods 2 count_hz 900000 divider 0x0C15", "0x0C18 periods 2 count_hz 900000 divider 0x0D00", "0x0C18 periods 2 count_hz 900000 divider"] {
        assert!(CaptureSpec::parse(bad).is_err(), "{bad}");
    }
}

/// A plant can inspect both outgoing bytes without feeding the command
/// back to the CPU as a device response. Use an arbitrary test pattern.
#[test]
fn device_word_shadow_is_not_a_reply() {
    use eec_emu::ledger::{Pin, PinReading};
    let mut cpu = irq_machine(&[], &[]);
    cpu.bus.write65w(0x0C92, 0x5C37, Space::Data);
    assert_eq!(cpu.bus.read65w(0x0C92, Space::Data), 0);
    for (addr, byte) in [(0x0C92, 0x37), (0x0C93, 0x5C)] {
        assert_eq!(Pin::Reg { addr }.reading(&cpu.bus), PinReading::Counts(byte));
        assert_eq!(cpu.bus.peek65(0, addr), 0);
        let stats = &cpu.bus.x65.as_deref().unwrap().stats.windows;
        assert_eq!(stats.get(&(addr, true)), Some(&1));
        assert_eq!(stats.get(&(addr, false)), Some(&1));
    }
}

/// Review fixes (automatics T2): a select stores only on the data word's even byte; a reset drops
/// the device's outputs; a register pin in the device window reads what the module wrote there.
#[test]
fn device_writes_follow_the_select_and_reset() {
    use eec_emu::bus65::DeviceSelect;
    use eec_emu::ledger::{Pin, PinReading};
    let mut cpu = irq_machine(&[], &[]);
    cpu.bus.x65.as_deref_mut().unwrap().device_select = vec![DeviceSelect::parse("0x0C82 select 0x0C8B codes 0xFE 0xFD").unwrap()];
    cpu.bus.write65(0x0C8B, 0xFE, Space::Data);
    cpu.bus.write65(0x0C82, 0x11, Space::Data);
    cpu.bus.write65(0x0C8B, 0xFD, Space::Data);
    cpu.bus.write65(0x0C83, 0x00, Space::Data);
    assert_eq!(Pin::device_byte(&cpu.bus, 0x0C82, 1), 0, "an odd byte alone stores nothing");
    assert_eq!(Pin::device_byte(&cpu.bus, 0x0C82, 0), 0x11);
    assert_eq!(Pin::Reg { addr: 0x0C8B }.reading(&cpu.bus), PinReading::Counts(0xFD));
    cpu.bus.x65.as_deref_mut().unwrap().reset();
    assert_eq!((Pin::device_byte(&cpu.bus, 0x0C82, 0), Pin::Reg { addr: 0x0C8B }.reading(&cpu.bus)), (0, PinReading::Counts(0)));
}

/// FTE1's idle air (research/05-hardware-io/boards/eec-v/fte1-idle-air-v4r.md): a second loop
/// over the same data word selects 0xDF and writes the channel in the odd byte. Under an `odd`
/// code the odd byte names the channel, numbered after the listed codes' channels, so the two
/// kinds of write never share a channel.
#[test]
fn an_odd_select_code_takes_its_channel_from_the_odd_byte() {
    use eec_emu::bus65::DeviceSelect;
    let mut cpu = irq_machine(&[], &[]);
    let d = DeviceSelect::parse("0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB odd 0xDF").unwrap();
    assert_eq!((d.codes.len(), d.odd_codes.clone()), (3, vec![0xDF]));
    cpu.bus.x65.as_deref_mut().unwrap().device_select = vec![d];
    // The listed loop: channel 2 under 0xFB.
    cpu.bus.write65(0x0C8B, 0xFB, Space::Data);
    cpu.bus.write65(0x0C82, 0x03, Space::Data);
    cpu.bus.write65(0x0C83, 0x00, Space::Data);
    // The odd loop: duty 0x80 on odd byte 2, under 0xDF: channel 3 + 2 = 5.
    cpu.bus.write65(0x0C8B, 0xDF, Space::Data);
    cpu.bus.write65(0x0C82, 0x80, Space::Data);
    cpu.bus.write65(0x0C83, 0x02, Space::Data);
    let ch = &cpu.bus.x65.as_deref().unwrap().dev_channels;
    let data: Vec<_> = ch.iter().filter(|(k, _)| k.0 == 0x0C82).map(|(k, v)| (k.1, *v)).collect();
    assert_eq!(data, [(2, 0x03), (5, 0x80)], "{ch:?}");
    for bad in ["0x0C82 select 0x0C8B codes 0xFE odd", "0x0C82 select 0x0C8B codes 0xFE odd 0xFE", "0x0C82 select 0x0C8B codes 0xFE odd 0xDF odd 0xDE"] {
        assert!(DeviceSelect::parse(bad).is_err(), "{bad}");
    }
}

// ------------------------------------------------- deep-dive audit 2026-11-30, batch A (8065)

/// Audit §1.2: an unpowered 8065 captures nothing. A wave on HSI0 through a key-off soak leaves
/// the capture queue empty (it grew by one entry per edge before), and power-up starts with no
/// interrupt pending or masked, so no stale HSI0 edge raises priority 18 on the first
/// instruction.
#[test]
fn an_unpowered_8065_queues_no_hsi_edges_and_powers_up_clear() {
    use eec_emu::power::{apply_key, KeyCommand, KeyPosition, ModulePower, Release};
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    let mut power = ModulePower::new(Some((0x0800..=0x0BFF).into()));
    let key = |power: &mut ModulePower, cpu: &mut Cpu, position| {
        apply_key(power, None, cpu, &KeyCommand { position, release: Release::None }).unwrap();
    };
    raise(&mut cpu, &[18, 30]);
    key(&mut power, &mut cpu, KeyPosition::Off);
    cpu.bus.periph.set_hsi_square_wave(0, 1000);
    for _ in 0..10_000 {
        cpu.idle(120);
    }
    assert_eq!(cpu.bus.periph.hsi_capture_queue.len(), 0, "1,200 edges while off, none queued");
    cpu.bus.periph.set_hsi_square_wave(0, 0);
    key(&mut power, &mut cpu, KeyPosition::On);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().irq, Default::default(), "power-up clears mask and pending");
    cpu.step();
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.irq.pending, x.hsi.fifo.len()), (0, 0), "no edge from the off time reaches the chip");
}

/// Audit §1.3: two HSO commands matching consecutive timer counts inside one clock span are
/// dated 32 states apart, each at its own count, not both at the span's start.
#[test]
fn hso_matches_in_one_span_are_dated_at_their_own_counts() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    let t = cpu.bus.x65.as_deref().unwrap().master_timer() as u16;
    hso(&mut cpu, t.wrapping_add(5), 0x21);
    cpu.tick_halted(32);
    hso(&mut cpu, t.wrapping_add(6), 0x01);
    cpu.tick_halted(32);
    let start = cpu.bus.periph.states;
    cpu.tick_halted(32 * 8);
    let end = cpu.bus.periph.states;
    let log = &cpu.bus.periph.hso_log;
    let [.., a, b] = &log[..] else { panic!("both commands logged: {log:?}") };
    assert_eq!(b.state - a.state, 32, "one count apart");
    assert!(start < a.state && b.state <= end, "inside the span: {start} < {} <= {} <= {end}", a.state, b.state);
}

/// Audit §1.4: interrupt entry costs its own push (21 or 23 states); the ISR's first
/// instruction is not charged again for an external stack. A PUSHP on chip costs the same after
/// an entry whose push went external (SP 0x0402) as after one on chip (SP 0x0202).
#[test]
fn interrupt_entry_does_not_charge_the_isrs_first_instruction() {
    const PUSHP: u8 = 0xF2;
    let cost = |sp: u16| {
        let mut cpu = irq_machine(&[EI, NOP, NOP, NOP], &[PUSHP, NOP]);
        cpu.bus.mem[0x20..0x22].copy_from_slice(&sp.to_le_bytes());
        raise(&mut cpu, &[30]);
        assert!((0..4).any(|_| taken(cpu.step()).is_some()), "the interrupt is taken");
        let s = cpu.states;
        cpu.step();
        cpu.states - s
    };
    assert_eq!(cost(0x0402), cost(0x0202));
}

/// Audit §1.6: a bus that held an 8065 image routes HSI edges back to the 8061 FIFO when an
/// 8061 image is loaded on it.
#[test]
fn an_8061_image_on_a_reused_bus_captures_hsi_on_the_8061() {
    let mut bus = eec_emu::bus::Bus::new();
    bus.load_rom(&irq_image(&[NOP], &[NOP])).unwrap();
    assert!(bus.x65.is_some());
    bus.load_rom(&vec![0xFFu8; 0x8000]).unwrap();
    assert!(bus.x65.is_none());
    bus.periph.hsi_mask = 0x01;
    bus.periph.set_hsi_pins(bus.periph.hsi_pins() ^ 0x01);
    assert_eq!((bus.periph.hsi_capture_queue.len(), bus.periph.hsi_queued()), (0, 1));
}

/// Audit §1.7: a tool's ROM write that runs past 0xFFFF, or names a bank the image does not
/// hold, is refused and writes nothing.
#[test]
fn rom_writes_past_the_end_or_outside_the_image_are_refused() {
    use eec_emu::addr::Addr;
    use eec_emu::bus::RomWriteError;
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    let end = Addr::banked(1, 0xFFFF);
    let before = cpu.bus.rom_at(end);
    assert_eq!(cpu.bus.write_rom_at(end, &[0, 0]), Err(RomWriteError::PastEnd { at: end, len: 2 }));
    assert_eq!(cpu.bus.rom_at(end), before);
    let nine = Addr::banked(9, 0x4000);
    assert_eq!(cpu.bus.write_rom_at(nine, &[0]), Err(RomWriteError::NoBank { at: nine }));
    assert_eq!(cpu.bus.write_rom_at(Addr::banked(1, 0xFFFF), &[0x5A]), Ok(()));
    assert_eq!(cpu.bus.rom_at(end), 0x5A);
}

/// Audit §1.9(d): words 0x18 and 0x1C are read-only (HWREF Table 6-5). A word read of 0x18 is
/// the HSO output state of pins 0-15 (its high byte HSO8-15, not the LSI byte at 0x19), and
/// writes to 0x18 or 0x1C store nothing: 0x1C reads 0 until a manual-load read loads it.
#[test]
fn words_0x18_and_0x1c_are_read_only() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.periph.hso_pins = 0x0301;
    assert_eq!(cpu.bus.read65w(0x18, Space::Data), 0x0301);
    cpu.bus.write65w(0x1C, 0x1234, Space::Data);
    cpu.bus.write65(0x1C, 0x56, Space::Data);
    cpu.bus.write65w(0x18, 0xFFFF, Space::Data);
    assert_eq!(cpu.bus.read65w(0x1C, Space::Data), 0);
    assert_eq!(cpu.bus.read65(0x1C, Space::Data), 0);
    assert_eq!(cpu.bus.read65w(0x18, Space::Data), 0x0301);
}

// --------------------------------------------- CAM write reservation and manual load (0x1B)

/// Reserves slots `n` down to 0 as P3M's boot loop does (8:20d2-20f1): R set, then per slot
/// manual-load select, time and command into the buffer, the select's write bit; R cleared.
fn reserve_slots(cpu: &mut Cpu, n: u8, time: u16) {
    cpu.bus.write65(0x1B, 0x80, Space::Data);
    for slot in (0..=n).rev() {
        cpu.bus.write65(0x1F, 0x40 | slot, Space::Data);
        hso(cpu, time, slot);
        cpu.bus.write65(0x1F, 0xC0 | slot, Space::Data);
    }
    cpu.bus.write65(0x1B, 0x00, Space::Data);
    cpu.bus.write65(0x1F, 0x00, Space::Data);
}

/// 0x1B after reset: 30 slots free, R clear (0x1E; FACT: HWREF Table 6-14, C2). Writing it
/// sets only R (b7); the read reports it.
#[test]
fn used_slot_count_reads_0x1e_and_only_b7_is_writable() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    assert_eq!(cpu.bus.read65(0x1B, Space::Data), 0x1E);
    cpu.bus.write65(0x1B, 0xFF, Space::Data);
    assert_eq!(cpu.bus.read65(0x1B, Space::Data), 0x9E);
    cpu.bus.write65(0x1B, 0x7F, Space::Data);
    assert_eq!(cpu.bus.read65(0x1B, Space::Data), 0x1E);
}

/// Sixteen slots reserved through manual load leave 14 for auto-load: b4-b0 read 14 with the
/// reserved slots holding their commands, the 15th auto-load command waits in the buffer and
/// IOS b0 reports the CAM full (FACT: HWREF Table 6-14, 6-5.9.2.3-4; P3M's boot loop).
#[test]
fn reserved_slots_are_closed_to_auto_load() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    reserve_slots(&mut cpu, 15, 0x8000);
    let cam = &cpu.bus.x65.as_deref().unwrap().cam;
    assert_eq!((cam.reserved(), cam.used()), (0xFFFF, 16));
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x1F, 14);
    for i in 0..15u16 {
        hso(&mut cpu, 0x9000 + i, 0x16);
        cpu.tick_halted(32);
    }
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!((x.cam.used(), x.cam.hold.is_some()), (30, true), "14 auto-loads landed, the 15th waits");
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x1F, 0);
    assert_eq!(cpu.bus.peek65(8, 0x0A) & 0x81, 0x81, "IOS: CAM full, buffer full");
    hso(&mut cpu, 0x9100, 0x16);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().cam.overwritten, 1, "a command written over the waiting one is counted");
}

/// A reserved slot's command still executes on its match and empties the slot, which stays
/// reserved: the count of free slots does not rise (FACT: HWREF 6-42, "incremented when an
/// unreserved time-slot is ... emptied"). A reset clears every reservation.
#[test]
fn a_reserved_slot_fires_and_stays_reserved_until_reset() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    let t = cpu.bus.x65.as_deref().unwrap().master_timer() as u16;
    reserve_slots(&mut cpu, 0, t.wrapping_add(4));
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x1F, 29);
    clock_to(&mut cpu, t.wrapping_add(4));
    let cam = &cpu.bus.x65.as_deref().unwrap().cam;
    assert_eq!((cam.used(), cam.reserved()), (0, 1), "fired, slot 0 still reserved");
    assert_eq!(cpu.bus.periph.hso_fired, 1);
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x1F, 29);
    cpu.reset();
    assert_eq!(cpu.bus.peek65(8, 0x1B), 0x1E);
}

/// Manual-load mode: the buffer waits rather than auto-loading; the select's write bit puts it
/// in the chosen slot (b5 then reads that slot full), and the clear bit (b5 of 0x1F) empties it.
/// With R clear nothing is reserved.
#[test]
fn manual_load_writes_and_clears_the_selected_slot() {
    let mut cpu = irq_machine(&[NOP], &[NOP]);
    cpu.bus.write65(0x1F, 0x40 | 7, Space::Data);
    hso(&mut cpu, 0x9000, 0x16);
    cpu.tick_halted(64);
    assert!(cpu.bus.x65.as_deref().unwrap().cam.hold.is_some(), "the buffer waits in manual mode");
    assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x20, 0, "slot 7 empty");
    cpu.bus.write65(0x1F, 0xC0 | 7, Space::Data);
    let cam = &cpu.bus.x65.as_deref().unwrap().cam;
    assert_eq!((cam.slots[7].map(|c| c.time), cam.hold, cam.reserved()), (Some(0x9000), None, 0));
    assert_eq!(cpu.bus.peek65(8, 0x1B), 0x20 | 29, "slot 7 full, 29 free");
    cpu.bus.write65(0x1F, 0x60 | 7, Space::Data);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().cam.slots[7], None);
    assert_eq!(cpu.bus.peek65(8, 0x1B), 30);
}

/// P3M's boot loop (8:20d2-20f1) reserves slots 15 down to 0 (research/08-emulator-notes/
/// audit-2026-11-30-traces.md §1.3), which leaves 14 slots for its auto-load commands.
#[test]
fn p3m_boot_reserves_slots_15_to_0() {
    let Some(mut cpu) = machine("P3MA/roms/P3M.bin") else { return };
    run_to(&mut cpu, 8, 0x20F4, None, 200_000, "P3M");
    let cam = &cpu.bus.x65.as_deref().unwrap().cam;
    assert_eq!((cam.reserved(), cam.reserve), (0xFFFF, false));
}

/// An expander output bit pin (`lso_x`) reads the byte the module last wrote to the LSO register,
/// where a read of the address gives the inputs; an expander input bit pin (`lsi_x`) reads LSI
/// as the last refresh shifted it in, and a line the host drives there (a driver's monitor,
/// `[plant.inputs] monitors`) takes the place of the loopback's bit at the next refresh.
#[test]
fn expander_bit_pins_read_the_output_written_and_the_input_driven() {
    use eec_emu::ledger::{Pin, PinReading};
    let mut cpu = irq_machine(&[], &[]);
    let refresh = |cpu: &mut Cpu| {
        for _ in 0..EXPANDER_REFRESH_STATES {
            cpu.tick_halted(1);
        }
    };
    cpu.bus.write65(0x15, 0xA1, Space::Data);
    cpu.bus.write65(0x1D, 0x01, Space::Data);
    refresh(&mut cpu);
    let a5 = Pin::parse("lso_x:A.5").unwrap();
    assert_eq!(a5, Pin::LsoX { reg: 0, bit: 5 });
    assert_eq!((a5.reading(&cpu.bus), Pin::LsoX { reg: 0, bit: 6 }.reading(&cpu.bus)), (PinReading::Level(true), PinReading::Level(false)));
    assert!(a5.is_output() && a5.output_on(0, 0, &cpu.bus));
    assert_eq!(Pin::parse("lso_x:D.0").unwrap().reading(&cpu.bus), PinReading::Level(true));
    // Under the loopback LSI A is LSO A's low seven bits with bit 7 set: bit 4 reads 0.
    let a4 = Pin::parse("lsi_x:A.4").unwrap();
    assert_eq!((a4, a4.is_output()), (Pin::LsiX { reg: 0, bit: 4 }, false));
    assert_eq!(a4.reading(&cpu.bus), PinReading::Level(false));
    cpu.bus.x65.as_deref_mut().unwrap().drive_lsi(0, 4, Some(true));
    assert_eq!(a4.reading(&cpu.bus), PinReading::Level(false), "not before the next refresh");
    refresh(&mut cpu);
    assert_eq!(a4.reading(&cpu.bus), PinReading::Level(true));
    assert_eq!(cpu.bus.read65(0x15, Space::Data), 0xB1, "the other bits stay the loopback's");
    assert_eq!((a5.to_string(), a4.to_string()), ("lso_x:A.5".to_string(), "lsi_x:A.4".to_string()));
    for bad in ["lso_x:E.1", "lso_x:A.8", "lsi_x:a.1", "lso_x:A", "lsi_x:0x15.1"] {
        assert!(Pin::parse(bad).is_err(), "{bad}");
    }
}
