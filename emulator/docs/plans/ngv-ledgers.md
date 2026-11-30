# NGVC0 and NGVB5: full ledgers for the AU2 Falcon XR8 modules

Written 2026-12-01 as a follow-up job (owner). The two strategies were filed as stubs on
2026-12-01 (`research/09-calibrations/NGVC0/`, `NGVB5/`; `roms/MANIFEST.md`, the 2026-12-01
update). This job turns each stub into a ledger as full as the traces allow, as ABAR0 (EXIT) and
GTAS4 (1GAA) were on 2026-11-30.

## What is held

| Strategy | Catch code | Image | Vehicle (eectuning t=23142) | Key |
|---|---|---|---|---|
| NGVC0 | 22NA | `NGVC0/roms/22NA.256k.bin`: a 216 KB read, banks 0, 1, 9, 8, padded to 256 KB | 2001-02 AU2 Falcon XR8 5.0, automatic | v4-a732032110830e46 |
| NGVB5 | 22CA | `NGVB5/roms/22CA.bin`: 256 KB as supplied | the same car, manual | v4-a9d971a2b28750c9 |

- Both boot and pass the 8065 health verdict (`emulator/docs/plans/evidence/eec-v/v2-verdict.tsv`).
- **Neither passes its own ROM checksum** (FACT, roms/MANIFEST.md).
  - 22NA sums to zero over the forum definition's ranges (bank 1 to DFFF). The module sums bank 1
    only to 9FFF, so the module's own check fails. INFERENCE: a tuned file, saved by a tool using
    the wider ranges.
  - 22CA sums to zero under neither. Why is open; is it tuned too, or a read differing from the
    chip?
  - So both images may carry tuned values. Where a calibration value matters to a proof (for
    example the idle or the fuelling on the plant), say which image it came from and that the
    image is not known to be stock.
- **Leads, never sources** (AGENTS.md research rule; the definition-workbench rule that XDF and
  the like are cross-checks):
  - `NGVC0/defs/NGVC0.xls` (crakrz): 416 scalars, 234 functions, 102 tables, 148 datalog items, a
    checksum Config, TwEECer and QuarterHorse patch sheets.
    - Its addresses are offsets in the 216 KB file (banks 0, 1, 9, 8 in 56, 48, 56, 56 KB slots):
      `0x10192` is 1:0x4192.
    - It holds VBA macros. Never run them; read it as data (xlrd).
  - `NGVB5/defs/NGVB5R6_256k_DIR.txt` and `_CMT.txt` (jsa): SAD commands and comments for 12QB,
    12RB and 22CA, consolidated from a DMR file, TI Performance's NGVB5 XDF and an S6X. Labelled
    by its author as a work in progress with errors carried through.
- **Corpus relatives:**
  - NGIC9 and NGICA (AU Falcon, the NG family): stub ledgers plus PATS and stored-code profiles.
  - N9XL1 and N9XJ6 (AU Falcon): see `n9xl1-hso-pileup.md`.
  - CRAJ0, which sums bank 1 the same way (sailorbob, t=23142).
  - Compare code with the existing EEC-V ledgers first: the nearest full ledger is the best
    template. ABAR0 turned out to be CDAN lineage and RUTH (ATAFF) is the most complete.
- No engine or vehicle file exists yet for the AU2 XR8 5.0 (a 5.0 V8, INFERENCE: the Windsor
  302) or its gearboxes. The 302 HO file (`ford-302-ho-1989.toml`) is the nearest engine and the
  4R70W the nearest automatic, but neither may be assumed to fit.

## Steps

1. **Definition.**
   - Find the lookups and every table and curve with `census`, `axis`, `lookup_details` and
     `undefined` on the engine plant.
   - Name them from the traces. Use the forum definitions to propose names, units and scales,
     then confirm each against the code and a run.
   - Record every disagreement between a forum definition and the trace in the research note.
     They are worth posting back to the thread.
2. **Profile, NGVC0 first:**
   - key cycle and KAM;
   - stored codes and the scan link;
   - dashboard RAM;
   - the bench (KOEO);
   - the engine plant's pin map;
   - PATS (the NG family's own route, compared with NGIC9's);
   - the gearbox, on the automatics machinery and the new expander pins (`automatics.md`).
3. **Plant files:** an AU2 XR8 5.0 engine file and a vehicle file each for the manual and the
   automatic, every value sourced or labelled.
4. **NGVB5:** port what holds from NGVC0, by code comparison, and trace the manual's differences.
5. **Proof:** tests modelled on `tests/exit.rs`, `exit_trans.rs` and `ledger_gtas4.rs`:
   - it boots;
   - KOEO or the scan self-test passes;
   - it starts, idles and closes the loop on its own engine;
   - the definition's tables are where the code reads them;
   - for NGVC0, the gearbox drives through its gears, and the gearbox-unplugged experiment runs
     on it.

## Open questions for the owner

- Whether an unmodified stock read of either strategy can be had (asked for in the draft forum
  reply), so that proofs need not rest on tuned calibrations.
- Whether to post the checksum finding (the definition's bank-1 range) to the thread.
