//! The BOA ledgers, GTAS4 (1GAA) and 7af4e252 (BABY), against the definition of done for a
//! complete ledger (`emulator/docs/agent-tools.md` §6.4), through the protocol a front end uses:
//!
//! - no lookup the code reads is undefined after the census (bench and engine) and after each
//!   built-in routine that applies, from a fresh load each time; on these cars, which have an
//!   automatic, the drives that change gear by hand (city drive, highway, WOT pull, 0-60, stall)
//!   run as an automatic's driver drives them: the lever to OD in place of the gear steps
//!   (`research/05-hardware-io/boa-definition/tools/sweep_all.py`, `auto_text`);
//! - no calibration byte the code reads directly (`cal_reads`) is outside a ledger entry;
//! - every external analogue input has its class and its three wire levels, and each wire fault
//!   with an `expect` code makes the module set it (KOEO, or the continuous memory after a run);
//! - `reverify` passes.
//!
//! The profiles (§6.3) are proved in `emulator/tests/ledger_gtas4.rs`, `ledger_baby.rs`,
//! `boa_trans.rs` and `dcl_boa.rs`. Skips without the research tree.

use eec_bench::handle_line;
use eec_emu::session::Session;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

/// The two BOA modules: name, ledger folder, image.
const MODULES: [(&str, &str, &str); 2] = [("1GAA", "GTAS4", "roms/1GAA.bin"), ("BABY", "7af4e252", "roms/BABY.bin")];
const AUTO: &str = "ford-scorpio-24v-auto-1991";
const ENGINE: &str = "ford-cosworth-boa-2.9-24v";
/// The module-internal analogue channels: the 2.5 V calibration reference, the battery feed's
/// divider and the output-circuit check. No harness wire of their own to fault.
const INTERNAL: [&str; 3] = ["vcal", "vpwr", "occ"];

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations")
}

fn library() -> &'static std::sync::Arc<eec_emu::ledger::Registry> {
    static REG: std::sync::OnceLock<std::sync::Arc<eec_emu::ledger::Registry>> = std::sync::OnceLock::new();
    REG.get_or_init(|| eec_emu::ledger::Registry::load_dir(&corpus()).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>())))
}

fn ask(s: &mut Session, req: Json) -> Json {
    let r = handle_line(s, &req.to_string(), Path::new(".")).unwrap();
    assert_eq!(r["ok"], true, "{req} -> {r}");
    r
}

/// The module by its real path (its ledger beside it) on the engine plant with its car; `None`
/// without the research tree.
fn module(dir: &str, image: &str, engine: bool) -> Option<Session> {
    let p = corpus().join(dir).join(image);
    if !p.is_file() {
        return None;
    }
    let mut s = Session::with_registry(library().clone());
    let r = ask(&mut s, json!({"cmd": "load", "path": p.to_str().unwrap()}));
    assert_eq!(r["ledger_state"], "beside", "{r}");
    if engine {
        ask(&mut s, json!({"cmd": "plant_files", "engine": ENGINE, "vehicle": AUTO}));
        ask(&mut s, json!({"cmd": "plant", "plant": "engine"}));
    }
    Some(s)
}

/// A built-in routine's text for a car with an automatic: `gear 1..top` becomes `lever OD` once,
/// `gear N` becomes `lever N`, and a manual car's clutch launch is left out (the driver of an
/// automatic holds the brake and opens the throttle).
fn auto_text(name: &str) -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../routines").join(format!("{name}.routine"))).unwrap();
    let (mut out, mut in_drive) = (String::new(), false);
    for line in text.lines() {
        let t = line.trim_start();
        let indent = &line[..line.len() - t.len()];
        if let Some(g) = t.strip_prefix("gear ") {
            if g.starts_with('N') {
                out += &format!("{indent}lever N\n");
                in_drive = false;
            } else if !in_drive {
                out += &format!("{indent}lever OD\n");
                in_drive = true;
            }
            continue;
        }
        if t.starts_with("launch") {
            continue;
        }
        out += line;
        out.push('\n');
    }
    out
}

/// The routines of §6.1.1 that apply to these cars, and the census's long purge and idle in
/// gear as routines (the lookups only those conditions read).
fn routines() -> Vec<(String, Json)> {
    let mut v: Vec<(String, Json)> = ["koeo", "key-start", "cold-start", "hot-restart", "dyno-sweep", "koer", "flood-clear", "wire-fault-koeo"]
        .iter()
        .map(|b| (b.to_string(), json!({"cmd": "routine", "builtin": b, "max_seconds": 900})))
        .collect();
    for d in ["city-drive", "highway", "wot-pull", "zero-to-sixty", "stall"] {
        v.push((d.into(), json!({"cmd": "routine", "text": auto_text(d), "max_seconds": 900})));
    }
    v.push(("purge".into(), json!({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 2500\nstart\nwait 3\nthrottle 25\nwait 240\n", "max_seconds": 900})));
    v.push(("idle-gear".into(), json!({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nbrake 100\nlever OD\nwait 20\n", "max_seconds": 900})));
    // The driver's A/C (B1): at idle in P and in OD, away at part throttle, a full-throttle burst
    // that cuts it and the return that re-engages it.
    v.push(("ac".into(), json!({"cmd": "routine", "text": "ambient 25\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nac on\nwait 15\nbrake 100\nlever OD\nwait 10\nbrake 0\nthrottle 15\nwait 10\nthrottle 100\nwait 4\nthrottle 15\nwait 5\nac off\nwait 5\n", "max_seconds": 900})));
    v
}

/// §6.1.1: after each routine, from a fresh load, `undefined` lists nothing.
#[test]
fn no_lookup_is_undefined_after_any_routine() {
    let mut missing = Vec::new();
    for (name, dir, image) in MODULES {
        let jobs: Vec<_> = routines()
            .into_iter()
            .map(|(r, req)| {
                std::thread::spawn(move || -> Option<(String, Json)> {
                    let mut s = module(dir, image, true)?;
                    ask(&mut s, req);
                    Some((r, ask(&mut s, json!({"cmd": "undefined"}))))
                })
            })
            .collect();
        for j in jobs {
            let Some((r, u)) = j.join().unwrap() else { return };
            if u["count"] != 0 {
                let addrs: Vec<&str> = u["lookups"].as_array().unwrap().iter().filter_map(|l| l["addr"].as_str()).collect();
                missing.push(format!("{name} {r}: {addrs:?}"));
            }
        }
    }
    assert!(missing.is_empty(), "undefined lookups:\n{}", missing.join("\n"));
}

/// The census's gated call sites whose table address the code computes in registers, so no
/// rule decodes it and the row has no address: 1GAA 0x292A reads the HEGO delay tables 0xC9C8 or
/// 0xC9E8 by bank (both defined; the gate [0xD7DC] = 0 keeps it shut), and 0x7ED0/0x7EE3 look up
/// a 2 x 2 copy of the KAM adaptive cells in registers, not calibration (research/05-hardware-io/
/// boa-definition/fragments/p1-system.notes.md, p3b-fuel.notes.md); BABY's are the same calls.
const UNADDRESSED: [(&str, &[&str]); 2] = [("1GAA", &["0x292A", "0x7ED0", "0x7EE3"]), ("BABY", &["0x7FFE", "0x8011"])];

/// §6.1.1-2: the census on the bench and on the engine reads nothing no entry defines, and
/// every gated call site's table or curve is defined too.
#[test]
fn the_census_finds_every_lookup_defined() {
    let mut missing = Vec::new();
    for (name, dir, image) in MODULES {
        let Some(mut s) = module(dir, image, false) else { return };
        ask(&mut s, json!({"cmd": "plant_files", "engine": ENGINE, "vehicle": AUTO}));
        let c = ask(&mut s, json!({"cmd": "census", "plant": "both"}));
        let known = UNADDRESSED.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, v)| *v);
        for row in c["rows"].as_array().unwrap() {
            let sites: Vec<&str> = row["call_sites"].as_array().map(|v| v.iter().filter_map(Json::as_str).collect()).unwrap_or_default();
            if row["addr"].is_null() && !sites.is_empty() && sites.iter().all(|s| known.contains(s)) {
                continue;
            }
            if row["entry"].is_null() {
                missing.push(format!("{name}: {} {} read={} sites {:?}", row["kind"], row["addr"], row["read"], row["call_sites"]));
            }
        }
    }
    assert!(missing.is_empty(), "census rows with no entry:\n{}", missing.join("\n"));
}

/// §6.1.3: every calibration address the code reads directly is inside a ledger entry (the
/// static list; the KOEO checksum's read of every byte is not a calibration read).
#[test]
fn every_calibration_read_is_defined() {
    let mut missing = Vec::new();
    for (name, dir, image) in MODULES {
        let Some(mut s) = module(dir, image, false) else { return };
        let reads = ask(&mut s, json!({"cmd": "cal_reads"}));
        let regions = ask(&mut s, json!({"cmd": "regions", "lo": "0x2000", "hi": "0xFFFF"}));
        let covered: Vec<(u32, u32)> = regions["regions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|g| g["ledger"] == true)
            .map(|g| (hex(&g["lo"]), hex(&g["hi"])))
            .collect();
        for r in reads["reads"].as_array().unwrap() {
            let a = hex(&r["addr"]);
            if !covered.iter().any(|&(lo, hi)| (lo..=hi).contains(&a)) {
                missing.push(format!("{name}: 0x{a:04X} read at {:?}", r["sites"]));
            }
        }
    }
    assert!(missing.is_empty(), "{} calibration reads outside every entry:\n{}", missing.len(), missing.join("\n"));
}

fn hex(v: &Json) -> u32 {
    u32::from_str_radix(v.as_str().unwrap().trim_start_matches("0x"), 16).unwrap()
}

/// §6.2.2: every external analogue input has its class and its open, short-to-ground and
/// short-to-reference levels.
#[test]
fn every_analogue_input_is_wired() {
    for (name, dir, image) in MODULES {
        let Some(mut s) = module(dir, image, false) else { return };
        let t = ask(&mut s, json!({"cmd": "fault_targets"}));
        let targets = t["targets"].as_array().unwrap();
        assert!(targets.len() >= 11, "{name}: {t}");
        for x in targets {
            let n = x["name"].as_str().unwrap();
            if INTERNAL.contains(&n) {
                continue;
            }
            assert!(x["class"].is_string(), "{name} {n}: no class");
            for k in ["open", "short_ground", "short_vref"] {
                assert!(x[k]["counts"].is_number(), "{name} {n}: no {k} level");
            }
        }
    }
}

/// The inputs whose codes only KOER sets: the oxygen sensors (the KOER EGO step drives the
/// mixture rich and lean and reports a sensor that never switched; their continuous codes are
/// calibrated off: research/05-hardware-io/boa-definition/fragments/p2-ego-monitor.notes.md).
const KOER_ONLY: [&str; 2] = ["ego1", "ego2"];

/// §6.2.2: each wire fault with an `expect` code sets it. The fault is put on with the engine
/// warm in Park, the engine runs 60 s, is stopped, and KOEO is read with STI grounded: the code
/// is in the fast block, from the engine-off test or from the continuous memory after the
/// separator (`expect fault-codes`). For the oxygen sensors, KOER is run with the engine warm
/// and the fault on, as the built-in KOER drives it (brake, goose).
#[test]
fn each_wire_fault_sets_its_code() {
    let mut cases = Vec::new();
    for (name, dir, image) in MODULES {
        let Some(mut s) = module(dir, image, false) else { return };
        let t = ask(&mut s, json!({"cmd": "fault_targets"}));
        for x in t["targets"].as_array().unwrap() {
            let n = x["name"].as_str().unwrap().to_string();
            for (key, kind) in [("open", "open"), ("short_ground", "short-ground"), ("short_vref", "short-vref")] {
                if x["expect"][key].is_string() && x[key]["label"] != "UNKNOWN" {
                    cases.push((name, dir, image, n.clone(), kind));
                }
            }
        }
    }
    assert!(cases.len() >= 30, "{cases:?}");
    let jobs: Vec<_> = cases
        .into_iter()
        .map(|(name, dir, image, n, kind)| {
            std::thread::spawn(move || {
                let mut s = module(dir, image, true).unwrap();
                let text = if KOER_ONLY.contains(&n.as_str()) {
                    format!("ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 30\nfault {n} {kind}\nwait 5\nsti ground\nwait until phase self-test-koer timeout 30\nwait 10\nbrake 50\nwait 2\nbrake 0\nwait 52\nthrottle 100\nwait 0.3\nthrottle 0\nwait until codes-sent timeout 120\nexpect fault-codes\nsti open\n")
                } else {
                    format!("ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 20\nfault {n} {kind}\nwait 60\nstop\nwait 3\nkey cycle\nsti ground\nanswer prompts\nwait until codes-sent timeout 120\nexpect fault-codes\nsti open\n")
                };
                let r = ask(&mut s, json!({"cmd": "routine", "text": text, "max_seconds": 400}));
                (format!("{name} {n} {kind}"), r)
            })
        })
        .collect();
    let mut bad = Vec::new();
    for j in jobs {
        let (case, r) = j.join().unwrap();
        if r["status"] != "finished" || r["failed"] != 0 {
            let fails: Vec<&Json> = r["log"].as_array().unwrap().iter().filter(|l| l["kind"] == "fail").collect();
            bad.push(format!("{case}: {fails:?}"));
        }
    }
    assert!(bad.is_empty(), "wire faults that did not set their code:\n{}", bad.join("\n"));
}

/// §6.4: `reverify` passes on both ledgers (every reference against the image's bytes, every
/// evidence log replayed).
#[test]
fn reverify_passes() {
    for (name, dir, image) in MODULES {
        let Some(mut s) = module(dir, image, false) else { return };
        let r = handle_line(&mut s, &json!({"cmd": "reverify"}).to_string(), Path::new(".")).unwrap();
        assert_eq!(r["ok"], true, "{name}: {r}");
        assert_eq!(r["passed"], true, "{name}: {}", r["failed"]);
    }
}
