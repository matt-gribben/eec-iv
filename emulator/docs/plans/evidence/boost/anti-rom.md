# ANTI (GHAJ0, Escort RS Cosworth 2.0 turbo): boost control traced end to end from the ROM

Image: `research/09-calibrations/GHAJ0/roms/ANTI.bin` (57344 bytes, file offset = address - 0x2000;
the main tree and the `edis-e4` worktree hold the same file). Listings were made with the existing
`eec-dis` release binary; the scripts are in `tools/` (`anti_lst.py`, `anti_lst2.py` decodes the
inline arguments of the fault helpers 0x40F8 / 0x41FE / 0x4456 / 0x4459, `anti_calls.py` finds call
sites, `anti_dump.py` / `anti_dump2.py` dump the calibration, `anti_kpa.py` does the unit arithmetic,
`anti_timers.py` decodes the timer table). The listings (0x7915-0x8100 and
0x2000-0xBFFF) came from `tools/anti_lst.py` and are not kept; `eec-dis` regenerates them. No cargo run and no bench run was made
in this step. The run results quoted are from the earlier traces in
`research/05-hardware-io/anti-definition/trace-2.md`, `trace-4.md` and `trace-5.md`, and are marked as such.

Labels: **FACT** (code or ROM bytes, with the address), **FACT (run)** (an earlier eec-bench run that
a trace recorded), **INFERENCE** (reasoned, reason given), **UNKNOWN** (nothing bounds it).

Base registers (FACT, the inline-word decode in `g1-lst.py`; checked by 0xDD41 = Rfe + 0x1AA + 0x43):
Rf0 0xC000, Rf2 0xC1C4, Rf4 0xC79E, Rf6 0xCF34, Rf8 0xD31E, Rfa 0xD872, Rfc 0xDADA, Rfe 0xDB54;
R76 = Rfe + 0xFF = 0xDC53 (0x2CFC). Short-index RAM bases (FACT, trace-4): R6a 0x0180, R6c 0x0280,
R6e 0x0380, R70 0x0480, R72 0x0580, R74 0x07C0. Offsets of 0x80 or more are negative.

Units used below. Timer tick 2.4 µs (0x065B9AAB = 256 / 2.4 µs; 0xCB73 = 52083 ticks = 125 ms).
RPM x 4 = Ra4. TP above closed = R90 = A/D counts x 64. **MAP 0x02F8 = 1/512 inHg absolute**:
INFERENCE before, now close to FACT, because every breakpoint of 0xD2D2 lands on a round kPa value
with that scale (17, 58, 88, 105, 125, 150, 175, 200, 225 kPa; table in §1). 1 inHg = 3.38639 kPa.

## 0. Summary for the plant builder

- **Sensor:** a frequency MAP sensor on HSI2, rising edges only. The transfer is 0xD2D2: 114.9 Hz =
  17 kPa abs up to 255 Hz = 284.5 kPa abs, and sea level is about 154 Hz. BP is that same sensor read
  at key-on with the engine stopped (0x7ECE), held in 0x0756/0x0757.
- **Air metering is MAF, not speed-density** (byte 0xCF3E = 1 selects load 0x031C from MAF). Live MAP
  does not reach fuel or spark. MAP is used only by the boost controller, the overboost fuel cut, and
  the key-on BP sample. The plant must still produce the MAF flow that matches the boosted airflow,
  and must always drive HSI2.
- **Controller:** a PI loop, run once per PWM period (40 Hz). Duty 0x02E0 = base-table cell x ACT
  term + P + I, clamped between 0 and 0x8000 in code. It drives HSO 6 at 40 Hz (HSO 7 if 0xD878 = 14;
  ANTI has 13). **More duty gives more boost**, because positive error (target above measured) adds duty.
- **Target:** 0xC5E0 (TP x RPM) x the ECT, ACT and BP multipliers (the knock and RPM-switch
  multipliers are calibrated out) x a WOT-only multiplier 0xC6BC. The WOT multiplier holds
  73/64 for about the first 5 s above 153 kPa, then falls to 64/64 at 8 s.
  - WOT target: about 209-213 kPa abs at 2400-4350 rpm in the first seconds, and 186-195 kPa abs once
    the extra has decayed.
- **Overboost:** set when measured MAP exceeds the target by more than 32.1 kPa, above 2750 rpm, with
  TP above 300 counts. It logs fault 0x43 (code 353). After 17 failing self-test passes, while the
  error is still past -4260, it cuts all injectors through Reb.6 -> Rae.0 -> Re5.2.
  - The mirror case (MAP more than 32.1 kPa under target) logs fault 0x42 (code 352).
  - A MAF-load ceiling 0xD302 (1.5-1.75 x the load unit), held for 100 ms, logs fault 0x0A
    (code 128). It then latches the boost controller off (duty 0) for the rest of the key cycle.

## 1. Sensor: HSI2 frequency to MAP

| Item | Address | Bytes / value | Label |
|---|---|---|---|
| MAP mode byte (MAP sensor on HSI2, BP from MAP) | 0xC4D8 ([Rf2+314]) | `01` | FACT |
| HSI2 handler: in MAP mode only rising edges (R83.2) are timed; period 0x053C = edge time - previous (24-bit 0x053E/0x0542); edge count Rab++ (saturating at 255); R60.6 set | 0x65BA-0x65DE | code | FACT |
| No-edge timer 0x0137: byte, +1 per 1/1024 s, saturating (timer-table entry 0xBA73 `20 37 01`); cleared at 0xBCA3 when R60.6 is set | 0xBA73, 0xBCA3 | code | FACT |
| MAP update 0x7E2F, run from the boost routine only when Rab != 0 (0x7927) | 0x7920-0x7932 | code | FACT |
| - skip the update (re-arm the reference time) if 0x0137 > [0xDC9C] | 0xDC9C | `9a` = 154 (ms) | FACT |
| - skip if the last period < [0xDC8A] (above 291.4 Hz) | 0xDC8A | `96 05` = 1430 ticks | FACT |
| - average period = (last edge time - reference) / edge count; X = 0x065B9AAB / period = Hz x 256 | 0x7E89-0x7EAA | `a1 ab 9a 30 a1 5b 06 32 8c 34 30` | FACT |
| - 0x02F8 = 0xD2D2(X) | 0x7EAD-0x7EB4 | | FACT |
| - after BP capture (Rad.5): 0x041C += (0x02F8 - 0x041C) x [0xD8D8]/65536 per pass | 0xD8D8 | `00 30` = 12288 (0.1875) | FACT |
| On MAP fault (Rdc.2): 0x02F8 = [0xD048] << 6 = 15296 (29.875 inHg, 101.2 kPa), also into 0x041C, on each update while Rdc.2 is set (the branch at 0x7E2F `32 dc 22` clears Rab, then stores at 0x7E47). Only edges make Rab nonzero, so with no edges no update runs (0x7927) and 0x02F8 and 0x02F0 (stored only at 0x7935) keep their last readings; the substitute appears once edges return while Rdc.2 is still set, or with edges out of range | 0x7E2F-0x7E52 | `af f7 14 01 34 09 06 34` | FACT |

0xD2D2 (word pairs, X descending; bytes
`ff ff 00 a8 00 ff 00 a8 80 ed e1 84 b8 d7 1f 76 97 c5 5c 67 80 b5 94 58 d7 a6 d2 49 ee 9b 05 3e 40 93 fb 33 dc 84 43 22 e4 72 0a 0a 00 00 0a 0a`).
The X and Y values are FACT; the kPa column is the 1/512 inHg scale:

| HSI2 Hz | X | 0x02F8 | inHg abs | kPa abs |
|---|---|---|---|---|
| ≤ 114.89 | ≤ 29412 | 2570 (floor) | 5.02 | 17.0 |
| 132.86 | 34012 | 8771 | 17.13 | 58.0 |
| 147.25 | 37696 | 13307 | 25.99 | 88.0 |
| 155.93 | 39918 | 15877 | 31.01 | 105.0 |
| 166.84 | 42711 | 18898 | 36.91 | 125.0 |
| 181.50 | 46464 | 22676 | 44.29 | 150.0 |
| 197.59 | 50583 | 26460 | 51.68 | 175.0 |
| 215.72 | 55224 | 30239 | 59.06 | 200.0 |
| 237.50 | 60800 | 34017 | 66.44 | 225.0 |
| ≥ 255.00 | ≥ 65280 | 43008 (top) | 84.00 | 284.5 |

Linear between the points. The plant inverts this: Hz = interpolate(kPa). Sea level (101.3 kPa) is
about 154.0 Hz.

Measured value for the loop, 0x7D1A-0x7D7F (FACT):
- R3c = 0x02F8.
- When Rad.5 is set and a steady state is held for [0xD2C8] = 350 ms, the filtered 0x041C is used
  instead. Steady means all of these:
  - |TP - 0x0100| ≤ [0xD2D0] 320;
  - |RPM x 4 - 0x0102| ≤ [0xD2CA] 200;
  - [0xD2CE] 4000 ≤ RPM x 4 ≤ [0xD2CC] 4000.
- **Min and max are both 4000** (bytes `a0 0f a0 0f`), so the filtered path is used only at exactly
  1000 rpm. In practice the loop sees the unfiltered period average.
- 0x02F0 = 0xC5C4(R3c), stored at 0x7935. The pairs are (65535, 65208), (37888, 65208), (2560, 3277),
  (0, 0), bytes `ff ff b8 fe 00 94 b8 fe 00 0a cd 0c 00 00 00 00`. That is linear:
  0x02F0 = 897.55 x inHg - 1211 = 265.05 counts per kPa, capped at 65208 (74 inHg, 250.6 kPa). FACT
  (arithmetic).
- With 0xC4D8 = 0 the measured value would be MAF load 0x031C (0x791C) instead. Not ANTI's setting.

MAP sensor fault, fault index 0x09 (0x2EF8-0x2F20). It is enabled by [0xC1E4] = `01`, and fails when
any of the following holds:
- 0x0137 > [0xDC9C] 154, i.e. no edge for 154 ms;
- period [0x053C] > [0xDC8C] = `e0 10` = 4320 ticks (below 96.5 Hz);
- period < [0xDC8A] 1430 ticks (above 291.4 Hz).

The 0x40F8 inline flag `14` sets pending bit 0x01D6.4. The scall 0x41FE at 0x3F8A (inline
`10 02 04 dc`) copies that bit to **Rdc.2**.
- Thresholds are read at Rfe + 0x1AA + index and increments at Rfe + 0x1FB + index (0x4116-0x412E).
  For 0x09 that is increment [0xDD58] = `ff` (255) and threshold [0xDD07] = `fa` (250). A single
  failing pass saturates the counter 0x0185 (0x017C + 9) at 255 > 250 and sets the pending bit.
- Release (0x4144-0x4159): each passing pass lowers the counter by 1. The bit clears when the counter
  drops below 250 - [0xD049] 5 = 245, i.e. 11 passing passes of the 0x21E6 list after the edges
  return.
- While the counter 0x0185 is non-zero, the load-limit check 0x7FFB is skipped too (0x8009, 0x8048).
- FACT (code, bytes). This is why the README
found 0x041C = 15296 at 90 Hz: that is the MAP-fault substitute, not a bench oddity. INFERENCE (strong;
the value matches [0xD048] << 6).

## 2. BP latched at key-on (0x0756/0x0757)

Routine 0x7ECE, run from the boost routine when Rab != 0 (FACT, code; the ms counter is R66):
- If R66 ≤ 25: 0x041C = 0x02FA (the last MAP).
- If 26 ≤ R66 < 2000 and R2d.4 is clear: track the peak 0x02FC.
  - While |0x041C - 0x02FA| ≤ [0xD2C4] (`4d 00`, 77), set Rad.6 and filter with k = [0xD2C2] (`9a 19`, 6554).
  - 8 stable passes (0x02F6) or 2 unstable passes (0x02F5) end the sample.
- End test at 0x7FA9. The sample is accepted if Rad.6 is set, peak - [0xD2C6] (`80 00`, 128) ≤ 0x041C,
  and Rdc.2 is clear. Then 0x0756 = 0x041C << 2, provided that is above 0x8000, i.e. MAP 16-32 inHg
  (54.2-108.4 kPa).
  - Rejected: 0x0756 keeps its kept value if 0x0744.7 is set, else ([0xD048] = `ef`, 239) << 8 (0x7FE6).
- At R66 ≥ 5000 (0x7EDB, `89 88 13 66`): Rad.5 is set. If the sample was accepted (Rad.4), 0x0756 is
  rewritten and the keep flag 0x0744.7 is set (0x7EEE-0x7F00).
- BP byte 0x0757 = MAP / 64 (1/8 inHg). The default 239 = 29.875 inHg = 101.2 kPa.
- FACT (runs, trace-4 §1): a start before the 5 s mark runs the software restart 0x5149, which loses
  the sample. 0x0744 and 0x0756 lie above the cleared range 0x0016-0x0691.

What BP feeds (FACT, from the traces):
- boost target multiplier 0xC52A (flat 128 = 1.0, bytes `ff 80 00 80`, so no effect);
- spark base blend 0xD46E;
- spark-limit retard 0xD586 (-2° below BP 208 = 26 inHg);
- open-loop/dead-time blend 0xD8FA/0xD910 (`ff 80 d8 80 d4 00 00 00`: switch between 212 and 216);
- cranking term 0xC902;
- idle-air BP ratio 0xD9C6/0xD9D0.

Item 6 below covers what happens when BP is never written.

## 3. Where the boost routine runs, and its off conditions

- **Rate.** 0x7915 is in none of the three background lists. The dispatcher (0x216B-0x2171,
  `30 eb 06 71 fe eb c9 15 79`) pushes 0x7915 after the next list item only while Reb.0 is set.
  Reb.0 is set only at 0x2106 (init) and 0x7DF6, where the PWM on-edge is scheduled. 0x7D80 is
  called from the HSO service at 0x58EF. So **the target, PI and accumulator are updated once per PWM
  period**, 40 Hz. FACT (code). Cross-check: the accumulator step below gives 8160/s, which matches the
  run in trace-4 §2.
- **Enable:** byte 0xC4EC ([Rf2+328]) = `01`. If it were 0, 0x7915 would skip to 0x7976 and 0x7D80 would
  not drive the output. FACT.
- **Loop off** (0x7976: duty 0x02E0 = 0, P 0x02E8 = 0, I 0x02E2 = 0, 0x02EA = 0x4000, 0x02DE = 0x8000,
  ramp 0x04E2 = 0x8000) when any of these holds (FACT, 0x7939-0x794F):
  - Rda.2, the low-RPM/crank flag (set below 300 rpm, cleared above 475 rpm; trace-5);
  - Re1.3, MAF implausible (0x8547-0x8588), on any of:
    - Rdc.3;
    - **below** RPM x 4 [0xDC9A] = 8000 (2000 rpm), MAF raw 0x011A > [0xDC96] = 62720. At 0x8553 `jc`
      skips this test when RPM x 4 ≥ 8000. Fault 0x0C at 0x2F25 has the same gate;
    - 0x011A < [0xDC98] = 1920 at any RPM.

    It holds [0xC208] = 3 passes;
  - Rdc.3, MAF fault (faults 0x0B/0x0C, codes 157/158);
  - Rdc.2, MAP fault (fault 0x09, code 126; only in MAP mode);
  - R92.7, the load-limit trip (§7).
- **Sensor-fault fallback, Reb.1** (0x7B60). Reb.1 is set when any of these is set:
  - Rdc.4, TP faults 0x05/0x06 (codes 122/123) on 0x0118;
  - Rdc.5, ACT faults 0x00/0x01 (112/113) on 0x010E;
  - Rdc.7, ECT faults 0x02/0x03 (117/118) on 0x010C.

  With Reb.1 set:
  - target 0x02E4 = 0xC584(RPM) = 24576 flat (`ff ff 00 60 00 00 00 60`), which is 97.3 kPa abs, i.e. no boost;
  - 0x02DC = 0xFFFF, so the base duty comes from 0xC64E and never from 0xC71F. FACT (0x795F-0x7974,
    0x7AEE).

  The Rdc bit mapping is FACT: scall 0x41FE inline at 0x3F66-0x3F78 (`03 00 20 dc`, `c0 00 10 dc`,
  `0c 00 80 dc`), and the range tests 0x2ED6-0x2EF1 and 0x2F60-0x2F69. The sensors named are from the
  pin map and runs (trace-7).
- **Calibration overrides** (both 0, so off). FACT:
  - [0xD446] ([Rf8+128], `00 00`): a non-zero value would be the fixed target;
  - [0xD448] ([Rf8+12A], `00 00`): a non-zero value would be the fixed duty.

## 4. Boost target 0x02E4 (0x7996-0x7A33)

0x02E4 = C5E0 cell x 256 x K x E x A x S x P x W x R, saturated at 0xFFFF (0x7A22). FACT (code):

| Term | Source | Bytes / values | Effect on ANTI |
|---|---|---|---|
| C5E0 cell | table 0xC5E0, 10 x 11, rows 0xC294(TP 0x0090), cols 0x0530 = 0xD6CC(RPM x 4) | below | the target |
| K knock | 0xC560(Rc7) when R0C.1 (HSI1 knock input on, needs 0xD35F != 0); else 0x8000 | `ff 7f 00 80 00 80 00 80` flat 1.0; 0xD35F = 0 | none (knock path closed twice: 0xD35F = 0, 0xD352 = 127) |
| E ECT | 0xC504(Ra7), byte, /128 | (127,96) (125,115) (120,128) (-128,128), bytes `7f 60 7d 73 78 80 80 80` | 1.0 up to ECT byte 120; 0.90 at 125; 0.75 at 127. At 2 °F per count (ledger INFERENCE): 240 °F, 250 °F, 254 °F |
| A ACT | 0xC512(Ra8), byte, /128 | (127,13) (68,130) (61,130) (50,128) (-128,81), bytes `7f 0d 44 82 3d 82 32 80 80 51` | 1.0 at byte 50, 1.016 from 61 to 68, then falls to 0.10 at 127. Below 50 it falls to 0.63 at -128 |
| S RPM switch | 0xC5A8(RPM) only if Rc9.7 (port 0x0930 bit 3) and 0xD362 != 0 | flat 1.0; 0xD362 = 0 | none |
| P BP | 0xC52A(0x0757), /128 | flat 128 | none |
| W WOT | 0x02EA = 0xC6BC cell << 8 (64 = 1.0) when R24.0; else 0x4000 | below | up to 73/64 |
| R ramp | 0x04E2 from 0x7BE7, which returns 0x8000 at once when [0xC4DA] = 0 | `00 00` | none (ramp off) |

There is **no gear input** in the target path. The only inputs are TP, RPM, ECT, ACT, BP, knock,
the switch input and boost time. FACT (listing 0x7996-0x7A33).

Axes (FACT bytes):
- Rows: 0xC294 maps TP x 64 to a row: 0 -> 0, 16000 -> 5, 28800 -> 7, 44800 -> 9 (bytes
  `ff ff 00 09 00 af 00 09 80 70 00 07 80 3e 00 05 00 00 00 00`). So the rows are TP above closed
  0, 50, 100, 150, 200, 250, 350, 450, 575, 700 A/D counts.
- Columns: 0xD6CC maps RPM x 4 to a column: 3000 -> 0, 9600 -> 4, 20000 -> 8, 22800 -> 9,
  26800 -> 10. So the columns are 750, 1162.5, 1575, 1987.5, 2400, 3050, 3700, 4350, 5000, 5700,
  6700 rpm.

0xC5E0 cells (bytes; 0x02E4 = cell x 256 at unity multipliers):
```
TP\rpm  750 1163 1575 1988 2400 3050 3700 4350 5000 5700 6700
  0      13  13  13   9   4   4   4   4   4   4   4
 50      83  77  64  45  33  19  19  19  19  19  19
100     100  96  90  82  79  74  68  58  51  45  38
150     101 102 104 109 128 133 123 120 106  92  72
200     102 105 106 125 157 156 146 141 126 120 110
250     102 106 109 128 169 166 161 156 150 138 128
350     102 106 113 128 177 176 176 175 174 164 148
450     102 106 113 128 183 183 183 182 180 175 154
575     102 106 113 128 196 188 189 189 197 192 161
700     102 106 113 128 196 188 189 189 197 192 161
```
The same cells as target MAP in kPa abs, (cell x 256 + 1211) / 897.55 x 3.386, at unity
multipliers. Arithmetic FACT; the absolute kPa rests on the 1/512 inHg scale:
```
TP\rpm  750 1163 1575 1988 2400 3050 3700 4350 5000 5700 6700
  0      17   17   17   13    8    8    8    8    8    8    8
 50      85   79   66   48   36   23   23   23   23   23   23
100     101   97   91   84   81   76   70   61   54   48   41
150     102  103  105  110  128  133  123  120  107   93   74
200     103  106  107  125  156  155  146  141  126  120  111
250     103  107  110  128  168  165  160  155  149  138  128
350     103  107  114  128  176  175  175  174  173  163  148
450     103  107  114  128  181  181  181  180  178  174  153
575     103  107  114  128  194  186  187  187  195  190  160
700     103  107  114  128  194  186  187  187  195  190  160
```
Part-throttle targets below the real MAP do no harm: the loop would only drive the duty to 0
(wastegate path open). At light TP the targets are below atmospheric; that is the "no boost" request.

**WOT flag R24.0** (0x8156-0x81A7; routine 0x8156 is in background lists 0x21E6 and 0x226A, not in
the key-on list 0x223E). FACT:
- R24.0 sets when TP x 64 > [0xD880] (`40 9c`, 40000) + [0xD87C] (`40 01`, 320) = 40320, i.e. 630
  counts above closed.
- It stays set while TP x 64 > 40000 (625 counts), and clears at or below that.
- At or below [0xD87A] (`c0 01`, 448) Rce = 0xFF (closed throttle).

**Boost-time accumulator 0x02DC** (0x7C5D-0x7CBC). FACT (code, bytes):
- Step basis: 0x02DA = [0xC502] >> 3 = 1638, then << 8 = 419328.
- At WOT with 0x02F0 > [0xC500] (`9a 99`, 39322 = 152.9 kPa abs, about 0.5 bar boost):
  0x02DC += 419328 / [0xC4FE] (`00 08`, 2048) = 204 per pass, saturating at 0xFFFF.
  - That is 8160/s, full in 8.03 s.
- Otherwise: 0x02DC -= 419328 / 0xC53C(0x02F0) = 13104 per pass (0xC53C flat 32, `ff ff 20 00 00 00 20 00`).
  - Full to empty in 5 passes, 125 ms. A short lift or a dip below 153 kPa resets the boost-time
    extra almost at once.
- Row of 0xC6BC and 0xC71F = 0x02DC >> 5, i.e. one row per 8192 counts, about 1.0 s of boost.

0xC6BC, the WOT target multiplier (9 x 11; 64 = 1.0; rows by boost time 0-8 s, columns as 0xC5E0). FACT bytes:
```
row0-5 (0-5 s): 64 64 64 64 69 73 73 72 65 64 64
row6   (6 s)  : 64 64 64 64 68 70 70 70 65 64 64
row7   (7 s)  : 64 64 64 64 67 68 68 67 65 64 64
row8   (8 s)  : 64 64 64 64 64 64 64 64 64 64 64
```
WOT target (row 9 of 0xC5E0 x 0xC6BC) in kPa abs:

| boost time | 750 | 1163 | 1575 | 1988 | 2400 | 3050 | 3700 | 4350 | 5000 | 5700 | 6700 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0-5 s | 103 | 107 | 114 | 128 | 209 | 212 | 213 | 210 | 198 | 190 | 160 |
| 6 s | 103 | 107 | 114 | 128 | 206 | 203 | 204 | 204 | 198 | 190 | 160 |
| 7 s | 103 | 107 | 114 | 128 | 203 | 198 | 199 | 196 | 198 | 190 | 160 |
| ≥ 8 s | 103 | 107 | 114 | 128 | 194 | 186 | 187 | 187 | 195 | 190 | 160 |

The trace-4 WOT run target was 52220 = 201.6 kPa abs at 4500 rpm with 0x02EA 17920 (70/64). That
agrees.

## 5. PI loop and duty 0x02E0 (0x7A37-0x7B37, 0x7B7A-0x7BE6, 0x7C2E)

Error (0x7C2E): 0x02E6 = target/2 - measured/2, clamped to ±0x7FFF. One error count = 2 counts of
0x02F0 = 2 / 265.05 kPa. **Positive error means underboost.** FACT.

Fixed duty and open loop (0x7B7A):

| Condition | Action | Scalars (bytes) |
|---|---|---|
| error ≥ [0xC4DE] 5734 (target - measured ≥ 43.3 kPa); held down to 5734 - [0xC4DC] 410 = 5324 | Reb.7; duty = [0xC4E2] 16712 (51.0 %); P and I cleared | 0xC4DE `66 16`, 0xC4DC `9a 01`, 0xC4E2 `48 41` |
| error < [0xC4E0] (-32604); held up to -32194 | Reb.4; duty = [0xC4E4] 0; P and I cleared | 0xC4E0 `a4 80`, 0xC4E4 `00 00`. Unreachable: it needs measured - target > 65208 |
| both 0xC4DE and 0xC4E0 = 0 | no fixed-duty bands | not ANTI |

FACT (code, bytes). This is why the loop is "open" at low boost: while the turbo is still spooling,
duty sits at 51 % until MAP comes within 43.3 kPa of target. Runs (trace-4 §2): the loop closes from
160 Hz at 2500 rpm part throttle and from 190 Hz at 4500 rpm WOT.

P term (0x7A45-0x7A65). P32 = error x [0xC4FC] (`33 03`, 819), signed. The high word is clamped to
[0xF000 -4096, 0x0FD7 4055], then << 3. 0x02E8 = high word ≈ error x 0.09998. FACT.

I term (0x7A69-0x7ABD):
- I32 = (0x02E2 << 16) >> 3 + error x [0xC4F2] (`9c 00`, 156). The high word is clamped to
  [min, max], then << 3. So 0x02E2 grows by about error x 0.019 per pass.
- Limits (0x7A70-0x7A84):
  - TP x 64 > 0xC782(RPM x 4): max [0xC4F6] (`cd 04`, 1229) and min [0xC4F4] (`cd fc`, -819).
    After << 3 that is +9832 and -6552 (+30.0 % and -20.0 % duty).
  - Otherwise max [0xC4FA] = min [0xC4F8] = 0 (`00 00 00 00`), so no integral.
- 0xC782 (`ff ff c0 2b e0 2e c0 2b cc 24 80 3e b8 24 00 fa 00 00 ff ff`):
  - below 2350 rpm: 64000/65535, so never (no integral below about 2350 rpm);
  - 2355 rpm: 16000 (250 counts);
  - 3000 rpm and up: 11200 (175 counts).

  FACT.

Duty (0x7AC9-0x7B37):
- R3e = high word of (P32 + I32) / 4.
- Base: R3a = cell x 0xC51E(ACT) / 2, i.e. cell x 64 at ACT term 1.0.
- duty = 4 x (R3a + R3e) ≈ cell x 256 x (ACT/128) + 0x02E8 + 0x02E2.
- Clamp:
  - sum ≤ 0: duty 0;
  - sum bit 14 set: 0x8000;
  - otherwise min(sum x 4, 0x8000).

  The **0..0x8000 clamp is in code; no calibrated duty limit exists**. FACT.

Gains per kPa and per second. FACT arithmetic, at 40 Hz:

| Term | Per kPa of (target - measured) | % duty |
|---|---|---|
| P | 13.25 duty counts | 0.040 % per kPa |
| I | 2.52 counts per pass, 100.9 counts/s | 0.308 % duty/s per kPa |

The base table and the 51 % fixed duty do most of the work.

Base duty table choice (0x7AE6-0x7B01). FACT:
- **0xC71F** when R24.0 (WOT), Reb.1 is clear and 0x02DC != 0xFFFF. Rows are 0x02DC >> 5 (boost
  time), columns as before. In practice that is the first 8 s above 153 kPa, or always at WOT below
  that, where 0x02DC stays at 0.
- **0xC64E** otherwise. Rows are TP, columns RPM.
- Cell scale: 1 = 256/32768 = 0.78 % duty at ACT term 1.0.

0xC64E (TP x RPM). FACT bytes:
```
TP\rpm  750 1163 1575 1988 2400 3050 3700 4350 5000 5700 6700
0-50     0   0   0   0   0   0   0   0   0   0   0
100      0   0   0  38  40  40  40  38  38  38  38
150      0   0   0  38  42  44  41  47  45  45  42
200      0   0   0  38  45  46  46  47  44  47  46
250      0   0   0  38  46  45  47  50  50  47  44
350      0   0   0  41  49  47  49  50  54  54  44
450      0   0   0  42  47  47  47  49  51  55  44
575/700  0   0   0  54  60  54  55  55  63  70  56
```
0xC71F (boost time x RPM). FACT bytes:
```
t\rpm   750 1163 1575 1988 2400 3050 3700 4350 5000 5700 6700
0 s      0   0   0  58  58  65  66  66  63  70  56
1-2 s    0   0   0  56  56  64  66  66  63  70  56
3 s      0   0   0  56  56  61  65  66  63  70  56
4 s      0   0   0  56  56  61  63  65  63  70  56
5 s      0   0   0  56  56  60  61  63  63  70  56
6 s      0   0   0  56  56  58  59  61  63  70  56
7 s      0   0   0  56  56  56  58  58  63  70  56
8 s      0   0   0  56  56  55  55  55  63  70  56
```
Example: a cell of 56 is 43.8 % duty. The WOT run (trace-4) measured 0x02E0 25128 (77 %) =
base + P 195 + I at the +9832 limit.

ACT duty multiplier 0xC51E (byte, /128): (127,77) (68,128) (25,128) (-128,51), bytes
`7f 4d 44 80 19 80 80 33`. It is 1.0 between ACT bytes 25 and 68, 0.60 at 127 and 0.40 at -128. FACT.

## 6. Output: HSO 6, 40 Hz

- Period. 0x02EC = [0xC502] (`33 33`, 13107) x 0xCB73 >> 16 = 10416 ticks = 25.00 ms (40.0 Hz)
  (0x7B3B-0x7B47, `ml2w R34,cb73`). FACT.
- On time 0x02EE = 0x02E0 x 0x02EC x 2 >> 16 (0x7B4B-0x7B51). FACT.
- Scheduling (0x7D80-0x7E2E). FACT (code).
  - HSO slot pointer R88: 0x02AE, or 0x02B8 when Re6.4.
  - Handler table R8E: 0x5422, or 0x5432 when Re6.4.
  - Slot codes (written to [R88+1], not the HSO command bytes of table 0x5422 in trace-2 B5): `2a`
    (ch6) or `3a` (ch7) at period start 0x02F2 + on time 0x02EE (0x7DB7-0x7DDB).
    Command `22`/`32` at the next period start (0x7E0D-0x7E2A). 0x02F2 advances by 0x02EC each
    period.
  - Which of the two commands drives the pin high, and the edge handling at duty 0 and 0x8000 (the
    0x553F time checks at 0x7DAE and 0x7E04), were not decoded here. The measured duty (next bullet)
    settles the polarity.
- Channel. Re6.4 is set only at 0x8B38, when byte 0xD878 = 14 (ANTI `0d` = 13), so ANTI uses
  **HSO 6**. FACT (code); FACT (runs, trace-4 §4).
- Polarity. HSO 6 time-in-state matched 0x02E0/32768 in every closed-loop run (trace-4 §2). FACT (run).
  - That duty means "solenoid energised" (closing the bleed so the wastegate sees less pressure) is
    INFERENCE. It follows from more duty giving more boost in the code (§5) and from the published
    description of the Cosworth solenoid between the compressor line and the actuator (sources below).
- The fuel cut (§7) does **not** change the duty. Only the loop-off conditions (§3) zero it. FACT (no
  write to 0x02E0 in 0x3F33-0x3F63 or 0x60A8).

## 7. Overboost, underboost and the load limit; fault codes

**Over/underboost test** 0x7CC1-0x7D19, run every pass at the end of 0x7915. FACT:
- Gates:
  - Ra4 > [0xC4E8] (`f8 2a`, 11000 = 2750 rpm);
  - R90 > [0xC4EA] (`00 4b`, 19200 = 300 counts above closed).

  Otherwise Reb.3 and Reb.2 are cleared.
- d = (0x02E4 x 16384 / 0x02DE) - 0x02F0/2, i.e. the error computed against the un-knock-reduced
  target (0x02DE = 0x8000 on ANTI).
- **Overboost, Reb.3:** d < -[0xC4E6] (`a4 10`, 4260) **and** 0xC584(RPM) < 0x02F0. 0xC584 = 24576 is
  a floor (97.3 kPa abs), always met under boost. So **overboost = measured > target + 8520 counts =
  target + 32.1 kPa**.
- Cross-check against the trace-4 runs (`probes/g1-chk.jsonl`: WOT 4500 rpm, each point read after
  more than 20 s at WOT and boost, so 0x02DC is saturated and 0xC6BC = 1.0). Target = row 9 of 0xC5E0
  at column 7.23 = 190.8 x 256 = 48851, so the limit is 57371.
  - 230 Hz gave 0x02F0 56162 with no trip; 236 Hz gave 57987 with Reb.3 and the cut.
  - Both are consistent. FACT (arithmetic on run values; ECT and ACT terms assumed 1.0).
- **Underboost, Reb.2:** d > +4260, i.e. measured < target - 32.1 kPa.

Fault logging, in the self-test chain entered at 0x2E0E. 0x2E0E is in background list 0x21E6 only (not
in 0x223E or 0x226A). FACT (list words). Reaching 0x3F15 by fall-through and jumps (0x3E5B `sjmp 3f15`,
0x3E72 `sjmp 3f18`) is FACT for those jumps; that the chain runs whole each pass is INFERENCE.
- 0x3F18: skipped if [0xC4EC] = 0.
- Reb.3 -> R2c.1 -> fault **0x43** (0x3F25, inline `43 80`). Increment [0xDD92] = `0f` (15) per failing
  pass, -1 per passing pass. Threshold [0xDD41] = `fa` (250): stored code bit 0x0760.3 and Rd6.7 (0x4199-0x41A4; Rd6.7 as the MIL
  request is INFERENCE).
- Reb.2 -> fault **0x42** (0x3F2F, inline `42 80`). Increment [0xDD91] = `01`, threshold
  [0xDD40] = `a0` (160).
- **Fuel cut, Reb.6** (0x3F33-0x3F63). It is set when the error 0x02E6 < [0xC4F0] (`5c ef`, -4260)
  and the fault-0x43 counter 0x01BF > 250. It clears when the error > -4260 + [0xC4EE] (`33 03`, 819)
  = -3441, i.e. measured < target + 25.9 kPa.
  - 0x02E6 includes the knock multiplier; that equals d on ANTI.
  - **17 consecutive failing passes** fill the counter (16 x 15 = 240 ≤ 250 < 255).
  - The pass time is the 0x21E6 background-loop time. The ROM measures it in 0x0260 (trace-5) but does
    not fix it, so seconds-to-cut depend on CPU load. The cut logic does not run in the 0x223E
    (key-on) or 0x226A (standstill) lists.
- Cut action: 0x60A8 Reb.6 -> Rae.0 (`3e eb 0c` ... `91 01 ae`), the flag the rev limiter also uses.
  0x721E Rae.0 -> Re5.2 (`38 ae 02`, `91 04 e5`). 0x724C Re5.2 skips the injector scheduling
  (0x74E9/0x750E). **All injectors are cut; spark is not changed** (spark 0x0238 stayed at 34 in the
  trace-4 run). FACT (code); FACT (run, trace-4 §1).

**Load limit, R92.7** (0x7FFB-0x8098; enable [0xDE10] = `01`). FACT:
- Skipped when Rda.2 or Rdc.2 is set, or byte 0x0185 != 0.
- Load 0x031C below 0xD302(RPM x 4) re-arms the deadline 0x02FE = R66 + [0xDE12] (`64 00`, 100 ms).
  Load ≥ curve past the deadline fails fault **0x0A** every pass (0x8076, inline `0a 80`).
- Increment [0xDD59] = `96` (150); threshold [0xDD08] = `fa` (250, `ldb R42,[Rfe+1b4]` at 0x807B).
  - R92.7 is set when the counter 0x0186 > 250, i.e. 2 failing passes after 100 ms over the limit.
  - It clears only when 0x0186 ≤ 250 - [0xD049] 5. **But the code returns at 0x803F while R92.7 is
    set, so the counter never decays: R92.7 latches the boost loop off (duty 0) until the RAM clear at
    the next start or power-up.** FACT (code). The other writers of R92 only set or clear other
    bits. The register is cleared by `clrw R92` at 0x2A8B in the init and by the 0x5149 restart's RAM
    clear (0x0016-0x0691).
  - Run trace-5 `g2-m`: R92 0x50 -> 0xD0, 0x0186 255, duty 16712 -> 0.
  - Correction: the ledger note says the counter counts "to byte 0xD049 (5)". The threshold is 0xDD08
    = 250; 0xD049 is the hysteresis.
- 0xD302 (`ff ff 33 d3 60 6d 33 d3 10 59 b8 de 20 4e 00 e0 70 17 00 e0 a0 0f 00 c0 00 00 00 c0`). Load
  limit by RPM:

  | RPM | Load limit | x 32768 |
  |---|---|---|
  | ≤ 1000 | 49152 | 1.50 |
  | 1500-5000 | 57344 | 1.75 |
  | 5700 | 57016 | |
  | ≥ 7000 | 54067 | 1.65 |
- WOT MAP-vs-BP check (0x8012-0x803C): at WOT with an accepted BP sample, Rad.2 ("MAP within
  [0xDE0E] of BP", i.e. no boost) would fail fault 0x0A at once. [0xDE0E] = `00 00`, so |MAP - BP| ≥ 0
  is always true: Rad.3 is set and Rad.2 never. The check is calibrated out. FACT.

**Fault index to trouble code.** Table 0x2A4C, one word per index; read at 0x2D99
(`ldw R3a,[R30+2a4c]`). FACT (bytes):

| Index | Bytes at | Code | Fault |
|---|---|---|---|
| 0x09 | 0x2A5E `26 01` | 126 | MAP/HSI2 sensor out of range |
| 0x0A | 0x2A60 `28 01` | 128 | load above 0xD302 |
| 0x42 | 0x2AD0 `52 03` | 352 | underboost |
| 0x43 | 0x2AD2 `53 03` | 353 | overboost |
| 0x0B / 0x0C | | 157 / 158 | MAF |
| 0x05 / 0x06 | | 122 / 123 | TP |
| 0x00 / 0x01 | | 112 / 113 | ACT |
| 0x02 / 0x03 | | 117 / 118 | ECT |

The meanings are this trace's (from the test that logs each index). That they agree with Ford's
published 3-digit meanings for 112/113/117/118/122/123/126/157/158 is INFERENCE, not checked against a
source here.

## 8. How MAP feeds load, fuel and spark

- Load: byte 0xCF3E = 1, so 0x031E = 0x031C, the MAF load (trace-5; 0x8E44-0x8E97). FACT.
  - 0x031C = 0x035A x 32768 / [0xC7BA] (`fd 15`, 5629) (0x8E36-0x8E44); 0x035A is the MAF-derived air
    per event.
  - The pressure option (0xCF3E ≥ 2) would use BP word 0x0756, not live MAP. So **no speed-density
    path on live MAP exists in this code**.
- MAF curve 0xC020 (Rf0 + 0x20, read inline at 0x8B8B): X 0-20480 to 0-2951, flat 2951 above X 20480.
  The full pairs are in GHAJ0-ANTI.md §5. A boost model must raise MAF flow with boost, and the MAF
  saturates at X 20480 / Y 2951. In the trace-2 boost run, load capped at 53451 at 4500 rpm.
  - INFERENCE: at the MAF top, load 57344 (the 0xD302 limit) is reached only below about 4200 rpm,
    since load scales as flow / RPM.
- Fuel and spark see boost only through the MAF load. The spark load axes run to 55706 (1.7), and the
  spark limit 0xD5CC falls to 0-8° in its top rows (trace-1).
- Readers of 0x02F0: only the boost controller. Readers of 0x041C: BP capture, measured value, and the
  WOT BP check. FACT (trace-4 §1, listing).
- Correction to trace-5 §1: it lists 0x7BD6 as a boost reader of RAM 0x031E. 0x7BD6 is
  `ldw R30,[Rf2+31e]`, the calibration word 0xC4E2 (fixed duty 16712), not RAM 0x031E. FACT (listing).

**"No fuel without HSI2 edges"** (GHAJ0-ANTI §4): traced statically, not settled.
- FACT:
  - Rdc.2 (MAP fault) is read outside the boost code only at 0x8337, which is BP-sensor mode and never
    runs on ANTI.
  - The setters of Re5.2 (injector skip) are only 0x7223. Its conditions are a cylinder-cut pattern
    (Rd8.7 with 0x0474/0x0475), the R2a.5 latch with 0x03B8, Re1.1, and Rae.0. None reads HSI2 state.
  - Rae.0 is set at 0x60B7 from R87.3, Reb.6 and the rev limit (0x60AB-0x60B5).
  - 0x7ECE, the only code that writes the default BP 239, runs only when Rab != 0 (0x7927). With no
    HSI2 edge ever, BP 0x0756/0x0757 keeps its power-up RAM value (0 on the bench).
- Candidate, which the bytes argue against: BP = 0 zeroes a fuel term.
  - 0xD8FA(0) = 0 and 0xD910(0) = 128 select the second table, and 0xC902(0) = 43 and 0xD9C6(0) = 64
    are not zero.
  - The readers of BP outside the boost code: 0x35B5 (x BP / 0x77), 0x85F8/0x8681, 0x8E87 (pressure
    load, unused on ANTI), 0xA64C-0xA688 (`divw R38,[0x0756]`, EGR flow, calibrated out), and
    0xB082-0xB092 (x 239 / BP, overflow to 0xFFFF, the idle-air BP ratio).
  - The 0x0744 readers are 0x3338, 0x3449, 0x931E, 0x966E, 0x9D43, 0xB2CD and 0xB8B4. Readers of Rab
    outside the boost code are only the BP-sensor path 0x833C-0x838A.
  - No reader found gates the injectors on HSI2. The cause remains open.
  - The test that settles it is one eec-bench run with HSI2 off and 0x0757 poked to 239 before the
    start: if fuel appears, BP initialisation is the cause.
- For the plant this does not matter: drive HSI2 from key-on (at the frequency of BP) and the ROM fuels.

## 9. Explicit negatives (FACT, bytes as above)

- No gear or VSS input in the target or duty path.
- The target ramp is off ([0xC4DA] = 0).
- The knock multiplier is off (0xD35F = 0, 0xD352 = 127, 0xC560 flat).
- The RPM-switch multiplier is off (0xD362 = 0, 0xC5A8 flat).
- The BP multiplier is flat (0xC52A).
- No calibrated duty ceiling: the clamp is the code's 0..0x8000.
- No spark change on overboost.
- No change to duty on the fuel cut.
- EGR multiplier 0xD894 = 0 (trace-1/README).
- No supercharger logic exists in ANTI. The boost code is the controller 0x7915-0x7E2E and the checks
  at 0x7FFB-0x8098 and 0x3F15-0x3F66. Nothing in it bypasses or declutches anything.

## 10. State of the edis-e4 worktree for ANTI

- `research/09-calibrations/GHAJ0/ledger.toml` has `[profile] capabilities = ["definition"]` and
  nothing more. It has **no `[plant]`, ignition, pins or engine link**, and there is **no ANTI
  `profile-trace.md`**; only T4J1 and VET1 have one. FACT (grep).
- `emulator/tests/ledger_definitions.rs` checks ANTI's definition lookups at part load ("ANTI does not
  fuel ... idle at 900 rpm").
- `emulator/src/engine.rs` models manifold pressure as a fraction of barometric, at most 1.0. There is
  no boost, turbo or wastegate code anywhere in `emulator/src`. FACT (grep).
- The ledger entries for the boost items exist (§ names: `function.map_freq`, `function.boost_meas`,
  `table.boost_target`, `table.boost_duty_base`, `table.boost_duty_wot`, `table.boost_mult`,
  `scalar.boost_p_gain`, ...). Corrections from this trace that the ledger should take:
  - 0xD302 note: the trip threshold is 0xDD08 (250), and the trip latches for the key cycle.
  - P and I in physical terms (§5), and the per-pass rate of 40 Hz.
  - The overboost threshold is target + 8520 counts (32.1 kPa); 0xC584 is only a floor.
  - Fault codes 126/128/352/353 (index table 0x2A4C).
  - The 1/512 inHg MAP scale, now supported by the round-kPa breakpoints of 0xD2D2.
  - 0xC4F0 is signed -4260, the cut threshold. Its release is +819 (0xC4EE).
  - The open-loop band (5734, hysteresis 410) and the unreachable 0-duty band (0xC4E0, 0xC4E4).

## 11. What a boost plant must supply to ANTI (ROM-driven requirements)

1. HSI2: a square wave whose rising-edge frequency follows MAP through the inverse of 0xD2D2. Keep it
   within 96.5-291 Hz (17-285 kPa is inside that), and never stop edges for more than 154 ms, or
   fault 126 turns the loop off.
2. Key-on with the engine stopped for 5 s or more at the ambient MAP, so that 0x0757 latches BP. BP is
   accepted only at 54-108 kPa.
3. MAF (ad6) flow consistent with the boosted mass flow. Load 0x031C comes from MAF; keep it below
   0xD302 (1.75) or the loop latches off.
4. The wastegate actuator reading HSO 6 duty (40 Hz). Higher duty gives higher boost; 0 % gives the
   spring (base) boost; 51 % is the open-loop duty while spooling.
5. HSI5 (VSS) from key-on, or before the 6 s mark. Otherwise the strategy moves to list 0x226A about
   6 s after start; 0x2E0E does not run there, so there is no overboost logging, no fuel cut and no
   fault-to-Rdc update (trace-5 §8).
6. The ECT and ACT inputs scale the target: above ECT byte 120 or ACT byte 61-68 the target falls.

## Sources (hardware context only; every ROM fact above is from the bytes)

- Strike Engine, "Escort Cosworth tuning guide" (T25 small-turbo EEC-IV cars):
  https://strikeengine.com/escort-cosworth-tuning-guide-1608/
- Fast Car, "Ford Escort RS Cosworth tuning guide":
  https://www.fastcar.co.uk/tuning/ford-escort-rs-cosworth-tuning-guide/
- PassionFord, "Cosworth boost control + amal valve problem" (ECU-controlled solenoid on the
  wastegate line). INFERENCE-grade (forum):
  https://passionford.com/forum/technical-help-q-and-a/41257-cosworth-boost-control-amal-valve-problem.html
- PassionFord, "Escort T25 ECU 'COSY' problem" (COSY/ANTI family). INFERENCE-grade:
  https://passionford.com/forum/ford-escort-rs-cosworth/448721-escort-t25-ecu-cosy-problem-printthread.html
- Vivid Racing blog (solenoid between the compressor-housing line and the wastegate line):
  https://www.vividracing.com/blog/installation-of-a-greddy-boost-controller-in-the-ford-cosworth

None of these pages was downloaded (nothing downloaded). Turbo map, wastegate spring,
intercooler: left to the hardware step. The ROM bounds the spring boost only indirectly: 0 %
duty is expected to sit below the part-throttle targets, which the loop pulls down by lowering duty.
