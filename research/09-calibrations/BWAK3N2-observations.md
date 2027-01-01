# BWAK3N2 charge selection and publication

**BIN source:** [2003 Mercury Sable](BWAK3N2/README.md), identified by the owner. The owner also confirmed the 3.0 L Duratec 24V V6.

The word to sample at the foreground divide is **0156**, not the divisor at
1:32D0. Two writers can change it. The downstream result at 1288 and the
copies at 012A and 012C are not necessarily current at the same instant.

Run suffixes refer to the [individual image checks](8065-image-checks.md#reset-observations):
2 stock, 3 race B, 4 race run and 5 the separate full export. Each series
starts with an independent reset per image, no ledgers, no plant, no edits
and 8,000,000 states/s (a [model estimate](8065-image-checks.md#bwak-elapsed-time-conversion)).
Addresses and flag bytes are hexadecimal. Calculations and samples are decimal.
The results describe the emulator, not a vehicle measurement.

## Where the raw word comes from

**FACT (C2 to C5, no input stimulus).** Watch byte 084E and byte 97 for changes
through the first stop at 8:6784. The write at 1:BC9D leaves 084E at 226.
The write at 9:B264 leaves 97 at 44. The lookup using 1:331A at 8:6781
returns 35138 in R3C. In each export the word at 1:32D0 is 5625.

| Check | Observed in each image |
|---|---:|
| Dividend before 8:679C: floor(35138 × 5625 × 226 / 256) | 174488994 |
| Quotient on division by 30592 | 5703 |
| Remainder | 22818 |
| 1214 after 8:67A5, then 0156 after 8:67A9 | 5703 |

**FACT (X2 to X5).** With the default 8065 word-direct rule and register
bank 0, word R57 refers to 0156. Byte R57 refers to 0057. The foreground
store at 0:4FE7 and read at 0:50EC use the word. Check both with
[`xrefs`](../../emulator/bench/README.md#program-functions-function-xrefs-ram_vars-cal_reads-coverage)
and a physical word watch. The static walk did not reach 8:67A9 or 8:6A74
in these images. A missing static reference does not exclude a writer.

## Selector and filter

**FACT (F2 to F5).** At the first 8:6A74, start a diagnostic input experiment:
request 1600 rpm with three pulses per revolution on HSI0 and a repeating
HSI6 pulse high for 500000 states, low for 100000. These are stimulus
settings, not identification of a sensor, wiring or engine speed. Check
six successive foreground updates per image. Break at 0:4F56, 0:4F7F,
0:4F84, 0:4FB5 and 0:4FE7. Inspect the stores **after** execution.

- Start at the word in 02EC. The target at 120A is twice the word in 025A
  minus the word in 014E, limited to 0 through 65535.
- The helper at 0:516E runs twice. For a gap of at most one count it leaves
  the value alone. Otherwise each step moves toward the target by
  `max(1, floor(abs(gap) × word[121A] / 65536))`. Recompute the gap
  after the first step. The second result is in 1208.
- In all 24 samples 02EC exceeded 0126. The store at 0:4FB5 retained 02EC
  in 1210 rather than publishing the second step. The first stock sample
  started at 1685 with target 5703 and gain 4912. The steps gave 1986 and
  2264, but 1210 held 1685.
- CA bit 7 selected 1214 on every sampled pass. With it clear, the decoded
  path tests 58 bit 1 for 1212, then two calibration switches before the
  path to 1210. The latter paths were not exercised. Do not use the
  unselected candidate as delivered charge.

**INFERENCE.** The selected path is consistent with a crank override:
the background calculation writes both 1214 and 0156, then the foreground
chooses 1214 despite a different normal candidate. A transition with CA bit
7 clear and a subsequent store from the normal path would test that reading.

## Normalization and copies

**FACT (E2 to E5).** Start the same diagnostic inputs earlier, after 200000
instructions from reset. Watch 0156 and 1288 for word writes by the sites
below. A change-only watch would miss the first repeated foreground value.

| Event | Raw 0156 | Normalized 1288 |
|---|---:|---:|
| First observed 0:4FE7 store | 2097 | 0 |
| Following 0:5101 store | 2097 | 12215 |
| After 8:67A9 changes 0156 and 0:5101 updates 1288 | 5703 | 33222 |

**FACT (F2 to F5).** At 0:50EC the selected word feeds a double-word shift.
Before 0:50F7 the dividend is raw × 32768. Division by the word at 1:32D0
gives the integer quotient and remainder. At raw 5703 these are 33222 and
2154. The store at 0:5101 publishes the quotient at 1288. The overflow
path substitutes 65535; for this divisor the first overflowing raw value is
11250. This limit follows from the code, not an observed overflow.

**FACT (L2 to L5, same stimulus start as F).** Watch the first two groups
of writes at 8:6A74, 8:6A89 and 8:6C08. The first copies 1288 to 012A,
the second computes a different normalization from 0150 into 1286 and the
third copies 012A to 012C. The first group gave 0, 12215, 0; the second
gave 33222 at all three sites. The agreement on the second group alone
would obscure the distinct input and timing of 1286.

**UNKNOWN (G2 to G5).** In the 4800000 instructions after the F stimulus
start, neither 0:4FC0 nor 0:FA75 was hit and 0156 did not change. CA ended
at D4 on the three compact images and C4 on the full one. These runs do
not validate a running engine, a mass unit for one raw count, or the
physical geometry. The divide establishes a dimensionless ratio. Neither
the divisor nor an engine displacement can stand in for the live numerator.

## Stock V6 air model

The [external profile](BWAK3N2/charge.toml) is for R2 only. The owner-specified
3.0 L displacement and four valves per cylinder describe the intended plant, not decoded
calibration data. The count byte at 1:3D02 is six. Air comes from the
completed foreground write to 0156, never a displacement calculation,
1216, 1210 or the reference. The profile deliberately has no default
source. If CA bit 7 is clear, or the published word differs from 1214,
the model rejects that sample rather than assigning an unverified role.

**FACT (SP2).** The static references to 013E did not identify its
speed writer. A word write watch stopped at 0:3B2C, returning to
0:3B2F. With the F2 start, converter channel 1 at 24576 and the same
1600 setting, watch four bytes at 1:B1FC for reads. After two reads by
9:759C and 9:75A0, 0:3B08 read 1:B1FC and 0:3B0B read 1:B1FE.
At 0:3B0E the low and high words in R34 and R36 formed 20000000.

Repeat on separate loads with inputs starting either after 200000
instructions or at the first 8:6A74. Request 800, 1375, 1600, 2300
or 3200 rpm with three pulses per revolution on HSI0. The synthetic
HSI6 wave is high five periods and low one. Use twice the rounded
half period in machine states for one period. For eight successive
speed updates per load:

1. Break at 0:3B08, then 0:3B0E. Check the numerator before normalization.
2. At 0:3B21 compare R38 and R3A with the word at 0148 and byte at 9A,
   respectively. The combined denominator is the low word plus 65536
   times the high byte.
3. Watch the completed 013E write. In all 80 samples the raw result
   equaled `floor(20000000 / denominator)`. The observed denominators
   ranged from 1562 to 6250. At the 3200 setting, 1562 and 1563 gave
   12804 and 12795. Do not substitute four times the requested speed.

**INFERENCE.** At the [modeled timer rate](8065-image-checks.md#bwak-elapsed-time-conversion)
of 250000 ticks/s with three periods per revolution, the numerator is
consistent with four counts per rpm. The [independent meter calculation](8065-charge-scale.md#mass-scale-and-its-limits)
supports 4194304 counts/lb. The profile retains raw units and labels
the resulting mass and flow as inferred. Neither result confirms sensor
geometry, oscillator frequency or air mass on hardware.

**FACT (FG2).** With the F2 start, repeat at 800, 1600 and 3200 with
channel 1 at 0, 24576 and 32768. For each of the first 16 publications
compare R48, 1214 and CA bit 7 at 0:4FE7, then 0156 immediately after
that store and 1288 after 0:5101. All 144 foreground samples were 5703
and all 144 downstream values were 33222. The integral at 1216 differed
in every case. At 48 stops there had not yet been a speed update. At
12 others the speed was older than 400000 states (50 ms) even though
the fill had just been published. The two timestamps are distinct.

**FACT (BG2).** Starting instead after 200000 instructions at channel 1
= 24576 separates the foreground from the other writer. At all three
speeds the first foreground raw and downstream words were 2097 and
12215. Immediately before 8:67A9, 1214 was 5703 but 0156 was still
2097. The next instruction changed 0156, not the model's last foreground
sample or its timestamp. Only on the next 0:4FE7 publication did the
model report 5703 (about 0.616750 g inferred). At the 1600 setting that
was publication 64, with an integral of 2465 and speed word 6400.
This is a change between two estimates on the same selector arm,
not a transition out of crank mode or evidence of combustion.

**FACT (SC2, R2 only).** Watch both bytes of 1214 for writes from
reset. After the clear at 8:2466 the byte initializer at 8:21CB wrote
the high byte and then the low byte. The resulting 2097 is a seed,
not a completion of the air calculation. In the early BG2 run its
foreground fills have null source times. This is distinct from a
calculation at state zero.

Time the source at completion of 8:67A5 (next PC 8:67A9). The copy at
8:67A9 is neither a new source nor a foreground publication. Time the
publication at completion of 0:4FE7. The sector retains the source and
publication it actually latched, even when a later calculation returns
the same value. These are emulator event times, not sensor capture times.

To reproduce the 1600 BG2 check, from `emulator/` set `BWAK3N2_ROM`
to the absolute path of the unmodified compact stock image without an
adjacent ledger. The [test](../../emulator/bench/tests/charge_bwak.rs)
requires the R2 image fingerprint. Omit `-- --include-ignored` for
the ROM-free profile check alone.

```sh
cargo test --locked -p eec-bench --test charge_bwak -- --include-ignored
cargo test --locked -p eec-emu --test charge_plant
```

**FACT (ID2).** The stock profile attached to R2 at 8000000 states/s
but refused R3, R4 and R5 by identity, and R2 at 9000000 by clock.
This is not a plant or a complete ledger for the other exports.

## Conditional V6 cycle and loaded shaft

**FACT (reference geometry).** The [Duratec 30 definition](../../emulator/definitions/engines/ford-duratec-3.0-24v-v6.toml)
uses the [Sable 24V specifications](https://www.auto-data.net/en/mercury-sable-iv-3.0-v6-200hp-automatic-42631):
89.0 mm bore, 79.5 mm stroke and 10.0:1 compression. The [Ford dimensions](https://performanceparts.ford.com/download/pdfs/EngineDimensions.pdf)
give a 5.437 in mean rod length (138.0998 mm) for the 1997 to 2007 Duratec,
not the pushrod V6. The [Duratec 30 service overview](https://www.tomorrowstechnician.com/engine-series-a-decade-of-the-duratec-30/)
gives firing order 1, 4, 2, 5, 3, 6. It does not identify connector pins.

**INFERENCE (cycle model).** Rounded bore and stroke yield 494.58 cm³ per
cylinder, 2967.48 cm³ total. Cam events, burn law, friction and heat transfer
remain estimates. The engine definition sets geometry, not the mass of air.
The previous 3.5 L definition is retained for historical comparisons and a
[geometry rejection test](../../emulator/tests/charge_plant.rs); do not pair
it with the new R2 profile. S2, FB2, GS2, AS2 and the
[dyno comparisons](charge-campaign/README.md) use the corrected 3.0 L plant.

The [cell](BWAK3N2/cell.toml) asks what work this air could support
under stated conditions. Each eligible point passes the accepted mass
and estimated speed to the existing 0.5 degree closed-cycle solver.
For the [loaded shaft](BWAK3N2/shaft.toml), speed starts at the first
rotating fill and then evolves independently. Each 120 degree sector
latches the latest accepted mass and evaluates work at shaft speed.
Pumping and [example friction](https://x-engineer.org/mechanical-efficiency-friction-mean-effective-pressure-fmep/)
are subtracted from gross work. One cylinder's net work is the mean
all-cylinder brake torque times 2π/3 radians, not six times that value.
The pressure inputs set pumping work, not trapped air.

**FACT (S2, simulator only).** Repeat FG2 with the engine, cell and
shaft attached before running. Repeat the nine conditions on fresh
loads with only the test brake changed from 150 to 350 N m. All 288
foreground observations reproduced the air-only results, including
their timestamps. There were 96 zero-speed observations with no cycle
and 192 rotating points, each using 5703 counts (about 0.616750 g
inferred). The higher load gave lower final shaft speed in all nine
pairs. No simulated shaft timing was returned to the ECU in S2.

For example, at channel 1 = 24576 and the 1600 setting, the first
four stores had no motion. The fifth seeded both trajectories. On
publication 16 the controller still reported 6400 counts and both
conditional points gave 295.72 N m at 1600 rpm. The independent
shaft projections differed:

| Test brake (N m) | Shaft rpm | Completed sectors | Air through completed sectors (g) |
|---:|---:|---:|---:|
| 150 | 1793.31 | 11 | 6.784 |
| 350 | 1527.87 | 10 | 6.168 |

The [local regression](../../emulator/bench/tests/charge_bwak.rs)
checks both endpoints and replays each command log. For a compact view,
run this Bash example from `emulator/` after building the release bench
and setting `BWAK3N2_ROM` as for BG2. Set `load=350` for the second run.

```bash
set -eo pipefail
dir=../research/09-calibrations/BWAK3N2
load=150
jq -nc --arg path "${BWAK3N2_ROM:?Set BWAK3N2_ROM to the stock compact image}" \
  --rawfile profile "$dir/charge.toml" --rawfile cell "$dir/cell.toml" \
  --rawfile engine definitions/engines/ford-duratec-3.0-24v-v6.toml \
  --rawfile shaft "$dir/shaft.toml" --arg load "$load" '
  {cmd:"load",path:$path,image_hash:"fnv1a64:8b37c7ba93993560",
   bank_map:[0,1,9,8],short_bank:1,states_per_second:8000000},
  {cmd:"charge_plant",profile:$profile},
  {cmd:"charge_engine",engine:$engine,
   cell:($cell+"\n"+($shaft|sub("load_nm = 150";"load_nm = "+$load)))},
  {cmd:"break",addr:"8:0x6A74"},{cmd:"run",instructions:2200000},{cmd:"unbreak"},
  {cmd:"set_ext",channel:1,counts:24576},{cmd:"set_pip_rpm",rpm:1600,pips_per_rev:3},
  {cmd:"set_hsi_pulse",pin:6,high_states:500000,low_states:100000},
  {cmd:"watch",addr:"0x0156",len:2,on:"write",condition:"bank==0 && pc==0x4FEA"},
  (range(16) as $n | {cmd:"run",instructions:400000},{cmd:"charge"})' |
target/release/eec-bench --no-ledgers |
jq -ers '
  if any(.[]; .ok!=true or (.illegal//0)>0 or (.watchdog_resets//0)>0 or (.rejected//0)>0)
    or .[4].stop.addr!="8:0x6A74" then error("load, boot or run failed") else . end |
  [.[]|select(.cmd=="charge")] |
  if map(.publications)!=[range(1;17)] or any(.[]; .fill.age_states!=0)
    then error("missed foreground store") else . end |
  (["write","raw","rpm","brake_Nm","shaft_rpm","sectors"],
   (.[]|[.publications,.fill.raw,.fill.rpm,.engine.point.brake_nm,
         .shaft.rpm,.shaft.completed])) | @tsv'
```

**UNKNOWN.** The controller stayed on the CA bit 7 arm. Neither its
crank estimate nor a positive speed proves that a cylinder actually
fired. Mixture, timing, thermal state, phasing, combined inertia and
brake loads are experimental assumptions. No measured torque, self-start,
stable idle or actuator correlation follows from this comparison.

## Simulated timing feedback

**FACT (FB2, stock R2 only).** Repeat S2 with the same engine, shaft,
load, input settings and boot stop. Insert this request after the two
seed generators and before the first foreground write:

```jsonl
{"cmd":"charge_feedback","crank":0,"sync":6}
```

HSI0 and HSI6 are simulated input choices, not a wiring claim. Both are
reserved (mask 65). At the first rotating fill, the two fixed generators
give way to shaft-timed edges. The controller still calculates its own
speed. In the 1600 example with channel 1 at 24576, handoff took place at
write 5. At write 16 the two loads no longer gave the same controller
result:

| Test brake (N m) | Fixed 013E | Feedback 013E | ECU rpm inferred | Shaft rpm projected |
|---:|---:|---:|---:|---:|
| 150 | 6400 | 7002 | 1750.50 | 1782.83 |
| 350 | 6400 | 6188 | 1547.00 | 1526.16 |

Match by load, input and **publication number**, not elapsed time. Of
282 fresh writes, 108 had a different speed word from S2. None changed
the selected raw fill. All 282 used 1214 with CA bit 7 set and stored
5703 at 0:4FE7. The subsequent 0:5101 result was 33222. There were 96
waiting and 186 rotating samples. Repeating each of the 18 runs with
one instruction budget after arming instead of observation stops gave
identical final charge and input reports.

**FACT (FB2 expiry).** At the 800 setting and 350 N m, all three inputs
gave only 14 fresh writes. The next two checks per run were stale, not
six more publications. With no new fill within 400000 states (50 ms
on this model clock), the projection froze after 12 completed sectors.
It did not prove a mechanical stall. The feedback flag remained set and
the pins stayed reserved. The stock regression checks that no seed
waves resumed. Use shaft status, not the handoff flag, to infer motion.

**FACT (FS2).** Repeat the six load and speed combinations at channel 1
= 24576 with the SP2 stops. All 47 observed period calculations at
0:3B2C matched `floor(20000000 / period)`. In the 800, 350 N m case,
the next 013E store came from **0:3AAD**, returning to 0:3AAF. It cleared
013E, not another period calculation. The original single-site observer
missed this clear. The [current profile](BWAK3N2/charge.toml) records
both sites and preserves the speed paired with the earlier fill.

**FACT (Z2).** With the same 800, 350 N m setup, watch all writes to
013E, not only value changes. The ninth period result was 1567. After
the clear, RAM and `speed_update.raw` both read zero, with writer
0:3AAD. The next zero store advanced the independent clock again.
Neither write changed the last publication (14), its `fill.speed_raw`
(1816 from 0:3B2C), or the frozen shaft (12 completed sectors).

The firmware and simulated shaft do not share one expiry mechanism.
At 0:3A88 the controller loads 1640. It branches to the clear path
at 0:3A90 when that unsigned word reaches or exceeds 0x0333.
In an independent repeat, 8:2F85 advanced 1640 by the background
delta at 01AC. Successive polls saw 811 then 857 decimal, not an
exact hit on 819. This is not the cell's 400000-state freshness test.

**FACT (RT2, fixed inputs only).** Start at 1600 and 150 N m without
feedback. Immediately after publication 10, stop both test generators
with `set_pip_rpm` at zero and `set_hsi_wave` on pin 6 at zero Hz.
At the first 0:3AAD clear, restore the two waves, independently
repeating at 800, 1600 and 3200. The first positive-speed publications
were respectively 12, 15 and 23. Earlier returning fills carried the
clear's zero and timestamp. The first positive speed at 3200 was
12795 counts, not a synthesized 12800. Fresh fills restored a
conditional engine point, but none restarted the expired nine-sector
shaft. This is a bench interruption test, not an engine restart model.

**UNKNOWN.** Feedback exercised the controller's period response, not
the alternate charge arms, real ignition, or a transition to sustained
running. The short freshness limit is a simulation guard, not a decoded
ECU timeout. Do not relax it or substitute the shaft for the ECU speed
to turn an expired run into a passing start.

## Why the crank selector persisted

**FACT (GP2, compact stock, default device windows).** A write watch
on 00CA with bit 7 set stopped at 8:21CB after 7628 instructions from
reset. The byte changed from 00 to 84 hex. This indirect store was
absent from the static list of references. Continue to the first
8:6A74, then start FB2 at 1600, channel 1 = 24576 and 150 N m.

| Observation | Result |
|---|---|
| 0:4A3B then 0:4A6B | A nonzero word from 119A went to device address 0C92. The word read back was zero. |
| 0:4A70 then 0:4BFB | The read result went to 119E. Through 0:4BBF the resulting status at 11AA was 2. |
| 0:39CA to 0:39F5 | The status check skipped the D8 bit 6 set at 0:39CF. |
| 0:5446 to 0:5482 | With D8 bit 6 clear, this branch skipped further tests and the CA bit 7 clear at 0:5465. |
| 0:4FBD to 0:4FE7 | CA bit 7 was still set. Publication 4 used 1214, raw 5703. |

The [8065 bus](../../emulator/src/bus65.rs) distinguishes device output
from input. A plant can inspect a command in the output shadow, but that
does not make it a device response. No input port or capture supplied
a response here. A [synthetic word test](../../emulator/tests/eec_v_ios.rs)
checks this distinction. The [stock regression](../../emulator/bench/tests/charge_bwak.rs)
checks the actual read, branch destinations and foreground stores on
both sides of the first rotating fill.

**FACT (GS2).** Start each S2 and FB2 case afresh at the same boot stop.
Run 1200000 instructions per case, watching for CA bit 7 clearing or
D8 bit 6 setting. Neither watch fired. Counts are instruction executions,
not the number of distinct values or individually inspected bus replies.

| Site | Fixed waves, 18 runs | Timing feedback, 18 runs |
|---|---:|---:|
| Device read 0:4A6B | 4170 | 4663 |
| Status check 0:39CA | 2154 | 2401 |
| D8 test 0:5446 | 2154 | 2401 |
| D8 set 0:39CF, next test 0:5449, CA clear 0:5465, alternate arm 0:4FC0 | 0 each | 0 each |
| Foreground publications 0:4FE7 | 2140 | 2384 |

All 36 endpoints had 119E zero, 11AA equal to 2 and last fill 5703.
At 800 and 350 N m each fixed-wave shaft ended stalled while the ECU
continued publishing. Its feedback counterpart expired at publication
14 instead. The other 30 projections were still rotating at the bound.

**INFERENCE.** The observed branch chain explains why timing alone did
not change the air source in this setup. **UNKNOWN.** The physical
device, its response and the later selector predicates are not validated.
Do not infer that a different reply alone would produce running charge.
The V6 profile still rejects unverified arms. A generated V6 test checks
that losing the source guard cancels future timing edges even when the
mass stays equal and speed remains positive.

## Changing the selected fill during rotation

**FACT (AB2, compact stock).** The selected arm can stay the same
while its mass changes. Start fresh for each on-chip A/D channel
0 through 15. Set only that channel to 256 counts before the first
run, leaving the others at 512. Only channel 8 changed the first
observed 0142, 97 and 1214 results. This is `set_ad`, not `set_ext`.
Then use the 1600, 150 N m FB2 setup. At the fifth foreground store
the ECU speed was 6400 counts in every case.

| Channel set to 256 | 0142 | Byte 97 | 8:6784 lookup result | Raw 1214 and 0156 | Inferred g per cylinder |
|---|---:|---:|---:|---:|---:|
| 8 | 16384 | 73 | 32214 | 5229 | 0.56549 |
| Each of the other 15 | 32768 | 44 | 35138 | 5703 | 0.61675 |

**FACT (AP2).** A step after rotation begins is different from a
reset with the input already present. Start FB2 as above, with all
on-chip channels at default. Immediately after foreground store 10,
request `{"cmd":"set_ad","channel":8,"counts":256}`. The ECU was
already reporting positive speed and the shaft was driving the edges.

- The indirect store at 8:264F put 16384 in 0142. On the observed
  pass the result at 9:B1C6 was 1175. Arithmetic shifts reduced it
  to 146 and then 73. The packed target was 18688, but 9:B28A
  wrote 11700 to 0096, changing its high byte 97 from 44 to 45,
  not directly to 73. Do not equate the target with the current input
  to the 1:331A lookup.
- At 8:6784 the lookup returned 35037. With 084E still 226, dividing
  `floor(35037 × 5625 × 226 / 256)` by 30592 gave 5687 with remainder
  10742. Stores 8:67A5 and 8:67A9 changed 1214 and then 0156. The
  last foreground sample was still publication 14 with raw 5703.
- Publication 15 at 0:4FE7 accepted 5687 from 1214. The next 0:5101
  result was 33129. The conditional point used the new air mass, but
  the sector in progress retained 5703. At publication 16 the shaft
  had latched 5687 and completed eleven sectors with 5703 each. At
  publication 17 its cumulative air corresponded to eleven old fills
  plus one new fill.

**FACT (AS2).** Repeat with fixed S2 waves and FB2 timing, each at
150 and 350 N m. At store 10 use 512 as the no-change control or
request 256 or 768 on channel 8. Observe stores 11 through 46.
Compare by brake load, timing mode and publication number, not time.
The 12 runs produced 432 fresh observations with no rejected fills.

| Comparison with 512 | Paired writes | Changed raw fills | Changed ECU speed words |
|---|---:|---:|---:|
| Fixed waves | 144 | 128 | 0 |
| Shaft feedback | 144 | 128 | 97 |

At 150 N m with feedback, store 46 gave 5572, 5703 and 5834 raw
counts for requests 256, 512 and 768 respectively. The corresponding
speed words were 8722, 8756 and 8795. All 12 pairs of charge reports
at stores 10 and 46 reproduced with only two uninterrupted instruction
budgets, split at the input request. The [local stock test](../../emulator/bench/tests/charge_bwak.rs)
also checks integrated mass during the handoff and replays the 256 case.

**FACT (FL2, R2 only).** Repeat the three 150 N m feedback requests
and follow seven consecutive filter calls per request. On the observed
path, 8:264F routed the packed channel 8 result to 0142. The two
arithmetic shifts at 9:B1C6 and 9:B23B precede packing the target.
At 9:B285, R36 held the prior 0096, R38 the target and R3A the
parameter from 1:81C2 (1024). CB.0 was clear. At 8:2BDD, R42 matched
the background delta `dt` at 01AC. For all 21 updates:

1. The gain at 8:2BAF was `floor(dt × 65536 / (dt + 1024))`.
2. The store at 9:B28A matched
   `prior + trunc_toward_zero((target - prior) × gain / 65536)`.
   The first delta was 64, giving gain 3855. The lower request added
   436 counts, the higher subtracted 391 and the control added zero.
3. The filtered high byte fed the 1:331A lookup. Using its observed
   return in the C2 calculation reproduced the quotient and remainder
   and the next published fill.

This check covers only these signed gaps and elapsed counts. It does
not generalize to a sub-count nonzero product, overflow, the first
direct seed at 9:B264, or a different timer selection.

**FACT (AX2).** With the 256 step, 0:5101 had staged 33129 in 1288
after publication 15. At the next 9:C1CC, R40 still held the 012A
copy (33222). Bit 7 of 0296 was clear, so execution went directly
to 9:C1F3, skipping the local reload from 1288 and the axis writes.
The copy at 8:6A74 caught up after publication 20. Do not substitute
the newest normalized fill for every consumer's input or infer a
physical spark event from this branch.

**FACT (SC2, AS2 matrix).** Across 12 runs of 46 publications, 504
samples had an active sector. In 101 its source time differed from
that of the newest fill. In 43 of those the raw values were identical.
The runner resolves each latch back to its actual publication by
timestamp and checks the source time and word. With feedback, 150 N m
and a 256 request, publication 15 was 10032 states after calculation.
At publication 16 the active sector had latched that result 99961
states after calculation. Neither age is a hardware delay estimate.

**UNKNOWN.** These diagnostic input steps establish a software path,
not a sensor identity, engineering unit, physical rate of change or
verified running-mode charge. CA bit 7 stayed set at the sampled writes.
Torque and shaft response remain conditional on the test cell.

### Run the input-step experiment

Use Bash and jq. From the repository root, build the bench and set
`BWAK3N2_ROM` to your own unmodified 216 KiB stock image. Neither the
[request recipe](BWAK3N2/experiment.json) nor the [runner](BWAK3N2/run-step.sh)
contains or modifies an image.

```bash
(cd emulator && cargo build --release --locked -p eec-bench)
export BWAK3N2_ROM=/absolute/path/to/your/stock-image.bin
step=research/09-calibrations/BWAK3N2/run-step.sh
bash "$step" feedback 512 150   # no-change control
bash "$step" feedback 256 150   # lower A/D request
bash "$step" fixed    256 150   # same request with fixed timing
```

Arguments are timing mode (`feedback` or `fixed`), channel 8 target
(`256`, `512` or `768`) and test brake in N m (`150` or `350`).
The defaults are `feedback 256 150`. The target column identifies the
case, not a sampled input: the request occurs **after write 10**.
The on-chip request is independent of external converter channel 1.

Each successful invocation prints a tab-separated header and 46 rows.
Check `raw` against `latched_raw` on writes 15 and 16. The former belongs
to the ECU, the latter to the simulated sector. `inferred_g` is per
cylinder; `completed_kg` accumulates completed sectors. The appended
`source_age_states` measures calculation to foreground publication;
`sector_source_age_states` measures the latched calculation to sector
start. The latter need not refer to the current row's calculation.
`speed_writer` and `speed_states` belong to the fill. Unavailable
shaft fields remain empty while waiting for positive speed. The runner
rejects a different image, a missing foreground stop, a rejected fill,
a mismatched ratio or an unexpected shaft state rather than printing
a partial table. To exercise the stock regression as well, run
`cargo test --locked -p eec-bench --test charge_bwak -- --include-ignored`
from `emulator/` with the same environment variable.
