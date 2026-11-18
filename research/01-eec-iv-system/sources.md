# EEC-IV Architecture — Sources & Bibliography

**Topic:** `eec-iv-architecture`  
**Access / compile date:** 2026-08-03  
**Local copies:** [`../10-sources/`](../10-sources/)

Reliability scale used below:

| Grade | Meaning |
|-------|---------|
| **A** | Primary OEM / peer SAE / manufacturer datasheet |
| **B** | Detailed reverse-engineering compilation with multiple cross-checks |
| **C** | Secondary encyclopedia / tool docs / forums — useful but verify |
| **D** | Anecdote / unsourced / marketing |

---

## Primary & near-primary technical documents

### S1. Tom Cloud — *Technical Notes on the EEC-IV MCU* (rev 1998)

| Field | Value |
|-------|-------|
| Author | Tom Cloud `<cloud@peaches.ph.utexas.edu>` (compiler) |
| Title | TECHNICAL NOTES ON THE EEC-IV MCU |
| Date | Last edited **1998-09-29** (FrameMaker rev 3); earlier 1997 editions exist |
| URL | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf |
| Local | [`../10-sources/ford_eectch98.pdf`](../10-sources/ford_eectch98.pdf), also `eectch98.pdf`, `pdfs/ford_eectch98.pdf` |
| Pages | ~79 |
| Reliability | **B** — best single public hardware/software RE compilation; disclaimer “none guaranteed accurate”; heavy A9L focus |
| Contains | 8061 chipset, M-Bus, pinouts, memory map, opcodes, J3, harness, fuel/spark theory, scalars/tables, LOS, sensors, terms |
| Caveats | OCR/figure uncertainty on memory map; some 8063/8065 naming confusion; community email synthesis |

### S2. Tom Cloud — *Technical Notes* (1997 shorter edition)

| Field | Value |
|-------|-------|
| URL | http://www.auto-diagnostics.info/pdf/ford_eectec10.pdf |
| Local | [`../10-sources/ford_eectec10.pdf`](../10-sources/ford_eectec10.pdf) |
| Date | **1997-11-20** (EECtechnical.doc) |
| Reliability | **B−** — earlier subset of S1 |
| Contains | MCU intro, pinouts, memory map sketch, opcodes summary, diagnostics/fuel/ignition notes |

### S3. SAE 820900 — Hagen & Wilkie (Ford)

| Field | Value |
|-------|-------|
| Authors | **David F. Hagen**, **Dennis F. Wilkie**, Ford Motor Co., Dearborn, MI |
| Title | *EEC-IV Tomorrow’s Electronic Engine Controls Today* (SAE listing; colon optional in secondary cites) |
| Product code | **820900** |
| DOI | **https://doi.org/10.4271/820900** |
| Publisher | SAE International |
| SAE published date | **1982-02-01** (Mobilus metadata) |
| Event | International Congress on Transportation Electronics, Dearborn, MI, **1982-10-04** (Mobilus citation line) |
| Content type | Technical paper (English) |
| Topics (Mobilus tags) | Powertrains; Starters and starting; Technical review |
| URL (canonical) | https://saemobilus.sae.org/papers/eec-iv-tomorrows-electronic-engine-controls-today-820900 |
| URL (legacy download) | https://www.sae.org/gsdownload/?prodCd=820900 → legacy.sae.org (login/paywall) |
| Local PDF | **Not obtained** (2026-08-03 acquisition pass) |
| Reliability | **A** (OEM primary design paper) **if full text held**; abstract/metadata **A** for bibliographic facts only |
| Contains (claimed by abstract + Cloud) | Technology-trend overview → EEC-IV capabilities/features → projection of 1980s powertrain control requirements within EEC-IV design envelope; Cloud refers readers here for design goals and MCU operation detail |
| Status | **Still must acquire full PDF** — only abstract + metadata recovered free |

**Official abstract (FACT — SAE Mobilus, accessed 2026-08-03):**

> In 1982, Ford Motor Company will introduce its all new fourth generation electronic engine control system, EEC-IV, on selected applications starting with the 1983 1.6L EFI engine on Escort, Lynx, EXP and LN7 passenger cars. The EEC-IV system represents a new state-of-the-art in electronic engine management. EEC-IV was planned and designed to provide the system capability, flexibility, and cost/reliability benefits to satisfy Federal and consumer pressures for improved emissions, economy, and performance for all Ford powertrain and fuel delivery systems through the 1980's. This paper presents an overview of the electronic engine control technology trends which led to the development of EEC-IV, a review of EEC-IV capabilities and features, and a projection of future powertrain control requirements which could potentially be contained within the design capabilities of EEC-IV.

**Secondary page-range claim (UNVERIFIED):** Brazilian thesis (Lana / CPS, 202x) cites Hagen & Wilkie 1982 as International Congress on Transportation Electronics **pp. 59–69**. Treat as acquisition hint only until confirmed against SAE PDF or bound proceedings.

**Cloud relationship (FACT from eectch98 / eectec10 text):**

- Cloud *refers* readers to SAE 820900 for “a much more detailed description of the design goals and operation of the EEC-IV MCU.”
- Cloud 1997 draft explicitly lacked a copy: *“For a discussion of the EEC-IV, see SAE paper 820900 (and when you get it, please send me a copy).”*
- Therefore Cloud’s eight numbered “design goals for this custom microprocessor” must **not** be cited as a direct quote/transcript of SAE 820900 until the PDF is in-corpus and compared.

**Acquisition attempts (2026-08-03):** see [open-questions.md](./open-questions.md) § Priority 5 / SAE 820900 log.

### S4. SAE 910253 — Clark, Fortier, Coats

| Field | Value |
|-------|-------|
| Title | Ford Races Its EEC-IV Electronic Engine Control Unit to Improve Production Vehicle Performance and Durability |
| Year | 1991 |
| URL | https://doi.org/10.4271/910253 |
| Reliability | **A** for F1/race EEC-IV usage |
| Local | Not obtained |

---

## Manufacturer / architecture references

### S5. Wikipedia — *Intel 8061*

| Field | Value |
|-------|-------|
| URL | https://en.wikipedia.org/wiki/Intel_8061 |
| Accessed | 2026-08-03 |
| Reliability | **C+** for overview; some content likely from industry insiders; still secondary |
| Contains | M-Bus, address map, HSI/HSO/ADC, 8065 derivatives, companion 8361 |
| Caveats | Not a datasheet substitute |

### S6. Wikipedia — *Ford EEC*

| Field | Value |
|-------|-------|
| URL | https://en.wikipedia.org/wiki/Ford_EEC |
| Accessed | 2026-08-03 |
| Reliability | **C** — EEC-IV section tagged unsourced / possible original research (Oct 2021 tags) |
| Contains | Lineage EEC-I…VII, TFI, diagnostics KOEO/KOER, 8061 intro, F1 note, EEC-V 8065 claims |
| Caveats | Prefer S1/S3 for technical claims |

### S7. Intel MCS-96 / 8096 literature (commercial cousin)

| Field | Value |
|-------|-------|
| Examples | AP-248 *Using the 8096*; MCS-96 handbooks on bitsavers / vintage Intel archives |
| Reliability | **A** for **8096**, **C** as 8061 proxy |
| Use | State time = crystal÷3 analogy; HSI/HSO concepts; **not** pin/vector/memory identity |
| Local stubs | `../10-sources/MCS96.pdf`, `8096_user_manual.pdf` (verify sizes — may be placeholders) |

---

## Strategy / calibration / tooling sources

### S8. Binary Editor Help / Getting Started

| Field | Value |
|-------|-------|
| Titles | BINARY EDITOR HELP FILE; BINARY EDITOR GETTING STARTED |
| URLs | http://www.eecanalyzer.net/dl/BE2012/Help/Binary%20Editor%20Help.pdf ; related Getting Started PDFs |
| Local | [`../10-sources/pdfs/Binary-Editor-Help.pdf`](../10-sources/pdfs/Binary-Editor-Help.pdf), `BE-Getting-Started.pdf` |
| Reliability | **B−** for community-standard strategy vs cal definitions; **C** for hardware |
| Contains | Strategy vs calibration, GUFB/A9L, bank sizes 56/112/256K, VID/PATS on later bins |

### S9. eectuning.org forum corpus

| Field | Value |
|-------|-------|
| URL | https://eectuning.org/forums/ |
| Examples | Strategy & Calibration Download (t=21317); multi-bank 8065 (t=23952); software manual threads (t=23036) |
| Reliability | **B–C** depending on poster; best multi-author RE venue |
| Contains | Bank layouts, strategy names, disassembly practice |

### S10. Moates / Core Tuning strategy lists

| Field | Value |
|-------|-------|
| URL | https://shop.moates.net/pages/ford-strategies-supported |
| Reliability | **C** commercial tool support matrix |
| Contains | GUFB support strength, strategy file ecosystem |

---

## Vehicle / service / diagnostics

### S11. Tomco — Ford EEC-IV Quick Test

| Field | Value |
|-------|-------|
| URL | http://tomco-inc.com/Tech_Tips/ttt6.pdf |
| Reliability | **B** service-oriented |
| Contains | KOEO/KOER procedure overview, early code list style |

### S12. Charles O. Probst — *How to Understand, Service, and Modify Ford Fuel Injection…*

| Field | Value |
|-------|-------|
| Reliability | **B** popular technical book (cited by Cloud) |
| Local | Not in tree |

### S13. w8ji.com — Ford EEC IV notes

| Field | Value |
|-------|-------|
| URL | https://www.w8ji.com/ford_eec_iv.htm |
| Accessed | 2026-08-03 |
| Reliability | **C** — sensor network sketches |
| Contains | Temperature sensor input network illustrations |

---

## Emulation / advanced RE discussions

### S14. BeagleBoard forum — PRU M-Bus ROM emulation proposal

| Field | Value |
|-------|-------|
| Author | Chris Grey (eectuning admin) |
| URL | https://forum.beagleboard.org/t/bbb-prus-to-emulate-the-rom-of-fords-intel-8061-5-microcontrollers/453 |
| Date | 2018-03 |
| Reliability | **C+** architecture understanding; project proposal not completed product |
| Contains | 8061 single-bank vs 8065 4-bank; 12–24 MHz clocks; bus at 1/3 clock; J3/M-Bus slave vision |

### S15. Electronics StackExchange — 8061 256-byte internal memory

| Field | Value |
|-------|-------|
| URL | https://electronics.stackexchange.com/questions/529043/why-is-the-8061-microcontroller-described-as-having-256-bytes-of-internal-memory |
| Reliability | **C** Q&A; useful discussion of register file vs RAM wording |
| Cites | Cloud PDF |

### S16. Ford-trucks injector driver PCB threads

| Field | Value |
|-------|-------|
| Example | https://www.ford-trucks.com/forums/1730220-ecu-ecm-injector-driver-issue-2.html |
| Reliability | **C** hardware photos/RE |
| Contains | HSO → mux → low-side injector drivers description |

---

## Sources searched but not fully obtained

| Item | Why wanted | Barrier |
|------|------------|---------|
| SAE 820900 full text | Primary architecture / design goals & timing narrative | SAE Mobilus paywall; free abstract only (DOI 10.4271/820900). No free PDF on Archive.org, Scholar, ResearchGate, or open web (2026-08-03) |
| Ford EEC Software Manual (leaked/community PDFs referenced on eectuning t=23036) | Strategy internals | Availability / license unclear; not fetched this pass |
| Custom IC Architecture doc (full 534 pp) | **Obtained** under `../10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` | App. A MBus extracted 2026-08-03 → `02-processors/8061/`; remaining chapters partially mined |
| Official 8061 datasheet | Timing, electrical | Never commercially published; Ford/Intel controlled (Architecture Manual is the substitute primary) |

---

## Local file index (architecture-relevant)

| Path | What |
|------|------|
| `../10-sources/ford_eectch98.pdf` | Cloud 1998 full notes |
| `../10-sources/ford_eectec10.pdf` | Cloud 1997 notes |
| `../10-sources/eectch98.pdf` | Duplicate of 1998 |
| `../10-sources/pdfs/GUFB-strategy-book.txt` | Strategy-related text |
| `../10-sources/pdfs/Binary-Editor-Help.pdf` | Tool/strategy definitions |
| `../10-sources/pdfs/BE-Getting-Started.pdf` | Tool intro |
| `../10-sources/pdfs/DCL_communication_map.pdf` | DCL (diagnostics) |
| `../10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` | Ford Architecture Manual (534 pp); MBus App. A |

---

## Citation guidance for this corpus

When writing future notes:

1. Prefer **S1/S2** for pin-level EEC-IV MCU claims.  
2. Prefer **S8/S9** for strategy/calibration naming and bank image layout.  
3. Prefer **S5** only when S1 silent, and flag secondary.  
4. Never present **S6** unsourced EEC-IV prose as FACT without corroboration.  
5. Acquire **S3** before claiming “Ford design intent” beyond Cloud’s paraphrase.
