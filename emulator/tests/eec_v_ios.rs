//! EEC-V build plan V2a: the I/O expander's loopback rule (D7), the device windows and
//! data-bank-1 RAM (D8), the ROM-write log (X5) and the side-effect-free SFR peeks, on the
//! public banked images. The addresses come from the family notes in
//! `research/02-processors/8065/v2-groundwork/` (FACT rows cited per test).
//!
//! Images live in the research corpus. A test skips only when the corpus directory is absent;
//! with the corpus present, a missing image fails it (`common::required`).
mod common;

use eec_emu::bus65::{window_at, HostNote, LsiModel, Space, WindowKind, BANK1_RAM, EXPANDER_REFRESH_STATES};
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

/// H1-H3 (README §f.1, CDAN4-67): the rule answers every traced LSI A check; B-D read 0.
#[test]
fn loopback_meets_every_traced_lsi_check() {
    let a = |lso: u8| LsiModel::Loopback.inputs([lso, 0x55, 0xAA, 0x0C])[0];
    // H1: the tick loopback.
    assert_eq!(a(0xE4), 0x64);
    // H2: 0xE5 gives low 7 bits 0x65; code|0x40 gives code|0xC0; 0xE7 gives 0x67; 0xE1 gives 0xE1.
    assert_eq!(a(0xE5) & 0x7F, 0x65);
    for code in 0..0x40u8 {
        assert_eq!(a(code | 0x40), code | 0xC0, "code {code:#04x}");
    }
    assert_eq!(a(0xE7), 0x67);
    assert_eq!(a(0xE1), 0xE1);
    assert_eq!(&LsiModel::Loopback.inputs([0xE4, 0x55, 0xAA, 0x0C])[1..], &[0, 0, 0]);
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
