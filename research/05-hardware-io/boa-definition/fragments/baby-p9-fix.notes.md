# baby-p9-fix: BABY's code-area read heat after the p1/p8/p9 port

Input `packages/baby-heat-left.tsv` (134 bytes). Fragment `baby-p9-fix.toml`: 40 new scalars and
one replacement (`# REPLACES scalar.console_probe`). Checked on a scratch copy of BABY's ledger with
the replaced block removed and the fragment appended (emulator/target/fragcheck/babyfix/7af4e252/,
built by a scratch script): loads, reverify 1015 checks pass; run `baby-p9-fix/left_after`
(hot-restart, KOER, a hot dyno hold) leaves 0 undefined bytes of read heat.

## Method

- Runs `baby-p9-fix/heat` (KOEO, KOER, city-drive with the lever) and `heat_drive` (city-drive only,
  so no ROM checksum pass merges the runs): `read_heat` byte by byte over 0x2000-0xBFFF, 0xC4C0-0xC4E0
  and 0xE000 up.
- BABY's argument readers found by 1GAA's bytes (each pattern once in BABY, all 0xD6 above 1GAA's):
  logger 0x36D7, getbytes 0x37AB, flag update 0x37DA, filter 0x37C4, code-list 0x37FF, reset-list
  0x381D, compare 0x39DC/0x39E4, window 0x3C84, step time 0x3F36, ramp 0x3EEA, feedback window
  0x406B. Each uncovered run's preceding `call`/`scall` names its reader; the bytes give the
  arguments (FACT).

## Ported entries checked (code area and above 0xDFFF)

| Entry | BABY addr | Verdict |
|---|---|---|
| base_pointer_list, args_* (ECT, ACT, MAF, TP, BP and MAF logger entries), adaptive code lists, args_egr_feedback_low | 0x2022, 0x2850-0x28D8, 0x2CB0-0x2CC9, 0x300E-0x302D, 0x333B | right: heat_drive reads exactly these bytes |
| ad_scan_table, event_record_ptrs, the eight hso_record_* | 0x479B, 0x47BA, 0x47DA-0x482B | right; reads inside them (plus the new pieces below) |
| sim_inj_period, saw_limit_fraction, rpm_const_high/low | 0x5368, 0x5838, 0x6CA8/0x6CAE | right (reads at 0x536A, 0x583A, 0x6CAA, 0x6CB0) |
| pip_angle_by_cyl, spout_ref_by_cyl | 0x582C, 0x5832 | not read on the BOA (SAW), placement by alignment kept |
| timer_list (300), ram_init_list (136) | 0xA59F, 0xAB82 | right (read whole) |
| **console_probe** | 0xE14E | **wrong**: BABY's start code loads the absolute 0xE002 (1GAA's 0xA8A2 aligned); nothing reads 0xE14E. Replaced: addr 0xE002 (heat_drive: 13380 reads) |

## New entries (all FACT for the bytes and the reader; names INFERENCE where the format asks)

- **Logger arguments** (2 bytes after call 0x36D7): 0x2944 (144), 0x2987 (139), 0x2E06 (121),
  0x3195 (452), 0x3210 (536), 0x3415 (214), 0x34A0 (211), 0x3562 (212), 0x3575 (241), 0x359D (243),
  and 0x358A after `scall 0x3602` (the leaky ignition-fault counter, which jumps into the logger:
  entry 50, code 232).
- **Fault flag update arguments** (4 bytes after call 0x37DA, 1GAA's 0x3704: mask, pending-code
  byte 0x01D8 + n, bits to set, register): 0x299D, 0x29A4, 0x2CDB, 0x2CED, 0x2F62, 0x2F69, 0x2F70,
  0x2FFB, 0x3008, 0x341A, 0x361B-0x3639 (six), 0x3653; each named by the codes its mask selects.
- 0x2D5C: the inline lookup arguments of BABY's air-temperature factor curve (0xC34A, input ACT).
- 0x324B, 0x3334: filter arguments (RAM words 0x01E6, 0x01E4); 0x3286: the running PFE window
  (10 bytes); 0x3296, 0x329D, 0x32B5, 0x32BC: call 0x36C5 (1GAA's 0x35EF) result-to-code arguments
  (327, 337, 326, 336).
- Output event records: 0x47FC (bytes 20-23 of the injector bank 1 record, hot restart only),
  0x481D (byte 5 of the record 0x4818), 0x4820 (bytes 2-3 of the idle-air-valve-on record 0x481E,
  its command 0x98).
- 0xC4D9: column 4 of the bypass-air table's zero-weight row past its end (as 0xC4D5-0xC4D7).

Why 1GAA has no entries for most of these: 1GAA's walk reaches its continuous-test function
(origin `table`), so its inline arguments are kind `args` and count as covered; BABY's walk does not
reach the same code, so the same bytes read as data there.

## Blockers

- The roles of the event-record bytes beyond the command byte stay INFERENCE (as in p9).
- BABY's program database does not walk the continuous-test code 0x28D9-0x3656 (its args are
  "data" kind): an emulator matter, not changed here.
