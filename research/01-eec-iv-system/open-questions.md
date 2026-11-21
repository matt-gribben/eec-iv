# EEC-IV Architecture — Open Questions

**Last updated:** 2026-11-21  
**Purpose:** Track unknowns, conflicts, and next verification steps for system architecture research (emulator + diagnostics relevance).

---

## Priority 1 — Blocks accurate emulation

### Q1. Master I/O timer tick vs state time at given crystal — RESOLVED

**RESOLVED 2026-08-03** from Ford Architecture §5-3.6:

- Machine state = crystal ÷ 3.
- Master I/O timer increments every **12 machine states** (= 36 / f_xtal).
- @15 MHz: state = 200 ns, timer tick = **2.4 µs** (matches Cloud).
- @18 MHz: timer tick = **2.0 µs**.
- HSO CAM full scan = 12 states = **one timer tick** (not a separate period).

Commercial 8096 Timer1 (often +1 / 8 states) must **not** be used for 8061.

**Emulator impact:** All injection/spark edge timing scales with 12-state timer tick.

### Q2. HSO CAM depth and scan timing (8061 vs 8096) — RESOLVED for 8061

**RESOLVED 2026-08-03** from Ford Architecture Hardware Reference §5-3.8:

- 8061: **12 × 24-bit** CAM + 24-bit hold; one slot compared per machine state; full scan **12 states** = one master I/O timer tick.
- 8096 commercial: **8** CAM entries (AP-248) — do not copy depths into 8061 emulator.
- Bit-level command encode, fill/overflow, match batching, latency: `../02-processors/8061/tables.md` §7.

**Still open:** per-strategy HSO channel→injector maps; firmware slot-pressure workarounds under RE.

### Q3. HSI FIFO depth and sticky overflow behavior

Architecture: **11 × 24-bit** FIFO (depth confirmed). Overflow bit behavior when CPU is late?

**Status:** Depth FACT; sticky/late-CPU behavior still partial.  
**Next:** Directed tests under PIP burst / noise; Architecture HSI chapter.  
**Update 2026-11-21:** 11 FIFO entries plus the holding register = 12 events, further loads ignored; IOS bit 1 set at ≥ 8 items, clear at ≤ 7 (FACT, HWREF; [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.3). Still open: two edges less than 16 states apart (io-timing §12.1).

### Q4. Instruction cycle counts for 8061 (not 8096)

Cloud gives only a few µs examples at 15 MHz. No full cycle table in public notes.

**Status:** **UNKNOWN** complete table.  
**Next:** Measure with PAUSE/debug or bus activity on known opcode streams; compare Toshiba vs Intel vs Motorola.  
**Update 2026-11-21:** the Software Manual ch. 3 gives per-instruction states with internal/external operand, stack and taken-branch terms; the io-timing profiler recounts runs with them (FACT: the emulator runs code 15-19 % fast against the timer, D2). Whether silicon matches the SM table is still open (bench). [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §8.0, §9.2, §12.1.

### Q5. M-Bus electrical protocol timing (setup/hold, DI/IT/ST phases)

Required for J3 memory emulation / PRU slave.

**Status (2026-08-03): Primary protocol + AC tables extracted** from Ford Architecture Manual Appendix A → [`../02-processors/8061/technical-notes.md` §5](../02-processors/8061/technical-notes.md) and [`tables.md` §17](../02-processors/8061/tables.md). Mode matrix (DI×IT), SPC/DAR sequences, post-branch wait state, PAUSE/RESET ownership, and 12–20 MHz timing parameters documented.

**Still open:** Bench logic-analyzer confirmation on live J3; Appendix E banked-expansion waveforms if needed for 8065 modules.  
**Next:** Capture J3 during reset/branch/data R/W; optional PRU timing margin check at 15 MHz.

### Q6. 8065 bank model (ROMBANK, BANK0–3, register banks)

- How many program banks visible?  
- Interaction of `ROMBANK` vs `BANKn`?  
- Register file banking vs program banking?  
- Wikipedia “bank #8 at reset” note vs Cloud.

**Status (2026-08-03):** Ford **Table 6-6** (internal RAM bank truth) + **Table 6-20** (40 IRQ vectors `n2010`–`n205F`) + external bank/ROMBANK rules transcribed in [`../02-processors/8065/tables.md`](../02-processors/8065/tables.md) §5a–5c. Program bank #8 at reset confirmed (PSW `6000`). `BANKn` = on-chip RAM only; `ROMBANK` = external program/data bank prefix.  
**Still open:** Full Table 6-16 per-instruction grid; production multi-bank BIN validation; Step D errata.

---

## Priority 2 — Memory map accuracy

### Q7. KAM size: 128 bytes vs 512-byte map window

**Status (2026-08-03):** **LEAN RESOLVED** at architecture layer — detail in [`../04-memory-map/kam-and-adaptive.md`](../04-memory-map/kam-and-adaptive.md) §3.

| Layer | Size | Source |
|-------|-----:|--------|
| First-gen physical KAM chip (**6303**) | **128 B** | Architecture Manual Ch.13; Cloud prose; ES-N7700010 |
| Address window for 6303 / map label | **512 B** (`0A00–0BFF`) | Architecture Table 13-1 (4 slots); Cloud map |
| Second-gen KAPWR RAM (**81C61** family) | **2 KiB** | Architecture §2-4.2 / Ch.12–14 |
| GUFB software QA cells | `0B80` / `0BC9` / `0BF6` | GUFB Ch.22 |

**Still open:** Board probe for mask option + retained range on specific A9L vs truck PCM.  
**Update 2026-11-21:** the A9L image's KAM is 0x0700-0x07FF and its adaptive fuel cells start at 0x0704 (bank 1) and 0x075A (bank 2) (FACT, listing and runs; GUFB ledger `table.adaptive_cells`, [`../05-hardware-io/a9l-definition/trace-2.md`](../05-hardware-io/a9l-definition/trace-2.md) B12).  
**Emulator:** Parameterize KAM base+size per profile (do not hardcode 128 or 512 alone).

### Q8. External RAM base addresses per module family

Cloud map marks external RAM / future use with uncertainty.

**Next:** Per-strategy memory map from Binary Editor defs + bus traces.

### Q9. What is “KE-memory”?

User topic list includes **KE-memory** alongside ROM/EPROM/EEPROM.

**Search attempts (2026-08-03):**  
- `"KE memory" OR "KE-memory" OR "KE RAM" Ford EEC OR 8061` — no distinct device found.  
- Possibly non-English abbreviation for keep-alive, or confusion with Bosch KE-Jetronic, or OCR error.

**Status:** **UNKNOWN** as formal term.  
**Working assumption:** Treat as **KAM/KAPWR domain** until primary doc found.  
**Next:** Check Ford software manual / German service docs / eectuning lexicon.

### Q10. On-board EEPROM presence

Is there SPI/I²C EEPROM for config on any EEC-IV board, or only mask/OTP/Flash program store + KAM?

**Status:** **UNKNOWN** generally; flash/OTP for program on later units is documented at high level.

---

## Priority 3 — Power stages & LOS

### Q11. Canonical injector driver schematic per generation

Through-hole vs SMT; batch vs SEFI; peak-and-hold vs saturated.

**Next:** Collect schematics from open RE (ford-trucks, etc.) into [`../05-hardware-io/`](../05-hardware-io/).

### Q12. LOS RC timeouts and exact IC identities

Cloud LOS path is **one module family**. Other boards may differ.

**Next:** Identify LOS circuitry on A9L vs EEC-V boards.  
**Update 2026-11-21:** 1987-96 OCP boards use a 14538/74001MC monostable and a 54157/74HC157 output multiplexer, retriggered by LSO6; DUCE boards use the 81C65 HLOS (FACT; [`../05-hardware-io/boards/eec-iv/README.md`](../05-hardware-io/boards/eec-iv/README.md), [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.8, §2.10).

### Q13. Watchdog register write value / period requirements

What values/software patterns kick WDT? Minimum kick rate vs crystal?

**Status:** Incomplete.  
**Next:** Trace GUFB kick sites in disassembly.  
**Update 2026-11-21:** traced. 8061 period 46,080-49,152 states (FACT, HWREF); A9L kicks with `incb R5` at 0x2701 in the 1 ms ISR, and the kick sites of six other strategies are listed (FACT, listings and runs). Still open: whether a read of 0x05 services it (CONFLICT C26). [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.8, §8.1.

---

## Priority 4 — Vehicle systems

### Q14. PIP frequency documentation inconsistency

Cloud: “45–55 Hz @ 1000 RPM for 4, 6 and 8 cylinder.”  
Physical expectation: PIP rate scales with cylinder count (e.g. V8 ≈ 66.7 rising edges/s at 1000 RPM if one pulse per cylinder event).

**Status:** Suspect oversimplified or wrong in source.  
**Next:** Measure PIP on 4/6/8 vehicles.

### Q15. CCD TFI vs push-start TFI system differences

Affects dwell control and SPOUT relationship.

**Next:** Service manuals comparison table in diagnostics/hardware-io notes.

### Q16. DUCE / DARC companion chips — which model years?

Cloud questions whether descriptions are EEC-V.  
**Next:** Board photos + IC markings catalog.  
**Update 2026-11-21:** the DUCE is on the 81C65, used by 1994-95 EEC-IV strategies (ROM-inferred) as well as EEC-V ([`../05-hardware-io/boards/eec-iv/README.md`](../05-hardware-io/boards/eec-iv/README.md), [`custom-ics.md`](../05-hardware-io/boards/eec-iv/custom-ics.md)). DARC is not settled.

### Q17. DCL protocol completeness

Streaming data link on early 90s EEC-IV: framing, rate, parameter IDs.

**Status 2026-08-03:** Local PDF + open tools mined into [`../06-diagnostics/technical-notes.md`](../06-diagnostics/technical-notes.md) §14 and tables §13–16. Remaining: OEM ICD, per–catch-code DCL presence, US pin confirmation vs babroval 18/19.

**Status 2026-11-20:** per-catch-code DCL presence is answered for the public corpus (FACT: 63 of 113 EEC-IV images by the scan rule, 64 counting P3M; 57 switched on; A9L none), and the framing, parity rule, baud rates and command set are now confirmed from Ford's HWREF chapter 16 and the strategies' own code. See [`../06-diagnostics/dcl-research/`](../06-diagnostics/dcl-research/README.md) and [`../06-diagnostics/tables.md`](../06-diagnostics/tables.md) §17. Remaining: OEM ICD, US pin confirmation vs babroval 18/19, PID names, BOA and Mondeo (no images), and a hardware check of the INT wiring and CCR byte lane (INFERENCE).

**Status 2026-11-21:** DCL part 2 (merge `28cc065`): for X1L and ZA0 all four rates, KOEO, KOER, code reads, the 17 commands, the error word and the PIDs are traced and run (FACT; names INFERENCE where the PID notes say so). See [`../../emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md) §3 and [`../06-diagnostics/dcl-research/resolved/`](../06-diagnostics/dcl-research/resolved/README.md). Remaining: OEM ICD, US pin confirmation, BOA and Mondeo (no images), and the hardware checks above.

---

## Priority 5 — Sources to obtain

| Item | Priority | Notes |
|------|----------|-------|
| SAE **820900** full PDF | P1 | Design intent; **still missing** after 2026-08-03 pass (abstract only) |
| Ford **EEC Software Manual** (community-circulated) | P1 | Strategy architecture |
| **Custom IC Architecture** doc | P2 | DUCE/DARC/HSI external |
| Genuine **8061** electrical timing from Ford/Intel | P1 | If ever leaked |
| Scope captures: PIP/SPOUT/HSO injector | P1 | Ground truth |

### SAE 820900 acquisition log (2026-08-03)

**Status:** **UNKNOWN** full text — not free online; not local under `10-sources/`.

**Confirmed free material:**

| Artifact | Result |
|----------|--------|
| SAE Mobilus paper page | Abstract + authors + DOI + event metadata (see [sources.md](./sources.md) S3) |
| DOI `10.4271/820900` | Resolves to Mobilus paywall page |
| `prodCd=820900` gsdownload / legacy.sae.org | Login/purchase flow |
| Tom Cloud eectch98 / eectec10 | Bibliographic pointer only; 1997 note admits no copy |

**Queries / surfaces tried (no free full PDF):**

1. `SAE 820900 EEC-IV Hagen Wilkie full text OR pdf`
2. `"EEC-IV Tomorrow's Electronic Engine Controls Today" Hagen`
3. `site:sae.org 820900 Hagen Wilkie`
4. `820900 Hagen Wilkie "Electronic Engine Controls" abstract OR DOI`
5. `"Hagen" "Wilkie" EEC-IV 1982 filetype:pdf`
6. `site:archive.org SAE 820900 OR "Tomorrow's Electronic Engine Controls"`
7. `"10.4271/820900"` / ResearchGate / Semantic Scholar / ScholarGPS (citation/metadata only)
8. J-GLOBAL record (service unavailable at fetch time)
9. Secondary cites in theses/papers (biblio only; one unconfirmed **pp. 59–69** proceedings range)

**Legal acquisition paths remaining:**

- Purchase/download via [SAE Mobilus](https://saemobilus.sae.org/papers/eec-iv-tomorrows-electronic-engine-controls-today-820900) or institutional SAE subscription.
- University library: search DOI `10.4271/820900` or congress proceedings *International Congress on Transportation Electronics* (1982, Dearborn); possible bound page range **59–69** (unverified secondary cite).
- Interlibrary loan / SAE member download.

**After acquisition:** place PDF under `10-sources/` (or `10-sources/pdfs/`), update SOURCE-CATALOG + bibliography, re-read Cloud design-goal list against body, refresh `technical-notes.md` §2.2.1, and check whether timer/HSI claims appear (Q1).

---

## Priority 6 — Terminology / corpus hygiene

### Q18. EEC-IV vs EEC-V labeling of 8065 modules

Sales/service labels may not match CPU. Define corpus rule: **classify by CPUID/bank model/strategy**, not only plastic stamp.

### Q19. Strategy name authority list

Maintain canonical strategy → catch codes → processor map under [`../09-calibrations/`](../09-calibrations/).

---

## Resolved-enough (document, don’t re-litigate)

| Topic | Resolution |
|-------|------------|
| 8061 vs 8096 identity | Different bus & peripherals; shared ISA spirit only |
| Strategy vs calibration | Algorithms vs data; GUFB vs A9L standard example |
| J3 purpose | M-Bus + /EPROMDIS external image |
| KAPWR role | Battery-backed KAM domain |
| Closed-loop vs piggyback | J3 cal replace OK; sensor spoof fights adaptive |

---

## Suggested next research sprints

1. **Timer truth:** scope XTAL, /ST, timer SFR on A9L → fix Q1.  
2. **Obtain SAE 820900** → update technical-notes design-goals section.  
3. **KAM probe matrix** across 3 modules → fix Q7.  
4. **8065 bank note** in `02-processors/8065` → fix Q6.  
5. **Mine DCL PDF** into diagnostics folder → Q17. **Done 2026-08-03** (remaining: catch-code presence, OEM ICD). **Catch-code presence done 2026-11-20** for the public corpus ([`../06-diagnostics/dcl-research/`](../06-diagnostics/dcl-research/README.md)); OEM ICD still missing.
