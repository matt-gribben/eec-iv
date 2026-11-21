//! For every EEC-IV image: run from reset with a PIP square wave and report
//! - the interval, in master-timer ticks, between successive events on each HSO software
//!   channel (0xA-0xF); a 1 ms background tick of 0x1A1/0x14D/0x1F4 ticks means a
//!   2.4/3.0/2.0 us timer (15/12/18 MHz crystal, tick = 36 / f_xtal);
//! - the HSO pin channels (0-9): set/clear counts and the median timer interval between sets;
//! - the LSO (SFR 0x02) bits that change and their final value, and the BIDI (0x03) byte;
//! - writes into program space (0x2000-0xFFFF), which the bus counts and drops.
//! Usage: demand <pips_per_rev> <rpm> <seconds> [path-filter]
use eec_emu::{identity, Cpu, Bus};
use eec_emu::periph::STATES_PER_SECOND;
use std::collections::BTreeMap;

fn run(bus: Bus, pips: f64, rpm: f64, secs: f64) -> String {
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 20_000_000;
    cpu.bus.periph.lso_log_limit = 2_000_000;
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    if pips > 0.0 {
        let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
        let half = (period / 2.0).round() as u64;
        let mut t = STATES_PER_SECOND / 5;
        while t < end {
            cpu.bus.periph.schedule_hsi_edge(t, 0, true);
            cpu.bus.periph.schedule_hsi_edge(t + half, 0, false);
            t += 2 * half;
        }
    }
    while cpu.states < end { cpu.step(); }
    let from = end / 2;
    // Software channels: median timer delta between successive events.
    let mut sw: BTreeMap<u8, Vec<u16>> = BTreeMap::new();
    let mut pins: BTreeMap<u8, (u64, u64)> = BTreeMap::new();
    let mut last: BTreeMap<u8, u16> = BTreeMap::new();
    let mut set_last: BTreeMap<u8, u16> = BTreeMap::new();
    let mut set_dt: BTreeMap<u8, Vec<u16>> = BTreeMap::new();
    for e in &cpu.bus.periph.hso_log {
        if e.state < from { continue; }
        let ch = e.cmd & 0xF;
        if ch >= 10 {
            if let Some(p) = last.insert(ch, e.time) { sw.entry(ch).or_default().push(e.time.wrapping_sub(p)); }
        } else {
            let r = pins.entry(ch).or_default();
            if e.cmd & 0x10 != 0 {
                r.0 += 1;
                if let Some(p) = set_last.insert(ch, e.time) { set_dt.entry(ch).or_default().push(e.time.wrapping_sub(p)); }
            } else { r.1 += 1 }
        }
    }
    let mut out = Vec::new();
    let sws: Vec<String> = sw.iter().map(|(ch, v)| {
        let mut v = v.clone(); v.sort();
        format!("{ch:X}:{:#x}x{}", v[v.len() / 2], v.len())
    }).collect();
    out.push(format!("sw[{}]", sws.join(" ")));
    let ps: Vec<String> = pins.iter().map(|(ch, (s, c))| {
        let per = set_dt.get(ch).map(|v| { let mut v = v.clone(); v.sort(); format!("@{:#x}", v[v.len() / 2]) }).unwrap_or_default();
        format!("{ch}:{s}/{c}{per}")
    }).collect();
    out.push(format!("pins[{}]", ps.join(" ")));
    let mut changed = 0u8; let mut prev: Option<u8> = None;
    for c in &cpu.bus.periph.lso_log { if c.state < from { prev = Some(c.value); continue; }
        if let Some(p) = prev { changed |= p ^ c.value; } prev = Some(c.value); }
    out.push(format!("lso_toggled={changed:#04x} lso_final={:#04x} bidi={:#04x} wd_kicks={}",
        cpu.bus.periph.lso, cpu.bus.periph.bidir_out, cpu.bus.periph.watchdog_kicks));
    out.push(format!("rom_writes={} last={:?}", cpu.bus.stats.rom_writes,
        cpu.bus.stats.last_rom_write.map(|(a, v)| format!("{a:04x}={v:02x}"))));
    out.join("\t")
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pips: f64 = a[1].parse().unwrap();
    let rpm: f64 = a[2].parse().unwrap();
    let secs: f64 = a[3].parse().unwrap();
    let filter = a.get(4).map(|s| s.as_str());
    let imgs = boardscan::images(filter);
    let res: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = imgs.into_iter().map(|(p, b)| s.spawn(move || {
            let sid = identity::identify(&b).key().to_string();
            (sid, p.clone(), run(b, pips, rpm, secs))
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (sid, p, r) in res { println!("{sid}\t{}\t{r}", p.trim_start_matches("eec-iv/")); }
}
