//! FTE1 plant probes for research/05-hardware-io/boards/eec-v/fte1-plant-regressions-v4r.md.
//! Not part of the emulator: copy to `emulator/tests/fte1_plant_probe.rs` to run (it uses the test
//! suite's `common` module), and delete it afterwards.
//!
//! `keystart` prints each port's film, so it needs this temporary accessor in `impl EngineSim`
//! (emulator/src/engine.rs, beside `combustion_nm`); remove it afterwards:
//!
//! ```text
//! pub fn dbg_ports(&self) -> Vec<[f64; 6]> {
//!     self.ports.iter().map(|p| [p.fuel, p.vapour, p.film, p.charge, p.charge_vapour, p.charge_air]).collect()
//! }
//! ```
//!
//! Environment: VARIANT = "" (the plant as built), "nofilm" (`fuel_film = None`), "seconds"
//! (`fuel_film.ref_rpm = None`: tau in seconds, the plant before ae9b449); PEEKS / WATCH = hex RAM
//! addresses, a leading `w` for a word; DT, SECS, SKIP in seconds; RPM, THR, ECT_C for `swing`; TEMP
//! for `keystart`; HOLD_ECT=1, HOLD_ACT=1, ZERO=1 (diagnostic only: not real use), FLAT=0, SETTLE,
//! BEFORE_START for `spark`; SETUP=key, STEPS for `writers`.
//! On a tree before 4effc30 remove `variant`'s body, `combustion_nm()` and `dbg_ports()`.
//!
//!   cargo test --test fte1_plant_probe swing -- --nocapture      # closed-loop trace at 2000 rpm, 15 %
//!   cargo test --test fte1_plant_probe keystart -- --nocapture   # a free key start
//!   cargo test --test fte1_plant_probe spark -- --nocapture      # the base-spark bracket
//!   cargo test --test fte1_plant_probe writers -- --nocapture    # which pc writes a RAM location
mod common;
use eec_emu::runtime::Plant;
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

const FTE1: &str = "CDAN4-1ade4466/roms/FTE1.BIN";

fn fte1() -> Option<Session> {
    let rom = common::required(FTE1)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "FTE1.BIN".into(), image: rom, layout: None }).unwrap();
    Some(s)
}
fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_default()
}

/// VARIANT: "" (as built), "nofilm", "seconds" (no ref rpm).
fn variant(s: &mut Session) {
    let v = env("VARIANT");
    if let Some(Plant::Engine(e)) = s.runtime_mut().map(|r| &mut r.plant) {
        match v.as_str() {
            "nofilm" => e.cfg.fuel_film = None,
            "seconds" => {
                if let Some(f) = e.cfg.fuel_film.as_mut() {
                    f.ref_rpm = None;
                }
            }
            _ => {}
        }
    }
}
fn w(s: &Session, a: u16) -> u16 {
    s.cpu().unwrap().bus.peek16(a)
}
fn b(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

#[test]
fn swing() {
    let Some(mut s) = fte1() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    variant(&mut s);
    let rpm = if env("RPM").is_empty() { "2000".to_string() } else { env("RPM") };
    let thr = if env("THR").is_empty() { "15".to_string() } else { env("THR") };
    let temp = if env("ECT_C").is_empty() { "88".to_string() } else { env("ECT_C") };
    let text = format!("ambient 20\nwarmup 1\nengine-temp {temp}\nhold {rpm}\nstart\nwait 3\nthrottle {thr}\nwait 4\n");
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    let dt: f64 = env("DT").parse().unwrap_or(0.005);
    let secs: f64 = env("SECS").parse().unwrap_or(10.0);
    println!("t lambse1 lambse2 rich src lam lam_exh post ego pw0 mass1364 tfc_hi tfc_lo film_hi film_lo eq_hi eq_lo air10ac load rpm ect mult t1682");
    let n = (secs / dt).round() as usize;
    let skip: f64 = env("SKIP").parse().unwrap_or(0.0);
    if skip > 0.0 {
        s.execute(Command::Run(RunLength::Seconds(skip))).unwrap();
    }
    // PEEKS: space-separated hex addresses, a leading 'w' for a word.
    let peeks: Vec<(bool, u16)> = env("PEEKS").split_whitespace().map(|p| (p.starts_with('w'), u16::from_str_radix(p.trim_start_matches('w'), 16).unwrap())).collect();
    let (mut xr, mut pr) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for k in 0..n {
        s.execute(Command::Run(RunLength::Seconds(dt))).unwrap();
        let e = s.engine().unwrap();
        let st = &e.state;
        xr = (xr.0.min(st.lambda_exh[0]), xr.1.max(st.lambda_exh[0]));
        pr = (pr.0.min(st.lambda_post[0]), pr.1.max(st.lambda_post[0]));
        let extra: String = peeks.iter().map(|&(word, a)| if word { format!(" {:04X}", w(&s, a)) } else { format!(" {:02X}", b(&s, a)) }).collect();
        println!(
            "{:.3} {} {} {} {} {:.4} {:.4} {:.4} {:.3} {:.4} {} {} {} {} {} {} {} {} {} {:.0} {:.1} {} {} now {:.4}{extra}",
            k as f64 * dt,
            w(&s, 0x1322),
            w(&s, 0x1324),
            b(&s, 0xCD) >> 7,
            b(&s, 0x13E6),
            st.lambda[0],
            st.lambda_exh[0],
            st.lambda_post[0],
            st.ego_v[0],
            e.out.inj_pw_ms[0],
            w(&s, 0x1364),
            w(&s, 0x0256) as i16,
            w(&s, 0x0258),
            w(&s, 0x025C),
            w(&s, 0x025E),
            w(&s, 0x0260),
            w(&s, 0x0262),
            w(&s, 0x10AC),
            w(&s, 0x135A),
            st.rpm,
            st.ect_c,
            w(&s, 0x10B8),
            w(&s, 0x1682),
            s.now_s()
        );
    }
    eprintln!("VARIANT={} exh swing {:.4} ({:.4}..{:.4}) post swing {:.4}", env("VARIANT"), xr.1 - xr.0, xr.0, xr.1, pr.1 - pr.0);
}

#[test]
fn keystart() {
    let Some(mut s) = fte1() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    variant(&mut s);
    let t: f64 = env("TEMP").parse().unwrap_or(90.0);
    let text = format!("ambient {}\nwarmup 1\nengine-temp {t}\nwait 0.3\n", t.min(20.0));
    s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    let dt: f64 = env("DT").parse().unwrap_or(0.005);
    let secs: f64 = env("SECS").parse().unwrap_or(3.0);
    let peeks: Vec<(bool, u16)> = env("PEEKS").split_whitespace().map(|p| (p.starts_with('w'), u16::from_str_radix(p.trim_start_matches('w'), 16).unwrap())).collect();
    println!("t rpm mode comb crank pulses pw0 lam1 lam2 fuel_gps cylair map torque hso t1682 | ports(vapour film charge_vapour charge) x8 | peeks");
    let n = (secs / dt).round() as usize;
    let (mut fired, mut left, mut seen) = (None, None, false);
    for k in 1..=n {
        s.execute(Command::Run(RunLength::Seconds(dt))).unwrap();
        let now = k as f64 * dt;
        let e = s.engine().unwrap();
        let st = &e.state;
        let comb: f64 = e.combustion_nm();
        if fired.is_none() && comb > 0.0 {
            fired = Some(now);
        }
        let cranking = b(&s, 0x9B) & 0x80 != 0;
        seen |= cranking;
        if left.is_none() && seen && !cranking {
            left = Some(now);
        }
        let extra: String = peeks.iter().map(|&(word, a)| if word { format!(" {:04X}", w(&s, a)) } else { format!(" {:02X}", b(&s, a)) }).collect();
        let ports: String = e.dbg_ports().iter().map(|p| format!(" {:.4} {:.4} {:.4} {:.4}", p[1], p[2], p[4], p[3])).collect();
        println!(
            "{:.3} {:.0} {:?} {:.1} {} {} {:.3} {:.3} {:.3} {:.3} {:.2} {:.3} {:.1} {:04X} {} {:.4} |{ports} |{extra}",
            now,
            st.rpm,
            e.mode(),
            comb,
            cranking as u8,
            e.out.inj_pulses,
            e.out.inj_pw_ms[0],
            st.lambda[0],
            st.lambda[1],
            st.fuel_gps,
            st.cyl_air_kgh,
            st.map_ratio,
            st.torque_nm,
            s.cpu().unwrap().bus.periph.hso_pins,
            w(&s, 0x1682),
            s.now_s()
        );
        if (now - 1.0).abs() < dt / 2.0 {
            eprintln!("VARIANT={} TEMP={t}: rpm at 1 s {:.0}", env("VARIANT"), st.rpm);
        }
    }
    let e = s.engine().unwrap();
    eprintln!("VARIANT={} TEMP={t}: fired {fired:?} left {left:?} mode {:?} rpm {:.0} at {secs} s", env("VARIANT"), e.mode(), e.state.rpm);
}

/// Which instruction writes the WATCH addresses: after the swing routine (or SETUP=key at TEMP), single-steps
/// STEPS instructions and prints the pc of each instruction after which a watched location changed.
#[test]
fn writers() {
    let Some(mut s) = fte1() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    variant(&mut s);
    if env("SETUP") == "key" {
        let t: f64 = env("TEMP").parse().unwrap_or(90.0);
        let text = format!("ambient {}\nwarmup 1\nengine-temp {t}\nwait 0.3\n", t.min(20.0));
        s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
        s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    } else {
        let text = "ambient 20\nwarmup 1\nengine-temp 88\nhold 2000\nstart\nwait 3\nthrottle 15\nwait 4\n".to_string();
        s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    }
    let skip: f64 = env("SKIP").parse().unwrap_or(0.0);
    if skip > 0.0 {
        s.execute(Command::Run(RunLength::Seconds(skip))).unwrap();
    }
    let peeks: Vec<(bool, u16)> = env("WATCH").split_whitespace().map(|p| (p.starts_with('w'), u16::from_str_radix(p.trim_start_matches('w'), 16).unwrap())).collect();
    let read = |s: &Session| -> Vec<u16> { peeks.iter().map(|&(word, a)| if word { w(s, a) } else { b(s, a) as u16 }).collect() };
    let steps: u64 = env("STEPS").parse().unwrap_or(1_000_000);
    let mut last = read(&s);
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..steps {
        let pc = s.cpu().unwrap().pc;
        s.execute(Command::Run(RunLength::Instructions(1))).unwrap();
        let now = read(&s);
        for (i, (&a, &z)) in last.iter().zip(&now).enumerate() {
            if a != z {
                let n = seen.entry((i, pc)).or_insert(0u32);
                *n += 1;
                if *n <= 3 {
                    println!("{:.4} s: {:04X} {:04X} -> {:04X} at pc {:04X}", s.now_s(), peeks[i].1, a, z, pc);
                }
            }
        }
        last = now;
    }
    for ((i, pc), n) in seen {
        println!("{:04X} written {n} times at pc {:04X}", peeks[i].1, pc);
    }
}

/// The base-spark bracket of `fte1_spark_follows_its_base_table`, logged: the table flat at 32, 36, 32 counts, each held
/// HOLD s (2 + 5 x 0.2 in the test), sampled every DT with PEEKS. FLAT=0 leaves the table alone.
#[test]
fn spark() {
    let Some(mut s) = fte1() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    variant(&mut s);
    // BEFORE_START: extra routine steps before `start`, `;` between them (e.g. "rollers 100;").
    let text = format!("ambient 20\nwarmup 1\nengine-temp 88\nlever OD\nhold 3000\n{}start\nwait 3\nthrottle 60\nwait 4\n", env("BEFORE_START").replace(';', "\n"));
    let run = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{run:?}");
    let dt: f64 = env("DT").parse().unwrap_or(0.1);
    let hold: f64 = env("HOLD").parse().unwrap_or(3.0);
    // SETTLE: seconds run after the routine and before the bracket.
    let settle: f64 = env("SETTLE").parse().unwrap_or(0.0);
    if settle > 0.0 {
        s.execute(Command::Run(RunLength::Seconds(settle))).unwrap();
    }
    let peeks: Vec<(bool, u16)> = env("PEEKS").split_whitespace().map(|p| (p.starts_with('w'), u16::from_str_radix(p.trim_start_matches('w'), 16).unwrap())).collect();
    let at = eec_emu::addr::Addr::banked(1, 0x3B6D);
    if env("ZERO") == "1" {
        s.execute(Command::PokeCal { addr: eec_emu::addr::Addr::banked(1, 0x3BD0), bytes: vec![0; 60] }).unwrap();
    }
    println!("t flat cmd term ect act lam1 lambse src rpm load | peeks");
    let mut t = 0.0;
    let mut means = Vec::new();
    let (ect0, act0) = {
        let e = s.engine().unwrap();
        (e.state.ect_c, e.state.act_c)
    };
    for counts in [32u8, 36, 32, 36, 32] {
        if env("FLAT") != "0" {
            s.execute(Command::PokeCal { addr: at, bytes: vec![counts; 99] }).unwrap();
        }
        let n = (hold / dt).round() as usize;
        let (mut sum, mut k) = (0.0, 0);
        for i in 0..n {
            if let Some(Plant::Engine(e)) = s.runtime_mut().map(|r| &mut r.plant) {
                if env("HOLD_ECT") == "1" {
                    e.state.ect_c = ect0;
                }
                if env("HOLD_ACT") == "1" {
                    e.state.act_c = act0;
                }
            }
            s.execute(Command::Run(RunLength::Seconds(dt))).unwrap();
            t += dt;
            let e = s.engine().unwrap();
            let cmd = w(&s, 0x138A) as i16 as f64 / 4.0;
            // The test's five samples: 2.2, 2.4, ... 3.0 s into the hold.
            let into = (i + 1) as f64 * dt;
            if into > 2.1 && ((into / 0.2).round() * 0.2 - into).abs() < dt / 2.0 {
                sum += cmd;
                k += 1;
            }
            let extra: String = peeks.iter().map(|&(word, a)| if word { format!(" {:04X}", w(&s, a)) } else { format!(" {:02X}", b(&s, a)) }).collect();
            println!(
                "{:.2} {} {:.2} {} {:.2} {:.2} {:.4} {} {} {} {} |{extra}",
                t,
                counts,
                cmd,
                b(&s, 0x13CD),
                e.state.ect_c,
                e.state.act_c,
                e.state.lambda[0],
                w(&s, 0x1322),
                b(&s, 0x13E6),
                w(&s, 0x0182),
                w(&s, 0x135A)
            );
        }
        means.push(sum / k.max(1) as f64);
    }
    eprintln!("VARIANT={} means {:?}: bracket {:.3} (second bracket {:.3})", env("VARIANT"), means, means[1] - (means[0] + means[2]) / 2.0, means[3] - (means[2] + means[4]) / 2.0);
}
