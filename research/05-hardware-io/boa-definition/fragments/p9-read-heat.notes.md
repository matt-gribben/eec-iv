# p9-read-heat: the read heat no entry covered after the merge

Package list `packages/p9-read-heat.tsv`: 43 byte runs, 1549 bytes. Fragment `p9-read-heat.toml`:
72 scalars (code-area lists and inline arguments, the code logger's two tables, the self-test step
and window bytes, the timer and RAM start-up lists). `check_fragment.sh` against the merged ledger:
loads, no overlap, reverify 951 checks pass. No axes or curves, so no glossary lines.

## Method (runs in runs/p9-read-heat/, each with its log)

| Run | What it gives |
|---|---|
| `first_readers` | a read watchpoint over each run in turn, hot idle then a 2500 rpm dyno hold: the first reading instruction (`stop.by`) |
| `heat_detail` | `read_heat` byte by byte over the code-area runs on the running engine: which bytes are really read (the inline arguments between instructions, the jump cells left out) |
| `heat_routines` | the same after the built-in `koeo` and `koer` routines |
| `koeo_readers`, `more_readers`, `other_readers`, `c4c5_reader`, `koeo_extra` | KOEO and KOER sessions (STI grounded with `set_hsi 0xF7` on the engine plant) with read watchpoints whose condition skips the ROM checksum (`pc != 0x37CD`, Do_Csum 0x37B9) |
| `left_after` | `read_heat` with `undefined: true` after KOEO, KOER and a hot run, with this fragment appended (check_fragment.sh -s) |

Inline arguments were decoded from the bytes after each call to the argument readers 0x3911,
0x390E, 0x3601, 0x3906, 0x3BAE, 0x3E14, 0x3E60, 0x3F95 (count byte after their call to 0x36D5);
a pointer word with bit 15 set is a base register (bits 12-14) plus an offset (0x394D-0x396E).

## What each run is (FACT unless the entry's field_labels say otherwise)

| Run | Entries | Reader |
|---|---|---|
| 0x2021-0x2031 | base_pointer_list 0x2022 (8 words) | 0xA889 |
| 0x277A-0x281F | 12 inline-argument entries (ECT, ACT, TP range tests 117/118, 112/113, 122/123; MAF 157/158 limits; BP code 126) | 0x3914, 0x3603 |
| 0x2BDA-0x2BF3 | adaptive_code_list_ptrs, _bank1, _bank2 (codes 171-178, 194, 195) | 0x2BC6, 0x3729 |
| 0x2F38-0x2F57 | adaptive_limit_code_ptrs, codes lists (179-192), two counter reset lists | 0x2F0E, 0x3729, 0x3747 |
| 0x3265-0x326C | args_egr_feedback_low (code 327) | 0x3914 |
| 0x46C5-0x46F1 | ad_scan_table (31 bytes), event_record_ptrs (6 words) | 0x4699-0x46B9, 0x4B7C |
| 0x4704-0x4755 | 8 output event record entries (SAW start/end, injector banks, idle air valve) | 0x47C4, 0x4828, 0x5EDA, 0x5FE6 |
| 0x50A2-0x528F | sim_inj_period 0x528A (3 words, A9L's Sim_min) | 0x6D38 |
| 0x574E-0x575F | pip_angle_by_cyl, spout_ref_by_cyl (SPOUT path, not run with SAW), saw_limit_fraction | 0x593E, 0x5934, 0x58A2 |
| 0x6BB0-0x6BBB | rpm_const_high, rpm_const_low (33333333 for six cylinders) | 0x6C04, 0x6C09 |
| 0xA391-0xA4B6 | timer_list (294 bytes) | 0xA327 |
| 0xA96D-0xA9F5 | ram_init_list 0xA96E (136 bytes) | 0x2065-0x2080 |
| 0xC4C5-0xC4C7, 0xC4CF | bypass_air_row_past_end (+ column 10): the lookup 0x6267 always reads the next row; at the last row of table.bypass_air_flow it reads these with zero weight | 0x6280 |
| 0xC51E-0xC522 | economy_timers (Check_Timers from 0xA047) | 0x62D2 |
| 0xC73D | crank_mult_row_past_end (zero-weight row of table.crank_pw_mult) | 0x6267 |
| 0xD734-0xD781 | lambda ramp rates, step times, KOEO TP window, RPM error limits (codes 411, 412) | 0x3E14, 0x3E60, 0x3BAE, 0x3906 |
| 0xD79F-0xD7AD | idm_width_table 0xD7A0 (7 words) | 0x4686 |
| 0xD7CE | ego_switch_test_enabled | 0x2803 |
| 0xD80C-0xD817 | KOER ACT and ECT windows (114, 116) | 0x3BAE |
| 0xD843 | koeo_step_time (the kickdown step) | 0x3E60 from 0x3B31 |
| 0xD854-0xD85D | KOEO BP period limit (126), MAF low test's PIP time, KOER MAF window (159) | 0x3BAE, 0x27DF |
| 0xD86D-0xD881 | pfe_extreme_limits (327, 337), KOER and running PFE windows | 0x3F95 |
| 0xD896-0xD89A | koer_step_times | 0x3E60 |
| 0xD8BC-0xD963 | cm_limits_0 / _61 / _66 and cm_steps: the code logger's store limit and fault step per code-table entry | 0x3628, 0x3631 |
| 0xE002-0xE003 | console_probe | 0xA8A6 |

Added beyond the list (found by `left_after`): koeo_vpwr_min 0xD72C (code 513), koeo_act_window
0xD808, koeo_ect_window 0xD810 (KOEO 114, 116).

## Bytes in the runs that are not data reads (no entry, by design)

Read only by the ROM checksum (Do_Csum 0x37B9, once per KOEO or KOER) or instruction bytes the run
merged in: 0x2021; the instructions between the inline arguments in 0x277A-0x281F (0x2780-0x2782,
0x279B-0x27C3, 0x27C6-0x27CE, 0x27D3-0x27D5, 0x27D8-0x27E7, 0x27EC-0x27EE, 0x27F1-0x27F3,
0x27FA-0x27FC, 0x2803-0x281F, code); 0x326B-0x326C; 0x46F0-0x46F1; the jump cells inside the
event records; 0x50A2-0x5289 (the data link code and its tables, documented in `[dcl]`; KOEO's
watch saw only the checksum read them); 0xA96D; 0xD73B, 0xD779, 0xD79F, 0xD86D-0xD871,
0xD8BC-0xD8CD. Run left_after: what stays undefined has at most two reads a byte (one checksum each
for KOEO and KOER), except 0x39B3-0x3A5B (code area, 1.15 a byte) and 0xCB3C-0xCB45 (1.4 a byte;
a KOEO watch for 40 s saw no reader but the checksum): listed as open.

## Corrections for the merged ledger

- The p8 entries `egr_mon_timer_a/_b/_c/_d` (0xD90A, 0xD90F, 0xD90E, 0xD90D) are code-logger store
  limits of entries 60, 65, 64 and 63 (codes 326, 336, 334, 332): the bytes 0x01B8-0x01BD they are
  compared with are the logger's counters 0x017C + entry. Their names should say so (renaming is
  outside this package's file; p8's blocker 1 is closed by it).

## Blockers

1. Output event records: only the command byte is traced; the roles of the other bytes are not
   (names INFERENCE).
2. The roles of the self-test lambda ramps (which ramp is which), the step times (each step's
   purpose) and the SPOUT tables' units are INFERENCE.
3. 0x39B3-0x3A5B and 0xCB3C-0xCB45 keep a little read heat above the checksum's that no watch placed.
