//! The naturally aspirated plant's pinned runs (boost plan B1, D2): a change to it shows here.
//! Since N1 (`docs/plans/na-breathing.md`) these engines breathe through their engine file's
//! `[induction]` intake, not the legacy divider the pins were first recorded on.
//!
//! Each naturally aspirated engine (A9L, ANY1, VET1; T4J1 left with B2, when its engine gained
//! the supercharger) runs 60 s (a warm start, idle, a throttle step on the dyno, a
//! tip-out, the dyno released) while the engine plant's state is hashed every 100 ms with the
//! inputs the module reads. The hashes were recorded on the tree before the boost build changed
//! the plant (B1's first commit) and are pinned: any change to the naturally aspirated path
//! changes them.
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, Session};

/// FNV-1a, 64 bit: a hash that does not depend on the standard library's version.
fn fnv(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h ^= *b as u64;
        *h = h.wrapping_mul(0x0100_0000_01b3);
    }
}

/// The run's hash for the image at `rel`, or `None` without the corpus.
fn run_hash(rel: &str) -> Option<u64> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: rel.rsplit('/').next().unwrap().into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let steps = ["ambient 20", "warmup 1", "engine-temp 88", "start", "wait 10", "hold 2500", "throttle 50", "wait 15", "throttle 0", "wait 10", "hold off", "wait 25"];
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let sample = |s: &Session, h: &mut u64| {
        let e = s.engine().expect("the engine plant");
        let p = &s.cpu().unwrap().bus.periph;
        // The fields `EngineState` had before the boost build, by name, so a field it adds
        // (the charged engines' induction state) does not move the hash.
        let st = &e.state;
        let fields = format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            st.rpm, st.ect_c, st.act_c, st.map_ratio, st.airflow_kgh, st.cyl_air_kgh, st.vbat, e.mode(), st.mode_s, st.thermostat, st.lambda, st.lambda_exh, st.ego_v, st.fuel_gps, st.ego_hot_s, st.mph, st.torque_nm, st.clutch, st.stalled, st.starter_overrun
        );
        fnv(h, format!("{fields}|{:?}|{:?}", p.ad_inputs, (0..8u8).map(|k| p.hsi_square_wave(k)).collect::<Vec<_>>()).as_bytes());
    };
    for line in steps {
        let wait: Option<f64> = line.strip_prefix("wait ").and_then(|x| x.parse().ok());
        match wait {
            Some(secs) => {
                for _ in 0..(secs * 10.0).round() as usize {
                    s.execute(Command::Routine { source: RoutineSource::Text("wait 0.1\n".into()), max_seconds: Some(5.0) }).unwrap();
                    sample(&s, &mut h);
                }
            }
            None => {
                s.execute(Command::Routine { source: RoutineSource::Text(format!("{line}\n")), max_seconds: Some(30.0) }).unwrap();
                sample(&s, &mut h);
            }
        }
    }
    Some(h)
}

#[test]
fn natural_breathing_is_pinned() {
    // Named (cold-start plant, changes 2-4 and torque per cylinder): every run moves. Fuel is
    // counted by opening into each cylinder's port and burns through a port film, the crank
    // follows the starter's torque line and is caught on combustion (no 200 rpm pin, no 0.8 s
    // assist), and each cylinder burns its own charge. Re-pinned with the Linux values (Docker,
    // rust:1.91, from 69cffbe; again from ae9b449 with the film held in engine cycles: was A9L
    // 0xa2df5114afcea5ec, ANY1 0xb30dd32074a4db6a, VET1 0x7de6666b7432f273); before that, A9L 0xcd866fb56dfa75b4, ANY1 0x138ba2ff5a4e834d, VET1
    // 0xcc3a2279c90217a4. Named (cold-start-fixes.md F1): the film is held in engine cycles only
    // from 1000 rpm up, in seconds below, and each run's crank and hot idle are below it; was
    // A9L 0x6602603bb356806c, ANY1 0xc73fba083057f2ee, VET1 0x24aff032aeaa7d2a (Linux, the same
    // values the Docker pin gave on this tree before F1).
    // Per-OS pins (ROADMAP build order 6): the plant's floating point goes through the platform's
    // libm, and macOS's rounds differently from Linux's, so each run has a Linux pin (the cloud
    // sessions' and Docker's) and a macOS pin, picked by `target_os`; other systems check the
    // Linux one. A macOS pin not yet recorded fails with the value to record, so a Mac re-pins
    // natively and a Linux build is needed only for the Linux pin. Pins: (run, Linux, macOS).
    let runs: [(&str, u64, Option<u64>); 3] = [
        // Named (N1, na-breathing.md): every run moves. The three engines breathe through the
        // intake of their engine file (throttle bore, idle valve and closed plate from the ROMs'
        // own flows, filter, pumping with the pressure-ratio term) and their idle valves pass by
        // `[plant] isc_flow`: idle manifold 27 to 29 kPa (22 to 25 before), near ambient on the
        // 50 % dyno step at 2500 rpm. Were A9L 0x495a7b69693eda4a, ANY1
        // 0xe2fa9af2212371c2, VET1 0x8e2c343aced9ecbd.
        // Named (RUTH R11, r11-plant-physics.md sections 2 and 3): every run moves. The coolant
        // warms by the first law over the engine into the engine file's own thermal lump (was 244
        // W per kg/h of air into 70 kJ/K for every engine), and the 5.0's rubbing friction is its
        // file's Chen-Flynn set (the 4.0 keeps the plant's line: its file has no `a`). Warm idle
        // air and fuel as before (A9L 19.3 kg/h, ANY1 18.8, VET1 18.9, lambda 1.00); the coolant
        // settles 3 to 4 degC higher. Were A9L 0x84cfcbdc72b07eb4, ANY1 0xc078fac657e1fd89, VET1
        // 0x0b0e101fde87f3f1.
        // macOS pins recorded 2026-11-30 (on `cam-reservation`, after the deep-dive audit's
        // batch A), natively on an Apple-silicon Mac. A9L and VET1 hash the same as at 04d771f1,
        // before batch A. ANY1 moved with batch A's HSI edge order (audit 1.8: generator and
        // scheduled edges in one instruction now reach the FIFO in time order; was
        // 0xe99221468353147c at 04d771f1, and reverting only `periph.rs` gives it back).
        // The Linux pins are stale and are not re-recorded here. They come from b8b73e50 and
        // predate the plant commits since then (5c9a4f05 closed-cycle torque and cold-oil
        // friction, 4d12320b the sourced starter and cold burn, a0e1efae the afterfire model)
        // and batch A. Docker `rust:1.91` today gives other values even at b8b73e50 (its base
        // image's libm has moved), so it cannot re-pin them. Re-record them in the Linux
        // environment the pins came from (the cloud sessions).
        // Named (2026-12-01, v8-friction.md): the 5.0's oil is 5W-30 (one Ford lists for the car), so
        // its friction below the 88 degC reference is a little lower and the warm-up run moves.
        // macOS was 0x405d_44de_3c53_ff88; the Linux pin stays stale, as above.
        ("GUFB/roms/A9L.bin", 0x8ba0bc79b33a0d64, Some(0xa0ec_c267_51f9_1357)),
        // Named (boost B3 follow-up, injector openings): ANY1's bank fire reads its pulses from
        // the pin's own edges since key-on, so the first slow crank cycle counts the key-on prime
        // pulse; 0.03-0.8 % more fuel in the first second, and the closed loop then follows its
        // own path (rpm within 0.06 % from idle on, λ within 11 % at matching instants, the same
        // stall at 36.2 s). Was 0x46af947efff538f3. A9L and VET1 keep their bits.
        // Named (EEC-V V4c): the EDIS recovery count is 3 (its source the fordscorpio page), so
        // each EDIS start leaves LOS two cylinder events later; ANY1 (was 0x9379b65f936ce4ad) and
        // VET1 (was 0x1dc6f97b5e7bdc10) are EDIS-6. A9L (TFI) keeps its bits.
        ("58665f2f/roms/ANY1.bin", 0xbc95e7d75a07909e, Some(0x676b_ff35_692b_eb2b)),
        ("50a1cbf8/roms/VET1.BIN", 0xa8954ac0439f79d7, Some(0x9d9b_c185_977d_2559)),
    ];
    let mut got = Vec::new();
    for (rel, linux, macos) in runs {
        let Some(h) = run_hash(rel) else { return };
        eprintln!("{rel}: {h:#018x}");
        got.push((rel, h, if cfg!(target_os = "macos") { macos } else { Some(linux) }));
    }
    let unpinned: Vec<String> = got.iter().filter(|g| g.2.is_none()).map(|(rel, h, _)| format!("{rel}: {h:#018x}")).collect();
    assert!(unpinned.is_empty(), "no pin recorded for this system ({}); record these values beside the Linux ones:\n{}", std::env::consts::OS, unpinned.join("\n"));
    for (rel, h, want) in got {
        assert_eq!(Some(h), want, "{rel}: the naturally aspirated plant changed");
    }
}
