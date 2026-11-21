# Tools for the EEC-V board catalogue

Run from the repo root with `python3 -I`. Fetched pages are untrusted input: keep them in their own directory and pass their paths as arguments.

| Script | What it does | Example |
|---|---|---|
| `h2t.py` | HTML to plain text (drops script and style blocks) | `python3 -I tools/h2t.py page.html` |
| `pins.py` | Parses a troubleshootmyvehicle / easyautodiagnostics 104-pin chart written as run-on text into `pin<TAB>function` | `python3 -I tools/pins.py page1.html page2.html` |
| `pins2.py` | The same for charts written as HTML tables (uses `h2t.py`) | `python3 -I tools/pins2.py page1.html page2.html` |
| `v6v8_banks.py` | Per-bank byte differences between a V6 and a V8 image of one strategy, and the positions holding 6 against 8 | `python3 -I tools/v6v8_banks.py RCX5.BIN FTE1.BIN A4X2.BIN VML0.BIN` |
| `cyl_diff.py` | Bytes that are 6 in every CDAN4 V6 image and 8 in every V8 image, each with the `eec-dis` instruction containing it (majority over 44 decode start points) | `python3 -I tools/cyl_diff.py <eec-dis> research/09-calibrations/roms/public/eec-v/eecanalyzer/CDAN4` |
| `executed_diff.py` | Compares the code two images execute: executed PCs per bank, and the PCs whose next 4 bytes differ | `python3 -I tools/executed_diff.py A4X2.BIN a4x2.trace VML0.BIN vml0.trace` |
| `executed_sites.py` | Which of those sites execute in `eec-run` traces | `python3 -I tools/executed_sites.py data/cdan4-cyl-sites.txt fte1.trace rcx5.trace` |

Build `eec-dis` and `eec-run` with `CARGO_TARGET_DIR` outside `emulator/target`:

```
CARGO_TARGET_DIR=<scratch>/target cargo build --release --bin eec-dis --bin eec-run   # in emulator/
<scratch>/target/release/eec-run <image> --steps 3000000 --trace 3000000 --no-watchdog --lsi-echo > <image>.trace
```

The outputs used in the catalogue are in [`../data/`](../data/).
