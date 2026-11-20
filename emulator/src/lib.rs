//! Ford EEC-IV (Intel 8061) emulator.
//!
//! Design and every semantic decision trace back to the research corpus in `../research`
//! (notably `08-emulator-notes/`, `03-instruction-set/`, Ford's EEC-IV Software Manual).
//!
//! Status: CPU core (M0-M2), 8061 interrupt controller, master I/O timer, watchdog, A/D,
//! HSI (sample, transition mask, 11-deep FIFO + holding register, pin and data-available
//! interrupts), HSO (12-deep command file + holding register, Ford channel/interrupt rules,
//! pins 0-9), LSO (with change log) and BIDI ports, an STO trouble-code decoder, and an
//! A9L-specific bench harness (KOEO self-test runs end to end).
//! An engine simulator (`engine`) drives the crank signal and sensors from a simple engine model.
//! Not yet modelled: 8065 banking, exact per-mode state timing.

pub mod bus;
pub mod cpu;
pub mod cycle;
pub mod decode;
pub mod defs;
pub mod engine;
pub mod harness;
pub mod identity;
pub mod ignition;
pub mod periph;
pub mod routine;
pub mod session;
pub mod sto;
pub mod tables;

pub use bus::Bus;
pub use cpu::{Cpu, Event};
pub use decode::{decode, Instr};

/// Convenience: build a CPU with `image` loaded and reset.
pub fn machine_with_rom(image: &[u8]) -> Result<Cpu, String> {
    let mut bus = Bus::new();
    bus.load_rom(image)?;
    Ok(Cpu::new(bus))
}
