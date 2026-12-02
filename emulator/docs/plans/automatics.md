# Plan: automatic transmissions in the engine plant

**Status:** built T1-T10 (2026-11-26/27); full suite and review at the end; planned 2026-11-26 (Fable's design, on `research/05-hardware-io/ford-automatics.md`,
`research/05-hardware-io/boards/eec-v/fte1-transmission-v4r.md` and
`research/05-hardware-io/boards/eec-v/fte1-extra-inputs-v4r.md`). Building on `eecv-v4`.

**The owner's rule** (AGENTS.md, restated 2026-11-26): nothing is hardcoded for one engine, gearbox,
vehicle or strategy. A gearbox is a definition file; a strategy maps its own pins and registers
through its ledger; the plant code is generic. FTE1's 4R70W is the first user, as test data and
definition files only. Typed errors, bounded parsing, `Arc` for shared definitions.

## 1. The transmission file (`definitions/transmissions/<id>.toml`, schema `transmission/1`)

Loaded by `TransmissionDef::find` beside `VehicleDef::find` (`src/defs.rs`). Values are
`{ v, unit, label, src }`.

- `[gears]`: `forward` ratios, `reverse`, `shift_time`.
- `[lever]`: `positions` (e.g. P R N OD 2 1); per position `[lever.range.<pos>]`: `drive`
  (`none`, `reverse`, `forward`), `park`, optional `hold_gear`, `max_gear`, `min_gear` (the
  hydraulic limits, applied after the truth table).
- `[solenoids.<role>]`: `kind` (`on_off`, `pwm`, `vfs`), `resistance`; the TCC's `apply_duty`,
  `release_duty`; an on/off solenoid's optional `response` (s: its shift valve 90 % of the way
  after a change of drive, first order, on at half way; absent, it follows the drive at once).
- `[[shift_table]]`: `lever = [..]`, `pattern = { ss1 = .., ss2 = .. }`, `gear`. An all-off row is
  required (the failsafe); `unknown_pattern = "hold"`.
- `[[hydraulic_shift]]`: `from`, `to`, `up` and `down` curves of output rpm against throttle,
  optional `gate` (a solenoid role). AOD: all rows; A4LD: 1-2, 2-3 plain and 3-4 gated; 4R70W none.
- `[converter]`: `k_factor` and `torque_ratio` against speed ratio, `overrun_k`, `lockup` (`solenoid`, the
  role whose duty applies it; `gears`, `capacity`, `apply_time`).
- `[sensors.range]` (`analog`: `resistance` per position, `pull_up`, `vref`; `digital`: `lines`;
  `neutral_switch`), `[sensors.tft]` (curve, pull-up, `rise_over_coolant`, `time_constant`),
  `[sensors.oss]`, `[sensors.tss]` (`pulses_per_rev`).

The vehicle file names one: `driveline.transmission = "<id>"` in place of `driveline.gears`
(exactly one of the two). Manual vehicles are unchanged.

## 2. The plant

`src/gearbox.rs`: `Gearbox { lever, gear, ratio, shift_t, turbine_rpm, lock, tft_c }`, held by
`EngineSim` as `Option<Gearbox>`, out of `EngineState` (pinned hashes). The coupling in `physics()`
becomes one call; the manual arm is today's clutch code moved verbatim.

- Gear: the solenoid pins through the truth table for the lever, the lever limits, else the
  hydraulic rows; key off = all solenoids off.
- Shift: the ratio ramps to the new gear's over `shift_time` (the engine-speed fall the strategy's
  shift monitor wants comes from this on a road run).
- Turbine: kinematic in gear; follows the engine in P/N. Converter: impeller torque (Ne/K(SR))^2,
  turbine torque TR(SR) times it. Lock-up: clutch torque clamp(k x slip, capacity x lock), lock
  ramping over `apply_time` with the TCC duty at or above `apply_duty` in an allowed gear.
- Fluid temperature: first order towards coolant + `rise_over_coolant`.
- Dyno for an automatic: `hold_speed` (rollers at a road speed, engine free); `hold_rpm` stays.
- Lever: `ctl.lever`, default the park position; `ctl.gear` ignored for an automatic.

## 3. Ledger mapping (strategy data)

- `[signals]` roles: outputs `ss1`..`ss4`, `ccs`, `tcc`, `epc`; inputs `range` (or
  `range1`..`range4`), `tft`, `oss`, `tss`, `vss`, `tcs`, `boo`, `epc_monitor`. `[plant.transmission]`
  for strategy-side numbers (`epc_full_scale`, optional `range_counts`).
- New pin kinds: a device channel bit `dev:0xHHHH.<ch>.<bit>` with `[machine] device_select` (a
  select register and its codes, so a channel selected through a register is not collapsed); a
  capture input `cap:0xHHHH` with `[machine] captures` (stamp, periods, bits, count rate: the plant
  sets a frequency, the bus derives stamp and period from machine time); a register output
  `reg:0xHHHH`. FTE1's addresses, codes and count rate live in its ledger only.

## 4. Build steps

| Step | Work | Tests |
|---|---|---|
| T1 | `TransmissionDef`, schema, `4r70w.toml`, vehicle link | `transmission_file_parses`, `vehicle_names_gears_or_a_transmission_not_both`, `shift_table_needs_a_failsafe_row` |
| T2 | `device_select` and `dev` bit pins | `a_select_register_keys_device_channels`, `the_odd_byte_rule_stands_without_a_select` |
| T3 | `captures`, `cap:` and `reg:` pins | `a_capture_reads_stamp_and_24_bit_period`, `a_register_pin_reads_its_byte` |
| T4 | transmission roles, `[plant.transmission]`; ledger-format | `ledger_format` cases |
| T5 | `gearbox.rs` pure functions | `truth_table_selects_the_gear`, `all_off_is_the_failsafe`, `hydraulic_rows_shift_by_speed`, `converter_stalls_and_couples`, `lockup_pulls_slip_to_zero` |
| T6 | wire into `EngineSim`, lever, `hold_speed`, sensors driven | `engine_natural` hashes unchanged, `an_upshift_drops_engine_rpm` |
| T7 | FTE1 ledger, a Thunderbird vehicle file | `fte1_reads_the_lever`, `fte1_drives_through_its_gears_and_locks_its_converter` (tests/eec_v_trans.rs) |
| T8 | routine (`lever`, `hold-speed`), session, bench | parse and refusal tests |
| T9 | UI: lever control, readouts | controls tests |
| T10 | `a4ld.toml`, `aod.toml`, `e4od.toml` | `the_other_automatics_read_and_behave` |

Faults the plant must keep away on FTE1: P0705-08, P0711-13, P0720/21, P0500/03, P0781-83,
P0751/56, P0741, P0743/50/55, P1747. Deferred: an EPC feedback law, slip heating, digital range
lines, TSS, coast clutch, self-test switch cycling.

Pitfalls: `tests/engine_natural.rs` pins plant state hashes (keep the manual arm identical); VET1
keeps its `gears`; capture stamps from machine time, not the physics step; sample solenoid bits
from the latched channel only.

## 5. Built notes

- T7 (FTE1): with the 1997 Thunderbird file (3.27 axle, 215/70R15, 8000 pulses per mile) FTE1
  reads every lever position in its own TR windows, starts in 1st, shifts 1-2 near 24 mph and 2-3
  near 41 mph at 45 % throttle, takes 4th and locks its converter (duty 0x8000, slip 0) at 18 %,
  with its OSS and VSS words within 3 % of the plant and P1000 its only code. It is started on the
  dyno: its idle-air output is not traced (the ledger's `isc` is a placeholder), so it cannot idle
  free; at 25 % throttle it runs lean (λ about 1.3, the open-loop fuelling item) and the converter
  pulls it down in gear. TFT stays a held input until FTE1's thermistor pull-up is traced.
- T8: routine `lever NAME`, `hold-speed MPH|off`; session and eec-bench `lever`, `hold_speed`;
  the engine status carries `gearbox` (lever, range, ratio, output and turbine rpm, slip, lock-up,
  duty, fluid temperature, solenoids).
  - Changed 2026-12-02 (the emissions-cycles plan's E1a rule, brought forward so the built-in drives
    written for a manual run on an automatic): in a routine, `gear N` on an automatic puts the lever
    in its neutral position and any forward gear or `gear top` in its drive position (the
    transmission file's first forward position with no gear held or capped: D, or OD), where the box
    picks its own gear; `launch` is only noted, as an automatic has no clutch to slip. Before, both
    were refused. The session's and eec-bench's `gear` and `launch_rpm` fields still refuse an
    automatic (use `lever`).
- T9: on an automatic the Vehicle tab's Gear choice is the lever (its file's names), usable on the
  dyno; Lock-up stands beside it; Gear shows the range with the lever; Turbine speed and Lock-up
  readouts (disabled with the reason on a manual car).
- T10: `e4od.toml` (table with the all-off 4th failsafe, on/off clutch, coast clutch solenoid),
  `aod.toml` (hydraulic rows only; D holds out 4th; its direct drive is a lock-up with no solenoid,
  applied in 3rd and 4th: the 40 % that still slips in 3rd is not modelled), `a4ld.toml` (1-2 and
  2-3 hydraulic, 3-4 gated by its solenoid, on/off clutch). Shift curves, converters and manual
  ranges are INFERENCE where the note found nothing. No strategy is linked to them yet.
- Park (owner, 2026-11-27): the pawl locks the output shaft, and through it the driven wheels, at
  any speed. A moving car skids to a stand on them: sliding friction (`wheels.slide_friction`)
  times the weight on the driven axle (`body.driven_axle_share`), the brake on the other axle;
  without the two vehicle values locked wheels slow it as the plant's full brake does. The turbine
  and the engine stay free (nothing is applied in the box).
- Vehicle `[evap]` (FTE1 held-inputs trace, 2026-11-27): `max_flow` (the purge valve's flow fully
  open at full vacuum), `response` (s) and the curve `[evap.flow_sensor]` (flow to volts). The
  plant averages the strategy's `signal.purge` pin over the response, passes `max_flow` x opening
  x an orifice's share at the manifold pressure ratio (choked below 0.528), and drives
  `signal.purge_flow` through the curve where `driven_ad` names it. Purge vapour's effect on the
  mixture is not modelled (FTE1 has no purge fuel term: its closed loop takes it).
- EXIT's A4LDE (2026-12-01; research/05-hardware-io/abar0-definition/r-transmission.md): the
  second strategy on its own gearbox, an 8065 whose shift solenoids A-C sit on the I/O expander.
  Generic additions: the pin kinds `lso_x:<A-D>.<bit>` (an expander output latch bit) and
  `lsi_x:<A-D>.<bit>` (an expander input line), `[plant.inputs] monitors` (a driver's monitor
  line through its load, the open-circuit level with none: a solenoid role's load is there only
  with the gearbox that has it, so a manual car reads its lines open), `tss`/`oss` on HSI pins
  (a square wave retuned without restarting), and `[plant] vss_pulse_us` (a short road speed
  pulse resting low). `a4lde.toml` takes EXIT's own gear table (1:213C) as its shift table
  (INFERENCE: no A4LDE or 4R44E chart was found), the A4LD ratios, and a converter K of 185 at
  stall from the A4LD's 2550-2950 rpm stall behind the 4.0 (the 4R70W's 140 stalled the BOB as
  the car crept off in D). `ford-scorpio-24v-auto-1995.toml` links it (3.64 axle). On a 30 %
  pull from rest in D, EXIT starts in 2nd (an expander switch input, LSI B bit 7, reads active
  under the loopback: r-transmission.md section 9), shifts 2-3 between 6 and 13 mph and 3-4
  between 34 and 37 mph (one-second samples),
  and at 12 % in 4th applies its converter clutch (duty about 0x6F00, plant lock-up 0.93-0.96,
  no slip) from about 50 mph; in 1 it commands 1st (A and D). Its TSS reading and its filtered
  road speed follow the plant within 3 %, and no gearbox code is set (tests/exit_trans.rs).
  Open: the A4LDE's own truth table, converter and clutch duty figures; the switch on LSI B bit
  7; the purge valve's monitor (P0443 on a drive, LSI D bit 6 or LSI C bit 1, not mapped).
- A4LD (2026-12-01): `ford-scorpio-24v-auto-1991.toml` links `a4ld` for GTAS4 (1GAA) and
  7af4e252 (BABY), whose ledgers map `tcc` (HSO 1, on/off) and `ss34` (LSO 4). On a road run at
  25 % the box takes 1-2-3 on the file's hydraulics, the module energises the 3-4 solenoid near
  42 mph and the clutch near 43 mph, and no code is set; the kickdown switch (a new driver
  control, `kickdown`: on with the throttle wide open) drops it to 3rd and unlocks. The modules'
  own speed-over-rpm check (3rd 94-127, 4th 64-93 on their scale) agrees with the vehicle file.
  Research: `research/05-hardware-io/boa-definition/GEARBOX.md`; tests `tests/boa_trans.rs`.

## 6. The gearbox connector unplugged (a plant condition)

Built 2026-12-01 for the BOA modules (GTAS4, BABY; research
`research/05-hardware-io/boa-definition/GEARBOX.md` section 7): how a module behaves when its
automatic is not connected, as in a swap into a manual car.

- **One place.** `ignition::Faults::gearbox_unplugged` (the session's engine controls; snapshots
  carry it) says the connector is off; `src/trans_connector.rs` says which signals it carries
  (`GearboxConnector::of`: the ledger's `[plant.transmission] connector`, else the gearbox roles
  of §3 and the car's transmission file's solenoid roles) and what each does unplugged.
  `GearboxConnector::load_present(unplugged, pin)`, through `EngineSim::load_present(pin)`, is the
  one rule every consumer asks.
- **Solenoids** (`Line::Output`): no load. The valve body reads them off (`read_gearbox`), and the
  output monitors see no load: the 8061's OCC bench model drops them (`BenchPlant::disconnect`).
  An 8065 expander's solenoid monitor input that takes a "load present" flag sets it from
  `EngineSim::load_present` for its solenoid's pin (the hook for EXIT's gearbox).
- **Analogue inputs** (`Line::Analog`, range and fluid temperature): the open-wire level the faults
  framework gives (`faults::wire_level` on the signal's `class` and `open`); where the ledger has
  none, or has it UNKNOWN, the input is left as it is and the status says `not modelled`.
- **Speed sensors** (`Line::Pulses`, `cap:` or `hsi:`): no pulses. The plant asks
  `GearboxConnector::stops_pulses` for the output and turbine shaft captures and the road speed
  (its `hsi:` pin or capture); a speed sensor driven elsewhere asks the same.
- **Other pins** (a switch on the connector): listed, not modelled. Any output pin kind counts as a
  solenoid drive (`Pin::is_output`), the expander's `lso_x` bits included, so EXIT's shift
  solenoids A-C lose their load too.
- **EXIT** (2026-12-01, r-transmission.md §11): with the connector unplugged on its automatic it
  starts and idles as plugged in, stores P0743, P0755, P0760 and P1754 in Park (P0715 and P0750
  as well on a drive), and holds 3rd, the all-off failsafe, in D. Its range and oil temperature
  open levels are not traced, so those inputs are left as the plant drives them.
- **Selected** by the session and eec-bench engine field `gearbox_unplugged`, the routine step
  `fault gearbox-unplugged on|off` (put back when the routine ends), and the Vehicle tab's
  Gearbox unplugged switch beside Dyno and Rollers hold. Any car whose ledger names gearbox
  signals, automatic or manual, on the road or the dyno; refused where the ledger names none.
- **Status:** the engine status's `gearbox_unplugged` and `gearbox_connector` (each signal, its
  pin, kind and what it does unplugged).
- Tests: `trans_connector` unit test; `tests/boa_trans.rs` (the BOA's connector, its findings).
