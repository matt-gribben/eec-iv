//! RUTH (ATAFF, Mondeo 2.5 V6, EEC-V): the lead target image (EEC-V build plan §0.3).
//!
//! V3: its ledger carries the static census's definitions (115 tables, 466 functions, every one
//! in bank 1), the session matches the image to it, and a run reads the tables it names in
//! their bank, with the column counts the definitions give.
//!
//! Engine: its profile drives the engine plant. RUTH cranks, starts and idles on its own fuel
//! and spark, and closes the loop on its HEGOs.
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use std::collections::BTreeMap;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[test]
fn ruth_opens_with_its_definitions() {
    let Some(s) = ruth() else { return };
    let cpu = s.cpu().unwrap();
    let def = eec_emu::tables::definition_for(common::library(), &cpu.bus).expect("RUTH's definition");
    assert_eq!((def.tables.len(), def.functions.len()), (115, 466));
    assert!(def.tables.iter().all(|t| t.bank == Some(1)) && def.functions.iter().all(|f| f.bank == Some(1)));
    // The base spark pair of ATAFF-v5r §2.2: 11 x 9 signed bytes at 1:426A and 1:42CD.
    for a in [0x426A, 0x42CD] {
        let t = def.tables.iter().find(|t| t.addr == a).unwrap_or_else(|| panic!("1:{a:04X}"));
        assert_eq!((t.ncols(), t.signed), (11, true), "1:{a:04X}");
    }
}

/// A run at 1500 rpm (3 PIPs per revolution) looks up dozens of RUTH's tables in data bank 1;
/// every one the definition names has the definition's column count.
#[test]
fn ruth_reads_its_defined_tables_in_bank_1() {
    let Some(mut s) = ruth() else { return };
    let def = eec_emu::tables::definition_for(common::library(), &s.cpu().unwrap().bus).unwrap();
    let defined: BTreeMap<u16, usize> = def.tables.iter().map(|t| (t.addr, t.ncols())).collect();
    s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(3) }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    let seen = s.cursor().unwrap().tables();
    assert!(seen.len() >= 40, "{} tables looked up", seen.len());
    let mut matched = 0;
    for (a, h) in &seen {
        assert_eq!(h.bank, Some(1), "{a:04X}");
        if let Some(&n) = defined.get(a) {
            assert_eq!(h.ncols as usize, n, "1:{a:04X}: the run's column count against the definition's");
            matched += 1;
        }
    }
    assert!(matched >= 40, "{matched} of {} lookups are defined tables", seen.len());
}

/// The engine plant's status, read as numbers.
struct Status(Value);

impl Status {
    fn of(s: &mut Session) -> Status {
        Status(s.execute(Command::Engine(Default::default())).unwrap())
    }
    fn num(&self, k: &str) -> f64 {
        self.0.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("{k}"))
    }
    fn lambda(&self) -> f64 {
        let l = self.0.get("lambda").and_then(Value::as_list).unwrap();
        l.iter().filter_map(Value::as_f64).sum::<f64>() / l.len() as f64
    }
    fn stalled(&self) -> bool {
        self.0.get("stalled").and_then(Value::as_bool).unwrap()
    }
    fn ignition(&self, k: &str) -> &Value {
        self.0.get("ignition").and_then(|i| i.get(k)).unwrap_or_else(|| panic!("ignition.{k}"))
    }
}

#[test]
fn ruth_profile_reads_its_supply_and_its_spark_stage() {
    if common::required("ATAFF/roms/RUTH.bin").is_none() {
        return;
    }
    let held = common::library().by_key("v4-66746242c7de2640".parse().unwrap()).expect("RUTH's ledger");
    let e = held.profile.engine.as_ref().expect("RUTH's engine profile");
    assert_eq!(e.ad.vpwr, Some(eec_emu::ledger::AnalogIn::Ext(8)));
    assert!(e.ignition.saw_restart);
    // The HEGO word as 9:8C1C reads it: upright, no offset, 39285 counts a volt, a 10-bit
    // reading x 64 with bit 5 as the sign (r3-closed-loop.md section 4).
    assert!(!e.inputs.ego_inverted);
    assert_eq!(e.inputs.ego_network, Some((0.0, 39285.0)));
    assert_eq!(e.inputs.ego_word_step, 64);
}

/// A warm start with no RPM hold: the PATS route of the profile lets RUTH fuel; it sends the
/// multi-spark code while cranking, then multi-spark SAWs the plant's EDIS-6 accepts, idles on
/// its own, and closes the loop on its HEGOs near lambda 1, both banks switching.
#[test]
fn ruth_starts_idles_and_closes_the_loop() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    // Route (c) with the valid key, the ledger's route (owner, 2026-11-27): PATS mapped out of the
    // tune, the switch byte and the balance word laid as host patches (tests/ruth_pats.rs has
    // route (d), the PATS module on the bus, as a session may choose it).
    let info = s.execute(Command::Info).unwrap();
    let pats = info.get("pats").expect("pats");
    assert_eq!(pats.get("route").and_then(Value::as_str), Some("switch"), "{pats:?}");
    assert!(matches!(pats.get("patches"), Some(Value::List(p)) if !p.is_empty()), "{pats:?}");
    let text = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n";
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    s.execute(Command::Run(RunLength::Seconds(7.0))).unwrap();
    let st = Status::of(&mut s);
    assert!(!st.stalled() && (600.0..1000.0).contains(&st.num("rpm")), "{:?}", st.0);
    assert_eq!(st.ignition("los").as_bool(), Some(false), "the SAWs are accepted");
    assert_eq!(st.ignition("msd_enabled").as_bool(), Some(true), "the 2048 us code was read while cranking");
    // A warm start flares past 1250 rpm (about 1370 on the plant), where RUTH stops coding
    // multi-spark; its speed word lags a fast flare, so a few multi-spark SAWs reach the stage
    // above its 1250 rpm limit and it rejects them (run 2026-11-29: 2 to 5). Whether the real
    // in-module stage takes those is UNKNOWN; any other reject is a fault.
    assert!(st.ignition("rejects").as_i64().is_some_and(|n| n <= 6), "{:?}", st.ignition("rejects"));
    assert!((0.7..1.0).contains(&st.lambda()), "open loop, warm: {}", st.lambda());
    // Closed loop comes about a minute after the start (r3-closed-loop.md runs 2-3: R60 bit 4
    // clears at 54 s, the sensors first cross at 64 s). Wait, as a datalogger would, for the
    // open-loop flag R60 bit 4 to clear and for both banks' switch counts (0x122E, 0x122F) to
    // advance, then check that each bank keeps switching and the mixture holds near lambda 1.
    let ram = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    let mut waited = 0;
    loop {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        waited += 1;
        let st = Status::of(&mut s);
        assert!(!st.stalled(), "{:?}", st.0);
        if ram(&s, 0x0060) & 0x10 == 0 && ram(&s, 0x122E) >= 4 && ram(&s, 0x122F) >= 4 {
            break;
        }
        assert!(waited < 120, "the loop did not close and switch on both banks in 120 s: R60 {:02X}, switches {} {}", ram(&s, 0x0060), ram(&s, 0x122E), ram(&s, 0x122F));
    }
    let (sw1, sw2) = (ram(&s, 0x122E), ram(&s, 0x122F));
    let mut lambda = Vec::new();
    for _ in 0..10 {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        let st = Status::of(&mut s);
        assert!(!st.stalled() && (600.0..1000.0).contains(&st.num("rpm")), "{:?}", st.0);
        assert_eq!(ram(&s, 0x0060) & 0x10, 0, "the loop stays closed");
        lambda.push(st.lambda());
    }
    assert!(ram(&s, 0x122E).wrapping_sub(sw1) >= 4 && ram(&s, 0x122F).wrapping_sub(sw2) >= 4, "both banks keep switching");
    let mean = lambda.iter().sum::<f64>() / lambda.len() as f64;
    assert!((0.97..1.03).contains(&mean) && lambda.iter().all(|l| (0.95..1.05).contains(l)), "closed loop: lambda {lambda:?}");
}

/// RUTH full build R5 (research r5-engine-vehicle.md section 5): RUTH reads the car's road speed
/// from the device at 0x0C18 (8000 pulses a mile, 1:524A, on the Mondeo file), its speed byte
/// 0x1019 is mph x 2, and on a coast-down in gear with the throttle closed it cuts the fuel (Rc3
/// bit 7, r3-closed-loop.md section 6) until the engine is down to 1050 rpm (1:348A), then fuels
/// again and keeps running. A real overrun: third gear from 45 mph, nothing held.
#[test]
fn ruth_reads_road_speed_and_cuts_fuel_on_the_overrun() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let run = |s: &mut Session, text: &str, max: f64| {
        let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(max) }).unwrap();
        assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
    };
    let ram = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    run(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 70\n", 120.0);
    assert_eq!(ram(&s, 0x1019), 0, "at rest");
    run(&mut s, "gear 1\nthrottle 30 over 1\nwait until mph >= 15 timeout 20\ngear 2\nwait until mph >= 30 timeout 20\ngear 3\nwait until mph >= 45 timeout 20\nthrottle 20\nwait 3\n", 120.0);
    let st = Status::of(&mut s);
    let (mph, byte) = (st.num("mph"), ram(&s, 0x1019) as f64);
    assert!(mph > 40.0 && (byte / 2.0 - mph).abs() < 2.0, "the speed byte {byte} is mph x 2 at {mph:.1} mph");
    // Engine speed over road speed in third gear: the ROM's own point for it is 80 (1:78D6).
    assert!((78..=83).contains(&ram(&s, 0x100F)), "rpm per mph in third: {}", ram(&s, 0x100F));
    assert_eq!(ram(&s, 0x00C3) & 0x80, 0, "fuelling under load");
    // The overrun: the cut comes within 2 s of the throttle closing and holds the fuel off.
    run(&mut s, "throttle 0\nwait 2\n", 30.0);
    let st = Status::of(&mut s);
    assert_ne!(ram(&s, 0x00C3) & 0x80, 0, "the decel fuel cut at {:.0} rpm", st.num("rpm"));
    run(&mut s, "wait until rpm < 1300 timeout 60\n", 90.0);
    assert_ne!(ram(&s, 0x00C3) & 0x80, 0, "still cut at 1300 rpm");
    // Through 1050 rpm the fuel comes back and the engine keeps running in gear.
    run(&mut s, "wait until rpm < 1000 timeout 30\nwait 3\n", 60.0);
    let st = Status::of(&mut s);
    assert_eq!(ram(&s, 0x00C3) & 0x80, 0, "fuel again below 1050 rpm");
    assert!(!st.stalled() && st.num("rpm") > 700.0 && (0.9..1.1).contains(&st.lambda()), "{:?}", st.0);
}

/// RUTH full build R4 (r2-io-monitors.md section 3.1): with `[machine] device_select` the device
/// at 0x0C82 has RUTH's channels: 0-4 the driver bytes R9B-R9F under selects FE FD FB F7 7F, 6 and
/// 7 the EGR and idle-air duties under select DF. At a warm idle each `dev` signal of the ledger
/// reads what RUTH wrote: the idle-air duty is R9A / 255, and every bit signal is its driver
/// byte's bit (the driver bytes are within each channel's mask, 1:7CB8).
#[test]
fn ruth_drives_its_device_outputs() {
    use eec_emu::ledger::{Pin, PinReading};
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n".into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"));
    let l = common::library().ledgers.iter().find(|l| l.strategy == "ATAFF").expect("RUTH's ledger").clone();
    let bus = &s.cpu().unwrap().bus;
    let mut seen = 0;
    for sig in l.signals.iter() {
        match sig.pin {
            Pin::Dev { ch, .. } => {
                let byte = bus.peek8([0x99, 0x9A][usize::from(ch - 6)]);
                assert_eq!(sig.pin.reading(bus), PinReading::Duty(f64::from(byte) / 255.0), "{}", sig.name);
                seen += 1;
            }
            Pin::DevBit { ch, bit, .. } => {
                let byte = bus.peek8(0x9B + u16::from(ch));
                assert_eq!(sig.pin.reading(bus), PinReading::Level(byte >> bit & 1 == 1), "{} (byte {byte:02X})", sig.name);
                seen += 1;
            }
            _ => {}
        }
    }
    assert_eq!(seen, 10, "the isc and egr duties and eight bit outputs");
    assert!(bus.peek8(0x9A) > 0 && l.signal("isc").unwrap().pin.reading(bus) != PinReading::Duty(0.0), "the idle air is driven on channel 7");
}

/// RUTH full build R4 (r2-io-monitors.md sections 2, 3.4, 4.6; r2-spark.md section 2.2): the
/// car's switches at rest (A/C off, wheels straight) and its pump monitor wired. A warm idle in a
/// 20 degC shop then has no A/C-pressure flag (R64 bit 4, which forces both fans) and no steering
/// load (R57 bit 4), both fans off below their 212 degF switch-on (1:383F), and no P0231 (the
/// pump monitor, record 0x0A06). The start crosses RUTH's multi-spark band (set below 550 rpm,
/// cleared at 1250); the stage rejects at most the few multi-spark SAWs RUTH's lagging speed word
/// still codes as the flare passes 1250 rpm.
#[test]
fn ruth_idles_with_its_switches_at_rest() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n".into()), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"));
    let e = s.execute(Command::Engine(Default::default())).unwrap();
    let ign = e.get("ignition").expect("ignition");
    assert!(ign.get("rejects").and_then(Value::as_i64).is_some_and(|n| n <= 6), "multi-spark SAWs up to 1250 rpm are the stage's, a few at the flare's crossing aside: {ign:?}");
    s.execute(Command::Run(RunLength::Seconds(60.0))).unwrap();
    let b = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    assert_eq!((b(&s, 0x64) & 0x10, b(&s, 0x57) & 0x10), (0, 0), "no A/C pressure flag, no steering load");
    assert_eq!((b(&s, 0x9B) & 0x04, b(&s, 0x9E) & 0x08), (0, 0), "both fans off at {} counts of ECT", b(&s, 0xC5));
    assert_eq!(s.cpu().unwrap().bus.peek16(0x0A06) & 0x002F, 0, "no P0231 record");
}

/// RUTH full build R4 (r4-profile.md R4b): RUTH's dashboard reads its own RAM through the
/// ledger's `[readings]`, and at a warm idle with the loop closed each reading agrees with the
/// engine as a datalogger beside a gauge would see it: engine speed, coolant and intake air,
/// supply, the meter's air flow, the commanded spark, sync and closed loop.
#[test]
fn ruth_dashboard_reads_its_own_ram() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait until closed-loop timeout 90\nwait 20\n".into()), max_seconds: Some(150.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    let d = s.execute(Command::Readings).unwrap();
    let st = Status::of(&mut s);
    let n = |k: &str| d.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("{k}: {d:?}"));
    let f = |k: &str| d.get(k).and_then(Value::as_bool).unwrap_or_else(|| panic!("{k}: {d:?}"));
    let near = |what: &str, got: f64, want: f64, tol: f64| assert!((got - want).abs() <= tol, "{what}: {got:.2} against {want:.2}");
    near("rpm", n("rpm"), st.num("rpm"), 25.0);
    near("ECT", (n("ect_f") - 32.0) / 1.8, st.num("ect_c"), 1.5);
    near("ACT", (n("act_f") - 32.0) / 1.8, st.num("act_c"), 1.5);
    near("supply", n("vbat"), st.num("vbat"), 0.2);
    near("MAF kg/h", n("maf") * 0.142574, st.num("airflow_kgh"), 1.0);
    near("spark", n("spark_adv"), st.num("spark_adv"), 1.0);
    assert!(f("synced") && f("fuel_in_sync") && f("closed_loop") && !f("cranking") && !f("underspeed"), "{d:?}");
    assert!((0.9..1.1).contains(&n("lambse1")) && n("pw_ms") > 1.0 && (0.05..0.4).contains(&n("load")), "{d:?}");
    assert!((20.0..32.0).contains(&n("bp_inhg")), "{d:?}");
    assert_eq!(d.get("lugtmr"), Some(&Value::Null), "a role RUTH does not map");
}

/// RUTH full build R4f (research r4-profile.md R4f): the dashboard's `fuel_in_sync` is R72 bit 6,
/// set by RUTH's injector scheduler on its sequential branch once the cylinder count is in sync
/// (0:3A21) and cleared on its simultaneous branch and at each loss of sync. A start from the key
/// on a warm engine, read as a datalogger reads it every 10 ms: clear on every read while the
/// module's crank flag is set (all six injectors fire together then), set once the crank flag has
/// cleared and confirmed on a second read, held through a warm idle, and clear after the engine
/// is stopped.
#[test]
fn ruth_fuels_in_sync_once_it_leaves_crank() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nwait 1\n".into()), max_seconds: Some(10.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    let flag = |d: &Value, k: &str| d.get(k).and_then(Value::as_bool).unwrap_or_else(|| panic!("{k}: {d:?}"));
    let (mut crank_reads, mut in_sync_reads, mut t) = (0, 0, 0.0);
    while in_sync_reads < 2 {
        s.execute(Command::Run(RunLength::Seconds(0.01))).unwrap();
        t += 0.01;
        let d = s.execute(Command::Readings).unwrap();
        if flag(&d, "cranking") {
            assert!(!flag(&d, "fuel_in_sync"), "in sync while cranking at {t:.2} s: {d:?}");
            crank_reads += 1;
            in_sync_reads = 0;
        } else if flag(&d, "fuel_in_sync") {
            in_sync_reads += 1;
        } else {
            in_sync_reads = 0;
        }
        assert!(t < 5.0, "fuel not in sync 5 s after the key: {d:?}");
    }
    assert!(crank_reads >= 10, "the crank was seen ({crank_reads} reads)");
    for _ in 0..10 {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        let d = s.execute(Command::Readings).unwrap();
        let st = Status::of(&mut s);
        assert!(!st.stalled() && (600.0..1000.0).contains(&st.num("rpm")), "{:?}", st.0);
        assert!(flag(&d, "synced") && flag(&d, "fuel_in_sync") && !flag(&d, "cranking"), "warm idle: {d:?}");
    }
    let r = s.execute(Command::Routine { source: RoutineSource::Text("stop\n".into()), max_seconds: Some(10.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    // The scheduler runs on PIP events, so with the engine stopped the bit holds until the module
    // calls the stall (no PIP for 0.8 s, 8:4BE8): it then clears R72 bits 7 and 6 and its speed
    // word (8:4BF2-8:4BF8). Wait for its speed to read 0, then read the flags.
    let mut waited = 0;
    let d = loop {
        s.execute(Command::Run(RunLength::Seconds(0.1))).unwrap();
        waited += 1;
        let d = s.execute(Command::Readings).unwrap();
        if d.get("rpm").and_then(Value::as_f64) == Some(0.0) {
            break d;
        }
        assert!(waited < 30, "the module did not call the stall in 3 s: {d:?}");
    };
    assert!(!flag(&d, "synced") && !flag(&d, "fuel_in_sync"), "after the stall: {d:?}");
}

/// RUTH full build R4 (r4-profile.md R4e; the chain and the states of r3-closed-loop.md
/// sections 7 and 9.3): the phase comes from RUTH's own flags, not the plant's estimate. A key-on
/// in a 20 degC shop and a start show power-up (the power-up timer 0x16CA against 1:4868), the
/// 1 s pump prime, key-on, crank and after-start (RUTH's after-start fuel path while R69 bit 5 or
/// R56 bit 2 is clear), then closed loop when RUTH closes it (r7-phases.md); wide open on the dyno
/// with the coolant still cool is after-start in the wot region, and closing the throttle closes
/// the loop again.
#[test]
fn ruth_phases_follow_its_own_flags() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let run = |s: &mut Session, text: &str| {
        let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(200.0) }).unwrap();
        assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
    };
    let phase = |s: &mut Session| s.execute(Command::Phase { history: false }).unwrap();
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    run(&mut s, "ambient 20\nengine-temp 20\nwarmup 1\nwait 2\nstart\nwait until closed-loop timeout 120\nwait 5\n");
    let p = phase(&mut s);
    assert_eq!((text(&p, "source"), p.get("estimated").and_then(Value::as_bool)), (Some("strategy".into()), Some(false)), "{p:?}");
    let h = s.execute(Command::Phase { history: true }).unwrap();
    let Some(Value::List(tr)) = h.get("transitions") else { panic!("{h:?}") };
    let seen: Vec<String> = tr.iter().filter_map(|t| text(t, "phase")).collect();
    let mut want = ["power-up", "prime", "key-on", "crank", "after-start", "closed-loop"].into_iter().peekable();
    for p in &seen {
        if want.peek() == Some(&p.as_str()) {
            want.next();
        }
    }
    assert!(want.peek().is_none(), "in order: power-up, prime, key-on, crank, after-start, closed-loop; seen {seen:?}");
    // Wide open with the coolant near 22 degC: R56 bit 2 (160 degF held) is clear, so RUTH's fuel
    // is on its after-start path (9:7972-9:7978) and the reader says so, in the wot region.
    run(&mut s, "hold 3000\nthrottle 100\nwait 2\n");
    let p = phase(&mut s);
    assert_eq!((text(&p, "phase"), text(&p, "region")), (Some("after-start".into()), Some("wot".into())), "{p:?}");
    run(&mut s, "throttle 0\nhold off\nwait 5\n");
    let p = phase(&mut s);
    assert_eq!((text(&p, "phase"), text(&p, "region")), (Some("closed-loop".into()), Some("idle".into())), "{p:?}");
}

/// A reset rebuilds the machine as a load builds it: RAM as at a first power-up (`[machine]
/// power_on_ram`, so RUTH fills its own adaptive tables 0x0B00-0x0BAB, r3-fuel-scaling.md section
/// 5) and the ledger's frequency capture (road speed at 0x0C18). Without them a reset left the
/// cells at 0 under a sum of 0, a -50 % trim, and the engine stalled lean (r5-engine-vehicle.md,
/// after the merge).
#[test]
fn a_reset_rebuilds_ruths_machine_as_at_load() {
    let Some(mut s) = ruth() else { return };
    let x = |s: &Session| (s.cpu().unwrap().bus.peek8(0x0B00), s.cpu().unwrap().bus.peek8(0x0BAB), s.cpu().unwrap().bus.x65.as_deref().unwrap().captures.len());
    assert_eq!(x(&s), (0xFF, 0xFF, 1), "as loaded");
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    assert_eq!(s.cpu().unwrap().bus.peek8(0x0B00), 0x80, "RUTH filled its tables");
    s.execute(Command::Reset).unwrap();
    assert_eq!(x(&s), (0xFF, 0xFF, 1), "as a reset rebuilt it");
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    assert_eq!((s.cpu().unwrap().bus.peek8(0x0B00), s.cpu().unwrap().bus.peek16(0x0890)), (0x80, 0x0100), "filled again: no trim");
}

/// RUTH full build R1 (ruth-full-build.md): RUTH driven through its range on the engine plant (a
/// -7 °C start and warm-up at 10x, hot idle, a dyno sweep 1500-6500 rpm to wide-open throttle
/// with overrun, the rev limit free in neutral, a drive through four gears and a brake to rest),
/// and every lookup the session's cursor records checked against its ledger entry: a table's
/// bank, its column count and the rows reached; a function's bank, width and signs. Every
/// structure the runs reach is declared, and declared as the run reads it. As run 2026-11-27: 67
/// of 115 tables and 219 of 466 functions reached. Of the rest, R2 found 167 in the automatic
/// transmission block, which 1:36F3 = 00 switches off on this calibration (r2-transmission.md);
/// the others are gated by calibration (the OBD monitor mask 1:6816 = 0x12, knock 1:3F04 = 00,
/// cam timing 1:4D32 = 00, purge and EGR choices) or wait on inputs the plant does not drive yet
/// (vehicle speed, EGR feedback, A/C and power-steering switches, the runner and purge monitors;
/// r2-*.md, R4). The floors keep the reached set from shrinking unseen.
#[test]
fn ruth_lookups_over_its_range_match_their_declarations() {
    use eec_emu::tables::Width;
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    // The definition as the session matched it at load.
    let def = eec_emu::tables::definition_for(common::library(), &s.cpu().unwrap().bus).expect("RUTH's definition at load");
    let segments = [
        ("ambient -7\nengine-temp -7\nwarmup 10\nstart\nwait 120\nwarmup 1\n", 200.0),
        ("wait 20\n", 40.0),
        ("hold 1500\nthrottle 10\nwait 5\nhold 2500\nthrottle 30\nwait 5\nhold 3500\nthrottle 60\nwait 5\nhold 4500\nthrottle 100\nwait 5\nhold 5500\nwait 5\nhold 6500\nwait 3\nthrottle 0\nwait 3\nhold 2000\nwait 3\nhold off\nwait 10\n", 120.0),
        ("throttle 100\nwait 6\nthrottle 0\nwait 10\n", 40.0),
        ("gear 1\nthrottle 30 over 1\nwait 4\ngear 2\nwait 4\ngear 3\nwait 4\ngear 4\nthrottle 60\nwait 6\nthrottle 0\nwait 6\ngear N\nbrake 60\nwait until mph < 1 timeout 30\nbrake 0\nwait 10\n", 120.0),
    ];
    for (text, max) in segments {
        let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(max) }).unwrap();
        assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
    }
    let cur = s.cursor().unwrap();
    let (seen_t, seen_f): (BTreeMap<u16, _>, BTreeMap<u16, _>) = (cur.tables().into_iter().collect(), cur.functions().into_iter().collect());
    let mut wrong = Vec::new();
    for (a, h) in &seen_t {
        match def.table_at(*a) {
            Some(t) if h.bank == t.bank && h.ncols as usize == t.ncols() && (h.max_row as usize) < t.nrows() => {}
            Some(t) => wrong.push(format!("table {a:04X} {}: bank {:?}/{:?}, columns {}/{}, row {} of {}", t.name, h.bank, t.bank, h.ncols, t.ncols(), h.max_row, t.nrows())),
            None => wrong.push(format!("table {a:04X} looked up, not declared")),
        }
    }
    for (a, h) in &seen_f {
        match def.function_at(*a) {
            Some(f) if h.bank == f.bank && h.word == matches!(f.width, Width::Word) && h.x_signed == f.x_signed && h.y_signed.is_none_or(|y| y == f.y_signed) => {}
            Some(f) => wrong.push(format!("function {a:04X} {}: bank {:?}/{:?}, word {}/{:?}, x signed {}/{}, y signed {:?}/{}", f.name, h.bank, f.bank, h.word, f.width, h.x_signed, f.x_signed, h.y_signed, f.y_signed)),
            None => wrong.push(format!("function {a:04X} looked up, not declared")),
        }
    }
    eprintln!("{} of {} tables and {} of {} functions reached", seen_t.len(), def.tables.len(), seen_f.len(), def.functions.len());
    assert!(wrong.is_empty(), "lookups that differ from their declarations:\n{}", wrong.join("\n"));
    assert!(seen_t.len() >= 67 && seen_f.len() >= 219, "reached {} tables and {} functions (67 and 219 as run)", seen_t.len(), seen_f.len());
}

/// RUTH full build R7 (research r2-spark.md sections 1.2-1.5): free-revving at wide open in
/// neutral (a warm engine, the throttle flat), RUTH governs itself, not the plant's 7600 ceiling.
/// Its torque limit on engine speed (fn 1:6E34 of R77, 9:24FB) takes over the controller (source
/// 0x079A = 4), cuts to three injectors (0x0782) and rotates the cut cylinders (mask 0x0780, 9:3075);
/// with no load three cylinders still lift the engine, so the period cut of R82 bit 6 (0:3ACB-3AF1,
/// 7000 rpm from 1:6450) takes the rest on each overshoot. Read as a datalogger would, every 50 ms
/// for 3 s once the speed has peaked.
#[test]
fn ruth_governs_its_speed_with_its_torque_limit_and_fuel_cut() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let text = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\nthrottle 100 over 0.2\nwait until rpm >= 6800 timeout 10\nwait 1\n";
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    let ram = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    let (mut lo, mut hi) = (f64::MAX, 0.0f64);
    let (mut masks, mut cut, mut uncut) = (std::collections::BTreeSet::new(), 0, 0);
    for _ in 0..60 {
        s.execute(Command::Run(RunLength::Seconds(0.05))).unwrap();
        let st = Status::of(&mut s);
        assert!(!st.stalled(), "{:?}", st.0);
        let rpm = st.num("rpm");
        (lo, hi) = (lo.min(rpm), hi.max(rpm));
        assert_eq!(ram(&s, 0x079A), 4, "the speed limit holds the controller at {rpm:.0} rpm");
        assert_eq!(ram(&s, 0x0782), 3, "three injectors left on at {rpm:.0} rpm");
        let mask = ram(&s, 0x0780);
        assert_eq!(mask.count_ones(), 3, "three cylinders cut: mask {mask:02X}");
        masks.insert(mask);
        if ram(&s, 0x0082) & 0x40 != 0 { cut += 1 } else { uncut += 1 }
    }
    assert!(lo > 6850.0 && hi < 7200.0, "governed between {lo:.0} and {hi:.0} rpm");
    assert!(masks.len() >= 3, "the cut moves round the cylinders: {masks:02X?}");
    assert!(cut > 0 && uncut > 0, "the period cut comes and goes: {cut} reads cut, {uncut} not");
}

/// RUTH full build R7 (research/05-hardware-io/ataff-definition/r7-decel-stall.md): coasting in
/// third with the decel fuel cut on, the clutch goes down (neutral) at 15.5 mph, about 1200 rpm.
/// The cut ends a background loop late (R77 at or below 1:348A, 1050 rpm), the first pulses start
/// a cycle before their intakes (the Duratec file's cam phase, `cid_rise` 380) and the port film
/// is the module's own (above 30 degC): the speed dips and the engine comes back to its idle. It
/// stalled before both (the first fuel a cycle late at about 400 rpm, λ 1.7).
#[test]
fn ruth_recovers_when_the_clutch_goes_down_after_the_decel_cut() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let text = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 5\ngear 1\nthrottle 25 over 1\nwait until mph >= 12 timeout 15\ngear 2\nthrottle 30\nwait until mph >= 25 timeout 15\ngear 3\nthrottle 15\nwait 8\nthrottle 0\nwait until mph < 15.5 timeout 40\n";
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    let ram = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    assert_ne!(ram(&s, 0x00C3) & 0x80, 0, "the decel cut is on when the clutch goes down");
    let run = s.execute(Command::Routine { source: RoutineSource::Text("gear N\n".into()), max_seconds: Some(5.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    let mut low = f64::MAX;
    for _ in 0..40 {
        s.execute(Command::Run(RunLength::Seconds(0.05))).unwrap();
        let st = Status::of(&mut s);
        assert!(!st.stalled(), "stalled after the cut: {:?}", st.0);
        low = low.min(st.num("rpm"));
    }
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    let st = Status::of(&mut s);
    assert_eq!(ram(&s, 0x00C3) & 0x80, 0, "fuelling again");
    assert!(!st.stalled() && (650.0..1000.0).contains(&st.num("rpm")), "back at idle, the dip to {low:.0} rpm: {:?}", st.0);
}

/// A built-in routine on RUTH: it finishes, with `passed` checks passing and exactly the lines
/// `failed` failing.
fn routine_on_ruth(name: &str, passed: i64, failed: &[i64]) {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin(name.into()), max_seconds: Some(1500.0) }).unwrap();
    let log = r.get("log").and_then(Value::as_list).expect("log");
    let line = |l: &Value| l.get("line").and_then(Value::as_i64).unwrap_or(0);
    for l in log {
        eprintln!("{name} L{:<3} {:?} {:?}", line(l), l.get("kind").and_then(Value::as_str), l.get("text").and_then(Value::as_str));
    }
    let fails: Vec<i64> = log.iter().filter(|l| l.get("kind").and_then(Value::as_str) == Some("fail") && line(l) > 0).map(line).collect();
    assert_eq!((r.get("status").and_then(Value::as_str), r.get("passed").and_then(Value::as_i64), fails.as_slice()), (Some("finished"), Some(passed), failed), "{name}");
}

/// 0-60 mph in the Mondeo: the stopwatch stops at 60 mph and logs its time.
#[test]
fn routines_ruth_zero_to_sixty() {
    routine_on_ruth("zero-to-sixty", 2, &[]);
}

/// Every check passes: the drive away, the stops, the coasts (the decel cut, r7-decel-stall.md).
#[test]
fn routines_ruth_city_drive() {
    routine_on_ruth("city-drive", 9, &[]);
}

/// Every check passes, the coast to a stop included.
#[test]
fn routines_ruth_highway() {
    routine_on_ruth("highway", 4, &[]);
}

/// Every check passes: 5500 rpm in second, VE 0.73 against `ve > 0.4`, the module's spark and
/// full-load mixture, and no stall on the stop after.
#[test]
fn routines_ruth_wot_pull() {
    routine_on_ruth("wot-pull", 4, &[]);
}

/// Every check passes. The coolant takes about 205 s at 10x to reach 80 °C, inside the routine's
/// 300 s guard (r7-cold-start.md: the plant's lumped coolant, R11).
#[test]
fn routines_ruth_cold_start() {
    routine_on_ruth("cold-start", 5, &[]);
}

/// Every check passes.
#[test]
fn routines_ruth_dyno_sweep() {
    routine_on_ruth("dyno-sweep", 4, &[]);
}

/// Every check passes: the warm idle and the restart after a heat soak (the keep-alive range of
/// r5-engine-vehicle.md keeps the idle trims).
#[test]
fn routines_ruth_hot_restart() {
    routine_on_ruth("hot-restart", 3, &[]);
}

/// Every check passes.
#[test]
fn routines_ruth_stall() {
    routine_on_ruth("stall", 3, &[]);
}

/// Every check passes.
#[test]
fn routines_ruth_flood_clear() {
    routine_on_ruth("flood-clear", 2, &[]);
}

/// Every check passes: the SAW wire pulled at idle, the stage on its own timing, back.
#[test]
fn routines_ruth_edis_los() {
    routine_on_ruth("edis-los", 10, &[]);
}

/// Every check passes: power-up (the timer 0x16CA against 1:4868), prime, key-on, crank and
/// after-start (RUTH's after-start fuel path, 9:7972-9:7978) (research/05-hardware-io/
/// ataff-definition/r7-phases.md; L10 and L15-L16 failed before both were traced).
#[test]
fn routines_ruth_key_start() {
    routine_on_ruth("key-start", 5, &[]);
}

/// Every check passes: crank, after-start, closed loop. RUTH's warm-up wait lies inside its
/// after-start path (R69 bit 5 is in both), so it shows no warm-up phase; the routine's
/// strategy-neutral form expects none (r7-phases.md section 4, the owner's choice).
#[test]
fn routines_ruth_cold_start_key() {
    routine_on_ruth("cold-start-key", 3, &[]);
}

/// RUTH's engine-running self-test from the scan tool (mode 0x31, `scan self-test koer`) wants the
/// steering-pressure and brake switches operated while it runs: with neither it reports P1650 and
/// P1703 (research/05-hardware-io/ataff-definition/r3-obd-runs.md run 8); a routine that starts the
/// test with `scan start`, turns the wheel and presses the pedal, then waits, gets no code (the B5
/// note, section 1.1).
#[test]
fn ruths_engine_running_self_test_wants_the_wheel_and_the_brake() {
    let run = |text: &str| {
        let mut s = ruth()?;
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        Some(s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(600.0) }).unwrap())
    };
    let warm = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nscan connect scp\n";
    let Some(idle) = run(&format!("{warm}scan self-test koer\nexpect scan codes P1650 P1703\nscan disconnect\n")) else { return };
    assert_eq!((idle.get("passed").and_then(Value::as_i64), idle.get("failed").and_then(Value::as_i64)), (Some(1), Some(0)), "{idle:?}");
    let operated = run(&format!("{warm}scan start self-test koer\nwait 3\nsteer on\nwait 2\nsteer off\nbrake 50\nwait 2\nbrake 0\nscan wait\nexpect scan codes none\nscan disconnect\nexpect not stalled\n")).unwrap();
    assert_eq!((operated.get("passed").and_then(Value::as_i64), operated.get("failed").and_then(Value::as_i64)), (Some(2), Some(0)), "{operated:?}");
    // The started job's result is logged on its own line (7), after the steps that ran meanwhile.
    let log = operated.get("log").and_then(Value::as_list).unwrap();
    let at = |want: &str| log.iter().position(|l| l.get("text").and_then(Value::as_str).is_some_and(|t| t.starts_with(want))).unwrap_or_else(|| panic!("{want}: {log:?}"));
    assert!(at("brake 0") < at("self-test codes: none"));
    assert_eq!(log[at("self-test codes: none")].get("line").and_then(Value::as_i64), Some(7));
}

/// L8 `wait until codes-sent` times out and L9 `expect codes pass` fails: RUTH has no STO or STI
/// pin; its self-test runs on the diagnostic bus (mode 0x31, tests/ruth_obd.rs), which the
/// routine language's `sti` and `codes` do not reach; a routine runs it with `scan self-test koeo`
/// (RUTH R10, scan-tool SC7). L8 was a fixed `wait 57` until RUTH R13; L7 is `answer prompts`
/// (2026-12-01), which asks nothing of RUTH.
#[test]
fn routines_ruth_koeo() {
    routine_on_ruth("koeo", 0, &[8, 9]);
}

/// L9 (`wait until phase self-test-koer`; `wait until rpm >= 1350` until RUTH R13) and L22
/// (`expect codes pass`; L17 before the routine pressed the brake) fail for the same reason as koeo: no STI to ground, so no test (RUTH R10).
#[test]
fn routines_ruth_koer() {
    routine_on_ruth("koer", 1, &[9, 22]);
}

/// The scan tool on RUTH's bus (scan-tool SC7): it connects, reads the stored codes (logged with
/// their descriptions) and disconnects; the routine holds no check.
#[test]
fn routines_ruth_scan_codes() {
    routine_on_ruth("scan-codes", 0, &[]);
}

/// RUTH's connector (research/05-hardware-io/ataff-definition/connector-c421.md): the 104-pin
/// face takes RUTH's signals on the pins of Ford's C421 chart for the Mondeo's US twin, the
/// injectors on the European set 70, 96, 20, 95, 93, 94 (not the US 75, 101, ...), the SCP bus on
/// the pins the Mondeo manual names, and the harness pins with no traced signal; every pin of
/// the face is a signal, a harness pin or a fixed supply, except those with no circuit in the
/// chart. The ignition stage's own lines (PIP, SAW, IDM) are on no pin.
#[test]
fn ruth_connector_follows_the_c421_chart() {
    if !common::corpus().is_dir() {
        return;
    }
    let l = common::library().ledgers.iter().find(|l| l.strategy == "ATAFF").expect("RUTH's ledger").clone();
    let pin_of = |n: &str| l.signals.iter().find(|s| s.name == n).unwrap_or_else(|| panic!("{n}")).connector.as_ref().map(|c| c.pin);
    let injectors: Vec<Option<u16>> = (1..=6).map(|i| pin_of(&format!("inj{i}"))).collect();
    assert_eq!(injectors, [70, 96, 20, 95, 93, 94].map(Some));
    assert_eq!((pin_of("cid"), pin_of("maf"), pin_of("fp"), pin_of("isc")), (Some(85), Some(88), Some(54), Some(83)));
    assert!(["pip", "saw", "idm", "vpwr"].iter().all(|n| pin_of(n).is_none()), "the stage's lines and the supply sense are on no pin");
    let scp: Vec<_> = l.harness.iter().filter(|h| [15, 16].contains(&h.pin)).map(|h| h.meta.label).collect();
    assert_eq!(scp, [eec_emu::defs::Label::Fact; 2], "SCP is named by the Mondeo manual");
    let face = eec_emu::connector::faces_near(&[std::path::Path::new(env!("CARGO_MANIFEST_DIR"))]).faces.into_iter().find(|f| f.id == "eec-v-104").expect("the 104-pin face");
    let used = |p: u16| l.signals.iter().any(|s| s.connector.as_ref().is_some_and(|c| c.pin == p)) || l.harness.iter().any(|h| h.pin == p) || face.fixed_at(p).is_some();
    let empty: Vec<u16> = (1..=104).filter(|&p| !used(p)).collect();
    let chart_empty = [3, 4, 5, 6, 7, 9, 10, 11, 14, 17, 18, 23, 28, 30, 32, 33, 34, 43, 46, 49, 50, 53, 59, 63, 66, 68, 72, 82, 98, 104];
    assert_eq!(empty, chart_empty, "the pins with no circuit in the C421 connector view");
}
