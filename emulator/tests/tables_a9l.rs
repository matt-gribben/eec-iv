//! A9L calibration tables and functions read as tuning software shows them, and the live cursor
//! recorded at the lookup routine. Values from research `a9l-tables-and-idle.md` §2-§3.
mod common;

use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use eec_emu::harness::InputModel;
use eec_emu::machine_with_rom;
use eec_emu::tables::{A9L_FUNCTIONS, A9L_TABLES, FuncDef, TableCursor, TableDef};

fn table(addr: u16) -> &'static TableDef {
    A9L_TABLES.iter().find(|t| t.addr == addr).unwrap()
}

fn func(addr: u16) -> &'static FuncDef {
    A9L_FUNCTIONS.iter().find(|f| f.addr == addr).unwrap()
}

#[test]
fn tables_decode_as_the_research_lists_them() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let cell = |addr: u16, r: usize, c: usize| {
        let t = table(addr);
        t.read(&cpu.bus)[r * t.ncols() + c]
    };
    // Base spark: 28° at light load and low RPM, 21° at full load and 4000 RPM; 40° peak.
    assert_eq!((cell(0x9574, 0, 0), cell(0x9574, 7, 9), cell(0x9574, 3, 7)), (28.0, 21.0, 40.0));
    assert_eq!(cell(0x95C4, 3, 4), 38.0);
    assert_eq!(cell(0x9614, 2, 2), 30.5);
    assert!((cell(0x9BF0, 0, 0) - 1.117).abs() < 0.001 && (cell(0x9BF0, 7, 9) - 0.844).abs() < 0.001);
    assert!((cell(0x9C40, 0, 1) - 0.258).abs() < 0.001 && cell(0x9C40, 7, 5) == 0.0);
    assert_eq!((cell(0x9160, 0, 0), cell(0x9160, 7, 9)), (352.0, 464.0));
    assert_eq!((cell(0x91CB, 0, 0), cell(0x91CB, 6, 7)), (84.0, 72.0));
    assert_eq!(cell(0x9710, 7, 6), -4.0, "signed cells");
    // Every table in a sane range, and every axis ascending.
    for t in A9L_TABLES {
        let v = t.read(&cpu.bus);
        assert_eq!(v.len(), t.nrows() * t.ncols());
        let (lo, hi) = match t.unit {
            "° BTDC" => (0.0, 50.0),
            "°" => (-10.0, 20.0),
            "λ" => (0.5, 1.3),
            "Δλ" => (0.0, 0.5),
            "crank °" => (0.0, 720.0),
            "×" => (0.5, 1.5),
            _ => (0.0, 255.0),
        };
        assert!(v.iter().all(|x| (lo..=hi).contains(x)), "{}: {v:?}", t.name);
        for a in [t.rows, t.cols] {
            assert!(a.labels.windows(2).all(|w| w[0] < w[1]), "{} {}", t.name, a.name);
        }
    }
}

#[test]
fn functions_decode_as_the_research_lists_them() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let at = |addr: u16, x: f64| FuncDef::eval(&func(addr).read(&cpu.bus), x);
    assert_eq!((at(0x9504, 800.0), at(0x9504, 5000.0), at(0x9504, 6000.0)), (8.0, 26.0, 26.0), "WOT spark");
    assert_eq!((at(0x94AC, 100.0), at(0x94AC, 500.0)), (0.0, 31.0), "closed-throttle spark");
    assert!((at(0x9B30, 14.0) - 0.906).abs() < 0.001, "injector offset at 14 V");
    assert!((at(0x987A, 180.0) - 2.0).abs() < 0.01 && (at(0x987A, 0.0) - 21.9).abs() < 0.1, "cranking PW");
    assert!((at(0x9B48, 0.0) - 0.8125).abs() < 0.001 && at(0x9B48, 100.0) == 1.0, "OL multiplier vs ACT (0.81 at 0 °F: raw 0 × 2 °F)");
    assert!((at(0x9256, 0.5) - 50.0).abs() < 1.0, "ISC: 0.5 lb/min at 50 % duty");
    assert_eq!((at(0x9DE8, 1200.0), at(0x9DE8, 1000.0)), (0.0, 1.0), "decel fuel cut");
    for f in A9L_FUNCTIONS {
        let p = f.read(&cpu.bus);
        assert!(p.len() >= 3 && p.windows(2).all(|w| w[0].0 <= w[1].0), "{}: {p:?}", f.name);
    }
    // Sensors: the thermistor reads colder with more counts; the MAF more air with more volts.
    let t = func(0x8DB0).read(&cpu.bus);
    assert!(t.windows(2).all(|w| w[0].1 >= w[1].1), "{t:?}");
    let m = func(0x8DE2).read(&cpu.bus);
    assert!(m.windows(2).all(|w| w[0].1 <= w[1].1), "{m:?}");
}

/// The cursor comes from the lookups the module makes: on a held engine at 2000 RPM the spark
/// tables are read at the 2000 RPM column and at the module's own load, and the open-loop fuel
/// table at the coolant temperature.
#[test]
fn live_cursor_follows_the_module() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::a9l();
    let mut cursor = TableCursor::default();
    let mut run = |cpu: &mut eec_emu::cpu::Cpu, e: &mut EngineSim, secs: f64| {
        let end = cpu.states + (secs * 5e6) as u64;
        while cpu.states < end {
            e.update(cpu);
            cursor.observe(cpu);
            cpu.step();
        }
    };
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, 1.0);
    e.ctl.mode = EngineMode::Crank;
    run(&mut cpu, &mut e, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    run(&mut cpu, &mut e, 8.0);
    let r = A9lReadings::read(&cpu);
    let now = cpu.bus.periph.states;
    let load_row = |labels: &[f64], v: f64| {
        let i = labels.windows(2).position(|w| v <= w[1]).unwrap_or(labels.len() - 2);
        i as f64 + ((v - labels[i]) / (labels[i + 1] - labels[i])).clamp(0.0, 1.0)
    };
    let mut seen = 0;
    for addr in [0x9574u16, 0x95C4] {
        let Some(h) = cursor.get(addr) else { continue };
        seen += 1;
        eprintln!("{addr:04X}: row {:.2} col {:.2}, {:.0} ms ago; load {:.3} lugtmr {}", h.row, h.col, (now - h.state) as f64 / 5e3, r.load, r.lugtmr);
        assert!(now - h.state < 500_000, "looked up in the last 0.1 s");
        assert!((h.col - 6.0).abs() < 0.05, "2000 RPM column: {}", h.col);
        let want = load_row(table(addr).rows.labels, r.load);
        assert!((h.row - want).abs() < 0.3, "load row {} vs {want:.2} (load {:.3})", h.row, r.load);
    }
    assert!(seen > 0, "a part-throttle spark table was looked up");
    let h = cursor.get(0x9BF0).expect("open-loop fuel looked up (not yet closed loop)");
    let ect_f = r.ect_f;
    let want = (ect_f + 30.0) / 30.0;
    eprintln!("9BF0: row {:.2} col {:.2} (ECT {ect_f} °F → {want:.2})", h.row, h.col);
    assert!((h.col - want).abs() < 0.1, "ECT column");
    assert!(cursor.get(0x0040).is_none(), "register-pair lookups are not recorded");
}
