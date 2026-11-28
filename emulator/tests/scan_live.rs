//! Live data as a scan tool reads it (scan-tool plan SC3): on RUTH over SCP, the supported-PID
//! maps then each PID RUTH offers, read at a warm idle once the loop has closed and decoded with
//! the J1979 PID file, against the dashboard (the module's own RAM, through the ledger) and the
//! plant; on X1L and ZA0 over DCL, the profile's PIDs against `dcl_pids`. Then the PID file and
//! the `[scan]` refusals.
//!
//! Nothing writes the module's RAM, calibration or code; the engine is started from the key and
//! left to idle; the checks wait for the loop to close and read what comes back. RUTH's answers
//! and its map are traced in `research/06-diagnostics/scan-tool-links.md` §2.3-2.5 (run SCP-1).

mod common;

use eec_emu::obd::{PidDefs, Reading};
use eec_emu::scp::{Request, Target};
use eec_emu::session::{Command, LinkKind, LiveValue, PlantKind, RawReply, RawRequest, RoutineSource, RunLength, ScanOp, ScanRefusal, ScanRequest, ScanResult, ScanState, Session, Value};

const RUTH: &str = "ATAFF/roms/RUTH.bin";
const X1L: &str = "b35a6967/roms/X1L.bin";
const ZA0: &str = "CBAZA/roms/ZA0.BIN";
const A9L: &str = "GUFB/roms/A9L.bin";

/// RUTH's supported-PID map at PID 00, `BF 9F B1 10` (FACT, SCP-1): eighteen PIDs.
const RUTH_OFFERS: [u8; 18] = [0x01, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x13, 0x14, 0x18, 0x1C];

fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[track_caller]
fn ok(s: &mut Session, c: Command) -> Value {
    let what = format!("{c:?}");
    s.execute(c).unwrap_or_else(|e| panic!("{what}: {e}"))
}

fn run(s: &mut Session, secs: f64) {
    ok(s, Command::Run(RunLength::Seconds(secs)));
}

fn finish(s: &mut Session) -> ScanState {
    for _ in 0..20_000 {
        match s.scan_state() {
            ScanState::Busy { .. } => run(s, 0.01),
            st => return st,
        }
    }
    panic!("the job did not end");
}

/// RUTH started hot from the key, idling with its loop closed for 20 s: the state SCP-1 read.
fn ruth_warm() -> Option<Session> {
    let mut s = session(RUTH)?;
    ok(&mut s, Command::Plant(PlantKind::Engine));
    let text = "engine-temp 88\nstart\nwait until closed-loop timeout 60\nwait 20\n";
    let r = ok(&mut s, Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) });
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    Some(s)
}

fn value(v: &LiveValue) -> f64 {
    match v.readings.first() {
        Some(Reading::Value { value: Some(x), .. }) => *x,
        r => panic!("PID {:02X}: {r:?}", v.pid),
    }
}

#[test]
fn ruth_live_values_agree_with_its_ram_and_the_engine() {
    let Some(mut s) = ruth_warm() else { return };
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    s.scan_start(ScanRequest::Live { pids: Vec::new(), repeat: false }).unwrap();
    let ScanState::Done(ScanResult::Live { values, unanswered }) = finish(&mut s) else { panic!("{:?}", s.scan_state()) };
    assert_eq!(values.iter().map(|v| v.pid).collect::<Vec<_>>(), RUTH_OFFERS, "every PID the map offers, answered");
    assert!(unanswered.is_empty(), "{unanswered:02X?}");
    for v in &values {
        assert!(v.name.is_some() && !v.readings.is_empty(), "PID {:02X} has a definition row and decodes: {v:?}", v.pid);
    }
    let pid = |p: u8| values.iter().find(|v| v.pid == p).unwrap();
    let r = ok(&mut s, Command::Readings);
    let num = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("{k}: {r:?}"));
    let e = s.engine().unwrap().state.clone();
    // Engine speed: the module's word 0x0176 / 4 (FACT, table 1:809F), against the plant.
    let rpm = value(pid(0x0C));
    assert!((rpm - e.rpm).abs() < 60.0, "PID 0C {rpm} rpm, the engine {}", e.rpm);
    assert!((rpm - num("rpm")).abs() < 60.0, "PID 0C {rpm} rpm, the dashboard {}", num("rpm"));
    // Coolant: whole degrees from the module's reading.
    let ect = value(pid(0x05));
    let ect_dash = (num("ect_f") - 32.0) / 1.8;
    assert!((ect - ect_dash).abs() <= 1.5, "PID 05 {ect} °C, the dashboard {ect_dash:.1}");
    assert!((ect - e.ect_c).abs() <= 3.0, "PID 05 {ect} °C, the engine {:.1}", e.ect_c);
    // Air flow: g/s from the module's own meter reading.
    let maf = value(pid(0x10));
    assert!(maf > 1.0 && (maf - e.airflow_kgh / 3.6).abs() / maf < 0.15, "PID 10 {maf} g/s, the engine {:.2} g/s", e.airflow_kgh / 3.6);
    // OBD requirements: RUTH's calibration byte 1:6848 = 04, OBD I (FACT, SCP-1).
    assert!(matches!(&pid(0x1C).readings[0], Reading::State { state: Some(s), .. } if &**s == "OBD I"), "{:?}", pid(0x1C));
}

#[test]
fn ruth_repeats_its_live_list_until_stopped() {
    let Some(mut s) = ruth_warm() else { return };
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    s.scan_start(ScanRequest::Live { pids: vec![0x0C, 0x05], repeat: true }).unwrap();
    run(&mut s, 1.0);
    let first: Vec<f64> = s.scan_live().iter().map(|v| v.at_s).collect();
    assert_eq!(first.len(), 2, "both PIDs read within a second");
    run(&mut s, 1.0);
    assert!(matches!(s.scan_state(), ScanState::Busy { op: ScanOp::Live, .. }), "still reading");
    let again: Vec<f64> = s.scan_live().iter().map(|v| v.at_s).collect();
    assert!(again.iter().zip(&first).all(|(a, b)| a > b), "read again: {first:?} then {again:?}");
    s.scan_start(ScanRequest::Stop).unwrap();
    assert_eq!(s.scan_state(), ScanState::Idle);
}

/// A PID the module neither offers nor answers gets no answer (0B: SCP-1); a request for it is
/// not refused by the tool.
#[test]
fn an_unmapped_pid_gets_no_answer() {
    let Some(mut s) = session(RUTH) else { return };
    run(&mut s, 2.0);
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    let req = Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), &[0x01, 0x0B]) };
    s.scan_start(ScanRequest::Raw(RawRequest::Scp { request: req, wait_s: 0.3 })).unwrap();
    let ScanState::Done(ScanResult::Raw(RawReply::Scp { delivered, answers })) = finish(&mut s) else { panic!() };
    assert!(delivered && answers.is_empty(), "{answers:?}");
}

/// Over DCL the live list is the profile's PIDs, read with commands 41 and 21 as `dcl_pids`
/// reads them: from one machine state the same raw values.
#[test]
fn dcl_live_values_are_the_dcl_pids_values() {
    for rel in [X1L, ZA0] {
        let Some(mut s) = session(rel) else { return };
        s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
        finish(&mut s);
        run(&mut s, 0.5);
        ok(&mut s, Command::Snapshot { name: "at".into() });
        s.scan_start(ScanRequest::Live { pids: Vec::new(), repeat: false }).unwrap();
        let ScanState::Done(ScanResult::Live { values, .. }) = finish(&mut s) else { panic!("{rel}: {:?}", s.scan_state()) };
        assert!(!values.is_empty(), "{rel}");
        ok(&mut s, Command::Restore { name: "at".into() });
        let src = if rel == X1L { "research/09-calibrations/b35a6967/ledger.toml" } else { "research/09-calibrations/CBAZA/ledger.toml" };
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(src)).unwrap();
        let led = eec_emu::ledger::StrategyLedger::parse(&text, src, &[]).unwrap_or_else(|e| panic!("{e}"));
        let p = led.profile.dcl.as_ref().unwrap();
        let rows: Vec<Vec<u8>> = p.pids.iter().map(|x| x.pid).collect::<Vec<_>>().chunks(p.row_limit).take(16).map(<[u8]>::to_vec).collect();
        let r = ok(&mut s, Command::DclPids { rows });
        let Some(Value::List(want)) = r.get("values") else { panic!("{r:?}") };
        for v in &values {
            let w: Vec<&Value> = want.iter().filter(|w| w.get("pid").and_then(Value::as_i64) == Some(i64::from(v.pid))).collect();
            let last = w.last().unwrap_or_else(|| panic!("{rel}: PID {:02X} in dcl_pids", v.pid));
            let raw = u16::from_be_bytes([v.raw[0], v.raw[1]]);
            assert_eq!(Some(i64::from(raw)), last.get("raw").and_then(Value::as_i64), "{rel}: PID {:02X}", v.pid);
            assert_eq!(v.name.as_deref(), last.get("name").and_then(Value::as_str), "{rel}");
        }
    }
}

#[test]
fn live_data_is_offered_by_the_ledger() {
    if let Some(s) = session(A9L) {
        let o = &s.scan_links()[0];
        assert_eq!(o.offers(ScanOp::Live), Err(ScanRefusal::FlashCodesOnly), "the self-test connector");
    }
    if let Some(s) = session(RUTH) {
        let o = s.scan_links().into_iter().find(|o| o.kind == LinkKind::Scp).unwrap();
        assert_eq!(o.offers(ScanOp::Live), Ok(()));
    }
}

fn pid_file() -> PidDefs {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions/obd/j1979-pids.toml");
    PidDefs::load(&p).unwrap_or_else(|e| panic!("{e}"))
}

/// The J1979 rows against RUTH's answers at idle as SCP-1 decoded them by hand
/// (`scan-tool-links.md` §2.4).
#[test]
fn the_pid_file_decodes_ruths_answers_as_the_standard_scales_them() {
    let d = pid_file();
    for p in d.pids.values() {
        assert!(!p.src.is_empty() && !p.name.is_empty(), "{:02X}", p.pid);
    }
    let first = |pid: u8, data: &[u8]| match d.get(pid).unwrap().decode(data).unwrap().into_iter().next().unwrap() {
        Reading::Value { value: Some(v), .. } => v,
        r => panic!("{r:?}"),
    };
    assert_eq!(first(0x0C, &[0x0B, 0x62]), 728.5);
    assert_eq!(first(0x05, &[0x80]), 88.0);
    assert_eq!(first(0x0F, &[0x5D]), 53.0);
    assert!((first(0x10, &[0x01, 0x15]) - 2.77).abs() < 1e-9);
    assert!((first(0x04, &[0x57]) - 34.1).abs() < 0.05);
    assert!((first(0x06, &[0x83]) - 2.34375).abs() < 1e-9);
    assert_eq!(first(0x0E, &[0xB3]), 25.5);
    let o2 = d.get(0x14).unwrap().decode(&[0x5D, 0x74]).unwrap();
    assert!(matches!(o2[0], Reading::Value { value: Some(v), .. } if (v - 0.465).abs() < 1e-9));
    assert!(matches!(o2[1], Reading::Value { value: Some(v), .. } if (v + 9.375).abs() < 1e-9));
    let unused = d.get(0x15).unwrap().decode(&[0x00, 0xFF]).unwrap();
    assert!(matches!(unused[1], Reading::Value { value: None, .. }), "$FF: not used in trim");
    match &d.get(0x00).unwrap().decode(&[0xBF, 0x9F, 0xB1, 0x10]).unwrap()[0] {
        Reading::Map(p) => assert_eq!(p, &RUTH_OFFERS),
        r => panic!("{r:?}"),
    }
    match &d.get(0x01).unwrap().decode(&[0x00, 0x06, 0x00, 0x00]).unwrap()[..] {
        [Reading::Bits { set, .. }, Reading::Value { value: Some(n), .. }, Reading::Bits { set: b, .. }, ..] => {
            assert!(set.is_empty() && *n == 0.0, "lamp off, no codes");
            assert_eq!(b.iter().map(|x| &**x).collect::<Vec<_>>(), ["Comprehensive components supported", "Fuel system supported"]);
        }
        r => panic!("{r:?}"),
    }
}

#[test]
fn the_pid_file_refuses_what_it_cannot_read() {
    let ok = "[file]\nschema = \"obd-pids\"\n[pid.\"0C\"]\nname = \"Engine speed\"\nbytes = 2\nsrc = \"x\"\nfields = [{ kind = \"value\", name = \"Engine speed\", at = 0, len = 2, scale = 0.25, offset = 0, unit = \"rpm\" }]\n";
    assert!(PidDefs::parse(ok, "t").is_ok());
    for (from, to, why) in [
        ("obd-pids", "engine", "schema"),
        ("[pid.\"0C\"]", "[pid.\"0Z\"]", "two hex digits"),
        ("bytes = 2", "bytes = 5", "bytes is 1 to 4"),
        ("src = \"x\"\n", "", "no src"),
        ("len = 2,", "len = 3,", "reads past byte 2"),
        ("kind = \"value\"", "kind = \"curve\"", "kind is map"),
        (", unit = \"rpm\"", "", "no unit"),
    ] {
        let e = PidDefs::parse(&ok.replace(from, to), "t").unwrap_err();
        assert!(e.reason.contains(why), "{from} -> {to}: {e}");
    }
}
