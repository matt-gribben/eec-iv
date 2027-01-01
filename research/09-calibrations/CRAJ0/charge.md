# AOL3: foreground charge and the background copy

**Use the input at the consumer, not whichever charge word is convenient to
log.** On AOL3 the calculation at 0:7B4E uses a snapshot at 019E. The
calculations at 8:5812 and 9:B633 use 01A0 directly. All three divide by
the same calibration word at 1:2756. It is a reference, not a live charge.

These are [AOL3](sources.md#pinned-sources) results only. The tests used
the [R1 load](../8065-image-checks.md#checking-a-per-load-clock) with
7,000,000 states/s, no ledger, no plant and no edits. Addresses are hex;
arithmetic and sample counts are decimal. Do not apply these addresses to
LAQ2 or substitute another strategy's clock or divisor.

## How to reproduce the checks

- **A0, reset only.** Set a two-byte read watch on 1:2756. The first 14
  stops included 0:7834, 0:789F, 0:7B4E, 0:7C35 and 0:7D75. They are not
  all divisions. The [stock regression](../../../emulator/tests/program_aol3.rs)
  isolates the 0:7B4E read using the PC **after** the access.
- **F, B and S, input experiments.** Each run starts afresh. After 200000
  instructions, set HSI0 using `set_pip_rpm` with four pulses per revolution
  and the indicated rpm setting. Set HSI6 using `set_hsi_pulse` with seven
  HSI0 periods high and one low. In F1/B1/S1, F2/B2/S2 and F3/B3/S3 the
  periods are 437500, 87500 and 35000 states respectively. No airflow
  override. These are diagnostic waveforms, not measured phasing, polarity
  or actual engine speed.
- **D2 and X2.** Repeat the middle stimulus from reset. For D2 watch the
  second load writer. For X2 run 2600000 instructions after starting the
  inputs, then query [operands](../../../emulator/bench/README.md#operands)
  at each site. In all series confirm the actual PC or writer before using a
  value. An instruction budget is not a breakpoint hit.

## Foreground selection

**FACT (F1 to F3).** The stores at 0:3EB9, 0:3F9E and 0:4031 write
0194, 0192 and 01A0 respectively. These are word-direct R95, R93 and RA1
with the default A0 rule. Their low-byte register numbers are not the
physical word addresses. The current input at 0194 and the intermediate
at 0192 need not equal the selected charge at 01A0.

The target at 029C is twice 0194 minus the previous word at 0198, limited
to the unsigned word range. Starting with 0192, the helper at 0:4035 takes
two steps toward the target using gain 02A2. A gap of zero or one is left
alone; otherwise the step magnitude is
`max(1, floor(abs(gap) × gain / 65536))`. The second result goes to 029A.
The subsequent limit and hold logic produced that same value at 029E in
all 48 samples. This does not test an active limit.

**FACT (F1 to F3).** Check 0:3F9E, 0:3FC6, 0:3FC8, 0:3FCD, 0:4001 and
0:4031, and watch 01A0 for the completed store. The first 16 publications
per run matched these selections in priority order. The switch bytes at
1:4370 and 1:339E both read 01 on AOL3.

| Run | Input setting | 9A bit 7: 02AA | Else AB bit 0: 02A8 | Else stock path: 029E |
|---|---:|---:|---:|---:|
| F1 | 240 | 16 | 0 | 0 |
| F2 | 1200 | 8 | 6 | 2 |
| F3 | 3000 | 8 | 0 | 8 |

For example, F2 update 9 went from 1890 through 1813 to 1739 and published
1739. Update 11 produced a candidate of 2105 but published 4612 from 02A8.
The alternate path, not a filter error, explains the difference.

## Three consumers, two times of sampling

**FACT (B1 to B3).** The read at 0:79B3 and write at 0:79B6 copy 01A0 to
019E. The read at 0:7B2C takes that snapshot. At 0:7B4E the dividend is
the snapshot times 32768 and the divisor is 6514 (RF4 = 2712, offset 44).
All 30 quotients and remainders matched unsigned division. The store at
0:7B57 writes the quotient to 012E. Neither overflow nor a change of the
snapshot between the copy and the divide occurred in those checks.

**FACT (S2 and S3).** At 9:B62B the direct read of 01A0 was newer than the
background snapshot. Check the dividend before 9:B633 and quotient and
remainder at 9:B63C. S1 did not reach the first site within 1400000
instructions after stimulus. No S1 arithmetic is inferred.

| Run | 0192 intermediate | 019E snapshot | 012E prior load | 01A0 direct | Direct quotient | Remainder |
|---|---:|---:|---:|---:|---:|---:|
| S2 | 2016 | 1649 | 8295 | 4612 | 23200 | 1216 |
| S3 | 1530 | 1100 | 5533 | 4916 | 24729 | 2782 |

**FACT (D2).** A second writer of 012E at 8:581B follows the direct
read of 01A0 at 8:580A and the divide at 8:5812. Six consecutive results
matched the direct word. On the second, 01A0 had fallen to 4475 while
019E was still 4476. The new result was 22511 rather than 22516.

**FACT (X2).** The static walk listed no references to 1:2756, but execution
counts at 0:7B4E, 8:5812 and 9:B633 were 77, 29 and 1 respectively. An
explicit decode at 9:5A18 also names this divisor, but its count was zero.
Do not promote a decoded candidate to an observed path.

**INFERENCE and limits.** The word relationships are consistent with
cylinder charge and a normalized load ratio. That interpretation is based
on the foreground filter, selection, background copy and independent
divides. They establish the ratio in units of 1/32768, not grams per raw
count. The meter experiment below supplies an independent estimate;
validation under measured operating conditions remains open.

## AOL3 cylinder-air profile

For the candidate timestamps, the read and write clocks of the saved
charge and the variable brake experiment, see
[V8-C and V8-O](../v8-charge-timing.md). The saved charge never replaces
the live word in the cycle.

Use the [R1 profile](charge.toml) with the full image, 7,000,000 model
states/s and no calibration edits. It binds to the calibration as well as
the strategy. LAQ2 shares a code key, not this calibration. The host
checks the live selection after 0:4031 returns to 0:4034. A store by
the initializer, a meter integration or a copy into 019E is not an event
for this profile.

**FACT (SP1).** Begin at 200000 instructions as for F2. Set external
converter channel 1 to 24576 and repeat with four pulses per revolution,
the 7:1 sync pattern and nominal settings 240, 800, 1200, 2100 and
3000 rpm. At 8:3FF2 take R36:R34 before normalization. At 8:3FFD
take R3A:R38 before normalizing the period. All eight consecutive
updates per case gave `floor(13125000 / period)` at 011C after
8:4006, next PC 8:4009. The observed periods spanned 1093 to 13672
ticks. At 1200 the first result was 4798 for 2735 ticks. Do not
attach the time of that speed observation to a later fill.

**FACT (MA1).** Start fresh at the 1200 setting for external channel
1 counts 0, 16384, 24576 and 32768. Verify R4A at 0:3DAD. For six
consecutive stops per input take previous and current meter words
R4C and R50 and ticks R48 at 0:3E6A. The 24 stores at 0:3E83 to
02A0 matched `min(65535, floor(floor((previous + current)/2) * ticks/512))`.
No live overflow was observed. Then check R34 at 0:7DB2, the product
R36:R34 and denominator R38 at 0:7DBD and the word at 1132 after
0:7DC5. All four results matched `floor(R34_at_7DB2 * 45360 / 9817)`.
The 24576 case gave meter word 585 and diagnostic result 2703.

**INFERENCE.** Under the [01 10 diagnostic convention](https://obd2pid.com/pids/01-10)
and the [model timer](../8065-image-checks.md#timer-consumers-and-nominal-rates),
the approximate mass scale is 9817 × 218750 / 512 = 4194274.90
counts/lb, within 0.001% of 2^22. This uses the strategy's rounded
453.60 g/lb conversion. The profile uses Q22 lb for air and four
speed counts per rpm (13125000 = 218750 × 60 × 4 / 4). This is
independent of the other profiles and does not measure actual air.
Load is separately `min(65535, floor(raw * 32768 / 6514))`.

**FACT (FP1).** For each MA1 input at 240, 1200 and 3000, watch 24
successive writes by 0:4031. Read the flags and all three candidate
words independently. The 288 observations selected 02AA 160 times,
02A8 83 times and 029E 45 times. The saved word differed from the
selected word 120 times, the meter integral 288 times. At 1200 and
24576 the ninth update selected 2206. The eleventh selected 4612
while 019E held 2162 and 02A0 held 3124. The resulting ratio was
23200. A new sample need not change the value.

The [regression](../../../emulator/bench/tests/charge_aol3.rs) checks the
first 16 such results both with the neighboring group and with the same
bytes in a session without a ledger. From `emulator/` run
`cargo test --locked -p eec-bench --test charge_aol3`.

**INFERENCE, not identification.** The 4.6 L four-valve reference
uses the [Cobra engine family](https://www.mustangspecs.com/1998-ford-mustang-cobra/).
An [owner report](https://eectuning.org/forums/viewtopic.php?t=6439)
associates AOL3 with a 1998 Cobra. This is not proof of the installed
engine, cylinder heads, wiring, sensor calibration or physical timing.
The cylinder count itself is checked at 1:39FA.

## Four-valve reference cycle and shaft

**Documentation (G1).** The [4.6 L DOHC definition](../../../emulator/definitions/engines/ford-modular-4.6-dohc-4v.toml)
uses [Ford family dimensions](https://performanceparts.ford.com/download/pdfs/EngineDimensions.pdf)
and the DOHC column of the [1998 Mustang specifications](https://poisnus.com/files/mustanginfo/mustang_info1.html).
The calculated swept volume is 4602.55 cm³. The reference has 9.85:1
compression and four valves per cylinder. Its mechanical firing order
also agrees with the [four-valve family reference](https://help.summitracing.com/knowledgebase/article/SR-05463/en-us).
Inspecting the eight positions beginning at 1:299F on the R1 image gave
the same order. That comparison does not prove the role of that region,
pin mapping, which cylinder fired first, or the vehicle's installation.
Do not substitute the SOHC two-valve definition.

**Experiment (C1).** Attach [charge.toml](charge.toml), the engine
definition and [cell.toml](cell.toml) with [shaft.toml](shaft.toml)
appended. Use the [bench commands](experiment.json) on an unedited R1
load. After reset run 200000 instructions, start the F2 diagnostic
waveforms with external converter channel 1 at 24576. For the feedback
comparison only, arm HSI0 and HSI6 before the first publication.
Watch 0:4031 through its completed store, and step channel 1 to 32768
immediately after the eighth stop. Compare at equal publication numbers,
not equal times or crank angles. The initial budget sets the stimulus
origin, not the observation point.

**FACT (C1, simulator).** The first fill preceded speed. The second
carried 4798 speed counts and seeded the shaft at 1199.5 rpm. At stop 9,
fixed timing selected 2793 with meter integral 6073; feedback selected
2864 with integral 6484. Both shafts still held 1979. Stop 10 showed
the new latches, but all seven completed fixed sectors and all eight
completed feedback sectors had consumed the old mass. At stop 11 the
fixed run still used the normal word and the feedback run had moved
to the alternate. By stop 16 the counts at 011C were 4798 and 4416
respectively, with 13 and 14 completed sectors.

The stock test replays both 16-stop prefixes from reset and compares
the complete charge and input replies. The [generated test](../../../emulator/tests/charge_plant.rs)
uses different scales, a different clock and no stock image. It checks
that a saturated ratio does not change mass or work, one sector spans
90 degrees, completed-sector air is accumulated once, and the change in
kinetic energy equals brake work minus load work. Run from `emulator/`:

```sh
cargo test --locked -p eec-emu --test charge_plant four_valve
cargo test --locked -p eec-bench --test charge_aol3
```

**INFERENCE and UNKNOWN.** The closed-cycle point uses current selected
mass and controller speed. The moving shaft uses the last mass available
at a sector boundary and the rotor's own speed. The 200 Nm brake, combined
inertia, warm cell conditions, fixed valve timing, heat loss, burn and
friction assumptions are comparison inputs, not observations of this
engine. The cell's 50 ms age limit is an experiment policy. Feedback
replaces only simulated timing edges. It does not establish combustion,
physical airflow, actuator commands, successful starting or road torque.

## Speed after the last fill

**FACT (Z1, simulator).** Repeat C1 with 350 Nm feedback load, using
16384, 24576 and 32768 as the three channel 1 settings after stop 8.
The last fill stops were 46, 46 and 45 respectively. Then leave the fill
watch in place and add a two-byte write watch on 011C. Allow 1200000
instructions per stop. Each run saw one more calculation at 8:4006
and then three clears at 8:3F99, next PC 8:3F9B. Both bytes were
checked with `last_writer`. At 8:3F89 the comparison uses R26 and
0x0333. R26 at the first clear was 823, 826 and 824 decimal. The
units of that comparison are not established by these stops.

In the last case fill 45 captured 1571 speed counts. Another calculation
16519 states later wrote 1376, then the first clear wrote zero. The
single-writer profile kept reporting 1376 as its latest observation.
The [two-site profile](charge.toml) captures each later zero with its
own completion time. Neither profile revises the 1571 stored with fill
45. The two experiments gave identical fill and rotor readings at
all four stops per case. The [stock regression](../../../emulator/bench/tests/charge_aol3.rs)
checks this sequence for the high setting.

**Limit.** The shaft had already expired by the first clear, with a
positive last projected speed. That is not a measured stall. The cell
stops integrating when its last charge is over 350000 states old. A
new speed write cannot extend that interval. A terminal shaft no longer
sends timing edges, so this experiment does not establish how an
independently motored crank would behave.

## Run the meter step

**C2.** From `emulator/`, set `AOL3_ROM` to the full, unmodified R1
image and run the [Bash script](run-step.sh) with jq installed.
The neighboring ledger is optional. The runner checks the image hash,
calibration, rate, applied input, post-store PC, flags, selected RAM,
load ratio and both speed bytes. It independently checks energy and
mass accounting across zero, one or multiple sector crossings.

```sh
cargo build --release --locked -p eec-bench
export AOL3_ROM=/absolute/path/to/stock-image
bash ../research/09-calibrations/CRAJ0/run-step.sh feedback 1200 32768 200
```

Arguments: `fixed` or `feedback`, 1200 or 3000 nominal rpm, channel 1
target 16384, 24576 (control) or 32768, and constant load 100, 200 or
350 Nm. All runs begin at 24576. These are raw converter stimuli, not a
voltage transfer. The TSV has one `fill` row per confirmed write. An
`expired` row has no write number or new mass. Its time is the first
missed budget's observation time, not the exact expiration instant.
Subsequent attempts must show a frozen shaft, no new fills and a final
observed speed clear. Unexpected missing stores fail the check.

**FACT (C2, simulator).** Across 36 cases and 64 attempts per case,
33 reached 64 fills. Z1 accounts for the three short runs. Of the 2249
writes, 288 chose crank, 199 normal and 1762 alternate. The live word
differed from the saved word 708 times and from the meter integral on
every write. Of 2123 rotating points, 250 had a different latched mass.
Comparing like settings and publication ordinals, timing feedback changed
391 of 1097 selected words and 908 speed words. The two modes do not
sample the same elapsed time.

**Limit.** The 126 initial samples without an observed speed writer
did not start the shaft. Of the subsequent points, 56 used a speed
observation older than 350000 states, up to 410188. This is not the age
of the fill. Check the two timestamps separately; do not infer a new
speed measurement from a newly published charge.

## When the input outlives the shaft

**C3, diagnostic experiment.** Repeat C1 from reset with no converter
step (24576 throughout), the same 200 Nm cell and either motor-driven
waves or feedback. Use nominal settings 200, 240, 280, 300, 350, 400,
480, 600, 800 and 1200 rpm. Each crank period is 105000000 divided by
the setting, in model states. Use seven such periods high and one low
on HSI6. Attempt 12 fill watches per case, at most 400000 instructions
each. Count only a stop by 0:4031 with a new publication number.

**FACT (C3, simulator).** All ten fixed trains produced 12 stops apiece.
Feedback produced 58 further stops, not 120. In the 240 case the fixed
intervals were 437339 to 437539 states. The shaft expired after stop 2
although the motor-driven input kept the controller publishing. With
feedback, no third stop occurred within the ten remaining attempts.
The last projected speed was positive in both cases.

At 300 with fixed timing, the interval into stop 3 was 349945 states.
The next interval was 350009. The cell's 350000-state limit left the
shaft stale at stop 4, but the new fill was age zero and supported a
conditional point. The last integrated state was 3436525, nine states
before the new publication. Later samples retained that same cutoff.
At 350 with fixed timing, the shaft instead reached zero speed by
stop 9. The last gap was 300399 states and there was no age cutoff.
The load is applied only to the projected shaft, not to the
independent motor-driven wave generator.

**Limit.** These cases distinguish a model timeout from a predicted
mechanical stall. Neither is proof of a controller stall decision or
actual starting behavior. Do not extend the freshness policy based on
the nominal period alone: publication jitter straddled it at 300.
The [regression](../../../emulator/bench/tests/charge_aol3.rs) checks
both outcomes without changing the limit or feeding back a stale point.

## Separate speed quality check

**C4, diagnostic experiment.** Run each C3 case twice. Keep the default
cell for the control. For the comparison insert `max_speed_age_ms = 50`
before `[shaft]`, leaving `max_age_ms` unchanged. Compare the speed
instruction at 8:4006 with each new 0:4031 publication and the later
query time. The additional bound is an optional observation rule, not
a measured physical limit. The [stock test](../../../emulator/bench/tests/charge_aol3.rs)
checks the 240 setting against an independent fixed generator.

**FACT (C4, simulator).** At 240 the first rotating fill had a
385267-state-old speed. The next one had the same 959 counts but a
different writer time, only 326806 states old. The comparison started
the shaft on fill 3 rather than 2. At 200 it waited until fill 5 rather
than 2. Both cases still expired in feedback mode. The extra stops were
produced with the seed generators still active, not by sustained motion.
The other eight settings kept the same origin in both modes.

With the optional check, 182 of 240 attempts reached new fills:
22 stopped, 141 conditional and 19 with a speed too old for a point.
All 120 fixed-input publications matched the controls in time, raw
selection and speed. The 58 missed watches did not create new fills.
The controller's later independent speed writes did not refresh the
earlier observation. For example, after fill 3 at 240 with feedback,
the first missed watch saw a fill age of 3425723 states, a paired
speed age of 3752529 and a latest speed age of 3275028.

**Limit.** The controller speed initializes the shaft but does not
drive it once moving. An old speed can suppress a conditional point
without stopping the separate integration of mechanical work. A fresh
speed cannot remove a fill timeout. See the
[policy and reply fields](../../../emulator/bench/README.md#optional-speed-age-limit).

## Applied edges and the speed divisor

**C5.** Repeat the SP1 speed breakpoints with C3 inputs at 1200 and
3000, 100, 200 and 350 Nm, both fixed and feedback. Keep channel 1
at 24576 and the default cell. For 12 calculations per case, query
`inputs.hsi_activity` at 8:3FFD before proceeding to 8:4006. For the
two latest applied rising transitions on HSI0 at states A and B,
compare R3A:R38 with `floor(B/32) - floor(A/32)`. This uses the
[8065 capture model](../../../emulator/src/bus65.rs), not the 8061
timer. These runs start at reset and have no intervening power cycle.

**FACT (C5, simulator).** All 144 divisors matched. Using the last
two falling edges instead disagreed 27 times under fixed waves and
54 under feedback. Dividing the elapsed state difference by 32 and
then rounding down disagreed 69 times. The speed store followed the
latest rising edge observed at the divisor by 8047 to 118535 states.
The [regression](../../../emulator/bench/tests/charge_aol3.rs) compares
both polarities and rounding orders at 1200 with 200 Nm. Do not
interpret the speed writer's timestamp as the input transition.

**FACT (C6, simulator).** Repeat Z1, querying the same activity at
each speed stop. In the high-input case the last fill was at 8246056.
One more falling transition on HSI0 occurred at 8418872, before the
shaft cutoff of 8596056. At the three subsequent zero stores, the
totals remained at 93 crank transitions and 10 sync transitions. The
two speed-observer profiles had identical applied pin histories across
all three input cases. The handoff flag remained true after expiry.

**Limit.** This identifies an interval in these simulated runs, not
a physical connector pin or an independently measured engine speed.
The last four transitions suffice for the comparison at the named
breakpoint, not for reconstructing unobserved edges across a long gap.
