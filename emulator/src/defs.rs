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
        // A torque converter's K-factor: impeller speed over the square root of its torque.
        "rpm/sqrt(N*m)" => ("rpm/sqrt(N*m)", 1.0, 0.0),
        "rpm/sqrt(lbf*ft)" => ("rpm/sqrt(N*m)", 0.858_815_738_1, 0.0),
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
        "1/K" => ("1/K", 1.0, 0.0),
        "g/mol" => ("kg/mol", 1e-3, 0.0),
        "degC" => ("K", 1.0, 273.15),
        "V" => ("V", 1.0, 0.0),
        "ohm" => ("ohm", 1.0, 0.0),
        "kohm" => ("ohm", 1e3, 0.0),
        "Hz" => ("Hz", 1.0, 0.0),
        "mph" => ("m/s", 0.447_04, 0.0),
        "km/h" => ("m/s", 1.0 / 3.6, 0.0),
        "J/kg" => ("J/kg", 1.0, 0.0),
        "MJ/kg" => ("J/kg", 1e6, 0.0),
        "J/kg/K" => ("J/kg/K", 1.0, 0.0),
        "inHg" => ("Pa", 3386.389, 0.0),
        "inH2O" => ("Pa", 249.0889, 0.0),
        "psi" => ("Pa", 6894.757, 0.0),
        "mm2" => ("m2", 1e-6, 0.0),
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
    /// Interpolation of the logarithm of Y (Y positive), clamped to the ends: the way a
    /// thermistor's resistance runs between the points of its table.
    pub fn eval_log(&self, x: f64) -> f64 {
        let n = self.x.len();
        if n == 0 || self.y.iter().any(|y| *y <= 0.0) {
            return self.eval(x);
        }
        if x <= self.x[0] {
            return self.y[0];
        }
        if x >= self.x[n - 1] {
            return self.y[n - 1];
        }
        let i = self.x.partition_point(|&xi| xi <= x).max(1);
        let (x0, x1, y0, y1) = (self.x[i - 1], self.x[i], self.y[i - 1].ln(), self.y[i].ln());
        if x1 == x0 { self.y[i] } else { (y0 + (x - x0) * (y1 - y0) / (x1 - x0)).exp() }
    }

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
    Transmission,
}

impl Schema {
    pub fn parse(s: &str) -> Option<Schema> {
        match s {
            "engine/1" => Some(Schema::Engine),
            "hardware/1" => Some(Schema::Hardware),
            "vehicle/1" => Some(Schema::Vehicle),
            "environment/1" => Some(Schema::Environment),
            "build/1" => Some(Schema::Build),
            "transmission/1" => Some(Schema::Transmission),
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
            Schema::Transmission => "transmission",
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
                        reason: format!("unknown or missing schema {schema_str:?}; expected engine/1, hardware/1, vehicle/1, environment/1, build/1 or transmission/1"),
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
            Some(_) => {
                let c = c.clone();
                self.points_curve(&c, rx, ry)
            }
        }
    }

    /// A curve whose points are in the file (origin `part` or `model`), on the axes `rx` to `ry`
    /// (SI dimension names), ascending in X.
    fn points_curve(&mut self, c: &CurveDef, rx: &str, ry: &str) -> Option<Curve> {
        let path = c.path.as_str();
        let o = c.origin.clone()?;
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
        Some(Curve { origin: o, label: c.label, x_unit: rx.to_string(), y_unit: ry.to_string(), x, y })
    }

    /// An optional string field.
    fn opt_string(&mut self, path: &str) -> Option<String> {
        match self.doc.field(path).and_then(|f| f.v.as_ref())? {
            Value::Str(s) => Some(s.clone()),
            v => {
                self.pr.add(path, format!("expected a string, found {}", v.kind()));
                None
            }
        }
    }

    /// An optional true or false.
    fn opt_bool(&mut self, path: &str) -> Option<bool> {
        match self.doc.field(path).and_then(|f| f.v.as_ref())? {
            Value::Bool(b) => Some(*b),
            v => {
                self.pr.add(path, format!("expected true or false, found {}", v.kind()));
                None
            }
        }
    }

    /// An optional whole number `lo..=hi`.
    fn opt_whole(&mut self, path: &str, lo: u32, hi: u32) -> Option<u32> {
        let v = self.opt_num(path, "1")?;
        if v.fract() != 0.0 || v < f64::from(lo) || v > f64::from(hi) {
            self.pr.add(path, format!("must be a whole number {lo}..{hi}"));
            return None;
        }
        Some(v as u32)
    }

    /// A required array of short names (letters, digits, `_`), each at most once.
    fn names(&mut self, path: &str) -> Vec<String> {
        let Some(v) = self.doc.field(path).and_then(|f| f.v.as_ref()) else {
            self.missing(path);
            return Vec::new();
        };
        let list: Option<Vec<String>> = match v {
            Value::Array(a) => a.iter().map(|x| x.as_str().map(str::to_string)).collect(),
            _ => None,
        };
        let Some(list) = list.filter(|l| !l.is_empty()) else {
            self.pr.add(path, "expected a non-empty array of names");
            return Vec::new();
        };
        for (i, name) in list.iter().enumerate() {
            if !is_name(name) {
                self.pr.add(path, format!("'{name}' is not a name (1 to 16 letters, digits or '_')"));
            } else if list[..i].contains(name) {
                self.pr.add(path, format!("'{name}' is listed twice"));
            }
        }
        list
    }

    /// A curve whose points are in the file, on the axes `rx` to `ry` (SI dimension names): the
    /// part's own data or a model placeholder, never a `cal:` reference.
    fn file_curve(&mut self, path: &str, rx: &str, ry: &str) -> Option<Curve> {
        let Some(c) = self.doc.curve_def(path).cloned() else {
            self.pr.add(path, "curve not in the file");
            return None;
        };
        match c.origin {
            None => {
                self.pr.add(path, "curve is UNKNOWN; give its points");
                None
            }
            Some(Origin::Cal { .. }) => {
                self.pr.add(path, "this curve is the part's: give its points (origin part or model), not a cal: reference");
                None
            }
            Some(_) => self.points_curve(&c, rx, ry),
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
    /// `friction.inertia`, kg·m², where the file gives it.
    pub inertia_kgm2: Option<f64>,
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
    pub const REQUIRED: [&'static str; 18] = [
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
        "model.burn_ref",
        "model.wiebe_a",
        "model.wiebe_m",
        "model.heat_mult",
        "model.knock_tau_mult",
    ];

    /// Fields read when present. `friction.inertia` is the plant's (it runs an engine whose file
    /// leaves it UNKNOWN on [`crate::engine::INERTIA_STAND_IN_KGM2`]); the closed cycle does not
    /// use it, so a file without it still gets its torque map.
    pub const OPTIONAL: [&'static str; 2] = ["geometry.bank_of_cylinder", "friction.inertia"];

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
        let inertia_kgm2 = n.opt_positive("friction.inertia", "kg*m2");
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
    /// The transmission file the vehicle names (`driveline.transmission`) is not usable.
    Transmission(DefFileError),
    /// The engine chosen for a strategy has another cylinder count than the engine its ledger
    /// links: its injectors and ignition would not match the engine (RUTH on BOB B3).
    Cylinders { engine: String, cylinders: usize, strategy: usize },
}

impl std::fmt::Display for EngineFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineFileError::NoLink => write!(f, "the ledger links no engine"),
            EngineFileError::Missing { file, near } => write!(f, "no engine file {file} above {}", near.display()),
            EngineFileError::Read { path, error } => write!(f, "{}: {error}", path.display()),
            EngineFileError::Refused(r) => write!(f, "{r}"),
            EngineFileError::Vehicle(e) => write!(f, "the vehicle: {e}"),
            EngineFileError::Transmission(e) => write!(f, "the vehicle's transmission: {e}"),
            EngineFileError::Cylinders { engine, cylinders, strategy } => write!(f, "engine {engine} has {cylinders} cylinders; the strategy runs {strategy}"),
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
    /// `[induction]`: the intake of an engine with no compressor ([`IntakeDef`]). `None` where the
    /// file gives none of [`IntakeDef::KEYS`] (and for a `[boost]` engine, whose intake is named
    /// there): the plant then breathes through its legacy divider, a PLACEHOLDER.
    pub intake: Option<IntakeDef>,
    /// `[egr]`: the exhaust gas recirculation into that intake's manifold ([`EgrDef`]). `None`
    /// where the file gives none: no exhaust is recirculated.
    pub egr: Option<EgrDef>,
    /// `plant.fuel_vapour_share`, `plant.fuel_film_tau` and `plant.fuel_film_unburned`: the port
    /// fuel film (all three or none). `None`: no film, every gram injected burns in the charge it
    /// was injected for.
    pub fuel_film: Option<FuelFilm>,
    /// `plant.starter_stall_torque` and `plant.starter_free_rpm` (both or neither). `None`: the
    /// engine has no starter, so it cannot be cranked.
    pub starter: Option<Starter>,
    /// `plant.cid_rise`, degrees after cylinder 1's compression TDC at which the camshaft signal
    /// rises (it falls 360 degrees later). `None`: the plant's own convention.
    pub cid_rise_deg: Option<f64>,
    /// `friction.inertia`: the engine's rotating inertia with its flywheel (and clutch), kg·m².
    /// It sets how fast the crank runs up on the starter and on combustion and how fast it coasts
    /// with no fuel. `None` where the file leaves it UNKNOWN (no source found): the plant then
    /// runs on [`crate::engine::INERTIA_STAND_IN_KGM2`].
    pub inertia_kgm2: Option<f64>,
    /// `friction.a`, `b`, `c`, `d` with `geometry.stroke` and `geometry.compression`: the
    /// engine's rubbing friction ([`PlantFriction`]). `None` where the file leaves any of the six
    /// UNKNOWN or absent: the plant then runs on its stand-in friction line, a PLACEHOLDER
    /// ([`crate::engine::EngineConfig::fmep_bar`]).
    pub friction: Option<PlantFriction>,
    /// `[oil]`: how the rubbing friction rises with a cold engine ([`OilFriction`]). `None`
    /// where the file gives no `[oil]` key: the friction then has no temperature term.
    pub oil: Option<OilFriction>,
    /// `model.cold_burn_*` and `model.charge_burn_*`: how the burn slows in a cold engine and
    /// with cold air ([`ColdBurn`]). `None` where the file gives none: the torque map is the warm
    /// engine's at every temperature.
    pub cold_burn: Option<ColdBurn>,
    /// `[exhaust]`: when unburned charge left in the exhaust ignites there ([`ExhaustDef`]).
    /// `None` where the file gives none: no afterfire.
    pub exhaust: Option<ExhaustDef>,
    /// `[thermal]`: what the engine's coolant sensor has to warm ([`ThermalDef`]). `None` where
    /// the file gives no `[thermal]` key: the plant then warms its stand-in heat capacity
    /// ([`crate::engine::HEAT_CAPACITY_STAND_IN_J_PER_K`]), a PLACEHOLDER.
    pub thermal: Option<ThermalDef>,
    /// `induction.runner_*`: the intake's switched runners ([`RunnerDef`]); `None` where the
    /// file names no runner kind (an engine with fixed runners).
    pub runner: Option<RunnerDef>,
    /// The torque the engine makes per gram of air against speed, load and spark, from the
    /// closed-cycle model on the file's geometry, cam and burn ([`crate::cycle::TorqueMap`]), or
    /// why there is none: the file lacks a field that model needs ([`EngineDef::REQUIRED`]), and
    /// the plant then takes its stand-ins (a fixed MBT line, one figure per gram:
    /// [`crate::engine::TORQUE_PER_GRAM_STAND_IN`]), PLACEHOLDERS.
    pub torque_model: Result<std::sync::Arc<crate::cycle::TorqueMap>, String>,
    /// `ratings.peak_power`'s rpm: the speed the engine makes its rated power at. `None` where
    /// the file gives no rating speed.
    pub rated_rpm: Option<f64>,
    /// `plant.crank_gap_btdc`: where the engine's 36-1 crank wheel has its missing tooth, degrees
    /// BTDC of cylinder 1. `None`: the file gives none, and the wheel is taken to be the one the
    /// module's ignition stage expects.
    pub crank_gap_btdc: Option<f64>,
}

/// An engine's rubbing friction as the plant's speed balance takes it: the engine file's
/// Chen-Flynn coefficients (`[friction] a, b, c, d`) with the stroke that turns crank speed into
/// the model's piston speed and the compression ratio its peak-pressure term needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantFriction {
    pub chen_flynn: ChenFlynn,
    pub stroke_m: f64,
    pub compression: f64,
}

impl PlantFriction {
    /// The peak cylinder pressure the Chen-Flynn `b` term multiplies, Pa, for a manifold at
    /// `map_pa` and a charge burning with the share `burn` (0 to 1) of the best torque. The
    /// plant has no cylinder-pressure trace, so this is an estimate (INFERENCE): the motored
    /// peak, the manifold pressure compressed polytropically (n = 1.3), times 1 + 2.3 x `burn`.
    /// The 2.3 is read off this repository's own closed-cycle runs at best spark
    /// (emulator/docs/plans/evidence/engine-physics/run_calibrated.txt: 52 to 59 bar on the
    /// 9.0:1 5.0 and 66 to 70 bar on the 9.7:1 Duratec at wide-open throttle, 3.0 to 3.6 times
    /// the motored peak). With `b` = 0.006 the term is 0.07 bar at a warm idle and 0.3 to 0.4
    /// bar at wide-open throttle, so a 30 % error in it moves the friction by 0.02 to 0.1 bar.
    pub fn peak_pressure_pa(&self, map_pa: f64, burn: f64) -> f64 {
        map_pa.max(0.0) * self.compression.powf(1.3) * (1.0 + 2.3 * burn.clamp(0.0, 1.0))
    }

    /// Friction mean effective pressure, Pa, at crank speed `w` (rad/s): `a + b p_max + c S_f +
    /// d S_f^2` with `S_f = w x stroke / 2` ([`ChenFlynn`]).
    pub fn fmep_pa(&self, w: f64, p_max_pa: f64) -> f64 {
        let cf = &self.chen_flynn;
        let sf = w * self.stroke_m / 2.0;
        cf.a + cf.b * p_max_pa + cf.c * sf + cf.d * sf * sf
    }
}

/// How an engine's rubbing friction rises as its oil thickens (the engine file's `[oil]`;
/// emulator/docs/plans/evidence/cold-start/friction-sources.md): the warm friction times
/// `(nu(T) / nu(T_ref))^n` (Darnton 1997 Eq. 6.9, Morgan 2003 Eq. 3.20), with the oil's kinematic
/// viscosity from its two Walther constants, and, where the file gives it, a start factor that
/// fades as the oil films at the rubbing surfaces warm after the engine begins to turn
/// ([`StartFriction`]). The
/// pumping loss is not scaled. The plant has one thermal lump, so `T` is the lump's temperature:
/// right just after a soak, and 13-16 % low on the friction in the middle of a warm-up, when the
/// oil runs 15-20 K behind the coolant (the note's section 4, INFERENCE).
#[derive(Clone, Debug, PartialEq)]
pub struct OilFriction {
    /// `oil.walther_w1`, `oil.walther_w2`: nu = exp(exp(w1 + w2 ln T)) - 0.6, T in K, nu in
    /// mm2/s.
    pub walther: (f64, f64),
    /// `oil.viscosity_exponent`: n.
    pub exponent: f64,
    /// `oil.reference_temp`: the temperature the file's friction coefficients hold at, degC.
    pub reference_c: f64,
    /// `[oil.start_ratio]`, `oil.start_decay` and `oil.start_soak`, where the file gives them.
    pub start: Option<StartFriction>,
}

/// The extra friction of a start (Burrows 1998 ch. 8; emulator/docs/plans/evidence/cold-start/
/// starter-sources.md section 3): the oil films at the bearings are as cold as the soak when the
/// engine begins to turn, so friction starts at `ratio(T)` times the steady figure and falls to it
/// as the films warm, over `decay`; standing, the films cool back toward the block and the excess
/// returns toward `ratio(T) - 1` over `soak`. The plant carries the excess as state.
#[derive(Clone, Debug, PartialEq)]
pub struct StartFriction {
    /// `[oil.start_ratio]`: the initial friction over the steady figure against the soak
    /// temperature, (degC, ratio), ascending; linear between points and held past the ends.
    pub ratio: Vec<(f64, f64)>,
    pub decay_s: f64,
    pub soak_s: f64,
}

/// How the burn slows in a cold engine (emulator/docs/plans/evidence/cold-start/
/// cold-combustion-sources.md, Recommended 1-3): the torque map's burn multiplier
/// `k = exp(b (T_ref - T_coolant)) x (T_charge / T_charge_ref)^-e`, temperatures in K for the
/// charge, the coolant term 1 at and above its reference. The coolant term holds the charge's
/// heating by the walls; the charge term is the intake air's own temperature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColdBurn {
    /// `model.cold_burn_coefficient`, b, per K.
    pub coolant_per_k: f64,
    /// `model.cold_burn_ref_temp`, degC.
    pub coolant_ref_c: f64,
    /// `model.charge_burn_exponent`, e.
    pub charge_exponent: f64,
    /// `model.charge_burn_ref_temp`, degC.
    pub charge_ref_c: f64,
}

/// Afterfire in the exhaust (research/05-hardware-io/ataff-definition/r16-overrun-burble.md
/// section 7): a cylinder's charge that leaves unburned (a misfire, a cut cylinder the port film
/// still feeds, no spark) goes down its bank's pipe as a slug of fuel vapour and air; when that
/// slug is within the fuel's flammability limits and the bank's next blowdown is at least the
/// ignition temperature, it burns there: a pop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExhaustDef {
    /// `exhaust.afterfire_ignition_temp`: the blowdown temperature that lights a slug, K.
    pub ignition_k: f64,
    /// `exhaust.fuel_lean_limit`, `exhaust.fuel_rich_limit`: the fuel vapour's flammability
    /// limits in air, mole (volume) fractions.
    pub lean: f64,
    pub rich: f64,
    /// `exhaust.fuel_vapour_molar_mass`, kg/mol.
    pub fuel_molar_kg: f64,
    /// `exhaust.limiting_oxygen`: the oxygen mole fraction below which no fuel share burns (the
    /// burned gas in a slug is the inert diluent).
    pub limiting_o2: f64,
}

impl ExhaustDef {
    pub const KEYS: [&'static str; 5] = ["exhaust.afterfire_ignition_temp", "exhaust.fuel_lean_limit", "exhaust.fuel_rich_limit", "exhaust.fuel_vapour_molar_mass", "exhaust.limiting_oxygen"];
    /// Air's molar mass, kg/mol, and its oxygen mole fraction (FACT, dry air).
    pub const AIR_MOLAR_KG: f64 = 0.028_96;
    pub const AIR_O2: f64 = 0.2095;

    /// Whether `fuel_g` of vapour with `air_g` of air in `gas_mol` moles of slug (the vapour,
    /// its air and any burned gas) can burn: the vapour's mole fraction within the limits and
    /// the oxygen's at or above the limiting concentration.
    pub fn flammable(&self, fuel_g: f64, air_g: f64, gas_mol: f64) -> bool {
        if fuel_g <= 0.0 || air_g <= 0.0 || gas_mol <= 0.0 {
            return false;
        }
        let x = fuel_g * 1e-3 / self.fuel_molar_kg / gas_mol;
        let o2 = Self::AIR_O2 * air_g * 1e-3 / Self::AIR_MOLAR_KG / gas_mol;
        (self.lean..=self.rich).contains(&x) && o2 >= self.limiting_o2
    }
}

impl ColdBurn {
    pub const KEYS: [&'static str; 4] = ["model.cold_burn_coefficient", "model.cold_burn_ref_temp", "model.charge_burn_exponent", "model.charge_burn_ref_temp"];

    /// The burn multiplier at coolant `coolant_c` and intake air `charge_c`, degC.
    pub fn k(&self, coolant_c: f64, charge_c: f64) -> f64 {
        let cool = (self.coolant_per_k * (self.coolant_ref_c - coolant_c).max(0.0)).exp();
        let charge = ((charge_c + 273.15).max(1.0) / (self.charge_ref_c + 273.15)).powf(-self.charge_exponent);
        cool * charge
    }
}

impl OilFriction {
    /// The temperatures the viscosity is evaluated within, degC: the published Walther fits
    /// are tabulated from -30 to 150 degC (the note's section 3), and a lump outside that is
    /// read at the nearer end rather than extrapolated.
    pub const RANGE_C: (f64, f64) = (-40.0, 150.0);

    /// The oil's kinematic viscosity at `t_c`, mm2/s.
    pub fn viscosity_cst(&self, t_c: f64) -> f64 {
        let t_k = t_c.clamp(Self::RANGE_C.0, Self::RANGE_C.1) + 273.15;
        (self.walther.0 + self.walther.1 * t_k.ln()).exp().exp() - 0.6
    }

    /// The rubbing friction at `t_c` as a share of the friction at the reference temperature.
    pub fn ratio(&self, t_c: f64) -> f64 {
        (self.viscosity_cst(t_c) / self.viscosity_cst(self.reference_c)).powf(self.exponent)
    }

    /// The initial start factor after a soak at `t_c`, degC (1 with no `[oil] start_*`).
    pub fn start_ratio(&self, t_c: f64) -> f64 {
        let Some(s) = &self.start else { return 1.0 };
        let r = &s.ratio;
        match r.iter().position(|&(x, _)| x >= t_c) {
            None => r.last().map_or(1.0, |p| p.1),
            Some(0) => r[0].1,
            Some(k) => {
                let ((x0, y0), (x1, y1)) = (r[k - 1], r[k]);
                y0 + (y1 - y0) * (t_c - x0) / (x1 - x0)
            }
        }
    }

    /// The start excess `e` (the factor less 1) after `dt` seconds at the lump temperature
    /// `t_c`: decaying over `start_decay` while the engine turns, returning toward the soak's
    /// `start_ratio(t_c) - 1` over `start_soak` while it stands (0 with no `[oil] start_*`).
    pub fn start_excess(&self, e: f64, t_c: f64, turning: bool, dt: f64) -> f64 {
        let Some(s) = &self.start else { return 0.0 };
        if turning {
            e * (-dt / s.decay_s).exp()
        } else {
            let target = self.start_ratio(t_c) - 1.0;
            target + (e - target) * (-dt / s.soak_s).exp()
        }
    }
}

/// An engine's switched intake runners (`[induction] runner_kind`, `runner_travel`, the
/// position switch's two levels where the actuator has one, and the vacuum chain where the
/// actuator is a vacuum one). The plant moves the runners from the module's runner output over
/// the travel time (directly, or through the vacuum chain: [`VacuumRunner`]) and, where there is a
/// switch, puts its level on the module's feedback input; with no switch the input is an open
/// line. Their effect on breathing is the engine's second efficiency curve, where it gives one
/// ([`IntakeDef::volumetric_efficiency_curve_moved`]).
#[derive(Clone, Debug, PartialEq)]
pub struct RunnerDef {
    /// `induction.runner_kind`: what the hardware is called (IMRC, VIS, ...); a name only.
    pub kind: String,
    /// `induction.runner_travel`: seconds for the actuator's full travel.
    pub travel_s: f64,
    /// `induction.runner_feedback_rest` and `runner_feedback_moved`: the position switch's line,
    /// volts at the module's input, with the runners at rest (the output off) and moved (the
    /// output on, travel complete). `None`: the actuator reports no position.
    pub feedback_v: Option<(f64, f64)>,
    /// `induction.runner_actuator = "vacuum"` and its keys: the chain from the module's output
    /// to the runners through a vacuum solenoid. `None`: the actuator follows the output
    /// directly.
    pub vacuum: Option<VacuumRunner>,
}

/// A vacuum-operated runner actuator and its supply (`[induction] runner_actuator = "vacuum"`):
/// the module's output switches a solenoid, which passes vacuum from the supply (the manifold,
/// through a reservoir where the engine has one) to the actuator, or vents the actuator to the
/// air; the actuator's diaphragm moves the runners against its spring as the vacuum rises from
/// where its stroke starts to where it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VacuumRunner {
    /// `induction.runner_solenoid`: `normally-closed` (it passes vacuum only energised, the
    /// module's output on) or `normally-open` (only de-energised).
    pub solenoid_normally_open: bool,
    /// `induction.runner_vacuum_position`: the position vacuum pulls the actuator to, `moved`
    /// (true) or `rest` (false); its spring returns it to the other.
    pub vacuum_to_moved: bool,
    /// `induction.runner_vacuum_start` and `runner_vacuum_full`: the vacuum below ambient, Pa,
    /// where the actuator starts to leave its spring position and where it completes its stroke.
    pub start_pa: f64,
    pub full_pa: f64,
    /// `induction.runner_reservoir_volume`, `runner_check_valve` and `runner_actuator_volume`:
    /// a vacuum reservoir on the supply, m³, whether a check valve holds its vacuum when the
    /// manifold's falls, and the actuator's chamber, m³, which the reservoir fills each time the
    /// solenoid opens to it. `None`: the actuator draws on the manifold itself.
    pub reservoir: Option<VacuumReservoir>,
}

/// A vacuum reservoir on a [`VacuumRunner`]'s supply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VacuumReservoir {
    pub volume_m3: f64,
    pub check_valve: bool,
    pub actuator_m3: f64,
}

impl VacuumRunner {
    /// The keys of the vacuum chain, after `induction.runner_actuator`: the four it needs, then
    /// the reservoir's three, all or none.
    pub const KEYS: [&'static str; 4] = ["induction.runner_solenoid", "induction.runner_vacuum_position", "induction.runner_vacuum_start", "induction.runner_vacuum_full"];
    pub const RESERVOIR_KEYS: [&'static str; 3] = ["induction.runner_reservoir_volume", "induction.runner_check_valve", "induction.runner_actuator_volume"];

    /// The runners' position (0 rest to 1 moved) the actuator settles at with `vacuum_pa` below
    /// ambient in its chamber: its spring position up to the start of its stroke, the other end
    /// from its end, linear between (INFERENCE: a diaphragm against a linear spring).
    pub fn position_at(&self, vacuum_pa: f64) -> f64 {
        let stroke = ((vacuum_pa - self.start_pa) / (self.full_pa - self.start_pa)).clamp(0.0, 1.0);
        if self.vacuum_to_moved {
            stroke
        } else {
            1.0 - stroke
        }
    }

    /// Whether the solenoid passes vacuum with its coil `energised`.
    pub fn passes(&self, energised: bool) -> bool {
        energised != self.solenoid_normally_open
    }
}

/// What an engine's coolant sensor has to warm (`[thermal]`): the coolant on the engine's side
/// of a shut thermostat, the oil, and the engine's metal. One lumped mass, as the plant's
/// coolant model is, and as the production warm-up model it is checked against lumps block,
/// coolant and oil (research `r11-plant-physics.md` section 3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThermalDef {
    /// `thermal.coolant_volume`, m³: the coolant that circulates with the thermostat shut.
    pub coolant_m3: f64,
    /// `thermal.oil_volume`, m³.
    pub oil_m3: f64,
    /// `thermal.metal_mass`, kg: the engine's metal that warms with the coolant.
    pub metal_kg: f64,
    /// `thermal.metal_specific_heat`, J/(kg·K): the mass-weighted mean of that metal.
    pub metal_j_per_kg_k: f64,
}

impl ThermalDef {
    pub const KEYS: [&'static str; 4] = ["thermal.coolant_volume", "thermal.oil_volume", "thermal.metal_mass", "thermal.metal_specific_heat"];

    /// Volumetric heat capacity of a 50 % ethylene-glycol and water coolant, J/(m³·K): 1065
    /// kg/m³ times 3.35 kJ/(kg·K) near 60 °C (INFERENCE: handbook values, recalled and not
    /// re-read; they give 3.6 MJ/(m³·K), and the cited thesis's lump holds 16 kJ/K of coolant).
    pub const COOLANT_J_PER_M3_K: f64 = 1065.0 * 3350.0;
    /// Volumetric heat capacity of engine oil, J/(m³·K): 860 kg/m³ times 2.0 kJ/(kg·K) near
    /// 60 °C (INFERENCE: handbook values, recalled and not re-read).
    pub const OIL_J_PER_M3_K: f64 = 860.0 * 2000.0;

    /// The lump's heat capacity, J/K.
    pub fn heat_capacity_j_per_k(&self) -> f64 {
        self.coolant_m3 * Self::COOLANT_J_PER_M3_K + self.oil_m3 * Self::OIL_J_PER_M3_K + self.metal_kg * self.metal_j_per_kg_k
    }
}

/// The port fuel film (research fte1-cold-start-v4r.md section 5.3; Aquino's x-tau with a cold
/// unburned share). Each curve runs against coolant temperature in kelvin (the file writes it in
/// degC), linear between its points and held past its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct FuelFilm {
    /// v(T): the share of the fuel arriving at the port that joins the charge drawn next, as
    /// vapour; the rest wets the port wall (the film).
    pub vapour_share: Curve,
    /// tau(T): the film's time constant, s (its outflow is film mass / tau).
    pub tau: Curve,
    /// u(T): the share of the film's outflow that reaches the cylinder but does not burn.
    pub unburned: Curve,
    /// The engine speed `tau` was measured at, rpm (`plant.fuel_film_ref_rpm`). With it the film's
    /// time constant is held in engine cycles at and above that speed, tau(T) x ref_rpm / rpm, and
    /// in seconds below it, tau(T): the per-cycle source covers 1000-3000 rpm, nothing sourced
    /// stretches the film at cranking or idle speed, and FTE1's own film model keeps its time
    /// constant in seconds from 700 to 4000 rpm (cold-start-fixes.md F1). Without it, tau(T)
    /// seconds at every speed.
    pub ref_rpm: Option<f64>,
}

impl FuelFilm {
    /// (v, tau, u) at coolant `c` degC and engine speed `rpm` (tau in seconds).
    pub fn at(&self, c: f64, rpm: f64) -> (f64, f64, f64) {
        let k = c + 273.15;
        let tau = self.tau.eval(k) * self.ref_rpm.map_or(1.0, |r| r / rpm.max(r));
        (self.vapour_share.eval(k).clamp(0.0, 1.0), tau.max(1e-3), self.unburned.eval(k).clamp(0.0, 1.0))
    }
}

/// The starter as the crank sees it: a torque falling in a straight line from `stall_torque_nm`
/// at rest to nothing at `free_rpm` (the speed past which its drive overruns), while engaged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Starter {
    pub stall_torque_nm: f64,
    pub free_rpm: f64,
}

impl Starter {
    /// The torque at the crank at `rpm`, N·m.
    pub fn torque(&self, rpm: f64) -> f64 {
        (self.stall_torque_nm * (1.0 - rpm / self.free_rpm)).clamp(0.0, self.stall_torque_nm)
    }
}

/// Where a sensor sits in the intake (`[boost] maf_at`, `act_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeStation {
    /// Between the filter and the throttle (or the compressor).
    Inlet,
    /// After the intercooler: the charge air.
    ChargeAir,
}

/// The intake of an engine with no compressor (`[induction]`, SI; plan na-breathing.md): the air
/// filter and its box, the throttle and idle valve, the manifold, the cylinders' pumping and the
/// exhaust's back-pressure. The same parts a `[boost]` engine names around its compressor. Every
/// field is labelled in the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntakeDef {
    /// Air-filter coefficient (dp = c T m^2 / p) and the volume between the filter and the
    /// throttle, where the air meter sits.
    pub filter_coefficient: f64,
    pub filter_box_volume_m3: f64,
    pub manifold_volume_m3: f64,
    /// Throttle bore and the discharge coefficient of the open plate.
    pub throttle_bore_m: f64,
    pub throttle_cd: f64,
    /// Effective areas: the idle valve fully open, and what passes the closed throttle plate.
    pub idle_valve_area_m2: f64,
    pub closed_leak_area_m2: f64,
    /// Volumetric efficiency with the exhaust at manifold pressure (the reference of the
    /// pressure-ratio term), and the compression ratio that term needs (`geometry.compression`).
    pub volumetric_efficiency: f64,
    /// `[induction.volumetric_efficiency_curve]`: the efficiency against engine speed (x in rpm,
    /// y without a unit, on the same reference as `volumetric_efficiency`), where the file gives
    /// it; the scalar holds at every speed without.
    pub volumetric_efficiency_curve: Option<crate::induction::VeCurve>,
    /// What the curve is a share of (`induction.volumetric_efficiency_reference`): the plant's
    /// own reference, or a cylinder of standard air at wide open (a module's wide-open load),
    /// which the plant converts on its intake when it builds it.
    pub volumetric_efficiency_reference: VeReference,
    pub compression: f64,
    /// Exhaust pressure above ambient at `exhaust_reference_flow_kg_s` (quadratic in flow).
    pub exhaust_backpressure_pa: f64,
    pub exhaust_reference_flow_kg_s: f64,
    /// `[induction.throttle_area]`: the plate's effective area against its travel (x 0 to 1, the
    /// span `tp_closed` to `tp_wot`; y an area, without the closed-plate leak), where the file
    /// gives it. It replaces the legacy opening law; its last point is the wide-open area.
    pub throttle_area: Option<crate::induction::ThrottleArea>,
    /// `induction.unmetered_air_area`: an effective area from ambient into the manifold that
    /// bypasses the air meter, where the file gives one.
    pub unmetered_air_area_m2: Option<f64>,
    /// `[induction.volumetric_efficiency_curve_moved]`: the efficiency with the switched runners
    /// moved, where the file gives it (beside the curve, which is then the runners' rest
    /// position's); the plant blends the two by the runners' position.
    pub volumetric_efficiency_curve_moved: Option<crate::induction::VeCurve>,
}

/// The reference of an engine file's volumetric efficiency curve ([`IntakeDef`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VeReference {
    /// The plant's own: a cylinder of the manifold's air, before the pressure-ratio term.
    Manifold,
    /// A share of a cylinder of standard air (101.325 kPa, 288.15 K, 1.225 kg/m3) at wide open,
    /// as a module's wide-open load is written.
    StandardAir,
}

impl IntakeDef {
    /// The `[induction]` keys that describe the intake, besides `manifold_volume` (which every
    /// engine file gives): all of them or none.
    pub const KEYS: [&'static str; 9] = [
        "induction.throttle_bore",
        "induction.throttle_cd",
        "induction.idle_valve_area",
        "induction.closed_leak_area",
        "induction.filter_coefficient",
        "induction.filter_box_volume",
        "induction.volumetric_efficiency",
        "induction.exhaust_backpressure",
        "induction.exhaust_reference_flow",
    ];

    /// The intake `doc` (an engine file) gives: `None` with none of [`IntakeDef::KEYS`]; refused
    /// with some of them missing, or beside a `[boost]`.
    pub fn from_doc(doc: &Doc) -> Result<Option<IntakeDef>, Refusal> {
        if doc.schema != Schema::Engine {
            return Err(wrong_schema(doc, Schema::Engine));
        }
        let mut n = Need::new(doc);
        let d = IntakeDef::read(&mut n, doc.field("boost.kind").is_some());
        n.done(d)
    }

    /// The path of the efficiency curve, and of the second one for the runners moved.
    pub const VE_CURVE: &'static str = "induction.volumetric_efficiency_curve";
    pub const VE_CURVE_MOVED: &'static str = "induction.volumetric_efficiency_curve_moved";
    /// The path of the unmetered air's area.
    pub const UNMETERED: &'static str = "induction.unmetered_air_area";
    pub const VE_REFERENCE: &'static str = "induction.volumetric_efficiency_reference";

    /// `induction.volumetric_efficiency_reference`: `manifold` (the default) or `standard-air`;
    /// only beside a curve.
    fn ve_reference(n: &mut Need) -> VeReference {
        match n.opt_string(IntakeDef::VE_REFERENCE).as_deref() {
            None | Some("manifold") => VeReference::Manifold,
            Some("standard-air") => {
                if n.doc.curve_def(IntakeDef::VE_CURVE).is_none_or(|c| c.label == Label::Unknown) {
                    n.pr.add(IntakeDef::VE_REFERENCE, "names the reference of the efficiency curve, so it needs one");
                }
                VeReference::StandardAir
            }
            Some(other) => {
                n.pr.add(IntakeDef::VE_REFERENCE, format!("'{other}' is not manifold or standard-air"));
                VeReference::Manifold
            }
        }
    }

    /// `[induction.volumetric_efficiency_curve]`: refused unless it is x in rpm and y without a
    /// unit, each efficiency above 0 and at most 1.5, x ascending, at most
    /// [`crate::induction::VeCurve::MAX`] points. An UNKNOWN curve is none.
    fn ve_curve(n: &mut Need, path: &str) -> Option<crate::induction::VeCurve> {
        let c = n.doc.curve_def(path)?;
        if c.label == Label::Unknown {
            return None;
        }
        if c.x_unit.as_deref() != Some("rpm") || c.y_unit.as_deref() != Some("1") {
            n.pr.add(path, "x_unit is rpm and y_unit is 1");
            return None;
        }
        if c.y.iter().any(|v| !(*v > 0.0 && *v <= 1.5)) {
            n.pr.add(path, "each efficiency is above 0 and at most 1.5");
            return None;
        }
        let points: Vec<(f64, f64)> = c.x.iter().copied().zip(c.y.iter().copied()).collect();
        let curve = crate::induction::VeCurve::new(&points);
        if curve.is_none() {
            n.pr.add(path, format!("needs 2 to {} points, rpm ascending", crate::induction::VeCurve::MAX));
        }
        curve
    }

    /// The path of the throttle's area curve.
    pub const THROTTLE_AREA: &'static str = "induction.throttle_area";

    /// `[induction.throttle_area]`: refused unless x is a share (unit 1) and y an area, with the
    /// points a [`crate::induction::ThrottleArea`] takes (its error is the reason). An UNKNOWN
    /// curve is none.
    fn throttle_area(n: &mut Need) -> Option<crate::induction::ThrottleArea> {
        let c = n.doc.curve_def(IntakeDef::THROTTLE_AREA)?;
        if c.label == Label::Unknown {
            return None;
        }
        let path = IntakeDef::THROTTLE_AREA;
        let x = c.x_unit.as_deref().and_then(unit_si).filter(|u| u.0 == "1");
        let y = c.y_unit.as_deref().and_then(unit_si).filter(|u| u.0 == "m2");
        let (Some((_, xf, xo)), Some((_, yf, yo))) = (x, y) else {
            n.pr.add(path, "x_unit is 1 (the throttle's travel) and y_unit an area (m2)");
            return None;
        };
        if c.x.len() != c.y.len() {
            n.pr.add(path, "x and y have the same number of points");
            return None;
        }
        let points: Vec<(f64, f64)> = c.x.iter().zip(&c.y).map(|(x, y)| (x * xf + xo, y * yf + yo)).collect();
        crate::induction::ThrottleArea::new(&points).map_err(|e| n.pr.add(path, e.to_string())).ok()
    }

    /// As [`IntakeDef::from_doc`], inside another reader: every key or none; a `[boost]` engine
    /// names its intake there.
    fn read(n: &mut Need, boost: bool) -> Option<IntakeDef> {
        let doc = n.doc;
        let given = |p: &str| doc.field(p).is_some_and(|f| f.v.is_some());
        let area_curve = doc.curve_def(IntakeDef::THROTTLE_AREA).is_some();
        let moved_curve = doc.curve_def(IntakeDef::VE_CURVE_MOVED).is_some();
        let unmetered = doc.field(IntakeDef::UNMETERED).is_some();
        if boost && area_curve {
            n.pr.add(IntakeDef::THROTTLE_AREA, "the charged engines' intakes take no throttle-area curve yet");
        }
        if boost && moved_curve {
            n.pr.add(IntakeDef::VE_CURVE_MOVED, "the charged engines' intakes take no efficiency curve yet");
        }
        if boost && unmetered {
            n.pr.add(IntakeDef::UNMETERED, "the charged engines' intakes take no unmetered air yet");
        }
        if !IntakeDef::KEYS.iter().any(|p| given(p)) {
            if !boost {
                if area_curve {
                    n.pr.add(IntakeDef::THROTTLE_AREA, "a throttle-area curve needs the [induction] intake keys");
                }
                if moved_curve {
                    n.pr.add(IntakeDef::VE_CURVE_MOVED, "a second efficiency curve needs the [induction] intake keys");
                }
                if unmetered {
                    n.pr.add(IntakeDef::UNMETERED, "unmetered air needs the [induction] intake keys");
                }
            }
            return None;
        }
        if boost {
            for p in IntakeDef::KEYS.iter().filter(|p| given(p)) {
                n.pr.add(*p, "an engine with [boost] gives its intake there");
            }
            if doc.curve_def(IntakeDef::VE_CURVE).is_some() {
                n.pr.add(IntakeDef::VE_CURVE, "the charged engines' intakes take no efficiency curve yet");
            }
            return None;
        }
        // The runners' second curve stands beside the first, on an engine with switched runners.
        let ve_moved = IntakeDef::ve_curve(n, IntakeDef::VE_CURVE_MOVED);
        if ve_moved.is_some() {
            if doc.curve_def(IntakeDef::VE_CURVE).is_none_or(|c| c.label == Label::Unknown) {
                n.pr.add(IntakeDef::VE_CURVE_MOVED, "the runners' moved curve stands beside [induction.volumetric_efficiency_curve], the rest position's");
            }
            if doc.field("induction.runner_kind").is_none() {
                n.pr.add(IntakeDef::VE_CURVE_MOVED, "the runners' moved curve needs switched runners (induction.runner_kind)");
            }
        }
        let unmetered_air_area_m2 = n.opt_num(IntakeDef::UNMETERED, "m2");
        if unmetered_air_area_m2.is_some_and(|a| a <= 0.0) {
            n.pr.add(IntakeDef::UNMETERED, "must be positive (leave it out for none)");
        }
        let d = IntakeDef {
            filter_coefficient: n.positive("induction.filter_coefficient", "1"),
            filter_box_volume_m3: n.positive("induction.filter_box_volume", "m3"),
            manifold_volume_m3: n.positive("induction.manifold_volume", "m3"),
            throttle_bore_m: n.positive("induction.throttle_bore", "m"),
            throttle_cd: n.positive("induction.throttle_cd", "1"),
            idle_valve_area_m2: n.positive("induction.idle_valve_area", "m2"),
            closed_leak_area_m2: n.num("induction.closed_leak_area", "m2"),
            volumetric_efficiency: n.positive("induction.volumetric_efficiency", "1"),
            volumetric_efficiency_curve: IntakeDef::ve_curve(n, IntakeDef::VE_CURVE),
            volumetric_efficiency_reference: IntakeDef::ve_reference(n),
            compression: n.positive("geometry.compression", "1"),
            exhaust_backpressure_pa: n.num("induction.exhaust_backpressure", "Pa"),
            exhaust_reference_flow_kg_s: n.positive("induction.exhaust_reference_flow", "kg/s"),
            throttle_area: IntakeDef::throttle_area(n),
            unmetered_air_area_m2,
            volumetric_efficiency_curve_moved: ve_moved,
        };
        if d.throttle_cd > 1.0 {
            n.pr.add("induction.throttle_cd", "a discharge coefficient is at most 1");
        }
        if d.closed_leak_area_m2 < 0.0 {
            n.pr.add("induction.closed_leak_area", "must not be negative");
        }
        if d.exhaust_backpressure_pa < 0.0 {
            n.pr.add("induction.exhaust_backpressure", "must not be negative");
        }
        Some(d)
    }
}

/// What an EGR system's feedback sensor reads (`egr.feedback`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EgrFeedback {
    /// A delta-pressure sensor (DPFE) across the metering orifice: the exhaust less the tube.
    Dpfe,
    /// A gauge pressure sensor (PFE) on the tube between the orifice and the valve: the tube
    /// less ambient.
    Pfe,
}

impl EgrFeedback {
    pub const NAMES: [&'static str; 2] = ["dpfe", "pfe"];

    pub fn parse(s: &str) -> Option<EgrFeedback> {
        match s {
            "dpfe" => Some(EgrFeedback::Dpfe),
            "pfe" => Some(EgrFeedback::Pfe),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            EgrFeedback::Dpfe => "dpfe",
            EgrFeedback::Pfe => "pfe",
        }
    }
}

/// An engine's exhaust gas recirculation (`[egr]`, SI; plan bob-plant-models.md piece 2): exhaust
/// at its back-pressure, a metering orifice, the tube, the vacuum-worked valve, the manifold
/// ([`crate::induction::EgrPath`]), and the pressure sensor the module's feedback reads. Every
/// field is labelled in the file. It needs the engine's `[induction]` (the manifold it feeds).
#[derive(Clone, Debug, PartialEq)]
pub struct EgrDef {
    /// `egr.feedback`: what the sensor reads.
    pub feedback: EgrFeedback,
    /// `egr.orifice_area`: the metering orifice's effective area (C_d·A), m², at the gas
    /// temperature below.
    pub orifice_area_m2: f64,
    /// `egr.response`: the time constant, s, of the valve's vacuum behind the regulator's duty.
    pub response_s: f64,
    /// `egr.gas_temp`: the recirculated gas's temperature at the orifice and the valve, K.
    pub gas_temp_k: f64,
    /// `[egr.valve_area]`: the regulator's duty (0-1) to the valve's effective area, m².
    pub valve_area: Curve,
    /// `[egr.sensor]`: the pressure the sensor reads, Pa, to its output, V.
    pub sensor: Curve,
    /// `[egr.back_pressure]`: the exhaust's pressure above ambient where the tube leaves it, Pa,
    /// against the cylinders' fresh air, kg/s.
    pub back_pressure: crate::induction::VeCurve,
}

impl EgrDef {
    /// The `[egr]` fields and curves: all of them or none.
    pub const KEYS: [&'static str; 4] = ["egr.feedback", "egr.orifice_area", "egr.response", "egr.gas_temp"];
    pub const CURVES: [&'static str; 3] = ["egr.valve_area", "egr.sensor", "egr.back_pressure"];

    /// The recirculation path the plant breathes through.
    pub fn path(&self) -> crate::induction::EgrPath {
        crate::induction::EgrPath { orifice_area: self.orifice_area_m2, t_gas: self.gas_temp_k, back_pressure: self.back_pressure }
    }

    /// The EGR `doc` (an engine file) gives: `None` with no `[egr]` key or curve; refused with some
    /// missing, beside a `[boost]` or without an `[induction]`.
    pub fn from_doc(doc: &Doc) -> Result<Option<EgrDef>, Refusal> {
        if doc.schema != Schema::Engine {
            return Err(wrong_schema(doc, Schema::Engine));
        }
        let mut n = Need::new(doc);
        let boost = doc.field("boost.kind").is_some();
        let intake = IntakeDef::KEYS.iter().any(|p| doc.field(p).is_some_and(|f| f.v.is_some()));
        let d = EgrDef::read(&mut n, boost, intake);
        n.done(d)
    }

    /// As [`EgrDef::from_doc`], inside the plant's reader.
    fn read(n: &mut Need, boost: bool, intake: bool) -> Option<EgrDef> {
        let doc = n.doc;
        let keys = EgrDef::KEYS.iter().filter(|p| doc.field(p).is_some()).count();
        let curves = EgrDef::CURVES.iter().filter(|p| doc.curve_def(p).is_some()).count();
        if keys + curves == 0 {
            return None;
        }
        if boost || !intake {
            let why = if boost { "the recirculation feeds an [induction] manifold; a [boost] engine takes none yet" } else { "the recirculation feeds the manifold of the engine's [induction], which this file does not give" };
            for p in EgrDef::KEYS.iter().filter(|p| doc.field(p).is_some()).chain(EgrDef::CURVES.iter().filter(|p| doc.curve_def(p).is_some())) {
                n.pr.add(*p, why);
            }
            return None;
        }
        for p in EgrDef::CURVES.iter().filter(|p| doc.curve_def(p).is_none()) {
            n.pr.add(*p, "an [egr] needs its three curves (valve_area, sensor, back_pressure) and its four keys, or none");
        }
        let feedback = match n.string("egr.feedback").as_str() {
            "" => None,
            s => {
                let f = EgrFeedback::parse(s);
                if f.is_none() {
                    n.pr.add("egr.feedback", format!("'{s}' is not one of {}", EgrFeedback::NAMES.join(", ")));
                }
                f
            }
        };
        let orifice_area_m2 = n.positive("egr.orifice_area", "m2");
        let response_s = n.positive("egr.response", "s");
        let gas_temp_k = n.positive("egr.gas_temp", "K");
        let valve_area = doc.curve_def("egr.valve_area").and_then(|_| n.file_curve("egr.valve_area", "1", "m2"));
        if let Some(c) = &valve_area {
            if c.x.len() < 2 || c.x.iter().any(|d| !(0.0..=1.0).contains(d)) || !c.x.windows(2).all(|w| w[1] > w[0]) || c.y.iter().any(|a| *a < 0.0) || !c.y.windows(2).all(|w| w[1] >= w[0]) {
                n.pr.add("egr.valve_area", "needs 2 or more points, duty within 0-1 ascending, the area not negative and not falling");
            }
        }
        let sensor = doc.curve_def("egr.sensor").and_then(|_| n.file_curve("egr.sensor", "Pa", "V"));
        if let Some(c) = &sensor {
            if c.x.len() < 2 || !c.x.windows(2).all(|w| w[1] > w[0]) || c.y.iter().any(|v| !(0.0..=5.0).contains(v)) {
                n.pr.add("egr.sensor", "needs 2 or more points, the pressure ascending, each output within 0-5 V");
            }
        }
        let back_pressure = doc.curve_def("egr.back_pressure").and_then(|_| n.file_curve("egr.back_pressure", "kg/s", "Pa")).and_then(|c| {
            let points: Vec<(f64, f64)> = c.x.iter().copied().zip(c.y.iter().copied()).collect();
            let curve = crate::induction::VeCurve::new(&points).filter(|_| c.x[0] >= 0.0 && c.y.iter().all(|p| *p >= 0.0));
            if curve.is_none() {
                n.pr.add("egr.back_pressure", format!("needs 2 to {} points, the flow ascending from 0 or above, the pressure not negative", crate::induction::VeCurve::MAX));
            }
            curve
        });
        Some(EgrDef { feedback: feedback?, orifice_area_m2, response_s, gas_temp_k, valve_area: valve_area?, sensor: sensor?, back_pressure: back_pressure? })
    }

    /// The valve's effective area at the regulator's `duty`, m² (held past the curve's ends).
    pub fn valve_area_at(&self, duty: f64) -> f64 {
        self.valve_area.eval(duty.clamp(0.0, 1.0)).max(0.0)
    }

    /// The sensor's output, V, for the recirculation's `flow` (exhaust and tube pressures) and
    /// ambient `p_amb`: the orifice's drop for a DPFE, the tube's gauge pressure for a PFE.
    pub fn sensor_volts(&self, flow: &crate::induction::EgrFlow, p_amb: f64) -> f64 {
        let pa = match self.feedback {
            EgrFeedback::Dpfe => flow.p_exhaust - flow.p_tube,
            EgrFeedback::Pfe => flow.p_tube - p_amb,
        };
        self.sensor.eval(pa)
    }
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
        let intake = IntakeDef::read(&mut n, boost.is_some());
        let egr = EgrDef::read(&mut n, boost.is_some(), intake.is_some());
        if let Some(d) = &turbo {
            if d.wastegate_full_pa <= d.wastegate_crack_pa {
                n.pr.add("boost.wastegate_full", "must be above boost.wastegate_crack");
            }
            if d.dump_open_pa <= d.dump_shut_pa {
                n.pr.add("boost.dump_open", "must be above boost.dump_shut");
            }
        }
        // The port fuel film: three curves against coolant, all or none.
        let film_paths = ["plant.fuel_vapour_share", "plant.fuel_film_tau", "plant.fuel_film_unburned"];
        let given = film_paths.iter().filter(|p| doc.curve_def(p).is_some()).count();
        let fuel_film = match given {
            0 => None,
            3 => {
                let v = n.file_curve(film_paths[0], "K", "1");
                let tau = n.file_curve(film_paths[1], "K", "s");
                let u = n.file_curve(film_paths[2], "K", "1");
                for (path, c, lo, lo_open) in [(film_paths[0], &v, 0.0, true), (film_paths[1], &tau, 0.0, true), (film_paths[2], &u, 0.0, false)] {
                    let Some(c) = c else { continue };
                    if c.y.iter().any(|&y| if lo_open { y <= lo } else { y < lo }) {
                        n.pr.add(path, if lo_open { "must be positive" } else { "must not be negative" });
                    }
                }
                for (path, c) in [(film_paths[0], &v), (film_paths[2], &u)] {
                    if c.as_ref().is_some_and(|c| c.y.iter().any(|&y| y > 1.0)) {
                        n.pr.add(path, "a share is at most 1");
                    }
                }
                match (v, tau, u) {
                    (Some(vapour_share), Some(tau), Some(unburned)) => {
                        let ref_rpm = doc.field("plant.fuel_film_ref_rpm").is_some().then(|| n.verbatim("plant.fuel_film_ref_rpm", Some("rpm")));
                        if ref_rpm.is_some_and(|r| r <= 0.0) {
                            n.pr.add("plant.fuel_film_ref_rpm", "must be positive");
                        }
                        Some(FuelFilm { vapour_share, tau, unburned, ref_rpm })
                    }
                    _ => None,
                }
            }
            _ => {
                for p in film_paths.iter().filter(|p| doc.curve_def(p).is_none()) {
                    n.pr.add(*p, "the fuel film needs all three curves (fuel_vapour_share, fuel_film_tau, fuel_film_unburned) or none");
                }
                None
            }
        };
        // The starter: both values or neither.
        let starter = match (doc.field("plant.starter_stall_torque").is_some(), doc.field("plant.starter_free_rpm").is_some()) {
            (false, false) => None,
            _ => {
                let stall_torque_nm = n.positive("plant.starter_stall_torque", "N*m");
                let free_rpm = n.verbatim("plant.starter_free_rpm", Some("rpm"));
                if free_rpm <= 0.0 {
                    n.pr.add("plant.starter_free_rpm", "must be positive");
                }
                Some(Starter { stall_torque_nm, free_rpm })
            }
        };
        let cid_rise_deg = doc.field("plant.cid_rise").is_some().then(|| n.verbatim("plant.cid_rise", Some("deg")));
        let inertia_kgm2 = n.opt_positive("friction.inertia", "kg*m2");
        // Chen-Flynn friction with the two geometry values it needs: all six or none (a file
        // may leave `a` UNKNOWN, fitted per engine).
        let given = |p: &&str| doc.field(p).is_some_and(|f| f.v.is_some());
        let friction = {
            let cf = ["friction.a", "friction.b", "friction.c", "friction.d", "geometry.stroke", "geometry.compression"];
            if cf.iter().all(given) {
                let chen_flynn = ChenFlynn { a: n.num(cf[0], "Pa"), b: n.num(cf[1], "1"), c: n.num(cf[2], "Pa*s/m"), d: n.num(cf[3], "Pa*s2/m2") };
                Some(PlantFriction { chen_flynn, stroke_m: n.positive(cf[4], "m"), compression: n.positive(cf[5], "1") })
            } else {
                None
            }
        };
        // The oil: its four keys all or none, and the start factor's curve and two times all or
        // none.
        let oil = {
            let keys = ["oil.walther_w1", "oil.walther_w2", "oil.viscosity_exponent", "oil.reference_temp"];
            let start_keys = ["oil.start_decay", "oil.start_soak"];
            const START_RATIO: &str = "oil.start_ratio";
            let any = |ks: &[&str]| ks.iter().any(|p| doc.field(p).is_some());
            let has_ratio = doc.curve_def(START_RATIO).is_some();
            if any(&keys) || any(&start_keys) || has_ratio {
                let walther = (n.num(keys[0], "1"), n.num(keys[1], "1"));
                let exponent = n.positive(keys[2], "1");
                let reference_c = n.verbatim(keys[3], Some("degC"));
                let start = if any(&start_keys) || has_ratio {
                    let ratio = match doc.curve_def(START_RATIO) {
                        Some(c) if c.x_unit.as_deref() == Some("degC") && c.y_unit.as_deref() == Some("1") => {
                            let pts: Vec<(f64, f64)> = c.x.iter().copied().zip(c.y.iter().copied()).collect();
                            let ascending = pts.windows(2).all(|w| w[1].0 > w[0].0);
                            if pts.len() < 2 || pts.len() != c.y.len() || c.x.len() != c.y.len() || !ascending || pts.iter().any(|p| p.1.partial_cmp(&1.0).is_none_or(|o| o.is_lt())) {
                                n.pr.add(START_RATIO, "needs 2 or more points, degC ascending, each ratio at least 1");
                            }
                            pts
                        }
                        Some(_) => {
                            n.pr.add(START_RATIO, "x_unit is degC and y_unit is 1");
                            Vec::new()
                        }
                        None => {
                            n.pr.add(START_RATIO, "the start factor needs its curve [oil.start_ratio]");
                            Vec::new()
                        }
                    };
                    Some(StartFriction { ratio, decay_s: n.positive(start_keys[0], "s"), soak_s: n.positive(start_keys[1], "s") })
                } else {
                    None
                };
                let oil = OilFriction { walther, exponent, reference_c, start };
                if walther.0.is_finite() && walther.1.is_finite() && reference_c.is_finite() && oil.viscosity_cst(reference_c).partial_cmp(&0.0).is_none_or(|o| o.is_le()) {
                    n.pr.add(keys[0], "the Walther constants give no positive viscosity at oil.reference_temp");
                }
                Some(oil)
            } else {
                None
            }
        };
        // Switched runners: the kind and the travel together; the switch's two levels both or
        // neither.
        let vacuum_keys = || std::iter::once("induction.runner_actuator").chain(VacuumRunner::KEYS).chain(VacuumRunner::RESERVOIR_KEYS);
        let runner = if doc.field("induction.runner_kind").is_some() {
            let kind = n.string("induction.runner_kind");
            let travel_s = n.positive("induction.runner_travel", "s");
            let levels = ["induction.runner_feedback_rest", "induction.runner_feedback_moved"];
            let feedback_v = match levels.iter().filter(|p| given(p)).count() {
                0 => None,
                _ => Some((n.num(levels[0], "V"), n.num(levels[1], "V"))),
            };
            let vacuum = match n.opt_string("induction.runner_actuator").as_deref() {
                None => {
                    for p in vacuum_keys().skip(1).filter(|p| doc.field(p).is_some()) {
                        n.pr.add(p, "a key of the vacuum chain, which needs induction.runner_actuator = \"vacuum\"");
                    }
                    None
                }
                Some("vacuum") => {
                    let pick = |n: &mut Need, path: &str, a: &str, b: &str| match n.opt_string(path).as_deref() {
                        Some(v) if v == a => true,
                        Some(v) if v == b => false,
                        _ => {
                            n.pr.add(path, format!("is \"{a}\" or \"{b}\""));
                            false
                        }
                    };
                    let solenoid_normally_open = pick(&mut n, VacuumRunner::KEYS[0], "normally-open", "normally-closed");
                    let vacuum_to_moved = pick(&mut n, VacuumRunner::KEYS[1], "moved", "rest");
                    let start_pa = n.num(VacuumRunner::KEYS[2], "Pa");
                    let full_pa = n.positive(VacuumRunner::KEYS[3], "Pa");
                    if start_pa < 0.0 || start_pa >= full_pa {
                        n.pr.add(VacuumRunner::KEYS[2], "the stroke starts at a vacuum of 0 or more, below where it ends (runner_vacuum_full)");
                    }
                    let reservoir = if VacuumRunner::RESERVOIR_KEYS.iter().any(|p| doc.field(p).is_some()) {
                        let volume_m3 = n.positive(VacuumRunner::RESERVOIR_KEYS[0], "m3");
                        let check_valve = n.opt_bool(VacuumRunner::RESERVOIR_KEYS[1]).unwrap_or_else(|| {
                            n.pr.add(VacuumRunner::RESERVOIR_KEYS[1], "the reservoir needs it: true or false");
                            false
                        });
                        let actuator_m3 = n.positive(VacuumRunner::RESERVOIR_KEYS[2], "m3");
                        Some(VacuumReservoir { volume_m3, check_valve, actuator_m3 })
                    } else {
                        None
                    };
                    Some(VacuumRunner { solenoid_normally_open, vacuum_to_moved, start_pa, full_pa, reservoir })
                }
                Some(other) => {
                    n.pr.add("induction.runner_actuator", format!("'{other}' is not an actuator the plant models (vacuum)"));
                    None
                }
            };
            Some(RunnerDef { kind, travel_s, feedback_v, vacuum })
        } else {
            for p in vacuum_keys().filter(|p| doc.field(p).is_some()) {
                n.pr.add(p, "a key of the runners, which needs induction.runner_kind");
            }
            None
        };
        // The thermal lump: all four keys or none.
        let thermal = ThermalDef::KEYS.iter().any(given).then(|| ThermalDef {
            coolant_m3: n.positive(ThermalDef::KEYS[0], "m3"),
            oil_m3: n.positive(ThermalDef::KEYS[1], "m3"),
            metal_kg: n.positive(ThermalDef::KEYS[2], "kg"),
            metal_j_per_kg_k: n.positive(ThermalDef::KEYS[3], "J/kg/K"),
        });
        let rated_rpm = doc.field("ratings.peak_power").and_then(|f| f.rpm).filter(|r| *r > 0.0);
        let crank_gap_btdc = doc.field("plant.crank_gap_btdc").is_some().then(|| n.verbatim("plant.crank_gap_btdc", Some("deg")));
        if crank_gap_btdc.is_some_and(|d| !(0.0..360.0).contains(&d)) {
            n.pr.add("plant.crank_gap_btdc", "must be 0 to 360 degrees");
        }
        if cid_rise_deg.is_some_and(|d| !(0.0..720.0).contains(&d)) {
            n.pr.add("plant.cid_rise", "must be 0 to 720 degrees");
        }
        // The residual gas the cycle model burns with, idle and wide open: the file's
        // `model.residual_idle` and `residual_wot`, else tests/cycle_calibrated.rs's 15 % and 5 %
        // (INFERENCE, the prototype's values).
        let residual = |p: &str, or: f64| doc.field(p).and_then(|f| f.si()).unwrap_or(or);
        // The cold burn: its four keys all or none.
        let cold_burn = if ColdBurn::KEYS.iter().any(|p| doc.field(p).is_some()) {
            let b = ColdBurn {
                coolant_per_k: n.verbatim(ColdBurn::KEYS[0], Some("1/K")),
                coolant_ref_c: n.verbatim(ColdBurn::KEYS[1], Some("degC")),
                charge_exponent: n.num(ColdBurn::KEYS[2], "1"),
                charge_ref_c: n.verbatim(ColdBurn::KEYS[3], Some("degC")),
            };
            if b.coolant_per_k < 0.0 || b.charge_exponent < 0.0 {
                n.pr.add(ColdBurn::KEYS[0], "the cold burn's coefficient and exponent must not be negative");
            }
            Some(b)
        } else {
            None
        };
        // The exhaust's afterfire: its four keys all or none.
        let exhaust = if ExhaustDef::KEYS.iter().any(|p| doc.field(p).is_some()) {
            let e = ExhaustDef {
                ignition_k: n.positive(ExhaustDef::KEYS[0], "K"),
                lean: n.positive(ExhaustDef::KEYS[1], "1"),
                rich: n.positive(ExhaustDef::KEYS[2], "1"),
                fuel_molar_kg: n.positive(ExhaustDef::KEYS[3], "kg/mol"),
                limiting_o2: n.positive(ExhaustDef::KEYS[4], "1"),
            };
            if e.lean >= e.rich || e.rich > 1.0 {
                n.pr.add(ExhaustDef::KEYS[1], "the lean limit is below the rich limit, both under 100 %");
            }
            Some(e)
        } else {
            None
        };
        let torque_model = match EngineDef::from_doc(doc) {
            // Recirculated exhaust slows the burn too ([`crate::cycle::dilution_burn`]), so an
            // engine with `[egr]` needs the burn axis even without a cold burn.
            Ok(d) => Ok(crate::cycle::TorqueMap::of(&crate::cycle::CycleEngine::from_def(&d), (residual("model.residual_idle", 0.15), residual("model.residual_wot", 0.05)), cold_burn.is_some() || egr.is_some())),
            Err(r) => Err(format!("the closed-cycle model cannot read this file ({}): the plant takes its stand-in MBT line and torque per gram", r.problems.iter().map(|p| p.field.as_str()).collect::<Vec<_>>().join(", "))),
        };
        n.done(PlantDef {
            torque_model,
            fuel_film,
            starter,
            cid_rise_deg,
            inertia_kgm2,
            friction,
            oil,
            cold_burn,
            exhaust,
            thermal,
            runner,
            rated_rpm,
            crank_gap_btdc,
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
            intake,
            egr,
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
    /// A manual gearbox's forward ratios (`driveline.gears`); empty for an automatic.
    pub gears: Vec<f64>,
    /// The automatic's transmission file id (`driveline.transmission`), in place of `gears`.
    pub transmission: Option<String>,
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
    /// The tyres' sliding friction on the road (`wheels.slide_friction`) and the share of the
    /// car's weight on the driven axle (`body.driven_axle_share`): how hard locked driven wheels
    /// (an automatic put in P at speed) slow the car. `None` where the file gives none.
    pub slide_friction: Option<f64>,
    pub driven_axle_share: Option<f64>,
    /// The fuel vapour purge (`[evap]`); `None` where the file gives none.
    pub evap: Option<EvapDef>,
    /// The air conditioning (`[ac]`); `None` where the file gives none (a car with no A/C).
    pub ac: Option<AcDef>,
    /// `steering.pump_torque`: what the power-steering pump takes from the crank while the
    /// driver steers against a load, N·m; `None` where the file gives none.
    pub steering_pump_torque_nm: Option<f64>,
    pub doc: Doc,
}

/// A vehicle's air conditioning (`[ac]`), as the engine plant needs it: the compressor's load on
/// the crank and the refrigerant's high-side pressure, which a pressure switch reads. The
/// condenser is taken at the refrigerant's saturation: with the compressor running it settles
/// `condensing_rise_still_k` above ambient in still air and `condensing_rise_air_k` with air
/// through it (a fan, or the car moving), behind `response_s`; stopped, it settles at ambient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AcDef {
    /// `ac.compressor_torque`: the compressor's load on the crank with its clutch engaged, N·m.
    pub compressor_torque_nm: f64,
    /// `ac.condensing_rise_still`, `ac.condensing_rise_air`, K above ambient.
    pub condensing_rise_still_k: f64,
    pub condensing_rise_air_k: f64,
    /// `ac.air_speed`: the road speed from which the car's own motion cools the condenser, m/s.
    pub air_speed_ms: f64,
    /// `ac.response`: the high side's time constant, s.
    pub response_s: f64,
    /// `ac.switch_close`, `ac.switch_open`: the high-pressure switch closes at or above the
    /// first and opens at or below the second, Pa absolute.
    pub switch_close_pa: f64,
    pub switch_open_pa: f64,
}

impl AcDef {
    /// R-134a's saturation pressure at `t_c` degrees Celsius, Pa absolute: an Antoine fit, ln p
    /// (kPa) = 14.41 - 2094 / (T - 33.06) with T in kelvin (INFERENCE: fitted here to the
    /// handbook's saturation table as recalled, 572 kPa at 20 degC, 1017 at 40 and 1682 at 60,
    /// which it gives within 1 %; not re-read).
    pub fn saturation_pa(t_c: f64) -> f64 {
        (14.41 - 2094.0 / (t_c + 273.15 - 33.06)).exp() * 1e3
    }

    /// The high side's pressure once settled, Pa: saturation at ambient with the compressor
    /// stopped, at ambient plus the condensing rise with it running.
    pub fn settled_pa(&self, ambient_c: f64, compressing: bool, air: bool) -> f64 {
        let rise = match (compressing, air) {
            (false, _) => 0.0,
            (true, false) => self.condensing_rise_still_k,
            (true, true) => self.condensing_rise_air_k,
        };
        AcDef::saturation_pa(ambient_c + rise)
    }
}

/// A vehicle's canister purge (`[evap]`): what the valve passes and what its flow sensor reads.
#[derive(Clone, Debug, PartialEq)]
pub struct EvapDef {
    /// The valve's flow fully open at full manifold vacuum, kg/s.
    pub max_flow: f64,
    /// The valve's response: its flow follows the duty over this time, s.
    pub response_s: f64,
    /// The flow sensor's output against the flow (kg/s to V); `None` for a car with none.
    pub flow_sensor: Option<Curve>,
}

impl VehicleDef {
    pub const REQUIRED: [&'static str; 7] =
        ["driveline.gears", "driveline.final_drive", "driveline.efficiency", "wheels.radius", "body.mass", "body.cda", "body.crr"];
    pub const OPTIONAL: [&'static str; 14] = [
        "wheels.vss_pulses_per_mile",
        "driveline.transmission",
        "wheels.slide_friction",
        "body.driven_axle_share",
        "evap.max_flow",
        "evap.response",
        "ac.compressor_torque",
        "ac.condensing_rise_still",
        "ac.condensing_rise_air",
        "ac.air_speed",
        "ac.response",
        "ac.switch_close",
        "ac.switch_open",
        "steering.pump_torque",
    ];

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
        let transmission = match doc.field("driveline.transmission").and_then(|f| f.v.as_ref()) {
            None => None,
            Some(Value::Str(id)) if is_file_id(id) => Some(id.clone()),
            Some(_) => {
                n.pr.add("driveline.transmission", "a transmission file id (letters, digits, '-', '_', '.')");
                None
            }
        };
        let gears = match doc.field("driveline.gears").and_then(|f| f.v.as_ref()) {
            Some(_) if transmission.is_some() => {
                n.pr.add("driveline.gears", "a vehicle names its gears or a transmission file, not both");
                Vec::new()
            }
            Some(v) => match v.as_f64_vec() {
                Some(g) if !g.is_empty() && g.iter().all(|x| *x > 0.0) => g,
                _ => {
                    n.pr.add("driveline.gears", "a non-empty array of positive ratios");
                    Vec::new()
                }
            },
            None if transmission.is_some() || doc.field("driveline.transmission").is_some_and(|f| f.v.is_some()) => Vec::new(),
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
            transmission,
            final_drive,
            driveline_efficiency,
            wheel_radius_m: n.positive("wheels.radius", "m"),
            mass_kg: n.positive("body.mass", "kg"),
            cda_m2: n.positive("body.cda", "m2"),
            crr: n.num("body.crr", "1"),
            vss_pulses_per_mile: n.opt_positive("wheels.vss_pulses_per_mile", "1"),
            evap: if doc.fields.iter().any(|f| f.path.starts_with("evap.")) || doc.curve_def("evap.flow_sensor").is_some() {
                let max_flow = n.positive("evap.max_flow", "kg/s");
                let response_s = n.positive("evap.response", "s");
                let flow_sensor = doc.curve_def("evap.flow_sensor").map(|_| n.file_curve("evap.flow_sensor", "kg/s", "V"));
                Some(EvapDef { max_flow, response_s, flow_sensor: flow_sensor.flatten() })
            } else {
                None
            },
            // The air conditioning: every key or none.
            ac: if doc.fields.iter().any(|f| f.path.starts_with("ac.")) {
                let ac = AcDef {
                    compressor_torque_nm: n.positive("ac.compressor_torque", "N*m"),
                    condensing_rise_still_k: n.positive("ac.condensing_rise_still", "K"),
                    condensing_rise_air_k: n.positive("ac.condensing_rise_air", "K"),
                    air_speed_ms: n.positive("ac.air_speed", "m/s"),
                    response_s: n.positive("ac.response", "s"),
                    switch_close_pa: n.positive("ac.switch_close", "Pa"),
                    switch_open_pa: n.positive("ac.switch_open", "Pa"),
                };
                if ac.switch_open_pa >= ac.switch_close_pa {
                    n.pr.add("ac.switch_open", "must be below ac.switch_close");
                }
                Some(ac)
            } else {
                None
            },
            steering_pump_torque_nm: n.opt_positive("steering.pump_torque", "N*m"),
            slide_friction: n.opt_positive("wheels.slide_friction", "1"),
            driven_axle_share: {
                let s = n.opt_positive("body.driven_axle_share", "1");
                if s.is_some_and(|s| s > 1.0) {
                    n.pr.add("body.driven_axle_share", "a share of the weight, at most 1");
                }
                s
            },
            doc: doc.clone(),
        };
        n.done(def)
    }
}

// ---------------------------------------------------------------------------------------------
// Transmissions (docs/plans/automatics.md §1)
// ---------------------------------------------------------------------------------------------

/// Whether `s` can name a definition file: 1 to 64 letters, digits, `-`, `_` and `.`, not
/// starting with `.`.
pub(crate) fn is_file_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Whether `s` is a short name a file uses as a key: 1 to 16 letters, digits or `_`.
fn is_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 16 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What a lever position connects the output to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// Park or neutral: nothing drives the output.
    None,
    Reverse,
    Forward,
}

/// One position of the selector lever (`[lever.<name>]`).
#[derive(Clone, Debug, PartialEq)]
pub struct LeverPosition {
    pub name: String,
    pub drive: Drive,
    /// The parking pawl holds the output.
    pub park: bool,
    /// A gear the valve body holds in this position whatever the solenoids command.
    pub hold_gear: Option<u8>,
    /// The lowest and highest gears the valve body allows in this position, applied after the
    /// shift table.
    pub min_gear: Option<u8>,
    pub max_gear: Option<u8>,
}

/// How a solenoid is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolenoidKind {
    /// On or off (a shift solenoid).
    OnOff,
    /// Pulse-width modulated (a converter clutch solenoid).
    Pwm,
    /// A variable-force solenoid driven by current (line pressure control).
    Vfs,
}

/// A solenoid in the valve body (`[solenoids.<role>]`); the role is the name a strategy's ledger
/// maps its output to.
#[derive(Clone, Debug, PartialEq)]
pub struct SolenoidDef {
    pub role: String,
    pub kind: SolenoidKind,
    pub resistance_ohm: Option<f64>,
    /// A PWM clutch solenoid: the duty (0..1) at and above which the clutch it feeds applies fully,
    /// and at and below which it releases.
    pub apply_duty: Option<f64>,
    pub release_duty: Option<f64>,
    /// An on/off solenoid and the shift valve it signals (`response`, s): the time from a change
    /// of the solenoid's drive until the valve's signal pressure is 90 % of the way to its new
    /// level, the valve taken as first order ([`crate::gearbox::solenoid_step`]). None: the
    /// valve follows the drive at once.
    pub response_s: Option<f64>,
}

/// One row of the shift table: the gear a pattern of solenoid states selects.
#[derive(Clone, Debug, PartialEq)]
pub struct ShiftRow {
    pub gear: u8,
    /// On (true) or off per solenoid, in [`ShiftTable::solenoids`] order.
    pub pattern: Vec<bool>,
}

/// The shift solenoids' truth table (`[shift]`). Its all-off row is the gear the box holds with
/// no power (the failsafe); a pattern no row lists keeps the gear the box is in.
#[derive(Clone, Debug, PartialEq)]
pub struct ShiftTable {
    pub solenoids: Vec<String>,
    pub rows: Vec<ShiftRow>,
}

impl ShiftTable {
    /// The gear `pattern` selects, if a row lists it.
    pub fn gear_for(&self, pattern: &[bool]) -> Option<u8> {
        self.rows.iter().find(|r| r.pattern == pattern).map(|r| r.gear)
    }

    /// The gear with every solenoid off.
    pub fn failsafe_gear(&self) -> Option<u8> {
        self.rows.iter().find(|r| r.pattern.iter().all(|on| !on)).map(|r| r.gear)
    }
}

/// A shift the valve body makes by itself on road speed and throttle (`[hydraulic.<name>]`).
#[derive(Clone, Debug, PartialEq)]
pub struct HydraulicShift {
    pub from: u8,
    pub to: u8,
    /// Throttle (0..1) to the output shaft speed (rpm) at which the box shifts up.
    pub up: Curve,
    /// Throttle (0..1) to the output shaft speed (rpm) at which it shifts back down.
    pub down: Curve,
    /// A solenoid that must be on (`true`) or off for the upshift to happen, and the state.
    pub gate: Option<(String, bool)>,
}

/// The converter's lock-up clutch (`[converter.lockup]`).
#[derive(Clone, Debug, PartialEq)]
pub struct LockupDef {
    /// The solenoid role whose duty applies it; `None` for a mechanical path the valve body
    /// applies by itself in its gears (the AOD's direct drive).
    pub solenoid: Option<String>,
    /// The gears the valve body lets it apply in.
    pub gears: Vec<u8>,
    /// The torque it holds fully applied, N·m.
    pub capacity_nm: f64,
    /// Time from release to full apply, s.
    pub apply_time_s: f64,
}

/// The torque converter (`[converter]`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConverterDef {
    /// Speed ratio (turbine over impeller) to K-factor (impeller rpm over the square root of its
    /// torque in N·m).
    pub k_factor: Curve,
    /// Speed ratio to torque ratio (turbine torque over impeller torque).
    pub torque_ratio: Curve,
    /// The K-factor when the turbine drives the impeller (coasting).
    pub overrun_k: f64,
    pub lockup: Option<LockupDef>,
}

/// The fluid temperature sensor (`[sensors.tft]`).
#[derive(Clone, Debug, PartialEq)]
pub struct TftDef {
    /// Temperature (K) to the thermistor's resistance (ohm).
    pub curve: Curve,
    /// How far the fluid settles above the coolant, K.
    pub rise_over_coolant_k: f64,
    /// The first-order time constant towards it, s.
    pub time_constant_s: f64,
}

/// An automatic transmission (`definitions/transmissions/<id>.toml`, schema `transmission/1`):
/// its gears, lever, solenoids, shift logic, converter and sensors. Nothing in the plant is
/// specific to one gearbox; a vehicle file names one by `driveline.transmission`.
#[derive(Clone, Debug, PartialEq)]
pub struct TransmissionDef {
    pub id: String,
    pub forward: Vec<f64>,
    pub reverse: f64,
    /// Time a ratio change takes, s.
    pub shift_time_s: f64,
    pub lever: Vec<LeverPosition>,
    /// The index in `lever` the lever starts in.
    pub default_lever: usize,
    pub solenoids: Vec<SolenoidDef>,
    /// The solenoid truth table; `None` for a box that shifts on its hydraulic rows alone.
    pub shift: Option<ShiftTable>,
    pub hydraulic: Vec<HydraulicShift>,
    pub converter: ConverterDef,
    /// The range sensor's resistance per lever position (in `lever` order), ohm.
    pub range_resistance_ohm: Option<Vec<f64>>,
    pub tft: Option<TftDef>,
    pub oss_pulses_per_rev: Option<u32>,
    pub tss_pulses_per_rev: Option<u32>,
    pub doc: Doc,
}

/// Most forward gears a transmission file may give.
const MAX_GEARS: usize = 10;

impl TransmissionDef {
    /// The transmission file `id` (`definitions/transmissions/<id>.toml`), found as
    /// [`VehicleDef::find`] finds a vehicle.
    pub fn find(near: &[&std::path::Path], id: &str) -> Result<TransmissionDef, DefFileError> {
        if !is_file_id(id) {
            return Err(DefFileError::Missing { file: format!("transmissions/{id}.toml"), near: near.first().map_or_else(Default::default, |n| n.to_path_buf()) });
        }
        let doc = find_doc(near, "transmissions", id)?;
        TransmissionDef::from_doc(&doc).map_err(DefFileError::Refused)
    }

    /// The lever position named `name`.
    pub fn lever_index(&self, name: &str) -> Option<usize> {
        self.lever.iter().position(|p| p.name == name)
    }

    /// The drive position: the first forward position whose valve body holds no gear and caps
    /// none, where the box chooses every forward gear itself (D, or OD on an overdrive box).
    pub fn drive_position(&self) -> Option<usize> {
        self.lever.iter().position(|p| p.drive == Drive::Forward && p.hold_gear.is_none() && p.max_gear.is_none())
    }

    /// The neutral position: the first position where nothing drives the output and no pawl
    /// holds it (N).
    pub fn neutral_position(&self) -> Option<usize> {
        self.lever.iter().position(|p| p.drive == Drive::None && !p.park)
    }

    pub fn solenoid(&self, role: &str) -> Option<&SolenoidDef> {
        self.solenoids.iter().find(|s| s.role == role)
    }

    pub fn from_doc(doc: &Doc) -> Result<TransmissionDef, Refusal> {
        if doc.schema != Schema::Transmission {
            return Err(wrong_schema(doc, Schema::Transmission));
        }
        let mut n = Need::new(doc);
        let forward = match doc.field("gears.forward").and_then(|f| f.v.as_ref()) {
            Some(v) => match v.as_f64_vec() {
                Some(g) if !g.is_empty() && g.len() <= MAX_GEARS && g.iter().all(|x| *x > 0.0) => g,
                _ => {
                    n.pr.add("gears.forward", format!("1 to {MAX_GEARS} positive ratios"));
                    Vec::new()
                }
            },
            None => {
                n.missing("gears.forward");
                Vec::new()
            }
        };
        let gears = forward.len() as u32;
        let top = gears.max(1);
        let reverse = n.positive("gears.reverse", "1");
        let shift_time_s = n.positive("gears.shift_time", "s");

        // The lever.
        let names = n.names("lever.positions");
        let mut lever = Vec::new();
        for name in &names {
            let at = |k: &str| format!("lever.{name}.{k}");
            let drive = match n.string(&at("drive")).as_str() {
                "none" => Drive::None,
                "reverse" => Drive::Reverse,
                "forward" => Drive::Forward,
                "" => Drive::None,
                other => {
                    n.pr.add(at("drive"), format!("'{other}' is not none, reverse or forward"));
                    Drive::None
                }
            };
            let park = n.opt_bool(&at("park")).unwrap_or(false);
            if park && drive != Drive::None {
                n.pr.add(at("park"), "only a position that drives nothing can park");
            }
            let mut gear = |k: &str| {
                let g = n.opt_whole(&at(k), 1, top).map(|g| g as u8);
                if g.is_some() && drive != Drive::Forward {
                    n.pr.add(at(k), "only a forward position limits the gear");
                }
                g
            };
            let (hold_gear, min_gear, max_gear) = (gear("hold_gear"), gear("min_gear"), gear("max_gear"));
            if let (Some(lo), Some(hi)) = (min_gear, max_gear) {
                if lo > hi {
                    n.pr.add(at("min_gear"), "above max_gear");
                }
            }
            if let Some(h) = hold_gear {
                if min_gear.is_some_and(|lo| h < lo) || max_gear.is_some_and(|hi| h > hi) {
                    n.pr.add(at("hold_gear"), "outside min_gear..max_gear");
                }
            }
            lever.push(LeverPosition { name: name.clone(), drive, park, hold_gear, min_gear, max_gear });
        }
        if !lever.is_empty() && !lever.iter().any(|p| p.drive == Drive::Forward) {
            n.pr.add("lever.positions", "no position drives forward");
        }
        let default_lever = match n.opt_string("lever.default") {
            Some(d) => names.iter().position(|x| *x == d).unwrap_or_else(|| {
                n.pr.add("lever.default", format!("'{d}' is not a lever position"));
                0
            }),
            None => lever.iter().position(|p| p.park).unwrap_or(0),
        };

        // Solenoids, by role.
        let mut roles: Vec<String> = Vec::new();
        for f in &doc.fields {
            if let Some(role) = f.path.strip_prefix("solenoids.").and_then(|r| r.split('.').next()) {
                if !roles.iter().any(|r| r == role) {
                    roles.push(role.to_string());
                }
            }
        }
        let mut solenoids = Vec::new();
        for role in roles {
            let at = |k: &str| format!("solenoids.{role}.{k}");
            if !is_name(&role) {
                n.pr.add(format!("solenoids.{role}"), "a solenoid role is 1 to 16 letters, digits or '_'");
            }
            let kind = match n.string(&at("kind")).as_str() {
                "on_off" => SolenoidKind::OnOff,
                "pwm" => SolenoidKind::Pwm,
                "vfs" => SolenoidKind::Vfs,
                "" => SolenoidKind::OnOff,
                other => {
                    n.pr.add(at("kind"), format!("'{other}' is not on_off, pwm or vfs"));
                    SolenoidKind::OnOff
                }
            };
            let resistance_ohm = n.opt_positive(&at("resistance"), "ohm");
            let mut duty = |k: &str| {
                let d = n.opt_num(&at(k), "1");
                if let Some(d) = d {
                    if !(0.0..=1.0).contains(&d) {
                        n.pr.add(at(k), "a duty 0..1 (or 0..100 %)");
                    }
                    if kind != SolenoidKind::Pwm {
                        n.pr.add(at(k), "only a pwm solenoid has a duty");
                    }
                }
                d
            };
            let (apply_duty, release_duty) = (duty("apply_duty"), duty("release_duty"));
            if let (Some(a), Some(r)) = (apply_duty, release_duty) {
                if r >= a {
                    n.pr.add(at("release_duty"), "must be below apply_duty");
                }
            }
            let response_s = n.opt_positive(&at("response"), "s");
            if response_s.is_some() && kind != SolenoidKind::OnOff {
                n.pr.add(at("response"), "only an on_off solenoid has a response");
            }
            solenoids.push(SolenoidDef { role, kind, resistance_ohm, apply_duty, release_duty, response_s });
        }

        // The shift table.
        let shift = if doc.field("shift.table").is_some() || doc.field("shift.solenoids").is_some() {
            let sols = n.names("shift.solenoids");
            for s in &sols {
                match solenoids.iter().find(|d| d.role == *s) {
                    None => n.pr.add("shift.solenoids", format!("no [solenoids.{s}]")),
                    Some(d) if d.kind != SolenoidKind::OnOff => n.pr.add("shift.solenoids", format!("{s} is not an on_off solenoid")),
                    Some(_) => {}
                }
            }
            let mut rows = Vec::new();
            match doc.field("shift.table").and_then(|f| f.v.as_ref()) {
                None => n.missing("shift.table"),
                Some(Value::Array(a)) if !a.is_empty() => {
                    for (i, row) in a.iter().enumerate() {
                        let nums = row.as_f64_vec().filter(|r| r.len() == sols.len() + 1 && r.iter().all(|x| x.fract() == 0.0));
                        let Some(r) = nums else {
                            n.pr.add("shift.table", format!("row {}: a gear then one 0 or 1 per solenoid ({} numbers)", i + 1, sols.len() + 1));
                            continue;
                        };
                        if r[0] < 1.0 || r[0] > f64::from(top) || r[1..].iter().any(|b| *b != 0.0 && *b != 1.0) {
                            n.pr.add("shift.table", format!("row {}: gear 1..{top}, then 0 or 1 per solenoid", i + 1));
                            continue;
                        }
                        let pattern: Vec<bool> = r[1..].iter().map(|b| *b == 1.0).collect();
                        if rows.iter().any(|x: &ShiftRow| x.pattern == pattern) {
                            n.pr.add("shift.table", format!("row {}: a pattern listed twice", i + 1));
                            continue;
                        }
                        rows.push(ShiftRow { gear: r[0] as u8, pattern });
                    }
                }
                Some(_) => n.pr.add("shift.table", "a non-empty array of rows"),
            }
            let table = ShiftTable { solenoids: sols, rows };
            if !table.rows.is_empty() && table.failsafe_gear().is_none() {
                n.pr.add("shift.table", "needs an all-off row: the gear the box holds with no power (the failsafe)");
            }
            match n.opt_string("shift.unknown_pattern").as_deref() {
                None | Some("hold") => {}
                Some(other) => n.pr.add("shift.unknown_pattern", format!("'{other}' is not hold")),
            }
            Some(table)
        } else {
            None
        };

        // Hydraulic shifts.
        let mut hyd_names: Vec<String> = Vec::new();
        for path in doc.fields.iter().map(|f| &f.path).chain(doc.curves.iter().map(|c| &c.path)) {
            if let Some(name) = path.strip_prefix("hydraulic.").and_then(|r| r.split('.').next()) {
                if !hyd_names.iter().any(|h| h == name) {
                    hyd_names.push(name.to_string());
                }
            }
        }
        let mut hydraulic = Vec::new();
        for name in hyd_names {
            let at = |k: &str| format!("hydraulic.{name}.{k}");
            let from = n.opt_whole(&at("from"), 1, top).map(|g| g as u8);
            let to = n.opt_whole(&at("to"), 1, top).map(|g| g as u8);
            let (Some(from), Some(to)) = (from, to) else {
                for k in ["from", "to"] {
                    if doc.field(&at(k)).is_none() {
                        n.missing(&at(k));
                    }
                }
                continue;
            };
            if to != from + 1 {
                n.pr.add(at("to"), "a hydraulic shift goes up one gear (to = from + 1)");
            }
            if hydraulic.iter().any(|h: &HydraulicShift| h.from == from) {
                n.pr.add(at("from"), format!("a second hydraulic shift from gear {from}"));
            }
            let up = n.file_curve(&at("up"), "1", "rpm");
            let down = n.file_curve(&at("down"), "1", "rpm");
            // The box must not shift down at a speed it shifts up at (it would hunt).
            if let (Some(u), Some(d)) = (&up, &down) {
                if u.x.iter().chain(d.x.iter()).any(|&x| d.eval(x) >= u.eval(x)) {
                    n.pr.add(at("down"), "must lie below up at every throttle");
                }
            }
            let gate = n.opt_string(&at("gate")).map(|g| {
                if !solenoids.iter().any(|s| s.role == g) {
                    n.pr.add(at("gate"), format!("no [solenoids.{g}]"));
                }
                (g, n.opt_bool(&at("gate_on")).unwrap_or(true))
            });
            if let (Some(up), Some(down)) = (up, down) {
                hydraulic.push(HydraulicShift { from, to, up, down, gate });
            }
        }
        // Every forward gear must be reachable, and from some forward position.
        if gears > 0 && lever.iter().any(|p| p.drive == Drive::Forward) {
            let top_reachable = lever.iter().filter(|p| p.drive == Drive::Forward).map(|p| p.hold_gear.or(p.max_gear).unwrap_or(gears as u8)).max().unwrap_or(0);
            if u32::from(top_reachable) < gears {
                n.pr.add("lever.positions", format!("no forward position reaches gear {gears}"));
            }
        }
        if gears > 0 {
            let in_table = |g: u8| shift.as_ref().is_some_and(|t| t.rows.iter().any(|r| r.gear == g));
            let by_rows = |g: u8| g == 1 || hydraulic.iter().any(|h| h.to == g);
            if let Some(g) = (1..=gears as u8).find(|g| !in_table(*g) && !by_rows(*g)) {
                let what = if shift.is_some() { "shift.table" } else { "hydraulic" };
                n.pr.add(what, format!("no shift table row or hydraulic shift reaches gear {g}"));
            }
        }

        // The converter.
        let k_factor = n.file_curve("converter.k_factor", "1", "rpm/sqrt(N*m)");
        let torque_ratio = n.file_curve("converter.torque_ratio", "1", "1");
        // Both against the speed ratio 0..1, with positive values (a K of 0 would divide by 0).
        for (path, c) in [("converter.k_factor", &k_factor), ("converter.torque_ratio", &torque_ratio)] {
            if let Some(c) = c {
                if c.x.iter().any(|x| !(0.0..=1.0).contains(x)) || c.y.iter().any(|y| y.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)) {
                    n.pr.add(path, "x is a speed ratio 0..1 and every y is positive");
                }
            }
        }
        let overrun_k = n.positive("converter.overrun_k", "rpm/sqrt(N*m)");
        let lockup = if doc.fields.iter().any(|f| f.path.starts_with("converter.lockup.")) {
            let solenoid = n.opt_string("converter.lockup.solenoid");
            if let Some(sol) = solenoid.as_deref().filter(|sol| !solenoids.iter().any(|s| s.role == *sol)) {
                n.pr.add("converter.lockup.solenoid", format!("no [solenoids.{sol}]"));
            }
            let gears_l: Vec<u8> = n.index_list("converter.lockup.gears", top, false).into_iter().map(|g| g as u8).collect();
            let capacity_nm = n.positive("converter.lockup.capacity", "N*m");
            let apply_time_s = n.positive("converter.lockup.apply_time", "s");
            Some(LockupDef { solenoid, gears: gears_l, capacity_nm, apply_time_s })
        } else {
            None
        };

        // Sensors.
        let range_resistance_ohm = if doc.fields.iter().any(|f| f.path.starts_with("sensors.range.")) {
            match n.string("sensors.range.kind").as_str() {
                "analog" | "" => {}
                other => n.pr.add("sensors.range.kind", format!("'{other}' is not a modelled range sensor (analog)")),
            }
            match doc.field("sensors.range.resistance") {
                None => {
                    n.missing("sensors.range.resistance");
                    None
                }
                Some(f) => match (f.v.as_ref().and_then(Value::as_f64_vec), f.dimension()) {
                    (Some(r), Some("ohm")) if r.len() == lever.len() && r.iter().all(|x| *x > 0.0) => {
                        let k = unit_si(f.unit.as_deref().unwrap_or("1")).map_or(1.0, |u| u.1);
                        Some(r.iter().map(|x| x * k).collect())
                    }
                    _ => {
                        n.pr.add("sensors.range.resistance", format!("one positive resistance (ohm) per lever position ({})", lever.len()));
                        None
                    }
                },
            }
        } else {
            None
        };
        let tft = if doc.fields.iter().any(|f| f.path.starts_with("sensors.tft.")) || doc.curve_def("sensors.tft.curve").is_some() {
            let curve = n.file_curve("sensors.tft.curve", "K", "ohm");
            let rise = n.verbatim("sensors.tft.rise_over_coolant", Some("K"));
            let tau = n.positive("sensors.tft.time_constant", "s");
            curve.map(|curve| TftDef { curve, rise_over_coolant_k: rise, time_constant_s: tau })
        } else {
            None
        };
        let oss_pulses_per_rev = n.opt_whole("sensors.oss.pulses_per_rev", 1, 1000);
        let tss_pulses_per_rev = n.opt_whole("sensors.tss.pulses_per_rev", 1, 1000);

        // Every field and curve must be one this reader knows.
        let known = |path: &str, curve: bool| -> bool {
            let p: Vec<&str> = path.split('.').collect();
            let pos = |s: &str| names.iter().any(|x| x == s);
            match (curve, p.as_slice()) {
                (false, ["gears", "forward" | "reverse" | "shift_time"]) => true,
                (false, ["lever", "positions" | "default"]) => true,
                (false, ["lever", name, "drive" | "park" | "hold_gear" | "min_gear" | "max_gear"]) => pos(name),
                (false, ["solenoids", _, "kind" | "resistance" | "apply_duty" | "release_duty" | "response"]) => true,
                (false, ["shift", "solenoids" | "table" | "unknown_pattern"]) => true,
                (false, ["hydraulic", _, "from" | "to" | "gate" | "gate_on"]) => true,
                (true, ["hydraulic", _, "up" | "down"]) => true,
                (true, ["converter", "k_factor" | "torque_ratio"]) => true,
                (false, ["converter", "overrun_k"]) => true,
                (false, ["converter", "lockup", "solenoid" | "gears" | "capacity" | "apply_time"]) => true,
                (false, ["sensors", "range", "kind" | "resistance"]) => true,
                (true, ["sensors", "tft", "curve"]) => true,
                (false, ["sensors", "tft", "rise_over_coolant" | "time_constant"]) => true,
                (false, ["sensors", "oss" | "tss", "pulses_per_rev"]) => true,
                _ => false,
            }
        };
        for f in &doc.fields {
            if !known(&f.path, false) {
                n.pr.add(&f.path, "not a transmission field");
            }
        }
        for c in &doc.curves {
            if !known(&c.path, true) {
                n.pr.add(&c.path, "not a transmission curve");
            }
        }

        let converter = match (k_factor, torque_ratio) {
            (Some(k_factor), Some(torque_ratio)) => Some(ConverterDef { k_factor, torque_ratio, overrun_k, lockup }),
            _ => None,
        };
        let Some(converter) = converter else {
            return Err(n.done(()).err().unwrap_or_else(|| Refusal { what: doc.layer(), problems: Vec::new() }));
        };
        let def = TransmissionDef {
            id: doc.id.clone(),
            forward,
            reverse,
            shift_time_s,
            lever,
            default_lever,
            solenoids,
            shift,
            hydraulic,
            converter,
            range_resistance_ohm,
            tft,
            oss_pulses_per_rev,
            tss_pulses_per_rev,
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
const ENGINE_SECTIONS: [&str; 10] = ["geometry", "cam", "induction", "ratings", "fuel", "friction", "oil", "model", "thermal", "exhaust"];
const HARDWARE_SECTIONS: [&str; 15] =
    ["throttle", "maf", "injectors", "fuel_regulator", "thermistor", "ego", "ignition", "knock", "idle_air", "tps", "bp", "exhaust", "air_pump", "egr", "module"];
const VEHICLE_SECTIONS: [&str; 6] = ["driveline", "wheels", "body", "evap", "ac", "steering"];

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
    /// Read every `*.toml` under `root/{engines,hardware,vehicles,builds,transmissions}` (§6.1 layout). Each
    /// file must declare the schema of its directory and an `id` equal to its file name.
    pub fn load_dir(root: &Path) -> Result<DefSet, Refusal> {
        let mut set = DefSet::default();
        let mut problems = Vec::new();
        let dirs = [("engines", Schema::Engine), ("hardware", Schema::Hardware), ("vehicles", Schema::Vehicle), ("builds", Schema::Build), ("transmissions", Schema::Transmission)];
        for (dir, schema) in dirs {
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

    /// The film's time constant (cold-start-fixes.md F1): in engine cycles from its reference
    /// speed up (half at twice the speed), in seconds below it (the cranking and idle speeds keep
    /// tau(T)); without a reference speed, seconds everywhere.
    #[test]
    fn the_film_is_held_in_cycles_only_from_its_reference_speed() {
        let flat = |y: f64| Curve { origin: Origin::Part, label: Label::Inference, x_unit: "K".into(), y_unit: "s".into(), x: vec![243.15, 353.15], y: vec![y, y] };
        let film = FuelFilm { vapour_share: flat(0.47), tau: flat(0.6), unburned: flat(0.0), ref_rpm: Some(1000.0) };
        let tau = |rpm: f64| film.at(80.0, rpm).1;
        assert_eq!((tau(0.0), tau(200.0), tau(800.0), tau(1000.0)), (0.6, 0.6, 0.6, 0.6));
        assert!((tau(2000.0) - 0.3).abs() < 1e-12 && (tau(5000.0) - 0.12).abs() < 1e-12);
        let seconds = FuelFilm { ref_rpm: None, ..film.clone() };
        assert_eq!((seconds.at(80.0, 200.0).1, seconds.at(80.0, 5000.0).1), (0.6, 0.6));
    }
}
