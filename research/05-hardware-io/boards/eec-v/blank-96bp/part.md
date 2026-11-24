# 96BP-12A650-AA / "P001": what is known

**Note (2026-11-24):** this is research on a part number. No module of this part number is held here; "this module", "this box", "this blank" and "this unit" below mean a module of this part number.

Labels:
- **FACT**: a page I read states it. The URL or corpus file and a short quote are given.
- **INFERENCE**: reasoned. The basis is given. A search-engine summary of a page I could not open counts as INFERENCE, never FACT.
- **UNKNOWN**: open. What would settle it is given.
- **CONFLICT**: sources disagree.

## 0. Summary

1. **No listing found.** I found no catalogue, seller, forum, bulletin or reman listing for 96BP-12A650-AA, for 96BP12A650AA, for 96BP-12A650 with any suffix, or for "P001" on a Ford ECU.
   - Queries run: "96BP-12A650-AA", "96BP-12A650" ECU, "96BP12A650AA" OR "96BP12A650", "96BP-" Ford part, "96BP" Mondeo, "96BP" Ford part number, "BP-12A650" Ford, "97BP-12A650" (the OR-query ran only its first term), and "P001" with 12A650, FDS2000 and blank.
   - The corpus has no 96BP either (grep of research/).
   - So the part is UNKNOWN as a listed part. A Ford ETIS/Microcat lookup, or a dealer parts look-up of the number, would settle it.
   - This absence is weak evidence. The search tool is US-only, it may not honour exact-match operators, and 1990s Ford of Europe parts are thinly indexed.
2. **What the number most likely means (INFERENCE).** A Ford of Europe engine control module (12A650), with design-release year 96 and the "B" letter that the corpus uses for Sierra/Mondeo-line modules.
   - The fourth letter "P" is unexplained. No 12A650 row in the corpus has it.
   - Being a blank that a dealer tool programs points to a flash-based EEC-V-class module of the Mk2 Mondeo era (08/1996 on).
3. **What would settle most of this.** These can all be read off a module of this part number, if one is obtained:
   - the box/hardware code on the label (e.g. LPE-3xx, MLP-4xx, MLF-4xx, SMD-586);
   - the connector pin count (60 or 104);
   - where "P001" sits on the label (catch-code position or not);
   - the processor and memory markings inside.

## 1. How Ford of Europe 12A650 numbers are built

| Item | Finding | Label |
|---|---|---|
| Layout | prefix–base–suffix, e.g. 93BB-12A650-AC, 95AB-12A650-PA, 92FB-12A650-CD | FACT, corpus `research/05-hardware-io/boards/eec-v/data/xanthe-eu-modules.tsv` |
| Base 12A650 = engine control module | The corpus labels carry "EECIV", the hardware code and "the 12A650 part number". US listings for 12A650 parts are titled "Module Engine Control Eec" | FACT, corpus `boards/eec-iv/families.md` l.10: "A module label carries 'EECIV', the hardware code, the 12A650 part number". The US listing wording is from a search summary of fordpartsgiant / oempartsonline (INFERENCE) |
| First two digits = design/release year | In the xanthe rows the prefix year is within about a year, either side, of the first year in service.<br>Matching:<br>• 95BB-12A650-MA (UGLY) "95-99"<br>• 96BB-12A650-SA (LIFE) "96-00"<br>• 96AB-12A650-JB (HIDE) "96-97"<br>• 98AB-12A650-BDB (DARK) "98-"<br>A year after first service:<br>• 94BB-12A650-AA (GAGE) "93-96"<br>• 95AB-12A650-HA (EDGE) "94-"<br>• 95BB-12A650-JA/KA (SACK, TAXI) "94-"<br>• 92BB-12A650-AA (2BAA) "91-92"<br>• 97AB-12A650-KC (PLAY) "96-01"<br>So "96" puts the release in about 1995-97 | INFERENCE from corpus TSV rows (FACT as rows) |
| Third character = vehicle/product line, loosely | **A**: Escort/Orion (92AB, 95AB, 98AB) but also Fiesta (89AB, 91AB).<br>**B**: Sierra (85BB, 86BB, 88BB, 92BB) and Mondeo (93BB, 94BB, 95BB, 96BB).<br>**F**: Fiesta (94FB, 95FB) but also Escort 1.8 (92FB, 95FB).<br>**G**: Sierra/Scorpio 2.8/2.9 and Scorpio Cosworth (85GB, 90GB, 91GB, 92GB), plus some 2.0 rows (85GB-12A650-EA, 92GB-12A650-EA).<br>**V**: 92VB (Sierra/Scorpio/Transit 2.0 OHC).<br>So it is the line that *released* the part, not a clean "fits this car" code | INFERENCE from corpus TSV rows |
| Third letter B on 1996 parts → Mondeo/Contour (CDW27) | 96BB-12A650-MA/-PA/-SA are Mondeo rows in xanthe. FS1 lists 96BB-12A650-AA for the US Contour 2.0 with box code ML2-312: "96BB-12A650-AA \| 1996 Ford Contour 2.0L ECM Engine Computer PCM ECU Programmed & Updated \| ML2-312" | FACT for the rows and the FS1 title (<https://www.fs1inc.com/oem-engine-computer-programmed-flashed-1996-ford-contour-96bb-12a650-aa-2-0l.html>). That a "96B?" prefix means the Mondeo line is INFERENCE |
| Fourth character | In the corpus TSV every two-digit-year 12A650 prefix (85BB to 98AB, including the V90FB/V93AB/V95AB rows) ends in "B" (125 rows, no exception; one row has no part number). Only the US F4ZF and the later XS4F format differ.<br>One forum reading says the letter marks the release site, "B = Britain (Dunton); G = Germany (Merkenich)". The page could not be opened (TalkFord paywall to bots; hecktrieb.de Cloudflare block; neither in the Wayback Machine). That reading is only a search summary | FACT for the TSV pattern (counted from the part column). The site reading is INFERENCE (search summary only) |
| The "P" in 96BP | Not explained by any source found. "BP" prefixes do appear on other Mondeo Mk2-era parts in aftermarket cross-references: "97BP" next to 14B056AAE (airbag module number) on a Mondeo II Turnier listing (b-parts.co.uk), and "98BP9H307FB" as a Mondeo Mk2 fuel pump OE number (buycarparts.co.uk VDO 1737473). I could not open either page (403/405) | UNKNOWN for the meaning. INFERENCE (search summaries) that BP is a real Mondeo-era prefix pair. A Ford of Europe engineering-number guide, or two or three more 96BP/97BP labels with known fitment, would settle it |
| Do not use the US 4th-letter table | In the US scheme, P is the automatic-transmission engineering office (condensed wording). That is the North American four-character scheme (decade letter, year digit, line, office), not the Ford of Europe two-digit-year scheme | FACT for the US table (<https://therangerstation.com/tech_library/FordNumbers.shtml>: "The 4th character indicates the Part Source"; the P entry is condensed from that page's list, not verbatim). Applying it to 96BP would be unsupported |
| Suffix "AA" | In the corpus, suffixes step through letters within one family: 91GB-12A650-AA/-AB/-AC (1GAA/1GAB/BABY, said to be hardware-interchangeable) and 93BB-12A650-ED/-EE/-EF. So the first letter marks a variant and the last letter a revision. "AA" = first variant, first issue | INFERENCE from corpus rows (`strategy-catalog.md` EMA-100 table: "hardware-interchangeable with 1GAA per a field report") |

## 2. "P001"

| Question | Finding | Label |
|---|---|---|
| Any source? | None found on the web or in the corpus | UNKNOWN |
| Shape | Four characters, the same length as most Ford catch codes (e.g. GAGE, LIFE, 1GAA, ICAM). A few early ones are two (AA, BA, CA, EA on 85GB rows) | FACT for the catch-code lengths (corpus TSV). That P001 is in the catch-code slot is INFERENCE |
| Likely meaning | The catch code names the strategy and calibration a module carries. A module with none loaded needs a placeholder, so "P001" may be a programmable/blank service code, i.e. a hardware-only identity | INFERENCE (weak). Settled by a photo of the label showing where P001 sits, or by what FDS2000/WDS reports on connection |
| Programming-kit code? | No evidence either way | UNKNOWN |

## 3. "Blank, programmable with FDS2000": what the sources support

| Item | Finding | Label |
|---|---|---|
| FDS2000 is Ford Europe's 1990s dealer tool | The European Mondeo 01/1993-07/1996 workshop manual lists "FDS2000 Engine Management (Petrol and Diesel)", "FDS2000 Immobilisers", "FDS2000 Automatic Transmission" among its system test manuals, and states it "covers … all Mondeo vehicles sold in Europe" | FACT (<https://workshop-manuals.com/ford/mondeo_1993_01.1993-07.1996/mechanical_repairs/1_general_information/100_about_this_manual/100-03_how_to_use_this_manual/description_and_operation/introduction/>) |
| WDS replaced it | "WDS2000 is Fords latest World Diagnostic System released in 1996 for all OBD2 equipped vehicles. It replaced the earlier FDS2000." | FACT (<https://fordscorpio.co.uk/fds2000.htm>) |
| When WDS replaced it | fordscorpio: "released in 1996" \| a 1999 Fleet News report: "In Britain, WDS replaces the Ford Diagnostic System 2000" (search summary; page returned 403) | CONFLICT (the second side is only a search summary). Both could hold: released 1996, UK dealer rollout about 1999 |
| An EEC-V can be programmed from scratch | "(The EECV PCM can be completely wiped and reprogrammed from scratch.)" | FACT (<https://fordscorpio.co.uk/fds2000.htm>; the sentence is in the WDS section) |
| EEC-V flashing goes over the vehicle network | corpus: the SCP chip "handles external J1850 communications and flashing"; "most of the EEC-V (OBD-II supporting) EECs can be flashed" | FACT (corpus `boards/eec-v/chipset.md` l.23, l.34) |
| EEC-IV 87F66 flash needs bench conditions | VPP and ERS at +12.75 V, a ≥10 ms erase pulse and a security unlock first; the J3 ERASE (J3-14) and PROGRAM (J3-20) pins are board-dependent | FACT (corpus `11-j3-interface/procedures.md` l.144-145; `j3-connector-and-electrical.md` l.54, l.57) |
| One forum says EEC-V needs FDS-2000 to program | A TalkFord thread ("EEC IV, EFI ECU") reportedly says the EEC-V needs Ford's FDS-2000 to program | INFERENCE (search summary only; the page returns 307 to a paywall and is not archived) |
| Out-of-vehicle reflash cable | An ALLDATA-style bulletin lists the 1996-99 Escort (US) among EEC-V vehicles reflashed out of the car with a "15- to 104-Pin Flash Cable" and NGS | INFERENCE (search summary; manuals.plus returned 403). It shows that EEC-V 104-pin modules were reflashed through the connector |
| Does any source show FDS2000 programming a PCM? | No page I read does. The Mondeo manual lists only FDS2000 *test* manuals. The "wiped and reprogrammed" sentence is in fordscorpio's WDS section. The claim that this part is FDS2000-programmable rests on the reported description (origin not known) and one unread TalkFord summary | UNKNOWN. Settled by an FDS2000 engine-management test manual or a Ford service-part note for the module |
| So what is this box? | A dealer tool that programs over the diagnostic link fits an EEC-V-class module with network flashing better than an EEC-IV 87F66 board, which needs 12.75 V on J3 pins | INFERENCE from the rows above |

## 4. Likely hardware

| Item | Finding | Label |
|---|---|---|
| Era and car | A 1996 design year with the Mondeo-line "B" fits the Mk2 Mondeo. The European workshop manual is titled "Mondeo 1997 (08.1996-09.2000)" | FACT for the manual title (<https://workshop-manuals.com/ford/Mondeo_1997_08.1996-09.2000/fullindex/>). The fit is INFERENCE |
| Candidate box codes | FoCOM's European EEC-V rows:<br>• "1.6 Zetec-E … EEC-V LPE-311/LPE-301/LPE-307 1995-1998";<br>• "2.0 Zetec EEC-V LPE-301 1997";<br>• "2.5 Duratec-VE EEC-V MLF-427 1997" and "MLP-427 1997";<br>• "1.8 Zetec (EEC-V,MLP-417) 1998".<br>xanthe instead gives SMD-586 for the 96BB Mondeo rows (ELBA, PLOT, LIFE).<br>US Contour 96BB: ML2-312 (FS1) | FACT as rows (corpus `boards/eec-v/data/focom-eecv-hw-codes.tsv`, `xanthe-eu-modules.tsv`; FS1 URL above). Which one this part is: UNKNOWN (box code on the label settles it). CONFLICT in the corpus already: SMD-586 [XA] vs MLF-427/4G7 [FOC] for the Mondeo V6 |
| Connector | A '97 Mondeo 2.0 (ICAM) is "the 104pin version with PATS". The SME-101 Mondeo boxes are 60-pin. "Early pats looms still had 60 pin connectors" | FACT (corpus `boards/eec-v/families.md` l.29, l.105). For this part: INFERENCE 104-pin if it is an LPE/MLP/MLF box; UNKNOWN if SMD-586. Counting the pins settles it |
| Processor | The corpus has no processor fact for any European LPE/MLP/MLF box ("the rest UNKNOWN"). The US ML1/ML2 boxes are 8065, 2 banks (FACT). The corpus also warns that "'EEC-IV' and 'EEC-V' on a label or in a scan tool do not fix the processor" | FACT for the corpus statements (`boards/eec-v/README.md` §1-2). For this part: INFERENCE 8065-class with flash, if it is an ML*/LP* box; an SMD-586 box would be 8061 by the corpus's family INFERENCE. The 68-lead CPU marking settles it |
| Memory | Program-store part on European EEC-V boards: UNKNOWN in the corpus. A search summary mentions an AB28F400 flash on one batch of 512 KB units | INFERENCE (corpus `chipset.md` l.23). The chip marking settles it |
| PATS | The 1996 Mondeo rows in xanthe carry the note "PATS": ELBA 96BB-12A650-MA, PLOT 96BB-12A650-PA, LIFE 96BB-12A650-SA | FACT (corpus `xanthe-eu-modules.tsv`). For this part: UNKNOWN |

## 5. What it could be programmed for

- **Vehicles (INFERENCE).** Mk2 Mondeo 08/1996-2000 is the most likely, from the 96 + B prefix. The engines on the FoCOM rows above:
  - 1.6, 1.8 or 2.0 Zetec;
  - 2.5 Duratec V6.
- **Wider family (INFERENCE, weaker).** Other CDW27-family cars could use the same hardware:
  - Contour/Mystique, which take 96BB numbers;
  - Cougar 2.5 (MLF-4G7, 1998).
- **The limit is the board.** A blank flash box can only take strategies its hardware supports:
  - injector driver count (4 vs 6);
  - ignition drive (EDIS vs direct coil);
  - automatic transmission solenoids;
  - PATS.
- **Settled by** the box code and a Ford ETIS/Microcat (or FDS2000/WDS) application lookup. The corpus has one example of a European EEC-V being reflashed in service: a Scorpio BOB PCM (ABAR0AC, part 95GBHD) "reflashed to file ABAT0VX, part 95GB-12A650-HG" (FACT, corpus `strategy-catalog.md`). It shows the part number can change on reflash. So "96BP-12A650-AA" may be the hardware/blank identity, and the programmed part number would differ (INFERENCE).

## 6. Bench checks that would settle the open points, on a module of this part number if one is obtained

1. **Label photo.** Read the box code, any "EEC-V" text, the barcode and where "P001" sits.
2. **Connector pin count.** 60 or 104.
3. **Board photo.** Record the CPU (8061 / 8065 / other) and the flash part (87F66, 28Fxxx, AB28F400).
4. **J3 dump (optional, read-only).** Use test-equipment mode per corpus `11-j3-interface/procedures.md` §3. On 87C66/87F66, J3-22 is TSEN: do not pull it low.
   - INFERENCE: a truly blank flash would read as erased (0xFF) apart from any boot block.
   - That boot block, if any, is the code FDS2000/WDS talks to.

## Sources

Web pages read:
- <https://fordscorpio.co.uk/fds2000.htm>
- <https://workshop-manuals.com/ford/mondeo_1993_01.1993-07.1996/mechanical_repairs/1_general_information/100_about_this_manual/100-03_how_to_use_this_manual/description_and_operation/introduction/>
- <https://workshop-manuals.com/ford/Mondeo_1997_08.1996-09.2000/fullindex/>
- <https://www.fs1inc.com/oem-engine-computer-programmed-flashed-1996-ford-contour-96bb-12a650-aa-2-0l.html>
- <https://therangerstation.com/tech_library/FordNumbers.shtml>

Search summaries only (pages blocked or not read):
- TalkFord threads 69525 and 105809 (paywalled)
- hecktrieb.de thread 35488 (Cloudflare block)
- Fleet News, 1999/7/6 (403)
- b-parts.co.uk Mondeo II Turnier (405)
- buycarparts.co.uk VDO 1737473 (403)
- manuals.plus "PCM - reprogramming out of vehicle" (403)

Corpus files (all under `/Users/matthew/Development/Personal/EEC-IV-Stuff/research/`):
- `05-hardware-io/boards/eec-v/` (README.md, families.md, chipset.md, data/xanthe-eu-modules.tsv, data/focom-eecv-hw-codes.tsv)
- `05-hardware-io/boards/eec-iv/families.md`
- `11-j3-interface/` (procedures.md, j3-connector-and-electrical.md)
- `04-memory-map/technical-notes.md` §8
- `09-calibrations/strategy-catalog.md` (BOB and Mondeo sections)
