//! AN0 proofs over the public corpus (`docs/plans/analysis-workbench.md`, phase AN0): the
//! program database (`src/program.rs`) of every 8061 image in the catalogue is whole and
//! consistent.
//!
//! - Every instruction the walk reached is in exactly one block, and blocks do not overlap
//!   (except an instruction one byte into a signed multiply or divide, which the walk allows).
//! - Every block belongs to a function (no orphan code), and a block that two functions reach
//!   is the only kind that belongs to more than one.
//! - Every function is reached from the reset path or an interrupt vector (it has a context).
//! - Every successor is a block start, every call site lies in a block, and every caller listed
//!   for a function calls its entry.
//! - The interrupt vectors and the reset address are entries with those origins.
mod common;

use eec_emu::cpu::CpuKind;
use eec_emu::identity;
use eec_emu::program::{Origin, Program};
use eec_emu::Bus;

fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = items.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = items.chunks(chunk).map(|part| s.spawn(|| part.iter().map(&f).collect::<Vec<R>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Every EEC-IV image in the catalogue (paths relative to `research/09-calibrations/`).
fn catalog() -> Vec<String> {
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("roms/public/catalog.tsv is in the repository");
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 2 && f[0] == "eec-iv").map(|f| f[1].to_string()).collect()
}

/// The problems found in one image's database (empty when it is consistent).
fn check(rel: &str) -> Option<Vec<String>> {
    let rom = common::required(rel)?;
    let mut bus = Bus::new();
    bus.load_rom(&rom).ok()?;
    if bus.kind() != CpuKind::I8061 {
        return None;
    }
    let map = identity::code_map(&bus);
    let p = Program::build(&bus, &map);
    let mut bad = Vec::new();
    let mut note = |s: String| {
        if bad.len() < 10 {
            bad.push(format!("{rel}: {s}"));
        }
    };

    // Instructions and blocks.
    let in_blocks: usize = p.blocks.iter().map(|b| b.instructions).sum();
    if in_blocks != p.instrs.len() || p.instrs.len() != map.instructions() {
        note(format!("{} instructions in blocks, {} in the database, {} walked", in_blocks, p.instrs.len(), map.instructions()));
    }
    for w in p.blocks.windows(2) {
        // A block may start one byte into a signed multiply or divide (its unsigned form).
        let one_in = p.instr(w[1].start.wrapping_sub(1)).is_some_and(|i| i.signed);
        if w[0].end > w[1].start as u32 && !one_in {
            note(format!("blocks {:04x} and {:04x} overlap", w[0].start, w[1].start));
        }
    }
    for b in &p.blocks {
        if b.functions.is_empty() {
            note(format!("block {:04x} belongs to no function", b.start));
        }
        for &s in &b.succs {
            if p.block_at(s).is_none_or(|t| t.start != s) {
                note(format!("block {:04x} goes to {s:04x}, not a block start", b.start));
            }
        }
    }

    // Functions.
    for f in &p.functions {
        if f.context.is_empty() {
            note(format!("function {:04x} has no context", f.entry));
        }
        if !f.blocks.iter().any(|&b| p.blocks[b as usize].start == f.entry) {
            note(format!("function {:04x} does not hold its entry block", f.entry));
        }
        let shared = f.blocks.iter().filter(|&&b| p.blocks[b as usize].functions.len() > 1).count();
        if shared != f.shared_blocks {
            note(format!("function {:04x}: {} shared blocks counted, {} found", f.entry, f.shared_blocks, shared));
        }
        for &c in &f.callers {
            if p.calls[c as usize].target != f.entry {
                note(format!("function {:04x} lists caller {:04x}, which calls {:04x}", f.entry, p.calls[c as usize].site, p.calls[c as usize].target));
            }
        }
    }
    for c in &p.calls {
        if p.block_at(c.site).is_none() {
            note(format!("call site {:04x} is in no block", c.site));
        }
        if c.reached && p.function(c.target).is_none() {
            note(format!("call {:04x} to reached code {:04x} that is no entry", c.site, c.target));
        }
    }

    // Roots.
    if map.is_start(0x2000) && !p.function(0x2000).is_some_and(|f| f.origins.contains(&Origin::Reset)) {
        note("the reset address is not a reset entry".into());
    }
    for n in 0..8u8 {
        let v = bus.peek16(0x2010 + 2 * n as u16);
        if map.is_start(v) && !p.function(v).is_some_and(|f| f.origins.contains(&Origin::Vector(n))) {
            note(format!("vector {n} ({v:04x}) is not a vector entry"));
        }
    }
    Some(bad)
}

#[test]
fn every_catalog_image_has_a_whole_and_consistent_program_database() {
    let images = catalog();
    if !common::corpus().is_dir() {
        return;
    }
    assert_eq!(images.len(), 115, "the catalog lists 115 EEC-IV images");
    let results = par_map(&images, |rel| check(rel));
    let checked = results.iter().filter(|r| r.is_some()).count();
    // P3M is 8065 code; every other image is an 8061 program.
    assert_eq!(checked, 114, "8061 images checked");
    let bad: Vec<String> = results.into_iter().flatten().flatten().collect();
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}
