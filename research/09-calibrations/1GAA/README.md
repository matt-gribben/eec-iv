# Calibration: 1GAA

**Catch code:** 1GAA  
**Family:** Ford EEC-IV Cosworth BOA 24V (EMA-100)  
**Dump status:** **Obtained 2026-11-30** (owner-supplied): [`../GTAS4/roms/1GAA.bin`](../GTAS4/roms/1GAA.bin), ledger [`../GTAS4/ledger.toml`](../GTAS4/ledger.toml); see [`../roms/MANIFEST.md`](../roms/MANIFEST.md)

## Purpose

Notes specific to the **1GAA** calibration: vehicle application, strategy base, dump provenance, and emulator load considerations.

## Key questions

- What hardware and vehicle context does 1GAA target?
- What strategy name (GTAS*) does the community assign?
- How does it compare to 1GAB and BABY?

## Hunt of 2026-11-25

- **No public 1GAA image or GTAS4 definition found.** Searched: eectuning, fordscorpio, passionford, tunerpro, EFIDynoTuning, CoreTuning, EEC Analyzer, Moates, TwEECer (Wayback), GitHub and xanthe. Full log and leads: [`../roms/wanted-scorpio-24v.md`](../roms/wanted-scorpio-24v.md).
- **eectuning t=21283 body recovered** (it was missing in 2026-08): the 1GAA tuner works in TwEECer CalEdit with spark tables 'FN901, FN904A' and normalisers 'FN070' (RPM) and 'FN071' (load). FACT that the post says so. It follows that a TwEECer-side 1GAA definition of some form existed (INFERENCE); none is public.
- **xanthe list URL is dead.** `https://xanthe.cc/?lang=en&a=09` (S3) now serves an unrelated home page. The Wayback capture `20260312044215` of `?lang=fi&a=09` still holds the list, and its 1GAA, 1GAB and BABY rows agree with S3.
- **Strategy unchanged:** GTAS4 (sailorbob, t=17477). The BOB (EEC-V) codes are now linked: EXIT carries ABAR0 and an ABAT0 reflash exists. See the BOB section of [`../strategy-catalog.md`](../strategy-catalog.md).
- **Best leads:** ask sailorbob or the t=21282/21283 tuner whether a 1GAA bin or GTAS definition is public; take a static, unpack-only look at the archived TwEECer RT installer (contents UNKNOWN; never run it).

## Files

| File | Role |
|------|------|
| [technical-notes.md](./technical-notes.md) | Deep research (FACT / UNKNOWN) |
| [sources.md](./sources.md) | Bibliography with URLs |

## Related

- [`../1GAB/`](../1GAB/), [`../BABY/`](../BABY/) — peer BOA catch codes
- [`../comparison.md`](../comparison.md) — side-by-side
- [`../roms/`](../roms/) — binary storage (empty for 1GAA); [`../roms/wanted-scorpio-24v.md`](../roms/wanted-scorpio-24v.md) — 2026-11-25 hunt log and leads
- [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md)
- [`../../04-memory-map/`](../../04-memory-map/), [`../../03-instruction-set/`](../../03-instruction-set/)
