//! Every code a strategy can store has its human description (owner, 2026-11-28; scan-tool plan
//! §3.5): each code in each ledger's code table, read from the image, is described by the
//! strategy's `[codes]` (its own entries, then its families), withheld by an own entry where the
//! family's words do not apply, or named here as a gap with the source that would close it
//! (`research/06-diagnostics/code-descriptions.md` §9). A new code with no description fails.
//! Then the family files and the look-up order.

mod common;

use eec_emu::codes::{text_fits, CodeFamily, CodeStyle};
use eec_emu::defs::Label;
use eec_emu::session::{Command, Session};

/// The images whose ledgers name a code table, and the codes of each table with no description
/// found yet (§9 of the research note: the source that would close each is there).
const TABLES: [(&str, &[&str]); 10] = [
    ("GUFB/roms/A9L.bin", &[]),
    ("50a1cbf8/roms/VET1.BIN", &["194", "195", "228", "229", "231", "234", "235", "236", "237", "315", "316", "344", "345", "413", "414"]),
    ("58665f2f/roms/ANY1.bin", &["194", "195", "228", "229", "231", "234", "235", "236", "237"]),
    ("CZAW0-e708e5b1/roms/T4J1.BIN", &["228", "229", "231", "234", "235", "236", "237", "315", "316", "413", "414", "461", "642"]),
    ("GHAJ0/roms/ANTI.bin", &["194", "195", "228", "229", "231", "234", "235", "236", "237", "352", "353", "413", "414", "523", "612", "615"]),
    ("ATAFF/roms/RUTH.bin", &[]),
    ("CDAN4-1ade4466/roms/FTE1.BIN", &["U1256"]),
    ("NGIC9/roms/12AF_NGIC9A5.256k.bin", &[]),
    ("RZAU1/roms/CBR2.bin", &[]),
    // EXIT: the Ford and SAE families carry no words for these (research/05-hardware-io/abar0-definition/r-obd.md section 7).
    ("ABAR0/roms/EXIT.bin", &["P0746", "P0760", "P0761", "P0765", "P1364", "P1366", "P1367", "P1368", "P1403"]),
];

fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[test]
fn every_code_a_strategy_can_store_is_described_or_a_named_gap() {
    for (rel, gaps) in TABLES {
        let Some(s) = session(rel) else { continue };
        assert!(s.code_file_errors().is_empty(), "{rel}: {:?}", s.code_file_errors());
        let table = s.code_table().unwrap_or_else(|| panic!("{rel}: no code table"));
        assert!(!table.is_empty(), "{rel}");
        let mut bare: Vec<String> = table.iter().map(|c| c.code.clone()).filter(|c| s.code_text(c).is_none()).collect();
        bare.sort();
        bare.dedup();
        let mut want: Vec<String> = gaps.iter().map(|g| g.to_string()).filter(|g| table.iter().any(|c| &c.code == g)).collect();
        want.sort();
        assert_eq!(bare, want, "{rel}: codes with no description against the named gaps");
        for g in gaps.iter() {
            assert!(table.iter().any(|c| c.code == *g), "{rel}: gap {g} is not in the table (drop it)");
        }
    }
}

#[test]
fn a_strategy_takes_its_own_words_first() {
    // GUFB's own entry for 81 (the ROM's output, AM2) over the family's (the book's page 30-3).
    if let Some(s) = session("GUFB/roms/A9L.bin") {
        let t = s.code_text("81").unwrap();
        assert!(t.family.is_none() && t.text.contains("AM2"), "{t:?}");
        assert!(s.code_text("51").is_some_and(|t| t.family.as_deref() == Some("ford-eec-iv-2digit")));
    }
    // X1L's 45: the family's words do not apply to this truck, so it shows bare.
    if let Some(s) = session("b35a6967/roms/X1L.bin") {
        assert!(s.code_text("45").is_none());
        assert!(s.code_text("11").is_some(), "the pass code still described");
        // Another line's book: its words read as INFERENCE here (the ledger's families label).
        assert_eq!(s.code_text("11").unwrap().label, Label::Inference);
    }
    // ANTI: the US words on a European car are INFERENCE; on the US Mustang they are the source's.
    if let Some(s) = session("GHAJ0/roms/ANTI.bin") {
        assert_eq!(s.code_text("112").unwrap().label, Label::Inference);
    }
    if let Some(s) = session("CBAZA/roms/ZA0.BIN") {
        assert_eq!(s.code_text("112").unwrap().label, Label::Fact);
    }
    // RUTH: Ford's definitions, then SAE's.
    if let Some(s) = session("ATAFF/roms/RUTH.bin") {
        let t = s.code_text("P0340").unwrap();
        assert!(t.text.starts_with("Camshaft position sensor"), "{t:?}");
        assert!(s.code_text("U1451").is_some());
    }
}

fn family(name: &str) -> CodeFamily {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions/codes").join(format!("{name}.toml"));
    CodeFamily::load(&p).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn every_family_file_reads_and_its_words_are_brief() {
    for (name, style) in [("ford-eec-iv-2digit", CodeStyle::Decimal), ("ford-eec-iv-3digit", CodeStyle::Decimal), ("sae-obd2-generic", CodeStyle::Obd2), ("ford-obd2", CodeStyle::Obd2)] {
        let f = family(name);
        assert_eq!((&*f.family, f.style), (name, style));
        assert!(!f.codes.is_empty());
        for (code, t) in &f.codes {
            assert!(text_fits(&t.text) && !t.src.is_empty(), "{name} {code}: {t:?}");
        }
    }
}

#[test]
fn a_family_file_refuses_what_it_cannot_read() {
    let ok = "[file]\nschema = \"codes\"\nfamily = \"t\"\ntitle = \"T\"\nformat = \"decimal\"\nsource = \"s\"\n[code.\"112\"]\ntext = \"ACT sensor input below test minimum\"\nlabel = \"FACT\"\nsrc = \"x\"\n";
    assert!(CodeFamily::parse(ok, "t").is_ok());
    for (from, to, why) in [
        ("schema = \"codes\"", "schema = \"pids\"", "schema"),
        ("format = \"decimal\"", "format = \"hex\"", "format"),
        ("[code.\"112\"]", "[code.\"P0112\"]", "not a decimal code"),
        ("label = \"FACT\"", "label = \"UNKNOWN\"", "left out and listed as a gap"),
        ("below test minimum\"", "below test minimum.\"", "no trailing period"),
        ("src = \"x\"\n", "", "no src"),
    ] {
        let e = CodeFamily::parse(&ok.replace(from, to), "t").unwrap_err();
        assert!(e.reason.contains(why), "{from} -> {to}: {e}");
    }
}
