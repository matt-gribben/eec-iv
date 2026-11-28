# Code descriptions: every trouble code each strategy can set, with a sourced human description (scan-tool plan §3.5, step SC4)

2026-11-28, branch `claude/affectionate-albattani-xd77hv` at cd1d6ba, for
`emulator/docs/plans/scan-tool.md` §3.5. Labels: **FACT** = code bytes at the address given, a
run, or a page of a document; **INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** =
not found, bounded by what was searched. Addresses are plain `addr` for the 8061 images and
`bank:addr` for the 8065 images. No code, ledger or test was changed. The data files this note
backs are `emulator/definitions/codes/*.toml` (§5).

## Summary

- **Eleven ledgers** declare `self_test`, `obd` or `dcl`: GUFB (A9L), 50a1cbf8 (VET1), 58665f2f
  (ANY1), CZAW0-e708e5b1 (T4J1), GHAJ0 (ANTI), CBAZA, b35a6967 (X1L), ATAFF (RUTH),
  CDAN4-1ade4466 (FTE1), NGIC9, RZAU1 (CBR2). Every code table is listed in full (§4), read from
  the ROM bytes at the ledger's `scalar.code_table` (and, for CBAZA and X1L, the stored-code table
  the DCL list builder reads). On-demand (KOEO / KOER) codes of the EEC-IV strategies are listed
  from a scan of every call to each strategy's code-saving routine (§2.2), the existing notes and
  the runs; that list is a lower bound (other helpers post codes too), said so per strategy.
- **Four families**, 603 entries: `ford-eec-iv-2digit` 70 (67 FACT from Ford's GUFB strategy
  book, 3 INFERENCE), `ford-eec-iv-3digit` 182 (169 FACT from Ford's 1994-95 US service text, 13
  INFERENCE), `sae-obd2-generic` 189 FACT and `ford-obd2` 162 FACT (both from Ford's own OBD-II
  DTC definitions list, revision 2007-10-17).
- **DCL codes are the flash codes** (§3): CBAZA's and X1L's DCL code list is the same RAM list the
  STO code output flashes, with the same numbers (BCD). No separate DCL family is needed.
- **Coverage** (§6): RUTH 190/190, NGIC9 102/102, CBR2 225/225, FTE1 183/184 (U1256 missing),
  A9L 51/51, CBAZA 91/94, X1L 53/54, ANY1 100/111, T4J1 114/128, VET1 93/112, ANTI 95/114. The gaps
  (§9) are mostly EDIS coil codes (228-237), adaptive-idle 413/414, and ANTI's European codes.
- **Findings for the system** (§7): (1) GUFB's ledger reads A9L's code table as `decimal`, but the
  ROM sends each byte as BCD digits (0x51 is flash code 51, not 81): the ledger needs
  `code_format = "bcd"` with a byte width, which the format does not offer yet; (2) A9L's table
  is 37 entries, not 40; (3) a two-digit KOEO "10" is the separator, not a code; (4) a per-strategy
  `[codes]` entry needs an UNKNOWN form that stops the fall-through to a family whose words are
  wrong for that strategy (§8).

## 1. Sources

| Tag | Source | Grade |
|---|---|---|
| S-GUFB | Ford EEC-EPCD, GUFB strategy book (FoMoCo 1989), section 30 "Error code description", pages 30-2 to 30-4: `research/10-sources/pdfs/GUFB-strategy-book.txt` lines 72740-73040 (the page number is the footer printed after each page's text, as `hsi-koeo-research/sto-format.md` §0 cites it). The GUFB family is A9L's (sto-format.md §0) | FACT for the GUFB line (1989-93 Mustang 5.0) |
| S-WM94X | Ford service text for the **1994 Ford Explorer 2WD V6-245 4.0L**, "Diagnostic Trouble Codes (DTC) › Codes by Number", as workshop-manuals.com reproduces it: `https://workshop-manuals.com/ford/explorer_2wd/v6-245_4.0l/a_l_l__diagnostic_trouble_codes_(_dtc_)/codes_by_number/` + `code_111_120_(_112_113_114_115_116_117_118_119_)/system_information/system_diagnosis/` (one page per range of ten, with sub-pages), fetched 2026-11-28. Some codes' text is an image there (174, 178, 194, 195, 335 on this vehicle, 998) | FACT for the VET1 / ANY1 line (1993-94 Explorer 4.0) |
| S-WM95M | The same for the **1995 Ford Mustang V8-302 5.0L Cobra** (`/ford/mustang/v8-302_5.0l_cobra/...`); its text equals S-WM94X wherever both have a code, and adds 193, 335, 551, 692 | FACT for the CBAZA line (J4J1 is the 1995 Cobra) |
| S-WM91R | The same for the **1991 Ford Ranger 4WD V6-245 4.0L**: charts 6.0 (KOEO), 8.0 (engine running) and 10.0 (continuous) "Truck 2-digit service code chart", images `/ford/ranger_4wd/v6-245_4.0l/Page-0001.png` to `Page-0003.png`. They map each code to a pinpoint test per engine, columns 2.3L to 7.5L including **3.0L MA EFI**; they give no descriptions | FACT for which codes apply to a 1991 truck engine |
| S-FMDTC | Ford Motor Company, "OBD-II Diagnostic Trouble Code Definitions", revision date October 17, 2007, 97 pages: `https://cdn.shopify.com/s/files/1/0067/5813/7919/files/Ford_Master_DTC_List.pdf` (a reseller's copy of a Ford document). Page numbers are the PDF's | FACT for Ford's definition of each code (one per code, Ford-wide; P0 / P2 rows are Ford's copy of SAE J2012) |
| S-PCED04 | 2004 Ford Service Manual, Powertrain Control/Emissions Diagnosis, section 4 (Crown Victoria / Grand Marquis among its vehicles): `https://octopup.org/img/sportsmobile/manuals/2004-Ford-Service-Manual--Powertrain-Control--Emissions-Diagnosis.pdf` (1304-page scan with OCR) | FACT; used to confirm CBR2-era P-codes (P0602, P1285, P1639, P2004 found in its DTC descriptions) |
| S-ATRA | ATRA, *Testing Electronic Transmission, Domestic Vehicles*, ch. 4, pp. 61-73, three-digit chart: `https://atracom.blob.core.windows.net/manuals/general/tetdv/tetdv-c4c.htm` (its two-digit chart is an image) | INFERENCE (trade manual, no Ford source named) |
| S-RS2, S-RS3 | Ranger Station two- and three-digit charts (`research/06-diagnostics/sources.md` S6, S7) | INFERENCE (secondary) |

Searched without a usable result: SAE J2012 (not in the corpus; S-FMDTC stands in, said so per
file); a Ford of Europe EEC-IV three-digit list (none found on the web; workshop-manuals.com's
Mondeo 1997 303-14 page sends the reader to FDS 2000 and lists no codes; its Escort/Orion manual
has no engine-management codes); manuals.autorepairshq.com (connection refused through the proxy,
not retried); otctools.com code-reader manuals (404).

## 2. Method

### 2.1 Code tables

Read from each image at the ledger's `scalar.code_table` (FACT, bytes; the EEC-IV ledgers carry
them as `reference`, the EEC-V tables were read here from `roms/` with the offsets 1:79DA =
file 0x179DA for RUTH, 1:5942 = 0x3942 for FTE1, 1:80A8 = 0x180A8 for NGIC9A5, 1:8CD2 = 0x18CD2
for CBR2, each found by its first words as `stored-codes-v4r.md` gives them). EEC-IV words are BCD
(0x0112 = code 112, `CodeFormat::Bcd`); EEC-V words are OBD-II codes (bits 15-14 the letter).

### 2.2 On-demand codes (EEC-IV)

Each 8061 strategy saves an on-demand code through one routine that fetches its argument from the
bytes after the call (FACT, listing: `call <fetch>` with count byte 1 or 2, then `stb/stw` into the
list):

| Strategy | Save routine | Inline argument | List |
|---|---|---|---|
| A9L | 0x7BAE (call 0x77BE, count 1; 0x7BB8 `stb R1a,[R30+342]`) | 1 BCD byte | 0x0342 |
| X1L | 0x30F7 (call 0x2D1C, count 1) | 1 BCD byte | 0x0382 |
| VET1 | 0x47AF (call 0x418A, count 2) | BCD word | |
| ANY1 | 0x3C02 (`ANY1.md` §9.3) | BCD word | |
| T4J1 | 0x470C (call 0x4122, count 2) | BCD word | 0x06B2 |
| ANTI | 0x4726 (call 0x41D0, count 2) | BCD word | 0x0352 |
| CBAZA (ZA0) | 0x461B (call 0x4097, count 2) | BCD word | 0x072A |

Every `scall` (0x28-0x2F + offset) and `lcall` (0xEF + word) in the image whose target is the save
routine was found by a byte scan, and the inline argument read; only BCD-valid values are kept
(scratchpad tool `callscan.py` / `codes_at.py`, rewritable from this paragraph). Helper routines
with the code first in a longer argument list were read the same way: the output-circuit helpers
(ZA0 0x4295, T4J1 0x430B, VET1 0x4608 and 0x4694, ANY1 0x3AC4, ANTI 0x459F: code word, mask,
register, limit) and the EGR range helpers (ZA0 0x3EFE, VET1 0x4023, ANY1 0x3657, ANTI 0x4069:
code word first), and the range helpers A9L 0x796C and X1L 0x2EE9 (limit, RAM word, code byte).
A scan of a data byte that happens to look like a call can add a false site; the four values that
the ANY1 helpers 0x396E / 0x3C16 / 0x3FFD gave (110, 114, 120 as inline RAM addresses) were
rejected for that reason, and only single-purpose save routines are used. A code posted by any
other path (another helper, a computed code such as the cylinder-balance codes) is not in the
scan: **each on-demand list below is a lower bound**.

## 3. DCL codes are the flash codes (FACT)

- **CBAZA (ZA0):** the code output step 0x2C68 sends the list at 0x072A word by word through the
  STO digit sender 0x2CCC (0x2C7F `ldw R30,72a`; 0x2C83-0x2C86 `ldw R32,[R30++]; scall 2ccc`), and
  DCL command 25 sends the same list (5C84 `ldw R38,72a`; `[dcl] koeo_list` in the CBAZA ledger).
  The continuous-code builder 0x2E06 puts 0x0512 (KAM lost) or 0x0111 (pass) and then the bitmap's
  codes from the table at 0x2AE8 into it (0x2E13 `ldw R3a,512`, 0x2E1A `ldw R3a,111`, 0x2E49
  `ldw R3a,[R30+2ae8]`). Runs: `dcl_faults` reads 512 at every rate
  (`dcl-research/resolved/koeo19200.md` §6), the STO and the wire agree.
- **X1L:** the list at 0x0382 holds BCD bytes (0x2537-0x2543 store 0x15 or 0x11, then the bitmap
  codes from 0x229A); command 25 sends it and the STO routine flashes it (`koer.md` §3: "the list
  is the KOEO list"). The KOEO run list 22 26 23 79 85 87 (`koeo19200.md` §5) is two-digit flash
  code numbers.
- So a DCL code takes its description from the strategy's flash-code family (two-digit for X1L,
  three-digit for CBAZA).

## 4. Codes per strategy

### 4.1 A9L (GUFB; 1989-93 Mustang 5.0; two-digit)

- **Continuous table** 0x7143, BCD bytes, KAM bits 0x07C4.. MSB first (FACT,
  `sto-format.md` §4; 0x70D5-0x70FA). The scan loop runs R1a = 1..37 (`cmpw R1a,25` at 0x70E1), so
  the table is **37 entries**: 51 54 61 64 53 - 63 87 - 14 18 - 22 91 41 - 31 32 33 34 35 - - - 29
  - - - - ff ff ff 95 96 56 66 67 (23 codes; "-" = 0, ff = 3 entries never sent). The ledger's
  bytes 38-40 (0x0D, 0x78, 0x8C) are past the loop (FACT) and are not codes.
- **Fixed codes:** 11 pass and 15 KAM invalid (0x70C4-0x70D0 `ldzbw R32,15` / `11`).
- **KOEO** (FACT, `sto-format.md` §3 and `a9l-selftest.md`): 15 19 21 22 23 24 26 31 32 34 35 51
  53 54 56 61 63 64 67 79, output circuits 81 82 84 85 87, pump 95 96 (52 skipped: PSPS off).
- **Save-routine scan** (0x7BAE, FACT listing): 11 15 22 25 33 41 42 44 45 46 51 52 53 54 56 61 63
  64 66 67 73 74 75 77 79 90 91 92 94 95 96 98; range helper 0x796C: 12 13 18 19 51 53 54 61 63 64.
  KOER codes 25 (0x803C), 73 (0x8032), 77 (0x8029), 74/75 (0x8055/0x805C), 90 (0x816B).
- **UNKNOWN:** the cylinder-balance codes 10-80 (computed, not inline).

### 4.2 X1L (b35a6967; 1991 Ranger 3.0; two-digit; DCL)

- **Continuous table** 0x229A, 36 BCD bytes read by 0x2546-0x2570 (`[R1a+2299]`, R1a = 1..36;
  FACT): 14 16 17 18 19 21 22 24 27 28 29 31 32 33 34 35 41 45 46 48 49 51 53 54 56 61 63 64 66 67
  73 87 88 91 95 96. Fixed: 15, 11.
- **Save-routine scan** (0x30F7): 11 15 16 18 22 25 28 33 41 42 44 45 46 48 51 52 53 54 56 61 63
  64 66 67 72 73 74 77 79 88 91 92 94 95 96 98; helper 0x2EE9: 12 13 18 19 51 53 54 61 63 64.
  Runs: KOEO 22 26 23 79 85 87; KOER 74, 77; KAM 15.
- **Which codes apply to this engine** (S-WM91R, column 3.0L MA EFI; X1L's KOEO run posts 26, a
  MAF code, which only the MA column carries among the 3.0L columns: INFERENCE that X1L is that
  engine): KOEO 15 19 21 22 23 24 26 51 53 54 56 61 63 64 66 67 79 85 86 87 89 95 96; engine
  running 12 13 18 21 22 23 24 26 41 42 56 72 73 74 77 98; continuous 14 15 18 22 29 41 45 51 53 54
  56 61 63 64 66 87 95 96. Every KOEO run code of X1L is in that column (FACT, both). Continuous 45
  goes to pinpoint H1 (the fuel-control test 41 also uses), **not** a thermactor test, so GUFB's
  meaning of 45 does not apply to X1L (§8).
- The table codes 16 17 27 28 31-35 46 48 49 67 73 88 91 have no continuous entry for 3.0L MA in
  chart 10.0: INFERENCE that the calibration never sets them (a trace of the bits' setters would
  confirm). The KOER script posts 28, 48, 88 and 18 at 0x3183-0x3195 from R23 bits 7, 6, 5 and 4
  (`jnb B7,R23` ... `jnb B4,R23`), after the range codes from R22 bits (0x3150-0x317A; FACT,
  bytes); what sets those R23 bits is UNKNOWN.

### 4.3 VET1 (50a1cbf8; 1994 Explorer 4.0; three-digit)

- **Continuous table** 0x2A56, 79 words (FACT, ledger): 112 113 117 118 121 122 123 124 125 126
  157 158 171 172 173 174 175 176 177 178 179 181 182 183 184 185 186 187 188 189 191 192 194 195
  211 212 214 215 216 217 218 222 223 224 227 228 229 231 232 233 234 235 236 237 238 239 241 243
  315 316 326 327 332 336 337 338 339 344 345 413 414 415 416 452 528 536 542 543 556.
- **Save-routine scan** (0x47AF): 111 112 113 117 118 122 123 126 129 136 137 157 158 167 172 173
  213 218 222 223 224 226 311 313 314 317 332 341 511 519 521 522 536 538 539 542 543 573 576 577
  998. Output circuits (0x4608, 0x4694): 551 (R46.4) 552 556 558 563 564 565 566 (R46.1, ss34) 629
  (tcc); EGR (0x4023): 326 327 336 337. Runs (`vet1-definition/profile-trace.md` §9): 159, 121,
  522, 335, 539, 226, 556, 558, 565, 566, 629, 543, 542, KOER 172, 129, 536, 538; KAM 512.

### 4.4 ANY1 (58665f2f; 1993-94 Explorer and Ranger 4.0; three-digit)

- **Continuous table** 0x231A, 75 words (FACT, `edis-native/ANY1.md` §9.3): VET1's list without
  315 316 344 345 413 414 415 416 and with 139 144 328 334.
  In full: 112 113 117 118 121 122 123 124 125 126 139 144 157 158 171 172 173 174 175 176 177 178
  179 181 182 183 184 185 186 187 188 189 191 192 194 195 211 212 214 215 216 217 218 222 223 224
  227 228 229 231 232 233 234 235 236 237 238 239 241 243 326 327 328 332 334 336 337 338 339 452
  528 536 542 543 556.
- **KOEO / KOER** (FACT, ANY1.md §9.3-9.4): 112 113 117 118 122 123 126 129 136 137 157 158 159 167
  172 173 213 218 222-226 311-314 327 328 332 334 335 337 341 411 412 513 519 521 522 536 538 539
  542 543 576 577 998; output circuits 553 556 558 564 565 566 629. The scan adds 111, 511, 552,
  563, 326, 336.

### 4.5 T4J1 (CZAW0-e708e5b1; 1994-95 Thunderbird 3.8 SC; three-digit)

- **Continuous table** 0x2B1A, 87 words (FACT, `t4j1-definition/profile-trace.md` §6): 112 113
  117 118 121 122 123 124 125 126 157 158 171 172 173 175 176 177 179 181 182 183 184 185 186 187
  188 189 191 192 211 212 214 215 216 217 227 228 229 231 232 233 234 235 236 237 238 239 241 243
  315 316 326 327 332 336 337 413 414 415 416 452 461 528 536 542 543 556 617 618 619 624 628 637
  638 639 642 645 646 647 648 656 657 659 667 668 675.
- **KOEO / KOER** (FACT, profile-trace.md §6, §14.2): 511, 116-118, 126, 158/159, 112-114, 636-638,
  522, 539, 654, 519, 341, 226, 513, 121-123, 335, output circuits 552 556 564 563 562 558 565 621
  622, pump 542/543, EPC 624/625 (not run on T4J1); KOER 998, 411/412, 136/137/172/173, 311/313/
  314/317, 213, 332/337, 538/129/167/225, 536, 521, 632, 090. The scan (0x470C, 0x430B) agrees and
  adds 111 and 652.

### 4.6 ANTI (GHAJ0; 1994-96 Escort RS Cosworth, Europe; three-digit)

- **Continuous table** 0x2A4C, 81 words (FACT, `anti-definition/profile-trace.md` §5): 112 113 117
  118 121 122 123 124 125 126 128 157 158 171 172 173 174 175 176 177 178 179 181 182 183 184 185
  186 187 188 189 191 192 194 195 211 212 214 215 216 217 218 222 223 224 227 228 229 231 232 233
  234 235 236 237 238 239 241 243 326 327 332 336 337 338 339 352 353 413 414 415 416 452 523 528
  536 542 543 556 612 615.
- **KOEO / KOER** (FACT, profile-trace.md §5, inline at 0x4726): 111 511 126 522 539 519 341 226
  614 613 543 542 998 112 113 117 118 122 123 158 157 222 218 223 224 173 137 172 136 314 311 313
  213 332 538 129 167 225 536 521 090; 159, 116, 114 (range); output circuits 556 561 552 551 564
  563, 565 (DUCE test 0x4643), 558; EGR helper 0x4069: 326 327 336 337; KAM 512.
- **ANTI is a European car**: no Ford of Europe EEC-IV code list was found (§1), so every ANTI
  description from the US family is INFERENCE for ANTI, whatever its label in the file, until a
  Ford of Europe list or a trace confirms it (§8).

### 4.7 CBAZA (1994-95 Mustang 5.0, SN95; three-digit; DCL)

- **Continuous table** 0x2AE8, 62 words, read by 0x2E06-0x2E4E for the code list and cleared by
  DCL command 02 (`commands.md` §2); identical in all nine member images (FACT, bytes): 112 113 117
  118 121 122 123 124 125 157 158 171 172 173 175 176 177 179 181 182 183 184 185 186 187 188 189
  191 192 211 212 326 327 328 332 334 336 337 413 414 415 416 452 461 536 542 543 556 617 618 619
  624 628 637 638 639 656 657 659 667 668 675. Fixed: 512, 111.
- **Save-routine scan** (0x461B): 111 112 113 117 118 122 123 129 136 137 157 158 167 172 173 213
  225 311 312 313 314 332 341 511 522 536 538 539 542 543 624 625 632 636 637 638 652 654 998;
  output circuits (0x4295): 552 553 556 563 564 621 622; EGR (0x3EFE): 326 327 328 336 337. Runs:
  KOEO 159 121 334 539 552 553 556 564 563; KOER 159, and 116 121 172 213 334 411 543 with the MAF
  in range (`koer.md` §3); KAM 512.

### 4.8 EEC-V strategies (OBD-II)

Each table entry is a code the strategy can store (FACT, the record layout: `stored-codes-v4r.md`,
`r3-obd-selftest.md` §6.1). Tables read from the images (FACT, bytes):

- **RUTH (ATAFF)**, 1:79DA, 190 words: P0112 P0113 P0117 P0118 P0125 P0102 P0103 P1120 P0122 P0123
  P0320 P0335 P0340 P0351 P0352 P0353 P0354 P0355 P0356 P0357 P0358 P0359 P0360 P0350 P1351 P1356
  P1357 P1359 P1358 P1504 P1505 P1506 P1507 P1516 P1517 P1518 P1520 P1537 P1538 P0705 P0707 P0708
  P0743 P0750 P0751 P0755 P0756 P0500 P0715 P1742 P1744 P1747 P1121 P1380 P1381 P1383 P0326 P0442
  P0443 P0446 P0452 P0453 P0455 P1443 P1450 P1451 P0412 P0130 P0131 P0132 P0133 P0135 P0136 P0138
  P0141 P0150 P0151 P0152 P0153 P0155 P0156 P0158 P0161 P1133 P1134 P1153 P1154 P0400 P0401 P0402
  P1400 P1401 P1405 P1406 P1409 P0420 P0430 P1130 P1131 P1132 P1150 P1151 P1152 P0300 P0301 P0302
  P0303 P0304 P0305 P0306 P0307 P0308 P0309 P0310 P1309 P0171 P0172 P0174 P0175 P1000 P0460 P0505
  P0605 P0603 P0712 P0713 P1100 P1101 P1116 P1124 P0230 P0231 P0232 P1650 P1651 P1703 P1112 P0325
  P1117 P1125 P1127 P1128 P1129 P0703 P0704 P1500 P1270 P1743 P1751 P1756 P1512 P1513 P1519 P1789
  P1408 P1460 P1461 P1462 P1463 P1464 P1474 P1479 P1705 P1706 P1709 P1711 P1780 P1746 P1788 P1137
  P1138 P1157 P1158 P1783 P0731 P0732 P0733 P0734 P0741 P1767 P1390 P1501 P0503 P1001 P0552 P0553
  P1550 P0121 P1260 U1451.
- **FTE1 (CDAN4-1ade4466)**, 1:5942, 184 words: P0112 P0113 P0117 P0118 P0125 P1742 P1744 P1747
  P0750 P0755 P0102 P0103 P1120 P0122 P0123 P0720 P1121 P0500 P0705 P1704 P0707 P0708 P0743 P0751
  P0756 P0320 P0340 P0351 P0352 P0353 P0354 P0350 P1351 P1356 P1357 P1358 P1359 P1504 P1505 P1506
  P1507 P1516 P1517 P1518 P1537 P1520 P1538 P0442 P0443 P0446 P0452 P0453 P0455 P1443 P1444 P1445
  P1450 P0411 P0412 P1413 P1414 P0130 P0131 P0132 P0133 P0135 P0136 P0138 P0140 P0141 P0150 P0151
  P0152 P0153 P0155 P0156 P0158 P0160 P0161 P1133 P1134 P1153 P1154 P0400 P0401 P0402 P1400 P1401
  P1405 P1406 P1409 P0420 P0430 P1130 P1131 P1132 P1150 P1151 P1152 P0300 P0301 P0302 P0303 P0304
  P0305 P0306 P0307 P0308 P0171 P0172 P0174 P0175 P0325 P0503 P0505 P0605 P0703 P0704 P0712 P0713
  P0741 P1000 P0230 P1100 P0231 P0232 P0721 P0781 P0782 P0783 P1270 P1112 P1117 P1125 P1127 P1128
  P1129 P1137 P1138 P1157 P1158 P1408 P1460 P1469 P1474 P1479 P1500 P1501 P1519 P1512 P1513 P0603
  P1703 P1741 P1746 P1461 P1462 P1463 P1705 P1706 P1709 P1780 P1783 P1116 P1124 P1390 P1101 P1650
  P1651 P1711 P1743 P1751 P1756 P1781 P1464 P0126 P1230 P0121 P1231 P1232 U1256 P1260 U1451 P1001.
  The 184-entry end is the ledger's INFERENCE (the bytes after it are not codes).
- **NGIC9 (NGIC9A5)**, 1:80A8, 102 words; entries 0-64 can be stored, 65-101 are self-test results
  only (`stored_count = 65`): P0107 P0108 P0112 P0113 P0117 P0118 P0122 P0123 P0131 P0201 P0202
  P0203 P0204 P0205 P0206 P0230 P0320 P0325 P0326 P0327 P0337 P0340 P0350 P0351 P0352 P0353 P0443
  P0480 P0481 P0500 P0532 P0533 P0534 P0562 P0706 P0707 P0708 P0712 P0713 P0743 P0748 P0753 P0758
  P0763 P0768 P0778 P0784 P1182 P1221 P1348 P1349 P1358 P1380 P1433 P1434 P1436 P1437 P1463 P1465
  P1520 P1535 P1653 P1655 P1712 P1768 | P0106 P0111 P0116 P0121 P0171 P0172 P0263 P0266 P0269 P0272
  P0275 P0278 P0335 P0506 P0507 P0531 P0603 P0605 P0606 P0710 P1125 P1156 P1159 P1167 P1259 P1260
  P1269 P1347 P1370 P1435 P1438 P1464 P1471 P1472 P1650 P1651 P1705.
- **CBR2 (RZAU1)**, 1:8CD2, 225 words: P0420 P0430 P1464 P0537 P0538 P0645 P1461 P1462 P1463 P0112
  P0113 P0102 P0103 P0106 P0107 P0108 B2103 B1681 B1600 B1602 B1601 B1213 B1342 B2431 P0460 P0461
  P0462 P0463 P1000 P1100 P1112 P1117 P1125 P1500 P1127 P1128 P1129 P1137 P1138 P1157 P1158 P0201
  P0202 P0203 P0204 P0205 P0206 P0207 P0208 P0209 P0210 P1408 P0116 P0128 P1288 P1289 P1290 P0190
  P0191 P0192 P0193 P1233 P1235 P1237 P0180 P0230 P0231 P0232 P0511 P0507 P0506 P0518 P0320 P0340
  P0350 P0351 P0352 P0353 P0354 P0355 P0356 P0357 P0358 P2004 P2005 P2006 P2007 P2014 P2019 P2008
  P0602 P1635 P0603 P0605 P1270 P0552 P0553 P1550 P1703 P1650 P1651 U1051 P1285 P0741 P0781 P0782
  P0783 P1742 P1744 P0751 P0756 P1728 P1729 P1741 P1743 P1783 P0722 P1702 P1705 P1709 P1780 P1781
  P1711 P1710 P1713 P1718 P0720 P0500 P0705 P0707 P0708 P1704 U1039 P0712 P0713 P0503 P0704 P0721
  P1502 P1636 P0740 P0743 P1746 P1760 P0750 P0753 P0755 P0758 P1714 P1715 P1740 P1747 P1124 P1120
  P0122 P0123 P0068 P0121 P0480 P0505 P1501 P1001 P1101 P0622 P0325 P0330 P0451 P0452 P0453 P0443
  P0446 P0315 P0606 P1336 P0442 P0455 P1450 P0132 P0133 P0135 P0136 P0138 P0141 P0152 P0153 P0155
  P0156 P0158 P0161 P1133 P1134 P1153 P1154 P2195 P2196 P2197 P2198 P0400 P0401 P0402 P0405 P0406
  P1405 P1406 P0403 P1639 P1633 P1299 P0456 P0457 P0148 P0171 P0172 P0174 P0175 P0316 P0300 P0301
  P0302 P0303 P0304 P0305 P0306 P0307 P0308. A record whose calibration enable byte is 0 can never
  be stored (`stored-codes-v4r.md` §3); which of the 225 this calibration enables was not read.

## 5. The families (`emulator/definitions/codes/`)

| File (family) | Format | Entries | FACT | INFERENCE | Main source | Who uses it |
|---|---|---|---|---|---|---|
| `ford-eec-iv-2digit.toml` | decimal | 70 | 67 | 3 (25, 72, 73) | S-GUFB | A9L, X1L |
| `ford-eec-iv-3digit.toml` | decimal | 182 | 169 | 13 (90, 174, 178, 182, 183, 191, 192, 227, 233, 239, 242, 243, 998) | S-WM94X, S-WM95M | VET1, ANY1, T4J1, ANTI, CBAZA |
| `sae-obd2-generic.toml` | obd2 | 189 | 189 | 0 | S-FMDTC (P0, P2) | RUTH, FTE1, NGIC9, CBR2 |
| `ford-obd2.toml` | obd2 | 162 | 162 | 0 | S-FMDTC (P1, B1, B2, U1) | RUTH, FTE1, NGIC9, CBR2 |

- Every `text` is the source's words shortened (at most 60 characters, no full stop); the `src`
  names the source, the page or range, and for OBD-II Ford's full wording.
- **Meanings vary by line.** The two-digit file is the GUFB (1989 Mustang 5.0) chart; S-RS2 shows
  how much the two-digit codes move between engines (16, 17, 28, 45-49, 57-59, 62, 65, 68-72,
  81-89, 91-99 each have several meanings), and S-WM91R confirms it for X1L's 45. The three-digit
  file is the 1994-95 US car and truck text; the codes are stable across the 1994 Explorer and the
  1995 Mustang (every code both have means the same; the wording differs only in 337's "valve
  position sensor"). ANTI is European (§4.6). Per-strategy
  overrides: §8.
- **FACT here means the description is the cited source's.** Whether the source applies to a
  strategy of another line is the INFERENCE the note states (§4.2, §4.6, §8). OBD-II: S-FMDTC is a
  2007 revision; a 1996-2004 strategy's code means the same where the ROM test was traced (§6); a
  Ford P1 code reassigned between 1996 and 2007 would show the 2007 words (none found among the
  traced codes).
- **Two-digit "10".** In a KOEO flash sequence the single pulse 10 is the separator between the
  on-demand and the continuous codes (sto-format.md line 153); the family entry 10 (cylinder 1
  low) is a KOER cylinder-balance code. A front end must not describe the separator.

## 6. Where the ROM decides the meaning (trace against description)

| Strategy | Code | What sets it (FACT, the cited trace) | Description | Agrees |
|---|---|---|---|---|
| A9L | 61 / 51 / 21 | ECT ch 8 below 40 counts / above 935 / outside 63-717 (sto-format.md §3.3) | grounded 254 °F / open -40 °F / out of self-test range | yes |
| A9L | 22 | BP half period outside 1200-1783 ticks | MAP/BP out of self-test range | yes |
| A9L | 87, 95, 96 | OCC on the pump; FPM on with pump off; FPM off with pump on | pump circuit; open ECA to ground; open battery to ECA | yes |
| A9L | 19 | key power ch 2 below 200 counts | failure in EEC reference voltage | partly (the ROM reads key power) |
| A9L | 81 / 82 | OCC on R47 b4 / b3 (the listing's AM2 / AM1) | AM1 / AM2 (GUFB 30-3) | **CONFLICT**, §8 |
| ANY1, T4J1, VET1 | 117 / 118, 112 / 113 | ECT, ACT below 40 / above 935 counts | below minimum (254 °F) / above maximum (-40 °F) | yes |
| T4J1 | 158 / 159 | KOEO MAF ≥ 980 counts / 60-979 | MAF above maximum / higher or lower than expected | yes |
| ANY1, VET1, T4J1 | 539, 522, 226, 341 | HSI 4 high; NDS in drive; IDM missing; octane port bit | A/C on; not in P/N; IDM not received; octane pin | yes |
| VET1, T4J1 | 543 / 542 | pump on and FPM low / pump off and FPM high | fuel pump secondary circuit | yes |
| VET1 | 556, 558, 565, 566, 629 | OCC on fp, evr, canp, ss34 (LSO 1), tcc (runs `koeo_occ_no_*`) | pump relay, EVR, canister purge, 3-4 shift solenoid, TCC | yes |
| T4J1 | 564, 563, 562 | OCC on HSO 6 (fan), Re8.5 on HSO 7, Re8.6 on DCO 3 | fan control, high fan, pusher (auxiliary) fan | 564 yes; 563/562 INFERENCE (outputs' roles) |
| VET1 | 129, 536, 172 | MAF rise < 100 counts after the prompt; brake not cycled; EGO1 not switching (`koer_*` runs) | MAP/MAF change in goose; BOO; lean bank 1 | yes |
| CBAZA | 159, 116, 121, 334, 411, 543 | KOER runs (`koer.md` §3) | as the family | yes (names INFERENCE in koer.md, now sourced) |
| ANTI | 613 / 614 | port 0x0930 bit 2 clear / bit 3 set in KOEO | none found | gap |
| ANTI | 561 | OCC on boost duty (HSO 6) | none found | gap |
| VET1 | 551 | OCC on R46.4 (not the idle valve: VET1's ISC is DCO 0) | family says IAC circuit (1995 Mustang) | **likely not**, §8 |
| RUTH | P0605, P0603 | ROM checksum 8:7E41; keep-alive error R6F.0 (r3-obd-selftest.md §5.2) | ROM error; KAM error | yes |
| RUTH | P1001 | KOER 1 s timer reaches 180 (0:697A) | KOER not able to complete | yes |
| RUTH | P0505 | KOER idle word 0x037E not above 0x1450 | idle air control system | yes (INFERENCE: 0x037E is the idle rise) |
| RUTH | P1501 | speed byte 0x1019 above 10 at KOER entry | VSS out of self-test range | yes |
| RUTH | P1705, P1101 | R73 bit 4 / R68 bit 4 at KOER entry (roles not read) | P/N not indicated; MAF out of self-test range | UNKNOWN |
| RUTH | P0340 | cam sensor disconnected (run 4) | camshaft position sensor A circuit | yes |
| RUTH | P1000 | set by the clear, dropped when monitors finish | readiness not complete | yes |
| FTE1 | P0117 / P0118 / P0113 | ECT 0 / 1023 counts, ACT 1023 (stored-codes-v4r.md §1) | ECT low / high, IAT high | yes |
| NGIC9 | P0117/8, P0112/3, P0122/3, P0107/8 | ch 8, 9, 7, 6 at 0 and 1023 | ECT, IAT, TP, MAP/BARO low / high | yes |
| NGIC9 | P1433/4, P1436/7 | ch 2, ch 3 at 0 / 1023 | A/C refrigerant temp, A/C evaporator air temp low / high | yes (INFERENCE: the channels' sensors not traced) |
| CBR2 | B1602, B1213, B1342, P1000 | stored at once from blank KAM | PATS partial key, fewer than two keys, ECU faulted, readiness | yes (pats.md) |

## 7. Findings for the system

1. **A9L's code table is BCD, read as decimal (FACT).** The digit sender 0x6FE6 pulses the high
   nibble then the low nibble (`shlw R32,4; incb R33` loop), the pass code is stored as 0x11
   (0x70CD) and KAM-invalid as 0x15; the continuous code 14 (PIP) is the byte 0x14 = 20 at table
   entry 9 (engine-sim-a9l.md §1.6). GUFB's ledger has no `code_format`, so `CodeFormat::Decimal`
   prints the byte 81 as "81" where the module flashes 51. `ledger_format.rs` line 2298 pins
   `Decimal.code(81) = "81"`. The fix needs a byte-wide BCD format (`Bcd` is word-only, `entry_width`
   2) and `code_format = "bcd"` in GUFB's ledger; without it the A9L codes do not match this
   family's keys. The `stored-codes-v4r.md` summary ("GUFB's byte is the decimal code (81, 135)")
   has the same error.
2. **A9L's table has 37 entries (FACT, 0x70E1 `cmpw R1a,25`).** The ledger's `count = 40`
   (INFERENCE there) adds bytes 0x0D, 0x78, 0x8C that are not codes; as KAM bits 0x07C8 bits 2-0
   they would print as codes 13, 120, 140 if ever set. `count = 37` would match the ROM.
3. **NGIC9 entries 65-101 are self-test results only**; they still need descriptions (they are
   sent on demand), and have them.
4. **CBAZA's code table** is at 0x2AE8 (62 words, all nine images); the CBAZA ledger has no
   `[self_test] code_table`. X1L's is at 0x229A (36 BCD bytes). Both are what the DCL code list
   reads; declaring them would let the Codes pane decode the DCL strategies' stored bitmap.

## 8. Proposed per-strategy overrides (`[codes]`, for the main agent to add; not edited here)

Proposed format addition: an entry with `label = "UNKNOWN"` and no `v` means "no description for
this strategy; do not fall through to the family" (the bare code shows; no placeholder text).

| Ledger | Key | Entry | Why |
|---|---|---|---|
| GUFB | `"81"` | `{ v = "Air management 2 (AM2) circuit failure", label = "INFERENCE", src = "research/05-hardware-io/hsi-koeo-research/sto-format.md section 3.1: A9L's 81 test toggles R47 bit 4, which the A9L listing names AM2; GUFB 26-18 agrees (OC1 = AM2 -> 81); GUFB 30-3 says AM1 (CONFLICT, hsi-sti-sto.md C21)" }` | the ROM's output for 81 |
| GUFB | `"82"` | `{ v = "Air management 1 (AM1) circuit failure", label = "INFERENCE", src = "as 81: R47 bit 3, the listing's AM1" }` | same |
| b35a6967 | `"45"` | `{ label = "UNKNOWN", src = "S-WM91R chart 10.0: continuous 45 on the 3.0L MA EFI goes to pinpoint H1 (fuel control), not a thermactor test; GUFB's meaning does not apply; the description is in the 1991 light-truck PC/ED (not found)" }` | GUFB words wrong for X1L |
| b35a6967 | `"28"`, `"48"`, `"88"` | `{ label = "UNKNOWN", src = "X1L KOER posts it from R23 bits 7, 6, 5 (0x3183-0x3195); no 3.0L MA entry in S-WM91R chart 10.0; GUFB's speed-control and fan meanings unconfirmed for this truck" }` | same |
| b35a6967 | `"16"` | `{ label = "UNKNOWN", src = "posted at 0x2EBE; S-WM91R KOEO 16 has no 3.0L MA test (only 4.0L, NC2); S-RS2 gives engine-specific meanings (throttle stop, IDM); GUFB's 'RPM too low for fuel test' unconfirmed" }` | same |
| 50a1cbf8 | `"551"` | `{ label = "UNKNOWN", src = "VET1 output-circuit helper 0x4608 posts 551 for R46 bit 4; VET1's idle valve is DCO 0 (profile-trace.md section 6), so the family's IAC meaning (1995 Mustang) is unlikely; S-WM94X (VET1's own line) has no 551" }` | family words likely wrong |
| GHAJ0 | `"551"`, `"552"`, `"563"`, `"564"` | `{ label = "UNKNOWN", src = "ANTI output-circuit outputs Re6.7 -> lso:1, Re7.1 -> hso:7, Rde.5 -> lso:0, Rde.6 (anti-definition/profile-trace.md section 5): roles not traced on this European turbo car; the US meanings (IAC, air bypass, fans) unconfirmed" }` | family words unconfirmed |
| CZAW0-e708e5b1 | `"562"` | `{ v = "Auxiliary electro-drive fan circuit failure", label = "INFERENCE", src = "S-ATRA 562; T4J1's 562 is Re8.6 on DCO 3 during KOEO (profile-trace.md section 14.2); S-WM94X words it pusher fan (Explorer)" }` | the Thunderbird's fan |

## 9. Gaps (no description found; the source that would close each)

| Code(s) | Strategies | What is known | Source that would close it |
|---|---|---|---|
| 228 229 231 234 235 236 237 | VET1, ANY1, T4J1, ANTI (continuous tables) | EDIS coil / module codes (all four are EDIS strategies); S-WM94X range 231-240 lists only 232 and 238; S-ATRA lists 227 233 239 242 243 only; a forum list (not cited as a source) gives 228/229/231 as EDIS coil windings | Ford 1993-95 PC/ED EDIS section (the Explorer / Thunderbird volume) or a Ford of Europe EDIS service text |
| 194 195 | VET1, ANY1, ANTI | S-WM94X lists both, text in an image (not read); S-RS3 gives an instruction ("perform cylinder balance test"), not a fault name | read the S-WM94X image (range 191-200) |
| 315 316 | VET1, T4J1 | none | Ford 1994 PC/ED (Thunderbird / Explorer) |
| 317 | VET1, T4J1 (KOER, with 311/313/314) | a secondary-air KOER code by its place (INFERENCE) | Ford 1994-95 PC/ED |
| 344 345 | VET1 | none | Ford 1994 Explorer PC/ED (an image page not found in S-WM94X ranges) |
| 413 414 | VET1, T4J1, ANTI, CBAZA | next to 415/416 (adaptive idle limits) in every table | Ford 1994-95 PC/ED idle section |
| 461 | T4J1, CBAZA | one forum list says engine overspeed (not a source) | Ford 1994-95 PC/ED |
| 573 576 577 | VET1, ANY1 (KOEO, posted by the save routine) | none | Ford 1993-94 Explorer PC/ED |
| 642 | T4J1 | transmission range of codes | Ford 1994 Thunderbird PC/ED (4R70W) |
| 352 353 523 612 615 | ANTI (continuous table) | none; European car | a Ford of Europe EEC-IV service code list (Escort / Sierra Cosworth) |
| 561 613 614 | ANTI (KOEO) | 561 = OCC on the boost duty output; 613/614 = port 0x0930 bits 2/3 (anti profile-trace.md §5) | the same |
| 17 | X1L (continuous table) | S-RS2: 1.9L/2.5L throttle stop set too low (not this engine); S-WM91R: no 3.0L MA entry | 1991 light-truck PC/ED |
| U1256 | FTE1 | not in S-FMDTC; obdadvisor.com gives a generic "data circuit message" (not a source) | Ford 1996-97 PC/ED (Thunderbird / Mustang) |
| 10-80 (cylinder balance) | two-digit strategies | in the family from S-GUFB, but whether A9L / X1L post them was not traced (computed codes) | trace A9L's cylinder balance step |

## 10. Open items

- Read the S-WM94X image pages (174, 178, 194, 195, 335, 998) to turn the INFERENCE entries 174,
  178, 998 into FACT and close 194/195.
- Trace X1L's R23 flag setters (28, 48, 88) and the KAM bits behind the continuous table codes not
  in the 3.0L MA chart.
- Trace the outputs behind VET1 551 and ANTI 551/552/561/563/564.
- Find a Ford of Europe EEC-IV code list for ANTI, and the 1991 light-truck PC/ED for X1L.
- `[self_test] code_format = "bcd"` with byte entries for A9L (and X1L, CBAZA if their tables are
  declared), §7.
