# ANTI (GHAJ0) boost items run for the boost build (trace-8, boost-model.md B0)

Image `research/09-calibrations/GHAJ0/roms/ANTI.bin`. Runs made 2026-11-26 with the emulator's
session API stepping the CPU one instruction at a time (`probes/b0-probe.rs`, a copy of the
scratch test that made them; output in `runs/b0-anti.log`). The setup is trace-4's WOT case: key
on 6 s with HSI2 at 154 Hz, 900 rpm idle 5 s, TP 920 counts and A/D 6 450 for 2 s, then 4500 rpm
(2 PIPs per revolution), VSS (HSI5) at 150 Hz, A/D 6 850, HSI2 at the frequency named. No plant;
every input is set directly. Labels: **FACT (run)** unless marked.

## 1. Loop rate

- 0x7915 is entered **40.00 times per second** (160 in 4 s at WOT 4500 rpm, HSI2 200 Hz), at
  duty 0 as at any other duty (40/s with the loop off, item 3). This settles the plan's conflict
  (40 Hz by code against 62/s inferred from trace-4's integral run): **40 Hz**. The integral
  0x02E2 moved in steps of +58 per pass while it was not limited.
- The self-test chain entry 0x2E0E runs **32 times per second** (128 in 4 s); 0x0260 read 31-33
  (the pass time it measures).

## 2. Time to the overboost cut

- HSI2 stepped from 200 to 236 Hz (0x02F0 = 57987) at 4500 rpm WOT with VSS. Reb.3 set 4.466 s
  later, when the falling WOT target (0x02E4 = 49236, the 0xC6BC boost-time term decaying) put the
  measured value past target + 8520. **Reb.6 (the cut) followed 13.7 ms later, on the next
  self-test pass**: the fault-0x43 counter 0x01BF went 0 → 255 in one pass.
- Why one pass, not 17: the fault helper at 0x4130 (`jnb B3,R2c`) replaces the increment with 255
  (`ldb R42,ff`) and the threshold with [Rfe+36] = [0xDB8A] = 200 while **R2c.3** is set. R2c.3 is
  set at 0x2BA1 (from 0x2B62-0x2B6B) when the high byte of 0x012A, a milliseconds-since-start
  counter (6154 after 6 s of key-on, restarted at the start: 2433 after 2.5 s at idle), is at
  least 0x18 (6144 ms) and R2a.3 is set (FACT, code; R2a.3's meaning is not traced). In this run
  R2c.3 was set 3.09 s after the 236 Hz step (about 16 s after key-on), before Reb.3. So once the
  engine has run about 6 s, **one failing pass logs fault 0x43 and cuts fuel**; the 17-pass fill
  (15 per pass) holds only while R2c.3 is clear. The plan's "17 passes" holds only in that window.

## 3. HSO 6 at the duty extremes

Fixed duty poked at [0xD448] (the calibration override), WOT 4500 rpm, measured over 0.4 s from
the HSO 6 edge record:

| 0x02E0 | Edges in 0.4 s | High share | Pin level |
|---|---|---|---|
| 0x0001 | 32 (40 Hz) | 0.0017 | low between pulses |
| 0x4000 | 32 | 0.4872 | |
| 0x7FFF | 32 | 0.9523 | |
| 0x8000 | 0 | 1.0000 | held high |
| 0 (loop off: HSI2 stopped, Rdc.2) | 0 | 0.0000 | held low |

- Duty 0x8000 makes no edges and holds the pin high; duty 0 makes no edges and holds it low.
  0x7915 still runs 40 times per second in both.
- Between them the high share is a little under 0x02E0 / 32768 (0.487 at 0x4000, 0.952 at 0x7FFF):
  the on time near the period end is cut short (the 0x553F time checks; not decoded further).
- Underboost does not reach 0x8000: with HSI2 at 120 Hz the spool band holds the duty at 16712
  (0x4148, 51.0 %), Reb.7 set.
- The command byte logged for every HSO 6 edge is 0x2A.

## 4. The self-test chain per pass

0x3F15 is entered on 88 of 128 passes (0.69 per entry to 0x2E0E); the other passes reach the
fault logging through the jump to 0x3F18 (0x3E72 `sjmp 3f18`). The fault-0x43 helper call ran on
every pass (31-35 ms apart). So the logging runs once per pass, not always through 0x3F15.

## 5. No fuel without HSI2 edges

Key on 6 s with HSI2 stopped: 0x0756/0x0757 stay 0. At 900 rpm the injector HSO 0 fired 3 times
in 3 s. With 0x0757 poked to 239 before the crank it fired 23 times in 3 s (every cycle). So the
BP value left at power-up (0) is what stops the fuel when the MAP sensor gives no edges.

## 6. ECT and ACT byte units

The ledger's thermistor curve driven on A/D 8 and A/D 9 at 32-248 °F gave Ra7 = Ra8 = 16, 35, 52,
71, 89, 98, 107, 116, 125: **2 °F per count**, byte ≈ °F / 2 (within one count). So the target's
ECT cut (0xC504) starts at byte 120 = 240 °F (0.90 at 250 °F, 0.75 at 254 °F) and the ACT term
(0xC512) is 1.0 at byte 50 = 100 °F.

## 7. Load scale and which trip comes first

- Load 0x031C against A/D 6 and rpm, with the MAF flow from the ledger's MAF curve (0xC020,
  0.3168 kg/h per unit): **Load 32768 ≈ 0.60 g of air per intake** (0.592 at 400 counts, 0.601 at
  600, 0.604 at 800; 0.56 at 200 counts). INFERENCE for the unit; FACT (run) for the ratios. That is
  close to one 0.5 L cylinder of air at standard density.
- 0x031C caps where the MAF reading tops out: 53451 at 4500 rpm (A/D 6 ≥ 900), 51262 at 3000 rpm
  (≥ 800). At 1500 rpm it reads 34694 from 600 counts and falls to 28908 at 1000-1023 (a
  plausibility substitute; not traced).
- At 4500 and 3500 rpm, WOT, VSS on, after 8 s at WOT (the sustained target 184.7 / 182.8 kPa),
  HSI2 stepped to target + 40 kPa (237.2 / 235.6 Hz), A/D 6 at 850 or 1023: **Reb.3 set about
  42 ms after the step and Reb.6 one pass later (about 30 ms)**; the load stayed at the meter's
  cap (53451 at 4500 rpm, 54079 at 3500 rpm), below 0xD302's 57344, so R92.7 (code 128) never set,
  and no MAF fault (Rdc.3, Re1.3) set. The loop stayed on, so the loop-off freeze of Reb.3 was not
  exercised. Below about 3500 rpm the cap is lower still, so on this MAF the load limit is not
  reachable by boost alone at these speeds.
