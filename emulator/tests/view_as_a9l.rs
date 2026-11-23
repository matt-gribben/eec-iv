//! HX3 proof (`docs/plans/analysis-workbench.md` HX3): "view selection as table" guesses each
//! GUFB table's column count from a fresh load (no run): from the code where a table lookup
//! call loads the table's address and column count as constants, else from the bytes.
//!
//! 2026-11-23: the code gives all 23 tables read through the table lookup routine, the bytes
//! alone 16 (four tables are all zeros, which fits any width). The 24th, `table.adaptive_cells`,
//! is indexed directly (row × 10 + column), never through the routine, and its blocky cells
//! do not settle a width: its guess falls to the bytes and is wrong (2), and the test says so.
mod common;

use eec_emu::session::{Command, Session, Value, ViewKind};

#[test]
fn the_column_guess_matches_every_gufb_table() {
    let Some(rom) = common::required("public/eec-iv/openeec-A9L/A9L.bin") else { return };
    let mut s = Session::new();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom }).unwrap();
    let l = eec_emu::ledger::Registry::builtin().ledgers.iter().find(|l| l.short_name == "A9L").unwrap();
    let mut report = Vec::new();
    let mut wrong = Vec::new();
    for t in &l.tables {
        let (rows, cols) = (t.def.rows.labels.len() as u16, t.def.cols.labels.len() as u16);
        let hi = t.def.addr + rows * cols - 1;
        let v = s.execute(Command::ViewAs { lo: t.def.addr, hi, view: ViewKind::Table, cols: None, signed: t.def.signed, word: false, y_signed: false }).unwrap();
        let g = v.get("guess").unwrap();
        let got = g.get("cols").and_then(Value::as_i64);
        let from = g.get("from").and_then(Value::as_str).unwrap().to_string();
        report.push(format!("{} {}x{}: {:?} from {from} (bytes {:?})", t.id, rows, cols, got, g.get("bytes").and_then(Value::as_i64)));
        let direct = t.id == "adaptive_cells";
        if direct {
            assert_eq!(from, "bytes", "{}", t.id);
        } else if got != Some(cols as i64) || from != "code" {
            wrong.push(format!("{} {}x{}: {:?} from {from}", t.id, rows, cols, got));
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// HX3 proof, the live editor's core: on T4J1 (whose ledger declares no definition, so nothing
/// is named without the preview), a table the run read is named once the draft text has its
/// entry and the preview is on, and unnamed again when the text loses it: in `definition`,
/// `undefined`, `regions` and `lookup_details`, with no reload.
#[test]
fn typing_an_entry_names_a_t4j1_table_live() {
    let Some(rom) = common::required("public/eec-iv/eecanalyzer/CZAW0/T4J1.BIN") else { return };
    let reg = eec_emu::ledger::Registry::load_dir(&common::corpus().join("..")).unwrap();
    let mut s = Session::with_registry(reg);
    s.execute(Command::Load { path: "T4J1.BIN".into(), image: rom }).unwrap();
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(3.0))).unwrap();
    s.execute(Command::DraftOpen { path: None }).unwrap();
    // A table the run read that the ledger defines.
    let ledger = reg.ledgers.iter().find(|l| l.short_name == "CZAW0" && !l.tables.is_empty()).unwrap();
    let Some(Value::List(tables)) = s.execute(Command::Lookups).unwrap().get("tables").cloned() else { panic!() };
    let read: Vec<u16> = tables.iter().map(|t| u16::from_str_radix(t.get("addr").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap()).collect();
    let t = ledger.tables.iter().find(|t| read.contains(&t.def.addr)).expect("a defined table the run read");
    let (addr, entry) = (t.def.addr, format!("table.{}", t.id));
    let full = std::fs::read_to_string(common::corpus().join("../CZAW0-e708e5b1/ledger.toml")).unwrap();
    // The text without the entry: its header through the blank line after it.
    let at = full.find(&format!("[{entry}]")).unwrap();
    let end = at + full[at..].find("\n\n").unwrap() + 2;
    let without = format!("{}{}", &full[..at], &full[end..]);
    let named = |s: &mut Session| -> (bool, bool, bool) {
        let def = s.execute(Command::Definition).unwrap();
        let in_def = matches!(def.get("tables"), Some(Value::List(l)) if l.iter().any(|x| x.get("addr").and_then(Value::as_str) == Some(&format!("0x{addr:04X}"))));
        let undef = s.execute(Command::Undefined { details: false }).unwrap();
        let undefined = matches!(undef.get("lookups"), Some(Value::List(l)) if l.iter().any(|x| x.get("addr").and_then(Value::as_str) == Some(&format!("0x{addr:04X}"))));
        let r = s.execute(Command::Inspect { addr }).unwrap();
        let region = format!("{r:?}").contains(&entry);
        (in_def, !undefined, region)
    };
    // Before the preview: T4J1's ledger declares no definition, so lookups are unnamed (its
    // entries still colour the region map, as every ledger's do).
    assert_eq!(named(&mut s), (false, false, true));
    s.execute(Command::DraftPreview { on: true }).unwrap();
    assert_eq!(named(&mut s), (true, true, true), "the draft as the file has it names the table");
    let v = s.execute(Command::DraftText { text: without.clone() }).unwrap();
    assert_eq!(v.get("sections_changed").and_then(Value::as_i64), Some(1), "{v:?}");
    assert_eq!(named(&mut s), (false, false, false), "the text without the entry: undefined again");
    // Typed back in: named again, and the draft is the file once more.
    s.execute(Command::DraftText { text: full.clone() }).unwrap();
    assert_eq!(named(&mut s), (true, true, true));
    let Value::Map(st) = s.execute(Command::Draft { entry: None }).unwrap() else { panic!() };
    assert!(st.iter().any(|(k, v)| k == "changes" && matches!(v, Value::List(l) if l.is_empty())));
}
