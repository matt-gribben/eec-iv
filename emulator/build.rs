//! Generates `$OUT_DIR/builtin_gufb.rs` from the GUFB ledger (`docs/plans/ledger-format.md`
//! §1.4, §7.3): the compatibility constants unchanged tests use (`tables::GUFB`,
//! `defs::A9L_LEDGER`, the plant curves, pins, KAM range and bench values), so those values are
//! written in one place only, the ledger file. Production code reads the parsed ledger instead.
//!
//! It reads only the keys it needs and panics with `ledger.toml line N: …` when one is missing
//! or malformed; full validation is the runtime loader's job (`src/ledger.rs`), and the test
//! `generated_items_equal_the_ledger` ties the two together.

#[allow(dead_code)] // the build script uses only part of the parser
#[path = "src/toml.rs"]
mod toml;

use std::fmt::Write as _;
use std::path::PathBuf;
use toml::{Table, Value};

const LEDGER: &str = "../research/09-calibrations/GUFB/ledger.toml";

/// The value at `path` (dotted), with the line of its last key.
fn at<'a>(root: &'a Table, path: &str) -> (&'a Value, usize) {
    let mut t = root;
    let mut line = 1;
    let segs: Vec<&str> = path.split('.').collect();
    for (i, seg) in segs.iter().enumerate() {
        let e = t.entries.iter().find(|e| e.key == *seg).unwrap_or_else(|| panic!("ledger.toml line {line}: {path} is missing"));
        line = e.line;
        if i + 1 == segs.len() {
            return (&e.value, line);
        }
        t = match &e.value {
            Value::Table(t) => t,
            _ => panic!("ledger.toml line {line}: {} is not a table", segs[..=i].join(".")),
        };
    }
    unreachable!()
}

fn table<'a>(root: &'a Table, path: &str) -> &'a Table {
    match at(root, path) {
        (Value::Table(t), _) => t,
        (_, l) => panic!("ledger.toml line {l}: {path} is not a table"),
    }
}

fn str_<'a>(root: &'a Table, path: &str) -> &'a str {
    match at(root, path) {
        (Value::Str(s), _) => s,
        (_, l) => panic!("ledger.toml line {l}: {path} is not a string"),
    }
}

fn addr(s: &str, line: usize) -> u16 {
    let hex = s.strip_prefix("0x").unwrap_or_else(|| panic!("ledger.toml line {line}: {s:?} is not an address"));
    u16::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("ledger.toml line {line}: {s:?} is not an address"))
}

/// A scale as the runtime loader evaluates it: a number as parsed, `"a/b"` as `a / b`.
fn scale(v: &Value, line: usize) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        Value::Str(s) => {
            let (a, b) = s.split_once('/').unwrap_or_else(|| panic!("ledger.toml line {line}: bad scale {s:?}"));
            let p = |t: &str| t.parse::<f64>().unwrap_or_else(|_| panic!("ledger.toml line {line}: bad scale {s:?}"));
            p(a) / p(b)
        }
        _ => panic!("ledger.toml line {line}: bad scale"),
    }
}

/// The pin of signal `name`: (space, number or port address, bit).
fn pin(root: &Table, name: &str) -> (String, u16, u8) {
    let (v, line) = at(root, &format!("signals.{name}"));
    let Value::Table(t) = v else { panic!("ledger.toml line {line}: signal {name} is not an inline table") };
    let Some(Value::Str(p)) = t.get("pin") else { panic!("ledger.toml line {line}: signal {name} has no pin") };
    let (space, n) = p.split_once(':').unwrap_or_else(|| panic!("ledger.toml line {line}: bad pin {p:?}"));
    match n.split_once('.') {
        Some((a, b)) => (space.into(), addr(a, line), b.parse().unwrap_or_else(|_| panic!("ledger.toml line {line}: bad pin {p:?}"))),
        None => (space.into(), n.parse().unwrap_or_else(|_| panic!("ledger.toml line {line}: bad pin {p:?}")), 0),
    }
}

/// The number of signal `name`, which must be on `space`.
fn pin_on(root: &Table, name: &str, space: &str) -> u16 {
    let (s, n, _) = pin(root, name);
    if s != space {
        let (_, line) = at(root, &format!("signals.{name}"));
        panic!("ledger.toml line {line}: signal {name} is on {s}, not {space}");
    }
    n
}

/// A mapping line `"<kind>.<id>"`, as the id.
fn target<'a>(root: &'a Table, path: &str, kind: &str) -> &'a str {
    let s = str_(root, path);
    s.strip_prefix(kind).and_then(|r| r.strip_prefix('.')).unwrap_or_else(|| panic!("ledger.toml line {}: {path} is not {kind}.<id>", at(root, path).1))
}

/// `v` of the field at `path`.
fn field<'a>(root: &'a Table, path: &str) -> (&'a Value, usize) {
    at(root, &format!("{path}.v"))
}

fn names(v: &Value, line: usize) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().map(|x| x.as_str().unwrap_or_else(|| panic!("ledger.toml line {line}: expected names")).to_string()).collect(),
        _ => panic!("ledger.toml line {line}: expected an array of names"),
    }
}

/// The raw `reference` pairs of a function.
fn pairs(f: &Table, line: usize) -> Vec<(u16, u16)> {
    match f.get("reference") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|p| match p {
                Value::Array(xy) => match (&xy[0], &xy[1]) {
                    (Value::Int(x), Value::Int(y)) => (*x as u16, *y as u16),
                    _ => panic!("ledger.toml line {line}: bad reference pair"),
                },
                _ => panic!("ledger.toml line {line}: bad reference pair"),
            })
            .collect(),
        _ => panic!("ledger.toml line {line}: the function has no reference"),
    }
}

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let path = here.join(LEDGER);
    println!("cargo:rerun-if-changed={}", path.display());
    println!("cargo:rerun-if-changed=src/toml.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let root = toml::parse_toml(&text).unwrap_or_else(|e| panic!("ledger.toml line {}: {}", e.line, e.msg));
    let r = &root;

    let mut o = String::new();
    o += "// Generated by build.rs from research/09-calibrations/GUFB/ledger.toml. Do not edit.\n";
    o += "pub mod gufb {\n";
    o += "    use crate::defs::{Axes, Ledger, LedgerCurve, Width};\n";
    o += "    use crate::identity::{StrategyId, StrategyKey};\n\n";

    // The strategy key.
    let key = str_(r, "identity.key");
    let (scheme, id) = key.strip_prefix('v').and_then(|k| k.split_once('-')).unwrap_or_else(|| panic!("ledger.toml line {}: bad key {key:?}", at(r, "identity.key").1));
    let id = u64::from_str_radix(id, 16).unwrap_or_else(|_| panic!("ledger.toml line {}: bad key {key:?}", at(r, "identity.key").1));
    writeln!(o, "    /// `[identity] key`.\n    pub const GUFB: StrategyKey = StrategyKey {{ scheme: {scheme}, id: StrategyId(0x{id:016x}) }};\n").unwrap();

    // The cal view: every function with a role, in file order.
    let strategy = str_(r, "identity.strategy");
    let reference = str_(r, "identity.reference");
    let catch = str_(r, &format!("members.{reference}.catch"));
    let mut curves = Vec::new();
    let (mut maf, mut therm, mut inj) = (None, None, None);
    for e in &table(r, "function").entries {
        let Value::Table(f) = &e.value else { continue };
        let Some(Value::Str(role)) = f.get("role") else { continue };
        let line = e.line;
        let s = |k: &str| match f.get(k) {
            Some(Value::Str(s)) => s.clone(),
            _ => panic!("ledger.toml line {line}: function.{}.{k} is missing", e.key),
        };
        let sc = |k: &str| scale(f.get(k).unwrap_or_else(|| panic!("ledger.toml line {line}: function.{}.{k} is missing", e.key)), line);
        let axes = match s("axes").as_str() {
            "as_role" => "AsRole",
            "inverse" => "Inverse",
            "through_input_network" => "ThroughInputNetwork",
            a => panic!("ledger.toml line {line}: bad axes {a:?}"),
        };
        let width = match s("width").as_str() {
            "byte" => "Byte",
            "word" => "Word",
            w => panic!("ledger.toml line {line}: bad width {w:?}"),
        };
        let y_signed = matches!(f.get("y_signed"), Some(Value::Bool(true)));
        let raw = pairs(f, line);
        let x_unit = match f.get("x_si") {
            Some(Value::Str(u)) => u.clone(),
            _ => s("x_unit"),
        };
        let y_unit = match f.get("y_si") {
            Some(Value::Str(u)) => u.clone(),
            _ => s("y_unit"),
        };
        let a = addr(&s("addr"), line);
        let raw_s = raw.iter().map(|(x, y)| format!("({x}, {y})")).collect::<Vec<_>>().join(", ");
        curves.push(format!(
            "        LedgerCurve {{ addr: 0x{a:04X}, role: {role:?}, axes: Axes::{axes}, name: {:?}, width: Width::{width}, y_signed: {y_signed}, raw: &[{raw_s}], x_scale: {:?}, x_unit: {x_unit:?}, y_scale: {:?}, y_unit: {y_unit:?} }},\n",
            s("name"),
            sc("x_scale"),
            sc("y_scale"),
        ));
        match role.as_str() {
            "maf.curve" => maf = Some(raw),
            "thermistor.curve" => therm = Some(raw),
            "injectors.dead_time" => inj = Some(raw),
            _ => {}
        }
    }
    writeln!(o, "    /// The `cal:` view of the reference member's curves.\n    pub static A9L_LEDGER: Ledger = Ledger {{ catch: {catch:?}, strategy: {strategy:?}, curves: &A9L_CURVES }};\n").unwrap();
    writeln!(o, "    static A9L_CURVES: [LedgerCurve; {}] = [\n{}    ];\n", curves.len(), curves.concat()).unwrap();

    let list = |v: &[(u16, u16)], f: &dyn Fn(u16, u16) -> String| v.iter().map(|&(x, y)| f(x, y)).collect::<Vec<_>>().join(", ");
    let maf = maf.expect("ledger.toml: no function with role maf.curve");
    let therm = therm.expect("ledger.toml: no function with role thermistor.curve");
    let inj = inj.expect("ledger.toml: no function with role injectors.dead_time");
    writeln!(o, "    pub const MAF_CURVE: [(u16, u16); {}] = [{}];", maf.len(), list(&maf, &|x, y| format!("({x}, {y})"))).unwrap();
    writeln!(o, "    pub const THERMISTOR: [(u8, i8); {}] = [{}];", therm.len(), list(&therm, &|x, y| format!("({x}, {})", y as u8 as i8))).unwrap();
    writeln!(o, "    pub const INJ_OFFSET: [(u8, u8); {}] = [{}];\n", inj.len(), list(&inj, &|x, y| format!("({x}, {y})"))).unwrap();

    // Ignition scalars.
    let scalar_addr = |path: &str| {
        let id = target(r, path, "scalar");
        let p = format!("scalar.{id}.addr");
        addr(str_(r, &p), at(r, &p).1)
    };
    writeln!(
        o,
        "    pub mod a9l_cal {{\n        pub const HPHIDRES: u16 = 0x{:04X};\n        pub const PIPSC: u16 = 0x{:04X};\n    }}\n",
        scalar_addr("plant.ignition.selector"),
        scalar_addr("plant.ignition.pips_per_cycle")
    )
    .unwrap();

    // Pins.
    let (dh, lh) = field(r, "plant.driven_hsi");
    let owned = names(dh, lh).iter().fold(0u16, |m, n| m | 1 << pin_on(r, n, "hsi"));
    let (da, la) = field(r, "plant.driven_ad");
    let owned_ad = names(da, la).iter().fold(0u32, |m, n| m | 1 << pin_on(r, n, "ad"));
    let mut injs: Vec<(u32, u16)> = table(r, "signals").entries.iter().filter_map(|e| e.key.strip_prefix("inj").and_then(|n| n.parse().ok()).map(|n| (n, pin_on(r, &e.key, "hso")))).collect();
    injs.sort_unstable();
    o += "    pub mod pins {\n";
    for (c, n) in [("PIP", "pip"), ("BP", "bp"), ("VSS", "vss"), ("IDM", "idm")] {
        writeln!(o, "        pub const {c}: u8 = {};", pin_on(r, n, "hsi")).unwrap();
    }
    writeln!(o, "        pub const OWNED: u8 = 0x{owned:02X};").unwrap();
    writeln!(o, "        pub const SPOUT: u8 = {};", pin_on(r, "spout", "hso")).unwrap();
    writeln!(o, "        pub const INJ: [u8; {}] = [{}];", injs.len(), injs.iter().map(|p| p.1.to_string()).collect::<Vec<_>>().join(", ")).unwrap();
    for (c, n) in [("TAR", "tar"), ("VCAL", "vcal"), ("VPWR", "vpwr"), ("SCCS", "sccs"), ("EGO2", "ego2"), ("MAF", "maf"), ("TP", "tp"), ("ECT", "ect"), ("ACT", "act"), ("NDS", "nds"), ("EGO1", "ego1"), ("EVP", "evp")] {
        writeln!(o, "        pub const {c}: usize = {};", pin_on(r, n, "ad")).unwrap();
    }
    writeln!(o, "        pub const OWNED_AD: u16 = 0x{owned_ad:04X};").unwrap();
    writeln!(o, "        pub const LSO_EVR: u8 = {};\n        pub const LSO_ISC: u8 = {};", pin_on(r, "evr", "lso"), pin_on(r, "isc", "lso")).unwrap();
    o += "    }\n\n";

    // KAM and the bench.
    let (kam, lk) = field(r, "profile.kam");
    let kam = names(kam, lk);
    let (lo, hi) = kam.first().and_then(|k| k.split_once("..")).unwrap_or_else(|| panic!("ledger.toml line {lk}: bad KAM range"));
    writeln!(o, "    pub const A9L_KAM: core::ops::RangeInclusive<u16> = 0x{:04X}..=0x{:04X};", addr(lo, lk), addr(hi, lk)).unwrap();
    let (half, lh2) = field(r, "bench.bp_half_period_states");
    let Value::Int(half) = half else { panic!("ledger.toml line {lh2}: bp_half_period_states is not an integer") };
    writeln!(o, "    pub const A9L_BP_HALF_PERIOD: u64 = {half};").unwrap();
    let (koeo, lkoeo) = field(r, "bench.koeo_ad_counts");
    let Value::Array(koeo) = koeo else { panic!("ledger.toml line {lkoeo}: koeo_ad_counts is not an array") };
    let koeo: Vec<String> = koeo
        .iter()
        .map(|p| match p {
            Value::Array(x) => match (&x[0], &x[1]) {
                (Value::Str(n), Value::Int(c)) => format!("({}, {c})", pin_on(r, n, "ad")),
                _ => panic!("ledger.toml line {lkoeo}: bad koeo pair"),
            },
            _ => panic!("ledger.toml line {lkoeo}: bad koeo pair"),
        })
        .collect();
    writeln!(o, "    pub const A9L_KOEO_AD: [(usize, u16); {}] = [{}];", koeo.len(), koeo.join(", ")).unwrap();
    let sti = pin_on(r, target(r, "self_test.sti", "signal"), "hsi");
    let bench_bp = pin_on(r, target(r, "bench.bp", "signal"), "hsi");
    writeln!(o, "    pub mod a9l_pins {{\n        /// Every HSI input high (key on, STI open): not strategy data.\n        pub const IDLE: u8 = 0xFF;\n        pub const STI_GROUNDED: u8 = 0x{:02X};\n        pub const BP: u8 = {bench_bp};\n    }}", !(1u8 << sti)).unwrap();
    let (_, fpm_port, _) = pin(r, target(r, "bench.fpm", "signal"));
    let (_, am_port, _) = pin(r, "am1_port");
    writeln!(o, "    pub const PORT_0930: u16 = 0x{fpm_port:04X};\n    pub const PORT_092F: u16 = 0x{am_port:04X};").unwrap();
    o += "}\n";

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("builtin_gufb.rs");
    std::fs::write(&out, o).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
