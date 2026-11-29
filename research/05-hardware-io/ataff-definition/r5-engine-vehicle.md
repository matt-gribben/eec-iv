# RUTH (ATAFF) R5: the Duratec engine file and the Mondeo vehicle file

2026-11-28, branch `claude/busy-gauss-4n3rk0` (worktree `worktree-agent-aa49da17b80d55aff`), RUTH
full build step R5 (`emulator/docs/plans/ruth-full-build.md`). Labels as the other notes: FACT =
code bytes, a run or a fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN.
Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`.

Section 1 lists what changed and what is left; sections 2 to 5 hold the evidence. The session
ran close to its usage limit, so some candidates were found and not applied: they are in "Left".

## 1. Done and left

| # | Where | Change | Label and source |
|---|---|---|---|
| 1 | engine file `[plant]` | `injector_low_flow` 2.6632 g/s, `injector_flow` 2.5505 g/s, `injector_breakpoint` 0.0031903 g (were 2.33 / 2.33 / 0, fitted) | values FACT from the ROM (1:32AC, 1:32AA, 1:25DA), unit INFERENCE (strong): `r3-fuel-scaling.md` sections 1 to 3. Cross-check in section 3 |
| 2 | engine file `[plant]` | `stoich` 14.64 is now FACT | 1:34C4 = 0x3A8F / 1024 |
| 3 | engine file `[geometry]` | `displacement` stays 2543 cm3; the CONFLICT with ADAC's 2495 is settled | section 2 |
| 4 | ledger `[function.maf]`, `[ram.maf]` | `y_scale` / `scale` 0.1 -> 0.142574 kg/h | `r3-fuel-scaling.md` section 3 |
| 5 | ledger `[function.fn_32b0]` | `role = "injectors.dead_time"`, `axes = "as_role"`, group fuel | FACT (code and run) |
| 6 | ledger `[machine]` | `power_on_ram = ["0x0B00..0x0BAB 0xFF"]` | INFERENCE, as CDAN4's |
| 7 | ledger `[ram.pw1]`, `[ram.pw2]` | scale 0.0128 -> 0.0106667 ms, the offset is not in the word | FACT |
| 8 | ledger `[machine] captures`, `[signals] vss` | `0x0C18 periods 2 count_hz 900000 divider 0x0C14`; `vss = cap:0x0C18` | registers FACT (code), count rate INFERENCE; section 5 |
| 9 | Mondeo file `[wheels]` | `vss_pulses_per_mile` 8000 | 1:524A = 8000 (value and use FACT, unit INFERENCE, confirmed by run); section 5 |
| 10 | `src/bus65.rs`, `src/ledger.rs`, `ledger-format.md` | a capture entry may name a `divider` register (generic) | section 5 |
| 11 | tests | `eec_v_ios::a_capture_divider_widens_the_measure`, `ruth::ruth_reads_road_speed_and_cuts_fuel_on_the_overrun` (new). No existing test was changed | section 5 |

Left:

1. Engine file candidates found and **not applied**: `thermostat_open` 92 degC and
   `thermostat_full` 106 degC from the workshop manual (section 4; the file has the 89 / 100
   stand-in); `[plant] max_rpm` above RUTH's 7000 rpm cut (6400 hides both rev limits,
   `r2-spark.md`). The header note's "No displacement constant was traced" and
   `ratings.idle_rpm`'s "not traced in RUTH" (1:520A = 725 rpm) are stale text.
2. The Mondeo file: gears and final drive are confirmed against the workshop manual page fetched
   today and by run (section 5). Tyre, mass and CdA were not re-checked against new sources.
3. `throttle_bore` stays a PLACEHOLDER (section 4); VE and the volumes have no source.
4. The unmetered-air constant's physical path and what the hot-air term corrects (section 4).
5. `tests/breathing_natural.rs`: RUTH's idle vacuum moved to about 19.5 inHg (section 3); whether
   its 1 inHg allowance is still needed for any engine was not checked.
6. Ledger notes of 1:325E, 1:3277, 1:3290 still say "each bank's slope word"
   (`r3-fuel-scaling.md` section 11); `[ram.vss]`'s src still says "not confirmed by a run" (it is
   now: section 5); `r2-io-monitors.md` names 0x0C2C as vehicle speed (it is the output-shaft
   input; section 5). Not edited, to keep the ledger merge clean.
7. What the real device shows between a divider write and the next full periods (section 5).

**Done after the merge (2026-11-28, branch `claude/affectionate-albattani-xd77hv`):** left items 1
and 6. The thermostat is 92 / 106 degC (FACT: the manual's 303-03 specifications, fetched again
today, one figure for the Mondeo range, `S-WM97-COOL`); `[plant] max_rpm` is 7600, labelled a
PLACEHOLDER model ceiling above RUTH's 7000 rpm cut (as r2-spark.md run 2), not an engine figure;
the header's displacement text and `ratings.idle_rpm` now cite 1:3004 and 1:520A (0x5AA0 >> 4 =
1450, rpm x 2 = 725). The ledger's notes of 1:325E, 1:3277, 1:3290 and their tables name the two
slopes as above and below the breakpoint; `[ram.vss]` is FACT by run; `r2-io-monitors.md` marks
0x0C2C as the output shaft. Items 2 to 5 and 7 stay open.

**RUTH's warm idle settles later since the fuel scaling (FACT, code and runs of 2026-11-28).**
`tests/breathing_natural.rs` read two 20 s means after 100 s of idle and they disagreed (709 rpm
at 33.0 kPa, then 720 rpm at 35.1 kPa). The idle-air request is 0x0272 = 2 x 0x109E + 0x026E +
0x1300 (8:6DC1-8:6DEF, trace-1 D7), and 0x1300 = 2 x (cell [0x08B0 + 2 x 0x0287] / 2 + 0x136C /
2 + 0x1372 + 0x1374) (8:6D12-8:6D3D), where 0x136A/0x136C integrates the speed-error term 0x1226
(8:6CD5-8:6D05, limited by 1:379C / 1:379E). Logged every 4 s from a hot start in a 20 degC
shop: 0x109E stays 1108, 0x026E 0, the keep-alive cells 0x08B0-0x08B4 0 (a first power-up),
0x1372 and 0x1374 0, and 0x1300 = 0x136C climbs from -701 at 60 s to +268 at 136 s while the
engine idles 10-30 rpm under the target 0x118C = 11600 (725 rpm); the air goes 10.0 to 17.2
kg/h and the manifold 23.9 to 35.3 kPa. From about 150 s it holds (741 +/- 10 rpm, 34.8 to 33.1
kPa to 250 s as the intake air cools from 39 to 35 degC; 0x118C steps to 11856 at about 150 s,
not traced). The thermostat change is not the cause (the same run with 89 / 100 degC gives the
same air to 0.1 kg/h). The test now waits 160 s. Idle vacuum 19.7 inHg: RUTH no longer needs
the 1 inHg allowance (left item 5); the other engines were not rechecked for it.

**The adaptive tables are keep-alive memory; a reset refills them (FACT, code and runs of
2026-11-28).** With the fuel scaling right, three tests that pass a key cycle or a reset failed:
`ruth_obd::mode_04_clears_the_stored_codes` and two `ruth_pats` starts stalled, and
`route_c_is_the_ledger_route_and_d_is_selectable` was under 600 rpm. In each the trim word 0x0890
read 0x0080 (-50 %: the cells at 0) and the engine leaned out from lambda 1.0 to 1.6 in 4 s and
stalled. Before the fuel scaling the same half trim was hidden by fuel that read 1.43 rich.
Two causes, both host models, not the ROM:

- Key cycle: the ledger's KAM range 0x0800-0x0AFF left out the adaptive tables 0x0B00-0x0BAB, so
  key-off zeroed them while their sum 0x0874 (inside the range) stayed 0x5600. RUTH checks the
  tables against the sum only when the KAM-lost flag R58 bit 7 is set (0:99F7-0:99FA calls
  0:9D05), and the signatures in 0x0800-0x0AFF were kept, so it never refilled them: no board
  gives that state. `[profile] kam` is now 0x0800-0x0BFF (INFERENCE: the strategy treats the
  tables as kept with the signature pages; the boot clears nothing in 0x0800-0x0CFF and 0x0C00 up
  is the device window; 0x0BAC-0x0BFF not traced).
- Reset: the session's reset rebuilt the machine with all RAM 0 and without the ledger's
  `captures` and `device_select`, so the cells were 0 under a sum of 0 (the first-power-up case
  `power_on_ram` answers) and the road-speed capture was gone. The reset now fills
  `power_on_ram` and keeps both device lists, as a load does (generic; test
  `ruth::a_reset_rebuilds_ruths_machine_as_at_load`).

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

**Throttle sensor (applied 2026-11-29).** The Mondeo 1997 workshop manual gives no TP voltages:
303-14 describes "a rotary potentiometer ... supplied with a reference voltage by the PCM", and its
specifications page has only the bolt torque. Ford's PC/ED Pinpoint Test DH for the US twin (1998
Contour 2.5 V6, VIN L; copies in `../boards/eec-v/c421-contour-1998/tp-*.png`) gives them (FACT for
the Contour):

- Signal against throttle angle (figure AA0491-A): idle band 0.650-1.250 V (0-15 degrees), with the
  nominal point at its middle (about 0.95 V); nominal 1.49 V at 28 degrees rising 0.44 V every 8
  degrees to 3.69 V at 69; wide-open band 3.69-3.91 V at 83 degrees (3.910 printed), the nominal
  line about 3.81 V there (read off the plot by pixel measurement against the 3.25 and 3.69 ticks,
  INFERENCE). The angle axis is not to scale between 69 and 83 degrees.
- P1124 KOEO/KOER window 0.66-1.20 V (DH1); P1120 below the closed range 0.17-0.49 V (DH3); P0122
  below 0.17 V (DH11, matching RUTH's 34 counts); the open-circuit jumper check reads above 4.60 V
  (DH11), where RUTH's own P0123 limit is 981 counts (4.79 V); VREF 4.0-6.0 V (DH12).

That the Mondeo sensor gives the same is INFERENCE: the dealer catalogue lists one sensor,
F5RZ-9B989-B / -BA (Motorcraft DY968 / CX1528), for the 1997-99 Contour and Mystique 2.5 and the
1999-2001 Cougar 2.5, and an aftermarket seller lists F5RF-9B989-BB for the Australian Mondeo V6;
no Ford number for the Mondeo Mk2 2.5 sensor, and no maker or data sheet, was found.

What RUTH does with the signal (FACT, runs 2026-11-29, warm, neutral, throttle stepped 50-100 %):
it works from the rise above its closed reference (0x017A), not the absolute signal. A rise of
32000 (500 counts) forces wide-open fuelling (0x03AB bit 7: function 1:36C0, flat 32000, at
9:7E81-9:7EA0), and 35200 (550 counts, 1:494C + 1:4830) sets the wide-open mode Rca = 1. The
absolute byte 0x154C (counts / 4) is only what OBD PID 0x11 reports, so a real sensor never shows
100 % there. Fuel and spark come from the metered air; the TP signal picks closed, part or wide
open, the transient terms and the throttle-air substitute.

**The Contour's wide-open figure does not fit RUTH.** When cranking (R5F bit 7), RUTH cuts the
fuel (clear flood) when the rise above its learned closed value reaches 1:3E48 = 38400 (600
counts): 9:6C1A compares the two and 9:6CA2-9:6CB2 zeros the fuel words (FACT, code). The learned
closed value R7D (0x017C) does not survive a key cycle in the emulator: at key-on it reads 0, the
default path loads 1:2072 = 0x3E80 (250 counts) within about 20 ms, and with the pedal up it learns
down to the plant's 194 in about 5 s (run 2026-11-29: 0x3E80, 0x35D4 at 2 s, 0x30A8 at 6 s). So a
clear-flood crank needs a wide-open signal of at least 794 counts (3.88 V) once the value is
learned, 815 (3.98 V) after the 2 s the built-in `flood-clear` waits, and 850 (4.15 V) when the
pedal is floored at key-on. The Contour's nominal 780 (3.81 V) meets none of them: the wide-open
flag R54 bit 0 sets (0x8980) but the fuel stays on and the engine starts, which failed
`flood-clear` on RUTH. Its band top, 3.91 V (800 counts), meets only the learned case. Ford would
not calibrate a clear-flood that the sensor cannot reach, so the Mondeo's throttle or sensor very
likely reads higher than the Contour's at full throttle (INFERENCE from the calibration). The ROM
bounds it from below as above and from above at RUTH's P0123 limit of 981 (4.79 V). Open: why the
value re-defaults at each key-on, since 0x08E6 holds 0x5780 (above 1:2078) through the key-off and
R13b.2 has the default only on a keep-alive loss; it is either RUTH's power-up or how the
emulator powers the module down, and it moves the bound between 794 and 850.

**Ford's 1999 graph settles the wide-open figure (applied 2026-11-29).** The 1998 graph above is
schematic: its angle axis is not to scale between 69 and 83 degrees, and it labels wide open as a
range, 76-94 degrees, so 3.81 V is not a reading. The 1999 Mercury Cougar 2.5 VIN L and Contour
2.5 (VIN L and G) manuals print instead Ford's TP sensor graph in two rotations (figures
AA3324-B and AA3325-B; copies `tp-1999-*.png`): idle 0.95-0.96 V (19 %), about 1 V per 20
degrees, level at **4.65 V (93 %)** from wide-open throttle, +-3 %; their pinpoint steps DH20 and
DH21 give 93 % (4.65 V) as the TP PID's maximum (FACT for Ford's sensor; read from the images).
The Cougar 1999-2002 2.5 takes the same sensor as the Contour (F5RZ-9B989-B / -BA, Motorcraft
DY968), and an aftermarket listing gives the Australian Mondeo ST24's sensor (F5RF-9B989-BB, the
same family) as anticlockwise, the AA3325-B curve (INFERENCE for the Mondeo). 4.65 V meets
every bound RUTH sets (794-850 counts for clear flood, below 981 for P0123), which the 1998
reading did not.

Applied: `tp_closed` 176 to 194 counts (0.95 V) and `tp_wot` 900 to 951 counts (4.65 V), both
INFERENCE (Ford's sensor graph, not a Mondeo measurement). On RUTH: OBD PID 0x11 reads 18.8 %
closed and 93 % at full throttle; the rise at full throttle is 757 counts, so wide-open fuelling
comes from about 66 % of the pedal, the wide-open mode from about 73 % and clear flood (from the
learned closed value) from about 79 %. 951 is 30 counts below P0123; Ford's +-3 % band reaches
about 4.8 V, so a sensor at the top of its tolerance would set RUTH's P0123 at full throttle
(INFERENCE, not run). Still open: the Mondeo throttle body's own stop angle and a logged
wide-open reading from a European Mondeo 2.5 or Cougar 2.5; the European parts listings conflict
(988F-9B989 numbers, unchecked).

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
for 0x0C2C).

**The generic extension:** `divider 0xHHHH` on a `[machine] captures` entry
(`emulator/docs/plans/ledger-format.md`). The device times every N-th edge and the register
reads back (RUTH takes its count from 0x0C14 at 8:3C7C: with the register reading 0 the count
went to 0 and the speed stayed 0, run drive1). A write restarts the measure, the stamp standing
still and the periods reading 0 until every period register holds a full period (INFERENCE: RUTH
takes a nonzero pair after a change as valid at once, 8:3DE7-8:3E05; what the real device shows
in between is UNKNOWN).

**Runs** (the probe, nothing poked or held; a 20 degC shop, a hot start, 70 s of idle, then a
drive through the gears at 30 % throttle):

| What | Reading | Against |
|---|---|---|
| Speed byte 0x1019 at 59.5 mph | 0x77 = 119 | mph x 2: FACT by run (with 8000 pulses a mile and the 900 kHz count) |
| Divider 0x1191 | 1, 2 from about 26 mph, 4 from about 47 mph, back to 2 at 35 mph | the thresholds of 8:3E07-8:3E4C |
| Ratio byte 0x100F (rpm per mph) in second, third, fourth | 121, 80 to 81, 56 to 57 | the ROM's own points 120, 80, 57 (1:78D6): gear set A, 3.82 and the 0.298 m tyre fit |
| Throttle closed in third at 45 mph, 3387 rpm | Rc3 = 0xC2 within 2 s: **the decel fuel cut**; no injector pulses, R60 bit 4 set, lambda word 0x8000 | `r3-closed-loop.md` section 6 |
| Coast-down | the cut holds from 3387 rpm down; it ends between 1055 and 1015 rpm (R77 0x107B to 0x0FDD) | 1:348A = 1050 rpm: FACT by run |
| After the cut | fuel back, lambda 1.39 then 1.00 within 2 s, loop closed, 950 rpm in gear at 12 mph, no stall | |

So the per-gear points of 1:78D6 are engine speed over road speed in rpm per mph (FACT by run),
which makes the vehicle file's gear set A a stronger INFERENCE than before.

## Sources

- Mondeo 1997 workshop manual (workshop-manuals.com, fetched 2026-11-28): 303-04B description
  and specifications, 303-12 description and air cleaner outlet pipe 2.5L, 303-01B upper intake
  manifold, 303-03 specifications, 308-03 specifications.
- Ford SVT Contour supplements, 1998 p. 12 and 2000 p. 8 (fetched; URLs in the engine file's
  `[sources]`, S-SVT98 and S-SVT00).
- Ford 1998 Contour V6-153 2.5L DOHC VIN L SFI, Pinpoint Test DH - Throttle Position (TP) Sensor
  and Normal Scan Data Values, via Operation CHARM (fetched 2026-11-29; URL in the engine file's
  `[sources]`, S-C98-DH); Mercury 1999 Cougar V6-153 2.5L DOHC VIN L SFI, Pinpoint Test DH,
  Tables and Graphs and steps DH1-DH24 (S-C99-DH). Parts: fordpartsgiant.com F5RZ-9B989-B and -BA; RockAuto SMP TH198
  interchange (pk=41436); sensorgal.com (F5RF-9B989-BB, Mondeo HE V6).
- Search summaries only (the hosts refuse a fetch): autodoc.co.uk and fiveomotorsport.com on
  Bosch 0 280 155 771; fordservicecontent.dealerconnection.com 1999 PCED fuel pressure.
