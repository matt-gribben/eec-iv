# V8 charge: when equal words describe different calculations

The plant uses the foreground publication. The background copy describes
an earlier read; neither its store nor the later flow calculation supplies
another cylinder. The two clocks remain distinct even when all the words
are equal. These are observations in simulation, not physical test results.

## Evidence for the external definitions

**FACT, V8-C (full AOL3 only).** Watch the candidate words from reset.
The initial clear is not a calculation. Confirm each two-byte store with
`operands`, and check the next PC before any interrupt entry.

- **Crank:** 0:7838 to 0:783C prepares 02AA, first at state 187896.
  At 0:4009, 9A.7 takes priority.
- **Alternate:** 0:7DA7 to 0:7DAB prepares 02A8. With 9A.7 clear
  and AB.0 set, 0:400F takes this value.
- **Normal:** 0:4001 to 0:4005 prepares 029E. The observed stock
  fallback at 0:402D takes that value. See [F1 to F3](CRAJ0/charge.md#foreground-selection)
  for the switch conditions. All three converge at 0:4031.
- **Saved:** 0:79B3 reads 01A0 into R46; 0:79B6 stores to 019E.
  The first observed pair completed at 192158 and 192162. The
  saved value was 2097 with no preceding publication. 0:7B2C
  consumes the saved value, not the newest foreground word.

**FACT, V8-O (compact ODAL1FA only).** The read at 8:3533 takes
10BA into R46. The store at 8:3537 writes 10BC and falls through to
8:353B. The first read and store completed at 214090 and 214102.
Here too, the initial copy of 2097 preceded the first foreground
publication at 0:50E1. Do not associate this copy with the earlier
preparation of 075C at 8:33B5. [O8](ODAL1FA-observations.md#the-background-copy-and-flow-are-separate-events)
describes the separately sampled flow.

**FACT, interrupt control.** In V8-C with 1200, feedback, constant
200 N m and no input change, break at 0:7DA7 after publication 44.
The store took seven states, followed by 21 for vector entry. The
breakpoint at 0:7DAB was reached 991 states after entry. Publications
45 through 48 used the calculation at state 5543686, not 5544698.
The [regression](../../emulator/bench/tests/charge_aol3.rs) checks
the return delay separately. The equivalent [O4 control](ODAL1FA-observations.md#an-alternate-estimate-can-span-many-foreground-writes)
has a different store duration and return delay.

## Comparison on the same dynamometer

**Method.** Use the [V8-C](CRAJ0/experiment.json) or
[V8-O](ODAL1FA/experiment.json) load in a fresh session without
ledgers. Bind the matching charge and engine definitions before the
initial run. Append either the local `shaft.toml` or the shared
[programmed brake](v8-brake.toml) to that strategy's `cell.toml`.
The latter interpolates linearly between knots; only the knots follow
`200 * (rpm / 3000)^2` N m. The commanded load is held
for one 90 degree sector. The existing 1 kg m² test inertia, temperatures,
combustion assumptions and 50 ms publication policy are unchanged.

Use each plan's input sequence with a 1200 or 3000 rpm seed, four
pulses per turn and seven periods high to one low on the sync input.
Run both fixed timing and feedback. After the eighth publication,
set external channel 1 to 16384, 24576 or 32768 counts. Compare at
64 completed foreground writes per run, not equal elapsed times.
Watch the saved word and log the reader, writer and following PC
from boot. Join by the latest publication at the read. Read
`charge_sectors` every eight writes, retaining each sector number once.
For work, integrate brake and load torque over angle and compare their
difference with the change in kinetic energy, including partial travel.

**FACT, simulated results.** Each profile had 24 runs and 1536
observations. Sixty-four reads of one repeated value are not 64
independent calculations. Counts below are observations at publications.

| Observation | V8-C | V8-O |
|---|---:|---:|
| Copy still from startup, no matching publication | 84 | 72 |
| Different live and saved words, including startup | 487 | 1389 |
| Equal words, different publication times | 1049 | 147 |
| Of those, different calculation times | 912 | 102 |
| Same live and shaft-latched word, different calculation times | 190 | 24 |
| Completed mechanical sectors | 1557 | 1697 |

Two examples are covered by [local-image tests](../../emulator/bench/tests/charge_v8.rs).
With the programmed brake and 1200 seed, V8-C feedback stepped to 32768:
at write 16 both words were 4612, but the copy came from calculation
2744496 and the live value from 3060571. In V8-O with fixed timing and
16384, write 29 showed 5700 twice; the calculation times were 4495311
and 4962420. In both examples the model sector still used the earlier
publication.

**Model sensitivity.** With feedback and a step to 32768, the shaft
speeds at write 64 were as follows. These are projected rpm, not returned
controller estimates or dynamometer measurements.

| Run | Seed | Constant 200 N m | Programmed brake |
|---|---:|---:|---:|
| V8-C | 1200 | 1652.5 | 2245.4 |
| V8-C | 3000 | 3185.2 | 3169.6 |
| V8-O | 1200 | 2082.8 | 2522.2 |
| V8-O | 3000 | 3431.2 | 3376.3 |

With fixed timing, changing the brake did not change the observed
controller words, clocks or applied edges. The control runs with the
constant brake retained the prior model results. The comparison checks
mechanical sensitivity, not torque accuracy.

**Timing check.** For each stop, collect the new transitions from
`inputs.hsi_activity`, checking the total against the retained window.
Apply the original generator phase at handoff. Reconstruct crossing
times using squared speed versus angle and mean speed over the interval,
as in [O10](ODAL1FA-observations.md#reconstruct-both-simulated-timing-inputs-from-sector-angle).
For the unfinished sector use the difference between its brake and load
torques divided by inertia. Round up once from the shaft origin.
All 1626 shaft-driven transitions in the programmed-brake feedback
cases agreed in model state and polarity: 714 crank and 90 sync on
V8-C, 726 crank and 96 sync on V8-O. These counts exclude seed edges.

**INFERENCE and UNKNOWN.** The V8 families, Q22 pound scale, speed scale,
timing waveforms and dynamometer conditions retain the qualifications in
the individual profiles. Neither head choice nor installed hardware is
proved by the selected word. Physical air mass, crank alignment, inertia
and road load require independent measurements. No new expiry rule is
inferred for a repeatedly selected estimate.

From `emulator/`, supply the local original images via `AOL3_ROM` and
`ODAL1FA_ROM` without adjacent ledgers. Run:

```sh
cargo test --release -p eec-emu --test charge_plant
cargo test --release -p eec-bench --test charge_v8 --test charge_aol3 --test charge_odal -- --include-ignored
```
