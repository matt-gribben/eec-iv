//! The start phase on ANY1 (58665f2f, the native EDIS-6 strategy), read from its own RAM through
//! its ledger's `[phase]` profile (EDIS E4 S10; build plan `docs/plans/evidence/edis-e4/
//! build-plan.md`, research `research/05-hardware-io/edis-native/ANY1.md` §9.5, §11.5, §11.6 and
//! §11.12). ANY1 has no closed-loop flag (closed loop is its open-loop flag R98.2 clear) and no
//! EGO switch count, and its closed-loop chain has three load windows on one timer.
//!
//! Every image is ANY1.bin from the library (`58665f2f/roms/`); a session opens it by its real
//! path, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::phase::{OpenLoopReason, PhaseProfile, StartPhase, TempBand};
use eec_emu::power::{KeyPosition, Release};
use eec_emu::routine::{self, BenchHost, RoutineHost, RunStatus};
use eec_emu::session::{Command, PlantKind, RunLength, Session, Value};

/// ANY1's strategy key.
const ANY1: &str = "v3-58665f2f230dd1ef";

fn any1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger")
}

fn rel() -> String {
    let l = any1();
    common::member_path(&l.source, &l.reference_member().image)
}

/// ANY1.bin from the library.
fn image() -> Option<Vec<u8>> {
    common::required(&rel())
}

/// `want` appears in `got` in order (other entries may come between).
fn in_order(got: &[StartPhase], want: &[StartPhase]) -> bool {
    let mut it = got.iter();
    want.iter().all(|w| it.any(|g| g == w))
}

/// ANY1 on its own engine (the 4.0 OHV), hot (186 °F, 85.6 °C, the start temperature of run
/// `closed_loop`), from the key Off: On for 2 s (the prime), then Start until it runs. The phase is
/// sampled every 1 ms by the host. From the Start edge the test reads the module every 1 ms until
/// the phase is past Underspeed, then runs on to 30 s after the crank, sampling the reading every
/// 0.25 s. Returns the phase history from the on edge (seconds from it, phase), the crank's end
/// (seconds from the on edge), the module at each 1 ms change of phase, the §11.5 limits, and
/// every 0.25 s reading's (seconds, phase, Wrmego, Atmr1, warm-up band).
struct HotStart {
    phases: Vec<(f64, StartPhase)>,
    crank_end: f64,
    changes: Vec<Change>,
    limits: Limits,
    samples: Vec<(f64, StartPhase, bool, f64, Option<TempBand>)>,
    /// The first 1 ms read (seconds from the on edge) where Cranking is set and every crank-exit
    /// test is met.
    exit_met: Option<f64>,
}

/// The §11.5 limits, raw, read from the image in the module's memory at the addresses of the
/// ledger's scalars.
#[derive(Clone, Copy, Debug)]
struct Limits {
    crank_enter: i64,
    crank_exit: i64,
    crank_pips: u8,
    undsp_on: i64,
    undsp_hyst: i64,
}

fn limits(cpu: &eec_emu::Cpu) -> Limits {
    let addr = |id: &str| any1().scalar(id).unwrap_or_else(|| panic!("scalar.{id}")).addr.expect("an address");
    let word = |id: &str| cpu.bus.peek16(addr(id)) as i64;
    Limits { crank_enter: word("crank_enter"), crank_exit: word("crank_exit"), crank_pips: cpu.bus.peek8(addr("crank_pips")), undsp_on: word("undsp_on"), undsp_hyst: word("undsp_hyst") }
}

/// The module's own values at a reading: Ra6 (Rpmx4, raw), Pipcnt Raf, Ectcnt, Cranking Re2.7
/// and Underspeed Re2.2, through the ledger's `[phase]` profile (Pipcnt has no ledger entry: Raf,
/// read by `cmpb Raf,[Rfa + 0x18]` at 0x63AE, ANY1.md §11.5).
#[derive(Clone, Copy, Debug)]
struct Module {
    rpmx4: i64,
    pipcnt: u8,
    ectcnt: i64,
    cranking: bool,
    underspeed: bool,
}

/// Pipcnt, the PIPs since the crank began (ANY1.md §11.5).
const PIPCNT: u16 = 0x00AF;

fn module(p: &PhaseProfile, cpu: &eec_emu::Cpu) -> Module {
    Module { rpmx4: p.rpmx4.raw(cpu), pipcnt: cpu.bus.peek8(PIPCNT), ectcnt: p.ectcnt.as_ref().expect("ANY1 maps ectcnt").raw(cpu), cranking: p.cranking.read(cpu), underspeed: p.underspeed.read(cpu) }
}

/// One change of phase seen by the 1 ms reads: the module at the last reading of the old phase
/// and at the first reading of the new one.
#[derive(Clone, Copy, Debug)]
struct Change {
    t: f64,
    from: StartPhase,
    to: StartPhase,
    before: Module,
    after: Module,
}

fn hot_start(rom: &[u8]) -> HotStart {
    use StartPhase::*;
    let engine = EngineSim::for_ledger(any1()).expect("ANY1 declares engine");
    let mut host = BenchHost::new(machine_with_rom(rom).unwrap(), engine);
    let text = "ambient 20\nwarmup 1\nengine-temp 85.6\nkey off\nwait 2\nkey on\nwait 2\n";
    let run = host.run(routine::parse(text).unwrap(), 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0), "{:?}", run.log);
    let profile = PhaseProfile::from_ledger(any1()).unwrap();
    let wrmego = profile.wrmego;
    let on = host.phase_history().iter().rev().find(|(_, p)| *p == PowerUp).expect("a power-up").0;
    // Start, released when the plant runs, as the routine's `key start` does.
    host.set_key(KeyPosition::Start, Release::Running { max_s: 10.0 }).unwrap();
    let mut changes = Vec::new();
    let mut last = (host.phase().expect("a reading").phase, module(&profile, &host.cpu));
    let lim = limits(&host.cpu);
    let mut exit_met = None;
    while [KeyOn, Prime, Crank, Underspeed].contains(&last.0) {
        let s = host.run_seconds(0.001);
        assert_eq!(s.watchdog_resets + s.illegal, 0);
        assert!(host.now_s() - on < 20.0, "the crank and underspeed end: {changes:?}");
        let now = (host.phase().expect("a reading").phase, module(&profile, &host.cpu));
        if now.0 != last.0 {
            changes.push(Change { t: host.now_s() - on, from: last.0, to: now.0, before: last.1, after: now.1 });
        }
        let m = &now.1;
        if exit_met.is_none() && m.cranking && m.rpmx4 > lim.crank_exit && m.ectcnt >= 8 && m.pipcnt >= lim.crank_pips {
            exit_met = Some(host.now_s() - on);
        }
        last = now;
    }
    assert_eq!(host.engine.mode(), EngineMode::Run, "started");
    let h = host.phase_history();
    let i = h.iter().position(|(t, p)| *t >= on && *p == Crank).expect("a crank");
    let crank_end = h.get(i + 1).expect("the crank ends").0 - on;
    let mut samples = Vec::new();
    while host.now_s() - on < crank_end + 30.0 {
        let s = host.run_seconds(0.25);
        assert_eq!(s.watchdog_resets + s.illegal, 0);
        let r = host.phase().expect("a reading");
        samples.push((host.now_s() - on, r.phase, wrmego.read(&host.cpu), r.atmr1.unwrap_or(-1.0), r.closed_loop.as_ref().map(|g| g.band)));
        assert!(host.engine.mode() == EngineMode::Run && !host.engine.state.stalled, "running at {:.2} s", host.now_s() - on);
    }
    let phases = host.phase_history().into_iter().filter(|(t, _)| *t >= on).map(|(t, p)| (t - on, p)).collect();
    HotStart { phases, crank_end, changes, limits: limits(&host.cpu), samples, exit_met }
}

/// S10: a hot start with the key, on ANY1's own engine. The phases are the strategy's own, in
/// order: PowerUp, Prime, KeyOn, Crank, WarmUp, ClosedLoop. There is no AfterStart: the
/// whole-row rule finds no all-zero row in ANY1.bin's startup table 0xC908 (ANY1.md §11.6, FACT).
/// Crank and Underspeed follow the ROM's thresholds (ANY1.md §11.5, FACT; read from the image at
/// the ledger's scalars, 80, 300 and 650 rpm and 4 PIPs): Cranking Re2.7 is set before the module
/// has an RPM, with Ra6 below `scalar.crank_enter`, and Underspeed Re2.2 is set while cranking.
/// Crank ends on the 1 ms read where Cranking clears, with Ra6 above `scalar.crank_exit`, Ectcnt at
/// 8 and Pipcnt at `scalar.crank_pips` (before EEC-V V4c one of them failed on the read before;
/// with the EDIS recovery count 3 all are met a read earlier, and the flag clears on the
/// strategy's own check within one background pass). Underspeed ends where Re2.2 clears, with Ra6 above `scalar.undsp_on` plus
/// `scalar.undsp_hyst`. It is set in the pass that clears Cranking (0x6406) and cleared by any
/// later pass with Ra6 above that exit (0x63C0-0x63FF): nothing makes it begin below the exit, so a
/// start that has run past 650 rpm by the fourth counted PIP leaves Underspeed on the next pass
/// (ANY1-cold-start-plant.md section 2; which side of the exit a start falls on is a matter of one
/// PIP, so no RPM at the clear is pinned). Closed loop comes when
/// Atmr1, the seconds since the crank, reaches 20: the hot band of Check_Timers (FACT,
/// `scalar.cl_timers`; run `closed_loop`, timed from the run's start: R98.2 clear between 20 and
/// 22.5 s). Atmr1 counts whole seconds on the module's own one-second tick,
/// so that is 19-21 s after the crank ends. No reading is Closed loop before Wrmego is set, though
/// R98.2 is cleared at 0x7323 and set again at 0x7386 on every pass while a test fails.
#[test]
fn phase_follows_any1_through_a_hot_start() {
    let Some(rom) = image() else { return };
    let s = hot_start(&rom);
    eprintln!("phases {:?}; crank ended at {:.3} s", s.phases, s.crank_end);
    for c in &s.changes {
        eprintln!("{c:?}");
    }
    let l = s.limits;
    eprintln!("{l:?}");
    assert_eq!((l.crank_enter, l.crank_exit, l.crank_pips, l.undsp_on + l.undsp_hyst), (320, 1200, 4, 2600), "80, 300 and 650 rpm, 4 PIPs (§11.5)");
    let change = |from: StartPhase, to: StartPhase| *s.changes.iter().find(|c| (c.from, c.to) == (from, to)).unwrap_or_else(|| panic!("{from:?} to {to:?}: {:?}", s.changes));
    // Into Crank: Cranking and Underspeed already set, with Ra6 below the entry RPM.
    let c = change(KeyOn, Crank);
    assert!(c.before.cranking && c.before.underspeed && c.before.rpmx4 < l.crank_enter, "{c:?}");
    // Crank to Underspeed: Cranking clears with every exit test met. (Before EEC-V V4c one of them
    // was still unmet on the read before; with the EDIS recovery count 3 the start runs two events
    // longer on LOS and the tests are all met a read before the strategy's own check clears the
    // flag, so that read no longer tells the tests apart.)
    let c = change(Crank, Underspeed);
    let entry = c;
    assert!((c.t - s.crank_end).abs() < 0.002, "{c:?} against the history's {:.3} s", s.crank_end);
    let met = |m: &Module| m.rpmx4 > l.crank_exit && m.ectcnt >= 8 && m.pipcnt >= l.crank_pips;
    assert!(c.before.cranking && c.before.underspeed, "{c:?}");
    // The flag follows its tests: it clears within 50 ms (a few background passes) of the first
    // read with every exit test met, and not before it.
    let first = s.exit_met.expect("the exit tests are met while cranking");
    assert!(first <= c.t && c.t - first <= 0.05, "tests met at {first:.3} s, Cranking clear at {:.3} s", c.t);
    assert!(!c.after.cranking && c.after.underspeed && met(&c.after), "{c:?}");
    // Underspeed to WarmUp: Underspeed clears above its exit RPM; begun above it, on the next
    // pass (two passes allowed).
    let c = change(Underspeed, WarmUp);
    assert!(c.before.underspeed && !c.after.underspeed && !c.after.cranking && c.after.rpmx4 > l.undsp_on + l.undsp_hyst, "{c:?}");
    if entry.after.rpmx4 > l.undsp_on + l.undsp_hyst {
        assert!(c.t - entry.t <= 0.03, "Underspeed begun above its exit at {:.3} s lasts to {:.3} s", entry.t, c.t);
    }
    use StartPhase::*;
    let phases: Vec<StartPhase> = s.phases.iter().map(|c| c.1).collect();
    assert!(in_order(&phases, &[PowerUp, Prime, KeyOn, Crank, WarmUp, ClosedLoop]), "{:?}", s.phases);
    assert!(!phases.contains(&AfterStart), "no after-start on ANY1: {:?}", s.phases);
    assert!(phases.iter().all(|p| [PowerUp, Prime, KeyOn, Crank, Underspeed, WarmUp, ClosedLoop].contains(p)), "{:?}", s.phases);
    let at = |p: StartPhase| s.phases.iter().find(|c| c.1 == p).unwrap().0;
    let closed = at(ClosedLoop) - s.crank_end;
    assert!((19.0..=21.0).contains(&closed), "closed loop {closed:.2} s after the crank");
    let first = s.samples.iter().find(|c| c.1 == ClosedLoop).unwrap();
    let last_warm = s.samples.iter().rfind(|c| c.1 == WarmUp).unwrap();
    eprintln!("last warm-up reading {last_warm:?}, first closed-loop reading {first:?}");
    assert_eq!(first.4, Some(TempBand::Hot));
    assert!((20.0..=21.0).contains(&first.3) && last_warm.3 <= 20.0, "Atmr1 {} at closed loop, {} before", first.3, last_warm.3);
    assert_eq!(s.phases.iter().filter(|c| c.1 == ClosedLoop).count(), 1, "closed loop once, and it stays: {:?}", s.phases);
    assert!(at(WarmUp) < at(ClosedLoop));
    for (t, p, wrmego, ..) in &s.samples {
        assert!(*p != ClosedLoop || *wrmego, "closed loop at {t:.2} s before Wrmego");
        assert!(*p != WarmUp || !*wrmego, "warm-up at {t:.2} s with Wrmego set");
    }
}

/// S10: run `hltmr_step` in a session with no plant (ANY1.md §9.5: the A/D of run `closed_loop`,
/// HSI 0xEF, IDM at 300 Hz, the PIP at 200 rpm from 0.3 s and 2500 rpm from 1.5 s, then at 30 s
/// MAF 0x300 and TP 0x280). The loop closes at about 22 s. After the step the RPM window Re5.6 is
/// set from about 38 s (its warm flag R26.2 waits for 0x015E to pass [0xC4F3] = 35) and the
/// load-window timer 0x015C counts 8 a second, so the loop opens 11 s later, when 0x015C reaches
/// [0xC4FD] = 88 (`jc` at 0x7352; FACT, run `hltmr_step`: Re5 0x40 at 38 s, R98 0x05 at 48 s with
/// 0x015C at 88). The phase is then OpenLoop with the reason HighLoad, 11 s against 11 s.
#[test]
fn any1_high_load_window_opens_the_loop() {
    let Some(rom) = image() else { return };
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: common::corpus().join(rel()).to_string_lossy().into_owned(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::None)).unwrap();
    for (ch, v) in [(1, 0x200), (2, 0x200), (3, 0x100), (4, 0x20), (6, 0xA0), (7, 0xC0), (8, 0x8C), (9, 0x268), (10, 0x100), (11, 0x20), (12, 0x60)] {
        s.execute(Command::SetAd { channel: ch, counts: v }).unwrap();
    }
    s.execute(Command::SetHsi { pins: 0xEF }).unwrap();
    s.execute(Command::SetHsiWave { pin: 7, hz: 300.0 }).unwrap();
    let run = |s: &mut Session, secs: f64| {
        s.execute(Command::Run(RunLength::Seconds(secs))).unwrap();
    };
    run(&mut s, 0.3);
    s.execute(Command::SetPipRpm { rpm: 200.0, pips_per_rev: Some(3) }).unwrap();
    run(&mut s, 1.2);
    s.execute(Command::SetPipRpm { rpm: 2500.0, pips_per_rev: Some(3) }).unwrap();
    let phase = |s: &mut Session| s.execute(Command::Phase { history: true }).unwrap();
    let name = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let num = |v: Option<&Value>| match v {
        Some(Value::Num(x)) => *x,
        Some(Value::Int(x)) => *x as f64,
        o => panic!("{o:?}"),
    };
    // Re5, the high byte of the word at 0x00E4.
    let re5 = |s: &mut Session| num(s.execute(Command::ReadWord { addr: 0x00E4 }).unwrap().get("value")) as i64 >> 8;
    run(&mut s, 28.5);
    let before = phase(&mut s);
    assert_eq!(name(&before, "phase").as_deref(), Some("closed-loop"), "{before:?}");
    for (ch, v) in [(6, 0x300), (7, 0x280)] {
        s.execute(Command::SetAd { channel: ch, counts: v }).unwrap();
    }
    // 10 ms steps from 30 s: when Re5.6 sets, and the first open-loop reading.
    let (mut window, mut open) = (None, None);
    let mut t: f64 = 30.0;
    while t < 50.0 && open.is_none() {
        run(&mut s, 0.01);
        t += 0.01;
        if window.is_none() && re5(&mut s) & 0x40 != 0 {
            window = Some(t);
        }
        let r = phase(&mut s);
        if name(&r, "phase").as_deref() == Some("open-loop") {
            open = Some((t, r));
        }
    }
    let window = window.expect("Re5.6 set");
    let (opened, r) = open.expect("open loop");
    eprintln!("Re5.6 at {window:.2} s, open loop at {opened:.2} s: {:?} {:?}", r.get("open_reason"), r.get("open_operands"));
    assert!((37.0..=38.5).contains(&window), "Re5.6 at {window:.2} s (run hltmr_step: set by 38 s)");
    assert!((opened - window - 11.0).abs() <= 0.25, "open loop {:.2} s after Re5.6: 88 counts at 8 a second", opened - window);
    assert!((47.0..=48.5).contains(&opened), "open loop at {opened:.2} s (run hltmr_step: by 48 s)");
    assert_eq!(name(&r, "open_reason").as_deref(), Some(OpenLoopReason::HighLoad.name()));
    let ops = r.get("open_operands").unwrap();
    assert_eq!((num(ops.get("a")), num(ops.get("b"))), (11.0, 11.0), "0x015C at 88 against [0xC4FD] = 88, in 1/8 s");
    let list = r.get("transitions").and_then(Value::as_list).unwrap();
    let phases: Vec<String> = list.iter().map(|e| e.get("phase").and_then(Value::as_str).unwrap().to_string()).collect();
    assert_eq!(phases.iter().filter(|p| *p == "closed-loop").count(), 1, "{phases:?}");
    assert_eq!(phases.last().map(String::as_str), Some("open-loop"), "{phases:?}");
}
