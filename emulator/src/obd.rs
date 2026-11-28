//! OBD-II parameter IDs and codes as a scan tool reads them (SAE J1979; scan-tool plan SC3, SC4).
//! The PIDs are a definitions file (`definitions/obd/<name>.toml`, schema `obd-pids`), a
//! standard's data read at run time through the bounded TOML reader: nothing here names a PID's
//! meaning. A PID with no row is shown as its raw bytes, never with a guessed scale.

use crate::toml::{parse_toml, Table, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Most PID rows a file may hold (PIDs are one byte).
pub const MAX_PIDS: usize = 256;
/// Most fields a PID may hold.
pub const MAX_FIELDS: usize = 16;
/// Most named states a field may hold.
pub const MAX_STATES: usize = 64;

/// How a field reads the answer's data bytes (A = byte 0).
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// A supported-PID map: bit 7 of byte `at` is PID `base`, bit 0 of the last byte is PID
    /// `base + 8 * len - 1` (J1979 Table A1).
    Map { at: usize, len: usize },
    /// Bytes `[at, at + len)` big-endian, `mask` kept, times `scale` plus `offset`, in `unit`;
    /// the raw value `none` means "not used".
    Value { name: Arc<str>, at: usize, len: usize, mask: Option<u32>, scale: f64, offset: f64, unit: Arc<str>, none: Option<u32> },
    /// Byte `at`'s named bits, bit 7 first ("" = reserved).
    Bits { name: Arc<str>, at: usize, bits: [Arc<str>; 8] },
    /// Byte `at` as one of its named states.
    State { name: Arc<str>, at: usize, states: Vec<(u32, Arc<str>)> },
    /// Two bytes as a diagnostic trouble code (J1979 §6.3.1; $0000 = none).
    Code { name: Arc<str>, at: usize },
}

impl Field {
    fn end(&self) -> usize {
        match self {
            Field::Map { at, len } | Field::Value { at, len, .. } => at + len,
            Field::Bits { at, .. } | Field::State { at, .. } => at + 1,
            Field::Code { at, .. } => at + 2,
        }
    }
}

/// One PID's row.
#[derive(Clone, Debug, PartialEq)]
pub struct PidDef {
    pub pid: u8,
    pub name: Arc<str>,
    /// Data bytes in the answer (after the mode and PID bytes).
    pub bytes: usize,
    pub fields: Vec<Field>,
    pub src: Arc<str>,
}

/// What a field reads from an answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// The PIDs a map says are supported.
    Map(Vec<u8>),
    /// A value; `None` where the raw value means "not used".
    Value { name: Arc<str>, value: Option<f64>, unit: Arc<str> },
    /// The names of the bits set, and how many bits the field names (one: a single flag, shown
    /// on or off).
    Bits { name: Arc<str>, set: Vec<Arc<str>>, named: usize },
    /// The state's name; `None` for a value with no name (shown raw).
    State { name: Arc<str>, state: Option<Arc<str>>, raw: u32 },
    /// The code, `None` for $0000.
    Code { name: Arc<str>, code: Option<Dtc> },
}

impl PidDef {
    /// The readings of an answer's data bytes (after the mode and PID); `None` when the answer is
    /// shorter than the row says.
    pub fn decode(&self, data: &[u8]) -> Option<Vec<Reading>> {
        if data.len() < self.bytes {
            return None;
        }
        let raw = |at: usize, len: usize| data[at..at + len].iter().fold(0u32, |v, &b| v << 8 | u32::from(b));
        Some(
            self.fields
                .iter()
                .map(|f| match f {
                    Field::Map { at, len } => Reading::Map(supported(self.pid.wrapping_add(1), &data[*at..at + len])),
                    Field::Value { name, at, len, mask, scale, offset, unit, none } => {
                        let r = raw(*at, *len) & mask.unwrap_or(u32::MAX);
                        Reading::Value { name: name.clone(), value: (Some(r) != *none).then(|| f64::from(r) * scale + offset), unit: unit.clone() }
                    }
                    Field::Bits { name, at, bits } => Reading::Bits {
                        name: name.clone(),
                        set: (0..8).filter(|i| data[*at] >> (7 - i) & 1 == 1 && !bits[*i].is_empty()).map(|i| bits[i].clone()).collect(),
                        named: bits.iter().filter(|b| !b.is_empty()).count(),
                    },
                    Field::State { name, at, states } => {
                        let r = u32::from(data[*at]);
                        Reading::State { name: name.clone(), state: states.iter().find(|(v, _)| *v == r).map(|(_, s)| s.clone()), raw: r }
                    }
                    Field::Code { name, at } => {
                        let c = u16::from(data[*at]) << 8 | u16::from(data[at + 1]);
                        Reading::Code { name: name.clone(), code: (c != 0).then_some(Dtc(c)) }
                    }
                })
                .collect(),
        )
    }
}

/// The PIDs a supported-PID map offers: bit 7 of the first byte is PID `first`.
pub fn supported(first: u8, map: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    for (i, b) in map.iter().enumerate() {
        for bit in 0..8 {
            if b >> (7 - bit) & 1 == 1 {
                v.push(first.wrapping_add((i * 8 + bit) as u8));
            }
        }
    }
    v
}

/// A diagnostic trouble code as two bytes on the wire: the system in bits 15-14 (P, C, B, U),
/// the first digit in bits 13-12, three hex digits below (J1979 §6.3.1, Figure 14, PDF 44; the
/// letters of 01-11 are SAE J2012's, INFERENCE as `tests/ruth_obd.rs` decodes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dtc(pub u16);

impl fmt::Display for Dtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let system = ['P', 'C', 'B', 'U'][usize::from(self.0 >> 14)];
        write!(f, "{system}{:04X}", self.0 & 0x3FFF)
    }
}

/// Why a PID file is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PidFileError {
    pub file: String,
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for PidFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} line {}: {}", self.file, self.line, self.reason)
    }
}

impl std::error::Error for PidFileError {}

/// A PID file: the rows by PID.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PidDefs {
    pub source: Arc<str>,
    pub pids: BTreeMap<u8, PidDef>,
}

impl PidDefs {
    pub fn get(&self, pid: u8) -> Option<&PidDef> {
        self.pids.get(&pid)
    }

    /// Parses `text` (the file `file`, for refusals).
    pub fn parse(text: &str, file: &str) -> Result<PidDefs, PidFileError> {
        let err = |line: usize, reason: String| PidFileError { file: file.to_string(), line, reason };
        let root = parse_toml(text).map_err(|e| err(e.line, e.msg))?;
        let head = match root.get("file") {
            Some(Value::Table(t)) => t,
            _ => return Err(err(1, "no [file] table".into())),
        };
        if head.get("schema").and_then(Value::as_str) != Some("obd-pids") {
            return Err(err(line_of(&root, "file"), "file.schema is not \"obd-pids\"".into()));
        }
        let source: Arc<str> = head.get("source").and_then(Value::as_str).unwrap_or("").into();
        let Some(Value::Table(rows)) = root.get("pid") else { return Err(err(1, "no [pid.*] rows".into())) };
        if rows.entries.len() > MAX_PIDS {
            return Err(err(1, format!("more than {MAX_PIDS} PIDs")));
        }
        let mut pids = BTreeMap::new();
        for e in &rows.entries {
            let line = e.line;
            let pid = u8::from_str_radix(&e.key, 16).ok().filter(|_| e.key.len() == 2).ok_or_else(|| err(line, format!("pid.{}: a PID is two hex digits", e.key)))?;
            let Value::Table(t) = &e.value else { return Err(err(line, format!("pid.{}: not a table", e.key))) };
            let at = |k: &str| t.entries.iter().find(|x| x.key == k).map_or(line, |x| x.line);
            let name: Arc<str> = t.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| err(line, format!("pid.{}: no name", e.key)))?.into();
            let src: Arc<str> = t.get("src").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| err(line, format!("pid.{}: no src", e.key)))?.into();
            let bytes = t.get("bytes").and_then(Value::as_int).filter(|b| (1..=4).contains(b)).ok_or_else(|| err(at("bytes"), format!("pid.{}: bytes is 1 to 4", e.key)))? as usize;
            let Some(Value::Array(fs)) = t.get("fields") else { return Err(err(line, format!("pid.{}: no fields", e.key))) };
            if fs.is_empty() || fs.len() > MAX_FIELDS {
                return Err(err(at("fields"), format!("pid.{}: 1 to {MAX_FIELDS} fields", e.key)));
            }
            let mut fields = Vec::new();
            for f in fs {
                let Value::Table(f) = f else { return Err(err(at("fields"), format!("pid.{}: a field is an inline table", e.key))) };
                let field = field(f).map_err(|r| err(at("fields"), format!("pid.{}: {r}", e.key)))?;
                if field.end() > bytes {
                    return Err(err(at("fields"), format!("pid.{}: a field reads past byte {bytes}", e.key)));
                }
                fields.push(field);
            }
            pids.insert(pid, PidDef { pid, name, bytes, fields, src });
        }
        Ok(PidDefs { source, pids })
    }

    /// The file `<name>.toml` under `definitions/obd/`, looked for up the folders from each place
    /// in `near` (the ledger's file, then the working folder), as the engine files are found.
    pub fn find(name: &str, near: &[&Path]) -> Option<PathBuf> {
        let file = format!("{name}.toml");
        near.iter().flat_map(|p| p.ancestors()).flat_map(|a| [a.join("emulator/definitions/obd").join(&file), a.join("definitions/obd").join(&file)]).find(|p| p.is_file())
    }

    /// Reads (within [`crate::bounded::MAX_TEXT_BYTES`]) and parses `path`.
    pub fn load(path: &Path) -> Result<PidDefs, PidFileError> {
        let file = path.display().to_string();
        let text = crate::bounded::read_text(path, crate::bounded::MAX_TEXT_BYTES).map_err(|e| PidFileError { file: file.clone(), line: 0, reason: e.to_string() })?;
        PidDefs::parse(&text, &file)
    }

    /// The file `<name>` found near `near` and parsed.
    pub fn for_name(name: &str, near: &[&Path]) -> Result<PidDefs, PidFileError> {
        let path = PidDefs::find(name, near).ok_or_else(|| PidFileError { file: format!("definitions/obd/{name}.toml"), line: 0, reason: "not found beside the ledger or the working folder".into() })?;
        PidDefs::load(&path)
    }
}

fn line_of(t: &Table, key: &str) -> usize {
    t.entries.iter().find(|e| e.key == key).map_or(1, |e| e.line)
}

fn field(f: &Table) -> Result<Field, String> {
    let int = |k: &str| f.get(k).and_then(Value::as_int);
    let at = int("at").filter(|a| (0..4).contains(a)).ok_or("a field's at is 0 to 3")? as usize;
    let name = || -> Result<Arc<str>, String> { f.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).map(Arc::from).ok_or_else(|| "a field has no name".to_string()) };
    Ok(match f.get("kind").and_then(Value::as_str) {
        Some("map") => Field::Map { at, len: int("len").filter(|l| (1..=4).contains(l)).ok_or("a map's len is 1 to 4")? as usize },
        Some("value") => Field::Value {
            name: name()?,
            at,
            len: int("len").filter(|l| (1..=4).contains(l)).ok_or("a value's len is 1 to 4")? as usize,
            mask: int("mask").map(|m| u32::try_from(m).map_err(|_| "a mask is 0 to 2^32 - 1")).transpose()?,
            scale: f.get("scale").and_then(Value::as_f64).filter(|s| s.is_finite()).ok_or("a value has no scale")?,
            offset: f.get("offset").and_then(Value::as_f64).filter(|s| s.is_finite()).ok_or("a value has no offset")?,
            unit: f.get("unit").and_then(Value::as_str).ok_or("a value has no unit (\"\" for none)")?.into(),
            none: int("none").map(|m| u32::try_from(m).map_err(|_| "none is 0 to 2^32 - 1")).transpose()?,
        },
        Some("bits") => {
            let Some(Value::Array(b)) = f.get("bits") else { return Err("bits names eight bits".into()) };
            let names: Vec<Arc<str>> = b.iter().map(|x| x.as_str().map(Arc::from)).collect::<Option<_>>().ok_or("bits are strings")?;
            Field::Bits { name: name()?, at, bits: names.try_into().map_err(|_| "bits names eight bits, bit 7 first")? }
        }
        Some("state") => {
            let Some(Value::Array(s)) = f.get("states") else { return Err("a state field has no states".into()) };
            if s.len() > MAX_STATES {
                return Err(format!("at most {MAX_STATES} states"));
            }
            let states = s
                .iter()
                .map(|p| match p {
                    Value::Array(p) if p.len() == 2 => Some((u32::try_from(p[0].as_int()?).ok()?, Arc::from(p[1].as_str()?))),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .ok_or("a state is [value, name]")?;
            Field::State { name: name()?, at, states }
        }
        Some("code") => Field::Code { name: name()?, at },
        _ => return Err("a field's kind is map, value, bits, state or code".into()),
    })
}
