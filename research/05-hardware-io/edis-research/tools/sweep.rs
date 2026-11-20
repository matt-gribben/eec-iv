// For every EEC-IV image: run with PIP at P per rev, R rpm, S s; summarise HSO pin channels in the last second.
use eec_emu::{Bus, Cpu, identity};
use eec_emu::periph::STATES_PER_SECOND;
use std::collections::BTreeMap;

pub fn summarise(bus: Bus, pips: f64, rpm: f64, secs: f64) -> String {
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 50_000_000;
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
    let half = (period / 2.0).round() as u64;
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let mut t = STATES_PER_SECOND / 5;
    while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); t += 2 * half; }
    while cpu.states < end { cpu.step(); }
    let from = end - STATES_PER_SECOND;
    let npip = STATES_PER_SECOND as f64 / period;
    let mut by: BTreeMap<u8, Vec<(u64, bool)>> = BTreeMap::new();
    for e in &cpu.bus.periph.hso_log { if e.state >= from && e.cmd & 0xF < 10 { by.entry(e.cmd & 0xF).or_default().push((e.state, e.cmd & 0x10 != 0)); } }
    let mut out = Vec::new();
    for (ch, w) in &by {
        let mut hi = Vec::new(); let mut lo = Vec::new();
        let mut last: Option<(u64, bool)> = None;
        for e in w { match last { Some((t0, l0)) if l0 != e.1 => { if l0 { hi.push((e.0 - t0) / 5) } else { lo.push((e.0 - t0) / 5) } last = Some(*e); } None => last = Some(*e), _ => {} } }
        hi.sort(); lo.sort();
        let m = |v: &Vec<u64>| if v.is_empty() { "-".to_string() } else { format!("{}", v[v.len() / 2]) };
        out.push(format!("c{ch}:{:.2}/pip h{} l{}", w.len() as f64 / npip, m(&hi), m(&lo)));
    }
    out.join("  ")
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pips: f64 = a[1].parse().unwrap();
    let rpm: f64 = a[2].parse().unwrap();
    let secs: f64 = a[3].parse().unwrap();
    let imgs = edisscan::images();
    let res: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = imgs.into_iter().map(|(p, b)| s.spawn(move || {
            let sid = identity::identify(&b).key().to_string();
            (sid, p.clone(), summarise(b, pips, rpm, secs))
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (sid, p, r) in res { println!("{sid}\t{}\t{r}", p.trim_start_matches("eec-iv/")); }
}
