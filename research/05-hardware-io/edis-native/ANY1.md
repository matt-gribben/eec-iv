# ANY1 group (EDIS-6, SAW on HSO 5): what the engine plant can take from it

**Strategy:** `v3-58665f2f` (8 members: ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1).
**Representative image:** `eecanalyzer/ANY1/ANY1.bin`. Every address below is that image's.
FACT for the other seven only where it says "all 8". Method, tools and labels: [README.md](./README.md).

Base registers at run time (FACT, `probe`, 0.5 s): Rf0 = C000, Rf2 = C2EC, Rf4 = C4C6,
Rf6 = CBEA, Rf8 = CE6C, Rfa = D44C, Rfc = D6FC, Rfe = D710.

## 1. Ignition selection: a selector exists, with predicate "≥ 4"

| Item | Value | Label and evidence |
|---|---|---|
| Selector byte | **0xD712** (`[Rfe+2]`) = 4 in all 8 members | FACT (ROM bytes) |
| Decode | 0x25E3-0x2613: 0 sets R4F.7, 1 sets R4F.6, 2 sets R4F.5, 3 sets none of bits 4-7, any other value sets R4F.4 | FACT (listing) |
| SAW branch | 0x58CC `jb B4,R4F,58d1`; otherwise `sjmp 59c2`, a TFI branch that divides by a PIPsC-indexed period table (0x57E0/0x57E6, 0x59C6-0x59D4) | FACT (listing) |
| Predicate | **SAW when the byte is ≥ 4 (unsigned)**. Poke test at 2500 rpm, 3 PIPs/rev, HSO 5: 00 gives 4001/4001 µs (50 % duty); 01, 02, 03 give 2942 µs high / 5057 low; 04, 05, FF give the SAW (854 µs) | FACT (run, `poke=d712:NN`) |
| Other users of the type | The HSI7 handler 0x44CA branches on R4F.5 (type 2) and R4F.4 (type ≥ 4) | FACT (listing) |
| What types 0-3 drive | Two TFI-like spark outputs of different duty | UNKNOWN (no module identified) |

The emulator's current rule (`engine.rs` `read_calibration`: non-zero selects EDIS) would give
EDIS for types 1-3 too. FACT (code on 5287289).

## 2. PIPs per cycle and cylinders

| Item | Value | Label |
|---|---|---|
| PIPsC byte | **0xD71F** (`[Rfe+0x0F]`) = 6 in all 8 | FACT (ROM bytes) |
| Readers | launch table 0x5934; TFI branch 0x59C6; RPM-constant index 0x6C9A (the `cyl.tsv` site); 23 readers in all | FACT (listing) |
| PIPs per rev | 3 | FACT (PIPsC 6; runs at 3 PIPs/rev give RPM × 4 in Ra6 = 7992 at 2000 rpm) |
| Cylinders | 6 | FACT (PIPsC and RPM table index, `../edis-research/cyl.tsv`) |

## 3. SAW channel and encoding

| Item | Value | Label |
|---|---|---|
| Channel | **HSO 5**; command table entry 0x4762 holds 0x55 (set ch5) and the next entry, 0x476A, holds 0xC5 (clear ch5); loaded at 0x596D `ldw R96,4762` | FACT (listing, ROM bytes, run) |
| Spark word | RAM 0x0358 (`[R74+0xD8]`, R74 = 0x0280), signed, quarter-degrees; stored at 0x58AE, **before** the min/max clamp at 0x58B2-0x58C9, so the SAW can differ from it when the clamp acts | FACT (`watch=58ae`: 0x6B = 26.75° at 2500 rpm with SAW 854 µs) |
| Formula | 0x58DA-0x58E2: µs = 0x604 + (q × 0xF999) >> 8, q in quarter-degrees: 1540 − 25.6 µs per degree | FACT (listing; run) |
| Fixed 10° | Re2.2 set: 0x504 (1284 µs), 0x58D1 | FACT (listing) |
| Clamps | floor 0x104 (260 µs) when Re3.6, else 0x44 (68 µs); ceiling 0x704 (1796 µs); 0x58E6-0x5907. Re3.6 is the bit set at 0x592D when the +0x800 adder is applied, so the 260 µs floor is the multi-spark mode's | FACT (listing) |
| Multi-spark | flag **0xCE96** (`[Rf8+0x2A]`) = 0 in all 8, so never added. When set: Re2.7 makes the SAW exactly 0x800 (the bare 2048 µs code); otherwise +0x800 while Ra6 is below 0xCE92 (= 0x0000) or, once active, 0xCE94 (= 0x7D00, 8000 rpm) | FACT (listing, bytes). CONFLICT: `edis.md` §4 and `ignition-by-strategy.md` give the flag as 0xD476 (Rfa+0x2A); the code reads Rf8+0x2A and Rf8 is 0xCE6C at 0x590B (`watch=590b:f8`). Both bytes are 0. |
| µs to ticks | `ml2w ×0x6AAB` at 0x5944 (2.4 µs ticks) | FACT |
| Launch point | `ml3w` with the PIPsC-indexed table 0x57EC (1/6, 1/4, 1/3 of the PIP period) at 0x5938 | FACT (listing; corpus scan) |
| While cranking | 200 rpm: SAW 1284 µs (the fixed 10°) on every PIP | FACT (run). A9L sends no SAW while cranking; ANY1 does. |

## 4. Pin map for the engine plant

| Signal | Pin | Label and evidence |
|---|---|---|
| `pip` | hsi:0 | FACT (dispatch bit 0 → 0x531C; runs) |
| `idm` | hsi:7 | INFERENCE: handler 0x44CA measures edge times only when R4F.4 (EDIS) is set |
| `bp` | hsi:2 | INFERENCE: period handler at 0x4951-0x4967 has A9L's BP shape (A9L 0x3590); enabled by the base mask 0x85 |
| `vss` | hsi:5 | INFERENCE (weak): rising-edge count and timestamp pairs (0x492B-0x4951), run on HSI bit 5 (FACT, listing); enabled by 0xC2EE = 1. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: handler 0x576B, called on HSI bit 6 at 0x490A (FACT, listing), tests PIPsC = 4, `[Rfe+6]` and the sync bits; off (enable 0xD715 = 0). Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `ki` | hsi:1 | INFERENCE: flag only; off (enable 0xCEC8 = 0) |
| HSI mask | 0xA5 (lines 0, 2, 5, 7) | FACT (run) |
| `saw` | hso:5 | FACT |
| injectors | hso:6, hso:7, two channels for six cylinders, each one pulse per revolution, set together (ch6 then ch7, back to back) | FACT (run: 0.33 sets per PIP at 3 PIPs/rev; set order). Bank fire, three cylinders each: INFERENCE. Which three: UNKNOWN |
| other HSO | ch2 (about 1 ms pulses in bursts) and ch8 (160 Hz, 57-66 % duty) | FACT that they run; function UNKNOWN (ch8 is a candidate for ISC, INFERENCE weak) |
| A/D converted | 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 15; **not 0 (TAR) or 5 (EGO2)** | FACT (run) |
| `maf` | ad:6 | FACT (Vmaf = ad6 × 0x2800 / `[R72+0x8E]`, 0x5D23-0x5D2B; ad6 0x100/0x300 gives 0x4000/0xC000) |
| `ect`, `act` | ad:8, ad:9 | FACT that both feed the thermistor curve (§5). INFERENCE that ad8 is ECT and ad9 is ACT: the curve is shared, so the runs cannot tell coolant from air; the split is A9L's layout (ch8 ECT, ch9 ACT) |
| `vpwr` | ad:2 | FACT (Vbat × 16 byte at 0x0366: 0x6F at 0x100 counts, 0xDF at 0x200) |
| `vcal` | ad:1 | INFERENCE (A9L layout; varying ad1 moves the MAF and Vbat results) |
| `tp`, `ego1` | ad:7, ad:11 | INFERENCE (A9L layout; ad7 moves the load-axis lookups) |
| ad 3, 4, 10, 12, 15 | | UNKNOWN roles (A9L has OCC, SCCS, NDS, EVP on 3, 4, 10, 12) |
| `isc`, `evr`, `fp`, `am1`, `am2` | | UNKNOWN. Bench runs toggle LSO bits 6 and 7 and BIDI bits 0, 3 and 7 only |

## 5. Air metering and the curves the plant inverts

**MAF** (mass air): FACT. The MAF code shape is A9L's.

| Role | Address | Form | Reference pairs (ANY1.bin, FACT) |
|---|---|---|---|
| `maf.curve` | **0xC02A** (Rf0 + 0x2A, set at 0x20A2; searched from the walking pointer `[R76+0xD2]` at 0x5D3C) | word pairs, X = Vmaf (0x5000 = 5.0 V, so 1/4096 V: INFERENCE), Y unit as A9L's (INFERENCE) | [65535, 2840], [20480, 2840], [18842, 2301], [18022, 2060], [17203, 1838], [16384, 1632], [15565, 1443], [14746, 1269], [13926, 1110], [13107, 965], [12288, 867], [11469, 715], [10650, 607], [9830, 511], [9011, 426], [8602, 387], [8192, 351], [7782, 316], [7373, 284], [6963, 262], [6554, 227], [6144, 201], [5734, 177], [5325, 155], [4915, 135], [4506, 116], [3584, 77], [3072, 64], [2048, 38], [0, 38] |
| `thermistor.curve` | **0xC2D8** (byte lookup returning to 0x64B4), shared by ECT and ACT | byte pairs, X = A/D counts / 4 (FACT: ad8 0x100 gives X 0x40), Y signed | [255, -20], [232, -20], [224, -5], [209, 10], [184, 23], [73, 67], [37, 90], [20, 111], [13, 127], [0, 127]: the same bytes as A9L's 0x8DB0 |
| `injectors.dead_time` | **0xCB78** (call 0x6853, inline argument 0x46B2 = Rf4 + 0x6B2; input byte 0x0366) | byte pairs, X = Vbat × 16 (FACT), Y × 0x0D06 → 2.4 µs ticks at 0x6863, i.e. 31.25 µs per count (FACT, arithmetic) | [255, 21], [224, 21], [208, 24], [192, 29], [176, 35], [160, 42], [128, 70], [120, 82], [112, 157], [96, 181], [0, 181] |

Role of 0xCB78 as the injector's dead time: INFERENCE (A9L's injector offset has the same input,
the same scale constant and the same shape). Each list has X falling strictly, as §6.1 needs.

## 6. What the §6.1 `engine` row asks for that ANY1 cannot supply as written

- A `selector` with A9L's meaning: the byte exists but non-zero is the wrong test (§1).
- Signals `tar` and `ego2`: ad0 and ad5 are not converted (FACT). §6.1 requires all twelve A/D
  names, and `[plant.inputs] tar_counts` with them.
- Signal `spout`: the reference calibration's output is a SAW. The draft names the pin `saw` with
  alias `spout`, because types 0-3 put a TFI-like output on the same pin (FACT, §1); what that
  output drives, and whether a TFI decode reads it as SPOUT, is UNKNOWN.
- `isc`, `evr`, `am1`, `am2`: not traced (UNKNOWN). §6.1 needs them on `lso` and `bidi` pins.
- Injector mapping: two channels, each (INFERENCE) driving three cylinders and firing once per revolution (FACT).
  The plant takes one injector per signal and one pulse per cycle (`engine.rs` fuel step), so it
  would under-fuel by the bank-fire factor. `[plant]` has no key for it.
- `bench` and `dashboard` prerequisites (readings RAM, OCC/FPM bench model): not traced, except
  RPM × 4 in Ra6 and the spark word at 0x0358.

## 7. Reproduce

```
probe eec-iv/eecanalyzer/ANY1/ANY1.bin 3 2500 3 poke=d712:01        # selector test
probe eec-iv/eecanalyzer/ANY1/ANY1.bin 3 2500 2 watch=590b:f8 watch=58ae:74 watch=58ae:54
probe eec-iv/eecanalyzer/ANY1/ANY1.bin 3 1500 3 fn=61db fn=6251 vary=8:100:300
fdump eec-iv/eecanalyzer/ANY1/ANY1.bin c02a w ; fdump ... c2d8 sb ; fdump ... cb78 b
```
