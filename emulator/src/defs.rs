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
//! reads), resolves `cal:` curves against the [`Ledger`]s given (the `cal:` views of the strategy
//! ledgers, `ledger::Registry::cal_ledgers`) and refuses with
//! every missing or invalid field named.

use std::fmt;
use std::path::Path;

use crate::cycle::{ChenFlynn, FuelProps};

pub use crate::toml::{parse_toml, Entry, ParseError, Table, Value};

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
        "g" => ("kg", 1e-3, 0.0),
        "mg" => ("kg", 1e-6, 0.0),
        "W" => ("W", 1.0, 0.0),
        "kW" => ("W", 1e3, 0.0),
        "W/K" => ("W/K", 1.0, 0.0),
        "hp" => ("W", 745.699_871_582_270_2, 0.0),
        "PS" => ("W", 735.498_75, 0.0),
        "N*m" => ("N*m", 1.0, 0.0),
        "Pa" => ("Pa", 1.0, 0.0),
        "kPa" => ("Pa", 1e3, 0.0),
        "bar" => ("Pa", 1e5, 0.0),
        "bar*s/m" => ("Pa*s/m", 1e5, 0.0),
        "bar*s2/m2" => ("Pa*s2/m2", 1e5, 0.0),
        "kg*m2" => ("kg*m2", 1.0, 0.0),
        "N*m*s" => ("N*m*s", 1.0, 0.0),
        "kg/s" => ("kg/s", 1.0, 0.0),
        "g/s" => ("kg/s", 1e-3, 0.0),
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
        "mph" => ("m/s", 0.447_04, 0.0),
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
pub const CURVE_ROLES: [(&str, &str, &str); 7] = [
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
    // A frequency MAP sensor's output to the manifold pressure it stands for (boost plan F2).
    ("map.curve", "Hz", "Pa"),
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
                Value::Table(t) if t.is_inline() => doc.field_from(&e.key, e, t, &mut pr),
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
                    Value::Table(ft) if ft.is_inline() => {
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
                Value::Table(ft) if ft.is_inline() => self.field_from(&p, e, ft, pr),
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

    /// A number as the file writes it, in exactly `unit` (`None`: no unit), with no conversion,
    /// so the value keeps its bits.
    fn verbatim(&mut self, path: &str, unit: Option<&str>) -> f64 {
        let Some(f) = self.doc.field(path).filter(|f| f.v.is_some()) else {
            self.missing(path);
            return f64::NAN;
        };
        if f.unit.as_deref() != unit {
            self.pr.add(path, format!("unit must be {}", unit.map_or_else(|| "absent".to_string(), |u| format!("'{u}'"))));
            return f64::NAN;
        }
        match f.v.as_ref().and_then(Value::as_f64) {
            Some(v) => v,
            None => {
                self.pr.add(path, "not a number");
                f64::NAN
            }
        }
    }

    fn opt_positive(&mut self, path: &str, dim: &str) -> Option<f64> {
        let v = self.opt_num(path, dim)?;
        if v <= 0.0 {
            self.pr.add(path, "must be positive");
        }
        Some(v)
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

/// Why [`PlantDef::find`] has no engine file.
#[derive(Debug)]
pub enum EngineFileError {
    /// The ledger names no engine (`[application.*] engine`).
    NoLink,
    /// No `<id>.toml` in a definitions folder above the ledger.
    Missing { file: String, near: std::path::PathBuf },
    /// The file could not be read (or is over the size limit).
    Read { path: std::path::PathBuf, error: std::io::Error },
    /// The file was read and refused.
    Refused(Refusal),
    /// The vehicle file the ledger links (`[application.*] vehicle_def`) is not usable.
    Vehicle(DefFileError),
}

impl std::fmt::Display for EngineFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineFileError::NoLink => write!(f, "the ledger links no engine"),
            EngineFileError::Missing { file, near } => write!(f, "no engine file {file} above {}", near.display()),
            EngineFileError::Read { path, error } => write!(f, "{}: {error}", path.display()),
            EngineFileError::Refused(r) => write!(f, "{r}"),
            EngineFileError::Vehicle(e) => write!(f, "the vehicle: {e}"),
        }
    }
}

impl std::error::Error for EngineFileError {}

/// Why a definition file a ledger links (a vehicle, `[application.*] vehicle_def`) is not used.
#[derive(Debug)]
pub enum DefFileError {
    /// No `<id>.toml` in a definitions folder above the ledger.
    Missing { file: String, near: std::path::PathBuf },
    /// The file could not be read (or is over the size limit).
    Read { path: std::path::PathBuf, error: std::io::Error },
    /// The file was read and refused.
    Refused(Refusal),
}

impl std::fmt::Display for DefFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DefFileError::Missing { file, near } => write!(f, "no definition file {file} above {}", near.display()),
            DefFileError::Read { path, error } => write!(f, "{}: {error}", path.display()),
            DefFileError::Refused(r) => write!(f, "{r}"),
        }
    }
}

impl std::error::Error for DefFileError {}

/// The `<dir>/<id>.toml` definition file up the folders from each place in `near`, read within
/// [`crate::bounded::MAX_TEXT_BYTES`] and parsed.
fn find_doc(near: &[&std::path::Path], dir: &str, id: &str) -> Result<Doc, DefFileError> {
    let file = format!("{id}.toml");
    let path = near
        .iter()
        .flat_map(|n| n.ancestors())
        .flat_map(|a| [a.join("emulator/definitions").join(dir).join(&file), a.join("definitions").join(dir).join(&file)])
        .find(|p| p.is_file())
        .ok_or_else(|| DefFileError::Missing { file: format!("{dir}/{file}"), near: near.first().map_or_else(Default::default, |n| n.to_path_buf()) })?;
    let text = crate::bounded::read_text(&path, crate::bounded::MAX_TEXT_BYTES).map_err(|error| DefFileError::Read { path: path.clone(), error })?;
    Doc::parse(&text, &path.display().to_string()).map_err(DefFileError::Refused)
}

/// What the engine plant runs an engine on: its `[geometry]` cylinders, firing order and banks,
/// and its `[plant]` section, the numbers the plant uses written as it uses them (litres, g/s,
/// g, °C, sensor counts, rpm), read with no unit conversion so a value keeps its bits (boost
/// plan B1, AGENTS.md rule 2: no engine constant in the code).
#[derive(Clone, Debug, PartialEq)]
pub struct PlantDef {
    pub id: String,
    /// Firing order, cylinder numbers from 1.
    pub firing_order: Vec<u8>,
    /// Bank of each cylinder (index = cylinder number − 1), from 0 (the file counts from 1).
    pub bank_of: Vec<u8>,
    /// `plant.displacement`, litres.
    pub displacement_l: f64,
    /// `plant.injector_low_flow`, `plant.injector_flow` (g/s) and `plant.injector_breakpoint`
    /// (g): the two-slope injector, the low flow for the first `breakpoint` of each pulse.
    pub injector_low_gps: f64,
    pub injector_gps: f64,
    pub injector_breakpoint_g: f64,
    /// `plant.thermostat_open`, `plant.thermostat_full`, °C.
    pub thermostat_open_c: f64,
    pub thermostat_full_c: f64,
    /// `plant.tp_closed`, `plant.tp_wot`: the TP sensor's counts at closed and wide-open throttle.
    pub tp_closed: u16,
    pub tp_wot: u16,
    /// `plant.stoich`: the stoichiometric air/fuel mass ratio of the fuel the plant burns.
    pub stoich: f64,
    /// `plant.max_rpm`: the highest RPM the crank signal reaches.
    pub max_rpm: f64,
    /// `[boost]`: the charging hardware, when the engine has any (format F4).
    pub boost: Option<BoostKind>,
    /// A Roots engine's `[boost]` data (with `kind = "roots"`).
    pub roots: Option<RootsDef>,
    /// A turbocharged engine's `[boost]` data (with `kind = "turbo"`).
    pub turbo: Option<TurboDef>,
}

/// Where a sensor sits in the intake (`[boost] maf_at`, `act_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeStation {
    /// Between the filter and the throttle (or the compressor).
    Inlet,
    /// After the intercooler: the charge air.
    ChargeAir,
}

/// The breathing parts of a Roots engine (`[boost]`, SI). Every field is labelled in the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RootsDef {
    pub blower_displacement_m3: f64,
    pub drive_ratio: f64,
    pub leak_area_m2: f64,
    pub eta_x: f64,
    pub belt_efficiency: f64,
    pub bypass_area_m2: f64,
    pub bypass_vacuum_shut_pa: f64,
    pub bypass_vacuum_open_pa: f64,
    pub bypass_lag_s: f64,
    /// Heat the blower's casing and ducts pass to the air outside, per kelvin of its inlet and
    /// outlet gas above ambient, W/K; absent, none (each volume then holds what the blower and
    /// the bypass put in).
    pub blower_heat_loss_w_per_k: Option<f64>,
    pub intercooler_effectiveness: f64,
    pub intercooler_coefficient: f64,
    pub filter_coefficient: f64,
    pub filter_box_volume_m3: f64,
    pub blower_inlet_volume_m3: f64,
    pub blower_outlet_volume_m3: f64,
    pub manifold_volume_m3: f64,
    /// Throttle bore and the discharge coefficient of the open plate.
    pub throttle_bore_m: f64,
    pub throttle_cd: f64,
    pub idle_valve_area_m2: f64,
    pub closed_leak_area_m2: f64,
    pub volumetric_efficiency: f64,
    pub compression: f64,
    pub exhaust_backpressure_pa: f64,
    pub exhaust_reference_flow_kg_s: f64,
    pub maf_at: IntakeStation,
    pub act_at: IntakeStation,
}

/// The breathing parts of a turbocharged engine (`[boost]` with `kind = "turbo"`, SI). Every field
/// is labelled in the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurboDef {
    pub compressor_diameter_m: f64,
    pub compressor_a1: f64,
    pub compressor_a2: f64,
    pub compressor_eta_max: f64,
    pub compressor_phi_max: f64,
    pub compressor_speed_max_rps: f64,
    pub compressor_q_phi: f64,
    pub compressor_q_speed: f64,
    pub compressor_slow_coefficient: f64,
    pub turbine_c0: f64,
    pub turbine_k: f64,
    pub turbine_eta_max: f64,
    pub turbine_bsr_max: f64,
    pub turbine_radius_m: f64,
    pub rotor_inertia: f64,
    pub rotor_friction: f64,
    pub wastegate_area_m2: f64,
    pub wastegate_crack_pa: f64,
    pub wastegate_full_pa: f64,
    pub wastegate_lag_s: f64,
    pub wastegate_exhaust_ratio: f64,
    pub actuator_volume_m3: f64,
    pub actuator_feed_area_m2: f64,
    pub actuator_bleed_area_m2: f64,
    pub dump_area_m2: f64,
    pub dump_shut_pa: f64,
    pub dump_open_pa: f64,
    pub dump_lag_s: f64,
    pub intercooler_effectiveness: f64,
    pub intercooler_coefficient: f64,
    pub filter_coefficient: f64,
    pub exhaust_coefficient: f64,
    pub filter_box_volume_m3: f64,
    pub compressor_outlet_volume_m3: f64,
    pub intercooler_outlet_volume_m3: f64,
    pub manifold_volume_m3: f64,
    pub exhaust_manifold_volume_m3: f64,
    pub turbine_outlet_volume_m3: f64,
    pub exhaust_temp_idle_k: f64,
    pub exhaust_temp_full_k: f64,
    pub exhaust_temp_flow_kg_s: f64,
    /// The time constant of the exhaust's heat behind the fuel burned (a fuel cut cools the
    /// turbine's gas over about this long); absent, the exhaust takes no account of the fuel.
    pub exhaust_heat_lag_s: Option<f64>,
    /// The exhaust gas temperature of motored cylinders (no fuel burned), K: the charge's own
    /// temperature after compression and the hot iron it passes; absent, the charge air's.
    pub exhaust_temp_motored_k: Option<f64>,
    pub throttle_bore_m: f64,
    pub throttle_cd: f64,
    pub idle_valve_area_m2: f64,
    pub closed_leak_area_m2: f64,
    pub volumetric_efficiency: f64,
    pub compression: f64,
    pub maf_at: IntakeStation,
    pub act_at: IntakeStation,
}

/// What charges an engine (`[boost] kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoostKind {
    /// An exhaust turbocharger with a wastegate.
    Turbo,
    /// A belt-driven Roots blower with a bypass.
    Roots,
}

impl PlantDef {
    /// The `[plant]` fields, as dotted paths, each with the unit it must be written in.
    pub const PLANT: [(&'static str, Option<&'static str>); 10] = [
        ("plant.displacement", Some("L")),
        ("plant.injector_low_flow", Some("g/s")),
        ("plant.injector_flow", Some("g/s")),
        ("plant.injector_breakpoint", Some("g")),
        ("plant.thermostat_open", Some("degC")),
        ("plant.thermostat_full", Some("degC")),
        ("plant.tp_closed", None),
        ("plant.tp_wot", None),
        ("plant.stoich", None),
        ("plant.max_rpm", Some("rpm")),
    ];

    pub fn from_doc(doc: &Doc) -> Result<PlantDef, Refusal> {
        if doc.schema != Schema::Engine {
            return Err(wrong_schema(doc, Schema::Engine));
        }
        let mut n = Need::new(doc);
        let cylinders = n.count("geometry.cylinders", 16);
        let firing_order = n.index_list("geometry.firing_order", cylinders.max(1), true).into_iter().map(|c| c as u8).collect();
        let bank_of = if doc.field("geometry.bank_of_cylinder").is_some_and(|f| f.v.is_some()) {
            let b = n.index_list("geometry.bank_of_cylinder", 2, false);
            if b.len() != cylinders as usize {
                n.pr.add("geometry.bank_of_cylinder", format!("needs one entry per cylinder ({cylinders})"));
            }
            b.into_iter().map(|b| b.saturating_sub(1) as u8).collect()
        } else {
            vec![0; cylinders as usize]
        };
        let mut v = [0.0; 10];
        for (k, (path, unit)) in PlantDef::PLANT.iter().enumerate() {
            v[k] = n.verbatim(path, *unit);
        }
        for (k, path) in [(0, "plant.displacement"), (1, "plant.injector_low_flow"), (2, "plant.injector_flow"), (9, "plant.max_rpm")] {
            if v[k] <= 0.0 {
                n.pr.add(path, "must be positive");
            }
        }
        if v[3] < 0.0 {
            n.pr.add("plant.injector_breakpoint", "must not be negative");
        }
        if v[5] <= v[4] {
            n.pr.add("plant.thermostat_full", "must be above plant.thermostat_open");
        }
        let counts = |n: &mut Need, path: &str, x: f64| -> u16 {
            if !x.is_nan() && (x.fract() != 0.0 || !(0.0..=1023.0).contains(&x)) {
                n.pr.add(path, "must be whole A/D counts 0-1023");
            }
            x as u16
        };
        let (tp_closed, tp_wot) = (counts(&mut n, "plant.tp_closed", v[6]), counts(&mut n, "plant.tp_wot", v[7]));
        if tp_wot <= tp_closed {
            n.pr.add("plant.tp_wot", "must be above plant.tp_closed");
        }
        if v[8] <= 1.0 {
            n.pr.add("plant.stoich", "must be above 1");
        }
        let station = |n: &mut Need, path: &str| match n.string(path).as_str() {
            "inlet" => IntakeStation::Inlet,
            "charge_air" => IntakeStation::ChargeAir,
            other => {
                n.pr.add(path, format!("'{other}' is not inlet or charge_air"));
                IntakeStation::Inlet
            }
        };
        let boost = if doc.field("boost.kind").is_some() {
            match n.string("boost.kind").as_str() {
                "turbo" => Some(BoostKind::Turbo),
                "roots" => Some(BoostKind::Roots),
                other => {
                    n.pr.add("boost.kind", format!("'{other}' is not turbo or roots"));
                    None
                }
            }
        } else {
            None
        };
        let roots = (boost == Some(BoostKind::Roots)).then(|| RootsDef {
            blower_displacement_m3: n.positive("boost.blower_displacement", "m3"),
            drive_ratio: n.positive("boost.drive_ratio", "1"),
            leak_area_m2: n.num("boost.leak_area", "m2"),
            eta_x: n.positive("boost.eta_x", "1"),
            belt_efficiency: n.positive("boost.belt_efficiency", "1"),
            bypass_area_m2: n.positive("boost.bypass_area", "m2"),
            bypass_vacuum_shut_pa: n.num("boost.bypass_vacuum_shut", "Pa"),
            bypass_vacuum_open_pa: n.num("boost.bypass_vacuum_open", "Pa"),
            bypass_lag_s: n.positive("boost.bypass_lag", "s"),
            blower_heat_loss_w_per_k: n.opt_positive("boost.blower_heat_loss", "W/K"),
            intercooler_effectiveness: n.num("boost.intercooler_effectiveness", "1"),
            intercooler_coefficient: n.positive("boost.intercooler_coefficient", "1"),
            filter_coefficient: n.positive("boost.filter_coefficient", "1"),
            filter_box_volume_m3: n.positive("boost.filter_box_volume", "m3"),
            blower_inlet_volume_m3: n.positive("boost.blower_inlet_volume", "m3"),
            blower_outlet_volume_m3: n.positive("boost.blower_outlet_volume", "m3"),
            manifold_volume_m3: n.positive("boost.manifold_volume", "m3"),
            throttle_bore_m: n.positive("boost.throttle_bore", "m"),
            throttle_cd: n.positive("boost.throttle_cd", "1"),
            idle_valve_area_m2: n.positive("boost.idle_valve_area", "m2"),
            closed_leak_area_m2: n.num("boost.closed_leak_area", "m2"),
            volumetric_efficiency: n.positive("boost.volumetric_efficiency", "1"),
            compression: n.positive("geometry.compression", "1"),
            exhaust_backpressure_pa: n.num("boost.exhaust_backpressure", "Pa"),
            exhaust_reference_flow_kg_s: n.positive("boost.exhaust_reference_flow", "kg/s"),
            maf_at: station(&mut n, "boost.maf_at"),
            act_at: station(&mut n, "boost.act_at"),
        });
        let turbo = (boost == Some(BoostKind::Turbo)).then(|| TurboDef {
            compressor_diameter_m: n.positive("boost.compressor_diameter", "m"),
            compressor_a1: n.positive("boost.compressor_a1", "1"),
            compressor_a2: n.positive("boost.compressor_a2", "1"),
            compressor_eta_max: n.positive("boost.compressor_eta_max", "1"),
            compressor_phi_max: n.positive("boost.compressor_phi_max", "1"),
            compressor_speed_max_rps: n.positive("boost.compressor_speed_max", "rpm") / 60.0,
            compressor_q_phi: n.num("boost.compressor_q_phi", "1"),
            compressor_q_speed: n.num("boost.compressor_q_speed", "1"),
            compressor_slow_coefficient: n.positive("boost.compressor_slow_coefficient", "1"),
            turbine_c0: n.positive("boost.turbine_c0", "1"),
            turbine_k: n.positive("boost.turbine_k", "1"),
            turbine_eta_max: n.positive("boost.turbine_eta_max", "1"),
            turbine_bsr_max: n.positive("boost.turbine_bsr_max", "1"),
            turbine_radius_m: n.positive("boost.turbine_radius", "m"),
            rotor_inertia: n.positive("boost.rotor_inertia", "kg*m2"),
            rotor_friction: n.num("boost.rotor_friction", "N*m*s"),
            wastegate_area_m2: n.positive("boost.wastegate_area", "m2"),
            wastegate_crack_pa: n.num("boost.wastegate_crack", "Pa"),
            wastegate_full_pa: n.positive("boost.wastegate_full", "Pa"),
            wastegate_lag_s: n.positive("boost.wastegate_lag", "s"),
            wastegate_exhaust_ratio: n.num("boost.wastegate_exhaust_ratio", "1"),
            actuator_volume_m3: n.positive("boost.actuator_volume", "m3"),
            actuator_feed_area_m2: n.positive("boost.actuator_feed_area", "m2"),
            actuator_bleed_area_m2: n.positive("boost.actuator_bleed_area", "m2"),
            dump_area_m2: n.num("boost.dump_area", "m2"),
            dump_shut_pa: n.num("boost.dump_shut", "Pa"),
            dump_open_pa: n.positive("boost.dump_open", "Pa"),
            dump_lag_s: n.positive("boost.dump_lag", "s"),
            intercooler_effectiveness: n.num("boost.intercooler_effectiveness", "1"),
            intercooler_coefficient: n.positive("boost.intercooler_coefficient", "1"),
            filter_coefficient: n.positive("boost.filter_coefficient", "1"),
            exhaust_coefficient: n.positive("boost.exhaust_coefficient", "1"),
            filter_box_volume_m3: n.positive("boost.filter_box_volume", "m3"),
            compressor_outlet_volume_m3: n.positive("boost.compressor_outlet_volume", "m3"),
            intercooler_outlet_volume_m3: n.positive("boost.intercooler_outlet_volume", "m3"),
            manifold_volume_m3: n.positive("boost.manifold_volume", "m3"),
            exhaust_manifold_volume_m3: n.positive("boost.exhaust_manifold_volume", "m3"),
            turbine_outlet_volume_m3: n.positive("boost.turbine_outlet_volume", "m3"),
            exhaust_temp_idle_k: n.positive("boost.exhaust_temp_idle", "K"),
            exhaust_temp_full_k: n.positive("boost.exhaust_temp_full", "K"),
            exhaust_temp_flow_kg_s: n.positive("boost.exhaust_temp_flow", "kg/s"),
            exhaust_heat_lag_s: n.opt_positive("boost.exhaust_heat_lag", "s"),
            exhaust_temp_motored_k: n.opt_positive("boost.exhaust_temp_motored", "K"),
            throttle_bore_m: n.positive("boost.throttle_bore", "m"),
            throttle_cd: n.positive("boost.throttle_cd", "1"),
            idle_valve_area_m2: n.positive("boost.idle_valve_area", "m2"),
            closed_leak_area_m2: n.num("boost.closed_leak_area", "m2"),
            volumetric_efficiency: n.positive("boost.volumetric_efficiency", "1"),
            compression: n.positive("geometry.compression", "1"),
            maf_at: station(&mut n, "boost.maf_at"),
            act_at: station(&mut n, "boost.act_at"),
        });
        if let Some(d) = &turbo {
            if d.wastegate_full_pa <= d.wastegate_crack_pa {
                n.pr.add("boost.wastegate_full", "must be above boost.wastegate_crack");
            }
            if d.dump_open_pa <= d.dump_shut_pa {
                n.pr.add("boost.dump_open", "must be above boost.dump_shut");
            }
        }
        n.done(PlantDef {
            id: doc.id.clone(),
            firing_order,
            bank_of,
            displacement_l: v[0],
            injector_low_gps: v[1],
            injector_gps: v[2],
            injector_breakpoint_g: v[3],
            thermostat_open_c: v[4],
            thermostat_full_c: v[5],
            tp_closed,
            tp_wot,
            stoich: v[8],
            max_rpm: v[9],
            roots,
            turbo,
            boost,
        })
    }

    /// The engine file `id`: the first `emulator/definitions/engines/<id>.toml` or
    /// `definitions/engines/<id>.toml` up the folders from each place in `near` (the ledger's
    /// file, then the working folder), read within [`crate::bounded::MAX_TEXT_BYTES`] and parsed.
    pub fn find(near: &[&std::path::Path], id: &str) -> Result<PlantDef, EngineFileError> {
        let file = format!("{id}.toml");
        let path = near
            .iter()
            .flat_map(|n| n.ancestors())
            .flat_map(|a| [a.join("emulator/definitions/engines").join(&file), a.join("definitions/engines").join(&file)])
            .find(|p| p.is_file())
            .ok_or_else(|| EngineFileError::Missing { file: file.clone(), near: near.first().map_or_else(Default::default, |n| n.to_path_buf()) })?;
        let text = crate::bounded::read_text(&path, crate::bounded::MAX_TEXT_BYTES).map_err(|error| EngineFileError::Read { path: path.clone(), error })?;
        let doc = Doc::parse(&text, &path.display().to_string()).map_err(EngineFileError::Refused)?;
        PlantDef::from_doc(&doc).map_err(EngineFileError::Refused)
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
    /// Road-speed sensor pulses per mile (`wheels.vss_pulses_per_mile`); `None` where the file
    /// gives none, and the plant then drives no VSS.
    pub vss_pulses_per_mile: Option<f64>,
    pub doc: Doc,
}

impl VehicleDef {
    pub const REQUIRED: [&'static str; 7] =
        ["driveline.gears", "driveline.final_drive", "driveline.efficiency", "wheels.radius", "body.mass", "body.cda", "body.crr"];
    pub const OPTIONAL: [&'static str; 1] = ["wheels.vss_pulses_per_mile"];

    /// Miles per hour per VSS hertz, where the file gives the sensor's pulses per mile.
    pub fn vss_mph_per_hz(&self) -> Option<f64> {
        self.vss_pulses_per_mile.map(|p| 3600.0 / p)
    }

    /// The vehicle file `id`: the first `emulator/definitions/vehicles/<id>.toml` or
    /// `definitions/vehicles/<id>.toml` up the folders from each place in `near`, read within
    /// [`crate::bounded::MAX_TEXT_BYTES`] and parsed.
    pub fn find(near: &[&std::path::Path], id: &str) -> Result<VehicleDef, DefFileError> {
        let doc = find_doc(near, "vehicles", id)?;
        VehicleDef::from_doc(&doc).map_err(DefFileError::Refused)
    }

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
            vss_pulses_per_mile: n.opt_positive("wheels.vss_pulses_per_mile", "1"),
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
// Strategy ledgers: the per-catch `cal:` view
// ---------------------------------------------------------------------------------------------

/// Byte or word function entries (the one `Width`, shared with the definitions).
pub use crate::tables::Width;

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
pub struct LedgerCurve<'a> {
    pub addr: u16,
    /// The hardware path it stands in for, e.g. `maf.curve`.
    pub role: &'a str,
    /// How its axes relate to the role's.
    pub axes: Axes,
    pub name: &'a str,
    pub width: Width,
    pub y_signed: bool,
    /// Raw (X, Y) pairs as stored in the ROM (X descending, ending at the minimum X).
    pub raw: &'a [(u16, u16)],
    pub x_scale: f64,
    pub x_unit: &'a str,
    pub y_scale: f64,
    pub y_unit: &'a str,
}

impl LedgerCurve<'_> {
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

/// What a strategy's calibration says about the parts: the `cal:` view of one strategy ledger
/// (`ledger::Registry::cal_ledgers`), for its reference member's catch code.
/// It borrows the registry it was made from (`'a`).
#[derive(Clone, Debug, PartialEq)]
pub struct Ledger<'a> {
    /// Catch code, as written in `cal:<catch>`.
    pub catch: &'a str,
    pub strategy: &'a str,
    pub curves: Vec<LedgerCurve<'a>>,
}

impl<'a> Ledger<'a> {
    pub fn curve_at(&self, addr: u16) -> Option<&LedgerCurve<'a>> {
        self.curves.iter().find(|c| c.addr == addr)
    }

    pub fn curve_for(&self, role: &str) -> Option<&LedgerCurve<'a>> {
        self.curves.iter().find(|c| c.role == role)
    }
}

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
        } else if let Some(l) = ledgers.iter().find(|l| l.catch == catch) {
            // `STRATEGY/CATCH`: the catch picks the ledger view, and the strategy must be its.
            let named = strategy.split('/').next().unwrap_or("");
            if strategy.contains('/') && named != l.strategy {
                pr.add("strategy", format!("the ledger for {catch} is strategy {}, not {named}", l.strategy));
            }
        } else {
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
                (vehicle.as_mut(), [&VehicleDef::REQUIRED, &VehicleDef::OPTIONAL])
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
        let cal = crate::library::tests::gufb_cal();
        let maf = cal.curve_at(0x8DE2).unwrap();
        assert_eq!(maf.role, "maf.curve");
        assert_eq!(cal.curve_for("bp.curve").unwrap().addr, 0x8C78);
        let (x, y) = maf.points();
        assert_eq!(x[0], 0.0);
        assert!((y[0] - 43.0 * 0.3168).abs() < 1e-12);
        // Thermistor Y is signed: (255, 0xEC) is −20 × 2 °F = −40 °F at the top of the counts.
        let (_, ty) = cal.curve_for("thermistor.curve").unwrap().points();
        assert_eq!(*ty.last().unwrap(), -40.0);
        // ISC: 0.25 lb/min needs 39 % duty (plan §4.2, fn9256 read backwards).
        let isc = cal.curve_for("idle_air.curve").unwrap();
        let (ix, iy) = isc.points();
        let c = Curve { origin: Origin::Part, label: Label::Fact, x_unit: "lb/min".into(), y_unit: "%".into(), x: ix, y: iy };
        assert!((c.eval(0.25) - 39.0).abs() < 0.05, "{}", c.eval(0.25));
        // Thermistor X is A/D counts / 4 in the ROM: (232, 0xEC) is 928 counts, −40 °F.
        let (tx, ty) = crate::library::tests::gufb_cal().curve_at(0x8DB0).unwrap().points();
        assert_eq!((tx[8], ty[8], *tx.last().unwrap()), (928.0, -40.0, 1020.0));
    }

    #[test]
    fn ledger_axes_match_their_roles() {
        for c in crate::library::tests::gufb_cal().curves {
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
