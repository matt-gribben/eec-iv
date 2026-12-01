# p3b-fuel: 1GAA 0x7400-0x7FFF (open-loop λ modes, HEGO limit cycle, adaptive learning, transient fuel)

Fragment: [`p3b-fuel.toml`](./p3b-fuel.toml) (loads and reverifies with `check_fragment.sh`).
Glossary: no new axis or curve names (Load, RPM, Perload, ECT, Vehicle speed, |Bias| ÷ amplitude
and Adaptive row are defined already), so [`p3b-fuel.glossary.tsv`](./p3b-fuel.glossary.tsv) is
empty. Labels: FACT = 1GAA code, bytes or a cited run; INFERENCE = reasoned (reason given);
UNKNOWN. Runs (in `runs/p3b-fuel/`, each with its log):

| Run | What it shows |
|---|---|
| `points` | the ROM pairs and cells of every lookup (static reads) |
| `xrefs` | writers and readers of the inputs 0x00A9, 0x0279, 0x0318, 0x0348, 0x0140, 0x009C ... |
| `probe_warm_ol` | EXPERIMENT (tuner's edit): hot, dyno 3000 rpm WOT 35-40 s after the crank; Lambse1 26880 = 32768 x 105/128 (WOT curve Y 105); every cell of 0xC8B8 +8 gives +1680 = 8 x 256 x 105/128 |
| `probe_hego` | EXPERIMENT: hot, dyno 1500 rpm 10 %, 75 s, closed loop; lookup_details of the HEGO tables and curves; 0xCA28 +8 moves the bias word 0x0318 5 -> 13; 0xC9C8 doubled moves the expected-PIP byte 0x026C 37 -> 60 |
| `adptmr_rate` | 0x0140 counts 1 a second (9, 11, 13, 15 at 2 s steps) |
| `undefined_city_drive`, `undefined_zero_to_sixty` | the two routines (lever in place of gears) then `undefined`: with the fragment appended (a private copy of the ledger) no lookup returning into 0x7380-0x8080 is left undefined (85 and 79 others remain, other packages') |

The inline lookup calls (0x6119 byte X signed, 0x6124 byte, 0x619A word) carry four argument
bytes: the function offset with its base register in the top nibble (0 Rf0, 4 Rf4, 6 Rf6,
8 Rf8, A Rfa) and the input address. FACT (every call's bytes decoded; each agrees with the run's
`lookup_details`).

## The code

**Open-loop λ, two paths (0x7386).** With Wrmego (Ref.2) and R26.2 (warm) the warm path 0x741A
runs: λ = mode multiplier x table 0xC8B8 (rows fn 0xC7DC of Perload, columns fn 0xC7C4 of RPM)
x fn 0xC870 (ECT) x fn 0xC7F4 (ACT) x Lammul x [0xC514], normalised to product / 2^28 (0x7452-
0x747A) and written to both banks. Otherwise the cold path (the ledger's 0xC958 less 0xC908).
FACT (code; run probe_warm_ol).

**The mode multiplier, subroutine 0x754C** (both paths): the counter test (Re1.5) fn 0xCCC4 of
Load; the speed limiter (Re7.2) fn 0xC89E of vehicle speed; lugging (Re9.1) (fn 0xC838 x fn
0xD4D8 + fn 0xC854 x fn 0xCF6E) / 128; closed throttle fn 0xC800 of RPM or the constants
0xC50E-0xC510 (by drive/neutral, warm, start window); WOT fn 0xC818 of RPM; else 128. FACT (code);
the 1/128 scale FACT by run probe_warm_ol for the WOT curve and the shared byte.

**HEGO limit cycle 0x76AE-0x7843** (A9L Sub11, aligned from 0x76FB): rows fn 0xC20C (Load),
columns fn 0xC9A8 (RPM); bias 0xCA28 (signed, x fn 0xC8AC of speed into 0x0318), amplitude
0xCA08, delay 0xC9C8 (bank 1) / 0xC9E8 (bank 2). Against A9L: the bias count is a quarter of A9L's
(16 x amplitude - |bias| for A9L's 4 x amplitude - |bias|; curves' input 32 x |bias| / amplitude
for 128 x); the four curves 0xC2A0/AA/B8/C2 are A9L's fn8D6E/78/86/90 byte for byte. FACT (code,
run probe_hego: input 6 with bias 5 and amplitude 26; Enpip 37 and 60 as computed).

**Adaptive learning 0x7C03-0x7E25** and **Kamrf 0x7E26-0x7F1A** (A9L 0x4729-0x4A9D aligned):
cell index = row (fn 0xC20C) x 10 + column (fn 0xC238), the map 0xCB90 (negative = borrow, positive
= 2 x passes per step), KAM cells 0x078C (bank 1) and 0x07E2 (bank 2), Kamrf = bilinear of the four
cells + 128. The census's two `?` rows (calls 0x7ED0 and 0x7EE3) are this bilinear lookup on a 2 x 2
copy of the KAM cells in registers R3C-R3F and R40-R43 (`ldw R38,40` / `ldw R38,3c` pass RAM
addresses): not calibration. They are defined as `ram.kamrf1`, `ram.kamrf2` and the two KAM cell
arrays. FACT (code).

**Transient fuel 0x7F32-0x807B** (A9L 0x4F8D-0x50C7 aligned): start delay, temperature blend,
target = 0xCA98 cell x [0xC543] / 2, time constant cell x fn 0xCB38 (RPM), DFSO reset, first-pass
initialisation. FACT (code).

## Entries

| Entry | Addr | Code | Label and reason |
|---|---|---|---|
| ram.perload | 0x0348 | writer 0x6E09; readers 0x73A0, 0x7426, 0x71BD | FACT; name and scale A9L's through ANY1 (INFERENCE) |
| ram.vehicle_speed | 0x00A9 | high byte of 0x00A8 (0x6B66), VSS period 0x6B3F | FACT; mph A9L's (INFERENCE) |
| ram.rpm_byte | 0x0279 | 0x6CD3-0x6CE1 RPM x 4 / 64 | FACT (run probe_hego 93 at 5992) |
| ram.hego_bias | 0x0318 | 0x76D2; 0x7D26 centres the adaptive window on 0x8000 + 4 x it | FACT, 1/8192 λ from the code's own conversion |
| ram.kamrf1, kamrf2 | 0x0704, 0x0706 | 0x7EE9-0x7EF5; x fuel at 0x7A39 | FACT; names A9L's |
| ram.adaptive_cells_1, _2 | 0x078C, 0x07E2 | 0x7D87-0x7E20, 0x7E56-0x7EBE | FACT; 81 bytes (largest index 80) |
| function.hego_load_norm | 0xC20C | 0x7863, 0x7C60, 0x7E6C on Load | FACT (run) |
| function.hego_rpm_norm | 0xC9A8 | 0x7859 on RPM x 4 | FACT (run) |
| function.hego_ramp_mult | 0xC2A0 | 0x7726 on R1C | FACT; x scale INFERENCE (ratio of the tables' λ) |
| function.hego_jump_mult | 0xC2AA | 0x77C4 | as above |
| function.hego_jump_mult_bias | 0xC2B8 | 0x77B9 | as above |
| function.hego_delay_mult | 0xC2C2 | 0x7823; 16 = 1.0 by the code | FACT (run: Enpip 37, 60) |
| function.hego_bias_speed_mult | 0xC8AC | 0x76C4 | FACT; flat 1.0 |
| function.ct_lambda_mult | 0xC800 | 0x75B8 | FACT; flat 1.0 |
| function.wot_lambda_mult | 0xC818 | 0x7601 | FACT (run probe_warm_ol) |
| function.lug_lambda_mult_sea / _alt | 0xC838 / 0xC854 | 0x756A / 0x7583 | FACT code; GATED (below); name INFERENCE (A9L's Ldflg = lugging) |
| function.speed_limit_lambda_mult | 0xC89E | 0x755E | FACT code; GATED |
| function.count_test_lambda_mult | 0xCCC4 | 0x7552 | FACT code; GATED; name INFERENCE |
| function.ol_warm_rpm_norm / perload_norm | 0xC7C4 / 0xC7DC | 0x741C / 0x7426 | FACT (run: column 0.988, row 7.0) |
| function.ol_warm_ect_mult | 0xC870 | 0x743E | FACT (normalisation arithmetic); flat |
| function.tf_tau_rpm_mult | 0xCB38 | 0x7F78 on the RPM byte | FACT; y scale A9L's Mteftc 1/32 (INFERENCE) |
| function.undsp_fuel_ect_mult | 0xCB46 | 0x7936 only in underspeed, else 64 | FACT |
| table.ol_lambda_warm | 0xC8B8 | UTabLookUp 0x7438, 10 x 8 | FACT (run probe_warm_ol: 1/128 λ) |
| table.hego_bias | 0xCA28 | STabLookup 0x76BE, 4 x 8 | FACT (1/8192 λ from 0x7D26; run probe_hego) |
| table.hego_amplitude | 0xCA08 | 0x76E7 | FACT code; 1/512 λ INFERENCE (A9L's measured unit through the arithmetic) |
| table.hego_delay_1 / _2 | 0xC9C8 / 0xC9E8 | 0x76F9 by bank | FACT (run: a quarter revolution a count) |
| table.adaptive_cell_map | 0xCB90 | indexed reads 0x7CA5, 0x7DAC, 0x7DF5, 0x7F26 | FACT; not in the package list (indexed reads), defined because this code reads it |
| axes hego_load, hego_rpm, ol_warm_perload, ol_warm_rpm, adaptive_row | | inverted from the normalisers' bytes | INFERENCE by the format's rule |
| scalar.ct_neutral_start_time / _ect_max / _mult | 0xC508 / C509 / C50E | 0x75D6, 0x75CD, 0x75E0 | FACT |
| scalar.ct_drive_lambda_mult / ct_neutral_lambda_mult | 0xC50F / 0xC510 | 0x75F1, 0x75F8 | FACT |
| scalar.cl_jump_lambda_step | 0xC51A | 0x74E3 (A9L LMBJMP) | FACT; name INFERENCE (A9L's Jmpflg) |
| scalar.cl_entry_lambda_clip | 0xD710 | 0x7518, clip 0x7614 | FACT; name INFERENCE (A9L's Lambda Reset Switch) |
| scalar.per_pip_fuel_off | 0xC2F4 | 0x7898 (A9L Bfulsw) | FACT |
| scalar.inj_delay_target | 0xC4C8 | 0x78BE, 0x5D91 | FACT; name INFERENCE (only with signature PIP sync, never on EDIS) |
| scalar.tf_start_delay | 0xC545 | 0x7F3C (A9L Tfctm) | FACT |
| scalar.tf_ect_act_weight | 0xC53F | 0x7F49, blend 0x763B | FACT |
| scalar.tf_surface_fuel_mult | 0xC543 | 0x7F94 | FACT; scale A9L XDF (INFERENCE) |
| scalar.tf_accel_mult | 0xC541 | 0x7F32, 0x8046 (A9L Meftra) | FACT; scale INFERENCE |
| scalar.dfso_surface_fuel_frac | 0xC53E | 0x7FA2-0x7FC0 | FACT; name INFERENCE (A9L's Dfsflg) |
| flag.tf_surface_fuel_init | 0xC544 bit 0 | 0x7FB7 (A9L Tfcisw) | FACT |
| scalar.idle_fuel_tp_max / tp_hyst / rpm_margin | 0xCC4E / 0xD70C / 0xCC79 | 0x7AC9-0x7AF2 | FACT |
| scalar.idle_fuel_rate_gain | 0xCC7A | 0x7AFB | FACT; scale INFERENCE (2.4 us tick) |
| scalar.idle_fuel_mult_max / _min | 0xCC74 / 0xCC76 | 0x7B24-0x7B37 (A9L's Lammax clamp aligned, another quantity here) | FACT |
| scalar.adaptive_delay | 0xC598 | 0x7C12 | FACT (run adptmr_rate) |
| scalar.adaptive_act_min / _max | 0xC596 / 0xC597 | 0x7CF0, 0x7CF7 | FACT |
| scalar.adaptive_lambda_window | 0xC59A | 0x7D30, 0x7D7E | FACT |
| scalar.adaptive_row_drift_max / col_drift_max | 0xC59C / 0xC59E | 0x7CB5, 0x7CC5 | FACT |
| scalar.adaptive_accel_fuel_max | 0xC5A2 | 0x7CDA | FACT; unit UNKNOWN (blocker) |
| scalar.adaptive_tf_rate_max | 0xC5A4 | 0x7CE9 | FACT (Aisf counts a second) |
| scalar.adaptive_fast_cycles | 0xC5A8 | 0x7D39 | FACT; name INFERENCE |
| scalar.adaptive_switches_fast / adaptive_switches | 0xC5A7 / 0xC5A6 | 0x7D40, 0x7D47 | FACT |
| scalar.idle_cell_enable / idle_cell_off_flag | 0xC5AB / 0xC5AA | 0x7C31/0x7E46, 0x7C2A/0x7E3F | FACT; the second's name INFERENCE |

## Blockers and open items

1. **Gated, defined statically (the plant cannot open the gate):**
   - fn 0xC838, 0xC854 (lugging): ram.ldflg needs Perload >= [0xC4F8] + [0xC4FA] = 32932
     (1.005) without WOT (0x71B2-0x71F1); the runs never set it (WOT reads 32768). Whether a real
     engine can push Perload past 1.0 at part throttle depends on the Perload writer's source
     ([0xCBEE] selects it at 0x6DF6), not traced.
   - fn 0xC89E: only the vehicle-speed limiter sets ram.hspflg (0x6EBA), and its thresholds are
     255 in 1GAA, so no car reaches it.
   - fn 0xCCC4: ram.count_over needs [0xD6E2] non-zero; it is 0. What the counts 0x0262-0x0265
     measure is not traced (name INFERENCE).
2. **Unit UNKNOWN:** scalar.adaptive_accel_fuel_max (0xC5A2): the mass unit of the acceleration
   fuel 0x030C is not traced (the value is 0, so any acceleration fuel stops learning; that
   behaviour is FACT). The loader takes no UNKNOWN field label, so the entry says it in `src`.
3. **Names INFERENCE** (role mechanical, the meaning by alignment): count_test_lambda_mult,
   idle_cell_off_flag (R26.7, A9L's Hcamfg, not traced), adaptive_fast_cycles (0x0779's
   incrementer is not among the walked writers; cleared on a KAM checksum failure),
   cl_jump_lambda_step (R26.3), dfso_surface_fuel_frac (R27.1), inj_delay_target.
4. **Scales INFERENCE:** table.hego_amplitude 1/512 λ (A9L's measured unit through identical
   arithmetic; a mean-and-swing measurement on 1GAA would confirm it); scalar.tf_surface_fuel_mult,
   function.tf_tau_rpm_mult, scalar.tf_accel_mult (A9L's XDF scales); scalar.idle_fuel_rate_gain
   (rests on 407 timer ticks being 1/1024 s at 2.4 us a tick).
5. **Finding, not closed:** the cell map's indices (10-57 and 80) put the bank-2 adaptive cells
   (base 0x07E2) at 0x07EC-0x081B and 0x0832, past the top of KAM 0x07FF. FACT from the bytes and
   code; whether those bytes survive a key cycle, and how ANY1 lays its bank 2 out, is not traced.
6. **Census `?` rows** (0x7ED0, 0x7EE3): resolved as RAM lookups (above), not blockers.
7. **Possible overlap:** table.adaptive_cell_map 0xCB90 is not in this package's list (its reads
   are indexed); another package may also define it.
