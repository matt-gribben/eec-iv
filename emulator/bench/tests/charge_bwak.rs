//! Stock compact R2, separate from the two race images and full export.
use eec_bench::{handle_line, parse_command, replay};
use eec_emu::charge::ChargeProfile;
use eec_emu::session::Session;
use serde_json::{json, Value};
use std::path::Path;

#[path = "../../tests/charge_data/mod.rs"]
mod charge_data;
use charge_data::Scenario;
const DATA: Scenario = Scenario(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../research/09-calibrations/BWAK3N2"
));
const ENGINE: &str = include_str!("../../definitions/engines/ford-duratec-3.0-24v-v6.toml");

#[test]
fn step_recipe_keeps_the_two_converters_and_clocks_distinct() {
    let plan: Value = serde_json::from_str(&DATA.read("experiment.json")).unwrap();
    assert!(plan["load"].get("path").is_none());
    assert_eq!(plan["load"]["image_hash"], "fnv1a64:8b37c7ba93993560");
    assert_eq!(plan["load"]["states_per_second"], 8_000_000);
    assert_eq!(plan["load"]["bank_map"], json!([0, 1, 9, 8]));
    assert_eq!(plan["load"]["short_bank"], 1);
    assert_eq!(plan["after"], 10);
    assert_eq!(plan["samples"], 46);
    assert_eq!(
        plan["stimulus"][3],
        json!({"cmd":"set_ext","channel":1,"counts":24576})
    );
    assert_eq!(
        plan["step"],
        json!({"cmd":"set_ad","channel":8,"counts":256})
    );
    for group in ["stimulus", "sample"] {
        for q in plan[group].as_array().unwrap() {
            parse_command(q, Path::new(".")).unwrap();
        }
    }
    for key in ["feedback", "observe", "step"] {
        parse_command(&plan[key], Path::new(".")).unwrap();
    }
}

#[test]
fn stock_profile_has_six_cylinders_and_an_explicit_gate() {
    let p = ChargeProfile::parse(&DATA.read("charge.toml")).unwrap();
    assert_eq!((p.cylinders, p.valves_per_cylinder, p.litres), (6, 4, 3.0));
    // A missing half of a guard is not an unconditional selector.
    assert!(ChargeProfile::parse(&DATA.read("charge.toml").replace(", bit = 7", "")).is_err());
}

fn ask(s: &mut Session, q: Value) -> Value {
    let r = handle_line(s, &q.to_string(), Path::new(".")).unwrap();
    assert_eq!(r["ok"], true, "{}: {}", q["cmd"], r["error"]);
    if q["cmd"] == "run" {
        assert_eq!(r["illegal"], 0);
        assert_eq!(r["watchdog_resets"], 0);
    }
    r
}

fn read(s: &mut Session, expr: &str) -> f64 {
    ask(s, json!({"cmd":"eval","expr":expr}))["value"]
        .as_f64()
        .unwrap()
}

fn at(s: &mut Session, addr: &str) {
    ask(s, json!({"cmd":"break","addr":addr}));
    let r = ask(s, json!({"cmd":"run","instructions":300000}));
    assert_eq!(r["stop"]["addr"], addr);
    ask(s, json!({"cmd":"unbreak"}));
}

fn watch(s: &mut Session, addr: &str, condition: &str, writer: &str) {
    ask(
        s,
        json!({"cmd":"watch","addr":addr,"on":"write","len":2,"condition":condition}),
    );
    let r = ask(s, json!({"cmd":"run","instructions":2000000}));
    assert_eq!(r["stop"]["by"], writer);
    assert_eq!(r["stop"]["addr"], addr);
    ask(s, json!({"cmd":"unwatch"}));
}

fn foreground(s: &mut Session, expected: u64) -> Value {
    watch(s, "0x0156", "bank==0 && pc==0x4FEA", "0:0x4FE7");
    let c = ask(s, json!({"cmd":"charge"}));
    let f = &c["fill"];
    assert_eq!(c["rejected"], 0);
    assert_eq!(f["age_states"], 0);
    assert_eq!(f["source"], "crank");
    assert_eq!(read(s, "byte[0xCA] & 128"), 128.0);
    assert_eq!(read(s, "word[0x1214]"), expected as f64);
    assert_eq!(read(s, "word[0x0156]"), expected as f64);
    assert_eq!(f["raw"], expected);
    assert_eq!(f["reference"], 5625);
    let ratio = (expected * 32768 / 5625).min(65535);
    assert_eq!(f["load_q15"], ratio);
    let grams = expected as f64 * 453.59237 / 4194304.0;
    assert!((f["grams_inferred"].as_f64().unwrap() - grams).abs() < 1e-12);
    watch(s, "0x1288", "bank==0 && pc==0x5105", "0:0x5101");
    assert_eq!(read(s, "word[0x1288]"), ratio as f64);
    c
}

fn stock() -> Session {
    let path = std::env::var("BWAK3N2_ROM").unwrap();
    let mut s = Session::new();
    s.use_no_ledgers();
    let plan: Value = serde_json::from_str(&DATA.read("experiment.json")).unwrap();
    let mut request = plan["load"].clone();
    request["path"] = json!(path);
    let load = ask(&mut s, request);
    assert_eq!(load["states_per_second"], 8_000_000);
    assert_eq!(load["edits"], 0);
    assert_eq!(load["identity"]["calibration"], "0233d5ba1598f3d4");
    assert_eq!(load["ledger_state"], "none");
    ask(
        &mut s,
        json!({"cmd":"charge_plant","profile":DATA.read("charge.toml")}),
    );
    s
}

fn stimulus(s: &mut Session) {
    waves(s, 1600);
}

fn waves(s: &mut Session, rpm: u32) {
    let sector = 160_000_000 / rpm;
    ask(s, json!({"cmd":"set_ext","channel":1,"counts":24576}));
    ask(s, json!({"cmd":"set_pip_rpm","rpm":rpm,"pips_per_rev":3}));
    ask(
        s,
        json!({"cmd":"set_hsi_pulse","pin":6,"high_states":5*sector,"low_states":sector}),
    );
}

fn dyno(load: u32, rpm: u32) -> Session {
    let mut s = stock();
    let drive = DATA
        .shaft()
        .replace("load_nm = 150", &format!("load_nm = {load}"));
    ask(
        &mut s,
        json!({"cmd":"charge_engine","engine":ENGINE,"cell":format!("{}\n{drive}", DATA.cell())}),
    );
    ask(&mut s, json!({"cmd":"break","addr":"8:0x6A74"}));
    let start = ask(&mut s, json!({"cmd":"run","instructions":2200000}));
    assert_eq!(start["stop"]["addr"], "8:0x6A74");
    ask(&mut s, json!({"cmd":"unbreak"}));
    waves(&mut s, rpm);
    s
}

fn replay_endpoint(s: &mut Session) {
    let log = ask(s, json!({"cmd":"log"}));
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
        assert_eq!(
            ask(&mut fresh, json!({"cmd":cmd})),
            ask(s, json!({"cmd":cmd}))
        );
    }
}

// Stop directly after the tenth publication, before the downstream divide.
fn at_tenth(s: &mut Session) {
    let plan: Value = serde_json::from_str(&DATA.read("experiment.json")).unwrap();
    ask(s, plan["observe"].clone());
    for _ in 0..10 {
        let r = ask(s, plan["sample"][0].clone());
        assert_eq!(r["stop"]["by"], "0:0x4FE7");
    }
    ask(s, json!({"cmd":"unwatch"}));
    assert_eq!(ask(s, json!({"cmd":"charge"}))["publications"], 10);
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn signed_filter_updates_precede_the_lookup_and_source_completion() {
    // FL2: three diagnostic requests, including a zero delta and both signs.
    for (counts, target) in [(256, 18688_i64), (512, 11264), (768, 4608)] {
        let mut s = dyno(150, 1600);
        ask(&mut s, json!({"cmd":"charge_feedback","crank":0,"sync":6}));
        at_tenth(&mut s);
        ask(&mut s, json!({"cmd":"set_ad","channel":8,"counts":counts}));
        let mut prior = 11264_i64;
        for _ in 0..7 {
            at(&mut s, "9:0xB285");
            assert_eq!(read(&mut s, "word[0x0142]"), f64::from(counts * 64));
            assert_eq!(read(&mut s, "R36"), prior as f64);
            assert_eq!(read(&mut s, "R38"), target as f64);
            assert_eq!(read(&mut s, "R3A"), 1024.0);
            assert_eq!(read(&mut s, "byte[0xCB] & 1"), 0.0);
            let dt = read(&mut s, "word[0x01AC]") as i64;
            at(&mut s, "8:0x2BDD");
            assert_eq!(read(&mut s, "R42"), dt as f64);
            let gain = (dt << 16) / (dt + 1024);
            at(&mut s, "8:0x2BAF");
            assert_eq!(read(&mut s, "R3A"), gain as f64);
            // In this sample range every nonzero product exceeds one Q16 unit.
            let product = (target - prior) * gain;
            assert!(product == 0 || product.abs() >= 65536);
            prior += product / 65536;
            watch(&mut s, "0x0096", "bank==9 && pc==0xB28D", "9:0xB28A");
            assert_eq!(read(&mut s, "word[0x0096]"), prior as f64);
            at(&mut s, "8:0x6784");
            assert_eq!(read(&mut s, "byte[0x97]"), (prior >> 8) as f64);
            let curve = read(&mut s, "R3C") as u64;
            let multiplier = read(&mut s, "byte[0x084E]") as u64;
            let dividend = curve * 5625 * multiplier / 256;
            watch(&mut s, "0x1214", "bank==8 && pc==0x67A9", "8:0x67A5");
            let t = ask(&mut s, json!({"cmd":"info"}))["states"].clone();
            assert_eq!(read(&mut s, "R42"), (dividend % 30592) as f64);
            let q = foreground(&mut s, dividend / 30592);
            assert_eq!(q["fill"]["source_states"], t);
        }
    }
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn staged_load_and_background_copy_are_distinct_at_the_spark_gate() {
    // AX2: a changed ratio at the foreground divide need not be the word
    // used by the next background consumer. Check before and after the copy.
    let mut s = dyno(150, 1600);
    ask(&mut s, json!({"cmd":"charge_feedback","crank":0,"sync":6}));
    at_tenth(&mut s);
    ask(&mut s, json!({"cmd":"set_ad","channel":8,"counts":256}));
    watch(&mut s, "0x1214", "bank==8 && pc==0x67A9", "8:0x67A5");
    let q = foreground(&mut s, 5687);
    assert_eq!(q["publications"], 15);
    assert_eq!(q["fill"]["load_q15"], 33129);
    at(&mut s, "9:0xC1CC");
    assert_eq!(read(&mut s, "word[0x1288]"), 33129.0);
    assert_eq!(read(&mut s, "word[0x012A]"), 33222.0);
    assert_eq!(read(&mut s, "R40"), 33222.0);
    assert_eq!(read(&mut s, "byte[0x0296] & 128"), 0.0);
    let branch = ask(&mut s, json!({"cmd":"run","instructions":1}));
    assert_eq!(branch["pc"], "9:0xC1F3");
    at(&mut s, "8:0x6A74");
    assert_eq!(read(&mut s, "R24"), 33129.0);
    assert_eq!(read(&mut s, "word[0x012A]"), 33222.0);
    watch(&mut s, "0x012A", "bank==8 && pc==0x6A77", "8:0x6A74");
    assert_eq!(read(&mut s, "word[0x012A]"), 33129.0);
    assert_eq!(ask(&mut s, json!({"cmd":"charge"}))["publications"], 20);
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn restored_fixed_inputs_can_refresh_the_ecu_but_not_restart_a_stale_shaft() {
    // RT2: the first positive result depends on the period calculation, not
    // the requested speed. No feedback pins are owned in this experiment.
    for (rpm, first_positive, speed) in [(800, 12, 3200), (1600, 15, 6400), (3200, 23, 12795)] {
        let mut s = dyno(150, 1600);
        at_tenth(&mut s);
        ask(
            &mut s,
            json!({"cmd":"set_pip_rpm","rpm":0,"pips_per_rev":3}),
        );
        ask(&mut s, json!({"cmd":"set_hsi_wave","pin":6,"hz":0}));
        watch(&mut s, "0x013E", "bank==0 && pc==0x3AAF", "0:0x3AAD");
        let stopped = ask(&mut s, json!({"cmd":"charge"}));
        assert_eq!(stopped["publications"], 10);
        assert_eq!(stopped["fill"]["speed_raw"], 6400);
        assert_eq!(stopped["speed_update"]["raw"], 0);
        assert_eq!(stopped["shaft"]["status"], "stale");
        assert_eq!(stopped["shaft"]["completed"], 9);
        waves(&mut s, rpm);
        for n in 11..=first_positive {
            let c = foreground(&mut s, 5703);
            assert_eq!(c["publications"], n);
            assert_eq!(c["shaft"], stopped["shaft"]);
            let f = &c["fill"];
            if n < first_positive {
                assert_eq!(f["speed_raw"], 0);
                assert_eq!(f["speed_writer"], "0:0x3AAD");
                assert_eq!(f["speed_states"], stopped["speed_update"]["states"]);
                assert_eq!(c["engine"]["status"], "stopped");
            } else {
                assert_eq!(f["speed_raw"], speed);
                assert_eq!(f["speed_writer"], "0:0x3B2C");
                assert_eq!(f["speed_states"], c["speed_update"]["states"]);
                assert_eq!(c["engine"]["status"], "conditional");
            }
        }
    }
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn background_changes_ram_but_only_foreground_publishes() {
    let mut s = stock();
    // SC2: two byte stores, not an earlier completion of the calculation.
    ask(
        &mut s,
        json!({"cmd":"watch","addr":"0x1214","len":2,"on":"write"}),
    );
    let mut remaining = 200000;
    for (site, byte, value) in [
        ("8:0x2466", "0x1214", 0.0),
        ("8:0x21CB", "0x1215", 2048.0),
        ("8:0x21CB", "0x1214", 2097.0),
    ] {
        let r = ask(&mut s, json!({"cmd":"run","instructions":remaining}));
        assert_eq!(r["stop"]["by"], site);
        assert_eq!(r["stop"]["addr"], byte);
        assert_eq!(read(&mut s, "word[0x1214]"), value);
        remaining -= r["instructions"].as_u64().unwrap();
    }
    ask(&mut s, json!({"cmd":"unwatch"}));
    ask(&mut s, json!({"cmd":"run","instructions":remaining}));
    stimulus(&mut s);
    let first = foreground(&mut s, 2097);
    assert_eq!(first["publications"], 1);
    assert_eq!(first["fill"]["speed_raw"], 0);
    for field in [
        "source_writer",
        "source_states",
        "source_age_states",
        "source_age_now_states",
    ] {
        assert_eq!(first["fill"].get(field), Some(&Value::Null));
    }
    ask(&mut s, json!({"cmd":"break","addr":"8:0x67A9"}));
    let r = ask(&mut s, json!({"cmd":"run","instructions":2000000}));
    assert_eq!(r["stop"]["addr"], "8:0x67A9");
    let before = ask(&mut s, json!({"cmd":"charge"}));
    let calculated = ask(&mut s, json!({"cmd":"info"}))["states"].clone();
    assert!(calculated.is_u64());
    assert_eq!(read(&mut s, "word[0x0156]"), 2097.0);
    assert_eq!(read(&mut s, "word[0x1214]"), 5703.0);
    ask(&mut s, json!({"cmd":"unbreak"}));
    watch(&mut s, "0x0156", "bank==8 && pc==0x67AC", "8:0x67A9");
    let after = ask(&mut s, json!({"cmd":"charge"}));
    assert_eq!(read(&mut s, "word[0x0156]"), 5703.0);
    assert_eq!(after["publications"], before["publications"]);
    assert_eq!(after["fill"]["states"], before["fill"]["states"]);
    assert_eq!(after["fill"]["raw"], 2097);
    assert!(after["fill"]["source_states"].is_null());
    let next = foreground(&mut s, 5703);
    assert_eq!(next["fill"]["source_writer"], "8:0x67A5");
    assert_eq!(next["fill"]["source_states"], calculated);
    assert_eq!(
        next["publications"],
        after["publications"].as_u64().unwrap() + 1
    );
    assert_eq!(next["fill"]["speed_raw"], 6400);
    assert_eq!(next["fill"]["speed_states"], next["speed_update"]["states"]);
    assert_eq!(next["fill"]["speed_age_states"], 67377);
    assert_eq!(read(&mut s, "word[0x1216]"), 2465.0);
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn conditional_shaft_load_is_not_a_controller_input() {
    let mut first = Vec::new();
    let mut endpoints = Vec::new();
    for load in [150, 350] {
        let mut s = dyno(load, 1600);
        for n in 1..=16 {
            let c = foreground(&mut s, 5703);
            assert_eq!(c["publications"], n);
            assert_eq!(c["feedback_active"], false);
            assert_eq!(c["max_age_states"], 400000);
            let signals = json!([c["fill"], c["speed_update"], c["engine"]]);
            if load == 150 {
                first.push(signals);
            } else {
                assert_eq!(signals, first[n - 1]);
            }
            let shaft = &c["shaft"];
            if n < 5 {
                assert_eq!(c["engine"]["status"], "stopped");
                assert!(c["engine"]["point"].is_null());
                assert_eq!(shaft["status"], "waiting");
                continue;
            }
            let point = &c["engine"]["point"];
            let mass = 5703.0 * 0.45359237 / 4194304.0;
            assert_eq!(c["engine"]["status"], "conditional");
            assert_eq!(point["rpm"].as_f64(), Some(1600.0));
            assert!((point["air_kg"].as_f64().unwrap() - mass).abs() < 1e-14);
            assert_eq!(shaft["status"], "running");
            let number = |key: &str| shaft[key].as_f64().unwrap();
            let initial_j = 0.5 * (1600.0 * std::f64::consts::PI / 30.0).powi(2);
            let residual = number("kinetic_j") - initial_j - number("brake_j") + number("load_j");
            assert!(residual.abs() < 1e-8);
            assert!(
                (number("load_j") - f64::from(load) * number("angle_deg").to_radians()).abs()
                    < 1e-8
            );
            assert_eq!(number("completed"), (number("angle_deg") / 120.0).floor());
            assert!((number("air_kg") - number("completed") * mass).abs() < 1e-13);
            if n == 16 {
                assert_eq!(shaft["completed"], if load == 150 { 11 } else { 10 });
                endpoints.push(number("rpm"));
            }
        }
        replay_endpoint(&mut s);
    }
    assert!(endpoints[0] > 1600.0 && endpoints[1] < 1600.0);
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn timing_feedback_changes_period_speed_not_the_crank_source() {
    for (load, speed, sectors) in [(150, 7002, 11), (350, 6188, 10)] {
        let mut s = dyno(load, 1600);
        let arm = json!({"cmd":"charge_feedback","crank":0,"sync":6});
        assert_eq!(ask(&mut s, arm.clone())["feedback_active"], false);
        ask(
            &mut s,
            json!({"cmd":"watch","addr":"0x0156","on":"write","len":2,
                            "condition":"bank==0 && pc==0x4FEA"}),
        );
        let mut executed = 0;
        for n in 1..=16 {
            let r = ask(&mut s, json!({"cmd":"run","instructions":400000}));
            assert_eq!(r["stop"]["by"], "0:0x4FE7");
            executed += r["instructions"].as_u64().unwrap();
            let q = ask(&mut s, json!({"cmd":"charge"}));
            let f = &q["fill"];
            let pins = ask(&mut s, json!({"cmd":"inputs"}));
            assert_eq!(q["publications"], n);
            assert_eq!(q["rejected"], 0);
            assert_eq!(f["age_states"], 0);
            assert_eq!(f["source"], "crank");
            assert_eq!(f["raw"], 5703);
            assert_eq!(f["load_q15"], 33222);
            assert_eq!(q["feedback_active"], n >= 5);
            assert_eq!(pins["owned_hsi"], 65);
            if n < 5 {
                assert_eq!(pins["waves"].as_array().unwrap().len(), 2);
                assert_eq!(q["shaft"]["status"], "waiting");
                continue;
            }
            assert_eq!(pins["waves"], json!([]));
            assert_eq!(q["shaft"]["status"], "running");
            assert_eq!(f["speed_states"], q["speed_update"]["states"]);
            assert_eq!(f["speed_raw"], q["speed_update"]["raw"]);
            assert_eq!(f["rpm"], q["engine"]["point"]["rpm"]);
            if n == 5 {
                assert_eq!(f["speed_raw"], 6400);
                assert_eq!(q["shaft"]["completed"], 0);
            }
            if n == 16 {
                assert_eq!(f["speed_raw"], speed);
                assert_eq!(q["shaft"]["completed"], sectors);
                assert_ne!(q["shaft"]["rpm"], f["rpm"]);
            }
        }
        replay_endpoint(&mut s);
        let mut plain = dyno(load, 1600);
        ask(&mut plain, arm);
        let r = ask(&mut plain, json!({"cmd":"run","instructions":executed}));
        assert_eq!(r["instructions"], executed);
        for cmd in ["charge", "inputs"] {
            assert_eq!(
                ask(&mut plain, json!({"cmd":cmd})),
                ask(&mut s, json!({"cmd":cmd}))
            );
        }
    }
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn rotating_ad_step_reaches_the_next_sector_through_the_actual_fill() {
    // AS2: the on-chip A/D stimulus is separate from converter channel 1.
    // These are diagnostic counts, not a calibrated temperature or pressure.
    let plan: Value = serde_json::from_str(&DATA.read("experiment.json")).unwrap();
    for (counts, first_raw, final_raw, final_speed) in [
        (512, 5703, 5703, 8756),
        (256, 5687, 5572, 8722),
        (768, 5736, 5834, 8795),
    ] {
        let mut s = stock();
        ask(
            &mut s,
            json!({"cmd":"charge_engine","engine":ENGINE,"cell":DATA.loaded_cell()}),
        );
        for cmd in plan["stimulus"].as_array().unwrap() {
            let reply = ask(&mut s, cmd.clone());
            if cmd["cmd"] == "run" {
                assert_eq!(reply["stop"]["addr"], "8:0x6A74");
            }
        }
        ask(&mut s, plan["feedback"].clone());
        ask(&mut s, plan["observe"].clone());
        let sample = |s: &mut Session| {
            let r = ask(s, plan["sample"][0].clone());
            assert_eq!(r["stop"]["by"], "0:0x4FE7");
            ask(s, plan["sample"][1].clone())
        };
        let after = plan["after"].as_u64().unwrap();
        for n in 1..after {
            assert_eq!(sample(&mut s)["publications"], n);
        }
        let before = sample(&mut s);
        assert_eq!(before["publications"], 10);
        assert_eq!(before["fill"]["raw"], 5703);
        assert_eq!(before["feedback_active"], true);
        assert_eq!(before["shaft"]["status"], "running");
        let old_source = &before["fill"]["source_states"];
        assert!(old_source.is_u64());
        let mut fifteenth = None;
        assert_eq!(read(&mut s, "word[0x0142]"), 32768.0);
        let mut step = plan["step"].clone();
        step["counts"] = json!(counts);
        let input = ask(&mut s, step);
        assert_eq!(input["applied"], true);
        for n in after + 1..=plan["samples"].as_u64().unwrap() {
            let q = sample(&mut s);
            let f = &q["fill"];
            let raw = f["raw"].as_u64().unwrap();
            assert_eq!(q["publications"], n);
            assert_eq!(q["rejected"], 0);
            assert_eq!(f["source"], "crank");
            assert_eq!(f["age_states"], 0);
            assert_eq!(f["source_writer"], "8:0x67A5");
            assert_eq!(f["source_age_now_states"], f["source_age_states"]);
            assert_eq!(
                f["source_states"].as_u64().unwrap() + f["source_age_states"].as_u64().unwrap(),
                f["states"]
            );
            assert_eq!(read(&mut s, "word[0x1214]"), raw as f64);
            assert_eq!(read(&mut s, "word[0x0156]"), raw as f64);
            assert_eq!(f["reference"], 5625);
            assert_eq!(f["load_q15"], raw * 32768 / 5625);
            let kg = |v: u64| v as f64 * 0.45359237 / 4194304.0;
            let point = &q["engine"]["point"];
            assert!((point["air_kg"].as_f64().unwrap() - kg(raw)).abs() < 1e-14);
            assert_eq!(q["shaft"]["status"], "running");
            if n < 15 || counts == 512 {
                assert_eq!(raw, 5703);
            }
            if n < 15 {
                assert_eq!(&f["source_states"], old_source);
            }
            let sector = &q["shaft"]["sector"];
            assert_eq!(sector["source_writer"], "8:0x67A5");
            if n == 15 {
                assert_eq!(read(&mut s, "word[0x0142]"), f64::from(counts * 64));
                assert_eq!(raw, first_raw);
                assert_eq!(q["shaft"]["latched_raw"], 5703);
                // Even the equal-value control has a new source completion.
                assert!(f["source_states"].as_u64().unwrap() > old_source.as_u64().unwrap());
                assert_eq!(&sector["source_states"], old_source);
                fifteenth = Some(f.clone());
            }
            if n == 16 {
                let prior = fifteenth.as_ref().unwrap();
                assert_eq!(f["source_states"], prior["source_states"]);
                assert_eq!(sector["source_states"], prior["source_states"]);
                assert_eq!(q["shaft"]["latched_states"], prior["states"]);
                assert_eq!(q["shaft"]["latched_raw"], first_raw);
            }
            if counts == 256 && (15..=17).contains(&n) {
                // Check the integrated mass, not just the instantaneous
                // point. The first eleven sectors used the original word.
                let shaft = &q["shaft"];
                assert_eq!(shaft["completed"], n - 5);
                assert_eq!(shaft["latched_raw"], if n == 15 { 5703 } else { 5687 });
                let total = if n == 17 {
                    11 * 5703 + 5687
                } else {
                    (n - 5) * 5703
                };
                assert!((shaft["air_kg"].as_f64().unwrap() - kg(total)).abs() < 1e-13);
            }
            if n == 46 {
                assert_eq!(raw, final_raw);
                assert_eq!(f["speed_raw"], final_speed);
            }
        }
        if counts == 256 {
            replay_endpoint(&mut s);
        }
    }
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn default_device_read_precedes_the_closed_selector_gate() {
    let mut s = dyno(150, 1600);
    ask(&mut s, json!({"cmd":"charge_feedback","crank":0,"sync":6}));
    assert_eq!(
        ask(&mut s, json!({"cmd":"inputs"}))["input_ports"],
        json!([])
    );

    // GP2: the outgoing word is not what the controller reads back.
    watch(&mut s, "0x0C92", "bank==0 && pc==0x4A40", "0:0x4A3B");
    assert_eq!(read(&mut s, "R48"), 0x0C00 as f64);
    let sent = read(&mut s, "R4E");
    assert!(sent > 0.0);
    assert_eq!(read(&mut s, "word[0x119A]"), sent);
    ask(
        &mut s,
        json!({"cmd":"watch","addr":"0x0C92","len":2,"on":"read"}),
    );
    let rx = ask(&mut s, json!({"cmd":"run","instructions":100}));
    assert_eq!(rx["stop"]["by"], "0:0x4A6B");
    assert_eq!(rx["stop"]["write"], false);
    assert_eq!(read(&mut s, "R50"), 0.0);
    ask(&mut s, json!({"cmd":"unwatch"}));
    watch(&mut s, "0x119E", "bank==0 && pc==0x4A74", "0:0x4A70");
    assert_eq!(read(&mut s, "word[0x119E]"), 0.0);

    // Confirm both branch destinations before interpreting the next fill.
    for site in ["4BBF", "4BFF", "39CA", "39F5", "5446", "5482"] {
        ask(&mut s, json!({"cmd":"break","addr":format!("0:0x{site}")}));
    }
    for (site, budget) in [
        ("4BBF", 150),
        ("4BFF", 5),
        ("39CA", 100),
        ("39F5", 3),
        ("5446", 100),
        ("5482", 2),
    ] {
        let r = ask(&mut s, json!({"cmd":"run","instructions":budget}));
        assert_eq!(r["stop"]["addr"], format!("0:0x{site}"));
        match site {
            "4BFF" => assert_eq!(read(&mut s, "byte[0x11AA]"), 2.0),
            "39CA" => {
                assert_eq!(read(&mut s, "R74 + 0x2A"), 0x11AA as f64);
                assert_eq!(read(&mut s, "byte[0x4A]"), 2.0);
            }
            "39F5" => assert_eq!(r["instructions"], 2),
            "5446" => {
                assert_eq!(read(&mut s, "byte[0xCA] & 128"), 128.0);
                assert_eq!(read(&mut s, "byte[0xD8] & 64"), 0.0);
            }
            "5482" => assert_eq!(r["instructions"], 1),
            _ => {}
        }
    }
    ask(&mut s, json!({"cmd":"unbreak"}));
    let q = foreground(&mut s, 5703);
    assert_eq!(q["publications"], 4);
    assert_eq!(q["shaft"]["status"], "waiting");
    // Timing handoff later does not itself establish the other selector.
    let q = foreground(&mut s, 5703);
    assert_eq!(q["publications"], 5);
    assert_eq!(q["feedback_active"], true);
    for addr in ["0:0x39CF", "0:0x5449", "0:0x5465", "0:0x4FC0"] {
        assert_eq!(
            ask(&mut s, json!({"cmd":"operands","addr":addr}))["executions"],
            0
        );
    }
}

#[test]
#[ignore = "set BWAK3N2_ROM to the unmodified compact stock R2 image"]
fn feedback_expiry_and_repeated_speed_clears_leave_the_last_fill_intact() {
    let mut s = dyno(350, 800);
    ask(&mut s, json!({"cmd":"charge_feedback","crank":0,"sync":6}));
    // Z2: take every physical word write, not only changes or known sites.
    ask(
        &mut s,
        json!({"cmd":"watch","addr":"0x013E","len":2,"on":"write"}),
    );
    for _ in 0..9 {
        let r = ask(&mut s, json!({"cmd":"run","instructions":300000}));
        assert_eq!(r["stop"]["by"], "0:0x3B2C");
        assert_eq!(r["pc"], "0:0x3B2F");
    }
    let period = ask(&mut s, json!({"cmd":"charge"}));
    assert_eq!(period["speed_update"]["raw"], 1567);
    assert_eq!(period["speed_update"]["writer"], "0:0x3B2C");
    assert_eq!(period["speed_update"]["age_states"], 0);
    assert_eq!(period["publications"], 14);
    assert_eq!(period["shaft"]["status"], "running");
    let r = ask(&mut s, json!({"cmd":"run","instructions":2000000}));
    assert_eq!(r["stop"]["by"], "0:0x3AAD");
    assert_eq!(r["pc"], "0:0x3AAF");
    let c = ask(&mut s, json!({"cmd":"charge"}));
    assert!(read(&mut s, "word[0x1640]") >= 0x333 as f64);
    assert_eq!(read(&mut s, "word[0x013E]"), 0.0);
    assert_eq!(c["speed_update"]["raw"], 0);
    assert_eq!(c["speed_update"]["writer"], "0:0x3AAD");
    assert_eq!(c["speed_update"]["age_states"], 0);
    assert_eq!(
        c["speed_update"]["states"],
        ask(&mut s, json!({"cmd":"info"}))["states"]
    );
    assert_eq!(c["fill"]["speed_raw"], 1816);
    assert_eq!(c["fill"]["speed_writer"], "0:0x3B2C");
    for key in [
        "states",
        "source_states",
        "source_age_states",
        "speed_states",
        "speed_age_states",
    ] {
        assert_eq!(c["fill"][key], period["fill"][key]);
    }
    assert_eq!(c["publications"], 14);
    assert_eq!(c["rejected"], 0);
    assert!(c["fill"]["age_states"].as_u64().unwrap() > 400000);
    assert_eq!(c["engine"]["status"], "stale");
    assert_eq!(c["shaft"]["status"], "stale");
    assert_eq!(c["shaft"]["completed"], 12);
    assert_eq!(c["feedback_active"], true);
    let pins = ask(&mut s, json!({"cmd":"inputs"}));
    assert_eq!(pins["owned_hsi"], 65);
    assert_eq!(pins["waves"], json!([]));
    let r = ask(&mut s, json!({"cmd":"run","instructions":300000}));
    assert_eq!(r["stop"]["by"], "0:0x3AAD");
    let later = ask(&mut s, json!({"cmd":"charge"}));
    assert_eq!(later["shaft"], c["shaft"]);
    assert_eq!(later["publications"], 14);
    assert_eq!(later["speed_update"]["raw"], 0);
    assert_eq!(later["speed_update"]["age_states"], 0);
    assert!(
        later["speed_update"]["states"].as_u64().unwrap()
            > c["speed_update"]["states"].as_u64().unwrap()
    );
    assert_eq!(later["fill"]["states"], c["fill"]["states"]);
    assert_eq!(later["fill"]["speed_raw"], 1816);
    replay_endpoint(&mut s);
}
