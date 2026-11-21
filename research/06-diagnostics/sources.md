# EEC-IV Diagnostics — Sources

**Access date for web sources:** 2026-08-03  
**Local corpus:** `../10-sources/`

Reliability scale used here: **A** = OEM / OEM-adjacent primary; **B** = experienced technician synthesis with OEM citations; **C** = enthusiast procedure (usually correct practice, definitions may drift); **D** = single-forum anecdote / unverified.

---

## Primary / high-value

| ID | Title | Origin | URL / path | Reliability | Notes |
|----|-------|--------|------------|-------------|-------|
| S1 | How to Pull Codes from an EEC-IV (Ford Service CD excerpt) | steve83, Ford Truck Enthusiasts | https://www.ford-trucks.com/forums/112295-how-to-pull-codes-from-an-eec-iv.html | **A/B** | Long transcription attributed to Ford Service CD: Continuous, KOEO/KOER, timing format, DTMs, cylinder balance algorithm, FMEM/HLOS, Adaptive Fuel, KAM clear. Best single public procedure dump found. |
| S2 | Ford's EEC-IV Self Test System: Theory of Operation | Stevie Lavallee, GEARS Magazine Sep 2000; Hickok training thanks | https://atracom.blob.core.windows.net/gears/2000/2000-09/50fixing_it.html | **A/B** | Continuous vs On-Demand theory; VSN output test; KOER fuel/AIR/EGR/ISC/goose; FMEM/HLOS; PID mention. Rotunda/Hickok-adjacent credibility. |
| S3 | Technical Notes on the EEC-IV MCU | Tom Cloud et al., 1998 rev | `../10-sources/ford_eectch98.pdf` (also eectch98.pdf) | **B** | Harness pins 17/46/48; Internal Diagnostics overview; KAM 128-byte early description; hardware LOS; RE notes on self-test complexity. Not OEM service manual. |
| S4 | Alternative Code Retrieval Procedure for Ford EEC IV | Standard Motor Products Tech Tips, 4th Quarter 1998 | https://www.grandmarq.net/oldfuelinjection/files/self_test.pdf — saved as `../10-sources/pdfs/self_test_standard_motor_1998.pdf` | **B** | STI/STO diagrams; VOM hookup; Continuous clear; Output State; cylinder balance (secondary); no-scan-tool focus. |
| S5 | Testing EEC-IV Equipped Engines | The Ranger Station | https://www.therangerstation.com/tech/testing-eec-iv-equipped-engines/ | **B/C** | Practical KOEO/KOER; VOM/MIL; clear codes; warm-up notes. |
| S6 | OBD-I 2-digit Ford codes | The Ranger Station | https://www.therangerstation.com/tech/obd-i-diagnostic-trouble-code-dtc-applications-2-digit-ford-codes/ | **B/C** | Composite code chart with O/R/M tags. |
| S7 | OBD-I 3-digit Ford codes | The Ranger Station | https://www.therangerstation.com/tech/obd-i-diagnostic-trouble-code-dtc-applications-ford-3-digit-codes/ | **B/C** | Composite code chart with O/R/M tags. |
| S8 | Retrieving EEC Diagnostic Codes | Jeff Korn / TurboBird (NATO) | https://turbotbird.com/old/techinfo/RetrievingCodes/retrieving_eec_diagnostic_codes.htm | **C** | Clear KOEO/KOER/wiggle/output-state writeup for Turbo Coupe class; timing informal (10–15 s separators). |

---

## Secondary / supporting

| ID | Title | URL | Reliability | Notes |
|----|-------|-----|-------------|-------|
| S9 | Ford EEC-IV Quick Test (TOMCO Tech Tip ttt6) | http://tomco-inc.com/Tech_Tips/ttt6.pdf | **B** | Quick Test step list; pulse timing figures; partial code list. Fetch intermittently failed; use when available. |
| S10 | OBDI EEC-IV Diagnostic Codes | SN95 Forums | https://www.sn95forums.com/threads/obdi-eec-iv-diagnostic-codes.32408/ | **C** | Large 2- and 3-digit list; separator note as code 10. |
| S11 | How to Manually Test EEC-IV OBD1 (Hot Rod / Fox Mustang) | https://www.hotrod.com/how-to/how-to-manually-test-eec-iv-obd1-trouble-codes-on-a-fox-body-mustang-for-free | **C** | Popular procedure + cylinder balance mention. |
| S12 | EEC-IV Adaptive Strategy discussion | https://www.corral.net/threads/eec-iv-adaptive-strategy.750887/ | **C/D** | Adaptive in open/closed loop discussion; page fetch limited. |
| S13 | eectuning KOEO checksum / self-test threads | e.g. https://eectuning.org/forums/viewtopic.php?t=14386 | **C** | Code 15 vs bad ROM checksums when tuning — RE-relevant. |
| S14 | Innova / generic OBD1 tool manuals (Ford section) | e.g. Northern Tool host of Innova-style PDF | **B/C** | Tool-centric procedures; EEC-IV additional tests chapter. |
| S15 | Chilton self-diagnostic systems excerpt | https://www.yunost.ru/docs/Chilton-Ford/by-parts/04-Emission%20control/05.pdf | **B** | STAR / Super STAR II hookup notes. |
| S16 | Bronco II Corral EEC-IV and TFI Diagnostics Manual index | https://www.broncoiicorral.com/tech_library/ford-eec-iv-and-tfi-diagnostics-manual/ | **C** | Aggregated procedure pages; useful index. |
| S17 | No-code pinpoint test sample (1991 EEC diag pages) | https://www.grandmarq.net/gadget73/1991%20EEC%20diag%20pages/no%20code%20pinpoint%20test.pdf | **A/B** | OEM-style pinpoint page fragment (breakout box). |
| S18 | babroval ford-eec-iv-diagnostic | https://github.com/babroval/ford-eec-iv-diagnostic | **B** | Experimental DCL scanner: ATmega128 + 75ALS176 RS-485 bridge, Java UI, `DCL_communication_map.pdf`, fault/parameter CSVs, live-data decode. Pins 18/19 claim; 2400 8N2 init. MIT. |
| S19 | doncreat0r eeciv (DCL on ATmega324P) | https://github.com/doncreat0r/eeciv | **B** | Fuller CART state machine: Echo ID / Go CART, VP macro, PID/DMR maps (FDS/WDS-oriented), cmd tokens A–R, multi-baud probe. MIT. Best open wire-protocol reference found. |
| S20 | FCOM 1993 Mondeo EEC-IV DCL/CART | http://www.obdtester.com/videos/fcom_dcl_cart_eec_iv_diagnostics | **B** | Dealer-class tool names protocol **DCL/CART**; confirms European late EEC-IV streaming path. |
| S21 | Corral “Live Data Stream - EEC-IV” | https://www.corral.net/threads/live-data-stream-eec-iv.2505097/ | **C** | Community interest in DCL adapters; notes custom protocol ≠ J1850. |
| S22 | eectuning late EEC-IV serial / DCL notes | e.g. http://newserv.eectuning.org/forums/viewtopic.php?t=13670 ; https://eectuning.org/forums/viewtopic.php?t=20521 | **C** | “Last of EEC-IV had serial chip / DCL connector”; factory tools / Genisys data stream anecdotes. |

---

## Video (procedure demonstration only)

| ID | Title | URL | Reliability | Notes |
|----|-------|-----|-------------|-------|
| V1 | 1984–1994 Ford KOER self-test | https://www.youtube.com/watch?v=nl2lqqS7vvE | **C** | Visual KOER; comments stress KOEO pass first. |
| V2 | Ford KOEO and KOER Self Tests | https://www.youtube.com/watch?v=m5kF-eRLG9o | **C** | Scan-tool oriented. |
| V3 | Cylinder balance “hidden” test | https://www.youtube.com/watch?v=52GDMvE9xCI | **C** | SFI cylinder balance demo. |
| V4 | FCOM Mondeo DCL/CART session | http://www.obdtester.com/videos/fcom_dcl_cart_eec_iv_diagnostics | **B/C** | Streaming diagnostics demo (see S20). |

---

## Local PDFs already in corpus (diagnostics-adjacent)

| Path | Contents relevance |
|------|-------------------|
| `../10-sources/ford_eectch98.pdf` | Pins, internal diagnostics, LOS |
| `../10-sources/pdfs/self_test_standard_motor_1998.pdf` | STI/STO diagrams, no-tool procedure |
| `../10-sources/pdfs/DCL_communication_map.pdf` | **Mined 2026-08-03** into technical-notes §14 + tables §13–16 — handshake, FAULTS/KOEO/DATA columns, example PIDs |
| `../10-sources/EEC-IV_Software_Manual.pdf` | Strategy software (not service codes) |
| `../10-sources/pdfs/GUFB-strategy-book.txt` | Strategy labels (calibration context) |

---

## Not obtained (gaps)

| Item | Why it matters | Search status |
|------|----------------|---------------|
| Full Ford PCED / service CD Self-Test section PDF | Authoritative flowcharts, app-specific special notes | Only community transcriptions (S1) |
| SAE 820900 full text | Design-era diagnostic goals | Paywalled; cited in Cloud |
| Charles O. Probst *How to Understand, Service, and Modify Ford Fuel Injection…* | Classic technician book | Referenced in Cloud; not digitized in corpus this pass |
| Named strategy self-test disassembly (A9L/GUFB) | Exact DTC bitfields, STO timing | Done in the corpus for A9L (2026-11-21): [`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) §4 |
| Rotunda Super STAR II official manual | Fast-code / DTM key sequences | Not archived here |
| Ford OEM DCL/CART ICD or CART silicon datasheet | Authoritative framing, pin mux, full PID dictionary | OEM DCL ICD **not found**; RE only (S18/S19). CART silicon: Ford HWREF chapter 16 (local, gitignored), used in [dcl-research/](./dcl-research/README.md) |
| Logic-analyzer capture of known US 94–95 PCM | Confirm pins 18/19 + baud vs European Mondeo | Not in corpus |

---

## Citation practice for this folder

In [technical-notes.md](./technical-notes.md), claims tagged **FACT** map primarily to S1–S5 and Cloud pin tables. **CONFLICT** items (e.g. cylinder balance pass 90 vs 99) compare S1 vs S4. Emulator requirements are **INFERENCE** from those facts unless proven in a live ROM capture.
