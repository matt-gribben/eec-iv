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
| `trace-4.md` | Batch D, the 19 gated lookups (automatic transmission, shift light, knock, high speed, MFA, lugging, MAF and TP failed, fixed injector timing, alternator control) and the indexed arrays, each run with its gate opened; the gates over all ten members (section 13). |
| `census-build.patch` | The census build of `eec-bench`: the lookup and timer record and the four plant hooks below. `git apply` it to a scratch copy of the repo, never to the branch. |
| `probes/*.jsonl` | The eec-bench request scripts of the trace-1 probes (p1-p11c) and the trace-4 probes (p12-p24) (`eec-bench <ROM> --script <name>.jsonl`). trace-2.md section 7 and trace-3.md hold their runs' request lines inline. |

Paths in the trace files that start `a9ldef/` name the scratch workspace the runs used (the
census build of eec-bench, helper scripts and raw responses). Only the files above were kept.

## How the census was made

- The census build of `eec-bench` (`census-build.patch`) records every call of the table and
  function lookup routines (`emulator/src/tables.rs` `TableCursor`; the workbench lookup records)
  with the call site and the address looked up, plus every Check_Timers call and the indexed reads
  of 0x91B0, 0x91B9 and 0x9E00. With `CENSUS_OUT=<file>` it writes the record as TSV on exit.
- 31 run conditions covered power-up (with and without the plant), KOEO, KOER, hot restart, stall, idle (short, long,
  A/C), cold starts at 20 and -20 °F, city, highway, high speed, WOT, tip-in and decel, altitude,
  EDIS-8, sensor failures (ECT, ACT, TP, MAF, EGO), and calibration pokes that open the dwell,
  knock, MFA and PFE paths.
- A static scan of the listing added the lookup sites no run reached and the indexed calibration
  arrays.

### Runs that need the census plant hooks

The engine plant drives every A/D channel and the BP frequency itself, so a stock `eec-bench`
cannot fail a sensor or change the barometer under the running engine. The census build adds
four environment hooks to the plant (`census-build.patch`, `emulator/src/engine.rs`):

| Hook | What it does |
|---|---|
| `CENSUS_AD=<ch>:<counts>,...` | Overrides those A/D channels on every plant sample (sensor failures). |
| `CENSUS_NDS=<counts>` | Overrides the NDS channel (in gear at a dyno hold). |
| `CENSUS_BP_HALF=<states>` | The BP square wave's half period in machine states (17800 is about Bp 190). |
| `CENSUS_BARO_KPA=<kPa>` | The plant's barometric pressure (with the BP hook, for altitude). |

Ledger evidence that cites a run with a hook (repeat it with the census build):

- `table.maf_fail_air`: trace-2 run maf, arm cell10 (`CENSUS_AD=6:0`).
- `table.egr_alt`: trace-3 run 99FE_alt (`CENSUS_BP_HALF=17800 CENSUS_BARO_KPA=80`).
- `function.tar_scale` and `axis.tar`: trace-2 run accel, arm tarcol (`CENSUS_AD=0:512`).
- `function.ct_drive_fuel`: trace-2 run ctdrive, arm m96 (`CENSUS_NDS=450`).
- `function.ac_wot_cutout`: trace-3 run 8D56 (`CENSUS_NDS=450`).
- `scalar.ecad_timers`: probe p18 (no hook; it needs the census build's Check_Timers record).

The census conditions altitude, ac_on, maf_fail, tp_fail, ect_fail, act_fail, ego_fail and
tipin_tar512 used the hooks too. A failure can also be run on a stock `eec-bench` with plant
`none`, setting every input by hand (`set_ad`, `set_hsi_wave`, `set_pip_rpm`): probes p21 (MAF and
TP failed) and p22 (ECT failed) do this.

## Status

137 of the 139 rows have a ledger entry. The other two, 0x003C and 0x0040, are RAM, not
calibration: Sub16 points the table routine at the four adaptive KAM cells it copied to
registers, for one bilinear lookup. The calibration side is `table.adaptive_cells` (0x9E00). The
emulator's lookup record skips any table below the ROM, so these two never show as undefined.

The 19 rows that used to have only a reason are batch D (`trace-4.md`): each is read only when a
calibration gate is open, and each was run with its gate opened by a poke. Which members open a
gate with their own calibration (trace-4.md section 13):

- X3Z: Cintsw = 1 (0x9ABD is read, run p17b unpoked) and speed limiter B 190/170 (0x980D and
  0x981B above 190 on Mph_FiltH); its MFA window bytes are open, though MFA did not start in a
  100 s X3Z road run, and it has Mfasw = 0.
- The other nine members open none: TRLOAD 3, Tstrat 0, ECADHP 0, Kihp 0 with RPMMIN 8000 rpm,
  Ldel 127 above Ldeh 110 and the MFA window closed, in every one of them.

The gates are read from the opcodes (the listing's pseudo-C prints the condition after `jc` and
after signed `jle`/`jgt`/`jge` inverted; trace-3.md section 1.2) and the bytes of every
`[members]` image.
