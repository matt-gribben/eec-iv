# 8061 / 8065 Instruction Set — Technical Notes

**Topic:** `isa-assembly`  
**Depth:** deep  
**Primary authority:** Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide*, January 1991, First Edition (Powertrain Electronics Controls Engineering / Custom LSI Development). Local scan: [`../10-sources/EEC-IV_hbook/`](../10-sources/EEC-IV_hbook/).  
**Secondary synthesis:** Tom Cloud *Technical Notes on the EEC-IV MCU* (eectch98, 1998); tvrfan SAD 4.13 disassembler source; Wikipedia/MCS-96 literature for context only.

**Legend:**  
- **FACT** — stated in a primary source cited below.  
- **INFERENCE** — reasoned from multiple sources or code patterns; labeled.  
- **UNKNOWN** — not verified; see [open-questions.md](open-questions.md).

---

## 1. Architectural overview

### 1.1 CPU model (FACT)

The 8061/8065 CPU is a **register-to-register** machine:

- No dedicated accumulator.
- RALU (Register/Arithmetic Logic Unit) operates on any location in the on-chip register file.
- Instruction stream is fetched via a **memory controller** with a **slave program counter** in companion memory devices (M-Bus burst mode). On commercial 8096 this is replaced by a conventional multiplexed bus; the **instruction encodings** remain closely related.

**Design goals** (from SAE / Ford literature as summarized in eectch98 and the pocket guide):

1. I/O-intensive high-speed digital I/O (HSI/HSO).  
2. On-chip multi-channel A/D.  
3. Hardware multiply and divide.  
4. Multi-level prioritized interrupts.  
5. Variable data types (bit, byte, word, double-word).  
6. Watchdog timer.  
7. Regular software architecture (symmetric byte/word ops).  
8. Large memory address space with minimized external address traffic (slave PC).

### 1.2 Relationship to MCS-96 / 8096 (FACT + caveat)

| Aspect | 8061 | 8065 | Commercial 8096 |
|--------|------|------|-----------------|
| Origin | Ford EEC-IV (first) | Ford CMOS enhanced | Derivative of 8061 family |
| Address space | 64K | Up to 1MB via banks (20-bit) | 64K |
| Memory bus | M-Bus + slave PC | M-Bus + bank select | Multiplexed AD bus |
| Reset PC | `0x2000` | `0x2000` bank 8 | `0x2080` (typical 8X9X) |
| Stack pointer location | `0x0010` | `0x0020` | `0x0018` (typical) |
| Opcode FF | **NOP** | **NOP** | **RST** (software reset) |
| Opcode F1 | **RETI** | **RETEI** | unused / different |
| Opcode E3 | **unused** | **unused** | **BR** (indirect branch) |
| Opcode 10 | unused | **ROMBANK** | unused |
| F4–F6, FD | unused / NOP | **BANK0–3** | F4–F6 unused; FD = NOP |

**Emulator rule:** Prefer Ford 1991 pocket guide for 8061/8065. Use MCS-96 manuals only for microarchitectural concepts (RALU, queue, state times) that Ford does not contradict.

### 1.3 Clock and state time (FACT)

From Ford pocket guide:

- **One machine state = 3 × XTAL period** on both 8061 and 8065.
- Instruction timings are given as **state times (ST)**; many opcodes list two ST values: on-chip register-file operand vs external memory operand (separated by `/` in the B/ST columns of the summary tables).

**8061 timing examples (FACT):**

| XTAL (MHz) | State (ns) | Master I/O timer tick (µs) |
|------------|------------|---------------------------|
| 18 | 167 | 2.0 |
| 15 | 200 | 2.4 |
| 12 | 250 | 3.0 |
| 10 | 300 | 3.6 |
| 7.5 | 400 | 4.8 |
| 5 | 600 | 7.2 |

**8065 timing examples (FACT):**

| XTAL (MHz) | State (ns) | Master I/O timer tick (µs) |
|------------|------------|---------------------------|
| 20 | 150 | 4.8 |
| 18 | 166 | 5.3 |
| 15 | 200 | 6.4 |

**INFERENCE for emulator:** Wall-clock cycle accuracy for HSI/HSO event scheduling requires knowing the module crystal and whether the core is 8061 or 8065 (timer divide ratios differ: 8061 Master I/O count = 36/XTAL_MHz µs per tick; 8065 = 96/XTAL_MHz).

**Performance claims (eectch98 / Ford literature, approximate):**

- 15 MHz 8061: 16-bit ADD ≈ 0.8 µs; 16×16 MUL or 32/16 DIV ≈ 5.2 µs.  
- Typical mixed instruction stream ≈ 1–2 µs average.

---

## 2. Register file and special function registers

### 2.1 8061 map (FACT — Ford A3)

| Address | Read | Write | Notes |
|---------|------|-------|-------|
| 0000–0001 | Zero | *ignored* | Always 0 |
| 0002 | LSO port | LSO port | Low-speed outputs |
| 0003 | Bidirectional I/O | Bidirectional I/O | |
| 0004 | A/D result lo | A/D command (channel) | |
| 0005 | A/D result hi | Watchdog | |
| 0006–0007 | Master I/O timer | *read-only notes* | Word |
| 0008 | Interrupt mask | Interrupt mask | |
| 0009 | Interrupt pending | Interrupt pending | |
| 000A | I/O status | I/O status | bits 4–5 service/priority |
| 000B | HSI sample | — | RO |
| 000C | HSI transition mask | HSI transition mask | |
| 000D | HSI data hold | HSO command hold | |
| 000E–000F | HSI time hold | HSO time hold | Word; write time **before** command |
| **0010–0011** | **Stack pointer** | **Stack pointer** | Word |
| 0012–00FF | General register file | General register file | |

**Reset (FACT):** PC=`2000`; PSW=`7F00` (I cleared in high byte sense of “interrupt service disabled”); SP indeterminate (must init in software); many SFRs documented on Ford A3.

### 2.2 8065 map (FACT — Ford B2–B3)

Expanded SFR space `0002–001F`, dual stack, four RAM banks:

| Address | Role (high level) |
|---------|-------------------|
| 0000–0001 | Zero (always) |
| 0002–001F | Expanded SFRs (HSO pending/mask words, memory bank select @0011, dual A/D modes, LSSI/LSSO, etc.) |
| **0020–0021** | **Primary stack pointer** |
| **0022–0023** | **Alternate stack pointer** |
| 0024–00FF | General registers (RAM bank 0 window) |
| 0100–01FF | RAM bank 1 window (with zero at 0100) |
| 0200–02FF | RAM bank 2 |
| 0300–03FF | RAM bank 3 |

**Register bank select:** PSW bits RB1:RB0 (bits 9:8) select which physical 256-byte bank is mapped into the low address window for direct/indirect register addressing. **FACT (Ford B9):** BANK0–BANK3 opcodes write PSW.b9,b8.

**INFERENCE (community/SAD):** Code that switches banks must preserve bank context across interrupts carefully; strategies often park bank 0 for ISRs.

### 2.3 Zero register idiom (FACT + strategy pattern)

Because `R0` (word at 0000) is hardwired zero:

- **Absolute RAM/SFR access** via short indexed: `LDW R16, offset[R0]` loads absolute address `offset`.
- **Compare with zero / clear via XOR** patterns appear frequently.
- Stores through R0-indexed write absolute destinations.

This is the MCS-96/806x classic pattern; Ford notes explicitly that address 0000 is reserved for constant zero.

### 2.4 Operand register naming (FACT — Ford C11)

| Assembly notation | Size | Addressing |
|-------------------|------|------------|
| Ra / RA | byte/word | Any of 6 modes (the “A” operand) |
| Rb / RB / RBB | byte/word/double | Direct only (internal) |
| Rd / RD / RDD | byte/word/double | Direct only (result / third operand) |

**Word alignment (FACT-ish / MCS-96 convention):** Word and double-word operands are at **even** addresses. Double-word occupies RA, RA+2 (or RB, RB+2).  
> **Update 2026-11-18:** see [`08-emulator-notes/implementation-findings.md`](../08-emulator-notes/implementation-findings.md) F6. External odd word access is inferred to be addr then addr^1 (HWREF App. A-2), and 24 public strategies make such accesses. The register-file case is still UNKNOWN.

**UNKNOWN:** exact 8061 silicon behavior on odd word address (8096 traps or wraps; Ford does not publish a definitive erratum in the pocket guide). Community reports suspicion about odd-address word ops on some 8065 steppings (eectuning thread references).

---

## 3. Program Status Word (PSW)

### 3.1 8061 PSW (FACT — Ford A6)

```
15 14 13 12 11 10  9  8  7  6  5  4  3  2  1  0
 I  1  1  1  1  1  1  1  Z  N  V VT  C N+Z C+Z ST
```

| Bit | Symbol | Meaning |
|-----|--------|---------|
| 15 | I | Interrupt enable (global) |
| 14–8 | 1 | Fixed logic one when read (8061) |
| 7 | Z | Zero |
| 6 | N | Negative (sign of result) |
| 5 | V | Overflow |
| 4 | VT | Overflow trap (sticky; set with V, cleared by CLRVT or carefully by software) |
| 3 | C | Carry / borrow |
| 2 | N+Z | Signed ≤ composite (see note) |
| 1 | C+Z | Unsigned > composite (see note) |
| 0 | ST | Sticky bit (set if C set after right shift) |

**Composite flags (FACT structure / INFERENCE on use):** Ford documents bits 2 and 1 as N+Z and C+Z. Conditional jumps JE/JNE/JGT/… test combinations of Z,N,C,V,VT,ST as listed in the instruction summary — the composite bits may be **hardware-maintained mirrors** to speed certain compares. Emulators should either:

1. Maintain Z,N,V,VT,C,ST as primary and recompute N+Z / C+Z on flag updates, **or**  
2. Implement exact silicon bit behavior if proven different.

**Reset PSW 8061:** `7F00` (I=0; flags cleared in low byte).

### 3.2 8065 PSW (FACT — Ford B9)

```
15 14 13 12 11 10  9  8  7  6  5  4  3  2  1  0
 I MB3 MB2 MB1 MB0 RB1 RB0  Z  N  V VT  C N+Z C+Z ST
```

| Bits | Symbol | Meaning |
|------|--------|---------|
| 15 | I | Interrupt enable |
| 14 | 1 | Fixed 1 |
| 13–10 | MB3–MB0 | **Program** (ROM) bank active |
| 9–8 | RB1–RB0 | **RAM** bank active |
| 7–0 | same as 8061 | Z N V VT C N+Z C+Z ST |

**Reset PSW 8065:** `6000` (I=0, ROM bank 8 encoded in MB field, RAM bank 0).

### 3.3 Flag-affecting instructions (summary)

Full matrix is in [tables.md](tables.md). Key rules from Ford summary columns:

- Arithmetic (ADD/SUB/CMP/NEG/INC/DEC): typically update **Z N V VT C** (ST not).
- Logical (AND/OR/XOR/CPL): **Z N**; clear V and C in many cases (Ford shows V=0, C=0 for CPL/OR/XOR family).
- Shifts: **Z N C ST** (ST set if C set after right shift — note 8).
- Loads (LDB/LDW/LDZBW/LDSBW): **do not** affect flags (Ford shows all dashes).
- Stores, PUSH/POP, jumps, bank selects: **no** flag effects (except POPP restores full PSW).
- **CLRVT**: clears VT only.
- **CLC/STC**: C only.
- **DI/EI**: I only (PSW bit 15).

---

## 4. Addressing modes

See also dedicated [addressing-modes.md](addressing-modes.md).

### 4.1 Six modes (FACT)

| Mode | Ford source (SWMAN) | `eec-dis` / `eec-asm` | Operand encoding gist | Notes |
|------|----------|----------|----------------------|-------|
| Direct | `^2A` or a label | `R2a` | 8-bit register address | Destination ops often direct-only |
| Immediate | `=data` | `#data` | 8 or 16-bit imm following | Not for ST/STB |
| Indirect | `@RA` | `[RA]` | Word register holds address; **even** mode byte | |
| Indirect auto-inc | `(RA)+` | `[RA++]` | After access, RA += 1 (byte op) or += 2 (word op) | Odd mode byte |
| Short indexed | `offset(RA)` | `[RA+d]` | 8-bit signed offset + RA | Even mode byte + index |
| Long indexed | `offset(RA)` | `[RA+d]` (`:l` forces) | 16-bit offset + RA | Odd mode byte + index lo/hi |

FACT: the Ford column is SWMAN pp. 3-8 and 3-16 (2026-11-28); Ford's assembler chooses short or long from the offset (a "phase error" if the choice changes between its two passes, p. 10-2). Ford writes the A operand first and the destination last (`AD3W A,B,D`); `eec-dis` and `eec-asm` use SAD's order, destination first.

**Mode selection (FACT — Ford C14 / notes 3–4):**

- For opcodes that share a 4-opcode group, the **low 2 bits of the opcode** select mode:  
  `00` = direct, `01` = immediate, `10` = indirect / short-indexed, `11` = long-indexed / auto-inc  
- Further disambiguation: if the second (mode) byte is **even** → Indirect or Short Indexed; if **odd** → Indirect Auto or Long Indexed.
- Long Indexed and Indirect Auto share opcode nibble patterns with Short Indexed and Indirect respectively; second-byte parity distinguishes them.

### 4.2 Operand order (FACT — critical for stores)

For most ops: **A-source first in machine code after opcode, then B, then D.**

**STB / STW exception (Ford note 16):**

- **Assembler source order:** `STW breg, areg` — the data register Rb first, then the A-mode address (FACT: SWMAN p. 3-164: "specified in reverse order (RB followed by RA)"). Corrected 2026-11-28; this note said `STW RA, Rb` before.  
- **Machine code order:** `[OP] [RA-mode encoding] [Rb]` — same memory order as other ops (`[OP][A][B]`).

### 4.3 Prefixes (FACT)

| Prefix | Opcode | Applies to | Effect |
|--------|--------|------------|--------|
| SIGND / S | `FE` | Next MUL/DIV only | Treat as signed; +1 byte, +4 states |
| ROMBANK | `10` | 8065; next instruction | Temporary ROM bank for that instruction’s program/data access path |
| ALT | `FE` (dual use) | 8065 CALL/RET/PUSH/POP family | Use alternate stack pointer |
| Dual | ROMBANK + FE | 8065 | Combined bank + signed or ALT |

**Note (SAD Core.cpp comment / Ford):** Opcodes can stack **ROMBANK and FE** as dual prefix (3 bytes before true opcode). Emulators must parse prefix chains left-to-right.

**SIGND restriction (Ford note 9):** Sign prefix legal only before multiply or divide.  
**ROMBANK before signed mul/div (Ford note 7):** explicitly legal.

---

## 5. Instruction groups (behavioral)

### 5.1 Data movement

| Mnemonic | Op | Operation |
|----------|-----|-----------|
| LDB | B0–B3 | Rb ← Ra (byte) |
| LDW | A0–A3 | RB ← RA (word) |
| LDZBW | AC–AF | RB ← zero_extend(Ra) |
| LDSBW | BC–BF | RB ← sign_extend(Ra) |
| STB | C4,C6,C7 | Ra ← Rb (store byte; no imm) |
| STW | C0,C2,C3 | RA ← RB (store word; no imm) |
| CLRB / CLRW | 11 / 01 | Rd ← 0 |
| SEXB / SEXW | 16 / 06 | Sign-extend byte→word or word→double |
| SKP | 00 | 1-byte opcode; execution resumes at addr+2, skipping the next byte, which is usually its own entry point (`stc; skip; clc`). See implementation-findings F2. |
| NOP | FF | No operation |

### 5.2 Arithmetic

| Group | Byte | Word | 2-op / 3-op |
|-------|------|------|-------------|
| Add | AD2B, AD3B, ADCB | AD2W, AD3W, ADCW | 2R and 3R forms |
| Sub | SB2B, SB3B, SBBB | SB2W, SB3W, SBBW | |
| Cmp | CMPB | CMPW | Flags only |
| Neg | NEGB | NEGW | |
| Inc/Dec | INCB/DECB | INCW/DECW | |

**3-operand form:** `Rd = Rb op Ra` leaves Rb unchanged.  
**2-operand form:** `Rb = Rb op Ra`.

### 5.3 Multiply / divide (emulator-critical)

| Mnemonic | Op base | Sizes | Result |
|----------|---------|-------|--------|
| ML2B | 7C–7F | byte×byte → word | Product in RB (word) |
| ML2W | 6C–6F | word×word → double | Product in RBB (double) |
| ML3B | 5C–5F | byte×byte → word | Product in RD |
| ML3W | 4C–4F | word×word → double | Product in RDD |
| DIVB | 9C–9F | word / byte | Quotient lo, remainder hi of dividend reg |
| DIVW | 8C–8F | double / word | Quotient lo, remainder hi |

**Unsigned by default.** Prefix `FE` (SIGND) selects signed variants (SML2B, SDIVW, etc.).

**Divide result placement (Ford note 14):** Quotient in low half of dividend register; remainder in high half.

**Timing (order of magnitude, Ford tables):**  
- ML2W direct: ~25 states base (unsigned) — among the longest non-shift ops.  
- DIVW: similar multi-state loops.  
- Add +1 state per shift count for shift ops; NORM iterates SHLDW until b31=1.

**ML3W long-indexed restriction (Ford note 15, 8061):** Do not use long indexed mode of ML3W if the high byte of the index would reference SFR space `02–0F` in a way that causes unknown SFR side effects — silicon hazard.

### 5.4 Logical and bit ops

| Op | Function |
|----|----------|
| AN2B/W, AN3B/W | AND |
| ORRB/ORRW | OR |
| XRB/XRW | XOR |
| CPLB/CPLW | Ones complement |
| JBn / JNBn | Jump if bit n of byte is set/clear (n encoded in opcode) |

**Bit test jumps (FACT):**

- `JB0–JB7`: opcodes `38–3F`, format: OP, Ra, disp8  
- `JNB0–JNB7`: opcodes `30–37`  
- Opcode bits select bit number; tested bit position in evaluated operand.

These are heavily used with HSI/HSO/I/O status bits and strategy flags packed into RAM bytes.

### 5.5 Shifts and normalize

| Op | Direction | Fills |
|----|-----------|-------|
| SHLB/SHLW/SHLDW | Left | 0 into LSBs; C ← last out |
| SHRB/SHRW/SHRDW | Right logical | 0 into MSBs; C ← last out; **ST ← C after** |
| ASRB/ASRW/ASRDW | Right arithmetic | Sign into MSBs |
| NORM | Normalize double | Repeated SHLDW until b31=1; count out |

**Shift count (Ford note 2):**

- Second byte 0–15: use directly as count.  
- Second byte 16–255: use as **register address** whose low 5 bits are the count (0–31).

**Extra states (Ford note 10):** Approximately +1 state per shift position (tables give exact adders).

### 5.6 Stack

**Primary stack (both chips):**

- `PUSHW` / `POPW`: push/pop word via SP.  
- `PUSHP` / `POPP`: push/pop entire PSW (word).  
- `SCALL` / `CALL`: push PC, branch.  
- `RET`: pop PC.  
- `RETI` (8061) / `RETEI` (8065): return from interrupt (see §6).

**Internal vs external stack timing:** Ford tables list separate state counts when SP points on-chip vs external RAM (notes 11–12).

**8065 ALT stack (FACT — Ford C11):**

| Mnemonic | Object | Operation |
|----------|--------|-----------|
| CALLALT | FE EF | ALT_SP-=2; ALT_Stack←PC; PC+=disp |
| RETALT | FE F0 | PC←ALT_Stack; ALT_SP+=2 |
| RETEIALT | FE F1 | same + PSW.I←1 |
| PUSHALT | FE C8… | via ALT_SP |
| POPALT | FE CC… | via ALT_SP |
| PUSHALT/POPPALT | FE F2/F3 | PSW via ALT_SP |
| SCALLALT | FE 2x | short call via ALT |

**+4 machine states** when ALT postfix used.

**INFERENCE:** Strategies use ALT stack to keep interrupt frame separate from background computation, or for nested reentrancy with HSO event handlers.

### 5.7 Control transfer

| Class | Instructions |
|-------|----------------|
| Short jump | SJMP (20–27): 11-bit relative (sign + 10 bits in op+disp) |
| Long jump | JUMP (E7): 16-bit relative |
| Short call | SCALL (28–2F) |
| Long call | CALL (EF) |
| Conditional | D0–DF family: 8-bit relative |
| Bit conditional | JBn/JNBn: 8-bit relative |
| Loop | DJNZ: dec byte reg, jump if not zero |
| Indirect branch | **Not present** on 8061/8065 (8096 BR/E3 removed) |

**All PC-relative (Ford note 5–6).** Taken branch: +4 states.

**No BR @reg:** Use `LDW` into a register and a computed jump pattern, or jump tables via indexed jumps through carefully constructed code.  
**INFERENCE:** EEC strategies often implement jump tables as lists of SJMP/JUMP or as CALL tables.

### 5.8 Interrupt / processor control

| Op | Function |
|----|----------|
| DI (FA) | I ← 0 |
| EI (FB) | I ← 1 |
| CLC/STC | Clear/set C |
| CLRVT (FC) | VT ← 0 |
| BANK0–3 | 8065 RAM bank select |
| ROMBANK | 8065 temporary program bank prefix |
| INT (F7) | Software trap vector path (internal; not in assembler per eectch98) — if executed from program, acts as **NOP** per Ford C13 note 4 |

---

## 6. Interrupts (entry / exit)

Detailed write-up: [interrupt-vector.md](interrupt-vector.md).  
Primary sources mined 2026-08-03: Ford pocket C9–C11/C13; *EEC-IV Software Manual*; *Custom IC Architecture Hardware Reference* §§5-3.11, 6-5.13, 6-5.15.

### 6.1 Hardware auto stack frame (FACT — pocket C10)

**Interrupt Service** operation column (pocket C10):

```
Vector Read; SP ← SP-2; Stack ← PC; PC ← Interrupt Routine Addr.
B/ST: 21/23
```

| What is auto-pushed | What is **not** auto-pushed |
|---------------------|-----------------------------|
| 16-bit **PC** only | **PSW** (use PUSHP) |
| | Bank tags / 20-bit addr |
| | I/O Status (saved **internally** on 8061) |

Same PC-only rule for **CALL/SCALL** (`SP-=2; Stack←PC`).  
Software Manual: *“does not automatically save or restore the PSW during call, interrupt, or return operations.”*

### 6.2 Entry micro-sequence (FACT)

1. Finish current instruction (sample after complete op).  
2. Substitute next fetch with internal microcode **F7** (PC not incremented). Program `F7` = NOP.  
3. `SP-=2; mem[SP]←PC`. **Primary SP only** on 8065 (never ASP).  
4. 8061: internally save/set I/O Status **b4** (in-ISR) and **b5** (priority High/Low).  
5. Clear **PSW.I** on vectoring: **8065 only.** For the 8061 this is contradicted by real code. See `../08-emulator-notes/implementation-findings.md` F1: A9L ISRs end `di; popp; reti` without `ei`, so I must stay set on vectoring.  
6. Fetch 16-bit vector → PC; clear pending bit for that source.  
7. Cost **21/23** states (int/ext stack).

### 6.3 RETI vs RETEI (FACT — pocket C9)

| Chip | Opcode F1 | Pocket operation | Sets I? |
|------|-----------|------------------|---------|
| 8061 | **RETI** † | `PC←Stack; SP+=2; I/O Status b4←0; b5←previous` | **No** |
| 8065 | **RETEI** > | `PC←Stack; SP+=2; PSW b15←1` | **Yes** |

States both: **12/16** (int/ext). Neither tests pending IRQs (one instruction after return always runs).  
RETEI ≡ RET + EI (Architecture §6-5.15.2). RETEIALT = `FE F1`.

**Recommended epilogues (Software Manual POPP page):**

- 8061: `DI` / `POPP` / `RETI`  
- 8065: `POPP` / `RETEI`

### 6.4 I bit behavior (FACT + residual VERIFY)

| Event | 8061 | 8065 |
|-------|------|------|
| Reset | I=0 (PSW `7F00`) | I=0 (PSW `6000`) |
| Vectoring | I cleared (PSW table) | I cleared (F7 text) |
| DI / EI | clear / set I | clear / set I |
| RETI / RETEI | RETI does **not** set I | RETEI **sets** I |
| EI latency | IRQ not until **2nd** insn after EI | IRQ during **1st** insn after EI |
| DI latency | not disabled for following insn (except DI-POPP) | suppressed during DI |

**CONFLICT resolved:** Architecture Table 5-3 wrongly attributes “Return and Enable” / set-I to 8061 RETI. Prefer pocket C9 + Software Manual + 8065 contrast sentence.

### 6.5 8065 banked CALL/RET/ISR (FACT)

- Stack holds **PC only**; bank is PSW.MB (bits 13–10).  
- Vector table must exist in **every** program bank; vector is 16-bit start in **current** bank.  
- ROMBANK+unconditional branch delays MB commit so follower can `PUSHP` old bank.  
- POPP restores MB into PSW immediately; **pins** update after first **branch** (usually RETEI).  
- Per-bank stub pattern: `PUSHP` → ROMBANK+JUMP/CALL → body → `POPP` → `RETEI`.

### 6.6 Software interrupt (F7)

Opcode F7 is generated by µP when interrupt controller services an interrupt (internal path). **If read from a program as an opcode, execute as NOP** (pocket C13 note 4).  
eectch98 lists F7 as TRAP/INT “internal use only, not in assembler.”

---

## 7. 8065 banking model (emulator-critical)

### 7.1 ROM / program banks (FACT — Ford B9)

20-bit address = `{A19–A16 bank nibble, A15–A0}`:

| Access type | Bank source |
|-------------|-------------|
| Program fetch | PSW MB3–MB0 (bits 13–10) |
| Data | Memory Bank Select register `0011` lo nibble |
| Stack | Memory Bank Select register `0011` hi nibble |
| Temporary (one insn) | ROMBANK prefix latch (non-architecturally readable) |

**Hardware bank select pins BS0–BS3** (LSO4–LSO7 in expander mode) reflect bank.

**Reset:** ROM bank **#8**, RAM bank **0**.

**INFERENCE (SAD):** Production bins commonly use banks 0,1,8,9; SAD maps these internally. Full 16-bank decode exists in silicon capability.

**Each bank must contain a full interrupt vector table** if memory expansion is enabled (Ford B9 note 2).

### 7.2 RAM banks (FACT)

BANK0–BANK3 opcodes:

| Op | Code | PSW.b9,b8 |
|----|------|-----------|
| BANK0 | F4 | 00 |
| BANK1 | F5 | 01 |
| BANK2 | F6 | 10 |
| BANK3 | FD | 11 |

Physical RAM windows at 0000–03FF with zero registers at bank bases (0100, 0200, 0300 also read as zero per Ford B2).

---

## 8. Assembly language conventions

### 8.1 Ford / pocket guide mnemonics (FACT)

Ford uses **8061-oriented names** that often differ from Intel MCS-96 ASM96:

| Ford (806x) | Intel 8096 ASM96 (typical) |
|-------------|----------------------------|
| CLRW / CLRB | CLR / CLRB |
| CPLW / CPLB | NOT / NOTB |
| SEXW / SEXB | EXT / EXTB |
| AD2W / AD3W | ADD (2 or 3 op form) |
| ML2W / ML3W | MULU |
| DIVW | DIVU |
| LDW / LDB | LD / LDB |
| LDZBW / LDSBW | LDBZE / LDBSE |
| JUMP / CALL | LJMP / LCALL |
| PUSHP / POPP | PUSHF / POPF |
| SIGND | (prefix) |
| RETEI | (n/a) |

eectch98 Table 10 documents the rename map extensively.

### 8.2 SAD (tvrfan) disassembler conventions (FACT from source)

SAD 4.13 (`Core.cpp` `opctbl` / `opcind`):

- Uses Ford-like short names: `ldw`, `ad2w`, `ml3w`, `jnb`, `reti`, `retei`, `rombk`, `regbk`.
- Emits pseudo-C high-level lines for readability (`R4 = R2 + R1;`).
- Treats `FE` as signed prefix (`sml2w`, `sdivw`) or ALT stack (`calla`, `reta`, `pusha`).
- PC origin constant: `PCORG = 0x2000`.
- 20-bit addresses: `bank in high nibble of 20-bit int`.
- Option `P8065` enables 8065 opcodes.

### 8.3 Community tools

| Tool | Role | Notes |
|------|------|-------|
| **SAD** | Semi-automatic disassembler | Gold standard for strategy RE; free |
| **Binary Editor** | Hex/patch | Older community tool |
| **TunerPro XDF** | Calibration definition | Maps scalars/tables; not a full ISA tool |
| **EEC Analyzer** | Historical analysis | Less current than SAD |
| **Ford CAL / engineering console** | OEM | Pseudo-ops and symbols proprietary |

**Pseudo-ops (OEM):** FACT, *EEC-IV Software Manual* (SWMAN) chapter 10, "8061/8065 Microprocessor VAX Cross-Assembler Overview" (pp. 10-1 to 10-9, summarised from the *8061/8065 Cross-Assembler User’s Guide* V1.5): the assembler is EC4RMA, two-pass (phase errors when a short/long offset changes between passes), with a macro facility and switches `/8061` (default) and `/8065`. Table 10-2 (p. 10-7) lists the pseudo-ops: `ORG`, `DB`, `DW`, `DS`, `EQU`, `SET`, `ALIGN`, `RADIX`, `COPY` (include), `.IF`/`.ELSE`/`.ENDIF`, `MACRO`/`.MEND`, `.END`, `DSECT`/`USING`/`DROP`, `SET_RAM_SIZE` and `USING_RAM` (8065), `FLAG`, bit macros (`JFSET`, `JFCLR`, `SETF`, `CLRF`, ...) and listing controls. Table 10-4 (p. 10-9): `=` immediate, `@` indirect, `( )` offset, `^` radix (hex `^EF16`, p. 1-2), `*` location counter, `;` comment. Source format (§10-4): `label  operation  operands  comment`, operands separated by commas with no spaces. The User’s Guide itself is not public (searched 2026-11-28).

### 8.4 Strategy assembly idioms (INFERENCE from RE practice)

1. **R0 absolute addressing** for KAM and SFR.  
2. **Packed flag bytes** tested with JBn/JNBn rather than AND+JNE.  
3. **Function/table lookup** subroutines: bilinear interpolation patterns (AP-248 demonstrates MCS-96 table lookup; EEC strategies are richer).  
4. **HSO command programming:** write time word to 000E, then command byte to 000D (order critical).  
5. **Watchdog kick:** periodic write to 0005.  
6. **Banked 8065 strategies:** `ROMBANK` around far CALLs into other banks; ISRs often force known bank.  
7. **DI/EI brackets** around multi-instruction SFR updates.  
8. **PUSHP/POPP** to preserve flags across nested calculations when not using full ISR frame.

---

## 9. Opcode map (summary)

Full grid in [tables.md](tables.md). High-level layout (Ford C13):

```
     x0    x1    x2    x3    x4    x5    x6    x7    x8    x9    xA    xB    xC    xD    xE    xF
0x  SKP  CLRW  CPLW  NEGW  ---  DECW  SEXW  INCW  SHRW  SHLW  ASRW  ---  SHRD SHLD ASRD NORM
1x  RBNK CLRB  CPLB  NEGB  ---  DECB  SEXB  INCB  SHRB  SHLB  ASRB  ---  ---  ---  ---  ---
2x  SJMP................................  SCALL...............................
3x  JNB0...............................  JB0................................
4x  AN3W d/=/@/()  AD3W...  SB3W...  ML3W...
5x  AN3B...        AD3B...  SB3B...  ML3B...
6x  AN2W...        AD2W...  SB2W...  ML2W...
7x  AN2B...        AD2B...  SB2B...  ML2B...
8x  ORW...         XRW...   CMPW...  DIVW...
9x  ORB...         XORB...  CMPB...  DIVB...
Ax  LDW...         ADCW...  SBBW...  LDZBW...
Bx  LDB...         ADCB...  SBBB...  LDSBW...
Cx  STW d/@/()     STB d/@/() PUSHW... POPW d/@/()
Dx  JNST JLEU JGT JNC JNVT JNV JGE JNE JST JGTU JLE JC JVT JV JLT JE
Ex  DJNZ --- --- --- --- --- --- JUMP --- --- --- --- --- --- --- CALL
Fx  RET  RETI* PUSHP POPP BANK0 BANK1 BANK2 INT  CLC STC DI EI CLRVT BANK3 SIGND NOP
```

\* RETI on 8061; RETEI on 8065.  
Shaded 8065-only: ROMBANK, BANKx, RETEI (semantic), ALT forms.  
`(3)` cells = unassigned — do not use (Ford).

**Mode suffix legend:** `d` direct, `=` immediate, `@` indirect/auto, `()` indexed.

---

## 10. Differences 8061 vs 8065 (ISA checklist)

| Feature | 8061 | 8065 |
|---------|------|------|
| ROMBANK (10) | no | yes |
| BANK0–3 | no | yes |
| F1 | RETI | RETEI |
| NORM (0F) | yes | no († in Ford) |
| ALT stack ops | no | yes (FE-prefixed) |
| Dual stack pointers | no | SP @20, ALT @22 |
| PSW bank fields | fixed 1s | MB + RB fields |
| Interrupt channels | 8 | up to 40 (HSO-expanded) |
| Vector base layout | 2010–201E | extended through 205E |
| Register file | ~0x12–0xFF | banked to 0x3FF |
| Opcode FF | NOP | NOP |
| Signed DIV N flag | — | special note in Ford DIV row |

---

## 11. Emulator implementation notes

### 11.1 Decode pipeline (recommended)

1. Fetch byte; if `10` and 8065 → set rombank_prefix, fetch next.  
2. If `FE` → set signd_or_alt (context decides), fetch next.  
3. Index `opcind[op]`; if invalid → fault/NOP policy (**UNKNOWN** exact silicon).  
4. Parse operands per mode bits + second-byte parity.  
5. Execute; update PSW per flag matrix.  
6. Apply state-time counter (base + shift extra + branch taken + external mem penalty).  
7. Sample interrupts if I=1 and pending&mask.

### 11.2 Side effects that are not “pure ALU”

- Writes to `0004` start A/D.  
- Writes to `0005` service watchdog.  
- Writes to `000E`/`000D` program HSO CAM.  
- Reads of HSI holding registers advance FIFO.  
- BANK/ROMBANK change memory maps mid-stream.  
- POPP can change I and bank fields simultaneously (8065).

### 11.3 Self-modifying code / execute from RAM

**FACT:** Unified address space; CPU can execute from any memory.  
Strategies normally execute from ROM/OTP; test/console modes may run from external RAM via J3. Emulators should allow fetch from any readable region.

### 11.4 Undefined / reserved

- Opcode holes marked `(3)` / unassigned: **do not appear in production code**; behavior if executed is **UNKNOWN** (treat as illegal op trap in debug builds).  
- F7 as program byte = NOP (Ford).  
- Odd-address word ops: **UNKNOWN** — soft-fail in emulator with log.

---

## 12. Worked encoding examples

### 12.1 `AD2W R20, R10` (direct)

- Opcode group AD2W direct = `64`.  
- Encoding: `64 10 20` (RA = 0x10, RB = 0x20): RB ← RB + RA, machine format OP, Ra, Rb. FACT: Ford source `AD2W ^10,^20` (A first, SWMAN p. 3-16); `eec-dis` prints `ad2w R20,R10`; `eec-asm` encodes it to these bytes (checked 2026-11-28; this note said `64 0A 14` before, with the register numbers read as decimal).

### 12.2 `ldw R30,[R0+0x1234]` (long indexed absolute; Ford `LDW ^1234(0),^30`)

- LDW long indexed opcode `A3`.  
- Mode byte for R0 long: odd encoding of R0 + 16-bit `34 12` little-endian.  
- Loads absolute `1234` into R30. Bytes `A3 01 34 12 30` (checked with `eec-asm`). The Ford spelling follows SWMAN's `offset(basereg), breg` format with the zero register written as its address (INFERENCE: the format, not an example in the manual).

### 12.3 Signed multiply

`SIGND ML2W R40, R42` → `FE 6C …`

### 12.4 8065 far call pattern (INFERENCE)

```
ROMBANK  9          ; prefix
CALL     target     ; fetches/pushes in bank context per rules
```

Exact interaction of ROMBANK with CALL’s pushed PC bank tags is **emulator-sensitive** — see open questions.

### 12.5 Bit test on I/O status

`JNB3 R0A, skip` — jump if bit 3 of I/O status (A/D complete on 8061 map) clear.

---

## 13. Cross-links

- Processor package / M-Bus: [`../02-processors/`](../02-processors/)  
- Memory maps & KAM: [`../04-memory-map/`](../04-memory-map/)  
- HSI/HSO programming detail: [`../05-hardware-io/`](../05-hardware-io/)  
- Emulator core design: [`../08-emulator-notes/`](../08-emulator-notes/)  
- Local sources: [`../10-sources/`](../10-sources/)

---

## 14. Change log

| Date | Note |
|------|------|
| 2026-08-03 | Initial deep draft from Ford 1991 pocket guide scans, eectch98, SAD 4.13, Wikipedia 8061 |
