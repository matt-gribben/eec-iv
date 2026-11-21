# A9L tuning tables, live-cursor sources, fuel equation and idle-air (ISC) loop

Scope: the main calibration tables and functions of the A9L strategy (GUFB, 1989-93 Mustang 5.0 SFI-MA), described the way tuning software shows them, plus what an emulator needs to put a live cursor on the cell in use. Also the fuel equation in physical units and the ISC control loop, for a free-running engine model.

Sources:
- `emulator/testdata/A9L_lst.txt` (cited by CPU address).
- ROM `research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin`. File offset = CPU − 0x2000. Every value below was read from these bytes.
- Builds on `engine-sim-a9l.md` (PIP, RPM, sensors, HSO, Fuelpw/Pwoff) and `../04-memory-map/a9l-calibration-addresses.md` (Cloud's addresses).

Labels:
- **FACT**: read from code or ROM bytes, address given.
- **INFERENCE**: deduced, with the reason given.
- **UNKNOWN**: not established.

Notation:
- "fn XXXX" is a function (X/Y pairs, X descending, linear interpolation).
- "8.8" means an index with the integer part in the high byte and the fraction in the low byte. "4.4" is the byte equivalent.
- RPM inputs to functions are Rpmx4 (0xAE = RPM × 4).
- Load inputs are Load (0x25C), with 32768 = 1.0.
- ECT/ACT inputs are signed bytes in 2 °F units (0xB0/0xB1).

---

## 0. Summary

### 0.1 Key results

1. **2-D lookup** (UTabLookUp 0x36EA, FACT):
   - Cell = `base + row × ncols + col`, with row = R33, col = R31 and ncols = R34. Storage is row-major and **row 0 is the lowest breakpoint**. There is no header and no "last row first" ordering, which contradicts the Cloud/Lawrance note in the calibration-addresses file.
   - The interpolation is bilinear.
   - **To place a live cursor, hook PC 0x36EA**: R38 = table address, R31.R30 = column (8.8), R33.R32 = row (8.8). See §1.
2. **Main-table axes** (FACT):
   - RPM normaliser fn8CDE puts the columns at **500, 700, 900, 1100, 1300, 1500, 2000, 2500, 3000, 4000 RPM**.
   - Load normaliser fn8CFA puts the rows at **Load 0.05, 0.10, 0.20, 0.30, 0.40, 0.50, 0.60, 0.75**. The listing comment ".05,.15,.23,…" is wrong.
3. **Units** (FACT chain, INFERENCE where noted):
   - **Load** = per-cylinder air charge ÷ (a full cylinder of standard air).
   - **AM** (0xA2) = lb/min × 1024.
   - One **MAF count** = 0.011642 lb/min = **0.3168 kg/h**. Cloud's kg/h column is right; SAD's "÷4" is not.
   - **Injector slopes**: low 26.10 lb/h, high **19.64 lb/h**, which fits stock 19 lb/h injectors.
   - Stoichiometric constant **14.64** (0x117C/65536).
   - All four fit together only with these units. See §4.
4. **Part-throttle spark** comes from **three 8-row × 10-column tables blended by a lugging timer**: 9574 + (95C4·BPsea + 9614·BPalt − 9574)·Lugtmr/32.
   - Above 1600 RPM almost any load arms the timer, so **95C4 is the table actually in use when cruising** (after 4 s). 9574 is in use at low RPM and at light load. See §2.
5. **ISC works in airflow units** (1/4096 lb/min).
   - The **ISC transfer function fn9256** maps desired bypass air to duty. It is the calibrated valve flow curve (§6.4).
   - The RPM loop is **integral only**, with ±25 RPM deadband, plus a fast **spark-based proportional term** (Spkmul).

### 0.2 Summary table

"Hook PC" is the call instruction. At PC 0x36EA every table's indices are in R30-R33 (8.8).

| Name | Address | Dims (rows×cols), cell | Engineering units | Column axis (input → normaliser) | Row axis (input → normaliser) | Hook PC | Used when |
|---|---|---|---|---|---|---|---|
| Base PT spark | 0x9574 | 8×10, u8 | ° BTDC = cell/4 | Rpmx4 → fn8CDE (8.8) | Load → fn8CFA (8.8) | 573E | Part throttle (not CT, not WOT, not crank/Undsp) |
| LOM spark, sea level | 0x95C4 | 8×10, u8 | cell/4 ° | same | same | 56FA | Same; weight Lugtmr/32 × fn98EE(BP)/128 |
| LOM spark, altitude | 0x9614 | 8×10, u8 | cell/4 ° | same | same | 5717 | Same; weight Lugtmr/32 × fn94F8(BP)/128 (0 at sea level) |
| EGR spark adder | 0x9664 | 8×10, u8 | cell/4 ° × Egract(0x16E)/64 | same | same | 576E | Part throttle |
| MFA spark adder | 0x96B4 | 3×4, s8 | cell/4 ° × BP × Mfamul | Rpmx4 → fn8D46 | Load → fn8D32 | 57A3 | MFA (economy) mode only (Mfamul = 0 otherwise) |
| Torque-reduction spark | 0x96C0 | 8×10, u8 | cell/4 ° subtracted | Rpmx4 → fn8CDE | Load → fn8CFA | 5613 | When Mph×[9448] < RPM/2 (stationary, or RPM above 510 × MPH); all zero in A9L |
| PT spark vs ECT/load | 0x9710 | 8×7, s8 | cell/4 ° | ECT → fn9488 | Load → fn8CFA | 57D1 | Part throttle |
| Base open-loop λ ("base fuel A/F") | 0x9BF0 | 8×10, u8 | λ = cell/128; A/F = 14.64·cell/128 | ECT → fn8CD2 (4.4) | **Perload** (0x260) → fn8D16 (4.4) | 4557 | Open loop only (Olflg Ree.2) |
| Startup enrichment | 0x9C40 | 8×10, u8 | Δλ = −cell/128 | ECT → fn8CD2 (4.4) | Atmr1 (0xC8, s) → fn8C90 (4.4) | 4593 | Open loop only |
| Injector timing (end of injection) | 0x9160 | 8×10, u8 | crank ° = cell × 4 | Rpmx4 → fn8CDE >> 4 (4.4) | Load → fn9148 (4.4) | 4D58 | Running, sequential |
| MAF backflow correction | 0x9BA0 | 8×10, u8 | multiplier = cell/128 | Rpmx4 → fn8CDE | Load → fn8CB2 | 3ED2 | Always (per-PIP air charge) |
| Failed-MAF air (TP OK) | 0x9102 | 7×10, u8 | air/cylinder = cell × 2⁻¹⁷ lb (3.46 mg) | Rpmx4 → fn8CDE | TP − TPS_Min → fn90C6 | 3ABC | MAF failed only |
| Accel enrichment | 0x91CB | 7×8, u8 | cell × 546/131072 lb/min of fuel at multipliers 1.0 (code chain FACT; the lb/min unit INFERENCE, see §3.2) | Tar (0x29E) → fn8C9E (4.4) | ECT → fn8CA8 (4.4) | 4F44 | Tar > Aetar (20) |
| MFA fuel | 0x9069 | 8×10, u8 | λ multiplier = 1 + cell/128 × Mult_bp311/128 × Mfamul/128 (FACT, trace-4.md §5); all 128 | Rpmx4 → fn8CDE | Perload → fn8D16 <<4 | 4659 | MFA mode only |
| ISC air multiplier vs ECT/time | 0x9366 | 6×7, u8 | multiplier (see §6.2) | ECT → fn924C <<4 | Atmr3 (0x14D, s) → fn9AFC | 5AA5 | Running, idle logic |
| Transient-fuel tables | 0x9D38, 0x9CE8 | 8×10, u8 | 9D38: time constant, cell × Mteftc / (2 Kft) s (FACT, arithmetic and run); 9CE8: surface-fuel mass, cell × Mteisf / 2 counts of 2⁻¹⁶ lb (code chain FACT; the lb unit INFERENCE). See §3.2 | ECT → fn8CD2 | Load → fn8CFA >> 4 | 4FD9, 4FEF | Running |
| HEGO bias / amplitude / delay | 0x9DC8 / 0x9DA8 / 0x9D88 | ×4 cols | closed-loop parameters | Rpmx4 → fn9B10 (emission RPM scale) | Load → fn8CFA | 4391 / 43B2 / 43C6 | Closed loop |

| Key function | Address | Input | Output units |
|---|---|---|---|
| WOT spark vs RPM | 0x9504 (word) | Rpmx4 | cell/4 ° |
| WOT spark adders vs BP / ECT / ACT | 0x9528 / 0x9532 / 0x9540 | Bp / ECT / ACT | cell/4 ° (signed) |
| Closed-throttle spark vs RPM / ECT | 0x94AC (word, signed) / 0x94C0 | Rpmx4 / ECT | cell/4 ° |
| PT spark vs ACT | 0x94EE | ACT | cell/4 ° (signed) |
| LOM load threshold | 0x94DA (word) | Rpmx4 | Load |
| WOT fuel multiplier | 0x9B80 (word) | Rpmx4 | λ × cell/128 |
| Neutral closed-throttle fuel multiplier | 0x9B6C | Rpmx4 | λ × cell/128 |
| OL fuel multiplier vs ACT | 0x9B48 | ACT | base λ × cell/64 |
| Decel fuel-cut multiplier | 0x9DE8 (word) | Rpmx4 | fuel × cell/128 |
| Cranking PW vs ECT | 0x987A (word) | ECT | 2⁻¹⁸ s (3.815 µs) |
| Injector offset vs VBAT | 0x9B30 | Vbat×16 | 31.25 µs |
| Injector breakpoint | 0x922C (word) | Vbat×16 | 2⁻³⁰ lb per injection |
| Peak load vs RPM | 0x9C90 (word) | Rpmx4 | Load |
| Desired idle air, neutral / drive | 0x939C / 0x9390 | desired RPM/16 | ×M/2 → 1/4096 lb/min (§6) |
| ISC transfer | 0x9256 (word) | desired bypass air (1/4096 lb/min) | Iscdty, 0x8000 = 100 % |
| ECT/ACT transfer | 0x8DB0 | counts/4 | 2 °F (see engine-sim §6.1) |
| MAF transfer | 0x8DE2 (word) | Vmaf (V × 4096) | 0.011642 lb/min (§4.1) |

---

## 1. How tables are looked up, and how to place a live cursor

### 1.1 The lookup routines

- **FACT** (UTabLookUp 36EA-371E):
  - Inputs: R30/R31 = column (fraction/integer), R32/R33 = row, R34 = number of columns, R38 = table base.
  - It computes `p = R38 + R34·R33 + R31` and reads `[p]` and `[p+1]`. It interpolates them with R30, then does the same for `[p+R34]` and `[p+R34+1]`, then interpolates the two results with R32.
  - Result: R3B, rounded (+0x80 at 374A); R3A holds the fraction.
- **FACT**:
  - UTabLu16 (36DB) takes **4.4 byte indices** in R30/R32, shifts them left 4 into 8.8, and jumps to 36EA.
  - STabLookup (36E7) sets Tblsflg (signed cells) and falls into 36EA.
  - So **PC 0x36EA is hit exactly once per 2-D lookup, with 8.8 indices in R30-R33**.
- **FACT**: the 1-D function routines are:
  - UUbyteLu 35B7 (and the signed variants 35AC/35B1/35B4): byte pairs (X, Y), X descending. The search loop re-enters 35B7.
  - UUWordLu 360C (and 3601/3606): word pairs. The search loop re-enters 360C.
  - When the search ends (PC **0x35CA** for byte, **0x361F** for word):
    - R32 = address of the upper bracketing pair;
    - the lower pair is at R32+2 (byte) or R32+4 (word);
    - R34 = the input (before it is modified at 35D6/362B).
- **FACT** (Do_MAF 2DC7): the MAF curve has its own search. Maf_ptr (**0x32E**, RAM) keeps the address of the current segment between PIPs.

### 1.2 Cursor recipe for the emulator

1. **Recommended: hook PC 0x36EA.**
   - Table = R38 (word). Ignore R38 < 0x100: the adaptive-fuel code at 49DE/49F1 points R38 at register pairs 0x3C/0x40.
   - Columns = R34 (low byte).
   - Column position = R31 + R30/256. Row position = R33 + R32/256.
   - The four cells in use are `[R33][R31]`, `[R33][R31+1]`, `[R33+1][R31]` and `[R33+1][R31+1]`.
   - Keep the last hit per table and show it as the live cursor. Also show the "used when" condition from §0.2, because a table may not have been consulted for a while.
2. **For functions**: hook 0x35CA and 0x361F. Map R32 to the function that contains it, using the address list in §0.2.
3. **Do not use RAM 0xA6/0xA8** (Nrmces/Nrmrld) as the cursor.
   - **FACT**: they are scratch registers. Load_Calc (3EB2/3EC1) and Update_advance (55DE/55ED) write 8.8 RPM/load into them.
   - **FACT**: but in the same background pass they are overwritten with other normalisers by:
     - the HEGO tables, Sub11 4371/4380 (fn9B10 emission RPM scale);
     - the adaptive fuel, 4749-4795 and 4976/4985;
     - the transient fuel, 4FB6/4FC8 (ECT 4.4 and load 4.4);
     - the EGR, 52B7/52C6.
4. **Alternative, without hooks**: recompute the indices from RAM with the normaliser functions in §1.3.
   - Inputs: Rpmx4 0xAE, Load 0x25C, Perload 0x260, ECT 0xB0, ACT 0xB1, Atmr1 0xC8, Atmr3 0x14D, Tar 0x29E, TP 0xAA, TPS_Min 0x126.
   - **INFERENCE**: this matches the strategy to within one background pass. Load and RPM change between the lookup and the read.

### 1.3 Normaliser functions (axis breakpoints)

All FACT from ROM bytes. Between breakpoints the index is linear in the input, so intermediate rows and columns sit at evenly spaced input values within each segment.

| Normaliser | Address | Input | Breakpoints (input → index) | Axis labels |
|---|---|---|---|---|
| Rpmscale | 0x8CDE (word, 8.8) | Rpmx4 | 2000→0, 6000→5, 12000→8, ≥16000→9 | **500, 700, 900, 1100, 1300, 1500, 2000, 2500, 3000, 4000 RPM** |
| Ldscale (spark/EGR) | 0x8CFA (word, 8.8) | Load | 1638→0, 3277→1, 19661→6, ≥24576→7 | **Load 0.05, 0.10, 0.20, 0.30, 0.40, 0.50, 0.60, 0.75** |
| Emm_lscale (MAF backflow) | 0x8CB2 (word, 8.8) | Load | identical bytes to 0x8CFA | same as above |
| Inj_lt_scl (inj. timing) | 0x9148 (word, 4.4) | Load | 1638→0, 3277→1, 19661→6, 24576→7 | same as above |
| Fn072A (base fuel) | 0x8D16 (word, 4.4) | **Perload** | 2458→0, 4915→1, 13107→3, 22938→5, ≥29491→7 | **Perload 0.075, 0.15, 0.275, 0.40, 0.55, 0.70, 0.80, 0.90** |
| Ectflscale (fuel) | 0x8CD2 (s8 → 4.4) | ECT (2 °F); a weighted ECT/ACT blend with weight [9AB3]/[9AB4] = 0, so pure ECT | −15→0, 120→9 | **−30, 0, 30, 60, 90, 120, 150, 180, 210, 240 °F** |
| Fn018 (startup time) | 0x8C90 (u8 → 4.4) | Atmr1 (s since crank exit) | 0→0, 6→2, 10→3, 15→4, 45→7 | **0, 3, 6, 10, 15, 25, 35, 45 s** |
| fn9488 (PT spark ECT) | 0x9488 (word, 8.8) | ECT (sign-extended) | 30→0, 53→3, 98→4, 105→5, 115→6 | 60, 75, 91, 106, 196, 210, 230 °F |
| fn8D46 / fn8D32 (MFA spark) | word | Rpmx4 / Load | 3600→0, 8000→3 / 6062→0, 9339→1, 17039→2 | 900, 1267, 1633, 2000 RPM / Load 0.185, 0.285, 0.52 |
| fn90C6 (failed MAF) | 0x90C6 (word, 8.8) | TPS_Raw − TPS_Min (counts × 64) | 0→0, 6400→2, 32000→6 | 0, 50, 100, 200, 300, 400, 500 A/D counts above closed |
| fn8C9E (accel) | 0x8C9E (u8, 4.4) | Tar | 34→0, 244→7 | Tar 34, 64, 94, 124, 154, 184, 214, 244 |
| fn8CA8 (accel) | 0x8CA8 (s8, 4.4) | ECT | −25→0, 125→6 | −50, 0, 50, 100, 150, 200, 250 °F |
| fn924C (ISC) | 0x924C (s8, ×16 → 8.8) | ECT | −25→0, 125→6 | −50, 0, 50, 100, 150, 200, 250 °F |
| fn9AFC (ISC) | 0x9AFC (word, 8.8) | Atmr3 (s) | 0→0, 5→2, 10→3, 30→5 | 0, 2.5, 5, 10, 20, 30 s |

**FACT**: several labels in the listing's comments are wrong.
- The 9BF0 comment gives rows ".05, .15, .30 …"; the rows come from fn8D16 above.
- The 91CB comment gives rows "−30, 0, 30, 50, 100, 150, 200" and columns "15…125 deg/s". The real axes are in the table above. Tar's physical unit is UNKNOWN (engine-sim §6.7).

---

## 2. Spark

### 2.1 How Saf (0xC2, ° × 4) is built (Update_advance 55C3-580E, FACT)

| Mode | Condition | Saf |
|---|---|---|
| Crank / underspeed | Cranking or Undsp (55C3-55CC) | **0x28 = 10° fixed** |
| Closed throttle | Cl_thrtl (Rd0.7) | `(fn94C0(ECT) + fn94AC(Rpmx4) + [9432] − kicker − idle subtractor − R18) × Spkmul/128` |
| WOT | Apt.0 (WOT) | `fn9504(Rpmx4) + fn9528(Bp) + fn9532(ECT) + fn9540(ACT) + [943A] − R18` |
| Part throttle | otherwise | see below |

Part throttle (56EC-57F4):

```
LOM  = T95C4·fn98EE(Bp)/128 + T9614·fn94F8(Bp)/128      (fn98EE = 128, fn94F8 = 0 at Bp ≥ 222)
base = T9574 + (LOM − T9574) · Lugtmr/32                   (Lugtmr 0x145, stops counting at ≥ 32, 1/8 s units; LUGTIM [943F] = 32)
Saf  = [ base + T9664·Egract/64 + T96B4·Mult_bp311·Mfamul/128² + T9710(ECT,load)
         + fn94EE(ACT) − R18 ] · [943E]/128 + [9434]     ([943E] = 128, [9434] = 0)
Saf −= fn980D(MPH) if Hspflg                              (all zero in A9L)
```

- R18 = T96C0 (torque reduction, all zeros). FACT (5600-5603, `jc` skips when Mph×[9448] ≥ RPM/2): it is looked up only when Mph×255 < RPM/2, i.e. stationary or RPM above 510 × MPH.
- **FACT** (5827-5846): Lugtmr counts up (1/8 s) while Load > fn94DA(RPM) and stops at 32 (4 s). When Load ≤ fn94DA it is **cleared at once**, because [9440] bit 0 = 1. WOT returns before this test, so Lugtmr keeps counting at WOT.
- fn94DA, the LOM load threshold:

  | RPM | Load threshold |
  |---|---|
  | ≥ 1600 | 0.02 |
  | 1100-1500 | 0.13 |
  | 0 | 0.35 |

- **INFERENCE**: during normal driving above 1600 RPM, Lugtmr is always armed. So **95C4 (sea-level LOM) is the part-throttle table in use** after 4 s. 9574 is in use below about 1500 RPM at light load, and for 4 s after any light-load moment. In A9L the three tables are almost identical (grids below). This can be checked in the emulator: Lugtmr (0x145) should reach 32 within 4 s at part throttle above 1600 RPM.
- **Naming**: Cloud calls 9574 "base", 95C4 "altitude base" and 9614 "limp". The listing's comments contradict each other. The code gives 9574 = base, 95C4 = load-management (LOM) sea level, 9614 = LOM altitude. That is INFERENCE from the BP functions: 95C4 is weighted by fn98EE, which is 128 at sea level; 9614 by fn94F8, which is 128 at altitude.
- **FACT**: Saf is recomputed only when Newsa (R28.2) is set. That happens when a PIP schedules spark (2B48/2C0A), i.e. every running background pass.
- Total advance is Saftot (0x29A) = Saf + per-cylinder Spkadv + Tipret, clipped to 0-45° (engine-sim §5.5).
- **Cursor for a spark display**: show 9574 and 95C4 together with blend weight Lugtmr/32 (RAM 0x145), plus the mode from the table above.

### 2.2 Decoded part-throttle spark tables (° BTDC = cell/4, FACT from ROM)

Rows run from row 0 (top) upward in address. Each table is 80 bytes, row-major.

**0x9574 base (Cloud 0x7574):**

| Load \ RPM | 500 | 700 | 900 | 1100 | 1300 | 1500 | 2000 | 2500 | 3000 | 4000 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.05 | 28 | 28 | 28 | 31 | 33 | 34 | 34 | 34 | 34 | 34 |
| 0.10 | 28 | 28 | 28 | 31 | 33 | 34 | 34 | 34 | 28 | 28 |
| 0.20 | 28 | 28 | 33 | 36 | 36 | 37 | 38 | 38 | 28 | 28 |
| 0.30 | 25 | 26 | 28 | 29 | 32 | 32 | 38 | 40 | 28 | 28 |
| 0.40 | 20 | 21 | 25 | 28 | 31 | 32 | 33 | 34 | 28 | 28 |
| 0.50 | 15 | 15 | 16 | 16 | 18 | 20 | 23 | 27 | 27 | 27 |
| 0.60 | 8 | 10 | 10 | 11 | 13 | 15 | 21 | 21 | 21 | 21 |
| 0.75 | 8 | 8 | 9 | 10 | 12 | 14 | 18 | 21 | 21 | 21 |

**0x95C4 LOM sea level (the table in use when cruising above 1600 RPM):**

| Load \ RPM | 500 | 700 | 900 | 1100 | 1300 | 1500 | 2000 | 2500 | 3000 | 4000 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.05 | 28 | 28 | 28 | 31 | 33 | 34 | 34 | 34 | 34 | 34 |
| 0.10 | 28 | 28 | 28 | 32 | 34 | 35 | 35 | 34 | 28 | 28 |
| 0.20 | 28 | 28 | 33 | 37 | 37 | 38 | 38 | 38 | 28 | 28 |
| 0.30 | 25 | 26 | 30 | 37 | 38 | 36 | 36 | 38 | 28 | 28 |
| 0.40 | 20 | 21 | 25 | 32 | 34 | 34 | 33 | 32 | 28 | 28 |
| 0.50 | 15 | 16 | 16 | 16 | 18 | 20 | 26 | 27 | 27 | 27 |
| 0.60 | 8 | 8 | 9 | 10 | 11 | 14 | 21 | 21 | 21 | 21 |
| 0.75 | 8 | 8 | 9 | 10 | 11 | 13 | 21 | 21 | 21 | 21 |

**0x9614 LOM altitude:**

| Load \ RPM | 500 | 700 | 900 | 1100 | 1300 | 1500 | 2000 | 2500 | 3000 | 4000 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.05 | 28 | 28 | 28 | 31 | 33 | 34 | 34 | 34 | 34 | 34 |
| 0.10 | 28 | 28 | 28 | 31 | 33 | 34 | 34 | 34 | 34 | 34 |
| 0.20 | 25 | 26 | 30.5 | 33.5 | 35 | 36.5 | 38 | 38 | 38 | 38 |
| 0.30 | 20 | 21 | 20 | 24 | 31 | 32 | 33 | 33 | 33 | 33 |
| 0.40 | 14 | 14 | 14 | 14 | 16 | 21 | 27 | 27 | 27 | 27 |
| 0.50 | 8 | 9 | 10 | 11 | 13 | 17 | 22 | 22 | 22 | 22 |
| 0.60 | 6.5 | 8 | 9 | 10 | 12 | 14 | 18 | 18 | 18 | 18 |
| 0.75 | 6.5 | 6.5 | 9 | 10 | 12 | 14 | 18 | 18 | 18 | 18 |

**0x9664 EGR spark adder** (cell/4 ° per Egract/64):
- Loads 0.05-0.40: 0 at 500-700 RPM, 12° from 900 RPM up.
- Load 0.50: 0, 0, 0, 5.5, 5.5, 8, 12, 12, 12, 12.
- Loads 0.60 and 0.75: 0.

**0x9710 PT spark vs ECT × load** (8 rows × 7 columns, signed; column ECT 60/75/91/106/196/210/230 °F):
- +3° (col 0) at loads 0.30-0.40, +5° at loads ≥ 0.50.
- −4° (col 6) at loads ≥ 0.40.
- −1° / −2° (col 5) at loads 0.60 / 0.75.
- Everything else is 0.

### 2.3 Spark functions (FACT, ROM bytes; ° = Y/4, signed where shown)

| Function | X → Y breakpoints |
|---|---|
| WOT vs RPM 0x9504 (Cloud 0x7504) | ≤ 1000 RPM 8°; 1800 18.5°; 2150 21.5°; 2600 22.5°; 3500 22°; ≥ 5000 26° |
| WOT vs Bp 0x9528 | Bp ≥ 222 (27.75 inHg): 0; ≤ 212 (26.5): +4°; Bp 0: +12° |
| WOT vs ECT 0x9532 | ≥ 246 °F −4°; 236 °F −2°; 120-200 °F 0; ≤ 86 °F +3° |
| WOT vs ACT 0x9540 | ≥ 240 °F −6°; ≤ 150 °F 0 |
| PT vs ACT 0x94EE | ≥ 190 °F −2°; ≤ 160 °F 0 |
| CT vs RPM 0x94AC (word, signed) | ≥ 400 RPM 31°; ≤ 175 RPM 0 (linear between) |
| CT vs ECT 0x94C0 | ≥ 36 °F 0; ≤ 0 °F +3° |
| CT vs BP 0x94CE, idle subtractor 0x954E, WOT adder [943A], CT adder [9432] | all 0 |
| Kicker time vs Tcstrt 0x9568 | 30 s for start ECT 70-90 °F, else 0. Above 1050 RPM (Hcsdq), the CT BP term fn94CE is subtracted while Atmr1 is below this time (5664 `jc` skips once Atmr1 ≥ it). That term is 0, so there is no effect in A9L |
| Spkmul (closed-throttle multiplier, 0x156) | set by the ISC logic: fn92F2 (neutral) or fn92D6 (drive) vs RPM error, fn92CE vs dashpot. See §6.5 |

At warm neutral idle on target, closed-throttle spark = 31° × 83/128 ≈ **20°** (INFERENCE from fn94AC and fn92F2 at zero error).

---

## 3. Fuel tables and functions

### 3.1 Open-loop λ (Sub13 452C-46E7, FACT)

```
b   = T9BF0(ECT, Perload)                      4.4 indices, cell/128 = λ
a   = fn9B48(ACT)                              64 = 1.0  (Cloud 0x7B48 "÷64")
s   = T9C40(ECT, Atmr1)                        startup enrichment
X   = b·a − 64·s                               (= 64·(b − s) when a = 64)
m   = 128, or fn9B80(RPM) at WOT, or fn9B6C(RPM) if Nflg (closed throttle and neutral),
      or fn9B54 (closed-throttle O/L, before EGO is warm), or the lugging fns 982A/9846, or MFA
      or fn9B6C × Numpr[8FE1]/128 (= 123/128) if Nflg and CtLow 56 °F < Tcstrt < Cthin and Atmr1 < Olmtd1 (38 s)  (45F9-4626)
Lambse = X·m/32 · Lammul/256 · Olflmult/256    (Olflmult [97BA] = 0xFF; Lammul nominal 0x100)
Lambse1 = Lambse2 (0x20A/0x20C), 32768 = λ 1.0
```

- **FACT**: the arithmetic gives **λ = (b·a/64 − s)/128 × m/128**.
- **INFERENCE** (warm, a = 64, m = 128): base cell 128 = λ 1.00, so **A/F = 14.64·cell/128**. Cloud's "÷8 A/F" is only a rough approximation.
- **FACT**: this runs only while Olflg (Ree.2) = 1. In closed loop, Lambse comes from the EGO integrator (Calc_Fuel_ratio 42C6).
- **FACT**: Perload (0x260) = Load × 32768 / Peak_load. Peak_load (0x25E) = fn9C90(Rpmx4) × Bp/239. [9A80] = 0, so the division is done.
  - fn9C90: 1000 RPM 0.675; 2000 RPM 0.725; 3500 RPM 0.855; 5000 RPM 0.79.

**0x9BF0 decoded as λ (rows Perload, columns ECT °F):**

| Perload \ ECT | −30 | 0 | 30 | 60 | 90 | 120 | 150 | 180 | 210 | 240 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.075 | 1.117 | 1.117 | 1.102 | 1.078 | 1.039 | 1.023 | 1.000 | 0.953 | 0.953 | 0.953 |
| 0.15 | 1.102 | 1.102 | 1.062 | 1.039 | 1.031 | 1.023 | 1.000 | 0.953 | 0.953 | 0.953 |
| 0.275 | 0.883 | 0.891 | 0.891 | 0.898 | 0.906 | 0.922 | 0.922 | 0.953 | 0.953 | 0.898 |
| 0.40 | 0.852 | 0.898 | 0.898 | 0.898 | 0.930 | 0.953 | 0.953 | 1.000 | 1.000 | 0.922 |
| 0.55 | 0.797 | 0.867 | 0.891 | 0.898 | 0.930 | 0.930 | 0.953 | 1.000 | 1.000 | 0.938 |
| 0.70 | 0.758 | 0.758 | 0.844 | 0.844 | 0.867 | 0.898 | 0.883 | 0.891 | 0.852 | 0.852 |
| 0.80 | 0.703 | 0.703 | 0.797 | 0.797 | 0.820 | 0.844 | 0.859 | 0.859 | 0.852 | 0.844 |
| 0.90 | 0.656 | 0.656 | 0.781 | 0.781 | 0.797 | 0.820 | 0.844 | 0.844 | 0.844 | 0.844 |

**The same table as A/F (14.64·cell/128):**

| Perload \ ECT | −30 | 0 | 30 | 60 | 90 | 120 | 150 | 180 | 210 | 240 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.075 | 16.4 | 16.4 | 16.1 | 15.8 | 15.2 | 15.0 | 14.6 | 14.0 | 14.0 | 14.0 |
| 0.15 | 16.1 | 16.1 | 15.6 | 15.2 | 15.1 | 15.0 | 14.6 | 14.0 | 14.0 | 14.0 |
| 0.275 | 12.9 | 13.0 | 13.0 | 13.2 | 13.3 | 13.5 | 13.5 | 14.0 | 14.0 | 13.2 |
| 0.40 | 12.5 | 13.2 | 13.2 | 13.2 | 13.6 | 14.0 | 14.0 | 14.6 | 14.6 | 13.5 |
| 0.55 | 11.7 | 12.7 | 13.0 | 13.2 | 13.6 | 13.6 | 14.0 | 14.6 | 14.6 | 13.7 |
| 0.70 | 11.1 | 11.1 | 12.4 | 12.4 | 12.7 | 13.2 | 12.9 | 13.0 | 12.5 | 12.5 |
| 0.80 | 10.3 | 10.3 | 11.7 | 11.7 | 12.0 | 12.4 | 12.6 | 12.6 | 12.5 | 12.4 |
| 0.90 | 9.6 | 9.6 | 11.4 | 11.4 | 11.7 | 12.0 | 12.4 | 12.4 | 12.4 | 12.4 |

**0x9C40 startup enrichment, Δλ (subtracted), rows Atmr1 s, columns ECT °F:**

| Atmr1 \ ECT | −30 | 0 | 30 | 60 | 90 | 120 | 150 | 180 | 210 | 240 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 0.211 | 0.258 | 0.188 | 0.117 | 0.117 | 0.117 | 0.117 | 0.086 | 0.117 | 0.211 |
| 3 | 0.180 | 0.227 | 0.164 | 0.117 | 0.117 | 0.117 | 0.117 | 0.102 | 0.117 | 0.180 |
| 6 | 0.172 | 0.172 | 0.148 | 0.117 | 0.117 | 0.117 | 0.117 | 0.094 | 0.117 | 0.172 |
| 10 | 0.141 | 0.133 | 0.133 | 0.117 | 0.117 | 0.117 | 0.117 | 0.078 | 0.117 | 0.141 |
| 15 | 0.102 | 0.102 | 0.094 | 0.086 | 0.078 | 0.086 | 0.086 | 0.070 | 0.086 | 0.102 |
| 25 | 0.078 | 0.094 | 0.070 | 0.062 | 0.062 | 0.078 | 0.078 | 0.055 | 0.062 | 0.078 |
| 35 | 0.062 | 0.078 | 0.055 | 0.031 | 0.023 | 0.055 | 0.055 | 0.016 | 0.031 | 0.062 |
| 45 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

### 3.2 Fuel functions (FACT, ROM bytes)

| Function | Values |
|---|---|
| OL mult vs ACT 0x9B48 (64 = 1.0) | ACT ≥ 76 °F 1.0; 0 °F 0.81; ≤ −40 °F 0.64 (richer). (Corrected 2026-11-19: the middle breakpoint is raw X = 0, i.e. 0 °F at 2 °F per count, not 32 °F; checked by `emulator/tests/tables_a9l.rs`.) |
| WOT mult 0x9B80 (128 = 1.0, multiplies λ) | ≤ 0 RPM 1.0; 1600 RPM 0.906; 2400 0.969; 3200 0.945; 3800 0.977; 4400 0.953; ≥ 6000 0.945 |
| Neutral CT mult 0x9B6C, CT O/L 0x9B54, lugging altitude 0x9846 | all 1.0 (128) in A9L |
| Lugging sea level 0x982A (128 = 1.0) | 1.0, except 1.20 (154) from 750 to 1200 RPM (Rpmx4 3000-4800); used only with Ldflg, whose ECT window (Ldel 127 > Ldeh 110) is empty in every GUFB member (FACT, `a9l-definition/trace-4.md` section 6) |
| MFA 0x9069 | all 128, which the code adds to 1.0 (×2 at full Mfamul, clamped at 255/128): MFA mode only, which the stock calibration blocks (FACT, `a9l-definition/trace-4.md` section 5) |
| Decel fuel-cut 0x9DE8 | 0 (cut) above 1100 RPM, 128 below 1075 RPM. Used only when Declflg's conditions hold (4E6C-4EE7) |
| Cranking PW vs ECT 0x987A (word, 2⁻¹⁸ s) | ≥ 180 °F 2.00 ms; 150 °F 2.30; 70 °F 5.70; 40 °F 10.5; 20 °F 14.1; 0 °F 21.9; ≤ −20 °F 38.8 ms (before Pwoff). Times Bp/239 and fn9862(Crktmr)/16384 (= 1.0) |
| Under-RPM mult 0x989E | 64 = 1.0 at every ECT |
| Injector offset 0x9B30 (Cloud 0x7B30), Pwofs × 31.25 µs | Vbat 14 V: 0.906 ms; 13 V: 1.0; 12 V: 1.156; 11 V: 1.406; 10 V: 1.688; 9 V: 2.03; 8 V: 2.59; 7 V: 3.53; ≤ 5.5 V: 7.5 ms |
| Injector breakpoint 0x922C | 8160 (constant) = 2⁻³⁰ lb × 8160 = **3.447 mg per injection** |
| Accel enrichment vs TP 0x91C1 (input (TP − TPS_Min)>>8 = A/D counts/4) | 128 at closed; 122 at 200 counts above closed; 38 at 452; 0 above 852 counts |

**Injector timing 0x9160** (crank ° of end of injection = cell × 4; Injref [8FFA] = 1 = end):

| Load \ RPM | 500-1300 | 1500 | 2000 | 2500 | 3000 | 4000 |
|---|---|---|---|---|---|---|
| 0.05-0.30 | 352 | 352 | 352 | 352 | 352 | 352 |
| 0.40 | 352 | 380 | 400 | 400 | 400 | 400 |
| 0.50 | 380 | 380 | 420 | 420 | 464 | 464 |
| 0.60, 0.75 | 420 | 420 | 420 | 464 | 464 | 464 |

- **FACT** (4D5B-4D85): Injdly (0x180) = filtered (cell × 256 × Idkmul/0x8000 + Inj_dly), so **the high byte of Injdly ≈ cell**.
- **FACT**: Cintsw [8FDE] = 0 and Idlflg alternatives are off.

**Accel enrichment 0x91CB** (cell; output Aefuel 0x18C):

| ECT °F \ Tar | 34 | 64 | 94 | 124 | 154 | 184 | 214 | 244 |
|---|---|---|---|---|---|---|---|---|
| −50 | 84 | 92 | 104 | 112 | 124 | 136 | 156 | 224 |
| 0 | 48 | 56 | 64 | 72 | 104 | 120 | 152 | 220 |
| 50 | 20 | 32 | 40 | 48 | 66 | 84 | 108 | 180 |
| 100 | 16 | 20 | 24 | 32 | 50 | 68 | 102 | 136 |
| 150 | 8 | 8 | 12 | 18 | 32 | 50 | 72 | 116 |
| 200 | 6 | 6 | 8 | 12 | 18 | 32 | 48 | 80 |
| 250 | 6 | 6 | 8 | 12 | 18 | 32 | 48 | 72 |

- **FACT** (4F44-4F88): Aefuel = cell × fn91C1(TP) × fn8DA6(Bp) × 8 × Gaclmult (0x33) × 0x222 (immediate; the listing's "Egrper" label at 4F84 is wrong).
- **FACT** (Sub29 50CA-50E9, run accel/base: cell 6 gives Aefuel 5): Aefuel is added as Aefuel/2 to the fuel word, beside the surface-fuel term Eftr × Meftra (or Meftrd) / 128.
- **INFERENCE** (unit): one cell count is 546/131072 lb/min of fuel with the TP and BP multipliers at 1.0 (Gaclmult 51), if Fuelflow is 1/8192 lb/min (§4.2). Ledger `table.accel_enrichment`; evidence `a9l-definition/trace-2.md` B7, B8.
- **Transient fuel** (ledger `table.tf_surface_fuel`, `table.tf_time_constant`; `a9l-definition/trace-2.md` B10): the surface-fuel target is cell 9CE8 × Mteisf / 2 counts of 2⁻¹⁶ lb (code FACT, lb unit INFERENCE: 6.9 mg per cell at Mteisf 2); Aisf moves toward it with time constant cell 9D38 × Mteftc / (2 Kft) s (FACT: arithmetic and the doubled-cell run), 0.104 s per cell in A9L (Mteftc 16, Kft 77).

### 3.3 Sensor transfer functions (already decoded)

- ECT/ACT 0x8DB0 and MAF 0x8DE2: see `engine-sim-a9l.md` §6.1-6.2.
- MAF Y is now resolved to **0.011642 lb/min (0.3168 kg/h) per count** (§4.1).
- BAP 0x8C78: engine-sim §6.5.

---

## 4. Air charge, Load and the fuel equation

### 4.1 Air-path units (FACT chain; physical units INFERENCE)

1. **Maf (0x250)** = Y from fn8DE2, recomputed every PIP rising edge (290F → 2D37).
2. **Amint (0x32A)** integrates `Maf_avg × Intm / 128` (2E25-2E56), with Intm = IO ticks (2.4 µs) since the previous PIP. Maf_pip is set on every PIP (2909), so each integration covers one PIP period. With 8 PIPs per 720°, that is **one cylinder intake**.
3. **Archi (0x256)** = Amint × Archcor/128 + Archli, capped at Air37 = fn9204 = 43621 (2D56-2D70).
   - Archcor = T9BA0, the MAF backflow table (up to 1.047 at low RPM and high load).
   - Archli = leakage = Archlk [9018] = 0.
4. **Archfg (0x258)** = Archi through a two-speed manifold-filling filter. Fkarch 0x3333 slow, Fkarc1 0x4000 fast, switch at Filfrc 0x11A; [93B0] = 1 enables it (2D77-2DBE).
5. **Archg (0x252)** = Archfg each background pass, when the MAF is valid (3A6E).
6. **Load (0x25C)** = Archg × 8192 / Engdisp, with Engdisp [901A] = 6986 (4061-406F). **AM (0xA2)** = Archg × Rpmx4 / 16384 (3EE8-3F04), then the FAM idle limiter and a floor of MINAM [9E74] = 512 (403A).

| Quantity | Unit (INFERENCE) | Why |
|---|---|---|
| Archg | **2⁻²⁴ lb of air per cylinder event** | Load = 1.0 (32768) ⇔ Archg = 4·Engdisp = 27944 = 0.7555 g/cylinder. 4942 cm³/8 of standard air (1.225 g/L) = 0.7567 g (0.2 % off). Engdisp is then the total displacement's air mass in 2⁻¹⁹ lb |
| Load | fraction of a full cylinder of standard air (≈ VE at standard density); 32768 = 1.0 | as above |
| AM | **lb/min × 1024** | AM = Archg × (events/min) / 2¹⁴ |
| Maf Y | **0.011642 lb/min = 0.31683 kg/h** per count | steady state Archg = Y·T/128 with T = 25·10⁶/Rpmx4 ticks, so AM = 11.92·Y |
| MINAM 512 | 0.5 lb/min | equals AM at the MAF table floor Y = 43 (11.92 × 43 = 512.6) |

**Independent check, the fuel chain** (§4.2): with AM = lb/min × 1024, every constant in the PW chain is an exact power of two:
- the injector slope unit is 2⁻²¹ lb/s;
- Bgful is in 2⁻¹⁸ s;
- the breakpoint is in 2⁻³⁰ lb;
- 0x117C = 2¹⁶/14.64.

The resulting high slope is 19.64 lb/h, which fits the stock 19 lb/h injectors. With the "÷4 kg/h" MAF reading, the same code would imply a 15.5 lb/h injector and a 0.596 g "full cylinder" (0.97 g/L). **Conclusion (INFERENCE, strong): ROM MAF units are 0.3168 kg/h per count.** This settles the open question in engine-sim §6.2: Cloud's kg/h column is right.

### 4.2 Pulse-width equation (Calc_Fuel 4AD7 → Sub19/20 4B5B-4C67, Sub4 2E5B; FACT)

Background, per bank (R16 = 0 or 2):

1. **Base fuel flow** (Sub21 4C68): `F = ((AM × 0x117C) / Lambse) × Kamrf × 32` (32-bit).
   - Kamrf (0x7B4/0x7B6) nominal 0x100 = 1.0. KOER writes 0x100 at 7C57.
   - 0x117C/0x10000 = 1/14.64, so `F = 2¹⁴ × AM/(14.64·λ)`.
2. **Transient fuel**: F += Aeftrff:Aeftrffl (0x3A2/0x3A4, [R76+28]/[R76+2a]) (Sub22).
3. **Multiplier** (Sub23): `F' = F × R14 / 256`, where R14 = R40 × R38 (4B99):
   - R40 = 0x80 normally, or fn9DE8(RPM) during decel fuel-cut;
   - R38 = 0x40, or fn989E(ECT) while Undsp.
   
   Nominal R14 = 0x2000, so F' = 32·F.
4. **Fuelflow** (0x234/0x236) = F' >> 16 = **fuel flow in 1/8192 lb/min**.
5. **Lbmf_inj** (0x196/0x198) = Fuelflow × 4096 / Rpmx4 = **fuel per injection in 2⁻²⁵ lb (13.5 µg)**.
6. **Two-slope injector model**:
   - BP = fn922C(Vbat) × Rpmx4 / 2 (32-bit).
   - If F' > BP:

     `Bgful = sub18((BP>>4)/Low_slope) + sub18(((F'−BP)>>4)/Hi_slope)`

     otherwise:

     `Bgful = sub18((F'>>4)/Low_slope)`

   - `sub18(q) = 0x8000·q / (2·Rpmx4)` (4A9E: [9AAC]·2<<6 / (InJPP × Cyl_wrap × PIPsC × Rpmx4 >> 5)).
7. **Bgful** (0x394/0x396) is in **2⁻¹⁸ s (3.815 µs)**.
   - Sub4 (2E92) at each PIP: **Fuelpw = Bgful × 0xCB73 >> 16**, in 4.8 µs units, because 2⁻¹⁸ s / 4.8 µs = 0.79473 = 0xCB73/65536.
   - With Ffulflg set (MAF good, no fail modes), Sub4 instead uses `Archfg × Ffulm / Archg_bg + Ffulc`. This rescales the background PW by the newest PIP's air charge.
8. **HSO**: OFF = ON + 2·Fuelpw + Pwoff ticks. Pwoff = fn9B30(Vbat) × 31.25 µs (engine-sim §5.3).

Physical form (INFERENCE from the units above; below breakpoint replace s_high by s_low and drop the first term):

```
m_air  [lb per cylinder event] = Archg · 2^-24
m_fuel [lb per injection]      = AM/1024 / (14.64 · λ) / Rpmx4      (λ = Lambse/32768, × Kamrf/256 × R14/0x2000)
PW_eff = m_bp/s_low + (m_fuel − m_bp)/s_high        (m_fuel > m_bp)
PW     = PW_eff + Pwofs · 31.25 µs
s_low  = Low_slope [901C] = 15204 · 2^-21 lb/s = 26.10 lb/h = 3.289 g/s
s_high = Hi_slope  [901E] = 11442 · 2^-21 lb/s = 19.64 lb/h = 2.475 g/s
m_bp   = 8160 · 2^-30 lb = 3.447 mg   →  PW_bp = 1.048 ms
```

**For the simulator** (delivered fuel per pulse from the measured HSO width, inverting the ECU's own model):
- `PWe = (t_off − t_on)·2.4 µs − Pwofs·31.25 µs`
- `m = 3.289 g/s · PWe` if PWe ≤ 1.048 ms, else `m = 3.447 mg + 2.475 g/s · (PWe − 1.048 ms)`

A real 19 lb/h injector at 39 psi is close to the high slope.

**Worked example** (integer re-implementation of the code, warm idle, λ = 1, 14 V):

| Step | Value |
|---|---|
| Inputs | 672 RPM (Rpmx4 2688, T 9300 ticks); Maf Y = 59 (0.75 V) |
| Air charge | Archg = 4286 (116 mg/cylinder), Load = 5025 (0.153), AM = 703 (0.687 lb/min, 18.7 kg/h) |
| Fuel flow | Fuelflow = 384 = 0.0469 lb/min (= 0.687/14.64 ✓) |
| Fuel per injection | 7.9 mg, above the 3.45 mg breakpoint |
| Pulse width | Bgful = 743 (2.834 ms); Fuelpw = 590 (2.832 ms) |
| Offset | Pwofs = 29 (0.906 ms) |
| Total | **PW ≈ 3.74 ms** |

Cranking (4AD9-4B2C): Bgful = fn987A(ECT) × Bp/239 × fn9862(Crktmr)/16384, then the same conversion. **FACT** (4ADC): cranking with WOT set skips the lookup and leaves Bgful = 0 (clear-flood). Not traced yet: whether an offset-only pulse is still sent.

---

## 5. Idle speed target

### 5.1 Desired RPM (Update_Idle 593F-5B2D, FACT)

```
R40 (RPM/8) = fn8DC4(ECT) + fn8DD4(ACT) + fn955A(Ctntmr) [if Ctnflg]
            + Bzzrpm (8) [if Atmr1 ≤ Bzztm 80 s]
            + fn92C0(Tcstrt) [if Atmr1 ≤ Tkdtm 25 s]
R40 = filtered down (Desnlo 0x164, rises instantly) + Nubase [904A] = 84 (672 RPM)
      + Dnac 3 (24 RPM) if A/C
      (in drive, clipped to Isclpd 103 = 824 RPM after Atmr3 > 2 s)
Dsdrpm (0x166, byte) = R40/2 = desired RPM / 16
```

- **FACT** (5A01): for TRLOAD = 3 (A9L manual) the "neutral" branch (Nubase, fn939C) is always taken, even with Dndsup set.
- Adders, as RPM:

  | Function | Values |
  |---|---|
  | fn8DC4 (ECT) | ≥ 220 °F +48; 180-206 °F 0; 110-160 °F +72; ≤ −26 °F +328 |
  | fn8DD4 (ACT) | ≥ 226 °F +72; 200 °F +48; ≤ 176 °F 0 |
  | fn955A (Ctntmr) | +64 at 0; 0 from 5 to 220; +72 at 255 |
  | fn92C0 (Tcstrt, start ECT) | ≤ 0 °F +152; 20-50 °F +48; **76 °F +432**; 100 °F +48; falling to 0 at 254 °F |

  - **FACT** for fn92C0's breakpoints (X in 2 °F units, Y × 8 RPM): 127→0, 50→6, 38→54, 25→6, 10→6, 0→19.
- **For a display**: desired RPM = Dsdrpm × 16, in RAM 0x166.

---

## 6. ISC (idle air) control loop (Update_Idle 58B0-5EC3, FACT unless marked)

### 6.1 Units

- **Desmaf (0x158)**, Daspot (0x15C), Ipsibr (0x154) and the fn9256 input are all in **1/4096 lb/min**.
  - **INFERENCE**: in failed-MAF mode, Archg = (T9102 + Debyma_fm × 32/Rpmx4) × 128 × Bp/239 (3AC2-3AEF). With Archg in 2⁻²⁴ lb, that makes Debyma_fm (the desired bypass air) 2⁻¹² lb/min per count. Cloud's "Dashpot clip ÷4096 lb/min" agrees.
- AM is lb/min × 1024. Fam (0x15E) is lb/min × 2048 (Load_Calc compares Fam/2 with AM).

### 6.2 Desired airflow (feed-forward)

```
A   = fn939C(Dsdrpm)  [neutral; fn9390 drive]            u8
M   = T9366(ECT via fn924C, Atmr3 via fn9AFC)             u8
R20 = A·M/4 + Acppm (102, A/C) + Psppm (0) + HW adder
Desmaf = 2·R20 + Daspot + Ipsibr + KAM_isc[Isflag]       (5CAC-5CBF)
bypass = max(0, Desmaf) + fn9286(Rpmx4) − Ithbma          (5CC3-5CE7)
Debyma_fm (0x262) = max(bypass, Debycp 205)
X   = bypass · 239/Bp, min Debycp                         (altitude: more duty for the same mass)
Iscdty (0xB8) = fn9256(X) · fn929A(Load)/128, max 0x8000  (5E18-5E4B)
```

- Ithbma [902E] = 2253 = **0.55 lb/min**: the air the strategy assumes leaks past the closed throttle plate. Bypass air is the desired total minus this.
- fn9286 adds 2048 (0.5 lb/min) below 350 RPM, 942 at 450 RPM, and 0 above 600 RPM.
- KAM_isc is at 0x7E4 + 2·Isflag. Isflag bit 0 = A/C, bit 1 = neutral, so there are four learned cells.
- fn929A = 128 (×1.0) at all loads. The listing's "crank PW multiplier" comment at 5E2E is wrong; Cloud's 0x729A label inherits that error.
- Desired idle air:
  - fn939C (neutral): A = 96 at 42 (672 RPM), 250 at 122 (1952 RPM), 0 at 0.
  - fn9390 (drive): 96/141/202/255 at 672/1008/1504/1952 RPM.
- Multiplier T9366 (M; warm and after 30 s, M = 64):

| Atmr3 s \ ECT °F | −50 | 0 | 50 | 100 | 150 | 200 | 250 |
|---|---|---|---|---|---|---|---|
| 0 | 166 | 128 | 102 | 90 | 77 | 72 | 68 |
| 2.5 | 166 | 128 | 102 | 83 | 77 | 72 | 68 |
| 5 | 166 | 154 | 102 | 77 | 74 | 72 | 68 |
| 10 | 154 | 144 | 90 | 70 | 74 | 72 | 68 |
| 20 | 134 | 122 | 83 | 70 | 74 | 72 | 68 |
| 30 | 109 | 102 | 83 | 70 | 64 | 64 | 64 |

- **Warm neutral idle check** (integer arithmetic):
  - Desmaf = 2·(96·64/4) = 3072 = **0.75 lb/min (20.4 kg/h)**. The MAF example in §4.2 (0.687 lb/min) fits this.
  - bypass = 3072 − 2253 = 819 (0.20 lb/min).
  - Iscdty = 11390 = **34.8 % duty**.

### 6.3 Output

- **FACT** (3417-342D, 1 ms): a delta-sigma accumulator. Ifreq (0xB7) −= Iscdty_hi; on borrow, add 0x80 and turn ISC on. Duty = Iscdty_hi/128.
- **FACT** (58D6-58FB), cranking: Iscdty = fn935A(Tcstrt) << 8, i.e. **60 %** at start ECT ≥ 180 °F and **99 %** at ≤ 160 °F. It is 0 if no PIP for > 2 s (Tslpip > 0x800).
- **FACT**: in MAF + TP failure mode, Iscdty = [9424] = 0x4666 (55 %).

### 6.4 ISC transfer function fn9256: the valve's calibrated flow curve

**FACT** (ROM bytes). X = desired bypass air (sea-level-corrected); Y = Iscdty (0x8000 = 100 %). Read backwards, it is the bypass flow the strategy expects the valve to pass at each duty:

| Duty | Bypass air X (counts) | lb/min | kg/h |
|---|---|---|---|
| 10.0 % | 0 | 0 | 0 |
| 28.0 % | 492 | 0.120 | 3.3 |
| 39.0 % | 1024 | 0.250 | 6.8 |
| 50.0 % | 2048 | 0.500 | 13.6 |
| 57.5 % | 3072 | 0.750 | 20.4 |
| 71.0 % | 6144 | 1.500 | 40.8 |
| 80.0 % | 8090 | 1.975 | 53.8 |
| 85.0 % | 8684 | 2.120 | 57.7 |
| 95.0 % | 9462 | 2.310 | 62.9 |
| 100 % | ≥ 9626 | 2.350 | 64.0 |

**Plant-model suggestion** (INFERENCE):
- Total idle air = throttle-plate leak + ISC valve flow.
- Valve flow = this curve, scaled by Bp/239 and interpolated linearly between points.
- Throttle-plate leak ≈ Ithbma = 0.55 lb/min at closed throttle. The strategy's failed-MAF table T9102 (cell × 3.46 mg per cylinder, rows = TP counts above closed, columns = RPM) gives a TP- and RPM-dependent throttle model. At closed throttle it gives 90 mg/cyl at 500 RPM (0.40 lb/min) and 73 mg/cyl at 700 RPM (0.45 lb/min). The ECU itself uses it, with bypass air added, when the MAF fails.
- **UNKNOWN**: the real valve's flow characteristic. The table is what the calibration assumes.

### 6.5 Closed-loop RPM control

Iscflg (0x157) modes, from 5BB7-5C6E:

| Iscflg | Condition | Effect |
|---|---|---|
| 0 | Throttle not closed | Integral frozen; Nlast = RPM; Spkmul = 127 |
| −1 (0xFF) | Closed throttle and any of: Daspot ≠ 0; MPH > Minmph (8); in gear (Dndsup, TRLOAD 3); or within Isctm (4 s) of an RPM jump > Ndif | Integral frozen; Spkmul = fn92CE(Daspot/64): 0.65 at 0 → 0.99 at ≥ 384 |
| 1 | Closed throttle, neutral, stopped, Daspot = 0, RPM ≤ desired + Rpmctl (150 RPM) | **RPM closed loop + KAM learning** |
| 2 | As 1, but RPM > desired + 150 and steady for 4 s | Integral active, no KAM learning |

When Iscflg > 0 (5CE9-5DED):
- Error e = desired − actual, in Rpmx4 units.
- **Spark (fast proportional term)**: Spkmul = fn92F2(e) in neutral or fn92D6(e) in drive, applied to closed-throttle spark.
  - fn92F2: e ≥ +110 RPM → 124/128; 0 → 83/128; ≤ −60 RPM → 62/128.
  - fn92D6: ≥ +25 RPM → 127; 0 → 96; ≤ −20 RPM → 70.
  - **INFERENCE**: with the 31° closed-throttle base, that is about 0.09° per RPM of error in neutral, applied every background pass.
- **Air (integral only)**, every fn930E = 5 background passes, when |e| > Rpmded (100 = 25 RPM):
  - `Ipsibr += sign(e) · Kpsi · fn92B2(N_byte) · |e| / 2^18`
  - Kpsi = 126 in all four cases [9022-9028].
  - fn92B2 gain vs RPM: 255 below 496 RPM, 64 at 656-688 RPM, 192 above 896 RPM.
  - Ipsibr is clamped to ±1638 (±0.40 lb/min).
  - At the target RPM: **0.123 counts (3·10⁻⁵ lb/min) per RPM of error per update**. For example, 100 RPM low gives +12 counts.
  - There is no proportional air term.
- **KAM learning** (5E4E-5EBE): in mode 1 only, with Isctmr ≥ Updisc (1 s), Hcamfg = 0 (no temporary adders) and Ibgpsi ≥ Updatm (3). Each such pass moves KAM_isc[Isflag] one count toward Ipsibr and Ipsibr one count toward 0. Limits: Psibrn/Psibrm.
- **Background-loop period** (measured 2026-11-21, [io-timing.md §8.3](./io-timing.md#83-background-pass-against-rpm)): the emulator's median pass is 20.7 ms at idle, 27.9 ms at 2000 RPM and 53.8 ms at 5000 RPM (FACT, runs); recounted with the Software Manual's instruction times it is about 27 ms at idle (INFERENCE). The integrator and dashpot decay step per pass, not per unit time (filters use Bg_timer, but these do not). The period on a real module rests on silicon instruction times (UNKNOWN; io-timing.md §12.1).

### 6.6 Dashpot / throttle follower

**Throttle open** (5B76-5BAD):
- Daspot = (Dstpbr − TPS_Min − Delhys) × Dasptk·4/65536 + Daspto.
  - Dstpbr is filtered TP. Delhys = 13 counts; Dasptk = 0xF5C3; Daspto = 205.
  - That is **0.06 lb/min per TP A/D count** above closed + 13 counts.
- Clipped to fn9346(RPM): ≤ 500 RPM 0.12 lb/min; 1500 RPM 1.0 lb/min; ≥ 2000 RPM 1.6 lb/min.
- The air is added straight into Desmaf, so the ISC valve opens with the throttle. **INFERENCE**: this is a throttle follower.

**Throttle closed** (5B4F-5B74): each pass, Daspot −= fn932A(Daspot), to a floor of 0.

| Daspot | Decrement per pass |
|---|---|
| ≥ 3072 (0.75 lb/min) | 256 |
| 2662 | 184 |
| 1843 | 29 |
| 1434 | 8 |
| ~254 | 12 |
| 0 | 14 |

- If vehicle speed has risen above Dasmph + Dasmhyst (17 MPH) and has not dropped to ≤ 13 MPH (Flg_dasmnq), decay stops at Dasmin [8EA4] = 384 (0.094 lb/min).
- While Daspot ≠ 0, Iscflg = −1. RPM closed loop starts only after the dashpot has fully decayed.

---

## 7. Cloud address check (Cloud address + 0x2000 = CPU)

| Cloud | CPU | Verdict |
|---|---|---|
| Base spark 0x7574 | 0x9574 | FACT: base PT spark (5739) |
| Altitude base spark 0x75C4 | 0x95C4 | FACT address; role is LOM sea-level spark (§2.1) |
| Limp spark 0x7614 | 0x9614 | FACT address; role is LOM altitude spark |
| Base fuel 0x7BF0 | 0x9BF0 | FACT; open-loop λ, rows Perload |
| Startup fuel 0x7C40 | 0x9C40 | FACT; Δλ subtracted |
| Injector timing 0x7160 | 0x9160 | FACT; ×4 crank ° |
| Accel enrichment 0x71CB | 0x91CB | FACT; 7 rows × 8 columns |
| EEC load scaling 0x6C62 | — | 0x8C62 is inside the shift-light function. The real load normaliser is 0x8CB2 (Cloud's "0x6CB2" alias) or 0x8CFA |
| MAF 0x6DE2 | 0x8DE2 | FACT; Y unit 0.3168 kg/h (§4.1), not ÷4 |
| WOT spark 0x7504/0x7532/0x7540, Spark vs ACT 0x74EE, Spark vs BP 0x7528 | 0x95xx/0x94EE | FACT |
| WOT fuel mult 0x7B80 | 0x9B80 | FACT (applied only at WOT) |
| OL mult vs ACT 0x7B48 | 0x9B48 | FACT (64 = 1.0) |
| Crank fuel PW mult 0x729A | 0x929A | **Wrong**: that is the ISC duty multiplier vs Load. The crank PW multiplier vs time is 0x9862 |
| Cranking PW vs ECT 0x787A | 0x987A | FACT; unit 2⁻¹⁸ s, not exactly 1/256 ms (2.4 % difference) |
| OL fuel mult vs RPM 0x7DE8 | 0x9DE8 | Used only as the decel fuel-cut multiplier |
| Max dashpot clip 0x7346, dashpot decrement 0x732A | 0x9346 / 0x932A | FACT; 1/4096 lb/min |
| Injector offset 0x7B30 | 0x9B30 | FACT |

## 8. Surprises and open questions

**Surprises**
- **Spark tables**: 95C4, not 9574, is the part-throttle spark table in use above 1600 RPM (LOM timer).
- **Axis labels**: the listing's axis comments (load rows ".05, .15, .23…", A/F rows, accel-enrichment axes) disagree with the normaliser functions.
- **Nrmces/Nrmrld (0xA6/0xA8)**: scratch registers, rewritten by five routines per pass. They are not a usable cursor source.
- **Injectors**: a two-slope (low 26.1 / high 19.6 lb/h) injector model with a 3.45 mg breakpoint. The fuel arithmetic is all binary-scaled once AM = lb/min × 1024.
- **ISC**: works entirely in mass-airflow units, with an explicit valve flow curve and an assumed throttle-plate leak of 0.55 lb/min. The RPM loop is a slow integral plus fast idle-spark modulation (Spkmul).
- **Built-in throttle-air model**: the strategy contains a full TP × RPM air model (T9102), used if the MAF fails.

**Open questions (UNKNOWN)**
- Background-loop period on a real module, which sets the ISC integral and dashpot-decay rates per second (the emulator's and the recounted figures are in §6.5 and io-timing.md §8.3).
- The lb/min and lb units of accel enrichment and surface fuel rest on Fuelflow = 1/8192 lb/min (INFERENCE, §4.2); the code chains themselves are traced (§3.2).
- Tar's physical meaning (it sets the accel-enrichment columns).
- Real ISC valve and throttle flow, as opposed to the calibration's assumptions.
