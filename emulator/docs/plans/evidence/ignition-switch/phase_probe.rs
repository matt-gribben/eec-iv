//! Probe: A9L start-phase flags. Scenarios: cold TEMP RATE | apt | restart | flood.
use eec_emu::cpu::Cpu;
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::machine_with_rom;

fn line(t: f64, cpu: &Cpu, e: &EngineSim) {
    let b = &cpu.bus;
    let ra1 = b.peek8(0xA1);
    let reff = b.peek8(0xEF);
    let r25 = b.peek8(0x25);
    let r24 = b.peek8(0x24);
    println!(
        "t={t:7.2} {:?} thr={:3.0} rpm={:5.0} ect={:5.1}C vb={:4.1} inj={} | pump={} tslpip={:5} putmr={:5} crank={} undsp={} atmr1={:3} atmr2={:3} a2on={} egosss={:3} wrmego={} wmegol={} chkair={} clflg={} olflg={} apt={:2} wot={} decl={} idlflg={} iscflg={:3} tcstrt={:3} ectcnt={} fpw1={:5} fmem={:02x} warmup={} pwrup={}",
        e.ctl.mode,
        e.ctl.throttle * 100.0,
        e.state.rpm,
        e.state.ect_c,
        e.state.vbat,
        e.out.inj_pulses,
        (b.periph.lso >> 7) & 1,
        b.peek16(0x13E),
        b.peek16(0x134),
        (ra1 >> 7) & 1,
        (ra1 >> 2) & 1,
        b.peek8(0xC8),
        b.peek8(0xC9),
        (r24 >> 6) & 1,
        b.peek8(0x2A4),
        (reff >> 2) & 1,
        (reff >> 1) & 1,
        (r25 >> 6) & 1,
        b.peek8(0x210),
        (b.peek8(0xEE) >> 2) & 1,
        b.peek8(0xD0) as i8,
        r24 & 1,
        (b.peek8(0xCA) >> 1) & 1,
        (reff >> 3) & 1,
        b.peek8(0x157) as i8,
        b.peek8(0xAD) as i8,
        b.peek8(0x265),
        b.peek16(0x206),
        b.peek8(0xC5),
        (r25 >> 1) & 1,
        reff & 1,
    );
}

struct P {
    cpu: Cpu,
    e: EngineSim,
    t: f64,
}

impl P {
    fn run(&mut self, secs: f64, step: f64) {
        let end = self.t + secs;
        while self.t < end - 1e-9 {
            harness::run_seconds(&mut self.cpu, &mut self.e, step);
            self.t += step;
            line(self.t, &self.cpu, &self.e);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).unwrap();
    let scen = args[2].as_str();
    let cpu = machine_with_rom(&rom).unwrap();
    let mut p = P { cpu, e: EngineSim::a9l(), t: 0.0 };
    match scen {
        "cold" => {
            let temp: f64 = args[3].parse().unwrap();
            let rate: f64 = args[4].parse().unwrap();
            p.e.set_temperature(temp);
            p.e.ctl.ambient_c = temp;
            p.e.ctl.warmup_rate = rate;
            p.run(1.0, 0.5);
            println!("--- crank");
            p.e.ctl.mode = EngineMode::Crank;
            p.run(2.0, 0.1);
            let mut n = 0;
            while p.t < 600.0 {
                harness::run_seconds(&mut p.cpu, &mut p.e, 1.0);
                p.t += 1.0;
                n += 1;
                if n % 5 == 0 || p.cpu.bus.peek8(0x210) != 0 {
                    line(p.t, &p.cpu, &p.e);
                }
                if p.cpu.bus.peek8(0x210) != 0 {
                    break;
                }
            }
        }
        "apt" => {
            p.e.set_temperature(88.0);
            p.e.ctl.hold_rpm = true;
            p.e.ctl.rpm = 1500.0;
            p.run(1.0, 0.5);
            p.e.ctl.mode = EngineMode::Crank;
            p.run(5.0, 1.0);
            for thr in [0.0, 0.05, 0.3, 0.6, 1.0, 0.0] {
                p.e.ctl.throttle = thr;
                println!("--- throttle {thr}");
                p.run(2.0, 1.0);
            }
        }
        "restart" => {
            p.e.set_temperature(88.0);
            p.run(1.0, 0.5);
            p.e.ctl.mode = EngineMode::Crank;
            p.run(70.0, 5.0);
            println!("--- stop, key on");
            p.e.ctl.mode = EngineMode::Off;
            p.run(3.0, 0.25);
            println!("--- crank again");
            p.e.ctl.mode = EngineMode::Crank;
            p.e.state.mode_s = 0.0;
            p.run(1.5, 0.1);
            p.run(10.0, 1.0);
        }
        "flood" => {
            p.e.set_temperature(20.0);
            p.e.ctl.auto_start = false;
            p.run(1.0, 0.5);
            p.e.ctl.throttle = 1.0;
            println!("--- crank at WOT");
            p.e.ctl.mode = EngineMode::Crank;
            p.run(1.5, 0.1);
            p.e.ctl.throttle = 0.0;
            println!("--- crank, throttle closed");
            p.run(1.5, 0.1);
        }
        _ => panic!("scenario"),
    }
}
