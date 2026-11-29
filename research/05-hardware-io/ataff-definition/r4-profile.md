# RUTH (ATAFF) R4: the engine profile in the ledger

2026-11-28, branch `claude/affectionate-albattani-xd77hv`, RUTH full build step R4
(`emulator/docs/plans/ruth-full-build.md`). Labels as the other notes: FACT = code bytes, a run or
a fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN. Addresses are
`bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`. Each sub-step below was committed
with its test.

## R4a. The device channels and RUTH's pins

- `[machine] device_select = "0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB 0xF7 0x7F odd 0xDF"`.
  FACT: the five select codes are the ROM bytes 1:7CBD-1:7CC1 (FE FD FB F7 7F, read today), which
  loop A (0:2414-0:2485) writes to 0x0C8B before each driver byte R9B-R9F; loop B
  (0:26FE-0:276B) writes 0xDF to 0x0C8B, then the word 0x0C82 with R99 or R9A in the low byte and
  1 or 2 in the high byte (0:2710-0:2721). So channels 0-4 are R9B-R9F and 6 and 7 the EGR and
  idle-air duties (`r2-io-monitors.md` section 3.1).
- `signal.isc` moves from `dev:0x0C82.2` to `dev:0x0C82.7` in the same change. Run: at a warm
  idle the plant's idle-valve duty is 32.5 % with R9A = 83 (83 / 255).
- New signals with their R2 traces: `egr` (channel 6), `mil`, `fan_low`, `imrc`, `ac_cut`,
  `fan_high`, `evap_vent`, `heater1`, `heater2` (bits of channels 0, 1, 3, 4), and the inputs
  `acp` (ad:5), `psp` (ad:6), `dpfe` (ad:7), `imrc_mon` (ad:13), `purge_mon` (ad:15), `knock`
  (ext:6). Names are INFERENCE where R2 left them so. EGR is named `egr`, not the plant's `evr`:
  the plant's EGR model takes an `lso` or `dco` pin, and RUTH's EGR monitor is off (mask 1:6816).
- Test `ruth::ruth_drives_its_device_outputs`: at a warm idle every `dev` signal reads RUTH's own
  driver byte (the duties R99 / R9A over 255, each bit its byte's bit).

## R4b. The dashboard (`dashboard`)

- `[readings]` maps every required role to traced RAM: `rpm` 0x0176 (rpm x 4), `cranking` and
  `underspeed` R5F bits 7 and 2 (R3), `ect_f` / `act_f` Rc5 / Rc6 (2 degF a count), `vbat`
  0x1238, `bp_inhg` the learned barometric pressure 0x089B (default 1:3785 = 0xD8 = 27.0 inHg
  until the learn at wide open), `maf` 0x1312 (raw word; 0.142574 kg/h a count), `spark_adv`
  0x121E (unit now "deg BTDC"), `pw_ms` bank 1's word 0x1208 (the fuel-metering part: it leaves
  out the injector offset 0x02C6, `r3-fuel-scaling.md` section 3), `lambse1` 0x120C (unit now
  "lambda" as the role wants), `closed_loop = "!ram.open_loop"` (R60 bit 4), `load` 0x1314.
- **`synced`**: new `ram.synced` = R72 bit 7. FACT for the code: set at 0:4083 where the
  cylinder counters Rcb and Rcc are zeroed at the reference (routine 0:4052, called from 0:2187),
  cleared when the camshaft signal re-phases the counter (0:2834, 0:2875) and with the time since
  the last PIP (8:4BF2). Runs: set about 0.4 s into cranking (with the cam sensor connected or
  not), held while running, clear after a stall. INFERENCE (strong) that it is the sync flag.
- **`lugtmr` is now an optional role** (generic; `ledger-format.md` §4.13): nothing but the
  session's readings output used it, and RUTH has no traced counterpart of GUFB's lug timer
  (0x145, the load-management spark blend). Without the role the reading is `null`. GUFB's
  readings golden prints it as `Some(32)` (the type, not the value, changed).
- Not mapped at R4: `fuel_in_sync` (no sequential-fuel flag traced then). Since R4f it is R72 bit 6
  (section R4f).
- Test `ruth::ruth_dashboard_reads_its_own_ram`: at a warm idle with the loop closed, the
  readings agree with the plant (rpm within 25, ECT and ACT within 1.5 degC, supply within
  0.2 V, the MAF word within 1 kg/h, the spark within 1 degree); synced and closed loop set.

## R4e. The phase profile (`phase`)

- **Generic change** (R3 `r3-closed-loop.md` section 8 item 1): `tkyon2`, `chkair` and `ectcnt`
  are optional phase roles (`ledger::PHASE_OPTIONAL_ROLES`, `ledger-format.md` §4.17). Without
  `tkyon2` there is no power-up phase; without `chkair` the warm-up checklist has no air item;
  `ectcnt` is read by nothing beyond the profile. No stand-in entries: RUTH has none of the three
  traced (no power-up delay found, secondary air off by 1:3851 = 00).
- `[phase]` is R3's block of section 9.3 as written: the roles from the traced RAM and scalars
  (R3's 98 entries), the five predicates (`no_pip` twice, `stalling`, `closed_throttle`,
  `wide_open`) and the seven-item chain in the ROM's order (9:6CB8-9:7161). `closed_loop` in
  `[readings]` is `!ram.open_loop`, the profile's `olflg` with no `clflg`, so the dashboard reads
  the phase's closed loop (the flag clear and every chain item passing).
- Run (a 20 degC key-on and start): key-on, prime (1 s pump), key-on, prime, crank, underspeed,
  warm-up, closed loop at 48.9 s (R3 saw 28-61 s), open loop at wide open (reason `throttle`:
  0x06DB bit 3 fails first, then bit 6 and R69 bit 6), closed loop again at idle; after a stop,
  crank and prime (the pump runs 1 s past the last PIP), key-on.
- Known limits, from R3 section 8 and labelled there (the first two settled in R7,
  `r7-phases.md`: `tkyon2` is 1:4868 against the power-up timer 0x16CA, and after-start is RUTH's
  fuel path select at 9:7972 through the new `after_start` predicates): the power-up instant reads
  warm-up for the first sample (no `tkyon2`); after-start is never shown (RUTH's table 1:363E has
  no all-zero row); clear flood reads R54 bit 0, which sets at TP 0x8980 while RUTH stops fuel at 0x9600;
  the gate shows the band timers, which in RUTH are the fallback of the exhaust-temperature path;
  the decel fuel cut shows as open loop with reason `pips`.
- Test `ruth::ruth_phases_follow_its_own_flags`: the phase source is the strategy; the
  transitions hold key-on, prime, crank, warm-up, closed-loop in order; wide open is open loop,
  region wot, reason throttle; idle closes the loop again.

## R4c. The stored codes (`obd`)

- `[self_test]` takes R3's stored-code profile (`r3-obd-selftest.md` section 7, unchanged by
  `r3-obd-runs.md` section 5): `code_table = scalar.code_table` (1:79DA, 190 words),
  `stored_codes = ram.stored_codes` (0x0900-0x0A7B), `stored_layout = "records"`,
  `stored_record_bytes = 2`, `stored_mask = 32`, `code_format = "obd2"`; the `obd` capability.
  The `self_test` capability is not declared: RUTH has no STO or STI pin (its test runs on the
  bus, `r3-obd-runs.md`).
- Not done: `self_test.mil`. RUTH's lamp is `signal.mil`, a device bit (R4a); the key takes an
  `lso` bit and is read only under `self_test`. A lamp for a stored-code-only strategy on a
  device bit is UI work (R8), as FTE1's.
- Test: `ruth_obd::a_scan_tool_reads_the_stored_code_after_a_fault_and_a_key_cycle` also checks
  that the session's `stored_codes` (the ledger's records) list exactly the codes mode 03 sends.

## R4d. The car's switches at rest, the pump monitor, the stage's multi-spark limit

- **A/C pressure (ad:5) and power steering (ad:6)** are now driven, held at rest through
  `[plant.inputs] held` (a car with the A/C off and the wheels straight): `acp` 1023, `psp` 0.
  FACT for the thresholds: at or below word 0x8000 RUTH sets R64 bit 4 (0:AC54-0:AC68), which
  forces both fans (8:CDFC, 8:CE20) and inhibits the A/C; above word 0x0200 the switch path
  8:445F sets R57 bit 4, a steering load. INFERENCE for the levels (an open switch to the pull-up,
  a closed one to return; the networks are hardware). Before, the plant's 512 counts held both:
  both fans on at every temperature and a steering load at idle. Real conditions the test names:
  A/C off, wheels straight. Turning either switch is a later input (A/C demand, steering).
- **Fuel pump and its monitor**: `signal.fp = reg:0x0C4C` (the device high time copied from
  0x14C0 by 0:26C3-0:26E4; run: 0xA4 with the pump commanded, 0x02E8 = 0x8000, and 0 with it off)
  and `signal.fpm = port_in:0x0F30.0` (the monitor bit, 0:234C, P0231/P0232 at 0:6DA5-0:6DF5),
  with `[bench] fpm` and `fpm_follows = "fp"`, as FTE1's. Before, P0231 was stored after a warm
  idle (R2 run 3).
- **`[plant.ignition] msd_max_rpm`**, a new optional key (generic; `ledger-format.md` §4.16): the
  ignition stage takes multi-spark SAWs below this speed (absent: the stage model's 1200 rpm).
  RUTH 1250: its band flag R6C bit 6 is set below 1:3EEC (550 rpm) and cleared at 1:3EEE = 5000
  (rpm x 4 = 1250 rpm), FACT (0:30B7-0:30DB, `r2-spark.md` run 6); its stage is inside the module
  (`ignition-hardware.md`), so that it takes multi-spark up to the strategy's own limit is
  INFERENCE. With 1200 the stage rejected every SAW between 1200 and 1250 rpm on each start.
- Test `ruth::ruth_idles_with_its_switches_at_rest`: a start with no rejected SAW; after 60 s of
  warm idle R64 bit 4 and R57 bit 4 clear, both fans off, no P0231 record.

Not done here (inputs with no mechanism yet, or later): the intake-runner monitor following R9C
bit 3 (P1518), the purge monitor (P0443), the EGR pressure feedback, the misfire chip behind the
expander (P1309), the engine-off timer (task 44's hot-restart factor), A/C demand and brake
(LSSI B), fuel level. `r2-io-monitors.md` "Plant inputs R4 must add" lists them.

## R4f. Sequential fuel in sync (`fuel_in_sync`)

Traced 2026-11-29 for the dashboard's SEQUENTIAL lamp. Result: **`ram.fuel_in_sync` = R72 bit 6
(0x0072 bit 6), set = sequential fuel in sync**, mapped as `[readings] fuel_in_sync`.

### The injector scheduler (listing: `tools/ruthdis.py` over 0:3920-0:3B95)

The PIP paths jump to 0:3920 (0:2B11, 0:2C70). It chooses between two branches (FACT):

| Address | What it does |
|---|---|
| 0:3920 | R5F bit 7 (the crank flag, `ram.cranking`) set: the simultaneous branch 0:3933 |
| 0:3923 | R72 bit 7 (`ram.synced`) set: the sequential branch 0:3991 |
| 0:3926 | R5D bit 2 (below) set: the sequential branch |
| 0:3929-0:3931 | 0x17DE (seconds since the start, `r2-spark.md`) below 1:25D3 = 5: the sequential branch; else the simultaneous one |
| 0:3933-0:3939 | Simultaneous branch: sets R5D bit 3, clears R5D bit 2, **clears R72 bit 6** |
| 0:393C-0:398F | When the count 0x0210 runs out it is reloaded and the event gate 0:3AA3 is called for every cylinder from 6 down to 1 (0:3B5A-0:3B8A): all six injectors open together. While cranking this needs the crank pulse 0x02CA non-zero and R5C bit 4 (the count then from 0x06DD); after the crank the count is 2 x cylinders (1:4834 = 6), one less with Rbb bit 0 clear |
| 0:3991 | Sequential branch: clears R5D bit 3, then per bank (0x0210/0x0211, two banks, 1:3717 = 2) |
| 0:39AC-0:39DE | First pass (R5D bit 2 clear) with a non-zero pulse word: the injector index 0x0212 is taken from the cylinder counter Rcc, and R5D bit 2 is set |
| 0:39E4-0:39FB | Next index mod 6, cylinder from the firing-order table 1:2BB0 = 1 4 2 5 3 6 |
| 0:3A06 | R72 bit 7 clear: no timing work (0x0206 = 0) |
| 0:3A16-0:3A36 | R72 bit 7 set and bit 6 clear: the timing words 0x0202, 0x0204, 0x02D2 are zeroed, 0x02C4 = 0x5780 (the sync default, `r7-decel-stall.md`), **R72 bit 6 is set (0:3A21)** |
| 0:3A38-0:3A81 | R72 bits 7 and 6 set: the bank's timing word [0x0202 + 2 x bank] is used against the event |
| 0:3A8B-0:3A9C | Only the cylinder of this bank is fuelled (bank byte 1:2BBE + cylinder: 0 for 1-3, 2 for 4-6) |

R72 bit 6 elsewhere (`tools/probes/xref.py`-style search of the full listings of banks 0, 8, 9 for
`R72`; FACT):

- Set only at 0:3A21.
- Cleared at 0:3939 (simultaneous branch), 0:2834 (the CID edge disagrees with the counter, which
  is re-phased), 0:2875 (the count passes 6 a second time with R5F bit 5 still set, that is with no CID
  edge or reference between; meaning INFERENCE), 0:4032 (in the reference routine 0:400D, with
  0x148C bit 1; not traced further) and 8:4BF2 (the stall: no PIP for 0x0333, 0.8 s at 8:4BE8). Each of these clears
  bit 7 with it (`an2b R72,3F`).
- Read at 0:386E (the bank's timing word 0x0202 is stepped toward 0x02D2 only with it set,
  0:3873-0:3906) and 0:3A16. INFERENCE: these are the timing of the injection against the
  cylinder, which is only meaningful with the count in sync.

The CID handler 0:27E5 (HSI6) with 1:3720 = 01 acts on one level only: a counter Rcc of 6 at the
edge, or the first edge after power-up (R72 bit 0 clear), sets R72 bits 7 and 0 (0:283C); any other
count clears bits 7 and 6 (0:2834). R72 bit 0 (set only at 0:283C, cleared at the stall 8:4BF5) is
"the cam has phased the count" (INFERENCE); it has no bit test anywhere else.

### Runs (2026-11-29, `eec-bench` on RUTH.bin, engine plant, ambient 20, engine-temp 88, `start`)

| Run | Condition | Result |
|---|---|---|
| R4f-1 | start, read 0x5C-0x5F, 0x72, 0x0210 every 50 ms | Cranking: R5D = 0x08, R72 bit 6 clear; R72 = 0xA1 (bits 7, 5, 0) from 1.66 s, still cranking. The crank flag clears at 1.86 s; at 1.96 s R5D = 0x04 and R72 = 0xC1/0xE1 (bit 6 set), held to the end (3.56 s) at 790-910 rpm |
| R4f-2 | as R4f-1, the injector HSO commands | Cranking: 0xA5-0xA0 within 0.5 ms at 1.4069 s, 0x05-0x00 at 1.4213 s (all six together). Idle (4.1-7.5 s): one channel per event, 4 2 5 0 3 1 repeating (cylinders 5 3 6 1 4 2, the order 1:2BB0) |
| R4f-3 | `engine cam_open: true` (the cam sensor unplugged, a real fault), as R4f-1 | R72 stays 0x00 (no sync) throughout. After the crank R5D = 0x08 and the HSO burst stays all six at 1.58 s; from about 6.5 s (0x17DE past 5) R5D = 0x04 and the HSO is one injector an event (2 5 0 3 1 4 at 9.4 s), with R72 bit 6 still clear |
| R4f-4 | start, 7 s idle, `stop` | At 8.56 s (crank flag back, 270 rpm) R72 = 0xA1, bit 6 cleared by the simultaneous branch; 0x20 after the stall |

### Labels

- FACT (code): R72 bit 6 is set only on the sequential branch with R72 bit 7 set, cleared on the
  simultaneous branch and at every loss of sync. FACT (runs R4f-1 to R4f-4): clear while
  cranking, set at the first sequential event after the crank, held at idle, clear after a stall,
  never set without the cam signal.
- INFERENCE (strong): it is RUTH's "sequential fuel in sync" flag, the role A9L's R2E.7 has
  (`research/05-hardware-io/engine-sim-a9l.md` section 5.4: set in the fuel scheduler from the
  sync, gating the synchronised timing). The reasons: it is the scheduler's own state, it needs
  the sync, it gates the injection timing, and run R4f-3 separates it from plain sequential
  firing. What would confirm it: Ford's name for the bit (a strategy book for ATAFF or a
  sister EEC-V V6 strategy), or a vehicle log of the bit.
- R5D bit 2 is **not** the flag: it means only "the sequential index is set" (sequential firing at
  an arbitrary phase in run R4f-3) and is not cleared at the stall (R4f-3, R4f-4). R5D bit 3 is the
  simultaneous branch's mark (also cleared at 0:29C2). Both FACT for the code, meanings INFERENCE.
- UNKNOWN: in R4f-3 R72 bit 7 never set with the cam open, where R4b says the bit set "with the
  cam sensor connected or not". Not traced here (the plant's signature PIP setting, or the
  reference test at 0:4052, may differ from the R4b runs); it does not change the bit-6 result.

Ledger: `[ram.fuel_in_sync]` (0x0072 bit 6, label FACT, name INFERENCE) and `[readings]
fuel_in_sync = "ram.fuel_in_sync"`. Test `ruth::ruth_fuels_in_sync_once_it_leaves_crank`: a start
from the key read every 10 ms, the flag clear on every read with the crank flag set, set after the
crank (two reads), held through 10 s of warm idle, clear once the module calls the stall after a
stop; `ruth::ruth_dashboard_reads_its_own_ram` now reads it set at a warm closed-loop idle.
