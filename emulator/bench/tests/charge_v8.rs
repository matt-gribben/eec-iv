//! Independent local-image runs of the same programmable brake. Neither
//! image, the instruction log nor any calibration contents are test data.
use eec_bench::handle_line;
use eec_emu::session::Session;
use serde_json::{json, Value};
use std::path::Path;

fn ask(s: &mut Session, q: &Value) -> Value {
    let r = handle_line(s, &q.to_string(), Path::new(".")).unwrap();
    assert_eq!(r["ok"], true, "{}", r["error"]);
    if q["cmd"] == "run" {
        assert_eq!(r["illegal"], 0);
        assert_eq!(r["watchdog_resets"], 0);
    }
    r
}

fn replay(
    strategy: &str,
    var: &str,
    engine: &str,
    feedback: bool,
    target: u64,
    at: usize,
) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
    let read = |name: &str| std::fs::read_to_string(root.join(strategy).join(name)).unwrap();
    let mut plan: Value = serde_json::from_str(&read("experiment.json")).unwrap();
    plan["load"]["path"] = json!(std::env::var(var).unwrap());
    let mut s = Session::new();
    s.use_no_ledgers();
    let image = ask(&mut s, &plan["load"]);
    assert_eq!(image["edits"], 0);
    assert_eq!(image["ledger_state"], "none");
    ask(
        &mut s,
        &json!({"cmd":"charge_plant","profile":read("charge.toml")}),
    );
    let cell = format!("{}\n{}", read("cell.toml"), read("../v8-brake.toml"));
    ask(
        &mut s,
        &json!({"cmd":"charge_engine","engine":engine,"cell":cell}),
    );
    for q in plan["stimulus"].as_array().unwrap() {
        ask(&mut s, q);
    }
    if feedback {
        ask(&mut s, &plan["feedback"]);
    }
    let obs = &plan["observe"];
    ask(&mut s, if obs.is_array() { &obs[1] } else { obs });
    let mut fills = Vec::<Value>::new();
    let mut example = Value::Null;
    for n in 1..=64 {
        let stop = ask(&mut s, &plan["sample"][0]);
        assert_eq!(stop["stop"]["kind"], "watchpoint");
        let c = ask(&mut s, &json!({"cmd":"charge"}));
        assert_eq!(c["publications"], n);
        assert_eq!(c["rejected"], 0);
        let f = &c["fill"];
        let saved = &c["saved_copy"];
        let t = saved["read_states"].as_u64().unwrap();
        assert!(t < saved["states"].as_u64().unwrap());
        assert!(saved["states"].as_u64().unwrap() < f["states"].as_u64().unwrap());
        assert!(f["source_states"].as_u64().unwrap() < f["states"].as_u64().unwrap());
        if let Some(prior) = fills
            .iter()
            .rev()
            .find(|v| v["states"].as_u64().unwrap() <= t)
        {
            assert_eq!(saved["fill_states"], prior["states"]);
            for k in ["raw", "source_states", "source_writer"] {
                assert_eq!(saved[k], prior[k]);
            }
        } else {
            assert_eq!(saved["raw"], 2097);
            assert!(saved["fill_states"].is_null() && saved["source_states"].is_null());
        }
        if n == at {
            assert_eq!(saved["raw"], f["raw"]);
            assert_ne!(saved["source_states"], f["source_states"]);
            example = c.clone();
        }
        fills.push(f.clone());
        if n == 8 {
            ask(
                &mut s,
                &json!({"cmd":"set_ext","channel":1,"counts":target}),
            );
        }
    }
    let rows = ask(&mut s, &json!({"cmd":"charge_sectors"}));
    let history = rows["sectors"].as_array().unwrap();
    assert_eq!(history.len(), 32);
    for row in history {
        let rpm = row["start_rpm"].as_f64().unwrap();
        let k = (rpm / 600.0).floor();
        // The knots have 8*k^2 Nm. Interpolate, do not square current rpm.
        let nm = 8.0 * (k * k + (2.0 * k + 1.0) * (rpm / 600.0 - k));
        assert!((nm * std::f64::consts::FRAC_PI_2 - row["load_j"].as_f64().unwrap()).abs() < 1e-8);
    }
    example
}

#[test]
#[ignore = "set AOL3_ROM to the bare stock R1 image"]
fn alternate_air_can_hide_a_new_calculation_under_brake_feedback() {
    let engine = include_str!("../../definitions/engines/ford-modular-4.6-dohc-4v.toml");
    let c = replay("CRAJ0", "AOL3_ROM", engine, true, 32768, 16);
    assert_eq!(c["fill"]["raw"], 4612);
    assert_eq!(c["fill"]["source_states"], 3060571);
    assert_eq!(c["saved_copy"]["source_states"], 2744496);
    assert_eq!(c["saved_copy"]["fill_states"], c["shaft"]["latched_states"]);
}

#[test]
#[ignore = "set ODAL1FA_ROM to the bare compact R6 image"]
fn background_copy_keeps_the_older_alternate_calculation_on_the_motored_bench() {
    let engine = include_str!("../../definitions/engines/ford-modular-5.4-sohc-3v.toml");
    let c = replay("ODAL1FA", "ODAL1FA_ROM", engine, false, 16384, 29);
    assert_eq!(c["fill"]["raw"], 5700);
    assert_eq!(c["fill"]["source_states"], 4962420);
    assert_eq!(c["saved_copy"]["source_states"], 4495311);
    assert_eq!(c["saved_copy"]["fill_states"], c["shaft"]["latched_states"]);
}
