//! CMP2 proofs (`docs/plans/strategy-compare.md`): function matching and the aligned code diff,
//! through the session's `compare_functions` and `compare_function`.
//!
//! - Two GUFB catch codes: every function matched by its root or its bytes, all identical.
//! - A9L2 against A9L: each of the 49 instructions whose bytes differ at the same address is a
//!   changed or inserted line, except one call A9L2 sends to a new entry in front of the callee;
//!   and every line the diff marks differs by address too.
//! - A9L against a copy with a function moved into fill: every function still matched, none
//!   changed.
//! - Related strategies (GUFA, GUF1) match every A9L function.
mod common;

use std::collections::{BTreeSet, HashMap};

use eec_emu::session::{Command, Session, Value};

const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";

fn pair(a: &str, b: &str) -> Option<Session> {
    let ra = common::required(a)?;
    let rb = common::required(b)?;
    let mut s = Session::new();
    s.execute(Command::Load { path: a.into(), image: ra }).unwrap();
    s.execute(Command::CompareLoad { path: b.into(), image: rb }).unwrap();
    Some(s)
}

fn functions(s: &mut Session, filter: &str) -> Value {
    s.execute(Command::CompareFunctions { filter: filter.into(), limit: 100_000 }).unwrap()
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or_else(|| panic!("no {k} in {v:?}"))
}

fn rows(v: &Value) -> &[Value] {
    match v.get("functions") {
        Some(Value::List(l)) => l,
        _ => panic!("no functions in {v:?}"),
    }
}

fn round_names(v: &Value) -> Vec<String> {
    match v.get("rounds") {
        Some(Value::Map(m)) => m.iter().map(|(k, _)| k.clone()).collect(),
        _ => panic!("no rounds in {v:?}"),
    }
}

#[test]
fn catch_codes_match_every_function_by_root_or_bytes() {
    for (a, b) in [
        (A9L, "public/eec-iv/eecanalyzer/GUFB/A9M.BIN"),
        (A9L, "public/eec-iv/eecanalyzer/GUFB/A3M.BIN"),
        ("public/eec-iv/eecanalyzer/GUFB/D3D.BIN", "public/eec-iv/eecanalyzer/GUFB/X3Z.BIN"),
    ] {
        let Some(mut s) = pair(a, b) else { return };
        let v = functions(&mut s, "all");
        let n = num(&v, "functions_a");
        assert!(n > 250, "{v:?}");
        assert_eq!((num(&v, "matched"), num(&v, "functions_b"), num(&v, "identical"), num(&v, "only_a"), num(&v, "only_b")), (n, n, n, 0, 0), "{a} {b}");
        assert_eq!(round_names(&v), ["root", "bytes"], "{a} {b}: every match is a fact from equal roots or bytes");
        assert_eq!(v.get("instructions").and_then(|i| i.get("changed")).and_then(Value::as_i64), Some(0));
    }
}

#[test]
fn related_strategies_match_every_a9l_function() {
    for b in ["public/eec-iv/eecanalyzer/GUFA/A9S.BIN", "public/eec-iv/eecanalyzer/GUF1/A9P.BIN"] {
        let Some(mut s) = pair(A9L, b) else { return };
        let v = functions(&mut s, "changed");
        eprintln!("A9L vs {b}: {} matched, {} changed, rounds {:?}", num(&v, "matched"), num(&v, "changed"), v.get("rounds"));
        assert_eq!(num(&v, "only_a"), 0, "{b}: an A9L function went unmatched");
        assert!(num(&v, "changed") > 0, "{b}: a different strategy, so some code differs");
    }
}

fn hexv(v: &Value) -> Option<u16> {
    v.as_str().and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
}

fn bus_map(rel: &str) -> (eec_emu::Bus, eec_emu::identity::CodeMap) {
    let rom = common::required(rel).unwrap();
    let mut bus = eec_emu::Bus::new();
    bus.load_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&bus);
    (bus, map)
}

/// A9L with one function copied into fill and every call to it (and every call it makes)
/// repatched: the function's entry, its callers' bytes and its own bytes all change.
fn moved_copy() -> Option<(Vec<u8>, u16, u16)> {
    use eec_emu::decode::Kind;
    let mut rom = common::required(A9L)?;
    let (bus, map) = bus_map(A9L);
    let p = eec_emu::program::Program::build(&bus, &map);
    let off = |a: u16| a as usize - 0x2000;
    let instrs = |f: &eec_emu::program::Function| -> Vec<eec_emu::decode::Instr> { p.instrs.iter().filter(|i| i.addr >= f.entry && (i.addr as usize) < f.entry as usize + f.bytes).copied().collect() };
    let movable = |f: &&eec_emu::program::Function| {
        let ins = instrs(f);
        let end = f.entry as usize + f.bytes;
        f.origins == [eec_emu::program::Origin::Call]
            && f.shared_blocks == 0
            && ins.len() == f.instructions
            && (30..=160).contains(&f.bytes)
            && ins.iter().all(|i| match i.kind {
                Kind::Sjmp { target } | Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } | Kind::Jump { target } => (target as usize) >= f.entry as usize && (target as usize) < end,
                Kind::Scall { .. } => false,
                _ => true,
            })
            && f.callers.iter().all(|&c| matches!(p.instr(p.calls[c as usize].site).map(|i| i.kind), Some(Kind::Call { .. })))
    };
    let f = p.functions.iter().filter(movable).max_by_key(|f| f.bytes)?;
    // A run of fill (0xFF) the code does not reach, long enough.
    let need = f.bytes + 8;
    let mut run = 0;
    let mut to = None;
    for a in 0x2100u16..0x9FF0 {
        run = if rom[off(a)] == 0xFF && !map.is_code(a) { run + 1 } else { 0 };
        if run == need {
            to = Some(a + 1 - need as u16 + 4);
            break;
        }
    }
    let to = to?;
    let disp = |site: u16, len: u16, target: u16| target.wrapping_sub(site.wrapping_add(len)).to_le_bytes();
    for i in instrs(f) {
        let at = to + (i.addr - f.entry);
        for k in 0..i.len as u16 {
            rom[off(at + k)] = rom[off(i.addr + k)];
        }
        if let Kind::Call { target } = i.kind {
            let d = disp(at, 3, target);
            rom[off(at + 1)] = d[0];
            rom[off(at + 2)] = d[1];
        }
    }
    // Inline argument bytes after calls are not instructions: copy the whole extent.
    for k in 0..f.bytes as u16 {
        if !map.is_start(f.entry + k) && instrs(f).iter().all(|i| !(i.addr..i.addr + i.len as u16).contains(&(f.entry + k))) {
            rom[off(to + k)] = rom[off(f.entry + k)];
        }
    }
    for &c in &f.callers {
        let site = p.calls[c as usize].site;
        let d = disp(site, 3, to);
        rom[off(site + 1)] = d[0];
        rom[off(site + 2)] = d[1];
    }
    Some((rom, f.entry, to))
}

#[test]
fn a9l2_differences_are_the_by_address_differences() {
    let (a, b) = ("public/eec-iv/mercury64/A9L2/A9L2_220405.bin", A9L);
    let Some(mut s) = pair(a, b) else { return };
    let ((ba, ma), (bb, mb)) = (bus_map(a), bus_map(b));
    let bytes = |bus: &eec_emu::Bus, x: u16| {
        let i = eec_emu::decode::decode(x, |y| bus.peek8(y));
        (0..i.len as u16).map(|k| bus.peek8(x + k)).collect::<Vec<u8>>()
    };
    let sa: BTreeSet<u16> = ma.starts().collect();
    let sb: BTreeSet<u16> = mb.starts().collect();
    let changed: BTreeSet<u16> = sa.iter().copied().filter(|x| sb.contains(x) && bytes(&ba, *x) != bytes(&bb, *x)).collect();
    let only_a: BTreeSet<u16> = sa.difference(&sb).copied().collect();
    let only_b: BTreeSet<u16> = sb.difference(&sa).copied().collect();
    // identity::compare's count (tests/identity.rs): 49 changed, 134 only in A9L2, 12 only in A9L.
    assert_eq!((changed.len(), only_a.len(), only_b.len()), (49, 134, 12));
    let v = functions(&mut s, "all");
    // Each A line: (kind, B address, the pair's A entry).
    let mut line_of_a: HashMap<u16, (String, Option<u16>)> = HashMap::new();
    for r in rows(&v) {
        let (Some(ea), Some(_)) = (r.get("a").and_then(hexv), r.get("b").and_then(hexv)) else { continue };
        let f = s.execute(Command::CompareFunction { a: ea }).unwrap();
        let Some(Value::List(ls)) = f.get("lines") else { panic!() };
        for l in ls {
            if let Some(x) = l.get("a").and_then(hexv) {
                line_of_a.insert(x, (l.get("kind").and_then(Value::as_str).unwrap().into(), l.get("b").and_then(hexv)));
            }
        }
    }
    // Every by-address change is a changed or A-only line, but for 0x4B33: A9L2 calls 0x8800,
    // a new entry it put in front of A9L's 0x452C (30 new instructions, then a jump into the
    // unchanged code), and the matcher pairs 0x8800 with 0x452C, so the call is the same call.
    let same: Vec<u16> = changed.iter().copied().filter(|x| line_of_a.get(x).map(|l| l.0.as_str()) == Some("same")).collect();
    assert_eq!(same, [0x4B33], "by-address changes the diff calls same");
    let moved = rows(&v).iter().find(|r| r.get("a").and_then(hexv) == Some(0x8800)).expect("0x8800 matched");
    assert_eq!((moved.get("b").and_then(hexv), num(moved, "same"), num(moved, "only_a"), num(moved, "changed")), (Some(0x452C), 137, 30, 0));
    let missing: Vec<u16> = changed.iter().copied().filter(|x| !line_of_a.contains_key(x)).collect();
    assert!(missing.is_empty(), "by-address changes outside every matched function: {missing:04X?}");
    // And the other way: each line the diff marks differs by address too.
    let extra: Vec<u16> = line_of_a.iter().filter(|(x, l)| l.0 != "same" && !changed.contains(x) && !only_a.contains(x) && !l.1.is_some_and(|y| only_b.contains(&y))).map(|(x, _)| *x).collect();
    assert!(extra.is_empty(), "lines marked that are the same by address: {extra:04X?}");
}

#[test]
fn a_moved_function_still_matches() {
    let Some((rom, from, to)) = moved_copy() else { return };
    let mut s = Session::new();
    s.execute(Command::Load { path: A9L.into(), image: common::required(A9L).unwrap() }).unwrap();
    s.execute(Command::CompareLoad { path: "moved".into(), image: rom }).unwrap();
    let v = functions(&mut s, "all");
    let n = num(&v, "functions_a");
    assert_eq!((num(&v, "matched"), num(&v, "identical"), num(&v, "only_a"), num(&v, "only_b")), (n, n, 0, 0), "moved {from:04X} to {to:04X}: {v:?}");
    let f = s.execute(Command::CompareFunction { a: from }).unwrap();
    assert_eq!(f.get("b").and_then(hexv), Some(to));
    assert_eq!(num(&f, "moved"), num(&f, "same"), "every line of the moved function is the same, at another address");
    // Its callers' call instructions changed bytes (the displacement), yet compare equal.
    assert!(rows(&v).iter().any(|r| r.get("round").and_then(Value::as_str) == Some("shape")), "{v:?}");
}

#[test]
fn compare_function_refuses_an_unknown_entry() {
    let Some(mut s) = pair(A9L, A9L) else { return };
    let e = s.execute(Command::CompareFunction { a: 0x2004 }).unwrap_err();
    assert!(e.contains("no function starts at"), "{e}");
    let inside = s.execute(Command::CompareFunction { a: 0x2240 }).unwrap();
    assert_eq!(inside.get("a").and_then(hexv), Some(0x222E), "an address inside a function stands for it");
    let v = s.execute(Command::CompareFunction { a: 0x2000 }).unwrap();
    assert_eq!(num(&v, "changed") + num(&v, "only_a") + num(&v, "only_b"), 0);
}
