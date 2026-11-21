# Comparison: 1GAA vs 1GAB vs BABY

**Access date:** 2026-08-03  
**Legend:** **FACT** | **INFERENCE** | **UNKNOWN**

Side-by-side of the three priority Cosworth **BOA** EEC-IV catch codes. No binary diffs are possible until dumps exist.

---

## 1. Identity matrix

| Attribute | 1GAA | 1GAB | BABY |
|-----------|------|------|------|
| Catch code | **1GAA** | **1GAB** | **BABY** |
| Part (12A650) | **91GB-…-AA** | **91GB-…-AB** (VM; OE sometimes listed AA) | **91GB-…-AC** |
| Hardware | EEC-IV **EMA-100** | EEC-IV **EMA-100** | EEC-IV **EMA-100** |
| Engine | Cosworth **BOA** 2.9 24V | Same | Same |
| Vehicle | Scorpio/Granada Cosworth | Same | Same |
| Years (catalog) | 91–93 | 91–93 | 91–93 |
| Market | Europe | Europe | Europe |
| Strategy name | **GTAS4** (**FACT**, sailorbob) | **UNKNOWN** (family **INFERENCE**: GTAS4/6) | **UNKNOWN** (family **INFERENCE**: GTAS4/6) |
| Processor | 8061 class (**INFERENCE**) | Same | Same |
| PATS | No (**FACT** field report family) | **INFERENCE** no | No (**FACT** field report) |
| Public dump | **None** | **None** | **None** |
| This-repo path | *(none)* | *(none)* | *(none)* |
| sha256 | N/A | N/A | N/A |

Sources: ATC Drivetrain, Car Electronics UK, xanthe.cc, eectuning t=17477, Retro Rides BOA wiring thread. See per-cal `sources.md`.

---

## 2. Revision story (INFERENCE)

```
91GB-12A650-AA  → catch 1GAA   (early production / K-reg era examples)
91GB-12A650-AB  → catch 1GAB   (intermediate software letter)
91GB-12A650-AC  → catch BABY   (later letter; L-reg examples exist)
```

All three remain **EEC-IV EMA-100** BOA calibrations for the same engine band. They are **not** progressive generations like BOA→BOB.

**FACT:** Hardware shells for early/late BOA (1GAA vs BABY) are **interchangeable** when the loom is correct (Retro Rides).

**UNKNOWN:** Whether AB/AC change only cal data, fix bugs, emissions, or idle/trans tables.

---

## 3. Functional domains (expected similarity)

| Domain | Expected across trio | Evidence |
|--------|----------------------|----------|
| Pinout / J3 | Same | Interchange report; same hardware code |
| Ignition | EDIS-6 PIP/SAW | BOA wiring community |
| Injectors | 6-cyl multi-point EFI | Engine architecture |
| Air metering | Same sensor suite per year band | **UNKNOWN** without harness docs per cal |
| Spark strategy structure | Dual WOT path / FN* tables | Documented on **1GAA** only (TwEECer); **INFERENCE** for others |
| US BE strategies (GUFB) | Incompatible | All European Cosworth |

---

## 4. What differs (known vs unknown)

| Difference type | Known? |
|-----------------|--------|
| Sticker catch code | **FACT** — 1GAA / 1GAB / BABY |
| Engineering suffix AA/AB/AC | **FACT** (with AA/AB labeling **CONFLICT** on some reman rows for 1GAB) |
| Strategy executable identity | **UNKNOWN** without dumps |
| Checksum ranges | **UNKNOWN** |
| Image size | **UNKNOWN** |
| Trans / emissions coding | **UNKNOWN** |
| Def file availability | 1GAA: GTAS4 name known; BABY: rumored sailorbob def; none public as download |

---

## 5. Vs related non-targets

| ID | Relation |
|----|----------|
| **EXIT** | BOB Cosworth ECU — later car (1995-98), **EEC-V**, different catch family |
| **AMOK** | EEC-V 2.9 24V later PCM |
| **ANTI** / GHAJ0 | Escort RS Cosworth turbo I4 — different strategy and bin |
| **A9L** / GUFB | Mustang 5.0 — different strategy; useful only as **emulator ISA** reference, not cal tables |

---

## 6. Emulator / RE priority

1. Any one of **1GAA / 1GAB / BABY** is sufficient to validate **8061** load + boot + HSI/HSO for this European V6 application class.
2. Prefer **1GAA** first for RE: GTAS4 named; richest public forum discussion of spark functions.
3. After one dump, use binary comparison (bsdiff / xxd) across catch codes to separate **strategy** vs **calibration** regions ([`./rom-format.md`](./rom-format.md)).
4. Cross-check decode with [`../03-instruction-set/`](../03-instruction-set/) and map with [`../04-memory-map/`](../04-memory-map/).

---

## 7. Acquisition checklist (all three)

- [ ] Physical module with clear catch sticker
- [ ] Photograph labels (catch, 12A650, hardware EMA-100)
- [ ] J3 dump via TwEECer or Moates (document tool + mode)
- [ ] Record raw size, sha256, original filename
- [ ] Prefer **stock** (untuned) image for emulator GTAS\* validation
- [ ] Update [`./roms/MANIFEST.md`](./roms/MANIFEST.md)
- [ ] SAD disassembly smoke test (vectors at 0x2010)

---

## 8. Dump hunt status (2026-08-03)

| Item | Result |
|------|--------|
| Public `1GAA` / `1GAB` / `BABY` binaries | **Not found** — see [`./roms/MANIFEST.md`](./roms/MANIFEST.md) query log |
| Private historical dumps | **FACT** for **1GAA** only (eectuning TwEECer owners Paul, Marc) — unpublished |
| Public GTAS4/GTAS6 def | **Not found** on Moates strategy list (GHAJ0 Escort is listed instead) |
| Wrong substitute risk | **ANTI/GHAJ0** passionford zip is Escort RS Cosworth — **blocked** as BOA stand-in |
| Hardware path | EMA-100 modules still in EU hobbyist circulation (1GAB/BABY spares on ford-board.de; reman ATC/XEF SKUs) |

**Blocked emulator goals until any one BOA dump lands:** GTAS\* load layout validation, checksum reverse, Cosworth **EDIS-6** HSI/HSO plant matching on real strategy code (ISA work can continue on A9L/GUFB; the public native EDIS-6 strategy ANY1 is compared with BOA in [`../05-hardware-io/edis-native/ANY1-vs-BOA.md`](../05-hardware-io/edis-native/ANY1-vs-BOA.md)).
