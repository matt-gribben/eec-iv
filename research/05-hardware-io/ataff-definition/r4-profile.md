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
- Not mapped: `fuel_in_sync` (no sequential-fuel flag traced).
- Test `ruth::ruth_dashboard_reads_its_own_ram`: at a warm idle with the loop closed, the
  readings agree with the plant (rpm within 25, ECT and ACT within 1.5 degC, supply within
  0.2 V, the MAF word within 1 kg/h, the spark within 1 degree); synced and closed loop set.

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
