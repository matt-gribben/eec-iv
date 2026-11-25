#![allow(dead_code)]
//! Shared helpers for the DCL/CART proofs (`tests/dcl_*.rs`).

#[path = "../common/mod.rs"]
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::dcl::{vp, Dcl, Plan, Token};
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use std::path::PathBuf;

#[allow(unused_imports)]
pub use common::{corpus, moved, required};

/// The CART page of every 8061 image in the corpus (mask option "A").
pub const PAGE: u16 = 0x0900;

/// A machine for catalog image `rel` (path under `research/09-calibrations/`), with a CART
/// attached at reset. `None` only when the corpus directory is absent.
pub fn machine(rel: &str) -> Option<Cpu> {
    let rom = required(rel)?;
    let mut cpu = machine_with_rom(&rom).expect("loads");
    cpu.bus.attach_cart(PAGE);
    Some(cpu)
}

/// Run from reset to `secs` seconds of ECU time, servicing the host.
pub fn boot(cpu: &mut Cpu, dcl: &mut Dcl, secs: f64) {
    let target = (secs * DEFAULT_STATES_PER_SECOND as f64) as u64;
    dcl.run_for(cpu, target.saturating_sub(cpu.states));
}

pub fn research() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/06-diagnostics/dcl-research")
}

/// The PID map rows `carthost` sends (one row per frame, repeated every four frames).
pub const CARTHOST_ROWS: [[u8; 5]; 4] = [
    [0x01, 0x11, 0x09, 0x0D, 0x0E],
    [0x06, 0x10, 0x05, 0x0F, 0x15],
    [0x0C, 0x04, 0x08, 0x0B, 0x17],
    [0x1A, 0x1B, 0x02, 0x03, 0x12],
];

/// The host script of `carthost` (research/06-diagnostics/dcl-research/tools/src/bin/carthost.rs):
/// one plan per block from the first frame 0. Blocks 0-1 silent; 2: 81/4 parameter 0 (baud
/// 2400); 3 silent; 4: 01/4; 5: 41/6; 6: 21/6 with the PID map in the data slots; 7-8: 21/6;
/// 9-10: 26/4; 11: 03/1; then silent. `map4`: the fifth map word of each row is left silent.
pub fn carthost_plans(blocks: usize, map4: bool) -> Vec<Plan> {
    (0..blocks)
        .map(|b| {
            let c = |code, nib, p| Plan::command(Token::new(code, nib), p);
            match b {
                2 => c(0x81, 4, 0),
                4 => c(0x01, 4, 0),
                5 => c(0x41, 6, 0),
                6 => c(0x21, 6, 0).with_rows(
                    CARTHOST_ROWS
                        .iter()
                        .map(|r| r.iter().enumerate().map(|(i, &p)| (!(map4 && i == 4)).then_some(vp(p, 8))).collect())
                        .collect(),
                ),
                7 | 8 => c(0x21, 6, 0),
                9 | 10 => c(0x26, 4, 0),
                11 => c(0x03, 1, 0),
                _ => Plan::silent(),
            }
        })
        .collect()
}

/// The frame lines of a carthost log, without the time column: (block, line).
pub fn carthost_log(name: &str) -> Vec<(i64, String)> {
    let text = std::fs::read_to_string(research().join("runs").join(name)).expect("carthost log");
    text.lines()
        .filter_map(|l| {
            let t = l.trim_start();
            let rest = t.split_once("ms ")?.1.trim_start();
            if !rest.starts_with('b') {
                return None;
            }
            let block: i64 = rest[1..].split_whitespace().next()?.parse().ok()?;
            Some((block, rest.split_whitespace().collect::<Vec<_>>().join(" ")))
        })
        .collect()
}
