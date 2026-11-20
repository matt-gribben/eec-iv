// For every image: find the RPM constant table (hi words of K for 4/6/8 cyl), the instructions that index it,
// and the index value used at run time (0->4cyl, 2->6cyl, 4->8cyl).
use eec_emu::{Cpu, identity};
use eec_emu::periph::STATES_PER_SECOND;
fn find(d: &[u8], p: &[u8]) -> Option<usize> { d.windows(p.len()).position(|w| w == p) }
fn main() {
    let imgs = edisscan::images();
    let res: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = imgs.into_iter().map(|(path, bus)| s.spawn(move || {
            let sid = identity::identify(&bus).key().to_string();
            let rom: Vec<u8> = (0x2000u32..0x10000).map(|a| bus.peek8(a as u16)).collect();
            let tabs = [hex("fa02fc017d01"), hex("93036202c901")];
            let mut hi = None;
            for (k, t) in tabs.iter().enumerate() { if let Some(i) = find(&rom, t) { hi = Some((i as u16 + 0x2000, k)); } }
            let Some((hi, k)) = hi else { return format!("{sid}\t{path}\tno table"); };
            let lo = hi + 6;
            let map = identity::code_map(&bus);
            let mut sites = Vec::new();
            for a in map.starts() {
                let ins = eec_emu::decode(a, |x| bus.peek8(x));
                let o = ins.operands();
                for t in [hi, lo] { for d in [t, t.wrapping_sub(4)] {
                    let pat = format!("+{:x}]", d);
                    if o.contains(&pat) { let r = o.split('[').nth(1).unwrap().split('+').next().unwrap().trim_start_matches('R'); sites.push((a, u8::from_str_radix(r, 16).unwrap(), d)); }
                }}
            }
            let mut cpu = Cpu::new(bus);
            cpu.bus.periph.ad_inputs = [0x200; 16];
            let half = (STATES_PER_SECOND as f64 * 60.0 / (1500.0 * 2.0) / 2.0) as u64;
            let end = 2 * STATES_PER_SECOND;
            let mut t = STATES_PER_SECOND / 5;
            while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); t += 2 * half; }
            let mut seen = std::collections::BTreeSet::new();
            while cpu.states < end {
                for &(a, r, d) in &sites { if cpu.pc == a { seen.insert((a, d, cpu.bus.peek16(r as u16))); } }
                cpu.step();
            }
            let sv: Vec<String> = seen.iter().map(|(a, d, v)| format!("{a:04x}[+{d:04x}]idx={v}")).collect();
            format!("{sid}\t{path}\ttable@{hi:04x}{}\tsites {:?}\trun {}", if k == 1 {" (x1.2 clock)"} else {""}, sites.iter().map(|s| format!("{:04x}", s.0)).collect::<Vec<_>>(), sv.join(" "))
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for r in res { println!("{}", r.replace("eec-iv/", "")); }
}
fn hex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
