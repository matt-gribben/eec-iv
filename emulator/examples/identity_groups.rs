//! Groups every EEC-IV image in the public ROM catalog by strategy identity (`src/identity.rs`)
//! and prints the groups next to the catalog's folders and checksum validation.
//!
//! ```text
//! cargo run --release --example identity_groups              # groups and folder splits
//! cargo run --release --example identity_groups -- --dynamic # also: executed vs walked code
//! ```
//!
//! For each group: the strategy id, the reached code, and each member's path, calibration id and
//! the catalog's checksum validation. Then every catalog folder whose images fall into more than
//! one group, with how their code differs, and the GUF family against the 32 KB A9L.
//!
//! `--dynamic` runs each image for 2 s of emulated time with no inputs (`harness::Static`) and
//! reports how many of the instruction addresses it executed the static walk did not reach.
//! This measures what the walk misses; it does not feed the identity.

use eec_emu::harness::{InputModel, Static};
use eec_emu::identity::{self, CodeMap, Identity, StrategyId};
use eec_emu::{Bus, Cpu};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

struct Image {
    path: String,
    validation: String,
    bus: Bus,
    map: CodeMap,
    id: Identity,
}

fn folder(path: &str) -> String {
    let p: Vec<&str> = path.split('/').collect();
    // eec-iv/<source>/<folder>/<file> or eec-iv/<source>/<file>
    if p.len() >= 4 { format!("{}/{}", p[1], p[2]) } else { p[1].to_string() }
}

/// Executed instruction addresses in 2 s with no inputs, and how many the walk did not reach.
fn dynamic(bus: &Bus, map: &CodeMap) -> (usize, usize) {
    let mut cpu = Cpu::new(bus.clone());
    let mut seen = BTreeSet::new();
    let end = cpu.states + 2 * eec_emu::periph::STATES_PER_SECOND;
    while cpu.states < end {
        Static.update(&mut cpu);
        seen.insert(cpu.pc);
        cpu.step();
    }
    let rom: Vec<u16> = seen.into_iter().filter(|&a| a >= bus.rom_start).collect();
    let missed = rom.iter().filter(|&&a| !map.is_start(a)).count();
    (rom.len(), missed)
}

fn main() {
    let dyn_cov = std::env::args().any(|a| a == "--dynamic");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations/roms/public");
    let Ok(catalog) = std::fs::read_to_string(root.join("catalog.tsv")) else {
        eprintln!("catalog not found under {}", root.display());
        return;
    };
    let mut images = Vec::new();
    let mut odd_images = 0;
    for line in catalog.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 5 || f[0] != "eec-iv" {
            continue;
        }
        let Ok(rom) = std::fs::read(root.join(f[1])) else {
            eprintln!("missing {}", f[1]);
            continue;
        };
        let mut bus = Bus::new();
        if let Err(e) = bus.load_rom(&rom) {
            eprintln!("{}: {e}", f[1]);
            continue;
        }
        let map = identity::code_map(&bus);
        let id = identity::identify_with(&bus, &map);
        let odd = map.starts().filter(|&a| identity::odd_word_register(&eec_emu::decode(a, |x| bus.peek8(x)))).count();
        if odd > 0 {
            odd_images += 1;
            println!("{}: {odd} reached instructions name an odd word register", f[1]);
        }
        images.push(Image { path: f[1].to_string(), validation: f[4].to_string(), bus, map, id });
    }
    let mut groups: BTreeMap<StrategyId, Vec<usize>> = BTreeMap::new();
    for (i, im) in images.iter().enumerate() {
        groups.entry(im.id.strategy).or_default().push(i);
    }
    let mut order: Vec<_> = groups.iter().collect();
    order.sort_by_key(|(_, v)| images[v[0]].path.clone());
    println!("{} images, {} strategy ids, {odd_images} images with odd word registers in reached code\n", images.len(), groups.len());
    for (sid, members) in &order {
        let first = &images[members[0]].id;
        let s = &first.stats;
        println!(
            "strategy {} ({} instructions, {} code bytes; vectors {}, pushed {}, table sites {} entries {}, arg sites {}, rejected {}, illegal stops {}, conflicts {})",
            sid.short(),
            first.instructions,
            first.code_bytes,
            s.vectors,
            s.pushed,
            s.table_sites,
            s.table_entries,
            s.arg_sites,
            s.rejected,
            s.illegal_stops,
            s.conflicts
        );
        for &i in members.iter() {
            let im = &images[i];
            let ck = im.id.checksum_end.map(|e| format!("{e:04x}")).unwrap_or("none".into());
            let dynamic = if dyn_cov {
                let (n, missed) = dynamic(&im.bus, &im.map);
                format!("  executed {n}, not walked {missed}")
            } else {
                String::new()
            };
            println!("    {:<44} cal {}  data to {:04x} (checksum end {ck})  [{}]{dynamic}", im.path, im.id.calibration.short(), im.id.data_range.1, im.validation);
        }
    }
    println!("\nFolders split over more than one strategy id:");
    let mut by_folder: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, im) in images.iter().enumerate() {
        by_folder.entry(folder(&im.path)).or_default().push(i);
    }
    for (f, members) in &by_folder {
        let ids: BTreeSet<_> = members.iter().map(|&i| images[i].id.strategy).collect();
        if ids.len() < 2 {
            continue;
        }
        println!("  {f}: {} ids", ids.len());
        let a = &images[members[0]];
        let mut shown = BTreeSet::new();
        for &i in &members[1..] {
            let b = &images[i];
            if a.id.strategy == b.id.strategy || !shown.insert(b.id.strategy) {
                continue;
            }
            let d = identity::compare(&a.bus, &a.map, &b.bus, &b.map);
            println!("    {} vs {}: {d:?} (similarity {:.3})", a.path, b.path, d.similarity());
        }
    }
    // Every pair of groups: different ids over identical bytes would mean the walk, not the
    // code, tells them apart.
    println!("\nGroups whose shared instructions are byte-identical (walk differences, not code):");
    let reps: Vec<usize> = order.iter().map(|(_, m)| m[0]).collect();
    let mut walk_only = 0;
    for (x, &i) in reps.iter().enumerate() {
        for &j in &reps[x + 1..] {
            let (a, b) = (&images[i], &images[j]);
            let d = identity::compare(&a.bus, &a.map, &b.bus, &b.map);
            if d.changed == 0 && d.same > 100 {
                walk_only += 1;
                println!("    {} vs {}: {d:?}", a.path, b.path);
            }
        }
    }
    println!("  {walk_only} pairs");
    // The catalog's checksum routine address (`@addr`) is an independent sign of the code.
    let at = |v: &str| v.split('@').nth(1).map(str::to_string);
    println!("\nChecksum routine addresses (catalog) per strategy id:");
    for (sid, members) in &order {
        let addrs: BTreeSet<String> = members.iter().filter_map(|&i| at(&images[i].validation)).collect();
        if addrs.len() > 1 {
            println!("    {} spans {addrs:?}", sid.short());
        }
    }
    let mut by_addr: BTreeMap<String, BTreeSet<StrategyId>> = BTreeMap::new();
    for im in &images {
        if let Some(a) = at(&im.validation) {
            by_addr.entry(a).or_default().insert(im.id.strategy);
        }
    }
    for (a, ids) in &by_addr {
        if ids.len() > 1 {
            println!("    @{a} has {} ids: {:?}", ids.len(), ids.iter().map(|s| s.short()).collect::<Vec<_>>());
        }
    }
    if let Some(a) = images.iter().find(|im| im.path.ends_with("openeec-A9L/A9L.bin")) {
        println!("\nAgainst openeec-A9L/A9L.bin ({}):", a.id.strategy.short());
        for b in images.iter().filter(|im| im.path.contains("GUF") || im.path.contains("A9L")) {
            let d = identity::compare(&a.bus, &a.map, &b.bus, &b.map);
            println!("    {:<44} {} {d:?} (similarity {:.3})", b.path, b.id.strategy.short(), d.similarity());
        }
    }
}
