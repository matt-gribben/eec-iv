# 1GAB — Technical Notes

**Catch code:** 1GAB  
**Access date for web sources:** 2026-08-03  
**Labeling:** **FACT** | **INFERENCE** | **UNKNOWN** | **CONFLICT**

---

## 1. Identity

| Field | Value | Confidence |
|-------|-------|------------|
| Catch code | **1GAB** | **FACT** |
| OE / engineering part | **91GB-12A650-AB** (VM/ref often listed as AB; some repair lists show OE AA with catch 1GAB) | **FACT** / slight **CONFLICT** on OE vs VM letter |
| Hardware / module type | Ford EEC-IV **EMA-100** | **FACT** |
| Reman / ATP ref | XEF1GBAB | **FACT** |
| Strategy (Ford internal) | Same family as 1GAA (**GTAS4** / **GTAS6** class) | **INFERENCE** from family; **UNKNOWN** exact strategy string in ROM |
| Processor class | **8061** EEC-IV | **INFERENCE** |
| ROM dump (this repo) | **None** | **FACT** |

### CONFLICT — part letter

- ATC list row for XEF1GBAB: OE **91GB-12A650-AA** with catch **1GAB**, VM **91GB-12A650-AB** 1GAB.
- xanthe list: catch **1GAB**, part **91GB-12A650-AB**.
- Car Electronics UK: OE AA / catch 1GAB and VM AB / catch 1GAB on same repair page.

**INFERENCE:** 1GAB is the **AB software/calibration revision** on the same 91GB-12A650 base engineering number as 1GAA (AA). Stickers may show AA hardware base with AB/1GAB catch.

---

## 2. Vehicle application

### FACT

- **Vehicle / engine:** Ford Scorpio Cosworth **24V 2.9 litre** (BOA), years **91–93**, European market.
- Same **EMA-100** hardware family as **1GAA** and **BABY**.
- Community (fordscorpio): **1GAA, 1GAB, BABY** are the common **BOA** ECU catch codes (distinct from **BOB** / EXIT).

### UNKNOWN

- Exact functional delta vs 1GAA (spark, fuel, idle, trans, emissions level) without binary diff.
- Whether 1GAB is “production update” superseding 1GAA or market-specific (cat vs non-cat, A/T variant).

---

## 3. Strategy base

### INFERENCE

- Share **GTAS4** (or closely related **GTAS6**) strategy base with 1GAA, because:
  - Same engine/hardware generation,
  - Catch codes are sequential revisions (AA→AB→AC/BABY),
  - US defs still do not apply.

### UNKNOWN

- No sailorbob-style public one-liner naming 1GAB’s strategy was found in the same threads that named 1GAA as GTAS4.
- Confirm by extracting ASCII/strategy ID from a dump.

---

## 4. Hardware

### FACT

- EEC-IV **EMA-100**, 60-pin, J3-capable (family trait).
- Reman catalogues treat 1GAB as serviceable Cosworth BOA unit.

### INFERENCE

- Pinout interchangeable with 1GAA/BABY (Retro Rides established 1GAA↔BABY physical interchange; 1GAB sits between them in part lettering).

---

## 5. ROM image / dump

| Item | Status |
|------|--------|
| Public direct download URL | **None found** (reconfirmed 2026-08-03) |
| Acquisition | Physical J3 dump from EMA-100 marked **1GAB** / 91GB-12A650-AB family |
| Private community bins | **UNKNOWN** — no eectuning thread analogous to 1GAA dump posts |
| Hardware availability | **FACT:** spare 1GAB modules mentioned on ford-board.de BOA threads |
| size_bytes / sha256 | **N/A** — not downloaded |

Emulator load rules: same as 1GAA — see [`../rom-format.md`](../rom-format.md) and [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md).

**Do not substitute** Escort ANTI/GHAJ0 or US A9L.

---

## 6. Comparison pointers

- vs **1GAA**: likely calibration deltas only; same strategy family (**UNKNOWN** byte-level).
- vs **BABY** (91GB-12A650-**AC**): later catch code; field reports treat all BOA EECs as swap-compatible at hardware level.
- vs **EXIT** (BOB): **different** vehicle generation — do not treat as 1GAB peer.

See [`../comparison.md`](../comparison.md).

---

## 7. Open questions

1. Binary diff 1GAA vs 1GAB (when dumps exist).
2. Exact strategy identifier string / GTAS revision.
3. Whether checksum algorithm and vector table placement match 1GAA bit-for-bit outside cal region.
4. Market applicability (manual/auto, cat/non-cat).

---

## 8. Cross-links

- [`./sources.md`](./sources.md)
- [`../1GAA/technical-notes.md`](../1GAA/technical-notes.md)
- [`../BABY/technical-notes.md`](../BABY/technical-notes.md)
- [`../../04-memory-map/`](../../04-memory-map/)
- [`../../03-instruction-set/`](../../03-instruction-set/)
- [`../../08-emulator-notes/`](../../08-emulator-notes/)
