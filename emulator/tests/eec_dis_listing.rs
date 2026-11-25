//! EEC-V build plan V3e (V3.3): eec-dis agrees with dantob's SAD listing of NGIC9
//! (`docs/plans/evidence/eec-v/web/dl-dantob/NGIC9_lst.txt`, made from 12AF_NGIC9A5; its sha256
//! matches) at the reset path and at every vector stub of the code banks 0, 8 and 9: address,
//! bytes and mnemonic per line, whitespace normalised.
//!
//! Normalisation (SAD's spelling against the decoder's): SAD prints a bank prefix `10 0N` as a
//! line of its own (`bank N`) and the instruction after it; eec-dis prints them as one
//! instruction (`rombank N; jump ...`). SAD names the register-bank selects F4-F7 `bnk0`-`bnk3`,
//! eec-dis `bank0`-`bank3`.
mod common;

use std::collections::HashMap;
use std::process::Command;

type Line = (String, String);

/// The listing's code lines by (bank, address): bytes and mnemonic, prefixes merged.
fn listing() -> HashMap<(u8, u16), Line> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/plans/evidence/eec-v/web/dl-dantob/NGIC9_lst.txt");
    let text = String::from_utf8_lossy(&std::fs::read(path).expect("the listing is in the repository")).into_owned();
    let data = ["byte", "word", "vect", "???", "long", "func", "table", "struct", "text", "args", "#args"];
    let mut out = HashMap::new();
    let mut prefix: Option<(u8, u16, String)> = None;
    for l in text.lines() {
        let Some((head, rest)) = l.split_once(": ") else { continue };
        if head.len() != 5 || !head.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) {
            continue;
        }
        let bank = u8::from_str_radix(&head[..1], 16).unwrap();
        let addr = u16::from_str_radix(&head[1..], 16).unwrap();
        let mut words = rest.split_whitespace();
        let (Some(bytes), Some(mn)) = (words.next(), words.next()) else { continue };
        if !bytes.split(',').all(|b| b.len() == 2 && b.bytes().all(|c| c.is_ascii_hexdigit())) || data.contains(&mn) {
            prefix = None;
            continue;
        }
        if mn == "bank" {
            prefix = Some((bank, addr, bytes.to_string()));
            continue;
        }
        if let Some((pb, pa, pbytes)) = prefix.take() {
            if pb == bank && pa.wrapping_add(2) == addr {
                out.insert((bank, pa), (format!("{pbytes},{bytes}"), mn.to_string()));
            }
        }
        let mn = match mn {
            "bnk0" => "bank0",
            "bnk1" => "bank1",
            "bnk2" => "bank2",
            "bnk3" => "bank3",
            m => m,
        };
        out.insert((bank, addr), (bytes.to_string(), mn.to_string()));
    }
    out
}

/// eec-dis's lines from `bank:addr`: (bank, address, bytes, mnemonic), a bank prefix dropped
/// from the mnemonic.
fn dis(rom: &str, bank: u8, addr: u16, count: usize) -> Vec<(u8, u16, String, String)> {
    let out = Command::new(env!("CARGO_BIN_EXE_eec-dis")).args([rom, &format!("{bank:x}:{addr:04x}"), &count.to_string()]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (b, rest) = l.split_once(':').unwrap();
            let (a, rest) = rest.split_once(": ").unwrap();
            let mut w = rest.split_whitespace();
            let bytes = w.next().unwrap().to_string();
            let mut mn = w.next().unwrap().to_string();
            if mn == "rombank" {
                w.next();
                mn = w.next().unwrap().to_string();
            }
            (u8::from_str_radix(b, 16).unwrap(), u16::from_str_radix(a, 16).unwrap(), bytes, mn)
        })
        .collect()
}

/// Compares from `bank:addr` while the listing has code at the address, up to `count` lines or,
/// with `stub`, the first unconditional transfer. Returns the lines compared and the
/// mismatches.
fn compare(lst: &HashMap<(u8, u16), Line>, rom: &str, bank: u8, addr: u16, count: usize, stub: bool, bad: &mut Vec<String>) -> usize {
    let mut n = 0;
    for (b, a, bytes, mn) in dis(rom, bank, addr, count) {
        let Some((lb, lm)) = lst.get(&(b, a)) else { break };
        if (lb, lm) != (&bytes, &mn) {
            bad.push(format!("{b:x}:{a:04x}: listing {lb} {lm}, eec-dis {bytes} {mn}"));
        }
        n += 1;
        if stub && ["ret", "reti", "retei", "jump", "ljmp", "sjmp"].contains(&mn.as_str()) {
            break;
        }
    }
    n
}

#[test]
fn eec_dis_matches_ngic9_lst_at_reset_and_vectors() {
    let rel = "NGIC9/roms/12AF_NGIC9A5.256k.bin";
    let Some(image) = common::required(rel) else { return };
    let rom = common::corpus().join(rel);
    let rom = rom.to_str().unwrap();
    let lst = listing();
    let mut bad = Vec::new();
    // The reset path: 8:2000 (nop; di; jump 2597), then on from 8:2597 to the background loop.
    let reset = compare(&lst, rom, 8, 0x2000, 3, false, &mut bad) + compare(&lst, rom, 8, 0x2597, 400, false, &mut bad);
    assert!(reset >= 200, "{reset} reset-path lines compared");
    // Every vector stub of the code banks: the 40 words at 0x2010 of each, file slots [0, 1, 8, 9].
    let cpu = eec_emu::machine_with_rom(&image).unwrap();
    for bank in [0u8, 8, 9] {
        let mut stubs = 0;
        for i in 0..40u16 {
            let at = 0x2010 + 2 * i;
            let target = u16::from_le_bytes([cpu.bus.rom65(bank, at), cpu.bus.rom65(bank, at + 1)]);
            let n = compare(&lst, rom, bank, target, 8, true, &mut bad);
            assert!(n >= 1, "{bank:x}:{at:04x} -> {target:04x}: not code in the listing");
            stubs += 1;
        }
        assert_eq!(stubs, 40, "bank {bank}");
    }
    assert!(bad.is_empty(), "{} mismatches:\n{}", bad.len(), bad.join("\n"));
}
