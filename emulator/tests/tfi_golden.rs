//! Stock A9L (TFI) on the dyno: the PIP, IDM and SPOUT edge trace is pinned to the one main
//! produced before the ignition models were generalised. The expected counts and hashes were
//! recorded by running this same test at 4b52fdb (with `Periph::hsi_edge_log` added there), so a
//! change to the crank clock, the TFI decode or the IDM timing of the stock engine fails here.
//! Skips if the A9L image is not in the research corpus.
mod common;

use eec_emu::engine::{EngineMode, EngineSim};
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

#[test]
fn stock_a9l_dyno_edge_trace_matches_main() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.periph.hsi_edge_log = Some(Vec::new());
    cpu.bus.periph.hso_log_limit = usize::MAX;
    let mut e = EngineSim::a9l();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    harness::run_seconds(&mut cpu, &mut e, 1.0);
    e.ctl.mode = EngineMode::Crank;
    e.ctl.rpm = 800.0;
    harness::run_seconds(&mut cpu, &mut e, 2.0);
    assert_eq!(e.ctl.mode, EngineMode::Run, "started on the dyno");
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
    let got = [(pip.len(), hash(&pip)), (idm.len(), hash(&idm)), (spout.len(), hash(&spout))];
    eprintln!("PIP, IDM, SPOUT: {got:?}");
    assert_eq!(got, GOLDEN, "the stock A9L dyno trace (PIP, IDM, SPOUT) differs from main's");
}

/// Recorded at 4b52fdb: (edges, FNV-1a hash) for PIP, IDM and SPOUT.
const GOLDEN: [(usize, u64); 3] = [(1386, 13659929055144404771), (1384, 6364077183429672150), (1385, 240305582454613333)];
