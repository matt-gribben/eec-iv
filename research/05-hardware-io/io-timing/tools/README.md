# io-timing tools

Tools that produced the runs behind [`../../io-timing.md`](../../io-timing.md). Research tools only;
nothing here is part of the emulator build.

## iotiming (profiler)

`iotiming/` is a crate over the repository emulator (`eec-emu`, by the relative path
`../../../../../emulator`). It steps the 8061 core one instruction at a time and records interrupt
entries and returns (rate, interval, duration with nesting, latency from pending bit to entry),
interrupt-disabled windows, SFR writes (0x02-0x05, 0x08, 0x0C, 0x0900-0x09FF) with their PCs, HSO
commands entering the CAM with their lead, CAM and HSI FIFO occupancy, HSI entry age at pop, and
background pass markers. It keeps two clocks: the emulator's own state count, and a recount with the
Ford Software Manual's execution states (chapter 3). See the header comment of `src/main.rs`.

Build (never into `emulator/target`):

```
cd research/05-hardware-io/io-timing/tools/iotiming
CARGO_TARGET_DIR=<a scratch directory> cargo build --release
```

Usage:

```
iotiming <image> [--xtal MHZ] [--warm S] [--secs S] [--pip PIN:RPM:PPR] [--wave PIN:HZ]...
         [--ad CH:COUNTS]... [--engine idle|dyno:RPM:THROTTLE] [--rising] [--dcl]
         [--mark HEXPC]... [--peek HEXADDR]... [--trap HEXPC] [--defmask HEX] [--span A:B] [--top N]
```

Stimulus frequencies are real-world values, converted to machine states with the image's crystal
(`--xtal`, default 15), so the code sees the edge spacing it would see on its own board.

## kickpc (8065 helpers)

`kickpc/` is a second small crate over `eec-emu` (same relative path and build rule as `iotiming`):

- `kickpc <image> <steps>`: runs the image headless and counts, per PC, the instructions during which
  the watchdog-reference counter rose (made `runs/p3m-kick-pcs.txt`);
- `regpeek <image> <steps> <reg-hex>...`: runs an 8065 image with the expander echo responder (as
  `eec-run --lsi-echo`) and prints register words (the calibration pointers quoted in
  `runs/eecv-crystal.txt`).

## scripts

| Script | Use |
|---|---|
| `runs.sh` | the idle, load and DCL runs (`OUT=<dir> CARGO_TARGET_DIR=<iotiming build> runs.sh`) |
| `sweep.sh` | the 2000-5000 RPM sweep (writes `$OUT/sweep/`, beside the `runs.sh` logs, as `table.py` expects) |
| `pass.py` | background pass table from logs (`python3 -I pass.py <logs>`) |
| `summ.py`, `table.py` | one-line summaries; per-strategy extremes over the stable runs (run from the runs directory) |
| `dispatch.py` | finds the A9L-style background dispatcher and its task lists in an image |
| `around.sh` | listing lines around a PC, using the dcl-research `listing` tool (`CARGO_TARGET_DIR` = that tool's build) |
| `sfrscan.py` | byte-pattern scan of 8065 images for 0x1A/0x1B/0x1E accesses (raw matches, check each with a listing) |
| `pg.sh`, `page.sh` | find a phrase's PDF page in a `pdftotext -layout` extract; print PDF pages |
| `disall.sh` | linear 8065 disassembly of every bank present (`EECDIS` = the `eec-dis` binary); the input of the 8065 scans |
| `tps.py`, `divk.py` | over `disall.sh` output: ticks-per-second constants per crystal; 32-bit immediate dividends before a division |
| `o2a.py` | 8065 file offset to `bank:address` |
| `xls_dump.py`, `xls_seq.py` | the sfr-0x100 module logs (`.xls`, needs `xlrd`) |
| `mutate.sh` | one-constant-at-a-time mutation of a **copy** of `emulator/`. Set up `$OUT/mut/emulator` (a pristine copy: the originals of `periph.rs`, `cpu.rs`, `bus65.rs` are taken from it) and one working copy per worker `$OUT/mut/w<N>/emulator`; then `OUT=<work dir> mutate.sh <N> [M1 ...]`. Logs and diffs go to `$OUT/mutlogs/` |

The scripts take every path from `OUT`, `CARGO_TARGET_DIR` and (optionally) `REPO`; none points at a
fixed location.
