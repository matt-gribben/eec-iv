# p5a-idle: 1GAA code 0x8E00-0x93FF (idle speed control)

Fragment: [`p5a-idle.toml`](./p5a-idle.toml) (2 tables, 15 curves, 55 scalars, 12 RAM, 2 axes;
loads and reverifies with `check_fragment.sh`: 145 checks pass). Glossary:
[`p5a-idle.glossary.tsv`](./p5a-idle.glossary.tsv) (one new x name). Every address is 1GAA's
unless it says ANY1 or A9L. Labels: FACT = 1GAA code, bytes or a cited 1GAA run; INFERENCE =
reasoned, reason given; UNKNOWN.

Runs (`runs/p5a-idle/`):
- `static`: `function_points` of every curve, `function` on the routines 0x8EB6-0x93E5.
- `xrefs`: readers and writers of the idle RAM.
- `idle`: engine plant, hot start (88 deg C) in P 40 s, brake and drive 15 s, neutral with the
  throttle at 30 % then closed, the dashpot read every 0.25 s; `lookup_details` of every lookup.
- `check` (run with the fragment appended, log copied from the check): the same start, `axis` on
  both tables, `undefined` (none of this package's lookups left).

No pokes, holds or input experiments were needed: every scale below comes from the code's use.

## Method

- **Inline lookups** (FACT, 0x6119-0x6140): `call 0x6119` (byte, signed X), `0x6124` (byte,
  unsigned), `0x619A` (word, unsigned) take four bytes after the call: offset low, then a byte
  whose high nibble picks the base register [0xF0 + nibble] and whose low nibble is the offset's
  high bits, then the input's RAM address. The listing reads these as instructions; every curve
  address and input in the fragment is decoded from those bytes, and each matches the package
  list. `lookup_details` does not decode these inline arguments ("not written in the 10
  instructions before the call"), so the input traces rest on the bytes and the code.
- **Units of air** (FACT arithmetic, INFERENCE unit): the desired air 0x0164 = 2 x (R20 +
  dashpot / 2 + integral / 2 + KAM cell / 2) at 0x95A4-0x95C4, then less the closed-throttle leak
  and x 239 / Bp into `function.isc_flow`, whose X is A9L's 1/4096 lb/min through ANY1
  (INFERENCE, the ledger's own label). So the dashpot word is 1/4096 lb/min, R20 1/2048 lb/min,
  and the idle-air curves Y / 128 lb/min at a multiplier cell of 64. Run idle: curve 69 x cell 64
  / 4 = 1104 = R20 at warm idle in P.
- **Idle speed units** (FACT): idle-speed terms go into R40 in rpm / 8; Dsdrpm = (R40 + base) / 2
  = rpm / 16 (0x92BA-0x92C5), the ledger's `ram.desired_idle`.
- **Filter time constants** (FACT): 0x6203 and 0x620A use dt / (word + dt) with dt in 1/1024 s
  (p2-inputs header), so those words are 1/1024 s; 0x620C takes the gain itself (/ 65536).
- **Timer list** (0xA380-0xA4B5, entries flag + address): flag 0x40 = byte 1/8 s (p1-system's
  0x01D0), 0x80 = byte seconds class (Isctmr 0x0153, A9L seconds), 0x89 = Atmr1 and Atmr3
  (seconds; run idle: Atmr3 40 at 40.6 s), 0x22 = word in 1/1024 s (Tslpip 0x0144). The 1/8 s
  and seconds rates of 0x013C, 0x015A are FACT by run or by p1's run; 0x0368 (flag 0x80) and
  0x036E (flag 0x22) are INFERENCE by class.

## The code

| Code | What it does | Label |
|---|---|---|
| 0x8D4A-0x8EB5 | Idle spark loop (ANY1 0x8E0B). State 0x03DE: 0 part-throttle spark 0x043E; 1 entering (base ramps to the idle spark through 0x620A, gain ramps in over scalar.idle_spark_gain_ramp_time); 2 on: spark = base + (filtered RPM error x gain) >> 16, capped by 0x0448 and floored by scalar.idle_spark_min; 3 leaving: spark word filtered back to 0x043E with gain TP rate x 32768 / scalar.idle_spark_return_tp_rate in [min, max]. Entry: Iscflg > 0 and the desired idle within [0xC580] of the base | FACT (code); run idle: state 2 at idle, 0 with the throttle open; spark 72 in P (zero error), 73 in drive (error 12: 72 + 12 x 7864 / 65536) |
| 0x8EB6-0x8F1B | Gain set-up: drive (R26.6) base scalar.idle_spark_drive, gains by the sign of the filtered error; neutral base scalar.idle_spark_neutral less function.idle_spark_ctntmr; Re9.3 (a self-test step, set at 0x41D7) zero gain | FACT |
| 0x8F1C-0x9015 | Coil dwell model (A9L Calc_dwell): battery-voltage dwell 0x0452 = 8000 / ((Vbat - offset) x slope) ms, less an IDM-fed correction, between min and max, plus the PIP acceleration thresholds. With ign_type 4 (SAW) 0x8F40-0x8F54 jump past it, and its outputs are read only in the TFI-type path behind Red.5 | FACT (code); no effect in 1GAA |
| 0x9016-0x90AB | Update_Idle entry: crank duty function.isc_crank_duty (Rb2 = Y << 8) while cranking and until R25.3; MAF+TP failure fixed duty and speed; road-speed latch Re9.4; ram.idle_low_rpm | FACT |
| 0x90AC-0x92CC | Desired idle speed (adders, filter ram.desnlo, base 91 = 728 rpm in neutral and drive, caps) and feed-forward air R20 = curve(Dsdrpm) x table(Atmr3, ECT) / 4 + adders; Isflag 0x0174 | FACT; run idle: Dsdrpm 45 in P and drive, 0x0174 = 3 in P, 0 in drive |
| 0x92CD-0x931D | RPM error 0x015E = desired x 4 - Rpmx4, filtered into 0x0160 (air) and 0x0162 (spark); R25.3 run-up latch | FACT |
| 0x931E-0x93E4 | Dashpot: filtered TP 0x0166 (rise 0.4 s, fall 1.5 s); throttle open: TP term + function.dashpot_rpm_add, capped by function.dashpot_max_rpm x function.dashpot_max_speed_mult; closed: less function.dashpot_decay a pass; floor function.dashpot_floor at speed (Re9.4) | FACT; run idle: 3323 open, then 2398, 1701, 1331, ... every 0.25 s closed |
| 0x93E5-0x9408 | Loop mode start: dashpot air above scalar.dashpot_loop_hold sets Iscflg -1 | FACT |

## Entries

| Entry | Evidence | Labels |
|---|---|---|
| table.isc_mult_neutral 0xCDA0, table.isc_mult_drive 0xCDCA | one site 0x9263, 7 columns; 0xCDA0 with R3F.2 (neutral) at 0x9258, else 0xCDCA (0x9246); rows function.isc_row_atmr3 (max 1280: 6 rows; 0xCDA0 + 42 = 0xCDCA); columns function.isc_col_ect << 4 (max 96: 7 columns). Run idle: 2422 reads in P/N, 672 in drive; `axis` gives rows [0, 2.5, 5, 10, 20, 30] s exactly (run check); the column normaliser it cannot name (the column is a shifted byte), the code decides it | FACT layout and use; scale 1/64 (64 = 1.0) INFERENCE: the warm cells are all 64 and the curve's lb/min is defined at 64 |
| axis.isc_atmr3, axis.isc_ect | inverted from the normalisers' bytes | INFERENCE (format rule) |
| function.isc_row_atmr3 0xCCD8 | 0x9232, input Atmr3 (ldzbw at 0x922E) | FACT |
| function.isc_col_ect 0xCCEC | 0x9221, input ECT, << 4 | FACT |
| function.isc_air_neutral 0xCE06, function.isc_air_drive 0xCDF4 | 0x924E (neutral) and 0x923C (every pass, replaced in neutral); input R22 = R40 / 2 capped, the value stored as Dsdrpm | FACT; lb/min INFERENCE (air units) |
| function.idle_rpm_ect 0xC0CE, function.idle_rpm_act 0xC0DE | 0x90CA, 0x90D4 into R40 | FACT |
| function.idle_rpm_ctntmr 0xD038 | 0x90E1 with Re8.2; also 0x9FAC (the Ctntmr test's RPM threshold) | FACT; shared with the Ctntmr test code at 0x9FAC (another package's range) |
| function.idle_rpm_start_ect 0xCD36 | 0x9102 while Atmr1 < 5 s | FACT; run idle: 311 reads, last at 5.0 s |
| function.isc_crank_duty 0xCD78 | 0x9032, Rb2 = Y << 8 | FACT; run idle: 78 reads in 0.8 s |
| function.dashpot_decay 0xCD5C | 0x933E, closed throttle | FACT; units INFERENCE (air) |
| function.dashpot_rpm_add 0xCD44 | 0x93AF, input R30 = Rpmx4 - Dsdrpm << 6 (floor 0) | FACT; in A9L a constant (Daspto) here |
| function.dashpot_max_rpm 0xCE26, function.dashpot_max_speed_mult 0xCE42 | 0x9382 (R30), 0x938C (road speed), product >> 7 capped 0x1FD7 | FACT |
| function.dashpot_floor 0xCD84 | 0x93D1, input [0x03D2] - desired x 4; **gated**: Re9.4 needs road speed above [0xCC34] + [0xCC35] = 255 + 0, impossible for a byte | FACT, defined statically (no car, bench or dyno can open the gate with this calibration) |
| function.idle_spark_ctntmr 0xD02C | 0x8EF2, neutral idle spark base less Y | FACT |
| idle spark scalars 0xC572-0xC58A | code above; the gain unit: error in RPM x 4, spark in 1/4 deg, product >> 16, so gain / 65536 deg per rpm | FACT. The package's A9L pairing of 0xC574/0xC576 with A9L's LAMMAX/LAMMIN is a false alignment (A9L 0x44FE-0x450E clamp lambda; 1GAA clamps a filter gain) |
| dwell scalars 0xC00A-0xC013, 0xCE88, 0xCE8A | code above; times x 0xCB73 / 65536 into 2.4 us ticks: a count is 2^-19 s | FACT values and arithmetic; names INFERENCE (A9L Calc_dwell, Ppereng, Poffeng by alignment); no effect with ign_type 4 |
| idle speed and air scalars 0xC004, 0xCBEC, 0xCC34-0xCC84, 0xCCA5-0xCCBA, 0xD450, 0xD4B6-0xD4BA, 0xD784, 0xD840, 0xC592 | code above; A9L names by the aligned listing (Bzzrpm, Bzztm, Tkdtm, Dnac, Dactm, Acppm, Psppm, Dnpows, Isclpd, Delhys, Dasptk, Vtcdsn, Mfmflag/Tfmflag) | FACT for values and use; INFERENCE where the entry says (power-steering role of R27.4, MAF failure bit, fan roles, A/C hold unit) |
| ram.atmr3, ram.road_speed, ram.desnlo, ram.isc_state, ram.isc_rpm_error(_filtered), ram.spark_rpm_error_filtered, ram.idle_spark_mode, ram.dashpot_tp, ram.dashpot_air, ram.idle_low_rpm, ram.lowest_act | writers in each `src`; run idle values | FACT; ram.dashpot_air's unit INFERENCE |

Notable findings:
- **Heated windscreen in neutral raises the target to 1400 rpm** ([0xC004] = 175 x 8; FACT from
  0x910C-0x9126). A9L's same scalar equals its base, so has no effect there.
- **Desired idle 728 rpm** (base 91 x 8), Dsdrpm 45 = 720 rpm after the halving; the same base in
  drive ([0xCC58] = [0xCC5A] = 91), capped at 1104 rpm of adders in drive after 1 s.
- **Idle spark 18 deg** in both ranges with about 0.1-0.12 deg per rpm of error; the gain ramps in
  over 5 s.
- **Crank duty 99.2 %** at every start ECT, held until the engine is within 500 rpm of the target.
- **Fixed failure duty** 35 % and 800 rpm with both MAF and TP failed.
- The A/C, power-steering, high-fan, fan and cold-air adders are all 0 in 1GAA except the A/C
  idle air (0.24 lb/min).

## Blockers

None of the 72 rows is left undefined. Open items, each labelled in its entry:

1. **UNKNOWN: which switch drives port 0x092F bit 1** (Rc7.7, read by the cold-air adders when
   scalar.cold_idle_port_enable is not 0; 0 in 1GAA). Tried: the debounce code 0x4BCF-0x4C08
   (it is port 0x092F bit 1 read back into Rc7.7) and the ledger's signals (no 0x092F bit 1).
2. **INFERENCE: the role of the IDM-measured time 0x0456** that feeds the dwell correction
   (scalar.dwell_correction_band). Written by the IDM handler at 0x44B9 (p1-system's range); the
   dwell path does not run in 1GAA, so no run can show it.
3. **INFERENCE: lb/min** for every air value (the ledger's isc_flow X label carries through).
4. **INFERENCE: seconds for 0x0368** (A/C-off timer, scalar.ac_off_delay = 0) and 1/1024 s for
   0x036E (fan-on timer, scalar.fan_idle_air_delay = 0), by timer-list class; both scalars are 0,
   so the unit changes nothing in 1GAA.
5. **Gated in the plant**: the A/C adders (no A/C switch wired for this strategy in
   `[plant.inputs] switches`), the heated-windscreen terms, the self-test idle step (Re4.3,
   Re9.3) and the MAF+TP failure branch were not run; all are defined from the code.
   function.dashpot_floor cannot be reached by any vehicle with this calibration.

## Shared with other packages

- `ram.atmr3` (0x015A) and `ram.road_speed` (0x00A9): defined here; also read by fuel (Atmr3 in
  the injector trim, `axis.atmr3_trim`) and the gearbox and limiter code (Ra9). Other packages
  should reference these ids.
- References to other packages' RAM (in `src` text only, not as ids): p3a-fuel's `ram.tp_rate`
  (0x025C, scalar.idle_spark_return_tp_rate), p2-inputs' `ram.tp` (0x00A4), `ram.tp_closed`
  (0x00CC) and `ram.isc_duty` (0x00B2), and the heated-windscreen request Re6.0/Re6.1.
- `function.idle_rpm_ctntmr` (0xD038) is also read at 0x9FAC by the Ctntmr test.
- `scalar.fan_enable` (0xCCA5) and `scalar.high_fan_enable` (0xCCAA) are also read by the fan logic
  0x9E0D-0x9F13 (another package's range): that package should reference these ids.
- `ram.isc_rpm_error_filtered` (0x0160) and `ram.isc_state` (0x0174) are read by the ISC
  integrator and the desired-air sum at 0x94D4 and 0x9560 (p5b's range, presumably).
