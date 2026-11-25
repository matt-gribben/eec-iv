//! EEC-V (8065) phase V1 proofs on the public images (`docs/plans/eec-v.md` §5, V1 row):
//! - proof 2: the loader maps all 52 public EEC-V images and P3M; the code-derived checksum sums
//!   to 0 for 52 of 52 (39 at the proof, 2026-11-20; 11 pcmhacking images and RUTH, padded to 256 KB, added 2026-11-23;
//!   PYAF2's 2L2AAC_PYAF246, a [1, 8, 0, 9] 4 x 56 KB dump padded to 256 KB as [0, 1, 8, 9], added 2026-11-25);
//!   XDT2 (file order [8, 1]) and A4X2 (sjmp reset stub) are detected;
//! - proof 3: BBS4, XDT2, NGIC9A5 and CBR2 run from reset through banking to the I/O-expander
//!   poll, with no illegal opcode and no fetch outside code;
//! - proof 4: BBS4 `8:2155`/`8:217d` (ROMBANK calls), CBR2 `9:4259` (odd word-direct write into
//!   RAM bank 1), CBR2 `8:3018`-`3058` (ASP, stack bank 1, RETEI with ALT);
//! - proof 5: P3M for 10M instructions.
//!
//! Images live in the research corpus. A test skips only when the corpus directory is absent;
//! with the corpus present, a missing image fails it (`common::required`).
mod common;

use eec_emu::bus65::{LsiModel, WordDirectA0};
use eec_emu::image::{classify, classify_with_map, code_checksum, BOOT_BANK};
use eec_emu::{machine_with_rom, Cpu, CpuKind, Event};
use eec_emu::session::{Command, RunLength, Session};

const BBS4: &str = "CDAN4/roms/BBS4.BIN";
const XDT2: &str = "CQAB1/roms/XDT2.BIN";
const A4X2: &str = "CCAQA/roms/A4X2.BIN";
const NGIC9A5: &str = "NGIC9/roms/12AF_NGIC9A5.256k.bin";
const CBR2: &str = "RZAU1/roms/CBR2.bin";
const P3M: &str = "P3MA/roms/P3M.bin";

/// The EEC-V images in the catalog (paths under `research/09-calibrations/`).
fn eec_v_catalog() -> Vec<String> {
    if !common::corpus().is_dir() {
        return vec![];
    }
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("roms/public/catalog.tsv is in the repository");
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5 && f[0] == "eec-v").map(|f| f[1].to_string()).collect()
}

fn machine(rel: &str) -> Option<Cpu> {
    let rom = common::required(rel)?;
    let cpu = machine_with_rom(&rom).unwrap_or_else(|e| panic!("{rel}: {e}"));
    assert_eq!(cpu.kind(), CpuKind::I8065, "{rel} must load as an 8065 image");
    Some(cpu)
}

fn word(cpu: &Cpu, a: u16) -> u16 {
    cpu.bus.mem[a as usize] as u16 | (cpu.bus.mem[a as usize + 1] as u16) << 8
}

/// Step until the next instruction is `bank:pc`; returns the number of steps taken.
fn run_to(cpu: &mut Cpu, bank: u8, pc: u16, limit: u64) -> u64 {
    for n in 0..limit {
        if cpu.pc == pc && cpu.fetch_bank() == bank {
            return n;
        }
        let ev = cpu.step();
        assert!(!matches!(ev, Event::Illegal { .. }), "illegal opcode {ev:?} before {bank:x}:{pc:04x}");
    }
    panic!("{bank:x}:{pc:04x} not reached in {limit} steps (now at {:x}:{:04x})", cpu.fetch_bank(), cpu.pc);
}

// ------------------------------------------------------------------------------------ proof 2

#[test]
fn all_52_eec_v_images_map_and_their_code_checksum_sums_to_zero() {
    let paths = eec_v_catalog();
    if paths.is_empty() {
        eprintln!("corpus catalog missing; skipped");
        return;
    }
    assert_eq!(paths.len(), 52, "the catalog lists 52 EEC-V images");
    let mut summary = Vec::new();
    for p in &paths {
        let rom = common::rom(p).unwrap_or_else(|| panic!("{p} missing"));
        let (info, banks) = classify(&rom).unwrap_or_else(|e| panic!("{p}: {e}"));
        assert_eq!(info.kind, CpuKind::I8065, "{p}");
        assert_eq!(info.checksum, Some(0), "{p}: {}", info.summary());
        let mut sorted = info.bank_map.clone();
        sorted.sort();
        match rom.len() {
            0x1C000 => assert_eq!(sorted, [1, 8], "{p}"),
            0x40000 => assert_eq!(sorted, [0, 1, 8, 9], "{p}"),
            n => panic!("{p}: unexpected size {n}"),
        }
        assert_eq!(banks.len(), info.bank_map.len());
        summary.push(format!("{p} {:?}", info.bank_map));
    }
    eprintln!("{}", summary.join("\n"));
}

#[test]
fn xdt2_is_detected_in_reversed_file_order_and_a4x2_by_its_sjmp_stub() {
    let (Some(xdt2), Some(a4x2), Some(bbs4)) = (common::required(XDT2), common::required(A4X2), common::required(BBS4)) else { return };
    // FACT (plan §3.2 M4): CQAB1/XDT2 holds bank 8 first; CDAN4 and CCAQA hold bank 1 first.
    assert_eq!(classify(&xdt2).unwrap().0.bank_map, [8, 1]);
    assert_eq!(classify(&bbs4).unwrap().0.bank_map, [1, 8]);
    // CCAQA's boot stub is `FF FA 23 2B` (sjmp), not `FF FA E7` (plan conflict K1).
    let slot8 = classify(&a4x2).unwrap().0.bank_map.iter().position(|&b| b == 8).unwrap();
    assert_eq!(&a4x2[slot8 * 0xE000..slot8 * 0xE000 + 3], &[0xFF, 0xFA, 0x23]);
    assert_eq!(classify(&a4x2).unwrap().0.bank_map, [1, 8]);
}

/// The checksum is the strong confirmation for 112 KB files: the swapped map does not sum to 0.
#[test]
fn a_wrong_bank_map_fails_the_code_checksum_on_every_112k_image() {
    let mut n = 0;
    for p in eec_v_catalog() {
        let rom = common::rom(&p).unwrap();
        if rom.len() != 0x1C000 {
            continue;
        }
        let good = classify(&rom).unwrap().0.bank_map;
        let swapped: Vec<u8> = good.iter().rev().copied().collect();
        let (info, _) = classify_with_map(&rom, Some(&swapped)).unwrap();
        assert_ne!(info.checksum, Some(0), "{p}: swapped map {swapped:?} also sums to 0");
        n += 1;
    }
    if n > 0 {
        assert_eq!(n, 27, "27 of the 52 images are 112 KB");
    }
}

/// All orderings of the four CPU banks over the four file slots.
fn bank_orders() -> Vec<[u8; 4]> {
    let b = [0u8, 1, 8, 9];
    let mut v = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            for k in 0..4 {
                for l in 0..4 {
                    let m = [b[i], b[j], b[k], b[l]];
                    let mut s = m;
                    s.sort();
                    if s == b {
                        v.push(m);
                    }
                }
            }
        }
    }
    v
}

/// For 256 KB files the checksum alone allows several orders (plan §3.2 step 4: FACT, 10 for
/// NGIC9 and 2 for RZA*), so the content rules decide; the detected order is [0, 1, 8, 9] and
/// bank 9 is the slot with the VID.
#[test]
fn for_256k_images_the_content_rules_pick_one_of_the_orders_the_checksum_allows() {
    for (rel, allowed) in [(NGIC9A5, 10), (CBR2, 2)] {
        let Some(rom) = common::required(rel) else { continue };
        let (info, banks) = classify(&rom).unwrap();
        assert_eq!(info.bank_map, [0, 1, 8, 9], "{rel}");
        let b9 = &banks.iter().find(|(b, _)| *b == 9).unwrap().1;
        assert!(b9[0xFF06..0xFF30].windows(4).any(|w| w == b".HEX"), "{rel}: bank 9 carries the VID");
        let summing: Vec<[u8; 4]> = bank_orders().into_iter().filter(|m| classify_with_map(&rom, Some(m)).unwrap().0.checksum == Some(0)).collect();
        assert_eq!(summing.len(), allowed, "{rel}: {summing:?}");
        assert!(summing.contains(&[0, 1, 8, 9]));
    }
    // The ROM mapped into the flat view is the boot bank.
    let Some(cpu) = machine(NGIC9A5) else { return };
    assert_eq!(cpu.bus.mem[0x2000..0x2002], [0xFF, 0xFA]);
    assert_eq!(cpu.fetch_bank(), BOOT_BANK);
}

#[test]
fn p3m_is_a_single_bank_8065_image() {
    let Some(rom) = common::required(P3M) else { return };
    let (info, banks) = classify(&rom).unwrap();
    assert_eq!(info.kind, CpuKind::I8065);
    assert_eq!(info.bank_map, [8]);
    assert_eq!(banks.len(), 1);
    assert!(code_checksum(&banks).is_none(), "P3M has no loop of the 8065 checksum shape");
}

// ------------------------------------------------------------------------------------ proof 3

/// What a run from reset did up to the first watchdog reset.
struct Boot {
    steps: u64,
    last_lsi_read_step: u64,
    lsi_reads: u64,
    expansion_seen: bool,
    bank_select_seen: u8,
    rombank: u64,
}

/// Run from reset with every expander input held at 0xFF (`LsiModel::Fixed`, named here because
/// the default is now the loopback rule, which passes the poll) until the watchdog resets the
/// machine: the expander poll never services the watchdog.
fn boot_to_expander_stall(rel: &str) -> Option<Boot> {
    let mut cpu = machine(rel)?;
    cpu.bus.x65.as_deref_mut().unwrap().set_lsi_model(LsiModel::Fixed([0xFF; 4]));
    let mut b = Boot { steps: 0, last_lsi_read_step: 0, lsi_reads: 0, expansion_seen: false, bank_select_seen: 0, rombank: 0 };
    for n in 0..3_000_000u64 {
        let before = cpu.bus.x65.as_deref().unwrap().stats.lsi_reads;
        let ev = cpu.step();
        let x = cpu.bus.x65.as_deref().unwrap();
        assert!(!matches!(ev, Event::Illegal { .. }), "{rel}: {ev:?} at step {n}");
        assert_eq!(x.stats.fetch_outside_rom, 0, "{rel}: fetch outside ROM, first at {:?}", x.stats.first_bad_fetch);
        assert_eq!(x.stats.first_bad_fetch, None, "{rel}: fetch from a bank the image does not hold");
        if x.stats.lsi_reads != before {
            b.last_lsi_read_step = n;
        }
        if ev == Event::WatchdogReset {
            b.steps = n;
            b.lsi_reads = x.stats.lsi_reads;
            b.rombank = x.stats.rombank.iter().sum();
            return Some(b);
        }
        b.expansion_seen |= x.expand;
        b.bank_select_seen |= x.bank_select;
    }
    panic!("{rel}: no watchdog reset in 3M steps; the expander stall was expected to starve it");
}

#[test]
fn reference_images_boot_through_banking_to_the_expander_poll() {
    for rel in [BBS4, XDT2, NGIC9A5, CBR2] {
        let Some(b) = boot_to_expander_stall(rel) else { continue };
        eprintln!("{rel}: watchdog reset at step {}, {} expander reads, last at step {}, {} ROMBANK", b.steps, b.lsi_reads, b.last_lsi_read_step, b.rombank);
        assert!(b.expansion_seen, "{rel}: memory expansion never enabled");
        assert_ne!(b.bank_select_seen, 0, "{rel}: bank select never written");
        assert!(b.rombank > 0, "{rel}: no ROMBANK-prefixed instruction ran");
        assert!(b.lsi_reads > 100, "{rel}: the expander inputs were not polled");
        // The reset comes while the strategy is still polling the expander.
        assert!(b.steps - b.last_lsi_read_step < 200, "{rel}: last expander read at {}, reset at {}", b.last_lsi_read_step, b.steps);
    }
}

// ------------------------------------------------------------------------------------ proof 4

/// BBS4 `8:2155 rombank 1; call b393`: the fetch bank switches to 1 at once, PSW.MB one
/// instruction later (so the routine's PUSHP saves MB 8), and the routine's POPP + RET returns
/// to bank 8 (FACT: HWREF §6-5.13.1.4, §6-5.13.3).
#[test]
fn bbs4_rombank_call_at_8_2155_and_return() {
    let Some(mut cpu) = machine(BBS4) else { return };
    run_to(&mut cpu, 8, 0x2155, 50_000);
    let sp = cpu.sp();
    let rb = cpu.bus.x65.as_deref().unwrap().stats.rombank[1];
    assert_eq!(cpu.step(), Event::None);
    assert_eq!((cpu.fetch_bank(), cpu.pc), (1, 0xB393));
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.rombank[1], rb + 1);
    assert_eq!(cpu.sp(), sp - 2);
    assert_eq!(word(&cpu, cpu.sp()), 0x215A, "return address on the stack (on-chip RAM)");
    assert_eq!(cpu.psw() >> 10 & 0xF, 8, "PSW.MB is still 8 for one instruction");
    cpu.step(); // b393: pushp
    assert_eq!(word(&cpu, cpu.sp()) >> 10 & 0xF, 8, "PUSHP saved MB 8");
    assert_eq!(cpu.psw() >> 10 & 0xF, 1, "PSW.MB follows the fetch bank after one instruction");
    let n = run_to(&mut cpu, 8, 0x215A, 200);
    assert!(n > 5);
    assert_eq!(cpu.sp(), sp);
    assert_eq!(cpu.psw() >> 10 & 0xF, 8);
}

#[test]
fn bbs4_rombank_call_at_8_217d() {
    let Some(mut cpu) = machine(BBS4) else { return };
    run_to(&mut cpu, 8, 0x217D, 50_000);
    let sp = cpu.sp();
    cpu.step();
    assert_eq!((cpu.fetch_bank(), cpu.pc), (1, 0x6A60));
    assert_eq!(word(&cpu, cpu.sp()), 0x2182);
    run_to(&mut cpu, 8, 0x2182, 5_000);
    assert_eq!(cpu.sp(), sp);
}

/// CBR2 `9:4259 stw R2c,R23`: a word-direct reference with an odd register number goes to the
/// odd RAM bank of the pair (HWREF Table 6-6), so it writes 0x0122 and leaves the ASP at 0x22
/// alone. FACT (plan C4): a model that ignored A0 here corrupted the ASP.
#[test]
fn cbr2_odd_word_direct_write_at_9_4259_lands_in_ram_bank_1() {
    let Some(mut cpu) = machine(CBR2) else { return };
    cpu.bus.x65.as_deref_mut().unwrap().set_lsi_model(LsiModel::EchoA);
    run_to(&mut cpu, 9, 0x4259, 10_000_000);
    assert_eq!(cpu.psw() >> 8 & 3, 0, "RAM bank 0 selected");
    let r2c = word(&cpu, 0x2C);
    let asp = word(&cpu, 0x22);
    let odd = cpu.bus.x65.as_deref().unwrap().stats.odd_word_direct;
    cpu.step();
    assert_eq!(word(&cpu, 0x122), r2c, "R2c stored at 0x0122");
    assert_eq!(word(&cpu, 0x22), asp, "the ASP is untouched");
    assert_eq!(cpu.bus.x65.as_deref().unwrap().stats.odd_word_direct, odd + 1);
}

/// The P3M silicon variant ignores A0 (`WordDirectA0::IgnoredEvenBank`), so an odd register
/// below 0x24 reaches the SFR itself: on CBR2 the same store lands in 0x23, the ASP's high byte,
/// and RAM bank 1 is not written. This is why the Table 6-6 behaviour is the default.
#[test]
fn cbr2_9_4259_with_a0_ignored_hits_the_asp() {
    let Some(mut cpu) = machine(CBR2) else { return };
    cpu.bus.x65.as_deref_mut().unwrap().set_lsi_model(LsiModel::EchoA);
    run_to(&mut cpu, 9, 0x4259, 10_000_000);
    cpu.bus.x65.as_deref_mut().unwrap().word_direct_a0 = WordDirectA0::IgnoredEvenBank;
    let r2c = word(&cpu, 0x2C);
    let bank1 = word(&cpu, 0x122);
    cpu.step();
    assert_eq!(cpu.bus.mem[0x23], r2c as u8, "the ASP high byte took the store");
    assert_eq!(word(&cpu, 0x122), bank1);
}

/// CBR2's dispatcher `8:3018`-`3058`: it points the ASP into a task list in bank 1 and enters
/// each task with `push ret; RETEI ALT`, which pops the task address from the ASP (stack bank 1,
/// SFR 0x11 high nibble) while the return address stays on the SP stack.
#[test]
fn cbr2_dispatcher_uses_the_asp_in_stack_bank_1_with_retei_alt() {
    let Some(mut cpu) = machine(CBR2) else { return };
    cpu.bus.x65.as_deref_mut().unwrap().set_lsi_model(LsiModel::EchoA);
    run_to(&mut cpu, 8, 0x3018, 100_000);
    cpu.step(); // ldw R22,aaf2
    assert_eq!(word(&cpu, 0x22), 0xAAF2);
    run_to(&mut cpu, 8, 0x3026, 10);
    assert_eq!(cpu.bus.x65.as_deref().unwrap().bank_select, 0x11, "8:301d ldb R11,11: data bank 1, stack bank 1");
    let sp = cpu.sp();
    assert_eq!(word(&cpu, sp), 0x301C, "push 301c went to the SP stack");
    let task = {
        cpu.bus.rom65(1, 0xAAF2) as u16 | (cpu.bus.rom65(1, 0xAAF3) as u16) << 8
    };
    let (alt, retei) = {
        let s = &cpu.bus.x65.as_deref().unwrap().stats;
        (s.alt, s.retei)
    };
    cpu.f.i = false;
    cpu.step(); // reteialt
    assert_eq!((cpu.fetch_bank(), cpu.pc), (8, task), "task address popped from 1:aaf2");
    assert_eq!(word(&cpu, 0x22), 0xAAF4, "the ASP advanced");
    assert_eq!(cpu.sp(), sp, "the SP stack is untouched");
    assert!(cpu.f.i, "RETEI sets I");
    let s = &cpu.bus.x65.as_deref().unwrap().stats;
    assert_eq!((s.alt, s.retei), (alt + 1, retei + 1));
    // The second entry point, 8:3055 push 3030; 8:3058 reteialt.
    run_to(&mut cpu, 8, 0x3058, 50_000);
    let asp = word(&cpu, 0x22);
    let sp = cpu.sp();
    assert_eq!(word(&cpu, sp), 0x3030);
    let task = {
        cpu.bus.rom65(1, asp) as u16 | (cpu.bus.rom65(1, asp + 1) as u16) << 8
    };
    cpu.step();
    assert_eq!(cpu.pc, task);
    assert_eq!(word(&cpu, 0x22), asp + 2);
    assert_eq!(cpu.sp(), sp);
}

// ------------------------------------------------------------------------------------ proof 5

/// P3M runs 10M instructions with no illegal opcode and reaches its main loop (BANK0 executed
/// tens of thousands of times). The watchdog is off for this run. FACT: P3M references 0x05 in
/// an interrupt handler (`8:4380 incb R5`, in a routine ending in RETEI at `8:43e0`), and its ROM
/// checksum loop at `8:3305` runs far longer than a watchdog period with no reference to 0x05.
/// INFERENCE: on the module, that handler keeps the watchdog serviced during the checksum;
/// interrupts are not modelled in V1.
#[test]
fn p3m_runs_10m_instructions_without_an_illegal_opcode() {
    let Some(mut cpu) = machine(P3M) else { return };
    cpu.bus.periph.watchdog_enabled = false;
    for _ in 0..10_000_000 {
        cpu.step();
    }
    let x = cpu.bus.x65.as_deref().unwrap();
    assert_eq!(cpu.stats.illegal, 0);
    assert_eq!(x.stats.fetch_outside_rom, 0);
    assert!(!x.expand, "P3M never enables memory expansion");
    assert!(x.stats.bankn[0] > 20_000, "BANK0 ran {} times", x.stats.bankn[0]);
    assert!(cpu.bus.periph.watchdog_kicks > 10_000);
}

/// With the watchdog on, the first reset comes in P3M's ROM checksum loop, more than 122,880
/// states after the last reference to 0x05 (the 8065 minimum period, HWREF Table 6-8).
#[test]
fn p3m_watchdog_expires_in_its_checksum_loop() {
    let Some(mut cpu) = machine(P3M) else { return };
    let mut last_kick_states = 0;
    let mut kicks = cpu.bus.periph.watchdog_kicks;
    for _ in 0..1_000_000 {
        let pc = cpu.pc;
        let states = cpu.states;
        if cpu.step() == Event::WatchdogReset {
            assert!((0x3305..=0x330b).contains(&pc), "reset at 8:{pc:04x}");
            let gap = states - last_kick_states;
            assert!((122_880..=131_072 + 64).contains(&gap), "gap {gap}");
            assert!(cpu.bus.x65.as_deref().unwrap().watchdog_reset_flag);
            return;
        }
        if cpu.bus.periph.watchdog_kicks != kicks {
            kicks = cpu.bus.periph.watchdog_kicks;
            last_kick_states = cpu.states;
        }
    }
    panic!("no watchdog reset in 1M steps");
}

// ------------------------------------------------------------------------------------ session edits

/// A code edit made through the session runs on an 8065 image, as it does on an 8061 one: the
/// boot bank's only copy is `Bus::mem`, which `PokeCal` writes. The edit puts `sjmp $` at the
/// reset address, so after a reset the PC stays there.
#[test]
fn a_session_code_edit_in_the_boot_bank_runs() {
    for rel in [P3M, BBS4] {
        let Some(rom) = common::required(rel) else { return };
        let mut s = Session::new();
        s.execute(Command::Load { path: rel.into(), image: rom }).unwrap();
        s.execute(Command::PokeCal { addr: 0x2000, bytes: vec![0x27, 0xFE] }).unwrap();
        s.execute(Command::Reset).unwrap();
        s.execute(Command::Run(RunLength::Seconds(0.01))).unwrap();
        let cpu = s.cpu().unwrap();
        assert_eq!((cpu.fetch_bank(), cpu.pc), (8, 0x2000), "{rel}: the edited reset code did not run");
        assert_eq!(cpu.bus.rom65(8, 0x2000), 0x27);
    }
}

/// A session maps the boot bank to its own file slot, so export without edits gives back the
/// file, and an edit lands in the boot bank's slot only. BBS4 and CBR2 hold bank 1 first and
/// XDT2 holds bank 8 first.
#[test]
fn a_session_exports_a_multi_bank_image_in_file_order() {
    for rel in [BBS4, XDT2, CBR2, P3M] {
        let Some(rom) = common::required(rel) else { return };
        let mut s = Session::new();
        s.execute(Command::Load { path: rel.into(), image: rom.clone() }).unwrap();
        assert!(s.current_image().unwrap() == rom, "{rel}: export without edits differs from the file");
        let before = s.cpu().unwrap().bus.mem[0x2010];
        s.execute(Command::PokeCal { addr: 0x2010, bytes: vec![before ^ 0xFF] }).unwrap();
        let out = s.current_image().unwrap();
        let diff: Vec<usize> = (0..rom.len()).filter(|&i| out[i] != rom[i]).collect();
        assert_eq!(diff.len(), 1, "{rel}: one edited byte, {} bytes differ", diff.len());
        let info = s.cpu().unwrap().bus.image.clone().unwrap();
        let slot = info.bank_map.iter().position(|&b| b == 8).unwrap();
        let in_slot = if info.slot_size == 0x10000 { 0x2010 } else { 0x10 };
        let want = if info.bank_map.len() > 1 { slot * info.slot_size + in_slot } else if rom.len() == 0x10000 { 0x2010 } else { 0x10 };
        assert_eq!(diff[0], want, "{rel}: the edit landed outside the boot bank's slot");
    }
}

/// With the corpus present, a missing image fails a proof test rather than skipping it.
#[test]
fn a_missing_image_fails_when_the_corpus_is_present() {
    if !common::corpus().is_dir() {
        return;
    }
    let r = std::panic::catch_unwind(|| common::required("roms/public/eec-v/no-such-image.bin"));
    assert!(r.is_err());
    assert!(common::required(P3M).is_some());
}
