//! Stock A9L (TFI) on the dyno: the PIP, IDM and SPOUT edge traces of two runs are pinned, so a
//! change to the crank clock, the TFI decode or the IDM timing of the stock engine fails here.
//! - The run with a 1 s wait before the crank (`GOLDEN`) was recorded at 614d947 plus the crank
//!   gate fix (build plan D3, in the commit that adds this line): Run now comes 0.5 s or more
//!   after the crank starts, where main's engine let the wait count towards that gate.
//! - The run cranked at t = 0 (`GOLDEN_T0`) was main's: recorded at 9958288, before the fix,
//!   which could not move it. That engine code passed the old `GOLDEN` (recorded at 4b52fdb,
//!   before the ignition models were generalised).
//! - Both were re-recorded for the cold-start plant (the crank on the starter's torque line, Run
//!   on combustion), the same on Linux and macOS.
//!
//! Skips if the A9L image is not in the research corpus.
mod common;

use eec_emu::engine::EngineMode;
use eec_emu::harness;
use eec_emu::machine_with_rom;

/// FNV-1a over the trace, in order.
fn hash(trace: &[(u64, u8, bool)]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &(state, pin, level) in trace {
        for b in state.to_le_bytes().into_iter().chain([pin, level as u8]) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// The stock A9L dyno run: hot, on the dyno, `off_wait` seconds powered with the engine stopped,
/// crank at 800 RPM until it starts, then a sweep. Returns (edges, FNV-1a hash) for PIP, IDM and
/// SPOUT.
fn dyno_trace(rom: &[u8], off_wait: f64) -> [(usize, u64); 3] {
    let mut cpu = machine_with_rom(rom).unwrap();
    cpu.bus.periph.hsi_edge_log = Some(Vec::new());
    cpu.bus.periph.hso_log_limit = usize::MAX;
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    if off_wait > 0.0 {
        harness::run_seconds(&mut cpu, &mut e, off_wait);
    }
    e.set_mode(EngineMode::Crank);
    e.ctl.rpm = 800.0;
    harness::run_seconds(&mut cpu, &mut e, 2.0);
    assert_eq!(e.mode(), EngineMode::Run, "started on the dyno");
    for (rpm, throttle, secs) in [(1500.0, 0.2, 1.0), (3000.0, 0.0, 1.0), (6000.0, 0.6, 0.5), (900.0, 0.0, 1.0)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        harness::run_seconds(&mut cpu, &mut e, secs);
    }
    let p = &cpu.bus.periph;
    let hsi = p.hsi_edge_log.as_ref().unwrap();
    let pip: Vec<_> = hsi.iter().copied().filter(|e| e.1 == 0).collect();
    let idm: Vec<_> = hsi.iter().copied().filter(|e| e.1 == 7).collect();
    // SPOUT is HSO channel 5; bit 4 of the command is the pin level.
    let spout: Vec<_> = p.hso_log.iter().filter(|h| h.cmd & 0x0F == 5).map(|h| (h.state, 5u8, h.cmd & 0x10 != 0)).collect();
    [(pip.len(), hash(&pip)), (idm.len(), hash(&idm)), (spout.len(), hash(&spout))]
}

#[test]
fn stock_a9l_dyno_edge_trace_matches_main() {
    let Some(rom) = common::a9l_image() else { return };
    let got = dyno_trace(&rom, 1.0);
    eprintln!("PIP, IDM, SPOUT: {got:?}");
    assert_eq!(got, GOLDEN, "the stock A9L dyno trace (PIP, IDM, SPOUT) differs from the recorded one");
}

/// T33: the same run cranked at t = 0, with no wait before the crank. The engine's first step
/// already sees the crank, so the crank gate counts from the start either way, and this trace
/// stays pinned to the TFI decode main had before the ignition models were generalised.
#[test]
fn stock_a9l_dyno_edge_trace_from_t0() {
    let Some(rom) = common::a9l_image() else { return };
    let got = dyno_trace(&rom, 0.0);
    eprintln!("PIP, IDM, SPOUT from t = 0: {got:?}");
    assert_eq!(got, GOLDEN_T0, "the stock A9L dyno trace cranked at t = 0 differs from main's");
}

/// Recorded at 614d947 plus the crank gate fix: (edges, FNV-1a hash) for PIP, IDM and SPOUT.
/// Named (cold-start plant, change 4): the crank spins up from rest on the starter's torque line
/// (it was 200 RPM from the first crank step) and becomes Run on combustion past the starter's
/// free speed (it was the 0.5 s gate), so the crank's edges move and fewer come in the run; and
/// again with the port film held in engine cycles (the catch came later on the starter), which
/// cold-start-fixes.md F1 limits to 1000 rpm and above: the crank is below it, so the trace is
/// back, bit for bit, at the film-in-seconds pin (it was [(1342, 5739933983698709582), (1340,
/// 17033885683115775776), (1342, 6910727181853215454)] from ae9b449).
/// Was [(1355, 14361000547692163304), (1354, 5327513320362983410), (1355, 2053099999670061872)].
/// Named (N1, na-breathing.md): the engine breathes through its engine file's intake, so the
/// crank's air and the instant it catches move, and two fewer edges come in the run; was [(1348,
/// 9722376859334651941), (1346, 2678288852555881833), (1347, 16576902852139014403)].
/// Named (RUTH R11, r11-plant-physics.md section 2): the 5.0's rubbing friction is its engine
/// file's Chen-Flynn set (0.81 bar and its speed and pressure terms) in place of the plant's one
/// line, so the crank's run-up and the instant it catches move, and one or two more edges come in
/// the run; was [(1346, 15698897163575348900), (1344, 16476367110367208786), (1345,
/// 826464379826983937)].
/// Named (2026-11-30, cold-oil friction, the sourced starter line, Burrows' start ratio and the
/// cold burn: the crank turns at another speed on another line, so it catches at another
/// instant); was [(1347, 11628334094909001728), (1346, 6994223942577879497), (1346,
/// 9100417584085278959)].
/// Named (2026-12-01, v8-friction.md: the 5.0's oil is 5W-30, one Ford lists for the car, on
/// Morgan's Walther constants, so the 85 degC run rubs a hair less than with 10W-30 and catches
/// at another instant; recorded on macOS only); was [(1341, 17023817024113720116), (1340,
/// 7635985633799402198), (1341, 18330258002398544898)].
const GOLDEN: [(usize, u64); 3] = [(1341, 12981828424439669802), (1340, 7817770545571025500), (1341, 2104222957482400865)];

/// Recorded at 9958288 (main's engine code) for the run cranked at t = 0. Named (cold-start plant,
/// change 4), as `GOLDEN`: was [(1355, 12305058875735206084), (1354, 4213892435430950756), (1355,
/// 13612275399909798381)]. Back at the film-in-seconds pin with F1, as `GOLDEN` (from ae9b449 it was
/// [(1351, 17596511081906699187), (1350, 14648594969154725072), (1351, 1592359654743049620)]).
/// Named (N1), as `GOLDEN`: was [(1354, 1206452217230405090), (1352, 6963075298582619967), (1353,
/// 15669970289105380084)].
/// Named (RUTH R11), as `GOLDEN`: was [(1355, 7523217087216498813), (1354, 13576341045750286726),
/// (1355, 122445498534258862)].
/// Named (2026-11-30), as `GOLDEN`: was [(1356, 12710686816018073665), (1354,
/// 8476360195413785674), (1355, 17459825533316000718)].
/// Named (2026-12-01, the 5.0's 5W-30), as `GOLDEN`: was [(1349, 10221795858531589131), (1348,
/// 8653093907013814342), (1348, 3016449520105767004)].
const GOLDEN_T0: [(usize, u64); 3] = [(1349, 17692352128437990460), (1348, 15074980706597917238), (1348, 2805003121081859472)];
