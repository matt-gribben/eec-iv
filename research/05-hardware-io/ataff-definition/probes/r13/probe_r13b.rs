//! Probe for r13-sensor-faults.md section R13b (why the MAF-open engine stalls): RUTH warm on its
//! engine plant, the MAF wire pulled through the fault layer (`fault_add maf counts 0`), and the
//! module's air terms logged against the plant's own air. Not part of the test suite: copy this
//! file to `emulator/tests/probe_r13b.rs` and run
//! `cargo test --release --test probe_r13b -- --nocapture --test-threads 1`.
//!
//! Nothing here writes the module's RAM, calibration or code. The plant is held only where the
//! run says so: `PROBE_RUN=dyno` holds the engine speed as a dyno cell does (a real test
//! condition, named in the output). Runs (env PROBE_RUN, comma separated; default all):
//! - `sweep`: healthy MAF, neutral, throttle 0-15 % held 8 s each; one row at the end of each.
//!   The module computes the throttle air 0x0352 every pass whether or not it uses it, so this
//!   compares its throttle-air estimate with its own MAF air and the plant's air, healthy.
//! - `dyno`: healthy then MAF open at 10 % throttle with the speed held (1100, 1600, 2500 rpm).
//! - `free`: neutral, 10 % throttle steady 8 s, then the MAF wire opened; rows every 20 ms.
//! - `tipin`: the MAF wire opened at idle, 5 s later 10 % throttle; rows every 20 ms.
//! - `keyon`: the MAF wire open before the key is turned (as E3/E4), warm start, idle 30 s, then
//!   10 % throttle; rows every 20 ms. `PROBE_THR` sets the throttle (default 10).
//! - `kam`: as `keyon`, but the car has been driven first: a healthy warm start and 30 s idle
//!   (the module learns its closed throttle into keep-alive memory), engine stopped, key off
//!   with the battery connected, the MAF wire opened, key on, start, idle 30 s, 10 % throttle.
mod common;

use eec_emu::faults::parse_spec;
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn run(s: &mut Session, secs: f64) {
    s.execute(Command::Run(RunLength::Seconds(secs))).unwrap();
}

fn routine(s: &mut Session, text: &str) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn engine(s: &mut Session, e: EngineSettings) {
    s.execute(Command::Engine(e)).unwrap();
}

fn w(s: &Session, a: u16) -> u16 {
    s.cpu().unwrap().bus.peek16(a)
}

fn b(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

/// One count of 0x019A / 0x0352 / 0x0186 is 2^-22 lb of air per intake event (ledger
/// `ram.air_charge`, r3-fuel-scaling.md section 3).
const G_PER_COUNT: f64 = 453.59237 / 4194304.0;

fn header() {
    println!(
        "{:>7} {:>6} {:>4} {:>6} {:>6} {:>6} {:>6} | {:>5} {:>5} | {:>6} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>5} {:>4} | {:>4} {:>6} {:>6} {:>6} {:>6} | {:>5} {:>4} {:>4} {:>4}",
        "t", "rpm", "thr", "map", "meter", "cylkgh", "plantC", "lam1", "lam2", "019A", "0186", "0352", "ratio", "0350", "0260", "0258", "0359", "089B", "tpC", "0178", "017C", "017A", "1500", "pw", "R68", "R58", "R7C"
    );
}

/// One row: the plant's air (meter flow, cylinder flow and the charge per intake event in the
/// module's counts) against the module's air terms.
fn row(s: &Session, t: f64) {
    let e = s.engine().unwrap();
    let st = &e.state;
    let cyl = e.cfg.geometry.cylinders() as f64;
    // Plant charge per intake event, g -> counts: cylinder flow / (rpm / 120 x cylinders).
    let plant_c = if st.rpm > 1.0 { st.cyl_air_kgh / 3.6 / (st.rpm / 120.0 * cyl) / G_PER_COUNT } else { 0.0 };
    let l = st.lambda.as_slice();
    let a19 = w(s, 0x019A);
    println!(
        "{:7.3} {:6.0} {:4.1} {:6.1} {:6.1} {:6.1} {:6.0} | {:5.2} {:5.2} | {:6} {:6} {:6} {:6.3} | {:6} {:6} {:6} {:5} {:4} | {:4} {:6} {:6} {:6} {:6} | {:5} {:#04x} {:#04x} {:#04x}",
        t,
        st.rpm,
        e.ctl.throttle * 100.0,
        st.map_ratio * e.cfg.baro_kpa,
        st.airflow_kgh,
        st.cyl_air_kgh,
        plant_c,
        l.first().copied().unwrap_or(0.0),
        l.get(1).copied().unwrap_or(0.0),
        a19,
        w(s, 0x0186),
        w(s, 0x0352),
        if plant_c > 1.0 { w(s, 0x0352) as f64 / plant_c } else { 0.0 },
        w(s, 0x0350),
        w(s, 0x0260),
        w(s, 0x0258),
        b(s, 0x0359),
        b(s, 0x089B),
        w(s, 0x0388) >> 6,
        w(s, 0x0178),
        w(s, 0x017C),
        w(s, 0x017A),
        w(s, 0x1500),
        w(s, 0x1208),
        b(s, 0x0068),
        b(s, 0x0058),
        b(s, 0x007C),
    );
}

fn start_warm(s: &mut Session) {
    routine(s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n");
    run(s, 20.0);
}

fn thr(p: f64) -> EngineSettings {
    EngineSettings { throttle: Some(p), ..Default::default() }
}

fn series(s: &mut Session, t0: &mut f64, secs: f64, step: f64) {
    let n = (secs / step).round() as usize;
    for _ in 0..n {
        run(s, step);
        *t0 += step;
        row(s, *t0);
        if s.engine().unwrap().state.rpm < 1.0 {
            println!("  (stopped)");
            break;
        }
    }
}

fn wanted(name: &str) -> bool {
    std::env::var("PROBE_RUN").map(|v| v.split(',').any(|x| x == name)).unwrap_or(true)
}

#[test]
fn r13b_sweep() {
    if !wanted("sweep") {
        return;
    }
    let Some(mut s) = ruth() else { return };
    println!("\n== sweep: healthy MAF, neutral, throttle held 8 s at each step; row at the end");
    start_warm(&mut s);
    header();
    let mut t = 0.0;
    for p in [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 15.0, 0.0] {
        engine(&mut s, thr(p));
        run(&mut s, 8.0);
        t += 8.0;
        row(&s, t);
    }
}

#[test]
fn r13b_dyno() {
    if !wanted("dyno") {
        return;
    }
    for rpm in [1100.0, 1600.0, 2500.0] {
        let Some(mut s) = ruth() else { return };
        println!("\n== dyno: speed held at {rpm} rpm by the dyno (a test-cell condition), 10 % throttle; healthy 10 s, then `maf counts 0` (wire open), rows every 50 ms for 3 s");
        start_warm(&mut s);
        engine(&mut s, EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(10.0), ..Default::default() });
        run(&mut s, 10.0);
        header();
        let mut t = 0.0;
        row(&s, t);
        s.execute(Command::FaultAdd { spec: parse_spec("maf counts 0").unwrap() }).unwrap();
        series(&mut s, &mut t, 3.0, 0.05);
        series(&mut s, &mut t, 6.0, 1.0);
    }
}

#[test]
fn r13b_free() {
    if !wanted("free") {
        return;
    }
    let Some(mut s) = ruth() else { return };
    println!("\n== free: neutral, 10 % throttle steady 8 s (healthy), then `maf counts 0`, rows every 20 ms");
    start_warm(&mut s);
    engine(&mut s, thr(10.0));
    run(&mut s, 8.0);
    header();
    let mut t = 0.0;
    row(&s, t);
    s.execute(Command::FaultAdd { spec: parse_spec("maf counts 0").unwrap() }).unwrap();
    series(&mut s, &mut t, 2.5, 0.02);
}

#[test]
fn r13b_tipin() {
    if !wanted("tipin") {
        return;
    }
    let Some(mut s) = ruth() else { return };
    println!("\n== tipin: `maf counts 0` at warm idle, 5 s, then 10 % throttle, rows every 20 ms");
    start_warm(&mut s);
    header();
    let mut t = 0.0;
    row(&s, t);
    s.execute(Command::FaultAdd { spec: parse_spec("maf counts 0").unwrap() }).unwrap();
    series(&mut s, &mut t, 5.0, 1.0);
    engine(&mut s, thr(10.0));
    series(&mut s, &mut t, 2.0, 0.02);
}

#[test]
fn r13b_keyon() {
    if !wanted("keyon") {
        return;
    }
    let p: f64 = std::env::var("PROBE_THR").ok().and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let Some(mut s) = ruth() else { return };
    println!("\n== keyon: `maf counts 0` before the key is turned, warm start, idle 30 s, then {p} % throttle, rows every 20 ms");
    s.execute(Command::FaultAdd { spec: parse_spec("maf counts 0").unwrap() }).unwrap();
    header();
    let mut t = 0.0;
    row(&s, t);
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\n");
    println!("  after start: 0x08E6 = {} 0x017C = {} R58 = {:#04x}", w(&s, 0x08E6), w(&s, 0x017C), b(&s, 0x0058));
    series(&mut s, &mut t, 30.0, 2.0);
    engine(&mut s, thr(p));
    series(&mut s, &mut t, 2.0, 0.02);
}

#[test]
fn r13b_kam() {
    if !wanted("kam") {
        return;
    }
    let p: f64 = std::env::var("PROBE_THR").ok().and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let Some(mut s) = ruth() else { return };
    println!("\n== kam: healthy warm start and idle, key off (battery kept), `maf counts 0`, key on, start, idle 30 s, then {p} % throttle");
    start_warm(&mut s);
    header();
    let mut t = 0.0;
    row(&s, t);
    println!("  KAM closed TP 0x08E6 = {} (R58 = {:#04x})", w(&s, 0x08E6), b(&s, 0x0058));
    routine(&mut s, "stop\nwait 3\nkey off\nwait 3\n");
    s.execute(Command::FaultAdd { spec: parse_spec("maf counts 0").unwrap() }).unwrap();
    routine(&mut s, "key on\nwait 3\nstart\n");
    println!("  after key on: 0x08E6 = {} 0x017C = {} R58 = {:#04x}", w(&s, 0x08E6), w(&s, 0x017C), b(&s, 0x0058));
    series(&mut s, &mut t, 30.0, 2.0);
    engine(&mut s, thr(p));
    series(&mut s, &mut t, 2.0, 0.02);
    series(&mut s, &mut t, 6.0, 1.0);
}
