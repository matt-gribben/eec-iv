//! hwscan: what hardware an EEC-IV (8061) image drives and reads, measured on a scripted drive.
//!
//! usage:
//!   hwscan run <list.tsv> <root> <outdir> [threads]
//!       list.tsv rows: key, image path (relative to <root>), PIPs per rev, tick factor
//!       (1.0 for a 2.4 us build, 1.2 for a 2.0 us build), matrix (`full` or `base`), then three
//!       columns the tool ignores, then an optional variant string applied to every run.
//!       Writes <outdir>/<key>__<path with / as _>.txt per image.
//!   hwscan one <image> <pips/rev> <tick> [variant ...]
//!       Runs one image (base plus the named variants) and prints the report.
//!
//! The drive (emulated seconds; RPM is what the strategy sees, so a 2.0 us build gets its PIP
//! period lengthened by the tick factor, 1.2: the emulator's timer counts 2.4 us, and the
//! strategy reads each count as 2.0 us):
//!   0-3 key on, no PIP; 3-4 crank 200 rpm; 4-7 idle 800; 7-9 2500; 9-11 4500.
//!   Windows: keyon_early 0.2-1.0, keyon_late 2.4-3.0, crank 3.4-4.0, idle 5.5-7.0,
//!   mid 8.0-9.0, high 10.0-11.0.
//! Inputs: PIP on HSI0 (50 % duty); a 159 Hz square on HSI2 (the BP frequency A9L accepts); all
//! other HSI lines held high; every A/D channel at 0x200.
//! Variants: `sqL` adds a 50 Hz square on HSI line L; `lowL` holds line L low from reset;
//! `nobp` drops the HSI2 square; `adC=HEX` sets A/D channel C; `cidL` puts a cam signal on line L
//! (high for half of each engine cycle, in step with PIP); `p930=HEX` makes port 0x0930 read HEX;
//! `trainL=CODE:BITS:TICKS` repeats a pulse-interval code on line L (rising edges, T ticks for a 0,
//! 2T for a 1, MSB first).
//! Variants combine with `+`.
//!
//! What is recorded (per run): every HSO command byte written (with the PCs that wrote it), the
//! HSO pin edges that fired, LSO and BIDI port writes (PC, value, time), A/D conversions started
//! by channel, the HSI transition masks written, the instructions that read the HSI sample
//! register 0x0B (and the bits a `jb`/`jnb` on it tests), and every data access to 0x0100-0x1FFF
//! (counts per address; for 0x0900-0x0FFF also the PCs and the values written). Variants also
//! report the code they reach that the base run does not, and the reverse.
use eec_emu::decode::{AOp, AluOp, Kind, LdKind, Size};
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Bus, Cpu};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const SPS: f64 = STATES_PER_SECOND as f64;
const END_S: f64 = 11.0;
const PHASES: [(f64, f64, f64); 5] = [(0.0, 3.0, 0.0), (3.0, 4.0, 200.0), (4.0, 7.0, 800.0), (7.0, 9.0, 2500.0), (9.0, 11.0, 4500.0)];
const WINDOWS: [(&str, f64, f64); 6] = [
    ("keyon_early", 0.2, 1.0),
    ("keyon_late", 2.4, 3.0),
    ("crank", 3.4, 4.0),
    ("idle", 5.5, 7.0),
    ("mid", 8.0, 9.0),
    ("high", 10.0, 11.0),
];

#[derive(Clone, Debug)]
struct Variant {
    name: String,
    sq: Vec<(u8, f64)>,
    low: u8,
    bp: bool,
    ad: [u16; 16],
    /// A cam signal on this line: high for half of every engine cycle, edges a quarter PIP period
    /// after a PIP rising edge (Ford CID shape: one pulse per cam revolution).
    cid: Option<u8>,
    /// Level read back from the off-chip input port 0x0930 (RAM, so 0, when not set).
    p930: Option<u8>,
    /// A pulse-interval code on an HSI line: (line, code, bits, ticks for a 0). Rising edges
    /// repeat the code MSB first, an interval of T ticks for a 0 bit and 2T for a 1 bit.
    train: Option<(u8, u16, u8, u64)>,
}

impl Variant {
    fn base() -> Variant {
        Variant { name: "base".into(), sq: Vec::new(), low: 0, bp: true, ad: [0x200; 16], cid: None, p930: None, train: None }
    }
    fn parse(s: &str) -> Variant {
        let mut v = Variant::base();
        v.name = s.to_string();
        for part in s.split('+') {
            if let Some(l) = part.strip_prefix("sq") {
                v.sq.push((l.parse().unwrap(), 50.0));
            } else if let Some(l) = part.strip_prefix("low") {
                v.low |= 1 << l.parse::<u8>().unwrap();
            } else if let Some(l) = part.strip_prefix("cid") {
                v.cid = Some(l.parse().unwrap());
            } else if let Some(x) = part.strip_prefix("p930=") {
                v.p930 = Some(u8::from_str_radix(x, 16).unwrap());
            } else if let Some(x) = part.strip_prefix("train") {
                // trainL=CODE:BITS:TICKS (hex code, decimal bits and ticks)
                let (l, rest) = x.split_once('=').unwrap();
                let f: Vec<&str> = rest.split(':').collect();
                v.train = Some((l.parse().unwrap(), u16::from_str_radix(f[0], 16).unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap()));
            } else if part == "nobp" {
                v.bp = false;
            } else if let Some(x) = part.strip_prefix("ad") {
                let (c, val) = x.split_once('=').unwrap();
                v.ad[c.parse::<usize>().unwrap()] = u16::from_str_radix(val, 16).unwrap();
            } else if part != "base" {
                panic!("variant {part}");
            }
        }
        v
    }
}

#[derive(Default, Clone)]
struct ExtAddr {
    reads: u64,
    writes: u64,
    rpcs: BTreeSet<u16>,
    wpcs: BTreeSet<u16>,
    values: BTreeSet<u8>,
}

struct Run {
    variant: String,
    cov: Vec<bool>,
    hso_cmds: BTreeMap<u8, (u64, BTreeSet<u16>)>,
    hso_fired: Vec<(u64, u8)>,
    lso_writes: Vec<(u64, u16, u8)>,
    bidi_writes: Vec<(u64, u16, u8)>,
    ad: Vec<(u64, u8)>,
    masks: BTreeMap<u8, BTreeSet<u16>>,
    hsi_reads: BTreeSet<u16>,
    hsi_bit_tests: BTreeSet<(u16, u8, bool)>,
    ext: BTreeMap<u16, ExtAddr>,
    ext_writes_t: Vec<(u64, u16, u8)>,
    pip_rises: Vec<u64>,
    wd_resets: u64,
    illegal: u64,
    int_counts: [u64; 8],
}

fn size_bytes(s: Size) -> u16 {
    match s {
        Size::Byte => 1,
        Size::Word => 2,
        Size::Dword => 4,
    }
}

fn ea(cpu: &Cpu, a: AOp) -> Option<u16> {
    let r = |x: u8| cpu.bus.peek16(x as u16);
    match a {
        AOp::Direct(x) => Some(x as u16),
        AOp::Imm(_) => None,
        AOp::Indirect(x) | AOp::IndirectInc(x) => Some(r(x)),
        AOp::ShortIdx(x, d) => Some(r(x).wrapping_add(d as i16 as u16)),
        AOp::LongIdx(x, d) => Some(r(x).wrapping_add(d)),
    }
}

/// (reads, writes) as (address, bytes) for the data side of one instruction.
fn accesses(cpu: &Cpu, k: &Kind) -> (Vec<(u16, u16)>, Vec<(u16, u16)>) {
    let mut rd = Vec::new();
    let mut wr = Vec::new();
    match *k {
        Kind::Ld { kind, a, b } => {
            let (sa, sb) = match kind {
                LdKind::Ldw => (2, 2),
                LdKind::Ldb => (1, 1),
                LdKind::Ldzbw | LdKind::Ldsbw => (1, 2),
            };
            if let Some(e) = ea(cpu, a) {
                rd.push((e, sa));
            }
            wr.push((b as u16, sb));
        }
        Kind::Alu2 { op, size, a, b } => {
            let n = size_bytes(size);
            if let Some(e) = ea(cpu, a) {
                rd.push((e, n));
            }
            rd.push((b as u16, n));
            if op != AluOp::Cmp {
                let wn = if matches!(op, AluOp::Mul | AluOp::Div) { 2 * n } else { n };
                wr.push((b as u16, wn));
            }
        }
        Kind::Alu3 { op, size, a, b, d } => {
            let n = size_bytes(size);
            if let Some(e) = ea(cpu, a) {
                rd.push((e, n));
            }
            rd.push((b as u16, n));
            let wn = if op == AluOp::Mul { 2 * n } else { n };
            wr.push((d as u16, wn));
        }
        Kind::St { size, a, b } => {
            let n = size_bytes(size);
            rd.push((b as u16, n));
            if let Some(e) = ea(cpu, a) {
                wr.push((e, n));
            }
        }
        Kind::Unary { size, reg, .. } => {
            let n = size_bytes(size);
            rd.push((reg as u16, n));
            wr.push((reg as u16, n));
        }
        Kind::Shift { size, reg, .. } => {
            let n = size_bytes(size);
            rd.push((reg as u16, n));
            wr.push((reg as u16, n));
        }
        Kind::JBit { reg, .. } => rd.push((reg as u16, 1)),
        Kind::Push { a } => {
            if let Some(e) = ea(cpu, a) {
                rd.push((e, 2));
            }
        }
        Kind::Pop { a } => {
            if let Some(e) = ea(cpu, a) {
                wr.push((e, 2));
            }
        }
        Kind::Djnz { reg, .. } => {
            rd.push((reg as u16, 1));
            wr.push((reg as u16, 1));
        }
        _ => {}
    }
    (rd, wr)
}

fn touches(list: &[(u16, u16)], addr: u16) -> bool {
    list.iter().any(|&(a, n)| addr >= a && addr < a.wrapping_add(n))
}

fn run(rom: &[u8], pips: f64, tick: f64, v: &Variant) -> Run {
    let mut bus = Bus::new();
    bus.load_rom(rom).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 0; // we log ourselves
    cpu.bus.periph.ad_inputs = v.ad;
    if let Some(x) = v.p930 {
        cpu.bus.set_input_port(0x0930, x);
    }
    let end = (END_S * SPS) as u64;
    // PIP edges: the strategy sees RPM; its timer tick is `tick` x faster than the emulator's.
    let mut pip_rises = Vec::new();
    let mut t = (0.0f64 * SPS) as u64;
    for &(t0, t1, rpm) in PHASES.iter() {
        if rpm == 0.0 {
            continue;
        }
        let period = SPS * 60.0 / (rpm / tick * pips);
        let half = (period / 2.0).round() as u64;
        if t < (t0 * SPS) as u64 {
            t = (t0 * SPS) as u64;
        }
        while t < (t1 * SPS) as u64 {
            if let Some(line) = v.cid {
                let per_cycle = (2.0 * pips).round() as usize;
                let k = pip_rises.len() % per_cycle;
                if k == 0 || k == per_cycle / 2 {
                    cpu.bus.periph.schedule_hsi_edge(t + half / 2, line, k == 0);
                }
            }
            cpu.bus.periph.schedule_hsi_edge(t, 0, true);
            cpu.bus.periph.schedule_hsi_edge(t + half, 0, false);
            pip_rises.push(t);
            t += 2 * half;
        }
    }
    let mut lines: Vec<(u8, f64)> = v.sq.clone();
    if v.bp {
        lines.push((2, 159.0 / tick));
    }
    for &(line, hz) in &lines {
        let half = (SPS / hz / 2.0).round() as u64;
        let mut t = SPS as u64 / 10 + 777;
        while t < end {
            cpu.bus.periph.schedule_hsi_edge(t, line, false);
            cpu.bus.periph.schedule_hsi_edge(t + half, line, true);
            t += 2 * half;
        }
    }
    if let Some((line, code, bits, t0)) = v.train {
        let tick = 12u64; // machine states per master-timer count
        let mut t = SPS as u64 / 10;
        let mut i = 0u32;
        while t < end {
            let bit = (code >> (bits as u32 - 1 - (i % bits as u32))) & 1;
            cpu.bus.periph.schedule_hsi_edge(t, line, true);
            cpu.bus.periph.schedule_hsi_edge(t + t0 * tick / 3, line, false);
            t += t0 * tick * (1 + bit as u64);
            i += 1;
        }
    }
    if v.low != 0 {
        let p = cpu.bus.periph.hsi_pins() & !v.low;
        cpu.bus.periph.set_hsi_pins(p);
    }
    let mut r = Run {
        variant: v.name.clone(),
        cov: vec![false; 0x10000],
        hso_cmds: BTreeMap::new(),
        hso_fired: Vec::new(),
        lso_writes: Vec::new(),
        bidi_writes: Vec::new(),
        ad: Vec::new(),
        masks: BTreeMap::new(),
        hsi_reads: BTreeSet::new(),
        hsi_bit_tests: BTreeSet::new(),
        ext: BTreeMap::new(),
        ext_writes_t: Vec::new(),
        pip_rises,
        wd_resets: 0,
        illegal: 0,
        int_counts: [0; 8],
    };
    let mut fired_seen = cpu.bus.periph.hso_fired;
    while cpu.states < end {
        let pc = cpu.pc;
        r.cov[pc as usize] = true;
        let ins = cpu.decode_at(pc);
        let (rd, wr) = accesses(&cpu, &ins.kind);
        let cam_before: Vec<(u16, u8)> = if touches(&wr, 0x0D) { cpu.bus.periph.hso_cam.iter().map(|e| (e.time, e.cmd)).collect() } else { Vec::new() };
        // CAM entries that will fire during this step are seen via hso_pins/records below.
        let pins_before = cpu.bus.periph.hso_pins;
        let ev = cpu.step();
        match ev {
            eec_emu::Event::WatchdogReset => r.wd_resets += 1,
            eec_emu::Event::Illegal { .. } => r.illegal += 1,
            eec_emu::Event::Interrupt { bit, .. } => r.int_counts[(bit & 7) as usize] += 1,
            _ => {}
        }
        let now = cpu.states;
        if touches(&wr, 0x0D) {
            // The new command is the entry not present before (or it fired in the same step).
            let after: Vec<(u16, u8)> = cpu.bus.periph.hso_cam.iter().map(|e| (e.time, e.cmd)).collect();
            let mut b = cam_before.clone();
            let mut found = None;
            for e in &after {
                if let Some(i) = b.iter().position(|x| x == e) {
                    b.remove(i);
                } else {
                    found = Some(e.1);
                }
            }
            if let Some(c) = found {
                let e = r.hso_cmds.entry(c).or_insert((0, BTreeSet::new()));
                e.0 += 1;
                e.1.insert(pc);
            } else {
                let e = r.hso_cmds.entry(0xFF).or_insert((0, BTreeSet::new()));
                e.0 += 1;
                e.1.insert(pc);
            }
        }
        // Fired HSO events: count via hso_fired and the pin image.
        let fired = cpu.bus.periph.hso_fired;
        if fired != fired_seen {
            let pins = cpu.bus.periph.hso_pins;
            let diff = pins ^ pins_before;
            for ch in 0..10u8 {
                if diff & (1 << ch) != 0 {
                    r.hso_fired.push((now, ch | if pins & (1 << ch) != 0 { 0x10 } else { 0 }));
                }
            }
            fired_seen = fired;
        }
        if touches(&wr, 0x02) {
            r.lso_writes.push((now, pc, cpu.bus.periph.lso));
        }
        if touches(&wr, 0x03) {
            r.bidi_writes.push((now, pc, cpu.bus.periph.bidir_out));
        }
        if touches(&wr, 0x04) {
            r.ad.push((now, cpu.bus.peek8(4) & 0x0F));
        }
        if touches(&wr, 0x0C) {
            r.masks.entry(cpu.bus.periph.hsi_mask).or_default().insert(pc);
        }
        if touches(&rd, 0x0B) {
            r.hsi_reads.insert(pc);
            if let Kind::JBit { set, bit, reg: 0x0B, .. } = ins.kind {
                r.hsi_bit_tests.insert((pc, bit, set));
            }
        }
        for &(a, n) in &rd {
            for k in 0..n {
                let x = a.wrapping_add(k);
                if (0x0100..0x2000).contains(&x) {
                    let e = r.ext.entry(x).or_default();
                    e.reads += 1;
                    if (0x0900..0x1000).contains(&x) && e.rpcs.len() < 6 {
                        e.rpcs.insert(pc);
                    }
                }
            }
        }
        for &(a, n) in &wr {
            for k in 0..n {
                let x = a.wrapping_add(k);
                if (0x0100..0x2000).contains(&x) {
                    let val = cpu.bus.peek8(x);
                    let e = r.ext.entry(x).or_default();
                    e.writes += 1;
                    if (0x0900..0x1000).contains(&x) {
                        if e.wpcs.len() < 6 {
                            e.wpcs.insert(pc);
                        }
                        if e.values.len() < 12 {
                            e.values.insert(val);
                        }
                        r.ext_writes_t.push((now, x, val));
                    }
                }
            }
        }
    }
    r
}

fn win_states(w: &(&str, f64, f64)) -> (u64, u64) {
    ((w.1 * SPS) as u64, (w.2 * SPS) as u64)
}

fn med(v: &mut Vec<f64>) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!("{:.0}/{:.0}/{:.0}", v[0], v[v.len() / 2], v[v.len() - 1])
}

/// Bit statistics of a port log inside [a, b): (transitions, high fraction) per bit, and the
/// value at b.
fn port_stats(log: &[(u64, u16, u8)], a: u64, b: u64) -> ([u32; 8], [f64; 8], u8) {
    let mut cur: u8 = log.iter().take_while(|e| e.0 < a).last().map(|e| e.2).unwrap_or(0);
    let mut trans = [0u32; 8];
    let mut high = [0u64; 8];
    let mut t = a;
    for e in log.iter().filter(|e| e.0 >= a && e.0 < b) {
        for bit in 0..8 {
            if cur & (1 << bit) != 0 {
                high[bit] += e.0 - t;
            }
            if (cur ^ e.2) & (1 << bit) != 0 {
                trans[bit] += 1;
            }
        }
        cur = e.2;
        t = e.0;
    }
    for bit in 0..8 {
        if cur & (1 << bit) != 0 {
            high[bit] += b - t;
        }
    }
    let frac = high.map(|h| h as f64 / (b - a) as f64);
    (trans, frac, cur)
}

fn report(r: &Run, base: Option<&Run>, tick: f64) -> String {
    let mut s = String::new();
    let us = |st: u64| st as f64 / 5.0 / tick; // emulator states -> strategy microseconds
    writeln!(s, "## run {}", r.variant).unwrap();
    writeln!(s, "events\twd_resets={}\tillegal={}\tints={:?}", r.wd_resets, r.illegal, r.int_counts).unwrap();
    if let Some(b) = base {
        let new: Vec<u16> = (0..0x10000usize).filter(|&i| r.cov[i] && !b.cov[i]).map(|i| i as u16).collect();
        let lost: Vec<u16> = (0..0x10000usize).filter(|&i| !r.cov[i] && b.cov[i]).map(|i| i as u16).collect();
        let f = |v: &[u16]| v.iter().take(40).map(|p| format!("{p:04x}")).collect::<Vec<_>>().join(",");
        writeln!(s, "cov_new\t{}\t{}", new.len(), f(&new)).unwrap();
        writeln!(s, "cov_lost\t{}\t{}", lost.len(), f(&lost)).unwrap();
    } else {
        let n = r.cov.iter().filter(|&&c| c).count();
        writeln!(s, "cov\t{n}").unwrap();
    }
    // whole-run facts
    for (c, (n, pcs)) in &r.hso_cmds {
        let p: Vec<String> = pcs.iter().take(8).map(|p| format!("{p:04x}")).collect();
        writeln!(s, "hso_cmd\t{c:02x}\t{n}\t{}", p.join(",")).unwrap();
    }
    for (m, pcs) in &r.masks {
        let p: Vec<String> = pcs.iter().take(8).map(|p| format!("{p:04x}")).collect();
        writeln!(s, "hsi_mask\t{m:02x}\t{}", p.join(",")).unwrap();
    }
    let hr: Vec<String> = r.hsi_reads.iter().map(|p| format!("{p:04x}")).collect();
    writeln!(s, "hsi_sample_reads\t{}", hr.join(",")).unwrap();
    for (pc, bit, set) in &r.hsi_bit_tests {
        writeln!(s, "hsi_bit_test\t{pc:04x}\t{bit}\t{}", if *set { "jb" } else { "jnb" }).unwrap();
    }
    let lp: BTreeSet<u16> = r.lso_writes.iter().map(|e| e.1).collect();
    let bp: BTreeSet<u16> = r.bidi_writes.iter().map(|e| e.1).collect();
    let lor = r.lso_writes.iter().fold(0u8, |a, e| a | e.2);
    let land = r.lso_writes.iter().fold(0xFFu8, |a, e| a & e.2);
    let bor = r.bidi_writes.iter().fold(0u8, |a, e| a | e.2);
    let band = r.bidi_writes.iter().fold(0xFFu8, |a, e| a & e.2);
    writeln!(s, "lso_writers\t{}\tor={lor:08b}\tand={land:08b}\tn={}", lp.iter().map(|p| format!("{p:04x}")).collect::<Vec<_>>().join(","), r.lso_writes.len()).unwrap();
    writeln!(s, "bidi_writers\t{}\tor={bor:08b}\tand={band:08b}\tn={}", bp.iter().map(|p| format!("{p:04x}")).collect::<Vec<_>>().join(","), r.bidi_writes.len()).unwrap();
    // external RAM pages
    let mut pages: BTreeMap<u16, (u64, u64)> = BTreeMap::new();
    for (a, e) in &r.ext {
        let p = pages.entry(a & 0xFF00).or_default();
        p.0 += e.reads;
        p.1 += e.writes;
    }
    for (p, (rd, wr)) in &pages {
        let addrs: Vec<&u16> = r.ext.keys().filter(|a| *a & 0xFF00 == *p).collect();
        writeln!(s, "ext_page\t{p:04x}\treads={rd}\twrites={wr}\taddrs={}\tlo={:04x}\thi={:04x}", addrs.len(), addrs[0], addrs[addrs.len() - 1]).unwrap();
    }
    for (a, e) in r.ext.range(0x0900..0x1000) {
        let rp: Vec<String> = e.rpcs.iter().map(|p| format!("{p:04x}")).collect();
        let wp: Vec<String> = e.wpcs.iter().map(|p| format!("{p:04x}")).collect();
        let vals: Vec<String> = e.values.iter().map(|v| format!("{v:02x}")).collect();
        writeln!(s, "win\t{a:04x}\tr={}\tw={}\trpcs={}\twpcs={}\tvals={}", e.reads, e.writes, rp.join(","), wp.join(","), vals.join(",")).unwrap();
    }
    // per window
    for w in WINDOWS.iter() {
        let (a, b) = win_states(w);
        let secs = (b - a) as f64 / SPS;
        let pips = r.pip_rises.iter().filter(|&&t| t >= a && t < b).count();
        writeln!(s, "# window {}\tpips={pips}\tsecs={secs}", w.0).unwrap();
        // HSO pins
        for ch in 0..10u8 {
            let ev: Vec<&(u64, u8)> = r.hso_fired.iter().filter(|e| e.1 & 0xF == ch).collect();
            let sets: Vec<u64> = ev.iter().filter(|e| e.0 >= a && e.0 < b && e.1 & 0x10 != 0).map(|e| e.0).collect();
            if sets.is_empty() {
                // still report a pin that is held high
                let lvl = ev.iter().take_while(|e| e.0 < b).last().map(|e| e.1 & 0x10 != 0).unwrap_or(false);
                if lvl {
                    writeln!(s, "hso\t{ch}\tsets=0\thigh_hold").unwrap();
                }
                continue;
            }
            let mut widths = Vec::new();
            let mut periods = Vec::new();
            let mut last_set: Option<u64> = None;
            let mut high_total = 0u64;
            let mut prev: Option<(u64, bool)> = None;
            for e in &ev {
                let hi = e.1 & 0x10 != 0;
                if let Some((t0, h0)) = prev {
                    let s0 = t0.max(a);
                    let s1 = e.0.min(b);
                    if h0 && s1 > s0 {
                        high_total += s1 - s0;
                    }
                }
                if e.0 >= a && e.0 < b {
                    if hi {
                        if let Some(l) = last_set {
                            periods.push(us(e.0 - l));
                        }
                        last_set = Some(e.0);
                    } else if let Some((t0, true)) = prev {
                        if t0 >= a {
                            widths.push(us(e.0 - t0));
                        }
                    }
                }
                prev = Some((e.0, hi));
            }
            if let Some((t0, true)) = prev {
                if t0 < b {
                    high_total += b - t0.max(a);
                }
            }
            let per_pip = if pips > 0 { sets.len() as f64 / pips as f64 } else { 0.0 };
            writeln!(
                s,
                "hso\t{ch}\tsets={}\tper_s={:.1}\tper_pip={:.3}\tduty={:.3}\twidth_us={}\tperiod_us={}",
                sets.len(),
                sets.len() as f64 / secs,
                per_pip,
                high_total as f64 / (b - a) as f64,
                med(&mut widths),
                med(&mut periods)
            )
            .unwrap();
        }
        // channels A-F are logged as commands only (no pin); count commands written in window
        // order of injector-like sets in this window (channels 0-9), first 40
        let seq: Vec<String> = r.hso_fired.iter().filter(|e| e.0 >= a && e.0 < b && e.1 & 0x10 != 0).map(|e| format!("{}", e.1 & 0xF)).take(60).collect();
        writeln!(s, "hso_seq\t{}", seq.join(" ")).unwrap();
        // timestamps of first sets per channel relative to first PIP in window (in PIP units)
        if pips > 1 {
            let p0 = *r.pip_rises.iter().find(|&&t| t >= a).unwrap();
            let p1 = *r.pip_rises.iter().find(|&&t| t > p0).unwrap();
            let per = (p1 - p0) as f64;
            let ph: Vec<String> = r
                .hso_fired
                .iter()
                .filter(|e| e.0 >= p0 && e.0 < b && e.1 & 0x10 != 0)
                .take(40)
                .map(|e| format!("{}@{:.2}", e.1 & 0xF, (e.0 - p0) as f64 / per))
                .collect();
            writeln!(s, "hso_phase\t{}", ph.join(" ")).unwrap();
        }
        let (lt, lf, lv) = port_stats(&r.lso_writes, a, b);
        let (bt, bf, bv) = port_stats(&r.bidi_writes, a, b);
        let fmt = |t: [u32; 8], f: [f64; 8]| (0..8).map(|i| format!("{}:{}:{:.2}", i, t[i], f[i])).collect::<Vec<_>>().join(" ");
        writeln!(s, "lso\tend={lv:08b}\t{}", fmt(lt, lf)).unwrap();
        writeln!(s, "bidi\tend={bv:08b}\t{}", fmt(bt, bf)).unwrap();
        let mut adc: BTreeMap<u8, u64> = BTreeMap::new();
        for e in r.ad.iter().filter(|e| e.0 >= a && e.0 < b) {
            *adc.entry(e.1).or_default() += 1;
        }
        writeln!(s, "ad\t{}", adc.iter().map(|(c, n)| format!("{c}:{:.1}", *n as f64 / secs)).collect::<Vec<_>>().join(" ")).unwrap();
        // off-chip writes in window: per address count and last value
        let mut ww: BTreeMap<u16, (u64, u8, BTreeSet<u8>)> = BTreeMap::new();
        for e in r.ext_writes_t.iter().filter(|e| e.0 >= a && e.0 < b) {
            let x = ww.entry(e.1).or_insert((0, 0, BTreeSet::new()));
            x.0 += 1;
            x.1 = e.2;
            if x.2.len() < 6 {
                x.2.insert(e.2);
            }
        }
        let wl: Vec<String> = ww.iter().map(|(k, (n, last, vs))| format!("{k:04x}:{n}:{last:02x}:{}", vs.iter().map(|v| format!("{v:02x}")).collect::<Vec<_>>().join("/"))).collect();
        writeln!(s, "winw\t{}", wl.join(" ")).unwrap();
    }
    s
}

fn variants_for(matrix: &str) -> Vec<String> {
    let mut v = vec!["base".to_string()];
    if matrix == "full" {
        for l in 1..8 {
            if l != 2 {
                v.push(format!("sq{l}"));
            }
            v.push(format!("low{l}"));
        }
        v.push("nobp".into());
        for c in 0..16 {
            v.push(format!("ad{c}=040"));
            v.push(format!("ad{c}=3c0"));
        }
    }
    v
}

fn scan_image(rom: &[u8], pips: f64, tick: f64, names: &[String], extra: &str) -> String {
    // `extra` (a variant string) is applied to every run, the base included; run names stay.
    let vars: Vec<Variant> = names
        .iter()
        .map(|n| {
            let mut v = Variant::parse(&if extra.is_empty() { n.clone() } else { format!("{n}+{extra}") });
            v.name = n.clone();
            v
        })
        .collect();
    let base = run(rom, pips, tick, &vars[0]);
    let mut out = report(&base, None, tick);
    for v in &vars[1..] {
        let r = run(rom, pips, tick, v);
        out.push_str(&report(&r, Some(&base), tick));
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("one") => {
            let rom = std::fs::read(&a[2]).unwrap();
            let pips: f64 = a[3].parse().unwrap();
            let tick: f64 = a[4].parse().unwrap();
            let mut names = vec!["base".to_string()];
            for x in &a[5..] {
                if x == "full" {
                    names = variants_for("full");
                } else {
                    names.push(x.clone());
                }
            }
            print!("{}", scan_image(&rom, pips, tick, &names, ""));
        }
        Some("run") => {
            let list = std::fs::read_to_string(&a[2]).unwrap();
            let root = a[3].clone();
            let outdir = a[4].clone();
            let threads: usize = a.get(5).map(|s| s.parse().unwrap()).unwrap_or(8);
            std::fs::create_dir_all(&outdir).unwrap();
            let jobs: Vec<Vec<String>> = list.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(|l| l.split('\t').map(|s| s.to_string()).collect()).collect();
            let next = std::sync::atomic::AtomicUsize::new(0);
            std::thread::scope(|sc| {
                for _ in 0..threads {
                    sc.spawn(|| loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        if i >= jobs.len() {
                            break;
                        }
                        let j = &jobs[i];
                        let (key, path, pips, tick, matrix) = (&j[0], &j[1], j[2].parse::<f64>().unwrap(), j[3].parse::<f64>().unwrap(), &j[4]);
                        let fname = format!("{outdir}/{key}__{}.txt", path.replace('/', "_"));
                        if std::path::Path::new(&fname).exists() {
                            continue;
                        }
                        let rom = std::fs::read(format!("{root}/{path}")).unwrap();
                        let t0 = std::time::Instant::now();
                        let extra = j.get(9).map(|s| s.as_str()).unwrap_or("");
                        let mut s = format!("image\t{key}\t{path}\tpips_per_rev={pips}\ttick={tick}\tmatrix={matrix}\textra={}\n", if extra.is_empty() { "-" } else { extra });
                        s.push_str(&scan_image(&rom, pips, tick, &variants_for(matrix), extra));
                        std::fs::write(&fname, s).unwrap();
                        eprintln!("{path} done in {:.1}s", t0.elapsed().as_secs_f64());
                    });
                }
            });
        }
        _ => {
            eprintln!("usage: hwscan run <list.tsv> <root> <outdir> [threads] | hwscan one <image> <pips/rev> <tick> [variant ...|full]");
            std::process::exit(2);
        }
    }
}
