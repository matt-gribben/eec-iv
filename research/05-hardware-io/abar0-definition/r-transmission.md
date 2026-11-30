# EXIT (ABAR0): the automatic gearbox's inputs and outputs

Thread of `README.md` (same conventions: `bank:addr`, FACT / INFERENCE / UNKNOWN, runs are the `probes/t*.jsonl`
scripts). Short-indexed offsets 0x80-0xFF are negative: [R94+e9] = 0x1280 - 0x17 = 0x1269.
Proposed ledger lines: `proposed-transmission.toml` (loaded and run in a scratch library, run t8-parked).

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
  shaft it reads: INFERENCE). P0715 (record 0x0920, 8:39F2) when the timer passes 1:5728 ([Rfe+15A]).
- VSS, FACT for the path: HSI5, captured on rising edges only (0x1A = 0x20, 8:22E9). The HSI loop stamps 0x1306
  then 0x1304 while HSI5 reads high and counts R6E (1:616E-1:61A2); the speed task 8:3CAD-8:3E79 turns the stamps
  into 0x130E / 0x130A / 0x1300 through 0x5B8DE100 / [Rfe+126] (1:56F4 = 8000, pulses a mile by INFERENCE, RUTH's
  and FTE1's figure). P0500 (record 0x0918, 8:3F20) when the timer 0x1667 passes 1:56FC ([Rfe+12E]) under load.
- OPEN: with a 50 % square wave on HSI5 (set_hsi_wave) the speed words do not scale with the frequency: 0x130E
  reads 50, 60 and 90 (/256) at 22, 67 and 133 Hz (run t2-vss). The handler counts every HSI capture taken
  while HSI5 is high, PIP edges included, so the result depends on the duty and the PIP rate. What the real
  speed sensor's pulse looks like at HSI5 (a short pulse, as a conditioned VR sensor might give) is UNKNOWN;
  until it is traced the plant's 50 % VSS wave is not a fit for this input.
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
- UNKNOWN: the EPC output. P1747 (0x0916, 1:96B9) and P1746 (0x0A16, 1:968F) count in 0x12C6 / 0x12C7; which
  output drives the EPC is not traced. Candidates: DCO1 (duty word 0x0164, a closed-loop writer 8:63BD-8:63FF)
  and DCO2 (0x134A, 8:AAD0, 8:AE8B).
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

Without 1 and 2 an A4LDE transmission file cannot be linked: the plant would read A-C off and the module
would fail them anyway. So no transmission or vehicle file is written by this thread; the facts a vehicle
file would carry (§1, and the MT75 file's wheels, body and axle) are ready for when they are.

## 7. Other findings for the parent

- The BOB's ignition is an external module: [FSL] (connector-104.md §2-3) "The DIS module (A23) ... is
  connected to pins 23, 48, 49, and 50"; so `[plant.ignition] stage` stays "module" (the default) for EXIT,
  unlike RUTH's "ecu".
- The idle runs so far had the range at code 08 (D, A/D 10 at its 512-count default).

## Sources

- [FSCO-24V] <https://fordscorpio.co.uk/24vlooms.htm> (fetched 2026-11-30; the solenoid-to-pin table did not
  render readably).
- [FSC-MLPS], [TRS-A4LD], [AD-SCO], [FSL]: as cited in `research/05-hardware-io/ford-automatics.md` and
  `research/05-hardware-io/boards/eec-v/connector-104.md`.
- Search 2026-11-30 for a 4R44E solenoid apply chart: no chart naming the box (TransGo SK4455E
  <https://res.cloudinary.com/transgo/wbiss/sk/SK4455E.pdf> gives a three-solenoid sequence for an unnamed box;
  not used).
