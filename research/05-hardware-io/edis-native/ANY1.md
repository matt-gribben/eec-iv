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

Section 8 closes these points; the draft ledger is
[`../../09-calibrations/58665f2f/ledger-draft.toml`](../../09-calibrations/58665f2f/ledger-draft.toml).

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
| 12 | EVP | the KOEO EGR check passes [0x0114] with code pair 328/334 or with 335, chosen by Rdc.6 and Re6.6 (0x38FF-0x3914) | FACT (codes); EVP against PFE by calibration is INFERENCE from the two code sets |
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
| lso:2 | R46.2 | duty from the EGR loop 0x49A3-0x49D9; OCC 558 (0x3A61) | EVR | FACT (code); INFERENCE (name from code 558) |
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
| hsi:7 | IDM | handler 0x44CA, only with R4F.4 (type ≥ 4). It measures each pulse and compares it (tolerance [0xD7D2] = 53 ticks, 127 µs) with the table 0xD7BE: 511 µs (normal firing, 0x452F), then 1536, 511, 768, 511, 511, 1025 µs (index into a diagnostic table, 0x4535-0x4540), then 130 µs (0xD7CC: sets R2B.0, 0x4547-0x4551) | FACT. That 511 µs is the per-firing pulse agrees with `../edis.md` §7 (512 µs); the other widths are the module's diagnostic codes that `../edis.md` §7 calls UNKNOWN: now FACT as the ROM decodes them, their meanings UNKNOWN |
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
| Bank and EGO | two HEGOs (ad11, ad4) and two injector channels with per-bank fuel and lambda | INFERENCE: ch6 is the bank of EGO1 and ch7 the bank of EGO2, three cylinders each. The draft gives `injector_banks = [0, 1]`, not the edis-native draft's `[0, 0]` |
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
  VET1, CZAW0 and DZA1 were computed the same way and are unchecked.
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

Same method and run script as §8. The draft ledger that carries these values is
`research/09-calibrations/58665f2f/ledger-draft.toml` (§10). Code meanings are quoted from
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
  reordered digits). The reason (the low BCD byte sent first) is INFERENCE.
- **KOEO bench that passes** (111, separator, 111; run `koeo_pass`), each item with the run that
  fails without it:

| Item | Without it | Label |
|---|---|---|
| STI grounded (HSI 3 low) | no self-test | FACT |
| HSI 4 (A/C) low | 539 (`koeo_ac_on`) | FACT |
| MAF (ad6) below 20 counts ([0xD874] = 1280 at 0x389F, R7E = 0xD80F) | 159 (`koeo_maf_7b`) | FACT |
| NDS (ad10) 256 counts | 522 at 512 (`koeo_ad10_200`) | FACT |
| OCC on ad3: 256 counts plus 48 per output on among LSO 7, LSO 2 and BIDI 1 | 565 and 556 (`koeo_no_occ`) | FACT that the check needs it; the model is INFERENCE |
| FPM (port 0x0930 bit 3) follows LSO 7 | 543 (`koeo_no_fpm`) | FACT; the mirror is INFERENCE |
| IDM: pulses whose high time is inside 130 ± 127 µs ([0xD7CC] = 54, [0xD7D2] = 53 ticks; 2 kHz square wave) | 226 (`koeo_no_idm`; a 1 kHz wave fails too, `koeo_idm_1k`) | FACT |
| KAM kept over a key cycle | 512 (`koeo_default`) | FACT |
| port 0x0930 bit 1 (octane) clear | 341 (`koeo_port930_02`) | FACT |
| BP wave on HSI 2 | not needed (`koeo_bp_wave` = `koeo_pass`) | FACT |

  Every other A/D channel passes at 512 counts with VCAL 512. With no bench at all
  (`koeo_default`, STI grounded only): 159, 121, 522, 539, 226, 565, 556, separator, CM 512.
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
| other | Re7.0, Re1.5, Rdd.7; 0x015C against [0xC4FC], [0xC4FD], [0xC506]; 0x0152, 0x0275 and 0x0154 against [0xC507] = 255 | FACT (code), names UNKNOWN |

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
| qclol, qtpclol, hltmr, hltmr_off, ol_time | absent | FACT: the chain 0x7323-0x7386 (every test listed above) has no load window, TP threshold or high-load timer, unlike A9L 0x41FF-0x42A0. In their place ANY1 tests Fofflg Re7.0 (speed limiter, aligned A9L 0x418F), Re1.5 (0x89A7-0x89DB: counters 0x0262-0x0265 against [0xD6FF], as many as PIPsC asks), Ecadq2 Rdd.7 (aligned A9L 0x62D9), Ctntmr 0x0152 against [0xCC59] when Re8.2, 0x015C against [0xC4FC], [0xC4FD], [0xC506] under Re5.7, .6, .5, Mfamul 0x0275 with the table 0xCA48 result (0x7318-0x7377), and 0x0154 against [0xC507] |
| chkair, hspflg, ldflg | R25.6, Re7.2, Re9.1 | INFERENCE (names, aligned); FACT that the chain tests them |
| ppctr, pipnum | Rae, [0xC56B] = 1 | FACT |
| cthigh, ctlow, cl_timers | [0xD713] = 75, [0xD714] = 30, 0xC4EC × 5 | FACT |
| fn018, startup_table | fn 0xC1F4 (Atmr1 to rows), table 0xC908 | FACT (§9.6; A9L's Fn018 is the Atmr1 normaliser of its startup table) |
| iscflg, vip, fmem, warm_up, kam_error | 0x0177, R2A, Re0, R25.1, R28.7 | VIP FACT (§9.4); the others INFERENCE (aligned names) |

The draft does not declare `phase`: GUFB's phase logic needs the eight absent roles, so the
capability needs a format change (those roles optional, ANY1's own chain items as new roles) and
an emulator change (a phase model that follows ANY1's chain).

### 9.6 Definition entries

- **Spark.** One call site 0x8D4B-0x8D5A (10 columns) reads four 8 × 10 tables 80 bytes apart;
  Ra0 = fn 0xC238 (RPM × 4) and Ra2 = fn 0xC268 (Load), set at 0x8A80-0x8A91 (FACT):

| Table | Read at | Use | Scale | Proof |
|---|---|---|---|---|
| 0xD09E base | 0x8C8F | unsigned, added in quarter-degrees; weight 1 − Lugtmr / [0xCE87] | 0.25 ° | run `spark_poke_D09E`: +4 counts on every cell leaves 0x0258 at 138 (Lugtmr = 1 = [0xCE87]) |
| 0xD0EE load management, sea level | 0x8C5F | sexb, × 2, × [0x02FB] / 128 | 0.5 ° | run `spark_poke_D0EE`: +4 counts moves 0x0258 from 138 to 146 (2 °) at 2500 rpm part throttle |
| 0xD13E load management, altitude | 0x8C77 | sexb, × 2, × fn 0xCF8C (Bp) / 128 | 0.5 ° | fn 0xCF8C is 0 in ANY1.bin; `spark_poke_D13E` leaves 138 |
| 0xD18E EGR adder | 0x8CB5 | unsigned × [0x0228] / 64 | 0.25 ° per unit EGR | A9L's 0x9664 code shape (5769-577B) |

  The blend R42 = base + (LOM − base) × Lugtmr / [0xCE87] is 0x8C94-0x8CAC (FACT). The other
  spark tables (0xD26C gated, 0xD234 7 columns with ACT, 0xD1FC, 0xD1DE) are not drafted.
  Axes: RPM [750, 1000, 1250, 1500, 1950, 2400, 3450, 4500, 4750, 5000], Load [0.10, 0.175,
  0.25, 0.35, 0.45, 0.55, 0.65, 0.75] from the normalisers (INFERENCE by the format's rule).
- **Functions drafted:** 0xC238 and 0xC268 (normalisers), 0xC02A MAF, 0xC2D8 thermistor,
  0xCB78 injector offset, 0xCCFC ISC flow (desired air 0x034A to duty Rb2, 0x96C8), 0xCF8C
  altitude weight. All references equal the bytes (`tools/check_drafts.py`).
- **Fuel tables** (each 8 × 10, read through UTabLu16 0x62EE; the column is fn 0xC22C of an
  ECT/ACT blend 0x76CF whose ACT weight is 0 in all three uses, so ECT):

| Table | Read at | Rows | Use | Proof |
|---|---|---|---|---|
| 0xC958 open-loop λ | 0x744C | fn 0xC284 of Perload 0x0348 | base open-loop λ, cell / 128 (A9L's Sub13 shape, A9L 0x4552 table 0x9BF0) | FACT, run `fuel_poke_C958`: +8 counts raise Lambse1 by 2048 (8/128) |
| 0xC908 startup enrichment | 0x7489 | fn 0xC1F4 of Atmr1 | subtracted from the open-loop λ at 0x748C | FACT, run `fuel_poke_C908`: +8 counts lower Lambse1 by 2048 |
| 0xCAE8 | 0x8018 | fn 0xC268 of Load / 16 | × fn 0xCB38 byte (0x801B); A9L's ECT_fuel 0x9D38 | FACT (routing); role and units INFERENCE |
| 0xCA98 | 0x8034 | fn 0xC268 of Load / 16 | × [0xC543] / 2 into Aisf 0x0250; A9L's 0x9CE8 | FACT (routing); role and units INFERENCE |

- **Idle table** 0xC6F2, 5 × 5, UTabLookUp at 0x7122: columns fn 0xC6A6 of Atmr3 0x015D, rows
  fn 0xC68E of air mass R9E; it multiplies the result of table 0xC70B (0x7125) into 0x0310
  (FACT, routing; aligned with A9L's ECT_AM_Mult call, whose inputs differ). 0xC70B (5 columns,
  0x70FC: rows and columns from fn 0xC672 of R3E and of the blended temperature 0x031A) and the
  other spark tables are not drafted.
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
| am_isc_norm, atmr3_isc_norm, ol_lambda, startup_enrichment, isc_multiplier | every member but NAP2 |

The four automatic members' RPM and Load normalisers differ, so the axis breakpoints the draft
gives are wrong for them: a definition for those images needs per-member axes, which the format
does not have (ledger-format.md: reference data are FACT for one image only).

## 10. The draft ledger and what E4 needs

`research/09-calibrations/58665f2f/ledger-draft.toml` is a complete draft in the house style,
every value labelled and sourced. `Registry::load_dir` and `gen.py` read only
`<folder>/ledger.toml` and `<folder>/group.toml`, so the stub `ledger.toml`
(`capabilities = []`) is still what loads.

**Validation** (FACT, logs in the session scratchpad: `capcheck_final.txt`): a copy
with the `# proposed` lines removed, in a folder with a `code.sig` made by `tools/mksig.rs`, was
loaded by the emulator's own `Registry::load_dir` (scratch `ledgercheck`), declaring one
capability at a time. With the draft in the worktree, `cargo test --test ledger_catalogue --test
ledger_format` passes (3 and 19 tests) and `gen.py . --check` reports the catalogue unchanged, so
nothing picks the draft up.

| Capability | Loader | Status |
|---|---|---|
| definition, cal, labels, key_cycle | accepted | ready |
| bench | accepted | needs an emulator change: the session bench (`harness.rs` `A9lBench::update`) drives only OCC and FPM and starts from every HSI line high, so KOEO would post 226 (no IDM) and 539 (A/C high) |
| self_test | "self_test needs self_test.sto naming a signal on an lso pin" | needs a format change (STO on an hso or port_out pin) and an emulator change (decode from HSO 9; fast-block digit order) |
| dashboard | "dashboard needs readings.fuel_in_sync", "dashboard needs readings.closed_loop" | needs a format change (fuel_in_sync optional; an inverted flag for closed_loop) |
| engine | needs bench and dashboard; "signal.spout on an hso pin" (the E4 proposal's rule, the signal named by `output`, covers it); "signal.isc on an lso pin"; "signal.am1/am2 on an bidi pin"; "signal.tar/sccs on an ad pin"; "plant.inputs.tar_counts/sccs_counts" | needs format and emulator changes |
| phase | not declared | needs a format change (eight GUFB roles absent, ANY1's own chain items as roles) and an emulator change (a phase model for ANY1's chain), §9.5 |

**Format changes** (each marked `# proposed` in the draft):

1. `[plant.ignition] edis_from` and the selector rule `byte ≥ edis_from` (the E4 proposal).
2. `self_test.sto` (and a `mil`) on an `hso` or `port_out` pin.
3. `readings.fuel_in_sync` optional; `readings.open_loop`, or an `invert` on a flag reading, for
   closed_loop.
4. `engine` row: `isc` on an `hso` pin (a duty on HSO 8), `am1`/`am2` on any output pin (LSO 0 and
   port 0x092F.4 here), `tar` and `sccs` optional with their `plant.inputs` counts.
5. `[plant] injector_cylinders` (cylinders per injector channel: [3, 3]).
6. `[bench] koeo_hsi_low` (HSI lines held low on the bench) and `koeo_idm_half_period_states`
   (the KOEO IDM heartbeat).
7. Per-member axes, or a per-member definition, for the four automatic images (§9.7).
8. `[phase]`: clflg, egosss, egocl1, qclol, qtpclol, hltmr, hltmr_off and ol_time optional, and
   roles for ANY1's own chain items (§9.5).

**Emulator changes for E4 with ANY1** (the build list):

1. Ignition selection by `edis_from`; SAW on HSO 5 (`plant.ignition.output` names the signal).
2. Bank-fire fuel accounting: each pulse on a channel fuels `injector_cylinders` cylinders, and
   every pulse counts (ANY1 fires each channel once per revolution; `engine.rs` takes the latest
   pulse of each channel as one cylinder's fuel per cycle).
3. ISC duty read from HSO 8's high time over its 160 Hz period (today an LSO duty).
4. Thermactor air from the profile's AM pins wherever they are; ANY1 has no AM test on any member.
5. Bench: IDM heartbeat on HSI 7 (2 kHz), HSI 4 low, and STI on HSI 3, from the profile.
6. STO decode from HSO 9 (or port 0x092F.5) and the second-third-first fast-block order.
7. Dashboard: open-loop flag inverted; no fuel_in_sync; `synced` is not meaningful (R2E.6 is
   never set on an EDIS PIP).
8. Barometer: no BP wave needed; Bp is inferred at WOT and kept in KAM.
9. Plant A/D map without TAR and SCCS; EGO1 = ad11 (bank 0), EGO2 = ad4 (bank 1), inverted as on A9L.
10. A responding engine plant for KOER (412 and 538 with a scripted RPM).
11. A phase model that follows ANY1's closed-loop chain (§9.5) instead of A9L's.
