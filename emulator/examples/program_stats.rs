//! Prints the program database summary (`src/program.rs`) of each image given (8061 or 8065), or
//! of every EEC-IV and EEC-V image in the public catalogue when none is given, with the time each
//! build took.
//!
//! ```text
//! cargo run --release --example program_stats -- ../research/09-calibrations/GUFB/roms/A9L.bin
//! cargo run --release --example program_stats            # the whole public catalogue
//! cargo run --release --example program_stats -- --detail <image>   # bases, pointers, no-context functions
//! cargo run --release --example program_stats -- --range 8:24e0 8:2520 <image>   # blocks in a range
//! ```

use eec_emu::addr::Addr;
use eec_emu::identity;
use eec_emu::program::Program;
use eec_emu::Bus;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn catalogue() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations");
    let text = std::fs::read_to_string(root.join("roms/public/catalog.tsv")).expect("catalog.tsv");
    text.lines()
        .skip(1)
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|f| f.len() >= 2 && (f[0] == "eec-iv" || f[0] == "eec-v"))
        .map(|f| root.join(f[1]))
        .collect()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let detail = args.iter().any(|a| a == "--detail");
    args.retain(|a| a != "--detail");
    // `--range lo hi` (hex, `bank:addr` on an 8065): print the blocks in that range with their
    // successors and functions.
    let range = args.iter().position(|a| a == "--range").map(|i| {
        let r = (Addr::parse_loose(&args[i + 1]).expect("range start"), Addr::parse_loose(&args[i + 2]).expect("range end"));
        args.drain(i..i + 3);
        r
    });
    let mut paths: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
    if paths.is_empty() {
        paths = catalogue();
    }
    println!("image\tinstr\tblocks\tshared\tfunctions\tcalls\tlookup_calls\txrefs\tunresolved\tbases\tram\tscalars\tflags\tno_context\torphans\tms");
    for p in paths {
        let Ok(rom) = std::fs::read(&p) else {
            eprintln!("{}: cannot read", p.display());
            continue;
        };
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() {
            eprintln!("{}: does not load", p.display());
            continue;
        }
        let t = Instant::now();
        let map = identity::code_map(&bus);
        let prog = Program::build(&bus, &map);
        let ms = t.elapsed().as_millis();
        let s = prog.stats;
        let name = p.strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations")).unwrap_or(&p).display().to_string();
        println!(
            "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{ms}",
            s.instructions, s.blocks, s.shared_blocks, s.functions, s.call_sites, s.lookup_call_sites, s.xrefs, s.unresolved, prog.bases.len(), s.ram_vars, s.scalars, s.flags, s.no_context, s.orphan_blocks
        );
        if let Some((lo, hi)) = range {
            let (lo, hi) = (prog.loc(lo).expect("range start"), prog.loc(hi).expect("range end"));
            for b in prog.blocks.iter().filter(|b| b.start >= lo && b.start <= hi) {
                let succs: Vec<String> = b.succs.iter().map(|&a| prog.addr(a).to_string()).collect();
                let fns: Vec<String> = b.functions.iter().map(|&f| prog.addr(prog.functions[f as usize].entry).to_string()).collect();
                println!("  block {}-{} ({} instructions) succs {succs:?} functions {fns:?}", prog.addr(b.start), prog.addr(b.end - 1), b.instructions);
                let mut a = b.start;
                while a < b.end {
                    let i = prog.instr(a).unwrap();
                    println!("      {i}");
                    a += i.len as u32;
                }
            }
        }
        if detail {
            for b in &prog.bases {
                println!("  base R{:02x} = {:#06x} ({} uses, {} writers)", b.reg, b.value, b.uses, b.writers);
            }
            let mut ptrs = prog.pointers.clone();
            ptrs.sort_by_key(|p| std::cmp::Reverse(p.uses));
            for p in ptrs.iter().take(12) {
                println!("  pointer R{:02x} ({} uses, {} writers)", p.reg, p.uses, p.writers);
            }
            let orphans: Vec<String> = prog.blocks.iter().filter(|b| b.functions.is_empty()).map(|b| prog.addr(b.start).to_string()).collect();
            println!("  orphan blocks: {orphans:?}");
            for f in prog.functions.iter().filter(|f| f.context.is_empty()) {
                let callers: Vec<String> = f.callers.iter().map(|&c| prog.addr(prog.calls[c as usize].site).to_string()).collect();
                let origins: Vec<String> = f.origins.iter().map(|&o| prog.origin_name(f.entry, o)).collect();
                println!("  no context: {} origins {origins:?} callers {callers:?} instructions {}", prog.addr(f.entry), f.instructions);
            }
        }
    }
}
