//! KOER trace on VET1's own engine (VET1 profile review). Not built from here: copy it into
//! emulator/tests/ and run `cargo test --release --test <file> -- --nocapture`. A hot start at
//! 88 C, STI grounded 30 s later, then 0.25 s samples of the KOER flags. Environment: GOOSE=t
//! (60 % throttle for 1 s at t s after STI), BRAKE=t (port 0x0930 bit 4 toggled at t and t + 2),
//! STIREL=t (STI released at t), KEY=<strategy key> (default VET1). Logs: runs/koer_*.log.
mod common;
use eec_emu::engine::EngineSim;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, RoutineHost};

#[test]
fn scratch_koer() {
    let reg = common::library();
    let l = reg.by_key(std::env::var("KEY").unwrap_or("v3-50a1cbf89b0f2180".into()).parse().unwrap()).unwrap();
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let rom = common::required(&rel).unwrap();
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(l).unwrap());
    host.run(routine::parse("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n").unwrap(), 100.0);
    host.set_sti(true);
    let at = |k: &str, t: f64| std::env::var(k).ok().and_then(|s| s.parse::<f64>().ok()).is_some_and(|v| (t - v).abs() < 1e-6);
    let mut prev = String::new();
    for i in 0..480 {
        let t = i as f64 * 0.25;
        if at("GOOSE", t) { host.engine.ctl.throttle = 0.6; }
        if at("GOOSE", t - 1.0) { host.engine.ctl.throttle = 0.0; }
        if at("BRAKE", t) || at("BRAKE", t - 2.0) { let v = host.cpu.bus.peek8(0x0930); eprintln!("{t} port 0930 was {v:08b}"); host.cpu.bus.set_input_port(0x0930, v ^ 0x10); }
        if at("STIREL", t) { host.set_sti(false); eprintln!("STI released"); }
        host.run_seconds(0.25);
        let b = &host.cpu.bus;
        let line = format!("Rd7 {:08b} Rd8 {:08b} R2A {:08b} R2B {:08b} STO {}", b.peek8(0xd7), b.peek8(0xd8), b.peek8(0x2a), b.peek8(0x2b), b.periph.lso >> 5 & 1);
        if line != prev || i % 40 == 0 {
            eprintln!("{:7.2} {line} maf {} rpm {:.0} thr {}", t, b.peek16(0x11a) >> 6, host.engine.state.rpm, host.engine.ctl.throttle);
        }
        prev = line;
    }
    eprintln!("{:?}", host.codes());
}
