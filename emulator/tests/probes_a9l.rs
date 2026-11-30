//! LW1 proofs (`docs/plans/analysis-workbench.md` Part 4 §4.2; definition-workbench phase 3): on
//! A9L the probe, sweep and axis commands reproduce the research's units and axes.
//!
//! - Spark: 4 added to every cell of both spark tables moves Saftot by exactly 1.0° (raw +4):
//!   spark ° = cell / 4.
//! - Open-loop fuel: 16 added to every cell of `table.ol_lambda` moves Lambse by 16/128 λ at part
//!   load in open loop: λ = cell / 128.
//! - Axes: `axis` on `table.spark_base` gives the ledger's RPM columns (500 ... 4000) and load rows
//!   (0.05 ... 0.75) from the normalisers that feed them.
//! - A probe and a sweep leave the machine as they found it.
mod common;

use eec_emu::engine::EngineMode;
use eec_emu::session::{Command, EngineSettings, PlantKind, RunLength, Session, Value};
use eec_emu::addr::Addr;

const A9L: &str = "GUFB/roms/A9L.bin";

/// A9L on the engine, warm (a hot restart), then on a dyno cell holding `rpm` at `throttle` for
/// 3 s after a 4 s start. The probes' calibration edits are a tuner's change to a table, the
/// subject of each test.
fn engine(rpm: f64, throttle: f64) -> Option<(Session, Vec<u8>)> {
    let rom = common::required(A9L)?;
    let mut s = common::session();
    s.execute(Command::Load { path: A9L.into(), image: rom.clone(), layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Engine(EngineSettings { mode: Some(EngineMode::Crank), temperature: Some(85.0), ..EngineSettings::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(4.0))).unwrap();
    s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(throttle), ..EngineSettings::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    Some((s, rom))
}

/// `poke_cal` adding `k` to each of the `n` cells at `addr` (as the image has them).
fn plus(rom: &[u8], addr: u16, n: usize, k: u8) -> Command {
    let o = addr as usize - 0x2000;
    Command::PokeCal { addr: Addr::from(addr), bytes: rom[o..o + n].iter().map(|b| b.saturating_add(k)).collect() }
}

fn delta(v: &Value, expr: &str) -> f64 {
    let Some(Value::List(w)) = v.get("watch") else { panic!("{v:?}") };
    w.iter().find(|x| x.get("expr").and_then(Value::as_str) == Some(expr)).and_then(|x| x.get("delta")).and_then(Value::as_f64).unwrap()
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("no {k} in {v:?}"))
}

#[test]
fn a_spark_cell_is_a_quarter_degree() {
    let Some((mut s, rom)) = engine(2500.0, 20.0) else { return };
    let v = s
        .execute(Command::Probe { change: vec![plus(&rom, 0x9574, 80, 4), plus(&rom, 0x95C4, 80, 4)], watch: vec!["ram.saftot".into(), "sword[0x29A]".into()], seconds: 1.0 })
        .unwrap();
    assert_eq!(delta(&v, "sword[0x29A]"), 4.0, "{v:?}");
    assert_eq!(delta(&v, "ram.saftot"), 1.0);
}

#[test]
fn an_open_loop_lambda_cell_is_one_128th() {
    let Some((mut s, rom)) = engine(2500.0, 25.0) else { return };
    let v = s.execute(Command::Probe { change: vec![plus(&rom, 0x9BF0, 80, 16)], watch: vec!["ram.lambse1".into(), "ram.clflg".into()], seconds: 1.0 }).unwrap();
    let Some(Value::List(w)) = v.get("watch") else { panic!() };
    assert_eq!(w[1].get("base").and_then(Value::as_f64), Some(0.0), "open loop");
    let d = delta(&v, "ram.lambse1");
    assert!((d - 16.0 / 128.0).abs() < 0.002, "Lambse moved {d}, not 16/128");
}

#[test]
fn spark_base_axes_come_from_their_normalisers() {
    let Some((mut s, _)) = engine(2500.0, 20.0) else { return };
    let v = s.execute(Command::Axis { addr: 0x9574.into() }).unwrap();
    let Some(Value::List(axes)) = v.get("axes") else { panic!("{v:?}") };
    let axis = |name: &str| axes.iter().find(|a| a.get("axis").and_then(Value::as_str) == Some(name)).unwrap();
    let values = |a: &Value| -> Vec<f64> {
        let Some(Value::List(b)) = a.get("breakpoints") else { panic!("{a:?}") };
        b.iter().map(|x| x.as_f64().unwrap()).collect()
    };
    let near = |got: Vec<f64>, want: &[f64], tol: f64| got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() <= tol);
    let col = axis("column");
    assert_eq!(col.get("entry").and_then(Value::as_str), Some("function.rpm_scale"));
    let rpm = values(col);
    assert!(near(rpm.clone(), &[500.0, 700.0, 900.0, 1100.0, 1300.0, 1500.0, 2000.0, 2500.0, 3000.0, 4000.0], 0.5), "{rpm:?}");
    let row = axis("row");
    let load = values(row);
    assert!(near(load.clone(), &[0.05, 0.10, 0.20, 0.30, 0.40, 0.50, 0.60, 0.75], 0.001), "{load:?}");
    // Two normalisers write the row's RAM word with the same breakpoints (the ledger's note on
    // axis.load): the run cannot tell them apart, and says so.
    assert_eq!(row.get("ambiguous").and_then(Value::as_bool), Some(true));
}

#[test]
fn probes_and_sweeps_leave_the_machine_as_it_was() {
    let Some((mut s, rom)) = engine(2500.0, 20.0) else { return };
    let before = (s.cpu().unwrap().bus.mem.to_vec(), s.cpu().unwrap().states);
    s.execute(Command::Probe { change: vec![plus(&rom, 0x9574, 80, 4)], watch: vec!["ram.saftot".into()], seconds: 0.5 }).unwrap();
    s.execute(Command::Sweep { channel: 7, from: 200, to: 600, steps: 3, watch: vec!["R54".into()], seconds: 0.2 }).unwrap();
    let after = (s.cpu().unwrap().bus.mem.to_vec(), s.cpu().unwrap().states);
    assert!(before == after, "the machine changed");
    assert!(s.execute(Command::Edits).unwrap().get("edits").is_some_and(|e| matches!(e, Value::List(l) if l.is_empty())));
}

#[test]
fn a_sweep_fits_a_linear_input() {
    // On the bench (no plant), VPWR on channel 2: the strategy's battery voltage is linear in it
    // below the 15.94 V it saturates at (about 600 counts; a sweep to 900 shows the clip).
    let rom = common::required(A9L).unwrap();
    let mut s = common::session();
    s.execute(Command::Load { path: A9L.into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    let v = s.execute(Command::Sweep { channel: 2, from: 250, to: 500, steps: 6, watch: vec!["ram.vbat".into()], seconds: 0.5 }).unwrap();
    let Some(Value::List(fits)) = v.get("fits") else { panic!("{v:?}") };
    let f = &fits[0];
    eprintln!("vbat: slope {} V per count, intercept {}, worst residual {}", num(f, "slope"), num(f, "intercept"), num(f, "max_residual"));
    assert!(num(f, "slope") > 0.0);
    assert!(num(f, "max_residual") < 0.02 * num(f, "slope") * 250.0, "not a straight line: {f:?}");
}
