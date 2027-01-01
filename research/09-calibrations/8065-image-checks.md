# 8065 image checks: compact and full exports

These observations identify individual exports, not interchangeable ledgers. Addresses
and register contents are hexadecimal. The calibration column is the emulator's
`identity.calibration`, not a file hash. No image or trace is needed to run the
[layout tests](../../emulator/tests/eec_dis_layout.rs).

## Reset observations

**FACT.** Independent loads using the session at `b9ca1f83` with no ledgers, no
plant and no edits. Each run stopped at the first matching word write to the
timing pointer. A breakpoint **at** the writer is too early to read the result.

| Run | Image | KiB | Calibration | Selector | Writer | Register after write |
|---|---|---:|---|---|---|---|
| R1 | CRAJ0 AOL3 | 256 | 7755a0f9c36527cb | 1:2714 = 04 | 8:243B | CE = 95EA |
| R2 | BWAK3N2 stock | 216 | 0233d5ba1598f3d4 | 1:2524 = 06 | 8:23C7 | 82 = B1B8 |
| R3 | BWAK3N2 race B | 216 | 207fb3a2817a9c93 | 1:2524 = 06 | 8:23C7 | 82 = B1B8 |
| R4 | BWAK3N2 race run | 216 | 2ad0327c8caad412 | 1:2524 = 06 | 8:23C7 | 82 = B1B8 |
| R5 | BWAK3N2 full export | 256 | f10b0aaf5a223e50 | 1:2524 = 06 | 8:23C7 | 82 = B1B8 |
| R6 | ODAL1FA | 216 | 968d52029ac206e0 | 1:25AA = 08 | 8:23DE | CC = AAFC |

**FACT.** R2 through R5 share a reset fingerprint, but the code walk gives
`v4-97cd14d271992419` for R2 and `v4-54fc0fdc6a90ce38` for R3 through R5.
At 1:3E06 the R5 byte differs from all three compact exports. Treat R5 as its
own calibration, not as padding around R2, R3 or R4. The walk alone does not
establish which differences are executable code.

**FACT.** At pointer offset +06 the word is 3800 in R1, 0010 in R2 through
R5 and 4800 in R6. **UNKNOWN:** the BWAK timer conversion cannot be obtained
by applying the [AOL3 Q16 interpretation](CRAJ0/technical-notes.md#timer-scale-and-scheduling)
at that offset. Confirm the consumers first. A session's `states_per_second`
describes the host model, not the physical module's oscillator.

## Repetition

Run `eec-bench --no-ledgers` on an unmodified local copy without a neighbouring
ledger. For R2, R3, R4 and R6 the compact slots are 0, 1 (48 KiB), 9, 8.
For R1 and R5 omit both layout fields and verify detection of 0, 1, 8, 9.
Check the calibration identity before proceeding. Example for R2:

```jsonl
{"cmd":"load","path":"compact.bin","bank_map":[0,1,9,8],"short_bank":1}
{"cmd":"inspect","addr":"1:0x2524"}
{"cmd":"watch","addr":"0x82","len":2,"on":"write","condition":"R82==0xB1B8"}
{"cmd":"run","instructions":100000}
{"cmd":"eval","expr":"R82"}
```

Require a watchpoint stop and verify its writer as well as the evaluated
word. The instruction limit is a safety bound, not the observation point.
Use the selector, register and value in the corresponding row for the other
loads. These are reset observations only, not validation of engine operation.

For R1, see [AOL3 foreground charge and the background copy](CRAJ0/charge.md).
For R2 through R5, see [BWAK3N2 charge selection and publication](BWAK3N2-observations.md).
For R6, see [ODAL1FA input, charge and monitor checks](ODAL1FA-observations.md).
For the shared arithmetic and independent scale checks, see
[Metered air, selected fill and background flow](8065-charge-scale.md).

## Checking a PC outside the static walk

**FACT (O2 to O6, reset state).** Load each image separately with the
settings below. Use [operands](../../emulator/bench/README.md#operands)
on the banked PC, not the address of its data. For example:

```json
{"cmd":"operands","addr":"8:0x67A9"}
```

| Images | In the walk | Outside the walk, explicitly decoded |
|---|---|---|
| O2 to O5, BWAK3N2 | 0:4FE7 writes 0156, 0:50EC reads it, 0:50F7 divides by 1:32D0 | 8:67A9 writes 0156; 8:6A74 writes 012A |
| O6, ODAL1FA | 0:50E1 writes 10BA | 9:B274 reads 10BA; 9:B27D and 8:80D5 divide by 1:2DEA |

All 24 explicit queries resolved their operands without advancing the
machine. These were **static checks**, not additional executions. See the
individual notes for the independent runtime watches and the
[AOL3 comparison](CRAJ0/charge.md#three-consumers-two-times-of-sampling)
for a case where a site outside the walk had a nonzero execution count.

## Timer consumers and nominal rates

**FACT (T1 through T6).** Using the same numbering as R1 through R6, each
image was loaded afresh without ledgers. Two-byte read watches on the two
delay words identified the following readers. Offsets are hexadecimal;
tick counts are decimal. The repeated BWAK result is from four individual
loads, not a projection from the stock file.

| Runs | Short delay: word, ticks, reader | Longer delay: word, ticks, recurring reader | Initial long-delay reader |
|---|---|---|---|
| T1 AOL3 | 1:960A, 218, 0:2428 | 1:964C, 1750, 0:218B | 8:25D3 |
| T2 to T5 BWAK3N2 | 1:B20E, 250, 0:2F6E | 1:B256, 2000, 0:2F5C | 8:258D |
| T6 ODAL1FA | 1:AB22, 281, 0:2A5C | 1:AB6A, 2250, 0:2A4C | 8:25B3 |

The short request on AOL3 uses a [saved sample](CRAJ0/technical-notes.md#timer-scale-and-scheduling).
The BWAK and ODAL recurring requests add both delays to the live timer.
These are requested offsets, not measurements of interrupt intervals.

### BWAK elapsed-time conversion

**FACT (D2 through D5).** In all four images the selected record's divisor
is at **+30**, not +06. The word at 1:B1E8 is 31250 decimal. At 8:2DE2
through 8:2DFE the routine samples the timer, checks that its upper byte
did not change, subtracts the saved reference, shifts the delta left seven
bits and divides by that word. The quotient is stored at 01AC by 8:2E02.
The remainder is rounded back to ticks by adding 64 then shifting right
seven before the reference is updated at 8:2E13 and 8:2E17. Discarding
this correction would lose fractional time between updates.

The accumulator at 125E is updated at 8:2E55. Its short index DE means
−34 decimal relative to 1280 hex, not a positive DE hex. The routine
subtracts F000 hex when the sum reaches that threshold. Two successive
updates per image matched unsigned quotient, remainder and accumulation.
Those samples did not cross the wrap threshold.

**INFERENCE.** Reading the accumulator as 60 seconds in 1/1024-second
units accounts for the modulus (61440) and gives a timer rate of
`31250 × 1024 / 128 = 250000` ticks/s. This also gives independently
observed request words of 250 and 2000 ticks nominal durations of 1 and
8 ms. With the [8065 master timer](../../emulator/src/bus65.rs) counting
once per 32 states, the matching model rate is **8,000,000 states/s**.

**INFERENCE (comparison).** AOL3's 3800 hex and ODAL1FA's 4800 hex at
their respective +06 offsets correspond to 218750 and 281250 ticks/s if
read as Q16 ticks per microsecond. The corresponding model rates are
7,000,000 and 9,000,000 states/s. Each makes its own long delay 8 ms.
ODAL1FA uses the record at 1:AAFC, not 1:AA76. Do not generalize these
settings to another calibration or apply them as a universal default.

**UNKNOWN.** None of these checks measures an oscillator. The original
T and D runs used the unprofiled 5,000,000 states/s; those checks compare
integer operations and timer reads, not the host's conversion to seconds. Confirm
the physical rate independently before using these estimates as measured
time. No shared ledger changed.

### Reproducing the checks

Use the [bench debugger](../../emulator/bench/README.md#disassemble).
Clear breakpoints and watches between loads. For T runs watch both listed
words for reads and check the reader PCs, including the initialization
site. For D runs break at 8:2DFE and evaluate `R3E*65536+R3C`. Check the
word written at 01AC by 8:2E02 and R3E against the quotient and remainder
of this dividend divided by the inspected divisor. Check the 125E store
by 8:2E55, then repeat. Ignore initial RAM clearing by other writers.
Stop on errors rather than accepting an instruction limit as a hit.

### Checking a per-load clock

Use one of these independent [load requests](../../emulator/bench/README.md#load)
with the corresponding local file. Verify the calibration in the R table
and require `clock_source: "load"` and the expected `states_per_second`.
The second example applies separately to R2, R3 and R4, not R5.

```jsonl
{"cmd":"load","path":"aol3-full.bin","states_per_second":7000000}
{"cmd":"load","path":"bwak-compact.bin","bank_map":[0,1,9,8],"short_bank":1,"states_per_second":8000000}
{"cmd":"load","path":"bwak-full.bin","states_per_second":8000000}
{"cmd":"load","path":"odal-compact.bin","bank_map":[0,1,9,8],"short_bank":1,"states_per_second":9000000}
```

**FACT (CT1 to CT6, CD2 to CD5).** Compared the same bench build with
and without the explicit rate, starting from each image's reset without
a plant, ledger or timed input. CT1 and CT6 each stopped on 21 short
and three long reads. CT2 to CT5 each stopped on ten short and two long
reads. CD2 to CD5 each stopped at the divide and the two stores twice.
All 120 paired stops matched in cause, PC, instruction count and elapsed
states. All eight quotient, remainder and accumulator checks matched.
For each endpoint, `info.time_s` agreed with `info.states / states_per_second`.

**Limit.** This comparison checks time accounting on these paths. A
time-based stimulus at a different state rate can change when the ECU
observes an edge. Do not rescale a previous stimulated run in place.
