# B1: the BOA modules' A/C request and cut-out (1GAA, BABY)

Build B1 of `emulator/docs/plans/bob-plant-models.md` (piece 3). Labels as GTAS4.md: **FACT** =
the module's code or a cited run; **INFERENCE** = reasoned, reason given; **UNKNOWN**. Addresses
are 1GAA's unless marked BABY. Runs in `../runs/ac/` (scripts `.jsonl`, logs `.log` beside; the
BABY runs are the same scripts on BABY.bin, logs `baby_*.log`). No run pokes the calibration,
writes RAM or holds an input: the request is the driver's switch, full throttle the driver's foot.

## 1. The request on HSI 4

- FACT (GTAS4.md section 8): KOEO posts 539 with HSI 4 high and none with it low.
- FACT (run `ac_request`): with the plant's request on (`[plant.inputs] switches` `acc`, an HSI
  line the plant drives by a timed edge) Ree bit 7 is set 9 ms later, written at 0x663A (BABY
  0x6732, 7 ms); request off clears it.
- FACT (run `koeo_ac_on`, BABY `baby_koeo_ac_on`): KOEO on the car with the request on sends 539
  in its fast block (539, 10, 111); with it off KOEO passes (111, 10, 111).
- The bench key `koeo_hsi_low = ["acc"]` stays: on the bench it is the A/C switch left off. Under
  the engine plant the switch takes the line over (the plant owns it; the bench's rest-low hold
  releases it).

## 2. LSO 6: the cut-out and the watchdog strobe

- FACT (code): 0x9CF0-0x9E0C set R46 bit 6 to cut (orb at 0x9DBB, 0x9DEE; BABY 0x9FC7, 0x9FFA)
  and clear it to release (an2b at 0x9DF9; BABY 0xA005); R46 reaches the LSO port R2 at
  0x4B45-0x4B4C (BABY 0x4C23-0x4C2A). Rea bit 3 (A/C on) = Ree bit 7 and R46 bit 6 clear
  (0x9DFF-0x9E05).
- FACT (run `wac_watchdog`, BABY `baby_wac_watchdog`): at a warm idle with no request R46 = 0xC0
  and the port = 0xC0; LSO 6 drops to 0 for 2.6 us about every 2 ms (`lso_changes` pairs 128 then
  192, 2.6 us apart) by the `xorb R2,0x40` pairs at 0x4385/0x438D and 0x4C1A/0x4C22 (BABY
  0x445B/0x4463, 0x4CF8/0x4D00), the log points showing R46 = 0xC0 at each.
- So the pin is R46 bit 6 with a 2.6 us strobe. The plant reads an LSO load as the bit's mean over
  each of its steps (`engine.rs` `lso_mean`), as a relay does: INFERENCE that a relay's armature
  (milliseconds to pull in or drop out) cannot follow 2.6 us. The clutch therefore follows R46.6.
- INFERENCE: LSO 6 drives a relay in series with the driver's A/C switch, cutting at 1: 1GAA has
  no clutch command of its own (no other A/C output), its cut conditions (wide open, high and low
  RPM, hot coolant, after start, the closed-throttle engage delay) are a cut-out's, and A9L's LSO 6
  is ACC/WD. Declared as `[plant.inputs] ac_cutout = [["wac", 1]]`.

## 3. The cut-out on the plant

FACT (run `ac_request`, BABY `baby_ac_request`; the Scorpio automatic, 25 degC):

| Event | 1GAA | BABY |
|---|---|---|
| request on at idle in P | Ree.7 at 10.569 s | 10.567 s |
| R46.6 cleared, clutch engaged | 11.287 s (0x9DF9) | 11.294 s (0xA005) |
| full throttle in OD at 32 mph | R98.6 and R46.6 set in 29 ms (0x9DBB), Rce 724 counts; clutch off | 15 ms (0x9FC7) |
| back to 15 % | R98.6 cleared 2.02 s later (0x9D40); R46.6 cleared at once (0x9DF9); clutch on | 2.04 s (0x9F4C); 0xA005 |
| request off | R46.6 set, clutch off | the same |

The 0.72 s from request to engagement is the request's settle time (0xCCA2, 0.3 s at 0x9DCE) and
`scalar.ac_ct_engage_delay` (0.40 s at closed throttle, 0x9DE3); the 2.0 s hold is
`scalar.ac_wot_hold` (16 x 0.125 s).

Run `ac_paths` (1GAA): log points at 0x9DC3 (`scalar.ac_min_off_time`, 687 hits), 0x9DCE (35)
and 0x9DE3 (20) run only with the request on; at 0x91B7 and 0x926C (the A/C idle speed and air
adders) R3F reads 6 (bit 1, the A/C on) with the request on and 4 before it. 0x947A (the A/C load
adder) is not reached at idle standing in OD on the brake (its gate is the RPM above the control
band in drive; not an A/C gate).

## 4. Left open

- The heated-windscreen request (0x03C8 counting changes of the A/C line in [0xC006] / [0xC008])
  stays defined from the code: what pulses the line on the car is UNKNOWN (Decision 6).
- The vehicle file's `[ac]` and `[steering]` figures are the MT-75 sibling's PLACEHOLDERs. 1GAA has
  no pressure switch input, so the high side's figures do not reach the module.
- The relay's identity and polarity in the harness (series with the dashboard switch) is
  INFERENCE until a wiring diagram for the 1991-94 Scorpio's A/C is read.
