## Targets with no public image

These are the user's targets. None has a public image, so none has a key or a row in the TSV. They are listed here so that a pick list can show them as entries with no ROM.

### Scorpio / Granada Cosworth 2.9 24V BOA (EEC-IV, EMA-100)

| Catch | Part (12A650) | Module | Vehicle, years | Strategy | Label and sources |
|---|---|---|---|---|---|
| 1GAA | 91GB-12A650-AA | EMA-100 | Scorpio/Granada Cosworth 2.9 24V, 1991-93 | GTAS4 (sailorbob, eectuning t=17477; "works the same as the GTAS4 and GTAS6 strategy", t=21282) | FACT [XA][CALR][G1] |
| 1GAB | 91GB-12A650-AB [XA] \| AA on some repair lists [G1B] | EMA-100 | same | UNKNOWN; GTAS4/GTAS6 family INFERENCE | part CONFLICT; rest FACT [XA][CALR] |
| BABY | 91GB-12A650-AC | EMA-100 | same | UNKNOWN; GTAS4/GTAS6 family INFERENCE | FACT [XA][CALR]; hardware-interchangeable with 1GAA per a field report [CMP] |

- **Market:** Europe (UK Granada Scorpio). FACT [CALR].
- **Engine and ignition:** 2.9 V6 24V, engine code BOA, with EDIS-6. FACT [CALR][G1] (Retro Rides, 1GAA sources S8).
- **Valves:** 24V on a V6, so 4 per cylinder. FACT [CALR].
- **PATS:** none on the 1GAA and BABY cars in one field report, FACT [G1]. None on any 1991-93 BOA module: INFERENCE (the fordscorpio thread says only that 'most conversions use the BOA ECU' because the BOB has PATS [FSF]).
- **DCL:** UNKNOWN. ANTI's DCL says nothing about GTAS4 [DCL] §3.
- **Related [XA] rows (FACT):** 0GBA 90GB-12A650-BA EFI-SD102 Sierra/* automatic 2.9 89-91; 0GGA 90GB-12A650-GA EFI-SD202 Sierra/* automatic 2.9, "no MAF"; 0GHB 90GB-12A650-HB EFI-SD202 Sierra/Scorpio 2.9; AA, BA, CA 85GB-12A650-AA/BA/CA EFI-VM110 Sierra/Scorpio 2.8 "86?".
- **Emulator:** the BOA build file `t4j1-on-boa.toml` uses CZAW0/T4J1 as a stand-in and is still refused by the loader [BLD][SOF].

### Scorpio Cosworth 2.9 24V BOB (EEC-V)

| Field | Value | Label and sources |
|---|---|---|
| Generation | EEC-V: "The new engine code is BOB. The new extended EEC V engine management system with sequential multipoint fuel injection was fitted…" | FACT [EVT] (fordscorpio 24valve, raw) |
| Vehicle, years | Scorpio from 1995; eec-v.md gives 1995-98; FoCOM rows "2.9 V6 24V (EEC-V,MLE-221A) 1995-1996" and "2.9 V6 24V (EEC-V) 1998" | FACT [FOC-S][EV] |
| Market | Europe | INFERENCE (UK-built Scorpio, UK sources) [EVT] |
| Engine | 2.9 24V V6 Cosworth, code BOB | FACT [EVT] |
| Fuel metering | sequential multipoint injection (FACT); hot-wire MAF (search summary, INFERENCE) | [EVT] |
| Ignition | external EDIS module ("Ignition: External (EDIS) module" on a WDS printout; "on the 24 valve the EI is mounted on the offside wing") | FACT [EVT][EV] |
| Transmission | the documented car is automatic (TSS, TOT and "five solenoids" on PCM pins); "the V6 Cosworth's own 'EXIT' ECU is Auto Trans only" | FACT [EVT][ET20343] |
| Catch codes | A parts list gives **EXIT** = 95GB-12A650-HC (94-95, MLE-221), **EXAM** = -HD (95, MLE-221), **EACH** = -HE, **EVER** = -HF and **FILM** = -HG (95, MLE 221/221A), all 'Scorpio Cosworth Automatic V6 24v', and **TACK** = 98GB-12A650-EA (98-99, MLE-221/221A) [ATP]. One owner: "My BOB ECU is EXIT, (1996 year with separate PATS Module), and a 1998 I have as a spare (still with separate PATS Module), is TACK" [FSF]; another owner gives "a 1995 'EXIT' ABARO strategy" ECU [ET20343]. "your EXAM is deffo a BOB ECU" [FSF]. The FSF thread's opening poster gives the same HG/HE/HF codes with no source; whether he copied the parts list is UNKNOWN. EVER is a Cosworth unit in the parts list but doubted on the forum ("Never heard of a EVER on a scorpio"; "the EVER is still in doubt") [FSF] | FACT that the list and the posts say so (the list has errors elsewhere, e.g. one 1GAB row with part AA); the EXIT year is a CONFLICT (94-95, 1995, 1996); EVER's BOB status is a CONFLICT |
| Strategy / part | ABAR0 (file ABAR0AC, part 95GBHD, Module ID 0X018B), reflashed to file ABAT0VX, part 95GB-12A650-HG, for one car [EVT][EV]. A module read of another 1995 car gives part 95GBHC, strategy ABAR0G6 [FSOBD]. EXIT carries ABAR0: decipha, reading posted EXIT images, "EXIT1 is ABAR0 / EXIT2 is ABAT0" [ET20345]; the owner: "1995 'EXIT' ABARO strategy" [ET20343]. FILM uses ABAT0: sailorbob, "The EXIT no 2 ecu has been reflashed with the FILM calibration which uses the ABAT0 strategy", and, asked whether he meant FIRM, "I meant FILM, the FIRM calibration is from a 1.3l Fiesta" [ET20345]. So ABAT0 is a reflash (calibration FILM), not EXIT's stock code. The administrator's "HC = EXIT, HD = EXAM" [FSCC] is read off the same parts list [ATP]. Joined through the part suffix: FILM = HG [ATP] and ABAT0VX = HG [EVT], so ABAT0VX is the FILM file; EXIT = HC [ATP] and 95GBHC = ABAR0G6 [FSOBD]; EXAM = HD [ATP] and 95GBHD = ABAR0AC [EVT]. TACK's strategy is UNKNOWN | FACT that the sources say so for EXIT->ABAR0 and FILM->ABAT0 (no bytes read); INFERENCE for the joins through the part suffix (ABAT0VX = FILM, ABAR0G6 = EXIT, ABAR0AC = EXAM); TACK UNKNOWN |
| AMOK | EEC-V 2.9 24V in the corpus [CALR] \| a listing URL with part prefix 93GB, which fits a late BOA [EVT] | CONFLICT |
| PATS | "there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module"; PATS fitted on that car (one dealer printout) | FACT [FSF][EVT] |
| Layout | 2 banks, 112 KB: "The EXIT ecu is a 2 bank ecu (112k)"; "The first 0x2000 of each bank is null data"; module hardware MLE221 on the EXITs (FoCOM: MLE-221A; parts list: MLE-221 for EXIT) | FACT that the sources say so; no image read [ET20345][FOC-S][ATP] |
| Public image | none: no ABAR, ABAT, EXIT, AMOK or TACK in catalog.tsv or skipped.tsv; the Moates chart's only Scorpio row is "Unknown \| 7GYA \| Scorpio \| 2.9L". J3 reads of two EXIT modules (ABAR0 and the ABAT0 reflash) are attached to eectuning t=20345, behind a login; see roms/wanted-scorpio-24v.md | FACT [CAT][MC][ET20345] |

### Mondeo 2.5 V6, Mk1 and Mk2

| Catch | Part | Module | Years | Note | Label and sources |
|---|---|---|---|---|---|
| GAGE | 94BB-12A650-AA | SMD-357 | 93-96 | (none) | FACT [XA] only; a search for the part number found no second source |
| UGLY | 95BB-12A650-MA | SMD-457 | 95-99 | (none) | FACT [XA] |
| LAND | 95BB-12A650-XA | SMD-586 | 96-00 | "PATS" | FACT [XA] |
| LIFE | 96BB-12A650-SA | SMD-586 | 96-00 | "PATS" | FACT [XA] |

- **Strategy names:** UNKNOWN. The [XA] software column is "#####" for all four.
- **Which generation each code is:** GAGE is the Mk1 EEC-IV V6 code (INFERENCE from the years). LAND and LIFE are probably Mk2 (INFERENCE). Whether they are EEC-IV or EEC-V is UNKNOWN. [XA]'s note "I THINK that ECUs after SME-105 has internal EDIS (after year 94)" is the author's opinion.
- **Mk1 (to 08/1996):** EEC-IV over DCL/CART (fordbook, FCOM "1993 Mondeo 2.5i … EEC-IV"; [EVT] §2, [DCL] §3). Ignition: "EDIS6 module up to 1995ish Mondeo V6 automatic"; "The V6 Mondeo has a 6 post coil" (FACT [EDS]).
- **Mk2 (from 08/1996):** EEC-V. FACT [FOC-M]: "2.5 Duratec-VE (EEC-V) 1996-1997", "2.5 Duratec-VE EEC-V MLF-427 1997", "2.5 Duratec-VE EEC-V MLF-4G7 1998" and later rows. Ignition UNKNOWN. A 1997 owner reports "an external PATS module behind the glove box" (search summary of a forum post, INFERENCE).
- **Generation boundary:** CONFLICT. fordbook and FCOM give EEC-IV before 08/1996 [EVT] \| FoCOM lists EEC-V Mondeo rows from 1995 (Zetec) and the V6 from 1996 [FOC-M]. Reading an image (size and reset stub) would settle it [EV] §1.2.
- **Engine:** Duratec 25, 2544 cc 60° V6, 170 hp (search summary, INFERENCE [WP-DUR]). Market Europe (INFERENCE).
- **Public image:** none (FACT, grep of catalog.tsv). The Moates chart has no Mondeo row; the nearest US relative is "KBAN7 \| BAT0 \| 1999 \| Contour \| SVT" (INFERENCE: same engine family, not the same calibration) [MC].
- **Emulator:** the Mondeo build uses CZAW0/T4J1 as a stand-in [SOF][BLD].

### Other strategies the repo names that have no image

| Strategy / catch code | What is known | Label and sources |
|---|---|---|
| CARD, QUIK, COSY, TCA5 | Escort RS Cosworth GHAJ0 catch codes; CARD V93AB-12A650-CA SMD-190, COSY V95AB-12A650-AA, QUIK SMD-190; only ANTI is in the corpus | FACT [XA][PF1][PF3][CALR] |
| 7GYA, 8GHB | Scorpio 2.9 Cologne 12V program codes in US-oriented lists | FACT [CALR][MC] |
| NVMG8 (6DFD), HWAD (6DBD, 6DNB) | NVMG8 "AU Falcon 5.0" [T] §6; the images are in `roms/public/unknown-layout/`, unclassified and not scanned | FACT [CAT][T] |
| CRAI8, CRAIC, CRAJ0, CVAE7, CVAF1, KMAK6, RVAF3, RVAFB, RYAF0, RYAK1, RYAL0, VHAF7 | eecanalyzer EEC-V folders not imported; CRAJ0 "98 3.8/4.6" in the TunerPro list. CVAF1 has a group since 2026-11-23, from three pcmhacking images | FACT [EA][EV][T] |

## Conflicts

Every CONFLICT cell above, plus the per-image disagreements that do not change a row's label.

| # | Subject | Side A | Side B | Note |
|---|---|---|---|---|
| 1 | GUFB years | 88-93 [MX][MC] | 89-93 [CT][XA][RD]; 88-92 [T] | |
| 2 | GUF1 strategy name | GUF1 [MS][MX][CT][XA] | GUFC [MC] (EEC Editor ships gufc.def) | A9P years: 1988-93 [MC] vs 89-92 [XA] |
| 3 | GUFA years | 88-93 [MC][XA] | 1989-93 [CT] | |
| 4 | DC strategy name | DC [MS] | SD8788 [CT], which also puts DE with DA1/DB1 | The scheme-3 identity separates DC/DE from DA1/DB1, which agrees with [MS] |
| 5 | LUX0 strategy name; DB1 year | LUX0 [MS][T]; DB1 1988 [MC] | SD8788 [CT], 'Unknown' [MC]; DB1 1987 [CT] | |
| 6 | P5X0 vehicle and displacement | 'Truck, 5.0L' [CT] | 6 cylinders in the ROM [IGN]; [MS] says CBAZ0 also covers 3.8 Thunderbirds | INFERENCE: P5X0 is the 3.8 Thunderbird calibration |
| 7 | AHACB strategy name; WAY1 vehicle | AHACB [MS][CT]; WAY1 'Truck, 5.0L, 1995' [CT] | HOG0 and VEX1 separate [MC]; WAY1 'F-150 Lightning' [MC] | Per-image only for WAY1 |
| 8 | GURE years | '89/90 [MS] | 1989-93 [CT] | |
| 9 | GSALI X2P model | 'T_Bird, 5.0L' [CT] | 'Cougar XR7' [MC] | Per image |
| 10 | ANY1 strategy name | ANY1 [MS] | RANG [CT]; W2E1 and 'kip0' [MC] | |
| 11 | X1L fuel metering | 'Alpha-N Strategy' [OE-X1L] | a MAF-shaped curve (29 pts, 0x9A2A) that changes a run when scaled [SCAN] | New in this catalogue. A run that moves one A/D channel at a time would settle which input feeds the curve |
| 12 | PE family cylinders | 4, INFERENCE from the 2.3 turbo displacement [MC][XA] (neither gives a cylinder count) | 8, INFERENCE from a code constant 0x017D7840 [IGN] | Applies to PE, 'PE MAF' and PE_MAF. The ROM has no RPM-constant table, so PIPsC cannot settle it |
| 13 | LHBL names | C3P1: LHBL0 (folder) vs ICY0 [MC]; C3P2/C3P3/ICY1: LHBL0 vs ICY1 [MC] vs LHBH1 [CT] | ALT0: LHBL2 [MS] vs LHBL0 [MC] vs LHBL3 [CT] | |
| 14 | Escort Cosworth ignition and engine code | EDIS-4 SAW in the ROM [IGN]; YBP [WP-ESC] | 'single coil per cylinder' [WP-ESC]; YPT [WP-ESC] | EDIS-4 normally drives a wasted-spark coil pack (INFERENCE) |
| 15 | aa.bin year | 1985 [OE-AA] | '86?' [XA] | That aa.bin is xanthe's row AA is INFERENCE |
| 16 | CDAN6 years | '96/97 [MS]; 1996 [CT] | VID copyright 1998 [ROM] | |
| 17 | LLX4 vehicle (CDAN4) | Cobra coupe [FS1]; '96-97 Cobra 4.6L 32v' [MX] | LLX0-3 are Mustang GT 4.6 in [MC] | The ROM supports Cobra: LLX4's bank 1 is 100 % equal to CCA1 (Cobra) and 91 % to the GT images [ROM] |
| 18 | DDX3 calibration (CDAN4) | file name DDX3: CDAN4C2, F6ZF-12A650-MD [CT][FS1] | the image's own VID reads CDAN4C5 / F6ZFME, DDX4's calibration [ROM] | Per image. The file still differs from DDX4 in 104 bytes. Both are Mustang 4.6 automatic, Federal: DDX3 1996, DDX4 1996-97 [FS1] |
| 19 | CDAN4 manual gearbox name | 'Tremec 5 speed manual' [MCD] | 'Borg-Warner T-45' [WP-MUS] (search summary) | Possibly one unit under two maker names; UNKNOWN |
| 20 | CDAN6 JJE1 vehicle | 'Crown Vic, 4.6L, 1996' [CT] | 1996 Lincoln Town Car 4.6, F6PF-12A650-DFB [FS1], the part number in the image's VID [ROM] | The strategy covers Crown Victoria, Grand Marquis and Town Car [MS] |
| 21 | NGIC9 22AB engine | VCT 4.0 manual, XR6 VCT ute [DT] | I6 [SPUD] | SPUD calls its table incomplete; dantob read the binaries |
| 22 | EEC-V checksums | all 76 sum to zero under their real bank order: the 39 of 2026-11-20 [EV], the 12 added 2026-11-23 [RUN], PYAF2 added 2026-11-25 (a Python copy of the loader's checksum, not an emulator run) [ROM], the 24 eecanalyzer images imported 2026-11-25 (the loader's checksum) [EAI] | catalog.tsv: '8065 multi-bank (not validated)' [CAT] | |
| 23 | 1GAB part number | 91GB-12A650-AB [XA] | AA on some repair lists [G1B] | Target, no image |
| 24 | AMOK | EEC-V 2.9 24V [CALR] | part prefix 93GB, which fits a late BOA [EVT] | Target, no image |
| 25 | Mondeo EEC-IV/EEC-V boundary | EEC-IV before 08/1996 [EVT] | EEC-V Mondeo rows from 1995, V6 from 1996 [FOC-M] | Target, no image |
| 26 | Emulator README M8 row | 'not started' [EMU] | the V1 8065 core is on main (src/lib.rs, Proofs 1-5) [EV] | The emulator_support cells follow [EV] |

**Not conflicts:** CBR2.bin's VID (RZAU1BT, part 4U7AFSA) is the calibration of catch code MRA0 [CT][FS1], not of CBR2 (RZAU1B9, 4W7A-12A650-ACC). The Moates chart's RZAU0 entry and the folder name RZASA concern CBR2 and the folder, not this image. Crown Victoria [CT] and Grand Marquis (its VIN) agree, because [FS1] lists MRA0 for both twin cars. RCX5 is 1996-97 Thunderbird and Cougar in [FS1], and [CT] has a 1996 Thunderbird row and a 1997 Cougar row for it, so [MX]'s '97' fits.

**Open interpretation, not a source conflict:** ANTI's air metering. A MAF-shaped curve is present and read in a run, but scaling it moved only 16 RAM bytes and no output, and [IGN] says ANTI may need a MAP frequency input. The cell stays UNKNOWN until an input model runs it.

## Repo files this catalogue overtakes

These files were left unchanged (this step writes only the catalogue). Their statements below are out of date against the sources now cited.

- [ignition-by-strategy.md](./ignition-by-strategy.md) gives the vehicle as UNKNOWN for ANY1, CZAW0, CZAJL, C1A1, GURE, GSALC, GSALI and DC, and gives PE 8 cylinders by INFERENCE. [MS], [CT], [MC] and [XA] now name the vehicles; [MC] and [XA] give PE as a 2.3 turbo, which points to a four (INFERENCE, conflict 12).
- [dcl-by-strategy.md](../06-diagnostics/dcl-research/dcl-by-strategy.md) §2 gives no vehicle for DC, both CBAZ0 builds, LHBL0/1/2 and AHACB HOG0.
- [roms/public/catalog.tsv](./roms/public/catalog.tsv) marks every EEC-V row 'not validated' (conflict 22).
- [emulator/README.md](../../emulator/README.md) shows M8 (8065) as not started (conflict 26).
- [eec-v.md](../../emulator/docs/plans/eec-v.md) §1.1 calls EXIT 'a corpus claim only, not re-verified'; one owner's forum post [FSF] now names it, with TACK, and eectuning posts link it to ABAR0 [ET20345][ET20343]. §1.3's 'CCAQA: '94-95' now has a source [MS].

## Still unknown

- **Vehicle:** LA, ELK1, VET1, VP1, L2L, 300M/E290, BAN1/KID2, JOY0, SUB2 (no source names them); the model of the dantob 0000/0DDB Falcon; the model of LHBL1/P2Y0 ('trucks').
- **Strategy name:** X1L, M0M2, 8SD, LA, LB2, A1C, JOY0, L2L, 300M/E290, SUB2, aa.bin, the dantob folders (87DA etc. are folder names), and the BOA 1GAB/BABY and every Mondeo code.
- **Engine codes and valves:** no fetched source gives them for most US codes.
- **Air metering:** the A/D channel that feeds each MAF-shaped curve. Until a run moves one channel at a time, 'MAF' from the ROM stays INFERENCE. The type of air meter in LA, LB2, the PE family and aa.bin.
- **Cylinders:** PIPsC for LA, L2L and the dantob strategies; the PE family (conflict 12).
- **Injection:** a bench with no CID or signature PIP cannot tell sequential injection from a fallback mode in the truck and KID2 strategies.
- **EEC-V:** ignition, cylinders from the ROM and fuel metering need the V2 8065 interrupts and HSO. The VID fields `1R23xx` and `2R23xx` are not decoded as part numbers (`4U7AFSA` and `3U7AAMB` are the part numbers 4U7A-12A650-FSA and 3U7A-12A650-AMB [FS1]; fordmods gives WANA and WADE as WR2A-12A650-NA and -DE, the N9XL1 and N9XJ6 VID fields, and later Falcon PCMs with the prefix 3R23 [FMW]). For ATAFF (RUTH) the cylinders, firing order, injector channels and spark output were read statically [ATD], but the engine (Duratec 25 2.5 V6) and the manual gearbox are INFERENCE and the coil hardware is not known; the code level that balances the 12ND calibration (none in the corpus). Whether the MPON image is stock: its VID was edited by a tuner [EV] §4. Transmission for CDAN6 (JJE1), RZAU1 (MRA0) and the CDAN4 codes whose FS1 entry gives none (CCA1, FTE1, LJC1, GLS0, HDD0, JJT0, NYC0, RCX5, SPP5).
- **PATS:** traced in every EEC-V image of 2026-11-20 ([PATS]); VID byte 9:FF13 is not a switch in any of them. Of the images added 2026-11-23, N9XL1 carries the NGIC9 code (enable byte 1:20BE) and ATAFF the CDAN4 query (switch 1:2067), both read statically; N9XJ6 has a fixed-code HSI4 receiver whose effect is not traced; CVAF1, JCOL and MPAL6 list P1260 but hold none of the three traced designs, so their design is not traced [RUN]. Still unknown: the NGIC9 serial-EEPROM part, the RZASA/RZAU1 transponder cipher, the EBC register semantics behind the CDAN query, and which pins carry each PATS line.
- **Raw scan output:** the [SCAN] tools and output (curve scan, patch test, zeroing test) were run from a scratch crate and are not in the repo. The method is below so that it can be repeated.

## How the ROM columns were measured

**Air metering (FACT for each image's result; the vehicle side comes from the sources named).**

1. **Shape scan (static).** Every Ford word function in the ROM that starts with the X = 0xFFFF sentinel and descends to X = 0 was checked. A curve counts as **MAF-shaped** when all of these hold:
   - it has at least 12 points;
   - X is strictly descending;
   - the top X is between 0x3800 and 0x5400 (3.5-5.25 V in A9L's volts x 4096 scale);
   - Y never rises as X falls;
   - Y(top) / Y(lowest non-zero) is at least 20;
   - Y at half the top voltage is under 25 % of Y at the top (convex, exponential-looking).

   A9L's known MAF transfer at 0x8DE2 passes ([ENG] §6.2).
2. **Use test.** Each candidate curve's Y values were scaled by 1.25 in a copy of the image, and one word of a long FF/00 fill run was changed so that the 16-bit word sum (the Ford checksum) stays the same. A control copy changed two fill words by -0x100 and +0x100 instead. Each copy ran 3 s with a PIP square wave at cylinders/2 per rev and 1500 RPM, once with all A/D at 0x200 and once at 0x300, and RAM 0x000-0xFFF and the HSO log were compared with the unmodified run.
   - The control was clean in 76 of the 77 images tested (aa.bin is the exception).
   - Every MAF-shaped curve in a running 8061 image changes the run: about 75-320 RAM bytes differ, and the HSO stream first differs between event 205 and event 2176. The exceptions are ANTI (16 RAM bytes, no output change) and P3M (8065, no interrupts).
3. **Why not a zeroing test.** Zeroing a curve's reads also changes every run, but so does zeroing a control region inside the checksum range, because the checksum routine reads every byte. So zeroing results are not used.

**Validation against sources.** All 19 images of strategies a source calls MAF (GUFB, GUF1, GUFA, AHACB/VEX1) have the curve and use it. None of the 9 images a source calls speed density (LUX0, 8SD, dantob 87DA and 91DA) has one, nor do the 4 that are speed density by name or year only (LA3_SD, DC).

**How far to trust it.**
- A positive result is strong evidence of a MAF strategy, because no known speed-density image has one. It stays INFERENCE because the A/D channel was not identified.
- A negative result is weak. Known false negatives: A9L2's rewritten curve starts at 0x51EC, not at the sentinel; LA, LA3, LB2, PE and aa.bin keep an airflow-type curve in a different scale (X up to 0xE640, A/D left-justified) that the volts rule does not accept. Known false positives, exposed by the use test: A1C 0xB342 and JOY0 0xD168 are searched with an RPM-type input (0x1770), so they are RPM functions.
- 'Speed density' from the ROM is INFERENCE from absence alone, except where a source says so.

**Injector pattern (bench).** From the PIP sweeps [SW]: HSO events per PIP per channel in the last second of a run with a 50 % PIP square wave and all A/D at 0x200, each image at its own rate (cylinders/2 per rev; GSALI X2P and GSALC E1X at 4/rev, their 6-cylinder siblings at 3/rev). Each pulse is two HSO events.
- 'N ch once per cycle': N channels each pulse once per 720° (FACT). With N equal to the cylinder count this is sequential injection (INFERENCE). A9L is sequential (FACT, Outinj = 1 [ENG]).
- 'ch6, ch7 twice per cycle': two channels each pulsing once per rev, which is bank fire (INFERENCE).
- One channel, or 4x per cycle: UNKNOWN. The bench has no CID or signature PIP, so a sequential strategy may be in a fallback mode.
- Other periodic channels (ch2, ch4, ch8/ch9, narrow ch0/ch1 pulses) are left out; they are other outputs or unknown.

**Cylinders and ignition.** Cylinders are FACT from the run-time PIPsC index into Ford's RPM-constant table (cyl.tsv), or the static read for DC/LUX0 [IGN]; from the OpenEEC README for aa.bin ('2.8 V6'); and from the Falcon lists for dantob. The LA3 family, 8SD and the PE family have no RPM-constant table; their counts are INFERENCE from the displacement. Ignition is [IGN]'s classes A-D: 'SAW code present, off' means the SAW arithmetic exists and a calibration byte selects SPOUT; 'no SAW code' means none of the six SAW byte patterns occurs. The EDIS module type on the real car is INFERENCE from the SAW output.

**DCL.** From [DCL]. The two designs ('9600 group': Go CART CCR 0x92, DUCE at 0940-096E; '19200 group': CCR 0x93, port 092F, no DUCE) are an INFERENCE of [DCL]. Every DCL-on image starts with a 2400-baud UART handshake except DZA1. Whether a module has the CART chip and RS-485 pins fitted is UNKNOWN.

**EEC-V VID and banks (FACT [ROM]).** The VID text was read from the top 256 bytes of the VID bank (file offset 0x3FF06 in 256 KB images). 112 KB files were split at 0xE000; bank 1 is the half with the `27 FE 0C 20` header. For 256 KB files the bank order [0, 1, 8, 9] is INFERENCE (a strong one): the checksum alone allows several orders, and the content clues pick this one [EV] conflict K7. Bank similarity is equal bytes at equal offsets over bank 1.
