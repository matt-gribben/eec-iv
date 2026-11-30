//! RUTH (ATAFF, Mondeo 2.5 Duratec V6, EEC-V): an overrun "burble" remap, applied as a tuner
//! applies one, and the module seen to follow it on its engine plant.
//!
//! The trace is `research/05-hardware-io/ataff-definition/r16-overrun-burble.md`; the remap is
//! the test data `tests/data/tunes/ruth-overrun-burble.patch.toml` (calibration bytes, each with
//! the bytes it expects, then the checksum word). Simulation rule 1: the calibration edit is the
//! subject of the test, so it is the only change to the module. Nothing writes RAM and no input is
//! held. The drive is a real one: a warm engine, first to third gear at 40 % throttle, the
//! throttle closed at about 4400 rpm in third and the car left to coast.
//!
//! The checks read as a datalogger would: the module's RAM (the cut flag Rc3 bit 7, FACT
//! 9:73EC-9:7424; the commanded spark word 0x121E in 1/4 degree, FACT 0:2F56-0:3048) and the
//! plant's measurements (injector pulses counted on the pins, the advance the ignition stage
//! fired at).
mod common;

use eec_emu::addr::Addr;
use eec_emu::scp::{Request, Target};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use eec_emu::toml::{parse_toml, Value as Toml};

const PATCH: &str = "tests/data/tunes/ruth-overrun-burble.patch.toml";
/// Rc3: bit 7 the decel fuel cut, bit 1 its request (r3-closed-loop.md section 6, r16 section 1).
const RC3: u16 = 0x00C3;
/// The commanded spark, signed, 1/4 degree BTDC (r2-spark.md section 2.1).
const SPARK_CMD: u16 = 0x121E;
/// R60 bit 4: open loop (r3-closed-loop.md section 2).
const R60: u16 = 0x0060;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn hex_bytes(v: Option<&Toml>) -> Vec<u8> {
    v.and_then(Toml::as_str).expect("a hex byte string").split_whitespace().map(|b| u8::from_str_radix(b, 16).expect("hex byte")).collect()
}

/// Applies the patch file the way a tuner's tool would: every edit's expected bytes are checked
/// against the image first, then the edits are written, then the checksum word. Returns the
/// number of edits.
fn apply_patch(s: &mut Session) -> usize {
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PATCH)).unwrap();
    let doc = parse_toml(&text).unwrap();
    let Some(Toml::Table(edits)) = doc.get("edit") else { panic!("no [edit.*] tables") };
    let mut planned = Vec::new();
    for e in &edits.entries {
        let Toml::Table(t) = &e.value else { panic!("edit.{}", e.key) };
        let at = Addr::parse(t.get("addr").and_then(Toml::as_str).unwrap()).unwrap();
        let (old, new) = (hex_bytes(t.get("old")), hex_bytes(t.get("new")));
        assert_eq!(old.len(), new.len(), "edit.{}", e.key);
        let r = s.execute(Command::Read { addr: at, len: old.len() as u16 }).unwrap();
        let Some(Value::List(have)) = r.get("bytes") else { panic!("{r:?}") };
        let have: Vec<u8> = have.iter().map(|b| b.as_f64().unwrap() as u8).collect();
        assert_eq!(have, old, "edit.{}: the image is not the one this remap was written for", e.key);
        planned.push((at, new));
    }
    for (at, new) in &planned {
        s.execute(Command::PokeCal { addr: *at, bytes: new.clone() }).unwrap();
    }
    let Some(Toml::Table(ck)) = doc.get("checksum") else { panic!("no [checksum]") };
    let at = Addr::parse(ck.get("balance").and_then(Toml::as_str).unwrap()).unwrap();
    s.execute(Command::FixChecksum { at }).unwrap();
    planned.len()
}

/// One datalogger row, `t` seconds after the throttle closed.
#[derive(Debug, Clone, Copy)]
struct Row {
    t: f64,
    rpm: f64,
    /// Injector pulses the plant counted on the pins in the 0.1 s before this row.
    pulses: u64,
    /// Rc3 bit 7.
    cut: bool,
    /// 0x121E, degrees BTDC.
    commanded: f64,
    /// The advance the plant's ignition stage fired at, degrees BTDC (negative: ATDC).
    fired: f64,
    rejects: i64,
    lambda: f64,
    /// Afterfires in the exhaust in the 0.1 s before this row, and their heat, J.
    afterfires: u64,
    afterfire_j: f64,
}

fn pulses(s: &Session) -> u64 {
    match s.runtime().map(|r| &r.plant) {
        Some(eec_emu::runtime::Plant::Engine(e)) => e.out.inj_pulses,
        _ => panic!("the engine plant"),
    }
}

fn routine(s: &mut Session, text: &str, max: f64) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(max) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn ram(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

/// A warm start, the loop closed, a pull through three gears to about 4400 rpm, then the
/// throttle closed in third and 6 s of rows, 0.1 s apart. Also returns the cylinder count.
fn lift_off(s: &mut Session) -> (Vec<Row>, f64) {
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n", 60.0);
    // Warm and in closed loop, as a datalogger would wait for it: R60 bit 4 clear on two reads.
    let mut seen = 0;
    for waited in 0.. {
        assert!(waited < 120, "the loop did not close in 120 s");
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        seen = if ram(s, R60) & 0x10 == 0 { seen + 1 } else { 0 };
        if seen == 2 {
            break;
        }
    }
    routine(s, "gear 1\nthrottle 40 over 1\nwait until mph >= 20 timeout 20\ngear 2\nwait until mph >= 35 timeout 20\ngear 3\nwait until rpm >= 4400 timeout 30\n", 90.0);
    assert_eq!(ram(s, RC3) & 0x80, 0, "fuelling under load");
    let e = s.execute(Command::Engine(Default::default())).unwrap();
    let cylinders = e.get("ignition").and_then(|i| i.get("cylinders")).and_then(Value::as_f64).unwrap();
    routine(s, "throttle 0\n", 5.0);
    let mut rows = Vec::new();
    let mut last = pulses(s);
    let fired = |s: &Session| s.engine().map_or((0, 0.0), |e| (e.out.afterfires, e.out.afterfire_j));
    let mut last_af = fired(s);
    for i in 1..=60 {
        s.execute(Command::Run(RunLength::Seconds(0.1))).unwrap();
        let e = s.execute(Command::Engine(Default::default())).unwrap();
        let ign = e.get("ignition").unwrap();
        let l = e.get("lambda").and_then(Value::as_list).unwrap();
        let now = pulses(s);
        let af = fired(s);
        rows.push(Row {
            afterfires: af.0 - last_af.0,
            afterfire_j: af.1 - last_af.1,
            t: f64::from(i) * 0.1,
            rpm: e.get("rpm").and_then(Value::as_f64).unwrap(),
            pulses: now - last,
            cut: ram(s, RC3) & 0x80 != 0,
            commanded: f64::from(s.cpu().unwrap().bus.peek16(SPARK_CMD) as i16) / 4.0,
            fired: ign.get("fired_adv").and_then(Value::as_f64).unwrap(),
            rejects: ign.get("rejects").and_then(Value::as_i64).unwrap(),
            lambda: l.iter().filter_map(Value::as_f64).sum::<f64>() / l.len() as f64,
        });
        last = now;
        last_af = af;
    }
    for r in &rows {
        eprintln!(
            "t {:3.1} s  {:4.0} rpm  pulses {:2}  cut {}  commanded {:6.2}  fired {:6.2}  rejects {}  lambda {:.2}  afterfires {} ({:.0} J)",
            r.t, r.rpm, r.pulses, r.cut as u8, r.commanded, r.fired, r.rejects, r.lambda, r.afterfires, r.afterfire_j
        );
    }
    (rows, cylinders)
}

/// Every injector of a sequential engine opens once in two revolutions.
fn full_rate(r: &Row, cylinders: f64) -> f64 {
    cylinders * r.rpm / 120.0 * 0.1
}

/// The coast-down after the cut: held to 1300 rpm, fuel back through 1050 rpm (1:348A) and the
/// engine still running in gear near lambda 1.
fn coast_down(s: &mut Session) {
    routine(s, "wait until rpm < 1300 timeout 60\n", 90.0);
    assert_ne!(ram(s, RC3) & 0x80, 0, "still cut at 1300 rpm");
    routine(s, "wait until rpm < 1000 timeout 30\nwait 3\n", 60.0);
    let e = s.execute(Command::Engine(Default::default())).unwrap();
    let rpm = e.get("rpm").and_then(Value::as_f64).unwrap();
    let l = e.get("lambda").and_then(Value::as_list).unwrap();
    let lambda = l.iter().filter_map(Value::as_f64).sum::<f64>() / l.len() as f64;
    assert_eq!(ram(s, RC3) & 0x80, 0, "fuel again below 1050 rpm");
    assert!(!e.get("stalled").and_then(Value::as_bool).unwrap() && rpm > 700.0 && (0.9..1.1).contains(&lambda), "{e:?}");
}

/// The frames' data RUTH sent for a functional OBD-II request (SAE J1979 on J1850 PWM: function
/// 0x6A, answered on 0x6B), as a scan tool reads them.
fn obd(s: &mut Session, data: &[u8]) -> Vec<Vec<u8>> {
    let request = Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), data) };
    let r = s.execute(Command::ScpRequest { request, wait_s: Some(1.0) }).unwrap();
    let Some(Value::List(frames)) = r.get("responses") else { panic!("{r:?}") };
    frames
        .iter()
        .map(|f| match f.get("data") {
            Some(Value::List(d)) => d.iter().map(|b| b.as_f64().unwrap() as u8).collect(),
            _ => panic!("{f:?}"),
        })
        .collect()
}

/// A scan tool after the drive: mode 01 PID 01 (MIL bit and stored-code count; it must answer,
/// so the link is up) and the mode 07 pending list (FACT 0:5925-0:59D0 for its layout; RUTH sent
/// no mode 07 frame with nothing pending in these runs).
fn scan(s: &mut Session) -> (u8, Vec<u16>) {
    let status = obd(s, &[0x01, 0x01]);
    assert_eq!(status.first().map(|f| (f[0], f[1])), Some((0x41, 0x01)), "mode 01 PID 01: {status:02X?}");
    let mut pending = Vec::new();
    for d in obd(s, &[0x07]) {
        assert_eq!(d.first(), Some(&0x47), "{d:02X?}");
        pending.extend(d[1..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from(c[0]) << 8 | u16::from(c[1])).filter(|&c| c != 0));
    }
    (status[0][2], pending)
}

/// The patch applies to RUTH's own bytes, changes only what it names, and leaves the image with a
/// code checksum of zero (the loop at 8:7E43), as a flashed tune must.
#[test]
fn the_remap_applies_to_ruth_and_keeps_its_checksum() {
    let Some(mut s) = ruth() else { return };
    let stock = s.current_image().unwrap();
    let n = apply_patch(&mut s);
    assert_eq!(n, 4);
    let edits = s.execute(Command::Edits).unwrap();
    assert_eq!(edits.get("count").and_then(Value::as_i64), Some(5), "four calibration edits and the checksum word: {edits:?}");
    let tuned = s.current_image().unwrap();
    let changed = stock.iter().zip(&tuned).filter(|(a, b)| a != b).count();
    assert!(changed <= 4 + 3 + 1 + 7 + 7 + 2, "{changed} bytes differ");
    assert_eq!(eec_emu::image::classify(&tuned).unwrap().0.checksum, Some(0), "the tuned image sums to zero");
}

/// Stock: closing the throttle at 4400 rpm in third requests the cut at once (the quick route,
/// 0x03AC bits 7 and 6 clear), the torque request ramp (1:642E) takes the spark down and then
/// the cylinders out, and the injectors stop about 2 s after the lift.
#[test]
fn stock_ruth_cuts_the_fuel_soon_after_the_throttle_closes() {
    let Some(mut s) = ruth() else { return };
    let (rows, cyl) = lift_off(&mut s);
    let cut_at = rows.iter().find(|r| r.cut).expect("the cut flag").t;
    let dry_at = rows.iter().find(|r| r.pulses == 0).expect("the injectors stop").t;
    eprintln!("stock: cut flag at {cut_at:.1} s, injectors stopped at {dry_at:.1} s");
    assert!(cut_at <= 0.3, "the cut flag comes at once: {cut_at:.1} s");
    assert!(dry_at <= 3.0, "the injectors stop within 3 s: {dry_at:.1} s");
    // While every cylinder is still fuelled the stock spark is before top dead centre or within a
    // degree of it: the ramp spends its retard in about a second and then takes cylinders out.
    let full: Vec<&Row> = rows.iter().filter(|r| r.t < dry_at && r.pulses as f64 >= 0.9 * full_rate(r, cyl)).collect();
    assert!(full.iter().all(|r| r.fired > -1.0), "stock fires no later than TDC on a full fuelling: {full:?}");
    assert!(full.len() <= 16, "all six fuelled for {} rows of 0.1 s", full.len());
    assert!(rows[0].pulses as f64 >= 0.9 * full_rate(&rows[0], cyl) && rows[0].fired > 20.0, "{:?}", rows[0]);
    // The exhaust (r16 section 7): the tip-out's rich, misfiring charges (the port film released
    // as the manifold empties, λ about 0.5) light in the pipe at the lift-off.
    assert!(rows.iter().filter(|r| r.t <= 0.2).map(|r| r.afterfires).sum::<u64>() >= 1, "the lift-off pops: {rows:?}");
    let (mil, p) = scan(&mut s);
    eprintln!("stock: MIL bit and stored count {mil:02X}, pending {p:04X?}");
    coast_down(&mut s);
}

/// Remapped: the cut waits 2.1 s (1:34B5 = 16 counts of 1/8 s), the injectors keep firing every
/// cylinder through the window, the module commands and the stage fires about 9 degrees ATDC,
/// then the stock ramp cuts the fuel and the cut holds to 1050 rpm as before.
#[test]
fn remapped_ruth_burbles_on_the_overrun_then_cuts() {
    let Some(mut s) = ruth() else { return };
    apply_patch(&mut s);
    let (rows, cyl) = lift_off(&mut s);
    let cut_at = rows.iter().find(|r| r.cut).expect("the cut flag after the window").t;
    let dry_at = rows.iter().find(|r| r.pulses == 0).expect("the injectors stop after the window").t;
    eprintln!("remapped: cut flag at {cut_at:.1} s, injectors stopped at {dry_at:.1} s");
    assert!((2.0..=2.6).contains(&cut_at), "the cut waits for the window: {cut_at:.1} s");
    assert!(dry_at > cut_at && dry_at <= cut_at + 2.5, "then the stock ramp cuts: {dry_at:.1} s");
    let window: Vec<&Row> = rows.iter().filter(|r| r.t < 2.0).collect();
    assert!(window.iter().all(|r| !r.cut && r.pulses as f64 >= 0.9 * full_rate(r, cyl)), "every cylinder fuelled in the window: {window:?}");
    // Once the decel spark has settled (the dashpot and decel mode take a few passes), the
    // module commands -9 degrees and the stage fires there, inside its SAW window.
    let late: Vec<&Row> = window.iter().copied().filter(|r| r.t >= 0.6).collect();
    let rejects = late[0].rejects;
    for r in &late {
        assert!((-9.75..=-8.0).contains(&r.commanded), "commanded {:.2} at {:.1} s", r.commanded, r.t);
        assert!((r.fired - r.commanded).abs() < 0.5, "fired {:.2} against commanded {:.2} at {:.1} s", r.fired, r.commanded, r.t);
        assert_eq!(r.rejects, rejects, "no SAW rejected at {:.1} s", r.t);
        assert!((0.85..1.15).contains(&r.lambda), "the loop holds the mixture: {:.2} at {:.1} s", r.lambda, r.t);
    }
    // The exhaust (r16 section 7.4): the lift-off pops as stock does; in the window nothing is
    // left to light. The loop holds λ about 1 and at 9 degrees ATDC the cycle burns about 98 % of
    // each charge before EVO, so each slug is burned gas with a trace of fuel and no oxygen; nor
    // in the ramp after it, where the cut cylinders' film vapour is far under the lean limit.
    // A rich overrun (not this remap: the closed-throttle open loop is untraced) is what would
    // leave fuel to meet air.
    assert!(rows.iter().filter(|r| r.t <= 0.2).map(|r| r.afterfires).sum::<u64>() >= 1, "the lift-off pops: {rows:?}");
    assert_eq!(rows.iter().filter(|r| r.t >= 0.3).map(|r| r.afterfires).sum::<u64>(), 0, "nothing lights in the window or the ramp: {rows:?}");
    let (mil, p) = scan(&mut s);
    eprintln!("remapped: MIL bit and stored count {mil:02X}, pending {p:04X?}");
    assert_eq!(mil, 0, "no MIL and no stored code");
    assert!(!p.iter().any(|c| (0x0300..=0x0306).contains(c)), "no misfire code from the late spark: {p:04X?}");
    coast_down(&mut s);
}

/// The remap as its own image, for the UI and other tools: RUTH.bin with the patch file applied
/// by the session (the edits, then the checksum word), written out in RUTH.bin's own layout
/// (`Session::current_image`). The saved bin is that image byte for byte (`EEC_WRITE_GOLDEN=1`
/// writes it), differs from RUTH.bin only at the patch's addresses, and loads as RUTH's strategy
/// with the remap's bytes in place.
#[test]
fn the_remapped_image_is_saved_as_its_own_bin() {
    let Some(mut s) = ruth() else { return };
    apply_patch(&mut s);
    let got = s.current_image().unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations/ATAFF/tunes/RUTH-overrun-burble.bin");
    if std::env::var_os("EEC_WRITE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &got).unwrap();
    }
    let saved = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(saved == got, "the saved bin is the patched image");
    let stock = common::required("ATAFF/roms/RUTH.bin").unwrap();
    assert_eq!(saved.len(), stock.len());
    let changed = saved.iter().zip(&stock).filter(|(a, b)| a != b).count();
    assert!((1..=32).contains(&changed), "only the patch's bytes and the checksum word differ: {changed}");
    // Loaded fresh, it is RUTH's strategy with the remap in place.
    let mut t = Session::with_registry(common::library().clone());
    t.execute(Command::Load { path: "RUTH-overrun-burble.bin".into(), image: saved, layout: None }).unwrap();
    let r = t.execute(Command::Read { addr: Addr::parse("1:0x34B5").unwrap(), len: 1 }).unwrap();
    let Some(Value::List(b)) = r.get("bytes") else { panic!("{r:?}") };
    assert_eq!(b[0].as_f64(), Some(16.0), "the 2 s window");
    t.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert!(t.engine().is_some(), "RUTH's ledger applies: the engine plant runs it");
}
