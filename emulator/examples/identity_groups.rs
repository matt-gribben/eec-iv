//! Groups every EEC-IV image in the public ROM catalog by strategy identity (`src/identity.rs`)
//! and prints the groups next to the catalog's folders and checksum validation.
//!
//! ```text
//! cargo run --release --example identity_groups                 # groups and folder splits
//! cargo run --release --example identity_groups -- --dynamic     # also: executed vs walked code
//! cargo run --release --example identity_groups -- --golden      # rewrite tests/data/identity-golden.tsv
//! cargo run --release --example identity_groups -- --signatures  # rewrite the code.sig of GUFB, 58665f2f (ANY1), GHAJ0, CZAW0-e708e5b1, 50a1cbf8, GTAS4 (1GAA) and 7af4e252 (BABY), and of every ledger whose reference image is 8065 code
//! ```
//!
//! For each group: the strategy id, the reached code, and each member's path (relative to
//! `research/09-calibrations/`, as catalog column 2 gives it), calibration id, verdict and the
//! catalog's checksum validation. Then every source folder (the image's folder under
//! `roms/public/` before it moved beside its ledger, from `roms/MOVED.tsv`) whose images fall
//! into more than one group, with how their code differs, and the GUF family against the 32 KB
//! A9L. It ends with the GUFB key (the GUFB ledger's `[identity] key` must equal it).
//!
//! `--dynamic` runs each image for 2 s of emulated time with no inputs (`harness::Static`) and
//! reports how many of the instruction addresses it executed the static walk did not reach.
//! This measures what the walk misses; it does not feed the identity.
//!
//! `--golden` and `--signatures` regenerate the pinned results after a change to the walk, the
//! hashes or the emulator (bump `identity::IDENTITY_SCHEME` first, and set `[identity] key` in
//! `research/09-calibrations/GUFB/ledger.toml` to the key printed at the end).

use eec_emu::harness::{InputModel, Static};
use eec_emu::identity::{self, CodeMap, CodeSignature, Identity, StrategyId};
use eec_emu::{Bus, Cpu};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

struct Image {
    path: String,
    /// The catalog path before the move (`eec-iv/<source>/…`), for the source-folder report.
    old: String,
    validation: String,
    bus: Bus,
    map: CodeMap,
    id: Identity,
}

/// `roms/MOVED.tsv` read backwards: today's path to the old catalog path (under `roms/public/`).
fn old_paths(cal: &std::path::Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(cal.join("roms/MOVED.tsv")).unwrap_or_else(|e| panic!("roms/MOVED.tsv: {e}"));
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).map(|f| (f[1].to_string(), f[0].trim_start_matches("public/").to_string())).collect()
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
    let end = cpu.states + 2 * eec_emu::periph::DEFAULT_STATES_PER_SECOND;
    while cpu.states < end {
        Static.update(&mut cpu);
        seen.insert(cpu.pc);
        cpu.step();
    }
    let rom: Vec<u16> = seen.into_iter().filter(|&a| a >= bus.rom_start).collect();
    let missed = rom.iter().filter(|&&a| !map.is_start(a)).count();
    (rom.len(), missed)
}

/// Walks every image, several at a time.
fn walk_all(rows: Vec<(String, String, String, Bus)>) -> Vec<Image> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = rows.len().div_ceil(threads).max(1);
    let mut rows = rows;
    let mut parts = Vec::new();
    while !rows.is_empty() {
        let rest = rows.split_off(chunk.min(rows.len()));
        parts.push(std::mem::replace(&mut rows, rest));
    }
    std::thread::scope(|s| {
        let handles: Vec<_> = parts
            .into_iter()
            .map(|part| {
                s.spawn(move || {
                    part.into_iter()
                        .map(|(path, old, validation, bus)| {
                            let map = identity::code_map(&bus);
                            let id = identity::identify_with(&bus, &map);
                            Image { path, old, validation, bus, map, id }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dyn_cov = args.iter().any(|a| a == "--dynamic");
    let golden = args.iter().any(|a| a == "--golden");
    let signatures = args.iter().any(|a| a == "--signatures");
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Catalog column 2 is relative to research/09-calibrations/ (each member image sits beside its ledger).
    let root = here.join("../research/09-calibrations");
    let catalog = std::fs::read_to_string(root.join("roms/public/catalog.tsv")).unwrap_or_else(|e| panic!("catalog not found under {}: {e}", root.display()));
    let old = old_paths(&root);
    let mut rows = Vec::new();
    for line in catalog.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 5 || f[0] != "eec-iv" {
            continue;
        }
        // A missing or unloadable image would make the golden file incomplete: stop.
        let rom = std::fs::read(root.join(f[1])).unwrap_or_else(|e| panic!("{}: {e}", f[1]));
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap_or_else(|e| panic!("{}: {e}", f[1]));
        // Images added after the move have no MOVED.tsv row; they are listed under "added".
        let was = old.get(f[1]).cloned().unwrap_or_else(|| format!("eec-iv/added/{}", f[1]));
        rows.push((f[1].to_string(), was, f[4].to_string(), bus));
    }
    let images = walk_all(rows);
    let mut odd_images = 0;
    for im in &images {
        let odd = im.map.starts().filter(|&a| identity::odd_word_register(&eec_emu::decode(a, |x| im.bus.peek8(x)))).count();
        if odd > 0 {
            odd_images += 1;
            println!("{}: {odd} reached instructions name an odd word register", im.path);
        }
    }
    let mut groups: BTreeMap<StrategyId, Vec<usize>> = BTreeMap::new();
    for (i, im) in images.iter().enumerate() {
        groups.entry(im.id.strategy).or_default().push(i);
    }
    let mut order: Vec<_> = groups.iter().collect();
    order.sort_by_key(|(_, v)| images[v[0]].path.clone());
    println!("{} images, {} strategy ids (scheme {}), {odd_images} images with odd word registers in reached code\n", images.len(), groups.len(), identity::IDENTITY_SCHEME);
    for (sid, members) in &order {
        let first = &images[members[0]].id;
        let s = &first.stats;
        println!(
            "strategy {} ({} instructions, {} code bytes; vectors {}, pushed {}, table sites {} entries {}, arg sites {}, rejected {}, not adjacent {}, illegal stops {}, conflicts {})",
            sid.short(),
            first.instructions,
            first.code_bytes,
            s.vectors,
            s.pushed,
            s.table_sites,
            s.table_entries,
            s.arg_sites,
            s.rejected,
            s.not_adjacent,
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
            let above = if im.id.data_above > 0 { format!(" + {} bytes above", im.id.data_above) } else { String::new() };
            println!("    {:<44} cal {}  data to {:04x}{above} (checksum end {ck})  {}  [{}]{dynamic}", im.path, im.id.calibration.short(), im.id.data_range.1, im.id.verdict, im.validation);
        }
    }
    println!("\nFolders split over more than one strategy id:");
    let mut by_folder: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, im) in images.iter().enumerate() {
        by_folder.entry(folder(&im.old)).or_default().push(i);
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
    let sigs: Vec<CodeSignature> = reps.iter().map(|&i| CodeSignature::of(&images[i].bus, &images[i].map, &images[i].path, images[i].id.key())).collect();
    let mut walk_only = 0;
    for x in 0..reps.len() {
        for y in x + 1..reps.len() {
            let d = identity::compare_signatures(&sigs[x], &sigs[y]);
            if d.changed == 0 && d.same > 100 {
                walk_only += 1;
                println!("    {} vs {}: {d:?}", images[reps[x]].path, images[reps[y]].path);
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
    let a9l = images.iter().find(|im| im.path == "GUFB/roms/A9L.bin").expect("openeec A9L in the catalog");
    println!("\nAgainst GUFB/roms/A9L.bin ({}):", a9l.id.strategy.short());
    for b in images.iter().filter(|im| im.old.contains("GUF") || im.old.contains("A9L")) {
        let d = identity::compare(&a9l.bus, &a9l.map, &b.bus, &b.map);
        println!("    {:<44} {} {d:?} (similarity {:.3})", b.path, b.id.strategy.short(), d.similarity());
    }
    println!("\nGUFB key: {} (research/09-calibrations/GUFB/ledger.toml: key = \"{}\")", a9l.id.key(), a9l.id.key());
    if golden {
        let mut text = String::from("# Strategy identity of every EEC-IV image in research/09-calibrations/roms/public/catalog.tsv.\n# Written by `cargo run --release --example identity_groups -- --golden`; checked by tests/identity.rs.\n# path\tscheme\tstrategy\tcalibration\tverdict\tfingerprint\n");
        for im in &images {
            text.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", im.path, im.id.scheme, im.id.strategy, im.id.calibration, im.id.verdict, im.id.fingerprint));
        }
        let out = here.join("tests/data/identity-golden.tsv");
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        std::fs::write(&out, text).unwrap();
        println!("wrote {}", out.display());
    }
    if signatures {
        let sig = CodeSignature::of(&a9l.bus, &a9l.map, "GUFB", a9l.id.key());
        let out = here.join("../research/09-calibrations/GUFB/code.sig");
        std::fs::write(&out, sig.to_bytes()).unwrap();
        println!("wrote {} ({} instructions)", out.display(), sig.entries.len());
        // ANY1 (58665f2f), the reference image of the first native EDIS ledger; the signature's
        // name is the ledger's `strategy`, as the loader requires.
        let any1 = images.iter().find(|im| im.path == "58665f2f/roms/ANY1.bin").expect("eecanalyzer ANY1 in the catalog");
        let sig = CodeSignature::of(&any1.bus, &any1.map, "58665f2f", any1.id.key());
        let out = here.join("../research/09-calibrations/58665f2f/code.sig");
        std::fs::write(&out, sig.to_bytes()).unwrap();
        println!("wrote {} ({} instructions, key {})", out.display(), sig.entries.len(), any1.id.key());
        // The native EDIS ledgers whose definitions apply (EDIS E4 step S1b): each signature is
        // named after its ledger's `strategy` and taken from the ledger's reference image.
        // GTAS4 (1GAA) and 7af4e252 (BABY), the Scorpio Cosworth BOA's two images, ported from ANY1
        // (research/05-hardware-io/boa-definition/).
        for (strategy, image) in [("GHAJ0", "GHAJ0/roms/ANTI.bin"), ("CZAW0-e708e5b1", "CZAW0-e708e5b1/roms/T4J1.BIN"), ("50a1cbf8", "50a1cbf8/roms/VET1.BIN"), ("GTAS4", "GTAS4/roms/1GAA.bin"), ("7af4e252", "7af4e252/roms/BABY.bin")] {
            let im = images.iter().find(|im| im.path == image).unwrap_or_else(|| panic!("{image} in the catalog"));
            let sig = CodeSignature::of(&im.bus, &im.map, strategy, im.id.key());
            let out = here.join(format!("../research/09-calibrations/{strategy}/code.sig"));
            std::fs::write(&out, sig.to_bytes()).unwrap();
            println!("wrote {} ({} instructions, key {})", out.display(), sig.entries.len(), im.id.key());
        }
        // Every ledger whose reference image is 8065 code (the EEC-V groups, P3M): its code.sig,
        // named after the ledger's `strategy`, from the reference member's image beside the ledger.
        resign_8065(&root);
    }
}

/// Rewrites the `code.sig` of every ledger under `root` whose reference member's image is 8065
/// code, named after the ledger's `strategy` (as the loader requires) and with the key the image
/// has now.
fn resign_8065(root: &std::path::Path) {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.join("code.sig").is_file() && p.join("ledger.toml").is_file()).collect();
    dirs.sort();
    for d in dirs {
        let text = std::fs::read_to_string(d.join("ledger.toml")).unwrap();
        let Some(image) = reference_image(&text) else { continue };
        let Ok(rom) = std::fs::read(d.join(&image)) else { continue };
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() || bus.x65.is_none() {
            continue;
        }
        let Some(old) = CodeSignature::from_bytes(&std::fs::read(d.join("code.sig")).unwrap()) else { continue };
        let map = identity::code_map(&bus);
        let id = identity::identify_with(&bus, &map);
        let name = ledger_strategy(&text).unwrap_or(old.name.clone());
        let sig = CodeSignature::of(&bus, &map, &name, id.key());
        std::fs::write(d.join("code.sig"), sig.to_bytes()).unwrap();
        println!("wrote {}/code.sig ({} instructions, key {} was {})", d.display(), sig.entries.len(), id.key(), old.key);
    }
}

/// The image path of the `[identity] reference` member of a ledger's text (`[members.<id>]`
/// `image = "..."`), relative to the ledger's folder.
/// The ledger's `[identity] strategy`.
fn ledger_strategy(text: &str) -> Option<String> {
    let mut in_identity = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_identity = l == "[identity]";
            continue;
        }
        if let (true, Some((k, v))) = (in_identity, l.split_once('=')) {
            if k.trim() == "strategy" {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

fn reference_image(text: &str) -> Option<String> {
    let value = |line: &str, key: &str| -> Option<String> {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    };
    let mut section = "";
    let mut reference = None;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            section = l;
            continue;
        }
        if section == "[identity]" {
            if let Some(r) = value(l, "reference") {
                reference = Some(r);
            }
        }
    }
    let want = format!("[members.{}]", reference?);
    let mut in_member = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_member = l == want;
            continue;
        }
        if in_member {
            if let Some(i) = value(l, "image") {
                return Some(i);
            }
        }
    }
    None
}
