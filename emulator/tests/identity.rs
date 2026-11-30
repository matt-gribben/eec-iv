//! Strategy identity (`src/identity.rs`) over the public EEC-IV images: images of one strategy
//! share a strategy id whatever their calibration or file layout, different strategies do not,
//! calibration bytes never move the strategy id unless they move the walk, the program's
//! structure (vectors, inline arguments) does, and the A9L definition applies to exactly the
//! strategy it is verified on. Results and the full grouping: research `09-calibrations/strategy-identity.md`
//! (`cargo run --release --example identity_groups` prints it).
//!
//! The public corpus is in the repository, so these tests fail (they do not skip) when an image
//! is missing or does not load.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::decode::Kind;
use eec_emu::engine::EngineMode;
use eec_emu::harness::{InputModel, Static};
use eec_emu::identity::{self, CalibrationId, CodeMap, CodeSignature, Identity, StrategyId, StrategyKey, Verdict, IDENTITY_SCHEME};
use eec_emu::tables::{self, DefinitionMatch, TableCursor, Width};
use eec_emu::Bus;
use std::collections::{BTreeMap, BTreeSet};

const GUFB: &[&str] = &[
    "GUFB/roms/A3M.BIN",
    "GUFB/roms/A3M1.BIN",
    "GUFB/roms/A3M2.BIN",
    "GUFB/roms/A9M.BIN",
    "GUFB/roms/D3D.BIN",
    "GUFB/roms/S0Z.BIN",
    "GUFB/roms/X3Z.BIN",
    "GUFB/roms/A9L.bin",
    "GUFB/roms/kvitek-a9l.BIN",
    "GUFB/roms/dantob-a9l.BIN",
];
const CBAZA: &[&str] = &[
    "CBAZA/roms/FCL0.BIN",
    "CBAZA/roms/J4J1.BIN",
    "CBAZA/roms/L4C1.BIN",
    "CBAZA/roms/S4M1.BIN",
    "CBAZA/roms/T4M0.BIN",
    "CBAZA/roms/U4P0.BIN",
    "CBAZA/roms/W4H0.BIN",
    "CBAZA/roms/ZA0.BIN",
    "CBAZA/roms/T4M02.bin",
];
const ANY1: &[&str] = &[
    "58665f2f/roms/ANY1.bin",
    "58665f2f/roms/GUM0.bin",
    "58665f2f/roms/HAG0.bin",
    "58665f2f/roms/KIP0.bin",
    "58665f2f/roms/LAG0.bin",
    "58665f2f/roms/M3Y.bin",
    "58665f2f/roms/NAP2.bin",
    "58665f2f/roms/RAT1.bin",
];
const GUF1: &[&str] = &["d444a58c/roms/A9P.BIN", "d444a58c/roms/A9T.BIN", "d444a58c/roms/C3W.BIN", "d444a58c/roms/C3W1.BIN"];
const GUFA: &[&str] = &["GUFA/roms/A9S.BIN", "GUFA/roms/8LD.BIN"];
const GSALI: &[&str] = &["GSALI/roms/M2Y.BIN", "GSALI/roms/X1A2.BIN", "GSALI/roms/X2P.bin", "GSALI/roms/Z1Z2.bin"];
/// AHACA without AKC0, which carries a one-instruction patch.
const AHACA: &[&str] = &["AHACA-2ae6734f/roms/BIO0.bin", "AHACA-2ae6734f/roms/MOB1.BIN"];
/// LA3 in 32 KB files (the 56 KB LA3_MAF and LA3_SD carry different code).
const LA3: &[&str] = &["T23B/roms/openeec-la3-la3.bin", "T23B/roms/LA3.BIN", "T23B/roms/8UA.BIN", "T23B/roms/LB3.BIN"];

/// The expected grouping of all 117 catalog images, written by hand from the research note's
/// table (whose groups agree with the catalog's folders and checksum addresses, section 3). It
/// names no ids, so regenerating the golden file cannot hide a change in the grouping.
const PARTITION: &[&[&str]] = &[
    &["c50e18b9/roms/0DDB.56k.bin"],
    GUFB,
    &["ab468791/roms/7DAC.56k.bin", "ab468791/roms/7DBC.56k.bin"],
    &["e03e313f/roms/0DBF.56k.bin"],
    &["e4b612dc/roms/1DCD.56k.bin", "e4b612dc/roms/1DKD.56k.bin", "e4b612dc/roms/3DBC.56k.bin"],
    &["775a72c4/roms/3DAC.56k.bin"],
    &["AHACA-89c72f58/roms/AKC0.BIN"],
    AHACA,
    &["c5684ca9/roms/HOG0.bin", "c5684ca9/roms/VEX1.bin", "c5684ca9/roms/WAY1.BIN"],
    ANY1,
    &["C1A1/roms/C1A1.bin", "C1A1/roms/D1L1.bin"],
    &["CBAZ0-0435285a/roms/HUG2.BIN"],
    &["CBAZ0-a8fe93d3/roms/P5X0.bin"],
    CBAZA,
    &["CZAJL/roms/DZA1.bin"],
    &["CZAW0-e708e5b1/roms/T4J1.BIN"],
    &["CZAW0-8c36ca25/roms/W4D2.bin"],
    &["3f861e08/roms/DC.BIN", "3f861e08/roms/DE.bin", "3f861e08/roms/eecanalyzer-lux0-de.BIN"],
    &["d94354c3/roms/U2L1.BIN"],
    &["GHAJ0/roms/ANTI.bin"],
    &["GSALC/roms/E1X.bin", "GSALC/roms/W1M.BIN"],
    &["GSALI/roms/M2Y.BIN", "GSALI/roms/X1A2.BIN", "GSALI/roms/X2P.bin", "GSALI/roms/Z1Z2.bin", "GSALI/roms/GSALI_M2Y.BIN", "GSALI/roms/GSALI_X2P.bin", "GSALI/roms/GSALI_Z1Z2.bin"],
    GUF1,
    GUFA,
    &["GURE/roms/C0S.BIN", "GURE/roms/L0E1.BIN"],
    &["2604f6ff/roms/LA.BIN"],
    LA3,
    &["76248ade/roms/LA3_MAF.BIN"],
    &["9fd45e71/roms/LB2.BIN"],
    &["9b7813e5/roms/C3P1.BIN"],
    &["cac645bb/roms/C3P2.bin", "cac645bb/roms/C3P3.bin", "cac645bb/roms/ICY1.bin"],
    &["LHBL1/roms/P2Y0.bin"],
    &["d9f7c296/roms/ALT0.bin", "d9f7c296/roms/LHBL0.bin"],
    &["ee58d488/roms/DA1.BIN", "ee58d488/roms/DB1.BIN", "ee58d488/roms/mercury64-da1.bin"],
    &["T23A-410aa15c/roms/PC1.BIN", "T23A-410aa15c/roms/PE.BIN", "T23A-410aa15c/roms/PF2.BIN", "T23A-410aa15c/roms/PF3.BIN", "T23A-410aa15c/roms/PK.BIN", "T23A-410aa15c/roms/PK1.BIN"],
    &["48fad049/roms/PE_MAF.BIN"],
    &["0fc4cf1a/roms/PE MAF.BIN"],
    &["50a1cbf8/roms/VET1.BIN"],
    &["528b2196/roms/VP1.bin"],
    &["e449c592/roms/A9L2_220405.bin"],
    &["b6cca376/roms/BERTHA.bin"],
    &["7d3a056c/roms/300M.bin", "7d3a056c/roms/E290.bin"],
    &["46736244/roms/A1C.bin"],
    &["BAN1/roms/BAN1.bin", "BAN1/roms/KID2.bin"],
    &["6c2c1f41/roms/JOY0.bin"],
    &["961446d3/roms/L2L.bin"],
    &["P3MA/roms/P3M.bin"],
    &["75ea4256/roms/SUB2.bin"],
    &["179893db/roms/LA3_SD.bin"],
    &["a32e7c74/roms/aa.bin"],
    &["ec0c42cf/roms/M0M2.bin"],
    &["ecd7f4b6/roms/8SD.bin"],
    &["b35a6967/roms/X1L.bin"],
    // Added 2026-11-25 (Sierra/Scorpio 2.0 DOHC): two programs, with different reset paths.
    &["da984b60/roms/8BAB.bin"],
    &["fa2e505b/roms/8BAC.bin"],
    // Added 2026-11-30 (Scorpio/Granada Cosworth 2.9 24V BOA): two revisions of one program,
    // with different keys and reset paths.
    &["GTAS4/roms/1GAA.bin"],
    &["7af4e252/roms/BABY.bin"],
];

/// The image file (path relative to `research/09-calibrations/`); fails the test if it is missing.
fn image(rel: &str) -> Vec<u8> {
    common::rom(rel).unwrap_or_else(|| panic!("public corpus image {rel} is missing"))
}

fn bus_of(rom: &[u8]) -> Bus {
    let mut bus = Bus::new();
    bus.load_rom(rom).unwrap_or_else(|e| panic!("image does not load: {e}"));
    bus
}

fn load(rel: &str) -> Bus {
    bus_of(&image(rel))
}

fn id(rel: &str) -> Identity {
    identity::identify(&load(rel))
}

fn id_of(rom: &[u8]) -> Identity {
    identity::identify(&bus_of(rom))
}

/// File offset of address `a` in an image of `len` bytes (as `Bus::load_rom` maps it).
fn offset(len: usize, a: u16) -> usize {
    if len == 0x10000 { a as usize } else { a as usize - 0x2000 }
}

/// Runs `f` over `items` on every core and returns the results in order.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = items.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = items.chunks(chunk).map(|part| s.spawn(|| part.iter().map(&f).collect::<Vec<R>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Every EEC-IV image in the catalog: (path relative to `research/09-calibrations/`, validation column).
fn catalog() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("roms/public/catalog.tsv is in the repository");
    let rows: Vec<(String, String)> = text
        .lines()
        .skip(1)
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|f| f.len() >= 5 && f[0] == "eec-iv")
        .map(|f| (f[1].to_string(), f[4].to_string()))
        .collect();
    assert_eq!(rows.len(), 117, "the catalog lists 117 EEC-IV images");
    rows
}

/// The identity of every catalog image, by path (walked once, shared by the tests).
fn all_ids() -> &'static BTreeMap<String, Identity> {
    static ALL: std::sync::OnceLock<BTreeMap<String, Identity>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let paths: Vec<String> = catalog().into_iter().map(|(p, _)| p).collect();
        let ids = par_map(&paths, |p| id(p));
        paths.into_iter().zip(ids).collect()
    })
}

fn ids(group: &[&str]) -> Vec<(String, StrategyId)> {
    group.iter().map(|r| (r.to_string(), id(r).strategy)).collect()
}

// ------------------------------------------------------------------------- grouping

/// Every catalog image against `tests/data/identity-golden.tsv` (scheme, strategy id,
/// calibration id, verdict, fingerprint), exactly. Regenerate it with `cargo run --release --example
/// identity_groups -- --golden` only after a deliberate change, and bump `IDENTITY_SCHEME`.
#[test]
fn every_catalog_image_matches_the_golden_file() {
    let golden = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/identity-golden.tsv")).unwrap();
    let mut want: BTreeMap<String, (u32, StrategyId, CalibrationId, String, String)> = BTreeMap::new();
    for line in golden.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 6, "{line}");
        let path = f[0].to_string();
        want.insert(path, (f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap(), f[4].to_string(), f[5].to_string()));
    }
    let got = all_ids();
    assert_eq!(want.keys().collect::<Vec<_>>(), got.keys().collect::<Vec<_>>(), "golden file and catalog list the same images");
    let mut wrong = Vec::new();
    for (path, i) in got {
        let w = &want[path];
        let have = (i.scheme, i.strategy, i.calibration, i.verdict.to_string(), i.fingerprint.to_string());
        if &have != w {
            wrong.push(format!("{path}: have {have:?}, golden {w:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} images differ from the golden file:\n{}", wrong.len(), wrong.join("\n"));
}

/// The ignition research labels strategy groups with ids of the current scheme: the first
/// column of every TSV under `research/05-hardware-io/edis-research/` is the golden key
/// (`v3-<16 hex digits>`) of the image in its second column (the 2026-11-19 path under
/// `roms/public/eec-iv/`, mapped to today's by `roms/MOVED.tsv`), and every `v3-` id in the two
/// notes with the ignition tables is the first 8 digits of a golden key of the current scheme,
/// 53 different ones in each (one per group).
#[test]
fn the_ignition_research_carries_current_strategy_keys() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let golden = std::fs::read_to_string(format!("{root}/emulator/tests/data/identity-golden.tsv")).unwrap();
    let mut key: BTreeMap<String, String> = BTreeMap::new();
    for line in golden.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        assert!(f[1].parse().is_ok_and(identity::is_current_scheme), "{line}");
        key.insert(f[0].to_string(), format!("v{}-{}", f[1], f[2]));
    }
    let aliases: std::collections::HashMap<String, String> = common::library().ledgers.iter().flat_map(|l| l.aliases.iter().filter(|a| a.starts_with("v3-")).map(|a| (a.clone(), l.key.to_string()))).collect();
    let moved = common::moved();
    let dir = format!("{root}/research/05-hardware-io/edis-research");
    let mut tsvs = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("tsv") {
            continue;
        }
        tsvs += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        let mut rows = 0;
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let now = moved.get(&format!("public/eec-iv/{}", f[1])).unwrap_or_else(|| panic!("{}: {} is not in MOVED.tsv", path.display(), f[1]));
            let want = key.get(now).unwrap_or_else(|| panic!("{}: {} is not in the golden file", path.display(), f[1]));
            // A run record of an earlier key the strategy's ledger keeps as an alias (P3M's
            // 8061-walk key, EEC-V V3b/V3c) still names the strategy.
            let current = aliases.get(f[0]).map_or(f[0], String::as_str);
            assert_eq!(current, want, "{}: {}", path.display(), f[1]);
            rows += 1;
        }
        assert_eq!(rows, 113, "{}", path.display());
    }
    assert_eq!(tsvs, 6);
    // Current keys, and earlier keys a ledger keeps as aliases (the run records stay as run).
    let shorts: BTreeSet<String> = key.values().chain(aliases.keys()).map(|k| k[..11].to_string()).collect();
    // The scan report is the 2026-11-19 snapshot; ignition-by-strategy.md later moved 91DA/93DA from
    // its UNKNOWN list into the TFI table (one more row).
    for (note, want_rows) in [
        ("research/05-hardware-io/edis-research/2026-11-19-corpus-ignition-scan.md", 36),
        ("research/09-calibrations/ignition-by-strategy.md", 37),
    ] {
        let text = std::fs::read_to_string(format!("{root}/{note}")).unwrap();
        let mut seen = BTreeSet::new();
        // Every word of the form v<digits>-<hex>, whatever its scheme.
        let b = text.as_bytes();
        for (i, _) in text.match_indices('v') {
            let word_start = i == 0 || !b[i - 1].is_ascii_alphanumeric();
            let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if !word_start || digits == 0 || b.get(i + 1 + digits) != Some(&b'-') {
                continue;
            }
            let hex = b[i + 2 + digits..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            let id = &text[i..i + 2 + digits + hex];
            if hex >= 8 {
                assert!(shorts.contains(&id[..id.len().min(11)]) && id.len() == 11, "{note}: {id} is not a current key");
                seen.insert(id.to_string());
            }
        }
        // And every row of a table headed "Strategy id" starts with one.
        let mut in_table = false;
        let mut rows = 0;
        for line in text.lines() {
            if !line.starts_with('|') {
                in_table = false;
            } else if line.starts_with("| Strategy id") {
                in_table = true;
            } else if in_table && !line.starts_with("|---") {
                assert!(line.starts_with(&format!("| v{IDENTITY_SCHEME}-")), "{note}: {line}");
                rows += 1;
            }
        }
        assert_eq!(rows, want_rows, "{note}");
        assert_eq!(seen.len(), 53, "{note}");
    }
}

/// The images group into exactly [`PARTITION`]: one id per group, a different id per group.
#[test]
fn the_catalog_groups_into_the_expected_strategies() {
    let got = all_ids();
    let listed: Vec<&str> = PARTITION.iter().flat_map(|g| g.iter().copied()).collect();
    assert_eq!(listed.len(), 117);
    let listed_set: BTreeSet<&str> = listed.iter().copied().collect();
    let catalog_set: BTreeSet<&str> = got.keys().map(|s| s.as_str()).collect();
    assert_eq!(listed_set, catalog_set, "PARTITION lists every catalog image once");
    let mut seen: BTreeMap<StrategyId, usize> = BTreeMap::new();
    for (g, group) in PARTITION.iter().enumerate() {
        let s = got[group[0]].strategy;
        for m in group.iter() {
            assert_eq!(got[*m].strategy, s, "{m} and {} are one strategy", group[0]);
        }
        if let Some(other) = seen.insert(s, g) {
            panic!("{} and {} share {}", group[0], PARTITION[other][0], s.short());
        }
    }
    assert_eq!(seen.len(), 57);
    // The closest pairs, named: one program for two clock frequencies (HUG2/P5X0, T4J1/W4D2),
    // a one-instruction patch (AKC0), a patched GUFB (A9L2).
    for (a, b) in [("CBAZ0-0435285a/roms/HUG2.BIN", "CBAZ0-a8fe93d3/roms/P5X0.bin"), ("CZAW0-e708e5b1/roms/T4J1.BIN", "CZAW0-8c36ca25/roms/W4D2.bin"), ("AHACA-89c72f58/roms/AKC0.BIN", "AHACA-2ae6734f/roms/BIO0.bin"), ("e449c592/roms/A9L2_220405.bin", "GUFB/roms/A9L.bin")] {
        assert_ne!(got[a].strategy, got[b].strategy, "{a} vs {b}");
    }
}

#[test]
fn images_of_one_strategy_share_an_id() {
    for (name, group) in [("GUFB", GUFB), ("CBAZA", CBAZA), ("ANY1", ANY1), ("GUF1", GUF1), ("GUFA", GUFA), ("LA3", LA3)] {
        let v = ids(group);
        let distinct: BTreeSet<_> = v.iter().map(|(_, s)| *s).collect();
        assert_eq!(distinct.len(), 1, "{name}: {v:?}");
    }
}

#[test]
fn different_strategies_get_different_ids() {
    let reps = ["GUFB/roms/A9L.bin", "d444a58c/roms/A9P.BIN", "GUFA/roms/A9S.BIN", "CBAZA/roms/T4M0.BIN", "T23B/roms/openeec-la3-la3.bin", "b35a6967/roms/X1L.bin", "58665f2f/roms/ANY1.bin", "GSALI/roms/M2Y.BIN", "GHAJ0/roms/ANTI.bin", "ecd7f4b6/roms/8SD.bin", "3f861e08/roms/DC.BIN"];
    let v = ids(&reps);
    let distinct: BTreeSet<_> = v.iter().map(|(_, s)| *s).collect();
    assert_eq!(distinct.len(), v.len(), "{v:?}");
}

/// The catalog's checksum routine address (`@addr` in the validation column) is evidence about
/// the code that does not come from the walk: one strategy id never has two of them.
#[test]
fn one_id_never_spans_two_checksum_routines() {
    let got = all_ids();
    let mut seen: BTreeMap<StrategyId, BTreeSet<String>> = BTreeMap::new();
    for (path, validation) in catalog() {
        let Some(at) = validation.split('@').nth(1) else { continue };
        seen.entry(got[&path].strategy).or_default().insert(at.to_string());
    }
    for (s, at) in &seen {
        assert_eq!(at.len(), 1, "{} spans {at:?}", s.short());
    }
}

/// The walk-free fingerprint agrees within every strategy (so it can re-find a strategy's images
/// after a scheme change), and every verdict is `ok` (P3M's too: 8065 code is walked by banks
/// since EEC-V V3b).
#[test]
fn fingerprints_agree_within_a_strategy_and_verdicts_are_ok() {
    let got = all_ids();
    let mut by: BTreeMap<StrategyId, Vec<(&String, &Identity)>> = BTreeMap::new();
    for (p, i) in got {
        by.entry(i.strategy).or_default().push((p, i));
    }
    for members in by.values() {
        for (p, i) in members {
            assert!(i.fingerprint.compatible(&members[0].1.fingerprint), "{p} vs {}: {} / {}", members[0].0, i.fingerprint, members[0].1.fingerprint);
        }
    }
    // The reset path separates most strategies on its own: 40 different paths for 57 ids.
    let paths: BTreeSet<u64> = got.values().map(|i| i.fingerprint.reset_path).collect();
    assert_eq!(paths.len(), 40, "distinct reset paths");
    let unknown: Vec<&str> = got.iter().filter(|(_, i)| !i.verdict.is_ok()).map(|(p, _)| p.as_str()).collect();
    assert!(unknown.is_empty(), "{unknown:?}");
    // Every 8061 image is under the 8061's scheme; the one 8065 image of this catalogue (P3M)
    // under the 8065's.
    let wrong: Vec<&str> = got.iter().filter(|(p, i)| i.scheme != if p.contains("P3M") { identity::IDENTITY_SCHEME_8065 } else { IDENTITY_SCHEME }).map(|(p, _)| p.as_str()).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The fingerprint's checksum table against the catalog, which found its checksums with a
/// different tool: where the catalog says `cksum-OK lo-hi@addr` the fingerprint names the table
/// at `addr` and the range ends at `hi + 1`; where it says `cksum-not-found` there is none.
#[test]
fn fingerprint_checksum_tables_agree_with_the_catalog() {
    let got = all_ids();
    let (mut ok, mut not_found) = (0, 0);
    for (path, validation) in catalog() {
        let i = &got[&path];
        if let Some(rest) = validation.split("cksum-OK ").nth(1) {
            let (range, at) = rest.split_once('@').unwrap();
            let at = u16::from_str_radix(at.trim(), 16).unwrap();
            let hi = u16::from_str_radix(range.split('-').nth(1).unwrap(), 16).unwrap();
            assert_eq!(i.fingerprint.checksum_table, Some(at), "{path}");
            assert_eq!(i.checksum_end, Some(hi + 1), "{path}");
            ok += 1;
        } else if validation.contains("cksum-not-found") {
            assert_eq!(i.fingerprint.checksum_table, None, "{path}");
            not_found += 1;
        }
    }
    assert!(ok > 50 && not_found > 20, "{ok} checksummed, {not_found} not found");
}

// ------------------------------------------------------------------------- layouts and calibration

/// The 32 KB A9L, its 56 KB copy from dantob (junk from 0xA000 up) and the same bytes laid out
/// as 56 KB padded with FF or as 64 KB have one strategy id and one calibration id; so do the
/// 32 KB and 56 KB copies of DE.
#[test]
fn layouts_of_one_image_agree() {
    let rom = image("GUFB/roms/A9L.bin");
    let base = id_of(&rom);
    let mut padded = rom.clone();
    padded.resize(0xE000, 0xFF);
    let mut full = vec![0u8; 0x2000];
    full.extend_from_slice(&padded);
    full.resize(0x10000, 0xFF);
    for (name, image) in [("56 KB, FF", padded), ("64 KB", full)] {
        let i = id_of(&image);
        assert_eq!((i.strategy, i.calibration), (base.strategy, base.calibration), "{name}");
    }
    let dantob = id("GUFB/roms/dantob-a9l.BIN");
    assert_eq!((dantob.strategy, dantob.calibration), (base.strategy, base.calibration), "dantob 56 KB with junk above 0xA000");
    // A second real pair: the DC strategy's DE in a 32 KB file and in a 56 KB file (LUX0).
    let (de32, de56) = (id("3f861e08/roms/DE.bin"), id("3f861e08/roms/eecanalyzer-lux0-de.BIN"));
    assert_eq!((de56.strategy, de56.calibration), (de32.strategy, de32.calibration), "DC/DE.bin and LUX0/DE.BIN");
    assert_eq!(base.checksum_end, Some(0x9FFF));
    // Program bytes (24,197 of code plus vectors, 517 argument bytes and table cells) and data.
    assert!(base.code_bytes > 24_000 && base.data_bytes > 7_500 && base.data_above == 0, "{base:?}");
}

/// Catch codes of one strategy carry different calibrations. (A3M and A3M1 are byte-identical
/// from 0x2000 to 0x9FFF, so they share a calibration id; that is right.)
#[test]
fn catch_codes_of_one_strategy_have_different_calibration_ids() {
    for group in [GUFB, CBAZA, ANY1] {
        let mut cal: BTreeMap<_, Vec<&str>> = BTreeMap::new();
        for rel in group {
            cal.entry(id(rel).calibration).or_default().push(rel);
        }
        for (c, members) in &cal {
            let allowed = members.len() == 1 || members.iter().all(|m| m.ends_with("A3M.BIN") || m.ends_with("A3M1.BIN")) || (members.len() == 2 && members.iter().any(|m| m.contains("dantob")));
            assert!(allowed, "{} shared by {members:?}", c.short());
        }
    }
    let (a3m, a3m1) = (load("GUFB/roms/A3M.BIN"), load("GUFB/roms/A3M1.BIN"));
    assert!((0x2000u32..0xA000).all(|a| a3m.peek8(a as u16) == a3m1.peek8(a as u16)));
}

/// A9L2 keeps code (0xA000-0xD55B) and curves it searches (0xD660-0xD756) above its checksum
/// range (which ends at 0x9FFF). The curves are calibration: changing them changes the
/// calibration id and not the strategy id.
#[test]
fn data_above_the_checksum_range_is_calibration() {
    let rom = image("e449c592/roms/A9L2_220405.bin");
    let base = id_of(&rom);
    assert_eq!(base.checksum_end, Some(0x9FFF));
    assert!(base.data_above > 200, "{base:?}");
    let map = identity::code_map(&bus_of(&rom));
    assert!(map.is_code(0xA000) && map.is_code(0xD55B), "A9L2 code above the checksum range");
    let addrs: Vec<u16> = (0xD660u16..=0xD756).step_by(3).collect();
    let results = par_map(&addrs, |&a| {
        let mut r = rom.clone();
        r[offset(rom.len(), a)] ^= 0x5A;
        (a, id_of(&r))
    });
    for (a, i) in results {
        assert_eq!(i.strategy, base.strategy, "{a:04x}");
        assert_ne!(i.calibration, base.calibration, "{a:04x} is calibration");
    }
}

/// Fills for the catch-code randomisation: 120, or `IDENTITY_FILLS` (for longer runs by hand:
/// `IDENTITY_FILLS=200 cargo test --release --test identity calibration_bytes`). Fills 0-119
/// are the same whatever the count.
fn fills() -> usize {
    std::env::var("IDENTITY_FILLS").ok().and_then(|s| s.parse().ok()).unwrap_or(120)
}

/// Randomising every ROM byte in which the members of a strategy differ (their calibrations)
/// never changes the strategy id. The range is the checksummed one (GUFB 0x2000-0x9FFF).
#[test]
fn calibration_bytes_do_not_move_the_strategy_id() {
    for group in [GUFB, CBAZA, ANY1, GSALI, AHACA] {
        let buses: Vec<Bus> = group.iter().map(|r| load(r)).collect();
        // The reference member: the first whose checksum range is found.
        let (first, ident) = buses.iter().map(|b| (b, identity::identify(b))).find(|(_, i)| i.checksum_end.is_some()).expect("a member with a checksum");
        let want = ident.strategy;
        let top = ident.checksum_end.unwrap() as u32;
        let varies: Vec<u16> = (first.rom_start as u32..=top).map(|a| a as u16).filter(|&a| buses.iter().any(|b| b.peek8(a) != first.peek8(a))).collect();
        let lcg = |seed: &mut u64| {
            *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (*seed >> 33) as u8
        };
        // Fills 0-59: one LCG stream from 0x5eed, filled in turn (the original test; the CBAZA
        // and GSALI failures that led to the `skip`, `reti` and three-instruction rules only
        // showed up after the first 15 or so fills). Fills 60 on: a separate stream per fill
        // (this found the CBAZA FCL0 table entry at 0xfd71 that the `near` rule now rejects).
        let n = fills();
        let mut fills: Vec<Vec<u8>> = Vec::new();
        let mut seed: u64 = 0x5eed;
        for _ in 0..n.min(60) {
            fills.push(varies.iter().map(|_| lcg(&mut seed)).collect());
        }
        for s in 0..n.saturating_sub(60) as u64 {
            let mut seed = 0x5eed_u64 ^ s.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            fills.push(varies.iter().map(|_| lcg(&mut seed)).collect());
        }
        let numbered: Vec<(usize, &Vec<u8>)> = fills.iter().enumerate().collect();
        let moved: Vec<usize> = par_map(&numbered, |&(n, fill)| {
            let mut b = first.clone();
            for (&a, &v) in varies.iter().zip(fill.iter()) {
                b.mem[a as usize] = v;
            }
            (identity::identify(&b).strategy != want).then_some(n)
        })
        .into_iter()
        .flatten()
        .collect();
        assert!(moved.is_empty(), "{}: {} varying bytes randomised; fills {moved:?} moved the id", group[0], varies.len());
    }
}

/// The address ranges of every table and function of a definition, on `bus`.
fn defined_ranges(def: &tables::Definition, bus: &Bus) -> Vec<(String, u16, u16)> {
    let mut v: Vec<(String, u16, u16)> = def.tables.iter().map(|t| (t.name.clone(), t.addr, t.addr + (t.nrows() * t.ncols()) as u16 - 1)).collect();
    for f in &def.functions {
        let step = if f.width == Width::Byte { 2 } else { 4 };
        let n = tables::read_function(bus, f.addr, f.width, f.x_signed, f.y_signed).len() as u16;
        v.push((f.name.clone(), f.addr, f.addr + n * step - 1));
    }
    v
}

/// Finding: one calibration byte used to move the GUFB id (0x91D7 set to 0xE7, a cell of the
/// accel enrichment table at 0x91CB, decoded as `jump 2a52` and a scan read it as a table
/// entry). Now: every byte of every table and curve of the built-in A9L definition, set to
/// 0x00, 0xFF, 0x80, 0x7F and its value XOR 0x5A, leaves the strategy id alone; and each edit
/// that changes the byte changes the calibration id.
#[test]
fn a9l_definition_bytes_do_not_move_the_strategy_id() {
    let rom = image("GUFB/roms/A9L.bin");
    let bus = bus_of(&rom);
    let base = identity::identify(&bus);
    // The definition itself, not looked up by the key, so this test does not depend on the pin.
    let def = common::a9l_definition();
    let ranges = defined_ranges(&def, &bus);
    assert_eq!(ranges.len(), 123, "24 tables and 99 curves");
    let mut edits: Vec<(u16, u8)> = vec![(0x91D7, 0xE7)];
    for (_, lo, hi) in &ranges {
        for a in *lo..=*hi {
            let v = bus.peek8(a);
            for n in [0x00, 0xFF, 0x80, 0x7F, v ^ 0x5A] {
                if n != v {
                    edits.push((a, n));
                }
            }
        }
    }
    let bytes: usize = ranges.iter().map(|r| (r.2 - r.1) as usize + 1).sum();
    eprintln!("A9L definition: {} tables and curves, {bytes} bytes, {} edits", ranges.len(), edits.len());
    assert!(edits.len() > 5000, "{} edits", edits.len());
    let bad: Vec<String> = par_map(&edits, |&(a, n)| {
        let mut r = rom.clone();
        r[offset(rom.len(), a)] = n;
        let i = id_of(&r);
        if i.strategy != base.strategy {
            Some(format!("{a:04x}={n:02x}: strategy {}", i.strategy))
        } else if i.calibration == base.calibration {
            Some(format!("{a:04x}={n:02x}: calibration id unchanged"))
        } else {
            None
        }
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(bad.is_empty(), "{} of {} edits: {:?}", bad.len(), edits.len(), &bad[..bad.len().min(10)]);
}

/// Seeds for the whole-region randomisation: 120, or `IDENTITY_SEEDS` (for longer runs by hand:
/// `IDENTITY_SEEDS=200 cargo test --release --test identity whole_region`).
fn seeds() -> u64 {
    std::env::var("IDENTITY_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(120)
}

/// Whether two walked images reach the same program: the same instruction starts with the same
/// bytes, the same interrupt vectors and the same inline arguments (sites, lengths and bytes).
/// The strategy id hashes exactly these.
fn same_program(a: &Bus, am: &CodeMap, b: &Bus, bm: &CodeMap) -> bool {
    let bytes = |bus: &Bus, at: u16, n: u16| (0..n).map(|i| bus.peek8(at.wrapping_add(i))).collect::<Vec<u8>>();
    let len = |bus: &Bus, at: u16| eec_emu::decode(at, |x| bus.peek8(x)).len as u16;
    am.starts().eq(bm.starts())
        && am.starts().all(|s| bytes(a, s, len(a, s)) == bytes(b, s, len(b, s)))
        && bytes(a, 0x2010, 16) == bytes(b, 0x2010, 16)
        && am.arg_sites == bm.arg_sites
        && am.arg_sites.iter().all(|&(s, n)| bytes(a, s + len(a, s), n as u16) == bytes(b, s + len(b, s), n as u16))
}

/// What a whole-region randomisation did: bytes randomised, the seeds that moved the strategy
/// id, and of those the seeds whose reached program was the same (none may be: the id must only
/// move when the walk does).
struct RegionRun {
    bytes: usize,
    moved: Vec<u64>,
    hash_only: Vec<u64>,
}

/// Randomises every data byte from `lo` (default: 8 bytes after the last reached instruction) to
/// the checksum end, for each of `seeds`, and reports the seeds that moved the strategy id. Data
/// is what is neither program nor a pointer cell (`CodeMap::is_pointer`: a table cell whose
/// value is the address of reached code; the walk's scans depend on those, see its doc).
fn randomise_region(rel: &str, lo: Option<u16>, seeds: std::ops::Range<u64>) -> RegionRun {
    let rom = image(rel);
    let bus = bus_of(&rom);
    let map = identity::code_map(&bus);
    let base = identity::identify_with(&bus, &map);
    let last = map.starts().last().unwrap();
    let lo = lo.unwrap_or(last + 8);
    let top = base.checksum_end.expect("checksum range");
    let region: Vec<u16> = (lo..=top).filter(|&a| !map.is_program(a) && !map.is_pointer(a)).collect();
    let seeds: Vec<u64> = seeds.collect();
    let results = par_map(&seeds, |&s| {
        let mut r = rom.clone();
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64 ^ s.wrapping_mul(0x1000_0000_01b3);
        for &a in &region {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            r[offset(rom.len(), a)] = (seed >> 33) as u8;
        }
        let b = bus_of(&r);
        let m = identity::code_map(&b);
        (identity::identify_with(&b, &m).strategy != base.strategy).then(|| (s, same_program(&bus, &map, &b, &m)))
    });
    let moved: Vec<(u64, bool)> = results.into_iter().flatten().collect();
    RegionRun { bytes: region.len(), moved: moved.iter().map(|m| m.0).collect(), hash_only: moved.iter().filter(|m| m.1).map(|m| m.0).collect() }
}

/// Whole calibration regions randomised: A9L from its first defined table or curve (0x8C18; 0x8DB0
/// before the traced A9L definition)
/// and from 8 bytes after its last reached instruction (0x8628, so from 0x8630), and GUF1 A9P,
/// CBAZA T4M0 and the 56 KB ANY1 from 8 bytes after their last reached instruction, each to the
/// checksum end. FACT (2026-11-19): 0 of 200 seeds moved any of them. With the walk before
/// these fixes, and the region taken from the last reached instruction, A9L moved on 5, A9P on
/// 2, T4M0 on 87 and ANY1 on 7 of 200.
#[test]
fn whole_region_randomisation_does_not_move_the_strategy_id() {
    let a9l = image("GUFB/roms/A9L.bin");
    let def = common::a9l_definition();
    let first = defined_ranges(&def, &bus_of(&a9l)).iter().map(|r| r.1).min().unwrap();
    assert_eq!(first, 0x8C18);
    assert_eq!(identity::code_map(&bus_of(&a9l)).starts().last(), Some(0x8628));
    for (rel, lo) in [("GUFB/roms/A9L.bin", Some(first)), ("GUFB/roms/A9L.bin", None), ("d444a58c/roms/A9P.BIN", None), ("CBAZA/roms/T4M0.BIN", None), ("58665f2f/roms/ANY1.bin", None)] {
        let RegionRun { bytes: n, moved, .. } = randomise_region(rel, lo, 0..seeds());
        assert!(n > 4000, "{rel}: {n} bytes");
        assert!(moved.is_empty(), "{rel}: {n} bytes randomised, seeds {moved:?} of {} moved the strategy id", seeds());
    }
}

/// DC, VP1 and DA1 end their code with a table of records (DC 0x89b0, VP1 0x74a6, DA1 0x89f0)
/// that mix code pointers with data words and run on into the randomised region. A random word a
/// scan reads there can point at real code or a few bytes before a routine, and the walk then
/// reaches code nothing else reaches, or starts an instruction inside a routine and loses it.
/// That is a limitation of the walk, not fixed. The strategy id hashes only the reached program
/// (no table cells since scheme 3), so every seed that moves it must have moved the walk: the
/// test fails on any seed whose reached program is unchanged. Under scheme 1 all three moved on
/// every seed, and under scheme 2 some seeds moved only the hash (DC 6, DA1 12, VP1 3 of
/// 0-119, measured by a reviewer). FACT (2026-11-19, scheme 3, seeds 0-119): DC moved on 22,
/// DA1 on 24 and VP1 on 25 (the scheme 2 counts less those hash-only seeds), each with a
/// different reached program. The pins are these counts and catch any growth.
#[test]
fn whole_region_randomisation_of_record_tables_is_pinned() {
    for (rel, pin) in [("3f861e08/roms/DC.BIN", PIN_DC), ("ee58d488/roms/mercury64-da1.bin", PIN_DA1), ("528b2196/roms/VP1.bin", PIN_VP1)] {
        let RegionRun { bytes: n, moved, hash_only } = randomise_region(rel, None, 0..seeds());
        assert!(n > 5000, "{rel}: {n} bytes");
        eprintln!("{rel}: {n} bytes randomised, {} of {} seeds moved: {moved:?}", moved.len(), seeds());
        assert!(hash_only.is_empty(), "{rel}: seeds {hash_only:?} moved the strategy id with the reached program unchanged");
        let first: Vec<u64> = moved.iter().copied().filter(|&s| s < 120).collect();
        assert!(first.len() <= pin, "{rel}: {} of seeds 0-119 moved the strategy id (pinned {pin}): {first:?}", first.len());
    }
}

/// The finding behind scheme 2: in DC, the data word at 0x89f0 (0x0600) set to 0x2000, the
/// reset address, was read by the scan of the table at 0x89b0 as a cell pointing at reached code
/// and hashed by scheme 1. It is a pointer cell, not program, so the strategy id stays and the
/// calibration id moves. Every word in DC's and VP1's record tables that is not program, set to
/// 0x2000, moves the strategy id exactly when it moves the reached program, and only a pointer
/// cell can do that (DC 0x89e0 is the only cell holding its entry: without it the walk loses
/// that routine).
#[test]
fn a_data_word_equal_to_a_code_address_is_not_a_table_cell() {
    let rom = image("3f861e08/roms/DC.BIN");
    let bus = bus_of(&rom);
    let map = identity::code_map(&bus);
    let base = identity::identify_with(&bus, &map);
    assert_eq!(bus.peek16(0x89f0), 0x0600);
    let mut r = rom.clone();
    r[offset(rom.len(), 0x89f1)] = 0x20;
    let (b2, m2) = { let b = bus_of(&r); let m = identity::code_map(&b); (b, m) };
    let edited = identity::identify_with(&b2, &m2);
    assert_eq!(edited.instructions, base.instructions);
    assert!(m2.is_pointer(0x89f0) && !m2.is_program(0x89f0), "read by the scan, not program");
    assert_eq!(edited.strategy, base.strategy, "0x89f0 := 0x2000");
    assert_ne!(edited.calibration, base.calibration);
    for (rel, lo, hi) in [("3f861e08/roms/DC.BIN", 0x89b0u16, 0x8ab0u16), ("528b2196/roms/VP1.bin", 0x74a6, 0x75a6)] {
        let rom = image(rel);
        let bus = bus_of(&rom);
        let map = identity::code_map(&bus);
        let base = identity::identify_with(&bus, &map).strategy;
        let words: Vec<u16> = (lo..hi).step_by(2).filter(|&a| !map.is_program(a) && !map.is_program(a + 1) && bus.peek16(a) != 0x2000).collect();
        assert!(words.len() > 50, "{rel}: {} words", words.len());
        let results = par_map(&words, |&a| {
            let mut r = rom.clone();
            r[offset(rom.len(), a)] = 0x00;
            r[offset(rom.len(), a) + 1] = 0x20;
            let b = bus_of(&r);
            let m = identity::code_map(&b);
            (same_program(&bus, &map, &b, &m), identity::identify_with(&b, &m).strategy != base)
        });
        let wrong: Vec<u16> = words.iter().zip(&results).filter(|(_, r)| r.0 == r.1).map(|(&a, _)| a).collect();
        assert!(wrong.is_empty(), "{rel}: words set to 0x2000 where the id disagrees with the program: {wrong:04x?}");
        let walk: Vec<u16> = words.iter().zip(&results).filter(|(_, r)| !r.0).map(|(&a, _)| a).collect();
        assert!(walk.iter().all(|&a| map.is_pointer(a)), "{rel}: words that moved the walk: {walk:04x?}");
        eprintln!("{rel}: {} words, the walk moved for {walk:04x?}", words.len());
    }
}

/// Edits that change only data the scans read (a data word in a record table, or a word read
/// past the end of a table, now equal to the entry of a real table cell) leave the reached
/// program exactly as it was ([`same_program`]). The strategy id must then stay; the calibration
/// id moves. FACT (2026-11-19): under scheme 2, which hashed the first cell any scan read with a
/// not-yet-reached entry, each of these moved the strategy id (the data word took the real
/// cell's place in the hash), and the A9L one made the session report the image as only related
/// to GUFB.
#[test]
fn a_data_word_equal_to_a_table_entry_does_not_move_the_strategy_id() {
    let cases: &[(&str, u16, &[u8])] = &[
        // DC: byte 0x89b7 5e -> 86 makes the word at 0x89b6 0x860b (inside the record table at 0x89b0).
        ("3f861e08/roms/DC.BIN", 0x89b7, &[0x86]),
        ("3f861e08/roms/DE.bin", 0x89b7, &[0x86]),
        // DC: the word at 0x89e8 (fe01) := 0x813c, the entry of the real cell at 0x7908.
        ("3f861e08/roms/DC.BIN", 0x89e8, &[0x3c, 0x81]),
        // A9L: the word at 0x2284 (2358) := 0x2c61, the entry of the real cell at 0x22a4.
        ("GUFB/roms/A9L.bin", 0x2284, &[0x61, 0x2c]),
    ];
    for &(rel, at, bytes) in cases {
        let rom = image(rel);
        let bus = bus_of(&rom);
        let map = identity::code_map(&bus);
        let base = identity::identify_with(&bus, &map);
        let mut r = rom.clone();
        let o = offset(rom.len(), at);
        r[o..o + bytes.len()].copy_from_slice(bytes);
        let b2 = bus_of(&r);
        let m2 = identity::code_map(&b2);
        let edited = identity::identify_with(&b2, &m2);
        assert!(same_program(&bus, &map, &b2, &m2), "{rel} {at:04x}: the reached program is unchanged");
        assert_eq!(edited.strategy, base.strategy, "{rel} {at:04x} := {bytes:02x?}");
        assert_ne!(edited.calibration, base.calibration, "{rel} {at:04x}: the edit is calibration");
    }
}

/// The same over many edits: every data word the scans can read in DC's, VP1's and A9L's
/// tables (not program, not a pointer cell) set in turn to four of the image's table entries
/// (values of its pointer cells, a different four for each word). The strategy id moves exactly
/// when the reached program does. FACT (2026-11-19): a reviewer set A9L's 79 such cells to each
/// of 333 code addresses under scheme 2, and 5,286 of 26,307 edits moved the id with the program
/// unchanged.
#[test]
fn data_words_set_to_table_entries_move_the_strategy_id_only_with_the_program() {
    for (rel, ranges) in [
        ("3f861e08/roms/DC.BIN", &[(0x89b0u16, 0x8ab0u16)][..]),
        ("528b2196/roms/VP1.bin", &[(0x74a6, 0x75a6)][..]),
        ("GUFB/roms/A9L.bin", &[(0x2284, 0x2344), (0x716c, 0x71e6)][..]),
    ] {
        let rom = image(rel);
        let bus = bus_of(&rom);
        let map = identity::code_map(&bus);
        let base = identity::identify_with(&bus, &map);
        let entries: Vec<u16> = map.table_cells.iter().map(|c| c.1).collect::<BTreeSet<u16>>().into_iter().collect();
        let words: Vec<u16> = ranges.iter().flat_map(|&(lo, hi)| (lo..hi).step_by(2)).filter(|&a| [a, a + 1].iter().all(|&b| !map.is_program(b) && !map.is_pointer(b))).collect();
        assert!(words.len() >= 40 && entries.len() >= 40, "{rel}: {} words, {} entries", words.len(), entries.len());
        let edits: Vec<(u16, u16)> = words.iter().enumerate().flat_map(|(i, &a)| (0..4).map(move |k| (a, i * 4 + k))).map(|(a, j)| (a, entries[(j * 37) % entries.len()])).collect();
        let results = par_map(&edits, |&(a, v)| {
            let mut r = rom.clone();
            r[offset(rom.len(), a)..offset(rom.len(), a) + 2].copy_from_slice(&v.to_le_bytes());
            let b = bus_of(&r);
            let m = identity::code_map(&b);
            (same_program(&bus, &map, &b, &m), identity::identify_with(&b, &m).strategy != base.strategy)
        });
        let same = results.iter().filter(|r| r.0).count();
        let wrong: Vec<_> = edits.iter().zip(&results).filter(|(_, r)| r.0 == r.1).map(|(e, r)| (format!("{:04x}:={:04x}", e.0, e.1), r.0)).collect();
        eprintln!("{rel}: {} edits, {same} kept the program", edits.len());
        assert!(same * 2 > edits.len(), "{rel}: only {same} of {} edits kept the program", edits.len());
        assert!(wrong.is_empty(), "{rel}: {} edits where the id disagrees with the program (edit, program unchanged): {:?}", wrong.len(), &wrong[..wrong.len().min(10)]);
    }
}

/// The whole-region randomisation over every catalog image with a checksum range, each from 8
/// bytes after its last reached instruction to the checksum end. Slow (`IDENTITY_SEEDS` per
/// image, default 120, at least 30; about 10 minutes), so run by hand: `cargo test --release
/// --test identity -- --ignored catalog_region`. It prints one line per image and fails if a
/// seed moved the id of an image with the reached program unchanged, or if more of seeds 0-29 or
/// 0-119 moved an image than its pin in [`REGION_MOVES`] (0 for every image not listed).
/// FACT (2026-11-19, scheme 3, seeds 0-119): 67 of the 80 images never moved; every seed that
/// moved one changed its reached program. DC, DC/DE and LUX0/DE moved on 22 (3 of seeds 0-29),
/// LUX0/DB1 and KID2/DA1 on 24 (4), VP1 on 25 (6): their record tables run into the region (see
/// `whole_region_randomisation_of_record_tables_is_pinned`). The seven GSALI images moved on
/// seed 115 alone: the walk reached 834 more instructions from 0x2ba3 (in M2Y), code in the
/// code area that a random word read by a table scan led to.
#[test]
#[ignore]
fn catalog_region_randomisation_does_not_move_the_strategy_id() {
    let checksummed: Vec<&String> = all_ids().iter().filter(|(_, i)| i.checksum_end.is_some()).map(|(p, _)| p).collect();
    assert_eq!(checksummed.len(), 80);
    let n = seeds().max(30);
    eprintln!("{} checksummed images, {n} seeds each", checksummed.len());
    let mut bad = Vec::new();
    for rel in checksummed {
        let RegionRun { bytes, moved, hash_only } = randomise_region(rel, None, 0..n);
        eprintln!("{rel}: {bytes} bytes, {} of {n} seeds moved{}", moved.len(), if moved.is_empty() { String::new() } else { format!(" {moved:?}") });
        if !hash_only.is_empty() {
            bad.push(format!("{rel}: seeds {hash_only:?} moved the id with the program unchanged"));
        }
        let (pin30, pin120) = REGION_MOVES.iter().find(|p| p.0 == rel.as_str()).map_or((0, 0), |p| (p.1, p.2));
        for (below, pin) in [(30, pin30), (120, pin120)] {
            let k = moved.iter().filter(|&&s| s < below).count();
            if k > pin {
                bad.push(format!("{rel}: {k} of seeds 0-{} moved the id (pinned {pin}): {moved:?}", below - 1));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The images whose strategy id the whole-region randomisation moved, and on how many of seeds
/// 0-29 and 0-119 (`catalog_region_randomisation_does_not_move_the_strategy_id`, FACT
/// 2026-11-19).
const REGION_MOVES: &[(&str, usize, usize)] = &[
    ("3f861e08/roms/DC.BIN", 3, 22),
    ("3f861e08/roms/DE.bin", 3, 22),
    ("3f861e08/roms/eecanalyzer-lux0-de.BIN", 3, 22),
    ("ee58d488/roms/DB1.BIN", 4, 24),
    ("ee58d488/roms/mercury64-da1.bin", 4, 24),
    ("528b2196/roms/VP1.bin", 6, 25),
    ("GSALI/roms/M2Y.BIN", 0, 1),
    ("GSALI/roms/X1A2.BIN", 0, 1),
    ("GSALI/roms/X2P.bin", 0, 1),
    ("GSALI/roms/Z1Z2.bin", 0, 1),
    ("GSALI/roms/GSALI_M2Y.BIN", 0, 1),
    ("GSALI/roms/GSALI_X2P.bin", 0, 1),
    ("GSALI/roms/GSALI_Z1Z2.bin", 0, 1),
];

/// Seeds of 0-119 that moved DC's, DA1's and VP1's strategy id
/// (`whole_region_randomisation_of_record_tables_is_pinned`; more seeds are only reported).
const PIN_DC: usize = 22;
const PIN_DA1: usize = 24;
const PIN_VP1: usize = 25;

// ------------------------------------------------------------------------- what the id covers

/// The strategy id covers the program, not only its instructions: swapping two interrupt
/// vectors or changing an inline call argument each change it. Jump-table cells are not part
/// of it (scheme 3): which cell the walk reaches an entry through depends on scan order, and a
/// data word can equal an entry, so they are hashed with the calibration. Swapping two cells
/// (the same code reached either way) moves the calibration id and not the strategy id. That is
/// a limitation: such an image would still match the A9L definition. It is wider than a swap
/// (`a_table_cell_redirected_to_another_reached_routine_keeps_the_strategy_id`).
#[test]
fn vectors_and_arguments_are_part_of_the_strategy_and_table_cells_of_the_calibration() {
    let rom = image("GUFB/roms/A9L.bin");
    let bus = bus_of(&rom);
    let map = identity::code_map(&bus);
    let base = identity::identify_with(&bus, &map);
    let edit = |f: &dyn Fn(&mut Vec<u8>)| {
        let mut r = rom.clone();
        f(&mut r);
        let b = bus_of(&r);
        let m = identity::code_map(&b);
        (identity::identify_with(&b, &m), m)
    };
    // Vectors 0 and 1 (0x2010, 0x2012): both point at reached code either way.
    let (v, m) = edit(&|r| {
        let o = offset(r.len(), 0x2010);
        r.swap(o, o + 2);
        r.swap(o + 1, o + 3);
    });
    assert_eq!(m.instructions(), map.instructions());
    assert_ne!(v.strategy, base.strategy, "swapped vectors");
    // `call 7e3b` at 0x723c reads the word after it (SAD: GetWord(Vipt1), argument 9166).
    assert!(map.arg_sites.contains(&(0x723c, 2)));
    let (a, _) = edit(&|r| {
        let o = offset(r.len(), 0x723f);
        r[o] = 0x68;
    });
    assert_ne!(a.strategy, base.strategy, "argument 9166 -> 9168");
    // The background task list at 0x218a: Check_ConsoleD (84b1) and check_KAM (235d) swapped.
    assert!(map.table_cells.contains(&(0x218a, 0x84b1)) && map.table_cells.contains(&(0x218c, 0x235d)));
    assert!(map.is_pointer(0x218a) && !map.is_program(0x218a));
    let (t, m) = edit(&|r| {
        let o = offset(r.len(), 0x218a);
        r.swap(o, o + 2);
        r.swap(o + 1, o + 3);
    });
    assert_eq!(m.instructions(), map.instructions());
    assert_eq!(t.strategy, base.strategy, "swapped table cells");
    assert_ne!(t.calibration, base.calibration, "swapped table cells");
}

/// A limitation of scheme 3, pinned so that it stays visible: one table cell pointed at another
/// routine the walk reaches keeps the strategy id even when the edit drops a routine from a
/// dispatch list. In A9L's background task list, 0x218a := 0x235d replaces Check_ConsoleD
/// (0x84b1) with a second check_KAM; 0x84b1 is still reached another way, so the reached program
/// is unchanged and the image is still GUFB and still verified as A9L. The contrast:
/// 0x218c := 0x84b1 leaves 0x235d unreached, and the strategy id moves.
#[test]
fn a_table_cell_redirected_to_another_reached_routine_keeps_the_strategy_id() {
    let rom = image("GUFB/roms/A9L.bin");
    let bus = bus_of(&rom);
    let map = identity::code_map(&bus);
    let base = identity::identify_with(&bus, &map);
    assert_eq!(base.key(), common::gufb_key());
    assert!(map.table_cells.contains(&(0x218a, 0x84b1)) && map.table_cells.contains(&(0x218c, 0x235d)));
    let set = |cell: u16, value: u16| {
        let mut r = rom.clone();
        let o = offset(r.len(), cell);
        r[o..o + 2].copy_from_slice(&value.to_le_bytes());
        let b = bus_of(&r);
        let m = identity::code_map(&b);
        let i = identity::identify_with(&b, &m);
        let verified = tables::match_definition(common::gufb_only(), &b, &m, &i).verified().is_some();
        (i, m, verified)
    };
    let (i, m, verified) = set(0x218a, 0x235d);
    assert_eq!(m.instructions(), map.instructions());
    assert!(m.is_start(0x84b1), "Check_ConsoleD is still reached");
    assert_eq!(i.strategy, base.strategy, "0x218a := 0x235d");
    assert_eq!(i.key(), common::gufb_key(), "0x218a := 0x235d");
    assert_ne!(i.calibration, base.calibration, "0x218a := 0x235d");
    assert!(verified, "0x218a := 0x235d still matches the A9L definition");
    let (i, m, verified) = set(0x218c, 0x84b1);
    assert!(!m.is_start(0x235d), "check_KAM is no longer reached");
    assert!(m.instructions() < map.instructions());
    assert_ne!(i.strategy, base.strategy, "0x218c := 0x84b1");
    assert_ne!(i.key(), common::gufb_key(), "0x218c := 0x84b1");
    assert!(!verified, "0x218c := 0x84b1");
}

/// How wide that limitation is in A9L: each of the 169 table cells the scans read, set in turn
/// to the entries of the next three cells (by address, wrapping) that hold a different entry.
/// 297 of the 507 edits, in 99 cells, keep the GUFB key; every one of those reaches the same
/// instructions and still matches the A9L definition, and no edit moves the key without moving
/// the reached instructions. About 25 s in a release build, so not run by default:
/// `cargo test --release --test identity -- --ignored table_cell_edits`.
#[test]
#[ignore]
fn table_cell_edits_in_a9l_keep_the_strategy_id_only_with_the_program() {
    let rom = image("GUFB/roms/A9L.bin");
    let bus = bus_of(&rom);
    let map = identity::code_map(&bus);
    let base = identity::identify_with(&bus, &map);
    let starts: Vec<u16> = map.starts().collect();
    let cells = &map.table_cells;
    assert_eq!(cells.len(), 169);
    let mut edits = Vec::new();
    for (i, &(cell, entry)) in cells.iter().enumerate() {
        let others = (1..cells.len()).map(|k| cells[(i + k) % cells.len()].1).filter(|&e| e != entry);
        edits.extend(others.take(3).map(|e| (cell, e)));
    }
    assert_eq!(edits.len(), 507);
    // (cell, key kept, same instruction starts, A9L definition verified)
    let results = par_map(&edits, |&(cell, entry)| {
        let mut r = rom.clone();
        let o = offset(r.len(), cell);
        r[o..o + 2].copy_from_slice(&entry.to_le_bytes());
        let b = bus_of(&r);
        let m = identity::code_map(&b);
        let i = identity::identify_with(&b, &m);
        let verified = tables::match_definition(common::gufb_only(), &b, &m, &i).verified().is_some();
        (cell, i.key() == base.key(), m.starts().eq(starts.iter().copied()), verified)
    });
    let kept: Vec<_> = results.iter().filter(|r| r.1).collect();
    let kept_cells: BTreeSet<u16> = kept.iter().map(|r| r.0).collect();
    assert_eq!((kept.len(), kept_cells.len()), (297, 99));
    assert!(kept.iter().all(|r| r.2 && r.3), "a kept key with other instructions, or not verified");
    assert!(results.iter().all(|r| r.1 == r.2), "the key and the reached instructions disagree");
}

/// `StrategyKey` carries the scheme: `v3-<16 hex digits>`. A key of another scheme with the
/// same digits parses with that scheme and is a different key.
#[test]
fn strategy_keys_print_and_parse_with_their_scheme() {
    let a9l = id("GUFB/roms/A9L.bin");
    let key = a9l.key();
    assert_eq!(key, common::gufb_key());
    let text = key.to_string();
    assert_eq!(text, format!("v{IDENTITY_SCHEME}-{}", a9l.strategy));
    assert_eq!(text.parse::<StrategyKey>(), Ok(key));
    assert_eq!(a9l.strategy.to_string().len(), 16);
    for other in [IDENTITY_SCHEME + 1, IDENTITY_SCHEME - 1, 17] {
        let k: StrategyKey = format!("v{other}-{}", a9l.strategy).parse().unwrap();
        assert_eq!((k.scheme, k.id), (other, a9l.strategy));
        assert_ne!(k, common::gufb_key(), "v{other}");
        assert!(!common::a9l_definition().applies_to(k), "v{other}");
    }
    for bad in ["", "d6064734a9d2ec1f", "v-d6064734a9d2ec1f", "vx-d6064734a9d2ec1f", "v1-d6064734", "v1-zz064734a9d2ec1f"] {
        assert!(bad.parse::<StrategyKey>().is_err(), "{bad:?}");
    }
}

// ------------------------------------------------------------------------- verdict

/// Images that are not programs get `Verdict::Unknown`: junk, and blank or patterned ROMs. Real
/// 8061 images, including the 8 KB aa.bin, are `Ok`; so is P3M, whose 8065 code is walked by
/// banks (EEC-V V3b, `identity65`). Each input is pinned to the branch of the verdict that
/// decides it, with the walk statistic behind it.
#[test]
fn non_programs_get_an_unknown_verdict() {
    let p3m = id("P3MA/roms/P3M.bin");
    assert_eq!(p3m.verdict, Verdict::Ok, "{:?}", p3m.stats);
    assert!(p3m.instructions > 2000, "{}", p3m.instructions);
    let a9l = id("GUFB/roms/A9L.bin");
    assert_eq!(a9l.stats.illegal_stops, 0);
    assert_eq!(a9l.verdict, Verdict::Ok);
    let aa = id("a32e7c74/roms/aa.bin");
    assert!(aa.instructions > 1000 && aa.verdict.is_ok(), "{aa:?}");
    let mut junk = Vec::new();
    for (len, seed) in [(0x8000usize, 1u64), (0x8000, 2), (0xE000, 3), (0x10000, 4)] {
        let mut s = seed;
        junk.push((format!("random {len:#x} #{seed}"), (0..len).map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 33) as u8
        }).collect::<Vec<u8>>()));
    }
    junk.push(("zeros".into(), vec![0; 0x8000]));
    junk.push(("FF".into(), vec![0xFF; 0x8000]));
    junk.push(("pattern".into(), [0xD0u8, 0xD6].repeat(0x4000)));
    // A real reset stub and vectors in front of random bytes.
    let mut stub = junk[0].1.clone();
    stub[..0x20].copy_from_slice(&image("GUFB/roms/A9L.bin")[..0x20]);
    junk.push(("A9L stub, random rest".into(), stub));
    for (name, rom) in &junk {
        let i = id_of(rom);
        assert!(matches!(i.verdict, Verdict::Unknown(_)), "{name}: {} ({} instructions)", i.verdict, i.instructions);
        // Random bytes stop at an opcode the 8061 lacks; blank and patterned ROMs are fill.
        let why = i.verdict.to_string();
        if name.starts_with("random") || name.starts_with("A9L stub") {
            assert!(i.stats.illegal_stops > 0 && why.ends_with("end at an opcode the 8061 does not have (8065 code, or not code)"), "{name}: {why} {:?}", i.stats);
        } else {
            assert_eq!(why, "unknown: the reset path runs into fill", "{name}");
            assert_eq!((i.stats.illegal_stops, i.stats.fill_stops), (0, 1), "{name}: {:?}", i.stats);
        }
    }
}

/// A 56 KB image (0x2000-0xFFFF) whose reset code is `ljmp` over the vectors to `to`, followed
/// by FF; the 13 bytes after the jump and the vectors are distinct, so the 32 bytes at 0x2000 do
/// not look like fill (the vectors point into FF, so they are rejected).
fn synthetic(to: u16) -> Vec<u8> {
    let mut rom = vec![0xFFu8; 0xE000];
    let rel = to.wrapping_sub(0x2003);
    rom[..3].copy_from_slice(&[0xE7, rel as u8, (rel >> 8) as u8]);
    for (k, b) in rom[3..0x20].iter_mut().enumerate() {
        *b = 0x40 + k as u8;
    }
    rom
}

/// `n` distinct `ldb Rxx,#k` instructions (3 bytes each) at `at` in a [`synthetic`] image.
fn loads(rom: &mut [u8], at: u16, n: usize) -> u16 {
    for k in 0..n {
        let o = (at - 0x2000) as usize + 3 * k;
        rom[o..o + 3].copy_from_slice(&[0xB1, 0x11 * (k as u8 + 1), 0x30 + 2 * k as u8]);
    }
    at + 3 * n as u16
}

/// The three verdict branches no real image takes, each on an input that reaches it and no
/// earlier one: a reset path that runs into FF fill, one that runs off the end of memory at
/// 0xFFFF, and a clean program of 12 instructions (the jump at 0x2000 and a loop of eleven;
/// fewer than 1,000). Two more inputs pin the fill branch's two halves and its order: the same
/// small loop with FF after the reset jump, so the reset address itself looks like fill though
/// no path stops in fill; and a reset path that both runs into fill and runs off the end, which
/// is reported as fill.
#[test]
fn each_unknown_verdict_branch_has_its_own_input() {
    // Into fill: ten loads at 0x2020, then FF (`nop`) until the fill test stops the path.
    let mut fill = synthetic(0x2020);
    loads(&mut fill, 0x2020, 10);
    // Off the end: ten loads at 0xffe0 (the highest target the fill test lets the walk follow)
    // run to 0xfffe, where an eleventh needs a byte past 0xffff.
    let mut off = synthetic(0xffe0);
    let end = loads(&mut off, 0xffe0, 10);
    assert_eq!(end, 0xfffe);
    off[(end - 0x2000) as usize] = 0xB1;
    off[(end - 0x2000) as usize + 1] = 0x77;
    // Too few instructions: ten loads at 0x2020 and `ljmp 2020`.
    let mut small = synthetic(0x2020);
    let at = loads(&mut small, 0x2020, 10);
    let rel = 0x2020u16.wrapping_sub(at + 3);
    small[(at - 0x2000) as usize..(at - 0x2000) as usize + 3].copy_from_slice(&[0xE7, rel as u8, (rel >> 8) as u8]);
    // Fill at the reset address: the small loop with FF in place of the distinct bytes after the
    // reset jump (the vectors read 0xffff, outside the ROM).
    let mut fill_at_reset = small.clone();
    fill_at_reset[3..0x20].fill(0xFF);
    // Both: ten loads at 0x2020, `jc 2043` (into FF), and on fall-through `ljmp ffe0` (the
    // off-the-end block).
    let mut both = synthetic(0x2020);
    both[0xffe0 - 0x2000..].copy_from_slice(&off[0xffe0 - 0x2000..]);
    let at = loads(&mut both, 0x2020, 10);
    let (j, l) = ((at - 0x2000) as usize, 0xffe0u16.wrapping_sub(at + 5));
    both[j..j + 5].copy_from_slice(&[0xDB, 0x03, 0xE7, l as u8, (l >> 8) as u8]);
    for (name, rom, want, stops) in [
        ("into fill", &fill, "unknown: the reset path runs into fill", (true, false)),
        ("off the end", &off, "unknown: the reset path runs off the end of memory", (false, true)),
        ("small loop", &small, "unknown: only 12 instructions reached", (false, false)),
        ("fill at the reset address", &fill_at_reset, "unknown: the reset path runs into fill", (false, false)),
        ("into fill and off the end", &both, "unknown: the reset path runs into fill", (true, true)),
    ] {
        let i = id_of(rom);
        eprintln!("{name}: {} {:?}", i.verdict, i.stats);
        assert_eq!(i.verdict.to_string(), want, "{name}: {:?}", i.stats);
        assert_eq!(i.stats.illegal_stops, 0, "{name}");
        assert_eq!((i.stats.fill_stops > 0, i.stats.off_end > 0), stops, "{name}: {:?}", i.stats);
    }
    assert_eq!(id_of(&fill_at_reset).instructions, 12);
}

// ------------------------------------------------------------------------- the walk itself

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
    let bus = load("GUFB/roms/A9L.bin");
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
    // The program bytes that are not instructions (vectors, inline arguments) are what SAD lists
    // as data of the program; a jump-table cell is a pointer, not program.
    assert!(map.is_program(0x2010) && map.is_program(0x723f) && !map.is_program(0x91d7));
    assert!(map.is_pointer(0x218a) && !map.is_program(0x218a) && !map.is_pointer(0x91d7));
}

/// The sandbox on two A9L call sites the listing explains: `Test_IO` (0x7a76) reads four bytes
/// and returns to its caller's caller; `Srolav1T` (0x365e, through `Get_par`) reads a two-byte
/// argument and returns past it.
#[test]
fn call_arguments_match_the_a9l_listing() {
    let bus = load("GUFB/roms/A9L.bin");
    assert!(matches!(eec_emu::decode(0x7378, |x| bus.peek8(x)).kind, Kind::Call { target: 0x7a76 }));
    assert_eq!(identity::call_arguments(&bus, 0x7378), Some((4, false)), "Test_IO(INT_Mask,4680)");
    assert!(matches!(eec_emu::decode(0x3a0f, |x| bus.peek8(x)).kind, Kind::Call { target: 0x365e }));
    assert_eq!(identity::call_arguments(&bus, 0x3a0f), Some((2, true)), "Srolav1T(97fe)");
    assert_eq!(identity::call_arguments(&bus, 0x2000), None, "not a call");
}

/// The sandbox never takes an interrupt: a callee that enables one, with it pending, and
/// returns two instructions later would otherwise enter it in the same step as its `ret`, and
/// the call would look as if it never came back.
#[test]
fn the_sandbox_takes_no_interrupts() {
    let mut rom = vec![0xFFu8; 0x8000];
    let at = |a: u16| a as usize - 0x2000;
    // Every vector points at a `reti` at 0x2200.
    for k in 0..8 {
        rom[at(0x2010 + 2 * k)..at(0x2012 + 2 * k)].copy_from_slice(&0x2200u16.to_le_bytes());
    }
    rom[at(0x2200)] = 0xF1;
    // 0x2100: call 2180.
    rom[at(0x2100)..at(0x2103)].copy_from_slice(&[0xEF, 0x7D, 0x00]);
    // 0x2180: ldb R08,#01 (mask bit 0); ldb R09,#01 (pending bit 0); ei; nop; ret.
    rom[at(0x2180)..at(0x2189)].copy_from_slice(&[0xB1, 0x01, 0x08, 0xB1, 0x01, 0x09, 0xFB, 0xFF, 0xF0]);
    let bus = bus_of(&rom);
    assert!(matches!(eec_emu::decode(0x2100, |x| bus.peek8(x)).kind, Kind::Call { target: 0x2180 }));
    assert_eq!(identity::call_arguments(&bus, 0x2100), Some((0, true)));
    // The same callee on the plain emulator does take the interrupt as it returns.
    let mut cpu = Cpu::new(bus);
    cpu.bus.write16(eec_emu::cpu::SP_ADDR, 0x1F00);
    cpu.pc = 0x2100;
    // call, ldb, ldb, ei, nop, ret
    for _ in 0..6 {
        cpu.step();
    }
    assert_eq!(cpu.pc, 0x2200, "the interrupt is entered in the step of the `ret`");
}

fn executed(bus: &Bus, seconds: u64) -> BTreeSet<u16> {
    let mut cpu = Cpu::new(bus.clone());
    let mut seen = BTreeSet::new();
    let end = seconds * eec_emu::periph::DEFAULT_STATES_PER_SECOND;
    while cpu.states < end {
        Static.update(&mut cpu);
        seen.insert(cpu.pc);
        cpu.step();
    }
    seen.into_iter().filter(|&a| a >= bus.rom_start).collect()
}

/// What the strategy executes in a short run with no inputs, the static walk reached, within a
/// pinned number of misses per image (FACT 2026-11-19, `identity_groups -- --dynamic`; the
/// worst of the corpus are 300M/E290, aa.bin and LHBL0/ALT0; 8SD was 46 before these fixes).
/// (The run only measures the walk; it never feeds the identity.)
#[test]
fn walk_covers_what_runs() {
    let pins: &[(&str, usize)] = &[
        ("GUFB/roms/A9L.bin", 0),
        ("CBAZA/roms/T4M0.BIN", 1),
        ("c5684ca9/roms/HOG0.bin", 1),
        ("GHAJ0/roms/ANTI.bin", 24),
        ("d9f7c296/roms/LHBL0.bin", 34),
        ("d9f7c296/roms/ALT0.bin", 34),
        ("76248ade/roms/LA3_MAF.BIN", 28),
        ("7d3a056c/roms/300M.bin", 58),
        ("7d3a056c/roms/E290.bin", 58),
        ("a32e7c74/roms/aa.bin", 49),
        ("ecd7f4b6/roms/8SD.bin", 30),
    ];
    let results = par_map(pins, |&(rel, max)| {
        let bus = load(rel);
        let map: CodeMap = identity::code_map(&bus);
        let run = executed(&bus, 2);
        let missed: Vec<u16> = run.iter().copied().filter(|&a| !map.is_start(a)).collect();
        (rel, max, run.len(), missed)
    });
    for (rel, max, n, missed) in results {
        eprintln!("{rel}: {n} executed, {} not walked", missed.len());
        assert!(missed.len() <= max, "{rel}: {} of {n} missed (pinned {max}), e.g. {:04x?}", missed.len(), &missed[..missed.len().min(8)]);
    }
}

/// How two images' code compares: HUG2 and P5X0 differ only in constants (one program for two
/// clock frequencies); A9L and A9M run identical code; AKC0 differs from BIO0 in one instruction
/// that is not a constant change (0xB464 `stb` became `ad3w`); A9L2 against A9L has 49 changed
/// instructions, 12 of them only in a constant, 134 it adds and 12 it does not reach.
#[test]
fn compare_reports_constant_only_changes() {
    let pair = |a: &str, b: &str| {
        let (ba, bb) = (load(a), load(b));
        let (ma, mb) = (identity::code_map(&ba), identity::code_map(&bb));
        identity::compare(&ba, &ma, &bb, &mb)
    };
    let d = pair("CBAZ0-0435285a/roms/HUG2.BIN", "CBAZ0-a8fe93d3/roms/P5X0.bin");
    assert_eq!((d.changed, d.changed_constant, d.only_a, d.only_b), (46, 46, 0, 0), "{d:?}");
    assert!(d.similarity() < 1.0 && d.similarity() > 0.99, "{d:?}");
    let d = pair("GUFB/roms/A9L.bin", "GUFB/roms/A9M.BIN");
    assert_eq!((d.changed, d.only_a, d.only_b), (0, 0, 0), "{d:?}");
    assert!(d.same > 8000 && d.similarity() == 1.0);
    let d = pair("AHACA-89c72f58/roms/AKC0.BIN", "AHACA-2ae6734f/roms/BIO0.bin");
    assert_eq!((d.changed, d.changed_constant, d.only_a, d.only_b), (1, 0, 0, 0), "{d:?}");
    let d = pair("e449c592/roms/A9L2_220405.bin", "GUFB/roms/A9L.bin");
    assert_eq!((d.changed, d.changed_constant, d.only_a, d.only_b), (49, 12, 134, 12), "{d:?}");
}

// ------------------------------------------------------------------------- the A9L definition

/// The A9L definition applies exactly to the images of its verified strategy (GUFB); A9L2, a
/// patched GUFB, is reported as related to it; every other image matches nothing. If the GUFB
/// key changed, the walk or the emulator changed: regenerate GUFB's `code.sig` and `[identity] key`
/// with `cargo run --release --example identity_groups -- --golden --signatures`.
#[test]
fn the_a9l_definition_applies_exactly_to_the_verified_set() {
    let a9l = id("GUFB/roms/A9L.bin");
    assert_eq!(a9l.key(), common::gufb_key(), "GUFB strategy key changed to {}: bump IDENTITY_SCHEME and regenerate GUFB's code.sig and [identity] key (identity_groups --golden --signatures)", a9l.key());
    let rows = catalog();
    let results = par_map(&rows, |(path, _)| {
        let bus = load(path);
        let map = identity::code_map(&bus);
        let i = identity::identify_with(&bus, &map);
        (path.clone(), tables::definition_for_identity(common::gufb_only(), &i).is_some(), tables::match_definition(common::gufb_only(), &bus, &map, &i))
    });
    let mut verified = BTreeSet::new();
    for (path, applies, m) in &results {
        match m {
            DefinitionMatch::Verified(d) => {
                assert!(*applies && d.name.starts_with("A9L"), "{path}");
                verified.insert(path.as_str());
            }
            DefinitionMatch::Related { nearest, key, diff, .. } => {
                assert_eq!(path, "e449c592/roms/A9L2_220405.bin");
                assert!(!applies);
                assert_eq!((nearest.as_str(), *key), ("GUFB", common::gufb_key()));
                assert!(diff.changed > 0 && diff.similarity() >= tables::RELATED_SIMILARITY, "{diff:?}");
                eprintln!("A9L2: {}", m.describe());
            }
            DefinitionMatch::None => assert!(!applies, "{path}"),
        }
    }
    assert_eq!(verified, GUFB.iter().copied().collect::<BTreeSet<_>>());
    assert!(results.iter().any(|(_, _, m)| matches!(m, DefinitionMatch::Related { .. })), "A9L2 is related to GUFB");
}

/// GUFB's signature (its `code.sig`) is the reached code of openeec's A9L under the current scheme.
#[test]
fn the_gufb_signature_is_current() {
    let bus = load("GUFB/roms/A9L.bin");
    let map = identity::code_map(&bus);
    let i = identity::identify_with(&bus, &map);
    let sig = common::gufb_signature();
    assert_eq!(sig.key, common::gufb_key());
    assert_eq!(sig, CodeSignature::of(&bus, &map, "GUFB", i.key()), "regenerate GUFB's code.sig (identity_groups --golden --signatures)");
    assert_eq!(CodeSignature::from_bytes(&sig.to_bytes()), Some(sig.clone()));
    assert_eq!(identity::compare_signatures(&sig, &sig).similarity(), 1.0);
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
fn lookups(rel: &str) -> TableCursor {
    let mut cpu = Cpu::new(load(rel));
    let mut cursor = TableCursor::for_image(&cpu.bus);
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.set_mode(EngineMode::Crank);
    run(&mut cpu, &mut e, &mut cursor, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    run(&mut cpu, &mut e, &mut cursor, 8.0);
    cursor
}

/// Why the verified set is GUFB alone. Under the same run as A9L:
/// - A9M (GUFB) looks up every table A9L does, at the same addresses with the same columns.
/// - GUF1 (A9P) and GUFA (A9S) look up the same number of tables with the same column counts
///   in the same order, but at other addresses: from the second table on, every one is shifted
///   by one constant (GUF1 -0x18, GUFA -0x14; A9L's 9574 is 955c and 9560); the first (A9L
///   9160) is at -4 in GUF1 and unchanged in GUFA.
/// - A9L2 (a patched GUFB) skips table 9614 and curves A9L searches, and searches curves A9L
///   does not (9f3e-9fe2, d660-d756), so its lookups are not A9L's.
#[test]
fn a9l_tables_are_where_the_definition_says_only_in_gufb() {
    let base = lookups("GUFB/roms/A9L.bin");
    let def = common::a9l_definition();
    let seen = |c: &TableCursor| -> Vec<(u16, u8)> { c.tables().iter().map(|(a, h)| (*a, h.ncols)).collect() };
    let defined_seen = |c: &TableCursor| -> BTreeSet<u16> { def.tables.iter().filter(|t| tables::confirmed(t, c) == Some(true)).map(|t| t.addr).collect() };
    let base_defined = defined_seen(&base);
    assert!(base_defined.len() >= 12, "A9L confirms {base_defined:x?}");
    assert_eq!(seen(&lookups("GUFB/roms/A9M.BIN")), seen(&base), "A9M looks up A9L's tables");
    let a9l_tables = seen(&base);
    for (rel, first, rest) in [("d444a58c/roms/A9P.BIN", -4i32, -0x18i32), ("GUFA/roms/A9S.BIN", 0, -0x14)] {
        let own = seen(&lookups(rel));
        eprintln!("{rel}: {} tables {:x?}", own.len(), own);
        assert_eq!(own.len(), a9l_tables.len(), "{rel}: as many tables as A9L");
        assert_eq!(own.iter().map(|t| t.1).collect::<Vec<_>>(), a9l_tables.iter().map(|t| t.1).collect::<Vec<_>>(), "{rel}: the same column counts in address order");
        let shifts: Vec<i32> = own.iter().zip(&a9l_tables).map(|(o, a)| o.0 as i32 - a.0 as i32).collect();
        assert_eq!(shifts[0], first, "{rel}: first table");
        assert!(shifts[1..].iter().all(|&s| s == rest), "{rel}: shifts {shifts:x?}");
        let shared: Vec<_> = def.tables.iter().filter(|t| own.iter().any(|o| o.0 == t.addr)).map(|t| t.addr).collect();
        assert!(shared.iter().all(|&a| a == 0x9160), "{rel} at A9L addresses: {shared:x?}");
    }
    let a9l2 = lookups("e449c592/roms/A9L2_220405.bin");
    let missing: Vec<u16> = base_defined.difference(&defined_seen(&a9l2)).copied().collect();
    let base_fns: BTreeSet<u16> = base.functions().iter().map(|(a, _)| *a).collect();
    let extra: Vec<u16> = a9l2.functions().iter().map(|(a, _)| *a).filter(|a| !base_fns.contains(a)).collect();
    eprintln!("A9L2: A9L tables not looked up {missing:x?}; {} curves A9L does not search", extra.len());
    assert!(!missing.is_empty() || !extra.is_empty(), "A9L2 behaves like A9L: consider verifying it");
}
