// Headless run of one image with a scripted plant, for tracing a strategy's I/O and RAM.
// usage: any1run <image> <secs> [opts...]
//   pips=N              PIP pulses per revolution (default 3)
//   rpm=T:R[,T:R...]    PIP speed R from time T seconds (R = 0 stops PIP); default none
//   ad=CH:HEX           A/D input counts (default 0x200 on every channel)
//   adt=T:CH:HEX        change an A/D input at time T
//   bidi_in=HEX         levels driven onto the two BIDI pins (default FF, open)
//   hsi=HEX             static HSI pin levels (bit n = HSIn; default FF)
//   hsit=T:HEX          change the static HSI levels at time T
//   freq=LINE:HZ        50 % square wave on an HSI line
//   port=ADDR:HEX       external input port value (e.g. 930:00)
//   poke=ADDR:HEX       patch a ROM byte before the run
//   kam=SECS            run SECS first, then key-cycle keeping 0x0700-0x07FF, then the main run
//   fpm=ADDR:BIT:LSOBIT input port bit ADDR.BIT mirrors LSO bit LSOBIT
//   occ=CH:BASE:STEP:LSOMASK:BIDIMASK   A/D CH = BASE + STEP x (number of masked outputs on)
//   samp=ADDR:w|b|sw|sb  sample a RAM value every `every` seconds (default 0.5)
//   every=S
//   wr=ADDR             report the PCs that change byte ADDR (and how often)
//   watch=PC:ADDR       print word at ADDR each time PC executes (first 40)
//   wgap=S              with watch: print at most once per S seconds per PC, with no 40-line cap
//   stob=BIT            decode STO blocks on BIDI latch bit BIT
//   sto=BIT             decode STO blocks on LSO bit BIT
//   stoh=CH             decode STO blocks on HSO channel CH from the hso_log commands of the main
//                       run (channel = cmd & 0x0F, level = cmd & 0x10, as Periph::hso_fire; repeated
//                       levels collapse to changes; the log limit is raised above for every run)
//   lsomask=HEX         LSO bits the lso report watches (default BF: bit 6 is the watchdog toggle)
//   lso                 print every LSO/BIDI change (time, value) after `from`
//   from=S              start time for lso/hso reports (default secs-1)
//   hso                 HSO channel summary over [from, end]
//   dump=ADDR:LEN       hex dump at the end
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Bus, Cpu};
use std::collections::BTreeMap;

fn hx(s: &str) -> u64 {
    u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = &a[1];
    let p = if path.starts_with('/') { path.clone() } else { format!("{}/{}", edisscan::ROOT, path) };
    let mut rom = std::fs::read(&p).unwrap();
    let secs: f64 = a[2].parse().unwrap();
    let sps = STATES_PER_SECOND as f64;
    let mut pips = 3.0;
    let mut rpm: Vec<(f64, f64)> = Vec::new();
    let mut ad = [0x200u16; 16];
    let mut adt: Vec<(u64, usize, u16)> = Vec::new();
    let mut hsi: u8 = 0xFF;
    let mut bidi_in: u8 = 0xFF;
    let mut hsit: Vec<(u64, u8)> = Vec::new();
    let mut freqs: Vec<(u8, f64)> = Vec::new();
    let mut ports: Vec<(u16, u8)> = Vec::new();
    let mut kam: Option<f64> = None;
    let mut fpm: Option<(u16, u8, u8)> = None;
    let mut occ: Option<(usize, u16, u16, u8, u8)> = None;
    let mut samps: Vec<(u16, String)> = Vec::new();
    let mut every = 0.5;
    let mut wrs: Vec<u16> = Vec::new();
    let mut watches: Vec<(u16, u16)> = Vec::new();
    let mut sto: Option<u8> = None;
    let mut stob: Option<u8> = None;
    let mut stoh: Option<u8> = None;
    let mut wgap: Option<f64> = None;
    let mut bidi_log: Vec<eec_emu::periph::PortChange> = Vec::new();
    let mut lso = false;
    let mut lsomask: u8 = 0xBF;
    let mut hso = false;
    let mut from = secs - 1.0;
    let mut dumps: Vec<(u16, u16)> = Vec::new();
    let mut lookups = false;
    let mut cam = false;
    let mut camlog: BTreeMap<(u8, u16, u16), u64> = BTreeMap::new();
    for x in &a[3..] {
        let (k, v) = x.split_once('=').unwrap_or((x.as_str(), ""));
        let f: Vec<&str> = v.split(':').collect();
        match k {
            "pips" => pips = v.parse().unwrap(),
            "rpm" => {
                for seg in v.split(',') {
                    let (t, r) = seg.split_once(':').unwrap();
                    rpm.push((t.parse().unwrap(), r.parse().unwrap()));
                }
            }
            "ad" => ad[f[0].parse::<usize>().unwrap()] = hx(f[1]) as u16,
            "adt" => adt.push(((f[0].parse::<f64>().unwrap() * sps) as u64, f[1].parse().unwrap(), hx(f[2]) as u16)),
            "hsi" => hsi = hx(v) as u8,
            "bidi_in" => bidi_in = hx(v) as u8,
            "hsit" => hsit.push(((f[0].parse::<f64>().unwrap() * sps) as u64, hx(f[1]) as u8)),
            "freq" => freqs.push((f[0].parse().unwrap(), f[1].parse().unwrap())),
            "port" => ports.push((hx(f[0]) as u16, hx(f[1]) as u8)),
            "poke" => rom[hx(f[0]) as usize - 0x2000] = hx(f[1]) as u8,
            "kam" => kam = Some(v.parse().unwrap()),
            "fpm" => fpm = Some((hx(f[0]) as u16, f[1].parse().unwrap(), f[2].parse().unwrap())),
            "occ" => occ = Some((f[0].parse().unwrap(), hx(f[1]) as u16, hx(f[2]) as u16, hx(f[3]) as u8, hx(f[4]) as u8)),
            "samp" => samps.push((hx(f[0]) as u16, f[1].to_string())),
            "every" => every = v.parse().unwrap(),
            "wr" => wrs.push(hx(v) as u16),
            "watch" => watches.push((hx(f[0]) as u16, hx(f[1]) as u16)),
            "sto" => sto = Some(v.parse().unwrap()),
            "stob" => stob = Some(v.parse().unwrap()),
            "stoh" => stoh = Some(v.parse().unwrap()),
            "wgap" => wgap = Some(v.parse().unwrap()),
            "lso" => lso = true,
            "lsomask" => lsomask = hx(v) as u8,
            "hso" => hso = true,
            "from" => from = v.parse().unwrap(),
            "lookups" => lookups = true,
            "cam" => cam = true,
            "dump" => dumps.push((hx(f[0]) as u16, hx(f[1]) as u16)),
            _ => panic!("unknown option {x}"),
        }
    }
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 50_000_000;
    let setup = |cpu: &mut Cpu| {
        cpu.bus.periph.ad_inputs = ad;
        cpu.bus.periph.set_hsi_pins(hsi);
        cpu.bus.periph.bidir_in = bidi_in;
        for &(a_, v) in &ports {
            cpu.bus.set_input_port(a_, v);
        }
    };
    let model = |cpu: &mut Cpu| {
        if let Some((addr, bit, lb)) = fpm {
            let on = (cpu.bus.periph.lso >> lb) & 1;
            let cur = ports.iter().find(|p| p.0 == addr).map(|p| p.1).unwrap_or(0);
            cpu.bus.set_input_port(addr, (cur & !(1 << bit)) | (on << bit));
        }
        if let Some((ch, base, step, lm, bm)) = occ {
            let n = (cpu.bus.periph.lso & lm).count_ones() + (cpu.bus.periph.bidir_out & bm).count_ones();
            cpu.bus.periph.ad_inputs[ch] = base + step * n as u16;
        }
    };
    if let Some(k) = kam {
        setup(&mut cpu);
        let end = (k * sps) as u64;
        while cpu.states < end {
            model(&mut cpu);
            cpu.step();
        }
        let rs = cpu.bus.rom_start;
        for x in 0x0002..rs {
            if !(0x0700..=0x07FF).contains(&x) {
                cpu.bus.mem[x as usize] = 0;
            }
        }
        cpu.reset();
        cpu.bus.periph.clear_lso_log();
        println!("key cycle after {k} s; times below are from the start of the main run");
    }
    let t0 = cpu.states;
    setup(&mut cpu);
    let end = t0 + (secs * sps) as u64;
    // PIP edges
    for (i, &(t, r)) in rpm.iter().enumerate() {
        if r <= 0.0 {
            continue;
        }
        let tend = rpm.get(i + 1).map(|s| s.0).unwrap_or(secs);
        let period = sps * 60.0 / (r * pips);
        let half = (period / 2.0).round() as u64;
        let mut s = t0 + (t * sps) as u64 + 1000;
        let e = (t0 + (tend * sps) as u64).min(end);
        while s < e {
            cpu.bus.periph.schedule_hsi_edge(s, 0, true);
            cpu.bus.periph.schedule_hsi_edge(s + half, 0, false);
            s += 2 * half;
        }
    }
    for &(line, hz) in &freqs {
        let half = (sps / hz / 2.0).round() as u64;
        let mut s = t0 + 777;
        while s < end {
            cpu.bus.periph.schedule_hsi_edge(s, line, true);
            cpu.bus.periph.schedule_hsi_edge(s + half, line, false);
            s += 2 * half;
        }
    }
    let fromst = t0 + (from.max(0.0) * sps) as u64;
    let hooks = eec_emu::tables::find_hooks(&cpu.bus);
    // (table, ncols) -> (count, callers, row, col of the latest lookup, 8.8 as tables::TableCursor
    // reads them: integer in the hook's register, fraction in the register below it);
    // (func, word) -> (count, callers, input min, max)
    let mut tl: BTreeMap<(u16, u8), (u64, std::collections::BTreeSet<u16>, f64, f64)> = BTreeMap::new();
    let mut fl: BTreeMap<(u16, bool), (u64, std::collections::BTreeSet<u16>, u16, u16)> = BTreeMap::new();
    let mut prev_pc: u16 = 0;
    let mut next_samp = t0;
    let mut wrlog: BTreeMap<(u16, u16), u64> = BTreeMap::new();
    let mut wrfirst: BTreeMap<(u16, u16), (f64, u8, u8)> = BTreeMap::new();
    let mut wcount: BTreeMap<u16, usize> = BTreeMap::new();
    let mut wnext: BTreeMap<u16, u64> = BTreeMap::new();
    let mut lso_prev = (cpu.bus.periph.lso & lsomask, cpu.bus.periph.bidir_out);
    let mut lso_lines: Vec<String> = Vec::new();
    let mut adt_i = 0;
    adt.sort();
    hsit.sort();
    let mut hsit_i = 0;
    if !samps.is_empty() {
        let hdr: Vec<String> = samps.iter().map(|(a_, w)| format!("{a_:04x}{w}")).collect();
        println!("t      {}", hdr.join(" "));
    }
    while cpu.states < end {
        while adt_i < adt.len() && t0 + adt[adt_i].0 <= cpu.states {
            cpu.bus.periph.ad_inputs[adt[adt_i].1] = adt[adt_i].2;
            ad[adt[adt_i].1] = adt[adt_i].2;
            adt_i += 1;
        }
        while hsit_i < hsit.len() && t0 + hsit[hsit_i].0 <= cpu.states {
            let lv = hsit[hsit_i].1;
            // keep PIP and any wave lines as they are
            let cur = cpu.bus.periph.hsi_pins();
            let keep: u8 = 1 | freqs.iter().fold(0u8, |m, f| m | (1 << f.0));
            cpu.bus.periph.set_hsi_pins((cur & keep) | (lv & !keep));
            hsit_i += 1;
        }
        model(&mut cpu);
        if !samps.is_empty() && cpu.states >= next_samp {
            let vals: Vec<String> = samps
                .iter()
                .map(|(a_, w)| match w.as_str() {
                    "w" => format!("{:>6}", cpu.bus.peek16(*a_)),
                    "sw" => format!("{:>6}", cpu.bus.peek16(*a_) as i16),
                    "sb" => format!("{:>6}", cpu.bus.peek8(*a_) as i8),
                    "x" => format!("{:>6}", format!("{:04x}", cpu.bus.peek16(*a_))),
                    "xb" => format!("{:>6}", format!("{:02x}", cpu.bus.peek8(*a_))),
                    _ => format!("{:>6}", cpu.bus.peek8(*a_)),
                })
                .collect();
            println!("{:<6.2} {}", (cpu.states - t0) as f64 / sps, vals.join(" "));
            next_samp += (every * sps) as u64;
        }
        for w in &watches {
            if cpu.pc == w.0 {
                let c = wcount.entry(w.0).or_default();
                let due = match wgap {
                    Some(g) => {
                        let n = wnext.entry(w.0).or_insert(t0);
                        let d = cpu.states >= *n;
                        if d {
                            *n = cpu.states + (g * sps) as u64;
                        }
                        d
                    }
                    None => *c < 40,
                };
                if due {
                    println!("watch {:04x} t={:.3} [{:04x}]={:04x}", w.0, (cpu.states - t0) as f64 / sps, w.1, cpu.bus.peek16(w.1));
                }
                *c += 1;
            }
        }
        if lookups && cpu.states >= fromst {
            let sp = cpu.bus.peek16(0x10);
            let ret = cpu.bus.peek16(sp);
            if let Some(h) = hooks.table {
                if cpu.pc == h.pc {
                    let base = cpu.bus.peek16(h.base as u16);
                    let n = cpu.bus.peek8(h.ncols as u16);
                    let pos = |r: u8| cpu.bus.peek8(r as u16) as f64 + cpu.bus.peek8(r.wrapping_sub(1) as u16) as f64 / 256.0;
                    let e = tl.entry((base, n)).or_insert((0, Default::default(), 0.0, 0.0));
                    e.0 += 1;
                    e.1.insert(ret);
                    e.2 = pos(h.row);
                    e.3 = pos(h.col);
                }
            }
            for h in [hooks.byte_fn, hooks.word_fn].into_iter().flatten() {
                if cpu.pc == h.entry && !(prev_pc >= h.entry && prev_pc <= h.loop_back) {
                    let fp = cpu.bus.peek16(h.ptr as u16);
                    let inp = if h.word { cpu.bus.peek16(h.input as u16) } else { cpu.bus.peek8(h.input as u16) as u16 };
                    let e = fl.entry((fp, h.word)).or_insert((0, Default::default(), u16::MAX, 0));
                    e.0 += 1;
                    e.1.insert(ret);
                    e.2 = e.2.min(inp);
                    e.3 = e.3.max(inp);
                }
            }
        }
        prev_pc = cpu.pc;
        let pc = cpu.pc;
        let before: Vec<u8> = wrs.iter().map(|&x| cpu.bus.peek8(x)).collect();
        let camn = cpu.bus.periph.hso_cam.len();
        let sp0 = cpu.bus.peek16(0x10);
        let caller = cpu.bus.peek16(sp0);
        cpu.step();
        if cam && cpu.states >= fromst && cpu.bus.periph.hso_cam.len() > camn {
            let c = cpu.bus.periph.hso_cam.last().unwrap().cmd;
            *camlog.entry((c, pc, caller)).or_default() += 1;
        }
        for (i, &x) in wrs.iter().enumerate() {
            let now = cpu.bus.peek8(x);
            if now != before[i] {
                *wrlog.entry((x, pc)).or_default() += 1;
                wrfirst.entry((x, pc)).or_insert(((cpu.states - t0) as f64 / sps, before[i], now));
            }
        }
        let cur = (cpu.bus.periph.lso & lsomask, cpu.bus.periph.bidir_out);
        if lso && cur != lso_prev && cpu.states >= fromst {
            lso_lines.push(format!("{:.4} lso {:08b} bidi {:08b}", (cpu.states - t0) as f64 / sps, cur.0, cur.1));
        }
        if cur.1 != lso_prev.1 {
            bidi_log.push(eec_emu::periph::PortChange { state: cpu.states, value: cur.1 });
        }
        lso_prev = cur;
    }
    for ((x, pc), n) in &wrlog {
        let f = wrfirst[&(*x, *pc)];
        println!("wr {x:04x} by {pc:04x}: {n} changes, first t={:.3} {:02x}->{:02x}", f.0, f.1, f.2);
    }
    if lso {
        for l in lso_lines.iter().take(400) {
            println!("{l}");
        }
        if lso_lines.len() > 400 {
            println!("... {} more", lso_lines.len() - 400);
        }
    }
    if let Some(bit) = sto {
        let p = &cpu.bus.periph;
        let blocks = eec_emu::sto::decode(&eec_emu::sto::pulses(&p.lso_log, bit, 0, p.states));
        for b in blocks {
            println!("sto {:?} t={:.2}-{:.2} pulses={} codes={:?}", b.class, (b.start - t0 as f64 / sps), (b.end - t0 as f64 / sps), b.pulses, b.codes);
        }
    }
    if let Some(bit) = stob {
        let p = &cpu.bus.periph;
        let blocks = eec_emu::sto::decode(&eec_emu::sto::pulses(&bidi_log, bit, 0, p.states));
        for b in blocks {
            println!("stob {:?} t={:.2}-{:.2} pulses={} codes={:?}", b.class, (b.start - t0 as f64 / sps), (b.end - t0 as f64 / sps), b.pulses, b.codes);
        }
    }
    if let Some(ch) = stoh {
        let p = &cpu.bus.periph;
        let mut log: Vec<eec_emu::periph::PortChange> = Vec::new();
        let mut level = 0u8;
        for e in p.hso_log.iter().filter(|e| e.state >= t0 && e.cmd & 0x0F == ch) {
            let now = (e.cmd & 0x10 != 0) as u8;
            if now != level {
                log.push(eec_emu::periph::PortChange { state: e.state, value: now });
                level = now;
            }
        }
        let n = p.hso_log.iter().filter(|e| e.state >= t0 && e.cmd & 0x0F == ch).count();
        println!("stoh ch{ch:x}: {n} commands, {} level changes", log.len());
        let blocks = eec_emu::sto::decode(&eec_emu::sto::pulses(&log, 0, 0, p.states));
        for b in blocks {
            println!("stoh {:?} t={:.2}-{:.2} pulses={} codes={:?}", b.class, (b.start - t0 as f64 / sps), (b.end - t0 as f64 / sps), b.pulses, b.codes);
        }
    }
    if hso {
        let mut by: BTreeMap<u8, Vec<(u64, bool, u8)>> = BTreeMap::new();
        for e in &cpu.bus.periph.hso_log {
            if e.state >= fromst {
                by.entry(e.cmd & 0xF).or_default().push((e.state, e.cmd & 0x10 != 0, e.cmd));
            }
        }
        for (ch, w) in &by {
            let mut hi = Vec::new();
            let mut lo = Vec::new();
            let mut last: Option<(u64, bool)> = None;
            for e in w {
                match last {
                    Some((t, l)) if l != e.1 => {
                        if l { hi.push((e.0 - t) as f64 / 5.0) } else { lo.push((e.0 - t) as f64 / 5.0) }
                        last = Some((e.0, e.1));
                    }
                    None => last = Some((e.0, e.1)),
                    _ => {}
                }
            }
            let st = |v: &mut Vec<f64>| -> String {
                if v.is_empty() { return "-".into(); }
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                format!("n={} min={:.0} med={:.0} max={:.0}", v.len(), v[0], v[v.len() / 2], v[v.len() - 1])
            };
            let sets = w.iter().filter(|e| e.1).count();
            println!("hso ch{ch:x}: sets {sets} | high us {} | low us {}", st(&mut hi), st(&mut lo));
        }
        let seq: Vec<String> = cpu.bus.periph.hso_log.iter().filter(|e| e.state >= fromst && e.cmd & 0x10 != 0 && (e.cmd & 0xF) < 9).map(|e| format!("{:x}@{:.4}", e.cmd & 0xF, (e.state - t0) as f64 / sps)).take(30).collect();
        println!("hso set order: {}", seq.join(" "));
    }
    for ((c, pc, caller), n) in &camlog {
        println!("cam cmd {c:02x} (ch{:x} {}) loaded at {pc:04x} (stack top {caller:04x}) x{n}", c & 0xF, if c & 0x10 != 0 { "set" } else { "clear" });
    }
    if lookups {
        println!("hooks: {:?}", hooks);
        for ((t, n), (c, r, row, col)) in &tl {
            let rs: Vec<String> = r.iter().map(|x| format!("{x:04x}")).collect();
            println!("table {t:04x} cols {n} count {c} row {row:.4} col {col:.4} callers {}", rs.join(" "));
        }
        for ((f, w), (c, r, lo, hi)) in &fl {
            let rs: Vec<String> = r.iter().map(|x| format!("{x:04x}")).collect();
            println!("func {f:04x} {} count {c} input {lo:04x}..{hi:04x} callers {}", if *w { "word" } else { "byte" }, rs.join(" "));
        }
    }
    for (a_, n) in dumps {
        for row in (a_..a_ + n).step_by(16) {
            let b: Vec<String> = (row..(row + 16).min(a_ + n)).map(|x| format!("{:02x}", cpu.bus.peek8(x))).collect();
            println!("{row:04x}: {}", b.join(" "));
        }
    }
}
