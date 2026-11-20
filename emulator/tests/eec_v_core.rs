//! 8065 (EEC-V) core semantics on small synthetic images: the decoder (C2), PSW and stacks (C1,
//! C3), register banking (C4, HWREF Table 6-6), flag rules (C5), memory banking (M1-M2), the SFR
//! width dispatch (P1), the I/O status register (P2) and the 8065 watchdog.
//! Each test names its source; the images are built here, so nothing depends on the corpus.

use eec_emu::bus65::{Space, WordDirectA0, WATCHDOG_COUNT, WATCHDOG_TICK_STATES};
use eec_emu::decode::{decode, Kind};
use eec_emu::{decode_8065, machine_with_rom, Cpu, CpuKind, Event};

const CODE: u16 = 0x2100;

/// A 112 KB two-bank image: file slot 0 is bank 1 (header `27 FE 0C 20`), slot 1 is the boot
/// bank 8 (`FF FA` then `ljmp 2100`). `code` is placed at 8:2100; `bank1` and `bank8` hold
/// (address, bytes) patches.
fn image(code: &[u8], bank1: &[(u16, &[u8])], bank8: &[(u16, &[u8])]) -> Vec<u8> {
    let mut img = vec![0xFFu8; 0x1C000];
    let (b1, b8) = img.split_at_mut(0xE000);
    b1[..4].copy_from_slice(&[0x27, 0xFE, 0x0C, 0x20]);
    // 2002: E7 disp16 -> 2100 (next = 2005).
    b8[..5].copy_from_slice(&[0xFF, 0xFA, 0xE7, 0xFB, 0x00]);
    let at = |a: u16| a as usize - 0x2000;
    b8[at(CODE)..at(CODE) + code.len()].copy_from_slice(code);
    for (a, bytes) in bank1 {
        b1[at(*a)..at(*a) + bytes.len()].copy_from_slice(bytes);
    }
    for (a, bytes) in bank8 {
        b8[at(*a)..at(*a) + bytes.len()].copy_from_slice(bytes);
    }
    img
}

fn machine(code: &[u8], bank1: &[(u16, &[u8])], bank8: &[(u16, &[u8])]) -> Cpu {
    let mut cpu = machine_with_rom(&image(code, bank1, bank8)).unwrap();
    assert_eq!(cpu.kind(), CpuKind::I8065);
    assert_eq!(cpu.bus.image.as_ref().unwrap().bank_map, [1, 8]);
    cpu.step(); // nop
    cpu.step(); // di
    cpu.step(); // ljmp 2100
    assert_eq!(cpu.pc, CODE);
    cpu
}

/// Run until the PC reaches `CODE + len` (the end of the test code).
fn run(cpu: &mut Cpu, len: usize) {
    for _ in 0..100_000 {
        if cpu.pc == CODE + len as u16 {
            return;
        }
        let ev = cpu.step();
        assert!(!matches!(ev, Event::Illegal { .. }), "{ev:?}");
    }
    panic!("code did not finish (pc {:04x})", cpu.pc);
}

fn w(cpu: &Cpu, a: u16) -> u16 {
    cpu.bus.mem[a as usize] as u16 | (cpu.bus.mem[a as usize + 1] as u16) << 8
}

fn dec(bytes: &[u8]) -> eec_emu::Instr {
    decode_8065(0x2000, |a| bytes.get((a - 0x2000) as usize).copied().unwrap_or(0xFF))
}

// ------------------------------------------------------------------------- decoder (C2)

#[test]
fn rombank_is_a_two_byte_prefix_decoded_with_its_instruction() {
    let i = dec(&[0x10, 0x01, 0xEF, 0x39, 0x92]);
    assert_eq!(i.rombank, Some(1));
    assert_eq!(i.len, 5);
    assert!(matches!(i.kind, Kind::Call { target: 0xB23E }));
    assert_eq!(i.to_string(), "rombank 1; call  b23e");
    // A second ROMBANK is not a defined form.
    assert!(matches!(dec(&[0x10, 0x01, 0x10, 0x08, 0xF0]).kind, Kind::Illegal(0x10)));
}

#[test]
fn fe_is_alt_before_a_stack_instruction_and_signd_elsewhere() {
    for (op, alt) in [(0xF0, true), (0xF1, true), (0xF2, true), (0xF3, true), (0xEF, true), (0x28, true), (0xC8, true), (0xCC, true), (0x6C, false), (0x8C, false)] {
        let i = dec(&[0xFE, op, 0x30, 0x32, 0x34]);
        assert_eq!((i.alt, i.signed), (alt, !alt), "FE {op:02x}");
    }
    assert_eq!(dec(&[0xFE, 0xF1]).to_string().trim(), "reteialt");
}

#[test]
fn bank_and_retei_opcodes_and_the_8061_decoder_is_unchanged() {
    for (op, n) in [(0xF4, 0), (0xF5, 1), (0xF6, 2), (0xFD, 3)] {
        assert_eq!(dec(&[op]).kind, Kind::Bank(n));
        assert!(matches!(decode(0x2000, |_| op).kind, Kind::Illegal(_)), "8061 {op:02x}");
    }
    assert_eq!(dec(&[0xF1]).kind, Kind::Retei);
    assert_eq!(decode(0x2000, |_| 0xF1).kind, Kind::Reti);
    let i = decode(0x2000, |a| [0x10, 0x01, 0xF0][(a - 0x2000) as usize]);
    assert!(matches!(i.kind, Kind::Illegal(0x10)) && i.rombank.is_none());
}

// ------------------------------------------------------------------------- PSW, stacks (C1, C3)

#[test]
fn reset_psw_is_0x6000_and_the_stack_pointer_is_at_0x20() {
    // ldw R20,0200; push 1234
    let mut cpu = machine(&[0xA1, 0x00, 0x02, 0x20, 0xC9, 0x34, 0x12], &[], &[]);
    assert_eq!(cpu.psw(), 0x6000, "FACT: HWREF §6-5.13.6, bank 8, RAM bank 0, I clear");
    run(&mut cpu, 7);
    assert_eq!(cpu.sp(), 0x01FE);
    assert_eq!(w(&cpu, 0x01FE), 0x1234);
    assert_eq!(w(&cpu, 0x10), 0, "nothing goes through the 8061 SP at 0x10");
}

#[test]
fn pushp_and_popp_carry_the_program_and_ram_bank_bits() {
    // ldw R20,0200; bank2; pushp; bank0; popp; pushp (copy) ; pop R30
    let code = [0xA1, 0x00, 0x02, 0x20, 0xF6, 0xF2, 0xF4, 0xF3, 0xF2, 0xCC, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, 6);
    let pushed = w(&cpu, 0x01FE);
    assert_eq!(pushed & 0x7F00, 0x6200, "bit 14 set, MB 8, RB 2");
    run(&mut cpu, 8);
    assert_eq!(cpu.r65.rb, 2, "POPP restored RB");
    run(&mut cpu, code.len());
    // pop R30 ran in RAM bank 2: byte/word direct register mapping follows RB (word: pair 2/3).
    assert_eq!(w(&cpu, 0x0230) & 0x7F00, 0x6200);
}

#[test]
fn alt_stack_instructions_use_the_asp_at_0x22() {
    // ldw R20,0200; ldw R22,0180; push(alt) 5555 ; pop(alt) R30
    let code = [0xA1, 0x00, 0x02, 0x20, 0xA1, 0x80, 0x01, 0x22, 0xFE, 0xC9, 0x55, 0x55, 0xFE, 0xCC, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, 12);
    assert_eq!((cpu.sp(), w(&cpu, 0x22)), (0x0200, 0x017E));
    assert_eq!(w(&cpu, 0x017E), 0x5555);
    run(&mut cpu, code.len());
    assert_eq!((w(&cpu, 0x30), w(&cpu, 0x22)), (0x5555, 0x0180));
}

// ------------------------------------------------------------------------- register banks (C4)

/// HWREF Table 6-6: byte direct uses bank RB; word direct uses the pair chosen by RB bit 1 with
/// A0 choosing its odd bank; a 16-bit address below 0x400 is physical; x00/x01 of banks 1-3 read 0.
#[test]
fn table_6_6_register_mapping() {
    let code = [
        0xF5, // bank1
        0xB1, 0x11, 0x40, // ldb R40,11 -> 0x140
        0xA1, 0x22, 0x22, 0x40, // ldw R40,2222 -> pair 0/1, even -> 0x040
        0xA1, 0x33, 0x33, 0x43, // ldw R43,3333 -> odd bank 1 -> 0x142
        0xF6, // bank2
        0xA1, 0x44, 0x44, 0x41, // ldw R41,4444 -> pair 2/3, odd -> 0x340
        0xF4, // bank0
        0xA1, 0x40, 0x03, 0x30, // ldw R30,0340
        0xA2, 0x30, 0x32, // ldw R32,[R30] -> physical 0x340
        0xA1, 0x55, 0x55, 0x00, // ldw R0,5555 (zero register: ignored)
        0xA1, 0x00, 0x01, 0x34, // ldw R34,0100
        0xC2, 0x34, 0x32, // stw R32,[R34] -> 0x100 is read-only zero
        0xA2, 0x34, 0x36, // ldw R36,[R34]
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert_eq!(cpu.bus.mem[0x140], 0x11);
    assert_eq!(w(&cpu, 0x040), 0x2222);
    assert_eq!(w(&cpu, 0x142), 0x3333);
    assert_eq!(w(&cpu, 0x340), 0x4444);
    assert_eq!(w(&cpu, 0x32), 0x4444);
    assert_eq!(w(&cpu, 0x36), 0, "zero register at 0x100");
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.bankn, [1, 1, 1, 0]);
}

// ------------------------------------------------------------------------- flags (C5)

#[test]
fn multiply_clears_v_and_copies_c_into_st() {
    // FACT: SWMAN Table 3-4 ("V-flag ... cleared (8065)"), ML2W ("ST: set to state of C-flag").
    // ldw R30,0002; ldw R32,0003; stc; ml2w R30,R32 (6C a=32 b=30)
    let code = [0xA1, 0x02, 0x00, 0x30, 0xA1, 0x03, 0x00, 0x32, 0xF9, 0x6C, 0x32, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, 9);
    cpu.f.v = true;
    cpu.f.st = false;
    run(&mut cpu, code.len());
    assert_eq!(w(&cpu, 0x30), 6);
    assert!(!cpu.f.v);
    assert!(cpu.f.st, "ST takes the C flag (set by stc)");
}

#[test]
fn divide_sets_v_by_the_8065_rules_and_n_from_the_quotient() {
    // Unsigned divw: dividend dword R30 = 0x0003_0000, divisor R34 = 2 -> high half 3 >= 2: V.
    let code = [0xA1, 0x00, 0x00, 0x30, 0xA1, 0x03, 0x00, 0x32, 0xA1, 0x02, 0x00, 0x34, 0x8C, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert!(cpu.f.v && cpu.f.vt);
    // Signed divw -100 / 7: quotient -14, N set, |hi| = 1 < 7/2 so V clear.
    let code = [0xA1, 0x9C, 0xFF, 0x30, 0xA1, 0xFF, 0xFF, 0x32, 0xA1, 0x07, 0x00, 0x34, 0xFE, 0x8C, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert_eq!(w(&cpu, 0x30) as i16, -14);
    assert_eq!(w(&cpu, 0x32) as i16, -2);
    assert!(cpu.f.n);
    assert!(!cpu.f.v);
}

/// Where the 8065 signed and unsigned rules differ: high half 2, divisor 5. Unsigned: 2 < 5, no
/// overflow. Signed (SWMAN: |high half| >= int(|divisor| / 2)): 2 >= 2, overflow.
#[test]
fn signed_and_unsigned_divide_overflow_rules_differ() {
    let code = [0xA1, 0x00, 0x00, 0x30, 0xA1, 0x02, 0x00, 0x32, 0xA1, 0x05, 0x00, 0x34, 0x8C, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert!(!cpu.f.v, "unsigned 0x20000 / 5 fits in 16 bits");
    let code = [0xA1, 0x00, 0x00, 0x30, 0xA1, 0x02, 0x00, 0x32, 0xA1, 0x05, 0x00, 0x34, 0xFE, 0x8C, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert!(cpu.f.v, "signed: |2| >= int(5 / 2)");
}

#[test]
fn norm_sets_n_from_the_result() {
    // ldw R30,0000; ldw R32,0001 (dword 0x0001_0000); norm R34,R30 -> 0x8000_0000, 15 shifts
    let code = [0xA1, 0x00, 0x00, 0x30, 0xA1, 0x01, 0x00, 0x32, 0x0F, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert_eq!(w(&cpu, 0x32), 0x8000);
    assert_eq!(cpu.bus.mem[0x34], 15);
    assert!(cpu.f.n && !cpu.f.z && !cpu.f.v);
}

// ------------------------------------------------------------------------- memory banks (M1, M2)

/// Data operands use the low nibble of SFR 0x11, the stack the high nibble, ROMBANK overrides the
/// data bank for one instruction, and with expansion off (0x0A bit 4 clear) everything is bank 8.
#[test]
fn data_stack_and_rombank_bank_selection() {
    let code = [
        0xB1, 0x81, 0x11, // ldb R11,81: data bank 1, stack bank 8
        0xA1, 0x00, 0x30, 0x30, // ldw R30,3000
        0xB2, 0x30, 0x40, // ldb R40,[R30]  expansion off -> bank 8
        0x91, 0x10, 0x0A, // orb Ra,10  expansion on
        0xB2, 0x30, 0x41, // ldb R41,[R30]  data bank 1
        0x10, 0x08, 0xB2, 0x30, 0x42, // rombank 8; ldb R42,[R30]
        0xB2, 0x30, 0x43, // ldb R43,[R30]  data bank 1 again
        0xA1, 0x02, 0x30, 0x20, // ldw R20,3002 (stack in external memory)
        0xCC, 0x44, // pop R44 -> stack bank 8
        0xB1, 0x18, 0x11, // ldb R11,18: data bank 8, stack bank 1
        0xA1, 0x02, 0x30, 0x20, // ldw R20,3002
        0xCC, 0x46, // pop R46 -> stack bank 1
    ];
    let mut cpu = machine(&code, &[(0x3000, &[0x11, 0xFF, 0x11, 0x11])], &[(0x3000, &[0x88, 0xFF, 0x88, 0x88])]);
    run(&mut cpu, code.len());
    let m = &cpu.bus.mem;
    assert_eq!([m[0x40], m[0x41], m[0x42], m[0x43]], [0x88, 0x11, 0x88, 0x11]);
    assert_eq!(w(&cpu, 0x44), 0x8888);
    assert_eq!(w(&cpu, 0x46), 0x1111);
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!(x.bank_for(Space::Data), 8);
    assert_eq!(x.bank_for(Space::Stack), 1);
}

/// A ROMBANK-prefixed taken conditional branch loads PSW.MB at once; a ROMBANK-prefixed jump
/// switches the fetch bank at once and PSW.MB after the next instruction (HWREF §6-5.13.1.4).
#[test]
fn rombank_branches_switch_the_program_bank() {
    let code = [
        0x91, 0x10, 0x0A, // orb Ra,10
        0x10, 0x01, 0xE7, 0xF8, 0x0E, // rombank 1; ljmp 3000 (next 2108)
    ];
    // Bank 1 at 3000: nop; clc; rombank 8; jnc 3010 (taken)
    let b1: &[(u16, &[u8])] = &[(0x3000, &[0xFF, 0xF8, 0x10, 0x08, 0xD3, 0x0A])];
    let mut cpu = machine(&code, b1, &[(0x3010, &[0xFF])]);
    run(&mut cpu, 3);
    cpu.step();
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (1, 0x3000, 8));
    cpu.step(); // nop
    assert_eq!(cpu.r65.mb, 1);
    cpu.step(); // clc
    cpu.step(); // rombank 8; jnc
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (8, 0x3010, 8), "conditional: MB at once");
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.bank_switches, 2);
}

// ------------------------------------------------------------------------- SFRs (P1, P2)

#[test]
fn sfr_access_is_chosen_by_width() {
    let code = [
        0xB1, 0x80, 0x12, // ldb R12,80 -> word SFR 0x12 sign-extended
        0xA1, 0xFF, 0xFF, 0x10, // ldw R10,ffff (HSO pending #1; byte 0x11 is bank select)
        0xA1, 0x13, 0x00, 0x30, // ldw R30,0013
        0xA2, 0x30, 0x32, // ldw R32,[R30] -> A0 ignored: word at 0x12
        0xB0, 0x0A, 0x34, // ldb R34,Ra
        0xB1, 0xEF, 0x0A, // ldb Ra,ef (only bit 4 is writable)
        0xB0, 0x0A, 0x35, // ldb R35,Ra
        0xB1, 0x10, 0x0A, // ldb Ra,10
        0xB0, 0x0A, 0x36, // ldb R36,Ra
        0xA0, 0x08, 0x38, // ldw R38,R8 -> byte-only pair: FF above
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert_eq!(w(&cpu, 0x32), 0xFF80);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().bank_select, 0, "a word write to 0x10 is not a bank-select write");
    assert_eq!(cpu.bus.mem[0x34], 0x68, "IOS: A/D done, b5 and b6 idle-high; FACT: 0x100_v002 logs 0xFF68");
    assert_eq!(cpu.bus.mem[0x35], 0x68);
    assert_eq!(cpu.bus.mem[0x36], 0x78, "b4 = memory expansion enable");
    assert!(cpu.bus.x65.as_deref().unwrap().expand);
    assert_eq!(w(&cpu, 0x38) & 0xFF00, 0xFF00);
}

/// HWREF Table 6-5 (via §6-5.2): a byte read of 0x07 is the timed A/D result low byte, a word
/// read of 0x06 is the master I/O timer. (The timed A/D is not modelled, so its byte reads 0; the
/// timer is the 8061 peripheral's 16-bit timer until V2.)
#[test]
fn byte_07_is_timed_ad_and_word_06_is_the_timer() {
    let code = [
        0xB1, 0x00, 0x31, // ldb R31,0
        0xB1, 0x04, 0x32, // ldb R32,4
        0xE0, 0x31, 0xFD, // djnz R31,$
        0xE0, 0x32, 0xFA, // djnz R32,(djnz R31)
        0xB0, 0x07, 0x30, // ldb R30,R7
        0xA0, 0x06, 0x34, // ldw R34,R6
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert!(w(&cpu, 0x34) > 0xFF, "the timer has run past 0xFF ({:#x})", w(&cpu, 0x34));
    assert_eq!(cpu.bus.mem[0x30], 0, "byte 0x07 is not the timer high byte");
}

// ------------------------------------------------------------------------- watchdog (HWREF §6-5.17)

/// The watchdog does not run until the first write to 0x05; a byte read of 0x05 services it; it
/// expires after 16 overflows of master-timer bit 7 (122,880-131,072 states after a reference).
#[test]
fn watchdog_starts_on_a_write_to_0x05_and_is_serviced_by_a_read() {
    // 2100: sjmp 2100 (spin) -- no reference: never expires because never started.
    let mut cpu = machine(&[0x27, 0xFE], &[], &[]);
    for _ in 0..100_000 {
        assert_ne!(cpu.step(), Event::WatchdogReset);
    }
    // incb R5; loop: ldb R30,R5 (read); djnz R31 loop ... then spin with no reference.
    let code = [
        0x17, 0x05, // incb R5 (write: starts the watchdog)
        0xB1, 0x00, 0x32, // ldb R32,0 (outer count 256)
        0xB0, 0x05, 0x30, // loop: ldb R30,R5
        0xB1, 0x00, 0x31, // ldb R31,0
        0xE0, 0x31, 0xFD, // djnz R31,$ (256 x)
        0xE0, 0x32, 0xF4, // djnz R32,loop
        0x27, 0xFE, // sjmp $
    ];
    let mut cpu = machine(&code, &[], &[]);
    let mut spin_start = None;
    for _ in 0..2_000_000 {
        if cpu.pc == 0x2111 && spin_start.is_none() {
            spin_start = Some(cpu.states);
        }
        if cpu.step() == Event::WatchdogReset {
            let start = spin_start.expect("the read loop (far longer than one period) completed without a reset");
            let gap = cpu.states - start;
            let (min, max) = ((WATCHDOG_COUNT - 1) * WATCHDOG_TICK_STATES, WATCHDOG_COUNT * WATCHDOG_TICK_STATES + 64);
            assert!((min..=max).contains(&gap), "expired {gap} states into the spin");
            assert!(cpu.bus.x65.as_deref().unwrap().watchdog_reset_flag);
            assert_eq!(cpu.bus.peek65(8, 0x1B) & 0x40, 0x40);
            assert_eq!(cpu.bus.read65(0x1B, Space::Data) & 0x40, 0x40);
            assert_eq!(cpu.bus.read65(0x1B, Space::Data) & 0x40, 0, "a read of 0x1B clears bit 6");
            return;
        }
    }
    panic!("no watchdog reset");
}

// ------------------------------------------------------------------------- boot bank in Bus::mem

/// The boot bank has one copy: bank 8 above 0x2000 is `Bus::mem`, so a byte written there (as a
/// calibration edit is) is what an 8065 fetch and data read of bank 8 see. Bank 1 at the same
/// address is unchanged.
#[test]
fn bank_8_fetches_and_data_reads_see_bus_mem() {
    let code = [
        0x91, 0x10, 0x0A, // orb Ra,10 (expansion on)
        0xB1, 0x01, 0x11, // ldb R11,01: data bank 1
        0xA1, 0x00, 0x30, 0x30, // ldw R30,3000
        0xB2, 0x30, 0x40, // ldb R40,[R30] -> 1:3000
        0x10, 0x08, 0xB2, 0x30, 0x41, // rombank 8; ldb R41,[R30] -> 8:3000
        0xB1, 0x11, 0x42, // ldb R42,11 (the edit makes it ldb R42,22)
    ];
    let mut cpu = machine(&code, &[(0x3000, &[0x11])], &[(0x3000, &[0x88])]);
    cpu.bus.mem[0x3000] = 0x5A;
    cpu.bus.mem[CODE as usize + 19] = 0x22;
    run(&mut cpu, code.len());
    let m = &cpu.bus.mem;
    assert_eq!([m[0x40], m[0x41], m[0x42]], [0x11, 0x5A, 0x22]);
    assert_eq!(cpu.bus.peek65(8, 0x3000), 0x5A);
    assert_eq!(cpu.bus.peek65(1, 0x3000), 0x11);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.absent_bank_reads, 0);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.first_bad_fetch, None);
}

/// POPP as the first instruction after a ROMBANK-prefixed unconditional branch: POPP's MB wins
/// over the pending ROMBANK value, as it does after an ALT-modified POPP (where the pending value
/// lands before the POPP). INFERENCE: HWREF 6-69 forbids only ROMBANK and ALT PUSHP there; the
/// silicon behaviour is UNKNOWN. What this pins is that PSW.MB and the fetch latch agree: a
/// bank-local PUSHP/POPP and a plain jump afterwards stay in the bank that was fetched.
#[test]
fn popp_right_after_a_rombank_jump_keeps_mb_and_the_fetch_latch_in_step() {
    let code = [
        0x91, 0x10, 0x0A, // orb Ra,10
        0xA1, 0x00, 0x02, 0x20, // ldw R20,0200
        0x10, 0x01, 0xE7, 0xF4, 0x0E, // rombank 1; ljmp 3000
    ];
    // 1:3000 nop; pushp (MB 1); rombank 8; ljmp 3100
    // 8:3100 popp; ljmp 3200
    // 1:3200 pushp; popp; sjmp 3204; 3204 nop
    let b1: &[(u16, &[u8])] = &[(0x3000, &[0xFF, 0xF2, 0x10, 0x08, 0xE7, 0xF9, 0x00]), (0x3200, &[0xF2, 0xF3, 0x20, 0x00, 0xFF])];
    let b8: &[(u16, &[u8])] = &[(0x3100, &[0xF3, 0xE7, 0xFC, 0x00])];
    let mut cpu = machine(&code, b1, b8);
    run(&mut cpu, 7);
    cpu.step(); // rombank 1; ljmp 3000
    cpu.step(); // nop
    cpu.step(); // pushp
    assert_eq!(w(&cpu, 0x01FE) >> 10 & 0xF, 1, "PUSHP saved MB 1");
    cpu.step(); // rombank 8; ljmp 3100
    assert_eq!((cpu.fetch_bank(), cpu.pc), (8, 0x3100));
    cpu.step(); // popp
    assert_eq!(cpu.r65.mb, 1, "POPP's MB wins over the pending ROMBANK value");
    assert_eq!(cpu.fetch_bank(), 8, "the fetch latch follows at the next taken branch");
    cpu.step(); // ljmp 3200
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (1, 0x3200, 1));
    cpu.step(); // pushp
    cpu.step(); // popp
    cpu.step(); // sjmp 3204
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (1, 0x3204, 1), "a bank-local jump stays in bank 1");
}

// ------------------------------------------------------------------------- watchdog rules

/// Step until a watchdog reset; returns the machine states from `from` to the reset.
fn states_to_watchdog_reset(cpu: &mut Cpu, from: u64, limit: u64) -> Option<u64> {
    for _ in 0..limit {
        if cpu.step() == Event::WatchdogReset {
            return Some(cpu.states - from);
        }
    }
    None
}

/// Only a byte reference to 0x05 services the watchdog (FACT: HWREF §6-5.17, "a byte reference
/// must be used"): a loop of word reads and word writes of the 0x04/0x05 pair still times out.
#[test]
fn word_references_to_0x04_do_not_service_the_watchdog() {
    let code = [
        0x17, 0x05, // incb R5 (byte write: starts and clears the watchdog)
        0xA0, 0x04, 0x30, // loop: ldw R30,R4 (word read of 0x04/0x05)
        0xC0, 0x04, 0x30, // stw R30,R4 (word write of 0x04/0x05)
        0x27, 0xF8, // sjmp loop
    ];
    let mut cpu = machine(&code, &[], &[]);
    cpu.step(); // incb R5
    let start = cpu.states;
    let gap = states_to_watchdog_reset(&mut cpu, start, 1_000_000).expect("word references kept the watchdog from expiring");
    let (min, max) = ((WATCHDOG_COUNT - 1) * WATCHDOG_TICK_STATES, WATCHDOG_COUNT * WATCHDOG_TICK_STATES + 64);
    assert!((min..=max).contains(&gap), "expired {gap} states after the byte write");
}

/// A read of 0x05 does not start the watchdog; only a write does (FACT: HWREF Fig 6-34, "1st
/// write to 0005 after any 8065 reset enables watchdog timer operation").
#[test]
fn a_read_of_0x05_does_not_start_the_watchdog() {
    let code = [
        0xB0, 0x05, 0x30, // ldb R30,R5 (byte read)
        0x27, 0xFE, // sjmp $
    ];
    let mut cpu = machine(&code, &[], &[]);
    cpu.step();
    assert_eq!(cpu.bus.periph.watchdog_kicks, 1, "the read was a reference to 0x05");
    let spin = 3 * WATCHDOG_COUNT * WATCHDOG_TICK_STATES;
    while cpu.states < spin {
        assert_ne!(cpu.step(), Event::WatchdogReset, "the watchdog ran after a read alone");
    }
}

// ------------------------------------------------------------------------- Table 6-6 pointers, zero registers

/// HWREF Table 6-6: an address pointer is read from RAM bank PSW.RB like a byte-direct register,
/// and its post-increment is written there; the zero registers at 0x200 and 0x300 ignore writes.
#[test]
fn address_pointers_follow_the_ram_bank_and_zero_registers_ignore_writes() {
    let code = [
        0xA1, 0x34, 0x12, 0x60, // ldw R60,1234 -> 0x060
        0xA1, 0x78, 0x56, 0x70, // ldw R70,5678 -> 0x070
        0xF5, // bank1
        0xA1, 0x70, 0x00, 0x40, // ldw R40,0070 -> word direct, pair 0/1 even: 0x040
        0xB1, 0x60, 0x40, // ldb R40,60 -> byte direct, bank 1: 0x140
        0xB1, 0x00, 0x41, // ldb R41,00 -> 0x141 (pointer at 0x140 = 0x0060)
        0xA2, 0x40, 0x32, // ldw R32,[R40] -> pointer from 0x140
        0xA2, 0x41, 0x34, // ldw R34,[R40]+ -> post-increment written to 0x140
        0xF4, // bank0
        0xA1, 0x55, 0x55, 0x36, // ldw R36,5555
        0xA1, 0x00, 0x02, 0x30, // ldw R30,0200
        0xC2, 0x30, 0x36, // stw R36,[R30]
        0xA1, 0x00, 0x03, 0x30, // ldw R30,0300
        0xC2, 0x30, 0x36, // stw R36,[R30]
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert_eq!((w(&cpu, 0x32), w(&cpu, 0x34)), (0x1234, 0x1234), "the pointer came from 0x140, not 0x040");
    assert_eq!(w(&cpu, 0x140), 0x0062, "post-increment written to 0x140");
    assert_eq!(w(&cpu, 0x040), 0x0070);
    let m = &cpu.bus.mem;
    assert_eq!([m[0x200], m[0x201], m[0x300], m[0x301]], [0; 4], "zero registers are read-only");
}

// ------------------------------------------------------------------------- program-bank timing (M1)

/// ROMBANK-prefixed JB and DJNZ are conditional branches: PSW.MB loads at once when taken
/// (FACT: HWREF §6-5.13.1.4).
#[test]
fn rombank_jb_and_djnz_load_mb_at_once() {
    let code = [
        0x91, 0x10, 0x0A, // orb Ra,10
        0xB1, 0x01, 0x30, // ldb R30,01
        0x10, 0x01, 0x38, 0x30, 0x10, // rombank 1; jb B0,R30,211b (next 210b)
    ];
    // 1:211b ldb R31,02; rombank 8; djnz R31,2130 (next 2123)
    let b1: &[(u16, &[u8])] = &[(0x211B, &[0xB1, 0x02, 0x31, 0x10, 0x08, 0xE0, 0x31, 0x0D])];
    let mut cpu = machine(&code, b1, &[(0x2130, &[0xFF])]);
    run(&mut cpu, 6);
    cpu.step();
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (1, 0x211B, 1), "rombank 1; jb taken");
    cpu.step();
    cpu.step();
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (8, 0x2130, 8), "rombank 8; djnz taken");
}

/// An ALT-modified instruction right after a ROMBANK-prefixed jump sees the new PSW.MB: ALT is
/// its own instruction, so the pending update lands first (FACT: HWREF 6-69).
#[test]
fn alt_pushp_after_a_rombank_jump_pushes_the_new_mb() {
    let code = [
        0x91, 0x10, 0x0A, // orb Ra,10
        0xA1, 0x00, 0x02, 0x20, // ldw R20,0200
        0xA1, 0x80, 0x01, 0x22, // ldw R22,0180
        0x10, 0x01, 0xE7, 0xF0, 0x0E, // rombank 1; ljmp 3000 (next 2110)
    ];
    let mut cpu = machine(&code, &[(0x3000, &[0xFE, 0xF2, 0xFF])], &[]);
    run(&mut cpu, 11);
    cpu.step();
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (1, 0x3000, 8));
    cpu.step(); // alt pushp
    assert_eq!(w(&cpu, 0x22), 0x017E);
    assert_eq!(w(&cpu, 0x017E) >> 10 & 0xF, 1, "ALT PUSHP saved MB 1");
}

/// After POPP leaves the fetch latch behind PSW.MB, an instruction that is not a taken branch
/// does not move the latch; a ROMBANK-prefixed taken branch sets it and cancels the POPP value,
/// so a plain branch after it stays in the ROMBANK bank.
#[test]
fn popp_bank_waits_for_a_taken_branch_and_rombank_cancels_it() {
    let code = [
        0x91, 0x10, 0x0A, // orb Ra,10
        0xA1, 0x00, 0x02, 0x20, // ldw R20,0200
        0xC9, 0x00, 0x44, // push 4400 (a PSW with MB 1)
        0xF3, // popp
        0xFF, // nop
        0x10, 0x08, 0x20, 0x00, // rombank 8; sjmp 2110 (next)
        0x20, 0x00, // sjmp 2112 (next)
        0xFF, // nop
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, 10);
    cpu.step(); // popp
    assert_eq!((cpu.r65.mb, cpu.fetch_bank()), (1, 8));
    cpu.step(); // nop
    assert_eq!((cpu.fetch_bank(), cpu.pc), (8, 0x210C), "a nop does not move the fetch latch");
    cpu.step(); // rombank 8; sjmp
    assert_eq!((cpu.fetch_bank(), cpu.pc), (8, 0x2110));
    cpu.step(); // sjmp
    assert_eq!((cpu.fetch_bank(), cpu.pc, cpu.r65.mb), (8, 0x2112, 8), "the POPP bank was cancelled");
}

// ------------------------------------------------------------------------- state counts

/// States one step of `cpu` costs.
fn cost(cpu: &mut Cpu) -> u64 {
    let s = cpu.states;
    cpu.step();
    cpu.states - s
}

/// ROMBANK costs 4 states (FACT: SWMAN 3-3). ALT costs what the one-byte SIGND prefix costs, 4
/// (INFERENCE), and BANKn 4 states (INFERENCE).
#[test]
fn rombank_alt_and_bankn_state_costs() {
    let code = [
        0xA1, 0x00, 0x30, 0x30, // ldw R30,3000
        0xA1, 0x00, 0x02, 0x20, // ldw R20,0200
        0xA1, 0x80, 0x01, 0x22, // ldw R22,0180
        0xB2, 0x30, 0x40, // ldb R40,[R30]
        0x10, 0x08, 0xB2, 0x30, 0x41, // rombank 8; ldb R41,[R30]
        0xC8, 0x30, // push R30
        0xFE, 0xC8, 0x30, // alt push R30
        0xF5, // bank1
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, 12);
    let plain = cost(&mut cpu);
    assert_eq!(cost(&mut cpu), plain + 4, "ROMBANK +4");
    let push = cost(&mut cpu);
    assert_eq!(cost(&mut cpu), push + 4, "ALT +4");
    assert_eq!(cost(&mut cpu), 4, "BANKn");
}

// ------------------------------------------------------------------------- divide flags

/// Unsigned divide: V when the dividend's high half equals the divisor (">=", FACT: SWMAN Table
/// 3-4), and N cleared whatever it was before.
#[test]
fn unsigned_divide_v_boundary_and_n_cleared() {
    // dividend 0x0002_0000, divisor 2: high half 2 >= 2.
    let code = [0xA1, 0x00, 0x00, 0x30, 0xA1, 0x02, 0x00, 0x32, 0xA1, 0x02, 0x00, 0x34, 0x8C, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert!(cpu.f.v, "high half == divisor overflows");
    // dividend 0x0000_9000, divisor 1: quotient 0x9000 (bit 15 set), N must still be 0.
    let code = [0xA1, 0x00, 0x90, 0x30, 0xA1, 0x00, 0x00, 0x32, 0xA1, 0x01, 0x00, 0x34, 0x8C, 0x34, 0x30];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, 12);
    cpu.f.n = true;
    run(&mut cpu, code.len());
    assert_eq!(w(&cpu, 0x30), 0x9000);
    assert!(!cpu.f.n && !cpu.f.v);
}

// ------------------------------------------------------------------------- ALT call / ret

/// CALL and RET with ALT use the ASP at 0x22; the SP at 0x20 is untouched.
#[test]
fn alt_call_and_ret_use_the_asp() {
    let code = [
        0xA1, 0x00, 0x02, 0x20, // ldw R20,0200
        0xA1, 0x80, 0x01, 0x22, // ldw R22,0180
        0xFE, 0xEF, 0xF4, 0x0E, // alt call 3000 (next 210c)
        0xFF, // nop
    ];
    let mut cpu = machine(&code, &[], &[(0x3000, &[0xFE, 0xF0])]);
    run(&mut cpu, 8);
    cpu.step();
    assert_eq!(cpu.pc, 0x3000);
    assert_eq!((cpu.sp(), w(&cpu, 0x22)), (0x0200, 0x017E));
    assert_eq!(w(&cpu, 0x017E), 0x210C, "return address on the ASP stack");
    cpu.step(); // alt ret
    assert_eq!(cpu.pc, 0x210C);
    assert_eq!((cpu.sp(), w(&cpu, 0x22)), (0x0200, 0x0180));
}

// ------------------------------------------------------------------------- M2 bank rules, on-chip words

/// With memory expansion off, a stack reference goes to bank 8 whatever the stack-bank nibble
/// says (INFERENCE, plan M2).
#[test]
fn expansion_off_puts_the_stack_in_bank_8() {
    let code = [
        0xB1, 0x10, 0x11, // ldb R11,10: stack bank 1
        0xA1, 0x02, 0x30, 0x20, // ldw R20,3002
        0xCC, 0x44, // pop R44
    ];
    let mut cpu = machine(&code, &[(0x3002, &[0x11, 0x11])], &[(0x3002, &[0x88, 0x88])]);
    run(&mut cpu, code.len());
    assert!(!cpu.bus.x65.as_deref().unwrap().expand);
    assert_eq!(w(&cpu, 0x44), 0x8888);
}

/// On chip, a word reference ignores A0 (FACT: HWREF 6-5.3.5): a pointer of 0x0041 reads and
/// writes the word at 0x40/0x41 in byte order.
#[test]
fn an_odd_on_chip_word_address_ignores_a0() {
    let code = [
        0xA1, 0x34, 0x12, 0x40, // ldw R40,1234
        0xA1, 0x41, 0x00, 0x30, // ldw R30,0041
        0xA2, 0x30, 0x32, // ldw R32,[R30]
        0xA1, 0xCD, 0xAB, 0x36, // ldw R36,abcd
        0xA1, 0x45, 0x00, 0x30, // ldw R30,0045
        0xC2, 0x30, 0x36, // stw R36,[R30]
    ];
    let mut cpu = machine(&code, &[], &[]);
    run(&mut cpu, code.len());
    assert_eq!(w(&cpu, 0x32), 0x1234);
    assert_eq!(w(&cpu, 0x44), 0xABCD);
}

// ------------------------------------------------------------------------- P3M odd SFR rule, double words

/// The P3M variant's odd-SFR rule for double-word direct operands (`cpu65.rs` `rd_reg`/`wr_reg`;
/// INFERENCE extended from the word case: no logged result uses a double word). A read gives two
/// words of "odd byte with 0xFF above it" (at the register and the register + 2); a write stores
/// the first and third bytes there.
#[test]
fn p3m_odd_sfr_rule_for_double_words() {
    let code = [
        0xB1, 0x00, 0x21, // ldb R21,00
        0xB1, 0x01, 0x23, // ldb R23,01
        0x0F, 0x34, 0x21, // norm R34,R21: reads 0xFF01_FF00, already normalised
        0xA1, 0x02, 0x01, 0x30, // ldw R30,0102
        0x4D, 0x03, 0x01, 0x30, 0x21, // ml3w R21,R30,0103 -> 0x0001_0506
    ];
    let mut cpu = machine(&code, &[], &[]);
    cpu.bus.x65.as_deref_mut().unwrap().word_direct_a0 = WordDirectA0::IgnoredEvenBank;
    run(&mut cpu, 9);
    assert_eq!(cpu.bus.mem[0x34], 0, "no shifts: bit 31 came from the 0xFF fill");
    assert_eq!([cpu.bus.mem[0x21], cpu.bus.mem[0x23]], [0x00, 0x01]);
    cpu.bus.mem[0x23] = 0x77;
    run(&mut cpu, code.len());
    assert_eq!([cpu.bus.mem[0x21], cpu.bus.mem[0x23]], [0x06, 0x01], "first and third bytes of the product");
}
