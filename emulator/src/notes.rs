//! A strategy's notes file (`docs/plans/analysis-workbench.md` decisions 3 and 8): bookmarks now,
//! local names and free comments later. It sits next to the strategy's ledger as `notes.toml`
//! (else in the app's notes folder, by strategy key); the session reads and writes it, and nothing
//! is gated on it (it is not a definition).
//!
//! ```toml
//! [notes]
//! strategy = "v3-2c550ab8f545f046"
//!
//! [bookmark.spark_tables]
//! name        = "Spark tables"
//! addr        = "0x9574"        # "1:0x47B0" for an 8065 bank
//! len         = 160
//! comment     = "Base spark, then the high-load table"
//! color       = "orange"
//! calibration = "74a5214be4686901"   # only for one image's calibration
//! ```

use crate::addr::Addr;
use crate::toml::{parse_toml, Value};

/// The largest notes file read, bytes (bounded I/O: a notes file is a few kilobytes).
pub const MAX_NOTES_BYTES: u64 = 1 << 20;
/// The most bookmarks one file may hold.
pub const MAX_BOOKMARKS: usize = 10_000;

/// A named range of bytes. `bank` is an 8065 bank for addresses at 0x2000 and above (`None` below
/// 0x2000 and on an 8061).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    /// Its key in the file (`[bookmark.<id>]`): letters, digits and `_`.
    pub id: String,
    pub name: String,
    pub bank: Option<u8>,
    pub lo: u16,
    pub hi: u16,
    pub comment: String,
    /// A colour name or `#rrggbb`, for the hex view; the front end chooses when absent.
    pub color: Option<String>,
    /// The calibration id it is for, when it only makes sense for one image.
    pub calibration: Option<String>,
}

impl Bookmark {
    /// Its first byte as an [`Addr`].
    pub fn at(&self) -> Addr {
        Addr { bank: self.bank, addr: self.lo }
    }

    /// Whether it holds `addr` in `bank`.
    pub fn holds(&self, bank: Option<u8>, addr: u16) -> bool {
        self.bank == bank && addr >= self.lo && addr <= self.hi
    }
}

/// Why a notes file does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotesError {
    Toml(String),
    UnknownSection { section: String, line: usize },
    NotATable { id: String, line: usize },
    NoAddr { id: String, line: usize },
    BadAddr { id: String, addr: String },
    BadLen { id: String },
    TooMany,
}

impl std::fmt::Display for NotesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotesError::Toml(e) => write!(f, "{e}"),
            NotesError::UnknownSection { section, line } => write!(f, "unknown section [{section}] (line {line})"),
            NotesError::NotATable { id, line } => write!(f, "bookmark.{id} is not a table (line {line})"),
            NotesError::NoAddr { id, line } => write!(f, "bookmark.{id}: no addr (line {line})"),
            NotesError::BadAddr { id, addr } => write!(f, "bookmark.{id}: addr '{addr}' is not an address (0xHHHH, or bank:0xHHHH)"),
            NotesError::BadLen { id } => write!(f, "bookmark.{id}: len is not 1 to the end of memory"),
            NotesError::TooMany => write!(f, "more than {MAX_BOOKMARKS} bookmarks"),
        }
    }
}

impl std::error::Error for NotesError {}

impl From<NotesError> for String {
    fn from(e: NotesError) -> String {
        e.to_string()
    }
}

/// The notes of one strategy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    /// The strategy key they belong to (`v3-...`).
    pub strategy: Option<String>,
    pub bookmarks: Vec<Bookmark>,
}

/// An id from a name: lower case, letters and digits kept, anything else `_`.
pub fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "bookmark".into() } else { s }
}

fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Notes {
    fn sort(&mut self) {
        self.bookmarks.sort_by(|a, b| (a.bank, a.lo, &a.id).cmp(&(b.bank, b.lo, &b.id)));
    }

    /// Adds a bookmark, replacing one with the same id.
    pub fn set_bookmark(&mut self, b: Bookmark) {
        self.bookmarks.retain(|x| x.id != b.id);
        self.bookmarks.push(b);
        self.sort();
    }

    /// Removes the bookmark with `id`; returns whether there was one.
    pub fn remove_bookmark(&mut self, id: &str) -> bool {
        let n = self.bookmarks.len();
        self.bookmarks.retain(|b| b.id != id);
        n != self.bookmarks.len()
    }

    /// The bookmarks that hold `addr` (in `bank`).
    pub fn bookmarks_at(&self, bank: Option<u8>, addr: u16) -> impl Iterator<Item = &Bookmark> {
        self.bookmarks.iter().filter(move |b| b.holds(bank, addr))
    }

    /// The file text.
    pub fn to_toml(&self) -> String {
        let mut s = String::from("# Notes for this strategy (bookmarks), written by eec-emu. Not a definition: nothing is\n# gated on it.\n\n[notes]\n");
        if let Some(k) = &self.strategy {
            s.push_str(&format!("strategy = {}\n", quote(k)));
        }
        for b in &self.bookmarks {
            s.push_str(&format!("\n[bookmark.{}]\n", b.id));
            s.push_str(&format!("name = {}\n", quote(&b.name)));
            s.push_str(&format!("addr = \"{}\"\n", b.at()));
            s.push_str(&format!("len = {}\n", b.hi as u32 - b.lo as u32 + 1));
            if !b.comment.is_empty() {
                s.push_str(&format!("comment = {}\n", quote(&b.comment)));
            }
            if let Some(c) = &b.color {
                s.push_str(&format!("color = {}\n", quote(c)));
            }
            if let Some(c) = &b.calibration {
                s.push_str(&format!("calibration = {}\n", quote(c)));
            }
        }
        s
    }

    /// Reads a notes file.
    pub fn from_toml(text: &str) -> Result<Notes, NotesError> {
        let t = parse_toml(text).map_err(|e| NotesError::Toml(e.to_string()))?;
        let mut n = Notes::default();
        for e in &t.entries {
            match (e.key.as_str(), &e.value) {
                ("notes", Value::Table(nt)) => n.strategy = nt.get("strategy").and_then(Value::as_str).map(str::to_string),
                ("bookmark", Value::Table(bt)) => {
                    for b in &bt.entries {
                        if n.bookmarks.len() >= MAX_BOOKMARKS {
                            return Err(NotesError::TooMany);
                        }
                        let Value::Table(f) = &b.value else { return Err(NotesError::NotATable { id: b.key.clone(), line: b.line }) };
                        let s = |k: &str| f.get(k).and_then(Value::as_str).map(str::to_string);
                        let addr = s("addr").ok_or_else(|| NotesError::NoAddr { id: b.key.clone(), line: b.line })?;
                        let at = Addr::parse_loose(&addr).map_err(|_| NotesError::BadAddr { id: b.key.clone(), addr: addr.clone() })?;
                        let len = match f.get("len") {
                            Some(Value::Int(i)) if *i >= 1 && at.addr as i64 + *i - 1 <= 0xFFFF => *i as u32,
                            None => 1,
                            Some(_) => return Err(NotesError::BadLen { id: b.key.clone() }),
                        };
                        n.bookmarks.push(Bookmark {
                            id: b.key.clone(),
                            name: s("name").unwrap_or_else(|| b.key.clone()),
                            bank: at.bank,
                            lo: at.addr,
                            hi: (at.addr as u32 + len - 1) as u16,
                            comment: s("comment").unwrap_or_default(),
                            color: s("color"),
                            calibration: s("calibration"),
                        });
                    }
                }
                (k, _) => return Err(NotesError::UnknownSection { section: k.to_string(), line: e.line }),
            }
        }
        n.sort();
        Ok(n)
    }

    /// Reads the notes file at `path` (at most [`MAX_NOTES_BYTES`]); a missing file is empty notes.
    pub fn load(path: &std::path::Path) -> Result<Notes, String> {
        match std::fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Notes::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
            Ok(m) if m.len() > MAX_NOTES_BYTES => return Err(format!("{}: larger than {MAX_NOTES_BYTES} bytes", path.display())),
            Ok(_) => {}
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Notes::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Writes the notes file at `path` (its folder is made if needed).
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, self.to_toml()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_round_trip_through_their_file() {
        let mut n = Notes { strategy: Some("v3-2c550ab8f545f046".into()), bookmarks: Vec::new() };
        n.set_bookmark(Bookmark { id: slug("Spark tables!"), name: "Spark tables!".into(), bank: None, lo: 0x9574, hi: 0x9613, comment: "Base \"spark\"\nthen high load".into(), color: Some("orange".into()), calibration: None });
        n.set_bookmark(Bookmark { id: "kam".into(), name: "KAM".into(), bank: None, lo: 0x700, hi: 0x7FF, comment: String::new(), color: None, calibration: Some("74a5214be4686901".into()) });
        n.set_bookmark(Bookmark { id: "runner".into(), name: "Runner spark".into(), bank: Some(1), lo: 0x47CE, hi: 0x47EB, comment: String::new(), color: None, calibration: None });
        assert_eq!(n.bookmarks[0].id, "kam");
        assert_eq!(n.bookmarks[1].id, "spark_tables");
        assert_eq!(n.bookmarks[2].id, "runner");
        let text = n.to_toml();
        assert!(text.contains("addr = \"1:0x47CE\""), "{text}");
        assert_eq!(Notes::from_toml(&text).unwrap(), n, "{text}");
        assert_eq!(n.bookmarks_at(None, 0x9600).count(), 1);
        assert_eq!(n.bookmarks_at(Some(1), 0x47D0).count(), 1);
        assert_eq!(n.bookmarks_at(None, 0x47D0).count(), 0);
        assert!(n.remove_bookmark("kam") && !n.remove_bookmark("kam"));
        assert!(matches!(Notes::from_toml("[other]\nx = 1\n"), Err(NotesError::UnknownSection { .. })));
    }
}
