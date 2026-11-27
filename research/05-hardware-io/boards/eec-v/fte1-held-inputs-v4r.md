# FTE1 (CDAN4-1ade4466): the three held inputs traced (purge flow, EPC monitor, TFT)

Read-only research, 2026-11-27. Labels: FACT = code bytes or a run; INFERENCE = reasoned, with what it
rests on; UNKNOWN = not found. Addresses are `bank:addr`. Image `roms/FTE1.BIN` (sha256 8012...9082).
It removes the three stand-ins of `[plant.inputs] held` (tft 156 counts, epc_monitor 65472,
purge_flow 8192) and the INTERIM P1443 allowance in `emulator/tests/eec_v_trans.rs`.

Tools and limits of this pass:
- `emulator/target/release/eec-dis` and the prebuilt `eec-bench` only; no source, ledger, definition or
  test edited; no cargo.
- **The prebuilt `eec-bench` (built 00:53) is older than the working ledger**: it refuses
  `[machine] power_on_ram` and the `odd 0xDF` device-select code. Runs therefore used a scratch ledger
  without those two lines (`isc` back on `dco:0`), with the adaptive tables filled by
  `write_ram 0x0B00` (172 x 0xFF) before the start, and the car driven off a dyno hold with the
  throttle already open (no free idle on that binary). Fuelling was right in those runs (lambda
  0.98-1.01). Scratch: `/tmp/claude-0/-home-user-eec-iv/9d574fc6-b539-5cd6-9713-7030348e8d31/scratchpad/held/`
  (`t4.py` drive, `t5.py` purge sensor emulation, `t6.py` EPC, `tft.py` thermistor arithmetic).
- Web: search results only. Page fetches failed (explorerforum.com, therangerstation.com,
  workshop-manuals.com do not resolve from this session), so web numbers below are search snippets,
  marked as such.

Reading aids (FACT, read from RAM in a run): base registers Rd6 = 0x0380, Rd8 = 0x0480, Rde = 0x0980,
Re2 = 0x1080, Re4 = 0x1180, Re6 = 0x1280, Re8 = 0x1380, Rea = 0x1480, Rec = 0x1580, Ree = 0x1680,
Rf0 = 0x2060, Rf6 = 0x32EA, Rfa = 0x40CC, Rfc = 0x4450. One-byte offsets are signed. After `cmp a,b`,
`jc` = a >= b and `jnc` = a < b (unsigned). "Counts" = converter word / 64 (10 bits, 5 V full scale).
The timer tick is 5.33 us (FACT, run: HSO times 188 ticks per 1.003 ms).

## 1. Purge

### 1.1 The valve output: not DCO 2

| Item | Finding | Label | Evidence |
|---|---|---|---|
| Duty word | **0x0350** (`[Rd6+d0]`), 0x8000 = 100 %; ramps at most to 0x7FFF | FACT | 8:B4F2, 8:B510; run: 0x7FFF at a 56 mph cruise |
| DCO 2 | **Not used.** 8:B267 is `cmpb R0,0; je b279`: always taken, so 8:B26C-8:B277 (with the DCO width call 8:B4DA-8:B4E1) never runs. `fte1-idle-air-v4r.md` section 1 lists 8:B4E1 as a caller; it is a dead one | FACT (code; run: DCO 2 width word 0x130A = 0 with duty 0x7FFF) | 8:B267-8:B28A |
| Live path | 8:B4E5: period R34 = 0x6C81 x 9 / 16 = **0x3D08 = 15624 ticks = 83.3 ms (12 Hz)**; on-time word 0x0190 = period x duty x 2 >> 16; period word 0x0192; flag Rae bit 1 = "pulse it". Duty 0 clears R6D bit 4, duty 0x8000 sets it, both without pulsing | FACT (code; run: 0x0192 = 0x3D08, 0x0190 = 0x3D07 at duty 0x7FFF) | 8:B4E5-8:B532 |
| Pulse maker | the tick routine: elapsed = timer - `[0x149C]`; below the on-time it sets **R6D bit 4**, between on-time and period leaves it clear, at the period restarts; then writes 0x0C8B = 0xF7 and 0x0C82 = R6D and mask 0xFC | FACT | 1:65B8-1:6605 |
| Pin | device 0x0C80 **channel 3** (select code 0xF7, data byte R6D, mask 1:5BEF = 0xFC), **bit 4**: in ledger terms `dev:0x0C82.3.4`, the same scheme as `ss1` = `dev:0x0C82.2.0`. Bit set = energised | FACT (code; run: bit 4 high 99.5 % of 2000 samples at duty 0x7FFF, 0 at duty 0) | 1:66C4-1:66DA (loop: select 1:5BF2+n, byte R6A+n, mask 1:5BEC+n) |
| Sense | energised = valve open (more duty, more flow) | INFERENCE: the monitor wants the flow reading to fall when the duty is taken to 0 (section 1.3); a canister purge solenoid is normally closed | |

### 1.2 What moves the duty

FACT (code 8:B28B-8:B467, not every term decoded): the duty steps toward a target (R40, from
function 1:417E on airflow word 0x132A and further lookups) by `[Rf6+50]` = 0x0062 a pass (about
0x1000 a second in runs) and down by the same; **while the flow monitor asks (R85 bit 1) it falls by
`[Rf6+54]` = 0x0666 a pass** (to 0 in about a second, run). Purging needs: ECT byte R79 below 0x70,
off above 0x76 (Ra6 bit 3; 2 F a count is INFERENCE: 224 / 236 F); road speed byte 0x1205 at least
0x0A, off below 8 (Rca bit 6; 0.5 mph a count, FACT by run: 112 at 56.4 mph); VPWR byte below 0xFD;
**the flow sensor word inside 0x0780..0xFC80** (8:B2FC-8:B309: a sensor out of range stops purging);
the fuel loop states of 8:30B1.

Fuel (FACT, code): no purge fuel term. The one candidate, 1:A521-1:A52D ((duty - 0xC000) x a
constant), multiplies by a compiled 0. The other readers of the duty outside the purge code are gates:
8:63C4-8:63CB skips an adaptive-cell update while the duty is not 0 (INFERENCE: learning is frozen
while purging), 8:6121 and 1:D988 set flags on duty = 0. The filtered flow word 0x14B0 has no reader
but the monitor. So the strategy leaves any mixture effect of purge to the closed loop.

### 1.3 The flow sensor and its checks

Input: converter code 0x0D into word **0x01C4** (register Rc5); filtered at 8:9836 into **0x14B0**
(rolling average 8:2684, constant 0x33 in loop-time units; the unit is UNKNOWN). Readers of Rc5:
8:97D2 (range) and 8:B2FC (purge enable) only (FACT, byte scan).

Range (8:97C7-8:9869, FACT):
- word above 0xFC80 (1010 counts) for timer 0x161E above 0x1400: **P1445** (record 0x096E);
- word below 0x0780 (30 counts) likewise: **P1444** (record 0x096C);
- while out of range R85 bit 0 is set (blocks the flow test); back in range for timer 0x1620 at least
  0x1400 the records are cleared. The timers' unit is INFERENCE (about 5 s: the neighbour 0x160E counts
  1022 a second in a run).

Flow test, **P1443** (record 0x096A), 8:986A-8:9A83 (FACT, code and run):

| Step | Condition | Evidence |
|---|---|---|
| Arm | counter 0x1718 (1 a second, run) runs while duty >= 0x6000, load word 0x135A <= 0x399A and rpm byte 0x13ED >= 0x20 (25 rpm a count by run: 65 at 1615 rpm); it must reach 3 | 8:98DF-8:98FC, 8:991D |
| Request (R8B bit 2) | no sensor fault (R85 bit 0 clear), purge circuit check passed (R85 bit 7), P0443 record clear, fewer than 5 aborted tries (0x14BE), timer 0x16FE >= 0x3C, air temperature byte 0x14BB in 0x14..0x41 (2 F a count by run: 50 at 38 C; 40..130 F), speed byte 0x1205 in 0x3C..0x8C (30..70 mph), hold-off 0x1723 = 0, Rdb not 0 | 8:9901-8:995D |
| Sample "open" | first pass of the test: `[0x14AA]` = filtered flow word; R85 bit 1 set, which drives the duty down | 8:99E4-8:99FA |
| Sample "shut" | duty <= 0x0CCD (10 %) and counter 0x1717 >= 8 (8 s): `[0x14AC]` = filtered flow word; `[0x14AE]` = open - shut, floored at 0 | 8:99FC-8:9A27 |
| Verdict | **open - shut <= 0x0C80 (50 counts, 0.244 V): P1443**; above: record cleared. Monitor done (R84 bit 6), purge resumes | 8:9A2A-8:9A44 |
| Abort | load outside 0x1333..0x399A, speed outside 30..70 mph, rpm byte below 0x20, R9c bit 4, R9d bit 7, sensor fault: hold-off 0x1723 = 0x19, try counter +1 | 8:997A-8:99E2 |

Runs (scratch ledger, 45 % throttle to about 60 mph in OD then 18 %):
- Held 0x2000 (today's stand-in): duty reaches 0x7100 at 48 s, test starts at 52.5 s (open = 0x2000),
  duty to 0 by 53.5 s, shut sampled at 60.5 s (0x2000), difference 0: **P1443 pending (C1 28)**. This is
  the test's INTERIM failure reproduced. MAP was 39 kPa, load 0x24DD.
- Sensor emulated (store 8:9844 patched out, 0x14B0 written every 0.2 s as 0x2000 + gain x duty /
  0x8000): gain 0x2000 open 0x3E40, difference 0x1E40, no code; gain 0x0D80 difference 0x0CC3, no code;
  gain 0x0C00 difference 0x0B58, **P1443**; gain -0x1000 (falls with flow) difference 0, **P1443**.
  The open sample is taken at duty about 0x7B00 (the ramp has not finished).

So the sensor must (FACT): read inside 30..1010 counts always; rise with flow; read more than 50 counts
higher with the valve near full duty at part load (15..45 % load, strong manifold vacuum) than 8 s
after it shuts; and settle within those waits (3 s open, 8 s shut).

Transfer in physical units: UNKNOWN from the ROM (it compares, it never converts to a flow). Public
(search snippets, pages not read): the Ford purge flow sensor is a heated element fed from VPWR, 40
to 230 ohm between VPWR and PF; a pinpoint test asks whether the PF reading "fluctuated around 2.50
volts or 1.00 volt"; a waveform post gives about 1.5 V running, rising as purge is sensed. INFERENCE
for a default: about 1.0 V (205 counts) with no flow, about 2.5 V (512 counts) at full flow.

### 1.4 What the plant needs (generic)

1. A purge valve output role (FTE1: `purge = dev:0x0C82.3.4`), read as the duty of a level pin
   averaged over at least one period (83 ms here); the mechanism the converter clutch on a level pin
   already uses.
2. A purge stream: flow = duty x full flow x f(manifold pressure / ambient), f = 1 below the critical
   ratio 0.528 (choked) and falling to 0 at no vacuum. Full flow is hardware data (engine or vehicle
   definition), UNKNOWN for this car; the ROM fixes none of it.
3. A purge flow sensor role (`purge_flow`, ext:13) fed from a definition curve volts against flow with
   a lag under a second, replacing the held value. Zero flow must sit inside 30..1010 counts; full duty
   at part load more than 50 counts above it.
4. Mixture (optional, physics): the stream joins the manifold after the air meter, so its air is
   unmetered (leans) and its vapour is unmetered fuel (enriches); a canister state gives the vapour
   share. FTE1 has no feed-forward term (FACT), so the plant should leave the correction to the closed
   loop. An air-only stream (empty canister) is the simplest honest default.

## 2. EPC monitor (ext:9, word 0x1224)

### 2.1 Command

FACT (8:4A8D-8:4AE9): command byte 0x12BE (previous in 0x12BF), written to register 0x0F63.
- Output test: all on (Rbb bit 7) = 0xC8, all off (Rbb bit 6) = 0.
- After a monitor failure (Raf bit 4) the command is forced to 0 (8:4AA6-8:4AA9; run: 0x00 with P1747).
- Normal: R28 = pressure request byte 0x12D9 x fn 1:51D6(TFT word 0x121C) / 128 (0x7D above 275 F to
  0x85 below 80 F); command = byte function **1:518E**(R28) + fn 1:51A6(TFT) (-4 at 275 F, 0 at 200 F,
  +5 at 80 F, +8 at 32 F, +18 at -20 F), clamped 0..255.
- 1:518E pairs (request, command): (255, 0) (188, 0) (180, 40) (170, 64) (164, 80) (150, 101)
  (100, 160) (40, 214) (24, 227) (13, 235) (4, 244) (0, 255).
- Run (2000 rpm hold in OD): throttle 0 % request 36 command 0xDB; 15 % 95, 0xA6; 40 % and 90 % 190,
  0x01.

So **the command falls as the requested pressure rises: it is a current, and zero is full pressure**
(FACT for the direction; this settles "which end is high pressure" in `fte1-transmission-v4r.md`). It
fits a variable force solenoid whose open circuit gives maximum pressure (ford-automatics.md §2.1).
INFERENCE: the request is 0.5 psi a count (188 = 94 psi, the top of the published 83-93 psi at WOT).

### 2.2 The monitor law

FACT (8:4B2F-8:4B6A; constants at Rfc+0x2FE = 1:474E): expected word, stored at 0x110E,

    expected = [1:474E] - [1:4750] x command + 2 x [1:4751] x max(VPWR byte - 0xA0, 0)
             = 28511 - 104 x command + 216 x (VPWR byte 0x1088 - 160)

each step saturating (0 below, 0xFFFF above). The supply term's input is the VPWR byte 0x1088 (the
ledger's `vpwr`, ext:8, volts x 16: 0xA0 = 10 V), so it is 3456 word counts (54 counts, 0.264 V) per
volt above 10 V. Run check: command 0xA6, VPWR 0xE3 gives 0x6477; command 0x01 gives 0xA77F; both
equal the formula.

When it is checked (8:4AEE-8:4B2C): engine running; `[1:4764]` = 01; command within `[1:4752]` = 0x14
of the last pass; VPWR byte >= `[1:4765]` = 0xA0; stability counter 0x166A >= 0xFA.

Verdict (8:4B6F-8:4C38), measured = word 0x1224 (copied to 0x126E):
- measured >= expected: counters 0x157C and 0x157B each -1; if the pass before failed, 0x157B +5.
- measured < expected, second pass on: 0x157C +5; a torque-limit term (fn 1:510A on 0x1230 x byte
  0x12C7) sets Rb1 bit 3 at 0x0F00 and clears it below 0x0780 (the P1270 path of extra-inputs §4).
- 0x157C >= 0xFA: **P1747** (record 0x090E). 0x157B >= 0xFA: **P1746** (record 0x0A34): P1746 counts
  recoveries, an intermittent feedback, not a high reading. There is no upper limit (FACT).

Runs: held 0x6480 against expected 0x6477: no code in 8 s; held 0x6440: P1747 pending inside 1 s
after the 7 s start, command forced to 0x00.

### 2.3 Generic statement and plant law

Generic: a pressure-control solenoid feedback whose counts must not fall below a line that is linear
in the command (falling) and in the supply (rising). FTE1's numbers: offset 28511, -104 a command
count, +3456 a volt above 10 V, checked only above 10 V.

Physical reading (INFERENCE, from the line's shape): the input is the solenoid's low-side voltage
through a divider, feedback = g x (Vbat - I x R). The supply slope gives g = 3456 word counts per volt
= **0.2637 V per volt**. In those units the line is Vbat - 1.75 V - 0.0301 V x command: a healthy
coil may drop up to 1.75 V plus 30.1 mV a command count. With the definition's 4.1 ohm coil that is
7.3 mA a count; with the manual's worst 5.66 ohm, 5.3 mA a count. A current of **5 mA a count** (1.00 A
at the output test's 0xC8, the public "about 1 A") stays under the line over the whole tolerance
band, which is how a designer would place such a limit. The current scale is not in the ROM.

Plant law to build: `epc_monitor` word = g x max(Vbat - command x amps_per_count x R_epc, 0) x 65536 / 5,
rounded to the 10-bit step. At 14.2 V: command 0xA6 gives 37314 against expected 25719; command 0xFF
gives 31009 against 16463; at 10 V, 0xFF and 5.66 ohm 9618 against 1991. An open coil reads g x Vbat
(passes: maximum pressure, and P1746 only if it comes and goes); a shorted coil or dead driver reads
low: P1747.

## 3. TFT (ad:0, word 0x01C0)

FACT (8:37A2-8:3838): word 0x01C0 through function `Rf0+0xD2` = **1:2132** (inline `d2 00 c0 01`,
signed output) to 0x1558 in 1/8 F. Above 0x0A98 (339 F: 10 counts or fewer) with timer 0x16BC above
0x28: P0712 (record 0x09EC). Below 0xFE98 (-45 F: 941 counts or more): P0713 (record 0x09EE). 1:2132
is the same function the ECT (ad:8) and ACT (ad:9) use (ledger `function.thermistor`), so **the
strategy assumes the TFT thermistor and its input network are those of ECT and ACT**.

The ROM against public Ford data (5 V full scale):
- The repo's ACT volts table (technical-notes.md §6.4, Cloud): ROM 3.506 / 3.080 / 2.617 / 2.201 /
  1.795 / 1.390 / 1.042 / 0.804 / 0.617 / 0.477 / 0.356 / 0.306 V at 50..248 F in 18 F steps against
  3.52 / 3.06 / 2.62 / 2.16 / 1.72 / 1.35 / 1.04 / 0.80 / 0.61 / 0.47 / 0.36 / 0.28 V: within 0.03 V
  except 0.04-0.075 V at 104-140 F (one long segment of the function). At -40 F the ROM gives 4.563 V;
  a search snippet of a Ford coolant sensor chart gives 925 kohm, 4.54 V.
- The 4R70W table (`4r70w.toml [sensors.tft.curve]`) is the same thermistor family (37 k at 20 C,
  2.7 k at 90 C).

Derivation (no fit: at each node of the part table, the ROM's own word for that temperature gives the
divider share, and share and ohms give the pull-up a plain divider would need):

| T | R, ohm | ROM counts | share | pull-up implied |
|---|---|---|---|---|
| -40 C | 967000 | 935 | 0.9126 | 92.6 k |
| -20 C | 284000 | 887 | 0.8663 | 43.8 k |
| 0 C | 100000 | 791 | 0.7723 | 29.5 k |
| 20 C | 37000 | 631 | 0.6159 | 23.1 k |
| 40 C | 16000 | 451 | 0.4401 | 20.4 k |
| 70 C | 5000 | 213 | 0.2085 | 19.0 k |
| 90 C | 2700 | 126 | 0.1234 | 19.2 k |
| 110 C | 1500 | 73 | 0.0713 | 19.5 k |
| 130 C | 800 | 52 | 0.0512 | 14.8 k |
| 150 C | 540 | 32 | 0.0310 | 16.9 k |

Reading (FACT for the arithmetic, INFERENCE for the circuit):
- **A single pull-up to 5 V does not describe the module.** Where the thermistor is small (70-110 C)
  the three nodes agree: **19.0 / 19.2 / 19.5 k, mean 19.2 k**. Colder, the pin sits lower than a
  19.2 k pull-up allows: something else loads it.
- Taking 19.2 k as the pull-up, the load from pin to return each cold node needs is 254 k (-40 C),
  222 k (-20), 188 k (0), 185 k (20), 274 k (40): one value, **about 220 k** (median 222 k), across a
  thirty-fold range of thermistor resistance. The same two elements follow from the public volts
  table alone (20.4 k and about 250 k, from memory of the Ford ohms column: to confirm).
- Above 110 C the implied value scatters (14.8 k, 16.9 k). INFERENCE: the ROM function has one segment
  from 230 F to 340 F (words 4672 to 640) and the part table's hot nodes are band edges; this is the
  function's coarseness, not the network.

Agreement, the plant's own arithmetic (linear table interpolation as `defs.rs Curve::eval`, share x
1023 rounded) read back through 1:2132:

| Fluid | 19.2 k + 220 k | 19.2 k alone | 24 k alone |
|---|---|---|---|
| -40 C | -35.3 C | -94.2 C | -90.0 C |
| -20 C | -19.7 C | -56.7 C | -44.2 C |
| 0 C | -1.5 C | -12.6 C | -5.6 C |
| 20 C | 19.3 C | 15.4 C | 21.0 C |
| 40 C | 40.4 C | 38.3 C | 45.0 C |
| 70 C | 71.0 C | 70.5 C | 77.0 C |
| 90 C | 90.4 C | 90.1 C | 97.8 C |
| 110 C | 109.6 C | 109.6 C | 122.6 C |
| 130 C | 141.0 C | 141.0 C | 148.8 C |

- Two elements: within 1.5 K at every table node from -20 to 110 C (4.7 K at -40 C). Between nodes
  the plant's straight-line interpolation of ohms adds up to -3.7 K (10, 30, 50, 60 C); that error is
  the definition curve's, not the network's.
- 19.2 k alone: within 2 K from 40 to 110 C, -4.6 K at 20 C, -12.6 K at 0 C, and **below the P0713
  limit (-45 F) for any fluid colder than about -12 C**: a false open-circuit code on a cold start.
- 24 k alone (the usual folk value) reads 7-13 K hot through the working range.
- Above 110 C everything reads 4-11 K hot (the function's last segment).

Runs (scratch ledger, `tft` taken off `held`, `tft_pull_up = 19200`; the prebuilt bench has the key):
88 C fluid gives 135 counts and 0x1558 = 1520 = 190.0 F (87.8 C); 20 C gives 673 counts, 60.0 F
(15.6 C); key on at 0 C 858 counts, 9.4 F (-12.6 C); at -15 C 947 counts, -53.5 F; at -25 C 982
counts, -106 F. All as the table predicts.

## 4. Recommended changes (for the build step; nothing edited here)

| Input | Ledger (FTE1 data) | Plant, generic |
|---|---|---|
| Purge | new signal `purge = dev:0x0C82.3.4` (FACT); `purge_flow` off `held`; correct `fte1-idle-air-v4r.md` (DCO 2 is dead code) | new: a purge valve role read as level-pin duty; a purge stream (duty x full flow x choked-orifice factor of manifold pressure) from a hardware definition; a purge flow sensor curve (volts against flow, lag under 1 s) driving the `purge_flow` role; optional unmetered air and vapour into the manifold |
| EPC monitor | `[plant.transmission] epc_sense_gain = 0.2637` (number FACT from 1:4751, meaning INFERENCE), `epc_amps_per_count = 0.005` (INFERENCE; the ROM bounds it at 0.0073 for 4.1 ohm); `epc_monitor` off `held`; optionally `function` 1:518E (pressure request to command) so the plant can turn the command into line pressure | new: `epc_monitor` = gain x (battery volts - command x amps per count x `[solenoids.epc] resistance`), the command from the `epc` signal (`reg:0x0F63`) |
| TFT | `[plant.transmission] tft_pull_up = 19200`, new `tft_pull_down = 220000`; `tft` off `held` | new key: a resistor from the pin to return in parallel with the sensor inside the existing divider (`divider_counts`); better, interpolate thermistor curves in log(ohm) |

Without the new TFT key, `tft_pull_up = 19200` alone is right within 2 K from 40 to 110 C and must not
be used for cold starts below about -10 C.

## 5. Open

- Purge: the sensor's real volts against flow and the valve's full flow (hardware data, not in the
  ROM); the filter constant 0x33's unit; the duty target's full decode (8:B327-8:B372); the purge
  circuit monitor on ad:15 (P0443), which needs A/D channels 13-15 on an 8065.
- EPC: the driver's amps per count and the divider (module hardware); the request byte's unit.
- TFT: the two network values from a board or a schematic (they are derived here from the ROM function
  and the part table); the Ford ohms-and-volts chart to be read from a fetched source.
- Web pages named above were not readable from this session (network settings).
