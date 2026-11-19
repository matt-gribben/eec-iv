//! Strategy identity (`src/identity.rs`) over the public EEC-IV images: images of one strategy
//! share a strategy id whatever their calibration or file layout, different strategies do not,
//! and the A9L definition applies to exactly the strategy it is verified on.
//! Results and the full grouping: research `09-calibrations/strategy-identity.md`
//! (`cargo run --release --example identity_groups` prints it).
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness::{InputModel, Static};
use eec_emu::identity::{self, CodeMap, Identity, StrategyId};
use eec_emu::tables::{self, TableCursor};
use eec_emu::Bus;
use std::collections::{BTreeMap, BTreeSet};

const GUFB: &[&str] = &[
    "eecanalyzer/GUFB/A3M.BIN",
    "eecanalyzer/GUFB/A3M1.BIN",
    "eecanalyzer/GUFB/A3M2.BIN",
    "eecanalyzer/GUFB/A9M.BIN",
    "eecanalyzer/GUFB/D3D.BIN",
    "eecanalyzer/GUFB/S0Z.BIN",
    "eecanalyzer/GUFB/X3Z.BIN",
    "openeec-A9L/A9L.bin",
    "kvitek/A9L.BIN",
    "dantob/0A9L/A9L.BIN",
];
const CBAZA: &[&str] = &[
    "eecanalyzer/CBAZA/FCL0.BIN",
    "eecanalyzer/CBAZA/J4J1.BIN",
    "eecanalyzer/CBAZA/L4C1.BIN",
    "eecanalyzer/CBAZA/S4M1.BIN",
    "eecanalyzer/CBAZA/T4M0.BIN",
    "eecanalyzer/CBAZA/U4P0.BIN",
    "eecanalyzer/CBAZA/W4H0.BIN",
    "eecanalyzer/CBAZA/ZA0.BIN",
    "mercury64/KID2/T4M02.bin",
];
const ANY1: &[&str] = &[
    "eecanalyzer/ANY1/ANY1.bin",
    "eecanalyzer/ANY1/GUM0.bin",
    "eecanalyzer/ANY1/HAG0.bin",
    "eecanalyzer/ANY1/KIP0.bin",
    "eecanalyzer/ANY1/LAG0.bin",
    "eecanalyzer/ANY1/M3Y.bin",
    "eecanalyzer/ANY1/NAP2.bin",
    "eecanalyzer/ANY1/RAT1.bin",
];
const GUF1: &[&str] = &["eecanalyzer/GUF1/A9P.BIN", "eecanalyzer/GUF1/A9T.BIN", "eecanalyzer/GUF1/C3W.BIN", "eecanalyzer/GUF1/C3W1.BIN"];
const GUFA: &[&str] = &["eecanalyzer/GUFA/A9S.BIN", "eecanalyzer/GUFA/8LD.BIN"];
const GSALI: &[&str] = &["eecanalyzer/GSALI/M2Y.BIN", "eecanalyzer/GSALI/X1A2.BIN", "eecanalyzer/GSALI/X2P.bin", "eecanalyzer/GSALI/Z1Z2.bin"];
/// AHACA without AKC0, which carries a one-instruction patch.
const AHACA: &[&str] = &["eecanalyzer/AHACA/BIO0.bin", "eecanalyzer/AHACA/MOB1.BIN"];
/// LA3 in 32 KB files (the 56 KB LA3_MAF and LA3_SD carry different code).
const LA3: &[&str] = &["openeec-LA3/la3.bin", "eecanalyzer/LA3/LA3.BIN", "eecanalyzer/LA3/8UA.BIN", "eecanalyzer/LA3/LB3.BIN"];

fn load(rel: &str) -> Option<Bus> {
    let rom = common::rom(&format!("public/eec-iv/{rel}"))?;
    let mut bus = Bus::new();
    bus.load_rom(&rom).ok()?;
    Some(bus)
}

fn id(rel: &str) -> Option<Identity> {
    load(rel).map(|b| identity::identify(&b))
}

/// Strategy ids of the images of `group` that are present.
fn ids(group: &[&str]) -> Vec<(String, StrategyId)> {
    group.iter().filter_map(|r| id(r).map(|i| (r.to_string(), i.strategy))).collect()
}

/// Every EEC-IV image in the catalog: (path, catalog validation column).
fn catalog() -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(common::corpus().join("public/catalog.tsv")) else { return vec![] };
    text.lines()
        .skip(1)
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|f| f.len() >= 5 && f[0] == "eec-iv")
        .map(|f| (f[1].trim_start_matches("eec-iv/").to_string(), f[4].to_string()))
        .collect()
}

#[test]
fn images_of_one_strategy_share_an_id() {
    for (name, group) in [("GUFB", GUFB), ("CBAZA", CBAZA), ("ANY1", ANY1), ("GUF1", GUF1), ("GUFA", GUFA), ("LA3", LA3)] {
        let v = ids(group);
        let distinct: BTreeSet<_> = v.iter().map(|(_, s)| *s).collect();
        eprintln!("{name}: {} images, ids {:?}", v.len(), distinct.iter().map(|s| s.short()).collect::<Vec<_>>());
        assert!(distinct.len() <= 1, "{name}: {v:?}");
    }
}

#[test]
fn different_strategies_get_different_ids() {
    let reps = ["openeec-A9L/A9L.bin", "eecanalyzer/GUF1/A9P.BIN", "eecanalyzer/GUFA/A9S.BIN", "eecanalyzer/CBAZA/T4M0.BIN", "openeec-LA3/la3.bin", "openeec-X1L/X1L.bin", "eecanalyzer/ANY1/ANY1.bin", "eecanalyzer/GSALI/M2Y.BIN", "eecanalyzer/GHAJ0/ANTI.bin", "openeec-SD8A/8SD.bin", "eecanalyzer/DC/DC.BIN"];
    let v = ids(&reps);
    let distinct: BTreeSet<_> = v.iter().map(|(_, s)| *s).collect();
    assert_eq!(distinct.len(), v.len(), "{v:?}");
}

/// The catalog's checksum routine address (`@addr` in the validation column) is evidence about
/// the code that does not come from the walk: one strategy id never has two of them.
#[test]
fn one_id_never_spans_two_checksum_routines() {
    let mut seen: BTreeMap<StrategyId, BTreeSet<String>> = BTreeMap::new();
    for (path, validation) in catalog() {
        let (Some(at), Some(i)) = (validation.split('@').nth(1), id(&path)) else { continue };
        seen.entry(i.strategy).or_default().insert(at.to_string());
    }
    for (s, at) in &seen {
        assert_eq!(at.len(), 1, "{} spans {at:?}", s.short());
    }
}

/// The 32 KB A9L, its 56 KB copy from dantob (junk from 0xA000 up) and the same bytes laid out
/// as 56 KB padded with FF or as 64 KB have one strategy id and one calibration id; so do the
/// 32 KB and 56 KB copies of DE.
#[test]
fn layouts_of_one_image_agree() {
    let Some(rom) = common::a9l_image() else { return };
    let ident = |image: &[u8]| {
        let mut b = Bus::new();
        b.load_rom(image).unwrap();
        identity::identify(&b)
    };
    let base = ident(&rom);
    let mut padded = rom.clone();
    padded.resize(0xE000, 0xFF);
    let mut full = vec![0u8; 0x2000];
    full.extend_from_slice(&padded);
    full.resize(0x10000, 0xFF);
    for (name, image) in [("56 KB, FF", padded), ("64 KB", full)] {
        let i = ident(&image);
        assert_eq!((i.strategy, i.calibration), (base.strategy, base.calibration), "{name}");
    }
    if let Some(dantob) = id("dantob/0A9L/A9L.BIN") {
        assert_eq!((dantob.strategy, dantob.calibration), (base.strategy, base.calibration), "dantob 56 KB with junk above 0xA000");
    }
    // A second real pair: the DC strategy's DE in a 32 KB file and in a 56 KB file (LUX0).
    if let (Some(de32), Some(de56)) = (id("eecanalyzer/DC/DE.bin"), id("eecanalyzer/LUX0/DE.BIN")) {
        assert_eq!((de56.strategy, de56.calibration), (de32.strategy, de32.calibration), "DC/DE.bin and LUX0/DE.BIN");
    }
    assert_eq!(base.checksum_end, Some(0x9FFF));
    assert!(base.code_bytes > 24_000 && base.data_bytes > 8_000, "{base:?}");
}

/// Catch codes of one strategy carry different calibrations. (A3M and A3M1 are byte-identical
/// from 0x2000 to 0x9FFF, so they share a calibration id; that is right.)
#[test]
fn catch_codes_of_one_strategy_have_different_calibration_ids() {
    for group in [GUFB, CBAZA, ANY1] {
        let mut cal: BTreeMap<_, Vec<&str>> = BTreeMap::new();
        for rel in group {
            let Some(i) = id(rel) else { continue };
            cal.entry(i.calibration).or_default().push(rel);
        }
        for (c, members) in &cal {
            let allowed = members.len() == 1 || members.iter().all(|m| m.ends_with("A3M.BIN") || m.ends_with("A3M1.BIN")) || (members.len() == 2 && members.iter().any(|m| m.contains("dantob")));
            assert!(allowed, "{} shared by {members:?}", c.short());
        }
    }
    let (Some(a3m), Some(a3m1)) = (load("eecanalyzer/GUFB/A3M.BIN"), load("eecanalyzer/GUFB/A3M1.BIN")) else { return };
    assert!((0x2000u32..0xA000).all(|a| a3m.peek8(a as u16) == a3m1.peek8(a as u16)));
}

/// Randomising every byte of the ROM in which the members of a strategy differ (their
/// calibrations) never changes the strategy id: the walk does not read calibration bytes as code.
/// The ROM is the checksummed range (GUFB 0x2000-0x9FFF): what lies above it in a 56 KB file is
/// not calibration, and is handled by the fill test instead (see the research note).
#[test]
fn calibration_bytes_do_not_move_the_strategy_id() {
    for group in [GUFB, CBAZA, ANY1, GSALI, AHACA] {
        let buses: Vec<Bus> = group.iter().filter_map(|r| load(r)).collect();
        if buses.len() < 2 {
            continue;
        }
        // The reference member: the first present one whose checksum range is found.
        let Some((first, ident)) = buses.iter().map(|b| (b, identity::identify(b))).find(|(_, i)| i.checksum_end.is_some()) else { continue };
        let want = ident.strategy;
        let top = ident.checksum_end.unwrap() as u32;
        let varies: Vec<u16> = (first.rom_start as u32..=top).map(|a| a as u16).filter(|&a| buses.iter().any(|b| b.peek8(a) != first.peek8(a))).collect();
        let mut seed: u64 = 0x5eed;
        // 60 seeds: the CBAZA and GSALI failures that led to the `skip`, `reti` and
        // three-instruction rules only showed up after the first 15 or so seeds.
        for _ in 0..60 {
            let mut b = first.clone();
            for &a in &varies {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                b.mem[a as usize] = (seed >> 33) as u8;
            }
            assert_eq!(identity::identify(&b).strategy, want, "{}: {} varying bytes randomised", group[0], varies.len());
        }
    }
}

const LISTED_CODE: &[&str] = &[
    "skip", "clrw", "cplw", "negw", "decw", "sexw", "incw", "shrw", "shlw", "asrw", "shrdw", "shldw", "asrdw", "norm",
    "clrb", "cplb", "negb", "decb", "sexb", "incb", "shrb", "shlb", "asrb", "sjmp", "scall", "jnb", "jb", "an3w",
    "ad3w", "sb3w", "ml3w", "an3b", "ad3b", "sb3b", "ml3b", "an2w", "ad2w", "sb2w", "ml2w", "an2b", "ad2b", "sb2b",
    "ml2b", "orw", "xrw", "cmpw", "divw", "orb", "xorb", "cmpb", "divb", "ldw", "adcw", "sbbw", "ldzbw", "ldb",
    "adcb", "sbbb", "ldsbw", "stw", "stb", "push", "pop", "jnst", "jleu", "jgt", "jnc", "jnvt", "jnv", "jge", "jne",
    "jst", "jgtu", "jle", "jc", "jvt", "jv", "jlt", "je", "djnz", "jump", "call", "ret", "reti", "pushp", "popp",
    "clc", "stc", "di", "ei", "clrvt", "nop", "sml2w", "sml3w", "sml2b", "sml3b", "sdivw", "sdivb",
];

/// Against SAD's A9L listing: the walk reaches almost all of SAD's code, none of what SAD calls
/// data (vectors, words, tables, `#args`), and skips the same inline arguments after calls.
#[test]
fn walk_matches_the_a9l_listing() {
    let Some(rom) = common::a9l_image() else { return };
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let map = identity::code_map(&bus);
    let listing = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/A9L_lst.txt")).unwrap();
    let (mut code, mut code_hit, mut data_hit, mut odd_starts) = (0usize, 0usize, 0usize, 0usize);
    let mut sad_args: BTreeMap<u16, u8> = BTreeMap::new();
    let mut last_call: Option<u16> = None;
    let mut sad_starts = BTreeSet::new();
    for line in listing.lines() {
        let Some((a, rest)) = line.split_once(": ") else { continue };
        if a.len() != 4 || !a.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let mut p = rest.split_whitespace();
        let (Some(bytes), Some(mn)) = (p.next(), p.next()) else { continue };
        let a = u16::from_str_radix(a, 16).unwrap();
        let n = bytes.split(',').count() as u16;
        if LISTED_CODE.contains(&mn) {
            sad_starts.insert(a);
            code += n as usize;
            code_hit += (0..n).filter(|&i| map.is_code(a + i)).count();
            last_call = matches!(mn, "call" | "scall").then_some(a);
        } else {
            if mn != "??" {
                data_hit += (0..n).filter(|&i| map.is_code(a + i)).count();
            }
            if mn == "#args" {
                if let Some(c) = last_call {
                    sad_args.insert(c, n as u8);
                }
            }
            last_call = None;
        }
    }
    for a in map.starts() {
        odd_starts += (!sad_starts.contains(&a)) as usize;
    }
    let ours: BTreeMap<u16, u8> = map.arg_sites.iter().copied().collect();
    let agree = sad_args.iter().filter(|(a, n)| ours.get(a) == Some(n)).count();
    let wrong: Vec<_> = sad_args.iter().filter(|(a, n)| ours.get(a).is_some_and(|m| m != *n)).collect();
    eprintln!("A9L listing: {code_hit} of {code} code bytes reached ({:.1} %), {data_hit} data bytes reached, {odd_starts} starts SAD does not list; #args {agree} of {} agree", 100.0 * code_hit as f64 / code as f64, sad_args.len());
    assert!(code_hit * 100 >= code * 98, "recall");
    assert_eq!(data_hit, 0, "no byte SAD calls data is walked as code");
    assert!(odd_starts <= 1, "only 0x6f48 (SAD shows ??; it is `push 6f48`'s target)");
    assert!(agree >= 184 && wrong.is_empty(), "#args: {wrong:?}");
}

fn executed(bus: &Bus, seconds: u64) -> BTreeSet<u16> {
    let mut cpu = Cpu::new(bus.clone());
    let mut seen = BTreeSet::new();
    let end = seconds * eec_emu::periph::STATES_PER_SECOND;
    while cpu.states < end {
        Static.update(&mut cpu);
        seen.insert(cpu.pc);
        cpu.step();
    }
    seen.into_iter().filter(|&a| a >= bus.rom_start).collect()
}

/// What the strategy executes in a short run with no inputs, the static walk reached. (The run
/// only measures the walk; it never feeds the identity.)
#[test]
fn walk_covers_what_runs() {
    for rel in ["openeec-A9L/A9L.bin", "eecanalyzer/CBAZA/T4M0.BIN", "mercury64/KID2/LHBL0.bin", "eecanalyzer/GHAJ0/ANTI.bin", "eecanalyzer/AHACB/HOG0.bin"] {
        let Some(bus) = load(rel) else { continue };
        let map: CodeMap = identity::code_map(&bus);
        let run = executed(&bus, 2);
        let missed: Vec<u16> = run.iter().copied().filter(|&a| !map.is_start(a)).collect();
        eprintln!("{rel}: {} executed, {} not walked", run.len(), missed.len());
        assert!(missed.len() * 50 <= run.len(), "{rel}: {} of {} missed, e.g. {:04x?}", missed.len(), run.len(), &missed[..missed.len().min(8)]);
    }
}

/// Odd images: P3M is 8065 code (illegal on the 8061), aa.bin is an 8 KB early strategy. Both
/// get an identity without a panic.
#[test]
fn odd_images_are_handled() {
    if let Some(p3m) = id("mercury64/KID2/P3M.bin") {
        assert!(p3m.stats.illegal_stops > 0 || p3m.stats.rejected > 0, "{:?}", p3m.stats);
    }
    if let Some(aa) = id("openeec-AA/aa.bin") {
        assert!(aa.instructions > 1000, "{aa:?}");
    }
}

/// The A9L definition applies exactly to the images of its verified strategy (GUFB) and to no
/// other catalog image. If the GUFB id changed, the walk or the emulator changed: rerun
/// `cargo run --release --example identity_groups` and update `tables::GUFB`.
#[test]
fn the_a9l_definition_applies_exactly_to_the_verified_set() {
    if let Some(a9l) = id("openeec-A9L/A9L.bin") {
        assert_eq!(a9l.strategy, tables::GUFB, "GUFB strategy id changed to {}: regenerate tables::GUFB (see its doc)", a9l.strategy);
    }
    let def = tables::a9l();
    let mut applied = BTreeSet::new();
    for (path, _) in catalog() {
        let Some(bus) = load(&path) else { continue };
        if tables::definition_for(&bus).is_some() {
            applied.insert(path.clone());
        }
        assert_eq!(def.matches(&bus), applied.contains(&path));
    }
    if applied.is_empty() {
        return;
    }
    // Only the GUFB images that are present (a partial corpus applies to fewer).
    let want: BTreeSet<String> = GUFB.iter().filter(|r| load(r).is_some()).map(|s| s.to_string()).collect();
    assert_eq!(applied, want);
}

fn run(cpu: &mut Cpu, model: &mut dyn InputModel, cursor: &mut TableCursor, secs: f64) {
    let end = cpu.states + (secs * 5e6) as u64;
    while cpu.states < end {
        model.update(cpu);
        cursor.observe(cpu);
        cpu.step();
    }
}

/// Lookups on a held engine at 2000 RPM (the run of `tables_a9l::live_cursor_follows_the_module`).
fn lookups(rel: &str) -> Option<TableCursor> {
    let bus = load(rel)?;
    let mut cpu = Cpu::new(bus);
    let mut cursor = TableCursor::for_image(&cpu.bus);
    let mut e = EngineSim::a9l();
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.ctl.mode = EngineMode::Crank;
    run(&mut cpu, &mut e, &mut cursor, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    run(&mut cpu, &mut e, &mut cursor, 8.0);
    Some(cursor)
}

/// Why the verified set is GUFB alone. Under the same run as A9L:
/// - A9M (GUFB) looks up every table A9L does, at the same addresses with the same columns.
/// - GUF1 (A9P) and GUFA (A9S) look up as many tables, but at other addresses (A9L's 9574 is
///   955c in GUF1 and 9560 in GUFA); only GUFA's 9160 coincides.
/// - A9L2 (a patched GUFB) skips table 9614 and curves A9L searches, and searches curves A9L
///   does not (9f3e-9fe2, d660-d756), so its lookups are not A9L's.
#[test]
fn a9l_tables_are_where_the_definition_says_only_in_gufb() {
    let Some(base) = lookups("openeec-A9L/A9L.bin") else { return };
    let def = tables::a9l();
    let seen = |c: &TableCursor| -> BTreeSet<(u16, u8)> { c.tables().iter().map(|(a, h)| (*a, h.ncols)).collect() };
    let defined_seen = |c: &TableCursor| -> BTreeSet<u16> { def.tables.iter().filter(|t| tables::confirmed(t, c) == Some(true)).map(|t| t.addr).collect() };
    let base_defined = defined_seen(&base);
    assert!(base_defined.len() >= 12, "A9L confirms {base_defined:x?}");
    if let Some(a9m) = lookups("eecanalyzer/GUFB/A9M.BIN") {
        assert_eq!(seen(&a9m), seen(&base), "A9M looks up A9L's tables");
    }
    for rel in ["eecanalyzer/GUF1/A9P.BIN", "eecanalyzer/GUFA/A9S.BIN"] {
        let Some(c) = lookups(rel) else { continue };
        let own = seen(&c);
        let shared: Vec<_> = def.tables.iter().filter(|t| c.get(t.addr).is_some()).map(|t| t.addr).collect();
        eprintln!("{rel}: {} tables {:x?}; at A9L definition addresses {shared:x?}", own.len(), own);
        assert!(own.len() >= 12, "{rel} looks up its own tables");
        assert!(shared.iter().all(|&a| a == 0x9160), "{rel} at A9L addresses: {shared:x?}");
    }
    if let Some(a9l2) = lookups("mercury64/A9L2/A9L2_220405.bin") {
        let missing: Vec<u16> = base_defined.difference(&defined_seen(&a9l2)).copied().collect();
        let base_fns: BTreeSet<u16> = base.functions().iter().map(|(a, _)| *a).collect();
        let extra: Vec<u16> = a9l2.functions().iter().map(|(a, _)| *a).filter(|a| !base_fns.contains(a)).collect();
        eprintln!("A9L2: A9L tables not looked up {missing:x?}; {} curves A9L does not search", extra.len());
        assert!(!missing.is_empty() || !extra.is_empty(), "A9L2 behaves like A9L: consider verifying it");
    }
}
