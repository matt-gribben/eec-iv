# p3a-fuel: 1GAA code 0x6D00-0x73FF

Package list `packages/p3a-fuel.tsv` (19 lookups, 31 scalars); fragment `p3a-fuel.toml`. Every address
is 1GAA's unless it says ANY1 or A9L. Labels: **FACT** = 1GAA code, bytes or a cited run;
**INFERENCE** = reasoned, reason given; **UNKNOWN**. Runs (in `runs/p3a-fuel/`, each with its log):

| Run | What it shows |
|---|---|
| `tp_rate` | bench, PIP at 800 rpm, TP opened at 1000 counts/s: 0x025C reads 206-216 (code predicts 206) |
| `multmr_rate` | EXPERIMENT (0x0154 zeroed with write_ram to time it): 60, 109, 158, 207 at 50 ms steps, then 255: 1/1024 s; 0x0142 = 9-11 (the 10 ms loop in 1/1024 s) |
| `drive_engage` | cold-soaked car (5 °C), started in P, lever to drive: Lammul 0x0170 = 206 at engagement (fn 0xC87E gives 205 at ECT 44 °F), +1 every 41 ms (fn 0xC762 gives 39 ms) |

Bench check without a run file: TP at 300 counts gives 0x011E = Ra4 = 19200 (counts x 64), Rcc
17600, Rce 1600 (TP above closed). A city-drive with the fragment appended leaves none of the 19
lookups undefined (`check_fragment.sh -s`).

## Inline calls

The lookup calls here carry four bytes after `call 0x619A` (word), `0x618F` (word, X signed),
`0x6124` (byte), `0x6119` (byte, X signed): a function word whose bits 15-12 pick the base register
R(0xF0 + n) (0x6124-0x6135, 0x619A-0x61AB) plus bits 11-0, then the input's address. FACT (code).

## Entries

| Entry | Code | Labels |
|---|---|---|
| `ram.tp_rate` 0x025C | 0x69E4: (TP − TP last pass) × 21 × 64 / ticks, cap 4000, filtered down by [0xCC00] | FACT (code, run tp_rate): 4.844 counts/s a count |
| `ram.tp_above_closed_hi` 0x00CF | high byte of Rce = Ra4 − Rcc (0x64F0-0x64FB) | FACT |
| `ram.accel_fuel_peak` 0x0270 | 0x6F3F-0x6F4B peak hold, cleared 0x6ED5 | FACT; unit UNKNOWN (blocker 1) |
| `ram.act_start` 0x031A | 0x6471-0x64B4, ACT averaged over 8 samples then held (the Tcstrt code) | FACT |
| `ram.crank_pips` 0x031C | 0x70B9-0x70F0, counter 0x031B at 0x5397 | FACT |
| `ram.lammul` 0x0170, `ram.multmr` 0x0154 | 0x721B-0x7263 | FACT (runs); names A9L's, INFERENCE |
| `function.air_charge_max` 0xC5AC | 0x6D85 → 0x03C0, caps Archi at 0x5C10-0x5C20 (A9L Air37) | FACT; g/cyl from 2^-24 lb INFERENCE (consistent with scalar.engdisp's 2935 cm³) |
| `function.manifold_fill_gain` 0xC610, `_rise` 0xC620 | 0x6DC5, 0x6DD0 → 0x03C2/0x03C4, the Archfg filter 0x5C27-0x5C81 (A9L Fkarch/Fkarc1) | FACT code; names INFERENCE (A9L's slow/fast) |
| `function.peak_load` 0xC5D4 | 0x6DDB × Bp/239 → 0x0346 (A9L Peak_load) | FACT; unread in 1GAA (Perload source 2) |
| `function.accel_tp_rate_norm` 0xC0AC | 0x6EEA → R42 → column of 0xC63A (0x6F02) | FACT |
| `function.accel_temp_norm` 0xC202 | 0x6EFB on the 0x763B blend (weight 0: ECT) → row ×16 | FACT |
| `function.accel_tp_mult` 0xC630, `function.accel_bp_mult` 0xC0A2 | 0x6F19, 0x6F23, 128 = 1.0 (0x6F20-0x6F3C) | FACT; BP unit as ram.bp (INFERENCE) |
| `function.accel_pulse_time` 0xD964 | 0x6F5A → 0x0266 (time offset of the extra pulse, 1/1024 s by code) and ×137 into the extra fuel | FACT unit; name INFERENCE (blocker 2) |
| `function.slope_trim_temp_norm` 0xC672 | 0x7042 (ECT/ACT blend 0.992 ACT) and 0x7050 (ACT at start) | FACT |
| `function.crank_pw` 0xC73E | 0x70FF × Bp/239 × cell/64 → Bgful 0x03B2; 0x03B2 × 0xCB73 → 0x035C (4.8 µs) so 2^-18 s | FACT (code); A9L's crank PW |
| `function.crank_pips_norm` 0xC6BE, `function.crank_act_norm` 0xC6D6 | 0x711D, 0x712A | FACT |
| `function.drive_engage_lambda` 0xC87E | 0x7235 at drive engagement ([0xD6FF] = 4, automatic) | FACT (run drive_engage) |
| `function.lammul_step_time` 0xC762 | 0x7240 vs Multmr | FACT (runs) |
| `table.accel_fuel` 0xC63A 7x8 | 0x6F13; 0x030C, extra pulse 0x0238 (2.4 µs), scheduled 0x60B2 on HSO 6/7 | FACT layout; name INFERENCE; unit UNKNOWN (blocker 1) |
| `table.slope_trim_temp` 0xC70B 5x5 | 0x7062; × table.inj_slope_trim / 4096 divides both slopes | FACT; name, scale INFERENCE |
| `table.crank_pw_mult` 0xC724 5x5 | 0x713C, 64 = 1.0 by code | FACT |
| `table.mfa_lambda` 0xCA48 8x10 signed | 0x7283 (0x6264 sets signed), λ = 1 + cell/128 × Mfamul/128 (0x7327-0x7353) | FACT; name INFERENCE (A9L MFA, blocker 6) |
| axes `accel_temp`, `accel_tp_rate`, `slope_trim_temp`, `slope_trim_act_start`, `crank_act`, `crank_pips` | the normalisers inverted at whole positions | INFERENCE (format rule) |
| `scalar.spark_flag_rpm_on`/`_off` 0xCE58/0xCE5A | 0x6D03-0x6D1A → R27.7, read only in the PIP spark path | FACT; effect of R27.7 not fully traced (blocker 3) |
| `scalar.pips_per_fuel_cycle` 0xD430 | 0x6D1D, 0x78EA, 0x797B, 0x78C2 | FACT readers; name/scale INFERENCE (blocker 9) |
| `scalar.air_leak` 0xC4D0 | 0x6D57 Archli (A9L Archlk) | FACT; g/s INFERENCE (blocker 4) |
| `scalar.manifold_fill_on` 0xCBF6 | 0x6D74 → R26.1 | FACT |
| `scalar.perload_source` 0xCBEE | 0x6DF6-0x6E09: 0 Load/peak, 1 Load, 2 → [0x013A] | FACT |
| `scalar.load_copy_peak` 0xD6E0 | 0x6E0D-0x6E19 → 0x041A, no reader | FACT |
| `scalar.load_filter_tc` 0xD444, `ct_learn_filter_tc` 0xD4C0, `shift_tp_filter_tc` 0xD726 | filter 0x6203: gain dt/(τ + dt), dt 0x0142 in 1/1024 s | FACT; shift role INFERENCE (one reader, 0x993A) |
| `scalar.accel_rate_min` 0xC4E4, `accel_temp_act_weight` 0xC4E5, `accel_fuel_mult` 0xC4E8 | 0x6ECB, 0x6EF4, 0x6F30 | FACT |
| `scalar.crank_restart_window` 0xC4CA, `crank_pips_preset` 0xC4CB, `crank_pips_follow` 0xC4CC | 0x70B9-0x70F0 | FACT code; window's name INFERENCE ([0x044D] = Atmr1 copied at 0x9F1E) |
| `scalar.slope_trim_act_weight` 0xC50A | 0x7035 via 0x620C | FACT |
| `scalar.warm_ect_hyst` 0xC4F4 | 0x718F | FACT |
| `scalar.lug_*` 0xC4F5-0xC4FA | 0x71B2-0x71F1 → Re9.0, Ldflg Re9.1 (A9L Ldeh, Ldel, LDLTM, LDMH, LDMHH) | FACT; names A9L's, the code the same |
| `scalar.mfa_ramp_down`/`_up` 0xC51C/0xC51D | 0x71F4-0x7217 | FACT; economy name INFERENCE |
| `scalar.cl_ego_switches` 0xC4F1 | 0x7309-0x731C vs 0x027A (counted by 0x67E5 from 0x66BD) | FACT code; name INFERENCE (blocker 8) |
| `scalar.ol_lambda_act_weight` 0xC50C, `startup_act_weight` 0xC50D | 0x7390, 0x73CD | FACT |
| `scalar.cl_entry_lambda_offset` 0xC512 | 0x7355-0x7384 | FACT |
| `scalar.ol_lambda_mult` 0xC514 | 0x7347, 0x7406, 0x745C, 256 = 1.0 | FACT |
| `scalar.injectors_per_port` 0xD436 | 0x6F8B, 0x7159, 0x7A99 (A9L InJPP) | FACT readers; name INFERENCE |

## Blockers

1. **Acceleration fuel unit** (`table.accel_fuel`, `ram.accel_fuel_peak`): raw counts. The chain is
   traced (cell → 0x030C = peak word × 546/65536, compared with fn 0xCB58 × RPM×4 / 2^21, split
   over the two slopes into the extra pulse 0x0238 in 2.4 µs ticks), so 0x030C is a fuel flow on
   the injector breakpoint's scale; that scale's own unit (2^-30 lb) is INFERENCE from A9L, and
   the tally 0x017A comes out a factor 2 from the per-port reading. Tried: the derivation in
   these notes. To close: a tip-in run logging HSO 6/7 with 0x0238, 0x030C and the slopes, and a
   probe of the cells.
2. **`function.accel_pulse_time`**: the 1/1024 s unit is FACT; that it is the time the extra fuel
   is spread over is INFERENCE from its two uses (0x0266 offset, ×137 into the fuel). To close: the
   same tip-in run, reading when the extra pulse fires against 0x0266.
3. **R27.7 (`scalar.spark_flag_rpm_on/off`)**: the names say what the code does (a flag on RPM
   with hysteresis, read only in the PIP handler's spark path, 0x5615-0x58B8); what the flag
   changes in the SAW scheduling is not traced. To close: break at 0x5615 above and below 1875 rpm.
4. **g/s and g/cyl units** (`scalar.air_leak`, `function.air_charge_max`): rest on Archi in
   2^-24 lb per intake (A9L's unit; consistent with the displacement check). INFERENCE.
5. **`scalar.shift_tp_filter_tc`**: role from its one reader in the gearbox code (0x993A); the shift
   tables it picks belong to another package.
6. **`table.mfa_lambda`**: the economy-mode window (Rec.0 at 0xA0C6, scalars 0xC523-0xC530,
   0xC2F2) is outside this package; whether the mode can start on the plant was not run. 1GAA's
   cells (all 127) give λ ≈ 2 at the full ramp, a value no run has shown.
7. `scalar.load_copy_peak` (0x041A unread) and `function.peak_load` (0x0346 unread with
   `perload_source` = 2) are defined but have no effect in 1GAA; not blockers.
8. **`scalar.cl_ego_switches`**: 0x027A is counted only by 0x67E5, whose caller is the EGO switch
   code; the count's exact rule (which sensor, how often) is not traced.
9. **`scalar.pips_per_fuel_cycle`**: name and 1/32 scale from its uses (/16 for PIP edges, /32 for
   PIPs, and A9L's 256 = 8 PIPs); INFERENCE.

## Shared with other packages

- **fn 0xC0AC** (`function.accel_tp_rate_norm`) and **fn 0xC73E** (`function.crank_pw`): both
  results go to R42, a scratch register (0x6EF1, 0x7116), which is why the axis tool offered them
  as normalisers for tables in other packages. In the code 0xC0AC feeds only table 0xC63A's
  columns, and 0xC73E is the cranking pulse width, not a normaliser; any other table paired with
  them by the axis tool needs its own trace.
- **Perload 0x0348** is [0x013A] in 1GAA (`scalar.perload_source` = 2), written at 0x68D7 in
  0x67F7 (the barometer inference's throttle-air ratio), not Load over peak load. The ledger's
  `axis.perload` (open-loop λ rows, the high-load windows) keeps A9L's name; its meaning here is
  the throttle-air ratio. The owner of 0x67F7 should name 0x013A.
- RAM defined here that other code reads: `ram.tp_rate` (also 0x8E77), `ram.tp_above_closed_hi`
  (0x00CF: 30 readers), `ram.lammul` (0x7458, the 0x741A open-loop path), `ram.act_start`.
- 0x0234 (filtered Load) and the TP-rate code 0x69E4 ([0xC4E6], [0xCBFA]-[0xCC00]) belong to the
  package that holds 0x69E4.
