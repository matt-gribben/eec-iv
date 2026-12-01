//! The GUFB (A9L) strategy ledger (`research/09-calibrations/GUFB/ledger.toml`) against the Rust
//! it replaces (`docs/plans/ledger-format.md` §12).
//!
//! The goldens in `tests/data/a9l-*.txt` were written from the Rust before the ledger existed
//! (step 0 of §10.1). Set `EEC_WRITE_GOLDEN=1` to rewrite them; never do that to make a
//! migration pass.
mod common;

use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::machine_with_rom;
use eec_emu::power::{KeyPosition, Release};
use eec_emu::session::{Command, Session, Value};
use std::path::PathBuf;

const A9L: &str = "GUFB/roms/A9L.bin";

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

/// Compares `got` with the golden file `name`, or writes it under `EEC_WRITE_GOLDEN=1`.
#[track_caller]
fn golden(name: &str, got: &str) {
    let path = data(name);
    if std::env::var_os("EEC_WRITE_GOLDEN").is_some() {
        std::fs::write(&path, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    if want != got {
        let line = want.lines().zip(got.lines()).position(|(a, b)| a != b).unwrap_or(want.lines().count().min(got.lines().count()));
        panic!(
            "{name} differs from the golden at line {}:\n want: {}\n  got: {}",
            line + 1,
            want.lines().nth(line).unwrap_or("<end>"),
            got.lines().nth(line).unwrap_or("<end>")
        );
    }
}

/// `v` without the keys `drop` (in maps at any depth).
fn without(v: &Value, drop: &[&str]) -> Value {
    match v {
        Value::Map(m) => Value::Map(m.iter().filter(|(k, _)| !drop.contains(&k.as_str())).map(|(k, v)| (k.clone(), without(v, drop))).collect()),
        Value::List(l) => Value::List(l.iter().map(|v| without(v, drop)).collect()),
        v => v.clone(),
    }
}

/// Each table map in `tables` with its `notes` in place of `used_when` (and no `notes` key).
fn notes_as_used_when(tables: &Value) -> Value {
    let Value::List(l) = tables else { panic!("{tables:?}") };
    Value::List(
        l.iter()
            .map(|t| {
                let Value::Map(m) = t else { panic!("{t:?}") };
                let notes = m.iter().find(|(k, _)| k == "notes").map(|(_, v)| v.clone()).expect("a table with notes");
                let short = m.iter().find(|(k, _)| k == "used_when").and_then(|(_, v)| v.as_str()).expect("a used_when");
                assert!(!short.is_empty() && short.len() < notes.as_str().map_or(0, str::len), "{t:?}");
                Value::Map(m.iter().filter(|(k, _)| k != "notes").map(|(k, v)| if k == "used_when" { (k.clone(), notes.clone()) } else { (k.clone(), v.clone()) }).collect())
            })
            .collect(),
    )
}

// ------------------------------------------------------------------------------------ goldens

/// G2: the session `definition` response for openeec A9L. `match` and `confirmed` depend on the
/// run, and `source` names where the definition is written, which the ledger changes.
#[test]
fn definition_from_the_ledger_matches_the_golden() {
    let Some(rom) = common::required(A9L) else { return };
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    let d = s.execute(Command::Definition).unwrap();
    // One line per entry, so a change shows as one line.
    let mut out = String::new();
    let Value::Map(m) = without(&d, &["match", "confirmed", "source"]) else { panic!("{d:?}") };
    // Each table's long `used_when` text moved verbatim to `notes` (the UI shows a short line);
    // the golden is compared with the notes in `used_when`'s place.
    let m: Vec<(String, Value)> = m.into_iter().map(|(k, v)| if k == "tables" { (k, notes_as_used_when(&v)) } else { (k, v) }).collect();
    for (k, v) in m {
        match v {
            Value::List(l) => l.iter().for_each(|e| out += &format!("{k} {e:?}\n")),
            v => out += &format!("{k} {v:?}\n"),
        }
    }
    golden("a9l-definition.txt", &out);
}

/// G3: the module's readings after a fixed engine run, and the plant's curve helpers over a
/// fixed grid.
#[test]
fn plant_and_readings_match_the_golden() {
    let Some(rom) = common::required(A9L) else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    e.ctl.rpm = 1500.0;
    e.ctl.throttle = 0.2;
    e.set_mode(EngineMode::Crank);
    harness::run_seconds(&mut cpu, &mut e, 12.0);
    let mut out = format!("readings {:?}\n", common::readings(&cpu));
    let therm: Vec<u16> = (-120..=600).map(|h| common::gufb_ref().engine().thermistor_counts(h as f64 * 0.5)).collect();
    out += &format!("thermistor_counts {therm:?}\n");
    let maf: Vec<u16> = (0..=1100).map(|i| common::gufb_ref().engine().maf_counts(i as f64 * 2.7)).collect();
    out += &format!("maf_counts {maf:?}\n");
    let dead: Vec<f64> = (0..=400).map(|i| common::gufb_ref().engine().injector_dead_time(i as f64 * 0.05)).collect();
    out += &format!("injector_dead_time {dead:?}\n");
    golden("a9l-readings.txt", &out);
}

/// G4: the engine configuration and the A9L I/O map. The `ledger` field the migration adds to
/// `EngineConfig` is cut out before comparing. Since EEC-V V4b the car comes from GUFB's vehicle
/// file: its values are written back in the old fields' places and form, so the golden proves the
/// file gives the plant exactly the numbers it had.
#[test]
fn engine_config_matches_the_golden() {
    let c = common::engine_config();
    let v = c.vehicle.clone().expect("GUFB links its Mustang");
    let mut cfg = format!("{c:?}");
    if let Some(i) = cfg.find("ledger: LedgerRef(") {
        let end = cfg[i..].find("), ").map_or(cfg.len(), |j| i + j + 3);
        cfg.replace_range(i..end, "");
    }
    let i = cfg.find(", vehicle: Some(").expect("the vehicle field");
    cfg.truncate(i);
    let gears: [f64; 5] = v.gears.clone().try_into().expect("five gears");
    cfg += &format!(", gears: {gears:?}, final_drive: {:?}, wheel_radius_m: {:?}, mass_kg: {:?}, cda: {:?}, crr: {:?} }}", v.final_drive, v.wheel_radius_m, v.mass_kg, v.cda_m2, v.crr);
    let at = cfg.find("baro_kpa: ").expect("baro");
    cfg.insert_str(at, &format!("vss_mph_per_hz: {:?}, ", v.vss_mph_per_hz().expect("a VSS scale")));
    assert_eq!(v.driveline_efficiency, 0.92, "the old drive factor");
    golden("a9l-config.txt", &format!("{cfg}\n{:?}\n", common::gufb_ref().engine().io_map()));
}

// ------------------------------------------------------------------------------------ loading

use eec_emu::ledger::{Capability, Registry, StrategyLedger};

/// L1: the repository's ledger folder loads with no refusal (shown here in full), and GUFB
/// declares exactly the §4.12 capabilities. Nothing is compiled in: GUFB is read from its file.
#[test]
fn repo_library_loads() {
    let reg = Registry::load_dir(&common::corpus()).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    let g = reg.by_key(common::gufb_key()).expect("the GUFB ledger");
    assert_eq!(g.source, common::corpus().join("GUFB/ledger.toml").display().to_string());
    assert_eq!(g.origin, eec_emu::ledger::Origin::Library);
    let names: Vec<&str> = g.profile.capabilities.iter().map(|c| c.name()).collect();
    assert_eq!(names, ["definition", "cal", "labels", "faults", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"]);
    // Every capability but dcl (GUFB has no DCL code: dcl-by-strategy.md §1) and the EEC-V ones.
    for c in Capability::ALL {
        assert_eq!(g.profile.has(c), !matches!(c, Capability::Dcl | Capability::Pats | Capability::Obd | Capability::Hlos | Capability::Scan), "{c}");
    }
}

fn gufb() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(common::gufb_key()).unwrap()
}

fn engine_profile() -> &'static eec_emu::ledger::EngineProfile {
    gufb().profile.engine.as_ref().unwrap()
}

// --------------------------------------------------- equivalence with the frozen hand-written Rust

/// The hand-written A9L Rust that the ledger replaced (`src/engine.rs` and `src/harness.rs` on
/// `ecfc395`), frozen here as literals so the ledger is compared with the values and the code it
/// replaced, not with wrappers that now read the ledger itself.
mod frozen {
    use eec_emu::engine::DashboardReadings;
    use eec_emu::Cpu;

    pub const THERMISTOR: [(u8, i8); 10] = [(255, -20), (232, -20), (224, -5), (209, 10), (184, 23), (73, 67), (37, 90), (20, 111), (13, 127), (0, 127)];
    pub const MAF_CURVE: [(u16, u16); 27] = [
        (65535, 2637),
        (19530, 2637),
        (18199, 2195),
        (17109, 1881),
        (15917, 1577),
        (14516, 1260),
        (13742, 1097),
        (12898, 933),
        (11919, 768),
        (11035, 637),
        (10576, 576),
        (10035, 509),
        (9486, 449),
        (8823, 379),
        (8147, 316),
        (7741, 285),
        (7385, 260),
        (6926, 230),
        (6447, 197),
        (6013, 171),
        (5411, 141),
        (4841, 116),
        (4469, 103),
        (3621, 75),
        (3072, 59),
        (2339, 43),
        (0, 43),
    ];
    pub const INJ_OFFSET: [(u8, u8); 12] = [(255, 29), (224, 29), (208, 32), (192, 37), (176, 45), (160, 54), (144, 65), (128, 83), (112, 113), (96, 177), (88, 240), (0, 240)];

    pub fn thermistor_counts(temp_f: f64) -> u16 {
        let y = temp_f / 2.0;
        for w in THERMISTOR.windows(2) {
            let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
            if y1 > y0 && y >= y0 && y <= y1 {
                let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                return (x * 4.0 + 2.0).round().clamp(0.0, 1023.0) as u16;
            }
        }
        if y < THERMISTOR[1].1 as f64 { THERMISTOR[1].0 as u16 * 4 } else { THERMISTOR[8].0 as u16 * 4 }
    }

    pub fn maf_counts(units: f64) -> u16 {
        for w in MAF_CURVE.windows(2) {
            let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
            if y0 > y1 && units <= y0 && units >= y1 {
                let x = x1 + (units - y1) * (x0 - x1) / (y0 - y1);
                return (x / 20.0).round().clamp(0.0, 1023.0) as u16;
            }
        }
        if units < 43.0 { 117 } else { 977 }
    }

    pub fn injector_dead_time(vbat: f64) -> f64 {
        let x = (vbat * 16.0).clamp(0.0, 255.0);
        for w in INJ_OFFSET.windows(2) {
            let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
            if x <= x0 && x >= x1 {
                return (y1 + (x - x1) * (y0 - y1) / (x0 - x1)) * 31.25e-6;
            }
        }
        240.0 * 31.25e-6
    }

    /// `DashboardReadings::read` as it was written by hand.
    pub fn readings(cpu: &Cpu) -> DashboardReadings {
        let b = &cpu.bus;
        let ra1 = b.peek8(0xA1);
        let r2e = b.peek8(0x2E);
        DashboardReadings {
            rpm: b.peek16(0xAE) as f64 / 4.0,
            cranking: ra1 & 0x80 != 0,
            underspeed: ra1 & 0x04 != 0,
            synced: r2e & 0x40 != 0,
            fuel_in_sync: r2e & 0x80 != 0,
            ect_f: b.peek8(0xB0) as i8 as f64 * 2.0,
            act_f: b.peek8(0xB1) as i8 as f64 * 2.0,
            vbat: b.peek8(0x211) as f64 / 16.0,
            bp_inhg: b.peek8(0x1FE) as f64 / 8.0,
            maf: b.peek16(0x250),
            spark_adv: b.peek16(0x29A) as i16 as f64 / 4.0,
            pw_ms: (2.0 * b.peek16(0x206) as f64 + b.peek16(0x18E) as f64) * 2.4e-3,
            lambse1: b.peek16(0x20A) as f64 / 32768.0,
            closed_loop: b.peek8(0x210) != 0,
            load: b.peek16(0x25C) as f64 / 32768.0,
            lugtmr: Some(b.peek8(0x145)),
            map_inhg: None,
            boost_duty: None,
        }
    }

    /// The hand-written `BenchPlant` OCC model: 0x100 + 0x30 per ON output among LSO b7, LSO b2,
    /// BIDI b1 and external port 0x092F b1 and b2.
    pub fn occ(cpu: &Cpu) -> u16 {
        let lso = cpu.bus.periph.lso;
        let bidi = cpu.bus.periph.bidir_out;
        let ext = cpu.bus.peek8(0x092F);
        let n = ((lso >> 7) & 1) + ((lso >> 2) & 1) + ((bidi >> 1) & 1) + ((ext >> 1) & 1) + ((ext >> 2) & 1);
        0x100 + 0x30 * n as u16
    }

    /// The hand-written fuel-pump monitor: port 0x0930 bit 2 follows LSO b7.
    pub fn fpm(cpu: &Cpu) -> u8 {
        ((cpu.bus.periph.lso >> 7) & 1) << 2
    }
}

/// The definition from the ledger, one `{:?}` line per table and function plus its name,
/// strategies and reference names, equals the golden written from the hand-written
/// `tables::a9l()` (every field, scales bit for bit through `{:?}`), apart from `source`. Each
/// table's `used_when` is now a short line for the UI; the hand-written text moved verbatim to
/// its `notes`, so the golden is compared with the notes in `used_when`'s place.
#[test]
fn definition_equals_the_frozen_rust() {
    let got = gufb().definition.clone().unwrap();
    assert_eq!(got.source, gufb().source);
    let mut out = format!("name {:?}\nstrategies {:?}\nreferences {:?}\n", got.name, got.strategies, got.references.iter().map(|r| (&r.name, r.key)).collect::<Vec<_>>());
    for t in &got.tables {
        assert!(!t.notes.is_empty() && t.used_when.len() < t.notes.len(), "{}: a short used_when, the long text in notes", t.name);
        assert_eq!(t.bank, None, "{}: GUFB is 8061 code", t.name);
        let frozen = eec_emu::tables::TableDef { used_when: t.notes.clone(), notes: String::new(), ..t.clone() };
        let line = format!("table {frozen:?}\n");
        // The bank (EEC-V V3a) is None on every 8061 entry; the golden predates it.
        out += &line.replacen(", notes: \"\"", "", 1).replacen(" bank: None,", "", 1);
    }
    for f in &got.functions {
        assert_eq!(f.bank, None, "{}: GUFB is 8061 code", f.name);
        out += &format!("function {f:?}\n").replacen(" bank: None,", "", 1);
    }
    golden("a9l-definition-rust.txt", &out);
    assert_eq!(got.references, vec![common::gufb_signature()]);
}

/// The short `used_when` line of each table, which the UI shows under the table's title, is
/// pinned as written (the long text is pinned through `notes` above).
#[test]
fn used_when_lines_are_pinned() {
    let got = gufb().definition.clone().unwrap();
    let out: String = got.tables.iter().map(|t| format!("{} | {}\n", t.name, t.used_when)).collect();
    golden("a9l-used-when.txt", &out);
}

/// Pins, I/O map, ignition scalars, KAM range, bench values and the self-test lines from the
/// ledger equal the hand-written Rust constants they replaced (frozen here as literals).
#[test]
fn pins_and_constants_equal_the_frozen_rust() {
    let l = gufb();
    let e = engine_profile();
    // engine::pins on ecfc395.
    assert_eq!((e.pip_hsi, e.bp_hsi, e.vss_hsi, e.idm_hsi), (0, Some(2), Some(6), 7));
    assert_eq!(e.driven_hsi, 1 << 0 | 1 << 2 | 1 << 6 | 1 << 7);
    assert_eq!(e.spark_hso, 5);
    assert_eq!(e.inj_hso, [6, 7, 0, 1, 4, 2, 3, 8]);
    let a = e.ad;
    // TAR and SCCS are optional in the format (EDIS E4 S6); GUFB names both.
    // VCAL, VPWR and EVP are optional since the RUTH engine profile (EEC-V); the sensors are
    // A/D channels or converter channels, GUFB's all A/D.
    use eec_emu::ledger::AnalogIn::Ad;
    assert_eq!([a.tar, a.vcal, a.sccs, a.nds, a.evp], [Some(0x0), Some(0x1), Some(0x4), Some(0xA), Some(0xC)]);
    assert_eq!(a.vpwr, Some(eec_emu::ledger::AnalogIn::Ad(0x2)));
    assert_eq!([a.ego2.unwrap(), a.maf, a.tp, a.ect, a.act, a.ego1], [Ad(0x5), Ad(0x6), Ad(0x7), Ad(0x8), Ad(0x9), Ad(0xB)]);
    assert_eq!((e.driven_ad, e.driven_ext), (0x1FFF, 0));
    // ISC is a pin since EDIS E4 S6 (an LSO bit or an HSO channel); GUFB's is LSO 3.
    assert_eq!((e.evr, e.isc), (Some(eec_emu::ledger::Pin::Lso(2)), eec_emu::ledger::Pin::Lso(3)));
    // engine.rs:1162 read AM1 and AM2 as BIDI bits 3 and 4 (pins since EDIS E4 S6).
    assert_eq!((e.am1, e.am2), (Some(eec_emu::ledger::Pin::Bidi(3)), Some(eec_emu::ledger::Pin::Bidi(4))));
    assert_eq!(e.inj_cylinders, None);
    // IoMap::a9l(): the V8's fuel banks (EngineGeometry::standard(8, 4.94).bank_of).
    let io = e.io_map();
    assert_eq!((io.pip_hsi, io.idm_hsi, io.spark_hso), (0, 7, 5));
    assert_eq!(io.inj_hso, [6, 7, 0, 1, 4, 2, 3, 8]);
    assert_eq!(io.inj_bank, eec_emu::ignition::EngineGeometry::standard(8, 4.94).unwrap().bank_of);
    assert_eq!(io.inj_bank, [0, 0, 0, 0, 1, 1, 1, 1]);
    assert_eq!(e.pips_per_rev, 4);
    // Plant inputs: engine.rs drive_inputs literals and EngineConfig defaults.
    let i = &e.inputs;
    assert_eq!((i.tar_counts, i.vcal_counts, i.sccs_counts, i.nds_neutral_counts, i.nds_in_gear_counts), (Some(700), Some(512), Some(690), Some(704), Some(980)));
    assert_eq!(i.maf_zero_flow_counts, 117);
    assert_eq!(i.vpwr_volts_per_count.unwrap().to_bits(), 0.02737f64.to_bits());
    assert_eq!(i.maf_vcal_ratio.unwrap() / i.vcal_counts.unwrap() as f64, 20.0);
    assert!(i.ego_inverted);
    assert_eq!(l.function_for_role("maf.curve").unwrap().def.y_scale.to_bits(), 0.3168f64.to_bits());
    // Ignition: engine::a9l_cal.
    assert_eq!(e.ignition.output, "spout");
    // The selector is optional in the format (S2), so it is an Option; GUFB's takes EDIS from 1.
    let sel = e.ignition.selector.as_ref().unwrap();
    assert_eq!((sel.addr, e.ignition.pips_per_cycle.addr, e.ignition.edis_from), (Some(0x9449), Some(0x9E61), Some(1)));
    assert_eq!((sel.name.as_str(), e.ignition.pips_per_cycle.name.as_str()), ("Hphidres", "PIPsC"));
    assert_eq!((sel.width, e.ignition.pips_per_cycle.width), (Some(eec_emu::tables::Width::Byte), Some(eec_emu::tables::Width::Byte)));
    // KAM: harness::A9L_KAM.
    assert_eq!(l.profile.key_cycle.as_ref().unwrap().kam.ranges(), [0x0700..=0x07FF]);
    // Bench: harness::a9l_pins::BP, A9L_BP_HALF_PERIOD, A9L_KOEO_AD, BenchPlant ports.
    let b = l.profile.bench.as_ref().unwrap();
    assert_eq!(b.bp, Some(eec_emu::ledger::BenchBp { hsi: 2, half_period_states: 15_700 }));
    assert_eq!(b.koeo_ad, [(Ad(0x7), 0x0B0), (Ad(0xA), 0x2C0), (Ad(0xC), 0x060)]);
    let occ = b.occ.as_ref().expect("GUFB's OCC");
    assert_eq!(occ.ad, 3);
    assert_eq!(b.fpm.as_ref().map(|f| f.line), Some(eec_emu::ledger::FpmLine::Port { addr: 0x0930, bit: 2 }));
    assert_eq!(occ.outputs.iter().filter_map(|p| if let eec_emu::ledger::Pin::PortOut { addr, .. } = p { Some(*addr) } else { None }).collect::<Vec<_>>(), [0x092F; 2]);
    // Self-test: STO is LSO bit 5 (session.rs A9L_STO_BIT), STI is HSI 3 (a9l_pins::STI_GROUNDED
    // = 0xF7), the lamp is the STO line (ui labels mil_bit).
    let st = l.profile.self_test.as_ref().unwrap();
    assert_eq!(st.sto_lso(), Some(5));
    assert_eq!(st.fast_digit_order, [1, 2, 3]);
    assert_eq!(!(1u8 << st.sti_hsi().unwrap()), 0xF7);
    assert_eq!(st.mil_bit, Some(5));
}

/// The plant curves are the frozen constants' pairs, read with the widths, signs and scales the
/// hand-written definition gave those functions.
#[test]
fn plant_curves_equal_the_frozen_constants() {
    use eec_emu::tables::Width::{Byte, Word};
    let e = engine_profile();
    assert_eq!(e.maf.raw, frozen::MAF_CURVE.to_vec());
    assert_eq!(e.thermistor.raw.iter().map(|&(x, y)| (x as u8, y as u8 as i8)).collect::<Vec<_>>(), frozen::THERMISTOR.to_vec());
    let dead = e.dead_time.as_ref().expect("GUFB's dead time");
    assert_eq!(dead.raw.iter().map(|&(x, y)| (x as u8, y as u8)).collect::<Vec<_>>(), frozen::INJ_OFFSET.to_vec());
    // (address, width, x signed, y signed, x scale, y scale) of tables::a9l() on ecfc395.
    let want = [(&e.maf, 0x8DE2, Word, false, false, 1.0 / 4096.0, 0.3168), (&e.thermistor, 0x8DB0, Byte, false, true, 4.0, 2.0), (dead, 0x9B30, Byte, false, false, 1.0 / 16.0, 0.03125)];
    for (c, addr, w, xs, ys, xk, yk) in want {
        assert_eq!((c.addr, c.width, c.x_signed, c.y_signed), (addr, w, xs, ys), "0x{addr:04X}");
        assert_eq!((c.x_scale.to_bits(), c.y_scale.to_bits()), (f64::to_bits(xk), f64::to_bits(yk)), "0x{addr:04X}");
    }
    // The dead time is in ms (0.03125 ms = 31.25 µs).
    assert_eq!(dead.y_scale * dead.y_si_factor, 31.25e-6);
}

/// The curve helpers over the profile give exactly what the frozen engine.rs functions give, over
/// dense grids.
#[test]
fn plant_curve_helpers_equal_the_frozen_rust() {
    let e = engine_profile();
    for i in -2000..=7000 {
        let t = i as f64 * 0.05;
        assert_eq!(e.thermistor_counts(t), frozen::thermistor_counts(t), "thermistor at {t} °F");
    }
    for i in -100..=40_000 {
        let u = i as f64 * 0.0731;
        assert_eq!(e.maf_counts(u), frozen::maf_counts(u), "maf at {u}");
    }
    for i in -200..=6000 {
        let v = i as f64 * 0.0049;
        assert_eq!(e.injector_dead_time(v).to_bits(), frozen::injector_dead_time(v).to_bits(), "dead time at {v} V");
    }
}

/// A Cpu with the A9L image (or `None` without the corpus).
fn a9l_cpu() -> Option<eec_emu::Cpu> {
    common::required(A9L).map(|rom| machine_with_rom(&rom).unwrap())
}

/// Fills RAM 0x0010-0x07FF from a deterministic generator.
fn fill_ram(cpu: &mut eec_emu::Cpu, seed: u64) {
    let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    for a in 0x0010..0x0800usize {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        cpu.bus.mem[a] = (x >> 33) as u8;
    }
}

/// The dashboard readings through the ledger equal the frozen
/// hand-written `DashboardReadings::read` on many RAM patterns (signs, flags and sums exercised).
#[test]
fn readings_equal_the_frozen_rust() {
    let Some(mut cpu) = a9l_cpu() else { return };
    let d = gufb().profile.dashboard.as_ref().unwrap();
    for seed in 0..300u64 {
        match seed {
            0 => (0x10..0x800).for_each(|a| cpu.bus.mem[a] = 0),
            1 => (0x10..0x800).for_each(|a| cpu.bus.mem[a] = 0xFF),
            2 => (0x10..0x800).for_each(|a| cpu.bus.mem[a] = 0x80),
            3 => (0x10..0x800).for_each(|a| cpu.bus.mem[a] = 0x7F),
            s => fill_ram(&mut cpu, s),
        }
        let want = frozen::readings(&cpu);
        let got = DashboardReadings::read_with(d, None, &cpu);
        assert_eq!(format!("{got:?}"), format!("{want:?}"), "pattern {seed}");
        assert_eq!(got.pw_ms.to_bits(), want.pw_ms.to_bits());
        assert_eq!(got.lambse1.to_bits(), want.lambse1.to_bits());
    }
}

/// The bench models through the ledger, and `BenchPlant`, equal the frozen hand-written models for
/// every combination of the five outputs they count, and the KOEO inputs equal the frozen ones.
#[test]
fn bench_models_equal_the_frozen_rust() {
    use eec_emu::harness::InputModel;
    let Some(mut cpu) = a9l_cpu() else { return };
    let b = gufb().profile.bench.as_ref().unwrap();
    for n in 0..32u8 {
        let lso = (n & 1) << 7 | (n >> 1 & 1) << 2;
        let bidi = (n >> 2 & 1) << 1;
        let ext = (n >> 3 & 1) << 1 | (n >> 4 & 1) << 2;
        // Other bits set too, so a wrong bit shows.
        cpu.bus.periph.lso = (0x7B & !(1 << 2)) | lso;
        cpu.bus.periph.bidir_out = 0xE5 | bidi;
        cpu.bus.mem[0x092F] = 0xF9 | ext;
        let (want_occ, want_fpm) = (frozen::occ(&cpu), frozen::fpm(&cpu));
        assert_eq!(b.occ.as_ref().unwrap().counts(&cpu), want_occ, "outputs {n:05b}");
        assert_eq!(b.fpm_port_value(&cpu), want_fpm, "outputs {n:05b}");
        cpu.bus.periph.ad_inputs[3] = 0;
        common::bench().update(&mut cpu);
        assert_eq!(cpu.bus.periph.ad_inputs[3], want_occ, "outputs {n:05b}");
        assert_eq!(cpu.bus.peek8(0x0930), want_fpm, "outputs {n:05b}");
        assert_eq!(common::bench().owned_ad(), 1 << 3);
    }
    // a9l_koeo_inputs: STI grounded (HSI3 low), BP 159 Hz on HSI2, TP 176, NDS 704, EVP 96.
    let Some(mut got) = a9l_cpu() else { return };
    common::koeo_inputs(&mut got);
    let p = &got.bus.periph;
    assert_eq!(p.hsi_pins(), 0xF7);
    assert_eq!(p.hsi_square_wave(2), 15_700);
    for (ch, v) in [(0x7, 0x0B0), (0xA, 0x2C0), (0xC, 0x060)] {
        assert_eq!(p.ad_inputs[ch], v, "A/D {ch}");
    }
}

/// The phase roles name the addresses, bits and widths of `ignition-switch.md` §3.2 (the plan's
/// table is the reference). The nine closed-loop inputs that were roles (qclol, qtpclol, hspflg,
/// ldflg, hltmr, hltmr_off, ol_time, ppctr, pipnum) moved into `[phase] chain`, in the ROM's
/// test order (ignition-switch build plan D2); their addresses and bits are checked there,
/// unchanged, with the chain's two new scalars.
#[test]
fn phase_flags_match_the_plan() {
    use eec_emu::ledger::{ChainGuard, ChainOperand, ChainSpecTest, RamLoc};
    use eec_emu::tables::Width::{Byte, Word};
    let l = gufb();
    let ph = l.profile.phase.as_ref().unwrap();
    // (role, address, bit or None, width or None)
    let want: [(&str, u16, Option<u8>, Option<eec_emu::tables::Width>); 30] = [
        ("cranking", 0x00A1, Some(7), None),
        ("underspeed", 0x00A1, Some(2), None),
        ("rpmx4", 0x00AE, None, Some(Word)),
        ("putmr", 0x0134, None, Some(Word)),
        ("tkyon2", 0x9482, None, Some(Word)),
        ("tslpip", 0x013E, None, Some(Word)),
        ("pump_timeout", 0x50F6, None, Some(Word)),
        ("pump", 0x0046, Some(7), None),
        ("vpiptm", 0x8ED6, None, Some(Word)),
        ("apt", 0x00D0, None, Some(Byte)),
        ("wot", 0x0024, Some(0), None),
        ("atmr1", 0x00C8, None, Some(Byte)),
        ("atmr2", 0x00C9, None, Some(Byte)),
        ("tcstrt", 0x00AD, None, Some(Byte)),
        ("clflg", 0x0210, None, Some(Byte)),
        ("olflg", 0x00EE, Some(2), None),
        ("wrmego", 0x00EF, Some(2), None),
        ("egosss", 0x02A4, None, Some(Byte)),
        ("egocl1", 0x9A98, None, Some(Byte)),
        ("chkair", 0x0025, Some(6), None),
        ("cthigh", 0x9E5E, None, Some(Byte)),
        ("ctlow", 0x9E5F, None, Some(Byte)),
        ("cl_timers", 0x9A8C, None, Some(Byte)),
        ("fn018", 0x8C90, None, Some(Byte)),
        ("startup_table", 0x9C40, None, None),
        ("iscflg", 0x0157, None, Some(Byte)),
        ("fmem", 0x00C5, None, Some(Byte)),
        ("warm_up", 0x0025, Some(1), None),
        ("kam_error", 0x0028, Some(7), None),
        ("ectcnt", 0x0265, None, Some(Byte)),
    ];
    assert_eq!(ph.roles.len(), want.len());
    for (role, addr, bit, width) in want {
        let t = ph.get(role).unwrap_or_else(|| panic!("no phase role {role}"));
        let (kind, id) = t.split_once('.').unwrap();
        let got: (u16, Option<u8>, Option<eec_emu::tables::Width>) = match kind {
            "ram" => match &l.ram(id).unwrap().loc {
                RamLoc::Bit { addr, bit } => (*addr, Some(*bit), None),
                RamLoc::Value { addr, width, .. } => (*addr, None, Some(*width)),
                RamLoc::Sum(_) => panic!("{role} is a sum"),
            },
            "scalar" => {
                let s = l.scalar(id).unwrap();
                (s.addr.unwrap(), None, s.width)
            }
            "function" => {
                let f = l.function(id).unwrap();
                (f.def.addr, None, Some(f.def.width))
            }
            "table" => (l.table(id).unwrap().def.addr, None, None),
            k => panic!("{role}: kind {k}"),
        };
        assert_eq!(got, (addr, bit, width), "{role} ({t})");
    }
    // The chain: the ROM's order (A9L_lst.txt 4267-42a0), each entry where it was as a role.
    let loc = |id: &str| -> (u16, Option<u8>, Option<eec_emu::tables::Width>) {
        match id.split_once('.').unwrap() {
            ("ram", id) => match &l.ram(id).unwrap_or_else(|| panic!("no ram.{id}")).loc {
                RamLoc::Bit { addr, bit } => (*addr, Some(*bit), None),
                RamLoc::Value { addr, width, .. } => (*addr, None, Some(*width)),
                RamLoc::Sum(_) => panic!("{id} is a sum"),
            },
            ("scalar", id) => {
                let s = l.scalar(id).unwrap_or_else(|| panic!("no scalar.{id}"));
                (s.addr.unwrap(), None, s.width)
            }
            (k, _) => panic!("kind {k}"),
        }
    };
    let bit = |a: u16, b: u8| (a, Some(b), None);
    let byte = |a: u16| (a, None, Some(Byte));
    let reasons: Vec<&str> = ph.chain.iter().map(|c| c.reason).collect();
    assert_eq!(reasons, ["low_load", "throttle", "warm_up", "pips", "air", "limiter", "lugging", "closed_throttle", "economy", "high_load"]);
    let entry = |o: &ChainOperand| match o {
        ChainOperand::Entry(e) => loc(e),
        ChainOperand::Int(n) => panic!("operand {n}"),
    };
    let bit_of = |t: &ChainSpecTest| match t {
        ChainSpecTest::Need(e) => (true, loc(e)),
        ChainSpecTest::Clear(e) => (false, loc(e)),
        t => panic!("{t:?}"),
    };
    let cmp_of = |t: &ChainSpecTest| match t {
        ChainSpecTest::Cmp { a, cmp, b } => (entry(a), *cmp, b.clone()),
        t => panic!("{t:?}"),
    };
    let c = &ph.chain;
    assert_eq!(bit_of(&c[0].test), (true, bit(0x00EE, 3)), "qclol");
    assert_eq!(bit_of(&c[1].test), (true, bit(0x0029, 2)), "qtpclol");
    assert_eq!(bit_of(&c[2].test), (true, bit(0x00EF, 2)), "wrmego");
    let (a, cmp, b) = cmp_of(&c[3].test);
    assert_eq!((a, cmp, entry(&b)), (byte(0x00B3), "eq", byte(0x9AD1)), "ppctr = pipnum");
    assert_eq!(bit_of(&c[4].test), (true, bit(0x0025, 6)), "chkair");
    assert_eq!(bit_of(&c[5].test), (false, bit(0x00E7, 2)), "hspflg");
    assert_eq!(bit_of(&c[6].test), (false, bit(0x00E9, 1)), "ldflg");
    assert_eq!(c[7].guard, Some(ChainGuard::When("ram.apt_b0".into())));
    assert_eq!(loc("ram.apt_b0"), bit(0x00D0, 0));
    let (a, cmp, b) = cmp_of(&c[7].test);
    assert_eq!((a, cmp, entry(&b)), (byte(0x0144), "le", byte(0x9048)), "ctntmr <= niold");
    assert_eq!(c[8].guard, Some(ChainGuard::When("ram.mfa_on".into())));
    assert_eq!(loc("ram.mfa_on"), bit(0x00EC, 0));
    let (a, cmp, b) = cmp_of(&c[8].test);
    assert_eq!((a, cmp, b), (byte(0x8FDD), "eq", ChainOperand::Int(0)), "mfasw = 0");
    assert_eq!(c[9].guard, Some(ChainGuard::Unless("ram.hltmr_off".into())));
    assert_eq!(loc("ram.hltmr_off"), bit(0x0029, 0));
    let (a, cmp, b) = cmp_of(&c[9].test);
    assert_eq!((a, cmp, entry(&b)), (byte(0x014C), "le", byte(0x9AA0)), "hltmr <= ol_time");
    assert!(c[..7].iter().all(|i| i.guard.is_none()));
    // The two new scalars (listing lines 12508 and 12414).
    for (id, addr, reference) in [("niold", 0x9048, 0xFF), ("mfasw", 0x8FDD, 1)] {
        let s = l.scalar(id).unwrap();
        assert_eq!((s.addr, s.width, s.signed, s.reference.as_deref()), (Some(addr), Some(Byte), false, Some(&[reference][..])), "{id}");
    }
    // Shared with the readings: one entry each.
    assert_eq!(ph.get("clflg"), Some("ram.clflg"));
    assert_eq!(ph.get("startup_table"), Some("table.startup_enrichment"));
    // The stoichiometric constant and the code table (no Rust consumer yet).
    let stoich = l.scalar("stoich").unwrap();
    assert_eq!((stoich.value, stoich.raw), (Some(14.64), Some(0x117C)));
    // 0x117C = 2^16 / 14.64, truncated (a9l-tables-and-idle.md:40).
    assert_eq!((65536.0 / 14.64f64) as i64, 0x117C);
    let ct = l.profile.self_test.as_ref().unwrap().code_table.as_ref().unwrap();
    assert_eq!((ct.addr, ct.count), (Some(0x7143), 40));
}

/// The old Rust stub of `defs::A9L_LEDGER` (`src/defs.rs` at ecfc395), frozen here so the
/// ledger's `cal:` curves can be compared with it after the stub was deleted.
mod old_stub {
    use eec_emu::defs::{Axes, Ledger, LedgerCurve, Width};
    pub fn ledger() -> Ledger<'static> {
        Ledger { catch: "A9L", strategy: "GUFB", curves: CURVES.to_vec() }
    }
    static CURVES: [LedgerCurve<'static>; 5] = [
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
}

fn defs_set() -> eec_emu::defs::DefSet {
    eec_emu::defs::DefSet::load_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions")).unwrap_or_else(|r| panic!("{r}"))
}

/// Points in SI, X ascending, as the build resolves them.
fn si_points(c: &eec_emu::defs::LedgerCurve) -> (Vec<f64>, Vec<f64>) {
    let (x, y) = c.points();
    let (_, kx, ox) = eec_emu::defs::unit_si(c.x_unit).unwrap();
    let (_, ky, oy) = eec_emu::defs::unit_si(c.y_unit).unwrap();
    (x.iter().map(|v| v * kx + ox).collect(), y.iter().map(|v| v * ky + oy).collect())
}

/// The `cal:` curves from the ledger are the old stub's: the same curves, roles, axes, raw
/// pairs and scaled values in SI. The injector offset's unit moved from 31.25 µs to 0.03125 ms,
/// the same quantity: its SI values may differ by one rounding. The `a9l-stock` build resolves
/// to the same hardware curves.
#[test]
fn cal_curves_equal_the_old_stub() {
    let a9l_ledger = common::gufb_cal();
    let (old, new) = (&old_stub::ledger(), &a9l_ledger);
    assert_eq!((new.catch, new.strategy), (old.catch, old.strategy));
    assert_eq!(new.curves.len(), old.curves.len());
    for o in &old.curves {
        let n = new.curve_at(o.addr).unwrap_or_else(|| panic!("no curve at 0x{:04X}", o.addr));
        assert_eq!((n.role, n.axes, n.width, n.y_signed, n.raw), (o.role, o.axes, o.width, o.y_signed, o.raw), "0x{:04X}", o.addr);
        assert_eq!(n.x_scale.to_bits(), o.x_scale.to_bits(), "0x{:04X}", o.addr);
        let ((ox, oy), (nx, ny)) = (si_points(o), si_points(n));
        assert_eq!(nx, ox, "0x{:04X} x", o.addr);
        if o.addr == 0x9B30 {
            for (a, b) in ny.iter().zip(&oy) {
                assert!((a - b).abs() <= 1e-15, "dead time {a} vs {b}");
            }
        } else {
            assert_eq!(ny, oy, "0x{:04X} y", o.addr);
        }
    }
    let (o, n) = (defs_set().build("a9l-stock", &[&old_stub::ledger()]).unwrap(), defs_set().build("a9l-stock", &[&a9l_ledger]).unwrap());
    let (oh, nh) = (&o.hardware, &n.hardware);
    for (name, a, b) in [("maf", &oh.maf, &nh.maf), ("idle_air", &oh.idle_air, &nh.idle_air), ("bp", &oh.bp, &nh.bp), ("thermistor", &oh.thermistor, &nh.thermistor)] {
        assert_eq!(a, b, "{name}");
    }
    let (a, b) = (&oh.injector_dead_time, &nh.injector_dead_time);
    assert_eq!((&a.origin, &a.x_unit, &a.y_unit, &a.x), (&b.origin, &b.x_unit, &b.y_unit, &b.x));
    for (p, q) in a.y.iter().zip(&b.y) {
        assert!((p - q).abs() <= 1e-15, "dead time {p} vs {q}");
    }
}

/// D1: `cal:` resolves through the registry's views exactly as through GUFB's view alone, and a
/// build naming the wrong strategy for the catch code is refused on `strategy`. The library's cal
/// ledgers are VET1's, T4J1's and ANTI's (their engine profiles), ANY1's (EDIS E4 S1), the BOA's
/// two (GTAS4 and 7af4e252, ported from ANY1) and GUFB's, in registry order; none but GUFB's
/// changes an A9L build.
#[test]
fn cal_resolves_through_the_registry() {
    let views = common::library().cal_ledgers();
    assert_eq!(views.iter().map(|v| v.strategy).collect::<Vec<_>>(), ["50a1cbf8", "58665f2f", "7af4e252", "ABAR0", "CZAW0-e708e5b1", "GHAJ0", "GTAS4", "GUFB"], "the ledgers that declare cal");
    let refs: Vec<&eec_emu::defs::Ledger> = views.iter().collect();
    let a = defs_set().build("a9l-stock", &refs).unwrap();
    let b = defs_set().build("a9l-stock", &[&common::gufb_cal()]).unwrap();
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    let mut s = defs_set();
    let rel = "builds/a9l-stock.toml";
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions").join(rel)).unwrap();
    s.add_str(&text.replace("strategy = \"GUFB/A9L\"", "strategy = \"GUFX/A9L\""), rel).unwrap();
    let r = s.build("a9l-stock", &refs).unwrap_err();
    assert_eq!(r.fields(), vec!["strategy"], "{r}");
    assert!(r.problems[0].reason.contains("the ledger for A9L is strategy GUFB, not GUFX"), "{r}");
}

/// C1: the conflicts are exactly the known ones (§11): the three of 4a, and the XDF or listing
/// disagreements the A9L definition traces recorded (§11 item 4).
#[test]
fn gufb_conflicts_are_the_known_three() {
    let mut paths: Vec<&str> = gufb().conflicts.iter().map(|c| c.0.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "function.ac_wot_cutout", "function.accel_tp", "function.drive_engage_fuel", "function.dwell_high_temp", "function.dwell_low_temp", "function.hs_fuel_mult",
            "function.hs_spark_retard", "function.inj_breakpoint", "function.isc_duty_load", "function.isc_gain_rpm", "function.isc_row_atmr3", "function.isc_update_passes",
            "function.knock_advance_rate", "function.knock_retard_step", "function.lammul_step_time", "function.purge_duty_am", "function.tar_scale", "function.tp_maf_scale",
            "ram.ectcnt", "ram.fmem", "scalar.ttnov", "signal.am1", "signal.am1_port", "signal.am2", "signal.am2_port", "table.egr_alt", "table.egr_mfa", "table.egr_sea",
            "table.fuel_mfa", "table.hego_delay", "table.tf_surface_fuel"
        ]
    );
}

/// S1: `code.sig` decodes, and its key and name are the ledger's.
#[test]
fn signature_matches_ledger_identity() {
    let l = gufb();
    let sig = eec_emu::identity::CodeSignature::from_bytes(common::gufb_sig()).expect("code.sig decodes");
    assert_eq!(sig.key, l.key);
    assert_eq!(sig.name, l.strategy);
    assert_eq!(sig, common::gufb_signature());
}

/// The JSON form is the file: every top-level section and entry in file order, addresses and
/// `"a/b"` scales as written.
#[test]
fn file_value_is_the_tree() {
    let l = gufb();
    let v = l.file_value();
    let Value::Map(top) = &v else { panic!() };
    let keys: Vec<&str> = top.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            "schema", "identity", "members", "sources", "application", "features", "catalogue", "axis", "table", "function", "scalar", "flag", "ram", "relation", "signals", "profile", "readings", "self_test",
            "bench", "plant", "phase", "codes", "checksum"
        ]
    );
    let table = v.get("table").unwrap();
    let Value::Map(tables) = table else { panic!() };
    assert_eq!(tables.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), l.tables.iter().map(|t| t.id.as_str()).collect::<Vec<_>>());
    let ol = table.get("ol_lambda").unwrap();
    assert_eq!(ol.get("addr"), Some(&Value::Str("0x9BF0".into())));
    assert_eq!(ol.get("scale"), Some(&Value::Str("1/128".into())));
    assert_eq!(table.get("spark_base").unwrap().get("scale"), Some(&Value::Num(0.25)));
    assert_eq!(v.get("relation").and_then(|r| r.get("lom_blend")).and_then(|r| r.get("full")), Some(&Value::Int(32)));
    let maf = v.get("function").and_then(|f| f.get("maf")).and_then(|f| f.get("reference")).unwrap();
    assert_eq!(maf.as_list().map(|l| l.len()), Some(27));
    // Booleans stay booleans: a Form B field's v, an entry key, a member key.
    let ego = v.get("plant").and_then(|p| p.get("inputs")).and_then(|i| i.get("ego_inverted")).unwrap();
    assert_eq!(ego.get("v"), Some(&Value::Bool(true)));
    assert_eq!(v.get("function").and_then(|f| f.get("ct_spark")).and_then(|f| f.get("y_signed")), Some(&Value::Bool(true)));
    assert_eq!(v.get("function").and_then(|f| f.get("wot_spark")).and_then(|f| f.get("y_signed")), Some(&Value::Bool(false)));
    assert_eq!(v.get("members").and_then(|m| m.get("openeec-a9l")).and_then(|m| m.get("definition_checked")), Some(&Value::Bool(true)));
    let s = l.summary_value();
    assert_eq!(s.get("key"), Some(&Value::Str("v3-2c550ab8f545f046".into())));
    assert_eq!(s.get("file"), Some(&v));
    assert_eq!(s.get("capabilities").and_then(Value::as_list).map(|l| l.len()), Some(10));
}

// ------------------------------------------------------------------- reference data vs the ROM

/// SHA-256 (FIPS 180-4), for the member hashes.
fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// R1: every function `reference` is the reference image's bytes as `read_function` reads
/// them, every scalar `reference` is its bytes, and every member's size, hash, calibration id
/// and fingerprint are its image's.
#[test]
fn ledger_reference_data_matches_the_rom() {
    let Some(cpu) = a9l_cpu() else { return };
    let l = gufb();
    assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let rom_word = |a: u16, w: eec_emu::tables::Width| match w {
        eec_emu::tables::Width::Byte => cpu.bus.peek8(a) as u16,
        eec_emu::tables::Width::Word => cpu.bus.peek16(a),
    };
    for f in &l.functions {
        let Some(r) = &f.reference else { continue };
        let step = if f.def.width == eec_emu::tables::Width::Byte { 2 } else { 4 };
        let half = step / 2;
        let got: Vec<(u16, u16)> = (0..r.len() as u16).map(|i| (rom_word(f.def.addr + i * step, f.def.width), rom_word(f.def.addr + i * step + half, f.def.width))).collect();
        assert_eq!(&got, r, "function.{}", f.id);
        // And read_function stops exactly at the last pair.
        let rf = eec_emu::tables::read_function(&cpu.bus, f.def.addr, f.def.width, f.def.x_signed, f.def.y_signed);
        assert_eq!(rf.len(), r.len(), "function.{}: read_function reads {} pairs", f.id, rf.len());
    }
    for s in &l.scalars {
        let (Some(r), Some(a), Some(w)) = (&s.reference, s.addr, s.width) else { continue };
        let size = if w == eec_emu::tables::Width::Byte { 1 } else { 2 };
        let got: Vec<i64> = (0..s.count as u16).map(|i| rom_word(a + i * size, w) as i64).collect();
        assert_eq!(&got, r, "scalar.{}", s.id);
    }
    for m in &l.members {
        let rom = common::required(&common::member_path(&l.source, &m.image)).unwrap();
        assert_eq!(rom.len() as u64, m.size, "members.{}", m.id);
        if let Some(h) = &m.sha256 {
            assert_eq!(&sha256(&rom), h, "members.{}", m.id);
        }
        let c = machine_with_rom(&rom).unwrap();
        let id = eec_emu::identity::identify(&c.bus);
        assert_eq!(id.key(), l.key, "members.{}", m.id);
        assert_eq!(id.calibration.to_string(), m.calibration, "members.{}", m.id);
        assert_eq!(id.fingerprint.to_string(), m.fingerprint, "members.{}", m.id);
    }
}

/// Matching through the registry agrees with `tables::match_definition`: openeec A9L is
/// Verified to the GUFB ledger, A9L2 (a patched GUFB) is Related with nearest "GUFB", LA3 is
/// None.
#[test]
fn match_uses_the_registry() {
    use eec_emu::ledger::LedgerMatch;
    use eec_emu::tables::DefinitionMatch;
    let cases = [("GUFB/roms/A9L.bin", "verified"), ("e449c592/roms/A9L2_220405.bin", "related"), ("T23B/roms/openeec-la3-la3.bin", "none")];
    for (rel, want) in cases {
        let Some(rom) = common::required(rel) else { return };
        let cpu = machine_with_rom(&rom).unwrap();
        let map = eec_emu::identity::code_map(&cpu.bus);
        let id = eec_emu::identity::identify_with(&cpu.bus, &map);
        // GUFB alone: in the whole library A9L2 and LA3 verify to their own stubs.
        let got = common::gufb_only().match_image(&cpu.bus, &map, &id);
        let old = eec_emu::tables::match_definition(common::gufb_only(), &cpu.bus, &map, &id);
        match (want, &got, &old) {
            ("verified", LedgerMatch::Verified(l), DefinitionMatch::Verified(d)) => {
                assert_eq!(l.key, common::gufb_key());
                assert_eq!(l.definition.as_ref().unwrap().name, d.name);
            }
            ("related", LedgerMatch::Related { ledger, nearest, key, diff }, DefinitionMatch::Related { nearest: n2, key: k2, diff: d2, .. }) => {
                assert_eq!((ledger.strategy.as_str(), nearest.as_str(), key), ("GUFB", n2.as_str(), k2));
                assert_eq!(nearest, "GUFB");
                assert_eq!(format!("{diff:?}"), format!("{d2:?}"));
            }
            ("none", LedgerMatch::None, DefinitionMatch::None) => {}
            _ => panic!("{rel}: want {want}, got {got:?} / {}", old.describe()),
        }
    }
}

/// The engine drives the plant inputs the hand-written `EngineSim` drove (frozen as literals):
/// TAR 700, VCAL 512, SCCS 690, NDS 704 in neutral and 980 in gear, VPWR at vbat / 0.02737
/// counts, BP at 15,700 states per half period on HSI2, A/D 0-C plus OCC owned, and HSI 0, 2, 6
/// and 7 owned.
#[test]
fn plant_inputs_equal_what_the_engine_drove() {
    use eec_emu::harness::InputModel;
    let Some(mut cpu) = a9l_cpu() else { return };
    let mut e = common::engine();
    harness::run_seconds(&mut cpu, &mut e, 3.0);
    let ad = cpu.bus.periph.ad_inputs;
    assert_eq!((ad[0x0], ad[0x1], ad[0x4], ad[0xA]), (700, 512, 690, 704));
    assert_eq!(ad[0x2], (e.state.vbat / 0.02737).round().clamp(0.0, 1023.0) as u16, "vbat {}", e.state.vbat);
    assert_eq!(cpu.bus.periph.hsi_square_wave(2), 15_700);
    assert_eq!(e.owned_ad(), 0x1FFF | 1 << 3);
    assert_eq!(e.owned_hsi(), 0xC5);
    e.ctl.gear = 1;
    e.ctl.hold_rpm = true;
    harness::run_seconds(&mut cpu, &mut e, 0.05);
    assert_eq!(cpu.bus.periph.ad_inputs[0xA], 980);
    // VPWR over a range of battery voltages, so the volts per count is pinned.
    for k in 0..24 {
        e.cfg.vbat_rest = 8.0 + k as f64 * 0.31;
        harness::run_seconds(&mut cpu, &mut e, 1.5);
        let got = cpu.bus.periph.ad_inputs[0x2];
        assert_eq!(got, (e.state.vbat / 0.02737).round().clamp(0.0, 1023.0) as u16, "vbat {}", e.state.vbat);
    }
}

// ------------------------------------------------------------------------ capabilities and gates

use eec_emu::session::PlantKind;

const CAPS_LINE: &str = "capabilities = [\"definition\", \"cal\", \"labels\", \"faults\", \"key_cycle\", \"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"]";

/// A registry holding only the GUFB ledger with the capabilities `keep` declares.
fn registry_with(keep: &[Capability]) -> std::sync::Arc<Registry> {
    let text = common::gufb_text();
    assert_eq!(text.matches(CAPS_LINE).count(), 1);
    let names: Vec<String> = keep.iter().map(|c| format!("\"{}\"", c.name())).collect();
    let text = text.replacen(CAPS_LINE, &format!("capabilities = [{}]", names.join(", ")), 1);
    let l = StrategyLedger::parse(&text, &common::gufb().source, common::gufb_sig()).unwrap_or_else(|r| panic!("{r}"));
    Registry::from_ledgers(vec![l])
}

/// The session commands each gated capability guards, with the refusal's `{what}` and noun.
const GATED: [(Capability, &str, &str); 5] = [
    (Capability::KeyCycle, "key_cycle", "a key-cycle"),
    (Capability::SelfTest, "codes", "a self-test"),
    (Capability::Dashboard, "readings", "a dashboard"),
    (Capability::Bench, "plant bench", "a bench"),
    (Capability::Engine, "plant engine", "an engine"),
];

fn gated_command(c: Capability) -> Command {
    match c {
        Capability::KeyCycle => Command::KeyCycle,
        Capability::SelfTest => Command::Codes,
        Capability::Dashboard => Command::Readings,
        Capability::Bench => Command::Plant(PlantKind::Bench),
        Capability::Engine => Command::Plant(PlantKind::Engine),
        c => panic!("{c} is not gated"),
    }
}

/// P5: for each gated capability, a registry whose GUFB ledger lacks it (and the capabilities
/// that require it: engine requires bench and dashboard) refuses exactly that capability's
/// consumers with the §6.4 text, and every consumer of the others still works: the session
/// commands, the session's routine hooks, `EngineSim::for_ledger`, and `BenchHost`'s hooks.
#[test]
fn each_capability_gates_exactly_its_consumers() {
    use eec_emu::routine::{BenchHost, RoutineHost};
    let Some(rom) = common::required(A9L) else { return };
    for (cap, _, _) in GATED {
        let removed: Vec<Capability> = match cap {
            Capability::Bench | Capability::Dashboard => vec![cap, Capability::Engine],
            c => vec![c],
        };
        let keep: Vec<Capability> = Capability::ALL.into_iter().filter(|c| !removed.contains(c) && !matches!(c, Capability::Dcl | Capability::Pats | Capability::Obd | Capability::Hlos | Capability::Scan)).collect();
        let reg = registry_with(&keep);
        let mut s = Session::with_registry((reg).clone());
        let info = s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
        let caps: Vec<&str> = info.get("capabilities").and_then(Value::as_list).unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(caps, keep.iter().map(|c| c.name()).collect::<Vec<_>>(), "without {cap}");
        assert_eq!(info.get("a9l_features"), Some(&Value::Bool(false)), "without {cap}");
        let describe = info.get("definition_match").and_then(|m| m.get("text")).and_then(Value::as_str).unwrap().to_string();
        for (c, what, noun) in GATED {
            let r = s.execute(gated_command(c));
            if removed.contains(&c) {
                let hint = match c {
                    Capability::Bench | Capability::Engine => "; use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead",
                    Capability::KeyCycle => "; use reset",
                    _ => "",
                };
                assert_eq!(r.unwrap_err(), format!("{what} needs {noun} profile, and no strategy has one ({describe}){hint}"), "without {cap}: {c}");
            } else {
                r.unwrap_or_else(|e| panic!("without {cap}: {c} refused: {e}"));
            }
        }
        // The key: Off powers the module off, which needs the key-cycle profile's Keep-Alive
        // Memory range ("session key"); On needs nothing.
        let off = |position| Command::Key { position, hold_s: None, hold: false, release: false, until: false, max_s: None };
        let r = s.execute(off(KeyPosition::Off));
        if removed.contains(&Capability::KeyCycle) {
            assert_eq!(r.unwrap_err(), format!("key needs a key-cycle profile, and no strategy has one ({describe}); use reset"), "without {cap}: key off");
            assert!(s.power().unwrap().module_on());
        } else {
            r.unwrap_or_else(|e| panic!("without {cap}: key off refused: {e}"));
            assert!(!s.power().unwrap().module_on(), "without {cap}: key off");
        }
        s.execute(off(KeyPosition::On)).unwrap();
        assert!(s.power().unwrap().module_on());
        s.execute(Command::Plant(PlantKind::None)).unwrap();
        // The session's routine hooks.
        let hsi = |s: &Session| s.cpu().unwrap().bus.periph.hsi_pins();
        let before = hsi(&s);
        RoutineHost::set_sti(&mut s, true);
        let st = removed.contains(&Capability::SelfTest);
        assert_eq!(hsi(&s), if st { before } else { before & !0x08 }, "without {cap}: set_sti");
        RoutineHost::set_sti(&mut s, false);
        assert_eq!(RoutineHost::readings(&s).is_some(), !removed.contains(&Capability::Dashboard), "without {cap}: readings");
        assert_eq!(RoutineHost::key_cycle(&mut s).is_ok(), !removed.contains(&Capability::KeyCycle), "without {cap}: key_cycle");
        // Routine `key off` ("RoutineHost::set_key"), as the key command.
        let r = RoutineHost::set_key(&mut s, KeyPosition::Off, Release::None);
        assert_eq!(r.is_ok(), !removed.contains(&Capability::KeyCycle), "without {cap}: set_key off: {r:?}");
        RoutineHost::set_key(&mut s, KeyPosition::On, Release::None).unwrap();
        assert!(s.power().unwrap().module_on());
        // The engine and BenchHost.
        let l = &reg.ledgers[0];
        let engine = eec_emu::engine::EngineSim::for_ledger(l);
        assert_eq!(engine.is_some(), !removed.contains(&Capability::Engine), "without {cap}: EngineSim::for_ledger");
        if let Some(e) = engine {
            let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), e);
            assert!(host.readings().is_some(), "without {cap}: BenchHost readings");
            assert_eq!(host.key_cycle().is_ok(), !removed.contains(&Capability::KeyCycle), "without {cap}: BenchHost key_cycle");
            let r = host.set_key(KeyPosition::Off, Release::None);
            assert_eq!(r.is_ok(), !removed.contains(&Capability::KeyCycle), "without {cap}: BenchHost set_key off: {r:?}");
            assert_eq!(host.power.module_on(), removed.contains(&Capability::KeyCycle), "without {cap}: BenchHost key off");
            host.set_key(KeyPosition::On, Release::None).unwrap();
            assert!(host.power.module_on());
            let before = host.cpu.bus.periph.hsi_pins();
            host.set_sti(true);
            assert_eq!(host.cpu.bus.periph.hsi_pins(), if st { before } else { before & !0x08 }, "without {cap}: BenchHost set_sti");
            // Pulses on the STO line (LSO bit 5) in the log: only a host with a self-test
            // profile decodes them.
            let p = &mut host.cpu.bus.periph;
            p.lso_log.clear();
            let t0 = p.states;
            for k in 0..6u64 {
                p.lso_log.push(eec_emu::periph::PortChange { state: t0 + k * 5_000_000, value: 0x20 });
                p.lso_log.push(eec_emu::periph::PortChange { state: t0 + k * 5_000_000 + 2_500_000, value: 0 });
            }
            p.states = t0 + 40_000_000;
            let want = harness::sto_blocks(&host.cpu, 5);
            assert!(!want.is_empty());
            assert_eq!(host.codes(), if st { Vec::new() } else { want }, "without {cap}: BenchHost codes");
        }
    }
}

/// The phase capability ("session phase"): with the ledger's phase profile the phase comes from
/// the strategy's RAM; without it, from the engine plant or the module's power alone, marked
/// estimated.
#[test]
fn the_phase_command_is_estimated_without_the_phase_profile() {
    let Some(rom) = common::required(A9L) else { return };
    let phase = |s: &mut Session| {
        let v = s.execute(Command::Phase { history: false }).unwrap();
        (v.get("source").and_then(Value::as_str).unwrap().to_string(), v.get("estimated").and_then(Value::as_bool).unwrap())
    };
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
    assert_eq!(phase(&mut s), ("strategy".to_string(), false));
    let keep: Vec<Capability> = Capability::ALL.into_iter().filter(|c| *c != Capability::Phase && !matches!(c, Capability::Dcl | Capability::Pats | Capability::Obd | Capability::Hlos | Capability::Scan)).collect();
    let mut s = Session::with_registry((registry_with(&keep)).clone());
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
    assert_eq!(phase(&mut s), ("power".to_string(), true));
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert_eq!(phase(&mut s), ("plant".to_string(), true));
    // Routines ("RoutineHost::phase"): the session's hook and BenchHost's, with and without it.
    use eec_emu::phase::PhaseSource;
    use eec_emu::routine::{BenchHost, RoutineHost};
    assert_eq!(RoutineHost::phase(&s).unwrap().source, PhaseSource::Plant);
    let bench = |l: &std::sync::Arc<StrategyLedger>| BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(l).unwrap());
    assert_eq!(bench(common::gufb()).phase().unwrap().source, PhaseSource::Strategy);
    assert_eq!(bench(&registry_with(&keep).ledgers[0]).phase().unwrap().source, PhaseSource::Plant);
    // The fuel pump is read through the phase profile only: not available when estimated.
    use eec_emu::routine::{value, Signal};
    assert_eq!(value(&mut bench(common::gufb()), Signal::FuelPump), Some(0.0));
    assert_eq!(value(&mut bench(&registry_with(&keep).ledgers[0]), Signal::FuelPump), None);
    assert_eq!(value(&mut s, Signal::FuelPump), None);
}

/// The §6.4 refusal for an image whose strategy has no ledger with the capability, where `list`
/// is the registry's [`Registry::list_with`] (empty: no strategy has one).
fn no_ledger_refusal(list: &str, what: &str, noun: &str, describe: &str, hint: &str) -> String {
    if list.is_empty() {
        format!("{what} needs {noun} profile, and no strategy has one ({describe}){hint}")
    } else {
        format!("{what} needs {noun} profile, and this image's strategy is not {list} ({describe}){hint}")
    }
}

/// The hint each gated refusal ends with.
fn gated_hint(c: Capability) -> &'static str {
    match c {
        Capability::Bench | Capability::Engine => "; use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead",
        Capability::KeyCycle => "; use reset",
        _ => "",
    }
}

/// P6 (session half): images with no verified ledger (LA3, GUF1's A9P, the related A9L2, an
/// EEC-V image and a synthetic image of 0xFF), in a plain session (no ledgers at all), refuse
/// every gated command with the §6.4 list-empty text, report no ledger and no capabilities, and
/// their routine hooks do nothing.
#[test]
fn no_ledger_disables_every_gated_control() {
    use eec_emu::routine::RoutineHost;
    let mut images: Vec<(&str, Vec<u8>)> = vec![("0xFF", vec![0xFF; 0x8000])];
    for rel in ["T23B/roms/openeec-la3-la3.bin", "d444a58c/roms/A9P.BIN", "e449c592/roms/A9L2_220405.bin", "CQAB1/roms/XDT2.BIN"] {
        let Some(rom) = common::required(rel) else { return };
        images.push((rel, rom));
    }
    for (name, rom) in images {
        let mut s = Session::new();
        let info = s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.get("ledger"), Some(&Value::Null), "{name}");
        assert_eq!(info.get("capabilities"), Some(&Value::List(Vec::new())), "{name}");
        assert_eq!(info.get("a9l_features"), Some(&Value::Bool(false)), "{name}");
        let describe = info.get("definition_match").and_then(|m| m.get("text")).and_then(Value::as_str).unwrap().to_string();
        for (c, what, noun) in GATED {
            assert_eq!(s.execute(gated_command(c)).unwrap_err(), no_ledger_refusal("", what, noun, &describe, gated_hint(c)), "{name}: {c}");
        }
        let before = s.cpu().unwrap().bus.periph.hsi_pins();
        RoutineHost::set_sti(&mut s, true);
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_pins(), before, "{name}: set_sti");
        assert!(RoutineHost::readings(&s).is_none(), "{name}");
        assert!(RoutineHost::key_cycle(&mut s).is_err(), "{name}");
        assert!(RoutineHost::codes(&mut s).is_empty(), "{name}");
        // set_pip_rpm falls back to 4 pulses per revolution.
        let r = s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: None }).unwrap();
        assert_eq!(r.get("pips_per_rev").and_then(Value::as_i64), Some(4), "{name}");
    }
}

/// P6 with the repository's ledgers: LA3, A9P and A9L2 verify to their stub ledgers, which
/// declare no capability, so every gated command is refused with the §6.4 text listing the
/// strategies that have the profile, and the routine hooks do nothing.
#[test]
fn stub_ledger_disables_every_gated_control() {
    use eec_emu::routine::RoutineHost;
    let stubs = [("T23B/roms/openeec-la3-la3.bin", "v3-a6b72125109aee48"), ("d444a58c/roms/A9P.BIN", "v3-d444a58c98536afc"), ("e449c592/roms/A9L2_220405.bin", "v3-e449c592a23508e6")];
    for (rel, key) in stubs {
        let Some(rom) = common::required(rel) else { return };
        let mut s = common::session();
        let info = s.execute(Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert_eq!(info.get("ledger"), Some(&Value::Str(key.into())), "{rel}");
        assert_eq!(info.get("capabilities"), Some(&Value::List(Vec::new())), "{rel}");
        assert_eq!(info.get("a9l_features"), Some(&Value::Bool(false)), "{rel}");
        let describe = info.get("definition_match").and_then(|m| m.get("text")).and_then(Value::as_str).unwrap().to_string();
        for (c, what, noun) in GATED {
            let list = common::library().list_with(c);
            assert!(!list.is_empty(), "{c}: GUFB has it");
            assert_eq!(s.execute(gated_command(c)).unwrap_err(), no_ledger_refusal(&list, what, noun, &describe, gated_hint(c)), "{rel}: {c}");
        }
        let before = s.cpu().unwrap().bus.periph.hsi_pins();
        RoutineHost::set_sti(&mut s, true);
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_pins(), before, "{rel}: set_sti");
        assert!(RoutineHost::readings(&s).is_none(), "{rel}");
        assert!(RoutineHost::key_cycle(&mut s).is_err(), "{rel}");
        assert!(RoutineHost::codes(&mut s).is_empty(), "{rel}");
    }
}

/// J1 (session half): the `ledger` response carries the verified ledger's identity, how the
/// image matched, the member it is, its capabilities and conflicts and the whole file; with no
/// verified ledger every field is null except `match` (and `related` for A9L2).
#[test]
fn ledger_command_returns_the_file() {
    let Some(rom) = common::required(A9L) else { return };
    let l = gufb();
    let mut s = common::session();
    assert!(s.ledger_value().is_err(), "no image");
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    let v = s.ledger_value().unwrap();
    let Value::Map(m) = &v else { panic!("{v:?}") };
    let keys: Vec<&str> = m.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["key", "strategy", "short_name", "source", "origin", "match", "related", "member", "capabilities", "conflicts", "file"]);
    assert_eq!(v.get("key"), Some(&Value::Str("v3-2c550ab8f545f046".into())));
    assert_eq!((v.get("strategy"), v.get("short_name")), (Some(&Value::Str("GUFB".into())), Some(&Value::Str("A9L".into()))));
    assert_eq!(v.get("source"), Some(&Value::Str(l.source.clone())), "the file it was read from");
    assert_eq!(v.get("origin"), Some(&Value::Str("library".into())));
    assert_eq!(v.get("member"), Some(&Value::Str("openeec-a9l".into())));
    assert_eq!(v.get("related"), Some(&Value::Null));
    assert_eq!(v.get("match"), s.execute(Command::Info).unwrap().get("definition_match"));
    assert_eq!(v.get("capabilities").and_then(Value::as_list).map(|c| c.len()), Some(10));
    assert_eq!(v.get("conflicts").and_then(Value::as_list).map(|c| c.len()), Some(l.conflicts.len()));
    assert_eq!(v.get("file"), Some(&l.file_value()));
    // Every top-level section, in file order, and the relations with them.
    let Some(Value::Map(file)) = v.get("file") else { panic!() };
    assert_eq!(file.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), l.tree.entries.iter().map(|e| e.key.as_str()).collect::<Vec<_>>());
    assert!(file.iter().any(|(k, _)| k == "relation"));
    // GUFB alone: in the whole library LA3 and A9L2 verify to their stubs.
    for (rel, related) in [("T23B/roms/openeec-la3-la3.bin", false), ("e449c592/roms/A9L2_220405.bin", true)] {
        let Some(rom) = common::required(rel) else { return };
        let mut s = Session::with_registry((common::gufb_only()).clone());
        s.execute(Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap();
        let v = s.ledger_value().unwrap();
        let Value::Map(m) = &v else { panic!() };
        for (k, x) in m {
            match k.as_str() {
                "match" => assert_eq!(Some(x), s.execute(Command::Info).unwrap().get("definition_match"), "{rel}"),
                "capabilities" => assert_eq!(x, &Value::List(Vec::new()), "{rel}"),
                "related" if related => assert_eq!(x, &Value::Str(l.key.to_string()), "{rel}"),
                _ => assert_eq!(x, &Value::Null, "{rel}: {k}"),
            }
        }
    }
}

/// §5.2: `ledger.member` is the member the loaded file is, also where members share a calibration
/// id (openeec-a9l and dantob-a9l; a3m and a3m1): every member's own image reports its own id.
#[test]
fn ledger_member_is_the_image_file() {
    let l = gufb();
    let shared = |id: &str| l.members.iter().filter(|m| m.calibration == l.member(id).unwrap().calibration).count();
    assert_eq!((shared("a3m1"), shared("dantob-a9l")), (2, 2), "the ledger's shared calibration ids");
    for m in &l.members {
        let Some(rom) = common::required(&common::member_path(&l.source, &m.image)) else { return };
        let mut s = common::session();
        s.execute(Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap();
        assert_eq!(s.ledger_value().unwrap().get("member"), Some(&Value::Str(m.id.clone())), "{}", m.image);
    }
}

/// A session given a directory of ledgers matches against them: the directory's GUFB (short name
/// A9X) is the session's GUFB, the refusals name it, the log records the `ledgers` request
/// ahead of the load, and ledgers cannot change once an image is loaded.
#[test]
fn a_directory_ledger_drives_the_session() {
    let Some(rom) = common::required(A9L) else { return };
    let root = std::env::temp_dir().join(format!("eec-session-ledgers-{}", std::process::id()));
    let dir = root.join("GUFB");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("code.sig"), common::gufb_sig()).unwrap();
    let text = common::gufb_text().replacen("short_name = \"A9L\"", "short_name = \"A9X\"", 1).replacen(CAPS_LINE, "capabilities = [\"definition\", \"cal\", \"labels\", \"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"]", 1);
    std::fs::write(dir.join("ledger.toml"), text).unwrap();
    let mut s = Session::new();
    let r = s.load_ledgers(Some("GUFB-parent"), &root).unwrap_err();
    assert!(r.contains("GUFB-parent"), "{r}");
    let r = s.load_ledgers(Some("."), &root).unwrap();
    let list = r.get("ledgers").and_then(Value::as_list).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].get("origin"), Some(&Value::Str("library".into())));
    let info = s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
    assert_eq!(info.get("ledger"), Some(&Value::Str("v3-2c550ab8f545f046".into())));
    assert_eq!(s.ledger_value().unwrap().get("short_name"), Some(&Value::Str("A9X".into())));
    // key_cycle is not declared in the directory's ledger, and no other ledger has it.
    assert!(s.execute(Command::KeyCycle).unwrap_err().starts_with("key_cycle needs a key-cycle profile, and no strategy has one (verified: A9L (GUFB family))"));
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let log: Vec<&str> = s.log().iter().filter_map(|c| c.get("cmd").and_then(Value::as_str)).collect();
    assert_eq!(log, ["ledgers", "load", "plant"]);
    assert_eq!(s.log()[0].get("dir"), Some(&Value::Str(".".into())));
    assert_eq!(s.load_ledgers(None, &root).unwrap_err(), "load ledgers before the image");
    // A second load keeps the directory's ledgers and logs them again first.
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    assert_eq!(s.log().iter().filter_map(|c| c.get("cmd").and_then(Value::as_str)).collect::<Vec<_>>(), ["ledgers", "load"]);
    std::fs::remove_dir_all(&root).unwrap();
}

/// CONSUMERS[engine] "session set_pip_rpm default": without `pips_per_rev`, `set_pip_rpm` uses
/// the engine profile's PIPs per revolution (3 in an edited GUFB ledger), and 4 when the
/// strategy has no engine profile.
#[test]
fn set_pip_rpm_defaults_to_the_engine_profile() {
    let Some(rom) = common::required(A9L) else { return };
    let from = "pips_per_rev   = { v = 4,";
    assert_eq!(common::gufb_text().matches(from).count(), 1);
    let text = common::gufb_text().replacen(from, "pips_per_rev   = { v = 3,", 1);
    let l = StrategyLedger::parse(&text, &common::gufb().source, common::gufb_sig()).unwrap_or_else(|r| panic!("{r}"));
    let no_engine: Vec<Capability> = Capability::ALL.into_iter().filter(|c| *c != Capability::Engine && !matches!(c, Capability::Dcl | Capability::Pats | Capability::Obd | Capability::Hlos | Capability::Scan)).collect();
    for (reg, want) in [(Registry::from_ledgers(vec![l]), 3), (registry_with(&no_engine), 4)] {
        let mut s = Session::with_registry((reg).clone());
        s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
        let r = s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: None }).unwrap();
        assert_eq!(r.get("pips_per_rev").and_then(Value::as_i64), Some(want));
        assert_eq!(r.get("hz").and_then(Value::as_f64), Some(1500.0 / 60.0 * want as f64));
    }
}

/// J1, arrays: the JSON form keeps each array in file order. Compared with what the walker
/// parsed (not with `file_value` again): the MAF reference pairs, the capability list, the KAM
/// range and the relation's tables.
#[test]
fn file_value_keeps_array_order() {
    let l = gufb();
    let v = l.file_value();
    let pair = |p: &Value| -> (i64, i64) {
        match p.as_list() {
            Some([Value::Int(x), Value::Int(y)]) => (*x, *y),
            _ => panic!("{p:?}"),
        }
    };
    let maf = v.get("function").and_then(|f| f.get("maf")).and_then(|f| f.get("reference")).and_then(Value::as_list).unwrap();
    let want: Vec<(i64, i64)> = l.function("maf").unwrap().reference.as_ref().unwrap().iter().map(|&(x, y)| (x as i64, y as i64)).collect();
    assert_eq!(maf.iter().map(pair).collect::<Vec<_>>(), want);
    assert_eq!(want[0], (65535, 2637), "the file's first MAF pair");
    let caps = v.get("profile").and_then(|p| p.get("capabilities")).and_then(Value::as_list).unwrap();
    let names: Vec<&str> = caps.iter().map(|c| if let Value::Str(s) = c { s.as_str() } else { panic!("{c:?}") }).collect();
    assert_eq!(names, l.profile.capabilities.iter().map(|c| c.name()).collect::<Vec<_>>());
    assert_eq!(names, ["definition", "cal", "labels", "faults", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"]);
    let tables = v.get("relation").and_then(|r| r.get("lom_blend")).and_then(|r| r.get("tables")).and_then(Value::as_list).unwrap();
    assert_eq!(tables, [Value::Str("spark_base".into()), Value::Str("spark_lom_sea".into()), Value::Str("spark_lom_alt".into())]);
    assert_eq!(l.relations[0].tables, ["spark_base", "spark_lom_sea", "spark_lom_alt"]);
}

/// D1, the filter: a registry whose GUFB does not declare `cal` has no cal view, and a build
/// that needs the A9L catch code is refused.
#[test]
fn cal_views_need_the_cal_capability() {
    let text = common::gufb_text().replacen("\"definition\", \"cal\", \"labels\"", "\"definition\", \"labels\"", 1);
    assert_ne!(text, common::gufb_text());
    let l = StrategyLedger::parse(&text, "research/09-calibrations/GUFB/ledger.toml", common::gufb_sig()).unwrap_or_else(|r| panic!("{r}"));
    assert!(!l.profile.has(Capability::Cal));
    let reg = Registry::from_ledgers(vec![l]);
    let views = reg.cal_ledgers();
    assert!(views.is_empty(), "{} views", views.len());
    let refs: Vec<&eec_emu::defs::Ledger> = views.iter().collect();
    let r = defs_set().build("a9l-stock", &refs).unwrap_err();
    assert!(r.to_string().contains("no ledger for A9L"), "{r}");
}

/// E4 (ledger-format.md §14.9): `strategies` and `strategy` answer with no image, from the
/// session's registry: GUFB alone, then a directory's stub and EEC-V group in its place (the
/// group listed last). `strategy` gives the full detail by key or group id and refuses an unknown
/// key. They are queries: loading an image and asking again logs nothing.
#[test]
fn strategy_commands_answer_without_an_image() {
    let mut s = Session::with_registry((common::gufb_only()).clone());
    let v = s.strategies_value().unwrap();
    let list = v.get("strategies").and_then(Value::as_list).unwrap();
    assert_eq!(list.len(), 1);
    let g = &list[0];
    assert_eq!(g.get("key"), Some(&Value::Str("v3-2c550ab8f545f046".into())));
    assert_eq!((g.get("form"), g.get("strategy"), g.get("short_name")), (Some(&Value::Str("ledger".into())), Some(&Value::Str("GUFB".into())), Some(&Value::Str("A9L".into()))));
    assert_eq!(g.get("capabilities").and_then(Value::as_list).map(|c| c.len()), Some(10));
    assert_eq!(g.get("members"), Some(&Value::Int(10)));
    assert_eq!(g.get("family"), Some(&Value::Str("EEC-IV".into())));
    assert_eq!(g.get("summary"), Some(&Value::Str("Mustang 5.0 Fox, MAF, manual".into())));
    assert_eq!(g.get("years").and_then(|f| f.get("label")), Some(&Value::Str("CONFLICT".into())));
    assert_eq!(g.get("cylinders").and_then(|f| f.get("v")), Some(&Value::Str("8".into())));
    let d = s.strategy_value("v3-2c550ab8f545f046").unwrap();
    assert_eq!(d.get("name"), Some(&Value::Str("A9L (GUFB family)".into())));
    assert_eq!(d.get("reference"), Some(&Value::Str("openeec-a9l".into())));
    let app = &d.get("applications").and_then(Value::as_list).unwrap()[0];
    assert_eq!(app.get("members").and_then(Value::as_list).map(|m| m.len()), Some(10), "no members key: every member");
    assert_eq!(app.get("facts").and_then(|f| f.get("engine")).and_then(|e| e.get("v")), Some(&Value::Str("ford-302-ho-1989".into())));
    assert_eq!(d.get("conflicts").and_then(Value::as_list).map(|c| c.len()), Some(31), "entry conflicts only; CONFLICT facts are labels");
    assert_eq!(s.strategy_value("v3-0000000000000000").unwrap_err(), "no strategy v3-0000000000000000 in the session's ledgers");
    assert!(s.strategy_value("eecv-CCAQA").is_err());

    // A directory replaces the session's ledgers: the stub, then the group.
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    s.load_ledgers(Some("tests/data/ledgers"), &base).unwrap();
    let v = s.strategies_value().unwrap();
    let list = v.get("strategies").and_then(Value::as_list).unwrap();
    let keys: Vec<&str> = list.iter().filter_map(|x| x.get("key").and_then(Value::as_str)).collect();
    assert_eq!(keys, ["v3-55916edcdf4a3345", "eecv-CCAQA"]);
    assert_eq!(list[0].get("capabilities"), Some(&Value::List(Vec::new())));
    assert_eq!(list[1].get("form"), Some(&Value::Str("group".into())));
    assert_eq!(list[1].get("family"), Some(&Value::Str("EEC-V".into())));
    let grp = s.strategy_value("eecv-CCAQA").unwrap();
    assert_eq!((grp.get("reference"), grp.get("name")), (Some(&Value::Null), Some(&Value::Null)));
    let m = &grp.get("members").and_then(Value::as_list).unwrap()[0];
    assert_eq!((m.get("calibration"), m.get("sha256").and_then(Value::as_str).map(str::len)), (Some(&Value::Null), Some(64)));

    // With an image loaded they still answer, and nothing is logged by them.
    let Some(rom) = common::required(A9L) else { return };
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    let before = s.log().len();
    assert_eq!(s.strategies_value().unwrap(), v);
    s.strategy_value("v3-55916edcdf4a3345").unwrap();
    assert_eq!(s.log().len(), before);
}
