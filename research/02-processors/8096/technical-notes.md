# MCS-96 / Intel 8096 — deep technical notes (EEC-IV context)

**Access date for web sources:** 2026-08-03  
**Topic ID:** `intel-8096`  
**Role:** Primary-source context for building a **8061/8065** emulator that runs genuine Ford EEC-IV ROM dumps.  

Every major claim is tagged **FACT** / **INFERENCE** / **UNKNOWN** and **[MCS-96]** vs **[8061/8065]** vs **[TRANSFER]** / **[DO NOT ASSUME]**.  
Do not invent datasheet numbers; missing values are marked UNKNOWN.

---

## 1. Family identity and history

### 1.1 What “MCS-96” means

**FACT [MCS-96]:** MCS-96 is Intel’s 16-bit microcontroller family commonly marketed as the 8x196 / 80196 line. Early members include **8095 / 8096 / 8097** (and ROM/EPROM variants 839x / 879x). Later CHMOS members (80C196KB, etc.) share the core instruction set and architecture with enhancements. Intel discontinued the entire MCS-96 line around 2007 with no drop-in replacement.

**FACT [MCS-96]:** Core advertised features: large on-chip RAM used as a **register file**, **register-to-register** architecture (no dedicated accumulator), multi-operand instructions, bus controller for 8- or 16-bit external widths, hardware multiply/divide, and integrated timers + HSI/HSO-style event I/O on classic parts.

### 1.2 Relationship to Ford 8061 / EEC-IV

**FACT (secondary synthesis) [8061/8065]:** The MCS-96 commercial family **originated as a commercial derivative of the Intel 8061**, the first CPU in Ford’s **EEC-IV** engine controller family. Differences forced by commercial packaging and a conventional memory interface (shared pins instead of maximizing I/O) produced the 8096 product line.

**FACT [8061/8065]:** 8061 second sources include Toshiba (6126/6127) and Motorola/Freescale. Ford Microelectronics (Colorado Springs, 1982) continued the EEC-IV IC family (8063 never production; **8065** high volume with expanded memory control).

**INFERENCE:** For emulator work, treat **8061 as the architectural parent** of the public MCS-96 docs—not the reverse. Use 8096 manuals to fill RALU/ISA gaps, then overlay Ford-specific bus, I/O, vectors, and opcode deltas from EEC RE notes and dumps.

### 1.3 Sub-families (commercial) relevant to documentation quality

| Sub-family | Process | Notes for this corpus |
|------------|---------|------------------------|
| 809x / 839x / 879x | HMOS ~3 µm | Closest public cousin to 8061-era docs; AP-248 targets “8096” generically |
| 8096BH / 8098 | Enhanced HMOS | Often compared in 80C196 guides |
| 80C196KB family | CHMOS | Excellent instruction-set manuals; **timing divide-by-2**, extra opcodes (PUSHA, BMOV, …), WSR windows — **not all apply to 8096 or 8061** |

---

## 2. CPU architecture (RALU + register file)

### 2.1 Register-to-register RALU

**FACT [MCS-96] [TRANSFER]:** The CPU’s **RALU** (Register/Arithmetic Logic Unit) does **not** use an accumulator. It operates directly on a **256-byte** on-chip space (register file + SFRs). Any eligible register can be source or destination for most ops. Benefits Intel emphasizes: no accumulator bottleneck, fast context switching, short code for multi-operand math.

**FACT [MCS-96]:** RALU contains approximately: 17-bit ALU (sign extension path), **PSW**, **PC**, loop counter for multi-bit shifts, and temporary registers used for 32-bit product/dividend paths and shifts (Normalize, Multiply, Divide).

**FACT [MCS-96]:** A separate **memory controller** owns prefetch: typically a 4-byte queue and a **slave PC**. Instruction stream continues from slave PC; jumps/calls/returns/interrupts reload slave PC and flush the queue. **Emulator relevance:** jump timing must include queue invalidate + first-byte refetch cost (Intel: ~4 state times reflected in “taken branch” tables for 80C196).

**INFERENCE [TRANSFER]:** 8061 documentation (Cloud / Wikipedia) describes the same RALU + register file + control unit structure with double-bus internal organization (A-bus 8 / D-bus 16 style). High confidence the CPU core microarchitecture concept transfers.

### 2.2 Register file layout (8096 classic)

**FACT [MCS-96]:** Addresses `00H–0FFH` are the on-chip register space. Approximate classic 8096 map:

| Range | Role |
|-------|------|
| `00H–01H` | **Zero register R0** — always reads 0; used as index base for absolute addresses |
| `02H–17H` | **SFRs** (special function / I/O control); some read≠write |
| `18H–19H` | **Stack pointer** (word); may be used as RAM if stack not needed |
| `1AH–EFH` | General register-file RAM |
| `F0H–FFH` | Power-down retained RAM (upper 16 bytes) when VPD held |

**FACT [MCS-96]:** Code **cannot** execute from `0000–00FF`; fetches from that range go external (and Intel reserves low external space for development tools on some parts).

**FACT [8061/8065] [DO NOT ASSUME 8096 map]:** Cloud Table 14 places **stack pointer at `0010–0011`**, general registers `0012–00FF`, and a denser SFR block `0000–000F` with different dual-purpose HSI/HSO registers. Wikipedia 8061: register file `0010–00FF`, I/O `0002–000F`, zero at `0000`. **Emulator must use the 806x map for EEC ROMs.**

### 2.3 Data types and alignment

**FACT [MCS-96] [TRANSFER]:**

| Type | Size | Notes |
|------|------|-------|
| BYTE / SHORT-INTEGER | 8-bit | unsigned / signed |
| WORD / INTEGER | 16-bit | **must be even-aligned**; LSB at even address |
| DOUBLE-WORD / LONG-INTEGER | 32-bit | LSW at lower address; **address divisible by 4** for hardware-supported long ops |
| BIT | 1-bit | tested as components of bytes/words (JBC/JBS); **not** MCS-51 bit-addressable absolute bit space |

**FACT [MCS-96]:** Word ops to odd addresses are **not guaranteed** consistent. Long operands for mul/div/shift/compare must sit in the **register file** with 4-byte alignment.

**Emulator relevance:** Implement alignment traps as UNKNOWN unless 806x silicon behavior is measured; Intel says undefined/inconsistent for odd words.

### 2.4 Zero register and absolute addressing

**FACT [MCS-96] [TRANSFER]:** R0 is hardwired zero. Long-indexed mode with base R0 + 16-bit offset implements **absolute addressing** anywhere in 64K. Example pattern: `LD AX, 1234H[0]`.

This is foundational to MCS-96 and 806x strategy code style (tables addressed absolutely while temps live in the register file).

### 2.5 Stack

**FACT [MCS-96]:** Stack grows **down**. SP must be initialized by software; should start **2 above** top of stack region and **word-aligned**. PUSH/POP/CALL/RET/PUSHF/POPF use SP.

**FACT [MCS-96]:** `PUSHF` saves PSW and **clears** PSW (including global interrupt enable). Next instruction after `POPF` always completes before another interrupt is taken (prevents stack blow-up).

**[DO NOT ASSUME]:** SP address (`18H` vs `10H`) and whether PSW low byte is INT_MASK (8096 packs mask into PSW; 8061 has separate SFR).

---

## 3. Addressing modes **[MCS-96] [TRANSFER]**

**FACT:** Six basic modes (classic and 80C196 literature agree):

1. **Register-direct** — 8-bit field selects register-file/SFR location; up to three registers in 3-op forms.
2. **Immediate** — 8-bit for byte ops, 16-bit for word ops; only one immediate per instruction.
3. **Indirect** — WORD register holds address of operand (any 64K location, subject to alignment).
4. **Indirect + auto-increment** — after access, pointer +=1 (byte) or +=2 (word).
5. **Short-indexed** — WORD base + sign-extended 8-bit offset (±128 range).
6. **Long-indexed** — WORD base + 16-bit offset (full 64K).

**FACT:** The “flexible” operand (the one that can leave the register file) uses these modes; remaining operands are register-direct. Encoding: for indirect/index families, **even second byte** selects indirect/short-index; **odd** selects auto-inc/long-index (80C196 opcode tables note).

**Emulator relevance:** Mode decode is central; mis-decoding even/odd mode bit is a common disassembler bug. Auto-inc side effect must occur even if the memory access faults or is to an SFR with side effects—**UNKNOWN** on exact exception cases for 806x.

---

## 4. Instruction set ancestry

### 4.1 Scope of the classic set

**FACT [MCS-96]:** ~100 instructions covering:

- Arithmetic: ADD/SUB/ADDC/SUBC, CMP, MUL/DIV (signed via prefix or dedicated forms), INC/DEC/NEG/CLR, NORM
- Logical: AND/OR/XOR/NOT
- Shifts: SHL/SHR/SHRA and long forms SHLL/SHRL/SHRAL; sticky bit ST for rounding
- Data move: LD/ST, LDBSE/LDBZE, PUSH/POP, PUSHF/POPF
- Control: SJMP/LJMP, SCALL/LCALL, RET, conditional jumps (flag and bit tests), DJNZ, BR (indirect, **8096**)
- System: EI/DI, SETC/CLRC, CLRVT, NOP/SKIP, TRAP, RST (**8096**)

**FACT [MCS-96]:** Byte ops use `B` suffix in ASM-96 (`ADDB` vs `ADD`). Many ops exist in **2-operand** and **3-operand** forms (dest = src1 op src2 without destroying src1).

**FACT [MCS-96]:** Signed multiply/divide use a **prefix** byte (`FE` on classic maps) or separate encoding paths; unsigned forms have distinct opcodes in the 4x–9x range on 8096.

### 4.2 What transfers to 8061/8065

**FACT [8061/8065] (Cloud Tables 9–12):** Encoding is largely shared. Differences are:

- **Assembler mnemonics** often renamed (`AD2W`/`AD3W` instead of `ADD` 2-op/3-op).
- **Ford-only:** `RETI`/`RETEI`, bank selects (`BANK0–3`, `ROMBANK` on 8065).
- **8096-only:** `BR` (`E3`), `RST` (`FF` is `NOP` on 8061/5).
- Cloud 1997 notes also claim some mul/div unsigned opcodes “not in 61” in one summary table while later maps show `ML*` — **CONFLICT** → see [open-questions.md](open-questions.md). Prefer **opcode maps from dumps** over Cloud prose summaries.

**[TRANSFER] high confidence:** ADD/SUB/CMP/AND/OR/XOR, shifts, LD/ST, conditional jumps, CALL/RET, JBC/JBS-style bit jumps, DJNZ, flag ops EI/DI/CLC/STC/CLRVT.

### 4.3 80C196 additions (not classic 8096 / likely not 8061)

**FACT [MCS-96 late]:** 80C196KB adds `PUSHA`/`POPA`, `IDLPD`, `CMPL`, `BMOV`, `DJNZW` (noted non-functional on some steppings). Instruction times often 1–2 states faster than 8096. **Do not implement these for 8061 ROM compatibility** unless a dump uses them (unexpected).

### 4.4 PSW flags **[MCS-96]**

Classic flag bits (status half of PSW; 80C196KB Figure 3-1):

| Flag | Role |
|------|------|
| **Z** | Zero |
| **N** | Negative (algebraic sign, even if overflow) |
| **V** | Overflow |
| **VT** | Overflow trap (sticky until CLRVT/JVT/JNVT) |
| **C** | Carry / borrow / shift out |
| **ST** | Sticky bit (1 shifted into then out of C on right shifts) — aids multi-precision / FP rounding |
| **I** | Global interrupt enable (cleared disables all except NMI/TRAP/unimplemented-op paths) |

**FACT:** VT exists so a multi-instruction sequence can check overflow once at the end. ST + C enable finer rounding after right shift (Intel documents four C/ST combinations).

**[DO NOT ASSUME]:** Exact PSW bit layout vs 8061; whether INT_MASK is dual-mapped into PSW low byte (true on 8096, separate SFR on Cloud’s 8061 map).

### 4.5 Cycle timing model (emulator-critical)

**FACT [MCS-96]:** Instruction times are quoted in **state times**, not raw oscillator cycles.

| Family | State time definition | Example |
|--------|----------------------|---------|
| Classic **8096** | **3** oscillator periods; CLKOUT = fOSC/3, ~33% duty | 12 MHz → **250 ns**/state; Timer1 ticks every **8** states |
| **80C196KB** | **2** oscillator periods | 12 MHz → **167 ns**/state; 8 MHz → 250 ns (same as 12 MHz 8096BH) |
| **8061** (Cloud) | Crystal divided by **3** internally | Aligns with classic 8096 state definition |

**FACT [MCS-96]:** At 12 MHz, Intel marketing: 16-bit add ~**1.0 µs**; 16×16 mul or 32/16 div ~**6.5 µs** (classic). Cloud for 15 MHz 8061: add **0.8 µs**, mul/div **5.2 µs**.

**FACT [MCS-96]:** Execution tables give separate costs for operands in **register file/SFR** vs **external memory** (through memory controller). External operand access costs extra states; 8-bit external bus costs more (order of 10–30% code-mix penalty on 80C196 literature).

**FACT [MCS-96]:** Prefetch queue means logic-analyzer “fetch time ≠ execute time.” Taken branches pay queue flush.

**Emulator relevance for EEC:**

1. Prefer **state = 3×OSC** for 8061 unless measured otherwise on a specific module (15/18/20+ MHz crystals appear in community notes).
2. HSI/HSO and master I/O timer are specified in **state times** (8061 Cloud: HSO resolution 12 state times / CAM rotation; master timer 2.4 µs @ 15 MHz).
3. Exact per-opcode state counts for **8061** are **UNKNOWN** in public Ford docs; 8096/80C196 tables are **proxies only**.
4. M-Bus burst instruction stream means **external fetch cost model differs radically** from 8096 AD-bus—do not use 8096 bus wait-state tables for EEC timing fidelity without an M-Bus model.

---

## 5. Memory map (8096 commercial)

### 5.1 64K space overview **[MCS-96]**

**FACT:** Flat 64K program/data space (von Neumann from programmer view; Harvard-ish internals with separate fetch path).

Classic 8096 / 80C196-style reserved regions (80C196KB map is richer; classic is similar at bottom and around 2000H):

| Region | Typical use |
|--------|-------------|
| `0000–00FF` | Register file + SFRs (not executable as code) |
| `0100–1FFD` | External memory / I/O |
| `1FFE–1FFF` | Port 3 / Port 4 reconstruction windows (external) |
| `2000–2013` (order) | Interrupt vectors (lower set) |
| `2018` | Chip Configuration Byte (CCB) on many parts — latched at reset |
| `2020–207F` | Security key / reserved / test |
| `2080` | **Reset entry** (commercial) |
| `2080–3FFF` | Internal ROM/EPROM if present and EA selects on-chip |
| `4000–FFFF` | External memory |

**FACT [MCS-96]:** Reset sequence (80C196 literature): pull RESET low ≥2 states; on rising edge, clear PSW, read config from CCB address, jump to **2080H**.

**[DO NOT ASSUME for 8061]:** Cloud/Wikipedia: **reset PC = 2000H**, vectors **2010–201F**, no commercial CCB story.

### 5.2 Interrupt vectors (8096 classic) **[MCS-96]**

**FACT** (AP-248 / njohnson summary of AP-248):

| Source | Vector (hi/lo) | Priority |
|--------|----------------|----------|
| Software (TRAP) | 2011 / 2010 | N/A (immediate) |
| Extint | 200F / 200E | 7 highest maskable |
| Serial Port | 200D / 200C | 6 |
| Software Timers | 200B / 200A | 5 |
| HSI.0 | 2009 / 2008 | 4 |
| High Speed Outputs | 2007 / 2006 | 3 |
| HSI Data Available | 2005 / 2004 | 2 |
| A/D complete | 2003 / 2002 | 1 |
| Timer Overflow | 2001 / 2000 | 0 lowest |

**FACT:** Up to ~20 sources collapse into 8 vectors via pending/mask registers. Priority is fixed hardware among pending+masked bits; software can re-prioritize by reloading INT_MASK inside ISRs.

**8061 contrast [8061/8065]:** Cloud Table 13 maps HSI0 highest at `0x201E`, HSO int2 lowest at `0x2010`, different source list (no UART-centric vectors). **Emulator must use 806x table for EEC ROMs.**

---

## 6. On-chip I/O (8096) and transfer limits

### 6.1 Timers **[MCS-96]**

**FACT:**

- **Timer1:** free-running 16-bit, increments every **8 state times**; overflow interrupt; time base for HSI capture and often HSO.
- **Timer2:** up/down counter from external transitions (T2CLK / HSI.1 paths depending on IOC); can be reset by HSO/software/hardware; used as alternate HSO time base.

**[TRANSFER] concept:** 8061 has a **master I/O timer** synchronized to HSI/HSO (Cloud: 2.4 µs tick @ 15 MHz). Do not assume dual Timer1/Timer2 SFR layout of 8096.

### 6.2 HSI — High Speed Input **[MCS-96]**

**FACT:** 4 pins HSI.0–HSI.3. Modes: rising, falling, both, every 8th rising (etc., mode register). Events push **Timer1 value + status bits** into an **8-deep FIFO**. Holding register unloads FIFO for CPU. Interrupts: data available, FIFO-full thresholds, and pin-specific HSI.0.

**FACT [8061/8065]:** 8 HSI channels; Cloud: **11×24 FIFO**, records time + transition info; interrupt on first entry or overflow. Used for crank/PIP event timing in EEC strategies.

**[DO NOT ASSUME]:** Pin mux HSI.2/3 = HSO.4/5 (8096 only).

### 6.3 HSO — High Speed Output **[MCS-96]**

**FACT:** Content-addressable pending events: write **command** then **time** to holding registers; up to **8** pending CAM entries. Events: toggle HSO pins, start A/D, reset Timer2, set software timer flags, generate interrupts. Two interrupt vectors (external events vs internal).

**FACT [8061/8065]:** 10 HSO outputs; Cloud: **12×24 CAM**, rotates one CAM slot per state time → 12-state resolution. Used for injector pulse edges, etc.

### 6.4 ADC, PWM, serial, watchdog **[MCS-96]**

| Block | 8096 behavior (summary) | 806x note |
|-------|-------------------------|-----------|
| ADC | 10-bit SAR; 8 channels on 8097 class; ~168 states/conversion (AP-248 @ 12 MHz ≈42 µs); can be HSO-triggered | More channels; non-sampling (Wikipedia); different SFR |
| PWM | Fixed period (~256× state-derived); duty in PWM register | EEC often uses HSO for timed outputs |
| Serial | MCS-51-like async modes + sync; own baud generator | 8061 “serial” is port expander, not UART |
| Watchdog | Must be kicked before overflow (~64K states on some docs) | Present; kick sequence may differ |

---

## 7. External bus (8096) vs M-Bus (8061)

### 7.1 Commercial multiplexed bus **[MCS-96]**

**FACT:** Address/data multiplexed on AD0–AD15 (or 8-bit mode). Control: ALE/ADV, RD, WR/WRL, BHE/WRH, READY wait states, BUSWIDTH, INST (instruction fetch marker), EA (internal vs external ROM window), HOLD/HLDA on later parts.

**FACT:** Chip Configuration Register/Byte selects bus width options, write strobe styles, etc., latched at reset from `2018H` region.

### 7.2 Ford M-Bus **[8061/8065] [DO NOT ASSUME 8096]**

**FACT (Wikipedia 8061 / Cloud):** 11-wire-class **8-bit** memory interface. Companion memory (8361/8763 ROM, 81C61 RAM-I/O) contains:

- **Slave program counter** tracking instruction stream
- **Data address register** for random data access

**Behavior:** After reset or branch, CPU sends PC update; thereafter instruction bytes stream **sequentially without re-sending address**. Data read/write can **interrupt** the instruction stream using the data address register, then resume fetch without re-loading PC. This saves pins and average address traffic for mostly-sequential code.

**Emulator relevance:**

- For **ROM-only software emulation** (goal: run strategy code), a functional model can treat memory as flat 64K (or banked 8065) and ignore electrical M-Bus—**if** timing fidelity is not required.
- For **cycle-accurate** or **hardware-in-loop** (J3 service port / chip emulators), M-Bus slave PC semantics are mandatory.
- BBB PRU experiments in the community exist specifically because M-Bus is nonstandard.

---

## 8. 8065 expansion (pointer only)

**FACT [8061/8065]:** 8065 adds memory controller for up to ~1 MB address space, **bank select opcodes**, larger register file (Wikipedia: `0020–03FF` in 4 banks; I/O `0002–001F`; SP at `0020`). Enhanced I/O and interrupt count (Wikipedia: 40 channels, many tied to HSI/HSO).

Details belong in [`../8065/`](../8065/). From MCS-96 view: banking is a **Ford extension**, not present in commercial 8096.

---

## 9. Emulator implementation checklist (from MCS-96 docs)

### Must implement for 806x ROM execution (core)

1. **RALU + 256-byte (or 8065 banked) register file** with R0 = 0.
2. **Six addressing modes** with correct auto-inc and alignment rules.
3. **Opcode decode** matching 8061/8065 map (not pure 8096): especially `FF`=NOP, no `BR`, `RETI`, banks on 8065.
4. **Flags** Z/N/V/VT/C/ST and conditional jumps; VT/ST edge cases in multi-step math.
5. **Stack** growing down; CALL/RET/PUSH/POP; interrupt entry saves (document actual 806x interrupt frame—**UNKNOWN** exact push order from public Ford docs; MCS-96 pushes PC then PSW via PUSHF pattern in examples).
6. **Correct SP and SFR base** for target CPU (8061 vs 8096 vs 8065).
7. **Reset vector** 2000H (8061) not 2080H.
8. **HSI/HSO/timer/ADC** behavioral models adequate for strategy (can stub initially with logging).

### Defer / approximate

- Full M-Bus electrical timing  
- Watchdog accurate timeout  
- ADC conversion latency in states  
- Prefetch queue (unless cycle-accurate)  

### Side effects to respect

- Reading HSI_TIME unloads FIFO (MCS-96 and 806x concept).  
- Writing HSO_COMMAND/HSO_TIME commits CAM entries.  
- SFRs with different read vs write meaning.  
- Watchdog write sequences.  
- Interrupt pending bits set by hardware even when masked; service when unmasked.

### Undefined / dangerous behaviors (Intel)

- Executing from register file  
- Odd word addresses  
- Long ops not 4-aligned or not in register file  
- Accessing reserved SFRs  
- Writing zero register (ignored / undefined—treat as hardwired 0 on read)

---

## 10. How to use public MCS-96 manuals for EEC work

| Document | Best for | Weak for |
|----------|----------|----------|
| AP-248 *Using the 8096* | Architecture narrative, HSI/HSO examples, interrupt service skeleton, SFR concept | Exact 8061 opcodes, M-Bus, EEC memory map |
| 80C196KB User’s Guide | Opcode lengths, state times tables, flag semantics, addressing mode formalization | Classic 8096 timing (/2 not /3), extra instructions, WSR |
| 8x9x / 16-bit Embedded Controller Handbooks | Pinouts, AC timing, packaging | Ford custom |
| Cloud eectch98 / eectec10 | 8061 pinouts, opcode rename tables, EEC memory sketch, interrupt table | Not primary silicon; author disclaimer |

**Workflow recommendation:**

1. Disassemble EEC ROM with **8061/8065** opcode map.  
2. When an instruction’s **semantics** are unclear, read MCS-96 instruction chapter (flags, multi-precision, ST/VT).  
3. When **peripheral** behavior is unclear, read MCS-96 HSI/HSO chapters for **concepts**, then Cloud/806x SFR map for **addresses**.  
4. Never copy 8096 reset/vector/bus timing into the 806x emulator without an explicit decision log.

---

## 11. Conflict log (brief)

| Topic | Sources | Resolution |
|-------|---------|------------|
| Who came first, 8061 or 8096? | Wikipedia: 8061 first; Cloud: “8061 is an 8096 with extras” | Prefer historical: **8061 first**; Cloud means ISA similarity |
| Reset address | Intel 2080H; Cloud/Wiki 2000H | **Part-specific**: use 2000H for 8061 EEC |
| SP location | Intel 18H; Cloud 10H | **Part-specific** |
| Unsigned mul on 8061 | Cloud 1997 prose vs later opcode maps | **UNKNOWN**—verify against dump frequency of ML* vs FE-prefix |
| State divide | 8096 /3; 80C196 /2; Cloud 8061 /3 | Use **/3** for 8061 default |

Details: [open-questions.md](open-questions.md).

---

## 12. Cross-links

- Delta sheet: [8096-vs-8061-delta.md](8096-vs-8061-delta.md)  
- Tables: [tables.md](tables.md)  
- Sources: [sources.md](sources.md)  
- 8061 folder: [`../8061/`](../8061/)  
- Instruction-set folder: [`../../03-instruction-set/`](../../03-instruction-set/)  
- Emulator notes: [`../../08-emulator-notes/`](../../08-emulator-notes/)  
