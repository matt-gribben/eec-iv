//! EEC-V build plan V4b (V4.1): an EEC-V image on an engine profile. FTE1 (CDAN4-1ade4466, a
//! 1997 Thunderbird / Cougar 4.6 V8) runs on the engine plant from its own outputs; on the dyno
//! its fired spark equals the spark it commands, and a poke of its base spark table (bank 1) moves
//! the fired spark by the poked amount. Addresses are FTE1's (test data, from
//! research/05-hardware-io/boards/eec-v/rom-evidence-v4r.md section 7).
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};

const FTE1: &str = "CDAN4-1ade4466/roms/FTE1.BIN";

fn fte1() -> Option<Session> {
    let rom = common::required(FTE1)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "FTE1.BIN".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn word(s: &Session, a: u16) -> i16 {
    s.cpu().unwrap().bus.peek16(a) as i16
}

/// The SAW decode's offset: FTE1 writes 1540 - 25.6 us per degree where EDIS reads 1536, so the
/// fired advance sits 4 / 25.6 = 0.156 degree below the commanded one (rom-evidence-v4r.md §7;
/// plan delta 85, as RUTH).
const DECODE_OFFSET: f64 = 4.0 / 25.6;

/// FTE1 warm on the dyno at `rpm` with the throttle at `throttle` percent, 7 s after its start.
fn on_the_dyno(rpm: f64, throttle: f64) -> Option<Session> {
    on_the_rollers(rpm, throttle, 0.0)
}

/// [`on_the_dyno`] with the rollers turning at `mph` (`rollers`): the road speed's air through
/// the radiator, as a chassis dyno's fan gives it.
fn on_the_rollers(rpm: f64, throttle: f64, mph: f64) -> Option<Session> {
    let mut s = fte1()?;
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let info = s.execute(Command::Info).unwrap();
    assert_eq!(info.get("pats").and_then(|p| p.get("route")), Some(&Value::Null), "FTE1 has PATS switched off in its own bytes: no route");
    // In drive, as a car on a dyno (FTE1's spark has its own terms in P and N).
    let rollers = if mph > 0.0 { format!("rollers {mph}\n") } else { String::new() };
    let text = format!("ambient 20\nwarmup 1\nengine-temp 88\nlever OD\nhold {rpm}\n{rollers}start\nwait 3\nthrottle {throttle}\nwait 4\n");
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    Some(s)
}

/// (commanded, fired) advance, degrees BTDC, and the spark term code [0x13CD].
fn spark(s: &mut Session) -> (f64, f64, u8) {
    let st = s.execute(Command::Engine(Default::default())).unwrap();
    let ign = st.get("ignition").unwrap();
    assert_eq!(ign.get("synced"), Some(&Value::Bool(true)), "{ign:?}");
    assert_eq!(ign.get("los"), Some(&Value::Bool(false)), "{ign:?}");
    let fired = ign.get("fired_adv").and_then(Value::as_f64).expect("a firing");
    (word(s, 0x138A) as f64 / 4.0, fired, s.cpu().unwrap().bus.peek8(0x13CD))
}

/// V4.1 P1: across a dyno sweep (2000-4000 rpm, above the multi-spark band, closed to wide-open
/// throttle) FTE1's fired advance equals the advance it commands (word 0x138A, the SAW encoder's)
/// within 0.4 degree after the decode offset, whichever spark term wins.
#[test]
fn fte1_fires_the_spark_it_commands() {
    let mut terms = std::collections::BTreeSet::new();
    for (rpm, throttle) in [(2000.0, 0.0), (2500.0, 10.0), (3000.0, 40.0), (3500.0, 60.0), (2500.0, 100.0), (4000.0, 30.0)] {
        let Some(mut s) = on_the_dyno(rpm, throttle) else { return };
        let (cmd, fired, term) = spark(&mut s);
        assert!((fired - (cmd - DECODE_OFFSET)).abs() <= 0.4, "{rpm} rpm {throttle} %: commanded {cmd}, fired {fired}");
        terms.insert(term);
    }
    assert!(terms.contains(&2), "the base table wins somewhere in the sweep: {terms:?}");
}

/// V4.1 P2: at 3000 rpm and 60 % throttle FTE1's spark comes from its base table (1:3B6D, 11 x 9
/// signed bytes, 0.5 degree; term code 2), which the session's lookup records show in data bank
/// 1 with 11 columns. The table is made flat (every cell the same, so the operating point's drift
/// across cells does not enter) at 32 counts, then 36, then 32 again, each a calibration edit in
/// bank 1 held 3 s, as a tuner would: the commanded and the fired advance at 36 stand 2 degrees
/// above the mean of the two at 32.
///
/// The bracket is read at steady state, as a dyno operator reads a spark point: the rollers at
/// 100 mph (the radiator's air, so the thermostat holds the coolant) and 180 s after the routine,
/// so the intake air has come down from the hot soak `engine-temp 88` gives it. The strategy's
/// coolant adder (1:3BD0 x fn 1:3B51 of R79) and air adder (1:3BEE x fn 1:3B5F of R7A, nothing
/// below R7A 65) then stand still, and the module's R79 and R7A read the same at the first and
/// the last sample (fte1-plant-regressions-v4r.md section 3: read 7 s after a hot start at
/// 0 mph, the coolant rose and the air fell through the bracket and moved those adders in
/// quarter-degree steps; the tolerance had been raised to 0.35 for it, back to 0.3).
#[test]
fn fte1_spark_follows_its_base_table() {
    // 60 %: with the MAF read in FTE1's own unit (fte1-fuel-v4r.md) its load at 40 % is lower
    // than when the plant fed it 1.43 x its air, and another term wins there.
    let Some(mut s) = on_the_rollers(3000.0, 60.0, 100.0) else { return };
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(180.0))).unwrap();
    let temps = |s: &Session| {
        let b = &s.cpu().unwrap().bus;
        (b.peek8(0x79), b.peek8(0x7A))
    };
    let settled = temps(&s);
    let (_, _, term) = spark(&mut s);
    assert!(term == 2 || term == 12, "the base table wins: term {term}");
    let seen = s.cursor().unwrap().tables();
    let t = seen.iter().find(|(a, h)| *a == 0x3B6D && h.bank == Some(1)).map(|(_, h)| *h).expect("1:3B6D looked up");
    assert_eq!(t.ncols, 11);
    let at = eec_emu::addr::Addr::banked(1, 0x3B6D);
    let flat = |s: &mut Session, counts: u8| {
        s.execute(Command::PokeCal { addr: at, bytes: vec![counts; 99] }).unwrap();
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(2.0))).unwrap();
        let (mut cmd, mut fired) = (0.0, 0.0);
        for _ in 0..5 {
            s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.2))).unwrap();
            let (c, f, term) = spark(s);
            assert!(term == 2 || term == 12, "the flat table still wins: term {term}");
            (cmd, fired) = (cmd + c / 5.0, fired + f / 5.0);
        }
        (cmd, fired)
    };
    let (cmd0, fired0) = flat(&mut s, 32);
    let (cmd1, fired1) = flat(&mut s, 36);
    let (cmd2, fired2) = flat(&mut s, 32);
    let (dc, df) = (cmd1 - (cmd0 + cmd2) / 2.0, fired1 - (fired0 + fired2) / 2.0);
    assert_eq!(temps(&s), settled, "the module's coolant and air bytes (R79, R7A) held through the bracket");
    // 0.3: one 0.25 degree step of the commanded word for a term sitting on a cell edge.
    assert!((dc - 2.0).abs() <= 0.3, "commanded {cmd0} -> {cmd1} -> {cmd2}: {dc}");
    assert!((df - 2.0).abs() <= 0.4, "fired {fired0} -> {fired1} -> {fired2}: {df}");
}




/// EEC-V V4c: the plant's cam signal on FTE1's HSI6 (`[plant] driven_hsi` names `cid`) reaches its
/// handler (1:707B): with the cam running its flag Rc5 bit 5 (set on the cam edge at 1:70C9;
/// that it means "cam seen" is INFERENCE; R8D, set beside it, is also a byte of the PIP period
/// word, so it is not read) stays set; with the `cam_open` fault it clears, and the strategy keeps firing the spark it commands on its own
/// fallback (one pulse per PIP needs no cam).
#[test]
fn the_cam_reaches_fte1_and_its_fallback_runs_without_it() {
    let Some(mut s) = on_the_dyno(2400.0, 10.0) else { return };
    let flags = |s: &Session| s.cpu().unwrap().bus.peek8(0xC5) >> 5 & 1;
    for _ in 0..4 {
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.37))).unwrap();
        assert_eq!(flags(&s), 1, "the cam seen");
    }
    let r = s.execute(Command::Engine(eec_emu::session::EngineSettings { cam_open: Some(true), ..Default::default() })).unwrap();
    assert_eq!(r.get("cam_open"), Some(&Value::Bool(true)));
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(1.0))).unwrap();
    for _ in 0..4 {
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.37))).unwrap();
        assert_eq!(flags(&s), 0, "no cam");
        let (cmd, fired, _) = spark(&mut s);
        assert!((fired - (cmd - DECODE_OFFSET)).abs() <= 0.4, "commanded {cmd}, fired {fired} with the cam open");
    }
}

/// EEC-V V4c: the cam fault is refused where the plant drives no cam (GUFB: `driven_hsi` has no
/// `cid`), by the session and by a routine step.
#[test]
fn cam_open_needs_a_cam() {
    let Some(rom) = common::required("GUFB/roms/A9L.bin") else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let e = s.execute(Command::Engine(eec_emu::session::EngineSettings { cam_open: Some(true), ..Default::default() })).unwrap_err();
    assert!(e.contains("cam_open: this strategy's engine has no cam signal"), "{e}");
    let run = s.execute(Command::Routine { source: RoutineSource::Text("fault cam-open on\n".into()), max_seconds: Some(5.0) }).unwrap();
    assert_eq!(run.get("failed").and_then(Value::as_f64), Some(1.0), "{run:?}");
    let log = format!("{run:?}");
    assert!(log.contains("fault cam-open: this strategy's engine has no cam signal"), "{log}");
}

/// EEC-V V4c: the plant drives FTE1's cam once per engine cycle: at 2400 rpm (20 cycles a
/// second) HSI6 rises 20 times in a second, sampled every millisecond (each level lasts one
/// revolution, 25 ms).
#[test]
fn cam_pulse_once_per_cycle() {
    let Some(mut s) = on_the_dyno(2400.0, 10.0) else { return };
    let mut rises = 0;
    let mut last = s.cpu().unwrap().bus.periph.hsi_pins() >> 6 & 1;
    for _ in 0..1000 {
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.001))).unwrap();
        let now = s.cpu().unwrap().bus.periph.hsi_pins() >> 6 & 1;
        rises += (last == 0 && now == 1) as u32;
        last = now;
    }
    assert!((19..=21).contains(&rises), "{rises} cam rises in a second at 2400 rpm");
}

/// V4e: the DUCE's PWM reaches the plant on an 8065. FTE1 writes its DCO periods into the 8065's
/// DUCE window (0x0F40: DCO0's period 0x0682 - 1 from 8:FB38, fte1-engine-profile.md line 145),
/// and a DCO0 pin reads that window's width over its period; a word written where an 8061 keeps
/// its DUCE (0x0940) does not move it. FTE1's idle air is its device channel (fte1-idle-air-v4r.md),
/// which the plant reads outside HLOS.
#[test]
fn duce_pwm_reaches_the_plant() {
    // On the dyno at 800 rpm, so the PIP keeps coming whatever the idle loop does.
    let Some(mut s) = on_the_dyno(800.0, 0.0) else { return };
    let bus = |s: &Session, a: u16| s.cpu().unwrap().bus.peek16(a);
    assert_eq!(bus(&s, 0x0F40), 0x0681, "the ROM wrote DCO0's period into the 8065 window");
    let regs = |s: &Session| f64::from(bus(s, 0x0F42)) / (f64::from(bus(s, 0x0F40)) + 1.0);
    let duty = |s: &Session| eec_emu::ledger::Pin::duce_duty(&s.cpu().unwrap().bus, 0);
    assert!((duty(&s) - regs(&s)).abs() < 1e-9, "the pin reads the 0x0F40 window: {} against {}", duty(&s), regs(&s));
    let before = duty(&s);
    s.execute(Command::WriteRam { addr: 0x0942, bytes: vec![0x34, 0x12] }).unwrap();
    assert_eq!(duty(&s), before, "the 8061's address is plain RAM here");
    // Outside HLOS the plant's idle air is the device channel FTE1 writes (its isc signal); the
    // DUCE's idle-air path is shown by `stopping_the_hlos_writes_enters_hlos` (idle air at the
    // HLOS ISC ratio, about 97 %, through isc_hlos).
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.3))).unwrap();
    let dev = eec_emu::ledger::Pin::device_duty(&s.cpu().unwrap().bus, 0x0C82, 8);
    assert!((s.engine().unwrap().out.isc_duty - dev).abs() < 0.02, "{} against {dev}", s.engine().unwrap().out.isc_duty);
    assert!(!s.cpu().unwrap().bus.duce().unwrap().hlos_active());
}

/// V4.3 (D15): with the HLOS count writes stopped FTE1's DUCE runs out (0x29AB cycles, about
/// 32 ms at 6 MHz) and enters HLOS: the plant's injectors take the DUCE's HLOS pulse (its width
/// register, 0x0BB8 DUCE cycles = 9.0 ms) from the PIP and its idle air the HLOS ISC registers.
/// The engine itself is not asserted on (the pulse is the DUCE's, and which injectors it drives
/// is INFERENCE).
#[test]
fn stopping_the_hlos_writes_enters_hlos() {
    // On the dyno at 800 rpm, so the PIP keeps coming whatever HLOS does to fuel and air.
    let Some(mut s) = on_the_dyno(800.0, 0.0) else { return };
    assert_eq!(s.hlos(), Some((false, false)));
    s.execute(Command::StopHlosWrites { on: true }).unwrap();
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.2))).unwrap();
    assert_eq!(s.hlos(), Some((true, true)), "the countdown ran out");
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.8))).unwrap();
    let (width, isc) = {
        let d = s.cpu().unwrap().bus.duce().unwrap();
        (d.hlos_inj_states() as f64 / s.cpu().unwrap().states_per_second() as f64 * 1e3, d.dco_duty(0))
    };
    assert!((width - 9.0).abs() < 0.01, "FTE1's HLOS injector width 0x0BB8 cycles: {width} ms");
    let e = s.engine().unwrap();
    assert!(!e.out.inj_pw_ms.is_empty());
    for pw in &e.out.inj_pw_ms {
        assert!((pw - width).abs() < 0.05, "every injector takes the HLOS pulse: {:?} against {width}", e.out.inj_pw_ms);
    }
    assert!(isc > 0.9 && (e.out.isc_duty - isc).abs() < 0.05, "idle air at the HLOS ISC ratio {isc}: {}", e.out.isc_duty);
    // A reset leaves HLOS; the fault stays, so it is entered again, and the HLOS pulses start
    // again on the new machine's clock (Fable's V4e review: none came while the old clock's
    // pulse was pending).
    s.execute(Command::Reset).unwrap();
    assert_eq!(s.hlos(), Some((false, true)));
    // Cranked for a while (HLOS fuel floods the start, so the engine is not waited for).
    let pulses = s.engine().unwrap().out.inj_pulses;
    let run = s.execute(Command::Routine { source: RoutineSource::Text("key start for 2\n".into()), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    assert_eq!(s.hlos(), Some((true, true)), "entered again");
    let e = s.engine().unwrap();
    assert!(e.out.inj_pulses > pulses, "HLOS pulses after the reset");
    assert!(e.out.inj_pw_ms.iter().all(|pw| (pw - width).abs() < 0.05), "{:?}", e.out.inj_pw_ms);
}

/// A library of FTE1's ledger passed through `edit`, in a temporary folder removed when the guard
/// drops (a panic included).
struct EditedLibrary(std::path::PathBuf);

impl Drop for EditedLibrary {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn fte1_edited(tag: &str, edit: impl Fn(&str) -> String) -> (EditedLibrary, std::sync::Arc<eec_emu::ledger::Registry>) {
    let dir = std::env::temp_dir().join(format!("eec-v4g-{tag}-{}-{:?}", std::process::id(), std::thread::current().id()));
    let guard = EditedLibrary(dir.clone());
    std::fs::remove_dir_all(&dir).ok();
    let folder = dir.join("CDAN4-1ade4466");
    std::fs::create_dir_all(&folder).unwrap();
    let text = std::fs::read_to_string(common::corpus().join("CDAN4-1ade4466/ledger.toml")).unwrap();
    let edited = edit(&text);
    assert_ne!(edited, text, "the edit changes the ledger");
    std::fs::write(folder.join("ledger.toml"), edited).unwrap();
    std::fs::copy(common::corpus().join("CDAN4-1ade4466/code.sig"), folder.join("code.sig")).unwrap();
    let reg = eec_emu::ledger::Registry::load_dir(&dir).unwrap_or_else(|r| panic!("{r:?}"));
    (guard, reg)
}

/// The codes FTE1 has set (pending or stored: a record's state bits or its stored bit), by its own
/// table (records 0x0900 + 2n, table 1:5942; research/05-hardware-io/boards/eec-v/stored-codes-v4r.md).
fn fte1_codes_set(s: &Session) -> Vec<String> {
    let bus = &s.cpu().unwrap().bus;
    (0..184u16)
        .filter(|i| bus.peek8(0x0900 + 2 * i) & 0x2F != 0)
        .filter_map(|i| {
            let at = eec_emu::addr::Addr::banked(1, 0x5942 + 2 * i);
            eec_emu::ledger::CodeFormat::Obd2.code(u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))]))
        })
        .collect()
}

/// V4g: with its extra inputs in range (since the held-inputs and start-and-pump traces,
/// fte1-held-inputs-v4r.md and fte1-start-and-pump-v4r.md: the fluid temperature and the EPC
/// monitor driven through [plant.transmission], the purge flow sensor from the vehicle's purge,
/// the pump monitor bit following the pump output through [bench] fpm_follows; the DPFE through
/// the evp role), FTE1 sets none of the codes its own table gives for them over 60 s on the dyno
/// (fte1-extra-inputs-v4r.md). Without them (the pressure sense keys, the purge sensor's drive
/// and the pump monitor taken out) it sets P0231, P1747 and P1444.
#[test]
fn extra_inputs_in_range() {
    let Some(mut s) = on_the_dyno(2000.0, 15.0) else { return };
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(60.0))).unwrap();
    let set = fte1_codes_set(&s);
    for code in ["P0231", "P0232", "P1747", "P1270", "P1444", "P1445", "P0707", "P0708", "P0712", "P0713", "P1400", "P1401"] {
        assert!(!set.contains(&code.to_string()), "{code} set: {set:?}");
    }
    let bus = &s.cpu().unwrap().bus;
    assert!((0x0780..0xFC80).contains(&bus.peek16(0x01C4)), "purge flow word 0x{:04X}", bus.peek16(0x01C4));
    assert_eq!(bus.input_port(0x0F30) & 1, 1, "the pump monitor bit while running (the port the window answers from)");
    // The held bit goes with the plant (Fable's V4g review: it read 1 with the pump off).
    s.execute(Command::Plant(PlantKind::None)).unwrap();
    assert!(s.cpu().unwrap().bus.input_ports.iter().all(|p| p.0 != 0x0F30), "{:?}", s.cpu().unwrap().bus.input_ports);

    // The control: FTE1's ledger with its held lists and its pressure sense taken out, in a
    // library of its own.
    let (_lib, reg) = fte1_edited("held", |t| {
        // The pump monitor no longer following the pump ([bench] fpm and fpm_follows).
        let t: String = t
            .lines()
            .filter(|l| !l.starts_with("held ") && !l.starts_with("held_running ") && !l.starts_with("pressure_") && !l.starts_with("fpm_follows") && !l.starts_with("fpm            ="))
            .map(|l| format!("{l}\n"))
            .collect();
        // The purge flow sensor no longer driven (the plant drives it from the purge since the
        // held-inputs trace).
        t.replace("\"epc_monitor\", \"purge_flow\", ", "\"epc_monitor\", ")
    });
    let mut c = Session::with_registry(reg);
    c.execute(Command::Load { path: "FTE1.BIN".into(), image: common::required(FTE1).unwrap(), layout: None }).unwrap();
    c.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let run = c.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nhold 2000\nstart\nwait 3\nthrottle 15\nwait 4\n".into()), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    c.execute(Command::Run(eec_emu::session::RunLength::Seconds(60.0))).unwrap();
    let without = fte1_codes_set(&c);
    for code in ["P0231", "P1747", "P1444"] {
        assert!(without.contains(&code.to_string()), "{code} without the held inputs: {without:?}");
    }
}

/// V4g: the downstream sensors' model (`signal.ego3`/`ego4` and `ego_post_tau_s`) on FTE1: after
/// the catalyst's lag the post-catalyst λ follows the exhaust λ with a smaller swing, and the
/// converter channels carry the sensors' volts. Since FTE1's own HEGO network
/// (research/05-hardware-io/boards/eec-v/fte1-hego-network-v4r.md) its loop closes, so its ledger
/// declares them.
#[test]
fn downstream_sensors_follow_the_catalyst() {
    let Some(mut s) = fte1() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let run = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nhold 2000\nstart\nwait 3\nthrottle 15\nwait 4\n".into()), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    // The window is the closed-loop limit cycle, read as a datalogger would: from 4 s after the
    // module's open-loop source bytes 0x13E6 and 0x13E7 (fte1-cold-start-v4r.md section 1.3)
    // read 0, and they stay 0 through it. FTE1 closes its loop on the 27th whole-second tick of
    // R7C after it leaves crank (8:500D, 8:30B1 at 1:25A8; fte1-plant-regressions-v4r.md section
    // 1.2), so a fixed 10 s wait straddled the closing: it read the loop's first 0.44 s on the
    // old plant (exhaust swing 0.019) and open-loop drift when the catch came later (0.004).
    let open = |s: &Session| {
        let b = &s.cpu().unwrap().bus;
        b.peek8(0x13E6) | b.peek8(0x13E7) != 0
    };
    let mut waited = 0.0;
    while open(&s) {
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.25))).unwrap();
        waited += 0.25;
        assert!(waited <= 40.0, "the loop closes within 40 s of the routine");
    }
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(4.0))).unwrap();
    // The catalyst's lag: over 10 s of closed loop the post-catalyst λ swings less than the
    // exhaust's.
    let (mut exh_range, mut post_range) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for _ in 0..200 {
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.05))).unwrap();
        assert!(!open(&s), "closed loop through the window");
        let st = &s.engine().unwrap().state;
        let (x, p) = (st.lambda_exh[0], st.lambda_post[0]);
        exh_range = (exh_range.0.min(x), exh_range.1.max(x));
        post_range = (post_range.0.min(p), post_range.1.max(p));
    }
    let (exh_swing, post_swing) = (exh_range.1 - exh_range.0, post_range.1 - post_range.0);
    assert!(exh_swing > 0.0 && post_swing < 0.5 * exh_swing, "post swing {post_swing} against the exhaust's {exh_swing}");
    let e = s.engine().unwrap();
    let (exh, post) = (e.state.lambda_exh.mean(), e.state.lambda_post.mean());
    assert!(post > 0.5 && (post - exh).abs() < 0.1, "post {post} against the exhaust {exh}");
    for v in e.state.ego_post_v.iter() {
        assert!((0.04..0.9).contains(v), "a hot sensor's volts: {v}");
    }
    // The plant wrote the converter channels (the strategy's own copy goes through its bit-5
    // conversion, so only the raw channel is checked).
    let x = s.cpu().unwrap().bus.x65.as_deref().unwrap();
    assert!(x.converter[4] != 0 && x.converter[5] != 0, "{:04X} {:04X}", x.converter[4], x.converter[5]);
}

/// FTE1's own HEGO network (`ego_inverted = false`, zero 0, 39285 counts per volt, the word a
/// 10-bit reading x 64: fte1-hego-network-v4r.md): on the dyno at 2000 rpm and 15 % throttle the
/// strategy closes its loop about λ 1 and, with its downstream sensors, sets no fuel or sensor
/// code over 3 minutes (P1000, its monitors not yet run, only). Before, RUTH's borrowed network
/// gave a bit 5 the strategy reads as a sign, and it sat at λ 0.92 (or went rich with the rear
/// sensors: P0172/P0175).
#[test]
fn fte1_closes_its_loop_on_its_own_network() {
    let Some(mut s) = on_the_dyno(2000.0, 15.0) else { return };
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(60.0))).unwrap();
    let mut lam = Vec::new();
    for _ in 0..60 {
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(2.0))).unwrap();
        lam.push(s.engine().unwrap().state.lambda_exh.mean());
    }
    let mean = lam.iter().sum::<f64>() / lam.len() as f64;
    assert!((0.97..1.03).contains(&mean), "closed loop about λ 1: {mean} ({lam:?})");
    let set = fte1_codes_set(&s);
    assert_eq!(set, ["P1000"], "{set:?}");
    // The converter words carry a 10-bit reading x 64: bit 5, a sign to FTE1, stays clear.
    let x = s.cpu().unwrap().bus.x65.as_deref().unwrap();
    for ch in [2, 3, 4, 5] {
        assert_eq!(x.converter[ch] % 64, 0, "ext {ch}: 0x{:04X}", x.converter[ch]);
    }
}


/// FTE1 fuel trace (research/05-hardware-io/boards/eec-v/fte1-fuel-v4r.md): with its MAF read in
/// its own unit, its injector offset and two-slope injector, and its adaptive fuel tables given
/// battery-connect content, the λ the plant delivers follows the λ FTE1 commands (LAMBSE, word
/// 0x044E bank 1 = 0x1322 plus bias, 0x8000 = 1.0) at part throttle, where it ran about 1.3 lean.
#[test]
fn fte1_delivers_the_lambda_it_commands() {
    for (rpm, throttle) in [(3000.0, 30.0), (1300.0, 25.0), (2500.0, 50.0)] {
        let Some(mut s) = on_the_dyno(rpm, throttle) else { return };
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(5.0))).unwrap();
        let cmd = s.cpu().unwrap().bus.peek16(0x044E) as f64 / 32768.0;
        let got = s.engine().unwrap().state.lambda_exh.bank_or_last(0);
        eprintln!("{rpm} rpm {throttle} %: lambda {got:.3}, commanded {cmd:.3}, torque {:.0} N*m", s.engine().unwrap().state.torque_nm);
        assert!((got / cmd - 1.0).abs() < 0.03, "{rpm} rpm {throttle} %: delivered {got:.3}, commanded {cmd:.3}");
        assert!((0.75..1.1).contains(&got), "{rpm} rpm {throttle} %: lambda {got:.3}");
    }
}

/// Cold-start trace (research/05-hardware-io/boards/eec-v/fte1-cold-start-v4r.md section 3): at
/// -30 C FTE1's crank pulse (about 534 ms) is longer than one turn of the 16-bit timer, so the
/// ROM queues a software timer and closes the injector on a retry that reads the HSO output state
/// at byte 0x18. With the register reading the pins, the injectors close again during the crank
/// (they used to stay open: 0x18 read RAM, 0).
#[test]
fn fte1_closes_a_crank_pulse_longer_than_a_timer_turn() {
    let Some(mut s) = fte1() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let run = |s: &mut Session, text: &str| {
        let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(30.0) }).unwrap();
        assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    };
    run(&mut s, "ambient -30\nwarmup 1\nengine-temp -30\nwait 0.3\nstart\n");
    // Each injector seen open is seen closed later, pin by pin. (Build B4: the check had been
    // that one 20 ms sample read all eight closed at once. Logged every 2 ms from the key, the
    // crank pulse opens all eight together at 0.392 s and closes them together on the retry:
    // at 0.884 s before B4, then 50 ms with all eight closed; at 0.926 s with B4, about 534 ms,
    // then about 2 ms closed before the run pulses, which overlap. `start` returns once the
    // engine runs, inside that pulse, so whether a 20 ms sample landed in the all-closed gap
    // was chance, an instant the module does not decide.)
    let (mut opened, mut closed) = (0u16, 0u16);
    for _ in 0..100 {
        run(&mut s, "wait 0.02\n");
        let pins = s.cpu().unwrap().bus.periph.hso_pins & 0xFF;
        closed |= opened & !pins;
        opened |= pins;
    }
    assert!(opened != 0, "an injector opened in 2 s of cranking at -30 C");
    assert_eq!(closed, opened, "every injector the long crank pulse opened closed again (HSO pins read through 0x18): opened {opened:08b}, closed {closed:08b}");
}

/// What one free key start showed.
struct KeyStart {
    /// The first positive combustion torque, s.
    fired: Option<f64>,
    /// The module leaving crank, s.
    left: Option<f64>,
    /// The lowest speed in the 3 s after it left, rpm.
    low: f64,
    /// The engine running at the end.
    running: bool,
    /// Its speed then, rpm.
    rpm: f64,
}

/// One free key start (the key held until the engine runs) at coolant `t` °C, followed for
/// `secs`. FTE1's crank flag is R9b bit 7 (fte1-start-and-pump-v4r.md section 3: set below 50 rpm,
/// cleared after eight PIPs above 225).
fn fte1_key_start(t: f64, secs: f64) -> Option<KeyStart> {
    let mut s = fte1()?;
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let text = format!("ambient {}\nwarmup 1\nengine-temp {t}\nwait 0.3\n", t.min(20.0));
    s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    let (mut fired, mut left, mut low, mut seen) = (None, None, f64::MAX, false);
    let mut k = 0;
    while (k as f64) * 0.01 < secs {
        k += 1;
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.01))).unwrap();
        let now = k as f64 * 0.01;
        let e = s.engine().unwrap();
        if fired.is_none() && e.combustion_nm() > 0.0 {
            fired = Some(now);
        }
        let cranking = s.cpu().unwrap().bus.peek8(0x9B) & 0x80 != 0;
        seen |= cranking;
        if left.is_none() && seen && !cranking {
            left = Some(now);
        }
        if left.is_some_and(|l| now < l + 3.0) {
            low = low.min(e.state.rpm);
        }
    }
    let e = s.engine().unwrap();
    Some(KeyStart { fired, left, low, running: e.mode() == eec_emu::engine::EngineMode::Run, rpm: e.state.rpm })
}

/// Cold-start plant (fte1-cold-start-v4r.md sections 5.2-5.4 and 7): from the key FTE1 starts on
/// combustion at -30 to 90 °C. The plant's combustion torque is positive before the module leaves
/// crank (it leaves on the engine's own speed, not the starter's), and the engine idles 6 s after
/// the key. At 20 °C the handover to the run fuel (the module's first run pulses land on the film
/// its crank fuel laid) is the tightest moment of the start: the lowest speed in the 3 s after the
/// module leaves crank stays above the plant's stall speed.
#[test]
fn fte1_starts_on_combustion_from_the_key() {
    for t in [-30.0, -20.0, -7.0, 0.0, 20.0, 90.0] {
        let Some(KeyStart { fired, left, low, running, rpm }) = fte1_key_start(t, 6.0) else { return };
        eprintln!("{t} °C: combustion from {fired:?} s, crank left at {left:?} s, lowest {low:.0} rpm after, {rpm:.0} rpm at 6 s");
        let (fired, left) = (fired.expect("combustion"), left.expect("the module leaves crank"));
        assert!(fired < left, "{t} °C: it fired ({fired} s) before the module left crank ({left} s)");
        assert!(running && (600.0..2600.0).contains(&rpm), "{t} °C: idling at 6 s ({rpm:.0} rpm)");
        if t == 20.0 {
            let stall = fte1().map(|mut s| {
                s.execute(Command::Plant(PlantKind::Engine)).unwrap();
                s.engine().unwrap().cfg.stall_rpm
            });
            assert!(stall.is_some_and(|stall| low > stall), "{t} °C: the handover dips to {low:.0} rpm (stall {stall:?})");
        }
    }
}

// ------------------------------------------------------------------------------------- RUTH V5a
// EEC-V build plan V5a (after the RUTH full build): RUTH (ATAFF, 1997 Mondeo 2.5 V6) on its own
// engine. Addresses are RUTH's (test data, from research/05-hardware-io/ataff-definition/
// r2-spark.md and trace-3.md, and r3-ebc-pats.md).

const RUTH: &str = "ATAFF/roms/RUTH.bin";

fn ruth() -> Option<Session> {
    let rom = common::required(RUTH)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

/// RUTH warm on the dyno: held at `rpm` (no hold with `None`: its own idle) with the throttle at
/// `throttle` percent and the rollers at 60 mph (the radiator's air, as a chassis dyno's fan
/// gives it), `settle` seconds after the throttle is set.
fn ruth_on_the_dyno(rpm: Option<f64>, throttle: f64, settle: f64) -> Option<Session> {
    let mut s = ruth()?;
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let hold = rpm.map_or(String::new(), |r| format!("hold {r}\nrollers 60\n"));
    let text = format!("ambient 20\nwarmup 1\nengine-temp 88\n{hold}start\nwait 3\nthrottle {throttle}\nwait {settle}\n");
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(settle + 30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    Some(s)
}

/// RUTH's (commanded, fired) advance, degrees BTDC: the commanded word 0x121E in 1/4 degree
/// (r2-spark.md section 2.1, 0:2F56-0:3048) and the advance the plant's stage fired. Also whether
/// the stage took the SAW as multi-spark.
fn ruth_spark(s: &mut Session) -> (f64, f64, bool) {
    let st = s.execute(Command::Engine(Default::default())).unwrap();
    let ign = st.get("ignition").unwrap();
    assert_eq!(ign.get("synced"), Some(&Value::Bool(true)), "{ign:?}");
    assert_eq!(ign.get("los"), Some(&Value::Bool(false)), "{ign:?}");
    let fired = ign.get("fired_adv").and_then(Value::as_f64).expect("a firing");
    let msd = ign.get("msd").and_then(Value::as_bool).unwrap_or(false);
    (word(s, 0x121E) as f64 / 4.0, fired, msd)
}

/// RUTH's three spark sums, 1/128 degree: the base sum [Rd2+10], the borderline sum [Rd2+14] and
/// the torque term [Rd2+26]; the final spark is the lowest (8:6183-61A9; r2-spark.md section 2.1).
fn ruth_sums(s: &Session) -> (i16, i16, i16) {
    (word(s, 0x0290), word(s, 0x0294), word(s, 0x02A6))
}

/// V5.3 P1: RUTH fires the spark it commands, within 0.4 degree after the decode offset (RUTH's
/// SAW is 1540 - 6.4 us a count, the stage reads 1536: r2-spark.md section 2.2, plan delta 85),
/// across its own idle and a dyno sweep from light load, where the base sum wins, to wide open,
/// where the borderline sum does. At idle it no longer codes multi-spark: RUTH's multi-spark is
/// set while cranking or below 550 rpm and cleared at 1250 (0:30B7-30DB), and a warm start
/// flares past 1250 (about 1370 rpm on the plant), so it ends with the start (INFERENCE: a start
/// aid, as its hysteresis reads).
#[test]
fn ruth_fires_the_spark_it_commands() {
    let mut winners = std::collections::BTreeSet::new();
    let Some(mut s) = ruth_on_the_dyno(None, 0.0, 10.0) else { return };
    let (cmd, fired, msd) = ruth_spark(&mut s);
    assert!(!msd, "multi-spark ended with the start's flare: {:?}", s.execute(Command::Engine(Default::default())));
    assert!((fired - (cmd - DECODE_OFFSET)).abs() <= 0.4, "idle: commanded {cmd}, fired {fired}");
    for (rpm, throttle) in [(1500.0, 4.0), (2500.0, 6.0), (3000.0, 8.0), (2000.0, 20.0), (3000.0, 40.0), (2500.0, 60.0), (4000.0, 30.0), (2500.0, 100.0)] {
        let Some(mut s) = ruth_on_the_dyno(Some(rpm), throttle, 10.0) else { return };
        let (cmd, fired, msd) = ruth_spark(&mut s);
        assert!(!msd, "{rpm} rpm: above the band");
        assert!((fired - (cmd - DECODE_OFFSET)).abs() <= 0.4, "{rpm} rpm {throttle} %: commanded {cmd}, fired {fired}");
        let (base, border, torque) = ruth_sums(&s);
        winners.insert(if base <= border && base <= torque { "base" } else if border <= torque { "borderline" } else { "torque" });
    }
    assert!(winners.contains("base") && winners.contains("borderline"), "both sums win somewhere in the sweep: {winners:?}");
}

/// V5.3 P2: RUTH's spark follows its base spark tables, as a tuner sees it. At 2500 rpm and 6 %
/// throttle the base sum wins (light load: the borderline sum stands about 23 degrees above it).
/// The base spark is 1:426A blended with 1:42CD by its barometric pressure (fn 1:4260 of 0x089B,
/// 8:5F7D-5FA8; trace-3.md), both 11 x 9 signed bytes of 0.5 degree in bank 1, so both are made
/// flat at the same value (the blend's weight then drops out): 32 counts, then 36, then 32 again,
/// each a calibration edit held 3 s. The commanded and the fired advance at 36 stand 2 degrees
/// above the mean of the two at 32. Read at steady state: 180 s on the rollers first, and the
/// module's coolant and air bytes (Rc5, Rc6, its spark adders' inputs) within a count at the first
/// and last sample.
#[test]
fn ruth_spark_follows_its_table() {
    let Some(mut s) = ruth_on_the_dyno(Some(2500.0), 6.0, 180.0) else { return };
    let temps = |s: &Session| {
        let b = &s.cpu().unwrap().bus;
        (b.peek8(0xC5), b.peek8(0xC6))
    };
    let settled = temps(&s);
    let seen = s.cursor().unwrap().tables();
    for a in [0x426A, 0x42CD] {
        let t = seen.iter().find(|(x, h)| *x == a && h.bank == Some(1)).map(|(_, h)| *h).unwrap_or_else(|| panic!("1:{a:04X} looked up"));
        assert_eq!(t.ncols, 11, "1:{a:04X}");
    }
    let flat = |s: &mut Session, counts: u8| {
        for a in [0x426A, 0x42CD] {
            s.execute(Command::PokeCal { addr: eec_emu::addr::Addr::banked(1, a), bytes: vec![counts; 99] }).unwrap();
        }
        s.execute(Command::Run(eec_emu::session::RunLength::Seconds(3.0))).unwrap();
        let (mut cmd, mut fired) = (0.0, 0.0);
        for _ in 0..5 {
            s.execute(Command::Run(eec_emu::session::RunLength::Seconds(0.2))).unwrap();
            let (base, border, torque) = ruth_sums(s);
            assert!(base < border && base < torque, "the base sum wins at {counts}: {base} {border} {torque}");
            let (c, f, _) = ruth_spark(s);
            (cmd, fired) = (cmd + c / 5.0, fired + f / 5.0);
        }
        (cmd, fired)
    };
    let (cmd0, fired0) = flat(&mut s, 32);
    let (cmd1, fired1) = flat(&mut s, 36);
    let (cmd2, fired2) = flat(&mut s, 32);
    let (dc, df) = (cmd1 - (cmd0 + cmd2) / 2.0, fired1 - (fired0 + fired2) / 2.0);
    // Held to a count (2 degF): the air byte can sit at a count's edge (45 to 44 in one run, the
    // bracket exact at 27, 29, 27 degrees).
    let (now, was) = (temps(&s), settled);
    assert!(now.0.abs_diff(was.0) <= 1 && now.1.abs_diff(was.1) <= 1, "the module's coolant and air bytes (Rc5, Rc6) held through the bracket: {was:?} -> {now:?}");
    assert!((dc - 2.0).abs() <= 0.3, "commanded {cmd0} -> {cmd1} -> {cmd2}: {dc}");
    assert!((df - 2.0).abs() <= 0.4, "fired {fired0} -> {fired1} -> {fired2}: {df}");
}

/// V5.4: RUTH starts and idles with its immobiliser satisfied. Its ledger's PATS route is
/// `switch` (r3-ebc-pats.md; owner, 2026-11-27): PATS mapped out of the tune as a tuner would,
/// 1:2067 (PATS enable) 01 to 00 and the balance word at 1:9FFF, so no transponder query runs.
/// The PATS state 0x08F4 reads 1 (authorised, or PATS off: 0:47DF), the immobilised flag R60 bit
/// 3 stays clear, the engine idles 30 s on its own fuel, and no code is stored (P1260 or U1451
/// would follow an immobilised or silent PATS, 0:4867-48AF).
#[test]
fn ruth_starts_with_pats_satisfied() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let info = s.execute(Command::Info).unwrap();
    let pats = info.get("pats").expect("pats");
    assert_eq!(pats.get("route").and_then(Value::as_str), Some("switch"), "{pats:?}");
    let patched: Vec<String> = match pats.get("patches") {
        Some(Value::List(p)) => p.iter().filter_map(|x| x.get("addr").and_then(Value::as_str).map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    assert!(patched.iter().any(|a| a == "1:0x2067"), "the enable byte mapped out: {patched:?}");
    let run = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nexpect running\nexpect not stalled\nexpect rpm 600..1000\n".into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!((run.get("status").and_then(Value::as_str), run.get("failed").and_then(Value::as_i64)), (Some("finished"), Some(0)), "{run:?}");
    let b = &s.cpu().unwrap().bus;
    assert_eq!((b.peek8(0x08F4), b.peek8(0x0060) & 0x08), (1, 0), "PATS state authorised or off, not immobilised");
    let codes = s.execute(Command::StoredCodes).unwrap();
    assert_eq!(codes.get("codes"), Some(&Value::List(Vec::new())), "{codes:?}");
}
