//! HX3 proofs (`docs/plans/analysis-workbench.md` Part 5 §5.1, HX3): "view selection as" and the
//! live ledger editor's preview, through the session's commands.
//!
//! - GUFB (A9L): from a fresh load (no run), `view_as` guesses every table's column count, and
//!   it equals the count the ledger defines.
//! - T4J1: a table the run read is named while the draft's text has its entry and the preview is
//!   on, and unnamed when the text loses it, in `definition`, `undefined`, the region map and
//!   `lookup_details`, with no reload.
//! - RUTH (8065): `view_as` on a bank-1 table guesses its column count, and a draft text edit of
//!   a RUTH table entry is previewed in bank 1 (the region map at the entry's banked address).
//!
//! No test here writes a ledger: the drafts are opened on the repository's files and only
//! changed in memory (`draft_text`, `draft_preview`), never written.
mod common;

use eec_emu::addr::Addr;
use eec_emu::session::{Command, RoutineSource, RunLength, Session, Value, ViewKind};

fn load(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = common::session();
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn guess(s: &mut Session, lo: Addr, hi: Addr, signed: bool) -> (Option<i64>, String, Option<i64>) {
    let v = s.execute(Command::ViewAs { lo, hi, view: ViewKind::Table, cols: None, signed, word: false, y_signed: false }).unwrap();
    let g = v.get("guess").unwrap_or_else(|| panic!("no guess in {v:?}"));
    (g.get("cols").and_then(Value::as_i64), g.get("from").and_then(Value::as_str).unwrap().to_string(), g.get("bytes").and_then(Value::as_i64))
}

#[test]
fn the_column_guess_matches_every_gufb_table() {
    let Some(mut s) = load("GUFB/roms/A9L.bin") else { return };
    let l = common::gufb();
    let mut report = Vec::new();
    let mut wrong = Vec::new();
    let mut from_code = 0;
    for t in &l.tables {
        let (rows, cols) = (t.def.nrows() as u16, t.def.ncols() as u16);
        let lo = Addr { bank: t.def.bank, addr: t.def.addr };
        let hi = Addr { bank: t.def.bank, addr: t.def.addr + rows * cols - 1 };
        let (got, from, bytes) = guess(&mut s, lo, hi, t.def.signed);
        report.push(format!("{} {rows}x{cols}: {got:?} from {from} (bytes {bytes:?})", t.id));
        from_code += usize::from(from == "code");
        if t.id == "adaptive_cells" {
            // Indexed directly (row x 10 + column), never through the lookup routine: the code's
            // row stride gives it.
            assert_eq!((got, from.as_str()), (Some(10), "code"), "{}", t.id);
        }
        if got != Some(cols as i64) {
            wrong.push(format!("{} {rows}x{cols}: {got:?} from {from}", t.id));
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(wrong.is_empty(), "the guess differs from the defined column count: {wrong:?}");
    assert!(from_code > 0, "no guess came from the code");
}

/// T4J1's ledger, a table the run read that it defines, and the text without that entry.
fn t4j1_text_without_a_read_table(s: &mut Session) -> (u16, String, String, String) {
    let Some(Value::List(tables)) = s.execute(Command::Lookups).unwrap().get("tables").cloned() else { panic!("no lookups") };
    let read: Vec<u16> = tables.iter().map(|t| Addr::parse_loose(t.get("addr").and_then(Value::as_str).unwrap()).unwrap().addr).collect();
    let ledger = common::library().ledgers.iter().find(|l| l.strategy == "CZAW0-e708e5b1").expect("T4J1's ledger");
    let t = ledger.tables.iter().find(|t| read.contains(&t.def.addr)).expect("a defined table the run read");
    let entry = format!("table.{}", t.id);
    let full = std::fs::read_to_string(&ledger.source).unwrap();
    let at = full.find(&format!("[{entry}]")).unwrap();
    let end = at + full[at..].find("\n\n").unwrap() + 2;
    (t.def.addr, entry, full.clone(), format!("{}{}", &full[..at], &full[end..]))
}

#[test]
fn typing_an_entry_names_a_t4j1_table_live() {
    let Some(mut s) = load("CZAW0-e708e5b1/roms/T4J1.BIN") else { return };
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    s.execute(Command::DraftOpen { path: None }).unwrap();
    let (addr, entry, full, without) = t4j1_text_without_a_read_table(&mut s);
    let hex = format!("0x{addr:04X}");
    let named = |s: &mut Session| -> (bool, bool, bool, bool) {
        let def = s.execute(Command::Definition).unwrap();
        let in_def = matches!(def.get("tables"), Some(Value::List(l)) if l.iter().any(|x| x.get("addr").and_then(Value::as_str) == Some(hex.as_str())));
        let undef = s.execute(Command::Undefined { details: false }).unwrap();
        let undefined = matches!(undef.get("lookups"), Some(Value::List(l)) if l.iter().any(|x| x.get("addr").and_then(Value::as_str) == Some(hex.as_str())));
        let r = s.execute(Command::Inspect { addr: Addr::plain(addr) }).unwrap();
        let region = format!("{r:?}").contains(&entry);
        let d = s.execute(Command::LookupDetails { addr, kind: None }).unwrap();
        let details = format!("{d:?}").contains(&entry);
        (in_def, !undefined, region, details)
    };
    // As loaded: the verified ledger names it.
    assert_eq!(named(&mut s), (true, true, true, true));
    let v = s.execute(Command::DraftPreview { on: true }).unwrap();
    assert_eq!((v.get("applies").and_then(Value::as_bool), v.get("loads").and_then(Value::as_bool)), (Some(true), Some(true)), "{v:?}");
    assert_eq!(named(&mut s), (true, true, true, true), "the draft as the file has it");
    let v = s.execute(Command::DraftText { text: without.clone() }).unwrap();
    assert_eq!(v.get("sections_changed").and_then(Value::as_i64), Some(1), "{v:?}");
    assert_eq!(named(&mut s), (false, false, false, false), "the text without the entry: undefined again");
    // A text that does not load keeps the last preview that did, and lists its problems by line.
    let broken = without.replacen("[identity]", "[identity]\nnot_a_key = 1", 1);
    let v = s.execute(Command::DraftText { text: broken }).unwrap();
    assert!(matches!(v.get("lines"), Some(Value::List(l)) if l.iter().any(|p| p.get("line").and_then(Value::as_i64).is_some())), "{v:?}");
    assert_eq!(named(&mut s), (false, false, false, false), "the last preview that loaded");
    // A syntax error is refused and leaves the draft as it was.
    assert!(s.execute(Command::DraftText { text: "[identity\n".into() }).is_err());
    // Typed back in: named again, and the draft is the file once more.
    s.execute(Command::DraftText { text: full.clone() }).unwrap();
    assert_eq!(named(&mut s), (true, true, true, true));
    let st = s.execute(Command::Draft { entry: None }).unwrap();
    assert_eq!(s.draft().unwrap().changes().len(), 0, "{st:?}");
    // The preview off: the verified ledger again.
    s.execute(Command::DraftText { text: without }).unwrap();
    s.execute(Command::DraftPreview { on: false }).unwrap();
    assert_eq!(named(&mut s), (true, true, true, true), "the verified ledger names it");
}

/// A warm engine idling for ten seconds after its start.
const IDLE: &str = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n";

#[test]
fn ruth_bank_one_tables_view_and_preview_in_bank_one() {
    let Some(mut s) = load("ATAFF/roms/RUTH.bin") else { return };
    s.execute(Command::Plant(eec_emu::session::PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text(IDLE.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    let ledger = common::library().ledgers.iter().find(|l| l.strategy == "ATAFF").expect("RUTH's ledger");
    // Every bank-1 table the run read: its column count from the run, equal to the ledger's.
    let mut seen = 0;
    let mut from_code = 0;
    let mut wrong = Vec::new();
    for t in ledger.tables.iter().filter(|t| t.def.bank == Some(1)) {
        let (rows, cols) = (t.def.nrows() as u16, t.def.ncols() as u16);
        let lo = Addr::banked(1, t.def.addr);
        let hi = Addr::banked(1, t.def.addr + rows * cols - 1);
        let (got, from, _) = guess(&mut s, lo, hi, t.def.signed);
        if from == "run" {
            seen += 1;
        }
        // The run and the code decide; the bytes alone are a guess (reported, not asserted).
        if matches!(from.as_str(), "run" | "code") && got != Some(cols as i64) {
            wrong.push(format!("{} {rows}x{cols}: {got:?} from {from}", t.id));
        }
        if from == "code" {
            from_code += 1;
        }
        eprintln!("{} 1:{:04X} {rows}x{cols}: {got:?} from {from}", t.id, t.def.addr);
    }
    assert!(seen > 0 && from_code > 0, "run {seen}, code {from_code}");
    assert!(wrong.is_empty(), "{wrong:?}");

    // A draft text edit for a RUTH table entry, previewed in bank 1: renamed in the text, the
    // region map at its banked address carries the new entry.
    let t = ledger.tables.iter().find(|t| t.def.bank == Some(1)).expect("a bank-1 table");
    let at = Addr::banked(1, t.def.addr);
    s.execute(Command::DraftOpen { path: None }).unwrap();
    s.execute(Command::DraftPreview { on: true }).unwrap();
    let full = std::fs::read_to_string(&ledger.source).unwrap();
    let old = format!("[table.{}]", t.id);
    let renamed = full.replacen(&old, &format!("[table.{}_hx3]", t.id), 1);
    let v = s.execute(Command::DraftText { text: renamed }).unwrap();
    assert_eq!(v.get("preview").and_then(|p| p.get("applies")).and_then(Value::as_bool), Some(true), "{v:?}");
    let r = s.execute(Command::Inspect { addr: at }).unwrap();
    assert!(format!("{r:?}").contains(&format!("table.{}_hx3", t.id)), "{r:?}");
    // The same address in bank 8 is not that table.
    let r8 = s.execute(Command::Inspect { addr: Addr::banked(8, t.def.addr) }).unwrap();
    assert!(!format!("{r8:?}").contains(&format!("table.{}_hx3", t.id)), "{r8:?}");
    s.execute(Command::DraftDiscard).unwrap();
    let r = s.execute(Command::Inspect { addr: at }).unwrap();
    assert!(format!("{r:?}").contains(&format!("table.{}\"", t.id)) || format!("{r:?}").contains(&format!("table.{})", t.id)), "back to the verified ledger: {r:?}");
}

/// The draft is kept across loads: its preview names only an image of its strategy, and names it
/// again when one is loaded back.
#[test]
fn a_preview_follows_the_draft_across_loads() {
    let Some(mut s) = load("CZAW0-e708e5b1/roms/T4J1.BIN") else { return };
    let t4j1 = common::required("CZAW0-e708e5b1/roms/T4J1.BIN").unwrap();
    let a9l = common::a9l_image().unwrap();
    s.execute(Command::DraftOpen { path: None }).unwrap();
    s.execute(Command::DraftPreview { on: true }).unwrap();
    let ledger = common::library().ledgers.iter().find(|l| l.strategy == "CZAW0-e708e5b1").unwrap();
    let full = std::fs::read_to_string(&ledger.source).unwrap();
    // A renamed definition, so the preview's is told from the verified one.
    let old = ledger.name.as_deref().unwrap();
    let at = full.find(&format!("\"{old}\"")).expect("the name in the file");
    let renamed = format!("{}\"T4J1 draft\"{}", &full[..at], &full[at + old.len() + 2..]);
    s.execute(Command::DraftText { text: renamed }).unwrap();
    let name = |s: &mut Session| s.execute(Command::Definition).unwrap().get("name").and_then(Value::as_str).map(str::to_string);
    assert_eq!(name(&mut s).as_deref(), Some("T4J1 draft"));
    s.execute(Command::Load { path: "A9L.bin".into(), image: a9l, layout: None }).unwrap();
    let v = s.execute(Command::DraftPreview { on: true }).unwrap();
    assert_eq!(v.get("applies").and_then(Value::as_bool), Some(false), "{v:?}");
    assert_eq!(name(&mut s).as_deref(), common::gufb().name.as_deref(), "another strategy: the verified ledger");
    s.execute(Command::Load { path: "T4J1.BIN".into(), image: t4j1, layout: None }).unwrap();
    assert_eq!(name(&mut s).as_deref(), Some("T4J1 draft"), "the draft's strategy again");
}
