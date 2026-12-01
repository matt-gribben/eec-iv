# p6a-trans: 1GAA code 0x9A00-0x9DFF

The gearbox routine's tail (converter clutch command, 3-4 shift solenoid, kickdown override), the
schedule helpers 0x9AD6-0x9B29 and their normalisers, the air check and thermactor air
0x9B2A-0x9C3C, canister purge 0x9C3D-0x9CEF and the A/C clutch cut-out 0x9CF0-0x9E0C.
Fragment: [p6a-trans.toml](./p6a-trans.toml). Labels as GTAS4.md: **FACT** = 1GAA code, bytes or
a cited 1GAA run; **INFERENCE** = reasoned, reason given; **UNKNOWN**. Addresses are 1GAA's
unless marked ANY1 or A9L.

Runs (`runs/p6a-trans/`, logs beside):

| Run | What |
|---|---|
| road_lookups | Scorpio automatic on the road (hot start, OD, 25 % to 60 mph, cruise, a kickdown, coast, stop, away at 40 %); `lookup_details` of every package lookup, `axis` of the tables |
| shift_schedule | away from a standstill at 15, 25, 40 and 60 %; log points at the 3-4 upshift 0x9AC7, the 4-3 downshift 0x9ABB, the clutch apply 0x9A59 and release 0x9A4E |
| purge_drive | hot start, 15 % cruise for 300 s; log point at the purge-duty store 0x9CD9 |
| ac_cutout | idle, the A/C request, away, a 4 s full-throttle burst; R46, Rea, Ree, R98 and the A/C timers every 0.5 s |
| undefined_check | with the fragment loaded (`check_fragment.sh -s`): road, kickdown, 200 s cruise; `undefined` lists none of the package's 13 lookups |

No run pokes the calibration, holds an input or writes RAM: every run is the car driven.

## How the schedules work (FACT, code and run shift_schedule)

- **Normalisers.** 0x975E calls 0x9B15 each pass: two inline calls (`call 0x619A` + 4 argument
  bytes the walked listing reads as instructions). 0x9B15: bytes `C8 85 1A 04` = Rf8 + 0x5C8 =
  **0xD416** of 0x041A, result to R1a. 0x9B1F: `D4 84 CE 00` = Rf8 + 0x4D4 = **0xD322** of Rce
  (relative TP), result to R1e. R1a and R1e have no other writer in the routine, and both table
  helpers pass R30 = R1e (column) and R32 = R1a (row) to 0x6267 (0x6267: R36 = R34 x R33 + R31,
  so R33 is the row). So **the rows are fn 0xD416, not 0xCFB2** (the proposal) **or 0xD02C**, and
  the columns of 0xC146 and 0xC1AA are **0xD322, not 0xC8AC** (the axis tool's candidates).
- **0x041A** (written at 0x6E19) is Load when [0xD6E0] = 0 (1GAA). p3a-fuel's src for 0xD6E0
  says nothing reads 0x041A: the inline call at 0x9B15 does (the walked listing misses it).
- **fn 0xD416** is a step at Load 0.70: row 0 below, row 4 at and above. Rows 1-3 of every table
  are never read with this calibration. The axis is an index axis (`axis.trans_load_band`,
  "Load band", glossary entry new), since the inverted breakpoints are not strictly ascending.
- **The cell's unit.** 0x9AE2-0x9AF3: R38 = cell, x R14 (ml2w), the high byte of the low word
  (255 if the high word is not 0) compared with R1c = Ra9 (road speed, 0.9 per Hz of VSS).
  R14 = [0xCEAD] x 256 / [0x0701] (0x9986-0x9995): 256 at the KAM ratio's default 18, 242 at the
  learnt 19. So a cell is Ra9 counts at the default ratio; the tables are written as VSS Hz
  (`scale = "10/9"`, `unit = "Hz"`, the unit labelled INFERENCE since the threshold moves with
  the learnt ratio). Since 0x0701 is learnt as Ra6 x 994 x 6 / (R18 x Ra9 x 256), the threshold
  is in effect an engine speed in direct drive: cell x 24.7 rpm (FACT arithmetic of the code).
- **Every speed in run shift_schedule is the cell to the count:**

| Event | Throttle | Row, column | Cell | x R14/256 | Ra9 at the event |
|---|---|---|---|---|---|
| 3-4 up (0xD3E4) | 15 % | 0, 0.91 | 82 | 82 (R14 256) | 82 |
| 3-4 up | 25 % | 4, 2.02 | 82 | 77 (R14 242) | 77 |
| 3-4 up | 40 % | 4, 3.83 | 97 | 91 | 91 |
| 3-4 up | 60 % | 4, 7.23 | 163 | 154 | 154 |
| lock in 4th (0xD3B2) | 15 % | 0, 0.91 | 84 | 84 | 84 |
| lock in 4th | 25 % | 4, 2.02 | 84 | 79 | 79 |
| lock in 4th | 40 % | 4, 3.83 | 99 | 93 | 93 |
| lock in 3rd (0xD34E) | 60 % | 4, 7.23 | 118 | 111 | 120 (held off by the lock-up delay 0x0424, the routine's first part) |
| 4-3 down (0xC178 via 0x0420) | closed | 0, 0 | 62 | 58 | 58 (x4) |

  0x0421 (release in 4th) read 72 (row 0, col 0), 78 (row 4, col 0), 85 (40 %) and 130 (60 %),
  each table.tcc_release_4th's cell. The releases on the coast were by the lock-up delay 0x0424
  at closed throttle (the routine's first part), not by speed.
- **Which table when.** The gear factor 0x0422 (R18) is 0x80 unless 4th is commanded and not
  failed or the ratio check finds 4th (then 0x60), FACT; 128 and 96 divide the learnt ratio, so
  they are the 1.00 and 0.75 ratios of the A4LD's 3rd and 4th (INFERENCE, strong: the learnt
  ratio comes out the same, 18.6 and 18.7, in both gears from GEARBOX.md's quotients). Bit 7
  set: apply 0xD34E, release 0xD380 ("in 3rd", names INFERENCE). Bit 7 clear: apply 0xD3B2,
  release 0x0421 (0xC114, or 0xC146 blended in). Upshift 0xD3E4; downshift 0x0420 (0xC178, or
  0xC1AA blended in). The blend: TP less its filtered copy 0x041E above [0xC022] = 10 counts,
  weight fn 0xC0EC (p5b's lookup at 0x9961) of that lead, (new x w + steady x (128 - w)) / 128.

## Entries

### RAM

| id | addr | Label | Evidence |
|---|---|---|---|
| trans_load | 0x041A | FACT | writer 0x6E19; read by inline call 0x9B15 |
| gear_factor | 0x0422 | FACT, name INFERENCE | writer 0x98A5; R18 at 0x98A9; run shift_schedule 128/96 |
| gear_check_delay | 0x0423 | FACT | set 0x9ACE from [0xCEBE]; timer list 0xA391 type 0x44 (1/8 s down) |
| tcc_on_time, tcc_off_time | 0x0426, 0x0427 | FACT | timer list types 0x41/0x49 on Rcb.3; cleared 0x9A53 / 0x9A5C |
| since_43_shift | 0x0428 | FACT | cleared 0x9ABE; type 0x40 |
| since_tcc_release | 0x042C | FACT | cleared 0x9A66 on the release pass; type 0x40 |
| ds43_speed, tcc_release_speed | 0x0420, 0x0421 | FACT | writers 0x994D/0x9982, 0x9949/0x9976; run shift_schedule |
| purge_time_total | 0x0156 | FACT | type 0x81 on Ref.6, cleared cranking 0x9F41; run purge_drive |
| purge_time_event | 0x0157 | FACT | type 0x41 on Ref.6, cleared 0x9CD5; run purge_drive |
| purge_duty | 0x0126 | FACT | written 0x9CD9; on-time 0x0127 = duty x 0xA3 x 2 / 256 of period 0x0128 = 0xA3 |
| ac_wot_time, ac_tp_release_time, ac_rpm_release_time, ac_ct_cut_time | 0x036C, 0x036D, 0x0369, 0x036A | FACT | timer list types and the clears at 0x9D46, 0x9D25, 0x9D1A, 0x9CF3; run ac_cutout for 0x036C, 0x036D |
| nactmr, awotmr | 0x00C4, 0x00C2 | FACT | timer list types 0x81 on R24.5 / R24.2; set and cleared at 0x9F47-0x9F71 (A9L's Nactmr, Awotmr aligned) |

The timer list 0xA391 (parsed from the walker 0xA2B7-0xA390): flag bit 5 = 1/1024 s, bit 6 = 1/8 s,
else 1 s; bit 1 word; bit 2 down; bit 0 gated by a mask and address, counting while the bit is
set, or while it is clear when flag bit 3 is set (0xA335-0xA348).

### Curves and axes

| id | addr | Label | Evidence |
|---|---|---|---|
| function.trans_tp_norm | 0xD322 | FACT | inline call 0x9B1F, input Rce (p2-inputs' ram.tp_rel) |
| function.trans_load_norm | 0xD416 | FACT | inline call 0x9B15, input 0x041A |
| function.purge_duty_am | 0xD6D2 | FACT; X scale INFERENCE (AM's unit) | inline call 0x9C9D, input R31 = AM x 2 high byte; Y 0 stops purge; run purge_drive |
| function.purge_mult_total | 0xD6BA | FACT | inline call 0x9CAC, input 0x0156; run purge_drive duty 10/53/96/128 at 5/25/45 s |
| function.purge_mult_event | 0xD6C6 | FACT | inline call 0x9CB9, input 0x0157 |
| axis.trans_tp | | INFERENCE (axis rule) | fn 0xD322 inverted: 0 ... 540 counts |
| axis.trans_load_band | | INFERENCE (axis rule) | index axis over the step normaliser |

### Tables (all FACT; unit and scale INFERENCE, see above)

| id | addr | Role (code) |
|---|---|---|
| ss34_speed | 0xD3E4 | 3-4 upshift: R46.4 set at 0x9AC7; also Re5.0 at 0x99EA |
| ds43_speed | 0xC178 | 4-3 downshift via 0x0420: R46.4 cleared at 0x9ABB |
| ds43_speed_tipin | 0xC1AA | blended into 0x0420 while the throttle opens |
| tcc_release_4th | 0xC114 | release in 4th via 0x0421: Rcb.5 cleared at 0x99CB |
| tcc_release_4th_tipin | 0xC146 | blended into 0x0421 |
| tcc_apply_3rd | 0xD34E | apply with gear factor 0x80: Rcb.5 set at 0x99D0 (name INFERENCE: 3rd) |
| tcc_release_3rd | 0xD380 | release with gear factor 0x80 (name INFERENCE) |
| tcc_apply_4th | 0xD3B2 | apply with gear factor 0x60 |

Each table is 5 rows of 10: the tables sit 0x32 apart (0xD34E, 0xD380, 0xD3B2, 0xD3E4, then fn
0xD416; 0xC114, 0xC146, 0xC178, 0xC1AA, then fn 0xC1DC), FACT. The package list's "1r" for
0xD3B2 was the rows a run saw; the run here read row 4.

### Scalars

Clutch and shift (all FACT code; the two kickdown names INFERENCE from the switch's role,
GEARBOX.md section 4): ss34_gear_check_delay 0xCEBE, tcc_wot_tp 0xCEC6 (1023 counts: never
reached), ds43_min_tcc_off 0xCECE, tcc_wot_speed 0xCED0, kd_tcc_min_rpm 0xD71A, ss34_forced_rpm
0xD71E, kd_tcc_min_speed 0xD720, ss34_forced_speed 0xD721, ss34_min_tcc_off 0xD724,
ss34_after_43 0xD728, tcc_reapply_delay 0xD729, ss34_min_tcc_on 0xD72A. Sites and the branch each
takes are in each `src`.

Air check (FACT code, names INFERENCE from A9L's Chkair_flag / Taq1 at the aligned code):
air_check_wot_delay 0xCC06 (at WOT the air check drops at once: the chain's "air" item opens the
loop), air_check_act_hot 0xCC07, air_check_ect_hot 0xCC08 (254 deg F, the signed byte's top:
the hot hold never sets), air_check_hot_hys 0xCC09.

Thermactor air (read only with [0xD711] = 1; 0 in 1GAA, so defined statically; FACT code, names
INFERENCE from A9L's aligned thermactor logic A9L 0x6191-0x62B1): thermactor_start_timers 0xCC0A
(count 5, not in the package list, read by Check_Timers from 0x9BC9), thermactor_upstream_timers
0xCC1C (count 5, likewise, 0x9BE1), thermactor_decel_delay 0xCC14, thermactor_upstream_atmr1
0xCC15, thermactor_hl_time 0xCC16, thermactor_wot_time 0xCC21, thermactor_dump_load 0xCC22,
thermactor_dump_load_hys 0xCC24, thermactor_dump_time 0xCC26, thermactor_economy_time 0xCC27.

Purge (FACT code and run purge_drive; A9L's Upd_canpTm aligned): purge_enabled 0xCC28,
purge_ect_max 0xCC29 (236 deg F), purge_ect_hys 0xCC2A, purge_in_open_loop 0xCC2B (name
INFERENCE: Re3.4 is set on the open-loop lambda path 0x747D and cleared on the closed-loop path
0x74C5; A9L's PURGSW comment), purge_after_ct 0xCC2C, purge_speed_off / purge_speed_on 0xCC2D /
0xCC2E (both 0: purge at a standstill too), purge_start_timers 0xCC2F (count 5, not in the
package list; A9L's 'Purge Hot Startup Delay' a5: the run's purge began between Atmr1 150 and
170 s, the hot entry 165).

A/C cut-out (FACT code; R46.6 is LSO 6, signal wac; the request Ree.7 is HSI 4 through R89.4 at
0x6634-0x663A, signal acc): ac_cut_follows_request 0xCC8C, ac_cut_after_start 0xCC8D,
ac_wot_cut_time 0xCC8E, ac_min_off_time 0xCC8F, ac_high_rpm_hold 0xCC90, ac_wot_hold 0xCC91 (run
ac_cutout: R98.6 cleared 2.5 s after the throttle left full), ac_hot_ect_on / off 0xCC92 /
0xCC93, ac_ct_engage_delay 0xCC94, ac_low_rpm_on / off 0xCC96 / 0xCC98, ac_high_rpm_on / off
0xCC9A / 0xCC9C, ac_wot_tp_off / on 0xCC9E / 0xCCA0 (run ac_cutout: R98.6 set at full throttle,
Rce 724 counts). The cut-out also follows Re1.5 (0x9DAF; the counters 0x0262-0x0265 against
[0xD6FF], ANY1.md section 11, role UNKNOWN). 0xCCA2 (read at 0x9DCE, the A/C request's settle
time, 0.3 s) is p2-inputs' scalar.hw_ac_off_time: the same byte serves both.

## Shared with other packages

- ram.tp_rel (0x00CE) and ram.am (0x009E) are p2-inputs' entries: the inputs of fn 0xD322 and
  fn 0xD6D2 here (named in `src`, not redefined).
- Road speed 0x00A9 is defined by p3b-fuel, p4b-spark (both `vehicle_speed`) and p5a-idle
  (`road_speed`, 10/9 Hz); this fragment uses the same 10/9 Hz scale and does not redefine it.
- 0x0368 is p6b-misc's ram.ac_off_time (read here at 0x9DC8 against scalar.ac_min_off_time).
- scalar.ac_wot_cut_time 0xCC8E is also read by the fan code at 0x9EAF (p6b-misc).
- 0xCCA2: p2-inputs' scalar.hw_ac_off_time, also the A/C engage settle time here (0x9DCE).
- p5b-idle-tcc (0x974B-0x99FF): fn 0xC0EC (the tip-in blend weight), [0xD718] and [0xD71C]
  (also read at 0x9A48 and 0x9A80 here), the lock-up delay 0x0424, and the RAM this fragment
  defines that its code reads: ram.gear_factor 0x0422 (written there), ram.tcc_on_time 0x0426
  (read at 0x9758 and 0x9863), ram.gear_check_delay 0x0423 (read at 0x985D).
- p3a-fuel: its src for 0xD6E0 should say 0x041A is read by the inline call at 0x9B15.
- p1-system: scalar.speed_ratio_default 0xCEAD and scalar.thermactor_fitted 0xD711 gate and scale
  the code here.
- ram.nactmr 0x00C4 and ram.awotmr 0x00C2 are written in 0x9F17 (the timer flags, outside this
  range) and read by the purge and the air check here.

## Blockers

1. **The A/C request on the plant.** `engine ac: true` (run ac_cutout) left Ree.7 clear (Ree
   0x08 throughout): the ledger names no A/C switch for the plant (`[plant.inputs] switches`), so
   the engage side of the cut-out (scalar.ac_min_off_time, ac_ct_engage_delay, the request settle
   time) is defined from the code alone. Tried: `engine ac` at idle and on the road. Needs the
   A/C request wired to HSI 4 in `[plant.inputs]` (a ledger change outside this package).
   **Closed by B1 (2026-12-01)**: HSI 4 is a `switches` row and LSO 6 an `ac_cutout`; the engage
   side runs on the plant (`b1-ac.notes.md`, runs `../runs/ac/`).
2. **The schedule unit in mph.** The cells are VSS Hz at the default learnt ratio; mph needs the
   car's pulses per mile, which the vehicle file has as a PLACEHOLDER (8000). Not a ROM fact.
3. **Thermactor air (10 scalars).** Defined statically: [0xD711] = 0 keeps 0x9B89-0x9C3C from
   running, and no real car can change a calibration byte. Their roles are A9L's (INFERENCE);
   the timers 0x014E, 0x014F and Rc5 they compare with are traced (FACT) but not given RAM
   entries.
4. **Rows 1-3 of every schedule table** are never read with this calibration (the step
   normaliser): they are defined, but no run can confirm their role. The row axis is an index
   axis ("Load band").
5. **Names labelled INFERENCE**: "in 3rd" (gear factor 0x80 as the A4LD's direct drive),
   "kickdown" (the switch's role, GEARBOX.md section 4), "open loop" for Re3.4, A9L's air check
   and thermactor roles. The role of Re1.5 in the A/C cut-out is UNKNOWN (ANY1.md section 11).
