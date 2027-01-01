# Worked BINs and test results

**2026-12-31 | [Reset and X2J baseline](https://github.com/BillHeckel/eec-iv/commit/b01f28c952855d8580424f6ca55dec000caabe23) | [Duratec 30 plant and tests](https://github.com/BillHeckel/eec-iv/commit/4e6932f7a2824e57725cca04e3a485b70b127d83)**

Eight application images were rechecked: six 8065 exports in the emulator and two
8061 SHO X2J images by static comparison. Only three stock 8065 images ran the
engine plants. The five earlier flash-mode study inputs are listed separately.
This is not a coverage claim for the entire public ROM catalog.

## Donor vehicles

| Vehicle | Application | Catch code | Hardware | PCM engineering number | Controller |
|---|---|---|---|---|---|
| [2003 Mercury Sable](BWAK3N2/README.md) | BWAK3 / BWAK3N2 | JQP4 | MP2-191 | 1F1F-12A650-GE | EEC-V 8065 |
| [2003 Ford F-150](ODAL1FA/README.md) | ODAL1 / ODAL1FA | LGA2 | MPC-204 | 3L3A-12A650-LC | EEC-V 8065 |
| [1993 Ford Taurus SHO](X2J/README.md) | X2J | X2J | Unknown | F2DF-12A650-AA (catalog lead only) | EEC-IV 8061 |

The owner confirmed **MPC-204** and the Sable's **3.0 L Duratec 24V V6**.
JQP4 / MP2-191 and LGA2 are catalog matches to the BIN identifiers, not
readings from the donor labels. The vehicle pages give the sources and
model-year discrepancies. A PCM engineering number is not a hardware code.

## EEC-V: six reset replays

**FACT (emulator).** Each fresh, unedited load reached its expected write
watchpoint with no illegal instructions or watchdog resets. The table records
the instruction that performed the write, not the next PC. The calibration ID
is the emulator's `identity.calibration`, not a file hash. Register values and
addresses are hexadecimal; instruction counts are decimal.

| Run | Image | KiB | Calibration ID | Writer | Word after write | Instructions | Plant replay |
|---|---|---:|---|---|---|---:|---|
| R1 | CRAJ0 AOL3 stock | 256 | `7755a0f9c36527cb` | `8:243B` | `CE = 95EA` | 9,937 | Yes |
| R2 | BWAK3N2 stock | 216 | `0233d5ba1598f3d4` | `8:23C7` | `82 = B1B8` | 9,245 | Yes |
| R3 | BWAK3N2 race B | 216 | `207fb3a2817a9c93` | `8:23C7` | `82 = B1B8` | 9,245 | No |
| R4 | BWAK3N2 race run | 216 | `2ad0327c8caad412` | `8:23C7` | `82 = B1B8` | 9,245 | No |
| R5 | BWAK3N2 full export | 256 | `f10b0aaf5a223e50` | `8:23C7` | `82 = B1B8` | 9,245 | No |
| R6 | ODAL1FA stock | 216 | `968d52029ac206e0` | `8:23DE` | `CC = AAFC` | 8,591 | Yes |

Follow the [reset procedure and per-image selectors](8065-image-checks.md#reset-observations)
with `eec-bench --no-ledgers` and no adjacent ledger. Use compact bank order
`[0,1,9,8]` with short bank 1 for R2, R3, R4 and R6. Let the bench detect the
full layouts for R1 and R5. The selector bytes were `04` (R1), `06` (R2 to R5)
and `08` (R6). A shared reset result does not make the four BWAK exports
interchangeable. In particular, do not apply R2's plant result to R3, R4 or R5.

## Stock plants: regression and simulated load

**FACT (targeted tests).** 127 passed, 0 failed, 0 ignored: 85 plant and
bench tests plus 42 definition tests. This is not a full workspace run.
The CRAJ0 suite also checks
that the AOL3 profile rejects LAQ2 as a different calibration. LAQ2 is a
negative control, not a fourth validated plant.

| Suite | Passed | What the checks cover |
|---|---:|---|
| [charge_plant](../../emulator/tests/charge_plant.rs) | 48 | Selection, sector timing, loads, feedback and rejection of the old V6 geometry |
| [defs_files](../../emulator/tests/defs_files.rs) | 42 | Definition inventory, parsing and model resolution |
| [charge_aol3](../../emulator/bench/tests/charge_aol3.rs) | 9 | Image and clock guards, foreground fill, speed and input steps |
| [charge_bwak](../../emulator/bench/tests/charge_bwak.rs) | 11 | V6 selection, converter response, feedback and expiry |
| [charge_odal](../../emulator/bench/tests/charge_odal.rs) | 15 | Speed clears, charge timing, source selection and restart |
| [charge_v8](../../emulator/bench/tests/charge_v8.rs) | 2 | Both V8s under load, including alternate and copied charge |

**FACT (simulated runs).** With the default [dynamometer experiment](charge-campaign/README.md),
all three runs reached their requested publication counts with feedback active.
All 162 completed sectors were checked. A publication is a controller write;
a sector is a mechanical interval. These counts need not match.

| Image | External engine definition | Accepted / requested writes | Sectors checked | Final modeled rpm |
|---|---|---:|---:|---:|
| [R1 AOL3](CRAJ0/charge.md) | 4.6 L DOHC 4V V8 | 64 / 64 | 62 | 1,602.60 |
| [R2 BWAK3N2](BWAK3N2-observations.md) | 3.0 L Duratec 24V V6 | 46 / 46 | 41 | 2,184.19 |
| [R6 ODAL1FA](ODAL1FA-observations.md) | 5.4 L SOHC 3V V8 | 64 / 64 | 59 | 2,049.32 |

**INFERENCE / UNKNOWN.** The [air-mass scale](8065-charge-scale.md), clock
assumptions and test-cell parameters affect the projections. These are not
measured engine speeds or torque. A successful replay does not establish
donor hardware identity, wiring, or complete strategy coverage. See the
[SAD and connector evidence limits](sad-4.14/README.md).

### Reproduce the plant checks

From the repository root, export `AOL3_ROM`, `BWAK3N2_ROM` and `ODAL1FA_ROM`
as absolute paths to local, unedited R1, R2 and R6 images, respectively.
Keep the repository's CRAJ0 AOL3 and LAQ2 fixtures available as well.
This run used Rust 1.101.0 and Python 3.14.8. The dyno driver needs Python
3.11 or later. The explicit ignored-test flag enables the local-image checks.

```sh
cargo test --manifest-path emulator/Cargo.toml --release --locked \
  -p eec-emu -p eec-bench --test charge_plant --test charge_aol3 \
  --test charge_bwak --test charge_odal --test charge_v8 --test defs_files -- --include-ignored
cargo build --manifest-path emulator/Cargo.toml --release --locked -p eec-bench
driver=research/09-calibrations/charge-campaign/run-dyno.py
python3 "$driver" CRAJ0 "$AOL3_ROM"
python3 "$driver" BWAK3N2 "$BWAK3N2_ROM"
python3 "$driver" ODAL1FA "$ODAL1FA_ROM"
```

## EEC-IV: SHO X2J static comparison

The original `SHO-X2J.bin` came from the 1993 Ford Taurus SHO. The stock reference was obtained separately.

**FACT (file comparison).** Both 8061 images are 56 KiB, mapped at
`2000–FFFF`. The self-test at `38C5` sums 24,576 little-endian words
from CPU `2000` through the word at `DFFE`. The final 8 KiB are excluded.
Neither file was executed in the plant tests.

| Image | Word sum modulo 65,536 | Interpretation |
|---|---|---|
| `X2J_Josh.bin` | `0000` | [SHO NUT stock reference](http://www.shonutperformance.com/TwEECer.htm) used for the ten disassembly passes; third-party provenance |
| `SHO-X2J.bin` | `FFD8` | Comparison image, not the stock baseline. Its identical backup is not another calibration. |

Only five bytes differ, at CPU `C1EE`, `C7CC`, `CC72`, `CC74` and `CDDA`.
All are low bytes. Reference minus comparison totals `0028`, accounting
for the full residue. This does not establish why the bytes differ.
To repeat with GNU tools, set `X2J_REF` and `X2J_COMPARE` to the respective
local paths. A `cmp` exit status of 1 means the files differ as expected.

```sh
for image in "$X2J_REF" "$X2J_COMPARE"; do
  od -An -v -tu2 --endian=little -N 49152 "$image" |
    awk '{for (i=1;i<=NF;i++) s+=$i} END {printf "%04X\n",s%65536}'
done
cmp -l "$X2J_COMPARE" "$X2J_REF" | awk '{printf "%04X\n",$1+8191}'
```

## Earlier flash-mode comparison: static only

These five inputs belong to a separate study. None was rerun for this
report. Four were classified as loader captures; the fifth was an
application comparator. No live programming or hardware test is claimed.

| Input | Prior observation |
|---|---|
| BWAK3, MP2-191 | Distinct loader family, separate from the BWAK3N2 application exports |
| CRAID, MLC-4A1 | Shared two matching code regions with FEAI0 and ETV-735 |
| FEAI0 Continental, MLC-431A | Shared regions did not imply identical full captures |
| ETV-735 | Partial 50 KiB capture; no coverage beyond its end |
| FHAF8V2 Sable | Application layout, not a verified fifth loader |
