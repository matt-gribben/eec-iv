# 00 — Index

**Last updated:** 2026-11-21

## Purpose

Central navigation hub for the research corpus: catalogs of sources, shared terminology, claim conflicts, and reading paths that link related notes across folders.

## Key questions this area answers

- Where is a given document or dump catalogued?
- What does a term or acronym mean in this project?
- How do findings in one area relate to another?
- What claims conflict, and what blocks the emulator?
- In what order should someone read the corpus for diagnostics vs emulator work?

## Files

| File | Contents |
|------|----------|
| [CROSS-REFERENCE.md](./CROSS-REFERENCE.md) | Topic map, chip matrix, cal matrix, emulator dependency graph, conflict index |
| [GLOSSARY.md](./GLOSSARY.md) | Terms and acronyms drawn from the notes |
| [SOURCE-CATALOG.md](./SOURCE-CATALOG.md) | Unified source inventory + local file map under `10-sources/` |
| [CONFLICTS.md](./CONFLICTS.md) | Detailed conflicting-claims log (resolved vs open) |
| [READING-ORDER.md](./READING-ORDER.md) | Guided reading paths (diagnostics, emulator, calibrations, sources) |
| [README.md](./README.md) | This page |

## Related folders

- [`../README.md`](../README.md) — **master corpus index** (purpose, directory map, dump status, open questions)
- [`../08-emulator-notes/readiness-report.md`](../08-emulator-notes/readiness-report.md) — emulator readiness assessment
- [`../10-sources/`](../10-sources/) — raw PDFs, scans, SAD sources, bibliography
- [`../09-calibrations/roms/`](../09-calibrations/roms/) — dump manifest; 113 EEC-IV, 39 EEC-V and 3 unknown-layout public images under `public/`, no BOA image

## Suggested first stops

| Goal | Start here |
|------|------------|
| First visit / orientation | [`../README.md`](../README.md) → [READING-ORDER.md](./READING-ORDER.md) |
| Look up a concept | [CROSS-REFERENCE.md](./CROSS-REFERENCE.md) §1 |
| Look up a term | [GLOSSARY.md](./GLOSSARY.md) |
| Find a PDF / reliability grade | [SOURCE-CATALOG.md](./SOURCE-CATALOG.md) |
| Resolve “which claim is right?” | [CONFLICTS.md](./CONFLICTS.md) |
| Start coding a CPU core | [readiness-report](../08-emulator-notes/readiness-report.md) + [03-instruction-set/](../03-instruction-set/) |
