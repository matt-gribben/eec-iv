# p1-system: 1GAA code 0x2000-0x5FFF, the calibration it reads

Package list `packages/p1-system.tsv` (2 lookups, 94 scalars). Fragment `p1-system.toml`: 1 curve,
93 scalars, 2 flags (the byte 0xCBF2 is two flags); 0 tables, 0 axes, 0 RAM entries (the curve's
input is `ram.act`). No new axis or `x_name` (ACT resolves through the glossary's `sig.ACT`), so
`p1-system.glossary.tsv` is empty. `check_fragment.sh`: loads, reverify 169 checks pass.

Labels: **FACT** = 1GAA's code, bytes or a cited run; **INFERENCE** = by alignment with A9L/ANY1
or reasoned, reason given; **UNKNOWN**. Every `src` names the 1GAA code and the aligned ANY1/A9L
site. Context used: `align/a9l_1gaa.ann`, `align/any1_1gaa.ann`, GTAS4.md, GEARBOX.md, ANY1.md.

## Runs (runs/p1-system/, each with its log)

| Run | What it shows |
|---|---|
| `act_curve` | city-drive; `lookup_details` / `function_points` of 0xC33A: 3328 lookups, signed X, input 46 |
| `adaptive_monitor_gate` | the continuous adaptive monitor 0x28D5 runs every ~22 ms, but 0x28FC is never reached: the gate `cmpb R0,[R7e+eb]` at 0x28F1 is a **short** index, sign-extended, so it reads 0xD7DC (= 0), not 0xD8DC (255) |
| `spark_paths` | hot idle, then dyno steps with tip-ins: 0x592C (SPOUT path), 0x5B3E (computed dwell), 0x57C3 (retard-step load), 0x5882 (multi-spark), 0x5786 (knock cell) are never reached: 0 hits each |
| `crank_inj_divider` | Rb1 reloaded with 6 while cranking (Re2 0xA4), 3 running; TP words 0x011E = Ra4 = Rcc = 11264 = 176 counts x 64 |

No calibration pokes, no input holds beyond the dyno hold named in the run. No experiment changed the image.

## Lookups

| Row | Result |
|---|---|
| 0xC33A curve | `function.act_wot_load_factor`. Inline calls 0x2C83 and 0x691C to 0x618F (signed X); argument bytes 4E 20 18 00 decode to Rf2 + 0x4E = 0xC33A and input 0x0018, which is `ldsbw R18,Rac`: ACT sign-extended (`ram.act`, 2 °F). FACT. Y follows 32768 x sqrt(560 R / T) within one count at all five points (1.0 at 100 °F): a density factor. Use FACT: 0x691C (Bp inferred at full throttle, taken because `scalar.bp_sensor` = 0) divides Load x 0x77AE by Y x [0x0136] (the expected full-throttle load, table 0xC39A); 0x2C83 forms 0x0498 = Y x [0x0136] x Bp / 119 for the continuous test. Name from that use (INFERENCE that "expected full-throttle load" is what [0x0136] is; it is the 0xC39A lookup plus [0x0130], clamped at 0x68AF-0x68C0). |
| `?` table GATED at 0x292A | The call at 0x292A is `scall 0x786E` (UTabLookUp, 4 columns, row Ra2 = fn 0xC20C of Load, column Ra0 = fn 0xC9A8 of Rpmx4, both from the inline calls at 0x7859/0x7863: bytes E2 44 A6 00 and 0C 02 44 03) with the table address computed at 0x291D/0x2925: **Rf4 + 0x502 = 0xC9C8** (bank 1) or **Rf4 + 0x522 = 0xC9E8** (bank 2). These are the same two tables p3b-fuel lists (read at 0x76F9 in the fuel code), so this fragment does not define them again. The gate: 0x28F1 tests [0xD7DC] = 0, so the monitor loop 0x28F9-0x2BC6 never runs in 1GAA (run adaptive_monitor_gate). FACT. **Shared with p3b-fuel.** |

## Scalars and flags

Start-up and switches (all FACT for the code; names INFERENCE where marked in the fragment):

| Entry | addr | Evidence |
|---|---|---|
| tp_start_value | C002 | 0x20AB start of TP_Filt 0x0100, Rcc, 0x0326 (A9L's [0x8C02]); 0x64DB reload of Rcc with Re0.2; counts x 64 by run crank_inj_divider |
| vss_fitted | C2EE | HSI 5 mask bit at 0x21AF; 0x239B, 0x23E3, 0x304C; A9L's Vstype |
| bp_max, bp_min | C2F6, C2F8 | KAM word 0x070E bounds at start (0x2110-0x2125) and the inferred-Bp clip 0x69CB-0x69DB; 1/2048 inHg from ram.bp (INFERENCE unit) |
| bp_default | CCC2 | 0x47A7 (KAM fault), 0x211C, 0x6948 (Re0.6) |
| knock_fitted | CEAA | HSI 1 mask at 0x219D; knock path not run (spark_paths) |
| cid_fitted | D6F7 | HSI 6 mask at 0x21A6; PIP handler 0x5333, 0x53EE, 0x5539, 0x55FA (A9L's Hpcid) |
| brake_fitted | CBED | 0x30CF test (code 536, entry 71), 0x3095 (452), 0x3348, 0x40F4 |
| ps_switch_fitted | CBEF | A9L's Pspshp at 0x410E; 0x38D0, 0x91C8 |
| octane_fitted | CE72 | 0x38DF (KOEO) and 0x898F (spark term [0xCE66]) with Rc7.3 = port 0x0930 bit 1 (0x4BCF shifts the port left 2). 0 in 1GAA: the `octane` signal the ledger wires is read but unused |
| pump_monitor_enabled, pump_monitor_delay | D757, D759 | A9L's V_fpmflg; 0x01D0 is a 1/8 s timer (timer list 0xA462, flag 0x40) |
| hego_count | D702 | A9L's No_hegos; bit 1 and `cmpb 2` uses |
| thermactor_fitted | D711 | A9L's Thrmhp at 0x9B74; byte entry, the ldw at 0x3D78 (odd address) uses the low byte |
| gearbox_switch_type | D6FF | A9L's TRLOAD (4 = automatic with neutral/drive switch, INFERENCE meanings); byte entry, the ldw at 0x334E (odd address) uses the low byte and the next byte is `scalar.trans_type` |
| kickdown_fitted | D4B0 | GTAS4.md section 6, GEARBOX.md section 4 |
| rpm_output_enabled | D4B1 | Re4.7 from Ra6 against [0xD4B4]/[0xD4B2] (0x9735-0x9748), HSO 0 commands 0x10/0x00 at 0x4AC2-0x4ADA; off |
| stopped_speed | CC48 | self-test entry 0x23A4/0x23EC, idle 0x8D81, 0x940A |

Injection, MAF, air charge, lambda: `inj_fire_mode` (A9L's Outinj; Piplim at 0x6D24),
`crank_inj_pips` (run crank_inj_divider), `maf_sample_on_pip` (0x55F4 / 0x4AE0 call 0x5BC3),
`air_fast_filter_ratio` (A9L's Filfrc), `air_idle_filter_fixed`, `air_idle_filter_weight`
(scale INFERENCE: the weight's exact arithmetic at 0x5C6F-0x5C81 is a high-word product),
`lambda_max` / `lambda_min` (A9L's Lammax/Lammin at Clamp_Lamda 0x7844), `adaptive_cell_min` /
`_max` (A9L's Adp_ctl_min/max at 0x7DBC/0x7E05; cell 128 = 1.0).

EGR: `egr_fb_start` (0x20E4), `egr_fb_zero_min/max` (A9L's Veptll/Vepthl, 590/720 counts as
GTAS4.md section 7), `evr_period` (2083 ticks x 2.4 us = 5.0 ms; R46.2 = LSO 2 in the software
timer interrupt 0x4910).

Signature PIP and spark (the SPOUT, computed-dwell, knock, retard-step and multi-spark paths are not
run on the BOA: run spark_paths; each defined statically with that reason): `sig_pip_spacing`
(Rd1 += 32 per PIP, 0x53EB), `sig_pip_threshold` (A9L's MHPFD; signed -7 sets R25.2),
`cid_type`, `ms_enabled`, `ms_rpm_on/off`, `knock_retard_max`, `tipin_retard`,
`tipin_retard_decay`, `knock_cylinders` (A9L's KNKCYL), `dbl_edge_period_on/off` (A9L's
SPKSWL / PIP_Tlow), `spout_beta_step`, `dwell_*` (0x5B2B; A9L's Pacslo), `trans_spark_rpm/hyst`
(A9L's Trsrpm/Trsrph).

IDM and PIP checks (handler 0x4462 and PIP handler): `idm_width_tol` (the tolerance GTAS4.md
section 4 cites), `idm_unmatched_count/time`, `idm_heartbeat_repeat`, `idm_diag0_count`,
`idm_cyl_offset`, `idm_missing_revs` (R4E.5 set by each IDM pulse at 0x44A8, FACT),
`idm_pip_excess` (code 212, entry 37 at 0x3489), `idm_silence`, `pip_irregular`,
`pip_period_ratio`, `idm_recheck_pips`, `cycle_count_check`, `ign_fault_step` (codes 241, 243,
234-237 from the inline entries at 0x349C-0x3518). Timer units from the timer list at 0xA3B0
(0x0480/0x0481 byte 1/8 s; 0x01CE word ms; 0x04B1/0x04B6 byte seconds down).

Self-test: `ect_drop_limit` (code 338, entry 67 at 0x302F; the thermostat test is off in 1GAA,
[0xD89B] = 0, found in p8-selftest-window), `koeo_output_tp_on/off` (A9L's
Reqflg), `koer_ct_tp_min/max`, `koer_spark` (Rbc, 15 deg), `koer_start_lambda`, `koer_ego_rich`
/ `_lean` (A9L's [0x9E82]/[0x9E84] ramp), `koer_ego_min_rpm` (RPM_Filt1 0x0108 = filtered Rpmx4,
written at 0x6CBC), `koer_air_step_1/2`, `fast_test_window` / `fast_test_sti` (A9L's
Sto_hyper R2C.4), `warmup_ect_start`, `wiggle_fault_limit` (A9L's Wigflg R2C.3 in the logger
0x3601), `adaptive_mon_purge_delay` / `_egr_delay`, `adaptive_limit_test` (0 in 1GAA) with its
thresholds and window (`adaptive_limit_lean/rich`: 0x04B8 is the mean of the last two Lambse
peaks, 0x7786-0x77A3, so 1/32768 lambda is FACT; the load/RPM window is calibrated empty).

Codes named in `src` come from the inline entry bytes after each `call 0x3601` (code table 0x22C2)
and the descriptions in `emulator/definitions/codes/ford-eec-iv-3digit.toml`.

## Blockers (not closed)

1. **CBF2 bit 2 (`flag.data_link_setting`) and CBF3 (`scalar.data_link_msg_byte`)**: the data link
   (link registers 0x0928/0x0903, interrupt 4, handler 0x4C6D) is not traced; what the two words
   0x9090/0x9898 select and what the fifth byte of the 0x051C block means are UNKNOWN. Tried: the
   init code 0x2145-0x2191, the handler's first 40 instructions, `emulator/docs/plans/dcl.md` (its
   CCR values 0x92/0x93 are another family's). Names are mechanical, labelled INFERENCE.
2. **CEAD (`scalar.speed_ratio_default`)**: the learnt ratio 0x0701's unit (Ra6 x 0x3E2 / (R18 x Ra9)
   x [0xCEC9] at 0x98E9-0x990E) is not settled; `unit = "counts"`, INFERENCE. Shared with the
   gearbox package (the routine 0x97xx-0x9Axx).
3. **CEA6 (`scalar.spout_beta_step`)**: the spark-fraction scale of 0x0246 in the SPOUT path is not
   traced (the path never runs on the BOA); `unit = "counts"`, INFERENCE.
4. **Roles not settled beyond the mechanism** (names mechanical, `name` INFERENCE): `cid_type`
   (beyond its four-cylinder branch), `rpm_output_enabled` (what HSO 0 would drive),
   `idm_diag0_count` (what diagnostic width 0 stands for; ANY1.md section 8.4 has it UNKNOWN),
   `cycle_count_check` (what 0x0477 counts), `pip_period_ratio` and `idm_recheck_pips` (the role of
   R4F.3/R4F.5 in the IDM recheck), `koer_air_step_2`.
5. **Format: UNKNOWN is refused in `field_labels`** (the loader: "a field label is FACT or
   INFERENCE"). The brief asks for `unit = UNKNOWN`; the entries say UNKNOWN in `src` and carry
   INFERENCE in `field_labels`.

## Found on the way (for the coordinator)

- **R7E-indexed calibration reads are in no package list.** 1GAA's self-test and monitor code reads
  131 distinct calibration addresses through R7E (0xD7F1), many with a short index whose offset is
  sign-extended (`[R7e+eb]` = 0xD7DC, not 0xD8DC), between 0xD772 and 0xD90F: the code-logger
  limits [Rfe + entry + 0x1DC] and steps [Rfe + entry + 0x227], the IDM gate bytes 0xD7BC + n, the
  self-test RPM targets, the monitors' windows (0xD7C7, 0xD7DC, 0xD8B2 ...). `scalar_index.py`
  does not treat R7E as a base register, so these stay undefined after every package. The 131
  targets (1GAA.lst; register byte 0x7E = short index, sign-extended; 0x7F = long): D772 D776 D77A
  D77E D782 D786 D787 D788 D789 D78A D78B D78C D78E D790 D792 D796 D79D D79E D7B8 D7BA D7C4 D7C5
  D7C7 D7CA D7CB D7CD D7CF D7D0 D7D1 D7D2 D7D3 D7D4 D7D5 D7D6 D7D7 D7D8 D7D9 D7DA D7DB D7DC D7DF
  D7E0 D7E2 D7E4 D7E6 D7E8 D7EA D7EC D7EE D7F0 D7F1 D7F2 D7F3 D7F4 D7F5 D7F6 D800 D804 D818 D819
  D81A D81B D81C D81D D81E D81F D820 D821 D822 D823 D825 D826 D827 D828 D82A D82C D82E D830 D832
  D834 D836 D838 D844 D846 D848 D84A D84C D84D D84E D850 D858 D85E D864 D866 D868 D86A D86C D882
  D884 D888 D88A D88C D88E D890 D892 D894 D895 D89B D89C D89D D89F D8A0 D8A1 D8A2 D8A4 D8A6 D8A8
  D8AA D8AD D8AE D8B0 D8B1 D8B2 D8B4 D8B6 D8B8 D8BA D90A D90D D90E D90F. Some overlap entries made
  elsewhere (D78B, D7D9, D7DF here; D858, D872-D882 cited in GTAS4.md); the rest are undefined. Note GEARBOX.md cites [R7E+0xC1] as 0xD8B2: that read is
  long-indexed (`b3,7f,c1,00`), so it is right; the short ones (`9b,7e,..`) are the ones to sign-extend.
- The ledger wires `octane` (port 0x0930 bit 1), but 1GAA's [0xCE72] = 0 turns off both of its uses.
