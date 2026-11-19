//! Linear 8065-ish disassembly: dis65 <file> <order> <bank> <start_hex> <count>
use eec_emu::decode::decode;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let order: Vec<u8> = a[2].split(',').map(|s| s.parse().unwrap()).collect();
    let bank: u8 = a[3].parse().unwrap();
    let mut pc = u16::from_str_radix(&a[4], 16).unwrap();
    let n: usize = a[5].parse().unwrap();
    let idx = order.iter().position(|&b| b == bank).unwrap();
    let mut m = vec![0xFFu8; 0x10000];
    if d.len() == 114688 { m[0x2000..].copy_from_slice(&d[idx*0xE000..(idx+1)*0xE000]); } else { m.copy_from_slice(&d[idx*0x10000..(idx+1)*0x10000]); }
    for _ in 0..n {
        let op = m[pc as usize];
        let (pre, p) = match op {
            0x10 => (format!("ROMBANK {:x}; ", m[pc as usize + 1] & 0xF), pc + 2),
            0xF4 => { println!("{:04x}: f4                  BANK0", pc); pc += 1; continue }
            0xF5 => { println!("{:04x}: f5                  BANK1", pc); pc += 1; continue }
            0xF6 => { println!("{:04x}: f6                  BANK2", pc); pc += 1; continue }
            0xFD => { println!("{:04x}: fd                  BANK3", pc); pc += 1; continue }
            _ => (String::new(), pc),
        };
        let ins = decode(p, |x| m[x as usize]);
        let end = p + ins.len as u16;
        let bytes: Vec<String> = (pc..end).map(|x| format!("{:02x}", m[x as usize])).collect();
        let t = format!("{}", ins).replace("reti", "retei");
        println!("{:04x}: {:<20}{}{}", pc, bytes.join(","), pre, t);
        pc = end;
    }
}
