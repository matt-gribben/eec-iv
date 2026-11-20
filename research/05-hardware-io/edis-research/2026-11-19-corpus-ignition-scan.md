
# EEC-IV public corpus: ignition type (TFI or EDIS) and cylinder count by strategy group

Nothing in the repo was edited. All tools and data are in the scratch area. S = /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis

## Bottom line
- **EDIS-4 strategy:** one natural image, **GHAJ0/ANTI** (4 cylinders, ignition-type byte = 4, SAW on HSO ch8).
- **EDIS-6 strategies: there are several:**
  - **ANY1** group (8 catch codes, SAW on ch5);
  - **VET1** (SAW on ch8);
  - **CZAW0** T4J1 and W4D2 (SAW on ch8).
- **EDIS-8:** CZAJL/DZA1 (SAW on ch8).
- **TFI strategies that carry dormant SAW code:** about 30 images in 10 groups have the SAW routine disabled by a calibration byte. Flipping that byte produces a SAW in the emulator. This was tested on C1A1, M0M2 and A9L.

## Strategy ids
- The ids below and in `bases.tsv`, `cyl.tsv` and `sweep_*.tsv` are identity scheme 3 keys (here `v3-` and the first 8 hex digits; in the TSVs the full `v3-` key, as the tools in `tools/` now print it).
- The scan printed the unversioned ids of the first identity commit (d416d81). Each was replaced by the scheme 3 key of the same image, looked up by path in `emulator/tests/data/identity-golden.tsv`. FACT: the 113 images fall into the same 53 groups under both, one old id to one new id. Every other column is the scan's output, unchanged.

## How the evidence was gathered (scratch crate S/edisscan, depends on the emulator by path)
- **Walked-code listings.** One listing per strategy id, 53 ids, from `identity::code_map`. Files: S/lst/<id>.lst, with members in S/groups.tsv.
- **Constant scans.**
  - Grep of the walked code for the SAW arithmetic.
  - Raw-byte scan of every ROM (S/raw.py) for `65 04 06` (ad2w 0x604), `89 04 07` (cmpw 0x704), `ab 6a` (0x6aab), `fe 6d c0 ff`, `fe 6d 99 f9` and `a1 04 05`.
- **Dynamic sweep.**
  - Every image was run with a 50 % PIP square wave on HSI0 at 2, 3 and 4 PIPs/rev (1500 RPM), plus 2/rev at 3500 RPM, all A/D inputs at 0x200.
  - HSO pin events from the last second were summarised. Files: S/sweep_*.tsv, classifier S/classify.py.
  - Detailed traces come from S/edisscan/target/release/pipsim. Its options are `poke=ADDR:VAL`, `trace=CH`, `watch=PC:REG`, `rising`, and `ad=CH:VAL` (which sets one A/D channel).
- **Cylinder count.**
  - Most strategies share Ford's RPM-constant table: hi words `fa02 fc01 7d01`, lo words `80f0 55a0 4078`, i.e. K = 50 M, 33.3 M and 25 M for 4, 6 and 8 cylinders.
  - The 2.0 µs-tick builds use a ×1.2 variant: `9303 6202 c901`.
  - The code reads it as `[Rx + table − 4]` with Rx = PIPsC. S/cyl.tsv records the index value at run time.
- **Ignition-type and HDRES bytes.** These were read through the base registers the strategy sets up after 0.5 s (S/bases.tsv, S/ign.py).
- **Cross-check on cylinder count.** The dynamic injector count matches PIPsC wherever both exist. Examples: 6 sequential injector channels in GSALI M2Y, W1M, VET1, T4J1 and P5X0; 8 in X2P, E1X, DZA1, HUG2 and GUFB.

## Classification table
- PIPsC is the run-time index into the RPM table, which equals the number of cylinders.
- Ign type is the strategy's byte that gates the SAW path. The value 4 is FACT: it selects the 0x604 path.

### A. SAW emitted in the run (EDIS)

| Strategy id | Members | Vehicle / engine | Cyl | Ignition | Evidence | Confidence |
|---|---|---|---|---|---|---|
| v3-39262206 | GHAJ0/ANTI | Escort RS Cosworth 2.0 turbo I4 (INFERENCE, weak: catalog README / MANIFEST) | 4 (FACT: idx 4 at 0x8cb6/0x90a0; PIPsC byte [0xcf4a] = 4) | **EDIS** | Type byte [0xcf36] = 4 sets R93.2 (0x5ffb-0x6007). SAW on ch8. One pulse per PIP: 847 µs at 900 RPM, 1054 µs at 2500 and 4500 RPM. | High that it is EDIS-4 code. Caveats in "ANTI caveats" below. |
| v3-58665f2f | ANY1/ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1 | UNKNOWN. INFERENCE (general knowledge only, not in the repo): a US 6-cylinder EDIS-6 application, e.g. the 4.0 OHV. | 6 (FACT, all 8: idx 6 at 0x6c9e) | **EDIS** | Type byte [0xd712] = 4 in all 8. Decode at 0x25e3-0x2613 sets R4f.4 for type 4. SAW on ch5. Two bank-fire injector channels (ch6/ch7). | High |
| v3-50a1cbf8 | VET1/VET1 | UNKNOWN | 6 (FACT: idx 6) | **EDIS** | Type byte [0xc9fe] = 4 sets R93.2 (0x6006-0x6012). SAW on ch8. Six sequential injector channels (ch0-5). | High |
| v3-e708e5b1 / v3-8c36ca25 | CZAW0/T4J1; CZAW0/W4D2 | UNKNOWN | 6 (FACT: idx 6) | **EDIS** | No ignition-type guard found before the SAW path; SAW observed on ch8. W4D2 is a 2.0 µs-tick build (×1.2 clock). Six injector channels. | High |
| v3-ca477338 | CZAJL/DZA1 | UNKNOWN | 8 (FACT: idx 8) | **EDIS** (EDIS-8) | SAW on ch8. 2.0 µs-tick build. +2048 µs adder enabled. Eight injector channels. | High |

### B. SAW code present but disabled by calibration; SPOUT in the run

| Strategy id | Members | Vehicle / engine | Cyl | Ignition | Evidence |
|---|---|---|---|---|---|
| v3-2c550ab8 | GUFB A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z; openeec A9L; dantob 0A9L; kvitek A9L | Mustang 5.0 (FACT: GUFB.xdf header) | 8 | TFI | Hphidres [0x9449] = 0 in all 10 ("HP_HIDRES - Used for an EDIS conversion", GUFB.xdf). SAW path at 0x2aec-0x2b4b. ch5 SPOUT at 50 % duty. |
| v3-d444a58c | GUF1 A9P, A9T, C3W, C3W1 | INFERENCE: Mustang family | 8 | TFI | Same guard `cmpb R0,[Rf8+19]` at 0x2ae6; [0x9431] = 0. |
| v3-deefb637 | GUFA A9S, 8LD | INFERENCE: Mustang family | 8 | TFI | [0x9435] = 0 |
| v3-e449c592 | mercury64 A9L2 | Patched A9L | 8 | TFI | [0x9449] = 0 |
| v3-33f9f624 | GURE C0S, L0E1 | UNKNOWN | 6 | TFI-type (SPOUT ch5, about 71 % high at 2/rev) | Guard `cmpb R0,[Rf8+15]` at 0x4558; [0x920f] = 0 |
| v3-11d333f8 | GSALI M2Y, X1A2, Z1Z2, X2P (+ KID2 copies) | UNKNOWN | 6, except X2P = 8 | SPOUT ch8 | Type byte [0xc862] = 3 (X2P: 1). Path gated at 0x604c-0x6055. |
| v3-9ea98c2d | GSALC E1X, W1M | UNKNOWN | E1X 8, W1M 6 | SPOUT ch8 | Type byte [0xc5c8] = 1 (E1X), 3 (W1M) |
| v3-b35a6967 | openeec X1L | 1991 Ranger 3.0 (README) | 6 | SPOUT ch5 | Type byte [0xafea] = 1 |
| v3-ec0c42cf | openeec M0M2 | 1990 Ranger (README) | 4 | SPOUT ch5 | Type byte [0xaf30] = 2. **Flip to 4: SAW on ch5 (tested)** |
| v3-b5616035 | C1A1, D1L1 | UNKNOWN | 4 | SPOUT ch5 | Type byte [0xd6d8] = 2. **Flip to 4: SAW on ch5 (tested)** |

### C. No SAW code, SPOUT-like output in the run (TFI)
- **FACT:** none of the six SAW byte patterns appear anywhere in these ROMs.
- **INFERENCE:** that these strategies have no SAW path at all.
- The SPOUT channel is one pulse per PIP with a width that scales with the period. The narrow ch4/ch9 pulses in some images are other functions, not SAW.

| Strategy id | Members | Cyl | Output |
|---|---|---|---|
| v3-55916edc | CBAZA FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0, ZA0; KID2 T4M02 | 8 | ch8 |
| v3-0435285a | CBAZ0 HUG2 (2.0 µs tick) | 8 | ch8 |
| v3-a8fe93d3 | CBAZ0 P5X0 | 6 | ch8 |
| v3-2ae6734f, v3-89c72f58 | AHACA BIO0, MOB1; AKC0 | 8 | ch8 |
| v3-c5684ca9, v3-b6cca376 | AHACB HOG0, VEX1, VEX1/WAY1; BERTHA | 8 | ch8 |
| v3-9b7813e5, v3-cac645bb, v3-720e2415, v3-d9f7c296 | LHBL0 C3P1; C3P2, C3P3, ICY1; LHBL1 P2Y0; LHBL2 ALT0, KID2 LHBL0 | 8 | ch5 |
| v3-d94354c3 | ELK1 U2L1 | 8 | ch5 |
| v3-75ea4256 | KID2 SUB2 | 6 | ch5 |
| v3-3d849aa6 | KID2 BAN1, diff/KID2 | 8 | ch5 |
| v3-6c2c1f41 | JOY0 | 8 | ch5 |
| v3-46736244 | A1C | 8 | ch5, 50 % |
| v3-7d3a056c | 300M, E290 | 8 | ch5 |
| v3-3f861e08, v3-ee58d488 | DC/DC, DC/DE, LUX0/DE; LUX0/DA1, DB1, KID2/DA1 | 8 (static: `ldzbw R30,[Rf0+5]` at 0x3d11, [0x8e05] = 8; not reached in the run) | ch5, 50 % |
| v3-a6b72125, v3-76248ade, v3-179893db | LA3 family: la3, LA3, 8UA, LB3; LA3_MAF; LA3_SD | 4 (README: 1988 T-bird 2.3T; no RPM table) | ch5, 50 % |
| v3-2604f6ff, v3-9fd45e71 | LA, LB2 | UNKNOWN | ch5, 50 % |
| v3-410aa15c, v3-0fc4cf1a, v3-48fad049 | PE family (6) and two PE MAF variants | UNKNOWN (INFERENCE 8: code immediates 0x017D7840 = 25 M) | ch5, 50 % |
| v3-528b2196 | VP1 | UNKNOWN | ch5, 50 % |
| v3-961446d3 | L2L | UNKNOWN | ch5, 50 % |
| v3-ecd7f4b6 | 8SD | 4 (README: 1988 Ranger 2.3) | ch5, 50 % |
| v3-a32e7c74 | aa.bin | 6 (README: 1985 Granada 2.8 V6) | ch5, 50 % |
| v3-c50e18b9, v3-ab468791, v3-e03e313f | dantob 0DDB; 7DAC, 7DBC; 0DBF | UNKNOWN | ch5, 50 % |

### D. Ignition UNKNOWN
- **v3-e4b612dc** (dantob 1DCD, 1DKD, 3DBC) and **v3-775a72c4** (3DAC):
  - HSI0 is enabled (hsi_mask 0xA5), but the image never processes PIP: there is no spark or injector output at 2, 3 or 4 PIPs/rev.
  - The static PIPsC read gave 0x6c / 0x00, which is invalid, so the base registers were probably not final yet.
  - No SAW byte patterns are present.
- **v3-e4338850** KID2/P3M: 8065 code; it does not run.

## Best test images and how each emits SAW

### Common arithmetic in all 15 SAW-capable groups (FACT, code)
`SAW_µs = 0x604 − 25.6 × deg = 1540 − 25.6 × deg`, with spark held in quarter-degrees.

| Element | GUFB form | ANTI form |
|---|---|---|
| Multiply by −25.6 µs/deg | `sml2w ×0xffc0`, `divw 10` | `sml2w ×0xf999`, `asrdw 8` (−6.4 per quarter-degree) |
| Clamp | 0x44..0x704 (68..1796 µs) | 0x44..0x704, or a floor of 0x104 (260 µs) in one mode |
| Fixed mode | — | 0x504 = 1284 µs = 10° |
| +0x800 (+2048 µs) | — | Added when a calibration flag is set and RPM is below a hysteresis threshold. Behaviour FACT; purpose UNKNOWN. |
| µs to timer ticks | `ml2w ×0x6aab` (2.4 µs ticks) | `ml2w ×0x6aab`, or `×0x8000` in 2.0 µs-tick builds (W4D2, DZA1) |

**Launch point:**
- **FACT:** every SAW strategy has a PIPsC-indexed table holding 0x2aab, 0x4000, 0x5555 (1/6, 1/4, 1/3 of a PIP period) for 4, 6 and 8 cylinders. In every case that is 30° crank after the PIP rising edge.
  - Tables: A9L 0x2a34, ANTI 0x65e2, ANY1 0x57ec, VET1 0x6580, T4J1 0x66e2, DZA1 0x5e98.
  - Observed in runs at speed: ANTI 16.6 % at 4500 RPM, T4J1 25 % at 2500, DZA1 33 % at 4500, A9L-flip 16.6 %, 25 % and 33 %.
- **Low-RPM branch:** at low RPM, and in the ANY1 and VET1 runs, SET came at about 51-56 % of the period instead, just after the PIP falling edge. That branch was not traced (UNKNOWN).

### EDIS-4: GHAJ0/ANTI.bin
- **Gate:** type byte [Rf6+2] = [0xcf36] = 4 sets R93.2 (0x5ffb-0x6007). The branch is at 0x667e.
- **Spark word:** stored at 0x6660 to [R6c+b8].
- **Mode bits:** Rda.2 selects the fixed 0x504 (0x6683). R2d.1 selects the 0x104 floor (0x6698).
- **Arithmetic:** formula at 0x668c-0x6694; clamps at 0x669b-0x66b9.
- **+0x800 gate:** 0x66bd-0x66e2, calibration flag [0xd324] = 0, so it is never added.
- **Conversion:** µs to ticks at 0x66f6 (`×0x6aab`).
- **HSO send:** `ldw R8e,5412` at 0x671f.
  - Table 0x5412 holds cmd 0x58 (set ch8; bit 6 is a software flag the HSO does not store).
  - The next entry holds 0xc8 (clear ch8).
- **Run proof (`watch=` hooks):**

| RPM | Spark word | deg | µs | ticks | Measured ch8 width |
|---|---|---|---|---|---|
| 900 | 108 | 27.0° | 848 | 353 | 847 µs |
| 2500 | 76 | 19° | 1053 | 439 | 1054 µs |

### ANTI caveats
- At 2500 RPM and above, the spark is stuck at 19° under every A/D setting tried (all channels at 0x080, 0x100, 0x300, 0x380, and each channel alone at 0x080).
- No injector pulses appear on the bare bench.
- **UNKNOWN:** which input ANTI needs, for example a MAP frequency on another HSI pin or a failure-mode default. It needs its own input model before it behaves like a running engine.

### EDIS-6, primary: ANY1/ANY1.bin
- Any of the 8 members works; they differ only in calibration.
- **Gate:** type byte [Rfe+2] = [0xd712] = 4 sets R4f.4 (0x25e3-0x2613). The test is at 0x58cc.
- **Code layout:**
  - fixed 10° mode at 0x58d1;
  - formula at 0x58da-0x58e2;
  - clamps at 0x58e9-0x5907;
  - +0x800 gate at 0x590b (flag [0xd476] = 0);
  - `×0x6aab` at 0x5944;
  - `ldw R96,4762` at 0x596d.
- **HSO commands:** table 0x4762 holds 0x55 (set ch5) and 0xc5 (clear ch5).
- **Run at 3 PIPs/rev:**

| RPM | Width | Advance |
|---|---|---|
| 900 | 1231 µs | 12.1° |
| 2500 | 854 µs | 26.8° |
| 4500 | 586 µs | 37.3° |

### EDIS-6, alternative: VET1
- **Gate:** [0xc9fe] = 4 sets R93.2. The test is at 0x65ef.
- **Code layout:** formula 0x65fd-0x6605; +0x800 gate at 0x662e (flag [0xcf7e] = 0); `×0x6aab` at 0x6667; `ldw R8e,5486` at 0x6690.
- **HSO commands:** table 0x5486 holds 0x58 / 0xc8 on ch8.
- **Run at 3 PIPs/rev:** 1135, 1039 and 605 µs at 900, 2500 and 4500 RPM (15.6°, 19.6°, 36.5°).

### EDIS-6, alternative: CZAW0/T4J1 (W4D2 is the 2.0 µs-tick build)
- **Code layout:** fixed mode at 0x679c (Re1.2); formula 0x67a5-0x67ad; +0x800 gate at 0x67d6 (flag [0xea50] = 0; thresholds 4000/4800); `×0x6aab` (W4D2: `×0x8000`) at 0x680f; `ldw R98,545a` at 0x6838.
- **HSO commands:** table 0x545a holds 0x58 / 0xc8 on ch8.
- **Run at 3 PIPs/rev:**
  - T4J1: 1541, 835 and 463 µs at 900, 2500 and 4500 RPM (0°, 27.5°, 42.1°).
  - W4D2 logged 1848 emulator-µs, which is 1540 real µs after dividing by 1.2. That agrees with the 2.0 µs tick.

### EDIS-8: CZAJL/DZA1
- **Code layout:** formula at 0x5f5a-0x5f62; `×0x8000` at 0x5fc4; `ldw R98,4b60` at 0x5fed.
- **HSO commands:** table 0x4b60 holds 0x58 / 0xc8 on ch8.
- **+0x800 gate:** at 0x5f8b. Flag [0xe886] = 1; thresholds [0xe882] = 5000 and [0xe884] = 5200 against Raa. At 900 RPM it logged 4222 emulator-µs, i.e. 3518 real µs = 2048 + 1470.

### Calibration-flip fallbacks (tested in the emulator; only ROM bytes in memory were changed)
- **C1A1** `poke=d6d8:04`: SAW on ch5, 1450 µs at 900 RPM and 1039 µs at 2500 RPM.
- **M0M2** `poke=af30:04`: SAW on ch5, 1526 µs and 1066 µs at the same speeds.
- **A9L** `poke=9449:01` plus PIPsC `9e61` = 04 (2/rev), 06 (3/rev) or 08 (4/rev):
  - Sapw (watched at 0x2b22) = 1201 / 1201 / 1195, against measured ch5 widths of 1200 / 1200 / 1195 µs.
  - Cleanly synthetic EDIS-4, -6 and -8 on the best-understood strategy.
  - Only spark was checked. The other cylinder-dependent calibration (Cyl_wrap 0x9ab0, injector tables) was not changed, so fuelling is not verified.

## Conflicts with research notes (technical-notes.md §4.2, tables.md §6.2)
1. **Offset.** The code uses 0x604 = 1540 µs, not 1536, in all 15 SAW-capable groups. The clamp is 68..1796 µs. Why there are 4 µs extra is UNKNOWN.
2. **PIP rate.** The notes say "EDIS synthesizes PIP 2 per rev". Every SAW strategy indexes its RPM table by PIPsC, and the SAW images are configured with 6 (ANY1, VET1, CZAW0) and 8 (DZA1). These strategies therefore expect PIP = cylinders/2 per rev: EDIS-6 at 3/rev, EDIS-8 at 4/rev. This is FACT for what the strategy expects; that the module behaves the same way is INFERENCE.
3. **Missing from the notes:**
   - the fixed 0x504 (10°) mode;
   - the 0x104 floor;
   - the +0x800 (+2048 µs) adder below an RPM threshold;
   - the 30°-after-PIP-rise launch;
   - SAW sharing the SPOUT channel (ch5) in GUFB, ANY1, C1A1 and M0M2, but using ch8 in ANTI, VET1, CZAW0 and CZAJL.

## Not settled / limits
- **Vehicles:** UNKNOWN for ANY1, VET1, CZAW0, CZAJL, GSALI, GSALC, GURE, C1A1 and most KID2 images. Nothing in the repo names them.
- **Ignition-type values 0-3:** meaning UNKNOWN. Value 4 = the SAW path is FACT.
- **+2048 µs:** purpose UNKNOWN. Community docs (recollection, not checked here) tie it to EDIS multi-spark control.
- **Emulator tick:** fixed at 2.4 µs. In the 2.0 µs-tick builds (HUG2, W4D2, DZA1), real µs = logged µs / 1.2, and the strategy sees 1.2 × the nominal RPM. The emulator needs a per-image tick setting.
- **Duplicate HSO commands:** ANTI, VET1, CZAW0 and DZA1 send SET,SET then CLR,CLR about 103 µs apart at low RPM. This persists with rising-edge-only HSI interrupts. Cause UNKNOWN; there is no effect at the pin.
- **Pin polarity** of SAW and SPOUT at the connector: UNKNOWN.
- **Unidentified pulses:** T4J1/W4D2 ch9 (PIP-synchronous, 235-300 µs, width varies) is unidentified. Do not wire it as SAW.
- **Classifier false hits:** S/classify.py's "SAW?" labels at about 3.4-3.9 ms (computer-controlled dwell on SPOUT strategies) and on ANY1 ch8 are not SAW.
- **dantob 91DA/93DA** do not respond to PIP in this bench; reason UNKNOWN.
- **"No SAW path"** for group C is an INFERENCE from absent byte patterns plus SPOUT behaviour.

## Plan items for the EDIS-4/6 module emulation (from these findings)
- **PIP generation:** cylinders/2 PIPs per rev at 50 % duty. The rising-edge angle for EDIS PIP is UNKNOWN in the corpus; use 10° BTDC as TFI does, and label it INFERENCE.
- **SAW capture:** per strategy, read ch5 or ch8 from the HSO log.
  - advance = (1540 − width_µs) / 25.6, in real µs after the per-image tick correction;
  - treat width > 2048 µs as +2048 plus the base width;
  - handle 0x504 as the fixed 10° mode;
  - fire at the decoded angle and echo IDM.
- **ANTI:** needs its own sensor/input model; until then it holds 19° and produces no fuel.

## Files
All under S = /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis:
- S/edisscan: the scratch crate.
- Data: S/groups.tsv, S/lst/*.lst, S/sweep_2_1500.tsv, S/sweep_3_1500.tsv, S/sweep_4_1500.tsv, S/sweep_2_3500.tsv, S/cyl.tsv, S/bases.tsv.
- Scripts: S/classify.py, S/kscan2.py, S/raw.py, S/ign.py, S/rd.py.
