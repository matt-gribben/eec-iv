# Addressing Modes and Instruction Formats

**Primary source:** Ford Pocket Reference Guide, January 1991, pages C14–C15, C12 notes 3–4.  
**Cross-check:** MCS-96 literature (conceptually identical mode set); SAD decoder.

---

## 1. The six modes (FACT)

Every multi-mode arithmetic/logical/load instruction’s **A-operand** may use:

| # | Name | Assembly (Ford style) | Effective address / value |
|---|------|----------------------|---------------------------|
| 1 | Direct | `Rb` or `RA` | Register file address (8-bit) |
| 2 | Immediate | `=data` | Constant in instruction stream |
| 3 | Indirect | `@RA` | EA = contents of word reg RA |
| 4 | Indirect auto-increment | `(RA)+` | EA = [RA]; then RA += size |
| 5 | Short indexed | `disp(RA)` | EA = RA + sign/zero-ext disp8 |
| 6 | Long indexed | `disp(RA)` | EA = RA + disp16 |

FACT (SWMAN pp. 3-8, 3-16, corrected 2026-11-28): Ford writes immediates with `=`, auto-increment as `(Base)+` and both index forms as `Offset(Base)`; the assembler picks short or long from the offset. Direct operands are plain addresses or labels (`ADCB ^2A,^B6`). The `#` and `[ ]` spellings are MCS-96 and community (SAD) usage.

**B and D operands** (2nd/3rd register numbers) are **direct-only** and must name on-chip registers.

---

## 2. Opcode low bits select mode class (FACT)

For the large 4-opcode groups (e.g. `A0–A3` LDW):

| Opcode & 3 | Class |
|------------|--------|
| `…0` (xx00) | Direct |
| `…1` (xx01) | Immediate |
| `…2` (xx10) | Indirect **or** Short Indexed |
| `…3` (xx11) | Indirect Auto **or** Long Indexed |

### 2.1 Second-byte parity (FACT — Ford note 3)

When opcode selects the `@/()` pair:

| Second byte | Mode |
|-------------|------|
| **Even** | Indirect (`@RA`) or Short Indexed (`offset(RA)`) |
| **Odd** | Indirect Auto (`(RA)+`) or Long Indexed (`offset(RA)`) |

Further: Short vs Indirect distinguished by presence of following displacement byte(s); Long vs Auto similarly.

Ford note 4: Long Indexed and Indirect-Auto encodings are designed so the “mode byte” word-register field is consistent with Short/Indirect.

---

## 3. Instruction format summary (FACT — Ford C14)

### 3.1 Operand counts

| #ops | Layout | Example |
|------|--------|---------|
| 0 | `[OP]` | NOP, EI, BANK0 |
| 1 | `[OP] [addr/mode]` | CLRB Ra |
| 2 | `[OP] [A-mode…] [Rb]` | AD2B Ra, Rb |
| 3 | `[OP] [A-mode…] [Rb] [Rd]` | AD3W Ra, Rb, Rd |

### 3.2 Mode byte formats

```
Direct:              [ Ra 7:0 ]
8065 word-direct:    [ RA 7:1 | X ]   X=0 even bank field nuance (Ford diagram)
Immediate byte:      [ data ]
Immediate word:      [ data_lo ] [ data_hi ]     little-endian
Indirect:            [ RA 7:1 | 0 ]
Indirect auto:       [ RA 7:1 | 1 ]
Short indexed:       [ RA 7:1 | 0 ] [ index8 ]
Long indexed:        [ RA 7:1 | 1 ] [ index_lo ] [ index_hi ]
```

**INFERENCE:** Word register addresses are even; the low bit of the mode byte is the mode flag, not address bit 0 — identical to MCS-96 convention.

### 3.3 Control-transfer formats

| Type | Format | Displacement |
|------|--------|--------------|
| Long call/jump | `[OP] [disp_lo] [disp_hi]` | 16-bit relative |
| Short call/jump | `[OP_with_high_bits] [disp]` | 11-bit relative (sign + mid bits in opcode) |
| Conditional jump | `[OP] [disp]` | 8-bit relative |
| Bit test jump | `[OP] [Ra] [disp]` | 8-bit relative |
| DJNZ | `[OP] [Rb] [disp]` | 8-bit relative |

**PC-relative base (FACT):** Displacement added to PC of **next** instruction (standard MCS-96). Taken branch +4 states (Ford note 6).

### 3.4 SJMP / SCALL 11-bit encoding (FACT)

Opcodes `20–27` (SJMP) and `28–2F` (SCALL):

- Opcode bits encode sign + upper portion of displacement.
- Following byte is low 8 bits of displacement field.
- Ford: “b2–b0 of the opcode specify the sign bit and the 2 MSBs of the address displacement; b3 is always 0 (SJMP) or 1 (SCALL).”

Exact bit packing matches MCS-96 SJMP/SCALL; SAD implements this in `sjm`/`scl` handlers.

---

## 4. Prefixed formats (FACT — Ford C14)

```
Signed:     [ FE ] [ mul/div op … ]
ROMBANK:    [ 10 ] [ 0 | bank3:0 ] [ op … ]     ; 8065
Dual:       [ 10 ] [ bank ] [ FE ] [ op … ]     ; 8065
ALT:        [ FE ] [ call/ret/push/pop op … ]   ; 8065 stack family
```

**Order:** ROMBANK outermost, then FE, then true opcode (SAD comment: bank AND fe as prefix = 3 bytes).

---

## 5. Zero-register absolute addressing (FACT + idiom)

```
LDW  R16, 0x0A00[R0]   ; load from absolute 0x0A00 (KAM region example)
STB  0x0003[R0], R20   ; store to bidirectional port
```

Because R0 ≡ 0, long/short indexed off R0 = absolute address. This is ubiquitous in EEC strategies.

---

## 6. Auto-increment size (FACT / MCS-96)

After indirect auto-increment access:

- Byte operation: register += 1  
- Word operation: register += 2  

Used for block copy and table walks:

```
LDB  R30, [R20]+    ; *R20++, byte
LDW  R40, [R22]+    ; *R22, R22+=2
```

---

## 7. Store operand order (FACT — Ford note 16)

Assembler: `STW breg, areg` / `STB breg, areg` — the data register first, the address second (FACT: SWMAN p. 3-164; corrected 2026-11-28).

Machine: `[OP][A encoding][B reg]` — A is the **address** expression, B is **data source**.

Consistent with “A then B” memory order of other ops; only the English reading of “store” differs.

---

## 8. Illegal combinations (FACT)

| Restriction | Ref |
|-------------|-----|
| No immediate mode for ST/STB | Ford map (ua cells C1/C5) |
| No immediate for POP | (ua) CD |
| SIGND only before MUL/DIV | Note 9 |
| ML3W long-index + SFR hi-byte hazard (8061) | Note 15 |
| Unassigned opcodes | Do not use |

---

## 9. Emulator decode pseudocode

```
fn decode(pc):
  prefixes = []
  op = fetch8(pc++)
  if cpu==8065 and op==0x10:
     bank = fetch8(pc++) & 0x0F
     prefixes.push(ROMBANK(bank))
     op = fetch8(pc++)
  if op==0xFE:
     prefixes.push(FE)
     op = fetch8(pc++)
  entry = TABLE[op]
  if entry.invalid: return ILLEGAL
  mode = op & 3  # for grouped ops
  ops = parse_operands(entry, mode, pc)
  return Instr(entry, ops, prefixes)
```

---

## 10. Worked bytes

### AD3W R10, R12, R14 (direct)

Opcode AD3W direct = `44`  
Encoding: `44 0A 0C 0E`  
Meaning: R14 = R12 + R10

### LDW R20, #0x1234 (immediate)

Opcode `A1`  
Encoding: `A1 34 12 14`  
Meaning: R20 = 0x1234

### JNB3 iodone (bit clear jump)

Opcode JNB3 = `33`  
Encoding: `33 0A dd` where `0A` is I/O status register address, `dd` relative displacement.
