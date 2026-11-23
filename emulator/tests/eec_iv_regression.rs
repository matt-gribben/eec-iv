//! EEC-IV regression across the public corpus: every EEC-IV image in the catalog must give the
//! same `eec-run` health verdict and the same execution trace as on commit 703f850, the last
//! commit before 8065 support (`docs/plans/eec-v.md` §5: "the 112 public EEC-IV images give the
//! same `eec-run` verdicts and traces with `CpuKind::I8061`").
//!
//! The pinned values are in `testdata/eec-iv-regression.tsv`. They were generated on 703f850 by
//! running this file with `EEC_REGRESSION_PRINT=1` (it prints the table instead of checking it).
//! Per image:
//! - `verdict`: `eec-run`'s health rules over 2M instructions with the static input model:
//!   no illegal opcode, no watchdog reset, LSO log not truncated, watchdog kicked, at least one
//!   interrupt taken (the README's M6 smoke run);
//! - `trace`: FNV-1a 64 over (PC, PSW, SP, event) for each of the first 100,000 instructions;
//! - `final`: FNV-1a 64 over machine states, PC, PSW, instruction count, interrupt counts and
//!   the 64 KiB address space (`peek8`) after the 2M instructions.
mod common;

use eec_emu::{machine_with_rom, Cpu, CpuKind, Event};
use std::fmt::Write as _;

const STEPS: u64 = 2_000_000;
const TRACE_STEPS: u64 = 100_000;

struct Fnv(u64);
impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= x as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
}

fn event_code(e: Event) -> u16 {
    match e {
        Event::None => 0,
        Event::Illegal { op, .. } => 0x100 | op as u16,
        Event::Interrupt { bit, .. } => 0x200 | bit as u16,
        Event::WatchdogReset => 0x300,
    }
}

/// (verdict, trace hash, final-state hash) exactly as pinned in the TSV.
fn run(cpu: &mut Cpu) -> (String, u64, u64) {
    let mut trace = Fnv::new();
    for n in 0..STEPS {
        if n < TRACE_STEPS {
            trace.u16(cpu.pc);
            trace.u16(cpu.f.psw());
            trace.u16(cpu.sp());
        }
        let ev = cpu.step();
        if n < TRACE_STEPS {
            trace.u16(event_code(ev));
        }
    }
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
    if cpu.bus.periph.watchdog_kicks == 0 {
        problems.push("no-watchdog-kicks");
    }
    if cpu.stats.interrupts.iter().sum::<u64>() == 0 {
        problems.push("no-interrupts");
    }
    let verdict = if problems.is_empty() { "OK".to_string() } else { format!("FAIL:{}", problems.join(",")) };
    let mut fin = Fnv::new();
    fin.u64(cpu.states);
    fin.u16(cpu.pc);
    fin.u16(cpu.f.psw());
    fin.u64(cpu.stats.instructions);
    for i in cpu.stats.interrupts.iter() {
        fin.u64(*i);
    }
    let mem: Vec<u8> = (0..=0xFFFFu16).map(|a| cpu.bus.peek8(a)).collect();
    fin.bytes(&mem);
    (verdict, trace.0, fin.0)
}

/// Every EEC-IV image in the catalog (path relative to `research/09-calibrations/`).
fn catalog() -> Vec<String> {
    if !common::corpus().is_dir() {
        return vec![];
    }
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("roms/public/catalog.tsv is in the repository");
    text.lines()
        .skip(1)
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|f| f.len() >= 5 && f[0] == "eec-iv")
        .map(|f| f[1].to_string())
        .collect()
}

fn pinned() -> Vec<(String, String, u64, u64)> {
    let text = include_str!("../testdata/eec-iv-regression.tsv");
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f[0].to_string(), f[1].to_string(), u64::from_str_radix(f[2], 16).unwrap(), u64::from_str_radix(f[3], 16).unwrap())
        })
        .collect()
}

/// Run `paths` on all cores; results in input order, with the processor the loader chose.
/// `None` when the image is missing.
fn run_all(paths: &[String]) -> Vec<Option<(CpuKind, String, u64, u64)>> {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
    let chunk = paths.len().div_ceil(n).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = paths
            .chunks(chunk)
            .map(|c| {
                s.spawn(move || {
                    c.iter()
                        .map(|p| {
                            let rom = common::rom(p)?;
                            let mut cpu = machine_with_rom(&rom).unwrap_or_else(|e| panic!("{p}: {e}"));
                            let kind = cpu.kind();
                            let (v, t, f) = run(&mut cpu);
                            Some((kind, v, t, f))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

#[test]
fn eec_iv_images_match_the_pre_8065_baseline() {
    let paths = catalog();
    if paths.is_empty() {
        eprintln!("corpus catalog missing; skipped");
        return;
    }
    if std::env::var("EEC_REGRESSION_PRINT").is_ok() {
        let results = run_all(&paths);
        let mut out = String::new();
        for (p, r) in paths.iter().zip(results) {
            if let Some((_, v, t, f)) = r {
                writeln!(out, "{p}\t{v}\t{t:016x}\t{f:016x}").unwrap();
            }
        }
        println!("{out}");
        return;
    }
    let pins = pinned();
    assert_eq!(paths.len(), 113, "the catalog lists 113 EEC-IV images");
    assert_eq!(pins.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), paths, "the baseline lists the catalog's EEC-IV images, in catalog order");
    let healthy: Vec<_> = pins.iter().filter(|p| p.1 == "OK").collect();
    assert_eq!(healthy.len(), 112, "the baseline has 112 healthy EEC-IV images");
    let paths: Vec<String> = healthy.iter().map(|p| p.0.clone()).collect();
    let results = run_all(&paths);
    let mut checked = 0;
    let mut bad = Vec::new();
    for (pin, r) in healthy.iter().zip(results) {
        let Some((kind, v, t, f)) = r else { continue };
        checked += 1;
        if kind != CpuKind::I8061 {
            bad.push(format!("{}: loaded as {kind:?}, not as an 8061 image", pin.0));
        }
        if (v.as_str(), t, f) != (pin.1.as_str(), pin.2, pin.3) {
            bad.push(format!("{}: now {v} {t:016x} {f:016x}, pinned {} {:016x} {:016x}", pin.0, pin.1, pin.2, pin.3));
        }
    }
    eprintln!("{checked} of {} pinned EEC-IV images checked", healthy.len());
    assert_eq!(checked, healthy.len(), "every pinned image in the catalog must be present and load");
    assert!(bad.is_empty(), "EEC-IV behaviour changed:\n{}", bad.join("\n"));
}
