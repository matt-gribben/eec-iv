//! hwscan65: what an 8065 (EEC-V) image does to its I/O on the emulator's 8065 core, which runs
//! the foreground only (no interrupts are modelled, `emulator/src/bus65.rs`).
//!
//! usage: hwscan65 <root> <image> [seconds=5]
//! Runs with the expander test responder (`LsiModel::EchoA`, as `eec-run --lsi-echo`) and a PIP
//! square wave on HSI0 (800 rpm at 4 PIPs per rev; nothing services it without interrupts).
//! Reports, by comparing peripheral state before and after every instruction: LSO and BIDI
//! values written, the four I/O-expander output bytes, HSI masks, HSO commands entered into the
//! CAM (with the PCs that wrote them), HSO pins that changed, the A/D channels selected, and
//! watchdog resets.
use eec_emu::bus65::LsiModel;
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Bus, Cpu, Event};
use std::collections::{BTreeMap, BTreeSet};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = format!("{}/{}", a[1], a[2]);
    let secs: f64 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(5.0);
    let rom = std::fs::read(&path).unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let mut cpu = Cpu::new(bus);
    if let Some(x) = cpu.bus.x65.as_deref_mut() {
        x.lsi = LsiModel::EchoA;
    } else {
        println!("not an 8065 image");
        return;
    }
    let half = (STATES_PER_SECOND as f64 * 60.0 / (800.0 * 4.0) / 2.0) as u64;
    cpu.bus.periph.set_hsi_square_wave(0, half);
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let mut lso: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    let mut bidi: BTreeSet<u8> = BTreeSet::new();
    let mut exp: [BTreeSet<u8>; 4] = Default::default();
    let mut masks: BTreeSet<u8> = BTreeSet::new();
    let mut hso: BTreeMap<u8, (u64, BTreeSet<String>)> = BTreeMap::new();
    let mut pins_changed: u16 = 0;
    let mut ad: BTreeSet<u8> = BTreeSet::new();
    let mut wd = 0u64;
    let mut n = 0u64;
    let fetch_pc = |c: &Cpu| -> String {
        let b = c.r65.mb;
        format!("{b:x}:{:04x}", c.pc)
    };
    while cpu.states < end {
        let pc = fetch_pc(&cpu);
        let l0 = cpu.bus.periph.lso;
        let b0 = cpu.bus.periph.bidir_out;
        let e0 = cpu.bus.x65.as_deref().unwrap().lso_exp;
        let m0 = cpu.bus.periph.hsi_mask;
        let cam0: Vec<(u16, u8)> = cpu.bus.periph.hso_cam.iter().map(|e| (e.time, e.cmd)).collect();
        let p0 = cpu.bus.periph.hso_pins;
        let ad0 = cpu.bus.periph.peek_sfr(4) & 0x0F;
        if let Event::WatchdogReset = cpu.step() {
            wd += 1;
        }
        n += 1;
        let p = &cpu.bus.periph;
        if p.lso != l0 {
            let e = lso.entry(p.lso).or_default();
            if e.len() < 4 {
                e.insert(pc.clone());
            }
        }
        if p.bidir_out != b0 {
            bidi.insert(p.bidir_out);
        }
        let e1 = cpu.bus.x65.as_deref().unwrap().lso_exp;
        for i in 0..4 {
            if e1[i] != e0[i] {
                exp[i].insert(e1[i]);
            }
        }
        if p.hsi_mask != m0 {
            masks.insert(p.hsi_mask);
        }
        let mut b = cam0.clone();
        for e in p.hso_cam.iter() {
            let k = (e.time, e.cmd);
            if let Some(i) = b.iter().position(|x| *x == k) {
                b.remove(i);
            } else {
                let x = hso.entry(e.cmd).or_insert((0, BTreeSet::new()));
                x.0 += 1;
                if x.1.len() < 4 {
                    x.1.insert(pc.clone());
                }
            }
        }
        pins_changed |= p.hso_pins ^ p0;
        let ad1 = p.peek_sfr(4) & 0x0F;
        if ad1 != ad0 {
            ad.insert(ad1);
        }
    }
    let info = cpu.bus.image.clone();
    println!("image\t{}\tinstructions={n}\twatchdog_resets={wd}", a[2]);
    if let Some(i) = info {
        println!("layout\t{:?}", i);
    }
    for (v, pcs) in &lso {
        println!("lso\t{v:08b}\t{}", pcs.iter().cloned().collect::<Vec<_>>().join(","));
    }
    println!("bidi\t{}", bidi.iter().map(|v| format!("{v:08b}")).collect::<Vec<_>>().join(" "));
    for (i, s) in exp.iter().enumerate() {
        println!("lso_expander_{}\t{}", ["A", "B", "C", "D"][i], s.iter().map(|v| format!("{v:02x}")).collect::<Vec<_>>().join(" "));
    }
    println!("hsi_masks\t{}", masks.iter().map(|v| format!("{v:02x}")).collect::<Vec<_>>().join(" "));
    for (c, (k, pcs)) in &hso {
        println!("hso_cmd\t{c:02x}\t{k}\t{}", pcs.iter().cloned().collect::<Vec<_>>().join(","));
    }
    println!("hso_pins_changed\t{pins_changed:010b}");
    println!("ad_channels_selected\t{}", ad.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" "));
}
