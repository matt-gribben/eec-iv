//! The live ledger editor's preview and "view selection as" (`docs/plans/analysis-workbench.md`
//! Part 5 §5.1, phase HX3).
//!
//! **Preview.** While `draft_preview` is on, the open draft (the last version of it that loaded)
//! names the loaded image in place of the verified ledger: the region map and everything on it,
//! `lookups`, `undefined`, `definition` and `lookup_details`. Only for an image of the draft's
//! strategy, and not for a member the draft marks `definition_differs` (F14). Gating stays with
//! the verified ledger: the capabilities, the profile, the phase, the codes and the calibration
//! editor's fields are the verified ledger's.
//!
//! **View as.** `view_as` shows bytes as a table, a curve or words, with a table's column count
//! guessed from the run, the code or the bytes ([`crate::visual`]). On an 8065 the range is in
//! one bank (`1:0x2182`).

use super::*;
use crate::program::{addr_of, bank_of, Loc};
use crate::visual::{self, CodeColumns};

/// At most this many bytes in one `view_as`.
pub const MAX_VIEW_BYTES: u32 = 4096;

/// How `view_as` shows bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    Table,
    Curve,
    Words,
}

impl ViewKind {
    pub const ALL: [ViewKind; 3] = [ViewKind::Table, ViewKind::Curve, ViewKind::Words];

    pub fn name(self) -> &'static str {
        match self {
            ViewKind::Table => "table",
            ViewKind::Curve => "curve",
            ViewKind::Words => "words",
        }
    }

    pub fn parse(s: &str) -> Option<ViewKind> {
        ViewKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// The draft as it last loaded, named for the preview.
#[derive(Debug)]
pub struct Preview {
    pub ledger: StrategyLedger,
    /// Every table and curve the draft has ([`StrategyLedger::preview_definition`]).
    pub definition: Definition,
}

/// The preview's state in the session.
#[derive(Debug, Default)]
pub(super) struct PreviewState {
    pub on: bool,
    /// The last version of the draft that loaded.
    pub preview: Option<Arc<Preview>>,
    /// The draft (file, generation) last looked at: a later edit is loaded again.
    pub seen: Option<(String, u64)>,
    /// Counts the preview's changes (a front end rebuilds what the naming feeds when it moves).
    pub generation: u64,
    /// The preview names the loaded image: worked out when the preview or the image changes
    /// (it hashes the image when the draft marks a member `definition_differs`).
    pub applies: bool,
}

/// A table's column count and where it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnGuess {
    /// The count used: the strongest source's.
    pub cols: Option<u16>,
    pub from: visual::From,
    /// The run's lookup record of a table here.
    pub run: Option<u16>,
    /// The code's lookup calls with this table's address and a constant count, or else the
    /// row strides of direct indexing ([`visual::indexed_columns`]).
    pub code: Vec<CodeColumns>,
    /// What the bytes alone suggest, with every width's score.
    pub bytes: visual::ByteGuess,
}

impl Session {
    /// Loads the draft again for the preview when it changed (a draft that does not load keeps
    /// the last preview that did); drops the preview when it is off or the draft is closed.
    pub(super) fn sync_preview(&mut self, image_changed: bool) {
        let Some(d) = self.draft.as_deref().filter(|_| self.preview.on) else {
            if self.preview.preview.take().is_some() {
                self.preview.generation += 1;
            }
            self.preview.seen = None;
            self.preview.applies = false;
            return;
        };
        let now = (d.source.clone(), d.generation());
        if self.preview.seen.as_ref() == Some(&now) && !image_changed {
            return;
        }
        if self.preview.seen.as_ref() != Some(&now) {
            if let Ok(l) = d.ledger() {
                let definition = l.preview_definition();
                self.preview.preview = Some(Arc::new(Preview { ledger: l, definition }));
            }
            self.preview.seen = Some(now);
        }
        self.preview.applies = match (self.preview.preview.as_deref(), self.loaded.as_ref()) {
            (Some(p), Some(l)) => {
                let img = &l.image;
                img.identity.key() == p.ledger.key && !p.ledger.marks_definition_differs(&img.bytes, &img.identity.calibration.to_string())
            }
            _ => false,
        };
        self.preview.generation += 1;
    }

    /// The draft's preview, while it is on and names the loaded image.
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.preview.as_deref().filter(|_| self.preview.applies && self.loaded.is_some())
    }

    /// Whether the preview is on (whether or not it names the loaded image).
    pub fn preview_on(&self) -> bool {
        self.preview.on
    }

    /// Moves whenever the preview changes: what [`Session::naming_ledger`] and
    /// [`Session::naming_definition`] give may have changed (for the loaded image, which a
    /// front end tracks itself).
    pub fn naming_generation(&self) -> u64 {
        self.preview.generation
    }

    /// The ledger that names the image's tables, curves and regions: the draft's while its
    /// preview applies, else the verified one.
    pub fn naming_ledger(&self) -> Option<&StrategyLedger> {
        match self.preview() {
            Some(p) => Some(&p.ledger),
            None => self.loaded.as_ref().and_then(|l| l.image.ledger.as_deref()),
        }
    }

    /// The definition that names lookups: the draft's while its preview applies, else the
    /// verified one (none where the verified ledger withholds it).
    pub fn naming_definition(&self) -> Option<&Definition> {
        match self.preview() {
            Some(p) => Some(&p.definition),
            None => self.loaded.as_ref().and_then(|l| l.image.definition.as_ref()),
        }
    }

    /// Whether table and curve entries are left out of lookup details: the verified ledger
    /// withholds its definition from the image and no preview names it.
    pub fn naming_withheld(&self) -> bool {
        self.preview().is_none() && self.loaded.as_ref().is_some_and(|l| l.image.definition_withheld)
    }

    pub(super) fn preview_value(&self) -> Value {
        let loads = self.draft.as_ref().map(|d| d.problems().is_empty());
        let p = self.preview.preview.as_deref();
        map([
            ("on", self.preview.on.into()),
            ("applies", self.preview().is_some().into()),
            ("loads", loads.into()),
            ("tables", p.map(|p| p.definition.tables.len()).into()),
            ("functions", p.map(|p| p.definition.functions.len()).into()),
        ])
    }

    /// `draft_text`: the draft becomes `text`.
    pub(super) fn draft_text(&mut self, text: &str) -> Response {
        let d = self.draft.as_mut().ok_or(authoring::NO_DRAFT)?;
        let changed = d.set_text(text)?;
        self.sync_preview(false);
        let d = self.draft_ref()?;
        let problems: Vec<Value> = d.check_text(&d.text()).iter().map(|p| map([("line", p.line.into()), ("field", p.field.clone().into()), ("reason", p.reason.clone().into())])).collect();
        let mut v = d.status();
        if let Value::Map(m) = &mut v {
            m.insert(0, ("sections_changed".into(), changed.into()));
            m.push(("lines".into(), Value::List(problems)));
            m.push(("preview".into(), self.preview_value()));
        }
        Ok(v)
    }

    /// `draft_preview`: on (needs a draft) or off.
    pub(super) fn draft_preview(&mut self, on: bool) -> Response {
        check(!on || self.draft.is_some(), || authoring::NO_DRAFT.into())?;
        self.preview.on = on;
        self.preview.seen = None;
        self.sync_preview(false);
        Ok(self.preview_value())
    }

    /// The column count of a table whose first byte is `lo`, with `bytes` its cells: from the
    /// run's lookup record, the code's lookup calls, else the bytes.
    pub fn column_guess(&self, lo: Addr, bytes: &[u8], signed: bool) -> Result<ColumnGuess, String> {
        let st = self.st();
        let prog = self.program()?;
        let at: Loc = match lo.bank {
            Some(b) if prog.banked => crate::program::loc_of(Some(b), lo.addr),
            _ => prog.data_at(lo.addr),
        };
        // The run's record of a table here, in the bank it was read in.
        let run = st.cursor.get(addr_of(at)).filter(|h| !prog.banked || addr_of(at) < 0x2000 || h.bank.is_none_or(|b| b == bank_of(at))).map(|h| h.ncols as u16);
        // The lookup calls with this table's address, then direct indexing of it.
        let mut code: Vec<CodeColumns> = visual::code_columns(&self.details_scope(), prog).into_iter().filter(|c| c.table == at).collect();
        if code.is_empty() {
            code = visual::indexed_columns(prog, at);
        }
        let bytes = visual::guess_from_bytes(bytes, signed);
        let (cols, from) = match (run, code.first(), bytes.cols) {
            (Some(c), _, _) => (Some(c), visual::From::Run),
            (None, Some(c), _) => (Some(c.cols), visual::From::Code),
            (None, None, Some(c)) => (Some(c), visual::From::Bytes),
            (None, None, None) => (None, visual::From::Flat),
        };
        Ok(ColumnGuess { cols, from, run, code, bytes })
    }

    /// `view_as`: `lo..=hi` (one bank) as a table, a curve or words.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn view_as(&self, lo: Addr, hi: Addr, view: ViewKind, cols: Option<u16>, signed: bool, word: bool, y_signed: bool) -> Response {
        let m = self.region_map()?;
        let (Some(l), Some(h)) = (m.loc(lo), m.loc(hi)) else { return Err(format!("{lo} or {hi} is outside the image")) };
        check(l <= h, || "lo must not be above hi".into())?;
        check(m.segment(l) == m.segment(h), || format!("{lo} and {hi} are in different banks"))?;
        check(h - l < MAX_VIEW_BYTES, || format!("view at most {MAX_VIEW_BYTES} bytes"))?;
        let bytes = crate::datainfo::bytes(&self.st().cpu.bus, m.banked(), l, h);
        let mut out: Vec<(&str, Value)> = vec![("lo", m.addr(l).to_string().into()), ("hi", m.addr(h).to_string().into()), ("as", view.name().into())];
        match view {
            ViewKind::Table => {
                let g = self.column_guess(m.addr(l), &bytes, signed)?;
                let c = cols.or(g.cols).unwrap_or(16);
                check((1..=255).contains(&c), || "cols must be 1-255".into())?;
                let rows = visual::as_table(&bytes, c, signed);
                let prog = self.program()?;
                let code = g.code.iter().map(|c| map([("cols", c.cols.into()), ("site", prog.addr(c.site).to_string().into())])).collect();
                let scores = g.bytes.scores.iter().map(|(c, s)| map([("cols", (*c).into()), ("score", ((s * 1000.0).round() / 1000.0).into())])).collect();
                let guess = map([
                    ("cols", g.cols.into()),
                    ("from", g.from.name().into()),
                    ("run", g.run.into()),
                    ("code", Value::List(code)),
                    ("bytes", g.bytes.cols.into()),
                    ("scores", Value::List(scores)),
                ]);
                out.extend([
                    ("cols", c.into()),
                    ("rows", rows.len().into()),
                    ("guess", guess),
                    ("cells", Value::List(rows.into_iter().map(|r| Value::List(r.into_iter().map(Value::from).collect())).collect())),
                ]);
            }
            ViewKind::Curve => {
                let pairs = visual::as_pairs(&bytes, word, signed, y_signed);
                out.push(("points", Value::List(pairs.into_iter().map(|(x, y)| Value::List(vec![x.into(), y.into()])).collect())));
            }
            ViewKind::Words => out.push(("words", Value::List(visual::as_words(&bytes, signed).into_iter().map(Value::from).collect()))),
        }
        Ok(map_vec(out))
    }
}
