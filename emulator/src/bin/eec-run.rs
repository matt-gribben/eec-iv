//! Run a ROM from reset and report what happened.
//!
//! `eec-run <rom.bin> [--steps N] [--trace N] [--no-watchdog]`
//!   --steps N      instructions to execute (default 5,000,000)
//!   --trace N      print the first N executed instructions
//!   --no-watchdog  disable the watchdog model
//!   --odd-report   list instructions that made odd-address word accesses or wrote into the ROM window
//!   --seconds S    run for S seconds of emulated time instead of a step count
//!   --hsi HEX      drive the HSI pins (bit n = HSIn, 1 = high; default FF)
//!   --a9l-koeo     A9L bench: STI grounded, in-range sensors, BP pulses, OCC/FPM models
//!   --prerun S     (with --a9l-koeo) first run S seconds with STI open, then key-cycle keeping
//!                  KAM 0x0700-0x07FF, so the strategy sees a valid KAM signature
//!   --sto-bit N    LSO bit carrying STO for the decoded-codes summary (default 5, as on A9L)
use eec_emu::harness::{self, A9lBench, InputModel, Static};
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::sto::PulseClass;
use eec_emu::{machine_with_rom, Event};
use std::collections::HashMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: eec-run <rom.bin> [--steps N | --seconds S] [--trace N] [--no-watchdog] [--odd-report]");
        eprintln!("                 [--hsi HEX] [--a9l-koeo [--prerun S]] [--sto-bit N]");
        std::process::exit(2);
    }
    let mut steps: u64 = 5_000_000;
    let mut trace: u64 = 0;
    let mut wd = true;
    let mut odd_report = false;
    let mut seconds: Option<f64> = None;
    let mut hsi: Option<u8> = None;
    let mut a9l_koeo = false;
    let mut sto_bit: u8 = 5;
    let mut prerun: Option<f64> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--steps" => {
                steps = args[i + 1].parse().expect("steps");
                i += 1;
            }
            "--trace" => {
                trace = args[i + 1].parse().expect("trace");
                i += 1;
            }
            "--seconds" => {
                seconds = Some(args[i + 1].parse().expect("seconds"));
                i += 1;
            }
            "--hsi" => {
                hsi = Some(u8::from_str_radix(&args[i + 1], 16).expect("hex HSI pin byte"));
                i += 1;
            }
            "--sto-bit" => {
                sto_bit = args[i + 1].parse().expect("sto bit 0-7");
                if sto_bit > 7 {
                    eprintln!("--sto-bit must be 0-7");
                    std::process::exit(2);
                }
                i += 1;
            }
            "--prerun" => {
                prerun = Some(args[i + 1].parse().expect("prerun seconds"));
                i += 1;
            }
            "--a9l-koeo" => a9l_koeo = true,
            "--no-watchdog" => wd = false,
            "--odd-report" => odd_report = true,
            a => {
                eprintln!("unknown arg {}", a);
                std::process::exit(2)
            }
        }
        i += 1;
    }
    let image = match std::fs::read(&args[1]) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: cannot read {}: {}", args[1], e);
            std::process::exit(1)
        }
    };
    let mut cpu = match machine_with_rom(&image) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: cannot load {}: {}", args[1], e);
            std::process::exit(1)
        }
    };
    if image.len() != 0x10000 && image.len() > 0xE000 {
        println!("note: image is {} bytes; only the first 0xE000 were mapped at 0x2000", image.len());
    }
    cpu.bus.periph.watchdog_enabled = wd;
    let mut model: Box<dyn InputModel> = Box::new(Static);
    if let Some(p) = prerun {
        let pre = harness::run_seconds(&mut cpu, &mut Static, p);
        harness::key_cycle(&mut cpu, 0x0700..=0x07FF);
        // Decode only what happens after key-on (LSO is 0 after the reset).
        cpu.bus.periph.clear_lso_log();
        println!(
            "prerun {:.1} s with STI open ({} instructions, {} watchdog resets, {} illegal), then key cycle (KAM kept)",
            p, pre.instructions, pre.watchdog_resets, pre.illegal
        );
    }
    let start_states = cpu.states;
    if a9l_koeo {
        harness::a9l_koeo_inputs(&mut cpu);
        model = Box::new(A9lBench::new());
    }
    if let Some(p) = hsi {
        cpu.bus.periph.set_hsi_pins(p);
    }
    let end_states = seconds.map(|s| start_states + (s * STATES_PER_SECOND as f64) as u64);
    if end_states.is_some() {
        steps = u64::MAX;
    }

    let mut pc_hist: HashMap<u16, u64> = HashMap::new();
    let mut illegal: Vec<(u16, u8)> = Vec::new();
    let mut wd_resets = Vec::new();
    let mut odd_sites: HashMap<u16, u64> = HashMap::new();
    let mut rom_write_sites: HashMap<u16, u64> = HashMap::new();
    for n in 0..steps {
        if end_states.is_some_and(|e| cpu.states >= e) {
            break;
        }
        model.update(&mut cpu);
        if n < trace {
            let ins = cpu.decode_at(cpu.pc);
            println!("{:>8} {:04x}: {:<24} SP={:04x} PSW={:04x}", n, cpu.pc, ins.to_string(), cpu.sp(), cpu.f.psw());
        }
        *pc_hist.entry(cpu.pc).or_default() += 1;
        let (pc0, odd0, rw0) = (cpu.pc, cpu.bus.stats.odd_word_accesses, cpu.bus.stats.rom_writes);
        let ev = cpu.step();
        if odd_report && cpu.bus.stats.odd_word_accesses != odd0 {
            *odd_sites.entry(pc0).or_default() += 1;
        }
        if odd_report && cpu.bus.stats.rom_writes != rw0 {
            *rom_write_sites.entry(pc0).or_default() += 1;
        }
        match ev {
            Event::Illegal { addr, op } => {
                if illegal.len() < 20 {
                    illegal.push((addr, op));
                }
            }
            Event::WatchdogReset => wd_resets.push(n),
            _ => {}
        }
    }
    let ms = cpu.states as f64 * 3.0 / 15.0e6 * 1000.0;
    println!("--- summary ---");
    println!("instructions: {}   machine states: {}  (~{:.1} ms of 8061 time @ 15 MHz)", cpu.stats.instructions, cpu.states, ms);
    println!("final PC {:04x}  SP {:04x}  PSW {:04x}", cpu.pc, cpu.sp(), cpu.f.psw());
    println!("interrupts taken by bit [HSO2,TMR,AD,HSIdat,EXT,HSO1,HSI1,HSI0]: {:?}", cpu.stats.interrupts);
    println!(
        "watchdog kicks: {}  watchdog resets: {} (main-run steps {:?})",
        cpu.bus.periph.watchdog_kicks,
        cpu.stats.watchdog_resets,
        &wd_resets[..wd_resets.len().min(5)]
    );
    println!("illegal opcodes: {} {:?}", cpu.stats.illegal, illegal.iter().map(|(a, o)| format!("{:04x}:{:02x}", a, o)).collect::<Vec<_>>());
    println!("ROM writes attempted: {} last {:?}   odd word accesses: ext {} (A0-toggle) internal {}", cpu.bus.stats.rom_writes, cpu.bus.stats.last_rom_write, cpu.bus.stats.odd_word_accesses, cpu.bus.stats.odd_word_internal);
    println!("HSO commands queued now: {}  HSO events fired: {}  overflows: {}", cpu.bus.periph.hso_cam.len(), cpu.bus.periph.hso_fired, cpu.bus.periph.hso_overflows);
    println!("HSI pins {:02x} mask {:02x}  captures {} lost {}  queued {}", cpu.bus.periph.hsi_pins(), cpu.bus.periph.hsi_mask, cpu.bus.periph.hsi_captures, cpu.bus.periph.hsi_lost, cpu.bus.periph.hsi_queued());
    let blocks = harness::sto_blocks(&cpu, sto_bit);
    let t0 = start_states as f64 / STATES_PER_SECOND as f64;
    println!("STO (LSO bit {}): {} block(s), times since key-on", sto_bit, blocks.len());
    for b in &blocks {
        let what = match b.class {
            PulseClass::Fast | PulseClass::Slow => {
                let (od, cont) = b.split_at_separator();
                format!("codes {:?}  (on-demand {:?} | continuous {:?})", b.codes, od, cont)
            }
            _ => format!("{} pulse(s)", b.pulses),
        };
        println!("  {:<6} {:9.3}-{:9.3} s  {}", format!("{:?}", b.class), b.start - t0, b.end - t0, what);
    }
    // A code is complete once the decoder's next-code gap has passed after it.
    if let Some(b) = blocks.iter().rev().find(|b| b.class.code_gap().is_some()) {
        let gap = b.class.code_gap().unwrap_or(0.0);
        let run_end = cpu.bus.periph.states as f64 / STATES_PER_SECOND as f64;
        if run_end - b.end < gap {
            println!("  note: the run ended {:.2} s after the last pulse; the last code may be cut off", run_end - b.end);
        }
    }
    if let Some(at) = cpu.bus.periph.lso_log_truncated_at {
        println!(
            "  warning: LSO change log full ({} entries) at {:.3} s; nothing after that was decoded",
            cpu.bus.periph.lso_log_limit,
            at as f64 / STATES_PER_SECOND as f64 - t0
        );
    }
    if odd_report {
        let mut v: Vec<_> = odd_sites.into_iter().collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.1));
        println!("odd word access sites:");
        for (pc, n) in v.iter().take(10) {
            println!("  {:04x} {:>8}  {}", pc, n, cpu.decode_at(*pc));
        }
        let mut v: Vec<_> = rom_write_sites.into_iter().collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.1));
        println!("ROM-window write sites:");
        for (pc, n) in v.iter().take(10) {
            println!("  {:04x} {:>8}  {}", pc, n, cpu.decode_at(*pc));
        }
    }
    // Health verdict (exit status 3 if unhealthy): no illegal opcodes, no watchdog resets,
    // the watchdog was serviced, and at least one interrupt was taken.
    let mut problems = Vec::new();
    if cpu.stats.illegal > 0 {
        problems.push("illegal-opcode");
    }
    if cpu.stats.watchdog_resets > 0 {
        problems.push("watchdog-reset");
    }
    if cpu.bus.periph.lso_log_truncated_at.is_some() {
        problems.push("lso-log-truncated");
    }
    if wd && cpu.bus.periph.watchdog_kicks == 0 {
        problems.push("no-watchdog-kicks");
    }
    if cpu.stats.interrupts.iter().sum::<u64>() == 0 {
        problems.push("no-interrupts");
    }
    let top_pcs: Vec<_> = pc_hist.iter().map(|(&pc, &n)| (pc, n)).collect();
    let mut top: Vec<_> = top_pcs;
    top.sort_by_key(|e| std::cmp::Reverse(e.1));
    println!("hottest PCs:");
    for (pc, n) in top.iter().take(12) {
        let ins = cpu.decode_at(*pc);
        println!("  {:04x} {:>10}  {}", pc, n, ins);
    }
    if problems.is_empty() {
        println!("verdict: OK");
    } else {
        println!("verdict: FAIL {}", problems.join(","));
        std::process::exit(3);
    }
}
