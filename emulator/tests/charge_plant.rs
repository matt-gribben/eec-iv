//! A generated 8065 program and a deliberately different mass and speed scale.
//! No corpus, ledger, host RAM writes or calibration edits.
use eec_emu::image::BankLayout;
use eec_emu::session::{Command, RunLength, Session};

fn fixture(raw: u16, reference: u16) -> (Session, String) {
    generated(raw, reference, 4, 2000)
}

fn generated(raw: u16, reference: u16, cylinders: u8, speed: u16) -> (Session, String) {
    program(raw, reference, cylinders, speed, true)
}

fn program(raw: u16, reference: u16, cylinders: u8, speed: u16, repeat: bool) -> (Session, String) {
    // Jump back to the store or loop without publishing.
    with_tail(raw, reference, cylinders, speed, &[0x27, if repeat { 0xfb } else { 0xfe }])
}

fn with_tail(raw: u16, reference: u16, cylinders: u8, speed: u16, tail: &[u8]) -> (Session, String) {
    let mut s = Session::new();
    let mut image = vec![0xff; 0x36000];
    let [lo, hi] = raw.to_le_bytes();
    let [sl, sh] = speed.to_le_bytes();
    // Load source R30, load speed R36, store R30 through the odd direct
    // spelling of 0142, then execute this fixture's loop.
    image[0x28000..0x2800b].copy_from_slice(&[
        0xa1, lo, hi, 0x30, 0xa1, sl, sh, 0x36, 0xc0, 0x43, 0x30,
    ]);
    image[0x2800b..0x2800b + tail.len()].copy_from_slice(tail);
    image[0xe800..0xe802].copy_from_slice(&reference.to_le_bytes());
    image[0xe802] = cylinders;
    let layout = BankLayout { map: vec![0, 1, 9, 8], short: Some(1) };
    s.execute(Command::LoadAtRate {
        path: "generated".into(), image, layout: Some(layout), states_per_second: 6_250_000,
    }).unwrap();
    let id = s.identity().unwrap();
    let text = format!(r#"
name = "generated"
src = "Test fixture"
strategy = "{}"
calibration = "{}"
states_per_second = 6250000
litres = 1.6
cylinders = {cylinders}
valves_per_cylinder = 2
count_at = "1:0x2802"
divisor = "1:0x2800"
writer = "8:0x2008"
next_pc = "8:0x200B"
selected = "0x0142"
speed = "0x0036"
speed_counts_per_rpm = 2
counts_per_lb = 1000000
sources = [{{name = "direct", word = "0x0030"}}]
"#, id.key(), id.calibration);
    (s, text)
}

fn run(s: &mut Session, n: u64) {
    s.execute(Command::Run(RunLength::Instructions(n))).unwrap();
}

fn plant(s: &Session) -> &eec_emu::charge::ChargePlant {
    s.runtime().unwrap().charge.as_deref().unwrap()
}

const ENGINE: &str = include_str!("../definitions/engines/ford-modular-5.4-sohc-3v.toml");
mod charge_data;
use charge_data::Scenario;
const V8: Scenario = Scenario(concat!(env!("CARGO_MANIFEST_DIR"), "/../research/09-calibrations/ODAL1FA"));
const V6: Scenario = Scenario(concat!(env!("CARGO_MANIFEST_DIR"), "/../research/09-calibrations/BWAK3N2"));
const V6_ENGINE: &str = include_str!("../definitions/engines/ford-duratec-3.0-24v-v6.toml");
const FOUR_VALVE: Scenario = Scenario(concat!(env!("CARGO_MANIFEST_DIR"), "/../research/09-calibrations/CRAJ0"));
const FOUR_VALVE_ENGINE: &str = include_str!("../definitions/engines/ford-modular-4.6-dohc-4v.toml");

fn four_valve(raw: u16, reference: u16, tail: &[u8]) -> Session {
    let (mut s, text) = with_tail(raw, reference, 8, 3000, tail);
    // Keep the generator's clock, count units, selector and speed scale.
    let profile = text.replacen("litres = 1.6", "litres = 4.6", 1)
        .replacen("valves_per_cylinder = 2", "valves_per_cylinder = 4", 1);
    s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
    s.execute(Command::ChargeEngine {
        engine: FOUR_VALVE_ENGINE.into(), cell: FOUR_VALVE.loaded_cell(),
    }).unwrap();
    s
}

#[test]
fn four_valve_cycle_uses_the_fixture_scale_and_not_nominal_displacement() {
    use eec_emu::charge::CycleStatus;
    use std::f64::consts::PI;
    let evaluate = |raw, reference| {
        let mut s = four_valve(raw, reference, &[0x27, 0xfb]);
        run(&mut s, 3);
        let p = plant(&s);
        let CycleStatus::Point(c) = p.cycle_at(s.cpu().unwrap().states) else { panic!("no cycle") };
        let kg = f64::from(raw) * 0.45359237 / 1_000_000.0;
        assert_eq!(c.input.rpm, 1500.0);
        assert!((c.input.m_air - kg).abs() < 1e-15);
        assert!((c.output.q_fuel_j - kg * 43_000_000.0 * 0.97 / 14.7).abs() < 1e-9);
        let swept = PI * 0.0902208_f64.powi(2) * 0.0899922 / 4.0;
        let speed = 1500.0 * PI * 0.0899922 / 60.0;
        let friction = 30_000.0 + 0.006 * c.output.pmax_pa + 5000.0 * speed + 85.0 * speed * speed;
        let net = c.output.work_j - swept * (33_000.0 + friction);
        assert!((net - c.brake_nm * PI / 2.0).abs() < 1e-9);
        c
    };
    let high = evaluate(950, 1500);
    assert_eq!(high, evaluate(950, 300)); // ratio saturates without clipping mass
    let low = evaluate(500, 1500);
    assert!(high.brake_nm > low.brake_nm && high.output.work_j > low.output.work_j);
}

#[test]
fn four_valve_shaft_tracks_mass_across_a_complete_mechanical_cycle() {
    use eec_emu::charge::ShaftStatus;
    // Change the generator's own input to 950 before the next store.
    let mut s = four_valve(500, 1500, &[0xa1, 0xb6, 0x03, 0x30, 0x27, 0xf7]);
    run(&mut s, 6);
    let start = plant(&s).shaft().unwrap();
    assert_eq!((start.latched_raw, plant(&s).fill().unwrap().raw), (500, 950));
    assert_eq!(start.completed, 0);
    let mut order = Vec::new();
    let initial = 0.5 * (1500.0 * std::f64::consts::PI / 30.0).powi(2);
    for _ in 0..120 {
        seconds(&mut s, 0.001);
        let r = plant(&s).shaft().unwrap();
        assert_eq!(r.status, ShaftStatus::Running);
        assert_eq!(r.completed, (r.angle_deg / 90.0).floor() as u64);
        assert!((r.kinetic_j - initial - r.brake_j + r.load_j).abs() < 1e-8);
        assert!((r.load_j - 200.0 * r.angle_deg.to_radians()).abs() < 1e-9);
        if r.completed > order.len() as u64 {
            order.push(r.last_cylinder.unwrap());
            assert_eq!(r.completed, order.len() as u64);
            let counts = 500 + 950 * (r.completed - 1);
            assert!((r.air_kg - counts as f64 * 0.45359237 / 1_000_000.0).abs() < 1e-15);
            assert_eq!(r.latched_raw, 950);
            if order.len() == 8 { break }
        }
    }
    assert_eq!(order, [1, 3, 7, 2, 6, 5, 4, 8]);
    let before = s.execute(Command::Charge).unwrap();
    // A valid engine with the right swept volume but the wrong heads
    // must not replace a moving one.
    let engine = FOUR_VALVE_ENGINE.replacen("valves_per_cyl = { v = 4", "valves_per_cyl = { v = 2", 1);
    let error = s.execute(Command::ChargeEngine { engine, cell: FOUR_VALVE.cell() }).unwrap_err();
    assert!(error.contains("engine geometry"), "{error}");
    assert_eq!(s.execute(Command::Charge).unwrap(), before);
}

fn six_cylinder(raw: u16, reference: u16, tail: &[u8]) -> Session {
    // Retain this generated program's own clock, mass and speed scales.
    v6_model(with_tail(raw, reference, 6, 3200, tail))
}

fn v6_model((mut s, text): (Session, String)) -> Session {
    let profile = text.replace("litres = 1.6", "litres = 3.0")
        .replace("valves_per_cylinder = 2", "valves_per_cylinder = 4");
    s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
    s.execute(Command::ChargeEngine {
        engine: V6_ENGINE.into(), cell: V6.loaded_cell(),
    }).unwrap();
    s
}

#[test]
fn duratec_30_rejects_the_previous_35_without_replacing_the_running_shaft() {
    let mut s = six_cylinder(1200, 1500, &[0x27, 0xfb]);
    run(&mut s, 3);
    seconds(&mut s, 0.02);
    assert!(plant(&s).shaft().unwrap().completed > 0);
    let before = s.execute(Command::Charge).unwrap();
    let engine = include_str!("../definitions/engines/ford-duratec-3.5-24v-v6.toml");
    let err = s.execute(Command::ChargeEngine {
        engine: engine.into(), cell: V6.loaded_cell(),
    }).unwrap_err();
    assert!(err.contains("engine geometry"), "{err}");
    assert_eq!(s.execute(Command::Charge).unwrap(), before);
}

#[test]
fn six_cylinder_work_uses_selected_mass_and_one_sector_of_mean_torque() {
    use eec_emu::charge::CycleStatus;
    use std::f64::consts::PI;
    let evaluate = |raw, reference| {
        let mut s = six_cylinder(raw, reference, &[0x27, 0xfb]);
        run(&mut s, 3);
        let p = plant(&s);
        let CycleStatus::Point(c) = p.cycle_at(s.cpu().unwrap().states) else { panic!("no cycle") };
        assert_eq!(c.input.rpm, 1600.0);
        let mass = f64::from(raw) * 0.45359237 / 1_000_000.0;
        assert!((c.input.m_air - mass).abs() < 1e-15);
        assert!((c.output.q_fuel_j - mass * 43_000_000.0 * 0.97 / 14.7).abs() < 1e-9);
        let swept = PI * 0.089_f64.powi(2) * 0.0795 / 4.0;
        let speed = 1600.0 * PI * 0.0795 / 60.0;
        let friction = 30_000.0 + 0.006 * c.output.pmax_pa + 5000.0 * speed + 85.0 * speed * speed;
        let net = c.output.work_j - swept * (3000.0 + friction);
        assert!((net - c.brake_nm * (2.0 * PI / 3.0)).abs() < 1e-9);
        c
    };
    let a = evaluate(1200, 1500);
    assert_eq!(a, evaluate(1200, 300)); // saturating the ratio changes no work
    let b = evaluate(600, 1500);
    assert!(a.output.work_j > b.output.work_j);
    assert!(a.brake_nm > b.brake_nm);
}

#[test]
fn six_cylinder_shaft_latches_each_mass_until_the_next_120_degree_boundary() {
    use eec_emu::charge::ShaftStatus;
    // The program itself switches R30 from 600 to 1200 just after
    // publication one. Sector one must still use the original mass.
    let mut s = six_cylinder(600, 1500, &[0xa1, 0xb0, 0x04, 0x30, 0x27, 0xf7]);
    run(&mut s, 6);
    let start = plant(&s).shaft().unwrap();
    assert_eq!((start.latched_raw, plant(&s).fill().unwrap().raw), (600, 1200));
    assert_eq!(start.completed, 0);
    let mut order = Vec::new();
    for _ in 0..110 {
        seconds(&mut s, 0.001);
        let r = plant(&s).shaft().unwrap();
        assert_eq!(r.status, ShaftStatus::Running);
        assert_eq!(r.completed, (r.angle_deg / 120.0).floor() as u64);
        let initial_j = 0.5 * (1600.0 * std::f64::consts::PI / 30.0).powi(2);
        assert!((r.kinetic_j - initial_j - r.brake_j + r.load_j).abs() < 1e-8);
        assert!((r.load_j - 150.0 * r.angle_deg.to_radians()).abs() < 1e-9);
        if r.completed > order.len() as u64 {
            order.push(r.last_cylinder.unwrap());
            let counts = 600 + 1200 * (r.completed - 1);
            assert!((r.air_kg - counts as f64 * 0.45359237 / 1_000_000.0).abs() < 1e-15);
            assert_eq!(r.latched_raw, 1200);
            if order.len() == 6 { break }
        }
    }
    assert_eq!(order, [1, 4, 2, 5, 3, 6]);
    let before = s.execute(Command::Charge).unwrap();
    // Do not silently select an incompatible engine or drop existing motion.
    for engine in [ENGINE.to_string(), V6_ENGINE.replace("v = 4,", "v = 3,")] {
        assert!(s.execute(Command::ChargeEngine { engine, cell: V6.cell() }).is_err());
        assert_eq!(s.execute(Command::Charge).unwrap(), before);
    }
}

fn cell_session(raw: u16, reference: u16, speed: u16) -> Session {
    configured(raw, reference, speed, true, V8.cell())
}

fn configured(raw: u16, reference: u16, speed: u16, repeat: bool, cell: String) -> Session {
    model(program(raw, reference, 8, speed, repeat), cell)
}

fn model((mut s, text): (Session, String), cell: String) -> Session {
    let profile = text.replace("litres = 1.6", "litres = 5.4").replace("valves_per_cylinder = 2", "valves_per_cylinder = 3");
    s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
    s.execute(Command::ChargeEngine { engine: ENGINE.into(), cell }).unwrap();
    s
}

fn shaft(raw: u16, repeat: bool, load: u32) -> Session {
    let cell = V8.loaded_cell().replace("load_nm = 200", &format!("load_nm = {load}"));
    configured(raw, 1200, 2400, repeat, cell)
}

fn brake_cell(curve: &str) -> String {
    V8.loaded_cell().replace("load_nm = 200", &format!("load_curve = {curve}"))
}

#[test]
fn brake_samples_sector_speed_not_the_next_controller_speed_or_query() {
    use std::f64::consts::FRAC_PI_2;
    let cell = brake_cell("[{rpm=0,nm=0},{rpm=2400,nm=160},{rpm=6000,nm=200}]");
    let mut s = configured(1000, 1200, 2400, true, cell);
    seed(&mut s, 0, 6);
    s.execute(Command::ChargeFeedback { crank: 0, sync: 6 }).unwrap();
    run(&mut s, 3);
    let start = plant(&s).shaft().unwrap();
    assert_eq!(plant(&s).sector().unwrap().load_nm, 80.0);
    seconds(&mut s, 0.005);
    assert!(plant(&s).shaft().unwrap().rpm > 1200.0);
    assert_eq!(plant(&s).sector().unwrap().load_nm, 80.0);
    s.execute(Command::Snapshot { name: "brake".into() }).unwrap();
    run(&mut s, 70_000);
    let check = |s: &Session| {
        let p = plant(s);
        let r = p.shaft().unwrap();
        assert!(r.completed > 2 && r.completed < 32 && r.rpm < 2400.0);
        assert_eq!(p.fill().unwrap().rpm, 1200.0);
        let mut load = 0.0;
        for (row, _) in p.completed_sectors() {
            let nm = row.start_rpm / 15.0;
            assert!((row.load_j - nm * FRAC_PI_2).abs() < 1e-10);
            load += row.load_j;
        }
        let sec = p.sector().unwrap();
        assert!(sec.load_nm > 80.0);
        assert!((sec.load_nm - sec.start_rpm / 15.0).abs() < 1e-10);
        load += sec.load_nm * (r.angle_deg.to_radians() - r.completed as f64 * FRAC_PI_2);
        assert!((r.load_j - load).abs() < 1e-9);
        assert!((r.kinetic_j - start.kinetic_j - r.brake_j + load).abs() < 1e-8);
    };
    check(&s);
    let end = s.execute(Command::Charge).unwrap();
    let edges = s.cpu().unwrap().bus.periph.hsi_edges;
    s.execute(Command::Restore { name: "brake".into() }).unwrap();
    run(&mut s, 12_345);
    s.execute(Command::ChargeSectors).unwrap();
    run(&mut s, 57_655);
    check(&s);
    assert_eq!(end, s.execute(Command::Charge).unwrap());
    assert_eq!(&edges, &s.cpu().unwrap().bus.periph.hsi_edges);
}

#[test]
fn reject_ambiguous_or_incomplete_brakes_atomically() {
    let mut s = shaft(1000, true, 200);
    run(&mut s, 3);
    let original = s.execute(Command::Charge).unwrap();
    for curve in [
        "[]", "[{rpm=0,nm=5}]", "[{rpm=1,nm=0},{rpm=6000,nm=5}]",
        "[{rpm=0,nm=5},{rpm=5999,nm=5}]", "[{rpm=0,nm=5},{rpm=6000,nm=-1}]",
        "[{rpm=0,nm=5},{rpm=0,nm=0},{rpm=6000,nm=5}]",
        "[{rpm=0,nm=5},{rpm=6000,nm=5,other=1}]",
        "[{rpm=0,nm=0},{rpm=6000,nm=5}]\nload_nm = 2",
    ] {
        assert!(s.execute(Command::ChargeEngine { engine: ENGINE.into(), cell: brake_cell(curve) }).is_err());
        assert_eq!(s.execute(Command::Charge).unwrap(), original);
    }
}

#[test]
fn accessory_changes_from_capped_to_power_limited_only_at_a_sector_boundary() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut cell = brake_cell("[{rpm=0,nm=0},{rpm=6000,nm=400}]");
    cell.push_str("\naccessory = {power_w=1260, max_nm=10.0}");
    let mut s = configured(1000, 1200, 2400, true, cell);
    seed(&mut s, 2, 5);
    s.execute(Command::ChargeFeedback { crank: 2, sync: 5 }).unwrap();
    run(&mut s, 3);
    let start = plant(&s).shaft().unwrap();
    let t0 = start.origin_states;
    let sec = plant(&s).sector().unwrap();
    assert_eq!((sec.dyno_nm, sec.accessory_nm, sec.load_nm), (80.0, 10.0, 90.0));
    // The timing generator must accelerate against both loads. The seed
    // phase has already advanced by t0 states when the shaft starts.
    let alpha = sec.brake_nm - 90.0; // fixture inertia 1 kg m²
    let angle = FRAC_PI_2 * (39063 - t0) as f64 / 78126.0;
    let w0 = 40.0 * PI;
    let dt = ((w0 * w0 + 2.0 * alpha * angle).sqrt() - w0) / alpha;
    let first_edge = t0 + (dt * 6_250_000.0).ceil() as u64;
    seconds(&mut s, 0.005);
    let partial = plant(&s).shaft().unwrap();
    assert!(partial.rpm * PI / 30.0 > 126.0 && partial.completed == 0);
    assert_eq!(plant(&s).sector().unwrap().accessory_nm, 10.0);
    assert!((partial.accessory_j - 10.0 * partial.angle_deg.to_radians()).abs() < 1e-10);
    s.execute(Command::Snapshot { name: "loaded".into() }).unwrap();
    run(&mut s, 70_000);
    let edges = s.cpu().unwrap().bus.periph.hsi_edges;
    assert_eq!(edges[2].iter().find(|e| e.state > 0).unwrap().state, first_edge);
    let end = s.execute(Command::Charge).unwrap();
    let history = s.execute(Command::ChargeSectors).unwrap();
    let rows = history.get("sectors").unwrap().as_list().unwrap();
    let p = plant(&s);
    let r = p.shaft().unwrap();
    assert!(r.completed > 2 && rows.len() as u64 == r.completed);
    assert_eq!(p.fill().unwrap().rpm, 1200.0);
    let mut dyno = 0.0;
    let mut accessory = 0.0;
    for ((row, _), report) in p.completed_sectors().zip(rows) {
        let nm = (1260.0 / (row.start_rpm * PI / 30.0)).min(10.0);
        assert!((row.dyno_nm - row.start_rpm / 15.0).abs() < 1e-10);
        assert!((row.accessory_nm - nm).abs() < 1e-10);
        assert_eq!(row.load_nm, row.dyno_nm + row.accessory_nm);
        assert_eq!(row.load_j, row.dyno_j + row.accessory_j);
        assert!((row.dyno_j - row.dyno_nm * FRAC_PI_2).abs() < 1e-10);
        assert!((row.accessory_j - nm * FRAC_PI_2).abs() < 1e-10);
        dyno += row.dyno_j;
        accessory += row.accessory_j;
        for (key, value) in [
            ("dyno_nm", row.dyno_nm), ("accessory_nm", row.accessory_nm), ("load_nm", row.load_nm),
            ("dyno_j", row.dyno_j), ("accessory_j", row.accessory_j), ("load_j", row.load_j),
        ] {
            assert_eq!(report.get(key).unwrap().as_f64(), Some(value));
        }
    }
    let sec = p.sector().unwrap();
    assert!(sec.accessory_nm < 10.0);
    assert!((sec.accessory_nm * sec.start_rpm * PI / 30.0 - 1260.0).abs() < 1e-10);
    let tail = r.angle_deg.to_radians() - r.completed as f64 * FRAC_PI_2;
    assert!((r.dyno_j - dyno - sec.dyno_nm * tail).abs() < 1e-9);
    assert!((r.accessory_j - accessory - sec.accessory_nm * tail).abs() < 1e-9);
    assert_eq!(r.load_j, r.dyno_j + r.accessory_j);
    assert!((r.kinetic_j - start.kinetic_j - r.brake_j + r.load_j).abs() < 1e-8);
    let report = end.get("shaft").unwrap();
    assert_eq!(report.get("dyno_j").unwrap().as_f64(), Some(r.dyno_j));
    assert_eq!(report.get("accessory_j").unwrap().as_f64(), Some(r.accessory_j));
    let current = report.get("sector").unwrap();
    assert_eq!(current.get("dyno_nm").unwrap().as_f64(), Some(sec.dyno_nm));
    assert_eq!(current.get("accessory_nm").unwrap().as_f64(), Some(sec.accessory_nm));
    s.execute(Command::Restore { name: "loaded".into() }).unwrap();
    run(&mut s, 12_345);
    s.execute(Command::ChargeSectors).unwrap();
    run(&mut s, 57_655);
    assert_eq!(s.execute(Command::Charge).unwrap(), end);
    assert_eq!(s.execute(Command::ChargeSectors).unwrap(), history);
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_edges, edges);
}

#[test]
fn capped_accessory_matches_equivalent_fixed_dyno_even_after_history_wraps() {
    use eec_emu::charge::SECTOR_HISTORY;
    let fixed = V8.loaded_cell();
    let split = fixed.replace("load_nm = 200", "load_nm = 190\naccessory = {power_w=7500, max_nm=10}");
    let mut a = configured(1000, 1200, 8000, true, fixed);
    let mut b = configured(1000, 1200, 8000, true, split);
    for s in [&mut a, &mut b] { seconds(s, 0.17); }
    let plain = plant(&a).shaft().unwrap();
    let loaded = plant(&b).shaft().unwrap();
    assert!(loaded.completed > SECTOR_HISTORY as u64);
    assert_eq!(plant(&b).completed_sectors().count(), SECTOR_HISTORY);
    assert_eq!(plain.completed, loaded.completed);
    assert_eq!((plain.rpm, plain.angle_deg, plain.brake_j), (loaded.rpm, loaded.angle_deg, loaded.brake_j));
    assert_eq!(plain.load_j, plain.dyno_j);
    assert_eq!(plain.accessory_j, 0.0);
    assert_eq!(plant(&a).sector().unwrap().accessory_nm, 0.0);
    assert!(plant(&a).completed_sectors().all(|(r, _)| r.accessory_j == 0.0 && r.load_j == r.dyno_j));
    assert!(plant(&b).completed_sectors().all(|(r, _)| (r.dyno_nm, r.accessory_nm) == (190.0, 10.0)));
    assert!((loaded.accessory_j - 10.0 * loaded.angle_deg.to_radians()).abs() < 1e-9);
    assert!((plain.load_j - loaded.load_j).abs() < 1e-9);
}

#[test]
fn accessory_work_stops_at_stall_or_expiry_including_the_partial_sector() {
    use eec_emu::charge::ShaftStatus;
    let cell = format!("{}\naccessory = {{power_w=1200, max_nm=20}}", V8.loaded_cell());
    for (speed, repeat, status) in [(360, true, ShaftStatus::Stalled), (2400, false, ShaftStatus::Stale)] {
        let mut s = configured(0, 1200, speed, repeat, cell.clone());
        run(&mut s, 3);
        let initial = plant(&s).shaft().unwrap();
        seconds(&mut s, 0.12);
        let p = plant(&s);
        let r = p.shaft().unwrap();
        assert_eq!(r.status, status);
        let tail = (r.angle_deg - 90.0 * r.completed as f64).to_radians();
        assert!(tail > 0.0 && tail < std::f64::consts::FRAC_PI_2);
        let completed: f64 = p.completed_sectors().map(|(row, _)| row.accessory_j).sum();
        assert!((r.accessory_j - completed - p.sector().unwrap().accessory_nm * tail).abs() < 1e-9);
        assert!((r.kinetic_j - initial.kinetic_j - r.brake_j + r.dyno_j + r.accessory_j).abs() < 1e-8);
        if status == ShaftStatus::Stalled {
            assert_eq!((r.completed, r.rpm, p.sector().unwrap().accessory_nm), (0, 0.0, 20.0));
        } else {
            assert!(r.completed > 0);
            assert_eq!(r.stale_after_states, Some(initial.origin_states + 312500));
        }
        seconds(&mut s, 0.02);
        assert_eq!(plant(&s).shaft(), Some(r));
    }
}

#[test]
fn bad_accessory_never_replaces_a_running_projection() {
    let mut s = shaft(1000, true, 200);
    seconds(&mut s, 0.02);
    let before = s.execute(Command::Charge).unwrap();
    let history = s.execute(Command::ChargeSectors).unwrap();
    for value in [
        "false", "[]", "{}", "{power_w=10}", "{max_nm=1}",
        "{power_w=0,max_nm=2}", "{power_w=2,max_nm=0.0}",
        "{power_w=-1,max_nm=2}", "{power_w=2,max_nm=-1}",
        "{power_w=1e999,max_nm=2}", "{power_w=2,max_nm=nan}",
        "{power_w=1e9,max_nm=1}", "{power_w=1,max_nm=100001}",
        "{power_w=true,max_nm=1}", "{power_w=1,max_nm=\"2\"}",
        "{power_w=1,max_nm=1,other=0}", "{power_w=1,power_w=2,max_nm=1}",
        "{power_w=1,max_nm=1}\nunknown=1",
    ] {
        let cell = format!("{}\naccessory = {value}", V8.loaded_cell());
        assert!(s.execute(Command::ChargeEngine { engine: ENGINE.into(), cell }).is_err(), "{value}");
        assert_eq!(s.execute(Command::Charge).unwrap(), before);
        assert_eq!(s.execute(Command::ChargeSectors).unwrap(), history);
    }
}

fn seconds(s: &mut Session, dt: f64) {
    s.execute(Command::Run(RunLength::Seconds(dt))).unwrap();
}

fn seed(s: &mut Session, crank: u8, sync: u8) {
    // The 6.25 MHz fixture gives 39062.5 states per crank half period.
    s.execute(Command::SetHsiWave { pin: crank, hz: 80.0 }).unwrap();
    s.execute(Command::SetHsiPulse { pin: sync, high_states: 546875, low_states: 78125 }).unwrap();
}

#[test]
fn v6_feedback_uses_six_sectors_and_one_low_sync_sector() {
    let mut s = six_cylinder(1200, 1500, &[0x27, 0xfb]);
    // At 1600 rpm the generated program's clock gives 78125 states
    // per 120 degrees. An eight-sector sync wave must not arm this shaft.
    seed(&mut s, 0, 6);
    assert!(s.execute(Command::ChargeFeedback { crank: 0, sync: 6 }).is_err());
    assert_eq!(plant(&s).feedback_pins(), 0);
    s.execute(Command::SetHsiPulse { pin: 6, high_states: 390625, low_states: 78125 }).unwrap();
    s.execute(Command::ChargeFeedback { crank: 0, sync: 6 }).unwrap();
    assert_eq!(plant(&s).feedback_pins(), 65);
    assert!(!plant(&s).feedback_active());
    run(&mut s, 3);
    assert!(plant(&s).feedback_active());
    let t0 = plant(&s).shaft().unwrap().origin_states;
    seconds(&mut s, 0.080);
    let r = plant(&s).shaft().unwrap();
    assert_eq!(r.completed, 6);
    assert_eq!(r.last_cylinder, Some(6));
    // The generated program reports constant speed. Its regenerated
    // edges accelerate, without writing the shaft rpm into the program.
    assert_eq!(plant(&s).fill().unwrap().rpm, 1600.0);
    assert!(r.rpm > 1600.0);
    let p = &s.cpu().unwrap().bus.periph;
    let crank: Vec<_> = p.hsi_edges[0].iter().filter(|e| e.state > t0).collect();
    let sync: Vec<_> = p.hsi_edges[6].iter().filter(|e| e.state > t0).collect();
    assert!(crank.len() >= 12 && crank.len() < 14);
    assert_eq!(sync.len(), 2);
    assert!(!sync[0].high && sync[1].high);
    // The square seed rounds its half-period up. Sync is just ahead
    // of half-sector crossings ten and twelve, not fourteen and sixteen.
    for (edge, i) in sync.iter().zip([9, 11]) {
        assert!(crank[i - 1].state < edge.state && edge.state <= crank[i].state);
        assert!(crank[i].state - edge.state <= 6);
    }
    assert!(crank[11].state - crank[9].state < crank[3].state - crank[1].state);
}

#[test]
fn unchanged_v6_mass_without_a_valid_source_stops_feedback() {
    use eec_emu::charge::ShaftStatus;
    // Only in this generated fixture, use bit 7 of the speed word as a
    // guard. The program changes speed from 3200 to 3199 counts, both
    // positive, and repeats its store of the same 1200-count mass.
    let (s, text) = with_tail(1200, 1500, 6, 3200, &[0xa1, 0x7f, 0x0c, 0x36, 0x27, 0xf7]);
    let profile = text.replace("word = \"0x0030\"", "word = \"0x0030\", flag = \"0x0036\", bit = 7");
    let mut s = v6_model((s, profile));
    s.execute(Command::SetHsiWave { pin: 0, hz: 80.0 }).unwrap();
    s.execute(Command::SetHsiPulse { pin: 6, high_states: 390625, low_states: 78125 }).unwrap();
    s.execute(Command::ChargeFeedback { crank: 0, sync: 6 }).unwrap();
    run(&mut s, 3);
    assert_eq!(plant(&s).fill().unwrap().raw, 1200);
    assert!(s.cpu().unwrap().bus.periph.hsi_scheduled() > 0);
    run(&mut s, 3);
    let p = plant(&s);
    assert_eq!((p.publications(), p.rejected()), (2, 1));
    assert_eq!((p.fill(), p.source()), (None, None));
    assert_eq!(p.shaft().unwrap().status, ShaftStatus::LostSignal);
    assert_eq!(p.feedback_pins(), 65);
    let pins = &s.cpu().unwrap().bus.periph;
    assert_eq!((pins.hsi_scheduled(), pins.hsi_square_wave(0), pins.hsi_square_wave(6)), (0, 0, 0));
    let edges = pins.hsi_edges;
    seconds(&mut s, 0.020);
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_edges, edges);
    assert_eq!(plant(&s).shaft().unwrap().completed, 0);
}

#[test]
fn input_history_counts_only_applied_transitions_and_survives_ring_wrap() {
    let (mut s, _) = fixture(1000, 1200);
    let initial = s.execute(Command::Inputs).unwrap();
    assert!(initial.get("hsi_activity").unwrap().as_list().unwrap().is_empty());
    s.execute(Command::SetHsiWave { pin: 3, hz: 6250.0 }).unwrap();
    let scheduled = s.execute(Command::Inputs).unwrap();
    assert_eq!(scheduled.get("hsi_activity"), initial.get("hsi_activity"));
    // 6.25 MHz / (2 × 6250 Hz) = 500 states. Accumulate more than a ring.
    seconds(&mut s, 0.004);
    let count = s.cpu().unwrap().states / 500;
    assert!(count > 32);
    let inputs = s.execute(Command::Inputs).unwrap();
    assert_eq!(s.execute(Command::Inputs).unwrap(), inputs);
    let activity = inputs.get("hsi_activity").unwrap().as_list().unwrap();
    assert_eq!(activity.len(), 1);
    assert_eq!(activity[0].get("pin").unwrap().as_i64(), Some(3));
    assert_eq!(activity[0].get("total").unwrap().as_i64(), Some(count as i64));
    let edges = activity[0].get("recent").unwrap().as_list().unwrap();
    assert_eq!(edges.len(), 4);
    for (edge, n) in edges.iter().zip(count-3..=count) {
        assert_eq!(edge.get("states").unwrap().as_i64(), Some((n * 500) as i64));
        assert_eq!(edge.get("high").unwrap().as_bool(), Some(n % 2 == 0));
    }
    let ring = &s.cpu().unwrap().bus.periph.hsi_edges[3];
    assert_eq!(ring.recent(0).count(), 0);
    assert_eq!(ring.recent(usize::MAX).count(), ring.iter().count());
    assert_eq!(ring.iter().count(), 32);
    s.execute(Command::Snapshot { name: "pins".into() }).unwrap();
    seconds(&mut s, 0.001);
    assert_ne!(s.execute(Command::Inputs).unwrap().get("hsi_activity"), inputs.get("hsi_activity"));
    s.execute(Command::Restore { name: "pins".into() }).unwrap();
    assert_eq!(s.execute(Command::Inputs).unwrap(), inputs);
}

#[test]
fn feedback_takes_seed_phase_and_restores_the_same_pending_edges() {
    let mut s = shaft(1000, true, 200);
    seed(&mut s, 2, 5);
    let mask = (1 << 2) | (1 << 5);
    let levels = s.cpu().unwrap().bus.periph.hsi_pins() & mask;
    s.execute(Command::ChargeFeedback { crank: 2, sync: 5 }).unwrap();
    assert_eq!(plant(&s).feedback_pins(), mask);
    assert!(!plant(&s).feedback_active());
    run(&mut s, 3);
    let t0 = plant(&s).shaft().unwrap().origin_states;
    assert!(plant(&s).feedback_active());
    s.execute(Command::SetHsi { pins: !levels }).unwrap();
    let p = &s.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_pins() & mask, levels);
    assert_eq!((p.hsi_square_wave(2), p.hsi_square_wave(5), p.hsi_scheduled()), (0, 0, 2));
    // Time the first toggle independently: the initial wave has already
    // consumed t0 states. Restarting it here would delay this transition.
    let eec_emu::charge::CycleStatus::Point(c) = plant(&s).cycle_at(t0) else { panic!("no point") };
    let alpha = c.brake_nm - 200.0; // fixture inertia 1 kg m²
    let w = 40.0 * std::f64::consts::PI;
    let angle = std::f64::consts::FRAC_PI_2 * (39063 - t0) as f64 / 78126.0;
    let dt = ((w * w + 2.0 * alpha * angle).sqrt() - w) / alpha;
    let expected = t0 + (dt * 6_250_000.0).ceil() as u64;
    s.execute(Command::Snapshot { name: "handoff".into() }).unwrap();
    seconds(&mut s, 0.11);
    let p = &s.cpu().unwrap().bus.periph;
    let end = (p.hsi_edges, p.hsi_scheduled(), plant(&s).shaft());
    let crank: Vec<_> = p.hsi_edges[2].iter().filter(|e| e.state > 0).collect();
    let sync: Vec<_> = p.hsi_edges[5].iter().filter(|e| e.state > 0).collect();
    assert_eq!(crank[0].state, expected);
    assert!(crank.len() >= 16 && crank.windows(2).all(|w| w[1].state > w[0].state && w[0].high != w[1].high));
    assert_eq!(sync.len(), 2);
    assert!(!sync[0].high && sync[1].high);
    assert!(crank[12].state < sync[0].state && sync[0].state <= crank[13].state);
    assert!(crank[14].state < sync[1].state && sync[1].state <= crank[15].state);
    s.execute(Command::Restore { name: "handoff".into() }).unwrap();
    seconds(&mut s, 0.03);
    s.execute(Command::Charge).unwrap();
    seconds(&mut s, 0.08);
    let p = &s.cpu().unwrap().bus.periph;
    assert_eq!((p.hsi_edges, p.hsi_scheduled(), plant(&s).shaft()), end);
}

#[test]
fn feedback_requires_exclusive_compatible_seeds_and_detaches_cleanly() {
    let mut s = shaft(1000, true, 200);
    let arm = || Command::ChargeFeedback { crank: 0, sync: 3 };
    assert!(s.execute(arm()).is_err());
    seed(&mut s, 0, 3);
    s.execute(Command::SetHsiPulse { pin: 3, high_states: 546875, low_states: 50000 }).unwrap();
    assert!(s.execute(arm()).is_err());
    seed(&mut s, 0, 3);
    let p = &mut s.runtime_mut().unwrap().cpu.bus.periph;
    p.schedule_hsi_edge(2_000_000, 3, false);
    assert!(s.execute(arm()).is_err());
    let p = &mut s.runtime_mut().unwrap().cpu.bus.periph;
    p.clear_hsi_schedule(1 << 3);
    p.schedule_hsi_edge(2_000_000, 7, false);
    assert!(s.execute(Command::ChargeFeedback { crank: 0, sync: 0 }).is_err());
    assert!(s.execute(Command::ChargeFeedback { crank: 8, sync: 3 }).is_err());
    s.execute(arm()).unwrap();
    let n = s.log().len();
    for cmd in [
        arm(), Command::SetHsiWave { pin: 3, hz: 0.0 },
        Command::SetPipRpm { rpm: 500.0, pips_per_rev: None },
        Command::SetHsiPulse { pin: 0, high_states: 40000, low_states: 50000 },
        Command::ChargeEngine { engine: ENGINE.into(), cell: V8.cell() },
    ] {
        assert!(s.execute(cmd).is_err());
        assert_eq!(s.log().len(), n);
    }
    run(&mut s, 3);
    assert!(plant(&s).feedback_active());
    s.execute(Command::SetHsiWave { pin: 4, hz: 10.0 }).unwrap();
    s.execute(Command::ChargePlant { profile: None }).unwrap();
    let p = &s.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_scheduled(), 1);
    assert_eq!((p.hsi_square_wave(0), p.hsi_square_wave(3), p.hsi_pulse_low(3)), (39063, 546875, 78125));
    assert_eq!(p.hsi_square_wave(4), 312500);
}

#[test]
fn feedback_cancels_pending_edges_on_speed_loss_and_stall() {
    use eec_emu::charge::ShaftStatus;
    // The generated program clears its own speed word before publishing
    // again. No external change to controller memory.
    let zero_speed = with_tail(1000, 1200, 8, 2400, &[0xa1, 0, 0, 0x36, 0x27, 0xf7]);
    for (mut s, status) in [
        (model(zero_speed, V8.loaded_cell()), ShaftStatus::LostSignal),
        (shaft(0, true, 5000), ShaftStatus::Stalled),
    ] {
        seed(&mut s, 7, 4);
        s.execute(Command::ChargeFeedback { crank: 7, sync: 4 }).unwrap();
        run(&mut s, 3);
        assert!(s.cpu().unwrap().bus.periph.hsi_scheduled() > 0);
        seconds(&mut s, 0.04);
        assert_eq!(plant(&s).shaft().unwrap().status, status);
        let p = &s.cpu().unwrap().bus.periph;
        assert_eq!((p.hsi_scheduled(), p.hsi_square_wave(7), p.hsi_square_wave(4)), (0, 0, 0));
        let edges = p.hsi_edges;
        seconds(&mut s, 0.01);
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_edges, edges);
    }
}

#[test]
fn feedback_freezes_on_expiry_and_releases_on_reset_or_power_loss() {
    use eec_emu::power::{KeyPosition, ModulePower, Release};
    let mut s = shaft(1000, false, 200);
    seed(&mut s, 1, 6);
    let arm = || Command::ChargeFeedback { crank: 1, sync: 6 };
    s.execute(arm()).unwrap();
    seconds(&mut s, 0.06);
    let p = &s.cpu().unwrap().bus.periph;
    let edges = p.hsi_edges;
    assert_eq!(p.hsi_scheduled(), 0);
    assert!(edges[1].total() > 2);
    let cutoff = plant(&s).fill().unwrap().states + 312500;
    assert!(edges[1].iter().all(|e| e.state <= cutoff));
    seconds(&mut s, 0.03);
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_edges, edges);
    s.execute(Command::Reset).unwrap();
    assert_eq!(plant(&s).feedback_pins(), 0);
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(1), 39063);
    *s.power_mut().unwrap() = ModulePower::new(Some((0x0700..=0x07ff).into()));
    s.execute(arm()).unwrap();
    run(&mut s, 3);
    assert!(s.cpu().unwrap().bus.periph.hsi_scheduled() > 0);
    let now = s.cpu().unwrap().states;
    s.power_mut().unwrap().set_key(KeyPosition::Off, Release::None, now, 6_250_000).unwrap();
    seconds(&mut s, 0.001);
    assert!(!s.power().unwrap().module_on());
    assert_eq!(plant(&s).feedback_pins(), 0);
    assert_eq!(plant(&s).shaft(), None);
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_scheduled(), 0);
    assert!(s.execute(arm()).is_err());
}

#[test]
fn shaft_uses_crank_angle_not_publication_count() {
    use eec_emu::charge::ShaftStatus;
    let mut s = shaft(1000, true, 200);
    run(&mut s, 3);
    let initial = plant(&s).shaft().unwrap();
    assert_eq!((initial.rpm, initial.completed, initial.last_cylinder), (1200.0, 0, None));
    let mut order = Vec::new();
    let mut n = 0;
    for _ in 0..115 {
        seconds(&mut s, 0.001);
        let r = plant(&s).shaft().unwrap();
        assert_eq!(r.status, ShaftStatus::Running);
        assert!((r.kinetic_j - initial.kinetic_j - r.brake_j + r.load_j).abs() < 1e-8);
        assert_eq!((r.angle_deg / 90.0).floor() as u64, r.completed);
        assert!((r.air_kg - r.completed as f64 * 0.00045359237).abs() < 1e-15);
        assert_eq!(r.burned, r.completed);
        if r.completed > n {
            order.push(r.last_cylinder.unwrap());
            n = r.completed;
        }
        if n == 8 { break }
    }
    assert_eq!(order, [1, 3, 7, 2, 6, 5, 4, 8]);
    assert!(plant(&s).publications() > 8);
    assert!(plant(&s).shaft().unwrap().rpm > 1200.0);
    assert_eq!(plant(&s).fill().unwrap().rpm, 1200.0);
}

#[test]
fn shaft_replays_across_partial_sectors_load_and_reset() {
    let mut s = shaft(1000, true, 200);
    run(&mut s, 4000);
    s.execute(Command::Snapshot { name: "moving".into() }).unwrap();
    run(&mut s, 40000);
    let end = plant(&s).shaft().unwrap();
    assert!(end.completed > 0);
    s.execute(Command::Restore { name: "moving".into() }).unwrap();
    run(&mut s, 12345);
    let a = s.execute(Command::Charge).unwrap();
    assert_eq!(s.execute(Command::Charge).unwrap(), a);
    run(&mut s, 27655);
    assert_eq!(plant(&s).shaft().unwrap(), end);
    let mut loaded = shaft(1000, true, 400);
    run(&mut loaded, 44000);
    assert!(plant(&loaded).shaft().unwrap().rpm < 1200.0);
    assert_eq!(plant(&loaded).fill(), plant(&s).fill());
    s.execute(Command::Reset).unwrap();
    assert_eq!(plant(&s).shaft(), None);
    run(&mut s, 44000);
    assert_eq!(plant(&s).shaft().unwrap(), end);
}

#[test]
fn stale_stall_and_limit_freeze_instead_of_reseeding() {
    use eec_emu::charge::ShaftStatus;
    let mut s = shaft(1000, false, 200);
    seconds(&mut s, 0.06);
    assert_eq!(plant(&s).publications(), 1);
    let stale = plant(&s).shaft().unwrap();
    assert_eq!(stale.status, ShaftStatus::Stale);
    assert_eq!(stale.stale_after_states, Some(stale.origin_states + 312500));
    assert_eq!(stale.completed, 4);
    seconds(&mut s, 0.02);
    assert_eq!(plant(&s).shaft().unwrap(), stale);
    // With light braking an unfuelled rotor completes a motored sector.
    let mut s = shaft(0, true, 200);
    seconds(&mut s, 0.02);
    let coast = plant(&s).shaft().unwrap();
    assert_eq!((coast.completed, coast.burned, coast.air_kg), (1, 0, 0.0));
    assert!(coast.brake_j < 0.0 && coast.rpm < 1200.0);
    // The initial kinetic energy cannot cover a full 90 degrees of
    // brake load plus pumping and friction. Check the partial travel.
    let mut s = shaft(0, true, 5000);
    run(&mut s, 3);
    let initial = plant(&s).shaft().unwrap();
    let eec_emu::charge::CycleStatus::Point(c) = plant(&s).cycle_at(initial.origin_states) else { panic!("no cycle") };
    let angle = initial.kinetic_j / (5000.0 - c.brake_nm);
    assert!(angle < std::f64::consts::FRAC_PI_2);
    seconds(&mut s, 0.04);
    let stop = plant(&s).shaft().unwrap();
    assert_eq!(stop.status, ShaftStatus::Stalled);
    assert_eq!(stop.stale_after_states, None);
    assert_eq!((stop.rpm, stop.burned, stop.air_kg), (0.0, 0, 0.0));
    assert_eq!(stop.completed, 0);
    assert!((stop.angle_deg - angle.to_degrees()).abs() < 1e-9);
    assert!((initial.kinetic_j + stop.brake_j - stop.load_j).abs() < 1e-8);
    run(&mut s, 50);
    assert_eq!(plant(&s).shaft().unwrap(), stop);
    let mut s = configured(1000, 1200, 2400, true, V8.loaded_cell().replace("max_rpm = 6000", "max_rpm = 1201"));
    seconds(&mut s, 0.01);
    let limit = plant(&s).shaft().unwrap();
    assert_eq!(limit.status, ShaftStatus::Limit);
    assert_eq!(limit.stale_after_states, None);
    assert!((limit.rpm - 1201.0).abs() < 1e-10);
    assert_eq!(limit.completed, 0);
}

#[test]
fn reject_bad_shaft_atomically_and_do_not_start_at_zero_speed() {
    let mut s = configured(1000, 1200, 0, true, V8.loaded_cell());
    run(&mut s, 500);
    assert!(plant(&s).shaft_scenario().is_some() && plant(&s).shaft().is_none());
    let before = s.execute(Command::Charge).unwrap();
    let shaft = V8.shaft();
    for bad in [shaft.replace("= 1.0", "= 0"), shaft.replace("= 200", "= -1"), format!("{shaft}\nrpm = 1200")] {
        assert!(s.execute(Command::ChargeEngine { engine: ENGINE.into(), cell: format!("{}\n{bad}", V8.cell()) }).is_err());
    }
    assert_eq!(s.execute(Command::Charge).unwrap(), before);
}

#[test]
fn cylinder_mass_drives_the_cycle_not_the_reference() {
    use eec_emu::charge::CycleStatus;
    let point = |raw, reference| {
        let mut s = cell_session(raw, reference, 2400);
        assert_eq!(plant(&s).cycle_at(0), CycleStatus::Waiting);
        run(&mut s, 3);
        let p = plant(&s);
        let CycleStatus::Point(c) = p.cycle_at(p.fill().unwrap().states) else { panic!("no cycle") };
        c
    };
    let full = point(1000, 2000);
    let half = point(500, 2000);
    let zero = point(0, 2000);
    assert_eq!(full, point(1000, 100)); // ratio saturated, air unchanged
    assert!((full.input.m_air - 0.00045359237).abs() < 1e-14);
    assert_eq!(full.input.rpm, 1200.0);
    assert_eq!(full.output.q_fuel_j, 2.0 * half.output.q_fuel_j);
    assert!(full.output.work_j > half.output.work_j && full.brake_nm > half.brake_nm);
    assert!(zero.output.misfire && zero.brake_nm < 0.0);
    assert_eq!((zero.output.work_j, zero.output.q_fuel_j), (0.0, 0.0));
}

#[test]
fn conditional_only_while_fresh_and_rotating() {
    use eec_emu::charge::CycleStatus;
    let mut s = cell_session(1000, 1200, 0);
    run(&mut s, 3);
    assert_eq!(plant(&s).cycle_at(plant(&s).fill().unwrap().states), CycleStatus::Stopped);
    let mut s = cell_session(1000, 1200, 2400);
    run(&mut s, 3);
    let t = plant(&s).fill().unwrap().states;
    assert!(matches!(plant(&s).cycle_at(t + 312500), CycleStatus::Point(_)));
    assert_eq!(plant(&s).cycle_at(t + 312501), CycleStatus::Stale);
    assert_eq!(plant(&s).cycle_at(t - 1), CycleStatus::Stale);
    let obs = s.execute(Command::Charge).unwrap();
    s.execute(Command::Snapshot { name: "cell".into() }).unwrap();
    s.execute(Command::Reset).unwrap();
    assert_eq!(plant(&s).cycle_at(0), CycleStatus::Waiting);
    s.execute(Command::Restore { name: "cell".into() }).unwrap();
    assert_eq!(s.execute(Command::Charge).unwrap(), obs);
    let n = s.log().len();
    for (engine, cell) in [
        (ENGINE.replace("90.2208", "100"), V8.cell()),
        (ENGINE.replace("v = 3,", "v = 4,"), V8.cell()),
        (ENGINE.into(), V8.cell().replace("lambda = 1.0", "lambda = 0")),
        (ENGINE.into(), format!("{}\nm_air = 1", V8.cell())),
        (ENGINE.into(), " ".repeat(16385)),
    ] {
        assert!(s.execute(Command::ChargeEngine { engine, cell }).is_err());
    }
    assert_eq!(s.execute(Command::Charge).unwrap(), obs);
    assert_eq!(s.log().len(), n);
}

#[test]
fn fresh_fill_after_a_gap_does_not_restart_the_shaft() {
    // Deliberately shorter than one lap of this generated loop. A later
    // store can support a point but cannot reconstruct the missing motion.
    let cell = V8.loaded_cell().replace("max_age_ms = 50", "max_age_ms = 0.001");
    let mut s = configured(1000, 1200, 2400, true, cell);
    assert_eq!(plant(&s).max_age_states(), Some(6));
    run(&mut s, 3);
    let first = plant(&s).fill().unwrap().states;
    run(&mut s, 2);
    let second = plant(&s).fill().unwrap().states;
    assert!(second > first + 6);
    let stopped = plant(&s).shaft().unwrap();
    assert_eq!(stopped.status, eec_emu::charge::ShaftStatus::Stale);
    assert_eq!(stopped.stale_after_states, Some(first + 6));
    assert!(stopped.stale_after_states.unwrap() < second);
    let reply = s.execute(Command::Charge).unwrap();
    assert_eq!(reply.get("shaft").unwrap().get("stale_after_states").unwrap().as_i64(), Some((first + 6) as i64));
    assert!(matches!(plant(&s).cycle_at(second), eec_emu::charge::CycleStatus::Point(_)));
    run(&mut s, 10);
    assert_eq!(plant(&s).shaft(), Some(stopped));
    assert_eq!(plant(&s).publications(), 7);
}

fn source_site(profile: &str, fields: &str) -> String {
    profile.replacen("word = \"0x0030\"", &format!("word = \"0x0030\", {fields}"), 1)
}

const COPY: &str = r#"copy = { reader="8:0x200B", writer="8:0x200E", next_pc="8:0x2011", word="0x0144" }"#;

#[test]
fn equal_fill_inside_an_interrupt_does_not_claim_the_pending_boot_copy() {
    // Generated fixture only. The initial store seeds the word; the ISR
    // publishes the same value between the background load and store.
    let tail = [
        0xa1, 0, 2, 0x20, 0xfb, 0x20, 2, 0x1c, 0x20, // SP, enable, skip vector 1
        0xa0, 0x43, 0x40, 0xc0, 0x45, 0x40, 0x27, 0xfe, // copy, loop
        0xc0, 0x43, 0x30, 0xf1, // publish and return
    ];
    let (mut s, text) = with_tail(1000, 2000, 4, 2400, &tail);
    let profile = text.replace("8:0x2008", "8:0x201C").replace("8:0x200B", "8:0x201F");
    let copy = r#"copy = { reader="8:0x2014", writer="8:0x2017", next_pc="8:0x201A", word="0x0144" }"#;
    s.execute(Command::ChargePlant { profile: Some(format!("{profile}\n{copy}")) }).unwrap();
    run(&mut s, 6);
    let cpu = s.cpu_mut().unwrap();
    assert_eq!(cpu.pc, 0x2014);
    let irq = &mut cpu.bus.x65.as_deref_mut().unwrap().irq;
    irq.mask |= 1 << 1;
    irq.raise(1);
    run(&mut s, 1);
    assert_eq!(s.cpu().unwrap().pc, 0x201c);
    let read = s.cpu().unwrap().states - 21;
    run(&mut s, 3);
    let p = plant(&s);
    let saved = p.saved_copy().unwrap();
    let live = p.fill().unwrap();
    assert_eq!((saved.raw, live.raw, p.publications()), (1000, 1000, 1));
    assert_eq!((saved.read_states, saved.fill), (read, None));
    assert!(read < live.states && live.states < saved.states);
}

#[test]
fn saved_charge_waits_for_both_instructions_and_retains_the_read_time_fill() {
    // Load 0142 into R40, store to 0144, then repeat the foreground store.
    let (mut s, text) = with_tail(1000, 2000, 4, 2400,
        &[0xa0, 0x43, 0x40, 0xc0, 0x45, 0x40, 0x27, 0xf5]);
    let base = source_site(&text, r#"writer="8:0x2000",next_pc="8:0x2004""#);
    s.execute(Command::ChargePlant { profile: Some(format!("{base}\n{COPY}")) }).unwrap();
    run(&mut s, 4);
    let first = plant(&s).fill().unwrap();
    let read = s.cpu().unwrap().states;
    assert!(first.source_states.unwrap() < first.states && first.states < read);
    assert!(plant(&s).saved_copy().is_none());
    s.execute(Command::Snapshot { name: "pending".into() }).unwrap();
    run(&mut s, 1);
    let saved = plant(&s).saved_copy().unwrap();
    assert_eq!((saved.read_states, saved.states, saved.raw), (read, s.cpu().unwrap().states, 1000));
    assert_eq!(saved.fill, Some(first));
    run(&mut s, 2);
    let second = plant(&s).fill().unwrap();
    assert_eq!(second.raw, first.raw);
    assert!(second.states > saved.states);
    assert_eq!(plant(&s).saved_copy(), Some(saved));
    run(&mut s, 2);
    assert_eq!(plant(&s).saved_copy().unwrap().fill, Some(second));
    assert_eq!(plant(&s).publications(), 2);
    s.execute(Command::Restore { name: "pending".into() }).unwrap();
    run(&mut s, 1);
    assert_eq!(plant(&s).saved_copy(), Some(saved));
    s.execute(Command::Reset).unwrap();
    assert!(plant(&s).saved_copy().is_none());
}

#[test]
fn unmatched_copy_never_publishes_or_claims_provenance() {
    // The final store uses R36, which differs from the selected word.
    let (mut s, text) = with_tail(1000, 2000, 4, 2400, &[0xa0, 0x43, 0x40, 0xc0, 0x45, 0x36]);
    s.execute(Command::ChargePlant { profile: Some(format!("{text}\n{COPY}")) }).unwrap();
    run(&mut s, 5);
    assert!(plant(&s).saved_copy().is_none());
    assert_eq!((plant(&s).publications(), plant(&s).rejected()), (1, 0));
    for bad in [
        COPY.replace("0144", "0142"), COPY.replace("0144", "0145"),
        COPY.replace("200B", "2009"), COPY.replace("200E", "200B"),
        COPY.replace("2011", "2016"), COPY.replace("8:0x2011", "9:0x2011"),
        COPY.replace("8:0x", "3:0x"), COPY.replace("reader", "read"),
    ] {
        assert!(s.execute(Command::ChargePlant { profile: Some(format!("{text}\n{bad}")) }).is_err());
        assert_eq!(plant(&s).publications(), 1);
    }
}

#[test]
fn completed_history_wraps_without_losing_order_or_relabeling_old_fills() {
    use eec_emu::charge::SECTOR_HISTORY;
    let mut s = configured(1000, 1200, 8000, true, V8.loaded_cell());
    let empty = s.execute(Command::ChargeSectors).unwrap();
    assert_eq!(empty.get("completed").unwrap().as_i64(), Some(0));
    assert!(empty.get("sectors").unwrap().as_list().unwrap().is_empty());
    seconds(&mut s, 0.17);
    let p = plant(&s);
    let count = p.shaft().unwrap().completed;
    assert!(count > SECTOR_HISTORY as u64);
    let entries: Vec<_> = p.completed_sectors().collect();
    assert_eq!(entries.len(), SECTOR_HISTORY);
    let first = count - SECTOR_HISTORY as u64 + 1;
    for (i, &(row, arm)) in entries.iter().enumerate() {
        assert_eq!(row.number, first + i as u64);
        assert_eq!(row.cylinder, [1,3,7,2,6,5,4,8][(row.number as usize - 1) % 8]);
        assert_eq!(arm, "direct");
        assert_eq!(row.fill.raw, 1000);
        assert!(row.fill.states <= row.start_states && row.start_states < row.end_states);
        if i > 0 {
            assert_eq!(row.start_states, entries[i-1].0.end_states);
            assert_eq!(row.start_rpm, entries[i-1].0.end_rpm);
        }
        let delta = 0.5 * (row.end_rpm.powi(2) - row.start_rpm.powi(2)) * (std::f64::consts::PI / 30.0).powi(2);
        assert!((delta - row.brake_j + row.load_j).abs() < 1e-8);
    }
    let current = p.sector().unwrap();
    assert_eq!(entries.last().unwrap().0.end_states, current.start_states);
    let reply = s.execute(Command::ChargeSectors).unwrap();
    assert_eq!(reply.get("omitted").unwrap().as_i64(), Some((first - 1) as i64));
    assert_eq!(reply.get("sectors").unwrap().as_list().unwrap().len(), SECTOR_HISTORY);
    assert_eq!(s.execute(Command::ChargeSectors).unwrap(), reply);
    s.execute(Command::Snapshot { name: "full".into() }).unwrap();
    run(&mut s, 50000);
    let after = s.execute(Command::ChargeSectors).unwrap();
    assert_ne!(after, reply);
    s.execute(Command::Restore { name: "full".into() }).unwrap();
    assert_eq!(s.execute(Command::ChargeSectors).unwrap(), reply);
    run(&mut s, 12000);
    s.execute(Command::ChargeSectors).unwrap();
    run(&mut s, 38000);
    assert_eq!(s.execute(Command::ChargeSectors).unwrap(), after);
    s.execute(Command::Reset).unwrap();
    assert_eq!(s.execute(Command::ChargeSectors).unwrap(), empty);
}

#[test]
fn terminal_partial_travel_is_not_a_completed_cylinder() {
    let mut s = shaft(0, false, 200);
    run(&mut s, 3);
    let original = plant(&s).fill().unwrap();
    seconds(&mut s, 0.06);
    let p = plant(&s);
    let r = p.shaft().unwrap();
    assert_eq!(r.status, eec_emu::charge::ShaftStatus::Stale);
    assert!(r.completed > 0 && r.angle_deg > r.completed as f64 * 90.0);
    assert_eq!(p.completed_sectors().count() as u64, r.completed);
    assert!(p.completed_sectors().all(|(row, _)| row.fill==original && row.misfire));
    assert!(p.completed_sectors().last().unwrap().0.end_states < r.stale_after_states.unwrap());
    assert_eq!(r.burned, 0);
    let before = s.execute(Command::ChargeSectors).unwrap();
    seconds(&mut s, 0.04);
    assert_eq!(s.execute(Command::ChargeSectors).unwrap(), before);
}

#[test]
fn sector_preserves_the_selected_arm_until_a_mechanical_crossing() {
    use std::f64::consts::PI;
    // Same mass, two arms. The generated program clears the selector by
    // loading an even speed for subsequent publications.
    let (s, base) = with_tail(1000, 2000, 8, 2401, &[0xa1, 0x60, 9, 0x36, 0x27, 0xf7]);
    let profile = source_site(&base, r#"flag="0x0036",bit=0,writer="8:0x2000",next_pc="8:0x2004"},
        {name="fallback",word="0x0030""#);
    let mut s = model((s, profile), V8.loaded_cell());
    assert!(plant(&s).sector().is_none());
    run(&mut s, 1);
    let stamp = s.cpu().unwrap().states;
    run(&mut s, 2);
    let first = plant(&s).fill().unwrap();
    let initial = s.execute(Command::Charge).unwrap();
    let sec = initial.get("shaft").unwrap().get("sector").unwrap();
    assert_eq!(sec.get("source").unwrap().as_str(), Some("direct"));
    assert_eq!(sec.get("source_states").unwrap().as_i64(), Some(stamp as i64));
    assert_eq!(sec.get("source_writer").unwrap().as_str(), Some("8:0x2000"));
    assert_eq!(sec.get("start_states").unwrap().as_i64(), Some(first.states as i64));
    let torque = sec.get("brake_nm").unwrap().as_f64().unwrap();
    let w = first.rpm * PI / 30.0;
    let end = (w*w + PI*(torque - 200.0)).sqrt();
    let crossing = first.states + (6_250_000.0*PI/(w+end)).ceil() as u64;
    run(&mut s, 3);
    let p = plant(&s);
    assert_eq!(p.source(), Some("fallback"));
    assert_eq!(p.fill().unwrap().raw, first.raw);
    assert_eq!(p.fill().unwrap().source_states, None);
    let active = p.sector().unwrap();
    assert_eq!(active.fill, first);
    assert_eq!((active.source, active.cylinder), ("direct", 1));
    s.execute(Command::Snapshot { name: "split".into() }).unwrap();
    seconds(&mut s, 0.015);
    let p = plant(&s);
    assert_eq!(p.shaft().unwrap().completed, 1);
    let next = p.sector().unwrap();
    assert_eq!((next.source, next.cylinder), ("fallback", 3));
    let (done, name) = p.completed_sectors().next().unwrap();
    assert_eq!(name, "direct");
    assert_eq!(done.fill, first);
    assert_eq!(done.end_states, next.start_states);
    assert_eq!(next.fill.source_states, None);
    assert_eq!(next.start_states, crossing);
    assert!(next.fill.states <= next.start_states);
    assert!((next.start_rpm - end * 30.0 / PI).abs() < 1e-10);
    let later = s.execute(Command::Charge).unwrap();
    s.execute(Command::Restore { name: "split".into() }).unwrap();
    assert_eq!(plant(&s).sector().unwrap().fill, first);
    assert_eq!(plant(&s).completed_sectors().count(), 0);
    seconds(&mut s, 0.015);
    assert_eq!(s.execute(Command::Charge).unwrap(), later);
    s.execute(Command::Reset).unwrap();
    assert!(plant(&s).sector().is_none());
}

#[test]
fn sector_is_absent_before_evaluation_and_frozen_after_expiry() {
    use eec_emu::charge::ShaftStatus;
    let mut limit = configured(1000, 1200, 14000, true, V8.loaded_cell());
    run(&mut limit, 3);
    assert_eq!(plant(&limit).shaft().unwrap().status, ShaftStatus::Limit);
    assert!(plant(&limit).sector().is_none());
    let mut s = shaft(0, false, 200);
    run(&mut s, 3);
    assert!(plant(&s).sector().unwrap().misfire);
    seconds(&mut s, 0.055);
    assert_eq!(plant(&s).shaft().unwrap().status, ShaftStatus::Stale);
    let frozen = s.execute(Command::Charge).unwrap();
    assert!(plant(&s).sector().unwrap().misfire);
    seconds(&mut s, 0.02);
    assert_eq!(s.execute(Command::Charge).unwrap().get("shaft"), frozen.get("shaft"));
}

#[test]
fn a_store_immediately_followed_by_interrupt_entry_still_completed() {
    // Generated program: establish an on-chip stack, enable interrupts,
    // branch back to the fill writer. Vector 1 points to a local loop.
    let trial = |raise: bool| {
        let tail = [0xa1, 0, 2, 0x20, 0xfb, 0x27, 0xf6, 0x14, 0x20, 0x27, 0xfe];
        let (mut s, base) = with_tail(1000, 2000, 4, 2400, &tail);
        let profile = source_site(&base, r#"writer="8:0x2000",next_pc="8:0x2004""#);
        s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
        run(&mut s, 6);
        let cpu = s.cpu_mut().unwrap();
        assert_eq!(cpu.pc, 0x2008);
        assert!(cpu.f.i);
        if raise {
            let irq = &mut cpu.bus.x65.as_deref_mut().unwrap().irq;
            irq.mask |= 1 << 1;
            irq.raise(1);
        }
        run(&mut s, 1);
        let cpu = s.cpu().unwrap();
        assert_eq!(cpu.pc, if raise { 0x2014 } else { 0x200b });
        let p = plant(&s);
        assert_eq!(p.publications(), 2);
        assert_eq!(p.rejected(), 0);
        (p.fill().unwrap(), cpu.states)
    };
    let (plain, time) = trial(false);
    let (interrupted, later) = trial(true);
    assert_eq!(plain.states, time);
    assert_eq!(later, time + 21);
    assert_eq!(interrupted, plain);
}

#[test]
fn equal_candidate_stores_refresh_only_future_samples_and_restore_exactly() {
    // The first publication is before the declared candidate site. The
    // fixture then reloads the same raw value before every subsequent fill.
    let (mut s, base) = with_tail(1000, 2000, 4, 2400, &[0xa1, 0xe8, 3, 0x30, 0x27, 0xf7]);
    let profile = source_site(&base, r#"writer="8:0x200B", next_pc="8:0x200F""#);
    s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
    run(&mut s, 3);
    let first = plant(&s).fill().unwrap();
    assert_eq!((first.raw, first.source_states, first.source_writer), (1000, None, None));
    run(&mut s, 1);
    let stamp = s.cpu().unwrap().states;
    assert_eq!(plant(&s).fill(), Some(first));
    s.execute(Command::Snapshot { name: "stamp".into() }).unwrap();
    run(&mut s, 2);
    let second = plant(&s).fill().unwrap();
    assert_eq!(second.source_states, Some(stamp));
    assert_eq!(second.source_writer.unwrap().to_string(), "8:0x200B");
    assert_eq!(second.source_age_at(stamp-1), None);
    run(&mut s, 1);
    let newer = s.cpu().unwrap().states;
    assert_eq!(plant(&s).fill(), Some(second));
    let result = s.execute(Command::Charge).unwrap();
    let fill = result.get("fill").unwrap();
    assert_eq!(fill.get("source_age_states").unwrap().as_i64(), Some((second.states-stamp) as i64));
    assert_eq!(fill.get("source_age_now_states").unwrap().as_i64(), Some((newer-stamp) as i64));
    run(&mut s, 2);
    assert_eq!(plant(&s).fill().unwrap().source_states, Some(newer));
    s.execute(Command::Restore { name: "stamp".into() }).unwrap();
    run(&mut s, 2);
    assert_eq!(plant(&s).fill(), Some(second));
    s.execute(Command::Reset).unwrap();
    run(&mut s, 3);
    assert_eq!(plant(&s).fill().unwrap().source_states, None);
}

#[test]
fn source_time_follows_flags_even_when_two_sources_have_equal_values() {
    for speed in [2000, 2001] {
        let (mut s, base) = generated(2000, 2000, 4, speed);
        let profile = source_site(&base, r#"flag="0x0036",bit=0,writer="8:0x2000",next_pc="8:0x2004"},
            {name="fallback",word="0x0030""#);
        s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
        run(&mut s, 1);
        let stamp = s.cpu().unwrap().states;
        run(&mut s, 2);
        let p = plant(&s);
        let f = p.fill().unwrap();
        assert_eq!(f.raw, 2000);
        assert_eq!(p.source(), Some(if speed==2001 { "direct" } else { "fallback" }));
        assert_eq!(f.source_states, (speed==2001).then_some(stamp));
        assert_eq!(f.source_writer.is_some(), speed==2001);
        assert_eq!(f.speed_states, None);
    }
}

#[test]
fn unconfirmed_source_is_not_dated_or_used_as_an_air_override() {
    for end in ["8:0x2003", "8:0x2004"] {
        let (mut s, base) = with_tail(1000, 2000, 4, 2400, &[0xa1, 0xd0, 7, 0x30, 0x27, 0xf7]);
        let profile = source_site(&base, &format!(r#"writer="8:0x2000",next_pc="{end}""#));
        s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
        run(&mut s, 3);
        assert_eq!(plant(&s).fill().unwrap().source_states.is_some(), end=="8:0x2004");
        run(&mut s, 3);
        let f = plant(&s).fill().unwrap();
        assert_eq!((f.raw, f.source_states, f.source_writer), (2000, None, None));
        assert_eq!(plant(&s).rejected(), 0);
    }
}

#[test]
fn reject_invalid_source_sites_without_replacing_the_old_plant() {
    let (mut s, base) = fixture(1000, 2000);
    let timed = format!("{base}\nspeed_writer=\"8:0x2004\"\nspeed_next_pc=\"8:0x2008\"");
    s.execute(Command::ChargePlant { profile: Some(timed.clone()) }).unwrap();
    run(&mut s, 3);
    let before = s.execute(Command::Charge).unwrap();
    for fields in [
        r#"writer="8:0x2000""#, r#"next_pc="8:0x2004""#,
        r#"writer="0x2000",next_pc="0x2004""#,
        r#"writer="8:0x2000",next_pc="9:0x2004""#,
        r#"writer="8:0x2000",next_pc="8:0x2008""#,
        r#"writer="8:0x2000",next_pc="8:0x2004",extra=1"#,
        r#"writer="8:0x2008",next_pc="8:0x200B""#,
        r#"writer="8:0x2004",next_pc="8:0x2008""#,
        r#"writer="2:0x2000",next_pc="2:0x2004""#,
        r#"writer="8:0x2000",next_pc="8:0x2004",flag="0x0036",bit=0},
           {name="other",word="0x0030",writer="8:0x2000",next_pc="8:0x2004""#,
    ] {
        let profile = source_site(&timed, fields);
        assert!(s.execute(Command::ChargePlant { profile: Some(profile) }).is_err(), "{fields}");
        assert_eq!(s.execute(Command::Charge).unwrap(), before);
    }
}

#[test]
fn speed_update_does_not_refresh_an_older_fill() {
    // Initial speed comes from a different site. Subsequent speed writes
    // by the loop, even unchanged ones, have their own completion times.
    let (mut s, text) = with_tail(1000, 2000, 4, 2400, &[0xa1, 0xd0, 7, 0x36, 0x27, 0xf7]);
    let site = "\nspeed_writer = \"8:0x200B\"\nspeed_next_pc = \"8:0x200F\"\n";
    s.execute(Command::ChargePlant { profile: Some(text + site) }).unwrap();
    run(&mut s, 3);
    let first = plant(&s).fill().unwrap();
    assert_eq!((first.speed_raw, first.speed_states), (2400, None));
    run(&mut s, 1);
    let update = plant(&s).speed_update().unwrap();
    assert_eq!(update.raw, 2000);
    assert_eq!(update.states, s.cpu().unwrap().states);
    assert_eq!(plant(&s).fill(), Some(first));
    run(&mut s, 2);
    let second = plant(&s).fill().unwrap();
    assert_eq!((second.speed_raw, second.speed_states), (2000, Some(update.states)));
    s.execute(Command::Snapshot { name: "two".into() }).unwrap();
    run(&mut s, 1);
    assert!(plant(&s).speed_update().unwrap().states > second.states);
    let status = s.execute(Command::Charge).unwrap();
    let f = status.get("fill").unwrap();
    assert_eq!(f.get("speed_age_states").unwrap().as_i64(), Some((second.states - update.states) as i64));
    assert_eq!(f.get("speed_age_now_states").unwrap().as_i64(), Some((s.cpu().unwrap().states - update.states) as i64));
    assert_eq!(f.get("age_states").unwrap().as_i64(), Some((s.cpu().unwrap().states - second.states) as i64));
    assert_eq!(status.get("speed_update").unwrap().get("age_states").unwrap().as_i64(), Some(0));
    s.execute(Command::Restore { name: "two".into() }).unwrap();
    assert_eq!(plant(&s).speed_update(), Some(update));
    s.execute(Command::Reset).unwrap();
    assert_eq!(plant(&s).speed_update(), None);
}

#[test]
fn optional_speed_age_rejects_bad_inputs_without_replacing_the_cell() {
    let mut s = shaft(1000, true, 200);
    run(&mut s, 3);
    let before = s.execute(Command::Charge).unwrap();
    let attach = |v: &str| Command::ChargeEngine {
        engine: ENGINE.into(), cell: format!("max_speed_age_ms = {v}\n{}", V8.loaded_cell()),
    };
    // A policy needing a writer cannot be silently installed without one.
    assert!(s.execute(attach("50")).is_err());
    assert_eq!(s.execute(Command::Charge).unwrap(), before);
    let (s, text) = generated(1000, 1200, 8, 2400);
    let site = "\nspeed_writer=\"8:0x2004\"\nspeed_next_pc=\"8:0x2008\"\n";
    let mut s = model((s, text + site), V8.loaded_cell());
    run(&mut s, 3);
    let before = s.execute(Command::Charge).unwrap();
    for value in ["0", "-1", "10001", "false", "\"50\"", "0.0009"] {
        assert!(s.execute(attach(value)).is_err());
    }
    assert_eq!(s.execute(Command::Charge).unwrap(), before);
    assert_eq!(plant(&s).max_speed_age_states(), None);
}

#[test]
fn unobserved_speed_waits_for_a_paired_fill_before_feedback_handoff() {
    use eec_emu::charge::CycleStatus;
    // Only the loop writer is declared. Its first completion alone does
    // not establish the age of the earlier matching positive speed.
    let (s, text) = with_tail(1000, 1200, 8, 2400, &[0xa1, 0x60, 9, 0x36, 0x27, 0xf7]);
    let site = "\nspeed_writer=\"8:0x200B\"\nspeed_next_pc=\"8:0x200F\"\n";
    let cell = format!("max_speed_age_ms = 1\n{}", V8.loaded_cell());
    let mut s = model((s, text + site), cell);
    seed(&mut s, 0, 6);
    s.execute(Command::ChargeFeedback { crank: 0, sync: 6 }).unwrap();
    run(&mut s, 3);
    let first = plant(&s).fill().unwrap();
    assert_eq!((first.speed_raw, first.speed_states), (2400, None));
    assert_eq!(plant(&s).cycle_at(first.states), CycleStatus::SpeedUnobserved);
    assert_eq!(plant(&s).shaft(), None);
    assert!(!plant(&s).feedback_active());
    s.execute(Command::Snapshot { name: "pending".into() }).unwrap();
    run(&mut s, 1);
    let speed = plant(&s).speed_update().unwrap();
    assert_eq!(speed.raw, first.speed_raw);
    assert_eq!(plant(&s).cycle_at(speed.states), CycleStatus::SpeedUnobserved);
    assert_eq!(plant(&s).shaft(), None);
    run(&mut s, 2);
    let second = plant(&s).fill().unwrap();
    assert_eq!(second.speed_states, Some(speed.states));
    assert_eq!(plant(&s).shaft().unwrap().origin_states, second.states);
    assert!(plant(&s).feedback_active());
    let armed = s.execute(Command::Charge).unwrap();
    s.execute(Command::Restore { name: "pending".into() }).unwrap();
    assert!(!plant(&s).feedback_active());
    assert_eq!(plant(&s).shaft(), None);
    run(&mut s, 3);
    assert_eq!(s.execute(Command::Charge).unwrap(), armed);
}

#[test]
fn speed_age_bounds_the_point_but_not_an_already_moving_shaft() {
    use eec_emu::charge::{CycleStatus, ShaftStatus};
    let make = |guard: &str| {
        let (s, text) = generated(1000, 1200, 8, 2400);
        let site = "\nspeed_writer=\"8:0x2004\"\nspeed_next_pc=\"8:0x2008\"\n";
        model((s, text + site), format!("{guard}\n{}", V8.loaded_cell()))
    };
    let mut s = make("max_speed_age_ms = 1");
    let mut passive = make("");
    run(&mut s, 3);
    let f = plant(&s).fill().unwrap();
    let last = f.speed_states.unwrap() + 6250;
    assert_eq!(plant(&s).max_speed_age_states(), Some(6250));
    assert!(matches!(plant(&s).cycle_at(last), CycleStatus::Point(_)));
    assert_eq!(plant(&s).cycle_at(last + 1), CycleStatus::SpeedStale);
    assert_eq!(plant(&s).cycle_at(f.states + 312501), CycleStatus::Stale);
    // Many new fills use the unchanged speed; only the first speed
    // instruction ran. The two independent shafts must remain identical.
    run(&mut s, 20000);
    run(&mut passive, 20003);
    let now = s.cpu().unwrap().states;
    let recent = plant(&s).fill().unwrap();
    assert!(recent.states > last);
    assert_eq!(recent.speed_states, f.speed_states);
    assert_eq!(plant(&s).cycle_at(now), CycleStatus::SpeedStale);
    assert!(matches!(plant(&passive).cycle_at(now), CycleStatus::Point(_)));
    assert_eq!(plant(&s).shaft(), plant(&passive).shaft());
    assert_eq!(plant(&s).shaft().unwrap().status, ShaftStatus::Running);
    assert!(plant(&s).shaft().unwrap().completed > 0);
    assert_eq!(plant(&s).rejected(), 0);
}

#[test]
fn multiple_speed_sites_keep_the_fill_and_latest_writer_independent() {
    // The fixture clears its own speed, then returns to the fill store.
    let (mut s, profile) = with_tail(1000, 2000, 4, 2400, &[0xa1, 0, 0, 0x36, 0x27, 0xf7]);
    let sites = r#"
speed_writers = [
  {writer="8:0x2004",next_pc="8:0x2008"},
  {writer="8:0x200B",next_pc="8:0x200F"}
]
"#;
    s.execute(Command::ChargePlant { profile: Some(profile.clone() + sites) }).unwrap();
    run(&mut s, 3);
    let first = plant(&s).fill().unwrap();
    assert_eq!(first.speed_raw, 2400);
    assert_eq!(first.speed_writer.unwrap().to_string(), "8:0x2004");
    s.execute(Command::Snapshot { name: "before".into() }).unwrap();
    run(&mut s, 1);
    let zero = plant(&s).speed_update().unwrap();
    assert_eq!(zero.raw, 0);
    assert_eq!(zero.writer.to_string(), "8:0x200B");
    assert_eq!(zero.states, s.cpu().unwrap().states);
    assert_eq!(plant(&s).fill(), Some(first));
    assert_eq!(plant(&s).publications(), 1);
    run(&mut s, 2);
    let second = plant(&s).fill().unwrap();
    assert_eq!((second.speed_raw, second.speed_states, second.speed_writer), (0, Some(zero.states), Some(zero.writer)));
    run(&mut s, 1);
    assert!(plant(&s).speed_update().unwrap().states > zero.states);
    assert_eq!(plant(&s).fill(), Some(second));
    s.execute(Command::Restore { name: "before".into() }).unwrap();
    assert_eq!(plant(&s).fill(), Some(first));
    assert_eq!(plant(&s).speed_update().unwrap().raw, 2400);
    // A wrong second fall-through must not inherit a first-site timestamp.
    s.execute(Command::Reset).unwrap();
    let wrong = sites.replacen("8:0x200F", "8:0x200E", 1);
    s.execute(Command::ChargePlant { profile: Some(profile + &wrong) }).unwrap();
    run(&mut s, 4);
    assert_eq!(plant(&s).speed_update(), None);
    assert_eq!(plant(&s).fill(), Some(first));
}

#[test]
fn reject_mixed_duplicate_or_unmapped_speed_writers_atomically() {
    let (mut s, base) = fixture(1000, 2000);
    s.execute(Command::ChargePlant { profile: Some(base.clone()) }).unwrap();
    run(&mut s, 3);
    let before = s.execute(Command::Charge).unwrap();
    let row = r#"{writer="8:0x2004",next_pc="8:0x2008"}"#;
    let many = (0..9).map(|i| format!(r#"{{writer="8:0x21{i}0",next_pc="8:0x21{i}3"}}"#))
        .collect::<Vec<_>>().join(",");
    for bad in [
        "[]".into(), "true".into(), "[true]".into(), format!("[{many}]"),
        format!("[{row},{row}]"),
        format!("[{row}]\nspeed_writer=\"8:0x2000\"\nspeed_next_pc=\"8:0x2004\""),
        r#"[{writer="8:0x2000"}]"#.into(),
        r#"[{writer="0x2000",next_pc="0x2004"}]"#.into(),
        r#"[{writer="8:0x2008",next_pc="8:0x200B"}]"#.into(),
        r#"[{writer="8:0x2004",next_pc="9:0x2008"}]"#.into(),
        r#"[{writer="8:0x2004",next_pc="8:0x200C"}]"#.into(),
        r#"[{writer="8:0x2004",next_pc="8:0x2008",extra=1}]"#.into(),
        format!(r#"[{row},{{writer="5:0x2004",next_pc="5:0x2008"}}]"#),
    ] {
        let profile = format!("{base}\nspeed_writers={bad}");
        assert!(s.execute(Command::ChargePlant { profile: Some(profile) }).is_err(), "{bad}");
        assert_eq!(s.execute(Command::Charge).unwrap(), before);
    }
}

#[test]
fn optional_speed_site_requires_a_valid_bank_and_matching_fallthrough() {
    let (mut s, profile) = fixture(1000, 2000);
    let site = "\nspeed_writer = \"8:0x2004\"\nspeed_next_pc = \"8:0x2008\"\n";
    s.execute(Command::ChargePlant { profile: Some(profile.clone() + site) }).unwrap();
    for suffix in [
        "\nspeed_writer = \"8:0x2004\"".into(), "\nspeed_next_pc = \"8:0x2008\"".into(),
        site.replace("8:0x2008", "0:0x2008"), site.replace("8:", "5:"),
        site.replace("0x2004", "0x2008").replace("next_pc = \"8:0x2008", "next_pc = \"8:0x200B"),
    ] {
        assert!(s.execute(Command::ChargePlant { profile: Some(profile.clone() + &suffix) }).is_err());
    }
    run(&mut s, 3);
    assert_eq!(plant(&s).fill().unwrap().speed_states, Some(plant(&s).speed_update().unwrap().states));
    s.execute(Command::Reset).unwrap();
    s.execute(Command::ChargePlant { profile: Some(profile + &site.replace("0x2008", "0x2007")) }).unwrap();
    run(&mut s, 3);
    assert_eq!(plant(&s).speed_update(), None);
    assert_eq!(plant(&s).fill().unwrap().speed_states, None);
    assert_eq!(plant(&s).fill().unwrap().rpm, 1000.0);
}

#[test]
fn sample_after_the_store_including_repeated_identical_writes() {
    let (mut s, profile) = fixture(1000, 2000);
    s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
    run(&mut s, 2);
    assert_eq!(plant(&s).fill(), None);
    run(&mut s, 1);
    let f = plant(&s).fill().unwrap();
    assert_eq!((f.raw, f.reference, f.load_q15, f.saturated), (1000, 2000, 16384, false));
    assert_eq!(f.rpm, 1000.0);
    assert!((f.grams - 0.45359237).abs() < 1e-10);
    assert!((f.cyl_air_kgh - 54.4310844).abs() < 1e-9);
    assert_eq!(plant(&s).source(), Some("direct"));
    s.execute(Command::Snapshot { name: "first".into() }).unwrap();
    run(&mut s, 2);
    assert_eq!(plant(&s).publications(), 2);
    assert!(plant(&s).fill().unwrap().states > f.states);
    s.execute(Command::Restore { name: "first".into() }).unwrap();
    assert_eq!(plant(&s).fill(), Some(f));
    s.execute(Command::Reset).unwrap();
    assert_eq!(plant(&s).publications(), 0);
    assert_eq!(plant(&s).fill(), None);
    s.execute(Command::ChargePlant { profile: None }).unwrap();
    assert!(s.runtime().unwrap().charge.is_none());
}

#[test]
fn zero_is_data_and_saturation_only_limits_the_ratio() {
    for (raw, load, sat) in [(0, 0, false), (1999, 65503, false), (2000, 65535, true), (65535, 65535, true)] {
        let (mut s, profile) = fixture(raw, 1000);
        s.execute(Command::ChargePlant { profile: Some(profile) }).unwrap();
        run(&mut s, 3);
        let f = plant(&s).fill().unwrap();
        assert_eq!((f.raw, f.load_q15, f.saturated), (raw, load, sat));
    }
}

#[test]
fn last_source_can_be_guarded_and_a_miss_expires_the_previous_fill() {
    // The fixture clears R36 bit 0, then repeats the very same store.
    // Equality with R30 must not let the second write through.
    let (mut s, profile) = with_tail(1234, 2000, 6, 2001, &[0xa1, 0xd0, 0x07, 0x36, 0x27, 0xf7]);
    let guarded = profile.replace("word = \"0x0030\"", "word = \"0x0030\", flag = \"0x0036\", bit = 0");
    for bad in [
        guarded.replace(", bit = 0", ""),
        guarded.replace(", flag = \"0x0036\"", ""),
        guarded.replace("bit = 0", "bit = 8"),
        guarded.replace("0x0036\", bit", "0x2000\", bit"),
    ] {
        assert!(s.execute(Command::ChargePlant { profile: Some(bad) }).is_err());
    }
    s.execute(Command::ChargePlant { profile: Some(guarded) }).unwrap();
    run(&mut s, 3);
    assert_eq!(plant(&s).source(), Some("direct"));
    assert_eq!(plant(&s).fill().unwrap().raw, 1234);
    run(&mut s, 3);
    assert_eq!((plant(&s).publications(), plant(&s).rejected()), (2, 1));
    assert_eq!((plant(&s).fill(), plant(&s).source()), (None, None));
}

#[test]
fn bad_binding_is_atomic_and_bad_source_is_not_a_fallback() {
    let (mut s, text) = fixture(1234, 1000);
    s.execute(Command::ChargePlant { profile: Some(text.clone()) }).unwrap();
    let log = s.log().len();
    for profile in [
        text.replace("6250000", "6000000"), text.replace("cylinders = 4", "cylinders = 3"),
        text.replace("0x0030", "0x0031"), text.replace("1:0x2800", "1:0xE000"),
        text.replace("8:0x200B", "9:0x200B"), text.replace("0x0142", "0x2000"),
        text.replace("1000000", "0"), text.replace(&s.identity().unwrap().calibration.to_string(), "0123456789abcdef"),
        format!("{text}\nunknown = 3"), " ".repeat(eec_emu::charge::MAX_PROFILE_BYTES + 1),
    ] {
        assert!(s.execute(Command::ChargePlant { profile: Some(profile) }).is_err());
        assert_eq!(s.log().len(), log);
    }
    run(&mut s, 3);
    assert_eq!(plant(&s).fill().unwrap().raw, 1234);
    s.execute(Command::ChargePlant { profile: Some(text.replace("0x0030", "0x0036")) }).unwrap();
    run(&mut s, 2);
    assert_eq!(plant(&s).rejected(), 1);
    assert_eq!(plant(&s).fill(), None);
    let (mut s, profile) = fixture(1, 0);
    assert!(s.execute(Command::ChargePlant { profile: Some(profile) }).is_err());
}
