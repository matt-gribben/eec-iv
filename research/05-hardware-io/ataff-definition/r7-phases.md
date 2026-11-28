# RUTH (ATAFF) R7: the power-up and after-start phases

2026-11-28, RUTH full build step R7 (`emulator/docs/plans/ruth-full-build.md`), traced by a
subagent and reviewed before it was applied. Labels as the other notes: FACT = code bytes or a
run; INFERENCE = reasoned, with what would confirm it; UNKNOWN = not found, bounded by the code.
Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`. Runs on the engine
plant through `eec-bench` with the session's own start; none writes the module's memory or holds
a plant input. The ledger entries, the generic `after_start` predicate and the strategy-neutral
`cold-start-key.routine` (the owner's choice, section 4) were applied with this note; the run
names below are the trace's own.

## 1. Summary

1. **RUTH has a power-up delay, and it is A9L's TKYON2 to the byte.** The timer 0x16CA counts
   1/1024 s from the boot; the start-ECT and start-ACT averaging wait until it passes 1:4868 =
   0x0071 (110 ms); 0x14CE counts the eight start-ECT samples, and the crank flag cannot clear
   until all eight are in. Same code shape and value as A9L 3910-392B (Putmr, TKYON2 0x9482 =
   0x71, Ectcnt). FACT. R3 section 8 item 1 ("no counterpart") is withdrawn: `tkyon2`, `putmr`
   and `ectcnt` all map.
2. **RUTH's after-start is its fuel path select at 9:7972.** The open-loop lambda word 0x15CC
   comes from the after-start path (reason 4: the cell of 1:363E by time since start, subtracted)
   while R69 bit 5 or R56 bit 2 is clear, and from the warm path (reason 5) once both are set.
   FACT. The table has no all-zero row, so the generic rule cannot see it; a new optional
   predicate `after_start` expresses it from two traced bits.
3. **RUTH's warm-up wait lies inside its after-start, by construction.** R69 bit 5 is both the
   closed-loop warm gate (the chain's first item) and half of the path select. So whenever the
   tracker would show warm-up (R69 bit 5 clear), RUTH is on its after-start path. Runs: the
   after-start cell is still non-zero when the loop closes, after an 85 °C start and after a
   -7 °C start. With the predicate, RUTH reads crank, underspeed, after-start, closed loop; it
   never reads warm-up. ANY1 shows the same overlap (`ANY1.md` §11.6: 6 counts of enrichment left
   when its loop closes).

## 2. Power-up

### 2.1 The code (FACT)

| Site | What |
|---|---|
| timer list 1:8394 (`tools/r2_timers.py`) | 0x16CA: word, base R3C (1/1024 s), counts up, free running |
| 0:7304-0:730E | an up timer saturates: on carry it is cleared and decremented to 0xFFFF (64 s) |
| 8:2145-8:2194 via 8:24D5 | the boot clears 0x1000-0x17EB (`ATAFF-v4r.md`), so 0x16CA, 0x14CE and 0x1224 start at 0 |
| listings, all banks | no store to 0x16CA; readers 0:4A28, 0:567B, 0:6CDA, 0:6D4D, 8:36F0, 8:396C, 8:7413, 8:7FCD, 8:8157, 8:C898 |
| 8:3963-8:3996 | start ECT: while 0x14CE < 8 and 0x16CA > 1:4868 (`jleu` 8:3974), add Rc5 x 32 to 0x1224 and count 0x14CE; while counting, 0x02DF = Rc5; with 8, 0x02DF = high byte of 0x1224 |
| 8:36E7-8:3714 | start ACT 0x122C: the same, sum 0x14CA, gated by the same 0x14CE and 1:4868 |
| 8:C886-8:C8B2 | a third average (0x12B0 into [0x1200], count 0x14D4) behind the same 1:4868 (what 0x12B0 is: not traced) |
| 8:28B8-8:28CB | crank exit needs 0x14CE >= 8 (`cmpb R24=8,[0x14CE]; jgtu`) and 0x02DE >= 1:4835 |
| 8:28E3-8:28FC | crank entry from running clears 0x14CE, 0x1224, 0x14CA and [0x1200] |
| 1:4868 | 0x0071 = 113 counts = 110 ms |

A9L (`emulator/testdata/A9L_lst.txt`): 3910-3918 `Putmr > TKYON2 [0x9482]`, 391A-392B Ectcnt to 8
and Tcstrl += ECT/8; 3799 crank exit needs Ectcnt; 37BB crank entry clears Ectcnt. RUTH is the
same routine. This also settles R3's UNKNOWN "what 0x14CE counts" (section 7.1, crank row).

The strategy's power-up state is therefore: from the boot until 0x16CA passes 1:4868 it holds off
its start-temperature sampling, and so its crank exit. That is the generic `tkyon2` role
(`ignition-switch.md` §3.2 step 4). RUTH's fuel pump turns on inside this window (0.072 s, R3 run
9), as A9L's does; the reader shows power-up first by its order.

### 2.2 Runs

- Run P1 (`key off; wait 2; key on`, 85 °C, 10 ms reads): 0x16CA = 0 until 2.035 s (the boot),
  then 0x22, 0x58, 0x86 at 2.04, 2.09, 2.14 s (one step per pass of the timer walk, about 45 ms);
  0x14CE = 1 at 2.17 s, 3 at 2.26 s; 0x02DF = Rc5 = 0x5C meanwhile; pump bit from 2.08 s. FACT.
- Run P2, key-start with `ph-corpus-a`: power-up 5.001-5.132 s, prime 5.132-6.038 s, key-on
  6.038 s, crank 7.547 s. Before (the committed ledger): unpowered, warm-up (one sample: the
  first sample of a fresh boot, when R5F is still 0), key-on, prime, key-on. FACT.
- Run P3 (`key on; wait 2; start; wait 8; stop; wait 4`, 85 °C): committed ledger: warm-up,
  key-on, prime, key-on, **prime** 2.385 s (the first PIPs of the crank, pump on), crank, ...,
  after the stall crank, **prime**, key-on. Proposed: power-up, prime, key-on, crank, ..., after
  the stall crank, key-on. With `putmr` = 0x16CA the prime is the power-up prime only and the
  pump's run-on after PIPs reads key-on with the pump lit, which is the design's rule
  (`ignition-switch.md` §3.2 step 5). FACT (runs).

### 2.3 Profile entries

`putmr` moves from 0x16C6 (time since PIP) to 0x16CA. At power-up the two are equal (both cleared
by the boot, no PIP yet), so the prime reads the same; they part only after PIPs, where the reader
wants the power-up timer. RUTH's pump test itself reads 0x16C6 (0:6C4A); `tslpip` keeps it.

```toml
[ram.power_up_timer]
name   = "Time since power-up"
addr   = "0x16CA"
width  = "word"
signed = false
scale  = "1/1024"
unit   = "s"
label  = "FACT"
src    = "r7-phases.md section 2: timer list 1:8394 (word, 1/1024 s base R3C, up, free running, saturates at 0xFFFF: 0:7304-0:730E); cleared only by the boot clear of 0x1000-0x17EB (8:2145-8:2194); no other writer; read 8:396C, 8:36F0, 8:C898 against 1:4868 and 0:4A28 against 0x1000"

[ram.ect_start_samples]
name   = "Start ECT samples taken"
addr   = "0x14CE"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r7-phases.md section 2: counts the start-ECT samples to 8 (8:3963-8:3988), cleared on entry to crank from running (8:28F0); the crank flag clears only with 8 taken (8:28BF)"

[scalar.power_up_delay]
name      = "Power-up delay before the start temperatures are sampled"
addr      = "1:0x4868"
width     = "word"
signed    = false
scale     = "1/1024"
unit      = "s"
reference = 113
label     = "FACT"
src       = "r7-phases.md section 2: cmpw with the power-up timer 0x16CA at 8:3970 (start ECT), 8:36F4 (start ACT), 8:C89C (0x14D4 averaging); jleu, so sampling starts once the timer is above it; A9L's TKYON2 shape (A9L 3910-392B) and value 0x71"

# [phase]
putmr         = "ram.power_up_timer"      # FACT   0x16CA from the boot clear (r7-phases.md section 2)
tkyon2        = "scalar.power_up_delay"   # FACT   1:4868 = 0x71, 8:3970 (r7-phases.md section 2)
ectcnt        = "ram.ect_start_samples"   # FACT   0x14CE, 8:3963-8:3988 (r7-phases.md section 2)
```

No code change is needed for power-up: `tkyon2` and `ectcnt` are already optional roles.

## 3. After-start

### 3.1 What the tracker uses (FACT, `src/phase.rs`)

`read` step 9: not closed loop, and Atmr1 below `PhaseProfile::after_start_end`, the smallest
Atmr1 at which `fn018` gives a row (or two neighbouring rows) of `startup_table` whose cells are
all zero. RUTH's `fn018` is 1:21CC (rows by 0x173A, 1/8 s, reaching the last row 7 at 2040 =
255 s) and its table 1:363E (8 x 10). No row is all zero (row 7: 13 13 6 8 4 0 0 0 0 0), so no
end is found and after-start is never shown. ANY1, VET1 and ANTI have the same gap (their tests,
`ANY1.md` §11.6).

### 3.2 What RUTH does (FACT unless marked)

| Site | What |
|---|---|
| 9:7970-9:7978 | `jnb R69.5 -> 797A`, `jnb R56.2 -> 797A`, else `sjmp 79F7`: the after-start path unless both bits are set |
| 9:797A-9:79F5 | after-start path, reason 4: (high byte of 0x06D5 x 1:35A4(ACT) x 4) minus the cell of 1:363E, row 1:21CC(0x173A), column 1:233C(R34); x 0x06D4 x 0x027A x 1:359C, into 0x15CC (9:7A66-9:7A6D) |
| 8:4EA1-8:4EC1 with 1:25EB = 0 | R34 = (0 x ACT + 0x7F x ECT) >> 7: the column follows the current ECT Rc5, not the start temperature (the table's name in the ledger says start temperature; the `f_233c` entry already says R34 = ECT) |
| 9:79F7-9:7A63 | warm path, reason 5: cell of 1:35EE (RPM x load) x 1:35B0(ECT) x 1:35A4(ACT) ... |
| 9:6CB8-9:6CE5 | R69 bit 5 (`ram.cl_warm`): modelled exhaust temperature 0x1152 > 1:25E6 (850 °F) and 0x173A past 1:5516(0x02DF), or the band timers 9:806D |
| 9:6CE8-9:6D15 | R56 bit 2 (`ram.warm_time_met`): R5F bit 3 (ECT >= 1:25E1 = 160 °F, cleared below 1:25E3 = 140 °F and in crank) held for longer than 1:25E2 = 0 (timer 0x17BB) |
| 9:6F72, 9:7101 | R69 bit 5 is the first part of the closed-loop chain (`r3-closed-loop.md` section 2) |
| 0:7113-0:7115 | Rc8 and 0x173A are cleared in crank, so a restart restarts the after-start |

So RUTH's own after-start state is "the after-start path is selected": R69 bit 5 clear or R56
bit 2 clear. INFERENCE for the name (the table's rows fall with time since start and its cell is
taken off the open-loop lambda, i.e. a decaying enrichment; `r2-fuel-air.md` section 8).

Runs (committed ledger for the phase column; the cell is computed from the bytes with bilinear
interpolation of the 4.4 indexes, INFERENCE: 8:2802 was not re-traced here):

| Run | t (s) | 0x173A | ECT byte | cell (row, col) | 0x15CC | R69.5 / R56.2 | phase now |
|---|---|---|---|---|---|---|---|
| A1, 85 °C key start (`ph-hot.txt`) | 9.7 | 0x0E | 92 | 19.2 (0.88, 6.56) | 0x6600 | 0 / 1 | warm-up |
| | 37.7 | 0xEE | 92 | 7.6 (5.05, 6.56) | 0x7100 | 0 / 1 | warm-up |
| | 65.7 | 0x1CE | 93 | 1.6 (5.93, 6.61) | 0x7600 | 0 / 1 | warm-up |
| | 67.7 | 0x1DE | 93 | 1.2 | 0x7600 | 1 / 1 (warm path) | closed-loop |
| A2, -7 °C key start (`ph-cold.txt`) | 7.8 | 0x17 | 10 | 50.6 (1.44, 1.99) | 0x3D00 | 0 / 0 | warm-up |
| | 37.8 | 0x107 | 12 | 12.6 | 0x6400 | 0 / 0 | warm-up |
| | 64.8 | 0x1DF | 13 | 8.6 (6.00, 2.29) | 0x6800 | 0 / 0 | warm-up |
| | 67.8 | 0x1F6 | 13 | 8.6 | 0x6900 | 1 / 0 | closed-loop |

The open-loop word leans out as the cell falls (0x6600 to 0x7600 hot, 0x3D00 to 0x6800 cold), and
after the hot loop closes the warm path holds 0x7600: the after-start path ended with R69 bit 5,
the cell still about 1.6 counts. On the cold start the path is still selected after closure (R56
bit 2 clear at -3 °C). FACT (runs).

### 3.3 Can the generic profile express it?

Not today: the only after-start form is the all-zero row. RUTH's end is two flags, and its cell
is never stored (scratch R3F), so no RAM compare can test "the cell is zero". Proposed generic
change (applied with this note: `phase.rs`, `ledger.rs`, `ledger-format.md` §4.17):

- `ledger::PHASE_PREDICATES` gains `after_start` (7 names): "the strategy's own after-start
  state". Optional.
- `PhaseProfile::after_start(cpu, atmr1) -> Option<Option<f64>>`: with one or more
  `after_start` items, after-start while `holds("after_start")`, `after_start_left_s` from the
  table where it gives an end, else `None`; without items, the table rule exactly as now. `read`
  step 9 calls it. Closed loop still comes first.
- `ledger-format.md` §4.17: the predicate, its rule, and the `tkyon2` / `ectcnt` line for RUTH.
- Tests: new unit test `phase::tests::after_start_predicates_decide_after_start` (no items:
  warm-up; two items OR-ed: after-start while either holds, open loop when both fail, closed loop
  first). Scratch run: `phase::` 10 of 10 pass; `tests/ledger_format.rs` 77 of 78 pass, the one
  failure is `self_test.mil` wording from the uncommitted MIL work in the tree, not this change.
  To add when applied: `ruth::ruth_phases_follow_its_own_flags` with the new order, and a
  ledger-format case that `after_start` is accepted and a misspelling refused.

RUTH's items (FACT, 9:7972-9:7978):

```toml
  { test = "after_start",     clear = "ram.cl_warm" },                                              # 9:7972 jnb R69.5 -> the after-start path 9:797A
  { test = "after_start",     clear = "ram.warm_time_met" },                                        # 9:7975 jnb R56.2 -> the after-start path 9:797A
```

Alternative, not proposed without the owner: add the time bound `a = "ram.time_since_start_fine",
cmp = "lt", b = <1:21CC's last breakpoint 1:21D0 = 2040>` to each item, so after-start ends when
the row stops moving (255 s). It rests on an INFERENCE (that a cell pinned at row 7 is warm-up
enrichment, not after-start) and on a scalar aliasing a function breakpoint. It changes nothing in
the runs above (every loop closes before 255 s).

## 4. Effect on the routines and tests (runs, scratch build `ph-target`)

| Routine | Committed ledger | Power-up only (`ph-corpus-a`) | Proposed (`ph-corpus-b`) |
|---|---|---|---|
| key-start | L10, L15, L16 fail | L15, L16 fail | all pass: power-up, prime, key-on, crank, underspeed, after-start (7.99 s) |
| cold-start-key | L16 fails | L16 fails | L12, L13, L16 fail: crank, underspeed, after-start, closed loop (66.0 s), no warm-up |
| cold-start-key, strategy-neutral form (`ph-r7-routine.diff`) | | | passes on RUTH; passes on A9L (after-start 4.81, warm-up 49.0, closed loop 86.0 s) |

A9L with the new build: key-start and cold-start-key pass as before (no `after_start` items, same
code path).

`ruth::ruth_phases_follow_its_own_flags` (20 °C start, wide open at 3000 rpm after the loop
closes): with the proposal the history is power-up, prime, key-on, crank, underspeed,
after-start, closed loop (48.9 s), so its wanted order (key-on, prime, crank, warm-up,
closed-loop) fails twice; and at wide open the phase is after-start (region wot, reason
throttle), because ECT is about 22 °C and R56 bit 2 is clear: RUTH really is on its after-start
path there. The test should want the new order and either expect after-start at that point or
open the throttle once R56 bit 2 is set (wait for the state it means to test). `ruth.rs` L517 and
L524 pin the failing lines and move with the change.

**The cold-start-key failures are RUTH's behaviour, not a profile gap.** The routine's "after-start,
then warm-up, then closed loop" is A9L's order, where the enrichment table runs out (Atmr1 45)
before Wrmego latches. On RUTH the warm gate R69 bit 5 is part of the path select, so the warm-up
wait cannot outlast the after-start. Owner's decision (2026-11-28): (a), applied. Two generic ways out were offered: (a) the
strategy-neutral routine (drop L12-L13 and `warm-up` from L16; A9L's warm-up stays checked by
`phase_follows_a9l_flags_through_a_hot_start`); (b) a reader that reports overlapping states (for
example after-start and the warm-up gate as separate flags in the readout and the history), with
`expect phases` matching either; larger, touches the UI phase strip. Not done: holding the
coolant or poking R69 to make warm-up appear.

## 5. Open

- UNKNOWN: whether any indirect store reaches 0x16CA or 0x14CE besides the timer walk (only
  direct-address stores were searched; the runs show both monotonic from the boot).
- UNKNOWN: the other after-start effects on Rc8 (idle air 0:826E against 1:37C6, 8:2D52 against
  1:2FFC, 8:4F77, 8:CC42, 8:DD6F, 8:E6AD, 9:5F8B) and when each ends; the phase follows the fuel
  path only, as A9L's follows its fuel table.
- INFERENCE to confirm: the cell values in 3.2 (trace the 4.4 interpolation of 8:2802, or log R3F
  at 9:79C3 in a scratch build).
- ANY1, VET1, ANTI: the same gap; their tables are subtracted from the open-loop lambda as RUTH's
  (ANY1 §11.6), but no path flag is traced for them. If none exists, a second generic form would
  be needed: the table read at the strategy's current column (`fn018` row and an optional column
  curve with its RAM input), after-start while that cell is non-zero.
- What 0x12B0 is (the third average at 8:C886).
