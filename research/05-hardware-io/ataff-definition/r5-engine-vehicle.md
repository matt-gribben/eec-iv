# RUTH (ATAFF) R5: the Duratec engine file and the Mondeo vehicle file

2026-11-28, branch `claude/busy-gauss-4n3rk0` (worktree `worktree-agent-aa49da17b80d55aff`), RUTH
full build step R5 (`emulator/docs/plans/ruth-full-build.md`). Labels as the other notes: FACT =
code bytes, a run or a fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN.
Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`.

**State of this note: a checkpoint.** Section 1 lists what is finished and what is not. The work
was cut short by the session's usage limit; sections 2 to 5 hold the evidence gathered so far.

## 1. Done and left

Done and committed:

| # | Where | Change | Label and source |
|---|---|---|---|
| 1 | engine file `[plant]` | `injector_low_flow` 2.6632 g/s, `injector_flow` 2.5505 g/s, `injector_breakpoint` 0.0031903 g (were 2.33 / 2.33 / 0, fitted) | values FACT from the ROM (1:32AC, 1:32AA, 1:25DA), unit INFERENCE (strong): `r3-fuel-scaling.md` sections 1 to 3. Cross-check in section 3 below |
| 2 | engine file `[plant]` | `stoich` 14.64 is now FACT | 1:34C4 = 0x3A8F / 1024 |
| 3 | engine file `[geometry]` | `displacement` stays 2543 cm3; the CONFLICT with ADAC's 2495 is settled | section 2 |
| 4 | ledger `[function.maf]`, `[ram.maf]` | `y_scale` / `scale` 0.1 -> 0.142574 kg/h | `r3-fuel-scaling.md` section 3 |
| 5 | ledger `[function.fn_32b0]` | `role = "injectors.dead_time"`, `axes = "as_role"`, group fuel | FACT (code and run) |
| 6 | ledger `[machine]` | `power_on_ram = ["0x0B00..0x0BAB 0xFF"]` | INFERENCE, as CDAN4's |
| 7 | ledger `[ram.pw1]`, `[ram.pw2]` | scale 0.0128 -> 0.0106667 ms, the offset is not in the word | FACT |

Written but **not finished, not yet run** (committed so the work is not lost):

- `emulator/src/bus65.rs`, `src/ledger.rs`, `docs/plans/ledger-format.md`: a `divider 0xHHHH` key
  on a `[machine] captures` entry (section 5). It compiled at the checkpoint only as far as the
  build had got; no test of it exists yet and the suite has not been run on it.

Left to do, in order:

1. Build and test the capture divider (a unit test beside `capture_edges_follow_stops_and_long_periods`
   in `tests/eec_v_ios.rs`).
2. RUTH's ledger: `[machine] captures = ["0x0C18 periods 2 count_hz 900000 divider 0x0C14"]`,
   `[signals] vss = cap:0x0C18`; the Mondeo file: `wheels.vss_pulses_per_mile = 8000` (ROM
   1:524A, section 5). Then a run: drive, read 0x1019 against mph (expected mph x 2), 0x100F in
   each gear against the five points 190/120/80/57/42 of 1:78D6, and a coast-down in gear from
   above 1150 rpm with the throttle closed to see Rc3 bit 7 (the decel fuel cut,
   `r3-closed-loop.md` section 6). **The decel fuel cut has not been reached yet.**
3. Engine file candidates found but not applied: `thermostat_open` 92 degC and `thermostat_full`
   106 degC from the workshop manual (section 4), `[plant] max_rpm` above RUTH's 7000 rpm cut
   (6400 hides both rev limits, `r2-spark.md`); the header note's "No displacement constant was
   traced" and `ratings.idle_rpm`'s "not traced in RUTH" (1:520A = 725 rpm) are stale.
4. The Mondeo file: gears and final drive are confirmed against the workshop manual page fetched
   today (set A, 3.82; unchanged). Tyre, mass and CdA were not re-checked.
5. The full suite, clippy and the EEC-IV regression have **not** been run on these changes. Only
   `tests/ruth.rs` (5 passed) and `tests/defs_files.rs` (33 passed) were run, after change 1 to 7.
6. `tests/breathing_natural.rs`: RUTH's idle vacuum has moved (section 3); the 1 inHg allowance
   may no longer be needed for RUTH. Not checked.
7. The Status entry in `ruth-full-build.md`; delete `emulator/tests/probe_r5.rs` if present (an
   untracked copy of `tools/probes/probe_r3d.rs`).
8. Ledger notes of 1:325E, 1:3277, 1:3290 still say "each bank's slope word"
   (`r3-fuel-scaling.md` section 11); not edited.

## 2. Displacement: the CONFLICT is settled for 2543 / 2544 cm3

- Workshop manual: 2543 cm3 up to 99.75 MY (FACT). Calculation: 2543.7 cm3.
- Ford's own SVT Contour supplements, 1998 and 2000: "Displacement 2,544 cc / 155 cid" (FACT,
  fetched; the SVT shares the bore and stroke).
- The ROM (INFERENCE, strong): the standard air charge 1:3004 = 4803 x 2^-22 lb = 0.5194 g =
  424.0 cm3 at 1.225 g/L, 2544 cm3 for six cylinders. Ford's rule for this constant,
  4.4256e-5 lb x CID / cylinders (`emulator/docs/plans/engine-physics.md`, the SARCHG row), gives
  155.25 in3 = 2544 cm3. An engine of 2495 cm3 would hold 4710.
- So 2543 and 2544 are one engine, cut or rounded, and ADAC's 2495 is wrong for this car: it is
  near the 99.75 MY engine's 2499 cm3 (bore 81.66 mm).

## 3. Runs before and after the fuel changes (1 to 7)

Probe: `tools/probes/probe_r3d.rs` copied to `emulator/tests/probe_r5.rs`; the routines are runs
B, C and D of `r3-fuel-scaling.md`. Nothing is poked or held; `hold` is the dyno.

| Point (run B) | Before: load word, commanded, plant lambda | After |
|---|---|---|
| idle, 122 s, closed loop | 0.265, 1.00, 1.001 / 0.996 | 0.257, 0.99, **0.999 / 1.000** (trim 0xF4 / 0xF3) |
| 1500 rpm / 10 % | 0.753 (open loop), 0.883, 1.169 | 0.522, closed loop, 0.994 / 0.992 |
| 2500 rpm / 25 % | 1.023, 0.883, 1.206 | 0.717, closed loop, 1.005 / 0.986 |
| 3500 rpm / 50 % | 1.142, 0.883, 1.227 | 0.804, 0.883, 0.874 |
| 4500 rpm / 100 % | 1.178, 0.828, **1.159** | **0.828**, 0.828, **0.822 / 0.821** |
| 6000 rpm / 100 % | 1.156, 0.828, **1.159** | **0.812**, 0.828, **0.823** |

- Before, the load word read 1.43 high (the MAF unit) and the plant ran 40 % lean of the command
  at wide open. After, the MAF word x 0.142574 equals the plant's air flow at every point (346.03
  against 346.12 kg/h at 4500 rpm) and the plant's lambda is within 1 % of the command.
- Open-loop entry at wide open: R60 = 0x90 (bit 7, load at or above fn 1:3316 = 0.75, and bit 4,
  open loop), R68 = 0x41. Confirmed on the merged N1 plant. Barometric learn 0x089A = 29.90 inHg.
- Closed-loop idle (run D, ten samples 7 s apart): 0.993 to 1.009 on bank 1, 0.993 to 1.005 on
  bank 2. The adaptive cells learn down to 0xF4 (-4.7 %): the module's own unmetered-air term
  (section 4), which the plant has no path for.
- Wide open in open loop with hot intake air (run C, ACT 47 to 60 degC): plant 0.794 to 0.811 on a
  command of 0.828, 2 to 4 % rich: the hot-air term (+2.5 % from 120 degF) and the adder. At ACT
  44 degC, 6400 rpm: 0.758 on 0.761.
- Idle moved: 16.4 to 17.2 kg/h at 34 to 35 kPa (19.5 inHg of vacuum) where it was 12.1 kg/h at
  26.9 kPa (22 inHg). Not explained yet (the load word, and so the idle spark, read 1.43 high
  before). It is inside Ford's 15 to 22 inHg.

**Injector cross-check (INFERENCE).** The Mondeo and Cougar 2.5 V6 injector Bosch 0 280 155 771
is listed at 137 g/min static at 3 bar (search summary; the pages refuse a fetch). Ford gives
379 kPa (55 psi) for the 2.5 V6 SVT (fetched) and 310 to 415 kPa for the Contour, Mystique and
Cougar 2.5 (1999 PCED, search summary); the Mondeo's regulator is referenced to the plenum
(workshop manual 303-04B, fetched), so the pressure across the injector is constant. 137 g/min x
sqrt(3.79 / 3.0) = 154 g/min = 2.57 g/s, against the ROM's 2.5505: **agrees to 0.6 %**. The
Mondeo's own regulator pressure was not found, and the SVT supplement calls its injectors
"19 lb/hr" (a nominal rating; the ROM's slope is 20.2 lb/h).

## 4. The plant points, and what was sourced

**Unmetered air (1:3158).** Traced further (FACT, code): the adder R8D at 8:2E6D-8:2E9A sums three
air flows that reach the manifold without passing the meter:

- the constant 1:3158 = 61 (0.225 g/s);
- word 0x1004 = (purge duty word 0x1112 - 1:6650) x 1:3E1A >> 16, at most 0x800 (8:2E44-8:2E66):
  the air through the canister purge valve;
- word 0x1006 (8:2D93-8:2E33): a pulse of 1:3150 = 492 that decays at 1:3152 for up to 1:3154,
  started on each change of R6A bit 5, the brake switch (8:3730): the brake servo's air.

So the name "air not seen by the meter" is INFERENCE (strong). The workshop manual (fetched)
puts both crankcase breather pipes on the air cleaner outlet pipe, after the air meter
("Disconnect the breather pipes", 303-12, air cleaner outlet pipe 2.5L; "Two positive crankcase
ventilation hoses" on the air intake hose, 303-01B upper intake manifold), so the crankcase's
fresh air is metered and the PCV layout does not supply the constant. What path the constant
stands for (leakage past shafts and seals, or a calibration allowance) is UNKNOWN, hardware.
**Decision: not modelled.** No source gives a physical path of that size; the plant runs about
5 % rich at idle in open loop for it, and in closed loop the adaptive cells learn it (0xF4).
Labelled as a known effect.

**Hot intake air (1:3138).** 13 / 512 from 120 degF, 0 to 110 degF; its partner fn 1:3144 (ECT) is
flat 0. What it corrects is not decided by the code and no source was found. UNKNOWN; the plant
has no such effect and runs 2.5 % rich in open loop with ACT above 49 degC. Known effect.

**Throttle and breathing.** Ford gives the SVT's throttle body as 60 mm and its air meter as
70 mm (fetched); the SVT's body is the larger one, so the standard engine's bore is below 60 mm.
No figure for the standard body was found (several searches). `throttle_bore` 58 mm stays a
PLACEHOLDER, now bounded above by a FACT. VE and volumes: no source found; unchanged.

**Other sourced figures (fetched, not applied yet):** thermostat opens 92 degC, fully open
106 degC (303-03 specifications); MTX-75 set A 3.417 / 2.136 / 1.448 / 1.028 / 0.767, 2.5
Duratec-VE final drive 3.82 (308-03 specifications; the vehicle file already has them); SVT
redline 6750 rpm with "fuel shut-off at 7,000 rpm", which is RUTH's own cut (1:6450).

## 5. Vehicle speed: the input is the device at 0x0C18, not 0x0C2C

`r2-io-monitors.md` named the period capture at 0x0C2C as vehicle speed. The trace (FACT, code):

- 0x0C2C (0:239B-0:2407) feeds word 0x1200, which 0:2D97 and 8:92B4 turn into a shaft speed with
  1:4F97 = 4 pulses a revolution: the output-shaft input of the automatic's code, as FTE1's.
- **Vehicle speed** 0x1016 / 0x1018 / 0x118E comes from 8:3B5C: with 1:2069 = 00 it reads the
  device at **0x0C18** (stamp 0x0C18 / 0x0C19, two 24-bit periods at 0x0C1A and 0x0C1C,
  8:3B7F-8:3B98, 8:3D69), the same registers as FTE1's `cap:0x0C18`.
- **Pulses per mile: 1:524A = 0x1F40 = 8000** (8:3EF9), the divisor of the speed. FACT (value and
  use); that the unit is pulses per mile is INFERENCE from the round number and FTE1's 8000.
- **The device has a programmable divider.** 8:3E6F-8:3EC2 writes the count 0x1191 to the word
  0x0C14 (and 1 to 0x0C16, 0 to both period registers, under an unlock of 0x0C88 / 0x0C80 and
  bit 2 of 0x0C8E). 8:3E07-8:3E4C doubles the count when the newest period is under 1:5252 = 20
  x 878 counts (19.5 ms) and halves it above 1:5250 = 51 x 878 (49.8 ms), and 8:3F1F multiplies
  the speed by the count in use (0x1192). At 8000 pulses a mile this starts at 23 mph, so a
  capture that ignores the divider reads wrong above that speed.
- 1:5248 = 02: with no new edge for two passes of timer 0x1743 the speed words are zeroed
  (8:3C31-8:3C7A).

The count rate: [Ree+54] = 1:85D2 = 878 = 900000 / 1024 (INFERENCE: a 900 kHz count, as R2 found
for 0x0C2C). To be confirmed by the run of "Left to do" 2.

The generic extension written for this: `divider 0xHHHH` on a capture entry
(`emulator/docs/plans/ledger-format.md`). The device then times every N-th edge; a write
restarts the measure, the stamp standing still and the periods reading 0 until every period
register holds a full period (INFERENCE: RUTH takes a nonzero pair after a change as valid at
once, 8:3DE7-8:3E05; what the real device shows in between is UNKNOWN).

## Sources

- Mondeo 1997 workshop manual (workshop-manuals.com, fetched 2026-11-28): 303-04B description
  and specifications, 303-12 description and air cleaner outlet pipe 2.5L, 303-01B upper intake
  manifold, 303-03 specifications, 308-03 specifications.
- Ford SVT Contour supplements, 1998 p. 12 and 2000 p. 8 (fetched; URLs in the engine file's
  `[sources]`, S-SVT98 and S-SVT00).
- Search summaries only (the hosts refuse a fetch): autodoc.co.uk and fiveomotorsport.com on
  Bosch 0 280 155 771; fordservicecontent.dealerconnection.com 1999 PCED fuel pressure.
