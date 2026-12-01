//! EXIT (ABAR0, the 1995 Scorpio Cosworth 2.9 24V automatic) on its own gearbox: the A4LDE
//! (`definitions/transmissions/a4lde.toml`, through `ford-scorpio-24v-auto-1995.toml`). It reads
//! the lever through its range sensor, drives the car through its gears, locks its converter, and
//! its solenoid, converter clutch and EPC monitors pass. Addresses are EXIT's (test data, from
//! research/05-hardware-io/abar0-definition/r-transmission.md); the gearbox and its pins are the
//! ledger's and the definition files'.
//!
//! Nothing here writes the module's RAM, calibration or code: the checks read RAM and the plant as
//! a datalogger would.
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

const IMAGE: &str = "ABAR0/roms/EXIT.bin";
const KEY: &str = "v4-7e0aa9cc7544d2ae";

/// The range code (r-transmission.md section 2).
const RANGE: u16 = 0x1269;
/// The commanded gear (2 1st, 4 2nd, 6 3rd, 8 4th), written at 8:BB0F.
const GEAR: u16 = 0x1201;
/// The converter clutch duty (0x8000 full), r-transmission.md section 5.
const TCC_DUTY: u16 = 0x1264;
/// The turbine speed sensor's period, 5.33 us ticks; EXIT's speed is 60 x 187500 / (period x 8).
const TSS_PERIOD: u16 = 0x129A;
/// Road speed, mph x 256, filtered (0x1312, from the raw 0x130E through [Rfa+E2], 8:3D91-8:3DA7; its
/// high byte 0x1313 the speed byte EXIT tests): r-transmission.md section 4.
const VSS_WORD: u16 = 0x1312;
/// Shift solenoid C (SS3) on the expander's LSO A: bit 7 (the ledger's `lso_x:A.7`).
const SS3_BIT: u8 = 0x80;
/// The oil temperature, 1/8 degF.
const TOT: u16 = 0x1434;

fn exit() -> Option<Session> {
    let rom = common::required(IMAGE)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn routine(s: &mut Session, text: &str) {
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(600.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{text}: {run:?}");
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    s.cpu().unwrap().bus.peek16(a)
}

/// The trouble records with a state (byte 0 & 0x2F), as their codes from EXIT's table 1:5878.
fn codes_set(s: &Session) -> Vec<String> {
    let bus = &s.cpu().unwrap().bus;
    (0..166u16)
        .filter(|i| bus.peek8(0x0900 + 2 * i) & 0x2F != 0)
        .filter_map(|i| {
            let at = eec_emu::addr::Addr::banked(1, 0x5878 + 2 * i);
            eec_emu::ledger::CodeFormat::Obd2.code(u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))]))
        })
        .collect()
}

/// The gearbox's own codes: range sensor, oil temperature, speed sensors, the converter clutch,
/// the four shift solenoids and the EPC.
const GEARBOX_CODES: [&str; 16] = ["P0705", "P0707", "P0708", "P0712", "P0713", "P0715", "P0500", "P0741", "P0743", "P0750", "P0755", "P0760", "P0765", "P1754", "P1746", "P1747"];

#[track_caller]
fn no_gearbox_code(s: &Session) {
    let set = codes_set(s);
    let bad: Vec<&String> = set.iter().filter(|c| GEARBOX_CODES.contains(&c.as_str())).collect();
    assert!(bad.is_empty(), "gearbox codes {bad:?} (all set: {set:?})");
}

/// EXIT reads each lever position in its own range windows (1:3F76): P 0E, R 0C, N 0A, D 08,
/// 2 04, 1 02, from the A4LDE's ladder through its 560 ohm pull-up. It starts in P: the plant's
/// lever rests there and the engine starts and idles. No range code.
#[test]
fn exit_starts_in_park_and_reads_every_lever_position() {
    let Some(mut s) = exit() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\nbrake 100\n");
    assert_eq!(byte(&s, RANGE), 0x0E, "P at the start");
    let rpm = s.engine().unwrap().state.rpm;
    assert!((600.0..1100.0).contains(&rpm), "idling in P: {rpm} rpm");
    for (lever, code) in [("R", 0x0C), ("N", 0x0A), ("D", 0x08), ("2", 0x04), ("1", 0x02), ("N", 0x0A), ("P", 0x0E)] {
        routine(&mut s, &format!("lever {lever}\nwait 2\n"));
        assert_eq!(byte(&s, RANGE), code, "lever {lever}");
        let rpm = s.engine().unwrap().state.rpm;
        assert!(rpm > 500.0, "lever {lever}: still running ({rpm} rpm)");
    }
    no_gearbox_code(&s);
}

/// One second of a drive: EXIT's commanded gear, the plant's range, engine rpm, road speed, the
/// plant's turbine and EXIT's reading of it, EXIT's road speed word, its clutch duty, the
/// plant's lock-up and slip.
struct Sample {
    gear: u8,
    range: String,
    rpm: f64,
    mph: f64,
    turbine: f64,
    tss: f64,
    vss: f64,
    duty: u16,
    lock: f64,
    slip: f64,
}

fn sample(s: &mut Session) -> Sample {
    let period = f64::from(word(s, TSS_PERIOD));
    let tss = if period > 0.0 { 60.0 * 187_500.0 / (period * 8.0) } else { 0.0 };
    let (gear, vss, duty) = (byte(s, GEAR), f64::from(word(s, VSS_WORD)) / 256.0, word(s, TCC_DUTY));
    let e = s.engine().unwrap();
    let gb = e.gearbox.as_ref().unwrap();
    Sample { gear, range: gb.range.name(), rpm: e.state.rpm, mph: e.state.mph, turbine: gb.turbine_rpm, tss, vss, duty, lock: gb.lock, slip: e.state.rpm - gb.turbine_rpm }
}

/// EXIT drives its car from rest: idling in P, D on the brake, then 30 % throttle to 50 mph and
/// 12 % for the rest of 100 s. On the BOB file's throttle area from EXIT's own table
/// (2026-12-01) the pull to 50 mph takes about 19 s and 12 % is a light cruise that eases from
/// 50 to about 45 mph in 4th. It commands 1st, 2nd, 3rd and 4th in order (with its mode switch
/// at rest in Normal, `[plant.inputs] held`; before 2026-12-01 the expander's loopback read the
/// winter contact closed and EXIT started in 2nd, r-transmission.md section 9, trace/p10.md), the
/// plant follows its solenoids through the A4LDE's table, each upshift drops the turbine speed by
/// the ratio step as EXIT's own TSS reading shows, and in 4th at light throttle it applies the
/// converter clutch and the slip goes to nothing. Its TSS and road speed words follow the plant
/// within 3 %, and its solenoid, clutch and EPC monitors raise no code.
#[test]
fn exit_drives_through_its_gears_and_locks_its_converter() {
    let Some(mut s) = exit() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\n");
    let mut seen: Vec<Sample> = Vec::new();
    let mut cruising = false;
    for _ in 0..100 {
        if !cruising && seen.last().is_some_and(|x: &Sample| x.mph >= 50.0) {
            routine(&mut s, "throttle 12\n");
            cruising = true;
        }
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        seen.push(sample(&mut s));
    }
    let mut gears: Vec<u8> = seen.iter().map(|x| x.gear).collect();
    gears.dedup();
    assert_eq!(gears, [0x02, 0x04, 0x06, 0x08], "commanded gears");
    // The plant is in the commanded gear once a second has passed since the command.
    for w in seen.windows(2) {
        if w[0].gear == w[1].gear {
            assert_eq!(w[1].range, (w[1].gear / 2).to_string(), "the plant follows the solenoids at {} mph", w[1].mph);
        }
    }
    // EXIT's own turbine and road speed readings give the box's ratio steps: in each gear held
    // for a second the turbine per mph is the gear's ratio times one constant (the axle and the
    // tyre), so 2nd over 3rd is 1.474 and 3rd over 4th 1 / 0.75.
    let per_mph = |g: u8| {
        let v: Vec<f64> = seen.windows(2).filter(|w| w[0].gear == g && w[1].gear == g && w[1].mph > 5.0).map(|w| w[1].tss / w[1].vss).collect();
        assert!(!v.is_empty(), "gear code {g} held");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let (second, third, fourth) = (per_mph(4), per_mph(6), per_mph(8));
    assert!((second / third / 1.474 - 1.0).abs() < 0.05, "2nd / 3rd {:.3}", second / third);
    assert!((third / fourth * 0.75 - 1.0).abs() < 0.05, "3rd / 4th {:.3}", third / fourth);
    for x in seen.iter().filter(|x| x.mph > 10.0) {
        assert!((x.tss / x.turbine - 1.0).abs() < 0.03, "TSS {:.0} against the turbine's {:.0} at {:.0} mph", x.tss, x.turbine, x.mph);
    }
    // The filtered road speed lags a hard acceleration (about 7 % at 13 mph a second after the
    // pull starts), so it is read once the car gathers speed more slowly.
    for x in seen.iter().filter(|x| x.mph > 25.0) {
        assert!((x.vss / x.mph - 1.0).abs() < 0.03, "VSS {:.1} against {:.1} mph", x.vss, x.mph);
    }
    // In the light cruise every read is on the car's speed, the seconds the converter clutch
    // slips too. Before 2026-12-01 the word stepped up 1-4 % for a single read there: the
    // emulator's HSI stored HSI5's level in every capture, so a turbine edge inside the road
    // speed pulse counted as a pulse. The 8065 stores a rising-edge channel's 1 only in the
    // capture of its own rise (HWREF 6-5.8.2, Table 6-9; EXIT sets HSI5 rising-edge, 0x1A = 0x20
    // at 8:22E9), so EXIT counts one pulse a rise (README section 12, 1:616E-1:61A2).
    let cruise: Vec<&Sample> = seen.iter().skip_while(|x| x.mph < 50.0).skip(1).collect();
    assert!(cruise.len() > 60, "{} cruise seconds", cruise.len());
    for x in cruise {
        assert!((x.vss / x.mph - 1.0).abs() < 0.01, "VSS {:.2} against {:.2} mph (lock {:.2})", x.vss, x.mph, x.lock);
    }
    // Locked in 4th at light throttle: EXIT's duty high, the clutch applied, no slip.
    let last = seen.last().unwrap();
    assert_eq!(last.gear, 0x08);
    assert!(last.duty >= 0x6000 && last.lock > 0.9, "duty 0x{:04X}, lock {:.2}", last.duty, last.lock);
    assert!(last.slip.abs() < 10.0, "slip {} rpm", last.slip);
    // Three seconds more of the cruise read every 1 ms. EXIT drops its LSO A solenoid bits for
    // about 1 ms a few times a second: its solenoid output routine clears them under DI at
    // 8:BFBB, calls 8:DC89, which enables interrupts at 8:DCB0, and the 1 ms interrupt 1:61B2
    // writes the cleared shadow R61 to LSO A at 1:6423 (r-transmission.md section 12). The
    // gear byte stays 4th, and so does the box: its solenoid valve does not follow a 1 ms
    // dropout (the A4LDE file's solenoid `response`).
    let mut drops = 0;
    for ms in 0..3000 {
        s.execute(Command::Run(RunLength::Seconds(0.001))).unwrap();
        let lso_a = s.cpu().unwrap().bus.x65.as_ref().unwrap().lso_exp[0];
        drops += usize::from(lso_a & SS3_BIT == 0);
        assert_eq!(byte(&s, GEAR), 0x08, "commanded 4th at {ms} ms");
        let range = s.engine().unwrap().gearbox.as_ref().unwrap().range.name();
        assert_eq!(range, "4", "the box in 4th at {ms} ms (LSO A 0x{lso_a:02X})");
    }
    assert!(drops > 0, "the module drops SS3's line in 3 s of 4th");
    no_gearbox_code(&s);
}

/// In 1 EXIT commands 1st (code 2) with the coast clutch (A and D, its table's manual row), and
/// the plant is in 1st.
#[test]
fn exit_takes_first_in_manual_1() {
    let Some(mut s) = exit() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nbrake 100\nlever 1\nwait 3\n");
    assert_eq!(byte(&s, GEAR), 0x02);
    let gb = s.engine().unwrap().gearbox.as_ref().unwrap();
    assert_eq!(gb.range.name(), "1");
    assert_eq!(gb.solenoids[..4], [true, false, false, true], "A and D");
    no_gearbox_code(&s);
}

/// The oil temperature EXIT reads through its own thermistor curve (0x1434, 1/8 degF) follows the
/// plant's fluid within 3 K, warm and cold, through the ledger's 19.2 k / 220 k network and the
/// transmission file's thermistor table.
#[test]
fn exit_reads_its_oil_temperature() {
    let Some(mut s) = exit() else { return };
    for c in [88.0, 20.0, -15.0] {
        routine(&mut s, &format!("engine-temp {c}\nwait 2\n"));
        let plant = s.engine().unwrap().gearbox.as_ref().unwrap().tft_c;
        let read_c = (f64::from(word(&s, TOT) as i16) / 8.0 - 32.0) / 1.8;
        assert!((read_c - plant).abs() < 3.0, "{c} C: EXIT reads {read_c:.1} C for {plant:.1} C");
    }
}

/// The ledger's new keys are checked: a monitor needs an expander or port input and an output
/// signal, with levels 0 or 1; the road speed pulse is 1-10000 us.
#[test]
fn exits_monitor_and_pulse_keys_are_checked() {
    let held = common::library().by_key(KEY.parse().unwrap()).expect("EXIT's ledger");
    let text = std::fs::read_to_string(&held.source).unwrap();
    let sig = std::fs::read(std::path::Path::new(&held.source).with_file_name("code.sig")).unwrap();
    let parse = |t: &str| eec_emu::ledger::StrategyLedger::parse(t, &held.source, &sig);
    let l = parse(&text).expect("the ledger loads");
    let e = l.profile.engine.as_ref().expect("engine profile");
    // The five gearbox lines and, since 2026-12-01, the pump relay and feed, the purge valve and
    // the four HEGO heater lines.
    assert_eq!(e.inputs.monitors.len(), 12);
    // The road speed is the sensor's square wave (the HSI's rising-edge mode counts it); the
    // pulse key is checked on a copy that gives it.
    assert_eq!(e.vss_pulse_us, None);
    let pulse = |v: &str| format!("\nvss_pulse_us   = {{ v = {v}, label = \"INFERENCE\", src = \"a test\" }}\npips_per_rev   = ");
    let with_pulse = text.replacen("\npips_per_rev   = ", &pulse("1"), 1);
    assert_eq!(parse(&with_pulse).expect("a 1 us pulse loads").profile.engine.unwrap().vss_pulse_us, Some(1.0));
    for (from, to, field) in [
        (r#"["ss1_monitor", "ss1", 0, 0]"#, r#"["ss1_monitor", "ss1", 2, 0]"#.to_string(), "plant.inputs.monitors"),
        (r#"["ss1_monitor", "ss1", 0, 0]"#, r#"["range", "ss1", 0, 0]"#.to_string(), "plant.inputs.monitors"),
        (r#"["ss1_monitor", "ss1", 0, 0]"#, r#"["ss1_monitor", "range", 0, 0]"#.to_string(), "plant.inputs.monitors"),
        ("\npips_per_rev   = ", pulse("0"), "plant.vss_pulse_us"),
    ] {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        let r = parse(&text.replacen(from, &to, 1)).err().unwrap_or_else(|| panic!("{to}: loaded"));
        assert!(r.problems.iter().any(|p| p.field == field), "{to}: {r}");
    }
}

/// EXIT in a car with no automatic (the Scorpio converted to the MT-75 manual, the vehicle file
/// of the RUTH-on-BOB swap): its solenoid drivers have no coils on them, so each monitor line
/// rests at the open-circuit level its off-state check rejects. With no range sensor A/D 10 rests
/// at 512 counts, which EXIT reads as D, and standing in D it holds A and B on (2nd), so it
/// checks C, D and the converter clutch off and records their codes: P0760, P1754 (D's code in
/// this calibration, 8:C1DC, record 0x0A06) and P0743. The engine still starts and idles.
#[test]
fn exit_in_a_manual_car_finds_no_solenoids() {
    let Some(rom) = common::required(IMAGE) else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::PlantFiles { engine: None, vehicle: Some("ford-scorpio-24v-mt75-1995".into()) }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert!(s.engine().unwrap().gearbox.is_none(), "a manual car");
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n");
    let rpm = s.engine().unwrap().state.rpm;
    assert!((600.0..1500.0).contains(&rpm), "idling: {rpm} rpm");
    let set = codes_set(&s);
    for code in ["P0760", "P1754", "P0743"] {
        assert!(set.iter().any(|c| c == code), "{code} in {set:?}");
    }
}

/// The owner's experiment: EXIT with its gearbox connector unplugged, on its own automatic
/// (research/05-hardware-io/abar0-definition/r-transmission.md section 11). A record of what the
/// module does, not a target: it starts and idles as plugged in, and no fuel, spark or idle
/// change is made, but it finds every solenoid's driver line open and the turbine speed gone and
/// stores those codes; with every solenoid off the box sits in its all-off failsafe, 3rd, so in D
/// it never leaves 3rd. Since 2026-12-01 the ledger gives the gearbox's analogue lines their
/// open-wire levels (`[signals]`: the range sensor and the oil temperature pulled up, the EPC
/// monitor reading its divider's low leg), so the connector pulled also opens them: EXIT records
/// P0708 (range out of its windows), P0713 (oil temperature) and P1747 (the EPC line below what its
/// command expects), and with the EPC failed (Rdc bit 4) it cuts every other injection while the
/// input torque is above 1:413E (trace/p15.md: its own torque protection), so the car is slower
/// than plugged in.
#[test]
fn exit_with_its_gearbox_unplugged_stores_the_solenoids_and_holds_3rd() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, "fault gearbox-unplugged on\nambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 60\n");
    let st = s.engine().unwrap();
    assert!((600.0..1100.0).contains(&st.state.rpm), "it idles: {} rpm", st.state.rpm);
    let set = codes_set(&s);
    for code in ["P0743", "P0755", "P0760", "P1754"] {
        assert!(set.iter().any(|c| c == code), "{code} in {set:?}");
    }
    routine(&mut s, "fault gearbox-unplugged on\nlever D\nwait 2\nthrottle 30 over 1\nwait 40\n");
    let gb = s.engine().unwrap().gearbox.as_ref().unwrap();
    assert_eq!(gb.ratio, 1.0, "3rd, the all-off failsafe, at {} mph", s.engine().unwrap().state.mph);
    assert!(s.engine().unwrap().state.mph > 20.0, "it drives in 3rd: {} mph", s.engine().unwrap().state.mph);
    assert!(byte(&s, 0x00DC) & 0x10 != 0, "the EPC failed (Rdc bit 4)");
    let set = codes_set(&s);
    // P0715 (no turbine speed) is tested only in a drive range (0x00E4 bit 0, trace/p03.md), which
    // a range input out of its windows does not give.
    for code in ["P0743", "P0750", "P0755", "P0760", "P1754", "P0708", "P0713", "P1747"] {
        assert!(set.iter().any(|c| c == code), "{code} in {set:?}");
    }
}
