# RUTH (ATAFF) R3, group D: fuel scaling, the open group-A entries, the scratch-register temperatures

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at fc9ee7d (RUTH full build R3,
`emulator/docs/plans/ruth-full-build.md`). Labels: FACT = code bytes or a run; INFERENCE = reasoned,
with what would confirm it; UNKNOWN = not found, bounded by the code. Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration and RAM bases as `census-method.md`
section 1; reading rules as `r2-fuel-air.md` section 2.4. An odd word register is in RAM bank 1
(word R9B is 0x019A, R67 is 0x0166; `r2-io-monitors.md` section 1).

Scope: the items R2 left open (`r2-fuel-air.md` "Still open" 1, 3, 4, 5 and `README.md` "After R2").
The same trace was made for FTE1 (CDAN4) in `research/05-hardware-io/boards/eec-v/fte1-fuel-v4r.md`;
RUTH's fuel path has the same shape and the same units, and that note's row 5 asked for this one.

Tools, all kept in `tools/probes/`:

- `probe_r3d.rs`: the R2 probe plus, after each routine segment, the engine plant's status and the
  injector pulses paired from the HSO log; `PROBE_DUMP` prints RAM ranges and `PROBE_CORPUS` loads a
  scratch ledger folder. It reads only.
- `r3d_scratch.py`: builds the scratch ledger and engine file of section 6 (an experiment).
- `r3d_xref.py`, `r3d_bits.py`: byte scans for operands on an address and for tests of a register
  bit. A scan gives false hits inside other instructions; each hit used here was checked against a
  listing from `tools/r2_list.py` and the coverage of run 1.

## Summary

1. **The fuel equation is traced from the lambda word to the HSO command, and every step agrees
   with the run to the count** (sections 1, 4, 6). Per bank and per intake event:
   fuel mass = air charge x 8 x (trim / 256) x (multiplier / 64) / (14.64 x lambda), and
   pulse = mass / slope (two slopes) + offset(battery).
2. **Stoichiometric ratio 14.64**: 1:34C4 = 0x3A8F = 14.64 x 1024 (FACT). **Injector: high slope
   1:32AA = 11792 = 2.5505 g/s (20.24 lb/h), low slope 1:32AC = 12313 = 2.6632 g/s (21.14 lb/h),
   breakpoint 1:25DA = 236 = 3.190 mg, offset function 1:32B0 = 0.97 ms at 14 V** (values FACT;
   the lb units INFERENCE, strong, section 3). The base fuel word 0x06BE is the constant 0x2000
   and the multiplier 0x40: there is no base fuel calibration scalar.
3. **Units** (section 3): MAF word 2^-31 lb per 5.333 us timer tick = **0.14257 kg/h per count**,
   not the ledger's 0.1; air charge 2^-22 lb; fuel mass 2^-25 lb; slopes 2^-21 lb/s; pulse words
   2 ticks (10.667 us). Three things in the ROM close on this: the g/s conversion at 8:30E3
   (x 45360 / 11453), the standard air charge 1:3004 = 4803, which is **2544 cm3** of air at
   1.225 g/L over six cylinders, and the air flow word 0x0170, which comes out as 1/1024 lb/min.
4. **The plant's fitted 2.33 g/s hides three errors that cancel** (section 5, 6), the same three as
   FTE1: the adaptive fuel cells read 0 on the emulator's all-zero first power-up, which is a
   -50 % trim (the cell is offset by 0x80; RUTH fills its tables only when their sum disagrees with
   0x0874); the MAF unit is 1.4257 too small; and the plant charges no dead time. 2.5505 / 1.4257 x
   2 x (flow time / pulse time, 0.68 at warm idle) = 2.4, where 2.33 was fitted.
5. **With the traced values in a scratch ledger and engine file, and nothing fitted, the plant's
   lambda equals the commanded lambda within 1 %** at wide-open throttle from 2000 to 6400 rpm once
   RUTH's own two air terms are counted (section 6). RUTH's g/s word 0x153E equals the plant's air
   flow to 0.1 %.
6. **The 15 group-A entries: 14 closed, 1 bounded** (section 8). 1:32FA, 1:3316, 1:3346 and
   1:36C0 are the open-loop thresholds (load against ECT, load against RPM when warm, low load,
   wide-open TP); 1:2BE4 and 1:2AE8 are the injection timing (4 crank degrees a count); 1:2C4F and
   1:2C45 belong to the EGR flow test and the EGR regulator; the five EVAP entries are the tank
   pressure transfer, the fuel level transfer and the leak-test threshold table with its axes;
   1:2FAC is read only inside the HO2S monitor, which the mask never grants. 1:2562 has no reader
   in the image (FACT by scan).
7. **The temperature entries: 14 found, not 12, all fixed** (section 9). Every caller sign-extends
   Rc5 or Rc6 into the scratch register, or blends the start bytes 0x122C and 0x02DF: 2 °F a count.
8. For R5 (section 7): the engine file's injector flows, breakpoint and stoich label; three ledger
   lines that must land with them (MAF `y_scale`, the dead-time role, `power_on_ram`); and three
   plant points the run shows (no unmetered air, no hot-air term, a throttle that gives 75 kPa at
   wide open).

## Runs

All on the engine plant with the session's own start (PATS route (c), as `tests/ruth.rs`). None
writes the module's memory or holds a sensor; `hold` is the dyno. Runs B, C and the second half of
D load a scratch copy of the ledger and the engine file (`r3d_scratch.py`): that is an experiment to
test the traced values, not a fix, and nothing in the repository's definitions was changed.

| Run | Files | Routine (`PROBE_ROUTINES`) | What it shows |
|---|---|---|---|
| 1 | repository | the probe's default (the five segments of `ruth_lookups_over_its_range_match_their_declarations`), `PROBE_OUT` | coverage of 16876 addresses, used to check listings |
| A | repository | `ambient 20;warmup 1;engine-temp 88;start;wait 60\|wait 60\|hold 1500;throttle 10;wait 15\|hold 2500;throttle 25;wait 15\|hold 3500;throttle 50;wait 15\|hold 4500;throttle 100;wait 15\|hold 6000;wait 10` | every word of the fuel path and the HSO pulses at six points |
| B | scratch | `...start;wait 12\|wait 110\|` then the same holds | the same with the traced values |
| C | scratch | `...start;wait 30\|hold 2000;throttle 100;wait 12\|hold 3000;wait 10\|hold 4000;wait 10\|hold 5000;wait 10\|hold 6500;wait 10` | open loop at wide-open throttle |
| D | both | `...start;wait 40` then ten times `wait 7` | idle in closed loop |
| E | repository | `...engine-temp 88;wait 1\|start;wait 20\|wait 100` with `PROBE_DUMP=0B00:5A,0B56:5A,0870:10` | the adaptive tables after power-up |

## 1. The fuel path (FACT, code; RAM values from run A)

| Step | Where | What |
|---|---|---|
| MAF word | 8:32BF-8:32DF, 0:331C-0:3369 | curve 1:22A8 -> flow word **0x1312** |
| Air per sample | 0:3392-0:33BB | R93 = 0x1312 x elapsed ticks 0x131E >> 9 |
| Air per event | 0:33DF-0:341D | this sample + the last (R93 + R95) -> R89; x 0x0356 >> 9, + the adder R8D -> **0x0302**. 0x0356 = 0x200 + fn 1:3138(ACT) + fn 1:3144(ECT) (8:2D72); R8D = (1:3158 + 0x1004) x 8 + 0x1006, x 16 / cylinders x 128 / RPM word (8:2E6D-8:2E9A). Run A at 4500 rpm: 2340 x 833 / 512 = 3809, word 3837 |
| Manifold filter | 0:3421-0:3595 | -> R8B, R87 -> **R9B (0x019A)**, the charge the fuel uses; equal to 0x0302 when steady |
| Load | 8:2EBA-8:2EC9 | **0x1314** = R99 x 32768 / 1:3004 (4803) |
| Air flow | 8:2EA0-8:2EB7 | **0x0170** = cylinders x R99 x RPM word / 32768 |
| g/s word | 8:30E3-8:30FA | **0x153E** = 0x1312 x 0xB130 / ([Ree+2] >> 1) = x 45360 / 11453 |
| Stoich and base | 9:7673-9:7694 | 0x06B6 = 1:34C4 (1:34C2 when byte 0x034F = 1; both 0x3A8F); 0x06BE = 0x2000 (immediate) |
| Fuel word | 9:76A5-9:76FB | per bank: R36 = multiplier (0x40, or 0x06DA = fn 1:33A2(ECT) in underspeed) x 0x06BE x 8 >> 16; x trim [R26+0x0890] (8:5B64, normalised); / (0x06B6 x lambda), lambda = [R26+0x120C], plus the signed word [R26+0x159A] (the HO2S monitor's bias, 0 in every run); the exponent bytes (R3D = 0xF6 at 8:5B97) leave **[R26+0x032A] = multiplier x trim x 2^26 / (0x06B6 x lambda word)**. With 0x40, trim 0x0100 and lambda 0x8000 this is 2238 = 2^15 / 14.64. Run A at 4500 rpm: 64 x 128 x 2^26 / (14991 x 27120) = 1352 = 0x0548 (word 0x0548) |
| Trim | 0:9DA1-0:9EB0 | [0x0890], [0x0892] = interpolated cell of the keep-alive tables 0x0B00 / 0x0B56 **+ 0x80** (0:9E7F-0:9E8B); 0x0100 is 1.0 |
| Fuel mass | 0:3713-0:3780 | fuel word x R9B, plus the signed transient 0x033A:0x033C, minus the purge fuel 0x1116:0x1118, << 4; high word -> **[R4A+0x0304]**. So mass = fuel word x air / 4096. Run A: 1352 x 3837 / 4096 = 1266 = 0x04F2 (word 0x04F2) |
| Pulse width | 0:3785-0:37C9 | mass below 1:25DA: PW = (mass32 >> 2) / [0x0330]; else PW = (mass32 >> 2) / [0x032E] - [0x0334]; floor [0x0336]. -> **[R4A+0x1208]**. Run A: 1266 x 16384 / 32973 - 5 = 624 = 0x0270 (word 0x0270) |
| Limit | 0:37CE-0:3834 | (PW x 512 + offset x 256) / PIP period against the cylinder count 1:4834: a pulse is held to one engine cycle |
| Schedule | 0:3BD4-0:3D3D | one injector per PIP event, channel = cylinder - 1; open command 0x20 + n (0:3D0B), close = open + **2 x PW + [0x02C6]** (0:3CBC-0:3CD0, 0:3D12-0:3D3A). Run A: 2 x 624 + 181 = 1429 ticks; the HSO log gives 1429 on all six channels |
| Offset | 8:3426-8:343A, 9:6BA1-9:6BC0 | [0x02C6] = fn 1:32B0(0x1239) (+ byte 0x06D9, cleared at 9:7DF1) x 256 x [Ree+4] >> 16 ticks. [Ree+4] = 1:8582 = 1500, so one count is 5.859 ticks = 1/32 ms |
| Fuel used | 0:3D40-0:3D6F | the same two slopes run backwards on each pulse, summed into 0x02F2:0x02F4 |

One injector fires once an engine cycle (run: 160.09 ms between the opens of channel 0 at 748 rpm,
40.00 ms at 3000 rpm).

**Function 1:32B0 is the injector offset** (`r2-spark.md` section 8 confirmed, FACT): two writers
of 0x02C6, both from this function, and three readers, all in the injector code (0:37D8, 0:3CCC,
0:3D12; 0:3E01 on the alternate start path). Run: 0x02C6 = 0x00B5 = 181 ticks = 0.965 ms at the
plant's 14.2 V.

The slope words (9:6B05-9:6BDD): [0x032E] = 1:32AA x 2^27 / ((0x06B8 >> 1) x [Ree]) and [0x0330] the
same from 1:32AC and 0x06BA; [Ree] = 1:857E = 23437 ticks (125 ms). 0x06B8 = 0x06BA = 0x1000 +
0x1220 (9:7DD3), and 0x1220 is the hot-restart product, 0 except for up to 70 s after a hot start
(`r2-io-monitors.md` section 5.1; the tables' largest product is 1088, a factor 1.27). With 0x1000:
[0x032E] = 1:32AA x 65536 / 23437 (run: 0x80CD = 32973 from 11792; 0x867E = 34430 from 12313).
So PW units = mass x 23437 / (4 x slope word), and since a PW unit is 2 ticks and 23437 ticks are
1/8 s: **pulse seconds = mass / (16 x slope word)**.

1:32AA is the slope above the breakpoint and 1:32AC the slope below it (0:378B-0:3795). They are
not the two banks' slopes, as `r2-io-monitors.md` section 5.1 and the entries of 1:325E, 1:3277
and 1:3290 say.

[0x0332] = the breakpoint as a pulse (236 x 0x06B4 x 16 / [0x0330] = 112 units = 1.195 ms) and
[0x0334] = the difference of the two slopes' pulses at the breakpoint (5 units), so the two lines
meet there (9:6B4B-9:6B85). 0x06B4 = 0x0400 (immediate, 9:7DE9). [0x0336] = 1:32AE x [Ree] >> 16 =
0: no minimum pulse.

Crank fuel (9:6C1A-9:6C9C) does not use the fuel word: the pulse is the word 0x02CA (section 8 of
`r2-fuel-air.md`) x [Ree] >> 16, x (1:482A >> 2) / byte 0x06DD into 0x1208 and 0x120A, and the
mass words follow from it through [0x0334] and [0x032E]. Not traced further.

## 2. The constants

| Constant | Address | Raw | Physical | Label |
|---|---|---|---|---|
| Stoichiometric ratio | 1:34C4 (1:34C2 alternate) | 0x3A8F = 14991 | / 1024 = **14.64** | FACT (the lambda word is 0x8000 = 1.0: 8:56D2 compares 0x120C with 0x8000) |
| Injector slope, above the breakpoint | 1:32AA | 0x2E10 = 11792 | x 2^-21 lb/s = 0.0056229 lb/s = **20.24 lb/h = 2.5505 g/s** | value FACT; unit INFERENCE (strong) |
| Injector slope, below the breakpoint | 1:32AC | 0x3019 = 12313 | 0.0058713 lb/s = **21.14 lb/h = 2.6632 g/s** | as above |
| Slope breakpoint | 1:25DA | 0x00EC = 236 | x 2^-25 lb = **3.190 mg** (1.198 ms on the low slope) | as above |
| Minimum pulse | 1:32AE | 0 | 0 | FACT |
| Injector offset | fn 1:32B0 | 28 at 15 V and above, 31 at 14 V, 42 at 12 V, 58 at 10 V, 94 at 8 V, 240 at 6 V and below | 1/32 ms: **0.875, 0.969, 1.313, 1.813, 2.938, 7.5 ms** | FACT (code); x = volts x 16 INFERENCE (`r2-fuel-air.md` section 2.3) |
| Base fuel word | 9:768B, 9:76A5 (immediates) | 0x2000, 0x40 | multiplier 1.0 | FACT: not a calibration value |
| Underspeed multiplier | fn 1:33A2 | flat 64 | 1.0 | FACT |
| Standard air charge | 1:3004 | 0x12C3 = 4803 | x 2^-22 lb = 0.5194 g = 424.0 cm3 at 1.225 g/L; x 6 = **2544 cm3** | value FACT; unit INFERENCE (strong) |
| Air not seen by the MAF | 1:3158 | 0x3D = 61 | 34.13 charge counts a second per count = **0.225 g/s = 0.81 kg/h** | value and path FACT; name INFERENCE |
| Hot-air term | fn 1:3138 | 13 from 120 °F, 0 to 110 °F | / 512: charge **+2.5 %** with ACT at or above 120 °F | FACT (path), INFERENCE (what it corrects) |
| Clock | 1:857E, 1:8580, 1:8582 | 23437, 22906, 1500 | ticks in 125 ms; 2 x 2^31 / 187500; ticks in 8 ms | FACT (values) |
| Trim limits | 1:2646, 1:2647 | 0x40, 0xC0 | cell floor and ceiling: trim 0.75 to 1.25 | FACT (0:9CCE, 0:9CE9) |

## 3. The units (INFERENCE, strong, with FACT arithmetic)

The code fixes the ratios between the words; one physical anchor fixes them all. The ratios (FACT):

- air charge = flow word x ticks / 512 (0:33AC-0:33B0);
- fuel mass = air charge x 8 / 14.64 at trim 1.0 and lambda 1.0 (2238 / 4096 = 8 / 14.64);
- pulse seconds = fuel mass / (16 x slope word);
- load = air charge / 4803;
- 0x153E = flow word x 45360 / 11453;
- 0x0170 = 24 x air charge x rpm / 32768.

The anchors:

1. **The tick is 5.333 us (187500 a second).** The RPM numerators at 1:858A, 1:858E and 1:8592 are 22500000,
   15000000 and 11250000 for 4, 6 and 8 cylinders (8:4C38-8:4C88): 120, 80 and 60 x 187500, which
   makes R77 = rpm x 4 from the PIP period. That R77 is rpm x 4 is fixed by the idle target:
   1:520A gives 725 rpm in R77's unit (`r2-fuel-air.md` section 4) and the workshop manual gives
   725 +/- 50 (`ford-duratec-2.5-24v-v6.toml`, S-WM97-25SPEC). FACT (code) with one cited figure.
2. **The g/s conversion.** 0xB130 = 45360 = 453.6 x 100, the grams in a pound times 100, and
   [Ree+2] >> 1 = 11453 = 2^31 / 187500 comes from the clock table, so it changes with the crystal.
   Read as "g/s x 100 = lb per tick x 2^31 x ticks per second x 453.6 x 100 / 2^31", the flow word
   is **2^-31 lb per tick** = 8.7311e-5 lb/s = 0.039604 g/s = 0.142574 kg/h. The same two
   immediates are in FTE1 (8:828F) and A9L uses the same unit on its own tick
   (`fte1-fuel-v4r.md` section 2).
3. **The standard air charge.** With that flow unit the air charge is 2^-22 lb (x ticks / 512),
   and 1:3004 = 4803 is then 0.5194 g of air: 424.0 cm3 at 1.225 g/L, 2544 cm3 for six cylinders.
   The workshop manual gives 2543 cm3 and other sources 2544 (`ford-duratec-2.5-24v-v6.toml`). The
   flow unit of anchor 2 and the engine's size agree with nothing fitted.
4. **The air flow word.** 0x0170 = 24 x charge x rpm / 32768, and the flow in lb/min is charge x
   2^-22 x 3 x rpm, so 0x0170 = lb/min x 2^22 x 8 / 2^15 = lb/min x 1024: exactly 2^-10 lb/min a
   count, a round binary unit in pounds. Run A at 4500 rpm: 12651 / 1024 lb/min
   = 93.4 g/s against 92.67 in 0x153E (the difference is the adder R8D).

What follows: fuel mass 2^-25 lb (13.518 ug), slope words 2^-21 lb/s, as in the table. The slopes
then read 20.2 and 21.1 lb/h; FTE1's read 19.6 and 21.8 on the same scale. What would confirm the
unit beyond the ROM: Ford's calibration summary for this strategy, or the mode $01 PID $10 reply
traced to 0x153E.

A check the code allows: 125 kW needs about 520 kg/h of air (0.30 kg/kWh, lambda 0.83), which is
3650 counts, 4.1 V on the curve 1:22A8, and 1.98 g/s of fuel a cylinder, a 78 % duty on 2.55 g/s.
At 0.1 kg/h a count the same pulses would need a 3.58 g/s injector at 55 % duty.

Units this settles (FACT arithmetic on the INFERENCE above):

| Word | Unit |
|---|---|
| 0x1312 MAF flow; the Y of 1:22A8 | 0.142574 kg/h (0.039604 g/s); the top of the curve, 6806, is 970 kg/h |
| 0x153E | 0.01 g/s |
| 0x0302, 0x018A (R8B), 0x0198 (R99), 0x019A (R9B), 0x0354 air charge | 2^-22 lb = 0.108145 mg |
| 0x0170 air flow | 2^-10 lb/min = 0.026578 kg/h |
| 0x1314 load | 1 / 32768 of 0.5194 g a cylinder |
| 0x0304, 0x0306 fuel mass per injection | 2^-25 lb = 13.518 ug |
| 0x1208, 0x120A pulse width | 2 ticks = 10.667 us, without the offset (FACT, 0:3CC0 `shlw R4c,1`). `r2-io-monitors.md` section 6 gives 12.8 us because it divided the whole pulse, offset included, by the word: 429 x 2 + 181 = 1039 ticks, inside its 1019 to 1049 |
| 0x02C6 offset | 1 tick = 5.333 us |
| 0x0890, 0x0892 trim | 1 / 256, cell + 0x80 |
| 0x120C, 0x120E lambda | 1 / 32768 (FACT: 8:56D2, and the fuel word's value) |
| 0x02B6 | lambda x 128: the high byte of the banks' mean lambda when warm, else 1:3484 = 0x80 (9:71E2-9:7201, 9:714D). FACT; this is the "lambda byte" of the exhaust temperature model |

## 4. Open loop and the lambda word

Not retraced; `r2-fuel-air.md` section 8 has the open-loop word 0x15CC. This pass adds what
decides open loop on load (section 8.1 and 8.2 below) and the scale of the result: 0x69F0 = 0.828
at wide-open throttle in every run.

## 5. The adaptive cells on a first power-up (FACT, code and run E)

| Item | Where | What |
|---|---|---|
| Tables | 0:9D7B-0:9DA0 | 0x56 bytes at 0x0B00 and 0x56 at 0x0B56, filled with **0x80**; each fill returns the sum 0x2B00 |
| Sum word | 0:9D29-0:9D47, 0:9CF8 | **0x0874** = the sum of both tables, kept in step with each learning step |
| Test | 0:9D05-0:9D28 | sum - [0x0874]; more than 1 apart: fill both and store the sum |
| Other fill | 0:9D48-0:9D7A | with 1:3843 = 00, on R7C bit 0 or bit 1 (a per-bank request) |
| Use | 0:9B73-0:9BA2, 0:9E30-0:9E8B | cell row x 10 + column (`r2-fuel-air.md` section 6); trim = cell + 0x80 |
| Learning | 0:9CC4-0:9D04 | one count a step, floor 1:2646 = 0x40, ceiling 1:2647 = 0xC0 |

Run E: 1 s after power-up every byte of 0x0B00-0x0BAB is 00 and 0x0874 = 0. The sum test passes
(0 = 0), so the tables are never filled. With the engine running the trim words read 0x0080 to
0x008F: **half fuel**. After 120 s one idle cell has learned up to 0x0F. A cell of 0 is below the
learning floor 0x40, so no real module holds it; the keep-alive flag R58 bit 7 is set in the same
run, so RUTH does see lost memory and still passes the tables. This is FTE1's finding
(`fte1-fuel-v4r.md` section 3) and the system already has the generic answer, `[machine]
power_on_ram` (ledger-format.md; used by the CDAN4 ledger). In run B, with the range filled with
0xFF, the ROM fills its own tables and the trim is 0x0100.

## 6. The run check

Run A, the repository's files (MAF 0.1 kg/h, no dead time, 2.33 g/s, cells 0):

| Point | Plant air kg/h | 0x1312 | Air charge | Load | Lambda word | Trim | Fuel word | Mass | PW | Pulse ticks | Plant lambda |
|---|---|---|---|---|---|---|---|---|---|---|---|
| idle, 120 s | 12.08 | 120 | 1226 | 0.255 | 0x8446 | 0x8F | 1209 | 361 | 174 | 531-535 | 0.923 |
| 1500 / 10 % | 33.08 | 330 | 1636 | 0.341 | 0x8018 | 0x83 | 1144 | 456 | 222 | 625-635 | 1.069 |
| 2500 / 25 % | 75.23 | 752 | 2217 | 0.462 | 0x7640 | 0x88 | 1287 | 696 | 341 | 851-863 | 1.077 |
| 3500 / 50 % | 141.28 | 1412 | 2968 | 0.617 | 0x668C | 0x84 | 1389 | 1006 | 495 | 1169-1185 | 1.044 |
| 4500 / 100 % | 234.08 | 2340 | 3837 | 0.799 | 0x69F0 | 0x80 | 1352 | 1266 | 624 | 1429 | **1.112** |
| 6000 / 100 % | 288.19 | 2881 | 3537 | 0.736 | 0x69F0 | 0x80 | 1352 | 1167 | 575 | 1331 | **1.102** |

At 4500 rpm the commanded lambda is 0.828 and the plant runs 1.112. As factors: 2.000 (trim) /
1.4257 (MAF unit) x 2.5505 / 2.33 (slope) x 1258 / 1429 (flow time over pulse) = 1.352, and
0.828 x 1.352 = 1.119 against 1.112.

Run B, the scratch files (MAF 0.142574, role `injectors.dead_time` on 1:32B0, `power_on_ram`,
slopes 2.6632 / 2.5505 g/s, breakpoint 3.190 mg):

| Point | Plant air kg/h (g/s) | 0x153E | Air charge | Load | Lambda word | Trim | Mass | PW | Pulse ticks | Commanded | Plant lambda |
|---|---|---|---|---|---|---|---|---|---|---|---|
| idle, 12 s (open loop) | 11.56 (3.21) | 320 | 781 | 0.163 | 0x6B00 | 0x100 | 510 | 248 | 675-677 | 0.836 | 0.763 |
| idle, 122 s | 15.27 (4.24) | 423 | 1187 | 0.247 | 0x7F5C | 0x107 | 669 | 327 | 835-845 | 0.995 | 0.922 |
| 1500 / 10 % | 33.43 (9.29) | 926 | 1168 | 0.243 | 0x87EF | 0xFA | 586 | 286 | 751-757 | 1.062 | 1.062 |
| 2500 / 25 % | 75.57 (20.99) | 2099 | 1567 | 0.326 | 0x7B93 | 0x104 | 900 | 442 | 1057-1065 | 0.965 | 0.944 |
| 3500 / 50 % | 141.90 (39.42) | 3940 | 2090 | 0.435 | 0x7890 | 0x100 | 1228 | 605 | 1389-1391 | 0.942 | 0.922 |
| 4500 / 100 % | 234.39 (65.11) | 6511 | 2704 | 0.563 | 0x69F0 | 0xFF | 1777 | 878 | 1937 | 0.828 | **0.822 / 0.825** |
| 6000 / 100 % | 288.59 (80.17) | 8016 | 2491 | 0.519 | 0x69F0 | 0x100 | 1644 | 812 | 1805 | 0.828 | **0.820 / 0.824** |

- 0x153E / 100 equals the plant's g/s at every point (3.20 / 3.21 ... 80.16 / 80.17): the module's
  own g/s word is right with the MAF unit of section 3.
- The pulse against the plant's air per event at 4500 rpm: plant 234.39 kg/h / 225 events a second
  = 0.2894 g; RUTH's charge 2704 x 2^-22 lb = 0.2924 g; fuel 1777 x 2^-25 lb = 24.02 mg =
  (878 + 5) x 2 ticks x 2.5505 g/s; 0.2894 / (24.02 mg x 14.64) = 0.823.
- The points from 1500 to 3500 rpm are in closed loop and swing; bank 1 is shown.

Run C, scratch, wide-open throttle in open loop (commanded 0.8276 at every point):

| RPM | ACT °C | Hot-air term | Adder R8D | Expected | Plant lambda |
|---|---|---|---|---|---|
| 2000 | 59.8 | +2.5 % | +0.7 % | 0.801 | 0.794 |
| 3000 | 54.8 | +2.5 % | +0.5 % | 0.803 | 0.795 |
| 4000 | 50.6 | +2.5 % | +0.4 % | 0.804 | 0.797 |
| 5000 | 47.0 | +1.7 % | +0.3 % | 0.812 | 0.808 |
| 6400 | 44.0 | +0.3 % | +0.2 % | 0.823 | 0.821 |

The plant is 0.2 to 1.0 % richer than expected. The two terms are RUTH's own (section 1): the
charge is multiplied by 1 + fn 1:3138(ACT) / 512 and gains the air 1:3158 says the meter does not
see. The plant has neither, so it runs that much rich in open loop. At idle the adder is 60 counts
in 1187, 5 %, which is the idle row of run B (0.995 / 1.027 x 0.9525 = 0.923 against 0.922).

Run D, idle in closed loop: with either set of files the loop settles the plant at lambda 0.92 to
0.94 with the lambda word near 0x8000. So that offset is not a scaling effect. It belongs to the
closed-loop chain (the HEGO switch point the plant gives, or the bias tables), which this group did
not trace. `tests/ruth.rs` already allows 0.92 for it.

## 7. Against the Duratec engine file, and what R5 should change

`emulator/definitions/engines/ford-duratec-2.5-24v-v6.toml` `[plant]` today: `injector_low_flow` =
`injector_flow` = 2.33 g/s, `injector_breakpoint` = 0, `stoich` = 14.64 (a stand-in), all
INFERENCE; the 2.33 was fitted on a run at warm idle with the MAF at 0.1 kg/h, no dead time and the
cells at 0. Its `src` reads the lambda word as "AFR x 2304"; it is lambda x 32768.

Proposed, all to land in one change. Each alone makes the run worse; by arithmetic on run A,
`power_on_ram` alone would give about lambda 0.56 at wide-open throttle (1.112 / 2):

| # | Where | Change | Label |
|---|---|---|---|
| 1 | engine file `[plant]` | `injector_low_flow` **2.6632** g/s (1:32AC = 12313 x 2^-21 lb/s), `injector_flow` **2.5505** g/s (1:32AA = 11792), `injector_breakpoint` **0.0031903** g (1:25DA = 236 x 2^-25 lb); src this note sections 1 to 3 | values FACT; units INFERENCE (strong) |
| 2 | engine file `[plant]` | `stoich` 14.64 becomes FACT: 1:34C4 = 0x3A8F / 1024 (9:7674-9:7687) | FACT |
| 3 | engine file `[geometry]` | `displacement` stays 2543 cm3; add to its `src` that the ROM's standard air charge 1:3004 = 4803 x 2^-22 lb is 2544 cm3 of air at 1.225 g/L, which decides the CONFLICT against 2495 | INFERENCE (strong) |
| 4 | ledger `[function.maf]` | `y_scale` 0.1 -> **0.142574** kg/h; the same for `[ram.maf]` | conversion FACT; unit INFERENCE (strong) |
| 5 | ledger `[function.fn_32b0]` | `role = "injectors.dead_time"`, `axes = "as_role"`, `group = "fuel"` | FACT (code and run) |
| 6 | ledger `[machine]` | `power_on_ram = { v = ["0x0B00..0x0BAB 0xFF"], ... }` | the ROM side FACT; what a real RAM holds at battery connect is UNKNOWN, hence INFERENCE, as CDAN4's |
| 7 | ledger `[ram.pw1]`, `[ram.pw2]` | `scale` 0.0128 -> 0.0106667 ms, and say the offset 0x02C6 is not in the word | FACT |
| 8 | `tests/ruth.rs` | the warm open-loop window (0.7 to 1.0) holds: runs B, C and D read 0.76 to 0.83 at idle after the start. The closed-loop mean stays at 0.92 to 0.94 until the closed-loop chain is traced | run B, D |

Plant points the runs show, for R5 to decide and label (none is a constant to tune):

- **Unmetered air.** RUTH adds 0.81 kg/h (1:3158) to the metered air. A plant with no such path
  runs 5 % rich at idle in open loop. Whether the real engine has air that bypasses the meter (a
  crankcase or purge path) is hardware, UNKNOWN here.
- **Hot intake air.** RUTH adds 2.5 % to the charge with ACT at or above 120 °F (1:3138). What it
  corrects (the meter's reading in hot air, or charge heating) is not decided by the code.
- **Throttle and breathing.** With the MAF unit right, wide-open throttle gives a load of 0.56 at
  4500 rpm and 0.52 at 6000 rpm at a manifold pressure of 75 and 69 kPa, and the barometric learn
  settles at 0x95F2 = 18.7 inHg (run B; 25.0 in R2's run 2 only because the air read 1.43 high). A
  real engine at wide open is near 100 kPa and a load of 0.85 or more. So the plant's throttle
  passes about 0.63 of the air RUTH's TP air table expects. RUTH's load-based open-loop threshold
  (0.75, 1:3316) is then never reached; open loop at wide open comes from the TP threshold 1:36C0
  alone. This is the throttle law and `tp_wot` stand-in of the plant, not a fuel value.
  **Closed 2026-11-27 (step N1, emulator/docs/plans/na-breathing.md section 6):** on the physical
  intake the same run reads 99.0 and 97.3 kPa, loads of 0.83 and 0.81, a barometric learn of
  0xEF27 = 29.89 inHg, and R60 bit 7 set (the 0.75 threshold is reached).

## 8. The 15 entries left UNKNOWN by R2

### 8.1 1:32FA, 1:3316, 1:3346: the load thresholds of open loop (FACT)

9:6D5D-9:6E10 sets the flags; `r3d_bits.py` and the coverage of run 1 give their only readers
(the other scan hits are inside other instructions):

| Flag | Set by | Read at |
|---|---|---|
| R68 bit 7 | load 0x1316 at or above fn 1:32FA(ECT); hysteresis 1:32F6 | 9:6E69, 9:6FB7 |
| R60 bit 7 | load at or above fn 1:3316(RPM); hysteresis 1:32F6 | 9:6DAC |
| R68 bit 6 | R60 bit 7 and the warm flag R56 bit 2 | 9:6E73, 9:6FC8, both only when 1:32E1 = 00 (it is) |
| R60 bit 6 | load 0x1314 at or **below** fn 1:3346(RPM); hysteresis 1:32F8 | 9:6DFC |
| R68 bit 5 | R60 bit 6, R60 bit 5 (speed byte 0x1019 at 1:32DF = 0xFF) and timer 0x1784 at 1:32DE = 0xFF | 9:6E76, 9:6F5D |

- 9:6E65-9:6E79: while none of R68 bits 7, 6, 5 is set the 1/8 s timer 0x175E is held at 0.
- 9:6FAD-9:7004: R68 bit 7 with 0x175E at or above 1:32E2 = 0, or R68 bit 6 with 0x175E at or
  above 1:32E3 = 0x20 (4 s), or R69 bit 1, or 0x06DB bit 3, sets **0x06DB bit 6**. R68 bit 5 with
  0x175E at or above 1:32E4 sets 0x06DB bit 7 (9:6F5D-9:6FA5).
- 9:700A-9:702E: 0x06DB bit 5, 6 or 7 sets Rae bit 0 and **R69 bit 6**.
- 9:7101-9:7161: R69 bit 6 (or R5B bit 3 or bit 0) takes 9:7161, `orb R60,10`: **open loop**
  (R60 bit 4, ATAFF-v5r section 2.7).

So 1:32FA is the load above which fuelling goes open loop at once (1.0 from 100 °F, 0.85 at 80 °F
and below), 1:3316 the warm load above which it goes open loop after 4 s (0.75 to 4000 rpm, 0.55
from 5000), and 1:3346 a low-load reason that 1:32DF and 1:32DE switch off. Run A: R60 = 0x90 at
4500 rpm and wide open (bit 7 and bit 4), lambda word 0x69F0. R2's note read 1:3346's compare
backwards ("above Y"); `cmpw Y,load; jnc` sets the bit when Y is at or above the load.

### 8.2 1:36C0: the wide-open TP threshold of open loop (FACT)

TP above closed at or above Y sets 0x03AB bit 7 (9:7E81-9:7EA0). 9:7F08-9:7F4F: that bit sets R5C
bit 3 and **0x06DB bit 3**, which 9:6FD5 turns into 0x06DB bit 6, and so open loop as above. Flat
32000. Run 1 reaches 9:7F0F. Run C: TP 0xB500 at wide open, R60 = 0x10.

### 8.3 1:2C45 and 1:2C4F: the EGR regulator limit and the EGR flow test

- 0:73B7-0:74D3 (FACT, path): a difference equation on the EGR error 0x132C and its older values
  0x132E, 0x1330 (1:4842, 1:4848) and the older outputs 0x1328, 0x132A (1:4840). The output is held
  to 1:4846 - 256 x fn 1:2C45(vacuum 0x139D) and stored through 0:43CB in 0x1086 and the word R69.
  INFERENCE (name): the EGR regulator duty and its ceiling. Not reached: the feedback 0x036C is not
  modelled.
- 0:76EE-0:7929 (FACT, path): with the vacuum 0x139C between 1:487B and 1:487A (R8A bit 2) and a
  steady charge (R8A bit 3), 0x139A = fn 1:2C4F(0x139D). With the monitor grant R8B bit 5 and the
  counters 0x0752, 0x0755 and 0x075B past 1:647C, 1:647D and 1:647F, the EGR pressure word 0x1336
  is compared with 0x139A x 64, and the record 0x0744 (index 0x84) is counted through 0:7AFF when
  the pressure is above it and through 0:7ACE when it is below with the regulator word R69 above
  1:6476 (0:78BB-0:78D7); which of the two is the pass was not read. INFERENCE (name): the least feedback pressure the flow test accepts. Off: the EGR
  bit of the monitor mask 1:6816 is 0 (`r2-io-monitors.md` section 4.1); 0:7873 is not executed.

### 8.4 1:2D5C, 1:2D74, 1:2D98, 1:2DB0, 1:2DC8: the EVAP inputs and the leak threshold

All in the EVAP monitor, which the mask leaves off (1:6816 bit 2 = 0). FACT for the paths,
INFERENCE for the names.

- 1:2D5C: X = 0x0366, A/D channel 1 (`r2-io-monitors.md` section 2) -> 0x1404, the fuel tank
  pressure; tested against 1:6672 and 1:6674 (8:7F4E-8:7FCB). Flat 0.
- 1:2D74: X = 0x1408, a ratio of the two fuel level words 0x143E and 0x1440 corrected by the
  supply byte 0x1239 (8:7FE1-8:804B) -> 0x1406, copied to 0x1446 / 0x1448 and filtered into 0x1442:
  the fuel level.
- 1:2DB0: rows of 1:2DC8 from the fuel level 0x1442. 1:2D98: columns from 0x143C, the largest
  0x02D6 of the test (8:8657-8:8661); 0x02D6 = the purge flow 0x1518:0x151A >> 6 (9:8B74-9:8B87).
- 1:2DC8: cell / 4 -> 0x1438 and the keep-alive word 0x0880. The test compares 0x140E = 0x1402 -
  0x140C, the change of the tank pressure word since the phase began, with 0x1438: at or below
  passes, above counts a retry against 1:66BC (8:888C-8:88BF, 8:89E1-8:89F4).

### 8.5 1:2BE4 and 1:2AE8: the injection timing (FACT path; name INFERENCE)

9:81F7 adds fn 1:2AE8(ECT) to the cell of 1:2BE4, limits the sum to 0-180 and returns it x 64.
9:8112-9:81F1 reduces it modulo 0x2D00, filters it with 1:48D8 into **0x02C4** (x 4, wrapped at
0xB400) and stores (0x02C4 + 0x280) x 16 / 1:4828 in **0x02D2**. 0xB400 = 720 x 64, so 0x02C4 is in
1/64 crank degree and one cell count is **4 crank degrees**; 1:4828 = 480 makes 0x02D2 PIP periods
x 256 (120 degrees each). The injector scheduler walks each bank's timing word [R4A+0x0202] toward
0x02D2 (0:3879-0:3906). The column 0x1344 is fn 1:2208 of RPM (8:4D6F). Every cell is 69 = 276
degrees; 1:2AE8 is flat 0. Which edge of the pulse and which reference the angle counts from were
not traced. The alternates 1:2604 and 1:2608 (38 = 152 degrees) are taken at 9:80CA and 9:80DF,
not executed in run 1.

### 8.6 1:2FAC: read only inside the HO2S monitor (FACT)

The one place that sets 0x1577 bit 7 is 8:D1FD, reached only through `jb B5,R89` at 8:D1DA with
0x1576 bit 3 set; 8:D35D clears it. R89 bit 5 is the HO2S monitor grant, which 1:6816 = 0x12
never gives. So the table is never read on RUTH. INFERENCE (name): the delay used while the
response test modulates the fuel.

### 8.7 1:2562: no reader (FACT by scan; bounded)

The two stores 8:2FAC (0x025E) and 8:2FCF (0x025C) are the only references to those words: no
direct, base-indexed, zero-indexed or other long-indexed operand in banks 0, 8 or 9, and no table
in bank 1 holding either address. The result is computed and not used by this image. The role
stays INFERENCE (the idle bypass air and its share per event as a load).

### Count

| Entry | Result | Label |
|---|---|---|
| 1:32FA, 1:3316, 1:3346, 1:36C0 | open-loop thresholds | FACT |
| 1:2BE4, 1:2AE8 | injection timing | FACT path, INFERENCE name |
| 1:2C45, 1:2C4F | EGR regulator limit, EGR flow test | FACT path, INFERENCE name; not reached |
| 1:2D5C, 1:2D74, 1:2D98, 1:2DB0, 1:2DC8 | EVAP monitor inputs and threshold | FACT path, INFERENCE name; off by the mask |
| 1:2FAC | HO2S monitor only | FACT (off) |
| 1:2562 | no reader in the image | FACT (scan); role INFERENCE |

## 9. The temperature entries read through a scratch register (FACT)

`README.md` says twelve; the ledger had fourteen with °C (thirteen functions and one axis). In each
the caller loads the scratch register with `ldsbw` from Rc5 or Rc6, the bytes R2 showed to be 2 °F a
count by run, so the X of each is that byte:

| Entry | Call site | Scratch register loaded at | From |
|---|---|---|---|
| 1:2410 `act_density` | 8:2D11, 8:338F | 8:2D0E, 8:338C | Rc6 (ACT) |
| 1:2800 `tf_air_gain` | 8:5A42 | 8:5A3F | Rc5 (ECT) |
| 1:3068 `crank_air_ect` | 8:2BE7 | 8:2BE4 | Rc5 |
| 1:3080 `tpair_act_mult` | 8:2C35 | 8:2C32 | Rc6 |
| 1:3382 `f_3382` | 9:7042 | 9:7031 | Rc5 |
| 1:3B1C `f_3b1c` | 0:7FDD, 0:8012 | 0:7FDA, 0:800F | Rc6 |
| 1:4D36 `f_4d36` | 8:E55A | 8:E557 | Rc5 |
| 1:4D52 `f_4d52` | 8:E567 | 8:E564 | Rc6 |
| 1:4E8C `f_4e8c` | 8:E7AB | 8:E7A8 | Rc5 |
| 1:63C2 `f_63c2` and `axis.ax_63c2` | 9:7ACD | 9:7ACA | Rc5 |
| 1:6962 `f_6962` | 9:363B | 9:3638 | Rc5 |
| 1:6982 `f_6982` | 9:364C | 9:3649 | Rc6 |
| 1:4D11 `t70_fn_4d11` | 8:E463 | 8:E43F-8:E45C | (0x122C x 1:4D10 + 0x02DF x (0x40 - 1:4D10)) >> 6 |

For 1:4D11 the two bytes are the start temperatures: **0x122C is the start ACT** (Rc6 while the
first 8 samples are taken, then the high byte of their sum 0x14CA, 8:36FA-8:3714) and **0x02DF the
start ECT** (Rc5 until 8 samples are taken, one each time the timer 0x16CA passes 1:4868, then the
high byte of 0x1224, 8:3963-8:3996). Both are 2 °F a count.

Each entry now has `x_scale = 2`, `x_unit = "°F"` and the site in its `src`; the axis values are
doubled. No entry in the ATAFF ledger says °C in a unit field now.

## 10. Writers and units from R2's "Still open" 3 and 4

| Item | Result | Label |
|---|---|---|
| 0x122C | start ACT byte, section 9 | FACT |
| 0x02DF | start ECT byte, section 9 | FACT |
| 0x02B6 | lambda x 128, section 3 | FACT |
| 0x0796 | written at 9:2E7F: a term from the word 0x0790 (9:2F41) x 128 / (0x075C >> 5), while 0x075C >> 5 is below 0x077A. In the torque model 9:2E5D; what 0x075C and 0x0790 hold is group B's | FACT (writer), UNKNOWN (meaning) |
| 0x0366 | A/D channel 1, the fuel tank pressure (`r2-io-monitors.md` section 2) | FACT path |
| 0x08A4 | the stores at 8:BA5B and 8:BA7E clear and step it; the address also stands in a bank-1 list at 1:8344 (`00 84 13 80 A4 08 A5 67 A6 67 ...`). What reads that list and loads the first pair was not followed | UNKNOWN |
| the conditions at 9:73F2-9:741C that clear 0x0789 | not looked at | UNKNOWN |
| air per event 0x0170 | it is an air flow, 2^-10 lb/min; the charge words are 2^-22 lb (section 3) | INFERENCE (strong) |
| open-loop tables' cells (0x15CC) | the result 0x120C is lambda x 32768 (FACT); the cells' own scales were not retraced | open |
| HEGO bias cell, desired EGR cell, idle terms 0x1372 / 0x1374 | not looked at | open |

## 11. Corrections to earlier notes

- `r2-fuel-air.md` "Still open" 1: the denominator's second term [R26+0x159A] is the HO2S
  monitor's bias (trace-1 B5), 0 in normal running, not a fuel trim; the trim is [R26+0x0890].
- `r2-io-monitors.md` section 5.1 and the notes of 1:325E, 1:3277, 1:3290: 1:32AA and 1:32AC are
  the slopes above and below the breakpoint, not the two banks' slopes (section 1). Those three
  entries are not in this group's edit list; their notes still say "each bank's slope word".
- `r2-io-monitors.md` section 6 and `[ram.pw1]`, `[ram.pw2]`: the pulse word is 10.667 us a count
  and leaves out the offset (section 3).
- `r2-io-monitors.md` section 4.7 and `[function.maf]`: the Y unit is decided by the ROM
  (section 3): 0.142574 kg/h.
- The engine file's injector `src`: "0x120C reads about AFR x 2304" is lambda x 32768; 33700 is
  lambda 1.028.
- `r2-fuel-air.md` section 13, 1:3346: the compare was read backwards (section 8.1).
- `r2-fuel-air.md` section 3 and "Still open" 6: the learn's 25.0 inHg came with the air read 1.43
  high; with the MAF unit right it is 18.7 inHg (section 7).

## Proposed new ledger entries

For the lead to merge; nothing here is in the ledger. Rows 4 to 7 of section 7 are changes to
existing entries outside this group's edit list.

```toml
# [machine], beside states_per_second
power_on_ram = { v = ["0x0B00..0x0BAB 0xFF"], label = "INFERENCE", src = "research/05-hardware-io/ataff-definition/r3-fuel-scaling.md section 5: RUTH fills its adaptive fuel tables 0x0B00-0x0BAB with 0x80 only when their sum differs from 0x0874 by more than 1 (0:9D05-0:9D28, FACT), which an all-zero first power-up never makes it do (the cells then read 0, a -50 % trim, below the learning floor 1:2646 = 0x40); run E. What a real RAM holds at battery connect is UNKNOWN, hence INFERENCE" }

[scalar.stoich]
name      = "Stoichiometric air/fuel ratio"
addr      = "1:0x34C4"
width     = "word"
signed    = false
scale     = 0.0009765625
unit      = ""
reference = 14991
label     = "FACT"
src       = "r3-fuel-scaling.md sections 1 and 2: 9:7674-9:7687 -> 0x06B6, the divisor of the fuel word with the lambda word (9:76C0-9:76F6); 14.64. 1:34C2 holds the same value and is used when byte 0x034F = 1 (8:3A75-8:3A82, not followed)"

[scalar.injector_slope_high]
name      = "Injector slope above the breakpoint"
addr      = "1:0x32AA"
width     = "word"
signed    = false
scale     = 0.000216290
unit      = "g/s"
reference = 11792
label     = "FACT"
src       = "r3-fuel-scaling.md sections 1 to 3: 9:6B13 -> 0x032E, the divisor at 0:3791-0:379C; one count is 2^-21 lb/s (the unit INFERENCE, strong): 2.5505 g/s, 20.24 lb/h"

[scalar.injector_slope_low]
name      = "Injector slope below the breakpoint"
addr      = "1:0x32AC"
width     = "word"
signed    = false
scale     = 0.000216290
unit      = "g/s"
reference = 12313
label     = "FACT"
src       = "r3-fuel-scaling.md sections 1 to 3: 9:6B34 -> 0x0330, the divisor at 0:3785-0:379C; 2.6632 g/s, 21.14 lb/h"

[scalar.injector_breakpoint]
name      = "Injector slope breakpoint (fuel mass per injection)"
addr      = "1:0x25DA"
width     = "word"
signed    = false
scale     = 0.0135181
unit      = "mg"
reference = 236
label     = "FACT"
src       = "r3-fuel-scaling.md sections 1 to 3: 0:378B, 9:6B4B; one count is 2^-25 lb (INFERENCE, strong): 3.190 mg"

[scalar.injector_min_pulse]
name      = "Minimum injector pulse"
addr      = "1:0x32AE"
width     = "word"
signed    = false
scale     = 0.0038147
unit      = "ms"
reference = 0
label     = "FACT"
src       = "r3-fuel-scaling.md section 1: 9:6B88 x [Ree] >> 16 -> 0x0336 in units of 2 ticks, the floor at 0:37AF"

[scalar.standard_air_charge]
name      = "Standard air charge per cylinder (load 1.0)"
addr      = "1:0x3004"
width     = "word"
signed    = false
scale     = 0.000108145
unit      = "g"
reference = 4803
label     = "FACT"
src       = "r3-fuel-scaling.md section 3: the divisor of the load at 8:2EBF; one count is 2^-22 lb (INFERENCE, strong): 0.5194 g, 424.0 cm3 of air at 1.225 g/L, 2544 cm3 for six cylinders"

[scalar.unmetered_air]
name      = "Air flow added to the metered air"
addr      = "1:0x3158"
width     = "word"
signed    = false
scale     = 0.0036914
unit      = "g/s"
reference = 61
label     = "INFERENCE"
src       = "r3-fuel-scaling.md sections 1 and 6: 8:2E6D-8:2E9A, (this + 0x1004) x 8 + 0x1006 turned into charge counts per event (R8D) and added at 0:3412; 0.225 g/s. The value and the path are FACT, the name INFERENCE"

[scalar.open_loop_delay_warm]
name      = "Open-loop delay after the warm load threshold"
addr      = "1:0x32E3"
width     = "byte"
signed    = false
scale     = 0.125
unit      = "s"
reference = 32
label     = "FACT"
src       = "r3-fuel-scaling.md section 8.1: 9:6FCB against the timer 0x175E (1/8 s)"

[ram.air_charge]
name   = "Air charge per intake event"
addr   = "0x019A"
width  = "word"
signed = false
scale  = 0.000108145
unit   = "g"
label  = "INFERENCE"
src    = "r3-fuel-scaling.md sections 1 and 3: word R9B, written 0:3595, multiplied by the fuel word at 0:371E; 2^-22 lb"

[ram.air_flow]
name   = "Air flow from the charge"
addr   = "0x0170"
width  = "word"
signed = false
scale  = 0.0265777
unit   = "kg/h"
label  = "INFERENCE"
src    = "r3-fuel-scaling.md section 3: 8:2EA0-8:2EB7, cylinders x charge x RPM word / 32768; 2^-10 lb/min"

[ram.maf_gps]
name   = "MAF flow in g/s"
addr   = "0x153E"
width  = "word"
signed = false
scale  = 0.01
unit   = "g/s"
label  = "INFERENCE"
src    = "r3-fuel-scaling.md section 3: 8:30E3-8:30FA, 0x1312 x 45360 / 11453; run B equals the plant's air flow to 0.1 %"

[ram.fuel_trim1]
name   = "Adaptive fuel trim, bank 1"
addr   = "0x0890"
width  = "word"
signed = false
scale  = 0.00390625
unit   = "×"
label  = "FACT"
src    = "r3-fuel-scaling.md sections 1 and 5: 0:9E7F-0:9E87, the interpolated cell of 0x0B00 + 0x80; read at 9:76B6; bank 2 at 0x0892"

[ram.fuel_word1]
name   = "Fuel per unit air, bank 1"
addr   = "0x032A"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = "fuel/air"
label  = "FACT"
src    = "r3-fuel-scaling.md section 1: 9:76FB; 2^15 x trim / (14.64 x lambda), so 32768 = a fuel/air ratio of 1; bank 2 at 0x032C"

[ram.fuel_mass1]
name   = "Fuel mass per injection, bank 1"
addr   = "0x0304"
width  = "word"
signed = false
scale  = 0.0135181
unit   = "mg"
label  = "INFERENCE"
src    = "r3-fuel-scaling.md sections 1 and 3: 0:3780; fuel word x air charge / 4096; 2^-25 lb; bank 2 at 0x0306"

[ram.injector_offset]
name   = "Injector offset"
addr   = "0x02C6"
width  = "word"
signed = false
scale  = 0.0053333
unit   = "ms"
label  = "FACT"
src    = "r3-fuel-scaling.md section 1: 8:343A and 9:6BC0 from fn 1:32B0; added to each pulse at 0:3CCC and 0:3D12; timer ticks. Run: 181 at 14.2 V"

[ram.adaptive_sum]
name   = "Sum of the adaptive fuel tables"
addr   = "0x0874"
width  = "word"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-fuel-scaling.md section 5: 0:9D05-0:9D28, 0:9CF8"

[ram.start_act]
name   = "Start-up ACT"
addr   = "0x122C"
width  = "byte"
signed = true
scale  = 2
unit   = "°F"
label  = "FACT"
src    = "r3-fuel-scaling.md section 9: 8:36FA-8:3714"

[ram.open_loop_reasons]
name   = "Open-loop reasons (bit 3 wide-open TP, bit 6 high load, bit 7 low load)"
addr   = "0x06DB"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-fuel-scaling.md sections 8.1 and 8.2: 9:6FAD-9:7004, 9:7F21-9:7F4F; bits 5 to 7 set R69 bit 6 at 9:700B"

[ram.injection_timing]
name   = "Injection timing angle"
addr   = "0x02C4"
width  = "word"
signed = false
scale  = 0.015625
unit   = "°"
label  = "INFERENCE"
src    = "r3-fuel-scaling.md section 8.5: 9:81D5, wrapped at 0xB400 = 720 x 64; the reference point is not traced"
```

## Still open

1. **The lb units** rest on the ROM alone (section 3). A Ford calibration summary for this family,
   or the OBD air-flow PID traced to 0x153E, would make them FACT.
2. **The closed-loop offset**: the plant settles at lambda 0.92 to 0.94 at idle in closed loop with
   either set of files (run D). For the closed-loop group.
3. **Unmetered air, the hot-air term and the throttle** (section 7) are plant questions for R5.
4. **Crank fuel**: the pulse from 0x02CA and the byte 0x06DD (section 1) was read, not checked by
   run; the unit of 0x02CA is not decided.
5. **Injection timing**: the edge and the reference of the angle (section 8.5).
6. **1:2562** has no reader; whether a diagnostic reads 0x025C / 0x025E by address from outside the
   image cannot be shown from the ROM.
7. **Byte 0x034F** (the alternate stoich word 1:34C2, same value): set at 8:3A75 when a byte from
   8:3AC5 reads 0x41; not followed.
8. **0x08A4, 0x0789's clear, 0x0796's meaning, the open-loop cells' scales, the HEGO bias and
   desired EGR cell units** (section 10).
9. The entries of 1:325E, 1:3277, 1:3290 and `[ram.pw1]`, `[ram.pw2]`, `[ram.maf]`,
   `[function.maf]`, `[function.fn_32b0]` need the edits of sections 7 and 11; they were outside
   this group's edit list.
