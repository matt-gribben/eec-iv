# ROM Dumps

## Purpose

Binary ROM/calibration dumps live in this directory. Do not commit unverified dumps without recording provenance and integrity in [MANIFEST.md](./MANIFEST.md).

## Current status (2026-11-21)

**Public images stored (since 2026-11-18):** 113 EEC-IV, 52 EEC-V and 4 unknown-layout `.bin` files (13 owner-supplied ones added 2026-11-23; PYAF2's 2L2AAC_PYAF246 from the EFIDynoTuning forum added 2026-11-25), each with size, sha256, validation result and source URL in [`public/catalog.tsv`](./public/catalog.tsv) ([`public/README.md`](./public/README.md)). Synthetic CPU test programs are in [`test-programs/`](./test-programs/). None of them is a BOA image.

**Layout (since 2026-11-23): each ROM sits beside its ledger.** Every image that a strategy ledger (`../<strategy>/ledger.toml`) or EEC-V group file (`../<group>/group.toml`) lists is in that folder's `roms/` subfolder, as `research/09-calibrations/<strategy folder>/roms/<file>`, and the member names it `roms/<file>`. A file name that would collide inside one folder (ignoring case) is renamed to the member id with the original extension; five images were (GUFB `dantob-a9l.BIN` and `kvitek-a9l.BIN`, T23B `openeec-la3-la3.bin`, 3f861e08 `eecanalyzer-lux0-de.BIN`, ee58d488 `mercury64-da1.bin`). `public/catalog.tsv` keeps its place and row order; its column 2 is now relative to `research/09-calibrations/`, and its `source_url` and each member's `src` still record where each image came from. Only the 4 unknown-layout images (in no ledger) stay in `public/unknown-layout/`, and `test-programs/` stays here.

**[`MOVED.tsv`](./MOVED.tsv)** maps every earlier path to the new one: `old_path` (relative to this folder, `public/eec-iv/…` or `public/eec-v/…`), `new_path` (relative to `research/09-calibrations/`) and `sha256`. Dated run logs, probe scripts and evidence written before the move keep the old paths; read them through this file. [`../tools/rom-move/move.py`](../tools/rom-move/move.py) made the move (`git mv`, so `git log --follow` works on each image) and `move.py . --check` verifies it. Validate an image with `python3 validate_bin.py ../<strategy>/roms/<file>`.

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
