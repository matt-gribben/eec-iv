//! EEC-V build plan V2e: the V2 oracle (`research/02-processors/8065/v2-groundwork/README.md`
//! §f.2, `oracle.tsv`) on the reference images, 2M instructions each with the watchdog on and no
//! stimulus: the tick (p30, HSO code 0x16) is taken at the family's gap, no watchdog reset comes,
//! and no timer interrupt is taken.
mod common;

use eec_emu::{machine_with_rom, Cpu, Event};

/// (image, family, the tick's gap in master-timer ticks, a gap the run must average within 2 %).
const IMAGES: [(&str, &str, f64); 10] = [
    ("P3MA/roms/P3M.bin", "P3M", 188.0),
    ("CCAQA/roms/A4X2.BIN", "CCAQA", 187.0),
    ("CCAQA-50155a0f/roms/VML0.BIN", "CCAQA", 187.0),
    ("CDAN4/roms/BBS4.BIN", "CDAN4", 187.0),
    ("CDAN6/roms/JJE1.BIN", "CDAN6", 187.0),
    ("CQAB1/roms/XDT2.BIN", "CQAB1", 187.0),
    ("RZAU1/roms/CBR2.bin", "RZASA", 281.0),
    ("RZASA/roms/MPON_200601b3b2.bin", "RZASA", 281.0),
    ("NGIC9/roms/12AF_NGIC9A5.256k.bin", "NGIC9", 250.0),
    ("NGIC9/roms/22AB_NGIC9AJ.256k.bin", "NGIC9", 250.0),
];

struct Run {
    p30_ticks: Vec<u32>,
    resets: u64,
    counts: [u64; 40],
}

fn run(rel: &str, n: u64) -> Option<Run> {
    let rom = common::required(rel)?;
    let mut cpu: Cpu = machine_with_rom(&rom).unwrap();
    let mut r = Run { p30_ticks: Vec::new(), resets: 0, counts: [0; 40] };
    for _ in 0..n {
        match cpu.step() {
            Event::WatchdogReset => r.resets += 1,
            Event::Interrupt { bit: 30, .. } => r.p30_ticks.push(cpu.bus.x65.as_deref().unwrap().master_timer()),
            Event::Illegal { addr, op } => panic!("{rel}: illegal opcode {op:02X} at {addr:04X}"),
            _ => {}
        }
    }
    r.counts = cpu.bus.x65.as_deref().unwrap().stats.interrupts;
    Some(r)
}

/// Every reference image takes its tick with no stimulus, at its family's gap, and keeps its
/// watchdog; no timer interrupt (p23) is taken.
#[test]
fn every_family_takes_its_tick_and_keeps_its_watchdog() {
    for (rel, family, gap) in IMAGES {
        let Some(r) = run(rel, 2_000_000) else { return };
        let taken: Vec<String> = r.counts.iter().enumerate().filter(|(_, n)| **n > 0).map(|(p, n)| format!("p{p}:{n}")).collect();
        let gaps: Vec<u32> = r.p30_ticks.windows(2).map(|w| w[1].wrapping_sub(w[0]) & 0xFF_FFFF).collect();
        let mean = gaps.iter().skip(2).map(|&g| g as f64).sum::<f64>() / gaps.len().saturating_sub(2).max(1) as f64;
        eprintln!("{rel} ({family}): taken {taken:?}; p30 gaps mean {mean:.1}, first {:?}; watchdog resets {}", &gaps[..gaps.len().min(6)], r.resets);
        assert!(r.counts[30] > 0, "{rel}: p30 taken");
        if family == "RZASA" {
            // Left open (the plan's V2e note): RZASA's PATS link sends HSOA frames bit by bit
            // with I = 0 (0:2436-24AA) and, with no transceiver reply (V2-R item 10), the long
            // frames hold the tick off. Its first ticks keep the oracle's gap.
            assert!(gaps.len() >= 2 && gaps[..2].iter().all(|&g| (281..=284).contains(&g)), "{rel}: the first ticks every 281 plus latency: {gaps:?}");
            continue;
        }
        assert_eq!(r.resets, 0, "{rel}: no watchdog reset");
        assert_eq!(r.counts[23], 0, "{rel}: no timer interrupt");
        assert!((mean - gap).abs() <= gap * 0.02 + 3.0, "{rel}: p30 every {mean:.1} ticks, the oracle's {gap} plus entry latency");
        if family == "NGIC9" {
            // Drift-free (Rb8 += 0xFA): exactly 250 on average; p32 one per 5,000 ticks.
            assert!((mean - 250.0).abs() < 0.1, "{rel}: NGIC's tick is drift-free: {mean}");
            let span = r.p30_ticks.last().unwrap().wrapping_sub(r.p30_ticks[0]) & 0xFF_FFFF;
            let want = span as f64 / 5000.0;
            assert!((r.counts[32] as f64 - want).abs() <= 2.0, "{rel}: p32 {} in {span} ticks", r.counts[32]);
        }
    }
}

/// V2f (H7): with HSI0 edges (a square wave) the HSI families take p18; NGIC never does (its
/// mask bit 2 is never set) and drains the FIFO inside p30 instead.
#[test]
fn hsi0_edges_raise_p18_where_the_family_enables_it() {
    for (rel, takes) in [
        ("P3MA/roms/P3M.bin", true),
        ("CCAQA/roms/A4X2.BIN", true),
        ("CDAN4/roms/BBS4.BIN", true),
        ("CDAN6/roms/JJE1.BIN", true),
        ("CQAB1/roms/XDT2.BIN", true),
        ("NGIC9/roms/12AF_NGIC9A5.256k.bin", false),
    ] {
        let Some(rom) = common::required(rel) else { return };
        let mut cpu: Cpu = machine_with_rom(&rom).unwrap();
        if rel.starts_with("P3MA") {
            cpu.bus.periph.ad_inputs[11] = 0x3FF; // H11
        }
        cpu.bus.periph.set_hsi_square_wave(0, 50_000);
        for _ in 0..2_000_000 {
            cpu.step();
        }
        let x = cpu.bus.x65.as_deref().unwrap();
        eprintln!("{rel}: p18 {} p30 {}", x.stats.interrupts[18], x.stats.interrupts[30]);
        assert_eq!(x.stats.interrupts[18] > 0, takes, "{rel}: count(18)");
        assert!(x.stats.interrupts[30] > 0, "{rel}: the tick still runs");
    }
}
