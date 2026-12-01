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

const FILES: [&str; 29] = [
    "engines/ford-302-ho-1989.toml",
    "engines/ford-cosworth-boa-2.9-24v.toml",
    "engines/ford-cologne-4.0-ohv-1993.toml",
    "engines/ford-essex-3.8-sc-1994.toml",
    "engines/ford-cosworth-yb-2.0-turbo.toml",
    "hardware/mustang-50-sefi-maf-1989.toml",
    "hardware/scorpio-cosworth-boa-ema100-1991.toml",
    "vehicles/mustang-50-t5-1989.toml",
    "vehicles/ford-explorer-40-auto-1994.toml",
    "vehicles/ford-thunderbird-sc-manual-1994.toml",
    "vehicles/ford-escort-rs-cosworth-1994.toml",
    "engines/ford-duratec-2.5-24v-v6.toml",
    "engines/ford-modular-4.6-sohc-2v.toml",
    "vehicles/mondeo-2.5-v6-mtx75-1997.toml",
    "vehicles/generic-rwd-manual-5.toml",
    "builds/a9l-stock.toml",
    "builds/t4j1-on-boa.toml",
    "transmissions/4r70w.toml",
    "vehicles/ford-thunderbird-46-auto-1997.toml",
    "transmissions/a4ld.toml",
    "transmissions/aod.toml",
    "transmissions/e4od.toml",
    "engines/ford-cosworth-bob-2.9-24v.toml",
    "engines/ford-cosworth-bob-2.9-24v-vis-switch.toml",
    "vehicles/ford-scorpio-24v-mt75-1995.toml",
    "vehicles/ford-capri-2.8i-type9-1987.toml",
    "transmissions/a4lde.toml",
    "vehicles/ford-scorpio-24v-auto-1995.toml",
    "vehicles/ford-scorpio-24v-auto-1991.toml",
];

/// RUTH on BOB B2: the BOB engine file gives the engine plant all it runs on (its [plant] as a
/// RUTH swap fitted it), its rated speed and its wheel; the Scorpio file gives the swapped car.
#[test]
fn the_bob_engine_and_the_scorpio_load() {
    use eec_emu::defs::{PlantDef, VehicleDef};
    let s = set();
    let k = PlantDef::from_doc(s.get(Schema::Engine, "ford-cosworth-bob-2.9-24v").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((k.displacement_l, k.firing_order.clone(), k.rated_rpm, k.crank_gap_btdc), (2.935, vec![1, 4, 2, 5, 3, 6], Some(6000.0), Some(60.0)));
    assert_eq!(s.get(Schema::Engine, "ford-cosworth-bob-2.9-24v").unwrap().field("geometry.rod_length").unwrap().label, Label::Fact);
    // B4: the BOB's VIS reports no position; the swap's variant has the switch the swaps fitted.
    let r = k.runner.clone().expect("the BOB has its VIS");
    assert_eq!((r.kind.as_str(), r.feedback_v), ("VIS", None));
    assert!(k.thermal.is_some());
    let sw = PlantDef::from_doc(s.get(Schema::Engine, "ford-cosworth-bob-2.9-24v-vis-switch").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((sw.runner.unwrap().feedback_v, sw.injector_gps), (Some((3.3, 0.8)), k.injector_gps));
    let v = VehicleDef::from_doc(s.get(Schema::Vehicle, "ford-scorpio-24v-mt75-1995").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((v.gears.clone(), v.final_drive, v.mass_kg), (vec![3.61, 2.08, 1.36, 1.00, 0.76], 3.64, 1564.0));
}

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
    assert!(close(c.friction.a, 0.92e5) && close(c.friction.b, 0.006) && close(c.friction.c, 0.05e5) && close(c.friction.d, 0.001e5));
}

#[test]
fn the_boa_engine_reads_whole_for_the_closed_cycle() {
    // Named (N1, na-breathing.md): the file's manifold volume was UNKNOWN; the intake the plant
    // breathes through needs one, so it carries the other files' "about one displacement"
    // (PLACEHOLDER in its src). Its inertia is still UNKNOWN, but the closed cycle does not use
    // it (the plant runs such a file on its stand-in inertia), so the file now reads whole.
    let s = set();
    let e = EngineDef::from_doc(s.get(Schema::Engine, "ford-cosworth-boa-2.9-24v").unwrap()).unwrap();
    assert_eq!(e.inertia_kgm2, None);
}

/// ANY1's engine (EDIS E4 plan, R2): the file is refused for exactly the fields it leaves
/// UNKNOWN, and its sourced geometry is a 4.0 V6 firing 1-4-2-5-3-6.
#[test]
fn the_4_0_ohv_engine_lacks_only_its_unsourced_fields() {
    let s = set();
    let d = s.get(Schema::Engine, "ford-cologne-4.0-ohv-1993").unwrap();
    let r = EngineDef::from_doc(d).unwrap_err();
    // Named (N1, na-breathing.md): induction.manifold_volume left this list, as the BOA's.
    let want = vec!["cam.ivc_abdc", "cam.evo_bbdc", "friction.a"];
    assert_eq!(r.fields(), want, "{r}");
    assert!(r.problems.iter().all(|p| p.reason.contains("UNKNOWN in the file")), "{r}");
    // The refused fields are the required ones the file labels UNKNOWN, and no others.
    let unknown: Vec<&str> = EngineDef::REQUIRED.iter().copied().filter(|p| d.field(p).is_some_and(|f| f.label == Label::Unknown)).collect();
    assert_eq!(unknown, want);
    let num = |p: &str| d.field(p).unwrap().si().unwrap();
    assert_eq!(d.field("geometry.cylinders").unwrap().v, Some(Value::Int(6)));
    assert_eq!(d.field("geometry.firing_order").unwrap().v, Some(Value::Array([1, 4, 2, 5, 3, 6].map(Value::Int).to_vec())));
    // Bore x stroke x 6 agrees with the stated displacement within 1 %.
    let swept = std::f64::consts::PI / 4.0 * num("geometry.bore").powi(2) * num("geometry.stroke") * 6.0;
    assert!((swept / num("geometry.displacement") - 1.0).abs() < 0.01, "{swept} m3");
    assert!((num("geometry.displacement") - 4.0e-3).abs() < 1e-9);
}

/// The 1994 Explorer 4.0 automatic (VET1's application, research/09-calibrations/50a1cbf8): its
/// four ratios are the A4LD's, and only the fields no source gives (axle ratio, drag area) are
/// refused, as UNKNOWN in the file.
#[test]
fn the_explorer_vehicle_lacks_only_its_unsourced_fields() {
    let s = set();
    let d = s.get(Schema::Vehicle, "ford-explorer-40-auto-1994").unwrap();
    let r = VehicleDef::from_doc(d).unwrap_err();
    assert_eq!(r.fields(), ["driveline.final_drive", "body.cda"], "{r}");
    assert!(r.problems.iter().all(|p| p.reason.contains("UNKNOWN in the file")), "{r}");
    assert_eq!(d.field("driveline.gears").unwrap().v.as_ref().and_then(|v| v.as_f64_vec()), Some(vec![2.474, 1.474, 1.0, 0.75]));
    assert!((d.field("wheels.radius").unwrap().si().unwrap() - 0.367).abs() < 1e-9);
    assert!((d.field("body.mass").unwrap().si().unwrap() - 1838.0).abs() < 1e-9);
}

/// T4J1's engine (research/09-calibrations/CZAW0-e708e5b1): the supercharged 3.8 Essex V6. The
/// file is refused for exactly the fields no source fetched gives, as UNKNOWN in the file; its
/// sourced geometry is a 3.8 V6 firing 1-4-2-5-3-6 (the ROM's order) with cylinders 1-3 on one
/// bank, and its aspiration is INFERENCE.
#[test]
fn the_3_8_sc_engine_lacks_only_its_unsourced_fields() {
    let s = set();
    let d = s.get(Schema::Engine, "ford-essex-3.8-sc-1994").unwrap();
    let r = EngineDef::from_doc(d).unwrap_err();
    let want = vec!["geometry.rod_length", "cam.ivc_abdc", "cam.evo_bbdc", "induction.manifold_volume", "friction.a"];
    assert_eq!(r.fields(), want, "{r}");
    assert!(r.problems.iter().all(|p| p.reason.contains("UNKNOWN in the file")), "{r}");
    let num = |p: &str| d.field(p).unwrap().si().unwrap();
    assert_eq!(d.field("geometry.cylinders").unwrap().v, Some(Value::Int(6)));
    assert_eq!(d.field("geometry.firing_order").unwrap().v, Some(Value::Array([1, 4, 2, 5, 3, 6].map(Value::Int).to_vec())));
    assert_eq!(d.field("geometry.bank_of_cylinder").unwrap().v, Some(Value::Array([1, 1, 1, 2, 2, 2].map(Value::Int).to_vec())));
    let swept = std::f64::consts::PI / 4.0 * num("geometry.bore").powi(2) * num("geometry.stroke") * 6.0;
    assert!((swept / num("geometry.displacement") - 1.0).abs() < 0.01, "{swept} m3");
    assert_eq!(d.field("induction.aspiration").unwrap().label, Label::Inference);
}

/// The 1994-95 Thunderbird Super Coupe with the M5R2 manual (T4J1's application, INFERENCE):
/// no source fetched gives its ratios, axle, tyres or mass, so those are refused; the gearbox
/// efficiency and rolling resistance are generic.
#[test]
fn the_thunderbird_vehicle_lacks_only_its_unsourced_fields() {
    let s = set();
    let d = s.get(Schema::Vehicle, "ford-thunderbird-sc-manual-1994").unwrap();
    let r = VehicleDef::from_doc(d).unwrap_err();
    let mut got = r.fields();
    got.sort_unstable();
    assert_eq!(got, ["body.cda", "body.mass", "driveline.final_drive", "driveline.gears", "wheels.radius"], "{r}");
    assert_eq!(d.field("driveline.gears").unwrap().label, Label::Unknown);
}

/// ANTI's engine (research/09-calibrations/GHAJ0): the Cosworth YB 2.0 turbo four. The file is
/// refused for exactly the fields no source fetched gives, as UNKNOWN in the file (its compression,
/// 8.0:1, found for boost B3); its geometry is
/// a 1993 cm³ four firing 1-3-4-2 (INFERENCE, the ROM's injector order) on one bank, its bore and
/// stroke the Pinto 2.0's (INFERENCE), turbocharged.
#[test]
fn the_yb_engine_lacks_only_its_unsourced_fields() {
    let s = set();
    let d = s.get(Schema::Engine, "ford-cosworth-yb-2.0-turbo").unwrap();
    let r = EngineDef::from_doc(d).unwrap_err();
    let want = vec!["geometry.rod_length", "cam.ivc_abdc", "cam.evo_bbdc", "induction.manifold_volume", "friction.a"];
    assert_eq!(r.fields(), want, "{r}");
    assert!(r.problems.iter().all(|p| p.reason.contains("UNKNOWN in the file")), "{r}");
    let num = |p: &str| d.field(p).unwrap().si().unwrap();
    assert_eq!(d.field("geometry.cylinders").unwrap().v, Some(Value::Int(4)));
    assert_eq!(d.field("geometry.firing_order").unwrap().v, Some(Value::Array([1, 3, 4, 2].map(Value::Int).to_vec())));
    assert_eq!(d.field("geometry.firing_order").unwrap().label, Label::Inference);
    let swept = std::f64::consts::PI / 4.0 * num("geometry.bore").powi(2) * num("geometry.stroke") * 4.0;
    assert!((swept / num("geometry.displacement") - 1.0).abs() < 0.01, "{swept} m3");
    assert_eq!(d.field("induction.aspiration").unwrap().label, Label::Fact);
}

/// The 1994-96 Escort RS Cosworth (ANTI's application): its mass is sourced; no source fetched
/// gives its ratios, axle, tyres or drag, so those are refused.
#[test]
fn the_escort_vehicle_lacks_only_its_unsourced_fields() {
    let s = set();
    let d = s.get(Schema::Vehicle, "ford-escort-rs-cosworth-1994").unwrap();
    let r = VehicleDef::from_doc(d).unwrap_err();
    let mut got = r.fields();
    got.sort_unstable();
    assert_eq!(got, ["body.cda", "driveline.final_drive", "driveline.gears", "wheels.radius"], "{r}");
    assert!((d.field("body.mass").unwrap().si().unwrap() - 1275.0).abs() < 1e-9);
}

/// ATAFF's engine and car (research/05-hardware-io/ataff-definition/): both resolve, with the six
/// cylinders and the firing order the RUTH ROM holds (1:3716, 1:2BB0) and a five-speed gearbox.
#[test]
fn the_duratec_engine_and_mondeo_resolve() {
    let s = set();
    let d = s.get(Schema::Engine, "ford-duratec-2.5-24v-v6").unwrap();
    let e = EngineDef::from_doc(d).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((e.cylinders, e.firing_order.clone()), (6, vec![1, 4, 2, 5, 3, 6]));
    // Bore x stroke x 6 agrees with the stated displacement within 1 %.
    let num = |p: &str| d.field(p).unwrap().si().unwrap();
    assert!((e.displacement_m3() / num("geometry.displacement") - 1.0).abs() < 0.01, "{} m3", e.displacement_m3());
    let v = VehicleDef::from_doc(s.get(Schema::Vehicle, "mondeo-2.5-v6-mtx75-1997").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(v.gears.len(), 5);
    assert!((v.final_drive - 3.82).abs() < 1e-12);
}

/// The 1987 Capri 2.8i's Type 9 five-speed: its 2.8 ratio set, the 3.09 axle and the 205/60R13
/// wheel, which give the period's 25.7-25.8 mph per 1000 rpm in 5th.
#[test]
fn the_capri_type9_loads_with_its_gearing() {
    use eec_emu::defs::VehicleDef;
    let s = set();
    let v = VehicleDef::from_doc(s.get(Schema::Vehicle, "ford-capri-2.8i-type9-1987").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(v.gears, vec![3.36, 1.81, 1.26, 1.00, 0.825]);
    assert!((v.final_drive - 3.09).abs() < 1e-12);
    assert_eq!(v.vss_pulses_per_mile, None, "a cable speedometer: no road-speed sensor");
    let mph_per_1000 = 1000.0 / (v.gears[4] * v.final_drive) * 2.0 * std::f64::consts::PI * v.wheel_radius_m * 60.0 / 1609.344;
    assert!((25.5..26.0).contains(&mph_per_1000), "{mph_per_1000:.2} mph per 1000 rpm in 5th");
}

#[test]
fn the_a9l_build_resolves_through_the_ledger() {
    let b = set().build("a9l-stock", &[&common::gufb_cal()]).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(b.strategy, "GUFB/A9L");
    assert!(b.overridden.is_empty());
    assert_eq!(b.injector_channel_to_cylinder, (1..=8).collect::<Vec<u32>>());
    let h = &b.hardware;
    // Every curve is in SI on its role's axes.
    for (c, x, y) in [(&h.throttle_cd, "deg", "1"), (&h.maf, "V", "kg/s"), (&h.injector_dead_time, "V", "s"), (&h.thermistor, "K", "ohm"), (&h.idle_air, "1", "kg/s"), (&h.bp, "Pa", "Hz")] {
        assert_eq!((c.x_unit.as_str(), c.y_unit.as_str()), (x, y));
        assert!(c.x.windows(2).all(|w| w[1] > w[0]), "{x} to {y} not ascending");
    }
    assert_eq!(h.maf.origin, Origin::Cal { catch: "A9L".into(), addr: Some(0x8DE2) });
    assert_eq!(h.maf.x.len(), 27);
    // Top of the meter: ROM (19530, 2637) = 4.77 V, 835.4 kg/h (plan §6.3 / engine-sim-a9l.md).
    assert!((h.maf.eval(19530.0 / 4096.0) - 2637.0 * 0.3168 / 3600.0).abs() < 1e-15);
    // Dead time at 14 V: 29 × 31.25 µs = 0.906 ms (plan §7.1 "0.906 ms at 14 V").
    assert!((h.injector_dead_time.eval(14.0) - 906.25e-6).abs() < 1e-15);
    // Idle valve, fn9256 read backwards (plan §4.2): 10 % duty passes nothing, 39 % 0.25 lb/min,
    // 57.5 % 0.75 lb/min, 100 % 2.35 lb/min. The 0xFFFF clamp entry is dropped.
    let lb_min = 0.453_592_37 / 60.0;
    assert_eq!(h.idle_air.x.len(), 10);
    assert!((h.idle_air.x[0] - 0.1).abs() < 1e-4 && h.idle_air.y[0] == 0.0);
    for (duty, flow) in [(0.39, 0.25), (0.575, 0.75), (1.0, 2.35)] {
        assert!((h.idle_air.eval(duty) / lb_min - flow).abs() < 0.005, "{duty}: {} lb/min", h.idle_air.eval(duty) / lb_min);
    }
    assert_eq!(*h.idle_air.y.last().unwrap(), 0x259A as f64 / 4096.0 * lb_min);
    // BP, Bapxfr read backwards: pressure to frequency, without the two clamp entries.
    let in_hg = 3386.389;
    assert_eq!(h.bp.origin, Origin::Cal { catch: "A9L".into(), addr: Some(0x8C78) });
    let want_x: Vec<f64> = [0x78A3, 0xB875, 0xF7D1].iter().map(|&r| r as f64 / 2048.0 * in_hg).collect();
    let want_y: Vec<f64> = [0x74D8, 0x8A56, 0xA241].iter().map(|&r| r as f64 / 256.0).collect();
    assert_eq!((&h.bp.x, &h.bp.y), (&want_x, &want_y));
    // 30.98 inHg (sea level and above) reads 162.25 Hz.
    assert_eq!(h.bp.eval(0xF7D1 as f64 / 2048.0 * in_hg), 0xA241 as f64 / 256.0);
    // The part thermistor, degC and kohm in the file: 20 °C is 293.15 K and 37 300 ohm; the ends
    // clamp.
    assert_eq!(h.thermistor.origin, Origin::Part);
    assert_eq!((h.thermistor.x[0], h.thermistor.y[0]), (293.15, 37_300.0));
    assert_eq!(h.thermistor.eval(250.0), 37_300.0);
    assert_eq!(h.thermistor.eval(500.0), 1_180.0);
    assert_eq!(h.throttle_cd.origin, Origin::Model);
    assert!((h.throttle_leak_kgs - 0.5 * lb_min).abs() < 1e-15);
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
        let r = s.build("a9l-stock", &[&common::gufb_cal()]).unwrap_err();
        assert_eq!(r.fields(), vec!["induction.manifold_volume"], "{r}");
        assert!(r.problems[0].reason.contains(reason), "{r}");
        assert_eq!(r.problems[0].layer, "engine ford-302-ho-1989");
        assert!(r.to_string().contains("induction.manifold_volume"));

        // An override supplies it, and the build lists what was overridden.
        let build = read("builds/a9l-stock.toml")
            + "\n[overrides]\n\"induction.manifold_volume\" = { v = 3.5, unit = \"L\", label = \"INFERENCE\", src = \"test\" }\n";
        s.add_str(&build, "builds/a9l-stock.toml").unwrap();
        let b = s.build("a9l-stock", &[&common::gufb_cal()]).unwrap_or_else(|r| panic!("{r}"));
        assert_eq!(b.overridden, vec!["induction.manifold_volume"]);
        assert!((b.engine.manifold_m3 - 0.0035).abs() < 1e-15);
    }
}

#[test]
fn t4j1_on_boa_is_refused_for_exactly_the_plans_list() {
    // Plan §6.6 status: "regulator base pressure, EGO count, idle-valve kind and curve, throttle
    // Cd and leak, TPS swing, BP curve, exhaust back-pressure, the vehicle file, and the T4J1
    // ledger itself". The ledger shows up as the strategy and as each cal:T4J1 override. The EGO
    // count and the idle-valve kind left the list when the BOA's own modules answered them (1GAA
    // and BABY: two HEGOs, a bypass valve on a 160 Hz duty; research
    // boa-definition/GTAS4.md section 13).
    let r = set().build("t4j1-on-boa", &[&common::gufb_cal()]).unwrap_err();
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
    let r = s.build("a9l-stock", &[&common::gufb_cal()]).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "hardware" && p.reason.contains("fits")), "{r}");
}

#[test]
fn a_cal_reference_must_name_the_right_curve() {
    let mut s = set();
    let h = read("hardware/mustang-50-sefi-maf-1989.toml").replace("cal:A9L@0x8DE2", "cal:A9L@0x9B30");
    s.add_str(&h, "hardware/mustang-50-sefi-maf-1989.toml").unwrap();
    let r = s.build("a9l-stock", &[&common::gufb_cal()]).unwrap_err();
    assert_eq!(r.fields(), vec!["maf.curve"], "{r}");
    assert!(r.problems[0].reason.contains("not maf.curve"), "{r}");
}

/// The A9L ledger with the curve at `addr` replaced by `edit` of it.
fn a9l_ledger_with(addr: u16, edit: impl Fn(LedgerCurve<'static>) -> LedgerCurve<'static>) -> Ledger<'static> {
    let curves: Vec<LedgerCurve> = common::gufb_cal().curves.iter().map(|c| if c.addr == addr { edit(*c) } else { *c }).collect();
    Ledger { curves, ..common::gufb_cal() }
}

/// A ledger curve is checked against its role like a curve in a file: wrong quantities, a
/// reversed curve with no monotonic middle, and a unit the loader does not know are refused.
#[test]
fn ledger_curves_are_checked_against_their_role() {
    let cases: [(u16, LedgerCurve, &str, &str); 3] = {
        let maf = *common::gufb_cal().curve_at(0x8DE2).unwrap();
        let bp = *common::gufb_cal().curve_at(0x8C78).unwrap();
        [
            (0x8DE2, LedgerCurve { x_unit: "degC", ..maf }, "maf.curve", "gives K to kg/s, expected V to kg/s"),
            (0x8C78, LedgerCurve { raw: &[(0xA241, 0xF7D1), (0x8A56, 0x78A3), (0x74D8, 0xB875)], ..bp }, "bp.curve", "is read backwards, but its inHg are not strictly monotonic"),
            (0x8DE2, LedgerCurve { y_unit: "furlong", ..maf }, "maf.curve", "the ledger names a unit the loader does not know"),
        ]
    };
    for (addr, curve, field, why) in cases {
        let ledger = a9l_ledger_with(addr, |_| curve);
        let r = set().build("a9l-stock", &[&ledger]);
        refused_for(&r, field, why);
        assert_eq!(r.unwrap_err().fields(), vec![field]);
    }
    // The unedited copy resolves.
    set().build("a9l-stock", &[&a9l_ledger_with(0x8DE2, |c| c)]).unwrap_or_else(|r| panic!("{r}"));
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
    for c in common::gufb_cal().curves {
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

/// The A9L build with `edit` applied to one file's text (`rel`), resolved.
fn build_with(rel: &str, edit: impl Fn(String) -> String) -> Result<Build, Refusal> {
    let mut s = set();
    s.add_str(&edit(read(rel)), rel).unwrap_or_else(|r| panic!("{r}"));
    s.build("a9l-stock", &[&common::gufb_cal()])
}

#[track_caller]
fn refused_for(r: &Result<Build, Refusal>, field: &str, why: &str) {
    match r {
        Ok(_) => panic!("{field}: built"),
        Err(r) => assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(why)), "{field} / {why}: {r}"),
    }
}

const HW: &str = "hardware/mustang-50-sefi-maf-1989.toml";
const THERMISTOR_PART: &str = "x_unit = \"degC\"\ny_unit = \"kohm\"\nx = [20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120]\ny = [37.30, 24.27, 16.15, 10.97, 7.60, 5.37, 3.84, 2.80, 2.07, 1.55, 1.18]";

#[test]
fn curves_resolve_to_their_roles_axes_in_si() {
    let stock = set().build("a9l-stock", &[&common::gufb_cal()]).unwrap().hardware.thermistor;
    assert!(read(HW).contains(THERMISTOR_PART));
    // The same part written in °F and ohm, X descending: the same curve once resolved.
    let deg_f = "x_unit = \"degF\"\ny_unit = \"ohm\"\nx = [248, 230, 212, 194, 176, 158, 140, 122, 104, 86, 68]\ny = [1180, 1550, 2070, 2800, 3840, 5370, 7600, 10970, 16150, 24270, 37300]";
    let b = build_with(HW, |s| s.replace(THERMISTOR_PART, deg_f)).unwrap_or_else(|r| panic!("{r}"));
    let t = &b.hardware.thermistor;
    assert_eq!((t.x_unit.as_str(), t.y_unit.as_str(), t.y.len()), ("K", "ohm", 11));
    for i in 0..11 {
        assert!((t.x[i] - stock.x[i]).abs() < 1e-9 && (t.y[i] - stock.y[i]).abs() < 1e-9, "point {i}: {:?} vs {:?}", (t.x[i], t.y[i]), (stock.x[i], stock.y[i]));
    }
    // A curve in the wrong quantities is refused, naming the role's axes.
    let wrong = "[maf.curve]\norigin = \"part\"\nlabel = \"INFERENCE\"\nx_unit = \"degC\"\ny_unit = \"ohm\"\nx = [0, 100]\ny = [5, 6]";
    let maf = "[maf.curve]\norigin = \"cal:A9L@0x8DE2\"\nlabel  = \"INFERENCE\"";
    assert!(read(HW).contains(maf));
    refused_for(&build_with(HW, |s| s.replace(maf, wrong)), "maf.curve", "are K to ohm, expected V to kg/s");
    // Right quantities, wrong way round: also refused.
    refused_for(&build_with(HW, |s| s.replace(THERMISTOR_PART, "x_unit = \"kohm\"\ny_unit = \"degC\"\nx = [1, 2]\ny = [90, 70]")), "thermistor.curve", "expected K to ohm");
    // The A9L thermistor function maps A/D counts to temperature through the module's input
    // network, so it cannot stand in for the part's temperature-to-resistance curve.
    let cal = build_with(HW, |s| s.replace(&format!("origin = \"part\"\nlabel  = \"INFERENCE\"\nsrc    = \"S-FFI-ECT rows 20-120 C (one secondary article, +-15 %); matches tables.md:178-193 there\"\n{THERMISTOR_PART}"), "origin = \"cal:A9L@0x8DB0\"\nlabel = \"INFERENCE\""));
    refused_for(&cal, "thermistor.curve", "input network");
}

#[test]
fn fields_in_the_wrong_kind_of_unit_are_refused() {
    let eng = "engines/ford-302-ho-1989.toml";
    refused_for(&build_with(eng, |s| s.replace("bore             = { v = 101.6, unit = \"mm\"", "bore             = { v = 101.6, unit = \"kg\"")), "geometry.bore", "unit kg is kg, expected m");
    refused_for(&build_with(HW, |s| s.replace("bore      = { v = 60, unit = \"mm\"", "bore      = { v = 60, unit = \"s\"")), "throttle.bore", "expected m");
}

#[test]
fn value_checks_name_the_field() {
    let eng = "engines/ford-302-ho-1989.toml";
    let rows: [(&str, &str, &str, &str, &str); 10] = [
        (eng, "cylinders        = { v = 8,", "cylinders        = { v = 8.5,", "geometry.cylinders", "whole number"),
        (eng, "v = [1, 3, 7, 2, 6, 5, 4, 8]", "v = [1, 3, 7, 2, 6, 5, 4, 4]", "geometry.firing_order", "permutation of 1..8"),
        (eng, "compression      = { v = 9.0,", "compression      = { v = 0.9,", "geometry.compression", "must be above 1"),
        (eng, "rod_length       = { v = 129.3,", "rod_length       = { v = 30,", "geometry.rod_length", "half the stroke"),
        (eng, "ivc_abdc        = { v = 60,", "ivc_abdc        = { v = 200,", "cam.ivc_abdc", "within 0..180"),
        (eng, "bore             = { v = 101.6,", "bore             = { v = -1,", "geometry.bore", "must be positive"),
        (HW, "wot_counts    = { v = 731,", "wot_counts    = { v = 100,", "tps.wot_counts", "above tps.closed_counts"),
        (HW, "count          = { v = 8,", "count          = { v = 0,", "injectors.count", "whole number"),
        ("vehicles/mustang-50-t5-1989.toml", "efficiency  = { v = 0.92,", "efficiency  = { v = 1.2,", "driveline.efficiency", "at most 1"),
        ("vehicles/mustang-50-t5-1989.toml", "radius = { v = 0.316,", "radius = { v = 0,", "wheels.radius", "must be positive"),
    ];
    for (rel, from, to, field, why) in rows {
        assert!(read(rel).contains(from), "{rel}: {from}");
        refused_for(&build_with(rel, |s| s.replace(from, to)), field, why);
    }
    // Environment ranges.
    let env = |extra: &str| Environment::from_doc(&Doc::parse(&format!("schema = \"environment/1\"\nid = \"e\"\n{extra}"), "e").unwrap());
    let has = |r: Result<Environment, Refusal>, field: &str, why: &str| {
        let r = r.unwrap_err();
        assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(why)), "{r}");
    };
    has(env("[air]\nrh = { v = 150, unit = \"%\", label = \"INFERENCE\" }\n"), "air.rh", "0..100 %");
    has(env("[fuel]\nron = { v = 91, unit = \"RON\", label = \"FACT\" }\nmon = { v = 93, unit = \"MON\", label = \"FACT\" }\n"), "fuel.mon", "MON above RON");
    // Each schema reader refuses the others' files.
    let hw = set().get(Schema::Hardware, "mustang-50-sefi-maf-1989").unwrap().clone();
    let r = EngineDef::from_doc(&hw).unwrap_err();
    assert_eq!((r.fields(), r.problems[0].reason.as_str()), (vec!["schema"], "is hardware/1, expected engine/1"));
    let r = VehicleDef::from_doc(&hw).unwrap_err();
    assert_eq!(r.problems[0].reason, "is hardware/1, expected vehicle/1");
}

#[test]
fn overrides_reach_every_layer_and_only_known_paths() {
    let build = "builds/a9l-stock.toml";
    let with = |overrides: &str, vehicle_mass_unknown: bool| {
        let mut s = set();
        if vehicle_mass_unknown {
            let v = read("vehicles/mustang-50-t5-1989.toml").replace("mass = { v = 1550, unit = \"kg\", label = \"INFERENCE\",", "mass = { unit = \"kg\", label = \"UNKNOWN\",");
            s.add_str(&v, "vehicles/mustang-50-t5-1989.toml").unwrap();
        }
        s.add_str(&format!("{}\n[overrides]\n{overrides}\n", read(build)), build).unwrap();
        s.build("a9l-stock", &[&common::gufb_cal()])
    };
    // A vehicle field: refused while UNKNOWN, supplied by an override.
    refused_for(&with("", true), "body.mass", "UNKNOWN in the file; supply it in the build's [overrides]");
    let b = with("\"body.mass\" = { v = 1500, unit = \"kg\", label = \"INFERENCE\", src = \"test\" }", true).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((b.vehicle.mass_kg, b.overridden.clone()), (1500.0, vec!["body.mass".to_string()]));
    // A misspelt path is refused, not recorded as overridden.
    refused_for(&with("\"induction.manifold_volum\" = { v = 3.0, unit = \"L\", label = \"INFERENCE\", src = \"test\" }", false), "induction.manifold_volum", "not one the plant reads");
    refused_for(&with("\"bodywork.mass\" = { v = 3.0, unit = \"kg\", label = \"INFERENCE\", src = \"test\" }", false), "bodywork.mass", "not an engine, hardware or vehicle path");
    // A path the plant reads only when present may be added.
    let b = with("\"injectors.rated_pressure\" = { v = 3.0, unit = \"bar\", label = \"INFERENCE\", src = \"test\" }", false).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(b.hardware.injector_rated_pa, 3.0e5);
    // A curve override is a cal: reference.
    refused_for(&with("\"bp.curve\" = { v = 1.0, label = \"INFERENCE\", src = \"test\" }", false), "bp.curve", "a curve override is a cal: reference");
}

#[test]
fn load_dir_checks_directory_and_file_name() {
    let dir = std::env::temp_dir().join(format!("eec-emu-defs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("engines")).unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.join("engines").join(name), text).unwrap();
    write("x.toml", "schema = \"engine/1\"\nid = \"y\"\n");
    write("h.toml", "schema = \"hardware/1\"\nid = \"h\"\nfits = \"x\"\n");
    write("ok.toml", "schema = \"engine/1\"\nid = \"ok\"\n");
    let r = DefSet::load_dir(&dir).unwrap_err();
    let got: Vec<(&str, &str, &str)> = r.problems.iter().map(|p| (p.layer.as_str(), p.field.as_str(), p.reason.as_str())).collect();
    assert_eq!(
        got,
        vec![("engines/h.toml", "schema", "hardware/1 file in engines/"), ("engines/x.toml", "id", "id 'y' differs from the file name 'x'")],
        "{r}"
    );
    std::fs::remove_file(dir.join("engines/x.toml")).unwrap();
    std::fs::remove_file(dir.join("engines/h.toml")).unwrap();
    assert_eq!(DefSet::load_dir(&dir).unwrap().docs.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Plan §6 prints the example files. Each must load as printed.
#[test]
fn the_plans_section_6_examples_parse() {
    let plan = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/plans/engine-physics.md")).unwrap();
    let start = plan.find("\n## 6. Definition format").expect("§6");
    let end = start + plan[start..].find("\n## 7.").expect("§7");
    let mut blocks = Vec::new();
    let mut rest = &plan[start..end];
    while let Some(i) = rest.find("```toml\n") {
        let body = &rest[i + 8..];
        let j = body.find("```").expect("closing fence");
        blocks.push(&body[..j]);
        rest = &body[j + 3..];
    }
    assert_eq!(blocks.len(), 5, "§6.2 to §6.6");
    for b in &blocks {
        Doc::parse(b, "plan §6").unwrap_or_else(|r| panic!("{r}"));
    }
    // §6.3 is the A9L car's hardware, and the build from it resolves.
    let hw = blocks.iter().find(|b| b.contains("id     = \"mustang-50-sefi-maf-1989\"")).expect("§6.3");
    let mut s = set();
    s.add_str(hw, HW).unwrap();
    s.build("a9l-stock", &[&common::gufb_cal()]).unwrap_or_else(|r| panic!("{r}"));
}

/// Format F4 (boost plan B1): an engine file may carry a `[boost]` section; its `kind` is turbo or
/// roots, every field labelled, and a field with no label is refused as any other. Since B2 a
/// kind needs its parts: `roots` with no blower, or (since B3) `turbo` with no turbo, is refused naming them.
#[test]
fn a_boost_section_parses_with_labels() {
    use eec_emu::defs::{BoostKind, PlantDef};
    // An engine with no [boost] of its own to add one to.
    let base = read("engines/ford-cosworth-boa-2.9-24v.toml");
    let with = |extra: &str| Doc::parse(&format!("{base}\n[boost]\n{extra}\n"), "yb").and_then(|d| PlantDef::from_doc(&d));
    let roots = with(r#"kind = { v = "roots", label = "FACT", src = "test" }"#).unwrap_err();
    assert!(roots.names("boost.blower_displacement") && roots.names("boost.drive_ratio"), "{roots}");
    let sc = PlantDef::from_doc(&Doc::parse(&read("engines/ford-essex-3.8-sc-1994.toml"), "sc").unwrap()).unwrap();
    assert_eq!(sc.boost, Some(BoostKind::Roots));
    // Since B3 a turbo needs its parts too, and the YB file carries them.
    let turbo = with(r#"kind = { v = "turbo", label = "FACT", src = "test" }"#).unwrap_err();
    assert!(turbo.names("boost.turbine_c0") && turbo.names("boost.wastegate_crack"), "{turbo}");
    let yb = PlantDef::from_doc(&Doc::parse(&read("engines/ford-cosworth-yb-2.0-turbo.toml"), "yb").unwrap()).unwrap();
    assert_eq!((yb.boost, yb.turbo.is_some(), yb.roots.is_some()), (Some(BoostKind::Turbo), true, false));
    assert!(with(r#"kind = { v = "twin", label = "FACT", src = "test" }"#).unwrap_err().names("boost.kind"));
    assert!(with(r#"kind = { v = "turbo" }"#).is_err(), "a field with no label is refused");
    let a9l = PlantDef::from_doc(&Doc::parse(&read("engines/ford-302-ho-1989.toml"), "302").unwrap()).unwrap();
    assert_eq!((a9l.boost, a9l.turbo.is_none(), a9l.roots.is_none()), (None, true, true), "a naturally aspirated engine has no [boost]");
}

/// EEC-V V4b: each engine ledger links its car (`[application.*] vehicle_def`); the stand-in
/// file holds the plant's old default car exactly, so the ledgers on it drive as they did, and
/// the Mustang file gives the same numbers for A9L. The VSS scale is 0.9 mph per Hz in both.
#[test]
fn engine_ledgers_link_their_vehicles() {
    use eec_emu::ledger::LedgerRef;
    let lib = common::library();
    for (strategy, want) in [
        ("GUFB", "mustang-50-t5-1989"),
        ("ATAFF", "mondeo-2.5-v6-mtx75-1997"),
        ("58665f2f", "generic-rwd-manual-5"),
        ("50a1cbf8", "generic-rwd-manual-5"),
        ("CZAW0-e708e5b1", "generic-rwd-manual-5"),
        ("GHAJ0", "generic-rwd-manual-5"),
    ] {
        let l = lib.ledgers.iter().find(|l| l.strategy == strategy).unwrap_or_else(|| panic!("{strategy}"));
        let cfg = eec_emu::engine::EngineConfig::for_ledger(LedgerRef::new(l.clone()).unwrap()).unwrap_or_else(|e| panic!("{strategy}: {e}"));
        let v = cfg.vehicle.as_ref().unwrap_or_else(|| panic!("{strategy}: no vehicle"));
        assert_eq!(v.id, want, "{strategy}");
    }
    let s = set();
    for id in ["generic-rwd-manual-5", "mustang-50-t5-1989"] {
        let v = eec_emu::defs::VehicleDef::from_doc(s.get(Schema::Vehicle, id).unwrap()).unwrap();
        assert_eq!((v.gears.clone(), v.final_drive, v.driveline_efficiency, v.wheel_radius_m, v.mass_kg, v.cda_m2, v.crr), (vec![2.95, 1.94, 1.34, 1.00, 0.63], 2.73, 0.92, 0.316, 1550.0, 0.72, 0.012), "{id}");
        assert!((v.vss_mph_per_hz().unwrap() - 0.9).abs() < 1e-12, "{id}");
    }
}

fn transmission(edit: impl Fn(String) -> String) -> Result<TransmissionDef, Refusal> {
    let text = edit(read("transmissions/4r70w.toml"));
    TransmissionDef::from_doc(&Doc::parse(&text, "transmissions/4r70w.toml")?)
}

fn refused_naming(r: Result<TransmissionDef, Refusal>, field: &str, why: &str) {
    let r = r.expect_err("refused");
    assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(why)), "{field} / {why}: {r}");
}

/// Automatics T1: the 4R70W file reads into its gears, lever, solenoids, truth table, converter
/// and sensors, in SI.
#[test]
fn transmission_file_parses() {
    let near = [root()];
    let near: Vec<&std::path::Path> = near.iter().map(|p| p.as_path()).collect();
    let t = TransmissionDef::find(&near, "4r70w").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((t.forward.clone(), t.reverse), (vec![2.84, 1.55, 1.00, 0.70], 2.32));
    assert_eq!(t.lever.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["P", "R", "N", "OD", "2", "1"]);
    assert_eq!((t.default_lever, t.lever[0].park, t.lever[1].drive, t.lever[3].drive), (0, true, Drive::Reverse, Drive::Forward));
    assert_eq!((t.lever[4].hold_gear, t.lever[4].max_gear, t.lever[5].max_gear), (None, Some(2), Some(2)));
    let table = t.shift.as_ref().unwrap();
    assert_eq!(table.solenoids, ["ss1", "ss2"]);
    let gears: Vec<_> = [[true, false], [false, false], [false, true], [true, true]].iter().map(|p| table.gear_for(p)).collect();
    assert_eq!(gears, [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(table.failsafe_gear(), Some(2));
    let tcc = t.solenoid("tcc").unwrap();
    assert_eq!((tcc.kind, tcc.apply_duty, tcc.release_duty), (SolenoidKind::Pwm, Some(0.9), Some(0.2)));
    assert_eq!(t.solenoid("epc").unwrap().kind, SolenoidKind::Vfs);
    // K-factor in rpm per root N*m: 140 per root lbf*ft is about 120.
    assert!((t.converter.k_factor.eval(0.0) - 120.23).abs() < 0.01, "{}", t.converter.k_factor.eval(0.0));
    assert_eq!((t.converter.torque_ratio.eval(0.0), t.converter.torque_ratio.eval(0.9)), (2.0, 1.0));
    let lock = t.converter.lockup.as_ref().unwrap();
    assert_eq!((lock.gears.clone(), lock.capacity_nm, lock.apply_time_s), (vec![2, 3, 4], 600.0, 0.5));
    assert_eq!(t.range_resistance_ohm.as_deref(), Some(&[4188.0, 1448.0, 734.0, 402.0, 211.0, 87.0][..]));
    let tft = t.tft.as_ref().unwrap();
    assert!((tft.curve.eval(293.15) - 37_000.0).abs() < 1e-6);
    assert_eq!((tft.rise_over_coolant_k, tft.time_constant_s, t.oss_pulses_per_rev, t.tss_pulses_per_rev), (0.0, 600.0, Some(6), None));
    assert!(t.hydraulic.is_empty());
    // Typed refusals name the field.
    refused_naming(transmission(|s| s.replace("[lever.N]\ndrive = { v = \"none\"", "[lever.N]\ndrive = { v = \"sideways\"")), "lever.N.drive", "sideways");
    refused_naming(transmission(|s| s.replace("[lever.2]\ndrive    = { v = \"forward\", label = \"FACT\", src = \"S-MK8-OBD solenoid chart: manual 2 commands off/off (2nd)\" }\n", "[lever.2]\ndrive    = { v = \"forward\", label = \"FACT\", src = \"x\" }\nhold_gear = { v = 5, label = \"FACT\", src = \"x\" }\n")), "lever.2.hold_gear", "1..4");
    refused_naming(transmission(|s| s.replace("park  = { v = true,", "park  = { v = true, label = \"FACT\" }\nspin = { v = 1,")), "lever.P.spin", "not a transmission field");
    refused_naming(transmission(|s| s.replace("[lever.R]\ndrive = { v = \"reverse\"", "[lever.R]\npark = { v = true, label = \"FACT\" }\ndrive = { v = \"reverse\"")), "lever.R.park", "drives nothing");
    refused_naming(transmission(|s| s.replace("[[1, 1, 0], [2, 0, 0]", "[[1, 1, 0], [2, 1, 0]")), "shift.table", "listed twice");
    refused_naming(transmission(|s| s.replace("x      = [0.0, 0.85, 1.0]", "x      = [0.0, 0.85, 1.0]\nz = 1")), "converter.torque_ratio.z", "not a curve key");
    refused_naming(transmission(|s| s.replace("y_unit = \"rpm/sqrt(lbf*ft)\"", "y_unit = \"rpm\"")), "converter.k_factor", "expected 1 to rpm/sqrt(N*m)");
    // Review fixes: a K of 0 would divide by 0; a speed ratio past 1 is not one.
    refused_naming(transmission(|s| s.replace("y      = [140, 142,", "y      = [0, 142,")), "converter.k_factor", "every y is positive");
    refused_naming(transmission(|s| s.replace("x      = [0.0, 0.85, 1.0]", "x      = [0.0, 0.85, 1.5]")), "converter.torque_ratio", "speed ratio 0..1");
    // Every forward position capped at 2nd leaves 3rd and 4th unreachable.
    refused_naming(transmission(|s| s.replace("[lever.OD]\ndrive = { v = \"forward\", label = \"FACT\", src = \"S-MK8-OBD: all four gears by the shift solenoids\" }", "[lever.OD]\ndrive = { v = \"forward\", label = \"FACT\", src = \"x\" }\nmax_gear = { v = 2, label = \"FACT\", src = \"x\" }")), "lever.positions", "no forward position reaches gear 4");
}

/// Review fixes (automatics T1): hydraulic rows shift once from each gear, and down below up.
#[test]
fn hydraulic_rows_are_checked() {
    let row = |name: &str, from: u8, up: &str, down: &str| {
        format!(
            "[hydraulic.{name}]\nfrom = {{ v = {from}, label = \"INFERENCE\", src = \"x\" }}\nto = {{ v = {}, label = \"INFERENCE\", src = \"x\" }}\n[hydraulic.{name}.up]\norigin = \"model\"\nlabel = \"INFERENCE\"\nsrc = \"x\"\nx_unit = \"1\"\ny_unit = \"rpm\"\nx = [0.0, 1.0]\ny = {up}\n[hydraulic.{name}.down]\norigin = \"model\"\nlabel = \"INFERENCE\"\nsrc = \"x\"\nx_unit = \"1\"\ny_unit = \"rpm\"\nx = [0.0, 1.0]\ny = {down}\n",
            from + 1
        )
    };
    let with = |rows: String| transmission(move |s| format!("{s}\n{rows}"));
    with(row("a", 1, "[600, 1500]", "[400, 1000]")).unwrap_or_else(|r| panic!("{r}"));
    refused_naming(with(row("a", 1, "[600, 1500]", "[700, 1000]")), "hydraulic.a.down", "below up");
    refused_naming(with(format!("{}{}", row("a", 1, "[600, 1500]", "[400, 1000]"), row("b", 1, "[600, 1500]", "[400, 1000]"))), "hydraulic.b.from", "a second hydraulic shift from gear 1");
}

/// Automatics T1: a vehicle names its gears (a manual) or its transmission file, exactly one.
#[test]
fn vehicle_names_gears_or_a_transmission_not_both() {
    let base = read("vehicles/mustang-50-t5-1989.toml");
    let link = "transmission = { v = \"4r70w\", label = \"FACT\", src = \"test\" }\n";
    let vehicle = |text: &str| VehicleDef::from_doc(&Doc::parse(text, "vehicles/test.toml").unwrap());
    let manual = vehicle(&base).unwrap();
    assert_eq!((manual.gears.len(), manual.transmission.clone()), (5, None));
    let both = base.replace("[driveline]\n", &format!("[driveline]\n{link}"));
    assert!(vehicle(&both).unwrap_err().problems.iter().any(|p| p.field == "driveline.gears" && p.reason.contains("not both")));
    let gears_line = base.lines().find(|l| l.starts_with("gears")).unwrap().to_string();
    let auto = both.replace(&format!("{gears_line}\n"), "");
    let a = vehicle(&auto).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((a.gears.len(), a.transmission.as_deref()), (0, Some("4r70w")));
    let neither = base.replace(&format!("{gears_line}\n"), "");
    assert!(vehicle(&neither).unwrap_err().names("driveline.gears"));
    let bad = auto.replace("v = \"4r70w\"", "v = \"../4r70w\"");
    assert!(vehicle(&bad).unwrap_err().names("driveline.transmission"));
}

/// Automatics T1: a shift table must say what the box does with no power.
#[test]
fn shift_table_needs_a_failsafe_row() {
    refused_naming(transmission(|s| s.replace("[2, 0, 0], ", "")), "shift.table", "failsafe");
    // Without a table and with no hydraulic shifts, gears past the first cannot be reached.
    let r = transmission(|s| {
        let start = s.find("[shift]").unwrap();
        let end = s.find("[converter]").unwrap();
        format!("{}{}", &s[..start], &s[end..])
    });
    refused_naming(r, "hydraulic", "gear 2");
}

/// Automatics T10: the other Ford automatics read as transmission files and behave as their
/// kind: the E4OD's all-off failsafe is 4th; the AOD shifts on speed alone, D holds out
/// overdrive and its direct drive closes the converter's path in 3rd and 4th with no solenoid;
/// the A4LD reaches 4th only with its 3-4 solenoid on.
#[test]
fn the_other_automatics_read_and_behave() {
    use eec_emu::gearbox::{lockup_target, range, Range};
    let near = [root()];
    let near: Vec<&std::path::Path> = near.iter().map(|p| p.as_path()).collect();
    let def = |id: &str| TransmissionDef::find(&near, id).unwrap_or_else(|e| panic!("{id}: {e}"));
    let off = |_: &str| false;
    let e4od = def("e4od");
    assert_eq!((e4od.forward.clone(), e4od.reverse, e4od.shift.as_ref().unwrap().failsafe_gear()), (vec![2.71, 1.538, 1.00, 0.71], 2.18, Some(4)));
    assert_eq!(range(&e4od, e4od.lever_index("OD").unwrap(), &|r: &str| r == "ss1", 1, 500.0, 0.2), Range::Forward(1));
    let aod = def("aod");
    assert!(aod.shift.is_none() && aod.solenoids.is_empty());
    let od = aod.lever_index("OD").unwrap();
    let mut g = 1;
    for rpm in [600.0, 1000.0, 1500.0, 1500.0] {
        if let Range::Forward(x) = range(&aod, od, &off, g, rpm, 0.0) {
            g = x;
        }
    }
    assert_eq!(g, 4, "up through the gears on speed");
    assert_eq!(range(&aod, aod.lever_index("D").unwrap(), &off, 3, 3000.0, 0.0), Range::Forward(3), "D holds out overdrive");
    assert_eq!((lockup_target(&aod, 0.0, Range::Forward(3)), lockup_target(&aod, 0.0, Range::Forward(2))), (1.0, 0.0), "direct drive in 3rd, none in 2nd");
    let a4ld = def("a4ld");
    let a4_od = a4ld.lever_index("OD").unwrap();
    assert_eq!(range(&a4ld, a4_od, &off, 3, 2000.0, 0.2), Range::Forward(3), "no 4th without the 3-4 solenoid");
    assert_eq!(range(&a4ld, a4_od, &|r: &str| r == "ss34", 3, 2000.0, 0.2), Range::Forward(4));
    assert_eq!((lockup_target(&a4ld, 1.0, Range::Forward(4)), lockup_target(&a4ld, 0.0, Range::Forward(4))), (1.0, 0.0));
}

/// Every automatic has a drive position: the forward position where the box picks every forward
/// gear (OD on the overdrive boxes), which the census selects where a manual car takes a gear.
#[test]
fn every_automatic_has_a_drive_position() {
    let near = [root()];
    let near: Vec<&std::path::Path> = near.iter().map(|p| p.as_path()).collect();
    for id in ["a4ld", "a4lde", "aod", "e4od", "4r70w"] {
        let t = TransmissionDef::find(&near, id).unwrap_or_else(|e| panic!("{id}: {e}"));
        let i = t.drive_position().unwrap_or_else(|| panic!("{id} has no drive position"));
        let p = &t.lever[i];
        assert_eq!((p.drive, p.hold_gear, p.max_gear), (eec_emu::defs::Drive::Forward, None, None), "{id}: {}", p.name);
    }
    let a4ld = TransmissionDef::find(&near, "a4ld").unwrap();
    assert_eq!(a4ld.lever[a4ld.drive_position().unwrap()].name, "OD");
}

/// The plant's inertia is the engine file's `friction.inertia` where the file gives one (the 5.0
/// and the 4.6 0.25, the 2.5 Duratec 0.16, all placeholders), and none where the file leaves it
/// UNKNOWN (the 4.0, the 3.8 SC, the YB): the plant then runs on its named stand-in
/// (cold-start-fixes.md, AGENTS.md rule 2).
#[test]
fn the_plant_reads_its_inertia_from_the_engine_file() {
    let inertia = |id: &str| PlantDef::from_doc(&Doc::parse(&read(&format!("engines/{id}.toml")), id).unwrap()).unwrap().inertia_kgm2;
    assert_eq!(inertia("ford-302-ho-1989"), Some(0.25));
    assert_eq!(inertia("ford-modular-4.6-sohc-2v"), Some(0.25));
    assert_eq!(inertia("ford-duratec-2.5-24v-v6"), Some(0.16));
    for id in ["ford-cologne-4.0-ohv-1993", "ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo"] {
        assert_eq!(inertia(id), None, "{id} leaves it UNKNOWN");
    }
    assert_eq!(eec_emu::engine::INERTIA_STAND_IN_KGM2, 0.25);
}

/// Build B4 (exit-cold-stall.md section 5): every engine file carries a pulse-mass saturation
/// acting in full to 25 degC and not from 30. The files with no module film trace carry Qi Ma 2005
/// Fig. 5.6's gamma (g against degC), as `[oil]` is carried, since no engine's own is known; build
/// B5 refitted it, with each engine's own module film in, for the 5.0 (A9L) and the Duratec (RUTH)
/// (module-film-models.md section 6; exit-cold-stall/refit_gamma_b5.py). The curve needs its
/// bounds and the film, and the bounds need the curve, each refusal naming the key.
#[test]
fn every_engine_file_carries_mas_pulse_saturation() {
    let plant = |text: &str, id: &str| Doc::parse(text, id).and_then(|d| PlantDef::from_doc(&d));
    let ids = ["ford-302-ho-1989", "ford-cologne-4.0-ohv-1993", "ford-cosworth-boa-2.9-24v", "ford-cosworth-bob-2.9-24v", "ford-cosworth-bob-2.9-24v-vis-switch", "ford-cosworth-yb-2.0-turbo", "ford-duratec-2.5-24v-v6", "ford-essex-3.8-sc-1994", "ford-modular-4.6-sohc-2v"];
    for id in ids {
        let p = plant(&read(&format!("engines/{id}.toml")), id).unwrap_or_else(|r| panic!("{r}"));
        let s = p.fuel_film.and_then(|f| f.pulse_saturation).unwrap_or_else(|| panic!("{id} has no pulse saturation"));
        let g: Vec<f64> = s.gamma.y.iter().map(|y| (y * 1e6).round()).collect();
        let c: Vec<f64> = s.gamma.x.iter().map(|x| (x - 273.15).round()).collect();
        let (want_c, want_g): (&[f64], &[f64]) = match id {
            "ford-302-ho-1989" => (&[-25.0, -20.0, -15.0, 10.0, 25.0, 30.0, 40.0], &[51.0, 56.0, 67.0, 82.0, 535.0, 535.0, 535.0]),
            "ford-duratec-2.5-24v-v6" => (&[-25.0, -20.0, -15.0, 10.0, 25.0, 30.0, 40.0], &[51.0, 57.0, 65.0, 94.0, 136.0, 136.0, 136.0]),
            _ => (&[-30.0, -25.0, -20.0, -15.0, -10.0, -5.0, 0.0, 25.0, 30.0, 40.0], &[500.0, 500.0, 500.0, 400.0, 350.0, 300.0, 250.0, 200.0, 200.0, 200.0]),
        };
        assert_eq!((c.as_slice(), g.as_slice()), (want_c, want_g), "{id}");
        assert_eq!((s.full_c, s.none_c), (25.0, 30.0), "{id}");
    }
    let base = read("engines/ford-302-ho-1989.toml");
    let fields = |r: eec_emu::defs::Refusal| r.problems.iter().map(|p| (p.field.clone(), p.reason.clone())).collect::<Vec<_>>();
    // No bounds: each is missing.
    let no_bounds: String = base.lines().filter(|l| !l.starts_with("fuel_pulse_saturation_")).collect::<Vec<_>>().join("\n");
    let r = fields(plant(&no_bounds, "x").unwrap_err());
    assert!(r.iter().any(|(f, _)| f == "plant.fuel_pulse_saturation_full") && r.iter().any(|(f, _)| f == "plant.fuel_pulse_saturation_none"), "{r:?}");
    // The bounds the wrong way round.
    let swapped = base.replace("fuel_pulse_saturation_none = { v = 30", "fuel_pulse_saturation_none = { v = 20");
    assert_eq!(fields(plant(&swapped, "x").unwrap_err()), [("plant.fuel_pulse_saturation_none".to_string(), "must be above plant.fuel_pulse_saturation_full".to_string())]);
    // The curve without the film.
    let no_film = ["[plant.fuel_vapour_share]", "[plant.fuel_film_tau]", "[plant.fuel_film_unburned]"].iter().fold(base.clone(), |t, h| {
        let i = t.find(&format!("\n{h}\n")).unwrap() + 1;
        let j = i + t[i..].find("\n\n").unwrap();
        format!("{}{}", &t[..i], &t[j + 2..])
    });
    let r = fields(plant(&no_film, "x").unwrap_err());
    assert!(r.iter().any(|(f, why)| f == "plant.fuel_pulse_saturation" && why.contains("needs the film")), "{r:?}");
    // Bounds without the curve.
    let i = base.find("\n[plant.fuel_pulse_saturation]\n").unwrap() + 1;
    let j = i + base[i..].find("\n\n").unwrap();
    let no_curve = format!("{}{}", &base[..i], &base[j + 2..]);
    let r = fields(plant(&no_curve, "x").unwrap_err());
    assert!(r.iter().any(|(f, _)| f == "plant.fuel_pulse_saturation"), "{r:?}");
}

/// Build B4 (exit-cold-stall.md section 6.9): u is taken so the plant's steady loss equals the fuel
/// Darnton found unaccounted for in a -15 degC start (S-DAR97 Fig. 4.3(b): 33 % at -15, 19 % at 1,
/// 9.5 % at 16 degC). With the pulse-mass saturation that loss is the saturation's share of DAR's
/// own pulse (about 36 mg) plus the used share's (1 - v) u; at 16 degC the saturation alone
/// already exceeds DAR's figure by 0.9 points and u is 0. The files whose cold film is their own
/// module's (build B5: the 5.0, the Duratec) carry the loss in the refitted saturation instead,
/// with u 0 below 16 degC (`module_film_engines_take_their_cold_film_from_their_module`).
#[test]
fn every_engine_files_steady_cold_loss_is_darntons() {
    use eec_emu::defs::PlantDef;
    let ids = ["ford-cologne-4.0-ohv-1993", "ford-cosworth-boa-2.9-24v", "ford-cosworth-bob-2.9-24v", "ford-cosworth-bob-2.9-24v-vis-switch", "ford-cosworth-yb-2.0-turbo", "ford-essex-3.8-sc-1994", "ford-modular-4.6-sohc-2v"];
    let m = 0.036;
    for id in ids {
        let p = PlantDef::from_doc(&Doc::parse(&read(&format!("engines/{id}.toml")), id).unwrap()).unwrap();
        let film = p.fuel_film.unwrap();
        for (c, dar, tol) in [(-15.0, 0.33, 0.005), (1.0, 0.19, 0.005), (16.0, 0.095, 0.01)] {
            let (v, _, u) = film.at(c, 1750.0);
            let used = film.saturation_at(c).map_or(1.0, |(g, w)| 1.0 - w * std::f64::consts::FRAC_2_PI * (m / g).atan());
            let loss = (1.0 - used) + used * (1.0 - v) * u;
            assert!((loss - dar).abs() <= tol, "{id} at {c} degC: steady loss {loss:.3}, DAR {dar}");
        }
    }
}

/// Build B5 (plan bob-plant-models.md answer 13; module-film-models.md sections 1.4, 3.3 and 6): the
/// 5.0's and the Duratec's port film below 30 degC is their own module's (A9L, RUTH) mapped onto the
/// plant's law at the module's after-start idle; the saturation refitted with it carries the whole
/// cold loss, so u is 0 below 16 degC; from 30 degC up every film value is as before, so warm runs
/// are unchanged.
#[test]
fn module_film_engines_take_their_cold_film_from_their_module() {
    use eec_emu::defs::PlantDef;
    let film = |id: &str| PlantDef::from_doc(&Doc::parse(&read(&format!("engines/{id}.toml")), id).unwrap()).unwrap().fuel_film.unwrap();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // (coolant, v, tau below fuel_film_ref_rpm) at the module's own idle points.
    for (id, points) in [
        ("ford-302-ho-1989", [(-17.5, 0.85, 2.94), (-4.4, 0.80, 3.14), (2.3, 0.77, 3.22), (22.1, 0.76, 3.51)]),
        ("ford-duratec-2.5-24v-v6", [(-17.6, 0.535, 1.93), (-5.4, 0.405, 2.07), (1.4, 0.37, 1.92), (21.1, 0.295, 1.86)]),
    ] {
        let f = film(id);
        for (c, v, tau) in points {
            let (fv, ftau, _) = f.at(c, 500.0);
            assert!(near(fv, v) && near(ftau, tau), "{id} at {c} degC: v {fv}, tau {ftau}");
        }
        for c in [-30.0, -20.0, -7.0, 0.0, 15.0] {
            assert_eq!(f.at(c, 500.0).2, 0.0, "{id}: u at {c} degC");
        }
        // From 30 degC up: the general film at 30 and 40 degC (S-COL96; the 5.0 keeps it above too),
        // RUTH's own above 30 degC as before; u as every file's.
        let general = film("ford-cologne-4.0-ohv-1993");
        for c in [30.0, 31.0, 40.0, 60.0, 88.0] {
            let (v, tau, u) = f.at(c, 1000.0);
            let g = general.at(c, 1000.0);
            if id == "ford-302-ho-1989" || c <= 30.0 {
                assert_eq!((v, tau), (g.0, g.1), "{id} at {c} degC");
            }
            assert_eq!(u, g.2, "{id} at {c} degC");
        }
    }
}

/// RUTH full build R11 (r11-plant-physics.md sections 2 and 3). The plant's rubbing friction is
/// the engine file's Chen-Flynn set where the file gives all four coefficients (the 5.0, the
/// Duratec), and none where `a` is UNKNOWN or the set is absent (the 4.0, the 3.8 SC, the YB, the
/// 4.6): the plant then runs on its labelled stand-in line. Every engine file gives the thermal
/// lump, coolant, oil and metal, and the lump's heat capacity is their sum. The 5.0's coefficients
/// gave the friction this repository's closed-cycle run reports at its rating (1.88 bar at 3000
/// rpm with a 55 bar peak: evidence/engine-physics/run_calibrated.txt) at its former a of 0.81
/// bar; refitted to the warm idle in the plant's own terms (0.92), 1.99.
#[test]
fn the_plant_reads_friction_and_the_thermal_lump_from_the_engine_file() {
    let plant = |id: &str| PlantDef::from_doc(&Doc::parse(&read(&format!("engines/{id}.toml")), id).unwrap()).unwrap();
    let f50 = plant("ford-302-ho-1989").friction.expect("the 5.0's Chen-Flynn set");
    assert_eq!((f50.chen_flynn.a, f50.chen_flynn.b, f50.stroke_m, f50.compression), (0.92e5, 0.006, 0.0762, 9.0));
    let w = 3000.0 * std::f64::consts::PI / 30.0;
    assert!((f50.fmep_pa(w, 55e5) / 1e5 - 1.99).abs() < 0.02, "{}", f50.fmep_pa(w, 55e5));
    // The estimated peak at wide-open throttle and best torque is inside the cycle runs' 52-59 bar.
    assert!((52e5..59e5).contains(&f50.peak_pressure_pa(100e3, 1.0)), "{}", f50.peak_pressure_pa(100e3, 1.0));
    // Motored (no burn), the manifold pressure compressed.
    assert!((f50.peak_pressure_pa(30e3, 0.0) - 30e3 * 9f64.powf(1.3)).abs() < 1.0);
    let duratec = plant("ford-duratec-2.5-24v-v6");
    assert_eq!(duratec.friction.map(|f| f.chen_flynn.a), Some(0.66e5));
    for id in ["ford-cologne-4.0-ohv-1993", "ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo", "ford-modular-4.6-sohc-2v"] {
        assert_eq!(plant(id).friction, None, "{id} leaves its friction UNKNOWN");
    }
    // The Duratec's lump from the manual's fills and mass: 4.75 l of coolant, 5.5 l of oil, 165 kg.
    let t = duratec.thermal.expect("the Duratec's [thermal]");
    assert!((t.coolant_m3 - 4.75e-3).abs() < 1e-9 && (t.oil_m3 - 5.5e-3).abs() < 1e-9 && t.metal_kg == 165.0 && t.metal_j_per_kg_k == 574.0, "{t:?}");
    assert!((t.heat_capacity_j_per_k() - 121_117.0).abs() < 1.0, "{}", t.heat_capacity_j_per_k());
    for id in ["ford-302-ho-1989", "ford-cologne-4.0-ohv-1993", "ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo", "ford-modular-4.6-sohc-2v"] {
        let c = plant(id).thermal.unwrap_or_else(|| panic!("{id} has no [thermal]")).heat_capacity_j_per_k();
        assert!((100_000.0..170_000.0).contains(&c), "{id}: {c:.0} J/K");
    }
    // One key of the four alone is refused, naming the missing ones.
    let partial = read("engines/ford-302-ho-1989.toml").replace("oil_volume ", "# oil_volume ");
    let refused = PlantDef::from_doc(&Doc::parse(&partial, "ford-302-ho-1989").unwrap()).unwrap_err();
    assert!(refused.problems.iter().any(|p| p.field == "thermal.oil_volume"), "{refused:?}");
}

/// The oil (friction-sources.md): every engine file the plant runs gives its `[oil]`, a 10W-30 on
/// Morgan's Walther constants with Darnton's exponent, so its friction at 20 degC is about 1.6
/// times the warm figure and at -10 degC about 2.3 times (the note's section 3b), and a start from
/// a 20 degC soak adds Burrows' 37 %, fading over 50 s of turning and returning over 50 s of
/// standing (starter-sources.md section 3). One key alone is refused, naming the others.
#[test]
fn the_plant_reads_the_oil_and_scales_friction_with_it() {
    let plant = |src: &str, id: &str| PlantDef::from_doc(&Doc::parse(src, id).unwrap());
    for id in ["ford-302-ho-1989", "ford-duratec-2.5-24v-v6", "ford-cosworth-bob-2.9-24v", "ford-cologne-4.0-ohv-1993", "ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo", "ford-modular-4.6-sohc-2v"] {
        let oil = plant(&read(&format!("engines/{id}.toml")), id).unwrap().oil.unwrap_or_else(|| panic!("{id} has no [oil]"));
        assert!((oil.viscosity_cst(100.0) - 10.3).abs() < 0.1, "{id}: {}", oil.viscosity_cst(100.0));
        let at90 = |t: f64| oil.ratio(t) / oil.ratio(90.0);
        assert!((at90(20.0) - 1.59).abs() < 0.02 && (at90(-10.0) - 2.32).abs() < 0.03, "{id}: {} {}", at90(20.0), at90(-10.0));
        assert!((oil.ratio(oil.reference_c) - 1.0).abs() < 1e-12);
        // Burrows' start ratio: 1.37 from a 20 degC soak, none from 45 degC up, held below -30.
        assert!((oil.start_ratio(20.0) - 1.37).abs() < 1e-9 && oil.start_ratio(90.0) == 1.0 && oil.start_ratio(-40.0) == 2.10, "{id}");
        assert!((oil.start_ratio(0.0) - (1.81 + (1.37 - 1.81) * 10.0 / 30.0)).abs() < 1e-9, "{id}");
        // Turning, the excess fades over start_decay (50 s); standing, it returns toward the
        // soak's over start_soak: a hot restart has none, a cold stall keeps most of it.
        let e0 = oil.start_ratio(20.0) - 1.0;
        assert!((oil.start_excess(e0, 20.0, true, 50.0) - e0 / std::f64::consts::E).abs() < 1e-9, "{id}");
        assert_eq!(oil.start_excess(0.0, 90.0, false, 5.0), 0.0, "{id}");
        assert!((oil.start_excess(0.0, 20.0, false, 50.0) - e0 * (1.0 - (-1.0f64).exp())).abs() < 1e-9, "{id}");
        // Outside the fits' range the oil is read at the nearer end.
        assert_eq!(oil.viscosity_cst(-60.0), oil.viscosity_cst(-40.0));
    }
    let src = read("engines/ford-302-ho-1989.toml");
    let partial = src.replace("walther_w2 ", "# walther_w2 ");
    let refused = plant(&partial, "ford-302-ho-1989").unwrap_err();
    assert!(refused.problems.iter().any(|p| p.field == "oil.walther_w2"), "{refused:?}");
    let no_start = src.replace("start_decay ", "# start_decay ");
    let refused = plant(&no_start, "ford-302-ho-1989").unwrap_err();
    assert!(refused.problems.iter().any(|p| p.field == "oil.start_decay"), "{refused:?}");
}

/// The cold burn (cold-combustion-sources.md): every engine file the closed-cycle model reads
/// gives its burn multiplier, 1 warm with 25 degC air and about 1.62 for a -20 degC soak (the
/// note's table); its torque map then holds MBT further advanced and a lower best torque per gram
/// as the burn slows, and a file without the keys keeps the warm map.
#[test]
fn the_plant_reads_the_cold_burn_and_its_map_follows_it() {
    let plant = |id: &str| PlantDef::from_doc(&Doc::parse(&read(&format!("engines/{id}.toml")), id).unwrap()).unwrap();
    for id in ["ford-302-ho-1989", "ford-duratec-2.5-24v-v6", "ford-cosworth-bob-2.9-24v-vis-switch", "ford-cologne-4.0-ohv-1993", "ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo"] {
        let b = plant(id).cold_burn.unwrap_or_else(|| panic!("{id} has no cold burn"));
        assert!((b.k(90.0, 25.0) - 1.0).abs() < 1e-9, "{id}");
        assert!((b.k(-20.0, -20.0) - 1.62).abs() < 0.01, "{id}: {}", b.k(-20.0, -20.0));
        assert!((b.k(20.0, 20.0) - 1.29).abs() < 0.01, "{id}: {}", b.k(20.0, 20.0));
    }
    let p = plant("ford-302-ho-1989");
    let map = p.torque_model.as_ref().unwrap();
    let (warm, cold) = (map.mbt(2000.0, 0.4, 1.0), map.mbt(2000.0, 0.4, 1.62));
    let best = |k: f64| map.torque_per_gram(2000.0, 0.4, map.mbt(2000.0, 0.4, k), k);
    eprintln!("302 at 2000 rpm, load 0.4: MBT {warm:.1} warm, {cold:.1} at k 1.62; best torque {:.3} of warm", best(1.62) / best(1.0));
    assert!(cold - warm > 15.0 && cold < 75.0, "MBT {warm} warm, {cold} cold");
    assert!((0.85..0.97).contains(&(best(1.62) / best(1.0))), "{}", best(1.62) / best(1.0));
    // The 4.6 has no [model]: no closed-cycle map and no cold burn.
    assert!(plant("ford-modular-4.6-sohc-2v").cold_burn.is_none());
}

/// The exhaust afterfire (r16-overrun-burble.md section 7): RUTH's engine files give it, and the
/// slug test lights what can burn in a pipe and nothing else, per Duratec charge (0.5 g of air):
/// - a rich misfire (λ 0.45, nothing burned): vapour about 4 % of the moles, the slug air: lights;
/// - a late burn at λ 1 with 2 % of its fuel left in its own burned gas: about 0.04 % vapour and
///   no oxygen to speak of: does not;
/// - a rich burn (λ 0.7) burned out: fuel left, its oxygen used: does not;
/// - a cut cylinder's film vapour at λ 3: under the lean limit: does not.
#[test]
fn the_exhaust_afterfire_lights_only_what_can_burn() {
    use eec_emu::defs::ExhaustDef;
    let plant = |id: &str| PlantDef::from_doc(&Doc::parse(&read(&format!("engines/{id}.toml")), id).unwrap()).unwrap();
    for id in ["ford-duratec-2.5-24v-v6", "ford-cosworth-bob-2.9-24v", "ford-cosworth-bob-2.9-24v-vis-switch"] {
        assert!(plant(id).exhaust.is_some(), "{id} gives its [exhaust]");
    }
    assert!(plant("ford-302-ho-1989").exhaust.is_none(), "no [exhaust], no afterfire");
    let x = plant("ford-duratec-2.5-24v-v6").exhaust.unwrap();
    let (afr, air) = (14.64, 0.5);
    let mol = |air_g: f64, burned_g: f64, fuel_g: f64| (air_g + burned_g) * 1e-3 / ExhaustDef::AIR_MOLAR_KG + fuel_g * 1e-3 / x.fuel_molar_kg;
    let rich_misfire = air / (afr * 0.45);
    assert!(x.flammable(rich_misfire, air, mol(air, 0.0, rich_misfire)), "a rich misfire lights");
    let late = air / afr;
    let burned = 0.98 * late;
    assert!(!x.flammable(late - burned, air - burned * afr, mol(air - burned * afr, burned * (1.0 + afr), late - burned)), "a late burn's trace does not");
    let rich = air / (afr * 0.7);
    assert!(!x.flammable(rich - air / afr, 0.0, mol(0.0, air + air / afr, rich - air / afr)), "a burned-out rich slug has no oxygen");
    let film = air / (afr * 3.0);
    assert!(!x.flammable(film, air, mol(air, 0.0, film)), "a cut cylinder's film vapour is too lean");
}

/// B3a (`docs/plans/bob-plant-models.md` 1b): `[induction.throttle_area]` reads into the plate's
/// area against its travel, and is refused, naming the curve with its reason, for: units that
/// are not a share and an area, travel outside 0-1, not ascending or not running 0 to 1, an area
/// not above 0 past the closed point, a curve beside a `[boost]` and a curve without the intake
/// keys.
#[test]
fn the_throttle_area_curve_is_read_or_refused() {
    use eec_emu::induction::{ThrottleArea, ThrottleAreaError};
    let bob = read("engines/ford-cosworth-bob-2.9-24v.toml");
    let path = IntakeDef::THROTTLE_AREA;
    let k = PlantDef::from_doc(&Doc::parse(&bob, "bob").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    let area = k.intake.unwrap().throttle_area.expect("the BOB file gives its throttle area");
    let d = IntakeDef::from_doc(&Doc::parse(&bob, "bob").unwrap()).unwrap().unwrap();
    // The last point is the file's wide-open area, unchanged: pi/4 x bore^2 x Cd.
    assert_eq!(area.wide_open(), std::f64::consts::PI / 4.0 * d.throttle_bore_m * d.throttle_bore_m * d.throttle_cd);
    let block_x = "x      = [0, 0.0639, 0.1277, 0.2554, 0.3831, 0.5109, 1]";
    let block_y = "y      = [0, 8.65e-06, 2.193e-05, 8.612e-05, 1.9177e-04, 2.8107e-04, 0.002261946710584651]";
    assert!(bob.contains(block_x) && bob.contains(block_y));
    let refused = |text: &str, why: &str| {
        let r = PlantDef::from_doc(&Doc::parse(text, "edited").unwrap()).expect_err(why);
        assert!(r.problems.iter().any(|p| p.field == path && p.reason.contains(why)), "{why}: {r}");
    };
    refused(&bob.replacen("x_unit = \"1\"\ny_unit = \"m2\"", "x_unit = \"1\"\ny_unit = \"m3\"", 1), "y_unit an area");
    refused(&bob.replacen("x_unit = \"1\"\ny_unit = \"m2\"", "x_unit = \"rpm\"\ny_unit = \"m2\"", 1), "x_unit is 1");
    refused(&bob.replace(block_x, "x      = [0, 0.0639, 0.1277, 0.2554, 0.3831, 0.5109, 1.2]"), &ThrottleAreaError::TravelOutside(1.2).to_string());
    refused(&bob.replace(block_x, "x      = [1, 0.5109, 0.3831, 0.2554, 0.1277, 0.0639, 0]"), &ThrottleAreaError::NotAscending.to_string());
    refused(&bob.replace(block_x, "x      = [0, 0.0639, 0.1277, 0.2554, 0.3831, 0.5109, 0.9]"), &ThrottleAreaError::Ends.to_string());
    refused(&bob.replace(block_y, "y      = [0, 0, 2.193e-05, 8.612e-05, 1.9177e-04, 2.8107e-04, 0.002261946710584651]"), &ThrottleAreaError::Area(0.0).to_string());
    refused(&bob.replace(block_y, "y      = [0, 8.65e-06, -2.193e-05, 8.612e-05, 1.9177e-04, 2.8107e-04, 0.002261946710584651]"), &ThrottleAreaError::Area(-2.193e-5).to_string());
    // Beside a [boost]: the charged engines take none yet.
    let curve: String = bob.lines().skip_while(|l| !l.starts_with("[induction.throttle_area]")).take_while(|l| !l.is_empty()).map(|l| format!("{l}\n")).collect();
    let sc = read("engines/ford-essex-3.8-sc-1994.toml");
    refused(&format!("{sc}\n{curve}"), "no throttle-area curve");
    // Without the intake keys it has nothing to replace.
    let keys: Vec<&str> = IntakeDef::KEYS.iter().map(|k| k.strip_prefix("induction.").unwrap()).collect();
    let bare: String = bob.lines().filter(|l| !keys.iter().any(|k| l.starts_with(&format!("{k} ")))).map(|l| format!("{l}\n")).collect();
    refused(&bare, "needs the [induction] intake keys");
    // The typed error beside the reader.
    assert_eq!(ThrottleArea::new(&[(0.0, 0.0), (1.0, 2e-3)]).map(|c| c.at(0.5)), Ok(1e-3));
}

/// B3b (`docs/plans/bob-plant-models.md` owner's answers 7-9): the BOB file's unmetered air, its
/// runners' vacuum chain and their second efficiency curve read as written, and each is refused,
/// naming the key with its reason: an area that is not one or not above 0, the chain's choices
/// misspelt, a stroke that ends before it starts, a reservoir missing a key, a chain key without
/// `runner_actuator`, a moved curve with no runners or no first curve, and the unmetered air or
/// the moved curve beside a `[boost]`.
#[test]
fn the_unmetered_air_and_the_vacuum_runners_are_read_or_refused() {
    use eec_emu::defs::{VacuumReservoir, VacuumRunner};
    let bob = read("engines/ford-cosworth-bob-2.9-24v.toml");
    let k = PlantDef::from_doc(&Doc::parse(&bob, "bob").unwrap()).unwrap_or_else(|r| panic!("{r}"));
    let d = k.intake.unwrap();
    assert_eq!(d.unmetered_air_area_m2, Some(4.43e-6));
    assert!(d.volumetric_efficiency_curve.is_some() && d.volumetric_efficiency_curve_moved.is_some());
    let vacuum = k.runner.clone().unwrap().vacuum.expect("the BOB's VIS is vacuum-operated");
    assert_eq!(vacuum, VacuumRunner { solenoid_normally_open: false, vacuum_to_moved: true, start_pa: 10e3, full_pa: 25e3, reservoir: Some(VacuumReservoir { volume_m3: 0.5e-3, check_valve: true, actuator_m3: 0.1e-3 }) });
    // The actuator's travel against vacuum, and the solenoid's sense.
    assert_eq!((vacuum.position_at(5e3), vacuum.position_at(17.5e3), vacuum.position_at(40e3)), (0.0, 0.5, 1.0));
    assert!(vacuum.passes(true) && !vacuum.passes(false));
    let refused = |text: &str, path: &str, why: &str| {
        let r = PlantDef::from_doc(&Doc::parse(text, "edited").unwrap()).expect_err(why);
        assert!(r.problems.iter().any(|p| p.field == path && p.reason.contains(why)), "{path} {why}: {r}");
    };
    let line = |key: &str| bob.lines().find(|l| l.starts_with(&format!("{key} "))).unwrap_or_else(|| panic!("{key}")).to_string();
    let without = |keys: &[&str]| -> String { bob.lines().filter(|l| !keys.iter().any(|k| l.starts_with(&format!("{k} ")))).map(|l| format!("{l}\n")).collect() };
    let um = line("unmetered_air_area");
    refused(&bob.replace(&um, &um.replace("unit = \"m2\"", "unit = \"m3\"")), IntakeDef::UNMETERED, "expected m2");
    refused(&bob.replace(&um, &um.replace("v = 4.43e-06", "v = 0")), IntakeDef::UNMETERED, "must be positive");
    let sol = line("runner_solenoid");
    refused(&bob.replace(&sol, &sol.replace("normally-closed", "shut")), "induction.runner_solenoid", "\"normally-open\" or \"normally-closed\"");
    let pos = line("runner_vacuum_position");
    refused(&bob.replace(&pos, &pos.replace("\"moved\"", "\"closed\"")), "induction.runner_vacuum_position", "\"moved\" or \"rest\"");
    let start = line("runner_vacuum_start");
    refused(&bob.replace(&start, &start.replace("v = 10,", "v = 30,")), "induction.runner_vacuum_start", "below where it ends");
    let act = line("runner_actuator");
    refused(&bob.replace(&act, &act.replace("\"vacuum\"", "\"electric\"")), "induction.runner_actuator", "not an actuator the plant models");
    refused(&without(&["runner_check_valve"]), "induction.runner_check_valve", "the reservoir needs it");
    refused(&without(&["runner_actuator"]), "induction.runner_solenoid", "needs induction.runner_actuator");
    refused(&without(&["runner_kind"]), "induction.runner_actuator", "needs induction.runner_kind");
    refused(&without(&["runner_kind"]), IntakeDef::VE_CURVE_MOVED, "needs switched runners");
    // The moved curve stands beside the first.
    let first: String = bob.lines().skip_while(|l| !l.starts_with("[induction.volumetric_efficiency_curve]")).take_while(|l| !l.is_empty()).map(|l| format!("{l}\n")).collect();
    refused(&bob.replace(&first, ""), IntakeDef::VE_CURVE_MOVED, "stands beside");
    // Beside a [boost]: the charged engines take neither yet.
    let moved: String = bob.lines().skip_while(|l| !l.starts_with("[induction.volumetric_efficiency_curve_moved]")).take_while(|l| !l.is_empty()).map(|l| if l.starts_with("src") { "src    = \"its sources are the BOB file's\"\n".to_string() } else { format!("{l}\n") }).collect();
    let sc = read("engines/ford-essex-3.8-sc-1994.toml");
    refused(&format!("{sc}\n{moved}"), IntakeDef::VE_CURVE_MOVED, "no efficiency curve yet");
    refused(&sc.replacen("[induction]\n", &format!("[induction]\n{um}\n"), 1), IntakeDef::UNMETERED, "no unmetered air yet");
}
