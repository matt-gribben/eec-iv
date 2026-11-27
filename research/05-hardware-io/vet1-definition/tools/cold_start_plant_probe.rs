//! VET1 on its own engine: the probes of ../cold-start-plant.md (the cold-start plant's three VET1
//! items). Not built from here: `tools/cold_start_plant.sh <emulator dir> <log prefix>` copies it
//! into emulator/tests/ as zz_vet1_cs.rs, runs it and removes it (logs: runs/csp_*.log).
//!
//! - `probe_closed_loop`: `vet1_starts_idles_and_closes_the_loop` with the chain's flags and the
//!   PC printed at every sample the dashboard reads open (VET1_FINE=n: n samples in each 0.1 s).
//! - `probe_cl_window`: the same 30 s instruction by instruction: how long each chain flag reads
//!   open between the module's own clear and set, what the chain reads at 0x898C, and how many of
//!   1000 sampling grids 0.1 ms apart would have read an open sample.
//! - `probe_rev`: `vet1_rev_limit_in_neutral` instruction by instruction: Re1 at the end of every
//!   PIP's decision (0x60CD), the time neither bit is set, the troughs and peaks of the speed, and
//!   (VET1_PIPS=seconds) one line a PIP. VET1_FILM_AT_LIMIT=off removes the film at the limit.
//! - `probe_cold`: a free key start at VET1_T degC (default -30). VET1_EVERY=ms a line,
//!   VET1_PULSES=1 every injector closing, VET1_HOLD=s the key held that long.
//!
//! Film switches (plants with a port film): VET1_FILM=off | sec (tau in seconds: no
//! `fuel_film_ref_rpm`) | range (probe_cold: tau in engine cycles only from 1000 to 3000 rpm),
//! VET1_V / VET1_TAU / VET1_U (a constant in place of the engine file's curve).
mod common;

use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, RoutineHost, RunStatus};

const VET1: &str = "v3-50a1cbf89b0f2180";
fn vet1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(VET1.parse().unwrap()).expect("the VET1 ledger")
}
fn image() -> Option<Vec<u8>> {
    let l = vet1();
    common::required(&common::member_path(&l.source, &l.reference_member().image))
}
fn host() -> Option<BenchHost> {
    let mut h = BenchHost::new(machine_with_rom(&image()?).unwrap(), EngineSim::for_ledger(vet1()).unwrap());
    film_mode(&mut h, "VET1_FILM");
    Some(h)
}
/// VET1_FILM = off | sec | (unset: as the engine file)
fn film_mode(h: &mut BenchHost, var: &str) {
    match std::env::var(var).ok().as_deref() {
        Some("off") => h.engine.cfg.fuel_film = None,
        Some("sec") => {
            if let Some(f) = h.engine.cfg.fuel_film.as_mut() {
                f.ref_rpm = None;
            }
        }
        _ => {}
    }
}
fn run_text(host: &mut BenchHost, text: &str, max_s: f64) {
    let run = host.run(routine::parse(text).unwrap(), max_s);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
}
fn flags(h: &BenchHost) -> String {
    let b = &h.cpu.bus;
    format!(
        "pc {:04X} R69 {:02X} R24 {:02X} Reb {:02X} R25 {:02X} R87 {:02X} Re1 {:02X} Re5 {:02X} Raf {:02X} Re8 {:02X} Re4 {:02X} hltmr {} Raa {} ctn {} ctc {}",
        h.cpu.pc,
        b.peek8(0x69),
        b.peek8(0x24),
        b.peek8(0xEB),
        b.peek8(0x25),
        b.peek8(0x87),
        b.peek8(0xE1),
        b.peek8(0xE5),
        b.peek8(0xAF),
        b.peek8(0xE8),
        b.peek8(0xE4),
        b.peek8(0x13C),
        b.peek8(0xAA),
        b.peek8(0x134),
        b.peek8(0x136)
    )
}

#[test]
fn probe_closed_loop() {
    let Some(mut host) = host() else { return };
    run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!(host.engine.mode(), EngineMode::Run);
    let mut waited = 0.0;
    while !host.readings().unwrap().closed_loop {
        host.run_seconds(0.25);
        waited += 0.25;
        assert!(waited <= 40.0);
    }
    eprintln!("closed loop {waited} s after the dyno let go");
    let fine: usize = std::env::var("VET1_FINE").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut open = 0;
    for i in 0..500 {
        for j in 0..fine {
            host.run_seconds(0.1 / fine as f64);
            let r = host.readings().unwrap();
            if !r.closed_loop {
                let e = &host.engine;
                eprintln!(
                    "OPEN i {i}.{j} t {:.4} rpm {:.1} (module {}) ect {:.1} lam {:.3} {:.3} {}",
                    waited + (i as f64 + (j + 1) as f64 / fine as f64) * 0.1,
                    e.state.rpm,
                    r.rpm,
                    e.state.ect_c,
                    e.state.lambda[0],
                    e.state.lambda[1],
                    flags(&host)
                );
                if j == fine - 1 && i >= 200 {
                    open += 1;
                }
            }
        }
        if i % 50 == 0 {
            let e = &host.engine;
            eprintln!("     i {i} rpm {:.1} ect {:.1} {}", e.state.rpm, e.state.ect_c, flags(&host));
        }
    }
    eprintln!("open loop in {open} of 300 (on the 0.1 s grid)");
}

use eec_emu::cpu::Cpu;
use eec_emu::power;

/// One instruction (one run slot), as `BenchHost::run_seconds` takes it; returns the states.
fn slot(h: &mut BenchHost) -> u64 {
    let was = h.cpu.states;
    power::slot(&mut h.cpu, &mut h.engine, &mut h.power, None, Cpu::step);
    h.cpu.states - was
}

/// Open intervals (a, b] in machine states: a grid point inside one reads the flag "open".
#[derive(Default)]
struct Open(Vec<(u64, u64)>);
impl Open {
    fn add(&mut self, a: u64, b: u64) {
        match self.0.last_mut() {
            Some(l) if l.1 == a => l.1 = b,
            _ => self.0.push((a, b)),
        }
    }
    /// For `shifts` grids of `n` points every `period` states from `t0`, each shifted by a further
    /// period / shifts: how many grids read 0, 1, 2, 3+ points open. Grid 0 is the test's own.
    fn grids(&self, t0: u64, period: u64, n: u64, shifts: u64) -> ([u64; 4], u64) {
        let mut hist = [0u64; 4];
        let mut own = 0;
        for k in 0..shifts {
            let off = t0 + k * period / shifts;
            let mut hits = 0u64;
            for &(a, b) in &self.0 {
                if a < off {
                    continue;
                }
                // the first grid point after a
                let i = (a + 1 - off).div_ceil(period);
                let g = off + i * period;
                if i >= 1 && i <= n && g <= b {
                    hits += 1;
                }
            }
            hist[hits.min(3) as usize] += 1;
            if k == 0 {
                own = hits;
            }
        }
        (hist, own)
    }
}

/// Item 1 at instruction level: 30 s of closed loop from 20 s after the loop closed. How long
/// each chain flag reads "open" between the module's own clear and set, and what the chain
/// itself reads at 0x898C.
#[test]
fn probe_cl_window() {
    let Some(mut host) = host() else { return };
    run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    while !host.readings().unwrap().closed_loop {
        host.run_seconds(0.25);
    }
    host.run_seconds(20.0);
    let sps = host.cpu.states_per_second() as f64;
    let end = host.cpu.states + (30.0 * sps) as u64;
    let start = host.cpu.states;
    // name, addr, mask, value that reads open
    let items: [(&str, u16, u8, u8); 9] = [
        ("R24.0 wot", 0x24, 1, 1),
        ("Reb.2 wrmego", 0xEB, 4, 0),
        ("R25.6 chkair", 0x25, 0x40, 0),
        ("R87.0", 0x87, 1, 1),
        ("Re1.1", 0xE1, 2, 2),
        ("Re5.1", 0xE5, 2, 2),
        ("Raf.5", 0xAF, 0x20, 0x20),
        ("Re8.5", 0xE8, 0x20, 0x20),
        ("R69.5 olflg", 0x69, 0x20, 0x20),
    ];
    let mut open_states = [0u64; 9];
    let mut windows = [0u64; 9];
    let mut longest = [0u64; 9];
    let mut run_len = [0u64; 9];
    let mut pcs: Vec<std::collections::BTreeSet<u16>> = vec![Default::default(); 9];
    let (mut passes, mut chain_saw_clear, mut any_open) = (0u64, 0u64, 0u64);
    let mut open = Open::default();
    while host.cpu.states < end {
        let pc = host.cpu.pc;
        if pc == 0x898C {
            passes += 1;
            chain_saw_clear += (host.cpu.bus.peek8(0x25) & 0x40 == 0) as u64;
        }
        let d = slot(&mut host);
        let mut any = false;
        for (k, &(_, a, m, open)) in items.iter().enumerate() {
            if host.cpu.bus.peek8(a) & m == open {
                any = true;
                open_states[k] += d;
                if run_len[k] == 0 {
                    windows[k] += 1;
                }
                run_len[k] += d;
                longest[k] = longest[k].max(run_len[k]);
                if pcs[k].len() < 12 {
                    pcs[k].insert(host.cpu.pc);
                }
            } else {
                run_len[k] = 0;
            }
        }
        any_open += if any { d } else { 0 };
        if any {
            open.add(host.cpu.states - d, host.cpu.states);
        }
    }
    let (hist, own) = open.grids(start, (0.1 * sps) as u64, 300, 1000);
    eprintln!("1000 grids of 300 samples 0.1 s apart, each 0.1 ms after the last: {} read 0 open, {} read 1, {} read 2, {} more; the test's own grid reads {own}", hist[0], hist[1], hist[2], hist[3]);
    let total = (host.cpu.states - start) as f64;
    eprintln!("{passes} passes of the chain in 30 s ({:.2} ms each); the chain at 0x898C read R25.6 clear {chain_saw_clear} times", 30000.0 / passes as f64);
    for (k, (name, ..)) in items.iter().enumerate() {
        eprintln!(
            "{name:14} open {:8} states = {:.5} % of the time, {} windows, longest {} states ({:.1} us), pcs {:04X?}",
            open_states[k],
            100.0 * open_states[k] as f64 / total,
            windows[k],
            longest[k],
            longest[k] as f64 / sps * 1e6,
            pcs[k]
        );
    }
    let p = any_open as f64 / total;
    eprintln!("any item open {:.5} % of the time: {:.2} expected in 300 samples; P(none in 300) = {:.3}", 100.0 * p, 300.0 * p, (1.0 - p).powi(300));
}

/// Item 3: the rev limit in neutral as the test runs it, then 8 s at instruction level.
#[test]
fn probe_rev() {
    let Some(mut host) = host() else { return };
    run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    host.run_seconds(25.0);
    host.engine.ctl.throttle = 1.0;
    host.run_seconds(2.0);
    film_mode(&mut host, "VET1_FILM_AT_LIMIT");
    let sps = host.cpu.states_per_second() as f64;
    let t0 = host.cpu.states;
    let verbose: f64 = std::env::var("VET1_PIPS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let (mut lo, mut hi, mut glo, mut ghi) = (f64::MAX, 0.0f64, f64::MAX, 0.0f64);
    let (mut cuts, mut half, mut neither) = (0, 0, 0);
    let (mut none_states, mut windows, mut longest, mut run_len) = (0u64, 0u64, 0u64, 0u64);
    let mut pcs = std::collections::BTreeSet::new();
    let (mut pips, mut pip_cut, mut pip_half, mut pip_none) = (0u64, 0u64, 0u64, 0u64);
    let mut was_cut = false;
    let (mut lows, mut highs): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let mut open = Open::default();
    let (mut cyc_lo, mut cyc_hi) = (f64::MAX, 0.0f64);
    for i in 0..80 {
        let end = t0 + ((i + 1) as f64 * 0.1 * sps) as u64;
        while host.cpu.states < end {
            let pc = host.cpu.pc;
            let d = slot(&mut host);
            let re1 = host.cpu.bus.peek8(0xE1);
            let rpm = host.engine.state.rpm;
            (lo, hi) = (lo.min(rpm), hi.max(rpm));
            (cyc_lo, cyc_hi) = (cyc_lo.min(rpm), cyc_hi.max(rpm));
            if re1 & 3 == 0 {
                none_states += d;
                open.add(host.cpu.states - d, host.cpu.states);
                if run_len == 0 {
                    windows += 1;
                }
                run_len += d;
                longest = longest.max(run_len);
                pcs.insert(host.cpu.pc);
            } else {
                run_len = 0;
            }
            // The decision is made: 0x60CD.
            if pc == 0x60CD {
                pips += 1;
                pip_cut += (re1 & 1) as u64;
                pip_half += (re1 >> 1 & 1) as u64;
                pip_none += (re1 & 3 == 0) as u64;
                let cut = re1 & 1 == 1;
                if cut && !was_cut {
                    lows.push(cyc_lo);
                    cyc_lo = f64::MAX;
                }
                if !cut && was_cut {
                    highs.push(cyc_hi);
                    cyc_hi = 0.0;
                }
                was_cut = cut;
                let t = (host.cpu.states - t0) as f64 / sps;
                if t < verbose {
                    let b = &host.cpu.bus;
                    let e = &host.engine;
                    eprintln!(
                        "PIP t {t:.4} per {} last {} Re1 {:02X} R60 {:02X} Re3 {:02X} rpm {rpm:.1} net {:.1} lam {:.2} {:.2} fuel {:.2} g/s pins {:06b} pw {:.2} n {}",
                        b.peek16(0x4C),
                        b.peek16(0x50),
                        re1,
                        b.peek8(0x60),
                        b.peek8(0xE3),
                        e.state.torque_nm,
                        e.state.lambda[0],
                        e.state.lambda[1],
                        e.state.fuel_gps,
                        b.periph.hso_pins & 0x3F,
                        e.out.inj_pw_ms.iter().copied().fold(0.0, f64::max),
                        e.out.inj_pulses
                    );
                }
            }
        }
        let rpm = host.engine.state.rpm;
        (glo, ghi) = (glo.min(rpm), ghi.max(rpm));
        let re1 = host.cpu.bus.peek8(0x00E1);
        cuts += (re1 & 1) as usize;
        half += (re1 >> 1 & 1) as usize;
        if re1 & 3 == 0 {
            neither += 1;
            let b = &host.cpu.bus;
            eprintln!("NEITHER sample {i} t {:.1} rpm {rpm:.1} pc {:04X} Re1 {re1:02X} R60 {:02X} per {} last {}", (i + 1) as f64 * 0.1, host.cpu.pc, b.peek8(0x60), b.peek16(0x4C), b.peek16(0x50));
        }
    }
    let total = (host.cpu.states - t0) as f64;
    let (hist, own) = open.grids(t0, (0.1 * sps) as u64, 80, 1000);
    eprintln!("1000 grids of 80 samples 0.1 s apart, each 0.1 ms after the last: {} read 0 with neither bit, {} read 1, {} read 2, {} more; the test's own grid reads {own}", hist[0], hist[1], hist[2], hist[3]);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
    let max = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    eprintln!("grid: {glo:.0}-{ghi:.0} rpm, all-fuel cut in {cuts}, half in {half}, neither in {neither} of 80");
    eprintln!("true: {lo:.0}-{hi:.0} rpm; {pips} PIPs: cut {pip_cut}, half {pip_half}, neither {pip_none} (at 0x60CD)");
    let p = none_states as f64 / total;
    eprintln!("neither bit set {:.4} % of the time: {windows} windows, longest {longest} states ({:.1} us); {:.2} expected in 80; P(none in 80) {:.3}; pcs {:04X?}", 100.0 * p, longest as f64 / sps * 1e6, 80.0 * p, (1.0 - p).powi(80), pcs);
    if lows.len() > 2 && highs.len() > 2 {
        let (l, h) = (&lows[1..], &highs[1..]);
        eprintln!("{} cut episodes in 8 s ({:.1} ms a cycle); troughs {:.0}/{:.0}/{:.0} (min/mean/max), peaks {:.0}/{:.0}/{:.0}", l.len(), 8000.0 / l.len() as f64, min(l), mean(l), max(l), min(h), mean(h), max(h));
    }
}

/// Item 2: a free key start at VET1_T degC (default -30), the key held until the engine runs,
/// followed for VET1_SECS (default 6) or until the plant stalls. One line every VET1_EVERY ms.
/// Film switches: VET1_FILM (off | sec), VET1_V / VET1_TAU / VET1_U (a constant in place of the
/// curve), VET1_NOSTALL=1 (the plant's stall speed set to 0, to see where the engine goes).
#[test]
fn probe_cold() {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
    let t = env("VET1_T").unwrap_or(-30.0);
    let secs = env("VET1_SECS").unwrap_or(6.0);
    let every = env("VET1_EVERY").unwrap_or(20.0) as u64;
    let Some(mut host) = host() else { return };
    film_consts(&mut host);
    if env("VET1_NOSTALL").is_some() {
        host.engine.cfg.stall_rpm = 0.0;
    }
    run_text(&mut host, &format!("ambient {}\nwarmup 1\nengine-temp {t}\nwait 0.3\n", t.min(20.0)), 30.0);
    let sps = host.cpu.states_per_second() as f64;
    let t0 = host.cpu.states;
    // VET1_HOLD: the key held in Start for that long whatever the engine does (default: until it runs).
    let release = env("VET1_HOLD").map_or(eec_emu::power::Release::Running { max_s: 10.0 }, eec_emu::power::Release::For);
    host.set_key(eec_emu::power::KeyPosition::Start, release).unwrap();
    // VET1_FILM=range: tau held in engine cycles only inside the speeds its source covers
    // (1000-3000 rpm), in seconds at the range's ends outside it.
    let range = std::env::var("VET1_FILM").ok().as_deref() == Some("range");
    let t1 = t0;
    let mut caught = None;
    let mut inj_g = 0.0;
    let mut k = 0u64;
    let (mut lo, mut lo_t) = (f64::MAX, 0.0);
    let mut stalled = None;
    let pulses = env("VET1_PULSES").is_some();
    let mut rose = [0u64; 6];
    let mut pins = host.cpu.bus.periph.hso_pins & 0x3F;
    while (k as f64) * 0.001 < secs {
        k += 1;
        for _ in 0..10 {
            if range {
                film_range(&mut host);
            }
            host.run_seconds(0.0001);
            let now_pins = host.cpu.bus.periph.hso_pins & 0x3F;
            for c in 0..6 {
                let (was, is) = (pins >> c & 1, now_pins >> c & 1);
                if was == 0 && is == 1 {
                    rose[c] = host.cpu.states;
                }
                if was == 1 && is == 0 {
                    inj_g += host.engine.cfg.injector_grams(((host.cpu.states - rose[c]) as f64 / sps - 0.001).max(0.0));
                }
                if was == 1 && is == 0 && pulses {
                    let b = &host.cpu.bus;
                    eprintln!(
                        "   inj{} closed at {:.4} s after {:.2} ms; rpm {:.0} Re1 {:02X} Re3 {:02X} Re7 {:02X} Raf {:02X} R2e {:02X} Rdc {:02X} fuelpw {} {}",
                        c + 1,
                        (host.cpu.states - t1) as f64 / sps,
                        (host.cpu.states - rose[c]) as f64 / sps * 1e3,
                        host.engine.state.rpm,
                        b.peek8(0xE1),
                        b.peek8(0xE3),
                        b.peek8(0xE7),
                        b.peek8(0xAF),
                        b.peek8(0x2E),
                        b.peek8(0xDC),
                        b.peek16(0x320),
                        b.peek16(0x322)
                    );
                }
            }
            pins = now_pins;
        }
        let now = (host.cpu.states - t1) as f64 / sps;
        let e = &host.engine;
        let b = &host.cpu.bus;
        if caught.is_none() && e.mode() == EngineMode::Run {
            caught = Some(now);
            eprintln!("--- caught at {now:.3} s, {:.0} rpm; {inj_g:.3} g injected so far; crank fuel word [0x0372] {}", e.state.rpm, b.peek16(0x372));
        }
        if caught.is_some() && e.state.rpm < lo {
            (lo, lo_t) = (e.state.rpm, now);
        }
        if k % every == 0 || (e.state.stalled && stalled.is_none()) {
            eprintln!(
                "t {now:6.3} inj {inj_g:6.3} g {:?} rpm {:6.1} mod {:5} comb {:6.1} net {:6.1} lam {:.2} {:.2} fuel {:6.3} g/s air {:5.1} kg/h map {:.2} isc {:.2} adv {:5.1} pw {:5.2} ms | Rdc {:02X} ect {:4} atmr1 {:3} lambse {:.3} fuelpw {:5} load {:.3} maf {:5} R69 {:02X} R2e {:02X} m15a {} perload {}",
                e.mode(),
                e.state.rpm,
                b.peek16(0xA4) / 4,
                e.combustion_nm(),
                e.state.torque_nm,
                e.state.lambda[0],
                e.state.lambda[1],
                e.state.fuel_gps,
                e.state.cyl_air_kgh,
                e.state.map_ratio,
                e.out.isc_duty,
                e.out.spark_adv.unwrap_or(f64::NAN),
                e.out.inj_pw_ms.iter().copied().fold(0.0, f64::max),
                b.peek8(0xDC),
                b.peek8(0xA7) as i8,
                b.peek8(0xC0),
                b.peek16(0x324) as f64 / 32768.0,
                b.peek16(0x320),
                b.peek16(0x312) as f64 / 32768.0,
                b.peek16(0x310),
                b.peek8(0x69),
                b.peek8(0x2E),
                b.peek16(0x15A),
                b.peek16(0x314)
            );
        }
        if e.state.stalled && stalled.is_none() {
            stalled = Some(now);
            eprintln!("--- stalled at {now:.3} s");
            if env("VET1_HOLD").is_none() {
                break;
            }
        }
    }
    eprintln!("{t} degC: caught {caught:?}; lowest {lo:.0} rpm at {lo_t:.2} s; stalled {stalled:?}; mode {:?}, {:.0} rpm at the end", host.engine.mode(), host.engine.state.rpm);
}

fn film_consts(h: &mut BenchHost) {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
    if let Some(f) = h.engine.cfg.fuel_film.as_mut() {
        if let Some(v) = env("VET1_V") {
            f.vapour_share.y.iter_mut().for_each(|y| *y = v);
        }
        if let Some(v) = env("VET1_TAU") {
            f.tau.y.iter_mut().for_each(|y| *y = v);
        }
        if let Some(v) = env("VET1_U") {
            f.unburned.y.iter_mut().for_each(|y| *y = v);
        }
    }
}

fn film_range(h: &mut BenchHost) {
    let rpm = h.engine.state.rpm;
    if let Some(f) = h.engine.cfg.fuel_film.as_mut() {
        // tau(T) x 1000 / clamp(rpm, 1000, 3000) = tau(T) x (1000 x rpm / clamp) / rpm
        f.ref_rpm = Some(1000.0 * rpm.max(1.0) / rpm.clamp(1000.0, 3000.0));
    }
}
