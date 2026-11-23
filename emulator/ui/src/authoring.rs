//! The Authoring window's model (`docs/plans/analysis-workbench.md` LW2 §4.4): the census board's
//! rows and how a draft changes them, the value syntax of the define panel, and progress. The
//! window (`authoring_window.rs`) draws these; the draft itself is the core's
//! (`eec_emu::draft::Draft`).
use eec_emu::details::LookupKind;
use eec_emu::draft::Draft;
use eec_emu::ledger::StrategyLedger;
use eec_emu::session::Value;
use eec_emu::tables::TableCursor;
use eec_emu::toml::{parse_toml, value_text, Value as T};

/// Where a lookup stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowState {
    /// Read and not defined: the work queue.
    Undefined,
    /// Defined by the draft and not by the file.
    Drafted,
    /// Called where no run reached (from the census).
    Gated,
    /// Defined by the file.
    Defined,
}

impl RowState {
    pub fn name(self) -> &'static str {
        match self {
            RowState::Undefined => "To define",
            RowState::Drafted => "Drafted",
            RowState::Gated => "Not reached",
            RowState::Defined => "Defined",
        }
    }
}

/// One lookup on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardRow {
    pub kind: LookupKind,
    /// `None`: a call whose table the census could not decode.
    pub addr: Option<u16>,
    /// The entry that defines it (`table.<id>`), in the file or the draft.
    pub entry: Option<String>,
    pub state: RowState,
    /// Layout as the run saw it (`10 cols`, `word pairs`).
    pub dims: String,
    /// Conditions that read it (census), empty for a live row.
    pub conditions: Vec<String>,
    pub count: u64,
    /// Call sites, for a row with no address.
    pub sites: String,
}

impl BoardRow {
    /// `table 9574`, `curve 8DE2`.
    pub fn title(&self) -> String {
        let k = match self.kind {
            LookupKind::Table => "Table",
            LookupKind::Function => "Curve",
        };
        match self.addr {
            Some(a) => format!("{k} {a:04X}"),
            None => format!("{k} at {}", self.sites),
        }
    }
}

fn hex(v: Option<&Value>) -> Option<u16> {
    v.and_then(Value::as_str).and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
}

/// The board from a census response: every lookup read, then every call no run reached.
pub fn from_census(v: &Value) -> Vec<BoardRow> {
    let Some(Value::List(rows)) = v.get("rows") else { return Vec::new() };
    rows.iter()
        .map(|r| {
            let read = r.get("read").and_then(Value::as_bool) == Some(true);
            let entry = r.get("entry").and_then(Value::as_str).map(str::to_string);
            let state = match (&entry, read) {
                (Some(_), _) => RowState::Defined,
                (None, true) => RowState::Undefined,
                (None, false) => RowState::Gated,
            };
            let list = |k: &str| match r.get(k) {
                Some(Value::List(l)) => l.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                _ => Vec::new(),
            };
            BoardRow {
                kind: if r.get("kind").and_then(Value::as_str) == Some("table") { LookupKind::Table } else { LookupKind::Function },
                addr: hex(r.get("addr")),
                entry,
                state,
                dims: r.get("dims").and_then(Value::as_str).unwrap_or("").to_string(),
                conditions: list("conditions"),
                count: r.get("count").and_then(Value::as_i64).unwrap_or(0) as u64,
                sites: list("call_sites").join(" "),
            }
        })
        .collect()
}

/// The entry a ledger has at `addr` for `kind`.
pub fn ledger_entry(l: Option<&StrategyLedger>, kind: LookupKind, addr: u16) -> Option<String> {
    let l = l?;
    match kind {
        LookupKind::Table => l.tables.iter().find(|t| t.def.addr == addr).map(|t| format!("table.{}", t.id)),
        LookupKind::Function => l.functions.iter().find(|f| f.def.addr == addr).map(|f| format!("function.{}", f.id)),
    }
}

/// The board from the live run's lookup record: what has been read so far.
pub fn from_live(cursor: &TableCursor, ledger: Option<&StrategyLedger>) -> Vec<BoardRow> {
    let mut out = Vec::new();
    for (a, h) in cursor.tables() {
        let entry = ledger_entry(ledger, LookupKind::Table, a);
        let state = if entry.is_some() { RowState::Defined } else { RowState::Undefined };
        out.push(BoardRow { kind: LookupKind::Table, addr: Some(a), entry, state, dims: format!("{} cols", h.ncols), conditions: Vec::new(), count: h.count, sites: String::new() });
    }
    for (a, h) in cursor.functions() {
        let entry = ledger_entry(ledger, LookupKind::Function, a);
        let state = if entry.is_some() { RowState::Defined } else { RowState::Undefined };
        let dims = format!("{} pairs{}", if h.word { "word" } else { "byte" }, if h.x_signed { ", signed X" } else { "" });
        out.push(BoardRow { kind: LookupKind::Function, addr: Some(a), entry, state, dims, conditions: Vec::new(), count: h.count, sites: String::new() });
    }
    out
}

/// What the board needs of a draft, worked out once per change of the draft.
#[derive(Clone, Debug, Default)]
pub struct DraftView {
    pub generation: u64,
    /// ((kind, address), `kind.id`) of every table and curve entry.
    pub by_addr: Vec<((LookupKind, u16), String)>,
    /// (`kind.id`, new / changed / dropped).
    pub changes: Vec<(String, &'static str)>,
    pub problems: Vec<(String, String)>,
    pub diff: String,
}

impl DraftView {
    pub fn of(d: &Draft) -> DraftView {
        DraftView { generation: d.generation(), by_addr: d.lookup_entries(), changes: d.changes(), problems: d.problems(), diff: d.diff() }
    }

    pub fn entry_at(&self, kind: LookupKind, addr: u16) -> Option<&String> {
        self.by_addr.iter().find(|(k, _)| *k == (kind, addr)).map(|(_, e)| e)
    }
}

/// The board as the draft has it: a row the draft defines is Drafted (or Defined when the file
/// has it too); a row whose file entry the draft dropped is back in the queue.
pub fn mark_draft(rows: &mut [BoardRow], v: &DraftView) {
    for r in rows.iter_mut() {
        let Some(a) = r.addr else { continue };
        match v.entry_at(r.kind, a).cloned() {
            Some(e) => {
                let new = v.changes.iter().any(|(c, how)| *c == e && *how == "new");
                r.state = if new { RowState::Drafted } else { RowState::Defined };
                r.entry = Some(e);
            }
            None if r.state == RowState::Defined => {
                r.state = if r.count > 0 || !r.conditions.is_empty() { RowState::Undefined } else { RowState::Gated };
                r.entry = None;
            }
            None => {}
        }
    }
}

/// Rows the board shows first: the work queue, then drafted, then not reached, then defined;
/// by address within each.
pub fn sort(rows: &mut [BoardRow]) {
    rows.sort_by_key(|r| (r.state, r.addr.is_none(), r.addr, r.kind == LookupKind::Function));
}

/// (named, total): rows with an entry, of rows with an address.
pub fn progress(rows: &[BoardRow]) -> (usize, usize) {
    let with = rows.iter().filter(|r| r.addr.is_some());
    let total = with.clone().count();
    (with.filter(|r| r.entry.is_some()).count(), total)
}

/// A value typed in the define panel, in the file's syntax (`0.25`, `"° BTDC"`, `[1, 2]`,
/// `true`); a bare word that is not a number or boolean is taken as a string. Empty: remove.
pub fn parse_value(text: &str) -> Result<Option<T>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let parse = |s: &str| parse_toml(&format!("v = {s}\n")).ok().and_then(|tb| tb.get("v").cloned());
    if let Some(v) = parse(t) {
        return Ok(Some(v));
    }
    if !t.contains(['"', '[', ']', '{', '}', '\n']) {
        return Ok(Some(T::Str(t.to_string())));
    }
    Err(format!("Not a value: {t}"))
}

/// A value as the panel shows it (the file's syntax, one line).
pub fn show_value(v: &T) -> String {
    value_text(v).replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn census() -> Value {
        let m = |kv: Vec<(&str, Value)>| Value::Map(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        let row = |addr: Option<&str>, kind: &str, entry: Option<&str>, read: bool| {
            m(vec![
                ("addr", addr.map_or(Value::Null, |a| a.into())),
                ("kind", kind.into()),
                ("dims", "10 cols".into()),
                ("entry", entry.map_or(Value::Null, |e| e.into())),
                ("read", read.into()),
                ("conditions", Value::List(if read { vec!["idle".into()] } else { vec![] })),
                ("count", Value::Int(if read { 5 } else { 0 })),
                ("call_sites", Value::List(vec!["0x4F5B".into()])),
            ])
        };
        m(vec![(
            "rows",
            Value::List(vec![row(Some("0x9574"), "table", Some("table.spark_base"), true), row(Some("0x9700"), "table", None, true), row(Some("0x9800"), "function", None, false), row(None, "function", None, false)]),
        )])
    }

    #[test]
    fn census_rows_take_their_state() {
        let mut rows = from_census(&census());
        assert_eq!(rows.iter().map(|r| r.state).collect::<Vec<_>>(), [RowState::Defined, RowState::Undefined, RowState::Gated, RowState::Gated]);
        assert_eq!(progress(&rows), (1, 3));
        assert_eq!(rows[3].title(), "Curve at 0x4F5B");
        sort(&mut rows);
        assert_eq!(rows[0].addr, Some(0x9700), "the work queue first");
        assert_eq!(rows.last().unwrap().state, RowState::Defined);
    }

    #[test]
    fn a_draft_moves_rows() {
        let src = "research/09-calibrations/GUFB/ledger.toml";
        let b = eec_emu::ledger::BUILTIN.iter().find(|b| b.path == src).unwrap();
        let mut d = Draft::open(b.text, src, eec_emu::draft::resolve(src), b.signature.to_vec(), true).unwrap();
        d.define("table.t_9700", vec![("addr".into(), Some(T::Str("0x9700".into()))), ("label".into(), Some(T::Str("UNKNOWN".into())))], false).unwrap();
        let mut rows = from_census(&census());
        mark_draft(&mut rows, &DraftView::of(&d));
        assert_eq!(rows[1].state, RowState::Drafted);
        assert_eq!(rows[1].entry.as_deref(), Some("table.t_9700"));
        assert_eq!(rows[0].state, RowState::Defined, "the file's entry");
        assert_eq!(progress(&rows), (2, 3));
    }

    #[test]
    fn typed_values() {
        assert_eq!(parse_value("0.25").unwrap(), Some(T::Float(0.25)));
        assert_eq!(parse_value("4").unwrap(), Some(T::Int(4)));
        assert_eq!(parse_value("true").unwrap(), Some(T::Bool(true)));
        assert_eq!(parse_value("\"° BTDC\"").unwrap(), Some(T::Str("° BTDC".into())));
        assert_eq!(parse_value("spark").unwrap(), Some(T::Str("spark".into())));
        assert_eq!(parse_value("Idle spark, neutral").unwrap(), Some(T::Str("Idle spark, neutral".into())));
        assert_eq!(parse_value("  ").unwrap(), None);
        assert!(parse_value("[1, 2").is_err());
        assert_eq!(show_value(&parse_value("[[1, 2], [3, 4]]").unwrap().unwrap()), "[[1, 2], [3, 4]]");
    }

    /// HX3 proof: on T4J1, a table the run read, removed from the draft's text and typed back
    /// in with the preview on, leaves and rejoins the Hex window's tree, the region map that
    /// colours the hex view, and the definition Instruments shows, with no reload.
    #[test]
    fn typing_an_entry_shows_a_t4j1_table_in_tree_colours_and_instruments() {
        use crate::machine::{Machine, Rom};
        use std::path::PathBuf;
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations"));
        let Ok(rom) = Rom::from_path(root.join("roms/public/eec-iv/eecanalyzer/CZAW0/T4J1.BIN")) else { return };
        let reg = eec_emu::ledger::Registry::load_dir(&root).unwrap();
        let mut m = Machine::with_registry(reg);
        m.load(rom).unwrap();
        m.run(3 * eec_emu::periph::STATES_PER_SECOND, u64::MAX, || false);
        let ledger = m.ledger.expect("T4J1's ledger from the folder");
        let t = ledger.tables.iter().find(|t| m.cursor.get(t.def.addr).is_some()).expect("a defined table the run read");
        let (addr, entry) = (t.def.addr, format!("table.{}", t.id));
        let mut d = Draft::open_ledger(ledger).unwrap();
        let full = d.text();
        let at = full.find(&format!("[{entry}]")).unwrap();
        let end = at + full[at..].find("\n\n").unwrap() + 2;
        let without = format!("{}{}", &full[..at], &full[end..]);
        let shown = |m: &Machine| {
            let map = m.region_map().unwrap();
            let tree = m.naming_ledger().map(|l| crate::hexmodel::ledger_rows(l, &map, m.cpu.as_ref().unwrap())).unwrap_or_default();
            (tree.iter().any(|r| r.entry == entry), map.at(addr).entry.as_deref() == Some(entry.as_str()), m.definition.as_ref().is_some_and(|d| d.table_at(addr).is_some()))
        };
        // The file's ledger: in the tree and colours, not in Instruments (it declares no definition).
        assert_eq!(shown(&m), (true, true, false));
        d.set_text(&without).unwrap();
        m.set_preview(d.ledger().ok());
        assert_eq!(shown(&m), (false, false, false), "the text without the entry");
        d.set_text(&full).unwrap();
        m.set_preview(d.ledger().ok());
        assert_eq!(shown(&m), (true, true, true), "typed back: tree, colours and Instruments");
        assert!(d.changes().is_empty());
        // The preview off: as loaded.
        m.set_preview(None);
        assert_eq!(shown(&m), (true, true, false));
    }
}
