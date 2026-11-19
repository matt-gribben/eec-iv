//! Static survey of EEC-V (8065) images using the 8061 decoder from eec-emu.
use eec_emu::decode::{decode, Kind};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

struct Img {
    banks: BTreeMap<u8, Vec<u8>>, // bank -> 64 KiB (0x0000..0xFFFF)
}
impl Img {
    fn rd(&self, b: u8, a: u16) -> u8 {
        self.banks.get(&b).map(|v| v[a as usize]).unwrap_or(0xFF)
    }
}

fn load(path: &str, order: &[u8]) -> Img {
    let d = std::fs::read(path).unwrap();
    let mut banks = BTreeMap::new();
    if d.len() == 114688 {
        for (i, &b) in order.iter().enumerate() {
            let mut v = vec![0xFFu8; 0x10000];
            v[0x2000..].copy_from_slice(&d[i * 0xE000..(i + 1) * 0xE000]);
            banks.insert(b, v);
        }
    } else if d.len() == 262144 {
        for (i, &b) in order.iter().enumerate() {
            banks.insert(b, d[i * 0x10000..(i + 1) * 0x10000].to_vec());
        }
    } else {
        panic!("size");
    }
    Img { banks }
}

#[derive(Default)]
struct Stats {
    insns: usize,
    illegal: BTreeMap<(u8, u16), u8>,
    rombank: BTreeMap<u8, usize>,
    bankn: BTreeMap<u8, usize>,
    retei: usize,
    alt: usize,
    xbank: BTreeMap<(u8, u8), usize>,
    missing_bank_targets: BTreeSet<u8>,
}

/// Recursive descent. `m8065`: treat 10 nn / F4-F6,FD / FE+stack as 8065.
fn walk(img: &Img, roots: &[(u8, u16)], m8065: bool, follow_xbank: bool) -> (Stats, BTreeSet<(u8, u16)>) {
    let mut st = Stats::default();
    let mut seen = BTreeSet::new();
    let mut q: VecDeque<(u8, u16)> = roots.iter().cloned().collect();
    while let Some((bank, mut pc)) = q.pop_front() {
        loop {
            if pc < 0x2000 || seen.contains(&(bank, pc)) || !img.banks.contains_key(&bank) {
                break;
            }
            seen.insert((bank, pc));
            let mut rb: Option<u8> = None;
            let mut p = pc;
            let op0 = img.rd(bank, p);
            if m8065 && op0 == 0x10 {
                let n = img.rd(bank, p.wrapping_add(1)) & 0x0F;
                *st.rombank.entry(n).or_default() += 1;
                rb = Some(n);
                p = p.wrapping_add(2);
            }
            let op = img.rd(bank, p);
            if m8065 && matches!(op, 0xF4 | 0xF5 | 0xF6 | 0xFD) {
                let n = match op { 0xF4 => 0, 0xF5 => 1, 0xF6 => 2, _ => 3 };
                *st.bankn.entry(n).or_default() += 1;
                st.insns += 1;
                pc = p.wrapping_add(1);
                continue;
            }
            if m8065 && op == 0xFE {
                let nx = img.rd(bank, p.wrapping_add(1));
                if matches!(nx, 0xC8..=0xCF | 0xF0..=0xF3 | 0xEF | 0x28..=0x2F) {
                    st.alt += 1;
                }
            }
            let ins = decode(p, |a| img.rd(bank, a));
            st.insns += 1;
            let next = p.wrapping_add(ins.len as u16);
            let tb = rb.unwrap_or(bank);
            let mut push = |q: &mut VecDeque<(u8, u16)>, st: &mut Stats, t: u16| {
                if tb != bank {
                    *st.xbank.entry((bank, tb)).or_default() += 1;
                    if !img.banks.contains_key(&tb) {
                        st.missing_bank_targets.insert(tb);
                    }
                    if !follow_xbank {
                        return;
                    }
                }
                q.push_back((tb, t));
            };
            match ins.kind {
                Kind::Illegal(o) => {
                    st.illegal.insert((bank, p), o);
                    break;
                }
                Kind::Skip => {
                    q.push_back((bank, p.wrapping_add(2)));
                    pc = next;
                }
                Kind::Sjmp { target } | Kind::Jump { target } => {
                    push(&mut q, &mut st, target);
                    break;
                }
                Kind::Scall { target } | Kind::Call { target } => {
                    push(&mut q, &mut st, target);
                    pc = next;
                }
                Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => {
                    push(&mut q, &mut st, target);
                    pc = next;
                }
                Kind::Ret => break,
                Kind::Reti => {
                    if m8065 {
                        st.retei += 1;
                    }
                    break;
                }
                _ => pc = next,
            }
        }
    }
    (st, seen)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let order: Vec<u8> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let boot: u8 = args[3].parse().unwrap();
    let img = load(path, &order);
    // 1) pure 8061 decode of the boot-bank reset path, no cross-bank following
    let (s61, _) = walk(&img, &[(boot, 0x2000)], false, false);
    let first_ill = s61.illegal.iter().next().map(|((b, a), o)| format!("{}:{:04x}={:02x}", b, a, o));
    let all61: Vec<String> = s61.illegal.iter().map(|((b, a), o)| format!("{}:{:04x}={:02x}", b, a, o)).collect(); let _ = first_ill; println!("8061-reset-path insns={} stops={:?}", s61.insns, all61);
    // 2) 8065-aware, reset + all vectors of every bank, follow cross-bank
    let mut roots = vec![(boot, 0x2000u16)];
    for (&b, _) in &img.banks {
        roots.push((b, 0x2000));
        for k in 0..40u16 {
            let lo = img.rd(b, 0x2010 + 2 * k) as u16;
            let hi = img.rd(b, 0x2011 + 2 * k) as u16;
            roots.push((b, lo | hi << 8));
        }
    }
    let (s65, seen) = walk(&img, &roots, true, true);
    let mut per_bank: BTreeMap<u8, usize> = BTreeMap::new();
    for (b, _) in &seen {
        *per_bank.entry(*b).or_default() += 1;
    }
    println!("8065-aware insns={} per_bank={:?}", s65.insns, per_bank);
    println!("  ROMBANK n->count {:?}", s65.rombank);
    println!("  BANKn {:?} RETEI={} ALT={}", s65.bankn, s65.retei, s65.alt);
    println!("  xbank (from,to)->n {:?} missing_banks={:?}", s65.xbank, s65.missing_bank_targets);
    let ills: Vec<String> = s65.illegal.iter().take(12).map(|((b, a), o)| format!("{}:{:04x}={:02x}", b, a, o)).collect();
    println!("  illegal stops={} sample={:?}", s65.illegal.len(), ills);
}
