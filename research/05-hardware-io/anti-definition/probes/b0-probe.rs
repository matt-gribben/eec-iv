//! B0 scratch probe (not committed).
mod common;
use eec_emu::session::{Command, PlantKind, RunLength, Session};

fn anti() -> Session {
    let rom = common::required("GHAJ0/roms/ANTI.bin").unwrap();
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "ANTI.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::None)).unwrap();
    s
}
fn ad(s: &mut Session, ch: u8, c: u16) { s.execute(Command::SetAd { channel: ch, counts: c }).unwrap(); }
fn wave(s: &mut Session, pin: u8, hz: f64) { s.execute(Command::SetHsiWave { pin, hz }).unwrap(); }
fn rpm(s: &mut Session, r: f64) { s.execute(Command::SetPipRpm { rpm: r, pips_per_rev: Some(2) }).unwrap(); }
fn run(s: &mut Session, secs: f64) { s.execute(Command::Run(RunLength::Seconds(secs))).unwrap(); }
fn w(s: &Session, a: u16) -> u16 { s.cpu().unwrap().bus.peek16(a) }
fn b(s: &Session, a: u16) -> u8 { s.cpu().unwrap().bus.peek8(a) }
fn now_s(s: &Session) -> f64 { let c = s.cpu().unwrap(); c.bus.periph.states as f64 / c.bus.periph.states_per_second as f64 }

/// Step the CPU for `secs`, calling `f` before each instruction with its pc.
fn step(s: &mut Session, secs: f64, mut f: impl FnMut(u16, &eec_emu::cpu::Cpu)) {
    let c = s.cpu_mut().unwrap();
    let end = c.bus.periph.states + (secs * c.bus.periph.states_per_second as f64) as u64;
    while c.bus.periph.states < end {
        f(c.pc, c);
        c.step();
    }
}

/// trace-4's setup: key on 6 s with HSI2 154 Hz, idle, then WOT 4500 rpm with VSS 150 Hz.
fn wot(s: &mut Session, hz2: f64) {
    wave(s, 2, 154.0);
    for (ch, c) in [(1, 512), (2, 700), (8, 130), (9, 560), (7, 180), (6, 130), (11, 200)] { ad(s, ch, c); }
    rpm(s, 0.0);
    wave(s, 2, 0.0);
    s.execute(Command::Reset).unwrap();
    run(s, 0.012);
    wave(s, 2, 154.0);
    run(s, 6.0);
    eprintln!("012A key-on 6s: {}", w(s, 0x012A));
    rpm(s, 900.0);
    run(s, 2.5);
    eprintln!("012A idle 2.5s: {}", w(s, 0x012A));
    run(s, 2.5);
    eprintln!("012A idle 5s: {}", w(s, 0x012A));
    ad(s, 7, 920);
    ad(s, 6, 450);
    run(s, 2.0);
    eprintln!("012A after TP 2s: {}", w(s, 0x012A));
    rpm(s, 4500.0);
    wave(s, 5, 150.0);
    ad(s, 6, 850);
    wave(s, 2, hz2);
}

#[test]
fn b0_items() {
    if common::required("GHAJ0/roms/ANTI.bin").is_none() { return; }
    // Item 1 and 4: loop rate, pass counts, chain per pass.
    let mut s = anti();
    wot(&mut s, 200.0);
    run(&mut s, 3.0);
    let (mut n7915, mut n2e0e, mut n3f15) = (0u64, 0u64, 0u64);
    let mut i_changes: Vec<i32> = Vec::new();
    let mut last_i = w(&s, 0x02E2) as i16;
    let t0 = now_s(&s);
    step(&mut s, 4.0, |pc, c| {
        match pc { 0x7915 => n7915 += 1, 0x2E0E => n2e0e += 1, 0x3F15 => n3f15 += 1, _ => {} }
        let i = c.bus.peek16(0x02E2) as i16;
        if i != last_i { i_changes.push(i as i32 - last_i as i32); last_i = i; }
    });
    let dt = now_s(&s) - t0;
    eprintln!("ITEM1 dt={dt:.3}s 0x7915 entries={n7915} ({:.2}/s) 0x2E0E={n2e0e} ({:.2}/s) 0x3F15={n3f15} per 2E0E={:.3}", n7915 as f64 / dt, n2e0e as f64 / dt, n3f15 as f64 / n2e0e.max(1) as f64);
    eprintln!("ITEM1 I changes n={} first {:?} | 02E6={} 02E4={} 02F0={} 02E0={} 02DC={} Reb={:08b} 0260={}", i_changes.len(), &i_changes[..i_changes.len().min(12)], w(&s, 0x02E6) as i16, w(&s, 0x02E4), w(&s, 0x02F0), w(&s, 0x02E0), w(&s, 0x02DC), b(&s, 0xEB), w(&s, 0x0260));
    // Item 2: overboost to cut at 236 Hz: a timeline per self-test pass.
    let mut s = anti();
    wot(&mut s, 200.0);
    run(&mut s, 3.0);
    wave(&mut s, 2, 236.0);
    let t0 = now_s(&s);
    let mut rows = Vec::new();
    let mut last_reb = 0u8;
    let mut last_c = 0u8;
    step(&mut s, 12.0, |pc, c| {
        let t = c.bus.periph.states as f64 / c.bus.periph.states_per_second as f64 - t0;
        let reb = c.bus.peek8(0xEB);
        if pc == 0x2BA1 && rows.len() < 400 && !rows.iter().any(|r: &String| r.contains("2BA1")) { rows.push(format!("{t:7.4} 2BA1 sets R2c.3: Re8={:08b} R2a={:08b} rpm4={} vss? 02DC={}", c.bus.peek8(0xe8), c.bus.peek8(0x2a), c.bus.peek16(0xa4), c.bus.peek16(0x02DC))); }
        if pc == 0x4130 && c.bus.peek8(0x14) == 0x43 && t > 4.3 && rows.len() < 400 { rows.push(format!("{t:7.4} helper 0x43: R2c={:08b} R30={} R42={} R32={} Re8={:08b}", c.bus.peek8(0x2c), c.bus.peek8(0x30), c.bus.peek8(0x42), c.bus.peek8(0x32), c.bus.peek8(0xe8))); }
        let key = (reb & 0x48, c.bus.peek8(0x01BF));
        if key != (last_reb & 0x48, last_c) || (pc == 0x7915 && (t * 2.0).fract() < 0.013) {
            last_c = key.1;
            if rows.len() < 400 { rows.push(format!("{t:7.4} {} Reb={reb:08b} 01BF={} 02F0={} 02E4={} d={} 02DC={}", if pc == 0x2E0E { "pass" } else { "Reb " }, c.bus.peek8(0x01BF), c.bus.peek16(0x02F0), c.bus.peek16(0x02E4), c.bus.peek16(0x02E6) as i16, c.bus.peek16(0x02DC))); }
            last_reb = reb;
        }
    });
    for r in rows.iter().take(90) { eprintln!("ITEM2 {r}"); }

}

fn hso6(s: &Session, secs: f64) -> (u64, f64, bool) {
    // edges in the last `secs` and the high share, from the edge ring.
    let c = s.cpu().unwrap();
    let r = &c.bus.periph.hso_edges[6];
    let now = c.bus.periph.states;
    let from = now - (secs * c.bus.periph.states_per_second as f64) as u64;
    let (hi, _) = r.high_between(from, now);
    let edges = r.iter().filter(|e| e.state > from).count() as u64;
    (edges, hi as f64 / (now - from) as f64, c.bus.periph.hso_pins & (1 << 6) != 0)
}

#[test]
fn b0_items_2() {
    if common::required("GHAJ0/roms/ANTI.bin").is_none() { return; }
    // Item 3: fixed duty pokes and the duty extremes.
    for d in [1u16, 0x4000, 0x7FFF, 0x8000] {
        let mut s = anti();
        s.execute(Command::PokeCal { addr: eec_emu::addr::Addr::plain(0xD448), bytes: d.to_le_bytes().to_vec() }).unwrap();
        wot(&mut s, 200.0);
        run(&mut s, 3.0);
        let (e, share, lvl) = hso6(&s, 0.4);
        let (mut n, mut cmds) = (0u64, std::collections::BTreeMap::new());
        step(&mut s, 1.0, |pc, c| { if pc == 0x7915 { n += 1; } let _ = c; });
        let c = s.cpu().unwrap();
        for ev in c.bus.periph.hso_log.iter().rev().take(200) { *cmds.entry(ev.cmd).or_insert(0) += 1; }
        eprintln!("ITEM3 fixed {d:#06x}: 02E0={:#06x} HSO6 edges/0.4s={e} high={share:.4} level={lvl} 0x7915/s={n} recent cmds {:x?}", w(&s, 0x02E0), cmds);
    }
    // Duty 0 by the loop-off path (MAP fault: HSI2 stopped) and 0x8000 by saturation (HSI2 low: underboost).
    for (name, hz) in [("loop-off (HSI2 off)", 0.0), ("underboost (HSI2 120 Hz)", 120.0)] {
        let mut s = anti();
        wot(&mut s, 200.0);
        run(&mut s, 3.0);
        wave(&mut s, 2, hz);
        run(&mut s, 2.0);
        let (e, share, lvl) = hso6(&s, 0.4);
        let mut n = 0u64;
        step(&mut s, 1.0, |pc, _| { if pc == 0x7915 { n += 1; } });
        eprintln!("ITEM3 {name}: 02E0={:#06x} Rdc={:08b} Reb={:08b} HSO6 edges/0.4s={e} high={share:.4} level={lvl} 0x7915/s={n}", w(&s, 0x02E0), b(&s, 0xDC), b(&s, 0xEB));
    }
    // Item 5: no HSI2 edges at all, BP poked to 239 before the start.
    for poke in [false, true] {
        let mut s = anti();
        for (ch, c) in [(1, 512), (2, 700), (8, 130), (9, 560), (7, 180), (6, 130), (11, 200)] { ad(&mut s, ch, c); }
        rpm(&mut s, 0.0);
        wave(&mut s, 2, 0.0);
        s.execute(Command::Reset).unwrap();
        run(&mut s, 6.0);
        if poke { s.execute(Command::WriteRam { addr: 0x0757, bytes: vec![239] }).unwrap(); }
        let bp = (w(&s, 0x0756), b(&s, 0x0757));
        rpm(&mut s, 250.0);
        run(&mut s, 1.0);
        rpm(&mut s, 900.0);
        let before = s.cpu().unwrap().bus.periph.hso_records[0].sets;
        run(&mut s, 3.0);
        let after = s.cpu().unwrap().bus.periph.hso_records[0].sets;
        eprintln!("ITEM5 poke={poke}: BP before crank 0756={} 0757={} -> HSO0 pulses in 3 s at 900 rpm: {} ; Rdc={:08b} 0757 now={}", bp.0, bp.1, after - before, b(&s, 0xDC), b(&s, 0x0757));
    }
    // Item 6: ECT and ACT bytes against the ledger's thermistor curve.
    let lib = common::library();
    let l = lib.by_key("v3-39262206ff495d80".parse().unwrap()).or_else(|| lib.ledgers.iter().find(|l| l.strategy == "GHAJ0")).expect("ANTI ledger");
    let e = l.profile.engine.as_ref().unwrap();
    for tf in [32.0f64, 68.0, 104.0, 140.0, 176.0, 194.0, 212.0, 230.0, 248.0] {
        let counts = e.thermistor_counts(tf);
        let mut s = anti();
        for (ch, c) in [(1, 512), (2, 700), (8, counts), (9, counts), (7, 180), (6, 130), (11, 200)] { ad(&mut s, ch, c); }
        wave(&mut s, 2, 154.0);
        run(&mut s, 3.0);
        eprintln!("ITEM6 {tf:5.1} F counts {counts}: Ra7={} Ra8={} (as signed {} {})", b(&s, 0xA7), b(&s, 0xA8), b(&s, 0xA7) as i8, b(&s, 0xA8) as i8);
    }
    // Item 8: load 0x031C against A/D 6 and rpm.
    for r in [1500.0, 3000.0, 4500.0] {
        let mut row = Vec::new();
        for maf in [200u16, 400, 600, 800, 900, 1000, 1023] {
            let mut s = anti();
            wot(&mut s, 200.0);
            rpm(&mut s, r);
            ad(&mut s, 6, maf);
            run(&mut s, 1.5);
            row.push(format!("{maf}:{}/{}", w(&s, 0x031C), w(&s, 0x035A)));
        }
        eprintln!("ITEM8 load at {r} rpm (ad6:0x031C/0x035A) {}", row.join(" "));
    }
}

fn hz_for_kpa(kpa: f64) -> f64 {
    let t = [(114.89, 17.0), (132.86, 58.0), (147.25, 88.0), (155.93, 105.0), (166.84, 125.0), (181.50, 150.0), (197.59, 175.0), (215.72, 200.0), (237.50, 225.0), (255.0, 284.5)];
    for k in 1..t.len() {
        if kpa <= t[k].1 { let (a, b) = (t[k - 1], t[k]); return a.0 + (kpa - a.1) / (b.1 - a.1) * (b.0 - a.0); }
    }
    255.0
}
fn kpa_of_loop(x: u16) -> f64 { (x as f64 + 1211.0) / 897.55 * 3.38639 }

#[test]
fn b0_item_8() {
    if common::required("GHAJ0/roms/ANTI.bin").is_none() { return; }
    let lib = common::library();
    let l = lib.ledgers.iter().find(|l| l.strategy == "GHAJ0").expect("ANTI ledger");
    let e = l.profile.engine.as_ref().unwrap();
    let kgh = |counts: u16| { let (mut lo, mut hi) = (0.0f64, 20000.0f64); for _ in 0..60 { let m = (lo + hi) / 2.0; if e.maf_counts(m) < counts { lo = m } else { hi = m } } lo * 0.3168 };
    for (r, c, load) in [(3000.0, 400u16, 14890u16), (4500.0, 400, 9925), (3000.0, 600, 34607), (4500.0, 600, 23058), (4500.0, 800, 46564), (1500.0, 200, 9715), (3000.0, 200, 4849)] {
        let f = kgh(c);
        let g_per_intake = f * 1000.0 / 3600.0 / (r / 60.0 * 2.0); // 4 cylinders, 2 intakes per rev
        eprintln!("ITEM8 scale {r} rpm ad6 {c}: {f:.1} kg/h, {g_per_intake:.4} g per intake, load {load} -> {:.4} g per 32768", g_per_intake * 32768.0 / load as f64);
    }
    for r in [4500.0, 3500.0] {
        for maf in [850u16, 1023] {
            let mut s = anti();
            wot(&mut s, 200.0);
            rpm(&mut s, r);
            ad(&mut s, 6, maf);
            run(&mut s, 8.0); // past the early target and past R2c.3's 6.1 s
            let tgt = kpa_of_loop(w(&s, 0x02E4));
            wave(&mut s, 2, hz_for_kpa(tgt));
            run(&mut s, 2.0);
            let tgt = kpa_of_loop(w(&s, 0x02E4));
            let hz = hz_for_kpa(tgt + 40.0);
            wave(&mut s, 2, hz);
            let t0 = now_s(&s);
            let mut ev: Vec<String> = Vec::new();
            let mut last = (0u8, 0u8, 0u8, 0u8);
            step(&mut s, 3.0, |_, c| {
                let k = (c.bus.peek8(0xEB) & 0x48, c.bus.peek8(0x92) & 0x80, c.bus.peek8(0xDC) & 0x0C, c.bus.peek8(0xE1) & 0x08);
                if k != last { ev.push(format!("{:.3}s Reb.3/6={:02x} R92.7={:02x} Rdc.2/3={:02x} Re1.3={:02x} 02E0={:#06x} 031C={}", c.bus.periph.states as f64 / c.bus.periph.states_per_second as f64 - t0, k.0, k.1, k.2, k.3, c.bus.peek16(0x02E0), c.bus.peek16(0x031C))); last = k; }
            });
            eprintln!("ITEM8 order {r} rpm ad6 {maf}: target {tgt:.1} kPa, HSI2 {hz:.1} Hz (target+40); load before {}: {}", w(&s, 0x031C), ev.join(" | "));
        }
    }
}

fn t4j1() -> Session {
    let rom = common::required("CZAW0-e708e5b1/roms/T4J1.BIN").unwrap();
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "T4J1.BIN".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.cpu_mut().unwrap().bus.periph.lso_log_limit = 5_000_000;
    s
}

#[test]
fn b0_t4j1() {
    if common::required("CZAW0-e708e5b1/roms/T4J1.BIN").is_none() { return; }
    use eec_emu::session::RoutineSource;
    for r in ["koer", "highway", "city-drive", "dyno-sweep", "stall", "wot-pull"] {
        let text = std::fs::read_to_string(format!("routines/{r}.routine")).unwrap();
        // Expand `repeat N ... end`.
        let mut lines: Vec<String> = Vec::new();
        let mut block: Option<(usize, Vec<String>)> = None;
        for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(n) = l.strip_prefix("repeat ") { block = Some((n.parse().unwrap(), Vec::new())); continue; }
            if l == "end" { let (n, b) = block.take().unwrap(); for _ in 0..n { lines.extend(b.iter().cloned()); } continue; }
            if l.starts_with("name") || l.starts_with("about") || l.starts_with("expect") || l.starts_with("log") { continue; }
            match &mut block { Some((_, b)) => b.push(l.to_string()), None => lines.push(l.to_string()) }
        }
        let mut s = t4j1();
        let mut t = 0.0f64;
        let (mut on, mut iv, mut since) = (false, Vec::new(), (0.0, 0u16, 0u16));
        let mut sample = |s: &Session, t: f64, iv: &mut Vec<String>, on: &mut bool, since: &mut (f64, u16, u16)| {
            let b4 = b(s, 0x46) & 0x10 != 0;
            if b4 != *on {
                if b4 { *since = (t, w(s, 0x9A), w(s, 0x037C)); } else { iv.push(format!("{:.1}-{t:.1}s (on with R9A {} air {})", since.0, since.1, since.2)); }
                *on = b4;
            }
        };
        for l in &lines {
            let secs: Option<f64> = l.strip_prefix("wait ").and_then(|x| x.parse().ok());
            match secs {
                Some(x) => { let n = (x / 0.1).round() as usize; for _ in 0..n { s.execute(Command::Routine { source: RoutineSource::Text("wait 0.1\n".into()), max_seconds: Some(5.0) }).unwrap(); t += 0.1; sample(&s, t, &mut iv, &mut on, &mut since); } }
                None => { let t0 = s.cpu().unwrap().bus.periph.states; s.execute(Command::Routine { source: RoutineSource::Text(format!("{l}\n")), max_seconds: Some(120.0) }).unwrap(); let c = s.cpu().unwrap(); t += (c.bus.periph.states - t0) as f64 / c.bus.periph.states_per_second as f64; sample(&s, t, &mut iv, &mut on, &mut since); }
            }
        }
        if on { iv.push(format!("{:.1}-end (on with R9A {} air {})", since.0, since.1, since.2)); }
        eprintln!("ITEM7 {r}: LSO4 on: {}", if iv.is_empty() { "never".into() } else { iv.join(", ") });
    }
    // Item 9: 0x05C8 against row 9 of 0xDC5C at 2000, 3000, 4000 rpm, hot, WOT, dyno hold.
    let row9 = [111u16, 125, 133, 143, 152, 160, 165, 179, 179, 175];
    for (rpm, col) in [(2000.0, 6usize), (3000.0, 7), (4000.0, 8)] {
        let mut s = t4j1();
        let text = format!("ambient {}\nwarmup 1\nengine-temp 93\n", std::env::var("AMB").unwrap_or("38".into())) + &format!("hold {rpm}\nstart\nwait 3\nthrottle 100\nwait 6\n");
        s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(60.0) }).unwrap();
        let st = s.execute(Command::Engine(Default::default())).unwrap();
        let num = |k: &str| st.get(k).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
        let (r5c8, r37e) = (w(&s, 0x05C8), w(&s, 0x037E));
        eprintln!("ITEM9b R46={:08b} R9A={} 037C={} E718={} E71A={} E71C={} lso={:08b}", b(&s, 0x46), w(&s, 0x9A), w(&s, 0x037C), s.cpu().unwrap().bus.peek8(0xE718), s.cpu().unwrap().bus.peek16(0xE71A), s.cpu().unwrap().bus.peek16(0xE71C), s.cpu().unwrap().bus.periph.lso);
        eprintln!("ITEM9 {rpm} rpm: 0x05C8={r5c8} cell={} cell*112*0.9={:.0} ratio={:.4}; 0x037E={r37e} (Load {:.3}); ACT {:.1} C ECT {:.1} C; R? BP byte 0x? ", row9[col], row9[col] as f64 * 112.0 * 0.9, r5c8 as f64 / (row9[col] as f64 * 112.0 * 0.9), r37e as f64 / 7169.0 * 1.0, num("act_c"), num("ect_c"));
    }
}
