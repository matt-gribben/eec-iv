//! A strategy's notes file (`docs/plans/analysis-workbench.md` decisions 3 and 8): bookmarks now,
//! local names and free comments later. It sits next to the strategy's ledger as `notes.toml`;
//! the session reads and writes it, and nothing is gated on it (it is not a definition).
//!
//! ```toml
//! [notes]
//! strategy = "v3-2c550ab8f545f046"
//!
//! [bookmark.spark_tables]
//! name        = "Spark tables"
//! addr        = "0x9574"
//! len         = 160
//! comment     = "Base spark, then the high-load table"
//! color       = "orange"
//! calibration = "74a5214be4686901"   # only for one image's calibration
//! ```

use crate::toml::{parse_toml, Value};

/// A named range of bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    /// Its key in the file (`[bookmark.<id>]`): letters, digits and `_`.
    pub id: String,
    pub name: String,
    pub lo: u16,
    pub hi: u16,
    pub comment: String,
    /// A colour name or `#rrggbb`, for the hex view; the front end chooses when absent.
    pub color: Option<String>,
    /// The calibration id it is for, when it only makes sense for one image.
    pub calibration: Option<String>,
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
    /// Adds a bookmark, replacing one with the same id.
    pub fn set_bookmark(&mut self, b: Bookmark) {
        self.bookmarks.retain(|x| x.id != b.id);
        self.bookmarks.push(b);
        self.bookmarks.sort_by(|a, b| (a.lo, &a.id).cmp(&(b.lo, &b.id)));
    }

    /// Removes the bookmark with `id`; returns whether there was one.
    pub fn remove_bookmark(&mut self, id: &str) -> bool {
        let n = self.bookmarks.len();
        self.bookmarks.retain(|b| b.id != id);
        n != self.bookmarks.len()
    }

    /// The bookmarks that hold `addr`.
    pub fn bookmarks_at(&self, addr: u16) -> impl Iterator<Item = &Bookmark> {
        self.bookmarks.iter().filter(move |b| addr >= b.lo && addr <= b.hi)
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
            s.push_str(&format!("addr = \"0x{:04X}\"\n", b.lo));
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
    pub fn from_toml(text: &str) -> Result<Notes, String> {
        let t = parse_toml(text).map_err(|e| e.to_string())?;
        let mut n = Notes::default();
        for e in &t.entries {
            match (e.key.as_str(), &e.value) {
                ("notes", Value::Table(nt)) => n.strategy = nt.get("strategy").and_then(Value::as_str).map(str::to_string),
                ("bookmark", Value::Table(bt)) => {
                    for b in &bt.entries {
                        let Value::Table(f) = &b.value else { return Err(format!("bookmark.{} is not a table (line {})", b.key, b.line)) };
                        let s = |k: &str| f.get(k).and_then(Value::as_str).map(str::to_string);
                        let addr = s("addr").ok_or_else(|| format!("bookmark.{}: no addr (line {})", b.key, b.line))?;
                        let lo = u16::from_str_radix(addr.trim_start_matches("0x").trim_start_matches("0X"), 16).map_err(|_| format!("bookmark.{}: addr '{addr}' is not a hex address", b.key))?;
                        let len = match f.get("len") {
                            Some(Value::Int(i)) if *i >= 1 && lo as i64 + *i - 1 <= 0xFFFF => *i as u32,
                            None => 1,
                            Some(v) => return Err(format!("bookmark.{}: len {v:?} is not 1 to the end of memory", b.key)),
                        };
                        n.bookmarks.push(Bookmark {
                            id: b.key.clone(),
                            name: s("name").unwrap_or_else(|| b.key.clone()),
                            lo,
                            hi: (lo as u32 + len - 1) as u16,
                            comment: s("comment").unwrap_or_default(),
                            color: s("color"),
                            calibration: s("calibration"),
                        });
                    }
                }
                (k, _) => return Err(format!("unknown section [{k}] (line {})", e.line)),
            }
        }
        n.bookmarks.sort_by(|a, b| (a.lo, &a.id).cmp(&(b.lo, &b.id)));
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_round_trip_through_their_file() {
        let mut n = Notes { strategy: Some("v3-2c550ab8f545f046".into()), bookmarks: Vec::new() };
        n.set_bookmark(Bookmark { id: slug("Spark tables!"), name: "Spark tables!".into(), lo: 0x9574, hi: 0x9613, comment: "Base \"spark\"\nthen high load".into(), color: Some("orange".into()), calibration: None });
        n.set_bookmark(Bookmark { id: "kam".into(), name: "KAM".into(), lo: 0x700, hi: 0x7FF, comment: String::new(), color: None, calibration: Some("74a5214be4686901".into()) });
        assert_eq!(n.bookmarks[0].id, "kam");
        assert_eq!(n.bookmarks[1].id, "spark_tables");
        let text = n.to_toml();
        assert_eq!(Notes::from_toml(&text).unwrap(), n, "{text}");
        assert_eq!(n.bookmarks_at(0x9600).count(), 1);
        assert!(n.remove_bookmark("kam") && !n.remove_bookmark("kam"));
        assert!(Notes::from_toml("[other]\nx = 1\n").is_err());
    }
}
