# Boost model for the engine plant: research notes (model)

Scope: a mean-value boost model (turbocharger with wastegate, and Roots supercharger with bypass)
for the 1 ms fixed-step engine plant in `emulator/src/engine.rs` (`physics()`, boost worktree at
edis-e4 93c759f). Targets: ANTI (GHAJ0, Escort RS Cosworth 2.0 turbo, Garrett T25, EDIS-4) and
T4J1 (CZAW0-e708e5b1, Thunderbird SC 3.8, Eaton M90).

Labels: **FACT** (ROM bytes, code, a run, or a source's own words), **INFERENCE** (reasoned; the
reason is given; "INFERENCE (recall)" marks an equation or constant written from memory and not
checked against a fetched source), **UNKNOWN** (nothing bounds it). Hardware values (T25 map,
wastegate spring, M90 pulley, intercooler, where the MAF and ACT sit) are the sibling
`hardware.md` notes' job; this file names the slots they must fill and gives generic ranges.

Prototype and ROM dump scripts: `tools/model_proto.py`, `tools/model_proto_substep.py`, `tools/model_rom_dump.py`
(run with `python3 -I`; the sub-step script takes the `tools/` folder as its argument). The source text
extracts were kept in the research run's scratch folder and are not copied here.

---

## 0. Sources

Read (downloaded, each into its own folder in the research run's scratch folder; not kept here):

| Key | Source | Where it came from |
|---|---|---|
| E02 | L. Eriksson, L. Nielsen, J. Brugård, J. Bergström, F. Pettersson, P. Andersson, "Modeling of a turbocharged SI engine", Annual Reviews in Control 26(1):129-137 (2002; the publisher page says 2001). Saab 2.3 l turbo. | https://web.archive.org/web/2022id_/https://www.fs.isy.liu.se/Publications/Articles/AAC_01_LE_LN_JB.pdf (the live LiU link 404s) |
| E07 | L. Eriksson, "Modeling and Control of Turbocharged SI and DI Engines", Oil & Gas Science and Technology - Rev. IFP 62(4):523-538 (2007), DOI 10.2516/ogst:2007042 | https://web.archive.org/web/2020id_/https://ogst.ifpenergiesnouvelles.fr/articles/ogst/pdf/2007/04/ogst06101.pdf (the live page answers with a captcha) |
| T09 | A. Thomasson, L. Eriksson, O. Leufvén, P. Andersson, "Wastegate Actuator Modeling and Model-Based Boost Pressure Control", IFAC Workshop on Engine and Powertrain Control, Simulation and Modeling, Paris, 2009 | https://web.archive.org/web/2022id_/https://www.fs.isy.liu.se/Publications/Articles/ECOSM_09_ATLEOLPA.pdf |
| S24 | O. Lind Jonsson, L. Eriksson, "The Application and Advantages of a Generic Component-Based SI/CI Engine Model with VVA Compatibility", SIMS EUROSIM 2024, DOI 10.3384/ecp212.045. The open-source LiU MVEM (Simulink); a 2.0 l turbo Volvo petrol engine is one of its two cases | https://ecp.ep.liu.se/index.php/sims/article/download/1103/1009/1165 |

Pages read, not downloaded:

| Key | Source | URL | What it gives |
|---|---|---|---|
| WRB | Wikipedia, "Roots blower" | https://en.wikipedia.org/wiki/Roots_blower | "may achieve an efficiency of approximately 70%" at "a maximum pressure ratio of two"; "Higher pressure ratios are achievable but at decreasing efficiency"; "at moderate speed and low boost, the efficiency can be over 90%"; no internal compression |
| ACO | Atlas Copco, "Screw versus roots technology in low pressure blowers" | https://www.atlascopco.com/en-us/compressors/air-compressor-blog/screw-versus-roots-technology-in-low-pressure-blowers | Roots "uses isochoric compression"; compression "occurs externally against full counter-pressure"; example: 35 °C in, 0.7 bar(g) out, "air discharge temperature of 125 °C" |
| RS | The Ranger Station, "Eaton M62, M90, M112 superchargers" | https://www.therangerstation.com/tech/eaton-m62-m90-m112-superchargers/ | M90 "Displacement per revolution, Liters: 1.475"; "Sustained RPM: 12,000"; "Max boost: 10 psi / 520 cfm @ 12,000 rpms"; T-Bird SC 3.8 listed; "A Bypass Valve is included with every supercharger" |

Found by search only, not fetched (the LiU page redirected and was not read): the LiU "TCSI
Engine Simulation Testbed", a Simulink MVEM of a turbocharged SI engine with a PI boost
controller, https://www.vehicular.isy.liu.se/Software/TCSI_Testbed and
https://uk.mathworks.com/matlabcentral/fileexchange/80110-tcsi-engine-simulation-testbed. An open
model to compare structure against later.

Cited through the papers above only (not fetched; titles and numbers confirmed by search):
- J. B. Heywood, *Internal Combustion Engine Fundamentals*, McGraw-Hill 1988, App. C (compressible
  orifice): E07 §2.2.2 cites "Appendix C in [14]", and E07's reference 14 is "J.B. Heywood (1988)
  Internal Combustion Engine Fundamentals"; E02 §5 cites Heywood 1988 for the throttle equation.
- P. Moraal, I. Kolmanovsky, "Turbocharger Modeling for Automotive Control Applications", SAE
  1999-01-0908, https://saemobilus.sae.org/content/1999-01-0908: cited by E02 §6 for compressor
  map parameterisations and turbine flow.
- E. Hendricks, S. Sorenson, "Mean Value Modelling of Spark Ignition Engines", SAE 900616,
  https://saemobilus.sae.org/content/900616: three-state MVEM (already cited by engine-physics.md
  §4.2).
- L. Guzzella, C. Onder, *Introduction to Modeling and Control of Internal Combustion Engine
  Systems*, 2nd ed., Springer 2010, DOI 10.1007/978-3-642-10775-7: the VE form engine-physics.md
  §4.2 already uses. Not read here; anything below attributed to it is INFERENCE (recall).
- M. Müller, E. Hendricks, S. Sorenson, "Mean Value Modelling of Turbocharged Spark Ignition
  Engines", SAE 980784: cited by E02.

Roots supercharger: no fetched source gives a control-oriented Roots model. The flow and
efficiency equations in §5.10 are derived here from the isochoric premise (ACO, WRB) and checked
against ACO's example and WRB's "about 70 % at PR 2". Leads not fetched: Cole & D'ath, "Computer
Modeling of Roots Blower Systems", Int. Compressor Eng. Conf. 1974 paper 128 (equivalent-nozzle
leakage); SAE 2018-01-0164 (GT-SUITE Roots model).

---

## 1. Where it plugs in today

`physics()` (engine.rs 1384-1560 in the boost worktree) has one air state, `map_ratio` = MAP /
baro, moved towards an algebraic divider target with τ = V_man / pumped volume, clamped 10-500 ms.
FACT (code). Every consumer of it and what each must do above 1.0:

| Consumer (line) | Today | With boost |
|---|---|---|
| `cyl_air_kgh` (1413) | ρ(baro, ACT) · V_d · n/120 · ve · map_ratio | = η_v · p_im · V_d · n / (120 · R · T_im): the same expression when p_im = baro·map_ratio and T_im = ACT, so the NA path stays bit-identical if it keeps its own formula |
| `filling_kgh` → MAF meter (1414-1417) | meter = cylinder flow + manifold filling | The meter reads the filter flow into V_af (§3, §5.11): before the compressor (turbo) it follows the compressor flow plus V_af filling; before the throttle (Roots) the throttle flow plus filling. The mass flows are explicit, so no separate filling term. Position is a hardware slot (§6) |
| `mbt` (1476) | 25 + 15·(1 − map_ratio) | Above 1.0 this gives 10° at 2 bar. Use 25 + 15·max(0, 1 − p_im/baro) − k_b·max(0, p_im/baro − 1), k_b about 2-4°/bar. INFERENCE (until EP4's per-event cycle gives MBT) |
| `loss_bar` pumping (1496) | (1 − map_ratio) bar | (p_em − p_im)/100 kPa: p_em is the turbine-inlet pressure (turbo) or baro + exhaust-system drop (NA, Roots). A Roots engine at boost gets a pumping gain; a turbo at WOT usually a loss (p_em > p_im) |
| Torque (1494-1498) | combustion − friction − pumping | Also − blower drive torque (Roots): P_blower / (η_belt · ω_e) |
| ACT (1557-1559) | ambient + soak, τ 60 s (warm-up scaled) | Charge temperature after the intercooler (§5.6) plus soak; the ACT sensor sees it with its own lag. Sensor position is a hardware slot |
| BP (attach, 1026) | fixed `[bench] bp_half_period_states` | ANTI: no separate BP sensor; HSI2 is MAP (§2.1). T4J1: unchanged (HSI2 is a BP sensor, profile-trace.md §3) |

**Bit-identity rule.** With no `[plant.boost]` section the plant runs today's code path
unchanged, so every A9L/ANY1/VET1 test keeps its numbers. The boost model is a second path
selected by the profile.

**Same breathing as EP3.** engine-physics.md §4.2 already plans the throttle as a compressible
orifice with Ψ(pr), the idle valve as an orifice, the isothermal manifold ODE
dp/dt = R·T/V·(Σṁ_in − ṁ_cyl), VE with the (r_c − (p_e/p_m)^(1/γ))/(r_c − 1) term, exhaust
pressure, and "Use a semi-implicit update anyway" (FACT, plan text). The boost model is EP3's
breathing with more volumes upstream (compressor outlet / intercooler) and downstream (exhaust
manifold), so it is built as EP3's control-volume and restriction components, not as a second
model. If boost is built before EP3, the components below are EP3's components and the NA path
keeps the legacy divider until EP3 switches it.

---

## 2. What the ROMs decide (acceptance checks for the plant)

### 2.1 ANTI (GHAJ0): sensor, actuator and limits

All addresses are in the single 56 KB bank (file offset = address − 0x2000). Bytes from
`tools/model_rom_dump.py` on `research/09-calibrations/GHAJ0/roms/ANTI.bin` (sha256 196bcc17...);
code and runs from `research/05-hardware-io/anti-definition/trace-2.md` §B, `trace-4.md` §1-§4,
`trace-5.md` §3, `GHAJ0-ANTI.md` §4-§5.

**Air metering is MAF** (A/D 6; fuel and spark follow it; GHAJ0-ANTI.md §4). FACT. HSI2 reaches
fuel only through key-on BP and the overboost cut (trace-4 §1). FACT.

**HSI2 = frequency MAP sensor.** Mode byte 0xC4D8 = `01` selects it. The handler takes
frequency X = 0x065B9AAB / period (period in 2.4 µs ticks), so X = Hz × 256 (0x065B9AAB =
106 666 667 = 256 × 416 667; trace-2 B2). FACT. Curve 0xD2D2, word pairs (X = Hz·256, Y = inHg·512):

| Bytes | Hz | Y | inHg abs | kPa abs |
|---|---|---|---|---|
| `FF FF 00 A8` | 256.0 | 43008 | 84.00 | 284.5 |
| `00 FF 00 A8` | 255.0 | 43008 | 84.00 | 284.5 |
| `80 ED E1 84` | 237.5 | 34017 | 66.44 | 225.0 |
| `B8 D7 1F 76` | 215.7 | 30239 | 59.06 | 200.0 |
| `97 C5 5C 67` | 197.6 | 26460 | 51.68 | 175.0 |
| `80 B5 94 58` | 181.5 | 22676 | 44.29 | 150.0 |
| `D7 A6 D2 49` | 166.8 | 18898 | 36.91 | 125.0 |
| `EE 9B 05 3E` | 155.9 | 15877 | 31.01 | 105.0 |
| `40 93 FB 33` | 147.2 | 13307 | 25.99 | 88.0 |
| `DC 84 43 22` | 132.9 | 8771 | 17.13 | 58.0 |
| `E4 72 0A 0A` | 114.9 | 2570 | 5.02 | 17.0 |
| `00 00 0A 0A` | 0 | 2570 | 5.02 | 17.0 |

- The Y values land on round kPa (17, 58, 88, 105, 125, 150, 175, 200, 225) when read as
  1/512 inHg: that supports the trace's INFERENCE unit strongly (still INFERENCE: arithmetic on
  FACT bytes). The 237.5 → 255 Hz segment jumps to 284.5 kPa with no round-kPa point; read it as
  an end cap, not sensor data (INFERENCE).
- **Plant transfer:** f = inverse of 0xD2D2, piecewise linear in kPa between 17 and 225 kPa (the
  sensor's own transfer is the hardware slot `map_sensor`; the default is the ROM's curve read
  backwards, as the plant already does for MAF and thermistors). At 101.3 kPa: 154.0 Hz
  (trace-4: "sea level is about 154 Hz"). Half period on the bench = SPS / (2 f).
- The 17 kPa floor means the sensor is meant to read manifold vacuum: tap after the throttle, so
  the plant feeds it **p_im**, not compressor outlet pressure. INFERENCE (from the curve range).
- **Edges from reset.** With no HSI2 edges ANTI sends no injector pulses (GHAJ0-ANTI.md §4). FACT.
  The plant starts the HSI2 wave at attach and retunes it with `retune_hsi_square_wave` (no restart,
  so no short period).
- **BP at key-on.** BP word 0x0756 = 0x041C << 2 when the key has been on ≥ 5 s with the engine
  stopped and the period is stable; BP byte 0x0757 = 0x02F8 / 64 (1/8 inHg). A start before 5 s,
  an unstable or short first period, or a sample outside 16-32 inHg leaves the default
  0xD048 = `EF` (239 = 29.9 inHg) or the KAM copy. FACT (trace-4 §1). Check: plant baro 101.3 kPa,
  key on 6 s, then crank: 0x0757 = 239; baro 85 kPa: 0x0757 = round(85/3.38639·8) = 201.
  Starting the wave together with reset gave a short first period on the bench (trace-4 §1, §10);
  the plant check must show it does not.
- MAP to loop units 0xC5C4: `00 94 B8 FE` / `00 0A CD 0C` = (74 inHg, 65208), (5 inHg, 3277): loop
  counts = 897.55·inHg − 1211, flat above 74 inHg (250.6 kPa). So 1 kPa = 265.05 loop counts.
  FACT (bytes), unit INFERENCE.

**Actuator output and its sign.**
- Duty word 0x02E0 drives HSO 6 (HSO 7 instead when 0xD878 = 14; ANTI has `0D` = 13), through
  HSO table 0x5422 (set cmd 0x56, clear 0xC6). Period: 0x7B3B `ldw R34,[Rf2+33e]` (Rf2 = 0xC1C4,
  so [0xC502] = `33 33` = 13107), 0x7B43 `ml2w R34,cb73` (immediate 0xCB73 = 52083), high word
  13107 × 52083 / 65536 = **10416 ticks** of 2.4 µs = 25.0 ms = **40 Hz** → 0x02EC; on time =
  period × 0x02E0 → 0x02EE (0x7B4B-0x7B51). FACT (listing, bytes; trace-2 B5, trace-6). Duty = share of time the pin is high = 0x02E0 / 32768
  (measured at every closed-loop point, trace-4 §2). FACT.
- Code (eec-dis, read-only): error 0x02E6 = 0x02E4/2 − 0x02F0/2 (0x7C2E-0x7C58:
  `ldw R32,[R6c+70]; shrw R32,1; shrw R3c,1; ... sb2w`), P = `sml2w R3c,[Rf2+338]` at 0x7A45
  (0xC4FC = `33 03` = 819), clamped and `shldw R3c,3` → 0x02E8; integral `sml2w R34,[Rf2+32e]`
  at 0x7A8D (0xC4F2 = `9C 00` = 156), limits picked at 0x7A70-0x7A84; duty = 4·(base/2 + (P+I)/4)
  clamped to 0..0x8000 (0x7AC9-0x7B37). FACT (listing). So a target above the measured MAP raises
  the duty, and the P×2 run raised duty (0x02E8 195 → 391, 0x02E0 25128 → 25324 at WOT;
  trace-4 §2). **More duty = more boost** is the ROM's sign. FACT. The plant's solenoid and
  actuator must make boost rise with duty. (T09 Fig. 3 and §2.6: on their GM engine too, more
  duty lowers actuator pressure and closes the wastegate. FACT, source.)
- Physical gains (INFERENCE from FACT bytes; the loop rate is not traced):
  - error counts = 132.5 × (target − MAP) kPa;
  - P: duty += 0x02E8 ≈ error·819·8/65536 = 0.1·error counts → **0.040 % duty per kPa**;
  - I: 0x02E2 += error·156·8/65536 per pass. The run with I max 4000 rose 1160 counts in 0.5 s at
    error ≈ 1959 (target 49982, MAP 46064): about 62 passes/s, so **≈ 0.48 % duty per kPa per
    second**. INFERENCE (rate from one run);
  - I limits: WOT side (TP > 0xC782(RPM)) +1229·8 = +9832 counts (+30 % duty) / −819·8 (−20 %);
    else [0xC4FA]/[0xC4F8] = 0/0: **no integral at part throttle**. FACT (bytes `CD 04`, `CD FC`,
    `00 00`, `00 00`).
- **The loop is feed-forward dominated.** P is tiny (15 kPa under target → 0.6 % duty) and I is
  slow and bounded; the base duty table does the work. Base duty = cell × 256 / 32768 = cell/128
  (×ACT term 0xC51E, 1.0 nominal; trace-4 §2). T09 §3 describes the same industrial structure
  (static feed-forward map of the duty "needed for desired boost pressures", plus PID). So the
  plant must give **about the target at duty = base cell / 128** in steady state, at each
  (TP, RPM). INFERENCE (strong). This is the actuator fit anchor (§5.8.4).

**Tables (rows = TP above closed via 0xC294; columns = RPM via 0xD6CC).**
- Row axis 0xC294 (TP above closed, A/D counts = X/64): row 0 at 0, row 5 at 250 counts, row 7 at
  450, row 9 from 700 counts (`80 3E 00 05`, `80 70 00 07`, `00 AF 00 09`). FACT (bytes).
- Column axis 0xD6CC (RPM): col 0 ≤ 750, col 4 at 2400, col 8 at 5000, col 9 at 5700, col 10
  from 6700 rpm (cols 1-3 interpolate 750-2400). FACT (bytes).
- Target 0xC5E0 (10 × 11, cell << 8, then × ECT, ACT, BP terms and the time multiplier
  0x02EA = 0xC6BC cell << 8, 16384 = 1.0; trace-2 B1, B5). WOT row 9:
  `102 106 113 128 196 188 189 189 197 192 161`. Runs at WOT 4500 rpm: target 52220 with
  0x02EA = 17920 (70/64) and 49982 with 17152 (67/64); both divide back to **47744 at 64/64**
  (52220 × 64/70 = 47744, 49982 × 64/67 = 47745). So:
  - **sustained WOT target (multiplier 1.0, after ~8 s of boost) ≈ 47744 = 54.5 inHg = 184.7 kPa
    abs** (≈ 0.83 bar boost);
  - **early WOT target (first seconds, 0xC6BC up to 73/64)** up to ≈ 201.5 kPa abs (52220 at
    70/64);
  - part throttle 2500 rpm 39248 = 45.1 inHg = 152.8 kPa.
  FACT (runs, arithmetic), units INFERENCE. The cell-only value at 4500 rpm (column 7.23,
  ≈ 191 × 256 = 48850) is 2 % above 47744: the ECT/ACT/BP terms (not dumped) make up the rest.
- Base duty 0xC64E (10 × 11). Row 9: `0 0 0 54 60 54 55 55 63 70 56` → 42-55 % duty from
  2000 rpm. Rows 0-1 zero. FACT (bytes).
- First-seconds WOT base duty 0xC71F (9 × 11, row = boost-time accumulator 0x02DC >> 5, used while
  0x02DC < 0xFFFF, about the first 8 s of WOT boost): 55-70 cells = 43-55 %. FACT (trace-4 §2).
- Time multiplier 0xC6BC (9 × 11, row = 0x02DC / 8192): 69-73 (of 64 = 1.0) at 2400-4400 rpm in
  rows 0-5, falling to 64 in row 8: the target is up to 14 % higher in the first seconds of
  boost and settles after about 8 s. FACT (bytes); the "early boost allowance" reading is
  INFERENCE. The plant's boost must be able to follow a target that steps down by about 14 %
  after 8 s.
- **Spool fixed duty.** While error > [0xC4DE] = 5734 counts (MAP more than 43.3 kPa under target)
  the duty is fixed at [0xC4E2] = 16712 = **51 %** and the PI is cleared (0x7B7A-0x7BE2). FACT.
  Plant check: at 51 % duty the wastegate stays (near) shut until MAP is within ~43 kPa of target,
  or the car would not spool.

**Overboost and load limits.**
- Overboost flag (0x7CC1, gate 0xC584): RPM·4 > [0xC4E8] 11000 (2750 rpm), TP > [0xC4EA] 19200,
  error < −[0xC4E6] 4260, and loop MAP > 0xC584's Y = 24576 (flat; = 97 kPa abs, only a floor).
  error < −4260 means **MAP more than 8520 counts = 32.1 kPa above target**. Sets Reb.3 → fault
  slot 0x43, counter 0x01BF (threshold 0xDD41 = 250). Fuel cut when error < [0xC4F0] −4260 and
  0x01BF > 250 (Reb.6 → Rae.0 → Re5.2), released at error > −4260 + [0xC4EE] 819. FACT
  (trace-4 §1, bytes). Check against the runs: with the sustained target 47744 the flag needs
  0x02F0 > 47744 + 8520 = 56264; trace-4's g1-chk runs had no cut at 230 Hz (0x02F0 56162) and a
  cut at 236 Hz (57987, 223 kPa). FACT (arithmetic on run values). So the overboost limit is
  ≈ 184.7 + 32.1 ≈ **217 kPa abs** once the target has settled, higher in the first seconds.
- Load limit 0xD302 (load 0x031C, MAF-derived) vs RPM: 49152 (1.50) ≤ 1000 rpm, 57344 (1.75)
  1500-5000 rpm, 57016 at 5700, 54067 (1.65) from 7000 rpm (`00 E0`, `B8 DE`, `33 D3`). Load at or
  above it past a 100 ms deadline (0xDE12 = 100) counts 0x0186 to 5 (0xD049) → R92.7 → boost
  duty 0 (wastegate open) and fault slot 0x0A. FACT (trace-5 §3, bytes). Plant check: MAF-derived
  load at the WOT targets (185 kPa sustained, up to 201 kPa early) stays under 57344 (the load
  scale is not traced: §9); the bench run with HSI2 driven reached
  53451 (trace-5 §3). A plant with too much VE or charge density trips this and loses boost
  control.
- WOT flag R24.0: TP 0x0090 > [0xD880] 40000 (+320 hysteresis). FACT.

**What the plant must reproduce (summary).** HSI2 from p_im through the inverse of 0xD2D2, wave
running from reset; BP latch = baro after 5 s key-on; HSO 6 duty averaged over ≥ one 25 ms PWM
period; boost rising with duty; ~target at the base-duty cell; wastegate shut at 51 % until
~43 kPa under target; overboost cut reachable (+32 kPa over target, > 2750 rpm, for > 250
counts); MAF load at target under 0xD302.

### 2.2 T4J1 (CZAW0-e708e5b1)

- No MAP input and no boost actuator were found; HSI2 is a frequency **BP** sensor (KOEO code 126,
  window 1200-1861 ticks; BP byte 0x07E3 from 0x0344 at 0x80EE). FACT (profile-trace.md §3, §10).
  The blower reaches the ROM only through **MAF** (air above load 1.0), **ACT** (charge heating
  and intercooler), and the engine's torque/RPM. Aspiration in the profile trace is "not
  settled"; the engine file says supercharged, INFERENCE (profile-trace.md §10, §14).
- One ROM threshold sits above load 1.0: LSO 4 switches on above air word 0x037C = [0xE71A] 9227
  (load ≈ 1.29) or TP ≥ [0xE71C] (profile-trace.md §10). FACT (bytes); what LSO 4 drives is the
  T4J1 ROM notes' question. The plant must reach load > 1.29 at WOT for it to act.
- Anything else the T4J1 ROM decides about the blower is the `t4j1-rom.md` notes' job.

---

## 3. Topologies and states

### 3.1 Turbo (ANTI)

```
ambient -> air filter (Δp) -> [MAF] -> compressor (ω_tc) -> V_c: pipes + intercooler (p_c)
   -> intercooler Δp, ε -> throttle (+ ISC bypass) -> V_im (p_im) [MAP on HSI2] -> cylinders
   -> V_em (p_em, T_em) -> turbine (ω_tc) || wastegate (x_wg) -> exhaust system Δp -> ambient
   compressor recirculation / blow-off valve: V_c -> compressor inlet (or atmosphere): slot
```

| State | Unit | Dynamics | Note |
|---|---|---|---|
| p_af | Pa | volume V_af (filter box outlet and duct to the compressor) | the MAF sits here; its flow in is the filter flow |
| p_c | Pa | isothermal volume V_c at T_c | compressor outlet hose and intercooler inlet tank |
| p_ic | Pa | isothermal volume V_ic at T_ic | intercooler core outlet and pipe to the throttle |
| p_im | Pa | isothermal volume V_im at T_im | = today's manifold |
| p_em | Pa | isothermal volume V_em at T_em | turbine inlet |
| p_t | Pa | isothermal volume V_t at T_t | turbine outlet / downpipe, before the exhaust-system restriction |
| ω_tc | rad/s | torque balance (§5.7) | torque form: finite at ω = 0 |
| p_act | Pa | pneumatic chamber (§5.8.4) | wastegate actuator |
| x_wg | 0..1 | first-order (or T09's double pole + zero) | wastegate opening |
| T_ic,wall | K | optional slow lag (10-60 s) | intercooler heat soak |

**Every restriction sits between two volumes** (filter, compressor, intercooler core, throttle,
cylinders, turbine, wastegate, exhaust system). The prototype first evaluated the filter drop and
the turbine back-pressure from the previous step's flow; at 1 ms that loop 2-cycled (compressor
flow alternating 0 and 0.65 kg/s) and settled on a wrong state (§8). With each drop between
states nothing depends on the previous step's flow. FACT (prototype run).

Algebraic: compressor flow and outlet temperature, intercooler outlet temperature, all orifice
and restriction flows, cylinder flow, T_em.

### 3.2 Roots (T4J1, Thunderbird SC)

```
ambient -> air filter -> [MAF] -> throttle (+ ISC) -> V_bi: blower inlet (p_bi)
   -> Roots blower (n_b = ratio · n_e) -> V_im: blower outlet + intercooler + manifold (p_im)
   -> cylinders;   bypass valve: V_im -> V_bi, opened by manifold vacuum
   exhaust: p_em = baro + Δp_es(ṁ) (algebraic)
```

Throttle before the blower and a vacuum-opened bypass from blower outlet to blower inlet: the
usual M90 installation (RS: "A Bypass Valve is included with every supercharger"); the T-Bird
layout itself is a hardware slot (INFERENCE until the hardware notes confirm it).

| State | Unit | Dynamics |
|---|---|---|
| p_af | Pa | volume V_af between filter and throttle (MAF here) |
| p_bi | Pa | volume V_bi (small, ~1-2 L) between throttle and blower |
| p_im | Pa | volume V_im (blower outlet, intercooler, manifold) |
| x_bp | 0..1 | bypass valve opening, first-order lag on a vacuum schedule |

No shaft state: blower speed is tied to the crank by the belt.

---

## 4. Station names

a ambient, af after air filter (compressor inlet, 01), c compressor outlet (02), ic intercooler
outlet, im intake manifold, em exhaust manifold / turbine inlet (03), t turbine outlet (04),
bi blower inlet. As E02 §2.1.2. γ = 1.4, R = 287 J/kg/K, cp = 1005 J/kg/K (air); exhaust
γ_e ≈ 1.33, cp,e ≈ 1150 J/kg/K, R_e ≈ 289 J/kg/K. INFERENCE (recall; standard values).

---

## 5. Component equations

### 5.1 Control volumes

Isothermal (E02 §8, E07 eq. before (1), S24 eq. 9-10): dp/dt = R·T/V · (Σṁ_in − Σṁ_out). FACT
(sources). E07 eq. (1) and E02 §8 give the adiabatic two-state form (p and T); the isothermal one
"violates the energy equation but it gives good agreement with measured pressures and it is simple
to implement" (E07 §2.1). Use isothermal with T taken from the upstream algebraic temperature
(T_ic for V_c, T_im for V_im, T_em for V_em). FACT (source quote), choice INFERENCE.

### 5.2 Incompressible restrictions (air filter, intercooler drop, exhaust system)

E07 eq. (2), S24 eq. (1): ṁ = sqrt(p_us·(p_us − p_ds) / (C·T_us)) for Δp ≥ Δp_lin, and
ṁ = sqrt(p_us / (C·T_us)) · (p_us − p_ds)/sqrt(Δp_lin) below it (linear, Lipschitz at Δp = 0).
FACT (sources). S24: "it is assumed p_li ≥ 1000 Pa". Inverted for the algebraic drop used here:
Δp = C·T_us·ṁ²/p_us (E02 eq. 1-3; E02 adds a linear term H1·T·ṁ/p for the intercooler).

Typical at full flow: air filter up to "as high as 5 %" of ambient (E02 §3.1); E02's intercooler
up to about 8-10 kPa and exhaust system up to about 40 kPa on their scaled plots (E02 Fig. 3;
scaled data, so magnitudes are INFERENCE). For a stock 2.0 at ~0.12 kg/s: filter 2-4 kPa,
intercooler 5-15 kPa, exhaust after the turbine 10-25 kPa. INFERENCE.

### 5.3 Throttle, idle valve, wastegate, recirculation valve, bypass valve (compressible)

E02 eq. (7), E07 eq. (3), S24 eq. (11)-(14):
ṁ = p_us / sqrt(R·T_us) · A_eff(u) · Ψ(Π), Π = max(p_ds/p_us, (2/(γ+1))^(γ/(γ−1))),
Ψ₀(Π) = sqrt(2γ/(γ−1) · (Π^(2/γ) − Π^((γ+1)/γ))). FACT.
**Linear region near Π = 1** (S24 eq. 14): Ψ = Ψ₀(Π_li)·(1 − Π)/(1 − Π_li) for Π > Π_li. FACT.
E07 §2.2.2: the function "should also be extended so that it fulfills the Lipschitz condition at
p_ds/p_us = 1 to avoid numerical problems for large control valve openings and for low flows".
FACT. Reverse flow (p_ds > p_us) by symmetry with the roles swapped (needed for the throttle on a
tip-out at boost and for the Roots bypass). INFERENCE.

A_eff(α): E02 uses Q1·(1 − cos(a2α² + a1α + a0)) + Q0; S24 uses A0 + A1α + A2α². FACT. Plant:
the plate-area form engine-physics.md §4.2 already chose, or the ROM-agnostic hardware curve.

### 5.4 Cylinder flow and charge

E07 §2.3: ṁ_ac = η_vol(p_im, N, p_em)·V_d·N·p_im / (2·R·T_im). FACT. Pressure-ratio term as
engine-physics.md §4.2: η_v = η_v0(n)·(r_c − (p_em/p_im)^(1/γ))/(r_c − 1) (INFERENCE, recall, as
the plan says). For a turbo, p_em/p_im at WOT is 0.9-1.4: VE falls a few per cent, and the
residual fraction rises; for a Roots engine at boost p_em/p_im < 1 and VE rises slightly.
INFERENCE.

### 5.5 Exhaust manifold temperature and pressure

E02 §5.1 and E07 §2.3.1: at stoichiometry "the temperature out of the engine can be modeled as a
function of air mass flow T_em = f(ṁ)". FACT. Plant until EP4: T_em = T_e0 + (T_e1 − T_e0)·(1 −
exp(−ṁ_ac/ṁ_T)) + k_ret·max(0, MBT − adv) + k_λ·(λ − 1)·[λ < 1], with T_e0 ≈ 650 K at idle,
T_e1 ≈ 1150-1250 K at full flow, k_ret ≈ 10-15 K/deg, k_λ ≈ 400-600 K per unit λ (rich cools).
INFERENCE (values). EP4's per-event T_EVO and blowdown temperature replace it.
Turbine outlet pressure: p_t = p_a + Δp_es(ṁ_t + ṁ_wg) (§5.2). ṁ into V_em = ṁ_ac + ṁ_fuel.

### 5.6 Intercooler

E02 eq. (4): T_ic = T_c − ε·(T_c − T_cool). FACT. ε: E02 found an NTU model off by up to 8 K and
a regression ε = a0 + a1(T_c + T_cool)/2 + a2·ṁ + a3·ṁ/ṁ_cool within 1 K, with ε falling at high
flow ("a knee around 120 g/s", E02 §4.2.3). FACT. Plant: ε(ṁ, v_road) = ε0 − ε1·ṁ/ṁ_ref, with ε
raised by road speed (cooling air) and floored at idle; ε 0.6-0.85 for a front air-to-air cooler.
INFERENCE. T_cool = ambient. Optional wall state T_w: dT_w/dt = (h_air·(T_c − T_w) −
h_cool·(T_w − T_amb))/C_ic gives heat soak at a standstill (INFERENCE).

### 5.7 Turbocharger shaft

E07 eq. (6): dω/dt = (1/J)·(P_t/ω − P_c/ω − M_fric(ω)). E02 eq. (15): P_t − P_c = J·ω·dω/dt;
friction "usually included in η_t", and "by including a friction term some simulation
difficulties are avoided". S24 eq. (20)-(21): M_fric = c_tc·ω, c_tc = 1e-6 N·m/(rad/s). FACT.
**Plant form: torques, not powers.** J·dω/dt = τ_t − τ_c − c_tc·ω, integrated explicitly
(the shaft is the slow mode, τ 40-200 ms). Both torques are finite at ω = 0:
- Turbine: take E07 eq. (23) with c_t = 1/BSR_max², a parabola through the origin; since
  BSR = ω·r_t/c_s, P_t/ω = ṁ_t·Δh_s·η_t,max·(r_t/c_s)·(2·BSR_max − BSR)/BSR_max², with
  Δh_s = cp,e·T_em·(1 − Π_t^((γ_e−1)/γ_e)) and c_s = sqrt(2·Δh_s). At ω = 0 this is the stall
  torque ṁ_t·c_s·r_t·η_t,max/BSR_max. INFERENCE (algebra on E07's form).
- Compressor: P_c/ω with ω ≥ ω_min, zero when Π ≤ 1 or the tip speed is under 1 m/s (it then
  acts only as the restriction of §5.8). INFERENCE.
- **Do not integrate the shaft energy E = ½Jω² with dE/dt = P_t − P_c**: it has a fixed point at
  E = 0 (zero power at zero speed), so a stopped turbo never starts. The prototype's first version
  did exactly that and stayed at 0 rpm through a WOT tip-in. FACT (prototype run).
J for a T25-class rotor: 1e-5 to 5e-5 kg·m² (no source found; the hardware notes may bound it
from wheel sizes; INFERENCE, UNKNOWN as a number). The prototype used 2.5e-5 and spooled from
50 to 150 krpm in about 2 s at 4000 rpm WOT (§8).
Powers (E02 eq. 17-18, E07 eq. 13-14):
P_c = ṁ_c·cp·T_af·(Π_c^((γ−1)/γ) − 1)/η_c, T_c = T_af·(1 + (Π_c^((γ−1)/γ) − 1)/η_c);
P_t = ṁ_t·cp,e·T_em·η_t·(1 − (p_t/p_em)^((γ_e−1)/γ_e)). FACT.

### 5.8 Compressor flow and efficiency

**Flow (E07 §3.1.1, eq. 15):** Ψ = cp·T01·(Π^((γ−1)/γ) − 1) / (½·U²), U = ω·D/2 (tip speed),
Φ = a1·sqrt(1 − (Ψ/a2)²), W = Φ·ρ01·N·D³. "if Ψ gets bigger than a2 then the solution becomes
imaginary. This must be handled in simulation by monitoring the solution and limiting it to real
values." FACT. Corrected quantities (E07 eq. 12): W_corr = W·sqrt(T01/T_ref)/(p01/p_ref),
N_corr = N/sqrt(T01/T_ref). FACT.

Plant extensions (INFERENCE, each for a stated reason):
1. **Surge side (Ψ ≥ a2·s, s ≈ 0.95):** replace the ellipse by its tangent line so dΦ/dΨ is
   finite, and hold Φ = 0 beyond the line's root (no reverse flow; no surge cycle). Reason: the
   ellipse slope is infinite at Ψ = a2, which is the stiff direction for V_c.
2. **Below Π = 1 (Ψ < 0):** add a restriction path ṁ_r = (p01 − p_c) term (§5.2, Δp_lin ~ 1 kPa)
   for p_c < p01, so the engine can draw air through a stopped or slow compressor. Reason: W =
   Φ·ρ·N·D³ is zero at N = 0, so with the ellipse alone a stopped turbo passes no air and the
   engine could not crank or idle (prototype §8 shows the path working from ω = 0).
3. **Choke:** Φ ≤ a1 is the ellipse's own top. A steeper corrected-speed choke line, if the T25
   map shows one, can be a clamp W_corr ≤ W_choke(N_corr). Optional.

**Pressure-ratio causality.** E02 §6.4.3 found the compressor flow model (Π → ṁ) far more
sensitive to input errors than the pressure model (ṁ → Π), and E02 §9: "A compressor model with
pressure ratio as output seems better than one with air flow as output due to sensitivity.
However, a tractable local inverse may be found." FACT. E07 §3.2 gives the Greitzer form with Π as
output and ṁ_c as an extra state (eq. 21, dW_c/dt = πD²/(4L)·(p̂_c − p_c)) and warns it makes "the
total model ... stiff since the additional state (21) contributes with a fast mode". FACT. For a
1 ms plant the flow-out form with the bounded-slope surge side and a linearised-implicit pressure
update (§7) is the cheaper path; the Greitzer state is not needed unless surge itself is modelled.
INFERENCE.

**Efficiency (E07 §3.2.2):** η_c(Φ, N_corr) = η_max − χᵀ·Q·χ, χ = (Φ − Φ_max, N_corr − N_max),
Q symmetric positive definite; or a product form with η_c,N(N_corr) = 1 − c_N·(N_corr − N_max)².
"efficiency approaches zero when the speed and flow is decreased" (E07 Fig. 11). FACT. Plant:
clamp η_c ∈ [0.3, η_max] so T_c and P_c stay bounded at low speed (INFERENCE). Typical small
automotive compressor η_max 0.70-0.78 (INFERENCE).

#### 5.8.4 Wastegate (flow, actuator, solenoid)

- **Flow:** compressible restriction (§5.3) from p_em to p_t, A_eff = x_wg·A_wg,max (E02 §7.3:
  "Wastegate flow was modeled using the standard model for a restriction, Eq. (7), with variable
  area"; S24 eq. 16: A_eff = C_D·πD_v²/4·f(u)). FACT.
- **Position (T09 eq. 1):** x̄_wg = k(N)·(p_wg − p0(N)): a force balance of actuator pressure on
  the membrane against a linear spring, "allowing k and p0 to vary with engine speed only" absorbs
  the gas forces on the valve. FACT. Plant: x_wg = clamp((p_act − p_a − p_crack)/(p_full −
  p_crack), 0, 1), with p_crack = spring preload / membrane area (gauge pressure where the valve
  starts to open) and p_full the gauge pressure at full stroke; optional exhaust-side term
  − k_e·(p_em − p_t) on p_crack (the gas pushing the poppet open). INFERENCE (from T09's physics).
- **Actuator pressure from the PWM bleed solenoid.** T09 eq. (4): p_wg = a·u² + b·u + c between
  u_min and u_max, saturating at the two feed pressures (p_ac before and p_bc after the
  compressor), "A linear interpolation between the two feeding pressures with the duty cycle as
  argument has proved to be insufficient". Their fit: u_min = 12.5 %, u_max = 94.5 %. FACT. A
  physical two-orifice bleed (feed restrictor A_in from boost, bleed A_out·d to the compressor
  inlet or atmosphere, incompressible) gives at steady state
  (p_act − p_a)/(p_c − p_a) = 1 / (1 + (d·A_out/A_in)²), a falling quadratic-like curve with the
  same shape. INFERENCE (algebra). Plant: g(d) = 1 for d ≤ u_min, 1/(1 + (k_b·(d − u_min))²) above,
  with k_b fitted (§ anchor below). More duty → lower p_act → wastegate shut → more boost: the
  ROM's sign (§2.1). Whether HSO high energises the solenoid is the hardware slot
  `wg_solenoid_active_high` (INFERENCE: yes, low-side driver).
- **Dynamics:** pneumatic chamber: dp_act/dt = (p_act,ss(d, p_c) − p_act)/τ_act, τ_act 0.05-0.2 s
  (INFERENCE). T09 §2.6: position overshoot needs H(s) = (βTs + 1)/(Ts + 1)², β > 1, "the position
  dynamics is dependent on both the pressure and the pressure derivative"; and the boost overshoot
  after a duty step comes through the actuator being fed from p_c (FACT). Plant: first-order x_wg
  lag τ_x ≈ 30-80 ms, optionally T09's zero.
- **How the duty reaches it (measured, §8).** Two consistent choices:
  (a) the HSO 6 duty over whole 25 ms PWM periods, into the static curve g(d) with the τ_act lag.
  The plant already measures an HSO-driven ISC this way: `p.hso_edges[ch].rate(now,
  ISC_HSO_WINDOW)` (engine.rs, the `Pin::Hso` arm of the ISC duty; window 50 ms = two 40 Hz
  periods), because `HsoPinRecord::high_states` is credited only at a pulse's end and a per-step
  delta is lumpy. Use the same call for the wastegate pin; or (b) the per-step pin share (0..1 over each 1 ms step) into a
  flow-based chamber: dp_act/dt = R·T/V_act·(A_in·q(p_c − p_act) − pin·A_out·q(p_act − p_bleed)),
  q the incompressible orifice of §5.2, whose period average is exactly the two-orifice curve.
  **Not** the static curve on the per-step pin share: g is not linear in d, so averaging g(pin)
  gives the wrong pressure (7-12 kPa low at 45-51 % in the prototype). FACT (prototype). The 40 Hz
  ripple on p_im was under 0.01 kPa with τ_act ≈ 0.1 s and the shaft inertia. FACT (prototype).
- **Fit anchor (ANTI).** Two points per RPM column on the steady boost-against-duty curve at WOT:
  (1) duty = 0xC64E row-9 cell / 128 (42-55 %) gives the sustained target (0xC5E0 at multiplier
  1.0, ≈ 185 kPa abs at 4500 rpm); (2) duty = 0xC71F cell / 128 (43-55 %) gives the early target
  (0xC5E0 × 0xC6BC/64, up to ≈ 201 kPa). Choose p_crack, p_full and k_b (or the two orifice areas)
  to meet both, with the wastegate still shut at 51 % until 43 kPa below target. **Integral band:**
  the target must be reachable with duty in [base − 20 %, base + 30 %] at WOT (the I limits) and at
  exactly the base duty plus the small P term at part throttle (no integral there), or the loop
  saturates. Fail-safe: duty 0 → g = 1 → boost = spring pressure p_crack (gauge), the "wastegate
  spring" boost. INFERENCE (fit rule).
- **Recirculation / blow-off valve** (hardware slot `bov`): orifice V_c → compressor inlet
  (recirculating: the MAF then reads ṁ_c − ṁ_bov net) or → atmosphere (vented: the MAF has already
  counted that air, so the engine runs rich on a tip-out). Opened by manifold vacuum against a
  spring like the bypass in §5.10. Without one, a fast tip-out at boost drives the compressor onto
  the surge side (plant: Φ → 0, p_c held up, slow decay). INFERENCE.

### 5.9 Turbine flow and efficiency

**Flow:** E07 eq. (26): W_t,corr = c0·sqrt(1 − Π_t^k), Π_t = p_t/p_em, "k ... found to lie around
k = 2"; "a good agreement with k = 2.27" (Fig. 14); E02 eq. (13): k = 1 version, "extrapolates the
flow to 0 at Π_t = 1"; the standard restriction "reaches choking conditions too early". FACT.
Plant: W_t = c0·sqrt(1 − Π_t^k)·p_em/sqrt(T_em) with a linear region near Π_t = 1 (as §5.3) and
Π_t ≤ 1 (no reverse flow). c0 from the T25 turbine map's corrected flow at its highest expansion
ratio (hardware slot).
**Efficiency:** E07 eq. (23): η_t = η_t,max·(1 − c_t·(BSR − BSR_max)²),
BSR = ω·r_t / sqrt(2·cp,e·T_em·(1 − Π_t^((γ_e−1)/γ_e))). "in most cases the manufacturer data for
turbine efficiency includes the mechanical efficiency"; "sometimes also a pulse compensation
factor must be added". FACT. Plant: clamp η_t ∈ [0, η_t,max]; BSR_max ≈ 0.6-0.7, η_t,max 0.55-0.7
(incl. mechanical) for a small turbine. INFERENCE (recall).

### 5.10 Roots supercharger (T4J1)

Derived here (INFERENCE, derivation) from the isochoric premise: a Roots blower has no internal
compression; the carried pocket is "compressed" when it opens to the outlet, against "full
counter-pressure" (ACO, WRB: FACT, source).

- **Flow:** ṁ_b = ρ_bi·V_disp·n_b·η_vol, n_b = R_pulley·n_e/60 rev/s, V_disp = 1.475 L/rev for an
  M90 (RS: FACT, source). Leakage back through tip and end clearances as an equivalent nozzle
  (the Cole & D'ath idea, not fetched): ṁ_leak = C_L·sqrt(2·ρ_im·(p_im − p_bi)) for p_im > p_bi,
  so η_vol = 1 − ṁ_leak/(ρ_bi·V_disp·n_b) falls with pressure ratio and rises with blower speed.
  η_vol ≈ 0.85-0.95 at mid speed and PR 1.5 (INFERENCE). Positive displacement: dṁ_b/dp_im is only
  the leakage slope, so the blower adds no stiffness.
- **Ideal (no-leak) isochoric work per kg:** w = (p_out − p_in)/ρ_in = R·T_in·(Π − 1). Isentropic
  reference: w_s = cp·T_in·(Π^((γ−1)/γ) − 1). So the ideal Roots efficiency is
  **η_iso,ideal(Π) = (γ/(γ−1))·(Π^((γ−1)/γ) − 1)/(Π − 1)**: 0.94 at Π 1.2, 0.86 at 1.5, 0.77 at
  2.0 (FACT: arithmetic; INFERENCE: model). This falls with pressure ratio as WRB says.
- **Real adiabatic efficiency:** η_ad = η_iso,ideal(Π)·η_x(n_b, Π), η_x ≈ 0.65-0.8 for leakage
  re-heating and friction. Check (ACO example): 35 °C in, 0.7 bar(g) (Π ≈ 1.69): ideal isochoric
  outlet 96 °C, isentropic 85 °C; ACO's measured 125 °C means η_ad ≈ 0.55, η_x ≈ 0.68 (FACT:
  arithmetic on ACO's numbers). WRB "approximately 70%" at PR 2 sits above this industrial blower
  (INFERENCE: automotive rotors are twisted and tighter).
- **Outlet temperature and power:** T_b = T_bi·(1 + (Π^((γ−1)/γ) − 1)/η_ad);
  P_b = ṁ_b·cp·(T_b − T_bi) + ṁ_leak·cp·(T_b − T_bi) (leaked air is re-compressed);
  crank torque M_b = P_b/(η_belt·ω_e), η_belt ≈ 0.95. INFERENCE. Rotor inertia reflected to the
  crank J_b·R_pulley²: patent US 10208656 (fetched as a search snippet only) gives prior-art
  supercharger rotor inertias of "about 4×10−4 to about 5×10−3 kg•m2"; with R ≈ 2.5-3 that adds
  0.003-0.05 kg·m² to the engine's 0.15-0.25. INFERENCE.
- **Bypass valve:** orifice V_im → V_bi (§5.3, reverse flow allowed), opening x_bp from manifold
  vacuum: x_bp = clamp((p_close − p_im)/(p_close − p_open), 0, 1), lag 30-100 ms; fully open at
  high vacuum (part load, the blower recirculates and Π ≈ 1), shut near atmospheric. p_open,
  p_close are the hardware slot (a forum says the T-Bird bypass does not shut until vacuum is near
  ambient; not a citable source). Part-load "bypass open, Π ≈ 1" holds only roughly: in the
  prototype the open bypass still left Π ≈ 1.25 at closed throttle (§8), set by the bypass area.
  INFERENCE.
- **Charge path:** T_im = T_ic from §5.6 applied to T_b. By the §3.1 rule the intercooler core is
  a restriction between a blower-outlet volume V_b and V_im (one more state), not an algebraic
  drop; the prototype merged V_b into V_im with no drop. The bypass returns hot air (T_b) to
  V_bi, so V_bi needs a mixed inlet temperature (adiabatic volume, E07 eq. 1, or a mixing rule);
  the prototype took ambient and under-states T_b at part load. INFERENCE.

### 5.11 Sensors

| Sensor | Engine | Plant source | Note |
|---|---|---|---|
| MAP (freq.) | ANTI HSI2 | p_im → inverse 0xD2D2 (or hardware curve) → half period; retune, never restart | §2.1; also key-on BP |
| BP (freq.) | T4J1 HSI2 | baro (existing `[bench]` BP or EP1's BP-from-baro) | unchanged |
| MAF | both | the filter flow into V_af (meter between the filter and the compressor or throttle; position is a slot). It leads the compressor or throttle flow by V_af's filling; a recirculating BOV returns air downstream of the meter, a vented one does not | meter lag 15 ms as today; pulsation is EP3's |
| ACT | both | T_im (+ soak) with a thermistor lag 5-20 s (INFERENCE) | position is a slot: after the intercooler gives charge temperature; in the inlet tract gives ambient |
| TP | both | unchanged | ANTI's boost tables use TP above closed |
| Engine air charge | both | ṁ_ac from §5.4 at p_im, T_im | λ, torque, EGO as today |

---

## 6. Parameters and slots

Slots the hardware notes must fill (generic range here, INFERENCE unless a source is named):

| Slot | ANTI (T25) | T4J1 (M90) | Generic range |
|---|---|---|---|
| Compressor map: D, a1, a2, η_max, Φ_max, N_max, Q (or the map to fit them) | needed | - | D 0.045-0.06 m; Π to 2.2 |
| Turbine: c0, k, η_t,max, BSR_max, r_t | needed | - | k ≈ 2-2.3 (E07) |
| Rotor inertia J | needed | - | 1e-5 to 5e-5 kg·m² |
| Wastegate: A_wg,max, p_crack, p_full, actuator volume τ_act | needed | - | p_crack 35-70 kPa gauge |
| Solenoid: active level, u_min, k_b (or two orifice areas) | needed | - | T09: u_min 12.5 %, u_max 94.5 % |
| Blow-off / recirculation valve: fitted, vented or recirculating, opening | needed | - | |
| Intercooler: ε0, ε1, Δp coefficient, volume | needed | needed | ε 0.6-0.85; Δp 5-15 kPa |
| Volumes V_c (pipes + intercooler), V_im, V_em, V_bi | needed | needed | V_c 2-6 L, V_im 1.5-4 L, V_em 0.5-1.5 L, V_bi 0.5-2 L |
| Air filter and exhaust-system C | needed | needed | filter ≤ 5 % (E02) |
| MAF position (before compressor or before throttle) | needed | needed | |
| ACT position | needed | needed | |
| MAP sensor part / transfer | ROM curve default | - | |
| Blower: V_disp, pulley ratio, C_L, η_x, bypass p_open/p_close | - | needed | V_disp 1.475 L (RS); ratio 2.2-3 |
| Belt efficiency | - | needed | 0.93-0.97 |

Engine-side values (VE, friction, inertia) stay in the engine files; turbo/blower values go in a
new `[plant.boost]` hardware section beside `[plant]`, every field labelled as the definition
files already are (INFERENCE: format choice).

---

## 7. Numerics at 1 ms

**Result first (FACT, prototype §8):** with the volumes of §3, explicit Euler at 1 ms is
unstable at idle and at WOT (the fastest pressure mode needs dt < 0.22 ms at idle, < 0.29 ms at
WOT), and widening the throttle's linear region does not rescue it (Π_li 0.90 still 40 kPa off
with a 19 kPa limit cycle). Two schemes pass (turbo, max error against a 20 µs reference over a
tip-in, 7 s of WOT and a tip-out):

| Scheme | flow passes per ms | p_im | p_c | p_em |
|---|---|---|---|---|
| linearised implicit, 1 ms | 7 | 1.22 kPa | 3.38 | 8.36 |
| explicit, 0.5 ms sub-steps | 2 | 6.71 | 6.95 | 3.85 |
| explicit, 0.2 ms sub-steps | 5 | 2.51 | 2.09 | 1.14 |
| explicit, 0.1 ms sub-steps | 10 | 1.25 | 0.51 | 0.45 |

The implicit update holds steady states to 0.2 kPa and is first-order damped in fast
transients (its larger p_em error is in the tip-in/out steps). Explicit sub-steps are as cheap
and more accurate on p_c and p_em, but only while the sub-step stays under the stability bound,
which depends on the fitted volumes and restriction slopes (0.22 ms at idle here: 0.2 ms is at
the edge). **Recommendation:** the linearised-implicit update (stable for any fitted hardware),
with explicit 0.1 ms sub-steps as the cross-check in tests. INFERENCE (choice), FACT (numbers,
`tools/proto-output.txt`, `tools/proto-substep-output.txt`).

Time constants as estimated before the prototype (**superseded** by the measured eigenvalues in
§8: the small air-side volumes, not V_em, set the fastest mode):
- Volume τ = V / (R·T·∂ṁ_out/∂p). WOT throttle near Π = 1: ṁ ≈ C·sqrt(Δp), slope ṁ/(2Δp). With
  0.1 kg/s and a 1 kPa throttle drop the slope is 5e-5 kg/s/Pa, so τ(V_im 2 L, 320 K) ≈ 0.4 ms
  and τ(V_c 3 L) ≈ 0.7 ms: explicit Euler at 1 ms is unstable (needs dt < 2τ, and the two volumes
  couple through the throttle so the mode is faster still). The linear region (S24 eq. 14) bounds
  the slope at ṁ(Π_li)/(Δp at Π_li): with Π_li = 0.95 at 200 kPa, Δp_li = 10 kPa and the slope
  ≈ 1e-5, τ ≈ 2-3 ms, which is still close to the 2 ms limit and distorts the real WOT drop.
- V_em (≈ 1 L at 1100 K): slope of turbine + wastegate flow ≈ 1e-6 kg/s/Pa, τ ≈ 3-5 ms. Explicit
  Euler is stable but under-damped near the limit; it gets worse as the wastegate opens.
- Shaft: τ ≈ J·ω² / P ≈ 0.2-1 s. Explicit is fine.
- Actuator lags: exact discretisation k = 1 − exp(−dt/τ). Always stable.

Scheme proposed (INFERENCE; the prototype tests it):
1. Algebraic pass: temperatures, efficiencies, all flows at the current pressures.
2. **Linearised-implicit (Rosenbrock-1, linearly implicit Euler) pressure update** for the vector
   p = (p_af, p_c, p_ic, p_im, p_em, p_t) (turbo) or (p_af, p_bi, p_im) (Roots):
   p⁺ = p + (I − dt·J)⁻¹·dt·f(p), with J from one forward difference per pressure (h = 1e-6·p,
   at least 1 Pa; 6 or 3 extra flow passes) and a fixed-size Gaussian elimination with partial
   pivoting. Fixed work per step, no iteration to tolerance, deterministic. J is nearly banded
   but not tridiagonal (T_c depends on p_af and p_c and feeds the intercooler and throttle
   flows), so use the dense 6×6 elimination. Clamp each pressure ≥ 5 kPa after the update.
3. Shaft (torque form) explicit; actuator lags exact-exponential (or the flow-based chamber
   explicit: its τ is ~0.1 s).
4. Linear regions: Π_li ≈ 0.99 on orifices (S24 eq. 14), Δp_lin ≈ 1 kPa on incompressible
   restrictions (E07 eq. 2, S24 "p_li ≥ 1000 Pa"), Π_t ≥ 0.98 linear on the turbine. With the
   implicit update they only need to keep J finite; they no longer have to slow the dynamics.
5. Rejected: algebraic p_em by bisection (works for one volume, but the prototype showed the
   whole chain p_af…p_t is stiff, not just V_em). Explicit sub-stepping is the alternative above,
   not rejected; its stability bound must then be checked for each fitted hardware set.

Determinism: the same libm calls as today (`powf`, `sqrt`, `exp`); no adaptive steps, no
tolerance loops, so the same inputs give the same bits on one machine (engine-physics.md §4.6
rule). Cost: 7 flow passes per step (turbo; 4 for Roots), each one compressor, one turbine, about
six orifices or restrictions and a few `powf`/`sqrt`, plus a 6×6 elimination: roughly 1-2k flops,
well under 5 µs per 1 ms step in Rust. INFERENCE (count, not measured in Rust).

---

## 8. Prototype results

`tools/model_proto.py` (python3 -I, no libraries), full output in `tools/proto-output.txt`. The
parameters are generic guesses (INFERENCE), not a fitted T25 or M90: the numbers below show
numerical behaviour and plausibility, not ANTI's or the T-Bird's real boost.

**Turbo, 2.0 l, rpm held at 4000, throttle 0.10 → 1.0 at 1 s → 0.10 at 8 s, ANTI-like PI
(§2.1 gains, base 45 %, target 201.5 kPa = ANTI's early WOT target, held constant here),
reference = explicit Euler at 20 µs:**

| t (s) | p_c | p_im | p_em (kPa) | krpm | x_wg | duty | ṁ_c (g/s) | T_c / T_ic (°C) |
|---|---|---|---|---|---|---|---|---|
| 0.5 | 101.0 | 32.5 | 103.9 | 13 | 0 | 0.51 | 17.8 | 25 / 25 |
| 1.2 | 100.5 | 95.7 | 132.5 | 51 | 0 | 0.51 | 63.9 | 25 / 25 |
| 2.0 | 154.6 | 146.5 | 166.3 | 117 | 0 | 0.51 | 95.1 | 82 / 45 |
| 3.0 | 198.1 | 187.9 | 194.5 | 148 | 0 | 0.56 | 114.2 | 116 / 61 |
| 7.9 | 213.9 | 203.1 | 204.1 | 157 | 0.01 | 0.55 | 119.9 | 128 / 66 |
| 8.1 | 237.0 | 82.8 | 116.5 | 146 | 0.21 | 0.51 | 28.6 | 181 / 64 |
| 9.5 | 117.3 | 37.1 | 104.6 | 59 | 0 | 0.51 | 19.6 | 51 / 31 |

- Spool: the duty sits at the fixed 51 % until MAP is within 43 kPa of target (ROM rule), then
  the PI takes over; 90 % of target about 2 s after the tip-in. Throttle plus intercooler drop at
  steady WOT: 10.8 kPa.
- Tip-out with no recirculation valve: p_c jumps to 237 kPa, compressor flow collapses onto the
  surge-side line (Φ → 0), T_c 181 °C; p_c decays over ~1.5 s as the shaft slows. A BOV slot
  changes this (§5.8.4).
- Steady WOT p_im against fixed duty (static actuator curve): 0 % 151 kPa (spring boost,
  x_wg 0.20), 30 % 163, 45 % 184, ≥ 55 % 204 kPa (wastegate shut, turbine-limited). This curve is
  what the §5.8.4 fit anchor sets against the ROM's base-duty cells.
- Fixed 51 %: 146 / 195 / 196 kPa at 1 / 3 / 7 s after the tip-in.
- Integrators at 1 ms against the 20 µs reference:

| Scheme | max \|Δp_im\| | steady WOT Δp_im | p-p ripple at steady WOT |
|---|---|---|---|
| explicit, Π_li 0.99 | 49.0 kPa | 49.0 | 19.9 kPa (limit cycle) |
| explicit, Π_li 0.95 | 49.0 | 49.0 | 19.3 |
| explicit, Π_li 0.90 | 39.5 | 39.5 | 19.1 |
| **linearised implicit, Π_li 0.99** | **1.22** | **0.18** | **0.39** |

  Same runs, other states (implicit): max |Δp_c| 3.38 kPa, |Δp_em| 8.36 kPa, both in the
  tip-in/out transients. Explicit sub-steps: §7 table.

- Eigenvalues of the pressure Jacobian (real parts, 1/s): idle 800 rpm −9141, −3666, −2354,
  −1267, −474, −5 (explicit needs dt < 0.22 ms); WOT 4000 −6979, −789, −605, −564, −264, −24
  (dt < 0.29 ms). The fast modes are the small volumes (V_af, V_c, V_ic) coupled through the
  linear regions of the filter and intercooler restrictions, not only V_em.
- Start from a stopped shaft (800 rpm, closed throttle): both schemes reach idle, p_im 32 kPa,
  compressor passing 3.6 g/s through its below-PR-1 restriction path; the shaft windmills to
  4.5-9 krpm. Without that path the engine could not breathe through a stopped compressor.
- First-version failures, kept as rules: (1) filter drop and turbine back-pressure from the
  previous step's flow → 2-cycle and a false WOT state of 68 kPa; (2) shaft energy state → turbo
  never starts.

**Roots, 3.8 l, M90 displacement, ratio 2.6 (guess), rpm 3000, throttle 0.03 → 1 at 1 s → 0.03
at 4 s, bypass p_open 50 / p_close 95 kPa:**

| t (s) | p_bi | p_im (kPa) | x_bp | MAF | blower | cyl (g/s) | T_b / T_im (°C) | P_b (kW) / crank Nm | η_ad | η_vol |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.9 | 11.8 | 14.7 | 1.00 | 8.0 | 22.9 | 8.0 | 54 / 38 | 0.8 / 2.6 | 0.67 | 0.87 |
| 1.1 | 98.1 | 145.2 | 0.17 | 145.8 | 174.4 | 129.0 | 82 / 52 | 12.5 / 42 | 0.62 | 0.79 |
| 2.0 | 97.8 | 177.8 | 0 | 153.4 | 153.4 | 153.4 | 122 / 66 | 21.3 / 71 | 0.57 | 0.70 |
| 4.1 | 21.2 | 41.1 | 0.51 | 8.0 | 31.8 | 30.4 | 136 / 60 | 5.3 / 18 | 0.56 | 0.67 |

- At part throttle the bypass is open and the blower recirculates (blower flow 23 g/s against
  8 g/s through the engine): Π ≈ 1.25 across it, 0.8 kW. INFERENCE check: the M90 still costs a
  little at idle.
- WOT sweep: 1500 rpm 147 kPa (PR 1.47), 6.2 kW, 42 N·m; 3000 rpm 178 kPa (1.82), 21 kW, 71 N·m;
  4400 rpm 192 kPa (2.06), 38.5 kW, 88 N·m; T_b 80-150 °C. The PR is above the "10 psi" RS gives
  for the M90: the guessed ratio 2.6 and leakage area are too high, which the hardware notes'
  pulley ratio fixes.
- The MAF leads the blower by the V_af and V_bi filling on a tip-in (146 g/s at 1.1 s against
  129 g/s into the cylinders), as today's NA plant does.
- Integrators at 1 ms: explicit 37.8 kPa max error on p_im (40.6 on p_bi); linearised implicit
  2.8 (7.9 on p_bi, both in the first steps of the tip-in or tip-out), steady state exact.
- The recirculated bypass air returns hot (T_b) to the blower inlet; the prototype takes the
  inlet at ambient, so it under-states T_b at part load with the bypass open. A Rust model should
  mix the bypass flow's temperature into V_bi (adiabatic volume or a mixing rule). INFERENCE.

**Actuator duty, 40 Hz** (§5.8.4): static curve on the averaged duty 184.3 kPa (45 %) /
195.6 (51 %), static curve on the per-step pin share 177.2 / 183.8 (wrong), flow-based chamber on
the pin share against the static two-orifice curve on the average: 199.7 vs 203.7 (45 %; the
second is at the wastegate-shut limit) and 203.7 vs 203.7 (51 %). FACT (prototype).

---

## 9. Open items

- Hardware slots in §6 (all of them): the sibling hardware notes. The ones that change the
  structure, not only numbers: MAF position (before the compressor or not), ACT position,
  recirculating or vented BOV, T-Bird throttle-before-blower layout and bypass schedule.
- The prototype's parameters are unfitted; the actuator fit (§5.8.4 anchor) needs the T25 maps
  and spring first. The Rust build should rerun the §8 integrator comparison on the fitted set.
- ANTI loop rate (passes per second) is not traced; the per-second I gain is INFERENCE from one
  run.
- ANTI's load scale (what 32768 of load 0x031C means in grams per cylinder, i.e. its MAF-to-load
  divisor) is not traced, so whether the plant's charge at the sustained target stays under the
  0xD302 limit (57344) cannot be checked on paper; the bench reached 53451 with HSI2 driven.
- ANTI ACT term 0xC51E and the target multipliers 0xC504/0xC512/0xC52A were not dumped here;
  they move the duty and target with ECT, ACT and BP.
- Whether starting the HSI2 wave at attach avoids the bench's short first period (trace-4 §10)
  needs a plant run (eec-bench was not run here by rule).
- T4J1: what LSO 4 drives (load > 1.29), and any other boost-related logic: `t4j1-rom` notes.
- MBT and knock above 1 bar MAP: today's formula is wrong above 1.0 (§1); EP4/EP5 replace it.
