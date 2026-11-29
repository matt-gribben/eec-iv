//! The hex workspace's commands (analysis-workbench.md Part 5, HX1): the region map, the data
//! inspector and the strategy's bookmarks.

use super::*;
use crate::notes::{self, Bookmark, Notes};
use crate::program::{addr_of, Loc};
use crate::regions::{self, Layout, Region, RegionKind, RegionMap};

/// Regions `regions` lists at once.
const MAX_REGIONS: usize = 4096;

impl Session {
    /// The region map of the machine's ROM as it is now (edits included), with the verified
    /// ledger and the lookups recorded so far. A front end caches it and rebuilds it when the
    /// edits or the recorded lookups change.
    pub fn region_map(&self) -> Result<RegionMap, String> {
        let prog = self.program()?;
        let (img, st) = (self.img(), self.st());
        Ok(RegionMap::build(&st.cpu.bus, prog, img.ledger.as_deref(), Some(&st.cursor), img.identity.checksum_end))
    }

    /// The loaded image's strategy key (`v3-...`), empty with no image.
    pub fn strategy_key_text(&self) -> String {
        self.loaded.as_ref().map(|l| l.image.identity.key().to_string()).unwrap_or_default()
    }

    /// The loaded image's calibration id, empty with no image.
    pub fn calibration_text(&self) -> String {
        self.loaded.as_ref().map(|l| l.image.identity.calibration.to_string()).unwrap_or_default()
    }

    /// The strategy's notes (bookmarks).
    pub fn notes(&self) -> &Notes {
        &self.notes
    }

    /// Where the loaded strategy's notes file belongs: `notes.toml` beside its ledger when the
    /// ledger is a file on disk, else `<strategy key>.toml` in `app_dir` (the front end's notes
    /// folder; `EEC_NOTES_DIR` overrides it).
    pub fn notes_path(&self, app_dir: Option<&Path>) -> Option<PathBuf> {
        let img = self.loaded.as_ref()?.image.ledger.clone();
        if let Some(l) = img {
            let p = Path::new(&l.source);
            if p.is_file() {
                return p.parent().map(|d| d.join("notes.toml"));
            }
        }
        let dir = std::env::var_os("EEC_NOTES_DIR").map(PathBuf::from).or_else(|| app_dir.map(Path::to_path_buf))?;
        Some(dir.join(format!("{}.toml", self.img().identity.key())))
    }

    /// `regions`: the regions overlapping `lo..=hi`.
    pub(super) fn regions_cmd(&self, lo: Addr, hi: Addr) -> Response {
        let m = self.region_map()?;
        let (Some(l), Some(h)) = (m.loc(lo), m.loc(hi)) else { return Err(format!("{lo} or {hi} is outside the image")) };
        check(l <= h, || "lo must not be above hi".into())?;
        check(m.segment(l) == m.segment(h), || format!("{lo} and {hi} are in different banks").into())?;
        let list: Vec<Value> = m.overlapping(l, h).iter().take(MAX_REGIONS).map(|r| region_value(&m, r)).collect();
        Ok(map([("count", list.len().into()), ("regions", Value::List(list))]))
    }

    /// `inspect`: what the byte at `addr` is, in every reading the inspector shows.
    pub(super) fn inspect(&self, addr: Addr) -> Response {
        let m = self.region_map()?;
        let at = m.loc(addr).ok_or_else(|| format!("{addr} is outside the image"))?;
        let banked = m.banked();
        let bus = &self.st().cpu.bus;
        let b = regions::byte(bus, banked, at);
        let b1 = regions::byte(bus, banked, at + 1);
        let w = u16::from_le_bytes([b, b1]);
        let r = m.at(at).expect("a location in the map");
        let mut v = vec![
            ("addr", m.addr(at).to_string().into()),
            ("u8", b.into()),
            ("s8", (b as i8).into()),
            ("binary", format!("{b:08b}").into()),
            ("u16", w.into()),
            ("s16", (w as i16).into()),
            ("region", region_value(&m, r)),
            ("at", m.describe(at).into()),
        ];
        if let Some(value) = value_in_units(bus, banked, r, at) {
            v.push(("value", value.into()));
        }
        if let Ok(p) = self.program() {
            v.push(("instruction", p.instr(at).map(|i| i.to_string()).into()));
        }
        let marks: Vec<Value> = self.notes.bookmarks_at(m.addr(at).bank, addr_of(at)).map(bookmark_value).collect();
        v.push(("bookmarks", Value::List(marks)));
        if addr_of(at) < crate::debug::TAP_RANGE as u16 {
            if let Some(w) = self.st().cpu.bus.tap.as_deref().and_then(|t| t.last_writer(addr_of(at))) {
                v.push(("last_writer", w.by.addr(banked).to_string().into()));
            }
        }
        if let Some(h) = self.read_heat.as_deref() {
            v.push(("reads", h.get(at as usize).copied().unwrap_or(0).into()));
        }
        Ok(map_vec(v))
    }

    /// `bookmark`: adds (or replaces) a bookmark.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bookmark(&mut self, id: Option<String>, name: String, addr: Addr, len: u16, comment: String, color: Option<String>, this_calibration: bool) -> Response {
        check(len >= 1 && addr.addr as u32 + len as u32 <= 0x10000, || "len must be 1 or more, within the address space".into())?;
        check(!name.trim().is_empty(), || "a bookmark needs a name".into())?;
        let m = self.region_map()?;
        let at = m.loc(addr).ok_or_else(|| format!("{addr} is outside the image"))?;
        let id = id.unwrap_or_else(|| notes::slug(&name));
        check(!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), || "id: letters, digits and _ only".into())?;
        let calibration = this_calibration.then(|| self.img().identity.calibration.short());
        let a = m.addr(at);
        let b = Bookmark { id, name, bank: a.bank, lo: a.addr, hi: a.addr + (len - 1), comment, color, calibration };
        let v = bookmark_value(&b);
        self.notes.set_bookmark(b);
        Ok(v)
    }

    pub(super) fn unbookmark(&mut self, id: &str) -> Response {
        Ok(map([("removed", self.notes.remove_bookmark(id).into())]))
    }

    pub(super) fn bookmarks(&self) -> Response {
        Ok(map([("bookmarks", Value::List(self.notes.bookmarks.iter().map(bookmark_value).collect()))]))
    }

    /// `notes`: the notes file's text; with `text`, the notes are replaced by it (they must be
    /// for the loaded strategy, or name none).
    pub(super) fn notes_cmd(&mut self, text: Option<String>) -> Response {
        if let Some(t) = text {
            let mut n = Notes::from_toml(&t)?;
            let key = self.img().identity.key().to_string();
            if let Some(k) = &n.strategy {
                check(*k == key, || format!("the notes are for strategy {k}, the loaded image is {key}"))?;
            }
            n.strategy = Some(key);
            self.notes = n;
        }
        Ok(map([("text", self.notes.to_toml().into()), ("bookmarks", self.notes.bookmarks.len().into())]))
    }

    /// Fresh notes for the image just loaded.
    pub(super) fn reset_notes(&mut self) {
        self.notes = Notes { strategy: Some(self.img().identity.key().to_string()), bookmarks: Vec::new() };
    }
}

/// The value in units of the entry's element at `at` (a table cell, a scalar), when the ledger
/// gives a scale.
fn value_in_units(bus: &crate::bus::Bus, banked: bool, r: &Region, at: Loc) -> Option<f64> {
    let k = r.scale?;
    let rd = |l: Loc| regions::byte(bus, banked, l);
    match r.kind {
        RegionKind::Table => {
            let b = rd(at);
            Some(if r.signed { b as i8 as f64 } else { b as f64 } * k)
        }
        RegionKind::Scalar | RegionKind::Ram => {
            let size = match r.layout {
                Layout::Array { size } => size.max(1) as Loc,
                _ => r.len().min(2),
            };
            let first = r.lo + (at - r.lo) / size * size;
            let raw = if size == 2 {
                let w = u16::from_le_bytes([rd(first), rd(first + 1)]);
                if r.signed { w as i16 as f64 } else { w as f64 }
            } else {
                let b = rd(first);
                if r.signed { b as i8 as f64 } else { b as f64 }
            };
            Some(raw * k)
        }
        _ => None,
    }
}

/// A region as the protocol gives it.
pub fn region_value(m: &RegionMap, r: &Region) -> Value {
    let layout = match r.layout {
        Layout::Plain => Value::Null,
        Layout::Grid { cols } => map([("cols", cols.into())]),
        Layout::Pairs { width } => map([("pair_bytes", (if width == Width::Word { 4u32 } else { 2 }).into())]),
        Layout::Array { size } => map([("element_bytes", size.into())]),
    };
    map([
        ("lo", m.addr(r.lo).to_string().into()),
        ("hi", m.addr(r.hi).to_string().into()),
        ("len", r.len().into()),
        ("kind", r.kind.name().into()),
        ("entry", r.entry.clone().into()),
        ("name", r.name.clone().into()),
        ("ledger", r.from_ledger.into()),
        ("layout", layout),
    ])
}

fn bookmark_value(b: &Bookmark) -> Value {
    map([
        ("id", b.id.clone().into()),
        ("name", b.name.clone().into()),
        ("addr", b.at().to_string().into()),
        ("len", (b.hi as u32 - b.lo as u32 + 1).into()),
        ("comment", b.comment.clone().into()),
        ("color", b.color.clone().into()),
        ("calibration", b.calibration.clone().into()),
    ])
}
