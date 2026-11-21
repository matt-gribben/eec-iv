# CZAJL/DZA1 (EDIS-8 with multi-spark, SAW on HSO 8): what the engine plant can take from it

**Strategy:** `v3-ca477338` (one member). **Image:** `eecanalyzer/CZAJL/DZA1.bin`. Vehicle
UNKNOWN. A 2.0 µs-tick build. Its code is laid out like CZAW0's. Method, tools and labels:
[README.md](./README.md).

**Time base.** The emulator runs on a 2.4 µs tick, so DZA1 sees 1.2 × the emulator's RPM, and its
widths in emulator µs are 1.2 × the real ones (FACT: `×0x8000` at 0x5FC4, `×0x0FA0` at 0x7170).
Runs below give emulator values and the converted real values.

Base registers at run time (FACT): Rf0 = D800, Rf2 = DA10, Rf4 = DBF2, Rf6 = E54E, Rf8 = E862,
Rfa = EDC0, Rfc = F05C, Rfe = FCFA.

## 1. Ignition selection: no selector; SAW is unconditional

| Evidence | Label |
|---|---|
| R98 is loaded with the SAW table 0x4B60 unconditionally at 0x5C91 (PIP handler; the call at 0x5C98 is skipped only when Re1.2), 0x5DC1 (call at 0x5DC8 unless Rb4.1) and 0x5FED (inside the routine) | FACT (listing) |
| The spark routine 0x5EA2-0x5FED has CZAW0's branch set (RAM state bits; ROM thresholds, clamps and the multi-spark flag) and no type test, and no TFI branch follows | FACT (listing) |
| ANTI/VET1's type decode is absent. `[Rf6+2]` (0xE550 = 1) is read at 0x436F (a chain calling 0x3EFF) and 0x70C8 (sets Rea.1), neither on the spark path | FACT (listing; corpus scan) |

## 2. PIPs per cycle and cylinders

PIPsC byte **0xE560** (`[Rf6+0x12]`) = 8: 4 PIPs per rev, 8 cylinders. FACT. RPM × 4 in Raa
(FACT: 7192 at 3 PIPs/rev and 2000 emulator rpm, i.e. 2000 × 3/4 × 1.2 × 4).

## 3. SAW channel and encoding, with multi-spark

| Item | Value | Label |
|---|---|---|
| Channel | **HSO 8**; table 0x4B60: 0x58 set, next entry 0xC8 clear | FACT |
| Spark word | RAM 0x0468 (`[R78+0xE8]`, R78 = 0x0480, short-indexed so 0xE8 is −0x18; first given as 0x0568, which is another variable written at 0x909F: run `sparkword_dza1`, ANY1.md §8.8), quarter-degrees, stored at 0x5F4D, after the min/max clamp (0x5F1B-0x5F32) | FACT |
| Formula | 0x5F5A-0x5F62: 1540 − 25.6 µs per degree | FACT |
| Fixed 10° | Re1.2 at 0x5F51 | FACT |
| Clamps | floor 0x104 when Re1.3 (set at 0x5FAD when the +0x800 adder is applied), else 0x44; ceiling 0x704 | FACT |
| Multi-spark flag | **0xE886** (`[Rf8+0x24]`) = **1** | FACT |
| Multi-spark window | +0x800 while Raa is below 0xE882 = 5000 (enter, 1250 rpm) or, once active, 0xE884 = 5200 (1300 rpm) | FACT (bytes, listing; rpm from Raa = RPM × 4) |
| Enable code | Re1.7 (cranking) set: the SAW is exactly 0x800 = 2048 µs | FACT (listing 0x5F91-0x5F94) |
| µs to ticks | `×0x8000` at 0x5FC4 | FACT |
| Launch | PIPsC-indexed table 0x5E98 at 0x5FB8 | FACT |

Runs at 4 PIPs/rev (FACT):

| Emulator rpm (strategy rpm) | SAW, emulator µs | Real µs | Reading |
|---|---|---|---|
| 167 (200) | 2458 | 2048 | the bare enable code while cranking |
| 167 (200), 0xE886 poked to 0 | 1541 | 1284 | fixed 10° |
| 750 (900) | 4253 | 3544 | 2048 + 1496: multi-spark at 1.7° |
| 1250 (1500) | 1670 | 1392 | 5.8°, no adder |

FACT, cause UNKNOWN: at 2000 and 2500 emulator rpm (2400 and 3000 strategy rpm) at 4 PIPs/rev the
SAW alternates between 1541 and 2458 emulator µs (the fixed-10° and the bare-2048 widths, the
cranking path), and Raa reads 0 at the end of the 2500 rpm run. 1250, 1667, 3000 and 4000 rpm are
clean. The E4 DZA1 proof should check this on a 2.0 µs machine before trusting either.

## 4. Pin map for the engine plant

| Signal | Pin | Label and evidence |
|---|---|---|
| `pip` | hsi:0 | FACT (dispatch bit 0 → 0x5AE5) |
| `ki` | hsi:1 | INFERENCE; enabled by 0xE8B7 = 1 |
| `bp` | hsi:2 | INFERENCE: period handler 0x5E80; in the base mask 0x8D |
| `sti` | hsi:3 | INFERENCE: 0x4E00; in the base mask |
| `vss` | hsi:5 | INFERENCE: 0x5E5E, called on HSI bit 5 at 0x4DB6 (FACT, listing), the same shape as CZAW0's 0x66A8 and A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDA12 = 1. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: 0x5E15, called on HSI bit 6 at 0x4DBC (FACT, listing), the same shape as CZAW0's 0x665F and A9L's HSI5 (CID) handler 0x29CE; always enabled. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `idm` | hsi:7 | INFERENCE: 0x48FC, the EDIS IDM shape |
| HSI mask | 0xEF | FACT |
| `saw` | hso:8 | FACT |
| `inj1`…`inj8` | hso:0 … hso:7, set in the order 0, 2, 6, 1, 5, 4, 3, 7 at 1500 emulator rpm | FACT (run). INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8. At a bench idle (667 emulator rpm) only ch0, 3, 5 and 6 fired: UNKNOWN why |
| HSO 9 | one short pulse per PIP (144-151 emulator µs) | FACT that it runs; function UNKNOWN |
| A/D converted | all of 0-12, and 15 | FACT |
| `maf` | ad:6 | FACT (Vmaf code 0x60B4-0x60C5) |
| `ect`, `act` | ad:8, ad:9 | FACT that both feed the thermistor curve (§5). INFERENCE that ad8 is ECT and ad9 is ACT: the curve is shared, so the runs cannot tell coolant from air; the split is A9L's layout (ch8 ECT, ch9 ACT) |
| `vpwr` | ad:2 | FACT that ad2 moves byte 0x032A (0xC2 at 0x100 counts, 0xDF at 0x200: not linear in a 2 s run, UNKNOWN why) |
| other A/D | as CZAW0 | INFERENCE (A9L layout) |
| `isc`, `evr`, `fp`, `am1`, `am2` | | UNKNOWN. LSO bits 1, 4, 5, 6 and 7 and BIDI bit 5 toggle on the bench |

## 5. Curves the plant inverts

| Role | Address | Reference pairs (DZA1.bin, FACT) |
|---|---|---|
| `maf.curve` | **0xD814** (Rf0 + 0x14, at 0x20D4), word pairs; Y in 2.0 µs-tick units (INFERENCE, from W4D2) | [65535, 3348], [20476, 3348], [19456, 2875], [18432, 2455], [17408, 2081], [16384, 1752], [15565, 1517], [14746, 1306], [13926, 1137], [13107, 983], [12288, 828], [10650, 574], [9830, 473], [9011, 370], [8602, 326], [7782, 260], [6554, 186], [5734, 145], [4915, 105], [4096, 74], [3686, 65], [3277, 51], [2867, 43], [2458, 32], [0, 32] |
| `thermistor.curve` | **0xD9FC** (returns to 0x6E5E), ECT and ACT | A9L's bytes |
| `injectors.dead_time` | **0xE3B4** (inline 0x47C2 at the call 0x7160; input 0x032A; × 0x0FA0 at 0x7170: 31.25 µs per count) | [255, 19], [240, 19], [208, 25], [176, 33], [160, 39], [128, 57], [96, 105], [0, 105] |

## 6. What the §6.1 `engine` row asks for that DZA1 cannot supply as written

- **A `selector` byte: there is none.**
- **The 2.0 µs tick** (as W4D2). Until the machine has a per-image tick, every DZA1 run is 1.2 ×
  off, and the E4 proof "DZA1's +2048 µs below its RPM threshold decodes as multi-spark" would
  test the wrong threshold (1250/1300 strategy rpm is 1042/1083 emulator rpm).
- `isc`, `evr`, `am1`, `am2` (UNKNOWN).

## 7. Reproduce

```
probe eec-iv/eecanalyzer/CZAJL/DZA1.bin 4 167 4 peek=aa watch=5f8b:54             # 2048 code
probe eec-iv/eecanalyzer/CZAJL/DZA1.bin 4 167 4 poke=e886:00                       # 10°
probe eec-iv/eecanalyzer/CZAJL/DZA1.bin 4 1250 3 fn=6b32 fn=6ba8 vary=8:100:300
```
