//! Naturally aspirated breathing on the engine file's intake (plan `docs/plans/na-breathing.md`,
//! step N1).
//!
//! Every shipped engine file with no `[boost]` gives its intake in `[induction]` and breathes
//! through `induction::Passthrough`. The values come from the model on the files' numbers; the
//! bounds are real-engine figures:
//!
//! - **Wide open.** The full-throttle loss of a whole induction system is a few kPa: a logged
//!   stock car lost 4 kPa over its speed range (corvetteforum, C5 intake thread), an aero engine
//!   2 to 3 inHg (7 to 10 kPa) below ambient at full throttle on the ground (PPRuNe 2620978), and
//!   the filter alone at most 5 % of ambient (Eriksson 2002 §3.1). So: within 10 kPa of ambient up
//!   to the speed of peak power, and within 5 kPa at 3000 rpm and below (engine-physics.md's EP3
//!   criterion).
//! - **Warm idle.** Ford's service check (1994 Mustang workshop manual, section 03-00) takes a
//!   normal engine's idle vacuum as 15 to 22 inHg depending on the engine and altitude; MOTOR
//!   magazine and the ASE guide give 17 to 21 inHg at sea level. At 101.3 kPa that is 26.8 to
//!   50.5 kPa absolute (30 to 44 for the narrower band).
mod common;

use eec_emu::defs::{Doc, IntakeDef, PlantDef};
use eec_emu::engine::ChargedParts;
use eec_emu::induction::{Conditions, Passthrough};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};

const P_AMB: f64 = 101.3e3;
const INHG: f64 = 3386.39;

/// The naturally aspirated engine files, each with the speed of its peak power (`[ratings]`).
const ENGINES: [&str; 5] = ["ford-302-ho-1989", "ford-cologne-4.0-ohv-1993", "ford-duratec-2.5-24v-v6", "ford-modular-4.6-sohc-2v", "ford-cosworth-boa-2.9-24v"];

fn doc(id: &str) -> Doc {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("definitions/engines/{id}.toml"));
    Doc::parse(&std::fs::read_to_string(&path).unwrap(), id).unwrap_or_else(|r| panic!("{r}"))
}

/// The engine file's intake on its swept volume, the speed of its peak power and the top of the
/// speed range checked (the BOA has no `[plant]`: no strategy in the corpus runs on it).
fn intake(id: &str) -> (Passthrough, f64, f64) {
    let d = doc(id);
    let def = IntakeDef::from_doc(&d).unwrap_or_else(|r| panic!("{r}")).unwrap_or_else(|| panic!("{id}: no [induction] intake"));
    let litres = d.field("geometry.displacement").and_then(|f| f.si()).unwrap() * 1e3;
    let rated = d.field("ratings.peak_power").and_then(|f| f.rpm).unwrap_or_else(|| panic!("{id}: no peak-power speed"));
    let max_rpm = d.field("plant.max_rpm").and_then(|f| f.v.as_ref()).and_then(|v| v.as_f64()).unwrap_or(rated + 500.0);
    (ChargedParts::intake(&def, litres), rated, max_rpm)
}

/// The steady pressures (filter box, manifold) at `c`, Pa: 3 s of 1 ms steps from ambient.
fn settle(parts: &Passthrough, c: &Conditions) -> [f64; 2] {
    let mut p = [c.p_amb; 2];
    for _ in 0..3000 {
        p = parts.step(c, p, 1e-3);
    }
    let d = parts.derivative(c, &p);
    assert!(d[0].abs() < 50.0 && d[1].abs() < 50.0, "not steady: {d:?} Pa/s");
    p
}

/// Every naturally aspirated engine file gives its intake, and none falls back to the
/// placeholder divider.
#[test]
fn every_naturally_aspirated_engine_file_gives_its_intake() {
    for id in ENGINES {
        let d = doc(id);
        assert!(d.field("boost.kind").is_none() && IntakeDef::from_doc(&d).unwrap_or_else(|r| panic!("{r}")).is_some(), "{id}");
        // The plant reads it (the BOA has no `[plant]`).
        if d.field("plant.displacement").is_some() {
            assert!(PlantDef::from_doc(&d).unwrap_or_else(|r| panic!("{r}")).intake.is_some(), "{id}");
        }
    }
    for id in ["ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo"] {
        let k = PlantDef::from_doc(&doc(id)).unwrap_or_else(|r| panic!("{r}"));
        assert!(k.boost.is_some() && k.intake.is_none(), "{id}: a charged engine names its intake in [boost]");
    }
}

/// A file without `[induction.throttle_area]` breathes through the legacy opening law bit for
/// bit: the engine files that give none read none, and the BOB file with its curve taken out
/// gives `a_leak + a_idle x valve + a_throttle x throttle^1.5` exactly at every opening, and the
/// same steady pressures as that law (the curve's last point is that law's wide-open area). With
/// the curve the plate is the curve's.
#[test]
fn a_file_without_the_throttle_area_breathes_as_before() {
    for id in ENGINES {
        let def = IntakeDef::from_doc(&doc(id)).unwrap().unwrap();
        assert!(def.throttle_area.is_none(), "{id}");
    }
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-cosworth-bob-2.9-24v.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut skip = false;
    let without: String = text
        .lines()
        .filter(|l| {
            if l.starts_with('[') {
                skip = l.starts_with("[induction.throttle_area]");
            }
            !skip
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let with = ChargedParts::intake(&IntakeDef::from_doc(&Doc::parse(&text, "with").unwrap()).unwrap().unwrap(), 2.935);
    let legacy = ChargedParts::intake(&IntakeDef::from_doc(&Doc::parse(&without, "without").unwrap()).unwrap().unwrap(), 2.935);
    assert!(with.throttle_area.is_some() && legacy.throttle_area.is_none());
    assert_eq!(Passthrough { throttle_area: None, ..with }, legacy, "nothing else moves with the curve");
    for i in 0..=20 {
        let throttle = f64::from(i) / 20.0;
        for idle in [0.0, 0.37, 1.0] {
            let c = Conditions { p_amb: P_AMB, t_amb: 293.15, t_cool: 293.15, throttle, idle, rpm: 2500.0, runner: 0.0 };
            let law = legacy.a_leak + legacy.a_idle * idle + legacy.a_throttle * throttle.powf(1.5);
            assert_eq!(legacy.inlet_area(&c).to_bits(), law.to_bits(), "{throttle} {idle}");
            let curve = with.a_leak + with.a_idle * idle + with.throttle_area.unwrap().at(throttle);
            assert_eq!(with.inlet_area(&c).to_bits(), curve.to_bits(), "{throttle} {idle}");
        }
    }
    let wot = Conditions { p_amb: P_AMB, t_amb: 303.15, t_cool: 303.15, throttle: 1.0, idle: 0.0, rpm: 4300.0, runner: 0.0 };
    assert_eq!(with.steady(&wot), legacy.steady(&wot), "the same wide-open area");
}

/// The intake keys come all together, and not beside a `[boost]`.
#[test]
fn intake_keys_are_all_or_none() {
    let text = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-302-ho-1989.toml")).unwrap();
    // Without one key: refused, naming it.
    let cut: String = text.lines().filter(|l| !l.starts_with("idle_valve_area")).map(|l| format!("{l}\n")).collect();
    let r = PlantDef::from_doc(&Doc::parse(&cut, "cut").unwrap()).unwrap_err();
    assert_eq!(r.fields(), vec!["induction.idle_valve_area"], "{r}");
    // Without any: no intake (the placeholder divider).
    let keys: Vec<&str> = eec_emu::defs::IntakeDef::KEYS.iter().map(|k| k.strip_prefix("induction.").unwrap()).collect();
    let none: String = text.lines().filter(|l| !keys.iter().any(|k| l.starts_with(&format!("{k} ")))).map(|l| format!("{l}\n")).collect();
    let k = PlantDef::from_doc(&Doc::parse(&none, "none").unwrap()).unwrap();
    assert!(k.intake.is_none());
    // Beside a [boost]: refused.
    let sc = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-essex-3.8-sc-1994.toml")).unwrap();
    // The 302's key with a plain src: its own src cites the 302 file's [sources] (S-N1B), which
    // the supercharged file does not hold, and the refusal must be for the key beside [boost].
    let line = text.lines().find(|l| l.starts_with("throttle_cd")).unwrap();
    let line = format!("{} src = \"the 302's value, for this test\" }}", &line[..line.find("src =").unwrap()]);
    let both = sc.replace("[induction]\n", &format!("[induction]\n{line}\n"));
    assert_ne!(both, sc);
    let r = PlantDef::from_doc(&Doc::parse(&both, "both").unwrap()).unwrap_err();
    assert_eq!(r.fields(), vec!["induction.throttle_cd"], "{r}");
}

/// At wide-open throttle a warm engine's manifold is near ambient: within 10 kPa up to the speed
/// of peak power and within 5 kPa at 3000 rpm and below, on every engine file. The legacy divider
/// read 0.81 of ambient at 3000 rpm and 0.74 at 4500.
#[test]
fn wide_open_manifold_pressure_is_near_ambient() {
    for id in ENGINES {
        let (parts, rated, max_rpm) = intake(id);
        let mut row = String::new();
        let mut rpm = 1000.0;
        while rpm <= max_rpm {
            // A warm engine: intake air at 30 degC.
            let c = Conditions { p_amb: P_AMB, t_amb: 303.15, t_cool: 303.15, throttle: 1.0, idle: 0.0, rpm, runner: 0.0 };
            let p = settle(&parts, &c);
            let f = parts.flows(&c, &p);
            let (filter, throttle) = (P_AMB - p[0], p[0] - p[1]);
            row += &format!(" {rpm:.0}:{:.1}", p[1] / 1e3);
            assert!(p[1] < P_AMB && filter > 0.0 && throttle > 0.0, "{id} {rpm}: the air flows inwards");
            if rpm <= rated {
                assert!(P_AMB - p[1] < 10e3, "{id} at {rpm} rpm: manifold {:.1} kPa (filter {:.1}, throttle {:.1} kPa lost)", p[1] / 1e3, filter / 1e3, throttle / 1e3);
                // The filter alone: at most 5 % of ambient (Eriksson 2002).
                assert!(filter < 0.05 * P_AMB, "{id} at {rpm} rpm: filter loss {:.1} kPa", filter / 1e3);
            }
            if rpm <= 3000.0 {
                assert!(P_AMB - p[1] < 5e3, "{id} at {rpm} rpm: manifold {:.1} kPa", p[1] / 1e3);
            }
            // The cylinders take what the throttle passes, and the charge is the file's
            // efficiency at this speed of a cylinder of manifold air, less the back-pressure's share.
            assert!((f.throttle - f.cylinders).abs() < 1e-3 * f.cylinders, "{id} {rpm}: steady");
            let full = parts.vd * rpm / 120.0 * p[1] / (287.0 * c.t_amb);
            let ve = f.cylinders / full;
            let file_ve = parts.ve(rpm, 0.0);
            assert!(ve <= file_ve && ve > 0.95 * file_ve, "{id} {rpm}: VE {ve:.3} of {file_ve}");
            rpm += 500.0;
        }
        eprintln!("{id}: WOT manifold kPa by rpm (peak power at {rated:.0}):{row}");
    }
}

/// The plant's status after `routine`, as numbers.
fn after(s: &mut Session, routine: &str) -> impl Fn(&str) -> f64 {
    s.execute(Command::Routine { source: RoutineSource::Text(routine.replace(';', "\n") + "\n"), max_seconds: Some(400.0) }).unwrap();
    let st: Value = s.execute(Command::Engine(Default::default())).unwrap();
    move |k: &str| st.get(k).and_then(|v| v.as_f64()).unwrap_or(f64::NAN)
}

/// Rpm, manifold kPa and airflow kg/h averaged over `seconds`, read every 0.5 s: what a
/// gauge shows of an idle that hunts a little (RUTH's warm idle cycles about 17 s, 702-741 rpm and
/// 25.8-27.5 kPa, with its fuel loop closed), so the reading does not depend on the instant.
fn gauge(s: &mut Session, seconds: f64) -> (f64, f64, f64) {
    let n = (seconds / 0.5).round() as usize;
    let (mut rpm, mut map, mut air) = (0.0, 0.0, 0.0);
    for _ in 0..n {
        let st = after(s, "wait 0.5");
        rpm += st("rpm");
        map += st("map_kpa");
        air += st("airflow_kgh");
    }
    let n = n as f64;
    (rpm / n, map / n, air / n)
}

/// On the plant, with each strategy's own idle control: a warm idle settles at a manifold vacuum
/// inside Ford's 15 to 22 inHg, and wide open on the dyno the manifold is within 10 kPa of
/// ambient at the engine's peak-power speed (5 kPa at 3000 rpm). The idle is the module's: the
/// test waits for it and reads the plant, as a vacuum gauge would.
#[test]
fn strategies_idle_at_a_real_vacuum_and_breathe_at_wide_open() {
    // (image, the engine's peak-power speed in rpm).
    let runs = [("GUFB/roms/A9L.bin", 4200.0), ("50a1cbf8/roms/VET1.BIN", 4200.0), ("58665f2f/roms/ANY1.bin", 4200.0), ("CDAN4-1ade4466/roms/FTE1.BIN", 4500.0), ("ATAFF/roms/RUTH.bin", 6250.0)];
    for (rel, rated) in runs {
        let Some(rom) = common::required(rel) else { return };
        let mut s = Session::with_registry(common::library().clone());
        s.execute(Command::Load { path: rel.rsplit('/').next().unwrap().into(), image: rom, layout: None }).unwrap();
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        // A hot engine in a 20 degC shop, idling in neutral: 160 s, so the module's idle loop
        // has settled, then the gauge is read as two 20 s means, which must agree. A9L takes 80 s
        // to come down to its target. RUTH (since R5's fuel scaling) idles 10-30 rpm under its
        // 725 rpm target after the start, and its idle-speed integrator 0x136C, which with the
        // keep-alive cells 0x08B0.. (0 on a first power-up) makes the idle-air trim 0x1300
        // (8:6CD5-8:6D3D), winds up from -701 at 60 s to +268 at 136 s; the idle holds from
        // about 150 s (research/05-hardware-io/ataff-definition/r5-engine-vehicle.md, after the
        // merge).
        let _ = after(&mut s, "ambient 20;warmup 1;engine-temp 88;start;wait 160");
        let (rpm, map, air) = gauge(&mut s, 20.0);
        let (rpm2, map2, _) = gauge(&mut s, 20.0);
        assert!((rpm2 - rpm).abs() < 40.0 && (map2 - map).abs() < 1.5, "{rel}: the idle has settled ({rpm:.0} rpm {map:.1} kPa, then {rpm2:.0} rpm {map2:.1} kPa)");
        let vacuum = (P_AMB - map * 1e3) / INHG;
        eprintln!("{rel}: warm idle {rpm:.0} rpm, manifold {map:.1} kPa ({vacuum:.1} inHg vacuum), air {air:.1} kg/h");
        assert!((500.0..1100.0).contains(&rpm), "{rel}: idles at {rpm:.0} rpm");
        assert!((15.0..=22.0).contains(&vacuum), "{rel}: idle vacuum {vacuum:.1} inHg ({map:.1} kPa)");
        // The floor physics gives: the idle air cannot fill the cylinders better than the engine
        // file's reference efficiency, so the manifold cannot be lower than that air needs.
        let e = s.engine().expect("the engine plant");
        let parts = match e.charged() {
            Some(ChargedParts::Pass(p)) => *p,
            _ => panic!("{rel}: breathes through its [induction] intake"),
        };
        let floor = air / 3600.0 * 287.0 * (e.state.act_c + 273.15) / (parts.ve0 * parts.vd * rpm / 120.0) / 1e3;
        assert!(map > floor, "{rel}: idle manifold {map:.1} kPa against a floor of {floor:.1} kPa");
        // Wide open on the dyno, at 3000 rpm and at the peak-power speed.
        for (speed, within) in [(3000.0, 5.0), (rated, 10.0)] {
            let st = after(&mut s, &format!("hold {speed};throttle 100;wait 8"));
            let map = st("map_kpa");
            eprintln!("{rel}: wide open at {speed:.0} rpm: manifold {map:.1} kPa, air {:.0} kg/h", st("airflow_kgh"));
            assert!(map < 101.3 && 101.3 - map < within, "{rel}: wide open at {speed:.0} rpm the manifold is at {map:.1} kPa");
        }
    }
}

/// An efficiency curve written as a share of standard air (A9L's wide-open load Peak_load fn9C90;
/// the Duratec's fit to its published torque) is converted on the file's own intake: at full
/// throttle in standard air (101.325 kPa, 288.15 K) the intake's cylinders take that share of a
/// cylinder of standard air at each of the module's points, within 0.5 %, and the converted
/// efficiency is above the share by the intake's own drop (counted once).
#[test]
fn a_standard_air_curve_is_the_modules_own_air_on_the_intake() {
    for (id, points) in [
        ("ford-302-ho-1989", vec![(1000.0, 0.675), (2000.0, 0.725), (3500.0, 0.855), (5000.0, 0.79)]),
        ("ford-duratec-2.5-24v-v6", vec![(1000.0, 0.69), (1500.0, 0.896), (4250.0, 0.954), (5200.0, 0.940), (6250.0, 0.907)]),
    ] {
        let (parts, _, _) = intake(id);
        for (rpm, share) in points {
            let c = Conditions { p_amb: 101_325.0, t_amb: 288.15, t_cool: 288.15, throttle: 1.0, idle: 0.0, rpm, runner: 0.0 };
            let f = parts.flows(&c, &settle(&parts, &c));
            let want = share * 101_325.0 / (287.0 * 288.15) * parts.vd * rpm / 120.0;
            assert!((f.cylinders / want - 1.0).abs() < 0.005, "{id} {rpm}: {:.5} kg/s against the module's {want:.5}", f.cylinders);
            assert!(parts.ve(rpm, 0.0) > share, "{id} {rpm}: converted {:.3} against the share {share}", parts.ve(rpm, 0.0));
        }
    }
}

/// The manifold's air is swept out by the flow: on a dyno hold at full throttle, 3 s after a hot
/// start (`engine-temp 88`), A9L's 5.0 draws air near ambient (20 degC) though its coolant, and
/// the ACT sensor's lagging reading, are still hot.
#[test]
fn wide_open_air_is_swept_out_of_a_hot_manifold() {
    use eec_emu::session::{EngineSettings, RunLength};
    let Some(rom) = common::a9l_image() else { return };
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 5\n".into()), max_seconds: Some(60.0) }).unwrap();
    s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(3500.0), throttle: Some(100.0), ..Default::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    let st = &s.engine().unwrap().state;
    assert!(st.intake_c < 32.0 && st.act_c > 60.0 && st.ect_c > 80.0, "manifold air {:.1}, ACT {:.1}, coolant {:.1} degC", st.intake_c, st.act_c, st.ect_c);
}

/// Regression guard, not evidence: the Duratec's efficiency curve is fitted (from 1500 rpm) to its
/// published torque through the plant's own model (the engine file's src), so on a dyno hold at
/// full throttle, warm, at 25 degC, RUTH makes it back: within 2 % of 209 N m at 1500 and 5200
/// rpm, 220 at 4250 and 191 at 6250, and inside 5 % of 220 between 1500 and 5200 rpm.
#[test]
fn the_duratec_makes_its_published_torque_on_ruth() {
    use eec_emu::session::{EngineSettings, RunLength};
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Text("ambient 25\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()), max_seconds: Some(60.0) }).unwrap();
    for (rpm, want) in [(1500.0, Some(209.0)), (2000.0, None), (3000.0, None), (4250.0, Some(220.0)), (5200.0, Some(209.0)), (6250.0, Some(191.0))] {
        s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(100.0), ..Default::default() })).unwrap();
        s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
        let t = s.engine().unwrap().state.torque_nm;
        match want {
            Some(w) => assert!((t / w - 1.0).abs() < 0.02, "{rpm} rpm: {t:.1} N m against {w}"),
            None => assert!((0.95 * 220.0..=220.0 * 1.02).contains(&t), "{rpm} rpm: {t:.1} N m, outside 5 % of 220"),
        }
    }
}

/// B3b: without `unmetered_air_area` and `[induction.volumetric_efficiency_curve_moved]` an
/// engine file breathes as before bit for bit: the BOB file with both taken out builds the same
/// intake with no unmetered path and no moved curve (its efficiency curve within 0.2 %, converted on an intake with no unmetered trickle at wide open), and gives the same steady pressures as the
/// full file with its runners at rest and the unmetered path shut. No other engine file gives
/// either.
#[test]
fn a_file_without_unmetered_air_or_a_moved_curve_breathes_as_before() {
    for id in ENGINES {
        let def = IntakeDef::from_doc(&doc(id)).unwrap().unwrap();
        assert!(def.unmetered_air_area_m2.is_none() && def.volumetric_efficiency_curve_moved.is_none(), "{id}");
    }
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-cosworth-bob-2.9-24v.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut skip = false;
    let without: String = text
        .lines()
        .filter(|l| {
            if l.starts_with('[') {
                skip = l.starts_with("[induction.volumetric_efficiency_curve_moved]");
            }
            !skip && !l.starts_with("unmetered_air_area ")
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let with = ChargedParts::intake(&IntakeDef::from_doc(&Doc::parse(&text, "with").unwrap()).unwrap().unwrap(), 2.935);
    let bare = ChargedParts::intake(&IntakeDef::from_doc(&Doc::parse(&without, "without").unwrap()).unwrap().unwrap(), 2.935);
    assert!(with.a_unmetered > 0.0 && with.ve_moved.is_some() && bare.a_unmetered == 0.0 && bare.ve_moved.is_none());
    // The standard-air curve is converted on the intake it is in, so the unmetered path's trickle
    // at wide open moves it by a hair; everything else is the same.
    let (a, b) = (with.ve_curve.unwrap(), bare.ve_curve.unwrap());
    assert!(a.points().zip(b.points()).all(|(p, q)| p.0 == q.0 && (p.1 / q.1 - 1.0).abs() < 2e-3), "{a:?} {b:?}");
    assert_eq!(Passthrough { a_unmetered: 0.0, ve_moved: None, ve_curve: bare.ve_curve, ..with }, bare, "nothing else moves with them");
    let shut = Passthrough { a_unmetered: 0.0, ve_curve: bare.ve_curve, ..with };
    for (throttle, rpm) in [(0.0, 800.0), (0.3, 2500.0), (1.0, 4300.0)] {
        let c = Conditions { p_amb: P_AMB, t_amb: 293.15, t_cool: 293.15, throttle, idle: 0.2, rpm, runner: 0.0 };
        assert_eq!(shut.steady(&c).map(f64::to_bits), bare.steady(&c).map(f64::to_bits), "{throttle} {rpm}");
    }
}
