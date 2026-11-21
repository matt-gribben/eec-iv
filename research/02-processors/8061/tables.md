# Tables — Intel 8061

All **FACT** rows from Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide* (Jan 1991) unless noted.

---

## 1. Internal timing vs crystal (page A2)

One machine state = **3 / f_XTAL**.  
Master I/O timer: **1 count = 12 states** (= 36 crystal periods, 36/f_XTAL); full interval = 65,536 counts. (Corrected 2026-11-21: "36 states" was the crystal-period figure; [io-timing.md §2.1](../../05-hardware-io/io-timing.md#21-timers).)  
A/D conversion = **176** machine states.  
Watchdog must be serviced at least once per interval (~46,080 states min window).

| XTAL (MHz) | 1 state (ns) | Timer count (µs) | Timer interval (ms) | WD min (ms) | WD max (ms) | A/D (µs) |
|------------|--------------|------------------|---------------------|-------------|-------------|----------|
| 18 | 167 | 2.0 | 131.07 | 7.68 | 8.19 | 29.3 |
| 15 | 200 | 2.4 | 157.29 | 9.22 | 9.83 | 35.2 |
| 12 | 250 | 3.0 | 196.61 | 11.52 | 12.29 | 44.0 |
| 10 | 300 | 3.6 | 235.93 | 13.82 | 14.75 | 52.8 |
| 7.5 | 400 | 4.8 | 314.57 | 18.43 | 19.66 | 70.4 |
| 5 | 600 | 7.2 | 471.86 | 27.65 | 29.49 | 105.6 |

---

## 2. SFR / register map (page A3)

| Addr | Type | Read | Write |
|------|------|------|-------|
| 0000–0001 | Word | **Zero** (always 0) | Not stored |
| 0002 | Byte | LSO port | LSO port (non-bidirectional) |
| 0003 | Byte | Bidirectional I/O | Bidirectional I/O |
| 0004 | Byte | A/D result lo (+ channel echo) | A/D command (channel #) |
| 0005 | Byte | A/D result hi | **Watchdog** service |
| 0006–0007 | Word | Master I/O timer | Not stored (RO) |
| 0008 | Byte | Interrupt mask | Interrupt mask |
| 0009 | Byte | Interrupt pending | Interrupt pending |
| 000A | Byte | I/O status | I/O status (bits 4–5 only) |
| 000B | Byte | HSI sample (live pins) | Not used / note |
| 000C | Byte | HSI transition mask | HSI transition mask |
| 000D | Byte | HSI data hold | HSO command hold |
| 000E–000F | Word | HSI time hold | HSO time hold |
| 0010–0011 | Word | **Stack pointer** | Stack pointer |
| 0012–00FF | — | General register file | General register file |

Shaded pairs are word-accessed. Type: B=byte, W=word, E=either.

---

## 3. Reset values (page A3)

| Circuit | Reset value | Comments |
|---------|-------------|----------|
| I/O Status Reg | `0xC8` | — |
| Watchdog Timer | `0x0000` | Timer restarted |
| Master I/O Timer | `0x0000` | Timer restarted |
| LSO Port | `0x00` | All outputs set low |
| Bidirectional I/O Port | `0xFC` | Output mode set; outputs low |
| Interrupt Mask | Indeterminate | Software clear |
| Interrupt Pending | Indeterminate | Software clear |
| HSI Transition Mask | `0x00` | All inputs disabled |
| HSI Data/Time Holding / FIFO | Empty | — |
| HSI Sample | Indeterminate | Defaults to HSI pin states |
| HSO Output Holding / CAM | Empty / indeterminate | All outputs set low |
| A/D Command / Result | Indeterminate | No reset state; cannot clear by reset alone |
| Stack Pointer | Indeterminate | Software init |
| **Program Counter** | **`0x2000`** | Program start |
| **PSW** | **`0x7F00`** | Interrupt service disabled (I=0) |
| General Register File | Indeterminate | Software clear |

---

## 4. PSW bit map (page A6)

| Bit | Symbol | Meaning |
|-----|--------|---------|
| 15 | I | Interrupt enable |
| 14–8 | 1 | Fixed logic ones |
| 7 | Z | Zero |
| 6 | N | Negative |
| 5 | V | Overflow |
| 4 | VT | Overflow trap |
| 3 | C | Carry |
| 2 | N+Z | Signed ≤ composite |
| 1 | C+Z | Unsigned > composite |
| 0 | ST | Sticky bit |

---

## 5. I/O Status (`000A`) bits (page A6)

| Bit | Access | Meaning |
|-----|--------|---------|
| 0 | R | HSO CAM or output hold buffer full |
| 1 | R | HSI FIFO — potential overflow |
| 2 | R | HSI input data available |
| 3 | R | A/D end-of-conversion |
| 4 | R/W | 1 = servicing interrupt; 0 = base-level program |
| 5 | R/W | Interrupt priority: 1 = High, 0 = Low |
| 6–7 | R | Unused; read as ones |

---

## 6. Interrupt vectors and priorities (page A6)

| Bit | Source | Group | Vector |
|-----|--------|-------|--------|
| 7 | HSI #0 | High | `0x201E` |
| 6 | HSI #1 | High | `0x201C` |
| 5 | HSO Output Int #1 | High | `0x201A` |
| 4 | External Interrupt | Low | `0x2018` |
| 3 | HSI Data Available | Low | `0x2016` |
| 2 | A/D EOC | Low | `0x2014` |
| 1 | Master I/O Timer OVF | Low | `0x2012` |
| 0 | HSO Output Int #2 | Low | `0x2010` |

Mask/pending bit order matches this table (bit 7 = HSI0 … bit 0 = HSO#2).

---

## 7. HSO command byte + CAM semantics (Architecture Manual §5-3.8 / pocket A5)

**Write order (mandatory):** time word → `000E`/`000F`, then command byte → `000D`.  
Both registers must be loaded to commit a 24-bit entry into the CAM stack.  
Interrupts should be disabled across the pair (or always write time-then-cmd in ISRs) to avoid mismatched pairs.

### 7.1 Command data byte (write `000D`)

| Field | Bits | Encoding |
|-------|------|----------|
| Channel select | b3–b0 | See channel table below |
| Output state **S** | b4 | `1` = set selected pin **high**; `0` = set **low** |
| Interrupt **T** | b5 | `1` = generate **HSO Output Interrupt #1** (vector `0x201A`) with the event |
| Don’t care | b7–b6 | **Not stored** in CAM (ignored) |

### 7.2 Channel select nibble (b3–b0)

| Code | Action |
|------|--------|
| `0x0`–`0x9` | Drive **HSO0**–**HSO9** to level **S** at match time |
| `0xA`–`0xE` | **Unassigned** — no pin change. Architecture §5-3.8.1 prose: generate Output Int #1 when written; Fig 5-14 qualifies “if **T**=1”. Interrupt table: Int #1 also for “channels 10–14” |
| `0xF` | **Output Interrupt #2** only (vector `0x2010`, lowest priority); no pin change |

**Both IRQs from one command:** e.g. `0x3F` = channel `F` + S=1 + T=1 → Int #2 **and** Int #1 at the same time-tag (Architecture example).

**8061 has no MCS-96-style software-timer / A/D-start / Timer2-reset channel codes** in this nibble map — only pin drive + the two HSO IRQs. (8065 expands channel/command space.)

### 7.3 Time-tag word (write `000E`/`000F`)

| Field | Bits | Encoding |
|-------|------|----------|
| Match time | 15–0 | Absolute master I/O timer value `0x0000`–`0xFFFF` at which command executes |

### 7.4 CAM structure

| Element | Size | Role |
|---------|------|------|
| Output holding buffer | 24-bit (8 cmd + 16 time) | SFRs `000D` + `000E`/`000F` |
| Output command stack (CAM) | **12 × 24-bit** | Pending events |
| Full capacity | 12 stack + 1 hold | Status bit 0 reflects buffer±stack (post–design-level E) |

### 7.5 Fill / overflow rules (I/O Status `000A` bit 0)

| Condition | Bit 0 | Software must |
|-----------|-------|----------------|
| Buffer empty **and** stack not full | `0` | Safe to write time then cmd |
| Buffer full **or** stack full (post–level E / non–40-pin-D) | `1` | **Do not write** |
| Write to full buffer | — | **Overwrites** the hold entry waiting to enter the stack (event loss) |
| After cmd write | set `1` | Hold→stack transfer starts |
| Transfer completes; stack still has room | clear if buffer empty | Ready for next event |
| Transfer completes; stack now full | stays `1` | Wait until a match frees a slot |
| Bit 0 set/clear latency | 1 machine state | After buffer full / after both not full |

**Pre–design-level E / 40-pin silicon step D:** bit 0 reflects **holding buffer only** (stack may be full while bit 0 reads 0) — see Architecture “Summary of 8061 Characteristics By Design Level”.

### 7.6 Match / execute / cancel rules

| Rule | Behavior |
|------|----------|
| Scan | **One** CAM word compared per **machine state**; full scan = **12 states** = **1 master I/O timer count** |
| Match | Time-tag == master timer → decode command, **clear that stack slot** |
| Multi-match | All 12 slots processed **before any pin outputs change**; simultaneous multi-channel updates within one timer count |
| Cancel pin event | Write **opposite** level (same channel, other S) for same/earlier time — pending output except IRQ can be cancelled this way |
| Cancel IRQ | **Impossible** once in stack; second command with T=0 at same time does **not** cancel a prior T=1 |
| IRQ fire latency | 1 machine state after command decode |
| Pin latency | ≤ 1 master timer count after compare; program time-tag **one count early** of desired edge |
| Lead time | Entry must be in stack ≥1 timer count before event period; in hold buffer ≥**2** timer counts before desired edge |
| Reset | Hold + stack cleared; all HSO pins driven **low** |
| Pause mode | HSO continues (unaffected) |

### 7.7 Master timer relationship (Architecture §5-3.6)

| Quantity | Formula | @15 MHz | @18 MHz |
|----------|---------|---------|---------|
| Machine state | 3 / f_xtal | 200 ns | 166.7 ns |
| Master I/O timer tick | **12** states = 36 / f_xtal | **2.4 µs** | **2.0 µs** |
| HSO resolution | 12 states = 1 timer tick | 2.4 µs | 2.0 µs |
| Timer wrap | 65536 ticks | ~157.3 ms | ~131.1 ms |

---

## 8. A/D command / result (page A5)

**Command write** (`0004`): channel in low bits — `0000`=A0 … `1100`=A12; `1101`–`1111` apply analog ground to converter input.

**Result read** (`0004` lo / `0005` hi): 10-bit value; full scale `0x3FF` = AVCC; zero = AVSS. Low nibble of lo byte echoes channel. Upper unused result bits read as zeros.

---

## 9. Bidirectional I/O port `0003` (page A4)

| Bits | Write | Read |
|------|-------|------|
| I/O-0 | 1=high out, 0=low out | — |
| I/O-1 | don’t care (no effect) | 1=input high, 0=low |
| others | — | read as ones when applicable |

**Note**: To read a port input, first set the bit relating to that input, then read the port.

---

## 10. LSO port `0002` (page A4)

| Bit | Signal |
|-----|--------|
| b0 | LSO0 |
| b1 | LSO1 |
| … | … |
| b7 | LSO7 |

1 = output high, 0 = low. (40-pin note on partial availability — see open questions.)

---

## 11. EEC-IV 2nd generation memory map excerpt (page H2) — 8061-centric

| Range | Assignment | Size |
|-------|------------|------|
| FFFF–F000 | Engineering Console Register Buffer | 4K |
| EFFF–E000 | Engineering Console Utility Memory | 4K |
| DFFF–D000 | Eng./Cal. Console Memory Space (special) | ~4K |
| CFFF–C000 | Calibration Console Parameters / scratch | ~4K |
| FFFF–2000 | Strategy program (with special addrs) | 56K region note |
| 2010–201F | **8061 interrupt vectors** | 16 |
| 2000 | **Reset entry** | — |
| 1FFF–1000 | Eng. console status / buffers | 4K |
| 0FFF–0C00 | Cal console registers/ports | 1K |
| 0BFF–0100 | External RAM (mask-option dependent) | ~2.75K |
| 00FF–0012 | 8061 general registers | 238 |
| 0011–0000 | 8061 SFRs (+ zero, SP) | 18 |

KAM and external RAM sizes vary by module generation — see [../../04-memory-map/](../../04-memory-map/).

---

## 12. Opcode map (page C13) — high level

Addressing mode suffixes on map: `d` direct, `=` immediate, `@` indirect, `()` indexed.

| | x0 | x1 | x2 | x3 | x4 | x5 | x6 | x7 | x8 | x9 | xA | xB | xC | xD | xE | xF |
|--|----|----|----|----|----|----|----|----|----|----|----|----|----|----|----|-----|
| **0x** | SKP | CLRW | CPLW | NEGW | — | DECW | SEXW | INCW | SHRW | SHLW | ASRW | — | SHRDW | SHLDW | ASRDW | NORM |
| **1x** | ROMBANK* | CLRB | CPLB | NEGB | — | DECB | SEXB | INCB | SHRB | SHLB | ASRB | — | — | — | — | — |
| **2x** | SJMP… | | | | | | | | SCALL… | | | | | | | |
| **3x** | JNB0–7 | | | | | | | | JB0–7 | | | | | | | |
| **4x** | AN3W | | | | AD3W | | | | SB3W | | | | ML3W | | | |
| **5x** | AN3B | | | | AD3B | | | | SB3B | | | | ML3B | | | |
| **6x** | AN2W | | | | AD2W | | | | SB2W | | | | ML2W | | | |
| **7x** | AN2B | | | | AD2B | | | | SB2B | | | | ML2B | | | |
| **8x** | ORRW | | | | XRW | | | | CMPW | | | | DIVW | | | |
| **9x** | ORRB | | | | XRB | | | | CMPB | | | | DIVB | | | |
| **Ax** | LDW | | | | ADCW | | | | SBBW | | | | LDZBW | | | |
| **Bx** | LDB | | | | ADCB | | | | SBBB | | | | LDSBW | | | |
| **Cx** | STW | — | STW | STW | STB | — | STB | STB | PUSHW | | | | POPW | — | POPW | POPW |
| **Dx** | JNST | JLEU | JGT | JNC | JNVT | JNV | JGE | JNE | JST | JGTU | JLE | JC | JVT | JV | JLT | JE |
| **Ex** | DJNZ | — | — | — | — | — | — | JUMP | — | — | — | — | — | — | — | CALL |
| **Fx** | RET | RETI† | POPP | PUSHP | BANK0* | BANK1* | BANK2* | INT | CLC | STC | DI | EI | CLRVT | BANK3* | ALT/SIGND | NOP |

\* 8065 only (shaded). † RETI = 8061; RETEI = 8065.

Unassigned cells: do not use; some execute as NOP if fetched.

---

## 13. Instruction state-time samples (pages C4–C10)

Format: **OP = opcode hex; B = length bytes; ST = states** (internal/external operand where `a/b`).

Selected emulator-critical entries:

| Mnemonic | Direct OP/B/ST | Imm | Indirect | Ind.auto | Short idx | Long idx |
|----------|----------------|-----|----------|----------|-----------|----------|
| AD2W | 64 / 3 / 4 | 65 / 4 / 5 | 66 / 3 / 6–11 | 3 / 7–12 | 67 / 4 / 6–11 | 5 / 7–12 |
| AD3W | 44 / 4 / 5 | 45 / 5 / 6 | 46 / 4 / 7–12 | 4 / 8–13 | 47 / 5 / 7–12 | 6 / 8–13 |
| LDW | A0 / 3 / 4 | A1 / 4 / 5 | A2 / 3 / 6–11 | 3 / 7–12 | A3 / 4 / 6–11 | 5 / 7–12 |
| LDB | B0 / 3 / 4 | B1 / 3 / 4 | B2 / 3 / 6–11 | 3 / 7–12 | B3 / 4 / 6–11 | 5 / 7–12 |
| STW | C0 / 3 / 4 | — | C2 / 3 / 7–11 | 3 / 8–12 | C3 / 4 / 7–11 | 5 / 8–12 |
| STB | C4 / 3 / 4 | — | C6 / 3 / 7–10 | 3 / 8–11 | C7 / 4 / 7–10 | 5 / 8–11 |
| ML2W | 6C / 3 / 25 | 6D / 4 / 26 | 6E / 3 / 27–32 | 3 / 28–33 | 6F / 4 / 27–32 | 5 / 28–33 |
| DIVW | 8C / 3 / 25 | 8D / 4 / 26 | 8E / 3 / 28–32 | 3 / 29–33 | 8F / 4 / 28–32 | 5 / 29–33 |
| SJMP | 2y / 2 / 8 | — | — | — | — | — |
| SCALL | 2x / 2 / 13–15 (8061) | — | — | — | — | — |
| JUMP (LJMP) | E7 / 3 / 8 | — | — | — | — | — |
| CALL (LCALL) | EF / 3 / 13–15 (8061) | — | — | — | — | — |
| RET | F0 / 1 / 12–16 | — | — | — | — | — |
| RETI | F1 / 1 / 12–16 | — | — | — | — | — |
| Jcc taken/not | Dx / 2 / **4/8** | — | — | — | — | — |
| DJNZ | E0 / 3 / 5/9 | — | — | — | — | — |
| PUSHW (int) | C8 / 2 / 8 | C9 / 3 / 8 | … | … | … | … |
| PUSHP | F2 / 1 / 8–12 | — | — | — | — | — |
| POPP | F3 / 1 / 9–13 | — | — | — | — | — |
| NOP | FF / 1 / 4 | — | — | — | — | — |
| DI / EI | FA/FB / 1 / 4 | — | — | — | — | — |
| Interrupt service | — | — | — | — | — | **21/23** |
| Reset (ext) | — | — | — | — | — | **12** |
| Reset (WD) | — | — | — | — | — | **14** |

**Notes from C12**:

1. Add states for multi-bit shifts (count 0–31 → +0…+31 style table).
2. Taken jumps add **4** states vs not-taken (encoded in 4/8 columns).
3. `SIGND`/`S` prefix adds **1 byte + 4 states**.
4. Stack internal vs external changes ST for PUSH/POP/CALL/RET.
5. STB/STW assembler operand order is reverse of machine order.

---

## 14. Addressing mode encodings (page C14)

| Mode | Format notes |
|------|----------------|
| Direct | Operand is register/SFR address byte |
| Immediate | Following byte/word is data |
| Indirect | Word register holds address; even reg# |
| Indirect auto-inc | Same; post-inc by 1 (byte) or 2 (word) |
| Short indexed | `[reg] + signed 8-bit` |
| Long indexed | `[reg] + signed 16-bit` (zero reg → absolute) |

Indirect vs short-indexed and auto vs long distinguished by **even/odd** second byte (mode byte).

---

## 15. 8061 vs 8065 quick compare

| Feature | 8061 | 8065 |
|---------|------|------|
| Address space | 64K | Up to 1 MB (banked) |
| Register file | `0012`–`00FF` | Banks 0–3, `0024`–`03FF` style |
| SFRs | through `000F` | through `001F` (+ more) |
| SP | `0010` | `0020` (+ alt SP) |
| HSO channels | 10 | Expanded + I/O expander |
| Interrupts | 8 | 40 (HSO-tied) |
| `RETI` | Yes (`F1`) | `RETEI` / ALT variants |
| `BANK*` / `ROMBANK` | No | Yes |
| Process | NMOS | CMOS |

---

## 16. Pinout summary

See [pinout.md](pinout.md) for full 68-pin tables and J3 mapping.

---

## 17. MBus modes and electrical timing (Architecture Manual Appendix A)

**Source:** Ford *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference*, Appendix A (2026-08-03 extraction). Full narrative: [technical-notes.md §5](technical-notes.md#5-m-bus-external-memory-interface).

### 17.1 Control signals

| Signal | Mnemonic | µP | Memory | Edge of interest |
|--------|----------|----|--------|------------------|
| MB0–MB7 | MBus | I/O | I/O | Data valid at STB↓ (primary) |
| STROBE | STB | Out | In | **H→L** = sample/latch; width ≈ t_XTAL |
| DATA IN | DI | Out | In | Level = direction; H→L sometimes substitutes for STB on read |
| INSTRUCTION TRANSFER | IT | Out | In | Level = program vs data; L→H sometimes substitutes for STB on read |

### 17.2 Companion device modes (DI × IT)

| Mode | DI | IT | STB uses |
|------|----|----|----------|
| Load DAR | 0 | 0 | 1st: addr LO; 2nd: addr HI |
| Write data | 0 | 0 | After DAR: 1 STB/byte (word = 2) |
| Read data | 1 | 0 | Sample LO with STB↓ (toggles A0); HI on IT↑ or DI↓ |
| Load SPC | 0 | 1 | 1st: PC LO; 2nd: PC HI |
| Read program | 1 | 1 | Each STB↓ = instruction byte + SPC++ |

### 17.3 Nominal rates

| XTAL | State / t_CYC | Peak MBus rate | STB width (nom.) |
|------|---------------|----------------|------------------|
| 12 MHz | 250 ns | 4 MB/s | ~83 ns |
| 15 MHz | 200 ns | 5 MB/s | ~67 ns |
| 18 MHz | 167 ns | 6 MB/s | ~56 ns |
| 20 MHz (8065) | 150 ns | 6.67 MB/s | ~50 ns |

### 17.4 15 MHz AC snapshot (Table A-6, 60 pF)

| Param | µP min/max | Memory typical max (8763 class) | Meaning |
|-------|------------|----------------------------------|---------|
| t_CYC | 200 / — | 200 | STB↓-to-STB↓ when successive |
| t_SW | 55 / 80 | 50 / 85 | STB low width |
| t_DIS / t_ITS | 190 min | 185 min | DI/IT high → STB↓ (read) |
| t_DAR (mem) | — | 160 | DI access time |
| t_IAR | — | 160 | IT access time |
| t_SAR | — | 155 | STB address access |
| t_BOHS | — | 10 min | Output hold after STB |
| t_DZW | — | 130 | DI→mem Hi-Z (write turnaround) |
| t_DSS / t_DZZ | — | 130 | DISABLE select / deselect |

Use full PDF tables A-5…A-8 for other clocks and per-part columns (8361, 8762, 87C66, 6303, 81C61/62/65/66, …).

### 17.5 PAUSE / RESET bus ownership (Table A-3)

| PAUSE | RESET | Mode | Notes |
|-------|-------|------|-------|
| H | H | Normal | CPU drives bus |
| x | L | Reset | STB free-runs; MB Hi-Z; DI/IT indeterminate steady |
| L | H | ROM dump | STB=DI=IT=H; MB Hi-Z; tool uses MRESET+TSTB |
| L | L | Test equip. | Full Hi-Z incl. bank selects (8065) |

### 17.6 J3 ↔ MBus (reminder)

See [pinout.md](pinout.md) and `01-eec-iv-system/tables.md` §8. Odd pins 5–19: D0–D7; pins 21/23/25: STROBE\ / IT / DI; 16: EPROMDISABLE\; 12: MRESET\; 8: PAUSE\. Module-specific — verify target ECU.
