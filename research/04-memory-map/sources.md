# Sources — Memory Map Research

Access date for web retrieval: **2026-08-03** unless noted.

Reliability scale: **Primary** (OEM/Intel silicon docs, factory strategy books) · **Strong secondary** (careful RE compilations) · **Secondary** · **Tertiary/community**.

---

## Primary / near-primary

| ID | Citation | Local path / URL | Reliability | Contents used |
|----|----------|------------------|-------------|---------------|
| S1 | Tom Cloud (comp.), *Technical Notes on the EEC-IV MCU*, 20 Nov 1997 (eectec10) | https://www.auto-diagnostics.info/pdf/ford_eectec10.pdf · local: [`../10-sources/ford_eectec10.pdf`](../10-sources/ford_eectec10.pdf), [`../10-sources/pdfs/ford_eectec10_cloud_1997.pdf`](../10-sources/pdfs/ford_eectec10_cloud_1997.pdf) | Strong secondary | Memory map (early), register sketch, vectors, KAM 128-byte note, J3 |
| S2 | Tom Cloud (comp.), *Technical Notes on the EEC-IV MCU* (EECTCH98), last edited 29 Sep 1998 | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf · local: [`../10-sources/ford_eectch98.pdf`](../10-sources/ford_eectch98.pdf), [`../10-sources/pdfs/ford_eectch98_cloud_1998.pdf`](../10-sources/pdfs/ford_eectch98_cloud_1998.pdf) | Strong secondary | Full map sizes, Table 14 registers, vectors, A9L tables/scalars, table format |
| S3 | FoMoCo, *Electronic Fuel Injection (SFI-MA) Strategy Book — GUFB*, copyright 1989; strategy text dated Dec 1987 (Paul Baltusis / Powertrain Strategy) | Local: [`../10-sources/pdfs/GUFB-strategy-book.txt`](../10-sources/pdfs/GUFB-strategy-book.txt) | **Primary** (strategy) | Ch. 22 KAM qualification; KAMQA/B/C at B80/BC9/BF6; adaptive/ISC KAM; EMR history on RAM moves |
| S4 | Hagen, D. & Wilkie, D., *EEC-IV Tomorrow’s Electronic Engine Controls Today*, SAE 820900, Ford Motor Co. | SAE paper (paywall; cited throughout Cloud) | Primary (design goals) | Design goals for 8061/8361; not fully retrieved as PDF in this pass |
| S5 | Intel MCS-96 / 8096 literature (e.g. AP-248 *Using the 8096*, order 270061-002) | Intel historical app notes (referenced by Cloud) | Primary (family) | Register-file model, A/D, HSI/HSO concepts; pinout/opcodes differ from 8061 |
| S15 | Ford *EEC-IV Custom ICs Architecture / Hardware Reference* (PECE / Electronics Division) | Local: [`../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`](../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf) | **Primary** (silicon/module) | §2 memory configs (1st/2nd gen); Tables 2-2…2-5 maps; Ch.13 **6303** 128 B KAM + CS address slots; Ch.12–15 **81C61** 2K keep-alive RAM; ES-N7700010 / 2K KAM eng. specs |

**KAM size/base research pass (2026-08-03):** S2 + S3 + **S15** resolve CF-KAM layering (device vs window vs 2nd-gen 2K). Web forum probes (eectuning t=5240 adaptive map) partially unreachable; Architecture Manual was the decisive primary.

---

## Secondary technical / tooling

| ID | Citation | URL | Reliability | Contents used |
|----|----------|-----|-------------|---------------|
| S6 | Binary Editor Help (BE2012) | http://www.eecanalyzer.net/dl/BE2012/Help/Binary%20Editor%20Help.pdf · local under `../10-sources/pdfs/` | Secondary | Strategy vs calibration; bank sizes 56k/112k/224k |
| S7 | Binary Editor Getting Started | http://eecanalyzer.net/tech/docs/Getting%20Started.pdf · local `BE-Getting-Started.pdf` | Secondary | Same conceptual split |
| S8 | Wikipedia, *Ford EEC* | https://en.wikipedia.org/wiki/Ford_EEC | Secondary (EEC-IV section poorly sourced) | MBUS custom memory; 8K+128 → 32K+1K; 2-device bus limit; 8065 expansion |
| S9 | grandmarq / oldfuelinjection EEC Computers page | https://www.grandmarq.net/oldfuelinjection/page3.html | Tertiary | ROM/KAM/RAM popular explanation; strategy modes |

---

## Community RE / forums

| ID | Citation | URL | Reliability | Contents used |
|----|----------|-----|-------------|---------------|
| S10 | eectuning — strategy vs RAM map (CBAZA vs GUFB) | https://eectuning.org/forums/viewtopic.php?t=19485 | Community | RAM map differs by strategy |
| S11 | eectuning — adaptive / KAM map discussion | https://eectuning.org/forums/viewtopic.php?t=5240 | Community | External RAM/KAM between 0100–0C00 per Cloud map |
| S12 | eectuning — custom EPROM address ranges | http://newserv.eectuning.org/forums/viewtopic.php?t=23952 | Community | 8762 ranges $2000–$5FFF / $6000–$9FFF |
| S13 | eectuning — slave PC / bank 0x2000 | https://eectuning.org/forums/viewtopic.php?t=23493 | Community | SPC load 0x2000 on bank select |
| S14 | Moates / Ford tuning getting started | https://shop.moates.net/pages/ford-tuning-getting-started-with-moates-hardware | Vendor | Strategy defines cal layout |

---

## Related local corpus files

| Path | Role |
|------|------|
| [`../10-sources/bibliography.md`](../10-sources/bibliography.md) | Master bibliography stub |
| [`../10-sources/pdfs/`](../10-sources/pdfs/) | PDF/text archive |
| [`../00-index/SOURCE-CATALOG.md`](../00-index/SOURCE-CATALOG.md) | Index catalog |
| [`../02-processors/8061/`](../02-processors/8061/) | CPU notes |
| [`../09-calibrations/`](../09-calibrations/) | Dump examples |

---

## Sources sought but not fully retrieved this pass

| Item | Attempt | Status |
|------|---------|--------|
| SAE 820900 full PDF | Search + Cloud citation | Not free full text in session |
| Intel official 8061 datasheet | Search | **Not found** (custom, never commercial) |
| Ford *EEC-IV Custom IC Architecture* full manual | Large PDF present; KAM/map chapters mined 2026-08-03 | **Partial** — OCR/table cleanup for mask B/C still useful |
| Ford *EEC-IV Software Manual* | Local stub tiny/empty | **Blocked** |
| Complete MCS-96 user manual PDF | Local stub | Need full download |
| eectuning some threads | web_fetch/open failed | Partial via search snippets |

---

## How to cite in notes

Prefer: **(S2 EECTCH98)** for register/map tables; **(S3 GUFB)** for KAM logic addresses; **(S8 Wiki)** only for hardware evolution narrative with caution; **(S6 BE)** for bank file sizes.
