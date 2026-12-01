# EEC-IV / EEC-V I/O ports and timing: the reference

**Status:** 2026-11-21, written against main `3ac0a0a`, revised the same day after a verification pass (8065 crystals, P3M, C24, C29). Research only; no emulator source was changed.
**Scope:** every on-chip port and timer of the 8061 (EEC-IV) and the 8065 (late EEC-IV, EEC-V) side
by side: crystal and machine state, master I/O timer and the 8065 alternate timer, HSO, HSI, LSO,
the bidirectional port and the 8065 I/O expander, A/D, interrupts, watchdog, I/O status register,
SFR map, reset and pause, MBus/J3 bus timing, and the companion chips (CART/DCL, DUCE/HLOS,
memories with ports). Then what the strategies actually do with them (per-strategy software rates,
measured headless), and how the emulator models each item.

This page is the single place for port and timing limits. The corpus pages listed in §11.2 link here; where
they disagreed with it, their figure was corrected or marked there.

The research behind it is kept next to it:

| Folder | Contents |
|---|---|
| [`io-timing/reports/`](./io-timing/reports/) | The three research reports this page reconciles: [silicon](./io-timing/reports/silicon.md) (Ford documents, two 8065 ROM checks), [software](./io-timing/reports/software.md) (per-strategy runs), [emulator](./io-timing/reports/emulator.md) (model audit and constant-mutation tests). They carry the longer argument for each row here |
| [`io-timing/runs/`](./io-timing/runs/) | Run logs cited on this page (text). Paths inside them are shortened: `<repo>` = repository root, `<work>` = the research working directory |
| [`io-timing/tools/`](./io-timing/tools/) | The `iotiming` profiler (a crate over the emulator) and the helper scripts that made the runs ([README](./io-timing/tools/README.md)) |

---

## 0. How to read this page

### 0.1 Labels

- **FACT**: stated in a Ford document (page given), read from a ROM byte or listing (address given),
  or seen in a saved run (log named).
- **INFERENCE**: worked out from FACTs; the reasoning or the arithmetic is shown or referenced.
- **CONFLICT**: two primary statements disagree. The preferred reading and the reason are given
  (full list §10).
- **UNKNOWN**: no Ford document and no ROM on disk settles it; what would settle it is given (§12.1).

Every number below carries one of these labels, either in its own cell or in the source column of
its row. A bare number in a "scaled" cell is INFERENCE by the rule in §1.1 unless the row says FACT.
§12.2 is not a label: it lists the ROM traces this page has not finished, with what each one has
reached so far; the claims they touch carry one of the four labels above.

### 0.2 Source keys

| Key | Document | Page rule |
|---|---|---|
| HWREF | `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` (Ford, Feb 1989). Byte-identical to `EEC-IV_Custom_IC_Architecture.pdf` and `10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` (FACT, `cmp`) | Ford page 5-N = PDF 56+N; 6-N = PDF 132+N; A-N = PDF 450+N; chapters 8-17 cited by PDF page |
| SM | `research/10-sources/EEC-IV_Software_Manual.pdf` (Ford, May 1990) | Ford 5-N = PDF 232+N; 6-N = PDF 274+N |
| Pocket | Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide* (Jan 1991), scans `research/10-sources/EEC-IV_hbook/EEC-IV-hr_NN-m.jpg` (two pages per scan) | printed page (B3, C10, ...) and scan number |
| Cloud | `research/10-sources/ford_eectch98.pdf` (T. Cloud, 1998) | PDF page |
| A9L | `emulator/testdata/A9L_lst.txt` (OpenEEC SAD listing of the GUFB A9L image) | ROM address |
| Listing | walked-code listings of the other images from the dcl-research `listing` tool (`research/06-diagnostics/dcl-research/tools`) | CPU address |
| P3M | `research/09-calibrations/P3MA/roms/P3M.bin` (8065, one 56 KB bank) | address; [`runs/p3m-intmask-listing.txt`](./io-timing/runs/p3m-intmask-listing.txt), [`runs/p3m-hsi-listing.txt`](./io-timing/runs/p3m-hsi-listing.txt) |
| rom-demand | `research/05-hardware-io/boards/eec-iv/rom-demand.md` §1 (crystal per image; on main since merge `a7afb11`, after this page's base commit, so the relative link [`boards/eec-iv/rom-demand.md`](./boards/eec-iv/rom-demand.md) resolves once this branch is merged) | section |
| Run | a log under [`io-timing/runs/`](./io-timing/runs/); the first line of each `sw-*` log is its exact command | file name |
| Emu | `emulator/src/*.rs` at `3ac0a0a` | file:line |

Where the pocket guide (1991) and HWREF (1989) disagree, the pocket guide may describe later
silicon; each case is in §10. HWREF chapter 6 prose bit numbers are wrong in several places; where a
table or figure, a reset value and a ROM agree, that reading is used and the prose is a CONFLICT.

### 0.3 Units

- **Machine state** = 3 / f_xtal on both CPUs (FACT, HWREF Table 5-4 note 1, PDF 75; Table 6-8
  note 1, PDF 157). Every on-chip time is a fixed number of states.
- **Timer count (tick)** = 12 states on the 8061, **32 states on the 8065** (FACT, §2.1).
- Times are given in states first, then in µs or ms at the crystals in use.

---

## 1. Crystal, machine state and scaling

### 1.1 Rules

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Crystal / clock range | 5-18 MHz | 7.5-20 MHz | FACT: HWREF 5-8 (PDF 64), Table 5-1 (PDF 62); Table 6-3 (PDF 141), 6-24 (PDF 156) |
| 8063 (pilot part, not production) | — | 5-18 MHz | FACT: HWREF Table 6-29 (PDF 241) |
| Machine state | 3 / f | 3 / f | FACT: HWREF Table 5-4 note 1; Table 6-8 note 1 |
| Internal clocks | 2 non-overlapping phases | 4 phases; φ2 is SCLK (expander mode) and the STB timing | FACT: HWREF 5-3.5 (PDF 74); 6-5.7 (PDF 156) |
| Master I/O timer tick | 12 states = 36 / f | 32 states = 96 / f | FACT: HWREF 5-3.6 (PDF 77); 6-5.9.4 (PDF 178), Table 6-8 note 2 |
| HSO / HSI resolution | 12 states | 32 states | FACT: HWREF 5-3.8.5 (PDF 85); 6-5.8.6 (PDF 163), 6-5.9.9 (PDF 181) |
| A/D conversion | 176 states | 174 states | FACT: HWREF Table 5-4 note 6; Table 6-8 note 6, Fig 6-31 (PDF 207) |
| Watchdog window | 46,080-49,152 states | 122,880-131,072 states | FACT: HWREF Table 5-4 notes 4-5; Table 6-8 notes 4-5 |
| MBus byte rate | one byte per state at most (f/3) | same | FACT: HWREF A-4 (PDF 457) |
| STB low pulse | about one crystal period | same | FACT: HWREF Table 5-1 (PDF 62); Table 6-3 (PDF 141) |
| Oscillator start-up | about 100 ms at 25 °C | — | FACT: HWREF 5-3.5 (PDF 74) |
| Crystal load | 15 pF to ground on each XTAL pin; pin capacitance 2-5 pF; external clock edges ≤ 30 ns with XTAL2 floating | same edge rule | FACT: HWREF 5-3.5 (PDF 74-75); Table 6-3 (PDF 141) |
| Scaling rule | every on-chip time scales by 3/f; an image built for one crystal and run on another is off by the crystal ratio in every timer-based quantity (15 → 18 MHz: × 1.2) | same | INFERENCE from the rows above; FACT that CBAZ0 and CZAW0 exist in 15 and 18 MHz builds (rom-demand §1) |

The "36/f" tick rule quoted in rom-demand §1 is the 8061 rule only; the 8065 tick is 96/f
(INFERENCE from the two tick rows).

### 1.2 Scaled values

FACT where Ford tabulates the value: HWREF Table 5-4 (PDF 75) has rows for 18, 15, 12, 10, 7.5 and
5 MHz, so every 8061 cell of the state, tick, wrap, watchdog and A/D rows below is FACT; Table 6-8
(PDF 157) has rows for 20, 18, 15, 12, 10 and 7.5 MHz, so the 8065 state, tick, 24-bit wrap,
watchdog and A/D cells are FACT at all four crystals (Pocket B3, hr_06, repeats the 20/18/15 MHz
rows). The other rows (MBus byte rate, HSI pulse and spacing, HSO write-to-edge, 8065 low-word
wrap) are INFERENCE by §1.1. Ford prints the 15 MHz 8065 watchdog minimum as 24.57 ms in HWREF and
24.58 ms in the pocket guide; 122,880 × 200 ns = 24.576 ms. Table 6-8 note 3 prints 2^24 ticks as
"536,670,912" states; 2^24 × 32 = 536,870,912 (a typo; the tabulated seconds use the right value).
"—" = outside the part's crystal range.

| Figure | 12 MHz | 15 MHz | 18 MHz | 20 MHz |
|---|---|---|---|---|
| Machine state (both) | 250 ns | 200 ns | 166.7 ns | 150 ns |
| MBus byte rate (both) | 4.0 MB/s | 5.0 MB/s | 6.0 MB/s | 6.67 MB/s (8065) |
| **8061** timer tick, 12 states | 3.0 µs | 2.4 µs | 2.0 µs | — |
| **8061** timer wrap, 786,432 states | 196.61 ms | 157.29 ms | 131.07 ms | — |
| **8061** watchdog min / max | 11.52 / 12.29 ms | 9.22 / 9.83 ms | 7.68 / 8.19 ms | — |
| **8061** A/D, 176 states | 44.0 µs | 35.2 µs | 29.3 µs | — |
| **8061** HSI minimum pulse, 2 states | 0.50 µs | 0.40 µs | 0.33 µs | — |
| **8061** HSI capture spacing, 16 states | 4.0 µs | 3.2 µs | 2.67 µs | — |
| **8061** HSO write-to-edge minimum, 2 ticks | 6.0 µs | 4.8 µs | 4.0 µs | — |
| **8065** timer tick, 32 states | 8.0 µs | 6.4 µs | 5.33 µs | 4.8 µs |
| **8065** 24-bit timer wrap, 2^24 ticks | 134.22 s | 107.37 s | 89.48 s | 80.53 s |
| **8065** low-16-bit wrap (HSO/HSI tag horizon) | 524.3 ms | 419.4 ms | 349.5 ms | 314.6 ms |
| **8065** watchdog min / max | 30.72 / 32.77 ms | 24.58 / 26.21 ms | 20.48 / 21.85 ms | 18.43 / 19.66 ms |
| **8065** A/D, 174 states | 43.5 µs | 34.8 µs | 29.0 µs | 26.1 µs |
| **8065** HSI minimum pulse = capture spacing, 32 states | 8.0 µs | 6.4 µs | 5.33 µs | 4.8 µs |
| **8065** HSO write-to-edge minimum, 2 ticks (+ ≤ 32 states buffer to CAM) | 16.0 µs | 12.8 µs | 10.7 µs | 9.6 µs |

### 1.3 Which crystal each image expects

FACT (rom-demand §1: the 1 ms software tick and Ford's RPM-constant table, two independent features
of each image, agree for every image):

| Crystal (8061 tick) | Images |
|---|---|
| **12 MHz** (3.0 µs) | 87DA, 90DA, VP1, L2L, EFI-SD8A 8SD, DC/DE, LUX0 DA1/DB1 (a calibration byte selects 12 or 15 MHz; every shipped calibration selects 12), 0DDB; first generation T23B, LA, LB2 |
| **15 MHz** (2.4 µs) | every other image with a K table: GUFB family (A9L), GURE, GSALC/GSALI, ANY1, X1L, M0M2, C1A1, LHBL, ELK1, BAN1, A1C, SUB2, JOY0, 300M, AHACA/B, CBAZA (ZA0), CBAZ0 P5X0, CZAW0 T4J1, VET1, GHAJ0 ANTI, 91DA, 93DA, T23A, AA |
| **18 MHz** (2.0 µs) | CBAZ0 HUG2, CZAW0 W4D2, CZAJL DZA1 |
| **8065 images** | Ford limit 20 MHz (FACT, HWREF Table 1-2 PDF 17, Table 6-3, Table A-8). Per strategy: §1.3.1. The community "24 MHz" figure is CONFLICT C21 |

The DC image reads its timer constants from a block chosen by calibration byte `[Rf0+13]`: FACT
(Listing 21EA-2206; ROM bytes):

| RAM word | Meaning | 12 MHz block (0x220A) | 15 MHz block (0x2234) |
|---|---|---|---|
| [0x33A] | 1 ms tick | 0x014D = 333 × 3.0 µs = 0.999 ms | 0x01A1 |
| [0x324] | HSO queue horizon | 0x036B = 2.625 ms | 0x0446 |
| [0x332] | late/bypass threshold | 0x21 = 99 µs | 0x2A |
| [0x340] | 5 ms software interrupt | 0x0683 = 5.0 ms | 0x0823 |

### 1.3.1 The 8065 images (P3M and the 39 EEC-V images)

The same two features as rom-demand, in 8065 form (tick = 96/f, so 1 ms = 156.25 ticks at 15 MHz,
187.5 at 18, 208.3 at 20, 250 at 24), plus the DUCE HLOS count where the strategy writes one.
Evidence: [`runs/eecv-crystal.txt`](./io-timing/runs/eecv-crystal.txt) (listings by `eec-dis`,
ROM bytes, and register values after a headless run).

| Strategy (images) | Periodic tick ISR (HSO code 0x16, kicks the watchdog while the background loop is alive; NGIC9 ungated, see below) | Ticks-per-second constant | Crystal |
|---|---|---|---|
| P3M (1, 56 KB) | `ad3w Re,R58,bc` @8:42b6: entry time + **188** ticks (1.003 ms at 18 MHz) | `48,000,000` = 256 × 187,500, divided by 2 × the timer ticks per HSI2 edge (8:5ef2-5f33): edges per second × 128 at 5.33 µs per tick. In P3M that divisor is never live: the HSI mask is 0xA1 (the builder at 8:6653-6671 never sets bit 2), so the HSI2 code that writes [R6C+0x50]/[R6C+0x4E] (8:4132-413F, their only writers) never runs; the 18 MHz reading stands on the constant itself ([`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §g.2 #5; P3M-82, P3M-28) | **18 MHz**: FACT (two features agree) |
| CCAQA (2) | `ad3w Re,R48,bb` @1:5b42: entry time + **187** ticks | `47,999,983` ≈ 256 × 187,500, divided by the same timer-delta form (8:53e3-5412); also 187,496 and 2,999,996 | **18 MHz**: FACT (two features agree) |
| CDAN4 (23), CDAN6 (1), CQAB1 (1) | `ad3w Re,R48,bb` (CDAN4 and CDAN6 @1:662a, CQAB1 @1:6667): **187** ticks | `187,496` ≈ 187,500 in every image (CDAN4 @1:d4df, 8:e3af), divided by a rate computed from RAM and calibration (byte × word / 480), not by a timer delta | **18 MHz**: INFERENCE (strong): the tick is FACT; the constant matches 18 MHz ticks per second but its divisor was not traced to a time |
| RZASA (2) | `ad3w Re,R6,[Rce+56]` @0:2532; calibration table: **250** ticks (4/6 cylinders) or **281** (8 cylinders, the table both images select) | none found | **15-20 MHz** (INFERENCE: the boards carry a DUCE, whose oscillator is specified 15-20 MHz and meant to drive the CPU, HWREF 17-3.4, PDF 407); which value is not settled (§12.2). 250 ticks = 1 ms only at 24 MHz, outside both Ford ranges (C21) |
| NGIC9 (10) | drift-free `ad2w Rb8,fa` @8:31ee, written to reserved slot 0 (8:322b-3246): **250** ticks | none found | **15-20 MHz**, same argument and same open point |

The tick's watchdog kick is gated by a software counter that the background loop reloads before
each task, so it stops when one task runs too long: P3M byte 0x0269 (`djnz` at 8:4365, kick
`incb R5` at 8:4380 every second entry), CCAQA R6F, CDAN4/CDAN6/CQAB1 R77, RZASA R76. NGIC9 has
no such counter: the tick body kicks at 8:3387 on every 8th body pass, plus `clrb R5` at
8:2FB6/8:2FB8 for each FIFO entry the tick drains (FACT, the listings;
[`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §e and §g.1 #9; P3M-59,
P3M-60, CCAQA-63, CDAN4-26, CDAN6-32, CQAB1-10, CQAB1-13, RZASA-17, NGIC9-40; that one long
task stops the kicks follows from the reload sites: INFERENCE for CQAB1, CQAB1-49).

Every image of one strategy has the same tick code at the same address (FACT, the scan in the
evidence file). So in the 18 MHz strategies the 8065 tick is 5.33 µs and "1 ms" is 187-188 ticks.
The DUCE HLOS count is not a crystal feature: P3M, 18 MHz by two features, writes 0x15B3, which is
16.7 ms at 18 MHz (20.0 ms only at 15 MHz).

### 1.4 Clocks that are not the CPU crystal

| Device | Clock | Label and source |
|---|---|---|
| CART (81C62, 81C65) | its own 4.9152 MHz ± 200 Hz crystal; the four baud rates are fixed divisions of it and **do not** scale with the CPU crystal | FACT: HWREF §16-3.2.3 (PDF 356), features (PDF 347-348) |
| CART/UART test mode | 76,800 bit/s | FACT: HWREF §16-8 (PDF 386-387) |
| DUCE (81C65, 81C66) | oscillator EOSC, 15-20 MHz; DUCE state = 3 / f_EOSC. Ford's design: "The external oscillator (EOSC) is a master crystal oscillator intended to drive the CPU as well as the DUCE. The CPU is driven via the BUFFERED CRYSTAL (BXTAL) output" (same frequency, 35-60 % duty) | FACT: HWREF 17-3.4 (PDF 407); ch. 17 (PDF 399-403), Table 17-3 (PDF 408) |
| DUCE crystal on the boards | the same crystal as the CPU | Design intent FACT (HWREF 17-3.4). That the boards follow it: INFERENCE: ZA0/ANTI write HLOS count 0x15B3 = 99,990 DUCE states and DZA1 writes 0x1A0A = 119,988, both 20.0 ms at each image's own CPU crystal (15 and 18 MHz); but P3M (18 MHz, §1.3.1) writes 0x15B3 = 16.7 ms, so the counts are not a fixed 20 ms and only fit the rule, they do not prove it. A board photo or netlist of a DUCE board would confirm it (§12.1) |

---

## 2. Summary per I/O unit, 8061 and 8065 side by side

Each row condenses a labelled item; the detail sections (§3-§7) and the silicon report carry the
argument. Scaled times use §1.2.

### 2.1 Timers

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Master I/O timer width | 16 bits | 24 bits: low 16 bits are CAM time-slot #31; high byte at 0x0013 | FACT: HWREF 5-3.6 (PDF 77); 6-5.9.4 (PDF 178) |
| Tick | 12 states | 32 states | FACT: same |
| Address | 0x0006-0x0007, **word read only** (a byte read returns 0xFF) | 0x0006-0x0007 low word (word read); 0x0013 high byte (byte read/write) | FACT: HWREF Table 5-2 and 5-3.2 (PDF 68: "byte reads at 'Word Read-Only' locations return data ^FF"), 5-3.6 (PDF 77: "word-read only"); Table 6-5 (PDF 147) |
| Writable | no; writes ignored | only with LSU (0x001E) bit 5 "MTW": low 16 bits by a manual-load CAM write of slot 0x1F, high byte by writing 0x0013 | FACT: HWREF 5-3.6; Table 6-13 (PDF 170) |
| Overflow interrupt | yes: 0xFFFF → 0x0000 sets pending bit 1, vector 0x2012 | **none** for the master timer (Table 6-29: "Master I/O Timer Overflow Interrupt: 8063 Yes, 8065 No") | FACT: HWREF 5-3.6, Table 5-7 (PDF 95); Table 6-20 (PDF 209), Table 6-29 (PDF 241) |
| Wrap | 65,536 ticks (157.3 ms at 15 MHz) | 2^24 ticks (107.4 s at 15 MHz); low word 419.4 ms | INFERENCE, §1.2 |
| Read side effect | none | a low-word read blocks interrupt service for the next instruction (so 0x0013 can be read without a rollover between), except LDSBW/LDZBW direct and STB/STW direct source | FACT: HWREF 6-5.9.4, 6-5.15.1 (PDF 212), §6-12 (PDF 238) |
| Reads vs increment | — | all software reads in a tick happen before that tick's increment | FACT: HWREF Fig 6-17 note 3 (PDF 182) |
| Reset / pause | 0x0000 and running / keeps running | 0x000000 and running / keeps running | FACT: HWREF Table 5-9 (PDF 102); Table 6-23 (PDF 220) |
| Alternate timer | — | 16 bits, CAM slot #30, read/write/clear only in manual-load mode. Clock: every 32 states (LSU bit 7 = 0, reset) or HSI2 edges (LSU bit 7 = 1, rising or both per the edge/mode register). Reset: HSI3 (LSU bit 6), HSO command 0x11, slot clear, or writing 0. Reset wins over a clock in the same 32-state window. Overflow 0xFFFF → 0x0000 sets I/O pending bit 7, vector 0x203E | FACT: HWREF 6-5.9.5 (PDF 178-179), Table 6-13; pin assignment CONFLICT C3 resolved to HSI2 clock, HSI3 reset |
| 8065 event counters | — | CAM slots #26-#29 as 16-bit up-counters #1-#4 when write-reserved, counting HSI4-HSI7 edges (rising or both); started/stopped by HSO commands 0x12-0x15; one count per 32 states max; no overflow flag; read/write/clear in manual-load mode | FACT: HWREF 6-5.9.3 (PDF 177), Table 6-12 (PDF 169); pins CONFLICT C17 resolved to HSI4-7 |
| 8063 (for reference) | — | 16-bit timer with an overflow interrupt (I/O pending bit 6); a 0x0006 read does not block interrupts | FACT: HWREF 6-15.6 (PDF 243) |

### 2.2 HSO (high-speed output)

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Pins | 10, HSO0-HSO9 (40-pin part: HSO5-9) | 10, HSO0-HSO9; HSOA-HSOF only in I/O expander mode via an external serial-to-parallel register | FACT: HWREF Table 5-1 (PDF 63); Table 6-3 (PDF 142), 6-5.9.6 (PDF 179) |
| Command store | CAM of 12 × 24 bits + a 24-bit holding buffer | CAM of 32 × 24 bits: #0-#25 standard, #26-#29 standard or event counters, #30 alternate timer, #31 master timer low word; **30 command slots** (#0-#29); + holding buffer | FACT: HWREF 5-3.8 (PDF 82-83); 6-5.9.2 (PDF 173), Table 6-12. PDF 166 says "29 General Purpose Time-Slots": CONFLICT, 30 by three statements |
| Entry | 8-bit command + 16-bit time tag | same | FACT: HWREF Fig 5-14 (PDF 83); Fig 6-11 (PDF 167) |
| Command byte | b3-b0 channel (0-9 pins, A-E no pin, F = interrupt #2); b4 S level; b5 T interrupt #1; b7-b6 not stored | b4-b0 channel (0x00-0x09 pins, 0x0A-0x0F expander pins, 0x10 timed A/D start, 0x11 alt timer reset, 0x12-0x15 counters #1-#4, 0x16-0x1F interrupt only); b5 S/R; b6 timer select (1 = alternate); b7 T | FACT: HWREF Fig 5-14, 5-3.8.1 (PDF 83-84); Table 6-11, Fig 6-11 (PDF 167) |
| Registers | time 0x000E-0x000F (word write), then command 0x000D (byte write) | same, plus slot select 0x1F, last slot used 0x1E, used slot count 0x1B, time/count read 0x1C-0x1D, output state 0x18-0x19 | FACT: HWREF Table 5-2; Table 6-5 (PDF 147) |
| Write sequence | time first, then command; the command write starts the transfer; bracket ISR writers with DI/EI | same; a command write with no new time reuses the old time | FACT: HWREF 5-3.8.2 (PDF 84); 6-5.9.2.2 (PDF 174-175) |
| Buffer to store | next state if the stack is not full | ≤ 32 states, to the next empty unreserved slot the carousel reaches | FACT: SM 5-18 (PDF 250); HWREF 6-5.9.2.2 |
| Scan | one slot per state; 12 slots = one tick | one slot per state; 32 slots = one tick | FACT: HWREF 5-3.8.3 (PDF 85); 6-5.9.9 (PDF 180-181) |
| Match | equality of tag and timer; matched slot executes and is freed | equality with the selected timer; actions in the next state | FACT: same |
| When pins change | after all 12 slots are processed, so all events of one tick change together | HSO0-9 at the end of the expander period (starts/stops at slot #15); HSOA-F one state later | FACT: HWREF 5-3.8.3; Fig 6-17 note 2 (PDF 182), 6-5.12.2 (PDF 190) |
| Compare to pin | up to one tick | up to one tick | FACT: HWREF 5-3.8.4 (PDF 85); 6-5.9.9 (PDF 181) |
| Ford's scheduling rule | tag = wanted count − 1; command in the holding buffer ≥ 2 ticks before the event (in the CAM ≥ 1 tick) | same rule | FACT: same |
| Write-to-edge minimum | 2 ticks = 24 states | 2 ticks = 64 states + ≤ 32 states buffer-to-CAM | INFERENCE from the rule |
| Resolution | 12 states (Ford: "±1.0 µs" at 18 MHz; 5-2.5 "2.0 to 6.0 µs") | 32 states (Ford: "0 to +4.8" PDF 135, "±4.8" PDF 181 at 20 MHz) | FACT: HWREF PDF 65, 85; PDF 135, 164, 181, Table 1-2 |
| Minimum pulse | one tick | one tick | INFERENCE: pins update once per scan |
| Horizon | 65,536 ticks; a tag already passed waits a full wrap | 65,536 ticks of the low word | INFERENCE: equality compare on a 16-bit tag |
| Cancel a pin event | write the opposite event for the same tick | clear the slot (manual-load mode); no opposite-command rule given | FACT: HWREF 5-3.8.3 (PDF 85); 6-5.9.6 (PDF 179) |
| Cancel an interrupt | impossible once in the CAM | clear the slot | FACT: HWREF §5-9 (PDF 120), SM 5-34; 6-5.9.8 (PDF 180) |
| Interrupt from a command | one state after decode | one state after execution | FACT: HWREF 5-3.8.4; 6-5.9.8 |
| CAM full | IOS bit 0 stays 1; a further write overwrites the command waiting in the holding buffer | IOS bit 0 = all slots full (reserved count as full); the buffered command waits for a free unreserved slot; rewriting the buffer overwrites it | FACT: HWREF 5-3.8.2-3, Table 5-8 (PDF 99); Table 6-21 (PDF 215), 6-5.9.2.2-3 |
| Pin edges | 200 ns max at 60 pF (AC table, 15 MHz) | 120 ns at 60 pF | FACT: HWREF PDF 122; 6-5.9.6 (PDF 179) |
| Reset | holding buffer cleared, pins low; CAM "indeterminate" (Table 5-9) vs "cleared" (5-3.8.6): CONFLICT C8 | all empty, auto-load mode, slot select/LSU/state cleared, pins low; used slot count 0x1E (0x5E after a watchdog reset). LSU: the P3M module reads 0x00 before any HSO write, the VILE module 0x1F in every sample (CONFLICT C29) | FACT: HWREF Table 6-23 (PDF 220), 6-5.9.1.3 (PDF 170), Pocket B3; C2 resolved; module logs (C29) |
| Pause | runs | runs | FACT |

### 2.3 HSI (high-speed input)

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Pins | 8, HSI0-HSI7 (40-pin part: HSI0-2) | 8, each with a weak pull-up | FACT: HWREF Table 5-1 (PDF 63); Table 6-3 (PDF 142) |
| Edge | any transition on an enabled pin | per pin, rising-only or either edge, register 0x001A (indeterminate after reset). Bit polarity CONFLICT C23 (lean pocket guide: 1 = rising) | FACT: HWREF 5-3.7 (PDF 78); 6-5.8.1 (PDF 159-160); Pocket B4 (hr_07) |
| Enable mask | 0x000C, bit n = HSIn; reset 0 | same | FACT: HWREF 5-3.7.1 (PDF 79); 6-5.8.1 |
| FIFO | 11 × 24 bits + holding registers = **12 events** before loss; further loads ignored | 15 × 24 bits + holding registers | FACT: HWREF 5-3.7, 5-3.7.3, 5-3.7.5 (PDF 78-81); 6-5.8, 6-5.8.2 (PDF 159-161) |
| Entry | pin byte + 16-bit timer tag | same; a masked pin stores 0, an either-edge pin its level, a rising-edge pin 1 only if it rose in the window | FACT: HWREF 5-3.7.3 (PDF 80); 6-5.8.2, Table 6-9 |
| Tag | 1 or 2 ticks after the edge (Fig 5-12: n+2 worst case) | low 16 bits of the timer, 1 or 2 ticks late (Fig 6-9) | FACT: HWREF 5-3.7.2 (PDF 80); PDF 160-161 |
| Shortest pulse | 2 states | 32 states | FACT: HWREF PDF 80; 6-5.8.7 (PDF 163) |
| Capture spacing | one event per 16 states | one per 32 states (sampled at the end of a 32-state window) | FACT: same |
| Resolution | tag 1-2 ticks late ("+2.0 to +4.0 µs" at 18 MHz) | 32 states; Ford's "+1.8 to +3.6 µs" at 20 MHz is 12-state arithmetic (CONFLICT C15) | FACT: HWREF PDF 80; PDF 163 |
| Edge to "data available", FIFO empty | 42-58 states | 38-70 states | FACT: HWREF 5-3.7.5 (PDF 81); 6-5.8.5 (PDF 162) |
| FIFO to holding, worst | 24 states (HWREF) vs 12 (SM): CONFLICT C9, use 24 | 32 states | FACT: HWREF PDF 81; SM 5-14 (PDF 246); HWREF PDF 162 |
| After a data read, next entry | 2 states | 2 states | FACT: same |
| Shortest spacing of port reads | 12 states | 38 states | FACT: same |
| Sample register 0x000B delay | 2-16 states | 6-38 states | FACT: same |
| Unload | read time 0x0E first, then data 0x0D; the data read pops; nothing moves in until both are read; bracket readers with DI/EI; CLRB 0x0D reads and loses an entry | same. A data read alone pops the entry: every 8065 boot flush reads 0x0D alone in a loop while IOS b2 is set (P3M 8:218D-2194, NGIC9 8:216D-2174) and relies on it. Whether the next entry then moves in without a time read is UNKNOWN (§12.1) | FACT: HWREF 5-3.7.4 (PDF 81), 6-5.8.4 (PDF 162); SM 5-14, 3-49. 8065 boot flush: FACT (bytes); that a lone data read pops: INFERENCE, the loop ends only if it does ([`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §g.2 #2, §f H8; P3M-52, P3M-87, NGICA2Z-80) |
| Overflow status (IOS bit 1) | set at ≥ 8 items (≤ 3 free of 11), clear at ≤ 7 | set at ≤ 3 free of 15 (≥ 12 items) | FACT: HWREF Table 5-8 (PDF 99); Table 6-21 (PDF 215) |
| Half-full interrupt | none | ≥ 8 items, I/O pending bit 0, vector 0x2030 | FACT: HWREF 6-5.8.3 (PDF 161), Table 6-20 |
| Pin input | ≥ 200 mV hysteresis, 60 pF | ≥ 150 mV hysteresis, 7 pF | FACT: HWREF 5-3.7.2; 6-5.8.7 |
| Prescale / divide-by | none | none | FACT: no such mode in HWREF ch. 5 or 6 |
| Reset | FIFO, mask, holding, IOS b1-b2 cleared; pending bits 3/6/7 may be set | FIFO, mask, IOS b1-b2 cleared; edge/mode and holding registers indeterminate (pocket: ^00/^0000, C25) | FACT: HWREF 5-3.7.7 (PDF 81); 6-5.8.9 (PDF 163) |
| Pause | keeps capturing | keeps capturing until full | FACT |

### 2.4 LSO (low-speed outputs)

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Address | 0x0002, byte read/write; read returns the latch | 0x0002, any byte reference | FACT: HWREF 5-3.9.1 (PDF 86); 6-5.10 (PDF 183) |
| Write timing | outputs switch "without any delay" when written; no extra latch stage | same | FACT: same |
| Pins | LSO0-5 = 24-19, LSO6/7 = 18/17 (40-pin part: LSO6, LSO7) | LSO0-7 = 24-17. Expander mode: LSO0/1/2 = SCLK/SLTCH/HSSO. Memory expansion: LSO4-7 = BS0-BS3 (writes stored but not on the pins) | FACT: HWREF Table 5-1; Fig 6-18 (PDF 183), Table 6-4 |
| Reset | 0x00 | **0x80** (LSO7 = BS3 high, bank 8) | FACT: HWREF Table 5-9; Table 6-23 |
| Edges | "< 10 µs" at 60 pF (prose) and 200 ns max (AC table): both limits (C12) | < 1 µs at 60 pF; BS/SCLK/SLTCH/HSSO < 50 ns at 90 pF | FACT: HWREF PDF 86, 122; PDF 184, 201 |
| Fastest software change | LSO6: a pulse of about 3 µs around every watchdog kick in A9L, ANY1, X1L and DC (`xorb R2,40` before and after `incb R5`); every other LSO bit, BIDI and 0x092F: once per 1 ms tick, with intervals of 0.87-0.99 ms after a slipped tick (§8.1) | P3M: LSO (0x02) and expander LSSO A (0x15) written once per tick ISR (8:42c5, 8:42c8), i.e. once per 188 ticks + entry latency ≈ 1.0 ms at 18 MHz | FACT (runs; listings); P3M rate INFERENCE (the 8065 interrupt controller is not modelled, so no run) |

### 2.5 Bidirectional port (BIDI) and 8065 I/O expander

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Address | 0x0003, byte; bits 0-1 = I/O-0, I/O-1; bits 2-7 read 1 | 0x0003; bits 2-6 read 1, bit 7 reads 0 in IDDQ test mode | FACT: HWREF Fig 5-17 (PDF 88); Fig 6-19 (PDF 184-185) |
| Pins | 68-lead 26, 25 | 26, 25; in expander mode LSSI/LSSO and the port does nothing | FACT: same |
| Direction | quasi-bidirectional: write 1 to use as input | same | FACT: same |
| Write to pin | via a master latch at the start of the next timer count: ≤ 12 states | 6-5.11: ≤ 12 states; §6-12: wait 32 states, updates at the start of a 32-state count: CONFLICT C7 (lean 32) | FACT: HWREF 5-3.9.2 (PDF 88), §5-9 (PDF 120); PDF 184, 238 |
| Write then read | ≥ 12 states ("e.g., 3 NOPs") | 12 or 32 ("e.g., 8 NOPs") | FACT: same |
| Read | not latched; the pin level now; both bits written together | same | FACT |
| Strong pull-up on 0 → 1 | momentary | one state | FACT: HWREF PDF 87; PDF 184 |
| Edges | < 200 ns at 60 pF, one TTL load | < 120 ns at 60 pF | FACT: same |
| Reset | output mode, low (Table 5-9: 111111XX) | **input mode** | FACT: HWREF Table 5-9; Table 6-23 |
| 8065 expander | — | SCLK = φ2 = f/3; SLTCH low once per 32 states; one bit per state each way; LSSI (read) / LSSO (write) A-D at 0x15, 0x17, 0x19, 0x1D (byte only); each pair serviced once per 32 states; an unread LSSI value is overwritten after 32 states, an LSSO not rewritten is resent; LSSI valid 32 states after reset; LSSO resets to 0 | FACT: HWREF 6-5.12 (PDF 186-193) |
| Expander interface at 20 MHz (ns, min-max) | — | SCLK period 150; SCLK low 90-110; SCLK↓ to SLTCH↓ 0-20; SLTCH low 45-55; LSSI setup 0-20, hold 0-20; LSSO change after SCLK 90-110, held 140-160; HSSO change after SCLK 0-20, held 140-160; data change on SCLK↑, sampled on SCLK↓ | FACT: HWREF Table 6-15 (PDF 193, image) |
| Off-chip ports | 81C61/81C62 5-bit quasi-bidirectional port at nn2F (0x092F mask A): write 1 then wait ≥ 400 ns before use as input; writes reach the pins ≤ 210 ns after the STB falling edge; MB5-7 read 1. 8762/8763/87C66 5-bit read-only ROM port (RP0-4) at 0x0930-0x0931, data about 25 ns after entering read mode | same chips on 8065 boards | FACT: HWREF 14-4.11, 14-5.2, 14-5.5 (PDF 316, 322-323); 10-5, 10-8, 10-9 (PDF 277-278) |

### 2.6 A/D converter

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Channels | 13 (A0-A12; 40-pin: A7-A12); codes 13-15 read AVss | 16 (A0-A15) | FACT: HWREF 5-3.10, Fig 5-19 (PDF 89-90); 6-5.14 (PDF 202) |
| Type | 8-bit ladder + capacitive interpolation of 2 LSBs; **no sample-and-hold** (input must hold within ±0.05 %) | 10-bit ratiometric with sample-and-hold | FACT: HWREF PDF 89, 92; PDF 202-203 |
| Start | write channel to 0x0004; IOS b3 clears 2 states later; a second write aborts and restarts | immediate: write 0x0004 (IOS b3); timed: write channel to 0x0007, then HSO command 0x10, conversion starts one state after it executes (IOS b6); arbitration §5.2 | FACT: HWREF 5-3.10.1 (PDF 90), Table 5-8; 6-5.14.1 (PDF 204), 6-5.9.7 (PDF 179), Table 6-17 (PDF 205) |
| Conversion | 176 states (2 + 20 × 8 + 8 = 170 in Ford's breakdown; 176 tabulated three times) | 174 states = 1 + 3 + 38 sample + 132 hold-and-convert | FACT: HWREF 5-3.10.1-2 (PDF 90-91), Table 5-4; Fig 6-31 (PDF 207), 6-13 (PDF 240). The 8065 "8.7 µs" in Table 1-2 is CONFLICT C20, resolved: 174 crystal periods entered in the wrong unit |
| Result | 0x0004: b7-b6 result bits 1-0, b5-b4 0, b3-b0 channel; 0x0005: bits 9-2. **Byte reads only** (a word read gives 0xFF high) | immediate 0x0004/0x0005; timed 0x0007/0x000F; same layout and rule | FACT: HWREF Fig 5-19, 5-3.10.3; Fig 6-30, 6-5.14.4 (PDF 203-204) |
| Done / interrupt | IOS b3; priority 2, vector 0x2014 | immediate: IOS b3, priority 21, 0x203A; timed: IOS b6, priority 22, 0x203C; HSO 0x10 start can interrupt (priority 24, 0x2040) | FACT: HWREF Table 5-7; Table 6-20 |
| Scale | 1024 × AVin / AVref; 4.88 mV per count at 5 V | same | FACT: HWREF PDF 91-92; PDF 206-207 |
| Accuracy | ± 4 counts at 12 MHz, ± 2 at 15 MHz (zero source impedance) | ± 2 counts | FACT: HWREF PDF 92, 122; PDF 207, 240 |
| Source impedance | 5 kΩ max; input > 10 MΩ | 5 kΩ max (500 Ω typ.); input > 5 MΩ | FACT: same |
| Reset / pause | idle, registers indeterminate / a conversion in progress finishes | same; IOS b3 and b6 set / in-progress and pending conversions finish | FACT: HWREF PDF 92, 102; PDF 206, 220 |
| 8063 | — | algorithmic converter, 171 states; one command register with a start-mode bit 4 | FACT: HWREF 6-15.8 (PDF 244-246) |

### 2.7 Interrupts

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Sources | 8, two levels (bit n = priority n): 7 HSI0, 6 HSI1, 5 HSO #1 (high); 4 INT pin, 3 HSI data available, 2 A/D, 1 timer overflow, 0 HSO #2 (low) | 40, one level, 0 highest; vector = 0x2010 + 2 × priority in the current program bank (table §6.1) | FACT: HWREF Table 5-6, 5-7 (PDF 93, 95); Table 6-19, 6-20 (PDF 208-209). 8065 bit order CONFLICT C1, resolved by Table 6-20 and P3M |
| Mask / pending | 0x0008 / 0x0009, byte only | HSO #1 0x10 / 0x12 and HSO #2 0x14 / 0x16 (word only); I/O 0x08 / 0x09 (byte only) | FACT: same |
| Polled | at the start of each opcode fetch; serviced after that instruction | same, but none during DI, EI, POPP, PUSHP, RET, RETEI, ROMBANK, the instruction after each, SIGND/ALT and their target, CALL/SCALL after ROMBANK, and the instruction after a timer low-word read. Exception for EI: the interrupt is taken after the instruction that follows EI (EI latency row), not after the one after that. RZASA's dispatcher window 8:304E `ei`, 8:304F `nop`, 8:3050 `di` (bytes FB FF FA) is the only way in for p31-33 (p34 is unmasked in the same window but never armed) and works only on this reading | FACT: HWREF 5-5.6 (PDF 115); 6-5.15.1 (PDF 212); SM 3-170 (PDF 212). RZASA window bytes: FACT; the EI reading: INFERENCE, from the window ([`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §a, §g.2 #3, §f H10; RZASA-33, RZASA-76) |
| Entry (`F7`) | **21 states with the stack on-chip, 23 off-chip** | same table; SM gives the 8065 `F7` as 23 states | FACT: Pocket C10 (hr_15); HWREF Table 5-12 (PDF 114), Table 6-26 (PDF 234); SM PDF 462. C13 resolved |
| Entry action | PC pushed; IOS b4 (in service) and b5 (level) saved and set; pending bit cleared; **PSW.I unchanged** | PC pushed on SP 0x0020; PSW.I cleared | FACT: HWREF 5-3.11.1 (PDF 97); 6-5.15.1. 8061 PSW.I: INFERENCE (strong) from SM 5-11, against HWREF Table 5-3 (C16) |
| Return | RETI: restores b4, clears b5; **does not set I**; 12 states (16 with an external stack); one instruction runs before the next interrupt | RETEI = RET + EI; one instruction runs before the next interrupt | FACT: SM 3-123 (PDF 165), SM PDF 26; HWREF PDF 97; PDF 213 |
| Nesting | high level interrupts low level; same level waits and one base instruction runs between same-level ISRs | none by hardware; software nests by masking and EI | FACT: HWREF Fig 5-21 (PDF 96); PDF 213 |
| PSW save | not by hardware (PUSHP/POPP); POPP needs DI first on the 8061 | not by hardware; no DI needed before POPP | FACT: HWREF PDF 72, 97; PDF 156, 212; SM 5-11 |
| EI latency | SM 3-67: "interrupt service is not enabled until after the execution of the 1st instruction following the EI instruction. Hence, interrupts are not serviced until the 2nd instruction following the EI". On the polling rule above (request seen at the start of an instruction, serviced when it completes), the first interrupt is taken **after the 2nd instruction** following EI | SM: "ensures interrupt service during the execution of the 1st instruction immediately following the EI": taken after the 1st instruction | FACT: SM 3-67 (PDF 109) quoted. The reading is INFERENCE (strong): HWREF 6-5.15.1 (PDF 212) uses "not serviced during the execution of" an instruction for "not taken when it completes". The emulator (holdoff 3, cpu.rs:631) agrees (§9.2 D5, withdrawn) |
| DI latency | before step D: one instruction after DI can still be interrupted (use DI; NOP) | immediate | FACT: SM 3-60 (PDF 102), 5-34 |
| Mask writes | with interrupts disabled (DI then NOP, or DI two instructions earlier), or an HSI0/HSI1/INT rising edge corrupts the next RET/RETI | no restriction stated | FACT: HWREF PDF 94-95, §5-9; SM 5-34 |
| Pending writes | possible; a read-modify-write can lose an arriving interrupt | any read/write "without losing any incoming interrupts" | FACT: HWREF PDF 95; PDF 210 |
| INT pin | rising edge, held high ≥ 2 states; request 2 states after detection | rising edge, interrupt 2 states later; pull-up | FACT: HWREF Table 5-1, 5-6; Table 6-3, 6-19 |
| Worst latency, one source, nothing higher | ≈ 2 + 42 (NORM) + 23 = 67 states = 13.4 µs at 15 MHz; HSI data available ≈ 123 states = 24.6 µs | ≈ 2 + 42 + 42 + 23 = 109 states = 21.8 µs at 15 MHz, 16.4 µs at 20 MHz | INFERENCE (arithmetic, §6.3) |
| Reset / pause | I cleared; mask and pending indeterminate / latched, service suspended | same | FACT: HWREF PDF 97, 102; PDF 213, 220 |

### 2.8 Watchdog

| Item | 8061 | 8065 | Label and source |
|---|---|---|---|
| Counter | 4 bits, clocked every 256 ticks (timer bit 7 → 8); expires on F → 0 | same mechanism on the 32-state tick | FACT: HWREF 5-3.13 (PDF 99); 6-5.17, Fig 6-34 (PDF 216) |
| Period | 46,080-49,152 states (15 or 16 clocks of 3,072 states: the first can be partial) | 122,880-131,072 states (8,192 states per clock) | FACT: HWREF Table 5-4 notes 4-5; Table 6-8 notes 4-5. Arithmetic INFERENCE |
| Service | "reference" 0x0005 once per period, any mode, no maximum rate. Ford's examples all write it (CLRB, INCB, LDB 0,5, DJNZ 5). Whether a read services it: CONFLICT C26 | byte reference to 0x0005 (read or write) | FACT: HWREF PDF 100, Table 5-2, SM 5-7, 5-35 (PDF 267); PDF 217 |
| Disable | none | off after power-up, external reset and watchdog reset until the first write to 0x0005 | FACT: HWREF 6-5.17.1 (PDF 217); SM 2-10 |
| Reset output | drives RESET low 2 states | same | FACT: HWREF PDF 62, 100; PDF 216 |
| Reset cause | not visible | 0x001B bit 6 = 1 after a watchdog reset (cleared by reading 0x1B; kept on KAVDD) | FACT: HWREF 6-5.17.3 (PDF 217), Table 6-14 |
| Forced reset | — | load 0x00FF into the timer low word 16 times: about 80 µs at 20 MHz | FACT: HWREF 6-5.17.2 |
| Reset sequence | 5 states (HWREF) vs 12 external / 14 watchdog (pocket): CONFLICT C22 | 12 states (HWREF) vs 12 / 14 | FACT: HWREF 5-4.1 (PDF 101), 6-7.1 (PDF 219); Pocket C10 |
| Pause | cleared and stopped | cleared and stopped | FACT |
| Board-level watchdog | LSO6 (A9L "CPU_OK") retriggers a board monostable; LOS takes over if it stops. Pulsed around each kick in A9L (26FB/2703, 3151/3158), ANY1 (4C84/4C8C), X1L (4009/4011) and DC (275F/2767, 3086/308D), and in the start-up RAM test of each (A9L 83AA, ANY1 43ED, X1L 387D, DC 85AA). ZA0, DZA1 and ANTI never toggle LSO6 at a kick; they rewrite the DUCE HLOS count instead | DUCE HLOS count (§2.10): P3M, CCAQA (0x29AB = 10,667 on A4X2, 0x29B5 on VML0), CDAN4 and CDAN6 (0x29AB), CQAB1 (0x29AB), RZASA, NGIC9 write it (§1.3.1) | FACT: Cloud PDF 25; A9L listing header; listings (sites); runs. CCAQA, CDAN6, CQAB1: [`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §g.2 #4; CCAQA-76, CCAQA-81, CDAN6-83, CQAB1-72 |

### 2.9 CART / DCL (81C62, 81C65)

| Item | Value | Label and source |
|---|---|---|
| Clock | own 4.9152 MHz crystal; does not scale with the CPU crystal | FACT: HWREF §16-3.2.3 (PDF 356) |
| Baud | 2400 / 4800 / 9600 / 19200 by CCR (nn29) bits 1-0; each bit is 16 bit-cycle clocks; received bits majority-sampled at cycles 5, 7, 9 | FACT: HWREF Table 16-4 (PDF 357) |
| Slot | 24 bit times: dead bit, idle bit, two 10-bit UART bytes (start, 8 data LSB first, stop; slot bits 3-12 and 13-22), idle bits 23-24 | FACT: HWREF ch. 16 slot description and Fig 16-3 (PDF 350-351) |
| UART mode character | 11 bits: start, 8 data, 2 stop (not used inside CART slots) | FACT: HWREF ch. 16 features list and UART-mode description (PDF 347-348) |
| Frame | idle slot (24 bits held low) + sync slot + FLR information-word slots: (2 + FLR) × 24 bit times; FLR resets to 0x0F (17 slots); 81C62 part N7500020FSC111 has FLR bit 3 fixed at 1 | FACT: HWREF PDF 350-351, 357; formula as in [`dcl-research/cart-register-map.md`](../06-diagnostics/dcl-research/cart-register-map.md) §14 |
| Times | bit 416.7 / 208.3 / 104.2 / 52.1 µs; slot 10.00 / 5.00 / 2.50 / 1.25 ms; full 17-slot frame 170 / 85 / 42.5 / 21.25 ms at 2400 / 4800 / 9600 / 19200 | INFERENCE (arithmetic) |
| INT output | a pulse of about 800-1000 ns (4-5 CART crystal cycles) at the start of each frame when CCR bit 4 is set; in UART mode on receive-full / transmit-empty | FACT: HWREF §16-3.2.12 (PDF 362) |
| INT into the 8061 | 800 ns is 3.2 / 4.0 / 4.8 states at 12 / 15 / 18 MHz, all ≥ the 2-state minimum, so each pulse is one valid rising edge on the external interrupt (vector 0x2018) | FACT (HWREF 16-16 and Table 5-6) / INFERENCE (arithmetic) |
| Strategy use | serviced from the 8061 external interrupt (vector 0x2018) in ANY1, X1L and ZA0, measured; DC has the code but its calibration disables the CART (byte 0x95C6 = 0); DZA1 starts in CART mode at 2400 baud (not run) | FACT: runs `sw-ANY1_idle_dcl` (EXT_INT 711 entries, 11.0/11.25/11.5 ms), `sw-X1L_idle_dcl`, `sw-ZA0_idle_dcl`; cart-register-map.md §2, §10; dcl-by-strategy.md |
| Frames measured | ANY1, X1L: 19200 baud, FLR 7 → 11.25 ms; ZA0: 9600, FLR 7 → 22.5 ms; X1L FLR 2 handshake phase 5.00 ms | FACT: runs `sw-ANY1_idle_dcl`, `sw-X1L_idle_dcl`, `sw-ZA0_idle_dcl`; `research/06-diagnostics/dcl-research/runs/carthost-X1L.txt` |

### 2.10 DUCE / HLOS / VFS (81C65, 81C66)

| Item | Value | Label and source |
|---|---|---|
| Time base | DUCE state = 3 / f_EOSC; one DUCE cycle = 18 DUCE states | FACT: HWREF ch. 17, Table 17-3 (PDF 408) |
| Duty-cycle outputs | DCO0-DCO7; period and width holding registers (DCO0 period 0xnn40, width 0xnn42); working copies decremented once per DUCE cycle; width 0 → 0, 0 < width < period + 1 → pulse, width ≥ period + 1 → 1 | FACT: HWREF PDF 412-422 |
| Limits | minimum output high or low 18 states; minimum PWM period 36 states; DRAM accesses ≥ 20 states apart | FACT: same |
| HLOS count | slot #17 (0xnn61), decremented once per DUCE cycle; zero → HLOS (limp) mode; 0x0001 (18 states) to 0xFFFF (1,179,630 states); a write while zero is ignored | FACT: HWREF 17-3.7.1-2 (PDF 412-413) |
| Key lock | the "Locked" registers take a write only straight after 0xED to the first key (0xnn62) and 0xCB to the second (0xnn6E), either order, byte writes; any other access in the DUCE window re-locks; nn = 09 (mask "A"), 0F ("D") | FACT: HWREF 17-3.7.1, Fig 17-8 (PDF 412) |
| HLOS INJ PW | retriggerable pulse from a PIP rising edge, sampled once per DUCE cycle; latency 9-27 states (pin table 9-26, C19); PIP ≥ 18 states high and low | FACT: HWREF PDF 402, 422 |
| VFS | VFSCLK = f_EOSC / 432 (144 states); one VFS cycle = 8 clocks = 1,152 states | FACT: HWREF ch. 17 |

| EOSC | DUCE state | DUCE cycle | HLOS max timeout | min PWM period | VFSCLK | VFS cycle |
|---|---|---|---|---|---|---|
| 15 MHz | 200 ns | 3.6 µs | 235.9 ms | 7.2 µs | 34.72 kHz | 230.4 µs |
| 18 MHz | 166.7 ns | 3.0 µs | 196.6 ms (FACT, HWREF p. 17-25) | 6.0 µs | 41.67 kHz | 192.0 µs |
| 20 MHz | 150 ns | 2.7 µs | 176.9 ms | 5.4 µs | 46.30 kHz | 172.8 µs |

INFERENCE (arithmetic) except where marked. Strategy use: ZA0, ANTI write HLOS count 0x15B3 and
DZA1 0x1A0A every second 1 ms tick, behind the keys (§8.2). EBC (81C66) registers and timing are
UNKNOWN: HWREF chapter 18 and SM chapter 9 are "To Be Supplied" / "currently unavailable" (§12.1).

### 2.11 I/O status register (0x000A)

| Bit | 8061 (b4, b5 writable, "not recommended") | 8065 (b4 writable) |
|---|---|---|
| 0 | HSO holding buffer and/or CAM full (40-pin step "D": buffer only) | HSO CAM full (reserved count as full) or holding buffer full |
| 1 | HSI FIFO ≥ 8 of 11 | HSI FIFO ≤ 3 free of 15 |
| 2 | HSI data available | HSI data available |
| 3 | A/D idle (cleared 2 states after a start) | immediate A/D done |
| 4 | servicing an interrupt | memory expansion enable (R/W) |
| 5 | level in service (1 = high) | HSO time/count read register full (HWREF); reads 1 at idle and after a 0x1C read on two modules (C24) |
| 6 | reads 1 | timed A/D done |
| 7 | reads 1 | HSO holding buffer full |
| Reset | **0xC8** | HWREF prints 0x48, the pocket guide ^68 (CONFLICT C24). Observed on two real modules: **0x68** at idle, with b5 = 1 in every sample although the time/count register reads 0x0000 and is word-read on every pass (C24) |
| Source | FACT: HWREF Fig 5-22, Table 5-8 (PDF 98-99), Table 5-9 | FACT: HWREF Fig 6-33, Table 6-21 (PDF 214-215), Table 6-23; Pocket B3 (hr_06); module logs (§10, C24) |

### 2.12 Reset and pause, port by port

| | 8061 (HWREF Table 5-9, PDF 102) | 8065 (HWREF Table 6-23, PDF 220) |
|---|---|---|
| PSW / PC | 0x7F00 / 0x2000 | 0x6000 (bank 8, RAM bank 0) / 0x2000 in bank 8 |
| Reset sequence | 5 states (pocket 12/14, C22) | 12 states (pocket 12/14, C22) |
| RESET low after the oscillator is stable | ≥ 2.33 states (7 crystal periods) | same |
| Timer / watchdog | 0 / 0 | 0 / 0, disabled until first write |
| LSO / BIDI | 0x00 / output, low | 0x80 / input |
| HSI | mask 0, FIFO and holding cleared | mask 0, FIFO empty, edge/mode indeterminate |
| HSO | holding cleared, CAM indeterminate (C8), pins low | all empty; used slot count 0x1E (0x5E after a watchdog reset), pins low; LSU 0x00 (the VILE module reads 0x1F: C29) |
| A/D | idle, registers indeterminate | idle, registers indeterminate |
| Interrupt mask / pending | not cleared | not cleared (pocket: I/O mask ^00, C25) |
| I/O status | 0xC8 | HWREF Table 6-23 0x48 against pocket ^68 (C24); both modules read 0x68 from the first logged pass |
| Pause | entered after the current instruction; MBus tri-stated, STB/DI/IT high; PC frozen; watchdog cleared and stopped; HSI, HSO, LSO, BIDI, interrupt latching and timers run; A/D finishes; resume 1-4 states after PAUSE rises | same, entered after the next instruction for the non-interruptible list; resume 1-5 states |

All FACT (HWREF 5-4.1-5-4.2, PDF 101-103; 6-7.1-6-7.2, PDF 219-221) unless marked.

---

## 3. HSO detail

### 3.1 8061 command byte

FACT (HWREF Fig 5-14, PDF 83; 5-3.8.1, PDF 83-84; SM Fig 5-9, PDF 249):

| Bits | Meaning |
|---|---|
| b3-b0 | channel: 0x0-0x9 = HSO0-HSO9; 0xA-0xE = no pin (interrupt #1 only, and whether without T is CONFLICT C11); 0xF = output interrupt #2 |
| b4 | S: 1 = pin high, 0 = pin low |
| b5 | T: raise output interrupt #1 (vector 0x201A) when the command executes |
| b7-b6 | not stored |

- Command 0x2F raises both interrupts (FACT, 5-3.8.1).
- Interrupt #2 (vector 0x2010) belongs to the Ford calibration console; Ford says not to use it when
  the console is fitted (FACT, Table 5-6, PDF 93). A9L uses channel F for its own 5 ms software
  interrupt, armed only while `LastSWtime ≠ 0`, which no run starts (FACT, A9L 2751-2770,
  27A6-27BF; runs).
- A9L's 1 ms tick is command 0x2A (channel A, T set): `25bd: ad3w Re,R6,1a1; 25c2: ldb Rd,2a`
  (FACT, A9L). rom-demand §1 quotes the operand as `R54`; the listing has `R6` (the timer).

### 3.2 8065 command byte

FACT (HWREF Table 6-11 and Fig 6-11, PDF 167):

| Bits | Meaning |
|---|---|
| b4-b0 | 0x00-0x09 HSO0-9; 0x0A-0x0F HSOA-F (expander); 0x10 start timed A/D; 0x11 reset alternate timer; 0x12-0x15 event counter #1-#4; 0x16-0x1F unassigned (interrupt only) |
| b5 | S/R: pin high or counter start (1); pin low or counter stop (0) |
| b6 | A: 1 = compare with the alternate timer, 0 = master timer |
| b7 | T: raise the matching HSO interrupt (codes 0x00-0x1F → priorities 0-15 and 24-39) |

Whether T works on codes 0x10-0x15 is CONFLICT C4 (lean yes).

### 3.3 8065 manual-load mode

FACT (HWREF 6-5.9.2.3-4, PDF 175-177; Table 6-12, PDF 169):
- Select it with slot-select (0x1F) bit 6 = 1, bit 7 = 0. Load time and command, then write slot
  select with bit 7 = 1 and the slot number in b4-b0; the write lands when the carousel reaches it.
- **Read a slot:** bit 6 = 1, bit 7 = 0, slot in b4-b0; the tag (or count, or timer value) is in
  0x1C-0x1D within 32 states and IOS b5 sets. The command byte cannot be read.
- **Clear a slot:** bit 5 = 1 (not slots #30, #31). A read and a clear can be combined (read first);
  a clear and a write cannot (the clear happens after the write).
- **Reserve a slot:** set used-slot-count (0x1B) bit 7, then write the slot. Only reset clears a
  reservation. Clear bit 7 afterwards or every later write reserves its slot.
- **Back to auto-load:** clear slot-select bit 5 and 0x1B bit 7, and wait for IOS b7 = 0; software
  cannot clear the holding buffer.
- **Which slot was used** in auto-load: LSU (0x1E) b4-b0 after IOS b7 clears; software can keep it
  to cancel the command later (6-5.9.1.3, PDF 170).
- Commands on the alternate timer that never match stay in the CAM and block their slots until
  cleared or reset (6-5.9.5).
- A slot being written or cleared by software is skipped for that pass; a read happens before
  processing (6-5.9.9, PDF 180).
- P3M reserves slots in manual-load mode at initialisation (FACT, `runs/p3m-hsi-listing.txt`,
  0x20C0-0x2100).

### 3.4 Strategy-side HSO limits (8061, measured)

| Quantity | Value | Label and source |
|---|---|---|
| A9L late threshold | events < 0x0C ticks (29 µs) away or late are sent as `Reftime + 0x0D` | FACT: A9L 23BD-2456 (Send_HSO_Cmd) |
| A9L "send now" window | < 0x446 ticks (2.625 ms) away: written to the CAM at time − 1 tick (241B); further away or CAM busy: queued (HSOQ list at 0x2C5, 5-byte entries) | FACT: A9L 241B, 23BD-2456 |
| A9L queue walk | every 1 ms tick; loads entries due within 0x446 ticks; "Bypass_time" when > 0x42 ticks (158 µs) remain | FACT: A9L 260C-26A1 |
| A9L CAM throttle | `HQcnt` (RCF) counts CAM entries per 614 µs slice (eight slices, 0x3B4-0x3BB); `HQcnt ≥ [TPtr+4]` queues the event; on IOS b0 HQcnt is forced to 0x0C | FACT: A9L |
| Leads at write | A9L injectors/SPOUT 650-1076 ticks (≤ 2.58 ms); tick 416-417 ticks; minimum lead forced to 12 ticks (`cmpw R84,c` @23e3-240b), 3 ticks at init (@211f) | FACT: runs `sw-A9L_*`; A9L |
| CAM occupancy | A9L 3 (idle) and 5 (6000 RPM) of 12; holding-register overwrites 0 in every run; ANY1 max 8 at 5000 RPM; DZA1 12 (full) only in the unstable 3000 RPM run | FACT: runs |
| Strategies that ran out of slots | Cloud reports strategies that add a software scheduler for that reason | FACT (Cloud, quoted in `02-processors/8061/technical-notes.md` §6.4); every strategy measured here has one (§8.1) |

---

## 4. HSI detail

### 4.1 Interrupt sources from the HSI block

| Source | 8061 | 8065 |
|---|---|---|
| HSI0 pin | priority 7 (high), vector 0x201E; not gated by the mask 0x0C | priority 18, vector 0x2034, I/O bit 2; edge per edge/mode register; raised 2 states after the edge |
| HSI1 pin | priority 6 (high), 0x201C | priority 20, 0x2038, I/O bit 4 |
| Data available | priority 3 (low), 0x2016 | priority 19, 0x2036, I/O bit 3 |
| FIFO 50 % full | — | priority 16, 0x2030, I/O bit 0 |
| Source | FACT: HWREF Table 5-6, 5-7 (PDF 93, 95), 5-3.7.6 | FACT: HWREF Table 6-19, 6-20 (PDF 208-209) |

8065 HSI pin secondary functions (FACT, HWREF Table 6-10, PDF 163): HSI0/HSI1 external interrupts;
HSI2 alternate-timer clock, HSI3 alternate-timer reset (C3); HSI4-HSI7 event counters. The mask
0x0C does not stop a secondary function.

**8061 HSI0/HSI1 interrupt edge** (CONFLICT C27): HWREF Table 5-6 (PDF 93) and SM Table 5-5 (PDF
259) say the interrupt is generated by "a transition, in either direction"; HWREF 5-3.11.1 (PDF 95)
says the controller's detector "detects the rising-edge of an interrupt input signal"; HWREF 5-38 /
SM 5-34 name "any low-to-high signal transition" on HSI0/HSI1 as the trigger for the mask-write
anomaly; Cloud says "a positive transition". Lean: either edge (the two tables that describe this
source by name; the 5-3.11.1 sentence describes the controller's generic request line: INFERENCE).
A9L does not decide it: its HSI0 ISR drains the FIFO, so falling-edge entries are read either way.
Effect measured: with rising-only, A9L's HSI0 rate halves (400/s at 6000 RPM) and each ISR drains
twice the entries; total load is unchanged (57 + 45 %) (FACT, runs `sw-A9L_load6000`,
`sw-A9L_load6000_rising`). Settles: a logic-analyser capture of PIP against the first fetch at
0x272B on a running module.

### 4.2 Strategy-side HSI service (8061, measured)

| Quantity | Value | Label and source |
|---|---|---|
| Service pattern (A9L form, all seven images except ANTI) | the HSI0 ISR switches to a stack at 0x72 and calls Read_hsi, which pops 0x0D and loops until IOS b2 = 0; Read_hsi is also called 3 times from the 1 ms ISR; the data-available interrupt is not used (bare `reti`) | FACT: A9L 272B-273B, 2533-25B8, 269C, 26A4, 26BB; same form at ANY1 48DC, X1L 3CAB, ZA0 5398, DZA1 4D7D, DC |
| ANTI | the HSI0 ISR only hands over to a deferred level; Read_hsi (5620) runs at INT_Mask 0x20 | FACT: listing 5616-5625 |
| FIFO + holding peak | 3-5 of 12 in every stable run; 0 lost | FACT: runs (§8.1) |
| Age at pop | ≤ 1.0-1.5 ms in stable runs (ZA0 idle A/C mix 2.88 ms) | FACT: runs |
| HSI0 entry latency | A9L max 1.18 ms idle, 1.92 ms at 6000 RPM (the HSO1 ISR in service; high does not nest in high) | FACT: runs |
| Worst-case margin, A9L | at 6000 RPM ≤ ~2.2 entries/ms (PIP 800, IDM 800, BP ~318, VSS ~260 edges/s); longest service gap 2.26 ms (ford) → 5-7 entries; silicon holds 12; margin lasts until the gap passes ~5 ms | INFERENCE (§8.2) |
| A9L tag correction | `ad2w R84,2` @2548: subtracts exactly the +2 worst-case tag offset | FACT: A9L |

---

## 5. A/D detail

### 5.1 The 8065 "8.7 µs vs 26.1 µs" CONFLICT (C20), resolved

- HWREF Table 1-2 (PDF 17, image) lists A/D time 29.3 µs (8061), 28.5 µs (8063), **8.7 µs** (8065).
- Chapter 6 gives **26.1 µs at 20 MHz** (PDF 136, 138) and **174 states** (Table 6-8, PDF 157;
  6-5.14 and Fig 6-31, PDF 202, 207; electrical table with 1 + 3 + 38 + 132, PDF 240). Pocket B3
  (hr_06): 174 states, 26.1 / 29.0 / 34.8 µs at 20 / 18 / 15 MHz. All FACT.
- 174 × 150 ns = 26.1 µs; 174 × one **crystal** period at 20 MHz (50 ns) = 8.7 µs; the other two
  cells of the row are state-based at 18 MHz (176 × 166.7 ns = 29.3, 171 × 166.7 = 28.5).
- **Resolution:** 174 machine states (FACT); the 8.7 µs entry is 174 crystal periods in the wrong
  unit (INFERENCE).

### 5.2 8065 immediate/timed arbitration

FACT (HWREF Table 6-17, PDF 205, image). WR4 = write to 0x0004; WR7 = write to 0x0007; TSTART =
HSO command 0x10 executing.

| Before | Event | Result |
|---|---|---|
| idle | WR4 | immediate conversion starts |
| idle | WR7 | timed channel stored; waits for TSTART (IOS b6 = 0) |
| immediate running | TSTART | immediate aborted; timed starts; immediate left pending and rerun after |
| immediate running | WR4 | immediate aborted and restarted on the new channel |
| immediate running | WR7 | immediate continues; timed waits |
| timed running | WR4 | timed continues; immediate pending, started when timed completes |
| timed running | TSTART | timed aborted and restarted |
| timed running | WR7 | timed aborted; new channel waits for the next TSTART |
| timed running + immediate pending | — | timed completes (timed EOC), then immediate starts |

Old results stay readable until the next conversion of that mode completes, but the channel field
already shows the new channel (FACT, 6-5.14.4).

### 5.3 Strategy-side A/D schedule (8061, measured)

| Strategy | MAF (ch6) | Other channels | Label and source |
|---|---|---|---|
| A9L | every 1 ms tick (33E1) + every PIP edge processed (27CA): 1065/s idle, 1558/s at 6000 | Read_AD task converts 0-12 and 15 once per background pass: 51/s idle, 11/s at 6000 | FACT: A9L 222E-2250; runs |
| ANY1 / X1L / ZA0 / DZA1 | tick + PIP edge (ANY1 497C/531C, X1L 3D4B/460C, ZA0 5460/5E87, DZA1 4E4D/5AE5) | once per pass (ANY1, ANTI: 1-4, 7-12, 15; ch 0 and 5 not converted); ZA0 ch7 also ~131/s | FACT: listings; runs |
| DC | once per pass (2396); **ch12 on every PIP edge** (93/s at 700 RPM; INFERENCE: the MAP input of this speed-density image) | once per pass | FACT: listing; runs |
| ANTI | every PIP edge (5FF8) only: 60/s at 900 RPM | once per pass | FACT: listing; runs |
| All | completion polled on IOS b3; the A/D interrupt vector is a bare `reti` and not enabled | — | FACT: listings |

---

## 6. Interrupt detail

### 6.1 8065 vector table

FACT (HWREF Table 6-19, PDF 208; Table 6-20, PDF 209, image):

| Priority | Source | Vector | Pending / mask |
|---|---|---|---|
| 0-9 | HSO codes 0x00-0x09 | 0x2010-0x2022 | HSO pending #1 0x0010 / mask #1 0x0012 (word only), bit = code |
| 10-15 | HSO 0x0A-0x0F | 0x2024-0x202E | same words, bits 10-15 |
| 16 | HSI FIFO 50 % full | 0x2030 | I/O pending 0x0009 / mask 0x0008 (byte only), bit 0 |
| 17 | external INT pin | 0x2032 | bit 1 |
| 18 | HSI0 pin | 0x2034 | bit 2 |
| 19 | HSI data available | 0x2036 | bit 3 |
| 20 | HSI1 pin | 0x2038 | bit 4 |
| 21 | immediate A/D done | 0x203A | bit 5 |
| 22 | timed A/D done | 0x203C | bit 6 |
| 23 | alternate timer overflow | 0x203E | bit 7 |
| 24-29 | HSO 0x10 A/D started, 0x11 alt timer reset, 0x12-0x15 counters | 0x2040-0x204A | HSO pending #2 0x0014 / mask #2 0x0016 (word only), bit = code − 0x10 |
| 30-39 | HSO 0x16-0x1F (software) | 0x204C-0x205E | bits 6-15 |

ROM check (FACT, P3M, `runs/p3m-intmask-listing.txt`): priorities 0-7 have separate handlers
(0x5A9D-0x5AC6); 17 → 0x43E1, 18 → 0x40C3, 30 → 0x4152, 31 → 0xA2AB; every other entry → 0x2072, a
lone `F1` (RETEI). Mask set-up at 0x6677-0x668A: I/O mask 0x04, plus 0x02 when flag Re2.4 is set;
HSO mask #1 0x00FF; HSO mask #2 0x00C0. The 0x43E1 handler starts `jb B4,Re2`, the flag that gates
mask bit 1; the 0x40C3 handler starts with a test of IOS b2. With Table 6-20's bit order, the
enabled bits are exactly the live vectors; with the chapter 6 prose order they would not be (C1).

Cross-family check (FACT, traced 2026-11-22; full matrix, mask sites and the V2 oracle in
[`../02-processors/8065/v2-groundwork/README.md`](../02-processors/8065/v2-groundwork/README.md)).
Vectored handlers, by family:

| Family | Vectored | Notes |
|---|---|---|
| CDAN4, CDAN6, CQAB1 | 0-7, 9, 17, 18, 30, 39 | p9 is never raised in CDAN6, CQAB1 and 21 of 23 CDAN4 members |
| CCAQA | 0-7, 9, 17, 18, 30 | |
| P3M | 0-7, 17, 18, 30, 31 | |
| RZASA | 0-7, 17, 18, 30-34, 39 | |
| NGIC9, NGICA2Z | 17, 18, 30, 31, 32 | p18 is masked in every pass |

The masks enable exactly the vectored set, except NGIC's p18 and RZASA's p31-34 (unmasked only for
one NOP per dispatcher pass, 8:304F). p17 is unmasked only after a companion probe at 0x0F00
succeeds (in P3M, from calibration). No family enables a timer interrupt. The
other vectors go to a lone RETEI, or to `pushp; popp; retei` in RZASA and NGIC.

### 6.2 8061 entry, exit and nesting

- **Vectoring** (FACT, HWREF 5-3.11.1, PDF 97): the opcode is replaced by an internal `F7`; PC is
  pushed; IOS b4 and b5 are saved and set; the vector is fetched; the pending bit is cleared.
- **PSW.I.** RETI does not set I (FACT: SM 3-123, PDF 165, the RETI operation lists only IOS b5/b4;
  SM PDF 26, "the 8061 instruction does not" re-enable interrupt service). Vectoring does not clear
  I (INFERENCE, strong: SM 5-11, PDF 243, and SM 5-31 require every 8061 ISR to DI before POPP,
  which only matters if I can still be 1 inside an ISR). HWREF Table 5-3 (PDF 73) says I is cleared
  on vectoring and set by RETI: CONFLICT C16, resolved for SM (HWREF 5-48 names SM as the authority
  on the instruction set). A9L agrees with either reading: its ISRs contain no EI and end
  `di; nop; popp; reti` (FACT, A9L 0x25B9-0x27A5).
- **Nesting** (FACT, HWREF Fig 5-21, PDF 96): a high-level interrupt nests in a low-level ISR; a
  same-level request waits for the ISR to end and for one base-level instruction.
- **Stacks in practice:** A9L's base stack is at 0x048C (external RAM; `ldw R10,48c` @214b); its
  ISRs switch to 0x72 on-chip and back before `popp; reti` (@2733, @25cd, @2720), so entry, POPP
  and RETI use the external stack: 23 + 13 + 16 states (FACT, A9L; SM).

### 6.3 Latency arithmetic (INFERENCE from the FACTs in §2.7)

- **8061 external INT, HSI0, HSI1:** 2 states to the pending bit + rest of the current instruction
  (longest NORM 42 states; HWREF PDF 103, 115) + `F7` 21/23 ≈ 67 states = 13.4 µs at 15 MHz, 11.2 µs
  at 18 MHz. The pre-step-D DI quirk can add one instruction.
- **8061 HSI data available:** 42-58 states from the edge, then the same terms: ≈ 123 states =
  24.6 µs at 15 MHz.
- **8061 HSO interrupt:** compare in the tick when timer = tag; interrupt one state after decode;
  then the same terms.
- **8065:** 2 + current instruction + the next one when the current one is in the non-interruptible
  list (worst: a timer low-word read then a 42-state NORM) + 23 ≈ 109 states = 21.8 µs at 15 MHz,
  16.4 µs at 20 MHz. A lower-priority source also waits for every higher one.
- **Measured (8061, emulator):** HSI0 entry waits up to 1.18-1.92 ms on A9L because the 1 ms HSO1
  ISR is in service and does not nest (FACT, runs). ANTI's 1 ms tick ISR is ≤ 57 µs because the
  long work runs at a deferred level (FACT, runs; §8.2).

---

## 7. SFR maps, MBus/J3 and companion chips

### 7.1 SFR maps (I/O part)

**8061** (FACT, HWREF Table 5-2, PDF 68, image; B = byte, W = word, E = either):

| Addr | Read | Write |
|---|---|---|
| 00-01 | zero (E) | — |
| 02 | LSO (B) | LSO (B) |
| 03 | BIDI (B) | BIDI (B) |
| 04 | A/D result low (B) | A/D command (B) |
| 05 | A/D result high (B) | watchdog (B) |
| 06-07 | master timer (W) | — |
| 08 | interrupt mask (B) | interrupt mask (B) |
| 09 | interrupt pending (B) | interrupt pending (B) |
| 0A | I/O status (B) | I/O status (B) |
| 0B | HSI sample (B) | — |
| 0C | HSI mask (B) | HSI mask (B) |
| 0D | HSI data hold (B) | HSO command hold (B) |
| 0E-0F | HSI time hold (W) | HSO time hold (W) |
| 10-11 | SP (E) | SP (E) |

A word read of a byte-only location returns 0xFFFF, a byte read of a word-only location 0xFF; a
wrong-width write is not stored (FACT, HWREF 5-3.2, PDF 68).

**8065** (FACT, HWREF Table 6-5, PDF 147, image), differences only:

| Addr | Read | Write |
|---|---|---|
| 03 | BIDI + IDDQ status (B) | BIDI (B) |
| 04 / 05 | immediate A/D result low / high (B; 04 E) | immediate A/D command (E) / watchdog (B) |
| 06-07 | master timer low word (W) | — |
| 07 | timed A/D result low (B) | timed A/D command (B) |
| 0B | HSI sample (B) | IDDQ test mode (B) |
| 0F | timed A/D result high (B) | — |
| 10-11 | HSO pending #1 (W; byte reads of 0x10 used by ROMs, below) | same |
| 11 | memory bank select (B) | same |
| 12-13 | HSO mask #1 (W) | same |
| 13 | master timer high byte (B) | same (with MTW) |
| 14-15 | HSO pending #2 (W) | same |
| 15 / 17 / 19 / 1D | LSSI A / B / C / D (B) | LSSO A / B / C / D (B) |
| 16-17 | HSO mask #2 (W) | same |
| 18-19 | HSO output state (W; byte reads of 0x18 used by ROMs, below) | — |
| 1A | HSI edge/mode (E) | same |
| 1B | used slot count + watchdog cause (B) | b7 reserve (B) |
| 1C-1D | HSO time/count read (W) | — |
| 1E | HSO last slot used (E) | same |
| 1F | HSO slot select (B) | same |
| 20-21 / 22-23 | SP / alternate SP (E) | same |

A byte load into a word SFR writes a sign-extended word; for word-only SFRs address bit 0 is
ignored (FACT, HWREF 6-5.2, PDF 146; §6-12, PDF 238). Edge/mode is at 0x1A, not the prose's
"(^001F)" (C6; P3M writes 0x20 to 0x1A at 0x6674 and uses 0x1F only as slot select).

Byte reads of word-only 0x10 and 0x18 are used by ROMs. CDAN4, CDAN6, CQAB1 and RZASA bit-test
byte 0x10 (`jb Bn,R10`, e.g. CDAN4 1:7F83, RZASA 0:5EF1) and read byte 0x18 (CDAN4 1:7E41
`ldb R4b,R18`) in the HSO interrupt and injector code; NGIC9 reads byte 0x18 once (8:BC2B
`an3b R0,R55,R18`) (FACT, bytes). In CDAN4, CDAN6, CQAB1 and RZASA the code makes sense only
if each read of 0x10 and 0x18 returns the real low byte (INFERENCE). RZASA also byte-reads word
0x06 once (1:BEF9 `ldb R3e,R6`, MPON 1:BF89) and loops until the value is non-zero (FACT, bytes).
What the 8065 returns for them is UNKNOWN (§12.1)
([`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §g.2 #7, §f H9, §h.1 #3;
CDAN4-53, CDAN4-79, CDAN6-86, CQAB1-63, RZASA-30, RZASA-54, NGIC9-70).

### 7.2 MBus protocol

FACT (HWREF Appendix A, PDF 451-458; chapter 8, PDF 260-266):
- 8-bit bus MB0-MB7 + STB (falling edge = data valid; low for about one crystal period), DI (1 =
  memory to CPU), IT (1 = program). At most one byte per state (f/3).
- Each memory holds a 16-bit slave program counter (SPC) and a data address register (DAR). Load
  DAR/SPC: two STB edges, low then high byte. Word write: DAR load + two STB edges. Word read: DAR
  load; low byte with STB, high byte on IT rise or DI fall. Program read: each STB returns a byte and
  increments the SPC.
- After the first opcode of a new stream (branch, call, return, interrupt, reset) the CPU waits one
  state without STB so the memory can pipeline. Arrays take about 300 ns address to data; the chip
  latches a word and serves both bytes while fetching the next (PDF 265). Entering program read at
  an odd SPC costs 300 ns before pipelining (81C61/62, PDF 322).
- STB runs only when a transfer needs it; STB falls after φ1 falls; DI and IT rise after φ1 falls
  and never with a STB pulse (PDF 457-458).
- Drive modes (Table A-3, PDF 457): PAUSE H RESET H normal; RESET L: STB pulses continuously, DI/IT
  steady, MB Hi-Z; PAUSE L RESET H: ROM dump (STB/DI/IT high, MB Hi-Z; test gear clocks the memory
  with TSTB); both L: all Hi-Z (8063/8065 also BS0-BS3).
- Loads: STB, DI, IT 70 pF; MB lines 60 pF each (A-14, PDF 503).
- Measured from J3 captures: [`../11-j3-interface/mbus-protocol.md`](../11-j3-interface/mbus-protocol.md) §3.

### 7.3 MBus AC parameters

FACT (HWREF Tables A-5 to A-8, PDF 505-508, read from the page images). ns; "µP" = 8061/8063/8065
column, "mem" = every memory/peripheral column (8361, 8762, 8763, 87C66, 87F66, 6303, 81C61, 81C62,
81C65, 81C66 share one set, except 8361 t_DZW at 12 MHz = 200). 20 MHz is 8065 only. The µP
setup/hold cells are the printed values.

| Parameter (Table A-9 meaning) | 12 MHz µP / mem | 15 MHz | 18 MHz | 20 MHz |
|---|---|---|---|---|
| t_CYC, STB to STB (one state) | 250 / 250 | 200 / 200 | 166 / 166 | 150 / 150 |
| t_SW, STB low width, min-max | 70-88 / 65-90 | 55-80 / 50-85 | 47-65 / 40-65 | 42-54 / 35-55 |
| t_SIT, t_SDI (µP), STB to IT, DI | 70 | 55 | 50 | 45 |
| t_DIS, t_ITS, DI or IT to STB | 240 / 235 | 190 / 185 | 155 / 150 | 140 / 135 |
| t_DZR (µP) | 5 | 5 | 5 | 5 |
| t_DZW (mem), DI low to bus Hi-Z | 130 (8361: 200) | 130 | 130 | 130 |
| t_BIH / t_BOHS, input hold | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| t_BIS / t_BOS | 60 / 65 | 40 / 45 | 35 / 40 | 35 / 40 |
| t_BOS / t_BIS | 90 / 80 | 75 / 70 | 75 / 70 | 60 / 55 |
| t_BOH / t_BIH | 50 / 40 | 40 / 30 | 50 / 40 | 50 / 40 |
| t_DAR, DI access (mem) | 185 | 160 | 120 | 105 |
| t_BIS / t_BOI | 60 / 65 | 40 / 45 | 35 / 40 | 35 / 40 |
| t_IAR, IT access (mem) | 185 | 160 | 120 | 105 |
| t_BOHI, hold from IT (mem) | 0-40 | 0-40 | 0-40 | 0-40 |
| t_DSS, t_DZZ, DISABLE select / deselect (mem) | 130 | 130 | 130 | 130 |
| t_SAR, STB access (mem) | 185 | 155 | 125 | 115 |

`02-processors/8061/technical-notes.md` §5.6 has several 15 MHz cells that differ (for example
t_DAR "40 min / 45 max (µP)"); this table, read from the images, is preferred (CONFLICT, marked
there).

### 7.4 J3 and alternate memory

FACT: a memory chip's DIS input tri-states its MBus outputs (t_DSS/t_DZZ = 130 ns) so another device
on J3 can answer at the same addresses; on the 81C65/66 DIS does not stop SPC/DAR updates (HWREF
PDF 401). Pause and the drive modes give test gear the bus. The 81C61/81C62 execute-enable register
(write 0xAA) lets the SPC fetch code from that chip's RAM; any other value disables it (HWREF 14-5.3,
PDF 322). 8065 memory expansion: bank-select output to memory select ≤ 37.5 ns at 20 MHz (6-5.13,
PDF 194-201). Procedures: [`j3-service-port.md`](./j3-service-port.md),
[`../11-j3-interface/`](../11-j3-interface/).

### 7.5 Companion memories

| Chip | What it is | Timing / I/O | Source |
|---|---|---|---|
| 8361 | 8 K × 8 mask ROM + 128 × 8 RAM, SPC + DAR | MBus column §7.3; t_DZW 200 ns at 12 MHz | FACT: HWREF ch. 9; Tables A-5..8 |
| 8762 / 8763 / 87C66 / 87F66 | 16 K / 32 K / 56 K EPROM, 56 K EEPROM; SPC + DAR | 5-bit read-only ROM port (RP0-4 → MB0-4, MB5-7 read 0, about 25 ns after entering read mode, not latched, address bit 0 ignored) at 0x0930-0x0931 for the usual mask; 87C66/87F66 4 K shadow memory switched by TSEN within 200 ns | FACT: HWREF 10-5, 10-8, 10-9 (PDF 277-278); memory map PDF 27 |
| 6303 | 128 × 8 RAM, DAR only | standby < 100 µA | FACT: HWREF ch. 13 (PDF 301-306) |
| 81C61 / 81C62 | 2 K × 8 RAM + SPC/DAR/EER + 5-bit port at nn2F (0x092F mask A, 0x122F mask C); 81C62 adds the CART | port timing §2.5; standby sets all I/O to 1; pipelined code fetch from RAM up to 5 MB/s | FACT: HWREF 14-4.11, 14-5.2, 14-5.5 (PDF 316, 322-323); PDF 311 |
| 81C65 / 81C66 | 81C62 + DUCE (81C65 also CART; 81C66 EBC instead of CART) | modes Standby, Reset/DUCE-HLOS, Access-inhibit and five active MBus modes; KAVDD keeps the DUCE HLOS parameters above 2.1 V | FACT: HWREF ch. 15 (PDF 330-334) |

---

## 8. Per-strategy software rates

What seven 8061 strategies actually do with the ports, measured headless with the `iotiming`
profiler ([`io-timing/tools/`](./io-timing/tools/)) over the emulator. Ports are covered as
**software write rates**: how often the code can change each LSO, BIDI, off-chip and DUCE output.

### 8.0 Method and what the numbers mean

- **Two clocks.** "emu" is the emulator's own state count (it drives the timer, HSO, HSI and
  watchdog in the run). "ford" recounts the same instruction stream with the Software Manual's
  per-instruction states (SM ch. 3: internal/external operand, taken branches, internal/external
  stack, shift counts, SIGND + 4) and the 21/23-state interrupt entry. FACT (all logs): ford/emu =
  1.15-1.19, so the emulator runs code 15-19 % fast against the timer (§9.2 D2). Durations below are
  "emu / ford"; the ford figure is the better estimate of the hardware (INFERENCE: it rests on the
  SM table).
- **Corrected background pass:** T_est ≈ B_ford / (1 − L_ford), with B_ford the base-level ford time
  per pass and L_ford the summed ISR load (rate × ford duration). INFERENCE; not computable at
  L_ford ≥ 100 %.
- **Crystal per image** (FACT, rom-demand §1): 15 MHz A9L, ANY1, X1L, ZA0, ANTI; 18 MHz DZA1; 12 MHz
  DC. The tool converts stimulus to states with each image's own crystal (`--xtal`), so each image
  sees, in its own ticks, the spacing it would see on its board; µs below are at that crystal. FACT
  (logs): the median 1 ms tick interval is 1004-1008 µs for all three crystals (A9L and ZA0 1008,
  DZA1 1004), and 1001 µs on ANTI, whose re-arm is drift-free (§8.1 row "HSO1 entry interval").
- **Stimulus.** A9L runs the emulator's engine plant (`EngineSim::a9l()`, warm, dyno load points).
  The others get a 50 % square-wave PIP on HSI0, BP 159 Hz on HSI2, VSS 130 Hz on HSI5, IDM at the
  spark rate on HSI7, and constant A/D (512, or MAF ch6 = 900 and TP ch7 = 800 for load). No
  signature PIP and no CID, so sequential strategies run unsynced (they still fuel: INFERENCE from
  [`engine-sim-a9l.md`](./engine-sim-a9l.md) §5.4).
- **Background lists.** At idle without load inputs ZA0 and ANTI run a mix of list A (normal) and
  list C (R2A.5 set by a timed condition chain and one byte at or below a calibration threshold: ZA0 2BD3-2C12, ANTI 2B4B-2B88; §12.2): ZA0 100 A / 160 C passes in
  4 s, ANTI 100 A / 174 C (FACT, [`runs/lists/`](./io-timing/runs/lists/)). Every other point ran list
  A only. Which input makes ZA0 select list C is traced as far as the condition chain at 2BD3-2C12; the trace is not finished (§12.2).
- **Run logs:** [`runs/sw-<image>_idle.txt`](./io-timing/runs/), `sw-<image>_load6000.txt`,
  [`runs/sweep/sw-<image>_<rpm>.txt`](./io-timing/runs/sweep/), [`runs/pass-summary.txt`](./io-timing/runs/pass-summary.txt).
  "All stable runs" = idle + 2000-5000 RPM + 6000 RPM, excluding DZA1 at 3000 and 6000 (§8.2).

### 8.1 Cross-strategy table

Rates, intervals, occupancies and passes: FACT (runs). Code sites, constants and horizons: FACT
(A9L listing or walked listings). T_est: INFERENCE. "Idle" = 700-900 RPM.

| | A9L (GUFB) | ANY1 | X1L | ZA0 (CBAZA) | DZA1 (CZAJL) | DC (LUX0 fam.) | ANTI (GHAJ0) |
|---|---|---|---|---|---|---|---|
| Crystal | 15 | 15 | 15 | 15 | **18** | **12** | 15 |
| 1 ms tick (HSO ch A, cmd 0x2A, HSO1 vector) | `ad3w Re,R6,1a1` @25bd: timer at entry + 417 ticks | [R74+C8] (timer at entry) + 0x1A1 @4b9a | R50 + 0x1A1 @3f29 | R50 + 0x1A1 @5622 | R50 + **0x1F4** @4f94 (500 × 2.0 µs) | R6 + [0x33A] = **0x14D** @2611 (333 × 3.0 µs) | **R62 += 0x1A1** @5809, drift-free |
| HSO1 entry interval idle, min / med / max (µs) | 1005 / 1008 / 1967 | 1004 / 1006 / 1721 | 1004 / 1006 / 1487 | 1005 / 1008 / 2476 | 1003 / 1004 / 1864 | 1004 / 1006 / 1705 | 948 / 1001 / 1054; tags 999-1003 apart |
| Other periodic interrupts | timer overflow 157 ms; HSO2 5 ms (0x823 ticks), console only, never started | timer overflow | timer overflow | timer overflow | timer overflow 131 ms | timer overflow 197 ms | timer overflow |
| INT_Mask in run | 0xA1 (HSO2, HSO1, HSI0) | 0xB1 (+ EXT for the CART) | 0xB1 | 0xB1 | 0xB1 | 0xA1 | 0xB1; 0x20 in the deferred level |
| A/D, HSI data, HSI1 vectors | bare `reti` | same | same | same | same | same | same |
| Dispatcher, index, list A | 0x2151, R9A, 0x218A | 0x21E2, R99, 0x2264 | 0x21B8, R9B, 0x21E2 | 0x2212, RE3, 0x22BA | 0x21EA, RE3, 0x2290 | 0x22D0, R98, 0x22FE | 0x2151, R95, 0x21E6 |
| Pass marker | 0x2174 | 0x21FA | 0x21D0 | 0x224F | 0x2226 | 0x22EB | 0x2178 |
| Pass idle, emu median (min-max), ms | 20.7 (19.3-22.4) | 21.3 (20.5-23.1) | 14.6 (14.1-15.9) | 10.3 (9.0-26.9), A/C mix | 22.7 (20.9-24.5) | 21.4 (16.6-22.2) | 9.7 (8.1-26.4), A/C mix |
| Pass 2000 RPM, list A, emu median | 27.9 | 24.4 | 20.5 | 32.1 | 28.0 | 28.4 | 28.0 |
| Pass idle, T_est | 27.2 | 27.4 | 19.0 | 12.9 (mix) | 28.2 | 27.3 | 11.5 (mix) |
| Pass 5000 RPM, emu median / T_est | 53.8 / 120 | 32.0 / 47.1 | 24.7 / 35.4 | 59.5 / 105 | 43.4 / 67.0 | 49.2 / 92.0 | 34.7 / 41.6 |
| HSO RAM queue | linked list HSOQ 0x2C5, 5-byte entries | 6 descriptor slots 0x4744-0x4750 | 6 slots 0x3B0C-0x3B18 | 10 slots 0x53FC-0x5410 | 10 slots 0x4DEC-0x4E00 | linked list 0x286 (A9L form) | 10 slots 0x5602-0x5616 |
| Queue horizon (load into CAM when due within) | 0x446 = 2.63 ms | 0x683 = 4.00 ms | 0x683 = 4.00 ms | 0x9C4 = 6.00 ms | 0xBB8 = 6.00 ms | [0x324] = 0x36B = 2.63 ms | 0x683 = 4.00 ms |
| Queue scan | every tick | every 2nd tick | every 2nd tick | every 2nd tick | every 2nd tick | every tick | every 2nd tick, deferred level |
| Max HSO lead seen (ticks) | 1076 | 1669 | 1638 | 2470 | 2963 | 856 | 1642 |
| LSO/BIDI writes | once per tick (25FE/2601) + 0x092F (2607); LSO6 pulse at the kick (26FB/2703); `orb R2,0` in the HSI0 ISR (272C, no change) | per tick (4BAC/4BB2/4BB8); LSO6 pulse at the kick (4C84/4C8C) | per tick (3F3B/3F41/3F47); LSO6 pulse at the kick (4009/4011) | per tick (5634/5637); DUCE DCO3 = 0x0000/0xFFFF from R47.5 every tick (555E) | per tick (4FA6/4FA9); DCO3 toggled only while counter Rca > 1 (4F37-4F50) | per tick (2658/265B/2661); LSO6 pulse at the kick (275F/2767) | per tick at ISR entry (573A/573D); DCO3 toggled while Rbc > 1 (584F-586B) |
| LSO write interval idle, min / med / max (µs) | 3 / 165 / 1187 | 3 / 84 / 1670 | 3 / 227 / 1441 | 990 / 1008 / 2485 | 993 / 1004 / 1864 | 3 / 292 / 1714 | 948 / 1001 / 1054 |
| LSO6 change interval idle, min / med / max (µs) | 3 / 3 / 2882 | 3 / 955 / 2736 | 3 / 3 / 2896 | no kick pulse | no kick pulse | 3 / 141 / 2764 | no kick pulse |
| BIDI and 0x092F write interval idle, min / med / max (µs) | 881 / 1008 / 1986 | 990 / 1007 / 1720 | 901 / 1006 / 1488 | 990 / 1008 / 2485 (BIDI) | 993 / 1004 / 1864 (BIDI) | 962 / 1006 / 1714 | 948 / 1001 / 1054 (BIDI) |
| HSI service | HSI0 ISR drains the FIFO (Read_hsi 0x2533 loop) + polled 3× in the 1 ms ISR | same form (48DC) | same (3CAB) | same (5398) | same (4D7D) | same | HSI0 ISR hands over; Read_hsi 0x5620 at INT_Mask 0x20 |
| HSI max occupancy / lost (stable runs) | 5 / 0 | 4 / 0 | 4 / 0 | 5 / 0 | 4 / 0 (12 / 53 at 3000) | 3 / 0 | 4 / 0 |
| HSI max age at pop (stable runs) | 1.31 ms (5000) | 1.02 ms | 1.11 ms | 1.49 ms (list A); 2.88 ms idle mix | 1.12 ms | 1.23 ms | 1.17 ms |
| MAF ch6 | every tick (33E1) + every PIP edge (27CA) | tick (497C) + PIP (531C) | tick (3D4B) + PIP (460C) | tick (5460) + PIP (5E87) | tick (4E4D) + PIP (5AE5) | once per pass (2396); **ch12 every PIP edge** | every PIP edge (5FF8) only |
| Other A/D channels | once per pass | once per pass | once per pass | once per pass (ch7 also ~131/s) | once per pass | once per pass | once per pass |
| Watchdog kick (0x05) | `incb R5` @2701 in the 1 ms ISR when timer-high − Wd_time ≥ 2 | @4C8A, every 2nd tick | @400F, every 2nd tick | @5718, every 2nd tick, **gated** on background progress ([R74+44]) | @5091, every 2nd tick, **gated** (RC9) | @2765, A9L form | `incb R5` @56B7, **gated** (REC); also `clrb R5` @563F in Read_hsi, not gated |
| Kick interval idle, min / med / max (ms) | 0.66 / 1.41 / 2.88 | 1.96 / 2.01 / 2.74 | 1.23 / 2.01 / 2.90 | 1.14 / 2.02 / 3.48 | 1.09 / 2.01 / 3.11 | 0.80 / 1.89 / 2.77 | 0.04 / 1.10 / 3.90 |
| Worst kick gap (stable runs) / watchdog minimum | 3.54 ms (3000) / 9.22 | 3.40 (5000) / 9.22 | 3.14 (5000) / 9.22 | 4.09 (6000) / 9.22 | 3.41 (5000) / 7.68; **resets at 3000 RPM** | 3.77 (6000) / 11.52 | 3.90 (idle) / 9.22 |
| Second watchdog (DUCE HLOS count) | none | none | none | 0x15B3 behind keys ED/CB, every 2nd tick | 0x1A0A, every 2nd tick | none | 0x15B3, every 2nd tick |
| DCL / CART | no CART code | 19200; 11.25 ms frames (FLR 7) | 19200; 11.25 ms | 9600; 22.5 ms | starts in CART mode at 2400 (not run) | broadcast at 2400, disabled by calibration (not run) | 9600 (not run) |

Notes:
- ANTI's HSI age column excludes a tool artefact: five runs show one pop "157,284 µs" old, exactly
  65,535 ticks; an entry popped within one tick of capture shows age −1 tick (tag = edge + 2),
  which the tool's 16-bit subtraction wraps (INFERENCE; true age ~0).
- Fastest change of a port output (FACT, runs and write sites): LSO6 is pulsed for about 3 µs (two
  `xorb R2,40` around `incb R5`) at every kick in A9L, ANY1, X1L and DC, at idle and at 6000 RPM.
  Every other LSO bit, BIDI, 0x092F and DCO3 changes at most once per 1 ms tick write. Because the
  tick is re-armed from its entry time, a late tick is followed by a short one: write intervals run
  from 0.87-0.99 ms (A9L 881 µs idle, 870 µs at 6000 RPM) up to ~2.2 ms when ticks slip under load
  (A9L 2232 µs at 6000 RPM). The LSO6 medians mean little: the intervals alternate between ~3 µs
  (inside a pulse) and the kick spacing, so the median falls on either side.

### 8.2 Per strategy, the points the table cannot hold

**A9L** (GUFB, 1989-93 Mustang 5.0, 15 MHz)
- Tick: skipped while `Sto_holdoff` (Rd8.0) is set; re-armed relative to the timer at ISR entry, so
  the period is 417 ticks + entry latency and drifts (FACT, A9L 25B9-25C2). 968/s at idle; 758/s at
  6000 RPM WOT with intervals 1005/1314/2222 µs (FACT, runs).
- Timer overflow: the 1 ms ISR ends `if INT_Pend.1 then INT_Mask = 2` (271A-271D) so a pending
  overflow is taken next; the overflow ISR (0x273D) extends the timer to 24 bits in R12 and
  restores 0xA1 (274C) (FACT, A9L; runs: 63 writes of each).
- ISR load, emu / ford durations (FACT emu, INFERENCE ford):

  | Run | HSO1 rate | HSO1 dur med / max (µs) | HSI0 rate | HSI0 dur med / max (µs) | ISR load, ford |
  |---|---|---|---|---|---|
  | idle 700 | 968/s | 292/338, max 1283/1478 | 97.5/s | 391/440, max 978/1133 | 37.0 + 5.8 % |
  | 2000 | 933/s | 324/367 | 267/s | 437/498 | 41 + 20 % |
  | 4000 | 800/s | 320/365 | 533/s | 1025/1190 | 35 + 46 % |
  | 5000 | 667/s | 513/590 | 667/s | 1235/1437 | 35 + 53 % |
  | 6000 WOT | 758/s | 516/594, max 1962/2255 | 790/s | 507/596, max 1586/1818 | 57 + 46 % = **103 %** |

- Background: one task per dispatcher entry, `push 2151; push [list]; ret`; 41 entries in list A
  (0x218A), lists B (0x21DC) and C (0x21FE); Set_Tasklist 0x2174 ends each list (FACT, A9L
  2149-2235). B_ford is 15.3-15.6 ms at every RPM; the wall time grows with ISR load (FACT, runs).
  INFERENCE: at 6000 RPM WOT with Ford instruction times there is no background time left;
  progress comes only from the tick slipping. Settles: a scope on LSO6 (kick pulse) or a background
  pass marker on a real module at 6000 RPM (§12.1).
- Output ports, all written once per tick at 25F4-2607 (LSO = R46, BIDI = R47, 0x092F = R47 >> 2;
  names FACT from the listing header and
  [`hsi-koeo-research/ports-sto-path.md`](./hsi-koeo-research/ports-sto-path.md) §2.1):

  | Output | Port bit | How it is driven | Fastest change |
  |---|---|---|---|
  | SCVAC | LSO 0 | image bit | 1 tick |
  | DOL | LSO 1 | toggles each tick while `Dol_count` > 1 (342F-343A); 6000 RPM: 0.87/1.33/73.9 ms | 1 tick |
  | EVR | LSO 2 | on while Egrctf > 0 (−8 per tick), period Egrper/16 ticks (33E4-3413) | 1 tick |
  | ISC | LSO 3 | first-order delta-sigma, one decision per tick: Ifreq −= Iscdty_hi; on borrow Ifreq += 0x80 and ISC on for that tick; duty = Iscdty_hi / 128 (3417-342D); idle 0.89/1.93/4.98 ms | 1 tick |
  | SCVNT | LSO 4 | image bit | 1 tick |
  | MIL / STO | LSO 5 | STO generator 3440-352A: slots 0.5 s, fast 5 ms, hyper 2 ms; bit edges armed with HSO 0x2A within 3 ms | 1 tick |
  | CPU-OK / LOS retrigger | LSO 6 | `xorb R2,40` before and after the kick (26FB/2703): a ~3 µs pulse per kick | each kick |
  | Fuel pump | LSO 7 | image bit | 1 tick |
  | PSPS input / CANP | BIDI 0 / BIDI 1 | BIDI 0 forced to 1 = input (25F4); CANP image bit | 1 tick |
  | ShLight, AM1, AM2, Fan, Hi_fan | 0x092F bits 0-4 | from R47 bits 2-6 | 1 tick |

- Watchdog: `if (IO_Timer_hi − Wd_time) ≥ 2 { toggle LSO6; Wd_time = IO_Timer_hi; incb R5; toggle
  LSO6 }` (26EF-2703): the high byte steps every 256 ticks (614 µs), so kicks are ≥ 257 ticks apart
  and normally every ~2 ticks. A second kick site in the injector code, 3151-3158 (`xorb R2,40;
  incb R5; incb R5; xorb R2,40`) (FACT, listing). Not gated on background progress. Worst gap 3.54
  ms against 9.22 ms: margin ≥ 2.6× (FACT runs; INFERENCE margin).

**ANY1** (4.0 Explorer/Ranger, EDIS-6, 15 MHz)
- Tick re-armed from the timer saved at entry (4970-4975, 4B93-4BA2); 960/s idle.
- Ports once per tick (4BA2-4BB8: LSO = R46, BIDI = R47 with bits 2 and 4 cleared, 0x092F = R47 >> 2).
- Software PWM on HSO pins from the tick, as "now + 3 ticks" commands (4AC0-4B3A): HSO9 = R47 bit 7
  (duty from 4A89-4AB9); HSO2 toggles on a DOL-style counter (Rbe); at 4000 RPM HSO2 changes
  0.99/1.29/2.83 ms, HSO9 every tick. HSO8: set (0x18) and clear (0x08) commands, each every
  6.25 ms (6247/6250/6252 µs, 1280 of each in 8 s), so a 160 Hz output, issued through the generic
  Send_HSO (485C) from a queue descriptor with leads of 763-1217 ticks (FACT, `sw-ANY1_idle`). What
  the pin drives is a connector-map question (§12.1, pin functions).
- Queue: every 2nd tick (`xorb R29,4`) six descriptors with 24-bit due times at +2/+4; due within
  0x683 ticks → the descriptor's routine is called (4BBD-4C13, 484E). CAM max 6 idle, 8 at 5000.
- No injector commands at 6000 RPM (RPM word 0xA6 = 5992): FACT; a fuel cut is INFERENCE. ISR load
  (ford) 35 % idle → 63 % at 5000.
- DCL (FACT, `sw-ANY1_idle_dcl`): after Echo Module ID and Go CART (19200) with PID streaming, the
  external interrupt runs every 11.25 ms; ISR 401/482 µs median, 701/834 µs max. The base-level
  figures of the DCL runs are not valid (the handshake ran outside the instrumented loop) except X1L.

**X1L** (1991 Ranger 3.0, TFI, 15 MHz): same family as ANY1. Queue six slots every 2nd tick,
horizon 0x683 (3F88, 3C1D); HSO2/HSO9 per tick; HSO8 "set" commands only, every 6.25 ms. ISR load
35 % idle, 61 % at 6000. DCL: 19200, 11.25 ms frames; external ISR 397/476 µs median, 825/968 µs
max, 5.2 % load; 0x0900-0x090D, TCR, FLR and CCR rewritten every frame (419B, 4278, 41EC, 41E2,
41DD); FLR 2 handshake frames 5.00 ms. All FACT (listing; runs).

**ZA0** (CBAZA, 1994-95 Mustang/Cobra V8, 15 MHz, 81C65)
- Dispatcher (2212-224B) checks two flags before every task and calls between-task routines
  (Rb5.6 → AB5D, C4C0; R49.6 → AB5D, B5CF); writes 0xFF to [R74+44] before every task.
- DUCE: DCO3 (0x094E/F) written every tick at 555E as 0x0000/0xFFFF from R47.5 when calibration
  byte [Rf6+43] = 0 (7817 writes in 8 s); DCO0-7 written by background tasks (D339, D3A0) every 9-26
  ms. Send_HSO 52C8-5339: a late event goes out at now + 9 ticks; with IOS b0 set the event is
  counted in [R76+E1] and queued.
- Watchdog gate (56F5-5716): each kick opportunity decrements [R74+44]; at zero the kick is skipped,
  [R7E+93].7 set and the task index RE3 kept in [R7E+94]. So the kick stops when no background task
  has been dispatched for 255 opportunities (~0.5 s), and the 8061 watchdog then resets within
  9.2-9.8 ms (INFERENCE: a "background alive" check).
- Kick block (5718-5782): `incb R5`; HLOS keys 0xED/0xCB to 0x0962/0x096E; HLOS count 0x15B3 to
  0x0961 by an odd-address word store (`stw R56,[R54+21]`, R54 = 0x0940); keys again; VFS1 (0x0963),
  DCO defaults and DUCE control 0x41 (0x096A). 0x15B3 × 18 = 99,990 DUCE states = 20.0 ms at 15 MHz.
- ISR load 28 % idle → 83 % at 6000; pass 70.1 ms emu at 6000 (T_est 140). DCL: 9600, 22.5 ms
  frames; external ISR 400/480 µs median, 793/923 µs max. All FACT (listing; runs) unless marked.

**DZA1** (CZAJL, Lincoln Mark VIII, EDIS-8, 18 MHz)
- Tick `ad3w Re,R50,1f4` @4F94 = 1.000 ms; ports per tick; DCO3 toggled only while counter Rca > 1
  (544 writes in 8 s at idle, 1003/1006/46802 µs apart); queue ten slots, horizon 0xBB8 (4FE8,
  4CD9); kick `incb R5` @5091 + HLOS keys + count 0x1A0A (119,988 DUCE states = 20.0 ms at 18 MHz),
  gated like ZA0's (RC9, 5071-508F, reloaded at 220D-2210). FACT (listing).
- Stable points: idle pass 22.7 ms (T_est 28.2, load 21 %), 2000: 28.0 (36.5), 4000: 36.4 (51.8),
  5000: 43.4 (67.0, 66 %). Idle HSO1 ISR 111/132 µs median; HSI0 ISR 536/607 µs median, 1023 µs max.
- **3000 RPM: 19 watchdog resets in 4 s** (FACT, `sweep/sw-DZA1_3000.txt`,
  `sw-DZA1_3000_trap.txt`, `sw-DZA1_3000_gate.txt`): HSI0 ISRs up to 8.7 ms, tick down to 139/s, CAM
  full (12), FIFO full (12) with 53 lost. The gate branch (5080) was never taken (0 hits); kicks at
  5091 stopped because the ticks did (gaps to 137 ms). So the resets are tick starvation by long
  HSI0 ISRs against the 7.68 ms watchdog minimum at 18 MHz, not the background gate.
- **6000 RPM: one deliberate re-initialisation** at 2444 → `jump 48d5` (di; SP = 0x74E; call 3B78;
  call 2032 Reset_All) on R2A.6, Ree.7 and Re1.7 (FACT, `sw-DZA1_load6000.txt`,
  `sw-DZA1_6000_trap.txt`); afterwards 2.1 % base level and 401 ticks/s.
- INFERENCE: both are reactions to the synthetic stimulus (no CID, constant MAF at fixed RPM,
  possibly the multi-spark window flag 0xE886 = 1, [`edis-native/README.md`](./edis-native/README.md)
  §2); they do not happen at 2000, 4000 or 5000. Whether a real module shows them: §12.1.

**DC** (LUX0 family, 12 MHz): tick from [0x33A] (§1.3); A9L-form queue at 0x286 every tick
(2652-26E6); ports per tick (2658/265B/2661); kick @2765, gaps 0.80/1.89/2.77 ms idle. ISR load 35 %
idle → 93 % at 6000; at 6000 only "set" injector commands (36 in 8 s): FACT; a cut is INFERENCE.
CART: broadcast design at 2400 baud with FLR 8, disabled by calibration byte 0x95C6 = 0 (FACT,
cart-register-map.md §10); (2 + 8) × 24 / 2400 = 100 ms frames when enabled (INFERENCE).

**ANTI** (GHAJ0, Escort RS Cosworth, EDIS-4, 15 MHz): a different interrupt design (FACT, listing
571D-5826, 5616-5625, 582B-594D).
- The HSO1 ISR does only the time-critical part (~37 µs): LSO/BIDI copy, drift-free re-arm `R62 +=
  0x1A1`, counters. It then pushes 582B, sets R64.7, writes INT_Mask = 0x20 and executes `ei; reti`,
  so the long 1 ms work runs at base level, out of service, with only HSO1 enabled; a new tick can
  pre-empt it, R64.6 makes it loop again, and it restores the mask at 5939 and returns with
  `popp; ret`. The HSI0 ISR hands over to the same level.

  | Point | Hardware ISR load | Deferred level | Deferred span 582B → 594D emu/ford med; p99; max (µs) |
  |---|---|---|---|
  | idle | ~4 % | 15.4 % | 115/139; 264/316; 1144/1342 |
  | 4500 | ~4 % | 35.2 % | 147/177; ~1316/1543; 1524/1781 |
  | 6000 | ~4 % | 41.7 % | 147/177; 1336/1568; 1558/1826 |

  FACT (runs `sw-ANTI_*`, `--defmask 20`). INFERENCE: tick latency is set by the short ISR (≤ 57 µs);
  PIP processing waits for the deferred work, up to ~1.6 ms.
- Two kick sites: `incb R5` @56B7 with HLOS keys and count 0x15B3 every 2nd tick, gated by `djnz
  Rec` @569E (reloaded by the dispatcher at 2156-2159); and `clrb R5` @563F inside Read_hsi when an
  enabled HSI line changed, not gated. INFERENCE: with HSI traffic present a stalled background does
  not stop the 8061 watchdog on ANTI; only the HLOS count, behind the gate, runs out.
- HSI2 (BP) must toggle or ANTI does not fuel ([`edis-native/README.md`](./edis-native/README.md)
  §1.9); 159 Hz in every run.

**P3M** (8065, 18 MHz by §1.3.1)
- **Run.** The core runs it but takes no interrupts (the 8065 interrupt controller is not
  modelled), and takes 39 watchdog resets in 2 s (FACT,
  [`runs/sw-P3M_eec-run_2s.txt`](./io-timing/runs/sw-P3M_eec-run_2s.txt)). The 86,634 watchdog
  references of that run by PC (FACT, [`runs/p3m-kick-pcs.txt`](./io-timing/runs/p3m-kick-pcs.txt),
  same step count): 85,920 from the RAM-clear loop (`incb R5` at 8:2084, 42,960 times, read and
  write each), 314 from the start-up RAM test (`incb R5` at 8:3E3F, 157 times, with HLOS keys and
  count), and 400 reads of the A/D result high byte in the background A/D scan (`ldb R3d,R5` at
  8:3F6A), which the 8065 model counts because HWREF makes any byte reference to 0x05 a watchdog
  reference (6-5.17, PDF 217). The first write (8:2084) enables the 8065 watchdog (6-5.17.1).
  INFERENCE: the running kick sits in the tick ISR, which never runs here, so the resets are an
  emulator gap, not a conflict with SM 2-10 (§11.1).
- **Tick ISR** (HSO code 0x16, priority 30, vector 0x204C → 0x4152; FACT, listing in
  [`runs/eecv-crystal.txt`](./io-timing/runs/eecv-crystal.txt)): saves the timer at entry
  (`stw R6,[R64+8c]` @4153) and re-arms at entry + 0xBC = 188 ticks (`ad3w Re,R58,bc; ldb Rd,96`
  @42B2-42BB), unless the same code is in use for a sub-tick event (Rd8.0; window 0x25-0x1D5 ticks,
  4183-4198). Per tick: LSO = R4E (42C5) and expander LSSO A (0x15) = R4F (42C8); HSI FIFO drained
  if IOS b2 (42CE, 431C → 40CA); the queue walk (42D3-431B): two descriptors (list 0x414E: RAM
  0x0212, 0x021E) with 24-bit due times, called when due within 0x2EE ticks (4.00 ms at 18 MHz).
  Every second tick (Rc3.3 toggled at 42CB, tested at 432A): the kick `incb R5` @4380, gated by a
  countdown `[R64+e9]` (4361-4365; at zero the kick is skipped and a flag set, as on ZA0), then HLOS
  keys 0xED/0xCB and count 0x15B3 to 0x0F61, DCO defaults and DUCE control 0x41 to 0x0F6A
  (4382-43DA).
- **A/D** (FACT, listing): an immediate conversion of channel 6 on every HSI0 (PIP) edge (`clrb R4;
  ldb R4,6` @4A1C, read at 4B77-4B7E after polling IOS b3); a background scan of channels 1-4 and
  7-12 from the table at 0x3F7E into RAM 0x0396-0x03A8 (loop 3F4D-3F78), once per pass. Channels 0,
  5, 13-15 are not converted. The A/D interrupts are not enabled (I/O mask 0x04 or 0x06, §6.1).
- **Other HSO interrupts:** code 0x17 (vector 0x204E → 0xA2AB) does its work only when byte 0x0D01
  reads 0x2A and otherwise returns at once (FACT, A2AE-A2C4; INFERENCE: a calibration-console hook,
  like the 8061's interrupt #2); codes 0x00-0x07 (priorities 0-7) all enter 0x59C6 with the channel
  in R82 (pin events with T set) (FACT).
- **Rates** (INFERENCE from the listing and the 18 MHz crystal; no run): tick ≈ 1.0 ms (188 ticks
  plus entry latency), LSO and LSSO A once per tick, kick every ~2 ms, queue scan every tick, MAF
  (ch 6) at the PIP rate. P3M has none of the 8061 tick immediates and no A9L-form dispatcher
  (FACT, byte search), so the background pass time needs the 8065 interrupt model (D19).

### 8.3 Background pass against RPM

FACT for the emu columns ([`runs/pass-summary.txt`](./io-timing/runs/pass-summary.txt)); INFERENCE
for T_est.

| Run | Emu wall (ms) min / med / max | B_ford (ms) | L_ford (%) | T_est (ms) |
|---|---|---|---|---|
| A9L idle | 19.3 / 20.7 / 22.4 | 15.6 | 42.8 | 27.2 |
| A9L 2000 | 26.1 / 27.9 / 29.0 | 15.6 | 61.0 | 40.1 |
| A9L 3000 | 32.4 / 34.8 / 37.1 | 15.6 | 71.6 | 54.9 |
| A9L 4000 | 42.0 / 44.1 / 45.1 | 15.6 | 80.7 | 80.7 |
| A9L 5000 | 51.6 / 53.8 / 56.2 | 15.3 | 87.2 | 119.9 |
| A9L 6000 WOT | 115.1 / 120.2 / 132.4 | 15.5 | 102.7 | — |
| ANY1 idle / 2000 / 3000 / 4000 / 5000 | med 21.3 / 24.4 / 25.8 / 28.0 / 32.0 | 17.6-17.9 | 35 → 63 | 27.4 / 32.5 / 35.1 / 39.4 / 47.1 |
| X1L idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 14.6 / 20.5 / 21.6 / 23.4 / 24.7 / 26.1 | 12.4-15.0 | 35 → 61 | 19.0 / 27.5 / 29.3 / 32.6 / 35.4 / 38.0 |
| ZA0 idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 10.3 / 32.1 / 38.9 / 48.5 / 59.5 / 70.1 | 9.2; then 22.6-23.4 | 28 → 83 | 12.9 / 43.3 / 54.9 / 76.0 / 105 / 140 |
| DZA1 idle / 2000 / 4000 / 5000 | med 22.7 / 28.0 / 36.4 / 43.4 | 22.4-23.4 | 21 → 66 | 28.2 / 36.5 / 51.8 / 67.0 |
| DC idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 21.4 / 28.4 / 35.1 / 48.9 / 49.2 / 76.3 | 17.7-17.9 | 35 → 93 | 27.3 / 38.8 / 52.4 / 87.3 / 92.0 / 245 |
| ANTI idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 9.7 / 28.0 / 30.1 / 32.0 / 34.7 / 37.6 | 11.1 → 43.0 (includes deferred work) | ~4 | 11.5 / 33.5 / 36.1 / 38.3 / 41.6 / 45.0 |

- ZA0 and ANTI idle rows mix lists A and C; their list-A figures start at 2000 RPM.
- X1L ran list A at idle and at 4000 RPM, yet B_ford differs (12.4 against ~15 ms); INFERENCE: the
  load inputs (MAF, TP high) take longer branches inside the same tasks.
- Across the A9L family the background work is fixed per pass and the pass time is set by the CPU
  share the interrupts leave, which falls steeply with RPM (FACT: B_ford constant; INFERENCE in
  general).

---

## 9. Emulator model against the documents

Audit of `emulator/src/periph.rs`, `bus.rs`, `cart.rs`, `cpu.rs`, `cpu65.rs`, `bus65.rs` at
`3ac0a0a` (line numbers of that commit; on `ce48d12` only `periph.rs` changed, an HSI edge ring for
display, no timing change). No emulator source was changed in this work; each gap is listed here
and in §12.

### 9.1 Matches (FACT)

| Item | Emulator | Document |
|---|---|---|
| Timer prescale | `TIMER_PRESCALE` 12 (periph.rs:36); +1 per 12 states, wrap sets pending bit 1, writes ignored, 0 after reset | HWREF 5-3.6, Table 5-4 note 2 |
| HSO CAM depth | `HSO_CAM_DEPTH` 12 (periph.rs:48) | HWREF 5-26-5-28 |
| HSO command format, channel F → interrupt #2, time-then-command, full CAM waits in holding / overwrite, uncancellable interrupt | periph.rs:478-484, 703-726 | HWREF Fig 5-14, 5-28; SM 5-34 |
| HSO resolution | 12 states | HWREF 5-29 |
| HSI FIFO | `HSI_FIFO_DEPTH` 11 + holding register = 12 events (periph.rs:46); further loads counted as lost | HWREF 5-22, 5-24-5-25 (11 × 2 + 2 = 24 states fill) |
| HSI capture of all pins + tag on an unmasked edge; sample register follows all pins; HSI0/HSI1 interrupt regardless of mask | periph.rs:525-536 | HWREF 5-23-5-25; SM 5-15 |
| A/D | `AD_STATES` 176 (periph.rs:40); abort/restart; channels 13-15 = 0; result layout | HWREF 5-33-5-35, Table 5-4 note 6 |
| I/O status bits and reset 0xC8; b1 at ≥ 8 FIFO items (holding not counted) | periph.rs:51-58, 382 | HWREF Fig 5-22, Table 5-8, 5-9 |
| Interrupt vectors, priorities, levels; high-level nesting in low-level ISRs without EI | periph.rs:18-31 | HWREF Table 5-7, Fig 5-21 |
| RETI does not set PSW.I; vectoring leaves it set | cpu.rs:15-20, 655-667 | SM 3-123, SM PDF 26 (FACT); SM 5-11 (INFERENCE, strong) |
| One instruction runs after RETI before the next interrupt | holdoff 2 | SM 5-31, HWREF 5-41 |
| Interrupt entry 21 states (internal stack) | cpu.rs:663 | Pocket C10 |
| LSO latch, BIDI bits and reset (output, low; 111111XX) | periph.rs | HWREF 5-30-5-32, Table 5-9 |
| Odd-address word access to external memory reverses the bytes | bus.rs:248-258 (comment says INFERENCE; it is FACT) | SM 5-34 (PDF 266) |
| CART crystal, slot 24 bits, UART-mode character 11 bits, 15 information words, 2400·2^n baud | cart.rs:54-60 | HWREF ch. 16 |
| CART INT pulse = one external-interrupt edge (settles the UNKNOWN at cart.rs:699-701) | each pulse sets pending bit 4 once | HWREF 16-16 (800-1000 ns), Table 5-6 (≥ 2 states) |
| 8065 watchdog | 16 clocks of 32 × 256 states (bus65.rs:82, 88); off until the first write; byte read or write services it; 0x1B b6 flag | HWREF Table 6-8 notes 4-5, 6-5.17 |
| 8065 I/O status idle value 0x68 (b5, b6 always 1) | bus65.rs:285-298 | FACT: the 0x100_v002 logs from real VILE and P3M modules (`research/09-calibrations/roms/test-programs/sfr-0x100/`), read directly ([`runs/sfr100-xls-columns.txt`](./io-timing/runs/sfr100-xls-columns.txt)) as well as through `emulator/tests/eec_v_sfr100.rs`. Matches the observed value, not HWREF's reset value 0x48 or its b5 rule (C24) |

### 9.2 Differences, largest first

| # | Difference | Size (states) | 12 / 15 / 18 MHz | Who sees it | Label |
|---|---|---|---|---|---|
| D1 | `STATES_PER_SECOND` fixed at 5,000,000 (periph.rs:42; also `ui/src/run_loop.rs:10`, `ui/src/machine.rs:1173`, eec-run banner) for every image | factor 15/f in, f/15 out | inputs (plant time read by the ECU): × 1.25 / × 1 / × 0.833; outputs (ECU time played to the plant): × 0.8 / × 1 / × 1.2 | every 12 and 18 MHz image, and the 8065 images (18 MHz where settled, §1.3.1) (§9.4) | FACT (code; rom-demand); factors INFERENCE (arithmetic, §9.4) |
| D2 | one cost per instruction form, close to SM's internal-operand column; no external-operand, external-stack or taken-branch terms; indexed forms 1 state high for internal operands; NORM at most 39 (SM: 42) | + 4-5 per external operand or stack operation | 1.0-1.25 / 0.8-1.0 / 0.67-0.83 µs each | all images: code runs 15-19 % fast against the timer (ford/emu, §8.0) | FACT (SM pages vs cpu.rs:705-747; runs) |
| D3 | HSO pin changes at the compare, not up to one tick later; A9L writes `time − 1` (241B) to compensate for silicon, so every A9L edge is early in the emulator | 0-12 | ≤ 3.0 / 2.4 / 2.0 µs early | every HSO edge (widths unchanged) | FACT doc and code; size INFERENCE |
| D4 | interrupts polled at the end of the instruction during which they arrive (silicon: pending at the start of an instruction, serviced after it) | one instruction (4-42) | ~1-10 / 0.8-8.4 / 0.7-7 µs early | every interrupt | INFERENCE (SM 3-170, HWREF 5-44) |
| D5 | **Withdrawn.** EI holdoff 3 (cpu.rs:631: interrupt taken after the 2nd instruction after EI) is what SM 3-67 says on the polling rule of HWREF 5-5.6 and 6-5.15.1 (pending seen at the start of an instruction, serviced when it completes); the 8065 sentence of SM 3-67 then gives "after the 1st", one earlier, as Ford contrasts them. An earlier reading here ("serviced during N" = taken before N) made it one instruction late; M10 shows that changing it moves A9L's golden traces, so it stays | 0 | — | — | INFERENCE (strong), §2.7 |
| D6 | HSI data-available pending bit and IOS b2 set at once (silicon 42-58 states after the edge) | 42-58 | 10.5-14.5 / 8.4-11.6 / 7-9.7 µs early | HSI readers | FACT (HWREF 5-25) |
| D7 | HSI tag always edge + 2 (silicon + 1 or + 2) | 0 or 1 tick | period jitter absent; A9L's −2 correction makes its times exact in the emulator, 0-1 tick early on silicon | HSI period arithmetic | FACT |
| D8 | interrupt entry 21 and RETI 12 regardless of stack location (A9L uses an external stack: 23, POPP 13, RETI 16) | + 2 + 3 + 4 per ISR | 2.25 / 1.8 / 1.5 µs per ISR | A9L (stack 0x048C) | FACT (SM, A9L) |
| D9 | watchdog always expires at the maximum, 49,152 states after the last write (silicon 46,080-49,152 by timer phase); reset in 0 states (silicon 2 + 5) | up to 3,072 | 0.77 / 0.61 / 0.51 ms | strategies kicking near 46k states; none tested (M5) | FACT |
| D10 | a command with a lead under 2 ticks still fires (silicon misses it and waits a wrap) | one wrap avoided | 196.6 / 157.3 / 131.1 ms | none in A9L (minimum lead 3 ticks) | INFERENCE |
| D11 | IOS b0 never pulses after a write (silicon: up to ~12 states while the buffer moves to the CAM) | ≤ 12 | — | none in A9L | INFERENCE (HWREF 5-28/5-29) |
| D12 | opposite commands for one channel in the same tick make a zero-width pulse in the HSO records and edge ring (silicon: no pulse; writes applied in write order, silicon in slot order) | — | — | plant counters (`ignition.rs`) | FACT (code, HWREF) |
| D13 | BIDI write and read-back have no 12-state latency | 0-12 | ≤ 3.0 / 2.4 / 2.0 µs | BIDI read-back | FACT (HWREF 5-32) |
| D14 | A/D IOS b3 clears at once (silicon 2 states later); a word read of 0x04 returns 0x05 as the high byte (silicon 0xFF) | 2 | 0.5 / 0.4 / 0.33 µs | none in A9L (byte reads only) | FACT |
| D15 | a read-modify-write of 0x09 never loses an arriving interrupt (silicon can) | — | — | strategies writing 0x09 at run time (A9L only at init) | FACT (code; HWREF 5-39, SM 5-34) |
| D16 | timer read sees the value at instruction start (silicon reads in a late state) | ≤ 1 tick | 3.0 / 2.4 / 2.0 µs | timer readers | INFERENCE |
| D17 | 0x0A writes ignored (silicon: b4, b5 writable) | — | — | strategies writing 0x0A (`io_status_writes` counts them) | FACT |
| D18 | LSO log stamps at instruction start | 4-13 typical | — | none (STO decoder works in 0.5 s cells) | INFERENCE |
| D19 | 8065 path runs the 8061 peripheral model: timer 12 states/tick (silicon 32), 16-bit (silicon 24, 0x13 reads 0), CAM 12 slots (30), FIFO 11 (15), A/D 176 (174) and no timed A/D, no 8065 interrupts at all, HSI any edge any time (silicon 32-state window, per-pin edge mode), CART not routed (P3M uses page 0x0F00) | × 2.67 on every timed quantity | — | every 8065 image | FACT (cpu65.rs:29, 307-309, 596-597; bus65.rs) |
| D20 | bus65.rs comment "IOS b1 never sets until V2" is wrong: 11 FIFO + 1 holding = 12 reaches its threshold | — | — | 8065 HSI readers | FACT (code) |

### 9.3 Not modelled

| Item | Document | Effect |
|---|---|---|
| HSI 2-state minimum pulse and one capture per 16 states | HWREF 5-24 | every edge is a capture; whether two edges < 16 states apart merge or queue on silicon is UNKNOWN; none in the A9L plant |
| HSI sample-register delay 2-16 states | HWREF 5-25 | a JB on 0x0B within 16 states of an edge can read the new level early |
| Minimum 12 states between HSI port reads | HWREF 5-25 | A9L's flush loop is wider (INFERENCE) |
| Mask-write anomaly with interrupts enabled (pre-step-D) | HWREF 5-38/5-39, SM 5-34 | A9L's timer-overflow ISR writes the mask with `di` @274b directly before `ldb R8,a1` @274c, neither of Ford's two sequences; the emulator cannot show the anomaly |
| DI latency before step D | SM 3-60, 5-34 | A9L carries the cure (`di; nop` @223c, `di; nop; popp` @279b) |
| Pause mode (PAUSE pin, console) | HWREF 5-46/5-47 | none without a console |
| 40-pin parts | HWREF Fig 5-10, 5-13, 5-18 | the model always has all pins |
| IOS b0 before design level E (buffer only) | HWREF 5-28, Fig 5-22 note 1 | the model is step E |
| MBus cycle timing and SPCs | HWREF App. A | visible only through D2 |
| Board watchdog / LOS on LSO6 | Cloud PDF 25 | LSO changes are logged only |
| Off-chip 0x0900-0x09FF ports | HWREF Table 2-4 | input levels only; no output side, no timing |
| 8065 timed A/D, alternate timer, event counters, manual-load CAM, expander port timing, 15-deep FIFO, interrupts | HWREF ch. 6 | §9.2 D19 |

### 9.4 The crystal: fixed at 15 MHz for every image

- **Inside the chip nothing depends on the crystal** (FACT, HWREF Table 5-4 notes 1-6): timer, A/D,
  watchdog, HSI/HSO resolution and instruction lengths are fixed state counts, and the emulator
  advances everything in states. A 12 or 18 MHz image runs internally exactly as on its own board.
- **It breaks wherever states are converted to or from seconds** (D1). Let f be the image's crystal
  in MHz:
  - **Plant to ECU** (`engine.rs` `SPS`, `ignition.rs` `SPS`, `session.rs:627`, `harness.rs:167`):
    the strategy reads engine speed as f/15 of the plant's: 0.8× for 12 MHz, 1.2× for 18 MHz. FACT
    (rom-demand `data/rpm_word_scale.tsv`: RPM × 4 words on 7DAC, DC, VP1, 0DDB, LA, LA3, LB2 read
    3.2 × RPM). Every RPM-indexed table is then read at the wrong row, and RPM limits, cuts and
    idle targets act at 1.25× or 0.83× of the intended speed (INFERENCE).
  - **ECU to plant** (`engine.rs:992`, `ignition.rs:654, 847`, `sto.rs:95`, session and UI): an
    output meant to last W µs lasts W × f/15 µs of plant time. FACT (run): the channel-A tick repeats
    every 0x1F7 counts on HUG2 and 0x1F6 on DZA1 = 1.21 ms of emulator time, against 0x1A4 on A9L
    (rom-demand `data/demand_2pip_1500rpm_4s.tsv`). Injector mass, self-test code timing and SAW
    widths (DZA1 reads 1.2×) scale the same way.
  - **Spark angle:** the part computed as a fraction of the measured period is kept; fixed-time
    parts (dwell, dead times, the one-tick HSO lead, µs constants) and RPM-indexed lookups are not
    (INFERENCE).
  - **CART** (`cart.rs` `xtal_at`/`states_at` divide by 5 M): a 2400-baud bit is 2,083 states in the
    emulator against 1,667 on a 12 MHz board and 2,500 on an 18 MHz board, so the strategy's
    tick-based timeouts around the link are off by 15/f. DC's CART is disabled by its calibration,
    so no effect today (FACT). DZA1's DCL was not run.
  - **DCL host timeouts** (`dcl.rs:660, 779, 827`) are in emulator seconds; same factor.
- **What would fix it:** a per-image `STATES_PER_SECOND` (as `emulator/docs/plans/eec-v.md` P4/K9
  propose for the 8065), set from rom-demand §1 (FACT per image).

### 9.5 Which tests pin these values

Method (FACT, [`runs/mutation/`](./io-timing/runs/mutation/), script
[`tools/scripts/mutate.sh`](./io-timing/tools/scripts/mutate.sh)): one constant changed at a time in
a copy of `emulator/` at `3ac0a0a`; the `eec-emu` lib, bins and integration tests (except
`identity`) and `eec-bench` run each time. A test that uses a constant by name moves with it and
pins nothing. Environmental failures excluded: 4 `ledger_format` workspace scans fail in the copy
(missing file, `baseline-test.log`); 3 ledger tests fail after main moved to `ce48d12` during the
runs (`ledger-unmutated.log`); `ledger_catalogue::catalogue_ledgers_load` failed transiently under
M2/M7/M12 and passes on rerun (`M2-ledger-rerun.log`).

| Id | Mutation | Failing tests (FACT, `summary-w1..3.txt`) | Pinned? |
|---|---|---|---|
| M1 | `TIMER_PRESCALE` 12 → 11 | 28, including periph unit tests with literals and every whole-ROM golden | yes |
| M2 | `HSO_CAM_DEPTH` 12 → 11 | none | **no** |
| M3 | `HSI_FIFO_DEPTH` 11 → 12 | `periph::tests::hsi_fifo_order_pop_on_data_read_and_overflow` | yes, one unit test |
| M4 | `AD_STATES` 176 → 174 | `edis_a9l` SAFTOT sweep, pre-8065 baseline, GUFB ledger golden, TFI dyno golden | yes, goldens only |
| M5 | `WATCHDOG_STATES` 49,152 → 46,080 | none: no tested A9L path leaves > 46,080 states between kicks | **no** |
| M6 | `STATES_PER_SECOND` 5 M → 4 M | 33, including `cart::tests::time_base_is_exact_crystal_cycles` | yes |
| M7 | IOS b1 threshold 8 → 9 | `periph::tests::io_status_live_bits_and_writes_ignored` | yes, one unit test |
| M8 | HSI tag + 2 → + 1 | 3 periph unit tests, GUFB golden, `routines_run_back_to_back`, TFI golden | yes |
| M9 | interrupt entry 21 → 23 | EDIS-8 sweep, pre-8065 baseline, `dcl_link` 19200 KOEO, GUFB golden, TFI golden | yes, goldens only |
| M10 | EI holdoff 3 → 2 | 2 `cpu_semantics` tests, pre-8065 baseline, `open_loop_lambda_matches_lambse`, GUFB golden, routines, TFI golden | yes: holdoff 3 matches SM 3-67 (§2.7; D5 withdrawn), and a change moves A9L's golden traces |
| M11 | RETI holdoff 2 → 1 | `reti_runs_one_instruction_before_the_next_interrupt`, baseline, goldens | yes |
| M12 | 8065 `WATCHDOG_TICK_STATES` 32 × 256 → 12 × 256 | `eec_v::p3m_watchdog_expires_in_its_checksum_loop`, `eec_v_core::watchdog_starts_on_a_write_to_0x05_and_is_serviced_by_a_read` | yes |
| M13 | `IOS_ALWAYS_ONE` 0xC0 → 0x80 | `io_status_reset_value_and_bidi_read`, baseline | yes |
| M14 | HSI0/HSI1 interrupt on rising edges only | `hsi0_hsi1_interrupt_regardless_of_mask_...`, GUFB golden, TFI golden | yes: C27 changes A9L's golden traces |
| M15 | IOS b0 ignores the HSO holding register | none | **no** |

Pinned by nothing: `HSO_CAM_DEPTH`, `WATCHDOG_STATES`, the holding-register term of IOS b0, and the
DI behaviour (no test steps across a DI with an interrupt pending). `tests/eec_v_core.rs:357, 458,
473` use the 8065 watchdog constants by name (mechanism, not values); `eec_v_core.rs:301-302` pins
the 8065 IOS idle value 0x68.

---

## 10. CONFLICTs

C1-C25 are numbered as in the [silicon report](./io-timing/reports/silicon.md) §15; C26-C29 are
added here. "Resolved" means a primary table, a ROM or a module log decides it; "open" items are
also in §12.1.

| # | Topic | Statement A | Statement B | Position and reason |
|---|---|---|---|---|
| C1 | 8065 I/O pending/mask bit order | prose: 50 % full = bit 7 (PDF 161), reset leaves "bits 4 and 7" (PDF 163), alt-timer overflow bit 7 (PDF 179) | Table 6-20 (PDF 209): bit 0 50 % full, 1 INT, 2 HSI0, 3 data available, 4 HSI1, 5 immediate A/D, 6 timed A/D, 7 alt timer | **Resolved: Table 6-20.** P3M enables exactly bits 1 and 2 and has live handlers at priorities 17 and 18 (§6.1) |
| C2 | 8065 used-slot-count reset | 0x1E "all 30 slots" (6-5.9.1.4, Fig 6-14) | 0x1A (Table 6-23, 6-5.9.10, SM 6-11.11) | **Resolved: 0x1E**, 0x5E after a watchdog reset (Pocket B3; matches the field; the 0x1A sources also say "all slots available") |
| C3 | 8065 alternate-timer pins | HSI2 reset, HSI3 clock (Tables 6-3, 6-10) | HSI3 reset, HSI2 clock (Table 6-13 register definition, 6-5.9.9, SM PDF 321, Pocket B5) | **Resolved: B.** No 8065 image on disk writes LSU (0x1E) in code, by immediate or from a register (linear decode of every bank of all 40 images: [`runs/scan-8065-c24-c4-c3.txt`](./io-timing/runs/scan-8065-c24-c4-c3.txt); [`runs/sfrscan-8065.txt`](./io-timing/runs/sfrscan-8065.txt)), so no ROM uses the alternate-timer pins |
| C4 | 8065 T bit on codes 0x10-0x15 | Table 6-11: interrupts for 0x00-0x0F and 0x16-0x1F only | Tables 6-19/6-20 and three section texts assign interrupts to 0x10-0x15 | **Open, lean B** (five statements against one). No ROM decides it: every HSO mask #2 value in the 40 images is 0x0040, 0x00C0, 0x01C0 or 0x8040 (codes 0x16-0x18, 0x1F), none with bits 0-5 (FACT, scan file above) |
| C5 | 8065 IOS bits 5, 6 | prose: time/count full = bit 5 or bit 6; reset clears "bit 6 (Output Data Ready)" | Fig 6-33 / Table 6-21: b5 time/count full, b6 timed A/D done | **Fig 6-33** |
| C6 | 8065 edge/mode address | prose "(^001F)" | Table 6-5, Fig 6-8: 0x001A | **Resolved: 0x1A** (P3M writes 0x20 to 0x1A at 0x6674) |
| C7 | 8065 BIDI write-to-read wait | 12 states (6-5.11) | 32 states, "8 NOPs" (§6-12) | **Open, lean 32** (the mechanism is the 32-state tick) |
| C8 | 8061 CAM after reset | "Indeterminate" (Table 5-9) | "cleared" (5-3.8.6) | **Open.** Software must not rely on an empty CAM; the emulator clears it |
| C9 | 8061 FIFO → holding time | 24 states (HWREF 5-3.7.5) | 12 states (SM 5-14) | **24** (HWREF gives the mechanism: 11 × 2 + 2) |
| C10 | 8061 pending bit for data available | prose "bits 4, 6, 7" (5-3.7.7) | Table 5-7: bit 3 | **Resolved: bit 3** (A9L vector 0x2016; emulator) |
| C11 | 8061 HSO channels A-E without T | text and Table 5-6: "will generate" interrupt #1 | Fig 5-14: "if coded with bit 5 set" | **Open, lean Fig 5-14**; every A9L channel-A command sets T |
| C12 | 8061 LSO edge time | < 10 µs at 60 pF (prose) | 200 ns max (AC table) | both are limits; 200 ns is the tested figure |
| C13 | Interrupt entry cost | HWREF cells "?3/23", "2V23" (scan damage) | Pocket C10: 21/23; SM: 8065 `F7` 23 | **Resolved: 21 on-chip stack, 23 off-chip** |
| C14 | Cloud vs Ford, 8061 | Cloud: HSI interrupt on first entry or impending overflow; per-input edge selection; watchdog a 16-bit counter of states (PDF 8-9) | Ford: none of these on the 8061; 4-bit watchdog on the timer chain | **Ford** (Cloud's text matches 8096-style hardware) |
| C15 | 8065 HSI resolution | "+1.8 to +3.6 µs" at 20 MHz | 32-state window; "0 to +4.8 µs" | **32 states** (1.8 µs is 12 states at 20 MHz) |
| C16 | 8061 PSW.I at vectoring and RETI | HWREF Table 5-3: cleared on vectoring, set by RETI | SM 3-123 and SM PDF 26: RETI does not re-enable; SM 5-11: ISRs must DI before POPP; HWREF 6-0/6-8: the 8061 RETI "does not" | **Resolved for SM** on RETI (FACT); vectoring leaves I set (INFERENCE, strong). HWREF 5-48 names SM as the instruction-set authority |
| C17 | 8065 event-counter pins | Table 6-3: "HSI3 thru HSI7 ... #0 thru #4" | Tables 6-10, 6-11, 6-5.9.3: HSI4-7 → #1-#4 | **B** |
| C18 | Alternate timer overflow direction | "^0000 to ^FFFF" (prose) | "^FFFF to ^0000" (Table 6-19) | **B** (an up-counter) |
| C19 | HLOS INJ PW latency | 9-26 DUCE states (pin table) | 9-27 (17-3.8.2) | open by one state; use 27 |
| C20 | 8065 A/D time | Table 1-2: 8.7 µs | ch. 6 and pocket: 174 states, 26.1 µs at 20 MHz | **Resolved: 174 states** (§5.1) |
| C21 | EEC-V crystal | community "24 MHz"; RZASA and NGIC9 re-arm their tick every 250 ticks, which is 1 ms only at 24 MHz | Ford: 8065 20 MHz max (Table 1-2, 6-3, A-8); DUCE EOSC 15-20 MHz, meant to drive the CPU (17-3.4); P3M and CCAQA are 18 MHz by two features, CDAN4/CDAN6/CQAB1 by the tick and a constant whose divisor is not yet traced (§1.3.1) | **18 MHz: P3M, CCAQA (FACT); CDAN4, CDAN6, CQAB1 (INFERENCE, strong). RZASA, NGIC9: 15-20 MHz (INFERENCE), value open (§12.2)**. Only the 250-tick tick of RZASA/NGIC9 reads as 1 ms at 24 MHz, and a 1 ms tick there is an assumption, not a feature |
| C22 | Reset sequence | HWREF: 8061 5 states (`FD`), 8065 12 (`FF`) | Pocket C10: 12 after external reset, 14 after watchdog, both CPUs | **Open, lean HWREF** (it names the microcode sequence) |
| C23 | 8065 edge/mode bit polarity | HWREF 6-5.8.1: 1 = either edge | Pocket B4: 1 = rising edge | **Open, lean B**: P3M sets only HSI5 (0x20) and its handler dispatches on changes in both directions for channels 0, 1, 2, 6, 7 but tests only the level of channel 5 (`runs/p3m-hsi-listing.txt`, 0x40C3-0x4148): INFERENCE. With P3M's HSI mask 0xA1 only HSI0, HSI5 and HSI7 can change; the HSI1, HSI2 and HSI6 branches never run (FACT, P3M-83, P3M-28). EXIT (ABAR0) writes 0x1A = 0x20 (8:22E9), XORs consecutive data bytes for HSI0, 2, 3, 6 and 7 and counts road speed on bit 5 of the byte itself (1:6132-1:616E): with 1 = rising and Table 6-9's rising-edge data rule it counts one pulse a rise, which the emulator reproduces on a drive (abar0-definition/README.md section 12.1): INFERENCE for B. CQAB1 writes 0x1A = 0 (8:2426) and takes different paths for the high and low levels of HSI0 (1:6B80) and HSI7 (1:6AB2), found by XOR of consecutive data bytes (1:6511-651A); that works only if 0 means "either edge", which supports B: INFERENCE ([`v2-groundwork` README](../02-processors/8065/v2-groundwork/README.md) §g.2 #6; CQAB1-44, CQAB1-45) |
| C24 | 8065 I/O status reset value and the meaning of b5 | HWREF: reset 0x48 (Table 6-23, PDF 220); b5 = "time/count read register full", set when the CAM loads the register and "Upon reading data from the register, this bit is cleared" (Fig 6-33 and its bit text, PDF 214-215; 6-5.9.2.4, PDF 175); HSO reset empties the register (6-5.9.10, PDF 181) | Pocket B3 (hr_06): ^68, with the time/count register ^0000. Real modules (FACT, the `0x100_v002 ... .xls` logs read directly: [`runs/sfr100-xls-columns.txt`](./io-timing/runs/sfr100-xls-columns.txt); the same values as `emulator/tests/eec_v_sfr100.rs`): VILE 0x0A = 0x68 in all 128 samples; P3M 0x68 in its first 32 samples (no test that writes 0x0D yet: the logger switched on other tests in rows 5-8, 13-16, 21-28) and 72 later ones, 0xE9 or 0x69 after a test's byte write to 0x0D (b0, b7 on top of 0x68); b5 = 1 in every sample of both. The test program word-reads 0x1C on every pass, ungated (`23da: stw R1c,[R0+41c]`, after the join at 23D5 of the gated test at 239E), before it samples 0x0A at 2424; 0x1C reads 0x0000 in every sample (FACT, `0x100_v002_lst.txt`) | **Open.** FACT: b5 reads 1 at idle and stays 1 right after a word read of the time/count register, on two modules; so the value seen is 0x68, and HWREF's "cleared on read" does not hold for an empty register. Reset value: 0x68 is the only value either module showed, from its first logged pass (after one 0x1C read), and the pocket guide prints ^68: lean 0x68 (INFERENCE). b5's meaning: either its sense is inverted (1 = empty; fits ^68 at reset and the logs) or it only clears after a manual-load load; no ROM decides it, since none of the 40 8065 images reads 0x1C in code ([`runs/scan-8065-c24-c4-c3.txt`](./io-timing/runs/scan-8065-c24-c4-c3.txt)). Settles: silicon, a manual-load slot read with 0x0A read before and after the 0x1C read |
| C29 | 8065 HSO last-slot-used (0x1E) after reset | HWREF Table 6-23 (PDF 220) and 6-5.9.1.3 (PDF 170): cleared (^00); Pocket B3: ^00 | VILE module: the word read of 0x1E (low byte LSU, high byte slot select read as 0xFF) logs 0xFF1F in all 128 samples, i.e. LSU = 0x1F (slot 31, the master timer's slot). The P3M module logs 0xFF00 until a test writes 0x0D, then the slot last used (0x02-0x1C) (FACT, [`runs/sfr100-xls-columns.txt`](./io-timing/runs/sfr100-xls-columns.txt)). The test program's only 0x1E write (2578) is in a gated test | **Open, lean HWREF** (P3M module and both Ford documents agree). Why VILE reads 0x1F is UNKNOWN; candidates: a different silicon revision, or reset's restart of the master timer counted as a write of slot #31 (INFERENCE, weak). Settles: the VILE module's 8065 marking, or a read of 0x1E straight after reset on more modules |
| C25 | 8065 reset values: I/O mask, slot select, HSI holding | HWREF: mask not cleared; slot select ^00; holding indeterminate | Pocket B3: I/O mask ^00; slot select 000y yyyy; holding ^00/^0000 | **Open.** Software initialises them (P3M 0x6670-0x6698) |
| C26 | 8061 watchdog service by a read of 0x05 | HWREF 5-44, SM 5-7: "reference" the address, any mode | SM 5-35 (PDF 267): times out "if software does not write to it"; every Ford example writes | **Open.** The 8065 text says "byte reference" and the emulator's 8065 model accepts reads; the 8061 model counts writes only. No A9L effect (it writes) |
| C27 | 8061 HSI0/HSI1 interrupt edge | HWREF Table 5-6, SM Table 5-5: either direction | HWREF 5-3.11.1: detector "detects the rising-edge"; mask anomaly on "low-to-high" transitions; Cloud: "positive transition" | **Open, lean A** (§4.1). Measured effect on A9L: rate halves, load unchanged |
| C28 | 8065 command slots | PDF 166: "29 General Purpose Time-Slots" | PDF 134 "increased from twelve to thirty", PDF 173 (#0-#29), used-slot-count reset 0x1E = 30 | **30** (three statements and the reset value) |

---

## 11. Reconciliation

### 11.1 Where the three reports differed, and the position taken here

| Item | Reports | Position | Why |
|---|---|---|---|
| Interrupt entry 21/23 states | software and emulator: "not re-read from the scan" | **FACT** | the silicon step read Pocket C10 from scan hr_15 (C13) |
| 8061 PSW.I | silicon: C16 open, lean "not cleared"; emulator: RETI FACT from SM | **RETI does not set I: FACT; vectoring keeps I: INFERENCE (strong)** | SM 3-123 and SM PDF 26 are explicit; HWREF 5-48 defers to SM |
| 8061 HSI0 interrupt edge | silicon: "any edge" FACT; emulator: CONFLICT; software: "no real conflict" | **CONFLICT C27, lean either edge** | two Ford tables say either direction; three other statements say rising; no ROM decides it |
| 8065 watchdog on P3M | software: CONFLICT between SM ("inhibited until written") and the emulator's resets | **No conflict** | P3M writes 0x05 in its RAM-clear loop (`incb R5` at 8:2084, FACT run), which enables the watchdog; its running kick (8:4380) is in the tick ISR, which does not run without 8065 interrupts (FACT listing; INFERENCE for the cause) |
| 8065 I/O status reset | silicon: prefer HWREF 0x48; last commit here: 0x68 resolved | **Open (C24)**: 0x68 is the observed idle value (FACT), lean 0x68 at reset; b5's meaning is a CONFLICT | the module logs show b5 = 1 after an ungated word read of 0x1C on every pass, so they test HWREF's b5 rule, not only its reset value; the emulator (`bus65.rs:285-298`) and `eec_v_core.rs:301-302` use the observed 0x68 |
| EI latency (D5) | emulator report: one instruction late | **No difference** | on Ford's polling rule the emulator's holdoff 3 is what SM 3-67 says (§2.7) |
| DUCE crystal | software: UNKNOWN | **the CPU crystal**: design intent FACT (HWREF 17-3.4, PDF 407), boards INFERENCE (strong) | both 8061 HLOS counts give 20.0 ms at the image's own crystal; board confirmation in §12.1 |
| CART character | silicon: 10-bit bytes in a 24-bit slot; emulator: `UART_BITS` 11 | **both right** | CART-mode slot bytes are 10 bits (slot bits 3-12, 13-22); 11 bits (2 stop) is UART mode (HWREF ch. 16) |
| 8065 IOS b1 in the emulator | bus65.rs comment: never sets | **it can set** (D20) | 11 FIFO + 1 holding = 12 reaches the threshold |
| Rounding | silicon: 8065 watchdog 24.57 ms, VFSCLK 46.29 kHz | **24.58 ms, 46.30 kHz** | 122,880 × 200 ns = 24.576 ms: Ford itself prints 24.57 (HWREF Table 6-8, PDF 157, truncated) and 24.58 (Pocket B3), so the report copied Ford; 20 MHz / 432 = 46.296 kHz |

### 11.2 Statements elsewhere in the corpus that this work contradicts

Fixed or marked in this commit (each points here):

| File | Was | Now |
|---|---|---|
| `00-index/CROSS-REFERENCE.md` §2 | M-Bus AC row "AC figure A-2 qualitative"; 8061 master timer "tick every **36** states"; HSI FIFO "11 (VERIFY Ford)"; 8065 CAM "30 + 4 event counters"; 8065 A/D "8.7 vs 26.1 µs CONFLICT"; 8061 max clock "~15-18 MHz class"; 8065 watchdog "P" | AC Tables A-5..A-8 (§7.3); 12 states (= 36/f); 11 + holding (HWREF); 30 command slots of which #26-#29 can be counters; 174 states; 5-18 MHz; 122,880-131,072 states |
| `05-hardware-io/technical-notes.md` | 8061 A/D "exact µs UNKNOWN"; Cloud's HSI first-entry/overflow interrupt as a plain statement; FIFO "11-deep" only; A/D "pending silicon doc" | 176 states (FACT); Cloud claim marked CONFLICT C14; 11 + holding = 12 events; 13 channels FACT (HWREF) |
| `05-hardware-io/tables.md` | IOS bit 1 "HSI input overflow"; HSI mask "Edge enables"; §7 without A/D time, watchdog or holding register | "potential overflow (≥ 8 of 11)"; capture enables; §7 rows added |
| `02-processors/8061/README.md` | "HSI (11-deep FIFO)"; no watchdog period, HSO lead or interrupt entry cost | 11 + holding; watchdog, lead, entry cost and capture spacing in states |
| `02-processors/8061/tables.md` §4.1 | "1 count = **36 states**" | 12 states (= 36 crystal periods) |
| `00-index/CONFLICTS.md` CF-TIMER, CF-CLK65, CF-ADC65; `CROSS-REFERENCE.md` §4.2 and conflict summary | 8065 tick open; 8.7 µs open; HSI FIFO "VERIFY"; "+1 every 36 states" | 32-state 8065 tick; 174 states; 12 events; 12 states |
| `02-processors/8065/README.md` | HSO "30 (+ 4 event counters)"; 24 MHz as a plain alternative; "Full electrical timing: not fully re-tabulated" | 30 command slots (#26-#29 dual use); C21; timing in this page |
| `02-processors/8065/technical-notes.md` §2.3, `tables.md`, `open-questions.md` C2, `emulator-deltas.md` #26 | 8.7 vs 26.1 µs open | resolved: 174 states |
| `02-processors/8061/technical-notes.md` §4.4, §5.6, §6.2; `interrupt-vector.md` | watchdog reset "14 states" as FACT; 15 MHz MBus table cells; A/D start-on-write "INFERENCE" | C22 marked; table marked CONFLICT with §7.3; start-on-write FACT (HWREF 5-3.10.1) |
| `05-hardware-io/hsi-sti-sto.md` line 35 and its row C20 | "whether the total is 11 or 12 is UNKNOWN (C20)"; its local id C20 reads like this page's C20 | 12 events, FACT (HWREF 5-3.7.5); the id clash noted |
| `08-emulator-notes/interrupt-and-timer-model.md` (FIFO pop path) | HSI pop "UNKNOWN micro-order" | FACT: time word 0x0E first, then data 0x0D, the data read pops (HWREF 5-3.7.4, PDF 81) |
| `08-emulator-notes/readiness-report.md` (open items table) | HSI FIFO depth "Documented with verify tags" | 11 + holding = 12 events (FACT); edge CONFLICT C27 |
| `02-processors/8065/technical-notes.md` (BeagleBone note) | "12–24 MHz" with no mark | marked as a community figure against Ford's ranges, C21 |
| `00-index/CONFLICTS.md` CF-CLK65; `02-processors/8065/technical-notes.md` (clock note), `emulator-deltas.md` #19, `open-questions.md` C5, `sources.md` item 5, `tables.md` (clock rows); `01-eec-iv-system/technical-notes.md` (crystal UNKNOWN) | EEC-V crystal "not yet done" / "20 vs 24 MHz" / UNKNOWN for every family | the per-strategy result of §1.3.1 |

Not edited from this branch (the first three arrived on main with merge `a7afb11`, after the base
commit; fix after merging). The first three were fixed on main in `268460b` (2026-11-21); the
fourth is still open:
- `05-hardware-io/boards/eec-iv/rom-demand.md` §1 quotes A9L's tick as `ad3w Re,R54,1a1`; the A9L
  listing has `ad3w Re,R6,1a1` at 0x25BD (FACT, A9L).
- `05-hardware-io/boards/eec-iv/README.md` row 4 says whether the DCL baud rate scales with the
  crystal "depends on the CART's clock source, which is UNKNOWN". HWREF §16-3.2.3 settles it: the
  CART has its own 4.9152 MHz crystal, so the baud rate does not scale; the strategy's tick-based
  timeouts around the link do (§1.4, §9.4).
- rom-demand §1 states the tick rule as 36/f without saying it is the 8061 rule (8065: 96/f).
- `emulator/docs/plans/eec-v.md` (left to the emulator plan's owner; this branch changes no emulator files): P4 and K9
  call the EEC-V crystal UNKNOWN and the line under "Crystal and timing" says the same. The ROMs give 18 MHz for
  P3M and CCAQA (FACT), CDAN4, CDAN6 and CQAB1 (INFERENCE, strong), and 15-20 MHz for RZASA and NGIC9 (§1.3.1).

---

## 12. Open questions

### 12.1 UNKNOWN: no document or ROM on disk settles these

| Item | Why the documents and ROMs do not settle it | What settles it |
|---|---|---|
| 8065 BIDI write-to-read wait, 12 or 32 states (C7, lean 32) | Ford gives both | bench test |
| 8061 CAM contents after reset (C8) | Ford gives both | bench test |
| 8061 HSO channels A-E without T (C11, lean no interrupt) | Ford gives both; ROMs always set T | bench test |
| 8061 HSI0/HSI1 interrupt edge (C27, lean either) | Ford gives both; A9L works either way | logic-analyser capture: PIP edge against the next fetch from the HSI0 vector on a running module |
| 8061 watchdog serviced by a read of 0x05 (C26) | Ford gives both | silicon, or an image whose only 0x05 references are reads that runs on a module |
| Reset sequence 5/12 vs 12/14 states (C22, lean HWREF) | HWREF and pocket differ | bench timing from RESET rise (or watchdog expiry) to the first fetch at 0x2000 |
| 8065 edge/mode polarity (C23, lean pocket) | HWREF and pocket differ; P3M and CQAB1 fit the pocket guide by inference only (C23) | bench test |
| 8065 I/O mask, slot select, HSI holding after reset (C25) | HWREF and pocket differ; ROMs initialise them | silicon read straight after reset |
| 8065 IOS reset value and the meaning of b5 (C24) | HWREF says 0x48 and "cleared on read"; the pocket guide says ^68; two modules read b5 = 1 at idle and right after a 0x1C read; no 8065 image on disk reads 0x1C in code | silicon: a manual-load slot read, with 0x0A read before and after the 0x1C read; and 0x0A read as the first instruction after reset |
| 8065 last-slot-used after reset on the VILE module (C29) | HWREF, the pocket guide and the P3M module give 0x00; VILE reads 0x1F | the VILE module's 8065 marking, or 0x1E read straight after reset on more modules |
| 8065 HSI FIFO: whether the next entry moves in after a data read of 0x0D with no time read (§2.3) | HWREF says nothing moves in until both are read; every 8065 boot flush reads 0x0D alone and needs the entry to pop | silicon: queue two HSI events, read 0x0D twice with no 0x0E read, and watch IOS b2 and the data |
| 8065 byte read of word-only 0x10, 0x18 or 0x06 (§7.1) | HWREF Table 6-5 marks them word only and gives no byte-read result for the 8065; CDAN4, CDAN6, CQAB1 and RZASA read 0x10 and 0x18 by byte and need the real low byte; NGIC9 reads 0x18 once; RZASA reads 0x06 once | silicon: byte-read 0x10, 0x18 and 0x06 with known pending bits, output states and timer value |
| 8065 T bit on HSO codes 0x10-0x15 (C4, lean yes) | Ford gives both; no image on disk enables those codes (every HSO mask #2 value is 0x0040/0x00C0/0x01C0/0x8040) | bench test |
| 8065 opposite-command cancel in the same tick | the 8065 text gives only slot clear | bench test |
| 8061: which level wins when one tick holds opposite commands written out of slot order | HWREF gives slot-order processing, not the order within a tick | silicon |
| 8061: two HSI edges less than 16 states apart: merged or queued | HWREF gives only the rate | silicon |
| Odd-address word access inside the register file (< 0x100) | SM 5-34 covers external memory only | silicon, or a ROM that does it |
| EBC (81C66) registers and timing | HWREF ch. 18 "To Be Supplied" (PDF 5); SM ch. 9 "currently unavailable" (PDF 439); only the window 0x0F00-0x0F3F is on disk (SM Table D-5, PDF 477) | the *EEC Bus Controller (EBC) Functional Specification* (listed in SM references, PDF 14), not on disk |
| DUCE crystal on a real board (INFERENCE: = CPU crystal) | no DUCE-board photo or netlist on disk | a photo or netlist of an SMD-331/333 or CBAZ0/CZAJL board |
| Ford-recounted instruction times vs silicon (D2 size on hardware; A9L 6000 RPM WOT load ≥ 100 %) | the SM table is the only timing source; no hardware trace | a J3 capture, or an LSO6 kick train / pass marker against RPM on a real module |
| Pin functions of LSO, BIDI and DUCE bits outside A9L, and of ANY1/X1L HSO8 (a 160 Hz output, §8.2) | named only in A9L's listing header; the change rates and waveforms are FACT from the write sites and runs | each module's connector map |

### 12.2 ROM traces: done in this pass, and not finished

Each of these is decided by a ROM or a run on disk, so none is UNKNOWN. Done in this pass:

| Item | Result | Where |
|---|---|---|
| Crystal of each 8065 image (C21) | 18 MHz: P3M, CCAQA (FACT), CDAN4, CDAN6, CQAB1 (INFERENCE, strong); RZASA, NGIC9 15-20 MHz (INFERENCE) | §1.3.1, [`runs/eecv-crystal.txt`](./io-timing/runs/eecv-crystal.txt) |
| P3M tick, HSO queue, ports, A/D schedule, watchdog site | all sites from the tick ISR (0x4152) and the HSI0 path; rates INFERENCE without the 8065 interrupt model | §8.2 P3M |
| P3M kick count by PC | 85,920 RAM clear + 314 RAM test + 400 A/D high-byte reads = 86,634 | [`runs/p3m-kick-pcs.txt`](./io-timing/runs/p3m-kick-pcs.txt) |
| 8065 IOS b5 after a manual-load read (C24) | no image on disk reads 0x1C in code; it moves to §12.1 (silicon) | [`runs/scan-8065-c24-c4-c3.txt`](./io-timing/runs/scan-8065-c24-c4-c3.txt) |
| 8065 T bit on codes 0x10-0x15 (C4) | no image enables those codes; moves to §12.1 | same file |
| 8065 alternate-timer pins (C3) as seen by software | no image writes LSU in code; the documents decide it (C3) | same file |
| ANY1 / X1L HSO8 | a 160 Hz set/clear output (ANY1), set-only every 6.25 ms (X1L); what it drives moves to §12.1 (connector map) | §8.2 ANY1, X1L |
| Size of D2 | measured by the Ford recount: code runs 15-19 % fast against the timer (ford/emu 1.15-1.19 in every log) | §8.0, D2 |
| DZA1 DCL frame time | CART time is set by the CART's own crystal: start-up CCR 0x90 (2400 baud, FLR reset 0x0F) gives (2 + 15) × 24 / 2400 = 170 ms frames; later frames use FLR = length nibble + 1 (FLR write at `5388`, as X1L) | FACT listing (CZAJL 2147-2152, 5372-538D); arithmetic INFERENCE |

Not finished (named in the commit and the summary; each one blocks a "complete" claim for its row):

| Item | Reached so far | What finishes it |
|---|---|---|
| RZASA and NGIC9 crystal: a time feature besides the tick | tick 250 ticks (RZASA 8-cylinder table 281); no ticks-per-second constant; the P3M tick-ISR constants (0x2EE, 0x3AA, 0x177) have no counterpart in their tick ISRs (nor in CDAN4's) | trace the PIP period to RPM in each (HSI0 vector stubs 0x20A8 NGIC9, 0x20CC RZASA) and read its constant |
| CDAN4, CDAN6, CQAB1: the divisor of 187,496 | `[Rfc+35b] × [Re6+f4] / 480` (1:d4d2-d4e7) | trace [Re6+f4] to its writer; a time or an RPM word makes the row FACT |
| ZA0 and ANTI list-C entry at idle: which input selects list C | ZA0 sets R2A.5 at 2C12 after: Re1.7 clear, R2A.2 set, [R72+A2] high byte ≥ 0x18, [R72+D0] high byte ≥ 4, R2A.3 clear, [Rf6+F] / Re7.7, and [Rf2+2] = 0 or [R78+FD] ≤ [Rf6+72] (FACT, listing 2BD3-2C12). ANTI's chain (2B4B-2B88) has the same shape: [R6C+8C] high ≥ 4, R2A.2, [R6A+AA] high ≥ 0x18, R2A.3 clear, then list C if HSI mask bit 5 is clear (`jnb B5,Rc` @2B7A) or [R70+6F] ≤ [Rf6+84] (FACT). So list C is a timed condition plus one byte at or below a calibration threshold, not necessarily a self-test request. No direct indexed store writes ZA0's [R72+A2] or [R72+D0] (only `stw R0,[R72+d0]` @D00D clears one): they are updated through a pointer (INFERENCE) | find the pointer-driven writers of [R72+A2]/[R72+D0] and the writers of [R78+FD] (ZA0) and [R70+6F] (ANTI) |
| DZA1 instability at 3000 and 6000 RPM: real or stimulus | 3000: tick starvation by long HSI0 ISRs; 6000: re-initialisation at 2444 on R2A.6, Ree.7, Re1.7 (§8.2) | setters found (FACT, listing): Re1.7 at 6D17 when counter Raa ≥ [Rfa+46]; Ree.7 at 707B when routine 71B4 returns carry and R4E.1 is set; R2A.6 at 39CE in the start-up path (as ZA0 4134). Next: what Raa counts and what 71B4 tests, then a run with an EDIS-8 plant that has CID and RPM-consistent sensors |

---

### 12.3 A9L: a watchdog reset in KOER's goose (boost build, 2026-11-26)

`routines_run_back_to_back` (emulator `tests/routines_a9l.rs`) runs A9L's `koer` routine after
`stall`. In its goose (60 % throttle for 1 s in neutral) the engine reaches about 5800 rpm while
the module is sending STO, and the module takes a watchdog reset. Run trace:
[`runs/a9l-koer-goose-watchdog.txt`](./io-timing/runs/a9l-koer-goose-watchdog.txt). FACT (run, A9L
code at 0x3440-0x3457), unless marked.

- **The chain.** The STO generator in the 1 ms tick ISR (§8.2 A9L) at 0x3440: with STO active
  (Rd6.3) and `Sto_holdoff` (Rd8.0) set, it sets Rd8.4, masks HSI0 (`an2b R8,7f` at 0x3449,
  INT_Mask 0xA1 → 0x21), clears Rd8.0 and leaves the ISR without re-arming the tick (`sjmp 352e`).
  The next HSO1 entry, with Rd8.4 set, clears it and unmasks HSI0 (`orb R8,80` at 0x3457).
- **What broke it.** Two command 0x2A events sat in the CAM one timer count apart (0xD827 and
  0xD828: the tick's re-arm and an STO edge, both on the HSO1 vector). At about 100 % interrupt
  load (§8.2: 103 % with Ford's times at 6000 rpm WOT) the ISR was entered after both had fired,
  and the 8061's single pending bit made them one entry. That entry took the holdoff path; nothing
  else was armed on HSO1, so the CAM drained, INT_Mask stayed 0x21, no tick ran and nothing
  kicked the watchdog (`incb R5` is in the tick, @2701). 49,152 states later the module reset.
- **Not the emulator's timing.** The emulator runs code 15-19 % fast against Ford's state times
  (D2, §8.0), so the hardware would be under more load, not less. The merge is the documented
  behaviour of one pending bit per source (§2.7). INFERENCE: the same race is possible on a module
  whenever an STO edge lands within the interrupt latency of the tick, which needs the interrupt
  load of a free-revving engine near its limiter while codes are being sent.
- **Before and after.** The reset happened with the plant's fuel accounting before and after the
  boost build's static-injector fix (`emulator/src/engine.rs`, an injector open 95 % of a cycle
  flows for its open time). Before, KOER's codes still came out as pass after it; after, the
  module resets again 0.7 s later and the code read is the bare separator (10). The test pins the
  reset and the cut-short codes by name.
- **Open.** Whether a real A9L module does this: a scope on LSO6 (the kick pulse) during a KOER
  goose to the limiter would show it.

## 13. Sources and evidence

**Primary documents** (`research/10-sources/`): HWREF (and its two byte-identical copies), SM, the
pocket guide scans `EEC-IV_hbook/` (hr_06 B2/B3, hr_07 B4/B5, hr_15 C10 used here), Cloud
`ford_eectch98.pdf` / `eectch98.pdf`, `8096_user_manual.pdf`, `MCS96.pdf` and `Using8096.pdf` (ISA
shape only; their peripherals differ and are not used for any figure here).

**ROMs and listings:** A9L listing `emulator/testdata/A9L_lst.txt`; images beside
their ledgers, `research/09-calibrations/<strategy>/roms/` (A9L in GUFB, ANY1 in 58665f2f, X1L in
b35a6967, ZA0 in CBAZA, DZA1 in CZAJL, DC in 3f861e08, ANTI in GHAJ0, P3M in P3MA); sfr-0x100 test programs and real-module logs under
`research/09-calibrations/roms/test-programs/sfr-0x100/`.

**Corpus pages used:** [`hsi-sti-sto.md`](./hsi-sti-sto.md) and
[`hsi-koeo-research/`](./hsi-koeo-research/) (8061 HSI/HSO/LSO rules, A9L ports),
[`engine-sim-a9l.md`](./engine-sim-a9l.md), [`edis-native/README.md`](./edis-native/README.md),
[`../06-diagnostics/dcl-research/cart-register-map.md`](../06-diagnostics/dcl-research/cart-register-map.md)
and [`dcl-by-strategy.md`](../06-diagnostics/dcl-research/dcl-by-strategy.md),
[`../03-instruction-set/interrupt-vector.md`](../03-instruction-set/interrupt-vector.md),
[`../02-processors/8061/`](../02-processors/8061/), [`../02-processors/8065/`](../02-processors/8065/),
rom-demand (on main since `a7afb11`).

**Evidence produced for this page** ([`io-timing/`](./io-timing/)):

| File | What it is |
|---|---|
| `reports/silicon.md`, `software.md`, `emulator.md` | the three research reports (archived inputs; this page reconciles them) |
| `runs/sw-<image>_idle.txt`, `sw-<image>_load6000.txt`, `sw-A9L_load6000_rising.txt`, `sw-ANTI_load4500.txt` | profiler runs at idle and at the load points |
| `runs/sweep/` | 2000-5000 RPM sweep, seven images |
| `runs/lists/` | which background list ran (list-A-only and list-C-only task markers) |
| `runs/sw-DZA1_3000_trap.txt`, `sw-DZA1_6000_trap.txt`, `sw-DZA1_3000_gate.txt` | DZA1 instability traces (trap logs start at the trapped PC; the command was the sweep command plus `--trap <pc>`) |
| `runs/sw-<image>_idle_dcl.txt` (+ `.err`) | DCL handshake and CART frame runs (ANY1, X1L, ZA0) |
| `runs/pass-summary.txt` | background pass table (`pass.py` over the logs) |
| `runs/sw-P3M_eec-run_2s.txt` | `eec-run --seconds 2` on P3M |
| `runs/p3m-intmask-listing.txt`, `p3m-hsi-listing.txt` | P3M vector table, mask set-up, HSI handler, manual-load reservations |
| `runs/sfrscan-8065.txt` | byte-pattern scan of 40 8065 images for 0x1A/0x1B/0x1E accesses (raw matches) |
| `runs/eecv-crystal.txt` | 8065 crystal features per image: tick re-arm listings, ticks-per-second constants, HLOS counts (§1.3.1) |
| `runs/p3m-kick-pcs.txt` | P3M watchdog references by PC over the same 2 s run (`kickpc`) |
| `runs/scan-8065-c24-c4-c3.txt` | linear-decode scans of the 40 8065 images: 0x1C reads, HSO mask #2 values, LSU writes, with how each match was checked |
| `runs/sfr100-xls-columns.txt` | the sfr-0x100 module logs read directly (xlrd): SFR 0x0A, 0x1C, 0x1E, 0x18 columns |
| `tools/kickpc/` | `kickpc` (watchdog references per PC) and `regpeek` (register words after a headless run), over `eec-emu` |
| `runs/mutation/` | constant-mutation diffs (`M*.diff`), failing tests per run (`summary-w1..3.txt`), baseline and ledger reruns |
| `tools/iotiming/` | the profiler crate (depends on `emulator/` by relative path) |
| `tools/scripts/` | `runs.sh`, `sweep.sh` (batch runs), `pass.py`, `summ.py`, `table.py` (summaries), `dispatch.py` (finds the background dispatcher), `around.sh` (listing context), `sfrscan.py`, `pg.sh`, `page.sh` (PDF page lookup), `mutate.sh`; for the 8065 work `disall.sh` (linear 8065 disassembly of every bank), `tps.py` (ticks-per-second constants), `divk.py` (32-bit dividends before a division), `o2a.py` (file offset to bank:address), `xls_dump.py`, `xls_seq.py` (module logs) |
