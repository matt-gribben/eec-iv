# EDIS research of 2026-11-19: reports, data and tools

These files sit behind [`../edis.md`](../edis.md) and [`../../09-calibrations/ignition-by-strategy.md`](../../09-calibrations/ignition-by-strategy.md).

| File | What it is |
|---|---|
| `2026-11-19-corpus-ignition-scan.md` | Classification of the 113 public images (TFI or EDIS, cylinders, SAW channel and code addresses) |
| `2026-11-19-edis-sources-report.md` | EDIS behaviour from Ford patents, the GUFB book and community sources, with a citation per claim |
| `2026-11-19-edis-sim-integration.md` | Where an EDIS model plugs into `emulator/src/engine.rs` and the UI, with file:line references as of main 07d4a0e |
| `sweep_<pips>_<rpm>.tsv` | HSO channel activity for every image under a PIP square wave at that rate |
| `cyl.tsv`, `bases.tsv` | Cylinder index (PIPsC) read at run time; the base registers used to find the ignition-type bytes |
| `tools/` | Copies of the scan tools: a small Rust crate that depends on `emulator/` by path (`lib.rs`, then one `bin/` per tool such as `pipsim.rs` and `sweep.rs`), and Python classifiers |

The strategy ids in the reports and in the first column of the TSVs are identity scheme 3 keys (`v3-...`), looked up by image path in `emulator/tests/data/identity-golden.tsv`; the scan itself printed ids of an earlier scheme. `emulator/tests/identity.rs` checks the TSV column against the golden file. FACT (2026-11-20): `tools/bases.rs`, rerun on the same tree, prints `bases.tsv` byte for byte.

The reports refer to the scratch area they ran in (`/private/tmp/...` or `S/`). The tools in `tools/` are the same code. Rebuild them as a crate with `[dependencies] eec-emu = { path = "../../../emulator" }`.

The original source pages and patents are in [`../../10-sources/edis/`](../../10-sources/edis/).
