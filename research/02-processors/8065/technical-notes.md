# Intel 8065 — deep technical notes

**Topic ID:** `intel-8065`  
**Access / synthesis date:** 2026-08-03  
**Primary goal:** document what a cycle-aware 8061/8065 emulator must implement to run genuine Ford EEC ROM dumps that target the 8065.

Legend used throughout:

- **FACT** — stated in a cited primary or strong secondary source
- **INFERENCE** — reasoned from sources; not a direct quote
- **UNKNOWN** — searched / expected but not verified here
- **CONFLICT** — sources disagree

---

## 1. Placement in the EEC family

### 1.1 Genealogy

**FACT (Ford Hardware Reference intro; Wikipedia Intel 8061 / Ford EEC):**

- The MCS-96 commercial family (8096 / 80C196, etc.) is a commercial derivative of the Ford **8061**, not the other way around.
- Ford Microelectronics (Colorado Springs, founded ~1982) propagated the EEC-IV custom IC family and developed later cores.
- Family members named in Ford literature:
  - **8061** — original EEC-IV CPU (HMOS), 64 KB address space, production workhorse mid-80s–mid-90s for classic EEC-IV.
  - **8063** — CMOS derivative; documented in the same Chapter 6 as 8065; **never reached high-volume production** (Wikipedia; Ford manual still fully documents it).
  - **8065** — CMOS derivative with full memory expansion + I/O expansion; **produced in high volume**; core of **EEC-V** and late extended EEC-IV technology.
  - Later: **EPIC** (mentioned as further CMOS derivative on Wikipedia).

**FACT (Ford EEC Wikipedia EEC-V section):**  
Additional performance needs drove Ford Microelectronics to develop the **8065** “building on EEC-IV technology”: memory expanded from 64K to 1 MB, speed tripled, I/O more than doubled; additional interrupts and improved time-controlled I/O allowed continued use of EEC-IV-style strategy code and extended the family lifetime to nearly 20 years.

**INFERENCE:** Community shorthand “EEC-IV = 8061, EEC-V = 8065” is mostly right for US-market gasoline PCMs, but incomplete: some single-bank 8065 modules exist (Australia called out on eectuning; sailorbob on single-bank 8065), and dual-8065 “last gasp EEC-IV” claims exist (chipsetc.com) and need hardware verification.

### 1.2 Relationship to 8096

**FACT (Ford manuals; Wikipedia; Tom Cloud notes):**

| Aspect | 8061/8065 | 8096 / MCS-96 |
|--------|-----------|---------------|
| External memory bus | Custom **MBus**: 8-bit multiplexed burst bus with **slave PC + DAR in memory chips** | Conventional multiplexed addr/data (ALE-style) |
| HSI / HSO | Richer automotive HSIO (8065 even richer) | Reduced / pin-shared differently |
| Pin package | Custom Ford packages | Standard Intel packages |
| Software | Close opcode family; **not binary identical** | Commercial manuals useful for ALU ops |

**Emulator implication:** An MCS-96 core or Ghidra 8096 loader is **not** sufficient. MBus semantics, HSIO SFRs, and Ford-only opcodes must be modeled.

### 1.3 Second sources / markings

**FACT:** 8061 was second-sourced (Toshiba 6126/6127, Motorola for Ford).  
**FACT (repair forums):** 8065 appears as Intel and Motorola-marked dies in EEC-V modules.  
**UNKNOWN:** Exact second-source part numbers and die steppings for 8065 (Step D community discussion — see §8).

---

## 2. High-level architecture (8065)

### 2.1 Core organization

**FACT (Ford Software Manual / Hardware Reference Chapter 6):**

The 8065 is a **16-bit** machine with:

- internal **double bus** (address + data)
- **17-bit RALU** operating on a large register file (no accumulator architecture)
- **control processor + instruction register** (microcoded-style control)
- **clock generator** dividing crystal by 3 → **state time** = 3 oscillator periods (same family convention as 8061)
- **watchdog timer**
- **interrupt controller** (40 sources)
- on-chip **ADC**, **HSI**, **HSO**, LSO, bidirectional I/O
- **memory expansion** circuits + optional **I/O expander** serial/shifter port
- **keep-alive** power domain for on-board RAM (`KAVDD`)

### 2.2 Process and package

**FACT (Ford Table 1-2 / Ch.6 intro):**

| | 8061 | 8063 | 8065 |
|--|------|------|------|
| Technology | HMOS I | HCMOS III | HCMOS III |
| Package | 40-pin and/or 68-lead | 68-lead only | 68-lead only |
| 8063 vs 8065 pins | — | lead-compatible with each other | **not** pin-compatible with 8061 68-pin package |
| Supply | — | +5 V | +5 V; separate analog/digital; KAVDD for RAM |

**Emulator implication:** Pin/package differences matter for hardware-in-loop MBus emulators (J3 / PRU projects), not for pure software ROM interpreters—except when modeling dual-rail power / KAM retention.

### 2.3 Clock / state time

**FACT (8061 family literature):** Clock / 3 = state time; at 15 MHz crystal, state ≈ 200 ns; HSO resolution often quoted as 12 state times ≈ 2.4 µs @ 15 MHz.

**FACT (Ford Table 1-2 for 8065):**

- Maximum operating frequency in summary table: **20 MHz**
- HSO output resolution listed: **4.8 µs** @ 20 MHz 8065 operation
- HSI time resolution: **4.8 µs** @ 20 MHz
- A/D conversion time listed: **8.7 µs** (table) / chapter 6 and the pocket guide give **174 machine states = 26.1 µs** @ 20 MHz. **Resolved** ([io-timing.md §5.1](../../05-hardware-io/io-timing.md#51-the-8065-87-µs-vs-261-µs-conflict-c20-resolved)): 174 states is FACT; the 8.7 µs cell is 174 crystal periods entered in the wrong unit.

**FACT (community eectuning):** EEC-V strategies often list processor clock **24 MHz**.

**CONFLICT (C21 in [io-timing.md](../../05-hardware-io/io-timing.md#10-conflicts)):** Manual table max 20 MHz (FACT) vs community 24 MHz EEC-V. From the ROMs ([io-timing.md §1.3.1](../../05-hardware-io/io-timing.md)): P3M and CCAQA are 18 MHz (FACT, two features), CDAN4/CDAN6/CQAB1 18 MHz (INFERENCE, strong), RZASA and NGIC9 15-20 MHz (INFERENCE); none is shown to need 24 MHz.  
**INFERENCE:** Either later steppings / modules run faster than the printed table, or the “24 MHz” figure is crystal or peripheral related. Emulator should make crystal and state-time parameters configurable and not hard-code 15 MHz 8061 defaults when loading 8065 bins.

---

## 3. What changed vs 8061 (feature matrix)

Condensed from Ford **Table 1-2** (OCR; some cells garbled — prefer chapter prose where OCR fails).

| Feature | 8061 | 8065 |
|---------|------|------|
| On-board general RAM | ~240 bytes register file | **992 bytes** across 4 banks (prose: 491-word keep-alive SRAM from `0x0024`–`0x03FF`) |
| SFRs | 18-class map `0x00`–`0x0F` + SP at `0x10` | Expanded to **`0x0000`–`0x0023`** (~37 SFRs) |
| Stack pointers | 1 | **2** (SP + ASP), dual-stack ops |
| Direct address without bank | 64 KB | 64 KB |
| With bank select outputs (4 LSOs) | N/A | **256 KB** (4 banks of 64K) |
| With external 4→16 decoder | N/A | **1 MB** (16 banks of 64K) |
| Interrupts | 8, two-level priority | **40**, single hardware priority level |
| HSI channels | 8 | 8 (+ secondary functions) |
| HSI FIFO depth | 11 | **15** + 50% full interrupt |
| HSI edge mode | simpler | **edge/mode register** (rising-only vs either-edge per channel) |
| HSO channels (non-expander) | 10 | 10 pins; architecture up to 16 with expander |
| HSO CAM slots | 12 | **30** |
| Event counters on HSO | no (as 8061) | **4** (steal CAM slots) |
| I/O timers | master I/O timer | **24-bit master** + **16-bit alternate** (degree mode / external clock/reset via HSI) |
| ADC channels | 13 (classic 8061 description) | **16** |
| ADC start modes | software start | **immediate** + **HSO time-started** dual pipelines |
| ADC sample/hold | not emphasized on early 8061 | yes |
| Operating modes | single | **Non-expander** vs **I/O expander** mode |
| New instructions | — | `BANK0`–`BANK3`, `ROMBANK`, `RETEI`, `ALT` postfix; `SIGND` coding differs |
| RETI semantics | `RETI` (F1) | **`RETEI`** re-enables interrupts via PSW bit 15 |
| Divide N flag | 8061 quirk | **N flag set correctly** on 8065 (manual) |

**FACT (Ford):** Instruction sets are “basically identical,” but **programs written for 8061 will not run on 8063/8065 without modification and vice versa.**

**FACT (Ford):** Execution times of shared instructions “have not been changed” between micros *except* return-from-interrupt and divide flag behavior — still **verify cycle tables** before claiming cycle accuracy.

---

## 4. Memory model (emulator-critical)

### 4.1 Conceptual model

The 8065 retains:

1. **Unified program/data address space** per bank (von Neumann-style within a 64 KB window).
2. **On-chip SFRs + register file** at the bottom of every bank’s logical map (external devices **cannot** claim `0x0000`–`0x03FF`).
3. **MBus** external memory with slave PC (instruction stream) and DAR (data).

It **adds**:

4. **Four internal RAM banks** selected by PSW bits / `BANKn` instructions (register-file banking).
5. **External memory banks** selected by bank-select outputs (`BS0`–`BS3`), Memory Bank Select Register, PSW program bank bits, and `ROMBANK` prefix.
6. Independent selection of banks for **program fetch**, **data**, and **stack** (no automatic bank rollover).

**FACT (Ford):** Default bank at reset for memory bank operations is **bank 8** (`'B` / page `$B` in strategy language). Reset PC = **`n2000`** with **n = bank 8** → physical boot at bank 8 offset `0x2000`.

**INFERENCE:** Many multi-bank EEC-V BIN dumps are stored as concatenated 64 KB images; bank 8 often holds the reset/vector region. SAD and community tools treat “bank 8” as the default code bank.

### 4.2 On-chip map (register file / SFRs)

**FACT (Ford Software Manual + Hardware §6-5.3):**

| Address range | Content |
|---------------|---------|
| `0x0000`–`0x001F` | Special function registers / memory-mapped I/O (expanded vs 8061’s `0x00`–`0x0F`) |
| `0x0020`–`0x0021` | **Stack pointer** (SP) |
| `0x0022`–`0x0023` | **Alternate stack pointer** (ASP) |
| `0x0024`–`0x00FF` | RAM bank **#0** general registers (after SFRs in bank 0) |
| `0x0100`–`0x0101` | Zero register (bank #1) |
| `0x0102`–`0x01FF` | RAM bank **#1** |
| `0x0200`–`0x0201` | Zero register (bank #2) |
| `0x0202`–`0x02FF` | RAM bank **#2** |
| `0x0300`–`0x0301` | Zero register (bank #3) |
| `0x0302`–`0x03FF` | RAM bank **#3** (often stack-oriented) |

Prose also states general register file is keep-alive SRAM mapped **`0x0024`–`0x03FF`** (491 words), with SFRs `0x0000`–`0x0023`.

**FACT:** Each bank’s first word is a **read-only zero register** (except bank 0, where zero is at `0x0000` as family tradition).

**FACT:** External memory in `0x0000`–`0x03FF` is **inaccessible** (on-chip claims the range). Additional hole: external RAM in roughly `n0100`–`n0400` class ranges can be blocked by on-board I/O decode (pilot map note).

### 4.3 Accessing internal RAM banks (`BANKn`)

**FACT (Ford §6-5.3.1–6 + Table 6-6, transcribed 2026-08-03):**

Access depends on:

- reference address length (**8-bit vs 16-bit**)
- reference type (byte direct, word direct, indirect, indexed, stack, SP/ASP, shift-count address)
- **PSW bits 8–9** (RAM bank select), set by `BANK0`…`BANK3`

**Full truth table:** [tables.md §5a](tables.md) (Ford Table 6-6). Condensed rules:

| Access class | Bank selected by |
|--------------|------------------|
| 8-bit **byte** direct / address pointer / shift count | `PSW[9:8]` → bank 0–3 |
| 8-bit **word** direct | `PSW[9]` selects pair (0/1 vs 2/3); instr **A0** selects even/odd bank in pair |
| 16-bit indirect / indexed / stack **body** | Effective address **A9:A8** (on-chip only if A15–A10 = 0) |
| Stack **pointer** fetch during stack insn | **Always RAM bank #0** (`SP@0020`, `ASP@0022`) |

**FACT:**

- `BANK0`…`BANK3` (`F4`/`F5`/`F6`/`FD`) write PSW b8–b9; subsequent qualifying 8-bit refs use that bank until another `BANKn`.
- Stack body can live in any bank; SP/ASP themselves always reside in bank 0 SFRs.
- `PUSHP` does **not** change PSW bank bits; `POPP` restores them from the popped PSW immediately.

**Emulator risk (community errata):** “Step D” 8065 hardware allegedly failed **odd-address word direct** RAM bank access (`A0=1` rows of Table 6-6); later steppings fixed. See [open-questions.md](open-questions.md).

### 4.4 External memory banks (1 MB model)

**FACT (Ford memory expansion section):**

- Four LSO pins become **BS0–BS3** bank select outputs when memory expansion is enabled.
- Direct 4-bank → **256 KB**.
- External 4-to-16 decoder → **1 MB** (banks `0`–`F`).
- **No automatic bank rollover** at `0xFFFF`.
- Software may keep **code, data, and stack in different banks**.
- **Memory Expansion Enable** bit = bit **4** of **I/O Status / Memory Expansion Register** at **`0x000A`**.
- **Memory Bank Select Register** at **`0011`** (byte access; dual-mapped with HSO pend #1 high when word@`0010`): **LO nibble = data bank**, **HI nibble = stack bank**.
- **PSW bits 10–13** = **program bank select** (reset → bank **8**, PSW `6000`).
- **`ROMBANK`** (opcode `0x10` + bank byte):
  - prefix for **one following instruction** (data “A” operand bank and/or branch bank update rules)
  - loads **ROMBANK prefix latch** (write-only via instruction; bits 3–0 of 2nd byte)
  - temporary override of data bank selects for that instruction (indirect/indexed only)
  - **conditional branch taken** after `ROMBANK`: latch → PSW program bank at end of branch
  - **unconditional branch** after `ROMBANK`: latch → PSW program bank **one instruction after** the branch (window to `PUSHP` old bank)
  - **+2 bytes, +4 machine states** when used (Software Manual)
  - Interrupts **not serviced** during `ROMBANK` and many follower sequences
  - Full external bank summary: [tables.md §5c](tables.md)

**FACT (pilot second-generation memory map, Table 2-5):**

Within bank `n` (example strategy assignment):

| Range | Assignment |
|-------|------------|
| `n2000`–`n200F` | Program; **reset entry** `n2000` |
| `n2010`–`n205F` | **Interrupt vectors** (expanded vs 8061’s 8 vectors at `2010`–`201F`) |
| `n2060`–`nFFFF` | Program memory |
| `n1000`–`n1FFF` | Engineering / calibration console buffers |
| `n0400`–`n0FFF` | External RAM + companion chips (RAM-I/O, CART, DUCE, EBC/DUCE, etc.) |
| On-chip | SFRs + RAM banks as above |

**INFERENCE:** Real production EEC-V maps vary by module generation; pilot table is the architectural template, not every calibration.

### 4.5 KAM / keep-alive

**FACT:** On-chip register file has **KAVDD** keep-alive power.  
**FACT (classic EEC-IV system design):** External KAM (often 128 B class on early modules; larger later) stores learned values and continuous DTCs across key-off.  
**INFERENCE:** On 8065 modules, KAM may be a mix of on-chip keep-alive RAM and external battery-backed RAM in the `0x0400+` region — module-specific. Emulator should model KAVDD-backed on-chip RAM as non-volatile across “key cycles” when simulating KAM behavior.

### 4.6 Single-bank 8065

**FACT (eectuning):** Some EECs use 8065 with only one ROM bank (Australian modules mentioned; sailorbob: “Apart from the P3M, is anyone aware of any other EEC with an 8065 and only one bank of ROM?”).

**Emulator implication:** Support both:

- multi-bank images (up to 16 × 64 KB)
- single-bank 64 KB images on 8065 silicon (memory expansion disabled)

---

## 5. Instruction set deltas

### 5.1 Shared base

**FACT:** Large common MCS-96–like set: 2/3-operand ALU, shifts, bit jumps, short/long call/jump, etc. Mnemonics differ from Intel 8096 assembler names (Ford: `AD2W`, `JNB`, `JUMP`, …).

### 5.2 8065-only / 8065-changed opcodes

**FACT (Tom Cloud eectch98 + Ford Software Manual):**

| Opcode | 8096 | 8061 | 8065 |
|--------|------|------|------|
| `10` | (unused/other) | unused | **`ROMBANK`** (2-byte prefix: `10 nn`) |
| `F1` | unused | **`RETI`** | **`RETEI`** (return + re-enable interrupts) |
| `F4` | unused | unused | **`BANK0`** |
| `F5` | unused | unused | **`BANK1`** |
| `F6` | unused | unused | **`BANK2`** |
| `FD` | `NOP` | unused/NOP class | **`BANK3`** (takes NOP’s slot vs 8096) |
| `FE` | signed prefix | **`SIGND` / ALT-class** | **`SIGND` (as `S` only in 8065 asm) and `ALT` postfix** — **same opcode byte** |
| `FF` | `RST` | **`NOP`** | **`NOP`** |

**FACT (Ford):** Six new instructions named: **ALTERNATE (ALT)**, **BANK0–BANK3**, **ROMBANK**.

### 5.3 `RETEI` vs `RETI` and entry frame

**FACT:** On 8065, return-from-interrupt is **`RETEI`** (`F1`): `PC←Stack; SP+=2; PSW.b15←1`. Documented as **RET + EI** (Architecture §6-5.15.2).  
**FACT:** 8061 same opcode is **`RETI`**: pops PC and restores I/O Status b4/b5; **does not** set PSW.I (pocket C9; Software Manual contrast sentence).

**FACT — hardware stack frame (both chips):** Interrupt entry auto-pushes **PC only** (pocket C10). PSW (including MB/RB/I) is **not** stacked; software uses `PUSHP`/`POPP`. 8065 F7 also **clears I** and always uses **primary SP** (`0020`), never ASP.

**FACT — banked ISR:** Each program bank needs full vectors; recommended stub = `PUSHP` + ROMBANK+JUMP/CALL + `POPP` + `RETEI`. Stacked PC is 16-bit; bank is PSW.MB, restored by POPP (pin update after next branch).

**Emulator implication:** Wrong `F1` semantics → interrupt storms or permanently masked IRQs on 8065 strategies. Pushing a fake PSW on entry will break every real ISR.

### 5.4 `ALT` postfix / dual stack

**FACT (Software Manual §3-4):**

- `ALT` is **not** a free-standing mnemonic in isolation; it **modifies** stack instructions: `CALL`, `POPP`, `POPW`, `PUSHP`, `PUSHW`, `RET`, `RETEI`, `SCALL` → e.g. `CALLALT`, `SCALLALT`.
- In machine code, **`FE` precedes** the stack opcode (postfix in asm → prefix in binary).
- Selects **alternate stack pointer** (`0x0022`/`0x0023`) instead of primary SP.
- Can combine with `ROMBANK` (`ROMBANK` then `ALT` then op).

**Opcode collision:** `FE` is also **signed multiply/divide prefix** on both 8061 and 8065. Disambiguation is by **following opcode class** (mul/div vs stack). Emulators and disassemblers must decode `FE` contextually.

### 5.5 `ROMBANK` prefix

**FACT:**

- Opcode `10`, second byte = bank number.
- Overrides data bank for “A” operand of **one** following instruction (indirect/indexed class extensively documented per-instruction).
- Branch interaction: taken conditional branch can update **program bank** from latch.
- Illegal/ignored without memory expansion enabled? Manual: “only effective … with memory expansion enabled.”
- Interrupt suppression during certain `ROMBANK` sequences.

### 5.6 Interrupt-suppressed instructions

**FACT (Software Manual):** Interrupts not serviced during execution of: **`POPP`, `ROMBANK`, `SIGND`, `DI`, and `CALL`/`SCALL` following a `ROMBANK` prefix** (list as printed; verify complete list in card).

### 5.7 Divide flag fix

**FACT:** 8065 divide sets **N flag correctly**; 8061 had incorrect N behavior (manual comparison note). Strategies may rely on this.

---

## 6. Interrupts

### 6.1 Count and structure

**FACT (Ford Table 6-19 / 6-20, §6-5.15 — full map transcribed 2026-08-03):**

- **40 interrupt sources** on 8065.
- **32** tied to **HSO command codes** `00`–`1F` (pins, expander pins, timed A/D start, alt-timer reset, 4 event-counter start/stop, plus codes `16`–`1F` software-available).
- **8** I/O-class sources: HSI FIFO 50% full, EXTINT, HSI#0, HSI data available, HSI#1, immediate A/D done, timed A/D done, alternate I/O timer overflow.
- Hardware uses a **single-level** priority hierarchy 0 (highest) … 39 (lowest) — unlike 8061’s two-level scheme; software can implement richer priority via masks.
- All sources maskable; pending/mask not cleared by reset (must initialize).
- Vector table: **`n2010`–`n205F`** (40 little-endian words). Priority *p* → `n(0x2010 + 2·p)`.

**Full 40-row map:** [tables.md §5b](tables.md).

**FACT (Wikipedia):** “later 8065 provided 40 channels, of which 32 were tied into the HSI/HSO event system.” (HSI vs HSO wording is slightly loose; Ford assigns 32 to HSO functions.)

### 6.2 Pending / mask map (FACT)

| Group | Sources | Pending | Mask | Access |
|-------|---------|---------|------|--------|
| HSO `00`–`0F` | pri 0–15 | word `0010` | word `0012` | word R/W only |
| I/O class | pri 16–23 | byte `0009` | byte `0008` | byte R/W only |
| HSO `10`–`1F` | pri 24–39 | word `0014` | word `0016` | word R/W only |

Bit *k* within each half of a word maps to the corresponding priority in that group (LO byte = lower 8 priorities of the group).

### 6.3 Emulator requirements

- Full **pending + mask** register files as above (SFR Table 6-5).
- Correct **vector fetch**: `PC ← word_at(program_bank, 0x2010 + 2·priority)`.
- Entry: finish insn → pick highest pending∧mask → push PC on SP@`0020` → clear PSW.I → clear pending bit → load vector (microcode `F7`).
- Exit: `PUSHP` at ISR start; `POPP` then `RETEI` (`F1`, sets PSW.I=1).
- Per-bank vector copies when memory expansion enabled.
- Interrupt suppression during `ROMBANK`, `POPP`/`PUSHP`, `RET`/`RETEI`, `SIGND`/`ALT`, `DI`/`EI`, and the insn after certain sequences (see Software Manual / §6-5.15.1).
- **Latency** differences vs 8061 for HSI/HSO (manual has dedicated latency sections — still not fully tabulated here).

---

## 7. HSI / HSO / timers / ADC (I/O side effects)

### 7.1 HSI

**FACT vs 8061:**

| | 8061 | 8065 |
|--|------|------|
| Channels | 8 | 8 |
| FIFO | 11 × 24-bit class | **15** slots |
| Modes | transition capture | **edge/mode register**: rising-only or either-edge |
| Extra IRQ | FIFO available / overflow | + **50% full** interrupt |
| Resolution | ~2.4 µs @ 15 MHz class | **4.8 µs @ 20 MHz** (manual) |
| Secondary functions | limited | external IRQs, alt timer clock/reset, event counter clocks |

**Emulator:** FIFO depth and edge mode change capture semantics for PIP/CPS-style inputs.

### 7.2 HSO

**FACT — major redesign:**

- CAM slots **12 → 30**
- **Auto-load** (8061-like) vs **manual-load** (select slot, read time-tag, clear, reserve)
- Last-slot-used, used-slot-count, slot-select, state register SFRs
- Up to **4 event counters** from CAM pool
- **24-bit master I/O timer** + **16-bit alternate I/O timer**
  - alt timer: processor-clock modulo-n **or** external degree-mode via HSI
  - alt timer reset via HSO command
- HSO can **time-start ADC**
- Up to **32 identifiable HSO interrupts**
- Output resolution **4.8 µs @ 20 MHz**
- In I/O expander mode: up to **16 HSO channels** with external decoder

**Emulator priority:** Accurate HSO is essential for injector/spark pulse generation when running real strategies; 8061 HSO model is **not** a drop-in.

### 7.3 ADC

**FACT:**

- 16 analog inputs
- 10-bit ratiometric
- Dual command/result paths:
  - Immediate start: write channel to cmd @ `0x0004`; results `0x0004`/`0x0005` (byte-only access rules)
  - Timed start: cmd @ `0x0007`, result high @ `0x000F`; start via HSO
- Mode arbitration table when both modes contend
- Status bits in I/O status reg `0x000A` (bits 3 / 6 for done flags per manual prose)
- Separate EOC interrupt pending bits for each mode

**Emulator:** Dual pipelines + arbitration; word-read anomalies (MSB forced `0xFF` on word read of result regs — manual).

### 7.4 I/O expander mode

**FACT:** Second operating mode reassigns pins: bidirectional port + some LSOs become expander serial interface; external decoder yields large LSO/LSI counts (up to 32+32) and extra HSOs. Memory expansion can consume 4 LSO/BS pins in either mode.

---

## 8. Companion devices (chipset, not core — but strategy-visible)

**FACT (Ford family + Tom Cloud quote):**

| Device | Role |
|--------|------|
| **DUCE** | Duty Cycle Expander — up to **8 PWM** outputs; HLOS (Hardware Limited Operating Strategy) path; overvoltage; buffered crystal |
| **DARC** | Timer capture expansion (community/Tom Cloud: **6 channels**); Ford family also discusses **EBC** (EEC Bus Controller / SCP network) on 81C66 class parts |
| **CART** | Custom Asynchronous Receiver/Transmitter (serial) |
| **81C65** | RAM + CART + DUCE |
| **81C66** | RAM + EBC + DUCE |
| **87C66 / 87F66** | Large EPROM/EEPROM with bank-select inputs for expansion |
| **FX-61** | MBus bridge to commodity memory / VME-class buses |

**INFERENCE:** Many EEC-V strategies talk to DUCE/EBC via memory-mapped peripheral windows in `0x0400`–`0x0FFF` class space. A pure CPU emulator without these windows will still decode code but fail peripheral side effects (PWM, SCP, HLOS).

**Acronym (Ford list, UCD wiki PDF):** “electronic p/t integrated controller (8065, DARC, DUCE)”.

---

## 9. Pin / package differences (hardware emulator)

**FACT:**

- 8065: **68-lead plastic flatpack only**
- **Not pin-compatible** with 8061 68-pin package
- MBus still **MB0–MB7 + IT, DI, STB** (+ pause/reset family signals)
- Memory expansion: **BS0–BS3** (reassigned LSOs)
- Extra power pins: analog domain, **KAVDD**
- Secondary HSI functions and expander pins change board netlists

**FACT (BeagleBone PRU discussion, C. Grey / eectuning admin):**  
8061/8065 clocks **12–24 MHz** (community figure; Ford: 8061 5-18 MHz, 8065 7.5-20 MHz; the 8065 images on disk are 18 MHz where two ROM features agree: CONFLICT C21 in [`io-timing.md`](../../05-hardware-io/io-timing.md) §1.3.1, §10); MBus runs at **1/3 processor clock**; goal of PRU project was real-time ROM substitution on MBus — same physical problem for both CPUs, but 8065 adds bank-select lines and different pinout.

**UNKNOWN:** Full authoritative 8065 pin table transcribed here — present in Hardware Reference §6-4; OCR available but needs clean re-key into [tables.md](tables.md).

---

## 10. Steppings, errata, restrictions

### 10.1 Documented instructional restrictions

**FACT (manual section titles):** “8065 Instructional and Functional Restrictions”, data address alignment, stack operation rules, pause/reset behavior for each unit.

**FACT (community / hardware testing, eectuning t=23036):**  
Hypothesis that **design level Step D** 8065s did **not** perform **direct word RAM bank access on odd addresses** as documented; later design revision corrected. Ford handbook phrase “from Step D” may refer to odd-word mode addition timing.

**Emulator policy options:**

1. Implement documented architecture (default for strategy RE).
2. Optional “Step D errata mode” for matching particular silicon.

### 10.2 8061 vs 8065 program portability

**FACT (Ford):** 8061 programs need modification for 8065 and vice versa (SFR layout, SP location `0x10`→`0x20`, banking, RETI/RETEI, HSO programming model).

### 10.3 8063 vs 8065

**FACT:** Nearly identical; minor operational differences. `BANKn` on 8063 still touches PSW bits 8–9. Full 8065 memory expansion / dual-stack features may differ — **UNKNOWN detail level** without side-by-side table extract.

---

## 11. Software ecosystem & reverse engineering

**FACT:**

- **SAD806x** (OpenEEC-Project) — semi-automatic disassembler for 8061/8065; flags `D8065` / Step D; multi-bank aware.
- **Ghidra-EEC-806x** — Ghidra module for EEC 806x.
- **OpenEEC Useful-Docs** hosts Ford **Hardware Reference**, **Software Manual**, MCS-96 manual, Tom Cloud notes.
- eectuning.org remains the primary discussion venue for bank maps, strategy structure, and hardware quirks.

**INFERENCE:** Any emulator should accept SAD-style multi-bank layouts and vector metadata.

---

## 12. Emulator implementation summary

See [emulator-deltas.md](emulator-deltas.md) for a checklist. Narrative priorities:

1. **Banked register file + `BANKn` + PSW b8–9** with full access truth table.
2. **External bank selects + `ROMBANK` + Memory Expansion Enable** with independent code/data/stack banks.
3. **SP/ASP dual stack + `ALT`/`FE` decoding**.
4. **`RETEI` + 40-vector interrupt controller**.
5. **HSO CAM-30 / dual timers / event counters / manual-load**.
6. **HSI FIFO-15 / edge modes / secondary functions**.
7. **Dual-mode ADC + arbitration**.
8. **SFR map `0x00`–`0x23`** (not 8061 `0x00`–`0x0F`).
9. **Companion MMIO** (DUCE/CART/EBC) for full strategy runs.
10. **Configurable crystal / state time** (15 / 18 / 20 / 24 MHz class).
11. **Optional Step D errata**.
12. **Cycle timing** for `ROMBANK` (+4 states) and HSIO latencies — critical for closed-loop injection/spark.

---

## 13. Cross-links

- Baseline 8061 notes: [../8061/](../8061/)
- Instruction set corpus: [../../03-instruction-set/](../../03-instruction-set/)
- Memory map corpus: [../../04-memory-map/](../../04-memory-map/)
- Local PDFs: [../../10-sources/8065/](../../10-sources/8065/)
