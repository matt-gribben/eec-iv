//! The CART on the strategies that do not use the handshake: CZAJL DZA1 (starts in CART mode),
//! DC/LUX0 (CART code switched off by calibration) and A9L (no CART code).
mod dcl_common;

use dcl_common::*;
use eec_emu::cart::{LostReason, WireEvent};
use eec_emu::cpu::Cpu;
use eec_emu::dcl::{cmd, DclError, Dcl, MapEntry};
use eec_emu::machine_with_rom;
use eec_emu::periph::STATES_PER_SECOND;

/// FACT (window-scan.md, `probe`): DZA1's DCL configuration byte (0x03 at 0xE61D) says "start in
/// CART mode": its start-up writes CCR 0x90 (reset, interrupt, CART, 2400) and it never answers
/// the UART handshake. With the CART attached, frames come at 2400 baud from start-up, with no
/// UART traffic at all, and the host can run commands at that rate.
#[test]
fn dza1_starts_in_cart_mode_without_the_handshake() {
    let Some(mut cpu) = machine("eec-iv/eecanalyzer/CZAJL/DZA1.bin") else { return };
    let mut d = Dcl::new();
    d.host.log = Some(Vec::new());
    boot(&mut cpu, &mut d, 2.0);
    let c = cpu.bus.cart().unwrap();
    assert!(!c.uart_mode());
    assert_eq!(c.stats.ccr_changes.first().map(|x| x.1), Some(0x90), "{:?}", c.stats.ccr_changes);
    assert!(c.stats.ccr_changes.iter().all(|&(_, v)| v & 0x08 == 0), "never UART: {:?}", c.stats.ccr_changes);
    assert!(c.stats.interrupts > 10 && c.stats.words_sent > 10, "{:?}", c.stats);
    // Nothing was sent to it, and it sent no UART character.
    assert_eq!(c.stats.bytes_sent, 0);

    assert_eq!(d.detect_baud(&mut cpu), Ok(2400));
    let r = d.command(&mut cpu, cmd::STATUS, 0).unwrap();
    assert_eq!((r.received_echo(), r.executing_echo()), (Some(0x03), Some(0x03)));
    let ids: Vec<Option<u8>> = r.run.frames.iter().map(|f| f.id).collect();
    assert_eq!(ids, (0..16).map(Some).collect::<Vec<_>>());
    assert!(r.run.frames.iter().all(|f| f.baud == 2400));

    // The PID map read back, decoded (marker nibble 8, as ZA0). FACT (DZA1 `552a-5545`): with Rbd
    // bit 2 clear command 23 skips IW3 and IW4 and still transmits them, so frame 0 carries
    // what those registers held: IW4 0xFFFF fails parity and decodes as no entry.
    let rows: Vec<Vec<u8>> = CARTHOST_ROWS.iter().map(|r| r.to_vec()).collect();
    assert_eq!(d.read_pid_values(&mut cpu, &rows).unwrap().len(), 16 * 5);
    let map = d.read_pid_map(&mut cpu, 5).unwrap();
    assert_eq!(map.len(), 16);
    let row = |f: u8| -> Vec<Option<MapEntry>> { CARTHOST_ROWS[f as usize % 4].iter().map(|&pid| Some(MapEntry { pid, marker: 8 })).collect() };
    let (f0, e0) = &map[0];
    assert_eq!(*f0, 0);
    assert_eq!(e0[2], None, "IW4 0xFFFF");
    assert_eq!(e0[0], row(0)[0]);
    assert!(map[1..].iter().all(|(f, e)| *e == row(*f)), "{map:?}");

    // The UART handshake gets no answer. The model drops every UART character sent while the
    // CART is in CART mode (`LostReason::CartMode`, a model choice: on a module the characters
    // that fall in receive slots would be taken as slot data, HWREF Figure 16-12), so the
    // strategy never sees a UART message.
    assert_eq!(d.echo_module_id(&mut cpu), Err(DclError::Timeout("the Echo Module ID reply")));
    let lost = d.host.log.as_ref().unwrap().iter().filter(|e| matches!(e, WireEvent::HostByteLost { reason: LostReason::CartMode, .. })).count();
    assert_eq!(lost, 33, "three tries of 11 bytes");
}

/// The DC/LUX0 strategy (six images) carries CART code that its calibration switches off
/// (0x95C6 = 0; window-scan.md). With the CART attached they never write it, so it never
/// raises an interrupt or sends a word, and the handshake gets no answer. With the byte set to 1
/// (as `carthost DC/DC.BIN 6 95c6=01`) DC starts its broadcast design: CCR 0x10 by a byte store
/// (no reset), FLR 8, IW0 and IW1 transmitted.
#[test]
fn dc_and_lux0_never_start_the_cart() {
    let images = [
        "eec-iv/eecanalyzer/DC/DC.BIN",
        "eec-iv/eecanalyzer/DC/DE.bin",
        "eec-iv/eecanalyzer/LUX0/DE.BIN",
        "eec-iv/eecanalyzer/LUX0/DA1.BIN",
        "eec-iv/eecanalyzer/LUX0/DB1.BIN",
        "eec-iv/mercury64/KID2/DA1.bin",
    ];
    for img in images {
        let Some(mut cpu) = machine(img) else { return };
        assert_eq!(cpu.bus.peek8(0x95C6), 0, "{img}: DCL switched off by calibration");
        let mut d = Dcl::new();
        boot(&mut cpu, &mut d, 2.0);
        assert!(d.echo_module_id(&mut cpu).is_err(), "{img}");
        d.run_for(&mut cpu, STATES_PER_SECOND);
        let s = &cpu.bus.cart().unwrap().stats;
        assert_eq!((s.ccr_writes, s.interrupts, s.words_sent, s.bytes_sent), (0, 0, 0, 0), "{img}: {s:?}");
        // The interrupt is off (CCR bit 4 clear), so the CART never raises the external interrupt
        // pending bit, which the strategy's mask (bit 4 clear) would otherwise hide.
        assert_eq!(cpu.bus.periph.int_pending & 0x10, 0, "{img}");
        // Still the hardware-reset CART: CART mode, free-running all-receive frames.
        assert!(s.frames > 0 && s.cpu_accesses == 0, "{img}: {s:?}");
    }

    let Some(rom) = required("public/eec-iv/eecanalyzer/DC/DC.BIN") else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.mem[0x95C6] = 1;
    cpu.bus.attach_cart(PAGE);
    let mut d = Dcl::new();
    boot(&mut cpu, &mut d, 2.0);
    let s = &cpu.bus.cart().unwrap().stats;
    assert_eq!(s.ccr_changes.first().map(|x| x.1), Some(0x10), "{s:?}");
    assert_eq!(s.soft_resets, 0);
    assert!(s.interrupts > 5 && s.words_sent > 5, "{s:?}");
    assert_eq!(d.detect_baud(&mut cpu), Ok(2400));
    d.run_for(&mut cpu, 7 * STATES_PER_SECOND);
    let b = d.host.blocks.back().expect("a block");
    for f in &b.frames {
        assert_eq!((f.flr, f.tcr), (Some(8), Some(0x0003)), "{}", f.carthost_line(b.index as i64));
        assert!(f.ecu(0).is_some() && f.ecu(1).is_some());
    }
    // The carthost run of the same patch, from its second block on (the first frames depend on
    // start-up timing): every frame the same.
    let theirs: Vec<String> = carthost_log("carthost-DC.txt")
        .into_iter()
        .filter(|(b, _)| *b >= 1)
        .map(|(_, l)| l.split_whitespace().skip(1).collect::<Vec<_>>().join(" "))
        .collect();
    let mine: Vec<String> = d
        .host
        .blocks
        .iter()
        .filter(|b| b.index >= 1)
        .flat_map(|b| b.frames.iter().map(move |f| f.carthost_line(b.index as i64)))
        .map(|l| l.split_whitespace().skip(1).collect::<Vec<_>>().join(" "))
        .collect();
    assert!(theirs.len() >= 16 && mine.len() >= theirs.len(), "{} {}", theirs.len(), mine.len());
    assert_eq!(&mine[..theirs.len()], &theirs[..]);

    // DC's broadcast design runs no host commands: command 81 changes nothing, and the client
    // says so instead of returning a reply.
    assert_eq!(d.set_baud(&mut cpu, 3), Err(DclError::BaudNotChanged { want: 19200 }));
    assert_eq!(cpu.bus.cart().unwrap().baud(), 2400);
}

fn trace(cpu: &mut Cpu, secs: f64) -> (u64, Vec<u8>) {
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let mut h: u64 = 0xcbf29ce484222325;
    while cpu.states < end {
        cpu.step();
        for x in [cpu.pc as u64, cpu.states] {
            h ^= x;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    // The backing memory, not `peek8`: with a CART attached a read of 0900-093D shows its
    // registers, which A9L never accesses.
    (h, cpu.bus.mem[..0x2000].to_vec())
}

/// A9L has no CART code (window-scan.md): attaching a CART changes nothing. The instruction
/// trace (every PC and state count), RAM and outputs are the same with and without it, and the
/// strategy never touches a CART register.
#[test]
fn a9l_never_touches_the_cart() {
    let Some(rom) = required("public/eec-iv/openeec-A9L/A9L.bin") else { return };
    let mut plain = machine_with_rom(&rom).unwrap();
    let mut with = machine_with_rom(&rom).unwrap();
    with.bus.attach_cart(PAGE);
    let a = trace(&mut plain, 6.0);
    let b = trace(&mut with, 6.0);
    assert_eq!(a.0, b.0, "instruction trace");
    assert_eq!(a.1, b.1, "RAM");
    assert_eq!(plain.bus.periph.hso_log, with.bus.periph.hso_log);
    assert_eq!(plain.bus.periph.lso_log, with.bus.periph.lso_log);
    // Interrupt pending bits too: A9L masks the external interrupt, so a spurious pending bit
    // from the CART would not change the trace.
    assert_eq!(plain.bus.periph.int_pending, with.bus.periph.int_pending);
    assert_eq!(plain.bus.periph.int_mask, with.bus.periph.int_mask);
    let s = &with.bus.cart().unwrap().stats;
    assert_eq!((s.cpu_accesses, s.ccr_writes, s.interrupts), (0, 0, 0), "{s:?}");
    assert!(s.frames > 0, "the CART ran its reset frames");
}
