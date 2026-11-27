# FTE1 (CDAN4-1ade4466): the fuel path, and why the engine plant runs it lean

Research pass with runs, 2026-11-27, branch `eecv-v4`. Labels: FACT = code bytes or a run; INFERENCE =
reasoned (with what would confirm it); UNKNOWN = not found. Addresses are `bank:addr`; image
`roms/FTE1.BIN` (sha256 8012...9082). Base registers as fte1-engine-profile.md §7 (Rd4 0x0280, Rd6 0x0380,
Rd8 0x0480, Rdc 0x0880, Re2 0x1080, Re4 0x1180, Re6 0x1280, Re8 0x1380, Rea 0x1480, Rec 0x1580; Rf0 1:2060,
Rf4 1:25A4, Rf6 1:32EA, Rfa 1:40CC). **Short indexed offsets are signed**: `[Re8+d8]` is 0x1380 - 0x28 =
0x1358, `[Re8+b4]` is 0x1334, `[Rdc+ba]` is 0x083A. An odd word register is the register file's upper page
(R8d = word 0x018C). No source, ledger or test file was edited and cargo was not run: the runs used the
prebuilt `eec-bench` and, for §6, a scratch copy of the ledger, the image and `definitions/` (in the session
scratchpad, `fuel/ws`).

## Summary

The lean running has **three causes that partly cancel**, none of them a failure mode or a fuel cut:

1. **The adaptive fuel cells read 0, which is -50 % long-term trim (FACT).** The two 86-byte adaptive tables
   live in keep-alive RAM at 0x0B00-0x0B55 and 0x0B56-0x0BAB; the per-bank multiplier is cell + 0x80 with
   0x0100 = 1.0 (8:65BA-8:65C6). FTE1 fills them with 0x80 only when their sum differs from the stored sum
   word 0x083A by more than 1 (8:643B-8:6459). The emulator's first power-up RAM is all zero: sum 0 = stored
   0, so the tables pass as valid and every cell stays 0. The module then commands **half** the fuel. A real
   module's keep-alive RAM never holds this state (the learning floor is cell 0x40, 1:2667).
2. **The MAF curve's unit is 0.14257 kg/h per count, not the ledger's 0.1 (FACT code, INFERENCE strong for
   the unit).** The ROM itself converts the flow word to g/s x 100 with x 45360 / 11453 (8:828B-8:82A2):
   one count = 2^-31 lb per 5.333 µs timer tick = 0.039605 g/s. The plant turns its airflow into counts
   through the curve with 0.1, so the module reads **1.426 x the plant's air**. That alone would run rich;
   it also pushes the module's load up by 1.426, into the open-loop enrichment region at 3000 rpm / 30 %.
3. **The plant charges no dead time and uses one 2.39 g/s slope.** FTE1 adds a battery offset (0.56 ms at
   14.2 V, table 1:2E44) to every pulse and works on a two-slope injector (2.751 g/s below 4.177 mg,
   2.474 g/s above; immediates at 8:600B-8:6041). The ledger has no `injectors.dead_time` function, so the
   plant counts the offset as fuel (rich, more so at short pulses).

Net, in open loop with LAMBSE 1.0: 2.000 / 1.4257 x 1.035 / (pulse / fuel time) = lambda 1.26 at 2000 / 15 %,
1.32 at 3000 / 30 %, 1.34 at 1300 / 25 % (§5; the run gives 1.261, 1.316, 1.344). At 2000 / 15 % the closed
loop hides it (LAMBSE falls to 0.79-0.88, then the cells learn up); at 3000 / 30 % the inflated load holds
the module in open loop at LAMBSE 0.844, so lambda stays 1.14.

With the three traced values in a scratch ledger and engine file, and the keep-alive RAM given any content
the ROM rejects, **the plant's lambda equals the commanded LAMBSE with nothing fitted**: 0.993-0.998 at
LAMBSE 1.000 on six operating points, 0.811 at 0.812, 0.781 at 0.781, 0.799 at 0.805 (§6).

## 1. The fuel path (FACT, code; RAM values from run B, §5)

| Step | Where | What |
|---|---|---|
| MAF word | 1:7411-1:7438 | converter code 1 -> word 0x01C8 (R4a); out of range unless 0x12C0..0xF500 (1:743E-1:7448) |
| Transfer | 1:745A-1:74A3 | interpolation on the 30 pairs at 1:20A4 from a cached pointer (0x1360) -> flow word **0x1358** |
| Air per event | 1:74A7-1:74E1 | flow x elapsed ticks (0x1362; 704 at 2000 rpm, half a PIP period: both PIP edges sample) >> 9; this sample + the last (0x10A4 + 0x10A6) + signed adder 0x109C -> **0x10A2**. So air charge = flow x PIP period / 512 (run: 626 x 1406 / 512 = 1719, + 10 = 1729) |
| Manifold filter | 1:7532-1:7681 | 0x10A2 -> 0x1098 -> **0x10AC**, the air charge the fuel uses; equal to 0x10A2 in the steady state (run) |
| Load | 8:6620-8:6632 | **0x135A** = air charge x 32768 / 0x1972 (immediate). 0x8000 = 1.0 (the code compares it with 0x0CCD, 0x2000, 0x2666, 0x6666, 0x7333 = 0.1, 0.25, 0.3, 0.8, 0.9: 1:A0BA, 8:3A8B, 8:4DD1, 1:9D13, 1:A0C0) |
| OBD air flow | 8:828B-8:82A2 | **0x1120** = flow word x 0xB130 / (0x597A >> 1) = x 45360 / 11453 |
| LAMBSE | 8:5ED5-8:5F19 | per bank: LAMBSE word 0x1322 / 0x1324 (0x8000 = 1.0) + bias 0x0448 / 0x044A -> 0x044E / 0x0450. Limits 0x599A..0xA666 (0.70..1.30) in 0x15DA-0x15E0 (written 1:F131-1:F141; run). Source byte 0x13E6 / 0x13E7 (8:563B): run shows 4 for the first 20 s (LAMBSE 1.000), 5 in open loop (LAMBSE 0x6E00, 0x6C00: round table values), 0 in closed loop |
| Fuel multiplier | 8:5EA7-8:5F19 | **0x10B8 / 0x10BA** = base (0x40 = 1.0, `ldzbw R3c,40`; a lookup replaces it while R9b bit 2 is set) x long-term trim 0x0844 / 0x0846 / (**0x3A8F** x LAMBSE). 0x3A8F = 14.64 x 1024: **stoichiometric 14.64**. With trim 0x0100 and LAMBSE 1.0 the word is 2238 = 2^15 / 14.64; with trim 0x0080 it is 1119 (run) |
| Long-term trim | 8:6507-8:65C6 | 0x0844 / 0x0846 = interpolated cell of 0x0B00.. / 0x0B56.. (bytes, index map 1:2F60 = Rf4 + 0x9BC) **+ 0x80**. OBD scaling at 8:8249-8:8263 (x 0x8000 >> 16) gives 128 for 0x0100: 0x0100 is 0 % |
| Fuel mass | 1:77A5-1:780D | per bank: 0x10B8 x 0x10AC, plus the signed transient 0x0256:0x0258, minus 0x0354:0x0356 (0 in every run; UNKNOWN name), << 4; high word -> **0x1364 / 0x1366** |
| Pulse width | 1:7812-1:7856, 1:78E2 | high word below 0x0135: PW = (mass32 >> 2) / [0x10B2]; else PW = (mass32 >> 2) / [0x10B0] - [0x10B6]. Floor [0x133A] = 0 (8:5FF1 `ldw R44,0`). -> **0x1326 / 0x1328**, one unit = 2 timer ticks |
| Duty limit | 1:7860-1:78A7 | PW x 64 / PIP period against [Rfa+4] (1:40D0); not reached in any run |
| Schedule | 1:7BD3-1:7D6F | one injector per PIP event, channel = cylinder - 1, bank from 1:2E5D; close = open + 2 x PW + offset [0x1334] (1:7CF3-1:7D03, 1:7D44-1:7D60). Run: PW 225 -> 555 ticks, PW 337 -> 777 ticks, offset 105 |
| Offset | 8:31F4-8:321A | [0x1334] = byte function 1:2E44 (input 0x1088, the filtered battery byte, volts x 16) x 256 x 0x05DB >> 16 ticks; one table count = 5.855 ticks = 1/32 ms |
| Fuel used | 1:7D72-1:7DA5 | the same two-slope model run backwards on each pulse, summed into 0x1346:0x1348 |
| Transient | 1:7682-1:779D; 8:66BD-8:6709 | a film mass 0x025C:0x025E filled and emptied per event with gains from 0x0270-0x0276 (tables Rf4 + 0x7D6 = 1:2D7A and Rf4 + 0x736 = 1:2CDA); its per-event term 0x0256:0x0258 is 0 at steady state (run). Names INFERENCE |

### Injector constants (immediates, 8:5FF1-8:6072)

| Item | Code | Value |
|---|---|---|
| Low slope (below the breakpoint) | 8:600B `ldw R36,31ad` | 0x31AD = 12717 |
| High slope | 8:603D `ml2w R34,2caf`, 8:6041 `divw R34,31ad` | 0x2CAF = 11439 |
| Breakpoint | 8:6022 `ldw R42,135`; 1:7818 `cmpw R4e,135` | 0x0135 = 309 fuel-mass units |
| Time base | 8:6007 `ml2w R38,5b8d` | 0x5B8D = 23437 = 93750 / 4 (one PW unit = 1 / 93750 s = 2 ticks) |
| Flow modifier | 8:5FFD-8:6004 | (0x132C >> 1) + 0x0800; 0x132C = 0 in every run (UNKNOWN name) |
| Run values | 0x10B2, 0x10B0, 0x10B4, 0x10B6 | 0x8AE8 = 12717 x 65536 / 23437; 0x7CF2 = 11439 x 65536 / 23437; 0x008E (breakpoint PW); 0x0010 (= breakpoint / high - breakpoint / low) |

Offset table 1:2E44 (byte pairs, X = volts x 16, Y = 1/32 ms): FF 0F, F0 0F, E0 12, D0 18, C0 1C, B0 1E,
A0 24, 80 39, 60 66, 00 66: 0.469 ms at 15 V, 0.5625 at 14 V, 0.75 at 13 V, 0.875 at 12 V, 1.125 at 10 V,
1.78 at 8 V, 3.19 ms at 6 V and below. The byte after it is the bank table 1:2E5D.

## 2. Units

| Quantity | Unit | Label | Evidence |
|---|---|---|---|
| Timer tick | 5.333 µs (187.5 kHz) | FACT (code), as fte1-engine-profile.md item 2 | SAW encoder x 0x2FFF / 0x10000 tick per µs; rpm constant 11,249,996; and 0x5B8D = 93750 / 4 above |
| Flow word 0x1358 (MAF curve Y) | 2^-31 lb per tick = 8.7311e-5 lb/s = **0.039604 g/s = 0.14257 kg/h** | FACT that the ROM scales it so; INFERENCE (strong) that 0x1120 is OBD air flow in 0.01 g/s | 8:828F `ml2w R34,b130` (45360 = 453.6 g/lb x 100), 8:8293 `ldw R38,597a; shrw 1` (11453 = 2^31 / 187500). A9L's unit is the same 2^-31 lb per (its 2.4 µs) tick (a9l-tables-and-idle.md §4.1) |
| Air charge 0x10AC | 2^-22 lb (= flow x ticks / 512) | INFERENCE (strong), two ways | from the flow unit; and the load divisor 0x1972 = 6514 units = 0.7045 g = 575.1 cm3 (4601 / 8) of air at 1.225 g/L |
| Fuel mass 0x1364 | 2^-25 lb | INFERENCE (strong) | mass = air x 8 / 14.64 units at trim 1.0 and LAMBSE 1.0 (2238 / 4096) |
| Slopes | 2^-21 lb/s: low **21.83 lb/h = 2.7506 g/s**, high **19.636 lb/h = 2.4741 g/s** | INFERENCE (strong) | PW seconds = mass units / (16 x slope word), from the code; A9L's Hi_slope is 11442 at the same scale (19.64 lb/h); Ford's calibration summaries give ALOSL / AHISL in lb/s and FUEL_BKPT as the mass where the slope changes [FP]; 19 lb/h is the stock 4.6 SOHC injector [LMR] |
| Breakpoint | 309 x 2^-25 lb = **4.1771 mg** | INFERENCE (strong) | same scale |
| Stoichiometric | 14.64 | FACT | 8:5EE0 `ldw R38,3a8f` |

The three chains close on each other only with these units: flow (2^-31 lb/tick) x period / 512 = air
(2^-22 lb); air / 14.64 = fuel (2^-25 lb x 8 / 8); fuel / slope (2^-21 lb/s) = seconds x 16 = PW units x
93750 / 4 / 65536 x 4. With the ledger's 0.1 kg/h the same code would mean 13.8 lb/h injectors at trim 1.0
and a standard cylinder charge of 0.494 g for a 575 cm3 cylinder.

[FP] Ford Performance calibration summaries, e.g. https://performanceparts.ford.com/parts/ics/m-9593-lu47.pdf
(ALOSL, AHISL in lb/s; FUEL_BKPT). [LMR] https://lmr.com/page/Mustang-Fuel-Injector-Size-Guide (1996-1999 GT
4.6: 19 lb/h; a Stangnet table also lists 21 lb/h for 1996-98, which is this ROM's low slope, 21.83). No
source names the Thunderbird's injector; the ROM's slopes decide it.

## 3. The keep-alive adaptive tables (FACT, code and run)

| Item | Where | What |
|---|---|---|
| Tables | 8:64AF-8:64CD | 0x56 bytes at 0x0B00 and 0x56 at 0x0B56, filled with **0x80**; the fill returns the sum 0x2B00 each |
| Sum word | 8:645F-8:647D; 8:642E | **0x083A** = sum of both tables (0x5600 when fresh), kept up to date on each learning step |
| Test | 8:643B-8:6459 | sum - [0x083A]; more than 1 apart: fill both and store the sum. Called at boot (8:2152) and from 8:6130 while Rba bit 4 (keep-alive reset) is set |
| Keep-alive reset | 1:9A13-1:9AC1 | signatures 0x0800 = AA, 0x0ABE = C6, 0x0BB2 = 75 and word 0x0840 in range; on failure it rewrites them and clears other cells, but **does not touch 0x083A or the tables** |
| Other fill | 8:647E-8:64AE | when 1:3343 = 00 (it is) and R8e bit 0 / bit 1 is set (1:DC1F, with 0x0713 / 0x0737 bit 2): a per-bank fill on a fault request |
| Learning | 8:63F8-8:643A | one count per step, floor [Rf4+C3] = 1:2667 = **0x40**, ceiling 1:2668 = **0xC0**: multiplier 0.75..1.25 |

Run (unmodified image and ledger, 1 s after power-up): 0x0800 = AA, 0x0ABE = C6, 0x0BB2 = 75 (the reset
ran), 0x083A = 0x0000, 0x0B00.. = 00. With the engine running 0x0844 = 0x0846 = 0x0080 and the multiplier
0x10B8 = 1119. The same run with only the word 0x083A set to 0x1234 before the first instruction: 0x083A =
0x5600, cells 0x80, 0x0844 = 0x0100, multiplier 2238. The same with 0x075C-0x0BFF filled with FF or with A5:
identical. So all-zero keep-alive RAM is the one content FTE1 accepts without initialising it, and a cell of
0 is below the learning floor, so no real module holds it.

## 4. What the plant does with it (emulator/src/engine.rs, read only)

- Airflow to counts: `prof.maf_counts(airflow_kgh / maf_kgh_per_unit)` with `maf_kgh_per_unit` = the MAF
  curve's `y_scale` (0.1 in the ledger). The module reads back its own curve, so 0x1358 = plant kg/h x 10
  (run: 626 at 62.66 kg/h) while the module's own g/s word says 24.79 g/s = 89.2 kg/h.
- Fuel: each injector's opening less `injector_dead_time(vbat)`, through the two-slope `injector_grams`,
  once per cycle per injector, into its bank. `injector_dead_time` returns 0 with no `injectors.dead_time`
  function in the ledger; FTE1's ledger has none. The engine file gives 2.39 g/s for both slopes, labelled
  INFERENCE "S-GK ... FTE1's own injector slope scalars are not traced".
- The accounting itself is right (§6): eight injectors, one pulse per cycle each, both banks equal.

## 5. The numbers (unmodified image, ledger and engine file; coolant 90 °C; lever P; dyno hold)

| Point | t | Plant air kg/h | Flow word | Module g/s (0x1120) | Air charge | Load | LAMBSE | Trim | Multiplier | PW | Pulse | Plant lambda | Torque N·m |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2000 / 15 % | 12 s | 62.66 (17.41 g/s) | 626 | 24.79 | 1729 | 0.265 | 1.000 | 0x080 | 1119 | 225 | 555 tk = 2.96 ms | **1.261** | -16 |
| | 60 s | 67.91 | 679 | 26.89 | 1875 | 0.288 | 0.879 / 0.848 | 0x092 | 1451 | 324 | 4.12 ms | 1.006 / 0.978 | -1 |
| | 180 s | 72.19 | 721 | 28.55 | 1991 | 0.305 | 0.985 / 0.970 | 0x0A7 | 1482 | 352 | 4.38 ms | 0.995 / 0.980 | 3.5 |
| 3000 / 30 % | 12 s | 137.59 | 1375 | 54.45 | 2528 | 0.389 | 1.000 | 0x080 | 1119 | 337 | 777 tk = 4.14 ms | **1.316** | 9 |
| | 180 s | 159.01 | 1590 | 62.97 | 2916 | 0.448 | 0.844 (source 5, open loop) | 0x080 | 1326 | 467 | 5.54 ms | **1.139** | 39 |
| 1300 / 25 % | 12 s | 80.03 | 800 | 31.68 | 3395 | 0.521 | 1.000 | 0x080 | 1119 | 459 | 1023 tk = 5.46 ms | **1.344** | 38 |
| | 60 s | 86.78 | 867 | 34.33 | 3679 | 0.565 | 0.777 / 0.739 | 0x087 | 1519 | 682 | 7.93 ms | 1.009 / 0.967 | 78 |
| | 180 s | 92.25 | 922 | 36.51 | 3911 | 0.600 | 0.971 / 0.967 | 0x0AE | 1566 | 753 | 8.59 ms | 0.983 / 0.991 | 87 |

(Air rises with time because the intake air cools from 90 °C to ambient. Offset 0x1334 = 105 ticks = 0.560 ms
in every row.)

Where the open-loop lambda comes from, 2000 / 15 % at 12 s:

| Step | Module | Plant |
|---|---|---|
| Air per cylinder event | 1729 x 2^-22 lb = 0.1870 g | 62.66 kg/h / 133.3 events/s = 0.1306 g (ratio 1.426 + the adder 10) |
| Fuel wanted at lambda 1 | 0.1870 / 14.64 = 12.77 mg | 8.92 mg |
| Fuel commanded | x trim 0.5 = 6.39 mg = high word 472 x 2^-25 lb | |
| Pulse | PW 225 + 16 = 241 units = 2.571 ms of flow at 2.4741 g/s (6.36 mg), + 0.560 ms offset = 2.96 ms | 2.96 ms x 2.39 g/s, no dead time = 7.07 mg |
| Lambda | | 0.1306 / (7.07e-3 x 14.64) = **1.261** |

As factors: 2.000 (trim) / 1.4257 (MAF unit) x 1.035 (2.4741 / 2.39) / (pulse / flow time). Pulse / flow
time is 2.96 / 2.571 = 1.152 at 2000 / 15 %, 4.144 / 3.765 = 1.101 at 3000 / 30 %, 5.456 / 5.067 = 1.077 at
1300 / 25 %: lambda 1.261, 1.320, 1.349 against the run's 1.261, 1.316, 1.344.

Why 3000 / 30 % stays lean: the module's load is 0.39-0.45 (the plant's air is 0.27-0.31 of a standard
cylinder), LAMBSE comes from source 5 (0x6E00 then 0x6C00, round table values) and the trim cell there
stays 0, so nothing closes the loop: 1.316 x 0.844, with the offset's smaller share of the longer pulse
(5.54 ms against 5.15 ms of flow), = 1.14. With the traced values the same
point reads load 0.27-0.31 and runs closed loop (§6). The open-loop table's address was not traced
(UNKNOWN); the source byte and the round values are the evidence that it is one.

Free in Park at 25 %: starting at 25 % throttle the unmodified set fired at -7 to -10 degrees at 741 rpm
with lambda 1.13 and stalled within 2 s; I did not reproduce a steady 1300 rpm free state, so the 1300 rpm
row above is a dyno hold. With the traced values the same start runs up to 2140-2955 rpm at lambda 0.94-1.01.

## 6. The same points with the traced values (scratch ledger and engine file; nothing fitted)

Scratch changes: MAF curve `y_scale` 0.142574; a byte function at 1:0x2E44 with role `injectors.dead_time`
(X 1/16 V, Y 0.03125 ms); engine file injector_low_flow 2.7506, injector_flow 2.4741, injector_breakpoint
0.0041771; and the word 0x083A set to 0x1234 before the first instruction so the ROM fills its own cells.

| Point | t | Module g/s | Plant g/s | Load | LAMBSE | Trim | PW | Pulse | Plant lambda | Torque N·m |
|---|---|---|---|---|---|---|---|---|---|---|
| 2000 / 15 %, P | 12 s | 17.38 | 17.41 | 0.186 | 1.000 | 0x100 | 323 | 4.01 ms | **0.993** | -7 |
| | 180 s | 20.04 | 20.05 | 0.215 | 0.995 / 0.985 | 0x0FF / 0x100 | 375 | 4.60 ms | 1.011 / 0.981 | 3 |
| 3000 / 30 %, P | 12 s | 38.17 | 38.22 | 0.272 | 1.000 | 0x100 | 479 | 5.67 ms | **0.995** | 30 |
| | 180 s | 44.15 | 44.17 | 0.315 | 1.015 / 0.979 (closed loop) | 0x100 | 547 | 6.61 ms | 1.010 / 0.975 | 46 |
| 1300 / 25 %, P | 12 s | 22.21 | 22.23 | 0.366 | 1.000 | 0x100 | 651 | 7.50 ms | **0.993** | 67 |
| | 180 s | 25.62 | 25.63 | 0.422 | 1.021 / 0.996 | 0x100 | 736 | 8.42 ms | 1.014 / 1.013 | 86 |
| 2000 / 8 %, P | 12 s | 9.03 | 9.05 | 0.097 | 0.946 | 0x100 | 171 | 2.38 ms | 0.933 | -46 |
| 3000 / 30 %, OD | 60 s | 41.46 | 41.50 | 0.295 | 0.991 / 0.988 | 0x100 | 527 | 6.23 ms | 0.981 / 0.977 | 68 |
| 3000 / 80 %, OD | 60 s | 75.25 | 75.28 | 0.535 | **0.812** (source 5) | 0x100 | 1185 | 13.20 ms | **0.811** | 186 |
| 3000 / 100 %, OD | 40 s | 78.81 | 78.84 | 0.562 | **0.805** | 0x100 | 1256 | 14.00 ms | **0.799** | 193 |
| 4500 / 100 %, OD | 40 s | 107.84 | 107.88 | 0.511 | **0.781** | 0x100 | 1175 | 13.09 ms | **0.781** | 178 |

The module's g/s word now equals the plant's air within 0.2 %, and delivered lambda equals LAMBSE within
0.7 % from 4 ms to 14 ms pulses and within 1.4 % at 2.4 ms, in open and closed loop. Each change alone does not: only the 0x083A
write gives lambda 0.673 at 2000 / 15 % (the 1.426 air and the uncharged offset); only the scratch files
give 1.98.

## 7. The torque shortfall

FACT (run and engine.rs): torque = 88 N·m per gram of air per cycle x spark factor x mixture factor - losses
(friction 0.97 + 0.15 x krpm bar, pumping 1 - MAP ratio). At 3000 / 30 % in P with the traced values: air
1.767 g per cycle -> 155.5; spark 15.0 degrees against the plant's best-torque line 33.8 gives 0.78; mixture
0.99; losses 2.01 bar = 73.4; net **46 N·m**. The parts:

| Part | Size | Label |
|---|---|---|
| Lean mixture | mixture factor 0.81 at lambda 1.3, 0.93 at 1.15; gone with §6 | FACT (run) |
| Spark capped at 15 degrees in P and N | spark source 0x13CD = 6 (the cap 0x13A2, tables 1:3FF6 / 1:4020, rom-evidence-v4r.md §7) in P and in N; in OD the same point runs 28-29 degrees (source 1) and 68 N·m | FACT (run); that it is a Park / Neutral cap is INFERENCE (its inputs were not traced here) |
| 10 degrees below about 1550 rpm | at 1300 rpm the plant's ignition is in its limp state: SAW 3204 µs (1156 + 2048, the multi-spark code), `bad_reads` on every event, fired 10.0 against 15.0 commanded | FACT (run); cause UNKNOWN (ignition model, not fuel; not traced here) |
| The plant's breathing | 30 % throttle gives MAP 42 kPa at 3000 rpm; wide open gives 82 kPa and 284 kg/h, 0.56 of a standard cylinder charge | FACT (run); the throttle law, `ve` 0.8 and manifold are generic stand-ins in engine.rs, not engine-file values |
| Wide open | 193 N·m at 3000 rpm (spark 16.6, lambda 0.80) against the engine file's 380 N·m rating, which is S-GK INFERENCE | FACT (run) |

So at the reported points the shortfall is the lean mixture, the P / N spark cap and (at 1300 rpm) the
ignition's 10 degrees, on top of a part-throttle model that gives low manifold pressure. No engine-file
value is wrong for torque: the plant reads only `[plant]` (displacement, injectors, thermostat, TP, stoich,
max rpm) and not `[ratings]`. The wide-open shortfall (about half the rating) is the generic plant's (`ve`,
`torque_per_gram`, friction and the throttle law in engine.rs); changing those needs a sourced torque
curve (`[ratings.curve]` is UNKNOWN) and is a plant-wide question, not an FTE1 value.

## 8. Proposed changes

| # | Where | Change | Label |
|---|---|---|---|
| 1 | ledger `[function.maf]` | `y_scale` 0.1 -> **0.14257** (kg/h per count); src: 8:828B-8:82A2 (x 45360 / 11453 to g/s x 100), the load divisor 0x1972 at 8:6629, this note | the conversion is FACT; the unit INFERENCE (strong). Confirmed further by the mode $01 PID $10 reply carrying 0x1120 (not traced) |
| 2 | ledger, new function with role `injectors.dead_time` | addr `1:0x2E44`, byte, `x_scale` "1/16" V, `y_scale` 0.03125 ms, reference [[255,15],[240,15],[224,18],[208,24],[192,28],[176,30],[160,36],[128,57],[96,102],[0,102]]; src 8:31F4-8:321A, 1:7CFF, 1:7D44 | FACT (table, code, run: 105 ticks at 14.2 V); scales INFERENCE (strong: 0x05DB / 256 ticks = 1/32 ms) |
| 3 | engine file `[plant]` | `injector_low_flow` **2.7506** g/s (0x31AD x 2^-21 lb/s), `injector_flow` **2.4741** g/s (0x2CAF), `injector_breakpoint` **0.0041771** g (0x0135 x 2^-25 lb); src 8:600B, 8:603D, 8:6022, 1:7818; `stoich` 14.64 becomes FACT (8:5EE0) | immediates FACT; units INFERENCE (strong), §2 |
| 4 | the system (generic) | first power-up must not leave keep-alive RAM in a state no module holds. Either the ledger declares the keep-alive ranges (FTE1 has no `[profile] kam`; fte1-engine-profile.md item 1 gives 0x075C-0x0BFF as INFERENCE) and a battery-connect fill other than zero, or the machine's cold RAM is not all zero there. FTE1 needs only that the tables' sum differs from 0x083A by more than 1; FF and A5 fills both work (§3) | the ROM side is FACT; the mechanism is a design choice for the owner. Until it exists, a test that writes 0x083A before boot is a labelled workaround whose open item is this row |
| 5 | RUTH (ATAFF) | its MAF `y_scale` is the same borrowed 0.1 and its injector flow (2.33 g/s) was fitted to it; retrace it the same way (its g/s conversion, slopes, offset table, adaptive tables) | INFERENCE: not traced here |

Not proposed: any change to the plant's fuel accounting (it is right, §6), to `maf_zero_flow_counts`, or any
tuned number.

## 9. Open items

- The open-loop LAMBSE table behind source 5, the source 4 period (the first 20 s) and the closed-loop entry
  conditions: addresses UNKNOWN; only their effect is recorded (§1, §5).
- The transient-fuel tables (1:2D7A, 1:2CDA) and the subtracted term 0x0354:0x0356: names INFERENCE / UNKNOWN.
- 0x132C, the injector flow modifier (0 in every run): UNKNOWN.
- The spark cap in P and N (0x13A2) and the plant ignition's 10 degrees below about 1550 rpm (§7).
- Other keep-alive values that an all-zero first power-up leaves at 0 (the idle-air learned cells are the
  other agent's subject; fte1-idle-air-v4r.md).
- The 4.6's torque curve and injector part number: no fetched source.
