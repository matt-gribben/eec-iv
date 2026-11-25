//! EEC-V V1 proof 1 (`docs/plans/eec-v.md` §5): the `sfr-0x100` test programs against the
//! results logged on real modules (`research/09-calibrations/roms/test-programs/sfr-0x100/`).
//!
//! The logs are `.xls` files; the values below were read from them with xlrd and are cited by
//! file and column. Two modules were logged:
//! - **VILE**: odd word-direct references reach RAM bank 1 (HWREF Table 6-6), the emulator's
//!   default ([`WordDirectA0::SelectsOddBank`]);
//! - **P3M**: A0 of a word-direct reference is ignored, so odd registers below 0x24 reach the
//!   SFRs ([`WordDirectA0::IgnoredEvenBank`]).
//!
//! `0x100_v002` ships with every test switched off (the word at 0x2324, `S.T_Mode_Flgs`, is 0);
//! the logger switched tests on one at a time while logging. Each run here patches one bit.
//!
//! In P3M mode an odd register below 0x24 is a byte reference to that SFR, read back with 0xFF
//! above it (`cpu65.rs` `rd_reg`; INFERENCE from this log). Some results then read live inputs;
//! the P3M test sets them to the levels the log implies: expander inputs A-C 0x00 and D 0x02,
//! HSI pins 0xDE.
//!
//! Not reproduced (reported, not asserted):
//! - VILE `SFR1E_Rslt` logs 0xFF1F throughout; the emulator gives 0xFF00, which is the HWREF
//!   reset value of the HSO last-slot-used register (Table 6-23). Why VILE reads 0x1F is UNKNOWN.
//! - P3M `R10E_AIncr_OpB_Rslt` logs 0xFF80: byte 0x0F (timed A/D result high byte) read 0x80.
//!   The timed A/D is not modelled (V2), so the emulator reads 0x00.
//! - P3M `SFR0A_Rslt` logs 0xFFE9 from the indirect test on (bits 0 and 7: HSO holding buffer
//!   full after the byte write to 0x0D); the emulator has no separate holding-buffer flag (bit 7).
mod common;

use eec_emu::bus65::{LsiModel, WordDirectA0};
use eec_emu::{machine_with_rom, Cpu, CpuKind};

fn run(name: &str, enable: u16, mode: WordDirectA0) -> Option<Cpu> {
    run_with(name, enable, mode, |_| {})
}

fn run_with(name: &str, enable: u16, mode: WordDirectA0, setup: impl Fn(&mut Cpu)) -> Option<Cpu> {
    let mut rom = common::required(&format!("roms/test-programs/sfr-0x100/{name}"))?;
    if name.contains("v002") {
        // `2323: ldw R40,#flags`: the immediate at 0x2324 (file offset 0x324) enables the tests.
        rom[0x324] = enable as u8;
        rom[0x325] = (enable >> 8) as u8;
    }
    let mut cpu = machine_with_rom(&rom).unwrap();
    assert_eq!(cpu.kind(), CpuKind::I8065, "{name} is 8065 code (vectors to 0x205F, SP at R20)");
    cpu.bus.x65.as_deref_mut().unwrap().word_direct_a0 = mode;
    setup(&mut cpu);
    // One pass of the test sequence is about 300 instructions; run many passes.
    for _ in 0..200_000 {
        cpu.step();
    }
    assert_eq!(cpu.stats.illegal, 0);
    assert_eq!(cpu.stats.watchdog_resets, 0, "the program services the watchdog every pass");
    Some(cpu)
}

fn w(c: &Cpu, a: u16) -> u32 {
    c.bus.mem[a as usize] as u32 | (c.bus.mem[a as usize + 1] as u32) << 8
}

/// Payload of `0x100_v001` (its PAYLOAD sheet): Mode_Result 0x0410, Seq_Cmplt 0x0402, 8061/5
/// 0x0403.
#[test]
fn v001_matches_the_vile_and_p3m_logs() {
    // FACT: "0x100_v001 2021_Apr_05_16-37-14 VILE.xls", Mode_Result last sample 100 (two earlier
    // samples read 15162); "... P3M FF.xls" and "... P3M 00.xls", Mode_Result 15162 in every
    // sample after start-up; Seq_Cmplt 1 and 8061/5 = 5 in all three.
    for (mode, logged) in [(WordDirectA0::SelectsOddBank, 100), (WordDirectA0::IgnoredEvenBank, 15162)] {
        let Some(c) = run("0x100_v001.bin", 0, mode) else { return };
        assert_eq!(w(&c, 0x410), logged, "{mode:?}");
        assert_eq!(c.bus.mem[0x402], 1, "Seq_Cmplt");
        assert_eq!(c.bus.mem[0x403], 5, "8061/5: the program found the 8065 stack at 0x20");
    }
}

/// v002 results (PAYLOAD sheet of `0x100_v002.xls`): (enable bit, result address, bytes).
const RESULTS: [(u8, u16, u8, &str); 10] = [
    (0, 0x502, 2, "R102_Drct_OpA_Rslt"),
    (1, 0x518, 2, "R118_Drct_OpB_Rslt"),
    (2, 0x51C, 2, "R11C_Drct_OpAB_RsltA"),
    (3, 0x50A, 2, "R10A_Immdt_OpB_Rslt"),
    (4, 0x50C, 2, "R10C_Indrt_OpB_Rslt"),
    (5, 0x50E, 2, "R10E_AIncr_OpB_Rslt"),
    (6, 0x510, 4, "R110_SIndx_OpB_Rslt"),
    (7, 0x51A, 2, "R11A_LIndx_OpB_Rslt"),
    (8, 0x514, 4, "R114_SIndx_OpD_Rslt"),
    (9, 0x51E, 2, "R11E_LIndx_OpD_Rslt"),
];

/// SFR read-back columns and the value both VILE logs show in every sample. FACT: "0x100_v002
/// 2021_Apr_05_15-09-51 VILE 00.xls" and "... 15-21-59 VILE FF.xls".
const VILE_SFRS: [(u16, u32, &str); 12] = [
    (0x402, 0x0000, "SFR02_Rslt"),
    (0x418, 0x0000, "SFR18_Rslt"),
    (0x41C, 0x0000, "SFR1C_Rslt"),
    (0x408, 0xFF00, "SFR08_Rslt"),
    (0x40A, 0xFF68, "SFR0A_Rslt"),
    (0x40C, 0xFF00, "SFR0C_Rslt"),
    (0x40E, 0x0000, "SFR0E_Rslt"),
    (0x410, 0x0000, "SFR10_Rslt"),
    (0x412, 0x0000, "SFR12_Rslt"),
    (0x414, 0x0000, "SFR14_Rslt"),
    (0x416, 0x0000, "SFR16_Rslt"),
    (0x41A, 0xFF00, "SFR1A_Rslt"),
];

fn result(c: &Cpu, addr: u16, bytes: u8) -> u32 {
    if bytes == 4 {
        w(c, addr) | w(c, addr + 2) << 16
    } else {
        w(c, addr)
    }
}

/// FACT (both VILE logs): each enabled test logs 0x64 ("x64 d100=Supported"); a test switched off
/// logs the default 0x5555 (0x55555555 for the 4-byte results); Aincr_Val reads 0x3B3C once the
/// auto-increment test has run; Seq_Cmplt 1; 8061/5 = 5.
#[test]
fn v002_matches_the_vile_logs_test_by_test() {
    for &(bit, addr, _, name) in &RESULTS {
        let Some(c) = run("0x100_v002.bin", 1 << bit, WordDirectA0::SelectsOddBank) else { return };
        for &(_, a, b, other) in &RESULTS {
            let expect = if a == addr {
                0x64
            } else if (bit == 2 && a == 0x508) || (bit == 6 && a == 0x512) || (bit == 8 && a == 0x516) {
                continue; // second result of the same test, checked below
            } else if b == 4 {
                0x5555_5555
            } else {
                0x5555
            };
            assert_eq!(result(&c, a, b), expect, "test {name}: column {other}");
        }
        if bit == 2 {
            assert_eq!(w(&c, 0x508), 0x64, "R108_Drct_OpAB_RsltB");
        }
        for &(a, logged, col) in &VILE_SFRS {
            assert_eq!(w(&c, a), logged, "test {name}: column {col}");
        }
        assert_eq!(w(&c, 0x60E), if bit == 5 { 0x3B3C } else { 0 }, "Aincr_Val");
        assert_eq!((c.bus.mem[0x600], c.bus.mem[0x601]), (1, 5), "Seq_Cmplt, 8061/5");
    }
}

/// FACT: "0x100_v002 2021_Apr_05_15-32-30 P3M.xls", the value each result column held while
/// its test was switched on (all ten tests were switched on one at a time, as on VILE).
/// `None`: not reproduced (see the module docs).
const P3M_LOGGED: [Option<u32>; 10] = [
    Some(0xFFFC), // R102: byte 0x03, BIDI, reads 111111XX (logged 0xFFFC-0xFFFE; low 2 bits masked)
    Some(0xFF00), // R118: byte 0x19, expander input C
    Some(0xFF02), // R11C (and R108 = 0xFF02): byte 0x1D, expander input D, copied to byte 0x09
    Some(0xFFDE), // R10A: byte 0x0B, HSI sample register
    Some(0xFF00), // R10C: byte 0x0D, HSI data holding register
    None,         // R10E: logged 0xFF80
    Some(0x0001_FE00), // R110: bank select byte 0x11 (0) -> 0xFF00 x 2
    Some(0xC448), // R11A: 0xFF1E - 0x3AD6; byte 0x1B (HSO used slot count) reads 0x1E
    Some(0xFF00_FF00), // R114: bytes 0x15 and 0x17, expander inputs A and B
    Some(0xFF64), // R11E: byte 0x1F, written 0x64 by the test
];

#[test]
fn v002_matches_the_p3m_log_with_a0_ignored() {
    for (&(bit, addr, bytes, name), logged) in RESULTS.iter().zip(P3M_LOGGED) {
        let Some(c) = run_with("0x100_v002.bin", 1 << bit, WordDirectA0::IgnoredEvenBank, |c| {
            c.bus.x65.as_deref_mut().unwrap().set_lsi_model(LsiModel::Fixed([0x00, 0x00, 0x00, 0x02]));
            c.bus.periph.set_hsi_pins(0xDE);
        }) else {
            return;
        };
        let got = result(&c, addr, bytes);
        match logged {
            Some(v) if bit == 0 => assert_eq!(got & !3, v, "{name}"),
            Some(v) => assert_eq!(got, v, "{name}"),
            None => eprintln!("{name}: emulated {got:#x}, logged 0xff80 (not reproduced)"),
        }
        if bit == 2 {
            assert_eq!(w(&c, 0x508), 0xFF02, "R108_Drct_OpAB_RsltB");
        }
        assert_eq!((c.bus.mem[0x600], c.bus.mem[0x601]), (1, 5), "Seq_Cmplt, 8061/5");
    }
}
