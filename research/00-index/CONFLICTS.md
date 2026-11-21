# Conflicts Log

**Last updated:** 2026-11-21  
Detailed register of **conflicting claims** found across the research corpus. Summary table also lives in [`CROSS-REFERENCE.md`](./CROSS-REFERENCE.md) §5.

Labels: **OPEN** · **LEAN** (prefer one side, not closed) · **RESOLVED** (for emulator purposes)

---

## CF-KAM — Keep-Alive Memory size

| | |
|--|--|
| **Claim A** | Cloud diagnostics prose: physical KAM chip is **128 bytes**. |
| **Claim B** | Cloud memory-map figure: **KAM (512)** at ~`0A00–0BFF`. |
| **Claim C** (added) | Architecture Manual: 2nd-gen **81C61** family = **2 KiB** keep-alive-capable RAM. |
| **Sources** | EC98 text vs EC98 map; Ford *EEC-IV Custom ICs Architecture / Hardware Reference* Ch.2 / Ch.13 (6303, 81C61); GUFB Ch.22; restated in `01-eec-iv-system/`, `04-memory-map/`, `06-diagnostics/`. |
| **Status** | **LEAN → RESOLVED for emulator layering** (2026-08-03). Device size ≠ map window ≠ full chip. |
| **Resolution** | **128 B** = first-gen **6303** dedicated KAM (ES-N7700010). **512 B** = address window `0A00–0BFF` (four hardwire 128 B slots; up to four 6303s). **2 KiB** = second-gen KAPWR RAM-I/O (A9L-class). GUFB QA at `0B80/0BC9/0BF6`; dual LTMTB alone ≥172 B → A9L needs 2nd-gen device. |
| **Working model** | Emulator: **parameterize** KAPWR base+size per module profile. GUFB/A9L default: high window through `0BFF` + 2K physical image. |
| **Still open** | Board-level mask option A/B/C on specific A9L vs truck PCM; absolute LTMTB cell base in A9L dump. Detail: `04-memory-map/kam-and-adaptive.md` §3. |

---

## CF-TIMER — Master I/O timer tick vs state time

| | |
|--|--|
| **Claim A** | Cloud HSI/HSO: timer “clocked every **2.4 µs**” at **15 MHz** crystal; also state time = crystal÷3. |
| **Claim B (wrong wording, common)** | “Timer increments every **36 state times**” — confuses **crystal periods** with machine states. |
| **Claim C (Architecture §5-3.6)** | Timer clocked once every **12 machine states** (= **36 / f_xtal** crystal periods). At 15 MHz: state=200 ns, tick=**2.4 µs**. |
| **Sources** | Architecture Manual §5-3.6; `02-processors/8061/technical-notes.md` §4.2; Cloud eectch98. |
| **Status** | **RESOLVED 2026-08-03:** **+1 timer count per 12 machine states**. Cloud’s 2.4 µs is the **timer tick**, not the state time. HSO CAM scans one slot per state → full scan 12 states = one timer tick. |
| **Still open** | None for the tick: the 8065 master timer counts once per **32** states (96/f_xtal), 24 bits; the alternate timer per 32 states or per HSI2 edge (HWREF 6-5.9.4-5; [`05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.1). |

---

## CF-RAM — “256 bytes of internal RAM”

| | |
|--|--|
| **Claim A** | Marketing / Cloud: 256 bytes internal RAM. |
| **Claim B** | Wikipedia: 240-byte file `0010–00FF`. Ford: zero + SFRs + SP + **238** general registers `0012–00FF`. |
| **Sources** | `02-processors/8061/open-questions.md` §11; StackExchange discussion. |
| **Status** | **RESOLVED** for emulator: implement full `00xx` page with SFR side effects; not a separate 256 B SRAM pool. |

---

## CF-MUL — Unsigned multiply/divide presence on 8061

| | |
|--|--|
| **Claim A** | Older Cloud summary: MULU/DIVU “not in 8061”. |
| **Claim B** | Ford pocket guide: unsigned `ML*`/`DIV*` base opcodes; signed via `SIGND`/`FE` prefix. |
| **Sources** | `02-processors/8061/open-questions.md` §10; `03-instruction-set/`. |
| **Status** | **RESOLVED** — **prefer Ford**. |

---

## CF-BANK — Bank opcodes on which CPU

| | |
|--|--|
| **Claim A** | Some early Cloud wording associates bank ops with 8061/8063. |
| **Claim B** | Later Cloud + Ford: `BANK0–3` / `ROMBANK` are **8065** (8063 documented, not production). |
| **Sources** | `01-eec-iv-system/tables.md` opcode snapshot; `02-processors/8065/`; `08-emulator-notes/open-questions.md`. |
| **Status** | **RESOLVED** — **8065 only**. |

---

## CF-FF — Opcode `FF`

| | |
|--|--|
| **Claim A** | 8096: `FF` = software **RST**. |
| **Claim B** | 8061/8065: `FF` = **NOP**. |
| **Sources** | Cloud Tables 9–10; Ford maps; `02-processors/8096/8096-vs-8061-delta.md`. |
| **Status** | **RESOLVED** for EEC emu — implement **NOP**. |

---

## CF-RETI-I — Does 8061 RETI set PSW.I?

| | |
|--|--|
| **Claim A** | Architecture Hardware Reference Table 5-3 (8061 PSW): names RETI “Return and Enable Interrupt” and claims execution **sets** I. |
| **Claim B** | Software Manual RETI/RETEI page + pocket C9: 8061 RETI only restores **I/O Status b4/b5** and pops PC; **does not** set I. Overview: 8065 RETEI re-enables I, **8061 does not**. |
| **Sources** | `03-instruction-set/interrupt-vector.md` §2.4; `technical-notes.md` §6; pocket C9; Software Manual p.3-122/3-123; Architecture §5-3.11 vs Table 5-3. |
| **Status** | **RESOLVED 2026-08-03** — prefer **Claim B** (operation formulas + 8065 contrast). Table 5-3 misapplies the RETEI name to 8061. |
| **Working model** | 8061: `RETI` → PC pop + I/O Status only. 8065: `RETEI` → PC pop + **I←1**. Hardware entry pushes **PC only**; software `PUSHP`/`POPP` for PSW. |
| **Still open** | None for A9L: every A9L ISR ends `pushp … di; popp; reti` with no `EI` (e.g. 273d, 2751), and vectoring does not clear I ([`08-emulator-notes/implementation-findings.md`](../08-emulator-notes/implementation-findings.md) F1). |

---

## CF-CLK65 — 8065 maximum clock

| | |
|--|--|
| **Claim A** | Ford Table 1-2: **20 MHz** max. |
| **Claim B** | eectuning EEC-V practice: strategies/modules often cited at **24 MHz**. |
| **Sources** | `02-processors/8065/open-questions.md` C1; [`05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) C21. |
| **Status** | **Mostly resolved** ([io-timing.md](../05-hardware-io/io-timing.md) §1.3.1, C21). Ford's 20 MHz limit is FACT. From the ROMs: P3M and CCAQA are 18 MHz (FACT, two features: tick 187-188 ticks of 5.33 µs, and 256 × 187,500 ticks per second); CDAN4, CDAN6, CQAB1 18 MHz (INFERENCE, strong); RZASA and NGIC9 15-20 MHz (INFERENCE, from their DUCE), value not yet settled. No image on disk is shown to need 24 MHz. |
| **Working model** | Configurable crystal/state time; do not hard-code 15 MHz 8061 defaults for 8065 bins. |

---

## CF-ADC65 — 8065 A/D conversion time

| | |
|--|--|
| **Claim A** | Feature table cell **8.7 µs** @ 20 MHz. |
| **Claim B** | Software prose **26.1 µs minimum** sample-and-convert @ 20 MHz. |
| **Sources** | `02-processors/8065/technical-notes.md`; open-questions C2. |
| **Status** | **RESOLVED 2026-11-21:** 174 machine states (HWREF Table 6-8, Fig 6-31, PDF 240; pocket B3) = 26.1 µs at 20 MHz. The 8.7 µs cell is 174 crystal periods entered in the wrong unit ([`05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §5.1). |
| **8061 contrast** | Ford: **176 machine states** fixed (~35.2 µs @ 15 MHz) — not in conflict. |

---

## CF-PIP — PIP frequency @ 1000 RPM

| | |
|--|--|
| **Claim A** | Cloud: ~**45–55 Hz** at 1000 RPM for 4/6/8 cylinder class note. |
| **Claim B** | Geometry: 8-cyl 4-stroke with 4 PIP/rev → **~66.7 Hz** at 1000 RPM. |
| **Sources** | `01-eec-iv-system/open-questions.md` Q14; `05-hardware-io/open-questions.md`. |
| **Status** | **OPEN** — Cloud band may be approximate, filtered, or engine-class-specific. |
| **Next** | Scope PIP on known 4/6/8 vehicles. |

---

## CF-FUEL / CF-WOT — A9L fuel addresses in Cloud prose vs tables

| ID | Topic | Prefer | Status |
|----|-------|--------|--------|
| CF-FUEL | Base fuel table `76F0` vs `7BF0` | **`7BF0`** (decimal 31728) | **RESOLVED 2026-11-21** — CPU 0x9BF0 (Cloud + 0x2000), traced and run |
| CF-WOT | WOT fuel mult `7680` vs `7B80` | **`7B80`** | **RESOLVED 2026-11-21** — CPU 0x9B80, traced |
| Related | Accel enrich `01CB` vs `71CB` | **`71CB`** | **RESOLVED 2026-11-21** — CPU 0x91CB, traced and run (typo in prose) |

**Sources:** `04-memory-map/open-questions.md`, technical-notes A9L section; resolution: [`05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §7, `09-calibrations/GUFB/ledger.toml` (tables at 0x9BF0, 0x9B80, 0x91CB), [`05-hardware-io/a9l-definition/trace-2.md`](../05-hardware-io/a9l-definition/trace-2.md) B1, B2, B7.

---

## CF-CYL — Cylinder balance pass code

| | |
|--|--|
| **Claim A** | Ford service excerpt (FTE): pass code **90**. |
| **Claim B** | Standard Motor / popular guides: pass **99**. |
| **Sources** | `06-diagnostics/open-questions.md`, sources S1 vs S4. |
| **Status** | **LEAN** toward **90** (Ford-attributed). Verify on live SFI PCM. |

---

## CF-WARM — Continuous Memory erase warm-up count

| | |
|--|--|
| **Claim A** | **80** warm-up cycles common. |
| **Claim B** | **40** on some applications. |
| **Sources** | Ford service excerpts via diagnostics notes. |
| **Status** | **OPEN** — both true per app; strategy-specific scalar. |

---

## CF-1GAB — 1GAB engineering part letter

| | |
|--|--|
| **Claim A** | VM/ref lists **91GB-12A650-AB** for catch 1GAB. |
| **Claim B** | Some reman listings show OE **AA** with catch 1GAB. |
| **Sources** | `09-calibrations/1GAB/technical-notes.md`, `comparison.md`. |
| **Status** | **OPEN** — photograph physical sticker. |

---

## CF-DUAL — Dual 8065 in late EEC-IV

| | |
|--|--|
| **Claim A** | chipsetc.com: two 8065s in some 1994 EEC-IV. |
| **Claim B** | Unverified elsewhere; no PCB catalog in corpus. |
| **Sources** | `02-processors/8065/open-questions.md` C4; [`05-hardware-io/boards/eec-v/chipset.md`](../05-hardware-io/boards/eec-v/chipset.md), [`boards/eec-iv/families.md`](../05-hardware-io/boards/eec-iv/families.md) (no board photo shows two 8065s). |
| **Status** | **OPEN** — need board photos / markings. |

---

## CF-IRQ32 — Thirty-two of forty interrupts role

| | |
|--|--|
| **Claim A** | Wikipedia: 32 tied into HSI/HSO event system (generic). |
| **Claim B** | Ford prose: **32 assigned to HSO functions**. |
| **Sources** | `02-processors/8065/open-questions.md` C3. |
| **Status** | **LEAN** toward **Ford manual**. The full 40-entry table (HWREF Table 6-20) is transcribed in [`02-processors/8065/tables.md`](../02-processors/8065/tables.md) §5b. |

---

## CF-HSOCAM — HSO CAM depth 8 vs 12

| | |
|--|--|
| **Claim A** | Commercial 8096 literature: often **8** CAM entries. |
| **Claim B** | Cloud/Ford 8061 notes: **12** slots. |
| **Sources** | `01-eec-iv-system/` conflict table; 8096 delta sheet. |
| **Status** | **RESOLVED** for 8061 emu — use **12**; do not import 8096 depth. 8065 uses **30**. |

---

## CF-MAP — MAP voltage vs frequency

| | |
|--|--|
| **Claim A** | Generic “MAP is voltage” lore. |
| **Claim B** | Classic Ford EEC-IV MAP often **frequency** (~92–162 Hz class). |
| **Sources** | `05-hardware-io/open-questions.md` conflicting claims log. |
| **Status** | **LEAN** toward **frequency** for classic Ford MAP apps; still sensor-specific. |

---

## CF-TPS — Closed-throttle set voltage

| | |
|--|--|
| **Claim A** | Magazines: set TPS to **0.99 V**. |
| **Claim B** | Community/service: self-learn band ~**0.49–1.2 V**; not a single mandatory setpoint. |
| **Sources** | `05-hardware-io/open-questions.md`. |
| **Status** | **LEAN** toward **self-learn band**. |

---

## CF-DUCE — DUCE/DARC era

| | |
|--|--|
| **Claim A** | Cloud quotes companion DUCE/DARC as if EEC-IV. |
| **Claim B** | Cloud author questions EEC-V; late multi-chip boards. |
| **Sources** | `01-eec-iv-system/open-questions.md` Q16; `05-hardware-io/`. |
| **Status** | **OPEN** — family-dependent; verify IC markings. |

---

## CF-SEP — STO separator timing

| | |
|--|--|
| **Claim A** | Ford service: **6–9 s** separator class. |
| **Claim B** | Informal tech writeups: **10–15 s**. |
| **Sources** | `06-diagnostics/open-questions.md`; A9L: [`05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) C11. |
| **Status** | **LEAN** Ford 6–9 s. The strategy decides it. A9L: 18 cells (9.0 s) before the separator and 11 cells (5.5 s) after it (FACT, listing cell counts; times from the emulator). Other strategies: not traced yet. |

---

## CF-SIZE — “All EEC-IV are 56K”

| | |
|--|--|
| **Claim A** | Community shorthand “57K/56K program”. |
| **Claim B** | Documented multiple sizes (32/56/64 KiB class, multi-bank 112/256). |
| **Sources** | `04-memory-map/technical-notes.md`. |
| **Status** | **RESOLVED** — dump size is **module-specific**. |

---

## Process for new conflicts

1. Log here with **CF-** ID and link to originating `open-questions.md` or note section.  
2. Add one-line row to [`CROSS-REFERENCE.md`](./CROSS-REFERENCE.md) §5.  
3. Prefer primary Ford pocket guide / Architecture / Software Manual over Cloud when they disagree on silicon facts.  
4. Prefer multi-source Ford service transcription over single popular tip for diagnostics procedures.  
5. Do not “resolve” by invention — mark **LEAN** until measurement or primary table confirms.
