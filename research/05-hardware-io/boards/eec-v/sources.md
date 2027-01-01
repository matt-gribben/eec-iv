# Sources for the EEC-V board catalogue

The original web survey below dates to 2026-11-21. Its pages were fetched with curl and stripped of HTML (`tools/h2t.py`), unless the row says "search summary". A quote marked FACT is from the raw page text. No third-party images were saved from that survey.

The [2026-12-30 gallery](./images/README.md) is a separate contribution under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See the [identification notes](./photo-identification.md) for photo-level evidence, [TwEECer lookup](https://www.tweecer.com/ccode/) keys, Webflash page numbers, datasheets and the conflicting TSP rows. None of those outside references supplies the gallery photographs.

## Repo sources

| Id | Source | Where |
|---|---|---|
| CAT | Strategy catalogue: per-catch-code FS1 part numbers and hardware codes, the European targets table, the [XA] and [FOC] rows already quoted there | [`../../../09-calibrations/strategy-catalog.md`](../../../09-calibrations/strategy-catalog.md) |
| EVP | EEC-V emulator plan: §3.4 I/O expander, §3.5 companion chips (DUCE, HLOS, CART, EBC, 87F66, KAM), §3.8 ignition, §10 open questions | [`../../../../emulator/docs/plans/eec-v.md`](../../../../emulator/docs/plans/eec-v.md) |
| EVT | EEC-V targets report: BOB and Mondeo findings, fordscorpio raw-text quotes | [`../../../../emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md`](../../../../emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md) |
| HW65 | 8065 tables §7: companion part numbers (87C66, 87F66, 81C61, 81C62, 81C65, 81C66, FX-61) from the Ford Hardware Reference | [`../../../02-processors/8065/tables.md`](../../../02-processors/8065/tables.md), [`technical-notes.md`](../../../02-processors/8065/technical-notes.md) §2.2, §8, §9 |
| HWREF | Ford *EEC-IV Custom ICs Architecture and Hardware Reference* (in Git LFS; see [`../../../10-sources/LARGE-FILES.md`](../../../10-sources/LARGE-FILES.md)). Text search of the pdftotext output for UPOD, SSPOD, SCCD, AICE and DARC: no hits | HWREF Table 2-1 (device address map) |
| J3E | J3 pinout and electrics (BS0/BS3 on EEC-V, ERASE to 87F66, Moates F3v2 note) | [`../../../11-j3-interface/j3-connector-and-electrical.md`](../../../11-j3-interface/j3-connector-and-electrical.md) |
| J3C | Andrew March's VFA2 capture: EEC-V, '98 Mustang GT 4.6 2V auto | [`../../../11-j3-interface/captures/README.md`](../../../11-j3-interface/captures/README.md) |
| SCAN | DCL/CART window scan of the 39 public 8065 images | [`../../../06-diagnostics/dcl-research/scan-8065.tsv`](../../../06-diagnostics/dcl-research/scan-8065.tsv) |
| RUN | ROM comparisons and headless runs made for this catalogue (main 8f1fc90) | [`rom-evidence.md`](./rom-evidence.md), `data/`, `tools/` |

## Web sources

| Id | Source | URL | What it gives |
|---|---|---|---|
| XA | xanthefin "EEC-IV Lista" (archived) | <https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09> | Catch code, software, part number, **module type** (box code), model, engine, years and notes for about 140 European and US modules. Extract: [`data/xanthe-eu-modules.tsv`](./data/xanthe-eu-modules.tsv). The page says "List can contain some errors" |
| FOC | obdtester FoCOM control-unit lists | `http://www.obdtester.com/focom-eculist/ford/<model>` for mondeo, scorpio, escort, fiesta, focus, galaxy, cougar, puma, ka, courier, transit, probe | Petrol rows with an EEC-V hardware code. Extract: [`data/focom-eecv-hw-codes.tsv`](./data/focom-eecv-hw-codes.tsv). FoCOM is an OBD-II tool. It calls every unit it reaches "EEC-V", including Delphi diesel units (DPC-xxx), so its label is not a processor statement |
| PIN-R25 | easyautodiagnostics: 1998-2001 2.5 Ranger PCM pin-out (2 pages) | <https://easyautodiagnostics.com/ford/2500/pcm-pin-out-chart> (and `?start=1`) | 104-pin table, 4-cylinder, dual-plug coils |
| PIN-T30 | troubleshootmyvehicle: 1999 Taurus/Sable 3.0 OHV PCM pin-out | <https://troubleshootmyvehicle.com/ford/3000-taurus/1999-pcm-connector-pinout> | 104-pin table, V6, integrated ignition |
| PIN-CV97 | troubleshootmyvehicle: 1997 Crown Victoria / Grand Marquis 4.6 (2 pages) | <https://troubleshootmyvehicle.com/ford/4600-crown-vic/1997-pcm-connector-pinout> (and `?start=1`) | 104-pin table, V8, wasted spark |
| PIN-F97 | troubleshootmyvehicle: 1997 F150/F250 4.6 late production (2 pages) | <https://troubleshootmyvehicle.com/ford/4600-5400/pcm-pin-out-chart> (and `?start=1`); page 1 also in [`evidence/eec-v/web/dl3/`](../../../../emulator/docs/plans/evidence/eec-v/web/dl3/) | 104-pin table, V8, wasted spark |
| PIN-F00 | easyautodiagnostics: 2000-01 F150 4.6/5.4 (2 pages) | <https://easyautodiagnostics.com/ford/4600-5400/pcm-connector-terminal-pinout> (and `?start=1`); page 1 also in `dl3/` | 104-pin table, V8, coil on plug |
| PIN-F96 | troubleshootmyvehicle: 1996 F150-F350 4.9/5.0/5.8 | <https://troubleshootmyvehicle.com/ford/4900-5000-5800/pcm-pin-out-table> | 104-pin table, distributor engines: PIP, SPOUT, IDM |
| CT98 | Ford EVTM pages for the 1998 Ford Contour 2.5 V6 (VIN L), on Operation CHARM: the C421 connector view, the engine-control (manual transaxle), cooling and ignition diagrams and the breakout-box test-pin tables (fetched 2026-11-29; images saved, read by eye) | <https://charm.li/Ford/1998/Contour%20V6-153%202.5L%20DOHC%20VIN%20L%20SFI/Repair%20and%20Diagnosis/>; copies in [`c421-contour-1998/`](./c421-contour-1998/README.md) | The C421 pin map of the Duratec 25 V6 EEC-V: injectors 70, 96, 20, 95, 93, 94; coils 26, 52, 78; CKP 21/22; CMP 85/76; the face as four rows of 26 split 13 and 13 |
| WM97C | Ford workshop manual, Mondeo 1997 (08.1996-09.2000): the pages that name PCM C421 pins (fetched 2026-11-29) | <https://workshop-manuals.com/ford/mondeo_1997_08.1996-09.2000/mechanical_repairs/> (418-00 communications network pinpoint test G; 412-00 climate control; 419-01B anti-theft passive) | Petrol PCM C421: 15 SCP− (5-PC28), 16 SCP+ (4-PC28), 41 A/C dual pressure switch (14S-PC72), 69 A/C WOT relay (91S-FA11); "SCP PATS (Vehicle with Petrol Engines built before 05/98)", integrated PATS after 05/98 |
| FSL | fordscorpio "24V looms" (raw text, fetched for the EEC-V survey) | <https://fordscorpio.co.uk/24vlooms.htm> | Scorpio 24V BOB PCM (A147) pin functions, with the PATS-variant pin numbers |
| EECT-PIN | eectuning t=21285 "EEC-V pins" | <https://eectuning.org/forums/viewtopic.php?t=21285> | Ford and TE part numbers of the 104-pin connector parts |
| EECT-J3 | eectuning t=13594 "Tuning the Ford EEC" | <https://eectuning.org/forums/viewtopic.php?t=13594> | "Up to mid 2000s, even the EEC-V computers have J3 ports"; "most of the EEC-V (OBD-II supporting) EECs can be flashed" |
| RUS-104 | rusEFI "Ford EEC-V 104 Pin Connector" (t=1906) | <https://rusefi.com/forum/viewtopic.php?p=40364> | 104-pin AMP connector footprint; 1997 Taurus/Sable case and PCB differ from the common one; EEC-V connector fits EEC-IV boxes |
| RUS-CHIP | rusEFI "What chip is inside ford eec*?" (t=429) | <https://rusefi.com/forum/viewtopic.php?t=429> | Post by "TheHeckler" (2014-01-18) quoting a Ford 8061/8065 pocket reference: AICE, DARC, UPOD, SSPOD, SCCD, IMP; post by "Dunebuster" (2019), a former Ford engineer |
| STM | Steemit, "Duratech 3.0L EEC-V Coil on Plug - Driver Chip Replacement" (repost of a 2016 account) | <https://steemit.com/eecivrepair/@thegearheadjohn/duratech-3-0l-eec-v-coil-on-plug-driver-chip-replacement-story-time> | 2002 Escape 3.0 PCM: COP driver chips in a modified TO-220 case, "8 pads … only 6 are present", proprietary marking |
| HPT | HP Tuners forum "EEC-V pic's" (2004) | <https://forum.hptuners.com/showthread.php?p=7787> | Photos (photobucket, no longer load) of a 2001 Focus EEC-V and its J3; caption "2003 focus EEC-V … Motorola MCP509 processor"; "the markings on all the IC's are fords own criptic designators" |
| MPC | Search summary: NXP MPC509 technical summary and Green Hills Ford page | <https://www.nxp.com/docs/en/product-brief/MPC509TS.pdf>, <https://ghs.com/customers/fordl.html> | MPC509 is a PowerPC microcontroller; Ford's PCM ran on it. Search summary only, not re-read raw |
| DIAG | Diagnostic Network "Ford EEC V repair" | <https://diag.net/msg/m71kpeueuixc7enrwnln7ymfv3> | Question post on a 2000 Mercury Cougar 2.5 V6 PCM: "I traced it back to the 8065 Motorola chip". The replies are behind a login; they were not retrieved |
| PF-Z | PassionFord "Zetec ECU Pin-outs/looms, Variations?" | <https://passionford.com/forum/technical-help-q-and-a/441384-zetec-ecu-pin-outs-looms-variations.html> | '97 Mondeo 2.0 ECU "104pin version with PATS", code ICAM; "Early pats looms still had 60 pin connectors"; one poster's hedged recollection that non-PATS looms differ in "the injectors and a +15 feed" ("From the top of my head I think …") |
| PF-I | PassionFord "Removing the alarm/immobiliser part of a zetec loom?" | <https://passionford.com/forum/technical-help-q-and-a/275102-removing-the-alarm-immobiliser-part-of-a-zetec-loom.html> | 2000 Focus 2.0: "The immobilisor is inside the ECU"; early Mondeos (to 1996) "ran an external PATS unit"; a '99 Focus owner with "a 60 pin ECU"; DEEP, DESK, DEWY named as old non-PATS ECUs |
| CHIPS | chipsetc.com "Computer Chips inside Cars" | <https://www.chipsetc.com/computer-chips-inside-the-car.html> | "In 1994, in a last attempt to save the slowing EEC IV microcontroller, Ford used two Intel 8065 16-bit chips inside the controller" (no source given) |
| ECF | ecufixtool listing "IRF7626 Auto ECU board injector driver IC for Ford ECU" | <https://www.ecufixtool.com/products/irf7626-auto-ecu-board-injector-driver-ic-for-ford-ecu> | A vendor sells an "IRF7626" marked part as a Ford injector driver; no module named |

## Searched, nothing usable

- DIYEFI "EEC-V (And Many Other) PCB layout pics" (forum.diyefi.org t=374): the site is offline and the Wayback Machine has no copy.
- pcmhacking t=8869 "EEC-V 512KB Read/write, J3 support?": blocked by a browser check. A search summary says "flash chip on board is AB28F400 which is 4mbit (512KB)" for one batch of 512 KB units; not re-read.
- locostbuilders t=208318 "Ford EEC-V (SHAY) ECU pin numbers" and t=183643: the host refused connections and the Wayback Machine has no copy. A search summary says the thread lists a 60-pin "black-top" pin-out with injector 1 on pin 12.
- ford-trucks t=1730220 (7.5 EFI EEC-IV injector drivers; a link to a video of a 2002 F-150 EEC-V injector fault caused by a capacitor) and t=1570640: no EEC-V board detail in the text.
