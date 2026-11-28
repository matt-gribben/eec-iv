# Plan: an 8061/8065 assembler (`eec-asm`)

Written 2026-11-28. Status: A0-A4 built on `claude/intelligent-heisenberg-75ba8u` and merged to `main` 2026-11-28; A5 open.

## 1. Why

The project can read code (`decode.rs`, `eec-dis`) but cannot write it. An assembler gives:

- homebrew test programs for the 8061 and 8065 cores, written as source and kept in tests, like
  the community `sfr-0x100` programs that were run on real modules;
- a byte-exact round trip (bytes → `eec-dis --asm` → `eec-asm` → bytes), the strongest check
  there is that the decoder, the printer and the encoder agree on every form;
- demo programs (a generated neural net, Morse on a lamp output, tunes on the timed outputs)
  that run in the emulator as an unknown ROM, which is what AGENTS.md rule 5 asks the system to
  support.

Nothing here is tied to a strategy or a ROM. Test programs live in test code.

## 2. Sources

The encoder is the inverse of `src/decode.rs`, which already carries the FACT citations (Ford
pocket guide C12-C15, SWMAN 3-3/3-4, HWREF §6-5.13.3, SAD 4.13 `opctbl`). Nothing new is
assumed about the ISA: every form the assembler writes is a form the decoder reads, and the
round-trip tests prove it.

The syntax below follows the project's own disassembly (SAD mnemonics and operand order), so
`eec-dis --asm` output reassembles. Ford's own syntax is documented in the *EEC-IV Software
Manual* (SWMAN; in git as parts, rebuilt by `research/10-sources/join-large-files.sh`): chapter 3 gives every
instruction's "Assembler Format" with software examples (source beside machine code), and chapter
10 (pp. 10-1 to 10-9) summarises the VAX cross-assembler EC4RMA, with its pseudo-ops (Table 10-2)
and special characters (Table 10-4). The *8061/8065 Cross-Assembler User's Guide* itself (V1.5/V1.6,
CAESD) is not public (searched 2026-11-28). FACT, SWMAN: Ford writes the A operand first and the
destination last (`AD3W A,B,D`, p. 3-16), except stores (`STW breg,areg`, p. 3-164); immediates
`=data`, indirect `@reg`, auto-increment `(reg)+`, indexed `offset(reg)` (pp. 3-8, 3-16); registers
as plain addresses (`ADCB ^2A,^B6`); hex `^EF16` (p. 1-2); the location counter `*`; bit jumps
`JB3 breg,label`; shifts `SHLW =count,breg`; `SKP`, `ORRB`/`ORRW`, `XRB`/`XRW`; signed forms
`SML2W` or a `SIGND` line; `ROMBANK n` and `mnemonicALT` (pp. 3-16 ff.). A Ford-syntax mode is A5
work; its test set is SWMAN's software examples.

## 3. Syntax

One statement per line. `;` starts a comment. Mnemonics, registers and directives are
case-insensitive; labels are case-sensitive.

**Operand order** is the order `eec-dis` prints (SAD order, destination first): `ad3w Rd,Rb,A`,
`ad2w Rb,A`, `ldw Rb,A`, `stw Rb,A` (store Rb at A). This is the reverse of Ford's source order
for three-operand forms (`AD3W Ra,Rb,Rd`), so Ford-order text is not accepted.

**Numbers:** `123` decimal, `0x7B`, `7Bh` (leading digit) or `$7B` hex, `0b0111_1011` binary,
`'A'` a character. `_` separates digits.

**Registers:** `R<hex>` (`R30`, `Rfe`), as `eec-dis` prints them, 0x00-0xFF; or a name from
`.reg`.

**A operand (six modes):**

| Mode | Written | Also accepted |
|---|---|---|
| direct | `R30` | |
| immediate | `#expr` | |
| indirect | `[R30]` | `@R30` |
| indirect, increment | `[R30++]` | `[R30]+` |
| indexed | `[R30+expr]`, `[R30-expr]` | `expr[R30]` |

Indexed takes the short form when the displacement fits a signed byte, else the long form.
`:s` or `:l` after the operand forces one (`[R30+4]:l`). The indirect and indexed registers must
be even (the low bit of the mode byte is the mode flag).

**Branches** take an expression (a label or an address in the code's bank). `sjmp`/`scall` reach
±1 KB, `jcc`, `jb`/`jnb` and `djnz` ±128 bytes, `jump`/`call` the whole bank. Out of range is an
error.

**Other forms**, as `eec-dis` prints them: `shlw R30,#5` or `shlw R30,R31` (a count register must
be 0x10 or above); `jb B3,R30,label` (also `jb R30,3,label`); `norm R31,R30`; signed multiply and
divide `sml2w`, `sml3w`, `sdivw`, ...; 8065 `bank0`-`bank3`, `retei`, the ALT stack forms
`callalt`, `scallalt`, `retalt`, `pushalt`, `popalt`, `pushpalt`, `poppalt` (SAD's `calla`,
`reta`, `pusha`, ... also accepted); `rombank n` as a statement of its own before the instruction
it modifies (it is the 2-byte prefix `10 0n`).

**Directives:**

| Directive | Meaning |
|---|---|
| `.cpu 8061` / `.cpu 8065` | Target (default 8061). 8065-only forms are refused on the 8061. |
| `.org expr` | Set the location counter (may not move backwards over emitted bytes). |
| `.byte e, ...` / `.db` | Bytes; strings `"..."` emit their bytes. |
| `.word e, ...` / `.dw` | Little-endian words. |
| `.ascii "..."`, `.asciz "..."` | String, string with a terminating 0. |
| `.fill n[, v]` | `n` bytes of `v` (default 0xFF). |
| `.align n` | Pad with 0xFF to a multiple of `n`. |
| `.equ name, e` / `name = e` | Constant. |
| `.reg name, e` | Register alias (usable where a register is). |
| `.include "file"` | Text include (depth limit 8, size limit as `bounded`). |
| `.incbin "file"` | Raw bytes (size limit as `bounded`), for tables and model weights. |

**Expressions:** `+ - * / % << >> & | ^ ~`, parentheses, `lo(e)`, `hi(e)`, `.` (the current
address), labels and constants. Forward references are allowed anywhere; sizes are resolved by
iterating the layout until it is stable (index forms only grow, so it terminates).

## 4. Output

- `bin`: the bytes from the lowest to the highest address emitted, gaps 0xFF.
- `image`: a 56 KB image of 0x2000-0xFFFF, gaps 0xFF, which the loader classifies like any other
  image (an 8065 program with the 8065 vectors and `ldw R20,#sp` is an 8065 single-bank image).
- `--list`: a listing with address, bytes and source line.

## 5. Steps

- **A0 Printer.** `Instr::asm()` in `decode.rs`: the exact assembler text for an instruction,
  numbers in `0x` hex, branch targets as absolute addresses, forms with no exact text (illegal
  opcodes, F7, FE before an instruction that ignores it) as `.byte`. `eec-dis --asm` prints it.
- **A1 Assembler core.** `src/asm/`: lexer, expressions, statements, the encoder (the inverse of
  `decode_body` and `decode_8065`), layout to a fixed point, directives, typed errors
  (`AsmError` with file and line), and the listing. No new dependencies. Bounded input.
- **A2 Round-trip tests.** For both CPUs: every opcode with many operand byte patterns,
  decoded, printed with `asm()`, assembled, and compared byte for byte. Hand-written cases for
  each mode, each directive and each error. When the corpus is present: the whole `sfr-0x100`
  image disassembled linearly and reassembled to the identical file.
- **A3 `eec-asm` CLI.** `eec-asm <src.s> -o <out> [--format bin|image] [--list <file>]`.
- **A4 A program on the machine.** Tests that assemble small 8061 and 8065 programs (vectors,
  stack, a loop that computes into RAM, the watchdog served), load them with `machine_with_rom`,
  check the classification and run them to a result in RAM.
- **A5 Later (not built).** A Ford-syntax mode (§2), checked against SWMAN's software examples;
  `.bank` and multi-bank 8065 images (112 KB and 256 KB, written in
  the layouts `image.rs` detects, or with a bank map); local labels; macros; auto-sized branch
  pseudo-ops; an assembler pane in the UI on the same core.
