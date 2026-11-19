// Run one image with a PIP square wave on HSI0 and summarise HSO pin activity.
// usage: pipsim <path> [pips_per_rev=2] [rpm=1500] [seconds=4] [poke=ADDR:VAL ...] [ad=CH:VAL ...] [regs] [trace=CH]
use eec_emu::{Bus, Cpu};
use eec_emu::periph::STATES_PER_SECOND;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = &a[1];
    let pips: f64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let rpm: f64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1500.0);
    let secs: f64 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(4.0);
    let p = if path.starts_with('/') { path.clone() } else { format!("{}/{}", edisscan::ROOT, path) };
    let mut rom = std::fs::read(&p).unwrap();
    let mut ad = [0x200u16; 16];
    let mut regs = false;
    let mut trace: Option<u8> = None;
    let mut peeks: Vec<u16> = Vec::new();
    let mut watches: Vec<(u16, u16, Vec<u16>)> = Vec::new();
    for x in &a[5.min(a.len())..] {
        if let Some(v) = x.strip_prefix("poke=") {
            let (ad_, val) = v.split_once(':').unwrap();
            let addr = usize::from_str_radix(ad_, 16).unwrap();
            let val = u8::from_str_radix(val, 16).unwrap();
            println!("poke {addr:04x}: {:02x} -> {val:02x}", rom[addr - 0x2000]);
            rom[addr - 0x2000] = val;
        } else if let Some(v) = x.strip_prefix("ad=") {
            let (c, val) = v.split_once(':').unwrap();
            ad[c.parse::<usize>().unwrap()] = u16::from_str_radix(val, 16).unwrap();
        } else if x == "regs" { regs = true; } else if x == "rising" {}
        else if let Some(v) = x.strip_prefix("watch=") { let (a, r) = v.split_once(':').unwrap(); watches.push((u16::from_str_radix(a, 16).unwrap(), u16::from_str_radix(r, 16).unwrap(), Vec::new())); }
        else if let Some(v) = x.strip_prefix("peek=") { peeks.push(u16::from_str_radix(v, 16).unwrap()); }
        else if let Some(v) = x.strip_prefix("trace=") { trace = Some(v.parse().unwrap()); }
    }
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 50_000_000;
    cpu.bus.periph.ad_inputs = ad;
    if a.iter().any(|x| x == "rising") { cpu.bus.periph.hsi_irq_rising_only = true; }
    let start = (0.2 * STATES_PER_SECOND as f64) as u64;
    let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
    let half = (period / 2.0).round() as u64;
    // PIP edges scheduled explicitly so we know their times
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let mut rises = Vec::new();
    let mut t = start;
    while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); rises.push(t); t += 2 * half; }
    while cpu.states < end { for w in watches.iter_mut() { if cpu.pc == w.0 { let v = cpu.bus.peek16(w.1); w.2.push(v); } } cpu.step(); }
    for w in &watches { let n = w.2.len(); let t: Vec<String> = w.2[n.saturating_sub(4)..].iter().map(|v| format!("{v}")).collect(); println!("watch pc {:04x} R{:02x}: hits {n}, last {:?}", w.0, w.1, t); }
    if regs {
        let r: Vec<String> = (0x60..0x100).step_by(2).map(|x| format!("R{x:02x}={:04x}", cpu.bus.peek16(x))).collect();
        println!("{}", r.join(" "));
    }
    for a in &peeks { let w = cpu.bus.peek16(*a); println!("peek [{a:04x}] = {w:04x} ({w}, signed {})", w as i16); }
    // analyse last 1 s
    let from = end - STATES_PER_SECOND;
    let n_pips = rises.iter().filter(|&&r| r >= from).count();
    println!("{path} pips/rev={pips} rpm={rpm} period={:.0}us  pips in window={n_pips}  hso fired {}  log {}", period / 5.0, cpu.bus.periph.hso_fired, cpu.bus.periph.hso_log.len());
    let mut by: BTreeMap<u8, Vec<(u64, bool, u8)>> = BTreeMap::new();
    for e in &cpu.bus.periph.hso_log { by.entry(e.cmd & 0xF).or_default().push((e.state, e.cmd & 0x10 != 0, e.cmd)); }
    for (ch, ev) in &by {
        let w: Vec<_> = ev.iter().filter(|e| e.0 >= from).collect();
        let sets = w.iter().filter(|e| e.1).count();
        let clrs = w.len() - sets;
        // pulse widths: high = set->next clear, low = clear->next set (only transitions)
        let mut hi = Vec::new(); let mut lo = Vec::new();
        let mut last: Option<(u64, bool)> = None;
        for e in &w { if let Some((t0, l0)) = last { if l0 != e.1 { if l0 { hi.push((e.0 - t0) as f64 / 5.0) } else { lo.push((e.0 - t0) as f64 / 5.0) } last = Some((e.0, e.1)); } } else { last = Some((e.0, e.1)); } }
        let st = |v: &mut Vec<f64>| -> String { if v.is_empty() { return "-".into(); } v.sort_by(|a, b| a.partial_cmp(b).unwrap()); format!("n={} min={:.0} med={:.0} max={:.0}", v.len(), v[0], v[v.len() / 2], v[v.len() - 1]) };
        let cmds: std::collections::BTreeSet<String> = w.iter().map(|e| format!("{:02x}", e.2)).collect();
        println!("  ch{ch:x}: events {} (set {sets} clr {clrs}) cmds {:?} | high us {} | low us {}", w.len(), cmds, st(&mut hi), st(&mut lo));
    }
    if let Some(ch) = trace {
        // print edges relative to preceding PIP rise for the last few PIPs
        let tail: Vec<_> = by.get(&ch).map(|v| v.iter().filter(|e| e.0 >= end - (6.0 * period) as u64).cloned().collect()).unwrap_or_default();
        for (s, l, c) in tail {
            let r = rises.iter().rev().find(|&&r| r <= s).copied().unwrap_or(0);
            println!("    t={s} cmd {c:02x} {} +{:.0}us after PIP rise ({:.1}% of period)", if l {"SET"} else {"CLR"}, (s - r) as f64 / 5.0, (s - r) as f64 / period * 100.0);
        }
    }
}
