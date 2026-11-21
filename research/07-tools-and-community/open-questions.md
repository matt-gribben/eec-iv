# Open Questions — Tools and Community

Items to verify, resolve conflicts, or deepen for emulator/diagnostic work.

---

## Documentation completeness

1. **Tom Cloud *Technical Notes on the EEC-IV MCU* full document**  
   - **Known:** Public PDF mirrors often return only ~10 pages (intro + TOC). Revision history references Parts 1–5 (`Eectch98-Part1.pdf` … `Part5.pdf`) and a FrameMaker merge (rev 3, 1998).  
   - **Need:** Full body (hardware pinouts tables 3–16, opcode maps, A9L table dumps).  
   - **Attempts:** auto-diagnostics.info PDF; OpenEEC Useful-Docs `eectch98.pdf` (Git LFS); local copies still 10 pp.  
   - **Next:** Archive.org / wayback on `eelink` / Cloud personal pages; contact OpenEEC maintainers for LFS-complete blob; Scribd `EECTCH98` (paywalled).

2. **Ford EEC-IV Software Manual / Custom IC Architecture**  
   - Listed in OpenEEC Useful-Docs; some workspace paths are LFS stubs.  
   - **Next:** Pull with `git lfs` from OpenEEC; classify which docs are genuine FoMoCo vs third-party scans.

3. **SAE 820900** (Hagen & Wilkie)  
   - Cited as primary design-goal paper for EEC-IV.  
   - **Status:** Not obtained this pass. Purchase/library access required.

---

## Tooling and licensing

4. **Binary Editor current free strategy list**  
   - Moates matrix last updated **2018-01-03** for free BE strategies; eecanalyzer.net is authoritative but dynamic.  
   - **Next:** Install BE trial and inventory `DEF\` folders post-update; capture screenshots/checksums for corpus.

5. **`.cry` encrypted strategy format**  
   - BE uses Excel for free defs and `.cry` for licensed author defs (Derek Fenwick ~$25/strategy; Core Tuning higher).  
   - **UNKNOWN:** Cryptography details, machine-code binding, whether offline research can parse `.cry` without license (likely intentionally not).  
   - **Emulator relevance:** Low for free GUFB path; high if targeting obscure strategies only sold as `.cry`.

6. **EEC Editor maintenance status**  
   - Moates: “not currently (2021) very actively developed” but has unique strategy coverage.  
   - **Next:** Confirm download still works (`setup_eec_editor.zip`); DEF/DLM format reverse documentation.

7. **TwEECer vs QH strategy-lock**  
   - **FACT (community + Moates-aligned guides):** TwEECer requires tune strategy to match host EEC strategy; cannot run GUFB on GUF1 host.  
   - **Q:** Does QH impose the same restriction for pure emulation, or only for patch-code datalogging?  
   - **Emulator note:** Host ROM strategy code vs substituted calibration image interaction is critical for J3 PROM-disable modeling.

8. **TunerPro ADX + QH patch model**  
   - Documented that QH datalogging needs definition with patch code for internal RAM shadow.  
   - **UNKNOWN:** Full ADX schema for Ford QH; differences BE vs TunerPro patch injection.  
   - **Next:** Obtain Moates TPRT QH package; reverse ADX XML.

---

## Disassembly

9. **SAD vs SAD806x feature parity**  
   - SAD (tvrfan C++) v4.13 “stable”; SAD806x is separate C# GUI with SQLite, XDF/XLS export (`SADXdf.cs`, `SADXls.cs`).  
   - **UNKNOWN:** Whether SAD806x embeds/forks SAD engine or reimplements; accuracy on multi-bank 8065; recommended default for this project.  
   - **Next:** Run both on same A9L-class bin; compare listings.

10. **Ghidra-EEC-806x maturity**  
    - Small commit history; acknowledgements cite SAD and EFI Dyno Tuning.  
    - **UNKNOWN:** Instruction coverage vs MCS-96; bank switching; interrupt vector naming; decompiler quality.  
    - **Next:** Build SLEIGH against SAD output for GUFB; document mismatches.

11. **Bill Lawrence (BL) disassembler**  
    - Discussed on eectuning.org (2015+); dirfile-driven; less public packaging than SAD.  
    - **UNKNOWN:** Current public download location; license; whether still superior for any opcode classes.

12. **Historical Andrew March “Sucka” / Ender11 updates**  
    - OpenEEC EECSucka-Archive preserves pages; Ender11 newer version linked on eectuning.  
    - **Next:** Inventory what binary analysis utilities remain usable.

---

## Protocols and diagnostics

13. **DCL command completeness**  
    - babroval map is experimental (“found experimentally”); doncreat0r adds fuller CART cmd set (A–R) + PID/DMR maps.  
    - **Partial:** Wire tokens + default PIDs documented in `../06-diagnostics/` §14.  
    - **Still UNKNOWN:** Coverage vs Ford dealer tools (STAR, NGS, FCOM/CART full feature set); pins 18/19 claim. **Answered 2026-11-20/21:** which public catch codes carry DCL ([`../06-diagnostics/dcl-research/dcl-by-strategy.md`](../06-diagnostics/dcl-research/dcl-by-strategy.md)); the 17-entry ROM command table and every command of X1L and ZA0 ([`../06-diagnostics/dcl-research/resolved/commands.md`](../06-diagnostics/dcl-research/resolved/commands.md)).  
    - **Note:** Many EEC-IV lack DCL (mono injection, distributor-only, diesels).

14. **STI/STO vs DCL vs QH RAM shadow**  
    - Three distinct diagnostic paths; emulator may need all for fidelity testing.  
    - **Partial:** STI/STO deep notes + DCL RE notes now cross-linked in `../06-diagnostics/`. QH path still separate (hardware-tools).

---

## Strategy books and IP

15. **Legal status of strategy books in research corpus**  
    - GUFB book marked Copyright 1989 FoMoCo “RECORD COPY”.  
    - **Open:** Archival research use vs redistribution; keep private copies under `10-sources` with provenance notes; do not republish wholesale.

16. **Strategy document ↔ binary version alignment**  
    - GUFB book dated Dec 1987 / copyright 1989; production A9L bins span late 80s–93.  
    - **UNKNOWN:** Exact revision match between book and common public A9L.BIN; scalar address drift across catch codes of same strategy.

---

## Emulator-specific

17. **Public full-system 8061/8065 software emulators**  
    - No mature open emulator found that boots EEC-IV ROMs end-to-end. Since then: mercury64's Java 8061 PocketSim ([README.md](./README.md), Added 2026-11-18) is public prior art, and this repo's own emulator (`../../emulator/`) runs A9L with KOEO/KOER self-test and STO decode.  
    - Partial ideas: BBB PRU ROM substitute (hardware), QH as hardware emulator of external ROM, not CPU.  
    - **Confirm:** Search academic / MAME / custom cores again before inventing from scratch.

18. **Cycle timing sources**  
    - Community tools are **not** cycle-accurate emulators; MCS-96 literature gives baseline.  
    - **UNKNOWN:** Documented 8061 vs 8096 timing deltas for every opcode (Cloud Table 9 hints differences).  
    - **Next:** Own microbenchmarks on hardware if obtainable; or silicon errata.

19. **Bank sizes exceptions**  
    - BE rule of thumb: 56K single-bank 86–95; 88/112K dual 96–98; 216/224K four-bank 99+.  
    - **Need:** Exception list for early multi-chip, marine, European modules.

20. **EFI Dyno Tuning / Decipha XDF corpus**  
    - Moates points heavy EEC-V XDF work to Michael Ponthieux / efidynotuning.com (fetch failed this pass).  
    - **Next:** Manual archive of public free XDFs for strategies of interest.

---

## Conflicting claims to resolve

| Topic | Claim A | Claim B | Lean |
|-------|---------|---------|------|
| Free BE strategy count | Moates 2018 list (~20 free) | “Download BE and update” is only truth | **B** more credible for current state |
| eectch98 length | Search snippets “79 pages” | Local PDF 10 pages | Multi-part original; local incomplete |
| 8065 in EEC-IV | Some posts mix IV/V | Cloud questions 8065 quote as maybe EEC-V | Treat 8065 multi-bank as late IV / V; verify per box |
| TunerPro donation | Free / $30–$39 RT | Marketing varies by year | Check live download page |
