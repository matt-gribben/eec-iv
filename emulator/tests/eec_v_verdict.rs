//! EEC-V build plan V2h: the 8065 health verdict (`health::verdict`: no illegal opcode, no
//! watchdog reset, the watchdog serviced, interrupts taken, HLOS never entered) on every
//! catalogued banked image, 2M instructions each with no stimulus, and the device-window census
//! (V2.5). Both are written as checked files under `docs/plans/evidence/eec-v/`
//! (`v2-verdict.tsv`, `window-census.tsv`); `EEC_V_WRITE=1` rewrites them, otherwise the run must
//! match them. The families in [`PROVEN`] must pass; the others (N9XL1N6 since V3d; CBR2, MPON,
//! Roger_Stock and PYAF246 too at V2h) are recorded, not asserted (the plan's V2h and V3d notes).
mod common;

use eec_emu::{machine_with_rom, CpuKind};
use std::path::PathBuf;

const INSTRUCTIONS: u64 = 2_000_000;

/// Families whose every image passes the verdict: V2's eleven; MPAL6, PYAF2, RZASA and RZAU1 since
/// the LSI D echo (Hx-D, V3d); the eight families of the eecanalyzer import (V3e).
const PROVEN: [&str; 23] = [
    "ATAFF", "CCAQA", "CDAN4", "CDAN6", "CQAB1", "CRAJ0", "CVAE7", "CVAF1", "JCOL", "KMAK6", "MPAL6", "N9XJ6", "NGIC9", "NGICA", "P3MA", "PYAF2", "RVAF3", "RVAFB", "RYAF0", "RYAK1",
    "RYAL0", "RZASA", "RZAU1",
];

fn catalog() -> Vec<String> {
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("the catalogue");
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5 && f[0] == "eec-v").map(|f| f[1].to_string()).collect()
}

struct Outcome {
    rel: String,
    verdict: Vec<&'static str>,
    p30: u64,
    windows: Vec<(u16, u64, u64)>,
}

fn run(rel: &str) -> Outcome {
    let rom = common::required(rel).expect("in the corpus");
    let mut cpu = machine_with_rom(&rom).unwrap_or_else(|e| panic!("{rel}: {e}"));
    assert_eq!(cpu.kind(), CpuKind::I8065, "{rel}");
    for _ in 0..INSTRUCTIONS {
        cpu.step();
    }
    let x = cpu.bus.x65.as_deref().unwrap();
    let mut addrs: Vec<u16> = x.stats.windows.keys().map(|&(a, _)| a).collect();
    addrs.dedup();
    let windows = addrs.into_iter().map(|a| (a, x.stats.windows.get(&(a, false)).copied().unwrap_or(0), x.stats.windows.get(&(a, true)).copied().unwrap_or(0))).collect();
    Outcome { rel: rel.to_string(), verdict: eec_emu::health::verdict(&cpu), p30: x.stats.interrupts[30], windows }
}

fn evidence(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/plans/evidence/eec-v").join(name)
}

fn check(name: &str, text: &str) {
    let path = evidence(name);
    if std::env::var_os("EEC_V_WRITE").is_some() {
        std::fs::write(&path, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} is missing; run with EEC_V_WRITE=1", path.display()));
    assert_eq!(text, want, "{} differs; rerun with EEC_V_WRITE=1 and review the diff", path.display());
}

/// V2.2 and V2.5 on every banked image of the catalogue (and P3M).
#[test]
fn every_banked_image_passes_the_8065_verdict() {
    if !common::corpus().is_dir() {
        return;
    }
    let mut images = catalog();
    images.push("P3MA/roms/P3M.bin".into());
    let outcomes: Vec<Outcome> = std::thread::scope(|s| {
        let chunks: Vec<Vec<String>> = images.chunks(images.len().div_ceil(8)).map(|c| c.to_vec()).collect();
        let handles: Vec<_> = chunks.into_iter().map(|c| s.spawn(move || c.iter().map(|r| run(r)).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let mut verdicts = String::from("image\tverdict\tp30\n");
    let mut census = String::from("image\taddress\treads\twrites\n");
    let mut failures = Vec::new();
    for o in &outcomes {
        let v = if o.verdict.is_empty() { "OK".to_string() } else { o.verdict.join(",") };
        verdicts.push_str(&format!("{}\t{v}\t{}\n", o.rel, o.p30));
        for (a, r, w) in &o.windows {
            census.push_str(&format!("{}\t{a:04X}\t{r}\t{w}\n", o.rel));
        }
        // A ledger split off a group by its key (EEC-V V3c, D11) is `<GROUP>-<key8>`.
        let family = o.rel.split('/').next().unwrap().split('-').next().unwrap();
        if PROVEN.contains(&family) && !o.verdict.is_empty() {
            failures.push(format!("{}: {v}", o.rel));
        }
    }
    eprintln!("{verdicts}");
    assert!(failures.is_empty(), "a proven family fails the verdict: {failures:?}");
    check("v2-verdict.tsv", &verdicts);
    check("window-census.tsv", &census);
}
