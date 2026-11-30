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
    // Since TP is read on its own channel (A/D 7, 2026-12-01) EXIT idles at closed throttle and
    // its closed loop holds the exhaust at 1 with a command near 1.06-1.10: the plant gives about
    // 8 % more fuel than EXIT expects at this small pulse, an open item for the engine file's
    // idle fuelling (README section 13), not the module.
    assert!((0.9..1.15).contains(&num("lambse1")), "{r:?}");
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
/// 0x2D-0x2E, the BOB's 730 in neutral); on the plant's BOB file, in Park, it holds about 840 rpm
/// since its throttle is read on A/D 7 (r-transmission.md section 8; about 1230 before, with a
/// half-open throttle on an undriven channel). The file's idle valve, closed-plate leak and
/// injector flow are EXIT's own figures since 2026-12-01; its friction is still a placeholder
/// (README section 13: an open item for the engine file, not the module).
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
