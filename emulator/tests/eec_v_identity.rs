//! EEC-V build plan V3b (T2): strategy identity on banked code. V3.1: the members of a group
//! whose code banks are byte-identical share one key; groups differ; every banked image gets a
//! key with an `ok` verdict; a remapped image keeps its key; P3M's key is its ledger's.
mod common;

use eec_emu::identity::{self, CodeSignature, StrategyKey, Verdict};
use eec_emu::machine_with_rom;
use std::collections::BTreeSet;

fn key_of(rel: &str) -> Option<(StrategyKey, identity::Identity)> {
    let rom = common::required(rel)?;
    let cpu = machine_with_rom(&rom).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let id = identity::identify(&cpu.bus);
    Some((id.key(), id))
}

/// The catalogue's images of one folder.
fn members(folder: &str) -> Vec<String> {
    if !common::corpus().is_dir() {
        return vec![];
    }
    let text = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).expect("the catalogue");
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5 && f[0] == "eec-v" && (f[1].starts_with(&format!("{folder}/")) || f[1].starts_with(&format!("{folder}-")))).map(|f| f[1].to_string()).collect()
}

fn keys(folder: &str) -> BTreeSet<StrategyKey> {
    members(folder).iter().filter_map(|r| key_of(r)).map(|(k, _)| k).collect()
}

#[test]
fn ngic9_members_share_one_key() {
    let m = members("NGIC9");
    if m.is_empty() {
        return;
    }
    assert_eq!(m.len(), 12);
    assert_eq!(keys("NGIC9").len(), 1, "the 12 NGIC9 members");
}

#[test]
fn ngica_members_share_another() {
    let (a, b) = (keys("NGICA"), keys("NGIC9"));
    if a.is_empty() {
        return;
    }
    assert_eq!(members("NGICA").len(), 2);
    assert_eq!(a.len(), 1, "the 2 NGICA members");
    assert!(a.is_disjoint(&b), "NGICA's key is not NGIC9's");
}

#[test]
fn cbr2_and_mpon_differ() {
    let (Some((a, _)), Some((b, _))) = (key_of("RZAU1/roms/CBR2.bin"), key_of("RZASA/roms/MPON_200601b3b2.bin")) else { return };
    assert_ne!(a, b);
}

#[test]
fn cvaf1_members_share_one_key() {
    let k = keys("CVAF1");
    if k.is_empty() {
        return;
    }
    assert_eq!(members("CVAF1").len(), 3);
    assert_eq!(k.len(), 1, "the 3 CVAF1 members");
}

/// JCOL patches CVAF1's code (key-census.md §1.2), so it has a key of its own.
#[test]
fn jcol_is_as_the_census_says() {
    let (j, c) = (keys("JCOL"), keys("CVAF1"));
    if j.is_empty() {
        return;
    }
    assert_eq!(j.len(), 1);
    assert!(j.is_disjoint(&c), "JCOL's code patches give it its own key");
}

/// P3M opens with its ledger: the ledger's key is the 8065 walk's.
#[test]
fn p3m_key_matches_its_ledger() {
    let Some((k, id)) = key_of("P3MA/roms/P3M.bin") else { return };
    assert_eq!(id.verdict, Verdict::Ok);
    let ledger = std::fs::read_to_string(common::corpus().join("P3MA/ledger.toml")).unwrap();
    let key_line = ledger.lines().find(|l| l.starts_with("key ")).expect("an identity key");
    assert!(key_line.contains(&format!("\"{k}\"")), "P3MA/ledger.toml names {k}: {key_line}");
}

/// The file order of the banks does not enter the key: BBS4 ([1, 8]) and NGIC9A5 ([0, 1, 8, 9])
/// reordered keep their keys, calibration ids and signatures.
#[test]
fn remapped_image_keeps_its_key() {
    for (rel, order) in [("CDAN4/roms/BBS4.BIN", vec![8u8, 1]), ("NGIC9/roms/12AF_NGIC9A5.256k.bin", vec![9, 8, 1, 0])] {
        let Some(rom) = common::required(rel) else { return };
        let cpu = machine_with_rom(&rom).unwrap();
        let info = cpu.bus.image.clone().unwrap();
        let (moved, layout) = eec_emu::image::remap(&info, &rom, &order).unwrap();
        let other = eec_emu::machine_with_layout(&moved, Some(&layout)).unwrap();
        let (ma, mb) = (identity::code_map(&cpu.bus), identity::code_map(&other.bus));
        let (a, b) = (identity::identify_with(&cpu.bus, &ma), identity::identify_with(&other.bus, &mb));
        assert_eq!((a.key(), a.calibration), (b.key(), b.calibration), "{rel}");
        let (sa, sb) = (CodeSignature::of(&cpu.bus, &ma, "a", a.key()), CodeSignature::of(&other.bus, &mb, "b", b.key()));
        assert_eq!(sa.entries, sb.entries, "{rel}: the signature is in bank order");
        // The signature round-trips in its banked form.
        assert_eq!(CodeSignature::from_bytes(&sa.to_bytes()), Some(sa), "{rel}");
    }
}

/// Every banked image of the catalogue (and P3M) gets a key with an `ok` verdict, and the walk
/// reaches every bank's code it can from the vectors.
#[test]
fn every_banked_image_gets_a_key() {
    let mut images: Vec<String> = ["ATAFF", "CCAQA", "CDAN4", "CDAN6", "CQAB1", "CVAF1", "JCOL", "MPAL6", "N9XJ6", "N9XL1", "NGIC9", "NGICA", "PYAF2", "RZASA", "RZAU1"].iter().flat_map(|f| members(f)).collect();
    if images.is_empty() {
        return;
    }
    images.push("P3MA/roms/P3M.bin".into());
    assert_eq!(images.len(), 53);
    let mut all = BTreeSet::new();
    for rel in &images {
        let (k, id) = key_of(rel).unwrap();
        assert_eq!(id.verdict, Verdict::Ok, "{rel}: {} ({} instructions)", id.verdict, id.instructions);
        assert!(id.instructions >= 2000, "{rel}: {} instructions", id.instructions);
        all.insert(k);
    }
    // NGIC9 (12), NGICA (2) and CVAF1 (3) collapse; CDAN4's 23 split by their code constants
    // (key-census.md §1.2); the rest are one each.
    assert!(all.len() >= 16 && all.len() <= 40, "{} keys", all.len());
}
