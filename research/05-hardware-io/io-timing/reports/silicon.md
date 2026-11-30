> **Archived input to [`../../io-timing.md`](../../io-timing.md).** Research report on the silicon documents (HWREF, SM, pocket guide, Cloud) and two 8065 ROM checks, written 2026-11-21 against main `3ac0a0a`. The reference page is the reconciled position: where this report and `io-timing.md` differ, `io-timing.md` the Reconciliation section (§11) says which statement holds and why. Paths: `<repo>` is the repository root; `<work>` and `<scratch>` were the research working directories, and files under them other than the run logs and tools copied to [`../runs/`](../runs/) and [`../tools/`](../tools/) were not kept (page renders, `pdftotext` extracts, listing caches); [`../tools/scripts/pg.sh`](../tools/scripts/pg.sh) and `page.sh` regenerate the page lookups from a `pdftotext -layout` extract. Branch `hw-boards`, cited below as `git show hw-boards:...`, was merged into main as `a7afb11` and deleted; its files are now at `research/05-hardware-io/boards/` on main.

# 8061 / 8065 I/O ports and timing, from the silicon documents

Scope: the on-chip I/O of the 8061 and the 8065 side by side (crystal and state time, master I/O
timer, HSO, HSI, LSO, bidirectional port, A/D, interrupts, watchdog, I/O status register), the
MBus and J3 timing, and the companion chips (8361, 8762/8763/87C66, 6303, 81C61/62/65/66, CART,
DUCE/HLOS). Research only; nothing in the repository was changed.

## How claims are labelled and cited

- **FACT**: stated in a Ford document (page given), read from a ROM byte or listing, or seen in a
  saved run.
- **INFERENCE**: worked out from FACTs; the reasoning or arithmetic is shown.
- **CONFLICT**: two primary statements disagree. The preferred reading and the reason are given.
- **UNKNOWN**: no document or ROM on disk settles it. What would settle it is given.

| Key | Document | Page rule |
|---|---|---|
| HWREF | `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` (Ford, Feb 1989). Byte-identical to `EEC-IV_Custom_IC_Architecture.pdf` and to `8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` (checked with `cmp`) | Ford page 5-N = PDF 56+N; 6-N = PDF 132+N; A-N = PDF 450+N; chapters 8-17 cited by PDF page |
| SM | `research/10-sources/EEC-IV_Software_Manual.pdf` (Ford, May 1990) | Ford 5-N = PDF 232+N; Ford 6-N = PDF 274+N (6-47 = PDF 321) |
| Cloud | `research/10-sources/ford_eectch98.pdf` (T. Cloud, 1998) | PDF page |
| A9L | `emulator/testdata/A9L_lst.txt` (8061 listing) | address |
| P3M | `research/09-calibrations/roms/public/eec-iv/mercury64/KID2/P3M.bin`, an 8065 image (single 56 KB bank, file offset 0 = 0x2000) | address; listing saved in `runs/p3m-intmask-listing.txt` next to this file |
| rom-demand | `git show hw-boards:research/05-hardware-io/boards/eec-iv/rom-demand.md` | section |
| Pocket | Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide* (Jan 1991 first edition per `02-processors/8061/sources.md`), scans `research/10-sources/EEC-IV_hbook/EEC-IV-hr_NN-m.jpg`; each scan is a two-page spread | printed page label (A6, B3, C10, …) and scan number |

The pocket guide is two years later than HWREF (Feb 1989). Where the two disagree on a reset value
or a bit polarity, the pocket guide may describe later silicon; that is noted per item.

Tables were read from rendered page images where the text layer is garbled (HWREF PDF 17, 68, 95,
102, 113, 114, 147, 171, 181, 205, 207, 209, 220, 357, 408, 505-508). Prose bit numbers in HWREF
chapter 6 are wrong in several places; where a table or figure, a reset value and a ROM agree,
that reading is preferred and the prose is listed as a CONFLICT (section 15).

---

## 1. Crystal, machine state, and how every figure scales

### 1.1 The rules

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Crystal / clock range | 5-18 MHz | 7.5-20 MHz | FACT: HWREF 5-8 (PDF 64), Table 5-1 (PDF 62); Table 6-3 (PDF 141), 6-24 (PDF 156) |
| 8063 (pilot part, not production) | — | 5-18 MHz | FACT: HWREF Table 6-29 (PDF 241) |
| Machine state (= "clock period", "state time") | 3 / f_xtal | 3 / f_xtal | FACT: HWREF Table 5-4 note 1 (PDF 75); Table 6-8 note 1 (PDF 157) |
| Internal clocks | 2 non-overlapping phases φ1, φ2 | 4 non-overlapping phases φ1-φ4; φ2 is output as SCLK (expander mode) and is the STB timing | FACT: HWREF 5-3.5 (PDF 74); 6-5.7 (PDF 156) |
| STB low pulse | about one crystal period | same | FACT: HWREF Table 5-1 (PDF 62); Table 6-3 (PDF 141) |
| Master I/O timer tick | 12 states = 36 / f | 32 states = 96 / f | FACT: HWREF 5-3.6 (PDF 77); 6-5.9.4 (PDF 178), Table 6-8 note 2 |
| HSO / HSI resolution | 12 states | 32 states | FACT: HWREF 5-3.8.5 (PDF 85); 6-5.8.6 (PDF 163), 6-5.9.9 (PDF 181) |
| A/D conversion | 176 states | 174 states | FACT: HWREF Table 5-4 note 6; Table 6-8 note 6, Fig 6-31 (PDF 207) |
| Watchdog window | 46,080-49,152 states | 122,880-131,072 states | FACT: HWREF Table 5-4 notes 4-5; Table 6-8 notes 4-5 |
| Oscillator start-up | about 100 ms at 25 °C | — | FACT: HWREF 5-3.5 (PDF 74) |
| Crystal load capacitors | 15 pF to ground on each XTAL pin; XTAL pin capacitance 2-5 pF; external clock edges ≤30 ns, XTAL2 floated | same edge rule | FACT: HWREF 5-3.5 (PDF 74-75); Table 6-3 (PDF 141) |

The 36/f tick rule in rom-demand §1 is the 8061 rule. The 8065 tick is 96/f. INFERENCE (from the
two rows above).

### 1.2 Scaled values at the crystals in use

FACT for the rows Ford tabulates (HWREF Table 5-4, PDF 75; Table 6-8, PDF 157). INFERENCE for the
other cells: the same formula, computed here. Cells outside the part's crystal range are marked
"out of range".

| Figure | 12 MHz | 15 MHz | 18 MHz | 20 MHz |
|---|---|---|---|---|
| Machine state (both) | 250 ns | 200 ns | 166.7 ns | 150 ns |
| MBus byte rate, f/3 (both; HWREF A-4, PDF 457) | 4.0 MB/s | 5.0 MB/s | 6.0 MB/s | 6.67 MB/s (8065 only) |
| **8061** timer tick (12 states) | 3.0 µs | 2.4 µs | 2.0 µs | out of range |
| **8061** timer wrap (65,536 ticks = 786,432 states) | 196.61 ms | 157.29 ms | 131.07 ms | out of range |
| **8061** watchdog min / max | 11.52 / 12.29 ms | 9.22 / 9.83 ms | 7.68 / 8.19 ms | out of range |
| **8061** A/D (176 states) | 44.0 µs | 35.2 µs | 29.3 µs | out of range |
| **8061** HSI minimum pulse (2 states) | 0.50 µs | 0.40 µs | 0.33 µs | out of range |
| **8061** HSI max capture rate (1 per 16 states) | 4.0 µs | 3.2 µs | 2.67 µs | out of range |
| **8065** timer tick (32 states) | 8.0 µs | 6.4 µs | 5.33 µs | 4.8 µs |
| **8065** 24-bit timer wrap (2^24 ticks = 536,870,912 states) | 134.22 s | 107.37 s | 89.48 s | 80.53 s |
| **8065** low-16-bit wrap (HSO/HSI tag horizon, 65,536 ticks) | 524.3 ms | 419.4 ms | 349.5 ms | 314.6 ms |
| **8065** watchdog min / max | 30.72 / 32.77 ms | 24.58 / 26.21 ms | 20.48 / 21.85 ms | 18.43 / 19.66 ms |
| **8065** A/D (174 states) | 43.5 µs | 34.8 µs | 29.0 µs | 26.1 µs |
| **8065** HSI minimum pulse and max capture rate (32 states) | 8.0 µs | 6.4 µs | 5.33 µs | 4.8 µs |

Scaling rule (INFERENCE): every on-chip time is a fixed number of machine states, so it scales by
3/f. A strategy built for one crystal and run on another is off by the crystal ratio in every
timer-based quantity (rom-demand §1 gives ×1.2 for 15→18 MHz; FACT there for CBAZ0 and CZAW0
existing in both builds).

### 1.3 Which crystal each strategy expects

FACT (rom-demand §1, from the 1 ms software tick and the RPM-constant table in each image; runs
saved on branch hw-boards):
- **12 MHz** (3.0 µs tick): 87DA, 90DA, VP1, L2L, EFI-SD8A 8SD, DC/DE, LUX0 DA1/DB1 (a calibration
  byte selects 12 or 15 MHz; all shipped calibrations select 12), 0DDB, T23B, LA, LB2.
- **15 MHz** (2.4 µs): all other images with a K table (GUFB family, GURE, GSALC/GSALI, ANY1, X1L,
  M0M2, C1A1, LHBL, ELK1, BAN1, A1C, SUB2, JOY0, 300M, AHACA/B, CBAZA, CBAZ0 P5X0, CZAW0 T4J1,
  VET1, GHAJ0 ANTI, 91DA, 93DA, T23A, AA).
- **18 MHz** (2.0 µs): CBAZ0 HUG2, CZAW0 W4D2, CZAJL DZA1.
- **20 MHz** is the 8065 maximum (HWREF Table 1-2, PDF 17). No 8065 crystal survey is on disk.
- CONFLICT: "24 MHz" for EEC-V is a community claim (`02-processors/8065/technical-notes.md`
  §2.3) against Ford's 20 MHz limit (FACT). Which crystal each EEC-V image was built for is
  ROM-decidable (the 8065 version of rom-demand's 1 ms tick and K-table search, with the 96/f
  tick) but that search was not part of this step.

### 1.4 Clocks that do not come from the CPU crystal

| Device | Clock | Source |
|---|---|---|
| CART (81C62, 81C65) | its own 4.9152 MHz ±200 Hz crystal; baud rates are fixed divisions of it and do not scale with the CPU crystal | FACT: HWREF §16-3.2.3 (PDF 356), features (PDF 347-348) |
| DUCE (81C65, 81C66) | its own oscillator EOSC, 15-20 MHz; DUCE state = 3/f_EOSC. A buffered copy (BXTAL, same frequency, 35-60 % duty) is provided "for driving the CPU" | FACT: HWREF ch. 17 (PDF 399-403, Table 17-3 PDF 408) |
| CART/UART test mode | 76,800 bit/s test baud | FACT: HWREF §16-8 (PDF 386-387) |

INFERENCE: on a board that clocks the 8065 from the DUCE BXTAL output, the CPU and DUCE run from
the same crystal. The board netlists on branch hw-boards would show which boards do this.

---

## 2. Master I/O timer (and the 8065 alternate timer)

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Width | 16 bits | 24 bits (low 16 bits are CAM time-slot #31; high 8 bits at 0x0013) | FACT: HWREF 5-3.6 (PDF 77); 6-5.9.4 (PDF 178) |
| Clock / prescale | once every 12 states (36/f) | once every 32 states (96/f) | FACT: same |
| Address | 0x0006-0x0007, **word read only** (byte read returns 0xFF) | low word 0x0006-0x0007 (word read); 0x0013 high byte (byte read/write) | FACT: HWREF Table 5-2 (PDF 68); Table 6-5 (PDF 147) |
| Writable | no; writes are ignored | yes, only with LSU (0x001E) bit 5 "MTW" set: low 16 bits through a manual-load CAM write of slot 0x1F, high byte by writing 0x0013 | FACT: HWREF 5-3.6; Table 6-13 (PDF 170), 6-5.9.4 |
| Overflow interrupt | yes: 0xFFFF→0x0000 sets pending bit 1, vector 0x2012 | **none** (no master-timer overflow source among the 40 interrupts; Table 6-29 "Master I/O Timer Overflow Interrupt: 8063 Yes, 8065 No") | FACT: HWREF 5-3.6, Table 5-7 (PDF 95); Table 6-20 (PDF 209), Table 6-29 (PDF 241) |
| Reset | 0x0000, restarted | 0x000000, restarted | FACT: HWREF Table 5-9 (PDF 102); Table 6-23 (PDF 220) |
| Pause mode | keeps running | keeps running (HSO port unaffected) | FACT: HWREF 5-3.6; 6-5.9.10 |
| Read side effects | none | a read of the low word at 0x0006 blocks interrupt service for the **next** instruction (so 0x0013 can be read next without a rollover in between), except when read by LDSBW/LDZBW direct or used as the source of STB/STW direct | FACT: HWREF 6-5.9.4 (PDF 178), 6-5.15.1 (PDF 212), §6-12 (PDF 238) |
| Software reads vs increment | — | all software reads happen before the increment in the same tick | FACT: HWREF Fig 6-17 note 3 (PDF 182) |
| Watchdog clock | eighth stage of the timer (watchdog counts every 256 ticks) | timer bit 7 overflowing into bit 8 (every 256 ticks) | FACT: HWREF 5-3.13 (PDF 99); 6-5.17, Fig 6-34 (PDF 216) |
| 8063 | — | 16 bits; overflow interrupt at I/O pending bit 6 (OCR "^0000" in the text; HWREF 6-15.6, PDF 243); a 0x0006 read does **not** block interrupts on the 8063 | FACT |

**8065 alternate I/O timer** (FACT, HWREF 6-5.9.5, PDF 178-179; Table 6-13, PDF 170):
- 16 bits, CAM time-slot #30 (slot code 0x1E); read, written or cleared only in manual-load mode;
  permanently write-reserved.
- Clock: internal every 32 states (LSU bit 7 = 0, the reset state), or from an HSI pin edge
  (LSU bit 7 = 1; the pin is HSI2). Edges are rising-only or both, per the HSI edge/mode register.
- Reset: LSU bit 6 enables reset from an HSI pin (HSI3); HSO command 0x11; slot clear (slot-select bit 5);
  or writing zero into slot #30. Reset overrides a clock in the same 32-state sample interval.
- Overflow: 0xFFFF→0x0000 sets I/O pending bit 7, vector 0x203E (priority 23; Table 6-20). The
  prose (PDF 179) says the rollover is "from ^0000 to ^FFFF"; Table 6-19 (PDF 208) says
  "increments from ^FFFF to ^0000". The table is the sensible reading.
- Commands referenced to the alternate timer (HSO command bit 6) that never match stay in the CAM
  and block those slots until cleared or reset (6-5.9.5).
- Pins: HSI2 clocks, HSI3 resets (Table 6-13, SM PDF 321, pocket B5; Tables 6-3 and 6-10 swap them:
  CONFLICT C3, resolved in section 15).

---

## 3. High-speed output (HSO)

### 3.1 Structure and registers

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Output pins | 10: HSO0-HSO9 (40-pin part: HSO5-HSO9 only, pins 29-33). 68-lead: HSO0-HSO9 = pins 13-4 per Cloud's pin table (INFERENCE-grade: HWREF Table 5-1 lost this column in the scan; Cloud's HSI and analog pins agree with HWREF) | 10 pins HSO0-HSO9 (pins 16-10 = HSO0-6, 8 = HSO7, 6 = HSO8, 5 = HSO9); HSOA-HSOF only in I/O expander mode through an external serial-to-parallel register | FACT: HWREF Table 5-1 (PDF 63); Table 6-3 (PDF 142), 6-5.9.6 (PDF 179) |
| Command store | "Carousel Access Memory" (CAM): 12 × 24-bit slots | CAM of 32 × 24-bit slots: TS#0-#25 standard; TS#26-#29 standard or 16-bit event counters #1-#4; TS#30 alternate timer; TS#31 low word of master timer. 30 slots (#0-#29) usable for commands | FACT: HWREF 5-3.8 (PDF 82-83); 6-5.9.2 (PDF 173), Table 6-12 (PDF 169) |
| Input buffer | 24-bit holding buffer: command 0x000D (byte write), time 0x000E-0x000F (word write) | same addresses and access | FACT: HWREF Table 5-2; Table 6-5, 6-5.9.1.1 (PDF 166) |
| Other registers | none | slot select 0x001F, last slot used (LSU) 0x001E, used slot count 0x001B, time/count read 0x001C-0x001D (word read), output state 0x0018-0x0019 (word read; written only through the CAM) | FACT: HWREF Table 6-5 (PDF 147), 6-5.9.1.2-6 |
| Entry format | 8-bit command + 16-bit time tag | same | FACT: HWREF Fig 5-14 (PDF 83); Fig 6-11 (PDF 167) |
| Time compared against | 16-bit master timer | low 16 bits of the master timer, or the alternate timer (command bit 6) | FACT: same |
| Reset | holding buffer cleared, pins low; CAM "Indeterminate" in Table 5-9 but "cleared" in 5-3.8.6 (CONFLICT C8) | CAM, buffer, time/count register emptied; slot select, LSU, state register cleared; all slot flags clear; auto-load mode; pins low | FACT: HWREF Table 5-9 (PDF 102), 5-3.8.6 (PDF 85); Table 6-23 (PDF 220), 6-5.9.10 (PDF 181) |
| Pause mode | runs on | runs on | FACT: same |

### 3.2 Command byte

**8061** (FACT, HWREF Fig 5-14, PDF 83; 5-3.8.1, PDF 83-84; SM Fig 5-9, PDF 249):

| Bits | Meaning |
|---|---|
| b3-b0 | channel: 0x0-0x9 = HSO0-HSO9; 0xA-0xE = no pin (interrupt #1 only, see CONFLICT C11); 0xF = "Output Interrupt #2" |
| b4 | S: 1 = set pin high, 0 = set pin low |
| b5 | T: 1 = raise "Output Interrupt #1" (vector 0x201A) when the command executes |
| b7-b6 | not stored, no effect |

Command 0x2F raises both interrupts (FACT, 5-3.8.1). Interrupt #2 (vector 0x2010) is used by the
Ford calibration console for timing; Ford says not to use it when the console is fitted (FACT,
Table 5-6, PDF 93). A9L uses command 0x2A (channel A, T set) as its 1 ms tick
(`25bd-25c2: HSO_Time = IO_Timer + 1a1; HSO_Cmd = 2a`; FACT, A9L listing).

**8065** (FACT, HWREF Table 6-11 and Fig 6-11, PDF 167):

| Bits | Meaning |
|---|---|
| b4-b0 | channel 0x00-0x1F: 0x00-0x09 HSO0-9; 0x0A-0x0F HSOA-F (expander); 0x10 start timed A/D; 0x11 reset alternate timer; 0x12-0x15 event counter #1-#4 (counting HSI4-HSI7); 0x16-0x1F unassigned (interrupt only) |
| b5 | S/R: pin high or start counter (1); pin low or stop counter (0) |
| b6 | A: time reference is the alternate timer (1) or the master timer (0) |
| b7 | T: raise the matching HSO interrupt (0x00-0x1F → priorities 0-15 and 24-39) |

All 32 codes have an interrupt vector (Table 6-20). Whether T works on codes 0x10-0x15 is
CONFLICT C4 (preferred: yes).

### 3.3 Writing a command

| Step | 8061 | 8065 (auto-load mode) | Source |
|---|---|---|---|
| Check room | I/O status bit 0 = 0 (buffer empty and stack not full). On 40-pin design level "D" parts bit 0 shows the buffer only | IOS bit 7 = 0 (buffer empty); bit 0 = CAM or buffer full; used slot count 0x1B b4-b0 = slots #0-#29 empty and not reserved | FACT: HWREF 5-3.8.2 (PDF 84), Table 5-14 (PDF 124); Table 6-21 (PDF 215, I/O status 0x0A), Table 6-14 (p.6-39, PDF 171, 0x1B), 6-5.9.2.2 (PDF 174); see `08-emulator-notes/audit-2026-11-30-traces.md` §1 |
| Order | time word to 0x0E first, then command byte to 0x0D; the command write starts the transfer | same; the command write starts the transfer even if the time register was not rewritten (so one time can be reused for several commands) | FACT: same |
| Interrupt safety | an ISR that writes in the other order pairs its command with the main program's time; Ford says write time first everywhere or bracket with DI/EI | Ford says bracket every auto-load with DI/EI | FACT: HWREF 5-3.8.2; 6-5.9.2.2 (PDF 175) |
| Buffer to store | SM: "within the next machine state time if the stack is not full" | up to 32 states, into the next empty unreserved slot the carousel pointer reaches | FACT: SM 5-18 (PDF 250); HWREF 6-5.9.2.2 (PDF 174) |
| Status timing | IOS bit 0 set one state after the buffer fills; cleared one state after buffer and stack are both not full | IOS bit 7 cleared when the transfer is done | FACT: HWREF 5-3.8.4 (PDF 85); Table 6-21 |
| Which slot was used | not visible | LSU (0x1E) b4-b0 after IOS bit 7 clears; software can keep it to cancel the command later | FACT: HWREF 6-5.9.1.3 (PDF 170), 6-5.9.2.2 |

**8065 manual-load mode** (FACT, HWREF 6-5.9.2.3, PDF 175-176; Table 6-12, PDF 169):
- Select it with slot-select bit 6 = 1 and bit 7 = 0. Then load time and command, then write
  slot-select with bit 7 = 1 and the slot number in b4-b0. The write lands when the carousel
  reaches that slot.
- Read a slot: bit 6 = 1, bit 7 = 0, slot in b4-b0. The time tag (or count or timer value) is
  latched into 0x1C-0x1D within 32 states and IOS bit 5 sets. The command byte cannot be read.
- Clear a slot: bit 5 = 1 (any reservation state; not slots #30, #31). A read and a clear can be
  combined (read happens first). A clear and a write cannot (the clear happens after the write).
- Reserve a slot: set used-slot-count bit 7, then write the slot. The reservation flag can be
  cleared only by reset. Bit 7 must be cleared afterwards or every later write reserves its slot.
- Before returning to auto-load, clear slot-select bit 5 and used-slot-count bit 7, and wait for
  IOS bit 7 = 0; the buffer cannot be cleared by software (6-5.9.2.4, PDF 177).

### 3.4 Matching, removal, cancellation

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Scan | one slot to the comparator per state; 12 states for all 12 slots = one tick | one slot per state; 32 states for all 32 slots = one tick | FACT: HWREF 5-3.8.3, 5-3.8.5 (PDF 85); 6-5.9.9 (PDF 180-181) |
| Match test | time tag equals the timer | time tag equals the selected timer | FACT: same ("If they match") |
| On match | command decoded and its slot cleared | command decoded, slot cleared, full flag reset; the actions happen in the next state | FACT: same |
| On no match | entry stays | entry rewritten (dynamic cells are refreshed by the carousel) | FACT: same |
| When pins change | only after all 12 slots have been processed, so all pin events of one tick change together | HSO0-9 change at the end of the I/O-expander period, which starts and stops at slot #15 (both operating modes); HSOA-F one state later | FACT: HWREF 5-3.8.3; Fig 6-17 note 2 (PDF 182), 6-5.12.2 (PDF 190) |
| Cancel a pin event | write the opposite pin event for the same time; it takes effect because pins update after the full scan | clear the slot (manual-load mode). The 8065 text gives no opposite-command rule | FACT: HWREF 5-3.8.3 (PDF 85); 6-5.9.6 (PDF 179) |
| Cancel an interrupt | impossible once in the stack, even with an opposite command for the same time | clear the slot; an opposite command does not cancel it | FACT: HWREF §5-9 (PDF 120); 6-5.9.8 (PDF 180) |
| Slot busy with software | — | a slot being written or cleared by software is not processed in that pass; a read happens before processing | FACT: HWREF 6-5.9.9 (PDF 180) |

### 3.5 Latency, resolution, horizon, minimum pulse

| Item | 8061 | 8065 | Label |
|---|---|---|---|
| Compare to pin | up to one tick | up to one tick | FACT: HWREF 5-3.8.4 (PDF 85); 6-5.9.9 (PDF 181) |
| Ford's scheduling rule | time tag = desired count − 1; the command must be in the **holding buffer** at least 2 ticks before the event (in the stack 1 tick before) | same rule, with "in the CAM" | FACT: same |
| Write-to-effect minimum | 2 ticks = 24 states (4.8 µs at 15 MHz) | 2 ticks = 64 states (12.8 µs at 15 MHz, 9.6 µs at 20 MHz), plus up to 32 states buffer-to-CAM | INFERENCE from the rule above |
| Interrupt from a command | one state after the command is decoded | one state after execution | FACT: HWREF 5-3.8.4; 6-5.9.8 (PDF 180) |
| Timed A/D start | — | conversion starts one state after the HSO executes command 0x10 | FACT: HWREF 6-5.9.7 (PDF 179) |
| Resolution | 12 states: 2.0 µs at 18 MHz, quoted "±1.0 µs"; 5-2.5 says "2.0 to 6.0 µs (±1.0)" | 32 states: 4.8 µs at 20 MHz, quoted "0 to +4.8" (PDF 135) and "±4.8" (PDF 181); Table 1-2 gives 4.8 (8065) and 5.3 (8063 at 18 MHz) | FACT: HWREF PDF 65, 85; PDF 135, 164, 181, 17 |
| Scheduling horizon | 65,536 ticks (one timer wrap): 157.3 ms at 15 MHz | 65,536 ticks of the low 16 bits: 419.4 ms at 15 MHz, 314.6 ms at 20 MHz | INFERENCE: equality compare on a 16-bit tag; a tag already passed waits one full wrap |
| Minimum pulse | one tick (set at tick n, clear at tick n+1): 2.4 µs at 15 MHz | one tick: 4.8 µs at 20 MHz | INFERENCE: pins update once per scan |
| Pin rise/fall | 200 ns max at 60 pF (AC table, 15 MHz) | 120 ns at 60 pF | FACT: HWREF PDF 122; 6-5.9.6 (PDF 179) |

### 3.6 When the CAM is full

| | 8061 | 8065 |
|---|---|---|
| Status | IOS bit 0 stays 1 after the buffer empties into the last free slot | IOS bit 0 = 1 when every full/empty flag is set; reserved slots count as full |
| A further write | overwrites the command waiting in the holding buffer (the earlier one is lost) | the buffered entry waits in the buffer until an unreserved slot empties; writing the buffer again overwrites it |
| Way out | wait for an execution | wait, or in manual-load mode overwrite a chosen slot |
| Source | FACT: HWREF 5-3.8.2-3 (PDF 84), Table 5-8 (PDF 99) | FACT: HWREF Table 6-21 (PDF 215), 6-5.9.2.2 (PDF 174), 6-5.9.2.3 (PDF 176) |

Strategies running out of the 12 slots and adding a software scheduler: Cloud (existing note
`02-processors/8061/technical-notes.md` §6.4), not re-checked here.

### 3.7 8065 event counters

FACT (HWREF 6-5.9.3, PDF 177; Table 6-12, PDF 169; Table 6-10, PDF 163):
- Slots #26-#29 become 16-bit up-counters #1-#4 when write-reserved; they count edges on HSI4-HSI7
  (rising or both, per the edge/mode register). The HSI transition mask does not gate counting.
- Started and stopped by HSO commands 0x12-0x15 (bit 5 = start/stop) at a time on either timer;
  the stop command can raise an interrupt (priorities 26-29).
- Resolution one count per 32 states (4.8 µs at 20 MHz). No overflow indication.
- Read, write, and read-and-clear in manual-load mode only.
- HSI pins must stay stable 32 states after a change for the port to see the edge (6-5.9.9).
- Pin description Table 6-3 (PDF 142) says "HSI3 thru HSI7 … event counters #0 thru #4"; Table
  6-10 and Table 6-11 say HSI4-HSI7 → counters #1-#4. Five pins for four counters cannot be
  right; HSI4-7 is preferred (CONFLICT, minor).

---

## 4. High-speed input (HSI)

### 4.1 Structure

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Pins | HSI0-HSI7; 68-lead pins 47, 48, 49, 50-54; 40-pin part has HSI0-HSI2 only (pins 10, 9, 8) | HSI0 47, HSI1 48, HSI2 50, HSI3-HSI7 52-56; each has a weak pull-up | FACT: HWREF Table 5-1 (PDF 63); Table 6-3 (PDF 142) |
| Edge | any transition on an enabled pin | per-pin rising-only or either-edge, register 0x001A, byte R/W, indeterminate after reset. **Polarity is CONFLICT C23**: HWREF says 1 = either-edge; the pocket guide says 1 = rising-edge; P3M's HSI code fits the pocket guide | FACT: HWREF 5-3.7 (PDF 78); 6-5.8.1 (PDF 159-160), Table 6-5; Pocket B4 (hr_07) |
| Divide-by / prescale | none documented | none documented | FACT: no such mode in HWREF ch. 5 or 6 |
| Enable mask | 0x000C, bit n enables HSIn; reset 0 (all masked) | same register, same reset | FACT: HWREF 5-3.7.1 (PDF 79); 6-5.8.1 |
| Live pin levels | sample register 0x000B (byte read): updated on any transition, masked or not; 2-16 states behind the pin | 0x000B; 6-38 states behind the pin | FACT: HWREF 5-3.7.1, 5-3.7.5 (PDF 79, 81); 6-5.8.5 (PDF 162) |
| FIFO | 11 × 24 bits | 15 × 24 bits (static cells) | FACT: HWREF 5-3.7 (PDF 78); 6-5.8 (PDF 159), 6-5.8.2 |
| Entry | 8-bit pin byte + 16-bit timer tag | same, but a masked pin stores 0, an either-edge pin its level, a rising-edge pin 1 only if it rose in the sample window (Table 6-9) | FACT: HWREF 5-3.7.3 (PDF 80); 6-5.8.2 (PDF 161) |
| Tag | master timer; the stored tag is 1 or 2 counts after the true edge (Fig 5-12: tag = n+2 worst case) | low 16 bits of the 24-bit timer; 1 or 2 counts late (Fig 6-9) | FACT: HWREF 5-3.7.2 (PDF 80); PDF 160-161 |
| Holding buffer | data 0x000D (byte read), time 0x000E-0x000F (word read) | same | FACT: HWREF Fig 5-11 (PDF 79); Fig 6-8 (PDF 159) |
| Pin input | ≥200 mV hysteresis, 60 pF input | ≥150 mV hysteresis, 7 pF | FACT: HWREF 5-3.7.2 (PDF 80); 6-5.8.7 (PDF 163) |

### 4.2 Unloading the holding buffer

FACT (HWREF 5-3.7.4, PDF 81; 6-5.8.4, PDF 162; SM 5-14, PDF 246):
- Read the time word at 0x000E first, then the data byte at 0x000D. The data read clears IOS bit 2
  and lets the next FIFO entry move in; when it does, the "data available" interrupt fires and
  IOS bit 2 sets again.
- With the FIFO empty, the old values stay in the registers and IOS bit 2 stays clear.
- Nothing moves in until both registers have been read.
- An ISR that reads the port can split another routine's time/data pair; Ford says to bracket
  every port read with DI/EI.
- CLRB on 0x000D reads it first and so loses an entry (SM 3-49, PDF 91; quoted in
  `05-hardware-io/hsi-koeo-research/hsi-silicon.md` §1).

### 4.3 Overflow and status

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| "Potential overflow" IOS bit 1 | set at 8 or more items (3 or fewer free of 11); clear at 7 or fewer | set at 3 or fewer free (12 or more of 15); clear at 4 or more free | FACT: HWREF Table 5-8 (PDF 99), 5-3.7.3; Table 6-21 (PDF 215), 6-5.8.3 (PDF 161) |
| Half-full interrupt | none (status bit only) | "FIFO 50% full": 8 or more items; I/O pending bit 0, vector 0x2030, priority 16 | FACT: HWREF 6-5.8.3; Table 6-19, 6-20 (PDF 208-209) |
| Full | further loads are ignored; the data is lost | same | FACT: HWREF 5-3.7.3; 6-5.8.3 |

CONFLICT: Cloud says the 8061 "can be programmed to generate an interrupt … when the first entry
is made into the FIFO or when the next entry would cause the FIFO to overflow" and to "look at
selected inputs for positive and negative transitions" (Cloud PDF 8). Ford gives the 8061 neither
an overflow interrupt nor edge selection. Ford is preferred (section 15, C14).

### 4.4 Interrupt sources from the HSI block

| Source | 8061 | 8065 |
|---|---|---|
| HSI0 pin | priority 7 (high level), vector 0x201E, pending/mask bit 7; any transition; not gated by 0x0C | priority 18, vector 0x2034, I/O bit 2; edge per edge/mode register; raised 2 states after the edge |
| HSI1 pin | priority 6 (high level), vector 0x201C, bit 6 | priority 20, vector 0x2038, I/O bit 4 |
| Data available (FIFO → holding buffer) | priority 3 (low level), vector 0x2016, bit 3 | priority 19, vector 0x2036, I/O bit 3 |
| FIFO 50 % full | — | priority 16, vector 0x2030, I/O bit 0 |
| Source | FACT: HWREF Table 5-6, 5-7 (PDF 93, 95), 5-3.7.6 (PDF 81) | FACT: HWREF Table 6-19, 6-20 (PDF 208-209) |

8065 HSI pin secondary functions (FACT, HWREF Table 6-10, PDF 163): HSI0/HSI1 external interrupts;
HSI3 alternate-timer reset, HSI2 alternate-timer clock (LSU bits 6 and 7; CONFLICT C3, resolved); HSI4-HSI7 event
counters. Masking in 0x000C does not stop a secondary function.

### 4.5 HSI timing

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Shortest recognised pulse | 2 states | 32 states | FACT: HWREF 5-3.7.2 (PDF 80); 6-5.8.7 (PDF 163) |
| Max capture rate | one event per 16 states | one event per 32 states | FACT: same; 6-5.8.6 |
| Resolution | tag 1-2 counts late: "+2.0 to +4.0 µs" at 18 MHz | samples at the end of a 32-state window; stated as "+1.8 to +3.6 µs" at 20 MHz, which is 12-state arithmetic. 32 states (4.8 µs) is preferred (CONFLICT C15) | FACT: HWREF PDF 80; PDF 163 |
| FIFO slot to slot | 2 states | 2 states | FACT: HWREF 5-3.7.5 (PDF 81); 6-5.8.5 (PDF 162) |
| FIFO to holding buffer, worst | 24 states (HWREF) or 12 states (SM): CONFLICT C9 | 32 states | FACT: HWREF PDF 81; SM 5-14 (PDF 246); HWREF PDF 162 |
| Edge to "data available" (FIFO empty) | 42-58 states | 38-70 states | FACT: same |
| After a data read, next entry available | 2 states | 2 states | FACT: same |
| Shortest spacing of successive reads | 12 states | 38 states | FACT: same |
| Edge to sample register | 2-16 states | 6-38 states | FACT: same |
| Status bit 1 re-set after a read | 2 states min (holding buffer and slots 1-8 full) | 2 states min (holding buffer and slots 1-12 full); 50 % interrupt re-raised after 2 states min (slots 1-8) | FACT: same |
| Reset | FIFO, mask, holding registers, IOS bits 1-2 cleared; pending bits 3/6/7 may be set and must be cleared by software (prose says "bits 4, 6, 7": CONFLICT C10) | FIFO, mask, IOS bits 1-2 cleared; edge/mode and holding registers indeterminate (pocket B3: holding registers ^00 / ^0000; CONFLICT C25); pending bits for data available and 50 % full may be set | FACT: HWREF 5-3.7.7 (PDF 81); 6-5.8.9 (PDF 163) |
| Pause | keeps capturing | keeps capturing until the FIFO is full | FACT: same |

---

## 5. Low-speed outputs (LSO) and the bidirectional port

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| LSO address and access | 0x0002, byte read/write only; read returns the latch, not the pins | 0x0002, any byte reference | FACT: HWREF 5-3.9.1 (PDF 86); 6-5.10 (PDF 183) |
| LSO write timing | outputs switch "without any delay" when written; no latch stage | same | FACT: same |
| LSO pins | 68-lead LSO0-5 = 24-19, LSO6/7 = 18/17; 40-pin part has LSO6, LSO7 only | LSO0-7 = pins 24-17. Expander mode: LSO0/1/2 become SCLK/SLTCH/HSSO. Memory expansion: LSO4-7 become BS0-BS3. Writes to those bits are stored but do not reach the pins | FACT: HWREF Table 5-1 (PDF 63); Fig 6-18 (PDF 183), Table 6-4 (PDF 143) |
| LSO reset | 0x00, all low | **0x80**: all low except LSO7 = BS3 high, which selects bank 8 | FACT: HWREF Table 5-9 (PDF 102); Table 6-23 (PDF 220) |
| LSO edges | "<10 µs" at 60 pF (prose) vs 200 ns max (AC table): CONFLICT C12 | <1 µs at 60 pF; BS/SCLK/SLTCH/HSSO <50 ns at 90 pF (bank-select section says 150 ns at 60 pF) | FACT: HWREF PDF 86, 122; PDF 184, 201 |
| BIDI address | 0x0003, byte read/write; bits 0-1 = I/O-0, I/O-1; bits 2-7 read 1 | 0x0003; bits 2-6 read 1; bit 7 reads 0 in IDDQ test mode, else 1 | FACT: HWREF Fig 5-17 (PDF 88); 6-5.11, Fig 6-19 (PDF 184-185) |
| BIDI pins | 68-lead pins 26, 25; 40-pin 21, 22 | pins 26, 25; in expander mode they are LSSI and LSSO and the port does nothing | FACT: same |
| Direction control | none: quasi-bidirectional. Write 1 to use a pin as input (turns the pull-down off); a 0 makes it read 0 | same | FACT: same |
| Write to pin | data goes to a master latch, then to the pin at the start of the next timer count: up to 12 states | text: up to 12 states (6-5.11); restrictions: wait 32 states, "outputs are updated at the start of a master I/O timer count period which is 32 machine states long" (§6-12): CONFLICT C7 | FACT: HWREF 5-3.9.2 (PDF 88), §5-9 (PDF 120); PDF 184, 238 |
| Write then read | at least 12 states (Ford: "e.g., 3 NOPs") before the pin works as an input | 12 states (6-5.11) or 32 ("e.g., 8 NOPs", §6-12) | FACT: same |
| Read | not latched; the pin level at the read. Written data cannot be read back. Both bits written together | same | FACT: same |
| Strong pull-up on 0→1 | "momentarily switched in" | for one state time | FACT: HWREF PDF 87; PDF 184 |
| Output edges | <200 ns at 60 pF; one TTL load | <120 ns at 60 pF | FACT: HWREF PDF 87; PDF 184 |
| Reset | output mode, outputs low (Table 5-9: 111111XX) | **input mode**; bits 0-1 follow the pins | FACT: HWREF Table 5-9; Table 6-23 |
| Pause | unaffected | unaffected | FACT |

**8065 I/O expander port** (FACT, HWREF 6-5.12, PDF 186-193): SCLK = φ2 = f/3; SLTCH low once every
32 states; one bit per state each way; LSSI (read) and LSSO (write) registers A-D at 0x0015,
0x0017, 0x0019, 0x001D, byte access only. Each register pair is serviced once per 32 states;
an LSSI value not read within 32 states is overwritten, an LSSO not rewritten is resent. LSSI is
valid 32 states after reset; LSSO resets to 0. HSO state bits are shifted out on HSSO MSB first;
only HSOA-F need latching outside.

Interface times at 20 MHz, ns, min-max (FACT, HWREF Table 6-15, PDF 193, image): SCLK period
150-150 (three crystal periods); SCLK low 90-110 (2/3 period); SCLK fall to SLTCH fall 0-20;
SLTCH low 45-55 (1/3 period); LSSI setup to SCLK fall 0-20 and hold 0-20; LSSO change after
SCLK 90-110, held 140-160; HSSO change after SCLK 0-20, held 140-160; SCLK to the on-chip HSO pins
changing 0-20 (the pins change only during the SLTCH pulse). Data changes on SCLK rising edges
and is sampled on falling edges.

**8065 memory expansion** (FACT, HWREF 6-5.13, PDF 194-201): enable = IOS bit 4; bank select
register 0x0011 (low nibble data bank for external "A" operands, high nibble stack bank); PSW
bits 10-13 program bank, 0b1000 (bank 8) after reset; ROMBANK prefix latch. Bank-select output to
memory select should not exceed 37.5 ns at 20 MHz. Interrupts are not taken during ROMBANK,
PUSHP, POPP, RET, RETEI, a ROMBANK + unconditional-branch pair, or the instruction after any of
them (6-5.13.4, PDF 201).

---

## 6. A/D converter

### 6.1 Side by side

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Channels | 13: A0-A12 (40-pin: A7-A12). Codes 13-15 connect AVss (zero) | 16: A0-A15 | FACT: HWREF 5-3.10, Fig 5-19 (PDF 89-90); 6-5.14 (PDF 202) |
| Type | 8-bit resistor ladder plus capacitive interpolation for the 2 LSBs; **no sample-and-hold**; input must not move more than ±0.05 % during conversion | 10-bit linear ratiometric with sample-and-hold | FACT: HWREF PDF 89, 92; PDF 202-203 |
| Start: immediate | write channel to 0x0004 (byte write, b3-b0); IOS bit 3 clears 2 states later | write channel to 0x0004; IOS bit 3 clears 2 states later | FACT: HWREF 5-3.10.1 (PDF 90), Table 5-8; 6-5.14.1 (PDF 204), Table 6-21 |
| Start: HSO-timed | — | write channel to 0x0007 (byte write), then HSO command 0x10 with a time on either timer; conversion starts one state after the HSO executes; IOS bit 6 clears 2 states after the 0x0007 write | FACT: HWREF 6-5.14.1, 6-5.9.7 (PDF 179, 204), Table 6-21 |
| Restart | a second write aborts the conversion and starts again on the new channel | per-mode; see arbitration below | FACT: HWREF PDF 90; Table 6-17 (PDF 205) |
| Conversion time | 176 states; 2 states to start, 20 comparisons of 8 states, 8 states to load | 174 states = 1 wait + 3 channel select + 38 sample + 132 hold-and-convert | FACT: HWREF 5-3.10.1-2 (PDF 90-91); Fig 6-31 (PDF 207), 6-13 (PDF 240) |
| Result registers | 0x0004 low byte: b7-b6 = result bits 1-0, b5-b4 = 0, b3-b0 = channel; 0x0005 = result bits 9-2. **Byte reads only**; a word read returns 0xFF in the high byte | immediate: 0x0004/0x0005; timed: 0x0007 (low)/0x000F (high); same layout and byte-only rule | FACT: HWREF Fig 5-19, 5-3.10.3 (PDF 90-91); Fig 6-30, 6-5.14.4 (PDF 203-204) |
| Old result | — | readable until the next conversion of that mode completes, but the channel field already shows the new channel | FACT: HWREF 6-5.14.4 |
| Done flag | IOS bit 3 (1 = idle) | IOS bit 3 immediate, bit 6 timed | FACT |
| EOC interrupt | priority 2, vector 0x2014, pending bit 2 | immediate: priority 21, 0x203A, I/O bit 5; timed: priority 22, 0x203C, I/O bit 6. The HSO start command can also interrupt (priority 24, 0x2040) | FACT: HWREF Table 5-7; Table 6-20 |
| Result | 1024 × AVin/AVref; 0x3FF full scale; ±0.0977 % per LSB (4.88 mV at 5 V) | same | FACT: HWREF PDF 91-92; PDF 206-207 |
| Accuracy | ±4 counts at 12 MHz, ±2 at 15 MHz (zero source impedance) | ±2 counts | FACT: HWREF PDF 92, 122; PDF 207, 240 |
| Source impedance | 5 kΩ max; input >10 MΩ | 5 kΩ max, 500 Ω typical; input >5 MΩ | FACT: same |
| Reset | idle; command and result registers indeterminate and cannot be cleared | same; IOS bits 3 and 6 set (reset value 0x48) | FACT: HWREF PDF 92, 102; PDF 206, 220 |
| Pause | a conversion in progress finishes | in-progress and pending conversions finish | FACT: HWREF PDF 92, 102; PDF 206 |
| 8063 | — | algorithmic converter, 171 states (28.5 µs at 18 MHz); one command register with start-mode bit 4; EOC at I/O pending bit 2; IOS bit 3 clears 8 states after a start | FACT: HWREF 6-15.8 (PDF 244-246) |

INFERENCE: the 8061 breakdown (2 + 20 × 8 + 8 = 170) is 6 states short of the 176 Ford states.
Ford does not say where the other 6 go; 176 is the figure Ford tabulates in three places.

### 6.2 The 8065 "8.7 µs vs 26.1 µs" CONFLICT, resolved

- HWREF Table 1-2 (PDF 17) lists the A/D conversion time as 29.3 µs (8061), 28.5 µs (8063) and
  **8.7 µs** (8065). FACT (image read).
- Chapter 6 gives **26.1 µs at 20 MHz** in the introduction (PDF 136) and the features list
  (PDF 138), and **174 machine states** in Table 6-8 (174 states, 26.1 µs at 20 MHz; PDF 157),
  in 6-5.14 with Fig 6-31 (PDF 202, 207), and in the electrical table with its 1 + 3 + 38 + 132
  breakdown (PDF 240). The pocket guide's timing table (B3, hr_06) also gives 174 states and
  26.1 / 29.0 / 34.8 µs at 20 / 18 / 15 MHz. FACT.
- Arithmetic (INFERENCE): 174 × 150 ns = 26.1 µs. 174 × one **crystal** period at 20 MHz
  (50 ns) = 8.7 µs. 58 states × 150 ns is also 8.7 µs, but no Ford text mentions 58.
- The two other cells of the same row are state-based at 18 MHz: 176 × 166.7 ns = 29.3 µs and
  171 × 166.7 ns = 28.5 µs (FACT for 171 states: PDF 245).
- **Resolution:** the 8065 converts in 174 machine states (FACT). The 8.7 µs entry is 174 crystal
  periods, entered in the wrong unit (INFERENCE). At 15 MHz this is 34.8 µs; at 20 MHz 26.1 µs.

### 6.3 8065 immediate/timed arbitration

FACT (HWREF Table 6-17, PDF 205, read from the image). WR4 = software write to 0x0004; WR7 = write
to 0x0007; TSTART = HSO command 0x10 executing.

| Before | Event | Result |
|---|---|---|
| idle | WR4 | immediate conversion starts |
| idle | WR7 | timed channel stored; waits for TSTART (IOS bit 6 = 0) |
| immediate running | TSTART | immediate aborted; timed conversion starts; immediate left pending and **rerun after** the timed one completes |
| immediate running | WR4 | immediate aborted and restarted on the new channel |
| immediate running | WR7 | immediate continues; timed waits |
| timed running | WR4 | timed continues; immediate pending, started when timed completes |
| timed running | TSTART | timed aborted and restarted |
| timed running | WR7 | timed aborted; new channel waits for the next TSTART |
| timed running + immediate pending | no event | timed completes (timed EOC), then the immediate conversion starts |

---

## 7. Interrupts

### 7.1 Sources, vectors, priorities

**8061** (FACT, HWREF Table 5-6, PDF 93; Table 5-7, PDF 95, image): 8 sources; mask 0x0008 and
pending 0x0009, byte access only; bit n = priority n.

| Priority | Level | Source | Vector |
|---|---|---|---|
| 7 | high | HSI0 pin (any edge) | 0x201E |
| 6 | high | HSI1 pin | 0x201C |
| 5 | high | HSO interrupt #1 (T bit; channels A-E) | 0x201A |
| 4 | low | external INT pin (rising edge, held ≥2 states; 68-lead only) | 0x2018 |
| 3 | low | HSI data available | 0x2016 |
| 2 | low | A/D end of conversion | 0x2014 |
| 1 | low | master timer overflow | 0x2012 |
| 0 | low | HSO interrupt #2 (channel F; used by the calibration console) | 0x2010 |

**8065** (FACT, HWREF Table 6-19, PDF 208; Table 6-20, PDF 209, image): 40 sources, one priority
level, 0 highest; vector = 0x2010 + 2 × priority, in the current program bank (each bank needs its
own table).

| Priority | Source | Vector | Pending / mask |
|---|---|---|---|
| 0-9 | HSO codes 0x00-0x09 (pins) | 0x2010-0x2022 | HSO pending #1 0x0010-0x0011 / mask #1 0x0012-0x0013, **word access only**, bit = code |
| 10-15 | HSO codes 0x0A-0x0F (expander pins) | 0x2024-0x202E | same words, bits 10-15 |
| 16 | HSI FIFO 50 % full | 0x2030 | I/O pending 0x0009 / mask 0x0008, **byte access only**, bit 0 |
| 17 | external INT pin | 0x2032 | bit 1 |
| 18 | HSI0 pin | 0x2034 | bit 2 |
| 19 | HSI data available | 0x2036 | bit 3 |
| 20 | HSI1 pin | 0x2038 | bit 4 |
| 21 | immediate A/D done | 0x203A | bit 5 |
| 22 | timed A/D done | 0x203C | bit 6 |
| 23 | alternate timer overflow | 0x203E | bit 7 |
| 24-29 | HSO 0x10 timed A/D started, 0x11 alt timer reset, 0x12-0x15 counter start/stop #1-#4 | 0x2040-0x204A | HSO pending #2 0x0014-0x0015 / mask #2 0x0016-0x0017, word only, bit = code − 0x10 |
| 30-39 | HSO 0x16-0x1F, free for software | 0x204C-0x205E | bits 6-15 |

ROM check of this table (FACT, P3M; `runs/p3m-intmask-listing.txt`):
- Vector table 0x2010-0x205F: priorities 0-7 point to separate handlers (0x5A9D-0x5AC6);
  priority 17 → 0x43E1 and 18 → 0x40C3; priorities 30, 31 → 0x4152 and 0xA2AB; every other entry
  → 0x2072, which is a single `F1` (RETEI).
- Mask set-up at 0x6677-0x668A: `ldb R8a,4; jnb B4,Re2,6680; orb R8a,2; … stb R8a,R8;
  ldw R12,00ff; ldw R16,00c0`. So I/O mask = 0x04 (bit 2), plus 0x02 (bit 1) when flag Re2.4 is
  set; HSO mask #1 = 0x00FF; HSO mask #2 = 0x00C0.
- The handler at 0x43E1 begins `jb B4,Re2` — the same flag that gates mask bit 1.
- With Table 6-20's order, mask bits 1 and 2 are exactly the two live I/O vectors (priority 17
  external INT, priority 18 HSI0), mask #1 bits 0-7 are the eight live HSO pin vectors, and mask
  #2 bits 6-7 are the two live vectors at priorities 30-31. The prose bit numbers (CONFLICT C1)
  would not line up with the live vectors. The HSI0 handler at 0x40C3 starts with `jnb B2,Ra`
  (IOS bit 2, data available), as an HSI0-edge handler would.

### 7.2 Mechanics

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Pending bit set | on the rising edge of the source; cleared when vectored or by software | same | FACT: HWREF 5-3.11.1 (PDF 95); 6-5.15.1 (PDF 210) |
| Software writes to pending | possible but not recommended: read-modify-write can lose an interrupt arriving at the same time | any read or write possible "without losing any incoming interrupts" | FACT: HWREF PDF 95, §5-9; PDF 210 |
| Mask writes | must be done with interrupts disabled (DI, NOP, then access, or DI two instructions earlier), or an INT/HSI0/HSI1 edge corrupts the next RET/RETI | no such restriction stated for the 8065 | FACT: HWREF PDF 94-95, §5-9 (PDF 120) |
| When polled | at the start of each instruction's opcode fetch (order: PAUSE, RESET, interrupts); serviced after that instruction | same, except: none during DI, EI, POPP, PUSHP, RET, RETEI, ROMBANK, the instruction after each of these, SIGND/ALT and the instruction they modify, CALL/SCALL after ROMBANK and the instruction after that pair, and the instruction after a master-timer low-word read (with the LDSBW/LDZBW/STB/STW exceptions) | FACT: HWREF 5-5.6 (PDF 115); 6-5.15.1 (PDF 212) |
| Entry | opcode replaced by internal `F7`; PC pushed; IOS bit 4 (in service) and bit 5 (level) saved and set; vector fetched; pending bit cleared | `F7`: PC pushed on the primary SP (0x0020), PSW bit 15 (I) cleared, vector fetched in the current program bank, pending bit cleared | FACT: HWREF 5-3.11.1 (PDF 97); 6-5.15.1 (PDF 212) |
| PSW | not saved by hardware; ISRs use PUSHP/POPP | not saved; PUSHP/POPP (no DI needed before POPP on the 8065) | FACT: HWREF PDF 72, 97; PDF 156, 212 |
| Return | RETI: restores IOS bit 4, clears bit 5, pops PC; does not test for pending interrupts, so one instruction runs first | RETEI = RET + EI; does not test pending, so one instruction runs first | FACT: HWREF PDF 97; PDF 213 |
| Nesting | high level interrupts low level; low waits for high; same level waits, and one base-level instruction runs between same-level ISRs (Fig 5-21) | none by hardware (I cleared on entry); software nests by masking and EI | FACT: HWREF PDF 96; PDF 213 |
| I bit at vectoring | see CONFLICT C16 (preferred: not cleared) | cleared | — |
| Entry cost (`F7`, "Interrupt Service": vector read, SP−2, PC to stack, PC = vector) | **21 states with the stack on-chip, 23 with it off-chip** | same table covers the 8065; SM Table A-2 gives the 8065 `F7` as "a one-byte, 23-machine state interrupt instruction" (one figure, the off-chip case) | FACT: Pocket C10 (hr_15, read from the scan: "21/23"); HWREF Table 5-12 (PDF 114) and Table 6-26 (PDF 234) agree in layout; SM PDF 462 |
| External INT pin | high ≥2 states; request 2 states after detection (worst case 800 ns at 7.5 MHz) | rising edge; interrupt 2 states later; internal pull-up | FACT: HWREF Table 5-1 (PDF 62), Table 5-6; Table 6-3 (PDF 141), Table 6-19 |
| Reset | I cleared; mask and pending indeterminate, must be initialised | same | FACT: HWREF PDF 97, 102; PDF 213, 220 |
| Pause | interrupts are latched; service suspended | same | FACT: HWREF PDF 97; PDF 213 |
| DI/EI latency | 8061 before step D: one instruction after DI can still be interrupted (use DI; NOP); DI-POPP needs no gap; EI takes effect after the next instruction (SM) | DI and EI take effect at once (SM) | FACT: HWREF PDF 74, §5-9; SM PDF 102, 109 |

### 7.3 Latency (INFERENCE, arithmetic from the FACTs above)

Time from the event to the first ISR instruction, one interrupt, nothing higher pending:
- **8061, external INT or HSI0/HSI1:** 2 states to the pending bit + the rest of the current
  instruction (longest is NORM, 42 states; HWREF PDF 103, 115) + `F7` (21 on-chip stack, 23 off-chip) ≈ 67 states
  worst case = 13.4 µs at 15 MHz, 11.2 µs at 18 MHz. The pre-step-D DI quirk can add one more
  instruction.
- **8061, HSI data available:** 42-58 states from the edge (FIFO empty), then the same instruction
  and `F7` terms: up to about 123 states = 24.6 µs at 15 MHz.
- **8061, HSO interrupt:** the compare happens in the tick when timer = tag, the interrupt is out
  one state after decode, then the same terms.
- **8065:** 2 states + the current instruction + the following instruction when the current one
  is in the non-interruptible list (worst pair, e.g. a master-timer low-word read followed by a
  42-state NORM) + 23 states for `F7`. INFERENCE bound: about 2 + 42 + 42 + 23 = 109 states =
  21.8 µs at 15 MHz, 16.4 µs at 20 MHz. Lower-priority sources also wait for every higher one.

---

## 8. Watchdog

| Item | 8061 | 8065 | Source |
|---|---|---|---|
| Counter | 4-bit, divide-by-16, clocked by the master timer's eighth stage; expires on F→0 | 4-bit, clocked when timer bit 7 overflows into bit 8; expires on F→0 | FACT: HWREF 5-3.13 (PDF 99); 6-5.17, Fig 6-34 (PDF 216) |
| Period | 138,240/f min (46,080 states) to 49,152 states; 7.68 ms min at 18 MHz | 368,640/f min (122,880 states) to 393,216/f (131,072 states); 18.43 ms min at 20 MHz | FACT: HWREF PDF 100, Table 5-4; PDF 216, Table 6-8 |
| Arithmetic | 15 × 256 × 12 = 46,080; 16 × 256 × 12 = 49,152 (INFERENCE: the first count can be partial) | 15 × 256 × 32 = 122,880; 16 × 256 × 32 = 131,072 (INFERENCE) | — |
| Service | "reference" 0x0005 at least once per period, any address mode, no maximum rate (Table 5-2 lists the watchdog on the write side; A9L uses `incb R5`) | byte reference to 0x0005, any address mode | FACT: HWREF PDF 100, Table 5-2; PDF 217; A9L |
| Disable | none | disabled after power-up, external reset and watchdog reset until the first write to 0x0005 | FACT: HWREF 6-5.17.1 (PDF 217) |
| Reset output | drives RESET low 2 states; resets the CPU and everything on the pin | same | FACT: HWREF PDF 62, 100; PDF 216 |
| Reset cause | not visible | used-slot-count 0x001B bit 6 = 1 after a watchdog reset, 0 after external/power-up reset; cleared by reading 0x001B; kept on KAVDD; cleared if VDD differs from KAVDD by more than 1.5 V | FACT: HWREF 6-5.17.3 (PDF 217), Table 6-14 (PDF 171) |
| Forced reset | — | enable it, then load 0x00FF into the master timer low word 16 times, waiting for each 0x00FF→0x0100: about 80 µs at 20 MHz | FACT: HWREF 6-5.17.2 (PDF 217) |
| Pause | cleared and halted | cleared and halted | FACT: HWREF PDF 100, 102; PDF 217 |
| 8063 | — | 65,536 states min, no disable, no status bit | FACT: HWREF Table 6-29 (PDF 241) |

CONFLICT: Cloud (PDF 9) describes "a 16-bit counter … incremented every state time". Ford's 4-bit
counter on the timer chain is preferred for the 8061 (section 15, C14).

Reset sequence length: CONFLICT C22. HWREF gives 5 states on the 8061 (microcode `FD`) and 12
states on the 8065 (microcode `FF`) (5-4.1, PDF 101; 6-7.1, PDF 219). The pocket guide gives, for
both CPUs, 12 states after an external reset and 14 after a watchdog reset (C10, hr_15); that is
the source of the "14 states" in `02-processors/8061/technical-notes.md` §4.4. RESET must be held
low at least 2.33 states (7 crystal periods) after the oscillator is stable (FACT: HWREF PDF 101,
219).

---

## 9. I/O status register (0x000A)

| Bit | 8061 (byte read/write; only b4, b5 writable, "not recommended") | 8065 (only b4 writable) |
|---|---|---|
| 0 | HSO holding buffer and/or 12-slot stack full (40-pin step "D": buffer only) | HSO CAM full (reserved slots count as full) or holding buffer full |
| 1 | HSI FIFO ≥8 of 11 ("potential overflow") | HSI FIFO ≤3 free of 15 |
| 2 | HSI data available | HSI data available |
| 3 | A/D idle / done (cleared 2 states after a start) | immediate A/D done |
| 4 | servicing an interrupt | **memory expansion enable** (R/W) |
| 5 | level of the interrupt in service (1 = high) | HSO time/count read register full |
| 6 | reads 1 | timed A/D done |
| 7 | reads 1 | HSO holding buffer full |
| Reset | **0xC8** (b7, b6, b3) | **0x48** (b6, b3) |
| Source | FACT: HWREF Fig 5-22, Table 5-8 (PDF 98-99), Table 5-9 | FACT: HWREF Fig 6-33, Table 6-21 (PDF 214-215), Table 6-23 |

The 8065 reset value 0x48 agrees with Fig 6-33 (both A/D done bits set at idle) and not with the
prose names in 6-5.9.10 (CONFLICT C5). The pocket guide's reset table gives ^68 (b6, b5, b3) instead
(B3, hr_06; CONFLICT C24); HWREF's 0x48 is preferred (INFERENCE): it agrees with Fig 6-33, where b5 is "time/count read
register full", and the HSO reset empties that register.

## 10. SFR maps (I/O part)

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

Word read of a byte-only location returns 0xFFFF; byte read of a word-only location returns 0xFF;
the wrong-width write is not stored (FACT, HWREF 5-3.2, PDF 68).

**8065** (FACT, HWREF Table 6-5, PDF 147, image), differences from the 8061 only:

| Addr | Read | Write |
|---|---|---|
| 03 | BIDI + IDDQ status (B) | BIDI (B) |
| 04 / 05 | immediate A/D result low / high (B; 04 E) | immediate A/D command (E) / watchdog (B) |
| 06-07 | master timer low and middle bytes (W) | — |
| 07 | timed A/D result low (B) | timed A/D command (B) |
| 0B | HSI sample (B) | IDDQ test-mode register (B) |
| 0F | timed A/D result high (B) | — |
| 10-11 | HSO pending #1 (W) | same |
| 11 | memory bank select (B) | same |
| 12-13 | HSO mask #1 (W) | same |
| 13 | master timer high byte (B) | same (with MTW) |
| 14-15 | HSO pending #2 (W) | same |
| 15 / 17 / 19 / 1D | LSSI A / B / C / D (B) | LSSO A / B / C / D (B) |
| 16-17 | HSO mask #2 (W) | same |
| 18-19 | HSO output state (W) | — |
| 1A | HSI edge/mode (E) | same |
| 1B | used slot count + watchdog status (B) | b7 reserve (B) |
| 1C-1D | HSO time/count read (W) | — |
| 1E | HSO last slot used (E) | same |
| 1F | HSO slot select (B) | same |
| 20-21 / 22-23 | SP / alternate SP (E) | same |

A byte load into a word-length SFR writes a sign-extended word (FACT, HWREF 6-5.2, PDF 146;
§6-12, PDF 238). For word-only SFRs the 8065 ignores address bit 0 (FACT, PDF 146).

## 11. Reset and pause, port by port

| | 8061 (Table 5-9, PDF 102) | 8065 (Table 6-23, PDF 220) |
|---|---|---|
| PSW | 0x7F00 | 0x6000 (bank 8, RAM bank 0) |
| PC | 0x2000 | 0x2000 in bank 8 |
| Reset sequence | 5 states (pocket: 12 external / 14 watchdog, CONFLICT C22) | 12 states (pocket: 12 / 14, C22) |
| Timer / watchdog | 0 / 0 | 0 / 0 (watchdog disabled until first write) |
| LSO / BIDI | 0 / output mode, low | 0x80 / input mode |
| HSI | mask 0, FIFO and holding cleared | mask 0, FIFO empty, edge/mode indeterminate |
| HSO | holding cleared, CAM indeterminate (C8), pins low | everything empty, used slot count 0x1E after external reset, 0x5E after watchdog reset (C2, resolved), pins low |
| A/D | idle, registers indeterminate | idle, registers indeterminate |
| Interrupt mask / pending | not cleared | not cleared (pocket: I/O interrupt mask ^00; CONFLICT C25) |
| I/O status (0x0A) | 0xC8 | 0x48 (pocket: ^68; CONFLICT C24) |

Pause (FACT, HWREF 5-4.2, PDF 102-103; 6-7.2, PDF 221): entered after the current instruction
(8065: after the next one for the non-interruptible list and timer reads); MBus tri-stated, STB,
DI, IT high; PC frozen; watchdog cleared and stopped; internal NOPs (4 states). HSI, HSO, LSO,
BIDI, interrupt latching and the timers keep running; A/D finishes. Resume 1-4 states (8061) or
1-5 states (8065) after PAUSE rises. PAUSE and RESET low together tri-state the MBus pins (8065:
also BS0-BS3).

---

## 12. MBus and J3 timing

### 12.1 Protocol (FACT, HWREF Appendix A, PDF 451-458; Chapter 8, PDF 260-266)

- 8-bit bus MB0-MB7 plus STB (falling edge = data valid; low for about one crystal period), DI
  (1 = memory to CPU) and IT (1 = program). One byte per state at most: f/3.
- Every memory chip holds a 16-bit slave program counter (SPC) and a data address register (DAR).
  Load DAR / SPC: two STB edges, low byte then high byte. Data word write: DAR load + two STB
  edges. Data word read: DAR load; low byte with STB, high byte on IT rise or DI fall (one word
  per DAR load). Program read: each STB returns a byte and increments the SPC.
- After the first opcode of a new stream (branch, call, return, interrupt, reset) the CPU waits
  one state with no STB so the memory can pipeline.
- Memory arrays take about 300 ns from address to data; the chip latches a 16-bit word and serves
  the two bytes while it fetches the next word (Chapter 8 §8-2.3, PDF 265). Entering program read
  at an odd SPC costs 300 ns before pipelining (81C61/62: PDF 322).
- STB is the only clock and runs only when a transfer needs it; STB falls after φ1 falls. DI and
  IT rise after φ1 falls and never with a STB pulse (PDF 457-458).
- Drive modes (Table A-3, PDF 457): PAUSE H RESET H normal; RESET L: STB pulses continuously,
  DI/IT steady, MB Hi-Z; PAUSE L RESET H: "ROM dump" (STB/DI/IT high, MB Hi-Z; test gear clocks
  the memory with its TSTB input); both L: everything Hi-Z (8063/8065 also BS0-BS3).
- Load limits: STB, DI, IT 70 pF; each MB line 60 pF (A-14, PDF 503).

### 12.2 AC parameters (FACT, HWREF Tables A-5 to A-8, PDF 505-508, images)

Values in ns; "µP" = 8061/8063/8065 column, "mem" = every memory/peripheral column (8361, 8762,
8763, 87C66, 87F66, 6303, 81C61, 81C62, 81C65, 81C66 share one set of numbers, except 8361 t_DZW
at 12 MHz = 200). 20 MHz is 8065 only. Ford says the min/max meaning per column is in the table;
the µP setup/hold cells are given here as printed values.

| Parameter (Table A-9 meaning) | 12 MHz µP / mem | 15 MHz | 18 MHz | 20 MHz |
|---|---|---|---|---|
| t_CYC, STB to STB (= one state) | 250 / 250 | 200 / 200 | 166 / 166 | 150 / 150 |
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

The 15 MHz rows in `02-processors/8061/technical-notes.md` §5.6 disagree with this table in
several cells (for example t_DAR is given there as "40 min / 45 max (µP)"); this table was read
from the page image and is preferred.

### 12.3 J3 / alternate memory

FACT: a memory chip's DIS input tri-states its MBus outputs (t_DSS/t_DZZ = 130 ns) so another
device on J3 can answer at the same addresses; on the 81C65/66 DIS does not stop SPC/DAR updates
(HWREF PDF 401, quoted in `02-processors/8061/technical-notes.md` §5.5). Pause and the drive modes
above give test gear the bus. The 81C61/81C62 execute-enable register (write 0xAA) lets the SPC
fetch code from that chip's RAM; any other value disables it (HWREF 14-5.3, PDF 322).

---

## 13. Companion chips

### 13.1 Memories

| Chip | What it is | Timing / I/O facts | Source |
|---|---|---|---|
| 8361 | 8 K × 8 mask ROM + 128 × 8 RAM, SPC + DAR | MBus table column above; t_DZW 200 ns at 12 MHz | FACT: HWREF ch. 9; Tables A-5..8 |
| 8762 / 8763 / 87C66 / 87F66 | 16 K / 32 K / 56 K EPROM, 56 K EEPROM; SPC + DAR; 5-bit read-only **ROM input port** (RP0-RP4 → MB0-MB4, MB5-MB7 read 0, data appears about 25 ns after entering read mode, not latched; address bit 0 ignored) at 0x0930-0x0931 for the usual mask, other mask options on the memory-map page (e.g. 0x0F30-0x0F31; the text layer of PDF 27 is too garbled to list them all); 87C66/87F66 also a 4 K shadow memory switched by TSEN within 200 ns | FACT: HWREF 10-5, 10-8, 10-9 (PDF 277-278); memory map PDF 27 |
| 6303 | 128 × 8 RAM, DAR only | standby <100 µA | FACT: HWREF ch. 13 (PDF 301-306) |
| 81C61 / 81C62 | 2 K × 8 RAM + SPC/DAR/EER + 5-bit quasi-bidirectional **parallel port** at nn2F (0x092F for mask A, 0x122F mask C); 81C62 adds the CART | port: write 1 before use as input and wait ≥400 ns; written data reaches the pins within 210 ns, on the STB falling edge; inputs not latched; MB5-MB7 read 1; strong pull-up until the next STB after DI rises; standby sets all I/O to 1 (input). Pipelined code fetch from RAM up to 5 MB/s | FACT: HWREF 14-4.11, 14-5.2, 14-5.5 (PDF 316, 322-323); PDF 311 |
| 81C65 / 81C66 | 81C62 + DUCE (81C65 also CART; 81C66 has EBC instead of CART) | modes Standby, Reset/DUCE-HLOS, Access-inhibit and the five active MBus modes; KAVDD keeps DUCE HLOS parameters above 2.1 V | FACT: HWREF ch. 15 (PDF 330-334) |

### 13.2 CART (81C62, 81C65)

FACT (HWREF ch. 16; Table 16-4, PDF 357, image; frame format PDF 350-351):
- Own 4.9152 MHz crystal. CCR (nn29) bits 1-0 pick 2400/4800/9600/19200 baud; each bit is split
  into 16 bit-cycle clocks and received bits are majority-sampled at bit cycles 5, 7, 9.
- A slot is 24 bit times: dead bit, idle bit, two 10-bit UART bytes (start, 8 data LSB first,
  stop), two idle bits. A frame is an idle slot (24 bits low), a sync slot (data 0x0000) and
  FLR information-word slots (0-15).

| Baud | One bit | One slot | Full frame (17 slots) |
|---|---|---|---|
| 2400 | 416.7 µs | 10.00 ms | 170.00 ms |
| 4800 | 208.3 µs | 5.00 ms | 85.00 ms |
| 9600 | 104.2 µs | 2.50 ms | 42.50 ms |
| 19200 | 52.1 µs | 1.25 ms | 21.25 ms |

- FLR (nn27) resets to 0x0F; on 81C62 part N7500020FSC111 ('88 model year) FLR bit 3 is fixed at 1
  (minimum 8 slots). The CART INT output pulses (about 800-1000 ns) at the start of each frame
  when CCR bit 4 is set; in UART mode on receive-full or transmit-empty (PDF 362; register-level
  detail and strategy use in `06-diagnostics/dcl-research/cart-register-map.md`).
- How the strategies use it (FACT, cart-register-map.md §2): the CART INT is serviced from the
  8061 external interrupt (vector 0x2018) in X1L, ZA0 and DC.

### 13.3 DUCE / HLOS / VFS (81C65, 81C66)

FACT (HWREF ch. 17; Table 17-3, PDF 408, image; PDF 412-422):
- DUCE state = 3/f_EOSC; one DUCE cycle = 18 DUCE states. Eight duty-cycle outputs DCO0-DCO7;
  each has a period and a width holding register (DRAM words from 0xnn40; DCO0 period 0xnn40,
  width 0xnn42); the working copies are
  decremented once per DUCE cycle. Width 0 → output 0; 0 < width < period+1 → pulse;
  width ≥ period+1 → output 1.
- Minimum output high or low time 18 states; minimum PWM period 36 states; DRAM accesses at least
  20 states apart.
- HLOS count register (time-slot #17, 0xnn61): decremented once per DUCE cycle; reaching zero puts
  the DUCE into HLOS (limp) mode; range 0x0001 (18 states) to 0xFFFF (1,179,630 states). A write
  while it is zero is ignored. The "Locked" DUCE registers (Table 17-2) can be written only
  immediately after both keys are written, in either order: 0xED to the first key register
  (0xnn62) and 0xCB to the second (0xnn6E), byte write only, writable in HLOS, Disable and Enable
  modes; nn = 09 for mask option "A", 0F for "D". Any other access in the DUCE window re-locks;
  after a DUCE reset the keys are indeterminate and the registers locked (FACT: HWREF 17-3.7.1,
  Fig 17-8, PDF 412, image).
- HLOS INJ PW: a retriggerable pulse started by a PIP rising edge, sampled once per DUCE cycle;
  latency 9-27 states (Fig 17-16 text; the pin table says 9-26); PIP must be high and low at
  least 18 states.
- VFSCLK = f_EOSC / 432 (period 144 states); one VFS cycle = 8 clocks = 1,152 states.

| EOSC | DUCE state | DUCE cycle | HLOS max timeout | min PWM period | VFSCLK | VFS cycle |
|---|---|---|---|---|---|---|
| 15 MHz | 200 ns | 3.6 µs | 235.9 ms | 7.2 µs | 34.72 kHz | 230.4 µs |
| 18 MHz | 167 ns | 3.0 µs | 196.6 ms | 6.0 µs | 41.67 kHz | 192.0 µs |
| 20 MHz | 150 ns | 2.7 µs | 176.9 ms | 5.4 µs | 46.30 kHz | 172.8 µs |

EBC (81C66), FX-61 and 85C61: FACT, HWREF has no text for them. The table of contents lists
chapters 18-20 as "To Be Supplied" (PDF 5); chapter 17 ends at PDF 445 and the appendices start at
PDF 446. SM chapter 9, the EBC chapter, is a placeholder too: "currently unavailable and will be
provided as an update" (SM PDF 439). The only EBC fact on disk is its address window, 0x0F00-0x0F3F
with the DUCE at 0x0F40-0x0F7F (81C66 is mask option "D" only; SM Table D-5, PDF 477). EBC
registers and timing are UNKNOWN (section 16).

---

## 14. Quick reference: 8061 vs 8065 I/O in one table

Each cell summarises a labelled row in sections 1-11; the label and source are there.

| | 8061 | 8065 |
|---|---|---|
| Crystal | 5-18 MHz (12 / 15 / 18 used) | 7.5-20 MHz |
| State | 3/f | 3/f |
| Master timer | 16-bit, 12 states/tick, overflow IRQ | 24-bit, 32 states/tick, no overflow IRQ; plus 16-bit alternate timer |
| HSO | 10 pins, 12-slot CAM, cmd = ch(4) S T, 2 interrupts | 10 (+6) pins, 30 command slots of a 32-slot CAM, cmd = ch(5) S/R A T, 32 interrupts, 4 event counters, auto/manual load |
| HSO resolution | 12 states | 32 states |
| HSI | 8 pins, any edge, FIFO 11, status at ≥8 | 8 pins, rising or either edge per pin, FIFO 15, interrupt at ≥8, status at ≥12 |
| HSI shortest pulse / rate | 2 states / 1 per 16 | 32 states / 1 per 32 |
| A/D | 13 ch, no S/H, 176 states, one start mode | 16 ch, S/H, 174 states, immediate + HSO-timed with arbitration |
| Interrupts | 8, two levels, IOS b4/b5 track level | 40, one level, I cleared on entry, RETEI |
| Watchdog | 46,080-49,152 states, always on | 122,880-131,072 states, off until first write, reset-cause bit |
| IOS reset | 0xC8 | 0x48 |
| BIDI reset | output, low | input |
| LSO reset | 0x00 | 0x80 |

---

## 15. CONFLICTs

| # | Topic | Statement A | Statement B | Preferred, and why |
|---|---|---|---|---|
| C1 | 8065 I/O pending/mask bit order (0x0008/0x0009) | Prose: FIFO 50 % full sets bit 7 (6-5.8.3, PDF 161); reset may leave "bits 4 (Input Data Available) and 7 (FIFO 50% Full)" set (PDF 163); alternate-timer overflow sets bit 7 (PDF 179) | Table 6-20 (PDF 209, image): bit 0 50 % full, 1 INT, 2 HSI0, 3 data available, 4 HSI1, 5 immediate A/D, 6 timed A/D, 7 alt-timer overflow; prose agrees for bits 5, 6, 7 (PDF 204, 179) | **Table 6-20.** P3M enables I/O mask bits 1 and 2 and has live handlers exactly at priorities 17 (INT) and 18 (HSI0); the 0x43E1 INT handler is gated by the same flag as mask bit 1 (FACT, section 7.1) |
| C2 | 8065 used-slot-count (0x1B) reset value | 00011110b = 0x1E, "all 30 slots" (6-5.9.1.4, PDF 171, image; Fig 6-14: 11110 = all 30) | 00011010b = 0x1A (Table 6-23 PDF 220 image; 6-5.9.10 PDF 181 image; SM 6-11.11 PDF 321 "^1A") | **Resolved: 0x1E** after an external reset, **0x5E** after a watchdog reset (bit 6 = watchdog cause). Pocket B3 (hr_06) gives exactly these two values, they match the field definition, and all three 0x1A sources also say "all slots available", which 0x1A (26 = slots #0-#25) does not mean |
| C3 | 8065 alternate-timer pins | HSI2 = reset, HSI3 = clock (Table 6-3 PDF 142; Table 6-10 PDF 163) | HSI3 = reset (LSU bit 6 "HSI3 reset enable"), HSI2 = clock (LSU bit 7) (Table 6-13 PDF 170, the register definition; 6-5.9.9 PDF 180-181; SM PDF 321; Pocket B5, hr_07) | **Resolved: B.** The register definition, the SM and the pocket guide agree; 6-5.9.5 (PDF 178-179) names neither pin and does not count for either side. No ROM found decides it: the byte scan of 40 EEC-IV/EEC-V 8065 images (`runs/sfrscan-8065.txt`) found no immediate write to LSU (0x1E) with bit 6 or 7 set (RZASA images store registers into 0x1B/0x1A; not walked). That scan supports "no such write found", not "none exists" |
| C4 | 8065 T bit on HSO codes 0x10-0x15 | Table 6-11 (PDF 167): interrupt "for channels ^00 thru ^0F and ^16 thru ^1F only" | Table 6-19/6-20 assign interrupts to 0x10-0x15; 6-5.9.7 (timed A/D start "may be generated … if bit 7 is set"), 6-5.9.5 (alt-timer reset), 6-5.9.3 (counter stop) | **B** (five statements vs one). P3M's HSO mask #2 = 0x00C0 uses only 0x16-0x17, so the ROM does not decide it |
| C5 | 8065 IOS bits 5 and 6 | 6-5.9.1.6 (PDF 172): time/count register full sets "bit 5"; 6-5.9.2.3 (PDF 175): "bit 6 (Time/Count Read Register Full bit)"; 6-5.9.10: reset clears "bit 6 (Output Data Ready)" and "bit 1 (CAM or Output Buffer Full)" | Fig 6-33 / Table 6-21 (PDF 214-215): b5 time/count full, b6 timed A/D done, b0 CAM full; reset value 0x48 (b6, b3 set) | **Fig 6-33**, which matches the reset value |
| C6 | 8065 edge/mode register address | 6-5.8.1 prose "(^001F)" (PDF 160) | Table 6-5 (PDF 147) and Fig 6-8: 0x001A | **0x001A.** P3M writes 0x20 to 0x1A at 0x6674 and uses 0x1F only as slot select (`orb R1f,80`) |
| C7 | 8065 BIDI write-to-read wait | 12 states (6-5.11, PDF 184) | 32 states, "e.g. 8 NOPs", outputs updated at the start of a 32-state timer period (§6-12, PDF 238) | **Open; lean 32** (the stated mechanism is the timer tick, which is 32 states on the 8065). Settles: bench test |
| C8 | 8061 CAM after reset | "Output Carousel Stack: Indeterminate" (Table 5-9, PDF 102, image) | "output holding buffer and output command stack are cleared" (5-3.8.6, PDF 85) | **Open.** Software should not rely on an empty CAM after reset |
| C9 | 8061 FIFO → holding time | up to 24 states (HWREF 5-3.7.5, PDF 81) | up to 12 states (SM 5-14, PDF 246) | **24** (HWREF gives the mechanism: 2 states per slot over 11 slots + 2) |
| C10 | 8061 pending bit for HSI data available | prose 5-3.7.7 (PDF 81): "Bits 4 (Input Data Available), 6, 7" | Table 5-7 (PDF 95, image): bit 3 | **Table 5-7**; the emulator (`periph.rs` HSI_DATA = 3) and A9L's vector at 0x2016 agree |
| C11 | 8061 HSO channels A-E without the T bit | 5-3.8.1 (PDF 83) and Table 5-6: codes A-E "will generate an Output Interrupt #1 if written" | Fig 5-14 (PDF 83): "if coded in a command with bit 5 set" | **Open; lean Fig 5-14.** Settles: bench test; strategies use 0x2A (T set), which works either way |
| C12 | 8061 LSO edge time | <10 µs at 60 pF (5-3.9.1, PDF 86) | 200 ns max (AC table at 15 MHz, PDF 122) | Both are limits; 200 ns is the tested AC figure |
| C13 | Interrupt entry (`F7`) cost | HWREF Table 5-12 cell "?3/23" at 600 dpi (PDF 114); Table 6-26 text layer "2V23" (PDF 234) | Pocket C10 (hr_15): "21/23" (on-chip / off-chip stack); SM Table A-2: 8065 `F7` "a one-byte, 23-machine state interrupt instruction" (PDF 462) | **Resolved: 21 states with an on-chip stack, 23 off-chip**, both CPUs. The pocket scan is legible; the HWREF cells are the same two-figure layout. (An earlier note in this step said the pocket page C10 was not in the archive; it is scan hr_15) |
| C14 | Cloud vs Ford, 8061 | Cloud: HSI interrupt on first entry or impending overflow; per-input positive/negative selection; watchdog = 16-bit counter incremented every state (PDF 8-9) | Ford: no such HSI interrupts or edge selection on the 8061; watchdog = 4-bit counter on the timer chain (sections 4, 8) | **Ford** (primary). Cloud's text matches 8096-style hardware |
| C15 | 8065 HSI resolution figure | "+1.8 to +3.6 µs" at 20 MHz (6-5.8.6, PDF 163, image) | 32-state sample window in the same paragraph; "0 to +4.8 µs" (PDF 135) | **32 states.** 1.8 µs is 12 states at 20 MHz: an 8061 figure carried over |
| C16 | 8061 PSW I bit at interrupt entry and RETI | Table 5-3 (PDF 73): I "cleared upon interrupt vectoring"; RETI is "Return and Enable Interrupt" and sets I | 5-3.11.1 (PDF 95-97) lists only EI/DI as changing I and describes entry without it; Fig 5-21 has high-level interrupts preempting low-level ISRs; 6-0 and 6-8 (PDF 134, 222): the 8061 RETI "does not" re-enable interrupts; SM example (PDF 247) does `PUSHP; DI` at ISR entry | **Lean B** (not cleared on entry; RETI does not set I). INFERENCE from A9L: its ISR bodies (0x25B9-0x27A5) contain no `EI`, so under A a low-level A9L ISR could never be preempted by a high-level one, which is the point of Ford's two-level scheme; under B they are preemptible as Fig 5-21 shows. Its ISRs end `DI; NOP; POPP; RETI`, which works under either reading |
| C17 | 8065 event counter pins | Table 6-3 (PDF 142): "HSI3 thru HSI7 … counters #0 thru #4" | Tables 6-10, 6-11, 6-5.9.3: HSI4-HSI7 → counters #1-#4 | **B** (four counters, four pins) |
| C18 | Alternate timer overflow direction | 6-5.9.5 (PDF 179): "rolls-over from ^0000 to ^FFFF" | Table 6-19 (PDF 208): "increments from ^FFFF to ^0000" | **B** (an up-counter) |
| C19 | HLOS INJ PW latency | pin table: 9-26 DUCE states (PDF 402) | 17-3.8.2: 9-27 states (PDF 422) | Open (one state); use 27 as the bound |
| C20 | A/D 8065 conversion time | Table 1-2: 8.7 µs | Chapter 6: 26.1 µs at 20 MHz (PDF 136, 138) and 174 states (Table 6-8 PDF 157, 6-5.14 PDF 202/207, PDF 240); pocket B3: 174 states, 26.1 µs | **174 states.** Resolved in section 6.2 |
| C21 | Max crystal for EEC-V | community "24 MHz" | HWREF: 20 MHz max (Table 1-2, Table 6-3, Table A-8) | Ford limit is FACT; which crystal each EEC-V image expects is ROM-decidable but was not searched in this step (section 16) |
| C22 | Reset sequence length | HWREF: 5 states on the 8061 (microcode `FD`, 5-4.1 PDF 101), 12 on the 8065 (microcode `FF`, 6-7.1 PDF 219) | Pocket C10 (hr_15): 12 states after an external reset, 14 after a watchdog reset, for both CPUs | **Open; lean HWREF** for each CPU (it names the microcode sequence). Settles: bench measurement from RESET rising (or watchdog expiry) to the first fetch at 0x2000 |
| C23 | 8065 HSI edge/mode (0x1A) bit polarity | HWREF 6-5.8.1 (PDF 159-160): 1 = either edge, 0 = rising edge | Pocket B4 (hr_07): 1 = rising edge, 0 = either edge | **Open; lean B.** INFERENCE: P3M writes 0x20 to 0x1A (only HSI5 set) and its HSI handler (`runs/p3m-hsi-listing.txt`, 0x40C3-0x4148) XORs the new HSI data byte (0x0D) with the previous one, ANDs the result with the HSI transition mask register (0x0C, register operand at 0x40E8), and dispatches on *changes* of channels 1, 6, 0, 7 and 2 in both directions, but tests only the *level* of channel 5 (0x410E). A change-of-state dispatch on a rising-only pin would see each fall only when some other pin next raised an event, so the code needs either-edge on bits that are 0 and fits rising-only on the one bit that is 1. Settles: bench test |
| C24 | 8065 I/O status (0x0A) reset value | HWREF: 0x48 (Table 6-23 PDF 220; Fig 6-33) | Pocket B3 (hr_06): ^68 | **HWREF 0x48.** INFERENCE: bit 5 is "time/count read register full" (Fig 6-33), and HSO reset empties the time/count register (Table 6-23), so bit 5 should read 0 at reset. Settles finally: silicon read after reset |
| C25 | 8065 interrupt-controller and slot-select reset values | HWREF Table 6-23 (PDF 220): I/O interrupt mask not cleared; HSO slot select cleared (^00) | Pocket B3 (hr_06): I/O interrupt mask ^00 (HSO masks 1 and 2 indeterminate); slot select 000y yyyy (y indeterminate); HSI data/time holding registers ^00 / ^0000 where HWREF 6-5.8.9 (PDF 163) says indeterminate | **Open.** Software must initialise all masks and the slot select either way (P3M does, 0x6670-0x6698) and must not read the HSI holding registers before data-available. Settles: silicon read after reset |

---

## 16. UNKNOWN, with what would settle each

Only items no Ford document and no ROM on disk decides. Resolved in this step and removed from
this list: `F7` cost (C13), used-slot-count reset value (C2), alternate-timer pins (C3), 8065 A/D
time (C20), expander interface times (Table 6-15, now in section 5), DUCE HLOS key values (now in
section 13.3).

| Item | Why the documents and ROMs on disk do not settle it | What settles it |
|---|---|---|
| 8065 BIDI write-to-read wait, 12 or 32 states (C7; lean 32) | Ford gives both | bench test |
| 8061 CAM contents after reset (C8) | Ford gives both | bench test |
| 8061 HSO channels A-E without T (C11; lean Fig 5-14) | Ford gives both; ROMs always set T | bench test |
| 8061 I bit at entry and RETI (C16; lean not cleared) | Ford contradicts itself; A9L fits either reading, B by inference only | bench test, or an 8061 ROM that relies on one reading |
| Reset sequence 5/12 vs 12/14 states (C22; lean HWREF) | HWREF and the pocket guide differ | bench timing from RESET rise to first fetch |
| 8065 edge/mode polarity (C23; lean pocket: 1 = rising) | HWREF and the pocket guide differ; P3M fits the pocket guide by inference | bench test |
| 8065 I/O interrupt mask, slot select and HSI holding registers after reset (C25) | HWREF and the pocket guide differ; ROMs initialise both | silicon read after reset |
| 8065 opposite-command cancel in the same tick | 8065 text gives only slot clear; order of slot processing within a scan is not stated for auto-loaded slots | bench test |
| EBC (81C66) registers and timing | FACT: no Ford document on disk has them. HWREF chapter 18 is "To Be Supplied" (PDF 5); SM chapter 9 (PDF 439) says it "is currently unavailable and will be provided as an update". The SM gives only the EBC address window (Table D-5, PDF 477: 0x0F00-0x0F3F, mask option "D", the only option for the 81C66) | the "EEC Bus Controller (EBC) Functional Specification" listed among the SM references (PDF 14), not on disk |

Decidable from ROMs on disk but not done in this step (not UNKNOWN):
- EEC-V production crystal frequencies (C21): run the 8065 version of rom-demand's 1 ms-tick
  search over the EEC-V images, using the 32-state tick (96/f).

---

## 17. Evidence produced in this step

This file: `<work>/silicon.md`.
Run outputs: `../runs/`.

All under `<work>/`:
- `txt/`: `pdftotext -layout` dumps of HWREF, SM, Cloud (both), Using8096, the console course text;
  `tools/pg.sh` and `tools/page.sh` map text to PDF pages.
- `img/`: page renders used for the image-only tables cited above (including `t615-193.png`,
  Table 6-15; `int61*-114.png`, Table 5-12; `sw-321.png`, SM LSU definition).
- `thumb/`: crops of the pocket guide scans used (`research/10-sources/EEC-IV_hbook/EEC-IV-hr_NN-m.jpg`,
  file names `tNN`/`cNN` follow the scan number NN). Cited in this file: hr_06 (B2 8065 register
  map, B3 8065 reset values and timing table), hr_07 (B4 HSI edge/mode, B5 HSO LSU bits),
  hr_15 (C10 instruction and interrupt timing, reset sequence).
- `runs/p3m-intmask-listing.txt`: `dclscan listing`/`hexdump` of P3M (vector table 0x2010-0x205F,
  stub 0x2072, mask set-up 0x6670-0x6698, handlers 0x40C3 and 0x43E1). Tool built with
  `CARGO_TARGET_DIR=<work>/target` from `research/06-diagnostics/dcl-research/tools`.
- `runs/p3m-hsi-listing.txt`: P3M HSI handler (0x40B0-0x4148), HSO manual-load slot reservation at
  initialisation (0x20C0-0x2100), edge/mode write (0x6674, `ldb R1a,20`).
- `runs/sfrscan-8065.txt` from `tools/sfrscan.py`: raw byte-pattern scan of 40 8065 images
  (EEC-IV and EEC-V catalog entries) for immediate loads, stores, reads and bit tests of 0x1A,
  0x1B and 0x1E. Raw matches only, each one to be checked with a listing. Result: no image writes
  LSU bits 6-7 by immediate; NGIC9-family images write 0x1A = 0x00, P3M/CCAQA 0x20; register-source
  stores to 0x1A/0x1B appear only in the RZASA images (not walked).

Existing notes checked against the primary pages:
- `02-processors/8061/technical-notes.md` §4.4 watchdog reset "14 states": from the pocket guide
  (C10), conflicts with HWREF (5 states on the 8061): CONFLICT C22. §5.6 15 MHz MBus table rows are
  wrong (see section 12.2); §6.2 "start-on-write INFERENCE" is FACT (HWREF 5-3.10.1).
- `02-processors/8065/technical-notes.md` §2.3 "8.7 µs" (resolved in section 6.2); §7.3 "status bits
  3 / 6" (correct per Fig 6-33).
- rom-demand §1 states the tick rule as 36/f; that is the 8061 rule only (8065: 96/f).
