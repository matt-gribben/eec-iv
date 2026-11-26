//! EEC-V build plan V4d: the PATS routes of `[profile.pats]` (eec-v.md §3.7). With the key's
//! transponder valid, route (c) lays the switch byte and its checksum balance as host patches
//! (NGIC9) and route (b) holds the "PATS OK" state in RAM (RZAU1's CBR2); with no transponder
//! nothing is laid and the strategy immobilises itself.

mod common;

use eec_emu::power::Transponder;
use eec_emu::session::{Addr, Command, RunLength, Session, Value};

const NGIC9A5: &str = "NGIC9/roms/12AF_NGIC9A5.256k.bin";
const CBR2: &str = "RZAU1/roms/CBR2.bin";

fn load(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

/// Injector pulses ended so far on HSO channels 0..n.
fn pulses(s: &Session, n: usize) -> u64 {
    (0..n).map(|ch| s.cpu().unwrap().bus.periph.hso_records[ch].clears).sum()
}

fn bit(s: &Session, addr: u16, bit: u8) -> bool {
    s.cpu().unwrap().bus.peek8(addr) & (1 << bit) != 0
}

/// Cranks at 800 RPM for `seconds` and gives the injector pulses in that time.
fn crank(s: &mut Session, pips_per_rev: u8, seconds: f64, injectors: usize) -> u64 {
    s.execute(Command::SetPipRpm { rpm: 800.0, pips_per_rev: Some(pips_per_rev) }).unwrap();
    let before = pulses(s, injectors);
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
    pulses(s, injectors) - before
}

fn pats(s: &mut Session) -> Value {
    s.execute(Command::Info).unwrap().get("pats").cloned().expect("info.pats")
}

/// NGIC9 route (c): with the valid key the session lays 1:20C3 = 00 and the balance word, the
/// strategy keeps R9E bit 6 clear and fires the injectors; the patches are not edits and the
/// image keeps its own byte. With no transponder nothing is laid: R9E bit 6 is set, the PIP
/// handler drops every edge and after the prime pulse no injector fires.
#[test]
fn ngic9_route_c_clears_the_flag_and_fires_injectors() {
    let Some(mut s) = load(NGIC9A5) else { return };
    let p = pats(&mut s);
    assert_eq!(p.get("route").and_then(Value::as_str), Some("switch"), "{p:?}");
    assert!(matches!(p.get("patches"), Some(Value::List(l)) if l.len() == 2), "the switch and the balance word's high byte (FFFF + 0100 = 00FF): {p:?}");
    assert_eq!(s.execute(Command::Edits).unwrap().get("edits"), Some(&Value::List(vec![])), "host patches are not edits");
    let rom = common::required(NGIC9A5).unwrap();
    assert!(s.current_image().unwrap() == rom, "the export is the image's own bytes, the switch and the balance word included");
    // Past the prime pulses (the no-route legs fire those too).
    crank(&mut s, 3, 1.0, 6);
    let fired = crank(&mut s, 3, 5.0, 6);
    assert!(!bit(&s, 0x9E, 6) && fired > 0, "R9E {:02X}, {fired} pulses", s.cpu().unwrap().bus.peek8(0x9E));

    s.execute(Command::SetTransponder { transponder: Transponder::None }).unwrap();
    assert!(matches!(pats(&mut s).get("patches"), Some(Value::List(l)) if l.is_empty()));
    s.execute(Command::Reset).unwrap();
    // One prime pulse per injector comes before the flag (measured: 6 in the first 0.5 s).
    crank(&mut s, 3, 1.0, 6);
    let fired = crank(&mut s, 3, 5.0, 6);
    assert!(bit(&s, 0x9E, 6) && fired == 0, "R9E {:02X}, {fired} pulses", s.cpu().unwrap().bus.peek8(0x9E));
}

/// CBR2 route (b): with the valid key the session holds 0x1510 bit 7 = 0, 0x1045 = 0x80 and R54
/// bit 0 = 1 and the strategy fuels; with no transponder it immobilises (0x1510 bit 7) and cuts
/// the injectors.
#[test]
fn cbr2_route_b_clears_the_flag_and_fires_injectors() {
    let Some(mut s) = load(CBR2) else { return };
    let p = pats(&mut s);
    assert_eq!((p.get("route").and_then(Value::as_str), p.get("held").and_then(Value::as_i64)), (Some("state"), Some(3)), "{p:?}");
    let fired = crank(&mut s, 4, 10.0, 8);
    assert!(!bit(&s, 0x1510, 7) && fired > 0, "0x1510 {:02X}, {fired} pulses", s.cpu().unwrap().bus.peek8(0x1510));

    s.execute(Command::SetTransponder { transponder: Transponder::None }).unwrap();
    s.execute(Command::Reset).unwrap();
    let fired = crank(&mut s, 4, 10.0, 8);
    assert!(bit(&s, 0x1510, 7) && fired == 0, "0x1510 {:02X}, {fired} pulses", s.cpu().unwrap().bus.peek8(0x1510));
}

/// With no transponder from the start (the key input read at load), no route is laid: each
/// family sets its own immobilised flag and, after the prime pulse, fires no injector.
#[test]
fn no_route_immobilises() {
    for (rel, flag, pips, injectors) in [(NGIC9A5, (0x9Eu16, 6u8), 3u8, 6usize), (CBR2, (0x1510, 7), 4, 8)] {
        let Some(rom) = common::required(rel) else { continue };
        let mut s = Session::with_registry(common::library().clone());
        s.execute(Command::SetTransponder { transponder: Transponder::None }).unwrap();
        s.execute(Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap();
        let p = pats(&mut s);
        assert!(matches!(p.get("patches"), Some(Value::List(l)) if l.is_empty()) && p.get("held").and_then(Value::as_i64) == Some(0), "{rel}: {p:?}");
        crank(&mut s, pips, 1.0, injectors);
        let fired = crank(&mut s, pips, 5.0, injectors);
        assert!(bit(&s, flag.0, flag.1) && fired == 0, "{rel}: flag {:02X}, {fired} pulses", s.cpu().unwrap().bus.peek8(flag.0));
    }
}

fn word(s: &Session, at: Addr) -> u16 {
    let bus = &s.cpu().unwrap().bus;
    u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))])
}

fn patches(s: &mut Session) -> usize {
    match pats(s).get("patches") {
        Some(Value::List(l)) => l.len(),
        p => panic!("{p:?}"),
    }
}

/// Edits under route (c) (Fable's V4d review): the route is laid again from the bytes the edit
/// left. A checksum fix on the balance word keeps the running image balanced (the running word
/// is the exported one plus the switch's 0x0100); an edit of the switch to its off value leaves
/// nothing to lay, and undoing it lays the route again. A restore lays the route for the key now.
#[test]
fn ngic9_edits_and_restores_under_route_c() {
    let Some(mut s) = load(NGIC9A5) else { return };
    let (switch, balance) = (Addr::banked(1, 0x20C3), Addr::banked(1, 0x9FFE));
    s.execute(Command::PokeCal { addr: Addr::banked(1, 0x20C5), bytes: vec![0x04] }).unwrap();
    s.execute(Command::FixChecksum { at: balance }).unwrap();
    let exported = s.current_image().unwrap();
    let off = 0x10000 + 0x9FFE;
    let exported_word = u16::from_le_bytes([exported[off], exported[off + 1]]);
    assert_eq!(word(&s, balance), exported_word.wrapping_add(0x0100), "the running balance word carries the switch's change");
    assert_eq!(s.cpu().unwrap().bus.rom_at(switch), 0);

    s.execute(Command::PokeCal { addr: switch, bytes: vec![0] }).unwrap();
    assert_eq!((patches(&mut s), s.current_image().unwrap()[0x120C3]), (0, 0), "the edit switched it off: nothing to lay");
    s.execute(Command::UndoEdits { last: Some(1) }).unwrap();
    // The switch and the balance word (both of its bytes now: the fix moved it off FFFF).
    assert_eq!((patches(&mut s), s.current_image().unwrap()[0x120C3], s.cpu().unwrap().bus.rom_at(switch)), (2, 1, 0), "the route again");

    s.execute(Command::Snapshot { name: "valid".into() }).unwrap();
    s.execute(Command::SetTransponder { transponder: Transponder::None }).unwrap();
    s.execute(Command::Restore { name: "valid".into() }).unwrap();
    assert_eq!((patches(&mut s), s.cpu().unwrap().bus.rom_at(switch)), (0, 1), "no route for the key now");
}
