# DCL/CART research of 2026-11-20: reports, data and tools

These files sit behind [technical-notes.md §14](../technical-notes.md) and [tables.md §17](../tables.md). They answer, for the public images in the corpus, which strategies carry DCL code, what that code does with each CART register, and what an emulator would need to run it.

Date of the work: 2026-11-20, on branch `dcl-scan` from main `ecfc395`. Nothing under `emulator/` was changed.

Labels in every report: **FACT** = read from disassembly, a ROM byte, a run log or a cited document; **INFERENCE** = reasoned from facts, could be wrong; **UNKNOWN** = not settled. Strategy ids are identity scheme 3 keys (`v3-...`), looked up by image path in [`emulator/tests/data/identity-golden.tsv`](../../../emulator/tests/data/identity-golden.tsv); `scan` asserts each key against that file.

## Short answer

- **Which images have DCL code.** By the scan's rule, 63 of the 113 EEC-IV images (29 of 53 strategies) contain DCL/CART code and 49 (23 strategies) contain none. The 113th, P3M (an 8065 image), is "unclear" by the rule but carries the same DCL command table and CCR start-up as the others, on page 0F; it cannot be run because the emulator's 8065 core has no interrupts. So 64 images (30 strategies) contain DCL code. A9L and the other early strategies have none.
- **Which have it switched on.** 57 images in 27 strategies: 56 answer the Echo Module ID / Go CART handshake in a synthetic-host run, and DZA1 starts in CART mode. The 6 DC/LUX0 images have CART code that their calibration switches off.
- **Two module designs** (INFERENCE): a 9600-baud group that drives the DUCE (probably 81C65) and a 19200-baud group that uses the off-chip port 092F (probably 81C61/81C62).
- **Register map.** All DCL code is serviced from the 8061 external interrupt. The CCR is written with word stores to 0928. Details in [cart-register-map.md](cart-register-map.md) and [tables.md §17](../tables.md).

## Files

| File | What it is |
|---|---|
| [`window-scan.md`](window-scan.md) | The window scan: method, classification rule, per-strategy result, the addresses each image touches, the DCL handshake code, surprises, and the limits of the scan |
| [`dcl-by-strategy.md`](dcl-by-strategy.md) | The catalogue: DCL present and switched on, per strategy and per catch code, with vehicle and year where the repo names them; the A9L, CBAZ\*, European and 94-95 questions; what is known about the BOA and the Mondeo |
| [`cart-register-map.md`](cart-register-map.md) | What X1L, ZA0 and DC do with each CART register; CCR values; UART phase; CART frames and blocks; the 17 DCL commands; parity and the error word; test mode; the DC broadcast design; the synthetic CART host; and, in §14, what a CART model in the emulator would need |
| `scan.tsv` | One row per EEC-IV catalog image (113): class, CART registers used, CCR writes, interrupt handlers, handshake log, reason |
| `accesses.tsv` | One row per image × window address × PC × read/write, static and run accesses merged, with disassembly |
| `scan-8065.tsv`, `accesses-8065.tsv` | The same for the 39 `eec-v` catalog rows, run on the 8065 core (runs only) |
| `runs/carthost-X1L.txt`, `runs/carthost-ZA0.txt`, `runs/carthost-DC.txt`, `runs/carthost-X1L-map4.txt` | Synthetic-host logs through the handshake and into CART mode (cart-register-map.md §11) |
| `runs/cmdtable.txt` | The 17-entry command table found in 58 of 113 images, with handler addresses |
| `runs/widescan-no.txt` | Byte search of the 49 "no" images for window operands off any base register; 0 hits at reached instruction starts |
| `runs/winops-no-sample.txt` | Window operands in the reached code of 8 "no" images (A9L, GUF1 A9P, 3DAC, L2L, VP1, 7DAC, 1DCD, PE) |
| `tools/` | The `dclscan` crate (below) |
| [`resolved/`](resolved/README.md) | DCL part 2 (2026-11-21): the five reports that settle KOEO and code reads at every rate, KOER, every command code, the error word, command 46/80, ZA0's UART 05 and the PID scales, with their small run logs; `resolved/verify.md` overrides the other four where they disagree |

## Tools

`tools/` is a stand-alone Rust crate, `dclscan`, with `src/lib.rs` (catalog loading, window classification, the static scan, the traced runs, the synthetic UART host) and one binary per tool. It depends on the emulator by path (`eec-emu = { path = "../../../../emulator" }`) and is not a member of the emulator workspace, the same pattern as [`../../05-hardware-io/edis-research/tools/`](../../05-hardware-io/edis-research/tools/). `scan` writes its TSVs into this folder; the other tools print to stdout.

| Binary | What it does |
|---|---|
| `scan` | The window scan: static pass over the identity code walk, four traced runs (idle, HSI3 low, forced external interrupt, synthetic DCL host), classification. Writes `scan.tsv` / `accesses.tsv` or the 8065 pair |
| `listing` | Disassembly of an address range of one image, with window operands marked; `raw` decodes linearly and marks with `?` the lines the walk did not reach |
| `probe` | Runs one image from reset until a given PC is first reached, then prints the register file and the requested memory words (an address can be written `Rn+d`), e.g. the DCL configuration byte |
| `hexdump` | Hex dump of an image range |
| `rawscan` | Byte search for `op 01 lo hi` on the CART control registers nn20-2B off R0, independent of the code walk |
| `widescan` | Wider byte search: long-indexed operands off any base register and word immediates in nn00-nn3D, per scan class |
| `winops` | Window operands in reached code, any base register, plus byte loads that could build a window pointer |
| `cmdtable` | Finds the 17-entry DCL command table in every image |
| `carthost` | Synthetic DCL host: UART handshake, then a minimal model of the CART frame cycle with a scripted host; optional PID check against RAM and ROM byte patches |

## Rebuild and rerun

Build into a target directory outside the repo (the scratchpad or any temporary folder), so no `target/` appears in the tree:

```
cd research/06-diagnostics/dcl-research/tools
CARGO_TARGET_DIR=<tmp>/target cargo build --release
B=<tmp>/target/release
```

The scan (about 80 s on a 16-core machine; two runs gave byte-identical `scan.tsv` and `accesses.tsv`). Arguments: family, idle seconds, HSI3-low seconds, ext/host seconds, and an optional path filter.

```
$B/scan eec-iv 8 30 8        # writes scan.tsv, accesses.tsv
$B/scan eec-v 8 0 0          # writes scan-8065.tsv, accesses-8065.tsv
```

Coverage checks and the command table:

```
$B/rawscan                                  # all 8061 images; prints reached/unreached matches
$B/widescan no  > ../runs/widescan-no.txt   # needs scan.tsv for the class column
$B/winops kvitek/A9L GUF1/A9P 3DAC L2L VP1 7DAC 1DCD PE/PE.BIN > ../runs/winops-no-sample.txt
$B/cmdtable > ../runs/cmdtable.txt
```

The synthetic CART host (argument formats are documented at the top of `carthost.rs`):

```
$B/carthost X1L 20 459a:0524:0618:d:1 > ../runs/carthost-X1L.txt
$B/carthost X1L 20 459a:0524:0618:d:1 map4 > ../runs/carthost-X1L-map4.txt
$B/carthost CBAZA/ZA0 20 5ddc:03ca:0650:c:2 > ../runs/carthost-ZA0.txt
$B/carthost DC/DC.BIN 6 95c6=01 > ../runs/carthost-DC.txt
```

Looking at code:

```
$B/listing X1L 4059 4300          # external-interrupt handler, reached code only
$B/listing X1L 4232 452c raw      # command handlers; '?' = not reached by the walk
$B/hexdump X1L 452d 51            # command table
$B/probe DC/DC.BIN 21be 3 Rf4+2   # run to 21be (max 3 s), print [Rf4+2], the DC/LUX0 CART enable byte
```

Image arguments are substrings of the catalog path (`research/09-calibrations/roms/public/catalog.tsv`); the first match is used. The catalog path is relative to `research/09-calibrations/`, where each image sits beside its ledger (`<strategy folder>/roms/<file>`, for example `b35a6967/roms/X1L.bin`). The `path` column of the scan TSVs here holds the catalog paths of their day (under `roms/public/`); `research/09-calibrations/roms/MOVED.tsv` maps them, and the `source` and `folder` columns still name the collection the image came from.

## Limits that apply to every report

- At the time of the scan no CART was modelled in the emulator: the window was RAM and the CART interrupt never fired on its own. The `ext`, `host` and `carthost` runs drive the handlers with a synthetic host, so their results are facts about the code under that model, not about a vehicle. The emulator's CART model and DCL client came later ([cart-register-map.md](cart-register-map.md) §14.7, [`emulator/docs/plans/dcl.md`](../../../emulator/docs/plans/dcl.md)).
- The identity code walk does not follow the DCL command dispatch (a pushed address and `ret`), so static counts for IW2 and above are lower bounds ([window-scan.md](window-scan.md), Limits).
- 8065 images have no static pass and no interrupts.
- The HWREF (`research/10-sources/EEC-IV_Custom_IC_Architecture.pdf`) is a gitignored local file; page numbers are given in the reports.
