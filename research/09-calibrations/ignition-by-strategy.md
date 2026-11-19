# Ignition type and cylinder count of the public EEC-IV strategies

**Status:** scan of 2026-11-19 over the 113 public EEC-IV images in [`roms/public/catalog.tsv`](./roms/public/catalog.tsv).
Labels are FACT, INFERENCE and UNKNOWN. What EDIS does on the module side is in
[`../05-hardware-io/edis.md`](../05-hardware-io/edis.md).

- **Strategy ids.** The 8-digit ids in the tables are the short strategy ids from the first identity commit (d416d81). The identity scheme is being revised (scheme v1), so treat them as labels and match groups by their member files.
- **Method and raw data.** These are in [`../05-hardware-io/edis-research/`](../05-hardware-io/edis-research/):
  - the original report;
  - the HSO sweeps at 2, 3 and 4 PIPs per rev;
  - the cylinder-index and base-register dumps;
  - the scan tools.
- **Scratch paths.** Paths there that start with `S/` refer to the scratch area the scan ran in; the tools are copied under `tools/`.

## Summary

- **EDIS-4:** GHAJ0/ANTI. SAW on HSO 8.
  - **Vehicle:** INFERENCE, a late (about 1994-96, small-turbo) Escort RS Cosworth. Moates' strategy list names "GHAJ0 – 2.0L Escort Cosworth", and the ANTI file was shared in passionford's Escort RS Cosworth forum thread "Tuning the EEC-IV ECU" (both in [roms/MANIFEST.md](./roms/MANIFEST.md)).
  - Early Escort Cosworths used Weber-Marelli management, not EEC-IV (general knowledge, not sourced here).
  - That the production car used an EDIS-4 module is UNKNOWN. What is FACT is that ANTI's calibration selects the SAW output.
- **EDIS-6:**
  - the ANY1 group (8 catch codes), SAW on HSO 5;
  - VET1, SAW on HSO 8;
  - CZAW0 T4J1 and W4D2, SAW on HSO 8.
- **EDIS-8:** CZAJL/DZA1. SAW on HSO 8, multi-spark enabled.
- **TFI with a dormant SAW path:** about 30 images in 10 groups, including all of GUFB/A9L (Hphidres 0x9449 = 0). Setting the guard byte gives a SAW in the emulator; this was tested on A9L, M0M2 and C1A1.
- **TFI with no SAW code:** the rest (CBAZA, AHACA/AHACB, LHBL, LA3, PE and others).
- **Unknown:** dantob 91DA/93DA do not respond to PIP on the bench. P3M is 8065 code and is not run.
- **Cylinder count.** It is FACT from the strategy's PIPsC index into Ford's RPM-constant table. It agrees with the injector-channel count wherever both exist.

## Classification table
- PIPsC is the run-time index into the RPM table, which equals the number of cylinders.
- Ign type is the strategy's byte that gates the SAW path. The value 4 is FACT: it selects the 0x604 path.

### A. SAW emitted in the run (EDIS)

| Strategy id | Members | Vehicle / engine | Cyl | Ignition | Evidence | Confidence |
|---|---|---|---|---|---|---|
| fe6321b6 | GHAJ0/ANTI | Late Escort RS Cosworth 2.0 turbo I4 (INFERENCE: Moates list and passionford thread, see summary; early cars were Weber-Marelli) | 4 (FACT: idx 4 at 0x8cb6/0x90a0; PIPsC byte [0xcf4a] = 4) | **EDIS** | Type byte [0xcf36] = 4 sets R93.2 (0x5ffb-0x6007). SAW on ch8. One pulse per PIP: 847 µs at 900 RPM, 1054 µs at 2500 and 4500 RPM. | High that it is EDIS-4 code. Caveats in "ANTI caveats" below. |
| d3a10b19 | ANY1/ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1 | UNKNOWN. INFERENCE (general knowledge only, not in the repo): a US 6-cylinder EDIS-6 application, e.g. the 4.0 OHV. | 6 (FACT, all 8: idx 6 at 0x6c9e) | **EDIS** | Type byte [0xd712] = 4 in all 8. Decode at 0x25e3-0x2613 sets R4f.4 for type 4. SAW on ch5. Two bank-fire injector channels (ch6/ch7). | High |
| 44d718f2 | VET1/VET1 | UNKNOWN | 6 (FACT: idx 6) | **EDIS** | Type byte [0xc9fe] = 4 sets R93.2 (0x6006-0x6012). SAW on ch8. Six sequential injector channels (ch0-5). | High |
| 12b0c4ea / 6a8fd34c | CZAW0/T4J1; CZAW0/W4D2 | UNKNOWN | 6 (FACT: idx 6) | **EDIS** | No ignition-type guard found before the SAW path; SAW observed on ch8. W4D2 is a 2.0 µs-tick build (×1.2 clock). Six injector channels. | High |
| c9af0d42 | CZAJL/DZA1 | UNKNOWN | 8 (FACT: idx 8) | **EDIS** (EDIS-8) | SAW on ch8. 2.0 µs-tick build. +2048 µs adder enabled. Eight injector channels. | High |

### B. SAW code present but disabled by calibration; SPOUT in the run

| Strategy id | Members | Vehicle / engine | Cyl | Ignition | Evidence |
|---|---|---|---|---|---|
| d6064734 | GUFB A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z; openeec A9L; dantob 0A9L; kvitek A9L | Mustang 5.0 (FACT: GUFB.xdf header) | 8 | TFI | Hphidres [0x9449] = 0 in all 10 ("HP_HIDRES - Used for an EDIS conversion", GUFB.xdf). SAW path at 0x2aec-0x2b4b. ch5 SPOUT at 50 % duty. |
| d7472b7f | GUF1 A9P, A9T, C3W, C3W1 | INFERENCE: Mustang family | 8 | TFI | Same guard `cmpb R0,[Rf8+19]` at 0x2ae6; [0x9431] = 0. |
| b2d38aaf | GUFA A9S, 8LD | INFERENCE: Mustang family | 8 | TFI | [0x9435] = 0 |
| fcbabd0f | mercury64 A9L2 | Patched A9L | 8 | TFI | [0x9449] = 0 |
| 1105d3c2 | GURE C0S, L0E1 | UNKNOWN | 6 | TFI-type (SPOUT ch5, about 71 % high at 2/rev) | Guard `cmpb R0,[Rf8+15]` at 0x4558; [0x920f] = 0 |
| 0e3457cd | GSALI M2Y, X1A2, Z1Z2, X2P (+ KID2 copies) | UNKNOWN | 6, except X2P = 8 | SPOUT ch8 | Type byte [0xc862] = 3 (X2P: 1). Path gated at 0x604c-0x6055. |
| 590b1bc5 | GSALC E1X, W1M | UNKNOWN | E1X 8, W1M 6 | SPOUT ch8 | Type byte [0xc5c8] = 1 (E1X), 3 (W1M) |
| 965d8243 | openeec X1L | 1991 Ranger 3.0 (README) | 6 | SPOUT ch5 | Type byte [0xafea] = 1 |
| b8446c75 | openeec M0M2 | 1990 Ranger (README) | 4 | SPOUT ch5 | Type byte [0xaf30] = 2. **Flip to 4: SAW on ch5 (tested)** |
| fadc84fd | C1A1, D1L1 | UNKNOWN | 4 | SPOUT ch5 | Type byte [0xd6d8] = 2. **Flip to 4: SAW on ch5 (tested)** |

### C. No SAW code, SPOUT-like output in the run (TFI)
- **FACT:** none of the six SAW byte patterns appear anywhere in these ROMs.
- **INFERENCE:** that these strategies have no SAW path at all.
- The SPOUT channel is one pulse per PIP with a width that scales with the period. The narrow ch4/ch9 pulses in some images are other functions, not SAW.

| Strategy id | Members | Cyl | Output |
|---|---|---|---|
| 0f9a5631 | CBAZA FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0, ZA0; KID2 T4M02 | 8 | ch8 |
| f6083747 | CBAZ0 HUG2 (2.0 µs tick) | 8 | ch8 |
| 28b885c0 | CBAZ0 P5X0 | 6 | ch8 |
| a1311aca, ea959f18 | AHACA BIO0, MOB1; AKC0 | 8 | ch8 |
| 6d0ca710, 3366e164 | AHACB HOG0, VEX1, VEX1/WAY1; BERTHA | 8 | ch8 |
| 56f2a204, 7412479c, af066355, e9467c48 | LHBL0 C3P1; C3P2, C3P3, ICY1; LHBL1 P2Y0; LHBL2 ALT0, KID2 LHBL0 | 8 | ch5 |
| 5c5dc3c4 | ELK1 U2L1 | 8 | ch5 |
| 6888dec3 | KID2 SUB2 | 6 | ch5 |
| dd99c36b | KID2 BAN1, diff/KID2 | 8 | ch5 |
| 72eb5c19 | JOY0 | 8 | ch5 |
| dfb53724 | A1C | 8 | ch5, 50 % |
| 0f00a279 | 300M, E290 | 8 | ch5 |
| ffe600de, 5e08b4a4 | DC/DC, DC/DE, LUX0/DE; LUX0/DA1, DB1, KID2/DA1 | 8 (static: `ldzbw R30,[Rf0+5]` at 0x3d11, [0x8e05] = 8; not reached in the run) | ch5, 50 % |
| bdeb56f0, 2a80655e, fc14b4f4 | LA3 family: la3, LA3, 8UA, LB3; LA3_MAF; LA3_SD | 4 (README: 1988 T-bird 2.3T; no RPM table) | ch5, 50 % |
| 75d23e1d, c97c77bc | LA, LB2 | UNKNOWN | ch5, 50 % |
| 306d5b9f, 9cef8af2, 8ecaa2f9 | PE family (6) and two PE MAF variants | UNKNOWN (INFERENCE 8: code immediates 0x017D7840 = 25 M) | ch5, 50 % |
| 377c5c13 | VP1 | UNKNOWN | ch5, 50 % |
| 5bcee187 | L2L | UNKNOWN | ch5, 50 % |
| fddbaa63 | 8SD | 4 (README: 1988 Ranger 2.3) | ch5, 50 % |
| b56ffb59 | aa.bin | 6 (README: 1985 Granada 2.8 V6) | ch5, 50 % |
| a7851655, 5e03296c, 63c6cf77 | dantob 0DDB; 7DAC, 7DBC; 0DBF | UNKNOWN | ch5, 50 % |

### D. Ignition UNKNOWN
- **01a19b37** (dantob 1DCD, 1DKD, 3DBC) and **0effe15c** (3DAC):
  - HSI0 is enabled (hsi_mask 0xA5), but the image never processes PIP: there is no spark or injector output at 2, 3 or 4 PIPs/rev.
  - The static PIPsC read gave 0x6c / 0x00, which is invalid, so the base registers were probably not final yet.
  - No SAW byte patterns are present.
- **3ae74327** KID2/P3M: 8065 code; it does not run.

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

