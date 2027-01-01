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
fn info_reports_loaded_slot_and_active_state_rate_through_reset() {
    let mut s = Session::new();
    let layout = BankLayout { map: vec![9, 0, 1, 8], short: Some(9) };
    let load = s.execute(Command::LoadAtRate { path: "compact".into(), image: vec![0xff; 0x36000], layout: Some(layout), states_per_second: 6_250_000 }).unwrap();
    assert_eq!(load.get("short_bank").and_then(Value::as_i64), Some(9));
    assert_eq!(load.get("clock_source").and_then(Value::as_str), Some("load"));
    assert_eq!(s.cpu().unwrap().states_per_second(), 6_250_000);
    assert_eq!(s.census_copy().unwrap().cpu().unwrap().states_per_second(), 6_250_000);
    assert_eq!(s.log()[0].get("states_per_second").and_then(Value::as_i64), Some(6_250_000));
    s.execute(Command::Reset).unwrap();
    let info = s.execute(Command::Info).unwrap();
    assert_eq!(info.get("short_bank"), load.get("short_bank"));
    assert_eq!(info.get("states_per_second").and_then(Value::as_i64), Some(6_250_000));
    let flat = s.execute(Command::Load { path: "flat".into(), image: synthetic(), layout: None }).unwrap();
    assert_eq!(flat.get("short_bank"), Some(&Value::Null));
    assert_eq!(flat.get("states_per_second"), Some(&Value::from(crate::periph::DEFAULT_STATES_PER_SECOND)));
    assert_eq!(flat.get("clock_source").and_then(Value::as_str), Some("default"));
    assert!(s.log()[0].get("states_per_second").is_none());
}

#[test]
fn clock_bounds_are_atomic_and_apply_to_the_machine_not_the_image() {
    use crate::ledger::MachineProfile;
    let mut s = Session::new();
    let load = |rate| Command::load_with_rate("fixture".into(), synthetic(), None, Some(rate));
    for rate in [MachineProfile::MIN_RATE, MachineProfile::MAX_RATE] {
        s.execute(load(rate)).unwrap();
        s.execute(Command::SetHsiWave { pin: 6, hz: 100.0 }).unwrap();
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(6) as u64, rate / 200);
        s.execute(Command::Run(RunLength::Instructions(100))).unwrap();
        assert!(s.now_s() > 0.0);
        assert_eq!(s.now_s(), s.cpu().unwrap().states as f64 / rate as f64);
        let before = s.execute(Command::Info).unwrap();
        let log = s.log().to_vec();
        for bad in [0, MachineProfile::MIN_RATE - 1, MachineProfile::MAX_RATE + 1, u64::MAX] {
            assert!(s.execute(load(bad)).unwrap_err().contains("states_per_second"));
            assert_eq!(s.execute(Command::Info).unwrap(), before);
            assert_eq!(s.log(), log);
        }
        assert_eq!(s.current_image().unwrap(), synthetic());
    }
}

#[test]
fn disassemble_uses_one_8065_bank_for_both_text_and_bytes() {
    let mut s = Session::new();
    let layout = BankLayout { map: vec![0, 1, 9, 8], short: Some(1) };
    let mut image = vec![0xff; 0x36000];
    image[0] = 0xfa; // di in bank 0; boot bank has nop
    image[0x1a000..0x1a004].copy_from_slice(&[0xa0, 0x32, 0x34, 0xf4]);
    image[0x27fff] = 0xf5;
    s.execute(Command::Load { path: "three-views".into(), image, layout: Some(layout) }).unwrap();
    let cmd = |addr| Command::Disassemble { addr, count: 2 };
    let result = s.execute(cmd(Addr::banked(9, 0x2000))).unwrap();
    let lines = result.get("instructions").unwrap().as_list().unwrap();
    assert_eq!(lines[0].get("bytes").unwrap().as_str(), Some("a0 32 34"));
    assert_eq!(lines[0].get("text").unwrap().as_str(), Some("ldw   R34,R32"));
    assert_eq!(lines[1].get("addr").unwrap().as_str(), Some("9:0x2003"));
    assert_eq!(lines[1].get("bytes").unwrap().as_str(), Some("f4"));
    for (at, expected, bytes) in [(Addr::plain(0x2000), "8:0x2000", "ff"), (Addr::banked(0, 0x2000), "0:0x2000", "fa")] {
        let result = s.execute(cmd(at)).unwrap();
        let line = &result.get("instructions").unwrap().as_list().unwrap()[0];
        assert_eq!(line.get("addr").unwrap().as_str(), Some(expected));
        assert_eq!(line.get("bytes").unwrap().as_str(), Some(bytes));
    }
    let end = s.execute(cmd(Addr::banked(9, 0xffff))).unwrap();
    let lines = end.get("instructions").unwrap().as_list().unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].get("bytes").unwrap().as_str(), Some("f5"));
    for b in [2, 16] {
        assert!(s.execute(cmd(Addr::banked(b, 0x2000))).is_err());
    }
    assert_eq!(s.cpu().unwrap().states, 0);
    let mut plain = loaded();
    assert!(plain.execute(cmd(Addr::banked(9, 0x2000))).is_err());
    assert_eq!(plain.execute(cmd(Addr::banked(8, 0x2000))), plain.execute(cmd(Addr::plain(0x2000))));
}

#[test]
fn operand_queries_do_not_add_speculative_code_to_the_walk() {
    let mut s = Session::new();
    let mut image = vec![0xff; 0x36000];
    let layout = BankLayout { map: vec![0, 1, 9, 8], short: Some(1) };
    // At reset, enable expansion then jump from bank 8 to the loop at 0:2100.
    image[0x28000..0x28008].copy_from_slice(&[0x91, 0x10, 0x0a, 0x10, 0, 0xe7, 0xf8, 0]);
    image[0x100..0x105].copy_from_slice(&[0xc0, 0x43, 0x30, 0x27, 0xfb]);
    // Same offset in bank 9, not a root. ROMBANK 1; ldw R34,[R0+3124].
    image[0x1a100..0x1a107].copy_from_slice(&[0x10, 1, 0xa3, 1, 0x24, 0x31, 0x34]);
    image[0x1a107..0x1a10a].copy_from_slice(&[0xa2, 0x70, 0x38]); // unknown pointer
    image[0x1a10a] = 0xc1; // illegal
    image[0x27fff] = 0xa1; // truncated immediate
    let initial = s.execute(Command::Load { path: "operands".into(), image, layout: Some(layout) }).unwrap();
    assert_eq!(initial.get("fetch_pc").and_then(Value::as_str), Some("8:0x2000"));
    let original_log = s.log().to_vec();
    let query = |bank, addr| Command::Operands { addr: Addr::banked(bank, addr) };
    let before = s.execute(Command::Program).unwrap();
    let q = s.execute(query(9, 0x2100)).unwrap();
    assert_eq!(q.get("in_walk").and_then(Value::as_bool), Some(false));
    assert_eq!(q.get("executions").and_then(Value::as_i64), Some(0));
    assert_eq!(q.get("data_bank_source").and_then(Value::as_str), Some("prefix"));
    assert_eq!(q.get("data_bank").and_then(Value::as_i64), Some(1));
    let reads = q.get("reads").unwrap().as_list().unwrap();
    assert!(reads.iter().any(|r| r.get("addr").and_then(Value::as_str) == Some("1:0x3124") && r.get("size").and_then(Value::as_i64) == Some(2)));
    assert_eq!(q.get("unresolved").and_then(Value::as_bool), Some(false));
    let ptr = s.execute(query(9, 0x2107)).unwrap();
    assert_eq!(ptr.get("unresolved").and_then(Value::as_bool), Some(true));
    assert_eq!(s.execute(Command::Program).unwrap(), before);
    for cmd in [query(9, 0xffff), query(9, 0x210a), query(2, 0x2100), query(8, 0x100)] {
        assert!(s.execute(cmd).is_err());
    }
    assert_eq!(s.log(), original_log);
    assert_eq!(s.cpu().unwrap().states, 0);
    let run = s.execute(Command::Run(RunLength::Instructions(3))).unwrap();
    let info = s.execute(Command::Info).unwrap();
    assert_eq!(run.get("pc"), info.get("fetch_pc"));
    assert_eq!(info.get("pc").and_then(Value::as_str), Some("0x2103"));
    assert_eq!(info.get("fetch_pc").and_then(Value::as_str), Some("0:0x2103"));
    let here = s.execute(query(0, 0x2100)).unwrap();
    assert_eq!(here.get("in_walk").and_then(Value::as_bool), Some(true));
    assert_eq!(here.get("executions").and_then(Value::as_i64), Some(1));
    let writes = here.get("writes").unwrap().as_list().unwrap();
    assert_eq!(writes[0].get("addr").and_then(Value::as_str), Some("0x0142"));
    assert_eq!(s.execute(query(9, 0x2100)).unwrap(), q);
    assert_eq!(s.execute(Command::Operands { addr: Addr::plain(0x2100) }).unwrap(), s.execute(query(8, 0x2100)).unwrap());
    let mut flat = loaded();
    let q = flat.execute(Command::Operands { addr: Addr::plain(0x2000) }).unwrap();
    assert_eq!(q.get("data_bank"), Some(&Value::Null));
    assert_eq!(q.get("data_bank_source").and_then(Value::as_str), Some("flat"));
    assert!(flat.execute(query(9, 0x2100)).is_err());
}

#[test]
fn word_direct_references_match_the_watch_and_last_writer() {
    use crate::bus65::WordDirectA0::{IgnoredEvenBank, SelectsOddBank};
    use crate::debug::WatchOn;
    use crate::program::{loc_of, XrefKind};
    let code = [
        0xff, 0xfa, 0xe7, 0xfb, 0x00, // jump to 8:2100
    ];
    let body = [
        0xa1, 0x34, 0x12, 0x30, // 2100: R30 = 1234
        0xc0, 0x43, 0x30,       // 2104: store to word R43
        0xa0, 0x43, 0x36,       // 2107: read word R43
        0xb0, 0x43, 0x38,       // 210a: read byte R43
        0x27, 0xfe,             // loop
    ];
    let at = |v: &Value, k| Addr::parse_loose(v.get(k).unwrap().as_str().unwrap()).unwrap();
    for (mode, addr) in [(SelectsOddBank, 0x142u16), (IgnoredEvenBank, 0x42)] {
        let mut s = Session::new();
        let layout = BankLayout { map: vec![0, 1, 9, 8], short: Some(1) };
        let mut image = vec![0xff; 0x36000];
        image[0x28000..0x28000 + code.len()].copy_from_slice(&code);
        image[0x28100..0x28100 + body.len()].copy_from_slice(&body);
        s.execute(Command::Load { path: "word-direct".into(), image, layout: Some(layout) }).unwrap();
        s.cpu_mut().unwrap().bus.x65.as_deref_mut().unwrap().word_direct_a0 = mode;
        let p = s.program().unwrap();
        let loc = |pc| loc_of(Some(8), pc);
        let refs = |a| p.xrefs_to(a, 1).iter().map(|x| (x.from, x.kind, x.size)).collect::<Vec<_>>();
        assert_eq!(refs(addr.into()), [(loc(0x2104), XrefKind::Write, 2), (loc(0x2107), XrefKind::Read, 2)]);
        assert_eq!(refs(0x43), [(loc(0x210a), XrefKind::Read, 1)]);
        let ops = |pc| p.operands(p.instr(loc(pc)).unwrap(), loc(pc));
        assert_eq!(ops(0x2104).writes, [(addr.into(), 2)]);
        assert_eq!(ops(0x2107).reads, [(addr.into(), 2)]);
        s.execute(Command::Watch { addr: Addr::plain(addr), len: 2, on: WatchOn::Write, condition: None }).unwrap();
        let run = s.execute(Command::Run(RunLength::Instructions(10))).unwrap();
        let stop = run.get("stop").unwrap();
        assert_eq!(at(stop, "by"), Addr::banked(8, 0x2104));
        assert_eq!(at(stop, "addr"), Addr::plain(addr));
        let lw = s.execute(Command::LastWriter { addr, len: 2 }).unwrap();
        let writes = lw.get("writes").unwrap().as_list().unwrap();
        assert_eq!(at(&writes[0], "pc"), Addr::banked(8, 0x2104));
        s.execute(Command::Run(RunLength::Instructions(1))).unwrap();
        assert_eq!(s.cpu().unwrap().bus.mem[0x36..0x38], [0x34, 0x12]);
    }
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

#[test]
fn converter_inputs_survive_reset_but_not_a_new_load() {
    let mut s = loaded();
    let set = |channel, counts| Command::SetExt { channel, counts };
    assert!(s.execute(set(0, 1)).unwrap_err().contains("8061"));
    assert_eq!(s.execute(Command::Inputs).unwrap().get("converter"), Some(&Value::Null));
    let load = || Command::Load {
        path: "fixture".into(), image: vec![0xff; 0x40000],
        layout: Some(BankLayout { map: vec![0, 1, 8, 9], short: None }),
    };
    s.execute(load()).unwrap();
    let log = s.log().to_vec();
    assert!(s.execute(set(32, 1)).is_err());
    assert_eq!(s.log(), log);
    s.execute(set(0, 0)).unwrap();
    let r = s.execute(set(31, u16::MAX)).unwrap();
    assert_eq!(r.get("seen"), Some(&Value::Int(65535)));
    assert_eq!(r.get("applied"), Some(&Value::Bool(true)));
    assert_eq!(s.log().last().unwrap().get("cmd").and_then(Value::as_str), Some("set_ext"));
    let before = s.execute(Command::Inputs).unwrap();
    let requests = before.get("converter").unwrap().get("requested").unwrap().as_list().unwrap();
    assert_eq!(requests[0], Value::Int(0));
    assert_eq!(requests[1], Value::Null);
    assert_eq!(requests[31], Value::Int(65535));
    s.execute(Command::Snapshot { name: "held".into() }).unwrap();
    s.execute(set(31, 1)).unwrap();
    s.execute(Command::Restore { name: "held".into() }).unwrap();
    assert_eq!(s.execute(Command::Inputs).unwrap(), before);
    s.execute(Command::Reset).unwrap();
    assert_eq!(s.execute(Command::Inputs).unwrap(), before);
    s.execute(load()).unwrap();
    assert_eq!(s.cpu().unwrap().bus.x65.as_ref().unwrap().converter[31], 0);
    assert_eq!(s.st().inputs.ext[31], None);
}

#[test]
fn converter_goes_through_the_expander_and_respects_wire_faults() {
    use crate::faults::{Clear, FaultKind, FaultSpec, FaultTarget};
    use crate::ledger::AnalogIn;
    // Synthetic fixture: the module requests channel five, then waits for refresh.
    let mut image = vec![0xff; 0x36000];
    image[0x28000..0x28003].copy_from_slice(&[0xb1, 0x45, 0x15]);
    let layout = BankLayout { map: vec![0, 1, 9, 8], short: Some(1) };
    let mut s = Session::new();
    s.execute(Command::Load { path: "expander".into(), image, layout: Some(layout) }).unwrap();
    let set = |counts| Command::SetExt { channel: 5, counts };
    let read = |s: &Session| {
        let lsi = s.cpu().unwrap().bus.x65.as_ref().unwrap().lsi_in;
        u16::from_le_bytes([lsi[1], lsi[2]])
    };
    let refresh = Command::Run(RunLength::Instructions(24));
    s.execute(Command::SetAd { channel: 5, counts: 987 }).unwrap();
    s.execute(set(0x3421)).unwrap();
    assert_eq!(read(&s), 0);
    s.execute(refresh.clone()).unwrap();
    assert_eq!(read(&s), 0x3421);
    assert_eq!(s.cpu().unwrap().bus.periph.ad_inputs[5], 987);
    let probe = s.execute(Command::Probe {
        change: vec![set(0x3254)], watch: vec!["byte[0x17]+256*byte[0x19]".into()], seconds: 0.0001,
    }).unwrap();
    let row = &probe.get("watch").unwrap().as_list().unwrap()[0];
    assert_eq!(row.get("base").and_then(Value::as_f64), Some(0x3421 as f64));
    assert_eq!(row.get("changed").and_then(Value::as_f64), Some(0x3254 as f64));
    assert_eq!(read(&s), 0x3421);
    let spec = FaultSpec {
        target: FaultTarget::Raw(AnalogIn::Ext(5)), kind: FaultKind::Counts(700),
        at_s: None, for_s: None, label: None,
    };
    s.execute(Command::FaultAdd { spec }).unwrap();
    assert_eq!(s.execute(set(42)).unwrap().get("seen"), Some(&Value::Int(700)));
    s.execute(refresh.clone()).unwrap();
    assert_eq!(read(&s), 700);
    s.execute(Command::FaultClear { which: Clear::All }).unwrap();
    s.execute(refresh).unwrap();
    assert_eq!(read(&s), 42);
    assert_eq!(s.execute(Command::Info).unwrap().get("edits"), Some(&Value::Int(0)));
}

#[test]
fn input_pulse_edges_readback_and_replacement() {
    let mut s = loaded();
    let pulse = Command::SetHsiPulse { pin: 3, high_states: 750, low_states: 250 };
    s.execute(pulse.clone()).unwrap();
    let i = s.execute(Command::Inputs).unwrap();
    let wave = &i.get("waves").unwrap().as_list().unwrap()[0];
    assert_eq!(wave.get("hz"), Some(&Value::Num(5000.0)));
    assert_eq!(wave.get("high_states"), Some(&Value::Int(750)));
    assert_eq!(wave.get("low_states"), Some(&Value::Int(250)));
    assert!(wave.get("half_period_states").is_none());
    let advance = |s: &mut Session, states, high| {
        let p = &mut s.cpu_mut().unwrap().bus.periph;
        p.tick_io(states);
        assert_eq!(p.hsi_pins() & 8 != 0, high);
    };
    advance(&mut s, 749, true);
    s.execute(Command::SetAd { channel: 2, counts: 700 }).unwrap();
    s.execute(pulse).unwrap(); // no phase restart
    advance(&mut s, 1, false);
    advance(&mut s, 249, false);
    advance(&mut s, 1, true);
    s.execute(Command::Reset).unwrap();
    advance(&mut s, 750, false);
    advance(&mut s, 250, true);
    // Even matching high times must clear the old low duration.
    s.execute(Command::SetHsiWave { pin: 3, hz: 5_000_000.0 / 1500.0 }).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_pulse_low(3), 0);
    advance(&mut s, 750, false);
    advance(&mut s, 749, false);
    advance(&mut s, 1, true);
    s.execute(Command::SetHsiPulse { pin: 0, high_states: 600, low_states: 400 }).unwrap();
    s.execute(Command::SetPipRpm { rpm: 0.0, pips_per_rev: Some(2) }).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), 0);
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_pulse_low(0), 0);
}

#[test]
fn input_pulse_bounds_use_the_loaded_clock_and_do_not_mutate_on_error() {
    let mut s = Session::new();
    s.execute(Command::LoadAtRate { path: "fixture".into(), image: synthetic(), layout: None, states_per_second: 6_000_000 }).unwrap();
    let pulse = |pin, high_states, low_states| Command::SetHsiPulse { pin, high_states, low_states };
    s.execute(pulse(1, 450, 150)).unwrap();
    let inputs = s.execute(Command::Inputs).unwrap();
    let log = s.log().to_vec();
    for bad in [pulse(8, 450, 150), pulse(1, 0, 600), pulse(1, 600, 0), pulse(1, 450, 149)] {
        assert!(s.execute(bad).is_err());
        assert_eq!(s.execute(Command::Inputs).unwrap(), inputs);
        assert_eq!(s.log(), log);
    }
    s.execute(pulse(1, u32::MAX, u32::MAX)).unwrap();
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(1), u64::from(u32::MAX));
    assert_eq!(s.cpu().unwrap().bus.periph.hsi_pulse_low(1), 0);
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
    assert!(s.execute(Command::Disassemble { addr: Addr::plain(0x2000), count: 0 }).is_err());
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
    let d = s.execute(Command::Disassemble { addr: Addr::plain(0xFFFF), count: 2 }).unwrap();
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
