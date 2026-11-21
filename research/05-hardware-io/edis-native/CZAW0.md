# CZAW0: T4J1 and W4D2 (EDIS-6, SAW on HSO 8): what the engine plant can take from them

**Strategies:** T4J1 `v3-e708e5b1` and W4D2 `v3-8c36ca25`, one member each, two strategy keys.
**Representative image:** `eecanalyzer/CZAW0/T4J1.BIN`; W4D2 (`eecanalyzer/CZAW0/W4D2.bin`)
wherever it differs. Vehicle UNKNOWN. Method, tools and labels: [README.md](./README.md).

Base registers at run time (FACT, both images): Rf0 = D992, Rf2 = DBBA, Rf4 = DD88,
Rf6 = E6E6, Rf8 = EA42, Rfa = EF44, Rfc = F1DA, Rfe = FD2C.

**W4D2 against T4J1.** Their walked listings have the same instructions at the same addresses.
44 instructions differ, every one in an immediate timing constant (FACT, full listing diff; the
same count as `strategy-identity.md`): scaled by 1.2 (`×0x6AAB` → `×0x8000` at 0x680F, 0x6829,
0x684F, 0x686F; `×0x0D06` → `×0x0FA0` at 0x7C17 and 0xB77F; 0x15B3 → 0x1A0A; 0x09C4 → 0x0BB8;
`×0xCB73` → `×0xF424`), divided by 1.2 (0x1422 → 0x10C7 at 0x49D3, 0x6AF9, 0x8DB7, 0x9715), or a
32-bit constant loaded as two words (0x57FC/0x5800, 0x7E21/0x7E25, 0x813C/0x8140, 0xAAF6/0xAAFA). W4D2 is the same strategy built for a 2.0 µs timer tick.
Its MAF Y values are T4J1's divided by 1.2 (2964 against 3556 at 5 V; FACT), so that curve's
units follow the tick (INFERENCE).

## 1. Ignition selection: no selector; SAW is unconditional

| Evidence | Label |
|---|---|
| The HSO pointer R98 is loaded with the SAW command table 0x545A unconditionally before each call of the spark routine: 0x64C7 (PIP handler), 0x6606, and 0x6838 inside the routine | FACT (listing) |
| The spark routine 0x66EC-0x6838 tests no ignition-type byte. Its branches are RAM state (R4C.0, R8D.0, R4C.2, Rcd, R2D.6, Re1.2, Re1.3, Re1.7, Rb4.1, R49.7, R28.2) and ROM values that are thresholds or clamps (`[Rf8+0x1E]` RPM, `[Rf8+0x14-0x16]` spark trims, `[Rf8+0x0F/0x10]` clamps, `[Rf8+0x0E]` multi-spark flag, `[Rf8+0x0A/0x0C]` multi-spark RPM) | FACT (listing) |
| There is no TFI branch: unlike ANY1 (0x59C2), ANTI (0x6771) and VET1 (0x66E2), no PIPsC-indexed period divide follows the SAW test. The only PIPsC reader in the routine is the launch table at 0x67FF | FACT (listing; list of PIPsC readers) |
| ANTI/VET1's type decode (`ldb R53,[Rf6+2]; cmpb R53,4; jnc`, then a bit tested before the SAW) is absent. `[Rf6+2]` (0xE6E8 = 0) is read twice, at 0x4C5E (part of a chain that calls 0x470C) and 0x7B6F (sets Rea.1), neither on the spark path; the corpus scan found no guard either | FACT (listing; `../edis-research/2026-11-19-corpus-ignition-scan.md`) |
| Run-time gates: Re1.2 (fixed 10°) is set below a cranking/underspeed RPM (0x7690-0x7705, Raa against `[Rfa+0x42]` and others); Re1.7 is the cranking flag (set at 0x76C5); Rb4.1 is "RPM above `[Rf8+4]`" (0x8269) | FACT (listing); the names "cranking" and "underspeed" are INFERENCE |

So the native ignition kind of CZAW0 is fixed in code: EDIS-N with N from PIPsC.

## 2. PIPs per cycle and cylinders

PIPsC byte **0xE6F6** (`[Rf6+0x10]`) = 6 in both: 3 PIPs per rev, 6 cylinders. FACT. RPM × 4 is
in Raa (FACT: 7992 at 2000 rpm on T4J1; W4D2 reads 9592 at 2000 emulator rpm, the 1.2 × error of
a 2.0 µs build on the emulator's 2.4 µs tick).

## 3. SAW channel and encoding

| Item | Value | Label |
|---|---|---|
| Channel | **HSO 8**; table 0x545A: 0x58 set, next entry 0x5462 0xC8 clear | FACT |
| Spark word | RAM 0x0554 (`[R7a+0xD4]`, R7a = 0x0580, short-indexed so 0xD4 is −0x2C; first given as 0x0654: runs `sparkword_t4j1`, `sparkword_w4d2`, ANY1.md §8.8), quarter-degrees, stored at 0x6798, after the min/max clamp (0x6766-0x677D) | FACT |
| Formula | 0x67A5-0x67AD: 1540 − 25.6 µs per degree | FACT |
| Fixed 10° | Re1.2: 0x504 at 0x679F | FACT |
| Clamps | floor 0x104 when Re1.3 (set at 0x67F8 when the +0x800 adder is applied), else 0x44; ceiling 0x704 | FACT |
| Multi-spark | flag **0xEA50** (`[Rf8+0x0E]`) = 0 in both. Thresholds on Raa: 0xEA4C = 4000 (1000 rpm, to enter) and 0xEA4E = 4800 (1200 rpm, while active); Re1.7 gives the bare 0x800 | FACT (bytes, listing); rpm from Raa = RPM × 4 (FACT) |
| µs to ticks | 0x680F: T4J1 `×0x6AAB` (2.4 µs), W4D2 `×0x8000` (2.0 µs) | FACT |
| Launch | PIPsC-indexed table 0x66E2 at 0x6803 | FACT |
| While cranking | T4J1 at 200 rpm: SAW 1284 µs (fixed 10°) | FACT (run) |
| W4D2 at 0° | 1848 emulator µs, which is 1540 real µs | FACT (`ignition-by-strategy.md`) |

## 4. Pin map for the engine plant

| Signal | Pin | Label and evidence |
|---|---|---|
| `pip` | hsi:0 | FACT (dispatch bit 0 → 0x6312) |
| `ki` | hsi:1 | INFERENCE (flag only, as A9L's KI); enabled by 0xEA6F = 1 |
| `bp` | hsi:2 | INFERENCE: period handler 0x66CA, A9L's BP shape; in the base mask 0x8D |
| `sti` | hsi:3 | INFERENCE: handler 0x570A, run only when R9C.2; in the base mask |
| `vss` | hsi:5 | INFERENCE: 0x66A8, called on HSI bit 5 at 0x56AC (FACT, listing): rising-edge count, timer reset and timestamps, nearly instruction for instruction A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDBBC (T4J1 = 2, W4D2 = 1). Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: 0x665F, called on HSI bit 6 at 0x56B2 (FACT, listing), counts against PIPsC × 16, nearly instruction for instruction A9L's HSI5 (CID) handler 0x29CE with bit 6 for bit 5; always enabled (0x21B4). Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `idm` | hsi:7 | INFERENCE: 0x51F6, ANY1's EDIS IDM shape (edge times, falling-edge down-counter) |
| HSI mask | 0xEF (0, 1, 2, 3, 5, 6, 7) | FACT |
| `saw` | hso:8 | FACT |
| `inj1`…`inj6` | hso:0 … hso:5, set in the order 0, 3, 1, 4, 2, 5 (both) | FACT (run). INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6 |
| HSO 9 | one short pulse per PIP (276-300 µs on T4J1); table 0x544A (0x59 / 0xC9) | FACT that it runs; function UNKNOWN (a tachometer output, INFERENCE weak) |
| A/D converted | all of 0-12, and 15 | FACT |
| `maf` | ad:6 | FACT (Vmaf code 0x68FF-0x6910) |
| `ect`, `act` | ad:8, ad:9 | FACT that both feed the thermistor curve (§5). INFERENCE that ad8 is ECT and ad9 is ACT: the curve is shared, so the runs cannot tell coolant from air; the split is A9L's layout (ch8 ECT, ch9 ACT) |
| `vpwr` | ad:2 | FACT (byte 0x032E) |
| `tar`, `vcal`, `sccs`, `ego2`, `tp`, `nds`, `ego1`, `evp` | ad:0, 1, 4, 5, 7, 10, 11, 12 | INFERENCE (A9L layout; every channel is converted) |
| `isc`, `evr`, `fp`, `am1`, `am2` | | UNKNOWN. LSO bits 4-7 toggle at a bench idle; no BIDI bit |

## 5. Curves the plant inverts

| Role | Address | Reference pairs (FACT) |
|---|---|---|
| `maf.curve` | **0xD9A6** (Rf0 + 0x14, at 0x20E3), word pairs | T4J1: [65535, 3556], [20480, 3556], [19456, 3133], [18432, 2792], [17408, 2382], [16384, 2087], [15565, 1828], [14746, 1585], [13926, 1370], [13107, 1166], [12288, 1005], [11469, 853], [10650, 715], [9830, 588], [9011, 481], [8192, 384], [7373, 311], [6554, 249], [5734, 195], [4915, 148], [4096, 106], [3686, 89], [3277, 74], [1638, 32], [0, 0]. W4D2: the same X; Y [2964, 2964, 2620, 2319, 1984, 1739, 1525, 1321, 1142, 971, 838, 711, 597, 490, 402, 320, 260, 208, 162, 123, 88, 74, 62, 26, 0] |
| `thermistor.curve` | **0xDBA6** (returns to 0x77AA), ECT and ACT | A9L's bytes (both images) |
| `injectors.dead_time` | **0xE548** (inline 0x47C0 at the call 0x7C07; input 0x032E; × 0x0D06 on T4J1, × 0x0FA0 on W4D2, at 0x7C17: 31.25 µs per count on both ticks) | [255, 26], [208, 35], [192, 40], [176, 46], [160, 54], [128, 83], [96, 240], [0, 240] (both) |

## 6. What the §6.1 `engine` row asks for that CZAW0 cannot supply as written

- **A `selector` byte: there is none** (§1). §6.1 requires one.
- **W4D2's 2.0 µs tick.** The emulator runs every image on a 2.4 µs tick, so W4D2 sees 1.2 × the
  RPM and sends SAW and injector widths 1.2 × too long in emulator time (FACT). `hso_tick_us` is
  reserved in 4a and not accepted.
- `isc`, `evr`, `am1`, `am2` (UNKNOWN).

## 7. Reproduce

```
probe eec-iv/eecanalyzer/CZAW0/T4J1.BIN 3 200 4 peek=aa watch=67d6:54     # crank: 1284 µs
probe eec-iv/eecanalyzer/CZAW0/T4J1.BIN 3 1500 3 fn=74db fn=7551 vary=8:100:300
lst1 eec-iv/eecanalyzer/CZAW0/T4J1.BIN > T4J1.lst ; lst1 .../W4D2.bin > W4D2.lst ; diff the two
```
