# CRAJ0: AOL3 timing and interrupt dispatch

The stock [AOL3 image](./roms/AOL3.BIN) requests a foreground event **218 ticks after a saved sample**, but schedules periodic background work **1,750 ticks after a fresh timer read**. The requested delays are not intervals measured between interrupts. Addresses below are hexadecimal `bank:offset`; RAM and register addresses are unbanked. Counts and phases are decimal.

## Timer scale and scheduling

**FACT (ROM and reset trace).** The selector at `1:2714` is `04`. The code at `8:2410..243B` chooses the row at `1:95EA`; register `CE` held `95EA` in both [reset runs](./sources.md#reset-runs). The Q16 conversion at `0:3BE3` uses the word at row offset `+06`: `1:95F0 = 3800`. This gives `0x3800 / 65536 = 0.21875` ticks per microsecond, or **218,750 timer ticks/s**.

| Request | Calibration word | Time reference and command | Programmed delay |
|---|---|---|---:|
| Foreground | `1:960A = 00DA` | `0:22AD` saves the clock in RAM `018C`. At `0:2425..242D`, the code adds 218 to that sample and issues `96`. | 996.571 µs |
| Periodic background | `1:964C = 06D6` | `0:218B` adds 1,750 to the live clock. At `0:2190` the code issues `9F`. | 8.000 ms |

**FACT (10M reset run).** Every one of 12,153 foreground and 1,518 background commands matched its own reference modulo 65,536. Consecutive visits to the command sites were 218 to 228 and 1,751 to 1,762 ticks apart, respectively. Comparing the foreground command to the previous match time would test the wrong reference.

**INFERENCE (AOL3 emulator setting).** The [8065 timer model](./sources.md#pinned-sources) counts once per 32 machine states. Matching the calibration requires `218750 × 32 = 7000000` states/s, equivalent to 21 MHz at three crystal clocks per state. For the same 17,088,881 states in the 2M run, the 5,000,000 states/s default reports 3,417.8 ms instead of 2,441.3 ms. That is a 40% difference in reported duration, not in executed instructions.

**UNKNOWN.** No oscillator or pin timing was measured on hardware. Confirm the physical clock independently and check LAQ2's own selector and row before applying an AOL3 rate to the shared ledger.

## Foreground phases

**FACT (10M reset run).** Read the low nibble of `R62` after the increment at `0:2858`. The trace excludes four initialization calls before the first increment. Each count is a visit to a code address, not necessarily a completed peripheral transaction.

| Entry | Phase values observed | Visits |
|---|---|---:|
| `0:2866` (POD) | 0, 4, 8, 12 | 3,038 |
| `0:2C72` (SCCD) | 2, 6, 10, 14 | 3,038 |
| `0:28DB` (DUCE) | 0, 8 | 1,519 |
| `0:2AF0` (DARC) | 4, 12 | 1,519 |
| `0:2949` (torque modulation check) | 0 | 759 |
| `0:2D24` (common exit) | All 16 | 12,153 |

For example, initialization reaches `0:2AF0` and `0:28DB` before the phase loop. In the loop those two entry points alternate on different phases. Counting initialization as phase 0 would incorrectly put DARC in the phase 0 group.

## Interrupt dispatch

**FACT (ROM and isolated dispatch test).** Banks `0`, `1`, `8` and `9` each have 40 little-endian vector words at `2010..205E`. The pointers select local jump stubs. Following the jump, including any bank override, gives the same destination for a given slot in all four banks. Of the 40 slots, 24 point through stubs to `1:9894`.

| Slot (hex) | Vector offset | Destination after the local stub |
|---|---|---|
| `00` | `2010` | `0:48DA` |
| `07` | `201E` | `0:4903` |
| `1E` | `204C` | `0:22AC` (foreground) |
| `27` | `205E` | `0:2150` (periodic background) |

**Disassembly boundary.** The pointer at `1:2010` reads `9814`. The five words at `1:980A..9812` finish the transmit descriptor pointer table: `90FE 9106 910E 9114 911C`. Start decoding at `1:9814`: `10 00 E7 C1 B0` selects bank 0 and jumps to `0:48DA`.

**FACT (isolated test only).** Slots `00..07` converge at the call at `0:4913`. All 32 bank/slot combinations reached `0:474F` with `R58` equal to the zero-based slot. The unstimulated 10M run never reached that PC. The [isolated test](./sources.md#isolated-dispatch-test) checks channel dispatch, not physical firing order, injector pulses or a running engine.
