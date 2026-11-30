# RUTH (ATAFF) R14: the spark at wide-open throttle

Research with one run, 2026-11-29, on `main` at b2b7dcdc with the working tree's uncommitted plant
changes (intake air `intake_c`, the Duratec file's volumetric-efficiency curve). Labels: **FACT** =
code bytes at an address, or a run; **INFERENCE** = reasoned, with what would confirm it;
**UNKNOWN** = not decided. Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin` (bank 1 at file offset 0x10000).

The question: why RUTH commands only 4.5 to 8 degrees at wide-open throttle from 1200 to 3000 rpm,
rising to 21.5 at 4250 and 29 at 6250, and whether a plant input puts it there.

## Summary

1. **The spark is RUTH's borderline (knock-limited) table, with the intake runners closed**
   (FACT, code and run 1). At every speed from 1200 to 6250 rpm the winner code [Rd2+38] (0x02B8)
   is 2: the borderline sum [Rd2+14] (0x0294) is the lowest of the three sums (8:6183-61A9). The
   base sum is 8 to 12 degrees higher, the torque-limit term is 57.5 (no limit), the cap is 55.
2. **Below about 3275 rpm the runner-dependent adders are off**, by RUTH's own runner schedule.
   Task 60's adders 1:47B0 (base), 1:47CE (borderline) and 1:47EC (MBT) are weighted by 0x1653 and
   0x1654, which are 128 with the runner command set and 0 with it clear (8:EA3B-EA6D,
   r2-fuel-air.md section 10). The command needs TP over fn 1:23C4 of rpm, which is 65472 (never)
   up to 3200 rpm (FACT, bytes). In run 1 the weights read 0 up to 3000 rpm and 128 from 3500 rpm,
   where the borderline sum jumps by 9 to 11 degrees and the torque from 159 to 200 N m.
3. **No plant input sets the low-speed number** (FACT for each, below): the load is within 2 % of
   RUTH's own wide-open reference air (fn 1:2ACC); the barometric default 216 moves only the base
   sum's blend, and the borderline barometric adder 1:43F9 is 0; knock control is off (1:3F04 = 00,
   0x1110 = 0); the ACT weight is 0 at the plant's 33-36 degC; the high-load timer 0x1785 sits at
   its cap 16 where the weight 1:4401 is 0; the EGR byte 0x133C is 0. The only plant-dependent term
   is the ECT weight of 1:448E: -1.0 degree at 2000 rpm, 0 at 1200-1500, about -3 above 3500 rpm,
   at coolant 96-103 degC, inside the thermostat's 92-106 degC band (engine file, S-WM97-COOL).
4. **The plant's torque loss is the artefact, not the spark.** RUTH's own MBT reference [Rd2+1E]
   (0x029E; table 1:46B6 plus adders) is 14.25 to 19.5 degrees at 1200-3000 rpm wide open with the
   runners closed, and 32.75 to 34.75 with them open. RUTH's own torque ratio against retard
   (fn 1:3F32) gives 0.97 for the 9.5 degrees at 2000 rpm. The plant's `mbt_deg` is a fixed 25
   degrees at full load, and its `spark_efficiency` 1 - (d/40)^2 gives 0.80 there.

## Run 1

Probe (deleted): `emulator/tests/zz_spark_x.rs`. RUTH on the engine plant, routine
`ambient 20; warmup 1; engine-temp 88; start; wait 240`, then a dyno hold at each speed,
`Command::Engine { hold: true, rpm, throttle: 100 }`, 3 s a point, rising. Degrees are 0x121E / 4
and the sums / 128. Load is 0x1314 / 32768; ECT and ACT are the bytes Rc5 and Rc6 (2 degF a count).

| rpm | 0x121E | base [+10] | borderline [+14] | MBT [+1E] | 0x1658 | 0x1653 | load | col 0x28A | row 0x28C | ECT Rc5 | ACT Rc6 | plant ECT degC | torque N m | runners |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1200 | 4.50 | 24.00 | 4.50 | 14.25 | 0 | 0 | 0.718 | 2.40 | 6.36 | 102 | 48 | 95.7 | 132.2 | closed |
| 1500 | 6.00 | 22.25 | 6.00 | 14.75 | 0 | 0 | 0.758 | 3.00 | 7.16 | 102 | 48 | 96.2 | 146.5 | closed |
| 2000 | 7.00 | 20.75 | 7.03 | 16.50 | 0 | 0 | 0.762 | 4.00 | 7.25 | 103 | 48 | 96.8 | 148.4 | closed |
| 2500 | 7.00 | 18.25 | 7.00 | 18.00 | 0 | 0 | 0.782 | 5.00 | 7.63 | 103 | 47 | 97.4 | 150.5 | closed |
| 3000 | 8.25 | 16.50 | 8.44 | 19.50 | 0 | 0 | 0.801 | 6.00 | 8.00 | 104 | 47 | 98.2 | 159.2 | closed |
| 3500 | 20.75 | 28.51 | 20.77 | 32.75 | 10.75 | 128 | 0.820 | 7.00 | 8.00 | 105 | 47 | 99.0 | 199.9 | open |
| 4250 | 21.50 | 29.25 | 21.57 | 33.75 | 9.50 | 128 | 0.848 | 8.25 | 8.00 | 105 | 46 | 99.9 | 203.9 | open |
| 5000 | 24.25 | 30.26 | 24.36 | 34.50 | 9.00 | 128 | 0.872 | 9.00 | 8.00 | 106 | 46 | 101.0 | 207.4 | open |
| 5500 | 26.25 | 31.50 | 26.26 | 34.75 | 9.00 | 128 | 0.847 | 9.50 | 8.00 | 107 | 46 | 102.2 | 196.5 | open |
| 6250 | 29.00 | 33.25 | 29.05 | 34.75 | 9.00 | 128 | 0.819 | 10.00 | 8.00 | 108 | 45 | 103.3 | 180.6 | open |

At every point: winner 0x02B8 = 2; torque term [+26] = 57.5; cap [+1C] = 55.0; adder [+24] = 0;
0x110F = 0x1110 = 0; barometric byte 0x089B = 216; lambda byte 0x02B6 = 105; 0x1785 = 16;
0x133C = 0; idle mode 0x0286 = 0; torque-limit source 0x079A = 0, ratio 0x079B = 128; runner
monitor state 0x15C4 = 0 (not forcing). The runner request 0x1143 read 0x08 to 3000 rpm and 0x8C
from 3500.

## The borderline sum, term by term (8:6013-60F8, trace-3.md section 3)

| Term | Address | At 2000 rpm | Note |
|---|---|---|---|
| Table cell x 0.5 deg | 1:442B, col 4.0, row 7.25 | r7 17, r8 15: 16.5 = 8.25 | the term that sets the number |
| Task-60 adder x 0x1653 | 1:47CE via 0x1658 | 0 | weight 0, runners closed |
| ECT-weighted adder | 1:448E x fn 1:440F(Rc5) | about -1.0 | cell 31, weight -8 at 103 counts |
| ACT-weighted adder | 1:44AC x fn 1:441D(Rc6) | 0 | weight 0 from 38 to 60 counts (76-120 degF) |
| Timer-weighted adder | 1:44E8 x fn 1:4401(0x1785) | 0 | weight 0 to 72 counts; the timer is capped at 1:3EE6 = 16 |
| Lambda adder | 1:44CA, row fn 1:424A(0x02B6) | 0 | row 0.43, column 0.94: cells 0 |
| Barometric adder | fn 1:43F9 | 0 | both pairs 0 |
| EGR adder | fn 1:43ED x 0x133C | 0 | 0x133C = 0 |
| Option tables | 1:4506, 1:4524 | 0 | 0x03AC bits 4, 5 clear |

Sum 7.25 against 7.03 measured. The residual of 0.2 to 0.5 degree at 1200-2000 rpm is not
traced (INFERENCE: the interpolation's rounding in 8:634B and the 4.4 lookups).

Borderline table 1:442B, the rows the wide-open load reaches (row 7 is load 0.75, row 8 is 0.80 and
above, fn 1:4588; columns: 2 = 1000 rpm, then one per 500 rpm to 8 = 4000, 10 = 6000, fn 1:45AC
on R77 = rpm x 4), counts of 0.5 degree:

```
        c0  c1  c2  c3  c4  c5  c6  c7  c8  c9  c10
  r6:    2   2  10  16  19  20  24  32  30  38  48
  r7:    1   1   1  13  17  18  22  28  28  35  46
  r8:    1   1   1  11  15  15  21  26  26  34  44
```

Runner-open adders (task 60, 0:8C9F-0:8D26; byte x weight / 4, so 0.25 degree a count at weight
128): 1:47B0 base 44 everywhere (+11); 1:47CE borderline 48, 48, 46, 38, 28-36 across rpm (+12 to
+7); 1:47EC MBT 32 to 48 (+8 to +12).

ECT weight fn 1:440F (counts of 2 degF, signed weight): 0 at 102 (95.6 degC), -25 at 105
(98.9 degC), -55 at 127 (123 degC). ACT weight fn 1:441D: 0 from 38 to 60 counts, -20 from 80
(160 degF, 71 degC).

## RUTH's own MBT and torque curve

- MBT table 1:46B6 (byte x 0.25 degree; columns fn 1:5ED4 on R77: 0 to 720 rpm, 1 at 1500,
  4 at 4500, 5 at 6000; rows fn 1:5EB8 on load: 5 from 0.90) gives 13-26 degrees in its full-load
  rows; run 1 read the sum [Rd2+1E] at 14.25 to 19.5 degrees up to 3000 rpm and 32.75 to 34.75
  with the runner adder from 3500 (FACT). That the sum is an MBT is INFERENCE (trace-3.md
  section 4): it is the reference that fn 1:3F32 takes the retard from in the torque model.
- Fn 1:3F32, torque ratio against (MBT - spark) in 0.25 degree: 128 at 0, 127 at 5 degrees,
  124 at 10, 118 at 15, 110 at 20, 99 at 25, 83 at 30, 60 from 40 (FACT, bytes). At 2000 rpm
  (9.5 degrees short) it is 0.97; at 6250 (5.7 short) 0.99.
- The plant (`emulator/src/engine.rs` `mbt_deg`, `spark_efficiency`): MBT 25 + 15 x (1 - map)
  = 25.1 degrees at map 0.992, and 1 - ((7.0 - 25.1) / 40)^2 = 0.80 at 2000 rpm. At 1200 rpm
  0.72, at 3000 0.81, at 4250 0.97.

## Verdict

- **Real calibration** (FACT for the path and the bytes; INFERENCE that a car runs it): a real
  RUTH on a real Duratec at wide-open throttle below 3200 rpm has its runners closed, the
  runner-open adders off, its load in rows 7-8, and so runs 5.5 to 8.5 degrees from 1:442B less
  the ECT term. Nothing in run 1 sits where a real engine would not: the load is RUTH's own
  reference air, the coolant is inside the thermostat's band, the intake air is 28 degC on a 20
  degC day.
- Whether a real Mondeo 2.5 knock-limits that hard on 95 RON is not confirmed by a document: no
  source with a Duratec 25 wide-open spark figure was found (UNKNOWN). RUTH's own MBT puts the cost
  at about 3 %, which agrees with a calibration that places the borderline near MBT at low speed
  (INFERENCE: MBT here is 14-19.5 degrees, borderline 4.5-8.4). A datalog of 0x121E on a real car,
  or Ford's torque curve for the 2.5 at 2000 rpm (the engine file's `[ratings.curve]` is UNKNOWN),
  would confirm it.
- **The 23-28 % torque loss is the plant's spark model.** A fixed MBT of 25 degrees is 6 to 11
  degrees above what RUTH's own torque model takes for this engine below 3200 rpm, and the
  quadratic loss is steeper than RUTH's 1:3F32 (0.94 against 0.97 at 10 degrees, 0.75 against
  0.86 at 20).

## Proposed fix (not made; plant physics)

1. The plant's MBT for an engine should come from the engine file, as a function of speed and
   charge (and of the runner state where the engine has switched runners), with its source and
   label, not a constant in `engine.rs`. For the Duratec the best evidence today is a Ford
   calibration's MBT reference (RUTH 1:46B6 with 1:47EC and 1:46DA), cited as INFERENCE in the
   engine file; the closed-cycle model's burn (`[model] burn_ref`) is the other route, once fitted.
2. The spark-loss curve should be checked against the literature and a Ford torque-ratio curve
   (RUTH 1:3F32; GUFB has its own): the plant's (d/40)^2 is steeper than both at 10-20 degrees.
3. No change to the ECU, the ledger or the plant's inputs is indicated. The ECT term (up to -3
   degrees above 3500 rpm) follows the plant's coolant at 99-103 degC, which the thermostat
   (92 opening, 106 fully open) allows; a vehicle on the road with ram air may run cooler, which
   is the radiator model's business, not a spark fix.

## Open

1. The residual 0.2-0.5 degree between the term sum and 0x0294 at 1200-2000 rpm.
2. The engine's real MBT and torque at 1500-3000 rpm wide open (a document or a datalog).
3. The runners' effect on breathing (r9-inputs.md section 1): the plant's air does not change when
   they open, while RUTH's spark does by 10-12 degrees.

## Review notes (2026-11-29)

- **Unreconciled MBT.** RUTH's own MBT sum [Rd2+1E] reads 33.75 deg at 4250 rpm at wide-open
  throttle, where the closed-cycle model gives 18.5 deg (tests/cycle_calibrated.rs) and the plant's
  new torque map about 20.6 deg. The Duratec's `burn_ref` is a prototype value, not fitted to this
  engine, so the model's MBT for it is INFERENCE, weak. The plant takes its MBT from the
  closed-cycle model (`cycle::TorqueMap`), not from 1:46B6, until the two are reconciled.
- **Circular point.** "Load within 2 % of 1:2ACC" in the cause list was measured on a plant whose
  Duratec efficiency curve is 1:2ACC itself, so it shows the plant follows the file, not that the
  load is right. The other cause items do not rest on it: the borderline table saturates at row 8.
- **Thin evidence.** One run, 3 s a point, the coolant drifting 96 to 103 degC.
