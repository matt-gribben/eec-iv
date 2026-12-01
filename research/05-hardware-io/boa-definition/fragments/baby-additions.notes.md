# baby-additions: what BABY (7af4e252) reads that 1GAA has no counterpart for

Fragment: [`baby-additions.toml`](./baby-additions.toml): 7 curves, 18 scalars, 8 RAM entries
(two of them bits); loads and reverifies on BABY with `check_fragment.sh` (904 checks pass).
Glossary: [`baby-additions.glossary.tsv`](./baby-additions.glossary.tsv) is empty: every x name
used ("ECT", "ECT (ACT-weighted) or ACT") is already defined. Addresses are BABY's unless they
say 1GAA. Labels as GTAS4.md.

Runs (`runs/baby-additions/`, BABY.bin, engine plant):
- `static`: xrefs of the mode's RAM and calibration, function_points, function 0x22EC.
- `alt_mode`: key on, engine stopped, hot, P; the self-test line (HSI 3) worked at 5 Hz for 3 s
  (`set_hsi` 0xF7 grounded 0.1 s, 0xFF open 0.1 s: a technician tapping a jumper), left open;
  then a start, idle in P and drive.
- `alt_start` and `alt_start_base`: the same start with and without the mode entered; Atmr1,
  Dsdrpm, RPM and Rdd at 1-30 s, then a drive.
- `alt_check` (with the fragment appended; log copied from the check): the mode entered, a
  start, drive engaged, a full-throttle run and a lift; `lookup_details` of the seven curves,
  `undefined`.

Working the self-test line is the input a real module sees from a technician's jumper or scan
lead; nothing was poked or held.

## The latched mode (BABY.md section 3, now traced)

| Step | Code | Evidence |
|---|---|---|
| Filter the line | 0x22EC-0x2305: with Re2.7 (engine stopped or cranking), 0x01FA filtered (0x62FB, scalar.sti_filter_tc 0.6 s) toward 0 grounded (Rc6.3) and 0x100 open | FACT; run alt_mode: 256, 211, 169, 136, 130 while worked |
| Band test | 0x2309-0x2328: 0x01FA at or above [0xCCA2] = 192, or at or below [0xCCA4] = 64, clears Rdd.5, 0x015C and 0x015E | FACT |
| Entry | 0x232A-0x2343: 0x015C above [0xCC92] = 1000 (0.98 s) sets Rdd.5 and writes KAM 0x077A = [0xCC8F] = 65, 0x077B = [0xCC8E] = 190 | FACT; run alt_mode: Rdd 0x60 and the pair at 1.4 s of working |
| Distance | 0x2347-0x237F: 0x04C4-0x04C6 += Ra8 x 0x0142 / 3600 (65.536 a VSS pulse; the high word counts 1000 pulses); past [0xCC90] = 16 (16000 pulses, 2 miles on the Scorpio) the pair is erased | FACT arithmetic; run alt_start: 11 after a 75 s drive |
| Hold | 0x2380-0x2393 (every pass and at reset): Rdd.6 while 0x077A is not 0 and 0x077B = 0xFF - 0x077A | FACT |
| Key cycles | 0x20A2-0x20B9: each reset with Rdd.6, 0x077A - 1 and 0x077B + 1: the mode ends after 65 key-ons | FACT (code) |
| Pump | 0x831B-0x8326: with Rdd.5 and 0x015E below [0xCC9E] = 30 s the fuel pump stays on with the engine stopped | FACT; run alt_mode: R46 0xC0 while worked, 0x40 after |
| Effect | Rdd.6 swaps in seven curves and eleven values (the fragment, each beside the entry it replaces) | FACT; runs alt_start / alt_start_base: Dsdrpm 89 vs 70 at 1 s, 73 vs 47 at 15 s, 46 vs 45 at 30 s (the start adder 504 rpm for 15 s against 200 rpm for 2 s) |

**Correction to BABY.md section 3:** the band is the other way about. A line held grounded takes
0x01FA to 0, which is at or below 64 and clears the timer (BABY.md's run baby/alt_idle saw
exactly that). The mode is set only by working the line on and off so that the filtered level
stays between a quarter and three quarters for about 1 s.

**What advances 0x015C** (BABY.md section 4's open item): the timer list. BABY appends two entries
at its end, 0xA6C4 `80 5E 01` (0x015E, byte, seconds) and 0xA6C7 `22 5C 01` (0x015C, word,
1/1024 s, the class of Tslpip), both unconditional, before the list's 00 terminator. xrefs finds
no instruction that adds to them because the timer routine walks the list. Run alt_mode: 0x015C
564 and 1383 during the working, 40766 after 40 s of running (1/1024 s a count); 0x015E 39 after
40 s. FACT.

## Entries

| Entry | Evidence | Labels |
|---|---|---|
| function.ol_lambda_min_ect 0xD7F0 | inline 0x759A (word, signed X, ECT): the open-loop λ is raised to it before Lambse1/2 (0x75A1-0x75AD); BABY's replacement for 1GAA's one-count floor | FACT; alt_check 1154 reads |
| function.latch_idle_rpm_ect 0xC02A | 0x927E with Rdd.6, in place of function.idle_rpm_ect | FACT; 1974 reads |
| function.latch_drive_engage_lambda 0xC5C4 | 0x733E with Rdd.6, in place of function.drive_engage_lambda; called through the unsigned word entry 0x6292 with a sign-extended ECT (below 0 deg F reads the top pair) | FACT; 1 read at engagement |
| function.latch_undsp_fuel_ect_mult 0xC5E4 | 0x7A64 with Rdd.6 in underspeed | FACT; 2 reads |
| function.latch_spark_temp_norm 0xDA8C | 0x8B32 after the normal one, with Rdd.6 | FACT; 1882 reads |
| function.latch_ct_spark_ect 0xCF86 | 0x8C2E with Rdd.6 at closed throttle | FACT; 1608 reads; name INFERENCE as the entry it replaces |
| function.latch_wot_spark_ect 0xCFCC | 0x8CE3 with Rdd.6 in the WOT branch 0x8CC1-0x8CC8, which needs [0xCF23] = 0 (1 in BABY) | FACT; statically defined, no vehicle reaches it |
| scalar.sti_filter_tc, latch_line_high, latch_line_low, latch_entry_time, latch_key_cycles, latch_check, latch_distance, latch_pump_time | the mode's code above | FACT |
| scalar.latch_base_idle_drive / _neutral (90 vs 91), latch_start_idle_rpm (63 vs 25), latch_start_idle_time (15 s vs 2 s), latch_drive_idle_rpm_max (138, same), latch_isc_run_up_rpm (-500 rpm, same), latch_idle_spark_min (12 deg vs 10), latch_idle_spark_raise_max (88, same), latch_idle_spark_drive / _neutral (72, same) | each `ldw` of the alternate after a `jnb/jb B6,Rdd` beside the normal value (sites in each src). The four Rf4 words 0xC4DA-0xC4E0 are BABY's insertion at Rf4 + 4 to + 0xA | FACT |
| ram.sti_filtered, latch_line_time, latch_line_seconds, latch_entry (Rdd.5), latch_active (Rdd.6), latch_cycles_left, latch_check_byte, latch_distance | writers in each src | FACT; latch_distance's start from 0 at key-on INFERENCE |

What the mode changes, in short: a higher and longer start-up idle (504 rpm for 15 s), a 1 deg
lower idle-speed base (720 rpm), a 12 deg idle spark floor, its own ECT idle adder, closed-throttle
spark adder, spark temperature columns, underspeed fuel and drive-engagement λ curves; for 65
key-ons or 2 miles of driving per key cycle, whichever comes first.

## Blockers

1. **UNKNOWN: the role of the latched mode.** Its mechanics are traced (FACT), but no source says
   what Ford meant it for. INFERENCE: a service mode, entered by a technician tapping the
   self-test line with the key on and the engine stopped (the pump runs meanwhile, as for a fuel
   pressure check), that gives the engine a richer, faster start-up for a set number of starts
   and a short distance: a running-in or post-repair setting is a guess only. Names stay
   mechanical ("latched mode"). Confirming it needs a Ford source for this calibration.
2. **INFERENCE: 0x04C4-0x04C6 starts from 0 at each key-on.** No instruction clears it (xrefs);
   that the reset's RAM clear covers it (outside KAM) is not traced. If it does not, the 2-mile
   limit is cumulative rather than per drive.
3. 0x4870 also clears the KAM pair (a reset path near the KAM checks); its condition is not
   traced here.

## Shared

- The alternates name the BABY ledger's ported entries they replace (function.idle_rpm_ect,
  drive_engage_lambda, undsp_fuel_ect_mult, spark_temp_norm, ct_spark_ect, wot_spark_ect;
  scalar.base_idle_neutral/drive, start_idle_rpm(_time), drive_idle_rpm_max, isc_run_up_rpm,
  idle_spark_min, idle_spark_raise_max, idle_spark_drive/neutral, wot_spark_mode) and use its RAM
  ids (ram.ect, ram.cranking, ram.pump, ram.lambse1, ram.spark_temp).
- ram.latch_entry and ram.latch_active are bits 5 and 6 of 0x00DD, whose bit 7 is the ledger's
  ram.high_vss.
