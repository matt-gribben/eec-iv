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
| Spark word | RAM **0x0258** (`[R74+0xD8]`, R74 = 0x0280; `c3,74,d8,54` is short-indexed, so 0xD8 is −0x28), signed, quarter-degrees; stored at 0x58AE, **before** the min/max clamp at 0x58B2-0x58C9, so the SAW can differ from it when the clamp acts | FACT (run `spark_word`: 0x0258 = 0x6B = 26.75° at 2500 rpm with SAW 854 µs; 0x0358 reads −5632). CONFLICT corrected 2026-11-21: this row first gave 0x0358, adding the offset unsigned (§8.10) |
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
| `bp` | hsi:2 | FACT that the handler 0x4951-0x4967 stores the edge-to-edge period at 0x012C (run `bp_159`/`bp_120`: 1311 and 1736 ticks). FACT that ANY1.bin does not use it: `[0xC2FA]` = 0 in all 8 images selects the inferred barometer at 0x6975 (§8.4) |
| `vss` | hsi:5 | INFERENCE (weak): rising-edge count and timestamp pairs (0x492B-0x4951), run on HSI bit 5 (FACT, listing); enabled by 0xC2EE = 1. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: handler 0x576B, called on HSI bit 6 at 0x490A (FACT, listing), tests PIPsC = 4, `[Rfe+6]` and the sync bits; off (enable 0xD715 = 0). Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `ki` | hsi:1 | INFERENCE: flag only; off (enable 0xCEC8 = 0) |
| HSI mask | 0xA5 (lines 0, 2, 5, 7) | FACT (run) |
| `saw` | hso:5 | FACT |
| injectors | hso:6, hso:7, two channels for six cylinders, each one pulse per revolution, set together (ch6 then ch7, back to back) | FACT (run: 0.33 sets per PIP at 3 PIPs/rev; set order). Bank fire, three cylinders each: INFERENCE. Which three: UNKNOWN |
| other HSO | ch2 is the data output link (DOL), ch8 the idle-air (ISC) duty at 160 Hz, ch9 a copy of STO, ch10 the 1 ms software timer; ch1 is the torque-converter clutch on the four automatic members | FACT (§8.3) |
| A/D converted | 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12; **not 0, 5, 13, 14 or 15** | FACT (listing: the scan table 0x4724 lists 1, 2, 3, 4, 7, 8, 9, 10, 11, 12; channel 6 is converted at 0x3892, 0x497C and 0x531C; no other write to the A/D command). The 15 first reported here was a probe artefact (§8.10) |
| `maf` | ad:6 | FACT (Vmaf = ad6 × 0x2800 / `[R72+0x8E]`, 0x5D23-0x5D2B; ad6 0x100/0x300 gives 0x4000/0xC000) |
| `ect`, `act` | ad:8, ad:9 | FACT (§8.2): Rab follows ad8 and Rac follows ad9; cranking fuel follows ad8 alone; KOEO codes 117/118 test ad8 and 112/113 test ad9 |
| `vpwr` | ad:2 | FACT (Vbat × 16 byte at 0x0366: 0x6F at 0x100 counts, 0xDF at 0x200) |
| `vcal` | ad:1 | INFERENCE (A9L layout; varying ad1 moves the MAF and Vbat results) |
| `tp`, `ego1` | ad:7, ad:11 | INFERENCE (A9L layout; ad7 moves the load-axis lookups) |
| ad 3, 4, 10, 12, 15 | | UNKNOWN roles (A9L has OCC, SCCS, NDS, EVP on 3, 4, 10, 12) |
| `isc`, `evr`, `fp`, `am1`, `am2` | hso:8, lso:2, lso:7, lso:0, bidi:6 (port 0x092F.4) | FACT for the code; role names INFERENCE (§8.3) |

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
  RPM × 4 in Ra6 and the spark word at 0x0258.

Section 8 closes these points; the draft ledger was `ledger-draft.toml`, whose entries are all in
[`../../09-calibrations/58665f2f/ledger.toml`](../../09-calibrations/58665f2f/ledger.toml) since
EDIS E4 S10.

## 7. Reproduce

```
probe eec-iv/eecanalyzer/ANY1/ANY1.bin 3 2500 3 poke=d712:01        # selector test
probe eec-iv/eecanalyzer/ANY1/ANY1.bin 3 2500 2 watch=590b:f8        # (watch=58ae:74 printed R74, not the spark word)
probe eec-iv/eecanalyzer/ANY1/ANY1.bin 3 1500 3 fn=61db fn=6251 vary=8:100:300
fdump eec-iv/eecanalyzer/ANY1/ANY1.bin c02a w ; fdump ... c2d8 sb ; fdump ... cb78 b
```

## 8. Gaps closed for E4 (branch `any1-e4`, 2026-11-21)

The owner chose ANY1 as the first strategy to get a full engine profile in E4. This section closes
what §4 and §6 left open. Method: the walked listing, an alignment of it against the annotated
A9L listing (`tools/align.py`: 2831 of 9826 ANY1 instructions fall in runs of six or more that
have A9L's instruction shapes, which carries A9L's names to ANY1's RAM and routines), and
headless runs with `tools/any1run.rs`. Every run named below is regenerated by
`tools/any1_runs.sh BIN OUT`; the log name is the run name. Short-indexed operands are
sign-extended: `[R72+98]` is 0x0180 − 0x68 = 0x0118 (FACT, CPU rule; §8.8 has the error this
caused before).

RAM base registers (FACT, listing 0x2167-0x217B): R72 = 0x0180, R74 = 0x0280, R76 = 0x0380,
R78 = 0x0480, R7A = 0x0580, R7C = 0x0780.

### 8.1 Members

| Item | Value | Label |
|---|---|---|
| Code | the eight walked listings are identical (9826 instructions); the images differ only at 0x2004-0x200B (header words) and from 0xC016 up (calibration) | FACT (`cmp` of the listings; byte compare) |
| Transmission switch 0xD71E | 0 in ANY1, GUM0, HAG0, NAP2; **2** in KIP0, LAG0, M3Y, RAT1 | FACT (bytes). The value 2 enables the converter-clutch and 3-4 shift outputs and their KOEO tests (§8.5) |
| MAF curve 0xC02A-0xC0A9 | ANY1 = GUM0 = HAG0 = NAP2; LAG0 = M3Y = RAT1; KIP0 its own | FACT (bytes) |
| 0xCBED (port 0x0930 bit 4 input enable) | 1 on the four automatic members, 0 on the others | FACT (bytes) |
| Same in all 8 | 0xD712 = 4 (SAW), 0xD71F = 6 (PIPsC), 0xD715 = 0 (CID off), 0xC2EE = 1 (VSS on), 0xCEC8 = 0 (knock off), 0xC2FA = 0 (BP sensor off), 0xD720 = 2 (two HEGOs), 0xD72F = 0 (no thermactor test), 0xCCA9 = 0, 0xCCAE = 0 (no fan tests), 0xCC28 = 1 (purge test), 0xCE96 = 0 (no multi-spark) | FACT (bytes) |

So ANY1.bin is one of the four members with no electronic gearbox control. INFERENCE: those four
are the manual-gearbox calibrations and the other four the A4LD ones (the outputs below are the
A4LD's converter clutch and 3-4 shift solenoid; the catalogue does not say which catch code is
which gearbox).

### 8.2 A/D channels

The background scan table at 0x4724 lists channel and result address (FACT, bytes): 1 → 0x010E,
2 → 0x010A, 3 → 0x010C, 4 → 0x011A, 7 → 0x011E, 8 → 0x0110, 9 → 0x0112, 10 → 0x0116,
11 → 0x0118, 12 → 0x0114. Channel 6 is converted alone at 0x3892 (KOEO), 0x497C and 0x531C
(PIP) into 0x0120. Results are left-justified (counts × 64).

| Ch | Role | Evidence | Label |
|---|---|---|---|
| 0 | none | not in the table; no other conversion | FACT |
| 1 | VCAL | Vmaf = MAF × 0x2800 / [0x010E] at 0x5D23-0x5D2B; the battery scale divides by it at 0x6803 | FACT (use); the name is A9L's (aligned at 0x6803 with A9L 0x3C07) |
| 2 | VPWR | Vbat × 16 at 0x0366 follows it (§4); KOEO 513 when below [0xD74A] = 400 counts (0x3964) | FACT |
| 3 | OCC | the KOEO output-circuit check reads the change of [0x010C] while it toggles each output (0x3B1F-0x3B36; §9.4) | FACT |
| 4 | **EGO2** | [0x011A] is compared with 0xD5C0 (855 counts) and sets Rea.6 at 0x675C-0x6777, the second copy of the EGO1 code; [0xD720] = 2 HEGOs | FACT |
| 5 | none | not converted | FACT |
| 6 | MAF | §5 | FACT |
| 7 | TP | KOEO 122 below [0xD772] = 80 counts, 123 above [0xD770] = 990 counts (0x38BF-0x38D5) | FACT (codes per `research/06-diagnostics/tables.md`) |
| 8 | **ECT** | Rab (signed, 2 °F) follows ad8 (runs `ectact_swap_a/b`); cranking fuel follows ad8 alone: 129.6 ms cold (0x300) against 31.3 ms hot (0x100), whatever ad9 is (runs `crank_pw_*`); KOEO 117 below [0xD778] = 40 counts and 118 above [0xD77A] = 935 counts (0x384E-0x3864) | FACT |
| 9 | **ACT** | Rac follows ad9; KOEO 112 below [0xD76A] = 40 counts, 113 above [0xD76C] = 935 counts (0x38DF-0x38F5) | FACT |
| 10 | NDS | KOEO 522 ("not in park or neutral") with 512 counts, none with 256 (runs `koeo_ad10_200`, `koeo_pass`); read at 0x66E3, A9L's Dndsup code | FACT |
| 11 | EGO1 | [0x0118] against 0xD5C0 sets Rea.7 (0x6739-0x6757) | FACT |
| 12 | EVP | the KOEO EGR check tests [0x0114] with code pair 328/334 or with 335 (0x38FF-0x3914). The choice is [0xD4B2] (A9L's Egr_type, Set_EGRFlags 0x25CB-0x25E0): 2 sets Rdc.6 (A9L's Vegrbp), which skips the check; 1 sets Re6.6 (Pfehp_flg), the 335 set; 0 the 328/334 set. [0xD4B2] = 2 in all 8 members, and the same byte keeps R98.4 clear at 0x828F-0x82A6, which holds the EGR quantity 0x0228 at 0 (0x82B6): **EGR is calibrated off in all 8** | FACT (listing, bytes; runs `koeo_egrtype_02`: Rdc = 0x40, no EGR code; `koeo_egrtype_00_evp300`: 334; `koeo_egrtype_01`: 335, Re6 = 0x40, both in the fast block, which `sto.rs` prints as 343 and 353, §9.4; `egr_run`: 0x0228 = 0 and LSO 2 still at 2500 rpm part throttle). The poke runs also post 511, the ROM checksum, as any poked image does. The pin's name EVP is INFERENCE from the codes |
| 13-15 | none | not converted | FACT |

The earlier INFERENCE "ad8 ECT, ad9 ACT from A9L's layout" is now FACT from coolant-only
consumers. Note that the raw slots are not A9L's: A9L puts ECT at 0x0112 and ACT at 0x0114
(A9L scan table 0x225F), ANY1 puts ECT at 0x0110 and ACT at 0x0112.

### 8.3 Outputs

LSO (SFR 0x02) is written from R46 and BIDI (SFR 0x03) from R47 at 0x4BA5-0x4BB8, as on A9L, with
two differences (FACT, listing): ANY1 masks R47 with 0xEB before writing BIDI and port 0x092F (bits
2 and 4 never leave), and it sets R47 bits 0 and 3 on every pass (`orb R47,9` at 0x4BA2). Port
0x092F receives (R47 & 0xEB) >> 2. Only BIDI bits 0 and 1 are pins (8061 SM, `periph.rs`); R47
bits 3, 6 and 7 reach the outside through 0x092F bits 1, 4 and 5. The write sites of every R46
and R47 bit are listed in the run-free check `grep -E '(orb|an2b|xrw|orw|an2w|clrw) +R4[67]'` on
the listing; the roles:

| Pin | Image bit | What drives it | Role | Label |
|---|---|---|---|---|
| lso:0 | R46.0 | thermactor air logic 0x9C4F-0x9CFC, the shape of A9L's (A9L Sbs1, aligned 0x9C5B ↔ A9L 0x6210); OCC code 564 when [0xCCA9] = 1 (0x3A7B-0x3A93) | AM1 (air bypass), or the fan relay when 0xCCA9 = 1 | FACT (code); INFERENCE (names, A9L's and the code meanings). [0xD72F] = 0: no thermactor test on any member |
| lso:1, lso:3, lso:5 | R46.1, .3, .5 | no write site | not driven | FACT. A9L's DOL, ISC and STO moved to HSO 2, HSO 8 and R47.7 |
| lso:2 | R46.2 | duty from the EGR loop 0x49A3-0x49D9; OCC 558 (0x3A61). EGR is calibrated off in all 8 (§8.2 row 12), so the pin switches only in the KOEO output test (run `egr_run`: still at 2500 rpm part throttle) | EVR | FACT (code); INFERENCE (name from code 558) |
| lso:4 | R46.4 | 0x9B40-0x9B98 (RPM, timers, flags Rcb); OCC 566 only when [0xD71E] = 2 (0x3AB5) | 3-4 shift solenoid on the four automatic members | FACT (code); INFERENCE (name from code 566) |
| lso:6 | R46.6 | 0x9EDD-0x9F3E: set at WOT (Rd0.7) while [0x036A] < [0xCC98], and under other flags; the port bit is also toggled directly as the watchdog (`xorb R2,40` at 0x43ED, 0x43F5, 0x4C84, 0x4C8C) | WOT A/C cut-out | FACT (code); INFERENCE (name: A9L's LSO 6 is ACC/WD) |
| lso:7 | R46.7 | on while Tslpip (0x0146) < 0x0400 (1/1024 s) at 0x827A-0x828E; forced on in the KOEO pump test (0x39EB); OCC 556 | fuel-pump relay | FACT (code; run `keyon_outputs`: on 0-1.005 s; run `start_outputs`: on again 1.053 s, 53 ms after PIP starts) |
| bidi:0 | R47.0 | set on every pass | held on | FACT |
| bidi:1 | R47.1 | on-time [0x0128] and period [0x0129] at 0x4B78-0x4B90 (set at 0x9E15/0x9E20, A9L's Purg_on_time and Purge_period); OCC 565 through [0x0128] = 0x80 (0x3A3D) | canister purge | FACT |
| port_out:0x092F.1 | R47.3 | set on every pass | held on | FACT |
| port_out:0x092F.4 | R47.6 | thermactor logic (A9L Iac, aligned 0x9C58 ↔ A9L 0x620D); OCC 553 when [0xD72F] = 1, 563 when [0xCCAE] = 1 | AM2 (air diverter), or the high fan when 0xCCAE = 1 | FACT (code); INFERENCE (names) |
| port_out:0x092F.5 and hso:9 | R47.7 | the STO/MIL bit; 0x4AC3-0x4AD1 loads HSO command 0x19 or 0x09 from it on every 1 ms pass | STO / MIL | FACT (code; run `koeo_sto_hso9`: HSO 9 carries the seven 5.03 ms cells of 111-10-111). Which of the two sinks is the module's STO pin and which drives the lamp is harness, INFERENCE (§9.2) |
| hso:1 | (Rcb.3) | 0x4B56-0x4B6F: command 0x11 or 0x01; OCC 629 through a direct HSO test of channel 1 when [0xD71E] = 2 (cmpb with [0xD71E] at 0x3A70, in the OCC script the walked listing does not reach) | torque-converter clutch, automatic members only | FACT (code; run `hso_loaders_lag0` loads ch1 on LAG0, `hso_loaders_any1` never does on ANY1); INFERENCE (name from 629) |
| hso:2 | (Re4.4) | 0x4AE8-0x4AF6, the DOL toggle that A9L has on LSO 1 (aligned 0x4ADF ↔ A9L 0x3437 `Dol ^= 1`) | data output link | FACT |
| hso:4 | | entries 0x4752/0x475A (commands 0x54/0xC4), scheduled at 0xA7AB, A9L's knock-sensor charging pulse (aligned 0xA7BC ↔ A9L Kts_pending); gated by [0xCEC8] = 0 | knock-sensor pulse, off on all 8 | FACT |
| hso:5 | | §3 | SAW | FACT |
| hso:6, hso:7 | | §8.6 | injectors, one per bank | FACT |
| hso:8 | (Rb2) | 160 Hz (period 0xA2C ticks = 6250 µs), high time = Rb2 × 0x1458 / 65536 at 0x9790; Rb2 is A9L's Iscdty (same code: `cmpw Rb2,7d70` 0x95B5 ↔ A9L 0x5D52; crank duty 0x90FF ↔ 0x58FB; default [0xCCBC] 0x910D ↔ 0x590E); 0x8000 = 100 % | idle-air (ISC) duty | FACT |
| hso:9 | | STO copy (above) | | FACT |
| hso:10 | | `ldb Rd,2a` (0x4B9F, 0x2162, 0x4A21): the 1 ms software interrupt, as A9L | timer | FACT |

ISC transfer: the duty is fn 0xCCFC of the desired air [0x034A], times fn 0xCD2C of load / 256
(or [0xD85A]), times [0xC58E] / 32768, plus [0xC590], clamped at 0x8000 (0x96C4-0x970A). 0xCCFC
has A9L's 0x9256 shape: 32768 (100 %) above X = 9074, zero at X = 0 (FACT, bytes; the X unit
1/4096 lb/min is A9L's, INFERENCE).

### 8.4 HSI lines and input ports

| Line | Role | Evidence | Label |
|---|---|---|---|
| hsi:0 | PIP | §4 | FACT |
| hsi:1 | KI | mask bit 1 only when [0xCEC8] ≠ 0 (0x2197); 0 in all 8 | FACT: off |
| hsi:2 | BP sensor input, unused | the handler stores the edge-to-edge period at 0x012C (1311 ticks at 159 Hz, 1736 at 120 Hz: runs `bp_159`, `bp_120`). 0x6975 tests [0xC2FA]: non-zero converts that period (fn 0xC1DC) into Bp; zero (all 8) infers Bp at 0x6981-0x69D5 from load at wide-open throttle (RPM, TP and ECT windows from 0xC2FC-0xC30A). Bp is the KAM byte 0x070F (A9L's Bp, 3 aligned reads), reset to [0xCCC4] = 224 on a KAM fault (0x4807) | FACT |
| hsi:3 | STI | not in the mask; the level sample Rb is XORed with 0x08 at 0x4C50 (grounded = 1), debounced into Rc6.3, and Re7.1 = Rc6.3 or R49.3 (0x67F1-0x67FA) | FACT |
| hsi:4 | A/C request | KOEO sends 539 ("A/C on") with HSI4 high and not with it low (runs `koeo_ac_on`, `koeo_pass`) | FACT (behaviour); name from code 539 |
| hsi:5 | VSS | 0x0288 is proportional to the frequency: 4608, 9215, 18433 at 20, 40, 80 Hz (runs `vss_*`); handler 0x492B | FACT |
| hsi:6 | CID | handler 0x576B; [0xD715] = 0 keeps it out of the mask | FACT: off |
| hsi:7 | IDM | handler 0x44CA, only with R4F.4 (type ≥ 4). It measures each pulse and compares it (tolerance [0xD7D2] = 53 ticks, 127 µs) with the table 0xD7BE: 511 µs (normal firing, 0x452F: a match goes straight to the common exit 0x4698, which only counts down the timers 0x01AE-0x01B3), then six diagnostic widths 1536, 511, 768, 511, 511, 1025 µs (index R5a 0-5, 0x4535-0x4540), then 130 µs (0xD7CC: sets R2B.0, 0x4547-0x4551). A diagnostic match goes to 0x45C5, which tests the gate byte [0xD7DA + index] and, when it is 0, goes to the same exit 0x4698 (0x45C9-0x45D2). The gate bytes 0xD7DA-0xD7DF are 0 in all 8 members, so **every diagnostic width is calibrated off**. Beyond the gate: 1536 µs (index 0) and 1025 µs (index 5) set CM bits 46 and 51 through the byte table 0x4646 (codes 227 and 233 in the 0x231A table), counting by [0xD963] / [0xD968] (0 in all 8) up to [0xD918] / [0xD91D] (255) (0x464B-0x4690); 768 µs (index 2) counts per cylinder at 0x047C + cylinder, the cylinder from Rd1 / 16 and PIPsC (0x45F1-0x4640). Indices 1, 3 and 4 (511 µs) can never match, because the normal-firing entry is tested first | FACT (listing, bytes of all 8). That 511 µs is the per-firing pulse agrees with `../edis.md` §7 (512 µs). What the module means by 1536, 768 and 1025 µs, and what codes 227 and 233 stand for, stay UNKNOWN (module side; `tables.md` has neither code) |
| port_in:0x0930.1 | octane adjust | KOEO 341 with the bit set (run `koeo_port930_02`) | FACT (behaviour); name from code 341 |
| port_in:0x0930.3 | fuel-pump monitor | debounced into Rc7.5; KOEO 543 when it stays low with the pump on, 542 when it stays high with the pump off (0x39EB-0x3A04) | FACT |
| port_in:0x0930.4 | brake on/off | Rea.1 = Rc7.6 when [0xCBED] ≠ 0 (0x67E2-0x67EE), A9L's Biflg code; set only on the automatic members | FACT (code); INFERENCE (name) |
| BIDI pin 0 input | power-steering pressure switch | R27.4 = Rc7.0 (0x672D-0x6733), A9L's Powsfg code | FACT (code); INFERENCE (name) |

Since BP is inferred on all 8 images, `bp` is not a line the plant has to drive; the KOEO pass
does not need it either (run `koeo_bp_wave` gives the same 111 as `koeo_pass`).

### 8.5 Gearbox

FACT: with [0xD71E] = 2 the strategy drives the converter clutch on HSO 1 and the 3-4 shift
solenoid on LSO 4, and KOEO tests them (629 and 566); with 0 it does neither. ANY1, GUM0, HAG0 and
NAP2 have 0, KIP0, LAG0, M3Y and RAT1 have 2 (§8.1). No shift-solenoid 1 or 2 output and no EPC
output exist in the code (FACT: no other HSO/LSO/BIDI write site; the CM code table has no 6xx
code). INFERENCE: the A4LD's 1-2-3 shifts are hydraulic, which is why only 3-4 and the clutch
are electronic.

### 8.6 Injectors

| Item | Value | Label |
|---|---|---|
| Channels | hso:6 and hso:7, one HSO entry each (0x4772, 0x478A) | FACT |
| Running | each fires once per revolution, ch6 then ch7 back to back (runs `pw_*`: 25 sets per second at 1500 rpm) | FACT |
| Cranking | both together once per engine cycle, every 6 PIPs (run `crank_200`: every 0.60 s at 200 rpm), 24.9 ms at ECT 0x8C counts | FACT |
| Pulse width | (2 × [0x035C] + [0x030E]) × 2.4 µs for ch6, [0x035E] for ch7; [0x030E] is A9L's Pwoff (aligned 0x6867 ↔ A9L 0x3C6C). Steady state with STI open: 3192-3206 µs at 1500 rpm ((2 × 522 + 286) × 2.4 = 3192.0 at the 9 s sample), 2098 at 2500 ((2 × 294 + 286) × 2.4 = 2097.6), 1853 at 3000 ((2 × 243 + 286) × 2.4 = 1852.8) (runs `pw_1500/2500/3000`; §8.8) | FACT |
| Per-bank fuel | 0x035C/0x035E are written per bank from [R52 + 0x35C] (0x5DF7); lambda per bank at 0x0360/0x0362 (A9L's Lambse1/Lambse2, 6 and 4 aligned sites) | FACT |
| Bank and EGO | two HEGOs (ad11, ad4) and two injector channels with per-bank fuel and lambda | FACT (run `ego_pairing`): ch6 is the bank of EGO1 and ch7 the bank of EGO2. At 31.5 s EGO1 is held at 0x380 and EGO2 at 0x040; Lambse1 0x0360 falls to 22938 and 0x035C (HSO 6, entry 0x4772) rises to 312, Lambse2 0x0362 rises to 42598 and 0x035E (HSO 7, entry 0x478A) falls to 166. Three cylinders per channel is INFERENCE (a V6, two channels). The draft gives `injector_banks = [0, 1]`, not the edis-native draft's `[0, 0]` |
| Injection timing | start = PIP edge time + PIP period × [0x0272] / 8192 (0x5F5B-0x5F6B, A9L's Ibeta code) | FACT (code) |

### 8.7 Cranking and loss of spark

- Cranking flag Re2.7 and underspeed Re2.2 (A9L Cranking and Undsp, 11 aligned sites; run
  `crank_200`: Re2 = 0x84 at 200 rpm). FACT.
- The SAW is the fixed 1284 µs (10°) on every PIP while cranking (Re2.2, 0x58D1). FACT.
- ISC duty while cranking is 99 % (HSO 8 high 6199 of 6250 µs at 200 rpm). FACT (run `crank_200`).
- Loss of spark is the EDIS module's behaviour (10° on its own timing when the SAW is missing,
  `../edis.md`); the ROM has no LOS branch of its own. What the ROM does see is IDM: a missing
  normal 511 µs pulse feeds its IDM fault logic (0x44CA onward). FACT for the code paths named;
  the continuous codes are in the CM table (§9.3).

### 8.8 Corrections (this pass)

- Spark word 0x0258, not 0x0358 (§3 row corrected). The README's spark-word addresses for ANTI,
  VET1, CZAW0 and DZA1 were computed the same way and were wrong too: every store is
  short-indexed, so ANTI's is 0x0238 (`stw R50,[R6c+b8]` at 0x6660), VET1's 0x023C
  (`[R6c+bc]` at 0x65EB), CZAW0's 0x0554 in T4J1 and W4D2 (`[R7a+d4]` at 0x6798) and DZA1's
  0x0468 (`[R78+e8]` at 0x5F4D). FACT: listings, and runs `sparkword_*`, where `wr=` shows that
  store PC writing the corrected address and never the old one (which only the reset RAM test
  touches, except in DZA1, where 0x0568 is another variable written at 0x909F).
  The README, the four strategy notes and `ignition-edis.md` (h) are corrected.
- A/D channel 15 is not converted; the probe's count read the A/D result register after the
  write and took its low nibble as a channel.
- HSO 8 is the ISC duty and HSO 2 the DOL (previously UNKNOWN).
- EGO2 is ad4 (previously "ad5 not converted, so one EGO"); the draft's `injector_banks = [0, 0]`
  reasoning no longer holds.
- BP is inferred on all 8 images; `bp` leaves `driven_hsi`.
- `cid` and `ki`: FACT off (calibration bytes), no longer INFERENCE.
- The first version of `tools/any1_runs.sh` ran the engine-running runs (`crank_200`, `vss_*`,
  `bp_*`, `hso_loaders_lag0`, `pw_*`) with STI grounded (`hsi=e7`), which puts the strategy in
  KOER self-test (R2A = 0x34, §9.4). They now run with STI open and HSI4 low (`hsi=ef`). The VSS,
  BP, crank and loader results are unchanged; the steady-state pulse widths moved (2179 µs became
  2098 at 2500 rpm, 1930 became 1853 at 3000) and §8.6 has the new ones. The formula
  (2 × [0x035C] + [0x030E]) × 2.4 µs holds in both.

## 9. Everything else GUFB's ledger has (branch `any1-e4`)

Same method and run script as §8. The values are in the ledger,
`research/09-calibrations/58665f2f/ledger.toml` (§10). Code meanings are quoted from
`research/06-diagnostics/tables.md` §9.

### 9.1 Key cycle and KAM

| Item | Value | Label |
|---|---|---|
| RAM cleared at reset | 0x0024-0x06FF (loop 0x2039-0x2046, A9L's aligned 0x2046) | FACT |
| KAM | 0x0700-0x07FF: Bp 0x070F, the CM code bits 0x0724-0x072D, the adaptive cells | FACT |
| Key cycle | with 0x0700-0x07FF kept over a reset, KOEO no longer reports 512 (KAM test / power interrupt); without it, it does (runs `koeo_pass` with `kam=5` against `koeo_default`) | FACT |
| Bp after a KAM fault | [0xCCC4] = 224 (0x4807) | FACT |

### 9.2 Dashboard readings

| Role (GUFB name) | ANY1 | Evidence | Label |
|---|---|---|---|
| rpm | Ra6, word × 0.25 | 7992 at 2000 rpm; 31 aligned sites | FACT |
| cranking, underspeed | Re2.7, Re2.2 | §8.7 | FACT |
| synced | R2E.6 | set only at 0x5628 (signature PIP) and 0x57D2 (CID); stays 0 on a 50 % EDIS PIP with CID off | FACT. It never reads "synced" on ANY1 |
| fuel_in_sync | none | R2E.7 has no setter in the walked code | FACT |
| ect, act | Rab, Rac, signed × 2 °F | §8.2 | FACT (units INFERENCE, A9L's) |
| vbat | 0x0366 / 16 | §8.2 | FACT |
| bp | 0x070F × 0.125 inHg | A9L's Bp (3 aligned reads) | FACT (unit INFERENCE) |
| maf | 0x0338 × 0.3168 kg/h | stored at 0x5D85 from fn 0xC02A | FACT (unit INFERENCE) |
| spark | 0x0258, signed × 0.25 ° | §3 | FACT |
| fuel pulse width | (2 × 0x035C + 0x030E) × 2.4 µs (bank 1); 0x035E for bank 2 | §8.6 | FACT |
| lambse1, lambse2 | 0x0360, 0x0362 / 32768 | §8.6 | FACT |
| load | 0x0344 / 32768 | A9L's Load (0x6E5B store) | FACT (scale INFERENCE) |
| lugtmr | 0x0153 | the spark blend weight (§9.6) | FACT |
| closed_loop | R98.2 is the **open**-loop flag: cleared at 0x7323, set at 0x7386 when any condition fails | run `closed_loop`: R98 = 0x05 to 20 s, 0x01 from 22.5 s | FACT. GUFB's role is the inverse |

The STO bit R47.7 reaches both HSO 9 and port 0x092F bit 5 (§8.3). Which one is the module's STO
pin and which drives the lamp is harness: INFERENCE that HSO 9 is STO (it carries the 5 ms cells
the STI/STO tools read) and 0x092F.5 the lamp.

### 9.3 Continuous memory and the code list

- **CM table** at 0x231A: 75 BCD words, one per KAM bit, read at 0x268D as `[R30 + 0x231A]`
  with R30 = bit number × 2; bits are set at 0x36EA-0x36FF into 0x0724 + n/8 (FACT). The 75 codes,
  in table order: 112 113 117 118 121 122 123 124 125 126 139 144 157 158 171 172 173 174 175 176
  177 178 179 181 182 183 184 185 186 187 188 189 191 192 194 195 211 212 214 215 216 217 218 222
  223 224 227 228 229 231 232 233 234 235 236 237 238 239 241 243 326 327 328 332 334 336 337 338
  339 452 528 536 542 543 556 (FACT, bytes; same in all 8 images, `tools/check_drafts.py`).
- **KOEO codes** are inline BCD after calls to 0x3C02, 0x396E, 0x3C16 and 0x3FFD: 117/118, 112/113,
  122/123, 126, 129, 136/137, 157/158/159, 167, 172/173, 213, 218, 222-226, 311-314, 327, 328,
  332, 334, 335, 337, 341, 411, 412, 513, 519, 521, 522, 536, 538, 539, 542, 543, 576, 577, 998
  (FACT, listing).
- **Output-circuit check** (the script from 0x3A1B, reached through inline-argument calls, so
  the walker does not list it): 553 on R47.6 when [0xD72F] = 1, 565 purge, 556 pump (R46.7), 558
  EVR (R46.2), 629 HSO 1 and 566 R46.4 when [0xD71E] = 2, 564 R46.0 when [0xCCA9] = 1. The OCC
  change limits are [0xD8E0] = 2304 (36 counts), [0xD8E4] = 1600 (25) and [0xD8DE] = 0 (FACT).

### 9.4 Self-test: STO, KOEO bench, KOER

- **STI** grounded: HSI 3 low; VIP_flags R2A (A9L's, aligned 0x21DA, 0x23C7, 0x23DE) gets b6
  No_start (KOEO) with the engine stopped and b5 Self_test (KOER) running (FACT, run `koer`:
  R2A = 0x34).
- **Fast block order.** Each code's fast block sends its digits in the order second, third,
  first: the emulator's STO decoder (`sto.rs`) prints the fast block of 159 as 591, of 556 as
  565 and of 565 as 655 (FACT, every KOEO run: the slow codes and the inline BCD agree with the
  reordered digits). The ROM does this, not the decoder (FACT, listing): the digit sender 0x250C
  sends the BCD word R32 a nibble at a time from its high byte R33 (`incb R33` / `djnz` pulse
  loop at 0x251D-0x2525, `shlw R32,4` at 0x2530, three digits). In fast mode (Rd8.0, A9L's
  High_speed) it first moves the hundreds digit to the end: 0x250F-0x251A
  (`R1a = R33; R33 = 0; shlw R32,4; orb R32,R1a`) turns 0x0159 into 0x0591. Slow mode skips
  that and sends 1, 5, 9. A9L has no such step (two-digit codes; it aligns from 0x251D on).
  A decoder that reads ANY1's fast block must undo the rotation (§10, emulator change 6).
- **KOEO bench that passes** (111, separator, 111; run `koeo_pass`), each item with the run that
  fails without it:

| Item | Without it | Label |
|---|---|---|
| STI grounded (HSI 3 low) | no self-test | FACT |
| HSI 4 (A/C) low | 539 (`koeo_ac_on`) | FACT |
| MAF (ad6) below 20 counts ([0xD874] = 1280 at 0x389F, R7E = 0xD80F) | 159 (`koeo_maf_7b`) | FACT |
| TP (ad7) 176 counts (0xB0) | 121 at 512 (`koeo_default`; missing from this list until EDIS E4 S4, whose bench without it still sent 121) | FACT |
| NDS (ad10) 256 counts | 522 at 512 (`koeo_ad10_200`) | FACT |
| OCC on ad3: 256 counts plus 48 per output on among LSO 7, LSO 2 and BIDI 1 | 565 and 556 (`koeo_no_occ`) | FACT that the check needs it; the model is INFERENCE |
| FPM (port 0x0930 bit 3) follows LSO 7 | 543 (`koeo_no_fpm`) | FACT; the mirror is INFERENCE |
| IDM: pulses whose high time is inside 130 ± 127 µs ([0xD7CC] = 54, [0xD7D2] = 53 ticks; 2 kHz square wave) | 226 (`koeo_no_idm`; a 1 kHz wave fails too, `koeo_idm_1k`) | FACT |
| KAM kept over a key cycle | 512 (`koeo_default`) | FACT |
| port 0x0930 bit 1 (octane) clear | 341 (`koeo_port930_02`) | FACT |
| BP wave on HSI 2 | not needed (`koeo_bp_wave` = `koeo_pass`) | FACT |

  Every other A/D channel passes at 512 counts with VCAL 512. With no bench at all
  (`koeo_default`, STI grounded only): 159, 121, 522, 539, 226, 565, 556, separator, CM 512.
  The 60 s run's slow decode stops at "535" because the run ends inside the fourth code; run
  `koeo_default_long` (330 s) has the whole slow output: the seven codes twice, separator, 512
  twice (9-250 s) (FACT).
- **KOER** (run `koer`: STI grounded, scripted 800 rpm, 130 s): R2A = 0x34; slow output 3, then
  1 (FACT); read as the engine ID for six cylinders and the dynamic-response prompt (INFERENCE,
  the usual KOER sequence); then at 65 s the fast block (124, 385 as `sto.rs` prints it) and the
  slow codes 412, 538, repeated (FACT): ISC cannot control RPM high, and insufficient RPM change
  (the goose test). Both are what a fixed-RPM scripted plant must give; a KOER pass needs an
  engine plant that answers the ISC and a goose (INFERENCE).

### 9.5 Phase roles and closed loop

The closed-loop chain is 0x7323-0x7386 (A9L's Olflg chain). R98.2 (open loop) is cleared at
0x7323 and set at 0x7386 if any of these fails (FACT, listing; run `closed_loop`):

| Condition | ANY1 | Label |
|---|---|---|
| not WOT | R24.0 (set with APT Rd0 = 1 at 0x644B) | FACT |
| Wrmego | Ref.2: set at 0x7215 by Check_Timers 0x6362 (called from 0x720B with Rf4 + 0x26 = 0xC4EC: [20, 50, 50, 50, 80] s), which compares Tcstrt Raa with CThigh [0xD713] = 75 and CTlow [0xD714] = 30 (× 2 °F) and Atmr1 Rc0 / Atmr2 Rc1 with the timers | FACT; run: set between 20 and 22.5 s after a 186 °F start, as the 20 s hot timer says |
| Chkair, Hspflg, Ldflg | R25.6, Re7.2, Re9.1 (A9L's names, aligned) | INFERENCE (names) |
| Ppctr ≥ Pipnum | Rae vs [0xC56B] = 1 at 0x735D | FACT |
| load windows | the timer 0x015C against [0xC4FC] = 4 when Re5.7, [0xC4FD] = 88 when Re5.6, [0xC506] = 255 when Re5.5 (0x733E-0x735B); table below | FACT (code, runs `hltmr_*`) |
| other | Re7.0, Re1.5, Rdd.7; 0x0152, 0x0275 and 0x0154 against [0xC507] = 255 | FACT (code), names UNKNOWN |

**Load windows and their timer** (FACT, listing 0xA2BB-0xA363 and 0x721D-0x7249; runs
`hltmr_step`, `hltmr_flags`, `hltmr_c770`, `hltmr_c7a8`, `ra9_vss_*`). 0x015C counts 8 per
second (0xA4C0) while any of Re5.7, Re5.6, Re5.5 is set and is cleared at 0xA363 when none is;
the chain opens the loop when it reaches the limit of a window that is set:

| Window | Set when | Limit | ANY1.bin | Run |
|---|---|---|---|---|
| Re5.7 | Perload 0x0348 ≥ fn 0xC770 of ECT (Rab), cleared below it less [0xC4FE] = 1024 (0xA2BB-0xA2DA). A9L's Hltmr_Off block (0x421D-0x4242: Perload against table 0x9CAC of ECT with HLODH) has the same shape, inverted | [0xC4FC] = 4 (0.5 s) | fn flat at 49152: not reached in any run | `hltmr_c770`, fn poked to 30000: the loop opens by 32 s after a load step at 30 s |
| Re5.6 | R24.3 (Perload ≥ fn 0xC78C of RPM × 4, same hysteresis, 0xA2DD-0xA2F9) and R26.2 (0xA2FC-0xA305). R26.2: 0x015E counts 1 per second while ECT ≥ [0xC4F2] = 80 (160 °F, hysteresis [0xC4F4] = 5) and R26.2 is set once it exceeds [0xC4F3] = 35 (0x721D-0x7249) | [0xC4FD] = 88 (11 s) | live: 26214 at 2500 rpm | `hltmr_step` and `hltmr_flags`: Perload 35137 after the step, Re5 = 0x40 from 38 s (`hltmr_flags`: R26 0x82 to 0x86 when 0x015E passes 35), the loop opens at 48 s with 0x015C at 88 |
| Re5.5 | R27.5 (Load 0x0344 ≤ fn 0xC7A8 of RPM × 4, hysteresis [0xC504] = 0, 0xA308-0xA324) and Ra9 ≥ [0xC563] = 255 (Ra9 follows VSS: 35-36 at 40 Hz, 72 at 80 Hz) and 0x0124 ≥ [0xC562] = 255 (0x0124 counts 8 per second with the throttle closed and clears when it opens; A9L's Cttmr) (0xA327-0xA357) | [0xC506] = 255 (32 s) | fn 0: never set while the engine runs | `hltmr_c7a8`, all three poked open and the limit to 40: Re5 = 0x20 from 4 s, the loop stays open past Wrmego (20 s) until the throttle opens at 30 s, then closes at 32 s |

The windows differ by member (§9.7): the automatic members have a live fn 0xC770 and KIP0 has
its own limits.

Every role of GUFB's `[phase]`, with ANY1's counterpart (names are A9L's, through the alignment
or the same code shape):

| Role | ANY1 | Label and evidence |
|---|---|---|
| cranking, underspeed, rpmx4 | Re2.7, Re2.2, Ra6 | FACT (§8.7, §9.2) |
| putmr, tslpip | 0x0140, 0x0146 | FACT (Tslpip: pump test 0x827D, reset 0xA93A); Putmr INFERENCE (aligned 0x23BB, 0x2423) |
| tkyon2 | 0xD4AA = 113 (word) | FACT: 0x6518-0x6520 compares Putmr with it before the start-temperature averaging, A9L's 0x3910-0x3929 shape and A9L's value 0x71 |
| ectcnt | 0x0269 | FACT: 0x650F-0x653D counts the averaging samples to 8 |
| pump_timeout, pump | immediate 0x0400 at 0x8282; R46.7 | FACT (§8.3) |
| vpiptm | 0xD7D4 = 875 (0.85 s) | INFERENCE: the IDM handler compares Tslpip with it (0x4561-0x456C), where A9L compares Tslpip with Vpiptm (A9L 0x763D) |
| apt, wot | Rd0, R24.0 | FACT (0x6448-0x645E) |
| atmr1, atmr2, tcstrt | Rc0, Rc1, Raa | FACT (Atmr1, Tcstrt by run `closed_loop`); Atmr2 INFERENCE |
| olflg, wrmego | R98.2, Ref.2 | FACT |
| clflg | absent | FACT: no closed-loop flag; R98.2 is the only one (its inverse) |
| egosss, egocl1 | absent | FACT: Wrmego is set straight after Check_Timers (0x7210-0x7215) with no EGO-switch count, unlike A9L 0x41EF-0x41F9 |
| hltmr | 0x015C | FACT (code and runs above): a load-window timer in 1/8 s, A9L's Hltmr role; ANY1 runs it for three windows, not one |
| hltmr_off | Re5.7, inverted | FACT (code): set when Perload ≥ fn 0xC770 of ECT; A9L's Hltmr_Off is set when Perload is below table 0x9CAC of ECT. The pairing is by code shape (INFERENCE for the role) |
| ol_time | [0xC4FC] = 4 | FACT (code): Re5.7's limit; Re5.6 and Re5.5 have [0xC4FD] and [0xC506] |
| qclol | no counterpart | FACT that the chain has no immediate minimum-load gate (A9L's Load against Min_cl_ld, 0x41FF-0x421A); the timed low-load window Re5.5 is the nearest (INFERENCE) |
| qtpclol | no separate flag | FACT that the chain's only throttle test is R24.0 (Rce, A9L's TP, above [0xD45C], 0x6430-0x644B), which this table maps to wot; Qtpclol's role (TP below Openlpv) is covered by it only loosely (INFERENCE) |
| other chain items | Re7.0, Re1.5, Rdd.7, 0x0152, 0x0275, 0x0154 | FACT (code): Fofflg Re7.0 (speed limiter, aligned A9L 0x418F), Re1.5 (0x89A7-0x89DB: counters 0x0262-0x0265 against [0xD6FF], as many as PIPsC asks), Ecadq2 Rdd.7 (aligned A9L 0x62D9), Ctntmr 0x0152 against [0xCC59] when Re8.2, Mfamul 0x0275 with the table 0xCA48 result (0x7318-0x7377), and 0x0154 against [0xC507] |
| chkair, hspflg, ldflg | R25.6, Re7.2, Re9.1 | INFERENCE (names, aligned); FACT that the chain tests them |
| ppctr, pipnum | Rae, [0xC56B] = 1 | FACT |
| cthigh, ctlow, cl_timers | [0xD713] = 75, [0xD714] = 30, 0xC4EC × 5 | FACT |
| fn018, startup_table | fn 0xC1F4 (Atmr1 to rows), table 0xC908 | FACT (§9.6; A9L's Fn018 is the Atmr1 normaliser of its startup table) |
| iscflg, vip, fmem, warm_up, kam_error | 0x0177, R2A, Re0, R25.1, R28.7 | VIP FACT (§9.4); the others INFERENCE (aligned names) |

The draft does not declare `phase`. Five GUFB roles have no ANY1 counterpart (clflg, egosss,
egocl1, qclol, qtpclol), and ANY1's timer serves three windows where GUFB's serves one, so the
capability needs a format change (those five optional; hltmr_off with an invert; roles for the
other two windows and ANY1's other chain items) and an emulator change (a phase model that
follows ANY1's chain). The draft has entries for the timer, the three window flags, their
functions and their limits (`ram.hltmr`, `ram.hl_ect`, `ram.hl_rpm`, `ram.ll_window`,
`function.hl_perload_ect`, `hl_perload_rpm`, `ll_load_rpm`, `scalar.hl_time_ect`,
`hl_time_rpm`, `ll_time`, `hl_perload_hyst`, `ll_speed_min`, `ll_ctt_min`, `hl_warm_ect`,
`hl_warm_time`), so `check_drafts.py` checks them.

### 9.6 Definition entries

- **Spark.** One call site 0x8D4B-0x8D5A (10 columns) reads four 8 × 10 tables 80 bytes apart;
  Ra0 = fn 0xC238 (RPM × 4) and Ra2 = fn 0xC268 (Load), set at 0x8A80-0x8A91 (FACT):

| Table | Read at | Use | Scale | Proof |
|---|---|---|---|---|
| 0xD09E base | 0x8C8F | unsigned, added in quarter-degrees; weight 1 − Lugtmr / [0xCE87] | 0.25 ° | runs `spark_poke_D09E` and `any1_spark_D09E_maf0c0`: +4 counts on every cell leave 0x0258 unchanged at Load 2525 and at the part load of `spark_poke_D09E` (Lugtmr = 1 = [0xCE87]); LAG0 `lag0_spark_D09E_maf0c0`: +4 quarter-degrees at Load 2512 (Lugtmr 0) |
| 0xD0EE load management, sea level | 0x8C5F | sexb, × 2, × [0x02FB] / 128 | 0.5 ° | run `spark_poke_D0EE`: +4 counts moves 0x0258 from 138 to 146 (2 °) at 2500 rpm part throttle |
| 0xD13E load management, altitude | 0x8C77 | sexb, × 2, × fn 0xCF8C (Bp) / 128 | 0.5 ° | fn 0xCF8C is 0 in ANY1.bin; `spark_poke_D13E` leaves 138 |
| 0xD18E EGR adder | 0x8CB5 | unsigned × [0x0228] / 64 | 0.25 ° per unit EGR | A9L's 0x9664 code shape (5769-577B); no effect in any member, since EGR is off and 0x0228 is 0 (§8.2 row 12) |

  The blend R42 = base + (LOM − base) × Lugtmr / [0xCE87] is 0x8C94-0x8CAC (FACT). Lugtmr
  0x0153 counts up while Load 0x0344 is above fn 0xCF78 of RPM × 4, or at WOT, and is clipped at
  [0xCE87] (0xA285-0xA2A5); at or below it, Lugtmr is cleared when [0xCE88] bit 0 is set (all 8)
  (0xA2AB-0xA2B2) (FACT). fn 0xCF78 is 0 in ANY1, GUM0, HAG0 and NAP2, so there Lugtmr always
  runs to [0xCE87] = 1 and the base table 0xD09E has no effect on a running engine. KIP0
  (fn 9830, [0xCE87] = 3) and LAG0, M3Y, RAT1 (fn 7537-8847, i.e. Load about 0.23-0.27;
  [0xCE87] = 6) use the base table at light load and blend to the load-management table above
  it (FACT, bytes; LAG0 runs `lag0_spark_*`: Lugtmr 0 at Load 2512, 6 at Load 9021). The other
  spark tables (0xD26C gated, 0xD234 7 columns with ACT, 0xD1FC, 0xD1DE) are not drafted.
  Axes: RPM [750, 1000, 1250, 1500, 1950, 2400, 3450, 4500, 4750, 5000], Load [0.10, 0.175,
  0.25, 0.35, 0.45, 0.55, 0.65, 0.75] from the normalisers (INFERENCE by the format's rule).
- **Functions drafted:** 0xC238 and 0xC268 (normalisers), 0xC02A MAF, 0xC2D8 thermistor,
  0xCB78 injector offset, 0xCCFC ISC flow (desired air 0x034A to duty Rb2, 0x96C8), 0xCF8C
  altitude weight, 0xC7F4 open-loop λ multiplier, 0xCF78 lug load, and the closed-loop windows
  0xC770, 0xC78C, 0xC7A8 (§9.5). All references equal the bytes (`tools/check_drafts.py`).
- **Fuel tables** (each 8 × 10, read through UTabLu16 0x62EE; the column is fn 0xC22C of an
  ECT/ACT blend 0x76CF whose ACT weight is 0 in all three uses, so ECT):

| Table | Read at | Rows | Use | Proof |
|---|---|---|---|---|
| 0xC958 open-loop λ | 0x744C | fn 0xC284 of Perload 0x0348 | base open-loop λ (A9L's Sub13 shape, A9L 0x4552 table 0x9BF0): the cell is multiplied by fn 0xC7F4 of ACT (inline call 0x7452, table word 0x432E = Rf4 + 0x32E, on Rac; `ml2b` at 0x7459, clamp at 0x745C, `shlw 2`), so one count is fn × 4 / 32768 λ: cell / 128 while the function is 64, as it is everywhere in ANY1.bin. KIP0's is 61 at ACT ≥ 104 (208 °F) | FACT, runs `fuel_poke_C958`: +8 counts raise Lambse1 by 2048 (8/128); `fuel_poke_C958_c7f4_32` with fn 0xC7F4 poked to 32: +1024 |
| 0xC908 startup enrichment | 0x7489 | fn 0xC1F4 of Atmr1 | subtracted from the open-loop λ at 0x748C | FACT, run `fuel_poke_C908`: +8 counts lower Lambse1 by 2048 |
| 0xCAE8 | 0x8018 | fn 0xC268 of Load / 16 | × fn 0xCB38 byte (0x801B); A9L's ECT_fuel 0x9D38 | FACT (routing); role and units INFERENCE |
| 0xCA98 | 0x8034 | fn 0xC268 of Load / 16 | × [0xC543] / 2 into Aisf 0x0250; A9L's 0x9CE8 | FACT (routing); role and units INFERENCE |

- **Injector slope trim** 0xC6F2, 5 × 5, UTabLookUp at 0x7122: columns fn 0xC6A6 of Atmr3 0x015D,
  rows fn 0xC68E of air mass R9E; it multiplies the result of table 0xC70B (0x7125) into 0x0310
  (FACT, routing; aligned with A9L's ECT_AM_Mult call, whose inputs differ). CONFLICT corrected
  in §11.1: this was first called an idle table; the product (register R14, also stored to 0x0310)
  divides both injector slopes at 0x712C-0x714E, and the draft entry is now `table.inj_slope_trim`.
  CONFLICT, corrected: 0xC70B (5 columns, 0x70FC) was first listed here among the spark tables and
  its row input called a blended temperature. It is the other half of the fuel trim: columns fn
  0xC672 of the ECT/ACT blend R3E, rows fn 0xC672 of the ACT at start 0x031A (written at 0x654A
  beside Tcstrt Raa). It is not drafted, nor are the spark tables.
- Axes from these normalisers: Perload [0.1, 0.2, 0.3, 0.4, 0.6, 0.7, 0.8, 0.95]; ECT
  [−30, 0, 30, 60, 75, 90, 127, 163, 200, 254] °F; Atmr1 [0, 3, 6, 15, 25, 35, 60, 120] s; AM
  [1024, 4096, 7168, 8704, 10240]; Atmr3 [50, 100, 150, 200, 250] (INFERENCE by the format's rule).

### 9.7 Members against the draft

The draft's reference data are ANY1.bin's. `tools/check_drafts.py` prints, for every reference,
the members that differ (FACT, bytes):

| Entry | Differs in |
|---|---|
| ign_type, pipsc, bp_sensor, code_table, pump_timeout, koeo_idm_ok, thermistor | none |
| trans_type 0xD71E | KIP0, LAG0, M3Y, RAT1 = 2 |
| pipnum | KIP0 = 9, LAG0, M3Y, RAT1 = 6 |
| cthigh, ctlow | KIP0, LAG0, M3Y, RAT1 = 85, 25 |
| cl_timers | KIP0 [15, 20, 1, 180, 75]; LAG0, M3Y, RAT1 [15, 17, 2, 50, 2] |
| rpm_norm, load_norm, injector_offset, maf | KIP0, LAG0, M3Y, RAT1 |
| isc_flow | every member but NAP2 |
| bp_alt_mult 0xCF8C | KIP0 (0 to 128 between Bp 240 and 144) |
| spark_base, spark_lom_sea, spark_lom_alt | HAG0, KIP0, LAG0, M3Y, RAT1 |
| spark_egr | none |
| tkyon2, vpiptm | none |
| perload_norm, ect_fuel_norm, atmr1_norm, tf_ect_1, tf_ect_2 | KIP0, LAG0, M3Y, RAT1 |
| am_trim_norm, atmr3_trim_norm, ol_lambda, startup_enrichment, inj_slope_trim | every member but NAP2 |
| ol_act_mult 0xC7F4 | KIP0 (61 at ACT ≥ 104) |
| lug_load 0xCF78, lug_full 0xCE87 | KIP0 (9830; 3); LAG0, M3Y, RAT1 (7537-8847; 6) |
| hl_perload_ect 0xC770, hl_perload_rpm 0xC78C | KIP0, LAG0, M3Y, RAT1 |
| hl_time_ect 0xC4FC, hl_time_rpm 0xC4FD, ll_time 0xC506 | KIP0 (16, 40, 4); LAG0, M3Y, RAT1 (4, 80, 255) |
| hl_perload_hyst 0xC4FE | LAG0, M3Y, RAT1 = 1475 |
| hl_warm_ect 0xC4F2 | KIP0, LAG0, M3Y, RAT1 = 85 |
| ll_load_rpm, ll_speed_min, ll_ctt_min, hl_warm_time, egr_type | none (egr_type 2: EGR off in all 8) |

The four automatic members' RPM and Load normalisers differ, so the axis breakpoints the draft
gives are wrong for them: a definition for those images needs per-member axes, which the format
does not have (ledger-format.md: reference data are FACT for one image only).

## 10. The draft ledger and what E4 needs

This section was written against a draft ledger beside the live one, `ledger-draft.toml`,
while the live `ledger.toml` was a stub (`capabilities = []`). EDIS E4 moved every draft entry
into `research/09-calibrations/58665f2f/ledger.toml` (the last in S10) and deleted the draft;
the text below keeps its history.

**Validation** (FACT): `tools/capcheck.py` gives a copy with the `# proposed` lines removed,
in a folder with a `code.sig` made by `tools/mksig.rs`, to the emulator's own
`Registry::load_dir` (`tools/ledgercheck.rs`), one capability set at a time; the verdicts below
are its output for the draft as committed. With the draft in the worktree, `cargo test --test ledger_catalogue --test
ledger_format` passes (3 and 19 tests) and `gen.py . --check` reports the catalogue unchanged, so
nothing picks the draft up.

The table and the lists below are the draft's state before the EDIS E4 build (`emulator/docs/plans/evidence/edis-e4/build-plan.md`). The build has since made each change, marked **Done** with its commit on branch `edis-e4`; `58665f2f/ledger.toml` is now the live ledger and declares definition, cal, labels, key_cycle, self_test, bench, dashboard, engine and phase (S10).

| Capability | Loader | Status |
|---|---|---|
| definition, cal, labels, key_cycle | accepted | ready |
| bench | accepted | needs an emulator change: the session bench (`harness.rs` `A9lBench::update`) drives only OCC and FPM and starts from every HSI line high, so KOEO would post 226 (no IDM) and 539 (A/C high) |
| self_test | "self_test needs self_test.sto naming a signal on an lso pin" | needs a format change (STO on an hso or port_out pin) and an emulator change (decode from HSO 9; fast-block digit order) |
| dashboard | "dashboard needs readings.fuel_in_sync", "dashboard needs readings.closed_loop" | needs a format change (fuel_in_sync optional; an inverted flag for closed_loop) |
| engine | needs bench and dashboard; "signal.spout on an hso pin" (the E4 proposal's rule, the signal named by `output`, covers it); "signal.isc on an lso pin"; "signal.am1/am2 on an bidi pin"; "signal.tar/sccs on an ad pin"; "plant.inputs.tar_counts/sccs_counts" | needs format and emulator changes |
| phase | not declared | needs a format change (five GUFB roles with no counterpart, an inverted hltmr_off, roles for ANY1's other load windows and chain items) and an emulator change (a phase model for ANY1's chain), §9.5 |

**Format changes** (each marked `# proposed` in the draft):

1. `[plant.ignition] edis_from` and the selector rule `byte ≥ edis_from` (the E4 proposal). **Done** (S2, 0d0b190).
2. `self_test.sto` (and a `mil`) on an `hso` or `port_out` pin. **Done** for `hso` (S3, f1ffbf3); a `port_out` STO is refused (build plan D4) and `mil` stays LSO-only, ANY1 names none.
3. `readings.fuel_in_sync` optional; `readings.open_loop`, or an `invert` on a flag reading, for
   closed_loop. **Done** (S5, bd89022): `fuel_in_sync` optional and the `!` form, `closed_loop = "!ram.olflg"`.
4. `engine` row: `isc` on an `hso` pin (a duty on HSO 8), `am1`/`am2` on any output pin (LSO 0 and
   port 0x092F.4 here), `tar` and `sccs` optional with their `plant.inputs` counts. **Done** (S6, 362dcf6).
5. `[plant] injector_cylinders` (cylinders per injector channel: [3, 3]). **Done** (S6, 362dcf6).
6. `[bench] koeo_hsi_low` (HSI lines held low on the bench) and `koeo_idm_half_period_states`
   (the KOEO IDM heartbeat). **Done** (S4, 31b5347).
7. Per-member axes, or a per-member definition, for the four automatic images (§9.7). Deferred: the build withholds the definition from those four instead (`definition_differs`, F14; S1, c70cdb9).
8. `[phase]`: clflg, egosss, egocl1, qclol and qtpclol optional; hltmr_off as an inverted flag
   (ANY1's Re5.7); roles for ANY1's two other load windows on the same timer (Re5.6 with its
   warm flag, Re5.5) and its other chain items (§9.5). **Done** (S10, 1c85a3c and d47a45f), with less
   format than proposed: only clflg, egosss and egocl1 became optional roles (qclol and qtpclol were
   never roles, but chain items); the chain's `clear` and `unless` cover the inversion; the three
   windows and the other tests are chain items, a new reason `other` naming those with no role
   (§11.12).

**Emulator changes for E4 with ANY1** (the build list):

1. Ignition selection by `edis_from`; SAW on HSO 5 (`plant.ignition.output` names the signal). **Done** (S2, 0d0b190; the spark signal named by `output`, S6, 362dcf6).
2. Bank-fire fuel accounting: each pulse on a channel fuels `injector_cylinders` cylinders, and
   every pulse counts (ANY1 fires each channel once per revolution; `engine.rs` takes the latest
   pulse of each channel as one cylinder's fuel per cycle). **Done** (S7, dee0ff8). Changed in
   the S9 review: S7 counted the pulses that ended in the last cycle, which held one or three in
   place of two whenever the RPM changed, so the plant's λ jumped about 2× or 0.67× for a step and
   the driving routines stalled at take-off; each pulse is now weighted by its age over the last
   cycle (`PulseLog::cycle_grams`). The driving routines no longer stall: city drive and highway
   pass, and the WOT pull stops at ANY1's own limiter (§11.3).
3. ISC duty read from HSO 8's high time over its 160 Hz period (today an LSO duty). **Done** (S7, dee0ff8).
4. Thermactor air from the profile's AM pins wherever they are; ANY1 has no AM test on any member. **Done** (S7, dee0ff8).
5. Bench: IDM heartbeat on HSI 7 (2 kHz), HSI 4 low, and STI on HSI 3, from the profile. **Done** (S4, 31b5347).
6. STO decode from HSO 9 (or port 0x092F.5) and the second-third-first fast-block order, which
   the ROM's digit sender makes on purpose (0x250F-0x251A, §9.4). **Done** for HSO 9 (S3, f1ffbf3).
7. Dashboard: open-loop flag inverted; no fuel_in_sync; `synced` is not meaningful (R2E.6 is
   never set on an EDIS PIP). **Done** (S5, bd89022); `synced` needed no change (build plan D9).
8. Barometer: no BP wave needed; Bp is inferred at WOT and kept in KAM. Needed nothing (S4).
9. Plant A/D map without TAR and SCCS; EGO1 = ad11 (bank 0), EGO2 = ad4 (bank 1), inverted as on A9L. **Done** (S6, 362dcf6).
10. A responding engine plant for KOER (412 and 538 with a scripted RPM). **Done** (S9, 8b267b9): on its own engine, the 4.0 OHV (`engine::ENGINES`, linked from `[application.all] engine`), ANY1 idles, closes the loop, and KOER with a goose on the prompt sends ID 3, then fast 111 and slow 111 111, with neither 412 nor 538 (`emulator/tests/engine_any1.rs`). The built-in `koer.routine` gives that goose (60 % throttle for 1 s about 66 s after STI is grounded, after the prompt at about 63.75 s; EDIS E4 branch review), so it passes on ANY1 from a stopped or a running engine (`routines_any1_koer`, the UI's KOER tests) and still passes on A9L.
11. A phase model that follows ANY1's closed-loop chain (§9.5) instead of A9L's: one timer
    (0x015C, 1/8 s) for three load windows with their own limits, no minimum-load gate. **Done**
    (S10, d47a45f): the chain is ledger data, so the model needed only its optional roles, and one
    change, closed loop without a closed-loop flag needs every chain item passing (§11.12).

## 11. What ANY1 holds about its engine, and the E4 proof's runs (EDIS E4 step R1, 2026-11-22)

The EDIS E4 build needs every number its tests expect to come from the ROM, traced and run, so
that no later step writes an UNKNOWN the ROM can answer (build plan D5, ROM-held constants). Method
as in §8: the walked listing, its alignment with the annotated A9L listing (`tools/align.py`, 2831
of 9826 instructions aligned, as before) and headless runs with `tools/any1run.rs`. Every run named
here is in the "EDIS E4 step R1" block of `tools/any1_runs.sh`, and every number below is read from
those logs. The logs of every `any1_runs.sh` run (§8, §9 and §11) are kept in `tools/runs/`; the script regenerates them. The draft entries were in `research/09-calibrations/58665f2f/ledger-draft.toml`; they are all in
`ledger.toml` since EDIS E4 S10, and `tools/check_drafts.py` checks that file against the bytes
(0 mismatches). §11.11 (the
desired idle, EDIS E4 S9 review) is the exception: its runs are the emulator's own tests in
`emulator/tests/engine_any1.rs`, which read the module's RAM on ANY1's own engine.

Timer ticks are 2.4 µs: FACT that the ROM converts microseconds to its timer with ×0x6AAB / 65536
(0x5944, §3). RPM × 4 is Ra6 (§9.2).

### 11.1 Injectors: two slopes and a breakpoint

The pulse-width code is A9L's (aligned 0x7A2C-0x7A68 with A9L 0x4BD9-0x4C11). The bank fuel flow
up to the breakpoint is divided by the low slope, the part above it by the high slope, and the
two quotients are added into 0x035C (bank 1) or 0x035E (bank 2). The split is taken only when the
high word of the fuel is above the high word of the breakpoint (`cmpw R42,R3a` at 0x7A44, unsigned,
`jleu 0x7A5E`); the low words are ignored, so a fuel just over the breakpoint with an equal high word
goes all on the low slope (at most 4096 / 12017, about 0.34 counts of 0x035C). The sum saturates at
0xFFFF (0x7A63-0x7A65). E4 copies this rule. HSO 6's pulse is then
(2 × [0x035C] + [0x030E]) × 2.4 µs (§8.6).

| Item | ANY1.bin | Evidence | Label |
|---|---|---|---|
| Low slope | **[0xC54E] = 12017** (`scalar.inj_low_slope`); 20.63 lb/h | copied to 0x0314 at 0x20BA (reset) and at 0x7130-0x713D; loaded at 0x7A40 (`ldw R22,[R76+94]`) as the divisor of subroutine 0x7B06/0x7B0E (`divw R3c,R22` at 0x7B17) (A9L's Low_slope 0x901C, read at 0x4BE9). Run `inj_low_slope_half` (6008): 0x035C goes from 522 (`inj_ref`) to 915 at 1500 rpm | FACT; lb/h is A9L's unit (0.00171662 lb/h per count, A9L listing at 0x901C), INFERENCE |
| High slope | **[0xC54C] = 11409** (`scalar.inj_high_slope`); 19.59 lb/h | copied to 0x0312 at 0x20C3 and at 0x7141-0x714E; loaded at 0x7A4E (`ldw R22,[R76+92]`) as the divisor of subroutine 0x7B06 (divw at 0x7B17) (A9L's Hi_slope 0x901E). Run `inj_high_slope_half` (5704): 0x035C goes from 522 to 654 | FACT; unit INFERENCE as above |
| Breakpoint | **fn 0xCB58** of Vbat × 16 (0x0366), word, unsigned (`function.inj_breakpoint`): [[65535, 17282], [224, 17282], [208, 18790], [0, 18790]], times RPM × 4 / 2 | inline call 0x7A30 (input register R22 = 0x0366, loaded at 0x7A2C), `ml2w R38,Ra6` and `shrdw R38,1` at 0x7A37-0x7A3A, `cmpw R42,R3a` at 0x7A44; also called at 0x7031 | FACT |
| Which slope is in use | at 1500 rpm both: of 0x035C's 522 counts, 393 come from the low slope and 129-132 from the high slope (the two halving runs) | breakpoint 0 puts all the fuel on the high slope: predicted 393 × 12017 / 11409 + 129..132 = 543-546, run `inj_breakpoint_0` 544. Breakpoint 0xFFFF puts it all on the low slope: predicted 393 + (129..132) × 11409 / 12017 = 515-518, run `inj_breakpoint_ffff` 516. Halving the slope that no longer counts changes nothing (`inj_breakpoint_0_low_half` 544, `inj_breakpoint_ffff_high_half` 516) | FACT |
| Slopes in use | 0x0314 and 0x0312 = the calibrated slope × 4096 / (4096 + [0x0310]) (`ram.inj_low_slope`, `ram.inj_high_slope`) | 0x712C-0x714E. The product of table 0xC70B and table 0xC6F2 (0x70FF-0x7128) is in register R14, which is stored to 0x0310 at 0x7128 (`stw R14,[R76+90]`) and divides both slopes (`ad2w R14,1000`, `divw R30,R14` at 0x713A and 0x714B). Nothing in the walked listing reads 0x0310 back. The slopes in use have two more readers, which E4 does not use: the second fn 0xCB58 split at 0x702D-0x706E (breakpoint from 0x0366 × Ra6, compared with [0x030C]; `ldw R20,[0x0314]` at 0x703E, `ldw R20,[0x0312]` at 0x705F; the quotients summed and capped at 0xA0C4 at 0x706A), and 0x71E9 (`ldw R22,[0x0314]`, `ml3w R3c,R3e,R22`). So the trim reaches those too | FACT |
| When 0x0310 is not 0 | at 800 rpm with ACT at 186 °F (ad9 0x8C): 0xC70B at row and column 1.8984, 0xC6F2 at (0, 0) = 64, 0x0310 = 1024, so the slopes in use are 9613 and 9127 (run `inj_slope_trim_act_8c`). The fuel part of each pulse (2 × [0x035C]) is then (4096 + [0x0310]) / 4096 = 1.25 × as long; the offset [0x030E] is unchanged (calc from the code at 0x712C-0x714E; the trim runs did not sample 0x035C). With ACT at ad9 0x268 (70 °F): 0xC70B at (0, 0) = 0, 0x0310 = 0, slopes 12017 and 11409 (`inj_slope_trim_act_268`); 0 also at 1500 rpm part load (`inj_ref`) | 0xC70B's columns are fn 0xC672 of the ECT/ACT blend R3E (0x70DC; R3E from 0x62A2 at 0x70CF-0x70D9) and its rows fn 0xC672 of the ACT at start 0x031A (0x70EA; written only at 0x654A, `stb R1a,[R76+9a]`, beside Tcstrt Raa; runs: 0x031A = Rac = 93 and 35). The table routine at 0x62FD indexes ncols × R33 + R31, so R30 is the column and R32 the row; 0xC6F2's are fn 0xC68E of AM and fn 0xC6A6 of Atmr3, which falls to the zero column 4 by Atmr3 = 250 | FACT (code and runs); a hot-air fuel trim that fades with time since the start: INFERENCE |

CONFLICT, corrected: §9.6 and the draft called 0xC6F2 an idle table (`table.isc_multiplier`), from
its alignment with A9L's ECT_AM_Mult call (A9L 0x5AA5), which feeds A9L's idle air. In ANY1 its
product feeds only the injector slopes. The draft entry is now `table.inj_slope_trim`, with the
conflict recorded in it.

**Check of the lb/h unit on ANY1's own run.** A9L's unit assumes A9L's pulse pattern, and ANY1
doubles 0x035C and fires each bank once per revolution. So the unit is checked here against run
`inj_ref` at 9 s: 1500 rpm, 0x035C = 522, MAF 0x0338 = 145, Lambse1 0x0360 = 29696.
- Air: 145 × 0.3168 = 45.94 kg/h (§9.2 unit, INFERENCE).
- Fuel: 45.94 / (14.64 × 29696 / 32768) = 3.463 kg/h = 7.634 lb/h (stoichiometry 14.64, ANY1's
  own immediate 0x117C, §11.13, FACT).
- Each injector opens 2 × 522 × 2.4 µs = 2505.6 µs past its offset, 25 times a second (§8.6):
  0.06264 of the time.
- Six injectors therefore flow 7.634 / (6 × 0.06264) = **20.31 lb/h** each.
- The ROM's two slopes weighted by their share of the pulse (393 counts low, about 130 high) give
  20.37 lb/h.

calc: the two agree within 0.3 %, so A9L's unit carries over to ANY1's slopes. They are not off
by the factor of 2 that ANY1's different pulse pattern could have caused.

R2 (`research/05-hardware-io/engine-4.0-ohv.md`) found no source for the injector flow. What the
ROM believes is 20.63 lb/h below the breakpoint and 19.59 lb/h above it.

### 11.2 The Load divisor (A9L's Engdisp)

| Item | ANY1.bin | Evidence | Label |
|---|---|---|---|
| Constant | **[0xC4D2] = 7473** (`scalar.engdisp`), the same in all 8 | Load 0x0344 = Archg 0x033A × 8192 / [0xC4D2] at 0x6E49-0x6E5B (A9L 0x4061-0x406F aligned; `divw R3c,[Rf4+c]` at 0x6E52 against A9L's `divw R3c,[Rf4+44]` = Engdisp) | FACT |
| Run | `engdisp_half` (3737): Load 6969 → 13937 and Perload 0x0348 9672 → 19343 at 1500 rpm, MAF 0x0338 145 in both (`engdisp_ref`) | | FACT |
| Scale | 0.0882816 cm³ per cylinder per count, so 659.7 cm³ per cylinder and **3958 cm³** for six | A9L's listing gives 0.0430981 cu in per count for its whole engine (6986 = 301 cu in, eight cylinders); calc: 0.0430981 × 16.387064 / 8 = 0.0882816 cm³; 7473 × 0.0882816 × 6 = 3958. Check: Load 1.0 needs Archg = 4 × 7473 = 29892, which at 2⁻²⁴ lb per count (A9L's Archg unit) is 0.8082 g, the air in 659.7 cm³ at 1.225 g/l | FACT (bytes, code); the scale INFERENCE (A9L's unit). 1.0 % below R2's 4000 cm³ |
| Other readers | 0x668E: `ml2w R38,[Rf4+c]` in [0x0139] × Bp (0x070F) × [0xC4D2] / 0x1DE0 × [0xC4E2] / (Rac + 230), an air value taken instead of 0x0340 when the flags tested at 0x666F-0x6683 select it (Ree.6 set at 0x66C3); 0x6910: 0x0136 × 128 / ((low16(PIPsC × RPM × 4 / 8) × [0xC4D2]) / 65536): only the low word of PIPsC × Ra6 / 8 is multiplied by [0xC4D2], and the division uses the high word R16 of that product (`ml2w R14,Ra6`, `shrdw R14,3`, `ml2w R14,[Rf4+c]`, `divw R34,R16` at 0x6906-0x691C), filtered into 0x0134 (to 0x692F) | listing | FACT (formulas); a speed-density stand-in for the MAF: INFERENCE. E4 uses neither |

### 11.3 The PIP-period floor and the limiters

| Item | ANY1.bin | Evidence | Label |
|---|---|---|---|
| PIP-period floor | **[0xC026] = 1282 ticks**, 3.077 ms, which is **6500 rpm** at 3 PIPs per rev (`scalar.min_pip_period`) | [Rf0 + 0x24 + PIPsC − 4] into 0x03D4 at 0x6DCA-0x6DDF (A9L's Min_pip table 0x8C12, aligned at 0x6DDC ↔ A9L 0x3E67); 0xC024 = 1923 and 0xC028 = 961 are the PIPsC = 4 and 8 entries (4 and 8 cylinders, 2 and 4 PIPs per rev), each also 6500 rpm (the index is PIPsC − 4 from [0xD71F] = 6 at 0x6DCA). A PIP whose period is under it (and under 65536 ticks) is dropped at 0x5363-0x5370 (A9L 0x280B-0x2815, "time too small - ignore it") | FACT |
| Runs | `pip_floor_6000` RPM × 4 23968 and `pip_floor_6450` 25792, both steady. `pip_floor_6550` and `pip_floor_7000`: 16800-23968, changing from sample to sample. `pip_floor_6000_c026_1480` (floor 1480 ticks, 5630 rpm): 6000 rpm reads 15488-16512 | | FACT |
| Half fuel | R2f.0 is set on a PIP when this period and the last are both under **[0xC316] = 1602 ticks** (5202 rpm), and cleared when both are at least 1602 + **[0xC318] = 118** = 1720 ticks (4845 rpm) (0x5382-0x53A5). R2f.2 = R2f.0 while R2f.3 is clear (0x53B9); 0x5EDA then schedules no HSO 7 pulse (bank 2, the EGO2 bank, §8.6) | `rev_5000` R2f 0x10, HSO 6 and 7 167 sets each; `rev_5300` R2f 0x15, HSO 6 only; `rev_5300_5000` (5300 then 5000): still HSO 6 only; `rev_5300_4700`: R2f 0x10, both again | FACT |
| Fuel cut | R2f.3 when both periods are under **[0xC314] = 1543 ticks** (**5400 rpm**) (0x53A8-0x53B4); 0x5EBB then schedules no injection at all | `rev_5500`: R2f 0x19, no pulse on HSO 6 or 7; the SAW goes on (550 sets, 847 µs) | FACT |
| Vehicle-speed limiter | Fofflg Re7.0 above Ra9 = **[0xD45E] = 208**, cleared below [0xD45F] = 200; [0xD460]/[0xD461] = 255 for Hspflg (`scalar.speed_limits`); 0x5EDD skips the HSO 7 pulse while Fofflg is set | 0x6F13-0x6F61 (A9L's Check_spd_lim, aligned 0x6F28-0x6F4D ↔ A9L 0x4167-0x418F). The limiter is enabled by [0xC2EE] (`cmpb R0,[Rf2+2]` at 0x6F18): when it is 0, 0x6F1E-0x6F24 clear Re7.2 and Re7.0 and return; it is 1 in all 8 members. The compare sets or clears the Slq1 latch R25.5 (0x6F28-0x6F35), and 0x6F4A-0x6F4D copy R25.5 to Fofflg Re7.0. `vss_limit_260`: Ra9 234, Re7 0x01, HSO 6 only; `vss_limit_200`: Ra9 180, both | FACT. Ra9 is 0.9 per Hz of VSS: 0x6BD9-0x6BE1 divide 0x05B8D800 (96,000,000) by the 2.4 µs ticks per VSS pulse (as A9L 0x3D23), so the word is 230.4 × Hz and its high byte 0.9 × Hz; runs `vss_limit_*` and `ra9_vss_*` agree. In mph it needs the pulses per mile, a vehicle fact |

R2's `max_rpm` is UNKNOWN on the engine side and points here: ANY1 halves the fuel at 5202 rpm
and cuts it at 5400 rpm. It never sees more than about 6500 rpm, because shorter PIPs are dropped.

### 11.4 The spark-word clamp (0x58B2-0x58C9), for the E4 proof's P1

```
58ae: stw   R54,[R74+d8]     0x0258 = spark word (before the clamp)
58b2: ldsbw R52,[Rf8+2c]     min = sign-extended byte 0xCE98
58b6: cmpw  R54,R52 / jge    below min: word = min, and the max test is skipped
58c0: ldzbw R52,[Rf8+2d]     max = zero-extended byte 0xCE99
58c4: cmpw  R54,R52 / jle    above max: word = max
```

Rf8 = 0xCE6C (FACT, base registers). Both compares are signed word compares.

| Operand | Read as | ANY1.bin | Run | Label |
|---|---|---|---|---|
| min `scalar.spark_min` | **0xCE98**, signed byte | 0 (0°), all 8 | `spark_clamp_min_7f` (127): SAW 727 µs, which is 31.75°; 0x0258 stays 107 | FACT |
| max `scalar.spark_max` | **0xCE99**, unsigned byte | 200 (50°), all 8 | `spark_clamp_max_50` (80): SAW 1027 µs, which is 20°; 0x0258 stays 107 | FACT |

At 2500 rpm on the default inputs (`spark_clamp_ref`) the word is 107 and the SAW 854 µs
(1540 + (107 × 0xF999 signed) >> 8 = 854). So clamp(word) = min(max(word, [0xCE98]), [0xCE99])
for min ≤ max, and 0x0258 is the word before it.

### 11.5 Cranking and run thresholds (Re2.7, Re2.2)

Code 0x6399-0x640F (A9L 0x3786-0x37E6 aligned); thresholds against RPM × 4.

| Flag | Rule | Bytes (ANY1.bin) | Run `crank_thresholds` | Label |
|---|---|---|---|---|
| Cranking set | not cranking and Ra6 < [0xD46C] (`scalar.crank_enter`) | 320 = 80 rpm | set at 70 rpm (Re2 0xCE), not at 100 | FACT |
| Cranking cleared | Ra6 > [0xD46A] (`scalar.crank_exit`), Ectcnt 0x0269 ≥ 8 and Pipcnt Raf ≥ [0xD464] (`scalar.crank_pips`) | 1200 = 300 rpm; 4 | 0x84 to 0x4E between 280 and 320 rpm | FACT |
| Underspeed set | Ra6 < [0xD466] (`scalar.undsp_on`), and always while cranking | 1200 = 300 rpm | set again at 280 rpm | FACT |
| Underspeed cleared | Ra6 > [0xD466] + [0xD468] (`scalar.undsp_hyst`; `jc` at 0x63F8 keeps the flag while 2600 ≥ Ra6) | 1200 + 1400 = 2600 = 650 rpm | still set at 640 rpm, clear at 670, still clear at 500 | FACT |

### 11.6 The after-start end at a 186 °F start

The startup enrichment is table 0xC908 (rows fn 0xC1F4 of Atmr1, columns fn 0xC22C of ECT, §9.6).
Its lookup result is in R3a:R3b at 0x748C, and the byte R3b is subtracted from the open-loop λ.
At a 186 °F start (ad8 0x8C; Tcstrt Raa = 93, i.e. 186 °F, in run `closed_loop`) the column is **7.5625** (lookup record in runs
`inj_slope_trim_act_*`). Three findings, kept apart:

1. **The enrichment at 186 °F, as calibrated** (run `after_start_186`). R3b is 13 at 1.6 s, then
   9, 8, and 6 at 16.6 s (Atmr1 Rc0 about 15). The loop closes between 20 and 25 s (R98 0x05 →
   0x01, Ref.2 set, as in run `closed_loop`). After that the open-loop λ code is not reached, and no
   lookup of 0xC908 happens up to 130 s. So the enrichment is still 6 counts (0.047 λ) when it stops
   being computed.
2. **The enrichment with the loop held open** (run `after_start_186_open`, hot closed-loop timer
   [0xC4EC] poked to 255). R3b reaches **0 at 96.2 s (Atmr1 about 94)**. The word settles at 0x0080
   from 122.4 s (Atmr1 about 120): row 7, where both cells beside column 7.5625 are 0. So at 186 °F
   the table runs out at Atmr1 = 120 s, and the byte the ROM subtracts runs out at about 94 s. FACT
   (run). The 0x80 low byte is the ROM's rounding, FACT: every interpolation step of UTabLookUp ends
   `ad2w R3a,80` (0x635D), and the middle column step keeps only the rounded byte R3b (0x631E,
   0x6323). From the bytes alone this predicts the run: at column 7.5625 row 6 rounds to 1 and row 7
   to 0, so the value is 256 + f × (0 − 1) + 128 with f the row fraction (nibble × 16 from fn 0xC1F4
   (255,112), (120,112), (60,96)). That gives 0x0180 at Atmr1 60 (run: 62-64 s), R3b = 0 once the
   nibble is 9 or more, i.e. Atmr1 ≥ 94 (run: 96.2 s), and 0x0080 at row 7 (run: from 122.4 s).
3. **The whole-row rule of the ignition-switch design** (`ignition-switch.md`: the smallest Atmr1
   whose row of the startup table is all zero) finds **no end** on ANY1.bin. Row 7 is
   [26, 9, 8, 0, 0, 0, 0, 0, 0, 0], and no other row is all zero. GUM0, HAG0, KIP0 and NAP2 have no
   all-zero row either. LAG0, M3Y and RAT1 have row 7 all zero, which their fn 0xC1F4 ([120, 104],
   [255, 112]) reaches only at Atmr1 = 255. FACT (bytes).

So at 186 °F the ROM's own enrichment is non-zero: it applies through the whole open-loop time
after the start, and would last to Atmr1 ≈ 94-120 s if the loop stayed open.

**Answer for S10.** The build plan's "end" is the ignition switch's `after_start_end`, derived from
fn018 and the startup table by the whole-row rule (finding 3). On ANY1.bin's bytes that rule finds
**no end**, so S10's hot-start order has **no AfterStart**: PowerUp, Prime, KeyOn, Crank, WarmUp,
ClosedLoop. A per-column end (findings 1 and 2) would not fit S10's listed order anyway. It is
94-120 s, so AfterStart would last until the loop closes at 20-25 s, and WarmUp would never be
shown. The ROM fact stands beside the answer: the enrichment is active during all of WarmUp.
Whether the phase model should follow the per-column end instead is a design choice for the owner,
not a ROM fact.

### 11.7 E4 proof P2b: one cell of 0xD0EE at the spark test point

The test point is the one `spark_poke_D0EE` (P2a) used. Plant: 2500 rpm, MAF ad6 0x180, TP ad7
0x180, ECT ad8 0x8C, STI open, HSI 4 low, IDM 300 Hz. Readings sampled at 25 s (runs
`spark_ref_lookups` and `spark_poke_D0EE_cell`; the record is the latest lookup from 25 s on).

| Item | Value | Label |
|---|---|---|
| Ra6, Load 0x0344 | 10000 (2500 rpm), 8835 (0.2696) | FACT |
| Lugtmr 0x0153, [0xCE87] | 1, 1: the blend weight is 1 | FACT |
| R24 | 0x60: R24.0 (WOT) clear | FACT |
| [0x02FB] | 128: the barometer factor is 1 | FACT |
| 0xD0EE lookup | ncols 10, 177 lookups from 25 to 30 s, return address 0x8D57 (call site 0x8D4B-0x8D5A), **row 2.1953 (2 + 50/256), col 5.0898 (5 + 23/256)** | FACT |
| Against the ledger axes (P2c) | RPM 2500 on `axis.rpm` is column 5 + 100/1050 = 5.0952 (Δ 0.005); Load 0.2696 on `axis.load` is row 2 + 0.0196/0.1 = 2.1962 (Δ 0.001) | calc |
| Bilinear weights | (2, 5) 0.7324; (3, 5) 0.1778; (2, 6) 0.0723; (3, 6) 0.0175 | calc |
| Heaviest cell | row 2, col 5 = **0xD107** (0xD0EE + 25), 70 counts | FACT (bytes) |
| Base word | 138 (0.7324 × 70 + 0.0723 × 70 + 0.1778 × 66 + 0.0175 × 68 = 69.25, × 2 = 138.5); SAW 655 µs | FACT (run); calc |
| Poke | 0xD107 70 → 78 (+8 counts) | |
| Prediction | Δword = 16 × w × [0x02FB] / 128 = 16 × 0.7324 = 11.72, ±1 for the ROM's integer steps | calc |
| Result | **word 150, Δword +12**, SAW 578 µs (Δ 77 µs = 3.0° = Δword / 4); the same row and column to 1/256 | FACT (run) |

### 11.8 STO on HSO 9: KOEO with no bench

`any1run` gained `stoh=CH`. It decodes STO from the `hso_log` commands of channel CH in the main
run: level = cmd & 0x10, as `Periph::hso_fire` does, with repeated levels collapsed to changes. The
log limit is raised for every run. Run `koeo_default_hso9` decodes `koeo_default` from both lines.
In 60 s HSO 9 receives 59100 commands with 281 level changes. Both decodes give the same blocks:
fast 591, 211, 225, 395, 262, 655, 565, separator, 125 (the second-third-first order of §9.4), then
slow 159, 121, 522, 535 up to the end of the run (535 is the 539 code cut off by the end of the
60 s run; within 60 s the seven codes come only from the fast block, once its digit order is
undone). The one difference is the reset blip at 0.01 s,
which is 0.01-0.01 s on HSO 9 against 0.01-0.03 s on the latch bit. Run `koeo_default_long_hso9`
(330 s) gives the whole slow output on HSO 9: **159, 121, 522, 539, 226, 565, 556** twice, the
separator, then 512 twice (9.07-249.88 s), as `koeo_default_long` does on the latch bit. FACT: these
are S3's seven codes and the CM code 512, decoded from the line the emulator decodes.

### 11.9 Tool changes and a correction

- `any1run.rs`: `stoh=CH` (§11.8), and `wgap=S`, which lets `watch` print at most once per S
  seconds per PC, with no 40-line cap (§11.6).
- `any1run.rs` `lookups`: the row and column of a table lookup are 8.8 positions, the integer in
  the hook's register and the fraction in the register below, as `tables::TableCursor` reads them.
  The tool read a word at the hook's register, so its earlier `row`/`col` columns were wrong.
  No value in this file or in the draft came from them; the table addresses, column counts and
  callers that §9.6 and the draft cite were read correctly.
- `any1_runs.sh`: the runs of this section.

### 11.10 The new draft entries against the members

From `tools/check_drafts.py` (FACT, bytes):

| Entry | Differs in |
|---|---|
| inj_low_slope, engdisp, min_pip_period, spark_min, spark_max, crank_pips, undsp_on | none |
| inj_high_slope | LAG0, M3Y, RAT1 = 11400 |
| inj_breakpoint | KIP0, LAG0, M3Y, RAT1 |
| rev_cut_period | HAG0 = 1287, KIP0 = 1602 |
| rev_half_period | HAG0 = 1346, KIP0 = 1694 |
| rev_half_hyst | KIP0 = 100 |
| speed_limits | HAG0 [255, 255, 255, 255]; KIP0 [208, 198, 254, 254]; LAG0, RAT1 [208, 208, 255, 255]; M3Y [212, 212, 255, 255] |
| crank_enter | KIP0 = 200; LAG0, M3Y, RAT1 = 720 |
| crank_exit | M3Y, RAT1 = 920 |
| undsp_hyst | KIP0 = 2000; LAG0, M3Y, RAT1 = 1120 |
| inj_slope_trim (renamed) | every member but NAP2 |

`tools/capcheck.py` gives the same verdicts as §10 for the draft with these entries.

### 11.11 The desired idle (EDIS E4 S9 review)

The S9 routines on ANY1's own engine miss two `expect rpm` bands at idle: the cold start's
700-1600 rpm 5 s after a −7 °C start, and the stall routine's 600-950 rpm 5 s after the restart.
This section traces the idle target the ROM sets, so each miss is put down to the ROM or to the
plant.

The routine is 0x916D-0x938C, A9L's Update_Idle desired-RPM part (`tools/align.py`: 0x9179 ↔ A9L
0x592D, 0x9265 ↔ 0x5A09, 0x9388 ↔ 0x5B2D Dsdrpm). Rf6 = 0xCBEA. Sums are in rpm / 8 (R40).

```
R40 = fn 0xC0CE(Rab ECT) + fn 0xC0DE(Rac ACT)                            918B, 9195
    + fn 0xD056(0x0152)                         [if Re8.2]               91A2
    + Bzzrpm [0xCC60] = 25 (200 rpm)            [if Atmr1 Rc0 < [0xCC71] = 5 s]
    + fn 0xCD38(Raa start ECT)                  [if Atmr1 < [0xCC70] = 35 s, R2f.4 clear]
R40 = R40 / 2 into the high byte of a word: rises at once into Desnlo (0x0172), falls through the
      first-order filter 0x6299 with [0xD4D8] = 4096 (A9L's Calc_FFact)
    + Nubase [0xCC5C] = 94 (752 rpm)            [TRLOAD [0xD71D] = 3: the neutral branch]
Dsdrpm (0x0176, byte) = R40 / 2 = desired rpm / 16
```

Inputs are °F / 2, signed (Rab 10 at −7 °C, 95 at 88 °C, in the runs below). FACT (bytes):

| Item | ANY1.bin |
|---|---|
| fn 0xC0CE (ECT) | (127, 41), (108, 0), (85, 0), (60, 44), (45, 50), (10, 69), (−20, 75): +328 rpm at 254 °F, 0 from 170 to 216 °F, +352 at 120 °F, +400 at 90 °F, +552 at 20 °F, +600 at −40 °F and below |
| fn 0xC0DE (ACT) | (127, 27), (100, 27), (83, 0), (3, 0), (−10, 4): +216 rpm at 200 °F and above, 0 from 6 to 166 °F, +32 at −20 °F and below |
| fn 0xD056 (0x0152) | 0 everywhere |
| fn 0xCD38 (start ECT) | 16 everywhere: +128 rpm for the first 35 s at any start temperature |
| Bzzrpm, Bzztm, Tkdtm | 25 (+200 rpm), 5 s, 35 s |
| Nubase, Neu_rpm | 94, 94 (752 rpm) |
| Other adders in the routine | [0xCC62], [0xCC64], [0xCC6E], [0xCC3A] are 0, or gated off by [0xCBEF] = [0xCCAE] = 0; the drive clip Isclpd [0xCC68] = 188 (1504 rpm) is skipped in neutral |
| Exits before the sum | 0x9107: with Re0.3 and Re0.2 both set (the failure-mode flags, aligned names), ISC duty [0xCCBC] = 13763 and Dsdrpm [0xCCBE] = 50 (800 rpm); 0x9172: with Re4.3 set, the target is Rviprpm (0x0214) less Nubase (A9L 0x5929). Re0 and Re4 were 0x00 through the first 8 s of the −7 °C and 88 °C starts |

Runs (`emulator/tests/engine_any1.rs`, ANY1.bin on its own engine, the 4.0 OHV; RAM read from the
emulated module, FACT):

| Moment | Dsdrpm | Desired | Engine | Reading |
|---|---|---|---|---|
| Cranking, −7 °C (Rab 10, Rac 10) | 102 | 1632 rpm (752 + 552 + 200 + 128) | 200 rpm | `any1_desired_idle_is_the_roms`: the byte is the sum from these bytes, within one count |
| Cranking, hot 88 °C (Rab 95, Rac 95) | 77 | 1232 rpm (752 + 0 + about 152 + 200 + 128) | 200 rpm | as above |
| Hot, free running, from about 55 s | 47 | 752 rpm (Nubase alone) | 753 rpm | as above: the engine follows the ROM's target once warm |
| `cold-start.routine` L11, 5.6 s after a −7 °C start | 99 | 1584 rpm, falling from 1632 as Bzzrpm ends at 5 s | 2126 rpm, ISC duty 0.64 | `routines_any1_cold_start` |
| `stall.routine` L22, 5 s after the restart | 70 | 1120 rpm, still falling through Desnlo | 1241 rpm | `routines_any1_stall` |

So:

- **The stall routine's miss is the ROM's.** 5 s after a hot restart ANY1 itself asks for
  1120 rpm (its after-start adders, +200 rpm to 5 s and +128 rpm to 35 s, falling through
  Desnlo's filter), above the band's 950 rpm. The engine runs about 120 rpm above that target.
  (EDIS E4 branch review: 71, 1136 rpm and 1266 rpm before. The plant then stalled the engine
  on its take-off in first, where the mixture went to λ 0.31-0.5 and the plant gave no burn
  below λ 0.5; it now burns a rich charge partly once the engine runs, so the engine pulls
  away and stalls lugging in fifth, as the routine means, and the restart comes later.)
- **The cold start's miss is the plant's.** The ROM's target 5 s after a −7 °C start is 1584 rpm,
  inside the band; the engine runs about 540 rpm above it at the idle-air duty the ROM commands.
  How fast the 4.0 idles cold on a given idle-air duty is the plant's model (its idle air and cold
  friction, INFERENCE), not a ROM fact.
- Warm, the engine settles on the ROM's 752 rpm (Dsdrpm 47).

### 11.12 The closed-loop chain as the ledger declares it (EDIS E4 S10)

The ledger's `[phase] chain` is the chain of §9.5 read instruction by instruction (linear
disassembly of ANY1.bin, `eec-dis ANY1.bin 7318 40`, FACT). 0x7318-0x7320 look up table 0xCA48
(`ad3w R38,Rf4,0x582`; `call 62fa`) into R40; 0x7323 clears R98.2; each test below that fails
jumps to 0x7386, which sets R98.2 again. Compares are byte compares; `jc` after `cmpb a,b` is
taken when a ≥ b (carry = no borrow).

| Address | Test (loop stays closed when) | Chain item |
|---|---|---|
| 0x7326 | `jb B0,R24`: WOT R24.0 clear | `throttle`, clear `ram.wot` |
| 0x7329 | `jnb B2,Ref`: Wrmego set | `warm_up`, need `ram.wrmego` |
| 0x732C | `jnb B6,R25`: Chkair set | `air`, need `ram.chkair` |
| 0x732F | `jb B2,Re7`: Hspflg clear | `limiter`, clear `ram.hspflg` |
| 0x7332 | `jb B0,Re7`: Fofflg clear (the vehicle-speed limiter, §11.3) | `limiter`, clear `ram.fofflg` |
| 0x7335 | `jb B1,Re9`: Ldflg clear | `lugging`, clear `ram.ldflg` |
| 0x7338 | `jb B5,Re1`: Re1.5 clear. 0x89A7-0x89DE: when [0xD700] is non-zero, Re1.5 is set if one of the counters 0x0262-0x0265 (two, three or four of them as the byte [Rfe+0xF] asks: 4, 6, 8) is above [0xD6FF] = 180, else cleared | `other`, clear `ram.count_over` |
| 0x733B | `jb B7,Rdd`: Rdd.7 clear. 0xA367-0xA37D: set when Ra9 (vehicle speed, 0.9 per Hz) is above [0xC56D], cleared when it is below [0xC56C]; both 255 in ANY1.bin, so it is never set there | `other`, clear `ram.high_vss` |
| 0x733E-0x7349 | while Re5.7: 0x015C < [0xC4FC] (`jc`) | `high_load`, `ram.hltmr` lt `scalar.hl_time_ect` |
| 0x734B-0x7352 | while Re5.6: 0x015C < [0xC4FD] (`jc`) | `high_load`, `ram.hltmr` lt `scalar.hl_time_rpm` |
| 0x7354-0x735B | while Re5.5: 0x015C < [0xC506] (`jc`) | `low_load`, `ram.hltmr` lt `scalar.ll_time` |
| 0x735D-0x7362 | Rae ≥ [0xC56B] (`jnc`) | `pips`, `ram.ppctr` ge `scalar.pipnum` |
| 0x7364-0x736F | while Re8.2: 0x0152 ≤ [0xCC59] (`jgtu`) | `closed_throttle`, `ram.ctntmr` le `scalar.ctntmr_max` |
| 0x7371-0x737A | when 0x0275 is non-zero, R40 = 0 | not declared (below) |
| 0x737C-0x7384 | 0x0154 ≤ [0xC507] (`jleu` to 0x7389) | `other`, `ram.ct_count` le `scalar.ct_count_max` |

The operands the ledger adds (FACT from the code; 0xA0BA-0xA140 and 0x728E-0x72B1 by the same
linear disassembly):

- Re8.2 (`ram.ctntmr_on`) is cleared at 0xA105 on every pass and set at 0xA11D when ECT Rab is
  above [Rfe+3], APT is negative (Rd0.7: closed throttle), Re7.7 is clear and R24.1 is set. The
  same pass clamps 0x0152 (`ram.ctntmr`, A9L's Ctntmr by its place in the chain: INFERENCE for
  the name) to [0xCC59] + [0xCC5A] (0xA126-0xA139). [0xCC59] is 255 in all 8 members.
- 0x0154 (`ram.ct_count`) is cleared at 0xA0DD unless R26.6, Rd0.7 (closed throttle) and Re2.1
  (Ra6 below its threshold, 0xA0BA-0xA0BF) are all set. [0xC507] is 255 in all 8 members, so the
  byte never exceeds it.
- 0x0275 is ramped at 0x728E-0x72B1: up by [0xC51D] to 0x80 while Rec.0 (A9L's Mfa_on, the same
  bit) is set, down by [0xC51C] to 0 while it is clear: A9L's Mfamul role (INFERENCE).

The 0x7371 test is left out of the chain. Its second operand, R40, is a scratch register the
ROM loads from a lookup of table 0xCA48 just before the chain; between passes R40 holds other
values, and a chain item compares stored values. Table 0xCA48 (10 columns by 8 rows, 80 bytes: the
lookups record of a 3 s run gives 10 columns and rows to 7) is all zero in ANY1, GUM0, HAG0, LAG0,
M3Y, NAP2 and RAT1, so there the test never opens the loop; KIP0's is not. When it fires, R98.2 is
set while every declared item passes, and the phase reads Open loop with the reason Other.

Runs (`emulator/tests/key_any1.rs`, FACT):

- **Hot start on ANY1's own engine** (186 °F, key On 2 s, then Start):
  - the phases are PowerUp, Prime 0.115 s after the on edge, KeyOn at 1.006 s, Crank at 2.521 s,
    Underspeed at 2.711 s and WarmUp at 2.953 s;
  - read every 1 ms against the §11.5 limits in the image (Ra6 320, 1200 and 1200 + 1400; 4 PIPs):
    Cranking and Underspeed are set with Ra6 0 before the module has an RPM; Cranking clears with
    Ra6 1964 (491 rpm), Ectcnt 8 and the fourth PIP (Pipcnt Raf 3 on the read before); Underspeed
    clears with Ra6 2712 (678 rpm), above 2600;
  - ClosedLoop comes at 22.007 s, 19.3 s after the crank ends, when Atmr1 reaches 20 (the hot band);
  - there is no AfterStart (§11.6).
- **The other members' hot starts** (the same run): GUM0, HAG0 and NAP2 as ANY1 (closed loop at
  22.0 s); KIP0 closes at 17.0 s; LAG0, M3Y and RAT1 go from Underspeed to AfterStart (their
  row 7 is all zero, reached only at Atmr1 255, §11.6) and close the loop at 17.0 s.
- **Run `hltmr_step` in a session** (no plant, the run's inputs): Re5.6 is set at 37.06 s and the
  loop opens at 47.88 s, with 0x015C at 88 against [0xC4FD] = 88. In the run itself the 2 s
  samples show R98 0x05 at 48 s.
- **The mid-pass clear.** R98.2 is clear between 0x7323 and 0x7386 on every pass. Sampled every
  1 ms, the flag alone read closed loop for one sample eight times in the 19 s of warm-up, and
  twice in the high-load open loop's first 0.5 s. The phase model therefore reads closed loop only when R98.2 is clear
  and every declared chain item passes. The dashboard's `closed_loop` reading (the CLOSED LOOP
  lamps, the status bar's CL/OL, the session's readings and the routine signal `closed-loop`)
  uses the same rule (EDIS E4 branch review), so the lamps and the phase agree on every sample.

### 11.13 Stoichiometry (EDIS E4 branch review)

| Item | ANY1.bin | Evidence | Label |
|---|---|---|---|
| Stoichiometric A/F | 14.64: the immediate 0x117C = 4476 = 2^16 / 14.64 (`scalar.stoich`) | listing: `ml2w R40,117c` at 0x7ABF, `divw R40,[R16+360]` at 0x7AC3 (on overflow `ldsbw R40,ff`, 0xFFFF), `ml2w R40,[R16+704]` at 0x7ACD, `shldw R40,5` at 0x7AD2: A9L's Sub21 4C68 base-fuel multiply (`a9l-tables-and-idle.md` 411-421), the same bytes with ANY1's RAM operands. File offset 0x5ABF holds `6D 7C 11 40` in all eight members (ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1) | FACT |

The Dashboard's Target AFR is Lambse1 × this value, and the λ tables offer the AFR view with it.


### 11.14 After KOER: the strategy starts over; the air-charge step; routine timing (EDIS E4 leftovers)

Traced on the running-KOER path of the UI (`machine::tests::the_koer_routine_runs_on_a_running_any1_in_the_ui`:
Engine, Start, 6 s, the built-in `koer.routine`), with breakpoints and the trace ring on the UI's
machine. The logs are in [`tools/runs/koer-restart/`](./tools/runs/koer-restart/README.md).

**The restart after STI opens is the strategy's own (FACT, run and listing).**

| Step | ANY1.bin | Evidence |
|---|---|---|
| Self-test executive | `scall 246b` loads its state from RAM: the state number from `[R72+0x79]` (0x01F9) and a counter from `[R72+0x62]` (0x01E2, into R18), then dispatches through the word table at 0x26B8 (`push [R3a+26b8]; ret` at 0x244F) | `restart-state-27-count.txt`: R72 = 0x0180 |
| STI opens | Re7.1 clears 23 ms later and the state goes 23 → 27 (entry 27 = 0x422B); the counter at 0x01E2 starts at 0 and counts at about 8 Hz (0x00 at +0.02 s, 0x21 at +4.14 s) | `restart-state-27-count.txt`, sampled every 2000 states |
| State 27 | `cmpb R18,2; jnc 4238` (below 2: wait), `cmpb R18,20; jgtu 423a` (above 0x20: restart), else `jb B1,Re7,423f` (STI grounded again within the window: back into the test) | listing 0x422B-0x4251 |
| Restart | 0x423A `an2b Re9,df`, then 0x44A3: `di`, SP = 0x0900 (`ldw R10,900`), `call 3b5a`, `call 2032` (clears 0x0024-0x06FF, the reset's own clear at 0x203D-0x2046), then `jump 21e2` into the key-on path | listing 0x44A3-0x44C6; `restart-trace.txt`, the trace ring at the breakpoint 0x2032 |
| Not the harness | no watchdog reset, no power cycle, the module stays powered; KAM (0x0700-0x07FF) is outside the clear | `restart-trace.txt`; the test's assertions |

So about 4.1 s after STI opens (4.04 s on the grid-polled timing, 4.15 s on the earlier one)
Putmr goes back to 0 and the phase reads Power-up, Prime, then Crank, with the engine still
turning at idle. The restarted strategy fuels as at a start (Re2.7 set by the init, no RPM yet):
the crank pulse is 23.5 ms, and the phase stays Crank for about 0.5 s with the engine above
600 rpm (the test pins Crank above 600 rpm; up to 789 rpm on the grid-polled timing). The
mixture goes to λ 0.1-0.2. Whether a real
4.0 OHV dies there or catches is INFERENCE: the plant's rich limit (`engine::mixture_efficiency`)
decides it, and it was not tuned for this. On the grid-polled timing the engine stops 0.3 s
after the restart (`final-timing.txt`: Crank from 4.14 s, λ 0.10-0.17, the plant Off at
4.34 s); on the earlier timing it dipped to 472 rpm and recovered.

**The air-charge step 62 s after STI is grounded is the strategy's own race (mechanism FACT, run and listing).**
On the earlier timing Archg (0x033A) stepped from 4661 to 12342 for one pass (Load 5109 to
13529), with MAF (0x0338 = 59), A/D 6 and the plant's RPM steady. The chain (logs
`archg-step-trace.txt`, `archg-branch-per-pass.txt`, `air-sum-pip-stamps.txt`,
`air-stamp-writes.txt`, `hsi-edges.txt`, `hsi0-entries.txt`):

1. Archg is the MAF charge 0x0340 (`ldw R38,[R76+c0]` at 0x66B3, `stw R38,[R76+ba]` at
   0x66CA; every pass took this branch), a lag filter of the raw charge 0x033E
   (0x5CA6-0x5D17). The raw charge stepped 4696 → 26609, so the filtered one 4661 → 12342.
2. 0x033E = 0x034E + 0x033C, where 0x034E sums MAF × time since the last stamp 0x034C
   (`ml2w R50,[R76+d6]` ... `stw R52,[R76+ce]` at 0x5D23-0x5DB0, the time in 0x0356 from
   `sb3w R50,R52,[R76+cc]` at 0x5C67).
3. A PIP edge was captured at timer 0x0733 (state 489969235; the HSI0 entry ran 15 µs later).
   The HSI0 handler (vector 0x201E → 0x48CD) found Rdb.0 set and returned without taking the
   capture (`jnb B0,Rdb,48e0`, else `ret` to 0x4C97 at 0x48DC-0x48DF). Rdb.0 is set at 0x4A24
   by the HSO1 handler (vector 0x201A → 0x4970) when it loads an HSO time (`ad3w Re,R92,R50`,
   `ldb Rd,2a`); Rd8.3, set at 0x4A5E, is the same timed output in progress. That output is the
   self-test's pulse train (FACT, listing): the code sender's pulse step (0x2542-0x2569, after
   the digit sender 0x250C of §9.4) sets Rd8.5 and R2b.2 at 0x2566-0x2569, and the STO line
   routines at 0x372B-0x3739 (Rd8.7 or Rd8.6 with R47.7, the bit HSO 9 copies) set R2b.2; the
   HSO1 handler tests both at 0x4A3E-0x4A5E. The interlock was on as the self-test state went
   20 → 21 (`archg-branch-per-pass.txt`); that state 21 is the dynamic-response prompt is
   INFERENCE (the usual KOER sequence, §9.4).
4. 1.35 ms later the HSO1 handler cleared both (0x49E2, 0x49EC), found no HSI0 interrupt pending
   (`jnb B7,R9,4b4f`: it had been taken), and summed the air up to its own entry time
   (`stw R6,[R74+c8]`, then `ldw R52,[R74+c8]; call 5c59`): 0x034C = 0x096E.
5. The deferred PIP was then handled (0x48E0) with its capture: R80 = 0x0731 (the HSI time less
   2, 0x48ED-0x48F5), 0x0731 − 0x096E = 64963 as an unsigned word, so 0x034E took 29944 counts
   (about 12 times one PIP's) and the raw charge stepped.

The emulator's part is only when the edges land: the HSI0 entry, the pending bit and the
capture behave as `periph.rs` models them (SM 5-12 to 5-15), and the ROM's own interlock decides
the rest. Whether a real module sees the same step depends on a PIP edge falling inside the
interlock window, as here (INFERENCE). Whether it happens in a run depends on where the PIP
edges fall: the richest fuelled λ before the goose was 0.49 on the branch review's timing, 0.69
on one grid-polled timing during this work and 0.32 on the final one (the test prints it and
does not pin it).

**Routine timing and slice size (FACT, tests).** The emulator itself does not depend on how a
run is sliced: `a_routine_runs_the_same_in_any_slice` (below) ends with the same state count,
PC, RAM 0x0000-0x0FFF, engine RPM bits and log times in 20,000-, 33,333- and 100,000-state runs,
and a one-off run of ANY1 from the key for 10 s, compared every 0.5 s, agreed the same way. A
routine's steps act when it is polled, and the UI polled it wherever a run stopped (a frame's
budget, a 20 ms slice counted from that point), so a step moved by up to a slice and the engine
and module went on differently (in the UI's frames shot 87's engine stopped where the 20 ms
test's ran on). The UI now polls a routine on a fixed 20 ms grid from its start
(`RoutineClock`): a run is cut at the next grid point and the routine is polled at the first
instruction boundary at or after it. `a_routine_runs_the_same_in_any_slice` runs a routine in
20,000-, 33,333- and 100,000-state runs and gets the same machine; with the old polling it
differs. The routine is told the grid point's time, not the instant the run stopped after it,
with a slack of 1 ns on its deadlines (`RoutineHost::poll_slack_s`, 0 on every other host), so
a wait of whole grid steps ends on its own point (`wait 30` from 0.02 s ends at 30.02 s), and
other waits at the first point after them.
