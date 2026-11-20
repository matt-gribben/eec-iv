//! DCL/CART window scan over the public catalog.
//!
//! Usage: `scan [family] [idle_s] [hsi3_s] [ext_s] [path-filter]`
//! - family `eec-iv` (default) writes `scan.tsv` and `accesses.tsv`; `eec-v` writes
//!   `scan-8065.tsv` and `accesses-8065.tsv` (dynamic only). Files go to
//!   `research/06-diagnostics/dcl-research/` when no filter is given; with a filter they are
//!   printed.
//! - Three dynamic runs per 8061 image, each from reset: `idle` (all HSI pins high), `hsi3`
//!   (HSI3 low = STI grounded on A9L), `ext` (idle inputs, external interrupt forced every 20 ms).
//!   8065 images get the idle run only (the 8065 core has no interrupts yet).

use dclscan::*;
use eec_emu::cpu::CpuKind;
use eec_emu::decode::{decode, Kind};
use eec_emu::identity;
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::Cpu;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// HSI3 low: STI grounded on A9L (FACT for A9L, emulator harness.rs `a9l_pins::STI_GROUNDED`).
const HSI3_LOW: u8 = 0xF7;
/// Forced external-interrupt period: 20 ms (100,000 states).
const EXT_PERIOD: u64 = STATES_PER_SECOND / 50;
/// 8065 runs: instruction cap.
const MAX_8065: u64 = 20_000_000;

#[derive(Default, Clone)]
struct Row {
    size: u8,
    smode: String,
    via: String,
    sisr: u8,
    n: [u64; 4],
    first_val: Option<u32>,
    last_val: u32,
    vals: BTreeSet<u32>,
    ctx: u16,
    first_state: u64,
    sweep: bool,
    /// Value written, from a constant load shortly before (static only).
    sconst: Option<u16>,
    dis: String,
}

impl Row {
    /// Counts in the idle and HSI3-low runs (the forced-interrupt run is kept apart).
    fn n_plain(&self) -> u64 {
        self.n[0] + self.n[1]
    }
    /// A real access: not an immediate constant, not part of a sweep, and either reached
    /// statically or seen in the idle/HSI3 runs.
    fn real(&self) -> bool {
        self.smode != "imm" && !self.sweep && (!self.smode.is_empty() || self.n_plain() > 0)
    }
}

struct Out {
    scan: String,
    acc: String,
    key: String,
    class: String,
}

fn hexv(v: u32, size: u8) -> String {
    match size {
        1 => format!("{:02x}", v & 0xFF),
        2 => format!("{:04x}", v & 0xFFFF),
        _ => format!("{v:08x}"),
    }
}

fn dash(s: String) -> String {
    if s.is_empty() { "-".into() } else { s }
}

fn one(e: &Entry, golden: &HashMap<String, String>, secs: [f64; 3]) -> Out {
    let err = |msg: String| Out {
        scan: format!("ERROR\t{}\t{}\t{}\t{msg}\n", e.path, e.source, e.folder),
        acc: String::new(),
        key: "ERROR".into(),
        class: "error".into(),
    };
    let bus = match load(&e.bytes) {
        Ok(b) => b,
        Err(m) => return err(format!("load: {m}")),
    };
    let is65 = bus.kind() == CpuKind::I8065;

    // ---- identity, static pass (8061 only: the identity walk and decoder are 8061)
    let (key, shits, reach, starts, targets) = if is65 {
        let k = golden.get(&e.path).cloned().unwrap_or_else(|| format!("8065:{}", e.folder));
        (k, Vec::new(), HashMap::new(), Vec::new(), BTreeSet::new())
    } else {
        let map = identity::code_map(&bus);
        let key = key_of(&bus, &map);
        if let Some(g) = golden.get(&e.path) {
            assert_eq!(&key, g, "identity key differs from golden for {}", e.path);
        }
        let starts: Vec<u16> = map.starts().collect();
        let targets = branch_targets(&bus, &starts);
        (key, static_scan(&bus, &map), isr_reach(&bus, &map), starts, targets)
    };

    // ---- dynamic
    let st = |s: f64| (s * STATES_PER_SECOND as f64) as u64;
    let runs: Vec<DynRun> = if is65 {
        let mut c = Cpu::new(bus.clone());
        vec![trace(&mut c, st(secs[0]), MAX_8065, None, None)]
    } else {
        let mut c0 = Cpu::new(bus.clone());
        let r0 = trace(&mut c0, st(secs[0]), u64::MAX, None, None);
        let mut c1 = Cpu::new(bus.clone());
        c1.bus.periph.set_hsi_pins(HSI3_LOW);
        let r1 = trace(&mut c1, st(secs[1]), u64::MAX, None, None);
        let mut c2 = Cpu::new(bus.clone());
        let r2 = trace(&mut c2, st(secs[2]), u64::MAX, Some(EXT_PERIOD), None);
        let mut c3 = Cpu::new(bus.clone());
        let host = Uart::dcl_handshake(0x0900, st(2.0));
        let r3 = trace(&mut c3, st(secs[2]), u64::MAX, None, Some(&host));
        vec![r0, r1, r2, r3]
    };

    // Sweeps: one (pc, rw) touching more than 8 distinct window addresses in the runs.
    let mut per_pc: BTreeMap<(u16, char), BTreeSet<u16>> = BTreeMap::new();
    for r in &runs {
        for &(a, pc, rw) in r.accs.keys() {
            per_pc.entry((pc, rw)).or_default().insert(a);
        }
    }
    let sweep_pcs: BTreeSet<(u16, char)> = per_pc.iter().filter(|(_, s)| s.len() > 8).map(|(k, _)| *k).collect();

    // ---- merge static and dynamic, one row per (addr, pc, rw)
    let mut rows: BTreeMap<(u16, u16, char), Row> = BTreeMap::new();
    for h in &shits {
        let r = rows.entry((h.addr, h.pc, h.rw)).or_default();
        r.size = h.size;
        r.smode = h.mode.into();
        r.via = match h.mode {
            "ptr" => format!("set@{:04x}", h.via),
            "idx" => format!("R{:x}", h.via),
            _ => String::new(),
        };
        r.sisr = *reach.get(&h.pc).unwrap_or(&0);
        r.dis = h.dis.clone();
        if h.rw == 'W' {
            if let Kind::St { b, .. } = decode(h.pc, |a| bus.peek8(a)).kind {
                r.sconst = if b == 0 { Some(0) } else { const_before(&bus, &starts, &targets, h.pc, b) };
            }
        }
    }
    for (which, run) in runs.iter().enumerate() {
        for (&(a, pc, rw), acc) in &run.accs {
            let r = rows.entry((a, pc, rw)).or_default();
            if r.dis.is_empty() {
                r.dis = acc.dis.clone();
                r.sisr = *reach.get(&pc).unwrap_or(&0);
            }
            r.size = acc.size;
            r.n[which] += acc.count;
            if r.first_val.is_none() {
                r.first_val = Some(acc.first_val);
                r.first_state = acc.first_state;
            }
            r.last_val = acc.last_val;
            r.vals.extend(acc.vals.iter().copied());
            r.ctx |= acc.ctx;
            r.sweep = sweep_pcs.contains(&(pc, rw));
        }
    }

    // ---- per-image summary
    let static_hits = rows.values().filter(|r| matches!(r.smode.as_str(), "abs" | "idx" | "ptr")).count();
    let static_imm = rows.values().filter(|r| r.smode == "imm").count();
    let dyn_hits = rows.values().filter(|r| r.n_plain() > 0 && !r.sweep).count();
    let dyn_total: u64 = rows.values().filter(|r| !r.sweep).map(|r| r.n_plain()).sum();
    let addrs: BTreeSet<u16> = rows.iter().filter(|(_, r)| r.real()).map(|(k, _)| k.0).collect();
    let sweep_addrs: BTreeSet<u16> = rows.iter().filter(|(_, r)| r.sweep).map(|(k, _)| k.0).collect();
    let imm_addrs: BTreeSet<u16> = rows.iter().filter(|(_, r)| r.smode == "imm").map(|(k, _)| k.0).collect();
    let cart_regs: BTreeSet<String> = addrs.iter().filter(|&&a| is_cart_reg(a)).map(|&a| format!("{a:04x}:{}", reg_name(a))).collect();

    // CCR writes: a byte or word store at nn29, or a word store at nn28 (its high byte lands on
    // nn29). Values from the dynamic runs, or from a constant load before the store.
    let mut ccr: BTreeSet<String> = BTreeSet::new();
    let mut ccr_pages: BTreeSet<u16> = BTreeSet::new();
    for (k, r) in &rows {
        let (a, pc, rw) = *k;
        if !r.real() || rw != 'W' || !cart_page(a) {
            continue;
        }
        let lo = a & 0xFF;
        let byte_of = |v: u32| -> Option<u8> {
            match (lo, r.size) {
                (0x29, _) => Some(v as u8),
                (0x28, s) if s >= 2 => Some((v >> 8) as u8),
                _ => None,
            }
        };
        if byte_of(0).is_none() {
            continue;
        }
        ccr_pages.insert(a >> 8);
        let mut vs: BTreeSet<u8> = r.vals.iter().filter_map(|&v| byte_of(v)).collect();
        let mut src = "run";
        if vs.is_empty() {
            if let Some(c) = r.sconst.and_then(|c| byte_of(c as u32)) {
                vs.insert(c);
                src = "const";
            }
        }
        if vs.is_empty() {
            ccr.insert(format!("{pc:04x}:?"));
        }
        for v in vs {
            ccr.insert(format!("{pc:04x}:{v:02x}={}({src})", ccr_text(v)));
        }
    }
    // Mask option: page of any real access to a peripheral register (EER, CART, OCP, ROM port, DUCE).
    let mut mask = BTreeSet::new();
    for &a in &addrs {
        let n = reg_name(a);
        if n != "-" && n != "console-status" {
            mask.insert(match a >> 8 {
                0x09 => "A(09)",
                0x0F => "D(0F)",
                _ => "C(12)",
            });
        }
    }
    // External memory pages (0x01xx-0x1Fxx) touched by data accesses in the runs.
    let mut pages = BTreeSet::new();
    for r in &runs {
        for (i, &t) in r.ext_touched.iter().enumerate() {
            if t {
                pages.insert((i >> 8) as u16);
            }
        }
    }
    let pages_s = {
        let v: Vec<u16> = pages.into_iter().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let mut j = i;
            while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
                j += 1;
            }
            out.push(if i == j { format!("{:02x}", v[i]) } else { format!("{:02x}-{:02x}", v[i], v[j]) });
            i = j + 1;
        }
        out.join(",")
    };
    let mut isr_mask = 0u16;
    for r in rows.values().filter(|r| r.real()) {
        isr_mask |= r.ctx & 0xFF;
        isr_mask |= r.sisr as u16;
    }
    // First PCs: dynamic (idle/HSI3) in time order, then static by address.
    let mut dyn_order: Vec<(u64, u16)> = rows.iter().filter(|(_, r)| r.real() && r.n_plain() > 0).map(|(k, r)| (r.first_state, k.1)).collect();
    dyn_order.sort();
    let mut first: Vec<u16> = Vec::new();
    for (_, pc) in dyn_order {
        if !first.contains(&pc) {
            first.push(pc);
        }
    }
    for (k, r) in &rows {
        if r.real() && !first.contains(&k.1) {
            first.push(k.1);
        }
    }
    let first_s: Vec<String> = first.iter().take(8).map(|p| format!("{p:04x}")).collect();

    // ---- classification (window-scan.md "Classification rule")
    let mut class = "no";
    let mut reason = String::new();
    for &page in &ccr_pages {
        let other: Vec<u16> = addrs.iter().copied().filter(|&a| a >> 8 == page && is_cart_reg(a) && !matches!(a & 0xFF, 0x28 | 0x29)).collect();
        let csr_read = rows.iter().any(|(k, r)| r.real() && k.0 == page << 8 | 0x28 && k.2 == 'R');
        if !other.is_empty() || csr_read {
            class = "yes";
            let _ = write!(reason, "CCR {:04x} written; other CART registers on page {page:02x}: {}{}; ", page << 8 | 0x29, ranges(other), if csr_read { " +CSR read" } else { "" });
        }
    }
    if class == "no" {
        // Pages where the image writes the Execute Enable Register (nn1F) or the CCR: only there
        // do CART-range hits count (a page with neither is RAM or console space for this image).
        let dev_pages: BTreeSet<u16> = rows
            .iter()
            .filter(|(k, r)| r.real() && k.2 == 'W' && cart_page(k.0) && k.0 & 0xFF == 0x1F)
            .map(|(k, _)| k.0 >> 8)
            .chain(ccr_pages.iter().copied())
            .collect();
        let all_touch: Vec<u16> = addrs.iter().copied().filter(|&a| is_cart_reg(a)).collect();
        let cart_touch: Vec<u16> = all_touch.iter().copied().filter(|a| dev_pages.contains(&(a >> 8))).collect();
        let imm_ctl: Vec<u16> = imm_addrs.iter().copied().filter(|&a| is_cart_ctl(a)).collect();
        if !ccr_pages.is_empty() {
            class = "unclear";
            let _ = write!(reason, "CCR written but no other CART register reached: {}; ", ranges(cart_touch));
        } else if !cart_touch.is_empty() {
            class = "unclear";
            let _ = write!(reason, "CART-range access without a CCR write: {}; ", ranges(cart_touch));
        } else if !imm_ctl.is_empty() {
            class = "unclear";
            let _ = write!(reason, "only word constants in the CART control range: {}; ", ranges(imm_ctl));
        } else if !all_touch.is_empty() {
            let _ = write!(reason, "CART-range addresses {} touched only on a page with no EER or CCR write; ", ranges(all_touch));
        } else {
            reason.push_str("no access to nn00-nn2B or nn3A-nn3D on pages 09/0F/12; ");
        }
    }
    let wd: Vec<String> = runs.iter().map(|r| r.watchdog_resets.to_string()).collect();
    let il: Vec<String> = runs.iter().map(|r| r.illegal.to_string()).collect();
    let unlogged: Vec<u16> = runs.iter().flat_map(|r| r.unlogged.iter().copied()).collect();
    let sp: Vec<String> = runs.iter().filter_map(|r| r.sp_window.map(|(a, b)| format!("{a:04x}-{b:04x}"))).collect();
    let notes: Vec<String> = [
        (!sweep_addrs.is_empty()).then(|| format!("sweeps over {}", ranges(sweep_addrs.iter().copied()))),
        runs.iter().any(|r| r.watchdog_resets > 0).then(|| format!("watchdog resets {}", wd.join("/"))),
        runs.iter().any(|r| r.illegal > 0).then(|| format!("illegal {}", il.join("/"))),
        (!sp.is_empty()).then(|| format!("SP in window {}", sp.join(","))),
        (!unlogged.is_empty()).then(|| format!("UNLOGGED window writes {}", ranges(unlogged))),
    ]
    .into_iter()
    .flatten()
    .collect();
    reason.push_str(&notes.join("; "));
    let instr: Vec<String> = runs.iter().map(|r| r.instructions.to_string()).collect();
    // CCR written during the idle run (the strategy's own initialisation, no host).
    let init_idle = {
        let mut v: BTreeSet<String> = BTreeSet::new();
        for (&(a, pc, rw), acc) in &runs[0].accs {
            if rw == 'W' && !sweep_pcs.contains(&(pc, rw)) && cart_page(a) && (a & 0xFF == 0x29 || (a & 0xFF == 0x28 && acc.size >= 2)) {
                for &x in &acc.vals {
                    let b = if a & 0xFF == 0x29 { x as u8 } else { (x >> 8) as u8 };
                    v.insert(format!("{a:04x}@{pc:04x}={b:02x}"));
                }
            }
        }
        dash(v.into_iter().collect::<Vec<_>>().join(","))
    };
    let ext_forced = runs.get(2).map_or(0, |r| r.ext_forced);
    let ext_taken = runs.get(2).map_or(0, |r| r.interrupts[4]);
    // Synthetic-host run: UART transmit buffer (0901) and CCR writes that change the value, in
    // time order, with the time in ms from reset.
    let handshake = match runs.get(3) {
        None => "-".to_string(),
        Some(r) => {
            let mut v: Vec<String> = Vec::new();
            for &(t, a, pc, val, size) in &r.events {
                let (name, b) = match (a & 0xFF, size) {
                    (0x01, _) => ("UTB", val as u8),
                    (0x29, _) => ("CCR", val as u8),
                    (0x28, s) if s >= 2 => ("CCR", (val >> 8) as u8),
                    _ => continue,
                };
                v.push(format!("{}ms:{name}@{pc:04x}={b:02x}", t * 1000 / STATES_PER_SECOND));
            }
            format!("{} [{}/{}]", dash(v.join(",")), r.ext_forced, r.interrupts[4])
        }
    };
    let scan = format!(
        "{key}\t{}\t{}\t{}\t{}\t{static_hits}\t{static_imm}\t{dyn_hits}\t{dyn_total}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{class}\t{}\n",
        e.path,
        e.source,
        e.folder,
        if is65 { "8065" } else { "8061" },
        dash(ranges(addrs.iter().copied())),
        dash(cart_regs.into_iter().collect::<Vec<_>>().join(",")),
        dash(ccr.into_iter().collect::<Vec<_>>().join(",")),
        dash(mask.into_iter().collect::<Vec<_>>().join("+")),
        pages_s,
        vec_text(isr_mask),
        dash(first_s.join(",")),
        dash(ranges(imm_addrs.iter().copied())),
        instr.join("/"),
        if is65 { "-".into() } else { format!("{ext_forced}/{ext_taken}") },
        init_idle,
        handshake,
        reason.trim_end_matches("; "),
    );

    let mut acc = String::new();
    for (&(a, pc, rw), r) in &rows {
        // 8065 images: sweep rows (RAM clears and tests) are summarised in scan-8065.tsv only.
        if is65 && r.sweep {
            continue;
        }
        let vals: Vec<String> = r.vals.iter().map(|&v| hexv(v, r.size)).collect();
        let _ = writeln!(
            acc,
            "{key}\t{}\t{a:04x}\t{}\t{pc:04x}\t{rw}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            e.path,
            reg_name(a),
            r.size,
            dash(r.smode.clone()),
            dash(r.via.clone()),
            r.sconst.map_or("-".into(), |c| format!("{c:x}")),
            r.n[0],
            r.n[1],
            r.n[2],
            r.n[3],
            r.first_val.map_or("-".into(), |v| hexv(v, r.size)),
            if r.first_val.is_some() { hexv(r.last_val, r.size) } else { "-".into() },
            dash(vals.join(",")),
            if r.first_val.is_some() { vec_text(r.ctx) } else { "-".into() },
            vec_text(r.sisr as u16),
            if r.sweep { "sweep" } else { "-" },
            r.dis,
        );
    }
    Out { scan, acc, key, class: class.into() }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let family = args.get(1).cloned().unwrap_or_else(|| "eec-iv".into());
    let f = |i: usize, d: f64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let secs = [f(2, 8.0), f(3, 30.0), f(4, 8.0)];
    let filter = args.get(5).cloned();
    let golden = golden();
    let mut imgs = catalog(&family);
    if let Some(f) = &filter {
        imgs.retain(|e| e.path.contains(f.as_str()));
    }
    let n = imgs.len();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Out>>> = Mutex::new((0..n).map(|_| None).collect());
    let workers = std::thread::available_parallelism().map_or(8, |x| x.get());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= n {
                    break;
                }
                let o = one(&imgs[i], &golden, secs);
                eprintln!("{:3}/{n} {} {}", i + 1, imgs[i].path, o.class);
                results.lock().unwrap()[i] = Some(o);
            });
        }
    });
    let results: Vec<Out> = results.into_inner().unwrap().into_iter().map(|o| o.unwrap()).collect();

    let scan_head = "key\tpath\tsource\tfolder\tcpu\tstatic_hits\tstatic_imm\tdyn_hits\tdyn_accesses\taddresses\tcart_regs\tccr_writes\tmask_option\tram_pages\tisr\tfirst_pcs\timm_constants\tinstructions\text_forced/taken\tccr_init_idle\thandshake\tclass\treason\n";
    let acc_head = "key\tpath\taddr\treg\tpc\trw\tsize\tstatic\tvia\tstatic_value\tn_idle\tn_hsi3\tn_ext\tn_host\tfirst\tlast\tvalues\tdyn_ctx\tstatic_isr\tsweep\tdisassembly\n";
    let mut scan = String::from(scan_head);
    let mut acc = String::from(acc_head);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| (results[a].key.as_str(), imgs[a].path.as_str()).cmp(&(results[b].key.as_str(), imgs[b].path.as_str())));
    for &i in &order {
        scan.push_str(&results[i].scan);
        acc.push_str(&results[i].acc);
    }
    if filter.is_none() {
        let (sn, an) = if family == "eec-iv" {
            assert_eq!(n, 113, "expected 113 eec-iv rows");
            ("scan.tsv", "accesses.tsv")
        } else {
            ("scan-8065.tsv", "accesses-8065.tsv")
        };
        std::fs::write(out_dir().join(sn), &scan).unwrap();
        std::fs::write(out_dir().join(an), &acc).unwrap();
        eprintln!("wrote {sn}, {an} in {}", out_dir().display());
    } else {
        print!("{scan}");
        print!("{acc}");
    }
    // Per-strategy summary.
    let mut by: BTreeMap<String, (usize, BTreeMap<String, usize>)> = BTreeMap::new();
    for r in &results {
        let e = by.entry(r.key.clone()).or_default();
        e.0 += 1;
        *e.1.entry(r.class.clone()).or_default() += 1;
    }
    let mut tot: BTreeMap<String, usize> = BTreeMap::new();
    for (k, (cnt, cl)) in &by {
        let s: Vec<String> = cl.iter().map(|(c, n)| format!("{c}={n}")).collect();
        println!("SUMMARY\t{k}\t{cnt}\t{}", s.join(" "));
        for (c, n) in cl {
            *tot.entry(c.clone()).or_default() += n;
        }
    }
    println!("TOTAL\t{n} images\t{} keys\t{tot:?}", by.len());
}
