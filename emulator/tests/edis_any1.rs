//! ANY1 (58665f2f, the native EDIS-6 strategy) on its own engine profile: the E4 proof on the
//! dyno (build plan `docs/plans/evidence/edis-e4/build-plan.md` D2; research
//! `research/05-hardware-io/edis-native/ANY1.md` §1-§3, §8.7, §9.6, §11.4, §11.7).
//!
//! The oracle. ANY1 stores its spark word at 0x0258 (signed quarter-degrees) before a min/max
//! clamp (0x58B2-0x58C9; min the signed byte [0xCE98], max the unsigned byte [0xCE99], read from
//! the ROM here), and sends SAW = 1540 − 25.6 × clamp(word)/4 µs on HSO 5 (0x58DA-0x58E2, FACT).
//! The EDIS module decodes the SAW as 1536 − 25.6 × advance (FACT, P874). Both are facts, so the
//! advance the EDIS fires is clamp(word)/4 − 4/25.6° (0.156°); the tests remove that fixed offset.
//! The rest of the tolerance (0.4°) is the EDIS's 4 µs count (0.156°) and the 2.4 µs HSO tick.
//! The word itself is a sum of tables and adders, so it is not recomputed from one table (D2):
//! P1 checks fired = commanded; P2 checks that a change to the table moves the fired advance by
//! what the table's bilinear weights predict, at the lookup the module recorded.
//!
//! Every image is ANY1.bin from the library (`58665f2f/roms/`), edited before the machine is built
//! where a test changes a calibration byte. The engine plant is ANY1's own (`EngineSim::for_ledger`)
//! on its own engine, the 4.0 OHV; the dyno holds the RPM, so the proof does not depend on the
//! engine constants (only the test point's throttle does). Skips without the research tree.
mod common;

use eec_emu::cpu::{Cpu, Event};
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness::InputModel;
use eec_emu::ignition::{EdisVariant, IgnitionKind};
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use eec_emu::tables::{self, Hit, TableCursor};

/// ANY1's strategy key.
const ANY1: &str = "v3-58665f2f230dd1ef";
/// The ignition type byte (`scalar.ign_type`) and PIPs per cycle (`scalar.pipsc`).
const IGN_TYPE: u16 = 0xD712;
const PIPSC: u16 = 0xD71F;
/// The spark word, stored before the clamp (`ram.saftot`).
const WORD: u16 = 0x0258;
/// The clamp bounds (`scalar.spark_min`, signed, and `scalar.spark_max`, unsigned).
const SPARK_MIN: u16 = 0xCE98;
const SPARK_MAX: u16 = 0xCE99;
/// The load-management spark table at sea level, 8 × 10 signed bytes (`table.spark_lom_sea`).
const LOM_SEA: u16 = 0xD0EE;
/// The four part-throttle spark tables, read at one call site (ANY1.md §9.6).
const SPARK: [u16; 4] = [0xD09E, 0xD0EE, 0xD13E, 0xD18E];
/// RAM: Ra6 (RPM × 4), Load, Lugtmr, R24 (bit 0 WOT), the barometer factor, Re2 (bit 2 underspeed).
const RA6: u16 = 0x00A6;
const LOAD: u16 = 0x0344;
const LUGTMR: u16 = 0x0153;
const R24: u16 = 0x0024;
const BARO: u16 = 0x02FB;
const RE2: u16 = 0x00E2;
/// The Lugtmr limit (`scalar.lug_full`).
const LUG_FULL: u16 = 0xCE87;
/// The fixed offset of ANY1's SAW encoding against the EDIS decode, degrees.
const OFFSET: f64 = 4.0 / 25.6;

fn any1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger")
}

/// ANY1.bin from the library.
fn image() -> Option<Vec<u8>> {
    let l = any1();
    common::required(&common::member_path(&l.source, &l.reference_member().image))
}

/// ANY1.bin with `pokes` (address, byte) applied to the image before the machine is built (the
/// bus ignores the strategy's ROM writes; the image is edited, as `poke_cal` does).
fn any1_with(pokes: &[(u16, u8)]) -> Option<Cpu> {
    let mut rom = image()?;
    let start = 0x10000 - rom.len();
    let at = |addr: u16| addr as usize - start;
    assert_eq!((rom[at(IGN_TYPE)], rom[at(PIPSC)]), (4, 6), "stock ANY1: type byte 4, 6 PIPs per cycle");
    for &(a, v) in pokes {
        rom[at(a)] = v;
    }
    let cpu = machine_with_rom(&rom).unwrap();
    assert_eq!(cpu.bus.rom_start as usize, start, "the image maps up to 0xFFFF");
    Some(cpu)
}

/// ANY1's engine plant, from its ledger.
fn engine() -> EngineSim {
    EngineSim::for_ledger(any1()).expect("ANY1 declares engine")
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

/// The clamp bounds, read from the ROM operands (ANY1.md §11.4): min signed, max unsigned.
fn clamp_bounds(cpu: &Cpu) -> (i32, i32) {
    (cpu.bus.peek8(SPARK_MIN) as i8 as i32, cpu.bus.peek8(SPARK_MAX) as i32)
}

/// The word after the ROM's clamp (the min test first; above max, max).
fn clamped(cpu: &Cpu, w: i32) -> i32 {
    let (min, max) = clamp_bounds(cpu);
    if w < min { min } else if w > max { max } else { w }
}

/// The SAW ANY1 sends for a (clamped) word: 1540 − 25.6 × word/4 µs.
fn saw_for(w: i32) -> f64 {
    1540.0 - 6.4 * w as f64
}

/// High times (µs) of the HSO 5 pulses that ended since edge `from` of its edge ring, and the
/// ring's total now.
fn hso5_pulses(cpu: &Cpu, from: u64) -> (Vec<f64>, u64) {
    let ring = &cpu.bus.periph.hso_edges[5];
    let held = ring.total().min(eec_emu::periph::HSO_EDGE_RING as u64);
    let first = ring.total() - held;
    assert!(from >= first, "HSO 5 edges overwritten: sample more often");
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

/// F1 on ANY1: the type byte 0xD712 selects the ignition from 4 up (`edis_from = 4`, ANY1.md §1,
/// FACT from the poke runs). 00-03 give the TFI branch: HSO 5 carries no SAW (every high time is
/// above the SAW ceiling of 1796 µs: R1 measured 4001 µs for 00 and 2942 µs for 01-03 at
/// 2500 RPM). 04, 05 and FF give EDIS-6, whose HSO 5 pulses are the SAW for the clamped word.
#[test]
fn any1_type_byte_selects_saw_from_four() {
    for byte in [0x00u8, 0x01, 0x02, 0x03, 0x04, 0x05, 0xFF] {
        let Some(mut cpu) = any1_with(&[(IGN_TYPE, byte)]) else { return };
        let mut e = engine();
        let mut cursor = TableCursor::default();
        // The dyno spins the engine straight to 2500 RPM, whatever fires.
        e.ctl.hold_rpm = true;
        e.set_temperature(85.0);
        e.ctl.rpm = 2500.0;
        e.set_mode(EngineMode::Run);
        run(&mut cpu, &mut e, &mut cursor, 4.0);
        let from = cpu.bus.periph.hso_edges[5].total();
        run(&mut cpu, &mut e, &mut cursor, 0.02);
        let (pulses, _) = hso5_pulses(&cpu, from);
        assert!(!pulses.is_empty(), "type {byte:02X}: HSO 5 pulses");
        let src = e.ignition_source();
        assert_eq!((src.selector, src.from_calibration), (Some(byte), true), "type {byte:02X}");
        if byte < 4 {
            assert_eq!(e.ignition.kind(), IgnitionKind::Tfi, "type {byte:02X}");
            assert!(pulses.iter().all(|&us| us > 1796.0), "type {byte:02X}: no SAW on HSO 5: {pulses:?}");
        } else {
            assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6), "type {byte:02X}");
            let want = saw_for(clamped(&cpu, word(&cpu)));
            assert!(pulses.iter().all(|&us| (us - want).abs() <= 4.0), "type {byte:02X}: SAW {pulses:?} for {want} µs");
        }
        eprintln!("type {byte:02X}: {:?}, HSO 5 high {:.1} µs", e.ignition.kind(), pulses[0]);
    }
}

/// The module reads its RPM from 3 PIPs per revolution (PIPsC 6): Ra6/4 within 0.5 % of the
/// plant's RPM from 800 to 4500 RPM.
#[test]
fn any1_module_reads_three_pips_per_rev() {
    let Some(mut cpu) = any1_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 800.0);
    assert_eq!((e.cfg.geometry.cylinders(), e.cfg.geometry.pips_per_rev()), (6, 3.0));
    for rpm in [800.0, 1500.0, 2500.0, 3450.0, 4500.0] {
        e.ctl.rpm = rpm;
        run(&mut cpu, &mut e, &mut cursor, 3.0);
        let module = cpu.bus.peek16(RA6) as f64 / 4.0;
        eprintln!("{rpm} RPM: plant {:.1}, module {module}", e.state.rpm);
        assert!((module - e.state.rpm).abs() <= e.state.rpm * 0.005, "{rpm} RPM: the module reads {module}");
    }
}

/// While cranking (200 RPM, under speed) ANY1 sends the fixed 10° SAW, 1284 µs, on every PIP
/// (FACT, ANY1.md §3 and §8.7; A9L sends none). The EDIS syncs on the cranking PIPs and leaves
/// LOS, and from then on the cranking firings land at 10° − 4/25.6°.
#[test]
fn any1_cranks_with_a_ten_degree_saw() {
    let Some(mut cpu) = any1_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    e.set_temperature(85.0);
    e.ctl.auto_start = false;
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.set_mode(EngineMode::Crank);
    let (pip_from, mut hso_at) = (cpu.bus.periph.hsi_edges[0].total(), cpu.bus.periph.hso_edges[5].total());
    let mut saws = Vec::new();
    let mut synced_landings = Vec::new();
    for _ in 0..600 {
        run(&mut cpu, &mut e, &mut cursor, 0.005);
        let (p, total) = hso5_pulses(&cpu, hso_at);
        saws.extend(p);
        hso_at = total;
        let st = e.ignition_status();
        if st.synced && !st.los {
            synced_landings.push(e.out.spark_landed.expect("a firing"));
        }
    }
    assert_eq!(e.mode(), EngineMode::Crank);
    assert!(e.state.rpm < 300.0, "cranking at {} RPM", e.state.rpm);
    assert_eq!(cpu.bus.peek8(RE2) & 0x84, 0x84, "Re2: cranking and under speed");
    let pips = (cpu.bus.periph.hsi_edges[0].total() - pip_from) / 2;
    eprintln!("{pips} PIPs, {} SAWs: {:?}", saws.len(), &saws[..saws.len().min(8)]);
    assert!(pips >= 20, "{pips} PIPs in 3 s");
    assert!(saws.len() as u64 + 1 >= pips && saws.len() as u64 <= pips + 1, "a SAW on every PIP: {} SAWs, {pips} PIPs", saws.len());
    // The first SAW of a crank can be cut short, by the module itself: until the handler of the
    // first PIP's second edge sets R2d.4 (0x54BD, its only site), every background pass loads
    // "SAW low, now" on HSO 5 (0x6D7F-0x6D9C, through the loader 0x4824), about every 8.2 ms,
    // and one landing inside the 1284 µs SAW ends it early. The SAW's own width is 535 ticks on
    // every SAW (the limit at 0x5951 does not act), so no start value sets it; where the first
    // PIP falls against the background pass does, and a crank from rest on the starter puts
    // it at 0.3619 s (a pass at 0.3631 s: 472 ticks, 1132.8 µs; at a fixed 200 RPM, 0.3508 s,
    // the pass missed it). About one start in six (ANY1-cold-start-plant.md section 3).
    assert!(saws[0] > 0.0 && saws[0] <= 1284.0 + 2.5, "the first SAW, at most the commanded width: {saws:?}");
    assert!(saws[1..].iter().all(|&us| (us - 1284.0).abs() <= 2.5), "{saws:?}");
    let st = e.ignition_status();
    assert!(st.synced && !st.los, "{st:?}");
    assert!(st.coil_fires.iter().sum::<u64>() > st.los_fires, "SAW-timed firings while cranking: {st:?}");
    assert!(!synced_landings.is_empty());
    let want = 10.0 - OFFSET;
    let worst = synced_landings.iter().map(|l| (l - want).abs()).fold(0.0, f64::max);
    assert!(worst <= 0.4, "cranking firings land at {want}°: worst off by {worst} ({:?})", &synced_landings[..4.min(synced_landings.len())]);
}

/// P1, fired = commanded: from 800 to 4500 RPM, closed and part throttle, on the dyno. Every
/// steady sample lands at clamp(word)/4 − 4/25.6° within 0.4°, and where neither the word clamp
/// nor the SAW-width clamp acts, the SAW is 1540 − 25.6 × word/4 within 4 µs.
#[test]
fn any1_fires_at_its_spark_word() {
    let Some(mut cpu) = any1_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 800.0);
    let (min, max) = clamp_bounds(&cpu);
    assert_eq!((min, max), (0, 200), "ANY1.bin's clamp bytes (ANY1.md §11.4)");
    let mut saw_checked = 0;
    for (rpm, throttle) in [(800.0, 0.0), (800.0, 0.1), (1500.0, 0.0), (1500.0, 0.15), (2500.0, 0.0), (2500.0, 0.15), (3450.0, 0.0), (3450.0, 0.3), (4500.0, 0.0), (4500.0, 0.5)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        run(&mut cpu, &mut e, &mut cursor, 3.0);
        assert_eq!(cpu.bus.peek8(RE2) & 0x04, 0, "{rpm} RPM: under speed clear (the 1284 µs SAW is forced while it is set)");
        let samples = steady_samples(&mut cpu, &mut e, &mut cursor, 2.0);
        assert!(samples.len() >= 10, "{rpm} RPM, throttle {throttle}: the word never steady");
        let mut worst: f64 = 0.0;
        let mut worst_saw: f64 = 0.0;
        // The SAW-width floor is 260 µs in multi-spark mode (Re3.6), else 68 µs.
        let floor = if cpu.bus.peek8(0x00E3) & 0x40 != 0 { 260.0 } else { 68.0 };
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

/// The spark test point of ANY1.md §11.7 (runs `spark_ref_lookups`, `spark_poke_D0EE_cell`) on
/// the dyno: 2500 RPM, hot, the plant's temperatures held (no warm-up, so the airflow and the
/// Load stay put), throttle 0.1233 (0.222 before N1's physical intake). On ANY1's plant with its own engine's constants (the 4.0 l
/// OHV, EDIS E4 S9; 0.163 on the stand-in 4.94 l before it) that throttle gives the run's Load
/// exactly, 8835 (0.2696), so the module reads 0xD0EE at the run's row 2.1953 (2 + 50/256); the
/// column is the run's 5.0898 or one step of Ra6 above it.
struct Point {
    word: i32,
    landed: f64,
    hit: Hit,
    ra6: u16,
    load: u16,
}

/// Runs `cpu` to the spark test point and samples it.
fn test_point(mut cpu: Cpu) -> Point {
    let mut e = engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    e.ctl.warmup_rate = 0.0;
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 2500.0);
    // Named (N1, na-breathing.md): 0.1233 of the 57 mm throttle of the engine file's intake gives
    // the run's Load 8835; it was 0.222 through the legacy divider's throttle. The dyno operator
    // sets the load, the test point is the module's.
    e.ctl.throttle = 0.1233;
    run(&mut cpu, &mut e, &mut cursor, 8.0);
    // The blend weight is 1 and the part-throttle tables are in use (D2): Lugtmr at its limit
    // [0xCE87] = 1, R24.0 (WOT) clear, the barometer factor [0x02FB] 1 (128).
    let b = &cpu.bus;
    assert_eq!((b.peek8(LUGTMR), b.peek8(LUG_FULL)), (1, 1), "Lugtmr = [0xCE87] = 1");
    assert_eq!(b.peek8(R24) & 1, 0, "R24.0 (WOT) clear");
    assert_eq!(b.peek8(BARO), 128, "[0x02FB]");
    let samples = steady_samples(&mut cpu, &mut e, &mut cursor, 1.0);
    let s = *samples.last().expect("the word steady at the test point");
    let hit = cursor.get(LOM_SEA).expect("0xD0EE looked up");
    let b = &cpu.bus;
    Point { word: s.word, landed: s.landed, hit, ra6: b.peek16(RA6), load: b.peek16(LOAD) }
}

/// P2a and P2b: ANY1's fired advance follows its own spark table. The ROM is edited before the
/// build, and the change in the word, and in where the spark lands, is what the table predicts
/// at the lookup the module recorded:
/// - P2a: +4 counts on all 80 cells of 0xD0EE. Bilinear interpolation shifts by exactly 4 counts
///   wherever it is read, the cell is doubled and × [0x02FB]/128, so Δword = 8 (FACT, run
///   `spark_poke_D0EE`: 138 → 146).
/// - P2b: +8 counts on the cell with the largest bilinear weight w at the recorded (row, col);
///   prediction Δword = 16 · w · [0x02FB]/128 ± 2 for the ROM's integer steps: the interpolated
///   cell is a whole count before it is doubled into the word, so its rounding shows twice. At
///   this point that is 0xD107 (row 2, column 5), w = 0.542 at the run's row 2.402 and column 5.094
///   (8.67); +10 measured (2026-11-30; w 0.563, 9.01 and +10 at row 2.379 on 2026-11-29; w 0.7324
///   and +12 at the old row 2.195, before the manifold air was swept out by the flow).
///
/// In both, the base and edited runs read 0xD0EE at the same (row, col) within 1/256, and the
/// landed advance moves by Δword/4 within 0.4°.
#[test]
fn any1_fired_advance_follows_its_own_spark_table() {
    let Some(cpu) = any1_with(&[]) else { return };
    let rom = image().unwrap();
    let start = 0x10000 - rom.len();
    let cell = |a: u16| rom[a as usize - start];
    let base = test_point(cpu);
    eprintln!("base: word {}, landed {:.3}°, Ra6 {}, Load {}, 0xD0EE at row {} col {}", base.word, base.landed, base.ra6, base.load, base.hit.row, base.hit.col);
    // Named (cold-start plant, the film held in engine cycles): Ra6 reads 9984 at the sample (one
    // 16-count step under 10000 on the 2500 rpm dyno); the start before the dyno holds is free,
    // so the sample falls at another point of the module's PIP-period reading. Load is unchanged.
    // Named (2026-11-29, the manifold air swept out by the flow): at this dyno point the cylinders
    // now breathe the manifold's 27 degC air, not the heat-soaked intake state, so Load reads 9434
    // (was 8835) and the lookup sits at row 2 + 97/256 (was 2 + 50/256); the column is unchanged.
    // Named (2026-11-30, the sourced starter line and Burrows' start ratio: the free start before
    // the dyno hold cranks and catches differently, so the manifold and its air stand at another
    // state at the sample): Load 9519 (was 9434), row 2 + 103/256 (was 2 + 97/256).
    assert!(matches!(base.ra6, 9984 | 10000) && base.load == 9519, "the test point of ANY1.md §11.7: {} {}", base.ra6, base.load);
    assert_eq!(base.hit.row, 2.0 + 103.0 / 256.0, "the run's row");
    assert!((base.hit.col - (5.0 + 23.0 / 256.0)).abs() <= 1.0 / 256.0, "the run's column: {}", base.hit.col);
    // P2a: every cell + 4.
    let all: Vec<(u16, u8)> = (0..80u16)
        .map(|i| {
            let c = cell(LOM_SEA + i) as i8;
            (LOM_SEA + i, c.checked_add(4).expect("no cell overflows") as u8)
        })
        .collect();
    // P2b: the heaviest cell at the base lookup.
    let (r, c) = (base.hit.row.floor(), base.hit.col.floor());
    let (fr, fc) = (base.hit.row - r, base.hit.col - c);
    let weights = [((0, 0), (1.0 - fr) * (1.0 - fc)), ((1, 0), fr * (1.0 - fc)), ((0, 1), (1.0 - fr) * fc), ((1, 1), fr * fc)];
    let ((dr, dc), w) = weights.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let heaviest = LOM_SEA + (r as u16 + dr) * 10 + c as u16 + dc;
    assert_eq!(heaviest, 0xD107, "row {r} col {c} (ANY1.md §11.7)");
    assert_eq!(cell(heaviest), 70);
    let one = [(heaviest, cell(heaviest) + 8)];
    let baro = 128.0;
    for (name, pokes, predicted, tolerance, fact) in [("P2a", all.as_slice(), 8.0, 0.0, 8), ("P2b", one.as_slice(), 16.0 * w * baro / 128.0, 2.0, 10)] {
        let poked = test_point(any1_with(pokes).unwrap());
        let dword = poked.word - base.word;
        let dlanded = poked.landed - base.landed;
        eprintln!("{name}: word {} → {} (Δ {dword}, predicted {predicted:.2}), landed Δ {dlanded:.3}°, row {} col {}", base.word, poked.word, poked.hit.row, poked.hit.col);
        assert!((poked.hit.row - base.hit.row).abs() <= 1.0 / 256.0 && (poked.hit.col - base.hit.col).abs() <= 1.0 / 256.0, "{name}: the same lookup position");
        assert!((dword as f64 - predicted).abs() <= tolerance, "{name}: Δword {dword}, predicted {predicted}");
        assert_eq!(dword, fact, "{name}: the run's Δword");
        assert!((dlanded - dword as f64 / 4.0).abs() <= 0.4, "{name}: landed moved {dlanded}° for Δword {dword}");
    }
}

/// P2c: the module's 0xD0EE lookups (10 columns, a rising count) sit where the ledger's axes put
/// the module's own RPM (Ra6/4, on `axis.rpm`) and Load (0x0344 / 32768, on `axis.load`), within
/// 0.02 of a row or column, at several speeds and loads.
#[test]
fn any1_lookup_positions_match_the_ledger_axes() {
    let Some(mut cpu) = any1_with(&[]) else { return };
    let def = any1().definition.as_ref().expect("ANY1's definition");
    let t = def.table_at(LOM_SEA).expect("table.spark_lom_sea");
    let mut e = engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 2500.0);
    let mut count = 0;
    for (rpm, throttle) in [(2500.0, 0.05), (2500.0, 0.15), (2500.0, 0.3), (1500.0, 0.1), (3450.0, 0.2)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        run(&mut cpu, &mut e, &mut cursor, 4.0);
        let hit = cursor.get(LOM_SEA).expect("0xD0EE looked up");
        let b = &cpu.bus;
        let (module_rpm, load) = (b.peek16(RA6) as f64 / 4.0, b.peek16(LOAD) as f64 / 32768.0);
        let (col, row) = (t.cols.position(module_rpm), t.rows.position(load));
        eprintln!("{rpm} RPM, throttle {throttle}: RPM {module_rpm} → col {col:.4} (hit {:.4}), Load {load:.4} → row {row:.4} (hit {:.4})", hit.col, hit.row);
        assert_eq!(hit.ncols, 10);
        assert!(hit.count > count, "the lookups keep coming: {} after {count}", hit.count);
        count = hit.count;
        assert!((hit.col - col).abs() <= 0.02, "{rpm} RPM: column {} against axis.rpm's {col}", hit.col);
        assert!((hit.row - row).abs() <= 0.02, "{rpm} RPM: row {} against axis.load's {row}", hit.row);
    }
}

/// A snapshot of ANY1 running on its engine runs on identically (determinism with the EDIS-6
/// plant, bank-fire fuel and ISC on HSO 8).
#[test]
fn an_any1_snapshot_runs_on_identically() {
    let Some(mut cpu) = any1_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::default();
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 2000.0);
    e.ctl.throttle = 0.1;
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    let (mut cpu2, mut e2, mut cursor2) = (cpu.clone(), e.clone(), cursor.clone());
    e.ctl.faults.spark_out_open = true;
    e2.ctl.faults.spark_out_open = true;
    run(&mut cpu, &mut e, &mut cursor, 1.5);
    run(&mut cpu2, &mut e2, &mut cursor2, 1.5);
    assert_eq!((cpu.pc, cpu.states, cpu.stats.instructions), (cpu2.pc, cpu2.states, cpu2.stats.instructions));
    assert_eq!(cpu.bus.periph.hso_log, cpu2.bus.periph.hso_log);
    assert_eq!(e.ignition_status(), e2.ignition_status());
    assert_eq!(e.state.torque_nm.to_bits(), e2.state.torque_nm.to_bits());
    assert_eq!(e.state.fuel_gps.to_bits(), e2.state.fuel_gps.to_bits());
    assert_eq!(e.out.isc_duty.to_bits(), e2.out.isc_duty.to_bits());
}

/// ANY1's part-throttle spark tables are looked up from one call site (0x8D4B-0x8D5A, ANY1.md
/// §9.6): every return address the cursor recorded for each comes back from a call in that range.
#[test]
fn any1_spark_lookups_come_from_one_call_site() {
    let Some(mut cpu) = any1_with(&[]) else { return };
    let mut e = engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    start_on_dyno(&mut cpu, &mut e, &mut cursor, 1500.0);
    for (rpm, throttle) in [(1500.0, 0.1), (2500.0, 0.15), (3450.0, 0.3)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        run(&mut cpu, &mut e, &mut cursor, 2.0);
    }
    let hook = cursor.hooks().table.expect("ANY1's table lookup routine").pc;
    for t in SPARK {
        let callers = cursor.callers(t);
        assert!(!callers.is_empty(), "{t:04X} looked up");
        for ret in callers {
            let (at, _) = tables::call_site(&cpu, ret, hook).unwrap_or_else(|| panic!("{t:04X}: no call returns to {ret:04X}"));
            assert!((0x8D4B..=0x8D5A).contains(&at), "{t:04X}: called from {at:04X}");
        }
    }
}

