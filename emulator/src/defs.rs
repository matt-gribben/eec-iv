//! Engine, hardware, vehicle, environment and build definitions: a dependency-free loader for
//! the TOML subset of `docs/plans/engine-physics.md` §6, the schema checks and label rules, and
//! the refusal of a build that lacks a field the plant needs.
//!
//! **TOML subset** (§6.1): `[a.b]` headers, bare keys, quoted keys (dotted ones only in a
//! build's `[overrides]`), single-line inline tables, arrays (nested numeric arrays included),
//! basic strings, integers, floats, booleans, comments. Dates, multi-line and literal strings,
//! dotted keys and arrays of tables are refused with the line named.
//!
//! **Field form:** every field is an inline table `{ v, unit, label, src }` (ratings may add
//! `rpm`). `label` is exactly FACT, INFERENCE or UNKNOWN; an UNKNOWN field carries no `v`, and a
//! FACT or INFERENCE field must carry one. Fields under `[model]` are always INFERENCE. A `src`
//! that names a `S-…` key must find it in the file's `[sources]`. Units are converted to SI by
//! [`unit_si`]; crank angles stay in degrees and engine speed in RPM.
//!
//! **Curves** are sub-tables with `label`, `src` and `origin`: `"part"` (published or measured
//! for the part), `"model"` (a placeholder shape, INFERENCE only), or `"cal:<catch>@0x<addr>"` /
//! `"cal:<catch>"` (read from a strategy's calibration through its ledger: no arrays in the file).
//! An UNKNOWN curve has neither origin nor arrays. Each hardware curve has a role with fixed axes
//! ([`curve_role`]): a resolved [`Curve`] is always in that direction and in SI, whatever its
//! origin, and a curve written in other units is refused.
//!
//! **Builds** name a strategy, engine, hardware and vehicle. [`DefSet::build`] applies
//! `[overrides]` (to any of the three layers, and only to a path the layer has or the plant
//! reads), resolves `cal:` curves against the [`Ledger`]s given (today only the A9L stub,
//! [`A9L_LEDGER`]) and refuses with every missing or invalid field named.

use std::fmt;
use std::path::Path;

use crate::cycle::{ChenFlynn, FuelProps};

// ---------------------------------------------------------------------------------------------
// TOML subset parser
// ---------------------------------------------------------------------------------------------

/// A parsed TOML value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Array(Vec<Value>),
    Table(Table),
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// A flat numeric array.
    pub fn as_f64_vec(&self) -> Option<Vec<f64>> {
        match self {
            Value::Array(a) => a.iter().map(Value::as_f64).collect(),
            _ => None,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Value::Str(_) => "string",
            Value::Int(_) => "integer",
            Value::Float(_) => "float",
            Value::Bool(_) => "boolean",
            Value::Array(_) => "array",
            Value::Table(_) => "table",
        }
    }
}

/// One `key = value` (or sub-table) with where it was written.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    /// Written as a quoted key.
    pub quoted: bool,
    pub value: Value,
    /// 1-based source line.
    pub line: usize,
}

/// A table in file order. Keys are unique.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    /// Defined by its own `[header]` (a second header for it is an error).
    explicit: bool,
    /// Written as an inline `{ … }` table.
    inline: bool,
}

impl Table {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|e| e.key == key).map(|e| &e.value)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.entries.iter_mut().find(|e| e.key == key).map(|e| &mut e.value)
    }

    pub fn is_inline(&self) -> bool {
        self.inline
    }
}

/// A syntax error, with the 1-based line.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    line: usize,
}

impl<'a> Parser<'a> {
    fn err<T>(&self, msg: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError { line: self.line, msg: msg.into() })
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn peek_at(&self, k: usize) -> Option<u8> {
        self.s.get(self.i + k).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\t' || c == b'\r' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) {
        if self.peek() == Some(b'#') {
            while let Some(c) = self.peek() {
                if c == b'\n' {
                    break;
                }
                self.i += 1;
            }
        }
    }

    /// Whitespace, comments and newlines (inside arrays and between statements).
    fn skip_ws_nl(&mut self) {
        loop {
            self.skip_ws();
            self.skip_comment();
            if self.peek() == Some(b'\n') {
                self.i += 1;
                self.line += 1;
            } else {
                break;
            }
        }
    }

    /// After a statement: optional whitespace and comment, then a newline or the end.
    fn end_of_line(&mut self) -> Result<(), ParseError> {
        self.skip_ws();
        self.skip_comment();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.i += 1;
                self.line += 1;
                Ok(())
            }
            Some(c) => self.err(format!("unexpected '{}' after the value", c as char)),
        }
    }

    fn bare_key_char(c: u8) -> bool {
        c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
    }

    /// One key segment: bare or a basic string.
    fn key(&mut self) -> Result<(String, bool), ParseError> {
        match self.peek() {
            Some(b'"') => Ok((self.basic_string()?, true)),
            Some(b'\'') => self.err("literal (single-quoted) strings are not supported"),
            Some(c) if Self::bare_key_char(c) => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if Self::bare_key_char(c)) {
                    self.i += 1;
                }
                Ok((String::from_utf8_lossy(&self.s[start..self.i]).into_owned(), false))
            }
            _ => self.err("expected a key"),
        }
    }

    fn basic_string(&mut self) -> Result<String, ParseError> {
        if self.peek_at(1) == Some(b'"') && self.peek_at(2) == Some(b'"') {
            return self.err("multi-line strings are not supported");
        }
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None | Some(b'\n') => return self.err("unterminated string"),
                Some(b'"') => {
                    self.i += 1;
                    break;
                }
                Some(b'\\') => {
                    let e = self.peek_at(1);
                    self.i += 2;
                    match e {
                        Some(b'"') => out.push(b'"'),
                        Some(b'\\') => out.push(b'\\'),
                        Some(b'n') => out.push(b'\n'),
                        Some(b't') => out.push(b'\t'),
                        Some(b'r') => out.push(b'\r'),
                        Some(b'u') => {
                            let hex = self.s.get(self.i..self.i + 4).unwrap_or(&[]);
                            let code = std::str::from_utf8(hex).ok().and_then(|h| u32::from_str_radix(h, 16).ok());
                            match code.and_then(char::from_u32) {
                                Some(ch) => {
                                    let mut buf = [0u8; 4];
                                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                                    self.i += 4;
                                }
                                None => return self.err("bad \\u escape"),
                            }
                        }
                        _ => return self.err("unsupported escape in string"),
                    }
                }
                Some(c) => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
        String::from_utf8(out).or_else(|_| self.err("string is not UTF-8"))
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        match self.peek() {
            Some(b'"') => Ok(Value::Str(self.basic_string()?)),
            Some(b'\'') => self.err("literal (single-quoted) strings are not supported"),
            Some(b'{') => self.inline_table(),
            Some(b'[') => self.array(),
            Some(b't') | Some(b'f') => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
                    self.i += 1;
                }
                match &self.s[start..self.i] {
                    b"true" => Ok(Value::Bool(true)),
                    b"false" => Ok(Value::Bool(false)),
                    _ => self.err("expected a value"),
                }
            }
            Some(c) if c.is_ascii_digit() || c == b'+' || c == b'-' || c == b'.' => self.number(),
            _ => self.err("expected a value"),
        }
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.' | b'_' | b':')) {
            self.i += 1;
        }
        let tok: String = String::from_utf8_lossy(&self.s[start..self.i]).replace('_', "");
        let digits = tok.trim_start_matches(['+', '-']);
        let date_like = digits.len() > 4 && digits.as_bytes()[..4].iter().all(u8::is_ascii_digit) && digits.as_bytes()[4] == b'-';
        if tok.contains(':') || date_like {
            return self.err(format!("dates and times are not supported ('{tok}')"));
        }
        if digits.starts_with("0x") || digits.starts_with("0o") || digits.starts_with("0b") {
            return self.err(format!("only decimal numbers are supported ('{tok}')"));
        }
        if !digits.starts_with(|c: char| c.is_ascii_digit()) {
            return self.err(format!("not a number: '{tok}'"));
        }
        if !tok.contains(['.', 'e', 'E']) {
            if let Ok(i) = tok.parse::<i64>() {
                return Ok(Value::Int(i));
            }
        }
        match tok.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(Value::Float(f)),
            _ => self.err(format!("not a number: '{tok}'")),
        }
    }

    fn array(&mut self) -> Result<Value, ParseError> {
        self.i += 1;
        let mut out = Vec::new();
        loop {
            self.skip_ws_nl();
            if self.peek() == Some(b']') {
                self.i += 1;
                return Ok(Value::Array(out));
            }
            out.push(self.value()?);
            self.skip_ws_nl();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {}
                _ => return self.err("expected ',' or ']' in array"),
            }
        }
    }

    fn inline_table(&mut self) -> Result<Value, ParseError> {
        self.i += 1;
        let mut t = Table { inline: true, ..Table::default() };
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Value::Table(t));
        }
        loop {
            self.skip_ws();
            if matches!(self.peek(), Some(b'\n') | None) {
                return self.err("inline tables must be on one line");
            }
            let line = self.line;
            let (key, quoted) = self.key()?;
            self.skip_ws();
            if self.peek() == Some(b'.') {
                return self.err("dotted keys inside inline tables are not supported");
            }
            if self.peek() != Some(b'=') {
                return self.err(format!("expected '=' after '{key}'"));
            }
            self.i += 1;
            self.skip_ws();
            if self.peek() == Some(b'\n') {
                return self.err("inline tables must be on one line");
            }
            let value = self.value()?;
            if t.get(&key).is_some() {
                return self.err(format!("duplicate key '{key}'"));
            }
            t.entries.push(Entry { key, quoted, value, line });
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Table(t));
                }
                Some(b'\n') | None => return self.err("inline tables must be on one line"),
                _ => return self.err("expected ',' or '}' in inline table"),
            }
        }
    }

    fn header(&mut self) -> Result<Vec<String>, ParseError> {
        self.i += 1;
        if self.peek() == Some(b'[') {
            return self.err("arrays of tables ([[…]]) are not supported");
        }
        let mut path = Vec::new();
        loop {
            self.skip_ws();
            path.push(self.key()?.0);
            self.skip_ws();
            match self.peek() {
                Some(b'.') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(path);
                }
                _ => return self.err("expected '.' or ']' in table header"),
            }
        }
    }
}

/// Walk to (creating) the table at `path` under `root`.
fn table_at<'t>(root: &'t mut Table, path: &[String], line: usize) -> Result<&'t mut Table, ParseError> {
    let mut cur = root;
    for seg in path {
        if cur.get(seg).is_none() {
            cur.entries.push(Entry { key: seg.clone(), quoted: false, value: Value::Table(Table::default()), line });
        }
        cur = match cur.get_mut(seg) {
            Some(Value::Table(t)) if !t.inline => t,
            _ => return Err(ParseError { line, msg: format!("'{seg}' is already a value, not a table") }),
        };
    }
    Ok(cur)
}

/// Parse the TOML subset. The first syntax error ends the parse.
pub fn parse_toml(src: &str) -> Result<Table, ParseError> {
    let mut p = Parser { s: src.as_bytes(), i: 0, line: 1 };
    let mut root = Table { explicit: true, ..Table::default() };
    let mut current: Vec<String> = Vec::new();
    loop {
        p.skip_ws_nl();
        let Some(c) = p.peek() else { break };
        let line = p.line;
        if c == b'[' {
            let path = p.header()?;
            p.end_of_line()?;
            let t = table_at(&mut root, &path, line)?;
            if t.explicit {
                return Err(ParseError { line, msg: format!("table [{}] defined twice", path.join(".")) });
            }
            t.explicit = true;
            current = path;
            continue;
        }
        let (key, quoted) = p.key()?;
        p.skip_ws();
        if p.peek() == Some(b'.') {
            return p.err("dotted keys are not supported; use a [table] header or a quoted key");
        }
        if p.peek() != Some(b'=') {
            return p.err(format!("expected '=' after '{key}'"));
        }
        p.i += 1;
        p.skip_ws();
        let value = p.value()?;
        p.end_of_line()?;
        let t = table_at(&mut root, &current, line)?;
        if t.get(&key).is_some() {
            return Err(ParseError { line, msg: format!("duplicate key '{key}'") });
        }
        t.entries.push(Entry { key, quoted, value, line });
    }
    Ok(root)
}

// ---------------------------------------------------------------------------------------------
// Labels, units, fields, curves
// ---------------------------------------------------------------------------------------------

/// Evidence label of a definition value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Fact,
    Inference,
    Unknown,
}

impl Label {
    pub fn parse(s: &str) -> Option<Label> {
        match s {
            "FACT" => Some(Label::Fact),
            "INFERENCE" => Some(Label::Inference),
            "UNKNOWN" => Some(Label::Unknown),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Label::Fact => "FACT",
            Label::Inference => "INFERENCE",
            Label::Unknown => "UNKNOWN",
        }
    }
}

/// `(SI unit, factor, offset)` for a unit written in a definition: `si = v·factor + offset`.
/// Crank angles stay in degrees and engine speed in RPM; octane scales stay octane numbers.
pub fn unit_si(unit: &str) -> Option<(&'static str, f64, f64)> {
    const LB: f64 = 0.453_592_37;
    Some(match unit {
        "1" => ("1", 1.0, 0.0),
        "%" => ("1", 0.01, 0.0),
        "deg" => ("deg", 1.0, 0.0),
        "rpm" => ("rpm", 1.0, 0.0),
        "m" => ("m", 1.0, 0.0),
        "mm" => ("m", 1e-3, 0.0),
        "m2" => ("m2", 1.0, 0.0),
        "m3" => ("m3", 1.0, 0.0),
        "cm3" => ("m3", 1e-6, 0.0),
        "L" => ("m3", 1e-3, 0.0),
        "kg" => ("kg", 1.0, 0.0),
        "W" => ("W", 1.0, 0.0),
        "kW" => ("W", 1e3, 0.0),
        "hp" => ("W", 745.699_871_582_270_2, 0.0),
        "PS" => ("W", 735.498_75, 0.0),
        "N*m" => ("N*m", 1.0, 0.0),
        "Pa" => ("Pa", 1.0, 0.0),
        "kPa" => ("Pa", 1e3, 0.0),
        "bar" => ("Pa", 1e5, 0.0),
        "bar*s/m" => ("Pa*s/m", 1e5, 0.0),
        "bar*s2/m2" => ("Pa*s2/m2", 1e5, 0.0),
        "kg*m2" => ("kg*m2", 1.0, 0.0),
        "kg/s" => ("kg/s", 1.0, 0.0),
        "kg/h" => ("kg/s", 1.0 / 3600.0, 0.0),
        "lb/h" => ("kg/s", LB / 3600.0, 0.0),
        "lb/min" => ("kg/s", LB / 60.0, 0.0),
        "s" => ("s", 1.0, 0.0),
        "ms" => ("s", 1e-3, 0.0),
        "us" => ("s", 1e-6, 0.0),
        "K" => ("K", 1.0, 0.0),
        "degC" => ("K", 1.0, 273.15),
        "V" => ("V", 1.0, 0.0),
        "ohm" => ("ohm", 1.0, 0.0),
        "kohm" => ("ohm", 1e3, 0.0),
        "Hz" => ("Hz", 1.0, 0.0),
        "J/kg" => ("J/kg", 1.0, 0.0),
        "MJ/kg" => ("J/kg", 1e6, 0.0),
        "inHg" => ("Pa", 3386.389, 0.0),
        "AKI" | "RON" | "MON" => ("octane", 1.0, 0.0),
        "A/D counts" => ("counts", 1.0, 0.0),
        "degF" => ("K", 5.0 / 9.0, 255.372_222_222_222_2),
        _ => return None,
    })
}

/// A labelled field `{ v, unit, label, src }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Dotted path, e.g. `induction.manifold_volume`.
    pub path: String,
    pub v: Option<Value>,
    pub unit: Option<String>,
    pub label: Label,
    pub src: Option<String>,
    /// RPM of a rating.
    pub rpm: Option<f64>,
    pub line: usize,
}

impl Field {
    /// The numeric value in SI (see [`unit_si`]); `None` without a numeric value.
    pub fn si(&self) -> Option<f64> {
        let v = self.v.as_ref()?.as_f64()?;
        let (_, k, off) = unit_si(self.unit.as_deref().unwrap_or("1"))?;
        Some(v * k + off)
    }

    /// The SI dimension name of the field's unit (`"1"` without one).
    pub fn dimension(&self) -> Option<&'static str> {
        unit_si(self.unit.as_deref().unwrap_or("1")).map(|u| u.0)
    }
}

/// Where a curve's points come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    /// Published or measured for the physical part.
    Part,
    /// A placeholder shape with no part data behind it (INFERENCE only).
    Model,
    /// Read from a strategy's calibration through its ledger: `cal:<catch>@0x<addr>`, or
    /// `cal:<catch>` for "the strategy's own curve for this role".
    Cal { catch: String, addr: Option<u16> },
}

impl Origin {
    fn parse(s: &str) -> Option<Origin> {
        match s {
            "part" => return Some(Origin::Part),
            "model" => return Some(Origin::Model),
            _ => {}
        }
        let rest = s.strip_prefix("cal:")?;
        let (catch, addr) = match rest.split_once('@') {
            Some((c, a)) => (c, Some(u16::from_str_radix(a.strip_prefix("0x").or_else(|| a.strip_prefix("0X"))?, 16).ok()?)),
            None => (rest, None),
        };
        if catch.is_empty() || !catch.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        Some(Origin::Cal { catch: catch.to_string(), addr })
    }

    pub fn describe(&self) -> String {
        match self {
            Origin::Part => "part".into(),
            Origin::Model => "model".into(),
            Origin::Cal { catch, addr: Some(a) } => format!("cal:{catch}@0x{a:04X}"),
            Origin::Cal { catch, addr: None } => format!("cal:{catch}"),
        }
    }
}

/// A curve sub-table as written.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveDef {
    pub path: String,
    pub origin: Option<Origin>,
    pub label: Label,
    pub src: Option<String>,
    pub x_unit: Option<String>,
    pub y_unit: Option<String>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub line: usize,
}

/// A resolved curve: points X ascending, in SI, on its role's axes ([`curve_role`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub origin: Origin,
    pub label: Label,
    /// SI dimension names ([`unit_si`]), e.g. `V` and `kg/s`.
    pub x_unit: String,
    pub y_unit: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

/// The hardware curves a plant reads, with the axes it evaluates each on as SI dimension names
/// `(path, x, y)`. A resolved [`Curve`] is in this direction whatever its origin.
pub const CURVE_ROLES: [(&str, &str, &str); 6] = [
    // Plate angle to discharge coefficient.
    ("throttle.cd", "deg", "1"),
    // Meter output voltage to the mass flow it stands for (the transfer as meters are tabulated).
    ("maf.curve", "V", "kg/s"),
    // Battery voltage to injector dead time.
    ("injectors.dead_time", "V", "s"),
    // Temperature to sensor resistance.
    ("thermistor.curve", "K", "ohm"),
    // Valve duty (0..1) to the air flow it passes.
    ("idle_air.curve", "1", "kg/s"),
    // Barometric pressure to sensor output frequency.
    ("bp.curve", "Pa", "Hz"),
];

/// The `(x, y)` SI dimensions of hardware curve `path`, if it is one the plant reads.
pub fn curve_role(path: &str) -> Option<(&'static str, &'static str)> {
    CURVE_ROLES.iter().find(|r| r.0 == path).map(|r| (r.1, r.2))
}

/// Points in `unit` converted to SI, with the SI dimension name; `None` for an unknown unit.
fn points_si(v: &[f64], unit: &str) -> Option<(Vec<f64>, &'static str)> {
    let (dim, k, off) = unit_si(unit)?;
    Some((v.iter().map(|x| x * k + off).collect(), dim))
}

/// Swap the axes of a curve whose X ascends: flat runs at either end (the clamp entries a ROM
/// function carries) are dropped first, and the remaining Y must be strictly monotonic. The
/// result ascends in its new X. `None` when the curve has no strictly monotonic middle.
fn invert(x: &[f64], y: &[f64]) -> Option<(Vec<f64>, Vec<f64>)> {
    let (mut lo, mut hi) = (0, y.len());
    while hi - lo >= 2 && y[lo] == y[lo + 1] {
        lo += 1;
    }
    while hi - lo >= 2 && y[hi - 1] == y[hi - 2] {
        hi -= 1;
    }
    let (x, y) = (&x[lo..hi], &y[lo..hi]);
    let rising = y.windows(2).all(|w| w[1] > w[0]);
    let falling = y.windows(2).all(|w| w[1] < w[0]);
    if y.len() < 2 || !(rising || falling) {
        return None;
    }
    let (mut nx, mut ny) = (y.to_vec(), x.to_vec());
    if falling {
        nx.reverse();
        ny.reverse();
    }
    Some((nx, ny))
}

impl Curve {
    /// Linear interpolation, clamped to the ends.
    pub fn eval(&self, x: f64) -> f64 {
        let n = self.x.len();
        if n == 0 {
            return 0.0;
        }
        if x <= self.x[0] {
            return self.y[0];
        }
        if x >= self.x[n - 1] {
            return self.y[n - 1];
        }
        let i = self.x.partition_point(|&xi| xi <= x).max(1);
        let (x0, x1, y0, y1) = (self.x[i - 1], self.x[i], self.y[i - 1], self.y[i]);
        if x1 == x0 {
            y1
        } else {
            y0 + (x - x0) * (y1 - y0) / (x1 - x0)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------------------------

/// One reason a definition or build is refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Which file or layer, e.g. `engine ford-cosworth-boa-2.9-24v`.
    pub layer: String,
    /// The field path, e.g. `induction.manifold_volume`.
    pub field: String,
    pub reason: String,
}

/// A refused definition or build, with every problem found.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub what: String,
    pub problems: Vec<Problem>,
}

impl Refusal {
    /// Field paths named, in order.
    pub fn fields(&self) -> Vec<&str> {
        self.problems.iter().map(|p| p.field.as_str()).collect()
    }

    /// Whether `field` is named.
    pub fn names(&self, field: &str) -> bool {
        self.problems.iter().any(|p| p.field == field)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} refused:", self.what)?;
        for p in &self.problems {
            writeln!(f, "  {}: {}: {}", p.layer, p.field, p.reason)?;
        }
        Ok(())
    }
}

impl std::error::Error for Refusal {}

struct Problems {
    layer: String,
    list: Vec<Problem>,
}

impl Problems {
    fn new(layer: impl Into<String>) -> Problems {
        Problems { layer: layer.into(), list: Vec::new() }
    }

    fn add(&mut self, field: impl Into<String>, reason: impl Into<String>) {
        self.list.push(Problem { layer: self.layer.clone(), field: field.into(), reason: reason.into() });
    }
}

// ---------------------------------------------------------------------------------------------
// Documents
// ---------------------------------------------------------------------------------------------

/// Which schema a file follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schema {
    Engine,
    Hardware,
    Vehicle,
    Environment,
    Build,
}

impl Schema {
    pub fn parse(s: &str) -> Option<Schema> {
        match s {
            "engine/1" => Some(Schema::Engine),
            "hardware/1" => Some(Schema::Hardware),
            "vehicle/1" => Some(Schema::Vehicle),
            "environment/1" => Some(Schema::Environment),
            "build/1" => Some(Schema::Build),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Schema::Engine => "engine",
            Schema::Hardware => "hardware",
            Schema::Vehicle => "vehicle",
            Schema::Environment => "environment",
            Schema::Build => "build",
        }
    }

    /// Top-level plain-string keys the schema allows.
    fn strings(self) -> &'static [&'static str] {
        match self {
            Schema::Hardware => &["schema", "id", "name", "note", "fits"],
            Schema::Build => &["schema", "id", "name", "note", "strategy", "engine", "hardware", "vehicle"],
            _ => &["schema", "id", "name", "note"],
        }
    }
}

/// A checked definition file: fields and curves by dotted path.
#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub schema: Schema,
    pub id: String,
    /// Where it was read from (file name, or a caller's label).
    pub origin: String,
    /// Top-level plain strings (`name`, `fits`, `engine`, …).
    pub strings: Vec<(String, String)>,
    pub fields: Vec<Field>,
    pub curves: Vec<CurveDef>,
    pub sources: Vec<(String, String)>,
    /// A build's `[overrides]`, keyed by the overridden path.
    pub overrides: Vec<Field>,
}

impl Doc {
    /// Parse and check `src`. `origin` names it in errors.
    pub fn parse(src: &str, origin: &str) -> Result<Doc, Refusal> {
        let root = parse_toml(src).map_err(|e| Refusal {
            what: origin.to_string(),
            problems: vec![Problem { layer: origin.to_string(), field: format!("line {}", e.line), reason: e.msg }],
        })?;
        let schema_str = root.get("schema").and_then(Value::as_str);
        let schema = match schema_str.and_then(Schema::parse) {
            Some(s) => s,
            None => {
                return Err(Refusal {
                    what: origin.to_string(),
                    problems: vec![Problem {
                        layer: origin.to_string(),
                        field: "schema".into(),
                        reason: format!("unknown or missing schema {schema_str:?}; expected engine/1, hardware/1, vehicle/1, environment/1 or build/1"),
                    }],
                })
            }
        };
        let id = root.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let layer = if id.is_empty() { origin.to_string() } else { format!("{} {}", schema.name(), id) };
        let mut pr = Problems::new(layer.clone());
        if id.is_empty() {
            pr.add("id", "missing");
        }
        let mut doc = Doc {
            schema,
            id,
            origin: origin.to_string(),
            strings: Vec::new(),
            fields: Vec::new(),
            curves: Vec::new(),
            sources: Vec::new(),
            overrides: Vec::new(),
        };
        for e in &root.entries {
            match &e.value {
                Value::Str(s) => {
                    if schema.strings().contains(&e.key.as_str()) {
                        doc.strings.push((e.key.clone(), s.clone()));
                    } else {
                        pr.add(&e.key, format!("a top-level string is not allowed in a {} file", schema.name()));
                    }
                }
                Value::Table(t) if t.inline => doc.field_from(&e.key, e, t, &mut pr),
                Value::Table(t) => doc.section(&e.key, t, &mut pr),
                v => pr.add(&e.key, format!("a top-level {} is not allowed; fields are inline tables", v.kind())),
            }
            if e.quoted && e.key.contains('.') {
                pr.add(&e.key, "quoted dotted keys are only allowed in a build's [overrides]");
            }
        }
        doc.check_sources(&mut pr);
        if pr.list.is_empty() {
            Ok(doc)
        } else {
            Err(Refusal { what: layer, problems: pr.list })
        }
    }

    fn section(&mut self, path: &str, t: &Table, pr: &mut Problems) {
        if path == "sources" {
            for e in &t.entries {
                match &e.value {
                    Value::Str(s) => self.sources.push((e.key.clone(), s.clone())),
                    _ => pr.add(format!("sources.{}", e.key), "a source is a string"),
                }
            }
            return;
        }
        if path == "overrides" {
            if self.schema != Schema::Build {
                pr.add(path, "[overrides] belongs in a build file");
            }
            for e in &t.entries {
                match &e.value {
                    Value::Table(ft) if ft.inline => {
                        if let Some(f) = field(&e.key, e, ft, pr) {
                            if f.label == Label::Unknown {
                                pr.add(&e.key, "an override must carry a value, not UNKNOWN");
                            }
                            if let Some(why) = model_label_problem(&f) {
                                pr.add(&e.key, why);
                            }
                            self.overrides.push(f);
                        }
                    }
                    _ => pr.add(&e.key, "an override is an inline table { v, unit, label, src }"),
                }
            }
            return;
        }
        if path == "wiring" && self.schema != Schema::Build {
            pr.add(path, "[wiring] belongs in a build file");
        }
        // A table with a direct string `label` is a curve.
        if matches!(t.get("label"), Some(Value::Str(_))) {
            self.curve(path, t, pr);
            return;
        }
        for e in &t.entries {
            let p = format!("{path}.{}", e.key);
            if e.quoted && e.key.contains('.') {
                pr.add(&p, "quoted dotted keys are only allowed in a build's [overrides]");
            }
            match &e.value {
                Value::Table(ft) if ft.inline => self.field_from(&p, e, ft, pr),
                Value::Table(st) => self.section(&p, st, pr),
                v => pr.add(&p, format!("a field is an inline table {{ v, unit, label, src }}, not a bare {}", v.kind())),
            }
        }
    }

    fn field_from(&mut self, path: &str, e: &Entry, t: &Table, pr: &mut Problems) {
        if let Some(f) = field(path, e, t, pr) {
            if let Some(why) = model_label_problem(&f) {
                pr.add(path, why);
            }
            self.fields.push(f);
        }
    }

    fn curve(&mut self, path: &str, t: &Table, pr: &mut Problems) {
        let line = t.entries.first().map_or(0, |e| e.line);
        let mut c = CurveDef { path: path.to_string(), origin: None, label: Label::Unknown, src: None, x_unit: None, y_unit: None, x: Vec::new(), y: Vec::new(), line };
        let mut has_x = false;
        let mut has_y = false;
        for e in &t.entries {
            let p = format!("{path}.{}", e.key);
            match (e.key.as_str(), &e.value) {
                ("label", Value::Str(s)) => match Label::parse(s) {
                    Some(l) => c.label = l,
                    None => pr.add(path, format!("label must be FACT, INFERENCE or UNKNOWN, not '{s}'")),
                },
                ("origin", Value::Str(s)) => match Origin::parse(s) {
                    Some(o) => c.origin = Some(o),
                    None => pr.add(path, format!("origin must be \"part\", \"model\" or \"cal:<catch>[@0x<addr>]\", not '{s}'")),
                },
                ("src", Value::Str(s)) => c.src = Some(s.clone()),
                ("x_unit", Value::Str(s)) => c.x_unit = Some(s.clone()),
                ("y_unit", Value::Str(s)) => c.y_unit = Some(s.clone()),
                ("x", v) | ("y", v) => match v.as_f64_vec() {
                    Some(a) => {
                        if e.key == "x" {
                            c.x = a;
                            has_x = true;
                        } else {
                            c.y = a;
                            has_y = true;
                        }
                    }
                    None => pr.add(&p, "curve points are a numeric array"),
                },
                (k, Value::Table(_)) => pr.add(&p, format!("a curve cannot hold the table '{k}'")),
                (k, v) => pr.add(&p, format!("'{k}' ({}) is not a curve key; curves take origin, label, src, x_unit, y_unit, x, y", v.kind())),
            }
        }
        for u in [&c.x_unit, &c.y_unit].into_iter().flatten() {
            if unit_si(u).is_none() {
                pr.add(path, format!("unknown unit '{u}'"));
            }
        }
        match (&c.origin, c.label) {
            (None, Label::Unknown) => {
                if has_x || has_y {
                    pr.add(path, "an UNKNOWN curve carries no points");
                }
            }
            (Some(_), Label::Unknown) => pr.add(path, "an UNKNOWN curve has no origin"),
            (None, _) => pr.add(path, "a curve needs an origin (\"part\", \"model\" or \"cal:…\")"),
            (Some(Origin::Cal { .. }), _) => {
                if has_x || has_y || c.x_unit.is_some() || c.y_unit.is_some() {
                    pr.add(path, "a cal: curve takes its points and units from the ledger, so it has none in the file");
                }
            }
            (Some(o), l) => {
                if *o == Origin::Model && l != Label::Inference {
                    pr.add(path, "a model curve is a placeholder, so INFERENCE");
                }
                if c.x.len() < 2 || c.x.len() != c.y.len() {
                    pr.add(path, format!("needs x and y of equal length, at least 2 points (x {}, y {})", c.x.len(), c.y.len()));
                } else if !(c.x.windows(2).all(|w| w[1] > w[0]) || c.x.windows(2).all(|w| w[1] < w[0])) {
                    pr.add(path, "x must be strictly increasing or decreasing");
                }
                if c.x_unit.is_none() || c.y_unit.is_none() {
                    pr.add(path, "needs x_unit and y_unit");
                }
            }
        }
        self.curves.push(c);
    }

    /// Every `S-…` key a `src` names must be in `[sources]`.
    fn check_sources(&self, pr: &mut Problems) {
        let srcs = self
            .fields
            .iter()
            .chain(self.overrides.iter())
            .map(|f| (&f.path, &f.src))
            .chain(self.curves.iter().map(|c| (&c.path, &c.src)));
        for (path, src) in srcs {
            let Some(src) = src else { continue };
            for tok in src.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                let is_key = tok.len() > 2 && tok.starts_with("S-") && tok[2..].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
                if is_key && !self.sources.iter().any(|(k, _)| k == tok) {
                    pr.add(path.as_str(), format!("src names {tok}, which is not in [sources]"));
                }
            }
        }
    }

    pub fn string(&self, key: &str) -> Option<&str> {
        self.strings.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn field(&self, path: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.path == path)
    }

    pub fn curve_def(&self, path: &str) -> Option<&CurveDef> {
        self.curves.iter().find(|c| c.path == path)
    }

    /// Replace or add a field (an override).
    fn set_field(&mut self, f: Field) {
        match self.fields.iter_mut().find(|x| x.path == f.path) {
            Some(x) => *x = f,
            None => self.fields.push(f),
        }
    }

    fn set_curve(&mut self, c: CurveDef) {
        match self.curves.iter_mut().find(|x| x.path == c.path) {
            Some(x) => *x = c,
            None => self.curves.push(c),
        }
    }

    /// How problems name this file: `<schema> <id>`, e.g. `engine ford-302-ho-1989`.
    pub fn layer(&self) -> String {
        format!("{} {}", self.schema.name(), self.id)
    }
}

/// A `[model]` parameter is fitted, so it must be INFERENCE, in the engine file or an override.
fn model_label_problem(f: &Field) -> Option<String> {
    if f.path.starts_with("model.") && f.label != Label::Inference {
        Some(format!("[model] parameters are fitted, so INFERENCE, not {}", f.label.as_str()))
    } else {
        None
    }
}

/// Check one inline-table field.
fn field(path: &str, e: &Entry, t: &Table, pr: &mut Problems) -> Option<Field> {
    let mut f = Field { path: path.to_string(), v: None, unit: None, label: Label::Unknown, src: None, rpm: None, line: e.line };
    let mut label = None;
    for fe in &t.entries {
        match (fe.key.as_str(), &fe.value) {
            ("v", v) => f.v = Some(v.clone()),
            ("unit", Value::Str(s)) => f.unit = Some(s.clone()),
            ("label", Value::Str(s)) => label = Some(s.clone()),
            ("src", Value::Str(s)) => f.src = Some(s.clone()),
            ("rpm", v) if v.as_f64().is_some() => f.rpm = v.as_f64(),
            (k, v) => {
                pr.add(path, format!("'{k}' ({}) is not a field key; fields take v, unit, label, src (and rpm on ratings)", v.kind()));
            }
        }
    }
    match label.as_deref().map(|s| (s, Label::parse(s))) {
        None => {
            pr.add(path, "no label (FACT, INFERENCE or UNKNOWN)");
            return None;
        }
        Some((s, None)) => {
            pr.add(path, format!("label must be FACT, INFERENCE or UNKNOWN, not '{s}'"));
            return None;
        }
        Some((_, Some(l))) => f.label = l,
    }
    match (&f.v, f.label) {
        (Some(_), Label::Unknown) => pr.add(path, "an UNKNOWN field carries no value"),
        (None, Label::Fact) | (None, Label::Inference) => pr.add(path, format!("labelled {} but has no value", f.label.as_str())),
        _ => {}
    }
    if let Some(u) = &f.unit {
        if unit_si(u).is_none() {
            pr.add(path, format!("unknown unit '{u}'"));
        }
    }
    Some(f)
}

// ---------------------------------------------------------------------------------------------
// Typed requirements
// ---------------------------------------------------------------------------------------------

/// Reads required values from a doc, collecting problems.
struct Need<'a> {
    doc: &'a Doc,
    pr: Problems,
}

impl<'a> Need<'a> {
    fn new(doc: &'a Doc) -> Need<'a> {
        Need { doc, pr: Problems::new(doc.layer()) }
    }

    fn missing(&mut self, path: &str) {
        let reason = match self.doc.field(path) {
            Some(f) if f.label == Label::Unknown => "UNKNOWN in the file; supply it in the build's [overrides]",
            Some(_) => "no value",
            None => "not in the file; supply it in the build's [overrides]",
        };
        self.pr.add(path, reason);
    }

    /// A number in the SI dimension `dim` (`"1"` for dimensionless).
    fn num(&mut self, path: &str, dim: &str) -> f64 {
        let Some(f) = self.doc.field(path).filter(|f| f.v.is_some()) else {
            self.missing(path);
            return f64::NAN;
        };
        match (f.si(), f.dimension()) {
            (Some(v), Some(d)) if d == dim => v,
            (Some(_), Some(d)) => {
                self.pr.add(path, format!("unit {} is {d}, expected {dim}", f.unit.as_deref().unwrap_or("(none)")));
                f64::NAN
            }
            _ => {
                self.pr.add(path, "not a number");
                f64::NAN
            }
        }
    }

    fn positive(&mut self, path: &str, dim: &str) -> f64 {
        let v = self.num(path, dim);
        if v <= 0.0 {
            self.pr.add(path, "must be positive");
        }
        v
    }

    fn count(&mut self, path: &str, max: u32) -> u32 {
        let v = self.num(path, "1");
        if v.is_nan() {
            return 0;
        }
        if v.fract() != 0.0 || v < 1.0 || v > max as f64 {
            self.pr.add(path, format!("must be a whole number 1..{max}"));
            return 0;
        }
        v as u32
    }

    fn string(&mut self, path: &str) -> String {
        match self.doc.field(path).and_then(|f| f.v.as_ref()) {
            Some(Value::Str(s)) => s.clone(),
            Some(v) => {
                self.pr.add(path, format!("expected a string, found {}", v.kind()));
                String::new()
            }
            None => {
                self.missing(path);
                String::new()
            }
        }
    }

    fn opt_num(&mut self, path: &str, dim: &str) -> Option<f64> {
        self.doc.field(path).filter(|f| f.v.is_some())?;
        let v = self.num(path, dim);
        if v.is_nan() {
            None
        } else {
            Some(v)
        }
    }

    /// A numeric array of whole numbers 1..=n with each value at most once (`perm`) or any.
    fn index_list(&mut self, path: &str, n: u32, perm: bool) -> Vec<u32> {
        let Some(v) = self.doc.field(path).and_then(|f| f.v.as_ref()) else {
            self.missing(path);
            return Vec::new();
        };
        let Some(a) = v.as_f64_vec() else {
            self.pr.add(path, "expected a numeric array");
            return Vec::new();
        };
        let ok_vals = a.iter().all(|x| x.fract() == 0.0 && *x >= 1.0 && *x <= n as f64);
        let list: Vec<u32> = a.iter().map(|x| *x as u32).collect();
        let mut sorted = list.clone();
        sorted.sort_unstable();
        sorted.dedup();
        if !ok_vals || (perm && (list.len() != n as usize || sorted.len() != n as usize)) {
            let what = if perm { format!("a permutation of 1..{n}") } else { format!("whole numbers 1..{n}") };
            self.pr.add(path, format!("must be {what}"));
        }
        list
    }

    /// A curve on its role's axes in SI, resolving a `cal:` origin through `ledgers`.
    fn curve(&mut self, path: &str, ledgers: &[&Ledger]) -> Option<Curve> {
        let (rx, ry) = curve_role(path).expect("Need::curve is only called for a curve role");
        let Some(c) = self.doc.curve_def(path) else {
            self.pr.add(path, "curve not in the file; give its points in the file, or a cal: reference in the build's [overrides]");
            return None;
        };
        match &c.origin {
            None => {
                self.pr.add(path, "curve is UNKNOWN; give its points in the file, or a cal: reference in the build's [overrides]");
                None
            }
            Some(Origin::Cal { catch, addr }) => {
                let Some(ledger) = ledgers.iter().find(|l| l.catch == catch) else {
                    self.pr.add(path, format!("cal:{catch}: no ledger for {catch}"));
                    return None;
                };
                let found = match addr {
                    Some(a) => ledger.curve_at(*a),
                    None => ledger.curve_for(path),
                };
                let Some(lc) = found else {
                    let at = addr.map_or_else(|| format!("for {path}"), |a| format!("at 0x{a:04X}"));
                    self.pr.add(path, format!("the {catch} ledger has no curve {at}"));
                    return None;
                };
                let at = format!("cal:{catch}@0x{:04X}", lc.addr);
                if lc.role != path {
                    self.pr.add(path, format!("{at} is the {} ({}), not {path}", lc.name, lc.role));
                    return None;
                }
                if lc.axes == Axes::ThroughInputNetwork {
                    self.pr.add(
                        path,
                        format!("{at} maps {} to {} as the module reads the part, through an input network the ledger does not hold, so it cannot stand in for the part's {rx}-to-{ry} curve", lc.x_unit, lc.y_unit),
                    );
                    return None;
                }
                let (x, y) = lc.points();
                let (Some((x, dx)), Some((y, dy))) = (points_si(&x, lc.x_unit), points_si(&y, lc.y_unit)) else {
                    self.pr.add(path, format!("{at}: the ledger names a unit the loader does not know ({} or {})", lc.x_unit, lc.y_unit));
                    return None;
                };
                let (x, y, dx, dy) = match lc.axes {
                    Axes::Inverse => match invert(&x, &y) {
                        Some((nx, ny)) => (nx, ny, dy, dx),
                        None => {
                            self.pr.add(path, format!("{at} is read backwards, but its {} are not strictly monotonic", lc.y_unit));
                            return None;
                        }
                    },
                    _ => (x, y, dx, dy),
                };
                if (dx, dy) != (rx, ry) {
                    self.pr.add(path, format!("{at} gives {dx} to {dy}, expected {rx} to {ry}"));
                    return None;
                }
                Some(Curve { origin: Origin::Cal { catch: catch.clone(), addr: Some(lc.addr) }, label: c.label, x_unit: rx.into(), y_unit: ry.into(), x, y })
            }
            Some(o) => {
                let xu = c.x_unit.as_deref().unwrap_or("");
                let yu = c.y_unit.as_deref().unwrap_or("");
                let (Some((mut x, dx)), Some((mut y, dy))) = (points_si(&c.x, xu), points_si(&c.y, yu)) else {
                    self.pr.add(path, format!("unknown unit ('{xu}' or '{yu}')"));
                    return None;
                };
                if (dx, dy) != (rx, ry) {
                    self.pr.add(path, format!("units {xu} to {yu} are {dx} to {dy}, expected {rx} to {ry}"));
                    return None;
                }
                if x.len() >= 2 && x[0] > x[1] {
                    x.reverse();
                    y.reverse();
                }
                Some(Curve { origin: o.clone(), label: c.label, x_unit: rx.into(), y_unit: ry.into(), x, y })
            }
        }
    }

    fn done<T>(self, v: T) -> Result<T, Refusal> {
        if self.pr.list.is_empty() {
            Ok(v)
        } else {
            Err(Refusal { what: self.pr.layer.clone(), problems: self.pr.list })
        }
    }
}

/// The engine: what it physically is (§3, §6.2). SI except crank angles in degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineDef {
    pub id: String,
    pub name: String,
    pub cylinders: u32,
    pub bore_m: f64,
    pub stroke_m: f64,
    pub rod_m: f64,
    pub compression: f64,
    pub firing_order: Vec<u32>,
    /// Bank of each cylinder (1-based), when given.
    pub bank_of_cylinder: Option<Vec<u32>>,
    pub ivc_abdc_deg: f64,
    pub evo_bbdc_deg: f64,
    pub manifold_m3: f64,
    pub friction: ChenFlynn,
    pub inertia_kgm2: f64,
    pub burn_ref_deg: f64,
    pub wiebe_a: f64,
    pub wiebe_m: f64,
    pub heat_mult: f64,
    pub knock_tau_mult: f64,
    /// The checked file (after any overrides), for every other field and its label.
    pub doc: Doc,
}

impl EngineDef {
    /// The fields an engine plant needs, as dotted paths.
    pub const REQUIRED: [&'static str; 19] = [
        "geometry.cylinders",
        "geometry.bore",
        "geometry.stroke",
        "geometry.rod_length",
        "geometry.compression",
        "geometry.firing_order",
        "cam.ivc_abdc",
        "cam.evo_bbdc",
        "induction.manifold_volume",
        "friction.a",
        "friction.b",
        "friction.c",
        "friction.d",
        "friction.inertia",
        "model.burn_ref",
        "model.wiebe_a",
        "model.wiebe_m",
        "model.heat_mult",
        "model.knock_tau_mult",
    ];

    /// Fields read when present.
    pub const OPTIONAL: [&'static str; 1] = ["geometry.bank_of_cylinder"];

    pub fn from_doc(doc: &Doc) -> Result<EngineDef, Refusal> {
        if doc.schema != Schema::Engine {
            return Err(wrong_schema(doc, Schema::Engine));
        }
        let mut n = Need::new(doc);
        let cylinders = n.count("geometry.cylinders", 16);
        let bore_m = n.positive("geometry.bore", "m");
        let stroke_m = n.positive("geometry.stroke", "m");
        let rod_m = n.positive("geometry.rod_length", "m");
        let compression = n.num("geometry.compression", "1");
        if compression <= 1.0 {
            n.pr.add("geometry.compression", "must be above 1");
        }
        if rod_m <= stroke_m / 2.0 {
            n.pr.add("geometry.rod_length", "must exceed half the stroke");
        }
        let firing_order = n.index_list("geometry.firing_order", cylinders.max(1), true);
        let bank_of_cylinder = if doc.field("geometry.bank_of_cylinder").is_some_and(|f| f.v.is_some()) {
            let b = n.index_list("geometry.bank_of_cylinder", 2, false);
            if b.len() != cylinders as usize {
                n.pr.add("geometry.bank_of_cylinder", format!("needs one entry per cylinder ({cylinders})"));
            }
            Some(b)
        } else {
            None
        };
        let ivc_abdc_deg = n.num("cam.ivc_abdc", "deg");
        let evo_bbdc_deg = n.num("cam.evo_bbdc", "deg");
        for (path, v) in [("cam.ivc_abdc", ivc_abdc_deg), ("cam.evo_bbdc", evo_bbdc_deg)] {
            if !v.is_nan() && !(0.0..180.0).contains(&v) {
                n.pr.add(path, "must be within 0..180°");
            }
        }
        let manifold_m3 = n.positive("induction.manifold_volume", "m3");
        let friction = ChenFlynn { a: n.num("friction.a", "Pa"), b: n.num("friction.b", "1"), c: n.num("friction.c", "Pa*s/m"), d: n.num("friction.d", "Pa*s2/m2") };
        let inertia_kgm2 = n.positive("friction.inertia", "kg*m2");
        let burn_ref_deg = n.positive("model.burn_ref", "deg");
        let wiebe_a = n.positive("model.wiebe_a", "1");
        let wiebe_m = n.num("model.wiebe_m", "1");
        let heat_mult = n.positive("model.heat_mult", "1");
        let knock_tau_mult = n.positive("model.knock_tau_mult", "1");
        let def = EngineDef {
            id: doc.id.clone(),
            name: doc.string("name").unwrap_or(&doc.id).to_string(),
            cylinders,
            bore_m,
            stroke_m,
            rod_m,
            compression,
            firing_order,
            bank_of_cylinder,
            ivc_abdc_deg,
            evo_bbdc_deg,
            manifold_m3,
            friction,
            inertia_kgm2,
            burn_ref_deg,
            wiebe_a,
            wiebe_m,
            heat_mult,
            knock_tau_mult,
            doc: doc.clone(),
        };
        n.done(def)
    }

    /// Total displacement, m³.
    pub fn displacement_m3(&self) -> f64 {
        std::f64::consts::PI / 4.0 * self.bore_m * self.bore_m * self.stroke_m * self.cylinders as f64
    }
}

/// The parts fitted to the engine (§3, §6.3). SI; each curve on its role's axes ([`CURVE_ROLES`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HardwareDef {
    pub id: String,
    pub fits: String,
    pub throttle_bore_m: f64,
    /// Flow past the closed plate, kg/s.
    pub throttle_leak_kgs: f64,
    pub throttle_cd: Curve,
    pub maf: Curve,
    pub injector_count: u32,
    /// Injector flow at its rated pressure, kg/s.
    pub injector_flow_kgs: f64,
    /// Pressure the flow is rated at, Pa (when not given, the regulator's base pressure).
    pub injector_rated_pa: f64,
    pub injector_dead_time: Curve,
    pub regulator_base_pa: f64,
    pub thermistor: Curve,
    pub ego_count: u32,
    pub idle_air_kind: String,
    pub idle_air: Curve,
    pub tps_closed_counts: f64,
    pub tps_wot_counts: f64,
    pub bp: Curve,
    /// Exhaust back-pressure above baro at WOT, Pa.
    pub exhaust_backpressure_pa: f64,
    pub ignition_kind: String,
    pub doc: Doc,
}

impl HardwareDef {
    /// The fields and curves a plant needs, as dotted paths.
    pub const REQUIRED: [&'static str; 17] = [
        "throttle.bore",
        "throttle.leak_flow",
        "throttle.cd",
        "maf.curve",
        "injectors.count",
        "injectors.rated_flow",
        "injectors.dead_time",
        "fuel_regulator.base_pressure",
        "thermistor.curve",
        "ego.count",
        "idle_air.kind",
        "idle_air.curve",
        "tps.closed_counts",
        "tps.wot_counts",
        "bp.curve",
        "exhaust.backpressure_wot",
        "ignition.kind",
    ];

    /// Fields read when present.
    pub const OPTIONAL: [&'static str; 1] = ["injectors.rated_pressure"];

    pub fn from_doc(doc: &Doc, ledgers: &[&Ledger]) -> Result<HardwareDef, Refusal> {
        if doc.schema != Schema::Hardware {
            return Err(wrong_schema(doc, Schema::Hardware));
        }
        let mut n = Need::new(doc);
        let fits = doc.string("fits").unwrap_or("").to_string();
        if fits.is_empty() {
            n.pr.add("fits", "missing: the engine id this hardware is fitted to");
        }
        let throttle_bore_m = n.positive("throttle.bore", "m");
        let throttle_leak_kgs = n.num("throttle.leak_flow", "kg/s");
        let throttle_cd = n.curve("throttle.cd", ledgers);
        let maf = n.curve("maf.curve", ledgers);
        let injector_count = n.count("injectors.count", 16);
        let injector_flow_kgs = n.positive("injectors.rated_flow", "kg/s");
        let injector_dead_time = n.curve("injectors.dead_time", ledgers);
        let regulator_base_pa = n.positive("fuel_regulator.base_pressure", "Pa");
        let injector_rated_pa = n.opt_num("injectors.rated_pressure", "Pa").unwrap_or(regulator_base_pa);
        let thermistor = n.curve("thermistor.curve", ledgers);
        let ego_count = n.count("ego.count", 8);
        let idle_air_kind = n.string("idle_air.kind");
        let idle_air = n.curve("idle_air.curve", ledgers);
        let tps_closed_counts = n.num("tps.closed_counts", "1");
        let tps_wot_counts = n.num("tps.wot_counts", "1");
        if tps_wot_counts <= tps_closed_counts {
            n.pr.add("tps.wot_counts", "must be above tps.closed_counts");
        }
        let bp = n.curve("bp.curve", ledgers);
        let exhaust_backpressure_pa = n.num("exhaust.backpressure_wot", "Pa");
        let ignition_kind = n.string("ignition.kind");
        let (Some(throttle_cd), Some(maf), Some(injector_dead_time), Some(thermistor), Some(idle_air), Some(bp)) = (throttle_cd, maf, injector_dead_time, thermistor, idle_air, bp) else {
            return Err(n.done(()).unwrap_err());
        };
        let def = HardwareDef {
            id: doc.id.clone(),
            fits,
            throttle_bore_m,
            throttle_leak_kgs,
            throttle_cd,
            maf,
            injector_count,
            injector_flow_kgs,
            injector_rated_pa,
            injector_dead_time,
            regulator_base_pa,
            thermistor,
            ego_count,
            idle_air_kind,
            idle_air,
            tps_closed_counts,
            tps_wot_counts,
            bp,
            exhaust_backpressure_pa,
            ignition_kind,
            doc: doc.clone(),
        };
        n.done(def)
    }
}

/// The vehicle from the clutch onwards (§3).
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleDef {
    pub id: String,
    pub gears: Vec<f64>,
    pub final_drive: f64,
    /// Driveline efficiency, clutch to wheels.
    pub driveline_efficiency: f64,
    pub wheel_radius_m: f64,
    pub mass_kg: f64,
    pub cda_m2: f64,
    pub crr: f64,
    pub doc: Doc,
}

impl VehicleDef {
    pub const REQUIRED: [&'static str; 7] =
        ["driveline.gears", "driveline.final_drive", "driveline.efficiency", "wheels.radius", "body.mass", "body.cda", "body.crr"];

    pub fn from_doc(doc: &Doc) -> Result<VehicleDef, Refusal> {
        if doc.schema != Schema::Vehicle {
            return Err(wrong_schema(doc, Schema::Vehicle));
        }
        let mut n = Need::new(doc);
        let gears = match doc.field("driveline.gears").and_then(|f| f.v.as_ref()) {
            Some(v) => match v.as_f64_vec() {
                Some(g) if !g.is_empty() && g.iter().all(|x| *x > 0.0) => g,
                _ => {
                    n.pr.add("driveline.gears", "a non-empty array of positive ratios");
                    Vec::new()
                }
            },
            None => {
                n.missing("driveline.gears");
                Vec::new()
            }
        };
        let final_drive = n.positive("driveline.final_drive", "1");
        let driveline_efficiency = n.positive("driveline.efficiency", "1");
        if driveline_efficiency > 1.0 {
            n.pr.add("driveline.efficiency", "at most 1");
        }
        let def = VehicleDef {
            id: doc.id.clone(),
            gears,
            final_drive,
            driveline_efficiency,
            wheel_radius_m: n.positive("wheels.radius", "m"),
            mass_kg: n.positive("body.mass", "kg"),
            cda_m2: n.positive("body.cda", "m2"),
            crr: n.num("body.crr", "1"),
            doc: doc.clone(),
        };
        n.done(def)
    }
}

/// Fuel as a session sets it (§5.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fuel {
    pub stoich: f64,
    /// Lower heating value, J/kg.
    pub lhv: f64,
    pub ron: f64,
    pub mon: f64,
    /// Octane-index weight K: effective ON = RON − K·(RON − MON) (INFERENCE, K ≈ 0.5 for engines
    /// of this era, so ON ≈ AKI).
    pub k: f64,
    /// Ethanol mass share, 0..1 (informational until the fuel table of EP5).
    pub ethanol: f64,
}

impl Default for Fuel {
    /// US regular: 87 AKI as RON 91 / MON 83 (INFERENCE), stoich 14.64 (A9L ROM 0x117C, FACT),
    /// LHV 43.4 MJ/kg (INFERENCE).
    fn default() -> Self {
        Fuel { stoich: 14.64, lhv: 43.4e6, ron: 91.0, mon: 83.0, k: 0.5, ethanol: 0.0 }
    }
}

impl Fuel {
    /// Effective octane number for the knock model.
    pub fn octane_index(&self) -> f64 {
        self.ron - self.k * (self.ron - self.mon)
    }

    pub fn props(&self) -> FuelProps {
        FuelProps { stoich: self.stoich, lhv: self.lhv }
    }
}

/// Ambient air and fuel (§3: a session setting; the schema lets a file carry one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    pub baro_pa: f64,
    pub temp_k: f64,
    /// Relative humidity, 0..1.
    pub rh: f64,
    pub fuel: Fuel,
}

impl Default for Environment {
    /// 101.3 kPa (today's `baro_kpa` default), 25 °C, dry air, [`Fuel::default`].
    fn default() -> Self {
        Environment { baro_pa: 101.3e3, temp_k: 298.15, rh: 0.0, fuel: Fuel::default() }
    }
}

impl Environment {
    /// Read `environment/1`: `[air] baro, temp, rh` and `[fuel] stoich, lhv, ron, mon, k,
    /// ethanol`, every field optional (defaults from [`Environment::default`]).
    pub fn from_doc(doc: &Doc) -> Result<Environment, Refusal> {
        if doc.schema != Schema::Environment {
            return Err(wrong_schema(doc, Schema::Environment));
        }
        let mut n = Need::new(doc);
        let d = Environment::default();
        let mut opt = |path: &str, dim: &str, default: f64| n.opt_num(path, dim).unwrap_or(default);
        let env = Environment {
            baro_pa: opt("air.baro", "Pa", d.baro_pa),
            temp_k: opt("air.temp", "K", d.temp_k),
            rh: opt("air.rh", "1", d.rh),
            fuel: Fuel {
                stoich: opt("fuel.stoich", "1", d.fuel.stoich),
                lhv: opt("fuel.lhv", "J/kg", d.fuel.lhv),
                ron: opt("fuel.ron", "octane", d.fuel.ron),
                mon: opt("fuel.mon", "octane", d.fuel.mon),
                k: opt("fuel.k", "1", d.fuel.k),
                ethanol: opt("fuel.ethanol", "1", d.fuel.ethanol),
            },
        };
        if !(0.0..=1.0).contains(&env.rh) {
            n.pr.add("air.rh", "must be within 0..100 %");
        }
        if env.fuel.mon > env.fuel.ron {
            n.pr.add("fuel.mon", "MON above RON");
        }
        n.done(env)
    }
}

fn wrong_schema(doc: &Doc, want: Schema) -> Refusal {
    Refusal {
        what: doc.layer(),
        problems: vec![Problem { layer: doc.layer(), field: "schema".into(), reason: format!("is {}/1, expected {}/1", doc.schema.name(), want.name()) }],
    }
}

// ---------------------------------------------------------------------------------------------
// Strategy ledgers (stub)
// ---------------------------------------------------------------------------------------------

/// Byte or word function entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Byte,
    Word,
}

/// How a ledger curve's axes relate to its role's ([`curve_role`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axes {
    /// X and Y are the role's X and Y.
    AsRole,
    /// The strategy reads the part backwards: X is the role's Y and Y the role's X. The loader
    /// swaps them.
    Inverse,
    /// X is the module's A/D reading of the part through an input network (pull-up, reference)
    /// that the ledger does not hold, so the curve cannot stand in for the part's own.
    ThroughInputNetwork,
}

/// One ROM function a hardware curve can reference with `cal:`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgerCurve {
    pub addr: u16,
    /// The hardware path it stands in for, e.g. `maf.curve`.
    pub role: &'static str,
    /// How its axes relate to the role's.
    pub axes: Axes,
    pub name: &'static str,
    pub width: Width,
    pub y_signed: bool,
    /// Raw (X, Y) pairs as stored in the ROM (X descending, ending at the minimum X).
    pub raw: &'static [(u16, u16)],
    pub x_scale: f64,
    pub x_unit: &'static str,
    pub y_scale: f64,
    pub y_unit: &'static str,
}

impl LedgerCurve {
    /// Scaled points, X ascending.
    pub fn points(&self) -> (Vec<f64>, Vec<f64>) {
        let mut x = Vec::with_capacity(self.raw.len());
        let mut y = Vec::with_capacity(self.raw.len());
        for &(rx, ry) in self.raw.iter().rev() {
            let yv = match (self.width, self.y_signed) {
                (Width::Byte, true) => ry as u8 as i8 as f64,
                (Width::Word, true) => ry as i16 as f64,
                _ => ry as f64,
            };
            x.push(rx as f64 * self.x_scale);
            y.push(yv * self.y_scale);
        }
        (x, y)
    }
}

/// What a strategy's calibration says about the parts (the definition-workbench ledger; a
/// Rust-side stub until that exists).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledger {
    /// Catch code, as written in `cal:<catch>`.
    pub catch: &'static str,
    pub strategy: &'static str,
    pub curves: &'static [LedgerCurve],
}

impl Ledger {
    pub fn curve_at(&self, addr: u16) -> Option<&'static LedgerCurve> {
        self.curves.iter().find(|c| c.addr == addr)
    }

    pub fn curve_for(&self, role: &str) -> Option<&'static LedgerCurve> {
        self.curves.iter().find(|c| c.role == role)
    }
}

/// A9L (strategy GUFB, 1989-93 Mustang 5.0): the curves the hardware files reference. Raw
/// pairs are FACT (ROM bytes of `openeec-A9L/A9L.bin`, file offset = address − 0x2000; checked
/// by `tests/defs_files.rs`). Scales from `research/05-hardware-io/engine-sim-a9l.md` and
/// `a9l-tables-and-idle.md`; the BP output unit (1/8 inHg per Bp count) is INFERENCE (§6.5).
pub static A9L_LEDGER: Ledger = Ledger { catch: "A9L", strategy: "GUFB", curves: &A9L_CURVES };

static A9L_CURVES: [LedgerCurve; 5] = [
    LedgerCurve {
        addr: 0x8DE2,
        role: "maf.curve",
        axes: Axes::AsRole,
        name: "MAF transfer",
        width: Width::Word,
        y_signed: false,
        raw: &[
            (65535, 2637), (19530, 2637), (18199, 2195), (17109, 1881), (15917, 1577), (14516, 1260), (13742, 1097),
            (12898, 933), (11919, 768), (11035, 637), (10576, 576), (10035, 509), (9486, 449), (8823, 379), (8147, 316),
            (7741, 285), (7385, 260), (6926, 230), (6447, 197), (6013, 171), (5411, 141), (4841, 116), (4469, 103),
            (3621, 75), (3072, 59), (2339, 43), (0, 43),
        ],
        x_scale: 1.0 / 4096.0,
        x_unit: "V",
        y_scale: 0.3168,
        y_unit: "kg/h",
    },
    LedgerCurve {
        addr: 0x9B30,
        role: "injectors.dead_time",
        axes: Axes::AsRole,
        name: "Injector offset vs battery (Pwofs)",
        width: Width::Byte,
        y_signed: false,
        raw: &[(255, 29), (224, 29), (208, 32), (192, 37), (176, 45), (160, 54), (144, 65), (128, 83), (112, 113), (96, 177), (88, 240), (0, 240)],
        x_scale: 1.0 / 16.0,
        x_unit: "V",
        y_scale: 31.25,
        y_unit: "us",
    },
    LedgerCurve {
        addr: 0x9256,
        role: "idle_air.curve",
        axes: Axes::Inverse,
        name: "Idle-air valve flow vs duty (fn9256, read as flow to duty)",
        width: Width::Word,
        y_signed: false,
        raw: &[
            (0xFFFF, 0x8000), (0x259A, 0x8000), (0x24F6, 0x799A), (0x21EC, 0x6CCD), (0x1F9A, 0x6666), (0x1800, 0x5AE1),
            (0x0C00, 0x499A), (0x0800, 0x4000), (0x0400, 0x31EC), (0x01EC, 0x23D7), (0x0000, 0x0CCD),
        ],
        x_scale: 1.0 / 4096.0,
        x_unit: "lb/min",
        y_scale: 100.0 / 32768.0,
        y_unit: "%",
    },
    LedgerCurve {
        addr: 0x8C78,
        role: "bp.curve",
        axes: Axes::Inverse,
        name: "BP transfer (Bapxfr): frequency to Bp",
        width: Width::Word,
        y_signed: false,
        raw: &[(0xFFFF, 0xF7D1), (0xA241, 0xF7D1), (0x8A56, 0xB875), (0x74D8, 0x78A3), (0x0000, 0x78A3)],
        x_scale: 1.0 / 256.0,
        x_unit: "Hz",
        y_scale: 1.0 / 2048.0,
        y_unit: "inHg",
    },
    LedgerCurve {
        addr: 0x8DB0,
        role: "thermistor.curve",
        axes: Axes::ThroughInputNetwork,
        name: "ECT / ACT thermistor (A/D counts / 4 to 2 °F units)",
        width: Width::Byte,
        y_signed: true,
        raw: &[(255, 0xEC), (232, 0xEC), (224, 0xFB), (209, 10), (184, 23), (73, 67), (37, 90), (20, 111), (13, 127), (0, 127)],
        x_scale: 4.0,
        x_unit: "A/D counts",
        y_scale: 2.0,
        y_unit: "degF",
    },
];

// ---------------------------------------------------------------------------------------------
// Builds
// ---------------------------------------------------------------------------------------------

/// Sections of each layer (an override's first path segment picks the layer).
const ENGINE_SECTIONS: [&str; 7] = ["geometry", "cam", "induction", "ratings", "fuel", "friction", "model"];
const HARDWARE_SECTIONS: [&str; 15] =
    ["throttle", "maf", "injectors", "fuel_regulator", "thermistor", "ego", "ignition", "knock", "idle_air", "tps", "bp", "exhaust", "air_pump", "egr", "module"];
const VEHICLE_SECTIONS: [&str; 3] = ["driveline", "wheels", "body"];

/// A resolved build: everything a plant needs, checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub id: String,
    /// As written, e.g. `GUFB/A9L`.
    pub strategy: String,
    pub engine: EngineDef,
    pub hardware: HardwareDef,
    pub vehicle: VehicleDef,
    /// Physical cylinder driven by injector channel i (1-based); by cylinder number by default.
    pub injector_channel_to_cylinder: Vec<u32>,
    /// Paths the build's `[overrides]` supplied or replaced, in file order.
    pub overridden: Vec<String>,
}

/// A set of definition files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefSet {
    pub docs: Vec<Doc>,
}

impl DefSet {
    /// Read every `*.toml` under `root/{engines,hardware,vehicles,builds}` (§6.1 layout). Each
    /// file must declare the schema of its directory and an `id` equal to its file name.
    pub fn load_dir(root: &Path) -> Result<DefSet, Refusal> {
        let mut set = DefSet::default();
        let mut problems = Vec::new();
        for (dir, schema) in [("engines", Schema::Engine), ("hardware", Schema::Hardware), ("vehicles", Schema::Vehicle), ("builds", Schema::Build)] {
            let Ok(rd) = std::fs::read_dir(root.join(dir)) else { continue };
            let mut paths: Vec<_> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
            paths.sort();
            for p in paths {
                let name = format!("{dir}/{}", p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
                let src = match std::fs::read_to_string(&p) {
                    Ok(s) => s,
                    Err(e) => {
                        problems.push(Problem { layer: name.clone(), field: "file".into(), reason: e.to_string() });
                        continue;
                    }
                };
                match Doc::parse(&src, &name) {
                    Ok(doc) => {
                        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        if doc.schema != schema {
                            problems.push(Problem { layer: name.clone(), field: "schema".into(), reason: format!("{}/1 file in {dir}/", doc.schema.name()) });
                        } else if doc.id != stem {
                            problems.push(Problem { layer: name.clone(), field: "id".into(), reason: format!("id '{}' differs from the file name '{stem}'", doc.id) });
                        } else {
                            set.docs.push(doc);
                        }
                    }
                    Err(r) => problems.extend(r.problems),
                }
            }
        }
        if problems.is_empty() {
            Ok(set)
        } else {
            Err(Refusal { what: format!("definitions in {}", root.display()), problems })
        }
    }

    /// Add one file's text.
    pub fn add_str(&mut self, src: &str, origin: &str) -> Result<(), Refusal> {
        let doc = Doc::parse(src, origin)?;
        self.docs.retain(|d| !(d.schema == doc.schema && d.id == doc.id));
        self.docs.push(doc);
        Ok(())
    }

    pub fn get(&self, schema: Schema, id: &str) -> Option<&Doc> {
        self.docs.iter().find(|d| d.schema == schema && d.id == id)
    }

    /// Resolve build `id`: apply its overrides, resolve `cal:` curves through `ledgers`, and
    /// check every required field. Refuses with every problem found.
    pub fn build(&self, id: &str, ledgers: &[&Ledger]) -> Result<Build, Refusal> {
        let what = format!("build {id}");
        let Some(b) = self.get(Schema::Build, id) else {
            return Err(Refusal { what: what.clone(), problems: vec![Problem { layer: what, field: "id".into(), reason: "no such build".into() }] });
        };
        let mut pr = Problems::new(b.layer());
        let strategy = b.string("strategy").unwrap_or("").to_string();
        let catch = strategy.rsplit('/').next().unwrap_or("");
        if strategy.is_empty() {
            pr.add("strategy", "missing");
        } else if !ledgers.iter().any(|l| l.catch == catch) {
            pr.add("strategy", format!("no ledger for {strategy}: what the strategy assumes about the engine is not known"));
        }
        let mut find = |key: &str, schema: Schema| -> Option<Doc> {
            match b.string(key) {
                None => {
                    pr.add(key, "missing");
                    None
                }
                Some(want) => {
                    let d = self.get(schema, want).cloned();
                    if d.is_none() {
                        pr.add(key, format!("no {} definition '{want}'", schema.name()));
                    }
                    d
                }
            }
        };
        let mut engine = find("engine", Schema::Engine);
        let mut hardware = find("hardware", Schema::Hardware);
        let mut vehicle = find("vehicle", Schema::Vehicle);
        if let (Some(e), Some(h)) = (&engine, &hardware) {
            if h.string("fits") != Some(e.id.as_str()) {
                pr.add("hardware", format!("hardware {} fits {:?}, not engine {}", h.id, h.string("fits").unwrap_or(""), e.id));
            }
        }
        let mut overridden = Vec::new();
        for o in &b.overrides {
            let first = o.path.split('.').next().unwrap_or("");
            let (target, reads): (Option<&mut Doc>, [&[&str]; 2]) = if ENGINE_SECTIONS.contains(&first) {
                (engine.as_mut(), [&EngineDef::REQUIRED, &EngineDef::OPTIONAL])
            } else if HARDWARE_SECTIONS.contains(&first) {
                (hardware.as_mut(), [&HardwareDef::REQUIRED, &HardwareDef::OPTIONAL])
            } else if VEHICLE_SECTIONS.contains(&first) {
                (vehicle.as_mut(), [&VehicleDef::REQUIRED, &[]])
            } else {
                pr.add(&o.path, "not an engine, hardware or vehicle path");
                continue;
            };
            let Some(doc) = target else { continue };
            let is_curve = doc.curve_def(&o.path).is_some() || curve_role(&o.path).is_some();
            let read = reads.iter().any(|r| r.contains(&o.path.as_str()));
            if !is_curve && !read && doc.field(&o.path).is_none() {
                pr.add(&o.path, format!("not a field of {} and not one the plant reads", doc.layer()));
                continue;
            }
            match (&o.v, is_curve) {
                (Some(Value::Str(s)), true) => match Origin::parse(s).filter(|x| matches!(x, Origin::Cal { .. })) {
                    Some(origin) => doc.set_curve(CurveDef {
                        path: o.path.clone(),
                        origin: Some(origin),
                        label: o.label,
                        src: o.src.clone(),
                        x_unit: None,
                        y_unit: None,
                        x: Vec::new(),
                        y: Vec::new(),
                        line: o.line,
                    }),
                    None => {
                        pr.add(&o.path, format!("a curve override is a cal: reference, not '{s}'"));
                        continue;
                    }
                },
                (_, true) => {
                    pr.add(&o.path, "a curve override is a cal: reference");
                    continue;
                }
                (_, false) => doc.set_field(o.clone()),
            }
            overridden.push(o.path.clone());
        }
        let mut all = pr.list;
        let mut take = |r: Result<(), Refusal>| {
            if let Err(r) = r {
                all.extend(r.problems);
            }
        };
        let e = engine.as_ref().map(EngineDef::from_doc);
        let h = hardware.as_ref().map(|d| HardwareDef::from_doc(d, ledgers));
        let v = vehicle.as_ref().map(VehicleDef::from_doc);
        let mut wiring = Vec::new();
        if let Some(Ok(ed)) = &e {
            let n = ed.cylinders;
            wiring = (1..=n).collect();
            if b.field("wiring.injector_channel_to_cylinder").is_some() {
                let mut need = Need::new(b);
                wiring = need.index_list("wiring.injector_channel_to_cylinder", n, true);
                take(need.done(()));
            }
        }
        take(e.clone().map_or(Ok(()), |r| r.map(|_| ())));
        take(h.clone().map_or(Ok(()), |r| r.map(|_| ())));
        take(v.clone().map_or(Ok(()), |r| r.map(|_| ())));
        match (e, h, v) {
            (Some(Ok(engine)), Some(Ok(hardware)), Some(Ok(vehicle))) if all.is_empty() => Ok(Build {
                id: b.id.clone(),
                strategy,
                engine,
                hardware,
                vehicle,
                injector_channel_to_cylinder: wiring,
                overridden,
            }),
            _ => Err(Refusal { what, problems: all }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_subset() {
        let t = parse_toml(
            "schema = \"engine/1\" # c\n[a]\nx = { v = 1, unit = \"mm\", label = \"FACT\" }\n[a.b]\narr = [[1, 5], [4, 3]]\nf = -8.5e-4\nb = true\n\"q.k\" = \"s\\\"t\"\nm = [1,\n 2, # c\n 3,]\n",
        )
        .unwrap();
        assert_eq!(t.get("schema"), Some(&Value::Str("engine/1".into())));
        let Some(Value::Table(a)) = t.get("a") else { panic!() };
        let Some(Value::Table(x)) = a.get("x") else { panic!() };
        assert!(x.is_inline());
        assert_eq!(x.get("v"), Some(&Value::Int(1)));
        let Some(Value::Table(b)) = a.get("b") else { panic!() };
        assert_eq!(b.get("arr"), Some(&Value::Array(vec![Value::Array(vec![Value::Int(1), Value::Int(5)]), Value::Array(vec![Value::Int(4), Value::Int(3)])])));
        assert_eq!(b.get("f"), Some(&Value::Float(-8.5e-4)));
        assert_eq!(b.get("b"), Some(&Value::Bool(true)));
        assert_eq!(b.get("q.k"), Some(&Value::Str("s\"t".into())));
        assert_eq!(b.get("m").and_then(Value::as_f64_vec), Some(vec![1.0, 2.0, 3.0]));
    }

    #[test]
    fn refuses_outside_the_subset() {
        let cases = [
            ("d = 1979-05-27\n", "dates"),
            ("s = \"\"\"x\"\"\"\n", "multi-line"),
            ("s = 'x'\n", "literal"),
            ("[[t]]\n", "arrays of tables"),
            ("a.b = 1\n", "dotted keys"),
            ("t = { a.b = 1 }\n", "dotted keys inside inline"),
            ("t = { a = 1,\n b = 2 }\n", "one line"),
            ("[a]\n[a]\n", "defined twice"),
            ("a = 1\na = 2\n", "duplicate key"),
            ("a = 1 2\n", "after the value"),
            ("h = 0x10\n", "decimal"),
        ];
        for (src, want) in cases {
            let e = parse_toml(src).expect_err(src);
            assert!(e.msg.contains(want), "{src:?}: {e}");
        }
        assert_eq!(parse_toml("a = 1\n\nb = x\n").unwrap_err().line, 3);
    }

    const MINI_ENGINE: &str = r#"
schema = "engine/1"
id = "mini"
[geometry]
cylinders = { v = 4, label = "FACT", src = "S-A" }
bore = { v = 80, unit = "mm", label = "FACT" }
[sources]
S-A = "x"
"#;

    #[test]
    fn label_rules() {
        Doc::parse(MINI_ENGINE, "mini").unwrap();
        let bad = [
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = { v = 4, label = \"UNKNOWN\" }", "geometry.cylinders", "UNKNOWN field carries no value"),
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = { label = \"FACT\" }", "geometry.cylinders", "has no value"),
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = { v = 4 }", "geometry.cylinders", "no label"),
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = { v = 4, label = \"GUESS\" }", "geometry.cylinders", "FACT, INFERENCE or UNKNOWN"),
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = { v = 4, label = \"FACT\", src = \"S-B\" }", "geometry.cylinders", "S-B"),
            ("unit = \"mm\"", "unit = \"furlong\"", "geometry.bore", "unknown unit"),
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = 4", "geometry.cylinders", "inline table"),
            ("cylinders = { v = 4, label = \"FACT\", src = \"S-A\" }", "cylinders = { v = 4, label = \"FACT\", lbl = 1 }", "geometry.cylinders", "not a field key"),
            ("[sources]", "[model]\nheat_mult = { v = 0.6, label = \"FACT\" }\n[sources]", "model.heat_mult", "INFERENCE"),
            ("[sources]", "[overrides]\n\"a.b\" = { v = 1, label = \"FACT\" }\n[sources]", "overrides", "build file"),
            ("[sources]", "[wiring]\nx = { v = 1, label = \"FACT\" }\n[sources]", "wiring", "belongs in a build file"),
            ("[geometry]", "[geometry]\n\"a.b\" = { v = 1, label = \"FACT\" }", "geometry.a.b", "quoted dotted keys"),
            ("[geometry]", "\"a.b\" = { v = 1, label = \"FACT\" }\n[geometry]", "a.b", "quoted dotted keys"),
        ];
        for (from, to, field, want) in bad {
            let src = MINI_ENGINE.replace(from, to);
            let r = Doc::parse(&src, "mini").expect_err(to);
            assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(want)), "{to}: {r}");
        }
    }

    #[test]
    fn override_label_rules() {
        let build = "schema = \"build/1\"\nid = \"b\"\n[overrides]\n";
        Doc::parse(&format!("{build}\"model.heat_mult\" = {{ v = 0.7, label = \"INFERENCE\" }}\n"), "b").unwrap();
        let bad = [
            ("\"model.heat_mult\" = { v = 0.7, label = \"FACT\", src = \"x\" }", "model.heat_mult", "[model] parameters are fitted, so INFERENCE, not FACT"),
            ("\"induction.manifold_volume\" = { unit = \"L\", label = \"UNKNOWN\" }", "induction.manifold_volume", "an override must carry a value, not UNKNOWN"),
            ("\"geometry.bore\" = 101.6", "geometry.bore", "an override is an inline table"),
        ];
        for (line, field, want) in bad {
            let r = Doc::parse(&format!("{build}{line}\n"), "b").expect_err(line);
            assert!(r.problems.iter().any(|p| p.field == field && p.reason == want || p.field == field && p.reason.starts_with(want)), "{line}: {r}");
        }
    }

    #[test]
    fn curve_rules() {
        let base = "schema = \"hardware/1\"\nid = \"h\"\nfits = \"e\"\n";
        let ok = [
            "[maf.curve]\nlabel = \"UNKNOWN\"\n",
            "[maf.curve]\norigin = \"cal:A9L@0x8DE2\"\nlabel = \"INFERENCE\"\n",
            "[maf.curve]\norigin = \"part\"\nlabel = \"FACT\"\nx_unit = \"V\"\ny_unit = \"kg/h\"\nx = [1, 2]\ny = [3, 4]\n",
        ];
        for c in ok {
            Doc::parse(&format!("{base}{c}"), "h").unwrap_or_else(|r| panic!("{c}: {r}"));
        }
        let bad = [
            ("[maf.curve]\nlabel = \"UNKNOWN\"\nx = [1, 2]\ny = [1, 2]\n", "no points"),
            ("[maf.curve]\nlabel = \"FACT\"\n", "needs an origin"),
            ("[maf.curve]\norigin = \"cal:A9L@0x8DE2\"\nlabel = \"INFERENCE\"\nx = [1, 2]\ny = [1, 2]\n", "from the ledger"),
            ("[maf.curve]\norigin = \"part\"\nlabel = \"FACT\"\nx_unit = \"V\"\ny_unit = \"kg/h\"\nx = [1, 2, 2]\ny = [3, 4, 5]\n", "strictly"),
            ("[maf.curve]\norigin = \"part\"\nlabel = \"FACT\"\nx_unit = \"V\"\ny_unit = \"kg/h\"\nx = [1, 2]\ny = [3]\n", "equal length"),
            ("[maf.curve]\norigin = \"model\"\nlabel = \"FACT\"\nx_unit = \"V\"\ny_unit = \"kg/h\"\nx = [1, 2]\ny = [3, 4]\n", "placeholder"),
            ("[maf.curve]\norigin = \"rom\"\nlabel = \"FACT\"\n", "origin must be"),
        ];
        for (c, want) in bad {
            let r = Doc::parse(&format!("{base}{c}"), "h").expect_err(c);
            assert!(r.problems.iter().any(|p| p.field == "maf.curve" && p.reason.contains(want)), "{c}: {r}");
        }
    }

    #[test]
    fn units_convert_to_si() {
        let f = |v: f64, unit: &str| Field { path: "p".into(), v: Some(Value::Float(v)), unit: Some(unit.into()), label: Label::Fact, src: None, rpm: None, line: 0 }.si().unwrap();
        assert!((f(101.6, "mm") - 0.1016).abs() < 1e-15);
        assert!((f(4.0, "L") - 0.004).abs() < 1e-15);
        assert!((f(0.81, "bar") - 81_000.0).abs() < 1e-9);
        assert!((f(19.0, "lb/h") - 19.0 * 0.453_592_37 / 3600.0).abs() < 1e-15);
        assert!((f(205.0, "hp") - 152_868.47).abs() < 0.01);
        assert!((f(195.0, "PS") - 143_422.25).abs() < 0.01);
        assert!((f(20.0, "degC") - 293.15).abs() < 1e-12);
    }

    #[test]
    fn ledger_resolves_by_address_and_role() {
        let maf = A9L_LEDGER.curve_at(0x8DE2).unwrap();
        assert_eq!(maf.role, "maf.curve");
        assert_eq!(A9L_LEDGER.curve_for("bp.curve").unwrap().addr, 0x8C78);
        let (x, y) = maf.points();
        assert_eq!(x[0], 0.0);
        assert!((y[0] - 43.0 * 0.3168).abs() < 1e-12);
        // Thermistor Y is signed: (255, 0xEC) is −20 × 2 °F = −40 °F at the top of the counts.
        let (_, ty) = A9L_LEDGER.curve_for("thermistor.curve").unwrap().points();
        assert_eq!(*ty.last().unwrap(), -40.0);
        // ISC: 0.25 lb/min needs 39 % duty (plan §4.2, fn9256 read backwards).
        let isc = A9L_LEDGER.curve_for("idle_air.curve").unwrap();
        let (ix, iy) = isc.points();
        let c = Curve { origin: Origin::Part, label: Label::Fact, x_unit: "lb/min".into(), y_unit: "%".into(), x: ix, y: iy };
        assert!((c.eval(0.25) - 39.0).abs() < 0.05, "{}", c.eval(0.25));
        // Thermistor X is A/D counts / 4 in the ROM: (232, 0xEC) is 928 counts, −40 °F.
        let (tx, ty) = A9L_LEDGER.curve_at(0x8DB0).unwrap().points();
        assert_eq!((tx[8], ty[8], *tx.last().unwrap()), (928.0, -40.0, 1020.0));
    }

    #[test]
    fn ledger_axes_match_their_roles() {
        for c in A9L_LEDGER.curves {
            let (rx, ry) = curve_role(c.role).unwrap_or_else(|| panic!("{} is not a curve role", c.role));
            let dx = unit_si(c.x_unit).unwrap().0;
            let dy = unit_si(c.y_unit).unwrap().0;
            match c.axes {
                Axes::AsRole => assert_eq!((dx, dy), (rx, ry), "{}", c.name),
                Axes::Inverse => assert_eq!((dy, dx), (rx, ry), "{}", c.name),
                // Counts to temperature: not the part's temperature-to-resistance.
                Axes::ThroughInputNetwork => assert_eq!((dx, dy, rx, ry), ("counts", "K", "K", "ohm"), "{}", c.name),
            }
        }
    }

    #[test]
    fn inverting_drops_clamps_and_needs_a_monotonic_middle() {
        let (x, y) = invert(&[0.0, 1.0, 2.0, 3.0, 4.0], &[5.0, 5.0, 7.0, 9.0, 9.0]).unwrap();
        assert_eq!((x, y), (vec![5.0, 7.0, 9.0], vec![1.0, 2.0, 3.0]));
        let (x, y) = invert(&[0.0, 1.0, 2.0], &[9.0, 7.0, 5.0]).unwrap();
        assert_eq!((x, y), (vec![5.0, 7.0, 9.0], vec![2.0, 1.0, 0.0]));
        assert_eq!(invert(&[0.0, 1.0, 2.0], &[1.0, 3.0, 2.0]), None);
        assert_eq!(invert(&[0.0, 1.0, 2.0], &[4.0, 4.0, 4.0]), None);
    }
}
