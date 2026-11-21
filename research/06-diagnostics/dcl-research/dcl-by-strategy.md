# DCL presence by strategy (public EEC-IV images)

**Status:** 2026-11-20. Built from the DCL/CART scan in this folder ([window-scan.md](./window-scan.md), `scan.tsv`, `accesses.tsv`, `scan-8065.tsv`); file index in [README.md](./README.md). It answers [open-questions.md](../open-questions.md) §2 item 4, "which catch codes implement DCL (A9L typically no; which CBAZ\*/European/94–95 yes)", for the 113 public EEC-IV images in [`catalog.tsv`](../../09-calibrations/roms/public/catalog.tsv).

**Labels:**
- **FACT** = measured in the scan, read from disassembly, or stated by a cited source.
- **INFERENCE** = reasoned from facts, could be wrong.
- **UNKNOWN** = not settled.

**Keys:** strategy ids are identity scheme 3 keys. Every image's key in the table was checked against its path in [`emulator/tests/data/identity-golden.tsv`](../../../emulator/tests/data/identity-golden.tsv) when the table was generated.

## 1. Short answer

**Code present (FACT, `scan.tsv`).** By the scan's rule, 63 of the 113 images (29 of 53 strategies) contain CART code, 49 (23 strategies) contain none, and 1 (P3M, an 8065 image) is "unclear".

**P3M has DCL code too (FACT, static only).** It carries the same 17-entry DCL command table as the handshake images (at 0x493E, `cmdtable`) and the X1L start-up pattern on page 0F (`21ab jb B3,Re2 / 21ae ldw R38,9898 / 21b2 stw R38,[R0+f28]`, `eec-dis`). The rule leaves it "unclear" only because the 8065 core has no interrupts, so its handler never ran. Counting it, **64 images (30 strategies) contain DCL code, one of them not run.**

**Switched on in the catch code (FACT, idle and synthetic-host runs).** Code being present is not the same as DCL being on. Each image's own calibration decides that. Of the 63 images:

| State in this catch code | Images | Strategies | Evidence |
|---|---|---|---|
| Enabled, UART handshake first | 56 | 26 | Start-up writes CCR 0x98 (2400-baud UART, interrupt on). The synthetic host's Echo Module ID gets 0x01 in 0901, and Go CART switches the CCR to 0x92 or 0x93 (`ccr_init_idle`, `handshake`) |
| Enabled, starts in CART mode | 1 (CZAJL/DZA1) | 1 | Start-up writes CCR 0x90 (CART, 2400). Its calibration byte at 0xE61D is 0x03 (`probe`) |
| Code present, switched off | 6 (DC/DC, DC/DE, LUX0/DE, LUX0/DA1, LUX0/DB1, KID2/DA1) | 2 | The CART start-up at 21be-21ca is skipped because the byte at 0x95C6 is 0 in all six (`probe`). The CCR is never written and the external interrupt is never enabled |

So **57 images in 27 strategies have DCL switched on** in the calibration they were published with.

**What this does not show.**
- The scan shows only what the ROM and calibration do. Whether a given module has the CART chip, the RS-485 transceiver and the pins 18/19 pair fitted is UNKNOWN.
- 57 of the 63 "yes" images write the CCR with a word store to 0928, the CSR address. INFERENCE: the high byte of that word lands on the CCR at 0929. Ford text supports it (HWREF Figure 16-7 note 2 on byte lanes, §16-5 on the 8-bit MBus, Table 16-2 on 0928 writes not being stored; [cart-register-map.md](./cart-register-map.md) §4), but no Ford text states it outright and no bench capture checks it. The runs do not test it either: the tools read the CCR as the emulator's RAM byte 0929. These images store the same byte twice (0x9898, 0x9393, 0x9292), so the result is the same whichever byte lane the CCR is on.

### Item 4, part by part

**A9L: no (FACT).**
- All 10 images of `v3-2c550ab8f545f046` (GUFB, the Fox Mustang 5.0 MAF manual strategy) have no CART code.
- Its only window accesses are:
  - `2607 stb R51,[R0+92f]`, the off-chip port, in the HSO1 interrupt;
  - `26bd ldb R51,[R0+930]`, the ROM port, in the HSO1 interrupt;
  - `84da ldw R14,[R0+c80]`, a console status read that never ran.
- It never enables the external interrupt: vector 4 points to `2750`, a bare `reti` shared with three other vectors, and no reached write to the interrupt mask R8 sets bit 4. The synthetic host gets no reply.
- No CART operand anywhere: `widescan no` (long-indexed operands off any base register and word immediates in nn00-nn3D, without the code walk) finds no hit at a reached instruction start in any of the 49 "no" images (`runs/widescan-no.txt`), and `winops` finds only the accesses above in A9L's reached code (`runs/winops-no-sample.txt`). `rawscan` alone would not settle this: it only covers the control registers nn20-2B addressed off R0.
- The same holds for the rest of that family:
  - GUF1 (Fox MAF auto, 4 images);
  - GUFA (2 images);
  - the patched A9L2_220405.

**CBAZ\*: yes, enabled (FACT).**
- CBAZA (9 images, Moates: "94–95 Mustang/Cobra V8") and both CBAZ0 builds (HUG2, P5X0) answer the handshake.
- They switch to 9600 baud on Go CART: `stw [0928]` with 0x9292 at 58a1 (CBAZA) or 5897 (CBAZ0).
- They drive the DUCE at 0940-096E and never touch 092F.
- The DCL configuration byte is read at `21a2 ldb R40,[Rf6+e3]`. In ZA0 it is 0x06 at 0xE757.
  - Bit 1 set: DCL enabled.
  - Bit 2 set: UART handshake first, not CART mode.
  - Bit 0: its use is decided by the code that reads the flag it sets; not traced yet.

**European: one late European image, and it has DCL. The corpus cannot say more (FACT for the images, see §3).**
- Only two images in the corpus are European (by their vehicle; INFERENCE for the market, no source states it):
  - GHAJ0/ANTI (Escort RS Cosworth): **yes, enabled**. Start-up `212e stw R30,[R0+928]` = 0x9898. Go CART `5a1e ldw R34,9292` / `5a2c stw R34,[R0+928]` (9600 baud). The host gets 0x01 from `59f2`. DUCE yes, 092F no. Its DCL design is the same as CBAZA's.
  - openeec-AA/aa.bin (1985 Granada 2.8 V6, 8 KB): **no**. It touches no window at all.
- There is no Scorpio, Sierra, Mondeo, other Escort or BOA image.

**94–95: yes, where the year is known. But DCL is not a 1994-95 feature.**

| Year (source) | Strategy | State |
|---|---|---|
| 87–88 Mustang 5.0 SD (Moates, LUX0; for DC this is INFERENCE, because LUX0/DE is the DC image) | LUX0 DA1/DB1, and DC | Code present, **switched off** |
| 1988 Thunderbird 2.3T, 1988 Ranger 2.3 SD (OpenEEC README) | LA3, SD8A | none |
| A9L Mustang 5.0: 'Mustang 89-93' (kvitek) vs '88–92' (07-tools tables.md §5), CONFLICT. GUF1 and GUFA: Fox MAF, year not stated (Moates) | GUFB/A9L, GUF1, GUFA | none |
| **1990 Ranger** (OpenEEC README) | M0M2 | **enabled**, 19200 group |
| **1991 Ranger 3.0** (OpenEEC README) | X1L | **enabled**, 19200 group |
| '93/94 Explorer/Ranger 4.0 (Moates) | ANY1 | enabled, 19200 group |
| 94–95 Mustang/Cobra V8 (Moates) | CBAZA | enabled, 9600 group |
| '94/95 3.8 Thunderbird (Moates) | CZAW0 | enabled, 9600 group |
| "94–95-ish MAF trucks" (Moates, VEX1) | AHACB/VEX1 | enabled, 9600 group |
| Lincoln Mk VIII (Moates; year not stated) | CZAJL | enabled, starts in CART mode |

- FACT: the 1990 and 1991 Ranger strategies answer the DCL handshake.
- FACT: the 1987-88 speed-density Mustang strategy already carries CART code, switched off by calibration.
- FACT: the Fox Mustang MAF strategies (GUFB/A9L, about 1988-93 by the two sources above; GUF1 and GUFA undated) have none.
- INFERENCE: DCL follows the strategy family and the module hardware, not the model year. "94–95" is true of the 1994-95 images we have, but it is not the boundary.

### Two module designs

INFERENCE from the Go CART constant, the DUCE use and the 092F use, which all agree:

| Design | Strategies | Images | Go CART CCR | Window use |
|---|---|---|---|---|
| 9600 group | CBAZA, CBAZ0 (2), AHACA (2), AHACB/VEX1, BERTHA, GHAJ0/ANTI, VET1, CZAW0 (2), CZAJL | 23 | 0x92 (9600) | DUCE 0940-096E, no 092F. INFERENCE: 81C65 RAM/CART/DUCE |
| 19200 group | GSALI, GSALC, ANY1, C1A1, LHBL0 (2), LHBL1, LHBL2, ELK1, KID2 BAN1, A1C, JOY0, SUB2, X1L, M0M2 | 34 | 0x93 (19200) | 092F off-chip port, no DUCE. INFERENCE: 81C61/81C62 |
| 2400 CART, switched off | DC, LUX0 | 6 | none (CCR 0x10, byte store to 0929) | 092F, no DUCE |

## 2. Per-strategy table

Generated from `scan.tsv` (script kept outside the repo, totals asserted: 53 keys, 113 images, classes 29/1/23 strategies and 63/1/49 images).

**Columns:**
- **Images:** the catalog paths without the `eec-iv/` prefix and with `eecanalyzer/` dropped. INFERENCE: each file stem is the catch code. The repo shows two that are not: BERTHA (HOG0 with patched code) and KID2/diff/KID2. For the others it is UNKNOWN whether the stem is a catch code or a strategy name.
- **Folder names are not strategies.** mercury64/KID2 holds 15 images of 11 strategies. LUX0/DE is the DC strategy. The LHBL0 folder holds two strategies.
- **Vehicle / engine:** only what the repo says, with the file named.
  - The cylinder counts are FACT from [`ignition-by-strategy.md`](../../09-calibrations/ignition-by-strategy.md).
  - **Conflict:** `ignition-by-strategy.md` still says UNKNOWN for ANY1 and CZAW0. The later [`strategy-on-foreign-engine.md`](../../../emulator/docs/plans/evidence/engine-physics/strategy-on-foreign-engine.md) quotes Moates for both and for CZAJL. Those quotes are used here.
- **DCL/CART:** the scan's class for the strategy, by the rule in [window-scan.md](./window-scan.md).
- **Per catch code:** what each image's own calibration does with the code (§1).
- **Evidence:** the PCs and values come from `scan.tsv`, in these fields:
  - `ccr_init_idle`: the start-up CCR write;
  - `ccr_writes`: the Go CART value;
  - `handshake`: the 0x01 reply;
  - `isr`: the interrupt handlers from which window code is reached;
  - `addresses`: DUCE and 092F use.

| Strategy key | Images (file stems) | Source / region | Vehicle / engine | DCL/CART (scan class) | Per catch code | Evidence |
|---|---|---|---|---|---|---|
| `v3-0435285a9faae0be` | 1: CBAZ0/HUG2.BIN | eecanalyzer; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md); 2.0 µs-tick build | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 216a = 0x9898; Go CART CCR 0x92 at 5897; host run: 0x01 written to 0901 at 5846; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-11d333f802d69ea9` | 7: GSALI/M2Y.BIN, GSALI/X1A2.BIN, GSALI/X2P.bin, GSALI/Z1Z2.bin, mercury64/KID2/GSALI_M2Y.BIN, mercury64/KID2/GSALI_X2P.bin, mercury64/KID2/GSALI_Z1Z2.bin | eecanalyzer, mercury64; not stated by the source | UNKNOWN; 6 cyl, X2P 8 (ignition-by-strategy.md) | **yes** | 7/7 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 216b = 0x9898; Go CART CCR 0x93 at 54ce; host run: 0x01 written to 0901 at 547d; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-2ae6734fa0f25481` | 2: AHACA/BIO0.bin, AHACA/MOB1.BIN | eecanalyzer; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 2/2 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2171 = 0x9898; Go CART CCR 0x92 at 4ca5; host run: 0x01 written to 0901 at 4c6b; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-39262206ff495d80` | 1: GHAJ0/ANTI.bin | eecanalyzer; Europe (INFERENCE from the vehicle) | Escort RS Cosworth 2.0 turbo I4. FACT: Moates lists 'GHAJ0 – 2.0L Escort Cosworth' (roms/MANIFEST.md); late car (about 1994-96) is INFERENCE (ignition-by-strategy.md); 4 cyl, EDIS-4 | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 212e = 0x9898; Go CART CCR 0x92 at 5a2c; host run: 0x01 written to 0901 at 59f2; ISRs extINT; DUCE 0940+; no 092F |
| `v3-3d849aa6486cfac6` | 2: mercury64/KID2/BAN1.bin, mercury64/KID2/diff/KID2.bin | mercury64; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 2/2 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 241f; host run: 0x01 written to 0901 at 23e5; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-3f861e08d444d8b5` | 3: DC/DC.BIN, DC/DE.bin, LUX0/DE.BIN | eecanalyzer; US model (INFERENCE from the vehicle name) | UNKNOWN for DC. LUX0/DE is the same image, and Moates gives LUX0 as '87–88 Mustang 5.0 SD' (Moates, 07-tools-and-community/tables.md); 8 cyl | **yes** | 3/3 code present, switched off by calibration (byte at 0x95C6 = 0) | byte store CCR 0x10 to 0929 at 21ca, skipped by `cmpb R0,[Rf4+2]`/`je` at 21be; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-46736244e581e1d4` | 1: mercury64/KID2/A1C.bin | mercury64; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 23bd; host run: 0x01 written to 0901 at 2383; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-50a1cbf89b0f2180` | 1: VET1/VET1.BIN | eecanalyzer; not stated by the source | UNKNOWN; 6 cyl, EDIS-6 (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2144 = 0x9898; Go CART CCR 0x92 at 5a2e; host run: 0x01 written to 0901 at 59f4; ISRs extINT; DUCE 0940+; no 092F |
| `v3-55916edcdf4a3345` | 9: CBAZA/FCL0.BIN, CBAZA/J4J1.BIN, CBAZA/L4C1.BIN, CBAZA/S4M1.BIN, CBAZA/T4M0.BIN, CBAZA/U4P0.BIN, CBAZA/W4H0.BIN, CBAZA/ZA0.BIN, mercury64/KID2/T4M02.bin | eecanalyzer, mercury64; US model (INFERENCE from the vehicle name) | '94–95 Mustang/Cobra V8' (Moates, 07-tools-and-community/tables.md); 8 cyl | **yes** | 9/9 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 216a = 0x9898; Go CART CCR 0x92 at 58a1; host run: 0x01 written to 0901 at 5850; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-58665f2f230dd1ef` | 8: ANY1/ANY1.bin, ANY1/GUM0.bin, ANY1/HAG0.bin, ANY1/KIP0.bin, ANY1/LAG0.bin, ANY1/M3Y.bin, ANY1/NAP2.bin, ANY1/RAT1.bin | eecanalyzer; US model (INFERENCE from the vehicle name) | '4.0L '93/94 Explorers and Rangers' (Moates, quoted in strategy-on-foreign-engine.md; ignition-by-strategy.md still says UNKNOWN); 6 cyl, EDIS-6 | **yes** | 8/8 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2158 = 0x9898; Go CART CCR 0x93 at 4d86; host run: 0x01 written to 0901 at 4d4c; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-6c2c1f41dfb491a4` | 1: mercury64/KID2/JOY0.bin | mercury64; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 210f = 0x9898; Go CART CCR 0x93 at 2478; host run: 0x01 written to 0901 at 2427; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-720e24152db9fbc4` | 1: LHBL1/P2Y0.bin | eecanalyzer; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 245a; host run: 0x01 written to 0901 at 2409; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-75ea42562a29174f` | 1: mercury64/KID2/SUB2.bin | mercury64; not stated by the source | UNKNOWN; 6 cyl (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 2417; host run: 0x01 written to 0901 at 23dd; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-89c72f58c763c89a` | 1: AHACA/AKC0.BIN | eecanalyzer; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md); AKC0 is BIO0/MOB1 with one patched store | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2171 = 0x9898; Go CART CCR 0x92 at 4ca5; host run: 0x01 written to 0901 at 4c6b; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-8c36ca25459ce942` | 1: CZAW0/W4D2.bin | eecanalyzer; not stated by the source | same strategy family as T4J1 (Moates, quoted in strategy-on-foreign-engine.md); 6 cyl, EDIS-6, 2.0 µs-tick build | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2159 = 0x9898; Go CART CCR 0x92 at 5bb0; host run: 0x01 written to 0901 at 5b5f; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-9b7813e54acc8c1d` | 1: LHBL0/C3P1.BIN | eecanalyzer; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 2417; host run: 0x01 written to 0901 at 23dd; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-9ea98c2db532ca13` | 2: GSALC/E1X.bin, GSALC/W1M.BIN | eecanalyzer; not stated by the source | UNKNOWN; E1X 8 cyl, W1M 6 (ignition-by-strategy.md) | **yes** | 2/2 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 214d = 0x9898; Go CART CCR 0x93 at 53af; host run: 0x01 written to 0901 at 5375; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-a8fe93d3d6716fab` | 1: CBAZ0/P5X0.bin | eecanalyzer; not stated by the source | UNKNOWN; 6 cyl (ignition-by-strategy.md) | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 216a = 0x9898; Go CART CCR 0x92 at 5897; host run: 0x01 written to 0901 at 5846; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-b35a69675b64be0f` | 1: openeec-X1L/X1L.bin | openeec-X1L; US model (INFERENCE from the vehicle name) | 1991 Ranger 3.0 (roms/public/README.md, from the OpenEEC repo); 6 cyl | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2152 = 0x9898; Go CART CCR 0x93 at 4108; host run: 0x01 written to 0901 at 40ce; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-b5616035f5355688` | 2: C1A1/C1A1.bin, C1A1/D1L1.bin | eecanalyzer; not stated by the source | UNKNOWN; 4 cyl (ignition-by-strategy.md) | **yes** | 2/2 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2158 = 0x9898; Go CART CCR 0x93 at 4d1c; host run: 0x01 written to 0901 at 4ce2; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-b6cca376fa4a1c2e` | 1: mercury64/BIGBERTHA/BERTHA.bin | mercury64; not stated by the source | HOG0 (AHACB) with patched code (strategy-identity.md); 8 cyl | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2164 = 0x9898; Go CART CCR 0x92 at 4ceb; host run: 0x01 written to 0901 at 4cb1; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-c5684ca947e5b3b6` | 3: AHACB/HOG0.bin, AHACB/VEX1.bin, VEX1/WAY1.BIN | eecanalyzer; US model (INFERENCE from the vehicle name) | VEX1: '94–95-ish MAF trucks' (Moates, 07-tools-and-community/tables.md); AHACB UNKNOWN; 8 cyl | **yes** | 3/3 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2164 = 0x9898; Go CART CCR 0x92 at 4ceb; host run: 0x01 written to 0901 at 4cb1; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-ca4773389794ee78` | 1: CZAJL/DZA1.bin | eecanalyzer; US model (INFERENCE from the vehicle name) | 'Lincoln Mk VIII' (Moates, quoted in strategy-on-foreign-engine.md); 8 cyl, EDIS-8 | **yes** | 1/1 enabled: start-up CCR 0x90 (CART mode, 2400); no UART reply | start-up `stw [0928]` at 2152 = 0x9090; Go CART value `ldw R34,9292` at 5202 (code; not reached in the host run); ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-cac645bb8152953a` | 3: LHBL0/C3P2.bin, LHBL0/C3P3.bin, LHBL0/ICY1.bin | eecanalyzer; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 3/3 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 245a; host run: 0x01 written to 0901 at 2409; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-d94354c3d014a7d4` | 1: ELK1/U2L1.BIN | eecanalyzer; not stated by the source | UNKNOWN (Moates: 'Check', Moates, 07-tools-and-community/tables.md); 8 cyl | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 2417; host run: 0x01 written to 0901 at 23dd; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-d9f7c296a88b958c` | 2: LHBL2/ALT0.bin, mercury64/KID2/LHBL0.bin | eecanalyzer, mercury64; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **yes** | 2/2 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 20f9 = 0x9898; Go CART CCR 0x93 at 245e; host run: 0x01 written to 0901 at 240d; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-e708e5b1cf7b8d36` | 1: CZAW0/T4J1.BIN | eecanalyzer; US model (INFERENCE from the vehicle name) | 'CZAW0 – '94/95 3.8L Thunderbird' (Moates, quoted in strategy-on-foreign-engine.md; ignition-by-strategy.md still says UNKNOWN); 6 cyl, EDIS-6 | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 2159 = 0x9898; Go CART CCR 0x92 at 5bb0; host run: 0x01 written to 0901 at 5b5f; ISRs extINT+HSO1+HSI0; DUCE 0940+; no 092F |
| `v3-ec0c42cf39c51f50` | 1: openeec-M0M2/M0M2.bin | openeec-M0M2; US model (INFERENCE from the vehicle name) | 1990 Ranger (roms/public/README.md, from the OpenEEC repo); 4 cyl | **yes** | 1/1 enabled: start-up CCR 0x98, answers Echo Module ID with 0x01, switches baud on Go CART | start-up `stw [0928]` at 213b = 0x9898; Go CART CCR 0x93 at 4194; host run: 0x01 written to 0901 at 415a; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-ee58d488cb77e8e7` | 3: LUX0/DA1.BIN, LUX0/DB1.BIN, mercury64/KID2/DA1.bin | eecanalyzer, mercury64; US model (INFERENCE from the vehicle name) | '87–88 speed density Mustang' (DA1, DB1 under LUX0, Moates, 07-tools-and-community/tables.md); 8 cyl | **yes** | 3/3 code present, switched off by calibration (byte at 0x95C6 = 0) | byte store CCR 0x10 to 0929 at 21ca, skipped by `cmpb R0,[Rf4+2]`/`je` at 21be; ISRs extINT+HSO1; no DUCE; 092F used |
| `v3-f2952ea2fa7fa1cd` | 1: mercury64/KID2/P3M.bin | mercury64; not stated by the source | UNKNOWN; 8065 code in a 56 KB image | **unclear** (rule); DCL code present | 1/1 DCL code present at page 0F, not run (8065 image, no 8065 interrupts in the emulator) | 17-entry command table at 0x493E (`cmdtable`); `ldw R38,9898` at 21ae, `stw R38,[R0+f28]` at 21b2; EER 0F1F; 0900-09FF swept as RAM |
| `v3-0fc4cf1af89a0b99` | 1: PE/PE MAF.BIN | eecanalyzer; not stated by the source | Modified PE (strategy-identity.md); UNKNOWN | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-179893db39600a5f` | 1: mercury64/LA3_SD/LA3_SD.bin | mercury64; not stated by the source | LA3 family, different code (strategy-identity.md); 4 cyl | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-2604f6ff6d7d381a` | 1: LA/LA.BIN | eecanalyzer; not stated by the source | UNKNOWN | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-2c550ab8f545f046` | 10: dantob/0A9L/A9L.BIN, GUFB/A3M.BIN, GUFB/A3M1.BIN, GUFB/A3M2.BIN, GUFB/A9M.BIN, GUFB/D3D.BIN, GUFB/S0Z.BIN, GUFB/X3Z.BIN, kvitek/A9L.BIN, openeec-A9L/A9L.bin | dantob, eecanalyzer, kvitek, openeec-A9L; US model (INFERENCE from the vehicle name) | Mustang 5.0 (FACT: GUFB.xdf header via strategy-identity.md; kvitek 'Mustang 89-93, E9ZF-12A650-AA', roms/public/README.md); 8 cyl | **no** | 10/10 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-33f9f62467cc28fe` | 2: GURE/C0S.BIN, GURE/L0E1.BIN | eecanalyzer; not stated by the source | UNKNOWN; 6 cyl (ignition-by-strategy.md) | **no** | 2/2 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-410aa15cbc36b89a` | 6: PE/PC1.BIN, PE/PE.BIN, PE/PF2.BIN, PE/PF3.BIN, PE/PK.BIN, PE/PK1.BIN | eecanalyzer; not stated by the source | UNKNOWN (INFERENCE 8 cyl, ignition-by-strategy.md) | **no** | 6/6 no CART code | touches no window; no CCR/EER write |
| `v3-48fad04982ccf9a2` | 1: PE/PE_MAF.BIN | eecanalyzer; not stated by the source | Modified PE (strategy-identity.md); UNKNOWN | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-528b2196c5c96d8c` | 1: VP1/VP1.bin | eecanalyzer; not stated by the source | UNKNOWN | **no** | 1/1 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-76248ade5032fa86` | 1: LA3/LA3_MAF.BIN | eecanalyzer; not stated by the source | LA3 family, MAF version (INFERENCE, strategy-identity.md); 4 cyl | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-775a72c473e8b2c1` | 1: dantob/93DA/3DAC.56k.bin | dantob; Australia (FACT, source repo) | Australian Falcon (roms/public/README.md); model UNKNOWN | **no** | 1/1 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-7d3a056cd07a0da0` | 2: mercury64/KID2/300M.bin, mercury64/KID2/E290.bin | mercury64; not stated by the source | UNKNOWN; 8 cyl (ignition-by-strategy.md) | **no** | 2/2 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-961446d3e547ee7a` | 1: mercury64/KID2/L2L.bin | mercury64; not stated by the source | UNKNOWN | **no** | 1/1 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-9fd45e71408d98a8` | 1: LB2/LB2.BIN | eecanalyzer; not stated by the source | UNKNOWN | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-a32e7c74e0f01d4c` | 1: openeec-AA/aa.bin | openeec-AA; Europe (INFERENCE from the vehicle name) | 1985 Granada 2.8 V6, 8 KB early strategy (roms/public/README.md); 6 cyl | **no** | 1/1 no CART code | touches no window; no CCR/EER write |
| `v3-a6b72125109aee48` | 4: LA3/8UA.BIN, LA3/LA3.BIN, LA3/LB3.BIN, openeec-LA3/la3.bin | eecanalyzer, openeec-LA3; US model (INFERENCE from the vehicle name) | 1988 Thunderbird 2.3 turbo (la3.bin, roms/public/README.md); 4 cyl | **no** | 4/4 no CART code | touches no window; no CCR/EER write |
| `v3-ab46879191442a0f` | 2: dantob/87DA/7DAC.56k.bin, dantob/87DA/7DBC.56k.bin | dantob; Australia (FACT, source repo) | Australian Falcon (roms/public/README.md); model UNKNOWN | **no** | 2/2 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-c50e18b93ebbafe5` | 1: dantob/0000/0DDB.56k.bin | dantob; Australia (FACT, source repo) | Australian Falcon (dantob repo description, roms/public/README.md); model UNKNOWN | **no** | 1/1 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-d444a58c98536afc` | 4: GUF1/A9P.BIN, GUF1/A9T.BIN, GUF1/C3W.BIN, GUF1/C3W1.BIN | eecanalyzer; not stated by the source | 'Fox MAF auto' (Moates, 07-tools-and-community/tables.md); 8 cyl | **no** | 4/4 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-deefb6378bb5f0a9` | 2: GUFA/8LD.BIN, GUFA/A9S.BIN | eecanalyzer; not stated by the source | 'Fox MAF (Cali?)' (Moates, 07-tools-and-community/tables.md); 8 cyl | **no** | 2/2 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-e03e313fd374ed16` | 1: dantob/90DA/0DBF.56k.bin | dantob; Australia (FACT, source repo) | Australian Falcon (roms/public/README.md); model UNKNOWN | **no** | 1/1 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-e449c592a23508e6` | 1: mercury64/A9L2/A9L2_220405.bin | mercury64; not stated by the source | Patched A9L (INFERENCE, strategy-identity.md); 8 cyl | **no** | 1/1 no CART code | window addresses: 092f-0930,0c80,0f06,0f0a,0f0c,0f10,0f5c,0f60,0f9a,0fbc; no CCR/EER write |
| `v3-e4b612dc7e7c56d2` | 3: dantob/91DA/1DCD.56k.bin, dantob/91DA/1DKD.56k.bin, dantob/93DA/3DBC.56k.bin | dantob; Australia (FACT, source repo) | Australian Falcon (roms/public/README.md); model UNKNOWN | **no** | 3/3 no CART code | window addresses: 092f-0930,0c80; no CCR/EER write |
| `v3-ecd7f4b6e1648050` | 1: openeec-SD8A/8SD.bin | openeec-SD8A; US model (INFERENCE from the vehicle name) | 1988 Ranger 2.3 SD (roms/public/README.md); 4 cyl | **no** | 1/1 no CART code | touches no window; no CCR/EER write |


## 3. European images and the user's targets

**The corpus search (FACT, 2026-11-20).**
- Search: a case-insensitive grep of every column of `catalog.tsv` (paths and source URLs) and of `skipped.tsv`.
- Terms: scorpio, granada, sierra, mondeo, escort, cosworth, sapphire, orion, fiesta, transit, galaxy, europ, 1GAA, 1GAB, BABY, GTAS, EXIT, AMOK, ABAR, ABAT, EMA, BOA, BOB and passionford.
- Result: no match. (An earlier, looser pattern matched "gb" inside BIGBERTHA, which is a false hit.)
- The only European images are identified by notes, not by path:
  - **GHAJ0/ANTI.bin.** [`roms/MANIFEST.md`](../../09-calibrations/roms/MANIFEST.md): Moates lists "GHAJ0 – 2.0L Escort Cosworth"; the file comes from passionford's Escort RS Cosworth thread. [`roms/public/README.md`](../../09-calibrations/roms/public/README.md) calls it the European Cosworth. DCL: **yes, enabled** (§1).
  - **openeec-AA/aa.bin.** `roms/public/README.md`: "1985 Granada 2.8 V6, 8 KB". DCL: **no**, no window access at all.

**Other parts of the corpus.**
- **EEC-V rows:** none is European (FACT, survey in [`emulator/docs/plans/eec-v.md`](../../../emulator/docs/plans/eec-v.md) §1.1).
- **`unknown-layout/`:** the three images (HWAD 6DBD, 6DNB; NVMG8 6DFD) were not scanned. NVMG8 is "AU Falcon 5.0" (07-tools-and-community/tables.md §6).

| Vehicle asked about | In the corpus? | DCL answer |
|---|---|---|
| Escort | GHAJ0/ANTI only (RS Cosworth) | **Yes, enabled** (FACT, scan). It is the 9600/DUCE design |
| Granada | aa.bin only (1985 2.8 V6, 8 KB) | **No** (FACT, scan) |
| Sierra | none | UNKNOWN |
| Scorpio | none | UNKNOWN |
| Mondeo | none | UNKNOWN from images |

### Scorpio Cosworth 2.9 24V BOA (EMA-100; 1GAA, 1GAB, BABY)

**What is known.**
- FACT ([`09-calibrations/README.md`](../../09-calibrations/README.md), [`1GAA/technical-notes.md`](../../09-calibrations/1GAA/technical-notes.md)):
  - No public dump of 1GAA, 1GAB or BABY exists.
  - They are EEC-IV EMA-100 modules for the 1991-93 Scorpio/Granada Cosworth 2.9 24V.
  - Sailorbob names the strategy GTAS4.
  - The engine uses EDIS-6.
- The 1GAA/1GAB/BABY notes say nothing about DCL, CART, the 81C62/81C65 or a data pair on the connector. Their only diagnostics line is "Same EEC-IV self-test architecture" (`BABY/technical-notes.md` §6).

**Whether the BOA has DCL: UNKNOWN.**
- No BOA image exists to scan.
- ANTI is a different strategy, engine and year, so its "yes" says nothing about GTAS4.
- The dated US rows only show that CART code existed in Ford strategies by 1990 (M0M2), so the 1991-93 dates neither rule DCL out nor imply it.

**How to settle it once a dump exists.**
- Add the image to `catalog.tsv` and run `scan eec-iv 8 30 8`, then `cmdtable` (the 17-entry command table) and `widescan` ([README.md](./README.md)). A path with no golden key is allowed; the assertion only checks paths that have one.
- These are the signs of DCL in the 57 enabled images:
  - start-up `stw Rn,[R0+928]` with 0x9898 or 0x9090, gated by a calibration flag;
  - the external-interrupt vector (0x2018) leads to a handler that reads 0928 (CSR) and 0903 (receive buffer);
  - that handler compares with 0x82 (Echo Module ID) and 0x04 (Go CART), and Go CART loads 0x9292 or 0x9393;
  - a configuration byte whose bit 1 enables DCL.
- Then check the calibration byte with `probe`. Code present does not mean switched on (DC/LUX0).

### Mondeo Mk1 (EEC-IV, DCL/CART)

**What is known.**
- FACT that a tool speaks DCL/CART to a 1993 Mondeo EEC-IV: the FCOM demo, source S20/V4 in [`../sources.md`](../sources.md), grade B.
- [`eec-v.md`](../../../emulator/docs/plans/eec-v.md) §1.1 records the Mk1 (before 08/1996) as EEC-IV over DCL/CART, from web summaries.
- Mk1 V6 ignition is EDIS-6 (FACT, `research/10-sources/edis/msns-findedis-euro.txt`).
- No Mondeo image is in the corpus (FACT, grep above and eec-v.md).

**UNKNOWN:**
- which strategy the Mondeo runs;
- which design it uses (9600/DUCE, 19200/092F, or another);
- its baud rate after Go CART.

**The stand-in.** The engine-physics stand-in for the Mondeo, CZAW0/T4J1 ('94/95 3.8 Thunderbird), has DCL switched on in the 9600/DUCE design (FACT, table). That makes it usable for a DCL handshake test, but it is not evidence of what the Mondeo does.

## 4. Window accesses that are plain RAM or console space, not a serial chip

FACT from `accesses.tsv`, `scan-8065.tsv` and [window-scan.md](./window-scan.md), unless labelled.

| Image(s) | Window use | Why it is not a serial chip |
|---|---|---|
| mercury64/A9L2/A9L2_220405 (`v3-e449c592a23508e6`), mercury64/BIGBERTHA/BERTHA (`v3-b6cca376fa4a1c2e`) | 0E00-15FF, including 0F06-0FBC, written in the runs | Code added at 0xD000+ (A9L2 `d4f3-d507`, BERTHA `d2c1`) walks an address list and copies each RAM word to address + 0x0D00 (`stw R38,[R36+d00]`). INFERENCE: a RAM mirror into the calibration-console space (HWREF Table 2-4: 0C00-0FFF). Neither writes 0F1F or 0F29. Their `mask_option` "A(09)+D(0F)" in `scan.tsv` comes from this mirror, not from an option D CART. BERTHA's real CART is at page 09 |
| mercury64/KID2/P3M (8065, `v3-f2952ea2fa7fa1cd`) | 0900-09FF cleared and tested with AA/55 | RAM sweep. Its peripherals are at page 0F (EER 0F1F, CCR 0x98 via `ldw R38,9898` at 21ae and `stw R38,[R0+f28]` at 21b2, DUCE 0F40+), so 0900-09FF is RAM on this module. It has the DCL command table at 0x493E. Classed unclear by the rule because no 8065 interrupt runs its handler |
| EEC-V CDAN4 (23), CDAN6, CQAB1, RZASA (2) | 0900-09FF swept as RAM where touched; 0C00-0C5D and 0C80-0C96 written and read by start-up code, part of it swept | RAM sweeps; what the 0C00-0C96 device is remains UNKNOWN. DUCE/HLOS at 0F40-0F6E. Class no |
| EEC-V NGIC9 (10) | 0900-09FF and most of 0C00-0C7F swept as RAM; a single access at 0923 inside the sweep | RAM. HLOS registers at 0F62-0F6E. Class no |
| EEC-V CCAQA (2) | 0900-09FF and 1200-12FF used as RAM, including 121F | RAM. The 121F write is what makes the rule call it unclear (it looks like an EER). Its 0F00/0F01 accesses (`stw 0x80C2`, `stb 0x54`, `ldb [0f01]`, bank 1 813a-8147) may be the CART or the EBC (UNKNOWN) |

**Not RAM, though they look like it.**
- **The DUCE init loop.** AHACA (BIO0, MOB1, AKC0), AHACB/VEX1 and BERTHA have a sweep over 0940-0952 by `stw R42,[R20]` (AHACA 39db, AHACB 39f2). This writes the DUCE output registers in a loop, not RAM.
- **The `ram_pages` column.** In `scan.tsv` it lists page 09 for most 8061 images. That counts the 092F and 0930 port accesses, so it is not evidence of RAM at 0900.
- **The stack.** 22 handshake images set SP to 0x0900 (`ldw R10,900`), so the stack grows down from just below the CART. The images are ANY1, C1A1, ELK1, LHBL0/1/2 and five KID2 images. No stack access lands in a window.
- **Early strategies.** PE, LA, LA3, LB2, AA and SD8A touch no window at all.

## 5. Open points

- **Note updates.** `open-questions.md` §2 item 4 and §8, `technical-notes.md` §14.1 / §14.9, `tables.md` §17 and `01-eec-iv-system/open-questions.md` Q17 were updated from this file on 2026-11-20.
- **The CCR word store.** That a word store to 0928 reaches the CCR is INFERENCE (supported by Ford text, not stated by it, not tested by the runs), and 57 of the 63 "yes" images depend on it.
- **Module hardware.** Whether these modules have the transceiver and the DCL pins fitted is UNKNOWN. The scan sees only code and calibration.
- **CART-mode traffic.** Worked out for X1L, ZA0 and DC in [cart-register-map.md](./cart-register-map.md) (frame layout, 17 commands, PID table), under a minimal frame model. Since then all 57 switched-on images talk to the emulator's CART model (handshake and frames; cart-register-map.md §14.7, `emulator/tests/dcl_catalogue.rs`), and DCL part 2 ([resolved/](./resolved/README.md)) decoded every command, the error word and the PIDs of X1L and ZA0. Not decoded in that depth: DZA1, VET1, the other 19200-group strategies (C3P1 not swept, `emulator/docs/plans/dcl.md` §3.3), and P3M (not runnable: no 8065 interrupts).
- **Calibration bits.** The meaning of bit 0 of the DCL configuration byte is decided by the ROM and not traced yet. Why the 19200 group sets CCR test-mode bit 5 and writes 0xA2 to 092A is answered as INFERENCE in cart-register-map.md §9 (it lifts the fixed 8-slot minimum frame of first-level 81C62 parts).
- **Vehicles.** The repo names no vehicle for 28 of the 53 strategies. That includes every KID2 strategy except the CBAZA (T4M02) and LUX0 (DA1) copies, and also CBAZ0, AHACA, GSALI/GSALC, LHBL0/1/2, VET1, ELK1, C1A1, GURE, VP1, LA, LB2 and PE. The Australian dantob strategies are Falcons, but the model is not stated.
- **Unscanned images.** The `unknown-layout/` images were not scanned. The 8065 images had no static pass and no interrupts.
- **Table generator.** The script that built §2 from `scan.tsv` was kept outside the repo. If the scan is rerun, §2 has to be rebuilt by hand.
