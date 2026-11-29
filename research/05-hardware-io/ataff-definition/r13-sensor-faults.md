# RUTH (ATAFF) R13: sensor wire faults: thresholds, filters, substitution and the code rule

2026-11-29, for the fault-injection build (`emulator/docs/plans/faults.md`, whose §1.2-§1.3 give
the same facts for A9L). Labels as the other notes: **FACT** = code bytes at the address given, or a
run; **INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = hardware the ROM cannot
show (with the measurement that settles it), or a path not read (said which). Addresses are
`bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration is bank 1; RAM bases as
`r2-io-monitors.md` section 1. Listings: `tools/ruthdis.py` over the release `eec-dis`. Nothing
here changes the plan, production code, tests or the repository ledger.

The first slice: ECT (`ad:8`), ACT (`ad:9`), TP (`ad:3`), MAF (`ext:1`) and VPWR (`ext:8`). Builds on
`r3-obd-selftest.md` (the record word, section 6.1) and `r3-obd-runs.md` (the scan tool on the bus),
and on `r2-io-monitors.md` section 2 (the channel map).

## Summary

1. **One gate for all four continuous checks (FACT, code and runs 1-2).** A sensor's range check
   counts only while the component-test monitor bit R89 bit 1 is set, or during an on-demand test
   (R77 bit 1 engine off, R76 bit 0 engine running), and never while R60 bit 1 is set. The monitor
   scheduler sets R89 bit 1 only with the engine running (underspeed flag R5F bit 2 clear) for
   0x17DE >= 1:6823 = 5 s, through the mask 1:6816 = 0x12 (8:7550-8:7581). **With the key on and the
   engine stopped none of these codes can set outside the self-test** (run 1: 42 s, R89 = 0).
2. **Thresholds (FACT, ROM and the runs' boundary pairs).** ECT and ACT share the thermistor
   function 1:20C6 and the same limits, 265 °F and -42 °F: **45 counts or fewer → P0117 / P0112;
   930 counts or more → P0118 / P0113** (46 and 929 set nothing). TP on the 4-sample mean: **34 or
   fewer → P0122, 35-99 → P1120, 981 or more → P0123** (100 and 980 set nothing). MAF on the
   converter word: **below 0x12C0 → P0102** (only with the throttle 10 counts or more above its
   learned closed value), **above 0xF500 → P0103** (below 4500 rpm). VPWR has no code.
3. **Filters (FACT, code and runs).** ECT and ACT: 1/8 s out-of-range timer above 40, so the code
   is pending 5.1-5.25 s after the fault; back in range for 1.0 s clears the active state. TP and
   MAF: a filtered counter toward 256 that must pass 162: 7.0-8.0 s; cleared at 119 or below,
   5.5 s after the pin is healthy again. Every code is class 1, two-trip.
4. **Substitution (FACT, code and runs).** A per-pass "out of range now" bit in R74 acts at once;
   the latched fault bit in **R7C (the ledger's `ram.sensor_faults`)** follows the record: **bit 7
   ACT, bit 5 ECT, bit 3 MAF, bit 2 TP**. ECT: ACT's value with the engine stopped, then a ramp of
   2 °F per 6 s to 180 °F, and both cooling-fan requests. ACT: the start-up ECT capped at 100 °F
   early in a run, later the last good value then 100 °F. TP: the learned closed value plus a
   function of air flow. MAF: the throttle-angle air charge, from the first out-of-range sample.
5. **Pending → stored (FACT, code and runs 3, E2).** Fail in one power cycle → pending (record
   0x28C1, mode 07). Fail again in any later power cycle (a key-off with keep-alive memory kept is
   enough; the boot clears byte 0 bit 6 at 8:7BC2) → stored (0x80F3, mode 03, PID 01 count +1).
   **No lamp:** 1:6814 = 00 (run E2: R9B bit 3 clear while running with P0118 stored).
6. **KOEO on demand (FACT, runs K1-K6).** Mode 31 81 reports P0112, P0113, P0117, P0118, P0122,
   P0123, P0103, and the range codes P1116 (ECT outside 50-240 °F), P1124 (TP outside 130-250
   counts) and P1101 (MAF word above 0x0F00). No MAF-low code engine-off. On-demand results do not
   become pending or stored.
7. **Missing emulator capability (FACT).** No command sets an `ext:` converter word; and on the
   engine plant the plant-driven pins (`ect`, `act`, `tp`, `maf`, `vpwr`) cannot be overridden
   (`set_ad` is kept for later, `[plant.inputs] held` refuses modelled roles). The engine runs here
   used a scratch copy of the ledger with a second signal name on the pin (section 1, labelled
   experiment). The fault layer must sit after the plant's input push.

## 1. Method and runs

**Conditions.** Three kinds, each named:

- **Bench** (`plant bench`): the module on a bench, key on, engine stopped; the ledger's
  `bench.koeo_ad_counts` put TP 176, ECT 633, ACT 633 counts and the VPWR word 29040 (12.4 V).
  The bench plant does not own A/D 3, 8 or 9, so `set_ad` reaches the pin: a decade box or a short
  on the sensor wire.
- **Bench + PIP generator**: as the bench, with `set_pip_rpm 750, pips_per_rev 3` (a crank-signal
  stimulator; RUTH counts 3 PIPs a revolution). This is the only way to run the continuous checks
  with free A/D pins, because they need "engine running" (summary 1). No cam signal, no MAF unless
  noted, so P0340 and others set as on any such bench; they are not this note's.
- **Engine** (`plant engine`): RUTH started and idling warm as `tests/ruth.rs` does: routine
  `ambient 20; warmup 1; engine-temp 88`, key on, key start released when running.

**Experiments, not methods (AGENTS.md simulation rule 5).** Two things no command can do were
done through **scratch copies of the ATAFF folder** (ledger, `code.sig`, ROM; recipe
`probes/r13/make_scratch_ledgers.sh`), loaded with `eec-bench --ledgers DIR` and the ROM beside
it: (a) the bench's MAF word, by adding `["maf", W]` to `bench.koeo_ad_counts` (a bench supply on
the MAF signal wire, put once at plant select); (b) a wire held on the engine plant, by adding a
second signal name on the pin (`ect_wire` on `ad:8`, `maf_wire` on `ext:1`), listing it in
`plant.driven_ad` and holding it in `[plant.inputs] held`, which the engine applies after its own
push. The repository ledger is unchanged. Nothing in any run writes the module's RAM or
calibration. All runs use the session's default PATS route (the ledger's `switch`).

Driver: `probes/r13/r13_run.py` (eec-bench JSON lines; `watch` reads RAM at a fixed step, `recs`
prints the sensor records 0x0900-0x0913, 0x09FE-0x0A03, 0x0A76 and R7C, R74, R89, R77, R76, R60,
R5F and the counters). Each script and its output are in `probes/r13/`.

| Run | Script → output | Condition | What |
|---|---|---|---|
| 1 | `koeo_baseline` | bench | key on 42 s, healthy: R89 = 0, no record moves |
| 2 | `bench_pip_baseline` | bench + PIP | R89 = 0x12 at 0x17DE = 5 (6 s after the PIP starts); MAF word 0 sets R74 bit 5 and R58 bit 1, no code at closed throttle |
| 3 | `ect` | bench + PIP | ECT 46/45, 929/930 counts, recovery, key cycle |
| 4 | `act` | bench + PIP | ACT 46/45, 929/930, recovery, substitution |
| 5, 6 | `tp`, `tp2` | bench + PIP | TP 34/35, 99/100, 980/981; code timing; TP 34, 50, 1023 |
| 7 | `maf` | bench + PIP, MAF words 0, 0x1280, 0x12C0, 0xF500, 0xF540 | closed throttle 20 s, then TP 300 counts |
| K1 | `koeo_healthy` | bench | mode 31 81, 33 81 through `scan_self_test koeo` |
| K2-K6 | `koeo_a/b/c`, `koeo_maf` → `koeo_faults.out` | bench | the self-test with sensor faults (section 6) |
| E1 | `engine_ect` → `engine_ect.out` (first half) | engine | warm idle, two key cycles, healthy |
| E2 | same script, scratch `led_ect_open` | engine, ECT wire held at 1000 counts | P0118 pending, then stored; substitution; fans; mixture |
| E3, E4 | `engine_maf`, `engine_maf_tipin`, `engine_maf2` | engine, MAF word held 0 (`led_maf_open`) | idle on TP air; 10 % throttle stalls, 2 % opens nothing |

## 2. The shared machinery

- **Gate (FACT).** ECT: 0x03AB bit 6, set by 8:3796-8:37B4 when R89 bit 1, R77 bit 1 or R76 bit 0.
  ACT: R34 bit 0, the same three bits (8:35D0-8:35E1). TP: the counters are zeroed unless one of
  the three (8:45F6-8:4611). MAF: the dispatcher 8:3123 runs its checks under R76 bit 0, R77 bit 1
  or R89 bit 1 and none otherwise. In every case R60 bit 1 (set during a code clear and in some
  self-test states, `r3-obd-selftest.md` section 6.4) resets the filter.
- **R89 bit 1 (FACT).** 8:7550-8:7581: underspeed flag R5F bit 2 set → R89 cleared; else 0x17DE
  (1 s, counting while R5F bit 2 is clear) must reach 1:6823 = 5; then bits 1, 4, 6 and 7 of R89 =
  1:6816 (0x12) & 0xD2 & ~R7B & (R79 | 0x90). R79 bit 1 is set unconditionally at 8:7C53. R7B (monitors blocked
  by sensors, 0:6EB4-0:6EF3) has no bit 1, so a sensor fault never stops its own check. Runs 2-3:
  R89 = 0x12 exactly when 0x17DE reaches 5. Run E1: 5-6 s after the start.
- **R74, out of range now (FACT).** Set on the pass the reading leaves its range, before any
  filter: bit 7 ACT (8:36B3), bit 6 ECT (8:388B), bit 5 MAF (= R68 bit 4, 8:3289-8:328F), bit 3 TP
  (8:466E). They feed R7B: R74 & 0xF8 blocks monitors 0 and 6, R74 & 0xFC monitor 2, R74 & 0xC3
  monitor 3, any R74 bit monitor 5 (0:6EB7-0:6EF3; all those monitors are off on RUTH).
- **R7C, fault latched (FACT).** Bit 7 ACT (8:36B0, cleared 8:36AB), bit 5 ECT (8:3888, cleared
  8:3872), bit 3 MAF (8:3256-8:3267: either MAF record's bit 7), bit 2 TP (8:47BD-8:47D5: any TP
  record's bit 7). Bit 6 is the barometric "not learned" flag (ledger `ram.sensor_faults`), set in
  every bench run. Bit 4 (EGR feedback, 0:7A06-0:7A40) is out of scope. One more writer, 8:DF93 /
  8:DF98 (`an2b`/`orb R7c,R24` with R24 an index), was not traced (UNKNOWN; no run saw it move).
  The ledger's `[phase] fmem = ram.sensor_faults` is therefore right for these four bits (FACT,
  runs 3, 4, 6, 7).
- **Records (FACT).** The two-trip helper 0:8525 (inline) and 0:852D (register form) is called
  with class 1 by every check here (inline `.. 09 01` at 8:3806, 8:3825, 8:3614, 8:3633; R2C = 1 at
  8:47A9 and 8:323F). The self-test range codes use 8:7A23 (store at once). Code words from 1:79DA
  (FACT, read): 0x0900 P0112, 0x0902 P0113, 0x0904 P0117, 0x0906 P0118, 0x0908 P0125, 0x090A P0102,
  0x090C P0103, 0x090E P1120, 0x0910 P0122, 0x0912 P0123, 0x09FE P1101, 0x0A00 P1116, 0x0A02
  P1124, 0x0A76 P0121.

## 3. Per signal

### 3.1 ECT, `ad:8` (routine 8:37BA)

- **Conversion (FACT).** R3C = fn 1:20C6 (A/D word 0x036E) asr 3, kept in 0x14CC (8:37BB-8:37C9):
  °F, one count a degree (the ledger's 1/8 °F function output; INFERENCE for the unit, FACT that
  Rc5 = R3C / 2 reads 2 °F a count). Rc5 is clamped -63..127 (8:384C-8:3863), so a pin reading
  above 254 °F shows as 254 °F (run 3: 46 counts → 0x14CC = 265, Rc5 = 0x7F).
- **P0117 (0x0904), circuit low (FACT).** R3C > [1:784C] = 0x0109 = 265 °F (8:37ED). Through
  1:20C6: 45 counts → 266 °F, 46 → 265 °F. **Fails at 45 counts or fewer** (run 3: 46 nothing in
  8 s, 45 pending 5.25 s later).
- **P0118 (0x0906), circuit high (FACT).** R3C < [1:784E] = 0xFFD6 = -42 °F (8:3810). 929 → -41 °F,
  930 → -43 °F. **Fails at 930 counts or more** (run 3: 929 nothing, 930 pending 5.0 s later).
- **Filter (FACT).** 1/8 s timer 0x1757 (counts always, `ruth_timers.py`), zeroed while in range,
  while the gate is off and while R60 bit 1 (8:37D8-8:37E5, 8:386C); the code is set when 0x1757 >
  [1:7846] = 0x28: **5.125 s** of continuous fault. Back in range, the fault stays active until the
  1/8 s timer 0x1758 >= [1:7847] = 8 (**1.0 s**) whenever the record has reported (8:3833-8:384C);
  then 8:7C08 clears byte 0 bit 7 of both records, R7C bit 5 and R74 bit 6 clear (run 3: 0x2841
  after 1.0 s).
- **Substitution (FACT).** While failing, Rc5 is not updated from the pin.
  - Crank flag R5F bit 7 set (engine stopped or cranking): Rc5 := Rc6 (ACT), unless ACT is out of
    range too (R74 bit 7), then held (8:388E-8:38B6). The transmission-fluid path (8:389A) needs
    1:36F3 non-zero; RUTH's is 00. Run E2: key on with the wire open, Rc5 = Rc6 = 0x5E.
  - Running: held; once the record has reported (byte 0 bit 7), Rc5 steps one count toward
    [1:7849] = 90 (180 °F) each time the 1 s timer 0x17B3 passes [1:7848] = 5, so **2 °F every
    6 s** (8:38CE-8:38F6). Run 3: 0x7E to 0x74 in 62 s. Run E2: 0x5E to 0x5A, then held at 90.
  - R7C bit 5 requests the low fan (Rae bit 3, 8:CDC8) and the high fan (Rae bit 6, 8:CE23 →
    8:CE55) and sets the A/C inhibit R6B bit 6 (8:CB87). Run E2: R9B bit 2 (low fan) on, the
    plant's `fan_on` true.
  - Consequence seen (FACT, run E2 cycle 2): with the coolant at 93 °C the module took ECT from
    ACT at key-on (0x3A, 116 °F) and ramped from there, so the warm engine ran at lambda 0.81. That
    is the strategy's own fail-safe, not a plant matter.
- **Self-test window, P1116 (0x0A00) (FACT).** 0x14CC above [1:7850] = 240 °F or below [1:7854] =
  50 °F with R77 bit 1 (KOEO); above [1:7852] = 240 or below [1:7856] = 100 °F with R76 bit 0
  (KOER); skipped while R74 bit 6 (8:38FA-8:3938). So a shorted or open ECT gives P0117/P0118, not
  P1116 (run K2/K3); an in-range cold reading gives P1116 (run K4: 820 counts ≈ 23 °F).
- P0125 (0x0908) can fail only below 1:3E40 = -40 °F (ledger `t5_fn_7858`): not a wire fault.

### 3.2 ACT, `ad:9` (routine 8:35C4)

- **Conversion (FACT).** The same function 1:20C6 on 0x0370, asr 3 into 0x14C8 (8:35E9-8:35F7);
  Rc6 = R3C / 2 clamped -63..127 (8:365A-8:366E).
- **P0112 (0x0900), low (FACT).** R3C > [1:6706] = 265 °F (8:35FF): **45 counts or fewer** (run 4:
  46 nothing, 45 pending 5.0-5.5 s later).
- **P0113 (0x0902), high (FACT).** R3C < [1:6708] = -42 °F (8:361E): **930 counts or more** (run 4).
- **Filter (FACT).** 1/8 s timer 0x1755 > [1:6704] = 0x28 (5.125 s); recovery 0x1756 >= [1:6705] =
  8 (1.0 s) (8:3641-8:3657). Run 4: both as ECT.
- **Substitution (FACT, 8:36B3-8:36E5).**
  - If R69 bit 5 is clear, 1:3717 (= 02) is non-zero and ECT is not out of range: Rc6 := the
    start-up ECT byte 0x02DF, capped at [1:3803] = 50 (100 °F), **at once**. Run 4: 45 counts with
    R69 = 0x40 → Rc6 = 0x22 = 0x02DF on the first pass.
  - Otherwise Rc6 is held until a record has reported, then Rc6 := 50 (100 °F). Run 4: 930 counts
    with R69 = 0x60 → Rc6 held at 0xEB, then 0x32 with the code.
  - R69 bit 5 is set by 9:6CB8-9:6CE5 once the 1/8 s run timer 0x173A passes fn 1:5516 of the
    start ECT (or on 0x1152 above 1:25E6, or the helper 8:806D, not read). INFERENCE: the end of the
    after-start period; confirm by reading 8:806D and 0x1152's writer.
- No self-test range code: 8:35C4-8:3719 has no window (FACT). The ledger's P1112 record 0x0A10 is
  used only by 0:6E12 (section 7).

### 3.3 TP, `ad:3` (8:455E averaging, 8:45B6 checks)

- **Input (FACT).** 0x0388 = the mean of four samples 0x0380-0x0386 (8:455E-8:4585): the A/D word,
  counts × 64.
- **Conditions (FACT, 8:4615-8:466B)**, each feeding its own counter:
  - 0x0388 > [1:648E] = 0xF500: **P0123 at 981 counts or more** (counter 0x1504);
  - 0x0388 < [1:6490] = 0x08C0: **P0122 at 34 counts or fewer** (0x1503);
  - 0x0388 < [1:6492] = 0x1900 and >= 0x08C0: **P1120 at 35-99 counts** (0x1502).
  Run 5: 34 → 0x1503 counts, 35 → 0x1502, 99 → 0x1502, 100 nothing, 980 nothing, 981 → 0x1504.
- **Filter (FACT).** Every pass 8:4875-8:489F moves each counter toward 0x100 (failing) or 0 with
  the filter 8:27A4, whose rate [1:64A4/6/8] = 0x1400 is scaled by the loop time 0x0266
  (8:27DD-8:27FC), capped at 0xFF; 8:7EA0 sets the record when the counter exceeds
  [1:64AF-1:64B1] = 0xA2 (162) and clears byte 0 bit 7 at 162 - [1:66FF] (0x2B) = 119 or below. Run
  6: set **7.0-7.5 s** after the fault (34, 50 and 1023 counts alike); cleared **5.5 s** after TP
  returned to 176. The counter rises about 32 a second to 100, then 16 a second.
- **Substitution (FACT, 8:466E-8:4698).** While a condition holds or any TP record has reported,
  R74 bit 3 is set and the processed TP word R79 (0x0178) is not the pin: with the engine stopped
  or the air flow 0x0170 below [1:3744] = 0x0400 it is the learned closed value 0x1508; else,
  before R7C bit 2, the last good value; after, closed + fn 1:38A2 (air flow) (0 below 0x0400,
  0xAF00 = 700 counts at 0x3400 and above). Run 6: R79 held 0x2C00 until the code, then 0x41DC.
  R7C bit 2 also selects fn 1:317E for the throttle air 0x0352 (8:30AC; ledger).
- **Self-test window, P1124 (0x0A02) (FACT, 8:47D8-8:4866).** 0x0388 above [1:6494] = 0x3E80 (250
  counts) or below [1:6498] = 0x2080 (130 counts) with R77 bit 1; [1:6496]/[1:649A] (the same
  values) with R76 bit 0; skipped while R74 bit 3. Run K4: 120 counts → P1124; K2/K3: 1023 and 34
  counts → P0123/P0122 only.
- P0121 (0x0A76) is checked only in the KOER branch (8:47F9-8:4847, counter 0x1505 against
  1:64B2); not traced further.

### 3.4 MAF, `ext:1` (dispatcher 8:3123)

- **Input (FACT path).** 0x0376, the external converter's channel 1 word (8:3294, and the PIP
  path 0:2991). INFERENCE: a 10-bit reading × 64, as `[plant.inputs] maf_zero_flow_counts`
  assumes; so 0x12C0 = 75 counts and 0xF500 = 980 counts (0.37 V and 4.79 V on a 5 V scale).
- **Dispatch (FACT).** R60 bit 1 → reset (counters 0x03AE/0x03AF, R55 bits 4-5, R7C bit 3, R74
  bit 5; 8:314F). R76 bit 0: high 8:3162, low 8:31A3, window 8:31F4. R77 bit 1: high 8:3162,
  window 8:3218. R89 bit 1: high 8:3162, low 8:3196. Then the records 8:3231.
- **P0103 (0x090C), high (FACT, 8:3162-8:3192).** Engine speed word 0x0176 below [1:783A] =
  0x4650 (4500 rpm) and 0x0376 > [1:7830] = 0xF500: R55 bit 4, counter 0x03AF toward 0xFF (rate
  [1:7840] = 0x1400). **Fails above 0xF500** (run 7: 0xF540 pending about 8 s after R89 came on, at
  closed throttle and 750 rpm; 0xF500 nothing in 32 s).
- **P0102 (0x090A), low (FACT, 8:3196-8:31EF).** Only when **TP is more than [1:3E3E] = 0x0280
  (10 counts) above its learned closed value** (R7B word 0x017A), the engine is not underspeed, the
  last PIP came within [1:783C] = 60/1024 s (0x16C6, zeroed by the PIP handler at 0:2920) and the
  high flag is clear: 0x0376 < [1:7832] = 0x12C0 → R55 bit 5, counter 0x03AE toward 0xFF (rate
  [1:783E] = 0x1400). **Fails below 0x12C0** (run 7: words 0 and 0x1280 pending 7.5 s after TP was
  opened to 300 counts; 0x12C0 nothing; at closed throttle nothing in 20 s). Under KOER (8:31A3)
  the throttle gate is skipped.
- **Records (FACT, 8:3231-8:3253).** 8:7EA0 on 0x090A/0x090C with counters 0x03AE/0x03AF,
  thresholds [1:7842]/[1:7843] = 0xA2, class 1, cleared at 119 as TP.
- **Substitution (FACT), immediate.** The PIP-side range check 0:3371-0:338E sets R68 bit 4 for a
  sample below 0x12C0, or above 0xF500 below 4500 rpm, and reloads the hold-off 0x026C =
  [1:25C5] = 30 passes (counted down at 8:326A-8:3285). R74 bit 5 follows R68 bit 4. R58 bit 1 =
  R68 bit 4 or R7C bit 3 or R61 bit 2 or R61 bit 0 (8:3094-8:30A5) puts the throttle-angle air
  0x0352 in the air-charge word 0x019A (0:3570-0:3595). Run 7: 0x019A = 0x0352 and R58 bit 1 from
  the first pass with word 0, 0x1280 or 0xF540; not with 0x12C0 or 0xF500.
- **Self-test, P1101 (0x09FE) (FACT).** KOEO: 0x0376 > [1:7834] = 0x0F00 (60 counts), unless R55
  bit 4 or 5 is set (8:3218-8:322D). KOER (8:31F4, not run): above 1000 rpm and byte 0x118D above
  0x3E, outside [1:7838] = 0x1900 to [1:7836] = 0x6400. P1101 is also set at the KOER start when R68 bit 4 is set (0:6938, `r3-obd-selftest.md` 5.3).
- **Engine runs E3/E4 (FACT, runs).** With the MAF word held at 0 from key-on the engine started
  and idled on the throttle air (R58 bit 1, R74 bit 5, no code at closed throttle in 30 s). At 10 %
  throttle the plant's air flow rose to 58 kg/h while 0x019A stayed near its idle value; lambda
  went to 1.5-2.0 and the engine **stalled within 1.4 s**, before the 7.5 s filter. At 2 % throttle
  0x017A stayed 0 and no check ran. **Why it stalls: section R13b.** In short (FACT, code and
  runs): while the MAF reads out of range RUTH does not learn its closed throttle. After a
  keep-alive loss the closed value therefore stays at its default of 250 counts, 10 % throttle
  reads as closed, and the throttle air stays at the idle air. With the closed throttle learned,
  the same fault does not stall the engine.

### 3.5 VPWR, `ext:8`

- **No code (FACT).** None of P0560, P0562, P0563 is among the 190 words of 1:79DA (scan of the
  table). 0x0378 is scaled and filtered into 0x1238 (8:3F4F-8:3F7C); its high byte 0x1239 is the
  supply (INFERENCE: volts × 16, ledger `signal.vpwr`).
- **What a low reading does (FACT, code).** Running with 0x1239 below [1:317B] = 88 sets R61 bit 2
  (cleared above [1:317A] = 88, 8:3077-8:3091), so the MAF is replaced by the throttle air (R58 bit
  1, as 3.4). The circuit tests need 0x1239 > [1:6700] = 0xA0 = 160 (fan test 8:CECD, fuel-pump
  monitor 0:6D82, more in `r2-io-monitors.md`): below it they stop testing. With the INFERENCE
  scale these are 5.5 V and 10 V. It also sets the injector dead time (ledger `injectors.dead_time`).
- **Not run.** No command sets the word; the engine plant drives it from its battery. A VPWR pin
  fault is therefore a silent input on RUTH: wrong dead time, MAF dropped below 5.5 V, circuit
  tests suspended below 10 V.

## 4. The table for the fault layer

Counts are the 10-bit A/D reading (the word ÷ 64), or for `ext:` the 16-bit word. "Pending after"
is from the moment the pin leaves its range, with the gate already open. All codes class 1.

| Signal | Fails low (code) | Fails high (code) | Gate | Filter | Clears active | Substitution | R7C bit / R74 bit |
|---|---|---|---|---|---|---|---|
| ECT `ad:8` | <= 45 counts: R3C > 1:784C = 265 °F (**P0117**) | >= 930: R3C < 1:784E = -42 °F (**P0118**) | R89.1 (running >= 5 s), R77.1, R76.0; not R60.1 | 1/8 s timer > 1:7846 = 40: 5.1 s | in range 1.0 s (1:7847) | stopped: ACT; running: hold, then 2 °F / 6 s to 180 °F (1:7849); both fans, A/C off | 5 / 6 |
| ACT `ad:9` | <= 45: > 1:6706 = 265 °F (**P0112**) | >= 930: < 1:6708 = -42 °F (**P0113**) | as ECT | > 1:6704 = 40: 5.1 s | 1.0 s (1:6705) | early: start ECT capped 100 °F (1:3803), at once; later: hold, then 100 °F | 7 / 7 |
| TP `ad:3` (4-sample mean) | <= 34: < 1:6490 = 0x08C0 (**P0122**); 35-99: < 1:6492 = 0x1900 (**P1120**) | >= 981: > 1:648E = 0xF500 (**P0123**) | as ECT | counter > 1:64AF = 162: 7.0-7.5 s | counter <= 119: 5.5 s | hold, then closed + fn 1:38A2(air flow); closed when stopped | 2 / 3 |
| MAF `ext:1` | < 1:7832 = 0x12C0 (**P0102**), only with TP > closed + 10 counts | > 1:7830 = 0xF500 below 4500 rpm (**P0103**) | as ECT (KOEO: high only) | counter > 1:7842 = 162: 7.5-8 s | counter <= 119 | throttle air 0x0352 from the first bad sample (R68.4, 30-pass hold-off) | 3 / 5 |
| VPWR `ext:8` | none | none | | | | below 5.5 V: throttle air; below 10 V: circuit tests stop | none |

**For a test (FACT, runs):** an ECT or ACT wire fault applied from key-on is pending about 10-11 s
after the engine starts (5-6 s to R89, 5.1 s filter; run E2: start at 1-2 s, R89 at 7 s, P0118 at
13 s); TP and MAF need 7.5-8 s after R89. Any count past the threshold behaves the same: 0 and 45
both give P0117; 930, 941 and 1023 all give P0118.

## 5. Pending → stored, and the lamp

FACT (code, 0:8770-0:87D1 and `r3-obd-selftest.md` 6.1), confirmed by runs 3 and E2:

- **First failure** (record state 0, outside a self-test): state 1, byte 0 bit 6 (failed this power
  cycle), bit 7 (reported); counted in 0x086C. Record 0x28C1. Mode 07 lists it (run E2 cycle 1:
  `scan_codes pending` → P0118; `stored` → none).
- **Passes** clear only bit 7 (8:7C08): 0x2841, still pending (runs 3, 4, 6).
- **Every power-up** clears byte 0 bit 6 of all records (8:7BC2 from 8:2204): 0x2801 after the key
  cycle (runs 3, E2).
- **Second failure in a later power cycle** (state 1 with bit 6 clear): state 3, bits 4 and 5
  (stored) through 8:7A32, byte 1 = 0x80, 0x0872 counted. Record 0x80F3. Mode 03 lists it, mode 07
  no longer (run E2 cycle 2); PID 01 count 0x0872 = 1.
- **What counts as a trip:** a power cycle, i.e. key off and on with keep-alive memory kept, in
  which the check runs and fails again. The code reads no warm-up, no drive, no time and no start
  for the second detection; in practice "runs" means the gate of section 2 (engine running >= 5 s
  plus the filter). Run 3 did it on the bench with the PIP generator, E2 on the engine. A different
  code of the same sensor does not confirm the first (run 3: P0117 stayed 0x2801 while P0118 was
  stored).
- **Erasing:** 40 warm-up cycles (byte 1 counts at 8:7B17-8:7B9A; not run here), or mode 04.
- **Lamp: never for these codes (FACT).** 1:6814 = 00 (`r3-obd-selftest.md` 6.5); run E2 cycle 2:
  R9B = 0x08 at key-on (bulb check), 0x04 running (low fan only) with P0118 stored.
- **During a self-test** (R73 bit 7) the helper takes the on-demand path 8:7A32 instead: byte 1
  bits 0-6 = 0, state unchanged (runs K2-K6: records 0x0080). So a self-test result is neither
  pending nor stored.

## 6. KOEO on demand (mode 31 81)

FACT, runs K1-K6 (bench, key on, engine stopped; `scan_connect scp`, `scan_self_test koeo`, about
14.7 s). The checks run under R77 bit 1 (the test's driven states, `r3-obd-selftest.md` 5.2), about
13 s, long enough for both filters.

| Run | Pins | Codes by mode 33 81 (besides the bench's P1518, P0603, P1650) |
|---|---|---|
| K1 | healthy | none |
| K2 | ECT 45, ACT 930, TP 1023 | **P0113, P0117, P0123** (no P1116, no P1124) |
| K3 | ECT 930, ACT 45, TP 34 | **P0112, P0118, P0122** |
| K4 | ECT 820 (≈ 23 °F), TP 120 | **P1116, P1124** |
| K5 | MAF word 0xF540 | **P0103** (no P1101) |
| K6 | MAF word 0x1000 | **P1101** |
| K6b | MAF word 0 | none: no low check engine-off |

KOER (31 82) adds the ECT window 100-240 °F, the MAF low check without the throttle gate, the MAF
window and P0121 (FACT from code, section 3); not run here.

## 7. The wire: circuits and what each fault reads

The thresholds are in the ROM; what a broken wire puts on the pin is hardware. **The check sees
only whether the count is past the threshold**, so the fault layer needs, for each fault kind, the
count the pin settles at and which side of the threshold it falls.

| Pin | Circuit | Open signal wire | Signal shorted to ground | Signal to VREF (5 V) | Signal to battery |
|---|---|---|---|---|---|
| ECT, ACT (C421 38, 39; INFERENCE, `connector-c421.md`) | NTC thermistor to signal return, pulled up in the module | high: 1023 for a lone pull-up, about **941** with FTE1's inferred 19.2 k pull-up and about 220 k to return. Either is past 930 → **P0118 / P0113** | 0 → **P0117 / P0112** | 1023 → P0118 / P0113 | clamped at 1023 (INFERENCE) → P0118 / P0113 |
| TP (89) | 3-wire potentiometer on VREF and signal return, ratiometric | the module's input bias: UNKNOWN. Low → P0122, high → P0123, mid-scale → no circuit code (an in-range wrong value) | 0 → **P0122** | 1023 → **P0123** | 1023 → P0123 |
| | | VREF feed open: wiper at return, 0 → P0122 (INFERENCE) | return open: wiper at VREF, 1023 → P0123 (INFERENCE) | | |
| MAF (88) | an absolute 0-5 V sensor with its own supply (INFERENCE: battery-fed, 4 wires) | the bias: UNKNOWN. Low → TP air at once, P0102 only off idle; high → P0103 | 0 → as open-low | 1023 × 64 → **P0103** | clamped → P0103 |
| | | sensor supply or ground open: output 0 → as low (INFERENCE) | | | |
| VPWR (`ext:8`, module-internal divider) | battery through a divider (INFERENCE: 5.6:1, ledger) | no code; see 3.5 | | | |

Labels:

- **UNKNOWN (hardware): the bias and pull-up values on RUTH's board**, and so the exact count of an
  open TP or MAF wire and of an open thermistor. Settled by measuring a powered module: the pin
  voltage with the sensor unplugged, and the resistance from each signal pin to VREF and to signal
  return with the module unpowered. Until then the build should take them as parameters marked
  UNKNOWN, as `faults.md` §1.1 does.
- **INFERENCE: the thermistor network.** `boards/eec-v/fte1-held-inputs-v4r.md` derives a 19.2 k
  pull-up and a load of about 220 k to return from FTE1's function 1:2132 and a Ford part table.
  RUTH's 1:20C6 has different breakpoints but reads within about 2 counts of it (633 counts at
  68 °F against FTE1's 631 at 20 °C), so the same network is likely; then an open thermistor reads
  about 941 counts, **only 11 counts past RUTH's 930**. A model that opens the wire to "5 V" and
  one that opens it to 941 give the same code; a model with a weaker load (below about 207 k) would
  not. Confirm on a module as above.
- **INFERENCE: short to battery** reads full scale through the input clamp, as `faults.md` §1.1;
  whether it lifts VREF is UNKNOWN there too.
- A series resistance (a corroded connector) moves a thermistor colder, and needs the pull-up
  value: UNKNOWN as above.

## 8. What the build needs that the emulator lacks

1. **No way to set an `ext:` word (FACT).** `set_ad` takes channels 0-15 only; the bench puts its
   `koeo_ad_counts` converter words once at plant select (`session/mod.rs`, plant select); the
   engine plant writes them every step. MAF, VPWR, HEGO and knock faults need a converter-word
   setter or the fault layer's pin overlay.
2. **No override of a plant-driven pin (FACT).** On the engine plant `set_ad` on `ad:3`, `ad:8`,
   `ad:9` answers "the plant drives this channel; the value is kept and used once the plant stops";
   `[plant.inputs] held` refuses the modelled roles (`ledger.rs`, `resolve_held`). The scratch
   ledgers of section 1 worked round it as an experiment only. The fault layer must apply after
   the plant's input push (as `faults.md` §2.1 plans, at the core read points).
3. Wire faults applied at key-on only: the held route cannot change mid-run. A fault that starts
   while the engine runs (to time the filter on the engine) needs the overlay.
4. `scan_self_test koeo`, `scan_codes pending/stored` and `set_pip_rpm` on the bench were enough for
   everything else.

## R13b: why the MAF-open engine stalls

2026-11-29, on branch `maf-stall`, with the fault layer (`fault_add maf counts 0`, an open or
grounded MAF signal wire; no scratch ledger, no hold). The question was why runs E3/E4 stall
lean at 10 % throttle: (a) RUTH's throttle-air estimate is too low for this air flow, (b) the
plant gives the throttle-air path wrong inputs, or (c) something else in the module.

**Verdict: (c), real strategy behaviour that the run's start condition triggers (FACT for the
mechanism, from code and runs; INFERENCE, strong, that a real module does the same).** RUTH freezes
its closed-throttle learn while the MAF reads out of range. After a keep-alive loss the learned
closed throttle starts at its calibrated default of **250 counts**. Every fresh emulator session
starts with keep-alive memory lost (the first battery connection; `r2-fuel-air.md` section 3).
With the wire open from key-on the default never moves. The plant's 10 % throttle is 248 counts, so
RUTH reads the throttle as **closed** and substitutes the idle air (about 1000 counts) for a charge
of 2400-3600 counts. Lambda goes to 2-3 and the engine stops 1.3 s after the tip-in. It is not (a):
the throttle-air table agrees with the plant within -14 % to +12 % at 10 % throttle once the closed
throttle is learned, and the engine then runs. It is not (b): no plant input to the path is wrong
enough to matter (R13b.4). **No plant change is proposed.**

### R13b.1 The substitute, traced (FACT, code; checked against the runs to one count)

| Step | Code | What |
|---|---|---|
| Air in use | 0:3570-0:3595 | 0x019A := 0x0352 while R58 bit 1 is set, else the MAF air R87 (word 0x0186) |
| Switch | 0:3371-0:338E, 8:3094-8:30A5 | R68 bit 4 is set on the PIP path at the first sample below 0x12C0. R58 bit 1 copies it in the background task, **up to 80 ms later** (runs `free`, `dyno`) |
| Throttle air | 8:2ECF-8:2F87 | 0x0258 = cell of 1:249A (rows fn 1:242E of **TP above closed 0x017A**, columns fn 1:244E of rpm) × 256, less the EGR and 1:4166 terms (0 here) |
| Filter | 8:2FD3-8:3004 | 0x0260 = 0x0258 through the filter 8:27A4 (rate 1:242C) |
| Temperatures, baro | 8:2C08-8:2C48 | 0x0350 = cell of 1:3098 (ECT row, ACT column) × **0x089B** × fn 1:3080(ACT) / 0x7780 |
| Substitute | 8:30A8-8:30DC | 0x0352 = 0x0350 × 1:3004 (4803) × 0x0260 / 2^30 (normalised multiply: `norm`, `ml3w` with the high word, shift by n + 14). Run `keyon` at 30.0 s: 30217 × 4803 × 7567 / 2^30 = 1022.8, and RAM holds 1022. Run `dyno` at 1100 rpm: 2378.9 against 2378 |
| TP above closed | 8:4868-8:4870 | 0x017A = R79 (processed TP, 0x0178) − R7D (**learned closed TP, 0x017C**), held at 0 or above |

Units as the ledger has them (`ram.air_charge`): one count of 0x019A, 0x0352 and 0x0186 is 2^-22
lb (0.10814 mg) of air per intake event. The probe converts the plant's cylinder flow into the same
counts: `cyl_air_kgh / 3.6 / (rpm / 120 × 6) / 0.10814 mg`.

### R13b.2 The closed-throttle learn (FACT, code 8:45B6-8:4787; calibration read from the image)

- **Default (8:45CD-8:45F2).** With keep-alive memory lost (R58 bit 7), or the keep-alive word
  0x08E6 below 1:2078 = 0x3E80, the routine loads R7D, 0x1506 and 0x1508 with **1:2072 = 0x3E80
  (250 counts)** and loads 0x08E6 with that plus 1:207A = 0x1900.
- **Gate (8:46A5-8:46F5).** The pass counter 0x150A is **zeroed while R74 bit 4 or bit 5 is set**.
  R74 bit 5 is the MAF "out of range now" bit (section 2). Otherwise it counts passes in which
  the throttle is closed (Rca bit 7), TP is at or below R7D, or the load 0x1314 is below 1:207E =
  0x1C29, and TP is also within 1:649C = 0x1680 of 0x1500.
- **Learn (8:46F7-8:4768).** It runs only when 0x150A reaches 1:64AD = 5. R7D is then filtered
  toward R79 (8:27A4: down at 1:649E, up at 1:64A0 under further gates) and clamped to **1:2074 =
  0x1900 (100 counts) .. 1:2072 = 0x3E80 (250 counts)**.
- **Never written to keep-alive memory on RUTH (8:476B-8:4787).** The store to 0x08E6 / 0x1508
  is skipped because 1:64AC = 00. A learned R7D therefore lasts only as long as the RAM that holds
  it.
- Runs `r13b_learn` / `r13b_learn_healthy` (eec-bench, `probes/r13/`). Healthy, R7D goes from
  0x3E80 to 0x2C00 (176 counts, the plant's closed TP) within 10 s of the start while 0x150A
  counts. With the wire open from key-on, R74 = 0x20 from the start, 0x150A stays 0, and R7D stays
  0x3E80 for the whole run.

### R13b.3 Runs (`probes/r13/probe_r13b.rs` → `probe_r13b_<run>.out`)

The probe copies to `emulator/tests/` and runs as `PROBE_RUN=<run> cargo test --release --test
probe_r13b -- --nocapture`. Warm start as `tests/faults.rs` (`ambient 20`, `warmup 1`,
`engine-temp 88`, `start`, `wait 10`, then 20 s of idle). Neutral unless a dyno is named. Nothing
writes the module's RAM, calibration or code. `ratio` = 0x0352 / the plant's charge.

| Run | Condition | R7D (closed) | At 10 % throttle | Outcome |
|---|---|---|---|---|
| `sweep` | healthy MAF, throttle 0-15 % held 8 s each | 176 counts | 3957 rpm, 27 kPa: 0x0352 981, plant 854 (1.15); MAF air 872 | 0x0352 / plant = 1.37 (idle), 1.51, 1.82, 1.59, 1.16, 1.15, 1.07, 0.95 at 0, 2 ... 15 %; the MAF air reads 2-7 % over the plant (RUTH adds unmetered air, `r3-fuel-scaling.md`) |
| `dyno` | speed held by a dyno (a test-cell condition) at 1100 / 1600 / 2500 rpm, 10 %, healthy 10 s, then the wire opened | 176 | 0x0352 2378 / 2008 / 1487, plant 2764 / 2066 / 1324: **0.86 / 0.97 / 1.12** | lambda 1.15-1.20 at 1100 rpm, back to 1.00-1.03 within 3 s in closed loop. P0102 (R7C bit 3) after 7-8 s, then open loop at 0.63-0.92 |
| `free` | 10 % in neutral, steady, then the wire opened | 176 | 3928 rpm: 954 against 842 (1.13) | **Transient (FACT):** for 60 ms R58 bit 1 is still clear and 0x019A is the MAF air of a zero reading (449, 236, 130), and lambda peaks at 2.26-2.99. From 80 ms 0x019A = 0x0352 and lambda is 0.96-1.02. No stall |
| `tipin` | wire opened at warm idle, 5 s, then 10 % | 176 | 0x017A = 72 counts; 0x0352 2657 against plant 1531-2808 during the tip-in | rich at idle (0.64, ratio 1.39). No stall; 3593 rpm after 2 s |
| `keyon` | **wire open before key-on** (as E3/E4) | **250** | TP 248 → **0x017A = 0**; 0x0352 848-1072 against plant 2435-3336 (**0.29-0.45**) | **lambda 1.5 → 3.0, stopped 1.3 s after the tip-in** (E3: 1.4 s) |
| `keyon` 2 % | as above, 2 % | 250 | TP 190: 0x0352 / plant 0.95-1.06, lambda 0.85-0.91 | runs. The 2 % opening adds little air over the idle valve |
| `keyon` 20 % | as above, 20 % | 250 | TP 321: 0x017A = 71 counts (true 145); ratio 0.43-0.73 | lambda 1.2-2.0, surging between 1900 and 3400 rpm; not stopped in 2 s |
| `kam` | healthy start and idle, stop, **key off with the battery kept**, wire opened, key on, start, 10 % | 185 (kept in RAM) | 0x017A = 63 counts; ratio 0.85-1.34 during the tip-in, about 1.0 at 3600 rpm | lambda 1.1-1.7 for 0.4 s, then 0.96-1.15. P0102 after 7 s, then 0.73-0.86. **No stall** |

E3 (section 3.4) read 0x017A = 0x0511 (20 counts) at TP 248, so its R7D was about 228 counts (calc
248 × 64 − 0x0511 = 14575 = 227.7 counts). INFERENCE: a few learn passes ran in that start before
R74 bit 5 latched. Not traced; the mechanism is the same.

### R13b.4 Each input of the substitute against the plant

- **TP above closed (the cause).** The pin is right: the plant's 176 + 724 × throttle counts reach
  0x0388 (248 counts at 10 %). The module's closed value is the 250-count default, not the plant's
  176. The fault is in what the module has learned, not in the plant's input (FACT, runs).
- **rpm, ECT, ACT (FACT, runs).** The rpm word 0x0176 follows the plant (E3: 0x1130 = 1100 rpm
  at the plant's 1114). The temperature term 0x0350 holds at 28900-31300 in every run, with no
  step at the fault.
- **Barometric ratio 0x089B = 216 (27.0 inHg), the keep-alive-loss default 1:3785 (FACT, every
  run).** The learn needs 100 s of warm cruise (`r2-fuel-air.md` section 3), which no run here
  holds. A module with the learn done would hold about 0xEF (29.9 inHg) on this plant (step N1,
  `r3-fuel-scaling.md`), and its substitute would be 239 / 216 = 1.107 times these figures (FACT
  that 0x0352 is linear in 0x089B; the learned value is from that run). That moves the dyno ratios
  to 0.95 / 1.07 / 1.24: second order, and not the stall.
- **The plant's throttle law.** The plant's air at 10 % (58-65 kg/h, choked through 58 mm ×
  0.1^1.5 × Cd 0.8) and its TP law (`tp_closed` 176, `tp_wot` 900, linear) are stand-ins (engine
  file, INFERENCE / PLACEHOLDER). The verdict does not depend on them. With RUTH's closed TP stuck at
  250 counts, any throttle whose TP is below 250 counts reads as closed. The ROM's own KOEO window
  for a healthy closed TP is 130-250 counts (1:6494 / 1:6498, section 3.3), so a real sensor at rest
  sits below the default. On this plant the TP crosses 250 counts at (250 − 176) / 724 = 10.2 %
  throttle.

### R13b.5 What a real car would do (INFERENCE, strong; code FACT, hardware UNKNOWN)

A real RUTH module behaves the same way when its MAF reads out of range from the first start after
a keep-alive loss: a battery disconnected, then reconnected with the MAF unplugged or its wire
broken. Small openings then read as closed until the TP passes 250 counts (1.22 V on a 5 V scale).
The engine stumbles lean on a gentle tip-in, and a larger opening is fuelled for only the opening
above 250 counts. With the closed throttle learned (an engine driven since the battery was
connected, and a module that keeps that RAM through key-off), the substitute is within -14 % to
+12 % of the plant at 10 % throttle and the engine runs. What would confirm it: a car with RUTH,
the battery disconnected, the MAF unplugged, then a tip-in; or the TP closed voltage of a Mondeo 2.5
sensor (UNKNOWN) to say how far into the pedal the dead band reaches.

Residual, not the stall (FACT, runs; cause UNKNOWN). With the closed throttle learned, 0x0352
over-reads the plant at idle (1.37-1.43, lambda 0.58-0.67 with the fault at idle) and at small
openings at high speed in neutral (1.5-1.8 at 2-6 %, 1100-2500 rpm). Either RUTH's closed-throttle
and low-opening cells of 1:249A expect more air than the plant's idle valve and plate pass, or they
are calibrated for a loaded engine. It is a candidate R5 point (plant against ROM), not a fix: the
plant's idle valve area and plate law are INFERENCE values in the engine file, and the real idle air
of the Duratec 25 is UNKNOWN here.

### R13b.6 What this means for tests and for the emulator

- No change to the plant, the engine file or the ledger.
- A P0102 test on the engine plant does not need a dyno hold. It should start the way a real fault
  appears: drive first (a healthy start, so the closed throttle is learned), then pull the wire,
  either while the engine runs (`dyno`, `free`, `tipin`) or key off with the battery kept and the
  wire pulled before the next start (`kam`). A test that pulls the wire before the first start
  after a battery connection meets the stall above. That is real behaviour, and such a test must
  name the condition.
- UNKNOWN (hardware): which RAM a real EEC-V keeps alive through key-off. RUTH keeps R7D only in
  RAM (1:64AC = 00). Its re-default runs only when keep-alive memory is lost (8:45CD), which suggests
  the code expects R7D to survive a key-off (INFERENCE). The emulator keeps all RAM while the
  battery is connected.

## Still open

- ~~The MAF-open tip-in stall (3.4)~~: traced in R13b. What R13b leaves open: the throttle air's
  over-read at idle and at small openings (R13b.5), the TP voltage of a real closed throttle, and
  which RAM a real module keeps through key-off (R13b.6).
- KOER (31 82) with these faults: not run; the windows are read from code only.
- The intermittent codes P1117 (0x0A14), P1112 (0x0A10), P1125 (0x0A16), P1100 (0x09FC): 0:6E12
  (called from the monitor executive 8:742B) counts the R74 bits per sensor into 0x1570-0x1574 while
  a monitor runs, gated by the P1000 record 0x09EE bit 5 (0:6F37, 0:6F97), which never stays set on
  RUTH (`r3-obd-selftest.md` 6.4). INFERENCE that they cannot set on this calibration; the tail
  0:6FE7 onward was not read. None appeared in any run's mode 03, 07 or 33 list.
- R69 bit 5 (the ACT substitution's switch): 8:806D and 0x1152 not read.
- The VPWR pin fault was not run (no setter).
- The R7C writer 8:DF93/8:DF98.
- The converter's reference and full scale for `ext:` words (the ×64 reading is INFERENCE).
