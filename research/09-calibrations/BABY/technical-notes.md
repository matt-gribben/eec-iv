# BABY — Technical Notes

**Catch code:** BABY  
**Access date for web sources:** 2026-08-03  
**Labeling:** **FACT** | **INFERENCE** | **UNKNOWN** | **CONFLICT**

> **Update 2026-11-30: the image is held.** The owner supplied it: [`../7af4e252/roms/BABY.bin`](../7af4e252/roms/BABY.bin), with the traced ledger [`../7af4e252/ledger.toml`](../7af4e252/ledger.toml) and the research note [`../../05-hardware-io/boa-definition/`](../../05-hardware-io/boa-definition/). Where this page (written before any dump) and the trace disagree, the trace and the ledger stand.

---

## 1. Identity

| Field | Value | Confidence |
|-------|-------|------------|
| Catch code | **BABY** | **FACT** |
| OE / engineering part | **91GB-12A650-AC** | **FACT** |
| Hardware / module type | Ford EEC-IV **EMA-100** | **FACT** |
| Reman / ATP ref | XEF1GBAC | **FACT** |
| Strategy (Ford internal) | BOA Cosworth family; likely **GTAS4/GTAS6** class | **INFERENCE** (peer of 1GAA GTAS4) |
| Processor class | **8061** EEC-IV | **INFERENCE** |
| ROM dump (this repo) | **None** | **FACT** |

**Naming:** Ford “catch codes” are often four-character pronounceable strings (A9L, BABY, EXIT, ANTI). **BABY is a real EEC sticker code**, not a nickname for a small ECU.

---

## 2. Vehicle application

### FACT

- **Vehicle / engine:** Ford Scorpio Cosworth **24V 2.9 litre** (**BOA**), **91–93**, European market.
- Reman lists: same year/engine band as 1GAA and 1GAB.
- Retro Rides: BABY on **L-reg** (UK ~1993) Granada/Scorpio Cosworth; 1GAA on earlier **K-reg** (~1991–92).
- **No PATS** on the BABY unit in that wiring report.
- **EDIS-6** ignition interface (PIP/SAW) discussed in same BOA wiring thread.

### FACT (hardware vs software)

- Field report: **no physical difference** early vs late BOA ECUs; **1GAA and BABY interchangeable** once wiring is correct.

### INFERENCE

- BABY is a **later software/calibration revision** (AC) of the same EMA-100 BOA product line (AA=1GAA, AB=1GAB, AC=BABY).
- Stock calibration still economy/AT-biased like other BOA boxes unless retuned.

### UNKNOWN

- Exact table/scalar deltas from 1GAA/1GAB.
- Whether BABY alone matches any public Binary Editor def (Facebook 2024 claim: sailorbob defs for BOA **BABY** — not independently verified here; no download URL).

---

## 3. Strategy base

| Claim | Status |
|-------|--------|
| 1GAA = **GTAS4** | **FACT** (sailorbob) — sibling |
| BABY = GTAS4 | **INFERENCE** / **UNKNOWN** (no explicit quote found) |
| BABY = GTAS6 | **UNKNOWN** |
| Compatible with GUFB/A9L defs | **FACT:** no — European Cosworth, not Mustang |

Treat strategy name as **UNKNOWN** until a dump’s internal identifiers or a trusted def file is obtained.

---

## 4. Common confusions

| Confused with | Reality |
|---------------|---------|
| **BOB** Cosworth ECU (EXIT, later EEC-V) | Different engine generation (bug-eye Scorpio, higher power, different loom/PATS) |
| **AMOK** EEC-V 2.9 24V | Later PCM; not 91–93 EEC-IV BABY |
| Escort Cosworth **ANTI/CARD** | GHAJ0 turbo I4 — unrelated to V6 BOA BABY |
| Colloquial “baby” engine | Unrelated |

---

## 5. ROM image / dump

| Item | Status |
|------|--------|
| Public direct download URL | **None found** (reconfirmed 2026-08-03 dump hunt) |
| Acquisition | J3 dump from module stickered **BABY** / 91GB-12A650-AC |
| Private community bins | **UNKNOWN** public hosting; sailorbob **def** for BABY claimed (Facebook 2024) without file URL |
| Hardware availability | **FACT:** BABY modules still discussed as fitted/spare on EU forums (Retro Rides, ford-board.de) |
| size_bytes / sha256 | **N/A** |

Do **not** use Escort Cosworth **ANTI.bin / GHAJ0** as a stand-in (different strategy and engine).

Emulator load: [`../rom-format.md`](../rom-format.md), [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md).

---

## 6. Diagnostics / emulator relevance

- Same EEC-IV self-test architecture as other 60-pin modules ([`../../06-diagnostics/`](../../06-diagnostics/)).
- Priority emulator work can proceed on **any** obtained BOA bin (1GAA/1GAB/BABY) for ISA + timer validation; cal-table differences matter for plant matching, not core fetch/decode.
- Cross-check instruction decode against [`../../03-instruction-set/`](../../03-instruction-set/) and memory layout against [`../../04-memory-map/`](../../04-memory-map/).

---

## 7. Open questions

1. Obtain BABY.bin + sha256.
2. Diff vs 1GAA/1GAB (strategy code identity + cal region).
3. Verify sailorbob BABY def existence and checksum/config sheet (PCMType size).
4. Confirm air metering and injector model from hardware.

---

## 8. Cross-links

- [`./sources.md`](./sources.md)
- [`../comparison.md`](../comparison.md)
- [`../1GAA/technical-notes.md`](../1GAA/technical-notes.md)
- [`../../08-emulator-notes/`](../../08-emulator-notes/)
