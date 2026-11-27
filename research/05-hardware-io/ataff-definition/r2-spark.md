# RUTH (ATAFF) R2, group B: spark roles, knock, the multi-spark band and the rev and fuel cuts

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at 8fcb448 (RUTH full build R2,
`emulator/docs/plans/ruth-full-build.md`). Labels: **FACT** = code bytes at an address, or a run;
**INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = hardware only, bounded by the code.
Addresses are `bank:addr`; image `research/09-calibrations/ATAFF/roms/RUTH.bin`.

Tools:
- Listings: `eec-dis` through `tools/ruth_sd.py`, which steps over inline arguments (the lookups'
  4 bytes, printed resolved; the 2 bytes of 8:7A23, 8:7A88 and 8:7C08; the 7 bytes of 0:43CB; the
  copy stubs' count). `python3 -I tools/ruth_sd.py <eec-dis> RUTH.bin <bank> 2000 ff00`.
- Runs: `probes/probe_ruth.rs`, a session on the engine plant that prints RAM, code-address hit
  counts and the lookups the cursor recorded. Copy it to `emulator/tests/` and run
  `cargo test --test probe_ruth -- --nocapture`; each run below gives its variables.
- Short index offsets of 0x80 and above are negative: `[Re2+BE]` is 0x123E, `[Rea+B2]` is 0x1632.

Two of the runs are **experiments** in the sense of AGENTS.md simulation rule 5. Neither is a fix or
a test's method, and nothing they change is committed:
- Run 2 raises the plant's crank-signal ceiling `plant.max_rpm` in memory from 6400 to 7600.
- Run 7 pokes the calibration byte 1:3F04 from 00 to 01.

The 39 group-B entries of `research/09-calibrations/ATAFF/ledger.toml` were edited in place (name,
note, src, units where the code decides them). Nothing else in the ledger was touched.

## Summary

1. **RUTH has two speed limits, and neither is a plain 7000 rpm cut.**
   - Stage 1 is a torque limit from 6790 rpm. Function 1:6E34 drops the allowed torque ratio from
     1.0 at 6790 rpm to 0.57 at 6800 and 0.42 from 6900. The torque controller meets it by cutting
     cylinders (three of six in the run, sometimes two), retarding the spark and leaning the
     cylinders still fuelled. This is the half-fuel stage (FACT, code and run 2).
   - Stage 2 is the hard cut. Every injector is cut while the last two PIP periods are both shorter
     than the word 0x07FC = 535 ticks, which is 15,000,000 / 7000 / 4 (FACT, code and run 2).
   - The unit of 1:6450 and 1:6452 is rpm (FACT, run 2): the cut fired at a plant speed of 7079 rpm
     and not at 6980.
   - 1:6450 and 1:6452 are not a hysteresis pair. A state flag (R73 bit 4) picks one or the other.
     They are equal in RUTH, so the hard cut has no hysteresis beyond its two-period test.
2. **The plant never lets RUTH reach either limit today.** `plant.max_rpm` = 6400 in the engine file
   (labelled a stand-in) clamps the crank signal, so free revving stops at exactly 6400 rpm with all
   six cylinders fuelled (FACT, run 1). R4 must raise it above 7100.
3. **Knock control is switched off in RUTH's calibration, three ways** (FACT, bytes and runs 3, 7):
   the switch 1:3F04 = 00; both retard-limit tables and the advance-limit table are all 0; the
   sensor test needs more than 8191 rpm. The lookups still run on every pass of task 64. The knock
   input is **HSI 1** (digital, timed against PIP), with HSO 9 as a PIP-timed gate pulse, and the
   sensor level for P0325/P0326 is read on the expander's converter, code 06.
4. **The 1:4D32 block (tasks 59, 70, 71, 73: twelve entries) is variable cam timing** (INFERENCE):
   with the switch on, HSI 6 edges are timed against PIP into a cam phase word. 1:4D32 = 00, so
   none of it runs (FACT).
5. **The start-up option bits come from the VID block.** 0x03AC bit 5 is set by the VID byte 9:FF96
   = 'A' (octane adjust, INFERENCE); bit 4 by the fuel-octane letter at 9:FF97 giving 91 against
   the default 95. RUTH's VID reads '0' and 'R', so both alternates are off (FACT, bytes and run 3).
6. **The timers have units now.** The list at 1:8394 gives each RAM timer its base (1/1024 s,
   1/8 s or 1 s), direction and gating flag. 0x17DE is seconds since the start (run 4: 225 at
   225.7 s). 0x17A2 is seconds at idle, and its spark cap pulls the idle spark from 52 to 13
   degrees over 94 s (FACT, run 4).
7. **The multi-spark band is 550 and 1250 rpm with hysteresis** (FACT, run 6). The plant's stage
   stops reading the +2048 us words at its own 1200 rpm: at 1220 and 1240 rpm it rejected every
   SAW and fell back to 10 degrees. `[plant.ignition] msd_max_rpm` must be 1250.
8. **Function 1:32B0 is the injector offset against battery voltage** and fits the generic role
   `injectors.dead_time`. Declaring the role today breaks the idle test, because the engine file's
   injector flow was fitted without a dead time. It is proposed, not declared (section 8).
9. Entries: 16 FACT, 23 INFERENCE, 0 wholly UNKNOWN. Five sub-items are UNKNOWN and bounded
   (section 10).

## Runs

| Run | Variables (besides `PROBE_WATCH`) | What it showed |
|---|---|---|
| 1 | `PROBE_STEPS="ambient 20;warmup 1;engine-temp 88;start;wait 15@2@1\|throttle 100@70@0.1\|throttle 0@10@0.2"` | Free revving stops at 6400 rpm (the plant's ceiling), source 0, six injectors, no cut: 0:3AF1 hit 0 times in 2475 injector events |
| 2 | Run 1's routine with `PROBE_MAX_RPM=7600` (experiment), rows 0.025 s apart | Both limits act: section 1 |
| 3 | `...start;wait 15@1@1\|hold 3000;throttle 60;wait 5@2@1`, `PROBE_PCS=8:e0dc,8:e196,8:e315,0:2c73,0:8d36,8:5fb9,8:609e` | Task 64 ran 39 times; 0:2C73, 0:8D36 and 8:5FB9 never; flags R72 = 0xE1, 0x03AC = 0xC0, Raf = 0 |
| 4 | `...start;wait 5@22@10` | 225 s warm idle: the timers and the idle spark cap, section 4 |
| 5 | `PROBE_MAX_RPM=7600`, `...\|gear 1;throttle 100 over 1;wait 2@40@0.1\|throttle 0;wait 1;throttle 100@15@0.1\|...` | Tip-in ramp, source 5; no vehicle speed reaches the module |
| 6 | holds at 1000, 1150, 1220, 1240, 1260, 1400, 1220, 800, 600, 540 and 1000 rpm, `PROBE_IGN=saw_us,decoded_adv,fired_adv,msd,rejects,los` | The multi-spark band, section 2.2 |
| 7 | Run 3 with `PROBE_POKE=3f04=01` (experiment) | The knock gate opens and still does nothing, section 5.4 |

R77 (0x0176) is rpm x 4 (FACT, runs 1 and 2): 3101 at a plant speed of 775 rpm, 25597 at 6400,
27829 near 6960.

## 1. The rev and fuel cuts

### 1.1 The gate at each injector event (0:3AA3-0:3B46, FACT)

Each time an injector is due, the routine decides whether to fuel it:

| Address | What it does |
|---|---|
| 0:3AA8-3AB2 | The history word 0x0790 is shifted left one place |
| 0:3AB7 | R82 bit 6, the cut flag, is cleared |
| 0:3ABA | If 1:25F0 is not 00 the whole test is skipped. It is 00 |
| 0:3AC0-3AC8 | The word 0x0780 is shifted right by the cylinder's index. Bit 0 set: cut. This is the cylinder-cut mask of the torque controller |
| 0:3ACB-3AE3 | With Rce = 0: if the PIP period R67 is below 0x07FC, and the period before it (0x1632, stored at 0:28FF) is below 0x07FC too: cut |
| 0:3AE5-3AEF | The PATS gate (R60 bits 2 and 3 with 1:2067) |
| 0:3AF1 | R82 bit 6 is set |
| 0:3B05-3B37 | With R82 bit 6 the injector gets a close command at timer + 4 instead of a pulse, and bit 0 of 0x0790 is set |

### 1.2 The hard cut speed (9:24B3-9:24F6, FACT)

- 9:24B4-24DC picks the period numerator by 1:482A. For 0x00C0, six cylinders, it is the pair
  1:858E/1:8590 = 0x00E4E1C0 = 15,000,000.
- 9:24E0-24E7: the divisor is 1:6450 while R73 bit 4 is set, else 1:6452. Both are 0x1B58 = 7000.
- 9:24EB-24F6: 0x07FC = (15,000,000 / 7000) >> 2 = 535 ticks.
- A PIP period is 60 / (3 x rpm) seconds, and a tick is 16/3 us on the 18 MHz clock table, so the
  period is 3,750,000 / rpm ticks and the divisor is rpm. Run 2 confirms it without the clock
  argument: 0x07FC read 535, R67 read 538 at a plant speed of 6980 rpm (no cut) and 530 at 7079 rpm,
  where R82 bit 6 was set.
- R73 bit 4 is set and cleared at 9:6670-9:6678 by the routine 9:65FD, from the transmission-type
  byte 1:36F4, the idle mode 0x0286, the net torque 0x0776 against 1:521C, a load window and two
  switch bits. It read clear at idle and set from the first throttle opening on (runs 1 to 5).
  INFERENCE: an in-gear or driving flag. The pair is one cut speed per state, not on and off speeds.

### 1.3 The torque limit on engine speed (9:24FB-9:252B, FACT)

- Function 1:6E34 of R77: 128 up to 27160 (6790 rpm), 73 at 27200 (6800 rpm), 54 from 27600
  (6900 rpm). The byte is a torque ratio, 128 = 1.0.
- 0x076E = ratio x indicated torque 0x07A8 / 128 - losses 0x079E.
- 9:2A17-9:2AC1 keeps the lowest of the limits in 0x076A and its source in 0x079A. Source 4 is
  0x076E (section 7.2).

### 1.4 How the torque controller meets a limit (9:2AC8-9:3074, FACT)

- 9:2AC8: with a source set and 1:640E = 01, the requested ratio 0x0793 = (limit + losses) /
  indicated torque.
- 9:2D27-9:2D73: the lowest ratio spark alone may give is 0x079C, from function 1:6CA0 of the source.
  A request below it sets 0x07B9 bit 6, cylinder cut.
- 9:2DBE-9:2E5C: the share of injectors 0x0792 and their count 0x0782, rounded up. The count is
  recomputed only when the request is more than 1:6410 = 7 above the value it was last computed
  for, or at or below that value less 1:6411 = 0.
- 9:2C0B-9:2C88: the rest goes to a lean limit 0x0778 (function 1:6C78, capped by table 1:3E8A)
  and to the spark ratio 0x079B, which 8:661F turns into the spark term [Rd2+26].
- 9:2F4E-9:3000: the count 0x0782 picks a mask from the pattern words at 1:6438 + 2 x count:
  0 on = 0x3F, 1 = 0x1F, 2 = 0x1B, 3 = 0x07, 4 = 0x09, 5 = 0x01, 6 = 0x00. The mask is rotated one
  place (9:3075) each time the count 0x077A (kept by the PIP handler, 0:2970) reaches
  1:6434 x cylinders / 4 = 216, above 1:6436 = 2000 rpm or with 0x13CA bit 7 set. The result, with the per-cylinder cuts 0x077C, is 0x0780.

### 1.5 Run 2: RUTH free to the limit (experiment: plant ceiling 7600)

| Time | Plant rpm | Source 0x079A | Request 0x0793 | Injectors 0x0782 | Mask 0x0780 | Spark ratio 0x079B | R82 |
|---|---|---|---|---|---|---|---|
| 18.130 | 6980 | 0 | 128 | 6 | 0x00 | 128 | 0x20 |
| 18.155 | 7079 | 4 | 53 | 3 | 0x38 | 108 | 0x60 |
| 18.180 | 7086 | 4 | 53 | 3 | 0x38 | 108 | 0x60 |
| 18.355 | 6873 | 4 | 58 | 3 | 0x38 | 118 | 0x60 |
| 18.930 | 6885 | 4 | 56 | 3 | 0x31 | 114 | 0x60 |
| 19.105 | 6799 | 4 | 71 | 4 | 0x12 | 109 | 0x60 |
| 19.305 | 6766 | 0 | 128 | 6 | 0x00 | 128 | 0x20 |
| 19.505 | 6937 | 4 | 53 | 3 | 0x07 | 108 | 0x60 |

- The engine settled between 6790 and 6910 rpm, mostly on three cylinders. The mask moved
  0x38, 0x31, 0x12, 0x07, 0x0E as it rotated.
- The second compare of the hard cut (0:3ADA) was reached 26 times in 1394 injector events, on the
  first overshoot to 7086 rpm and again at 7053 rpm. The cut branch 0:3AF1 was taken 375 times in
  all, the rest by the mask.
- The spark term [Rd2+26] fell from 57.5 to 15.4 degrees (7360 to 1966 in 1/128 degree), and the
  commanded advance 0x121E from 127 to 61 counts.
- Function 1:6C78 was read 15 times, last input 114: the lean limit was in use.
- The plant's lambda column read 2.2 to 2.8 in this state. It is the mean over six cylinders with
  three unfuelled, not a mixture.

### 1.6 What the documents say

The workshop manual's speed limit is 6925 rpm (engine file, S-WM97). Stage 1 holds the engine
between 6790 and 6910 rpm free in neutral, which agrees with it. The 7000 rpm figure is the
backstop.

## 2. The final spark, its limits and the multi-spark band

### 2.1 Selection and clips (FACT, `trace-3.md` section 0 and `ATAFF-v5r.md` section 2.2, re-read)

- 8:6183-61A9: the lowest of the borderline sum [Rd2+14], the torque term [Rd2+26] and the base
  sum [Rd2+10], plus [Rd2+24], capped at [Rd2+1C] (8:61AD-61C5).
- 0:2F56-0:3048: the commanded word 0x121E = R81 + the adders 0x110F and 0x1110, capped at the
  word 0x1356 and held to 1:3EF1 = -40 .. 1:3EF2 = 220 counts.
- The count is 1/4 degree (INFERENCE, strong): run 6 measured 6.4 us of SAW a count, and the
  plant's EDIS stage decoded 24.84 degrees from the word 100.

### 2.2 The multi-spark band (FACT, code 0:30B7-0:30DB and run 6)

| Hold (rpm) | R77 | R6C | 0x121E | SAW (us) | Plant's stage |
|---|---|---|---|---|---|
| 1000, rising | 4000 | 0x45 | 94 | 2987 | multi-spark, 23.4 degrees |
| 1150 | 4599 | 0x45 | 69 | 3147 | multi-spark, 17.2 degrees |
| 1220 | 4879 | 0x45 | 29 | 3402 | **rejects** (151, then 181), LOS, 10 degrees |
| 1240 | 4960 | 0x45 | 24 | 3435 | **rejects** (to 367), LOS, 10 degrees |
| 1260 | 5040 | 0x05 | 14 | 1450 | single spark, 3.4 degrees |
| 1220, falling | 4879 | 0x05 | 20 | 1414 | single spark, 4.8 degrees |
| 600 | 2400 | 0x05 | 117 | 805 | single spark, 28.6 degrees |
| 540 | 2160 | 0x45 | 99 | 2956 | multi-spark, 24.7 degrees |

- R6C bit 6 is the band flag. It is set below 1:3EEC = 0x0898 (550 rpm) and cleared at
  1:3EEE = 0x1388 (1250 rpm).
- With the flag set the SAW is the plain word + 2048 us: 1540 - 6.4 x 100 + 2048 = 2948 us against
  2949.5 measured.
- The plant's stage has `msd_max_rpm` = 1200 (its compiled default). Between 1200 and 1250 rpm
  RUTH still sends +2048 us words and the stage reads them as out of range. That is a plant
  setting that disagrees with the strategy, not a RUTH fault. The stage is inside the module
  (`ignition-hardware.md`), so its own limit is UNKNOWN (hardware); the code bounds it at 1250 rpm
  or more.

## 3. The base, borderline and MBT sums

### 3.1 What was already traced

`trace-3.md` sections 2 to 4 give the three sums (8:5F7D-6012, 8:6013-60F8, 8:6257-62BE). The
entries below were the ones with an open input.

### 3.2 Function 1:319E and the idle mode 0x0286

- 8:6AB4-8:6B76 (FACT) writes the mode byte:
  - 0 with the throttle not closed (Rca bit 7 clear, 8:6B0F-6B16);
  - 1 with it closed, R55 bit 3 set, the word 0x026E at or below 1:37F8, the speed byte 0x1019
    at or below 1:37DE, the count 0x176B at or below 1:3802 and RPM at or below the target word
    0x118C / 4 + 1:37DA;
  - 2 the same above that RPM, while bit 0 of a local flag is set;
  - FF otherwise with the throttle closed.
- 0x026E is rebuilt at part throttle (8:6A31-6A44) and decays on a closed throttle by function
  1:38D6 of itself (8:6A66-6A7C). INFERENCE: the dashpot air, with mode FF the dashpot state and
  1 and 2 the closed-loop idle states. Run: the mode read 1 at idle and 0 at 3000 rpm (run 3).
- 1:319E scales the base and borderline sums by y / 128 in mode FF. It is 127 everywhere.

### 3.3 The EGR adders 1:4256, 1:43ED and 1:46AC

- FACT: each is y x byte 0x133C, added in 1/128 degree to its sum.
- 0x133C = half of the filtered byte 0x133D = 0x1332 x 100 / (0x1332 / 32 + air charge 0x0170)
  (0:7330-737C).
- 0x1332 is formed at 9:69FE-9:6A49 from a filtered sensor word, function 1:2088 of a barometric
  ratio and function 1:4A6C, and is 0 while R7C bit 4 is set or a timer is short.
- INFERENCE: an EGR flow from a pressure-difference sensor, so 0x133C is the EGR share of the
  charge. Its scale was not derived. It would be confirmed by tracing the sensor word [Re4+B6]
  to its A/D channel (group C).
- Run 3: 0x133C stayed 0. The plant drives no EGR input.

### 3.4 Function 1:4401 and the timer 0x1785

- Timer list entry (FACT): byte, 1/8 s, up while R6D bit 7, down while R6D bit 6.
- 0:71F2-0:721A sets bit 7 when the load 0x1314 is above function 1:3F68 of RPM, and holds the
  timer at 1:3EE6 = 16.
- The weight is 0 up to 72 counts. With the cap at 16 the adder table 1:44E8 never acts in RUTH.

### 3.5 Function 1:475C

The product is stored in 0x02A2 (8:62E9) and nothing reads it (listing sweep of banks 0, 8, 9).
Its factors are 0 in RUTH as well.

### 3.6 Table 1:434E and R72 bit 2

- 8:BA29-8:BA61 (FACT): distance is summed from the loop time and the speed byte into
  0x03BE/0x03C0. While it is at or below 1:3858 and R58 bit 7 and R7D bit 6 are clear, 8:BA83 sets
  R72 bit 2 if the keep-alive pair 0x08A4/0x08A5 is a count and its complement with 0x08A5 not 0.
  Otherwise the pair is cleared and the bit with it.
- INFERENCE: a new-vehicle state. Readers: this table, the idle spark clip 8:6422 and three idle
  sites (0:81B3, 0:8302, 0:833B).
- Run 3: clear. The table's bytes equal 1:4330, so the state does not change the spark in RUTH.

### 3.7 Tables 1:4506 and 1:4524 and the VID options

- 8:39D2-8:3B5B (FACT) reads the VID block through 1:36FA = 0xFF00 in bank 1:36FC = 09, when
  1:6481 is not 00:
  - 9:FF95 = FF, or a non-zero word sum over 9:FF80-FFFE (fault word 0x09F4): defaults;
  - 9:FF96 = 'A' with 1:3F1C = 00 sets 0x03AC bit 5. With 1:3F1C not 00 the input Rc0 bit 3 sets it;
  - 9:FF97 goes through function 1:77F0 to an octane number. Equal to 1:6483 = 91 it sets 0x03AC
    bit 4 and the byte 0x06DE = 91; otherwise 0x06DE = 1:6482 = 95.
- RUTH's bytes 9:FF95-FF98 are `* 0 R 0`. 'R' gives 95, so both bits are clear. Run 3: 0x03AC = 0xC0.
- 1:4506 is 0 in its lowest load row and -4 degrees elsewhere.

## 4. The after-start and idle spark cap

### 4.1 The timer list (0:729D-0:7323 and 1:8394, FACT)

- 0:7234-0:7291 turns the time since the last pass into three steps: 1/1024 s (also stored as the
  loop time 0x0266), 1/8 s and 1 s. The divisor is 1:857E = 23437 ticks, 125 ms.
- The list at 1:8394 is read in data bank 1 and walks RAM from 0x16B8 to 0x17EA, 225 timers. Each
  group has a flag byte: bit 1 word, bit 5 the 1/1024 s base, bit 6 the 1/8 s base, neither the
  1 s base, bit 0 a condition (mask and RAM address), bit 3 run while the masked bit is clear,
  bit 2 count down, bit 4 another condition follows.

| Timer | Base | Runs |
|---|---|---|
| 0x1718 (word) | 1/1024 s | up while Raf bit 6 (knock control on) |
| 0x1785 (byte) | 1/8 s | up while R6D bit 7, down while R6D bit 6 |
| 0x17A2 (word) | 1 s | up while R55 bit 0, down while R55 bit 1 |
| 0x17CE (byte) | 1 s | up while R5F bit 7 (crank) is clear |
| 0x17DE (byte) | 1 s | up while R5F bit 2 (underspeed) is clear |

Run 4 confirms the second: 0x17DE read 15, 25, 35 ... 225 at 15.7, 25.7, 35.7 ... 225.7 s. Run 7
gives 965 to 1062 counts a second for 0x1718.

### 4.2 Function 1:463A: the spark cap against time at idle (FACT, run 4)

| Time (s) | 0x17A2 | Cap [Rd2+1C] (degrees) | Air charge 0x0170 | 0x121E |
|---|---|---|---|---|
| 15.7 | 4 | 52.3 | 650 | 89 |
| 55.7 | 44 | 35.5 | 628 | 86 |
| 95.7 | 84 | 17.8 | 619 | 78 |
| 105.7 | 94 | 12.8 | 675 | 58 |
| 125.7 | 80 | 19.5 | 650 | 73 |
| 225.7 | 76 | 21.3 | 665 | 80 |

The timer counts while the air charge is at or below 1:3F2A = 666. As the cap retards the spark the
idle needs more air, the charge passes 666 and the timer runs back, so it settles between 76 and 94.

## 5. Knock

### 5.1 The gate (8:E12A-8:E17D, FACT)

Raf bit 6 is set only when all of these hold; otherwise the bit, the adder 0x1110 and the timer
0x1718 are cleared:

| Condition | Value in RUTH |
|---|---|
| Time since start Rc8 above 1:3EFE | 1 s |
| **1:3F04 = 01** | **00: never** |
| Load above 1:3EF8 | 0x1333, 0.15 |
| ECT above 1:3EFF | 60 |
| 0x13AF bits 0 and 1 clear (sensor faults) | |
| RPM between 1:3EF4 and 1:3EF6 | 500 to 7000 rpm |

1:3F04 also adds HSI 1 to the HSI mask (8:2458-246E) and lets 0:2C38 call the window routine.

### 5.2 The input and the retard (FACT, code)

- **The knock input is HSI 1.** 0:2140-0:216E: with Raf bit 6, a rising HSI 1 edge is timed. If
  it comes no later than the last PIP edge + R67 x 0x112C / 65536, Raf bit 5 is set. 0x112C is
  function 1:3FFE of RPM: the end of the listening window as a share of the PIP period.
- 0:2A24-0:2AA6, at the next PIP edge: Raf bit 5 becomes bit 7 (knock on this event). With no
  knock and HSI 1 low, the quiet count 0x110E goes up.
- With bit 7 set below 1:3EF6: 0x1110 = 0x1110 - (0x14B9 x step) / 32, not below 0x110C; the
  timer and the quiet count are cleared.
  - 0x14B9 is function 1:4026 of RPM: 5, 4 near 5470 rpm, 0 from 5500 rpm.
  - The step is 1:2628..262B by the quiet count against 1:262C..262E. All four are 32.
  - 0x110C is table 1:406E + table 1:4050, signed: the retard limit. Both are all 0.
- 8:E196-8:E1C8: every (function 1:403C x 16) counts of 0x1718, 0x1110 steps up by 1, not above
  table 1:408C. That table is all 0.
- 0:2F98-0:2FB6 adds 0x1110 to the spark word.

### 5.3 The HSO 9 pulse (FACT path, INFERENCE purpose)

- 0:2C73-0:2D5D: HSO 9 goes high at the last PIP edge + R7F x 0x111E x 4 / 65536 ticks and low
  0x1120 ticks later. 0x1120 = 0 switches it off.
- 0x111E = function 1:4032 x 128 + 1:3EFA.
- 0x1120 = (table 1:40DC x 16 + 1:3EFC - table 1:412C / 2) x function 1:401A / 64 x R67 / 65536.
  Run 3 agrees: 29 ticks at idle with a period of 4837 ticks, (20 x 16 + 77) / 65536 x 4837 = 29.3.
- INFERENCE: a gate for the knock sensor's circuit. What the pin drives is UNKNOWN (hardware).
  The writer of R7F was not followed.

### 5.4 The sensor test, and run 7

- 8:E2AE-8:E414 (P0325 at 8:E3D0, P0326 at 8:E3D9) reads the sensor level through the expander's
  converter: LSO A = 0x46, result in LSI C:B >> 6, then code 0xE6 (8:E315-8:E370). It runs only
  above 1:3F00 = 0x7FFC, 8191 rpm (8:E2BA), and compares with table 1:3FD0, all 0.
- Run 3: 8:E2BA 39 times, 8:E315 never.
- Run 7 (experiment, 1:3F04 poked to 01): Raf = 0x40, the HSI mask byte 0x0C read 0xC3, 0:2C73
  ran 642 times, 0x1718 counted, the step code 8:E1A9 ran 61 times, and 0x1110 stayed 0. So the
  switch is the gate, and behind it the calibration still gives knock no authority.

### 5.5 What reaches the knock tables

R1 listed the knock tables as never reached. They are reached in any run above idle load:
1:4050, 1:406E, 1:408C, 1:40DC and 1:412C were all read in run 3 (a hold at 3000 rpm and 60 %
throttle). Table 1:3FD0 is the one that cannot be reached, by the 8191 rpm gate.

## 6. The 1:4D32 block: variable cam timing (INFERENCE), switched off (FACT)

- 1:4D32 = 00 skips task 59 (0:8D36), task 70 (8:E436), task 71 (8:E4FE), the task at 8:E63A,
  task 73 (8:E78B) and 8:E7C8. Run 3: the task heads ran and 0:8D3D was never reached.
- With it set (FACT, code):
  - HSI 6 edges go to 0:4052 instead of the cylinder-identification handler (0:217D). The handler
    times the edge after the PIP edge as a share of the PIP period, takes off the offsets 0x147A,
    0x147C (function 1:4E8C of ECT) and 0x147E (table 1:4EA8), and averages 1:4F2A samples into
    the phase word 0x146A, held to +-0x500 (0:4120-0:41CF).
  - Task 70 enables after a delay (function 1:4D11 of a blended temperature) and sets R72 bit 4.
  - Task 71 forms the target 0x1486: at idle, functions 1:4D36 + 1:4D52; off idle the lower of
    tables 1:4D8A and 1:4DED, scaled by functions 1:4D6E x 1:4D7C; else 1:4D24.
  - Task 59 adds table x phase / 16 to each spark sum (1:438A, 1:45D6, 1:46F8).
- INFERENCE: variable cam timing. The evidence is a cam edge measured as a phase, a target from
  RPM and load, and spark adders in proportion to the phase. A duty output written from the error
  (8:E63A on) would confirm it; that routine was not read.
- The count per degree of cam phase is not derived.

## 7. The torque model and the torque limits

### 7.1 Indicated torque and losses

- Table 1:6DAC x 64, filtered, is 0x07A8. The code only uses ratios of it. Run 2: 1344 at idle,
  5483 at wide-open throttle near 3600 rpm.
- The unit is not decided by the code. INFERENCE (weak): 2 lb ft a count, from the engine's
  220 N m against a best net figure of 85 counts.
- Function 1:6D90 joins the loss sum only with R6A bit 6 set. 8:CCAD-8:CCE0 writes that flag from
  request bits R65 bits 4 and 5 and switches bit 2 of the output byte R9E by it. INFERENCE: the
  air-conditioning clutch.

### 7.2 The limit sources (9:2A17-9:2AC1, FACT)

| Source | Word | Limit |
|---|---|---|
| 0 | 0x0774 | none (indicated less losses) |
| 1 | 0x0766 | written at 8:94D8 |
| 2 | 0x076C | not followed |
| 3 | 0x0764 | vehicle speed (9:2532-9:2601) |
| 4 | 0x076E | engine speed (section 1.3) |
| 5 | 0x0768 | tip-in ramp (section 7.4) |
| 6 | 0x0762 | written at 9:23C6 |
| 7 | 0x075E | not followed |
| 8 | 0x0770 | 9:28ED-9:2984 (functions 1:6E76, 1:6E82, 1:6E9E) |
| 9 | 0x0760 | fixed at 0x7FFF (9:30DD): unused |
| 10 | | the floor of function 1:6EAC |

Function 1:6CA0 of the source is the lowest ratio that spark retard alone may give: 0.80 for
sources 0 to 2 and 7 up, 1.0 for 3, 0.70 for 4, 0.5 for 5 and 6.

### 7.3 Function 1:6C78

Section 1.4. The lean limit while cylinders are cut: lambda 1.0 at a remaining ratio of 1.0, 1.25
at 0.86 or less.

### 7.4 The tip-in ramp (9:2608-9:28EC, FACT; run 5)

- 0x12BE = half the throttle R79 less half its filtered value 0x12B4 (0:AD95-ADB6).
- After a torque step in gear, the ratio 0x0797 starts at the floor and rises each pass by
  table cell x loop time 0x0266 / 32. 0x0266 is in 1/1024 s, so a cell is 1/4 ratio a second:
  1:6D35 gives 2.25 to 4 a second, 1:6D04 2.75 to 5.
- 1:6D04 is used instead when 1:6425 is not 00 and the injector share 0x0799 is below 128.
- Run 5: on reopening the throttle in first gear 0x12BE jumped to 5654, the source read 5 for
  about 0.2 s and 1:6D35 was read 182 times, always in row 6. The speed ratio 0x100F read 255 and
  the speed byte 0x1019 read 0 throughout: no vehicle speed reaches the module.

### 7.5 Functions 1:6E6C and 1:6E9E

- The vehicle-speed limit arms above 1:6414 = 138 and disarms at 1:6415 = 135. Function 1:6E50
  goes from 128 at 138 to 0 at 140. INFERENCE: miles per hour, 225 km/h.
- 1:6E6C replaces 1:6E50 while R6D bit 1 is set, a copy of bit 6 of the debounced input byte
  0x150E. It is flat 128.
- 1:6E9E is behind 1:6464, which is 00: unreachable in this calibration. Its input 0x148B has no
  writer.

## 8. Function 1:32B0: the injector offset

- FACT: y x 1:8582 / 256 ticks goes to 0x02C6 (8:3426-343A), which is added to each injector
  pulse (0:3CCC, 0:3D12, 0:37D8). The input 0x1239 is the high byte of the supply word 0x1238.
- INFERENCE (units): volts x 16 and 1/32 ms. 0.97 ms at 14 V, 1.31 ms at 12 V, 2.9 ms at 8 V.
- The entry's group is still "spark" in the ledger. It is a fuel entry.
- Declaring `role = "injectors.dead_time"` was tried. The ledger loads, and the plant then takes
  this time off every pulse. `ruth_starts_idles_and_closes_the_loop` fails: warm open-loop lambda
  1.21 where it reads 0.81 without the role. The engine file's `injector_flow` = 2.33 g/s was
  fitted on a run with no dead time, so it carries the dead time inside it. The role and a refit
  of that flow have to land together.

## 9. Proposed new entries

```toml
# Speed limits (section 1)
[scalar.rev_cut_rpm_driving]
name      = "Fuel cut speed, drive state"
addr      = "1:0x6450"
width     = "word"
signed    = false
scale     = 1
unit      = "rpm"
reference = 7000
label     = "FACT"
field_labels = { name = "INFERENCE" }
src       = "research/05-hardware-io/ataff-definition/r2-spark.md section 1.2: divisor of 15,000,000 at 9:24E0-24F6 while R73 bit 4 is set; the period limit 0x07FC = 535 ticks cuts every injector at 0:3ACB-3AF1; run 2"

[scalar.rev_cut_rpm]
name      = "Fuel cut speed"
addr      = "1:0x6452"
width     = "word"
signed    = false
scale     = 1
unit      = "rpm"
reference = 7000
label     = "FACT"
src       = "r2-spark.md section 1.2: the divisor while R73 bit 4 is clear (9:24E7)"

[scalar.torque_control_enable]
name      = "Torque limit control enable"
addr      = "1:0x640E"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 1
label     = "FACT"
src       = "r2-spark.md section 1.4: 9:2AD5, 00 leaves the request 0x0793 at 128 whatever the limit source"

[scalar.cut_test_bypass]
name      = "Injector cut tests bypass"
addr      = "1:0x25F0"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 0
label     = "FACT"
src       = "r2-spark.md section 1.1: 0:3ABA, not 00 skips the mask, the speed cut and the PATS gate"

[scalar.msd_on_rpm]
name      = "Multi-spark on below"
addr      = "1:0x3EEC"
width     = "word"
signed    = false
scale     = 0.25
unit      = "rpm"
reference = 2200
label     = "FACT"
src       = "r2-spark.md section 2.2: 0:30B7-30DB, run 6 (set at a 540 rpm hold, not at 600)"

[scalar.msd_off_rpm]
name      = "Multi-spark off from"
addr      = "1:0x3EEE"
width     = "word"
signed    = false
scale     = 0.25
unit      = "rpm"
reference = 5000
label     = "FACT"
src       = "r2-spark.md section 2.2: run 6 (set at a 1240 rpm hold, clear at 1260)"

[ram.rpmx4]
name   = "RPM x 4"
addr   = "0x0176"
width  = "word"
signed = false
scale  = 0.25
unit   = "rpm"
label  = "FACT"
src    = "r2-spark.md, Runs: 3101 at 775 rpm, 25597 at 6400 rpm"

[ram.torque_limit_source]
name   = "Torque limit source"
addr   = "0x079A"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r2-spark.md section 7.2: 9:2AC1; 4 at the rev limit, 5 on tip-in (runs 2 and 5)"

[ram.injectors_on]
name   = "Injectors fuelled"
addr   = "0x0782"
width  = "word"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r2-spark.md section 1.4: 9:2C06, 9:2CDC; 3 and 4 of 6 at the rev limit (run 2)"

[ram.cylinder_cut_mask]
name   = "Cylinder cut mask"
addr   = "0x0780"
width  = "word"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r2-spark.md section 1.1: bit n cuts the injector of firing index n (0:3AC0-3AC8); written 9:2FEB"

[ram.spark_adv]
name   = "Commanded spark advance"
addr   = "0x121E"
width  = "word"
signed = true
scale  = 0.25
unit   = "deg BTDC"
label  = "INFERENCE"
src    = "r2-spark.md section 2.1: 0:3048; 6.4 us of SAW a count, and the plant's stage decodes 24.84 degrees from 100 (run 6)"

[ram.seconds_since_start]
name   = "Time since start"
addr   = "0x17DE"
width  = "byte"
signed = false
scale  = 1
unit   = "s"
label  = "FACT"
src    = "r2-spark.md section 4.1: timer list 1:8394, up while R5F bit 2 is clear; run 4"

[ram.fuel_cut]
name  = "Injector cut"
addr  = "0x0082"
bit   = 6
label = "FACT"
src   = "r2-spark.md section 1.1: set at 0:3AF1 by the cylinder mask, the speed cut or PATS"

[ram.msd_band]
name  = "Multi-spark band"
addr  = "0x006C"
bit   = 6
label = "FACT"
src   = "r2-spark.md section 2.2: 0:30B7-30DB; run 6"

[ram.knock_control_on]
name  = "Knock control on"
addr  = "0x00AF"
bit   = 6
label = "FACT"
src   = "r2-spark.md section 5.1: 8:E16D, 8:E172; never set in RUTH (1:3F04 = 00)"

# Engine profile (R4). `msd_max_rpm` is not a ledger key yet.
[plant.ignition]
msd_max_rpm = { v = 1250, label = "INFERENCE", src = "r2-spark.md section 2.2: RUTH adds 2048 us to the SAW until R77 reaches 1:3EEE = 5000 (FACT, 0:30B7-30DB and run 6); that the stage inside the module follows the same speed is INFERENCE; with the stage's default of 1200 every SAW at 1220 and 1240 rpm was rejected" }

# Function 1:32B0 (section 8): to be declared together with a refit of the engine file's injector flow.
# [function.fn_32b0]
# role = "injectors.dead_time"
# axes = "as_role"
# group = "fuel"
```

Not in the ledger's power, for R4:
- `plant.max_rpm` in `emulator/definitions/engines/ford-duratec-2.5-24v-v6.toml` is 6400, a
  stand-in. It must be above the 7086 rpm that run 2 reached, or RUTH's limits cannot be seen.
- The axis `b3_slip7` (group C by the partition) is still named "Untraced input". It is the
  throttle step 0x12BE of section 7.4.

## 10. Still open

Plant inputs R4 must add before these entries can be exercised:

| Input | Where the module reads it | Entries it opens |
|---|---|---|
| A crank signal above 7100 rpm (`plant.max_rpm`) | PIP, HSI 0 | both speed limits; functions 1:6C78 and 1:6E34 over their range |
| The multi-spark limit of the stage (`msd_max_rpm` = 1250) | SAW, HSO 8 | the band between 1200 and 1250 rpm |
| Vehicle speed | the counter at 0x0C2C (`ATAFF-v5r.md` section 1.6); bytes 0x1019, 0x101B, 0x100F | functions 1:6E50 and 1:6E6C; the rows of tables 1:6D04 and 1:6D35; the mode 0x0286 states |
| A knock sensor: pulses on HSI 1, a level on the expander's converter code 06, and a load on HSO 9 | 0:2140, 8:E315, 0:2C73 | nothing in RUTH's calibration (section 5); needed for a tune that sets 1:3F04 |
| EGR flow (the sensor word behind 0x1332) | 9:69FE-6A49 | functions 1:4256, 1:43ED, 1:46AC |
| The air-conditioning request | R65 bits 4 and 5 (8:CCAD) | function 1:6D90 |
| The switch input behind 0x150E bit 6 | 8:4944-4952 | function 1:6E6C |
| Keep-alive RAM contents (0x08A4/0x08A5) | 8:BA83 | table 1:434E |
| A VID block with other option letters | 9:FF96, 9:FF97 | tables 1:4506 and 1:4524 |

Open traces:
1. The meaning of R73 bit 4 beyond "set off idle" (9:65FD-9:667B): which of 1:6450 and 1:6452 a
   real car uses in neutral.
2. Sources 2, 6 and 7 of the torque limit (0x076C, 0x0762, 0x075E) and source 1's writer at 8:94D8.
3. The writer of R7F, the factor of the HSO 9 delay.
4. The scale of the EGR byte 0x133C.
5. The cam phase count per degree, and the duty output of the 1:4D32 block (8:E63A on).
6. Table 1:6D04 was not reached: it needs a throttle step in gear while cylinders are cut.
7. A closed-throttle decel run, to see the mode 0x0286 = FF and function 1:319E read. None of the
   runs here held the throttle closed above the idle window with a speed input present.

UNKNOWN, bounded by the code:
- What HSO 9 drives.
- The speed at which the module's own ignition stage stops multi-spark: 1250 rpm or more.
- The torque unit of table 1:6DAC: the code uses only ratios.
- The input 0x148B of function 1:6E9E: no writer, and the path is closed by 1:6464 = 00.
- Whether a car's keep-alive RAM holds the new-vehicle pair.
