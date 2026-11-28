# RUTH (ATAFF) R3, group A: the closed-loop and phase chain, with its thresholds

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at fc9ee7d (RUTH full build R3,
`emulator/docs/plans/ruth-full-build.md`). Labels: FACT = code bytes or a run; INFERENCE = reasoned,
with what would confirm it; UNKNOWN = not found, bounded by the code. Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration and RAM bases as `census-method.md`
section 1; reading rules as `r2-fuel-air.md` section 2.4; timers from the table 1:8394
(`tools/r2_timers.py`).

Tools: `tools/r2_list.py` for the listings, and `tools/probes/probe_r3a.rs` (copy into
`emulator/tests/`, run with `cargo test --release --test probe_r3a -- --nocapture`). The probe is
`probe_ruth_r2.rs` with three additions: `PROBE_TRACE` logs each change of a RAM byte with the
time and the `bank:pc` that wrote it, `PROBE_WRITERS` counts writers of a byte, and `PROBE_CORPUS`
reads the ledgers from a scratch copy. It reads only; it changes nothing in the module.

No ledger or source file was edited. Section 9 holds the proposed entries.

## Summary

1. **The open-loop flag R60 bit 4 has two writers, 9:7124 (clear) and 9:7161 (set), and three
   tests** (9:7112-9:7118, task 38): R69 bit 6, R5B bit 3 and R5B bit 0. The reset list sets it
   (8:21AB). Section 2 traces every input of the three, with values.
2. **Closed loop does not wait for coolant temperature.** It waits for R69 bit 5, which sets when
   the modelled exhaust temperature 0x1152 is above 1:25E6 = 850 °F **and** the time since start
   is past function 1:5516 of the start temperature (15 s hot, 26 s at 68 °F, 60 s at 18 °F), or
   else when the start-temperature band timers at 1:25DC pass (60 s hot, 160 s mid, 250 s cold).
   Runs: closed at 53.9 s after an 88 °C start, at 28.3 s after a 20 °C start (ECT 22 °C), at
   61.0 s after a -7 °C start (ECT -3 °C).
3. **The band timer test 9:806D is A9L's Check_Timers**, with the same three bands and five
   bytes, so E4's `cthigh`, `ctlow`, `cl_timers`, `tcstrt`, `atmr1` and `atmr2` map one to one.
4. **The HEGO word is a signed 10-bit reading, and the plant feeds it wrongly today.** 9:8C1C
   scales the word by 0x1AB1 >> 18 and negates it when bit 5 is set: bits 15-6 are the magnitude,
   1.667 V full scale, 1024 units a volt. The switch point is 1:272E = 0x01CD = 0.450 V, rich
   above. The ledger's `ego_inverted = true` network writes a 16-bit word whose bit 5 is
   arbitrary, so RUTH reads a rich sensor as +1.38 V or -1.38 V by chance (run 2). The loop that
   `tests/ruth.rs` sees today rests on that chance. With the word the code expects (upright,
   39285 a volt, steps of 64: the keys FTE1 already uses) both banks switch about 1.3 times a
   second and hold lambda 0.987 to 1.011 at idle (run 3). Section 4.
5. **Wide-open throttle opens the loop in 23 ms** through bit 3 of 0x06DB: TP above closed over
   function 1:36C0 (flat 0x7D00). The loop closes again 16 ms after the throttle falls back
   (run 4). High load opens it too: at once below 80 °F (1:32FA), after 4 s warm (1:3316, 1:32E3).
6. **There is a decel fuel shut-off, flag Rc3 bit 7, and no run reaches it**: it needs vehicle
   speed (0x1019 at or above 22 counts), and the plant does not drive RUTH's speed input (0x1019
   stays 0 at 32 mph, run 5). On the dyno at 3000 rpm with the throttle closed the injectors stay
   on (run 4). Thresholds traced from the code only: section 6.
7. **The phase chain** is in section 7: reset, 1 s pump prime, crank until RPM passes function
   1:492A for two passes, underspeed until 1:2AF4 + 75 rpm, open loop on the after-start table,
   closed loop, and back to crank below 300 rpm; with no PIP for 0.8 s the RPM word is cleared.
8. **Proposed `[phase]`** (section 9.3) fills 24 of E4's 27 required roles from traced RAM.
   Three have no counterpart in RUTH (`tkyon2`, `ectcnt`, `chkair`), so the block cannot load
   until the generic mechanism lets those roles be absent (section 8).

## 1. Runs

All on the engine plant with the session's own start (PATS route (c), as `tests/ruth.rs`). None
writes the module's memory or holds a sensor; `hold` is the dyno. Runs 3 to 8 and 10 are an
**experiment on the plant's input network**: a scratch copy of the ledger with the four
`[plant.inputs]` values of section 9.4, read through `PROBE_CORPUS`. Runs 1, 2 and 9 use the
ledger as committed.

| Run | Condition and routine | What it shows |
|---|---|---|
| 1 | Cold-soaked at 20 °C, start, idle 240 s (`ambient 20;warmup 1;start;wait 240`) | Crank flag clear at 0.897 s, underspeed at 0.948 s; R69 bit 5 at 28.330 s, R60 bit 4 clear at 28.332 s, ECT 22 °C |
| 2 | Hot restart at 88 °C, idle 90 s (`ambient 20;warmup 1;engine-temp 88;start;wait 90`) | Closed at 53.855 s with 0x1152 = 0x1A9B; 0x01A0 = 0xD447 reads +0x0588, 0xD462 reads -0x0588 |
| 3 | As run 2 for 150 s, proposed HEGO inputs | Closed at 53.858 s; first switches at 64 s; lambda 0.987 to 1.011 on both banks from 66 s; switch counts 125 and 123 by 150 s |
| 4 | Run 3's start, idle 75 s, then the dyno at 3000 rpm: 30 % throttle 12 s, wide open 8 s, 30 % 10 s, closed 8 s; 1500 rpm closed 6 s; released 15 s | Wide open at 87.745 s, open loop at 87.768 s, lambda words 0x69F0; part throttle at 95.722 s, closed loop at 95.738 s; no fuel cut on the closed throttle; idle loop back by 128 s |
| 5 | Run 3's start, idle 60 s, drive in gears 1 to 3 at 30 %, coast in third 25 s | 0x1019 = 0 throughout (32 mph on the plant); Rc3 bit 7 never sets; pulse width never 0 |
| 6 | Cold-soaked at 20 °C, start, idle 300 s, proposed HEGO inputs | Closed at 28.307 s, ECT 22 °C; lambda 0.993 to 1.013 from 40 s; adaptive enable R8B bit 2 at about 266 s |
| 7 | Engine at 20 °C, intake air -7 °C, start, idle 330 s | Closed at 28.290 s: the intake air does not move the entry |
| 8 | Cold-soaked at -7 °C, start, idle 150 s (`ambient -7;engine-temp -7;warmup 1;start;wait 150`) | Crank clear at 0.948 s; closed at 61.051 s, ECT byte 0x0D (-3 °C), 0x173A = 0x01E0 |
| 9 | Key on, engine off, 4 s (`key on;wait 4`) | Pump word 0x02E8 = 0x8000 from 0.072 s to 1.062 s |
| 10 | Run 3's start, idle 8 s, the engine stops with the key on (`stop`), 4 s | Underspeed set at 9.055 s, crank at 9.105 s; RPM word cleared at 9.917 s; pump off at 10.117 s |

## 2. Closed-loop entry and exit (9:6CB8-9:7192, task 38)

### 2.1 The flag and its three tests (FACT)

- 9:7102-9:7108 copies R60 bit 4 into R6B bit 0 (the state of the pass before).
- 1:3483 = 00 selects the tests; with it non-zero the loop would be open when 1:3482 is non-zero.
- 9:7112 `jb B6,R69`, 9:7115 `jb B3,R5B`, 9:7118 `jb B0,R5B`: any one set goes to 9:7161, which
  sets R60 bit 4, builds the open-loop lambda (9:7934) and stores it in 0x120C and 0x120E.
- All clear: 9:7124 clears R60 bit 4 and R5B bit 2, sets R5B bit 1 when both sensors are usable
  (9:7193) and runs the entry routines 9:7FE3 (limits) and 9:7C8D (section 5.4).
- Task 28 runs the limit cycle 8:539C only with R60 bit 4 and R5F bit 7 clear (8:4E96-8:4E9C).

### 2.2 R69 bit 5: warm enough for closed loop (9:6CB8-9:6CE5, FACT)

Set when either holds, cleared otherwise:

| Path | Test | Calibration |
|---|---|---|
| Exhaust temperature | 0x1152 above 1:25E6 (signed), and function 1:5516 of the start temperature 0x02DF below the time since start 0x173A | 1:25E6 = 0x1A90 = 850 °F (1/8 °F, `r2-fuel-air.md` section 7). 1:5516, 1/8 s: 15 s at 180 °F and above, 25 s at 70 °F, 50 s at 20 °F, 150 s at 0 °F and below |
| Band timers | 9:806D on the block 1:25DC | start temperature at or above 1:36EB = 0x4B (150 °F): Rc8 at least 1:25DC = 60 s. Above 1:36EC = 0x1B (54 °F): Rc8 at least 1:25DD = 160 s and Rc9 at least 1:25DE = 0 s. Else Rc8 at least 1:25DF = 250 s and Rc9 at least 1:25E0 = 2 s |

- 0x173A is the 1/8 s timer that runs while the crank flag is clear. Rc8 and Rc9 are the
  register copies of the 1 s timers 0x17CE and 0x17CF (0:7325-0:7329).
- Rc9 runs while R54 bit 6 is set. 0:7162-0:716E sets that bit once ECT is above 1:36F2 = 0x24
  (72 °F) and clears Rc9 then; crank clears both (0:7113-0:711C). Run 6: bit set at 46.5 s with
  the ECT byte at 0x25.
- The band timer path is reached only while 0x1152 is at or below 850 °F (`jle` at 9:6CC1).
- Runs: run 8 closes when 0x173A reaches 0x01E0 = 60 s, which is 1:5516 at a start byte of 9
  (the exhaust state passed 850 °F at about 40 s). Runs 2 and 6 close when 0x1152 passes
  0x1A90, at 53.9 s and 28.3 s (their delays, 15 s and 26 s, had passed). So the exhaust path
  decided all three; the band timers never did. A cold idle closes earlier than a hot one
  because its faster idle heats the modelled exhaust sooner.

### 2.3 R5B bit 3: no usable sensor (9:6E2A-9:6E53, FACT)

Set at once with R70 bit 0. Otherwise set only when bank 1 is unusable and bank 2 is too:

| Bank | Unusable when any is true |
|---|---|
| 1 | 0x08AA bit 7; byte 0x72 bit 1; timer 0x17D2 non-zero |
| 2 | group count 1:3717 bit 0 (it is 02); 0x08AB bit 7; byte 0x73 bit 1; timer 0x17D4 non-zero |

- 0x08AA bit 7 and 0x08AB bit 7 are keep-alive flags "the sensor did not switch": 0:6285-0:62A6
  sets one when the bank's time at a lambda limit (timer 0x17DF or 0x17E0, section 5.3) reaches
  the expected switch time 0x123C, and clears it after two switches. Blank memory clears them
  (0:609A-0:60AF).
- Timers 0x17D2 and 0x17D4 run on bits of Rcd, written only in the monitor block 8:D3C4-8:D962.
  They read 0 in every run.
- R70 bit 0 is written at 8:5EB2 and 8:5EC3. UNKNOWN: its condition; it stays clear in the runs.
- Bytes 0x72 and 0x73 bit 1: cleared at 0:660B-0:660E. UNKNOWN: the setter (no direct write in
  the linear listings; a pointer write is likely). Clear in every run.
- One usable sensor keeps the loop closed. 8:53A3-8:53DB then makes 0x08C6 = 1 (bank 1 follows
  bank 2's sensor) or 2 (bank 2 follows bank 1's); 0 is each bank on its own (run 2: 0).

### 2.4 R5B bit 0 (9:6E56-9:6E5F, FACT)

Set when R5B bit 3 is clear and R69 bit 5 is clear: the sensors are usable but the engine is not
warm enough. It repeats section 2.2 and is the test that fails during warm-up when item 0 is
looked at as one bit.

### 2.5 R69 bit 6: the open-loop request (9:6E62-9:702E, FACT)

R69 bit 6 = Rae bit 0 or R55 bit 2 (9:700A-9:702E). Rae bit 0 is set when any of bits 7, 6, 5 of
0x06DB is set. 0x06DB is rebuilt each pass at 9:6F44-9:7004, first match wins:

**Bit 7** (9:6F44-9:6FA5), set when any is true:

| Test | Site | Value, run |
|---|---|---|
| Byte 0x76 bit 7 | 9:6F47 | UNKNOWN role; clear in the runs |
| 0x1577 bit 6 | 9:6F4E | monitor block; clear |
| 0x0789 below 1:34C6 = 1 | 9:6F51 | 0x0789 counts PIPs (0:29DB) and is cleared while the decel fuel cut is active (9:741F): the loop is open during the cut and until the first PIP after it. 0xFF in every run |
| R68 bit 5 with timer 0x175E at or above 1:32E4 = 0 | 9:6F5D | R68 bit 5 needs speed at or above 1:32DF = 0xFF: off |
| 0x03BD bit 0 clear | 9:6F6F | UNKNOWN role; set by the time R69 bit 5 sets in every run (0x06DB bit 7 clears in that pass) |
| R69 bit 5 clear | 9:6F72 | section 2.2: the warm-up gate |
| 0x1097 bit 6 | 9:6F79 | UNKNOWN role; clear |
| Fault records, with 0x08AA: bank 2 flagged and 0x099E or 0x099A stored, or bank 1 flagged and 0x098E or 0x098A stored | 9:6F7C-9:6FA2 | clear (no code stored) |

**Bit 6** (9:6FB0-9:6FD8), set when any is true:

| Test | Site | Value, run |
|---|---|---|
| R86 bit 1: speed 0x1019 above 1:32E7 = 0xFE | 9:6E10 | off |
| R68 bit 7 with 0x175E at or above 1:32E2 = 0: load 0x1316 at or above function 1:32FA of ECT, hysteresis 1:32F6 = 0x01EC | 9:6D5D-9:6D82 | 1:32FA: 0.85 (0x6CCD) at 80 °F and below, 1.0 at 100 °F and above. Set from 0.5 s to 1.0 s of run 1 (crank) |
| 1:32E1 = 0, R68 bit 6 and 0x175E at or above 1:32E3 = 0x20 (4 s): R68 bit 6 = R60 bit 7 (load 0x1316 at or above function 1:3316 of RPM) and the warm flag R56 bit 2 | 9:6D85-9:6DB2, 9:6FC1 | 1:3316: 0.75 up to 4000 rpm, 0.55 from 5000. Run 4: R60 bit 7 and R68 bit 6 set at 87.85 s at load 0x6C1E |
| R69 bit 1 | 9:6FD2 | cannot set (`r2-fuel-air.md` section 8) |
| 0x06DB bit 3: the wide-open request | 9:6FD5 | below |

0x175E is a free 1/8 s timer, cleared each pass unless R68 bit 7, bit 6 or bit 5 is set
(9:6E65-9:6E79), so it times the high-load state.

**Bit 3, wide-open throttle** (9:7DF7-9:7F53): 0x03AB bit 7 is set when TP above closed (word
0x017A) is above function 1:36C0 of RPM (flat 0x7D00), with hysteresis 1:36B6 = 0. The 1/8 s
timer 0x1738 runs up while it is set and down while clear, capped at 1:36B4 = 0x50. Bit 3 sets
when the timer reaches the delay at 1:36AA + 2k (0x12, 0x14, 0, 0, 0 for the bands of 0x100F at
1:36B8), or at once when 0x074D bit 3 is set. 0x074D bit 3 is set for a manual gearbox whenever
the gear byte 0x12CB is at or below 1:36BC = 8 (9:7ECB-9:7EE9), so the delay never applies here.
Run 4: 0x06DB bit 3 at 87.766 s, 21 ms after Rca went to 1.

**Bit 5** (9:6FE3-9:7001): timers 0x17DC and 0x17B9 against 1:37E6 = 0xFF and 1:32E5 = 0xFF: off.

**R55 bit 2** (9:6ECD-9:6F41) is 0x074A bit 2 or 3: the catalyst states 0x115A/0x1158 against
0x1164 and 0x115E/0x115C against 0x1152, each behind a switch (1:2656 = 01, 1:32E8 = 01). The
limits come from 1:32EA-1:32F4 (9:6E7D-9:6EAF). Read as an over-temperature protection
(INFERENCE: the compared words are the exhaust model's outputs). Clear in every run.

### 2.6 Exits, as run

| Exit | Path | Run |
|---|---|---|
| Wide-open throttle | 0x06DB bit 3, then bit 6, R69 bit 6 | 4: 23 ms from Rca = 1; lambda words 0x69F0 (0.828) on both banks |
| Back to part throttle | 0x03AB bit 7 clears, 0x06DB = 0 | 4: 16 ms from Rca = 0; the limit cycle starts from the open-loop word |
| Crank (stall, restart) | the reset list or the crank flag; task 28 stops | 10 |
| Closed throttle, overrun on the dyno | none: the loop stays closed | 4: the sensors read rich, both lambda words reach the limit 0xA000 in 6 to 7 s and R92/R93 bit 5 set |
| Decel fuel cut | 0x0789 = 0, 0x06DB bit 7 | not reached (section 6) |

There is no ECT threshold, no load floor and no RPM window in the closed-loop tests. A9L's
closed-throttle, lugging and economy items have no counterpart.

## 3. Warm flags that feed the chain (FACT)

| Flag | Writer | Rule |
|---|---|---|
| R5F bit 3 | 9:6CEB-9:6CFC | set when ECT is at or above 1:25E1 = 0x50 (160 °F), cleared below 1:25E3 = 0x46 (140 °F) and in crank; timer 0x17BB (1 s) is held at 0 while it is clear |
| R56 bit 2 | 9:6D06-9:6D15 | 0x17BB above 1:25E2 = 0: warm for 1 s. Run 2: set at 1.038 s |
| R54 bit 6 | 0:7162-0:716E | ECT above 1:36F2 = 72 °F since the start (starts Rc9) |
| R54 bit 3 | 0:9B1E-0:9B41 | one warm-up counted: start temperature below 1:67EE = 0x3C (120 °F) and ECT at or above 1:67F4 = 0x4B (150 °F); counts 0x08AD in keep-alive memory |
| R5F bit 0 | 0:996A-0:9982 | ECT within 1:2638 = 0x2D (90 °F) to 1:2639 = 0x76 (236 °F), no ECT fault, not underspeed; runs the 1 s timer 0x17A0 |

R69 bit 5 with R56 bit 2 also switches the open-loop lambda from the after-start table to the
warm table (9:79F7, `r2-fuel-air.md` section 8).

## 4. The HEGO inputs (0:60B5-0:6233, 9:8C07-9:8C32)

### 4.1 Conversion (FACT)

- Words: 0x01A0 (bank 1, converter code 02) and 0x01A8 (bank 2, code 03), read at 0:6108.
- 1:277E = 00 picks 9:8C1C: value = (word and 0xFFDF) x 0x1AB1 >> 18, negated when bit 5 of the
  word is set. A full word 0xFFC0 gives 1706. (With 1:277E non-zero, 9:8C0F would read an
  inverted word, (0xFFC0 - word) x 0x286C >> 18, and the fast scan 0:2ED2 would use the 8065's
  own converter: another board.)
- The signed value goes to 0x01B0 / 0x01B2. R34 = value + 1:272E - [0x050E + 2n], floored at 0,
  goes to 0x01A2 / 0x01AA (0:6117-0:612B).
- Rich when R34 is above 1:272E (0:615C; 0:66A2 returns 0): bit 7 of R92 (bank 1) or R93
  (bank 2). A change of bit 7 sets bit 6 (switched) and counts 0x122E + n, 0x122D and 0x1230 + n
  (0:616A-0:618F).
- 0x050E holds 1:272E in every run. The block that moves it (0:635D-0:6599: a tracked maximum
  and minimum, a midpoint limited to 1:2780 = -0.55 V .. 1:2782 = 1.0 V) is skipped by
  1:278B = 00 (0:6362).

INFERENCE (strong): the value is 1024 units a volt, so 1:272E = 0x01CD is **0.450 V**, the
word is 39285 counts a volt and a 10-bit reading of 1023 is 1.667 V. Reasons: 461 / 1024 is the
standard switch point; the other constants are round volts in that unit (1:2782 = 1.000 V,
1:2784 = 0.400 V, 1:2786 = 0.300 V); the same code and constants are in FTE1
(`research/05-hardware-io/boards/eec-v/fte1-hego-network-v4r.md`). Bit 5 as a polarity flag of
the converter is INFERENCE from the same note; the low five bits are multiplied in and are worth
under one unit.

### 4.2 What the plant gives today (FACT, run 2)

`[plant.inputs]` has `ego_inverted = true`, 65472 at 0 V and 13094 a volt, rounded to 1. A rich
sensor (0.85 V) gives a word near 0xD460. Bit 5 of that word follows the last 2.4 mV:

| 0x01A0 | 0x01B0 | 0x01A2 | R92 bit 7 |
|---|---|---|---|
| 0xD447 | 0x0588 (+1.38 V) | 0x0588 | rich |
| 0xD462 | 0xFA78 (-1.38 V) | 0 | lean |

A lean sensor gives a word near the top of the range (0xF068 in run 1), read as +1.6 V or
-1.6 V the same way. So the reading does not follow the mixture. In run 1 the lambda words wander between 0x6F00 and 0x7E00 while the plant
sits at lambda 0.92 to 0.97. `ruth_starts_idles_and_closes_the_loop` passes its 0.92 to 1.04
window on that.

The ledger's note for `ego_inverted` (run of 2026-11-25) saw the upright word fail. That word
used 13094 a volt, so 0.85 V read as 0.28 V, always lean: the scale was wrong, not the polarity.

### 4.3 With the word the code expects (experiment, runs 3 to 8)

`ego_inverted = false`, `ego_zero_counts = 0`, `ego_counts_per_volt = 39285`,
`ego_word_step = 64` (the key FTE1's ledger uses for the same converter). Run 3: 0x01A2 reads
0x0366 rich and 0x0132 lean; after the loop closes both lambda words climb from 0x7560 until the
sensors cross at 64 s, then both banks switch (0x122E = 125, 0x122F = 123 at 150 s) and the
plant holds lambda 0.987 to 1.011. Run 6 does the same from a 20 °C start (0.993 to 1.013 from
40 s) and run 8 from -7 °C (0.996 to 1.005 from 75 s).

## 5. The limit cycle (8:539C-8:58D9, task 28)

### 5.1 Per pass (FACT)

1. 8:53A3-8:53DB: which bank follows which sensor, 0x08C6 (section 2.3). A change resets the
   following bank's lambda word to 0x8000 (8:53EF-8:540C).
2. 8:5744: the table positions RBD (function 1:2B44 of RPM) and RBF (1:21E8 of load).
3. 8:5471: state bytes 0x156C / 0x156D = 01 for rich (bit 7 of R92 / R93), FF for lean. 8:5483
   copies them to 0x156E / 0x156F, taking the other bank's when 0x08C6 says so, and puts the
   switched bits in 0x10E1 bits 7 and 6.
4. 8:576A: bias 0x1498 / 0x149A = table 1:2E9C / 1:2EEC x function 1:2B64 of speed >> 7 + the
   keep-alive words 0x08C2 / 0x08C4, limited to 1:4928 = -246 .. 1:4926 = +246.
5. 8:57E0: amplitude 0x14A2 / 0x14A3 = table 1:2B90, or the constant 1:37F3 = 21 at closed-loop
   idle (0x0286 above 0 with 1:37F2 = 01), at least 16 x |bias| / 1:4916, at most 1:48F0 = 0x33.
6. 8:5839: delay, 0x10CC = table 1:2B70 x 1:2290 x cylinders x 32, and the ramp divisor 0x10D0.
7. 8:5420 per bank: with the switched bit, the jump 8:5508; else the ramp 8:55E9. The result
   0x10DC + 2n is limited to 0x06AC .. 0x06B0 (8:5729) and stored in 0x120C + 2n.

### 5.2 Units decided by the code

| Value | Unit | Evidence |
|---|---|---|
| Lambda words 0x120C, 0x120E | 1/32768, 0x8000 = 1.0 | reset value 8:5408; fuel = ... / (word + trim) at 9:76C4-9:76F0 (FACT for the form) |
| Bias 0x1498, 0x149A | 1/8192 lambda, signed | 9:7D1B-9:7D24: target = (0x2000 + bias) << 2, compared with the lambda word (FACT) |
| Amplitude 0x14A2, 0x14A3 | 1/2048 lambda | 8:5445 `shlw R2a,4` makes the jump base in lambda-word counts (FACT). 21 is 0.0103 |
| Direction | state 01 (rich) adds, FF (lean) subtracts | 8:5703-8:5723 (FACT). Run 3: the words rise while 0x01A2 reads 0x0366 |

Bias runs: 0 to 0x13 in the first minute after a 20 °C start, 0 or 1 warm at idle (table 1:2E9C
is 0 except three cells of 17, 13, 9).

### 5.3 Limits and the stuck-sensor timers (FACT)

- 9:7FE3 (each closed pass): 0x06AC + 2n and 0x06B0 + 2n from the adaptive word 0x0890 + 2n and
  the window 1:3EDC = 1:3EDE = 0x2000, the low limit capped at 1:3EDA = 0x6000 and the high limit
  held at or above 1:3ED8 = 0xA000. Runs: 0x6000 and 0xA000 (0.75 and 1.25).
- 0:6613-0:663B: 0x0520 + 2n = low limit + 1:27A8 = 0x03D7, 0x0524 + 2n = high limit - 1:27A8.
- 0:619B-0:61BE: in closed loop, with the lambda word at or beyond one of those, bit 5 of R92 /
  R93 is set and the 1 s timer 0x17DF / 0x17E0 runs; inside them the bit and the timer clear.
  Run 4: bit 5 on both banks 6 s into the closed-throttle overrun.
- 0:6259-0:62A6: when that timer reaches the expected switch time 0x123C + n (from 0:663D,
  capped at 1:3850 = 0x23), 0x08AA + n bit 7 is set (section 2.3).

### 5.4 Entry and idle resets (9:7C8D-9:7DD2, FACT)

- 9:7D5B, each closed pass, per bank: on the first closed pass (R6B bit 0), a lambda word richer
  than the target (0x2000 + bias) << 2 with a lean sensor, or leaner with a rich one, puts the
  bank in a ramp-to-target mode (0x13E8 + n bit 1, direction in bit 0). 8:55F2-8:5633 and
  8:56C5-8:56FD ramp until the word crosses 0x8000, then clear the bit. Run 2: set at 53.856 s,
  cleared at 57.317 s and 57.578 s.
- 9:7D14: caps both lambda words at the target; called on a change of the idle state when
  1:3690 is non-zero (it is 00), with R6F bit 5 when 1:3692 = 01, and on an idle cell change
  when 1:3691 is non-zero (00). R6F bit 5 pulses at 9:88DC (run 4, 116 s; purge code).

### 5.5 The rear sensors and the trim word (FACT)

- 1:273A = 00: 0:60B5-0:60CF zeroes the bank 1 rear value; task 27 (8:4F02) needs RPM above
  1:48FE = 0xFFFC, so the rear-sensor trim never runs.
- 0x159A / 0x159C, the trim added to the lambda word in the fuel division (9:76CC), is written
  only in the alternate mode of 0x1577 bit 7 (8:CF5A): 0 here.

### 5.6 Adaptive fuel: the gate (0:9969-0:99F4, 0:9B45-0:9D04, FACT)

R8B bit 2 lets the cells learn. It needs all of:

| Test | Calibration |
|---|---|
| 1:6810 non-zero | 01 |
| 0x1577 bit 7 clear; no ACT, MAF or TP fault (R7C and 0x8C) | |
| Load 0x1314 at or above | 1:2650 = 0x0A3D (0.08) |
| Closed loop (R60 bit 4 clear); R58 bit 1 clear | |
| Timer 0x17A0 at or above (it runs on R5F bit 0: ECT 90 to 236 °F) | 1:263E = 10 s |
| The change word 0x02CC within | 1:2648 = 0x7FBE |
| ACT above and below | 1:263A = -40 °F, 1:263B = 170 °F |
| TP above closed at or below | 1:2654 = 0x7D00 |
| With 1:3794 = 01: R6F bit 7 clear and the purge duty 0x1112 = 0 | |

Then 0:9C5C counts, per bank, passes with the lambda word outside the target by more than the
dead band 0x16AC (amplitude x 1:2652 / 4 + 1:2640), after 1:264B = 0 switches (1:264A = 1 once
the warm-up count 0x08AD reaches 1:264C = 4), and 0:9CC4 steps the cell (bytes at 0x0B00, the
10 x 9 table of `r2-fuel-air.md` section 6) within 1:2646 = 0x40 .. 1:2647 = 0xC0. The per-bank
word 0x0890 / 0x0892 reads 0x0080 in the runs. INFERENCE: 0x80 = 1.0 (the cell limits are then
0.5 and 1.5). Run 6: R8B bit 2 sets at about 266 s, ten seconds after the ECT byte reaches 0x2D;
0x0890 does not move in the 35 s left.

## 6. Decel fuel shut-off (9:7206-9:7427, FACT for the code, not run)

1:34BB = 01 selects the routines 9:747E, 9:7546 and 9:75DD; 1:34BC = 00 selects the threshold
block at 1:34A8. **Rc3 bit 7 is the cut** (9:73EC-9:7424; it clears 0x0789 at 9:741F). It needs:

| Test | Site | Calibration |
|---|---|---|
| ECT at or above | 9:73F2 | 1:34B8 = 0x2D (90 °F) |
| 0x13CA bit 7 clear | 9:73F8 | UNKNOWN role |
| Then either 0x06D8 bit 0: byte 0x67 bit 0 with RPM at or above | 9:7F5D-9:7F6A | 1:36DC = 0x11F8 (1150 rpm) |
| or all of: 0x06D8 bit 4 clear; Rc3 bit 1 or bit 4; throttle closed; 0x06D8 bit 6 | 9:7406-9:7419 | |
| 0x06D8 bit 6: speed 0x1019 at or above, cleared below | 9:72D2-9:72E7 | 1:34B6 = 0x16, 1:34B9 = 0x13 (11 and 9.5 mph if the byte is 0.5 mph, INFERENCE as `ram.vss`) |
| Rc3 bit 1: R73 bit 4 (in gear), and 0x03AC bit 3, or neither bit 7 nor bit 6 | 9:75BD-9:75D9 | |
| 0x03AC bit 6 (blocks): throttle not closed, or speed at or below 1:34C0 = 0, or RPM at or below | 9:7550-9:7563, 9:75B1 | 1:348A = 0x1068 (1050 rpm) |
| 0x03AC bit 3: 0x06D8 bit 5 (load at or below 1:34A8 = 0x0AE1) and the closed-throttle timer 0x1784 above | 9:7565-9:7576 | 1:34B5 = 0x18 (3 s) |

So entry needs a closed throttle, a gear, speed, RPM above 1050 and a warm engine; the cut ends
when RPM falls to 1050, the speed falls below 1:34B9 or the throttle opens. The entry and exit
RPM by run are **open**: 0x1019 is 0 on the plant (run 5), so 0x03AC bit 6 and 0x06D8 bit 6
block it. The input is the period capture at 0x0C2C that `r2-io-monitors.md` lists for R4.

UNKNOWN: how Rc3 bit 7 stops the injectors. Its readers are 8:5995, 8:9D4D, 9:3236, 9:3FEE,
9:458B and 0:8FB9; none was followed to the cylinder mask 0x0780 or the pulse width.

9:75DD-9:7667 is a separate fuel multiplier 0x06D0 (0x80, 0 or 1:34BF = 0x4D) for gearbox types
3 and below, behind 0x06D8 bit 2; it read 0x80 in every run.

## 7. The phase chain

### 7.1 States, their RAM and their thresholds (FACT unless marked)

| State | RAM | Writer | Threshold |
|---|---|---|---|
| Reset | R5F = 0x84, R60 = 0x10, R69 = 0x40, Rca = 0xFF | the init list, 8:21AB | |
| Pump prime | pump word 0x02E8 = 0x8000 (on value 1:670C) | 0:6C2F-0:6C67 | on while the timer 0x16C6 is below 0x0400, an immediate at 0:6C4E: 1.0 s. Run 9: 0.072 s to 1.062 s |
| No PIP | 0x16C6, word, 1/1024 s, cleared by the PIP handler (0:2920) | 8:4BDF-8:4BF8 | at 0x0333 (an immediate at 8:4BE8: 0.8 s) the RPM word 0x0176 is cleared. Run 10: 9.917 s |
| Crank | R5F bit 7 | set 8:28E3, cleared 8:28CB | set when RPM is below 1:4838 = 0x04B0 (300 rpm). Cleared when RPM is above function 1:492A of ECT (300 rpm at 150 °F and above, 360 rpm at 20 °F and below) for 1:4835 = 2 passes (0x02DE) and 0x14CE is at least 8 (UNKNOWN: what 0x14CE counts). Runs: clear at 0.90 s hot, 0.95 s at -7 °C |
| Flooded-engine crank | none (a compare) | 9:6C1A-9:6C22, 9:6CA2 | in crank with TP above closed at or above 1:3E48 = 0x9600, the crank fuel 0x02CA and the pulse widths are 0 |
| Underspeed | R5F bit 2 | set 8:291F, cleared 8:291A | set at or below function 1:2AF4 of ECT (420 rpm at 150 °F, 360 rpm at 20 °F, 350 rpm at -40 °F); cleared at that + 1:4836 = 0x012C (75 rpm) |
| Time since start | Rc8 (1 s), 0x173A (1/8 s) | 0:7113-0:7115 clear them in crank | |
| After-start fuel | open-loop word 0x15CC, reason 4 | 9:797A-9:79F5 | until R69 bit 5 and R56 bit 2, then the warm table (reason 5) |
| Closed loop | R60 bit 4 clear | section 2 | |
| Throttle | Rca: FF closed, 0 part, 1 wide open; R54 bit 0 = wide open; R5F bit 6 = closed (0:7131) | 8:292A-8:2975 | closed at or below 1:482C = 0x0200 (leaves above 1:482E = 0x02C0); wide open above function 1:494C of RPM (flat 0x7D00) + 1:4830 = 0x0C80 |
| Idle | 0x0286: 1 and 2 closed-loop idle, FF dashpot, 0 off idle | 8:6AB4-8:6B76 | `r2-spark.md` section 3.2. Run 4: FF for 0.9 s after the throttle closes at 3000 rpm, then 2, then 1 at 120 s |
| Wide-open open loop | 0x06DB bit 3 | 9:7F4F | section 2.5 |
| Decel fuel cut | Rc3 bit 7 | 9:741C | section 6 |
| Stall | R5F bit 7 again | 8:28E3 | RPM below 300. Run 10: underspeed 9.055 s, crank 9.105 s, RPM word 0 at 9.917 s, pump off at 10.117 s (1.0 s after the last PIP) |

Keep-alive memory lost is R58 bit 7 (`ATAFF-v4r.md`); the sensor-fault byte is R7C
(`r2-fuel-air.md` section 3).

### 7.2 Onto E4's reader (`src/phase.rs` `read`)

| E4 step | RUTH | Fit |
|---|---|---|
| Self-test (`koeo`, `koer`) | no STI; a test mode over the diagnostic link (R60 bit 1) | not mapped here: the OBD group's |
| Power-up (`putmr` below `tkyon2`) | no counterpart traced | UNKNOWN; role missing (section 8). Settled in R7 (`r7-phases.md`): the power-up timer 0x16CA against 1:4868 = 0x71, A9L's TKYON2 shape |
| Prime, key-on (`cranking`, `no_pip`, `pump`, `putmr` below `pump_timeout`) | R5F bit 7; RPM word 0 or 0x16C6 past 0.8 s; 0x02E9 bit 7; 0x16C6 below 1.0 s | FACT. RUTH tests one timer for both, so `putmr` and `tslpip` are the same entry |
| Clear flood (`wot` in crank) | nearest bit is R54 bit 0 | INFERENCE: R54 bit 0 sets at TP 0x8980, the fuel stops at 0x9600; between them the phase would read clear-flood while RUTH still fuels (section 8) |
| Crank, underspeed | R5F bits 7 and 2 | FACT |
| Stalling (`stalling`) | 0x16C6 at or above 0.8 s while not in crank | FACT; it lasts one pass, since the cleared RPM word sets the crank flag |
| Region (`closed_throttle`, `wide_open`) | Rca below 0, above 0 | FACT: the same shape as A9L's APT |
| Closed loop | R60 bit 4 clear and every chain item passing | FACT |
| After-start (the curve's all-zero row) | function 1:21CC and table 1:363E are the curve and the table, but the table has no all-zero row (last row 0D 0D 06 08 04 00 ...) | the phase is never shown; RUTH's own end of after-start is R69 bit 5 with R56 bit 2 (section 8) |
| Warm-up (`wrmego` clear, or the `warm_up` item failing) | R69 bit 5 | FACT |
| Open loop, with the first failing item's reason | the chain of section 9.3 | reasons INFERENCE |

### 7.3 The chain items and their reasons

The ROM tests three bits. R69 bit 6 is a composite, so the proposed chain lists its parts first,
each a RAM bit the same pass has just written, and ends with the ROM's own three tests. The
first failing item is then the cause, and no item can pass while a ROM test fails.

| Item | Reason | Why this reason |
|---|---|---|
| R69 bit 5 set | `warm_up` | the warm-up gate (it sets 0x06DB bit 7 at 9:6F72 and R5B bit 0); FACT for the role |
| 0x0789 at or above 1:34C6 | `pips` | PIPs since the fuel cut, as A9L's PIP count after fuel returns; INFERENCE |
| 0x06DB bit 3 clear | `throttle` | wide-open throttle by TP; FACT for the role |
| 0x06DB bit 6 clear | `high_load` | what is left of bit 6 is the two load tests (R68 bits 7 and 6); INFERENCE (the speed test R86 bit 1 is off) |
| R69 bit 6 clear | `other` | the ROM's test: the rest of 0x06DB bit 7 (fault records, monitor bits), bit 5 and the catalyst flag R55 bit 2. No E4 reason names a fault or a protection |
| R5B bit 3 clear | `other` | no usable sensor. `ATAFF-v5r.md` gave `air`; RUTH has no air test, so `other` is the honest name |
| R5B bit 0 clear | `warm_up` | the ROM's third test; never the first to fail after item 1 |

## 8. What the generic mechanism cannot express

1. **Three required roles have no counterpart**: `tkyon2` (a power-up delay compared with the
   power-up timer), `ectcnt` (read by nothing in `phase.rs` beyond the load) and `chkair` (a
   thermactor air flag; RUTH's secondary air is off, 1:3851 = 00). `PhaseProfile::from_ledger`
   refuses a profile without them. Needed: these three in `PHASE_OPTIONAL_ROLES`, as `clflg`,
   `egosss` and `egocl1` already are; without `tkyon2` the power-up step is skipped. A stand-in
   entry would be a placeholder passing for an answer, so none is proposed.
2. **After-start** is found from the shape of a table (a row of zeros). RUTH's table does not
   end in one. Needed: an `after_start` predicate in `[phase] predicates`, here
   `{ test = "after_start", clear = "ram.cl_warm" }`.
3. **Clear flood** reads a flag. RUTH compares TP with a calibration word. Needed: a
   `clear_flood` predicate, here `{ test = "clear_flood", a = "ram.tp_rel", cmp = "ge",
   b = "scalar.clear_flood_tp" }`.
4. **The closed-loop gate's timers** show the band timers as the condition. In RUTH they are
   the fallback; the exhaust-temperature path decided every run. The gate would read "timers not
   met" while the loop is closed. Needed, if the display is to be right: the gate taken from a
   flag (`wrmego`) where the ledger says so.
5. **A reason for a sensor fault or a protection.** `other` carries them.
6. **Decel fuel cut** has no phase or region. It shows as open loop with reason `pips`.

## 9. Proposed ledger changes

### 9.1 New `[ram.*]` entries

```toml
[ram.cranking]
name  = "Crank"
addr  = "0x005F"
bit   = 7
label = "FACT"
src   = "r3-closed-loop.md section 7.1: set 8:28E3 below 1:4838, cleared 8:28CB above function 1:492A; runs 1, 8, 10"

[ram.underspeed]
name  = "Underspeed"
addr  = "0x005F"
bit   = 2
label = "FACT"
src   = "r3-closed-loop.md section 7.1: set 8:291F, cleared 8:291A (function 1:2AF4 + 1:4836); runs 1, 10"

[ram.closed_throttle_flag]
name  = "Throttle closed"
addr  = "0x005F"
bit   = 6
label = "FACT"
src   = "r3-closed-loop.md section 7.1: 0:7131 / 0:7140 from Rca bit 7; runs the timer 0x1784"

[ram.engine_warm]
name  = "Engine warm (ECT 160 °F, off below 140 °F)"
addr  = "0x005F"
bit   = 3
label = "FACT"
src   = "r3-closed-loop.md section 3: 9:6CEB-9:6CFC, 1:25E1 and 1:25E3"

[ram.warm_time_met]
name  = "Engine warm for the time 1:25E2"
addr  = "0x0056"
bit   = 2
label = "FACT"
src   = "r3-closed-loop.md section 3: 9:6D06-9:6D15; run 2 sets it at 1.038 s"

[ram.cl_warm]
name  = "Warm enough for closed loop"
addr  = "0x0069"
bit   = 5
label = "FACT"
src   = "r3-closed-loop.md section 2.2: 9:6CE0 / 9:6CE5; runs 2, 6, 8 (53.9 s, 28.3 s, 61.0 s)"

[ram.ol_request]
name  = "Open-loop request"
addr  = "0x0069"
bit   = 6
label = "FACT"
src   = "r3-closed-loop.md section 2.5: 9:7026 / 9:702B from 0x06DB bits 7, 6, 5 and R55 bit 2; tested 9:7112"

[ram.hego_none_usable]
name  = "No usable HEGO"
addr  = "0x005B"
bit   = 3
label = "FACT"
src   = "r3-closed-loop.md section 2.3: 9:6E2A-9:6E53; tested 9:7115"

[ram.cl_not_warm]
name  = "Sensors usable, not warm enough"
addr  = "0x005B"
bit   = 0
label = "FACT"
src   = "r3-closed-loop.md section 2.4: 9:6E56-9:6E5F; tested 9:7118"

[ram.ol_flags]
name   = "Open-loop request flags (bit 7 inhibit, 6 load and throttle, 5 timers, 3 wide open)"
addr   = "0x06DB"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-closed-loop.md section 2.5: 9:6F44-9:7004, bit 3 at 9:7F4F"

[ram.ol_wide_open]
name  = "Wide-open throttle open loop"
addr  = "0x06DB"
bit   = 3
label = "FACT"
src   = "r3-closed-loop.md section 2.5: 9:7F4C; run 4 at 87.766 s"

[ram.ol_load]
name  = "Load or throttle open loop"
addr  = "0x06DB"
bit   = 6
label = "FACT"
src   = "r3-closed-loop.md section 2.5: 9:6FD8; run 4"

[ram.ol_inhibit]
name  = "Closed loop inhibited (warm-up, fuel cut, faults)"
addr  = "0x06DB"
bit   = 7
label = "FACT"
src   = "r3-closed-loop.md section 2.5: 9:6FA5; set from reset until R69 bit 5 in every run"

[ram.pips_since_fuel_cut]
name   = "PIPs since the decel fuel cut"
addr   = "0x0789"
width  = "byte"
signed = false
scale  = 1
unit   = "PIPs"
label  = "FACT"
field_labels = { name = "INFERENCE" }
src    = "r3-closed-loop.md sections 2.5, 6: counted 0:29DB, cleared 9:741F, compared with 1:34C6 at 9:6F51; 0xFF in every run"

[ram.decel_fuel_cut]
name  = "Decel fuel cut"
addr  = "0x00C3"
bit   = 7
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r3-closed-loop.md section 6: 9:73EC-9:7424; not reached by a run (the plant does not drive vehicle speed)"

[ram.tcstrt]
name   = "Start temperature"
addr   = "0x02DF"
width  = "byte"
signed = true
scale  = 2
unit   = "°F"
label  = "FACT"
field_labels = { name = "INFERENCE" }
src    = "r3-closed-loop.md section 2.2: band test 9:806E-9:8081, X of 1:5516 at 9:6CC3; runs read 0x5F after an 88 °C start, 0x22 at 20 °C, 0x09 at -7 °C. The writer is not traced"

[ram.atmr2]
name   = "Time since ECT passed 1:36F2"
addr   = "0x00C9"
width  = "byte"
signed = false
scale  = 1
unit   = "s"
label  = "FACT"
src    = "r3-closed-loop.md section 2.2: copy of timer 0x17CF (0:7325), which runs on R54 bit 6 (0:7162-0:716E); run 6"

[ram.time_since_start_fine]
name   = "Time since start"
addr   = "0x173A"
width  = "word"
signed = false
scale  = 0.125
unit   = "s"
label  = "FACT"
src    = "r2-fuel-air.md section 2.1; r3-closed-loop.md section 2.2: compared with 1:5516 at 9:6CD0; run 8 closes at 0x01E0"

[ram.time_since_pip]
name   = "Time since the last PIP"
addr   = "0x16C6"
width  = "word"
signed = false
scale  = "1/1024"
unit   = "s"
label  = "FACT"
src    = "r3-closed-loop.md section 7.1: timer list 1:8394 (free, 1/1024 s), cleared by the PIP handler 0:2920; tested 8:4BE8 and 0:6C4E; runs 9, 10"

[ram.pump]
name  = "Fuel pump commanded"
addr  = "0x02E9"
bit   = 7
label = "FACT"
src   = "r3-closed-loop.md section 7.1: the high bit of the duty word 0x02E8 (0:6C67), on value 1:670C = 0x8000; runs 9, 10"

[ram.wot]
name  = "Wide-open throttle"
addr  = "0x0054"
bit   = 0
label = "FACT"
src   = "r3-closed-loop.md section 7.1: set 8:2965 with Rca = 1, cleared 8:296C, 8:2972; run 4"

[ram.tp_rel]
name   = "TP above closed"
addr   = "0x017A"
width  = "word"
signed = false
scale  = 1
unit   = "A/D counts x 64"
label  = "FACT"
field_labels = { unit = "INFERENCE" }
src    = "r3-closed-loop.md section 7.1: compared at 8:292D-8:295C, 9:6C1F, 9:7E8A; run 4 reads 0x3640 at 30 % and 0xB500 wide open"

[ram.warm_up_counted]
name  = "Warm-up counted this run"
addr  = "0x0054"
bit   = 3
label = "FACT"
src   = "r3-closed-loop.md section 3: 0:9B1E-0:9B41 (start below 1:67EE, ECT at or above 1:67F4), counts 0x08AD"

[ram.kam_lost]
name  = "Keep-alive memory lost"
addr  = "0x0058"
bit   = 7
label = "FACT"
src   = "research/02-processors/8065/v2-groundwork/ATAFF-v4r.md (task 1, 8:265B); read at 8:539C, 0:609A, 0:6343"

[ram.sensor_faults]
name   = "Sensor faults (bit 7 ACT, 6 barometric not learned, 5 ECT, 4 EGR feedback, 3 MAF, 2 TP)"
addr   = "0x007C"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r2-fuel-air.md section 3 (writers 8:36B0, 8:3888, 8:3267, 8:47D5, 0:7A40, 8:3329)"

[ram.hego1_volts]
name   = "HEGO bank 1"
addr   = "0x01A2"
width  = "word"
signed = false
scale  = "1/1024"
unit   = "V"
label  = "FACT"
field_labels = { unit = "INFERENCE" }
src    = "r3-closed-loop.md section 4.1: 0:6117-0:612B; 1024 a volt from 1:272E = 0x01CD = 0.450 V; run 3 reads 0x0366 rich, 0x0132 lean"

[ram.hego2_volts]
name   = "HEGO bank 2"
addr   = "0x01AA"
width  = "word"
signed = false
scale  = "1/1024"
unit   = "V"
label  = "FACT"
field_labels = { unit = "INFERENCE" }
src    = "as ram.hego1_volts"

[ram.hego1_rich]
name  = "HEGO bank 1 rich"
addr  = "0x0092"
bit   = 7
label = "FACT"
src   = "r3-closed-loop.md section 4.1: 0:615C-0:6191; bit 6 = switched, bit 5 = lambda at a limit (0:61BB)"

[ram.hego2_rich]
name  = "HEGO bank 2 rich"
addr  = "0x0093"
bit   = 7
label = "FACT"
src   = "as ram.hego1_rich"

[ram.hego1_switches]
name   = "HEGO switches, bank 1"
addr   = "0x122E"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-closed-loop.md section 4.1: 0:617D-0:6182, stops at 0xFF; run 3 reads 125 after 96 s closed"

[ram.hego2_switches]
name   = "HEGO switches, bank 2"
addr   = "0x122F"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "as ram.hego1_switches; run 3 reads 123"

[ram.hego1_not_switching]
name  = "HEGO bank 1 did not switch at a lambda limit"
addr  = "0x08AA"
bit   = 7
label = "FACT"
src   = "r3-closed-loop.md sections 2.3, 5.3: set 0:6296, cleared 0:62A3 after two switches; keep-alive"

[ram.hego2_not_switching]
name  = "HEGO bank 2 did not switch at a lambda limit"
addr  = "0x08AB"
bit   = 7
label = "FACT"
src   = "as ram.hego1_not_switching"

[ram.hego_source]
name   = "Sensor each bank follows (0 own, 1 both on bank 2's, 2 both on bank 1's)"
addr   = "0x08C6"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-closed-loop.md section 2.3: 8:53A3-8:53DB; 0 in the runs"

[ram.hego_bias1]
name   = "Lambda bias, bank 1"
addr   = "0x1498"
width  = "word"
signed = true
scale  = 0.0001220703125
unit   = "lambda"
label  = "FACT"
src    = "r3-closed-loop.md section 5.2: target = (0x2000 + bias) << 2 at 9:7D1B; written 8:5792-8:57DA"

[ram.hego_bias2]
name   = "Lambda bias, bank 2"
addr   = "0x149A"
width  = "word"
signed = true
scale  = 0.0001220703125
unit   = "lambda"
label  = "FACT"
src    = "as ram.hego_bias1"

[ram.hego_amplitude1]
name   = "Limit-cycle amplitude, bank 1"
addr   = "0x14A2"
width  = "byte"
signed = false
scale  = 0.00048828125
unit   = "lambda"
label  = "FACT"
src    = "r3-closed-loop.md section 5.2: x 16 into lambda-word counts at 8:5445; 21 at closed-loop idle (1:37F3), run 2"

[ram.lambse_min1]
name   = "Lambda low limit, bank 1"
addr   = "0x06AC"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = "lambda"
label  = "FACT"
src    = "r3-closed-loop.md section 5.3: 9:805A, applied 8:5736; 0x6000 in the runs"

[ram.lambse_max1]
name   = "Lambda high limit, bank 1"
addr   = "0x06B0"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = "lambda"
label  = "FACT"
src    = "r3-closed-loop.md section 5.3: 9:805F, applied 8:572A; 0xA000 in the runs, reached in run 4"

[ram.adaptive1]
name   = "Adaptive fuel, bank 1"
addr   = "0x0890"
width  = "word"
signed = false
scale  = 0.0078125
unit   = ""
label  = "INFERENCE"
src    = "r3-closed-loop.md section 5.6: fuel multiplier at 9:76B6, written 0:9E87; 0x0080 in the runs, read as 1.0 from the cell limits 0x40 and 0xC0; 0x0100 before the first start"

[ram.adaptive2]
name   = "Adaptive fuel, bank 2"
addr   = "0x0892"
width  = "word"
signed = false
scale  = 0.0078125
unit   = ""
label  = "INFERENCE"
src    = "as ram.adaptive1 (0:9E8B)"

[ram.adaptive_learning]
name  = "Adaptive fuel learning"
addr  = "0x008B"
bit   = 2
label = "FACT"
src   = "r3-closed-loop.md section 5.6: 0:9986-0:99F1; run 6 sets it at about 266 s"
```

### 9.2 New `[scalar.*]` entries

```toml
[scalar.cl_exhaust_temp]
name      = "Closed loop: exhaust temperature needed"
addr      = "1:0x25E6"
width     = "word"
signed    = true
scale     = 0.125
unit      = "°F"
reference = 6800
label     = "FACT"
field_labels = { unit = "INFERENCE" }
src       = "r3-closed-loop.md section 2.2: 9:6CBD; runs 2 and 6 close as 0x1152 passes it"

[scalar.cthigh]
name      = "Closed-loop timers: hot start temperature"
addr      = "1:0x36EB"
width     = "byte"
signed    = true
scale     = 2
unit      = "°F"
reference = 75
label     = "FACT"
src       = "r3-closed-loop.md section 2.2: 9:8072 (`jlt`)"

[scalar.ctlow]
name      = "Closed-loop timers: cold start temperature"
addr      = "1:0x36EC"
width     = "byte"
signed    = true
scale     = 2
unit      = "°F"
reference = 27
label     = "FACT"
src       = "r3-closed-loop.md section 2.2: 9:807D (`jle`)"

[scalar.cl_timers]
name      = "Closed-loop timers: hot; mid, mid after 72 °F; cold, cold after 72 °F"
addr      = "1:0x25DC"
width     = "byte"
signed    = false
count     = 5
scale     = 1
unit      = "s"
label     = "FACT"
src       = "r3-closed-loop.md section 2.2: 9:8078-9:8095 on the pointer loaded at 9:6CD6; bytes 3C A0 00 FA 02"

[scalar.atmr2_ect]
name      = "ECT that starts the second closed-loop timer"
addr      = "1:0x36F2"
width     = "byte"
signed    = true
scale     = 2
unit      = "°F"
reference = 36
label     = "FACT"
src       = "r3-closed-loop.md section 2.2: 0:7162"

[scalar.warm_ect_on]
name      = "Engine warm: ECT on"
addr      = "1:0x25E1"
width     = "byte"
signed    = true
scale     = 2
unit      = "°F"
reference = 80
label     = "FACT"
src       = "r3-closed-loop.md section 3: 9:6CEB; off at 1:25E3 = 0x46, time 1:25E2 = 0 s"

[scalar.stall_time]
name      = "No PIP: time before the RPM word is cleared"
addr      = "8:0x4BE9"
width     = "word"
signed    = false
scale     = "1/1024"
unit      = "s"
reference = 819
label     = "FACT"
src       = "r3-closed-loop.md section 7.1: the immediate of `cmpw R26,333` at 8:4BE8 (a code constant, not calibration); run 10"

[scalar.pump_prime]
name      = "Fuel pump: time on with no PIP"
addr      = "0:0x6C4F"
width     = "word"
signed    = false
scale     = "1/1024"
unit      = "s"
reference = 1024
label     = "FACT"
src       = "r3-closed-loop.md section 7.1: the immediate of `cmpw R24,400` at 0:6C4E (a code constant); runs 9, 10"

[scalar.crank_reentry_rpm]
name      = "Crank below this RPM"
addr      = "1:0x4838"
width     = "word"
signed    = false
scale     = 0.25
unit      = "rpm"
reference = 1200
label     = "FACT"
src       = "r3-closed-loop.md section 7.1: 8:28DD; run 10"

[scalar.underspeed_hysteresis]
name      = "Underspeed: RPM above the curve to clear"
addr      = "1:0x4836"
width     = "word"
signed    = false
scale     = 0.25
unit      = "rpm"
reference = 300
label     = "FACT"
src       = "r3-closed-loop.md section 7.1: 8:2911"

[scalar.clear_flood_tp]
name      = "Crank: TP above closed that stops the fuel"
addr      = "1:0x3E48"
width     = "word"
signed    = false
scale     = 1
unit      = "A/D counts x 64"
reference = 38400
label     = "FACT"
field_labels = { unit = "INFERENCE" }
src       = "r3-closed-loop.md section 7.1: 9:6C1A-9:6C22, 9:6CA2-9:6CB2; not run"

[scalar.closed_tp]
name      = "Throttle closed at or below this TP above closed"
addr      = "1:0x482C"
width     = "word"
signed    = false
scale     = 1
unit      = "A/D counts x 64"
reference = 512
label     = "FACT"
field_labels = { unit = "INFERENCE" }
src       = "r3-closed-loop.md section 7.1: 8:292D; leaves closed above 1:482E = 0x02C0; wide open above function 1:494C + 1:4830 = 0x0C80"

[scalar.hego_switch_point]
name      = "HEGO switch point"
addr      = "1:0x272E"
width     = "word"
signed    = true
scale     = "1/1024"
unit      = "V"
reference = 461
label     = "FACT"
field_labels = { unit = "INFERENCE" }
src       = "r3-closed-loop.md section 4.1: 0:6117, 0:614C; 0.450 V"

[scalar.hego_idle_amplitude]
name      = "Limit-cycle amplitude at closed-loop idle"
addr      = "1:0x37F3"
width     = "byte"
signed    = false
scale     = 0.00048828125
unit      = "lambda"
reference = 21
label     = "FACT"
src       = "r3-closed-loop.md section 5.1: 8:57E0-8:57F0, used while 1:37F2 = 01; run 2"

[scalar.lambse_low_limit]
name      = "Lambda low limit cap"
addr      = "1:0x3EDA"
width     = "word"
signed    = false
scale     = 0.000030517578125
unit      = "lambda"
reference = 24576
label     = "FACT"
src       = "r3-closed-loop.md section 5.3: 9:8042-9:8049"

[scalar.lambse_high_limit]
name      = "Lambda high limit floor"
addr      = "1:0x3ED8"
width     = "word"
signed    = false
scale     = 0.000030517578125
unit      = "lambda"
reference = 40960
label     = "FACT"
src       = "r3-closed-loop.md section 5.3: 9:804E-9:8055; reached in run 4"

[scalar.cl_pips_after_cut]
name      = "Closed loop: PIPs needed after the fuel cut"
addr      = "1:0x34C6"
width     = "byte"
signed    = false
scale     = 1
unit      = "PIPs"
reference = 1
label     = "FACT"
src       = "r3-closed-loop.md section 2.5: 9:6F56"

[scalar.ol_load_time]
name      = "High load: time before open loop, warm"
addr      = "1:0x32E3"
width     = "byte"
signed    = false
scale     = 0.125
unit      = "s"
reference = 32
label     = "FACT"
src       = "r3-closed-loop.md section 2.5: 9:6FCB against the timer 0x175E; the cold path's time 1:32E2 = 0"

[scalar.dfso_min_rpm]
name      = "Decel fuel cut: RPM floor"
addr      = "1:0x348A"
width     = "word"
signed    = false
scale     = 0.25
unit      = "rpm"
reference = 4200
label     = "FACT"
src       = "r3-closed-loop.md section 6: 9:755E; not run"

[scalar.dfso_min_speed]
name      = "Decel fuel cut: vehicle speed on"
addr      = "1:0x34B6"
width     = "byte"
signed    = false
scale     = 0.5
unit      = "mph"
reference = 22
label     = "FACT"
field_labels = { unit = "INFERENCE" }
src       = "r3-closed-loop.md section 6: 9:72D6 (block 1:34A8 + 0x0E); off below 1:34B9 = 0x13; not run"

[scalar.dfso_min_ect]
name      = "Decel fuel cut: ECT floor"
addr      = "1:0x34B8"
width     = "byte"
signed    = true
scale     = 2
unit      = "°F"
reference = 45
label     = "FACT"
src       = "r3-closed-loop.md section 6: 9:73F2 (block 1:34A8 + 0x10); not run"

[scalar.adaptive_enable]
name      = "Adaptive fuel enable"
addr      = "1:0x6810"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 1
label     = "FACT"
src       = "r3-closed-loop.md section 5.6: 0:998C"

[scalar.adaptive_warm_time]
name      = "Adaptive fuel: time in the ECT window"
addr      = "1:0x263E"
width     = "word"
signed    = false
scale     = 1
unit      = "s"
reference = 10
label     = "FACT"
src       = "r3-closed-loop.md section 5.6: 0:99B5 against the timer 0x17A0 (ECT window 1:2638 = 90 °F to 1:2639 = 236 °F); run 6"
```

### 9.3 The `[phase]` block

It loads only once section 8 item 1 is done (the three roles marked absent).

```toml
[phase]
cranking      = "ram.cranking"            # FACT   8:28E3 / 8:28CB
underspeed    = "ram.underspeed"          # FACT   8:291F / 8:291A
rpmx4         = "ram.rpmx4"               # FACT   0x0176, cleared 8:4BF8
putmr         = "ram.time_since_pip"      # FACT   0:6C4A: the pump test reads the PIP timer; RUTH has no separate power-up timer in it
# tkyon2      absent: no power-up delay traced (UNKNOWN)                      -- section 8 item 1
tslpip        = "ram.time_since_pip"      # FACT   0x16C6, cleared 0:2920
pump_timeout  = "scalar.pump_prime"       # FACT   0:6C4E, 1.0 s; run 9
pump          = "ram.pump"                # FACT   0:6C67; runs 9, 10
vpiptm        = "scalar.stall_time"       # FACT   8:4BE8, 0.8 s; run 10
# ectcnt      absent: no counterpart, and the reader does not use it          -- section 8 item 1
apt           = "ram.throttle_mode"       # FACT   Rca: FF, 0, 1 (8:292A-8:2975)
wot           = "ram.wot"                 # INFERENCE for the clear-flood use: R54 bit 0 sets at 0x8980, the fuel stops at 1:3E48 = 0x9600 (section 8 item 3)
atmr1         = "ram.time_since_start"    # FACT   Rc8, 9:8078
atmr2         = "ram.atmr2"               # FACT   Rc9, 9:8089
tcstrt        = "ram.tcstrt"              # FACT   9:806E
olflg         = "ram.open_loop"           # FACT   9:7124 / 9:7161; no closed-loop flag, so closed = this clear and the chain passing
wrmego        = "ram.cl_warm"             # FACT   R69 bit 5 (9:6CE0)
# chkair      absent: no air test in the chain; secondary air is off (1:3851) -- section 8 item 1
cthigh        = "scalar.cthigh"           # FACT   9:8072
ctlow         = "scalar.ctlow"            # FACT   9:807D
cl_timers     = "scalar.cl_timers"        # FACT   9:8078-9:8095; the fallback path (section 8 item 4)
fn018         = "function.f_21cc"         # FACT   9:797A-9:79F5: row of the after-start table by time since start
startup_table = "table.t_363e"            # FACT   the after-start table; it has no all-zero row, so the phase is never shown (section 8 item 2)
iscflg        = "ram.idle_state"          # FACT   0x0286: 0, 1, 2, FF (8:6AB4-8:6B76)
fmem          = "ram.sensor_faults"       # INFERENCE for the fit: R7C is RUTH's sensor-fault byte
warm_up       = "ram.warm_up_counted"     # FACT   0:9B36
kam_error     = "ram.kam_lost"            # FACT   R58 bit 7
# What the reader asks of RAM. No koeo or koer item: RUTH has no STI self-test (the OBD group's).
predicates = [
  { test = "no_pip",          a = "ram.rpmx4", cmp = "eq", b = 0 },                                # 8:4BF8 clears it
  { test = "no_pip",          a = "ram.time_since_pip", cmp = "ge", b = "scalar.stall_time" },     # 8:4BE8 (jnc)
  { test = "stalling",        a = "ram.time_since_pip", cmp = "ge", b = "scalar.stall_time" },     # 8:4BE8
  { test = "closed_throttle", a = "ram.throttle_mode", cmp = "lt", b = 0 },                        # 8:2969
  { test = "wide_open",       a = "ram.throttle_mode", cmp = "gt", b = 0 },                        # 8:2962
]
# The closed-loop tests of 9:7101. The ROM tests the last three; the first four are the parts
# of R69 bit 6, written in the same pass (9:6CB8-9:702E), so the first to fail names the cause.
chain = [
  { reason = "warm_up",   need  = "ram.cl_warm" },                                                              # 9:6F72 (R69 bit 5)
  { reason = "pips",      a = "ram.pips_since_fuel_cut", cmp = "ge", b = "scalar.cl_pips_after_cut" },         # 9:6F51-9:6F5B (jnc)
  { reason = "throttle",  clear = "ram.ol_wide_open" },                                                         # 9:6FD5 (0x06DB bit 3)
  { reason = "high_load", clear = "ram.ol_load" },                                                              # 9:6FB0-9:6FD8 (0x06DB bit 6)
  { reason = "other",     clear = "ram.ol_request" },                                                           # 9:7112
  { reason = "other",     clear = "ram.hego_none_usable" },                                                     # 9:7115
  { reason = "warm_up",   clear = "ram.cl_not_warm" },                                                          # 9:7118
]
```

### 9.4 Edits to existing entries

`[plant.inputs]` (four values; for R4 and R5, since they change what the plant drives):

```toml
ego_inverted         = { v = false, label = "FACT", src = "r3-closed-loop.md section 4.1: above the switch point 1:272E the code sets bit 7 of R92 / R93 = rich (0:615C), and rich makes the lambda word rise (8:571B); run 3" }
ego_zero_counts      = { v = 0, label = "FACT", src = "r3-closed-loop.md section 4.1: the conversion 9:8C1C-9:8C32 has no offset" }
ego_counts_per_volt  = { v = 39285, label = "INFERENCE", src = "r3-closed-loop.md section 4.1: value = word x 0x1AB1 >> 18 at 1024 a volt (1:272E = 0x01CD = 0.450 V, 1:2782 = 1.000 V); a 10-bit reading of 1023 is 1.667 V" }
ego_word_step        = { v = 64, label = "FACT", src = "r3-closed-loop.md section 4.1: bit 5 of the word negates the value (9:8C2D), so the word is a 10-bit reading x 64 with its low six bits clear; run 2 shows the sign flipping on a 16-bit word" }
```

`[signals] ego1`, `ego2`: label FACT for "upstream, bank 1 / bank 2": the limit cycle of bank n
reads R92 + n from word 0x01A0 + 8n (0:6108, 8:5471) and run 3 closes both banks on them.

`[ram.lambse1]`, `[ram.lambse2]`: label FACT; `src` gains "r3-closed-loop.md section 5.2: 0x8000
= 1.0 from the reset value 8:5408 and the fuel division 9:76C4; limited to 0x06AC .. 0x06B0 at
8:5729; run 3".

`[ram.open_loop]`: `src` gains "r3-closed-loop.md section 2.1: three tests 9:7112-9:7118; set by
the reset list 8:21AB; runs 2, 4, 6, 8".

`[ram.idle_state]`: name "Idle state (0 off idle, 1 and 2 closed-loop idle, FF dashpot)"; label
FACT for the values (run 4: FF, 2, 1).

`[function.f_36c0]`: name "Wide-open open loop: TP above closed vs RPM"; y_unit "A/D counts x
64"; note "9:7E81-9:7E8F: TP above closed (0x017A) above Y sets 0x03AB bit 7, which sets 0x06DB
bit 3 and opens the loop (9:7F4C); flat 0x7D00. Run 4."

`[function.load_thr_ect]` (1:32FA): name "Open loop at once: load vs ECT"; note "9:6D5D-9:6D82:
load 0x1316 at or above Y sets R68 bit 7, which sets 0x06DB bit 6 with no delay (1:32E2 = 0);
0.85 at 80 °F and below, 1.0 at 100 °F and above."

`[function.load_thr_rpm_r60]` (1:3316): name "Open loop after 4 s: load vs RPM"; note
"9:6D85-9:6DB2: load at or above Y sets R60 bit 7; with the warm flag R56 bit 2 that is R68
bit 6, which opens the loop after 1:32E3 = 4 s (9:6FC1-9:6FD0). Its consumer is now traced."

`[function.t32_fn_5516]` (1:5516): name "Closed loop: time since start needed vs start
temperature"; x_scale 2, x_unit "°F" (X is 0x02DF, the start temperature byte, 9:6CC3); note
"9:6CC7-9:6CD4, with 0x1152 above 1:25E6. Run 8 closes at Y = 0x01E0."

`[function.run_rpm_ect]` (1:492A), `[function.underspeed_rpm_ect]` (1:2AF4): label FACT for the
role (8:28A7-8:28B6, 8:2904-8:291A; runs 1, 8, 10).

`[function.f_21cc]`, `[table.t_363e]`: no change; they are the `fn018` and `startup_table` of
the `[phase]` block.

## Still open

1. **Decel fuel cut by run**: entry and exit RPM, and how Rc3 bit 7 reaches the injectors. It
   waits for the vehicle-speed capture (0x0C2C) on the plant.
2. **`[phase]` cannot load** until `tkyon2`, `ectcnt` and `chkair` may be absent (section 8).
   Whether RUTH has a power-up delay at all is UNKNOWN: the boot and task 1 were not read for it.
3. **`tests/ruth.rs` closes its loop on a sign that flips by chance.** The four `[plant.inputs]`
   values of section 9.4 fix the input; the test's windows then want a re-read (run 3: lambda
   0.987 to 1.011 from 66 s; the open-loop reading before it is 0.79 to 0.89).
4. **Writers not found**: bit 1 of bytes 0x72 and 0x73 (sensor unusable), R70 bit 0, byte 0x76
   bit 7, 0x03BD bit 0, 0x1097 bit 6, 0x13CA bit 7, the start temperature 0x02DF, the counter
   0x14CE of the crank exit.
5. **The plant's fuel against RUTH's**: in closed loop the lambda words settle near 0x8400 warm
   and 0x6600 at -3 °C, and at wide-open throttle the plant reads lambda 1.11 against a
   commanded 0.83. That is fuel scaling (R2's open item, R5), not the loop.
6. **Clear flood** and the **adaptive cell step** were traced, not run (no cranking run at wide
   throttle; run 6 ends 35 s after the learning flag sets).
7. **The test mode R60 bit 1** as a `koeo` or `koer` predicate: with the OBD group.
8. **Units**: 0x0890 (0x80 = 1.0 is INFERENCE), the expected switch time 0x123C and the delay
   byte 0x1236, TP above closed (read as counts x 64 from 0x3640 at 30 % throttle).
