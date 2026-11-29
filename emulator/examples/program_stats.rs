//! Prints the program database summary (`src/program.rs`) of each 8061 image given, or of every
//! EEC-IV image in the public catalogue when none is given, with the time each build took.
//!
//! ```text
//! cargo run --release --example program_stats -- ../research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin
//! cargo run --release --example program_stats            # the whole public EEC-IV catalogue
//! cargo run --release --example program_stats -- --detail <image>   # bases, pointers, no-context functions
//! ```

use eec_emu::cpu::CpuKind;
use eec_emu::identity;
use eec_emu::program::Program;
use eec_emu::Bus;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn catalogue() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations/roms/public");
    let text = std::fs::read_to_string(root.join("catalog.tsv")).expect("catalog.tsv");
    text.lines()
        .skip(1)
        .filter_map(|l| l.split('\t').nth(1))
        .filter(|p| p.starts_with("eec-iv/"))
        .map(|p| root.join(p))
        .collect()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let detail = args.iter().any(|a| a == "--detail");
    args.retain(|a| a != "--detail");
    // `--range lo hi` (hex): print the blocks in that range with their successors and functions.
    let range = args.iter().position(|a| a == "--range").map(|i| {
        let r = (u16::from_str_radix(&args[i + 1], 16).unwrap(), u16::from_str_radix(&args[i + 2], 16).unwrap());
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
        if bus.load_rom(&rom).is_err() || bus.kind() != CpuKind::I8061 {
            eprintln!("{}: not an 8061 image", p.display());
            continue;
        }
        let t = Instant::now();
        let map = identity::code_map(&bus);
        let prog = Program::build(&bus, &map);
        let ms = t.elapsed().as_millis();
        let s = prog.stats;
        let name = p.strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations/roms/public")).unwrap_or(&p).display().to_string();
        println!(
            "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{ms}",
            s.instructions, s.blocks, s.shared_blocks, s.functions, s.call_sites, s.lookup_call_sites, s.xrefs, s.unresolved, prog.bases.len(), s.ram_vars, s.scalars, s.flags, s.no_context, s.orphan_blocks
        );
        if let Some((lo, hi)) = range {
            for b in prog.blocks.iter().filter(|b| b.start >= lo && b.start <= hi) {
                let succs: Vec<String> = b.succs.iter().map(|a| format!("{a:04x}")).collect();
                let fns: Vec<String> = b.functions.iter().map(|&f| format!("{:04x}", prog.functions[f as usize].entry)).collect();
                println!("  block {:04x}-{:04x} ({} instructions) succs {succs:?} functions {fns:?}", b.start, b.end, b.instructions);
                let mut a = b.start;
                while (a as u32) < b.end {
                    let i = prog.instr(a).unwrap();
                    println!("      {i}");
                    a += i.len as u16;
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
            let orphans: Vec<String> = prog.blocks.iter().filter(|b| b.functions.is_empty()).map(|b| format!("{:04x}", b.start)).collect();
            println!("  orphan blocks: {orphans:?}");
            for f in prog.functions.iter().filter(|f| f.context.is_empty()) {
                let callers: Vec<String> = f.callers.iter().map(|&c| format!("{:04x}", prog.calls[c as usize].site)).collect();
                let origins: Vec<String> = f.origins.iter().map(|o| o.name()).collect();
                println!("  no context: {:04x} origins {origins:?} callers {callers:?} instructions {}", f.entry, f.instructions);
            }
        }
    }
}
