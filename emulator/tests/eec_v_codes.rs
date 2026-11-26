//! EEC-V build plan V4f (V4.4): stored codes read from RAM through the ledger's code table. Each
//! image keeps one 2-byte record per table entry with a "stored" bit
//! (research/05-hardware-io/boards/eec-v/stored-codes-v4r.md); a sensor taken out of range is
//! stored, and the code read is the strategy's own table word for that record. Addresses are test
//! data from the research note.

mod common;

use eec_emu::session::{Command, RunLength, Session, Value};

const NGIC9A5: &str = "NGIC9/roms/12AF_NGIC9A5.256k.bin";
const FTE1: &str = "CDAN4-1ade4466/roms/FTE1.BIN";
const CBR2: &str = "RZAU1/roms/CBR2.bin";

fn load(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn stored(s: &mut Session) -> Vec<String> {
    entries(s).into_iter().map(|(_, c)| c).collect()
}

/// The stored codes with their table index.
fn entries(s: &mut Session) -> Vec<(usize, String)> {
    match s.execute(Command::StoredCodes).unwrap().get("codes") {
        Some(Value::List(l)) => l.iter().map(|c| (c.get("index").and_then(Value::as_i64).unwrap() as usize, c.get("code").and_then(Value::as_str).unwrap().to_string())).collect(),
        other => panic!("{other:?}"),
    }
}

/// The index `code` is stored at, if it is.
fn index_of(s: &mut Session, code: &str) -> Option<usize> {
    entries(s).into_iter().find(|(_, c)| c == code).map(|(i, _)| i)
}

/// The table word of the entry whose record is at `record`: the strategy's own code for it.
fn table_code(s: &Session, table: u16, base: u16, record: u16) -> u16 {
    let bus = &s.cpu().unwrap().bus;
    let at = eec_emu::addr::Addr::banked(1, table + (record - base));
    u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))])
}

fn run(s: &mut Session, seconds: f64) {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
}

/// NGIC9A5: ECT (A/D 8) at the top rail for 20 s stores P0118 at once (record 0x049A, table
/// 1:80A8 + 0x0A), beside the codes its bench stores anyway.
#[test]
fn stored_codes_after_a_fault_ngic9() {
    let Some(mut s) = load(NGIC9A5) else { return };
    run(&mut s, 2.0);
    let before = stored(&mut s);
    assert!(!before.contains(&"P0118".to_string()), "{before:?}");
    s.execute(Command::SetAd { channel: 8, counts: 1023 }).unwrap();
    run(&mut s, 20.0);
    assert_eq!(table_code(&s, 0x80A8, 0x0490, 0x049A), 0x0118, "the strategy's own table");
    assert_eq!(index_of(&mut s, "P0118"), Some((0x049A - 0x0490) / 2), "read from record 0x049A");
    assert_eq!(s.cpu().unwrap().bus.peek8(0x049A) & 0x02, 0x02, "the record's stored bit");
}

/// FTE1: ECT at the top rail with the PIP at 1000 rpm marks P0118 pending (record 0x0906) in the
/// first drive cycle and stores it in the second; the test carries the RAM the ROM leaves
/// uncleared (0x075C-0x0BFF, the records among it) across a reset as KAM would (FTE1's ledger gives
/// no KAM range yet). P1000 (record 0x09F2) is stored at once.
#[test]
fn stored_codes_after_a_fault_fte1() {
    let Some(mut s) = load(FTE1) else { return };
    let cycle = |s: &mut Session| {
        s.execute(Command::SetPipRpm { rpm: 1000.0, pips_per_rev: None }).unwrap();
        s.execute(Command::SetAd { channel: 8, counts: 1023 }).unwrap();
        run(s, 30.0);
    };
    cycle(&mut s);
    let first = stored(&mut s);
    assert!(first.contains(&"P1000".to_string()) && !first.contains(&"P0118".to_string()), "pending only in cycle one: {first:?}");
    assert_eq!(table_code(&s, 0x5942, 0x0900, 0x0906), 0x0118);
    let kam: Vec<u8> = (0x075Cu16..0x0C00).map(|a| s.cpu().unwrap().bus.peek8(a)).collect();
    s.execute(Command::Reset).unwrap();
    for (i, chunk) in kam.chunks(256).enumerate() {
        s.execute(Command::WriteRam { addr: 0x075C + 256 * i as u16, bytes: chunk.to_vec() }).unwrap();
    }
    cycle(&mut s);
    assert_eq!(index_of(&mut s, "P0118"), Some((0x0906 - 0x0900) / 2), "stored in cycle two, from record 0x0906: {:?}", stored(&mut s));
    assert_eq!(index_of(&mut s, "P1000"), Some((0x09F2 - 0x0900) / 2));
}

/// CBR2: from blank KAM, 20 s stores its body codes and P1000 with no input (its analogue inputs
/// come through the expander's converter, which the bench does not drive); each is its table's
/// word for its record.
#[test]
fn stored_codes_after_a_fault_cbr2() {
    let Some(mut s) = load(CBR2) else { return };
    run(&mut s, 1.0);
    assert_eq!(stored(&mut s), Vec::<String>::new(), "blank at first");
    run(&mut s, 19.0);
    for (want, word) in [("B1602", 0x9602), ("B1213", 0x9213), ("B1342", 0x9342), ("P1000", 0x1000)] {
        let i = index_of(&mut s, want).unwrap_or_else(|| panic!("{want} in {:?}", stored(&mut s)));
        let record = 0x0900 + 2 * i as u16;
        assert_eq!(table_code(&s, 0x8CD2, 0x0900, record), word, "{want}: the strategy's own table word");
        assert_eq!(s.cpu().unwrap().bus.peek8(record) & 0x20, 0x20, "{want}: record 0x{record:04X}'s stored bit");
    }
}

/// Without the `obd` capability the command is refused with the reason.
#[test]
fn stored_codes_need_obd() {
    let Some(rom) = common::required("GHAJ0/roms/ANTI.bin") else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "ANTI.bin".into(), image: rom, layout: None }).unwrap();
    let e = s.execute(Command::StoredCodes).unwrap_err();
    assert!(e.contains("does not declare `obd`"), "{e}");
}
