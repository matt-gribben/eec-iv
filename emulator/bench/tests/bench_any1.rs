//! `eec-bench` on ANY1 (58665f2f, the native EDIS-6 strategy) with its own engine profile: a
//! command log run on the dyno replays into a fresh session to the same machine. Skips without
//! the research tree.

use eec_bench::{handle_line, replay, serve};
use eec_emu::session::Session;
use serde_json::Value as Json;
use std::path::{Path, PathBuf};

/// The repository's ledgers, read at run time (nothing is compiled in).
fn library() -> &'static std::sync::Arc<eec_emu::ledger::Registry> {
    static REG: std::sync::OnceLock<std::sync::Arc<eec_emu::ledger::Registry>> = std::sync::OnceLock::new();
    REG.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
        eec_emu::ledger::Registry::load_dir(&dir).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>()))
    })
}

/// A session that matches images against [`library`].
fn session() -> Session {
    Session::with_registry((library()).clone())
}

/// ANY1.bin beside its ledger; `None` without the research tree.
fn any1() -> Option<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
    if !corpus.is_dir() {
        return None;
    }
    let p = corpus.join("58665f2f/roms/ANY1.bin");
    assert!(p.is_file(), "58665f2f/roms/ANY1.bin is missing from the corpus at {}", corpus.display());
    Some(p)
}

/// pc, machine states, instructions, stack pointer.
type Registers = (u16, u64, u64, u16);

/// Everything a replay must reproduce: RAM, registers, outputs, and the session's view.
fn machine_state(s: &mut Session) -> (Vec<u8>, Registers, Vec<Json>) {
    let cpu = s.cpu().unwrap();
    let ram: Vec<u8> = (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect();
    let regs = (cpu.pc, cpu.states, cpu.stats.instructions, cpu.sp());
    let views = ["{\"cmd\":\"outputs\",\"last\":16384}", "{\"cmd\":\"inputs\"}", "{\"cmd\":\"lookups\"}", "{\"cmd\":\"snapshots\"}", "{\"cmd\":\"engine\"}", "{\"cmd\":\"info\"}"]
        .iter()
        .map(|l| handle_line(s, l, Path::new(".")).unwrap())
        .collect();
    (ram, regs, views)
}

/// ANY1 by its real path (the ledger beside it), the engine plant on the dyno: crank, start,
/// 2500 RPM part throttle, a snapshot, the SAW wire pulled, a restore, a coil opened and closed.
/// The engine status is ANY1's EDIS-6 from its own selector (`scalar.ign_type` = 4, no `hphidres`
/// key), 3 PIPs per revolution, six cylinders fuelled by two banks of three (not spark only). The
/// saved log replays into a fresh session to the same RAM, registers, outputs and views.
#[test]
fn an_any1_edis6_log_replays() {
    let Some(rom) = any1() else { return };
    let path = serde_json::to_string(rom.to_str().unwrap()).unwrap();
    let script = format!(
        r#"{{"cmd":"load","path":{path}}}
{{"cmd":"plant","plant":"engine"}}
{{"cmd":"engine","hold":true,"temperature":85,"rpm":2500,"throttle":15}}
{{"cmd":"run","seconds":1}}
{{"cmd":"engine","mode":"crank"}}
{{"cmd":"run","seconds":3}}
{{"cmd":"snapshot","name":"edis6"}}
{{"cmd":"engine","spark_out_open":true}}
{{"cmd":"run","seconds":0.5}}
{{"cmd":"restore","name":"edis6"}}
{{"cmd":"engine","coil_open":2}}
{{"cmd":"run","seconds":0.5}}
{{"cmd":"engine","coil_open":0,"spark_out_open":false}}
{{"cmd":"run","seconds":0.3}}
"#
    );
    let mut original = session();
    let mut out = Vec::new();
    let served = serve(&mut original, script.as_bytes(), &mut out, Path::new(".")).unwrap();
    let text = String::from_utf8_lossy(&out).to_string();
    assert_eq!(served.errors, 0, "{text}");
    let load: Json = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!((load["ledger"].as_str(), load["ledger_state"].as_str()), (Some("v3-58665f2f230dd1ef"), Some("beside")), "{load}");
    let status = handle_line(&mut original, "{\"cmd\":\"engine\"}", Path::new(".")).unwrap();
    assert_eq!(status["mode"], "run", "{status}");
    let ign = &status["ignition"];
    assert_eq!(ign["kind"], "edis-6", "{ign}");
    assert_eq!((ign["from_calibration"].as_bool(), ign["selector"].as_i64()), (Some(true), Some(4)), "{ign}");
    assert!(ign.get("hphidres").is_none(), "hphidres is GUFB's name for its selector: {ign}");
    assert_eq!((ign["spark_only"].as_bool(), ign["pips_per_rev"].as_f64(), ign["cylinders"].as_i64()), (Some(false), Some(3.0), Some(6)), "{ign}");
    assert!(ign["misses"].as_u64().unwrap() > 0, "coil B was open for half a second: {ign}");
    let log_line = handle_line(&mut original, "{\"cmd\":\"log\"}", Path::new(".")).unwrap().to_string();
    let want = machine_state(&mut original);
    let lost = want.2[0]["hso_lost"].as_u64();
    eprintln!("HSO commands lost from the session's log: {lost:?}");
    let mut fresh = session();
    let r = replay(&mut fresh, log_line.as_bytes(), &mut Vec::new(), Path::new(".")).unwrap();
    assert_eq!((r.responses, r.errors), (14, 0));
    let got = machine_state(&mut fresh);
    assert!(got.0 == want.0, "RAM differs after replay");
    assert_eq!(got.1, want.1, "registers (pc, states, instructions, sp)");
    for (g, w) in got.2.iter().zip(&want.2) {
        assert_eq!(g, w, "session view differs after replay");
    }
}
