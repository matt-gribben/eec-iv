# RUTH (ATAFF) R15: what the calibration says about breathing with the intake runners open and closed

Research, 2026-11-29, on `main` at b2b7dcdc with the working tree's uncommitted plant changes.
Labels: **FACT** = code bytes at an address, or a run; **INFERENCE** = reasoned, with what would
confirm it; **UNKNOWN**. Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`
(bank 1 at file offset 0x10000); RAM bases as `r2-io-monitors.md` section 1. Odd direct word
registers are the 8065's upper page (R8B = 0x018A, R87 = 0x0186, R9B = 0x019A).

The question: does RUTH give the Duratec 2.5 a different air with the runners (IMRC) open, and is
1:2ACC (the plant's efficiency curve) the runners-closed air?

## Summary

1. **RUTH has one runner-dependent air term: the throttle-air table pair** (FACT). The TP air
   (8:2ECF-8:2F87) reads 1:41CA when bit 3 of 0x1140 is set and 1:249A when it is clear
   (8:2EED-8:2EFE). Bit 3 is the runner **position**, not the command: 8:EF9D-8:EFB7 sets it when
   both monitor states have bit 5 (A/D 13 at 0 to 0x5180, 8:EFEF-8:F012; with 1:236D = 00 channel
   2 copies channel 1, 8:EF8C-8:EF92), called because 1:234B = 01 (8:EA7C); with 1:234B = 00 it
   would copy the command bit 1 (8:EA8F-8:EA95). The monitor faults when bit 5 disagrees with the
   command (8:ED98, r9-inputs.md section 1), so in a healthy system 1:41CA = runners actuated.
   That actuated = open is INFERENCE (the request needs high speed and throttle, 1:23C4).
2. **No second reference-air curve, and no runner term in load** (FACT, direct operands). 1:2ACC
   is read at 8:303A (skipped, 1:3E1C = 01) and 8:6DA3 only, neither near a runner test. The
   load 0x1314 = 0x019A / 1:3004 (8:5948) has no runner input. The runner RAM (0x1140, 0x1143 bit 7,
   0x1653/0x1654, 0x15C2, 0x16C4, R9C bit 3) is read by direct operands only at: 8:2EF2 (TP-air
   table), 0:8D0E (0x165C slope, 1:47AC or 1:47AE, both 0000: no effect), 0:4B9D (status word
   0x1641 bit 4, no direct reader), 0:8CBB-0:8CF9 (spark adders), 8:59EE (surface fuel) and the
   runner task itself. A raw byte search of banks 0, 8, 9 found no other operand (0:73E1, 0:744F,
   8:4716, 8:922D, 8:943B are other instructions' bytes). Pointer-based reads are not excluded
   (UNKNOWN, bounded).
3. **0x15C2 is a multiplier on the equilibrium intake surface fuel (wall film), not on the air**
   (FACT). 8:59EE passes it to 8:5AC5, where its high byte x 1:27AF multiplies the cell of 1:2840
   (ECT x load) into the puddle target 0x13B2/0x13B4 (8:5AED-8:5AF8, then 8:5A1E). Steady values:
   1.0 (0x8000) closed, 1.5 (0xC000) open; 1:23F8 ramps 1.0 -> 1.35 (185/1024 s) -> 1.5 (338) after
   opening, 1:23E0 holds 1.5 to 307/1024 s then 1.0 from 359 after closing (bytes). The puddle
   rate term adds fuel only while the puddle moves, so steady fuel is unchanged; the open engine
   is taken to wet 1.5 times the film (INFERENCE: the second port's wall).
4. **Load-indexed tables are read the same in either state** (fuel, lambda, open loop,
   borderline, MBT), because load does not change; only the task-60 spark adders 1:47B0 / 1:47CE
   / 1:47EC are switched in (r14-wot-spark.md). The MBT adder +8 to +12 degrees with the runners
   open (MBT 14-19.5 deg closed to 3000 rpm, 32.75-34.75 open from 3500) says RUTH takes the open
   engine to burn much slower (INFERENCE: closed runners leave the charge motion of the one open
   port; confirm with a Duratec 25 burn or MBT figure per runner state).

## The air figure the calibration does encode

Wide-open rows (row 9, TP above closed from 48000; row axis fn 1:242E, column axis fn 1:244E on
rpm x 4), cells, and as a share of a standard-air cylinder (cell / 128, INFERENCE: 0x0352 = 0x0350
x 1:3004 x cell x 256 / 32768 with 0x0350 near 1.0, 8:30A8-8:30DC), against 1:2ACC:

| rpm | 1:249A (closed) | 1:41CA (open) | open / closed | 1:2ACC |
|---|---|---|---|---|
| 600 | 88 (0.688) | 86 (0.672) | 0.98 | 0.690 |
| 1200 | 96 (0.750) | 95 (0.742) | 0.99 | 0.714 |
| 1800 | 105 (0.820) | 96 (0.750) | 0.91 | 0.750 |
| 2100 | 104 (0.813) | 97 (0.758) | 0.93 | 0.754 |
| 2400 | 105 (0.820) | 98 (0.766) | 0.93 | 0.766 |
| 2700 | 107 (0.836) | 99 (0.773) | 0.93 | 0.778 |
| 3000 | 109 (0.852) | 99 (0.773) | 0.91 | 0.790 |
| 4000 | 114 (0.891) | 106 (0.828) | 0.93 | 0.830 |
| 5500 | 118 (0.922) | 112 (0.875) | 0.95 | 0.845 |
| 7000 | 118 (0.922) | 103 (0.805) | 0.87 | 0.820 |

- FACT (bytes): RUTH's throttle-air model gives the open runners **5 to 13 % less** wide-open air
  than closed at the same speed from 1800 rpm, the reverse of the hypothesis.
- FACT (bytes): 1:41CA's wide-open row matches 1:2ACC within 1 % from 1800 to 4000 rpm (2 % at
  3000, +3.5 % at 5500, -2 % at 7000). INFERENCE: the two were made from the same data, so 1:2ACC
  reads as the **runners-open** wide-open air where it is used (above about 3275 rpm), not the
  closed air; 1:249A's wide-open row is 7 to 9 % above 1:2ACC from 1800 to 4000 rpm.
- What the tables are used for limits how much they say about breathing (FACT for the paths):
  the MAF-fault air 0x0352 (8:30A8-8:30DC, 0:3570); the barometric learn (8:338C-8:33AA, only at
  1000-3050 rpm and TP 0x2580-0x8980, so always 1:249A and never row 9); the relative TP air
  0x0264 (8:3005; its readers 1:2562 -> 0x025E have no consumer, and the 0x1316 path is skipped);
  and the peak-air clip: 0x034C = 0x0359 (row 9) x 0x0350 x 1:3004 x 1:3000 (0.95) (8:2C4C-8:2C70)
  limits the predicted air R83 in R87 = 0x019A (0:3536-0:3566) unless the measured R8B is above it.
  So each table's wide-open row is live only on its own side of the switch: closed below about
  3275 rpm, open above. The other side's row-9 cells are never read in normal running and need
  not be accurate (INFERENCE).
- As used, RUTH's wide-open throttle air **falls about 8 % when the runners open** (run 1: 0x0359
  110 at 3200 rpm closed, 101 at 3300 open; 112 -> 103 at 3600 in run 3).

## Runs

Probe (deleted): `emulator/tests/zz_imrc_probe.rs`. RUTH on the engine plant, `ambient 20;
warmup 1; engine-temp 88; start; wait 200`, then dyno holds (`hold N; throttle T`). The plant
moves the runners from R9C bit 3 and reports position on A/D 13 (`[induction] runner_*`); its air
does not depend on them.

- Run 1, wide open 2000-6000 rpm: 0x1140 = 0x80 to 3200 rpm, 0xAF from 3300 (bits 1 and 3 set);
  0x15C4 = 0 (monitor not forcing); 0x0359 = 104, 106, 109, 110 (2000-3200, = 1:249A) then 101,
  103, 106, 108, 110, 112, 109 (3300-6000, = 1:41CA). Load 0x1314 / 1:2ACC (0x1342) = 1.07-1.08
  throughout: the plant follows 1:2ACC in both states. R87 = R8B at every point (the clip did not
  bind: R8B above 0x034C open, below it closed with R83 = R8B).
- Run 2, 4000 rpm throttle sweep: the request clears at TP 8704 (throttle 18) and returns at
  12608 (26), with TP 9664-10688 holding either state (hysteresis 1:234E = 3200, 8:EB82-8:EBA0).
  At throttle 22 the cell 0x0358 is 46 closed and 74 open (1:249A / 1:41CA at row 3.34, column 7:
  43-51 against 69-83), with the plant's air the same (R8B 2434 / 2436).
- Run 3, wide open 3000 -> 3600 rpm: the command set at about 0.2 s, the position bit 3 at 0.65 s
  (plant position 0.84); 0x1653 0 -> 81 -> 128 within 0.2 s of the command; 0x15C2 0x8000 ->
  0x97BB -> 0xADEE -> 0xBA3A -> 0xC000 over 0.4 s; 0x0359 112 -> 103 when bit 3 sets.

## For the plant

- RUTH gives **no runners-open air gain** to build a runner-dependent efficiency from. Its only
  runner-dependent air says open is 5-13 % lower than closed at the same speed, and the open
  table equals 1:2ACC; read as used, the closed side (1:249A row 9 / 128, below about 3275 rpm) is
  7-9 % above 1:2ACC from 1800 to 3200 rpm, and the open side (1:41CA row 9 / 128) is 1:2ACC.
- The 220 N m at 4250 rpm is therefore not reached by runner air from this calibration: at 4250
  RUTH's open-runner air is 0.83-0.84 of a standard cylinder, as 1:2ACC (INFERENCE; the TP-air
  tables are a backup model, not a measurement).
- If the plant models the runners, the calibration's evidence is a **combustion** change (the MBT
  adder 1:47EC, +8 to +12 degrees open), which belongs with the burn (`[model] burn_ref` per
  runner state), not the efficiency curve. A runners-closed efficiency from 1:249A row 9 would be
  INFERENCE, weak, and should carry that label.
- A runner-dependent efficiency needs a source outside RUTH: Ford's Duratec 25 torque curve with
  the IMRC held each way, or a dyno record (UNKNOWN).

## Open

1. Whether actuated = open (INFERENCE from the request schedule); Ford's IMRC description for the
   1997 Mondeo 2.5 would confirm it. If actuated were closed, the table pair would read the other
   way round and 1:2ACC would be the closed air.
2. The barometric learn as a closed-runner part-throttle cross-check: in a 2500 rpm / 40 % and a
   2000 rpm / 60 % hold, 0x089A sat at 0xDD74-0xDD9D (27.7 inHg at sea level) and 0x0256 at
   0xE9-0xFA while the steady RAM gives a ratio near 0xFF; the learn's run conditions after the
   learn time 0x13EE passed 0x0140 were not traced.
3. Pointer-based readers of the runner RAM (the status word 0x1641 is one).

## The position sense, settled (2026-11-29)

- **FACT (code, 8:EF60-8:EFBB, 8:EFEF-8:F012).** The window function sets bit 5 of each monitor
  byte when the A/D word lies in [1:2378, 1:237A] and clears it in [1:2374, 1:2376]; outside both
  it holds. Bit 3 of the position byte (read by the throttle-air code at 8:2EED to pick 1:41CA) is
  set only when both channels' bit 5 is set: the actuator reads "moved". RUTH's windows put moved
  at 1.59 V or less and rest at 1.60 V or more (the Duratec file's `runner_feedback_*` srcs).
- **FACT for the Contour 2.5 (Ford, 1998 Contour V6 VIN L, pinpoint test HU, Intake Manifold
  Runner Control drive-cycle PID table):** the IMRC monitor reads 5.0 V when OFF and 0.6 V when ON;
  OFF from idle to 3000 rpm, ON above 3500. So RUTH's "moved" (low voltage) is Ford's ON, the
  high-speed state.
- **INFERENCE (strong), ON is open:** Ford's engine description ("lower intake manifold switching
  system to optimize torque and power output"), MOTOR July 2009 on Ford IMRC ("Below approximately
  3000 rpm ... plates remain closed ... at higher rpm ... the IMRC plates open") and Contour
  owners ("below 3700 or so, the IMRC closes off the short ones") all put the plates open at high
  speed.
- **So:** 1:41CA is the runners-open throttle-air table and 1:249A the closed one, as above. Its
  wide-open row is 5-13 % below the closed table's at the same speed. RUTH's calibration holds no
  runners-open air gain; these are its backup (MAF-substitute) models, whose throttle-air table also
  reads 1.4-1.8 times the air at idle (R13b.5), so neither row is taken as the engine's measured air.
