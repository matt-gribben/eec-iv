# p8-selftest-window: the calibration 1GAA reads through R7E (0xD7F1)

Package list `packages/p8-selftest-window.tsv`: 126 scalars, no lookups. Fragment
`p8-selftest-window.toml`: 126 scalars (D78B, D7D9, D7DF are in p1-system and not repeated). No
axes, curves or `x_name`, so `p8-selftest-window.glossary.tsv` is empty. `check_fragment.sh` with
p1-system and p8 together: loads, reverify 295 checks pass. Labels and method as in
`p1-system.notes.md`.

The listing used: `align/1GAA.lst`, each `[R7e+k]` taken as 0xD7F1 + k, with the offset
sign-extended when the index is short (register byte 0x7E) and not when it is long (0x7F); A9L
names through `align/a9l_1gaa.ann` where the code aligns. Timer units come from the timer list
0xA3B0-0xA4B3 (flag byte 0x40 = byte 1/8 s, 0x80 = byte s, 0x84 = byte s down, 0x42 = word 1/8 s,
0x82 = word s, 0x22 = word 1/1024 s). Filter time constants come from Calc_FFact 0x6203: weight =
dt / (constant + dt), dt in 1/1024 s (0x0142 = 2.4 us ticks x 128 / 52083 at 0xA2C7-0xA2D7). Codes
come from the inline bytes after each `call 0x3601` (entry into the code table 0x22C2) or
`call 0x3B9A` (the BCD code itself).

## Per test (each entry's `src` has its sites)

| Test | Entries | Code | In 1GAA |
|---|---|---|---|
| Oxygen-sensor switch count (function 0x2820) | ego_sw_min_atmr2, ego_sw_count_pass, ego_sw_window, ego_sw_fail_passes | 144, 139 | runs (FACT code; the role of Atmr2 here INFERENCE) |
| Adaptive-fuel monitor 0x28D5-0x2BCE | adaptive_mon_enabled and 20 adaptive_mon_* | via table 0x2BDA | **off**: [0xD7DC] = 0 (run p1-system/adaptive_monitor_gate). Names mechanical, labelled INFERENCE where the quantity's role is not traced |
| Closed-throttle TP check 0x2CDB-0x2D2D | ct_check_* | 121 | cannot run: needs Ra6 above 6000 rpm, past the fuel cut |
| Load estimate comparison 0x2D32-0x2E86 | load_cmp_*, load_check_filter_tc | via table 0x2C3A | cannot run: needs R4B.2 from the adaptive monitor, and its RPM window is empty |
| Thermostat 0x2F58-0x3039 | thermostat_* | 338, 339 | **off**: [0xD89B] = 0 (so p1's ect_drop_limit is unused too; its src now says so) |
| VSS 0x3041-0x30BC | vss_test_* | 452 | runs in drive (GEARBOX.md section 5; Ra4 is TP, FACT) |
| Brake 0x30CF-0x3137 | brake_test_* | 536 | runs |
| EGR (PFE) monitor 0x3150-0x32FF | egr_mon_*, pfe_filter_tc | 334 and the PFE window codes | runs (GTAS4.md section 7) |
| PIP and IDM 0x338F-0x351D | pip_test_*, idm_* | 211, 212, 241, 243, 234-237 | runs |
| Code logger, warm-up | cm_pending_hyst, warmup_ect_reached | | runs |
| KOEO | koeo_maf_max, idm_koeo_heartbeat_test | 158/159, 226 | runs (GTAS4.md section 8) |
| Self-test (running) steps | koer_* | 538, 129, 167, 332, 521, 536 | runs (A9L names where aligned: Rviprpm, Vdcmin, Vdcmax, Veptdl, Goosw, Goospk, Vrlam2, Vkts, Goosn, Vpssw) |
| Lamp | mil_* | | runs |
| Clutch switch 0x26C3-0x26E4 | clutch_test_* | 528 | **off**: [0xD790] = 0 |

## Corrections found

- **GEARBOX.md section 5, code 528**: it cites [0xD88C] = 65280, [0xD88E] = 160, [0xD890] = 40.
  The reads at 0x26C6, 0x26D2 and 0x26D8 are short-indexed (`8b,7e,9b`), so the bytes are
  0xD78C = 400 (100 rpm), 0xD78E = 1800 (450 rpm), 0xD790 = 0. Its conclusion (528 never set)
  holds, for a different reason: 0xD790 = 0 turns the code off. Its 452 row is right (those reads
  are long-indexed).
- The adaptive monitor's gate is 0xD7DC, not 0xD8DC (p1 note).

## Blockers

1. **EGR monitor timers** (`egr_mon_timer_a`-`_d`, 0xD90A, 0xD90F, 0xD90E, 0xD90D): what counts the
   bytes 0x01B8-0x01BD up is not traced (they are in no timer-list entry); names mechanical,
   unit "counts" INFERENCE.
2. **Roles not settled beyond the mechanism** (name INFERENCE): adaptive_mon_purge_time (Ref.6 as
   purge on), adaptive_mon_transient (0x0270 as the transient fuel term), adaptive_mon_alt_path
   (what Rec.3 marks), adaptive_mon_halfcycles, adaptive_mon_ratio1/2 (what 0x048E and 0x04AC
   average), load_cmp_* (the code table 0x2C3A was not decoded), pip_test_time,
   idm_test_rpm_hi, idm_fault_clear_time, idm_loss_clear_time, idm_cyl_missing_limit,
   idm_cyl_diag_limit, idm_flags_keep (what R4F.5 marks), cm_pending_hyst,
   koer_skip_fault_check, koer_end_sti_wait, koer_spark_mode, koer_goose_timer_preset/_offset,
   mil_on_faults, mil_flash_on/off, ego_sw_min_atmr2.
3. **Units not settled** (unit INFERENCE): adaptive_mon_transient (counts),
   koer_egr_duty_ramp and koer_spark_ramp (per unit of R18, the step's elapsed count),
   koer_goose_knock_time (A9L's Vkts, counts), and the duty bytes (`egr_mon_*_duty`,
   `koer_egr_duty_*`: Rd3 as the high byte of the EGR duty word, 128 = 100 %, scale INFERENCE).
4. No run of this package's tests: they were defined from the code and the bytes (no plant drive
   reaches the self-test windows). The off/unreachable verdicts are FACT from the bytes and the
   branch at each gate.
