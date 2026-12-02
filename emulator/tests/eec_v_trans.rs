//! Automatics T7: FTE1 (CDAN4-1ade4466, a 1997 Thunderbird / Cougar 4.6 V8) on its own 4R70W
//! (`definitions/transmissions/4r70w.toml`, through `ford-thunderbird-46-auto-1997.toml`): it
//! reads the lever through its range sensor, drives the car through its gears and locks its
//! converter. Addresses are FTE1's (test data, from
//! research/05-hardware-io/boards/eec-v/fte1-transmission-v4r.md).
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

const FTE1: &str = "CDAN4-1ade4466/roms/FTE1.BIN";

fn fte1() -> Option<Session> {
    let rom = common::required(FTE1)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "FTE1.BIN".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn routine(s: &mut Session, text: &str) {
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(600.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    s.cpu().unwrap().bus.peek16(a)
}

fn codes_set(s: &Session) -> Vec<String> {
    let bus = &s.cpu().unwrap().bus;
    (0..184u16)
        .filter(|i| bus.peek8(0x0900 + 2 * i) & 0x2F != 0)
        .filter_map(|i| {
            let at = eec_emu::addr::Addr::banked(1, 0x5942 + 2 * i);
            eec_emu::ledger::CodeFormat::Obd2.code(u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))]))
        })
        .collect()
}

/// FTE1's range code (0x129A) for each lever position, with the key on and the engine stopped:
/// its six windows (table 1:4452) give 0E P, 0C R, 0A N, 08 OD, 04 2, 02 1
/// (fte1-transmission-v4r.md reading aids), so the ladder through the module's pull-up lands in
/// each.
#[test]
fn fte1_reads_the_lever() {
    let Some(mut s) = fte1() else { return };
    for (lever, code) in [("P", 0x0E), ("R", 0x0C), ("N", 0x0A), ("OD", 0x08), ("2", 0x04), ("1", 0x02), ("P", 0x0E)] {
        routine(&mut s, &format!("lever {lever}\nwait 1\n"));
        assert_eq!(byte(&s, 0x129A), code, "lever {lever}");
    }
    assert_eq!(codes_set(&s), ["P1000"], "no range sensor code (P0705-P0708)");
}

/// One second of a drive: (commanded gear code 0x12B3, the plant's range, engine rpm, plant
/// output rpm, FTE1's raw output speed word 0x127A (rpm x 4; 0x1274 is its filtered copy), mph, FTE1's speed word 0x12D6 (mph x
/// 256), its converter clutch duty word 0x1240, the plant's lock-up and slip).
struct Sample {
    gear: u8,
    range: String,
    rpm: f64,
    out_rpm: f64,
    oss: f64,
    mph: f64,
    vss: f64,
    tcc: u16,
    lock: f64,
    slip: f64,
}

fn sample(s: &mut Session) -> Sample {
    let (gear, oss, vss, tcc) = (byte(s, 0x12B3), f64::from(word(s, 0x127A)) / 4.0, f64::from(word(s, 0x12D6)) / 256.0, word(s, 0x1240));
    let e = s.engine().unwrap();
    let gb = e.gearbox.as_ref().unwrap();
    Sample { gear, range: gb.range.name(), rpm: e.state.rpm, out_rpm: gb.output_rpm, oss, mph: e.state.mph, vss, tcc, lock: gb.lock, slip: e.state.rpm - gb.turbine_rpm }
}

/// FTE1 drives its car from rest: idling free in P, then OD at 45 % throttle to 58 mph and 7 %
/// for the rest of 135 s. It commands 1st to 4th
/// in order, the plant follows its solenoids, each upshift drops the engine speed, its output
/// shaft and road speed words agree with the plant's, and in 4th at light throttle it applies the
/// converter clutch fully (duty 0x8000) and the slip goes to nothing. P1000 is its only code.
#[test]
fn fte1_drives_through_its_gears_and_locks_its_converter() {
    let Some(mut s) = fte1() else { return };
    // A free key start (fte1-start-and-pump-v4r.md: it catches and idles), then OD and away.
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\nlever OD\nwait 2\nthrottle 45\n");
    let mut seen: Vec<Sample> = Vec::new();
    // Named (N1, na-breathing.md): the pull is 45 % throttle to 58 mph and the cruise 7 %. It
    // was 45 % for 45 s and then 18 %, which the legacy divider's throttle made about 60 mph
    // and a 39 kPa cruise; through the 65 mm throttle the same openings take the car to 104 mph
    // and cruise it at 66 kPa and 101 mph, outside the purge flow monitor's 30 to 70 mph and
    // its load window (0x1333..0x399A), so the monitor never ran (0x14AE = 0).
    let mut cruising = false;
    for _ in 0..135 {
        if !cruising && seen.last().is_some_and(|x: &Sample| x.mph >= 58.0) {
            routine(&mut s, "throttle 7\n");
            cruising = true;
        }
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        seen.push(sample(&mut s));
    }
    // The commanded gears, in order, and the plant in the same gear a second later.
    let mut gears: Vec<u8> = seen.iter().map(|x| x.gear).collect();
    gears.dedup();
    assert_eq!(gears, [0x02, 0x04, 0x06, 0x08], "commanded gears");
    for w in seen.windows(2) {
        if w[0].gear == w[1].gear {
            assert_eq!(w[1].range, (w[1].gear / 2).to_string(), "the plant follows the solenoids");
        }
    }
    // Each upshift drops the engine speed. The strategy changes its commanded gear (0x12B3) a
    // little before its solenoids follow (fte1-transmission-v4r.md §2: 0x12B3, then 0x12B4 the
    // pattern output), so the drop is between the second before the command and two after; the
    // lowest of those readings, as the car pulling hard can bring the speed back up within them.
    // With the converter open at 45 % throttle its slip carries much of the step, the more so as
    // the engine pulls harder: 154 rpm at the 1-2 shift (run 2026-11-29, the manifold air swept
    // out by the flow; over 200 before). At least 100.
    for w in seen.windows(4).filter(|w| w[1].gear > w[0].gear && w[0].gear >= 2) {
        let low = w[1..].iter().map(|x| x.rpm).fold(f64::MAX, f64::min);
        assert!(low < w[0].rpm - 100.0, "upshift to {}: {} -> {:?} rpm", w[1].gear / 2, w[0].rpm, w.iter().map(|x| x.rpm.round()).collect::<Vec<_>>());
    }
    // FTE1's speed words read the plant's sensors (6 pulses a revolution, 8000 a mile).
    for x in seen.iter().filter(|x| x.mph > 20.0) {
        assert!((x.oss / x.out_rpm - 1.0).abs() < 0.03, "OSS {} vs {}", x.oss, x.out_rpm);
        assert!((x.vss / x.mph - 1.0).abs() < 0.03, "VSS {} vs {}", x.vss, x.mph);
    }
    // Locked in 4th at light throttle.
    let last = seen.last().unwrap();
    assert_eq!((last.gear, last.tcc, last.lock), (0x08, 0x8000, 1.0));
    assert!(last.slip.abs() < 5.0, "slip {} rpm", last.slip);
    // The purge flow monitor (P1443) runs on this drive and passes: the plant's purge flow
    // sensor answers the purge valve (fte1-held-inputs-v4r.md section 1).
    assert_eq!(codes_set(&s), ["P1000"]);
    assert!(byte(&s, 0x096A) & 0x2F == 0, "P1443's record clear");
    // It ran: the open-minus-shut difference it measured (0x14AE) is past its 0x0C80 limit.
    assert!(word(&s, 0x14AE) > 0x0C80, "purge flow test difference 0x{:04X}", word(&s, 0x14AE));
}

/// FTE1 idles on its own idle-air valve (research/05-hardware-io/boards/eec-v/fte1-idle-air-v4r.md):
/// started warm with the key in P (no dyno: fte1-start-and-pump-v4r.md), it catches and its
/// integral loop holds the engine near its 800 rpm target for a minute with closed throttle.
#[test]
fn fte1_idles_on_its_own_valve() {
    let Some(mut s) = fte1() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 35\n");
    let mut rpm = Vec::new();
    for _ in 0..60 {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        rpm.push(s.engine().unwrap().state.rpm);
    }
    let tail = &rpm[30..];
    assert!(tail.iter().all(|r| (700.0..950.0).contains(r)), "idle {rpm:?}");
    let duty = f64::from(word(&s, 0x0186)) / 32768.0;
    assert!((0.05..0.95).contains(&duty), "the valve works inside its range: {duty}");
    assert!((s.engine().unwrap().out.isc_duty - duty).abs() < 0.02, "the plant reads the module's duty");
    assert_eq!(codes_set(&s), ["P1000"]);
}

/// Review fixes (automatics T6): from a free idle FTE1's car stays still in OD with the brake on
/// (no creep: the road speed and the output shaft read nothing), creeps off when the brake is
/// let go, and in R it stops and backs; a gear step and an unknown lever position are refused.
#[test]
fn fte1_holds_on_the_brake_creeps_and_reverses() {
    let Some(mut s) = fte1() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\nbrake 100\nlever OD\nwait 15\n");
    let still = |s: &mut Session| {
        let e = s.engine().unwrap();
        (e.state.mph, e.gearbox.as_ref().unwrap().output_rpm, e.gearbox.as_ref().unwrap().range.name())
    };
    assert_eq!(still(&mut s), (0.0, 0.0, "1".to_string()), "held in 1st on the brake");
    assert!(s.engine().unwrap().state.rpm > 400.0, "still running against the converter: {}", s.engine().unwrap().state.rpm);
    routine(&mut s, "brake 0\nwait 8\n");
    let creep = s.engine().unwrap().state.mph;
    assert!(creep > 0.5, "creeps off the brake: {creep} mph");
    routine(&mut s, "lever R\nwait 15\n");
    let gb = s.engine().unwrap().gearbox.as_ref().unwrap();
    assert!(gb.backward && gb.range.name() == "R", "backing in R: {:?}", (gb.backward, gb.range));
    // P at speed: the pawl locks the output and the car skids to a stand on its locked rear
    // wheels (0.7 x 45 % of its weight: about 3 m/s2), then stays there.
    routine(&mut s, "lever OD\nthrottle 40\nwait 15\nthrottle 0\n");
    let mph = s.engine().unwrap().state.mph;
    assert!(mph > 15.0, "moving: {mph}");
    routine(&mut s, "lever P\nwait 1\n");
    let e = s.engine().unwrap();
    assert_eq!(e.gearbox.as_ref().unwrap().output_rpm, 0.0);
    assert!(e.state.mph < mph && e.state.mph > mph - 10.0, "skidding: {} from {mph}", e.state.mph);
    routine(&mut s, "wait 10
");
    assert_eq!(s.engine().unwrap().state.mph, 0.0, "stopped and held");
    // A gear step on an automatic is its drive position (OD on this box: emissions-cycles plan
    // E1a, so a drive written for a manual runs here); an unknown lever position is refused.
    let run = s.execute(Command::Routine { source: RoutineSource::Text("gear 2\n".into()), max_seconds: Some(5.0) }).unwrap();
    assert_eq!(run.get("failed").and_then(Value::as_f64), Some(0.0), "gear 2: {run:?}");
    assert_eq!(s.engine().unwrap().gearbox.as_ref().unwrap().lever_name(), "OD", "gear 2 is the drive position");
    let run = s.execute(Command::Routine { source: RoutineSource::Text("lever D\n".into()), max_seconds: Some(5.0) }).unwrap();
    assert!(run.get("failed").and_then(Value::as_f64).unwrap_or(0.0) >= 1.0 || run.get("status").and_then(Value::as_str) != Some("finished"), "lever D: {run:?}");
}

/// Held-inputs trace (research/05-hardware-io/boards/eec-v/fte1-held-inputs-v4r.md §3): the
/// fluid temperature the plant drives through the 4R70W's thermistor table, FTE1's 19.2 k pull-up
/// and 220 k to return reads in FTE1's own word 0x1558 (1/8 F) within 2 K, warm and cold.
#[test]
fn fte1_reads_its_fluid_temperature() {
    let Some(mut s) = fte1() else { return };
    for c in [88.0, 20.0, -15.0] {
        routine(&mut s, &format!("engine-temp {c}\nwait 2\n"));
        let plant = s.engine().unwrap().gearbox.as_ref().unwrap().tft_c;
        let read_c = (f64::from(word(&s, 0x1558) as i16) / 8.0 - 32.0) / 1.8;
        assert!((read_c - plant).abs() < 2.0, "{c} C: FTE1 reads {read_c:.1} C for {plant:.1} C");
    }
}

/// Start-and-pump trace (research/05-hardware-io/boards/eec-v/fte1-start-and-pump-v4r.md): FTE1
/// starts with the key from cold and warm, with no dyno; its fuel pump monitor follows the pump
/// output (the 0x0C40 PWM block's width word, `reg:0x0C4C`): a prime of about a second at key-on,
/// on while the engine turns, off a second after it stops, and no pump code (P0230-P0232).
#[test]
fn fte1_starts_with_the_key_and_its_pump_monitor_follows_the_pump() {
    for temp in [88.0, 0.0] {
        let Some(mut s) = fte1() else { return };
        routine(&mut s, &format!("ambient 20\nwarmup 1\nengine-temp {temp}\nwait 0.3\n"));
        let bit = |s: &Session| s.cpu().unwrap().bus.input_port(0x0F30) & 1;
        assert_eq!(bit(&s), 1, "{temp} C: primed at key-on");
        routine(&mut s, "wait 2\n");
        assert_eq!(bit(&s), 0, "{temp} C: the prime ends with no PIP");
        routine(&mut s, "start\nwait 30\n");
        let rpm = s.engine().unwrap().state.rpm;
        assert!((600.0..1500.0).contains(&rpm), "{temp} C: idling after a key start, {rpm} rpm");
        assert_eq!(bit(&s), 1, "{temp} C: the pump runs with the engine");
        let set = codes_set(&s);
        assert!(set.iter().all(|c| !c.starts_with("P023")), "{temp} C: {set:?}");
        assert!(set.iter().all(|c| c == "P1000"), "{temp} C: {set:?}");
    }
}
