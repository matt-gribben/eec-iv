//! Calibration tables: the lookup hooks found in any EEC-IV image, the A9L definition decoded as
//! the research lists it, and the live cursor recorded from the strategy's own lookups.
//! Values from research `a9l-tables-and-idle.md` §2-§3.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::EngineMode;
use eec_emu::harness::InputModel;
use eec_emu::machine_with_rom;
use eec_emu::tables::{self, FuncDef, TableCursor};

#[test]
fn hooks_are_found_from_the_code() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let h = tables::find_hooks(&cpu.bus);
    let t = h.table.expect("UTabLookUp");
    assert_eq!((t.pc, t.col, t.row, t.ncols, t.base), (0x36EA, 0x31, 0x33, 0x34, 0x38));
    let b = h.byte_fn.expect("UUbyteLu");
    assert_eq!((b.entry, b.loop_back, b.end, b.ptr, b.input, b.word), (0x35B7, 0x35C8, 0x35CA, 0x32, 0x34, false));
    let w = h.word_fn.expect("UUWordLu");
    assert_eq!((w.entry, w.end, w.word), (0x360C, 0x361F, true));
}

#[test]
fn the_a9l_definition_applies_by_code_not_by_name() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    assert!(common::a9l_definition().matches(&cpu.bus));
    assert_eq!(tables::definition_for(common::library(), &cpu.bus).map(|d| d.name), Some("A9L (GUFB family)".to_string()));
    // Another GUFB image (A9M) shares the strategy; GUF1 (A9P), which the old code fingerprint
    // also matched, and a different strategy (LA3) do not. The full check is tests/identity.rs.
    if let Some(a9m) = common::rom("GUFB/roms/A9M.BIN") {
        assert!(common::a9l_definition().matches(&machine_with_rom(&a9m).unwrap().bus));
    }
    if let Some(a9p) = common::rom("d444a58c/roms/A9P.BIN") {
        assert!(!common::a9l_definition().matches(&machine_with_rom(&a9p).unwrap().bus));
    }
    if let Some(la3) = common::rom("T23B/roms/openeec-la3-la3.bin") {
        let cpu = machine_with_rom(&la3).unwrap();
        assert!(!common::a9l_definition().matches(&cpu.bus));
        assert!(tables::find_hooks(&cpu.bus).table.is_some(), "but its lookup routine is still found");
    }
}

#[test]
fn tables_decode_as_the_research_lists_them() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let def = common::a9l_definition();
    let cell = |addr: u16, r: usize, c: usize| {
        let t = def.table_at(addr).unwrap();
        t.read(&cpu.bus)[r * t.ncols() + c]
    };
    assert_eq!((cell(0x9574, 0, 0), cell(0x9574, 7, 9), cell(0x9574, 3, 7)), (28.0, 21.0, 40.0));
    assert_eq!(cell(0x95C4, 3, 4), 38.0);
    assert_eq!(cell(0x9614, 2, 2), 30.5);
    assert!((cell(0x9BF0, 0, 0) - 1.117).abs() < 0.001 && (cell(0x9BF0, 7, 9) - 0.844).abs() < 0.001);
    assert!((cell(0x9C40, 0, 1) - 0.258).abs() < 0.001 && cell(0x9C40, 7, 5) == 0.0);
    assert_eq!((cell(0x9160, 0, 0), cell(0x9160, 7, 9)), (352.0, 464.0));
    assert_eq!((cell(0x91CB, 0, 0), cell(0x91CB, 6, 7)), (84.0 * 546.0 / 131072.0, 72.0 * 546.0 / 131072.0), "raw 84 and 72, lb/min");
    assert_eq!(cell(0x9710, 7, 6), -4.0, "signed cells");
    for t in &def.tables {
        let v = t.read(&cpu.bus);
        let (lo, hi) = match t.unit.as_str() {
            "° BTDC" => (0.0, 50.0),
            "°" => (-10.0, 20.0),
            "λ" if t.name.starts_with("HEGO") => (-0.1, 0.5),
            "λ" => (0.5, 1.3),
            "Δλ" => (0.0, 0.5),
            "crank °" => (0.0, 720.0),
            "×" => (0.5, 1.5),
            _ if t.signed => (-128.0, 127.0),
            _ => (0.0, 255.0),
        };
        assert!(v.iter().all(|x| (lo..=hi).contains(x)), "{}: {v:?}", t.name);
        for a in [&t.rows, &t.cols] {
            assert!(a.labels.windows(2).all(|w| w[0] < w[1]), "{} {}", t.name, a.name);
        }
    }
}

#[test]
fn functions_decode_as_the_research_lists_them() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let def = common::a9l_definition();
    let at = |addr: u16, x: f64| FuncDef::eval(&def.function_at(addr).unwrap().read(&cpu.bus), x);
    assert_eq!((at(0x9504, 800.0), at(0x9504, 5000.0), at(0x9504, 6000.0)), (8.0, 26.0, 26.0), "WOT spark");
    assert_eq!((at(0x94AC, 100.0), at(0x94AC, 500.0)), (0.0, 31.0), "closed-throttle spark");
    assert!((at(0x9B30, 14.0) - 0.906).abs() < 0.001, "injector offset at 14 V");
    assert!((at(0x987A, 180.0) - 2.0).abs() < 0.01 && (at(0x987A, 0.0) - 21.9).abs() < 0.1, "cranking PW");
    assert!((at(0x9B48, 0.0) - 0.8125).abs() < 0.001 && at(0x9B48, 100.0) == 1.0, "OL multiplier vs ACT (0.81 at 0 °F: raw 0 × 2 °F)");
    assert!((at(0x9256, 0.5) - 50.0).abs() < 1.0, "ISC: 0.5 lb/min at 50 % duty");
    assert_eq!((at(0x9DE8, 1200.0), at(0x9DE8, 1000.0)), (0.0, 1.0), "decel fuel cut");
    for f in &def.functions {
        let p = f.read(&cpu.bus);
        assert!(p.len() >= 2 && p.windows(2).all(|w| w[0].0 <= w[1].0), "{}: {p:?}", f.name);
    }
    let t = def.function_at(0x8DB0).unwrap().read(&cpu.bus);
    assert!(t.windows(2).all(|w| w[0].1 >= w[1].1), "thermistor: colder with more counts {t:?}");
    let m = def.function_at(0x8DE2).unwrap().read(&cpu.bus);
    assert!(m.windows(2).all(|w| w[0].1 <= w[1].1), "MAF: more air with more volts {m:?}");
}

fn run(cpu: &mut Cpu, model: &mut dyn InputModel, cursor: &mut TableCursor, secs: f64) {
    let end = cpu.states + (secs * 5e6) as u64;
    while cpu.states < end {
        model.update(cpu);
        cursor.observe(cpu);
        cpu.step();
    }
}

/// On a held engine at 2000 RPM the spark tables are read at the 2000 RPM column and at the
/// module's own load, the open-loop fuel table at the coolant temperature, and the injector
/// offset curve at the battery voltage. Every defined table that is looked up is confirmed.
#[test]
fn live_cursor_follows_the_module() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.ctl.mode = EngineMode::Crank;
    run(&mut cpu, &mut e, &mut cursor, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    run(&mut cpu, &mut e, &mut cursor, 8.0);
    let r = common::readings(&cpu);
    let now = cpu.bus.periph.states;
    let def = common::a9l_definition();
    let mut seen = 0;
    for addr in [0x9574u16, 0x95C4] {
        let Some(h) = cursor.get(addr) else { continue };
        seen += 1;
        let t = def.table_at(addr).unwrap();
        eprintln!("{addr:04X}: row {:.2} col {:.2} ncols {} max row {}, {:.0} ms ago; load {:.3} lugtmr {}", h.row, h.col, h.ncols, h.max_row, (now - h.state) as f64 / 5e3, r.load, r.lugtmr);
        assert!(now - h.state < 500_000, "looked up in the last 0.1 s");
        assert!((h.col - 6.0).abs() < 0.05, "2000 RPM column: {}", h.col);
        let want = t.rows.position(r.load);
        assert!((h.row - want).abs() < 0.3, "load row {} vs {want:.2} (load {:.3})", h.row, r.load);
    }
    assert!(seen > 0, "a part-throttle spark table was looked up");
    let h = cursor.get(0x9BF0).expect("open-loop fuel looked up (not yet closed loop)");
    let want = def.table_at(0x9BF0).unwrap().cols.position(r.ect_f);
    assert!((h.col - want).abs() < 0.1, "ECT column {} vs {want:.2}", h.col);
    for t in &def.tables {
        assert_ne!(tables::confirmed(t, &cursor), Some(false), "{} looked up with another column count", t.name);
    }
    // Curves: the injector offset is searched with the module's battery voltage.
    let f = def.function_at(0x9B30).unwrap();
    let hit = cursor.get_fn(0x9B30).expect("injector offset searched");
    assert!((f.input_value(hit.input) - r.vbat).abs() < 0.1, "{} V vs {}", f.input_value(hit.input), r.vbat);
    // Signs come from the call: found reads of defined curves agree with the definition.
    for addr in [0x9B48u16, 0x987A, 0x94AC, 0x8DB0, 0x9B30] {
        let (Some(f), Some(h)) = (def.function_at(addr), cursor.get_fn(addr)) else { continue };
        let raw: Vec<_> = f.read(&cpu.bus).iter().map(|&(x, y)| ((x / f.x_scale).round(), (y / f.y_scale).round())).collect();
        assert_eq!(FuncDef::read_found(&cpu.bus, addr, &h), raw, "{} (x signed {}, y signed {:?})", f.name, h.x_signed, h.y_signed);
    }
    let named = cursor.functions().iter().filter(|(a, _)| def.function_at(*a).is_some()).count();
    eprintln!("{} tables and {} functions looked up; {named} functions defined", cursor.tables().len(), cursor.functions().len());
    assert!(cursor.tables().iter().all(|(a, h)| *a >= cpu.bus.rom_start && h.col < h.ncols as f64 + 1.0));
}

/// Found functions that start inside another found function's points (`(inside, outer)`): a
/// search resumed after an interrupt and recorded as a new function a few steps in.
fn functions_inside_others(cpu: &Cpu, cursor: &TableCursor) -> Vec<(u16, u16)> {
    let found = cursor.functions();
    let mut bad = Vec::new();
    for &(f, hf) in &found {
        for &(g, hg) in &found {
            let step = if hg.word { 4 } else { 2 };
            let len = FuncDef::read_found(&cpu.bus, g, &hg).len() as u32 * step;
            if g < f && (f as u32) < g as u32 + len && hf.word == hg.word {
                bad.push((f, g));
            }
        }
    }
    bad
}

/// The cursor records a function at its start only. Before the fix (2026-11-19) an interrupt
/// returning into the search loop made the cursor take the advanced pointer as a new start, and
/// this run recorded entries inside real functions: 0x8C7C inside 0x8C78, 0x8CB6 and 0x8CBA
/// inside 0x8CB2, and others (the failure message lists them if it comes back).
#[test]
fn functions_are_recorded_at_their_start_only() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    e.ctl.hold_rpm = true;
    e.set_temperature(20.0);
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.ctl.mode = EngineMode::Crank;
    e.ctl.rpm = 900.0;
    run(&mut cpu, &mut e, &mut cursor, 5.0);
    for (rpm, throttle) in [(2000.0, 0.15), (3500.0, 0.6), (1200.0, 0.0)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        run(&mut cpu, &mut e, &mut cursor, 5.0);
    }
    let found = cursor.functions();
    let def = common::a9l_definition();
    let mut bad = functions_inside_others(&cpu, &cursor);
    // Name each spurious entry once, with the outermost function it falls in.
    bad.sort();
    bad.dedup_by_key(|(f, _)| *f);
    let listed: Vec<String> = bad.iter().map(|(f, g)| format!("{f:04X} (count {}) inside {g:04X}", cursor.get_fn(*f).unwrap().count)).collect();
    assert!(bad.is_empty(), "{} of {} found functions start inside another: {}", bad.len(), found.len(), listed.join(", "));
    // The same check against the built-in definition: nothing is found inside a defined curve
    // except at the curve's own start.
    for f in &def.functions {
        let step = if f.width == tables::Width::Word { 4 } else { 2 };
        let len = tables::read_function(&cpu.bus, f.addr, f.width, f.x_signed, f.y_signed).len() as u16 * step;
        for (a, _) in &found {
            assert!(!(*a > f.addr && *a < f.addr + len), "{a:04X} found inside {} at {:04X}", f.name, f.addr);
        }
    }
    let named = found.iter().filter(|(a, _)| def.function_at(*a).is_some()).count();
    eprintln!("{} functions found, {named} of them defined", found.len());
    assert!(named >= 8, "the defined curves are still found at their starts ({named})");
}

/// Strategies with no definition still get a live view: their lookups are recorded with sane
/// positions (column inside the column count, table inside the ROM).
#[test]
fn other_strategies_record_their_lookups() {
    for rel in ["T23B/roms/openeec-la3-la3.bin", "CBAZA/roms/T4M0.BIN", "b35a6967/roms/X1L.bin"] {
        let Some(rom) = common::rom(rel) else { continue };
        let mut cpu = machine_with_rom(&rom).unwrap();
        let mut cursor = TableCursor::for_image(&cpu.bus);
        assert!(cursor.hooks().table.is_some(), "{rel}");
        run(&mut cpu, &mut eec_emu::harness::Static, &mut cursor, 3.0);
        let t = cursor.tables();
        eprintln!("{rel}: {} tables, {} functions; hooks {:?}", t.len(), cursor.functions().len(), cursor.hooks());
        assert!(!t.is_empty(), "{rel}: some tables looked up");
        for (a, h) in t {
            assert!(a >= cpu.bus.rom_start, "{rel}: {a:04X}");
            assert!(h.ncols >= 1 && h.col <= h.ncols as f64, "{rel} {a:04X}: col {} of {}", h.col, h.ncols);
        }
        for (a, h) in cursor.functions() {
            let p = FuncDef::read_found(&cpu.bus, a, &h);
            assert!(p.len() >= 2 && p.len() < 64 && p.windows(2).all(|w| w[0].0 <= w[1].0), "{rel} {a:04X} {h:?}: {p:?}");
        }
    }
}

/// Each lookup keeps the call sites it was called from (the return address on the stack, and
/// the call instruction before it). Every call site a held A9L run records is one the A9L census
/// lists for that address (`research/05-hardware-io/a9l-definition/census.tsv`, `call_pcs`, which
/// the census build recorded the same way), and the injector-timing table 0x9160 is called from
/// 4d58 through UTabLu16 (36db), as the listing shows.
#[test]
fn lookups_keep_their_call_sites() {
    let Some(rom) = common::a9l_image() else { return };
    let census = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../research/05-hardware-io/a9l-definition/census.tsv")).expect("census.tsv");
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.ctl.mode = EngineMode::Crank;
    run(&mut cpu, &mut e, &mut cursor, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    run(&mut cpu, &mut e, &mut cursor, 4.0);
    let hooks = cursor.hooks();
    let table_hook = hooks.table.unwrap().pc;
    let fn_hook = |word: bool| if word { hooks.word_fn.unwrap().entry } else { hooks.byte_fn.unwrap().entry };
    let tables = cursor.tables().into_iter().map(|t| (t.0, table_hook));
    let functions = cursor.functions().into_iter().map(|(a, h)| (a, fn_hook(h.word)));
    let mut checked = 0;
    for (addr, hook) in tables.chain(functions) {
        let listed: Vec<u16> = census
            .lines()
            .find(|l| l.starts_with(&format!("0x{addr:04X}\t")))
            .map(|l| l.split('\t').nth(7).unwrap_or("").split_whitespace().filter_map(|c| u16::from_str_radix(c.split(['(', '*']).next().unwrap(), 16).ok()).collect())
            .unwrap_or_default();
        let callers = cursor.callers(addr);
        assert!(!callers.is_empty(), "{addr:04X}: no call site recorded");
        for ret in callers {
            let (pc, _) = tables::call_site(&cpu, ret, hook).unwrap_or_else(|| panic!("{addr:04X}: no call before {ret:04X}"));
            assert!(listed.contains(&pc), "{addr:04X}: call at {pc:04X} is not in the census ({listed:04X?})");
            checked += 1;
        }
    }
    eprintln!("{checked} call sites checked against the census");
    assert!(checked > 40, "{checked}");
    let injector: Vec<_> = cursor.callers(0x9160).iter().map(|&r| tables::call_site(&cpu, r, table_hook)).collect();
    assert_eq!(injector, vec![Some((0x4D58, 0x36DB))]);
}
