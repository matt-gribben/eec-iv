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
- **On the plant (B4, `anti_overboost_cuts_fuel`):** from a plain start R2a reads 0x04, R2a.3
  clear, so R2c.3 never sets however long the engine runs, and Reb.6 follows Reb.3 by 17 failing
  passes (0x01BF 0 → 255 in steps of 15; 0.56-0.62 s). What set R2a.3 in B0's run is not traced:
  the KOER-exit reboot 0x5149 sets R2a.3/.4 (profile-trace §8), INFERENCE that B0's run passed
  through it.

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
- **The spring, sourced (boost B4, 2026-11-26).** The crack moved from the fitted 52 kPa to
  55 kPa: the -31 actuator's "initial lift pressure of 8psi when used without boost control", a
  retailer's page saying it is "the type normally found fitted to the Ford Escort Rs Cosworths"
  (shop.motorsport-developments.co.uk, t34--t28--31-actuator-fits-large--small-turbo-escort-cosworth;
  its -34 page says the same of the -34 at 14 psi, so which is stock stays open), and a
  small-turbo owner's "about 0.6 bar" with the boost valve bypassed on the standard actuator
  (escortrscosworth.com forum thread 12691, stock gauge; the same thread: Ford's workshop manual
  gives no small-turbo procedure). Full open 71 kPa keeps the fitted 16 kPa stroke (an estimate:
  no source). With it (and the turbo's soaked inlet) the base-duty points read 2.7-3.7 kPa over
  target from 3050 to 5000 rpm (the test's band is 10), duty 0 gives 151 kPa at 4350 rpm, and
  2400 rpm reaches 150 kPa. INFERENCE throughout; PassionFord's threads stayed blocked (403).
- **Restrictions to their notes, and the refit (boost B6, the numerics review).** The intercooler
  coefficient 3.5e8 gave 18 kPa across the core at 6000 rpm full throttle against its note's
  "about 5 kPa at full flow": now 1.05e8 (5 kPa at 0.17 kg/s); the filter 7.0e7 gave 6 %: now
  5.5e7 (4.8 kPa); the dump valve reads the drop across the throttle (intercooler outlet to
  manifold), as its note says, not across the core too. Less restriction made 7-14 kPa more boost
  at the base duty, so the actuator bleed area, the fit's free parameter, went from 2.0e-6 to
  1.7e-6 m²: the base-duty points now read -2.1 to +1.9 kPa from target (3050-5000 rpm), duty 0
  gives 157.5 kPa at 4350 rpm, 2400 rpm reaches 156.9 kPa, and stuck shut peaks at 290.9 kPa.
- **The exhaust term.** Without it the fitted boost rose with rpm at a fixed duty (droop the wrong
  way): the base duty rises from 55/128 at 4350 rpm to 63/128 at 5000 for about the same target,
  which a poppet pushed open by exhaust pressure gives (model.md §5.8.4's optional k_e).
- **The solenoid.** With [0xD448] poked to 0x4000 and 0x6000 the plant's per-step share over 2 s
  equals the pin's high time within 0.1 %, and the pin's share over whole pulses is 0x02E0 / 32768
  (`anti_duty_reaches_the_actuator`; section 3's 0.487 was over 0.4 s of edges, part of a pulse
  short).

## 9. The loop closed on the plant (boost-model.md B4, 2026-11-26)

ANTI's ledger now names its MAP input (`[plant] map_input = "bp"`, HSI2 through 0xD2D2 with role
`map.curve`), so the plant drives HSI2 from its manifold and the engine file's turbo is fitted.
Every run below is `tests/engine_anti.rs`, hot, on the dyno with the rollers at 60 mph and the
intake air at 30 °C (ECT 206 °F, ACT 132 °F: inside 0xC504's and 0xC512's unity band).

- **Read-back.** 101.3 kPa gives 154.04 Hz; each pair of 0xD2D2 (17-225 kPa) reads back within
  0.01 Hz; BP 0x0757 latches 239 at 101.3 kPa and 200 at 85 kPa, Rdc.2 clear.
- **WOT at 4500 rpm** (`anti_holds_its_target_on_a_wot_pull`). Reb.7 from the tip-in until the
  error falls under 5324 at 0.53 s; the early target (0x02EA 17920 → 16384) about 209 kPa, met
  within 5 kPa from 3 s; 0x02DC reaches 0xFFFF at 8.5 s; then the target 191.9 kPa, held within
  0.1 kPa from 12 s, duty about 50 %, the I term about +1900. 0x02F8 and the plant within 0.1 kPa.
- **Overboost** (`anti_overboost_cuts_fuel`, `anti_overboost_below_4200_rpm`; the wastegate stuck
  shut after 10 s on target). Reb.3 at 0.18 s (4500 rpm) and 0.27 s (3500), Reb.6 and Rae.0
  0.55-0.60 s later; the injectors stop, the solenoid stays driven, code 353. With the fuel cut
  the exhaust cools (toward the engine file's `exhaust_temp_motored`, 550 K, behind its
  `exhaust_heat_lag`, 1 s; both INFERENCE and optional), the boost falls, Reb.6
  clears under target + 25.9 kPa, and with the wastegate still shut the cut repeats: a fuel-cut
  boost limiter. The load stays under 0xD302 (48456 at 3500 rpm).
- **Load limit** (0xD302 poked flat at 32768): R92.7 at 0.43 s, duty and I 0, the spring's
  148 kPa, latched through part throttle and back; codes 128 and 352 (Reb.2 frozen set at the
  loop-off exit, as section 2.1 of the plan reads the code).
- **MAP unplugged**: Rdc.2 at 0.200 s, the loop off, 0x02F0 and 0x02F8 frozen, the spring's
  boost, code 126; plugged back, 0x02F8 reads 15296 (101.2 kPa) until Rdc.2 clears 0.375 s later.
  HSI2 driven at 90 Hz: Rdc.2 held, 0x02F8 = 15296 throughout.
- **ACT open** (ad9 at the rail): Rdc.5 and Reb.1, the target 24576 (97.3 kPa), code 113; the
  fallback is under the spring's boost, so the overboost cut follows (353).
- **Part throttle**: 49 counts above closed at 2500 rpm, duty 0, the manifold under baro.

- **Against owners' reports.** Small-turbo owners describe the stock car on its gauge as
  overboosting to about 1.3 bar for 8 s, then about 1.0 bar (escortrscosworth.com threads 1047031,
  1079533). The ROM's own shape on the plant matches in time: the early target (0x02EA) about
  1.08 bar until the tip-in ramp 0x02DC runs out at 8.5 s, then about 0.9 bar at 4500 rpm with
  the intake at 30 °C. The magnitudes sit 0.1-0.2 bar under the owners' stock-gauge figures.

- **Spark at full boost (Fable's trace, confirmed by a run).** At 4250 rpm and load 0x031C =
  47955 (188 kPa, ACT 116 °F on the charge air) ANTI commands 9.75° (0x0238): the spark limit
  0x0506 = 9.73° wins the min at 0x24C3-0x2506 against base 0x0504 = 19.75° (base A 20.9° less
  its modifier), reason byte 0x053A = 2; the high-RPM limit 0x0516 (55°) and the ceiling 0x050C
  (63.75°) are far above. The limit is the table 0xD5CC at row 7.05 (0x0532 = 0x070E, of 0-8 on
  0xD6A8) and column 6.84 (0x0530 = 0x06D7) plus its adders: the λ modifier (0xD66B, λ byte
  0x0538 = 99) about +3°, the ACT (0xD64D x 0xD5AA, ACT 58 counts) and ECT (0xD62F x 0xD59C, ECT
  104 counts) terms about -1.4° and -1.2°, and BP (0xD586) about -0.7°. Knock is calibrated off
  (0xD35F = 0, HSI1 masked). So the low spark is the calibration's at this load, not a plant
  artefact; it is sensitive to load (a row of 0xD6A8 is worth 5-7°), which rests on the plant's
  MAF. The 5500 rpm pull's 5.9° is the same table's row 7, columns 8-9.

Findings for the owner:

- **Hot intake against the spring (fixed, from Fable's review).** The turbo's compressor drew
  the intake's air state, which `engine-temp` sets to the coolant's temperature and which relaxes
  over a fixed 60 s, and its intercooler rejected heat to that same air. A warm WOT pull
  (`wot-pull.routine`) so ran 70-100 °C charge air, ANTI's ACT term trimmed its target to about
  150 kPa, under the fitted spring's boost (148-153 kPa), and the overboost cut fired (353; 5500
  rpm at 19.9 s of 20). Now the compressor draws the soaked air as it arrives (ambient plus the
  flow-dependent soak, the same formula the ACT state approaches) and the intercooler rejects to
  ambient; the 60 s state and the NA engines are unchanged. The pull runs clean in 11 s, its one
  failure the routine's generic spark band (ANTI's 5.9° at full boost). The Roots path keeps the
  old inlet (T4J1's pins would move): for the owner. The spring is now sourced (section 8: 55 kPa
  crack, INFERENCE from a retailer and an owner).
- **The total cut on the dyno** (`anti_rev_limit_with_the_turbo`). Held at 7100 rpm at 20 %
  throttle with the turbo fitted: top-ups fire for about a second on the injectors with the
  shorter frozen pulses, then the cut cools the exhaust, the turbo slows (88,500 → 46,000 rpm),
  the manifold falls (62 → 53 kPa), and with Lambse at its 0.75 clip 0x032A (1135) stays under
  1.099 × the frozen 1134: the cut stays total. A dyno hold only; the limiter tests that check
  the top-up path take the turbo out.
- **Not done from Fable's review:** the plan's "no short first period" check on the BP latch (the
  module's own period average is not traced; BP latching the exact baro at two pressures stands
  in for it), and `[readings] map` keeps inHg as its unit, as `bp_inhg` does (a unit-converting
  role would suit other strategies better: for the owner).
