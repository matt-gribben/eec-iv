//! EXIT (ABAR0, Scorpio Cosworth 2.9 24V BOB, EEC-V, automatic): the ledger's profile proved on
//! the image, as RUTH's tests prove RUTH's. The trace is
//! `research/05-hardware-io/abar0-definition/README.md` (sections named below).
//!
//! Nothing here writes the module's RAM, calibration or code: the checks read RAM and the plant as
//! a datalogger would, and wait for the state they mean to test.
//!
//! RAM read (the ledger's entries of the same trace): R68 (0x0068) bit 1 the PATS immobilised flag
//! and bit 4 the cylinder sync, 0x085A the PATS state, 0x085B the verdict, 0x085C the PATS
//! module's answer, R5e (0x005E) the background task index.

mod common;

use eec_emu::power::{KeyPosition, Transponder};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

const IMAGE: &str = "ABAR0/roms/EXIT.bin";
const KEY: &str = "v4-7e0aa9cc7544d2ae";
const STATE: u16 = 0x085A;
const VERDICT: u16 = 0x085B;
const ANSWER: u16 = 0x085C;

fn exit() -> Option<Session> {
    let rom = common::required(IMAGE)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn run(s: &mut Session, seconds: f64) {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
}

fn routine(s: &mut Session, text: &str) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn immobilised(s: &Session) -> bool {
    byte(s, 0x68) & 0x02 != 0
}

/// Injector pulses ended so far (HSO channels 0-5).
fn pulses(s: &Session) -> u64 {
    (0..6).map(|ch| s.cpu().unwrap().bus.periph.hso_records[ch].clears).sum()
}

/// Runs in 10 ms steps until `done` holds on two reads in a row; the seconds it took, or `None`
/// after `max` seconds.
fn wait_for(s: &mut Session, max: f64, done: impl Fn(&Session) -> bool) -> Option<f64> {
    let mut seen = false;
    for n in 0..(max * 100.0) as u32 {
        if done(s) {
            if seen {
                return Some(f64::from(n.saturating_sub(1)) / 100.0);
            }
            seen = true;
        } else {
            seen = false;
        }
        run(s, 0.01);
    }
    None
}

/// The engine plant's status, read as numbers.
struct Status(Value);

impl Status {
    fn of(s: &mut Session) -> Status {
        Status(s.execute(Command::Engine(Default::default())).unwrap())
    }
    fn num(&self, k: &str) -> f64 {
        self.0.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("{k}: {:?}", self.0))
    }
    fn stalled(&self) -> bool {
        self.0.get("stalled").and_then(Value::as_bool).unwrap()
    }
    fn ignition(&self, k: &str) -> &Value {
        self.0.get("ignition").and_then(|i| i.get(k)).unwrap_or_else(|| panic!("ignition.{k}"))
    }
}

/// The ledger matches the image, and its machine and engine profile are the traced ones: 18 MHz
/// (README section 2), the SCP controller on INT (section 8), PATS route (d), and the sensors on
/// the 8065's own A/D channels with VCAL on 1 and the MAF on 6 (sections 4 and 5).
#[test]
fn exit_opens_with_its_profile() {
    let Some(mut s) = exit() else { return };
    let info = s.execute(Command::Info).unwrap();
    assert_eq!(info.get("ledger").and_then(Value::as_str), Some(KEY), "{info:?}");
    let held = common::library().by_key(KEY.parse().unwrap()).expect("EXIT's ledger");
    assert_eq!(held.machine.states_per_second, Some(6_000_000));
    assert!(held.machine.scp.is_some(), "the bus controller");
    let e = held.profile.engine.as_ref().expect("EXIT's engine profile");
    assert_eq!(e.ad.maf, eec_emu::ledger::AnalogIn::Ad(6));
    assert_eq!(e.ad.vcal, Some(1));
    assert!(e.ignition.saw_restart);
    let pats = info.get("pats").expect("pats");
    assert_eq!(pats.get("route").and_then(Value::as_str), Some("module"), "{pats:?}");
    assert!(matches!(pats.get("patches"), Some(Value::List(p)) if p.is_empty()), "route (d) lays no patch: {pats:?}");
}

/// The image boots on its own and runs its main loop: three seconds from reset with no input
/// pass the 8065 health verdict (no illegal opcode, no watchdog reset, the watchdog serviced,
/// interrupts taken, no limp-home), the software tick (priority 30) runs, and the background
/// task index R5e walks the task table 1:608E (8:233C-8:235F, README section 1).
#[test]
fn exit_boots_and_runs_its_main_loop() {
    let Some(mut s) = exit() else { return };
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..300 {
        run(&mut s, 0.01);
        seen.insert(byte(&s, 0x5E));
    }
    let cpu = s.cpu().unwrap();
    assert!(eec_emu::health::verdict(cpu).is_empty(), "{:?}", eec_emu::health::verdict(cpu));
    let x = cpu.bus.x65.as_deref().unwrap();
    assert!(x.stats.interrupts[30] > 2000, "the tick ran {} times in 3 s", x.stats.interrupts[30]);
    assert!(seen.len() >= 20 && seen.iter().all(|&i| i % 2 == 0 && i < 0x6E), "task indices {seen:?}");
}

/// The valid key (route (d), the PATS module on the SCP bus): EXIT probes the bus controller,
/// sends its query 43 97, takes the module's in-frame 7F and authorises (state 2, verdict 0x81,
/// R68 bit 1 clear), then reports the verdict to function 0x93 (61 93 81 7F). README section 8.
#[test]
fn a_valid_key_is_authorised_by_exits_own_code() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    wait_for(&mut s, 2.0, |s| byte(s, STATE) == 2 && !immobilised(s)).expect("authorised");
    assert_eq!((byte(&s, VERDICT), byte(&s, ANSWER)), (0x81, 0x7F));
    assert_eq!(byte(&s, 0xE0) & 0x20, 0x20, "the bus controller probe passed (Re0 bit 5)");
    let scp = s.cpu().unwrap().bus.x65.as_deref().unwrap().scp.as_deref().expect("the bus controller");
    assert_eq!((scp.refused, scp.resets), (0, 1), "one reset, at the probe");
    assert!(scp.log.iter().any(|f| f.bytes == [0x43, 0x97] && f.reply == [0x7F]), "the query: {:?}", scp.log);
    assert!(scp.log.iter().any(|f| f.bytes == [0x61, 0x93, 0x81, 0x7F]), "the verdict frame: {:?}", scp.log);
}

/// A key the PATS module refuses (it answers 00): EXIT's own code immobilises (R68 bit 1) as soon
/// as the engine turns, and no injector fires; the engine cranks and does not start.
#[test]
fn a_refused_key_keeps_exit_immobilised() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::SetTransponder { transponder: Transponder::Wrong }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    run(&mut s, 1.0);
    let before = pulses(&s);
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\n");
    s.execute(Command::Key { position: KeyPosition::Start, hold_s: Some(3.0), hold: false, release: false, until: false, max_s: None }).unwrap();
    run(&mut s, 2.0);
    assert!(immobilised(&s), "R68 {:02X}, state {}, answer {:02X}", byte(&s, 0x68), byte(&s, STATE), byte(&s, ANSWER));
    assert_eq!(byte(&s, ANSWER), 0x00);
    assert_eq!(pulses(&s), before, "no injector pulse");
    let st = Status::of(&mut s);
    assert!(st.num("rpm") < 400.0, "{:?}", st.0);
}

/// Warm idle in Park, read as a datalogger would once EXIT reports closed loop (its J1979 fuel
/// system status, Rcd bit 1, README section 11) and its own lambda command has come back to
/// stoichiometric (after the closed-loop flag it still commands a decaying enrichment, down to
/// about 0.8, for some 10 s): the dashboard's readings agree with the plant (rpm, coolant and
/// intake air, supply, airflow, the spark the stage fired), the mixture on both banks follows the
/// command near lambda 1, the barometric byte is its 29.875 inHg reference and the desired idle is
/// 736 rpm.
#[test]
fn exit_idles_warm_in_closed_loop_and_its_readings_follow_the_plant() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n");
    let mut waited = 0;
    loop {
        run(&mut s, 1.0);
        waited += 1;
        let r = s.execute(Command::Readings).unwrap();
        if r.get("closed_loop").and_then(Value::as_bool) == Some(true) && byte(&s, 0xCD) & 0x02 != 0 {
            break;
        }
        assert!(waited < 120, "no closed loop in 120 s: Rcd {:02X}", byte(&s, 0xCD));
    }
    // The module's own command settles: four readings a second apart within 0.02 of each other.
    let mut last: Vec<f64> = Vec::new();
    loop {
        run(&mut s, 1.0);
        waited += 1;
        let r = s.execute(Command::Readings).unwrap();
        last.push(r.get("lambse1").and_then(Value::as_f64).unwrap_or(0.0));
        let tail = &last[last.len().saturating_sub(4)..];
        if tail.len() == 4 && tail.iter().fold(f64::MIN, |a, &b| a.max(b)) - tail.iter().fold(f64::MAX, |a, &b| a.min(b)) < 0.02 {
            break;
        }
        assert!(waited < 180, "the lambda command did not settle: {last:?}");
    }
    run(&mut s, 5.0);
    let r = s.execute(Command::Readings).unwrap();
    let st = Status::of(&mut s);
    let num = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("readings.{k}: {r:?}"));
    let flag = |k: &str| r.get(k).and_then(Value::as_bool).unwrap_or_else(|| panic!("readings.{k}: {r:?}"));
    let f = |c: f64| c * 9.0 / 5.0 + 32.0;
    assert!((num("rpm") - st.num("rpm")).abs() < 0.03 * st.num("rpm"), "rpm {} against {}", num("rpm"), st.num("rpm"));
    assert!((num("ect_f") - f(st.num("ect_c"))).abs() < 3.0, "ECT {} F against {} C", num("ect_f"), st.num("ect_c"));
    assert!((num("act_f") - f(st.num("act_c"))).abs() < 3.0, "ACT {} F against {} C", num("act_f"), st.num("act_c"));
    assert!((num("vbat") - st.num("vbat")).abs() < 0.3, "supply {} against {}", num("vbat"), st.num("vbat"));
    assert!((num("maf") * 0.14257 - st.num("airflow_kgh")).abs() < 0.1 * st.num("airflow_kgh"), "MAF {} counts against {} kg/h", num("maf"), st.num("airflow_kgh"));
    assert!((num("spark_adv") - st.num("spark_adv")).abs() < 1.0, "spark {} against {} fired", num("spark_adv"), st.num("spark_adv"));
    assert_eq!(num("bp_inhg"), 29.875);
    // EXIT's closed loop holds the exhaust at 1 with its command near 1 (0.98 at 120 s, B3b):
    // the BOB file's injectors are EXIT's own two slopes and the plant passes the 0.140 lb/min
    // EXIT adds for air its meter does not see (research trace/r1-air-charge.md sections 2-3,
    // which predicted about 1.0; before B3b the one-slope injector and the missing air cancelled
    // to a command of 1.06-1.10). The adaptive word 0x082E stays near its 256 (1.0).
    assert!((0.95..1.05).contains(&num("lambse1")), "{r:?}");
    assert!((240..=272).contains(&word(&s, 0x082E)), "adaptive word {}", word(&s, 0x082E));
    assert!((0.05..0.5).contains(&num("load")), "{r:?}");
    assert!(!flag("cranking") && !flag("underspeed") && flag("synced"), "{r:?}");
    let lambda = st.0.get("lambda").and_then(Value::as_list).unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>();
    assert!(lambda.iter().all(|l| (0.95..1.05).contains(l)), "lambda {lambda:?}");
    assert!((0x2C..=0x2F).contains(&byte(&s, 0x0280)), "desired idle {} rpm", u32::from(byte(&s, 0x0280)) * 16);
}

/// Wire faults on the thermistors (the `faults` profile): with the engine idling warm, an open
/// coolant sensor wire makes EXIT's own range test record P0118 pending (record 0x0908 = 0x28C1,
/// r-obd.md section 1) and a short to ground on the air temperature wire P0112 (0x0902), each
/// the code the ledger's `expect` names. The other records stay as the KAM set them (0x2800).
#[test]
fn wire_faults_on_the_thermistors_record_their_codes() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n");
    run(&mut s, 5.0);
    let record = |s: &Session, a: u16| u16::from(byte(s, a)) | u16::from(byte(s, a + 1)) << 8;
    assert_eq!((record(&s, 0x0902), record(&s, 0x0908)), (0x2800, 0x2800));
    for (spec, rec) in [("ect open", 0x0908), ("act short-ground", 0x0902)] {
        let r = s.execute(Command::FaultAdd { spec: eec_emu::faults::parse_spec(spec).unwrap() }).unwrap();
        assert_eq!(r.get("state").and_then(Value::as_str), Some("active"), "{spec}: {r:?}");
        wait_for(&mut s, 15.0, |s| record(s, rec) == 0x28C1).unwrap_or_else(|| panic!("{spec}: record {rec:04X} = {:04X}", record(&s, rec)));
    }
    assert_eq!((record(&s, 0x0904), record(&s, 0x0906)), (0x2800, 0x2800), "P0113 and P0117 not set");
}

/// A warm start on the BOB engine file: EXIT cranks, sends the SAW its EDIS stage accepts, fuels
/// sequentially, runs on its own and keeps running. Its desired idle is 720-736 rpm (0x0280 =
/// 0x2D-0x2E, the BOB's 730 in neutral); on the plant's BOB file, in Park, it holds about 860 rpm
/// with its valve at its floor (`exit_trims_its_idle_air_inside_its_range`, a blocker). The file's
/// idle valve, closed-plate leak, unmetered air and injectors are EXIT's own figures and its
/// friction is fitted to a published idle log (build B3b, 2026-12-01).
#[test]
fn exit_starts_and_runs_on_the_bob_engine() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n");
    for _ in 0..20 {
        run(&mut s, 1.0);
        let st = Status::of(&mut s);
        assert!(!st.stalled(), "{:?}", st.0);
    }
    let st = Status::of(&mut s);
    let rpm = st.num("rpm");
    assert!((600.0..1900.0).contains(&rpm), "{rpm} rpm");
    assert_eq!(st.ignition("los").as_bool(), Some(false), "the SAWs are accepted");
    assert_eq!(st.ignition("synced").as_bool(), Some(true));
    assert!((0x2C..=0x2F).contains(&byte(&s, 0x0280)), "desired idle {} rpm", u32::from(byte(&s, 0x0280)) * 16);
    assert!(!immobilised(&s));
}

fn word(s: &Session, a: u16) -> u16 {
    s.cpu().unwrap().bus.peek16(a)
}

/// EXIT's throttle air model, table 1:2374 (rows 0, 50, 100, then every 100 counts to 800 above
/// the closed reading; columns 1000-5000 rpm by 500, then 6000; cells a charge x 128 at 29.92
/// inHg and 100 degF; research/05-hardware-io/abar0-definition/trace/p01.md section 7).
const EXIT_THROTTLE_AIR: [[u8; 10]; 10] = [
    [18, 10, 8, 6, 5, 5, 4, 4, 4, 4],
    [26, 18, 13, 10, 9, 8, 6, 5, 5, 5],
    [37, 25, 15, 12, 12, 12, 10, 9, 9, 9],
    [73, 58, 49, 40, 35, 31, 28, 20, 19, 18],
    [86, 81, 76, 70, 65, 58, 53, 47, 41, 33],
    [90, 90, 87, 87, 87, 81, 74, 69, 65, 49],
    [91, 92, 92, 98, 106, 104, 106, 107, 98, 84],
    [92, 92, 95, 99, 113, 105, 116, 122, 112, 102],
    [92, 93, 94, 99, 110, 105, 116, 122, 113, 103],
    [95, 95, 95, 100, 110, 105, 116, 122, 114, 108],
];

/// The BOB file's throttle-area curve is EXIT's table 1:2374 inverted through the file's own
/// pumping (the curve's `src`): on the file's intake at the table's conditions (29.92 inHg,
/// 100 degF, valve shut), at every throttle row from 50 to 400 counts the cells where the
/// manifold is choked give EXIT's charge on average within 3 %. The table is checked against the
/// image first.
#[test]
fn the_bob_files_throttle_passes_exits_own_throttle_air() {
    use eec_emu::defs::{Doc, IntakeDef};
    use eec_emu::induction::{gas, Conditions};
    if let Some(rom) = common::required(IMAGE) {
        // Bank 1 is the image's first 56 KB, from 0x2000.
        let at = 0x2374 - 0x2000;
        assert_eq!(&rom[at..at + 100], EXIT_THROTTLE_AIR.concat().as_slice(), "table 1:2374");
    }
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-cosworth-bob-2.9-24v.toml");
    let doc = Doc::parse(&std::fs::read_to_string(&path).unwrap(), "bob").unwrap();
    let parts = eec_emu::engine::ChargedParts::intake(&IntakeDef::from_doc(&doc).unwrap().unwrap(), 2.935);
    let tp = |k: &str| doc.field(&format!("plant.{k}")).and_then(|f| f.v.as_ref()).and_then(|v| v.as_f64()).unwrap();
    let span = tp("tp_wot") - tp("tp_closed");
    let p_amb = f64::from(0x77AE_u16) / 1024.0 * 3386.389;
    let t = 310.93;
    let full = 101_325.0 / (gas::R * 288.15) * parts.vd;
    for (row, counts) in [(1, 50.0), (2, 100.0), (3, 200.0), (4, 300.0), (5, 400.0)] {
        let mut ratios = Vec::new();
        for (col, rpm) in [1000.0, 1500.0, 2000.0, 2500.0, 3000.0, 3500.0, 4000.0, 4500.0, 5000.0, 6000.0].into_iter().enumerate() {
            let c = Conditions { p_amb, t_amb: t, t_cool: t, throttle: counts / span, idle: 0.0, rpm, runner: 0.0 };
            let p = parts.steady(&c);
            if p[1] / p[0] < 0.528 {
                let charge = parts.flows(&c, &p).cylinders / (full * rpm / 120.0);
                ratios.push(charge / (f64::from(EXIT_THROTTLE_AIR[row][col]) / 128.0));
            }
        }
        let mean = ratios.iter().sum::<f64>() / ratios.len() as f64;
        assert!(!ratios.is_empty() && (mean - 1.0).abs() < 0.03, "{counts} counts: plant over EXIT {ratios:?}");
    }
}

/// A flood cleared on the BOB engine (`flood-clear`): cranking cold with the pedal on the floor,
/// EXIT takes the throttle as wide open against its default closed position (275 counts,
/// 1:2062, + 662, 1:3B2A) and cuts the crank fuel: the routine's checks pass (the clear-flood
/// phase, not running), and no injector pulse ends while it cranks. Before the file's `tp_wot`
/// came inside 938-980 counts (900, the plant's stand-in) EXIT fuelled the crank and the engine
/// ran.
#[test]
fn exit_clears_a_flood_on_the_bob_engine() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let before = pulses(&s);
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("flood-clear".into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!((r.get("passed").and_then(Value::as_f64), r.get("failed").and_then(Value::as_f64)), (Some(2.0), Some(0.0)), "{r:?}");
    assert_eq!(pulses(&s), before, "no crank fuel");
    let st = Status::of(&mut s);
    assert!(st.num("rpm") < 400.0, "{:?}", st.0);
}

/// EXIT trims its idle air inside its range, warm in Park: its desired valve air 0x114C above its
/// floor (0), Ra3 bit 7 clear and the speed within 50 rpm of its desired idle (0x0280 x 16).
///
/// BLOCKED (build B3b, 2026-12-01). On the BOB file the closed plate (1.32e-5 m2, EXIT's 1:2374
/// row 0 less its unmetered air) and the unmetered path (EXIT's 0.140 lb/min) alone pass 0.41 +
/// 0.14 lb/min, choked, and with the friction fitted to the published idle log (0.70 bar) the
/// engine runs 858 rpm on that air with EXIT's spark held back to 5.5 degrees, against EXIT's
/// 720: 0x114C reads 0 and the valve sits at its 20 % floor. At the plate leak EXIT's own 1:3166
/// gives (1.52e-5) it was 969 rpm at 0.50 bar, 842 rpm at 1.10 bar (labelled experiments), so no
/// friction in a sourced range brings the idle to 720 rpm on the plate's air. EXIT's base idle
/// demand (0.61-0.64 lb/min through the throttle body at 720-736 rpm, r1-air-charge.md section 4)
/// and the published log (0.38-0.42 metered at 857-872 rpm) disagree by half: which one the BOB
/// on EXIT truly idles at is open, and a datalog of a car on EXIT itself would settle it.
#[test]
#[ignore = "blocked: the BOB plant idles 858 rpm on its closed plate's air against EXIT's 720 rpm (B3b report)"]
fn exit_trims_its_idle_air_inside_its_range() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n");
    run(&mut s, 90.0);
    let trimmed = wait_for(&mut s, 60.0, |s| {
        let desired = f64::from(byte(s, 0x0280)) * 16.0;
        let rpm = f64::from(word(s, 0x010C)) / 4.0;
        word(s, 0x114C) > 0 && byte(s, 0xA3) & 0x80 == 0 && (rpm - desired).abs() < 50.0
    });
    assert!(trimmed.is_some(), "valve air {}, Ra3 {:02X}, rpm {} against {}", word(&s, 0x114C), byte(&s, 0xA3), word(&s, 0x010C) / 4, u32::from(byte(&s, 0x0280)) * 16);
}

/// Run r6-bp's conditions (`p01.md` section 8): warm idle in Park past EXIT's 100 s gate on its
/// barometric inference, then D and 30 % throttle (235 counts above closed, about 2100 rpm,
/// inside the gate's 200-600 counts and 1000-4500 rpm). EXIT infers the pressure from the air
/// meter's charge over its throttle air model; on the plant at standard pressure the byte
/// 0x0257 stays within 1 inHg of 29.9 and the kept word 0x0836 off its limits (22.0 and 31.0
/// inHg, 1:22B6 / 1:22B4) for 15 s of the drive.
///
/// BLOCKED (build B3b, 2026-12-01; runs `trace/b3b-probes/bp_drive` and `bp_drive15`). B3b
/// gave the plant EXIT's unmetered air (so EXIT's load 0x01A4, the meter plus 0x0114, is the
/// plant's whole charge) and EXIT's own wide-open row for the efficiency, and took the
/// unmetered area out of the throttle-area totals. The excess fell from 10 % to 6-8 %, still
/// over the 3.3 % the 1 inHg asks: at 235 counts, 2068 / 2105 rpm, 74.5-75.3 kPa, EXIT reads
/// 0x01A4 = 18096 / 17906 against its model 0x024C = 16784 / 16910 (throttle part 0x0246 =
/// 14592, its valve part 0x0248 = 2192 / 2318 with the valve at 62 % in D), and 0x0257 runs to
/// 31.25-31.875 inHg within 2 s.
/// - The valve is not the excess: the plant's valve is 14 % of its throttle-body area here and
///   EXIT's valve part is 13-14 % of its model.
/// - The throttle-area curve is the mean of the choked cells of each row; at 2000 rpm, where the
///   manifold is not choked, the plant's charge at rows 200 and 300 stands 3.4-4.5 % over EXIT's
///   cells (the test above's B3a figures). Between the rows EXIT interpolates the charge
///   linearly and the plant the area, and its subsonic flow is concave in the area: a few % more.
/// - More points cannot come from the other rpm columns, which give each row's area again (the
///   same travel); a point between rows would have to be EXIT's own linear interpolation taken
///   as the plate's area, which is the module's arithmetic, not the hardware's. What would settle
///   it: the plate's area against its angle (a flow bench or a drawing of the body), or the
///   plant's part-load breathing (its efficiency held at the wide-open curve at every load).
#[test]
#[ignore = "blocked: EXIT reads 6-8 % more charge than its throttle model at 235 counts, 2100 rpm (B3b report)"]
fn exit_infers_standard_pressure_on_a_drive() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n");
    run(&mut s, 100.0);
    routine(&mut s, "brake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\n");
    let mut seen = Vec::new();
    for _ in 0..15 {
        run(&mut s, 1.0);
        let (bp, kept) = (f64::from(byte(&s, 0x0257)) / 8.0, f64::from(word(&s, 0x0836)) / 2048.0);
        seen.push((bp, kept, word(&s, 0x00A4) / 64, word(&s, 0x010C) / 4));
        assert!((bp - 29.9).abs() < 1.0 && kept > 22.01 && kept < 30.99, "inferred {bp} inHg, kept {kept} inHg: {seen:?}");
    }
}

/// The self-test codes a routine's log reports (its `scan wait` line), as the tool lists them.
fn self_test_codes(r: &Value) -> Vec<String> {
    let log = r.get("log").and_then(Value::as_list).expect("a log");
    let line = log.iter().filter_map(|l| l.get("text").and_then(Value::as_str)).find(|t| t.starts_with("self-test codes")).unwrap_or_else(|| panic!("no self-test result: {r:?}"));
    line.split(": ").nth(1).unwrap_or("").split(", ").filter_map(|c| c.split(' ').next()).filter(|c| c.starts_with('P')).map(str::to_string).collect()
}

/// EXIT's engine-running self-test over the scan link (trace/p15.md section 3.2; the switch
/// checks in the ledger's `[self_test] koer_switches`). With nobody at the controls it stores
/// P1703, P1780 and P1650 at its end, as a real module does when the technician skips the
/// brake, the steering and the O/D cancel button; the built-in `scan-koer` routine works the
/// switches while the test runs and only P1000 (monitors not yet complete on a fresh KAM) is
/// left. Runs trace/i1-probes/koer-link-none.jsonl and koer-link-switches.jsonl.
#[test]
fn the_link_koer_passes_its_switch_checks_when_the_operator_works_them() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let skip = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nscan connect\nscan start self-test koer\nscan wait\n";
    let r = s.execute(Command::Routine { source: RoutineSource::Text(skip.into()), max_seconds: Some(200.0) }).unwrap();
    assert_eq!(self_test_codes(&r), ["P1000", "P1703", "P1780", "P1650"]);
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("scan-koer".into()), max_seconds: Some(200.0) }).unwrap();
    assert_eq!(self_test_codes(&r), ["P1000"]);
    assert_eq!((r.get("failed").and_then(Value::as_f64), r.get("status").and_then(Value::as_str)), (Some(0.0), Some("finished")), "{r:?}");
    // Two presses of the O/D cancel button leave overdrive where it was (R58 bit 6 clear).
    assert_eq!(byte(&s, 0x58) & 0x40, 0);
}
