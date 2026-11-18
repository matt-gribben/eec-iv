//! M0 oracle: decode every instruction in SAD's A9L disassembly listing
//! (OpenEEC-Project/EEC-IV_A9L/A9L_lst.txt) from the actual A9L ROM image and require the
//! same length, bytes, mnemonic, operands and branch targets.
mod common;

use eec_emu::Bus;
use std::collections::BTreeMap;

const INSTR_MNEMONICS: &[&str] = &[
    "skip", "clrw", "cplw", "negw", "decw", "sexw", "incw", "shrw", "shlw", "asrw", "shrdw", "shldw", "asrdw", "norm",
    "clrb", "cplb", "negb", "decb", "sexb", "incb", "shrb", "shlb", "asrb", "sjmp", "scall", "jnb", "jb", "an3w",
    "ad3w", "sb3w", "ml3w", "an3b", "ad3b", "sb3b", "ml3b", "an2w", "ad2w", "sb2w", "ml2w", "an2b", "ad2b", "sb2b",
    "ml2b", "orw", "xrw", "cmpw", "divw", "orb", "xorb", "cmpb", "divb", "ldw", "adcw", "sbbw", "ldzbw", "ldb",
    "adcb", "sbbb", "ldsbw", "stw", "stb", "push", "pop", "jnst", "jleu", "jgt", "jnc", "jnvt", "jnv", "jge", "jne",
    "jst", "jgtu", "jle", "jc", "jvt", "jv", "jlt", "je", "djnz", "jump", "call", "ret", "reti", "pushp", "popp",
    "clc", "stc", "di", "ei", "clrvt", "nop", "sml2w", "sml3w", "sml2b", "sml3b", "sdivw", "sdivb",
];

#[test]
fn decode_matches_sad_listing() {
    let Some(rom) = common::a9l_image() else {
        eprintln!("A9L image not found; skipping");
        return;
    };
    let listing = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/A9L_lst.txt")).unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();

    let mut checked = 0;
    let mut failures: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut op_failures: Vec<String> = Vec::new();
    for line in listing.lines() {
        // "7844: 01,30               clrw  R30   ..."
        let Some((addr, rest)) = line.split_once(": ") else { continue };
        if addr.len() != 4 || !addr.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let mut parts = rest.split_whitespace();
        let (Some(bytes), Some(mn)) = (parts.next(), parts.next()) else { continue };
        // SAD uses fixed columns: operands start at column 32 (empty if that column is blank).
        let sad_ops = line.get(32..).map(|t| if t.starts_with(' ') { "" } else { t.split_whitespace().next().unwrap_or("") }).unwrap_or("");
        if !INSTR_MNEMONICS.contains(&mn) {
            continue;
        }
        let addr = u16::from_str_radix(addr, 16).unwrap();
        let bytes: Vec<u8> = bytes.split(',').map(|b| u8::from_str_radix(b, 16).unwrap()).collect();
        // bytes must match the ROM image
        for (i, b) in bytes.iter().enumerate() {
            assert_eq!(bus.peek8(addr + i as u16), *b, "listing byte mismatch at {:04x}", addr + i as u16);
        }
        let ins = eec_emu::decode(addr, |a| bus.peek8(a));
        checked += 1;
        // Operands too: SAD's third column (destination first; immediates/targets in hex).
        let ours = ins.operands();
        // SAD renders NORM's operands wrongly ("R0,R30" + "nrml(0)"); its own comment at 3e0b
        // ("normalize time value (R38 Long)") and the following `shldw R34,R30` confirm our
        // order: count register first, then the long.  So NORM is excluded from operand checks.
        let ops_ok = mn == "norm" || ours == sad_ops || (sad_ops.is_empty() && ours.is_empty());
        if !ops_ok {
            op_failures.push(format!("{:04x} {} : SAD '{}' vs ours '{}'", addr, mn, sad_ops, ours));
        }
        if ins.len as usize != bytes.len() || ins.mnemonic() != mn {
            failures
                .entry(mn.to_string())
                .or_default()
                .push(format!("{:04x} {:?}: got {} len {} ({})", addr, bytes, ins.mnemonic(), ins.len, ins));
        }
    }
    let total_fail: usize = failures.values().map(|v| v.len()).sum();
    for (mn, v) in &failures {
        eprintln!("{}: {} mismatches, e.g. {}", mn, v.len(), v[0]);
    }
    eprintln!("checked {} instructions, {} length/mnemonic mismatches, {} operand mismatches", checked, total_fail, op_failures.len());
    for f in op_failures.iter().take(25) {
        eprintln!("  {}", f);
    }
    assert!(checked > 8000, "listing parse looks wrong: only {} instructions", checked);
    assert_eq!(total_fail, 0);
    assert_eq!(op_failures.len(), 0, "operand/target mismatches");
}
