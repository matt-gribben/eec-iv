//! Probe behind research/05-hardware-io/t4j1-definition/cold-start-plant.md: T4J1's -7 °C start,
//! sampled (RAM and plant) every PROBE_STEP seconds after the routine's "start" line returns.
//! Not part of the suite: copy to emulator/tests/probe_t4j1_cold.rs, run
//!   PROBE_WARMUP=10 cargo test --test probe_t4j1_cold probe_cold -- --nocapture
//! and delete the copy. Switches (environment): PROBE_WARMUP (warm-up rate after the start; the
//! cold-start routine runs 10), PROBE_FILM=secs (tau in seconds: no fuel_film_ref_rpm) or =off
//! (no film from the moment "start" returns), PROBE_V / PROBE_TAU / PROBE_U (the film curve
//! held at one value), PROBE_FMEP (the friction constant, bar), PROBE_SECS, PROBE_STEP, PROBE_PRE.
//! On bb48a9f (before the port film) remove the film switches and the combustion_nm() column;
//! PROBE_LOSS there set cfg.cold_fuel_loss. `probe_other` reruns the mixture halves of
//! t4j1_full_load_mixture_is_its_wot_table and t4j1_fuel_asked_is_fuel_delivered with the film
//! left on (PROBE_KEEP=1). Results as run: runs.txt beside this file.
mod common;
use eec_emu::engine::EngineSim;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, RoutineHost, RunStatus};

const T4J1: &str = "v3-e708e5b1cf7b8d36";

#[test]
fn probe_cold() {
    let l = common::library().by_key(T4J1.parse().unwrap()).unwrap();
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let Some(rom) = common::required(&rel) else { return };
    let mode = std::env::var("PROBE_FILM").unwrap_or_default();
    let secs: f64 = std::env::var("PROBE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let step: f64 = std::env::var("PROBE_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(0.1);
    let pre = std::env::var("PROBE_PRE").unwrap_or("ambient -7\nengine-temp -7\nwarmup 10\nstart\n".into()).replace("\\n", "\n");
    let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(l).unwrap());
    if mode == "secs" {
        h.engine.cfg.fuel_film.as_mut().unwrap().ref_rpm = None;
    }
    if let Ok(s) = std::env::var("PROBE_V") {
        let v: f64 = s.parse().unwrap();
        h.engine.cfg.fuel_film.as_mut().unwrap().vapour_share.y.iter_mut().for_each(|y| *y = v);
    }
    if let Ok(s) = std::env::var("PROBE_TAU") {
        let v: f64 = s.parse().unwrap();
        h.engine.cfg.fuel_film.as_mut().unwrap().tau.y.iter_mut().for_each(|y| *y = v);
    }
    if let Ok(s) = std::env::var("PROBE_U") {
        let v: f64 = s.parse().unwrap();
        h.engine.cfg.fuel_film.as_mut().unwrap().unburned.y.iter_mut().for_each(|y| *y = v);
    }
    if let Ok(s) = std::env::var("PROBE_FMEP") {
        h.engine.cfg.fmep_bar.0 = s.parse().unwrap();
    }
    let r = h.run(routine::parse(&pre).unwrap(), 60.0);
    assert_eq!(r.status, RunStatus::Finished);
    if let Ok(s) = std::env::var("PROBE_WARMUP") {
        h.engine.ctl.warmup_rate = s.parse().unwrap();
    }
    if mode == "off" {
        h.engine.cfg.fuel_film = None;
    }
    println!("t rc7 dsd raa rpm ect rad isc rbe w14c w14e w152 w322 w5b2 spk sawadv lam1 lamexh lambse pw1 pwms load map air fuel tq comb drive re1 re2 r3e m15d i21e p2c8 d2ca t139 t133 w366 kam84c act e148 dt4e2 kick5b2 s55c s55e s56e s564 s568 s562 s560 why58e s57a s57c s57e st58c s55a k21c");
    let mut t = 0.0;
    while t < secs + 1e-9 {
        let m = &h.cpu.bus;
        let e = &h.engine;
        let s = &e.state;
        println!(
            "{t:.2} {} {} {} {:.0} {:.1} {} {:.3} {} {} {} {} {} {} {} {:.1} {:.3} {:.3} {:.3} {} {:.2} {} {:.3} {:.1} {:.3} {:.1} {:.1} {:.1} {:02x} {:02x} {:02x} {} {} {} {} {} {} {} {} {:.1} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            m.peek8(0xC7),
            m.peek8(0x15C),
            m.peek16(0xAA),
            s.rpm,
            s.ect_c,
            m.peek8(0xAD) as i8,
            e.out.isc_duty,
            m.peek16(0xBE),
            m.peek16(0x14C) as i16,
            m.peek16(0x14E),
            m.peek16(0x152),
            m.peek16(0x322),
            m.peek16(0x5B2),
            m.peek16(0x554) as i16,
            e.out.spark_adv.unwrap_or(-99.0),
            s.lambda.bank_or_last(0),
            s.lambda_exh.bank_or_last(0),
            m.peek16(0x2D8) as f64 / 32768.0,
            m.peek16(0x2D4),
            e.out.inj_pw_ms[0],
            m.peek16(0x31E),
            s.map_ratio,
            s.cyl_air_kgh,
            s.fuel_gps,
            s.torque_nm,
            e.combustion_nm(),
            e.out.boost.as_ref().map_or(0.0, |b| b.drive_torque_nm),
            m.peek8(0xE1),
            m.peek8(0xE2),
            m.peek8(0x3E),
            m.peek8(0x15D) as i8,
            m.peek16(0x21E) as i16,
            m.peek16(0x2C8) as i16,
            m.peek16(0x2CA) as i16,
            m.peek8(0x139),
            m.peek8(0x133),
            m.peek16(0x366),
            m.peek16(0x84C) as i16,
            s.act_c,
            m.peek16(0x148) as i16,
            m.peek16(0x4E2),
            m.peek16(0x5B2),
            m.peek16(0x55C) as i16,
            m.peek16(0x55E) as i16,
            m.peek16(0x56E) as i16,
            m.peek16(0x564) as i16,
            m.peek16(0x568) as i16,
            m.peek16(0x562) as i16,
            m.peek16(0x560) as i16,
            m.peek8(0x58E),
            m.peek16(0x57A) as i16,
            m.peek16(0x57C) as i16,
            m.peek16(0x57E) as i16,
            m.peek8(0x58C),
            m.peek16(0x55A) as i16,
            m.peek16(0x21C)
        );
        h.run_seconds(step);
        t += step;
    }
}

/// The two other T4J1 tests with the film left on (PROBE_KEEP=1) or turned off as they do.
#[test]
fn probe_other() {
    let l = common::library().by_key(T4J1.parse().unwrap()).unwrap();
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let Some(rom) = common::required(&rel) else { return };
    let keep = std::env::var("PROBE_KEEP").is_ok();
    // wot-pull, the stock half and the flat 0xE0D4 half.
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "wot-pull.routine").unwrap().1;
    let text = &text[..text.rfind("expect lambda").unwrap()];
    for flat in [false, true] {
        let mut r = rom.clone();
        if flat {
            r[0xE0D4 - 0x2000..0xE0D4 + 80 - 0x2000].fill(128);
        }
        let mut h = BenchHost::new(machine_with_rom(&r).unwrap(), EngineSim::for_ledger(l).unwrap());
        let at = text.find("gear 1").unwrap();
        let run = h.run(routine::parse(&text[..at]).unwrap(), 200.0);
        assert_eq!(run.status, RunStatus::Finished);
        if !keep {
            h.engine.cfg.fuel_film = None;
        }
        let run = h.run(routine::parse(&text[at..]).unwrap(), 200.0);
        assert_eq!(run.status, RunStatus::Finished);
        let m = &h.cpu.bus;
        let l1 = m.peek16(0x02D8) as f64 / 32768.0;
        let lam = h.engine.state.lambda.bank_or_last(0);
        println!("wot keep {keep} flat {flat}: {:.0} rpm ect {:.1} Lambse {l1:.3} plant lambda {lam:.3} ratio {:.4}", h.engine.state.rpm, h.engine.state.ect_c, lam / l1);
    }
    // 4000 rpm WOT on the dyno, stock.
    let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(l).unwrap());
    let r = h.run(routine::parse("ambient 20\nwarmup 1\nengine-temp 93\nhold 4000\nstart\nwait 3\nthrottle 100\nwait 8\n").unwrap(), 60.0);
    assert_eq!(r.status, RunStatus::Finished);
    let l1 = h.cpu.bus.peek16(0x02D8) as f64 / 32768.0;
    let lam = h.engine.state.lambda.bank_or_last(0);
    println!("dyno 4000 WOT film on: Lambse {l1:.3} plant lambda {lam:.3} ratio {:.4}", lam / l1);
    // fuel asked / delivered at 20 °C.
    let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(l).unwrap());
    let r = h.run(routine::parse("ambient 20\nwarmup 1\nengine-temp 20\nhold 1000\nstart\nwait 4\n").unwrap(), 30.0);
    assert_eq!(r.status, RunStatus::Finished);
    if !keep {
        h.engine.cfg.fuel_film = None;
    }
    for (rpm, throttle) in [(1000.0, 0.0), (1500.0, 0.03), (2500.0, 0.2), (3500.0, 0.4), (2000.0, 0.0)] {
        h.engine.ctl.rpm = rpm;
        h.engine.ctl.throttle = throttle;
        for k in 0..6 {
            h.run_seconds(0.5);
            let lambse = h.cpu.bus.peek16(0x02D8) as f64 / 32768.0;
            let lam = h.engine.state.lambda[0];
            println!("asked keep {keep} {rpm} thr {throttle} t {:.1}: ect {:.1} Lambse {lambse:.3} lambda {lam:.3} ratio {:.4} pw {:.2}", 0.5 * (k + 1) as f64, h.engine.state.ect_c, lam / lambse, h.engine.out.inj_pw_ms[0]);
        }
    }
}
