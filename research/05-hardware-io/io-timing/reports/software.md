> **Archived input to [`../../io-timing.md`](../../io-timing.md).** Research report on the per-strategy software timing (headless runs of seven 8061 images with the iotiming profiler), written 2026-11-21 against main `3ac0a0a`. The reference page is the reconciled position: where this report and `io-timing.md` differ, `io-timing.md` the Reconciliation section (§11) says which statement holds and why. Paths: `<repo>` is the repository root; `<work>` and `<scratch>` were the research working directories, and files under them other than the run logs and tools copied to [`../runs/`](../runs/) and [`../tools/`](../tools/) were not kept (page renders, `pdftotext` extracts, listing caches); [`../tools/scripts/pg.sh`](../tools/scripts/pg.sh) and `page.sh` regenerate the page lookups from a `pdftotext -layout` extract. Branch `hw-boards`, cited below as `git show hw-boards:...`, was merged into main as `a7afb11` and deleted; its files are now at `research/05-hardware-io/boards/` on main.

# EEC-IV software timing per strategy

Status: 2026-11-21, main `3ac0a0a`. Research only. Labels: **FACT** (read from a primary document, a ROM
listing, or a saved run log), **INFERENCE**, **UNKNOWN** (with what would settle it), **CONFLICT**.

Strategies covered: A9L (GUFB), ANY1, X1L, ZA0 (CBAZA), DZA1 (CZAJL, 18 MHz), DC (LUX0 family, 12 MHz),
ANTI (GHAJ0) and P3M (8065). Ports are covered here as **software write rates**: how often the code
can change each LSO, BIDI, off-chip and DUCE output. The electrical side of the ports is not covered.

Paths below were relative to the research working directory `<work>/`: `runs/` is now [`../runs/`](../runs/), `tool/` is [`../tools/iotiming/`](../tools/iotiming/), `scripts/` is [`../tools/scripts/`](../tools/scripts/); `lst/` (listing cache) was not kept and is rebuilt by `around.sh`.

| Short name | Source |
|---|---|
| HWREF | `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` |
| SM | `research/10-sources/EEC-IV_Software_Manual.pdf` |
| A9L listing | `emulator/testdata/A9L_lst.txt` (OpenEEC SAD listing) |
| Other listings | walked-code listings from the dcl-research `listing` tool, saved as `lst/<image>.lst`. Addresses in this report are CPU addresses. |
| Runs | `runs/sw-*.txt`. The first line of each log is the exact command. RPM sweeps are in `runs/sweep/`. |
| Crystals | `git show hw-boards:research/05-hardware-io/boards/eec-iv/rom-demand.md` §1 |

---

## 0. Method, and what the numbers mean

### 0.1 The tool

`tool/src/main.rs` builds `iotiming`, a crate that depends on the repo emulator. It is built with
`CARGO_TARGET_DIR=…/iotiming/target`. It steps the 8061 core one instruction at a time and records:

- **Interrupts:** every entry and RETI, so it gets rate, interval, duration (entry to RETI, nesting
  included) and latency (pending bit set to entry).
- **Interrupt-disabled windows** at base level.
- **SFR writes:** every write to INT_Mask (0x08), HSI_Mask (0x0C), A/D command (0x04), watchdog
  (0x05), LSO (0x02), BIDI (0x03), and the 0x0900-0x09FF companion window, each with its PC and
  the bits it changed.
- **HSO:** every command entering the CAM, with its lead (time tag minus the timer at the write) and
  its PC.
- **HSI:** CAM and FIFO occupancy, and the age of each HSI entry when it is popped.
- **Background passes:** PC markers plus a "span" (start PC to end PC).

Helpers in `scripts/`:
- `dispatch.py` finds the background dispatcher and its task lists.
- `around.sh` prints listing context.
- `runs.sh` and `sweep.sh` are the batch commands.
- `summ.py` and `pass.py` summarise the logs.

### 0.2 Two clocks

**emu.** The emulator's own state count (`cpu.rs` `base_states`, coarse per-instruction costs). It
drives the master timer, HSO, HSI and the watchdog in the run.
- **FACT** (run logs): every "emu" number is what the emulator did.

**ford.** The same instruction stream recounted with the Software Manual's execution states.
- **FACT:** the recount table comes from SM ch. 3, the instruction pages. "x/y" is an internal
  operand (0x00-0xFF) / an external operand (0x0100+). SM Table 2-3, p. 2-11, puts only 0x0000-0x00FF
  on the 8061 chip.
- The table, as coded in `ford_pre()`:

  | Instructions | Direct | Imm | Indirect | Auto-inc | Short idx | Long idx |
  |---|---|---|---|---|---|---|
  | 2-operand and LD | 4 | 4 byte / 5 word | 6/11 | 7/12 | 6/11 | 7/12 |
  | 3-operand | 5 | 5/6 | 7/12 | 8/13 | 7/12 | 8/13 |
  | ST | 4 | – | 7/12 | 8/13 | 7/12 | 8/13 |
  | ML2W, DIVW | 26 | 27 | 28/33 | 29/34 | 28/33 | 29/34 |

  | Instruction | States |
  |---|---|
  | ML2B | 17 to 20/25 |
  | DIVB, ML3B | 18 to 21/26 |
  | ML3W | 27 to 30/35 |
  | shifts | 8 + count |
  | NORM | 11 + count |
  | Jcc | 4, or 8 taken |
  | JB, JNB, DJNZ | 5, or 9 taken |
  | SJMP, LJMP | 8 |
  | CALL, SCALL | 12 / 15 (internal / external stack) |
  | RET, RETI | 12 / 16 |
  | PUSHP | 8 / 12 |
  | POPP | 9 / 13 |
  | PUSH, POP | per their pages |
  | SIGND | +4 |

- **INFERENCE:** interrupt entry is 21/23 states. This is from the pocket guide C10 as transcribed in
  `research/03-instruction-set/tables.md` §7, not re-read from the scan.
- **INFERENCE:** a few OCR gaps in the table were filled by the family pattern: ML2B direct, ML3B
  direct and immediate, AD3B immediate.

**How the two compare.**
- **FACT** (all logs): ford/emu = 1.15-1.19.
- So the emulator undercounts real 8061 time by 15-19 %. The causes are the external-operand +5,
  taken branches +4, the external stack, and shift counts.
- **Durations in this report are quoted as emu / ford.** The ford figure is the better estimate of
  the hardware: **INFERENCE**, since it rests on the SM table.

**Background pass correction.**
- The ford recount does not move the emulator's timer, so ISR rates come from the emulator.
- Corrected pass time: `T ≈ B_ford / (1 − L_ford)`.
  - `B_ford` = base-level ford time per pass.
  - `L_ford` = sum over ISRs of (rate × ford duration).
- This is **INFERENCE**. It is not computable when `L_ford ≥ 100 %`.

### 0.3 Crystals and stimulus

**Crystal per image.** FACT, rom-demand.md §1: 15 MHz for A9L, ANY1, X1L, ZA0, ANTI; 18 MHz for DZA1;
12 MHz for DC (selected by calibration byte 0x8E13 = 0).

**Conversion.** The emulator runs a fixed state count. The tool converts real-world stimulus
frequencies to states with state = 3 / f_xtal, so each strategy sees, in its own timer ticks, the
edge spacing it would see on its own board.
- So DZA1 and DC numbers in µs are at 18 and 12 MHz.
- **FACT** (logs): the 1 ms tick lands at 1002-1006 µs for all three crystals.

**Plant.** Only A9L has an engine plant: `EngineSim::a9l()`, warm (90 °C) and self-started.
- Its load points hold RPM on a dyno at WOT, ramped up after start.

**Other images.** They get synthetic inputs:
- a 50 % square wave PIP on HSI0;
- square waves on the other HSI lines the strategy enables: BP 159 Hz on HSI2, VSS 130 Hz on HSI5, IDM
  at the spark rate on HSI7;
- constant A/D (512, or MAF ch6 = 900 and TP ch7 = 800 for "load").

What this stimulus lacks:
- **No signature PIP and no CID**, so the sequential strategies run unsynced. INFERENCE from A9L
  (`research/05-hardware-io/engine-sim-a9l.md` §5.4): they still fuel, at an arbitrary phase.
- Injectors stop at 6000 RPM on ANY1 (no ch6/ch7 commands) and DC ("set"-only commands): FACT
  (runs). That this is the strategies' own rev or fuel cut is INFERENCE. Their load points are taken
  from the 2000-5000 RPM sweep.
- **Which background list ran** (A = normal, B, C = the list chosen when R2A.5 is set) was checked by
  marking a task that is only in list A and one only in list C (FACT, `runs/lists/`). At idle with no
  load inputs, ZA0 and ANTI spend part of the time in list C:
  - ZA0: 100 list-A and 160 list-C passes in 4 s. The C entry sets R2A.5 at 2C12 under KOER-like
    conditions (Ree.7, Re1.7, R2A.2, RPM thresholds; listing 2B87-2C12).
  - ANTI: 100 A, 174 C. Entry at 2B88.
  - INFERENCE: some default input reads as a self-test request for these two. Which input is UNKNOWN;
    tracing Ree.7 and Re1.7 back to their input would settle it.
  - Every other point (all strategies, 2000-6000 RPM with load inputs) ran list A only. So the
    2000 RPM row is the low-load normal-mode figure for ZA0 and ANTI.

---

## 1. Silicon facts used (primary documents)

| Item | Value | Label / source |
|---|---|---|
| Machine state | 3 / f_xtal: 200 ns at 15 MHz, 167 ns at 18 MHz, 250 ns at 12 MHz | FACT, HWREF Table 5-4 note 1 |
| Master timer tick | 12 states = 36 / f_xtal: 2.4 / 2.0 / 3.0 µs. Wrap 157.29 / 131.07 / 196.61 ms | FACT, HWREF Table 5-4 notes 2-3 |
| Watchdog | **What it is.** A divide-by-16 counter clocked by the 8th stage of the master timer. Any reference to 0x0005 restarts it. Nothing disables it.<br>**Period.** 46,080-49,152 states:<br>• 9.22-9.83 ms at 15 MHz<br>• 7.68-8.19 ms at 18 MHz<br>• 11.52-12.29 ms at 12 MHz | FACT, HWREF §5-3.13 p. 5-43/5-44 and Table 5-4 notes 4, 5, 7 |
| A/D conversion | 176 states: 35.2 µs at 15 MHz, 29.3 µs at 18 MHz, 44.0 µs at 12 MHz | FACT, HWREF Table 5-4 note 6 |
| HSI capacity | 11 × 24-bit FIFO plus a 24-bit holding register: **12 events** before loss. "If the stack becomes full, subsequent FIFO load requests are ignored". Status bit 1 at ≥ 8 items | FACT, HWREF §5-3.7 and 5-3.7.3 (p. 5-23/5-24), I/O status b1 |
| HSO | 12-entry CAM ("Carousel Access Memory") plus a holding register. All 12 words are compared in 12 states, so the time resolution of an output is 12 states (one tick; 2.0 µs at 18 MHz) | FACT, HWREF §5-3.8 and §5-3.8.5 "HSO port output resolution" |
| Interrupt levels (8061) | **Levels.** HSI0 (7), HSI1 (6) and HSO1 (5) are high; EXT (4), HSI data (3), A/D (2), timer overflow (1) and HSO2 (0) are low.<br>**Nesting.** A high-level interrupt can interrupt a low-level routine, not the converse. A second interrupt of the same level waits until the routine in progress completes and one base-level instruction has run.<br>This is what makes HSI0 wait for a whole HSO1 ISR. | FACT, HWREF Table 5-6 (p. 5-37/5-38) and §5-3.11.1 (p. 5-39/5-40, Fig. 5-21) |
| DUCE HLOS count (81C65) | **Function.** A 16-bit down-counter, decremented once every 18 DUCE states. At zero the DUCE goes to HLOS (limp) mode.<br>**Range.** 0x0001-0xFFFF (18 to 1,179,630 DUCE states).<br>**Write rule.** Writable only after the keys 0xED and 0xCB are written to the first and second key registers. Any other access to the 0x09xx window re-locks it. | FACT, HWREF §17-3.7.1-17-3.7.2, p. 17-14/17-15, Fig. 17-9 |
| CART frame | (2 + FLR) × 24 bit times. The CART pulses INT once per frame, at the start, when CCR bit 4 is set | FACT, HWREF §16-3.2.12 "Interrupt generator" and the CART frame description (idle slot 24 bits long). The (2 + FLR) × 24 formula is from `research/06-diagnostics/dcl-research/cart-register-map.md` §14; the runs' 11.25 ms and 22.5 ms frames match it |

---

## 2. Cross-strategy summary

All rates are measured in the emulator. "Idle" is 700-900 RPM. µs are at each image's own crystal.

| | A9L | ANY1 | X1L | ZA0 | DZA1 | DC | ANTI |
|---|---|---|---|---|---|---|---|
| Crystal | 15 | 15 | 15 | 15 | **18** | **12** | 15 |
| 1 ms tick: HSO ch A, cmd 0x2A, HSO1 vector | `ad3w Re,R6,1a1` @25bd: now + 417 ticks | `[R74+c8]` (timer at entry) + 0x1A1 @4b9a | R50 + 0x1A1 @3f29 | R50 + 0x1A1 @5622 | R50 + **0x1F4** @4f94 (500 × 2.0 µs) | R6 + **[0x33A] = 0x14D** @2611 (333 × 3.0 µs) | **R62 += 0x1A1** @5809, drift-free |
| HSO1 ISR entry interval, idle (min / med / max) | 1005 / 1008 / 1967 µs | 1004 / 1006 / 1721 | 1004 / 1006 / 1487 | 1005 / 1008 / 2476 | 1003 / 1004 / 1864 | 1004 / 1006 / 1705 | 948 / 1001 / 1054<br>tick time tags 999-1003 |
| Other periodic interrupts | <ul><li>Timer overflow, 157 ms</li><li>HSO2 5 ms software interrupt (0x823 ticks), console only, not exercised</li></ul> | Timer overflow | Timer overflow | Timer overflow | Timer overflow, 131 ms | Timer overflow, 197 ms | Timer overflow |
| INT_Mask in run | 0xA1: HSO2, HSO1, HSI0 | 0xB1: + EXT (CART) | 0xB1 | 0xB1 | 0xB1 | 0xA1 | 0xB1 base; **0x20** in the deferred level |
| AD_DONE, HSI_DATA, HSI1 vectors | bare `reti` (I_Ignore 0x2750) | `reti` | `reti` | `reti` | `reti` | `reti` | `reti` |
| Background dispatcher, list | 0x2151, R9A, lists at 0x218A | 0x21E2, R99, 0x2264 | 0x21B8, R9B, 0x21E2 | 0x2212, RE3, 0x22BA | 0x21EA, RE3, 0x2290 | 0x22D0, R98, 0x22FE | 0x2151, R95, 0x21E6 |
| Pass marker (Set_Tasklist) | 0x2174 | 0x21FA | 0x21D0 | 0x224F | 0x2226 | 0x22EB | 0x2178 |
| Background list in the runs | A at every point | A | A | **idle: A and C mixed** (100 A, 160 C passes in 4 s); 2000-6000: A | A | A | **idle: A and C mixed** (100 A, 174 C); 2000-6000: A |
| Background pass, idle, emu median (min-max) | 20.7 (19.3-22.4) ms | 21.3 (20.5-23.1) | 14.6 (14.1-15.9) | 10.3 (9.0-26.9), A/C mix | 22.7 (20.9-24.5) | 21.4 (16.6-22.2) | 9.7 (8.1-26.4), A/C mix |
| Background pass, 2000 RPM, list A, emu median | 27.9 ms | 24.4 | 20.5 | 32.1 | 28.0 | 28.4 | 28.0 |
| Pass, idle, corrected T_est | 27.2 ms | 27.4 | 19.0 | 12.9 (A/C mix) | 28.2 | 27.3 | 11.5 (A/C mix) |
| Pass at 5000 RPM, emu median / T_est | 53.8 / 120 ms | 32.0 / 47.1 | 24.7 / 35.4 | 59.5 / 105 | 43.4 / 67.0 | 49.2 / 92.0 | 34.7 / 41.6 |
| HSO RAM queue | Linked list HSOQ at 0x2C5, 5-byte entries | 6 descriptor slots 0x4744-0x4750 | 6 slots 0x3B0C-0x3B18 | 10 slots 0x53FC-0x5410 | 10 slots 0x4DEC-0x4E00 | Linked list at 0x286 (A9L form) | 10 slots 0x5602-0x5616 |
| Queue horizon (load into CAM when due within) | 0x446 = 2.63 ms | 0x683 = 4.00 ms | 0x683 = 4.00 ms | 0x9C4 = 6.00 ms | 0xBB8 = 6.00 ms | [0x324] = 0x36B = 2.63 ms | 0x683 = 4.00 ms |
| Queue scan rate | every 1 ms tick | every 2nd tick | every 2nd tick | every 2nd tick | every 2nd tick | every tick | every 2nd tick, deferred level |
| Max HSO lead seen | 1076 ticks | 1669 | 1638 | 2470 | 2963 | 856 | 1642 |
| LSO/BIDI written | once per tick (25FE/2601), plus 092F | per tick (4BAC/4BB2/4BB8) | per tick (3F3B/3F41/3F47) | per tick (5634/5637); DUCE DCO3 = 0x0000/0xFFFF from R47.5 every tick (555E) | per tick (4FA6/4FA9); DCO3 toggled only while its DOL-style counter Rca > 1 (4F37-4F50) | per tick (2658/265B/2661) | per tick, at ISR entry (573A/573D); DCO3 toggled while counter Rbc > 1 (584F-586B) |
| HSI service | <ul><li>HSI0 interrupt reads the whole FIFO (Read_hsi 0x2533 loop)</li><li>Also polled 3× in the 1 ms ISR</li><li>HSI_DATA interrupt not used</li></ul> | same form (48DC) | same form (3CAB) | same form (5398) | same form (4D7D) | same form | <ul><li>HSI0 ISR only hands over to the deferred level</li><li>Read_hsi 0x5620 runs at INT_Mask 0x20</li></ul> |
| HSI max occupancy / lost, all stable runs | 5 / 0 | 4 / 0 | 4 / 0 | 5 / 0 | 4 / 0<br>**12 / 53 at 3000** (see §3.5) | 3 / 0 | 4 / 0 |
| HSI max age at pop, all stable runs | 1.31 ms (5000) | 1.02 ms | 1.11 ms | 1.49 ms (list A runs); 2.88 ms at the idle A/C mix | 1.12 ms | 1.23 ms | 1.17 ms (see note) |
| A/D: MAF ch6 | every tick (33E1) plus every PIP edge (27CA) | tick (497C) + PIP edge (531C) | tick (3D4B) + PIP edge (460C) | tick (5460) + PIP edge (5E87) | tick (4E4D) + PIP edge (5AE5) | once per pass (2396); **ch12 every PIP edge** | every PIP edge (5FF8) only |
| A/D: other channels | once per background pass | once per pass | once per pass | once per pass (ch7 also ~131/s) | once per pass | once per pass | once per pass |
| Watchdog kick (0x05) | `incb R5` @2701, in the 1 ms ISR when timer-high − Wd_time ≥ 2 | @4C8A, every 2nd tick | @400F, every 2nd tick | @5718, every 2nd tick, **gated on background progress** ([R74+44]) | @5091, every 2nd tick, **gated** (RC9) | @2765, A9L form | `incb R5` @56B7, **gated** (REC, `djnz`)<br>also `clrb R5` @563F in Read_hsi, not gated |
| Kick interval, idle, min / med / max | 0.66 / 1.41 / 2.88 ms | 1.96 / 2.01 / 2.74 | 1.23 / 2.01 / 2.90 | 1.14 / 2.02 / 3.48 | 1.09 / 2.01 / 3.11 | 0.80 / 1.89 / 2.77 | 0.04 / 1.10 / 3.90 |
| Worst kick gap, all stable runs / minimum watchdog period | 3.54 ms (3000) / 9.22 | 3.40 (5000) / 9.22 | 3.14 (5000) / 9.22 | 4.09 (6000) / 9.22 | 3.41 (5000) / 7.68<br>**reset at 3000 RPM** | 3.77 (6000) / 11.52 | 3.90 (idle) / 9.22 |
| Second watchdog (DUCE HLOS) | none | none | none | HLOS count 0x15B3, keys ED/CB, every 2nd tick | 0x1A0A, every 2nd tick | none | 0x15B3, every 2nd tick |
| DCL/CART | no CART code | 19200; 11.25 ms frames (FLR 7) | 19200; 11.25 ms frames | 9600; 22.5 ms frames | starts in CART mode at 2400 (not run) | broadcast at 2400, calibration-disabled (not run) | 9600 (not run) |

Labels for the table:
- Rates, intervals, occupancies and passes are **FACT (runs)**: `runs/sw-<strategy>_idle.txt`,
  `runs/sweep/sw-<strategy>_<rpm>.txt`, `runs/pass-summary.txt`. The HSI, kick and MAF rows were
  regenerated from the logs by `scripts/table.py`.
- "All stable runs" means idle plus 2000-5000 RPM plus the 6000 RPM run, excluding DZA1 3000 and 6000.
- ANTI HSI age: five runs also show one pop "157,284 µs" old, which is exactly 65,535 ticks. The time
  tag is the edge time + 2 ticks (HWREF §5-3.7, "time loaded into stack with transition is n+2"). An
  entry popped within one tick of capture therefore shows age −1 tick, which the tool's 16-bit
  subtraction wraps. The value is a tool artefact; the true age is ~0 (INFERENCE).
- Code sites, constants, lists and horizons are **FACT (listings)**, quoted in §3.
- T_est is **INFERENCE** (§0.2).

---

## 3. Per strategy

### 3.1 A9L (GUFB, 1989-93 Mustang 5.0, 15 MHz)

**Periodic interrupts.**

- **1 ms tick.** FACT, A9L listing 25B9-25C2: I_HSO_1 at entry does `HSO_Time = IO_Timer + 0x1A1;
  HSO_Cmd = 0x2A` (channel A, interrupt). It skips this while Sto_holdoff (Rd8.0) is set.
  - The re-arm is relative to the timer at ISR entry. So the period is 417 ticks plus the entry
    latency, and it drifts.
  - FACT (run `sw-A9L_idle`): 968/s, intervals 1005/1008/1967 µs (min/med/max).
  - FACT (run `sw-A9L_load6000`): 758/s, intervals 1005/1314/2222 µs.
  - INFERENCE: the drop at 6000 RPM is ISR overload (below). Each tick still runs every task, but late.
- **I/O timer overflow.** Every 65,536 ticks = 157.3 ms. FACT: `I_Timer_OVF` 0x273D extends the
  timer to 24 bits (R12).
  - At the end of the HSO1 ISR, `if INT_Pend.1 then INT_Mask = 2` (271A-271D), so a pending overflow
    is taken next. The overflow handler restores 0xA1 (274C). FACT (listing; run: 63 writes of each).
- **HSO2, 5 ms software interrupt.** FACT, listing 2751-2770 and 27A6-27BF.
  - Re-armed every 0x823 ticks = 5.00 ms on HSO channel F, but only while `LastSWtime ≠ 0`.
  - The listing comments it as the calibration-console time slice. It is never started on the bench
    or with the engine plant (FACT, runs: 0 HSO2 entries).

**ISR load and durations, emu / ford.** FACT for emu; INFERENCE for ford.

| Run | HSO1 rate | HSO1 duration med / max | HSI0 rate | HSI0 duration med / max | ISR load, ford |
|---|---|---|---|---|---|
| idle 700 | 968/s | 292/338, max 1283/1478 µs | 97.5/s | 391/440, max 978/1133 µs | 37.0 + 5.8 % |
| 2000 | 933/s | 324/367 | 267/s | 437/498 | 41 + 20 % |
| 4000 | 800/s | 320/365 | 533/s | 1025/1190 | 35 + 46 % |
| 5000 | 667/s | 513/590 | 667/s | 1235/1437 | 35 + 53 % |
| 6000 WOT | 758/s | 516/594, max 1962/2255 | 790/s | 507/596, max 1586/1818 | 57 + 46 % = **103 %** |

- HSI0 interrupts on both edges in the emulator, as HWREF Table 5-6 states (see §5, item 1).
- With `--rising` at 6000 RPM: HSI0 400/s, with each ISR draining twice the FIFO entries. The total
  load is unchanged (57 + 45 %). FACT, `sw-A9L_load6000_rising`.
- So the edge sense moves where the work is done, not how much work there is.

**Background loop.**
- FACT (listing 2149-2188, 218A-2235): `Backg_loop` 0x2151 runs one task per entry from task list A
  (41 entries at 0x218A, Set_Tasklist included), B (0x21DC) or C (0x21FE).
  - Each task is entered by `push 2151; push [list]; ret`.
  - The last entry of every list, `Set_Tasklist` 0x2174, picks the next list.
  - One pass is from one 0x2174 to the next.
- FACT (runs): the background work per pass is constant (B_ford 15.3-15.6 ms at every RPM). The wall
  time grows with ISR load:

| RPM | emu wall min/med/max (ms) | T_est (ms), INFERENCE |
|---|---|---|
| 700 idle | 19.3 / 20.7 / 22.4 | 27.2 |
| 2000 | 26.1 / 27.9 / 29.0 | 40.1 |
| 3000 | 32.4 / 34.8 / 37.1 | 54.9 |
| 4000 | 42.0 / 44.1 / 45.1 | 80.7 |
| 5000 | 51.6 / 53.8 / 56.2 | 120 |
| 6000 WOT | 115 / 120 / 132 | not computable (L_ford 103 %) |

- INFERENCE: with Ford-manual instruction times, A9L at 6000 RPM WOT with this input set has no time
  left for the background. Progress would come only from the 1 ms tick slipping, because it is
  re-armed relative to "now".
- This rests on: the SM state table, the emulator's interrupt model, and the plant's HSI traffic
  (PIP, IDM, BP and VSS edges, ~2200 FIFO entries/s). A scope capture of LSO6 (the kick pulse) or of
  the background-pass rate on a real module at 6000 RPM would settle it.

**HSO queue (HSOQ) and horizon.** FACT, listing 23BD-2456 (Send_HSO_Cmd) and 260C-26A1 (queue walk
in I_HSO_1).

How an event is sent:
- The 24-bit event time is compared with Reftime.
- **Late, or < 0x0C ticks (29 µs) away:** sent as `Reftime + 0x0D` ("Immediate, Late_output").
- **< 0x446 ticks (2.625 ms) away:** written to the CAM now, at the time minus 1 tick (241B).
- **Further away, or the CAM busy:** queued as a 5-byte entry in the HSOQ linked list at 0x2C5. A
  `No_queue` flag drops it instead.

The queue walk:
- Runs in every 1 ms tick.
- Loads entries that are due within 0x446 ticks, or late. It sets "Bypass_time" when more than 0x42
  ticks (158 µs) are left.

CAM throttle:
- `HQcnt` (RCF) counts CAM entries by 614 µs time slice (eight slices, `Slice_0` 0x3B4-0x3BB).
- When `HQcnt ≥ [TPtr+4]`, the event is queued, not sent. This throttles CAM use per event type.
- On `HSO_OVF` (I/O status b0), HQcnt is forced to 0x0C and the event is queued.

Measured (FACT, runs):
- Lead at write: 650-1076 ticks (≤ 2.58 ms) for injectors and SPOUT.
- The tick (ch A): 416-417 ticks.
- CAM maximum 3 (idle) and 5 (6000 RPM) of 12; holding-register overwrites 0.

**Output change rates.** The LSO, BIDI and off-chip ports are written in one place, once per 1 ms tick
(25F4-2607): LSO = R46, BIDI = R47, 0x092F = R47 >> 2. Bit names are FACT from the listing header and
`research/05-hardware-io/hsi-koeo-research/ports-sto-path.md` §2.1.

| Output | Port bit | How it is driven | Fastest change |
|---|---|---|---|
| SCVAC | LSO 0 | image bit, per tick | 1 tick |
| DOL | LSO 1 | toggles each tick while `Dol_count` > 1 (342F-343A). Run 6000: changes 0.87/1.33/73.9 ms | 1 tick |
| EVR (EGR vacuum regulator) | LSO 2 | period/count scheme in 1/16-tick units (33E4-3413): on while Egrctf > 0 (−8 per tick), period Egrper/16 ticks | 1 tick |
| ISC (bypass air) | LSO 3 | **first-order delta-sigma, one decision per tick** (3417-342D): Ifreq −= Iscdty_hi; on borrow Ifreq += 0x80 and ISC on for that tick. Duty = Iscdty_hi/128 | 1 tick |
| SCVNT | LSO 4 | image bit, per tick | 1 tick |
| MIL / STO | LSO 5 | STO code generator 3440-352A: slots 0.5 s, fast 5 ms, hyper 2 ms; bit edges armed with HSO 0x2A within 3 ms | 1 tick; code slots 2 ms / 5 ms / 0.5 s |
| CPU-OK / LOS retrigger | LSO 6 | `xorb R2,40` before and after the kick (26FB/2703): a ~3 µs pulse each kick | each kick |
| Fuel pump | LSO 7 | image bit, per tick | 1 tick |
| PSPS input / CANP | BIDI 0 / BIDI 1 | BIDI 0 forced to 1 = input (25F4); CANP is an image bit | 1 tick |
| ShLight, AM1, AM2, Fan, Hi_fan | 0x092F bits 0-4 | from R47 bits 2-6 | 1 tick |

Measured changes (FACT, runs):
- LSO 3 (ISC): 0.89/1.93/4.98 ms (idle).
- LSO 1 (DOL): 0.95/1.80/167 ms (idle).
- No 092F or BIDI pin changes in these runs.

INFERENCE: the fastest any LSO, BIDI or 092F output can change is one tick (~1.0 ms). When ticks slip
under load it is up to ~2.2 ms.

**HSI service.**
- FACT (listing 272B-273B, 2533-25B8):
  - I_HSI_0 switches to a temporary stack at 0x72 and calls Read_hsi.
  - Read_hsi pops 0x0D, dispatches IDM, VSS, CID, BP, KNK and PIP handlers, and **loops until
    HSI_Ready = 0**.
  - Read_hsi is also called from the 1 ms ISR: between HSOQ entries (269C), after the walk (26A4)
    and after fuel updates (26BB).
- FACT (runs): pops only at 0x2553. FIFO plus holding peaks at 3 (idle) and 5 (6000) of 12, with 0
  lost. Age at pop: max 1.2 ms (idle) and 1.0-1.3 ms (2000-6000).
- HSI0 entry latency: max 1.18 ms (idle), 1.92 ms (6000). This is the HSO1 ISR in service; high
  does not nest in high.
- INFERENCE, worst case:
  - Inputs at 6000 RPM: PIP 800 edges/s, IDM 800, BP ~318, VSS ~260, so ≤ ~2.2 entries/ms with
    PIP/IDM pairs coincident.
  - Longest service gap: the longest stretch of the HSO1 ISR without a Read_hsi call, bounded by the
    whole ISR. The maximum is 2.26 ms ford.
  - That gap allows about 5-7 entries. The silicon holds 12.
  - The margin holds until the gap passes ~5 ms. That would need the tick ISR to run past one HSOQ
    entry for that long, which no run approached.

**A/D schedule.** FACT, listing 222E-2250 and 33E1, 27CA; runs.
- Read_AD (background task 5) converts channels 0-12 and 15 once per background pass.
  - Measured 51/s each at idle; 11/s at 6000 RPM, because the pass is 120 ms.
- MAF (ch6) is converted every 1 ms tick (33E1, `AD_Cmd = 6`) and on every PIP edge processed (27CA).
  - Measured 1065/s idle, 1558/s at 6000.
- Completion is polled on I/O status bit 3. AD_DONE is not in the mask; its vector is a bare `reti`.

**Watchdog.**
- FACT (listing 26EF-2703): in I_HSO_1, `if (IO_Timer_hi − Wd_time) ≥ 2 { toggle LSO6; Wd_time =
  IO_Timer_hi; incb R5; toggle LSO6 }`.
  - The test is on the timer high byte, which steps every 256 ticks (614 µs). So kicks are ≥ 257
    ticks apart and normally every ~2 ticks.
- FACT (runs): 0.66/1.41/2.88 ms (idle), 0.82/2.49/3.32 ms (6000). The only site is 2701.
- There is a second kick site in the injector code, 3151-3158 (`xorb R2,40; incb R5; incb R5; xorb
  R2,40`, commented "watchdog and LOS reset"). FACT (listing). It was seen running during cranking
  in a dyno run that never started; that log was overwritten by the rerun, so the run claim is
  withdrawn.
- FACT (runs): the worst kick gap over all A9L runs is 3.54 ms (3000 RPM).
- INFERENCE: the margin to the 9.22 ms minimum period is ≥ 2.6×. A reset needs the 1 ms tick held off
  for more than ~6 ms. A9L's kick is not gated on background progress.

### 3.2 ANY1 (4.0 Explorer/Ranger, EDIS-6, 15 MHz)

- **Tick.** FACT (listing 4970-4975, 4B93-4BA2): the ISR saves `IO_Timer` at entry to [R74+C8] and
  re-arms ch A at that value + 0x1A1. So the period is 417 ticks plus 0-2 ticks of entry jitter.
  - FACT (runs): idle 960/s, 1006/1721 µs.
- **Ports.** FACT, 4BA2-4BB8: LSO = R46, BIDI = R47 (bits 2 and 4 cleared), 0x092F = R47 >> 2, once
  per tick.
- **Software PWM on HSO pins.** FACT, 4AC0-4B3A. The tick also drives HSO channels as "now + 3
  ticks" commands:
  - HSO9 = R47 bit 7, a timed duty computed at 4A89-4AB9.
  - HSO2 toggles on a DOL-style counter (Rbe, `xorb Re4,10`).
  - FACT (run 4000): HSO2 changes 0.99/1.29/2.83 ms; HSO9 every tick.
  - HSO8 runs at 6.25 ms (160 Hz) set and clear, from 485C.
- **Queue.** FACT, 4BBD-4C13 and 484E.
  - Every second tick (`xorb R29,4`), six descriptor pointers at 0x4744-0x4750 are scanned. Each
    descriptor holds a 24-bit due time at +2/+4. Due within 0x683 ticks (4.00 ms) means the
    descriptor's routine is called.
  - Send_HSO (485C) also compares with 0x683 before writing the CAM.
  - FACT (runs): lead ≤ 1669 ticks; CAM max 6 (idle), 8 (5000 RPM).
- **HSI.** HSI0 ISR 48CD → Read_hsi (pop at 48FF). FACT (runs): max occupancy 3-4, age ≤ 1.02 ms, no
  loss up to 6000 RPM.
- **A/D.** FACT, runs and listing:
  - Background: channels 1-4, 7-12, 15 (46F8). Channels 0 and 5 are not converted, as in
    `edis-native` README §2.
  - MAF ch6: every tick (`ldb R4,6` at 497C) and every PIP edge (531C).
- **Watchdog.** FACT: `incb R5` at 4C8A, the A9L form, on the scan-alternate tick. Runs: 1.96/2.01/2.74
  ms (idle), max 3.40 ms (5000).
- **Load.** FACT (sweep): ISR load (ford) 35 % at idle, 63 % at 5000. Pass 21.3 ms (idle emu) → 32.0
  ms (5000).
  - At 6000 RPM ANY1 sends no injector pulses (ch6/ch7 silent; RPM word 0xA6 = 5992): FACT. That it
    is a fuel cut is INFERENCE. So 5000 RPM is its load point.
- **DCL.** FACT (`sw-ANY1_idle_dcl`): after Echo Module ID and Go CART (19200) with PID streaming,
  EXT_INT runs every 11.25 ms (FLR 7: 9 × 24 / 19200). ISR 401/482 µs median, 701/834 µs max.
  - The base-level and DI figures of the three DCL runs are not valid. The handshake ran outside the
    instrumented loop and left the ISR tracker one level deep, except in X1L.

### 3.3 X1L (1991 Ranger 3.0, TFI, 15 MHz)

Same family as ANY1.

- **Tick:** 3F29, R50 + 0x1A1.
- **Ports:** 3F3B/3F41/3F47, per tick.
- **Queue:** six slots 0x3B0C-0x3B18 every 2nd tick; horizon 0x683 at 3F88 and 3C1D.
- **HSI:** pop at 3CCE.
- **Watchdog:** 400F, every 2nd tick.
- **HSO PWM:** HSO2 and HSO9 per tick, like ANY1. HSO8 gets "set" commands only, every 6.25 ms.

All FACT (listing; runs `sw-X1L_*`).

Measured:
- Idle pass 14.6 ms emu (T_est 19.0). At 6000 RPM 26.1 ms (T_est 38.0).
- ISR load (ford) 35 % idle, 61 % at 6000.
- HSI ≤ 4 entries, age ≤ 1.1 ms.
- Kicks ≤ 3.14 ms.
- DCL (FACT, `sw-X1L_idle_dcl`): 19200 baud, frames every 11.25 ms (FLR 7). EXT_INT 397/476 µs median
  and 825/968 µs max, 5.2 % load.
  - 0x0900-0x090D, TCR, FLR and CCR are rewritten every frame (419B, 4278, 41EC, 41E2, 41DD).
  - During the FLR 2 handshake phase frames are 5.00 ms (`research/06-diagnostics/dcl-research/runs/carthost-X1L.txt`).

### 3.4 ZA0 (CBAZA, 1994-95 Mustang/Cobra V8, 15 MHz, 81C65/DUCE)

- **Dispatcher.** FACT, 2212-224B.
  - Before every task it checks two flags and calls "between-task" routines: Rb5.6 → AB5D and
    C4C0; R49.6 → AB5D and B5CF.
  - It writes 0xFF to [R74+44] before every task (2235-2238). This feeds the watchdog gate below.
- **Lists.** At idle without load inputs the passes mix list A and list C (§0.3), so the idle figures
  (9.0/10.3/26.9 ms) are not normal running. With load inputs at 2000-6000 RPM only list A runs, and
  B_ford is 22.6-23.4 ms per pass (FACT, runs). How much the between-task routines add was not
  measured.
- **Tick:** 5622 (R50 + 0x1A1).
- **Ports.** LSO and BIDI at 5634/5637 per tick.
- **DUCE outputs.**
  - DCO3 (0x094E/F) is written every tick at 555E, 0x0000 or 0xFFFF from R47.5, when calibration
    byte [Rf6+43] = 0 (5549-555E). FACT (listing; run: 7817 writes in 8 s at idle).
  - DCO0-DCO7 (0x0940-0x095D) are written by background tasks (D339, D3A0) every 9-26 ms.
  - FACT (runs; register names from HWREF Table 17-2 via the dcl-research tool).
- **Queue.** Ten slots at 0x53FC-0x5410 every 2nd tick, horizon **0x9C4 = 6.00 ms**.
  - Send_HSO at 52C8-5339. A late event goes out at now + 9 ticks.
  - When the CAM is full (I/O status b0) the event is counted in [R76+E1] and queued.
  - FACT (listing).
- **HSI:** pop at 53BB (HSI0 ISR 5387).
- **A/D:** ch6 every tick (5460) and every PIP edge (5E87); ch7 ~131/s; the rest once per pass.
- **Watchdog gate** (FACT, 56F5-5716). Each kick opportunity decrements [R74+44]. At zero it skips the
  kick, sets [R7E+93].7 and stores the current task index (RE3) in [R7E+94].
  - The dispatcher reloads [R74+44] to 0xFF before every task.
  - So the kick stops when no background task has been dispatched for 255 opportunities, about 0.5 s
    at one per 2 ms. The watchdog then resets within 9.2-9.8 ms.
  - INFERENCE: this is a "background alive" check, with the stuck task's index kept for diagnosis.
- **Watchdog** (FACT, 5718-5782), every second tick when the gate passes:
  - `incb R5`;
  - writes HLOS keys 0xED/0xCB to 0x0962/0x096E;
  - writes the **HLOS count word 0x15B3** to 0x0961 (an odd-address word store, `stw R56,[R54+21]`
    with R54 = 0x0940);
  - repeats the keys, writes VFS1 (0x0963), DCO defaults, and DUCE-control 0x41 (0x096A).
  - 0x15B3 = 5555 × 18 = 99,990 DUCE states.
  - INFERENCE: if the DUCE crystal is the CPU's 15 MHz, that is 20.0 ms. DZA1's value (below) gives
    20.0 ms at 18 MHz, which supports the same-crystal reading.
  - UNKNOWN: the DUCE EOSC crystal on these boards. A board schematic or a scope on the DUCE crystal
    would settle it.
- **Load** (FACT, sweep):
  - ISR load (ford) 28 % idle, 79 % at 5000, 83 % at 6000.
  - Pass 59.5 ms emu at 5000 (T_est 105); 70.1 ms at 6000 (T_est 140).
  - HSI ≤ 5 entries, age ≤ 1.5 ms. Kicks ≤ 4.09 ms at 6000.
- **DCL** (FACT, `sw-ZA0_idle_dcl`): 9600 baud, frames every 22.5 ms (FLR 7). EXT_INT 400/480 µs
  median, 793/923 µs max.

### 3.5 DZA1 (CZAJL, Lincoln Mk VIII, EDIS-8, **18 MHz**)

- **Tick:** 4F94, `ad3w Re,R50,1f4`: 500 ticks × 2.0 µs = 1.000 ms.
- **Ports:** 4FA6/4FA9, per tick.
- **DUCE:** DCO3 (0x094E/F) is written 0x0000 or 0xFFFF from R47.5 (4F37-4F50), only while the
  DOL-style counter Rca is above 1, toggling R47.5 at each write. FACT (listing). Run: 544 writes in
  8 s at idle, 1003/1006/46802 µs apart. So it changes at most once per tick.
- **Queue:** ten slots 0x4DEC-0x4E00 every 2nd tick, horizon **0xBB8 = 3000 ticks = 6.00 ms**
  (4FE8, 4CD9).
- **Watchdog:** `incb R5` at 5091, then HLOS keys and **count 0x1A0A** (6666 × 18 = 119,988 DUCE
  states, 20.0 ms at 18 MHz). Gated like ZA0's: RC9 is decremented per opportunity (5071-508F) and
  reloaded to 0xFF by the dispatcher (220D-2210).

All FACT (listing).

Measured at idle and the stable sweep points (FACT, runs):

| Point | Pass (emu) | T_est | ISR load (ford) |
|---|---|---|---|
| idle | 22.7 ms | 28.2 | 21 % |
| 2000 | 28.0 | 36.5 | – |
| 4000 | 36.4 | 51.8 | – |
| 5000 | 43.4 | 67.0 | 66 % |

- At idle the HSO1 ISR is short (111/132 µs median). The HSI0 ISR is long: 536/607 µs median, 1023
  µs max.

**Two unstable points.** FACT (runs `sweep/sw-DZA1_3000.txt`, `sw-DZA1_3000_trap.txt`,
`sw-DZA1_load6000.txt`, `sw-DZA1_6000_trap.txt`):

- **3000 RPM: 19 watchdog resets in 4 s.**
  - Before each reset: HSI0 ISRs up to 8.7 ms, the 1 ms tick down to 139/s, CAM full (12), and the
    FIFO full (12) with 53 events lost.
  - The trap shows a reset in the middle of background code (6CB1 → 2000).
  - At 18 MHz the watchdog minimum is 7.68 ms.
  - The gate branch (5080) was never taken (trap run `sw-DZA1_3000_gate.txt`, 0 hits). The kicks at
    5091 stopped because the 1 ms ticks did: 277 kicks in 4 s, gaps up to 137 ms, while HSO1 entries
    had gaps up to 136 ms. FACT (run). So the resets come from tick starvation by long HSI0 ISRs, not
    from the background gate.
- **6000 RPM: one deliberate re-initialisation**, at 2444 → `jump 48d5` (di; SP = 0x74E; call 3B78;
  call 2032 Reset_All).
  - Condition: R2A.6, Ree.7 and Re1.7. INFERENCE: a self-test/no-start exit, like A9L's "EEC reset".
  - After it the ISR mix is starved: 2.1 % base level, tick 401/s.

INFERENCE: both are reactions to the synthetic stimulus. The likely causes are no CID and a high
constant MAF at fixed RPM, possibly the multi-spark window (flag 0xE886 = 1,
`research/05-hardware-io/edis-native/README.md` §2). They do not happen at 2000, 4000 or 5000 RPM.
UNKNOWN whether a real DZA1 module shows them; a run with a proper EDIS-8 plant (phase E4) would
settle it.

**DCL.** Not run here. DZA1 starts in CART mode at 2400 (`dcl-by-strategy.md`). The emulator's CART
is clocked from the CPU state count at a fixed 5 M states/s, so its baud is 1.2× wrong for an 18 MHz
image (INFERENCE, `cart.rs`/`dcl.rs` use `STATES_PER_SECOND`). By the formula, a 2400-baud frame with
FLR n takes (2 + n) × 10 ms (INFERENCE).

### 3.6 DC (LUX0 family, 1987-88 Mustang 5.0 SD per Moates for LUX0, **12 MHz**)

- **Tick.** FACT, listing 2611: `ad3w Re,R6,[R0+33A]`. RAM 0x033A comes from the timer-constant block
  copied at 21EA-2206 from 0x220A (12 MHz, chosen when [Rf0+13] = 0) or 0x2234 (15 MHz).
  - Read from the ROM (FACT, image bytes):

    | RAM word | Meaning | 12 MHz set | 15 MHz set |
    |---|---|---|---|
    | [0x33A] | tick | 0x014D = 333 × 3.0 µs = 0.999 ms | 0x01A1 |
    | [0x324] | queue horizon | 0x036B = 875 × 3.0 µs = 2.625 ms | 0x0446 (A9L's) |
    | [0x332] | bypass threshold | 0x21 = 99 µs | 0x2A |
    | [0x340] | 5 ms software interrupt | 0x0683 = 5.0 ms | 0x0823 |

- **Queue.** A9L-form linked list at 0x286 (2652-26E6), every tick.
- **Ports:** LSO/BIDI/092F at 2658/265B/2661 per tick.
- **HSI:** pop at 25E5.
- **Watchdog:** 2765, A9L form; kick gaps 0.80/1.89/2.77 ms idle.
- **A/D.**
  - MAF ch6 only once per background pass (47/s).
  - **ch12 converted on every PIP edge** (93/s at 700 RPM). INFERENCE: the speed-density MAP input.
- **Load** (FACT, sweep):
  - ISR load (ford) 35 % idle, 81 % at 5000, 93 % at 6000.
  - Pass 49.2 ms emu at 5000 (T_est 92). At 6000 the injectors only get "set" commands (36 in 8 s):
    FACT. That it is a cut is INFERENCE.
- **DCL.** Not run. FACT (`cart-register-map.md` §10): a broadcast design at 2400 baud with FLR 8,
  disabled by calibration byte 0x95C6 = 0. INFERENCE: (2 + 8) × 24 / 2400 = 100 ms per frame when
  enabled.

### 3.7 ANTI (GHAJ0, Escort RS Cosworth, EDIS-4, 15 MHz)

**A different interrupt design.** FACT, listing 571D-5826, 5616-5625 and 582B-594D.

- The HSO1 ISR does only the time-critical part (~37 µs):
  - LSO/BIDI copy;
  - drift-free re-arm `R62 += 0x1A1` (so the tick is 999-1003 µs, the most regular of all seven);
  - a few counters.
- It then pushes 582B, sets R64.7 ("deferred busy"), writes **INT_Mask = 0x20** (HSO1 only), executes
  `ei; reti`.
- So the long 1 ms work (582B-594D) runs **at base level, out of service, with only HSO1
  enabled**:
  - A new tick may pre-empt it.
  - If it is still running when the next tick comes, R64.6 makes it loop again (592F).
  - It restores the normal mask at 5939 and returns with `popp; ret`.
- The HSI0 ISR hands over to the same level: it enters the deferred level and runs Read_hsi (5620).

Measured (FACT, runs; `--defmask 20`):

| Point | Hardware ISR load | Deferred level | Deferred 1 ms span 582B → 594D (emu/ford, med; p99; max) |
|---|---|---|---|
| idle | ~4 % | 15.4 % | 115/139 µs; 264/316; 1144/1342 |
| 4500 | ~4 % | 35.2 % | 147/177 µs; ~1316/1543; 1524/1781 |
| 6000 | ~4 % | 41.7 % | 147/177 µs; 1336/1568; 1558/1826 |

- INFERENCE: the latency of the 1 ms tick is set by the short ISR (≤ 57 µs). PIP processing waits
  for the deferred work, up to ~1.6 ms.
- **Queue.** Ten slots 0x5602-0x5616, every 2nd tick (R65 bit 0), horizon 0x683 = 4.00 ms (58C8 and
  556A). FACT.
- **Watchdog.** Two sites. FACT (listing):
  - `incb R5` at 56B7 with the HLOS keys and count **0x15B3** (56B9-56E3), every 2nd tick. It is gated
    like ZA0's: `djnz Rec` at 569E skips the kick at zero and logs [R74+85].7 and R95. The dispatcher
    reloads REC to 0xFF before every task (2156-2159).
  - `clrb R5` at 563F, inside Read_hsi whenever an enabled HSI line changed. It is not gated.
  - INFERENCE: with HSI traffic present, a stalled background does not stop the 8061 watchdog on
    ANTI. Only the HLOS count, written behind the gate, then runs out.
  - FACT (runs): kick gaps 0.04/1.10/3.90 ms.
- **DUCE.** FACT (listing 584F-586B; run).
  - DCO3 (0x094E/F) is written 0x0000 or 0xFFFF at 5863 (deferred level) only while counter Rbc is
    above 1. R47.5 is toggled each time, the same DOL-style toggle as DZA1. Run: 400 writes in 8 s at
    idle.
  - DCO0-7 are written from the background (BC19, BC80) every 8-26 ms.
- **HSI2 (BP).** Must toggle or ANTI does not fuel (`research/05-hardware-io/edis-native/README.md`
  §1.9). Kept at 159 Hz in every run.
- **A/D.**
  - MAF ch6 on every PIP edge (60/s at 900 RPM), not per tick.
  - Channels 1-4, 7-12, 15 once per pass. Channels 0 and 5 are not converted.
- **Pass.** 9.7 ms emu at idle, but that is an A/C mix (§0.3). List A: 28.0 ms at 2000 RPM (T_est
  33.5), 37.6 ms at 6000 (T_est 45). The pass includes the deferred work.
- **Tick timing.** HSO1 ISR entries are 948/1001/1054 µs apart. The tick time tags themselves are
  999-1003 µs apart, because the re-arm adds 0x1A1 to the previous tag.
- **DCL.** Not run. 9600 group (`dcl-by-strategy.md`). INFERENCE: 22.5 ms frames at FLR 7.

### 3.8 P3M (8065, 56 KB)

- **FACT** (run `runs/sw-P3M_eec-run_2s.txt`, `eec-run --seconds 2`): the core runs it but takes
  **no interrupts** (8065 interrupts are not modelled). It also takes 39 watchdog resets in 2 s; the
  only kick seen is in the RAM-clear loop (`incb R5` at 8:2084).
  - So none of the measured quantities exist for P3M.
- **FACT** (byte search): P3M contains none of the 8061 tick immediates (0x1A1, 0x1F4, 0x0D0 with
  ad2w/ad3w) and no A9L-form dispatcher.
- **FACT** (`research/02-processors/8065/tables.md` §4-5): the 8065 has a different HSO system: a
  30-slot CAM, per-pin HSO interrupts with their own vectors, a different SFR map.
- **CONFLICT:** SM §2 ("Internal bus structure, RALU, watchdog timer, pause and reset", p. 2-10)
  says "the 8065 watchdog timer
  operation is inhibited following a reset until written". The emulator resets P3M by the watchdog
  anyway. The reset count is therefore not evidence about P3M.
- **Not done in this pass.** These items are ROM-decidable, so not UNKNOWN by the owner's rule:
  P3M's tick, queue, port rates, A/D and watchdog.
  - What is needed: an 8065-aware listing of its HSO interrupt handlers (vectors 0x2010-0x205F) and
    the HSO time/command SFR addresses from HWREF Table 6-5 (still OCR-garbled in our notes).
  - Or the 8065 interrupt and HSO model in the core (README milestone M8).

---

## 4. Background pass against RPM (all, `runs/pass-summary.txt`)

FACT for the emu columns. INFERENCE for T_est.

| Run | Emu wall (ms) min / med / max | B_ford (ms) | L_ford (%) | T_est (ms) |
|---|---|---|---|---|
| A9L idle | 19.3 / 20.7 / 22.4 | 15.6 | 42.8 | 27.2 |
| A9L 2000 | 26.1 / 27.9 / 29.0 | 15.6 | 61.0 | 40.1 |
| A9L 3000 | 32.4 / 34.8 / 37.1 | 15.6 | 71.6 | 54.9 |
| A9L 4000 | 42.0 / 44.1 / 45.1 | 15.6 | 80.7 | 80.7 |
| A9L 5000 | 51.6 / 53.8 / 56.2 | 15.3 | 87.2 | 119.9 |
| A9L 6000 WOT | 115.1 / 120.2 / 132.4 | 15.5 | 102.7 | – |
| ANY1 idle / 2000 / 3000 / 4000 / 5000 | med 21.3 / 24.4 / 25.8 / 28.0 / 32.0 | 17.6-17.9 | 35 → 63 | 27.4 / 32.5 / 35.1 / 39.4 / 47.1 |
| X1L idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 14.6 / 20.5 / 21.6 / 23.4 / 24.7 / 26.1 | 12.4-15.0 | 35 → 61 | 19.0 / 27.5 / 29.3 / 32.6 / 35.4 / 38.0 |
| ZA0 idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 10.3 / 32.1 / 38.9 / 48.5 / 59.5 / 70.1 | 9.2; then 22.6-23.4 | 28 → 83 | 12.9 / 43.3 / 54.9 / 76.0 / 105 / 140 |
| DZA1 idle / 2000 / 4000 / 5000 | med 22.7 / 28.0 / 36.4 / 43.4 | 22.4-23.4 | 21 → 66 | 28.2 / 36.5 / 51.8 / 67.0 |
| DC idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 21.4 / 28.4 / 35.1 / 48.9 / 49.2 / 76.3 | 17.7-17.9 | 35 → 93 | 27.3 / 38.8 / 52.4 / 87.3 / 92.0 / 245 |
| ANTI idle / 2000 / 3000 / 4000 / 5000 / 6000 | med 9.7 / 28.0 / 30.1 / 32.0 / 34.7 / 37.6 | 11.1 → 43.0 (includes deferred work) | ~4 | 11.5 / 33.5 / 36.1 / 38.3 / 41.6 / 45.0 |

- ZA0 and ANTI idle rows mix list A and list C passes (§0.3). Their list-A figures start at 2000 RPM.
  FACT (runs `runs/lists/`).
- X1L ran list A at idle and at 4000 RPM (FACT), yet B_ford differs (12.4 against ~15 ms). INFERENCE:
  the load inputs (MAF, TP high) take longer branches inside the same tasks.
- Across the A9L family the background work is fixed per pass. The pass time is set by the share of
  the CPU the interrupts leave, and that share falls steeply with RPM. FACT (B_ford constant across
  the sweep); INFERENCE in general.

---

## 5. UNKNOWN and CONFLICT

1. **HSI0/HSI1 interrupt edge.**
   - FACT: HWREF Table 5-6 (p. 5-37/5-38) says the HSI0 interrupt "is generated when a transition, in
     either direction, occurs on the HSI0 pin". SM Table 5-5 / p. 5-27 says the same.
   - HWREF §5-3.11.1 (p. 5-39) says the controller's transition detector "detects the rising-edge of
     an interrupt input signal". INFERENCE: this is the internal request line, not the pin, so there
     is no real conflict.
   - The emulator interrupts on both edges, which matches Table 5-6.
   - Effect here: the HSI0 rate halves with rising-only, but the work and the CPU load do not change,
     because Read_hsi drains every FIFO entry (FACT, A9L rising vs both-edge runs).
   - A scope on a module (PIP and an LSO-toggle marker) would confirm it.
2. **Instruction timing.**
   - The emulator's `base_states` disagrees with SM ch. 3. FACT: no taken-branch, external-operand or
     external-stack terms, flat shifts.
   - Ford-recounted figures are INFERENCE until a hardware measurement is made. One example: the A9L
     background-pass rate measured from a J3 capture or from an LSO6 kick train against RPM.
   - The 21/23-state interrupt entry was not re-read from the pocket-guide scan.
3. **A9L at 6000 RPM WOT: ISR load ≥ 100 % (ford).** INFERENCE (§3.1). It depends on items 1-2 and
   on the plant's HSI traffic. Settled the same way as item 2.
4. **DZA1 instability at 3000 and 6000 RPM.** UNKNOWN whether it is real or a stimulus artefact
   (§3.5). Settled by a run with an EDIS-8 plant that has CID and RPM-consistent sensors.
5. **DUCE crystal.** UNKNOWN. It sets the HLOS timeout in ms (99,990 or 119,988 DUCE states → 20 ms if
   it equals the CPU crystal). A board schematic would settle it.
6. **CART at 18 MHz.** The emulator's CART baud is off by 1.2× for DZA1 (INFERENCE, `STATES_PER_SECOND`
   in `cart.rs`/`dcl.rs`). The DZA1 DCL frame time was not measured.
7. **P3M.** Not measured (§3.8). The items are ROM-decidable; the work needed is listed there.
8. **8065 watchdog after reset.** CONFLICT between SM ("inhibited until written") and the emulator's
   resets on P3M (§3.8).
9. **ANY1 / X1L HSO8.** The output's function is UNKNOWN. HSO8 gets "set"-only commands on X1L and
   set/clear at 160 Hz on ANY1. The commands and rates are FACT; reading the descriptor's routine at
   the 485C / 3C2B call sites would settle it.
10. **Output names outside A9L.** LSO, BIDI and DUCE bits are named only for A9L (from its listing
    header). For the others they are given by bit and writer PC. Their pin functions need each
    strategy's connector map. The change rate (≤ once per 1 ms tick for LSO, BIDI, 092F and DCO3) is
    FACT from the write sites.
