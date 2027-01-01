//! Local-image regressions for S6, FB6 and O1 through O13. No ROM in
//! the test or executable. The recipe contains only bench requests.
use eec_bench::{handle_line, parse_command, replay};
use eec_emu::session::{BankLayout, Command, Session};
use serde_json::{json, Value};
use std::path::Path;

#[path = "../../tests/charge_data/mod.rs"]
mod charge_data;
use charge_data::Scenario;
const DATA: Scenario = Scenario(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../research/09-calibrations/ODAL1FA"
));
const ENGINE: &str = include_str!("../../definitions/engines/ford-modular-5.4-sohc-3v.toml");

fn request(s: &mut Session, q: &Value) -> Value {
    let r = handle_line(s, &q.to_string(), Path::new(".")).unwrap();
    assert_eq!(r["ok"], true, "{}: {}", q["cmd"], r["error"]);
    if q["cmd"] == "run" {
        assert_eq!(r["illegal"], 0);
        assert_eq!(r["watchdog_resets"], 0);
    }
    r
}

fn attachments() -> [Value; 2] {
    [
        json!({"cmd":"charge_plant","profile":DATA.read("charge.toml")}),
        json!({"cmd":"charge_engine","engine":ENGINE,"cell":DATA.loaded_cell()}),
    ]
}

fn begin(feedback: bool, rpm: u64) -> (Session, Value) {
    begin_cell(feedback, rpm, 200, false)
}

fn begin_cell(feedback: bool, rpm: u64, load_nm: u64, speed_guard: bool) -> (Session, Value) {
    let mut plan: Value = serde_json::from_str(&DATA.read("experiment.json")).unwrap();
    let path = std::env::var("ODAL1FA_ROM").expect("ODAL1FA_ROM must name a local R6 image");
    plan["load"]["path"] = json!(path);
    let mut s = Session::new();
    s.use_no_ledgers();
    let load = request(&mut s, &plan["load"]);
    assert_eq!(load["size"], 221184);
    assert_eq!(load["identity"]["calibration"], "968d52029ac206e0");
    assert_eq!(
        load["ledger_state"], "none",
        "use a copy without a sidecar ledger"
    );
    assert_eq!(load["edits"], 0);
    assert_eq!(load["states_per_second"], 9_000_000);
    let [profile, mut engine] = attachments();
    let cell = engine["cell"].as_str().unwrap();
    assert!(cell.contains("load_nm = 200"));
    let mut cell = cell.replacen("load_nm = 200", &format!("load_nm = {load_nm}"), 1);
    if speed_guard {
        cell.insert_str(0, "max_speed_age_ms = 50\n");
    }
    engine["cell"] = json!(cell);
    request(&mut s, &profile);
    request(&mut s, &engine);
    // The first candidate is prepared during boot, before any pulse request.
    request(&mut s, &json!({"cmd":"track_writes","on":true}));
    // Preserve the original recipe in the P3 control.
    for q in plan["stimulus"].as_array_mut().unwrap() {
        if rpm != 1200 {
            let t = 135_000_000 / rpm;
            assert_eq!(t * rpm, 135_000_000);
            match q["cmd"].as_str().unwrap() {
                "set_pip_rpm" => q["rpm"] = json!(rpm),
                "set_hsi_pulse" => {
                    q["high_states"] = json!(7 * t);
                    q["low_states"] = json!(t);
                }
                _ => {}
            }
        }
        request(&mut s, q);
    }
    if feedback {
        request(&mut s, &plan["feedback"]);
    }
    (s, plan)
}

fn word(s: &mut Session, expr: &str) -> u64 {
    let result = request(s, &json!({"cmd":"eval","expr":expr}));
    let number = result["value"].as_f64().unwrap();
    assert_eq!(number, number as u64 as f64);
    number as u64
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn captures_reset_on_both_edges_but_only_rises_supply_speed_periods() {
    for feedback in [false, true] {
        let (mut s, plan) = begin(feedback, 1200);
        for q in [
            json!({"cmd":"watch","on":"write","addr":"0x1620","len":2,
                   "condition":"bank==0 && pc==0x3651"}),
            json!({"cmd":"break","addr":"0:0x3684"}),
            json!({"cmd":"break","addr":"0:0x342F"}),
            json!({"cmd":"break","addr":"0:0x3444"}),
            json!({"cmd":"watch","on":"write","addr":"0x0186","len":2}),
        ] {
            request(&mut s, &q);
        }
        let mut edges = 0;
        let mut rises = vec![0_u64];
        let mut falls = Vec::new();
        let (mut wraps, mut divides, mut wrong_edge, mut wrong_rounding) = (0, 0, 0, 0);
        let mut pending = None;
        while edges < 129 {
            let event = request(&mut s, &plan["sample"][0]);
            match event["pc"].as_str().unwrap() {
                "0:0x3651" => {
                    edges += 1;
                    assert_eq!(event["stop"]["by"], "0:0x364D");
                    assert_eq!(word(&mut s, "word[0x1620]"), 0);
                    let pins = request(&mut s, &json!({"cmd":"inputs"}));
                    let crank = &pins["hsi_activity"][0];
                    assert_eq!(crank["pin"], 0);
                    assert_eq!(crank["total"], edges);
                    let edge = crank["recent"].as_array().unwrap().last().unwrap();
                    let high = edges % 2 == 0;
                    assert_eq!(edge["high"], high);
                    assert_eq!(word(&mut s, "R62 & 1"), u64::from(high));
                    let t = edge["states"].as_u64().unwrap();
                    assert_eq!(word(&mut s, "word[0x01D0]+65536*byte[0x5E]"), t / 32);
                    if high {
                        rises.push(t);
                    } else {
                        falls.push(t);
                    }
                }
                "0:0x3684" => {
                    let i = rises.len() - 1;
                    let (a, b) = (rises[i - 1] / 32, rises[i] / 32);
                    assert_eq!(word(&mut s, "word[0x018A]+65536*byte[0xCE]"), b - a);
                    wraps += usize::from(i > 1 && b % 65536 < a % 65536);
                }
                "0:0x342F" => assert_eq!(word(&mut s, "R34+65536*R36"), 16_875_000),
                "0:0x3444" => {
                    let i = rises.len() - 1;
                    let j = falls.len() - 1;
                    assert!(i >= 2 && j >= 1);
                    let (a, b) = (rises[i - 1], rises[i]);
                    let ticks = b / 32 - a / 32;
                    assert_eq!(word(&mut s, "R2A+65536*R2C"), b / 32);
                    assert_eq!(word(&mut s, "R38+65536*R3A"), ticks);
                    wrong_edge += usize::from(ticks != falls[j] / 32 - falls[j - 1] / 32);
                    wrong_rounding += usize::from(ticks != (b - a) / 32);
                    assert!(pending.replace(16_875_000 / ticks).is_none());
                }
                "0:0x3452" => {
                    assert_eq!(event["stop"]["by"], "0:0x344F");
                    let expected = pending.take().unwrap();
                    let c = request(&mut s, &json!({"cmd":"charge"}));
                    assert_eq!(word(&mut s, "word[0x0186]"), expected);
                    assert_eq!(c["speed_update"]["raw"], expected);
                    assert_eq!(c["speed_update"]["age_states"], 0);
                    divides += 1;
                }
                _ => panic!("unexpected stop: {event}"),
            }
        }
        assert!(pending.is_none());
        let counts = (wraps, divides, wrong_edge, wrong_rounding);
        assert_eq!(
            counts,
            if feedback {
                (3, 11, 10, 6)
            } else {
                (4, 15, 4, 12)
            }
        );
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn slow_feedback_expires_before_the_controller_clears_speed() {
    let (mut s, plan) = begin(true, 240);
    request(&mut s, &plan["observe"][1]);
    for _ in 0..2 {
        let event = request(&mut s, &plan["sample"][0]);
        assert_eq!(event["stop"]["by"], "0:0x50E1");
        assert_eq!(event["pc"], "0:0x50E5");
    }
    let charge = json!({"cmd":"charge"});
    let start = request(&mut s, &charge);
    assert_eq!(start["feedback_active"], true);
    assert_eq!(start["shaft"]["status"], "running");
    assert_eq!(start["fill"]["raw"], 4353);
    assert_eq!(start["fill"]["source_writer"], "8:0x33B5");
    assert_eq!(start["fill"]["source_states"], 209724);
    assert_eq!(start["fill"]["speed_raw"], 959);
    assert_eq!(start["fill"]["speed_writer"], "0:0x344F");
    request(
        &mut s,
        &json!({"cmd":"watch","on":"write","addr":"0x0186","len":2}),
    );
    let mut frozen = None;
    for (site, next, raw) in [
        ("0:0x344F", "0:0x3452", 950),
        ("0:0x33CF", "0:0x33D1", 0),
        ("0:0x33CF", "0:0x33D1", 0),
    ] {
        let event = request(&mut s, &json!({"cmd":"run","instructions":1_200_000}));
        assert_eq!(event["stop"]["by"], site);
        assert_eq!(event["pc"], next);
        let c = request(&mut s, &charge);
        let now = request(&mut s, &json!({"cmd":"info"}))["states"]
            .as_u64()
            .unwrap();
        let v = request(&mut s, &json!({"cmd":"eval","expr":"word[0x0186]"}));
        assert_eq!(v["value"].as_f64(), Some(raw as f64));
        assert_eq!(c["speed_update"]["writer"], site);
        assert_eq!(c["speed_update"]["raw"], raw);
        assert_eq!(c["speed_update"]["states"], now);
        assert_eq!(c["speed_update"]["age_states"], 0);
        assert_eq!(c["publications"], 2);
        assert_eq!(c["rejected"], 0);
        for key in [
            "raw",
            "states",
            "source_writer",
            "source_states",
            "source_age_states",
            "speed_raw",
            "speed_writer",
            "speed_states",
            "speed_age_states",
        ] {
            assert_eq!(c["fill"][key], start["fill"][key]);
        }
        let t = start["fill"]["states"].as_u64().unwrap();
        assert_eq!(c["fill"]["source_age_now_states"], now - 209724);
        assert_eq!(c["shaft"]["stale_after_states"], t + 450_000);
        assert_eq!(c["shaft"]["status"], "stale");
        assert_eq!(c["engine"]["status"], "stale");
        assert!(c["engine"]["point"].is_null());
        let pins = request(&mut s, &json!({"cmd":"inputs"}));
        assert_eq!(pins["hsi_activity"][0]["pin"], 0);
        assert_eq!(pins["hsi_activity"][0]["total"], 6);
        let projection = (c["shaft"].clone(), pins["hsi_activity"].clone());
        assert_eq!(
            &projection,
            frozen.get_or_insert_with(|| projection.clone())
        );
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn applied_crank_and_sync_match_integrated_sector_angle() {
    use std::f64::consts::PI;
    for (rpm, samples) in [(320, 12), (1200, 20), (3000, 20)] {
        let (mut s, plan) = begin(true, rpm);
        let seed = word(&mut s, "states");
        request(&mut s, &plan["observe"][1]);
        let mut seen = [Vec::new(), Vec::new()];
        for _ in 0..samples {
            let hit = request(&mut s, &plan["sample"][0]);
            assert_eq!(hit["stop"]["by"], "0:0x50E1");
            let inputs = request(&mut s, &json!({"cmd":"inputs"}));
            for activity in inputs["hsi_activity"].as_array().unwrap() {
                let pin = activity["pin"].as_u64().unwrap();
                assert!(pin == 0 || pin == 6);
                let edges = &mut seen[usize::from(pin == 6)];
                let count = activity["total"].as_u64().unwrap() as usize;
                let recent = activity["recent"].as_array().unwrap();
                let missing = count - edges.len();
                assert!(missing <= recent.len());
                for edge in &recent[recent.len() - missing..] {
                    edges.push((
                        edge["states"].as_u64().unwrap(),
                        edge["high"].as_bool().unwrap(),
                    ));
                }
            }
        }
        let charge = request(&mut s, &json!({"cmd":"charge"}));
        let origin = charge["shaft"]["origin_states"].as_u64().unwrap();
        let h = request(&mut s, &json!({"cmd":"charge_sectors"}));
        assert_eq!(h["omitted"], 0);
        let rows = h["sectors"].as_array().unwrap();
        let pulse = 135_000_000 / rpm;
        let half = pulse.div_ceil(2);
        assert!(origin - seed < pulse * 7);
        // Reconstruct velocity as a function of angular distance. Do not
        // use CPU speed RAM, rounded sector durations or the edge scheduler.
        let omega = |x: &Value| x.as_f64().unwrap() * PI / 30.0;
        let mut seconds = vec![0.0];
        for sector in rows {
            let dt = PI / (omega(&sector["start_rpm"]) + omega(&sector["end_rpm"]));
            seconds.push(seconds.last().unwrap() + dt);
        }
        let end = rows.last().unwrap()["end_states"].as_u64().unwrap();
        for (index, actual) in seen.iter().enumerate() {
            let mut expected = Vec::new();
            let period = (2 * half) as f64;
            let elapsed = (origin - seed) as f64;
            for n in 1_u64.. {
                let position = if index == 0 {
                    ((n * half) as f64 - elapsed) / period
                } else {
                    ((7 * pulse) as f64 - elapsed) / period
                        + (((n - 1) / 2) * 8 + (n - 1) % 2) as f64
                };
                if position >= rows.len() as f64 {
                    break;
                }
                let state = if position <= 0.0 {
                    seed + n * half
                } else {
                    let i = position.floor() as usize;
                    let u = position - i as f64;
                    let a = omega(&rows[i]["start_rpm"]);
                    let b = omega(&rows[i]["end_rpm"]);
                    let at = ((1.0 - u) * a * a + u * b * b).sqrt();
                    origin + ((seconds[i] + PI * u / (a + at)) * 9_000_000.0).ceil() as u64
                };
                expected.push((state, n % 2 == 0));
            }
            assert!(!expected.is_empty());
            let complete: Vec<_> = actual.iter().copied().filter(|e| e.0 <= end).collect();
            assert_eq!(complete, expected, "{rpm} pin index {index}");
        }
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn a_fall_before_expiry_can_publish_after_expiry() {
    for feedback in [false, true] {
        let (mut s, plan) = begin(feedback, 300);
        request(&mut s, &plan["observe"][1]);
        request(&mut s, &json!({"cmd":"break","addr":"0:0x3651"}));
        let mut deadline = 0;
        for edge in 1..=9 {
            let hit = request(&mut s, &plan["sample"][0]);
            assert_eq!(hit["pc"], "0:0x3651");
            let reset = word(&mut s, "states");
            assert_eq!(word(&mut s, "word[0x1620]"), 0);
            let pins = request(&mut s, &json!({"cmd":"inputs"}));
            let crank = &pins["hsi_activity"][0];
            assert_eq!(crank["pin"], 0);
            assert_eq!(crank["total"], edge);
            let last = crank["recent"].as_array().unwrap().last().unwrap();
            let applied = last["states"].as_u64().unwrap();
            assert_eq!(last["high"], edge % 2 == 0);
            assert_eq!(word(&mut s, "word[0x01D0]+65536*byte[0x5E]"), applied / 32);
            if edge < 3 || edge % 2 == 0 {
                continue;
            }
            let hit = request(&mut s, &plan["sample"][0]);
            assert_eq!(hit["stop"]["by"], "0:0x50E1");
            let stack = request(&mut s, &json!({"cmd":"stack"}));
            for (i, call, target) in [(0, "0:0x3A42", "0:0x4D9C"), (1, "0:0x29A9", "0:0x362E")] {
                assert_eq!(stack["frames"][i]["call"], call);
                assert_eq!(stack["frames"][i]["target"], target);
            }
            let c = request(&mut s, &json!({"cmd":"charge"}));
            assert_eq!(c["publications"], (edge - 1) / 2);
            assert_eq!(c["fill"]["age_states"], 0);
            let t = c["fill"]["states"].as_u64().unwrap();
            if edge == 7 {
                deadline = t + c["max_age_states"].as_u64().unwrap();
                assert_eq!(deadline, 3_715_202);
            }
            if edge == 9 {
                assert!(applied < reset && reset < deadline);
                assert_eq!(applied, if feedback { 3_714_745 } else { 3_712_867 });
                assert_eq!(reset - applied, if feedback { 179 } else { 147 });
                assert_eq!(t - reset, 2178);
                if feedback {
                    assert_eq!(t - deadline, 1900);
                    assert_eq!(c["shaft"]["stale_after_states"], deadline);
                    assert_eq!(c["shaft"]["status"], "stale");
                } else {
                    assert_eq!(deadline - t, 10);
                    assert_eq!(c["shaft"]["status"], "running");
                }
            }
        }
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn foreground_counts_both_edges_but_selects_on_qualified_falls() {
    for (feedback, rpm) in [(false, 1200), (true, 3000)] {
        let (mut s, plan) = begin(feedback, rpm);
        assert_eq!(word(&mut s, "byte[0x12D4]"), 0);
        let polarity = request(&mut s, &json!({"cmd":"read","addr":"1:0x335A","len":1}));
        assert_eq!(polarity["bytes"], json!([1]));
        request(&mut s, &plan["observe"][1]);
        for addr in ["0:0x4E71", "0:0x4E77", "0:0x4E87", "0:0x4E86", "0:0x4E8A"] {
            request(&mut s, &json!({"cmd":"break","addr":addr}));
        }
        let stop = |s: &mut Session, pc: &str| {
            let event = request(s, &plan["sample"][0]);
            assert_eq!(event["pc"], pc);
        };
        for visit in 1_u64..=261 {
            if visit > 255 {
                stop(&mut s, "0:0x4E71");
                assert_eq!(word(&mut s, "R4A & 255"), 0);
            }
            stop(&mut s, "0:0x4E77");
            assert_eq!(word(&mut s, "byte[0x12D4]"), visit.min(255));
            assert_eq!(word(&mut s, "R4A & 255"), visit.min(255));
            let pins = request(&mut s, &json!({"cmd":"inputs"}));
            let pin = &pins["hsi_activity"][0];
            assert_eq!(pin["pin"], 0);
            assert_eq!(pin["total"], visit);
            let high = pin["recent"].as_array().unwrap().last().unwrap()["high"]
                .as_bool()
                .unwrap();
            assert_eq!(high, visit % 2 == 0);
            assert_eq!(word(&mut s, "R62 & 1"), u64::from(high));
            if visit >= 3 {
                stop(&mut s, "0:0x4E87");
            }
            if visit < 3 || high {
                stop(&mut s, "0:0x4E86");
            } else {
                stop(&mut s, "0:0x4E8A");
                let event = request(&mut s, &plan["sample"][0]);
                assert_eq!(event["stop"]["by"], "0:0x50E1");
                let c = request(&mut s, &json!({"cmd":"charge"}));
                assert_eq!(c["publications"], (visit - 1) / 2);
                assert_eq!(c["rejected"], 0);
            }
        }
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn returning_input_can_requalify_fill_but_cannot_restart_an_expired_shaft() {
    // Stop the fixed pair with crank low, then restore it at a controller
    // event. An input request and its first applied edge are not simultaneous.
    for (rpm, resume, prepared) in [
        (600, "0:0x33D1", 12_882_120),
        (1200, "0:0x33D1", 209_724),
        (3000, "0:0x33D1", 9_491_017),
        (1200, "8:0x33BA", 11_095_953),
    ] {
        let (mut s, plan) = begin(false, rpm);
        request(&mut s, &plan["observe"][1]);
        for _ in 0..16 {
            let event = request(&mut s, &plan["sample"][0]);
            assert_eq!(event["stop"]["by"], "0:0x50E1");
        }
        let last = word(&mut s, "states");
        assert_eq!(word(&mut s, "byte[0x12D4]"), 33);
        for q in [
            json!({"cmd":"set_hsi","pins":254}),
            json!({"cmd":"set_pip_rpm","rpm":0,"pips_per_rev":4}),
            json!({"cmd":"set_hsi_wave","pin":6,"hz":0}),
            json!({"cmd":"break","addr":resume}),
        ] {
            request(&mut s, &q);
        }
        let hit = request(&mut s, &json!({"cmd":"run","instructions":3_200_000}));
        assert_eq!(hit["pc"], resume);
        let frozen = request(&mut s, &json!({"cmd":"charge"}));
        assert_eq!(frozen["publications"], 16);
        assert_eq!(frozen["speed_update"]["raw"], 0);
        assert_eq!(frozen["shaft"]["status"], "stale");
        assert_eq!(frozen["shaft"]["stale_after_states"], last + 450_000);
        let at_clear = resume == "0:0x33D1";
        assert_eq!(word(&mut s, "byte[0x12D4]"), if at_clear { 33 } else { 0 });
        request(&mut s, &json!({"cmd":"unbreak"}));
        request(
            &mut s,
            &json!({"cmd":"watch","on":"write","addr":"0x12D4","len":1}),
        );
        for q in &plan["stimulus"].as_array().unwrap()[2..] {
            request(&mut s, q);
        }
        let retained = at_clear && rpm == 1200;
        if at_clear && !retained {
            let reset = request(&mut s, &plan["sample"][0]);
            assert_eq!(reset["stop"]["by"], "8:0x337C");
            assert_eq!(word(&mut s, "byte[0x12D4]"), 0);
            let pins = request(&mut s, &json!({"cmd":"inputs"}));
            assert_eq!(pins["hsi_activity"][0]["total"], 33);
        }
        let needed = if retained { 2 } else { 4 };
        for edge in 1..=needed {
            let hit = request(&mut s, &plan["sample"][0]);
            assert_eq!(hit["stop"]["by"], "0:0x4E73");
            assert_eq!(
                word(&mut s, "byte[0x12D4]"),
                if retained { 33 + edge } else { edge }
            );
            let pins = request(&mut s, &json!({"cmd":"inputs"}));
            assert_eq!(pins["hsi_activity"][0]["total"], 33 + edge);
        }
        let hit = request(&mut s, &plan["sample"][0]);
        assert_eq!(hit["stop"]["by"], "0:0x50E1");
        let c = request(&mut s, &json!({"cmd":"charge"}));
        assert_eq!(c["publications"], 17);
        assert_eq!(c["fill"]["source"], "crank");
        assert_eq!(c["fill"]["source_states"], prepared);
        assert_eq!(c["fill"]["raw"], 4353);
        assert_eq!(c["shaft"], frozen["shaft"]);
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn near_one_sector_per_budget_a_late_fill_is_not_a_stall() {
    let mut reference = None;
    for (feedback, load, n) in [(false, 200, 7), (false, 400, 7), (true, 200, 4)] {
        let (mut s, plan) = begin_cell(feedback, 300, load, false);
        request(&mut s, &plan["observe"][1]);
        let mut fills = Vec::new();
        let mut prior = Value::Null;
        for i in 1..=n {
            let event = request(&mut s, &plan["sample"][0]);
            assert_eq!(event["stop"]["by"], "0:0x50E1");
            let c = request(&mut s, &json!({"cmd":"charge"}));
            let f = &c["fill"];
            let r = &c["shaft"];
            assert_eq!(c["publications"], i);
            assert_eq!(c["rejected"], 0);
            assert_eq!(c["max_age_states"], 450000);
            assert_eq!(f["raw"], 4353);
            assert_eq!(f["source_states"], 209724);
            assert_eq!(f["age_states"], 0);
            fills.push(f.clone());
            if i < 3 {
                assert_eq!(r["status"], "waiting");
            } else {
                assert_eq!(c["engine"]["status"], "conditional");
                assert_eq!(r["origin_states"], 3265202);
                if load == 400 && i >= 6 {
                    assert_eq!(r["status"], "stalled");
                    assert_eq!(r["rpm"].as_f64(), Some(0.0));
                    assert!(r["stale_after_states"].is_null());
                    if i == 7 {
                        assert_eq!(r, &prior);
                    }
                } else if i == n {
                    let cutoff = if feedback { 3715202 } else { 5065132 };
                    assert_eq!(r["status"], "stale");
                    assert!(r["rpm"].as_f64().unwrap() > 0.0);
                    assert_eq!(r["stale_after_states"], cutoff);
                    assert_eq!(
                        f["states"].as_u64().unwrap() - cutoff,
                        if feedback { 1900 } else { 5 }
                    );
                } else {
                    assert_eq!(r["status"], "running");
                }
            }
            prior = r.clone();
        }
        if !feedback {
            assert_eq!(reference.get_or_insert_with(|| fills.clone()), &fills);
        }
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn old_speed_suppresses_one_point_but_does_not_interrupt_rotating_feedback() {
    let mut control = None;
    for guard in [false, true] {
        let (mut s, plan) = begin_cell(true, 320, 200, guard);
        request(&mut s, &plan["observe"][1]);
        let mut history = Vec::new();
        for i in 1..=5 {
            let event = request(&mut s, &plan["sample"][0]);
            assert_eq!(event["stop"]["by"], "0:0x50E1");
            let c = request(&mut s, &json!({"cmd":"charge"}));
            let f = &c["fill"];
            assert_eq!(c["feedback_active"], i >= 2);
            assert_eq!(f["source_states"], 209724);
            if i >= 2 {
                assert_eq!(c["shaft"]["status"], "running");
                assert_eq!(c["shaft"]["completed"], i - 2);
                if i == 4 {
                    assert_eq!(f["speed_age_states"], 609865);
                    assert_eq!(f["speed_raw"], 1279);
                }
                if guard && i == 4 {
                    assert_eq!(c["engine"]["status"], "speed_stale");
                    assert!(c["engine"]["point"].is_null());
                } else {
                    assert_eq!(c["engine"]["status"], "conditional");
                }
            }
            history.push((
                f.clone(),
                c["shaft"].clone(),
                request(&mut s, &json!({"cmd":"inputs"})),
            ));
        }
        assert_eq!(control.get_or_insert_with(|| history.clone()), &history);
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn preparing_crank_again_after_input_loss_does_not_refresh_a_publication() {
    let (mut s, plan) = begin(true, 240);
    let check_candidate = |s: &mut Session| {
        let w = request(s, &json!({"cmd":"last_writer","addr":"0x075C","len":2}));
        let bytes = w["writes"].as_array().unwrap();
        assert_eq!(bytes.len(), 2);
        assert!(bytes.iter().all(|b| b["pc"] == "8:0x33B5"));
        assert_eq!(word(s, "word[0x075C]"), 4353);
    };
    check_candidate(&mut s);
    request(&mut s, &plan["observe"][1]);
    for _ in 0..2 {
        let event = request(&mut s, &plan["sample"][0]);
        assert_eq!(event["stop"]["by"], "0:0x50E1");
    }
    let charge = json!({"cmd":"charge"});
    let old = request(&mut s, &charge);
    assert_eq!(old["fill"]["source"], "crank");
    assert_eq!(old["fill"]["source_states"], 209724);
    assert_eq!(old["shaft"]["status"], "running");
    request(
        &mut s,
        &json!({"cmd":"watch","addr":"0x075C","len":2,"on":"write",
                            "condition":"bank==8 && pc==0x33BA"}),
    );
    let mut frozen = None;
    let mut previous = old["fill"]["source_age_states"].as_u64().unwrap();
    for _ in 0..3 {
        let event = request(&mut s, &json!({"cmd":"run","instructions":3_200_000}));
        assert_eq!(event["stop"]["by"], "8:0x33B5");
        assert_eq!(event["pc"], "8:0x33BA");
        check_candidate(&mut s);
        assert!(word(&mut s, "word[0x1620]") > 819);
        let c = request(&mut s, &charge);
        assert_eq!(c["publications"], 2);
        assert_eq!(c["rejected"], 0);
        assert_eq!(c["speed_update"]["raw"], 0);
        assert_eq!(c["speed_update"]["writer"], "0:0x33CF");
        assert_eq!(c["shaft"]["status"], "stale");
        assert_eq!(
            &c["shaft"],
            frozen.get_or_insert_with(|| c["shaft"].clone())
        );
        let f = &c["fill"];
        for k in [
            "states",
            "source",
            "raw",
            "source_writer",
            "source_states",
            "source_age_states",
            "speed_raw",
            "speed_states",
        ] {
            assert_eq!(f[k], old["fill"][k], "{k}");
        }
        let age = f["source_age_now_states"].as_u64().unwrap();
        assert!(age > previous);
        assert_eq!(age, word(&mut s, "states") - 209724);
        previous = age;
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn converter_step_reaches_the_filter_but_selection_and_latching_are_separate() {
    for rpm in [1200, 3000] {
        let mut controls = None;
        for (target, meter, normal) in [(16384, 187, 2713), (24576, 430, 2916), (32768, 859, 3307)]
        {
            let (mut s, plan) = begin(false, rpm);
            request(&mut s, &plan["observe"][1]);
            let sample = |s: &mut Session| {
                let hit = request(s, &plan["sample"][0]);
                assert_eq!(hit["stop"]["by"], "0:0x50E1");
                assert_eq!(hit["pc"], "0:0x50E5");
                let c = request(s, &json!({"cmd":"charge"}));
                assert_eq!(c["fill"]["age_states"], 0);
                assert_eq!(c["rejected"], 0);
                c
            };
            let prefix: Vec<_> = (0..8).map(|_| sample(&mut s)).collect();
            assert_eq!(&prefix, controls.get_or_insert_with(|| prefix.clone()));
            let eighth = &prefix[7]["fill"];
            let step = request(
                &mut s,
                &json!({"cmd":"set_ext","channel":1,"counts":target}),
            );
            assert_eq!(step["applied"], true);
            assert_eq!(step["seen"], target);
            let ninth = sample(&mut s);
            assert_eq!(ninth["publications"], 9);
            assert_eq!(word(&mut s, "word[0x1354]"), meter);
            let (source, raw) = if rpm == 1200 {
                assert_eq!(word(&mut s, "word[0x0752]"), 4213);
                assert_eq!(word(&mut s, "word[0x075A]"), 5700);
                assert_eq!(word(&mut s, "byte[0xAA] & 1"), 1);
                ("alternate", 5700)
            } else {
                assert_eq!(word(&mut s, "word[0x0752]"), normal);
                assert_eq!(word(&mut s, "byte[0xAA] & 1"), 0);
                ("normal", normal)
            };
            assert_eq!(ninth["fill"]["source"], source);
            assert_eq!(ninth["fill"]["raw"], raw);
            assert_eq!(word(&mut s, "word[0x10BA]"), raw);
            let air = ninth["engine"]["point"]["air_kg"].as_f64().unwrap();
            assert!((air - raw as f64 * 0.45359237 / 4194304.0).abs() < 1e-14);
            assert_eq!(ninth["shaft"]["latched_states"], eighth["states"]);
            assert_eq!(ninth["shaft"]["latched_raw"], eighth["raw"]);
            let tenth = sample(&mut s);
            assert_eq!(tenth["shaft"]["latched_states"], ninth["fill"]["states"]);
            assert_eq!(tenth["shaft"]["latched_raw"], raw);
        }
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn a_saved_word_does_not_date_the_background_flow_or_publish_air() {
    let (mut s, plan) = begin_cell(true, 3000, 400, false);
    request(&mut s, &plan["observe"][1]);
    for n in 1..=52 {
        let hit = request(&mut s, &plan["sample"][0]);
        assert_eq!(hit["stop"]["by"], "0:0x50E1");
        if n == 8 {
            let q = request(&mut s, &json!({"cmd":"set_ext","channel":1,"counts":32768}));
            assert_eq!(q["applied"], true);
        }
    }
    for addr in ["0x0186", "0x10BC", "0x132E"] {
        request(
            &mut s,
            &json!({"cmd":"watch","on":"write","addr":addr,"len":2}),
        );
    }
    let old_flow = 6166_u64 * 8 * 11432 / 32768;
    let new_flow = 6554_u64 * 8 * 11479 / 32768;
    for (by, next, states, count, selected, saved, flow) in [
        ("0:0x344F", "0:0x3452", 4169566, 52, 6554, 6166, old_flow),
        ("8:0x3537", "8:0x353B", 4192327, 52, 6554, 6554, old_flow),
        ("0:0x50E1", "0:0x50E5", 4196229, 53, 6554, 6554, old_flow),
        ("8:0x3738", "8:0x373C", 4202819, 53, 6554, 6554, new_flow),
        ("0:0x50E1", "0:0x50E5", 4243205, 54, 5965, 6554, new_flow),
    ] {
        let event = request(&mut s, &plan["sample"][0]);
        assert_eq!(event["stop"]["by"], by);
        assert_eq!(event["pc"], next);
        assert_eq!(word(&mut s, "states"), states);
        assert_eq!(word(&mut s, "word[0x10BA]"), selected);
        assert_eq!(word(&mut s, "word[0x10BC]"), saved);
        assert_eq!(word(&mut s, "word[0x132E]"), flow);
        assert_eq!(word(&mut s, "word[0x0186]"), 11479);
        let c = request(&mut s, &json!({"cmd":"charge"}));
        assert_eq!(c["publications"], count);
        assert_eq!(c["rejected"], 0);
        assert_eq!(c["fill"]["raw"], selected);
        assert_eq!(
            c["fill"]["speed_raw"],
            if count == 52 { 11432 } else { 11479 }
        );
        assert_eq!(
            c["fill"]["states"],
            match count {
                52 => 4149246,
                53 => 4196229,
                _ => 4243205,
            }
        );
        let air = c["engine"]["point"]["air_kg"].as_f64().unwrap();
        assert!((air - selected as f64 * 0.45359237 / 4194304.0).abs() < 1e-14);
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn identical_air_words_can_describe_distinct_calculations_and_sectors() {
    let (mut s, plan) = begin(false, 1200);
    request(&mut s, &plan["observe"][1]);
    let mut previous = Value::Null;
    for n in 1..=30 {
        let hit = request(&mut s, &plan["sample"][0]);
        assert_eq!(hit["stop"]["by"], "0:0x50E1");
        if n == 8 {
            let q = request(&mut s, &json!({"cmd":"set_ext","channel":1,"counts":16384}));
            assert_eq!(q["applied"], true);
        }
        let c = request(&mut s, &json!({"cmd":"charge"}));
        let r = &c["shaft"];
        let sector = &r["sector"];
        if n == 29 {
            assert_eq!(r["completed"], 27);
            assert_eq!(c["fill"]["raw"], 5700);
            assert_eq!(r["latched_raw"], 5700);
            assert_eq!(c["fill"]["source_states"], 4962420);
            assert_eq!(r["latched_states"], 4896766);
            assert_eq!(sector["source"], "alternate");
            assert_eq!(sector["source_writer"], "8:0x397E");
            assert_eq!(sector["source_states"], 4495311);
            assert_eq!(sector["source_states"], previous["source_states"]);
            assert_eq!(r["latched_states"], previous["states"]);
            let t = sector["start_states"].as_u64().unwrap();
            assert!(t > 4896766 && t < 5009243);
        }
        if n == 30 {
            assert_eq!(sector["source_states"], previous["source_states"]);
            assert_eq!(r["latched_states"], previous["states"]);
            let h = request(&mut s, &json!({"cmd":"charge_sectors"}));
            assert_eq!(h["completed"], 29);
            assert_eq!(h["omitted"], 0);
            let rows = h["sectors"].as_array().unwrap();
            assert_eq!(rows.len(), 29);
            let (first, second) = (&rows[27], &rows[28]);
            assert_eq!(first["number"], 28);
            assert_eq!(first["cylinder"], 2);
            assert_eq!(first["source_states"], 4495311);
            assert_eq!(first["fill_states"], 4896766);
            assert_eq!(first["raw"], 5700);
            assert_eq!(first["end_states"], second["start_states"]);
            assert_eq!(second["number"], 29);
            assert_eq!(second["cylinder"], 6);
            assert_eq!(second["source_states"], 4962420);
            assert_eq!(second["fill_states"], 5009243);
            assert_eq!(second["raw"], 5700);
            assert_eq!(second["end_states"], sector["start_states"]);
            let kg: f64 = rows.iter().map(|r| r["air_kg"].as_f64().unwrap()).sum();
            assert!((kg - r["air_kg"].as_f64().unwrap()).abs() < 1e-14);
            assert_eq!(request(&mut s, &json!({"cmd":"charge"})), c);
        }
        previous = c["fill"].clone();
    }
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn source_clock_precedes_interrupt_entry_and_resume() {
    let (mut s, plan) = begin(false, 1200);
    request(&mut s, &plan["observe"][1]);
    for n in 1..=20 {
        let event = request(&mut s, &plan["sample"][0]);
        assert_eq!(event["stop"]["by"], "0:0x50E1");
        if n == 8 {
            let step = request(&mut s, &json!({"cmd":"set_ext","channel":1,"counts":32768}));
            assert_eq!(step["applied"], true);
        }
    }
    let hit = |s: &mut Session, addr| {
        request(s, &json!({"cmd":"break","addr":addr}));
        let event = request(s, &plan["sample"][0]);
        assert_eq!(event["pc"], addr);
        word(s, "states")
    };
    let start = hit(&mut s, "8:0x397E");
    assert_eq!(word(&mut s, "R34"), 6059);
    let step = request(&mut s, &json!({"cmd":"step"}));
    assert_eq!(step["pc"], "8:0x2135");
    let entry = word(&mut s, "states");
    assert_eq!(entry - start, 34);
    assert_eq!(word(&mut s, "word[0x075A]"), 6059);
    let resume = hit(&mut s, "8:0x3983");
    assert_eq!(resume - entry, 130);
    let event = request(&mut s, &plan["sample"][0]);
    assert_eq!(event["stop"]["by"], "0:0x50E1");
    let c = request(&mut s, &json!({"cmd":"charge"}));
    assert_eq!(c["publications"], 21);
    let f = &c["fill"];
    assert_eq!(f["source"], "alternate");
    assert_eq!(f["raw"], 6059);
    assert_eq!(f["source_writer"], "8:0x397E");
    assert_eq!(f["source_states"], entry - 21);
    assert_eq!(f["source_states"], start + 13);
    assert_eq!(f["source_age_states"], 32352);
}

#[test]
fn recipe_parses_and_refuses_an_unrelated_image() {
    let plan: Value = serde_json::from_str(&DATA.read("experiment.json")).unwrap();
    for group in ["stimulus", "observe", "sample"] {
        for q in plan[group].as_array().unwrap() {
            parse_command(q, Path::new(".")).unwrap();
        }
    }
    parse_command(&plan["feedback"], Path::new(".")).unwrap();
    let mut s = Session::new();
    let load = &plan["load"];
    assert!(load.get("path").is_none());
    let layout = BankLayout {
        map: serde_json::from_value(load["bank_map"].clone()).unwrap(),
        short: serde_json::from_value(load["short_bank"].clone()).unwrap(),
    };
    s.execute(Command::LoadAtRate {
        path: "generated".into(),
        image: vec![0xff; 0x36000],
        states_per_second: load["states_per_second"].as_u64().unwrap(),
        layout: Some(layout),
    })
    .unwrap();
    for (q, reason) in attachments()
        .into_iter()
        .zip(["image identity", "attach charge_plant first"])
    {
        let cmd = parse_command(&q, Path::new(".")).unwrap();
        let error = s.execute(cmd).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
    assert_eq!(request(&mut s, &json!({"cmd":"charge"}))["attached"], false);
}

#[test]
#[ignore = "set ODAL1FA_ROM to the local, original compact R6 image"]
fn compare_open_and_feedback_at_the_same_foreground_writes() {
    for feedback in [false, true] {
        let (mut s, plan) = begin(feedback, 1200);
        assert_eq!(plan["samples"], 16);
        for q in plan["observe"].as_array().unwrap() {
            request(&mut s, q);
        }
        for n in 1..=16 {
            let replies: Vec<_> = plan["sample"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| request(&mut s, q))
                .collect();
            let [before, after, c, pins] = replies.as_slice() else {
                panic!("sample shape")
            };
            assert_eq!(before["stop"]["addr"], "0:0x50E1");
            assert_eq!(after["instructions"], 1);
            assert_eq!(after["stop"]["by"], "0:0x50E1");
            assert_eq!(after["stop"]["addr"], "0x10BA");
            assert_eq!(after["pc"], "0:0x50E5");
            assert_eq!(c["publications"], n);
            assert_eq!(c["rejected"], 0);
            assert_eq!(c["feedback_active"], feedback && n >= 5);
            assert_eq!(pins["owned_hsi"], if feedback { 65 } else { 0 });
            let f = &c["fill"];
            assert_eq!(f["age_states"], 0);
            let raw = f["raw"].as_u64().unwrap();
            let read = |s: &mut Session, expr| {
                request(s, &json!({"cmd":"eval","expr":expr}))["value"]
                    .as_f64()
                    .unwrap()
            };
            assert_eq!(read(&mut s, "word[0x10BA]"), raw as f64);
            assert_eq!(
                read(&mut s, "word[0x0186]"),
                f["speed_raw"].as_f64().unwrap()
            );
            // Independent reads at the post-store stop, not a lookup by
            // the plant's reported name. See Q2-Q4 for the stock switches.
            let (source, expr) = if read(&mut s, "byte[0x96] & 128") != 0.0 {
                ("crank", "word[0x075C]")
            } else if read(&mut s, "byte[0xAA] & 1") != 0.0 {
                ("alternate", "word[0x075A]")
            } else {
                ("normal", "word[0x0752]")
            };
            assert_eq!(f["source"], source);
            assert_eq!(read(&mut s, expr), raw as f64);
            if source == "crank" {
                let writers = request(
                    &mut s,
                    &json!({"cmd":"last_writer","addr":"0x075C","len":2}),
                );
                let writes = writers["writes"].as_array().unwrap();
                assert_eq!(writes.len(), 2);
                assert!(writes.iter().all(|w| w["pc"] == "8:0x33B5"));
                assert_eq!(f["source_writer"], "8:0x33B5");
                assert_eq!(f["source_states"], 209724);
                assert_eq!(
                    f["source_age_states"],
                    f["states"].as_u64().unwrap() - 209724
                );
                assert_eq!(f["source_age_now_states"], f["source_age_states"]);
            } else {
                let (site, addr) = if source == "normal" {
                    ("0:0x50AB", "0x0752")
                } else {
                    ("8:0x397E", "0x075A")
                };
                let writers = request(&mut s, &json!({"cmd":"last_writer","addr":addr,"len":2}));
                let writes = writers["writes"].as_array().unwrap();
                assert_eq!(writes.len(), 2);
                assert!(writes.iter().all(|w| w["pc"] == site));
                assert_eq!(f["source_writer"], site);
                let age = f["source_age_states"].as_u64().unwrap();
                assert_eq!(f["source_age_now_states"], age);
                assert_eq!(age + f["source_states"].as_u64().unwrap(), f["states"]);
                if source == "normal" {
                    assert_eq!(age, 94);
                }
            }
            assert_eq!(f["reference"], 7646);
            assert_eq!(f["load_q15"], (raw * 32768 / 7646).min(65535));
            let kg = raw as f64 * 0.45359237 / 4194304.0;
            if n < 5 {
                assert_eq!(c["shaft"]["status"], "waiting");
                assert!(f["speed_states"].is_null());
            } else {
                assert_eq!(c["shaft"]["status"], "running");
                let writers = request(
                    &mut s,
                    &json!({"cmd":"last_writer","addr":"0x0186","len":2}),
                );
                let writes = writers["writes"].as_array().unwrap();
                assert_eq!(writes.len(), 2);
                assert!(writes.iter().all(|w| w["pc"] == "0:0x344F"));
                assert_eq!(c["speed_update"]["states"], f["speed_states"]);
                assert_eq!(c["speed_update"]["raw"], f["speed_raw"]);
                assert!((c["engine"]["point"]["air_kg"].as_f64().unwrap() - kg).abs() < 1e-14);
                assert_eq!(
                    f["speed_states"].as_u64().unwrap() + f["speed_age_states"].as_u64().unwrap(),
                    f["states"].as_u64().unwrap()
                );
            }
            if n == 5 {
                assert_eq!(f["source"], "normal");
                assert_eq!(raw, 4122);
                assert_eq!(f["speed_raw"], 4799);
                assert_eq!(c["shaft"]["latched_raw"], raw);
                assert_eq!(c["shaft"]["completed"], 0);
            }
            if n == 16 {
                // The first four writes preceded motion, and the fifth
                // started a sector. A store isn't a sector boundary.
                assert_eq!(c["shaft"]["completed"], 11);
                assert_eq!(f["speed_raw"], if feedback { 5151 } else { 4799 });
                assert_eq!(raw, if feedback { 5997 } else { 6059 });
            }
        }
        let log = request(&mut s, &json!({"cmd":"log"}));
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
        for cmd in ["charge", "charge_sectors", "inputs"] {
            let q = json!({"cmd":cmd});
            assert_eq!(request(&mut fresh, &q), request(&mut s, &q));
        }
    }
}
