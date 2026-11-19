# What a strategy assumes about its engine, and how a mismatch shows

Labels: **FACT** (with a source, a code or ROM address, or a calculation shown), **INFERENCE** (reasoning), **UNKNOWN**.

Line numbers in `emulator/src/engine.rs` are for main at 4845bc2. An EDIS build is rewriting the file in a worktree, so they will move.

ROM addresses are A9L CPU addresses. The ROM is `research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin`, with file offset = CPU − 0x2000. Values were read from those bytes in this session.

Scratch index of all 810 GUFB.xdf entries: `/private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/engine-physics/xdf_index.txt`.

---

## 0. Summary

1. **FACT: today's simulator takes several fitted parts from the A9L ROM itself.** For those parts a hardware mismatch cannot appear. The ROM-tied parts:
   - The MAF signal is produced by inverting the ROM's own MAF curve (`MAF_CURVE` l.74, used at l.961).
   - The ECT/ACT signals invert the ROM thermistor curve (`THERMISTOR` l.69, used at l.964).
   - Injector dead time is the ROM's offset table (`INJ_OFFSET` l.136, used at l.742).
   - Injector flow copies the ROM's two slopes and breakpoint (l.287-289, used at l.759).
   - The BP sensor runs at a fixed 159 Hz (l.619-620), whatever `baro_kpa` is set to.

   Config fields such as `displacement_l`, `ve`, `manifold_l`, `maf_kgh_per_unit`, `injector_*` (flow only, not dead time), `stoich`, `tp_closed`/`tp_wot` and `baro_kpa` can be edited. But there is no separate "fitted hardware" layer: the defaults are the strategy's own assumptions, and the MAF curve, thermistor curve, dead time and BP frequency cannot differ from the ROM's.
2. **On a MAF strategy, a displacement mismatch does not corrupt steady-state fuel.**
   - FACT: fuel = AM/(14.64·λ), with AM the measured mass flow (Sub21 at 4C68).
   - What it does corrupt is **Load** (air charge ÷ SARCHG) and **Perload**. Those choose the spark row, the open-loop λ row, the injector-timing row, the MAF-backflow row and the adaptive cell.
   - Cranking fuel (fixed ms), the failed-MAF air table and the manifold-fill constants are absolute, so they are also wrong.
3. **Injector and MAF mismatches corrupt fuel directly.** Closed loop and adaptive learning trim them, with fixed authority:
   - FACT, KAM cells clip at 97 and 159, giving a fuel multiplier of 0.879-1.121.
   - FACT, Lambse clips at 0.75-1.30.
   - So a delivered/assumed fuel ratio of **0.892-1.138** is absorbed with KAM alone and Lambse centred.
   - **0.669-1.479** is the outer limit, with KAM pinned and Lambse pinned.
   - Beyond that, the EGO stops switching. Calculations are in §2.3.
4. **FACT: A9L cannot see knock** (Kihp = 0) and has **no adaptive-limit trouble code**, by absence from the code table at 0x7143.
   - The mismatch shows only in RAM (KAM cells at the clamp, Lambse pinned), in continuous 41/91, and in KOER 41/42 (EGO1; 91/92 for EGO2).
   - The 3-digit 171-181 codes belong to later strategies.
5. **A cylinder-count or ignition mismatch is structural, not a tuning error.** FACT (calculation): A9L (PIPsC = 8) on a V6 reads RPM × 0.75. Such cases need calibration changes before any "realistic result" means anything.
6. **The Mondeo example:**
   - No Mondeo strategy is in the public set (FACT).
   - The Mk1 Mondeo 2.5 V6 is EDIS-6, and EEC-IV is only INFERENCE.
   - **CZAW0/T4J1 (Moates: "'94/95 3.8L Thunderbird")** is the closest public stand-in: EDIS-6, six sequential injector channels, 2.4 µs tick, known vehicle.
   - ANY1 ("4.0L '93/94 Explorers and Rangers") is the BOA's engine-family relative, but it is bank-fire.

---

## 1. How the simulator calculates air, fuel, combustion and torque today

All FACT from `engine.rs` `physics()` (l.793-950), unless marked.

| Quantity | Today | Gap against "actual engine design" |
|---|---|---|
| Air density | `rho = baro_kpa·1000/(287.05·(ACT+273.15))` (l.809) | Real ideal-gas density, but no humidity. The ECU's BP input does not follow `baro_kpa` (l.619-620), so altitude runs disagree with the strategy's barometer |
| Throttle / idle path | `area = 0.01 + 0.10·isc_duty + 2.0·throttle^1.5` (l.808); MAP ratio = area/(area + 1.6e-4·rpm) | Invented curve, not from throttle bore or ISC valve flow |
| Cylinder air | `rho·displacement·rpm/120·ve·MAP_ratio` with `ve = 0.8` constant (l.274) | No VE variation with RPM or MAP (cams, ports, runners); no backflow |
| MAF signal | inverse of the ROM curve (l.961) | The meter is always the strategy's own meter |
| Fuel | each injector's measured HSO width minus the ROM dead time, then the ROM two-slope model (l.742-759) | The injector is always the strategy's own injector, unless `injector_*` is edited |
| λ | air/(fuel·burned·14.64); cold fuel loss up to 30 % | Fixed fuel (14.64); no ethanol, no fuel-pressure model |
| Combustion torque | `88 N·m/g air/cycle × f_spark × f_λ` (l.876). 88 = 43 MJ/kg ÷ 14.7 × 38 % ÷ 4π (FACT, calculation in the l.237 comment; 1 g air → 0.068 g fuel → 2.92 kJ × 0.38 / 4π = 88.4 N·m) | Efficiency does not depend on compression ratio. MBT = 25 + 15·(1 − MAP) (l.868), unrelated to bore, stroke or burn rate. f_λ is a parabola peaking at λ 0.9 (l.874). **No knock, no octane** |
| Losses | FMEP = 0.97 + 0.15·kRPM bar, plus pumping (1 − MAP) bar (l.877) | Generic. Fine as a default, but not per engine |

---

## 2. What the A9L strategy assumes about the engine

Sources:
- the listing `emulator/testdata/A9L_lst.txt`;
- `research/05-hardware-io/a9l-tables-and-idle.md` (cited "tables §n");
- `engine-sim-a9l.md` ("sim §n");
- `research/10-sources/GUFB.xdf` ("XDF");
- `research/10-sources/pdfs/GUFB-strategy-book.txt` ("book", by line number).

### 2.1 Geometry and the air-charge normaliser

| Item | A9L value (FACT) | Physical quantity assumed |
|---|---|---|
| **SARCHG / Engdisp** [0x901A] | 6986 | **Standard air charge**: one cylinder of air at standard density. Load = Archg·8192/Engdisp (tables §4.1, code 4061-406F). **Load** itself is RAM 0x25C, 32768 = 1.0. The three checks below agree |
| **NUMCYL** [0x9AA8, word] | 0x0100 → /32 = 8 | Cylinder count (XDF `X/32`). The same word is the signature-sync compare (listing 295A, 2989) |
| **DEGPIP** [0x9AAA, word] | 0x0168 = 360 → /4 = 90° | Crank degrees per PIP (XDF "90 = 8 cylinder, 120 = 6 cylinder, 180 = 4 cylinder"); used in injector timing (2F1F) |
| **PIPsC / ENGCYL** [0x9E61] | 8 | PIPs per 720°. It indexes the RPM constant table (K = 25,000,000 for 8; sim §1.2) and the PIP-filter table |
| Cyl_wrap / NUMOUT [0x9AB0] | 8 | Number of injector outputs |
| Inj_order [0x91B9] | 1 3 7 2 6 5 4 8 | Firing order |
| Inj_opport [0x91B1-B8] | 00 ×4, 02 ×4 | Two banks (Fuelpw1/2), one per EGO |
| NUMEGO [0x9E70] | 2 | Stereo EGO |
| Air37 = fn9204 | 43621 (all RPM) | Maximum air charge per intake. 43621/27944 = **1.56 Load** (calculation) |
| Peak load fn9C90 | 0.675 @ 1000, 0.725 @ 2000, 0.855 @ 3500, 0.79 @ 5000 RPM | Sea-level WOT Load (≈ VE curve) at 100 °F (book l.8001: "Maximum LOAD at sea level (29.4 dry barometer, 100 deg. f)"). Perload = Load/(fn9C90·Bp/239) |
| FKARCH / FKARC1 [0x93AA/AC] | 13107 (0.2) / 16384 (0.25) | Manifold-filling filter. XDF formula: "(load at WOT / 100) * (engine displacement / manifold volume) / number of cylinders" |

The three checks on SARCHG:
- **Code:** Load 1.0 ⇔ Archg = 4·6986 = 27944 × 2⁻²⁴ lb = 0.7555 g.
- **XDF:** `X*0.0430981` → 6986 × 0.0430981 = **301.1 ci**.
- **Strategy book:** "Standard Air Charge is a constant equal to 4.4256 * 10E-5 * (Engine Size in Cubic Inches/number of cylinders)" (book l.46619). For 302/8 that is 1.6707e-3 lb = 0.7578 g. Converted, 4.4256e-5 lb/ci = 4.4256e-5 × 453.59 g / 16.387 cm³ = **1.225 g/L**, which is standard sea-level air.

**What a foreign engine does here (MAF strategy):**
- **INFERENCE, steady-state fuel is unaffected.** Fuel flow comes from AM, the measured lb/min (Sub21 4C68: `F = AM·0x117C/Lambse·Kamrf·32`). Archg is measured air per PIP period (tables §4.1). Neither depends on SARCHG.
- **FACT (code) → INFERENCE (effect): Load is scaled by r = (true displacement per cylinder)/(SARCHG's).** Everything indexed by Load or Perload moves:
  - **Spark rows (0x9574/0x95C4/0x9614).** Worked example (calculation), 0x95C4 at 2000 RPM, from tables §2.2:
    - A 5.0 strategy on a 5.8 (r = 1.17) reads true 0.40 as 0.47. Spark goes from 33° to 33 + 0.7·(26 − 33) = **28.1°** (more retard; conservative, loses torque).
    - The same strategy on a smaller engine (r = 0.79) reads 0.40 as 0.316. Spark goes from 33° to **≈ 35.5°** (more advance; knock risk at high load).
  - **Open-loop λ rows (0x9BF0, Perload).** A bigger engine reads a higher Perload and gets a richer row; a smaller engine gets a leaner one.
  - **Not affected:**
    - WOT spark is fn9504 vs RPM only (tables §2.1), not Load.
    - The spark Load axis tops out at 0.75 (fn8CFA), so any WOT Load above 0.75 already uses the top row.
  - **Air37 clip at 1.56 Load.** A smaller per-cylinder displacement than assumed never hits it. A much bigger one (r > 1.56/VE_peak, e.g. r > 1.7 at VE 0.92) would clip measured air and **under-fuel at WOT** (INFERENCE, from 2D56-2D70 capping Archi).
  - **Injector timing (0x9160), MAF backflow (0x9BA0) and the adaptive cell choice** all use Load rows (tables §0.2). The backflow multiplier (≤ 1.047) is engine-specific pulsation behaviour, so a different intake makes it wrong in both shape and size (INFERENCE).
- **Manifold fill (FKARCH/FKARC1).** A wrong displacement/plenum ratio gives a wrong tip-in fuel transient. The simulator already models manifold filling and MAF overshoot (l.799-820), so this would show as a λ spike on throttle steps (INFERENCE).

### 2.2 Cylinder count and ignition (structural)

| Item | A9L (FACT) | If the engine differs |
|---|---|---|
| RPM constant K by PIPsC | 25,000,000 (sim §1.2) | **Calculation:** a V6 gives 3 PIPs/rev, so T = 60/(3N) s. Rpmx4 = 25e6 × 2.4e-6 / T = 60·3N/60 = **3N**, so **RPM reads 0.75 × true**. Every RPM axis, the idle target (672 RPM read = 896 true) and the rev limits move |
| PIP filter MNPIP8 [0x8C16] | 961 ticks → 6503 RPM ceiling (sim §1.3) | The table also holds 6-cylinder (1282 ticks, about 6500 RPM) and 4-cylinder (1923) entries |
| Signature PIP | 35 % duty, cylinder 1, two signatures 8 PIPs apart for sync (sim §1.4, §2) | TFI-only. An EDIS engine has no signature PIP; CID needs Hpcid [0x9E66] = 1 (XDF: "e.g. for an EDIS conversion") |
| Ignition | Hphidres [0x9449] = 0, TFI SPOUT (sim §5.5) | Already shown: Hphidres = 1 sends a SAW (`ignition-by-strategy.md`). Spark only; fuel stays V8 (`ignition-edis.md` Risks) |
| Fuel per injection | INFERENCE: Lbmf_inj ∝ Archg (Fuelflow ∝ AM ∝ Archg·Rpmx4, then Lbmf_inj = Fuelflow × 4096/Rpmx4, tables §4.2 step 5) | The wrong RPM scale cancels for fuel mass per pulse. But with 8 firing-order slots on 6 cylinders, pulses rotate across channels. A V6 on A9L is a configuration error, not a tune |

**INFERENCE:** the UI should classify a count/ignition mismatch as **"incompatible: these calibration items must change first"**, not run it and call the result realistic. The XDF's NUMCYL entry is a sourced checklist, quoted verbatim:

> "If altered then the 'Engine Displacement' (aka SARCHG) conversion equation will need altering. The following parameters will need altering too: 'Ignition Degrees Per PIP' (aka DEGPIP) 'Injector Firing Order' (aka FN1329) 'Injector Output Port' (aka FN1327) 'Manifold Fast Fill Constant' (aka FKARC1) 'Manifold Slow Fill Constant' (aka FKARCH) 'Number of Injector Output Ports' (aka NUMOUT) 'Number of PIPs Between Injector Outputs' (aka PIPOUT) 'PIPs per Rev' (aka ENGCYL) 'Signature PIP Difference Value' (aka MHPFD) 'Signature PIP Multiplier Highest Value' (aka SIGKLU) 'Signature PIP Multiplier Lowest Value' (aka SIGKLL)"

### 2.3 Fuel hardware

| Item | A9L (FACT) | Assumes | Mismatch → strategy → observable |
|---|---|---|---|
| AHISL [0x901E] | 11442 → 19.64 lb/h (XDF `X/582.535`; tables §4.2) | Injector static flow at the regulator's pressure | Bigger injector: the commanded PW gives X× the fuel. Closed loop and KAM trim it (authority below). Open loop: actual λ = commanded λ/(X·Kamrf_cell) |
| ALOSL [0x901C] | 15204 → 26.10 lb/h | Short-pulse effective flow | XDF: "Typically 1.33 * … for 19 lb/hr … reducing to 1.08 * … for 83 lb/hr" |
| Breakpoint fn922C | 8160 = 3.447 mg | Where the two slopes meet | Affects idle and light load most (XDF: "diminishing effect from idle up to approximately 1500 rpm") |
| Offset fn9B30 | 0.906 ms @ 14 V … 7.5 ms @ ≤ 5.5 V | Injector dead time vs battery voltage | A wrong dead time is a fixed time error, so it matters most at idle (short PW). At low voltage (cranking) the error grows |
| Cranking PW fn987A | 2.00 ms ≥ 180 °F … 38.8 ms ≤ −20 °F, × Bp/239 | **Absolute time**, sized for 8 × 19 lb/h injectors and 618 cm³ cylinders | Crank mixture is off by X / (displacement ratio). It is not trimmed (4ADF-4B0D: no MAF term). Observable: hard or flooded starts, crank time to first fire |
| Stoich 0x117C | 14.64 | Gasoline | E10 is about 14.1 (INFERENCE, general knowledge): runs 4 % rich in open loop; closed loop absorbs it |

The AHISL description in the XDF is a sourced checklist, quoted verbatim:

> "Set to the mass flow rate of an individual fuel injector. When altered, the following parameters will need adjusting too; 'Injector Low Slope' (aka ALOSL) 'Injector Breakpoint' (aka FN389) 'Injector Offset vs Voltage' (aka FN367) 'Cranking Fuel PW vs ECT' (aka FN348)"

**Trim authority (calculation from FACT constants):**
- **KAM.** Kamrf = cell + 0x80 (49FB), applied as `F ×= Kamrf/256` (4C76). Cells clip at MINADP [0x9AEE] = 97 and MAXADP [0x9AEF] = 159 (compares at 48CE/4919). The fuel multiplier range is 225/256 = **0.879** to 287/256 = **1.121**.
  - The book adds: "the ranges of each of the KAMRF1 and KAMRF2 multipliers (0.5 + 0.0) to (0.5 + 1.0) … can be further restricted by … MINADP and MAXADP" (book l.11683-11691).
- **Lambse.** Clipped to Lammin 0.75 and Lammax 1.30 [0x9AA2/4] (4502-450E). Fuel ∝ Kamrf/Lambse.
- **Delivered ratio X absorbable at λ = 1:** X = Lambse/Kamrf.
  - With KAM alone and Lambse at 1.0: **0.892 ≤ X ≤ 1.138**.
  - With both pinned: 0.75/1.121 = **0.669 ≤ X ≤ 1.479** = 1.30/0.879. In practice it is a little less, because the limit cycle needs room.
- **FACT: Kamrf applies in open loop too.**
  - Sub16 (493B, which builds Kamrf from the KAM table at RPM × Load) runs after either the OL (Sub13) or the CL (Calc_Fuel_ratio) branch (4B30-4B53).
  - Sub16's only bypasses to Kamrf = 1.0 are Cranking (4941) and the Legofg EGO flags (4944-4947). There is no Olflg gate (493B-49FB read).
  - Sub21 multiplies by Kamrf on every path.
- **INFERENCE: WOT is still effectively uncorrected.** The high-load cells only learn under closed loop, and closed loop is off at WOT. TP above TPS_Min + 555 counts forces open loop (Openlpv [0x9A92]; sim §7.2).
  - So a 20 % larger injector gives at WOT: commanded λ 0.85 → actual 0.85/1.2 = **0.71**. That is not seen by any code, only by the plant's λ and torque.
- **KOER ignores KAM** (FACT: KOER writes Kamrf = 0x100 at 7C57; tables §4.2). Its fixed ramps therefore measure X directly (calculation):
  - Lean step, Lambse 1.30: the EGO reads lean only if 1.30/X > 1, i.e. **X < 1.30**. Otherwise **code 42** (EGO1) / **92** (EGO2).
  - Rich step, Lambse 0.75: the EGO reads rich only if 0.75/X < 1, i.e. **X > 0.75**. Otherwise **code 41** / **91** (sim §8.2).
  - Thermactor steps 7-8: the EGO must read lean at Lambse 0.75 with upstream air on. In the plant that is 0.75 × (1 + `air_injection` 0.35)/X > 1, i.e. **X < 1.0125**. So with today's constant, any injector even 1.3 % large gives **code 44/94** before 42 is reached.
    - INFERENCE: this is an artefact of the plant's invented 0.35 air-injection fraction. It must be sourced or raised before KOER codes can be read as an injector diagnosis.

### 2.4 Air metering and sensors

| Item | A9L (FACT) | Assumes | Mismatch |
|---|---|---|---|
| MAF transfer fn8DE2 | 27 points, Y × 0.3168 kg/h, 43 … 2637 (835 kg/h) (sim §6.2) | That meter, in that housing diameter | A different meter misreads by a ratio m(V) that varies with flow. Fuel error = m(V) at every load. Closed loop and KAM learn a **load-shaped pattern** across the 8×10 cells, so the KAM table becomes a picture of the curve error. WOT is open loop, so it carries the error uncorrected (INFERENCE) |
| MAF limits | VMAMIN 75 counts (code 66), VMAMAX 980 counts below VMARPM 4500 RPM (code 56) | Sensor voltage range | A meter with a higher zero-flow voltage or a hotter output trips these |
| MINAM [0x9E74] | 0.5 lb/min floor | Idle airflow of a 5.0 | A small engine idling below 0.5 lb/min (about 13.6 kg/h) gets AM clamped up, so **rich idle** (INFERENCE). A 2.9 V6 idle could fall near this (UNKNOWN) |
| ECT/ACT fn8DB0 | thermistor curve (sim §6.1) | Ford thermistor plus a pull-up | A different sensor gives the wrong temperature. That moves warm-up enrichment (9C40), the idle target (fn8DC4), closed-loop timers and the fan logic |
| TPS | TPS_Min learned (start 250 counts); WOT = TPS_Min + 555 counts; OL-force the same 555 (sim §6.3, 7.2) | TP sensor voltage swing | A throttle body whose sensor swings less than 555 counts above closed **never enters WOT mode**. There is then no WOT spark, no WOT fuel multiplier, and closed loop at full load until the high-load timer (INFERENCE from the thresholds) |
| BP fn8C78 | 159 Hz ≈ 29.9 inHg (sim §6.5) | Ford BP sensor | Bp scales cranking PW, ISC duty (239/Bp), Peak load and the WOT/LOM spark weights |
| Failed-MAF table 0x9102 | absolute air/cyl by TP × RPM (tables §0.2) | 5.0 throttle and cylinders | Wrong in failure mode only |

### 2.5 Idle air

| Item | A9L (FACT, tables §6) | Assumes | Mismatch |
|---|---|---|---|
| ITHBMA [0x902E] | 2253 = 0.55 lb/min | Leak past the closed throttle plate | XDF: "Alter when the throttle body has been changed" |
| fn9256 | ISC duty vs bypass air, 10 % → 0, 50 % → 0.5 lb/min, 100 % → 2.35 lb/min | That ISC valve's flow curve | A different valve gives the wrong feed-forward duty |
| fn939C / T9366 | desired idle air 0.75 lb/min warm at 672 RPM | Friction and accessory load of a 5.0 | Wrong feed-forward |
| Ipsibr clamp | ±1638 = **±0.40 lb/min** | Integral authority | A larger total error leaves idle RPM off target |
| KAM_isc | four learned cells | | |

**INFERENCE (to be checked in emulation):** idle air needed scales roughly with friction, i.e. with displacement at a similar FMEP. For the Mondeo→BOA case (r = 1.153) that is about +0.11 lb/min over 0.75, inside the ±0.40 clamp.
- Observable: Ipsibr and KAM_isc drift away from zero.
- Beyond the clamp: idle RPM error; KOER codes **12** (cannot reach 1600 ± 250) or **13** (1000 ± 250) (sim §8.2).

### 2.6 Spark, limits, loop conditions, adaptive, EGR, knock

- **Spark tables.** These are the decoded 8×10 tables by Load × RPM (tables §2). They encode the A9L's burn rate, compression and octane, with no parameter for any of them.
  - INFERENCE: on a foreign engine the right MBT differs (bore, combustion chamber, 4 valves vs 2). The simulator must therefore compute MBT and knock limit from the engine definition. Then "too much or too little advance" becomes a measurable torque or knock outcome.
- **Rev limits.**
  - FACT: the limiter flag Nlmt_flg is set at Rpmx4 > [0x9A82] = 32000 (**8000 RPM**) and cleared below [0x9A84] (**7500**) (4141-4153). The flag changes the fuel path at 2F2F and 4B2D. INFERENCE: the effect is "half fuel", per the listing's label; not traced.
  - FACT: the PIP filter ignores periods shorter than 961 ticks (**6503 RPM**).
  - FACT: the simulator clamps at `max_rpm` 6400 (l.271).
  - **In the simulator, 6400 bites first.** On a real engine above 6503 RPM the strategy would drop alternate PIPs. INFERENCE: it would then read about half RPM, so the 8000-RPM limiter is unreachable.
  - The XDF itself says MNPIP should be "slightly higher than 'Rev Limit Set RPM'". Note also: Max_rpm_f [0x9A94] = 28000 (7000 RPM) is labelled "no fuel rpm" in the listing, while the XDF says "Does not appear to be used in this ecu".
- **Open/closed loop.** The conditions are in sim §7.2 (Wrmego timers, Load > Min_cl_ld, TP < TPS_Min + 555, Ppctr, Chkair, no limiter, high-load timer). Lammax/Lammin are 1.30/0.75.
  - INFERENCE: none depends on displacement directly. The TP threshold depends on the TP sensor swing.
- **Adaptive.** 8×10 + idle cells per bank (`kam-and-adaptive.md` l.111). The cell is chosen by RPM × Load (4976-4985).
  - Learning gates are:
    - ECT window: AFECT1 85 (170 °F), AFECT2 113 (226 °F), in the 2 °F units of `X*2`;
    - ACT window: AFACT1/2 = 50/100 (100-200 °F);
    - Aefuel ≤ AELIM;
    - transient fuel ≤ ADEFTR;
    - row and column lockout DELROW/DELCOL (47C3-480D).
  - Displacement mismatch shifts **which cell** learns. Injector or MAF mismatch sets **what value** it learns.
- **Codes for a mixture mismatch.**
  - FACT: the A9L continuous-code table at 0x7143 is `51 54 61 64 53 63 87 14 18 22 91 41 31 32 33 34 35 29 95 96 56 66 67` (`hsi-koeo-research/a9l-selftest.md` l.198). It has **no adaptive-limit code and no continuous 42/92**.
  - Continuous **41/91** is set by "≥ 240 s warm, more than 10 closed→part→closed throttle cycles, EGO crossings < 8" (sim §9.2). That is "EGO not switching", so INFERENCE: it fires for a mismatch beyond trim authority **in either direction**.
  - The later 3-digit strategies have explicit codes. **CONFLICT on 179's direction**:
    - Chilton via [mustangsandmore](https://mustangsandmore.com/ubb/EECIVcodes.html): "Fuel at lean adaptive limit at part throttle; system rich".
    - [The Ranger Station](https://therangerstation.com/tech_library/3digitcodes.shtml): "Fuel system was rich at part throttle".
    - Both give **171** = adaptive limit, HEGO unable to switch; **172/173** = HEGO lean/rich; **181** = rich adaptive limit at part throttle, system lean.
- **EGR.** EGR spark adder 0x9664 (+12° × Egract/64); EVR/EVP with KOER 33 and continuous 31-35.
  - A foreign engine without the EVP/EGR hardware sets EVP codes (`faults.md` §1.3).
  - UNKNOWN whether BOA has EGR.
- **Thermactor.** AM1/AM2 air-pump logic; KOER codes 44/45/46 need the pump.
  - INFERENCE: an engine without a pump fails these.
- **Knock.** FACT: Kihp [0x947A] = 0 and KTS is never driven (sim §5.2, §9.1). **A9L cannot react to octane.** Octane can only be a plant-side quantity:
  - knock-limited advance from octane, compression ratio, charge temperature and MAP;
  - observables: knock intensity, lost torque, a "knock would occur" flag, and for strategies with KI, an HSI knock input.

---

## 3. The "strategy on a foreign engine" experiment

### 3.1 Four separate definitions (plus initial state)

| Layer | Holds | Today (FACT) |
|---|---|---|
| **Strategy image + ledger** | The ROM and the strategy's **assumptions read from it**: SARCHG, NUMCYL/DEGPIP/PIPsC, slopes, breakpoint, offset, cranking PW, MAF curve, thermistor curve, TPS thresholds, ITHBMA, fn9256, Air37, fn9C90, MNPIP, rev limits, Lammin/Lammax, MINADP/MAXADP, Kihp, Hphidres | ROM loaded. The assumptions are partly hard-coded as Rust consts (l.69-151). The ledger is planned (`definition-workbench.md` §4) |
| **Engine definition** (physics) | Bore, stroke, cylinders, firing order, banks, compression ratio, VE map (RPM × MAP; or a cam/runner proxy fitted to a published torque curve), manifold volume, throttle bore, friction constants, inertia, MBT/burn model, knock model, thermal mass, thermostat | `EngineConfig` mixes these with vehicle and hardware fields (l.165-255). Geometry generalisation is planned in `ignition-edis.md` E1 |
| **Hardware definition** (fitted parts) | Injectors (flow at a rated pressure, dead time vs V, regulator type and pressure), MAF meter (V → kg/h curve), ECT/ACT thermistors and pull-up, TPS swing, ISC valve flow vs duty, closed-throttle leak, ignition (TFI / EDIS-n, wheel), EGO type, EGR/EVP, air pump, BP/MAP sensor, VSS pulses per mile, **wiring map** (which injector on which HSO channel) | Mostly inherited from the ROM (§0 item 1). The pin map is planned as a per-strategy plant profile (`ignition-edis.md`) |
| **Vehicle and environment** | Gearing, mass, drag, tyres; **barometric pressure, ambient and intake temperature, humidity, fuel (octane, ethanol share, stoich, LHV)** | Gearing, mass and drag are in `EngineConfig`; `baro_kpa` exists but the BP sensor ignores it (l.619) |
| **Initial KAM state** | Fresh (cells 0x80) or learned | KAM exists in the emulator |

**INFERENCE, design rule:** the plant must compute sensor signals from the hardware definition, and fuel from the injector definition. The strategy's assumptions must never feed the plant. Today's code does the opposite (l.742, 759, 961, 964). A test that `hardware = strategy assumptions` reproduces today's numbers keeps the A9L tests passing. The existing check that "open-loop λ matches Lambse within 2 %" (`tests/engine_a9l.rs`, sim §6.2 update) becomes the definition of "matched".

### 3.2 Physics needed for realistic torque (INFERENCE, all deterministic f64, no dependencies, cheap per 1 ms step)

- **Air:**
  - compressible orifice flow through the throttle (bore diameter, plate angle) and the ISC valve (hardware curve), in place of `area` at l.808;
  - VE(RPM, MAP) table per engine;
  - density from baro, ACT and humidity;
  - optional backflow term so the MAF reads high at low RPM and high load (what 0x9BA0 corrects).
- **Combustion:**
  - indicated efficiency = k·(1 − r_c^(1−γ)), using the compression ratio;
  - MBT from a burn-duration model (bore, RPM, λ, EGR);
  - torque factor from spark error relative to MBT;
  - λ factor;
  - **knock limit** from octane, r_c, charge temperature, MAP and ECT. A knock-induction integral of the Douaud-Eyzat type is the usual sourced choice (INFERENCE; source it before coding).
  - Advance past the knock limit costs torque and raises a knock observable.
- **Fuel:** stoich and LHV from the fuel definition. Injector flow scaled by √(ΔP/ΔP_rated) if the regulator differs (INFERENCE: standard orifice relation).
- **Friction:** per-engine FMEP constants (Chen-Flynn form), default from displacement.
- **Validation:** the steady-state WOT torque curve must match a published one for each engine definition. FACT targets:
  - BOA: 195 PS, 275 N·m at 4500 RPM ([Wikipedia, Cologne V6](https://en.wikipedia.com/wiki/Cologne_V6)); bore × stroke 93 × 72 mm, 9.7:1 per [auto-data](https://auto-data.net/en/ford-scorpio-i-gae-gge-2.9i-24v-195hp-8168) and [encycarpedia](https://www.encycarpedia.com/ford/94-scorpio-2-9i-cosworth-24v-sedan).
  - Duratec 2.5: 82.4 × 79.5 mm, 2544 cm³ ([Wikipedia, Duratec V6](https://en.wikipedia.org/wiki/Ford_Duratec_V6_engine)); 170 PS ([auto-data](https://www.auto-data.net/en/ford-mondeo-i-hatchback-2.5i-24v-170hp-7735)).

### 3.3 Mismatch summary: computed before running, confirmed while running

**Static (strategy ledger vs engine and hardware)**, each with a predicted consequence (INFERENCE rules from §2):

| Check | Formula | Predicted consequence | Run-time observable |
|---|---|---|---|
| Displacement per cylinder | r = (V_eng/N_eng) ÷ (4·Engdisp·2⁻²⁴ lb ÷ 1.225 g/L); A9L: 0.7555 g ÷ 1.225 g/L = 617 cm³ | Load reads r × true. Spark rows shift (r > 1 retard, r < 1 advance). OL λ rows shift. Air37 clip if r·VE > 1.56. Cranking mixture off by 1/r | Load vs plant VE; spark cell cursor (hook 0x36EA); WOT λ; crank time |
| Injector flow | X = flow_fitted / AHISL (pressure-corrected) | Within 0.892-1.138: KAM absorbs it. 0.669-1.479: KAM pinned, Lambse off-centre. Beyond: no switching. WOT λ = cmd/X | KAM cells vs 97/159; mean Lambse vs 0.75/1.30; EGO crossings; KOER 41/42 (X > 1.30 → 42, X < 0.75 → 41); KOER 44/94 at X > 1.0125 with today's plant (§2.3, artefact); continuous 41/91 |
| Dead time | Δt = offset_fitted − fn9B30 | Fixed-time fuel error, largest at idle and cranking | Idle-cell KAM vs cruise cells |
| MAF meter | m(V) = curve_fitted / fn8DE2 at each V | Load-shaped fuel error and wrong Load | KAM table shape; WOT λ |
| Thermistors / TPS swing / BP | curve diff; swing vs 555 counts | Wrong warm-up / no WOT mode / wrong altitude terms | ECT read vs plant; WOT flag; Bp |
| Idle air | Δ = needed idle air − (fn939C·M + ITHBMA); valve-curve diff | Ipsibr runs toward ±0.40 lb/min | Ipsibr, KAM_isc, idle RPM error, KOER 12/13 |
| Cylinders / ignition / sync | N_eng vs NUMCYL, PIPsC, DEGPIP; TFI vs EDIS; CID/signature | **Incompatible.** RPM scale N_eng/PIPsC (A9L on V6: × 0.75); wrong injector rotation | Refuse to run "realistic"; list the XDF NUMCYL items |
| Rev ceiling | min(MNPIP, limiter, engine redline) | Which limit bites | RPM trace at WOT |
| Knock | Kihp, KI wiring vs octane / r_c | Strategy blind (A9L); plant knock flag | Knock-limited advance margin per spark |
| Fuel | ethanol share, octane | Open-loop λ error; knock margin | WOT λ |

The UI and session report it in three places:
- a **mismatch panel** before running: ratio, band (matched / trimmed / pinned / out of authority / incompatible), predicted consequence;
- **live readouts** during the run: KAM cells against the clamps as a heat map, Lambse against the clips, Load against plant VE, knock margin, plant λ against Lambse;
- a **routine verdict**: for example "steady-state open-loop λ error at WOT 3000 RPM = −17 %", "KAM 24/80 cells at MINADP", "KOER: 42".

### 3.4 The same machinery for tuning

1. **Compute the rescale from the definitions** (all of these are FACT formulas from the XDF and book):
   - SARCHG = 4.4256e-5 × CID/N lb;
   - AHISL = fitted flow, then ALOSL, FN389, FN367 and FN348 per the AHISL checklist;
   - MAF transfer = the fitted meter's curve;
   - FKARCH/FKARC1 = load·(disp/manifold)/N;
   - fn9C90 peak load from the engine's VE curve;
   - ITHBMA by the XDF's procedure;
   - fn9256 from the valve curve;
   - MNPIP and the limiter;
   - for a count change, every NUMCYL item.
2. **Remap the load-indexed tables** so the same physical operating point keeps its cell: re-sample each table at load × 1/r. That is a straight table transform once the ledger knows the axes (`definition-workbench.md` §2-5).
3. **Verify in the emulator from a snapshot** with fresh KAM:
   - open-loop λ within 2 % of Lambse across the routine (today's test method);
   - KAM cells within ± a few counts of 0x80 after a learning drive;
   - Lambse centred;
   - no codes; KOER 11;
   - WOT λ on target;
   - spark at or below the knock limit;
   - torque against the published curve.

   The workbench remap and checksum (phase 5) export the image. A Track-B patch (`strategy-engineering.md`) covers what calibration cannot (for example a knock strategy on a no-KI strategy).

### 3.5 Order (INFERENCE)

1. **Split the plant from the strategy's assumptions, on A9L.**
   - Hardware definition: injectors, MAF, thermistor, BP from `baro_kpa`, TPS.
   - The default hardware equals the ROM, so the tests stay unchanged.
2. **First foreign-engine runs on A9L with parameter-only mismatches:**
   - a 5.0 strategy on a 5.8 (r ≈ 1.17, close to the user's 1.15);
   - 24 lb/h injectors (X ≈ 1.22, 24/19.64 by calculation, beyond the KAM-only band, so it shows the pinned case).
3. **Engine physics:** VE map, compression ratio, MBT, knock, fuel. This could be done in parallel with step 2.
4. **V6 structural cases**, after `ignition-edis.md` E1-E4 and a native EDIS-6 plant profile.

---

## 4. The user's example: Mondeo 2.5 V6 strategy on a 2.9 24V Cosworth

| Question | Answer | Label |
|---|---|---|
| Is a Mondeo strategy in the public set? | No. `catalog.tsv` holds no Mondeo, Contour or Duratec entry. `ignition-by-strategy.md` lists no Mondeo vehicle. `roms/README.md` l.9: no BOA image either | FACT (grep of catalog, manifest and README) |
| Is the Mk1 Mondeo V6 EEC-IV? | Probably, for 1994-96. A forum thread says the Mk1 Mondeo's ECU is EEC-IV, but it is not V6-specific and is contested in the same thread ([fordownersclub](https://www.fordownersclub.com/forums/topic/113055-no-startno-crank-pats-flash-code-13-key-not-recognised/)). A fordbook service page describes Mondeo EEC-IV with 3-digit codes ([fordbook.ru](https://www.fordbook.ru/en/mondeo/1/engine/fuel/diagnosis-of-fuel-injection-system)) | INFERENCE |
| Is it EDIS-6? | Yes for the early cars. Repo source `research/10-sources/edis/msns-findedis-euro.txt` l.6: "EDIS6 module up to 1995ish Mondeo V6 automatic … Ford/Cosworth Granada Scorpio 24v V6 … 90GB-12K072-AB" | FACT (source quote) |
| If EEC-IV with 3-digit codes, which codes? | Its adaptive-limit codes would be the 171-181 family (§2.6, with the 179 conflict) | INFERENCE |
| Ratios Mondeo → BOA | Displacement 2933/2544 = **1.153** (same N = 6, so r = 1.153). Bore 93 vs 82.4 mm; stroke 72 vs 79.5 mm. Compression 9.7 (BOA) vs 9.7-10.0 (Duratec family) | FACT inputs, calculation |
| Injector flow, MAF meter, MAF vs speed-density, firing order, knock sensor (each engine) | UNKNOWN. Firing order 1-4-2-5-3-6 for both is general knowledge, unverified here | UNKNOWN / INFERENCE |
| Predicted with r = 1.153 on MAF, other hardware matched | Load reads 15 % high: slightly more retard at part throttle, slightly richer OL rows; idle air about +0.11 lb/min (inside ±0.40); cranking about 13 % lean (1/1.153). If the Mondeo strategy is **speed-density**, fuel is X = 1/1.153 = 0.867 of the need (about 13 % lean) before VE differences. That is **outside** the KAM-only band (0.892-1.138): KAM pins at 1.121 and Lambse must average 0.867 × 1.121 = 0.97 to hold λ 1. It is still within the outer 0.669 limit | INFERENCE (calculation) |

**Closest public EDIS-6 stand-in.** Criteria: EDIS-6, six sequential injector channels, 2.4 µs tick, known vehicle.

| Image | EDIS-6 | Injectors | Tick | Vehicle |
|---|---|---|---|---|
| **CZAW0/T4J1** | yes, SAW HSO 8 | **six channels** | **2.4 µs** (W4D2 is the 2.0 µs build) | **"CZAW0 – '94/95 3.8L Thunderbird"** ([Moates](https://shop.moates.net/pages/ford-strategies-supported)) |
| VET1 | yes, SAW HSO 8 | six sequential | 2.4 µs (INFERENCE: not flagged as 2.0) | UNKNOWN (Moates lists only "VET1.DEF (edit only)") |
| ANY1 group | yes, SAW HSO 5 | **two bank-fire channels** | 2.4 µs | **"ANY1 – covers a variety 4.0L '93/94 Explorers and Rangers"** ([Moates](https://shop.moates.net/pages/ford-strategies-supported)) |

EDIS, channel and tick columns are FACT from `ignition-by-strategy.md`; vehicles are FACT per Moates.

**Pick CZAW0/T4J1.** It is the only one meeting all four criteria. That it is sequential MAF is INFERENCE (general knowledge of the 3.8 SFI), not checked here.

ANY1's 4.0 OHV and the BOA are both Cologne-family V6s (INFERENCE from the Cologne V6 article listing the BOA). So ANY1 is the engine-family relative but not the structural match: bank-fire, not sequential.

**Caveats:**
- None of these has a plant profile yet: `ignition-edis.md` E4. ANTI shows that European images can need their own input model.
- These Moates vehicle names correct the repo's "UNKNOWN" for ANY1 and CZAW0 in `ignition-by-strategy.md` and `edis-research/2026-11-19-corpus-ignition-scan.md` l.193. CZAJL is "Lincoln Mk VIII", consistent with its EDIS-8.

---

## Sources

- Repo:
  - `emulator/src/engine.rs` (main 4845bc2);
  - `emulator/testdata/A9L_lst.txt`;
  - `research/05-hardware-io/engine-sim-a9l.md`, `a9l-tables-and-idle.md`, `hsi-koeo-research/a9l-selftest.md`;
  - `research/04-memory-map/kam-and-adaptive.md`;
  - `research/09-calibrations/ignition-by-strategy.md`, `roms/public/catalog.tsv`, `1GAB/technical-notes.md`;
  - `research/10-sources/GUFB.xdf`, `pdfs/GUFB-strategy-book.txt`, `edis/msns-findedis-euro.txt`;
  - `emulator/docs/plans/ignition-edis.md`, `definition-workbench.md`, `strategy-engineering.md`, `faults.md`.
- Web:
  - [Moates, Ford strategies supported](https://shop.moates.net/pages/ford-strategies-supported)
  - [Wikipedia, Ford Duratec V6](https://en.wikipedia.org/wiki/Ford_Duratec_V6_engine)
  - [Wikipedia, Cologne V6](https://en.wikipedia.com/wiki/Cologne_V6)
  - [auto-data, Scorpio 2.9 24V](https://auto-data.net/en/ford-scorpio-i-gae-gge-2.9i-24v-195hp-8168)
  - [auto-data, Mondeo 2.5 24V](https://www.auto-data.net/en/ford-mondeo-i-hatchback-2.5i-24v-170hp-7735)
  - [encycarpedia, Scorpio Cosworth 24v](https://www.encycarpedia.com/ford/94-scorpio-2-9i-cosworth-24v-sedan)
  - [mustangsandmore EEC-IV codes](https://mustangsandmore.com/ubb/EECIVcodes.html)
  - [The Ranger Station 3-digit codes](https://therangerstation.com/tech_library/3digitcodes.shtml)
  - [fordownersclub thread](https://www.fordownersclub.com/forums/topic/113055-no-startno-crank-pats-flash-code-13-key-not-recognised/)
  - [fordbook.ru Mondeo EEC-IV](https://www.fordbook.ru/en/mondeo/1/engine/fuel/diagnosis-of-fuel-injection-system)
