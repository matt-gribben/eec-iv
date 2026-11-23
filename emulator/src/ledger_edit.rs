//! In-place ledger editing (analysis-workbench LW2, §4.3): a ledger file as text with an overlay of
//! edited sections, rendered so that what was not changed keeps its bytes.
//!
//! - [`Doc`] is the file split into a preamble and sections. A section owns its header, the
//!   comment lines directly above it (no blank line between), its keys with the lines each spans
//!   (multi-line arrays included), and everything up to the next section's comments.
//! - [`Edited`] holds, per touched section, the keys it should have (or that it is dropped).
//!   Rendering walks the original lines: a key whose value is unchanged keeps its original
//!   lines, comments and alignment; a changed key keeps its `key   = ` prefix and gets the new
//!   value; a removed key loses its lines; a new key goes where the kind's key order puts it,
//!   aligned with its neighbours. A new section goes after the last section of its kind (or where
//!   the ledger's section order puts the kind), its keys aligned to the longest.
//! - So a section dropped and defined again with the same keys renders exactly as it was, and a
//!   key changed and changed back does too.
use crate::toml::{key_text, same_value, statements, value_text, Statement, Value};

/// The order of sections in a ledger (ledger-format §4, §14), by the first part of the header.
pub const SECTION_ORDER: [&str; 21] = [
    "identity", "members", "sources", "application", "features", "catalogue", "axis", "table", "function", "scalar", "flag", "ram", "relation", "signals",
    "profile", "readings", "self_test", "bench", "plant", "phase", "dcl",
];

/// The order keys are written in, per entry kind (ledger-format §4.4-4.10, as the GUFB file has
/// them). Keys a kind does not list go after these and before the Form A keys.
pub fn key_order(kind: &str) -> &'static [&'static str] {
    match kind {
        "axis" => &["name", "unit", "values", "source"],
        "table" => &["addr", "name", "group", "signed", "scale", "unit", "decimals", "rows", "cols", "used_when", "xdf_title"],
        "function" => &[
            "addr", "name", "group", "width", "x_signed", "y_signed", "x_name", "x_scale", "x_unit", "y_scale", "y_unit", "y_decimals", "definition", "role", "axes", "x_si",
            "y_si", "reference", "xdf_title",
        ],
        "scalar" => &["name", "value", "addr", "raw", "region", "width", "signed", "count", "scale", "unit", "reference", "xdf_title"],
        "flag" => &["name", "addr", "bit", "reference", "xdf_title"],
        "ram" => &["name", "sum", "addr", "width", "bit", "signed", "flag", "count", "scale", "unit"],
        "relation" => &["kind", "tables", "a", "b", "weight", "full"],
        "members" => &["catch", "image", "size", "sha256", "calibration", "fingerprint", "definition_checked"],
        _ => &[],
    }
}

/// The Form A keys, last, in this order.
pub const META_ORDER: [&str; 6] = ["label", "field_labels", "src", "conflict", "note", "evidence"];

fn key_rank(kind: &str, key: &str) -> usize {
    let order = key_order(kind);
    if let Some(i) = order.iter().position(|k| *k == key) {
        return i;
    }
    match META_ORDER.iter().position(|k| *k == key) {
        Some(i) => 1000 + i,
        None => 999,
    }
}

fn section_rank(kind: &str) -> usize {
    SECTION_ORDER.iter().position(|k| *k == kind).unwrap_or(SECTION_ORDER.len())
}

/// A section path as a header writes it: `table.spark_base`, `members."8:2155"`.
pub fn path_text(path: &[String]) -> String {
    path.iter().map(|p| key_text(p)).collect::<Vec<_>>().join(".")
}

/// A path written `a.b` (no quoting) split into its parts.
pub fn split_path(s: &str) -> Vec<String> {
    s.split('.').map(str::to_string).collect()
}

#[derive(Clone, Debug)]
struct KeySpan {
    key: String,
    value: Value,
    /// 0-based, inclusive.
    first: usize,
    last: usize,
}

#[derive(Clone, Debug)]
struct Section {
    path: Vec<String>,
    /// First line: the attached comment block, or the header.
    start: usize,
    header: usize,
    /// One past the last line (the next section's start, or the end of the file).
    end: usize,
    keys: Vec<KeySpan>,
}

/// A ledger file split into sections.
#[derive(Clone, Debug)]
pub struct Doc {
    lines: Vec<String>,
    final_newline: bool,
    sections: Vec<Section>,
}

impl Doc {
    pub fn parse(text: &str) -> Result<Doc, String> {
        let st = statements(text).map_err(|e| format!("line {}: {}", e.line, e.msg))?;
        let final_newline = text.ends_with('\n');
        let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        if final_newline {
            lines.pop();
        }
        let mut sections: Vec<Section> = Vec::new();
        for s in st {
            match s {
                Statement::Header { path, line } => {
                    let header = line - 1;
                    // The comment block directly above.
                    let floor = sections.last().map_or(0, |p: &Section| p.keys.last().map_or(p.header + 1, |k| k.last + 1));
                    let mut start = header;
                    while start > floor && lines[start - 1].trim_start().starts_with('#') {
                        start -= 1;
                    }
                    if let Some(p) = sections.last_mut() {
                        p.end = start;
                    }
                    sections.push(Section { path, start, header, end: lines.len(), keys: Vec::new() });
                }
                Statement::Key { key, value, first, last, .. } => {
                    if let Some(sec) = sections.last_mut() {
                        sec.keys.push(KeySpan { key, value, first: first - 1, last: last - 1 });
                    }
                }
            }
        }
        Ok(Doc { lines, final_newline, sections })
    }

    fn find(&self, path: &[String]) -> Option<&Section> {
        self.sections.iter().find(|s| s.path == path)
    }

    /// The keys of the section at `path`, as the file has them.
    pub fn keys(&self, path: &[String]) -> Option<Vec<(String, Value)>> {
        self.find(path).map(|s| s.keys.iter().map(|k| (k.key.clone(), k.value.clone())).collect())
    }

    /// Every section path, in file order.
    pub fn paths(&self) -> Vec<Vec<String>> {
        self.sections.iter().map(|s| s.path.clone()).collect()
    }

    /// The original text of a section (its comment block, header and body).
    pub fn section_text(&self, path: &[String]) -> Option<String> {
        self.find(path).map(|s| self.lines[s.start..s.end].join("\n"))
    }
}

/// What a touched section should hold.
#[derive(Clone, Debug, PartialEq)]
pub enum Desired {
    Dropped,
    Keys(Vec<(String, Value)>),
}

/// A rendered block: a section (or the preamble), the original lines it came from and the
/// output lines it went to (0-based, end exclusive).
#[derive(Clone, Debug)]
struct Block {
    path: Option<Vec<String>>,
    orig: (usize, usize),
    out: (usize, usize),
}

/// A ledger file with edited sections.
#[derive(Clone, Debug)]
pub struct Edited {
    doc: Doc,
    /// In the order they were first touched (new sections render in this order).
    edits: Vec<(Vec<String>, Desired)>,
}

impl Edited {
    pub fn new(doc: Doc) -> Edited {
        Edited { doc, edits: Vec::new() }
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// The keys the section has now (edited or as in the file); `None` when it does not exist.
    pub fn current(&self, path: &[String]) -> Option<Vec<(String, Value)>> {
        match self.edits.iter().find(|(p, _)| p == path) {
            Some((_, Desired::Dropped)) => None,
            Some((_, Desired::Keys(k))) => Some(k.clone()),
            None => self.doc.keys(path),
        }
    }

    /// Every section path that exists now, file sections in file order then new ones.
    pub fn paths(&self) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = self.doc.paths().into_iter().filter(|p| self.current(p).is_some()).collect();
        for (p, d) in &self.edits {
            if matches!(d, Desired::Keys(_)) && self.doc.find(p).is_none() {
                out.push(p.clone());
            }
        }
        out
    }

    pub fn set(&mut self, path: Vec<String>, d: Desired) {
        // Back to what the file has: no edit.
        let unchanged = match (&d, self.doc.keys(&path)) {
            (Desired::Keys(k), Some(o)) => k.len() == o.len() && o.iter().all(|(ok, ov)| k.iter().any(|(nk, nv)| nk == ok && same_value(nv, ov))),
            (Desired::Dropped, None) => true,
            _ => false,
        };
        match self.edits.iter().position(|(p, _)| *p == path) {
            Some(i) if unchanged => {
                self.edits.remove(i);
            }
            Some(i) => self.edits[i].1 = d,
            None if unchanged => {}
            None => self.edits.push((path, d)),
        }
    }

    /// Sections whose text differs from the file's (`true` when dropped or new).
    pub fn changed(&self) -> Vec<Vec<String>> {
        let (out_lines, blocks) = self.render_blocks();
        let mut v = Vec::new();
        for (p, _) in &self.edits {
            let orig = self.doc.find(p).map(|s| &self.doc.lines[s.start..s.end]);
            let now = blocks.iter().find(|b| b.path.as_ref() == Some(p)).map(|b| &out_lines[b.out.0..b.out.1]);
            if orig != now {
                v.push(p.clone());
            }
        }
        v
    }

    pub fn render(&self) -> String {
        let (lines, final_newline) = self.render_lines();
        let mut s = lines.join("\n");
        if final_newline {
            s.push('\n');
        }
        s
    }

    fn render_lines(&self) -> (Vec<String>, bool) {
        let (lines, _) = self.render_blocks();
        (lines, self.doc.final_newline)
    }

    fn desired(&self, path: &[String]) -> Option<&Desired> {
        self.edits.iter().find(|(p, _)| p == path).map(|(_, d)| d)
    }

    /// Where a new section goes: after the last file section of its kind, else before the first
    /// file section of a later kind, else at the end. Returns (section index, after).
    fn anchor(&self, path: &[String]) -> Option<(usize, bool)> {
        let kind = path[0].as_str();
        if let Some(i) = self.doc.sections.iter().rposition(|s| s.path[0] == kind) {
            return Some((i, true));
        }
        let r = section_rank(kind);
        self.doc.sections.iter().position(|s| section_rank(&s.path[0]) > r).map(|i| (i, false))
    }

    fn render_blocks(&self) -> (Vec<String>, Vec<Block>) {
        let d = &self.doc;
        let mut out: Vec<String> = Vec::new();
        let mut blocks = Vec::new();
        let new: Vec<(&Vec<String>, &Vec<(String, Value)>)> = self
            .edits
            .iter()
            .filter(|(p, _)| d.find(p).is_none())
            .filter_map(|(p, x)| match x {
                Desired::Keys(k) => Some((p, k)),
                Desired::Dropped => None,
            })
            .collect();
        let anchors: Vec<Option<(usize, bool)>> = new.iter().map(|(p, _)| self.anchor(p)).collect();
        let emit_new = |out: &mut Vec<String>, blocks: &mut Vec<Block>, which: &dyn Fn(Option<(usize, bool)>) -> bool| {
            for (i, (p, keys)) in new.iter().enumerate() {
                if !which(anchors[i]) {
                    continue;
                }
                if out.last().is_some_and(|l| !l.trim().is_empty()) {
                    out.push(String::new());
                }
                let a = out.len();
                out.extend(new_section(p, keys));
                out.push(String::new());
                blocks.push(Block { path: Some((*p).clone()), orig: (0, 0), out: (a, out.len()) });
            }
        };
        let pre_end = d.sections.first().map_or(d.lines.len(), |s| s.start);
        out.extend(d.lines[..pre_end].iter().cloned());
        blocks.push(Block { path: None, orig: (0, pre_end), out: (0, out.len()) });
        for (si, s) in d.sections.iter().enumerate() {
            emit_new(&mut out, &mut blocks, &|a| a == Some((si, false)));
            let a = out.len();
            match self.desired(&s.path) {
                None => out.extend(d.lines[s.start..s.end].iter().cloned()),
                Some(Desired::Dropped) => {}
                Some(Desired::Keys(keys)) => out.extend(self.edited_section(s, keys)),
            }
            blocks.push(Block { path: Some(s.path.clone()), orig: (s.start, s.end), out: (a, out.len()) });
            emit_new(&mut out, &mut blocks, &|a| a == Some((si, true)));
        }
        emit_new(&mut out, &mut blocks, &|a| a.is_none());
        // No blank lines at the end unless the file had them.
        let had = d.lines.iter().rev().take_while(|l| l.trim().is_empty()).count();
        while out.iter().rev().take_while(|l| l.trim().is_empty()).count() > had {
            out.pop();
        }
        for b in &mut blocks {
            b.out.1 = b.out.1.min(out.len());
            b.out.0 = b.out.0.min(b.out.1);
        }
        (out, blocks)
    }

    /// A file section with its keys edited.
    fn edited_section(&self, s: &Section, keys: &[(String, Value)]) -> Vec<String> {
        let d = &self.doc;
        let kind = s.path[0].as_str();
        let mut out: Vec<String> = d.lines[s.start..=s.header].to_vec();
        let kept: Vec<&KeySpan> = s.keys.iter().filter(|k| keys.iter().any(|(n, _)| *n == k.key)).collect();
        // New keys, each placed after the last kept key that ranks at or before it (so before the
        // first kept key when none does).
        let mut added: Vec<(usize, &String, &Value)> = keys
            .iter()
            .filter(|(n, _)| !s.keys.iter().any(|k| k.key == *n))
            .map(|(n, v)| (kept.iter().rposition(|k| key_rank(kind, &k.key) <= key_rank(kind, n)).map_or(0, |i| i + 1), n, v))
            .collect();
        added.sort_by_key(|(slot, n, _)| (*slot, key_rank(kind, n)));
        let width = |near: Option<&KeySpan>| near.and_then(|k| d.lines[k.first].find('=')).unwrap_or(0);
        let push_added = |out: &mut Vec<String>, slot: usize| {
            for (sl, n, v) in &added {
                if *sl == slot {
                    let near = kept.get(slot).or_else(|| slot.checked_sub(1).and_then(|i| kept.get(i))).copied();
                    out.extend(key_lines(n, v, width(near)));
                }
            }
        };
        let body_end = s.keys.last().map_or(s.header + 1, |k| k.last + 1);
        let mut i = s.header + 1;
        let mut slot = 0;
        while i < s.end {
            if i == body_end {
                push_added(&mut out, kept.len());
                slot = usize::MAX;
            }
            if let Some(k) = s.keys.iter().find(|k| k.first == i) {
                if let Some((_, v)) = keys.iter().find(|(n, _)| *n == k.key) {
                    push_added(&mut out, slot);
                    slot += 1;
                    if same_value(v, &k.value) {
                        out.extend(d.lines[k.first..=k.last].iter().cloned());
                    } else {
                        let first = &d.lines[k.first];
                        let eq = first.find('=').unwrap_or(first.len());
                        let after = first[eq + 1..].len() - first[eq + 1..].trim_start().len();
                        let prefix = &first[..eq + 1 + after];
                        let text = value_text(v);
                        let mut it = text.split('\n');
                        out.push(format!("{prefix}{}", it.next().unwrap_or("")));
                        out.extend(it.map(str::to_string));
                    }
                }
                i = k.last + 1;
                continue;
            }
            out.push(d.lines[i].clone());
            i += 1;
        }
        if body_end >= s.end {
            push_added(&mut out, kept.len());
        }
        out
    }

    /// The changes as unified-diff hunks, one per changed section, with the file's line numbers.
    pub fn diff(&self, name: &str) -> String {
        let (lines, blocks) = self.render_blocks();
        let changed = self.changed();
        if changed.is_empty() {
            return String::new();
        }
        let mut t = format!("--- {name}\n+++ {name} (draft)\n");
        for b in blocks.iter().filter(|b| b.path.as_ref().is_some_and(|p| changed.contains(p))) {
            let old: &[String] = &self.doc.lines[b.orig.0..b.orig.1];
            let new: &[String] = &lines[b.out.0..b.out.1];
            t.push_str(&hunk(old, new, b.orig.0, b.out.0));
        }
        t
    }
}

/// The hunks between a section's old and new lines (a line LCS; sections are short), each change
/// with one line of context, changes two or fewer lines apart merged.
fn hunk(old: &[String], new: &[String], old_at: usize, new_at: usize) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum Op {
        Same,
        Del,
        Ins,
    }
    let (n, m) = (old.len(), new.len());
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i] == new[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let mut ops = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && old[i] == new[j] {
            ops.push((Op::Same, i, j));
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            ops.push((Op::Ins, i, j));
            j += 1;
        } else {
            ops.push((Op::Del, i, j));
            i += 1;
        }
    }
    let changes: Vec<usize> = ops.iter().enumerate().filter(|(_, o)| o.0 != Op::Same).map(|(k, _)| k).collect();
    let mut t = String::new();
    let mut k = 0;
    while k < changes.len() {
        let lo = changes[k].saturating_sub(1);
        let mut hi = changes[k];
        while k + 1 < changes.len() && changes[k + 1] <= hi + 3 {
            k += 1;
            hi = changes[k];
        }
        let hi = (hi + 1).min(ops.len() - 1);
        k += 1;
        let span = &ops[lo..=hi];
        let (o0, n0) = (span[0].1, span[0].2);
        let ol = span.iter().filter(|o| o.0 != Op::Ins).count();
        let nl = span.iter().filter(|o| o.0 != Op::Del).count();
        t.push_str(&format!("@@ -{},{ol} +{},{nl} @@\n", old_at + o0 + 1, new_at + n0 + 1));
        for (op, i, j) in span {
            match op {
                Op::Same => t.push_str(&format!(" {}\n", old[*i])),
                Op::Del => t.push_str(&format!("-{}\n", old[*i])),
                Op::Ins => t.push_str(&format!("+{}\n", new[*j])),
            }
        }
    }
    t
}

/// `key = value` lines, `=` at column `width` when the key fits.
fn key_lines(key: &str, v: &Value, width: usize) -> Vec<String> {
    let k = key_text(key);
    let prefix = if k.len() < width { format!("{k:<width$}= ") } else { format!("{k} = ") };
    let text = value_text(v);
    let mut it = text.split('\n');
    let mut out = vec![format!("{prefix}{}", it.next().unwrap_or(""))];
    out.extend(it.map(str::to_string));
    out
}

/// A new section: its header and keys in the kind's order, `=` aligned one past the longest key.
fn new_section(path: &[String], keys: &[(String, Value)]) -> Vec<String> {
    let kind = path[0].as_str();
    let mut ks: Vec<&(String, Value)> = keys.iter().collect();
    ks.sort_by_key(|(k, _)| key_rank(kind, k));
    let width = ks.iter().map(|(k, _)| key_text(k).len()).max().unwrap_or(0) + 1;
    let mut out = vec![format!("[{}]", path_text(path))];
    for (k, v) in ks {
        out.extend(key_lines(k, v, width));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toml::Table;

    const TEXT: &str = "schema = \"ledger/1\"\n\n# Head comment.\n\n[identity]\nkey   = \"k\"\nlabel = \"FACT\"\n\n[table.a]\naddr      = \"0x9574\"\nname      = \"A\"\nscale     = 0.25\nreference = [\n  [1, 2], [3, 4],\n]\nlabel     = \"FACT\" # trailing\nsrc       = \"s\"\n\n# About b.\n[table.b]\naddr  = \"0x9600\"\nlabel = \"UNKNOWN\"\n\n[ram.x]\nname  = \"X\"\nlabel = \"FACT\"\n";

    fn p(s: &str) -> Vec<String> {
        split_path(s)
    }

    fn edited() -> Edited {
        Edited::new(Doc::parse(TEXT).unwrap())
    }

    #[test]
    fn untouched_renders_the_file() {
        assert_eq!(edited().render(), TEXT);
    }

    #[test]
    fn drop_and_define_again_is_the_file() {
        let mut e = edited();
        for path in e.doc().paths() {
            let keys = e.current(&path).unwrap();
            e.set(path.clone(), Desired::Dropped);
            assert_ne!(e.render(), TEXT);
            e.set(path, Desired::Keys(keys));
        }
        assert_eq!(e.render(), TEXT);
        assert!(e.changed().is_empty());
    }

    #[test]
    fn a_changed_key_keeps_its_prefix_and_neighbours() {
        let mut e = edited();
        let mut k = e.current(&p("table.a")).unwrap();
        k.iter_mut().find(|(n, _)| n == "scale").unwrap().1 = Value::Float(0.5);
        e.set(p("table.a"), Desired::Keys(k.clone()));
        let r = e.render();
        assert!(r.contains("scale     = 0.5\nreference = [\n  [1, 2], [3, 4],\n]\n"), "{r}");
        assert_eq!(r.lines().count(), TEXT.lines().count());
        // Changed back: the file again.
        k.iter_mut().find(|(n, _)| n == "scale").unwrap().1 = Value::Float(0.25);
        e.set(p("table.a"), Desired::Keys(k));
        assert_eq!(e.render(), TEXT);
    }

    #[test]
    fn new_keys_go_in_kind_order_aligned() {
        let mut e = edited();
        let mut k = e.current(&p("table.a")).unwrap();
        k.push(("unit".into(), Value::Str("deg".into())));
        k.push(("note".into(), Value::Str("n".into())));
        e.set(p("table.a"), Desired::Keys(k));
        let r = e.render();
        assert!(r.contains("scale     = 0.25\nunit      = \"deg\"\nreference"), "{r}");
        assert!(r.contains("src       = \"s\"\nnote      = \"n\"\n\n# About b."), "{r}");
        let d = e.diff("f");
        assert!(d.contains("+unit      = \"deg\"") && d.contains("+note      = \"n\""), "{d}");
        assert!(!d.lines().skip(2).any(|l| l.starts_with('-')), "only additions: {d}");
    }

    #[test]
    fn new_sections_follow_their_kind() {
        let mut e = edited();
        e.set(p("table.c"), Desired::Keys(vec![("addr".into(), Value::Str("0x9700".into())), ("label".into(), Value::Str("UNKNOWN".into()))]));
        e.set(p("function.f"), Desired::Keys(vec![("label".into(), Value::Str("UNKNOWN".into())), ("addr".into(), Value::Str("0x8000".into()))]));
        let r = e.render();
        assert!(r.contains("label = \"UNKNOWN\"\n\n[table.c]\naddr  = \"0x9700\"\nlabel = \"UNKNOWN\"\n\n[function.f]\naddr  = \"0x8000\"\nlabel = \"UNKNOWN\"\n\n[ram.x]"), "{r}");
        crate::toml::parse_toml(&r).unwrap();
    }

    #[test]
    fn dropping_a_section_takes_its_comment() {
        let mut e = edited();
        e.set(p("table.b"), Desired::Dropped);
        let r = e.render();
        assert!(!r.contains("About b") && r.contains("src       = \"s\"\n\n[ram.x]"), "{r}");
        let d = e.diff("f");
        assert!(d.contains("-# About b.") && d.contains("-[table.b]"), "{d}");
    }

    #[test]
    fn inline_tables_compare_by_content() {
        let mut e = edited();
        let mut k = e.current(&p("ram.x")).unwrap();
        let t = Table::inline_of(vec![("label".into(), Value::Str("INFERENCE".into()))]);
        k.push(("field_labels".into(), Value::Table(t)));
        e.set(p("ram.x"), Desired::Keys(k.clone()));
        let r = e.render();
        let mut again = Edited::new(Doc::parse(&r).unwrap());
        again.set(p("ram.x"), Desired::Keys(k));
        assert_eq!(again.render(), r);
        assert!(again.changed().is_empty());
    }
}
