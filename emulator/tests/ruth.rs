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
    let held = common::library().by_key("v3-f0e22827c84a6637".parse().unwrap()).expect("RUTH's ledger");
    let e = held.profile.engine.as_ref().expect("RUTH's engine profile");
    assert_eq!(e.ad.vpwr, Some(eec_emu::ledger::AnalogIn::Ext(8)));
    assert!(e.ignition.saw_restart && e.inputs.ego_inverted);
}

/// A warm start with no RPM hold: the PATS route of the profile lets RUTH fuel; it sends the
/// multi-spark code while cranking, then multi-spark SAWs the plant's EDIS-6 accepts, idles on
/// its own, and closes the loop on its HEGOs near lambda 1.
#[test]
fn ruth_starts_idles_and_closes_the_loop() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    // Route (c) with the valid key: the switch byte and the balance word laid as host patches.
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
    assert_eq!(st.ignition("rejects").as_i64(), Some(0));
    assert!((0.7..1.0).contains(&st.lambda()), "open loop, warm: {}", st.lambda());
    // Closed loop comes about a minute after the start.
    s.execute(Command::Run(RunLength::Seconds(60.0))).unwrap();
    let mut lambda = Vec::new();
    for _ in 0..10 {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        let st = Status::of(&mut s);
        assert!(!st.stalled() && (600.0..1000.0).contains(&st.num("rpm")), "{:?}", st.0);
        lambda.push(st.lambda());
    }
    let mean = lambda.iter().sum::<f64>() / lambda.len() as f64;
    assert!((0.92..1.04).contains(&mean), "closed loop: lambda {lambda:?}");
}
