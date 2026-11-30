//! Typed calibration edits (`docs/plans/constants-editor.md` CE0): what a front end asks to
//! change, in the strategy's own terms (a ledger scalar, a flag, a table cell, a curve point) or
//! raw (a number of a given width and sign at an address, or a run of bytes), turned into the ROM
//! bytes to write. Every front end edits through this one layer (AGENTS.md: single source of
//! truth); the session applies the bytes with `poke_cal`'s record ([`crate::runtime::CalEdit`]).
//!
//! A target resolves to a [`Field`]: where its bytes are and how a value is stored there. A value
//! is encoded to raw bytes, or refused:
//! - an engineering value becomes `raw = round(value / scale)`, half away from zero; a raw value
//!   is taken as it is;
//! - the raw value must fit the field's width and sign ([`CalEditError::OutOfRange`]); nothing is
//!   clamped (owner decision D3);
//! - a flag takes 0 or 1 and changes its one bit;
//! - a curve's X must keep the stored order, X descending, and only the last pair may hold the
//!   type's minimum X, which ends the curve (FACT: [`crate::tables::read_function`] stops there).
//!
//! Words are little-endian (FACT: `ScalarEntry::value_in`). Code is never editable here (owner
//! decision D9): the session refuses any byte the program database claims
//! ([`crate::regions::program_kind`]) and any scalar the ledger places inside an instruction.

use crate::addr::Addr;
use crate::ledger::{Region, StrategyLedger};
use crate::tables::Width;
use std::fmt;

/// Bytes one edit may write (the session's `MAX_BYTES` for `poke_cal`).
pub const MAX_BYTES: usize = 4096;

/// What to change.
#[derive(Clone, Debug, PartialEq)]
pub enum CalTarget {
    /// Element `index` of a ledger scalar (0 for a single value).
    Scalar { id: String, index: usize },
    /// A ledger flag: its one bit.
    Flag { id: String },
    /// One cell of a ledger table, row-major from the table's address.
    TableCell { id: String, row: usize, col: usize },
    /// X or Y of pair `point` of a ledger curve, in stored order (0 is the first pair stored, the
    /// largest X).
    CurvePoint { id: String, point: usize, axis: CurveAxis },
    /// A number at `at` with this width and sign; engineering value = raw x `scale`.
    Raw { at: Addr, width: Width, signed: bool, scale: f64 },
    /// `len` bytes from `at`, written as given.
    Bytes { at: Addr, len: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveAxis {
    X,
    Y,
}

/// The value to store.
#[derive(Clone, Debug, PartialEq)]
pub enum CalValue {
    /// In the target's units (raw x scale).
    Eng(f64),
    /// The stored number itself.
    Raw(i64),
    /// Bytes, for a [`CalTarget::Bytes`] target.
    Bytes(Vec<u8>),
}

/// Why an edit was refused. Nothing is written when any edit of a request is refused.
#[derive(Clone, Debug, PartialEq)]
pub enum CalEditError {
    NoImage,
    /// No ledger is verified for the image, so its entries cannot be named.
    NoLedger,
    /// The ledger withholds its definition from this image (its entries are known wrong here).
    DefinitionWithheld,
    UnknownEntry { kind: &'static str, id: String },
    /// A scalar the ledger gives a fixed value, with no address to write.
    NoAddress { id: String },
    /// A scalar the ledger gives no width.
    NoWidth { id: String },
    /// An index past the entry's size.
    Index { what: &'static str, index: usize, len: usize },
    /// A value outside what the field can store: `lo..=hi` in the field's units.
    OutOfRange { value: f64, lo: f64, hi: f64 },
    /// A value that is not a finite number, or a scale that is zero or not finite.
    NotANumber,
    /// The value's kind does not suit the target (bytes for a number, a number for bytes, or a
    /// byte count that is not the target's).
    WrongValue(&'static str),
    /// A byte count of 0 or over [`MAX_BYTES`].
    Length { max: usize },
    /// The bytes at `at` are code (`kind`: code, args, jump cell, vector, header); not editable
    /// in the application (D9).
    Code { at: Addr, kind: &'static str },
    /// A curve X that would break the stored order (X descending): it must lie in `lo..=hi`.
    CurveOrder { point: usize, lo: f64, hi: f64 },
    /// A curve's end: the last pair's X ends the curve and is not edited, and no other X may take
    /// the type's minimum, which would end the curve there.
    CurveEnd { point: usize },
    /// The bytes are not in the loaded image (`ranges` names what is).
    NotInImage { at: Addr, ranges: String },
    /// The program database could not be built, so code cannot be told from data.
    NoProgram(String),
}

impl fmt::Display for CalEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalEditError::NoImage => write!(f, "no image loaded"),
            CalEditError::NoLedger => write!(f, "no ledger is verified for this image, so its entries cannot be named; edit raw by address"),
            CalEditError::DefinitionWithheld => write!(f, "the ledger withholds its definition from this image; edit raw by address"),
            CalEditError::UnknownEntry { kind, id } => write!(f, "the ledger has no {kind} '{id}'"),
            CalEditError::NoAddress { id } => write!(f, "scalar '{id}' is a fixed value with no address to edit"),
            CalEditError::NoWidth { id } => write!(f, "scalar '{id}' has no width in the ledger"),
            CalEditError::Index { what, index, len } => write!(f, "{what} {index} is out of range: it has {len}"),
            CalEditError::OutOfRange { value, lo, hi } => write!(f, "{value} does not fit: the field stores {lo} to {hi}"),
            CalEditError::NotANumber => write!(f, "the value (or the field's scale) is not a finite number"),
            CalEditError::WrongValue(why) => write!(f, "{why}"),
            CalEditError::Length { max } => write!(f, "an edit writes 1 to {max} bytes"),
            CalEditError::Code { at, kind } => write!(f, "{at} is {kind}: code is not editable in the application"),
            CalEditError::CurveOrder { point, lo, hi } => write!(f, "point {point}'s X must stay between its neighbours, {lo} to {hi} (X descending)"),
            CalEditError::CurveEnd { point } => write!(f, "point {point}: the curve's last X ends it, and no other X may take that value"),
            CalEditError::NotInImage { at, ranges } => write!(f, "{at} is not in the loaded image ({ranges})"),
            CalEditError::NoProgram(why) => write!(f, "the program database is not available ({why}), so code cannot be told from data"),
        }
    }
}

impl std::error::Error for CalEditError {}

impl From<CalEditError> for String {
    fn from(e: CalEditError) -> String {
        e.to_string()
    }
}

/// How a target's bytes hold its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Store {
    /// A number of this width and sign; engineering value = raw x `scale`.
    Number { width: Width, signed: bool, scale: f64 },
    /// One bit of one byte.
    Bit(u8),
    /// Bytes as they are.
    Bytes,
}

/// A target resolved: where its bytes are and how a value is stored there.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub at: Addr,
    pub len: usize,
    pub store: Store,
    /// A ledger scalar placed inside an instruction (`region = "code"`): never editable.
    pub in_code: bool,
    /// A curve X: the stored order it must keep.
    pub order: Option<CurveOrder>,
}

/// The neighbours a curve X must stay between, raw: `lo..=hi` with `last` the curve's end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveOrder {
    pub point: usize,
    pub lo: i64,
    pub hi: i64,
    /// The type's minimum X, which ends the curve.
    pub min: i64,
    pub last: bool,
}

impl Field {
    fn number(at: Addr, width: Width, signed: bool, scale: f64) -> Field {
        Field { at, len: width_bytes(width), store: Store::Number { width, signed, scale }, in_code: false, order: None }
    }

    /// The field's value in its units from its bytes `b` (`len` of them).
    pub fn decode(&self, b: &[u8]) -> f64 {
        match self.store {
            Store::Number { width, signed, scale } => raw_of(b, width, signed) as f64 * scale,
            Store::Bit(bit) => (b.first().copied().unwrap_or(0) >> bit & 1) as f64,
            Store::Bytes => f64::NAN,
        }
    }

    /// The bytes that store `value`, given the field's bytes `now` (a flag keeps its other bits).
    pub fn encode(&self, value: &CalValue, now: &[u8]) -> Result<Vec<u8>, CalEditError> {
        match (self.store, value) {
            (Store::Bytes, CalValue::Bytes(b)) if b.len() == self.len => Ok(b.clone()),
            (Store::Bytes, CalValue::Bytes(_)) => Err(CalEditError::WrongValue("the bytes given are not the target's length")),
            (Store::Bytes, _) => Err(CalEditError::WrongValue("a byte run takes bytes, not a number")),
            (_, CalValue::Bytes(_)) => Err(CalEditError::WrongValue("this target takes a number, not bytes")),
            (Store::Bit(bit), v) => {
                let on = match v {
                    CalValue::Raw(r) => *r,
                    CalValue::Eng(x) if x.is_finite() && x.fract() == 0.0 => *x as i64,
                    CalValue::Eng(x) if !x.is_finite() => return Err(CalEditError::NotANumber),
                    CalValue::Eng(x) => return Err(CalEditError::OutOfRange { value: *x, lo: 0.0, hi: 1.0 }),
                    CalValue::Bytes(_) => unreachable!("matched above"),
                };
                if !(0..=1).contains(&on) {
                    return Err(CalEditError::OutOfRange { value: on as f64, lo: 0.0, hi: 1.0 });
                }
                let b = now.first().copied().unwrap_or(0);
                Ok(vec![if on == 1 { b | 1 << bit } else { b & !(1 << bit) }])
            }
            (Store::Number { width, signed, scale }, v) => {
                if !scale.is_finite() || scale == 0.0 {
                    return Err(CalEditError::NotANumber);
                }
                let (lo, hi) = raw_range(width, signed);
                let raw = match v {
                    CalValue::Raw(r) => *r,
                    CalValue::Eng(x) if !x.is_finite() => return Err(CalEditError::NotANumber),
                    // f64::round rounds half away from zero.
                    CalValue::Eng(x) => {
                        let r = (x / scale).round();
                        if r < lo as f64 || r > hi as f64 {
                            return Err(out_of_range(*x, lo, hi, scale));
                        }
                        r as i64
                    }
                    CalValue::Bytes(_) => unreachable!("matched above"),
                };
                if raw < lo || raw > hi {
                    return Err(out_of_range(raw as f64 * scale, lo, hi, scale));
                }
                if let Some(o) = self.order {
                    if o.last {
                        return Err(CalEditError::CurveEnd { point: o.point });
                    }
                    if raw <= o.min {
                        return Err(CalEditError::CurveEnd { point: o.point });
                    }
                    if raw < o.lo || raw > o.hi {
                        return Err(CalEditError::CurveOrder { point: o.point, lo: o.lo as f64 * scale, hi: o.hi as f64 * scale });
                    }
                }
                Ok(match width {
                    Width::Byte => vec![raw as u8],
                    Width::Word => (raw as u16).to_le_bytes().to_vec(),
                })
            }
        }
    }
}

fn out_of_range(value: f64, lo: i64, hi: i64, scale: f64) -> CalEditError {
    let (a, b) = (lo as f64 * scale, hi as f64 * scale);
    CalEditError::OutOfRange { value, lo: a.min(b), hi: a.max(b) }
}

pub fn width_bytes(w: Width) -> usize {
    match w {
        Width::Byte => 1,
        Width::Word => 2,
    }
}

/// The raw values a width and sign can store.
pub fn raw_range(width: Width, signed: bool) -> (i64, i64) {
    match (width, signed) {
        (Width::Byte, false) => (0, 0xFF),
        (Width::Byte, true) => (-0x80, 0x7F),
        (Width::Word, false) => (0, 0xFFFF),
        (Width::Word, true) => (-0x8000, 0x7FFF),
    }
}

/// The raw number in `b` (little-endian).
pub fn raw_of(b: &[u8], width: Width, signed: bool) -> i64 {
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    match (width, signed) {
        (Width::Byte, false) => at(0) as i64,
        (Width::Byte, true) => at(0) as i8 as i64,
        (Width::Word, false) => u16::from_le_bytes([at(0), at(1)]) as i64,
        (Width::Word, true) => u16::from_le_bytes([at(0), at(1)]) as i16 as i64,
    }
}

/// Resolves `target` against the verified ledger (`None`: none, or its definition withheld,
/// `withheld`), reading the image's bytes with `rom` where the layout depends on them (a curve's
/// length and its neighbours).
pub fn resolve(ledger: Option<&StrategyLedger>, withheld: bool, rom: &dyn Fn(Addr) -> u8, target: &CalTarget) -> Result<Field, CalEditError> {
    let entries = || match ledger {
        None => Err(CalEditError::NoLedger),
        Some(_) if withheld => Err(CalEditError::DefinitionWithheld),
        Some(l) => Ok(l),
    };
    match target {
        CalTarget::Raw { at, width, signed, scale } => Ok(Field::number(*at, *width, *signed, *scale)),
        CalTarget::Bytes { at, len } => {
            if *len == 0 || *len > MAX_BYTES {
                return Err(CalEditError::Length { max: MAX_BYTES });
            }
            Ok(Field { at: *at, len: *len, store: Store::Bytes, in_code: false, order: None })
        }
        CalTarget::Scalar { id, index } => {
            let s = entries()?.scalar(id).ok_or_else(|| CalEditError::UnknownEntry { kind: "scalar", id: id.clone() })?;
            let at = s.at().ok_or_else(|| CalEditError::NoAddress { id: id.clone() })?;
            let width = s.width.ok_or_else(|| CalEditError::NoWidth { id: id.clone() })?;
            let count = s.count.max(1);
            if *index >= count {
                return Err(CalEditError::Index { what: "element", index: *index, len: count });
            }
            let mut f = Field::number(at.offset((index * width_bytes(width)) as u16), width, s.signed, s.scale.unwrap_or(1.0));
            f.in_code = s.region == Region::Code;
            Ok(f)
        }
        CalTarget::Flag { id } => {
            let fl = entries()?.flags.iter().find(|f| f.id == *id).ok_or_else(|| CalEditError::UnknownEntry { kind: "flag", id: id.clone() })?;
            Ok(Field { at: Addr { bank: fl.bank, addr: fl.addr }, len: 1, store: Store::Bit(fl.bit & 7), in_code: false, order: None })
        }
        CalTarget::TableCell { id, row, col } => {
            let t = &entries()?.table(id).ok_or_else(|| CalEditError::UnknownEntry { kind: "table", id: id.clone() })?.def;
            let (nr, nc) = (t.nrows(), t.ncols());
            if *row >= nr {
                return Err(CalEditError::Index { what: "row", index: *row, len: nr });
            }
            if *col >= nc {
                return Err(CalEditError::Index { what: "column", index: *col, len: nc });
            }
            Ok(Field::number(t.at().offset((row * nc + col) as u16), Width::Byte, t.signed, t.scale))
        }
        CalTarget::CurvePoint { id, point, axis } => {
            let c = &entries()?.function(id).ok_or_else(|| CalEditError::UnknownEntry { kind: "curve", id: id.clone() })?.def;
            curve_field(Addr { bank: c.bank, addr: c.addr }, c.width, (c.x_signed, c.y_signed), (c.x_scale, c.y_scale), *point, *axis, rom)
        }
    }
}

/// The stored pairs of a curve at `at`, raw X, in stored order down to the pair whose X is the
/// type's minimum (as [`crate::tables::read_function`] reads them; at most 64).
pub fn curve_xs(at: Addr, width: Width, x_signed: bool, rom: &dyn Fn(Addr) -> u8) -> Vec<i64> {
    let (step, wb) = (2 * width_bytes(width) as u16, width_bytes(width));
    let min = raw_range(width, x_signed).0;
    let mut xs = Vec::new();
    for i in 0..64u16 {
        let a = at.offset(i * step);
        let b: Vec<u8> = (0..wb).map(|k| rom(a.offset(k as u16))).collect();
        let x = raw_of(&b, width, x_signed);
        xs.push(x);
        if x <= min {
            break;
        }
    }
    xs
}

fn curve_field(at: Addr, width: Width, signed: (bool, bool), scale: (f64, f64), point: usize, axis: CurveAxis, rom: &dyn Fn(Addr) -> u8) -> Result<Field, CalEditError> {
    let xs = curve_xs(at, width, signed.0, rom);
    if point >= xs.len() {
        return Err(CalEditError::Index { what: "point", index: point, len: xs.len() });
    }
    let wb = width_bytes(width);
    let pair = at.offset((point * 2 * wb) as u16);
    Ok(match axis {
        CurveAxis::Y => Field::number(pair.offset(wb as u16), width, signed.1, scale.1),
        CurveAxis::X => {
            let (lo_raw, hi_raw) = raw_range(width, signed.0);
            let last = point + 1 == xs.len();
            let hi = if point == 0 { hi_raw } else { xs[point - 1] };
            let lo = if last { lo_raw } else { xs[point + 1] };
            let mut f = Field::number(pair, width, signed.0, scale.0);
            f.order = Some(CurveOrder { point, lo, hi, min: lo_raw, last });
            f
        }
    })
}

// ------------------------------------------------------------------- views for front ends

/// One ledger constant as the Constants view lists it: a scalar's element, or a flag
/// (`Session::constants`). Values are in the entry's units, read from the image's own bytes
/// (under a host patch, the image's byte).
#[derive(Clone, Debug, PartialEq)]
pub struct ConstantRow {
    /// What an edit of it names (`set_cal`).
    pub target: CalTarget,
    /// `scalar.<id>` or `flag.<id>`.
    pub entry: String,
    pub name: String,
    /// The element, for a scalar of more than one (`count` > 1).
    pub index: Option<usize>,
    pub at: Option<Addr>,
    /// How its bytes hold it; `None` for a fixed value with no address.
    pub store: Option<Store>,
    pub unit: String,
    /// Now.
    pub value: Option<f64>,
    /// As loaded, where it differs from now.
    pub was: Option<f64>,
    /// In the ledger's reference member.
    pub reference: Option<f64>,
    /// The ledger's evidence label for the entry (shown only where the UI shows evidence).
    pub label: crate::defs::Label,
    /// Why it cannot be edited here (a fixed value, code, a withheld definition), if so.
    pub locked: Option<CalEditError>,
    /// A host route (PATS) holds one of its bytes on the bus: the module sees the patch, the
    /// value shown is the image's.
    pub host_patched: bool,
}

/// One run of bytes that differ from the image as loaded (`Session::net_changes`).
#[derive(Clone, Debug, PartialEq)]
pub struct NetChange {
    pub at: Addr,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
    /// What owns the bytes: a ledger entry's kind, else the program database's or the
    /// address's (`crate::regions::RegionKind::name`); `None` without a region map.
    pub kind: Option<&'static str>,
    /// The owning ledger entry (`table.spark_base`) and its name.
    pub entry: Option<String>,
    pub name: Option<String>,
    /// The entry's elements in the run, each before and after.
    pub values: Vec<NetValue>,
}

/// One changed element of a ledger entry.
#[derive(Clone, Debug, PartialEq)]
pub struct NetValue {
    pub target: CalTarget,
    pub was: f64,
    pub value: f64,
}

impl NetChange {
    /// What a revert of the whole run names: its entry's changed elements, or its bytes.
    pub fn revert_targets(&self) -> Vec<CalTarget> {
        if self.values.is_empty() {
            vec![CalTarget::Bytes { at: self.at, len: self.old.len() }]
        } else {
            self.values.iter().map(|v| v.target.clone()).collect()
        }
    }
}

// ------------------------------------------------------------------- the request form
//
// One edit is an object: `target` names it (`scalar.<id>`, `flag.<id>`, `table.<id>`,
// `function.<id>` for a curve (`curve.<id>` is taken too), `raw` or `bytes`) with the fields that
// kind takes (`index`; `row`, `col`; `point`, `axis` "x" or "y"; `addr`, `width` "byte" or
// "word", `signed`, `scale`; `addr`, `len`), and one of `value` (in the target's units), `raw`
// (the stored number) or `bytes` (for `bytes`). The command log writes edits this way and
// `eec-bench` reads them, so a log replays.

use crate::session::Value;

/// The request form of `target`'s fields (without the value).
pub fn target_fields(target: &CalTarget) -> Vec<(String, Value)> {
    let s = |k: &str, v: Value| (k.to_string(), v);
    match target {
        CalTarget::Scalar { id, index } => {
            let mut f = vec![s("target", format!("scalar.{id}").into())];
            if *index > 0 {
                f.push(s("index", (*index).into()));
            }
            f
        }
        CalTarget::Flag { id } => vec![s("target", format!("flag.{id}").into())],
        CalTarget::TableCell { id, row, col } => vec![s("target", format!("table.{id}").into()), s("row", (*row).into()), s("col", (*col).into())],
        CalTarget::CurvePoint { id, point, axis } => {
            vec![s("target", format!("function.{id}").into()), s("point", (*point).into()), s("axis", if *axis == CurveAxis::X { "x" } else { "y" }.into())]
        }
        CalTarget::Raw { at, width, signed, scale } => vec![
            s("target", "raw".into()),
            s("addr", at.to_string().into()),
            s("width", if *width == Width::Word { "word" } else { "byte" }.into()),
            s("signed", (*signed).into()),
            s("scale", Value::Num(*scale)),
        ],
        CalTarget::Bytes { at, len } => vec![s("target", "bytes".into()), s("addr", at.to_string().into()), s("len", (*len).into())],
    }
}

/// The request form of one edit.
pub fn edit_value(target: &CalTarget, value: &CalValue) -> Value {
    let mut f = target_fields(target);
    match (target, value) {
        // A byte run's length is its bytes'.
        (CalTarget::Bytes { .. }, CalValue::Bytes(b)) => {
            f.retain(|(k, _)| k != "len");
            f.push(("bytes".into(), Value::List(b.iter().map(|&x| Value::Int(x as i64)).collect())));
        }
        (_, CalValue::Bytes(b)) => f.push(("bytes".into(), Value::List(b.iter().map(|&x| Value::Int(x as i64)).collect()))),
        (_, CalValue::Eng(x)) => f.push(("value".into(), Value::Num(*x))),
        (_, CalValue::Raw(r)) => f.push(("raw".into(), Value::Int(*r))),
    }
    Value::Map(f)
}

/// Reads an object's fields, refusing any it does not know.
struct Obj<'a> {
    fields: &'a [(String, Value)],
    known: &'static [&'static str],
}

impl<'a> Obj<'a> {
    fn new(v: &'a Value, known: &'static [&'static str]) -> Result<Obj<'a>, String> {
        let Value::Map(fields) = v else { return Err("an edit is an object like {\"target\":\"scalar.id\",\"value\":1}".into()) };
        if let Some((k, _)) = fields.iter().find(|(k, _)| !known.contains(&k.as_str())) {
            return Err(format!("unknown field '{k}' (an edit takes {})", known.join(", ")));
        }
        Ok(Obj { fields, known })
    }

    fn get(&self, k: &str) -> Option<&'a Value> {
        debug_assert!(self.known.contains(&k));
        self.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v).filter(|v| **v != Value::Null)
    }

    fn usize(&self, k: &str) -> Result<Option<usize>, String> {
        self.get(k).map(|v| v.as_i64().filter(|&n| n >= 0).map(|n| n as usize).ok_or_else(|| format!("'{k}' must be a whole number from 0"))).transpose()
    }

    fn req_usize(&self, k: &str, what: &str) -> Result<usize, String> {
        self.usize(k)?.ok_or_else(|| format!("{what} needs '{k}'"))
    }

    fn addr(&self) -> Result<Addr, String> {
        match self.get("addr") {
            Some(Value::Str(s)) => Addr::parse_loose(s).map_err(|e| format!("'addr' {e}")),
            Some(Value::Int(n)) if (0..=0xFFFF).contains(n) => Ok(Addr::plain(*n as u16)),
            Some(_) => Err("'addr' must be an address such as \"0x3000\" or \"1:0x2067\"".into()),
            None => Err("this target needs 'addr'".into()),
        }
    }
}

const FIELDS: &[&str] = &["target", "index", "row", "col", "point", "axis", "addr", "width", "signed", "scale", "len", "value", "raw", "bytes"];

/// A target from its request form (`edit` fields may be present; they are the caller's).
fn target_of(o: &Obj, len_from_bytes: Option<usize>) -> Result<CalTarget, String> {
    let name = o.get("target").and_then(Value::as_str).ok_or("an edit needs 'target': scalar.<id>, flag.<id>, table.<id>, function.<id>, raw or bytes")?;
    let id = |p: &str| name.strip_prefix(p).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(id) = id("scalar.") {
        return Ok(CalTarget::Scalar { id, index: o.usize("index")?.unwrap_or(0) });
    }
    if let Some(id) = id("flag.") {
        return Ok(CalTarget::Flag { id });
    }
    if let Some(id) = id("table.") {
        return Ok(CalTarget::TableCell { id, row: o.req_usize("row", "a table cell")?, col: o.req_usize("col", "a table cell")? });
    }
    // `function.<id>` is the ledger's (and the region map's) name for a curve; `curve.<id>` too.
    if let Some(id) = id("function.").or_else(|| id("curve.")) {
        let axis = match o.get("axis").and_then(Value::as_str) {
            Some("x") => CurveAxis::X,
            Some("y") => CurveAxis::Y,
            _ => return Err("a curve point needs 'axis': \"x\" or \"y\"".into()),
        };
        return Ok(CalTarget::CurvePoint { id, point: o.req_usize("point", "a curve point")?, axis });
    }
    match name {
        "raw" => {
            let width = match o.get("width").and_then(Value::as_str) {
                Some("byte") => Width::Byte,
                Some("word") => Width::Word,
                _ => return Err("a raw target needs 'width': \"byte\" or \"word\"".into()),
            };
            let signed = match o.get("signed") {
                None => false,
                Some(v) => v.as_bool().ok_or("'signed' must be true or false")?,
            };
            let scale = match o.get("scale") {
                None => 1.0,
                Some(v) => v.as_f64().ok_or("'scale' must be a number")?,
            };
            Ok(CalTarget::Raw { at: o.addr()?, width, signed, scale })
        }
        "bytes" => {
            let len = match (o.usize("len")?, len_from_bytes) {
                (Some(n), Some(m)) if n != m => return Err(format!("'len' {n} is not the {m} bytes given")),
                (Some(n), _) | (None, Some(n)) => n,
                (None, None) => return Err("a byte run needs 'len'".into()),
            };
            Ok(CalTarget::Bytes { at: o.addr()?, len })
        }
        other => Err(format!("unknown target '{other}': scalar.<id>, flag.<id>, table.<id>, function.<id>, raw or bytes")),
    }
}

/// One edit from its request form.
pub fn edit_from_value(v: &Value) -> Result<(CalTarget, CalValue), String> {
    let o = Obj::new(v, FIELDS)?;
    let value = match (o.get("value"), o.get("raw"), o.get("bytes")) {
        (Some(x), None, None) => CalValue::Eng(x.as_f64().ok_or("'value' must be a number")?),
        (None, Some(r), None) => CalValue::Raw(r.as_i64().ok_or("'raw' must be a whole number")?),
        (None, None, Some(Value::List(b))) => {
            let bytes = b.iter().map(|x| x.as_i64().filter(|n| (0..=255).contains(n)).map(|n| n as u8)).collect::<Option<Vec<u8>>>();
            CalValue::Bytes(bytes.ok_or("'bytes' must be a list of 0-255")?)
        }
        _ => return Err("an edit takes exactly one of 'value', 'raw' or 'bytes'".into()),
    };
    let n = match &value {
        CalValue::Bytes(b) => Some(b.len()),
        _ => None,
    };
    Ok((target_of(&o, n)?, value))
}

/// One target (no value) from its request form, for a revert.
pub fn target_from_value(v: &Value) -> Result<CalTarget, String> {
    let o = Obj::new(v, FIELDS)?;
    if o.get("value").is_some() || o.get("raw").is_some() || o.get("bytes").is_some() {
        return Err("a revert names targets only, with no value".into());
    }
    target_of(&o, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(width: Width, signed: bool, scale: f64) -> Field {
        Field::number(Addr::plain(0x3000), width, signed, scale)
    }

    #[test]
    fn engineering_values_round_half_away_from_zero_and_read_back() {
        let f = num(Width::Word, true, 0.25);
        assert_eq!(f.encode(&CalValue::Eng(14.7), &[0, 0]), Ok((59i16 as u16).to_le_bytes().to_vec()));
        assert_eq!(f.decode(&f.encode(&CalValue::Eng(14.7), &[0, 0]).unwrap()), 14.75, "what is shown is what is stored");
        assert_eq!(f.encode(&CalValue::Eng(0.125), &[0, 0]), Ok(vec![1, 0]), "half rounds away from zero");
        assert_eq!(f.encode(&CalValue::Eng(-0.125), &[0, 0]), Ok((-1i16 as u16).to_le_bytes().to_vec()));
    }

    #[test]
    fn each_width_and_sign_refuses_past_its_range() {
        for (w, s, lo, hi) in [(Width::Byte, false, 0, 255), (Width::Byte, true, -128, 127), (Width::Word, false, 0, 65535), (Width::Word, true, -32768, 32767)] {
            let f = num(w, s, 1.0);
            let n = width_bytes(w);
            assert!(f.encode(&CalValue::Raw(lo), &vec![0; n]).is_ok());
            assert!(f.encode(&CalValue::Raw(hi), &vec![0; n]).is_ok());
            assert_eq!(f.encode(&CalValue::Raw(hi + 1), &vec![0; n]), Err(CalEditError::OutOfRange { value: (hi + 1) as f64, lo: lo as f64, hi: hi as f64 }));
            assert!(matches!(f.encode(&CalValue::Eng(lo as f64 - 1.0), &vec![0; n]), Err(CalEditError::OutOfRange { .. })));
        }
        assert_eq!(num(Width::Byte, false, 0.5).encode(&CalValue::Eng(128.0), &[0]), Err(CalEditError::OutOfRange { value: 128.0, lo: 0.0, hi: 127.5 }));
        assert_eq!(num(Width::Byte, false, 1.0).encode(&CalValue::Eng(f64::NAN), &[0]), Err(CalEditError::NotANumber));
        assert_eq!(num(Width::Byte, false, 0.0).encode(&CalValue::Eng(1.0), &[0]), Err(CalEditError::NotANumber));
    }

    #[test]
    fn a_flag_changes_its_one_bit() {
        let f = Field { at: Addr::plain(0x3000), len: 1, store: Store::Bit(3), in_code: false, order: None };
        assert_eq!(f.encode(&CalValue::Raw(1), &[0b1010_0001]), Ok(vec![0b1010_1001]));
        assert_eq!(f.encode(&CalValue::Eng(0.0), &[0b1010_1001]), Ok(vec![0b1010_0001]));
        assert_eq!(f.decode(&[0b0000_1000]), 1.0);
        assert!(matches!(f.encode(&CalValue::Raw(2), &[0]), Err(CalEditError::OutOfRange { .. })));
        assert!(matches!(f.encode(&CalValue::Eng(0.5), &[0]), Err(CalEditError::OutOfRange { .. })));
    }

    #[test]
    fn bytes_take_bytes_of_their_length() {
        let f = resolve(None, false, &|_| 0, &CalTarget::Bytes { at: Addr::plain(0x3000), len: 2 }).unwrap();
        assert_eq!(f.encode(&CalValue::Bytes(vec![1, 2]), &[0, 0]), Ok(vec![1, 2]));
        assert!(matches!(f.encode(&CalValue::Bytes(vec![1]), &[0, 0]), Err(CalEditError::WrongValue(_))));
        assert!(matches!(f.encode(&CalValue::Raw(1), &[0, 0]), Err(CalEditError::WrongValue(_))));
        assert_eq!(resolve(None, false, &|_| 0, &CalTarget::Bytes { at: Addr::plain(0x3000), len: 0 }), Err(CalEditError::Length { max: MAX_BYTES }));
    }

    #[test]
    fn entries_need_a_ledger() {
        let t = CalTarget::Scalar { id: "x".into(), index: 0 };
        assert_eq!(resolve(None, false, &|_| 0, &t), Err(CalEditError::NoLedger));
    }

    /// A byte curve, X descending 200, 100, 50, 0 (0 ends it): an X keeps between its neighbours,
    /// the last X is not edited, and no other X may take 0.
    #[test]
    fn a_curve_x_keeps_the_stored_order() {
        let bytes = [200u8, 10, 100, 20, 50, 30, 0, 40, 0xAA, 0xAA];
        let rom = |a: Addr| bytes.get((a.addr - 0x3000) as usize).copied().unwrap_or(0xFF);
        assert_eq!(curve_xs(Addr::plain(0x3000), Width::Byte, false, &rom), vec![200, 100, 50, 0]);
        let x = |p| curve_field(Addr::plain(0x3000), Width::Byte, (false, false), (1.0, 1.0), p, CurveAxis::X, &rom).unwrap();
        assert_eq!(x(1).encode(&CalValue::Raw(150), &[100]), Ok(vec![150]));
        assert_eq!(x(1).encode(&CalValue::Raw(200), &[100]), Ok(vec![200]), "equal to a neighbour keeps the order");
        assert_eq!(x(1).encode(&CalValue::Raw(201), &[100]), Err(CalEditError::CurveOrder { point: 1, lo: 50.0, hi: 200.0 }));
        assert_eq!(x(2).encode(&CalValue::Raw(0), &[50]), Err(CalEditError::CurveEnd { point: 2 }));
        assert_eq!(x(3).encode(&CalValue::Raw(10), &[0]), Err(CalEditError::CurveEnd { point: 3 }));
        assert_eq!(x(0).encode(&CalValue::Raw(255), &[200]), Ok(vec![255]), "the first X may rise to the type's top");
        let y = curve_field(Addr::plain(0x3000), Width::Byte, (false, false), (1.0, 0.5), 3, CurveAxis::Y, &rom).unwrap();
        assert_eq!((y.at, y.encode(&CalValue::Eng(21.0), &[40])), (Addr::plain(0x3007), Ok(vec![42])), "Y of the last pair is free");
        assert_eq!(curve_field(Addr::plain(0x3000), Width::Byte, (false, false), (1.0, 1.0), 4, CurveAxis::Y, &rom), Err(CalEditError::Index { what: "point", index: 4, len: 4 }));
    }

    /// A word curve's pairs are four bytes, X then Y.
    #[test]
    fn a_word_curve_point_is_four_bytes_on() {
        let bytes = [0x00u8, 0x10, 1, 0, 0x00, 0x00, 2, 0];
        let rom = |a: Addr| bytes.get((a.addr - 0x3000) as usize).copied().unwrap_or(0xFF);
        let y = curve_field(Addr::plain(0x3000), Width::Word, (false, false), (1.0, 1.0), 1, CurveAxis::Y, &rom).unwrap();
        assert_eq!((y.at, y.len), (Addr::plain(0x3006), 2));
    }
}
