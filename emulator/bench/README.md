# eec-bench: drive the EEC-IV emulator with JSON lines

`eec-bench` runs a Ford EEC-IV engine computer (Intel 8061) in emulation and lets a script or an
AI agent drive it. You send one JSON request per line and get one JSON response per line. You can:

- load a ROM image and run it on emulated time;
- set its inputs (A/D channels, HSI pins, a crank signal), or plug in a simulated engine;
- read and write its RAM;
- edit its calibration;
- snapshot and restore the whole machine, and compare RAM between snapshots;
- list the calibration tables the strategy is reading;
- disassemble its code;
- run scripted drives (routines).

It is a thin front end. Every command is defined once, in the emulator core
(`emulator/src/session.rs`), and this crate only maps JSON to those commands and back. The planned
MCP server and the UI use the same command layer
(`emulator/docs/plans/definition-workbench.md`).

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
```

- **The ROM argument is optional.** With it, the image is loaded first and the load response is
  the first output line. Without it, send a `load` request first.
- **Exit status:**
  - 0: every request succeeded.
  - 3: at least one response had `"ok":false`.
  - 1: the ROM or the script cannot be read, or the ROM does not load.
  - 2: bad command-line arguments.
- **Speed:** a release build runs A9L at roughly 20 times real time, so `{"cmd":"run","seconds":60}`
  takes about 3 s. A debug build of `eec-bench` is also fast, because the workspace builds the
  emulator core at opt-level 3 even in debug.

## Protocol

- **Input:** one JSON object per line. Blank lines, and lines starting with `#` or `//`, are
  skipped and get no response. A script file can therefore carry comments.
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
- **Unknown fields are errors.** A misspelt argument is never silently ignored.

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
log: rerun the log to reproduce it.

## Concepts

- **Session.** One process is one session: one loaded image and one machine. `load` starts
  again from scratch.
- **Emulated time.** `time_s` is seconds of 8061 time since the machine was built (by `load` or
  `reset`). The CPU runs at 5,000,000 machine states per second. Instruction timing is
  approximate (see `emulator/README.md`, Known gaps).
- **The image and edits.** The loaded file is never modified. `poke_cal` changes ROM bytes in the
  emulator and records each change (old and new bytes) so it can be listed and undone. A `reset`
  rebuilds the machine from the file and re-applies the edits.
- **Inputs.** `set_ad`, `set_hsi` and `set_pip_rpm` set what the module's pins see. They survive
  `reset` and `key_cycle`.
- **The plant** is what the module is plugged into:
  - `none`: nothing reacts. The inputs are exactly what you set.
  - `bench`: the A9L test bench. Sensors are in range, BP pulses, and the OCC and fuel-pump
    monitor follow the module's outputs. This is enough for the key-on, engine-off self-test
    (KOEO).
  - `engine`: a simulated 5.0 litre V8 in a car. It produces the crank signal (PIP), ignition
    feedback and every sensor, and it answers the module's spark, fuel and idle air. It is
    controlled with the `engine` command.

  A plant drives some A/D channels and HSI pins itself. The `plant` response lists them (bit n =
  channel or pin n). Your values for those are kept and used again once the plant changes.
- **Snapshots** hold everything: the CPU, RAM, ROM, peripherals, plant, inputs, lookup record and
  edit record. `restore` puts all of it back, including the edit list as it was at the
  snapshot. Running from a restored snapshot repeats exactly what happened the first time.
- **Lookups.** The emulator finds the strategy's table and function lookup routines by their
  instruction pattern and records every lookup. This needs no definition. `lookups` lists them
  with the live position in each table.
- **A9L-only features.** `key_cycle`, `a9l_readings`, `codes` and the `bench` and `engine` plants
  apply only when the image is A9L (1989-93 Mustang 5.0) or its GUFB family. `info` shows this as
  `"a9l_features": true`. The test is the built-in A9L definition's code fingerprint. It is FACT
  for A9L itself; for the other GUFB-family images it matches (GUF1, GUFA) it is INFERENCE, because
  their RAM layout has not been checked. On any other image these commands return an error that
  says so. Use `set_ad`, `set_hsi`, `set_pip_rpm` and `run` there instead.

## Commands

Every example below is a real exchange with A9L. Long lists are shortened with `...` and long
decimals are rounded. The `codes` example comes after the KOEO recipe (see Recipes).

### load

Load an image: 32 KB, 56 KB or 64 KB. A 56 KB file with a short trailer is mapped using its first
56 KB. `load` clears the plant, inputs, edits and snapshots. Relative paths resolve against the
script's directory with `--script`, otherwise against the working directory. The response is the
same as `info`.

| Field | |
|---|---|
| `path` | file to load |

```json
{"cmd":"load","path":"A9L.bin"}
{"ok":true,"cmd":"load","name":"A9L.bin","size":32768,"rom_start":"0x2000","rom_end":"0xFFFF","image_first":"0x2000","image_last":"0x9FFF","hooks":{"table":"0x36EA","byte_function":"0x35B7","word_function":"0x360C"},"definition":"A9L (GUFB family)","a9l_features":true,"identity":null,"plant":"none","time_s":0.0,"states":0,"instructions":0,"pc":"0x2000","edits":0,"snapshots":[]}
```

### info

Reports the image and the machine. It takes no fields.

| Response field | Meaning |
|---|---|
| `size` | file size in bytes |
| `rom_start`, `rom_end` | the ROM window (writes there by the strategy are ignored) |
| `image_first`, `image_last` | the addresses the file's bytes occupy; `poke_cal` works only here |
| `hooks` | where the 2-D table lookup routine and the byte and word function searches were found (`null`: not found in this image) |
| `definition` | the built-in definition that applies, or `null` |
| `a9l_features` | the A9L-only commands apply |
| `identity` | strategy identity: **always `null` for now**. A code hash is being built separately and will appear here. |
| `plant` | `none`, `bench` or `engine` |
| `time_s`, `states`, `instructions`, `pc` | emulated time, machine states, instructions run since the machine was built, program counter |
| `edits` | number of calibration edits |
| `snapshots` | snapshot names |

```json
{"cmd":"info"}
```

### reset

Power-on reset. The machine is rebuilt from the image with the edits re-applied, and RAM (and
Keep-Alive Memory) is lost. The inputs and the plant stay, but a running engine stops.

```json
{"cmd":"reset"}
{"ok":true,"cmd":"reset","time_s":0.0,"edits_applied":0}
```

### key_cycle

Turns the key off and on again. RAM is lost, but Keep-Alive Memory survives (A9L: 0x0700-0x07FF,
from its listing header). Emulated time carries on and a running engine stops. A9L only: other
strategies' Keep-Alive Memory ranges are not known yet. The self-test usually needs a key cycle
first, so that the strategy finds a valid Keep-Alive Memory signature.

```json
{"cmd":"key_cycle"}
{"ok":true,"cmd":"key_cycle","time_s":10.0001162}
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

Runs a square wave on HSI0 (PIP) as a bare crank signal at the given engine speed: 4 pulses per
revolution, as on a V8. 0 turns it off. This works on any strategy. With the engine plant, PIP
comes from the engine instead and this is an error.

| Field | |
|---|---|
| `rpm` | 0-20000 |

```json
{"cmd":"set_pip_rpm","rpm":800}
{"ok":true,"cmd":"set_pip_rpm","rpm":800.0,"half_period_states":46875}
```

### plant

Chooses what the module is plugged into: `"none"`, `"bench"` or `"engine"`. `bench` and `engine`
are A9L only. Choosing `bench` also sets the in-range sensor values the self-test needs (TP 0x0B0,
NDS 0x2C0, EVP 0x060). Leaving the engine stops it.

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
| `rpm` | the target RPM with `hold` |
| `throttle` | percent, 0-100 |
| `brake` | percent, 0-100 |
| `gear` | 0 (neutral) to 5; the simulated driver works the clutch |
| `mph` | roller speed with `hold` |
| `ambient` | ambient air, °C |
| `temperature` | sets coolant and intake air, °C (a cold start, or a hot restart) |
| `warmup_rate` | multiplies the thermal model's time (for example 10 warms up ten times faster) |

| Response field | Meaning |
|---|---|
| `mode`, `hold`, `target_rpm`, `throttle`, `brake`, `gear`, `ambient`, `warmup_rate` | the controls |
| `rpm`, `mph` | engine and road speed |
| `ect_c`, `act_c` | coolant and intake air temperature, °C |
| `airflow_kgh` | air through the MAF meter |
| `lambda` | air-fuel ratio relative to stoichiometric, per bank (above 1 is lean; 0 when not measured) |
| `torque_nm`, `vbat` | net torque, battery voltage |
| `stalled` | the engine stalled |
| `spark_adv` | the spark advance the simulator measured on the module's output, ° BTDC (`null` until timed) |
| `isc_duty` | idle-air valve duty, percent |

A hot start on the dyno at 1500 RPM:

```json
{"cmd":"engine","hold":true,"temperature":85,"rpm":1500}
{"cmd":"run","seconds":1}
{"cmd":"engine","mode":"crank"}
{"ok":true,"cmd":"engine","mode":"crank","hold":true,"target_rpm":1500.0,"throttle":0.0,"brake":0.0,"gear":0,"ambient":20.0,"warmup_rate":1.0,"rpm":0.0,"mph":0.0,"ect_c":84.98,"act_c":84.30,"airflow_kgh":0.0,"lambda":[0.0,0.0],"torque_nm":0.0,"vbat":12.4,"stalled":false,"spark_adv":null,"isc_duty":0.0002}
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

### snapshot, restore, snapshots

`snapshot` saves the whole session state under a name. If the name exists it is replaced. You can
keep up to 64 snapshots. `restore` returns to a snapshot, and you can restore the same one many
times. `snapshots` lists them.

| Field | |
|---|---|
| `name` | 1-64 characters |

```json
{"cmd":"snapshot","name":"warm"}
{"ok":true,"cmd":"snapshot","name":"warm","time_s":7.0000038}
{"cmd":"restore","name":"warm"}
{"ok":true,"cmd":"restore","name":"warm","time_s":7.0000038,"edits":0}
{"cmd":"snapshots"}
{"ok":true,"cmd":"snapshots","snapshots":[{"name":"warm","time_s":7.0000038,"plant":"engine","edits":0}]}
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
cycle. It needs no definition. `name` is filled in where the built-in definition names the
address.

| Response field | Meaning |
|---|---|
| `tables` | `[{"addr","name","cols","rows_seen","row","col","count","last_s"}]`: the column count the strategy passed, the rows it has read so far, the latest fractional row and column position, the number of lookups, and the emulated time of the latest one |
| `functions` | `[{"addr","name","word","input","x_signed","y_signed","count","last_s"}]`: byte or word function, the latest raw input, and the signs the caller asked for |

```json
{"cmd":"lookups"}
{"ok":true,"cmd":"lookups","tables":[{"addr":"0x9160","name":"Injector timing (end of injection)","cols":10,"rows_seen":5,"row":0.0625,"col":5.5625,"count":166,"last_s":5.98},...],"functions":[{"addr":"0x8C18","name":null,"word":false,"input":93,"x_signed":true,"y_signed":false,"count":166,"last_s":5.98},...]}
```

The function list can contain entries a few bytes after a real function start that were seen
only once or twice (for example 0x8CBA next to 0x8CB2). These are UNKNOWN: they are probably
searches that an interrupt split. Judge a function by its `count`.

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

### a9l_readings

The A9L strategy's own view of the engine, read from its RAM (A9L only). The addresses and
scalings are from the research corpus, `research/05-hardware-io/engine-sim-a9l.md`.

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

Trouble-code blocks decoded from the self-test output line (STO, LSO bit 5) since the last load,
reset or key cycle (A9L only). Each block is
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
`"status":"aborted"`. Steps that only use the module (`key cycle`, `sti ground`, `wait`,
`expect codes`) also run on the bench.

| Field | |
|---|---|
| `text` | the routine itself, with lines separated by `\n` |
| `builtin` | a built-in routine by name: `cold-start`, `city-drive`, `highway`, `wot-pull`, `koeo`, `koer`, `dyno-sweep`, `hot-restart`, `stall` |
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
about, give it a crank signal, run, and see which tables and functions it reads:

```json
{"cmd":"set_pip_rpm","rpm":1500}
{"cmd":"run","seconds":5}
{"cmd":"lookups"}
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
| routine | 3600 emulated seconds (default 1200) |
