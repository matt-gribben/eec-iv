# A9L (GUFB) definition: lookup census and traces

The evidence behind the A9L definition entries in `research/09-calibrations/GUFB/ledger.toml`
(format: `emulator/docs/plans/ledger-format.md`). Every calibration table, curve and timer set
that the running strategy looks up was listed, then traced in the listing
(`emulator/testdata/A9L_lst.txt`) and checked by A/B poke runs on the deterministic emulator.

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reasoned, reason given),
**UNKNOWN**, **CONFLICT** (two sources disagree; both named). The community XDF
(`research/10-sources/GUFB.xdf`) is a source of names and scales only; where the code or a run
disagrees, the entry follows the code and carries a `conflict` string.

## Files

| File | What it holds |
|---|---|
| `census.tsv` | One row per lookup target (139): address, kind, size, the ledger entry that defines it, XDF title, whether it was read, the run conditions that read it, call sites, routine, input. `undefined_reason` says why a row has no ledger entry. |
| `trace-1.md` | Batch A, spark (25 rows): normalisers, barometric weights, closed-throttle, part-throttle and WOT spark, MFA timers, dwell, knock. |
| `trace-2.md` | Batch B, fuel and transient (31 rows): fuel normalisers, HEGO limit cycle, accel enrichment, transient fuel, failed MAF, injector maps, adaptive cells. |
| `trace-3.md` | Batch C, idle air, A/C, EGR, purge and thermactor timers (34 rows). |
| `probes/*.jsonl` | The eec-bench request scripts of the trace-1 probes (`eec-bench <A9L.bin> --script <name>.jsonl`). trace-2.md section 7 and trace-3.md hold their runs' request lines inline. |

Paths in the trace files that start `a9ldef/` name the scratch workspace the runs used (the
census build of eec-bench, helper scripts and raw responses). Only the files above were kept.

## How the census was made

- The census build of `eec-bench` records every call of the table and function lookup routines
  (`emulator/src/tables.rs` `TableCursor`; the workbench lookup records) with the call site and
  the address looked up.
- 31 run conditions covered power-up (with and without the plant), KOEO, KOER, hot restart, stall, idle (short, long,
  A/C), cold starts at 20 and -20 °F, city, highway, high speed, WOT, tip-in and decel, altitude,
  EDIS-8, sensor failures (ECT, ACT, TP, MAF, EGO), and calibration pokes that open the dwell,
  knock, MFA and PFE paths.
- A static scan of the listing added the lookup sites no run reached and the indexed calibration
  arrays.

## Status

118 of the 139 rows have a ledger entry. The other 21 each have a reason in `census.tsv`:

| Rows | Why there is no entry |
|---|---|
| 0x003C, 0x0040 | RAM, not calibration: the four adaptive KAM cells copied to registers for one bilinear lookup. The calibration side is `table.adaptive_cells` (0x9E00). |
| 0x8C12, 0x8F1B, 0x8F31, 0x8F86 | Indexed calibration arrays read by indexed loads (minimum PIP period by PIPsC; self-test limits; OCC test values). The census traces lookup routines only, so these were not traced. They are read in stock A9L. |
| 0x8C26, 0x9CC8, 0x9390 | Off by calibration: automatic-transmission paths, TRLOAD [0x9E5C] = 3 (manual). |
| 0x8C34, 0x8C50 | Off by calibration: shift light, Tstrat [0x9E5D] = 0. |
| 0x9ABD | Off by calibration: Cintsw [0x8FDE] = 0. |
| 0x93E8 | Off by calibration: ECADHP [0x93E1] = 0, Upd_HiFan returns at once. |
| 0x979C | Off by calibration: needs Knock_enabled, which needs Kihp [0x947A] != 0 (A9L 0); the poke_knock run (Kihp = 1) did not set it either. |
| 0x980D, 0x981B | Off by calibration: need Hspflg, set only above speed limiter B [0x9A88] or with Fofflg, itself set only above speed limiter A [0x9A86]; both are 255. |
| 0x982A, 0x9846 | Off by calibration: need Ldflg, set only when Ldel [0x97B2] = 127 < ECT < Ldeh [0x97B3] = 110, an empty window. |
| 0x9069, 0x9A4E | Off in stock A9L: MFA never starts with the stock calibration (trace-1.md section 4.3); the p11c pokes reach both tables, but no entry is written yet. |
| 0x90E2 | Reachable, not run: needs the MAF and the TP failed together; the census failed them separately. |

The gates are read from the opcodes (the listing's pseudo-C prints the condition after `jc` and
after signed `jle`/`jgt`/`jge` inverted; trace-3.md section 1.2) and the bytes are the openeec
A9L.bin reference image.
