# Open questions — Intel 8065

Items that remain **UNKNOWN**, **CONFLICT**, or need primary-table transcription before an emulator can claim cycle accuracy.

---

## A. Conflicts between sources

| ID | Issue | Positions | Tentative resolution |
|----|-------|-----------|----------------------|
| C1 | Max clock | Ford Table 1-2: **20 MHz** max for 8065; eectuning EEC-V strategies often list **24 MHz** | Prefer configurable crystal; measure module XO; do not assume 15 MHz 8061 defaults. Each image's crystal is ROM-decidable (io-timing.md C21, §12.2). Update 2026-11-22: NGIC9 and NGICA2Z hold two time constants that assume a 4 µs tick, i.e. 24 MHz (INFERENCE, strong; [v2-groundwork/README.md](v2-groundwork/README.md) §d) |
| C2 | A/D conversion time | Table cell **8.7 µs** vs software prose **26.1 µs minimum** @ 20 MHz | **Resolved:** 174 machine states (Table 6-8, Fig 6-31, PDF 240, pocket B3); 8.7 µs = 174 crystal periods. [io-timing.md §5.1](../../05-hardware-io/io-timing.md#51-the-8065-87-µs-vs-261-µs-conflict-c20-resolved) |
| C3 | 32 of 40 IRQs: HSI vs HSO | Wikipedia says HSI/HSO event system; Ford prose assigns **32 to HSO functions** | Prefer Ford manual |
| C4 | Dual 8065 in late EEC-IV | chipsetc.com claims two 8065s in 1994 | **Unverified** — need PCB photos / part marks |
| C5 | “Speed tripled” (Wikipedia EEC-V) | Vague vs 15→20/24 MHz | Treat as marketing; the ROMs give 18 MHz for five 8065 strategies ([io-timing.md](../../05-hardware-io/io-timing.md) §1.3.1) |

---

## B. Missing transcriptions (data exists in local PDFs)

| ID | Needed artifact | Location in Ford manuals | Emulator impact | Status |
|----|-----------------|--------------------------|-----------------|--------|
| T1 | **Table 6-5** full SFR absolute addresses | Hardware §6-5.2 | Cannot correctly map all MMIO | **Partial** — key IRQ/bank addrs in [tables.md](tables.md) §5b; full dual-map table still needs clean row-by-row rekey (many R≠W aliases) |
| T2 | **Table 6-6** RAM bank select truth table | Hardware §6-5.3 | BANKn semantics | **DONE 2026-08-03** → [tables.md](tables.md) §5a |
| T3 | Full **40-entry interrupt vector map** | Hardware §6-5.15 Table 6-20 | IRQ routing | **DONE 2026-08-03** → [tables.md](tables.md) §5b |
| T4 | **Table 6-16** bank select bits per instruction | Hardware §6-5.13.3 | ROMBANK/data/code bank rules | Partial — group rules in §5c; per-mnemonic grid OCR garbled |
| T5 | HSI/HSO **latency** tables | Hardware §6-5.8 / §6-5.9 | Cycle-accurate I/O | Open |
| T6 | 8065 **68-lead pinout** complete | Hardware §6-4 | Hardware-in-loop only | Open |
| T7 | Electrical AC timing (MBus @ 20 MHz) | Hardware electrical characteristics | Bus-level emulators | Open |
| T8 | Instruction cycle tables for new ops | Software Manual instruction pages | ROMBANK/BANKn/RETEI timing | Partial — ROMBANK = +4 states (SWMAN) |
| T9 | A/D mode arbitration **Table 6-17** full | Hardware §6-5.14.3 | Dual conversion correctness | Open |
| T10 | 8063 vs 8065 **delta list** | Hardware Ch.6 notes | Rare cores | Open |

---

## C. Silicon / errata

| ID | Question | Evidence so far | Next step |
|----|----------|-----------------|-----------|
| E1 | Which modules use **Step D** 8065? | eectuning hypothesis: Step D fails odd-address **word direct** bank RAM access | Identify stepping marks on die/package; compare with strategy access patterns |
| E2 | Was odd-word mode **added** at Step D or **broken** at Step D? | Forum posts conflict in wording | Read Ford handbook “from Step D” note in pocket reference if recovered |
| E3 | Motorola vs Intel 8065 timing differences | 8061 Motorola “slip spec” lore exists | Scope MBus on both vendors if available |
| E4 | EPIC core relation to 8065 | Wikipedia name drop only | Search Ford EPIC docs |

---

## D. System integration

| ID | Question | Notes |
|----|----------|-------|
| S1 | Exact production **memory maps** for common EEC-V families (e.g. CRA*, CBA*, etc.) | Pilot map is template only |
| S2 | How often is **I/O expander mode** used in production PCMs? | Affects pin mux model priority. **Answered 2026-11-22 (FACT):** every traced EEC-V family enables expansion and uses the expander from boot or the first tick (CCAQA), and P3M writes LSSO A and reads LSSI D every tick; four families wait in the tick ISR on an expander loopback. See [v2-groundwork/README.md](v2-groundwork/README.md) §f (H1-H3) |
| S3 | DUCE register map complete? | Needed for PWM/HLOS strategies |
| S4 | DARC vs EBC naming | Community uses DARC; Ford manuals emphasize EBC/SCP on 81C66 |
| S5 | Single-bank 8065 module list | P3M + Australian units mentioned |
| S6 | Dual-processor modules: shared MBus? separate memories? | If dual 8065 claim true |
| S7 | J3 / service port bank-select signal wiring on EEC-V | Emulator pods |

---

## E. Emulator methodology

| ID | Question |
|----|----------|
| M1 | Best golden tests: which public multi-bank BIN has known good disassembly + documented vectors? **Answered 2026-11-22:** all eight public families now have traced vector tables, mask sites and handler addresses, with a per-family oracle: [v2-groundwork/README.md](v2-groundwork/README.md) §a, §f |
| M2 | Can SAD806x execution traces be used as differential oracle? |
| M3 | Minimum DUCE stub for KOEO self-test pass? |
| M4 | Does any open emulator already implement 8065 banking (private tools referenced on pcmhacking)? |

---

## F. Search attempts that failed / thin results

| Query theme | Result |
|-------------|--------|
| Public Intel datasheet “8065” | None (Ford-proprietary; not sold commercially) |
| eectuning full thread bodies | Often blocked/timeout from this environment; relied on search snippets + local manuals |
| SAE paper 820900 full text | Not free; cited for 8061-era goals only |
| Die photo annotations for Step D | Not found |

---

## Recommended next research actions (priority order)

1. ~~Manually transcribe Table 6-6~~ **done**. ~~Transcribe 40-vector Table 6-20~~ **done**.  
2. Finish **Table 6-5** dual-map (R≠W aliases, LSI/HSO state regs) into [tables.md](tables.md).  
3. Clean **Table 6-16** per-instruction bank-select grid (or derive from §6-5.13.2 prose rules).  
4. ~~Pick one well-known multi-bank EEC-V BIN; map reset bank, vector contents, first `BANKn`/`ROMBANK` uses.~~ **done 2026-11-22** for every public family → [v2-groundwork/](v2-groundwork/README.md).  
5. Resolve clock on one physical module (read crystal marking / scope).  
6. Build Step D errata test case if silicon available.  
7. Expand DUCE/EBC into `research/05-hardware-io/`.  
