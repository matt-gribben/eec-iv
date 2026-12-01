//! The BOA modules on their automatic: GTAS4 (1GAA) and 7af4e252 (BABY) on the 1991-94 Scorpio /
//! Granada 24V (`definitions/vehicles/ford-scorpio-24v-auto-1991.toml`) and its A4LD
//! (`definitions/transmissions/a4ld.toml`). They read every lever position through the
//! neutral/drive input, drive away, shift through the A4LD's gears and lock the converter, and set
//! no gearbox code. Then the owner's experiment, the gearbox connector unplugged (in the automatic,
//! and with the module in the MT-75 manual Scorpio): these tests pin what the modules were seen to
//! do, the research finding of `research/05-hardware-io/boa-definition/GEARBOX.md` section 7, not a
//! behaviour anyone wants of them.
//!
//! Addresses are the modules' (test data, from GEARBOX.md): R46.4 the 3-4 shift solenoid (LSO 4),
//! Rcb.3 the converter clutch command (HSO 1, 0x4AF6), Rcb.2 the 3rd-gear ratio seen with the 3-4
//! solenoid on, Re7.7 neutral/drive in drive, Re5.2 the kickdown switch, the continuous-memory bits
//! at 0x0724-0x072D. The images are opened by their real paths, so the ledgers beside them are
//! found. Skips without the research tree.

mod common;

use eec_emu::ledger::{Pin, StrategyLedger};
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};
use eec_emu::sto::{PulseClass, StoBlock};
use eec_emu::trans_connector::Line;

const AUTO: &str = "ford-scorpio-24v-auto-1991";
const MANUAL: &str = "ford-scorpio-24v-mt75-1995";
const ENGINE: &str = "ford-cosworth-boa-2.9-24v";

/// The two BOA modules: name, strategy key.
const MODULES: [(&str, &str); 2] = [("1GAA", "v3-dc30578a665ed111"), ("BABY", "v3-7af4e252a55a96f0")];

fn ledger(key: &str) -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(key.parse().unwrap()).expect("the BOA ledger")
}

/// The module on the engine plant with `vehicle`; `None` without the research tree.
fn session(key: &str, vehicle: &str) -> Option<Session> {
    let l = ledger(key);
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let rom = common::required(&rel)?;
    let mut s = Session::with_registry(common::library().clone());
    let info = s.execute(Command::Load { path: common::corpus().join(&rel).to_str().unwrap().into(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{info:?}");
    s.execute(Command::PlantFiles { engine: Some(ENGINE.into()), vehicle: Some(vehicle.into()) }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn routine(s: &mut Session, text: &str) {
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(300.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    assert_eq!(run.get("failed").and_then(Value::as_f64), Some(0.0), "{run:?}");
}

fn unplug(s: &mut Session, on: bool) {
    s.execute(Command::Engine(EngineSettings { gearbox_unplugged: Some(on), ..Default::default() })).unwrap();
}

fn bit(s: &Session, a: u16, b: u8) -> bool {
    s.cpu().unwrap().bus.peek8(a) >> b & 1 == 1
}

/// The continuous-memory bits: all zero is no code stored.
fn stored_code_bits(s: &Session) -> Vec<u8> {
    (0..10u16).map(|i| s.cpu().unwrap().bus.peek8(0x0724 + i)).collect()
}

fn blocks(s: &mut Session) -> Vec<StoBlock> {
    let v = s.execute(Command::Codes).unwrap();
    v.get("blocks")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .map(|b| StoBlock {
            class: match b.get("class").and_then(Value::as_str).unwrap() {
                "fast" => PulseClass::Fast,
                "slow" => PulseClass::Slow,
                _ => PulseClass::Other,
            },
            start: b.get("start_s").and_then(Value::as_f64).unwrap_or(0.0),
            end: 0.0,
            pulses: 0,
            codes: b.get("codes").and_then(Value::as_list).unwrap().iter().map(|c| c.as_f64().unwrap() as u16).collect(),
        })
        .collect()
}

/// KOEO as a technician runs it with the engine stopped: a key cycle, STI grounded for 45 s
/// (the kickdown step's prompt and wait included), nobody working the kickdown switch. The last
/// fast block's codes before and after the separator.
fn koeo(s: &mut Session) -> (Vec<u16>, Vec<u16>) {
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    routine(s, "stop\nwait 2\nkey cycle\nsti ground\nwait 45\nsti open\n");
    let b = blocks(s);
    b.iter().rev().find(|b| b.class == PulseClass::Fast && b.codes.len() > 1).unwrap_or_else(|| panic!("no fast block: {b:?}")).split_at_separator()
}

/// One second of a road run.
#[derive(Debug)]
struct Sample {
    range: String,
    rpm: f64,
    mph: f64,
    lock: f64,
    slip: f64,
    ss34: bool,
    tcc: bool,
    third_seen: bool,
}

fn sample(s: &Session) -> Sample {
    let e = s.engine().unwrap();
    let gb = e.gearbox.as_ref().unwrap();
    Sample { range: gb.range.name(), rpm: e.state.rpm, mph: e.state.mph, lock: gb.lock, slip: e.state.rpm - gb.turbine_rpm, ss34: bit(s, 0x46, 4), tcc: bit(s, 0xCB, 3), third_seen: bit(s, 0xCB, 2) }
}

/// A road run (runs/gearbox/road_auto_plugged): hot start in P, OD, 25 % throttle for 45 s.
fn road(s: &mut Session) -> Vec<Sample> {
    routine(s, "ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nlever OD\nwait 3\nthrottle 25\n");
    (0..45)
        .map(|_| {
            s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
            sample(s)
        })
        .collect()
}

/// The ledgers name the A4LD's two solenoids and its neutral/drive switch as the gearbox's
/// signals: the solenoids outputs, the switch an analogue input whose open wire reads full scale,
/// drive (traced 2026-12-01: GEARBOX.md section 10); the session refuses the condition for a
/// strategy that names no gearbox signal (A9L).
#[test]
fn the_boa_connector_is_the_solenoids_and_the_neutral_switch() {
    for (name, key) in MODULES {
        let c = eec_emu::trans_connector::GearboxConnector::of(ledger(key), None);
        assert!(c.listed, "{name}");
        let lines: Vec<(&str, &Line)> = c.signals.iter().map(|s| (s.name.as_str(), &s.line)).collect();
        assert_eq!(lines.len(), 3, "{name}: {lines:?}");
        assert_eq!(lines[..2], [("tcc", &Line::Output(Pin::Hso(1))), ("ss34", &Line::Output(Pin::Lso(4)))], "{name}");
        assert_eq!(lines[2].0, "nds", "{name}");
        assert_eq!(c.open_inputs(true).collect::<Vec<_>>(), [(eec_emu::ledger::AnalogIn::Ad(10), 1023)], "{name}: the open NDS line reads drive");
    }
    let Some(rom) = common::a9l_image() else { return };
    let mut s = Session::with_registry(common::gufb_only().clone());
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Engine(EngineSettings { gearbox_unplugged: Some(true), ..Default::default() }));
    assert!(format!("{r:?}").contains("names no gearbox signals"), "{r:?}");
    assert!(eec_emu::routine::parse("fault gearbox-unplugged on\nfault gearbox-unplugged off\n").is_ok());
    assert!(eec_emu::routine::parse("fault gearbox-unplugged\n").is_err());
}

/// Each lever position, key on and engine stopped: the plant's neutral/drive level (256 counts
/// in P and N, 512 in gear: the KOEO bench's levels) and the module's flag Re7.7, set at 512 and
/// above (0x6649-0x6653 in 1GAA, the same code in BABY).
#[test]
fn the_boa_modules_read_every_lever_position() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, AUTO) else { return };
        for (lever, drive) in [("P", false), ("R", true), ("N", false), ("OD", true), ("2", true), ("1", true), ("P", false)] {
            routine(&mut s, &format!("lever {lever}\nwait 1\n"));
            assert_eq!(s.cpu().unwrap().bus.periph.ad_inputs[10], if drive { 512 } else { 256 }, "{name} lever {lever}");
            assert_eq!(bit(&s, 0xE7, 7), drive, "{name} lever {lever}: Re7.7");
        }
    }
}

/// The road run: from rest in OD at 25 % the A4LD takes 1st, 2nd and 3rd on its hydraulics; the
/// module energises the 3-4 solenoid (R46.4) and the box takes 4th, the engine speed falling
/// across the shift; then the module applies the converter clutch (Rcb.3, HSO 1) and the slip
/// goes to nothing. The module sees the ratio it expects (Rcb.2 clear) and stores no code.
#[test]
fn the_boa_modules_drive_shift_and_lock_the_converter() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, AUTO) else { return };
        let seen = road(&mut s);
        let mut ranges: Vec<&str> = seen.iter().map(|x| x.range.as_str()).collect();
        ranges.dedup();
        assert_eq!(ranges, ["1", "2", "3", "4"], "{name}: {seen:?}");
        let to4 = seen.iter().position(|x| x.range == "4").unwrap();
        assert!(seen[to4 - 1].ss34 || seen[to4].ss34, "{name}: the solenoid takes it into 4th");
        assert!(seen[to4 + 1].rpm < seen[to4 - 1].rpm, "{name}: the 3-4 shift drops the engine speed: {seen:?}");
        let last = seen.last().unwrap();
        assert!(last.ss34 && last.tcc && !last.third_seen, "{name}: {last:?}");
        assert!(last.lock == 1.0 && last.slip.abs() < 5.0, "{name}: locked: {last:?}");
        // The clutch applies in 4th only after the shift (runs road_auto_plugged: near 50 mph).
        let locked = seen.iter().position(|x| x.tcc).unwrap();
        assert!(locked > to4 && seen[locked].mph > 40.0, "{name}: {seen:?}");
        assert_eq!(stored_code_bits(&s), [0; 10], "{name}: no code stored");
    }
}

/// The pedal to the floor at 55 mph in 4th closes the kickdown switch (port 0x0930 bit 3, the
/// ledger's `kickdown` control): below 4200 rpm the module drops the 3-4 solenoid and the clutch,
/// and the box kicks down to 3rd; back at light throttle it returns to 4th and locks again.
#[test]
fn the_boa_modules_kick_down() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, AUTO) else { return };
        routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nlever OD\nwait 3\nthrottle 25\nwait until mph >= 55 timeout 60\nthrottle 12\nwait 10\n");
        let cruise = sample(&s);
        assert!(cruise.range == "4" && cruise.lock == 1.0, "{name}: {cruise:?}");
        s.execute(Command::Engine(EngineSettings { throttle: Some(100.0), ..Default::default() })).unwrap();
        s.execute(Command::Run(RunLength::Seconds(1.5))).unwrap();
        let kick = sample(&s);
        assert!(bit(&s, 0xE5, 2) && !kick.ss34 && !kick.tcc && kick.range == "3", "{name}: {kick:?}");
        s.execute(Command::Engine(EngineSettings { throttle: Some(12.0), ..Default::default() })).unwrap();
        s.execute(Command::Run(RunLength::Seconds(6.0))).unwrap();
        let back = sample(&s);
        assert!(back.range == "4" && back.lock == 1.0, "{name}: {back:?}");
        assert_eq!(stored_code_bits(&s), [0; 10], "{name}");
    }
}

/// KOEO on the automatic with everything connected: the kickdown switch (576, nobody works it)
/// and no gearbox code: no 629 or 566 (the solenoids' circuits), 522 (not in P or N) or 452.
#[test]
fn the_boa_modules_set_no_gearbox_code_at_koeo() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, AUTO) else { return };
        assert_eq!(koeo(&mut s), (vec![576], vec![111]), "{name}");
    }
}

/// The experiment (GEARBOX.md section 7), recorded as found on both modules:
/// - KOEO, the connector unplugged, on the automatic and in the manual car alike: the open
///   neutral/drive line reads drive (522, not in P or N), and the solenoid circuits' codes 629 and
///   566 join the kickdown switch's 576; nothing is stored (111).
/// - Driving the automatic unplugged: the valve body has no 3-4 solenoid or clutch, so the box
///   stays in 3rd and the converter open; the module still commands both, sees the 3rd-gear ratio
///   with the 3-4 solenoid on (Rcb.2) and stores no code: no limp mode.
/// - The module in the manual car on the dyno at one point: the same spark to the count, the drive
///   flag and the closed loop the same, nothing stored, with the connector plugged or unplugged.
///   The mixture is the closed loop's own either way (Lambse1 within 10 % of 1): since the open
///   NDS line reads full scale where the plant's in-gear level is half scale, the instruction
///   timing differs and the loop's limit cycle is sampled at another phase (run
///   gearbox/manual_dyno_nds: Re7 0xA0 and R98 0x13 both ways, Lambse1 0x7E00 and 0x83D8).
#[test]
fn the_unplugged_connector_as_the_modules_answer_it() {
    for (name, key) in MODULES {
        // KOEO.
        for vehicle in [AUTO, MANUAL] {
            let Some(mut s) = session(key, vehicle) else { return };
            unplug(&mut s, true);
            assert_eq!(koeo(&mut s), (vec![522, 629, 566, 576], vec![111]), "{name} on {vehicle}");
        }
        // The road run.
        let Some(mut s) = session(key, AUTO) else { return };
        unplug(&mut s, true);
        let seen = road(&mut s);
        let mut ranges: Vec<&str> = seen.iter().map(|x| x.range.as_str()).collect();
        ranges.dedup();
        assert_eq!(ranges, ["1", "2", "3"], "{name}: no 4th without the solenoid");
        let last = seen.last().unwrap();
        assert!(last.ss34 && last.tcc && last.third_seen && last.lock == 0.0, "{name}: {last:?}");
        assert_eq!(stored_code_bits(&s), [0; 10], "{name}: no code stored");
        // The dyno in the manual car.
        let at_point = |unplugged: bool| -> Option<(Vec<u8>, f64)> {
            let mut s = session(key, MANUAL)?;
            unplug(&mut s, unplugged);
            routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\ngear 0\nhold 700\nstart\nwait 5\nrollers 50\ngear 4\nhold 2550\nthrottle 25\nwait 40\n");
            let bus = &s.cpu().unwrap().bus;
            // The spark word, the drive flag Re7.7, the open-loop flag R98.2 and the
            // continuous-memory bits; Lambse1.
            let flags = [bus.peek8(0x0258), bus.peek8(0x0259), bus.peek8(0x00E7) & 0x80, bus.peek8(0x0098) & 0x04];
            let lambse = f64::from(u16::from(bus.peek8(0x0360)) | u16::from(bus.peek8(0x0361)) << 8) / 32768.0;
            Some((flags.into_iter().chain(stored_code_bits(&s)).collect(), lambse))
        };
        let (Some(plugged), Some(unplugged)) = (at_point(false), at_point(true)) else { return };
        assert_eq!(plugged.0, unplugged.0, "{name}: the same spark, drive flag and loop");
        for l in [plugged.1, unplugged.1] {
            assert!((0.9..1.1).contains(&l), "{name}: Lambse1 {l}");
        }
    }
}

/// KOEO on the car as a technician runs it (the engine stopped, the A4LD car): the self-test
/// prompts with one slow pulse about 5 s after the key cycle and waits for the kickdown switch;
/// the pedal floored then closes it and the test passes (111, 111) (run
/// gearbox/koeo_engine_kickdown). The built-in `koeo` routine answers the prompt the ledgers
/// declare (`[self_test] prompt`) the same way and passes; the same steps without the answer,
/// nobody at the pedal, read 576.
#[test]
fn koeo_on_the_car_passes_with_the_kickdown_worked_at_the_prompt() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, AUTO) else { return };
        routine(&mut s, "stop\nwait 2\nkey cycle\nsti ground\nwait 6\nthrottle 100\nwait 1.5\nthrottle 0\nwait until codes-sent timeout 120\nexpect codes pass\nsti open\n");
        let Some(mut s) = session(key, AUTO) else { return };
        let run = s.execute(Command::Routine { source: RoutineSource::Builtin("koeo".into()), max_seconds: Some(200.0) }).unwrap();
        assert_eq!((run.get("passed").and_then(Value::as_f64), run.get("failed").and_then(Value::as_f64)), (Some(1.0), Some(0.0)), "{name}: {run:?}");
        let Some(mut s) = session(key, AUTO) else { return };
        let run = s.execute(Command::Routine { source: RoutineSource::Text("stop\nwait 2\nkey cycle\nsti ground\nwait until codes-sent timeout 120\nexpect codes pass\nsti open\n".into()), max_seconds: Some(200.0) }).unwrap();
        assert_eq!(run.get("failed").and_then(Value::as_f64), Some(1.0), "{name}: {run:?}");
        assert!(format!("{run:?}").contains("got 576 10 111"), "{name}: {run:?}");
    }
}
