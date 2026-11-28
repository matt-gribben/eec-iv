//! Assembler round trip (`docs/plans/assembler.md` A2): bytes decoded, printed as assembler text
//! (`Instr::asm`), assembled again, must give the same bytes, for every opcode of both CPUs with
//! many operand patterns; and whole images, disassembled linearly, must reassemble to the same
//! file. The images are test fixtures from the research corpus (skipped without it).
mod common;

use eec_emu::asm::{assemble_str, disassemble};
use eec_emu::decode::{decode, decode_8065, AluOp, Kind};
use eec_emu::CpuKind;
use std::collections::BTreeSet;

/// xorshift64: deterministic operand bytes without a dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
}

fn assemble_at(cpu: CpuKind, addr: u16, text: &str) -> Vec<u8> {
    let c = if cpu == CpuKind::I8065 { 8065 } else { 8061 };
    let p = assemble_str(&format!(".cpu {c}\n.org 0x{addr:x}\n{text}")).unwrap_or_else(|e| panic!("{text} at {addr:04x}: {}", e[0]));
    p.to_bin()
}

fn roundtrip_opcodes(cpu: CpuKind) {
    let mut rng = Rng(0x8061_8065_2026_1128 ^ cpu as u64);
    let mut kinds = BTreeSet::new();
    let (mut exact, mut raw) = (0, 0);
    for op in 0..=255u8 {
        for case in 0..96 {
            let mut buf = [0u8; 16];
            buf.iter_mut().for_each(|b| *b = rng.byte());
            buf[0] = op;
            // 8065: put ROMBANK and FE prefixes in front of some cases (a clean bank nibble mostly).
            if cpu == CpuKind::I8065 && case % 4 == 1 {
                buf.copy_within(0..5, 2);
                buf[0] = 0x10;
                buf[1] = if case % 32 == 1 { rng.byte() } else { rng.byte() & 0x0F };
            }
            if case % 8 == 2 {
                buf.copy_within(0..6, 1);
                buf[0] = 0xFE;
            }
            let addr = 0x2000 + (rng.next() % 0xDFF0) as u16;
            let ins = if cpu == CpuKind::I8065 { decode_8065(addr, |a| buf[a.wrapping_sub(addr) as usize]) } else { decode(addr, |a| buf[a.wrapping_sub(addr) as usize]) };
            let bytes = &buf[..ins.len as usize];
            match ins.asm(bytes) {
                Some(text) => {
                    assert_eq!(assemble_at(cpu, addr, &text), bytes, "{cpu:?} {bytes:02x?} printed `{text}` at {addr:04x}");
                    kinds.insert(ins.mnemonic());
                    exact += 1;
                }
                None => {
                    // Only the forms with no exact text may fall back to `.byte`.
                    let muldiv = matches!(ins.kind, Kind::Alu3 { op: AluOp::Mul, .. } | Kind::Alu2 { op: AluOp::Mul | AluOp::Div, .. });
                    let junk_prefix = ins.signed && !muldiv;
                    let dirty_bank = ins.rombank.is_some() && bytes[1] > 0x0F;
                    assert!(
                        matches!(ins.kind, Kind::Illegal(_) | Kind::IntNop) || junk_prefix || dirty_bank,
                        "{cpu:?} {bytes:02x?} ({ins}) has no assembler text"
                    );
                    raw += 1;
                }
            }
        }
    }
    eprintln!("{cpu:?}: {exact} exact, {raw} raw, {} mnemonics", kinds.len());
    // Every mnemonic the decoder produces (each opcode, and each with FE) was covered.
    let mut all = BTreeSet::new();
    for op in 0..=255u8 {
        for buf in [[op, 0x30, 0x32, 0x34, 0, 0, 0, 0], [0xFE, op, 0x30, 0x32, 0x34, 0, 0, 0]] {
            let ins = if cpu == CpuKind::I8065 { decode_8065(0x2000, |a| buf[(a - 0x2000) as usize]) } else { decode(0x2000, |a| buf[(a - 0x2000) as usize]) };
            if ins.asm(&buf[..ins.len as usize]).is_some() {
                all.insert(ins.mnemonic());
            }
        }
    }
    assert_eq!(kinds, all, "{cpu:?}: mnemonics not covered");
}

#[test]
fn every_8061_form_round_trips() {
    roundtrip_opcodes(CpuKind::I8061);
}

#[test]
fn every_8065_form_round_trips() {
    roundtrip_opcodes(CpuKind::I8065);
}

/// Disassemble `view` (a 64 KB address-space view) from 0x2000 and reassemble it.
fn image_roundtrip(name: &str, cpu: CpuKind, view: &[u8]) {
    let src = disassemble(cpu, 0x2000, &view[0x2000..]);
    let p = assemble_str(&src).unwrap_or_else(|e| panic!("{name}: {} errors, first {}", e.len(), e[0]));
    let img = p.to_image().expect("no bytes below 0x2000");
    let first = img.iter().zip(&view[0x2000..]).position(|(a, b)| a != b);
    assert_eq!(first, None, "{name}: first difference at 0x{:04x}", first.unwrap_or(0) + 0x2000);
    let lines = src.lines().count();
    let raw = src.lines().filter(|l| l.trim_start().starts_with(".byte")).count();
    eprintln!("{name}: {lines} lines, {raw} as .byte");
}

fn banks(image: &[u8]) -> Vec<(u8, Vec<u8>)> {
    eec_emu::image::classify(image).expect("image classifies").1
}

#[test]
fn homebrew_8065_test_program_round_trips() {
    let Some(rom) = common::required("roms/test-programs/sfr-0x100/0x100_v001.bin") else { return };
    for (bank, view) in banks(&rom) {
        image_roundtrip(&format!("0x100_v001 bank {bank}"), CpuKind::I8065, &view);
    }
}

#[test]
fn ford_images_round_trip() {
    // 8061 (32 KB), 8065 single bank (P3M) and four banks (256 KB).
    let Some(a9l) = common::a9l_image() else { return };
    let mut view = vec![0xFFu8; 0x10000];
    view[0x2000..0x2000 + a9l.len()].copy_from_slice(&a9l);
    image_roundtrip("A9L", CpuKind::I8061, &view);
    for rel in ["P3MA/roms/P3M.bin", "NGIC9/roms/12AF_NGIC9A5.256k.bin"] {
        let rom = common::rom(rel).expect("corpus present");
        for (bank, view) in banks(&rom) {
            image_roundtrip(&format!("{rel} bank {bank}"), CpuKind::I8065, &view);
        }
    }
}
