//! R1 only. Fetch the profile at run time; no research data in the binary.
use eec_bench::{handle_line, replay};
use eec_emu::charge::ChargeProfile;
use eec_emu::session::{Command, Session};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/CRAJ0")
}

fn profile() -> String {
    std::fs::read_to_string(data().join("charge.toml")).unwrap()
}

fn line(s: &mut Session, q: Value) -> Value {
    handle_line(s, &q.to_string(), Path::new(".")).unwrap()
}

fn ask(s: &mut Session, q: Value) -> Value {
    let r = line(s, q);
    assert_eq!(r["ok"], true, "{r}");
    if r["cmd"] == "run" {
        assert_eq!(r["illegal"], 0);
        assert_eq!(r["watchdog_resets"], 0);
    }
    r
}

fn read(s: &mut Session, expr: &str) -> u64 {
    let v = ask(s, json!({"cmd":"eval","expr":expr}))["value"]
        .as_f64()
        .unwrap();
    assert_eq!(v, v as u64 as f64);
    v as u64
}

fn load(image: &str, rate: u64) -> Session {
    let mut s = Session::new();
    s.use_no_ledgers();
    let r = ask(
        &mut s,
        json!({"cmd":"load","path":data().join("roms").join(image),"states_per_second":rate}),
    );
    assert_eq!(r["size"], 262144);
    // The explicit corpus path discovers the neighbouring group even
    // with no installed library. Test the bare image separately below.
    assert_eq!(r["ledger_state"], "beside");
    assert_eq!(r["edits"], 0);
    assert_eq!(r["states_per_second"], rate);
    s
}

#[test]
fn external_profile_declares_reference_geometry() {
    let p = ChargeProfile::parse(&profile()).unwrap();
    assert_eq!((p.cylinders, p.litres, p.valves_per_cylinder), (8, 4.6, 4));
}

#[test]
fn a_shared_code_key_is_not_a_calibration_or_clock_match() {
    for (image, rate, reason) in [
        ("LAQ2.BIN", 7_000_000, "image identity"),
        ("AOL3.BIN", 9_000_000, "machine clock"),
    ] {
        let mut s = load(image, rate);
        let r = line(&mut s, json!({"cmd":"charge_plant","profile":profile()}));
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains(reason), "{r}");
        assert_eq!(ask(&mut s, json!({"cmd":"charge"}))["attached"], false);
    }
}

fn air() -> Session {
    let mut s = load("AOL3.BIN", 7_000_000);
    ask(&mut s, json!({"cmd":"charge_plant","profile":profile()}));
    s
}

fn seed(s: &mut Session) {
    ask(s, json!({"cmd":"run","instructions":200000}));
    assert_eq!(ask(s, json!({"cmd":"charge"}))["publications"], 0);
    ask(s, json!({"cmd":"set_ext","channel":1,"counts":24576}));
    ask(s, json!({"cmd":"set_pip_rpm","rpm":1200,"pips_per_rev":4}));
    ask(
        s,
        json!({"cmd":"set_hsi_pulse","pin":6,"high_states":612500,"low_states":87500}),
    );
}

fn observe(s: &mut Session) {
    ask(
        s,
        json!({"cmd":"watch","addr":"0x01A0","len":2,"on":"write","condition":"bank==0 && pc==0x4034"}),
    );
}

fn sample(s: &mut Session, n: u64) -> Value {
    let r = ask(s, json!({"cmd":"run","instructions":400000}));
    assert_eq!(r["stop"]["by"], "0:0x4031");
    assert_eq!(r["pc"], "0:0x4034");
    let c = ask(s, json!({"cmd":"charge"}));
    assert_eq!(c["publications"], n);
    assert_eq!(c["rejected"], 0);
    let f = &c["fill"];
    let (arm, expr) = if read(s, "byte[0x9A]") & 128 != 0 {
        ("crank", "word[0x02AA]")
    } else if read(s, "byte[0xAB]") & 1 != 0 {
        ("alternate", "word[0x02A8]")
    } else {
        ("normal", "word[0x029E]")
    };
    let raw = read(s, expr);
    assert_eq!(raw, read(s, "word[0x01A0]"));
    assert_eq!(f["raw"], raw);
    assert_eq!(f["source"], arm);
    assert_eq!(f["reference"], 6514);
    assert_eq!(f["load_q15"], (raw * 32768 / 6514).min(65535));
    assert_eq!(f["age_states"], 0);
    assert_eq!(f["speed_raw"], read(s, "word[0x011C]"));
    assert!(
        (f["grams_inferred"].as_f64().unwrap() - raw as f64 * 453.59237 / 4194304.0).abs() < 1e-12
    );
    c
}

#[test]
fn live_sample_is_neither_meter_nor_background_copy() {
    let mut s = air();
    let mut bare = Session::new();
    bare.use_no_ledgers();
    bare.execute(Command::LoadAtRate {
        path: "AOL3".into(),
        image: std::fs::read(data().join("roms/AOL3.BIN")).unwrap(),
        layout: None,
        states_per_second: 7_000_000,
    })
    .unwrap();
    assert_eq!(
        ask(&mut bare, json!({"cmd":"info"}))["ledger_state"],
        "none"
    );
    ask(&mut bare, json!({"cmd":"charge_plant","profile":profile()}));
    seed(&mut bare);
    observe(&mut bare);
    seed(&mut s);
    observe(&mut s);
    for n in 1..=16 {
        let c = sample(&mut s, n);
        assert_eq!(sample(&mut bare, n), c);
        let f = &c["fill"];
        if n == 1 {
            assert!(f["speed_states"].is_null());
            assert_eq!(f["speed_raw"], 0);
            assert_eq!(f["raw"], 1979);
        } else {
            assert_eq!(c["speed_update"]["states"], f["speed_states"]);
            assert_eq!(
                f["speed_states"].as_u64().unwrap() + f["speed_age_states"].as_u64().unwrap(),
                f["states"].as_u64().unwrap()
            );
        }
        if n == 2 {
            assert_eq!(f["speed_raw"], 4798);
        }
        if n == 9 {
            assert_eq!(f["raw"], 2206);
        }
        if n == 11 {
            assert_eq!(read(&mut s, "word[0x019E]"), 2162);
            assert_eq!(read(&mut s, "word[0x02A0]"), 3124);
            assert_eq!(f["raw"], 4612);
            assert_eq!(f["load_q15"], 23200);
        }
    }
}

fn begin(feedback: bool, load_nm: u32, rpm: u64) -> (Session, Value) {
    begin_with_speed_policy(feedback, load_nm, rpm, None)
}

#[test]
fn interrupted_alternate_store_is_older_than_the_resume_breakpoint() {
    let (mut s, _) = begin(true, 200, 1200);
    for n in 1..=44 {
        sample(&mut s, n);
    }
    let hit = |s: &mut Session, addr: &str| {
        ask(s, json!({"cmd":"break","addr":addr}));
        assert_eq!(ask(s, json!({"cmd":"run","instructions":400000}))["pc"], addr);
        read(s, "states")
    };
    let before = hit(&mut s, "0:0x7DA7");
    assert_eq!(read(&mut s, "R34"), 4612);
    assert_eq!(ask(&mut s, json!({"cmd":"step"}))["pc"], "0:0x20DF");
    assert_eq!(read(&mut s, "word[0x02A8]"), 4612);
    let entered = read(&mut s, "states");
    let resumed = hit(&mut s, "0:0x7DAB");
    assert_eq!(entered - before, 28);
    assert_eq!(resumed - entered, 991);
    for n in 45..=48 {
        let c = sample(&mut s, n);
        assert_eq!(c["fill"]["source_writer"], "0:0x7DA7");
        assert_eq!(c["fill"]["source_states"], before + 7);
        assert_eq!(c["fill"]["source_states"], resumed - 1012);
    }
}

fn begin_with_speed_policy(
    feedback: bool,
    load_nm: u32,
    rpm: u64,
    max_speed_age_ms: Option<u32>,
) -> (Session, Value) {
    let mut plan: Value =
        serde_json::from_str(&std::fs::read_to_string(data().join("experiment.json")).unwrap())
            .unwrap();
    assert!(plan["load"].get("path").is_none());
    plan["load"]["path"] = json!(data().join("roms/AOL3.BIN"));
    let mut s = Session::new();
    s.use_no_ledgers();
    let loaded = ask(&mut s, plan["load"].clone());
    assert_eq!(loaded["identity"]["calibration"], "7755a0f9c36527cb");
    assert_eq!(loaded["edits"], 0);
    assert_eq!(loaded["states_per_second"], 7_000_000);
    ask(&mut s, json!({"cmd":"charge_plant","profile":profile()}));
    let engine = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../definitions/engines/ford-modular-4.6-dohc-4v.toml"),
    )
    .unwrap();
    let mut cell = std::fs::read_to_string(data().join("cell.toml")).unwrap();
    cell.push('\n');
    if let Some(ms) = max_speed_age_ms {
        cell.push_str(&format!("max_speed_age_ms = {ms}\n"));
    }
    let shaft = std::fs::read_to_string(data().join("shaft.toml")).unwrap();
    assert_eq!(shaft.matches("load_nm = 200").count(), 1);
    cell.push_str(&shaft.replacen("load_nm = 200", &format!("load_nm = {load_nm}"), 1));
    ask(
        &mut s,
        json!({"cmd":"charge_engine","engine":engine,"cell":cell}),
    );
    let period = 7_000_000 * 60 / (4 * rpm);
    assert_eq!(period * 4 * rpm, 7_000_000 * 60);
    for q in plan["stimulus"].as_array_mut().unwrap() {
        if q["cmd"] == "set_pip_rpm" {
            q["rpm"] = json!(rpm);
        } else if q["cmd"] == "set_hsi_pulse" {
            q["high_states"] = json!(period * 7);
            q["low_states"] = json!(period);
        }
        ask(&mut s, q.clone());
    }
    if feedback {
        ask(&mut s, plan["feedback"].clone());
    }
    ask(&mut s, plan["observe"].clone());
    (s, plan)
}

fn reference_plant(feedback: bool) -> Vec<Value> {
    let (mut s, plan) = begin(feedback, 200, 1200);
    let mut points = Vec::new();
    assert_eq!(plan["after"], 8);
    assert_eq!(plan["samples"], 64);
    // Only the first 16 of the 64 observations are needed for the two
    // selection changes and handoff. Replay this prefix from reset.
    for n in 1..=16 {
        let rows: Vec<_> = plan["sample"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| ask(&mut s, q.clone()))
            .collect();
        let [stop, c, crank, alt, a, b, d, live, _saved, meter, speed, writers] = rows.as_slice()
        else {
            panic!("sample shape")
        };
        assert_eq!(stop["stop"]["by"], "0:0x4031");
        assert_eq!(stop["pc"], "0:0x4034");
        assert_eq!(c["publications"], n);
        assert_eq!(c["rejected"], 0);
        assert_eq!(c["feedback_active"], feedback && n >= 2);
        let value = |r: &Value| r["value"].as_f64().unwrap() as u64;
        let (arm, raw) = if value(crank) & 128 != 0 {
            ("crank", value(a))
        } else if value(alt) & 1 != 0 {
            ("alternate", value(b))
        } else {
            ("normal", value(d))
        };
        let f = &c["fill"];
        assert_eq!(f["source"], arm);
        assert_eq!(f["raw"], raw);
        assert_eq!(value(live), raw);
        assert_eq!(f["speed_raw"], value(speed));
        assert_eq!(f["age_states"], 0);
        assert_eq!(f["load_q15"], (raw * 32768 / 6514).min(65535));
        let shaft = &c["shaft"];
        if n == 1 {
            assert_eq!(c["engine"]["status"], "stopped");
            assert_eq!(shaft["status"], "waiting");
            assert!(f["speed_states"].is_null());
        } else {
            assert_eq!(c["engine"]["status"], "conditional");
            assert_eq!(shaft["status"], "running");
            let writes = writers["writes"].as_array().unwrap();
            assert_eq!(writes.len(), 2);
            assert!(writes.iter().all(|w| w["pc"] == "8:0x4006"));
            assert_eq!(c["speed_update"]["states"], f["speed_states"]);
            assert_eq!(c["speed_update"]["writer"], "8:0x4006");
            assert_eq!(f["speed_age_now_states"], f["speed_age_states"]);
            assert_eq!(f["speed_writer"], "8:0x4006");
            let kg = raw as f64 * 0.45359237 / 4194304.0;
            assert!((c["engine"]["point"]["air_kg"].as_f64().unwrap() - kg).abs() < 1e-14);
            let x = |k: &str| shaft[k].as_f64().unwrap();
            let start = 0.5 * (1199.5 * std::f64::consts::PI / 30.0).powi(2);
            assert!((x("kinetic_j") - start - x("brake_j") + x("load_j")).abs() < 1e-8);
            assert!((x("load_j") - 200.0 * x("angle_deg").to_radians()).abs() < 1e-9);
            assert_eq!(shaft["completed"], (x("angle_deg") / 90.0).floor() as u64);
        }
        if n == 8 {
            let step = ask(&mut s, plan["step"].clone());
            assert_eq!(step["applied"], true);
            assert_eq!(step["seen"], 32768);
        }
        if n == 9 {
            assert_eq!(arm, "normal");
            assert_eq!(raw, if feedback { 2864 } else { 2793 });
            assert_eq!(value(meter), if feedback { 6484 } else { 6073 });
            assert_eq!(shaft["latched_raw"], 1979);
        }
        if n == 10 {
            assert_eq!(shaft["latched_raw"], if feedback { 2864 } else { 2793 });
            let count = if feedback { 8 } else { 7 };
            assert_eq!(shaft["completed"], count);
            let air = f64::from(count * 1979) * 0.45359237 / 4194304.0;
            assert!((shaft["air_kg"].as_f64().unwrap() - air).abs() < 1e-14);
        }
        points.push(c.clone());
    }
    let log = ask(&mut s, json!({"cmd":"log"}));
    assert_eq!(log["truncated"], false);
    let mut fresh = Session::new();
    let result = replay(
        &mut fresh,
        log.to_string().as_bytes(),
        std::io::sink(),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(result.errors, 0);
    for cmd in ["charge", "inputs"] {
        let q = json!({"cmd":cmd});
        assert_eq!(ask(&mut fresh, q.clone()), ask(&mut s, q));
    }
    points
}

#[test]
fn meter_step_changes_live_mass_before_the_next_shaft_latch() {
    let fixed = reference_plant(false);
    let coupled = reference_plant(true);
    assert_eq!(fixed[1]["shaft"], coupled[1]["shaft"]);
    assert_eq!(fixed[10]["fill"]["source"], "normal");
    assert_eq!(coupled[10]["fill"]["source"], "alternate");
    assert_eq!(fixed[15]["fill"]["speed_raw"], 4798);
    assert_eq!(coupled[15]["fill"]["speed_raw"], 4416);
    assert_eq!(fixed[15]["shaft"]["completed"], 13);
    assert_eq!(coupled[15]["shaft"]["completed"], 14);
}

#[test]
fn speed_divisor_matches_applied_rising_edges_even_under_changing_load_speed() {
    for feedback in [false, true] {
        let (mut s, _) = begin(feedback, 200, 1200);
        ask(&mut s, json!({"cmd":"unwatch"}));
        ask(&mut s, json!({"cmd":"break","addr":"8:0x3FF2"}));
        ask(&mut s, json!({"cmd":"break","addr":"8:0x3FFD"}));
        ask(
            &mut s,
            json!({"cmd":"watch","addr":"0x011C","len":2,"on":"write",
                  "condition":"bank==8 && pc==0x4009"}),
        );
        let mut different_falling = 0;
        let mut different_rounding = 0;
        let mut previous = 0;
        for _ in 0..12 {
            let run = json!({"cmd":"run","instructions":400000});
            assert_eq!(ask(&mut s, run.clone())["pc"], "8:0x3FF2");
            let num = read(&mut s, "R34") + (read(&mut s, "R36") << 16);
            assert_eq!(num, 13125000);
            assert_eq!(ask(&mut s, run.clone())["pc"], "8:0x3FFD");
            let divisor = read(&mut s, "R38") + (read(&mut s, "R3A") << 16);
            let pins = ask(&mut s, json!({"cmd":"inputs"}));
            let crank = pins["hsi_activity"]
                .as_array()
                .unwrap()
                .iter()
                .find(|pin| pin["pin"] == 0)
                .unwrap();
            assert!(crank["total"].as_u64().unwrap() > previous);
            previous = crank["total"].as_u64().unwrap();
            let times = |high: bool| {
                let pair: Vec<_> = crank["recent"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|e| e["high"] == high)
                    .map(|e| e["states"].as_u64().unwrap())
                    .collect();
                assert_eq!(pair.len(), 2);
                (pair[0], pair[1])
            };
            let (a, b) = times(true);
            let (c, d) = times(false);
            assert_eq!(divisor, b / 32 - a / 32);
            if !feedback {
                assert_eq!(b - a, 87500);
                assert_eq!(d - c, 87500);
            }
            different_falling += usize::from(divisor != d / 32 - c / 32);
            different_rounding += usize::from(divisor != (b - a) / 32);
            let written = ask(&mut s, run);
            assert_eq!(written["stop"]["by"], "8:0x4006");
            assert_eq!(written["pc"], "8:0x4009");
            let speed = ask(&mut s, json!({"cmd":"charge"}));
            assert_eq!(speed["speed_update"]["raw"], num / divisor);
            assert_eq!(read(&mut s, "word[0x011C]"), num / divisor);
            assert!(speed["speed_update"]["states"].as_u64().unwrap() > b);
        }
        assert_eq!(different_falling, if feedback { 11 } else { 5 });
        assert_eq!(different_rounding, if feedback { 5 } else { 4 });
    }
}

#[test]
fn a_late_speed_clear_is_not_another_fill_or_a_mechanical_stall() {
    let (mut s, plan) = begin(true, 350, 1200);
    for n in 1..=45 {
        let run = ask(&mut s, plan["sample"][0].clone());
        assert_eq!(run["stop"]["by"], "0:0x4031");
        if n == 8 {
            assert_eq!(ask(&mut s, plan["step"].clone())["seen"], 32768);
        }
    }
    let last = ask(&mut s, json!({"cmd":"charge"}));
    assert_eq!(last["shaft"]["status"], "running");
    assert_eq!(last["fill"]["speed_raw"], 1571);
    assert_eq!(last["fill"]["raw"], 4595);
    assert_eq!(last["max_age_states"], 350000);
    ask(
        &mut s,
        json!({"cmd":"watch","on":"write","addr":"0x011C","len":2}),
    );
    let mut frozen = Value::Null;
    let mut frozen_pins = Value::Null;
    let mut previous = last["fill"]["states"].as_u64().unwrap();
    for n in 0..4 {
        let stop = ask(&mut s, json!({"cmd":"run","instructions":1200000}));
        let (by, pc, raw) = if n == 0 {
            ("8:0x4006", "8:0x4009", 1376)
        } else {
            ("8:0x3F99", "8:0x3F9B", 0)
        };
        assert_eq!(stop["stop"]["by"], by);
        assert_eq!(stop["pc"], pc);
        assert_eq!(read(&mut s, "word[0x011C]"), raw);
        let c = ask(&mut s, json!({"cmd":"charge"}));
        let inputs = ask(&mut s, json!({"cmd":"inputs"}));
        assert_eq!(inputs["owned_hsi"], 65);
        assert_eq!(c["feedback_active"], true);
        assert!(inputs["waves"].as_array().unwrap().is_empty());
        let activity = &inputs["hsi_activity"];
        assert_eq!(activity[0]["pin"], 0);
        assert_eq!(activity[1]["pin"], 6);
        assert_eq!(activity[1]["total"], 10);
        assert_eq!(c["publications"], 45);
        assert_eq!(c["rejected"], 0);
        let update = &c["speed_update"];
        assert_eq!(update["writer"], by);
        assert_eq!(update["raw"], raw);
        assert_eq!(update["age_states"], 0);
        let now = update["states"].as_u64().unwrap();
        assert_eq!(
            c["fill"]["speed_age_now_states"],
            now - last["fill"]["speed_states"].as_u64().unwrap()
        );
        assert!(now > previous);
        previous = now;
        for key in [
            "raw",
            "states",
            "speed_raw",
            "speed_states",
            "speed_age_states",
            "speed_writer",
        ] {
            assert_eq!(c["fill"][key], last["fill"][key]);
        }
        if n == 0 {
            assert_eq!(c["shaft"]["status"], "running");
            assert_eq!(c["fill"]["age_states"], 16519);
            assert_eq!(activity[0]["total"], 92);
        } else {
            assert_eq!(c["shaft"]["status"], "stale");
            assert_eq!(
                c["shaft"]["stale_after_states"],
                last["fill"]["states"].as_u64().unwrap() + 350000
            );
            assert_eq!(c["engine"]["status"], "stale");
            assert!(c["engine"]["point"].is_null());
            assert_eq!(c["shaft"]["completed"], 43);
            assert!(c["shaft"]["rpm"].as_f64().unwrap() > 0.0);
            assert!(c["fill"]["age_states"].as_u64().unwrap() > 350000);
            assert!(read(&mut s, "word[0x26]") >= 0x333);
            if n == 1 {
                frozen = c["shaft"].clone();
                frozen_pins = activity.clone();
                assert_eq!(activity[0]["total"], 93);
                let last_edge = &activity[0]["recent"][3];
                assert_eq!(last_edge["states"], 8418872);
                assert_eq!(last_edge["high"], false);
                let t = last_edge["states"].as_u64().unwrap();
                assert!(last["fill"]["states"].as_u64().unwrap() < t);
                assert!(t < frozen["stale_after_states"].as_u64().unwrap());
            }
            assert_eq!(c["shaft"], frozen);
            assert_eq!(*activity, frozen_pins);
        }
    }
}

#[test]
fn slow_seed_waits_for_a_recent_speed_without_extending_the_fill_limit() {
    let (mut s, _) = begin_with_speed_policy(true, 200, 240, Some(50));
    let (mut fixed, _) = begin(false, 200, 240);
    for n in 1..=3 {
        let c = sample(&mut s, n);
        let control = sample(&mut fixed, n);
        assert_eq!(c["fill"], control["fill"]);
        assert_eq!(c["speed_update"], control["speed_update"]);
        assert_eq!(c["max_age_states"], 350000);
        assert_eq!(c["max_speed_age_states"], 350000);
        assert!(control["max_speed_age_states"].is_null());
        assert_eq!(c["feedback_active"], n == 3);
        let inputs = ask(&mut s, json!({"cmd":"inputs"}));
        assert_eq!(inputs["owned_hsi"], 65);
        let waves = inputs["waves"].as_array().unwrap();
        if n < 3 {
            assert_eq!(waves.len(), 2);
            assert!(waves.iter().all(|w| w["source"] == "seed"));
            assert_eq!(c["shaft"]["status"], "waiting");
            assert!(c["engine"]["point"].is_null());
        }
        match n {
            1 => {
                assert!(c["fill"]["speed_age_now_states"].is_null());
                assert_eq!(c["engine"]["status"], "stopped");
            }
            2 => {
                assert_eq!(c["fill"]["speed_age_now_states"], 385267);
                assert_eq!(c["engine"]["status"], "speed_stale");
                assert_eq!(control["engine"]["status"], "conditional");
                assert_eq!(control["shaft"]["status"], "running");
            }
            _ => {
                assert!(waves.is_empty());
                assert_eq!(c["fill"]["speed_age_now_states"], 326806);
                assert_eq!(c["engine"]["status"], "conditional");
                assert_eq!(c["shaft"]["status"], "running");
                assert_eq!(c["shaft"]["origin_states"], c["fill"]["states"]);
                assert_eq!(control["shaft"]["status"], "stale");
            }
        }
    }
    let r = ask(&mut s, json!({"cmd":"run","instructions":400000}));
    assert!(r["stop"].is_null());
    let c = ask(&mut s, json!({"cmd":"charge"}));
    assert_eq!(c["publications"], 3);
    assert_eq!(c["shaft"]["status"], "stale");
    assert_eq!(c["shaft"]["stale_after_states"], 3436522 + 350000);
    assert_eq!(c["engine"]["status"], "stale");
    assert_eq!(c["fill"]["speed_age_states"], 326806);
    assert!(c["speed_update"]["states"].as_u64() > c["fill"]["states"].as_u64());
    assert_eq!(
        c["fill"]["speed_age_now_states"],
        c["fill"]["age_states"].as_u64().unwrap() + 326806
    );
}

#[test]
fn a_motor_driven_input_can_outlive_the_projected_shaft() {
    for (rpm, terminal, status) in [(300, 4, "stale"), (350, 9, "stalled")] {
        let (mut s, _) = begin(false, 200, rpm);
        let mut last = 0;
        let mut frozen = Value::Null;
        for n in 1..=terminal + 2 {
            let c = sample(&mut s, n);
            let at = c["fill"]["states"].as_u64().unwrap();
            let shaft = &c["shaft"];
            if n >= 2 {
                assert_eq!(c["engine"]["status"], "conditional");
                assert_eq!(c["fill"]["age_states"], 0);
                assert_eq!(c["fill"]["speed_writer"], "8:0x4006");
            }
            if n == terminal {
                assert_eq!(shaft["status"], status);
                if status == "stale" {
                    assert_eq!(at - last, 350009);
                    assert_eq!(shaft["stale_after_states"], at - 9);
                    assert!(shaft["rpm"].as_f64().unwrap() > 0.0);
                } else {
                    assert!(at - last < 350000);
                    assert_eq!(shaft["rpm"], 0.0);
                    assert!(shaft["stale_after_states"].is_null());
                }
                frozen = shaft.clone();
            } else if n > terminal {
                assert_eq!(*shaft, frozen);
            } else if n >= 2 {
                assert_eq!(shaft["status"], "running");
                assert!(shaft["stale_after_states"].is_null());
            }
            last = at;
        }
    }
}
