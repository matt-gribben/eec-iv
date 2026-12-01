//! EXPERIMENT (research R3a, emulator/docs/plans/evidence/cold-start/exit-cold-stall.md): a
//! cold-soaked key start logged per intake event, as a datalogger on the plant would see it. It
//! reads the plant and the module's RAM only; it writes nothing to either.
//!
//! ```text
//! cargo run --release --example cold_start_log -- <image> <crank flag addr> [temp degC] [secs] [engine id]
//! cargo run --release --example cold_start_log -- ABAR0/roms/EXIT.bin 0xDD -7 4
//! cargo run --release --example cold_start_log -- CDAN4-1ade4466/roms/FTE1.BIN 0x9B -7 4
//! ```
//!
//! `<image>` is relative to `research/09-calibrations/`. The crank flag is the module's own (bit 7
//! of the byte given: EXIT Rdd, p06.md section 10; FTE1 R9b, fte1-start-and-pump-v4r.md section 3).
//! At 20 degC and below the car stands soaked at the temperature (ambient, coolant, oil and intake
//! air alike); above it the engine is hot in 20 degC air (a hot restart). The driver holds the key
//! in Start until the engine runs or 10 s pass, and the log runs for `secs` from the key.
//! An engine id runs the plant on that engine file in place of the ledger's link (an experiment:
//! a variant file, labelled in the note).
//!
//! Columns, one row per intake event (a port drawing its charge):
//! t s, port, rpm, mode (C crank, R run, O off), module crank flag, starter N*m, injected mg,
//! vapour mg (what burns of it, film outflow included), film mg after the draw (that port), air
//! mg, charge lambda, mixture efficiency (the plant's law), the cylinder's latest advance, its
//! spark efficiency on the torque map, best torque per gram (N*m/g of air per cycle), the burn
//! multiplier, combustion N*m and loss N*m (friction, pumping, accessories) of the latest step,
//! and the fuel the pulse-mass saturation has taken out of that port in all, mg (build B4).

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session};

/// The plant's mixture law (engine.rs `mixture_efficiency`), copied here for the log only.
fn mixture_efficiency(lam: f64) -> f64 {
    let peak = |l: f64| (1.0 - 1.2 * (l - 0.9).powi(2)).max(0.0);
    if (0.5..1.6).contains(&lam) {
        peak(lam)
    } else if (0.3..0.5).contains(&lam) {
        peak(0.5) * (lam - 0.3) / 0.2
    } else {
        0.0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let image = args.get(1).expect("image path under research/09-calibrations");
    let flag = u16::from_str_radix(args.get(2).expect("crank flag address").trim_start_matches("0x"), 16).unwrap();
    let temp: f64 = args.get(3).map_or(-7.0, |a| a.parse().unwrap());
    let secs: f64 = args.get(4).map_or(4.0, |a| a.parse().unwrap());
    let engine_id = args.get(5).cloned();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations");
    let rom = std::fs::read(dir.join(image)).expect("image");
    let reg = eec_emu::ledger::Registry::load_dir(&dir).expect("ledgers");
    let mut s = Session::with_registry(reg);
    let name = std::path::Path::new(image).file_name().unwrap().to_string_lossy().to_string();
    s.execute(Command::Load { path: name, image: rom, layout: None }).unwrap();
    if engine_id.is_some() {
        s.execute(Command::PlantFiles { engine: engine_id.clone(), vehicle: None }).unwrap();
    }
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    // A cold-soaked car: ambient and engine at the temperature, real-time warm-up. Above 20 degC a
    // hot restart: the engine at the temperature in 20 degC air.
    let text = format!("ambient {}\nwarmup 1\nengine-temp {temp}\nwait 0.3\n", temp.min(20.0));
    s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    {
        let e = s.engine().unwrap();
        let st = e.cfg.starter;
        eprintln!(
            "# {image} on {:?}: {temp} degC, starter {:?}, stall_rpm {}, inertia {:?}",
            engine_id.as_deref().unwrap_or("its ledger's engine"),
            st,
            e.cfg.stall_rpm,
            e.cfg.inertia
        );
        if let Some(f) = &e.cfg.fuel_film {
            let (v, tau, u) = f.at(temp, 250.0);
            eprintln!("# film at {temp} degC, 250 rpm: v {v:.3}, tau {tau:.2} s, u {u:.3}, saturation (gamma g, share acting) {:?}", f.saturation_at(temp));
        }
        if let Some(o) = &e.cfg.oil {
            eprintln!("# oil: ratio {:.2} at {temp} degC, start factor {:.2}", o.ratio(temp), o.start_ratio(temp));
        }
    }
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    println!("t_s\tport\trpm\tmode\tcrank\tstarter_nm\tinj_mg\tvap_mg\tfilm_mg\tair_mg\tlambda\tmix_eff\tadv\tspark_eff\ttpg_best\tburn_k\tcomb_nm\tloss_nm\tsat_lost_mg");
    let dt = 0.002;
    let mut last: Vec<(f64, f64, f64)> = Vec::new();
    let mut k = 0usize;
    let mut first_fire: Option<f64> = None;
    let mut speed_before_fire = Vec::new();
    while (k as f64) * dt < secs {
        k += 1;
        s.execute(Command::Run(RunLength::Seconds(dt))).unwrap();
        let t = k as f64 * dt;
        let crank = s.cpu().unwrap().bus.peek8(flag) & 0x80 != 0;
        let e = s.engine().unwrap();
        let rpm = e.state.rpm;
        let comb = e.combustion_nm();
        if first_fire.is_none() && comb > 0.0 {
            first_fire = Some(t);
        }
        if first_fire.is_none() {
            speed_before_fire.push(rpm);
        }
        let mode = match e.mode() {
            eec_emu::engine::EngineMode::Crank => 'C',
            eec_emu::engine::EngineMode::Run => 'R',
            eec_emu::engine::EngineMode::Off => 'O',
        };
        let starter = match e.cfg.starter {
            Some(st) if e.starter_engaged() => st.torque(rpm),
            _ => 0.0,
        };
        let loss = comb - e.state.torque_nm;
        let load = if rpm > 0.0 { e.state.cyl_air_kgh / 3.6 / (rpm / 120.0) / (eec_emu::cycle::TorqueMap::RHO_STD * e.cfg.geometry.displacement_l) } else { 0.0 };
        let burn_k = e.cfg.cold_burn.map_or(1.0, |c| c.k(e.state.ect_c, e.state.intake_c));
        let tmap = e.cfg.torque_map.as_deref();
        let mbt = tmap.map_or(f64::NAN, |m| m.mbt(rpm, load, burn_k));
        let tpg_best = tmap.map_or(e.cfg.torque_per_gram, |m| m.torque_per_gram(rpm, load, mbt, burn_k));
        let views: Vec<_> = e.port_views().collect();
        if last.len() != views.len() {
            last = views.iter().map(|p| (p.charge_g, p.charge_vapour_g, p.charge_air_g)).collect();
        }
        for (p, v) in views.iter().enumerate() {
            let now = (v.charge_g, v.charge_vapour_g, v.charge_air_g);
            if now == last[p] {
                continue;
            }
            last[p] = now;
            let lam = if v.charge_vapour_g > 0.0 { v.charge_air_g / (v.charge_vapour_g * e.cfg.stoich) } else { f64::INFINITY };
            let adv = e.firings().rev().find(|f| f.cylinder as usize == p + 1).map_or(f64::NAN, |f| f.advance_deg);
            let spark_eff = match tmap {
                Some(m) if tpg_best > 0.0 && adv.is_finite() => (m.torque_per_gram(rpm, load, adv, burn_k) / tpg_best).clamp(0.0, 1.0),
                _ => f64::NAN,
            };
            println!(
                "{t:.3}\t{p}\t{rpm:.0}\t{mode}\t{}\t{starter:.0}\t{:.1}\t{:.1}\t{:.0}\t{:.0}\t{lam:.2}\t{:.2}\t{adv:.1}\t{spark_eff:.2}\t{tpg_best:.1}\t{burn_k:.3}\t{comb:.1}\t{loss:.1}\t{:.0}",
                u8::from(crank),
                v.charge_g * 1e3,
                v.charge_vapour_g * 1e3,
                v.film_g * 1e3,
                v.charge_air_g * 1e3,
                mixture_efficiency(lam),
                v.saturation_lost_g * 1e3,
            );
        }
    }
    let e = s.engine().unwrap();
    let crank_speed = if speed_before_fire.len() > 50 { speed_before_fire[speed_before_fire.len() / 2..].iter().sum::<f64>() / (speed_before_fire.len() - speed_before_fire.len() / 2) as f64 } else { f64::NAN };
    eprintln!("# first combustion {first_fire:?} s; mean crank speed over the second half before it {crank_speed:.0} rpm; end: {:?} at {:.0} rpm, stalled {}", e.mode(), e.state.rpm, e.state.stalled);
}
