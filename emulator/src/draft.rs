//! The ledger draft (analysis-workbench LW2, §4.3): a strategy ledger being written by commands.
//!
//! - A [`Draft`] is a ledger file and its edits ([`crate::ledger_edit::Edited`]): entries defined,
//!   changed or dropped, labels set and evidence attached. Each change is checked by loading the
//!   whole draft through [`StrategyLedger::parse`]: a change that adds a problem other than a
//!   missing key is refused, and the draft stays as it was. Missing keys are allowed while an
//!   entry is being written; the draft lists them, and it is written to its file only when it has
//!   no problem at all.
//! - **Label rules** (ledger-format §3, analysis-workbench §4.3): a label the draft raises to FACT
//!   (the entry's, or a field's) needs evidence on the entry of a kind that shows it: ROM bytes
//!   (`rom`), code (`listing`, `static`) or a run (`lookup`, `probe`, `dynamic`, `test`).
//!   `research` and `xdf` evidence supports INFERENCE only. A label the file already has is not
//!   re-judged. Evidence from a probe attached to a field makes that field FACT, for the reference
//!   member, whose image the probe ran on.
//! - Evidence from a probe, sweep or axis run keeps its command log (written with the ledger,
//!   in the `evidence/` folder beside the ledger file, and named relative to that folder) and
//!   the result as [`measure_summary`] writes it (`expect`), so `reverify` replays the log and
//!   compares.
//! - **Files:** a draft reads and writes only the ledger file it was opened on (the one the
//!   session loaded, or the one the user named) and the evidence logs beside it. Addresses are
//!   written as the ledger spells them: `1:0x47CE` on an 8065, `0x9574` on an 8061.
use crate::addr::Addr;
use crate::defs::Problem;
use crate::details::{Details, LookupKind};
use crate::ledger::StrategyLedger;
use crate::ledger_edit::{path_text, split_path, Desired, Doc, Edited};
use crate::session::Value;
use crate::toml::{parse_toml, Table, Value as T};
use std::path::{Path, PathBuf};

/// Evidence kinds that can make a claim FACT: ROM bytes, code, or a run.
pub const FACT_EVIDENCE: [&str; 7] = ["rom", "listing", "static", "lookup", "probe", "dynamic", "test"];

/// The entry kinds the draft writes (Form A sections with an id).
pub const ENTRY_KINDS: [&str; 8] = ["axis", "table", "function", "scalar", "flag", "ram", "relation", "members"];

/// An entry's fields as `define` takes them: each key with its value, `None` removing it.
pub type EntryFields = Vec<(String, Option<T>)>;

/// The folder evidence logs go in, beside the ledger file.
pub const EVIDENCE_DIR: &str = "evidence";

/// The signature file a ledger's `[identity] signature` names, beside the file (empty when none).
pub fn signature_beside(text: &str, file: &Path) -> Vec<u8> {
    let name = parse_toml(text).ok().and_then(|t| match t.get("identity") {
        Some(T::Table(i)) => i.get("signature").and_then(T::as_str).map(str::to_string),
        _ => None,
    });
    name.and_then(|n| crate::bounded::read_file_max(file.parent().unwrap_or(Path::new(".")).join(n)).ok()).unwrap_or_default()
}

/// How many folders above a ledger's own a relative evidence `log` is looked for.
const LOG_SEARCH_DEPTH: usize = 8;

/// An evidence `log` path as a file. An absolute path is itself. A relative one is relative to
/// the ledger file's folder (where the draft writes its logs, `evidence/...`); a log an older
/// ledger names relative to a folder above it (a research tree's root) is found in the nearest
/// folder above that has it, at most [`LOG_SEARCH_DEPTH`] up. When none has it, the path under
/// the ledger's folder.
pub fn resolve_log(ledger_file: &Path, p: &str) -> PathBuf {
    let path = Path::new(p);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let folder = ledger_file.parent().unwrap_or(Path::new("."));
    folder.ancestors().take(LOG_SEARCH_DEPTH + 1).map(|a| a.join(path)).find(|f| f.exists()).unwrap_or_else(|| folder.join(path))
}

/// An `addr` value as an address (`1:0x47CE`, `0x9574`).
fn addr_value(s: &str) -> Option<Addr> {
    Addr::parse(s).ok()
}

/// A command response's value as a TOML value (`null` has none).
pub fn toml_of(v: &Value) -> Option<T> {
    Some(match v {
        Value::Null => return None,
        Value::Bool(b) => T::Bool(*b),
        Value::Int(i) => T::Int(*i),
        Value::Num(f) => T::Float(*f),
        Value::Str(s) => T::Str(s.clone()),
        Value::List(l) => T::Array(l.iter().filter_map(toml_of).collect()),
        Value::Map(m) => T::Table(Table::inline_of(m.iter().filter_map(|(k, v)| toml_of(v).map(|t| (k.clone(), t))).collect())),
    })
}

/// A TOML value as a response value.
pub fn value_of(t: &T) -> Value {
    match t {
        T::Str(s) => Value::Str(s.clone()),
        T::Int(i) => Value::Int(*i),
        T::Float(f) => Value::Num(*f),
        T::Bool(b) => Value::Bool(*b),
        T::Array(a) => Value::List(a.iter().map(value_of).collect()),
        T::Table(tb) => Value::Map(tb.entries.iter().map(|e| (e.key.clone(), value_of(&e.value))).collect()),
    }
}

/// A number as results write it: up to 6 significant digits, no trailing zeros.
pub fn num_text(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return if x.is_finite() { "0".into() } else { x.to_string() };
    }
    let digits = (6 - 1 - x.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let s = format!("{x:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}

/// The result of a probe, sweep or axis run as evidence writes it, and `reverify` compares.
pub fn measure_summary(cmd: &str, v: &Value) -> String {
    let n = |x: Option<&Value>| x.and_then(Value::as_f64).map_or("-".into(), num_text);
    let list = |k: &str| match v.get(k) {
        Some(Value::List(l)) => l.clone(),
        _ => Vec::new(),
    };
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let parts: Vec<String> = match cmd {
        "probe" => list("watch").iter().map(|w| format!("{} {} -> {} ({})", s(w, "expr"), n(w.get("base")), n(w.get("changed")), n(w.get("delta")))).collect(),
        "sweep" => list("fits").iter().map(|f| format!("{}: slope {}, intercept {}, max residual {}", s(f, "expr"), n(f.get("slope")), n(f.get("intercept")), n(f.get("max_residual")))).collect(),
        "axis" => list("axes")
            .iter()
            .map(|a| {
                let b = match a.get("breakpoints") {
                    Some(Value::List(l)) => l.iter().map(|x| n(Some(x))).collect::<Vec<_>>().join(", "),
                    _ => "-".into(),
                };
                format!("{} from {}: [{b}]", s(a, "axis"), a.get("entry").and_then(Value::as_str).unwrap_or_else(|| a.get("normaliser").and_then(Value::as_str).unwrap_or("?")))
            })
            .collect(),
        _ => vec![format!("{cmd}")],
    };
    format!("{cmd}: {}", parts.join("; "))
}

/// A problem without its line (lines move as the draft changes).
/// A problem loading a ledger text, with the line it is on when the loader gives one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextProblem {
    pub line: Option<usize>,
    pub field: String,
    pub reason: String,
}

impl TextProblem {
    fn of(p: &Problem) -> TextProblem {
        let split = p.reason.split_once(": ").and_then(|(a, b)| a.strip_prefix("line ").and_then(|n| n.parse().ok()).map(|n| (n, b)));
        match split {
            Some((n, rest)) => TextProblem { line: Some(n), field: p.field.clone(), reason: rest.to_string() },
            None => TextProblem { line: None, field: p.field.clone(), reason: p.reason.clone() },
        }
    }
}

impl std::fmt::Display for TextProblem {
    /// `line 12: table.t_9574.name: missing`.
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if let Some(n) = self.line {
            write!(f, "line {n}: ")?;
        }
        write!(f, "{}: {}", self.field, self.reason)
    }
}

fn problem_key(p: &Problem) -> (String, String) {
    let r = p.reason.split_once(": ").filter(|(a, _)| a.starts_with("line ")).map_or(p.reason.as_str(), |(_, b)| b);
    (p.field.clone(), r.to_string())
}

fn is_missing(p: &(String, String)) -> bool {
    p.1.starts_with("missing")
}

fn str_of<'a>(keys: &'a [(String, T)], k: &str) -> Option<&'a str> {
    keys.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_str())
}

fn table_of<'a>(keys: &'a [(String, T)], k: &str) -> Option<&'a Table> {
    keys.iter().find(|(n, _)| n == k).and_then(|(_, v)| match v {
        T::Table(t) => Some(t),
        _ => None,
    })
}

fn set_key(keys: &mut Vec<(String, T)>, k: &str, v: Option<T>) {
    let at = keys.iter().position(|(n, _)| n == k);
    match (at, v) {
        (Some(i), Some(v)) => keys[i].1 = v,
        (None, Some(v)) => keys.push((k.to_string(), v)),
        (Some(i), None) => {
            keys.remove(i);
        }
        (None, None) => {}
    }
}

/// An entry path `kind.id`, checked.
pub fn entry_path(entry: &str) -> Result<Vec<String>, String> {
    let p = split_path(entry);
    let ok_id = |id: &str, dash: bool| {
        let mut c = id.chars();
        c.next().is_some_and(|f| f.is_ascii_lowercase()) && c.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_' || (dash && x == '-'))
    };
    match p.as_slice() {
        [k, id] if ENTRY_KINDS.contains(&k.as_str()) && ok_id(id, k == "members") => Ok(p),
        [k, _] if ENTRY_KINDS.contains(&k.as_str()) => Err(format!("'{entry}': an entry id is a lowercase letter then lowercase letters, digits and _ (ledger-format §2.1)")),
        _ => Err(format!("'{entry}' is not an entry: <kind>.<id> with kind one of {}", ENTRY_KINDS.join(", "))),
    }
}

/// A ledger being written.
#[derive(Clone, Debug)]
pub struct Draft {
    /// The ledger's source as the registry names it (repo-relative for a built-in one).
    pub source: String,
    /// The file `draft_write` writes by default.
    pub file: PathBuf,
    signature: Vec<u8>,
    edited: Edited,
    /// Evidence logs to write with the ledger: (path as the evidence names it, text).
    pub logs: Vec<(String, String)>,
    /// Counts the changes made (each edit and each write), so a viewer can cache what it shows.
    generation: u64,
}

impl Draft {
    /// A draft of the ledger `text`, read from `source` (`file` is where it is written).
    pub fn open(text: &str, source: &str, file: PathBuf, signature: Vec<u8>) -> Result<Draft, String> {
        let doc = Doc::parse(text)?;
        Ok(Draft { source: source.to_string(), file, signature, edited: Edited::new(doc), logs: Vec::new(), generation: 0 })
    }

    /// A draft of the strategy ledger file at `path` (its signature from the file
    /// `[identity] signature` names beside it). An extends ledger is drafted through its own
    /// file only once it stands alone; here it is refused.
    pub fn open_file(path: &Path) -> Result<Draft, String> {
        let text = crate::bounded::read_text_max(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if let Ok(tree) = parse_toml(&text) {
            if let Some(T::Table(i)) = tree.get("identity") {
                if let Some(p) = i.get("extends").and_then(T::as_str) {
                    return Err(format!("{} extends {p}: a draft writes a whole strategy ledger; open the parent's ledger.toml", path.display()));
                }
            }
        }
        let sig = signature_beside(&text, path);
        Draft::open(&text, &path.display().to_string(), path.to_path_buf(), sig)
    }

    /// A draft of a loaded ledger, from the file it was read from. An extends ledger (a ROM's
    /// own file beside it, ledger-format §4.21) holds no definitions, so the draft is of the
    /// strategy ledger it extends.
    pub fn open_ledger(l: &StrategyLedger) -> Result<Draft, String> {
        match l.extends.as_ref().map(|e| &e.parent) {
            None => Draft::open_file(Path::new(&l.source)),
            Some(crate::ledger::ParentState::Found(parent)) => Draft::open_file(Path::new(parent)),
            Some(crate::ledger::ParentState::Missing) => Err(format!("{} extends a strategy whose ledger is not in the library, so there is no file to write definitions to", l.source)),
        }
    }

    /// A path an evidence entry names, as a file ([`resolve_log`]).
    pub fn resolve(&self, p: &str) -> PathBuf {
        resolve_log(&self.file, p)
    }

    /// The draft as file text.
    pub fn text(&self) -> String {
        self.edited.render()
    }

    /// The draft loaded as a ledger.
    pub fn ledger(&self) -> Result<StrategyLedger, crate::defs::Refusal> {
        StrategyLedger::parse(&self.text(), &self.source, &self.signature)
    }

    /// Every problem loading `text` as this draft's file finds, with its line where the loader
    /// gives one (the live editor's console).
    pub fn check_text(&self, text: &str) -> Vec<TextProblem> {
        match StrategyLedger::parse(text, &self.source, &self.signature) {
            Ok(_) => Vec::new(),
            Err(r) => r.problems.iter().map(TextProblem::of).collect(),
        }
    }

    /// Every problem loading the draft finds, without lines.
    pub fn problems(&self) -> Vec<(String, String)> {
        Self::problems_of(&self.text(), &self.source, &self.signature)
    }

    fn problems_of(text: &str, source: &str, sig: &[u8]) -> Vec<(String, String)> {
        match StrategyLedger::parse(text, source, sig) {
            Ok(_) => Vec::new(),
            Err(r) => r.problems.iter().map(problem_key).collect(),
        }
    }

    /// The keys of an entry now, file order then added.
    pub fn entry(&self, entry: &str) -> Option<Vec<(String, T)>> {
        self.edited.current(&split_path(entry))
    }

    /// Changes made so far: what a viewer shows is the same while this is.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Every table and function entry with an address: ((kind, address), `kind.id`).
    pub fn lookup_entries(&self) -> Vec<((LookupKind, Addr), String)> {
        let mut out = Vec::new();
        for p in self.edited.paths() {
            let kind = match p.first().map(String::as_str) {
                Some("table") => LookupKind::Table,
                Some("function") => LookupKind::Function,
                _ => continue,
            };
            let Some(keys) = self.edited.current(&p) else { continue };
            if let Some(a) = str_of(&keys, "addr").and_then(addr_value) {
                out.push(((kind, a), path_text(&p)));
            }
        }
        out
    }

    /// The table or function entry at `at` (bank and address), if the draft has one.
    pub fn entry_at(&self, kind: LookupKind, at: Addr) -> Option<String> {
        let k = match kind {
            LookupKind::Table => "table",
            LookupKind::Function => "function",
        };
        self.edited
            .paths()
            .into_iter()
            .filter(|p| p.len() == 2 && p[0] == k)
            .find(|p| self.edited.current(p).is_some_and(|keys| str_of(&keys, "addr").and_then(addr_value) == Some(at)))
            .map(|p| path_text(&p))
    }

    /// The entries the draft changes (`kind.id`), and whether each is new, changed or dropped.
    pub fn changes(&self) -> Vec<(String, &'static str)> {
        self.edited
            .changed()
            .into_iter()
            .map(|p| {
                let how = match (self.edited.doc().keys(&p).is_some(), self.edited.current(&p).is_some()) {
                    (false, _) => "new",
                    (true, false) => "dropped",
                    (true, true) => "changed",
                };
                (path_text(&p), how)
            })
            .collect()
    }

    /// Makes the draft `text` (the live editor's whole file): every section whose keys differ
    /// from the file's is changed to the text's keys, sections the text lacks are dropped and
    /// new ones added. Nothing is refused for what does not load (the problems list it); a
    /// syntax error leaves the draft as it was. The draft still renders through the in-place
    /// writer, so untouched sections keep their bytes and changed keys take the file's
    /// alignment; comments typed inside a changed section are not kept. Gives the number of
    /// sections that now differ from the file.
    pub fn set_text(&mut self, text: &str) -> Result<usize, String> {
        let doc = Doc::parse(text)?;
        let mut next = Edited::new(self.edited.doc().clone());
        let paths = doc.paths();
        for p in &paths {
            next.set(p.clone(), Desired::Keys(doc.keys(p).unwrap_or_default()));
        }
        for p in self.edited.doc().paths() {
            if !paths.contains(&p) {
                next.set(p, Desired::Dropped);
            }
        }
        self.edited = next;
        self.generation += 1;
        Ok(self.edited.changed().len())
    }

    /// The changes as unified-diff hunks against the file.
    pub fn diff(&self) -> String {
        self.edited.diff(&self.source)
    }

    /// Applies one change, refused (and undone) when it adds a problem other than a missing key
    /// or breaks a label rule.
    fn commit(&mut self, path: Vec<String>, d: Desired) -> Result<(), String> {
        let before = self.problems();
        let saved = self.edited.clone();
        self.edited.set(path.clone(), d);
        let text = self.edited.render();
        if let Err(e) = parse_toml(&text) {
            self.edited = saved;
            return Err(format!("the draft would not parse: line {}: {}", e.line, e.msg));
        }
        let after = Self::problems_of(&text, &self.source, &self.signature);
        let new: Vec<String> = after.iter().filter(|p| !is_missing(p) && !before.contains(p)).map(|(f, r)| format!("{f}: {r}")).collect();
        if !new.is_empty() {
            self.edited = saved;
            return Err(format!("refused, the ledger would not load: {}", new.join("; ")));
        }
        if let Err(e) = self.label_rule(&path) {
            self.edited = saved;
            return Err(e);
        }
        self.generation += 1;
        Ok(())
    }

    /// FACT raised by the draft needs FACT-kind evidence on the entry.
    fn label_rule(&self, path: &[String]) -> Result<(), String> {
        let Some(keys) = self.edited.current(path) else { return Ok(()) };
        let orig = self.edited.doc().keys(path).unwrap_or_default();
        let fact_evidence = || match keys.iter().find(|(k, _)| k == "evidence").map(|(_, v)| v) {
            Some(T::Array(items)) => items.iter().any(|it| matches!(it, T::Table(t) if t.get("kind").and_then(T::as_str).is_some_and(|k| FACT_EVIDENCE.contains(&k)))),
            _ => false,
        };
        let entry = path_text(path);
        let need = |what: &str| {
            format!(
                "{entry}: {what} FACT needs evidence on the entry of kind {} (attach_evidence first); research and xdf evidence support INFERENCE",
                FACT_EVIDENCE.join(", ")
            )
        };
        if str_of(&keys, "label") == Some("FACT") && str_of(&orig, "label") != Some("FACT") && !fact_evidence() {
            return Err(need("the label"));
        }
        let field = |ks: &[(String, T)], f: &str| table_of(ks, "field_labels").and_then(|t| t.get(f)).and_then(T::as_str).map(str::to_string);
        if let Some(fl) = table_of(&keys, "field_labels") {
            for e in &fl.entries {
                if e.value.as_str() == Some("FACT") && field(&orig, &e.key).as_deref() != Some("FACT") && !fact_evidence() {
                    return Err(need(&format!("field label {}", e.key)));
                }
            }
        }
        Ok(())
    }

    /// Defines or changes `entry`: each field set (a `None` value removes the key). With
    /// `replace`, the entry is written afresh from `fields`.
    pub fn define(&mut self, entry: &str, fields: Vec<(String, Option<T>)>, replace: bool) -> Result<(), String> {
        let path = entry_path(entry)?;
        let mut keys = if replace { Vec::new() } else { self.edited.current(&path).unwrap_or_default() };
        for (k, v) in fields {
            if !crate::toml::is_bare_key(&k) {
                return Err(format!("'{k}' is not a key"));
            }
            set_key(&mut keys, &k, v);
        }
        if keys.is_empty() {
            return Err(format!("{entry}: no keys (drop_entry removes an entry)"));
        }
        self.commit(path, Desired::Keys(keys))
    }

    /// Sets the entry's label, or a field's (`label: None` removes a field's label).
    pub fn set_label(&mut self, entry: &str, field: Option<&str>, label: Option<&str>) -> Result<(), String> {
        let path = entry_path(entry)?;
        let mut keys = self.edited.current(&path).ok_or_else(|| format!("no entry {entry}"))?;
        match field {
            None => {
                let l = label.ok_or("an entry's label is FACT, INFERENCE or UNKNOWN")?;
                if !["FACT", "INFERENCE", "UNKNOWN"].contains(&l) {
                    return Err(format!("an entry's label is FACT, INFERENCE or UNKNOWN, not {l}"));
                }
                set_key(&mut keys, "label", Some(T::Str(l.into())));
            }
            Some(f) => {
                if let Some(l) = label {
                    if !["FACT", "INFERENCE"].contains(&l) {
                        return Err(format!("a field label is FACT or INFERENCE, not {l} (leave the label out to remove it; the entry's label then applies)"));
                    }
                }
                let mut fl: Vec<(String, T)> = table_of(&keys, "field_labels").map(|t| t.entries.iter().map(|e| (e.key.clone(), e.value.clone())).collect()).unwrap_or_default();
                set_key(&mut fl, f, label.map(|l| T::Str(l.into())));
                set_key(&mut keys, "field_labels", (!fl.is_empty()).then(|| T::Table(Table::inline_of(fl))));
            }
        }
        self.commit(path, Desired::Keys(keys))
    }

    /// Appends evidence to `entry` (keys `kind`, `src`, `label`, `log`, `result`, `expect`, in
    /// that order). With `field`, evidence of a FACT kind labels that field with the evidence's
    /// label. `log` is a file to write with the ledger: (path, text).
    pub fn attach(&mut self, entry: &str, evidence: Vec<(String, T)>, field: Option<&str>, log: Option<(String, String)>) -> Result<(), String> {
        let path = entry_path(entry)?;
        let mut keys = self.edited.current(&path).ok_or_else(|| format!("no entry {entry}"))?;
        let order = ["kind", "src", "label", "log", "result", "expect"];
        let mut ev: Vec<(String, T)> = evidence;
        ev.sort_by_key(|(k, _)| order.iter().position(|o| o == k).unwrap_or(order.len()));
        let kind = str_of(&ev, "kind").unwrap_or("").to_string();
        let label = str_of(&ev, "label").map(str::to_string);
        let mut items = match keys.iter().find(|(k, _)| k == "evidence").map(|(_, v)| v.clone()) {
            Some(T::Array(a)) => a,
            Some(_) => return Err(format!("{entry}.evidence is not an array")),
            None => Vec::new(),
        };
        items.push(T::Table(Table::inline_of(ev)));
        set_key(&mut keys, "evidence", Some(T::Array(items)));
        if let Some(f) = field {
            if !keys.iter().any(|(k, _)| k == f) {
                return Err(format!("{entry} has no key {f} to label"));
            }
            if FACT_EVIDENCE.contains(&kind.as_str()) {
                let l = label.unwrap_or_else(|| "FACT".into());
                if l != "UNKNOWN" {
                    let mut fl: Vec<(String, T)> = table_of(&keys, "field_labels").map(|t| t.entries.iter().map(|e| (e.key.clone(), e.value.clone())).collect()).unwrap_or_default();
                    set_key(&mut fl, f, Some(T::Str(l)));
                    set_key(&mut keys, "field_labels", Some(T::Table(Table::inline_of(fl))));
                }
            }
        }
        self.commit(path, Desired::Keys(keys))?;
        if let Some(l) = log {
            self.logs.retain(|(p, _)| *p != l.0);
            self.logs.push(l);
        }
        Ok(())
    }

    /// Removes an entry.
    pub fn drop_entry(&mut self, entry: &str) -> Result<(), String> {
        let path = entry_path(entry)?;
        if self.edited.current(&path).is_none() {
            return Err(format!("no entry {entry}"));
        }
        self.commit(path, Desired::Dropped)
    }

    /// Writes the draft to `to` (default its file) and its evidence logs beside the ledger file
    /// it was opened on; the draft then starts afresh from what was written. Refused while it
    /// has problems.
    pub fn write(&mut self, to: Option<&Path>) -> Result<Vec<String>, String> {
        let problems = self.problems();
        if !problems.is_empty() {
            let list: Vec<String> = problems.iter().take(12).map(|(f, r)| format!("{f}: {r}")).collect();
            return Err(format!("the draft has {} problem(s), so it is not written: {}", problems.len(), list.join("; ")));
        }
        let text = self.text();
        let file = to.map_or_else(|| self.file.clone(), Path::to_path_buf);
        std::fs::write(&file, &text).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        let mut written = vec![file.display().to_string()];
        for (p, t) in &self.logs {
            let f = self.resolve(p);
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
            }
            std::fs::write(&f, t).map_err(|e| format!("cannot write {}: {e}", f.display()))?;
            written.push(f.display().to_string());
        }
        self.edited = Edited::new(Doc::parse(&text)?);
        self.logs.clear();
        self.file = file;
        self.generation += 1;
        Ok(written)
    }

    /// The status: source, file, changed entries, problems, logs pending.
    pub fn status(&self) -> Value {
        let problems = self.problems();
        let m = |kv: Vec<(&str, Value)>| Value::Map(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        m(vec![
            ("source", self.source.clone().into()),
            ("file", self.file.display().to_string().into()),
            ("changes", Value::List(self.changes().into_iter().map(|(e, how)| m(vec![("entry", e.into()), ("change", how.into())])).collect())),
            ("valid", problems.is_empty().into()),
            ("missing", problems.iter().filter(|p| is_missing(p)).count().into()),
            ("problems", Value::List(problems.iter().map(|(f, r)| m(vec![("field", f.clone().into()), ("reason", r.clone().into())])).collect())),
            ("logs", Value::List(self.logs.iter().map(|(p, _)| p.clone().into()).collect())),
        ])
    }

    /// A log path for evidence on `entry` that neither the disk nor the draft has yet:
    /// `evidence/<kind>-<id>-<n>.jsonl`, relative to the ledger file's folder.
    pub fn new_log_path(&self, entry: &str) -> String {
        let stem = entry.replace('.', "-");
        (1..)
            .map(|n| format!("{EVIDENCE_DIR}/{stem}-{n}.jsonl"))
            .find(|p| !self.resolve(p).exists() && !self.logs.iter().any(|(q, _)| q == p))
            .expect("unbounded")
    }
}

/// The entries `define_lookup` writes for a lookup the run recorded: the table or curve with its
/// address and the layout the record gives (labelled FACT by its `lookup` evidence), everything
/// else left for the author; a table's two axes are entries with no values yet. `calls` are the
/// call sites the run returned to, as the program database spells them (`8:0xC71C` on an 8065).
pub fn lookup_entries(d: &Details, id: &str, calls: &[String]) -> Vec<(String, EntryFields)> {
    let s = |x: &str| Some(T::Str(x.to_string()));
    let at = Addr { bank: d.bank, addr: d.addr };
    let calls = if calls.is_empty() { "none recorded".to_string() } else { calls.join(" ") };
    let src = match d.kind {
        LookupKind::Table => format!(
            "lookup record: {} columns, {}, {} reads; called from {calls}; image {}, calibration {}",
            d.cols.map_or("?".into(), |c| c.to_string()),
            d.rows_seen.map_or_else(|| "no rows read".into(), |r| format!("rows 0-{} read", r.saturating_sub(1))),
            d.count,
            d.image,
            d.calibration
        ),
        LookupKind::Function => format!(
            "lookup record: {} pairs, input {}, output {}, {} reads; called from {calls}; image {}, calibration {}",
            if d.word == Some(true) { "word" } else { "byte" },
            if d.x_signed == Some(true) { "signed" } else { "unsigned" },
            match d.y_signed {
                Some(true) => "signed",
                Some(false) => "unsigned",
                None => "sign not seen",
            },
            d.count,
            d.image,
            d.calibration
        ),
    };
    let evidence = Some(T::Array(vec![T::Table(Table::inline_of(vec![("kind".into(), T::Str("lookup".into())), ("src".into(), T::Str(src.clone())), ("label".into(), T::Str("FACT".into()))]))]));
    let fl = |keys: &[&str]| Some(T::Table(Table::inline_of(keys.iter().map(|k| (k.to_string(), T::Str("FACT".into()))).collect())));
    let addr = s(&at.to_string());
    match d.kind {
        LookupKind::Table => {
            let axis = |what: &str| (format!("axis.{id}_{what}"), vec![("label".to_string(), s("UNKNOWN")), ("src".to_string(), s(&format!("the {what} axis of table.{id}: breakpoints not traced yet")))]);
            vec![
                axis("rows"),
                axis("cols"),
                (
                    format!("table.{id}"),
                    vec![
                        ("addr".into(), addr),
                        ("rows".into(), s(&format!("{id}_rows"))),
                        ("cols".into(), s(&format!("{id}_cols"))),
                        ("label".into(), s("UNKNOWN")),
                        ("field_labels".into(), fl(&["addr"])),
                        ("src".into(), s(&src)),
                        ("evidence".into(), evidence),
                    ],
                ),
            ]
        }
        LookupKind::Function => {
            let pairs = T::Array(d.cells.iter().map(|p| T::Array(p.iter().map(|&x| T::Int(x as i64)).collect())).collect());
            let mut keys = vec![
                ("addr".to_string(), addr),
                ("width".into(), s(if d.word == Some(true) { "word" } else { "byte" })),
                ("x_signed".into(), Some(T::Bool(d.x_signed == Some(true)))),
            ];
            let mut facts = vec!["addr", "width", "x_signed", "reference"];
            if let Some(y) = d.y_signed {
                keys.push(("y_signed".into(), Some(T::Bool(y))));
                facts.push("y_signed");
            }
            keys.extend([("reference".into(), Some(pairs)), ("label".into(), s("UNKNOWN")), ("field_labels".into(), fl(&facts)), ("src".into(), s(&src)), ("evidence".into(), evidence)]);
            vec![(format!("function.{id}"), keys)]
        }
    }
}

/// The id a tool-discovered entry gets (ledger-format §2.1): kind initial and address (an 8065's
/// data bank is not in the id; RUTH's ledger names `1:0x2A20` `t_2a20`).
pub fn default_id(kind: LookupKind, addr: u16) -> String {
    match kind {
        LookupKind::Table => format!("t_{addr:04x}"),
        LookupKind::Function => format!("f_{addr:04x}"),
    }
}

// ------------------------------------------------------------------------------ reverify

/// One check `reverify` made.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub entry: String,
    pub check: &'static str,
    pub ok: bool,
    pub detail: String,
}

/// The checks that need only the reference member's image: its size and hash, every function's
/// `reference` pairs as `read_function` reads them, every scalar's and flag's `reference` bytes,
/// and every table inside the image.
pub fn image_checks(l: &StrategyLedger, image: &[u8], bus: &crate::bus::Bus, rom_start: u16) -> Vec<Check> {
    let banked = bus.x65.is_some();
    use crate::tables::{read_function, Width};
    let mut out = Vec::new();
    let mut push = |entry: String, check: &'static str, ok: bool, detail: String| out.push(Check { entry, check, ok, detail });
    let m = &l.members[l.reference];
    let size_ok = image.len() as u64 == m.size;
    push(format!("members.{}", m.id), "size", size_ok, format!("{} bytes, the ledger says {}", image.len(), m.size));
    if let Some(h) = &m.sha256 {
        let got = crate::sha256::hex(image);
        push(format!("members.{}", m.id), "sha256", got == *h, if got == *h { "matches".into() } else { format!("image {got}") });
    }
    // A banked location's bytes in its bank (aligned words); an unbanked one as the CPU reads it.
    let word = |bank: Option<u8>, a: u16, w: Width| match (bank, w) {
        (None, Width::Byte) => bus.peek8(a) as u16,
        (None, Width::Word) => bus.peek16(a),
        (Some(_), Width::Byte) => bus.peek_at(Addr { bank, addr: a }) as u16,
        (Some(_), Width::Word) => u16::from_le_bytes([bus.peek_at(Addr { bank, addr: a }), bus.peek_at(Addr { bank, addr: a.wrapping_add(1) })]),
    };
    let end = if banked { 0x1_0000 } else { rom_start as usize + image.len() };
    for f in &l.functions {
        let Some(r) = &f.reference else { continue };
        let step = if f.def.width == Width::Byte { 2 } else { 4 };
        let b = f.def.bank;
        let got: Vec<(u16, u16)> = (0..r.len() as u16).map(|i| (word(b, f.def.addr + i * step, f.def.width), word(b, f.def.addr + i * step + step / 2, f.def.width))).collect();
        let rf = read_function(bus, Addr { bank: b, addr: f.def.addr }, f.def.width, f.def.x_signed, f.def.y_signed);
        let ok = got == *r && rf.len() == r.len();
        let detail = if got != *r {
            let i = got.iter().zip(r).position(|(a, b)| a != b).unwrap_or(0);
            format!("pair {i}: image {:?}, ledger {:?}", got[i], r[i])
        } else if rf.len() != r.len() {
            format!("the lookup reads {} pairs, the ledger lists {}", rf.len(), r.len())
        } else {
            format!("{} pairs", r.len())
        };
        push(format!("function.{}", f.id), "reference", ok, detail);
    }
    for s in &l.scalars {
        let (Some(r), Some(a), Some(w)) = (&s.reference, s.addr, s.width) else { continue };
        let size = if w == Width::Byte { 1 } else { 2 };
        let got: Vec<i64> = (0..s.count as u16).map(|i| word(s.bank, a + i * size, w) as i64).collect();
        push(format!("scalar.{}", s.id), "reference", got == *r, if got == *r { format!("{} value(s)", r.len()) } else { format!("image {got:?}, ledger {r:?}") });
    }
    for fl in &l.flags {
        let Some(r) = fl.reference else { continue };
        let got = word(fl.bank, fl.addr, Width::Byte) as u8 >> fl.bit & 1;
        push(format!("flag.{}", fl.id), "reference", got == r, format!("bit {} is {got}", fl.bit));
    }
    for t in &l.tables {
        let n = t.def.rows.labels.len() * t.def.cols.labels.len();
        let last = t.def.addr as usize + n.max(1) - 1;
        let ok = (t.def.addr as usize) >= rom_start as usize && last < end;
        let at = Addr { bank: t.def.bank, addr: t.def.addr };
        push(format!("table.{}", t.id), "inside", ok, format!("{at}..0x{last:04X}"));
    }
    out
}
