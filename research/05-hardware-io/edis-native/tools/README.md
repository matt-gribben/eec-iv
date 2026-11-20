# Tools for the native-EDIS plant survey (2026-11-21)

Copies of the tools behind [`../README.md`](../README.md). They build as binaries of the crate in
[`../../edis-research/tools/`](../../edis-research/tools/) (its `lib.rs` gives `edisscan::ROOT`
and `edisscan::load`): put them under that crate's `src/bin/` with
`[dependencies] eec-emu = { path = "<repo>/emulator" }`.

| File | What it does |
|---|---|
| `lst1.rs` | Walked-code listing of one image (`lst1 <image> > X.lst`), the same format as `listings.rs` |
| `probe.rs` | Runs one image with a PIP square wave and reports base registers, HSI masks, A/D channels converted, LSO/BIDI bits toggled, HSO activity and the injector sequence; `vary=`, `fn=`, `watch=`, `peek=`, `poke=`, `freq=` as in its header |
| `fdump.rs` | Prints a Ford function's (X, Y) pairs from the ROM, X falling to 0 (`fdump <image> <addr> b|w|sb|sw`) |
| `range.sh` | Prints the lines of a listing between two addresses (`range.sh X.lst 58b0 5990`) |
| `gen_drafts.py` | Writes `../drafts/*.toml` from the values in the strategy notes (`python3 gen_drafts.py ../drafts`) |
| `tomlcheck.rs` | Parses files with the emulator's `toml.rs` (`tomlcheck ../drafts/*.toml`) |
| `check_drafts.py` | Compares every draft `reference` with its image's bytes, a function's whole list up to the ROM's X = 0 pair, and checks the selector's `reference` against `output` and `edis_from`; exits 1 on any mismatch (run from `research/`) |
