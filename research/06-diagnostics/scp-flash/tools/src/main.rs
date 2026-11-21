//! flashscan: look for a flash erase/program routine in an EEC-V (8065) image.
//! Recursive-descent walk (eec-emu's decode_8065 + Bus bank map), then:
//!  A. stores whose address resolves (by local constant tracking) into 0x2000-0xFFFF
//!  B. stores into the external window 0x0400-0x1FFF (histogram by address)
//!  C. stores of flash-command constants to unresolved/flash addresses
//!  D. copy loops (load via [Rx++]/idx + store via [Ry++]/idx inside a backward branch)
//!  E. transfers to < 0x2000 (direct), push+ret indirect transfers
//!  F. raw (unreached-too) sweep: long-indexed-R0 stores to >= 0x2000, at every byte offset
use eec_emu::decode::{AOp, Kind, LdKind, Size};
use eec_emu::{decode_8065, Bus, CpuKind};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Ins = eec_emu::decode::Instr;

const CMDS: &[u16] = &[0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xA0, 0xAA, 0x55, 0xB0, 0xC0, 0xD0, 0xE8];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let verbose = args.iter().any(|a| a == "-v");
    for path in args[1..].iter().filter(|a| !a.starts_with('-')) {
        scan(path, verbose, !args.iter().any(|a| a == "--no-tables"));
    }
}

fn scan(path: &str, verbose: bool, use_tables: bool) {
    let image = std::fs::read(path).unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&image).unwrap();
    assert_eq!(bus.kind(), CpuKind::I8065, "{path}: not 8065");
    let banks: Vec<u8> = bus.image.as_ref().unwrap().bank_map.clone();
    let rd = |b: u8, a: u16| bus.peek65(b, a);

    // ---- walk
    let mut seen: BTreeMap<(u8, u16), Ins> = BTreeMap::new();
    let mut labels: BTreeSet<(u8, u16)> = BTreeSet::new();
    let mut q: VecDeque<(u8, u16)> = VecDeque::new();
    for &b in &banks {
        q.push_back((b, 0x2000));
        for v in (0x2010u16..0x2060).step_by(2) {
            let t = rd(b, v) as u16 | (rd(b, v + 1) as u16) << 8;
            if t >= 0x2000 {
                q.push_back((b, t));
            }
        }
    }
    let mut illegal = 0usize;
    let mut low_targets: Vec<(u8, u16, u16)> = vec![];
    let mut tried_tables: BTreeSet<(u8, u16)> = BTreeSet::new();
    let mut ntables = 0usize;
    loop {
    while let Some((bank, mut pc)) = q.pop_front() {
        labels.insert((bank, pc));
        loop {
            if pc < 0x2000 || !banks.contains(&bank) || seen.contains_key(&(bank, pc)) {
                break;
            }
            let ins = decode_8065(pc, |a| rd(bank, a));
            seen.insert((bank, pc), ins);
            let next = pc.wrapping_add(ins.len as u16);
            let tb = ins.rombank.unwrap_or(bank);
            let mut push_t = |t: u16, q: &mut VecDeque<(u8, u16)>| {
                if t < 0x2000 {
                    low_targets.push((bank, pc, t));
                } else {
                    q.push_back((tb, t));
                }
            };
            match ins.kind {
                Kind::Illegal(_) => {
                    illegal += 1;
                    break;
                }
                Kind::Sjmp { target } | Kind::Jump { target } => {
                    push_t(target, &mut q);
                    break;
                }
                Kind::Scall { target } | Kind::Call { target } => push_t(target, &mut q),
                Kind::Jcc { target, .. } | Kind::Djnz { target, .. } | Kind::JBit { target, .. } => push_t(target, &mut q),
                Kind::Push { a: AOp::Imm(v) } if v >= 0x2000 => q.push_back((bank, v)),
                Kind::Ret | Kind::Reti | Kind::Retei => break,
                Kind::Skip => {
                    q.push_back((bank, pc.wrapping_add(1)));
                    pc = pc.wrapping_add(2);
                    continue;
                }
                _ => {}
            }
            pc = next;
        }
    }
    if !use_tables { break; }
    // table discovery: word immediates / long-index displacements >= 0x2060 in reached code
    let mut bases: Vec<(u8, u16)> = vec![];
    for (&(b, _), ins) in &seen {
        let tb = ins.rombank.unwrap_or(b);
        let v = match ins.kind {
            Kind::Ld { a: AOp::Imm(v), kind: LdKind::Ldw, .. } | Kind::Alu2 { a: AOp::Imm(v), size: Size::Word, .. } | Kind::Alu3 { a: AOp::Imm(v), size: Size::Word, .. } => Some(v),
            Kind::Ld { a: AOp::LongIdx(_, v), .. } | Kind::Alu2 { a: AOp::LongIdx(_, v), .. } | Kind::Push { a: AOp::LongIdx(_, v) } => Some(v),
            _ => None,
        };
        if let Some(v) = v { if v >= 0x2060 && tried_tables.insert((tb, v)) { bases.push((tb, v)); } }
    }
    for (tb, base) in bases {
        let mut n = 0; let mut cand: Vec<(u8,u16)> = vec![];
        for i in 0..64u16 {
            let wa = base.wrapping_add(2 * i);
            if wa < base { break; }
            let t = rd(tb, wa) as u16 | (rd(tb, wa.wrapping_add(1)) as u16) << 8;
            if t < 0x2060 { break; }
            // plausibility: 6 instructions decode with no illegal and t not mid-instruction of reached code
            let mut p = t; let mut ok = true;
            for _ in 0..6 { let i2 = decode_8065(p, |a| rd(tb, a)); if matches!(i2.kind, Kind::Illegal(_)) { ok = false; break; } if matches!(i2.kind, Kind::Ret | Kind::Sjmp{..} | Kind::Jump{..}) { break; } p = p.wrapping_add(i2.len as u16); }
            if !ok { break; }
            n += 1;
            if !seen.contains_key(&(tb, t)) { cand.push((tb, t)); }
        }
        if n >= 2 { ntables += 1; q.extend(cand); }
    }
    if q.is_empty() { break; }
    }
    let total: usize = banks.len() * 0xE000;
    let covered: usize = seen.values().map(|i| i.len as usize).sum();
    println!("\n=== {path}  banks {:x?}  reached {} insns, {:.1}% of bytes, {} illegal stops, {} branches to <0x2000, tables {}",
        banks, seen.len(), 100.0 * covered as f64 / total as f64, illegal, low_targets.len(), ntables);
    for (b, pc, t) in &low_targets {
        println!("  E-direct: {b:x}:{pc:04x} -> {t:04x}  {}", seen[&(*b, *pc)]);
    }

    // ---- per-bank linear pass with constant tracking
    let mut st_flash: Vec<String> = vec![];
    let mut st_ext: BTreeMap<u16, usize> = BTreeMap::new();
    let mut st_ext_sites: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    let mut st_cmd: Vec<String> = vec![];
    let mut copy_loops: Vec<String> = vec![];
    let mut push_ret: Vec<String> = vec![];
    let mut ld_flash_ptr: Vec<String> = vec![];
    let keys: Vec<(u8, u16)> = seen.keys().cloned().collect();
    let mut k: BTreeMap<u8, u8> = BTreeMap::new(); // byte reg -> const
    let mut prev: Option<(u8, u16)> = None;
    let mut recent: VecDeque<(u8, u16)> = VecDeque::new();
    for &(b, a) in &keys {
        let ins = seen[&(b, a)];
        // reset constants at labels or discontinuity
        let contiguous = prev.map_or(false, |(pb, pa)| pb == b && pa.wrapping_add(seen[&(pb, pa)].len as u16) == a);
        if labels.contains(&(b, a)) || !contiguous {
            k.clear();
            recent.clear();
        }
        prev = Some((b, a));
        recent.push_back((b, a));
        if recent.len() > 12 {
            recent.pop_front();
        }
        let w = |k: &BTreeMap<u8, u8>, r: u8| -> Option<u16> {
            if r == 0 {
                return Some(0);
            }
            Some(*k.get(&r)? as u16 | (*k.get(&(r | 1))? as u16) << 8)
        };
        let bv = |k: &BTreeMap<u8, u8>, r: u8, s: Size| -> Option<u16> {
            match s {
                Size::Byte => if r == 0 { Some(0) } else { k.get(&r).map(|&v| v as u16) },
                _ => w(k, r & 0xFE),
            }
        };
        let ea = |k: &BTreeMap<u8, u8>, op: AOp| -> Option<u16> {
            match op {
                AOp::Indirect(r) | AOp::IndirectInc(r) => w(k, r),
                AOp::ShortIdx(r, d) => w(k, r).map(|v| v.wrapping_add(d as i16 as u16)),
                AOp::LongIdx(r, d) => w(k, r).map(|v| v.wrapping_add(d)),
                _ => None,
            }
        };
        let site = format!("{b:x}:{a:04x}{} {}", if ins.rombank.is_some() { "" } else { "" }, ins);
        match ins.kind {
            Kind::St { size, a: op, b: src } => {
                if let Some(addr) = ea(&k, op) {
                    if addr >= 0x2000 {
                        st_flash.push(format!("{site}   ; EA={addr:04x} val={:?}", bv(&k, src, size).map(|v| format!("{v:x}"))));
                    } else if addr >= 0x0400 {
                        *st_ext.entry(addr).or_default() += 1;
                        st_ext_sites.entry(addr).or_default().push(site.clone());
                    }
                }
                let val = bv(&k, src, size);
                if let Some(v) = val {
                    let resolved = ea(&k, op);
                    let indirect = !matches!(op, AOp::Direct(_));
                    if indirect && CMDS.contains(&(v & 0xFF)) && (size == Size::Byte || v <= 0xFF || v == 0xD0D0 || v == 0x2020)
                        && resolved.map_or(true, |x| x >= 0x2000)
                    {
                        st_cmd.push(format!("{site}   ; val={v:x} EA={:?}", resolved.map(|x| format!("{x:04x}"))));
                    }
                }
            }
            Kind::Ret => {
                if let Some(&(pb, pa)) = recent.iter().rev().nth(1) {
                    if let Kind::Push { a: op } = seen[&(pb, pa)].kind {
                        if !matches!(op, AOp::Imm(_)) {
                            push_ret.push(format!("{pb:x}:{pa:04x} {} ; ret", seen[&(pb, pa)]));
                        }
                    }
                }
            }
            Kind::Djnz { target, .. } | Kind::Jcc { target, .. } | Kind::Sjmp { target } | Kind::JBit { target, .. }
                if target < a && a - target < 0x40 =>
            {
                let body: Vec<Ins> = seen.range((b, target)..=(b, a)).map(|(_, i)| *i).collect();
                let has_ld = body.iter().any(|i| matches!(i.kind, Kind::Ld { a: AOp::IndirectInc(_) | AOp::LongIdx(..) | AOp::ShortIdx(..) | AOp::Indirect(_), .. }));
                let has_st = body.iter().any(|i| matches!(i.kind, Kind::St { a: AOp::IndirectInc(_) | AOp::LongIdx(..) | AOp::ShortIdx(..) | AOp::Indirect(_), .. }));
                if has_ld && has_st {
                    let txt: Vec<String> = body.iter().map(|i| format!("{:04x} {}", i.addr, i)).collect();
                    copy_loops.push(format!("{b:x}:{target:04x}-{a:04x}: {}", txt.join(" | ")));
                }
            }
            _ => {}
        }
        // update constants
        let kill = |k: &mut BTreeMap<u8, u8>, r: u8, s: Size| {
            k.remove(&r);
            if s != Size::Byte {
                k.remove(&(r | 1));
                k.remove(&(r & 0xFE));
            }
            if s == Size::Dword {
                k.remove(&(r + 2));
                k.remove(&(r + 3));
            }
        };
        match ins.kind {
            Kind::Ld { kind, a: AOp::Imm(v), b: r } => match kind {
                LdKind::Ldw => {
                    k.insert(r, v as u8);
                    k.insert(r | 1, (v >> 8) as u8);
                    if v >= 0x2000 && v < 0xFF00 && false {
                        ld_flash_ptr.push(site.clone());
                    }
                }
                LdKind::Ldb => {
                    k.insert(r, v as u8);
                }
                LdKind::Ldzbw => {
                    k.insert(r, v as u8);
                    k.insert(r | 1, 0);
                }
                LdKind::Ldsbw => {
                    k.insert(r, v as u8);
                    k.insert(r | 1, if v & 0x80 != 0 { 0xFF } else { 0 });
                }
            },
            Kind::Ld { kind, b: r, .. } => kill(&mut k, r, if kind == LdKind::Ldb { Size::Byte } else { Size::Word }),
            Kind::Alu2 { op, size, b: r, a: AOp::Imm(v) } if matches!(op, eec_emu::decode::AluOp::Add) && w(&k, r).is_some() && size == Size::Word => {
                let nv = w(&k, r).unwrap().wrapping_add(v);
                k.insert(r, nv as u8);
                k.insert(r | 1, (nv >> 8) as u8);
            }
            Kind::Alu2 { op, size, b: r, .. } => {
                if !matches!(op, eec_emu::decode::AluOp::Cmp) {
                    let s = if matches!(op, eec_emu::decode::AluOp::Mul | eec_emu::decode::AluOp::Div) { Size::Dword } else { size };
                    kill(&mut k, r, s)
                }
            }
            Kind::Alu3 { op, size, d, .. } => {
                let s = if matches!(op, eec_emu::decode::AluOp::Mul) { Size::Dword } else { size };
                kill(&mut k, d, s)
            }
            Kind::Unary { size, reg, .. } | Kind::Shift { size, reg, .. } => kill(&mut k, reg, size),
            Kind::Pop { a: AOp::Direct(r) } => kill(&mut k, r, Size::Word),
            Kind::Call { .. } | Kind::Scall { .. } | Kind::Bank(_) => k.clear(),
            _ => {}
        }
        if let Kind::St { a: AOp::Direct(r), size, .. } = ins.kind {
            kill(&mut k, r, size);
        }
        // [Rx++] modifies Rx
        let inc = match ins.kind {
            Kind::Ld { a: AOp::IndirectInc(r), .. } | Kind::St { a: AOp::IndirectInc(r), .. } | Kind::Alu2 { a: AOp::IndirectInc(r), .. } | Kind::Alu3 { a: AOp::IndirectInc(r), .. } | Kind::Push { a: AOp::IndirectInc(r) } | Kind::Pop { a: AOp::IndirectInc(r) } => Some(r),
            _ => None,
        };
        if let Some(r) = inc {
            kill(&mut k, r, Size::Word);
        }
    }
    println!("  A. stores resolved into 0x2000-0xFFFF: {}", st_flash.len());
    for s in &st_flash {
        println!("     {s}");
    }
    println!("  B. stores resolved into 0x0400-0x1FFF: {} sites over {} addresses", st_ext.values().sum::<usize>(), st_ext.len());
    if verbose {
        for (addr, n) in &st_ext {
            println!("     {addr:04x} x{n}  e.g. {}", st_ext_sites[addr][0]);
        }
    } else {
        let s: Vec<String> = st_ext.iter().map(|(a, n)| format!("{a:04x}x{n}")).collect();
        println!("     {}", s.join(" "));
    }
    println!("  C. flash-command constants stored via pointer (EA unresolved or >=0x2000): {}", st_cmd.len());
    for s in &st_cmd {
        println!("     {s}");
    }
    println!("  D. copy loops: {}", copy_loops.len());
    for s in &copy_loops {
        println!("     {s}");
    }
    println!("  E. push <non-imm>; ret (indirect transfers): {}", push_ret.len());
    for s in &push_ret {
        println!("     {s}");
    }

    // ---- raw sweep: every byte offset, every bank
    let mut raw: Vec<String> = vec![];
    for &b in &banks {
        for a in 0x2000u32..0x10000 {
            let a = a as u16;
            let op = rd(b, a);
            let (o, base) = if op == 0x10 { (rd(b, a.wrapping_add(2)), a.wrapping_add(2)) } else { (op, a) };
            if matches!(o, 0xC3 | 0xC7) && rd(b, base.wrapping_add(1)) == 0x01 {
                let t = rd(b, base.wrapping_add(2)) as u16 | (rd(b, base.wrapping_add(3)) as u16) << 8;
                if t >= 0x2000 {
                    let reached = seen.contains_key(&(b, a));
                    let ins = decode_8065(a, |x| rd(b, x));
                    raw.push(format!("{b:x}:{a:04x} {}{}", ins, if reached { "  [REACHED]" } else { "" }));
                }
            }
        }
    }
    let mut r_rb: Vec<String> = vec![]; let mut r_pr: Vec<String> = vec![]; let mut r_low: Vec<String> = vec![]; let mut r_amd: Vec<String> = vec![];
    for &b in &banks {
        for a in 0x2000u32..0xFFFC {
            let a = a as u16;
            let (b0, b1, b2) = (rd(b, a), rd(b, a + 1), rd(b, a + 2));
            let reached = seen.contains_key(&(b, a));
            let tag = if reached { "  [REACHED]" } else { "" };
            let dis = || decode_8065(a, |x| rd(b, x));
            if b0 == 0x10 && matches!(b2, 0xC0 | 0xC2 | 0xC3 | 0xC4 | 0xC6 | 0xC7) { r_rb.push(format!("{b:x}:{a:04x} {}{tag}", dis())); }
            if (b0 == 0xC8 && b2 == 0xF0) || (matches!(b0, 0xCA) && b2 == 0xF0) { r_pr.push(format!("{b:x}:{a:04x} {} ; ret{tag}", dis())); }
            if matches!(b0, 0xE7 | 0xEF) { let t = (a.wrapping_add(3)).wrapping_add(b1 as u16 | (b2 as u16) << 8); if t < 0x2000 { r_low.push(format!("{b:x}:{a:04x} {}{tag}", dis())); } }
            if b0 == 0xA1 { let v = b1 as u16 | (b2 as u16) << 8; if matches!(v, 0x5555 | 0x2AAA | 0xAAAA | 0x5554 | 0x0AAA | 0x0555 | 0xAAA8) { r_amd.push(format!("{b:x}:{a:04x} {}{tag}", dis())); } }
        }
    }
    let mut sfr11: Vec<String> = vec![];
    for (&(b, a), ins) in &seen {
        let hit = match ins.kind { Kind::Ld { b: 0x11, .. } => true, Kind::St { a: AOp::Direct(0x11), .. } => true, Kind::Alu2 { b: 0x11, .. } | Kind::Alu3 { d: 0x11, .. } | Kind::Unary { reg: 0x11, .. } => true, _ => false };
        if hit { sfr11.push(format!("{b:x}:{a:04x} {ins}")); }
    }
    println!("  G. raw ROMBANK-prefixed stores: {} ({} reached)", r_rb.len(), r_rb.iter().filter(|s| s.contains("REACHED")).count());
    for s in r_rb.iter().filter(|s| verbose || s.contains("REACHED")) { println!("     {s}"); }
    println!("  H. raw push Rx/[Rx+d]; ret: {} ({} reached)", r_pr.len(), r_pr.iter().filter(|s| s.contains("REACHED")).count());
    for s in r_pr.iter().filter(|s| verbose || s.contains("REACHED")) { println!("     {s}"); }
    println!("  I. raw call/jump (16-bit) to <0x2000: {} ({} reached)", r_low.len(), r_low.iter().filter(|s| s.contains("REACHED")).count());
    for s in r_low.iter().filter(|s| verbose || s.contains("REACHED")) { println!("     {s}"); }
    println!("  J. raw ldw #AMD-unlock-address: {}", r_amd.len());
    for s in &r_amd { println!("     {s}"); }
    println!("  K. reached writes to SFR 0x11 (bank select): {}", sfr11.len());
    for s in &sfr11 { println!("     {s}"); }
    // L. reached ldw #imm,Rx with imm in 0x0400-0x1FFF: candidate RAM-buffer destination pointers
    let mut rambuf: Vec<String> = vec![];
    for (&(b, a), ins) in &seen {
        if let Kind::Ld { kind: LdKind::Ldw, a: AOp::Imm(v), b: r } = ins.kind {
            if (0x0400..0x2000).contains(&v) {
                // look at the next up-to-8 reached instrs for a store through Rr (increment or [Rr+])
                let mut used_as_dst = false; let mut p2 = a.wrapping_add(ins.len as u16);
                for _ in 0..8 {
                    if let Some(i2) = seen.get(&(b, p2)) {
                        if let Kind::St { a: AOp::IndirectInc(rr) | AOp::Indirect(rr) | AOp::ShortIdx(rr, _) | AOp::LongIdx(rr, _), .. } = i2.kind { if rr == r || rr == (r & 0xFE) { used_as_dst = true; break; } }
                        p2 = p2.wrapping_add(i2.len as u16);
                    } else { break; }
                }
                if used_as_dst { rambuf.push(format!("{b:x}:{a:04x} {ins}  ; #{v:04x} -> store dest")); }
            }
        }
    }
    println!("  L. ldw #RAM-window-ptr used as store destination: {}", rambuf.len());
    for s in &rambuf { println!("     {s}"); }
    println!("  F. raw sweep, st/stb [R0+abs>=2000] at any offset: {}", raw.len());
    for s in raw.iter().filter(|s| verbose || s.contains("REACHED")) {
        println!("     {s}");
    }
}
