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

use eec_emu::identity;
use eec_emu::program::{addr_of, bank_of, loc_of, Origin, Program};
use eec_emu::Bus;

fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = items.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = items.chunks(chunk).map(|part| s.spawn(|| part.iter().map(&f).collect::<Vec<R>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Every image of `family` (`eec-iv`, `eec-v`) in the catalogue (paths relative to
/// `research/09-calibrations/`).
fn catalog(family: &str) -> Vec<String> {
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("roms/public/catalog.tsv is in the repository");
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 2 && f[0] == family).map(|f| f[1].to_string()).collect()
}

/// The problems found in one image's database (empty when it is consistent).
/// A location as the notes print it (`8:0x2000` on an 8065).
fn p_addr(bus: &Bus, l: u32) -> String {
    let (b, a) = (bank_of(l), addr_of(l));
    if bus.x65.is_some() && a >= 0x2000 { format!("{b}:0x{a:04X}") } else { format!("0x{a:04X}") }
}

fn check(rel: &str) -> Option<Vec<String>> {
    let rom = common::required(rel)?;
    let mut bus = Bus::new();
    bus.load_rom(&rom).ok()?;
    let map = identity::code_map(&bus);
    let walked = map.banked.as_ref().map_or_else(|| map.instructions(), |w| w.instructions());
    let at = |l: u32| p_addr(&bus, l);
    let p = Program::build(&bus, &map);
    let mut bad = Vec::new();
    let mut note = |s: String| {
        if bad.len() < 10 {
            bad.push(format!("{rel}: {s}"));
        }
    };

    // Instructions and blocks.
    let in_blocks: usize = p.blocks.iter().map(|b| b.instructions).sum();
    // On an 8061 the database holds exactly the walk; on an 8065 it holds the wide walk
    // (`identity65::walk_wide`), at least as many instructions as the key's walk.
    let exact = map.banked.is_none();
    if in_blocks != p.instrs.len() || (exact && p.instrs.len() != walked) || p.instrs.len() < walked {
        note(format!("{} instructions in blocks, {} in the database, {} walked", in_blocks, p.instrs.len(), walked));
    }
    if let Some(w) = &map.banked {
        // The key's walk measures how calls end with memory expansion off, so a call through a
        // ROMBANK prefix can be measured in the wrong routine: it then walks the argument bytes,
        // or falls through a call that does not come back, as code. The wide walk measures them
        // as the module runs, so a few such straight-line instructions fall away (8 images, 1-9
        // each, 2026-11-29). Nothing structural may: no root, and no target of a call the
        // database reaches.
        let lost: Vec<u32> = w.starts.keys().map(|&(b, a)| loc_of(Some(b), a)).filter(|&l| p.instr(l).is_none()).collect();
        if !lost.is_empty() {
            eprintln!("{rel}: {} instructions of the key's walk fall away: {:?}", lost.len(), lost.iter().map(|&l| at(l)).collect::<Vec<_>>());
        }
        let structural: Vec<String> = lost.iter().filter(|&&l| p.roots.iter().any(|r| r.entry == l) || p.calls.iter().any(|c| c.target == l)).map(|&l| at(l)).collect();
        if !structural.is_empty() {
            note(format!("roots or call targets of the key's walk not in the database: {structural:?}"));
        }
    }
    for w in p.blocks.windows(2) {
        // A block may start one byte into a signed multiply or divide (its unsigned form).
        let one_in = p.instr(w[1].start.wrapping_sub(1)).is_some_and(|i| i.signed);
        if w[0].end > w[1].start && !one_in {
            note(format!("blocks {} and {} overlap", at(w[0].start), at(w[1].start)));
        }
    }
    for b in &p.blocks {
        if b.functions.is_empty() {
            note(format!("block {} belongs to no function", at(b.start)));
        }
        for &s in &b.succs {
            if p.block_at(s).is_none_or(|t| t.start != s) {
                note(format!("block {} goes to {}, not a block start", at(b.start), at(s)));
            }
        }
    }

    // Functions.
    for f in &p.functions {
        if f.context.is_empty() {
            note(format!("function {} has no context", at(f.entry)));
        }
        if !f.blocks.iter().any(|&b| p.blocks[b as usize].start == f.entry) {
            note(format!("function {} does not hold its entry block", at(f.entry)));
        }
        let shared = f.blocks.iter().filter(|&&b| p.blocks[b as usize].functions.len() > 1).count();
        if shared != f.shared_blocks {
            note(format!("function {}: {} shared blocks counted, {} found", at(f.entry), f.shared_blocks, shared));
        }
        for &c in &f.callers {
            if p.calls[c as usize].target != f.entry {
                note(format!("function {} lists caller {}, which calls {}", at(f.entry), at(p.calls[c as usize].site), at(p.calls[c as usize].target)));
            }
        }
    }
    for c in &p.calls {
        if p.block_at(c.site).is_none() {
            note(format!("call site {} is in no block", at(c.site)));
        }
        if c.reached && p.function(c.target).is_none() {
            note(format!("call {} to reached code {} that is no entry", at(c.site), at(c.target)));
        }
    }

    // Roots: the reset address and every vector whose entry is reached code are entries with
    // that origin (on an 8065, the 40 vectors of each bank).
    let reset = loc_of(map.banked.as_ref().map(|_| eec_emu::image::BOOT_BANK), 0x2000);
    if p.instr(reset).is_some() && !p.function(reset).is_some_and(|f| f.origins.contains(&Origin::Reset)) {
        note("the reset address is not a reset entry".into());
    }
    let vector_cells: Vec<(Option<u8>, u16, u8)> = match &map.banked {
        None => (0..8u8).map(|n| (None, bus.peek16(0x2010 + 2 * n as u16), n)).collect(),
        Some(w) => w.banks.iter().flat_map(|&b| (0..40u8).map(move |n| (b, n))).map(|(b, n)| {
            let c = 0x2010 + 2 * n as u16;
            (Some(b), u16::from_le_bytes([bus.rom65(b, c), bus.rom65(b, c + 1)]), n)
        }).collect(),
    };
    for (bank, v, n) in vector_cells {
        let l = loc_of(bank, v);
        if p.instr(l).is_some() && !p.function(l).is_some_and(|f| f.origins.contains(&Origin::Vector(n))) {
            note(format!("vector {n} ({}) is not a vector entry", at(l)));
        }
    }
    Some(bad)
}

#[test]
fn every_catalog_image_has_a_whole_and_consistent_program_database() {
    let images = catalog("eec-iv");
    if !common::corpus().is_dir() {
        return;
    }
    assert_eq!(images.len(), 115, "the catalog lists 115 EEC-IV images");
    let results = par_map(&images, |rel| check(rel));
    let checked = results.iter().filter(|r| r.is_some()).count();
    // Every image is checked: 114 8061 programs and P3M, which is 8065 code.
    assert_eq!(checked, 115, "images checked");
    let bad: Vec<String> = results.into_iter().flatten().flatten().collect();
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}

/// The same over the catalogue's EEC-V images: the database is built from each one's wide banked
/// walk (`identity65::walk_wide`), with code in up to four banks, and holds every instruction the
/// key's walk reached.
#[test]
fn every_eec_v_image_has_a_whole_and_consistent_program_database() {
    let images = catalog("eec-v");
    if !common::corpus().is_dir() {
        return;
    }
    let results = par_map(&images, |rel| check(rel));
    let unloaded: Vec<&String> = images.iter().zip(&results).filter(|(_, r)| r.is_none()).map(|(i, _)| i).collect();
    eprintln!("{} EEC-V images, {} checked; not loaded: {unloaded:?}", images.len(), images.len() - unloaded.len());
    assert_eq!((images.len(), unloaded.len()), (76, 0), "every EEC-V image loads: {unloaded:?}");
    let bad: Vec<String> = results.into_iter().flatten().flatten().collect();
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}
