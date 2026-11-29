# RUTH (ATAFF) R9: the inputs with no plant mechanism, traced and modelled

2026-11-29, RUTH full build step R9 (`emulator/docs/plans/ruth-full-build.md`). Labels as the other
notes: FACT = code bytes, a run or a fetched document; INFERENCE = reasoned, with what would
confirm it; UNKNOWN; PLACEHOLDER = a stand-in value, tracked. Addresses are `bank:addr` in
`research/09-calibrations/ATAFF/roms/RUTH.bin`; RAM bases as `r2-io-monitors.md` section 1
(Rd4 = 0x0380, Rd8 = 0x0880, Re0 = 0x1180, Re2 = 0x1280, Re4 = 0x1380, Re6 = 0x1480, Rf2 = 1:2348,
Rf6 = 1:36DE, Rfa = 1:4824, Rfe = 1:63F4, read in a run; offsets are signed bytes).

The starting point (run, before this step): after 90 s of warm idle the fault records 0x09E4
(P1309), 0x0946 (P1518) and 0x0974 (P0443) read 0x28C1, pending; the monitor words 0x1130 and
0x0372 read 0; the pressure feedback 0x036C reads 0x8000; 0x12F0, 0x08EC and 0x1220 read 0.

## 1. The intake-runner monitor (ad:13, P1518)

FACT (code):

- 8:EF60 passes the monitor word 0x1130 to 8:EFEF, which sorts it into two windows of 1:2374-1:237A:
  at 0x51C0 to 0xFFC0 (327 to 1023 counts, 1.60 V and up) it clears bit 5 of the state byte 0x1141;
  at 0 to 0x5180 (0 to 326 counts) it sets it; between the two it changes nothing. A reading in a
  window also clears the out-of-window counter 0x175A.
- 8:ED98 compares that state with the command, bit 1 of 0x1140: state bit 5 set (pin low) with the
  command bit clear feeds the filter 0x113A, state bit 5 clear (pin high) with the command bit set
  feeds 0x113E; past their limits (1:2362-1:2365) the faults follow, P1518 at 8:EE88 (record
  0x0946).
- The output R9C bit 3 is the command bit, with 1:2358 = 00 (8:F018-8:F029; run: 00): the
  compare wants the pin low (state bit 5 set) with the command bit set.

So the pin reads **low while R9C bit 3 is set and high while it is clear** (FACT for the two
windows; the polarity as corrected below).

**Model: the runners are the engine's, the output and the input are the module's.** Whether
an engine has switched runners, how fast they move and whether they report their position is
hardware of the engine, so it is in the engine file: `[induction] runner_kind`, `runner_travel`
and, where the actuator has a position switch, `runner_feedback_rest` and
`runner_feedback_moved` (the line's volts at the module with the runners at rest and moved). The
ledger keeps what is the module's: `[plant.inputs] runner = [["imrc_mon", "imrc", 1000]]`, the
feedback input, the runner output, and the counts the input rests at with nothing connected.
The plant moves the runners toward the output's state over the travel time and puts the
switch's level on the input (rest below half travel, moved above); on an engine whose file gives
no switch the input stays at the open line's level, so a strategy that checks the position sets
its fault there, as it would on that engine.

- Duratec file: kind IMRC; travel 0.5 s, PLACEHOLDER (no figure found; inside the time RUTH's
  filters allow); feedback 3.3 V at rest and 0.8 V moved, PLACEHOLDER levels in the middle of
  RUTH's two windows (FACT). What the line physically is (a switch on the actuator, or the
  driver's load line) is UNKNOWN.
- Open line: 1000 counts, PLACEHOLDER (INFERENCE: a switch to ground needs a pull-up in the
  module; the network is hardware). With it a module that expects the line low while it drives
  the runners finds it high: RUTH's P1518 on an engine with no switch.
- The runners' effect on breathing is not modelled: no volumetric efficiency against speed for
  each runner state was found for this engine. Open.
- Correction to `r2-io-monitors.md` section 3.1: with 1:2358 = 00 the output bit equals the
  command bit (8:F018-8:F029), so the line is **low while R9C bit 3 is set** and high while it
  is clear. The first model here had it the other way and stored P1519 at idle (run).

## 2. The purge valve and its monitor (ad:15, P0443)

FACT (code):

- The purge duty word 0x1112 (stored at 9:8B70) goes to 9:8BA5, which calls the duty writer
  8:E0BD with channel index 4: the high time lands in 0x0F4A, DUCE channel 2 (0x0F42 + 4n is a
  channel's high time). So the purge valve is on **`dco:2`** (FACT path; INFERENCE for the name,
  from the duty word the P0443 routine compares). The ledger had no signal for it; `signal.purge`
  is added.
- The software-pulsed bit R9E.4 (`signal.evap_vent`) takes the purge duty only when 1:3794 is 00
  (9:8BBC); it is 01, so R9E.4 keeps its own duty word 0x1400, as `r2-io-monitors.md` has it.
- The monitor 9:83EB-9:848C runs when the supply byte 0x1239 is at or above 1:6700 = 0xA0 (10 V).
  Its two thresholds are built from the supply (9:8408-9:8424, helper 9:84A6): threshold =
  gain x supply byte - (offset << 6), with gain and offset at 1:3EE0-1:3EE3 (0xA8, 0x96 for the
  valve driven; 0x80, 0xC8 with it off). At 14.2 V they read 0x141C = 28536 (446 counts, 2.18 V)
  and 0x141E = 16256 (254 counts, 1.24 V) (run).
- With the duty at or above 1:6620 the pin must read **below** 0x141C; with the duty 0 it must read
  **above** 0x141E; between the two duties nothing is judged. A wrong reading drives the filter
  0x1414 toward 0x0400, and above 1:6624 the fault is set (9:847D, record 0x0974).

So the pin is high with the valve off and low with it on, and the limits rise with the battery:
the low side of a solenoid fed from the battery, read through a divider (INFERENCE from the
supply-scaled thresholds; the divider is hardware). Model: `[plant.inputs] follows_supply`
`["purge_mon", "purge", 0.25]`: 0.25 x battery volts with the valve off, 0 V with it on, the mean
of the two under a duty. The ratio is a PLACEHOLDER bounded by the ROM and the converter: above
0.087 (the off threshold over the battery, 1.24 / 14.2) and at most 0.28 (5 V at 18 V).

## 3. The EGR pressure feedback (ad:7)

FACT (code, 9:68F1-9:69ED): the raw word 0x036C is filtered into 0x133A (constant 1:4862); the
pressure the EGR loop uses is (0x133A - rest) x 1:486A, where the rest value is learned by the
module itself into KAM 0x08A0 (engine running, EGR off) and 0x08A2 (key on, engine off), from the
default 1:484A. Only the rise over the learned rest value reaches the loop, so no absolute rest
voltage is asked of the pin.

Model: `[plant.inputs] follows` `["dpfe", "egr", rest, full]`: a rest level with the regulator
duty R99 at 0 and a linear rise with the duty. PLACEHOLDER for both numbers: the plant has no EGR
flow (it would need the valve's lift against vacuum and the pressure across its orifice), so the
feedback is a stand-in for an unmodelled flow, and the linear rise is the simplest law that lets
the module's loop close on it. Open trace: the sensor's transfer and the flow model; the EGR
monitor is off in this calibration (mask 1:6816 bit 6 = 0), so nothing judges the level.

## 4. The device behind the expander (commands 0x6F, 0x6D, 0x6A, 0x7A, 0x29; P1309)

FACT (code):

- Every exchange goes through one pattern, 9:5A28 (and the in-line copies 9:4FE4, 9:5067, 9:5530,
  9:559D, 9:32A5): LSO A = code | 0x80, LSO D = a sub-address; **to write**, LSO C and LSO B take
  the word and LSO A is written again with bit 7 dropped (the strobe); **to read** (0x0E0D bit 2
  set) nothing more is written. The routine then waits for LSI A & 0x7F = code and LSI D & 0x7F =
  the sub-address, and takes LSI C:B as the word.
- After a write the word read back must equal the word written (9:5ACD-9:5AD7 and the same
  compare after each setting, 9:5AFE, 9:5B2D ...); a difference ends the set-up at 9:5C57. The
  check routine 9:5658 reads the settings back again (code 0x6F sub-address 0, code 0x6D
  sub-addresses 2 and 3 into 0x11AE, 0x11AC, 0x11AF) and counts disagreements in 0x10BB-0x10BD;
  past 1:6578-1:657A it sets 0x0E0D bit 4, which is P1309 (9:596E-9:597A).
- So the device is a **register file**: a word per (code, sub-address), written with a strobe and
  read back. The emulator's expander answered LSI A and LSI D (the loopback rule) but returned 0
  in LSI C:B for these codes, so every non-zero setting read back wrong: the P1309 of the runs.

Model: `[machine] expander = ["registers 0x6F 0x6D 0x6A 0x7A 0x29", ...]` (generic: a list of
command codes whose words the expander keeps, `ledger-format.md`). FACT for the protocol.
INFERENCE: that the device is the misfire detection chip (P1309 is its code; its settings come
from speed and load tables, `r2-io-monitors.md` section 4.2). PLACEHOLDER: the registers the chip
itself fills (code 0x6D sub-addresses 0 and 1, read at 9:5067) read 0, and LSI A bit 7 on that
read (the chip's "new result" flag, 9:50CD) keeps the loopback rule's value, clear: no result is
ever offered. The misfire monitor is off in this calibration (mask bit 7 = 0), so nothing judges
the results; what the chip computes from the crank signal is hardware, not traced.

## 5. The engine-off timer (command 0xE5 at boot)

FACT (code, 8:22F2-8:2338, and an experiment):

- The boot writes LSO A = 0xE5 and waits for LSI A & 0x7F = 0x65, reading LSI D, C and B. With
  LSI A bit 7 set the time is invalid: 0x12F0 = 0xFFFF and the accumulators take their cap 3360.
- Otherwise the three bytes are assembled as a long, R3F:R3E:R3D:R3C = (D & 3), C, B, 0, shifted
  left once: the high word is an 11-bit count N = (D & 3) << 9 | C << 1 | B >> 7, the low word
  holds B's low seven bits r at bits 15-9. Then 0x12F0 = ((r << 9) x N >> 11) x K >> 16 with K =
  1:7B76 = 6121 for RUTH's clock choice: **0x12F0 = N x r / 42.8**.
- Experiment (labelled; the session's `set_lsi fixed:` answer, not a method of any test): LSI
  A,B,C,D = 65,FF,00,00 gives 0x12F0 = 2 (N = 1, r = 127: 2.97); E5,00,01,00 gives 0xFFFF and
  0x08EC = 0x08E8 = 3360; B = C = D = 0 gives 0. As the arithmetic says.
- 0x12F0 is added once to the KAM accumulators 0x08E8 and 0x08EC (8:452B-8:4558, cap 3360), and
  0x08EA, the copy task 44 reads, picks the column of table 1:3277 through fn 1:323E, whose
  points are 0, 30, 70, 300 and 400: the factor is 0 at 0 and from 400 up, and largest between 30
  and 300.

INFERENCE: N is the count of an engine-off timer that runs while the module is unpowered and r
is its rate (a calibration of its oscillator: the divisor 42.8 comes from a constant chosen by
the module's clock table). The unit of 0x12F0 is minutes (the breakpoints 30, 70, 300, 400 and
the cap 3360 = 56 hours fit a hot soak that matters for half an hour to five hours).

Model: `[machine] expander = [..., "soak_timer 0xE5 rate 43 unit_s 60"]` (generic: the command,
the rate the timer reports, the seconds of unpowered time per count). The module's power layer
gives the device the unpowered time at each power-up. FACT for the layout and the arithmetic.
PLACEHOLDER: rate 43, the value that makes one count one unit (2^18 / 6121 = 42.8), and 60 s a
count; the chip's own figures are hardware.

## 6. A/C demand and brake (LSSI B bits 4 and 3)

FACT (code): the tick's loopback (0:232A-0:234A) writes LSO A = 0xE4 and, when LSI A reads 0x64,
has already taken LSI B into the high byte of the word it debounces into Rc1 (0:233F, 0:2353-
0:236B). Bit 3 is the brake switch (8:3730, when 1:36EA = 01, into R6A bit 5) and bit 4 the A/C
demand (8:CB4C into Rad bit 3) (`r2-io-monitors.md` section 2).

Model: `[machine] expander = [..., "inputs 0xE4"]` (the command whose answer carries the switch
inputs in LSI B) and two signals on `port_in:0x0017` (LSI B), bits 3 and 4, worked by the
driver's controls through `[plant.inputs] switches`: `brake`, on while the existing brake pedal
control is pressed at all (the routine's `brake P`, the Vehicle tab's Brake: no separate
control, as a real pedal closes its switch), and `ac`, the dashboard request. FACT for the path
and the bits. INFERENCE for the polarity (set = pressed, set = requested): the code tests the
bits as "on".

## 7. Fuel level (ext:15, ext:17): not modelled

Read, not driven. FACT (code, 8:7FE0-8:8140): the level 0x143E is combined with the reference
0x1440 x 0x70 and the supply byte into a ratio (0x1408, clipped to 0x0F00-0xA000) and filtered
(0x1406); P0460 needs the engine running (R77 bit 1 or R76 bit 0 or R89 bit 1), the level word
inside 1:6680-1:6682 for longer than 1:6686 while it does not move by 1:6690, and more. With no
sender both words read 0. Open trace: the sender's and the reference's circuits (so a tank level
can be a real condition of a run), and whether a 0 reading sets P0460 on a long drive (it did not
in the runs of section 8).

## 8. The heat soak the plant does not make

The hot-restart factor needs more than the timer: table 1:325E's first row is 0, and its row
comes from fn 1:31DE of ACT + ECT (2 degF a count each, weight 1:31C4 = 128), which reaches row
1 at a sum of 207 counts, an intake at 92 degC with the coolant at 106 for example. The plant's
key-off model is one thermal lump that only cools and an intake that settles 35 % of the way to
the coolant (unsourced), so ten minutes after an 88 degC idle it has the coolant at 84 degC and
the intake at 40, and the factor is 0 (run). With the restart's temperatures set to a heat-soaked
engine's (the session's hot-restart controls, named as the test's condition) and the timer at 15
minutes, 0x1220 = 290 and 0x06B8 = 0x1000 + 290, gone 90 s later (run). Open: the under-bonnet
soak (after-boil at the sensor, the intake's soak share) as physics with sources.

## 9. The A/C system

FACT (code; `r2-io-monitors.md` sections 3.3 and 3.4 have the tasks):

- Demand: LSI B bit 4 into Rad bit 3 (section 6).
- Clutch: R6A bit 6 is the clutch command, 3 s after A/C is allowed (1:3816 = 3072 counts of
  1/1024 s). The output is R9E bit 2 with polarity 1:3822 = 01: **set while the clutch is not
  commanded, clear while it is** (8:CCE0-8:CCF9). Cut-outs (task 16, 8:CB7B): coolant above 248
  degF, speed below 400 rpm or above 1:3810, the throttle above 1:3814 for longer than 1:3818,
  and the first 2 s after the crank.
- Pressure switch on A/D 5: at or below word 0x8000 R64 bit 4 is set (0:AC54-0:AC68, 1:373A =
  01), which forces both fans (8:CDFC, 8:CE20). So the switch closes on high pressure and the
  module answers with air through the condenser. R64 bit 4 is also read at 8:62AE and 0:80D9,
  not followed here.
- Run: with the request on RUTH switches its low fan at once (R9B = 0x04) and the clutch 3 s
  later, and raises the idle air.

Model (generic; every number a PLACEHOLDER in the Mondeo file's `[ac]`, none was found for
this car):

- The compressor loads the crank with `compressor_torque` (15 N m) while the module's clutch
  output is at its engaged level and the engine runs (`[plant.inputs] ac_clutch = [["ac_cut",
  0]]`).
- The refrigerant's high side is taken at saturation (R-134a, an Antoine fit to the handbook
  table as recalled): at ambient with the compressor stopped; `condensing_rise_still` (55 K)
  above ambient with it running and no air through the condenser; `condensing_rise_air` (25 K)
  with a fan the module switches running (`[plant.inputs] fans`) or the car above `air_speed`
  (40 km/h); behind `response` (20 s).
- The high-pressure switch closes at `switch_close` (1900 kPa) and opens at `switch_open` (1500
  kPa); the module reads it as a two-level input, `[plant.inputs] states = [["acp",
  "ac_high_pressure", 1023, 0], ...]`, in place of the level held before.
- Runs (20 degC shop): at rest 578 kPa; with the A/C on at idle the low fan runs, the pressure
  settles near 1170 kPa and the switch stays open; idle air 9.7 to 17 kg/h at the same 750 rpm.
  With the fan running the switch does not close at 20 degC, as on a healthy car; it closes
  with no air (a failed fan), which no test here sets up.

## 10. Power steering

FACT (code): with 1:36F1 = 00 and 1:36F0 = 01 the switch path 8:445F reads A/D 6; above 1:6488 =
0x0200 (with 1:6486 = 01) it sets R57 bit 4, a steering load, which the idle logic reads.

Model: the driver's `steer` control (on while the wheel is turned against a load); the switch
as a two-level input, `["psp", "steering", 0, 1023]`; the pump's load on the crank from the
vehicle file's `[steering] pump_torque` (6 N m, PLACEHOLDER: no figure found). Run: R57 bit 4
sets and clears with the control, and the idle air rises with it.

## 11. Runs

See the status section of `emulator/docs/plans/ruth-full-build.md` (R9) and
`emulator/tests/ruth.rs` for the checks; the numbers are recorded there with the tests that pin
them.
