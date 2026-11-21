# Sources for the EEC-IV board catalogue

Accessed 2026-11-21 unless noted.

- **Grades.**
  - **A**: Ford primary document.
  - **B**: a reverse-engineered or first-hand technical source (a schematic, a board photo read here,
    Tom Cloud).
  - **C**: a forum statement without a photo, or a list that says it may contain errors.
  - **D**: a search-engine summary of a page that could not be fetched.
- **Images.** Forum photos carry no licence, so none is kept in the repo. Each one I describe was
  downloaded to the session scratchpad and read there; the URL is given so it can be fetched again.

| Id | Source | Grade | URL / location | Used for |
|---|---|---|---|---|
| S1 | ford-trucks.com thread 1654956 "eec iv board schematic", March 2021: three board photos of an EFI-SD24A F0TF-12A650-BHA (catch U0C) module and a copy of schematic XSK-E7RF-3458-A1 | B | <https://www.ford-trucks.com/forums/1654956-eec-iv-board-schematic.html>. Photos: `…/920x2000/img_20210306_195055_306_630b1176….jpg`, `…/img_20210306_195101_556_fdbffdb4….jpg`, `…/img_20210306_195210_569_a2d77487….jpg` on cimg*.ibsrv.net. Schematic: `…/2000x1351/cfhrcxm_e6a2e635….jpg` | Family E board; schematic |
| S2 | ford-trucks.com thread 1570640 "ford pcm board schematic": the same schematic at 2960×2003, posted by "subford"; reply that it is close to an E9ZF-12A650-E2A board | B | <https://www.ford-trucks.com/forums/1570640-ford-pcm-board-schematic.html>; image <https://www.ford-trucks.com/forums/attachment.php?attachmentid=284064&d=1683217093> | schematic transcription |
| S3 | ford-trucks.com thread 1706046 "eec iv schematics": "the only EEC-IV schematic out there that is worth anything"; burnt VREF (pin 46 circuit) board photo of an E8TF-12A650-Y2B | B/C | <https://www.ford-trucks.com/forums/1706046-eec-iv-schematics.html> | schematic provenance |
| S4 | ford-trucks.com thread 1203429 "EEC-IV PCM capacitor leakage problem", pages 1-5, 2012-2024. Includes: an EFI-SD47B F2TF-12A650-BMA label and board (Dec 2016); an EFI-SD42 JOY0 F4TF-12A650-AVA board-text report; a 1996 F-350 board; the 4.9 I6 cross-module report (page 5, May 2024: a 5.8 V8 module, then a 4.0 V6 EDIS module); the "Gen 2 EEC-IV" remark | B (photos) / C (text) | <https://www.ford-trucks.com/forums/1203429-eec-iv-pcm-capacitor-leakage-problem.html> (and `-2` … `-5`). Photos: `…/1500x2000/img_20161212_193305_f26f810a….jpg`, `…/2000x1504/img_20161212_194616_d99c6ae5….jpg`, `…/1120x2000/img_20161220_203803130_3575d0a3….jpg`, `…/2000x1504/f350_comp_e_873b052e….jpg` | Families E, J |
| S5 | Moates.net photo of an A9P (SFI-MA12A family) board, J3 marked, 568×426 | B | <http://www.moates.net/images/qh/A9P_Circuitboard_25.JPG> (linked from S7) | Family D |
| S6 | Motorola MC3484 datasheet text, via datasheetarchive.com search: "Integrated Solenoid Driver … apply full battery voltage to fuel injector(s) for rapid current rise", "2.4 A — S2, 4.0 A — S4", case 314D | B (OCR scan) | <https://www.datasheetarchive.com/?q=MC3484S4> | injector driver class |
| S7 | eectuning.org t=17455 "EEC-IV with knock control", mostly Dec 2010. Posters xd41efisc, cgrey8, sailorbob and teal95: the PCB numbers 84D04346M02 and 84D43110T03; SFI-MA12/12A/13/15; T-bird SC "only have 6 injector drivers"; teal95's hardware-code list | C | <http://eectuning.org/forums/viewtopic.php?t=17455>. The L0E1 board photo, attachment `download/file.php?id=31`, needs a login (403) | Families D, F, G, H; hardware-codes.tsv |
| S8 | xanthefin "EEC-IV Lista": catch code, software, part number, module type, model, engine, year ("List can contain some errors") | C | <https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09> | hardware-codes.tsv |
| S9 | Tom Cloud, *Technical Notes on the EEC-IV MCU* (eectch98, 1998; eectec10, 1997): packaging overview, DA1 J3 table, MCU parts list, chip pinouts, LOS section | B | `../../../10-sources/ford_eectch98.pdf`, `ford_eectec10.pdf`; <https://www.auto-diagnostics.info/pdf/ford_eectch98.pdf> | Families A, B; J3; LOS |
| S10 | Ford, *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference* (HWREF): chapters 1-2 (family, memory configurations, Tables 2-1 to 2-6), 5 (8061 packages), 10, 14, 15, 17 (DUCE/HLOS) | A | local, gitignored: `../../../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` (see [`LARGE-FILES.md`](../../../10-sources/LARGE-FILES.md)); origin <https://github.com/OpenEEC-Project/Useful-Docs> | custom-ics.md |
| S11 | Search-engine summaries, pages not fetched: lincolnsonline.com t=42242 ("All EEC-IVs are 60 pin", "The Mark VIII was EEC-IV thru '95"; HTTP 403), and a Cardone 78-8368F reseller listing (104 terminals, 1994-95 Thunderbird/Cougar; HTTP 403) | D | <https://lincolnsonline.com/forum/showthread.php?t=42242>; <https://www.finditparts.com/products/4587810/a-1-cardone-78-8368f> | 60- vs 104-pin |
| S12 | The public ROM images and corpus tools: the catalogue, the edis-research sweeps, the dcl-research window scan, and this folder's `boardscan` runs | FACT (runs) | [`../../../09-calibrations/roms/public/catalog.tsv`](../../../09-calibrations/roms/public/catalog.tsv), [`../../edis-research/`](../../edis-research/), [`../../../06-diagnostics/dcl-research/`](../../../06-diagnostics/dcl-research/), [`data/`](./data/) | rom-demand.md |

## Searched, nothing usable

- **Board photos of these modules, searched:**
  - EFI-MA39C / EFI-MA35C (2.3 Ranger, Mustang);
  - SMO-101 and SMD-333;
  - EMA-100;
  - SMD-190/490 (Escort Cosworth);
  - first-generation SVO/Merkur (EFI-TC5).

  Nothing with a legible board was found.
- **Blocked by Cloudflare (403):** stangnet.com, svoca.com, forum.merkurclub.com.
- **No pin tables:** the DIYAutoTune EEC-IV adapter pages have no 60-pin table in their text.
