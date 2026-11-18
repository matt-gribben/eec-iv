# 8061 / 8065 — Tables

Primary source unless noted: Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide*, January 1991 (pages C2–C15, A3, A6, B2–B3, B8–B9). Cross-checked with SAD 4.13 `opcind[]` and eectch98 Tables 9–14.

---

## 1. Full opcode map (hex)

Legend: **bold** = 8065-only (or 8065-different semantic). *italic* = 8061-only. `(ua)` = unassigned. Mode groups: four consecutive opcodes = d / = / @ / ().

### 1.1 Map 00–7F

|  | x0 | x1 | x2 | x3 | x4 | x5 | x6 | x7 | x8 | x9 | xA | xB | xC | xD | xE | xF |
|--|----|----|----|----|----|----|----|----|----|----|----|----|----|----|----|-----|
| **0x** | SKP | CLRW | CPLW | NEGW | (ua) | DECW | SEXW | INCW | SHRW | SHLW | ASRW | (ua) | SHRDW | SHLDW | ASRDW | *NORM* |
| **1x** | **ROMBANK** | CLRB | CPLB | NEGB | (ua) | DECB | SEXB | INCB | SHRB | SHLB | ASRB | (ua) | (ua) | (ua) | (ua) | (ua) |
| **2x** | SJMP | SJMP | SJMP | SJMP | SJMP | SJMP | SJMP | SJMP | SCALL | SCALL | SCALL | SCALL | SCALL | SCALL | SCALL | SCALL |
| **3x** | JNB0 | JNB1 | JNB2 | JNB3 | JNB4 | JNB5 | JNB6 | JNB7 | JB0 | JB1 | JB2 | JB3 | JB4 | JB5 | JB6 | JB7 |
| **4x** | AN3W d | AN3W = | AN3W @ | AN3W () | AD3W d | AD3W = | AD3W @ | AD3W () | SB3W d | SB3W = | SB3W @ | SB3W () | ML3W d | ML3W = | ML3W @ | ML3W () |
| **5x** | AN3B d | AN3B = | AN3B @ | AN3B () | AD3B d | AD3B = | AD3B @ | AD3B () | SB3B d | SB3B = | SB3B @ | SB3B () | ML3B d | ML3B = | ML3B @ | ML3B () |
| **6x** | AN2W d | AN2W = | AN2W @ | AN2W () | AD2W d | AD2W = | AD2W @ | AD2W () | SB2W d | SB2W = | SB2W @ | SB2W () | ML2W d | ML2W = | ML2W @ | ML2W () |
| **7x** | AN2B d | AN2B = | AN2B @ | AN2B () | AD2B d | AD2B = | AD2B @ | AD2B () | SB2B d | SB2B = | SB2B @ | SB2B () | ML2B d | ML2B = | ML2B @ | ML2B () |

### 1.2 Map 80–FF

|  | x0 | x1 | x2 | x3 | x4 | x5 | x6 | x7 | x8 | x9 | xA | xB | xC | xD | xE | xF |
|--|----|----|----|----|----|----|----|----|----|----|----|----|----|----|----|-----|
| **8x** | ORW d | ORW = | ORW @ | ORW () | XRW d | XRW = | XRW @ | XRW () | CMPW d | CMPW = | CMPW @ | CMPW () | DIVW d | DIVW = | DIVW @ | DIVW () |
| **9x** | ORB d | ORB = | ORB @ | ORB () | XORB d | XORB = | XORB @ | XORB () | CMPB d | CMPB = | CMPB @ | CMPB () | DIVB d | DIVB = | DIVB @ | DIVB () |
| **Ax** | LDW d | LDW = | LDW @ | LDW () | ADCW d | ADCW = | ADCW @ | ADCW () | SBBW d | SBBW = | SBBW @ | SBBW () | LDZBW d | LDZBW = | LDZBW @ | LDZBW () |
| **Bx** | LDB d | LDB = | LDB @ | LDB () | ADCB d | ADCB = | ADCB @ | ADCB () | SBBB d | SBBB = | SBBB @ | SBBB () | LDSBW d | LDSBW = | LDSBW @ | LDSBW () |
| **Cx** | STW d | (ua) | STW @ | STW () | STB d | (ua) | STB @ | STB () | PUSHW d | PUSHW = | PUSHW @ | PUSHW () | POPW d | (ua) | POPW @ | POPW () |
| **Dx** | JNST | JLEU | JGT | JNC | JNVT | JNV | JGE | JNE | JST | JGTU | JLE | JC | JVT | JV | JLT | JE |
| **Ex** | DJNZ | (ua) | (ua) | (ua) | (ua) | (ua) | (ua) | JUMP | (ua) | (ua) | (ua) | (ua) | (ua) | (ua) | (ua) | CALL |
| **Fx** | RET | **RETI/RETEI** | PUSHP | POPP | **BANK0** | **BANK1** | **BANK2** | INT† | CLC | STC | DI | EI | CLRVT | **BANK3** | SIGND | NOP |

† INT/F7: internal vector path; as program opcode = NOP (Ford).  
RETI = 8061; RETEI = 8065.

### 1.3 Prefixes (not standalone ops in map sense)

| Byte | Name | Notes |
|------|------|-------|
| FE | SIGND / ALT | Before MUL/DIV → signed; before stack/call family on 8065 → ALT stack |
| 10 | ROMBANK | 8065; next insn uses temp ROM bank (low nibble of following bank byte) |

---

## 2. 8096 vs 8061/8065 opcode differences

From eectch98 Table 9 / Ford:

| Opcode | 8096 | 8061 | 8065 |
|--------|------|------|------|
| 10 | — | — | ROMBANK |
| E3 | BR (indirect) | — | — |
| F1 | — | RETI | RETEI |
| F4 | — | — | BANK0 |
| F5 | — | — | BANK1 |
| F6 | — | — | BANK2 |
| FD | NOP | — / NOP | BANK3 |
| FF | RST | NOP | NOP |
| 0F | NORML | NORM | — (8061 only per Ford †) |

---

## 3. PSW bit fields

### 3.1 8061

| Bit | Name | Reset contribution (`7F00`) |
|-----|------|------------------------------|
| 15 | I | 0 |
| 14–8 | 1 (fixed) | 1s |
| 7 | Z | 0 |
| 6 | N | 0 |
| 5 | V | 0 |
| 4 | VT | 0 |
| 3 | C | 0 |
| 2 | N+Z | 0 |
| 1 | C+Z | 0 |
| 0 | ST | 0 |

### 3.2 8065

| Bit | Name | Reset (`6000`) |
|-----|------|----------------|
| 15 | I | 0 |
| 14 | 1 | 1 |
| 13–10 | MB3–0 (ROM bank) | bank 8 |
| 9–8 | RB1–0 (RAM bank) | 0 |
| 7–0 | Z N V VT C N+Z C+Z ST | 0 |

---

## 4. Conditional jump flag conditions

From Ford C7–C8 / C15.

| Mnemonic | Aliases | Condition |
|----------|---------|-----------|
| JB0–7 | | bit n = 1 |
| JNB0–7 | | bit n = 0 |
| JC | JGEU, JNLTU | C = 1 |
| JNC | JLTU, JNGEU | C = 0 |
| JE | JZ, JEQ | Z = 1 |
| JNE | JNZ | Z = 0 |
| JGE | JNLT, JPOS | N = 0 (signed ≥) |
| JGT | JNLE | (N+Z) = 0 (signed >) |
| JLE | JNGT | (N+Z) = 1 (signed ≤) |
| JLT | JNGE, JNEG | N = 1 (signed <) |
| JGTU | JNLEU | (C+Z) = 1 — **verify vs C=1&Z=0**; Ford C15 unsigned table uses C&Z combos |
| JLEU | JNG TU | C=0 or Z=1 (unsigned ≤) |
| JNST | | ST = 0 |
| JST | | ST = 1 |
| JNV | | V = 0 |
| JV | | V = 1 |
| JNVT | | VT = 0 (and clears interaction per 8096-like — see open Q) |
| JVT | | VT = 1 |

**FACT (Ford C15):** After CMP, select jump using tables for signed vs unsigned desired relations. Example unsigned B>A → JGTU with expected flags C=1,Z=0.

---

## 5. Interrupt vectors

### 5.1 8061 (8 sources)

| Pri | Source | Vector |
|-----|--------|--------|
| Highest | HSI #0 | 0x201E |
| High | HSI #1 | 0x201C |
| High | HSO output int #1 | 0x201A |
| Low | External interrupt | 0x2018 |
| Low | HSI data available | 0x2016 |
| Low | A/D end-of-conversion | 0x2014 |
| Low | Master I/O timer overflow | 0x2012 |
| Lowest | HSO output int #2 | 0x2010 |

Mask/pending bit order (0008/0009): bit7=HSI0 … bit0=HSO int2 (eectch98 Table 14).

### 5.2 8065 (expanded — Ford B8)

Vectors from `0x2010` through `0x205E` covering HSO#0–#F, HSI, A/D immediate/timed, alt timer, counters, software interrupts #16–#1F. Full bit maps in Ford B8; see [interrupt-vector.md](interrupt-vector.md).

**Reset PC:** `0x2000` (both). 8065 also ROM bank 8.

---

## 6. Register / SFR quick map

### 6.1 8061 essentials

| Addr | Function |
|------|----------|
| 00–01 | Zero |
| 02 | LSO |
| 03 | Bidirectional I/O |
| 04–05 | A/D lo / hi; write cmd / watchdog |
| 06–07 | I/O timer |
| 08–09 | Int mask / pending |
| 0A | I/O status |
| 0B–0F | HSI/HSO holding |
| **10–11** | **SP** |
| 12–FF | Registers |

### 6.2 8065 essentials

| Addr | Function |
|------|----------|
| 00–01 | Zero |
| 02–1F | Expanded SFRs |
| **11** | **Memory bank select** |
| **20–21** | **SP** |
| **22–23** | **ALT SP** |
| 24–FF | Reg file (bank 0) |
| 100–3FF | Banks 1–3 windows |

---

## 7. Representative state times (Ford summary samples)

Values are **bytes / states** for direct mode unless noted. Format `B ST` or `B STon/SToff` for internal/external.

| Instruction | Direct (typ.) | Notes |
|-------------|---------------|-------|
| NOP | 1 / 4 | |
| CLRW | 2 / 4 | |
| AD2W | 3 / 4 | |
| AD3W | 4 / 5 | |
| LDW | 3 / 4 | |
| STW | 3 / 4 | |
| CMPW | 3 / 4 | |
| PUSHW (int) | 2 / 8 | ext higher |
| POPW (int) | 2 / 12 | |
| RET | 1 / 12 | |
| RETI/RETEI | 1 / **12/16** (int/ext stack) | pocket C9; I/O Status side effects (8061) vs PSW.I←1 (8065) |
| PUSHP | 1 / **8/12** | F2; software ISR frame |
| POPP | 1 / **9/13** | F3; DI before POPP on 8061 |
| CALL | 3 / 13 or 15 (8061) / 12/15 (8065) | PC-only push |
| SJMP | 2 / 8 taken path +4 if taken overall note | +4 if jump taken |
| ML2W | 3 / 25 | long |
| DIVW | 3 / 25 | long |
| BANK0 | 1 / 4 | 8065 |
| **Interrupt Service (entry)** | — / **21/23** | pocket C10: Vector Read; SP-=2; Stack←PC; PC←vector (PSW **not** pushed) |
| ROMBANK | 2 / 4 | 8065 |

**Shift extra:** +1 state per count position (Ford note 10).  
**SIGND prefix:** +1 byte, +4 states.  
**ALT postfix:** +4 states.

*Full per-mode matrix is in Ford C4–C10 scans under `../10-sources/EEC-IV_hbook/`.*

---

## 8. SAD opcind[] (reference implementation)

From tvrfan SAD 4.13 `Core.cpp` (indices into `opctbl`, 0 = invalid):

```
// 0x00-0x0F
80,89,96,91,0,98,100,93,4,1,5,0,6,3,7,94,
// 0x10-0x1F
112,88,95,90,0,97,99,92,8,2,9,0,0,0,0,0,
// 0x20-0x2F
81×8, 82×8,
// 0x30-0x3F
70×8, 71×8,
// 0x40-0x4F
13×4, 25×4, 29×4, 20×4,
// ... (see Core.cpp for remainder)
// 0xF0-0xFF
76,78,84,86,107,108,109,0,102,101,103,104,105,110,111,106
// RET,RETI,PSHP,POPP,Bnk0,Bnk1,Bnk2,,CLC,STC,DI,EI,CLVT,Bnk3,SIGN,NOP
```

Useful as a machine-readable cross-check when implementing a decoder.

---

## 9. Mnemonic rename sheet (8096 ASM96 ↔ Ford/SAD)

| 8096 | Ford / SAD |
|------|------------|
| CLR | CLRW |
| NOT | CPLW |
| EXT | SEXW |
| MULU | ML2W / ML3W |
| DIVU | DIVW |
| LD | LDW |
| LDBZE | LDZBW |
| LDBSE | LDSBW |
| ST | STW |
| PUSHF | PUSHP |
| POPF | POPP |
| LJMP | JUMP |
| LCALL | CALL |
| SHRA | ASRW |
| NORML | NORM |
| JBC | JNB |
| JBS | JB |
| JNH | JLEU |
| JH | JGTU |

---

## 10. Data type sizes

| Name | Bits | Alignment |
|------|------|-----------|
| Bit | 1 | within byte |
| Byte (B) | 8 | any |
| Word (W) | 16 | even |
| Double / Long (D) | 32 | even (pair of words) |
