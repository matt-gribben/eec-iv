//! The definition files under `definitions/` (plan `docs/plans/engine-physics.md` §6): they
//! parse, builds resolve or are refused with the missing fields named, and the A9L ledger stub
//! matches the ROM.

mod common;

use std::path::PathBuf;

use eec_emu::cycle::CycleEngine;
use eec_emu::defs::*;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions")
}

fn set() -> DefSet {
    DefSet::load_dir(&root()).unwrap_or_else(|r| panic!("{r}"))
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap()
}

const FILES: [&str; 7] = [
    "engines/ford-302-ho-1989.toml",
    "engines/ford-cosworth-boa-2.9-24v.toml",
    "hardware/mustang-50-sefi-maf-1989.toml",
    "hardware/scorpio-cosworth-boa-ema100-1991.toml",
    "vehicles/mustang-50-t5-1989.toml",
    "builds/a9l-stock.toml",
    "builds/t4j1-on-boa.toml",
];

#[test]
fn every_definition_file_parses() {
    for f in FILES {
        Doc::parse(&read(f), f).unwrap_or_else(|r| panic!("{f}: {r}"));
    }
    let s = set();
    assert_eq!(s.docs.len(), FILES.len(), "load_dir found other files than expected");
    // Labels survive: an UNKNOWN field has no value, a FACT one has one.
    let e = s.get(Schema::Engine, "ford-302-ho-1989").unwrap();
    let rv = e.field("geometry.intake_valve_d").unwrap();
    assert_eq!((rv.label, rv.v.is_none()), (Label::Unknown, true));
    let pp = e.field("ratings.peak_power").unwrap();
    assert_eq!((pp.label, pp.rpm), (Label::Fact, Some(4200.0)));
    assert!((pp.si().unwrap() - 225.0 * 745.699_871_582_270_2).abs() < 1e-6);
    assert_eq!(e.curve_def("ratings.curve").unwrap().label, Label::Unknown);
    let h = s.get(Schema::Hardware, "scorpio-cosworth-boa-ema100-1991").unwrap();
    assert_eq!(h.field("module").unwrap().label, Label::Fact);
    assert_eq!(h.field("ignition.coil_pairs").unwrap().v, Some(Value::Array(vec![
        Value::Array(vec![Value::Int(1), Value::Int(5)]),
        Value::Array(vec![Value::Int(4), Value::Int(3)]),
        Value::Array(vec![Value::Int(2), Value::Int(6)]),
    ])));
}

#[test]
fn the_50_engine_file_is_the_prototype_engine() {
    let s = set();
    let e = EngineDef::from_doc(s.get(Schema::Engine, "ford-302-ho-1989").unwrap()).unwrap();
    assert_eq!(e.cylinders, 8);
    assert_eq!(e.firing_order, vec![1, 3, 7, 2, 6, 5, 4, 8]);
    assert!((e.displacement_m3() - 4.9422e-3).abs() < 1e-7);
    assert!((e.manifold_m3 - 0.004).abs() < 1e-15);
    let c = CycleEngine::from_def(&e);
    // proto.rs calib(): bore 0.1016, stroke 0.0762, rod 0.1293, CR 9.0, IVC 60 ABDC, EVO 55 BBDC,
    // burn 62°, Chen-Flynn (A, 0.006, 0.05, 0.001) bar, HT 0.6.
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs().max(1.0);
    assert!(close(c.bore_m, 0.1016) && close(c.stroke_m, 0.0762) && close(c.rod_m, 0.1293));
    assert_eq!((c.compression, c.ivc_abdc, c.evo_bbdc, c.burn_ref_deg), (9.0, 60.0, 55.0, 62.0));
    assert_eq!((c.wiebe_a, c.wiebe_m, c.heat_mult, c.knock_tau_mult), (5.0, 2.0, 0.6, 1.0));
    assert!(close(c.friction.a, 0.81e5) && close(c.friction.b, 0.006) && close(c.friction.c, 0.05e5) && close(c.friction.d, 0.001e5));
}

#[test]
fn the_boa_engine_alone_lacks_manifold_volume_and_inertia() {
    let s = set();
    let r = EngineDef::from_doc(s.get(Schema::Engine, "ford-cosworth-boa-2.9-24v").unwrap()).unwrap_err();
    assert_eq!(r.fields(), vec!["induction.manifold_volume", "friction.inertia"], "{r}");
    assert!(r.to_string().contains("UNKNOWN in the file"), "{r}");
}

#[test]
fn the_a9l_build_resolves_through_the_ledger() {
    let b = set().build("a9l-stock", &[&A9L_LEDGER]).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(b.strategy, "GUFB/A9L");
    assert!(b.overridden.is_empty());
    assert_eq!(b.injector_channel_to_cylinder, (1..=8).collect::<Vec<u32>>());
    let h = &b.hardware;
    assert_eq!(h.maf.origin, Origin::Cal { catch: "A9L".into(), addr: Some(0x8DE2) });
    assert_eq!((h.maf.x.len(), h.maf.x_unit.as_str(), h.maf.y_unit.as_str()), (27, "V", "kg/h"));
    // Top of the meter: ROM (19530, 2637) = 4.77 V, 835.4 kg/h (plan §6.3 / engine-sim-a9l.md).
    assert!((h.maf.eval(19530.0 / 4096.0) - 2637.0 * 0.3168).abs() < 1e-9);
    // Dead time at 14 V: 29 × 31.25 µs = 0.906 ms (plan §7.1 "0.906 ms at 14 V").
    assert!((h.injector_dead_time.eval(14.0) - 906.25).abs() < 1e-9);
    assert_eq!(h.thermistor.origin, Origin::Part);
    assert_eq!(h.throttle_cd.origin, Origin::Model);
    assert!((h.injector_flow_kgs - 19.0 * 0.453_592_37 / 3600.0).abs() < 1e-15);
    assert!((h.exhaust_backpressure_pa - 8000.0).abs() < 1e-9);
    assert_eq!(b.vehicle.gears, vec![2.95, 1.94, 1.34, 1.00, 0.63]);
}

#[test]
fn a_build_missing_manifold_volume_is_refused_naming_it() {
    let line = "manifold_volume = { v = 4.0, unit = \"L\", label = \"INFERENCE\", src = \"eectch98 'Intake Manifold Volume 4' (unit not stated); emulator/src/engine.rs:275\" }";
    let src = read("engines/ford-302-ho-1989.toml");
    assert!(src.contains(line));
    for (variant, reason) in [
        (src.replace(line, "manifold_volume = { unit = \"L\", label = \"UNKNOWN\" }"), "UNKNOWN in the file"),
        (src.replace(line, ""), "not in the file"),
    ] {
        let mut s = set();
        s.add_str(&variant, "engines/ford-302-ho-1989.toml").unwrap();
        let r = s.build("a9l-stock", &[&A9L_LEDGER]).unwrap_err();
        assert_eq!(r.fields(), vec!["induction.manifold_volume"], "{r}");
        assert!(r.problems[0].reason.contains(reason), "{r}");
        assert_eq!(r.problems[0].layer, "engine ford-302-ho-1989");
        assert!(r.to_string().contains("induction.manifold_volume"));

        // An override supplies it, and the build lists what was overridden.
        let build = read("builds/a9l-stock.toml")
            + "\n[overrides]\n\"induction.manifold_volume\" = { v = 3.5, unit = \"L\", label = \"INFERENCE\", src = \"test\" }\n";
        s.add_str(&build, "builds/a9l-stock.toml").unwrap();
        let b = s.build("a9l-stock", &[&A9L_LEDGER]).unwrap_or_else(|r| panic!("{r}"));
        assert_eq!(b.overridden, vec!["induction.manifold_volume"]);
        assert!((b.engine.manifold_m3 - 0.0035).abs() < 1e-15);
    }
}

#[test]
fn t4j1_on_boa_is_refused_for_exactly_the_plans_list() {
    // Plan §6.6 status: "regulator base pressure, EGO count, idle-valve kind and curve, throttle
    // Cd and leak, TPS swing, BP curve, exhaust back-pressure, the vehicle file, and the T4J1
    // ledger itself". The ledger shows up as the strategy and as each cal:T4J1 override.
    let r = set().build("t4j1-on-boa", &[&A9L_LEDGER]).unwrap_err();
    let mut got = r.fields();
    got.sort_unstable();
    let mut want = vec![
        "strategy",
        "vehicle",
        "throttle.leak_flow",
        "throttle.cd",
        "maf.curve",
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
    ];
    want.sort_unstable();
    assert_eq!(got, want, "{r}");
    for p in &r.problems {
        if ["maf.curve", "injectors.dead_time", "thermistor.curve"].contains(&p.field.as_str()) {
            assert!(p.reason.contains("no ledger for T4J1"), "{r}");
        }
    }
    // The overridden fields are not named: manifold volume, throttle bore, injector flow, inertia.
    for f in ["induction.manifold_volume", "throttle.bore", "injectors.rated_flow", "friction.inertia"] {
        assert!(!r.names(f), "{f} was overridden: {r}");
    }
}

#[test]
fn no_ledger_means_no_build() {
    let r = set().build("a9l-stock", &[]).unwrap_err();
    let mut got = r.fields();
    got.sort_unstable();
    assert_eq!(got, vec!["bp.curve", "idle_air.curve", "injectors.dead_time", "maf.curve", "strategy"], "{r}");
}

#[test]
fn hardware_must_fit_the_engine() {
    let mut s = set();
    let b = read("builds/a9l-stock.toml").replace("ford-302-ho-1989", "ford-cosworth-boa-2.9-24v");
    s.add_str(&b, "builds/a9l-stock.toml").unwrap();
    let r = s.build("a9l-stock", &[&A9L_LEDGER]).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "hardware" && p.reason.contains("fits")), "{r}");
}

#[test]
fn a_cal_reference_must_name_the_right_curve() {
    let mut s = set();
    let h = read("hardware/mustang-50-sefi-maf-1989.toml").replace("cal:A9L@0x8DE2", "cal:A9L@0x9B30");
    s.add_str(&h, "hardware/mustang-50-sefi-maf-1989.toml").unwrap();
    let r = s.build("a9l-stock", &[&A9L_LEDGER]).unwrap_err();
    assert_eq!(r.fields(), vec!["maf.curve"], "{r}");
    assert!(r.problems[0].reason.contains("not maf.curve"), "{r}");
}

#[test]
fn environment_schema() {
    let d = Doc::parse(
        "schema = \"environment/1\"\nid = \"altitude\"\n[air]\nbaro = { v = 80, unit = \"kPa\", label = \"INFERENCE\" }\nrh = { v = 50, unit = \"%\", label = \"INFERENCE\" }\n[fuel]\nron = { v = 95, unit = \"RON\", label = \"FACT\" }\nmon = { v = 85, unit = \"MON\", label = \"FACT\" }\n",
        "env",
    )
    .unwrap();
    let e = Environment::from_doc(&d).unwrap();
    assert_eq!((e.baro_pa, e.rh, e.temp_k), (80e3, 0.5, 298.15));
    assert_eq!(e.fuel.octane_index(), 90.0);
    assert_eq!(Environment::default().fuel.octane_index(), 87.0);
}

/// The ledger stub's raw pairs are the ROM's bytes (skips without the image).
#[test]
fn a9l_ledger_stub_matches_the_rom() {
    let Some(rom) = common::a9l_image() else {
        eprintln!("A9L image not in the corpus; skipped");
        return;
    };
    for c in A9L_LEDGER.curves {
        let mut off = c.addr as usize - 0x2000;
        let mut got = Vec::new();
        loop {
            let (x, y) = match c.width {
                Width::Byte => (rom[off] as u16, rom[off + 1] as u16),
                Width::Word => (u16::from_le_bytes([rom[off], rom[off + 1]]), u16::from_le_bytes([rom[off + 2], rom[off + 3]])),
            };
            got.push((x, y));
            off += if c.width == Width::Byte { 2 } else { 4 };
            if x == 0 {
                break;
            }
        }
        assert_eq!(got, c.raw, "{} at 0x{:04X}", c.name, c.addr);
    }
}
