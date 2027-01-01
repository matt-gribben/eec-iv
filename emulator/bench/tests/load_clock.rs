//! The clock, short bank, image hash and independent input streams survive log replay.
use eec_bench::{handle_line, parse_command, replay};
use eec_emu::session::Session;
use serde_json::json;

#[test]
fn compact_clock_replays_without_a_ledger() {
    let base = std::env::temp_dir();
    let name = format!("eec-clock-{}.bin", std::process::id());
    let path = base.join(&name);
    let mut f = std::fs::File::create_new(&path).unwrap();
    std::io::Write::write_all(&mut f, &vec![0xff; 0x36000]).unwrap();
    drop(f);
    let mut s = Session::new();
    let mut req = json!({"cmd":"load","path":name,"bank_map":[0,9,1,8],"short_bank":1,"states_per_second":6250000});
    let loaded = handle_line(&mut s, &req.to_string(), &base).unwrap();
    assert_eq!(loaded["clock_source"], "load");
    assert_eq!(loaded["short_bank"], 1);
    for invalid in [json!(-1), json!(0), json!(6250000.5), json!(10000001), json!("bad")] {
        req["states_per_second"] = invalid;
        assert!(parse_command(&req, &base).is_err());
    }
    let mut pulse = json!({"cmd":"set_hsi_pulse","pin":4,"high_states":750,"low_states":250});
    let applied = handle_line(&mut s, &pulse.to_string(), &base).unwrap();
    assert_eq!(applied["hz"], 6250.0);
    for invalid in [json!(0), json!(-1), json!(8.5), json!(4294967296u64)] {
        pulse["low_states"] = invalid;
        assert!(parse_command(&pulse, &base).is_err());
    }
    // A driven zero is not the same as an unset channel. Change the external
    // word mid-run without changing the on-chip input or the HSI schedule.
    let ad = handle_line(&mut s, r#"{"cmd":"set_ad","channel":5,"counts":987}"#, &base).unwrap();
    assert_eq!(ad["ok"], true);
    for word in [0, 0x3421] {
        let ext = json!({"cmd":"set_ext","channel":5,"counts":word});
        let result = handle_line(&mut s, &ext.to_string(), &base).unwrap();
        assert_eq!(result["seen"], word);
        let run = handle_line(&mut s, r#"{"cmd":"run","instructions":100}"#, &base).unwrap();
        assert_eq!(run["instructions"], 100);
    }
    let log = handle_line(&mut s, r#"{"cmd":"log"}"#, &base).unwrap();
    assert!(log["commands"][0]["image_hash"].is_string());
    let words: Vec<_> = log["commands"].as_array().unwrap().iter()
        .filter(|c| c["cmd"] == "set_ext").map(|c| c["counts"].as_u64().unwrap()).collect();
    assert_eq!(words, [0, 0x3421]);
    let mut fresh = Session::new();
    let r = replay(&mut fresh, log.to_string().as_bytes(), &mut Vec::new(), &base).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(r.errors, 0);
    assert_eq!(fresh.cpu().unwrap().states_per_second(), 6_250_000);
    assert_eq!(fresh.now_s(), s.now_s());
    // Every 8065 load records its initial expander setup, including a load
    // made by replay. Compare the load contract and machine, not log lengths.
    assert_eq!(fresh.log()[0], s.log()[0]);
    let info = r#"{"cmd":"info"}"#;
    assert_eq!(handle_line(&mut fresh, info, &base), handle_line(&mut s, info, &base));
    assert_eq!(fresh.current_image(), s.current_image());
    let inputs = r#"{"cmd":"inputs"}"#;
    let restored = handle_line(&mut fresh, inputs, &base).unwrap();
    assert_eq!(restored, handle_line(&mut s, inputs, &base).unwrap());
    assert_eq!(restored["converter"]["requested"][5], 0x3421);
    assert_eq!(restored["converter"]["seen"][5], 0x3421);
    assert_eq!(restored["ad"][5], 987);
    assert_eq!(fresh.cpu().unwrap().bus.periph.hsi_pulse_low(4), 250);
}
