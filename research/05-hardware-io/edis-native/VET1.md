# VET1 (EDIS-6, SAW on HSO 8): what the engine plant can take from it

**Strategy:** `v3-50a1cbf8` (one member). **Image:** `eecanalyzer/VET1/VET1.BIN`. Vehicle UNKNOWN
when this was written; the ledger's application facts since name the 1994 Ford Explorer 4.0
automatic. The engine profile built from this survey and its runs:
[`../vet1-definition/profile-trace.md`](../vet1-definition/profile-trace.md).
Its code is laid out like ANTI's (the same decode, SAW and HSI routines at nearby addresses).
Method, tools and labels: [README.md](./README.md).

Base registers at run time (FACT): Rf0 = BE00, Rf2 = C0F4, Rf4 = C368, Rf6 = C9FC, Rf8 = CF62,
Rfa = D50C, Rfc = D766, Rfe = D7E2.

## 1. Ignition selection: a selector exists, with predicate "≥ 4"

| Item | Value | Label and evidence |
|---|---|---|
| Selector byte | **0xC9FE** (`[Rf6+2]`) = 4 | FACT |
| Decode | 0x6006-0x6012: R93.2 = (byte ≥ 4) | FACT (listing) |
| SAW branch | 0x65EF `jb B2,R93,65f4`; otherwise `sjmp 66e2`, the TFI branch (reads PIPsC at 0x66E2) | FACT (listing) |
| Predicate | **SAW when the byte is ≥ 4.** At 2500 rpm, 3 PIPs/rev, HSO 8: 00 gives 4001/4001 µs; 01-03 give 2942/5057 µs; 04, 05, FF give the SAW (1034 µs) | FACT (run) |

## 2. PIPs per cycle and cylinders

PIPsC byte **0xCA12** (`[Rf6+0x16]`) = 6: 3 PIPs per rev, 6 cylinders. FACT.

## 3. SAW channel and encoding

| Item | Value | Label |
|---|---|---|
| Channel | **HSO 8**; table 0x5486: 0x58 set, next entry 0xC8 clear; `ldw R8e,5486` at 0x6690 | FACT |
| Spark word | RAM 0x023C (`[R6c+0xBC]`, R6c = 0x0280, short-indexed so 0xBC is −0x44; first given as 0x033C: run `sparkword_vet1`, ANY1.md §8.8), quarter-degrees, stored at 0x65EB, after the min/max clamp (0x65D1-0x65E8) | FACT |
| Formula | 0x65FD-0x6605: 1540 − 25.6 µs per degree | FACT |
| Fixed 10° | Rdc.2 at 0x65F4 | FACT |
| Clamps | floor 0x104 when R2d.1 (set at 0x6650 when the +0x800 adder is applied), else 0x44; ceiling 0x704 | FACT |
| Multi-spark | flag **0xCF7E** (`[Rf8+0x1C]`) = 0; thresholds 0xCF7A = 0x0000, 0xCF7C = 0x7D00 | FACT |
| µs to ticks | `×0x6AAB` at 0x6667 | FACT |
| Launch | PIPsC-indexed table 0x6580 at 0x665B | FACT |
| While cranking | 200 rpm: SAW 1284 µs | FACT (run) |

## 4. Pin map for the engine plant

| Signal | Pin | Label and evidence |
|---|---|---|
| `pip` | hsi:0 | FACT (dispatch bit 0 → 0x6003) |
| `idm` | hsi:7 | INFERENCE: handler 0x51F0 has ANTI's shape (tests the type byte for 2 and 4) |
| `vss` | hsi:5 | INFERENCE: 0x6543, called on HSI bit 5 at 0x56DF (FACT, listing): edge count, timer reset and timestamps (which edge, through R7F, not traced), the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xC0F6 = 1. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: 0x64DF, called on HSI bit 6 at 0x56D9 (FACT, listing), counts against PIPsC × 32 as ANTI's does; enabled by 0xCA02 = 1. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `bp` | **none**: the HSI2 handler 0x6562 exists but its enable byte 0xC100 = 0, so the mask is 0xE1 (0, 5, 6, 7) | FACT (byte, run) |
| `ki` | none: the mask code (0x82D9-0x82F7) has no KI enable | FACT (listing) |
| `saw` | hso:8 | FACT |
| `inj1`…`inj6` | hso:0 … hso:5, set in the order 0, 3, 1, 4, 2, 5 | FACT (run). INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6 |
| A/D converted | 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 15; not 0 or 5 | FACT |
| `maf` | ad:6 | FACT (Vmaf code 0x6BBB-0x6BCC) |
| `ect`, `act` | ad:8, ad:9 | FACT that both feed the thermistor curve (§5). INFERENCE that ad8 is ECT and ad9 is ACT: the curve is shared, so the runs cannot tell coolant from air; the split is A9L's layout (ch8 ECT, ch9 ACT) |
| `vpwr` | ad:2 | FACT (byte 0x0329) |
| `vcal`, `tp`, `ego1` | ad:1, ad:7, ad:11 | INFERENCE (A9L layout) |
| `isc`, `evr`, `fp`, `am1`, `am2` | | UNKNOWN. Only LSO bits 6 and 7 toggle on the bench; no BIDI bit, no periodic HSO beyond the injectors and SAW |

## 5. Curves the plant inverts

| Role | Address | Reference pairs (VET1.BIN, FACT) |
|---|---|---|
| `maf.curve` | **0xBE22** (Rf0 + 0x22, at 0x830C), word pairs | [65535, 2983], [20480, 2983], [18842, 2416], [18022, 2163], [17203, 1930], [16384, 1714], [15565, 1515], [14746, 1332], [13926, 1165], [13107, 1013], [12288, 876], [11469, 751], [10650, 637], [9830, 537], [9011, 447], [8602, 406], [8192, 369], [7782, 332], [7373, 298], [6963, 267], [6554, 238], [6144, 211], [5734, 186], [5325, 163], [4915, 142], [4506, 122], [4096, 104], [3072, 67], [2048, 40], [0, 0] |
| `thermistor.curve` | **0xC0E0** (returns to 0x7C08), ECT and ACT | A9L's bytes: [255, -20], [232, -20], [224, -5], [209, 10], [184, 23], [73, 67], [37, 90], [20, 111], [13, 127], [0, 127] |
| `injectors.dead_time` | **0xC892** (inline 0x452A at the call 0x80DF; input 0x0329; × 0x0D06 at 0x80EF) | [255, 16], [208, 16], [192, 22], [176, 27], [160, 36], [144, 48], [128, 66], [120, 82], [112, 104], [96, 133], [0, 133] |

## 6. What the §6.1 `engine` row asks for that VET1 cannot supply as written

- `bp`: no BP input is enabled (FACT). §6.1 requires a `bp` signal for `engine` and for `bench`.
- `selector` with A9L's meaning; `tar`, `ego2`; `isc`, `evr`, `am1`, `am2` (as ANY1).

## 7. Reproduce

```
probe eec-iv/eecanalyzer/VET1/VET1.BIN 3 2500 3 poke=c9fe:02
probe eec-iv/eecanalyzer/VET1/VET1.BIN 3 1500 3 fn=770c fn=777f vary=9:100:300
```
