//! hwstatic: static census of the I/O instructions in the walked code of EEC-IV (8061) images.
//!
//! usage: hwstatic <list.tsv> <root>   (list rows as for `hwscan run`; prints one block per image)
//!
//! For each image, over the instruction starts of `identity::code_map` (the emulator's code walk):
//! - writes to LSO (SFR 0x02), BIDI (0x03), the A/D command (0x04), the HSI mask (0x0C), the HSO
//!   command (0x0D) and the off-chip port 0x092F, and reads of the HSI sample register (0x0B),
//!   the HSI holding pins (0x0D) and the ports 0x0930 / 0x092F;
//! - for a port written from a register (`ldb R2,Rxx` / `stb Rxx,R2` / `stb Rxx,[R0+92f]`), the
//!   register it is written from;
//! - immediate values loaded straight into those SFRs;
//! - the bits of the HSI sample register that `jb`/`jnb` test directly.
use eec_emu::decode::{AOp, AluOp, Kind};
use eec_emu::identity;
use eec_emu::Bus;
use std::collections::{BTreeMap, BTreeSet};

fn dest(k: &Kind) -> Option<(u16, bool)> {
    // (address, is register-direct)
    match *k {
        Kind::Ld { b, .. } => Some((b as u16, true)),
        Kind::Alu2 { op, b, .. } if op != AluOp::Cmp => Some((b as u16, true)),
        Kind::Alu3 { d, .. } => Some((d as u16, true)),
        Kind::Unary { reg, .. } | Kind::Shift { reg, .. } => Some((reg as u16, true)),
        Kind::St { a: AOp::Direct(x), .. } => Some((x as u16, true)),
        Kind::St { a: AOp::LongIdx(0, d), .. } => Some((d, false)),
        Kind::St { a: AOp::ShortIdx(0, d), .. } => Some((d as i16 as u16, false)),
        Kind::Pop { a: AOp::Direct(x) } => Some((x as u16, true)),
        _ => None,
    }
}

fn src_reg(k: &Kind) -> Option<u8> {
    match *k {
        Kind::Ld { a: AOp::Direct(r), .. } => Some(r),
        Kind::St { b, .. } => Some(b),
        _ => None,
    }
}

fn reads_addr(k: &Kind) -> Vec<u16> {
    let mut v = Vec::new();
    let mut op = |a: AOp| match a {
        AOp::Direct(x) => v.push(x as u16),
        AOp::LongIdx(0, d) => v.push(d),
        AOp::ShortIdx(0, d) => v.push(d as i16 as u16),
        _ => {}
    };
    match *k {
        Kind::Ld { a, .. } => op(a),
        Kind::Alu2 { a, b, .. } | Kind::Alu3 { a, b, .. } => {
            op(a);
            op(AOp::Direct(b));
        }
        Kind::JBit { reg, .. } => op(AOp::Direct(reg)),
        Kind::Push { a } => op(a),
        _ => {}
    }
    v
}

fn hx(s: &BTreeSet<u16>) -> String {
    s.iter().take(12).map(|p| format!("{p:04x}")).collect::<Vec<_>>().join(",")
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let list = std::fs::read_to_string(&a[1]).unwrap();
    let root = &a[2];
    for line in list.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let (key, path) = (f[0], f[1]);
        let rom = std::fs::read(format!("{root}/{path}")).unwrap();
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() || bus.x65.is_some() {
            println!("image\t{key}\t{path}\tskipped (8065 or not loadable)");
            continue;
        }
        let map = identity::code_map(&bus);
        let ins: Vec<_> = map.starts().map(|x| eec_emu::decode(x, |y| bus.peek8(y))).collect();
        println!("image\t{key}\t{path}\twalked={}", ins.len());
        // ports written and their image registers
        let ports: [(u16, &str); 7] = [(0x02, "lso"), (0x03, "bidi"), (0x04, "adcmd"), (0x0C, "hsimask"), (0x0D, "hsocmd"), (0x092F, "p092f"), (0x0930, "p0930")];
        let mut images: BTreeMap<&str, BTreeSet<u8>> = BTreeMap::new();
        for (addr, name) in ports.iter() {
            let mut writers = BTreeSet::new();
            let mut imm: BTreeMap<u16, BTreeSet<u16>> = BTreeMap::new();
            let mut readers = BTreeSet::new();
            for i in &ins {
                if let Some((d, _)) = dest(&i.kind) {
                    if d == *addr {
                        writers.insert(i.addr);
                        if let Kind::Ld { a: AOp::Imm(v), .. } = i.kind {
                            imm.entry(v).or_default().insert(i.addr);
                        }
                        if let Some(r) = src_reg(&i.kind) {
                            if r as u16 != *addr && r >= 0x10 {
                                images.entry(name).or_default().insert(r);
                            }
                        }
                    }
                }
                if reads_addr(&i.kind).contains(addr) {
                    readers.insert(i.addr);
                }
            }
            let im: Vec<String> = imm.iter().map(|(v, p)| format!("{v:02x}@{}", hx(p))).collect();
            println!("port\t{name}\twriters={}\treaders={}\timm={}\timage_regs={}", hx(&writers), hx(&readers), im.join(" "), images.get(name).map(|s| s.iter().map(|r| format!("R{r:02x}")).collect::<Vec<_>>().join(",")).unwrap_or_default());
        }
        // HSI sample register bit tests and holding-pin reads
        let mut sample = BTreeSet::new();
        let mut sample_bits: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
        for i in &ins {
            if reads_addr(&i.kind).contains(&0x0B) {
                sample.insert(i.addr);
                if let Kind::JBit { bit, reg: 0x0B, .. } = i.kind {
                    sample_bits.entry(bit).or_default().insert(i.addr);
                }
            }
        }
        println!("hsi_sample\treaders={}\tbits={}", hx(&sample), sample_bits.iter().map(|(b, p)| format!("{b}@{}", hx(p))).collect::<Vec<_>>().join(" "));
    }
}
