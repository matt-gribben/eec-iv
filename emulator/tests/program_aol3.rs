//! AOL3 only: see research/09-calibrations/CRAJ0/charge.md, A0. A read
//! watch on reset reaches this division even when the static walk does not.
//! No stimulus, calibration change or machine-state patch is needed.
mod common;

use eec_emu::debug::WatchOn;
use eec_emu::session::{Addr, Command, RunLength, Session, Value};

#[test]
fn direct_decode_agrees_with_a_stock_background_load_access() {
    let Some(image) = common::required("CRAJ0/roms/AOL3.BIN") else { return };
    let mut session = Session::new();
    let load = session.execute(Command::LoadAtRate { path: "AOL3".into(), image, layout: None, states_per_second: 7_000_000 }).unwrap();
    assert_eq!(load.get("identity").unwrap().get("calibration").and_then(Value::as_str), Some("7755a0f9c36527cb"));
    let query = Command::Operands { addr: Addr::banked(0, 0x7b4e) };
    let before = session.execute(query.clone()).unwrap();
    assert_eq!(before.get("executions").and_then(Value::as_i64), Some(0));
    assert_eq!(before.get("data_bank_source").and_then(Value::as_str), Some("startup"));
    assert_eq!(before.get("unresolved").and_then(Value::as_bool), Some(false));
    let reads = before.get("reads").unwrap().as_list().unwrap();
    assert!(reads.iter().any(|a| a.get("addr").and_then(Value::as_str) == Some("1:0x2756") && a.get("size").and_then(Value::as_i64) == Some(2)));
    session.execute(Command::Watch {
        addr: Addr::banked(1, 0x2756), len: 2, on: WatchOn::Read, condition: Some("bank==0 && pc==0x7b52".into()),
    }).unwrap();
    let run = session.execute(Command::Run(RunLength::Instructions(500_000))).unwrap();
    let stop = run.get("stop").unwrap_or_else(|| panic!("no read by the background divide: {run:?}"));
    assert_eq!(stop.get("by").and_then(Value::as_str), Some("0:0x7B4E"));
    assert_eq!(stop.get("addr").and_then(Value::as_str), Some("1:0x2756"));
    assert_eq!(session.execute(query).unwrap().get("executions").and_then(Value::as_i64), Some(1));
    // If the walk improves, the same read should still occur.
    let info = session.execute(Command::Info).unwrap();
    assert_eq!(info.get("fetch_pc"), run.get("pc"));
    assert_eq!(info.get("edits").and_then(Value::as_i64), Some(0));
}
