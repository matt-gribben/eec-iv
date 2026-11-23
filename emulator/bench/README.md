# eec-bench: drive the EEC-IV emulator with JSON lines

`eec-bench` runs a Ford EEC-IV engine computer (Intel 8061) in emulation and lets a script or an
AI agent drive it. You send one JSON request per line and get one JSON response per line. You can:

- load a ROM image and run it on emulated time;
- set its inputs (A/D channels, HSI pins, square waves such as a crank signal), read them back,
  or plug in a simulated engine;
- watch its outputs (LSO port changes and HSO commands);
- read and write its RAM;
- edit its calibration;
- snapshot and restore the whole machine, and compare RAM between snapshots;
- list the calibration tables the strategy is reading, and the built-in definition where one
  applies;
- disassemble its code;
- run scripted drives (routines);
- list and read the strategy ledgers;
- talk to a strategy over its DCL link (Ford's diagnostic serial link), where its ledger has a
  `[dcl]` profile;
- save the session's command log and replay it.

It is a thin front end. Every command is defined once, in the emulator core
(`emulator/src/session.rs`), and this crate only maps JSON to those commands and back. The planned
MCP server and the UI use the same command layer
(`emulator/docs/plans/definition-workbench.md`).

Send `{"cmd":"help"}` for every command and its fields (generated from the same table the parser
checks requests against), or `{"cmd":"help","command":"run"}` for one.

## Build and run

```bash
cd emulator
cargo build --release -p eec-bench
ROM=../research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin

# Interactive: one request per line on stdin, one response per line on stdout.
./target/release/eec-bench $ROM

# A script: run every line of a file, then exit.
./target/release/eec-bench $ROM --script experiment.jsonl

# One-off.
echo '{"cmd":"run","seconds":2}' | ./target/release/eec-bench $ROM

# Replay a saved command log (see "Command log and replay").
./target/release/eec-bench --replay experiment.log.jsonl
```

- **The ROM argument is optional.** With it, the image is loaded first and the load response is
  the first output line. Without it, send a `load` request first. The command log records a ROM
  argument by its absolute path.
- **`--replay`** runs on its own (no ROM argument, no `--script`).
- **Exit status:**
  - 0: every request succeeded.
  - 3: at least one response had `"ok":false` (with `--replay`: the replay stopped at a failure).
  - 1: the ROM or the script cannot be read, or the ROM does not load.
  - 2: bad command-line arguments.
- **Speed:** a release build runs A9L at roughly 20 times real time, so `{"cmd":"run","seconds":60}`
  takes about 3 s. A debug build of `eec-bench` is also fast, because the workspace builds the
  emulator core at opt-level 3 even in debug.

## Protocol

- **Input:** one JSON object per line, in UTF-8. Blank lines, and lines starting with `#` or `//`,
  are skipped and get no response. A script file can therefore carry comments. A line that is not
  UTF-8 gets an error response and the session carries on.
- **Output:** exactly one JSON object per request line, on one line, flushed straight away. You
  can drive the process through a pipe and read each answer as it comes.
- **Request:** `"cmd"` names the command, the other fields are its arguments, and an optional
  `"id"` (any JSON value) is echoed back so you can match answers to requests.
- **Success:** `{"ok":true,"cmd":"<name>", ["id":...,] <fields>}`. The fields are documented with
  each command below.
- **Failure:** `{"ok":false,"cmd":"<name>","error":"<message>"}`. The message says what was wrong
  and usually what is valid. The session carries on, so the next line is processed normally.
  Causes include a malformed line, an unknown command, an unknown or missing field, a value out
  of range, or a command that does not apply (for example `engine` when the plant is not the
  engine).
- **Unknown fields are errors.** A misspelt argument is never silently ignored. The error names
  every field the command takes and suggests the nearest one, for example
  `"read: unknown field(s) adr ('adr': did you mean 'addr'?); missing 'addr'; read takes: addr (required), len (optional)"`.
  A missing field gets the same list.

### Values

| Kind | In requests | In responses |
|---|---|---|
| Address | a number (`38260`) or a hex string (`"0x9574"`) | always a hex string, `"0x9574"` |
| Integer (counts, pins, lengths) | a number, or a decimal or `"0x"` hex string | a number |
| Bytes | an array (`[64, 65]`, items may be `"0x40"`) or a hex string (`"40 41"`, `"4041"`) | an array of numbers |
| Real number | a number | a number; `null` where a value is not available |
| Flag | `true` / `false` | `true` / `false` |

A response may contain `null` where a value is not known yet. For example, `spark_adv` in the
`engine` response is `null` until the simulator has timed a spark.

### Determinism

The same requests from the same image always give the same responses, byte for byte. Responses
carry emulated time (`time_s`), never wall-clock time. An experiment is therefore its command
log: rerun the log to reproduce it (see "Command log and replay").

## Concepts

- **Session.** One process is one session: one loaded image and one machine. `load` starts
  again from scratch.
- **Emulated time.** `time_s` is seconds of 8061 time since the machine was built (by `load` or
  `reset`). The CPU runs at 5,000,000 machine states per second. Instruction timing is
  approximate (see `emulator/README.md`, Known gaps).
- **The image and edits.** The loaded file is never modified. `poke_cal` changes ROM bytes in the
  emulator and records each change (old and new bytes) so it can be listed and undone. A `reset`
  rebuilds the machine from the file and re-applies the edits.
- **Inputs.** `set_ad`, `set_hsi`, `set_pip_rpm` and `set_hsi_wave` set what the module's pins
  see, and `inputs` reads them back. They survive `reset` and `key_cycle`.
- **Outputs.** The session keeps the most recent 16,384 LSO port changes and 16,384 HSO commands
  (since the last load, reset or key cycle). `outputs` returns them, so a strategy with no engine
  model can be probed by what it drives.
- **The plant** is what the module is plugged into:
  - `none`: nothing reacts. The inputs are exactly what you set.
  - `bench`: the strategy's test bench, from its ledger's bench profile. Sensors are in range,
    BP pulses, and the OCC and fuel-pump monitor follow the module's outputs. This is enough for
    the key-on, engine-off self-test (KOEO).
  - `engine`: a simulated 5.0 litre V8 in a car. It produces the crank signal (PIP), ignition
    feedback and every sensor, and it answers the module's spark, fuel and idle air. It is
    controlled with the `engine` command. Where the module is wired and how it reads its sensors
    come from the ledger's engine profile. Its ignition is a TFI, or an EDIS when the calibration
    asks for one through the profile's ignition selector (A9L: Hphidres 0x9449 set; PIPsC 0x9E61
    = 4, 6 or 8 picks EDIS-4, -6 or -8 and the cylinder count). A synthetic EDIS-4 or EDIS-6 checks spark only: the fuel
    side stays the V8's (eight injectors on two banks of four).

  A plant drives some A/D channels and HSI pins itself. The `plant` response lists them (bit n =
  channel or pin n). Your values for those are kept and used again once the plant changes. The
  bench and engine plants also drive the fuel-pump-monitor input port (A9L: 0x0930); it is
  removed when the plant changes, so the strategy reads RAM there again.
- **Snapshots** hold everything: the CPU, RAM, ROM, peripherals, plant, inputs, output history,
  lookup record, trouble-code (STO) record and edit record. `restore` puts all of it back,
  including the edit list as it was at the snapshot. Running from a restored snapshot repeats
  exactly what happened the first time. The command log is not part of a snapshot: a `restore`
  is itself logged.
- **Lookups.** The emulator finds the strategy's table and function lookup routines by their
  instruction pattern and records every lookup. This needs no definition. `lookups` lists them
  with the live position in each table.
- **Identity.** On `load` the emulator computes the strategy id (a hash of the code reachable
  from the reset and interrupt vectors), the calibration id (a hash of the rest), a fingerprint
  and a verdict, once, and `info` shows them (`research/09-calibrations/strategy-identity.md`).
  The strategy id is written with its identity scheme (`v3-...`).
- **Strategy ledgers.** Everything strategy-specific comes from the strategy's ledger, one TOML
  file per strategy (`research/09-calibrations/<STRATEGY>/ledger.toml`; the format is
  `emulator/docs/plans/ledger-format.md`). The GUFB (A9L) ledger is built in; `ledgers` (or
  `--ledgers DIR`) adds a directory of them. A ledger applies only to an image whose strategy id
  is the ledger's key. An image whose code is close to a ledger's strategy (a patched copy) is
  reported as related, with how many instructions differ, and nothing of the ledger applies to it.
  `research/09-calibrations` holds a ledger for every public EEC-IV strategy: GUFB's, and stub
  ledgers for the others, which name the strategy and describe its vehicles and ECU features but
  declare no capability, so they enable nothing (X1L's and CBAZA's add a `[dcl]` profile and
  declare only `dcl`). It also holds the EEC-V groups as interim
  `group.toml` files, which are never matched to an image. `strategies` and `strategy` list and
  describe them all.
- **Capabilities.** A ledger's profile lists what it lets the emulator do: `key_cycle` (the
  Keep-Alive Memory range), `self_test` (the STO and STI lines: `codes`), `dashboard` (the
  module's RAM readings: `a9l_readings`), `bench` and `engine` (the plants), and `definition`,
  `cal`, `labels`, `phase` and `dcl` (the DCL link: the `dcl_*` commands). `info` lists the image's under `capabilities`; `a9l_features` is
  `true` when it has all of `key_cycle`, `self_test`, `dashboard`, `bench` and `engine` (GUFB:
  A9L, the 1989-93 Mustang 5.0, and the other GUFB images such as A9M). A command whose
  capability the image's ledger lacks is refused with one text: `<command> needs <a ...> profile,
  and this image's strategy is not GUFB (A9L) (<how the image matched>)`, naming the ledgers that
  have it. GUF1 and GUFA (about half of their reached instructions are identical to A9L's) are not
  GUFB, and neither is A9L2, a patched A9L that `info` reports as related to GUFB. Use `set_ad`,
  `set_hsi`, `set_pip_rpm`, `set_hsi_wave`, `run`, `inputs` and `outputs` there instead.

## Commands

Every example below is a real exchange with A9L. Long lists are shortened with `...` and long
decimals are rounded. The `codes` example comes after the KOEO recipe (see Recipes).

### help

Lists every command with its fields: name, type, whether it is required, and what it does. It
works before an image is loaded. The list is generated from the same table the parser checks
requests against, so it cannot disagree with what the parser accepts.

| Field | |
|---|---|
| `command` | optional: one command to describe |

```json
{"cmd":"help","command":"set_pip_rpm"}
{"ok":true,"cmd":"help","protocol":"One JSON object per line: ...","commands":[{"name":"set_pip_rpm","about":"A PIP square wave on HSI0 for an engine speed.","fields":[{"name":"rpm","type":"number 0-20000","need":"required","about":"engine RPM; 0 = off"},{"name":"pips_per_rev","type":"integer 1-16","need":"optional","about":"PIP pulses per revolution; default 4 (a V8)"}]}]}
```

### load

Load an image: 32 KB, 56 KB or 64 KB. A 56 KB file with a short trailer is mapped using its first
56 KB. `load` clears the plant, inputs, edits, snapshots and the command log. Relative paths
resolve against the script's directory with `--script` (or the log's directory with
`--replay`), otherwise against the working directory. The response is the same as `info`.

| Field | |
|---|---|
| `path` | file to load |
| `image_hash` | optional: the hash the command log records (`"fnv1a64:..."`). If the file's hash differs, the load is refused. |

```json
{"cmd":"load","path":"A9L.bin"}
{"ok":true,"cmd":"load","name":"A9L.bin","size":32768,"rom_start":"0x2000","rom_end":"0xFFFF","image_first":"0x2000","image_last":"0x9FFF","hooks":{"table":"0x36EA","byte_function":"0x35B7","word_function":"0x360C"},"definition":"A9L (GUFB family)","definition_match":{"kind":"verified","definition":"A9L (GUFB family)","text":"verified: A9L (GUFB family)"},"a9l_features":true,"ledger":"v3-2c550ab8f545f046","capabilities":["definition","cal","labels","key_cycle","self_test","dashboard","bench","engine","phase"],"identity":{"strategy":"v3-2c550ab8f545f046","calibration":"74a5214be4686901","fingerprint":"ck@786a-resete15f86ff41b9fc5a","verdict":"ok"},"plant":"none","time_s":0.0,"states":0,"instructions":0,"pc":"0x2000","edits":0,"snapshots":[]}
```

### info

Reports the image and the machine. It takes no fields.

| Response field | Meaning |
|---|---|
| `name` | the file name (the last part of the path) |
| `size` | file size in bytes |
| `rom_start`, `rom_end` | the ROM window (writes there by the strategy are ignored) |
| `image_first`, `image_last` | the addresses the file's bytes occupy; `poke_cal` works only here |
| `hooks` | where the 2-D table lookup routine and the byte and word function searches were found (`null`: not found in this image) |
| `definition` | the definition of the ledger verified for the image's strategy, or `null` |
| `definition_match` | how the built-in definitions match: `{"kind":"verified","definition","text"}`; `{"kind":"related","definition","nearest","nearest_strategy","changed","changed_constant","added","missing","similarity","text"}` when the code is close to a verified strategy but the definition is not applied (`changed`: instructions at the same address with other bytes, `changed_constant` of them only in a constant; `added`, `missing`: instructions only this image or only the verified one reaches); or `{"kind":"none","text"}` |
| `a9l_features` | the verified ledger has the key-cycle, self-test, dashboard, bench and engine profiles |
| `ledger` | the key of the ledger verified for the image's strategy, or `null` |
| `capabilities` | that ledger's capabilities (`[]` with none) |
| `identity` | `{"strategy","calibration","fingerprint","verdict"}`, computed once at load: the strategy key (`v<scheme>-` and the 16-hex-digit hash of the code), the calibration id (hash of the rest), the walk-free fingerprint (checksum table address and reset path hash) and the verdict (`ok`, or `unknown: ` and why the image does not look like an 8061 program) |
| `dcl` | the DCL link: `null` while detached, else `{"page","mode","ccr","baud","host_baud","blocks","frames","uart_bytes"}` (see the DCL commands) |

A patched A9L (A9L2) is reported as related and gets none of the GUFB ledger's profile:

```json
{"cmd":"load","path":"A9L2_220405.bin"}
{"ok":true,"cmd":"load","name":"A9L2_220405.bin",...,"definition":null,"definition_match":{"kind":"related","definition":"A9L (GUFB family)","nearest":"GUFB","nearest_strategy":"v3-2c550ab8f545f046","changed":49,"changed_constant":12,"added":134,"missing":12,"similarity":0.9775294695481336,"text":"nearest verified: GUFB (v3-2c550ab8f545f046), 49 instructions changed (12 only in a constant), 134 added, 12 missing; similarity 0.978"},"a9l_features":false,"identity":{"strategy":"v3-e449c592a23508e6","calibration":"6581d8814221d27f","fingerprint":"ck@786a-resete15f86ff41b9fc5a","verdict":"ok"},...}
{"cmd":"plant","plant":"engine"}
{"ok":false,"cmd":"plant","error":"plant engine needs an engine profile, and this image's strategy is not GUFB (A9L) (nearest verified: GUFB (v3-2c550ab8f545f046), 49 instructions changed (12 only in a constant), 134 added, 12 missing; similarity 0.978); use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead"}
```
| `plant` | `none`, `bench` or `engine` |
| `time_s`, `states`, `instructions`, `pc` | emulated time, machine states, instructions run since the machine was built, program counter |
| `edits` | number of calibration edits |
| `snapshots` | snapshot names |

```json
{"cmd":"info"}
```

### reset

Power-on reset. The machine is rebuilt from the image with the edits re-applied, and RAM (and
Keep-Alive Memory) is lost. The inputs and the plant stay, but a running engine stops. The lookup
record, the output history and the trouble-code record start again (as they do after
`key_cycle`).

```json
{"cmd":"reset"}
{"ok":true,"cmd":"reset","time_s":0.0,"edits_applied":0}
```

### key_cycle

Turns the key off and on again. RAM is lost, but Keep-Alive Memory (the key-cycle profile's range;
A9L: 0x0700-0x07FF, from its listing header) survives. Emulated time carries on and a running
engine stops. Needs a key-cycle profile. The self-test usually needs a key cycle
first, so that the strategy finds a valid Keep-Alive Memory signature.

```json
{"cmd":"key_cycle"}
{"ok":true,"cmd":"key_cycle","time_s":10.0001162}
```

Refused with `Ignition off` while the key (see `key`) is off or at acc.

### key

Turns the ignition key: `off`, `acc`, `on` (or `run`) or `start` (also `i`, `ii`, `iii`). The key
starts at `on` after `load`, and `reset` leaves it where it is. With the key at `off` or `acc` the
module is unpowered: RAM outside Keep-Alive Memory is lost at that moment, the outputs drop, and
`run {"seconds"}` lets time pass with no instruction run (the engine plant coasts to a stop).
Turning it back to `on` powers the module up from reset. `off` and `acc` need a key-cycle profile
(its Keep-Alive Memory range). `start` needs the engine plant and springs back to `on`, so it
takes exactly one of:

| Field | |
|---|---|
| `hold_s` | back to `on` after this many emulated seconds |
| `hold` | `true`: held until the next `key` command |
| `release` | `"running"`: back to `on` when the engine runs, or after `max_s` (default 10) |
| `until` | `"running"`: as `release`, and the command runs the machine until the key is back |

The key springs back as the machine runs (in `run`, routines and DCL commands), so a replayed log
does the same. The response gives the key, the module's power, the starter and the phase now;
with `until` also whether the engine `started`, `crank_s` (from the turn to the hand-back) and the
phase `transitions` meanwhile. An `until` that does not start the engine within `max_s` still
answers `ok`, with `started:false` and a `reason`, because the machine ran.

While the key is off or at acc, `run {"instructions"}` and the DCL commands that run the machine
are refused (`the ECU is unpowered`), `engine` refuses `mode` `crank` and `run` (`Ignition off`),
and `key_cycle` is refused. A run bounded by instructions that loses power on the way (a
brown-out) stops there, with `"stopped":"unpowered"`.

```json
{"cmd":"key","position":"off"}
{"ok":true,"cmd":"key","position":"off","module_on":false,"starter":false,"phase":"unpowered","time_s":0.0}
{"cmd":"key","position":"on"}
{"ok":true,"cmd":"key","position":"on","module_on":true,"starter":false,"phase":"power-up","time_s":0.500016}
{"cmd":"key","position":"start","until":"running"}
{"ok":true,"cmd":"key","position":"on","module_on":true,"starter":false,"phase":"crank","time_s":2.9998646,"started":true,"crank_s":0.4998638,"transitions":[{"t":2.6540004,"phase":"crank"}]}
{"cmd":"key","position":"start"}
{"ok":false,"cmd":"key","error":"START springs back; give hold_s, hold:true, release:\"running\" or until:\"running\""}
```

### phase

Where the strategy is in starting the engine, read from its RAM through the ledger's phase profile:
`unpowered`, `power-up`, `prime`, `key-on`, `crank`, `clear-flood`, `underspeed`, `stalling`,
`after-start`, `warm-up`, `open-loop`, `closed-loop`, `self-test-koeo`, `self-test-koer`. Without a
phase profile the phase comes from the engine plant (`running` once it runs) or the module's power
alone, with `estimated:true` and `source` `plant` or `power`. The phase is sampled every 1 ms of
emulated time on a fixed grid of machine states, so every front end sees the same history. Not
logged.

| Response field | Meaning |
|---|---|
| `phase`, `source`, `estimated` | the phase, and where it came from (`strategy`, `plant`, `power`) |
| `key`, `module_on`, `starter` | the key and the module's power |
| `region` | `idle`, `part` or `wot`, once the engine runs |
| `open_reason`, `open_operands` | the first closed-loop test that fails, in the strategy's own order, and its compared values |
| `pump_on`, `prime_left_s`, `after_start_left_s` | the fuel pump, and what is left of the prime and the after-start enrichment |
| `closed_loop` | the warm-up band and timers, the EGO switches, and every closed-loop test with whether it passes |
| `iscflg`, `start_ect_f`, `putmr_s`, `tslpip_s`, `atmr1`, `atmr2`, `apt`, `egosss`, `wrmego`, `chkair`, `fmem`, `warm_up_cycle_counted`, `kam_error` | the strategy's values behind the phase |
| `transitions` | with `history:true`: `{t, phase}` for each change since the module last powered up |

```json
{"cmd":"phase","history":true}
{"ok":true,"cmd":"phase","phase":"crank","source":"strategy","estimated":false,"key":"on","module_on":true,"starter":false,"region":null,"open_reason":"warm_up",...,"transitions":[{"t":0.5010006,"phase":"power-up"},{"t":0.615001,"phase":"prime"},{"t":1.504,"phase":"key-on"},{"t":2.6540004,"phase":"crank"}]}
```

### run

Runs for a number of emulated seconds or a number of instructions. Give exactly one.

| Field | |
|---|---|
| `seconds` | more than 0, at most 3600 |
| `instructions` | 1 to 2,000,000,000 |

| Response field | Meaning |
|---|---|
| `instructions`, `seconds` | what this run executed |
| `watchdog_resets` | resets caused by the watchdog during this run (a healthy strategy has 0) |
| `illegal` | illegal opcodes executed (a healthy strategy has 0) |
| `first_illegal` | `{"addr","opcode"}` of the first one, or `null` |
| `time_s`, `pc` | emulated time and program counter afterwards |
| `stopped` | `"unpowered"` when a run bounded by instructions lost power (see `key`) |

A run of seconds that follows the last one with nothing else run between counts from where that
run was asked to end, not from the instruction it ended on, so runs sliced finer end where one run
of their total length would.

```json
{"cmd":"run","seconds":2}
{"ok":true,"cmd":"run","instructions":1425129,"seconds":2.0000016,"watchdog_resets":0,"illegal":0,"first_illegal":null,"time_s":2.0000016,"pc":"0x2239"}
```

### set_ad

Sets an A/D input. The value is 10 bits, 0-1023, where 1023 is full scale. The default for every
channel is 512. Channels 13-15 are not converted (they read analog ground). If the plant drives
the channel, the value is kept but not applied (`"applied": false`) until the plant changes.

| Field | |
|---|---|
| `channel` | 0-15 |
| `counts` | 0-1023 |

A9L channel names: 0 TAR, 1 VCAL, 2 VPWR, 3 OCC, 4 SCCS, 5 EGO2, 6 MAF, 7 TP, 8 ECT, 9 ACT, 10 NDS,
11 EGO1, 12 EVP.

```json
{"cmd":"set_ad","channel":1,"counts":600}
{"ok":true,"cmd":"set_ad","channel":1,"counts":600,"applied":true,"note":null}
```

### set_hsi

Sets the HSI input pin levels as one byte: bit n is HSIn, and 1 means high. The default is 0xFF.
Pins that a square-wave generator or the plant drives ignore this; `driven_elsewhere` lists them.
On A9L the pins are 0 PIP, 1 KI, 2 BP, 3 STI, 5 CID, 6 VSS and 7 IDM. Grounding STI (`"0xF7"`)
requests the self-test.

| Field | |
|---|---|
| `pins` | 0-255 (e.g. `"0xF7"`) |

| Response field | Meaning |
|---|---|
| `requested` | the byte you sent |
| `pins` | the pin levels now |
| `driven_elsewhere` | pins a generator or the plant drives |

```json
{"cmd":"set_hsi","pins":"0xF7"}
{"ok":true,"cmd":"set_hsi","requested":247,"pins":247,"driven_elsewhere":0}
```

### set_pip_rpm

Runs a square wave on HSI0 (PIP) as a bare crank signal at the given engine speed. PIP pulses
once per cylinder firing, so the pulses per crankshaft revolution are half the cylinder count:
4 on a V8 (the default), 3 on a V6, 2 on a four-cylinder. Below 1 RPM the wave is off. This works
on any strategy. With the engine plant, PIP comes from the engine instead and this is an error.

| Field | |
|---|---|
| `rpm` | 0-20000 |
| `pips_per_rev` | optional, 1-16, default 4 |

| Response field | Meaning |
|---|---|
| `hz` | the PIP frequency: rpm / 60 × pips_per_rev |
| `half_period_states` | half a period in machine states (5,000,000 per second) |

```json
{"cmd":"set_pip_rpm","rpm":800}
{"ok":true,"cmd":"set_pip_rpm","rpm":800.0,"pips_per_rev":4,"hz":53.333,"half_period_states":46875}
```

### set_hsi_wave

Runs a square wave on any HSI pin, for sensors that pulse (vehicle speed, a second crank or cam
signal). 0 turns it off. A pin the plant drives is refused. `set_pip_rpm` is the same thing on
pin 0, given as RPM. Each edge toggles the pin, starting from its level when the wave starts,
and the first edge comes half a period later. The duty cycle is always 50 %, and the phase
relative to other waves cannot be set (so a narrow signature pulse or a cam signal locked to
PIP needs the engine plant).

| Field | |
|---|---|
| `pin` | 0-7 |
| `hz` | 0-10000 |

```json
{"cmd":"set_hsi_wave","pin":5,"hz":20}
{"ok":true,"cmd":"set_hsi_wave","pin":5,"hz":20.0,"half_period_states":125000}
```

### inputs

Reads the inputs back: what you set, and what the module sees now. It takes no fields.

| Response field | Meaning |
|---|---|
| `plant` | the plant |
| `ad` | the 16 A/D inputs as the module sees them (the plant's values on channels it drives) |
| `ad_set` | the 16 values you set |
| `owned_ad`, `owned_hsi` | channels and pins the plant drives (bit n = n) |
| `hsi_pins`, `hsi_set` | the HSI pin levels now, and the levels you set |
| `pip_rpm`, `pips_per_rev` | the PIP wave you set, as RPM |
| `waves` | `[{"pin","hz","half_period_states","source"}]` for every pin with a square wave; `source` is `"input"` or `"plant"` |
| `wave_hz_set` | the 8 frequencies you set (0 = off) |
| `input_ports` | `[{"addr","value"}]`: external input ports the plant drives |

```json
{"cmd":"inputs"}
{"ok":true,"cmd":"inputs","plant":"none","ad":[512,600,512,...],"ad_set":[512,600,512,...],"owned_ad":0,"hsi_pins":255,"hsi_set":255,"owned_hsi":0,"pip_rpm":800.0,"pips_per_rev":4,"waves":[{"pin":0,"hz":53.333,"half_period_states":46875,"source":"input"},{"pin":5,"hz":20.0,"half_period_states":125000,"source":"input"}],"wave_hz_set":[53.333,0.0,0.0,0.0,0.0,20.0,0.0,0.0],"input_ports":[]}
```

### outputs

The module's outputs: the LSO port now and its recent changes, the BIDI latch, the HSO output
pins, and the recent HSO commands, newest last. The session keeps the last 16,384 of each since
the last load, reset or key cycle. This works on any strategy, with or without a plant.

| Field | |
|---|---|
| `last` | optional, 0-16384: how many of each to return; default 100 |

| Response field | Meaning |
|---|---|
| `lso`, `bidi`, `hso_pins` | the LSO port, the BIDI latch and the HSO pins (bit n = channel n) now |
| `lso_total`, `hso_total` | changes and commands since the last load, reset or key cycle, including those no longer kept |
| `hso_lost` | HSO commands the emulator could not record (0 unless something is wrong) |
| `lso_changes` | `[{"t","value"}]`: emulated time and the new port value |
| `hso_commands` | `[{"t","cmd","time"}]`: emulated time it fired, the HSO command byte, and the timer value it was scheduled for |

```json
{"cmd":"outputs","last":3}
{"ok":true,"cmd":"outputs","lso":200,"bidi":89,"hso_pins":160,"lso_total":1871,"hso_total":1280,"hso_lost":0,"lso_changes":[{"t":0.9986834,"value":200},{"t":0.999698,"value":136},{"t":0.9997006,"value":200}],"hso_commands":[{"t":0.9974496,"cmd":42,"time":22388},{"t":0.9984576,"cmd":42,"time":22808},{"t":0.9994656,"cmd":42,"time":23228}]}
```

### plant

Chooses what the module is plugged into: `"none"`, `"bench"` or `"engine"`. `bench` needs a bench
profile and `engine` an engine profile. Choosing `bench` also sets the in-range sensor values the
self-test needs (the profile's; A9L: TP 0x0B0, NDS 0x2C0, EVP 0x060). Leaving the engine stops it.
Leaving `bench` or `engine` also removes the fuel-pump-monitor input port (A9L: 0x0930) they
drive.

| Response field | Meaning |
|---|---|
| `owned_ad` | A/D channels the plant drives (bit n = channel n) |
| `owned_hsi` | HSI pins the plant drives |

```json
{"cmd":"plant","plant":"engine"}
{"ok":true,"cmd":"plant","plant":"engine","owned_ad":8191,"owned_hsi":197}
```

### engine

Changes the simulated engine's controls and reports its state. It needs the engine plant. Every
field is optional, and `{"cmd":"engine"}` on its own just reports the state.

| Field | Meaning |
|---|---|
| `mode` | `"off"`, `"crank"` (the starter; it becomes `"run"` by itself once the module delivers fuel and spark) or `"run"` |
| `hold` | `true`: hold the RPM at `rpm` whatever the module does (a dyno). `false`: the RPM comes from the torque balance and the car |
| `rpm` | the target RPM with `hold`, and the cranking speed; 0-10000 |
| `throttle` | percent, 0-100 |
| `brake` | percent, 0-100 |
| `gear` | 0 (neutral) to 5; the simulated driver works the clutch |
| `mph` | roller speed with `hold`, 0-200 |
| `ambient` | ambient air, °C, -40 to 60 |
| `temperature` | sets coolant and intake air, °C, -40 to 130 (a cold start, or a hot restart) |
| `coolant`, `intake_air` | set coolant or intake air alone, °C, -40 to 130, after `temperature` (the UI's Hot button sends coolant 90 and intake air 15 above ambient) |
| `warmup_rate` | multiplies the thermal model's time, 0-1000 (for example 10 warms up ten times faster) |
| `ignition` | `"auto"` (from the calibration, the default), or force `"tfi"`, `"edis-4"`, `"edis-6"` or `"edis-8"`; a different cylinder count restarts the crank |
| `spark_out_open` | `true`: the module's spark output (SPOUT or SAW) is disconnected, so the ignition goes to its limp-home timing (10° BTDC) |
| `coil_open` | open coils as a bit mask (bit 0 = coil A); an open coil neither sparks nor pulses IDM. Only coils the ignition has (after this command's `ignition`) are accepted: bit 0 on a TFI, bits 0-1 on an EDIS-4, 0-2 on an EDIS-6, 0-3 on an EDIS-8. Bits set before a change to fewer coils stay set and do nothing until a module with that coil is fitted |
| `signature_pip` | `true` (the default): cylinder 1's PIP is narrow (35 %), once per engine cycle; without it the module never synchronises fuel |

Routine steps (`hold`, `rpm`, `throttle`, `brake`, `rollers`, `ambient`, `engine-temp`,
`warmup`) are checked against the same ranges, and no field or step takes NaN or an infinity.
Routines set the ignition with `ignition auto|tfi|edis-4|edis-6|edis-8`, `spark-out open|connected`
and `coil A-D open|ok`. A `coil` step for a coil the ignition does not have fails and changes nothing.

| Response field | Meaning |
|---|---|
| `mode`, `hold`, `target_rpm`, `throttle`, `brake`, `gear`, `ambient`, `warmup_rate` | the controls |
| `rpm`, `mph` | engine and road speed |
| `ect_c`, `act_c` | coolant and intake air temperature, °C |
| `airflow_kgh` | air through the MAF meter |
| `lambda` | air-fuel ratio relative to stoichiometric, per bank (above 1 is lean; 0 when not measured) |
| `torque_nm`, `vbat` | net torque, battery voltage |
| `stalled` | the engine stalled |
| `spark_adv` | the advance the latest coil firing happened at, ° BTDC (`null` until the first) |
| `isc_duty` | idle-air valve duty, percent |
| `ignition` | the ignition: see below |

The `ignition` object:

| Field | Meaning |
|---|---|
| `kind`, `choice`, `from_calibration` | the module (`tfi`, `edis-4`, `edis-6`, `edis-8`), the `ignition` setting, and whether the kind came from the calibration |
| `hphidres`, `pipsc`, `pipsc_ignored` | the A9L calibration bytes as read; a PIPsC other than 4, 6 or 8 is ignored (8 is used) |
| `cylinders`, `pips_per_rev`, `firing_order` | the engine geometry the ignition runs |
| `spark_only` | the geometry has fewer cylinders than the fuel side has injectors (a synthetic EDIS-4 or EDIS-6 on A9L) |
| `synced`, `los` | EDIS crank sync; limp-home timing |
| `saw_us` | EDIS: SAW high time in the latest read window, µs |
| `commanded_adv`, `decoded_adv`, `fired_adv` | the module's advance (A9L Saftot), the advance decoded from its output, and the advance the ignition decided to fire the latest firing at |
| `landed_adv` | where the latest firing landed, measured on the crank like a timing light (the TDC of its cylinder minus the crank angle at the spark); it does not use the decided advance |
| `msd`, `msd_enabled` | EDIS multi-spark on, and enabled by the 2048 µs code |
| `bad_reads`, `rejects`, `missing` | EDIS: bad or missing SAW reads in a row, and totals |
| `coil_fires`, `coil_pins` | firings per coil (A first) and each coil's module pin (EDIS) |
| `los_fires`, `misses`, `idm_pulses`, `cto_pulses` | firings on LOS, firings lost to open coils, IDM pulses, EDIS-4 tach pulses |
| `spark_out_open`, `coil_open` | the fault switches |
| `params`, `defaults`, `unscoped` | every model parameter with its value, label (`FACT`, `FACT, unscoped`, `INFERENCE`, `UNKNOWN (default)`) and source; `defaults` names those that are defaults, not measurements; `unscoped` names those a source states but no scope on a real module has checked (research `edis.md` §10) |

A hot start on the dyno at 1500 RPM:

```json
{"cmd":"engine","hold":true,"temperature":85,"rpm":1500}
{"cmd":"run","seconds":1}
{"cmd":"engine","mode":"crank"}
{"ok":true,"cmd":"engine","mode":"crank","hold":true,"target_rpm":1500.0,"throttle":0.0,"brake":0.0,"gear":0,"ambient":20.0,"warmup_rate":1.0,"rpm":0.0,"mph":0.0,"ect_c":84.98,"act_c":84.30,"airflow_kgh":0.0,"lambda":[0.0,0.0],"torque_nm":0.0,"vbat":12.4,"stalled":false,"spark_adv":null,"isc_duty":0.0002,"ignition":{"kind":"tfi","choice":"auto","from_calibration":true,"hphidres":0,"pipsc":8,...}}
{"cmd":"run","seconds":4}
```

To drive the car, set `"hold":false`, then `"gear":1` and a throttle.

### read

Reads memory without side effects. The whole 64 KB address space is readable:

- 0x0000-0x00FF: registers and SFRs;
- RAM up to 0x1FFF;
- ROM from 0x2000.

| Field | |
|---|---|
| `addr` | start address |
| `len` | 1-4096, default 1 |

```json
{"cmd":"read","addr":"0x00AE","len":4}
{"ok":true,"cmd":"read","addr":"0x00AE","bytes":[104,23,93,89]}
```

### read_word

Reads a 16-bit little-endian word. An odd external address follows the 8061 word-access rule the
emulator models (INFERENCE, see `emulator/README.md`).

| Response field | Meaning |
|---|---|
| `value` | unsigned |
| `signed` | the same bits as a signed 16-bit number |

```json
{"cmd":"read_word","addr":"0x00AE"}
{"ok":true,"cmd":"read_word","addr":"0x00AE","value":5992,"signed":5992}
```

(On A9L, 0x00AE is Rpmx4, RPM times 4: 5992 / 4 = 1498 RPM.)

### write_ram

Writes RAM, from 0x0010 up to the start of the ROM. It refuses the zero register and SFRs
(0x0000-0x000F) and the ROM. It is not recorded as an edit.

| Field | |
|---|---|
| `addr` | start address |
| `bytes` | 1-4096 bytes |

```json
{"cmd":"write_ram","addr":"0x0300","bytes":[1,2,3]}
{"ok":true,"cmd":"write_ram","addr":"0x0300","written":3}
```

### poke_cal

A calibration edit: changes ROM bytes in the emulator (never the file). The strategy sees the new
values straight away. Each edit is recorded with its old and new bytes. Addresses outside the
loaded image are refused: `info` gives the range as `image_first`-`image_last`, which for a 32 KB
image is 0x2000-0x9FFF. The checksum is not corrected. The strategy's own ROM checksum test will
see the change.

| Field | |
|---|---|
| `addr` | start address |
| `bytes` | 1-4096 bytes |

| Response field | Meaning |
|---|---|
| `old`, `new` | the bytes before and after |
| `edits` | the number of edits now recorded |

```json
{"cmd":"poke_cal","addr":"0x9574","bytes":"40 41"}
{"ok":true,"cmd":"poke_cal","addr":"0x9574","old":[112,112],"new":[64,65],"edits":1}
```

### edits

Lists the calibration edits in the order they were made.

```json
{"cmd":"edits"}
{"ok":true,"cmd":"edits","count":1,"edits":[{"addr":"0x9574","old":[112,112],"new":[64,65]}]}
```

### undo_edits

Undoes edits, newest first: all of them, or the last `last`. After undoing them all, the ROM is
byte-for-byte the loaded image.

| Field | |
|---|---|
| `last` | optional: how many to undo |

```json
{"cmd":"undo_edits"}
{"ok":true,"cmd":"undo_edits","undone":1,"remaining":0}
```

### snapshot, restore, drop_snapshot, snapshots

`snapshot` saves the whole session state under a name. If the name exists it is replaced. You can
keep up to 64 snapshots; `drop_snapshot` deletes one. `restore` returns to a snapshot, and you can
restore the same one many times. `snapshots` lists them. The name `"current"` is reserved,
because `diff` uses it for the machine as it is now.

| Field | |
|---|---|
| `name` | 1-64 characters, not `"current"` |

```json
{"cmd":"snapshot","name":"warm"}
{"ok":true,"cmd":"snapshot","name":"warm","time_s":7.0000038,"snapshots":1}
{"cmd":"restore","name":"warm"}
{"ok":true,"cmd":"restore","name":"warm","time_s":7.0000038,"edits":0}
{"cmd":"snapshots"}
{"ok":true,"cmd":"snapshots","snapshots":[{"name":"warm","time_s":7.0000038,"plant":"engine","edits":0}]}
{"cmd":"drop_snapshot","name":"warm"}
{"ok":true,"cmd":"drop_snapshot","name":"warm","snapshots":0}
{"cmd":"snapshot","name":"current"}
{"ok":false,"cmd":"snapshot","error":"'current' is reserved: diff uses it for the machine as it is now"}
```

### diff

Lists the RAM bytes (0x0000-0x1FFF, including SFRs as read back) that differ between snapshot `a`
and snapshot `b`. If `b` is omitted or `"current"`, `a` is compared with the machine now.

| Field | |
|---|---|
| `a` | snapshot name |
| `b` | snapshot name, or `"current"` (the default) |

| Response field | Meaning |
|---|---|
| `count` | the number of RAM bytes that differ |
| `changes` | `[{"addr","a","b"}]` in address order |
| `rom_bytes_differ` | the number of ROM bytes that differ (calibration edits) |
| `time_a`, `time_b` | emulated time of each side |

```json
{"cmd":"diff","a":"warm"}
{"ok":true,"cmd":"diff","a":"warm","b":"current","time_a":7.0000038,"time_b":7.5000042,"count":278,"changes":[{"addr":"0x0004","a":198,"b":6},...],"rom_bytes_differ":2}
```

### lookups

Lists every table and function lookup the strategy has made since the last load, reset or key
cycle. It needs no definition. Where the built-in definition names the address, `name` gives
the name, `definition` says which definition it comes from, and `confirmed` says whether the
strategy's call agrees with the definition (for a table: the same column count; for a function:
the same width and signs). These three are `null` for addresses the definition does not name.

| Response field | Meaning |
|---|---|
| `tables` | `[{"addr","name","definition","confirmed","cols","rows_seen","row","col","count","last_s"}]`: the column count the strategy passed, the rows it has read so far, the latest fractional row and column position, the number of lookups, and the emulated time of the latest one |
| `functions` | `[{"addr","name","definition","confirmed","word","input","x_signed","y_signed","count","last_s"}]`: byte or word function, the latest raw input, and the signs the caller asked for |

```json
{"cmd":"lookups"}
{"ok":true,"cmd":"lookups","tables":[{"addr":"0x9160","name":"Injector timing (end of injection)","definition":"A9L (GUFB family)","confirmed":true,"cols":10,"rows_seen":4,"row":0.3125,"col":4.9375,"count":234,"last_s":5.9932062},...],"functions":[{"addr":"0x8C18","name":null,"definition":null,"confirmed":null,"word":false,"input":93,"x_signed":true,"y_signed":false,"count":234,"last_s":5.992361},...]}
```

Every function address is the start of a function, with one exception: a search cut short by a
watchdog reset can leave a stale start until the next load, reset or key cycle. A search that an interrupt stops keeps its
start when the interrupt returns: the cursor tells a resumed search from a new one by the stack
pointer (`src/tables.rs`, `TableCursor`). Before 2026-11-19 it did not, and a 21-second A9L
engine run listed 123 functions of which 67 were addresses inside another function's points
(0x8CB6 and 0x8CBA inside 0x8CB2, and so on), some with counts up to 16; the same run now lists
56, all real starts (`tests/tables_a9l.rs`, `functions_are_recorded_at_their_start_only`).

Each lookup also keeps the return addresses of the calls that made it (at most 32 per address);
`lookup_details` and `undefined` give them.

### lookup_details

Everything the emulator knows about one table or curve, as a bundle to define it from (a person,
or an LLM given `text`). It works for any address the strategy has read since the last load,
reset or key cycle, and for any address the verified ledger defines. It only reads.

| Field | Meaning |
|---|---|
| `addr` | required: the table or curve address |
| `kind` | `"table"` or `"function"`; needed only where a table and a curve share the address |

| Response field | Meaning |
|---|---|
| `kind`, `addr` | what it is |
| `strategy`, `calibration`, `image` | the strategy key, the calibration id and the image's file name |
| `ledger`, `entry`, `name` | the verified ledger's key, and the entry that defines this address (`table.<id>` or `function.<id>`) with its name; `null` when there is none |
| `count`, `last_s` | lookups since the last load, reset or key cycle, and the time of the latest |
| `cols`, `rows_seen`, `row`, `col` | tables: the column count the strategy passes, the rows it has read, the latest position |
| `word`, `x_signed`, `y_signed`, `input` | curves: byte or word pairs, the signs the caller asked for (`y_signed` `null` when the search does not show it), the latest raw input |
| `cells` / `points` | raw unsigned bytes, one list per row (the ledger's rows, else the rows read); or raw unsigned `[x, y]` pairs as stored, X descending, ending where the strategy's search stops |
| `calls` | one per recorded call: `call` (the call instruction), `target`, `ret` (the return address), `before` and `after` (the disassembly, `{"addr","bytes","text"}`), `args` and `stores` |
| `calls[].args` | `[{"what","reg","writer","source","via"}]`: for each argument of the lookup routine (table address, columns, row, column; or function address, input), the nearest instruction before the call that writes its register, and where the value comes from: a RAM variable with its value now and its ledger name, a constant, a base register plus offset, or an earlier call (with the lookup that call made, from the record). `via` follows a register copy or an in-place change back to its source. INFERENCE: base registers and RAM are read now, not at the call. |
| `calls[].stores` | `[{"at","addr","word","value","name","reads","reads_total"}]`: stores in the instructions after the call, the address each writes (value now, ledger name), and the reached instructions that read that address (the first 12). The result register is not in the record, so these are candidates. |
| `entry_code` | `[{"addr","code"}]`: the code from each call target to the lookup routine (where a short entry sets the sign flags or scales the positions) |
| `template` | a ledger entry in the ledger format (`emulator/docs/plans/ledger-format.md` §4.5 and §4.6): the ledger's own entry when there is one; otherwise the address, the layout and the evidence filled in, axis entries pointing at the curves that give the positions where the calls show them, and every other key as a commented line for the author |
| `text` | all of the above as Markdown |

```json
{"cmd":"lookup_details","addr":"0x9160"}
{"ok":true,"cmd":"lookup_details","kind":"table","addr":"0x9160","strategy":"v3-2c550ab8f545f046","calibration":"74a5214be4686901","image":"A9L.bin","ledger":"v3-2c550ab8f545f046","entry":"table.inj_timing","name":"Injector timing (end of injection)","count":239,"last_s":6.9986442,"cols":10,"rows_seen":6,"row":2.4375,"col":6.0,...,"cells":[[88,88,88,88,88,88,88,88,88,88],...],"calls":[{"call":"0x4D58","target":"0x36DB","ret":"0x4D5B","before":[...],"after":[...],"args":[{"what":"table address","reg":"R38","writer":"0x4D53","source":"Rf4 (0x8FD6 now) + 0x18A = 0x9160, table.inj_timing (...)","via":null},...,{"what":"row","reg":"R33:R32","writer":"0x4D4D","source":"byte at 0x0038 = ...","via":"written by the call at 4d4a (call 360c), the function lookup of 0x9148, function.inj_load_scale (...)"},...],"stores":[]}],"entry_code":[{"addr":"0x36DB","code":[...]}],"template":"# The ledger's entry, as loaded.\n[table.inj_timing]\n...","text":"# Table 0x9160\n..."}
```

### undefined

The lookups read since the last load, reset or key cycle that the verified definition does not
have: the Undefined lists of the UI's Tables and Curves tabs. With no verified definition, every
lookup read is listed. Tables come first, each list by address. Drive a strategy through the
conditions you want covered, then ask for this list and the details of each entry.

| Field | Meaning |
|---|---|
| `details` | `true` to include each entry's `lookup_details` response as `details`; default `false` |

| Response field | Meaning |
|---|---|
| `strategy`, `definition` | the strategy key and the verified definition's name (`null` with none) |
| `count`, `lookups` | `[{"kind","addr",...,"count","returns"}]`: tables with `cols` and `rows_seen`, curves with `word`, `x_signed` and `y_signed`; `returns` are the return addresses of the calls (`lookup_details` gives the calls) |

```json
{"cmd":"undefined"}
{"ok":true,"cmd":"undefined","strategy":"v3-d444a58c98536afc","definition":null,"count":15,"lookups":[{"kind":"table","addr":"0x9B88","cols":10,"rows_seen":1,"count":540,"returns":["0x3ED5"]},{"kind":"function","addr":"0x8C26","word":false,"x_signed":true,"y_signed":false,"count":539,"returns":["0x3B91"]},...]}
```

(A9P, a GUF1 image with no ledger, after 3 s with plant `none`. On A9L the list is empty: its
ledger defines every calibration lookup the strategy makes.)

### definition

The definition of the ledger verified for the image's strategy (see `info`): every table and function
with its address, size, scaling, units, axes and what the run so far confirmed. `name` is `null`
and the lists are empty when no definition is verified for it; `match` then says whether the
image is related to a verified strategy. It takes no fields.

| Response field | Meaning |
|---|---|
| `name`, `source` | the definition and where its contents come from |
| `match` | how the built-in definitions match, as `definition_match` in `info` |
| `tables` | `[{"name","addr","group","rows","cols","signed","scale","unit","decimals","row_axis","col_axis","used_when","confirmed"}]`. Engineering value = cell × `scale`. Each axis is `{"name","unit","labels"}`, with one breakpoint per row or column. |
| `functions` | `[{"name","addr","group","width","x_signed","y_signed","x_name","x_unit","x_scale","y_unit","y_scale","y_decimals","confirmed"}]`. `width` is `"byte"` or `"word"`. |

`confirmed` is `true` when the strategy has looked the entry up as the definition describes it
(the same column count for a table; the same width and signs for a function), `false` when it
looked it up differently (the definition is wrong for this image), and `null` when it has not
looked it up since the last load, reset or key cycle.

```json
{"cmd":"definition"}
{"ok":true,"cmd":"definition","name":"A9L (GUFB family)","source":"research/09-calibrations/GUFB/ledger.toml","match":{"kind":"verified","definition":"A9L (GUFB family)","text":"verified: A9L (GUFB family)"},"tables":[{"name":"Base part-throttle spark","addr":"0x9574","group":"Spark","rows":8,"cols":10,"signed":false,"scale":0.25,"unit":"° BTDC","decimals":1,"row_axis":{"name":"Load","unit":"","labels":[0.05,0.1,0.2,0.3,0.4,0.5,0.6,0.75]},"col_axis":{"name":"RPM","unit":"rpm","labels":[500.0,700.0,900.0,1100.0,1300.0,1500.0,2000.0,2500.0,3000.0,4000.0]},"used_when":"Part throttle. ...","confirmed":null},...],"functions":[...,{"name":"Closed-throttle spark vs RPM","addr":"0x94AC","group":"Spark","width":"word","x_signed":true,"y_signed":true,"x_name":"RPM","x_unit":"rpm","x_scale":0.25,"y_unit":"° BTDC","y_scale":0.25,"y_decimals":1,"confirmed":true},...]}
```

### table_cells

Reads a 2-D table as raw byte cells, row-major. Row 0 is the lowest row breakpoint.

| Field | |
|---|---|
| `addr` | table address |
| `rows`, `cols` | 1-64 each |
| `signed` | default `false` |

```json
{"cmd":"table_cells","addr":"0x9574","rows":2,"cols":10}
{"ok":true,"cmd":"table_cells","addr":"0x9574","rows":2,"cols":10,"signed":false,"cells":[[112,112,112,124,132,136,136,136,136,136],[112,112,112,124,132,136,136,136,112,112]]}
```

### function_points

Reads a 1-D function as raw (X, Y) pairs, X ascending. EEC-IV stores the pairs from the largest X
down to the smallest, and reading stops at the minimum X.

| Field | |
|---|---|
| `addr` | function address |
| `word` | `true` for 16-bit pairs, `false` (the default) for bytes |
| `x_signed`, `y_signed` | default `false`; `lookups` shows what the strategy's callers used |

```json
{"cmd":"function_points","addr":"0x9504","word":true}
{"ok":true,"cmd":"function_points","addr":"0x9504","word":true,"x_signed":false,"y_signed":false,"points":[[0,32],[4000,32],[7200,74],[8600,86],[10400,90],[14000,88],[20000,104],[65535,104]]}
```

### disassemble

Disassembles instructions, in the same syntax as the SAD listings in the research corpus.

| Field | |
|---|---|
| `addr` | start address |
| `count` | 1-1000, default 20 |

```json
{"cmd":"disassemble","addr":"0x56EC","count":3}
{"ok":true,"cmd":"disassemble","instructions":[{"addr":"0x56EC","bytes":"a0 a6 30","text":"ldw   R30,Ra6"},{"addr":"0x56EF","bytes":"a0 a8 32","text":"ldw   R32,Ra8"},{"addr":"0x56F2","bytes":"ad 0a 34","text":"ldzbw R34,a"}]}
```

### program, functions, function, xrefs, ram_vars, cal_reads, coverage

The program database (`src/program.rs`, `docs/plans/analysis-workbench.md` phase AN0): the structure of the loaded image, built from the image alone (the identity walk and the bytes) on the first of these requests. Any 8061 image, with or without a ledger; an 8065 image is refused. Calibration edits do not change it.

- **Functions:** entries are the reset address, the interrupt vectors, call targets, addresses pushed as constants and jump-table entries (`origins`); a function is every block reachable from its entry without following calls. A block two functions reach (lookup stubs that fall into one body, a tail jump) is `shared`. `context` names the roots that reach it (`reset`, `vector 0x2012`).
- **Base registers:** index registers fixed after start-up (A9L `Rf0`-`Rfe` from its init lists, `R72`-`R76` from `ldw`): the value from a sandbox run of the reset path, kept only when no reached instruction writes the register directly with anything else. INFERENCE; `tests/program_a9l.rs` checks them against a run. A register used as an index that is not a base is a `pointer`, and accesses through it are counted as `unresolved`.
- **References** (`xrefs`): `call`, `jump`, `push` (an address pushed as a constant), `read` and `write` (with `size` in bytes and `signed`), and `addr` (an address formed from a base register and a constant, such as a table address). `via_base` names the base register a reference was resolved through. The zero register R0 is left out.
- **Lookup calls:** the call sites of the table and function lookup routines (`lookup`: `table`, `byte function`, `word function`). On A9L there are 139: 25 table and 114 function sites.
- `executed` and `entry_executed` count executions since the load (every `run`, routine and DCL exchange); a restore does not take them back.

| Request | Fields | Returns |
|---|---|---|
| `program` | none | counts (`instructions`, `blocks`, `shared_blocks`, `functions`, `call_sites`, `lookup_call_sites` by kind, `xrefs`, `unresolved`, `ram_vars`, `scalars`, `flags`, `no_context`, `orphan_blocks`), `roots`, `lookup_routines`, `bases` (`reg`, `value`, `uses`, `writers`), `pointers` |
| `functions` | none | `count`, `functions`: `entry`, `origins`, `context`, `lookup`, `instructions`, `bytes`, `blocks`, `shared_blocks`, `calls`, `callers`, `entry_executed` |
| `function` | `addr` (required): an entry | the same, plus `block_list` (`start`, `end`, `instructions`, `succs`, `shared`, `executed`), `call_list` (`site`, `target`, `args` inline argument bytes, `abandons`, `reached`, `lookup`, `executed`), `caller_list` (`site`, `functions`), `pushes`, `dispatches` (jump-table entries it jumps through), `ram_reads`, `ram_writes`, `cal_reads`. An address inside a function is refused with the entries that hold it |
| `xrefs` | `addr` (required), `len` (bytes, default 1) | `instruction` (if one starts at `addr`), `functions` holding `addr`, `count` and `to` (references to the range: `from`, `kind`, `size`, `signed`, `via_base`, `functions`), `from` (references the instruction at `addr` makes) |
| `ram_vars` | none | `count`, `vars`: every address below the ROM the code reads or writes (registers, SFRs, RAM), by the address an access starts at: `widths`, `reads`, `writes`, `signed_reads`, `readers` and `writers` (function entries) |
| `cal_reads` | none | `count`, `reads`: ROM data (not program) read through a resolved address: `kind` (`scalar`, or `flag` when its bits are then tested with `jb`/`jnb`, with `bits`), `widths`, `signed`, `sites` |
| `coverage` | `details` (default `false`) | `instructions`, `blocks`, `functions`, `lookup_call_sites` (each `reached` of `total`), `executed_outside_walk` (executed ROM addresses the walk did not find as instructions); with `details`, `unreached_functions`, `unreached_lookup_calls`, `outside_walk` |

```json
{"cmd":"program"}
{"ok":true,"cmd":"program","instructions":8022,"blocks":3476,"shared_blocks":544,"functions":257,"call_sites":538,"lookup_call_sites":{"table":25,"byte_function":53,"word_function":61},...,"no_context":0,"orphan_blocks":0,"roots":[{"entry":"0x2000","origin":"reset"},{"entry":"0x25B9","origin":"vector 0x201A"},...],"lookup_routines":[{"entry":"0x35AC","role":"byte function"},...],"bases":[{"reg":"R72","value":"0x0180","uses":...,"writers":1},...,{"reg":"Rf8","value":"0x9430",...},...],"pointers":["R14",...]}
{"cmd":"xrefs","addr":"0x5739"}
{"ok":true,"cmd":"xrefs","addr":"0x5739","len":1,"instruction":"ad3w  R38,Rf8,144","functions":["0x55C3"],"count":0,"to":[],"from":[{"to":"0x0038","kind":"write","size":2,"signed":false,"via_base":null},{"to":"0x00F8","kind":"read","size":2,"signed":false,"via_base":null},{"to":"0x9574","kind":"addr","via_base":"Rf8"}]}
{"cmd":"function","addr":"0x7844"}
{"ok":true,"cmd":"function","entry":"0x7844","origins":["call"],"context":["reset"],"lookup":null,"instructions":17,"bytes":43,"blocks":9,"shared_blocks":1,"calls":1,"callers":1,"entry_executed":0,"block_list":[{"start":"0x7844","end":"0x784B","instructions":3,"succs":["0x784C"],"shared":false,"executed":0},...],...}
{"cmd":"coverage"}
{"ok":true,"cmd":"coverage","instructions":{"reached":1497,"total":8022},"blocks":{"reached":605,"total":3476},"functions":{"reached":82,"total":257},"lookup_call_sites":{"reached":15,"total":139},"executed_outside_walk":0}
```

`cargo run --release --example program_stats` prints the summary of every public EEC-IV image (`--detail` adds the base registers, pointers and any function with no context; `--range lo hi` prints the blocks in a range).

### Debugging: break, unbreak, watch, unwatch, break_on, breakpoints, step, step_over, step_out, run_to, stack, eval, last_writer, debug_log, track_writes

The debugger (`src/debug.rs`, `docs/plans/analysis-workbench.md` phase DBG1), shared with the UI. Breakpoints and the like are tool settings, not machine state: a snapshot does not carry them, but the command log does, so a replay sets them again.

- **`run` stops** at a breakpoint (before the instruction), a watchpoint (after the instruction that made the access) or an interrupt entry chosen with `break_on`, and then also at an illegal opcode or a watchdog reset if `break_on` says so (both on by default). Its response then has a `stop` (below) and rests where it stopped. With none of these set, `run` runs as it always has. A run that starts where the machine came to rest after a stop runs that instruction instead of stopping on it again. Routines and DCL exchanges ignore breakpoints.
- **Expressions** (`condition`, `log` parts, `eval`): numbers (`1500`, `0x29A`, `12.5`); registers `R30` (word) and `R30.b` (byte); `pc`, `sp`, `psw`, `psw.z` `psw.n` `psw.v` `psw.vt` `psw.c` `psw.st` `psw.i`; memory `byte[a]`, `sbyte[a]`, `word[a]`, `sword[a]`; the strategy's ledger `ram.<id>` (in its units) and `ram.<id>.raw`, `scalar.<id>` and `scalar.<id>.raw`; `t` (emulated seconds) and `states`; operators `|| && == != < <= > >= | ^ & << >> + - * / %`, unary `- ! ~`, parentheses. A condition holds when its value is not 0. A name the ledger lacks is refused when the point is set.
- **Step over** a `call` or `scall` stops after the first `ret`/`reti` that leaves the stack pointer at or above where it was (so inline arguments and routines that drop their own return address are handled); any other instruction is a single step. **Step out** stops after the first `ret`/`reti` that leaves it above where it was.
- **The last writer** of each byte below 0x2000 is kept while a breakpoint, watchpoint or interrupt stop is set, or after `track_writes` with `on: true`; it costs about 18 % of run speed, so it is off otherwise. The PC an interrupt entry pushes is written by `interrupt entry (vector 0x2012)`.

| Request | Fields | Returns |
|---|---|---|
| `break` | `addr` (required), `condition`, `log` (text with `{expression}` parts: a log point, which writes a line and goes on), `temporary`, `ignore` (passes to let by) | the breakpoint: `addr`, `condition`, `log`, `temporary`, `ignore`, `hits` |
| `unbreak` | `addr` (default: all) | `removed` |
| `watch` | `addr` (required), `len` (default 1), `on` (`write` default, `change`, `read`, `access`), `condition` | the watchpoint: `addr`, `len`, `on`, `condition`, `hits` |
| `unwatch` | `addr` (default: all) | `removed` |
| `break_on` | `illegal`, `watchdog`, `interrupts` (vector numbers 0-7; `[]` for none) | as `breakpoints` |
| `breakpoints` | none | `breakpoints`, `watchpoints`, `break_on` |
| `step` | `count` (default 1, at most 100000) | as `run`, plus `next` (the instruction now at PC) |
| `step_over`, `step_out` | `max_seconds` (default 10) | as `run` |
| `run_to` | `addr` (required), `max_seconds` (default 10) | as `run` |
| `stack` | none | `pc`, `sp`, `functions` holding PC, `frames` innermost first: `slot`, `ret`, `call`, `target`, `caller` (a return address the code pushed as a constant has no `call`). 8061 images |
| `eval` | `expr` (required) | `expr`, `value` |
| `last_writer` | `addr` (required), `len` (1-256) | `writes`: `addr`, `pc` (null if nothing wrote it), `time_s`, `instruction`, `functions` |
| `debug_log` | `last` | `count`, `dropped`, `lines`: `addr`, `time_s`, `text` |
| `track_writes` | `on` (required) | `on`; `false` drops the record |

A `stop` is `{"kind", "text", ...}`: `breakpoint` (`addr`), `watchpoint` (`addr`, `write`, `old`, `new`, `by`: the instruction), `illegal` (`addr`, `opcode`), `watchdog` (`addr`), `interrupt` (`vector`, `from`), `returned`, `reached` (`addr`), `condition_error` (`addr`, `error`). A run that wrote debug log lines has `logged`.

```json
{"cmd":"plant","plant":"engine"}
{"cmd":"engine","mode":"crank","temperature":85}
{"cmd":"run","seconds":3}
{"cmd":"watch","addr":"0x29A","len":2,"on":"write"}
{"cmd":"run","seconds":1}
{"ok":true,"cmd":"run","instructions":8043,...,"pc":"0x2ACC","stop":{"kind":"watchpoint","text":"Write of 029A at 2AC8","addr":"0x029A","write":true,"old":65,"new":65,"by":"0x2AC8"}}
{"cmd":"last_writer","addr":"0x29A"}
{"ok":true,"cmd":"last_writer","addr":"0x029A","len":1,"writes":[{"addr":"0x029A","pc":"0x2AC8","time_s":3.011557,"instruction":"stw   R54,[R74+1c]","functions":["0x2A4C"]}]}
{"cmd":"stack"}
{"ok":true,"cmd":"stack","pc":"0x2ACC","sp":"0x0068","functions":["0x2A4C"],"frames":[{"slot":"0x0068","ret":"0x29C8","call":"0x29C6","target":"0x2A4C","caller":["0x27CA"]},...]}
{"cmd":"step_out"}
{"ok":true,"cmd":"step_out","instructions":132,...,"pc":"0x29C8","stop":{"kind":"returned","text":"Returned"}}
{"cmd":"unwatch"}
{"cmd":"break","addr":"0x2AC8","log":"saftot {ram.saftot} deg, R54={R54}"}
{"cmd":"run","seconds":0.2}
{"ok":true,"cmd":"run",...,"logged":11}
{"cmd":"debug_log","last":1}
{"ok":true,"cmd":"debug_log","count":11,"dropped":0,"lines":[{"addr":"0x2AC8","time_s":3.2022312,"text":"saftot 15.75 deg, R54=64"}]}
```

### Hex workspace and compare: regions, inspect, bookmark, unbookmark, bookmarks, notes, compare_load, compare_bytes, compare_regions, compare_functions, compare_function, compare_cal, compare_entry, compare_copy

The data behind the hex workspace (`src/regions.rs`, `src/notes.rs`; `docs/plans/analysis-workbench.md` Part 5, HX1) and the two-image compare (`src/compare.rs`; `docs/plans/strategy-compare.md`, CMP1).

- **The region map** says what every byte is, highest priority first: a ledger entry (`table.<id>`, `function.<id>`, `scalar.<id>`, `flag.<id>`, `ram.<id>`), a lookup the run recorded with no entry (`lookup 0x9B88`), what the program database says (`code`, `args`, `jump cell`, `vector`, `header`: the 0x2000-0x200F bytes that are not code, the checksum fix among them), or the address alone (`zero register`, `sfr`, `register`, `memory`, `fill`: 16+ equal 00 or FF bytes, or above the checksummed range a 32-byte block that repeats; otherwise `data`). A table's `layout` gives its column count, the hex row width that lines its rows up.
- **Bookmarks** are the strategy's notes (`notes.toml` beside its ledger, decision 3): a load starts them empty; `notes` gives the file text, and `notes` with `text` reads one back.
- **Functions** (`src/codediff.rs`, CMP2) are matched in rounds, most certain first: roots (reset, vectors), equal bytes, equal shape (constants, addresses and targets set aside), the call graph around matched pairs, the same calls to matched functions, and a score. Rounds 1-3 are facts (`fact`). A matched pair's code is aligned line for line; a call to the matched function, a jump to the aligned line and an address the byte alignment pairs compare as the same, so moved code is not a change.
- **Calibration** (`src/caldiff.rs`, CMP3): every ledger entry of either image is found on the other side by the same entry, the byte alignment, or the matched code (the instructions that form or read its address, carried through the function match). Values come in units from the definition of the side whose ledger has the entry. `compare_copy` writes B's bytes at A's address; a curve whose sentinel moved copies the longer extent, and a copy that would run into another entry is refused.
- **Compare** aligns the loaded image (with its edits) and the one `compare_load` loads, each over the bytes its file maps. Two images of one base and length align address for address unless the anchored alignment (unique 16-byte windows, then a byte diff between them) at least halves the bytes left unexplained, as moved code does. By default the header (the checksum fix) and fill are masked.

| Request | Fields | Returns |
|---|---|---|
| `regions` | `lo`, `hi` (default the whole map) | `regions`: `lo`, `hi`, `kind`, `entry`, `name`, `ledger` (from a ledger entry), `layout` (`cols`, `pair_bytes` or `element_bytes`) |
| `inspect` | `addr` (required) | `u8`, `s8`, `binary`, `u16`, `s16` (the word as the bus reads it, odd addresses included), `region`, `at` (`table.spark_base row 1 col 7`), `value` (in the entry's units), `flags` (bits ledger flags name at this byte), `instruction` (if one starts here), `executed`, `last_writer`, `bookmarks` |
| `bookmark` | `name`, `addr` (required), `len`, `id`, `comment`, `color`, `this_calibration` | the bookmark |
| `unbookmark` | `id` (required) | `removed` |
| `bookmarks` | none | `bookmarks` |
| `notes` | `text` | `text` (the `notes.toml` text), `bookmarks` |
| `compare_load` | `path` (required), `image_hash` | as `load`, for the second image |
| `compare_bytes` | `mask_header`, `mask_fill` (both default true), `masks` (`[[lo, hi], ...]`), `limit` (default 200) | `a`, `b` (name, strategy, calibration, mapped range), `same_bytes`, `changed_bytes`, `only_a_bytes`, `only_b_bytes`, `count`, `truncated`, `ranges`: `kind` (`changed`, `only_a`, `only_b`), `a`, `a_len`, `b`, `b_len`, `at` |
| `compare_functions` | `filter` (`all`, `changed`, `same`, `only`; default all), `limit` (default 500) | `functions_a`, `functions_b`, `matched`, `identical`, `changed`, `only_a`, `only_b`, `rounds` (pairs per round: `root`, `bytes`, `shape`, `call graph`, `calls`, `score`), `instructions` (`same`, `changed`, `only_a`, `only_b` over all pairs), `similarity`, `count`, `truncated`, `functions`: `a`, `b`, `state` (`same`, `changed`, `only a`, `only b`), `round`, `fact` (rounds 1-3), `similarity`, `same`, `changed`, `only_a`, `only_b`, `a_len`, `b_len` |
| `compare_function` | `a` (required: an entry in the loaded image, or an address inside a function) | `a`, `b`, `round`, `fact`, `similarity`, the counts, `moved` (same lines at another address), `lines`: `kind`, `a`, `b`, `a_text`, `b_text`, `why` (`constant`, `address`, `call`, `target`) |
| `compare_cal` | `filter` (`changed`, `all`, `missing`; default changed), `limit` (default 500) | `entries`, `found`, `changed`, `missing`, `how` (entries per way found: `ledger`, `alignment`, `code`), `count`, `truncated`, `rows`: `entry`, `name`, `kind`, `a` and `b` (`lo`, `hi`, or null), `how`, `changed`, `elements`, `max_delta` (B − A in units), `differs` |
| `compare_entry` | `entry` (required) | the row, and the values in units: a table's `rows`, `cols`, `row_name`, `col_name`, `unit`, `a_values`, `b_values`, `delta`; a curve's `x_unit`, `y_unit`, `a_points`, `b_points`; a scalar's `unit`, `a_values`, `b_values`; a flag's `bit`, `a_value`, `b_value` |
| `compare_copy` | `entries` (entry paths), `changed` (every entry that differs) | `count`, `copied` (`entry`, `addr`, `bytes`), `edits`; each copy is a `poke_cal` edit, and the command log holds those edits |
| `compare_regions` | `mask_header`, `mask_fill`, `masks` | `regions` of the loaded image with differences: the region fields plus `changed` (bytes), `b_lo`, `cells` (tables) and `max_delta` (B − A in the entry's units, tables and scalars); `only_b`: the compared image's regions with bytes only it has |

```json
{"cmd":"compare_load","path":"../eecanalyzer/GUFB/A9M.BIN"}
{"cmd":"compare_bytes","limit":2}
{"ok":true,"cmd":"compare_bytes","a":{"name":"A9L.bin",...,"first":"0x2000","last":"0x9FFF"},"b":{"name":"A9M.BIN",...,"first":"0x2000","last":"0xFFFF"},"same_bytes":32723,"changed_bytes":43,"only_a_bytes":0,"only_b_bytes":0,...,"count":24,"truncated":true,"ranges":[{"kind":"changed","a":"0x92D0","a_len":1,"b":"0x92D0","b_len":1,"at":"function.spkmul_dashpot point 1 x"},{"kind":"changed","a":"0x92D2","a_len":2,"b":"0x92D2","b_len":2,"at":"function.spkmul_dashpot point 2 x"}]}
{"cmd":"compare_regions"}
{"ok":true,"cmd":"compare_regions","count":11,"regions":[...,{"lo":"0x9574","hi":"0x95C3","kind":"table","entry":"table.spark_base","name":"Base part-throttle spark","ledger":true,"layout":{"cols":10},"changed":6,"b_lo":"0x9574","cells":6,"max_delta":-2.0},...],"only_b":[]}
{"cmd":"load","path":"../mercury64/A9L2/A9L2_220405.bin"}
{"cmd":"compare_load","path":"A9L.bin"}
{"cmd":"compare_functions","filter":"changed","limit":1}
{"ok":true,"cmd":"compare_functions","functions_a":261,"functions_b":257,"matched":256,"identical":234,"changed":22,"only_a":5,"only_b":1,"rounds":{"root":6,"bytes":228,"shape":4,"call graph":16,"score":2},"instructions":{"same":9697,"changed":16,"only_a":104,"only_b":44},"similarity":0.988,"filter":"changed","count":22,"truncated":true,"functions":[{"a":"0x2DC7","b":"0x2DC7","state":"changed","round":"call graph","fact":false,"similarity":0.978,"same":45,"changed":0,"only_a":1,"only_b":1,"a_len":46,"b_len":46}]}
{"cmd":"compare_function","a":"0x4312"}
{"ok":true,"cmd":"compare_function","a":"0x42C6","b":"0x42C6","round":"call graph","fact":false,"similarity":0.945,"same":52,"changed":2,"only_a":1,"only_b":1,"moved":0,"lines":[...,{"kind":"changed","a":"0x4312","b":"0x4312","a_text":"jnb   B3,R26,433f","b_text":"jnb   B3,R26,4330","why":"target"},...,{"kind":"only a","a":"0x432E","b":null,"a_text":"sjmp  433f","b_text":null,"why":null},{"kind":"only b","a":null,"b":"0x432E","a_text":null,"b_text":"scall 434b","why":null},...]}
{"cmd":"compare_load","path":"../eecanalyzer/GUFB/A9M.BIN"}
{"cmd":"compare_cal","limit":1}
{"ok":true,"cmd":"compare_cal","entries":197,"found":197,"changed":9,"missing":0,"how":{"ledger":197},"filter":"changed","count":9,"truncated":true,"rows":[{"entry":"function.spkmul_dashpot","name":"Closed-throttle spark multiplier vs dashpot air","kind":"curve","a":{"lo":"0x92CE","hi":"0x92D3"},"b":{"lo":"0x92CE","hi":"0x92D5"},"how":"ledger","changed":3,"elements":4,"max_delta":null,"differs":true}]}
{"cmd":"compare_entry","entry":"function.spkmul_dashpot"}
{"ok":true,"cmd":"compare_entry",...,"x_unit":"lb/min","y_unit":"×","a_points":[[0.0,0.6484375],[0.09375,0.9921875],[3.984375,0.9921875]],"b_points":[[0.0,0.6484375],[0.09375,0.8984375],[0.84375,0.9921875],[3.984375,0.9921875]]}
{"cmd":"compare_copy","changed":true}
{"ok":true,"cmd":"compare_copy","count":9,"copied":[{"entry":"function.spkmul_dashpot","addr":"0x92CE","bytes":8},{"entry":"scalar.purge_timers","addr":"0x93F6","bytes":5},{"entry":"table.spark_base","addr":"0x9574","bytes":80},...],"edits":9}
{"cmd":"inspect","addr":"0x9585"}
{"ok":true,"cmd":"inspect","addr":"0x9585","u8":136,"s8":-120,"binary":"10001000","u16":34952,"s16":-30584,"region":{"lo":"0x9574","hi":"0x95C3","kind":"table","entry":"table.spark_base",...},"at":"table.spark_base row 1 col 7","value":34.0,"instruction":null,"executed":0,"last_writer":null,"bookmarks":[]}
```

### Defining a strategy: census, probe, sweep, axis

The definition loop as commands (`src/census.rs`, `docs/plans/analysis-workbench.md` phase LW1): what the hand-made censuses of A9L, T4J1 and VET1 did with Python scripts (`research/05-hardware-io/*-definition/probes/`).

- **`census`** runs seven conditions on the bench with raw inputs, as `gen.py` did: `koeo` (5 s), `crank` (200 RPM), `idle` (800 RPM), `part` (2500 RPM, TP 380, MAF 230), `wot` (2500 then 4500 RPM, TP 920), `decel` (part load, then TP 180, MAF 60) and `cold` (ECT 820, ACT 780). With `plant: "engine"` (needs an engine profile), eleven conditions run on the engine simulator instead: `engine-crank`, `engine-idle`, `engine-idle-gear` (650 RPM held in first), `engine-part` (2500 RPM held, 25 % throttle), `engine-purge` (the same for 240 s: canister purge starts minutes after a start), `engine-wot`, `engine-decel`, `engine-cold` (a -7 °C start), `engine-drive` (the `city-drive` routine), `self-test` (`koeo`) and `engine-koer` (`koer`). `plant: "both"` runs all eighteen. Each runs in a session of its own on the loaded image and its edits (so a `poke_cal` that opens a calibration gate applies), and the session is left as it was. A lookup belongs to a condition when its read count rises during the condition (not its setup). Every lookup call site the program database lists that no run returned through is a gated row; its table or curve address comes from a rule (`base+constant`: an `ad3w Rx,Rfn,#k` before the call; `inline base word`: the word after the call, Rf0 + 2 × bits 15-13, plus bits 12-0) that is used for a stub only when it gave the recorded address for every read lookup through that stub (or, for a stub no run used, every stub of the same kind and argument count). A gated call no verified rule decodes is a row with its call site and no address.
- **Wiring:** which A/D channel is VPWR, MAF, TP, ECT, ACT and EGO, and which HSI pin is BP and VSS, comes from the ledger's `[signals]`; give `wiring` for a strategy whose ledger has none (T4J1: `{"vpwr":2,"maf":6,"tp":7,"ect":8,"act":9,"ego":11,"pips_per_rev":3,"bp":2,"vss":5}`).
- **`probe`** runs `seconds` from the machine as it is, then again from the same state after the `change` requests, and gives each `watch` expression in both runs and the difference; **`sweep`** steps an A/D channel and fits each watch expression to a line. Both leave the machine as they found it (state, edits, coverage).
- **`axis`** finds the curves that feed a table's row and column positions (the argument's source; or, when the position is read from RAM, the curves whose results the code stores there, chosen by which gives the position now) and inverts them at each whole row and column, in the curve's ledger units when it has an entry. `ambiguous` is true when another candidate gives the same position now (a probe of the curve would settle it).

| Request | Fields | Returns |
|---|---|---|
| `census` | `wiring`, `conditions` (default all of the plant's), `plant` (`bench`, `engine` or `both`; default `bench`) | `strategy`, `plant`, `conditions`, `read`, `gated`, `gated_unknown_address`, `rules` (`rule`, `stub`, `matches`, `mismatches`, `used`), `rows` (`addr`, `kind`, `dims`, `entry`, `read`, `conditions`, `returns`, `stubs`, `region` such as `Rf4+0x1E6`, `count`, `stores`, `call_sites`, `reason`), and `tsv`: the rows in the hand-made census.tsv columns plus `call_sites` (`hint` and `batch` left empty for the author) |
| `probe` | `change` (requests: `poke_cal`, `set_ad`, `set_hsi`, `set_pip_rpm`, `set_hsi_wave`, `write_ram`, `engine`), `watch` (expressions), `seconds` (default 2) | `watch`: `expr`, `base`, `changed`, `delta` |
| `sweep` | `channel`, `from`, `to` (counts), `steps` (default 8), `watch`, `seconds` per step (default 1) | `counts`, `fits`: `expr`, `values`, `slope`, `intercept`, `max_residual` |
| `axis` | `addr` (a table read since the load) | `rows`, `cols`, `axes`: `axis` (`row`, `column`), `normaliser`, `entry`, `candidates`, `ambiguous`, `y_per_index`, `position`, `normaliser_now`, `breakpoints_raw`, `breakpoints` (in the curve's units) |

```json
{"cmd":"census","wiring":{"vpwr":2,"maf":6,"tp":7,"ect":8,"act":9,"ego":11,"pips_per_rev":3,"bp":2,"vss":5}}
{"ok":true,"cmd":"census","strategy":"v3-e708e5b1cf7b8d36",...,"read":142,"gated":76,"gated_unknown_address":12,"rules":[{"rule":"base+constant","stub":"0x75FD","matches":14,"mismatches":0,"used":true},...],"rows":[...],"tsv":"address\tkind\tdims\tentry\tread\t..."}
{"cmd":"probe","change":[{"cmd":"poke_cal","addr":"0x9574","bytes":"..."},{"cmd":"poke_cal","addr":"0x95C4","bytes":"..."}],"watch":["ram.saftot","sword[0x29A]"],"seconds":1}
{"ok":true,"cmd":"probe","seconds":1.0,"watch":[{"expr":"ram.saftot","base":37.5,"changed":38.5,"delta":1.0},{"expr":"sword[0x29A]","base":150.0,"changed":154.0,"delta":4.0}]}
{"cmd":"axis","addr":"0x9574"}
{"ok":true,"cmd":"axis","addr":"0x9574","rows":8,"cols":10,"axes":[{"axis":"row","normaliser":"0x8CB2","candidates":["0x8CB2","0x8CFA"],"ambiguous":true,...,"breakpoints":[0.05,0.1,0.2,0.3,0.4,0.5,0.6,0.75]},{"axis":"column","normaliser":"0x8CDE","entry":"function.rpm_scale",...,"breakpoints":[500.0,700.0,900.0,1100.0,1300.0,1500.0,2000.0,2500.0,3000.0,4000.0]}]}
```

### Data information, find and checksums

ImHex's data information, find and hashes for an EEC-IV image (`src/datainfo.rs`, `docs/plans/analysis-workbench.md` phase HX2).

- **Read heat.** `track_reads` counts every data read of every address from the next run on (instruction fetches are not reads); the counts are the session's from then until the next load, collected after each run, and are not part of a snapshot (a probe's runs add to them). `census` with `heat: true` counts in every condition and adds the sum to the session's. `read_heat` gives the ROM bytes read, how many are in ledger entries, and the runs of read bytes no entry covers, each with the region that owns it (`data`, `args` for inline call arguments, `jump cell`, `vector`, `fill`): the scalars, flags and tables the strategy uses that nothing defines yet. Counting costs run speed, like `track_writes`.
- **`data_info`** gives per window (default 256 bytes) the entropy in bits per byte, the bytes of each region kind, and the reads and bytes read; and the byte histogram of the range. Tables and curves sit near 5 bits per byte on A9L, code near 7.
- **`find`** looks for one of: `bytes` (hex pairs, `??` or `*` for any byte), `text`, `code` (the text of the instructions the identity walk reached, case and spacing ignored, `*` any run of characters), or a number: `value` at `scale` (raw = value / scale) or `raw`, as a `width` (`byte`, `word`) and `signed`. The range is `lo`..`hi` (default the image), or a ledger `entry`'s bytes. Each result has the address, length, the bytes or instruction, and where it is (`function.lug_fuel_sea point 4 x`).
- **`checksum`** gives the image's own checksum when it has an A9L-style table (found at load): the 16-bit word sum over its range now, edits included (0 when it holds), and `fix`, what a correction word would have to change by; the SHA-256 of the file as loaded and of the mapped image now; the strategy and calibration ids; and with `lo`/`hi`, the word and byte sums of that range.

| Request | Fields | Returns |
|---|---|---|
| `track_reads` | `on` | `on`, `bytes_read` so far |
| `read_heat` | `lo`, `hi` (default the image), `limit` (runs listed, default 500) | `bytes_read`, `in_entries`, `not_defined`, `not_defined_by_kind`, `undefined` (`lo`, `hi`, `bytes`, `reads`, `kind`, `entry`, `at`), `truncated` |
| `data_info` | `lo`, `hi`, `window` (16-65536, default 256) | `entropy` of the range, `heat`, `windows` (`lo`, `hi`, `entropy`, `classes`, `reads`, `read_bytes`), `histogram` (256 counts) |
| `find` | one of `bytes`, `text`, `code`, `value`, `raw`; `width`, `signed`, `scale`; `lo`, `hi` or `entry`; `limit` (default 200) | `count`, `more`, `results` (`addr`, `len`, `text`, `at`) |
| `checksum` | `lo`, `hi` (optional range to sum) | `strategy`, `calibration`, `sha256`, `sha256_now`, `edits`, `table`, `range`, `sum`, `holds`, `fix`, `selection` (`word_sum`, `byte_sum`) |

```json
{"cmd":"checksum"}
{"ok":true,"cmd":"checksum","strategy":"v3-2c550ab8f545f046","calibration":"74a5214be4686901","sha256":"b65e5384964ca324555f58370af73debf23a559b7aa497fc13ebee00c9d7b42e","sha256_now":"b65e5384...","edits":0,"table":"0x786A","range":["0x2000","0x9FFF"],"sum":"0x0000","holds":true,"fix":"0x0000"}
{"cmd":"find","value":650,"scale":0.25,"width":"word"}
{"ok":true,"cmd":"find","lo":"0x2000","hi":"0x9FFF","count":2,"more":false,"results":[{"addr":"0x983A","len":2,"text":"28 0A","at":"function.lug_fuel_sea point 4 x"},{"addr":"0x9AD4","len":2,"text":"28 0A","at":"data"}]}
{"cmd":"find","code":"ad3w *,Rf6,4e"}
{"ok":true,"cmd":"find","lo":"0x2000","hi":"0x9FFF","count":1,"more":false,"results":[{"addr":"0x6350","len":5,"text":"ad3w  R30,Rf6,4e","at":"code"}]}
{"cmd":"track_reads","on":true}
{"cmd":"run","seconds":2}
{"cmd":"read_heat","lo":"0x8000","limit":3}
{"ok":true,"cmd":"read_heat","lo":"0x8000","hi":"0x9FFF","bytes_read":482,"in_entries":148,"not_defined":334,"not_defined_by_kind":{"fill":2,"data":332},"undefined":[{"lo":"0x862A","hi":"0x8651","bytes":40,"reads":40,"kind":"data","entry":null,"at":"data"},...],"truncated":true}
{"cmd":"data_info","lo":"0x9000","hi":"0x97FF","window":1024}
{"ok":true,"cmd":"data_info","lo":"0x9000","hi":"0x97FF","window":1024,"entropy":5.397,"heat":true,"windows":[{"lo":"0x9000","hi":"0x93FF","entropy":5.386,"classes":{"table":328,"curve":346,"scalar":59,"fill":12,"data":279},"reads":23701,"read_bytes":52},...],"histogram":[593,29,23,...]}
```

### Writing the ledger: draft, define, evidence, reverify

The ledger draft (`src/draft.rs`, `src/ledger_edit.rs`, `docs/plans/analysis-workbench.md` phase LW2): what was done by hand-editing `ledger.toml`, as commands. A draft is a ledger file and its edits; it needs no image (except `define_lookup` and measured evidence), stays open across loads, and is logged so a replay rebuilds it (except `draft_write`, and `attach_evidence` with `measured`, whose probe is not logged; the evidence keeps its own log).

- **Checked as it is made.** After every edit the whole draft is loaded as a ledger (the same loader the registry uses). An edit that adds a problem other than a missing key is refused and the draft stays as it was: an unknown key, a value of the wrong type, a reference to no entry, an entry something else needs (an axis a table uses, RAM a profile reads, the curve a capability needs). Missing keys are allowed while an entry is being written, and listed in `problems`; `draft_write` is refused until there are none.
- **Label rules.** Raising a label to FACT (the entry's, or a field's in `field_labels`) needs evidence on the entry of kind `rom`, `listing`, `static`, `lookup`, `probe`, `dynamic` or `test`; `research` and `xdf` evidence supports INFERENCE only. Labels the file already has are not re-judged.
- **In place.** The file is rewritten line by line: a key that did not change keeps its bytes, comments and alignment; a changed key keeps its `key   = ` prefix; a new key goes where its kind's key order puts it, aligned with its neighbours; a new entry goes after the last entry of its kind. Every GUFB, T4J1 and VET1 entry changed or dropped and then defined again from its values gives the file byte for byte (`tests/ledger_draft.rs`).
- **`define_lookup`** starts an entry from the run's lookup record (as `lookup_details` gives it): the address, and for a curve the width, input sign, output sign when the search showed it, and the ROM pairs, labelled FACT in `field_labels` by `lookup` evidence; the entry's own label is UNKNOWN. A table gets two axis entries to fill (`<id>_rows`, `<id>_cols`). The id defaults to `t_<addr>` or `f_<addr>` (ledger-format §2.1). Refused when the ledger or the draft already defines the address.
- **Measured evidence.** `attach_evidence` with `measured: true` takes the last `probe`, `sweep` or `axis` since the load, which must have run on the ledger's reference member: its command log (the session's state-changing commands since the load, without `load` and the draft's own, then the measuring request) is written with the ledger to `research/05-hardware-io/<name>-definition/probes/<kind>-<id>-<n>.jsonl`, and the evidence gets `log`, `result` and `expect` (the result as `reverify` writes it, for example `probe: ram.saftot 37.25 -> 38.25 (1)`: base, changed and the difference). With `field`, FACT-kind evidence labels that field FACT (for the reference member, which the run used).
- **`reverify`** re-checks a ledger against its reference member: the image's size and hash; every curve's `reference` pairs as the lookup reads them (and that the lookup stops at the last); every scalar's and flag's `reference`; every table inside the image; and every evidence `log` replayed in a fresh session on the image (each log once, in parallel), the last response compared with `expect` where the evidence has one. A hand-written log with no `expect` passes when it replays without an error. On an open draft, logs not yet written are replayed from the draft. GUFB: 245 checks with its 28 probe logs, about 80 s on 4 cores; T4J1 109, VET1 72 (they have no logs).

| Request | Fields | Returns |
|---|---|---|
| `draft_open` | `path` (a `ledger.toml`; default the ledger verified for the loaded image) | the status: `source`, `file`, `changes` (`entry`, `change`: new, changed, dropped), `valid`, `missing`, `problems` (`field`, `reason`), `logs` |
| `draft` | `entry` (optional `kind.id`) | the status, and with `entry` its keys as the draft has them |
| `define` | `entry` (`kind.id`: axis, table, function, scalar, flag, ram, relation, members), `fields` (object; null removes a key), `replace` (default false) | the status |
| `define_lookup` | `addr`, `kind`, `id` | `entry` and the status |
| `set_label` | `entry`, `field` (optional), `label` (FACT, INFERENCE, UNKNOWN; for a field FACT or INFERENCE, absent to remove) | the status |
| `attach_evidence` | `entry`, `kind`, `src`, `label`, `result`, `field`, `measured` | the status |
| `drop_entry` | `entry` | the status |
| `draft_diff` | | `changes`, `diff` (unified hunks against the file, the file's line numbers) |
| `draft_write` | `path` (default the opened file) | `written` (the ledger and logs), and the status of the draft, which starts afresh from what was written |
| `draft_discard` | | `discarded`, `changes` |
| `reverify` | `path` (default the draft, else the image's ledger), `logs` (default true), `entries` (default all) | `ledger`, `member`, `checks`, `logs_replayed`, `passed`, `failed` and `all` (`entry`, `check`: size, sha256, reference, inside, log, expect; `ok`, `detail`) |

```json
{"cmd":"draft_open"}
{"ok":true,"cmd":"draft_open","source":"research/09-calibrations/GUFB/ledger.toml","file":".../research/09-calibrations/GUFB/ledger.toml","changes":[],"valid":true,"missing":0,"problems":[],"logs":[]}
{"cmd":"probe","change":[{"cmd":"poke_cal","addr":"0x9574","bytes":"..."},{"cmd":"poke_cal","addr":"0x95C4","bytes":"..."}],"watch":["ram.saftot"],"seconds":1}
{"ok":true,"cmd":"probe","seconds":1.0,"watch":[{"expr":"ram.saftot","base":37.25,"changed":38.25,"delta":1.0}]}
{"cmd":"attach_evidence","entry":"table.spark_base","kind":"probe","field":"scale","measured":true}
{"ok":true,"cmd":"attach_evidence",...,"changes":[{"entry":"table.spark_base","change":"changed"}],"valid":true,"missing":0,"problems":[],"logs":["research/05-hardware-io/a9l-definition/probes/table-spark_base-1.jsonl"]}
{"cmd":"draft_diff"}
{"ok":true,"cmd":"draft_diff","changes":[...],"diff":"--- research/09-calibrations/GUFB/ledger.toml\n+++ research/09-calibrations/GUFB/ledger.toml (draft)\n@@ -364,3 +364,7 @@\n label     = \"FACT\"\n+field_labels = { scale = \"FACT\" }\n src       = \"a9l-tables-and-idle.md:54 ...\"\n+evidence  = [\n+  { kind = \"probe\", src = \"probe on openeec-a9l (A9L.bin)\", label = \"FACT\", log = \"research/05-hardware-io/a9l-definition/probes/table-spark_base-1.jsonl\", result = \"probe: ram.saftot 37.25 -> 38.25 (1)\", expect = \"probe: ram.saftot 37.25 -> 38.25 (1)\" },\n+]\n \n"}
{"cmd":"reverify","entries":["table.spark_base"]}
{"ok":true,"cmd":"reverify","ledger":"research/09-calibrations/GUFB/ledger.toml","member":"openeec-a9l","checks":2,"logs_replayed":1,"passed":true,"failed":[],"all":[{"entry":"table.spark_base","check":"inside","ok":true,"detail":"0x9574..0x95C3"},{"entry":"table.spark_base","check":"expect","ok":true,"detail":"research/05-hardware-io/a9l-definition/probes/table-spark_base-1.jsonl: probe: ram.saftot 37.25 -> 38.25 (1)"}]}
```

The probe ran after a warm start held at 2500 RPM and 20 % throttle (the `engine` and `run` requests before it are in the log the evidence keeps).

### Analysis: slice and find_value

The program database as analyses (`src/slice.rs`, `docs/plans/analysis-workbench.md` phase AN1). `find` (bytes, values, text and instructions) is in "Data information, find and checksums".

- **`slice`** is the backward slice of a variable from the code alone: the instructions that compute it, the RAM they pass through, and the calibration they read. A register value is traced back through the control-flow graph to its writers, into a called routine's returns when the routine writes it, and up to the callers at a function's entry; a register the strategy uses as a global (written directly in at most 8 functions, like A9L's spark sum in Rc2) is also traced through all its writers. A lookup call is a calibration read: its table or curve address comes from the call's argument trace (formed with the program database's base registers) and its inputs are traced on. RAM is traced through every instruction that writes it where the base registers resolve the address (writes through a changing index are missed). It over-approximates: everything on any path is in it.
- **`find_value`** searches RAM over time: `start` takes every register and RAM location (0x0018 up to the ROM; words at even addresses) as a candidate at its value now; each later op keeps the candidates whose value now passes it against their value at the last op: `changed`, `unchanged`, `increased`, `decreased`, `equals` (raw), `ratio` (now / last within `tolerance`), `between` (a raw range). Change the machine between ops (an input, a run).

| Request | Fields | Returns |
|---|---|---|
| `slice` | `addr`, `len` (1-4, default 2) | `instructions` (count), `code` (their addresses), `ram_bytes`, `ram` (ledger RAM entries passed through), `entries` (ledger tables, curves and scalars reached), `calibration` (`addr`, `via`: table, function or read, `at`: the call or instruction, `depth`, `entry`, `region`), `unresolved_lookups`, `truncated` |
| `find_value` | `op`; with `start`: `width`, `signed`; `value`, `tolerance` (default 0.02), `range` | `step`, `width`, `count`, `candidates` (the first 50: `addr`, `value`, `name`, `at`) |

```json
{"cmd":"set_pip_rpm","rpm":1000}
{"cmd":"run","seconds":1.5}
{"cmd":"find_value","op":"start"}
{"ok":true,"cmd":"find_value","op":"start","step":1,"width":"word","count":4084,"candidates":[...]}
{"cmd":"set_pip_rpm","rpm":2000}
{"cmd":"run","seconds":1.5}
{"cmd":"find_value","op":"ratio","value":2,"tolerance":0.03}
{"ok":true,"cmd":"find_value","op":"ratio","step":2,"width":"word","count":15,"candidates":[{"addr":"0x00AE","value":8000,"name":"ram.rpmx4","at":"ram.rpmx4"},...]}
{"cmd":"set_pip_rpm","rpm":1000}
{"cmd":"run","seconds":1.5}
{"cmd":"find_value","op":"ratio","value":0.5,"tolerance":0.03}
{"ok":true,"cmd":"find_value","op":"ratio","step":3,"width":"word","count":4,"candidates":[{"addr":"0x00AE","value":4000,"name":"ram.rpmx4","at":"ram.rpmx4"},{"addr":"0x00C6","value":1,"name":null,"at":"register"},{"addr":"0x0162","value":4000,"name":null,"at":"memory"},{"addr":"0x029E","value":15925,"name":null,"at":"memory"}]}
{"cmd":"slice","addr":"0x029A"}
{"ok":true,"cmd":"slice","addr":"0x029A","len":2,"instructions":1072,"code":["0x2036",...],"ram_bytes":89,"ram":["ram.vbat","ram.bp","ram.saftot",...],"entries":["function.adapt_load_scale",...],"calibration":[...,{"addr":"0x9574","via":"table","at":"0x573E","depth":11,"entry":"table.spark_base","region":"table.spark_base row 0 col 0"},{"addr":"0x95C4","via":"table","at":"0x56FA","depth":10,"entry":"table.spark_lom_sea","region":"table.spark_lom_sea row 0 col 0"},...],"unresolved_lookups":[],"truncated":false}
```

### Live definitions and "view as"

The live editor and the visualisers (`src/visual.rs`, `docs/plans/analysis-workbench.md` phase HX3).

- **`draft_text`** makes the open draft a whole ledger text, as an editor holds it: every section whose keys differ from the file's is changed, sections the text lacks are dropped, new ones added. It is not refused for what does not load (the status lists the problems); a syntax error leaves the draft as it was. The draft still renders through the in-place writer: sections the text leaves alone keep their bytes, changed keys take the file's alignment, and comments typed inside a changed section are not kept.
- **`draft_preview`** on: while the draft loads (the last version that loaded otherwise), it names the loaded image in place of the verified ledger: `regions` and everything on the region map (`inspect`, `read_heat`, `find`), `lookups`, `undefined`, `definition` and `lookup_details`, with every table and curve it has even when it declares no `definition` capability. Only for an image of the draft's strategy; gating (the capabilities) stays with the verified ledger.
- **`view_as`** shows `lo..hi` (at most 4096 bytes) as a `table` (rows of `cols` cells), a `curve` (X, Y pairs of bytes or words, as stored) or `words`. A table's column count, unless given, is guessed from, in order: the run's lookup record of a table there (`run`), the constant a table lookup call in the code loads into the column register with this table's address (`code`; the address formed from the program database's base registers, so it works on a fresh load), or the width whose rows line up best (`bytes`: the mean difference to the cell below and beside, over widths that divide the range). A table whose cells are all equal fits every width: `from` is `flat`. On A9L the code gives the count of all 23 GUFB tables read through the table lookup, from a fresh load; the bytes alone get 16 (`tests/view_as_a9l.rs`).

| Request | Fields | Returns |
|---|---|---|
| `draft_text` | `text` | `sections_changed`, the draft's status, `preview` |
| `draft_preview` | `on` | `on`, `applies` (the image is the draft's strategy), `loads`, `tables`, `functions` |
| `view_as` | `lo`, `hi`, `as` (`table`, `curve`, `words`), `cols`, `signed`, `width` (`byte`, `word`), `y_signed` | table: `cols`, `rows`, `guess` (`cols`, `from`: run, code, bytes or flat; `run`, `code` (`cols`, `site`), `bytes`, `scores`), `cells`; curve: `points`; words: `words` |

```json
{"cmd":"view_as","lo":"0x96C0","hi":"0x970F","as":"table"}
{"ok":true,"cmd":"view_as","lo":"0x96C0","hi":"0x970F","as":"table","cols":10,"rows":8,"guess":{"cols":10,"from":"code","run":null,"code":[{"cols":10,"site":"0x5613"}],"bytes":null,"scores":[{"cols":2,"score":0.0},...]},"cells":[[0,0,0,0,0,0,0,0,0,0],...]}
{"cmd":"view_as","lo":"0x8DB0","hi":"0x8DC7","as":"curve"}
{"ok":true,"cmd":"view_as","lo":"0x8DB0","hi":"0x8DC7","as":"curve","points":[[255,236],[232,236],[224,251],[209,10],[184,23],[73,67],[37,90],[20,111],[13,127],[0,127],[127,6],[110,6]]}
```

The first is `table.spark_torque_reduction`, all zeros, so only the code's lookup call at 0x5613 gives its width. The second runs past the end of the thermistor curve (its last pair is 0, 127): `view_as` shows the bytes it is given.

### a9l_readings

The strategy's own view of the engine, read from its RAM through the dashboard profile (needs one).
The GUFB (A9L) entries and their scalings are in its ledger, from the research corpus
(`research/05-hardware-io/engine-sim-a9l.md`).

| Response field | Meaning |
|---|---|
| `rpm` | Rpmx4 / 4 |
| `cranking`, `underspeed`, `synced`, `fuel_in_sync` | status flags |
| `ect_f`, `act_f` | °F |
| `vbat` | volts |
| `bp_inhg` | INFERENCE on the unit |
| `maf` | ROM airflow units |
| `spark_adv` | Saftot, ° BTDC |
| `pw_ms` | bank 1 pulse width including the offset |
| `lambse1` | desired air-fuel ratio relative to stoichiometric |
| `closed_loop` | the strategy is in closed loop |
| `load` | fraction of a full cylinder |
| `lugtmr` | the load-management spark blend, 0-32 |

```json
{"cmd":"a9l_readings"}
{"ok":true,"cmd":"a9l_readings","rpm":1498.0,"cranking":false,"underspeed":false,"synced":true,"fuel_in_sync":true,"ect_f":186.0,"act_f":178.0,"vbat":14.1875,"bp_inhg":30.0,"maf":89,"spark_adv":15.0,"pw_ms":3.1704,"lambse1":0.815,"closed_loop":false,"load":0.1027,"lugtmr":0}
```

### codes

Trouble-code blocks decoded from the self-test output line (STO; the self-test profile's, A9L: LSO
bit 5) since the last load, reset or key cycle. Needs a self-test profile. Each block is
`{"class","start_s","end_s","pulses","codes"}`:

- `class` is one of:
  - `hyper`: the ROM-OK burst after reset;
  - `fast`: codes for a STAR-type tester;
  - `slow`: codes readable on a lamp;
  - `level`: STO held on;
  - `other`.
- `codes` lists the decoded codes. A healthy KOEO gives a `fast` block `[11,10,11]`: 11 means
  pass, and 10 is the separator.

```json
{"cmd":"codes"}
{"ok":true,"cmd":"codes","blocks":[{"class":"hyper","start_s":5.1046124,"end_s":5.1108436,"pulses":2,"codes":[]},{"class":"fast","start_s":14.633273,"end_s":14.8133806,"pulses":5,"codes":[11,10,11]},{"class":"slow","start_s":18.8734356,"end_s":53.8736178,"pulses":9,"codes":[11,11,10,11,11]}]}
```

### routine

Runs a routine to the end, or for at most `max_seconds` of emulated time (default 1200). A routine
is a scripted drive with checks, one step per line. The language is documented at the top of
`emulator/src/routine.rs`, and the built-in routines are in `emulator/routines/`. Give exactly one
of `text` or `builtin`.

Routines with driving steps need the engine plant. Without it the routine stops at once with
`"status":"aborted"`. Steps that only use the module (`key cycle`, `key off`/`acc`/`on`,
`sti ground`, `wait`, `expect codes`, `expect phase`, `expect phases`) also run on the bench;
`key start` needs the engine plant, as `start` does. `key off` and `key acc` need a key-cycle
profile, as `key cycle` does. `start` with the key Off or Acc stops the routine at once with
`"reason":"Ignition off"`.

A routine cannot hold the session:

- Its steps are checked when it is read, against the same ranges as the `engine` command. No
  value may be NaN or an infinity, and no time may be negative.
- It may have at most 100,000 steps once its `repeat` blocks are copied out
  (`routine::MAX_STEPS`). A longer one, such as `repeat 1000000000`, is refused before it runs,
  with an error that names the limit.
- At `max_seconds` of emulated time a routine still running stops with `"status":"aborted"`.

The routine runs to its end within the one request: there is no progress report and no way to
cancel it part way (planned, see `docs/plans/definition-workbench.md`, phase 6).

| Field | |
|---|---|
| `text` | the routine itself, with lines separated by `\n` |
| `builtin` | a built-in routine by name: `cold-start`, `city-drive`, `highway`, `wot-pull`, `koeo`, `koer`, `dyno-sweep`, `hot-restart`, `stall`, `edis-los`, `key-start`, `cold-start-key`, `flood-clear` |
| `max_seconds` | optional, at most 3600 |

| Response field | Meaning |
|---|---|
| `status` | `"finished"` or `"aborted"` (`reason` says why) |
| `passed`, `failed` | check counts |
| `seconds` | emulated time the routine took |
| `log` | `[{"t","line","kind","text"}]`; `kind` is `step`, `info`, `pass` or `fail` |

```json
{"cmd":"routine","text":"throttle 20 over 1\nwait 2\nexpect rpm 1400..1600\n","max_seconds":10}
{"ok":true,"cmd":"routine","name":"Untitled","status":"finished","reason":null,"passed":1,"failed":0,"seconds":3.0001124,"log":[{"t":0.0,"line":1,"kind":"step","text":"throttle 20 % over 1 s"},{"t":1.0000346,"line":2,"kind":"step","text":"wait 2 s"},{"t":3.0001124,"line":3,"kind":"pass","text":"rpm in 1400..1600: 1500.0"},{"t":3.0001124,"line":0,"kind":"pass","text":"finished: 1 check(s) passed"}]}
```

### log

The command log: every command that changed the session since the `load`, in order, written as
requests. Queries (`info`, `read`, `lookups`, `outputs`, `engine` with no fields, ...) and
failed requests are not in it. A `load` starts a new log; after `ledgers` the log starts with
that request, so a replay loads the same ledgers. Each `load` entry carries the path as it was
given and the image's `image_hash`. It takes no fields.

| Response field | Meaning |
|---|---|
| `count` | commands in the log |
| `truncated` | `true` if the session ran more than 100,000 logged commands, after which the log stops growing and cannot be replayed exactly |
| `commands` | the requests, each in the form `eec-bench` reads (addresses as hex strings, bytes as arrays; optional fields appear only when given) |

```json
{"cmd":"log"}
{"ok":true,"cmd":"log","count":7,"truncated":false,"commands":[{"cmd":"load","path":"A9L.bin","image_hash":"fnv1a64:462e617b0005711e"},{"cmd":"set_pip_rpm","rpm":800.0,"pips_per_rev":4},{"cmd":"set_hsi_wave","pin":5,"hz":20.0},{"cmd":"set_ad","channel":1,"counts":600},{"cmd":"run","seconds":1.0},{"cmd":"snapshot","name":"a"},{"cmd":"drop_snapshot","name":"a"}]}
```

### ledgers, ledger

These two are answered beside `help` (`help` lists them under `ledger_commands`).

`ledgers` loads strategy ledgers: the built-in ones plus every `<dir>/*/ledger.toml` (each folder
named after its strategy, with its `code.sig` unless the ledger declares no capability or only `dcl`), and the
EEC-V group files `<dir>/*/group.toml`, which are listed under `groups` and never matched. A directory ledger with a built-in one's key
replaces it. `dir` resolves like `load` paths; `null` or no `dir` keeps the built-in ledgers only.
It is allowed only before the first `load` (otherwise "load ledgers before the image"), and every
later `load` logs it first. A bad file refuses the whole request, listing every problem.
`eec-bench --ledgers DIR` sends it before anything else, with `DIR` made absolute so the log
replays from any directory.

```json
{"cmd":"ledgers","dir":"."}
{"ok":true,"cmd":"ledgers","ledgers":[{"key":"v3-2c550ab8f545f046","strategy":"GUFB","source":"././GUFB/ledger.toml","builtin":false}],"groups":[]}
```

`ledger` returns the ledger verified for the image's strategy: `key`, `strategy`, `short_name`,
`source`, `builtin`, `match` (as `info.definition_match`), `related` (the key of a related ledger,
else `null`), `member` (the ledger's member image with this calibration id, or `null`),
`capabilities`, `conflicts` (`[entry, text]` pairs) and `file`, the whole ledger file as a tree in
file order with addresses and `"a/b"` scales as written. With no verified ledger every field is
`null` except `match` and `related`, and `capabilities` is `[]`. When the verified ledger is a
stub (no definition), `match` and `related` come from the related search over the other ledgers,
so a patched A9L2 shows its stub's `key` and GUFB as `related`.

```json
{"cmd":"ledger"}
{"ok":true,"cmd":"ledger","key":"v3-2c550ab8f545f046","strategy":"GUFB","short_name":"A9L","source":"research/09-calibrations/GUFB/ledger.toml","builtin":true,"match":{"kind":"verified",...},"related":null,"member":"openeec-a9l","capabilities":["definition","cal","labels","key_cycle","self_test","dashboard","bench","engine","phase"],"conflicts":[["ram.fmem","ignition-switch.md section 1.2 names b6 Efm (ECT) and b7 Cfm; ..."],...],"file":{"schema":"ledger/1","identity":{...},...}}
```

### strategies, strategy

These two are answered beside `help` (`help` lists them under `strategy_commands`). They describe
the strategies of the session's ledgers (the built-in ones, or those `ledgers` loaded), for a
strategy browser. They need no image, work before and after `load`, and are not logged.

Every fact in their responses (a vehicle, a year range, an ECU feature) is
`{"v", "label", "src", "note"}`. The label is FACT, INFERENCE, UNKNOWN or CONFLICT. A CONFLICT
`v` gives each side as `A [src] | B [src]`, an UNKNOWN fact has no `v`, and `src` names the
ledger's `[sources]` ids (`S-MS, S-CT`). A missing fact is `null`.

`strategies` takes no fields. It lists the ledgers in registry order, then the EEC-V groups:

| Response field | Meaning |
|---|---|
| `key` | the strategy key (`v3-...`), or the group id (`eecv-...`) |
| `form` | `ledger`, or `group` for an EEC-V group (never matched to an image) |
| `strategy`, `short_name` | the ledger's folder name and short name |
| `family` | `EEC-IV` or `EEC-V` |
| `source`, `builtin` | where the file was read from, and whether it is compiled in |
| `capabilities` | as in `info` (`[]` for a stub or a group) |
| `members` | the number of member images |
| `summary` | a short vehicle text |
| `vehicle`, `years`, `cylinders`, `ignition` | facts |

`strategy` takes `key` (required): a strategy key or a group id. An unknown one is refused with
"no strategy <key> in the session's ledgers". It returns `key`, `form`, `strategy`, `short_name`,
`name`, `source`, `builtin`, `capabilities`, `identity` (its label and source), `reference` (the
reference member, `null` for a group), `members` (each image with its catch code, path, size,
sha256, calibration id, fingerprint and labels; a group's have no calibration id or fingerprint),
`applications` (the vehicles: each with the member ids it covers, a summary and its facts:
`vehicle`, `years`, `market`, `engine_code`, `displacement`, `valves`, `aspiration`,
`transmission`, and `engine`, the id of an engine definition in `emulator/definitions/engines/`),
`features` (ECU facts: `processor`, `banks`, `checksum`, `box_code`, `cylinders`, `ignition`,
`fuel_metering`, `dcl`, `duce`, `pats`, and `injection` and `transmission_control` where
recorded), `catalogue` (the strategy's entry in `strategy-catalog.md`), `sources` (`[id,
citation]` pairs) and `conflicts` (as in `ledger`).

```json
{"cmd":"ledgers","dir":"../research/09-calibrations"}
{"ok":true,"cmd":"ledgers","ledgers":[{"key":"v3-2c550ab8f545f046","strategy":"GUFB","source":"./../research/09-calibrations/GUFB/ledger.toml","builtin":false},...],"groups":[{"group":"eecv-CCAQA","strategy":"CCAQA","source":"./../research/09-calibrations/CCAQA/group.toml"},...]}
{"cmd":"strategies"}
{"ok":true,"cmd":"strategies","strategies":[{"key":"v3-2c550ab8f545f046","form":"ledger","strategy":"GUFB","short_name":"A9L","family":"EEC-IV","source":"./../research/09-calibrations/GUFB/ledger.toml","builtin":false,"capabilities":["definition","cal","labels","key_cycle","self_test","dashboard","bench","engine","phase"],"members":10,"summary":"Mustang 5.0 Fox, MAF, manual","vehicle":{"v":"Ford Mustang 5.0 (Fox body), MAF, manual; X3Z is the 1993 Mustang Cobra","label":"FACT","src":"S-MS, S-MX, S-MC","note":null},"years":{"v":"88-93 [MX][MC] | 89-93 [CT][XA][RD] | 88-92 [T]","label":"CONFLICT","src":"S-MX, S-MC, S-CT, S-XA, S-RD, S-T","note":null},...},...]}
{"cmd":"strategy","key":"eecv-CCAQA"}
{"ok":true,"cmd":"strategy","key":"eecv-CCAQA","form":"group","strategy":"CCAQA","short_name":"CCAQA","name":null,...,"capabilities":[],"reference":null,"members":[{"id":"eecanalyzer-a4x2","catch":"A4X2","image":"public/eec-v/eecanalyzer/CCAQA/A4X2.BIN","size":114688,...,"calibration":null,...},...],"applications":[{"id":"all","members":["eecanalyzer-a4x2","eecanalyzer-vml0"],"summary":"'94-95 Mustang 3.8 / T-Bird 4.6",...}],...}
```

### dcl_attach, dcl_detach, dcl_handshake, dcl_send, dcl_command, dcl_baud, dcl_pids, dcl_faults, dcl_koeo, dcl_frames

The DCL link: the module's CART serial port with a tester on the other end of its wire
(`docs/plans/dcl.md`). Every command needs a DCL profile, which only the research ledgers give
(X1L, 19200 baud after Go CART; CBAZA, 9600), so load them first with `ledgers` or
`--ledgers ../research/09-calibrations`. Without one the refusal is the usual
"`dcl_attach needs a DCL profile, and this image's strategy is not CBAZA (CBAZA) or b35a6967
(X1L) (...)`". All of them except `dcl_frames` run the machine (through the plant, as `run`
does) and are logged, so a replay gives the same words.

When the protocol does not go as asked after the machine ran, the response is still `ok`, with
`outcome` saying what happened (`timeout`, `no_frames`, `module_restarted`, `paused`,
`baud_not_changed`, `unexpected_rate`, and for `dcl_koeo` `not_finished` and `unexpected_test`)
and `message` in words; `outcome` is `"ok"` and `message` `null` otherwise. A refusal before
anything runs (no profile, the link not attached, the wrong mode, a paused link, a bad field, a
self-test the strategy blocks) is an error, as for every command.

What each command does on the module is in the profile (`[dcl]`, `[dcl.commands]`,
`[dcl.error_bits]`, `[dcl.pids]`; `docs/plans/ledger-format.md` §4.19), read from the strategy's
code and runs (`research/06-diagnostics/dcl-research/resolved/`).

| Command | Fields | What it does |
|---|---|---|
| `dcl_attach` | | Fits the CART at the profile's page and plugs in the host, then powers the module on again (a `reset`: the strategy sets the CART up only at start-up). Before that it opens the profile's self-test line (X1L HSI3 high; CBAZA A/D channel 11 at 1023 counts, where the input's power-on value, 512, reads as a request) unless `set_hsi` or `set_ad` set that input. Response `sti`: `{"input", "level", "request", "label", "opened"}`. `reset` keeps the link, and the host starts again with the module |
| `dcl_detach` | | Removes the CART and the host. The machine runs on |
| `dcl_handshake` | | Echo Module ID at 2400 baud (three tries, one second each), then Go CART; the host follows the frames to their rate. Refused once the link is in CART mode |
| `dcl_send` | `bytes`, `listen_s` | UART mode: sends the bytes (1-64) at 2400 baud and listens `listen_s` seconds (default 1). Response `reply`: `[{"time_s", "byte"}]` |
| `dcl_send` | `words`, `rows`, `blocks` | CART mode: IW1 of frames 0-3 (four 12-bit values or `null` for silent), data rows from IW2 (frame f uses row f % rows), in `blocks` consecutive blocks (1-8, default 1). The host adds the parity nibble. Response `blocks` |
| `dcl_command` | `code`, `nibble`, `param` | CART mode: one command (`01 B0`, `FF 5F`, the token, the 12-bit parameter) in two blocks; it runs in the second. Refused when `code` is not in the strategy's command table, and for 0x81 (use `dcl_baud`). Response: `handler` (from the table); `command` (`meaning`, `args`, `reply`, `label` from the profile); `received_echo` and `executing_echo` (status frames 5 and 4 of the second block); `reply`, the second block's data slots decoded by the command's reply kind (`codes`, map `entries`, or data `values`); for code 25, `self_test` (the strategy's self-test flags after it, and `release`: `restart` when a self-test is running and the module will re-initialise once 25 stops, `held` when the self-test line still requests the test, so it keeps running, `not_started` when none started); both `blocks`. Command 80 pauses the link (CCR bit 6): outcome `paused`, with the ways back in `message`: a power-on, and the self-test line only while a request would start a self-test (held until KOER runs, with the engine running); after a self-test has ended, a power-on only |
| `dcl_baud` | `baud` | CART mode: command 81 to 2400, 4800, 9600 or 19200, confirmed by a status command at the new rate. Response `baud` (the CART's rate now), `requested`, the confirming echoes |
| `dcl_pids` | `pids` | CART mode: commands 41 and 21. `pids` is one row (`[1, 17, 9]`) or one row per frame (`[[1, 17], [6, 16]]`), at most the profile's row size; a PID past the strategy's PID table is refused. Response `values`: `[{"frame", "slot", "pid", "name", "name_label", "raw", "value", "unit", "scale_label", "bits", "entry"}]`: `raw` the 12-bit value, `value` it decoded with the profile's scale (and sign) in `unit`, `scale_label` that scale's label, `bits` the set bits of a bitmap PID by name, `entry` the PID table entry read from the ROM (`at`, `addr`, `width`, `shift`; `addr` `null` when the strategy sends 0) |
| `dcl_faults` | | CART mode: command 26 in four blocks. Response `codes`: `[{"hex", "number"}]` (`"15"`, 15; `number` is `null` if a digit is not 0-9) |
| `dcl_koeo` | `max_blocks`, `numberless` | CART mode: the self-test, command 25 in every block. The strategy's flags decide which test before anything is sent: KOEO with the engine stopped, KOER with it running; refused when the engine turns below the KOER speed (no test starts) or when the strategy blocks that test until a power-on (after a self-test ended or was aborted). It stops once two blocks carry the same codes (KOER: and the self-test is at its code-output step, with the list the one in RAM), at most `max_blocks` (1-2000; default 60 for KOEO, 1000 for KOER). `numberless` is what the host sends in a frame that comes with no frame number (the self-test's RAM test holds the CART interrupt off): `hold` (the default: the next frame's words) or `silent` (nothing: the module then restarts). Response `test` (`koeo` or `koer`), `codes` (in list order), `blocks`, `accepted` (a block echoed 25 as executing), `ram_list` (the self-test list in RAM, from the profile's `koeo_list` to its `koeo_end` or the first zero), `numberless`, `numberless_frames`, `release` (`restart`: once 25 stops the module re-initialises and blocks the test until a power-on; `held`: the self-test line still requests the test, so it keeps running), `self_test` (the flags after it) and `sti`. `outcome` is `not_finished` when the list did not come whole within `max_blocks` (its `message` says when the strategy blocked the test instead of starting it). Each call is a run of its own: the blocks between calls carry no command |
| `dcl_frames` | `last` | The last `last` blocks the host recorded (1-16, default 1). Not logged |

A block is `{"index", "frames", "status"}`. Each frame is `{"frame", "baud", "flr", "tcr", "slots"}`
(`frame` is the number IW0 carried, `null` when it carried none), and each slot `{"from", "word",
"wire", "parity"}` with `from` one of `ecu`, `host`, `silent` (a receive slot nobody drove),
`both` and `none`. `status` holds the status bytes of frames 4-B (`executing`, `received`,
`error_word`, `dmr_base`, `rom_200a`), `error_bits` (the set bits of the error word, named by the
profile), `exec_locked` (a RAM-execute lock bit set), `overrides_gated` (command-46 overrides off)
and `sources`, the RAM address each status byte comes from in the strategy's status table.

`info` gains `dcl`: `null` while detached, else `{"page", "mode", "ccr", "baud", "host_baud",
"blocks", "frames", "uart_bytes"}` (`mode` is `uart` or `cart`, `ccr` the CART's control register).

X1L, from `eec-bench --ledgers ../research/09-calibrations X1L.bin` (lists shortened):

```json
{"cmd":"dcl_attach"}
{"ok":true,"cmd":"dcl_attach","link":{"page":"0x0900","mode":"cart","ccr":0,"baud":2400,"host_baud":2400,"blocks":0,"frames":0,"uart_bytes":0},"sti":{"input":"HSI3","level":"high","request":false,"label":"FACT","opened":true},"time_s":0.0}
{"cmd":"dcl_handshake"}
{"ok":true,"cmd":"dcl_handshake","outcome":"ok","message":null,"echo":1,"baud":19200,"design_baud":19200,"link":{"page":"0x0900","mode":"cart","ccr":51,"baud":19200,"host_baud":19200,"blocks":0,"frames":2,"uart_bytes":1},"time_s":1.1842978}
{"cmd":"dcl_faults"}
{"ok":true,"cmd":"dcl_faults","outcome":"ok","message":null,"baud":19200,"codes":[{"hex":"15","number":15}],"time_s":1.7592972}
{"cmd":"dcl_koeo"}
{"ok":true,"cmd":"dcl_koeo","outcome":"ok","message":null,"baud":19200,"test":"koeo","codes":[{"hex":"22","number":22},{"hex":"26","number":26},...],"blocks":19,"accepted":true,"ram_list":[{"hex":"22","number":22},...],"numberless":"hold","numberless_frames":2,"release":"restart","self_test":{"test_flags":68,"koeo_running":true,"koer_running":false,"koeo_blocked":false,"koer_blocked":false,"test_index":6},"sti":{"input":"HSI3","level":"high","request":false,"label":"FACT"},"time_s":...}
{"cmd":"dcl_command","code":3,"nibble":1}
{"ok":true,"cmd":"dcl_command","outcome":"module_restarted","message":"the module restarted its link (the CART left CART mode)","handler":"0x446A","command":{"meaning":"status only (the handler is a bare ret)","args":"none","reply":"status","label":"FACT"},"received_echo":null,"executing_echo":null,"reply":null,"self_test":null,"blocks":[],"time_s":4.797085}
{"cmd":"dcl_handshake"}
{"ok":true,"cmd":"dcl_handshake","outcome":"ok","message":null,"echo":1,"baud":19200,...}
{"cmd":"dcl_koeo"}
{"ok":false,"cmd":"dcl_koeo","error":"dcl_koeo: command 25 starts no self-test: test flags 0x002A = 0x10, bit 4 set (KOEO blocked until a power-on; the strategy sets it when a self-test ends or is aborted); send reset"}
{"cmd":"dcl_pids","pids":[1,16]}
{"ok":true,"cmd":"dcl_pids","outcome":"ok","message":null,"values":[{"frame":0,"slot":2,"pid":1,"name":"engine speed (N)","name_label":"FACT","raw":0,"value":0.0,"unit":"rpm","scale_label":"FACT","bits":null,"entry":{"at":"0x459A","addr":"0x00A8","width":"word","shift":4}},{"frame":0,"slot":3,"pid":16,"name":"engine coolant temperature (ECT)","name_label":"FACT","raw":46,"value":92.0,"unit":"degF",...},...]}
```

Frames lost their number twice during that KOEO (the self-test's RAM test at 19200), and the hold
host kept command 25 latched. Once the list is out and 25 stops, X1L re-initialises its link
(`22e3-22f7`, `390c`), so the next command finds the CART in UART mode, a new `dcl_handshake`
brings the link back, and KOEO stays blocked until `reset`. With `"numberless":"silent"` the
module restarts during the KOEO instead (`outcome` `module_restarted`).

## Command log and replay

An experiment is its command log. Save the `log` response, or its `commands` one per line, to a
file, and replay it into a fresh session:

```bash
echo '{"cmd":"log"}' >> experiment.jsonl     # at the end of a script
./target/release/eec-bench --script experiment.jsonl | tail -1 > experiment.log.jsonl
./target/release/eec-bench --replay experiment.log.jsonl
```

- Each line of a replay file is a request, or a whole `log` response, whose `commands` are run in
  order.
- `load` checks `image_hash`. If the file at the path is not the image the log was made with, the
  load fails.
- Relative paths resolve against the replay file's directory. A ROM given on the command line
  is logged with its absolute path, so its log replays from anywhere.
- The replay stops at the first request that fails (exit status 3). Every logged command
  succeeded when it was recorded, so a failure means the replay has gone a different way.
- The replay gives the same RAM, registers, ROM and outputs as the original session, and the
  same responses (`bench/tests/bench_a9l.rs`, `a_replayed_log_gives_the_same_machine`, which
  also shows that a log with a different `poke_cal` gives different RAM). This is the phase 1
  proof in `docs/plans/definition-workbench.md`.
- The hash is a 64-bit FNV-1a of the file. It catches a different or changed file; it is not a
  security check.

## Recipes

### KOEO self-test on the bench (A9L)

```json
{"cmd":"plant","plant":"bench"}
{"cmd":"run","seconds":3}
{"cmd":"routine","builtin":"koeo"}
{"cmd":"codes"}
```

The routine key-cycles, grounds STI, waits 57 s, checks for codes 11 10 11, and opens STI again.

### Does a table cell move an output? (a probe)

```json
{"cmd":"plant","plant":"engine"}
{"cmd":"engine","hold":true,"temperature":88,"rpm":2000,"throttle":15}
{"cmd":"run","seconds":1}
{"cmd":"engine","mode":"crank"}
{"cmd":"run","seconds":9}
{"cmd":"snapshot","name":"base"}
{"cmd":"run","seconds":0.5}
{"cmd":"a9l_readings","id":"stock"}
{"cmd":"snapshot","name":"stock"}
{"cmd":"restore","name":"base"}
{"cmd":"lookups"}
{"cmd":"read","addr":"0x95DE","len":1}
{"cmd":"read","addr":"0x95E8","len":1}
{"cmd":"poke_cal","addr":"0x95DE","bytes":[156]}
{"cmd":"poke_cal","addr":"0x95E8","bytes":[148]}
{"cmd":"run","seconds":0.5}
{"cmd":"a9l_readings","id":"edited"}
{"cmd":"diff","a":"stock"}
```

The steps:

1. The engine is held at 2000 RPM with 15 % throttle. The stock readings show
   `"spark_adv":36.25` and `"lugtmr":32`, which means the load-management spark table at 0x95C4 is
   in full use.
2. `lookups` shows that table read at row 2.52, column 6.0. The cells with weight are therefore
   row 2 and row 3 of column 6: 0x95C4 + 2×10 + 6 = 0x95DE and 0x95E8, holding 152 and 144.
3. Add 4 to each cell. The edited readings then show `"spark_adv":37.25`, one degree more, which
   matches the research's "° = cell / 4" for this table.
4. `diff` lists the 11 RAM bytes that moved, among them Saftot (0x029A) going from 145 to 149.

Both branches start from the same snapshot and run the same time, so any difference comes from
the edit. Restoring `base` also restores its edit list, which is empty, so the stock branch never
sees the edit. The two `time_s` values can differ by a few machine states, because a run stops at
the first instruction boundary past its end.

The edit has to hit a table that is in use. The same edit to the base part-throttle table
(0x9574) changes nothing here, because `lugtmr` 32 gives that table no weight.

### A strategy with no definition

On an image where `a9l_features` is false, drive the pins directly. Set the A/D channels you care
about, give it a crank signal (with the right pulses per revolution for the engine), run, and see
which tables and functions it reads and what it drives:

```json
{"cmd":"set_pip_rpm","rpm":1500,"pips_per_rev":4}
{"cmd":"run","seconds":5}
{"cmd":"inputs"}
{"cmd":"lookups"}
{"cmd":"outputs","last":200}
{"cmd":"table_cells","addr":"0x....","rows":8,"cols":10}
```

## Limits

| | |
|---|---|
| one `run` | 3600 emulated seconds, or 2,000,000,000 instructions |
| `read`, `write_ram`, `poke_cal` | 4096 bytes |
| `disassemble` | 1000 instructions |
| `table_cells` | 64 × 64 |
| snapshots | 64 |
| routine | 3600 emulated seconds (default 1200); 100,000 steps after `repeat` |
| square waves | 10,000 Hz; 50 % duty; phase not settable |
| output history | the last 16,384 LSO changes and 16,384 HSO commands |
| command log | 100,000 commands |
