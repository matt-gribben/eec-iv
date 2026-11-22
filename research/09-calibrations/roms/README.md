# ROM Dumps

## Purpose

Binary ROM/calibration dumps live in this directory. Do not commit unverified dumps without recording provenance and integrity in [MANIFEST.md](./MANIFEST.md).

## Current status (2026-11-21)

**Public images stored (since 2026-11-18):** [`public/`](./public/) holds 113 EEC-IV, 51 EEC-V and 4 unknown-layout `.bin` files (13 owner-supplied ones added 2026-11-23), each with size, sha256, validation result and source URL in [`public/catalog.tsv`](./public/catalog.tsv) ([`public/README.md`](./public/README.md)). Synthetic CPU test programs are in [`test-programs/`](./test-programs/). None of them is a BOA image.

**BOA (2026-08-03 hunt, unchanged):** Priority catch codes **1GAA**, **1GAB**, and **BABY** (Ford Scorpio Cosworth BOA EMA-100) have **no known public direct-download binaries** after an expanded hunt (web, GitHub, archive.org CDX, eectuning Wayback threads, Moates strategy list). Historical **private** TwEECer J3 dumps of **1GAA** are documented on eectuning but never hosted. Acquisition path remains: J3 read from physical EMA-100 modules (TwEECer / Moates). See [MANIFEST.md](./MANIFEST.md) for query log, owner leads, and anti-substitution rules (no ANTI/GHAJ0).

## Key questions this area answers

- Which files are available and what they represent
- Whether checksums (sha256) were recorded from actual files
- Preferred naming and packaging (see [`../rom-format.md`](../rom-format.md))

## Related folders

- [MANIFEST.md](./MANIFEST.md) — id, filename, sha256, source, notes
- [`../`](../) — per-calibration analysis notes
- [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md) — loader rules
- [`../../00-index/SOURCE-CATALOG.md`](../../00-index/SOURCE-CATALOG.md) — source tracking
