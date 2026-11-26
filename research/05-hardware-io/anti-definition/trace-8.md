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

## 8. The turbo fitted to the base-duty cells (boost-model.md B3, 2026-11-26)

ANTI's engine file (`emulator/definitions/engines/ford-cosworth-yb-2.0-turbo.toml`) now holds a
`[boost]` turbo. ANTI's ledger does not use it until B4, when the module reads manifold pressure
from the plant; the tests fit it themselves (`tests/engine_anti.rs`, `tests/turbo_model.rs`).

- **Sources (B3-R).** The site fetches were refused by the network, so these are search excerpts,
  each labelled INFERENCE in the file: the small turbo as Garrett TB2807 452062 (OE YB1233/A), a
  T25-class unit with a 0.64 A/R turbine (one forum post); 0.8 bar maximum boost (owners' club
  history; another page gives 0.7); 220 PS at 5750 rpm and 290 N·m at 2500 rpm (automobile-catalog,
  carsales.com.au); a 60-trim T25 compressor wheel of 51-60 mm, a 53 mm turbine wheel, a T25 55-trim
  map peaking near 73 %; the throttle body larger than the 2wd Sierra's (FAF285, Fast Ford November
  2009; one owner measured a Sierra's at 55 mm); compression 8.0:1 (Fast Ford, RS Owners Club of
  Australia). No compressor or turbine map, rotor inertia or wastegate spring for this part was
  found: the ellipse and turbine figures are model.md §8's generic T25-class values, the inertia
  bounded from the wheel sizes (1-4e-5 kg·m²).
- **Garrett's parts (2026-11-26, garrettmotion.com opened).** Garrett has no page for 452062.
  The nearest published parts: the GT2560R compressor (46/60 mm, FACT from its Reference Data)
  and the GT2554R/GT2560R turbine (53/42 mm, 62 trim, 0.64 A/R, "MAXIMUM EFFICIENCY 65%", FACT).
  Read off their charts (INFERENCE, about ±0.3 lb/min and ±0.02 PR): the compressor's speed lines
  56,569-144,864 rpm, surge from (4.7 lb/min, 1.25) to (17.3, 2.50), choke from (22.0, 1.30) to
  (35.2, 2.09), peak 75 % at about (18.5, 1.57); the turbine choked at about 14.0 lb/min (9.1 at
  ER 1.2, 12.1 at 1.5, 13.9 at 2.0). Fitted (corrected flow at 298 K and 101.3 kPa, which Garrett
  does not state): the compressor ellipse a1 0.536, a2 1.07 on a 60 mm wheel (rms 0.06 in Φ), peak
  efficiency at Φ 0.33 and 99,000 rpm; the turbine c0 1.886e-5 and k 2.75 (within 0.4 lb/min).
  The ROM-only fit had needed c0 1.7e-5: the two agree within 10 %. Charts and digitising
  scripts: the session's scratch `dl/garrett/` (not kept in the repository).
- **The fit (D8).** Base duty is the 0xC64E row-9 cell / 128 (42-49 %, not the cell as a percentage).
  The rpm axis 0xD6CC is linear from 2400 (column 4) to 5000 rpm (column 8). Targets are 0xC5E0 row
  9 × 256 × 47744/48850 in loop counts (§7, model.md §2.1). Fitted to them on Garrett's parts:
  wastegate area 3.0e-4 m², spring 52-68 kPa gauge, actuator bleed/feed 2.0, the exhaust's share
  on the poppet 0.07, the exhaust manifold reaching 1110-1195 K at full throttle (flow constant
  0.03 kg/s), idle valve 2.87e-5 m² (D8's idle rule: 26.1 kPa against the divider's 24.1).
- **Result** (`anti_boost_follows_the_base_duty`: hot, intake air 30 °C, dyno, full throttle 10 s,
  the solenoid held at the base duty by the plant):

  | rpm | duty | MAP kPa | target kPa | turbo rpm | wastegate | load 0x031C |
  |---|---|---|---|---|---|---|
  | 2400 | 0.469 | 141.3 | 189.6 | 81,181 | 0.00 | 37,157 |
  | 3050 | 0.422 | 179.7 | 182.0 | 109,467 | 0.10 | 45,679 |
  | 3700 | 0.430 | 181.8 | 183.0 | 114,155 | 0.25 | 45,737 |
  | 4350 | 0.430 | 181.5 | 183.0 | 117,971 | 0.36 | 45,184 |
  | 5000 | 0.492 | 189.5 | 190.5 | 126,905 | 0.40 | 46,337 |

  At 2400 rpm Garrett's turbine has not spooled (the wastegate shut): the target there is not met,
  as the module's spool band allows. At 4350 rpm: duty 0 gives 148.4 kPa (the spring's boost), the
  wastegate stuck shut 272.7 kPa (past the +32.1 kPa overboost trip), and at the spool duty (51 %)
  the wastegate stays shut while MAP is more than 43.3 kPa under target. The load stays under
  0xD302's 57344 at every point.
- **The exhaust term.** Without it the fitted boost rose with rpm at a fixed duty (droop the wrong
  way): the base duty rises from 55/128 at 4350 rpm to 63/128 at 5000 for about the same target,
  which a poppet pushed open by exhaust pressure gives (model.md §5.8.4's optional k_e).
- **The solenoid.** With [0xD448] poked to 0x4000 and 0x6000 the plant's per-step share over 2 s
  equals the pin's high time within 0.1 %, and the pin's share over whole pulses is 0x02E0 / 32768
  (`anti_duty_reaches_the_actuator`; section 3's 0.487 was over 0.4 s of edges, part of a pulse
  short).
