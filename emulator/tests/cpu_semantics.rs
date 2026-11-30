//! M1/M2/M3 semantic tests: hand-assembled 8061 snippets checked against Ford's
//! Software Manual Table 3-3/3-4 flag rules, plus A9L's own checksum routine.
mod common;

use eec_emu::{machine_with_rom, Cpu};

/// Load `prog` at 0x2000 (rest of a 32 KiB image = FF) with the watchdog disabled.
fn machine(prog: &[u8]) -> Cpu {
    let mut image = vec![0xFFu8; 0x8000];
    image[..prog.len()].copy_from_slice(prog);
    let mut cpu = machine_with_rom(&image).unwrap();
    cpu.bus.periph.watchdog_enabled = false;
    cpu
}

fn run(prog: &[u8], steps: usize) -> Cpu {
    let mut cpu = machine(prog);
    for _ in 0..steps {
        cpu.step();
    }
    cpu
}

fn w(cpu: &Cpu, a: u16) -> u16 {
    cpu.bus.peek16(a)
}

#[test]
fn add_signed_overflow_keeps_true_sign() {
    // ldw R30,#7fff ; ad2w R30,#1
    let c = run(&[0xA1, 0xFF, 0x7F, 0x30, 0x65, 0x01, 0x00, 0x30], 2);
    assert_eq!(w(&c, 0x30), 0x8000);
    assert!(c.f.v && c.f.vt, "V and VT set on overflow");
    assert!(!c.f.n, "N is the algebraically correct sign (positive) despite MSB=1");
    assert!(!c.f.c && !c.f.z);
}

#[test]
fn add_carry_and_zero() {
    // ldw R30,#ffff ; ad2w R30,#1
    let c = run(&[0xA1, 0xFF, 0xFF, 0x30, 0x65, 0x01, 0x00, 0x30], 2);
    assert_eq!(w(&c, 0x30), 0);
    assert!(c.f.z && c.f.c && !c.f.v);
}

#[test]
fn compare_carry_means_no_borrow() {
    // ldw R30,#5 ; cmpw R30,#7   (5 - 7: borrow -> C=0, negative)
    let c = run(&[0xA1, 0x05, 0x00, 0x30, 0x89, 0x07, 0x00, 0x30], 2);
    assert!(!c.f.c && c.f.n && !c.f.z);
    assert_eq!(c.f.psw() & 0x0006, 0x0004, "N+Z=1, C·!Z=0");
    // ldw R30,#5 ; cmpw R30,#3   (no borrow -> C=1) ; jgtu taken
    let c = run(&[0xA1, 0x05, 0x00, 0x30, 0x89, 0x03, 0x00, 0x30, 0xD9, 0x10], 3);
    assert!(c.f.c && !c.f.n);
    assert_eq!(c.pc, 0x200A + 0x10, "JGTU taken when C=1 and Z=0");
}

#[test]
fn adc_sbb_zero_flag_is_from_result_alone() {
    // INFERENCE (strong), see cpu.rs header: Ford's instruction pages ("one if result is zero")
    // win over Table 3-4's "ANDed with previous Z"; A9L's `sbbb; jne` code needs this.
    // ldw R30,#5 ; ldw R32,#0 ; ad2w R30,#0 (Z=0) ; adcw R32,#0 -> result 0 -> Z=1
    let c = run(&[0xA1, 5, 0, 0x30, 0xA1, 0, 0, 0x32, 0x65, 0, 0, 0x30, 0xA5, 0, 0, 0x32], 4);
    assert!(c.f.z, "ADC result 0 sets Z even though the previous Z was 0");
    // nonzero ADC result clears Z
    let c = run(&[0xA1, 0, 0, 0x30, 0xA1, 1, 0, 0x32, 0x65, 0, 0, 0x30, 0xA5, 0, 0, 0x32], 4);
    assert_eq!(w(&c, 0x32), 1);
    assert!(!c.f.z);
    // ldw R30,#5 ; ldw R32,#0 ; sb2w R30,#1 (C=1 no borrow, Z=0) ; sbbw R32,#0 -> 0 -> Z=1
    let c = run(&[0xA1, 5, 0, 0x30, 0xA1, 0, 0, 0x32, 0x69, 1, 0, 0x30, 0xB9, 0, 0, 0x32], 4);
    assert_eq!(w(&c, 0x32), 0);
    assert!(c.f.z);
}

#[test]
fn multiply_unsigned_and_signed() {
    // ldw R30,#1234 ; ml2w R30,#0100  -> R30:R32 = 0x0012_3400
    let c = run(&[0xA1, 0x34, 0x12, 0x30, 0x6D, 0x00, 0x01, 0x30], 2);
    assert_eq!((w(&c, 0x30), w(&c, 0x32)), (0x3400, 0x0012));
    // ldw R30,#ffff ; sml2w R30,#2 (FE prefix) -> -2 as dword
    let c = run(&[0xA1, 0xFF, 0xFF, 0x30, 0xFE, 0x6D, 0x02, 0x00, 0x30], 2);
    assert_eq!((w(&c, 0x30), w(&c, 0x32)), (0xFFFE, 0xFFFF));
    // ldb R30,#20 ; ml3b R40,R30,#10 (5D imm) -> R40 word = 0x200
    let c = run(&[0xB1, 0x20, 0x30, 0x5D, 0x10, 0x30, 0x40], 2);
    assert_eq!(w(&c, 0x40), 0x0200);
}

#[test]
fn divide_quotient_low_remainder_high() {
    // R30:R32 = 0x0001_0000 ; divw R30,#3 -> q=0x5555, r=1
    let c = run(&[0xA1, 0, 0, 0x30, 0xA1, 1, 0, 0x32, 0x8D, 3, 0, 0x30], 3);
    assert_eq!((w(&c, 0x30), w(&c, 0x32)), (0x5555, 0x0001));
    assert!(!c.f.v);
    // high half >= divisor -> overflow
    let c = run(&[0xA1, 0, 0, 0x30, 0xA1, 5, 0, 0x32, 0x8D, 3, 0, 0x30], 3);
    assert!(c.f.v && c.f.vt);
    // divb: R30 word 0x0107 / 0x10 -> q=0x10 (low byte), r=7 (high byte)
    let c = run(&[0xA1, 0x07, 0x01, 0x30, 0x9D, 0x10, 0x30], 2);
    assert_eq!(w(&c, 0x30), 0x0710);
}

#[test]
fn right_shift_sticky_bit() {
    // 7 >> 2: bits out 1 then 1 -> C=1, ST=1
    let c = run(&[0xA1, 7, 0, 0x30, 0x08, 2, 0x30], 2);
    assert_eq!(w(&c, 0x30), 1);
    assert!(c.f.c && c.f.st);
    // 6 >> 2: bits out 0 then 1 -> C=1, ST=0
    let c = run(&[0xA1, 6, 0, 0x30, 0x08, 2, 0x30], 2);
    assert!(c.f.c && !c.f.st);
    // asrw keeps the sign: 0x8000 >>a 4 = 0xF800
    let c = run(&[0xA1, 0, 0x80, 0x30, 0x0A, 4, 0x30], 2);
    assert_eq!(w(&c, 0x30), 0xF800);
}

#[test]
fn shift_count_from_register() {
    // ldb R20,#3 ; shlw R30 by R20 (count byte >= 16 means register) ; R30 = 1 << 3
    let c = run(&[0xB1, 3, 0x20, 0xA1, 1, 0, 0x30, 0x09, 0x20, 0x30], 3);
    assert_eq!(w(&c, 0x30), 8);
}

#[test]
fn left_shift_sets_overflow_on_sign_change() {
    let c = run(&[0xA1, 0, 0x40, 0x30, 0x09, 1, 0x30], 2);
    assert_eq!(w(&c, 0x30), 0x8000);
    assert!(c.f.v && !c.f.c);
}

#[test]
fn negate_most_negative_sets_v() {
    let c = run(&[0xA1, 0, 0x80, 0x30, 0x03, 0x30], 2);
    assert_eq!(w(&c, 0x30), 0x8000);
    assert!(c.f.v);
    let c = run(&[0xA1, 0, 0, 0x30, 0x03, 0x30], 2);
    assert!(c.f.c && c.f.z, "NEG 0: no borrow, zero");
}

#[test]
fn auto_increment_and_negative_short_index() {
    // ldw R40,#0300 ; ldw R30,#abcd ; stw R30,[R40++] ; ldb R34,[R40-1]
    let c = run(&[0xA1, 0x00, 0x03, 0x40, 0xA1, 0xCD, 0xAB, 0x30, 0xC2, 0x41, 0x30, 0xB3, 0x40, 0xFF, 0x34], 4);
    assert_eq!(w(&c, 0x300), 0xABCD);
    assert_eq!(w(&c, 0x40), 0x0302, "auto-increment by word size");
    assert_eq!(c.bus.peek8(0x34), 0xAB, "short index displacement is signed");
}

#[test]
fn long_index_off_zero_register_is_absolute() {
    // ldw R30,#1234 ; stw R30,[R0+0456] ; ldw R32,[R0+0456]
    let c = run(&[0xA1, 0x34, 0x12, 0x30, 0xC3, 0x01, 0x56, 0x04, 0x30, 0xA3, 0x01, 0x56, 0x04, 0x32], 3);
    assert_eq!(w(&c, 0x456), 0x1234);
    assert_eq!(w(&c, 0x32), 0x1234);
}

#[test]
fn zero_register_ignores_writes() {
    let c = run(&[0xA1, 0x34, 0x12, 0x00], 1); // ldw R0,#1234
    assert_eq!(w(&c, 0x00), 0);
}

#[test]
fn scall_ret_use_stack_at_0x10() {
    // ldw R10,#0200 ; scall 2009 ; (2006) sjmp self ; nop ; (2009) ldw R30,#1234 ; ret
    let prog = [0xA1, 0x00, 0x02, 0x10, 0x28, 0x03, 0x20, 0xFE, 0xFF, 0xA1, 0x34, 0x12, 0x30, 0xF0];
    let mut c = machine(&prog);
    c.step();
    c.step();
    assert_eq!(c.pc, 0x2009);
    assert_eq!(c.sp(), 0x01FE);
    assert_eq!(w(&c, 0x1FE), 0x2006);
    c.step();
    c.step();
    assert_eq!(c.pc, 0x2006);
    assert_eq!(c.sp(), 0x0200);
    assert_eq!(w(&c, 0x30), 0x1234);
}

#[test]
fn pushp_popp_restore_flags() {
    // ldw R10,#0200 ; stc ; pushp ; clc ; popp
    let c = run(&[0xA1, 0x00, 0x02, 0x10, 0xF9, 0xF2, 0xF8, 0xF3], 5);
    assert!(c.f.c);
    assert_eq!(c.sp(), 0x0200);
}

#[test]
fn djnz_loop() {
    // ldb R30,#5 ; clrb R31 ; incb R31 ; djnz R30,-5
    let mut c = machine(&[0xB1, 0x05, 0x30, 0x11, 0x31, 0x17, 0x31, 0xE0, 0x30, 0xFB]);
    for _ in 0..100 {
        if c.pc == 0x200A {
            break;
        }
        c.step();
    }
    assert_eq!(c.pc, 0x200A);
    assert_eq!(c.bus.peek8(0x31), 5);
}

#[test]
fn skip_jumps_over_next_byte() {
    // stc ; skip ; clc ; nop   -> C stays 1 (the clc is skipped)
    let c = run(&[0xF9, 0x00, 0xF8, 0xFF], 3);
    assert!(c.f.c);
    assert_eq!(c.pc, 0x2004);
}

#[test]
fn jvt_clears_vt() {
    // ldw R30,#7fff ; ad2w R30,#1 (V,VT) ; jvt +0
    let c = run(&[0xA1, 0xFF, 0x7F, 0x30, 0x65, 0x01, 0x00, 0x30, 0xDC, 0x00], 3);
    assert!(!c.f.vt);
}

#[test]
fn interrupt_entry_latency_and_reti() {
    let mut prog = vec![0xFFu8; 0x50];
    prog[0x00..0x02].copy_from_slice(&[0x20, 0x1E]); // sjmp 2020
    prog[0x12..0x14].copy_from_slice(&[0x40, 0x20]); // vector 2012 (timer ovf) -> 2040
    let main = [
        0xA1, 0x00, 0x02, 0x10, // 2020 ldw R10,#0200
        0xB1, 0x02, 0x08, //       2024 ldb R8,#02   (mask timer ovf)
        0xB1, 0x02, 0x09, //       2027 ldb R9,#02   (pending)
        0xFB, //                   202a ei
        0xFF, //                   202b nop (1st after EI)
        0xFF, //                   202c nop (2nd after EI) -> IRQ taken after this
        0xFF, //                   202d
    ];
    prog[0x20..0x20 + main.len()].copy_from_slice(&main);
    prog[0x40] = 0xF1; // 2040 reti
    let mut c = machine(&prog);
    for _ in 0..5 {
        c.step(); // sjmp, ldw, ldb, ldb, ei
    }
    assert_eq!(c.pc, 0x202B);
    c.step();
    assert_eq!(c.pc, 0x202C, "no interrupt after the 1st instruction following EI");
    c.step();
    assert_eq!(c.pc, 0x2040, "interrupt serviced after the 2nd instruction following EI");
    assert_eq!(w(&c, c.sp()), 0x202D, "PC pushed");
    assert!(c.f.i, "8061 does not clear PSW.I on vectoring");
    assert_eq!(c.bus.periph.int_pending & 0x02, 0, "pending bit cleared");
    assert_eq!(c.bus.peek8(0x0A) & 0x10, 0x10, "I/O status in-service bit set");
    c.step();
    assert_eq!(c.pc, 0x202D);
    assert_eq!(c.bus.peek8(0x0A) & 0x10, 0, "RETI ends service");
    assert_eq!(c.stats.interrupts[1], 1);
}

#[test]
fn a9l_rom_checksum_routine_sums_to_zero() {
    let Some(rom) = common::a9l_image() else { return };
    // Run Do_Csum (0x7844) until it reaches the compare at 0x785f; R3c holds the sum.
    let run_csum = |rom: &[u8]| {
        let mut c = machine_with_rom(rom).unwrap();
        c.bus.periph.watchdog_enabled = false;
        c.bus.write16(0x10, 0x0200);
        c.pc = 0x7844;
        for _ in 0..200_000 {
            if c.pc == 0x785F {
                return Some(c.bus.peek16(0x3C));
            }
            c.step();
        }
        None
    };
    assert_eq!(run_csum(&rom), Some(0), "stock A9L checksum must be zero");
    let mut bad = rom.clone();
    bad[0x1000] ^= 0x01;
    assert_ne!(run_csum(&bad), Some(0), "corrupted image must fail");
}

#[test]
fn a9l_boots_and_runs_stably() {
    let Some(rom) = common::a9l_image() else { return };
    let mut c = machine_with_rom(&rom).unwrap();
    for _ in 0..2_000_000 {
        c.step();
    }
    assert_eq!(c.stats.illegal, 0);
    assert_eq!(c.stats.watchdog_resets, 0, "strategy must keep the watchdog serviced");
    assert!(c.bus.periph.watchdog_kicks > 1000);
    assert!(c.stats.interrupts[5] > 1000, "1 ms HSO_1 tick should be running");
    assert!(c.stats.interrupts[1] > 0, "timer overflow interrupt should fire");
    assert_eq!(c.bus.stats.odd_word_accesses, 0);
    assert!(c.pc >= 0x2000);
}

#[test]
fn a9l_hw_check_cpu_self_test_passes() {
    // Ford's own "8061 CPU and RAM test routines" (HW_Check @827d): ADD/SUB/SHL carries, XOR,
    // AND, OR, ad3b via long index, ml3b, divb, NORM of 0 (expects count 0x1f), push/pop
    // through memory, indexed fetch.  Any failure branches to 837e; success reaches RAM_test 839a.
    let Some(rom) = common::a9l_image() else { return };
    let mut c = machine_with_rom(&rom).unwrap();
    for _ in 0..200_000 {
        c.step(); // let the strategy initialise its pointers (R72 etc.)
    }
    c.bus.periph.watchdog_enabled = false;
    c.f.i = false;
    c.bus.write16(0x10, 0x0060);
    c.pc = 0x827D;
    let mut outcome = None;
    for _ in 0..10_000 {
        match c.pc {
            0x837E => {
                outcome = Some(false);
                break;
            }
            0x839A => {
                outcome = Some(true);
                break;
            }
            _ => {}
        }
        c.step();
    }
    assert_eq!(outcome, Some(true), "HW_Check failed (PC {:04x})", c.pc);
}

#[test]
fn right_shift_sticky_rule_is_any_one_before_last() {
    // INFERENCE: ST = a 1 was shifted through C before the final shift (MCS-96 sticky rule).
    // Ford Table 3-4's wording ("a second 1 bit") is ambiguous; 5 >> 2 discriminates:
    // bits out = 1 then 0 -> C=0; ST=1 under this rule (would be 0 under a "two ones" reading).
    let c = run(&[0xA1, 5, 0, 0x30, 0x08, 2, 0x30], 2);
    assert_eq!(w(&c, 0x30), 1);
    assert!(!c.f.c);
    assert!(c.f.st);
}

#[test]
fn reti_runs_one_instruction_before_the_next_interrupt() {
    // FACT (SM 5-31, HWREF 5-41): RETI does not test for pending interrupts.
    let mut prog = vec![0xFFu8; 0x50];
    prog[0x00..0x02].copy_from_slice(&[0x20, 0x1E]); // sjmp 2020
    prog[0x12..0x14].copy_from_slice(&[0x40, 0x20]); // vector 2012 -> 2040
    prog[0x14..0x16].copy_from_slice(&[0x40, 0x20]); // vector 2014 -> 2040
    let main = [
        0xA1, 0x00, 0x02, 0x10, // ldw R10,#0200
        0xB1, 0x06, 0x08, //       ldb R8,#06  (mask bits 1, 2)
        0xB1, 0x06, 0x09, //       ldb R9,#06  (both pending)
        0xFB, //                   ei
    ];
    prog[0x20..0x20 + main.len()].copy_from_slice(&main);
    for k in 0..8 {
        prog[0x2B + 2 * k] = 0x17; // incb R30
        prog[0x2C + 2 * k] = 0x30;
    }
    prog[0x40] = 0xF1; // reti
    let mut c = machine(&prog);
    for _ in 0..7 {
        c.step(); // sjmp, ldw, ldb, ldb, ei, incb, incb -> first interrupt (bit 2)
    }
    assert_eq!(c.pc, 0x2040);
    assert_eq!(c.bus.peek8(0x30), 2);
    c.step(); // reti
    assert_ne!(c.pc, 0x2040, "RETI must not vector straight into the next pending interrupt");
    c.step(); // one base-level instruction, then bit 1 is taken
    assert_eq!(c.bus.peek8(0x30), 3);
    assert_eq!(c.pc, 0x2040);
}

#[test]
fn clrb_of_hsi_data_register_pops_the_fifo() {
    // FACT (SM CLRB page, 3-49): CLRB reads its operand before writing zero, so `clrb Rd`
    // loses the HSI data.  clrb R0D ; clrb R0D
    let mut c = machine(&[0x11, 0x0D, 0x11, 0x0D]);
    c.bus.periph.hsi_mask = 0x04;
    c.bus.periph.set_hsi_pins(0xFB);
    c.bus.periph.set_hsi_pins(0xFF);
    assert_eq!(c.bus.periph.hsi_queued(), 2);
    c.step();
    assert_eq!(c.bus.periph.hsi_queued(), 1);
    c.step();
    assert_eq!(c.bus.periph.hsi_queued(), 0);
}

/// Deep-dive audit 2026-11-30 §1.5: a watchdog that runs out during interrupt entry resets the
/// CPU before the ISR's first instruction (the entry's 21 states count), as on the 8065.
#[test]
fn watchdog_expiry_during_interrupt_entry_resets_before_the_isr() {
    use eec_emu::periph::WATCHDOG_STATES;
    use eec_emu::Event;
    // ei; then nops. Vectors read FF FF: the handler is at 0xFFFF.
    let build = |watchdog: bool| {
        let mut image = vec![0xFFu8; 0x8000];
        image[0] = 0xFB;
        let mut cpu = machine_with_rom(&image).unwrap();
        cpu.bus.periph.watchdog_enabled = watchdog;
        cpu.step();
        cpu.bus.periph.int_mask = 0x01;
        cpu.bus.periph.int_pending = 0x01;
        cpu
    };
    // Where the entry falls, from a twin without the watchdog.
    let mut twin = build(false);
    let entry_end = (0..4)
        .find_map(|_| matches!(twin.step(), Event::Interrupt { .. }).then_some(twin.states))
        .expect("the interrupt is taken");
    // The watchdog has counted every state since load (nothing references 0x05). Pad so the
    // instruction ends 10 states short of expiry and the entry's 21 run past it.
    let mut cpu = build(true);
    let pad = WATCHDOG_STATES - (entry_end - 21) - 10;
    cpu.tick_halted(pad as u32);
    let ev = (0..4).map(|_| cpu.step()).find(|e| !matches!(e, Event::None));
    assert_eq!(ev, Some(Event::WatchdogReset));
    assert_eq!(cpu.stats.watchdog_resets, 1);
}

/// Deep-dive audit 2026-11-30 §1.9(b): SKIP behind a sign prefix (`FE 00 xx`) still skips the
/// byte after the 00, because the prefix "performs no operation" on any instruction but MUL/DIV
/// (HWREF 5-5.3, p.5-56). Without a prefix SKIP resumes two bytes on, as before.
#[test]
fn skip_behind_a_sign_prefix_skips_the_next_byte() {
    let cpu = run(&[0xFE, 0x00, 0xAA, 0xFF], 1);
    assert_eq!(cpu.pc, 0x2003);
    let cpu = run(&[0x00, 0xAA, 0xFF], 1);
    assert_eq!(cpu.pc, 0x2002);
}

/// Deep-dive audit 2026-11-30 §1.9(a): a DIVUB whose destination is the last register (0xFF, a
/// misaligned form SWMAN 4-4 forbids) puts its remainder in register 0x00, inside the register
/// address as on the 8065, not in external RAM at 0x0100.
#[test]
fn divub_remainder_wraps_inside_the_register_file() {
    // divub RFF,R30 with R30 = 2 and the dividend word at 0xFF = 7.
    let mut cpu = machine(&[0x9C, 0x30, 0xFF]);
    cpu.bus.mem[0x30] = 2;
    cpu.bus.mem[0xFF] = 7;
    cpu.bus.mem[0x100] = 0;
    cpu.step();
    assert_eq!(cpu.bus.mem[0xFF], 3, "quotient");
    assert_eq!(cpu.bus.mem[0x100], 0, "nothing written outside the register file");
}
