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
| `check_drafts.py` | Compares every draft `reference` with its image's bytes, a function's whole list up to the ROM's X = 0 pair, and checks the selector's `reference` against `output` and `edis_from`; also parses `09-calibrations/58665f2f/ledger.toml` (the ANY1 ledger; its draft file was removed when EDIS E4 S10 moved the last draft entries in) and compares its scalars (word, signed, arrays, code constants) and functions with ANY1.bin, checks its tables lie in the image, and prints which members differ from the reference for each; exits 1 on any mismatch (run from `research/`) |

Added for the ANY1 profile (branch `any1-e4`, [`../ANY1.md`](../ANY1.md) §8-§9):

| File | What it does |
|---|---|
| `any1run.rs` | Headless run of one image with a scripted plant: PIP speed schedule, A/D values and changes in time, static HSI levels, BIDI pin inputs, HSI square waves, input ports, a key cycle that keeps 0x0700-0x07FF, an OCC model (an A/D channel follows a count of LSO/BIDI outputs), a fuel-pump-monitor mirror, RAM sampling, write watches, STO decoding from an LSO bit, a BIDI latch bit or an HSO channel's commands (`stoh`), the LSO/BIDI change log, an HSO summary, the code that loads each HSO command (`cam`), table/function lookups with their callers and each table's latest 8.8 row and column (`lookups`), and `watch` thinned to one print per interval (`wgap`). Options in its header. A bin of the same crate as `probe.rs`. `stoh`, `wgap` and the corrected row/column reading came with EDIS E4 step R1 ([`../ANY1.md`](../ANY1.md) §11.9) |
| `any1_runs.sh` | Regenerates every run `../ANY1.md` §8-§9 and §11 and the ANY1 draft ledger cite (`any1_runs.sh BIN_DIR OUT_DIR`), one log per run with its command on the first line |
| `align.py` | Aligns a walked listing with the annotated A9L listing (`emulator/testdata/A9L_lst.txt`) by instruction shape (anchored 6-instruction runs, extended both ways) and writes the listing with each aligned A9L address and comment, the effective address of every indexed operand (short offsets sign-extended), and the operand correspondences (`align.py A9L_lst.txt ANY1.lst OUT`). The base registers in it are ANY1's |
| `inlinefn.py` | Lists ANY1's inline-argument function lookups (the calls to 0x61AF-0x61BA and 0x6225-0x6230 followed by a table word and an input address): caller, function address, width, signs, input (`inlinefn.py ANY1.bin ANY1.lst`) |
| `mksig.rs` | Writes the code signature of one image (`mksig <image> <name> <out>`), so a draft ledger can be loaded in a scratch folder before `identity_groups --signatures` writes the real `code.sig` |
| `ledgercheck.rs` | Loads a ledger folder with the emulator's `Registry::load_dir` and prints each ledger's capabilities, or the loader's refusals (`ledgercheck <dir>`; exit 1 on refusal) |
| `capcheck.py` | Gives the ANY1 draft to `ledgercheck` one capability set at a time, with the `# proposed` lines removed (`python3 capcheck.py LEDGERCHECK WORK DRAFT CAPS...`; header for the folder layout); the verdicts of `../ANY1.md` §10 |
