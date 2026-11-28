# ATAFF definition: engine trace, lookup census and draft definitions

The evidence for the EEC-V group ATAFF, whose only member is the image RUTH
(`research/09-calibrations/ATAFF/roms/RUTH.bin`; group file
`research/09-calibrations/ATAFF/group.toml`). RUTH is an 8065 image with banks 0, 1, 8 and 9.
Code is in banks 0, 8 and 9, calibration in bank 1, and the VID is at 9:FF06 (`ATAFFE2.HEX`,
hardware id `97BBME`).

Everything here is **static**: listings from `eec-dis` and byte reads. Nothing was run. The
emulator runs 8065 code only on the V1 core, which has no interrupts, timers or HSO, and RUTH
restarts under the watchdog in a plain run.

Labels: **FACT** (bytes or a traced code path, with addresses), **INFERENCE** (reason given),
**UNKNOWN** (only for hardware the code cannot show), **CONFLICT** (sources disagree).
Addresses are `bank:address`.

## Status

| Item | Count |
|---|---|
| Census rows (calibration lookup structures) | 488: 350 functions, 31 function arrays, 105 tables, 2 table arrays |
| Distinct call sites | 547 (421 of them pass their arguments inline) |
| Rows with a draft entry | 488 of 488 |
| Draft entries | 466 functions, 115 tables, 83 axes, 10 scalars (arrays are split into one entry per member) |
| Entries whose note says the role is not traced | 345 of 581 (batch 1: 62, batch 2: 246, batch 3: 37) |
| Rows with no entry | 0 |

All 581 entries have a FACT layout, except the row counts of nine tables, which come from the spacing to the next
structure or the reachable range and are INFERENCE (`field_labels` rows). All their names are INFERENCE, except
four index axes (`ax2_idx6`, `ax2_idx8`, `ax2_idx10`, `ax_2be4_c`), whose names state only the index read by the code. The batch 1 report also lists
about 50 more entries whose roles are only partly traced: their neutral names come from input and
output, or their gates are off. So 236 traced roles is an upper bound.

**No loader reads `definitions-draft.toml`.** A group file may hold only identity, members,
sources, application, features and catalogue (`emulator/docs/plans/ledger-format.md` §14.8).
The ledger loader also refuses banked addresses until EEC-V T1 (§2.2). The entries wait here until
EEC-V V3 gives 8065 code a key. Then they can move into `research/09-calibrations/ATAFF/ledger.toml`.

## Run validation (RUTH full build R1, 2026-11-27)

RUTH run on the engine plant through a -7 °C start and warm-up (10x), hot idle, a dyno sweep
1500-6500 rpm to wide-open throttle with overrun, the rev limit free in neutral, and a drive
through four gears to rest (`emulator/tests/ruth.rs`
`ruth_lookups_over_its_range_match_their_declarations`, about 25 s). The session's cursor records
every lookup with its bank, column count and rows reached (tables) or width and signs (functions).

| | Declared | Reached | Matches its entry | Looked up but undeclared |
|---|---|---|---|---|
| Tables | 115 | 67 | 67 (bank 1, columns, rows within the declared count) | 0 |
| Functions | 466 | 219 | 219 (bank 1, width, x and y signs) | 0 |

So every structure these runs reach is declared, and declared as the run reads it (FACT). Not
reached: 167 entries named in the transmission block, and about
130 others: desired EGR and its multipliers, purge, knock, the misfire monitor's normalisation,
power-steering pressure, A/D channels 5 and 12, the alternate HEGO modes, the TP-failed air
charge, tasks 39, 51, 54, 66, 69-71 and 73 (several "feature switched off" in trace 3). Those need
the plant inputs and the traces of R2 and R4; `definition_checked` stays false until they are
reached or shown unreachable on this calibration. Axis binding and scale are not checked by the
cursor; R2 traces them with the roles.

**After R2 (2026-11-27; `r2-fuel-air.md`, `r2-spark.md`, `r2-io-monitors.md`,
`r2-transmission.md`).** The transmission block is switched off by **1:36F3 = 00** (not 1:36F4,
which picks the gearbox type): 167 of its 209 entries never run, and task 81 runs on frozen inputs.
Most of the other unreached entries are gated by the calibration: the OBD monitor mask 1:6816 =
0x12 (catalyst, EVAP, HO2S, EGR and misfire off), knock 1:3F04 = 00, cam timing 1:4D32 = 00, the
simple purge 1:3794 = 01, and the TP-failed path behind 1:4D32. EGR is not off: it waits for the
barometric learn (R7C bit 6), which a warm cruise clears. The rest wait on plant inputs listed for
R4 in the four notes. RUTH's ECT and ACT bytes (Rc5, Rc6, 0x02DF) are 2 °F a count (FACT by run),
and the entries read from them directly now say so; twelve that read a temperature through a
scratch register still say °C until their callers are traced.

## Engine verdict

**The owner's hypothesis, "Mondeo 2.5 V6", is supported.** Engine: Ford Duratec 25, engine code
SEA, a 2.5 L 24-valve 60-degree V6, as fitted to the Mondeo Mk2 from model year 1997. Label:
**INFERENCE**. The six cylinders are FACT from the ROM. That six cylinders make a Duratec 25 is
INFERENCE, because it is the only six-cylinder engine in the Mondeo Mk2 range.

### Evidence for

| Evidence | Label | Where |
|---|---|---|
| Three separate calibration settings say 6 cylinders. 1:3716 = 06 picks the 6-cylinder rpm numerator. 1:4834 = 06 is the wrap point of the firing index. 1:482A = 0x00C0 is read the same way as a cylinder count. | FACT | 8:4C38-4C5A; 0:39E4-39F0 (20 readers); 9:24B3, 0:4097 |
| The code enables exactly six injector interrupts, HSO0-5, plus HSO9 (`ldw R12,23f`). CDAN4 and CCAQA write 0x02FF instead. | FACT | 8:2482 |
| Firing order 1-4-2-5-3-6, stored twice. This is the Duratec 25 order in the workshop manual. The Zetec fires 1-3-4-2. | FACT | 1:2BB0, 1:2C3D |
| The cylinders form two groups of three: group bytes 00 00 00 02 02 02, group count 2. That these are the two banks is INFERENCE. | FACT | 1:2BBF, 1:3717 |
| Sequential injectors on HSO0-5, channel = cylinder - 1 | FACT | open 0:3D0B, close 0:3D3A |
| One spark-angle pulse on HSO8. This rules out the 1.8 TD. | FACT (constants); EDIS-6 is strong INFERENCE | 0:3079-31C0 |
| Upstream O2 tests for both banks, P1131/P1132 and P1151/P1152. The bank-2 tests run because the group count 1:3717 = 02 gates them, so this reads the group byte again and is not separate evidence. | FACT | 0:5F5E-5FAC; gates 0:5D42-5D57, 0:5E08-5E12 |
| Intake-runner (IMRC) monitor P1512, P1513, P1516-P1520, P1537, P1538. The manual lists an electric IMRC on the V6. | FACT (call sites) | 8:EC77-EFE0 |
| MAF codes P0102/P0103 and P1100/P1101 are present, with no MAP codes. This agrees with the manual's MAF. | FACT (table), MAF is strong INFERENCE | P1101 set at 0:6938, 8:322A |
| The 7000 rpm fuel cut is close to the manual's 6925 rpm speed limit | path FACT, unit INFERENCE | 1:6450 = 1:6452 = 0x1B58; cut 0:3AD0-3AF1 |
| 97BB-12A650-MF is listed as a "Mondeo 2.5 V6" with the word RARE in its title and part-number field, read as its catch code (INFERENCE from the listing template). ME shares design level M, and RUTH shares the initial R. | INFERENCE (medium) | web, `[A24]` and `[WECU]` in the group file |
| RUTH has the four-letter shape of a Ford of Europe catch code, like the Mondeo and Cougar 2.5 codes | INFERENCE | CoreTuning list analysis |

### Evidence against, and limits

- Apart from the HSO0-5 interrupt mask, every six-cylinder fact is a calibration value read by
  generic 4/6/8-cylinder code. A family image could carry another engine's values. Three
  consistent settings plus the firing order make this unlikely.
- The 97BB-12A650 prefix also covers Mondeo 1.8 Zetec, 1.8 TD and US Contour 2.0 modules. No source
  names ATAFF, RUTH or the -ME suffix.
- The only 1997 Mondeo 2.5 strategy in the CoreTuning list is KHAI5, not an AT name. ATAN0 (1998)
  covers both the 2.0 and the 2.5, so an AT name does not decide the engine.
- The capacity is not read from the ROM. No displacement constant was traced. Published figures
  are a CONFLICT: 2543 cc (workshop manual; 2499 cc from model year 99.75), 2544 (Wikipedia, ejc),
  2495 (ADAC).
- The coil packs and whether EDIS is a separate module are hardware facts. The ROM cannot show
  them (UNKNOWN).

### Gearbox

Manual, most likely the Ford MTX-75 five-speed. Label: **INFERENCE (moderate)**.

- The deciding byte is 1:36F4 [Rf6+16] = 02. Every branch on it puts 02 on the side with no
  automatic inputs:
  - the range-sensor test P1705 runs only for 3 or more (0:690A-6913);
  - the automatic gear byte [Re2+4B] is used only for 4 or more; below that a digital input,
    0x074A bit 0, is used (9:7ECB-7EE7);
  - the clutch test P0704 is eligible only below 4 (9:65BA-65EC), but 1:373F = 00 turns it off.
- The automatic monitors are off: 1:65E6 = 00 and 1:6609 = 00.
- The automatic code is present but proves nothing, because it is shared family code: P0731-P0734,
  P0741, shift solenoids (8:A16B, 8:A1D1), the gear-to-solenoid tables 1:2102 and 1:2132.
- Task 81 (8:914E), the gear-indexed block, runs on every pass whatever the gearbox (FACT). What
  its outputs do on a manual car is not traced.
- Gear set A, INFERENCE (weak): the points at 1:78D6 (190/120/80/57/42) divided by the set A
  ratios give 55.6/56.2/55.2/55.4/54.8; by the sports set B1, 55.6/56.2/53.9/51.2/49.2. What those
  points are was not traced. The vehicle file takes set A.
- The scout first read the byte backwards, as automatic. It then checked the branch direction
  (`cmp x,n; jc` jumps when x >= n, at 0:3B51, 0:3095 and 0:39EB) and corrected it.

## Method

1. **Engine scout** (`rom-scout.md`). The scout read linear listings of each bank and the
   calibration bytes, followed by the code paths named above. It also read the fault-code call
   sites. Each call site and its inline status word are FACT. The code name is read from the table
   at 1:79DA + (arg - 0x900). That mapping is INFERENCE, anchored by P1260/U1451 inside the PATS
   code and by P0712/P0713 as the low and high pair on one value.
2. **Lookup census** (`census.tsv`, method in `census-method.md`).
   - The lookup routines are all in bank 8 (FACT). Byte and word functions with inline
     arguments: 8:26BA/26AA/26B5/26B0 and 8:271D/270D/2718/2713. Register entry: 8:26C1 and
     8:2724. 2-D byte tables: 8:2814/280F and 8:2802/27FD.
   - The inline helper 8:276E reads two words after the call: the calibration base register and
     offset, then the input address.
   - The calibration bases are copied at 8:F062 from 8:2062: Rf0 = 2060, Rf2 = 2348,
     Rf4 = 25C8, Rf6 = 36DE, Rf8 = 3EE4, Rfa = 4824, Rfc = 4F56, Rfe = 63F4. All are read
     through data bank 1.
   - Call sites came from a byte scan, from listings that skip the inline arguments, and from
     every pointer built from a calibration base (253). Indexed sets were written up by hand.
   - Rows were grouped into three batches by the background task (table 1:84B2) whose call graph
     reaches them. The batch names are INFERENCE.
3. **Definitions** (`trace-1.md` to `trace-3.md`, `definitions-draft.toml`). Each batch traced its
   rows in the listings and wrote ledger entries.
   - Layout comes from the lookup routines: address, width, signs, pair count, columns, row-major
     cells.
   - Axes invert the normaliser that feeds each index. Where the normaliser is flat or partial,
     the axis is an index axis.
   - Each `src` cites its trace section and its census row. The `entry` column of `census.tsv`
     names the entries of each row.

| Batch | Rows / call sites | Trace | Traced roles |
|---|---|---|---|
| fuel-and-transient | 183 / 208 | `trace-1.md` | HEGO, transient fuel, TP-air and MAF-fail air, idle speed and idle air, MAF transfer 1:22A8 |
| transmission-idle-and-other | 187 / 201 | `trace-2.md` | thermistor 1:20C6, EGR (task 50), crank and underspeed rpm, purge (task 69), torque converter 1:5CB0, shift-solenoid patterns |
| spark-and-ignition | 118 / 159 | `trace-3.md` | final spark selection (8:6183-61C5), base spark 1:426A/1:42CD, torque model, knock (P0325/P0326), misfire (P0300) |

### Changes made when the batch files were merged

- Two entries were both named `function.load_thr_rpm`. They are now `load_thr_rpm_r60` (1:3316,
  batch 1) and `load_thr_rpm_r6d` (1:3F68, batch 2), in the draft and in the traces.
- References to the batch files `def-1.toml` to `def-3.toml` now point to `definitions-draft.toml`.
- The census corrections from the traces are in the `hint` column of `census.tsv`:
  - 1:535E and 1:53FE are gear-code-0 bases. The first members read are 1:537E and 1:540E.
  - The stride-10 sets read by 8:AEA2 (1:5806 to 1:5A2A) and 1:5C54 use only offsets 0, 20 and
    40. Each is 3 functions of 10 byte pairs, not 6 of 5.
  - Member counts are 3 for 1:2A60, 1:531E, 1:534E, 1:535E and 1:53FE (INFERENCE), and for 1:7764
    and 1:76E0 (FACT).
  - 1:4986 and 1:4ACC are not task 61. 8:5F51 is inline data of 0:43CB, not a call. Their real
    routine is near 8:5C0E.

## Conflicts and open points

| Point | Sides | Label |
|---|---|---|
| Oxygen sensors | Cal byte 1:273A = 00 forces the downstream lack-of-switch tests P1137, P1138, P1157 and P1158 to their clear path (states 5 and 6 at 0:5D5A-5D89 and 0:5E3D-5E72, verdict 0:5FBA-601D), so this calibration runs no downstream test (FACT). So no downstream sensor is fitted: two HO2S, one per bank, as the workshop manual gives (INFERENCE). The value meanings of 1:273A (0 none, 1 or 2 downstream sensors, 3 another mode) are INFERENCE from about 25 compare sites. | FACT (tests off), INFERENCE (two sensors); no conflict |
| Catalyst monitors | P0420 (0:94E8) and P0430 (0:9500) have call sites. Their enable, R89 bit 0 (0:94DF, set at 8:769C) and the 1:273A compares at 0:951E and 0:95BB, is not traced yet. | FACT (sites) |
| Temperature unit of the thermistor curve 1:20C6 | Batches 1 and 3 read ECT and ACT as °C, 1 per count after / 16. This is strong INFERENCE from the -63..127 clamp. Batch 2's entry for the same curve reads its output as 1/8 °F. | CONFLICT (both INFERENCE) |
| 1:25CC = 02 | In RUTH it selects one of three clock tables (1:857E, 85DA, 8636, scaled 18 : 21 : 24), so 18 MHz (INFERENCE). The RZASA notes read the same byte as a cylinder count. | CONFLICT |
| 1:3F04 = 00 | It gates three paths: HSI1 in the HSI mask (8:2458-246E), the HSO9 routine (0:2C38) and knock advance stepping (8:E134-E13B). The draft names it only for the last. | FACT (gates), name INFERENCE |
| Knock | Only P0325/P0326 are set, so there is one sensor (INFERENCE). Knock advance stepping is off in this calibration (1:3F04 = 00). | INFERENCE |
| Displacement | 2543 / 2544 / 2495 cc; the ROM holds no traced constant | CONFLICT |
| Torque | 220 N·m in the manual, 224 N·m in Wikipedia | CONFLICT |
| Speed limit | 6925 rpm in the manual, 6936 in fordbook; the ROM cuts fuel at 7000 | CONFLICT |

## What is left

- **0:43CB takes 7 inline bytes**, which the census listings do not model. The bytes after its 22
  call sites (4 in bank 0, 12 in bank 8, 6 in bank 9) are misdecoded. The traces near those sites
  need re-checking.
- **Roles not traced:** most of task 81 (the gear-indexed block), tasks 12, 16, 18, 29/6, 32, 39,
  52, 54, 70, 83 and 87, the 9:8649 half of task 69, the idle-air controller terms (0:8EAA, 9:7B87),
  and tasks 59, 71 and 73, which 1:4D32 = 00 turns off.
- **Units:** most cell and Y units are raw counts. Not traced: MAF flow 0x1312, air per event
  0x0170, TP above closed 0x017A, vehicle speed 0x1019, the torque units, and the timers (Rc8,
  0x17DE, 0x173A, 0x174E, 0x1722; the timer table 8:8394 and the descriptor loop 0:72A7-7323).
- **Flags whose writers are not traced:** R61 bit 2, R56 bit 6, bit 3 of 0x1140, 0x1577 bit 7,
  R72 bit 2, Rca bit 7, R69 bit 5, R56 bit 2, byte 0x0286, 0x133C, 0x3AC bits 4/5, the byte
  0x102D and the gear byte 0x12CB.
- **Missed lookups are possible:** sites reached only through indirect control flow (8:24F8,
  8:2503, jump tables, interrupt code), the untraced index ranges of 23 arrays, and calibration
  used through filters or compare arrays. 1:3896 is reached by no background task.
- **Enables not traced:** the catalyst monitors P0420/P0430 (R89 bit 0, the 1:273A compares at 0:951E
  and 0:95BB), and what the HSO8 receiver does with the 0x0800 words of the low-speed block (0:30B7-30DB).
- **Not traced at all:** the A/D channel map (ECT, ACT, TP, MAF, HEGO through the external
  converter on serial ports 0x15/0x17/0x19), idle rpm targets, injector flow, displacement
  scaling, the IMRC switch rpm, what the four duty-cycle outputs drive, and the vehicle-speed input.
- **Hardware (UNKNOWN):** the coil packs, whether EDIS is a separate module, the injector size and
  the cam timing.

## How to redo it

- Listings: `eec-dis <rom> <bank>:<start> <count>` on RUTH, for example `8:2000`.
- Bytes: bank `b` at file offset `slot(b) x 0x10000`, with slots 0, 1, 8, 9 → 0, 1, 2, 3. Bank 1 is
  at 0x10000. Everything below 0x2000 in each bank, and 1:E000-FFFF, is padding.
- Census: follow `census-method.md` §2-§5. Scan banks 0, 8 and 9 for calls to the entries above,
  skip the inline bytes, and join each `ad3w` from a calibration base to its next lookup call.
- Check one entry: read the inline words after its call site, add the base register value, and
  walk the (x, y) pairs from the type maximum down to the type minimum.
- The scratch scripts, listings and JSON files of the census and the traces were not kept. Paths in
  the traces such as `census/dis/…`, `define/b1/…` and `rom-scout/dtc-sites-all.txt` name that
  scratch workspace.

## RUTH and the Cosworth 2.9 24v (BOA/BOB)

RUTH full build step R6 (`emulator/docs/plans/ruth-full-build.md`), written 2026-11-28 after R4.
RUTH (ATAFF, 1997 Mondeo 2.5 V6, EEC-V) is the closest public stand-in for the owner's end-goal
engine, the Scorpio Cosworth 2.9 24v BOB (EEC-V, catch code EXIT, strategy ABAR0). **No BOA or BOB
image is public** (FACT, `../../09-calibrations/roms/wanted-scorpio-24v.md`), so every BOB value
below is documentary, and nothing on the BOB side has been checked against code. The BOA
(EEC-IV, EMA-100, 1991-93) is compared with ANY1 in `../edis-native/ANY1-vs-BOA.md`; RUTH says
little about it beyond the engine family, so this section is about BOB.

Labels as the rest of this folder: FACT (code, a run, or a document that says so, cited),
INFERENCE (reason given), UNKNOWN, CONFLICT. "Transfers" means what a BOB profile can take from
RUTH's work as it stands; the label is on that verdict.

Sources for the BOB side: [CAT] `../../09-calibrations/strategy-catalog.md` (BOB section, with
its sources [EVT], [ET20343], [ET20345], [ATP], [FSOBD]); [WANT] `wanted-scorpio-24v.md`;
[FAM] `../boards/eec-v/families.md`; [C104] `../boards/eec-v/connector-104.md`; [BOA]
`../../../emulator/definitions/engines/ford-cosworth-boa-2.9-24v.toml` (its note quotes the
fordscorpio 24-valve page, S-FS24V); [IGN] `ignition-hardware.md` (fordbook on manual and
automatic Mondeos); [PLAN] `../../../emulator/docs/plans/evidence/eec-v/build-plan.md` V5b.

### What transfers, and what will differ

| Area | RUTH (as built, R1-R5) | BOB | Transfers to a BOB profile | Label |
|---|---|---|---|---|
| Processor and machine | EEC-V 8065: the V2 machine model, expander, device window at 0x0C00, 40-source interrupt controller (FACT, runs) | "the new extended EEC V engine management system" (FACT [CAT]); MLE-221/221A (FACT [CAT]); 8065 not stated | The machine model, if BOB is an 8065 | INFERENCE: every EEC-V box of the period traced here is an 8065, and a 2-bank layout is an 8065 layout ([FAM]) |
| Image layout | 4 banks, 256 KB (FACT) | 2 banks, 112 KB, the first 0x2000 of each bank null (FACT that the owner says so [CAT]) | The loader already maps a 112 KB two-bank image (banks 1 and 8, `src/image.rs`); identity, checksum and the bank map are BOB's own | FACT (code) for the loader; the rest waits for a dump |
| Crystal | 18 MHz clock tables, 6,000,000 states a second (INFERENCE, strong) | UNKNOWN | No: `[machine] states_per_second` is read from BOB's own tables | UNKNOWN |
| Strategy | ATAFF, 1997 | ABAR0 (copyright 1994, FACT [FSOBD]); one car reflashed to ABAT0 (FACT [WANT]) | **No address transfers.** Every RAM, scalar, table, function, task and chain entry in this ledger is ATAFF's; ABAR0 is another strategy on another bank count. What transfers is the method: the census, the listing tools in `tools/`, the probes, the R1 cursor check | INFERENCE (strong): different strategy names and layouts; how close the code is waits for an alignment against ATAFF |
| Engine | Duratec 25: 2544 cm3, 60 degree V6, 24 valves, IMRC (FACT, the engine file) | Cosworth 2.9 24v: 2935 cm3, Cologne block, 24 valves (FACT [BOA]) | No: a BOB engine file starts from the BOA file plus BOB's changes: variable-resonance intake, two simplex cam chains, EGR, shortened heads (FACT that S-FS24V says so, [BOA] note) | FACT for the differences listed; the BOB file is not written |
| Cylinders, firing order, PIPs | 6, 1-4-2-5-3-6, 6 PIPs a cycle (FACT, ROM 1:4834, 1:2BB0) | 6, EDIS-6 (FACT [CAT]); 1-4-2-5-3-6 (INFERENCE, [BOA]: the BOB manual for the same block and crank) | The values (`pips_per_rev = 3`), to be confirmed from BOB's PIPsC byte | INFERENCE |
| Air metering | MAF on the external converter (ext:1), ROM curve and its unit traced (FACT, R3) | hot-wire MAF (INFERENCE, search summary [CAT]) | The plant's MAF path; not the curve or the channel | INFERENCE |
| Injection | sequential, six HSO channels, channel = cylinder - 1 (FACT) | sequential multipoint (FACT [CAT]) | The plant's per-port fuel model; the injector channels and slopes are BOB's | FACT for the kind; channels UNKNOWN |
| Ignition | SAW on HSO 8 to a stage **inside the module**: manual Mondeos have no separate unit (FACT [IGN]); the profile restarts the SAW counter per pulse and takes multi-spark to 1250 rpm, both INFERENCE about that internal stage (R4d) | **external EDIS-6** module on the wing; PIP, SAW and IDM on pins 23/48/49/50 (FACT [CAT], [C104]); which of 48 and 50 is SAW is a CONFLICT | The SAW encoding (every native strategy in the corpus shares it); **not** `saw_counter = "restart"` or `msd_max_rpm`: a BOB profile starts from the EDIS module model's defaults (accumulate, 1200 rpm) until BOB's module is measured | FACT for the external module; INFERENCE for the rest |
| Camshaft signal | HSI 6, re-phasing the cylinder counter (INFERENCE name) | CMP on pin 76 (FACT [C104]) | The plant's CID drive (`driven_hsi` with `cid`); the HSI channel is BOB's | UNKNOWN until a dump |
| Transmission | manual MTX-75; ATAFF's automatic block is switched off by 1:36F3 = 00, 167 entries never run (FACT, r2-transmission.md) | automatic only, A4LDE with electronic shift control (FACT [CAT]) | Nothing from RUTH's runs: BOB needs the automatic path RUTH never exercised. The system's automatic plumbing (`[plant.transmission]`, capture inputs, solenoid pins: automatics plan, FTE1's 4R70W) is the base; an A4LDE transmission file does not exist | FACT for both gearboxes; the A4LDE file is work to do |
| Variable intake | IMRC, device channel 1 bit 3, opening from about 3275 rpm (FACT, R2) | variable-resonance intake (FACT [BOA] note) | No: a different device; its output is BOB's | FACT |
| EGR | EGR loop with pressure feedback (ad:7) and the EVR duty on device channel 6; monitor off (FACT, R2/R4a) | EGR fitted (FACT [BOA] note) | The pin kinds and the feedback model R9 builds for RUTH; the EGR type is BOB's | INFERENCE |
| Oxygen sensors | two upstream HEGOs on ext:2/ext:3 (INFERENCE for the banks), downstream off (1:273A = 00) | count UNKNOWN (listed to settle in [PLAN] V5b) | The HEGO input network keys, if BOB's sensors are on the external converter | UNKNOWN |
| Keep-alive memory | 0x0800-0x0BFF: the signature pages and the adaptive fuel tables RUTH checks only on a KAM loss (INFERENCE, R5 after the merge) | UNKNOWN | The method: find the signature bytes and every table the strategy checks only on a loss; not the range | INFERENCE |
| Diagnostic bus | SCP bus controller in the companion window (`[machine.scp]`, R3), node 0x10, OBD-II requests answered (FACT, runs) | an OBD tool read a 1995.25 module's part number and strategy (FACT [FSOBD]), so a diagnostic link exists | The bus controller model, if ABAR0 drives the same controller | INFERENCE: [PLAN] V5b reads BOB's PATS as CDAN-like SCP; its registers are BOB's to trace |
| PATS | route (c) by default (PATS mapped out of the tune), route (d) the module on the bus (FACT, owner and R3) | a separate PATS module on 1996 and 1998 units (FACT [CAT]); whether a 1995 EXIT has PATS is UNKNOWN | Routes (c) and (d) as mechanisms; the switch byte, the query and the answers are BOB's | INFERENCE |
| Codes | OBD-II words, 2-byte records with a stored bit (FACT, R3/R4c) | UNKNOWN | `[self_test]` records as a form; table, layout and format are BOB's | UNKNOWN |
| Connector and pins | 104-pin PCM (FACT, the Mondeo manual quoted in `ignition-hardware.md`); RUTH's signals carry no connector pins | 104 pins with a known map: injectors on 75, 101, 74, 100, 73, 99, or 70, 96, 20, 95, 93, 94 on a PATS board; fuel pump relay 80 (54 with PATS); idle valve 83; KAPWR 55; CMP 76 (FACT [C104]) | No: BOB's ledger gives its signals connector pins from [C104], for the board variant it is | FACT |
| Device outputs | `[machine] device_select` with selects FE FD FB F7 7F and DF (FACT, R4a) | UNKNOWN | The mechanism; the same codes in FTE1 suggest a shared device, but BOB's must be read from its ROM | INFERENCE |
| Plant and system work | N1 breathing, the fuel scaling read from the ROM, the capture divider, held switch inputs, `msd_max_rpm`, optional roles | (applies to any strategy) | Yes: these are generic mechanisms, with no RUTH value in the code | FACT (code) |
| Vehicle | Mondeo 2.5 V6 MTX-75 file (FACT, R5) | Scorpio, automatic; mass, gearing and tyre not sourced | No: a Scorpio vehicle file is needed | UNKNOWN |

### What a BOB dump settles first

The order of `[PLAN]` V5b, in RUTH's terms: load and identity (the two-bank map is ready); the
strategy family by aligning the listing against ATAFF and FTE1; the processor's crystal; the A/D
and expander scan list; the ignition selector, PIPsC and the SAW channel; the injector channels;
the automatic block's switches and outputs; the PATS switch and query; the device select codes; the
keep-alive signature bytes. Each is a step this folder took for RUTH, with its tool in `tools/`.

## Files

| File | What it holds |
|---|---|
| `rom-scout.md` | The engine scout: cylinders and firing, injectors, crank and cam inputs, spark output, knock, MAF and emissions fault sites, rev limit, IMRC, crystal byte, gearbox byte, comparison with CDAN4 and CCAQA |
| `census.tsv` | One row per lookup structure: address, kind, dims, base, call sites, inputs, routines, tasks, batch, size, hint, `entry` (the draft entries) and `undefined_reason` (empty: every row has an entry) |
| `census-method.md` | How the census was made: the lookup routines, the inline arguments, the call-site search, the inputs, the batches, the scalars and what is likely missed |
| `trace-1.md` | Batch 1, fuel and transient: per-entry evidence, sections A1-G8 |
| `trace-2.md` | Batch 2, transmission, idle and other, by routine |
| `trace-3.md` | Batch 3, spark and ignition: final spark, base spark, torque model, knock, misfire, gates |
| `definitions-draft.toml` | The merged draft entries in ledger syntax. A draft for EEC-V V3 that no loader reads. |
| `ignition-hardware.md` | What the 1997-2000 Mondeo workshop manual (303-07B 2.5L, 303-14) and a Haynes-derived text say about the ignition hardware: the PCM decodes the 36-1 crank sensor into PIP and triggers the wasted-spark coil pairs, with no separate module; quotes and sources |

The engine and car files: `emulator/definitions/engines/ford-duratec-2.5-24v-v6.toml` and
`emulator/definitions/vehicles/mondeo-2.5-v6-mtx75-1997.toml`. They hold placeholder values for
fields no source gives (`manifold_volume`, `inertia`, cam timing, friction, model terms, `crr`,
driveline efficiency), each labelled INFERENCE with the reason in its `src`.
