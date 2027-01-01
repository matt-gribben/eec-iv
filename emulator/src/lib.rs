//! Ford EEC-IV (Intel 8061) emulator.
//!
//! Design and every semantic decision trace back to the research corpus in `../research`
//! (notably `08-emulator-notes/`, `03-instruction-set/`, Ford's EEC-IV Software Manual).
//!
//! Status: CPU core (M0-M2), 8061 interrupt controller, master I/O timer, watchdog, A/D,
//! HSI (sample, transition mask, 11-deep FIFO + holding register, pin and data-available
//! interrupts), HSO (12-deep command file + holding register, Ford channel/interrupt rules,
//! pins 0-9), LSO (with change log) and BIDI ports, an STO trouble-code decoder, and a
//! profile-driven bench harness (KOEO self-test runs end to end on A9L). Strategy-specific data
//! comes from strategy ledgers (`ledger`).
//! An engine simulator (`engine`) drives the crank signal and sensors from a simple engine model.
//! 8065 (EEC-V): the loader classifies each image (`image`), and 8065 images run on the 8065
//! core (`cpu65`, `bus65`): ROMBANK/BANKn/ALT/RETEI, register and memory banks, the 8065 SFR map.
//! Not yet modelled: 8065 interrupts, timers, HSO CAM, HSI FIFO and the I/O expander chip; exact
//! per-mode state timing.

pub mod addr;
pub mod asm;
pub mod bounded;
pub mod bus;
pub mod bus65;
pub mod caledit;
pub mod cart;
pub mod charge;
pub mod companion;
pub mod connector;
pub mod cpu;
pub mod cpu65;
pub mod codes;
pub mod cycle;
pub mod dcl;
pub mod debug;
pub mod decode;
pub mod defs;
pub mod details;
pub mod draft;
pub mod engine;
pub mod faults;
pub mod gearbox;
pub mod trans_connector;
pub mod health;
pub mod harness;
pub mod identity;
pub mod identity65;
pub mod census;
pub mod datainfo;
pub mod notes;
pub mod program;
pub mod slice;
pub mod regions;
pub mod ignition;
pub mod image;
pub mod induction;
pub mod ledger;
pub mod ledger_edit;
pub mod library;
pub mod obd;
pub mod periph;
pub mod periph65;
pub mod phase;
pub mod power;
pub mod routine;
pub mod runtime;
pub mod scan_scp;
pub mod scp;
pub mod session;
pub mod sha256;
pub mod sound;
pub mod sto;
pub mod tables;
pub mod toml;

pub use bus::Bus;
pub use cpu::{Cpu, CpuKind, Event};
pub use decode::{decode, decode_8065, Instr};
pub use image::ImageInfo;

/// Convenience: build a CPU with `image` loaded and reset. The image decides the processor
/// (8061 or 8065, [`image::classify`]); `cpu.kind()` and `cpu.bus.image` report it.
pub fn machine_with_rom(image: &[u8]) -> Result<Cpu, String> {
    let mut bus = Bus::new();
    bus.load_rom(image)?;
    Ok(Cpu::new(bus))
}

/// As [`machine_with_rom`], with an explicit bank layout for a multi-bank 8065 image (`None`:
/// detected from the image).
pub fn machine_with_layout(image: &[u8], layout: Option<&image::BankLayout>) -> Result<Cpu, String> {
    let mut bus = Bus::new();
    bus.load_rom_with_layout(image, layout)?;
    Ok(Cpu::new(bus))
}
