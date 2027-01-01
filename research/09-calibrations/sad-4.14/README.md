# SAD 4.14: stock 8065 cross-checks

These are additive names and evidence for three specific inputs, not replacement software or complete ledgers. The matched disassemblies, comments, images and raw observations are deliberately not in this repository. The three 104-position connector indexes include disputed and unused positions, not 312 proven electrical connections.

## Where to start

| Image | Ford wiring and candidate join | SAD evidence | Timing and charge |
|---|---|---|---|
| CRAJ0 AOL3 | [C294](CRAJ0/hardware-interface.md), [cavity map](CRAJ0/pin-map.csv) | [Six passes](CRAJ0/CRAJ0-research.md) | [PIP return](CRAJ0/pip-return.md), [charge](../CRAJ0/charge.md) |
| [2003 Ford F-150](../ODAL1FA/README.md), ODAL1FA 5.4 L 2WD automatic | [C175](ODAL1FA/hardware-interface.md), [cavity map](ODAL1FA/pin-map.csv) | [Six passes](ODAL1FA/ODAL1FA-evidence.md) | [PIP return](ODAL1FA/pip-return.md), [charge](../ODAL1FA-observations.md) |
| [2003 Mercury Sable](../BWAK3N2/README.md), BWAK3N2 stock | [C175, 2000/2001 Taurus comparison](BWAK3N2/hardware-interface.md), [cavity map](BWAK3N2/pin-map.csv) | [Six passes](BWAK3N2/research.md) | [PIP return](BWAK3N2/pip-return.md), [charge](../BWAK3N2-observations.md) |

**Evidence boundary:** A Ford drawing supplies a circuit endpoint for the cited application. SAD supplies a candidate software path. A bench hit demonstrates execution in the simulator. None alone proves the board net or driver polarity. Preserve the CRAJ0 tank-sensor discrepancy, the ODAL1FA two-valve diagram versus three-valve simulation, and the BWAK3N2 ignition topology alternatives. The [simulated load experiments](../charge-campaign/README.md) use the requested test engines, not a change of donor identification.

## Using the supplements

Use a working copy of the matching SAD commands and comments. Append the matching [CRAJ0](CRAJ0/CRAJ0-overlay.dir), [ODAL1FA](ODAL1FA/ODAL1FA-overlay.dir) or [BWAK3N2](BWAK3N2/BWAK3N2-new-symbols.dir) six-pass overlay once. Then append the following files in order from **that same image directory**. Do not append overlays to an already consolidated file.

- **X1, `switch-ratio.dir`:** [The catalyst switch-count algorithm](switch-ratio.md) and its different flag layouts.
- **X2, `x2-pip.dir`:** The strategy's PIP loss, speed clear and recovery sites in the timing notes.
- **X3, `x3-air.dir`:** [Secondary-air dispatch](air-dispatch.md), including the status-only branch and a reproducible arrival-counter check.
- **X4, `x4-pressure.dir`:** [CRAJ0](CRAJ0/pressure.md), [ODAL1FA](ODAL1FA/pressure.md) and [BWAK3N2](BWAK3N2/pressure.md) pressure acquisition, filter eligibility, reported flow and feedback.
- **X5, `x5-oxygen.dir`:** [CRAJ0](CRAJ0/oxygen.md), [ODAL1FA](ODAL1FA/oxygen.md) and [BWAK3N2](BWAK3N2/oxygen.md) signed samples, task handoff and diagnostic reports.

Run SAD 4.0.14.3 with the stock stem, check the message file for rejected commands, and compare the ordered addresses, displayed bytes, fill ranges, instruction classes and direct control operands with the unannotated working pair. Pseudocode and labels can change; the bytes and branch destinations must not. Indexed references do not always render an accepted RAM symbol in the pseudocode. A ROM-bank prefix can also be the executable start rather than the following opcode.

The first two passes addressed acquisition and routine/consumer identification. The next four covered catalyst, secondary air, oxygen sensing/heaters and EGR or associated diagnostics. The supplements preserve existing symbols and annotate only reviewed sites. They do not prescribe changes to monitor behavior.

## Baseline identity

The following SHA-256 values identify the exact SAD command files before any of the supplements. The paired comment files must be retained. Identical catch-code text does not make these addresses valid for other exports.

| Input | Command file SHA-256 | Ordered rows | Explicit bytes plus compressed fills |
|---|---|---:|---:|
| CRAJ0 full | `f28052dd6b5f26df3d00cf74a42948729872418db11cb50ea333954ca873c138` | 61,535 | 229,376 |
| ODAL1FA compact | `de253d5ac87d1d8f9fb7afb9e85934d82359f0c0952edbeeed30596635efd49d` | 62,827 | 221,184 |
| BWAK3N2 compact | `68f4b69e7851ce2d7ad6222c97bbeb0b0e91cc772333386da7a8bb33ffe8b450` | 65,375 | 221,184 |

The full CRAJ0 input includes four 8192-byte regions below the banked ROM window. The displayed-byte test does not claim to decode those regions. For the compact inputs the file order is 0, 1, 9, 8 with bank 1 short. See [bank and export checks](../8065-image-checks.md) before assuming a file offset.

## Interpreting an AD7 change

**FACT, X4:** At the tested settings, a raw AD7 change reached all three images. The selected words, update events and consumers were different. None of the three observations demonstrated regulation of a physical valve.

| Image | Raw to filtered | Pressure | Flow decision | Consequence observed |
|---|---|---|---|---|
| CRAJ0 | 0152 to 0142 | 146A | 8:631E | After the startup hold, input reversals moved pressure in both directions. Reported mass at 1474 remained zero. |
| ODAL1FA | 019C to 0192 | F104 | 9:4ABC | Filter updates occurred at a different rate from scan completion. F10E remained zero. |
| BWAK3N2 | 0386 to 125C | 1258 | 9:40BC | The normal startup could hold the previous filter while 0386 changed. With delayed timing the filter moved, but 1254 stayed zero. |

The closed-time comparison selected the no-flow arm in each test. These are addresses, not values from a pressure transfer table. The feedback error arithmetic also differs: compare CRAJ0 8:63C5 against the extra sign reversals in ODAL1FA 9:4BD5 and BWAK3N2 9:416C. That is a **static** difference, not observed reversal of a physical actuator. See the supplied CRAI8 strategy book, PDF pp. 1672–1676, and the three X4 notes for their specific conditions.

## Which oxygen sample did the report use?

**FACT, X5:** On all three images the external converter's commands 2 and 3 fed the two logical front channels; 4 and 5 fed the rear. The reported byte used a previously processed value. The current front calculation itself read a saved signed pair from the fixed-rate task. The rear calculation instead used the raw main scan. Bit 5 selected the sign in the exercised conversion; the later nonnegative result can hide that distinction.

| Image | Front fixed pair | Background front signed pair | Background rear signed pair | Empty queue observation |
|---|---|---|---|---|
| CRAJ0 | 13B2/13B4 | 0166/0168 | 016A/016C | Clear path at 0:236F, no transfer |
| ODAL1FA | F068/F06A | 01B0/01B2 | 01B4/01B6 | 8:D594 visited with equal offsets |
| BWAK3N2 | 0634/0636 | 03A0/03A2 | 03A4/03A6 | 8:F852 visited with equal offsets |

To test a disagreement, record the incoming tag, the fixed-task write, both background signed stores, the nonnegative result and the next report. A last-writer sample alone misses the double write. An input step between tasks can affect the rear a pass earlier than the front. Neither a universal delay in milliseconds nor an active catalyst test follows from these windows. Compare the supplied CRAI8 book, PDF pp. 1292–1294 and 1333–1334; the channel addresses above are from the respective images.
