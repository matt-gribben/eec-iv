# ODAL1FA: input, charge and monitor checks

**BIN source:** [2003 Ford F-150](ODAL1FA/README.md), identified by the owner. The truck's model year does not resolve the difference between the two-valve wiring reference and the three-valve simulation.

Scope: [R6 only](8065-image-checks.md#reset-observations), calibration
`968d52029ac206e0`. All addresses and register names are hexadecimal;
arithmetic and counts are decimal unless marked otherwise. These are
unmodified-image simulations with no ledger or conventional plant. The
charge experiments specify their own optional models. The [9,000,000
states/s model](8065-image-checks.md#timer-consumers-and-nominal-rates) is
an inference. No pin assignment, physical speed, air-mass unit, shift
quality, emissions result or completed monitor follows from these runs.

## Cylinder-air model

The [external air model](ODAL1FA/charge.toml) is for R6 only. The 5.4 L,
three-valve V8 geometry is specified, not decoded. The count byte is
independently checked. See the [bench interface](../../emulator/bench/README.md#charge_plant-and-charge)
and the [scale derivation](8065-charge-scale.md#mass-scale-and-its-limits).

**FACT (air replay, V6).** On four independent loads, attach before
starting the [V6 diagnostic experiment](8065-charge-scale.md#what-the-strategy-actually-selected).
Read the model after each of the first 16 foreground stores. The model
accepted 64 publications, with 16 crank, 36 alternate and 12 normal.
At input 24576 on publication five the raw result was 4122, the speed
word 4799 and the computed Q15 ratio 17665. At that point using the
meter integral 2952 would give the wrong cylinder air.

**INFERENCE.** The model converts 4122 to about 0.446 g per induction.
The conversion assumes Q22 lb, not a measured mass. The pressure,
physical valve timing, torque and actual sequence of cylinder firings
do not follow from this test. These are air-model checks only.

## Charge-driven cycle experiment

**FACT (C6, simulation only).** Repeat V6 with the
[cycle request](../../emulator/bench/README.md#charge_engine) after each
air attachment. The four independent loads reproduced all 64 accepted
publications at the same states, sources, raw words, speeds and normalized
ratios. Sixteen had zero speed and generated no cycle. For the other 48
the fresh mass supplied to the existing closed-cycle solver agreed with
`raw × 0.45359237 / 4194304` kg, not the reference at 1:2DEA. This is
an implementation check of the [inferred scale](8065-charge-scale.md#mass-scale-and-its-limits),
not independent physical validation.

**INFERENCE (C6).** The requested head and displacement select the
[5.4 L engine definition](../../emulator/definitions/engines/ford-modular-5.4-sohc-3v.toml).
Its [family specifications](https://help.summitracing.com/knowledgebase/article/SR-05467/en-us)
give bore, stroke, rod, compression and mechanical order. They do not
identify an image or prove the injector channel order. The simulation
uses a 0.5 degree integration step and [prescribed cell conditions](ODAL1FA/cell.toml).
Gross work covers IVC to EVO. The reported all-cylinder mean torque
subtracts pumping and [example friction](https://x-engineer.org/mechanical-efficiency-friction-mean-effective-pressure-fmep/).
The pressures set pumping loss only, not mass. Cam angles, burn parameters
and friction are placeholders, not fitted to the result.

**UNKNOWN.** No measured cylinder pressure, crank phase, actuator fuel,
spark, cam phasing or torque here. Input sweeps are diagnostic comparisons,
not necessarily mutually consistent steady operating points. The 50 ms
age cutoff is an experiment policy, not a decoded firmware timeout.

## Open-loop loaded shaft

**FACT (S6, simulation only).** Repeat C6 with the [shaft section](ODAL1FA/shaft.toml)
appended to the cell, then repeat on fresh loads with only the resisting
torque changed from 200 to 400 N m. See the [command example](../../emulator/bench/README.md#optional-loaded-shaft).
All 128 sampled publications matched the respective C6 raw charge, time,
source, speed and load ratio. There were 32 waiting observations and 96
rotating observations. In 34 of the latter the latest raw charge differed
from the one already latched. Substituting the new word retroactively
would give different work. The larger load reduced final shaft speed in
all four comparisons without changing the controller's input waveform.

**INFERENCE (model).** One assumed even-fire sector covers 90 crank
degrees. The projected speed follows angular acceleration equal to net
torque divided by inertia. Over a sector, the equivalent all-cylinder
brake torque times the sector angle in radians gives one cylinder's net
work. The energy check is final minus initial kinetic energy equal to
brake work minus load work, including partial sectors. There is no extra
factor of eight. The 1 kg m² combined inertia and the two brake loads are
explicit experiments, not measured engine or drivetrain parameters.

**UNKNOWN.** The [family redline](https://help.summitracing.com/knowledgebase/article/SR-05467/en-us)
only bounds the projection. No limiter, controller synchronization,
measured actuator response, engine start, sustained idle or load tracking
is implied. The original diagnostic generators still drive the image.

## Simulated timing feedback

**FACT (FB6, simulation only).** Repeat S6 with
[`charge_feedback`](../../emulator/bench/README.md#charge_feedback)
on HSI0 and HSI6 immediately after setting the second generator. Stop
at 0:50E1 and watch the write to 10BA returning at 0:50E5. Read
`charge` and `inputs` after each store. For all eight fresh loads,
the first four publications had zero speed. The fifth handed the
existing wave phases to the shaft. The first five raw words, states,
sources, speed readings and normalized ratios matched S6 in every case.

At matching publication numbers, not matching times, 66 of 128 speed
words at 0186 and 36 of 128 selected fills at 10BA differed from S6.
The selected source never differed. With converter channel 1 at 24576,
the 16th speed word was 5151 at 200 N m and 4459 at 400 N m, versus
4799 for both open-loop runs. The corresponding selected words were
5997 and 5700, versus 6059 for both controls. Each condition also ran
without stops after arming, using the same total executed instruction
count. All eight final charge and input reports matched the stopped runs.

**INFERENCE.** With the [quarter-rpm interpretation](8065-charge-scale.md),
the two controller estimates are 1287.75 and 1114.75 rpm. The respective
shaft projections were about 1371.08 and 1114.70 rpm. They need not
coincide: the model returns timing edges, not a speed word. This tests a
simulated path from selected cylinder air through mechanical work and
edge timing to the controller. It does not identify the speed filter.

**UNKNOWN.** Actual crank and sync waveforms, physical pin assignments
and absolute cylinder phase. The cycle still assumes fuel, combustion
and spark conditions rather than measuring controller actuator delivery.
The synthetic spin-up is not evidence of a start or sustained operation.

## Speed and fill run on different schedules

**FACT (SP6).** Use the FB6 test with 200 N m, channel 1 at 24576 and
the P2, P3 and P4 seed pairs below. For each, compare fixed generators
with explicit handoff in separate 0.5 s runs after seeding. Use log
points rather than delays to pair the following operations:

- At 0:3676 take the new 24-bit timestamp (005E high, 01D0 low word)
  and the saved one (076E high, 076C low word). After 0:3676 and
  0:367F, read the difference at 0:3684, before the history update.
  All 306 differences matched 00CE high and 018A low, including nine
  low-word wraps. An initial difference from zero is not a full period.
- At 0:3429 the pointer was 1:AB14, and at 0:342F the unnormalized
  numerator was 16875000. At 0:3444 the denominator in R3A:R38
  matched 00CE:018A. After the call to 8:2C75, compare R34 at 0:344F
  with 0186 at 0:3452. All 41 completed writes matched
  `floor(16875000 / ticks)` for the sampled intervals (1175 to 17758
  ticks). This is not a claim about the helper's zero, overflow or
  wider-divisor cases.
- At 0:50E5, 304 completed fills had the latest observed speed word
  or zero before the first update. In 62 cases the latest speed store
  was already more than 450000 states old. Do not use speed age for
  fill freshness. The optional [writer timestamps](../../emulator/bench/README.md#distinguish-speed-age-from-fill-age)
  preserve the distinction.

**INFERENCE.** At the [model timer rate](8065-image-checks.md#timer-consumers-and-nominal-rates)
of 281250 ticks/s and four input periods per revolution, rpm is
`281250 × 60 / (4 × ticks)`. The observed numerator is exactly four
times that coefficient, supporting quarter rpm independently of any
displacement or charge assumption. This is an interval calculation with
less frequent publication, not evidence of a particular smoothing filter.

**Independent check (SW6).** In the fixed P3 condition, a four-byte
read watch at 1:AB14 stopped first at 9:8F83 and 9:8F87, then at
0:3429 and 0:342C. The latter two read the low and high words in bank
1. Eight consecutive write stops at 0186 identified 0:344F. Last
writers of both bytes agreed. The same check identified 0:3676 for
018A and 018B, and 0:367F for 00CE. This does not exclude other paths.

## Limits of the loaded projection

**FACT (DUR6).** Repeat SP6 with 200 and 400 N m, each from a new
load. Observe every 100 ms for two simulated seconds after introducing
the generators. The samples are checkpoints, not transition times.
Of 240 observations, 61 had a different latest speed timestamp from
the one associated with the last fill. In 53, the raw speeds differed.
The same 50 ms fill-age limit was used throughout.

- **240 rpm seed:** all four shafts were stale by the 300 ms check.
  With fixed generators the image continued, delivering 31 fills by
  two seconds. With feedback it delivered two, then the model stopped
  generating edges. The nominal one-sector spacing here is 62.5 ms,
  already longer than the experiment's freshness budget.
- **1200 rpm seed:** at 200 N m both projections were still moving
  after two seconds. At 400 N m the open-loop shaft first reported
  stalled at the 1700 ms check. With feedback it first reported stale
  at 1800 ms. In that case publication 96 was the last, with speed
  word 1567. A later speed write of 1103 did not refresh the fill.
  The retained shaft value of about 200 rpm is the frozen projection
  at expiry, not evidence of continuing rotation or a physical stall.
- **3000 rpm seed:** both loads with and without feedback remained
  within the shaft model's running domain through two seconds.

**UNKNOWN.** The validity period of a real charge estimate during
cranking. Stale is a simulator policy, not a diagnosed ECU fault.
This sweep neither fits the freshness cutoff nor establishes stable
idle, actual load capacity or closed-loop fuel delivery.

## Distinguishing a late fill from a mechanical stop

**FACT (O6, simulation).** Repeat the loaded experiment from reset.
Use 180, 200, 225, 240, 250, 270, 300, 320, 360, 400, 450, 480,
600, 1200 and 3000 as generator settings. Scale the existing HSI6
widths to seven and one sectors of 135000000 / setting states.
Cross fixed and feedback with 200 and 400 N m and with the optional
`max_speed_age_ms = 50` present or absent. Leave the publication
budget at 50 ms. Request twelve successive 10BA watches per case,
allowing 400000 instructions each; a budget exit is not a write.

Each policy had 542 confirmed writes and 178 budget exits. All 60
paired shaft histories agreed. With the extra speed check there
were 92 stopped, 415 conditional and 35 speed-stale points. Nine
of the 35 still had a running shaft. All 341 crank selections per
policy dated to boot. In 220 of these the speed was positive and
no older than 450000 states while the crank calculation was older.
A crank estimate is not a speed timestamp.

- At fixed 300 the first rotating estimate came at state 3265202.
  With 200 N m, publication seven followed six by 450005 states:
  five too late. With 400 N m the same series of controller fills
  produced a zero-speed projection by publication six, before the
  overrun. With 200 N m feedback, write four arrived 1900 states
  after the projection expired; the fresh point did not reseed it.
- At 320 with 200 N m feedback, write four paired speed word 1279
  with age 609865. The extra rule withheld this point only. Both
  shafts completed two sectors at that observation and three by
  the next write, which again supported a point.

**INFERENCE.** The choice of validity window matters near one
publication per budget. A model cutoff is not a speed-clear command.
**UNKNOWN:** physical cranking torque, usable estimate lifetime and
the actual stall boundary. These are not recommended thresholds.

## Run the V8 experiment locally

The [recipe](ODAL1FA/experiment.json) contains bench requests, not an
image, recorded responses or a ledger. From `emulator/`, set
`ODAL1FA_ROM` to an absolute path to your unmodified 216 KiB R6 image
without an adjacent ledger. Keep the image outside the checkout.
The bench checks its command-log fingerprint at load. The separate
profile then checks strategy, calibration, clock and cylinder count.

Run the [integration test](../../emulator/bench/tests/charge_odal.rs) with
no image to check the request schema and refusal of an unrelated image.
With the environment variable set, include the optional stock comparison:

```sh
cargo test --locked -p eec-bench --test charge_odal
cargo test --locked -p eec-bench --test charge_odal -- --include-ignored
```

To see the numbers with a local image, build with
`cargo build --locked --release -p eec-bench`. This Bash example runs
the 200 N m, channel 1 = 24576 comparison. Set `feedback=false` to
repeat with S6 fixed waves instead of FB6. Each invocation starts a
fresh session. The JSON data goes through the normal bench interface.

```bash
set -eo pipefail
dir=../research/09-calibrations/ODAL1FA
feedback=true
jq -c --arg rom "${ODAL1FA_ROM:?Set ODAL1FA_ROM to the local compact image}" \
  --argjson feedback "$feedback" --rawfile profile "$dir/charge.toml" \
  --rawfile engine definitions/engines/ford-modular-5.4-sohc-3v.toml \
  --rawfile cell "$dir/cell.toml" --rawfile shaft "$dir/shaft.toml" '
  (.load + {path:$rom}),
  {cmd:"charge_plant",profile:$profile},
  {cmd:"charge_engine",engine:$engine,cell:($cell+"\n"+$shaft)},
  .stimulus[], (if $feedback then .feedback else empty end),
  .observe[], (range(.samples) as $n | .sample[])' "$dir/experiment.json" |
target/release/eec-bench --no-ledgers |
jq -ers '
  if any(.[]; .ok!=true or (.illegal//0)>0 or (.watchdog_resets//0)>0 or (.rejected//0)>0)
    then error("check the image, profile and bench responses") else . end |
  [.[] | select(.cmd=="charge")] |
  if map(.publications)!=[range(1;17)] or any(.[]; .fill==null or .fill.age_states!=0)
    then error("missing or late publication") else . end |
  if .[4].shaft.completed!=0 or .[15].shaft.completed!=11
    then error("unexpected sector count") else . end |
  (["write","source","raw","Q15","speed_counts","speed_age_states","shaft_rpm","sectors"],
    (.[] | [.publications,.fill.source,.fill.raw,.fill.load_q15,.fill.speed_raw,
            .fill.speed_age_states,.shaft.rpm,.shaft.completed])) | @tsv'
```

**FACT (local S6 and FB6 checks).** Both runs reach a normal fill of
4122 on write five. On write 16 the fixed and feedback cases give
6059 and 5997 respectively. The test checks the selector bits, source
word, published word and speed in RAM, verifies the last speed writer
after motion starts, and replays each command log in a new session.
By write 16 the shaft has completed 11 sectors, not 16 combustion events.
Blank initial speed ages and shaft readings mean no observed speed
completion or no motion yet, not a measured zero load.

## Reproducing the input conditions

**FACT (P0 to P7).** Use a fresh load for each condition. P0 and P1
have no stimulus and run for 2 million and 10 million instructions
respectively. P2 to P4 introduce two generators after 200000 instructions,
then run another 9800000. P5 to P7 repeat those three runs with HSI0 alone.
The limits here are **only** for comparison with previous emulator runs.
For the actual data flow below, stop on instructions and writes instead.

Example P3, using [eec-bench](../../emulator/bench/README.md#set_hsi_pulse)
with `--no-ledgers` and a local image without an adjacent ledger:

```jsonl
{"cmd":"load","path":"compact.bin","bank_map":[0,1,9,8],"short_bank":1,"states_per_second":9000000}
{"cmd":"run","instructions":200000}
{"cmd":"set_pip_rpm","rpm":1200,"pips_per_rev":4}
{"cmd":"set_hsi_pulse","pin":6,"high_states":787500,"low_states":112500}
{"cmd":"inputs"}
{"cmd":"run","instructions":9800000}
{"cmd":"info"}
```

| Paired run | HSI0 setting (RPM) | HSI0 half period (states) | HSI6 high / low (states) | HSI0-only control |
|---|---:|---:|---:|---|
| P2 | 240 | 281250 | 3937500 / 562500 | P5 |
| P3 | 1200 | 56250 | 787500 / 112500 | P6 |
| P4 | 3000 | 22500 | 315000 / 45000 | P7 |

P0 through P4 each reproduced the final banked PC and state count of
the corresponding reference run (00000 through 00004, observer on
[46409bf](https://github.com/matt-gribben/eec-iv/commit/46409bf1bdde8904061780a17e1556e27592a903)).
The HSI0-only controls differed in both measures from their paired runs
at all three settings. The earlier shorthand “PIP” included a second
signal. This is not evidence of identical intermediate execution or of
which physical sensor, if any, matches HSI6.

## From a changing raw word to selected charge

**FACT (F2 to F4).** Repeat the P2 to P4 stimuli, observing the first
12 passes each through 0:5040, 0:506C, 0:5071, 0:50AB and 0:50E1, then
the two-byte write to 10BA by 0:50E1. Distinguish these writes from
initialization by 8:246D and 8:21BE. Start after the store at 0:503C;
the base here is the **new** 0302, not the prior 10BA.

1. At 0:5040 sample 0302, 0304, 10B2, 10B6, 10BA, 1352 and 0756.
   The target at 0750 is twice 0304 less 10B2, limited to 0 through
   65535. Its store is at 0:5059.
2. Start at 0302 and move toward the target twice, using the same
   gain from 0756. At each step, let `d` be the absolute gap. If
   `d <= 1`, do nothing. Otherwise move by
   `max(1, floor(d * gain / 65536))` in the direction of the target.
   Compare R50 at 0:506C and 0:5071. The second result goes to 074E.
3. Compare R48 before the 0:50AB store with 0752 after it. All 36
   samples took the second result. **Static alternatives:** 0302 above
   1352 keeps 0302. Otherwise a second result below prior 10BA while
   10B2 exceeds 10B6 keeps prior 10BA. Otherwise the result is capped
   at 1352. The 36 samples do not validate these exceptions.
4. Verify the selected value before and after 0:50E1. R96 bit 7
   selects 075C (20 samples). Otherwise RAA bit 0 selects 075A
   (eight). Otherwise the stock selectors at 1:43E6 and 1:335E are
   both 01, selecting 0752 (eight). 0752 alone is not the final signal.

**FACT (Q2 to Q4).** Independent stops at 0:50B5, 0:50BB and 0:50DC
respectively, three observations each, followed by write watches on
10BA, confirmed each source. For example the first normal Q4 update
started at 3991 with target zero and gain 4541. The two steps produced
3715 and 3458; the published word was 3458. On the first alternate Q3
update 0752 was 4897 but the published word was 6059.

### Normalization is downstream

**FACT (N3 and N4).** In separate fresh P3 and P4 conditions, break at
9:B27D then 9:B287, or at 8:80D5 then 8:80DF. Compare the pre-divide
pair R42:R40 or R26:R24 with the charge read at 9:B274 or 8:80CC
respectively. Each dividend was the current 10BA times 32768. The
word at 1:2DEA was 7646. All four quotient and remainder pairs matched
unsigned integer division. The sites sampled different updates.

**Static boundary.** The result is `min(65535, floor(charge * 32768 / 7646))`.
An input of 7646 gives 32768. The first overflowing input is 15292;
the overflow branches at 9:B282 and 8:80DA substitute 65535. No live
overflow was observed in these four checks. The divisor is not a fill
sample. **UNKNOWN:** physical mass per count and the full upstream
derivation of the base, history, gains and alternate sources.

## Follow a converter change through the filter and the shaft

**FACT (O3).** Repeat P3 and P4, each under fixed or feedback timing,
at 200 and 400 N m. After selected write eight, set converter channel
1 from 24576 to 16384, 24576 (control), or 32768. With the same local
image and release build as above, run from `emulator/`:

```bash
dir=../research/09-calibrations/ODAL1FA
bash "$dir/run-step.sh" fixed 1200 16384 200
bash "$dir/run-step.sh" feedback 3000 32768 400
```

The [runner](ODAL1FA/run-step.sh) starts a clean process for each
case. Its [checks](ODAL1FA/check-step.jq) compare the actual paths
at 0:5090, 0:50A2, 0:50A8, 0:50BB and 0:50DC against the decisions
predicted from RAM. Also checked are both filter passes, the selected
word, speed writer and age, cylinder sequence, completed mass and shaft
energy. TSV is emitted only after a complete run. The age columns count
model states, not milliseconds or physical capture age.

Across 24 runs of 64 stores, the normal candidate took the second
filter result 672 times, retained the base 820 times and took the
cap 44 times. Retaining the prior publication via 0:5090 was not
observed. Every base or cap case ultimately selected **alternate**.
Final counts were 96 crank, 180 normal and 1260 alternate. Of 1476
rotating samples, 348 differed from the shaft latch and 221 had speed
publication ages over 450000 states. No extra freshness gate was used.

At fixed P3, 200 N m, write nine had three different meter readings
but the same alternate fill of 5700, not the normal candidate 4213.
At fixed P4 the corresponding normal fills were 2713, 2916 and 3307.
The P4 sector latch was still 3085 at that write; the next observation
showed the respective ninth fill latched. See the local-image step test.

**INFERENCE.** A converter response alone cannot identify the air
used in a sector. Compare the selector and latch, not just the meter.
**UNKNOWN:** calibrated physical input levels, actual air mass,
actuator response and whether any of these transients occurs in a car.

## The background copy and flow are separate events

The [V8-O check](v8-charge-timing.md) now dates the background read,
completed copy and original publication separately. It also compares
the original constant brake with a speed-dependent test cell.

**FACT (O8).** In the same 24 O3 trials, watch 10BC and 132E as
well as 10BA. At 8:3533 the active value is loaded for the copy at
8:3537. The later [A6 calculation](8065-charge-scale.md) uses the
speed at 8:371E, reads the saved value at 8:3727, then stores the
flow at 8:3738. Across 1536 selected publications the saved word
differed 1326 times. The stored flow differed 1272 times from
recomputing it with the current selected word and speed. The latter
is a counterfactual, not an arithmetic error. All 243 distinct
observed background results represented at these stops agreed with
the integer calculation on their original operands.

Seven observations fell between the return from a copy and the
next flow store. Six were hidden by identical charge words. For
the other, use 3000, feedback, 400 N m, 32768 after write eight.
After write 52 watch 0186, 10BC, 132E and 10BA together. The speed
changed first. The copy then held 6554. At write 53 the live value
also read 6554, yet flow was still 17209, from 6166 and 11432.
Only after 8:3738 did flow become 18367, from 6554 and 11479.
At write 54 the controller selected 5965 while the saved word
and flow retained the previous pair.

**INFERENCE.** A sample of three words taken at a single instant
need not describe a single calculation. Do not reconstruct the
plant's cylinder charge by inverting flow, using the saved word
or dividing by the newest independent speed. **UNKNOWN:** physical
alignment between these tasks and actual intake events.

## Which calculation supplied the current cylinder

**FACT (O7, simulation).** With the O3 local inputs, repeat
[run-step.sh](ODAL1FA/run-step.sh) with `EEC_STEP_VIEW=sectors`
to output the sector alongside the publication. Both views check
the same 64 events. The diagnostic identifies a latch by publication
time and then compares its source, calculation time and writer. It
also reconstructs the sector start from partial angle divided by
mean angular speed, and checks partial work against kinetic energy.

Across 1476 rotating observations, 1452 used an earlier publication.
Of those, 1104 had equal selected and latched raw words, but 42 of
these came from different calculation times. The arm itself differed
in 40 of the 1452 cases. After each initial seed, the intervals to
the next observations included 59 with no completed sector, 1277
with one and 116 with two. A log of the last cylinder after each
publication alone cannot recover the missed completions.

Example: fixed 1200, step to 16384, 200 N m, write 29. The sector
for cylinder 2 started at model state 4929512. Its alternate estimate
was calculated at 4495311 and published at 4896766. The new 10BA
at 5009243 came from a calculation at 4962420. Both words were 5700.

**INFERENCE.** Preserve the estimate used for each mechanical sector
even when a subsequent word looks unchanged. **UNKNOWN:** actual
cylinder phase, event timing or work. The sector number, time and
brake torque refer to the model, not a measured firing.

### Completed sectors between stops

**FACT (O9, simulation).** Read
[`charge_sectors`](../../emulator/bench/README.md#charge_sectors)
every eighth 10BA write in O3. Across the 24 trials, the 192
overlapping pages contained 4631 rows representing 1509 distinct
completions: 48 crank, 179 normal and 1282 alternate. The 1387
distinct publications that supplied them included 122 used twice.
Identical sector numbers within the same trial always matched.
All 116 intervals with two completions retained both. Sum per-sector
air directly. For work, include the unfinished angle times the
current model torque before comparing to the shaft totals.

For the write 29 example, both cylinders 2 and 6 finished before
write 30. They used different publications and different calculation
times even though their raw charges were both 5700. The regression
checks both records, including continuity at the intervening boundary.

**INFERENCE.** A bounded recent history is enough when the polling
interval is chosen to prevent gaps. **UNKNOWN:** actual delivery to
any cylinder. A simulated completion is not proof of combustion.

## An alternate estimate can span many foreground writes

**FACT (O4).** In fresh O3 sessions, start logging before boot. Compare
0DFB and bit 2 of 96 at 8:3900, bit 4 of 074B at 8:392D, and bit 0
of AA at 8:394B. The observed set path at 8:3912 required bit 2
clear and 0DFB below the byte at 1:2F6B. On the other path, 8:3919
compares against 1:2F6A. The OR of bits 9B.3, 88.3, 074B.4 and 98.0
predicted AA.0 in the completed observations. Reaching a comparison
does not demonstrate both sides of it.

With bit 4 of 88 clear, the actual alternate calculation was:

1. At 8:394B read 0758, produced at 8:3410. Multiply by the reference
   at 1:2DEA and verify the full product at 8:3953. Thus this word
   also participates upstream. It is not itself the cylinder fill.
2. Normalize the product left to put its leading one in bit 31.
   At 8:3956 retain the high word and multiply by 02F8, produced at
   8:384A. At 8:395E the right shift count is the normalization count
   plus 14. Compare the truncated result at 8:397E and the word at
   075A. All 339 completed calculations matched, including boot.
3. Watch the two-byte store at 0:50E1, comparing with the prior
   075A update only when the selector takes that arm. The 1260
   alternate fills used 207 distinct updates within their respective
   runs. Source age ranged from 3273 to 638497 states. In 178 cases
   it exceeded 450000, including 50 whose speed publication age did
   not. The 180 normal cases used 0752 from 0:50AB, 94 states old.
   The crank arm was not instrumented in O4; see O5 below.

**FACT (O4 interrupt control).** At fixed P3, step to 32768, then
break at 8:397E after write 20. The store takes 13 states; in this
case the same step enters an interrupt, adding 21 more. Break at
8:3983 after return: 130 further states have elapsed. Because the
old observer only accepted steps without interrupt entry, it missed
this store. Checking completion before vector entry dates the word
correctly. The same case occurred at both loads. The local-image
test and a generated interrupt test distinguish these boundaries.

**INFERENCE.** The repeated estimate explains why a new publication
is not necessarily a new calculation. The [source clock](../../emulator/bench/README.md#date-the-selected-source-separately-from-the-fill)
does not change mass, invalidate a publication or impose an extra
timeout. **UNKNOWN:** physical roles of the gate inputs and scales
of the factors, other paths including 88.4 set, saturation behavior
outside this sample and whether the estimate is appropriate in a car.

## A crank calculation does not republish an old fill

**FACT (O5).** From reset, watch both bytes of 075C, including
the period before the P2 to P4 generators start. The first relevant
store at 8:33B5 completed at 8:33BA at state 209724. It preceded
the first selected fill. It is not a continuously refreshed input.

At 8:339F the signed byte at 00D3 supplies the lookup input and R36
points to 1:2E2A. Compare R3C and word 0854 at 8:33A2 with the full
product at 8:33A7. The quotient after division by 30592 was 37314.
The high word of that quotient times the reference at 1:2DEA was
4353. That is the calculated candidate, not the reference. The same
arithmetic held for the initial store and the next three stores in
each of nine O1 loss experiments. Only one resulting value occurred.

The two paths using 1620 have **different comparisons**. At 0:33AF
the speed-clear path admits counts at least 819. At 8:3376 only a
count greater than 819 clears 074B bit 5 via 8:3388. When that bit
is clear, 8:3392 falls through into crank preparation. It is set
again after the store. Among 309 gate visits, the fixed P3 release
at the existing low level gave a visit exactly at 819: speed cleared
but the crank calculation waited until the next observed count, 863.
Repeated 075C updates did not post a new 10BA, redate a prior source
or restart the expired model.

**INFERENCE.** This is consistent with preparing an estimate for a
subsequent crank interval, not evidence that a real engine started
or stopped. **UNKNOWN:** physical units of 1620, 0854 and the lookup
input, other curve regions and observed behavior under actual cranking.

## Check the timing source against applied pin transitions

**FACT (O2).** Cross P2, P3 and P4 at converter channel 1 = 24576 with
fixed versus FB6 timing and the 200 and 400 N m S6 scenarios. Use a
fresh session per case. Watch writes to 1620 completing at 0:3651.
For P2 observe 13 transitions fixed or six with feedback, following
the latter to 0:33CF. For P3 and P4 observe 129 each. Across 1070
transitions, 0:364D reset 1620 on **both** polarities. R62 bit 0
matched the level, and the low byte of 005E with word 01D0 matched
the applied HSI0 state count divided by 32, rounded down. Use
`inputs.hsi_activity`, not the requested generator frequency.

At 0:3676 and 0:3684 the first rising capture in each session used
an initial zero. The other 518 rising captures used the preceding
rise, including 25 low-word wraps. In 91 divisions at 0:3444,
R2A:R2C (low:high) identified the capture; R3A:R38 (high:low)
was the difference of the two truncated counts. Substituting the
two most recent falling timestamps gave 49 mismatches; truncating
only after subtracting the rising timestamps also gave 49. The
two error sets need not coincide. Every 0:344F write matched
`floor(16875000 / period)`. The P3 subset at 200 N m is exercised
by the local-image edge test in `charge_odal.rs`.

**INFERENCE.** These results identify the simulated timing source
in the observed paths, not a physical sensor. The rise-to-store lag
was 8308 to 472052 states; at both fixed P2 loads one lag exceeded
the 450000-state example fill budget. A fresh speed publication may
describe a much older interval. **UNKNOWN:** physical edge assignment,
interrupt latency on hardware and behavior at full 24-bit wrap.

### Reconstruct both simulated timing inputs from sector angle

**FACT (O10).** Retain the applied pin transition totals and recent
events from `inputs` after each foreground write, and read completed
sectors every eight writes. The first 12 controls are the O3 feedback
cases. Also repeat feedback through expiry at 240 and 300 with both
loads, 320, 360, 400, 450, 480, 600 and 1200 with 400 N m, and 180
with 200 N m. Keep the latter 12 at 24576. Observe two further
400000-instruction budgets for each expiry case.

Account for time already spent on the generators at handoff.
The square wave changes every half sector. The initial sync fall
is due at seven seed periods; then the low width is one sector
and the high width seven. Resolve a partial angular distance by
interpolating **squared** speed between the two endpoints. Divide
the angle by mean speed to obtain time. Sum unrounded times from
handoff, then round up once to the first whole model state.

The predictions agreed with all 2066 applied transitions: 172
pre-handoff crank transitions, 1675 shaft-driven crank transitions
and 219 sync transitions. No extra transitions occurred after any
of the 12 terminal cutoffs. At 320 the 421875-state seed period
requires rounding the crank half-period, not the sync low width.

**INFERENCE.** The feedback waveform follows projected angular
travel rather than resetting phase at handoff. **UNKNOWN:** physical
tooth positions, controller wiring and absolute phase. This is a
consistency check of a simulated stimulus, not a waveform capture.

## Foreground dispatch, startup and publication latency

**FACT (O11, R6).** Use the O6 setup, 24576 counts, 200 and 400 N m,
fixed and feedback. At seeds 240, 300, 320, 400 and 600 allow 12
attempts; at 1200 and 3000 allow 64. A run that exhausts the instruction
budget is not a new publication. In 28 experiments, all 694 selected
stores followed a falling HSI0 transition. Numbering transitions and
stores from one, store n followed transition 2n+1. At 0:3651, 1620
had cleared and the captured time matched the applied state divided by
32, rounded down. The observed stack was 0:29A9 to 0:362E, then
0:3A42 to 0:4D9C. The falling path passed 0:369F and the calculation
passed 0:5040, the normal store at 0:50AB and selection at 0:50E1.
The delay to completion ranged from 2232 to 4013 states.

**FACT (O12, R6).** The first fall and rise also reached the calculation
entry but returned before selection. Watch byte 12D4 at 0:4E73 and
break at 0:4E77, 0:4E86, 0:4E87 and 0:4E8A. The counter advances on
both edges and values below three return immediately. The stock
byte read at 1:335A was one. The path through 0:4E87 returned when
R62 bit zero was set and continued when clear. In 261 visits in each
of four 1200/3000 fixed/feedback runs at 200 N m, each had 130
publications. After visit 255, the path at 0:4E71 corrected the
wrap, retaining 255. The counter did not start qualification again.

**FACT (O11 regression).** At 300 and 200 N m, the feedback fall
for the fourth publication was 1878 states later than with fixed
input. Its delay to 0:3651 increased from 147 to 179 states. Both
then took 2178 states to publish. The fixed publication preceded
the 50 ms model deadline by ten states; feedback missed by 1900.
Both falls preceded the deadline. See the two dispatch regressions
in `charge_odal.rs`.

**INFERENCE:** the initial count and captured level qualify foreground
charge updates in these experiments. Confirm wider use with other
stock images and input histories. **UNKNOWN:** actual tooth and sync
phase, intent of the selector byte, and other paths under untested
conditions. No selector changes or controller patches were used.

## Speed loss is not a fill or a shaft update

**FACT (O1, original R6, 9 million model states/s).** Keep the P2 pair
and channel 1 at 24576 after the 200000-instruction boot. Attach the
charge, engine, cell and shaft definitions from the FB6 experiment
and enable crank 0 / sync 6 feedback. Stop after the second selected
write at 0:50E1, then watch both bytes of 0186 with the 10BA watch
still armed. The last sampled fill retains speed 959. After the 50 ms
model freshness budget, 0:344F publishes 950. Later 0:33CF clears
0186, completing at 0:33D1, and repeats even at zero. The old one-site
observer retained the positive value. Registering both writers records
the clear without changing the earlier fill or extending shaft motion.
The local-image test in `charge_odal.rs` checks this order.

**FACT (O1 controls).** Break at 0:33AF with R26 >= 819 and read
word 1620. The 0:33AB operand resolves there; both bytes were last
written by 8:2D54. The check can reach exactly 819. In a separate
generator-stop experiment at the 16th P3 publication, returning HSI0
to the default high level added one rise, giving a final calculated
speed of 9166 versus 4800 when released at the existing low level.
Both later cleared. A stop request alone does not specify the edge
history. These are simulator controls, not a proposed vehicle signal.

**INFERENCE:** the path through 0:33CF is consistent with loss of
rotation input, given the silent interval and repeated clears. Confirm
the reset and increment sources across more operating modes before
assigning a physical timeout. **UNKNOWN:** physical timebase of 1620,
real sensor phasing and engine stall state. The model cutoff is a
separate experiment policy, not this controller check.

## Returning inputs after speed loss

**FACT (O13, R6).** In separate fixed-input experiments at 600,
1200 and 3000 with the same 200 N m cell, remove the pair after
publication 16 as in O1, leaving HSI0 low. Restore both generators
at the first speed clear return (0:33D1), counter clear return
(8:3380), or crank preparation return (8:33BA). Observe 12D4,
075C, 10BA and applied transitions. The speed clear left 12D4 at
33 in all three cases. That value alone did not predict the first
new publication.

At 1200, restoring at the first speed clear preserved the count
through the first returning rise. The following fall published
from the boot crank preparation. Restoring after the counter clear
instead required four transitions, ending at count four, and used
the new preparation. At 600 and 3000, even when requesting input
at the first speed clear, 8:337C cleared the count before the
first returning rise. The watch in `charge_odal.rs` checks this
ordering. The first returning publication selected 4353 in all
nine cases, despite the different calculation times.

Each controller produced 12 more selected writes. The shaft retained
its earlier stale reading in all 108 observations. The inputs here
came from an external generator, not from a restarted shaft.

**INFERENCE:** eligibility depends on whether the background clear
ran before the new capture, not simply whether speed reached zero.
Repeat with more phases of the last input and other stock conditions
to test generality. **UNKNOWN:** starter work, re-engagement phase
and physical hot restart. No automatic shaft reseeding is implied.

## Monitor and transmission limits

**FACT (M0).** From reset without generators, the two 0:C02B stops
had R26 offsets 0 and 2 and R46 equal to 01CD hex. These are initial
selected-point writes, not proof of later oxygen feedback. At 0:22B6
the two fuel-monitor indices were present but bit 4 of BD was clear.
The word 173E was zero at both sampled 0:2332 stops (minimum 15).
At 0:7328 the byte 045C was zero, not 3D hex. At both 0:994D stops
the directory pointer was 1:9980; the transmission path reached
8:DD2F. Reaching it does not establish a gear change or adaptation.

**FACT (G1, G3, G4).** Repeated P1, P3 and P4 with breakpoints at
0:22B9, 0:7331, 8:E130 and 9:6BF2. None stopped before the specified
endpoint. This bounds the negative result to those inputs. It does
not establish missing code, completed readiness or a vehicle fault.
