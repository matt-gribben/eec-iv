# 03 — Instruction Set (8061 / 8065)

## Purpose

Complete instruction set architecture (ISA) notes for Ford EEC-IV’s **Intel 8061** and **8065** microcontrollers: opcodes, addressing modes, PSW flags, timing (state times), interrupt entry/exit, stack, register/RAM banks, multiply/divide, bit operations, Ford assembler conventions, and disassembler conventions used by the reverse-engineering community.

This topic is **emulator-critical**: a cycle-faithful 8061/8065 core is the foundation for running genuine strategy ROM dumps.

## Status

| Item | State |
|------|--------|
| Primary opcode map (Ford 1991) | Documented |
| Addressing modes + encodings | Documented |
| PSW (8061 vs 8065) | Documented |
| Interrupt vectors / entry | Documented |
| Stack / ALT stack (8065) | Documented |
| RAM/ROM bank opcodes (8065) | Documented |
| State-time timing tables | Documented from Ford pocket guide |
| Community disassembler (SAD) | Cross-checked |
| Signed MUL/DIV prefix (SIGND/FE) | Documented |
| Pseudo-ops / Ford tool mnemonics | Partial — see open questions |
| Undefined opcodes / silicon errata | Partial |

## Files in this folder

| File | Contents |
|------|----------|
| [technical-notes.md](technical-notes.md) | **Main deliverable** — deep ISA synthesis |
| [tables.md](tables.md) | Opcode maps, PSW bits, vectors, register maps, timing |
| [addressing-modes.md](addressing-modes.md) | Encoding of the six addressing modes + prefixes |
| [interrupt-vector.md](interrupt-vector.md) | Interrupt entry, vectors, RETI/RETEI, priority |
| [sources.md](sources.md) | Bibliography with reliability notes |
| [open-questions.md](open-questions.md) | Conflicts, unknowns, next verification steps |

## Related corpus folders

- [`../02-processors/8061/`](../02-processors/8061/) — 8061 silicon / package notes
- [`../02-processors/8065/`](../02-processors/8065/) — 8065 enhancements
- [`../02-processors/8096/`](../02-processors/8096/) — commercial MCS-96 context (related, not identical)
- [`../04-memory-map/`](../04-memory-map/) — SFR and external memory layout
- [`../05-hardware-io/`](../05-hardware-io/) — HSI/HSO/ADC side effects of SFRs
- [`../08-emulator-notes/`](../08-emulator-notes/) — decode/execute design
- [`../07-tools-and-community/`](../07-tools-and-community/) — SAD, Binary Editor, TunerPro XDF
- [`../10-sources/`](../10-sources/) — local copies of primary PDFs/scans

## Quick architecture summary (FACT)

- **Family:** Register-to-register 16-bit CPU, no accumulator. RALU operates directly on the on-chip register file.
- **Origin:** 8061 is the Ford automotive precursor; commercial MCS-96/8096 is a derivative with different memory bus and I/O. Do **not** assume 8096 opcodes or reset vectors apply unchanged.
- **Data types:** bit, byte, word (16), double-word (32) for subset (shifts, mul/div results, normalize).
- **Six addressing modes** on the “A” (source) operand of most 2/3-op instructions: direct, immediate, indirect, indirect auto-increment, short indexed, long indexed.
- **Zero register:** address `0000` / `0001` always reads as zero (writes ignored). Enables absolute addressing via short/long indexed off R0.
- **Stack:** word stack growing downward via SP at `0010h` (8061) or `0020h` (8065). 8065 has alternate stack pointer at `0022h` and FE-prefixed ALT stack ops.
- **Reset:** PC ← `0x2000`. 8065 also forces ROM bank 8, RAM bank 0, PSW with I=0.
- **Key 8061-only:** `RETI` (F1), `NORM` (0F).
- **Key 8065-only:** `RETEI` (F1), `BANK0–3` (F4–F6, FD), `ROMBANK` (10), ALT stack variants, dual stack, expanded PSW with bank fields.

## Emulator checklist (high priority)

1. Decode addressing mode from opcode LSBs and (for multi-mode groups) operand byte parity.
2. Implement PSW flags Z, N, V, VT, C, ST correctly; precomputed N+Z and C+Z are *results of flags*, not independent storage in 8096 literature — Ford shows them as PSW bits 2 and 1.
3. Interrupt push of PC then vector fetch; RETI clears I/O status bit 4 (8061) vs RETEI sets I and returns (8065).
4. FE prefix: signed mul/div **and** (on 8065) ALT stack selector for CALL/RET/PUSH/POP family.
5. 8065 register banks (PSW bits 8–9) and ROM bank (PSW bits 10–13 + ROMBANK latch).
6. Word accesses require even addresses; odd word behavior is silicon-dependent (see open questions).
7. State times: one state = 3 XTAL periods on both 8061 and 8065; timings differ per chip for some ops (Ford tables list B/ST pairs).
