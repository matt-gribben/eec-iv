//! Probes for ANY1-cold-start-plant.md (research/05-hardware-io/edis-native/tools/probes): ANY1 on
//! its own engine, read while it runs. Not part of the test suite: copy this file to
//! `emulator/tests/probe_any1_cs.rs`, apply `engine-probe-ports.patch` (one read-only accessor on
//! `EngineSim`), and run one probe with `cargo test --test probe_any1_cs <name> -- --nocapture`.
//! Every option is an environment variable, named in each probe's comment.
mod common;
use eec_emu::engine::EngineSim;
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, RoutineHost};

/// Runs the routine text in PROBE_ROUTINE (';' for a new line) on ANY1's own engine and prints
/// its log with three decimals (the built-in log prints λ with one).
#[test]
fn probe_routine() {
    let l = any1();
    let Some(rom) = common::required(&common::member_path(&l.source, &l.reference_member().image)) else { return };
    let mut engine = EngineSim::for_ledger(l).unwrap();
    set_film(&mut engine);
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine);
    let text = env("PROBE_ROUTINE", "ambient -7;engine-temp -7;warmup 10;start;wait until ect >= 80 timeout 120;wait until closed-loop timeout 180;expect lambda 0.95..1.05").replace(';', "\n") + "\n";
    let run = host.run(routine::parse(&text).unwrap(), 900.0);
    for l in &run.log {
        eprintln!("{:8.3}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    let (s, b) = (&host.engine.state, &host.cpu.bus);
    eprintln!("at the end: λ {:.4} {:.4}, Lambse {:.4}, {:.0} rpm, ECT {:.2} degC, Rab {}, Atmr1 {}, Atmr2 {}", s.lambda[0], s.lambda[1], b.peek16(0x0360) as f64 / 32768.0, s.rpm, s.ect_c, b.peek8(0xAB), b.peek8(0xC0), b.peek8(0xC1));
}

/// The crank of `edis_any1::any1_cranks_with_a_ten_degree_saw` (85 degC, key on 1 s, then Crank
/// with no auto start), stepped an instruction at a time for PROBE_T (default 0.8 s) from the
/// crank's start. Prints the module's registers where the PIP handler takes its interval
/// (0x551B, Rb8 = R50) and where the SAW's width is tested against it (0x5951, Rb8 against R5a),
/// and every HSI 0 (PIP) and HSO 5 (SAW) edge count change. PROBE_PCS: more addresses to print at.
#[test]
fn probe_first_saw() {
    use eec_emu::cpu::Event;
    use eec_emu::engine::EngineMode;
    use eec_emu::harness::InputModel;
    let l = any1();
    let Some(rom) = common::required(&common::member_path(&l.source, &l.reference_member().image)) else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::for_ledger(l).unwrap();
    set_film(&mut e);
    e.set_temperature(85.0);
    e.ctl.auto_start = false;
    let sps = eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64;
    let step = |cpu: &mut eec_emu::cpu::Cpu, e: &mut EngineSim| {
        e.update(cpu);
        match cpu.step() {
            Event::Illegal { .. } => panic!("illegal opcode at {:04X}", cpu.pc),
            Event::WatchdogReset => panic!("watchdog reset"),
            _ => {}
        }
    };
    let end = cpu.states + sps as u64;
    while cpu.states < end {
        step(&mut cpu, &mut e);
    }
    e.set_mode(EngineMode::Crank);
    let t0 = cpu.states;
    let mut pcs: Vec<u16> = vec![0x551B, 0x5951];
    pcs.extend(env("PROBE_PCS", "").split(',').filter(|s| !s.is_empty()).map(|s| u16::from_str_radix(s, 16).unwrap()));
    let end = t0 + (envf("PROBE_T", 0.8) * sps) as u64;
    let (mut pip, mut saw) = (cpu.bus.periph.hsi_edges[0].total(), cpu.bus.periph.hso_edges[5].total());
    let w = |cpu: &eec_emu::cpu::Cpu, a: u16| cpu.bus.peek16(a);
    while cpu.states < end {
        if pcs.contains(&cpu.pc) {
            eprintln!(
                "{:9} states {:8.4} s pc {:04X}: R50 {:5} R52 {:5} R54 {:5} R58 {:5} R5a {:5} Rb4 {:5} Rb6 {:3} Rb8 {:5} Rba {:5} R80 {:5} R82 {:3} R27 {:02X} R2d {:02X} R4f {:02X} Re2 {:02X} Ra6 {:5} timer {:5} rpm {:.0} stack {:04X} {:04X} {:04X} {:04X}",
                cpu.states - t0,
                (cpu.states - t0) as f64 / sps,
                cpu.pc,
                w(&cpu, 0x50),
                w(&cpu, 0x52),
                w(&cpu, 0x54),
                w(&cpu, 0x58),
                w(&cpu, 0x5A),
                w(&cpu, 0xB4),
                cpu.bus.peek8(0xB6),
                w(&cpu, 0xB8),
                w(&cpu, 0xBA),
                w(&cpu, 0x80),
                cpu.bus.peek8(0x82),
                cpu.bus.peek8(0x27),
                cpu.bus.peek8(0x2D),
                cpu.bus.peek8(0x4F),
                cpu.bus.peek8(0xE2),
                w(&cpu, 0xA6),
                w(&cpu, 0x06),
                e.state.rpm,
                w(&cpu, w(&cpu, 0x10)),
                w(&cpu, w(&cpu, 0x10).wrapping_add(2)),
                w(&cpu, w(&cpu, 0x10).wrapping_add(4)),
                w(&cpu, w(&cpu, 0x10).wrapping_add(6))
            );
        }
        let (pc, before) = (cpu.pc, cpu.bus.periph.hso_cam.clone());
        step(&mut cpu, &mut e);
        // A command for channel 5 entering the HSO's memory: the instruction that wrote it.
        for c in cpu.bus.periph.hso_cam.iter().filter(|c| c.cmd & 0x0F == 5 && !before.contains(c)) {
            eprintln!(
                "{:9} states {:8.4} s HSO command {:02X} for time {} loaded by pc {pc:04X} (timer {}, R80 {}, R86 {}, Rb4 {}, Rb8 {}, [0x02A8] {}, [0x0364] {})",
                cpu.states - t0,
                (cpu.states - t0) as f64 / sps,
                c.cmd,
                c.time,
                w(&cpu, 0x06),
                w(&cpu, 0x80),
                w(&cpu, 0x86),
                w(&cpu, 0xB4),
                w(&cpu, 0xB8),
                w(&cpu, 0x02A8),
                w(&cpu, 0x0364)
            );
        }
        let (p, s) = (cpu.bus.periph.hsi_edges[0].total(), cpu.bus.periph.hso_edges[5].total());
        if p != pip {
            eprintln!("{:9} states {:8.4} s PIP edge {p} (rpm {:.0})", cpu.states - t0, (cpu.states - t0) as f64 / sps, e.state.rpm);
            pip = p;
        }
        if s != saw {
            eprintln!("{:9} states {:8.4} s SAW edge {s}", cpu.states - t0, (cpu.states - t0) as f64 / sps);
            saw = s;
        }
    }
}

const ANY1: &str = "v3-58665f2f230dd1ef";
fn any1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger")
}
fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}
fn envf(k: &str, d: f64) -> f64 {
    env(k, &d.to_string()).parse().unwrap()
}

/// PROBE_FILM: the plant's film switch (on|off|seconds|drain|u0|none-starter).
fn set_film(engine: &mut EngineSim) {
    match env("PROBE_FILM", "on").as_str() {
        // No film at all: a film on the wall goes into the next charge at once.
        "off" => engine.cfg.fuel_film = None,
        // The film's time constant in seconds at every speed (as before ae9b449).
        "seconds" => engine.cfg.fuel_film.as_mut().unwrap().ref_rpm = None,
        // No new film, and what is on the wall leaves unburned (so nothing floods the charge).
        "drain" => {
            let f = engine.cfg.fuel_film.as_mut().unwrap();
            f.vapour_share.y.iter_mut().for_each(|y| *y = 1.0);
            f.unburned.y.iter_mut().for_each(|y| *y = 1.0);
        }
        // The film keeps its v and tau, and all of its outflow burns.
        "u0" => engine.cfg.fuel_film.as_mut().unwrap().unburned.y.iter_mut().for_each(|y| *y = 0.0),
        _ => {}
    }
    // PROBE_STARTER_FREE: the starter's free speed, rpm.
    if let (Ok(v), Some(st)) = (std::env::var("PROBE_STARTER_FREE"), engine.cfg.starter.as_mut()) {
        st.free_rpm = v.parse().unwrap();
    }
}

/// The hot start of `key_any1::hot_start` (85.6 degC, key Off 2 s, On 2 s, Start), read every
/// PROBE_DT (default 1 ms) from the Start edge for PROBE_T (default 1.6 s): the plant's speed and
/// mode against the module's Ra6, Pipcnt Raf and Re2 (Cranking .7, Underspeed .2). One line per
/// change on the module's side and every 20 ms. PROBE_TEMP: the engine temperature; PROBE_FILM
/// as in `probe_series` (from the start).
#[test]
fn probe_hot_start() {
    use eec_emu::power::{KeyPosition, Release};
    let l = any1();
    let Some(rom) = common::required(&common::member_path(&l.source, &l.reference_member().image)) else { return };
    let mut engine = EngineSim::for_ledger(l).unwrap();
    set_film(&mut engine);
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine);
    let text = format!("ambient 20\nwarmup 1\nengine-temp {}\nkey off\nwait 2\nkey on\nwait 2\n", env("PROBE_TEMP", "85.6"));
    host.run(routine::parse(&text).unwrap(), 30.0);
    host.set_key(KeyPosition::Start, Release::Running { max_s: 10.0 }).unwrap();
    let (t_end, dt) = (envf("PROBE_T", 1.6), envf("PROBE_DT", 0.001));
    let t0 = host.now_s();
    eprintln!("# t mode rpm torque lam1 fuel_gps | Ra6 rpm Raf Re2 crank undsp | PW1 Lambse1 Atmr1");
    let (mut last, mut n) = (String::new(), 0u64);
    while host.now_s() - t0 < t_end {
        host.run_seconds(dt);
        n += 1;
        let (e, b) = (&host.engine, &host.cpu.bus);
        let s = &e.state;
        let re2 = b.peek8(0xE2);
        let line = format!(
            "{:?} {:5.0} {:6.1} {:.3} {:.4} | {:5} {:4} {:2} {:02X} {} {} | {:4} {:.4} {}",
            e.mode(),
            s.rpm,
            s.torque_nm,
            s.lambda[0],
            s.fuel_gps,
            b.peek16(0xA6),
            b.peek16(0xA6) / 4,
            b.peek8(0xAF),
            re2,
            (re2 >> 7) & 1,
            (re2 >> 2) & 1,
            b.peek16(0x035C),
            b.peek16(0x0360) as f64 / 32768.0,
            b.peek8(0xC0)
        );
        let key = line.split('|').nth(1).unwrap().to_string();
        if key != last || n % ((0.02 / dt).round() as u64).max(1) == 0 {
            eprintln!("{:6.3} {line}", host.now_s() - t0);
        }
        last = key;
    }
}

/// PROBE_FILM_AT: seconds at which PROBE_FILM is applied (0: from the start).
/// PROBE_SETUP: routine text (\n as ';'), PROBE_T seconds, PROBE_DT sample, PROBE_FILM
/// (on|off|seconds|drain|u0), PROBE_FROM: print from this time, PROBE_WORDS / PROBE_BYTES: extra RAM (hex, comma).
#[test]
fn probe_series() {
    let l = any1();
    let Some(rom) = common::required(&common::member_path(&l.source, &l.reference_member().image)) else { return };
    let mut engine = EngineSim::for_ledger(l).unwrap();
    let film_at = envf("PROBE_FILM_AT", 0.0);
    if film_at == 0.0 {
        set_film(&mut engine);
    }
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine);
    let setup = env("PROBE_SETUP", "ambient -7;engine-temp -7;warmup 10;start").replace(';', "\n") + "\n";
    let run = host.run(routine::parse(&setup).unwrap(), 60.0);
    for l in &run.log {
        eprintln!("setup {:7.2}s L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    host.engine.ctl.warmup_rate = envf("PROBE_WARMUP", 10.0);
    let (t_end, dt, from) = (envf("PROBE_T", 200.0), envf("PROBE_DT", 0.5), envf("PROBE_FROM", 0.0));
    let hex = |k: &str| -> Vec<u16> { env(k, "").split(',').filter(|s| !s.is_empty()).map(|s| u16::from_str_radix(s, 16).unwrap()).collect() };
    let (words, bytes) = (hex("PROBE_WORDS"), hex("PROBE_BYTES"));
    let t0 = host.now_s();
    let mut applied = false;
    eprintln!("# t ect rpm lam1 lam2 exh1 ego1 fuel_gps cyl_air maf isc film_mg inj_mg vap_mg air_mg | Lambse1 Lambse2 R98 Ref Atmr1 Rab Ra6 Load PW1 MAFw Archg cl | words bytes");
    while host.now_s() - t0 < t_end {
        host.run_seconds(dt);
        let t = host.now_s() - t0;
        if film_at > 0.0 && t >= film_at && !applied {
            applied = true;
            set_film(&mut host.engine);
            eprintln!("# film mode applied at {t:.2}: {:?}", host.engine.cfg.fuel_film.as_ref().map(|f| f.at(host.engine.state.ect_c, host.engine.state.rpm)));
        }
        if t < from {
            continue;
        }
        let (e, b) = (&host.engine, &host.cpu.bus);
        let s = &e.state;
        let p = e.probe_ports();
        let sum = |i: usize| p.iter().map(|x| x[i]).sum::<f64>() * 1e3;
        let cl = host.readings().map(|r| r.closed_loop);
        let w: Vec<String> = words.iter().map(|&a| format!("{:04X}={}", a, b.peek16(a))).collect();
        let by: Vec<String> = bytes.iter().map(|&a| format!("{:02X}={:02X}", a, b.peek8(a))).collect();
        eprintln!(
            "{t:7.2} {:5.1} {:6.0} {:.3} {:.3} {:.3} {:.2} {:.4} {:6.2} {:6.2} {:.3} {:7.2} {:6.2} {:6.2} {:7.1} | {:.4} {:.4} {:02X} {:02X} {:3} {:3} {:5} {:5} {:5} {:5} {:5} {:?} | {} {}",
            s.ect_c, s.rpm, s.lambda[0], s.lambda[1], s.lambda_exh[0], s.ego_v[0], s.fuel_gps, s.cyl_air_kgh, s.airflow_kgh, e.out.isc_duty,
            sum(0), sum(1), sum(2), sum(3),
            b.peek16(0x0360) as f64 / 32768.0, b.peek16(0x0362) as f64 / 32768.0, b.peek8(0x98), b.peek8(0xEF), b.peek8(0xC0), b.peek8(0xAB), b.peek16(0xA6), b.peek16(0x0344), b.peek16(0x035C), b.peek16(0x0338), b.peek16(0x033A), cl,
            w.join(" "), by.join(" ")
        );
    }
}
