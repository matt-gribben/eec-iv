//! ANTI (GHAJ0, the native EDIS-4 strategy) on its own engine profile: the E4 proof on the dyno
//! (build plan `docs/plans/evidence/edis-e4/build-plan.md` S12; research
//! `research/05-hardware-io/anti-definition/profile-trace.md` §1, `edis-native/GHAJ0-ANTI.md` §1-§3).
//!
//! The oracle. ANTI stores its spark word at 0x0238 (signed quarter-degrees) before a min/max
//! clamp (0x6664-0x667B; min the signed byte [0xD32C], max the unsigned byte [0xD32D], read from
//! the ROM here), and sends SAW = 1540 − 25.6 × clamp(word)/4 µs on HSO 8 (0x668C-0x6694, FACT),
//! ANY1's encoding. The EDIS module decodes the SAW as 1536 − 25.6 × advance (FACT, P874), so the
//! advance the EDIS fires is clamp(word)/4 − 4/25.6°; the tests remove that fixed offset. P1
//! checks fired = commanded at 2 PIPs per revolution, with MAP (HSI 2) driven by the plant: with
//! no edges there ANTI does not fuel (FACT, GHAJ0-ANTI.md §4).
//!
//! Every image is ANTI.bin from the library (`GHAJ0/roms/`), edited before the machine is built
//! where a test changes a calibration byte. The engine plant is ANTI's own
//! (`EngineSim::for_ledger`) on its own engine, the YB 2.0 turbo; the dyno holds the RPM.
//! Skips without the research tree.
mod common;

use eec_emu::cpu::{Cpu, Event};
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness::InputModel;
use eec_emu::ignition::{EdisVariant, IgnitionKind};
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use eec_emu::tables::TableCursor;

/// ANTI's strategy key.
const ANTI: &str = "v3-39262206ff495d80";
/// The ignition type byte (`scalar.ign_type`) and PIPs per cycle (`scalar.pipsc`).
const IGN_TYPE: u16 = 0xCF36;
const PIPSC: u16 = 0xCF4A;
/// The spark word, stored before the clamp (`ram.saftot`).
const WORD: u16 = 0x0238;
/// The clamp bounds (`scalar.spark_min`, signed, and `scalar.spark_max`, unsigned).
const SPARK_MIN: u16 = 0xD32C;
const SPARK_MAX: u16 = 0xD32D;
/// The fixed offset of ANTI's (ANY1's) SAW encoding against the EDIS decode, degrees.
const OFFSET: f64 = 4.0 / 25.6;
/// Ra4 (RPM × 4) and Rda (bit 7 cranking, bit 2 under speed).
const RA4: u16 = 0x00A4;
const RDA: u16 = 0x00DA;

fn anti() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANTI.parse().unwrap()).expect("the ANTI ledger")
}

/// ANTI.bin from the library.
fn image() -> Option<Vec<u8>> {
    let l = anti();
    common::required(&common::member_path(&l.source, &l.reference_member().image))
}

/// ANTI.bin with `pokes` (address, byte) applied to the image before the machine is built (the
/// bus ignores the strategy's ROM writes; the image is edited, as `poke_cal` does).
fn anti_with(pokes: &[(u16, u8)]) -> Option<Cpu> {
    let mut rom = image()?;
    let start = 0x10000 - rom.len();
    let at = |addr: u16| addr as usize - start;
    assert_eq!((rom[at(IGN_TYPE)], rom[at(PIPSC)]), (4, 4), "stock ANTI: type byte 4, 4 PIPs per cycle");
    for &(a, v) in pokes {
        rom[at(a)] = v;
    }
    let cpu = machine_with_rom(&rom).unwrap();
    assert_eq!(cpu.bus.rom_start as usize, start, "the image maps up to 0xFFFF");
    Some(cpu)
}

/// ANTI's engine plant, from its ledger.
fn engine() -> EngineSim {
    EngineSim::for_ledger(anti()).expect("ANTI declares engine")
}

/// Runs for `secs`, the plant updating the inputs and the cursor watching every instruction.
fn run(cpu: &mut Cpu, e: &mut EngineSim, cursor: &mut TableCursor, secs: f64) {
    let end = cpu.states + (secs * DEFAULT_STATES_PER_SECOND as f64) as u64;
    while cpu.states < end {
        e.update(cpu);
        cursor.observe(cpu);
        match cpu.step() {
            Event::Illegal { .. } => panic!("illegal opcode at {:04X}", cpu.pc),
            Event::WatchdogReset => panic!("watchdog reset"),
            _ => {}
        }
    }
}

/// Hot engine on the dyno: key on for 1 s, crank until it starts by itself, then held at `rpm`.
fn start_on_dyno(cpu: &mut Cpu, e: &mut EngineSim, cursor: &mut TableCursor, rpm: f64) {
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    run(cpu, e, cursor, 1.0);
    e.set_mode(EngineMode::Crank);
    e.ctl.rpm = rpm;
    for _ in 0..60 {
        run(cpu, e, cursor, 0.05);
        if e.mode() != EngineMode::Crank {
            break;
        }
    }
    assert_eq!(e.mode(), EngineMode::Run, "started by itself");
}

/// The spark word as stored (signed quarter-degrees).
fn word(cpu: &Cpu) -> i32 {
    cpu.bus.peek16(WORD) as i16 as i32
}

/// The clamp bounds, read from the ROM operands (profile-trace.md §1): min signed, max unsigned.
fn clamp_bounds(cpu: &Cpu) -> (i32, i32) {
    (cpu.bus.peek8(SPARK_MIN) as i8 as i32, cpu.bus.peek8(SPARK_MAX) as i32)
}

/// The word after the ROM's clamp (the min test first; above max, max).
fn clamped(cpu: &Cpu, w: i32) -> i32 {
    let (min, max) = clamp_bounds(cpu);
    if w < min { min } else if w > max { max } else { w }
}

/// The SAW ANTI sends for a (clamped) word: 1540 − 25.6 × word/4 µs.
fn saw_for(w: i32) -> f64 {
    1540.0 - 6.4 * w as f64
}

/// High times (µs) of the HSO 5 pulses that ended since edge `from` of its edge ring, and the
/// ring's total now.
fn hso8_pulses(cpu: &Cpu, from: u64) -> (Vec<f64>, u64) {
    let ring = &cpu.bus.periph.hso_edges[8];
    let held = ring.total().min(eec_emu::periph::HSO_EDGE_RING as u64);
    let first = ring.total() - held;
    assert!(from >= first, "HSO 8 edges overwritten: sample more often");
    let edges: Vec<_> = ring.iter().collect();
    let mut out = Vec::new();
    for i in (from - first) as usize..edges.len() {
        if !edges[i].high && i > 0 && edges[i - 1].high {
            out.push((edges[i].state - edges[i - 1].state) as f64 * 1e6 / DEFAULT_STATES_PER_SECOND as f64);
        }
    }
    (out, ring.total())
}

/// One P1 sample: the landed advance (measured on the crank at the spark's machine state), the
/// clamped word, and the EDIS's latest SAW high time.
#[derive(Debug, Clone, Copy)]
struct Sample {
    landed: f64,
    word: i32,
    clamped: i32,
    saw_us: f64,
}

/// Samples every 25 ms for `secs`, keeping those where the word has not moved for the last
/// 200 ms (a new word reaches the coils a few cylinder events later). Each kept sample has the
/// spark landing where the EDIS decided it (a timing light agrees with the module).
fn steady_samples(cpu: &mut Cpu, e: &mut EngineSim, cursor: &mut TableCursor, secs: f64) -> Vec<Sample> {
    let mut history = Vec::new();
    let mut out = Vec::new();
    for _ in 0..(secs / 0.025) as usize {
        run(cpu, e, cursor, 0.025);
        let st = e.ignition_status();
        assert!(st.synced && !st.los, "{st:?}");
        let w = word(cpu);
        history.push(w);
        let n = history.len();
        if n >= 9 && history[n - 9..].iter().all(|&x| x == w) {
            let landed = e.out.spark_landed.expect("a spark landed");
            let decided = st.fired_adv.expect("a firing");
            assert!((landed - decided).abs() < 0.01, "the spark landed at {landed}°, the EDIS decided {decided}°");
            out.push(Sample { landed, word: w, clamped: clamped(cpu, w), saw_us: st.saw_us.expect("a SAW read") });
        }
    }
    out
}

/// F1 on ANTI: the type byte 0xCF36 selects the ignition from 4 up (`edis_from = 4`,
/// GHAJ0-ANTI.md §1, FACT from the poke runs). 00-03 give the TFI branch: HSO 8 carries no SAW
/// (every high time is above the SAW ceiling of 1796 µs). 04, 05 and FF give EDIS-4, whose HSO 8
/// pulses are the SAW for the clamped word.
#[test]
fn anti_type_byte_selects_saw_from_four() {
    for byte in [0x00u8, 0x01, 0x02, 0x03, 0x04, 0x05, 0xFF] {
        let Some(mut cpu) = anti_with(&[(IGN_TYPE, byte)]) else { return };
        let mut e = engine();
        let mut cursor = TableCursor::default();
        // The dyno spins the engine straight to 2500 RPM, whatever fires.
        e.ctl.hold_rpm = true;
        e.set_temperature(85.0);
        e.ctl.rpm = 2500.0;
        e.set_mode(EngineMode::Run);
        run(&mut cpu, &mut e, &mut cursor, 4.0);
        let from = cpu.bus.periph.hso_edges[8].total();
        run(&mut cpu, &mut e, &mut cursor, 0.02);
        let (pulses, _) = hso8_pulses(&cpu, from);
        assert!(!pulses.is_empty(), "type {byte:02X}: HSO 8 pulses");
        let src = e.ignition_source();
        assert_eq!((src.selector, src.from_calibration), (Some(byte), true), "type {byte:02X}");
        if byte < 4 {
            assert_eq!(e.ignition.kind(), IgnitionKind::Tfi, "type {byte:02X}");
            assert!(pulses.iter().all(|&us| us > 1796.0), "type {byte:02X}: no SAW on HSO 8: {pulses:?}");
        } else {
            assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis4), "type {byte:02X}");
            let want = saw_for(clamped(&cpu, word(&cpu)));
            assert!(pulses.iter().all(|&us| (us - want).abs() <= 4.0), "type {byte:02X}: SAW {pulses:?} for {want} µs");
        }
        eprintln!("type {byte:02X}: {:?}, HSO 8 high {:.1} µs", e.ignition.kind(), pulses[0]);
    }
}

/// The module reads its RPM from 2 PIPs per revolution (PIPsC 4): Ra4/4 within 0.5 % of the
/// plant's RPM from 900 to 6000 RPM.
#[test]
fn anti_module_reads_two_pips_per_rev() {
    let Some(mut cpu) = anti_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 800.0);
    assert_eq!((e.cfg.geometry.cylinders(), e.cfg.geometry.pips_per_rev()), (4, 2.0));
    for rpm in [900.0, 1500.0, 2500.0, 4000.0, 6000.0] {
        e.ctl.rpm = rpm;
        run(&mut cpu, &mut e, &mut cursor, 3.0);
        let module = cpu.bus.peek16(RA4) as f64 / 4.0;
        eprintln!("{rpm} RPM: plant {:.1}, module {module}", e.state.rpm);
        assert!((module - e.state.rpm).abs() <= e.state.rpm * 0.005, "{rpm} RPM: the module reads {module}");
    }
}

/// While cranking (under speed, Rda.2) ANTI sends the fixed 10° SAW, 1284 µs (`ldw R50,0x504` at
/// 0x6683), on every PIP (FACT, GHAJ0-ANTI.md §3). The EDIS syncs on the cranking PIPs and leaves
/// LOS, and from then on the cranking firings land at 10° − 4/25.6°.
#[test]
fn anti_cranks_with_a_ten_degree_saw() {
    let Some(mut cpu) = anti_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    e.set_temperature(85.0);
    e.ctl.auto_start = false;
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.set_mode(EngineMode::Crank);
    let (pip_from, mut hso_at) = (cpu.bus.periph.hsi_edges[0].total(), cpu.bus.periph.hso_edges[8].total());
    let mut saws = Vec::new();
    let mut synced_landings = Vec::new();
    for _ in 0..600 {
        run(&mut cpu, &mut e, &mut cursor, 0.005);
        let (p, total) = hso8_pulses(&cpu, hso_at);
        saws.extend(p);
        hso_at = total;
        let st = e.ignition_status();
        if st.synced && !st.los {
            synced_landings.push(e.out.spark_landed.expect("a firing"));
        }
    }
    assert_eq!(e.mode(), EngineMode::Crank);
    assert!(e.state.rpm < 300.0, "cranking at {} RPM", e.state.rpm);
    assert_eq!(cpu.bus.peek8(RDA) & 0x84, 0x84, "Rda: cranking and under speed");
    let pips = (cpu.bus.periph.hsi_edges[0].total() - pip_from) / 2;
    eprintln!("{pips} PIPs, {} SAWs: {:?}", saws.len(), &saws[..saws.len().min(8)]);
    assert!(pips >= 15, "{pips} PIPs in 3 s (2 per revolution)");
    assert!(saws.len() as u64 + 1 >= pips && saws.len() as u64 <= pips + 1, "a SAW on every PIP: {} SAWs, {pips} PIPs", saws.len());
    assert!(saws.iter().all(|&us| (us - 1284.0).abs() <= 2.5), "{saws:?}");
    let st = e.ignition_status();
    assert!(st.synced && !st.los, "{st:?}");
    assert!(st.coil_fires.iter().sum::<u64>() > st.los_fires, "SAW-timed firings while cranking: {st:?}");
    assert!(!synced_landings.is_empty());
    let want = 10.0 - OFFSET;
    let worst = synced_landings.iter().map(|l| (l - want).abs()).fold(0.0, f64::max);
    assert!(worst <= 0.4, "cranking firings land at {want}°: worst off by {worst} ({:?})", &synced_landings[..4.min(synced_landings.len())]);
}

/// P1, fired = commanded: from 900 to 6000 RPM, closed and part throttle, on the dyno. Every
/// steady sample lands at clamp(word)/4 − 4/25.6° within 0.4°, and where neither the word clamp
/// nor the SAW-width clamp acts, the SAW is 1540 − 25.6 × word/4 within 4 µs.
#[test]
fn anti_fires_at_its_spark_word() {
    let Some(mut cpu) = anti_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 900.0);
    let (min, max) = clamp_bounds(&cpu);
    assert_eq!((min, max), (0, 220), "ANTI.bin's clamp bytes (profile-trace.md §1)");
    let mut saw_checked = 0;
    for (rpm, throttle) in [(900.0, 0.0), (900.0, 0.1), (1500.0, 0.0), (1500.0, 0.15), (2500.0, 0.0), (2500.0, 0.15), (4000.0, 0.0), (4000.0, 0.3), (6000.0, 0.0), (6000.0, 0.3)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        run(&mut cpu, &mut e, &mut cursor, 3.0);
        assert_eq!(cpu.bus.peek8(RDA) & 0x04, 0, "{rpm} RPM: under speed clear (the 1284 µs SAW is forced while it is set)");
        let samples = steady_samples(&mut cpu, &mut e, &mut cursor, 2.0);
        assert!(samples.len() >= 10, "{rpm} RPM, throttle {throttle}: the word never steady");
        let mut worst: f64 = 0.0;
        let mut worst_saw: f64 = 0.0;
        // The SAW-width floor is 260 µs in multi-spark mode (Re3.6), else 68 µs.
        let floor = if cpu.bus.peek8(0x002D) & 0x02 != 0 { 260.0 } else { 68.0 };
        for s in &samples {
            worst = worst.max((s.landed - (s.clamped as f64 / 4.0 - OFFSET)).abs());
            let want = saw_for(s.word);
            if s.word == s.clamped && want > floor && want < 1796.0 {
                worst_saw = worst_saw.max((s.saw_us - want).abs());
                saw_checked += 1;
            }
        }
        let last = samples.last().unwrap();
        eprintln!("{rpm} RPM, throttle {throttle}: word {} ({}°), landed {:.3}°, SAW {} µs; worst {worst:.3}° over {} samples, SAW within {worst_saw:.1} µs", last.word, last.word as f64 / 4.0, last.landed, last.saw_us, samples.len());
        assert!(worst <= 0.4, "{rpm} RPM, throttle {throttle}: landed {} for word {} (worst {worst})", last.landed, last.word);
        assert!(worst_saw <= 4.0, "{rpm} RPM, throttle {throttle}: SAW off 1540 − 25.6 × word/4 by {worst_saw} µs");
    }
    assert!(saw_checked > 100, "{saw_checked} SAW samples with both clamps idle");
}

