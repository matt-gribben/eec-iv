//! Static 8065-aware census of an EEC-V image: recursive-descent walk per file slot from
//! 0x2000 and the 40 vectors (0x2010-0x205F), counting 8065-only opcodes.
//! ROMBANK (10 nn) is treated as a 2-byte prefix; BANKn (F4/F5/F6/FD) as 1-byte ops;
//! F1 as RETEI (terminator); FE + stack op as ALT.
use eec_emu::decode::{decode, AOp, Kind};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn slots(d: &[u8]) -> Vec<Vec<u8>> {
    let mut v = vec![];
    if d.len() % 0x10000 == 0 {
        for b in 0..d.len() / 0x10000 {
            let mut m = vec![0u8; 0x10000];
            m.copy_from_slice(&d[b * 0x10000..(b + 1) * 0x10000]);
            v.push(m);
        }
    } else {
        for b in 0..d.len() / 0xE000 {
            let mut m = vec![0xFFu8; 0x10000];
            m[0x2000..].copy_from_slice(&d[b * 0xE000..(b + 1) * 0xE000]);
            v.push(m);
        }
    }
    v
}

#[derive(Default, Debug)]
struct Census {
    insns: usize,
    rombank: BTreeMap<u8, usize>,
    rombank_follow: BTreeMap<String, usize>,
    bankn: BTreeMap<u8, usize>,
    retei: usize,
    alt: BTreeMap<u8, usize>,
    signed_muldiv: usize,
    norm: usize,
    illegal: BTreeMap<u8, usize>,
    sfr_direct: BTreeMap<u8, usize>,
    xbank_targets: BTreeSet<(u8, u16)>,
    first: BTreeMap<String, u16>,
}

fn is_stack_op(b: u8) -> bool {
    matches!(b, 0xC8..=0xCF | 0xEF | 0x28..=0x2F | 0xF0 | 0xF1 | 0xF2 | 0xF3)
}

fn walk(m: &[u8], starts: &[u16]) -> Census {
    let mut c = Census::default();
    let mut seen = vec![false; 0x10000];
    let mut q: VecDeque<u16> = starts.iter().copied().collect();
    let rd = |a: u16| m[a as usize];
    while let Some(mut pc) = q.pop_front() {
        loop {
            if pc < 0x2000 || seen[pc as usize] {
                break;
            }
            let start = pc;
            seen[pc as usize] = true;
            let mut rb: Option<u8> = None;
            let op0 = rd(pc);
            if op0 == 0x10 {
                let n = rd(pc.wrapping_add(1));
                *c.rombank.entry(n).or_default() += 1;
                c.first.entry("ROMBANK".into()).or_insert(start);
                rb = Some(n);
                pc = pc.wrapping_add(2);
            }
            let op = rd(pc);
            match op {
                0xF4 | 0xF5 | 0xF6 | 0xFD => {
                    *c.bankn.entry(op).or_default() += 1;
                    c.first.entry(format!("BANK{:02x}", op)).or_insert(start);
                    c.insns += 1;
                    pc = pc.wrapping_add(1);
                    continue;
                }
                0xF1 => {
                    c.retei += 1;
                    c.first.entry("RETEI(F1)".into()).or_insert(start);
                    c.insns += 1;
                    break;
                }
                0xFE if is_stack_op(rd(pc.wrapping_add(1))) => {
                    let s = rd(pc.wrapping_add(1));
                    *c.alt.entry(s).or_default() += 1;
                    c.first.entry("ALT".into()).or_insert(start);
                }
                _ => {}
            }
            let alt = op == 0xFE && is_stack_op(rd(pc.wrapping_add(1)));
            let dpc = if alt { pc.wrapping_add(1) } else { pc };
            let ins = decode(dpc, |a| rd(a));
            c.insns += 1;
            if ins.signed {
                c.signed_muldiv += 1;
            }
            let next = dpc.wrapping_add(ins.len as u16);
            if let Some(n) = rb {
                let k = format!("{:?}", ins.kind).split(|ch: char| ch == ' ' || ch == '{' || ch == '(').next().unwrap().to_string();
                *c.rombank_follow.entry(k).or_default() += 1;
            }
            // direct-register references into the 8065 SFR window 0x10-0x23
            let mut note = |r: u8| {
                if (0x10..=0x23).contains(&r) {
                    *c.sfr_direct.entry(r).or_default() += 1;
                }
            };
            match ins.kind {
                Kind::Alu3 { a, b, d, .. } => {
                    if let AOp::Direct(r) = a { note(r) }
                    note(b);
                    note(d);
                }
                Kind::Alu2 { a, b, .. } | Kind::Ld { a, b, .. } | Kind::St { a, b, .. } => {
                    if let AOp::Direct(r) = a { note(r) }
                    note(b);
                }
                Kind::Unary { reg, .. } | Kind::Shift { reg, .. } => note(reg),
                Kind::JBit { reg, .. } => note(reg),
                _ => {}
            }
            match ins.kind {
                Kind::Illegal(o) => {
                    *c.illegal.entry(o).or_default() += 1;
                    break;
                }
                Kind::Norm { .. } => {
                    c.norm += 1;
                    pc = next;
                }
                Kind::Ret | Kind::Reti => break,
                Kind::Sjmp { target } | Kind::Jump { target } => {
                    if let Some(n) = rb {
                        c.xbank_targets.insert((n, target));
                        // ROMBANK + unconditional branch: bank switches one insn after (keep walking target in other bank: not followed here)
                        break;
                    }
                    pc = target;
                }
                Kind::Scall { target } | Kind::Call { target } => {
                    if let Some(n) = rb {
                        c.xbank_targets.insert((n, target));
                    } else {
                        q.push_back(target);
                    }
                    pc = next;
                }
                Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => {
                    if let Some(n) = rb {
                        c.xbank_targets.insert((n, target));
                    } else {
                        q.push_back(target);
                    }
                    pc = next;
                }
                Kind::Skip => {
                    q.push_back(start.wrapping_add(2));
                    pc = next;
                }
                _ => pc = next,
            }
        }
    }
    c
}

fn main() {
    for path in std::env::args().skip(1) {
        let d = std::fs::read(&path).unwrap();
        println!("=== {} ({} bytes)", path.rsplit('/').next().unwrap(), d.len());
        for (i, m) in slots(&d).iter().enumerate() {
            let mut starts = vec![0x2000u16];
            let mut vec_counts: BTreeMap<u16, usize> = BTreeMap::new();
            for k in 0..40u16 {
                let v = m[(0x2010 + 2 * k) as usize] as u16 | (m[(0x2011 + 2 * k) as usize] as u16) << 8;
                *vec_counts.entry(v).or_default() += 1;
                starts.push(v);
            }
            let default = vec_counts.iter().max_by_key(|x| x.1).map(|x| *x.0).unwrap();
            let live: Vec<String> = (0..40u16)
                .filter_map(|k| {
                    let v = m[(0x2010 + 2 * k) as usize] as u16 | (m[(0x2011 + 2 * k) as usize] as u16) << 8;
                    if vec_counts[&v] > 1 && v == default { None } else { Some(format!("{}", k)) }
                })
                .collect();
            let c = walk(m, &starts);
            println!(
                "slot {} hdr {:02x}{:02x}{:02x}: insns {} | ROMBANK {:?} | follow {:?} | BANKn {:?} | RETEI {} | ALT {:?} | signed {} | norm {} | illegal(stop) {:?}",
                i, m[0x2000], m[0x2001], m[0x2002], c.insns, c.rombank, c.rombank_follow, c.bankn, c.retei, c.alt, c.signed_muldiv, c.norm, c.illegal
            );
            println!("   default vector {:04x} (x{}), non-default priorities: [{}]", default, vec_counts[&default], live.join(","));
            println!("   direct refs into 0x10-0x23: {:?}", c.sfr_direct);
            println!("   first sightings: {:?}", c.first);
            let xs: Vec<String> = c.xbank_targets.iter().take(12).map(|(b, t)| format!("{:x}:{:04x}", b, t)).collect();
            println!("   cross-bank targets ({}): {}", c.xbank_targets.len(), xs.join(" "));
        }
    }
}
