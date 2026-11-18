# Technical Notes — Tools, Reverse-Engineering, and Community Knowledge

**Topic ID:** `tools-community`  
**Depth:** deep  
**Compiled:** 2026-08-03  
**Purpose:** Primary-source-backed survey of public tools and knowledge bases for Ford **EEC-IV** reverse engineering, diagnostics, and future **8061/8065** software emulation.

**Labeling:** **FACT** = supported by cited primary/vendor/source code · **INFERENCE** = reasoned from facts · **UNKNOWN** = not established after search.

---

## 1. Terminology: strategy vs calibration

Community software and Ford documentation use overlapping names. Consistent corpus language:

| Term | Meaning | Example |
|------|---------|---------|
| **Strategy** | Control algorithms + memory map structure (the “program”) | **GUFB** (SFI-MA strategy family) |
| **Calibration / catch code / box code / tare tag / tune / binary** | Data tables, functions, scalars that parameterize a strategy | **A9L** |
| **Definition (community)** | File telling an editor how to *display/edit* calibration fields | BE `GUFB.xls`, TunerPro `GUFB.xdf` |
| **Payload / DLM / ADX** | What can be *logged* (often needs patch code) | BE Payload sheet; EEC Editor DLM |

**FACT (Binary Editor Help / Getting Started, Clint Garrity):**

> Ford EECs have two parts to the software. The first is the Strategy (AKA Definition) which tells the EEC where the memory locations are (Memory Map) and how to perform calculations… example GUFB. The second is the calibration (AKA catch code, tune, tare tag and/or binary)… example A9L.

**FACT (Moates getting-started):** Multiple box codes (A9L, A3M, …) can share one strategy; changing cal parameters on A3M can make behavior match A9L if strategy matches.

**INFERENCE for emulator:** The MCU executes **one fused image** (code + data). “Strategy” vs “cal” is a *Ford development* and *aftermarket editing* distinction. Emulators must load the **full dump**; definitions only help humans and test oracles.

**Cross-link:** [`../09-calibrations/`](../09-calibrations/), glossary in [`../00-index/GLOSSARY.md`](../00-index/GLOSSARY.md).

---

## 2. Ecosystem map

```
                         ┌──────────────────────┐
                         │  Ford strategy books │
                         │  (GUFB, CDAN2, …)    │
                         └──────────┬───────────┘
                                    │ PID names, control laws
          ┌─────────────────────────┼─────────────────────────┐
          ▼                         ▼                         ▼
   ┌─────────────┐          ┌──────────────┐          ┌──────────────┐
   │ Disassemblers│          │ Editors/defs │          │ Diagnostics  │
   │ SAD / SAD806x│          │ BE / TP / EE │          │ DCL / STI    │
   │ Ghidra 806x  │          │ XDF / XLS    │          │ scanners     │
   └──────┬──────┘          └──────┬───────┘          └──────┬───────┘
          │                        │                         │
          │         ┌──────────────┴──────────────┐          │
          │         ▼                             ▼          │
          │  ┌─────────────┐              ┌──────────────┐   │
          │  │ J3 hardware │              │ ROM dumps    │   │
          │  │ QH / F3 /   │◄────────────►│ catch codes  │   │
          │  │ TwEECer     │              └──────────────┘   │
          │  └─────────────┘                                 │
          ▼                                                  ▼
   ┌────────────────────────────────────────────────────────────┐
   │  Target of this corpus: 8061/8065 emulator + diagnostics   │
   └────────────────────────────────────────────────────────────┘
```

**FACT:** Commercial “emulation” (QuarterHorse) means **realtime external ROM/RAM substitution on J3**, not instruction-set emulation.

---

## 3. Binary Editor and EEC Analyzer

### 3.1 Identity

- **Product:** Binary Editor (**BE**), companion **EEC Analyzer (EA)** for log analysis.  
- **Author:** Clint Garrity (help file author field).  
- **Site:** https://www.eecanalyzer.net/  
- **Local primary docs:**  
  - `../10-sources/pdfs/Binary-Editor-Help.pdf` (Help rev **5.936**, 01 Jun 2026, 83 pages)  
  - `../10-sources/pdfs/BE-Getting-Started.pdf` (12 Aug 2009)

### 3.2 Capabilities (FACT — Help §1)

- Build/edit calibration files (tunes).  
- Build/edit strategy files (definitions).  
- Hardware: Moates, TwEECer, SLC Pure Plus, Drew Technologies, McS1, Innovate LMx, PLX, Chrysler SCI (limited), Zeitronix, Snake Performance, TI Performance.  
- Compare calibrations; realtime logging; update parameters while running; live table tracing/mapping; multi-hardware logging.

### 3.3 Licensing model (FACT — Help TOC §3; Moates guides)

| Layer | Mechanism |
|-------|-----------|
| Software | Per-PC license (~$80 class historically) |
| Hardware features | Tied to supported devices |
| Strategy | Free `.xls` vs paid `.cry` (author registration; machine code) |
| Database / tokens | Mentioned in help (tokenized features) |

**Derek Fenwick defs (FACT — Moates):** ~$25/strategy; register with machine code; author string “Derek”.

**Core Tuning (FACT — Moates):** Commercial comprehensive BE strategies, especially EEC-V; often sold as QH bundles.

### 3.4 Strategy file architecture (summary)

Deep schema: [definition-formats.md](./definition-formats.md). Highlights:

- Excel worksheets: Scalars, Functions, Tables, Levels, Payload, TwEECer, QHorse, Config.  
- Scaling equations encode fixed-point (e.g. `X/512`).  
- Checksum windows and `PCMType` (`EEC_56K`, etc.) in Config.  
- QH patch auto-generation for internal RAM logging.

### 3.5 Bank size guidance (FACT — Help §5)

| Era | Banks | Size |
|-----|-------|------|
| 1986–1995 | 1 | 56K |
| 1996–1998 | 2 | 88K or 112K |
| 1999–200x | 4 | 216K or 224K |

Exceptions exist.

### 3.6 Emulator takeaways from BE

1. Community **memory maps of calibrations** are mature for popular strategies (GUFB).  
2. **Patch code** regions document which addresses are on-chip vs external—critical for accurate RAM models.  
3. BE is **not** an ISA simulator; do not treat UI equations as MCU operations.  
4. Free GUFB path is the best on-ramp for A9L-class emulator tests.

---

## 4. TunerPro / TunerPro RT

### 4.1 Identity

- **Author:** Mark Mansur / Creational Technologies.  
- **Site:** https://www.tunerpro.net/  
- **FACT (download page 2026):** TunerPro free; TunerPro RT donation ~$39; current builds listed as 5.00.x (Jan 2026).

### 4.2 Ford support

**FACT (tunerpro.net bin defs):**

- Requires v4.13+ for listed Ford XDFs.  
- Official catalog includes GUFB, GUFA, GUF1, LUX0, CBAZA, CDAN4, CRAJ0, Aussie strategies, Cosworth IAW, etc.  
- Broader “FBFG2” points externally to EFI Dyno Tuning for 1983–2017 claim.  
- **Accuracy disclaimer:** community files; use at own risk.

**FACT (Moates):** QH support from TPRT v5; Ford strategy coverage **sparse** vs BE but GUFB and CBAZA called “extremely solid.” ADX format for datalogging definitions.

**Local artifact:** `../10-sources/GUFB.xdf`.

### 4.3 Emulator takeaways

- XDF is a portable address/scale catalog—good for automated test vector generation.  
- Prefer **cross-checking** XDF addresses against SAD + BE free def before trusting.  
- ADX/QH path less documented publicly than BE’s QHorse sheet.

---

## 5. EEC Editor (Paul Booth)

**FACT (Moates strategies page):**

- Lightweight Ford ROM editor.  
- Pricing historically per strategy (EEC-IV edit ~$20 + DLM ~$25).  
- Large strategy list; many “edit only,” fewer with datalog.  
- “Not currently (2021) very actively developed” but may cover vehicles others lack.  
- Defs in `definitions\`; datalog in `dlms\`.

**INFERENCE:** Useful when BE/TP lack a strategy; secondary for GUFB-class work.

---

## 6. TwEECer and CalEdit

**FACT:**

- J3 module substituting external memory for internal PROM ([tweecer.com](https://www.tweecer.com/tellmore.htm)).  
- Free CalEdit + CalCon; install guide PDF saved locally.  
- Proprietary `.ccf` saves; interoperability with BE requires hardware path (community).  
- Strategy must match host EEC (cannot cross-flash GUFB image onto GUF1 host via TwEECer).  
- Logging limited parameter count vs QH.

**Historical role:** Dominant early DIY Fox-body path; still relevant for legacy users; QH+BE is modern default in Moates literature.

---

## 7. Moates hardware stack (J3)

Full detail: [hardware-tools.md](./hardware-tools.md).

| Device | Role |
|--------|------|
| **QuarterHorse** | Realtime cal + high-rate log + stock read |
| **F3** | Permanent chip |
| **Jaybird** | Program F3 |
| **Burn2+F2A/F2E** | Program F3 + read EEC |
| **Destiny/F8** | Multi-tune encrypted chip |

**FACT (Cloud):** J3 presents multiplexed AD bus + PROM disable—foundational for all these products.

**Emulator distinction:** QH **emulates ROM**, not the **8061**. For CPU emulation, J3 still informs **external memory timing and disable semantics**.

---

## 8. Disassembly and static RE tools

Full detail: [disassembly-toolchain.md](./disassembly-toolchain.md).

### 8.1 SAD (primary recommendation)

- **Repo:** https://github.com/tvrfan/EEC-IV-disassembler  
- **FACT:** Semi-automatic disassembler for EEC-IV/V; stable 4.13; Win32 + Linux64 + source.  
- **FACT:** Directive files can override analysis aggressively—verify with bare runs.  
- **Docs:** user manual, command definition, SADWIN PDF in repo.

### 8.2 SAD806x

- **Repo:** https://github.com/OpenEEC-Project/SAD806x  
- **FACT:** GPL-3.0 C# GUI; XDF/XLS/SQLite export pathways visible in source.  
- Bridge from raw RE → editor definitions.

### 8.3 Ghidra-EEC-806x

- **Repo:** https://github.com/mercury64/Ghidra-EEC-806x  
- **FACT:** Apache-2.0 SLEIGH module; install as `Processors/806x`; compile with `sleigh`.  
- Experimental maturity; pair with SAD.

### 8.4 Historical / other

- Bill Lawrence disassembler (forum era).  
- TunerCat commercial claim of 8061 source RE.  
- Andrew March “Sucka” archive (OpenEEC EECSucka-Archive); Ender11 updates on eectuning.

---

## 9. Strategy definition files and Ford strategy books

### 9.1 Community definition formats

| Format | Tool | Notes |
|--------|------|-------|
| `.xls` / `.cry` | Binary Editor | Free vs licensed |
| `.xdf` | TunerPro | XML community defs |
| `.adx` | TunerPro RT | Datastream / QH |
| `.def` + DLM | EEC Editor | Per-strategy paid |
| `.ccf` | CalEdit | Proprietary |

See [definition-formats.md](./definition-formats.md).

### 9.2 Ford strategy books (gold for naming)

**FACT:** OpenEEC-Project/Strategy-Documents hosts extracts including:

- **GUFB** (txt/docx/pdf) — SFI-MA strategy book  
- CDAN2, LHBH1, CRAI8  

**Local:** `../10-sources/pdfs/GUFB-strategy-book.txt` (~1.2 MB text).

**FACT (document header):**

- Copyright **1989 FoMoCo**  
- Title: Electronic Fuel Injection (SFI-MA) Strategy Book  
- Strategy level **GUFB**  
- Note: OVER 16K; requires 2732 chips  
- For EEC-IV modules SFI-MA1, SFI-MA2, SFI-MA3  
- Contact: Paul Baltusis, Powertrain Strategy Section (Dec 7, 1987 date line)  
- Note about new module/processor **#XF-252812** required for this and succeeding versions  

**Emulator use:** Control-system documentation (what closed-loop fuel, spark modifiers, dashpot, etc. *mean*), not a substitute for binary.

**IP note:** Copyrighted Ford material; archive for private research; do not republish wholesale.

### 9.3 Strategy support matrices

Moates maintains the best **cross-product** lists (BE free, Fenwick, Core, TunerPro, EEC Editor, Australian). Snapshot tables in [tables.md](./tables.md). **Re-check** eecanalyzer.net—lists age quickly.

---

## 10. Technical PDF corpus (public)

### 10.1 Tom Cloud — *Technical Notes on the EEC-IV MCU* (1998)

**FACT (intro of local PDF):**

- Compiler: Tom Cloud; last edited **9/29/98**.  
- Disclaimer: collected from literature, email, newsgroups; **none guaranteed accurate**.  
- Focus consensus: **A9L** configuration.  
- EEC-IV design began 1978; first production 1983 1.6L Escort family.  
- J3: AD bus + PROM disable for aftermarket modules.  
- Points to **Intel 8096 (MCS-96)** literature and SAE **820900**.  
- Mentions Probst book; mailing lists EEC-IV, DIY-EFI, Fordnatics (hosts now defunct).  
- TOC promises hardware chipset, 8061 memory map, opcode maps, interrupt vectors, register map, J3 pinout, software sections (fuel, spark, LOS, tables), sensors.

**Conflict:** Search engines/snippets suggest ~79 pages or multi-part PDFs; **local public mirrors** often deliver only ~10 pages (intro+TOC). OpenEEC lists `eectch98.pdf` (Git LFS risks).

**Status:** Treat available extract as **FACT** for intro claims; mark body tables **UNKNOWN** until full PDF recovered. See [open-questions.md](./open-questions.md).

**Local:** `../10-sources/pdfs/ford_eectch98.pdf`, `../10-sources/eectch98.pdf`.

### 10.2 OpenEEC Useful-Docs set

Listed files (when LFS complete):

- 8061_opcodes.doc  
- 8096_user_manual.pdf  
- EEC-IV Custom Integrated Circuits Architecture and Hardware Reference.pdf  
- EEC-IV Software Manual.pdf  
- EEC-IV Calibration Console and DAC Module Course Text 1988  
- EEC_handbook.zip  
- MCS96.pdf  
- eectch98.pdf  

**FACT (Useful-Docs README):** 8061/8065 based on 8096 core—user manual useful for instruction set but fixed addresses differ.

### 10.3 Binary Editor PDFs

Already covered; highest-quality **aftermarket tool** documentation available.

### 10.4 DCL communication map

**Local:** `../10-sources/pdfs/DCL_communication_map.pdf` from babroval (experimental).

---

## 11. Diagnostics-oriented software

### 11.1 Self-test (KOEO/KOER)

Classic STI/STO pulse-width code readers (commercial and DIY). Not the focus of BE/QH (which target cal + RAM). Document under [`../06-diagnostics/`](../06-diagnostics/).

### 11.2 DCL scanners

**FACT (babroval/ford-eec-iv-diagnostic):**

- Java desktop + AVR bridge.  
- DCL on pins 18–19 of 60-pin; RS-485-like.  
- Many EEC-IV lack DCL.  
- MIT license.  
- Experimental command discovery.

**Related:** flxkrmr eec-iv-reader GUI/Arduino; FCOM DCL/CART videos for European Mondeo-class modules.

### 11.3 OBD-II / ELM / J2534

Relevant to late EEC-V transition vehicles; BE lists ELM and J2534 support. For pure EEC-IV 8061 work, secondary.

### 11.4 HP Tuners

**FACT (2026 press):** HP Tuners announced EEC-**V** support on MPVI4—**not** classic EEC-IV 8061 path. Mention only to avoid confusion.

---

## 12. Community knowledge bases

### 12.1 eectuning.org

**FACT:** Long-standing primary forum for Ford EEC DIY tuning and RE.

- General tuning, Binary Editor support culture.  
- **EECGeeks** forum (`f=8`): BIN hacking, definitions, SAD progress, strategy internals.  
- Threads: beginners’ definition development; SAD updates; project RE of binaries; strategy document explanations.

**Access note (2026-08-03):** Direct fetches intermittently failed; content still appears in search indexes. Prefer archive copies of critical threads.

### 12.2 pcmhacking.net

**FACT:** Ford section and “EEC-IV and EEC-V Hardware Notes” (DWS et al.) discuss RAM/ROM types, CART, DUCE, bin structure, unused code, cal console checks on 8065 bins.

Complements eectuning’s software focus with **hardware RE**.

### 12.3 Moates support / education

High-quality hardware procedure and strategy matrices. Software lists lag vendor sites.

### 12.4 EFI Dyno Tuning (Decipha / Michael Ponthieux)

**FACT (Moates):** Major source of TunerPro EEC-V definitions and education. Site fetch failed this pass—treat as important external XDF warehouse to archive later.

### 12.5 Australian community

**FACT (Moates):** TunerPro preferred for many Aussie EECs; tiperformance.com.au technical page; strategies NVMG8, NVAF91, etc. via Fenwick/BE or XDF authors.

### 12.6 Historical mailing lists

Cloud-era EEC-IV list, DIY-EFI, Fordnatics—origin of public RE culture; archives fragmentary.

### 12.7 Social / video

Facebook BE groups; Leech Motorsports YouTube (BE basics, A9L limits with QH)—secondary pedagogy.

### 12.8 OpenEEC-Project org

Durable **file** hosting when forums rot: docs, strategy books, SAD forks, hardware board files, VBF collection (later platforms).

---

## 13. GitHub and open-source inventory

See [tables.md §9](./tables.md). Highest value for this project:

| Priority | Repo | Why |
|----------|------|-----|
| P0 | tvrfan/EEC-IV-disassembler | Production-grade disasm |
| P0 | OpenEEC Strategy-Documents + Useful-Docs | Primary literature |
| P1 | OpenEEC SAD806x | Def export + GUI RE |
| P1 | mercury64 Ghidra-EEC-806x | Interactive analysis |
| P1 | babroval ford-eec-iv-diagnostic | DCL protocol data |
| P2 | flxkrmr readers | OBD-I tooling |
| P2 | EECSucka-Archive | Historical utilities |

**No P0 full-system CPU emulator repository** was identified.

---

## 14. Definition quality, risk, and verification

**FACT (TunerPro disclaimer):** Bad definitions can harm engines if used for tuning.

**INFERENCE for research:** Bad definitions harm *conclusions* about memory layout if not verified.

**Verification ladder:**

1. Cold SAD disassembly of known-good stock bin.  
2. Cross-check addresses against free BE GUFB.xls **and** GUFB.xdf.  
3. Cross-check PID names against GUFB strategy book.  
4. On-hardware (optional): QH log of payload tags vs expected physics.  
5. Only then trust addresses in emulator unit tests.

**Checksums:** Editors recompute ROM checksums; MCU may verify—emulator must either implement check or soft-disable for experiments.

---

## 15. Emulator-oriented synthesis

### 15.1 What community tools give the emulator project “for free”

| Asset | Use |
|-------|-----|
| SAD listings | Control flow, ISRs, table walkers |
| Free defs / XDF | Cal layout oracles |
| Strategy books | Expected control behavior |
| Cloud/MCS-96 | ISA baseline + differences |
| QH patch docs | On-chip vs off-chip memory |
| DCL maps | Diagnostic I/O model |
| J3 descriptions | External ROM substitute model |

### 15.2 What they do **not** give

| Gap | Impact |
|-----|--------|
| Cycle-accurate 8061 timing | Real-time fuel/spark edge fidelity |
| Full peripheral silicon models (DUCE, DARC, TFI interface analog) | I/O side effects |
| Guaranteed undefined opcode behavior | Edge-case ROM compatibility |
| Complete DCL command set | Full dealer-tool parity |
| Legal redistribution of ROMs/strategy books | Sharing constraints |

### 15.3 Recommended emulator milestones using these tools

1. **Opcode conformance** — MCS-96 + 8061 difference tables; self-test against SAD-decoded sequences from a small ROM region.  
2. **Boot + idle spin** — reset vector through init; no full engine model yet.  
3. **Self-test path** — STI/STO or subset KOEO.  
4. **Cal table integrity** — load A9L; verify known scalar/table decode using XDF equations *as test oracles only*.  
5. **HSO schedule smoke test** — compare event programming patterns from disasm (not QH).  
6. **Optional J3 external image** — dual memory map modes.

Cross-link: [`../08-emulator-notes/`](../08-emulator-notes/).

### 15.4 Cycle timing and undefined behavior (explicit)

- **UNKNOWN:** Exhaustive 8061 vs 8096 cycle deltas for all opcodes from public free sources in this pass.  
- **FACT:** Cloud document *claims* instruction difference tables exist in full version (Table 9).  
- **INFERENCE:** Community tuning tools assume correct hardware timing and never document wait states—emulator authors must use Intel docs + measurement.  
- **Undefined opcodes / reserved I/O:** Mark UNKNOWN; trap or NOP only after hardware experiments—do not invent datasheet numbers.

---

## 16. Licensing and research ethics summary

| Material | Practice |
|----------|----------|
| BE/EA, paid defs | License for interactive use; don’t redistribute binaries/keys |
| Free XDF / forum defs | Preserve attribution; respect takedown |
| SAD / SAD806x / Ghidra module | Follow OSS licenses (note SAD commercial-use disclaimer) |
| Ford strategy books / ROM dumps | Private archival RE; copyright remains with rights holders |
| Cloud notes | Shared historically for hobby RE; still “use at own risk” |

---

## 17. Practical lab kit (research-oriented)

**Minimum software:**

1. SAD 4.13 (Linux or Win)  
2. Ghidra + 806x module  
3. TunerPro free + GUFB.xdf  
4. BE trial/free defs if Windows available  
5. Hex editor + checksum scripts (project-local)

**Minimum literature:**

1. GUFB strategy book text  
2. MCS-96 / Using 8096  
3. Cloud notes (full when obtained)  
4. BE Help PDF  

**Optional hardware:**

1. Junkyard EEC + clean J3  
2. QH or F3+Jaybird for dumps  
3. Logic analyzer on J3/bus for timing  
4. DCL adapter if target module supports it  

---

## 18. Conflicts and credibility

| Topic | Positions | Credibility judgment |
|-------|-----------|----------------------|
| BE free strategy list | Moates 2018 static list vs “download BE and update” | **Live BE inventory** wins |
| eectch98 length | Snippets 79 pp vs local 10 pp | **Multi-part original**; local incomplete |
| 8065 “in EEC-IV” | Mixed forum language | Prefer **box-specific** ID; 8065 often multi-bank late IV / V |
| TwEECer “supports most strategies” | Marketing vs “supports loosely” user posts | User caveats more credible |
| TunerPro Ford completeness | Free XDF list vs Moates “sparse QH” | Both true: **edit** defs more common than **QH RT** defs |

---

## 19. See also (topic files)

- [README.md](./README.md) — navigation  
- [tables.md](./tables.md) — matrices  
- [definition-formats.md](./definition-formats.md) — XLS/XDF/DEF  
- [disassembly-toolchain.md](./disassembly-toolchain.md) — SAD/Ghidra  
- [hardware-tools.md](./hardware-tools.md) — J3 stack  
- [sources.md](./sources.md) — bibliography  
- [open-questions.md](./open-questions.md) — gaps  

---

## 20. Change log

| Date | Change |
|------|--------|
| 2026-08-03 | Initial deep survey: web research, primary page reads, local PDF/XDF/strategy-book acquisition, multi-file notes |
