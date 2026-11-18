# Hardware I/O — Sources

Access date for web resources unless noted: **2026-08-03**.  
Local PDF copies under [`../10-sources/pdfs/`](../10-sources/pdfs/).

Reliability scale: **A** primary/authoritative · **B** high-quality secondary / long-form RE · **C** forum consensus · **D** anecdotal

---

## Primary / compiled technical

| ID | Citation | URL / path | Reliability | Contains |
|----|----------|------------|-------------|----------|
| CLOUD97 | Tom Cloud (comp.), *Technical Notes on The EEC-IV MCU*, 1997-11-20 | https://www.auto-diagnostics.info/pdf/ford_eectec10.pdf · local `ford_eectec10.pdf` | **B** (community compilation of RE + e-mail; not Ford OEM manual; author disclaimer) | 8061 overview, memory map, interrupt vectors, pinouts, fuel/ignition narrative, MAF tables, terms |
| CLOUD98 | Tom Cloud (comp.), *Technical Notes on The EEC-IV MCU* (rev 3 FrameMaker), 1998-09-29 | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf · local `ford_eectch98.pdf` | **B** | Expanded hardware (HSI/HSO diagrams, register map), sensors section (EGO, EGR, ACT, TFI/PIP, knock, VSS, AFM), software/calibration excerpts, A9L focus |
| WIKI8061 | Wikipedia, *Intel 8061* | https://en.wikipedia.org/wiki/Intel_8061 | **B** (well-sourced summary; not a datasheet) | HSI/HSO/ADC architectural differences vs 8096; M-bus; 8065 derivative notes |
| SAE820900 | Hagen & Wilkie (Ford), *EEC-IV: Tomorrow’s Electronic Engine Controls Today*, SAE 820900 | (paywalled SAE; cited by Cloud) | **A** (OEM design paper) | Design goals of EEC-IV MCU — **not retrieved full text this pass** |
| PROBST | Charles O. Probst, *How to Understand, Service, and Modify Ford Fuel Injection and Electronic Engine Control*, Bentley | ISBN 0-8376-0301-3 | **A/B** (trade service book) | Sensors, actuators, algorithms overview — **not OCR’d this pass**; Cloud recommends |
| GUFB | Ford *GUFB* strategy documentation (change log / strategy text) | local `../10-sources/pdfs/GUFB-strategy-book.txt` | **A** (internal strategy) | PIP filters, ISC, MAF, injector algorithm change history; names modules |

---

## Ignition (TFI / EDIS)

| ID | Citation | URL | Reliability | Contains |
|----|----------|-----|-------------|----------|
| TFI-FORDSIX | *Understanding Standard and Signature PIP Thick Film Ignition*, FordSix | https://fordsix.com/threads/understanding-standard-and-signature-pip-thick-film-ignition.81515/ | **B/C** | PIP duty, Signature PIP, IDM 22 kΩ, CCD vs push-start |
| TFI-PDF | Ford TFI electronic ignition notes (mirrored PDF) | https://www.49ccscoot.com/manuals/FORD%20TFI%20electronic%20ignition.pdf | **B** | Module wiring, PIP/SPOUT/IDM narrative |
| TFI-RANGER | Ranger Station TFI troubleshooting | https://www.therangerstation.com/tech/ford-eec-ivtfi-iv-electronic-engine-control-troubleshooting/ | **C** | Codes 14/18, resistance charts |
| EDIS-ASLABS | Autosport Labs, Ford EDIS technical information | https://wiki.autosportlabs.com/Ford_EDIS_technical_information | **B** | SAW formula, ranges, resolution |
| EDIS-BG | Bowling & Grippo / MegaJolt EDIS summary | http://www.bgsoflex.com/mjl/mjl_edis_summary.html · MegaManual EDIS pages | **B** | SAW = 1536 − 25.6×°, wasted spark overview |
| EDIS-DAINST | dainst.com EDIS info (fetch failed 2026-08-03) | http://www.dainst.com/info/edis/edis.html | **B** (historical) | Module pinouts 4/6/8 — content known via secondary quotes |

---

## Sensors / system service

| ID | Citation | URL | Reliability | Contains |
|----|----------|-----|-------------|----------|
| FORDSIX-BASICS | MechRick, *EEC-IV basics*, FordSix 2021 | https://fordsix.com/threads/eec-iv-basics.82486/ | **B** | Dealer-tech overview: MAP frequency, self-test, SEFI balance test, connectors |
| MAP-FREQ | FullsizeBronco / Ford-trucks MAP testing threads | e.g. https://www.fullsizebronco.com/threads/quick-map-sensor.305697/ | **C** | 92–162 Hz band, 100 Hz idle class claims |
| TPS-MYTH | eectuning / Facebook service posts on TPS self-learn | https://eectuning.org/forums/viewtopic.php?t=502 | **C** | Closed-throttle self-calibration |
| ECT-STANGNET | ACT & ECT sensor voltage thread | https://stangnet.com/mustang-forums/threads/ect-act-sensor-voltage.844039/ | **C** | Shared thermistor tables |
| W8JI | W8JI Ford EEC-IV page | https://www.w8ji.com/ford_eec_iv.htm | **C** | Temperature sensor internal network sketch |
| GARY-SA | Gary’s Garagemahal EEC-IV Sensors & Actuators (Ford training scan index) | https://www.garysgaragemahal.com/eec-iv-sensors--actuators.html | **A** pointer | Points to 1986 Ford Parts & Service sensors/actuators training — page is library hub |
| TRANSMISSIONDIGEST | *EEC-IV and EEC-V Systems – Odd Behavior* | https://www.transmissiondigest.com/eec-iv-and-eec-v-systems-odd-behavior/ | **B** | Shared VREF splice issues (IAT/ECT/EVP/TPS) |
| HEMMINGS-EEC | Hemmings EEC history piece | https://www.hemmings.com/stories/eec-ing-it-out/ | **C** | High-level I/O description, VREF generation difference vs earlier EEC |

---

## Community RE / strategy tooling

| ID | Citation | URL | Reliability | Contains |
|----|----------|-----|-------------|----------|
| EECTUNING | eectuning.org forums (HSO, MAF, injectors, interrupts) | https://eectuning.org/ | **B/C** | Practical HSO programming, adaptive fuel, channel maps per strategy |
| CLOUD-MAILING | Historical EEC-IV mailing list (defunct URLs in Cloud intro) | e.g. eelink.umich.edu (historical) | **C** | Source material for Cloud compilation |

---

## Intel / MCS-96 peer documentation

| ID | Citation | Notes |
|----|----------|-------|
| AP-248 | Intel *Using the 8096* (Application Note) | Cloud recommends for A/D and HSI/HSO concepts; 8096 ≠ 8061 pin-compatible but peripheral ideas transfer carefully |
| MCS-96 manuals | Commercial 8x9x user guides | Useful for SAR ADC / HSO CAM mental models; **do not copy pin numbers** |

Local related: `../10-sources/pdfs/80C196KB_Users_Guide_270651-003.pdf` (MCS-96 family peer).

## Primary HSO silicon (2026-08-03 gap close)

| ID | Citation | Location | Reliability | Contains |
|----|----------|----------|-------------|----------|
| FORD-ARCH | Ford *EEC-IV Custom ICs Architecture / Hardware Reference* §5-3.8 HSO Port | `../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` | **A** | Bit-level HSO command, CAM fill/overflow, match batching, latency — **authoritative for 8061** |
| EECT-HSIHSO | eectuning.org t=15739 (HSI/HSO how-to) | https://eectuning.org/forums/viewtopic.php?t=15739 | **C** | mpaton RE: discrete injector on/off HSO commands on 8061 |

---

## Sources searched but not fully obtained this pass

| Target | Attempt | Result |
|--------|---------|--------|
| SAE 820900 full PDF | web_search | Citations only; paywall |
| Probst book full text | search | Not free; Cloud summary used |
| Official 8061 datasheet | search | No public full datasheet found |
| Ford “EEC Architecture and Hardware” internal book | eectuning mention | Not freely available |
| dainst.com EDIS page | web_fetch | HTTP failure; used secondary quotes |
| MegaManual EDIS page | web_fetch | HTTP failure; search snippets + ASLabs used |
| Gary’s full sensors training PDF body | page hub only | Did not extract full training manual images |

---

## How to cite in notes

Prefer short keys: `CLOUD98`, `WIKI8061`, `EDIS-ASLABS`, `FORDSIX-BASICS`, `GUFB`.  
Separate **FACT (CLOUD98)** from **INFERENCE** and **UNKNOWN** in technical prose.
