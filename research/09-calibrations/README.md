# 09 — Calibrations

**Topic ID:** `calibrations`  
**Status:** Research partial (BOA IDs identified; BOA ROM dumps **not** obtained; 113 EEC-IV + 52 EEC-V public images, each beside its strategy ledger in `<strategy>/roms/`, catalogued in [roms/public/catalog.tsv](./roms/public/catalog.tsv))  
**Last updated:** 2026-12-31<br>
**Depth:** deep for target IDs; dump integrity pending physical/community acquisition

## Purpose

See the [worked BINs and test results](worked-bin-validation.md) for the six 8065 reset replays, three stock engine plants, two SHO X2J comparisons and separate flash-mode study.

### BIN donor vehicles

The owner identified these vehicles on 2026-12-31. The linked pages separate the origin of each BIN from the wiring diagrams and engine models used for comparison.

| Vehicle | Application | Catch code | Hardware | PCM engineering number | Controller |
|---|---|---|---|---|---|
| [2003 Mercury Sable](BWAK3N2/README.md) | BWAK3 / BWAK3N2 | JQP4 | MP2-191 | 1F1F-12A650-GE | EEC-V 8065 |
| [2003 Ford F-150](ODAL1FA/README.md) | ODAL1 / ODAL1FA | LGA2 | MPC-204 | 3L3A-12A650-LC | EEC-V 8065 |
| [1993 Ford Taurus SHO](X2J/README.md) | X2J | X2J | Unknown | F2DF-12A650-AA (catalog lead only) | EEC-IV 8061 |

The owner confirmed **MPC-204** and the Sable's **3.0 L Duratec 24V V6**.
JQP4 / MP2-191 and LGA2 are catalog matches to the BIN identifiers, not
readings from the donor labels. The vehicle pages give the sources and
model-year discrepancies. A PCM engineering number is not a hardware code.

### Broader calibration research

For the three stock 8065 images, see the [SAD directive supplements and Ford connector crosswalks](sad-4.14/README.md) and the [cylinder-fill dynamometer experiments](charge-campaign/README.md). They are partial research records, not complete hardware ledgers.

Per-strategy / per-calibration notes for Ford EEC-IV (and related) binaries used for reverse engineering, diagnostics, and emulator validation. Priority targets for this corpus:

| Catch code | Family | Dump status |
|------------|--------|-------------|
| **1GAA** | BOA Cosworth 24V EMA-100 | **Not found** in public archives |
| **1GAB** | BOA Cosworth 24V EMA-100 | **Not found** in public archives |
| **BABY** | BOA Cosworth 24V EMA-100 | **Not found** in public archives |

## Key questions this area answers

- What vehicle, engine, hardware code, and strategy base each catch code maps to (**FACT** vs **UNKNOWN**).
- Where public dumps are advertised, if anywhere, and integrity (size / sha256) when obtained.
- How dump formats (raw, Moates, BE, TwEECer) map into CPU address space for an emulator.
- How these European Cosworth calibrations relate to better-documented US strategies (GUFB/A9L, etc.).

## Directory layout

| Path | Contents |
|------|----------|
| [1GAA/](./1GAA/) | Early BOA Cosworth calibration notes |
| [1GAB/](./1GAB/) | Mid/revision BOA Cosworth calibration notes |
| [BABY/](./BABY/) | Late BOA Cosworth calibration notes |
| [CRAJ0/](./CRAJ0/README.md) | EEC-V AOL3: timer calibration, foreground phases and interrupt vectors |
| [roms/](./roms/) | Public reference images ([public/README.md](./roms/public/README.md), `catalog.tsv`), CPU test programs, [MANIFEST.md](./roms/MANIFEST.md); no BOA image |
| `<STRATEGY>/ledger.toml` | One strategy ledger per public EEC-IV strategy key (GUFB/ with its full profile and `code.sig`, and every A9L calibration lookup defined: 137 of the 139 census rows, the other two are RAM, evidence in [`../05-hardware-io/a9l-definition/`](../05-hardware-io/a9l-definition/README.md); the other 52 are stubs: identity, member images, vehicles and ECU features, no capability; [58665f2f/ledger.toml](./58665f2f/ledger.toml) is ANY1's full EDIS E4 profile, research in [`../05-hardware-io/edis-native/ANY1.md`](../05-hardware-io/edis-native/ANY1.md)), and `<NAME>/group.toml` for the 15 EEC-V groups (8 from the 2026-11-20 census; ATAFF, CVAF1, JCOL, MPAL6, N9XJ6 and N9XL1 added 2026-11-23; PYAF2, a 2002 Explorer Sport Trac 4.0 SOHC, added 2026-11-25). The source of the strategy catalogue. Format: [ledger-format.md](../../emulator/docs/plans/ledger-format.md) §14 |
| [rom-format.md](./rom-format.md) | Binary layout, bank/strategy/cal split, checksums |
| [strategy-structure.md](./strategy-structure.md) | How strategies and calibrations attach (banks, IDs, tools, emulator loaders) |
| [strategy-catalog.md](./strategy-catalog.md) | Every public strategy (53 EEC-IV keys, 15 EEC-V groups) with vehicle, years, market, engine, fuel metering, transmission, part number, processor, banks, checksum, ignition, DCL, DUCE, PATS and emulator support, each labelled and sourced; conflicts; the BOA, BOB and Mondeo targets with no image. Machine-readable copy: [strategy-catalog.tsv](./strategy-catalog.tsv). Generated from the ledgers by `tools/strategy-catalog/gen.py` |
| [strategy-identity.md](./strategy-identity.md) | The 113 public EEC-IV images grouped by a hash of their code (53 strategy ids), calibration ids, and why the A9L definition applies to GUFB only |
| [ignition-by-strategy.md](./ignition-by-strategy.md) | Which public strategies drive TFI (SPOUT) or EDIS-4/6/8 (SAW), their cylinder counts, SAW channels and code addresses, and the dormant EDIS path in GUFB/A9L |
| [comparison.md](./comparison.md) | Side-by-side 1GAA vs 1GAB vs BABY |
| [hw-requirements/](./hw-requirements/README.md) | What hardware each public strategy drives and reads (headless runs of every key and image), and the strategy/module compatibility view |

Each calibration folder should contain:

- `README.md` — short index
- `technical-notes.md` — FACT/UNKNOWN research
- `sources.md` — URL bibliography

## Quick reference — priority calibrations

| Catch | OE / VM part (12A650) | Hardware | Vehicle / engine | Years | Market | Strategy (community) |
|-------|----------------------|----------|------------------|-------|--------|----------------------|
| **1GAA** | 91GB-12A650-**AA** | EEC-IV **EMA-100** | Scorpio/Granada Cosworth **BOA** 2.9 24V | 91–93 | Europe (UK Granada Scorpio) | **GTAS4** (sailorbob) |
| **1GAB** | 91GB-12A650-**AB** | EEC-IV **EMA-100** | Same family | 91–93 | Europe | **UNKNOWN** exact name; same family as 1GAA |
| **BABY** | 91GB-12A650-**AC** | EEC-IV **EMA-100** | Same family (later catch) | 91–93 | Europe | **UNKNOWN** exact name; hardware-interchangeable with 1GAA per field report |

**FACT:** ATC Drivetrain UK and Car Electronics UK list all three as *Scorpio Cosworth 24V 2.9 litre, 91–93, Ford EEC IV EMA-100*.  
**FACT:** Community (fordscorpio, Retro Rides) treats BABY / 1GAA / 1GAB as the common **BOA** ECU catch codes (not BOB).

## Closely related / commonly confused IDs

| ID | Notes |
|----|-------|
| **EXIT** | BOB (later “bug-eye” Scorpio Cosworth, 1995-98) ECU catch code — **EEC-V** (8065), **not** BOA; sequential injection, EDIS-6 (WDS calls it "External (EDIS) module", as against integrated ignition), different wiring era, PATS on some later cars. FACT: owner, 2026-11-21; fordscorpio 24valve text ("the new extended EEC V engine management system") quoted in `../../emulator/docs/plans/eec-v.md` §1 |
| **AMOK** | Later **EEC-V** Granada/Scorpio 2.9 24V; hardware still sometimes labeled EMA-100 class — different generation |
| **GHAJ0** / **ANTI**, **CARD**, **QUIK**, **COSY** | Escort RS Cosworth **turbo I4** strategies/bins — different engine; sailorbob published ANTI.bin + def historically |
| **7GYA**, **8GHB** | Scorpio **2.9 Cologne 12V** (non-Cosworth) EEC program codes in US-oriented lists |
| US Merkur Scorpio 2.9 | **Cologne 12V**, speed-density; **not** Cosworth 24V |

## Dump acquisition status (2026-08-03)

Searched extensively:

- eectuning.org (dump threads confirm TwEECer **can** extract 1GAA bins from hardware; no public file links)
- GitHub public repos (no 1GAA/1GAB/BABY/GTAS4 bins)
- ATC / reman listings (hardware sales only)
- passionford GHAJ0/ANTI (Escort Cosworth only — different cal)
- archive.org / general web for direct `.bin` URLs

**Result:** No legally shared, direct public download URL for 1GAA, 1GAB, or BABY binaries was found.  
**How to obtain (community practice):** J3 read with TwEECer RT / Moates QuarterHorse (or F2E box reader) from a physical EMA-100 module; place file under `roms/` and update MANIFEST with sha256.

See [roms/MANIFEST.md](./roms/MANIFEST.md).

## Cross-links

| Corpus area | Relevance |
|-------------|-----------|
| [`../03-instruction-set/`](../03-instruction-set/) | 8061 decode for strategy disassembly (SAD / Ghidra-806x) |
| [`../04-memory-map/`](../04-memory-map/) | Load base `0x2000`, KAM, SFR map shared by EEC-IV |
| [`../08-emulator-notes/`](../08-emulator-notes/) | [`rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md) — loader rules |
| [`../07-tools-and-community/`](../07-tools-and-community/) | BE defs, TwEECer, Moates dump tools |
| [`../02-processors/8061/`](../02-processors/8061/) | Expected CPU class for single-bank EEC-IV |

## Legend

- **FACT** — stated by a primary or consistent secondary source (cited in per-cal `sources.md`)
- **INFERENCE** — reasoned; may be wrong
- **UNKNOWN** — not found or conflicting
- **CONFLICT** — sources disagree
