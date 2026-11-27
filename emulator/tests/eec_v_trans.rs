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
/// output rpm, FTE1's output speed word 0x1274 (rpm x 4), mph, FTE1's speed word 0x12D6 (mph x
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
    let (gear, oss, vss, tcc) = (byte(s, 0x12B3), f64::from(word(s, 0x1274)) / 4.0, f64::from(word(s, 0x12D6)) / 256.0, word(s, 0x1240));
    let e = s.engine().unwrap();
    let gb = e.gearbox.as_ref().unwrap();
    Sample { gear, range: gb.range.name(), rpm: e.state.rpm, out_rpm: gb.output_rpm, oss, mph: e.state.mph, vss, tcc, lock: gb.lock, slip: e.state.rpm - gb.turbine_rpm }
}

/// FTE1 drives its car from rest: started on the dyno in P (its idle air is not traced, so it
/// cannot idle free), then OD at 45 % throttle for 45 s and 18 % for 90 s. It commands 1st to 4th
/// in order, the plant follows its solenoids, each upshift drops the engine speed, its output
/// shaft and road speed words agree with the plant's, and in 4th at light throttle it applies the
/// converter clutch fully (duty 0x8000) and the slip goes to nothing. P1000 is its only code.
#[test]
fn fte1_drives_through_its_gears_and_locks_its_converter() {
    let Some(mut s) = fte1() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nhold 1200\nstart\nwait 5\nlever OD\nwait 2\nthrottle 45\nhold off\n");
    let mut seen: Vec<Sample> = Vec::new();
    for t in 0..135 {
        if t == 45 {
            routine(&mut s, "throttle 18\n");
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
    // Each upshift drops the engine speed.
    for w in seen.windows(2).filter(|w| w[1].gear > w[0].gear && w[0].gear >= 2) {
        assert!(w[1].rpm < w[0].rpm - 200.0, "upshift to {}: {} -> {} rpm", w[1].gear / 2, w[0].rpm, w[1].rpm);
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
    assert_eq!(codes_set(&s), ["P1000"]);
}
