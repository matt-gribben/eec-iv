//! Lookup details (`src/details.rs`, the "copy details" bundle) on A9L: a table and the curve
//! that feeds its row, with their call sites, argument sources and ledger entries; the bundle is
//! the same for the same run; and on a strategy with no ledger every lookup read has a bundle
//! with a template for the author.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::details::{self, LookupKind, Scope, Source};
use eec_emu::engine::EngineMode;
use eec_emu::harness::InputModel;
use eec_emu::identity;
use eec_emu::machine_with_rom;
use eec_emu::tables::TableCursor;
use eec_emu::toml;

fn run(cpu: &mut Cpu, model: &mut dyn InputModel, cursor: &mut TableCursor, secs: f64) {
    let end = cpu.states + (secs * 5e6) as u64;
    while cpu.states < end {
        model.update(cpu);
        cursor.observe(cpu);
        cpu.step();
    }
}

/// A9L on the engine plant, held at 2000 RPM part throttle (the conditions of
/// `tables_a9l.rs`, `live_cursor_follows_the_module`).
fn a9l_run(rom: &[u8]) -> (Cpu, TableCursor) {
    let mut cpu = machine_with_rom(rom).unwrap();
    let mut e = common::engine();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, &mut cursor, 1.0);
    e.set_mode(EngineMode::Crank);
    run(&mut cpu, &mut e, &mut cursor, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    run(&mut cpu, &mut e, &mut cursor, 4.0);
    (cpu, cursor)
}

#[test]
fn a_table_and_its_row_curve() {
    let Some(rom) = common::a9l_image() else { return };
    let (cpu, cursor) = a9l_run(&rom);
    let map = identity::code_map(&cpu.bus);
    let id = identity::identify_with(&cpu.bus, &map);
    let ledger = common::library().by_key(id.key());
    assert!(ledger.is_some(), "the GUFB ledger is verified for A9L");
    let s = Scope { cpu: &cpu, cursor: &cursor, code: &map, identity: &id, ledger: ledger.map(|l| &**l), definition_withheld: false, image: "A9L.bin", prog: None, bank: None };

    // The injector-timing table: called at 4d58 through UTabLu16; its address is Rf4 + 18a, its
    // column count the constant 10, and its row the output of the injector Load scaler searched
    // by the call at 4d4a (listing 4d41-4d58).
    let t = details::details(&s, 0x9160, None).unwrap();
    let text = t.text();
    eprintln!("{text}");
    assert_eq!(t.kind, LookupKind::Table);
    assert_eq!(t.entry.as_ref().map(|e| e.0.as_str()), Some("table.inj_timing"));
    assert_eq!((t.cols, t.defined_dims), (Some(10), Some((8, 10))));
    assert_eq!(t.cells.len(), 8);
    assert_eq!(t.cells[0][0], 352 / 4, "cell (0, 0) is 352 crank degrees at 4 per count");
    assert_eq!(t.calls.len(), 1);
    let c = &t.calls[0];
    assert_eq!((c.call, c.target, c.ret), (Some(0x4D58), Some(0x36DB), 0x4D5B));
    assert_eq!(c.before.last().map(|l| l.addr), Some(0x4D58));
    assert!(c.before.iter().any(|l| l.addr == 0x4D41), "the setup from 4d41 is listed");
    let arg = |what: &str| c.args.iter().find(|a| a.what == what).unwrap_or_else(|| panic!("no {what}"));
    assert!(matches!(arg("table address").source, Source::Address { base: 0xF4, offset: 0x18A, addr: 0x9160, .. }), "{:?}", arg("table address"));
    assert_eq!(arg("columns").source, Source::Constant(10));
    assert_eq!(arg("row").writer.as_ref().map(|l| l.addr), Some(0x4D4D));
    assert!(matches!(&arg("row").via, Some(Source::Call { at: 0x4D4A, lookup: Some((LookupKind::Function, 0x9148)), name: Some(n), .. }) if n.starts_with("function.inj_load_scale")), "{:?}", arg("row"));
    // The column: `ldb R30,R38` at 4d3e after `shrw R38,4`, R38 from the RPM normaliser's
    // search at 4d38 (census: 0x8CDE is called from 4D38).
    assert_eq!(arg("column").writer.as_ref().map(|l| l.addr), Some(0x4D3E));
    assert!(matches!(&arg("column").via, Some(Source::Call { at: 0x4D38, lookup: Some((LookupKind::Function, 0x8CDE)), .. })), "{:?}", arg("column"));
    assert_eq!(t.entry_code.iter().map(|e| e.0).collect::<Vec<_>>(), vec![0x36DB]);
    // The 36db path jumps to the routine at 36ea past the signed entry's `orb R2d,80` at 36e7:
    // its listing ends at the jump.
    let entry = &t.entry_code[0].1;
    assert_eq!(entry.last().map(|l| l.addr), Some(0x36E5), "{entry:?}");
    assert!(entry.iter().all(|l| l.addr < 0x36E7), "{entry:?}");
    assert!(text.contains("[table.inj_timing]") && text.contains("addr       = \"0x9160\""), "the template is the ledger's entry");
    assert!(text.contains("4d58: ef 80 e9") && text.contains("<- call"), "the call is listed with its bytes");

    // The row curve: its address Rf4 + 172, its input the word Load reads from RAM.
    let f = details::details(&s, 0x9148, None).unwrap();
    eprintln!("{}", f.text());
    assert_eq!(f.kind, LookupKind::Function);
    assert_eq!((f.word, f.x_signed, f.y_signed), (Some(true), Some(false), Some(false)));
    assert_eq!(f.cells.first(), Some(&vec![65535, 112]), "raw pairs as stored, X descending");
    let c = &f.calls[0];
    assert_eq!(c.call, Some(0x4D4A));
    let arg = |what: &str| c.args.iter().find(|a| a.what == what).unwrap_or_else(|| panic!("no {what}"));
    assert!(matches!(arg("function address").source, Source::Address { offset: 0x172, addr: 0x9148, .. }));
    assert!(matches!(arg("input").source, Source::Memory { word: true, addr, .. } if addr >= 0x100), "Load is a RAM word: {:?}", arg("input"));

    // The same machine gives the same bundle.
    assert_eq!(details::details(&s, 0x9160, None).unwrap().text(), text);
    assert_eq!(details::details(&s, 0x9160, None).unwrap().value(), t.value());
    // Nothing read and nothing defined there: refused.
    assert!(details::details(&s, 0x9161, None).is_err());
    // A9L's definition covers every calibration lookup it makes.
    assert_eq!(details::undefined(&cursor, ledger.and_then(|l| l.definition.as_ref())), vec![]);

    // With no ledger the same table gets a template for the author: the layout pre-filled, the
    // axes pointed at the curves that give the positions, the rest commented out.
    let bare = Scope { ledger: None, ..s };
    let t = details::details(&bare, 0x9160, None).unwrap();
    eprintln!("{}", t.template);
    assert_eq!(t.entry, None);
    assert_eq!(t.cells.len(), t.rows_seen.unwrap(), "rows as read");
    for want in ["[axis.t9160_rows]", "[axis.t9160_cols]", "[table.t9160]", "addr       = \"0x9160\"", "rows       = \"t9160_rows\"", "# name", "# scale", "curve at 0x9148 (call at 4d4a)", "curve at 0x8CDE (call at 4d38)", "kind = \"lookup\""] {
        assert!(t.template.contains(want), "{want} missing:\n{}", t.template);
    }
    // Every line is a key, a comment, a section or blank: TOML the author completes.
    for l in t.template.lines() {
        assert!(l.is_empty() || l.starts_with('#') || l.starts_with('[') || l.contains(" = "), "{l}");
    }
}

/// A9P (GUF1) has no verified ledger: every lookup it reads is undefined, and each has a bundle
/// whose template carries the lookup's address and layout and leaves the rest to the author.
#[test]
fn a_strategy_with_no_ledger() {
    let Some(rom) = common::rom("d444a58c/roms/A9P.BIN") else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut cursor = TableCursor::for_image(&cpu.bus);
    run(&mut cpu, &mut eec_emu::harness::Static, &mut cursor, 3.0);
    let map = identity::code_map(&cpu.bus);
    let id = identity::identify_with(&cpu.bus, &map);
    let ledger = common::library().by_key(id.key());
    let def = ledger.and_then(|l| l.definition.as_ref());
    assert!(def.is_none(), "no definition for GUF1");
    let s = Scope { cpu: &cpu, cursor: &cursor, code: &map, identity: &id, ledger: ledger.map(|l| &**l), definition_withheld: false, image: "A9P.BIN", prog: None, bank: None };
    let undefined = details::undefined(&cursor, def);
    eprintln!("{} undefined lookups", undefined.len());
    assert!(undefined.len() > 10, "{undefined:?}");
    assert!(undefined.iter().any(|u| u.0 == LookupKind::Table) && undefined.iter().any(|u| u.0 == LookupKind::Function));
    for &(kind, addr) in &undefined {
        let d = details::details(&s, addr, Some(kind)).unwrap_or_else(|e| panic!("{addr:04X}: {e}"));
        assert!(!d.calls.is_empty() && d.calls.iter().all(|c| c.call.is_some()), "{addr:04X}: every call site has its call");
        let section = format!("[{}.{}{addr:04x}]", kind.name(), if kind == LookupKind::Table { "t" } else { "f" });
        assert!(d.template.contains(&section) && d.template.contains(&format!("\"0x{addr:04X}\"")), "{addr:04X}:\n{}", d.template);
        assert!(d.template.contains("# name"), "the name is left to the author");
    }
    let (kind, addr) = undefined[0];
    eprintln!("{}", details::details(&s, addr, Some(kind)).unwrap().text());
}

/// Two parsed TOML values are the same, keys in order, ignoring the lines they were written on.
fn same(a: &toml::Value, b: &toml::Value) -> bool {
    match (a, b) {
        (toml::Value::Table(x), toml::Value::Table(y)) => {
            x.entries.len() == y.entries.len() && x.entries.iter().zip(&y.entries).all(|(p, q)| p.key == q.key && p.quoted == q.quoted && same(&p.value, &q.value))
        }
        (toml::Value::Array(x), toml::Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        _ => a == b,
    }
}

/// The `[section.id]` entry of a parsed file.
fn entry_of<'a>(root: &'a toml::Table, section: &str, id: &str) -> &'a toml::Value {
    let Some(toml::Value::Table(s)) = root.get(section) else { panic!("no [{section}]") };
    s.get(id).unwrap_or_else(|| panic!("no [{section}.{id}]"))
}

/// Right after load, before any read, every table and curve the GUFB ledger defines has a
/// template that is the ledger's entry: every key of the file, as written (role curves keep their
/// axes and reference pairs, field labels stay), and nothing the file does not have.
#[test]
fn a_defined_lookup_template_is_the_ledgers_entry() {
    let Some(rom) = common::a9l_image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let cursor = TableCursor::for_image(&cpu.bus);
    let map = identity::code_map(&cpu.bus);
    let id = identity::identify_with(&cpu.bus, &map);
    let ledger = common::library().by_key(id.key()).expect("the GUFB ledger is verified for A9L");
    let s = Scope { cpu: &cpu, cursor: &cursor, code: &map, identity: &id, ledger: Some(ledger), definition_withheld: false, image: "A9L.bin", prog: None, bank: None };
    let entries = ledger.tables.iter().map(|t| (LookupKind::Table, t.def.addr, t.id.as_str())).chain(ledger.functions.iter().map(|f| (LookupKind::Function, f.def.addr, f.id.as_str())));
    let mut n = 0;
    for (kind, addr, eid) in entries {
        let d = details::details(&s, addr, Some(kind)).unwrap_or_else(|e| panic!("{eid}: {e}"));
        assert_eq!(d.count, 0, "{eid}: nothing read yet");
        let parsed = toml::parse_toml(&d.template).unwrap_or_else(|e| panic!("{eid}: {e}\n{}", d.template));
        let (got, want) = (entry_of(&parsed, kind.name(), eid), entry_of(&ledger.tree, kind.name(), eid));
        assert!(same(got, want), "{eid}: the template is not the ledger's entry\n{}", d.template);
        assert!(!d.template.contains("lookup record:"), "{eid}: no run evidence is added to the ledger's entry");
        n += 1;
    }
    assert!(n > 100, "{n} entries");

    // The MAF curve keeps its role's axes, its reference pairs and its field labels.
    let maf = details::details(&s, 0x8DE2, Some(LookupKind::Function)).unwrap().template;
    for want in ["role       = \"maf.curve\"", "axes       = \"as_role\"", "[0, 43]", "field_labels = { y_scale = \"INFERENCE\", y_unit = \"INFERENCE\" }", "x_scale    = \"1/4096\""] {
        assert!(maf.contains(want), "{want} missing:\n{maf}");
    }
    // Acceleration enrichment keeps its field labels.
    let accel = details::details(&s, 0x91CB, None).unwrap().template;
    assert!(accel.contains("field_labels = { scale = \"INFERENCE\", unit = \"INFERENCE\" }"), "{accel}");
}
