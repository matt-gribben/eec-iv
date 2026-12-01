# EXIT (ABAR0): the automatic gearbox's inputs and outputs

Thread of `README.md` (same conventions: `bank:addr`, FACT / INFERENCE / UNKNOWN, runs are the `probes/t*.jsonl`
scripts). Short-indexed offsets 0x80-0xFF are negative: [R94+e9] = 0x1280 - 0x17 = 0x1269.
Proposed ledger lines: `proposed-transmission.toml` (loaded and run in a scratch library, run t8-parked); merged
into the ledger 2026-12-01 with the gearbox (sections 8-10), which also gives the definition files
`emulator/definitions/transmissions/a4lde.toml` and `emulator/definitions/vehicles/ford-scorpio-24v-auto-1995.toml`.

## 1. The gearbox on the car (sources)

- FACT (fetched 2026-11-30, [FSCO-24V] <https://fordscorpio.co.uk/24vlooms.htm>): "The transmission hardware
  unit (A40) consists of the Transmission Speed Sensor (TSS), the Transmission Oil Temperature (TOT) sensor and
  five solenoids"; the PCM drives them on pins 1, 53 and 54 (72 and 80 with PATS); the page's connector table
  names shift solenoids 1 to 4, a modulated lock-up solenoid and an electric pressure control (EPC) solenoid.
  TOT on PCM pin 37, TSS on 84, the range sensor (B120) on 64 ("will not allow the engine to start unless the
  transmission is in park"), VSS on 58, the brake switch on 92. The table rows could not be read reliably, so
  which solenoid is on which pin is UNKNOWN.
- FACT (repo, `research/05-hardware-io/ford-automatics.md` §2.3, [AD-SCO]): the 24V Scorpio's box is the A4LDE.
  The A4LD family's ratios 2.474, 1.474, 1.000, 0.750, reverse 2.111 ([TRS-A4LD]); INFERENCE that the A4LDE
  keeps them. Final drive 3.64 for the automatic 2.9 V6 Cosworth (S-WSM95-AXLE, already in
  `definitions/vehicles/ford-scorpio-24v-mt75-1995.toml`).
- INFERENCE: four shift solenoids, a modulated converter clutch and an EPC are the 4R44E/4R55E layout (SSA-SSD,
  TCC, EPC, ford-automatics.md row 41), not the EEC-IV A4LD's 3-4 and lock-up pair: on the 24V car every shift
  is electronic. The solenoid truth table was not found (a search for the 4R44E chart found none that names
  the box, 2026-11-30); EXIT's own gear-to-solenoid patterns are §5 below, not decoded.

## 2. Range sensor: A/D 10

- FACT: A/D 10 into 0x01C0 (list 1:59C4). 8:3595-8:35E4 compares it with six windows at Rfc + 6 = 1:3F76
  (word pairs 0F00-3BC0, 3BC0-5FC0, 5FC0-8600, 8600-AE80, AE80-DB00, DB00-F280; in counts 60-239, 239-383,
  383-536, 536-698, 698-876, 876-970) and writes the range code to 0x1269: the lowest window 02
  (1:59F5), then [Rfc+1F] = 1:3F8F = 04, 08, 0A, 0C, and the top window 0E (1:59F0, with a check of 0x130A
  against [Rfc+22]); below the first window 00 and Rd9 bit 6.
- FACT (run t5-range, set_pip_rpm 800, A/D 10 stepped): 902 -> 0E, 737 -> 0C, 599 -> 0A, 428 -> 08, 280 -> 04,
  139 -> 02, 30 -> 00. 0x1203 keeps the last valid code.
- INFERENCE (strong): the analogue MLPS ladder of Ford's 1990s boxes. Its volts at the module (P 4.41, R 3.60,
  N 2.93, OD 2.09, 2 1.37, 1 0.68 V: 902, 737, 599, 428, 280, 139 counts, ford-automatics.md §2.1, FACT
  (search) [FSC-MLPS]) fall one in each window, so 0E P, 0C R, 0A N, 08 OD (D), 04 manual 2, 02 manual 1.
- Range faults: records 0x091A P0705 (8:35F8, 8:3644), 0x091C P0707 (8:36AF), 0x091E P0708 (8:36C8).
- FACT: with no gearbox the plant leaves A/D 10 at 512 counts, code 08: EXIT runs as if in D on every run so far
  (README §10's idle runs included). Held at P (902) the code reads 0E (run t8-parked); the desired idle byte
  0x0280 stayed 0x2E (736 rpm) in that run.

## 3. Transmission oil temperature: A/D 0

- FACT: A/D 0 is read with A/D 3 and stored on alternate passes into 0x0196 (8:2D42-8:2D56, R61 bit 0 toggles
  each pass and selects the store). 8:3862-8:3877: when 1:55D0 ([Rfe+2]) is above 3 and R61 bit 0 is set, the
  word curve Rf0 + 0xB0 = 1:2110 (the ECT/ACT thermistor curve; inline `B0 00 96 01`) on 0x0196 into 0x1434,
  without the asr ECT and ACT get. Range checks 8:3888 set 0x09D4 P0712 (8:38A3) and 0x09D6 P0713 (8:38C1); a
  filter writes 0x1218 (8:38F7-8:391A).
- Run t8-parked: A/D 0 at 512 counts reads 732 in 0x1434, 91 °F at 1/8 °F a count (INFERENCE, as the curve's Y).
- INFERENCE: R61 bit 0, which goes out on the expander's LSO A each tick (§5), may switch a multiplexer between
  the two inputs read on A/D 0 and A/D 3; not traced.

## 4. Speed inputs

- TSS, FACT: HSI3. The handler 1:65B3 times the input's period, one edge a cycle (it returns while HSI3 reads high), into 0x129A (5.33 us ticks,
  saturating at 0xFA00) and clears the no-edge timer 0x164F; run t2-vss: 937 at 200 Hz, 469 at 400 Hz.
  1:6B59-1:6B72 makes a speed of 60 x 187500 / (period x [Rfc+5A]) with 1:3FCA = 8 (pulses a revolution of the
  shaft it reads: INFERENCE). P0715 (record 0x0920, 8:39F2) when the timer passes 1:5729 = 5 s with the turbine speed 0x125A below 1:5726 (200 rpm) in a drive range; 1:5728 is the engine-running self-test's limit (corrected 2026-12-01, trace/p02.md).
- VSS, FACT for the path: HSI5, captured on rising edges only (0x1A = 0x20, 8:22E9). The HSI loop stamps 0x1306
  then 0x1304 while HSI5 reads high and counts R6E (1:616E-1:61A2); the speed task 8:3CAD-8:3E79 turns the stamps
  into 0x130E / 0x130A / 0x1300 through 0x5B8DE100 / [Rfe+126] (1:56F4 = 8000, pulses a mile by INFERENCE, RUTH's
  and FTE1's figure). P0500 (record 0x0918, 8:3F20) when the timer 0x1667 passes 1:56FC ([Rfe+12E]) under load.
- FACT (settled 2026-12-01): what the handler expects. The HSI loop takes each capture's pin levels into R79
  (1:612F) and, whatever pin moved, counts a road-speed pulse in R6E and stamps it (0x1304 / 0x1308, the first
  after a stop in 0x1306 / 0x1309) when R79 bit 5 (HSI5's level) is set (1:616E-1:61A2). The speed task
  8:3CAD-8:3E79 takes the count and the span from the last stamp it used to the newest (8:3CF2-8:3D10) and makes
  the speed 0x5B8DE100 x count / (span x [Rfe+126]) (8:3E10-8:3E4A) into 0x130E (mph x 256) and 0x130A (x 512),
  filtered into 0x1312 ([Rfa+E2], 8:3D91-8:3DA7; its high byte 0x1313 is the speed byte the fuel cut tests)
  and 0x1300, 0x130C. So the module needs exactly one capture with HSI5 high per sensor cycle: HSI5 high for
  less than the gap to any other pin's next capture. With a 50 % wave every PIP, IDM and TSS capture in the
  high half counted (the t2-vss result above).
- FACT (settled 2026-12-01, README section 12.1): the HSI unit gives it. In rising-edge mode (HSI5, 0x1A = 0x20)
  the 8065 stores 1 for the pin only in the capture of its own rise (HWREF 6-5.8.2, Table 6-9), so EXIT counts one
  pulse a rise whatever the waveform. The emulator stored the pin levels until then; the rest of this bullet is the
  history. Superseded INFERENCE: what gives that on the board (a one-shot after the VR interface, or the HSI unit
  marking the pin that moved for a rising-only pin) is UNKNOWN. The plant now drives HSI5 as a short pulse resting low
  (`[plant] vss_pulse_us = 1`, a PLACEHOLDER stand-in): at 10 and 5 us a PIP or IDM edge inside the pulse
  added a count every second or two of a pull (spikes of up to 20 % in 0x130E, run t11-vss); at 1 us about one
  pulse in 1000 shares a capture. With it 0x130E reads mph x 256 exactly at 10, 30 and 60 mph on the rollers
  (2559, 7681, 15362; run t11-vss), and the filtered 0x1312 follows the plant within 3 % on a road run
  (tests/exit_trans.rs).
- HSI2: unused in this calibration (1:30CD = 00 and 1:22B8 = 00 skip both handlers, 1:614D-1:616B).

## 5. Outputs

- FACT: the shift solenoid commands are the byte 0x005A (R5A): bit 5 A (its test 8:C00B, record 0x0926 P0750),
  bit 6 B (8:C07A, 0x092A P0755), bit 7 C (8:C0E9, 0x092E P0760), bit 4 D (8:C15D, 0x0932 P0765). Bits 3, 2 and
  1 are set when A, B or C fails its monitor (8:C067, 8:C0D6), and the failed solenoid is then held off. The
  wanted pattern is R5B bits 4-7 (8:BF74-8:BF83), built from calibration bytes (1:4094-1:4098, 1:2082) by gear and
  range (8:BE8B-8:BF7D); not decoded.
- FACT: A, B and C go out on the I/O expander's LSO A bits 5, 6 and 7: the tick sets LSO A (0x15) = R61
  (1:6419-1:6423) and 8:BFBB-8:BFE0 rebuilds R61 bits 5-7 from 0x005A bits 5-7 through the tester-override
  helper 8:DC89. Run t5-range: R61 = 0x21 in R and 0x20 in N (bit 5 = A on), bit 0 the pass toggle of §3.
- FACT: D goes out on HSO6 as a level (8:BFE7-8:C006: command 0x26 on, 0x06 off through 8:279E).
- FACT: the monitors: A on LSI A bit 4, B on bit 3, C on bit 2 (Rab, the debounced LSI A, 1:6452-1:6470), D on
  LSI D bit 0 (Ra8). Each must read clear while its solenoid is on and set while it is off (8:C040-8:C04E,
  8:C0AF-8:C0BD, 8:C11E-8:C131, 8:C194-8:C1AC): a low-side driver's line.
- FACT (runs t5-range, t7-pattern, t8-parked): under the emulator's loopback expander (LSI A = LSO A & 0x7F with
  bit 7 set) the monitors read the command bits 2-4 of LSO A, not the inverted states of bits 5-7, so A, B and
  C fail within seconds (0x005A = 0x0E with every solenoid off) and their records 0x0926, 0x092A and 0x092E
  show a failure state (0xC1 / 0x41 in byte 0 after 50 s idle in P, run t8-parked), as do 0x0922 (P0743)
  and 0x0916 (P1747).
- FACT: the converter clutch: the duty word 0x1264 written in 8:D946-8:D9A2 (P0743 record 0x0922 at 8:D95F,
  8:D974, 8:D9CD; slip P0741 0x09E0 at 8:DACF) goes to DCO3 (8:E556, index 6, through 8:E8BF). [FSCO-24V] calls
  it a modulated lock-up solenoid.
- FACT (2026-12-01): the converter clutch's monitor is Rab bit 5 (LSI A bit 5). With the duty 0x1264 at 0 it must
  read set (8:D953-8:D959: `cmpw R24,[R94+e4]` with R24 = 0, run t12-tcc), else the count 0x16EC passes 1:5669
  ([Rfe+9B]) and P0743 is reported (8:D974); with a duty above 0 it is not checked (no check logged in 4th at
  0x73D7, run t12-tcc). A tester path 8:D981-8:D9CD steps the duty and waits for the line (P0743 at 8:D9CD).
  Under the loopback LSI A bit 5 read R61 bit 5 (solenoid A), so P0743 set as soon as A went off in 4th.
- FACT: D's monitor fault (8:C1BF-8:C1E1) reports record 0x0932 (P0765) through 8:768F when [1:40AC] = 1 and
  record 0x0A06 (P1754) through 8:80D7 otherwise; in EXIT it is P1754 (the manual-car test).
- FACT: the gear-to-solenoid table. The pattern byte R24 comes from table 1:213C (6 columns; 1:48E8, 5
  columns, when Rb8 bit 1 is set) through the table lookup 8:2906 (8:BE14-8:BE39), row = range code / 2 and
  column = commanded gear code / 2 (8:2906 shifts both by 4 and takes the high bytes; 8:2919 row x columns +
  column). Bit 0 is A, 1 B, 2 C (to R5B bits 5-7 by `shlb R24,5`, 8:BF7D-8:BF83) and 3 D (R5B bit 4,
  8:BF74-8:BF7A). The bytes (rows by range code 00, 02 (1), 04 (2), 06, 08 (D), 0A (N), 0C (R); columns by gear
  code 0, 2 (1st), 4 (2nd), 6 (3rd), 8 (4th), 0A):

  | range | 0 | 1st | 2nd | 3rd | 4th | 0A |
  |---|---|---|---|---|---|---|
  | 00 | 9 | 9 | 10 | 8 | 4 | 4 |
  | 02 (1) | 9 | 9 | 10 | 8 | 4 | 4 |
  | 04 (2) | 9 | 9 | 10 | 8 | 4 | 4 |
  | 06 | 9 | 9 | 11 | 8 | 12 | 12 |
  | 08 (D) | 1 | 1 | 3 | 0 | 4 | 4 |
  | 0A (N) | 1 | 1 | 1 | 1 | 1 | 1 |
  | 0C (R) | 1 | 1 | 1 | 1 | 1 | 1 |

  So in D 1st is A, 2nd A+B, 3rd none, 4th C; in 2 and 1 the same with D (the coast clutch) except 2nd B+D; code
  06 (no range window gives it) adds D everywhere. Other patterns are used outside the table: 1:40A3 = 0 with
  [0x0424] bit 4 (8:BDFB-8:BE0A), 1:40A2 = 0x0F in a timed 1st-gear case (8:BE3C-8:BE5D), 1:4098 = 2 or
  1:2082 = 7 while the timer 0x1642 runs (8:BE8B-8:BEA7), and 1:4094-1:4097 (6, 7, 3, 0) ORed in during a
  2-3 / 3-2 (8:BED5-8:BF38). (Corrected 2026-12-01, trace/p11.md: 1:4094-1:4098 hold 02 04 02 01 06; the 6, 7, 3, 0
  are 1:409C-1:409F; range code 06 is the substitute 8:377B writes on a range fault with the speed sensor failed
  or the mode latch set.) The gear codes are FACT from the road run: the plant in the table's gear for
  each commanded code agrees with EXIT's turbine and road speed readings (section 10). `a4lde.toml` takes
  the table rows as its shift table (INFERENCE that the box gives those gears; the other patterns hold).
- FACT (2026-12-01): the EPC output is the byte register 0x0F63: the command 0x120B (written 1:953D) goes to
  0x0F63 at 1:959D (less [1:40B7] in a timed window, 1:9586-1:959B), FTE1's EPC register. Section 8 has its
  monitor. (DCO1 and DCO2 are not it: DCO2 0x134A is the purge valve, whose monitor P0443 reads LSI D bit 6 or
  LSI C bit 1, 8:8C31-8:8D22.)
- FACT: 1:55D0 ([Rfe+2]) = 05 gates the gearbox code (8:3862, 8:3543, 8:C00B ... `cmpb 3`): above 3 the
  automatic's tasks run. INFERENCE: a transmission type byte (RUTH's 1:36F4 plays that part).

## 6. What the emulator lacks for this gearbox (generic)

1. **Expander output bits as pins.** EXIT drives three shift solenoids on the expander's LSO A bits 5-7. No pin kind
   names them: `port_out` is refused outside 0x0900-0x09FF, and a `port_out:0x0015.B` would read LSI A
   (`sfr65_peek8(0x15)` returns the input byte), not what the module wrote. Needed: a level pin on the last
   byte written to an expander output register (LSO A-D, 0x15/0x17/0x19/0x1D), e.g. `lso_x:A.5`, readable by
   `Pin::reading` and allowed as a solenoid role, an `occ_outputs`/`fpm_follows` output and in `follows`.
2. **Expander inputs that read an output's driver state.** The monitors are LSI A bits 2-4 and LSI D bit 0, each
   the inverse of a solenoid's command. Under the loopback rule they read other bits, so a healthy module flags
   P0750/P0755/P0760 and switches the solenoids off. Needed: an `[machine] expander` entry kind (or a
   `[plant.inputs]` row) that sets an LSI bit from an output pin's level, inverted or not, as
   `follows` does for analogue inputs; RUTH's `inputs` command (LSI B) is the nearest existing mechanism.
3. **Speed sensors on HSI pins from the gearbox.** The plant drives `oss` and `tss` only on `cap:` pins
   (`engine.rs` TransPins and the capture loop); EXIT's TSS is HSI3. Needed: a turbine (or output) speed
   square wave on an HSI pin, as the plant already does for `vss` on HSI.
4. **The VSS waveform** (§4 open item): whether the plant's 50 % VSS wave fits EXIT's HSI5 handler.

Built 2026-12-01 (`emulator/docs/plans/ledger-format.md` §4.11, §4.16): 1 is the pin kind `lso_x`; 2 is the
pin kind `lsi_x` with `[plant.inputs] monitors` (a driver's line through its load, the open-circuit level
with none); 3 is `tss` / `oss` on HSI pins; 4 is `[plant] vss_pulse_us` (section 4). The transmission and
vehicle files and the ledger's gearbox follow (sections 8-10).

## 7. Other findings for the parent

- The BOB's ignition is an external module: [FSL] (connector-104.md §2-3) "The DIS module (A23) ... is
  connected to pins 23, 48, 49, and 50"; so `[plant.ignition] stage` stays "module" (the default) for EXIT,
  unlike RUTH's "ecu".
- The idle runs so far had the range at code 08 (D, A/D 10 at its 512-count default).

## 8. The throttle is A/D 7; A/D 3 is the EPC monitor (2026-12-01)

- FACT: A/D 7 (word 0x01B8) is read at 8:9206 into the J1979 throttle byte 0x043C (8:9206-8:9215, PID 11):
  0x80 with the line at its undriven 512 counts, 44 with it at 176 (run t9-tp). It also feeds DCO7
  (0x136C = 0x8000 - (0.4 x word + 0x0CCC), 8:2D93-8:2DB2; what DCO7 drives is UNKNOWN).
- FACT (run t9-tp, the ledger then naming TP on A/D 3): with A/D 7 driven at a closed-throttle 176 counts
  EXIT's warm idle fell from 1227 to 839 rpm, its idle duty 0x0104 from 0x3B00 to 0x1980, and 677 RAM bytes
  moved (idle, spark and fuel words). So EXIT had read a half-open throttle on every run before; the 1140-1230
  rpm idles of README section 13 were that. The ledger's `tp` is now `ad:7`.
- FACT: A/D 3 (word 0x019E) is stored into 0x01A0 on the passes with R61 bit 0 set and into 0x01A2 on the
  others (8:2D45-8:2D56); 0x01A2 is never read in a 3 s run with a throttle step, 0x01A0 only at 8:2D80, which
  takes it over VCAL into 0x1256 (8:2D5C-8:2D8C: x (0x200 << 13 / VCAL, clamped 0x79-0x86) >> 7, x 1 with VCAL
  at 512), and 0x1256 is read only at 1:9629 (watchpoints, run t10-epc).
- FACT: 1:95E6-1:9684 is the EPC test. Expected = [1:4124] = 28511 - [1:4126] = 101 x 0x120B (the EPC
  command) + 2 x [1:4127] = 216 x (supply byte 0x1144 - 0xA0), FTE1's EPC monitor law (28511, 104, 216). If
  0x1256 is below it, the first pass sets Rb4 bit 4 and later ones add [1:561D] = 2 to 0x12C7 (P1747 record
  0x0916 at [1:561B] = 250, 1:96B9); a pass at or above it after one below adds [1:561E] = 2 to 0x12C6 (P1746
  0x0A16 at [1:561C] = 100); otherwise both count down. It runs with R61 bit 0 clear, the supply byte at least
  [1:4113], within [1:4128] of 0x118D, and the timer 0x164E (not 0x16CE: [R9c+ce] is a negative offset; 1/1024 s,
  trace/p15.md) past [Rfc+5] (1:95A2-1:95DD).
- INFERENCE: A/D 3 carries the EPC solenoid's low side through a divider, as FTE1's `epc_monitor` does on its
  converter channel 9: the slope of 216 words per supply count is 54 counts per volt, 0.264 of the battery at
  the pin, FTE1's gain; the ledger's `pressure_sense_gain` = 0.2639 and `pressure_amps_per_count` = 0.00713 (101
  words a count through the gain and the file's 4.1 ohm PLACEHOLDER) put the line 94 counts above the test's
  threshold at every command. With the throttle on A/D 3 (176 counts) the test saw the line far below and set
  P1747 (README section 5's 0x0916 failure state).
- What R61 bit 0 switches (it toggles each A/D pass and goes out on LSO A bit 0) is UNKNOWN; the code reads the
  two inputs on alternate passes, so no multiplexer is needed to explain the stores.

## 9. The second-gear start (2026-12-01)

- FACT: on the plant EXIT commands 2nd (code 4) at rest in D at any throttle up to wide open, and holds it to
  4750 rpm on a WOT pull (run t13-start-gear). The scheduler starts its first gear at 2 and moves to 2nd at
  8:B74B when Rbc bit 4 is set (also at 8:B74E with P0731's record 0x09D8 bit 7). Rbc bit 4 is set at
  8:B55B-8:B56E when [1:3F72] = 01, P1768's record 0x09F8 bit 7 is clear and R64 bit 2 is set; R64 bit 2 is set
  at 8:2FDD-8:2FF6 from Raa bit 7, the debounced LSI B bit 7 inverted (Raa = LSI B ^ 0x82, 1:6452-1:6470).
  Under the loopback rule LSI B reads 0 outside a converter command, so the input reads active (Rbc = 0x10 in
  D at rest, run t13-start-gear).
- Settled 2026-12-01 (trace/p10.md section 7): LSI B bit 7 is the winter contact of a Performance / Normal /
  Winter mode switch (P1768's input), active low, with the performance contact on LSI A bit 0; the ledger holds
  both at their open (rest) level, and EXIT then starts in 1st. Before: what the switch on LSI B bit 7 is and its
  level at rest were UNKNOWN; LSI B bit 1 (Raa bit 1, R67 bit 4) beside it likewise. A search found no Scorpio source for a
  winter mode (2026-12-01). The plant leaves the loopback's level; in 1 EXIT commands 1st (code 2, A and D).

## 10. On the plant: the A4LDE (2026-12-01)

- The ledger maps ss1-ss3 to `lso_x:A.5`-`A.7`, ss4 to HSO6, their monitors to `lsi_x:A.4`, `A.3`, `A.2`,
  `D.0` and the clutch's to `lsi_x:A.5` (`[plant.inputs] monitors`, each 0 with the driver on and open); epc to
  `reg:0x0F63` with `epc_monitor` on A/D 3; TSS on HSI3; the range sensor, oil temperature and EPC monitor
  through `[plant.transmission]`; the car `ford-scorpio-24v-auto-1995` with `a4lde`.
- Converter: with the 4R70W's K of 140 (behind a 4.6 V8) the BOB stalled as the car crept off in D with no
  brake (the engagement dipped it to 430 rpm). The A4LD's stall of 2550-2950 rpm behind the 4.0 (Ford's
  figure as owners' forums quote it; search extracts only, the pages refused a fetch) gives K about 185 at
  stall; with it the car creeps off at 630-840 rpm. That the Scorpio's A4LDE has that converter is INFERENCE.
- tests/exit_trans.rs: EXIT reads P, R, N, D, 2 and 1 in its windows and starts in P; from a D start on the
  brake and a 30 % pull it commands 2nd, 3rd (between 6 and 13 mph) and 4th (between 34 and 37 mph), the plant
  follows its solenoids, its TSS readings per mph step by 1.474 and 1/0.75 between the gears, and at 12 % in
  4th from about 50 mph it applies the clutch (duty 0x6CD4-0x6F57, the plant's lock-up 0.93-0.96, no slip);
  its TSS and filtered road speed follow the plant within 3 %; no gearbox code (P0705-08, P0712/13, P0715,
  P0500, P0741, P0743, P0750-65, P1754, P1746/47). Its oil temperature reads the plant's within 3 K at 88, 20
  and -15 C. In the MT-75 car (no gearbox) the coils are missing: standing in "D" (A/D 10 undriven) with A and
  B on, EXIT records P0760, P1754 and P0743.
- Codes the drive still sets that are not the gearbox's: P0135, P0141, P0155 (HEGO heaters, not modelled),
  P0230 / P0231 (the pump monitor on LSI A bit 6, r-obd.md section 3), P0443 (the purge valve's monitor,
  section 5), P1000, P1479.
- Open: the A4LDE's own solenoid chart, converter, lock-up gears and clutch duties (PLACEHOLDER / INFERENCE in
  the file); the switch on LSI B bit 7 (section 9); what R61 bit 0 switches; the VSS conditioning (section 4);
  at its true closed-throttle idle EXIT's closed loop holds lambda 1 with a command near 1.06-1.10 (the plant's
  idle fuelling, README section 13).

## Sources

- [FSCO-24V] <https://fordscorpio.co.uk/24vlooms.htm> (fetched 2026-11-30; the solenoid-to-pin table did not
  render readably).
- [FSC-MLPS], [TRS-A4LD], [AD-SCO], [FSL]: as cited in `research/05-hardware-io/ford-automatics.md` and
  `research/05-hardware-io/boards/eec-v/connector-104.md`.
- [SRCH-A4LD-STALL] web search 2026-12-01, "A4LD torque converter stall speed": explorerforum.com threads quoting
  the Ford shop manual (2550-2950 rpm, 10 1/4 in converter, 4.0; 2720-3165 for the 3.0); pages refused a fetch.
- Search 2026-11-30 for a 4R44E solenoid apply chart: no chart naming the box (TransGo SK4455E
  <https://res.cloudinary.com/transgo/wbiss/sk/SK4455E.pdf> gives a three-solenoid sequence for an unnamed box;
  not used).

## 11. The gearbox connector unplugged (the owner's experiment, 2026-12-01)

The plant condition of `emulator/docs/plans/automatics.md` §6 (`fault gearbox-unplugged on`), on
the 1995 automatic vehicle file. Under it the solenoid drives (A-C on `lso_x:A.5`-`A.7`, D on
HSO6, the clutch on DCO3, the EPC) carry no load, so their monitor lines read open; the turbine
speed sensor (HSI3) gives no pulses. The range (A/D 10) and oil temperature (A/D 0) inputs stay as
the plant drives them: the ledger gives no open-wire level for either (UNKNOWN: the module's input
pull is not traced). Runs on the bench, recorded by `tests/exit_trans.rs`
`exit_with_its_gearbox_unplugged_stores_the_solenoids_and_holds_3rd`; the codes are the KAM
records with a pending or confirmed bit (0x2F of byte 0) against the code table 1:5878.

- FACT (run, Park, 60 s warm idle): EXIT starts, idles at about 836 rpm in closed loop, exactly
  as plugged in; it stores P0743 (clutch), P0755, P0760 (solenoids B, C) and P1754 (D). Plugged
  in, none of these is set (both runs also hold P0135, P0141, P0155, P0161, P1000, P0231 and
  P1479, which are not the gearbox's).
- FACT (run, D at 30 % for 40 s): with every solenoid off the box sits in its all-off failsafe,
  3rd (a4lde.toml, EXIT's table 1:213C), to 98 mph at 5069 rpm (plugged in: 4th, 92 mph at 3428
  rpm). EXIT adds P0715 (no turbine speed) and P0750 (solenoid A, which it commands on in D and
  so finds open there). No engine-side change is seen: no limp mode, spark or fuel cut.
- Experiment (range input held at a rail with the bench's `fault_add` on `ad:10`, the open level
  being UNKNOWN): at 0 counts EXIT reads range code 00 and stores P0707; at 1023 counts code 00
  and P0708. It starts and idles in both. INFERENCE: the BOB's "will not start unless in park"
  ([FSCO-24V], §1) is the range switch's starter interlock in the car's wiring, not the module:
  EXIT itself does not refuse to run on an invalid range. With the connector unplugged on a real
  car the starter would then not crank, unless the swap bridges the interlock (UNKNOWN which).

## 12. Solenoid C drops for 1 ms in 4th: the module's own output (2026-12-01)

On the drive (`exit_drives_through_its_gears_and_locks_its_converter`) the gear byte 0x1201 stays 8
(4th) but the LSO A bit 7 (SS3, solenoid C, `lso_x:A.7`) reads 0 for 1-2 ms two or three times a
second, with and without EGR. Traced with eec-bench on the same drive (warm, D, 30 % to about 50
mph, then 12 %; t = 65-68 s, 4th, the converter locked).

- FACT (code): LSO A (0x15) has one writer, `ldb R15,R49` at 1:6423 in the interrupt routine
  1:61B2 (vector 1:204C), which runs every 1.0-1.4 ms (log point at 1:61B2, run t66: 18 entries in
  20 ms). It copies R61, the LSO A shadow, out whole.
- FACT (code): the solenoid output routine 8:BDC7 (from 8:AEC1 in the background loop) sets the
  solenoid bits in R61 under DI: `di` 8:BFB9, `an2b R61,1F` 8:BFBB (bits 5-7 cleared), three
  `call 8:DC89` with inline arguments building R24 from R5A, then `orb R61,R24` 8:BFE1. But
  8:DC89 is `pushp; ...; di; ...; ei` (8:DCB0) `... popp; ret` (8:DDD1): it enables interrupts
  inside the caller's critical section, so the 1 ms interrupt can be taken there.
- FACT (run): a watch on R61 stops at 8:BFBB (0x80 to 0x00) and at 8:BFE2 (0x00 to 0x80) 71
  instructions (about 0.1 ms) later. A breakpoint at 1:6423 with R61 bit 7 clear and 0x1201 = 8
  stops at t = 66.109 s with the stack in 8:DC89 (return 8:BFD8, called from 8:BFCE in 8:BDC7)
  and the interrupted PC 8:DCB5 (two instructions after the `ei` at 8:DCB0); R5B (the
  pattern) is 0x82, C commanded. That interrupt writes 0x00 or 0x01 to LSO A; the next one, about
  1 ms later, writes the restored R61. Log point run: two such writes in 2 s.
- So the cause is (a), the module's own write sequence, not the expander model (the pin reads the
  last LSO A byte, which is what the module wrote) nor the plant reading mid-update (the plant
  reads once a 1 ms step between instructions). INFERENCE: the real EXIT emits the same ~1 ms
  dropout: the race is in its code (the helper's `ei` defeats the caller's `di`), and LSO A is
  latched to the expander's outputs on its next serial refresh (EXPANDER_REFRESH_STATES); what
  the real expander does in between (a latch on a separate strobe) is UNKNOWN.
- Plant: a real shift solenoid and the shift valve it signals do not follow a 1 ms dropout. The
  transmission file now gives an on/off solenoid a `response` (s, 90 % of the way, first order;
  the valve reads on at half way: `gearbox::solenoid_step`). a4lde.toml: 30 ms for ss1-ss4,
  PLACEHOLDER (a direct-operated solenoid valve's typical figure, [TAMESON-RESP]; no A4LDE figure
  found). A commanded shift then takes effect about 9 ms later; the dropout moves the valve about
  7 % (1 ms) or 14 % (2 ms). Unit tests `gearbox::tests::a_solenoid_valve_follows_its_response`,
  `the_box_holds_its_gear_through_a_dropout_and_still_shifts`; the drive test reads the box at
  every 1 ms for 3 s of 4th and finds it in 4th with the module dropping the line (and fails at
  the first dropout with the response taken out).
- Open: the A4LDE's own solenoid and valve response (a Ford or solenoid maker's figure).

[TAMESON-RESP]: Tameson, Solenoid valve response time, <https://tameson.com/pages/solenoid-valve-response-time>
(fetched 2026-12-01): direct-operated valves about 30 ms, energised until the outlet pressure is 90 %
of its stable value; oils slower than air.
