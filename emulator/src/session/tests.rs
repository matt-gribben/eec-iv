use super::*;
use crate::machine_with_rom;

/// A synthetic 32K image with no Ford code (FF bytes throughout), enough to exercise the
/// command layer without a ROM from the corpus.
fn synthetic() -> Vec<u8> {
    vec![0xFF; 0x8000]
}

fn loaded() -> Session {
    let mut s = Session::new();
    s.execute(Command::Load { path: "synthetic".into(), image: synthetic(), layout: None }).unwrap();
    s
}

#[test]
fn every_command_but_load_needs_an_image() {
    let mut s = Session::new();
    for c in [Command::Info, Command::Run(RunLength::Instructions(10)), Command::Lookups, Command::Edits] {
        assert_eq!(s.execute(c), Err(NO_IMAGE.into()));
    }
    assert!(s.execute(Command::Load { path: "empty".into(), image: vec![], layout: None }).is_err());
    assert!(s.execute(Command::Load { path: "huge".into(), image: vec![0; 0x20000], layout: None }).is_err());
}

#[test]
fn info_reports_the_mapping_and_no_a9l_features() {
    let mut s = loaded();
    let i = s.execute(Command::Info).unwrap();
    assert_eq!(i.get("size").and_then(Value::as_i64), Some(0x8000));
    assert_eq!(i.get("image_first").and_then(Value::as_str), Some("0x2000"));
    assert_eq!(i.get("image_last").and_then(Value::as_str), Some("0x9FFF"));
    assert_eq!(i.get("a9l_features").and_then(Value::as_bool), Some(false));
    // The identity is the one identity::identify gives for the image (computed at load).
    let id = identity::identify(&machine_with_rom(&synthetic()).unwrap().bus);
    assert_eq!(i.get("identity"), Some(&identity_value(&id)));
    let shown = i.get("identity").unwrap();
    assert_eq!(shown.get("strategy").and_then(Value::as_str), Some(id.key().to_string().as_str()));
    assert!(shown.get("verdict").and_then(Value::as_str).unwrap().starts_with("unknown: "), "{shown:?}");
    assert_eq!(i.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str), Some("none"));
    assert_eq!(i.get("name").and_then(Value::as_str), Some("synthetic"));
}

#[test]
fn info_names_the_file_not_the_path() {
    let mut s = Session::new();
    let i = s.execute(Command::Load { path: "../roms/x/A9L.bin".into(), image: synthetic(), layout: None }).unwrap();
    assert_eq!(i.get("name").and_then(Value::as_str), Some("A9L.bin"));
    let i = s.execute(Command::Load { path: "C:\\roms\\T4M0.BIN".into(), image: synthetic(), layout: None }).unwrap();
    assert_eq!(i.get("name").and_then(Value::as_str), Some("T4M0.BIN"));
}

/// "current" means the machine in diff, so no snapshot may take it; drop_snapshot frees a
/// slot; the limit message says how to get under it.
#[test]
fn snapshot_names_and_the_limit() {
    let mut s = loaded();
    assert!(s.execute(Command::Snapshot { name: CURRENT.into() }).unwrap_err().contains("reserved"));
    for i in 0..MAX_SNAPSHOTS {
        s.execute(Command::Snapshot { name: format!("s{i}") }).unwrap();
    }
    let e = s.execute(Command::Snapshot { name: "one-more".into() }).unwrap_err();
    assert!(e.contains("drop_snapshot") && e.contains("reuse a name"), "{e}");
    s.execute(Command::Snapshot { name: "s3".into() }).unwrap(); // replacing needs no slot
    let d = s.execute(Command::DropSnapshot { name: "s3".into() }).unwrap();
    assert_eq!(d.get("snapshots"), Some(&Value::from(MAX_SNAPSHOTS - 1)));
    assert!(s.execute(Command::Restore { name: "s3".into() }).unwrap_err().contains("no snapshot named 's3'"));
    assert!(s.execute(Command::DropSnapshot { name: "s3".into() }).is_err());
    s.execute(Command::Snapshot { name: "one-more".into() }).unwrap();
    // diff's b "current" is the machine (as is no b at all).
    let a = s.execute(Command::Diff { a: "s0".into(), b: Some(CURRENT.into()) }).unwrap();
    assert_eq!(a, s.execute(Command::Diff { a: "s0".into(), b: None }).unwrap());
}

/// set_pip_rpm takes the pulses per revolution; set_hsi_wave puts a square wave on any pin;
/// inputs reads both back with the A/D and pin levels.
#[test]
fn square_waves_and_the_inputs_readback() {
    let mut s = loaded();
    let r = s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(3) }).unwrap();
    assert_eq!(r.get("hz"), Some(&Value::Num(75.0)));
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), wave_half_period(75.0, s.cpu().unwrap().states_per_second()));
    assert!(s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(0) }).is_err());
    s.execute(Command::SetHsiWave { pin: 6, hz: 100.0 }).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(6), 25_000);
    for (pin, hz) in [(8, 10.0), (1, -1.0), (1, f64::NAN), (1, MAX_WAVE_HZ + 1.0)] {
        assert!(s.execute(Command::SetHsiWave { pin, hz }).is_err(), "{pin} {hz}");
    }
    s.execute(Command::SetAd { channel: 4, counts: 321 }).unwrap();
    s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
    let i = s.execute(Command::Inputs).unwrap();
    assert_eq!(i.get("ad").and_then(Value::as_list).map(|l| l[4].clone()), Some(Value::Int(321)));
    assert_eq!(i.get("hsi_set"), Some(&Value::Int(0xF7)));
    assert_eq!(i.get("pips_per_rev"), Some(&Value::Int(3)));
    assert!((i.get("pip_rpm").and_then(Value::as_f64).unwrap() - 1500.0).abs() < 1e-9);
    let waves = i.get("waves").and_then(Value::as_list).unwrap();
    assert_eq!(waves.iter().map(|w| w.get("pin").cloned().unwrap()).collect::<Vec<_>>(), vec![Value::Int(0), Value::Int(6)]);
    assert_eq!(waves[1].get("hz"), Some(&Value::Num(100.0)));
    // The pins a wave drives do not follow set_hsi; the rest do.
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_pins() & !0x41, 0xF7 & !0x41);
    // Off again.
    s.execute(Command::SetHsiWave { pin: 6, hz: 0.0 }).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(6), 0);
}

/// The command log: state-changing commands that succeeded, in order, as requests; a load
/// starts it again.
#[test]
fn the_log_keeps_state_changing_commands() {
    let mut s = loaded();
    s.execute(Command::SetAd { channel: 2, counts: 700 }).unwrap();
    s.execute(Command::Info).unwrap(); // a query: not logged
    assert!(s.execute(Command::SetAd { channel: 2, counts: 7000 }).is_err()); // failed: not logged
    s.execute(Command::Run(RunLength::Instructions(100))).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x3000), bytes: vec![1, 2] }).unwrap();
    let log = s.execute(Command::Log).unwrap();
    let cmds = log.get("commands").and_then(Value::as_list).unwrap();
    let names: Vec<&str> = cmds.iter().map(|c| c.get("cmd").and_then(Value::as_str).unwrap()).collect();
    assert_eq!(names, ["load", "set_ad", "run", "poke_cal"]);
    assert_eq!(cmds[0].get("path").and_then(Value::as_str), Some("synthetic"));
    assert_eq!(cmds[0].get("image_hash").and_then(Value::as_str), Some(image_hash(&synthetic()).as_str()));
    assert_eq!(cmds[3], map([("cmd", "poke_cal".into()), ("addr", "0x3000".into()), ("bytes", vec![1u8, 2].into())]));
    assert_eq!(log.get("truncated"), Some(&Value::Bool(false)));
    s.execute(Command::Load { path: "again".into(), image: synthetic(), layout: None }).unwrap();
    assert_eq!(s.log().len(), 1);
    // The hash tells images apart.
    assert_ne!(image_hash(&synthetic()), image_hash(&[0xFF; 0x8001]));
    assert_eq!(image_hash(b""), "fnv1a64:cbf29ce484222325");
}

/// A routine cannot hold the session: an over-long `repeat` is refused before anything runs,
/// and `max_seconds` stops a routine that would wait longer.
#[test]
fn routines_are_bounded() {
    let mut s = loaded();
    let t = std::time::Instant::now();
    let text = "repeat 1000000000\nlog spin\nend\n";
    let e = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(1.0) }).unwrap_err();
    assert!(e.contains(&format!("{}", routine::MAX_STEPS)), "{e}");
    assert!(t.elapsed().as_secs_f64() < 2.0, "refused at once");
    assert_eq!(s.now_s(), 0.0);
    let r = s.execute(Command::Routine { source: RoutineSource::Text("wait 100\nlog never\n".into()), max_seconds: Some(0.5) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("aborted"), "{r:?}");
    assert!(r.get("reason").and_then(Value::as_str).unwrap().contains("0.5 s"), "{r:?}");
    let secs = r.get("seconds").and_then(Value::as_f64).unwrap();
    assert!((0.5..0.55).contains(&secs), "stopped at max_seconds: {secs}");
    // Non-finite values never reach the engine.
    assert!(s.execute(Command::Routine { source: RoutineSource::Text("hold nan\n".into()), max_seconds: None }).unwrap_err().contains("finite"));
}

/// With the repository's ledgers, a synthetic image's refusals name the strategy that has
/// each profile (GUFB (A9L)).
#[test]
fn a9l_only_commands_refuse_other_images() {
    let mut s = Session::with_registry((crate::library::tests::library()).clone());
    s.execute(Command::Load { path: "synthetic".into(), image: synthetic(), layout: None }).unwrap();
    for c in [Command::KeyCycle, Command::Readings, Command::Codes, Command::Plant(PlantKind::Engine), Command::Plant(PlantKind::Bench)] {
        let e = s.execute(c.clone()).unwrap_err();
        assert!(e.contains("A9L"), "{c:?}: {e}");
    }
    assert!(s.execute(Command::Engine(EngineSettings::default())).unwrap_err().contains("not the engine"));
    assert!(s.execute(Command::Plant(PlantKind::None)).is_ok());
}

#[test]
fn pokes_outside_the_image_are_refused_and_undo_restores_it() {
    let mut s = loaded();
    let original = s.current_image().unwrap();
    assert_eq!(original, synthetic(), "unedited export is byte-identical");
    for (addr, len) in [(0x1FFF, 1), (0x0100, 2), (0xA000, 1), (0x9FFF, 2), (0xFFFF, 1)] {
        let e = s.execute(Command::PokeCal { addr: Addr::from(addr), bytes: vec![0; len] }).unwrap_err();
        assert!(e.contains("loaded image"), "{addr:04x}: {e}");
    }
    assert!(s.execute(Command::PokeCal { addr: Addr::from(0x3000), bytes: vec![] }).is_err());
    // Overlapping edits, then a reset (edits survive it), then undo.
    s.execute(Command::PokeCal { addr: Addr::from(0x3000), bytes: vec![1, 2, 3, 4] }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x3002), bytes: vec![9, 9, 9] }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x9FFF), bytes: vec![7] }).unwrap();
    s.execute(Command::Reset).unwrap();
    let read = s.execute(Command::Read { addr: Addr::from(0x3000), len: 5 }).unwrap();
    assert_eq!(read.get("bytes"), Some(&Value::from(vec![1u8, 2, 9, 9, 9])));
    assert_eq!(s.execute(Command::Edits).unwrap().get("count"), Some(&Value::Int(3)));
    assert_eq!(s.execute(Command::UndoEdits { last: Some(1) }).unwrap().get("remaining"), Some(&Value::Int(2)));
    assert!(s.execute(Command::UndoEdits { last: Some(5) }).is_err());
    s.execute(Command::UndoEdits { last: None }).unwrap();
    assert_eq!(s.current_image().unwrap(), original);
}

#[test]
fn restore_brings_the_edit_record_back_with_the_rom() {
    let mut s = loaded();
    s.execute(Command::PokeCal { addr: Addr::from(0x4000), bytes: vec![0xAA] }).unwrap();
    s.execute(Command::Snapshot { name: "one".into() }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x4001), bytes: vec![0xBB] }).unwrap();
    s.execute(Command::UndoEdits { last: None }).unwrap();
    s.execute(Command::Restore { name: "one".into() }).unwrap();
    let img = s.current_image().unwrap();
    assert_eq!((img[0x2000], img[0x2001]), (0xAA, 0xFF));
    assert_eq!(s.execute(Command::Edits).unwrap().get("count"), Some(&Value::Int(1)));
    s.execute(Command::UndoEdits { last: None }).unwrap();
    assert_eq!(s.current_image().unwrap(), synthetic());
    assert!(s.execute(Command::Restore { name: "two".into() }).unwrap_err().contains("have: one"));
}

#[test]
fn write_ram_is_ram_only_and_diff_sees_it() {
    let mut s = loaded();
    for addr in [0x0000, 0x000F, 0x1FFF, 0x2000] {
        assert!(s.execute(Command::WriteRam { addr, bytes: vec![1, 2] }).is_err(), "{addr:04x}");
    }
    s.execute(Command::Snapshot { name: "a".into() }).unwrap();
    s.execute(Command::WriteRam { addr: 0x0100, bytes: vec![0x55, 0x66] }).unwrap();
    let d = s.execute(Command::Diff { a: "a".into(), b: None }).unwrap();
    assert_eq!(d.get("count"), Some(&Value::Int(2)));
    let first = &d.get("changes").unwrap().as_list().unwrap()[0];
    assert_eq!(first.get("addr").and_then(Value::as_str), Some("0x0100"));
    assert_eq!(first.get("b"), Some(&Value::Int(0x55)));
    let w = s.execute(Command::ReadWord { addr: 0x0100 }).unwrap();
    assert_eq!(w.get("value"), Some(&Value::Int(0x6655)));
}

#[test]
fn inputs_are_validated() {
    let mut s = loaded();
    assert!(s.execute(Command::SetAd { channel: 16, counts: 0 }).is_err());
    assert!(s.execute(Command::SetAd { channel: 2, counts: 1024 }).is_err());
    s.execute(Command::SetAd { channel: 2, counts: 700 }).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.ad_inputs[2], 700);
    assert!(s.execute(Command::SetPipRpm { rpm: f64::NAN, pips_per_rev: None }).is_err());
    s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: None }).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), pip_half_period(1500.0, s.cpu().unwrap().states_per_second()));
    s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
    // HSI0 runs the PIP generator, so only the other pins follow the request.
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_pins() & 0xFE, 0xF6);
    assert!(s.execute(Command::Run(RunLength::Seconds(0.0))).is_err());
    assert!(s.execute(Command::Run(RunLength::Seconds(f64::INFINITY))).is_err());
    assert!(s.execute(Command::Disassemble { addr: 0x2000, count: 0 }).is_err());
    assert!(s.execute(Command::TableCells { addr: 0xFFF0, rows: 4, cols: 8, signed: false }).is_err());
    assert!(s.execute(Command::Read { addr: Addr::from(0xFFFF), len: 2 }).is_err());
    assert!(s.execute(Command::Routine { source: RoutineSource::Builtin("nope".into()), max_seconds: None }).unwrap_err().contains("koeo"));
    assert!(s.execute(Command::Routine { source: RoutineSource::Text("fly\n".into()), max_seconds: None }).unwrap_err().contains("line 1"));
}

/// The 64K and trailer layouts map and export like the file, and the top of the address
/// space is handled without overflow.
#[test]
fn other_layouts_and_the_top_of_memory() {
    let mut big: Vec<u8> = (0..0x10000u32).map(|i| (i * 7) as u8).collect();
    big[0xFFFF] = 0xA0; // a 3-byte opcode (ldw) in the last byte
    let mut s = Session::new();
    let i = s.execute(Command::Load { path: "64k".into(), image: big.clone(), layout: None }).unwrap();
    assert_eq!(i.get("image_last").and_then(Value::as_str), Some("0xFFFF"));
    assert_eq!(s.current_image().unwrap(), big, "the first 8K (under RAM) comes back as in the file");
    s.execute(Command::PokeCal { addr: Addr::from(0xFFFF), bytes: vec![0x12] }).unwrap();
    assert!(s.execute(Command::PokeCal { addr: Addr::from(0xFFFF), bytes: vec![1, 2] }).is_err());
    assert!(s.execute(Command::PokeCal { addr: Addr::from(0x1FFF), bytes: vec![1] }).is_err(), "below the ROM, even in a 64K file");
    s.execute(Command::UndoEdits { last: None }).unwrap();
    assert_eq!(s.current_image().unwrap(), big);
    let d = s.execute(Command::Disassemble { addr: 0xFFFF, count: 2 }).unwrap();
    assert_eq!(d.get("instructions").and_then(Value::as_list).map(<[Value]>::len), Some(1));
    s.execute(Command::Read { addr: Addr::from(0xFFFF), len: 1 }).unwrap();
    s.execute(Command::TableCells { addr: 0xFFFF, rows: 1, cols: 1, signed: true }).unwrap();
    s.execute(Command::FunctionPoints { addr: 0xFFFE, word: true, x_signed: false, y_signed: false }).unwrap();

    let trailer: Vec<u8> = (0..0xE010u32).map(|i| (i * 3) as u8).collect();
    let i = s.execute(Command::Load { path: "56k+16".into(), image: trailer.clone(), layout: None }).unwrap();
    assert_eq!(i.get("image_last").and_then(Value::as_str), Some("0xFFFF"));
    assert_eq!(s.current_image().unwrap(), trailer, "the trailer is kept");
}

#[test]
fn values_map_non_finite_numbers_to_null() {
    assert_eq!(Value::from(f64::NAN), Value::Null);
    assert_eq!(Value::from(Some(1.5)), Value::Num(1.5));
    assert_eq!(Value::from(None::<u8>), Value::Null);
}

// ------------------------------------------------------------ calibration editor (CE0)

use crate::caledit::{CalTarget, CalValue};

/// A synthetic 32K image whose only code is `sjmp` to itself at the reset address, so the program
/// database claims 0x2000-0x2001 (and the header and vectors) and nothing else.
fn editable() -> Session {
    let mut image = vec![0xFF; 0x8000];
    image[..2].copy_from_slice(&[0x27, 0xFE]);
    let mut s = Session::new();
    s.execute(Command::Load { path: "editable".into(), image, layout: None }).unwrap();
    s
}

fn raw_word(addr: u16, signed: bool, scale: f64) -> CalTarget {
    CalTarget::Raw { at: Addr::from(addr), width: Width::Word, signed, scale }
}

fn rom(s: &Session, addr: u16, n: usize) -> Vec<u8> {
    (0..n).map(|i| s.st().cpu.bus.rom_at(Addr::from(addr + i as u16))).collect()
}

#[test]
fn set_cal_stores_the_rounded_value_and_reads_it_back() {
    let mut s = editable();
    let r = s.execute(Command::SetCal { edits: vec![(raw_word(0x3000, true, 0.25), CalValue::Eng(14.7))] }).unwrap();
    let e = &r.get("edits").and_then(Value::as_list).unwrap()[0];
    assert_eq!((e.get("value").and_then(Value::as_f64), e.get("was").and_then(Value::as_f64)), (Some(14.75), Some(-0.25)));
    assert_eq!(rom(&s, 0x3000, 2), vec![59, 0]);
    let refused = s.execute(Command::SetCal { edits: vec![(raw_word(0x3000, true, 0.25), CalValue::Eng(8192.0))] }).unwrap_err();
    assert!(refused.contains("stores -8192 to 8191.75"), "{refused}");
}

/// One set_cal is one action: its edits undo together, and a refused edit among them writes
/// nothing at all.
#[test]
fn a_set_cal_is_one_undo_step_and_all_or_nothing() {
    let mut s = editable();
    let byte = |a: u16| CalTarget::Raw { at: Addr::from(a), width: Width::Byte, signed: false, scale: 1.0 };
    let cells: Vec<(CalTarget, CalValue)> = (0..30u16).map(|i| (byte(0x4000 + i), CalValue::Raw(i as i64))).collect();
    s.execute(Command::SetCal { edits: cells }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x5000), bytes: vec![1] }).unwrap();
    let edits = s.execute(Command::Edits).unwrap();
    assert_eq!((edits.get("count"), edits.get("groups")), (Some(&Value::Int(31)), Some(&Value::Int(2))));
    s.execute(Command::UndoEdits { last: Some(1) }).unwrap();
    assert_eq!(rom(&s, 0x5000, 1), vec![0xFF], "the poke undone first");
    s.execute(Command::UndoEdits { last: Some(1) }).unwrap();
    assert_eq!(rom(&s, 0x4000, 30), vec![0xFF; 30], "the 30 cells as one step");
    let bad = vec![(byte(0x4000), CalValue::Raw(1)), (byte(0x4001), CalValue::Raw(256))];
    assert!(s.execute(Command::SetCal { edits: bad }).is_err());
    assert_eq!((rom(&s, 0x4000, 1), s.st().edits.len()), (vec![0xFF], 0), "nothing written");
}

/// Code is never editable (D9): an instruction, the header, a vector, or a run reaching any of
/// them; outside the image is refused too. Plain data next to it is fine.
#[test]
fn code_and_bytes_outside_the_image_are_refused() {
    let mut s = editable();
    let bytes = |a: u16, b: Vec<u8>| (CalTarget::Bytes { at: Addr::from(a), len: b.len() }, CalValue::Bytes(b));
    for (a, n, why) in [(0x2000, 1, "is code"), (0x2004, 2, "is header"), (0x2012, 1, "is vector"), (0x1FFF, 2, "not in the loaded image"), (0x9FFF, 2, "not in the loaded image")] {
        let e = s.execute(Command::SetCal { edits: vec![bytes(a, vec![0; n])] }).unwrap_err();
        assert!(e.contains(why), "{a:04x}: {e}");
    }
    assert!(s.execute(Command::SetCal { edits: vec![bytes(0x2020, vec![1, 2])] }).is_ok());
    assert!(s.execute(Command::SetCal { edits: vec![(CalTarget::Scalar { id: "x".into(), index: 0 }, CalValue::Raw(1))] }).unwrap_err().contains("no ledger"));
}

/// revert_cal writes back the bytes as loaded (not the previous edit's), as an action of its own;
/// the net view shows only bytes that still differ.
#[test]
fn revert_restores_the_image_and_the_net_view_follows() {
    let mut s = editable();
    let t = raw_word(0x3000, false, 1.0);
    s.execute(Command::SetCal { edits: vec![(t.clone(), CalValue::Raw(0x1234))] }).unwrap();
    s.execute(Command::SetCal { edits: vec![(t.clone(), CalValue::Raw(0x5678))] }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x3010), bytes: vec![7] }).unwrap();
    let net = s.execute(Command::Edits).unwrap().get("net").cloned().unwrap();
    let net = net.as_list().unwrap();
    assert_eq!(net.len(), 2);
    assert_eq!((net[0].get("addr").and_then(Value::as_str), net[0].get("old"), net[0].get("new")), (Some("0x3000"), Some(&Value::from(vec![0xFFu8, 0xFF])), Some(&Value::from(vec![0x78u8, 0x56]))));
    assert_eq!(net[0].get("kind").and_then(Value::as_str), Some("data"));
    s.execute(Command::RevertCal { targets: vec![t] }).unwrap();
    assert_eq!(rom(&s, 0x3000, 2), vec![0xFF, 0xFF]);
    let after = s.execute(Command::Edits).unwrap();
    assert_eq!(after.get("net").and_then(Value::as_list).map(<[Value]>::len), Some(1), "only the poke still differs");
    assert_eq!(after.get("groups"), Some(&Value::Int(4)));
    s.execute(Command::UndoEdits { last: Some(1) }).unwrap();
    assert_eq!(rom(&s, 0x3000, 2), vec![0x78, 0x56], "undoing the revert brings the edit back");
    // A revert of bytes already as loaded writes nothing and records nothing.
    let r = s.execute(Command::RevertCal { targets: vec![CalTarget::Bytes { at: Addr::from(0x6000), len: 4 }] }).unwrap();
    assert_eq!((r.get("written"), r.get("group")), (Some(&Value::Int(0)), None));
}
