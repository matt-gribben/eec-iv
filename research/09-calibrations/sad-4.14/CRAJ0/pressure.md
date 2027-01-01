# CRAJ0 AOL3 | AD7 pressure and EGR feedback

**FACT:** Changing only AD7 changed the calculated pressure, not the reported EGR flow. The stock simulation used the same 1200 rpm input setting and fixed meter input in all four runs. Each run stopped after 32 completed background EGR calculations, counted immediately after the EVR status store at 8:661F.

## What changed

The first calculation used the previous scan. The next two saw the new sample at 0152, but the crank and first-PIP flags held the filter at 0142. New filter results began on calculation four. The following numbers are derived endpoint measurements in integer counts, not pressure units.

| AD7 setting | Final raw and filtered words | Final computed pressure at 146A | Reported mass at 1474 |
|---:|---:|---:|---:|
| 320 | 20480 | 2106 | 0 |
| 512 | 32768 | 5620 | 0 |
| 704 | 45056 | 9134 | 0 |

**FACT:** A fourth run changed AD7 every eight calculations, first down, then up to the original setting. The filtered pressure followed both directions. The transfer at 8:62F0 uses a negative multiplier, then reverses the sign at 8:62FD. ODAL1FA at 9:4A42 and BWAK3N2 at 9:408B instead use a positive multiplier. Intermediate rounding makes these sequences noninterchangeable.

## Why the reported flow stayed zero

- **FACT:** At 8:631A the closed-valve timer exceeded its threshold on every calculation. The branch at 8:631E skipped the forward flow lookup and retained the zero result. The separate pressure-error path was inactive. Both the filtered rate at 1477 and the halved result at 1476 stayed zero.
- **FACT:** The driver cycled independently. Each run completed 166 two-slot index wraps. A nonzero slot identifier did not imply a nonzero EVR command. The status pair copied from 0075 stayed zero.
- **INFERENCE:** The software paths support a differential-pressure EGR interpretation. In the inactive feedback arm, CRAJ0 subtracts the two scaled pressures without the final negation found in the other two listings. This is a static comparison, not an observed control response.
- **UNKNOWN:** The physical pressure conversion, delivered gas flow, electrical driver health, active feedback sign at the valve and diagnostic completion were not established.

The supplemental x4-pressure.dir adds 34 reached instruction labels for this AOL3 build. SAD 4.0.14.3 preserved the matched instruction and data rows, direct transfers, skips and fill spans. No calibration or firmware edits are included.
