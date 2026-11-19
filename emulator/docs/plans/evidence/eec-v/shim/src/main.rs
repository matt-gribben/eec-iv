mod bus65;
mod cpu65;
use cpu65::{Cpu, Event};
use std::collections::HashMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let steps: u64 = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(2_000_000);
    let trace: u64 = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(0);
    let d = std::fs::read(path).unwrap();
    let mut bus = bus65::Bus::new();
    let mut map = vec![];
    if d.len() == 0x1C000 {
        // 2 x 56K: reset bank (FF FA E7 at 0x2000) = bank 8, the other = bank 1 (ROMBANK operands)
        for s in 0..2 {
            let img = &d[s * 0xE000..(s + 1) * 0xE000];
            let bank = if img[0] == 0xFF && img[1] == 0xFA { 8 } else { 1 };
            bus.load_bank(bank, img);
            map.push((s, bank));
        }
    } else if d.len() == 0x40000 {
        // 4 x 64K: SAD-style order 0,1,8,9 (INFERENCE; slot 2 holds the reset stub)
        for (s, bank) in [(0usize, 0u8), (1, 1), (2, 8), (3, 9)] {
            bus.load_bank(bank, &d[s * 0x10000 + 0x2000..(s + 1) * 0x10000]);
            map.push((s, bank));
        }
    } else {
        bus.load_bank(8, &d[..0xE000.min(d.len())]);
        map.push((0, 8));
    }
    println!("file slot -> bank: {:?}", map);
    bus.periph.watchdog_enabled = false;
    let mut cpu = Cpu::new(bus);
    let mut hot: HashMap<(u8, u16), u64> = HashMap::new();
    let mut first_illegal = None;
    let mut wild = None;
    for n in 0..steps {
        let pc = cpu.pc;
        let fb = cpu.bus.fetch_bank;
        if pc < 0x2000 && wild.is_none() {
            wild = Some((n, fb, pc));
        }
        if n < trace {
            let ins = cpu.decode_at(pc);
            println!("{:8} {:x}:{:04x}: {:02x} {:<24} SP={:04x} ASP={:04x} PSW={:04x} RB={} MB={} DS={:02x} X={}", n, fb, pc, cpu.bus.fetch8(pc), format!("{}", ins), cpu.sp(), cpu.bus.sfr[0x22] as u16 | (cpu.bus.sfr[0x23] as u16) << 8, cpu.f.psw(), cpu.f.rb, cpu.f.mb, cpu.bus.bank_sel, cpu.bus.expand as u8);
        }
        *hot.entry((fb, pc)).or_default() += 1;
        match cpu.step() {
            Event::Illegal { addr, op } => {
                if first_illegal.is_none() {
                    first_illegal = Some((n, fb, addr, op));
                }
            }
            _ => {}
        }
    }
    println!("steps {} states {} final {:x}:{:04x} SP {:04x} PSW {:04x}", steps, cpu.states, cpu.bus.fetch_bank, cpu.pc, cpu.sp(), cpu.f.psw());
    println!("first illegal: {:?}   first wild PC (<0x2000): {:?}   first fetch from absent bank: {:?}", first_illegal.map(|(n, b, a, o)| format!("step {} {:x}:{:04x} op {:02x}", n, b, a, o)), wild.map(|(n, b, p)| format!("step {} {:x}:{:04x}", n, b, p)), cpu.log.first_missing);
    println!("ROMBANK exec {:?}  BANKn exec {:?}  RETEI {}  ALT {}  EI {}  illegal {}", cpu.log.rombank, cpu.log.bankn, cpu.log.retei, cpu.log.alt, cpu.log.ei, cpu.stats.illegal);
    let xb: Vec<String> = cpu.log.xbank.iter().take(20).map(|((b, a), c)| format!("->{:x} @{:04x} x{}", b, a, c)).collect();
    println!("bank switches ({} sites): {}", cpu.log.xbank.len(), xb.join(", "));
    println!("data reads >=0x2000 by bank {:?}  absent-bank reads {:?}", cpu.bus.data_bank_reads, cpu.bus.missing_bank);
    println!("bank select reg {:02x}  expand {}", cpu.bus.bank_sel, cpu.bus.expand);
    let mut sh: Vec<_> = cpu.bus.sfr_hits.iter().filter(|((a, _, _), _)| *a >= 0x10).collect();
    sh.sort();
    println!("SFR 0x10-0x23 hits (addr,word,write)=n: {}", sh.iter().map(|((a, w, wr), n)| format!("{:02x}{}{}={}", a, if *w { "w" } else { "b" }, if *wr { "W" } else { "R" }, n)).collect::<Vec<_>>().join(" "));
    let mut low: Vec<_> = cpu.bus.sfr_hits.iter().filter(|((a, _, _), _)| *a < 0x10).collect();
    low.sort();
    println!("SFR 0x00-0x0F hits: {}", low.iter().map(|((a, w, wr), n)| format!("{:02x}{}{}={}", a, if *w { "w" } else { "b" }, if *wr { "W" } else { "R" }, n)).collect::<Vec<_>>().join(" "));
    let io: Vec<String> = cpu.bus.ext_io.iter().filter(|(a, _)| **a >= 0x0800).map(|(a, (r, w))| format!("{:04x}:r{}w{}", a, r, w)).collect();
    println!("external 0x0800-0x1FFF windows touched: {}", io.join(" "));
    let ram: u64 = cpu.bus.ext_io.iter().filter(|(a, _)| **a < 0x0800).map(|(_, (r, w))| r + w).sum();
    println!("external RAM 0x0400-0x07FF accesses: {}", ram);
    let rw: Vec<String> = cpu.bus.rom_writes.iter().take(10).map(|((b, a), n)| format!("{:x}:{:04x}x{}", b, a, n)).collect();
    println!("writes into ROM window: {}", rw.join(" "));
    println!("watchdog kicks (0x05 writes): {}", cpu.bus.periph.watchdog_kicks);
    let w = |a: usize| cpu.bus.mem[a] as u16 | (cpu.bus.mem[a + 1] as u16) << 8;
    let b1 = |a: u16| cpu.bus.banks[1].as_ref().map(|m| m[a as usize]).unwrap_or(0);
    let (r46, r4a) = (w(0x46), w(0x4a));
    println!("R46={:04x} R4A={:04x}  bank1[5ac0+R46]={:02x} [5ac2+R46]={:02x}  bank1[9146+R46]={:02x} [9148+R46]={:02x}  bank1[8182+R4A]={:02x} [8184+R4A]={:02x} bank1[5bd0+R46]={:02x} [5bd2+R46]={:02x}",
        r46, r4a, b1(0x5ac0u16.wrapping_add(r46)), b1(0x5ac2u16.wrapping_add(r46)), b1(0x9146u16.wrapping_add(r46)), b1(0x9148u16.wrapping_add(r46)), b1(0x8182u16.wrapping_add(r4a)), b1(0x8184u16.wrapping_add(r4a)), b1(0x5bd0u16.wrapping_add(r46)), b1(0x5bd2u16.wrapping_add(r46)));
    println!("sfr15 (LSI_EXP_A as last written) = {:02x}", cpu.bus.sfr[0x15]);
    let mut h: Vec<_> = hot.into_iter().collect();
    h.sort_by(|a, b| b.1.cmp(&a.1));
    for ((b, pc), n) in h.iter().take(12) {
        let save = cpu.bus.fetch_bank;
        cpu.bus.fetch_bank = *b;
        let ins = cpu.decode_at(*pc);
        cpu.bus.fetch_bank = save;
        println!("  hot {:x}:{:04x} {:8} {}", b, pc, n, ins);
    }
}
