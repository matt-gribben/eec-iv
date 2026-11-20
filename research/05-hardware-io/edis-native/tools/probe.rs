// Plant-input probe for one image.
// usage: probe <path> [pips_per_rev=3] [rpm=1500] [secs=3] [ad=CH:HEX ...] [freq=LINE:HZ ...]
//              [poke=ADDR:HEX ...] [vary=CH:HEX:HEX] [reads] [watch=PC:REG ...] [peek=ADDR ...]
//              [fn=PC ...]
// Prints: base registers Rf0-Rfe; the HSI masks seen; the A/D channels
// the strategy converts (count per channel); LSO and BIDI bits it toggles; HSO channel activity in
// the last second; with `reads`, the ROM data regions read (EA clusters, with reading PCs); with
// `vary=CH:A:B`, the ROM data regions whose read addresses differ between A/D channel CH = A and
// CH = B (all else equal), which ties a transfer function to its input pin. `fn=PC` names the
// first instruction of a Ford function-lookup search loop (`cmpb R34,[R32+2]` or
// `cmpw R34,[R32+4]`); on entry from the instruction before it, the table address (R32), the
// input (R34) and the return address (R36) are recorded, and under `vary` the tables whose input
// moves are printed. `freq=LINE:HZ` puts a 50 % square wave on an HSI line. Also prints the order
// in which HSO channels 0-7 are set in the last second (the injector sequence).
use eec_emu::decode::{AOp, Kind};
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Bus, Cpu};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
struct Opts {
    pips: f64,
    rpm: f64,
    secs: f64,
    ad: [u16; 16],
    freqs: Vec<(u8, f64)>,
    pokes: Vec<(usize, u8)>,
    reads: bool,
    watches: Vec<(u16, u16)>,
    peeks: Vec<u16>,
    fns: Vec<u16>,
}

struct Out {
    bases: Vec<u16>,
    masks: BTreeSet<u8>,
    ad_counts: BTreeMap<u8, u64>,
    lso_toggled: u8,
    bidi_toggled: u8,
    bidi_final: u8,
    lso_final: u8,
    hso: String,
    reads: BTreeMap<u16, BTreeSet<u16>>, // ea -> pcs
    watch: Vec<(u16, u16, Vec<u16>)>,
    peeks: Vec<(u16, u16)>,
    // (loop pc, table) -> (return addr, last input, min, max, calls)
    fnin: BTreeMap<(u16, u16), (u16, u16, u16, u16, u64)>,
}

fn ea_of(cpu: &Cpu, a: AOp) -> Option<u16> {
    let r = |x: u8| cpu.bus.peek16(x as u16);
    match a {
        AOp::Indirect(x) | AOp::IndirectInc(x) => Some(r(x)),
        AOp::ShortIdx(x, d) => Some(r(x).wrapping_add(d as i16 as u16)),
        AOp::LongIdx(x, d) => Some(r(x).wrapping_add(d)),
        _ => None,
    }
}

fn run(rom: &[u8], o: &Opts) -> Out {
    let mut rom = rom.to_vec();
    for &(a, v) in &o.pokes {
        rom[a - 0x2000] = v;
    }
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 50_000_000;
    cpu.bus.periph.ad_inputs = o.ad;
    let sps = STATES_PER_SECOND as f64;
    let end = (o.secs * sps) as u64;
    let start = STATES_PER_SECOND / 5;
    if o.rpm > 0.0 {
        let period = sps * 60.0 / (o.rpm * o.pips);
        let half = (period / 2.0).round() as u64;
        let mut t = start;
        while t < end {
            cpu.bus.periph.schedule_hsi_edge(t, 0, true);
            cpu.bus.periph.schedule_hsi_edge(t + half, 0, false);
            t += 2 * half;
        }
    }
    for &(line, hz) in &o.freqs {
        let half = (sps / hz / 2.0).round() as u64;
        let mut t = start + 777;
        while t < end {
            cpu.bus.periph.schedule_hsi_edge(t, line, true);
            cpu.bus.periph.schedule_hsi_edge(t + half, line, false);
            t += 2 * half;
        }
    }
    let mut out = Out {
        bases: Vec::new(),
        masks: BTreeSet::new(),
        ad_counts: BTreeMap::new(),
        lso_toggled: 0,
        bidi_toggled: 0,
        bidi_final: 0,
        lso_final: 0,
        hso: String::new(),
        reads: BTreeMap::new(),
        watch: o.watches.iter().map(|&(p, r)| (p, r, Vec::new())).collect(),
        peeks: Vec::new(),
        fnin: BTreeMap::new(),
    };
    let mut prev_pc: u16 = 0;
    let mut last_lso = cpu.bus.periph.lso;
    let mut last_bidi = cpu.bus.periph.bidir_out;
    let mut got_bases = false;
    let read_from = end.saturating_sub(STATES_PER_SECOND);
    while cpu.states < end {
        for w in out.watch.iter_mut() {
            if cpu.pc == w.0 {
                w.2.push(cpu.bus.peek16(w.1));
            }
        }
        if o.fns.contains(&cpu.pc) && prev_pc < cpu.pc && prev_pc + 4 >= cpu.pc && cpu.states >= read_from {
            let t = cpu.bus.peek16(0x32);
            let x = cpu.bus.peek16(0x34);
            let w = if cpu.bus.peek8(cpu.pc) == 0x9b { x & 0xff } else { x };
            let ret = cpu.bus.peek16(0x36);
            let e = out.fnin.entry((cpu.pc, t)).or_insert((ret, w, w, w, 0));
            e.0 = ret;
            e.1 = w;
            e.2 = e.2.min(w);
            e.3 = e.3.max(w);
            e.4 += 1;
        }
        prev_pc = cpu.pc;
        let ins = cpu.decode_at(cpu.pc);
        let mut writes_ad = false;
        let mut src: Option<AOp> = None;
        match ins.kind {
            Kind::Ld { a, b, .. } => {
                writes_ad = b == 4;
                src = Some(a);
            }
            Kind::Alu3 { a, d, .. } => {
                writes_ad = d == 4;
                src = Some(a);
            }
            Kind::Alu2 { a, b, .. } => {
                writes_ad = b == 4;
                src = Some(a);
            }
            Kind::St { a, .. } => writes_ad = a == AOp::Direct(4),
            _ => {}
        }
        if o.reads && cpu.states >= read_from {
            if let Some(a) = src {
                if let Some(ea) = ea_of(&cpu, a) {
                    if ea >= 0x2000 {
                        out.reads.entry(ea).or_default().insert(cpu.pc);
                    }
                }
            }
        }
        cpu.step();
        if writes_ad {
            *out.ad_counts.entry(cpu.bus.peek8(4) & 0x0F).or_default() += 1;
        }
        let p = &cpu.bus.periph;
        out.masks.insert(p.hsi_mask);
        out.lso_toggled |= p.lso ^ last_lso;
        out.bidi_toggled |= p.bidir_out ^ last_bidi;
        last_lso = p.lso;
        last_bidi = p.bidir_out;
        if !got_bases && cpu.states >= STATES_PER_SECOND / 2 {
            got_bases = true;
            out.bases = (0xf0..0x100u16).step_by(2).map(|x| cpu.bus.peek16(x)).collect();
        }
    }
    out.lso_final = last_lso;
    out.bidi_final = last_bidi;
    for &a in &o.peeks {
        out.peeks.push((a, cpu.bus.peek16(a)));
    }
    // HSO summary, last second
    let from = end - STATES_PER_SECOND;
    let mut by: BTreeMap<u8, Vec<(u64, bool, u8)>> = BTreeMap::new();
    for e in &cpu.bus.periph.hso_log {
        if e.state >= from {
            by.entry(e.cmd & 0xF).or_default().push((e.state, e.cmd & 0x10 != 0, e.cmd));
        }
    }
    let npip = if o.rpm > 0.0 { o.rpm * o.pips / 60.0 } else { 0.0 };
    let mut s = String::new();
    for (ch, w) in &by {
        let mut hi = Vec::new();
        let mut lo = Vec::new();
        let mut last: Option<(u64, bool)> = None;
        for e in w {
            match last {
                Some((t0, l0)) if l0 != e.1 => {
                    if l0 {
                        hi.push((e.0 - t0) as f64 / 5.0)
                    } else {
                        lo.push((e.0 - t0) as f64 / 5.0)
                    }
                    last = Some((e.0, e.1));
                }
                None => last = Some((e.0, e.1)),
                _ => {}
            }
        }
        let st = |v: &mut Vec<f64>| -> String {
            if v.is_empty() {
                return "-".into();
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            format!("n={} min={:.0} med={:.0} max={:.0}", v.len(), v[0], v[v.len() / 2], v[v.len() - 1])
        };
        let cmds: BTreeSet<String> = w.iter().map(|e| format!("{:02x}", e.2)).collect();
        let sets = w.iter().filter(|e| e.1).count();
        s.push_str(&format!(
            "  ch{ch:x}: sets {sets} ({:.2}/pip) cmds {:?} | high us {} | low us {}\n",
            if npip > 0.0 { sets as f64 / npip } else { 0.0 },
            cmds,
            st(&mut hi),
            st(&mut lo)
        ));
    }
    let seq: Vec<String> = cpu.bus.periph.hso_log.iter().filter(|e| e.state >= from && e.cmd & 0x10 != 0 && (e.cmd & 0xF) < 8).map(|e| format!("{}", e.cmd & 0xF)).collect();
    let mut dedup: Vec<String> = Vec::new();
    for c in seq { if dedup.last() != Some(&c) { dedup.push(c); } }
    s.push_str(&format!("  injector-channel set order (last second, first 24): {}\n", dedup.iter().take(24).cloned().collect::<Vec<_>>().join(" ")));
    out.hso = s;
    out
}

fn clusters(eas: &BTreeSet<u16>) -> Vec<(u16, u16, usize)> {
    let mut v: Vec<(u16, u16, usize)> = Vec::new();
    for &e in eas {
        match v.last_mut() {
            Some(c) if e <= c.1.saturating_add(8) => {
                c.1 = e;
                c.2 += 1;
            }
            _ => v.push((e, e, 1)),
        }
    }
    v
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = &a[1];
    let p = if path.starts_with('/') { path.clone() } else { format!("{}/{}", edisscan::ROOT, path) };
    let rom = std::fs::read(&p).unwrap();
    let mut o = Opts {
        pips: 3.0,
        rpm: 1500.0,
        secs: 3.0,
        ad: [0x200; 16],
        freqs: Vec::new(),
        pokes: Vec::new(),
        reads: false,
        watches: Vec::new(),
        peeks: Vec::new(),
        fns: Vec::new(),
    };
    let mut pos = 0;
    let mut vary: Option<(usize, u16, u16)> = None;
    for x in &a[2..] {
        if let Some(v) = x.strip_prefix("ad=") {
            let (c, val) = v.split_once(':').unwrap();
            o.ad[c.parse::<usize>().unwrap()] = u16::from_str_radix(val, 16).unwrap();
        } else if let Some(v) = x.strip_prefix("freq=") {
            let (l, hz) = v.split_once(':').unwrap();
            o.freqs.push((l.parse().unwrap(), hz.parse().unwrap()));
        } else if let Some(v) = x.strip_prefix("poke=") {
            let (ad_, val) = v.split_once(':').unwrap();
            o.pokes.push((usize::from_str_radix(ad_, 16).unwrap(), u8::from_str_radix(val, 16).unwrap()));
        } else if let Some(v) = x.strip_prefix("vary=") {
            let f: Vec<&str> = v.split(':').collect();
            vary = Some((f[0].parse().unwrap(), u16::from_str_radix(f[1], 16).unwrap(), u16::from_str_radix(f[2], 16).unwrap()));
        } else if let Some(v) = x.strip_prefix("watch=") {
            let (pc, r) = v.split_once(':').unwrap();
            o.watches.push((u16::from_str_radix(pc, 16).unwrap(), u16::from_str_radix(r, 16).unwrap()));
        } else if let Some(v) = x.strip_prefix("peek=") {
            o.peeks.push(u16::from_str_radix(v, 16).unwrap());
        } else if let Some(v) = x.strip_prefix("fn=") {
            o.fns.push(u16::from_str_radix(v, 16).unwrap());
        } else if x == "reads" {
            o.reads = true;
        } else {
            let f: f64 = x.parse().unwrap();
            match pos {
                0 => o.pips = f,
                1 => o.rpm = f,
                _ => o.secs = f,
            }
            pos += 1;
        }
    }
    if let Some((ch, va, vb)) = vary {
        let mut oa = o.clone();
        oa.reads = o.reads || o.fns.is_empty();
        oa.ad[ch] = va;
        let mut ob = oa.clone();
        ob.ad[ch] = vb;
        let (ra, rb) = std::thread::scope(|s| {
            let ha = s.spawn(|| run(&rom, &oa));
            let hb = s.spawn(|| run(&rom, &ob));
            (ha.join().unwrap(), hb.join().unwrap())
        });
        println!("{path} vary ad{ch} {va:03x} vs {vb:03x}");
        for (k, a_) in &ra.fnin {
            let b_ = rb.fnin.get(k);
            if b_.map(|b| (b.2, b.3)) != Some((a_.2, a_.3)) {
                let bs = b_.map(|b| format!("{:04x}..{:04x}", b.2, b.3)).unwrap_or("-".into());
                println!("  fn@{:04x} table {:04x} ret {:04x}: input A {:04x}..{:04x}  B {}", k.0, k.1, a_.0, a_.2, a_.3, bs);
            }
        }
        for (k, b_) in &rb.fnin {
            if !ra.fnin.contains_key(k) {
                println!("  fn@{:04x} table {:04x} ret {:04x}: input A -  B {:04x}..{:04x}", k.0, k.1, b_.0, b_.2, b_.3);
            }
        }
        if !o.reads { return; }
        let ea: BTreeSet<u16> = ra.reads.keys().copied().collect();
        let eb: BTreeSet<u16> = rb.reads.keys().copied().collect();
        let all: BTreeSet<u16> = ea.union(&eb).copied().collect();
        println!("{path} vary ad{ch} {va:03x} vs {vb:03x}");
        for (lo, hi, _) in clusters(&all) {
            let a_: Vec<u16> = ea.range(lo..=hi).copied().collect();
            let b_: Vec<u16> = eb.range(lo..=hi).copied().collect();
            if a_ != b_ {
                let pcs: BTreeSet<u16> = all.range(lo..=hi).flat_map(|e| ra.reads.get(e).into_iter().chain(rb.reads.get(e)).flatten().copied()).collect();
                let pcs: Vec<String> = pcs.iter().take(6).map(|p| format!("{p:04x}")).collect();
                let fa: Vec<String> = a_.iter().map(|e| format!("{e:04x}")).collect();
                let fb: Vec<String> = b_.iter().map(|e| format!("{e:04x}")).collect();
                println!("  {lo:04x}-{hi:04x} pcs {:?}\n     A: {}\n     B: {}", pcs, fa.join(" "), fb.join(" "));
            }
        }
        return;
    }
    let r = run(&rom, &o);
    let b: Vec<String> = r.bases.iter().enumerate().map(|(i, v)| format!("R{:02x}={v:04x}", 0xf0 + 2 * i)).collect();
    println!("{path} pips/rev={} rpm={} secs={}", o.pips, o.rpm, o.secs);
    println!("bases {}", b.join(" "));
    let m: Vec<String> = r.masks.iter().map(|m| format!("{m:02x}")).collect();
    println!("hsi masks seen {:?}", m);
    let adc: Vec<String> = r.ad_counts.iter().map(|(c, n)| format!("ad{c}:{n}")).collect();
    println!("a/d conversions {}", adc.join(" "));
    println!("lso toggled {:08b} final {:08b}; bidi toggled {:08b} final {:08b}", r.lso_toggled, r.lso_final, r.bidi_toggled, r.bidi_final);
    print!("hso (last second):\n{}", r.hso);
    for w in &r.watch {
        let n = w.2.len();
        let t: Vec<String> = w.2[n.saturating_sub(6)..].iter().map(|v| format!("{v:04x}")).collect();
        println!("watch pc {:04x} R{:02x}: hits {n}, last {:?}", w.0, w.1, t);
    }
    for (a, v) in &r.peeks {
        println!("peek [{a:04x}] = {v:04x} ({v}, signed {})", *v as i16);
    }
    for (k, v) in &r.fnin {
        println!("  fn@{:04x} table {:04x} ret {:04x}: input {:04x} ({:04x}..{:04x}) calls {}", k.0, k.1, v.0, v.1, v.2, v.3, v.4);
    }
    if o.reads {
        let eas: BTreeSet<u16> = r.reads.keys().copied().collect();
        for (lo, hi, n) in clusters(&eas) {
            let pcs: BTreeSet<u16> = eas.range(lo..=hi).flat_map(|e| r.reads[e].iter().copied()).collect();
            let pcs: Vec<String> = pcs.iter().take(6).map(|p| format!("{p:04x}")).collect();
            println!("  read {lo:04x}-{hi:04x} ({n} addrs) pcs {:?}", pcs);
        }
    }
}
