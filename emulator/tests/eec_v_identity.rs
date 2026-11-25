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
    // 3 since 2026-11-23, and 13 eecanalyzer images since 2026-11-25 (V3e).
    assert_eq!(members("CVAF1").len(), 16);
    assert_eq!(k.len(), 1, "the 16 CVAF1 members");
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
    let mut images: Vec<String> = ["ATAFF", "CCAQA", "CDAN4", "CDAN6", "CQAB1", "CRAJ0", "CVAE7", "CVAF1", "JCOL", "KMAK6", "MPAL6", "N9XJ6", "N9XL1", "NGIC9", "NGICA", "PYAF2", "RVAF3", "RVAFB", "RYAF0", "RYAK1", "RYAL0", "RZASA", "RZAU1"].iter().flat_map(|f| members(f)).collect();
    if images.is_empty() {
        return;
    }
    images.push("P3MA/roms/P3M.bin".into());
    assert_eq!(images.len(), 77);
    let mut all = BTreeSet::new();
    for rel in &images {
        let (k, id) = key_of(rel).unwrap();
        assert_eq!(id.verdict, Verdict::Ok, "{rel}: {} ({} instructions)", id.verdict, id.instructions);
        assert!(id.instructions >= 2000, "{rel}: {} instructions", id.instructions);
        all.insert(k);
    }
    // NGIC9 (12), NGICA (2), CVAF1 (16), CRAJ0 (2) and CVAE7 (3) collapse; CDAN4's 23 split by
    // their code constants (key-census.md §1.2); the rest are one each.
    assert!(all.len() >= 24 && all.len() <= 48, "{} keys", all.len());
}

// ------------------------------------------------------------------- V3d (T3): tables on banks

/// The lookup routines of every family are found by their pattern in their own bank
/// (key-census.md §3.1): the 2-D routine in the adcb shape (most families) or the 8061 shape
/// (CCAQA, P3M), and both 1-D searches (PYAF2's with its `jb B3`).
#[test]
fn banked_hooks_are_found_per_family() {
    for (rel, bank, pc) in [
        ("NGIC9/roms/12AF_NGIC9A5.256k.bin", 8u8, 0x4A9Du16),
        ("CDAN4/roms/BBS4.BIN", 8, 0x26F5),
        ("CQAB1/roms/XDT2.BIN", 8, 0x303A),
        ("CVAF1/roms/DNL0_256k.bin", 9, 0x24A0),
        ("RZAU1/roms/CBR2.bin", 9, 0x2D02),
        ("CCAQA/roms/A4X2.BIN", 8, 0x3844),
        ("ATAFF/roms/RUTH.bin", 8, 0x2815),
        ("PYAF2/roms/2L2AAC_PYAF246.256k.bin", 8, 0x2A10),
        ("P3MA/roms/P3M.bin", 8, 0x5C20),
    ] {
        let Some(rom) = common::required(rel) else { return };
        let cpu = machine_with_rom(&rom).unwrap();
        let h = eec_emu::tables::find_hooks(&cpu.bus);
        let t = h.table.unwrap_or_else(|| panic!("{rel}: no 2-D routine"));
        assert_eq!((t.bank, t.pc), (bank, pc), "{rel}");
        assert!(h.byte_fn.is_some() && h.word_fn.is_some(), "{rel}: {h:?}");
    }
}

/// V3.2: NGIC9A5 looks up its volumetric-efficiency table at 1:0x2132 (12 columns, sub 8:5A09,
/// key-census.md §3.2) through the routine at 8:4A9D, and the cursor records it in data bank 1
/// with the cells bank 1 holds there.
///
/// Sub 8:5A09 runs only once R7D bit 7 (stalled) is clear, which needs engine speed from the PIP,
/// and NGIC9's PATS drops every PIP edge while it is on (`research/06-diagnostics/pats.md` §1:
/// R9E bit 6). So the test turns PATS off as that page does, cal byte 1:0x20C3 = 0, through the
/// banked poke (V3a). The expander check at 8:D153 needs the LSI D echo (Hx-D) for the
/// background task list that clears R7D bit 7 to run at all.
#[test]
fn ngic9a5_lookup_at_1_2132_with_its_data_bank() {
    use eec_emu::session::{Command, RunLength, Session};
    let Some(rom) = common::required("NGIC9/roms/12AF_NGIC9A5.256k.bin") else { return };
    let mut s = Session::new();
    s.execute(Command::Load { path: "NGIC9A5.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::PokeCal { addr: eec_emu::addr::Addr::banked(1, 0x20C3), bytes: vec![0] }).unwrap();
    s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    let cursor = s.cursor().expect("loaded");
    let hit = cursor.get(0x2132).unwrap_or_else(|| panic!("no lookup of 0x2132: {:?}", cursor.tables().iter().map(|(a, h)| (format!("{a:04X}"), h.bank)).collect::<Vec<_>>()));
    assert_eq!((hit.bank, hit.ncols), (Some(1), 12));
    let cpu = s.cpu().unwrap();
    let cells = eec_emu::tables::read_cells(&cpu.bus, eec_emu::addr::Addr::banked(1, 0x2132), 12, false);
    let bank1: Vec<f64> = (0..12).map(|i| cpu.bus.rom65(1, 0x2132 + i) as f64).collect();
    assert_eq!(cells, bank1, "the cells come from bank 1");
    let details = s.execute(Command::LookupDetails { addr: 0x2132, kind: None }).unwrap();
    assert_eq!(details.get("bank").and_then(|b| b.as_i64()), Some(1));
    let text = s.lookup_details(0x2132, None).unwrap().text();
    assert!(text.starts_with("# Table 1:0x2132"), "{}", &text[..40.min(text.len())]);
}

/// V3d: the cursor records a lookup in its data bank (the low nibble of SFR 0x11 with expansion
/// on, bank 8 with it off; key-census.md §3.3), and `read_cells` reads the bank it is given.
#[test]
fn table_cursor_reads_the_data_bank() {
    use eec_emu::addr::Addr;
    use eec_emu::tables::{TableCursor, find_hooks, read_cells};
    let Some(rom) = common::required("NGIC9/roms/12AF_NGIC9A5.256k.bin") else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let t = find_hooks(&cpu.bus).table.expect("NGIC9A5's 2-D routine");
    assert_eq!(t.bank, 8, "the routine is in the boot bank, which also runs with expansion off");
    for (expand, select, want) in [(true, 0x01, 1u8), (true, 0x09, 9), (false, 0x01, 8)] {
        let mut c = TableCursor::for_image(&cpu.bus);
        let x = cpu.bus.x65.as_deref_mut().unwrap();
        (x.expand, x.bank_select, x.fetch_bank, x.rombank) = (expand, select, t.bank, None);
        cpu.pc = t.pc;
        cpu.bus.write16(t.base as u16, 0x2132);
        cpu.bus.write8(t.ncols as u16, 12);
        c.observe(&cpu);
        assert_eq!(c.get(0x2132).map(|h| h.bank), Some(Some(want)), "expand {expand}, SFR 0x11 = {select:#04x}");
    }
    let cells = |bank| read_cells(&cpu.bus, Addr::banked(bank, 0x2132), 12, false);
    for bank in [1u8, 8] {
        assert_eq!(cells(bank), (0..12).map(|i| cpu.bus.rom65(bank, 0x2132 + i) as f64).collect::<Vec<_>>(), "bank {bank}");
    }
    assert_ne!(cells(1), cells(8), "banks 1 and 8 differ at 0x2132");
}
