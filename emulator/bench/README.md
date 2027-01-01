# eec-bench: drive the EEC-IV emulator with JSON lines

`eec-bench` runs a Ford EEC-IV engine computer (Intel 8061, and EEC-V's 8065) in emulation and
lets a script or an AI agent drive it. **Researching a strategy?** Start with
[`../docs/agent-tools.md`](../docs/agent-tools.md): which command answers which question and in
what order (program database, debugger, hex workspace, census and probes, ledger drafts). This
file is the field-by-field reference. You send one JSON request per line and get one JSON response per line. You can:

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
ROM=../research/09-calibrations/GUFB/roms/A9L.bin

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
- **Inputs.** `set_ad`, `set_ext`, `set_hsi`, `set_pip_rpm`, `set_hsi_wave` and `set_hsi_pulse` set what the module's pins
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
    asks for one through the profile's ignition selector (the selector byte at least the profile's
    `edis_from`; A9L: Hphidres 0x9449 non-zero; with no selector, the profile's output; PIPsC 0x9E61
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
  `emulator/docs/plans/ledger-format.md`). No ledger is built into the program: the session reads
  a folder of them. Without `--ledgers DIR`, `eec-bench` reads the folder `EEC_LEDGERS_DIR` names
  (an empty value: none), else the repository's `research/09-calibrations`, found above the
  current directory or the executable; files that do not load are reported on stderr and skipped.
  That folder is logged as a `ledgers` request (no response line), so a replay reads it too.
  `--no-ledgers` reads none (logged as a `ledgers` request with `dir` null, so a replay has none
  too), and `ledgers` (or `--ledgers DIR`) names another folder. A ledger applies only to an image whose strategy id
  is the ledger's key. An image whose code is close to a ledger's strategy (a patched copy) is
  reported as related, with how many instructions differ, and nothing of the ledger applies to it.
  `research/09-calibrations` holds a ledger for every public EEC-IV strategy: GUFB's, and stub
  ledgers for the others, which name the strategy and describe its vehicles and ECU features but
  declare no capability, so they enable nothing (X1L's and CBAZA's add a `[dcl]` profile and
  declare only `dcl`). Since EEC-V V3c it also holds a stub ledger for every EEC-V strategy key
  (the groups became ledgers keyed by the 8065 walk; CDAN4 and CCAQA, whose members give
  several keys, have one ledger per key in `<GROUP>-<key8>` folders), each with its `code.sig`
  and its old group id as an alias. `strategies` and `strategy` list and describe them all.
- **Capabilities.** A ledger's profile lists what it lets the emulator do: `key_cycle` (the
  Keep-Alive Memory range), `self_test` (the STO and STI lines: `codes`), `dashboard` (the
  module's RAM readings: `readings`), `bench` and `engine` (the plants), and `definition`,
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

Load an image: 32 KB, 56 KB or 64 KB, or an 8065 (EEC-V) image of 112, 216, 224 or 256 KB. A 56
KB file with a short trailer is mapped using its first 56 KB. A multi-bank image's banks are told
apart by content; `bank_map` gives them instead, and 216 KB and 224 KB dumps (56 KB slots, one of
them 48 KB in a 216 KB dump: `short_bank`) need it. `load` clears the plant, inputs, edits, snapshots and the command log. Relative paths
resolve against the script's directory with `--script` (or the log's directory with
`--replay`), otherwise against the working directory. The response is the same as `info`.

Debugger breakpoints and watchpoints survive a new load. When comparing unrelated
images in one script, send `{"cmd":"unbreak"}` and `{"cmd":"unwatch"}` after
each load before setting the new points. Otherwise a stop can refer to an address
selected for the previous image.

The image's ledger is looked for beside its file first (`docs/plans/ledger-format.md` §5.1):
`<stem>.ledger.toml` or `<stem>.group.toml`, else `ledger.toml` or `group.toml` in its folder,
else in the folder above when the image is in a `roms` folder (a strategy folder of the
repository). A file there that matches the image (its strategy key, or for an EEC-V group file
its sha256 or the group's shared code banks) gives the ledger, even with no ledgers loaded; an
extends file is merged with its parent from the session's ledgers. Otherwise the session's
ledger of the image's key (or EEC-V group) is used. `info.ledger_source` and
`info.ledger_state` say which.

| Field | |
|---|---|
| `path` | file to load |
| `image_hash` | optional: the hash the command log records (`"fnv1a64:..."`). If the file's hash differs, the load is refused. |
| `bank_map` | optional: the CPU bank of each file slot, in file order (`[0,1,8,9]`) |
| `short_bank` | optional, with `bank_map`: a 216 KB dump's bank whose slot holds 0x2000-0xDFFF only |
| `states_per_second` | optional integer 1000000 to 10000000: host machine clock for this load, in states/s, not crystal Hz. Overrides a ledger rate without editing it. |

Set the rate when loading, before any timed stimulus. A reset keeps the rate;
another load without the field uses that image's ledger or the default. An
explicit rate is retained in the replay log together with the image hash
and layout. No clock is inferred from a filename, bank order or code signature.
For the evidence behind example 8065 rates, see the
[per-image timing checks](../../research/09-calibrations/8065-image-checks.md#timer-consumers-and-nominal-rates).

```json
{"cmd":"load","path":"A9L.bin"}
{"ok":true,"cmd":"load","name":"A9L.bin","size":32768,"rom_start":"0x2000","rom_end":"0xFFFF","image_first":"0x2000","image_last":"0x9FFF","hooks":{"table":"0x36EA","byte_function":"0x35B7","word_function":"0x360C"},"definition":"A9L (GUFB family)","definition_match":{"kind":"verified","definition":"A9L (GUFB family)","text":"verified: A9L (GUFB family)"},"a9l_features":true,"ledger":"v3-2c550ab8f545f046","ledger_source":"/.../research/09-calibrations/GUFB/ledger.toml","ledger_state":"library","capabilities":["definition","cal","labels","key_cycle","self_test","dashboard","bench","engine","phase"],"identity":{"strategy":"v3-2c550ab8f545f046","calibration":"74a5214be4686901","fingerprint":"ck@786a-resete15f86ff41b9fc5a","verdict":"ok"},"plant":"none","time_s":0.0,"states":0,"instructions":0,"pc":"0x2000","edits":0,"snapshots":[]}
```

### info

Reports the image and the machine. It takes no fields.

| Response field | Meaning |
|---|---|
| `name` | the file name (the last part of the path) |
| `size` | file size in bytes |
| `bank_map` | CPU bank of each file slot in order, empty for an 8061 |
| `short_bank` | CPU bank of the 48 KiB slot in a 216 KiB dump, otherwise `null` |
| `states_per_second` | active machine state rate used for elapsed time, not an oscillator measurement or a rate inferred from the ROM |
| `clock_source` | which setting supplied the initial rate: `load`, `ledger` or `default`, in order of precedence |
| `rom_start`, `rom_end` | the ROM window (writes there by the strategy are ignored) |
| `image_first`, `image_last` | the addresses the file's bytes occupy; `poke_cal` works only here |
| `hooks` | where the 2-D table lookup routine and the byte and word function searches were found (`null`: not found in this image) |
| `definition` | the definition of the ledger verified for the image's strategy, or `null` |
| `definition_match` | how the built-in definitions match: `{"kind":"verified","definition","text"}`; `{"kind":"related","definition","nearest","nearest_strategy","changed","changed_constant","added","missing","similarity","text"}` when the code is close to a verified strategy but the definition is not applied (`changed`: instructions at the same address with other bytes, `changed_constant` of them only in a constant; `added`, `missing`: instructions only this image or only the verified one reaches); or `{"kind":"none","text"}` |
| `a9l_features` | the verified ledger has the key-cycle, self-test, dashboard, bench and engine profiles |
| `ledger` | the key of the ledger verified for the image's strategy, or `null` |
| `capabilities` | that ledger's capabilities (`[]` with none) |
| `ledger_source` | the file that decided where the ledger came from: the ledger file beside the image (also one that does not match it), or the session's ledger's source; `null` when none was found |
| `ledger_state` | `beside` (read beside the image), `library` (the session's ledger of the image's key or EEC-V group), `mismatch` (the file beside the image does not match it, or does not load; when it is the image's own file nothing else is used, otherwise the session's ledgers are), `orphan` (an extends file beside the image whose parent the session lacks: no profile) or `none` |
| `identity` | `{"strategy","calibration","fingerprint","verdict"}`, computed once at load: the strategy key (`v<scheme>-` and the 16-hex-digit hash of the code), the calibration id (hash of the rest), the walk-free fingerprint (checksum table address and reset path hash) and the verdict (`ok`, or `unknown: ` and why the image does not look like an 8061 program) |
| `dcl` | the DCL link: `null` while detached, else `{"page","mode","ccr","baud","host_baud","blocks","frames","uart_bytes"}` (see the DCL commands) |

A patched A9L (A9L2) is reported as related and gets none of the GUFB ledger's profile:

```json
{"cmd":"load","path":"A9L2_220405.bin"}
{"ok":true,"cmd":"load","name":"A9L2_220405.bin",...,"definition":null,"definition_match":{"kind":"related","definition":"A9L (GUFB family)","nearest":"GUFB","nearest_strategy":"v3-2c550ab8f545f046","changed":49,"changed_constant":12,"added":134,"missing":12,"similarity":0.9775294695481336,"text":"nearest verified: GUFB (v3-2c550ab8f545f046), 49 instructions changed (12 only in a constant), 134 added, 12 missing; similarity 0.978"},"a9l_features":false,"identity":{"strategy":"v3-e449c592a23508e6","calibration":"6581d8814221d27f","fingerprint":"ck@786a-resete15f86ff41b9fc5a","verdict":"ok"},...}
{"cmd":"plant","plant":"engine"}
{"ok":false,"cmd":"plant","error":"plant engine needs an engine profile, and this image's strategy is not GUFB (A9L) (nearest verified: GUFB (v3-2c550ab8f545f046), 49 instructions changed (12 only in a constant), 134 added, 12 missing; similarity 0.978); use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead"}
```

`plant_files` runs the engine plant on an engine and a vehicle file you name (their ids under
`definitions/engines/` and `definitions/vehicles/`) in place of the ledger's links; a field left out
is the link. A running engine plant is rebuilt on them (the engine stops, as in a swap). An engine
with another cylinder count than the strategy's own is refused, and a load drops the choice:

```
{"cmd":"plant_files","engine":"ford-cosworth-bob-2.9-24v","vehicle":"ford-scorpio-24v-mt75-1995"}
{"ok":true,"cmd":"plant_files","engine":"ford-cosworth-bob-2.9-24v","vehicle":"ford-scorpio-24v-mt75-1995","chosen":true,"engines":[...],"vehicles":[...]}
{"cmd":"plant_files"}
```
| `plant` | `none`, `bench` or `engine` |
| `time_s`, `states`, `instructions`, `pc` | emulated time, machine states, instructions run since the machine was built, program counter |
| `fetch_pc` | address of the next instruction, including the 8065 fetch bank as in `run.pc`. The existing `info.pc` remains the unqualified offset. |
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

### kam_read, kam_restore

`kam_read` gives the bytes a power loss keeps, in address order as hex: the key-cycle profile's
Keep-Alive Memory range and, on an 8065, its on-chip register file 0x0024-0x03FF (held by KAVDD).
They are what the module finds again at its next power-up while the battery stays connected.
`kam_restore` puts such bytes back (exactly `count` of them, for the same strategy) and then turns
the key off and on as `key_cycle` does, so the module starts on them: a car whose battery stayed
connected since they were read. The desktop app saves them when it quits and restores them when it
opens the same image again (strategy and calibration). Both need a key-cycle profile;
`kam_restore` is refused with `Ignition off` while the key is off or at acc.

```json
{"cmd":"kam_read"}
{"ok":true,"cmd":"kam_read","count":2218,"ranges":["0x0024..0x03FF","0x0715..0x071D","0x0737..0x073F","0x0744..0x0BFF"],"bytes":"00 ..."}
{"cmd":"kam_restore","bytes":"..."}
{"ok":true,"cmd":"kam_restore","count":2218,"time_s":0.0}
```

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
| `open_reason`, `open_operands` | the first closed-loop test that fails, in the strategy's own order, and its compared values; `other` for an item the ledger gives that reason, or for the open-loop flag set while every test passes |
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
| `time_s`, `pc` | emulated time and program counter afterwards (on an 8065, in the fetch bank: `8:0x2239`) |
| `stopped` | `"unpowered"` when a run bounded by instructions lost power (see `key`) |
| `stop`, `logged` | why the debugger stopped the run, and the debug log lines it wrote (see "Debugging") |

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

### set_ext

Drive one channel of the **8065 external converter** with a raw word. This
is separate from the on-chip A/D, even when the channel numbers match.
The converter starts at zero on an unprofiled board. No ledger is needed.

```json
{"cmd":"set_ext","channel":5,"counts":13345}
{"ok":true,"cmd":"set_ext","channel":5,"counts":13345,"applied":true,"seen":13345}
```

- `channel` is 0 through 31. `counts` is 0 through 65535. There is no
  implicit shift or voltage conversion. The 8061 rejects this command.
- `applied` is false if the engine owns the channel. The request is kept
  until the plant releases it. `seen` is the converter input after any
  wire fault, not the last value read by the CPU.
- The module must still select that channel and wait for expander
  refresh. The default loopback model delivers the word through LSI C:B;
  a fixed or echo model does not. This command never changes the LSI model.
- A reset preserves the request. A snapshot includes it, and a new load
  clears it. Use `inputs` for readback and a watch to verify the actual
  consumer. The command also works as a `probe` change.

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
| `half_period_states` | half a period in machine states (see `info.states_per_second`) |

```json
{"cmd":"set_pip_rpm","rpm":800}
{"ok":true,"cmd":"set_pip_rpm","rpm":800.0,"pips_per_rev":4,"hz":53.333,"half_period_states":46875}
```

### set_hsi_wave

Runs a square wave on any HSI pin, for sensors that pulse (vehicle speed, a second crank or cam
signal). 0 turns it off. A pin the plant drives is refused. `set_pip_rpm` is the same thing on
pin 0, given as RPM. Each edge toggles the pin, starting from its level when the wave starts,
and the first edge comes half a period later. For a different duty cycle use
`set_hsi_pulse`. Neither generator phase-locks a signal to a changing engine speed.

| Field | |
|---|---|
| `pin` | 0-7 |
| `hz` | 0-10000 |

```json
{"cmd":"set_hsi_wave","pin":5,"hz":20}
{"ok":true,"cmd":"set_hsi_wave","pin":5,"hz":20.0,"half_period_states":125000}
```

### set_hsi_pulse

Set a periodic signal on an HSI pin (0 to 7) the plant does not drive. Both
`high_states` and `low_states` are positive integers up to 4294967295.
The frequency is the active machine rate divided by their sum, at most 10000 Hz.
With the pin initially high the first edge is falling after `high_states`.
An initially low pin also toggles first after `high_states`; subsequent intervals
follow the new level. No initial level is forced. Changing the durations starts
a new train; reapplying identical timings leaves the next edge alone.

```json
{"cmd":"set_hsi_pulse","pin":4,"high_states":75000,"low_states":25000}
{"ok":true,"cmd":"set_hsi_pulse","pin":4,"hz":50.0,"high_states":75000,"low_states":25000}
```

The example assumes 5000000 states/s. Reset reapplies the widths. Use
`set_hsi_wave` on the same pin to replace the train with a square wave or
stop it (`hz: 0`). A new PIP command replaces any pulse train on HSI0.

### inputs

Reads the inputs back: what you set, and what the module sees now. It takes no fields.

| Response field | Meaning |
|---|---|
| `plant` | the plant |
| `ad` | the 16 A/D inputs as the module sees them (the plant's values on channels it drives) |
| `ad_set` | the 16 values you set |
| `converter` | On 8065, `requested` (32 words, null if unset), `seen` (32 fault-adjusted words) and `owned` (engine channel mask). Null on 8061. |
| `owned_ad`, `owned_hsi` | channels and pins the plant drives, including HSI reservations for charge feedback (bit n = n) |
| `hsi_pins`, `hsi_set` | the HSI pin levels now, and the levels you set |
| `hsi_activity` | one entry per pin with at least one applied transition: `pin`, total transition count `total` for this peripheral, and `recent`, the last four or fewer changes in chronological order, each with `states` and boolean `high` |
| `pip_rpm`, `pips_per_rev` | the PIP wave you set, as RPM; `pip_rpm` is null when shaft angle has taken over HSI0 |
| `waves` | Each fixed-rate generator reports `pin`, `hz`, `source` (input, plant or seed) and either `half_period_states` for equal widths or `high_states` and `low_states` for unequal widths. |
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

### charge_plant and charge

Attach a four-stroke cylinder-air model to an 8065 session. This is separate
from `plant`: it requires no ledger, drives no pins by default and does not replace
the ledger engine's induction, torque or starter. It uses the selected charge
published by the running ROM. It never estimates mass from displacement, VE,
a fixed reference or the upstream meter.

Send `{"cmd":"charge_plant","profile":"..."}` with the actual TOML text
(16 KiB maximum). With no profile the command detaches. The logged command
includes the text, not a path. A snapshot retains the model and sample; reset
clears its history; a new image detaches it. Use `{"cmd":"charge"}` to read
without advancing time. A null fill means no accepted current publication.
The last accepted sample is timestamped in machine states, not extrapolated.

The [AOL3 example](../../research/09-calibrations/CRAJ0/charge.md#aol3-cylinder-air-profile)
uses the full R1 export and its own 7,000,000 states/s clock. The profile
observes the foreground charge, not the delayed background copy.

For a local [ODAL1FA profile](../../research/09-calibrations/ODAL1FA/charge.toml),
from `emulator/` with `ROM` set to the matching compact image:

```sh
{
  jq -nc --arg rom "$ROM" '{cmd:"load",path:$rom,bank_map:[0,1,9,8],short_bank:1,states_per_second:9000000}'
  jq -nc --rawfile profile ../research/09-calibrations/ODAL1FA/charge.toml '{cmd:"charge_plant",profile:$profile}'
  echo '{"cmd":"charge"}'
} | target/release/eec-bench --no-ledgers
```

This intentionally ends before the first sample. For a diagnostic experiment
continue the same session with [V6](../../research/09-calibrations/8065-charge-scale.md#what-the-strategy-actually-selected)
and request `charge` after each completed store, not at its breakpoint.

- Profiles specify the session's strategy and calibration identities, clock,
  cylinder-count byte, writer and following PC, selected word, speed word and
  scale, counts per pound and normalization divisor address. Use canonical
  banked ROM addresses and aligned common RAM words. The first set flag bit in
  `sources` wins. Only the final source may omit both `flag` and `bit`
  to supply an unconditional default. If the last source is guarded and
  none matches, reject the publication and clear the previous sample.
  This lets a [stock V6 profile](../../research/09-calibrations/BWAK3N2/charge.toml)
  accept a verified path without guessing which other path delivered
  a numerically identical word.
- A completed writer counts even if the word is unchanged. The model compares
  the resulting RAM word with the selected source. A mismatched source,
  cylinder count, zero divisor or unexpected fall-through increments
  `rejected` and clears the sample. Use an unedited load; any profile for a
  different build needs independent evidence.
- `load_q15` is the unsigned floor of raw × 32768 / reference, limited to
  65535. Only the ratio saturates. `grams_inferred` is mass per induction.
  `cyl_air_kgh_inferred` is the equivalent flow at the sampled speed:
  grams × rpm × cylinders × 0.03. A publication is not a combustion event.

#### Date the selected source separately from the fill

Each inline table in `sources` can optionally specify a banked
`writer` and `next_pc` pair for its candidate word. Supply both or
neither. Use a unique mapped instruction distinct from the fill,
speed and other source writers, with a same-bank fall-through one
to seven bytes later. The selector still chooses by flags, not by
timestamp or equality with another candidate.

- `fill.source_writer` and `fill.source_states` identify the last
  observed completion for that source when the fill was published.
- `fill.source_age_states` is the difference at publication;
  `fill.source_age_now_states` includes elapsed time since then.
  A newer candidate does not update the stored sample. Repeated
  stores of the same value count as distinct completions.
- All four fields are null if the source has no configured or
  matching completion. Fall-through and the raw word must agree.
  This cannot detect another undeclared writer of the same value.

This is passive timing evidence, not a gate, a new air estimate or
the time of a physical event. A recent fill may reuse an older word.

#### Follow a background copy without refreshing the fill

An optional `copy` inline table in the charge profile declares `reader`,
`writer`, `next_pc` (three banked PCs) and `word` (the saved RAM word).
Use it only for a traced load of `selected` immediately followed by its
store. Both instructions must be in the same mapped bank, one to seven
bytes each, disjoint from the other observed instructions. The aligned
destination must differ from the live, speed and candidate words.

`charge.saved_copy` is null until both steps complete with matching
values. It reports `read_states`, store completion `states` and `raw`.
`fill_states`, `source_states` and `source_writer` refer to the publication
at the read, not at the store or debugger stop. They can be null: an
initializer can seed an identical value before the first publication.
A store without a matching read clears the observation. A reset clears
both the pending and completed copy. An unmonitored writer of the same
value cannot be detected. This is the last observed transfer, not a live
view of the destination, an update to the plant or a downstream flow.

#### Distinguish speed age from fill age

To observe a separately scheduled speed writer, supply both optional
banked profile keys `speed_writer` and `speed_next_pc`. Use a traced
instruction and its fall-through in the same bank, distinct from the
fill writer. This observation is passive. It does not replace the speed
word, refresh a fill, or change the trajectory.

If several instructions publish the same speed word, replace that pair
with a `speed_writers` array of one to eight inline tables, each with
exactly `writer` and `next_pc`. The two forms are mutually exclusive.
Every entry needs a unique mapped start, a fall-through one to seven
bytes later in the same bank and a start distinct from the fill writer.
The executed address selects the pair **before** stepping. A mismatched
fall-through invalidates the observation; another entry cannot rescue it.
See the [separate speed calculation and clear](../../research/09-calibrations/CRAJ0/charge.md#speed-after-the-last-fill).

- `speed_update` reports the latest observed completion as `states`,
  `writer`, `raw` and `age_states` at query time, even if the word did not change.
  It is null without a configured and observed completion.
- `fill.speed_states` records the completion known **at publication**
  if its raw word matched. `fill.speed_age_states` counts from there to
  publication, not to the query. `fill.speed_writer` identifies the
  instruction at that sample. All three are null without a matching
  observation. A later speed write does not revise the stored fill.
- `fill.speed_age_now_states` is the age of **that same observation** at
  the query, or null if unknown. It includes the elapsed fill age. A new
  speed completion can reset `speed_update.age_states` to zero without
  resetting either age associated with the earlier fill.
- `fill.age_states` measures time since publication at the query.
  Only this age is compared with the cell's `max_age_states` (null
  without a cell). Divide state counts by the load's states per second.
  An expired shaft does not restart just because a later fill is fresh.

These are completion times at named instructions. They cannot date the
physical sensor event or rule out another unobserved writer of the same
value. See [SP6](../../research/09-calibrations/ODAL1FA-observations.md#speed-and-fill-run-on-different-schedules).

For a complete command sequence with a local image, see the
[V8 comparison and optional stock regression](../../research/09-calibrations/ODAL1FA-observations.md#run-the-v8-experiment-locally).
The example uses the same external definitions as the test and stops on
the controller's fill stores, not at fixed time intervals.

### charge_engine

After `charge_plant`, optionally supply an `engine/1` file and an independent
test cell. Both are inline TOML strings up to 16 KiB each, included in the
command log. Insert the following request in the same input stream before
running the image:

```sh
jq -nc --rawfile engine definitions/engines/ford-modular-5.4-sohc-3v.toml \
  --rawfile cell ../research/09-calibrations/ODAL1FA/cell.toml \
  '{cmd:"charge_engine",engine:$engine,cell:$cell}'
```

The engine must agree with the profile's cylinder and valve counts and
swept volume within 0.05 L of nominal. The [example cell](../../research/09-calibrations/ODAL1FA/cell.toml)
shows every required field. Temperatures are absolute, residual fraction
is by mass, pressure is absolute, spark is positive before TDC, stoich is
air/fuel mass ratio and LHV is per kg of fuel. Only accepted strategy
publications supply mass and speed. Neither can be overridden in the cell.

`charge` now includes `engine.status`. A `conditional` point reports one
closed cycle at the sampled speed and the mean brake torque if all cylinders
repeated it. Reading the point never advances the crank or adds work.
`waiting`, `stopped`, `stale` (age exceeds the cell limit or time regressed)
and `invalid` return a null point. A fresh zero mass at nonzero speed
instead returns a misfire with no fuel heat. Replacing the charge profile
removes the optional engine. This does not bind the normal ledger `plant`.

#### Optional speed age limit

The default is to report the speed timestamps without applying a limit.
To require a recent speed observation for a positive-speed point and
initial shaft handoff, add a top-level `max_speed_age_ms` to the cell
before any `[shaft]` section. It requires a declared speed writer.
Like `max_age_ms`, it accepts 0.001 through 10000 ms, rounded down to
whole states (minimum one). The reply's `max_speed_age_states` is null
when omitted. This is a measurement policy, not a sensor timeout in ROM.

For a fresh fill with nonzero speed, the conditional point requires
`fill.speed_age_now_states` at most the configured limit. An unknown
age yields `speed_unobserved`, an older speed yields `speed_stale`, and
both return a null point. A stale fill still reports `stale` first.
A fresh zero speed still reports `stopped`. No fill is discarded, and
the reader never substitutes the latest speed for the paired speed.

The same check at publication gates the **first** shaft speed only.
While waiting, feedback leaves both seed generators running. An existing
shaft integrates work at its own speed, still latches new accepted
masses, and keeps the original loss, stall and fill-expiry rules.
See the [slow input experiment](../../research/09-calibrations/CRAJ0/charge.md#separate-speed-quality-check).

#### Optional loaded shaft

For an open-loop, even-fire experiment, send this request **instead** of
the point-only request. A new engine attachment starts a new experiment.

```sh
jq -nc --rawfile engine definitions/engines/ford-modular-5.4-sohc-3v.toml \
  --rawfile cell ../research/09-calibrations/ODAL1FA/cell.toml \
  --rawfile shaft ../research/09-calibrations/ODAL1FA/shaft.toml \
  '{cmd:"charge_engine",engine:$engine,cell:($cell+"\n"+$shaft)}'
```

The optional `[shaft]` section requires `src`, combined inertia
`inertia_kg_m2`, a projection boundary `max_rpm` and exactly one brake:

- `load_nm`: constant resisting torque, in N m.
- `load_curve`: 2 to 64 inline tables with exactly `rpm` and `nm` each.
  Start at zero rpm and cover the projection boundary in strictly
  increasing speed order (at most 20000 rpm, 0 through 100000 N m).
  See the [programmable brake example](../../research/09-calibrations/v8-brake.toml).

The curve is interpolated linearly at **sector-start shaft speed** and held
until the next sector. This is a sampled dynamometer command, not continuous
drag, a controller command or a torque curve for the engine.

To add a separate parasitic load, include this optional line inside
`[shaft]` alongside the brake. Omit it for zero accessory torque and work.

```toml
# INFERENCE: hypothetical shaft load, not a measured accessory.
accessory = { power_w = 1200, max_nm = 20 }
```

Both numbers must be positive and finite. The parser limits `max_nm` to
100000 N m and `power_w` to the power at 100000 N m and 20000 rpm
(`100000 * 20000 * pi / 30` W). At each sector start, the model requests
`power_w / omega` N m at the mechanical speed in radians per second,
limited to `max_nm` at low speed. It holds that torque, not power, until
the next sector. This approximation does not model a specific device.
Identify the test condition in `shaft.src` and compare against measured
shaft torque over speed before using it for a real accessory.

In `shaft.sector`, `dyno_nm` is the brake setting after interpolation,
`accessory_nm` is the sampled parasitic torque and `load_nm` is their sum.
Both timing feedback and motion use the sum. The engine's signed
`brake_nm` is separate. Work is torque times actual angular travel in
radians, including partial travel. Do not multiply requested power by
elapsed time or the latest torque by cumulative travel.

Both inputs and resulting motion are simulated. The first
eligible positive-speed publication after attachment seeds the shaft. After that,
`fill.rpm` remains the controller estimate, while `shaft.rpm` follows
mechanical work. No speed or phase is fed back unless explicitly armed.

Each sector spans 720 degrees divided by cylinder count. At the sector
start the model latches the most recent accepted air mass, evaluates the
cycle at shaft speed and treats its mean brake torque as constant over
the sector. It resolves crossings before accepting a new publication, so
a coincident store affects a later sector. The first sector is the first
entry in the engine's mechanical firing order, not a measured sync edge.

Read `charge.shaft` (the `shaft` field of the `charge` reply). `angle_deg`,
`brake_j`, `dyno_j`, `accessory_j`, `load_j` and `kinetic_j` include
fractional travel. The change in kinetic energy is `brake_j - load_j`,
where `load_j = dyno_j + accessory_j`. Do not subtract either load twice.
`completed`, `burned`, `last_cylinder` and `air_kg` count completed sectors only.
`latched_states` and `latched_raw` identify the charge used for the
current sector. Missing configuration returns null; `waiting` precedes
motion. A stall, the projection boundary, signal loss, stale data or
invalid math ends the experiment without automatic re-seeding. A reset
clears the trajectory. Snapshots include the partial sector.

Use `shaft.sector` to identify the projection's current cylinder, not
`last_cylinder` (the most recent completion). It is absent or null until
a sector is evaluated. The following three times can be different:

- `shaft.sector.source_states` is the observed calculation that produced
  this cylinder's estimate. Like `source_writer`, it is null when unknown.
  `sector.source` is the selected arm, even if two arms had equal words.
- `shaft.latched_states` is the completed publication selected for it.
  Do not find a publication by searching for `latched_raw`.
- `shaft.sector.start_states` is the angular crossing rounded up to the
  first whole model state, or the initial seed time. It is not an ECU
  write. The motion uses unrounded time. `start_rpm`, `brake_nm` and
  `misfire` are the model's inputs or results for this sector, not live
  readings of controller commands. When the projection stops, this
  record freezes with it. A later point does not update the record.

### charge_sectors

Send `{"cmd":"charge_sectors"}` to read the last 32 completed
mechanical sectors, oldest first, without advancing or consuming
them. There is one record per full sector, not per ECU publication.
Use `number` (one-based) to join overlapping queries. `completed` is
the lifetime count for the current projection and `omitted` counts
older rows outside the buffer. If that count exceeds the last number
you recorded, there is a gap. A new projection starts a new history.
`configured` is false if there is no shaft configuration.

Each row gives the cylinder, start/end model states and rpm, the
publication (`fill_states`, `raw`, `source`), optional calculation
site and time (`source_writer`, `source_states`), inferred `air_kg`,
model `misfire` and signed `brake_j`. Each row also records the sampled
resistance (`dyno_nm`, `accessory_nm`, total `load_nm`) and its work
(`dyno_j`, `accessory_j`, total `load_j`). Energies are per sector,
not cumulative. These are results of the experimental
cell. Compare complete mass to `shaft.air_kg`, but add the partial
sector before comparing accumulated work. A stop in a sector does not
complete that cylinder. Snapshots retain the bounded history.

### Shaft expiry

For a stale shaft, `shaft.stale_after_states` is the inclusive machine
state through which travel was integrated. It is the last pre-gap fill's
timestamp plus the cell age limit. Later fills may support new conditional
points but do not change this cutoff. A zero-speed mechanical stall or
projection limit is not an age timeout and has a null cutoff. Do not use
the query time, current fill time or last cylinder latch to date expiry.
See the [cadence comparison](../../research/09-calibrations/CRAJ0/charge.md#when-the-input-outlives-the-shaft).

For a second geometry, the [stock V6 example](../../research/09-calibrations/BWAK3N2-observations.md#conditional-v6-cycle-and-loaded-shaft)
compares two brake loads at identical foreground stores. Its separate
rate of 8,000,000 states/s, three pulses per revolution, six 120 degree sectors
and guarded source are not settings for the V8.

### charge_feedback

Optional timing experiment, not a starter or an actuator model. Attach
`charge_plant` and `charge_engine` with a shaft. Use a powered, unedited
image and `plant` set to `none`. Before the first positive-speed publication,
start two independent HSI generators. For N cylinders (at least three),
use one square-wave period per sector and a second wave high for N−1
periods and low for one. Choose two distinct, uncontested pins from 0 to 7.
For example, the [FB6 diagnostic pair](../../research/09-calibrations/ODAL1FA-observations.md#simulated-timing-feedback)
at 9 million states/s and eight cylinders:

```jsonl
{"cmd":"set_pip_rpm","rpm":1200,"pips_per_rev":4}
{"cmd":"set_hsi_pulse","pin":6,"high_states":787500,"low_states":112500}
{"cmd":"charge_feedback","crank":0,"sync":6}
```

`charge.feedback_pins` is the reserved bit mask. The two fixed waves have
source `seed` until a rotating fill starts the shaft. Then `feedback_active`
becomes true: existing pin levels and remaining fractions of a sector carry
over, and the generators disappear from `inputs.waves`. The model solves
the next angular crossings from sector speed and acceleration, rounding
up to machine states. It schedules only through the current sector and
the last fresh state. `fill.rpm` still comes from the image, not the rotor.

The [V6 input-step experiment](../../research/09-calibrations/BWAK3N2-observations.md#changing-the-selected-fill-during-rotation)
compares fixed waves against feedback while the controller changes its
selected mass. The conditional point sees the new foreground publication
immediately. The shaft uses it at the next sector boundary. Watch
`shaft.latched_raw` and `shaft.completed` separately from `fill.raw`.
The [Bash runner and instructions](../../research/09-calibrations/BWAK3N2-observations.md#run-the-input-step-experiment)
produce a checked TSV for one of the twelve diagnostic cases.

The [four-valve V8 experiment](../../research/09-calibrations/CRAJ0/charge.md#run-the-meter-step)
checks measured selection, completed air, partial-sector work and speed
writers. A feedback run may expire before its last observation attempt.
The runner distinguishes a missed watch from a new publication.

A terminal shaft state cancels future edges but retains ownership and
the handoff flag. Check `shaft.status` for motion. Compare successive
`inputs.hsi_activity` totals for delivered edges. Counts include the
seed phase and persist when pulses stop. A delta above four exceeds the
reported history. These are pin transitions, not scheduled future edges
or proof of controller capture. See the [pin timing comparison](../../research/09-calibrations/CRAJ0/charge.md#applied-edges-and-the-speed-divisor).
Wave changes on reserved
pins, a second engine and a conventional plant are refused. Detach with
`{"cmd":"charge_plant"}` to restore the saved input settings. Power loss,
reset and watchdog reset disarm feedback; re-arm explicitly after restart.
Snapshots preserve pending edges and the handoff. The pin roles are
simulation inputs, not identified physical sensors.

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
| `ac` | true or false: the driver's air-conditioning request. It works the switch input the strategy's profile names for it (`[plant.inputs] switches`: a port, expander or HSI line); the module then switches its compressor clutch (`ac_clutch`) or releases its cut-out relay in series with the request (`ac_cutout`) and its fans, and the car's `[ac]` loads the engine |
| `steer` | true or false: the driver steers against a load. The power-steering pressure switch closes (`[plant.inputs] states`) and the pump loads the engine (the car's `[steering]`) |
| `od_cancel` | true or false: the driver holds an automatic's overdrive cancel button pressed. It works the switch input `[plant.inputs] switches` maps to `od_cancel` (EXIT's 0x0F30 bit 1); each press toggles the module's overdrive cancel |
| `gear` | 0 (neutral) to 5; the simulated driver works the clutch |
| `mph` | roller speed with `hold`, 0-200 |
| `ambient` | ambient air, °C, -40 to 60 |
| `temperature` | sets coolant and intake air, °C, -40 to 130 (a cold start, or a hot restart) |
| `coolant`, `intake_air` | set coolant or intake air alone, °C, -40 to 130, after `temperature` (the UI's Hot button sends coolant 90 and intake air 15 above ambient) |
| `warmup_rate` | multiplies the thermal model's time, 0-1000 (for example 10 warms up ten times faster) |
| `ignition` | `"auto"` (from the calibration, the default), or force `"tfi"`, `"edis-4"`, `"edis-6"` or `"edis-8"`; a different cylinder count restarts the crank |
| `spark_out_open` | `true`: the module's spark output (SPOUT or SAW) is disconnected, so the ignition goes to its limp-home timing (10° BTDC) |
| `wastegate_shut` | `true`: the turbo's wastegate held shut, so the engine boosts on its turbine alone (a user fault, boost plan D10); refused on an engine without a turbo |
| `map_open` | `true`: the MAP sensor unplugged, its frequency wave stopped (a user fault, boost plan D10); refused for a strategy with no MAP sensor input (`[plant] map_input`) |
| `cam_open` | `true`: the cam (CID) sensor open, its signal stopped and the pin low (EEC-V V4c); refused for a strategy whose plant drives no cam (`[plant] driven_hsi` without `cid`) |
| `gearbox_unplugged` | `true`: the gearbox's connector unplugged (automatics plan §6), on any car, on the dyno too: every signal the ledger lists for it (`[plant.transmission] connector`, else its gearbox-role signals) is open: a solenoid carries no load (the valve body sees it off, the output monitors see no load), an analogue input reads its open-wire level (the signal's `open`; left as it is where the ledger gives none), a speed sensor gives no pulses. Refused for a strategy whose ledger names no gearbox signal |
| `runner_solenoid_held_open`, `runner_vacuum_hose_off` | `true`: on an engine whose switched runners have a vacuum actuator (`[induction] runner_actuator = "vacuum"`), the solenoid held open, so the actuator gets the supply's vacuum whatever the module commands (as engine conversions often run it), or the actuator's hose off, so it rests on its spring. Refused on an engine whose runners have no vacuum actuator |
| `coil_open` | open coils as a bit mask (bit 0 = coil A); an open coil neither sparks nor pulses IDM. Only coils the ignition has (after this command's `ignition`) are accepted: bit 0 on a TFI, bits 0-1 on an EDIS-4, 0-2 on an EDIS-6, 0-3 on an EDIS-8. Bits set before a change to fewer coils stay set and do nothing until a module with that coil is fitted |
| `signature_pip` | `true` (the default): cylinder 1's PIP is narrow (35 %), once per engine cycle; without it the module never synchronises fuel |

Routine steps (`hold`, `rpm`, `throttle`, `brake`, `rollers`, `ambient`, `engine-temp`,
`warmup`) are checked against the same ranges, and no field or step takes NaN or an infinity.
Routines set the ignition with `ignition auto|tfi|edis-4|edis-6|edis-8`, `spark-out open|connected`
and `coil A-D open|ok`, the boost faults with `fault wastegate-shut on|off` and `fault map-open
on|off`, the cam fault with `fault cam-open on|off` and the gearbox's connector with `fault
gearbox-unplugged on|off`; all seven are put back when the routine ends. A `coil` step for a coil the ignition does not
have, a `fault wastegate-shut` step on an engine with no turbo, a `fault map-open` step for a
strategy with no MAP sensor input (`[plant] map_input`), or a `fault gearbox-unplugged` step for a
strategy that names no gearbox signal, fails and changes nothing. The boost signals for
`expect` and `wait until` are `map` (kPa absolute), `boost` (kPa above ambient; not a ledger signal of
the same name, such as ANTI's solenoid pin), `boost-duty` (%, the pin's measured duty),
`bypass` (a Roots blower's, %), `turbo-rpm` and `wastegate` (a turbo's, %).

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
| `map_kpa`, `boost_kpa` | manifold pressure, kPa absolute and above ambient (negative is vacuum) |
| `boost_duty` | the boost solenoid's duty the plant measured on the pin over the last step, percent (`[plant] boost_solenoid`; `null` where the profile names none); the module's own word is `readings`' `boost_duty` |
| `blower_rpm`, `bypass` | a Roots blower's speed and its bypass opening (percent); `null` on an engine without one |
| `turbo_rpm`, `wastegate` | a turbo's shaft speed and its wastegate opening (percent); `null` on an engine without one |
| `charge_c` | the charge-air temperature after the intercooler, °C; `null` on an engine with no charger |
| `wastegate_shut`, `map_open`, `cam_open` | the wastegate, MAP-sensor and cam-sensor fault switches |
| `runner_position`, `runner_vacuum_kpa`, `runner_reservoir_kpa`, `runner_solenoid_held_open`, `runner_vacuum_hose_off` | the switched runners' position (0 rest, 1 moved); a vacuum actuator's chamber and its reservoir, kPa below ambient (null without them); the two runner conditions |
| `gearbox_unplugged`, `gearbox_connector` | the gearbox's connector switch, and the signals it carries: each `{signal, pin, kind, unplugged}`, the kind `output`, `analog`, `pulses` or `other` and what it does unplugged (`no load`, `1023 counts (INFERENCE)`, `not modelled: ...`, `no pulses`); empty for a strategy that names none |
| `egr` | the exhaust recirculated through the engine file's `[egr]`: `{duty, valve_mm2, flow_gps, share, exhaust_kpa, tube_kpa}`, the regulator's duty % as the valve's vacuum follows it, the valve's area, the flow, the manifold's burned-gas share %, and the exhaust's and the tube's pressures above ambient; `null` on an engine with no `[egr]` |
| `ignition` | the ignition: see below |

The `ignition` object:

| Field | Meaning |
|---|---|
| `kind`, `choice`, `from_calibration` | the module (`tfi`, `edis-4`, `edis-6`, `edis-8`), the `ignition` setting, and whether the kind came from the calibration |
| `selector`, `pipsc`, `pipsc_ignored` | the calibration bytes as read: the ignition selector (absent when the strategy's engine profile has none) and PIPs per cycle; a PIPsC other than 4, 6 or 8 is ignored (8 is used) |
| `hphidres` | the selector again, under GUFB's name for it: present only when the selector is A9L's Hphidres |
| `cylinders`, `pips_per_rev`, `firing_order` | the engine geometry the ignition runs |
| `spark_only` | the geometry's cylinders differ from the cylinders the injectors fuel (the sum of `[plant] injector_cylinders`, or one per injector signal without it): a synthetic EDIS-4 or EDIS-6 on A9L checks spark only; an EDIS-6 on two bank-fire signals of three cylinders each is fuelled |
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
{"ok":true,"cmd":"engine","mode":"crank","hold":true,"target_rpm":1500.0,"throttle":0.0,"brake":0.0,"gear":0,"ambient":20.0,"warmup_rate":1.0,"rpm":0.0,"mph":0.0,"ect_c":84.98,"act_c":84.30,"airflow_kgh":0.0,"lambda":[0.0,0.0],"torque_nm":0.0,"vbat":12.4,"stalled":false,"spark_adv":null,"isc_duty":0.0002,"ignition":{"kind":"tfi","choice":"auto","from_calibration":true,"selector":0,"hphidres":0,"pipsc":8,...}}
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
image is 0x2000-0x9FFF. On an 8065 image `addr` may name a bank (`"1:0x2132"`; no bank is the
boot bank); `info.bank_map` lists the banks. The checksum is not corrected (see `fix_checksum`).
The strategy's own ROM checksum test will see the change.

| Field | |
|---|---|
| `addr` | start address, optionally `"<bank>:0x...."` |
| `bytes` | 1-4096 bytes |

| Response field | Meaning |
|---|---|
| `old`, `new` | the bytes before and after |
| `edits` | the number of edits now recorded |

```json
{"cmd":"poke_cal","addr":"0x9574","bytes":"40 41"}
{"ok":true,"cmd":"poke_cal","addr":"0x9574","old":[112,112],"new":[64,65],"edits":1}
```

### set_cal

Calibration edits in the strategy's own terms, or raw, as one action: every edit is checked
first, then all are written together and undo as one step (`undo_edits`). A refusal of any edit
writes nothing. The value is typed in the target's units and stored as `round(value / scale)`
(half away from zero); the response gives the value read back, which is what is stored. A value
the field cannot hold is refused, never clamped. Code is not editable: a byte the program
database claims (an instruction, an inline argument, a jump cell, a vector, the header) or a
scalar the ledger places inside an instruction is refused. Ledger targets need a verified ledger.

Each edit is an object with `target` and exactly one of `value` (in the target's units), `raw`
(the stored number) or `bytes`:

| `target` | Its fields |
|---|---|
| `scalar.<id>` | `index`: optional, for a scalar with `count` > 1 |
| `flag.<id>` | (a value of 0 or 1 sets its one bit) |
| `table.<id>` | `row`, `col` (row-major from the table's address) |
| `function.<id>` (or `curve.<id>`) | `point` (0 is the first pair stored, the largest X), `axis` `"x"` or `"y"`. An X must keep the stored order (X descending), the last pair's X ends the curve and is not edited, and no other X may take that end value |
| `raw` | `addr`, `width` `"byte"` or `"word"`, `signed` (default false), `scale` (default 1) |
| `bytes` | `addr`, and `bytes` (1-4096) |

| Response field | Meaning |
|---|---|
| `written` | edits that changed bytes (one that changes nothing is reported but not recorded) |
| `group` | the action's undo group, when anything was written |
| `edits` | per edit: the target, `addr`, `old`, `new` bytes, `was` and `value` (read back), `changed` |
| `groups` | the number of actions now recorded |

```json
{"cmd":"set_cal","edits":[{"target":"scalar.pats_enable","raw":0},{"target":"table.spark_base","row":2,"col":3,"value":28.5}]}
{"ok":true,"cmd":"set_cal","written":2,"group":0,"edits":[{"target":"scalar.pats_enable","addr":"1:0x2067","old":[1],"new":[0],"was":1,"value":0,"changed":true},{"target":"table.spark_base","row":2,"col":3,"addr":"0x9616","old":[54],"new":[57],"was":27,"value":28.5,"changed":true}],"groups":1}
```

### revert_cal

Writes the image's bytes as loaded back over each target (the same target forms as `set_cal`,
with no value; a `bytes` target takes `len`), as one action.

| Field | |
|---|---|
| `targets` | 1-4096 targets |

```json
{"cmd":"revert_cal","targets":[{"target":"scalar.pats_enable"}]}
{"ok":true,"cmd":"revert_cal","written":1,"group":1,"edits":[{"target":"scalar.pats_enable","addr":"1:0x2067","old":[0],"new":[1],"was":0,"value":1,"changed":true}],"groups":2}
```

### remap

Puts a multi-bank image's banks in a new file order: the export (the UI's Save, a front end's
`current_image`) writes each bank's slot in that order. The machine and the edits are unchanged.

| Field | |
|---|---|
| `order` | each bank of the image once, in the new file order |

```json
{"cmd":"remap","order":[8,1]}
{"ok":true,"cmd":"remap","bank_map":[8,1],"size":114688}
```

### fix_checksum

Sets the word at `at` so the image's own checksum sums to zero again after edits: an 8061's
checksum table (the `2000, end` pair found at load) or an 8065's summing loops found in its code.
The word is the one a ledger (`[checksum] fix`) or a listing names; the session does not choose
it. It must be an even word inside a summed range. Recorded as an edit.

| Field | |
|---|---|
| `at` | the word, optionally `"<bank>:0x...."` |

```json
{"cmd":"fix_checksum","at":"1:0x2004"}
{"ok":true,"cmd":"fix_checksum","at":"1:0x2004","rule":"code","sum_before":"0x0001","old":"0x0000","new":"0xFFFF","edits":2}
```

### save_image

Writes the image as it stands to a file: the edits in, a PATS route's host patches out, an 8065's
banks in the file's order (or the `remap` order). The file is written beside itself and renamed
over, so a failed write leaves the old file whole. After the save the file is the image's, the
machine runs on, the edit record is kept (`undo_edits` still works), and `edits`' `net` is
measured from the bytes written (constants-editor.md CE2).

With `fix_checksum`, when the edits changed the sum, the checksum is first fixed at the word the
strategy's ledger names in `[checksum] fix` (an edit like `fix_checksum`'s), and the save is
refused when the ledger names none. Without it the image is saved as it stands, and a changed sum
fails the module's own ROM check (A9L: code 15).

| Field | |
|---|---|
| `path` | the file (relative to the bench's folder, as `load`) |
| `fix_checksum` | `true` to fix the checksum first; default `false` |

| Response field | Meaning |
|---|---|
| `path`, `size`, `sha256` | the file written |
| `fixed_at` | the word the fix set, or null |
| `checksum`, `sum`, `holds` | the image's checksum rule and sum after the save (null with no rule found) |
| `calibration` | the calibration id of the bytes written |

```json
{"cmd":"set_cal","edits":[{"target":"table.spark_base","row":2,"col":3,"value":30}]}
{"cmd":"save_image","path":"A9L-tuned.bin","fix_checksum":true}
{"ok":true,"cmd":"save_image","path":"A9L-tuned.bin","size":32768,"sha256":"e6f37511e0520a9a8892033af43b448b0ce4bfce310053e5d423ae3f66ae1faf","fixed_at":"0x200A","checksum":"table","sum":"0x0000","holds":true,"calibration":"f7c570a8ae83a441"}
```

### edits

Lists the calibration edits in the order they were made, each with its undo `group` (one action:
a `poke_cal`, or a whole `set_cal`), and the net change against the image as loaded: every byte
that differs, in runs, each named by what owns it (`kind`; a ledger `entry` and its `name`), with
a ledger entry's changed `values` as loaded (`was`) and now (`value`). A byte edited and then
edited back is not in `net`.

| Response field | Meaning |
|---|---|
| `count`, `groups` | edits and actions recorded |
| `edits` | each edit: `addr`, `old`, `new`, `group` |
| `net` | each run: `addr`, `len`, `old`, `new`, `kind`, and for a ledger entry `entry`, `name`, `values` |

```json
{"cmd":"edits"}
{"ok":true,"cmd":"edits","count":1,"groups":1,"edits":[{"addr":"0x9574","old":[112,112],"new":[64,65],"group":0}],"net":[{"addr":"0x9574","len":2,"old":[112,112],"new":[64,65],"kind":"data"}]}
```

### undo_edits

Undoes actions, newest first: all of them, or the last `last`. One action is one `poke_cal`, or a
whole `set_cal` or `revert_cal`, however many bytes it wrote. After undoing them all, the ROM is
byte-for-byte the loaded image.

| Field | |
|---|---|
| `last` | optional: how many actions to undo |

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
On an 8065, use a banked start such as `"9:0x2345"`. An unqualified ROM address
selects bank 8, independent of the live fetch bank. Both the bytes and the decoded
instructions come from the selected bank. ROM locations in the response include
the bank, while common memory below 0x2000 and 8061 locations remain unqualified.
The listing stops at 0xFFFF; a bank absent from the image is an error.

| Field | |
|---|---|
| `addr` | start address |
| `count` | 1-1000, default 20 |

```json
{"cmd":"disassemble","addr":"0x56EC","count":3}
{"ok":true,"cmd":"disassemble","instructions":[{"addr":"0x56EC","bytes":"a0 a6 30","text":"ldw   R30,Ra6"},{"addr":"0x56EF","bytes":"a0 a8 32","text":"ldw   R32,Ra8"},{"addr":"0x56F2","bytes":"ad 0a 34","text":"ldzbw R34,a"}]}
```

### operands

Decode a single candidate instruction at a ROM address, even if the program
walk missed it. Start with a PC from a watchpoint or breakpoint. This query
does not execute anything or add an entry to the index.

```json
{"cmd":"operands","addr":"9:0x2345"}
```

- `addr`, `instruction` and `len` describe the current bytes at the requested
  start. As for `disassemble`, an unqualified 8065 address selects bank 8.
  An absent bank, a start below ROM, an illegal opcode or a decode that would
  run off the end of the bank is rejected.
- `in_walk` says whether that address starts an instruction in the original
  static index. `executions` counts instruction starts there since load, not
  accesses to a particular operand. Neither field certifies the current bytes
  if they have since been edited. A zero count is not proof of unreachable code.
- `reads` and `writes` list explicit operands as `addr` and byte `size`, including
  pointer registers. These are estimates from the same static resolver as
  `slice`, not bus events. `unresolved` flags memory through an unknown base;
  the unresolved target is omitted. A ROMBANK prefix takes precedence over
  the inferred data bank. `data_bank_source` reports `prefix`, `startup`,
  `boot_fallback` (bank 8 if unknown) or `flat` (8061, `data_bank: null`).
  The 8065 register-bank assumption is RB=0. Use a watch to confirm the
  actual address, access width and timing on the path of interest.

### program, functions, function, xrefs, ram_vars, cal_reads, coverage

The program database (`src/program.rs`, `docs/plans/analysis-workbench.md` phase AN0): the structure of the loaded image, built from the image alone (the identity walk and the bytes) on the first of these requests. Any 8061 or 8065 image, with or without a ledger. Calibration edits do not change it.

On an 8065 image, locations carry their bank (`8:0x2000`; `addr` takes `<bank>:0x....`, and an unbanked address at 0x2000 or above means the boot bank, as in the ledger). The database comes from the banked walk widened by jump tables (`identity65::walk_wide`): RUTH's background tasks run from a table at 1:84B2, which the key's walk does not scan. The roots are 8:2000 and the 40 interrupt vectors of every bank. A memory operand below 0x2000 is unbanked; above it, the access goes to the instruction's ROMBANK prefix bank, or else to the data bank read after a sandbox run of the reset path (`data_bank` in the summary, INFERENCE as the base registers are). `coverage` counts executions by (fetch bank, address).

- **Functions:** entries are the reset address, the interrupt vectors, call targets, addresses pushed as constants and jump-table entries (`origins`); a function is every block reachable from its entry without following calls. A block two functions reach (lookup stubs that fall into one body, a tail jump) is `shared`. `context` names the roots that reach it (`reset`, `vector 0x2012`).
- **Base registers:** index registers fixed after start-up (A9L `Rf0`-`Rfe` from its init lists, `R72`-`R76` from `ldw`): the value from a sandbox run of the reset path, kept only when no reached instruction writes the register directly with anything else. INFERENCE; `tests/program_a9l.rs` checks them against a run. A register used as an index that is not a base is a `pointer`, and accesses through it are counted as `unresolved`.
- **References** (`xrefs`): `call`, `jump`, `push` (an address pushed as a constant), `read` and `write` (with `size` in bytes and `signed`), and `addr` (an address formed from a base register and a constant, such as a table address). `via_base` names the base register a reference was resolved through. The zero register R0 is left out.
  On an 8065, static register references assume RB=0 and use the loaded machine's `word_direct_a0` rule. With the default rule, word R43 is at 0142 while byte R43 is at 0043. With ignored A0, word R43 is at 0042; odd SFRs below 0024 have their own byte rule. The walk does not track bank changes or reach every dynamic target. Check a disputed reference with a watch and `last_writer`.
- **Lookup calls:** the call sites of the table and function lookup routines (`lookup`: `table`, `byte function`, `word function`). On A9L there are 139: 25 table and 114 function sites.
- `executed` and `entry_executed` count executions since the load (every `run`, routine and DCL exchange); a restore does not take them back.

| Request | Fields | Returns |
|---|---|---|
| `program` | none | `processor` (`8061`, `8065`), `data_bank` (an 8065's, else null), counts (`instructions`, `blocks`, `shared_blocks`, `functions`, `call_sites`, `lookup_call_sites` by kind, `xrefs`, `unresolved`, `ram_vars`, `scalars`, `flags`, `no_context`, `orphan_blocks`), `roots`, `lookup_routines`, `bases` (`reg`, `value`, `uses`, `writers`), `pointers` |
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

### Analysis: slice, find_value, callgraph

Three questions of the program database and the running machine (`src/slice.rs`, `src/session/analysis.rs`, `docs/plans/analysis-workbench.md` phase AN1). Any 8061 or 8065 image; none of them changes the machine.

- **`slice`** is the backward slice of a register or RAM variable from the code alone: every instruction that can compute its value, the RAM it passes through, and the calibration it reads, each with its depth (steps back from the variable). Registers are traced through the control-flow graph, into callees' returns and up to callers; a register written in at most 8 functions is a global, traced through all its writers; RAM is traced through every writer the program database lists. A lookup call is a calibration read: its table or curve address comes from the census's address rules (`inline base word` for a call that carries inline argument bytes, else `base+constant`), and its inputs (row and column positions, a curve's input, from the lookup hooks) are traced on. A lookup call whose address neither rule gives (the address arrives in a register from the callers) is listed in `unresolved_lookups`. Other ROM reads are calibration reads (`via: "read"`). On an 8065 calibration and code locations carry their bank (`1:0x4260`, read at `8:0x5F91`); RAM below 0x2000 has none. The slice is wide by nature (A9L's Saftot reaches 1072 instructions): it says where to look, and a run (`watch`, `probe`) says what matters.
- **`find_value`** searches RAM for a value you can change but do not know the address of. `start` takes every register and RAM location of a width (words at even addresses by default) as candidates, at their values now; change the machine (an input, a run), then each later op keeps the candidates whose value now passes it against their value at the last step: `changed`, `unchanged`, `increased`, `decreased`, `equals` (`value`, raw), `ratio` (`value` = now / last, within `tolerance`, relative, default 0.02) or `between` (`range`, raw, inclusive). Reads have no side effects. Candidates start past the SFRs and stack pointers (0x18 on an 8061, 0x24 on an 8065) and end at the ROM. The candidates stay beside the machine until the next `start` or a load; the first 50 are listed with the ledger's `ram.<id>` name where it has one.
- **`callgraph`** is the call graph around a function: its callers and callees, `depth` levels each way (at most 8, at most 400 functions), with the call edges between them (`sites`: how many call sites make each edge). On an 8065 it crosses banks (a `rombank n; call` is a site in its own bank with its target in bank `n`). `level` is negative for callers.

| Request | Fields | Returns |
|---|---|---|
| `slice` | `addr` (required: a register or RAM variable), `len` (bytes, 1-4, default 2) | `addr`, `len`, `instructions` (count), `code` (the first 2000 instruction locations), `ram_bytes`, `ram` (the ledger's `ram.<id>` names among them), `entries` (ledger entries reached), `calibration`: `addr`, `via` (`table`, `function`, `read`), `at` (the reading instruction or lookup call), `depth`, `entry`, `region`; `unresolved_lookups`, `truncated` |
| `find_value` | `op` (required), `width` (`byte` or `word`, with `start`; default word), `signed` (with `start`), `value`, `tolerance`, `range` | `op`, `step`, `width`, `count`, `candidates`: `addr`, `value`, `name`, `at` (what the region map says the address is) |
| `callgraph` | `addr` (required: a function entry), `depth` (default 2) | `entry`, `depth`, `nodes`: `entry`, `level`, `lookup`, `instructions`, `context`, `entry_executed`; `edges`: `from`, `to`, `sites`; `truncated` |

```json
{"cmd":"slice","addr":"0x029A"}
{"ok":true,"cmd":"slice","addr":"0x029A","len":2,"instructions":1072,"code":[...],"ram_bytes":89,"ram":["ram.ctntmr",...,"ram.saftot"],"entries":["function.adapt_load_scale",...,"table.spark_base",...],"calibration":[...,{"addr":"0x9574","via":"table","at":"0x573E","depth":11,"entry":"table.spark_base","region":"table.spark_base row 0 col 0"},...],"unresolved_lookups":["0x49E2","0x49F5","0x5876","0x5A77","0x5B6A","0x5D14"],"truncated":false}
{"cmd":"set_pip_rpm","rpm":1000}
{"cmd":"run","seconds":1.5}
{"cmd":"find_value","op":"start"}
{"ok":true,"cmd":"find_value","op":"start","step":1,"width":"word","count":4084,"candidates":[...]}
{"cmd":"set_pip_rpm","rpm":2000}
{"cmd":"run","seconds":1.5}
{"cmd":"find_value","op":"ratio","value":2.0,"tolerance":0.03}
{"ok":true,"cmd":"find_value","op":"ratio","step":2,"width":"word","count":15,"candidates":[{"addr":"0x00AE","value":8000,"name":"ram.rpmx4","at":"ram.rpmx4"},...]}
{"cmd":"set_pip_rpm","rpm":1000}
{"cmd":"run","seconds":1.5}
{"cmd":"find_value","op":"ratio","value":0.5,"tolerance":0.03}
{"ok":true,"cmd":"find_value","op":"ratio","step":3,"width":"word","count":4,"candidates":[{"addr":"0x00AE","value":4000,"name":"ram.rpmx4","at":"ram.rpmx4"},{"addr":"0x00C6",...},{"addr":"0x0162",...},{"addr":"0x029E",...}]}
{"cmd":"callgraph","addr":"8:0x271D","depth":1}
{"ok":true,"cmd":"callgraph","entry":"8:0x271D","depth":1,"nodes":[{"entry":"0:0x7107","level":-1,...},...,{"entry":"8:0x271D","level":0,"lookup":"word function","instructions":32,...},{"entry":"8:0x276E","level":1,...},...],"edges":[...],"truncated":false}
```

The A9L lines find Rpmx4 from two RPM settings; the last line is RUTH (8065), whose word-curve entry 8:271D has 81 callers in banks 0, 8 and 9.

### Debugging: break, unbreak, watch, unwatch, break_on, breakpoints, step, step_over, step_out, run_to, stack, eval, last_writer, debug_log, track_writes

The debugger (`src/debug.rs`, `docs/plans/analysis-workbench.md` phase DBG1), the same one the UI runs on. Any 8061 or 8065 image, with or without a ledger (`ram.<id>` and `scalar.<id>` need one). Breakpoints and the like are tool settings, not machine state: a snapshot does not carry them, but the command log does, so a replay sets them again.

- **`run` stops** at a breakpoint (before the instruction), a watchpoint (after the instruction that made the access) or an interrupt entry chosen with `break_on`, and also at an illegal opcode or a watchdog reset if `break_on` says so (both on by default). Its response then has a `stop` (below) and the machine rests where it stopped. With none of these set, `run` runs as it always has. A run that starts where the machine came to rest after a stop or a step runs that instruction instead of stopping on it again; `load`, `reset`, `key_cycle` and `restore` forget where that was. Routines and DCL exchanges ignore breakpoints.
- **Locations.** On an 8065 a code address names its bank (`8:0xE98F`; an unbanked one means the boot bank, as in the ledger), and a breakpoint matches the fetch bank as well as the address. A data address below 0x2000 is unbanked; at 0x2000 or above it names the bank the access goes to (the instruction's ROMBANK prefix bank, else the data bank), and a range does not cross 0x2000.
- **Expressions** (`condition`, `log` parts, `eval`): numbers (`1500`, `0x29A`, `12.5`); registers `R30` (word) and `R30.b` (byte); `pc`, `bank` (the fetch bank), `sp`, `psw`, `psw.z` `psw.n` `psw.v` `psw.vt` `psw.c` `psw.st` `psw.i`; memory `byte[a]`, `sbyte[a]`, `word[a]`, `sword[a]` (on an 8065, at 0x2000 or above in the data bank); the strategy's ledger `ram.<id>` (in its units) and `ram.<id>.raw`, `scalar.<id>` and `scalar.<id>.raw`; `t` (emulated seconds) and `states`; operators `|| && == != < <= > >= | ^ & << >> + - * / %`, unary `- ! ~`, parentheses. A condition holds when its value is not 0. A name the ledger lacks is refused when the point is set. An expression is at most 1024 characters and 64 levels deep.
- **Step over** a `call` or `scall` stops after the first `ret`/`reti` that leaves the stack pointer at or above where it was (so inline arguments, a `rombank n; call` into another bank and routines that drop their own return address are handled); any other instruction is a single step. **Step out** stops after the first `ret`/`reti` that leaves it above where it was.
- **The last writer** of each byte below 0x2000 is kept while a watchpoint is set, or after `track_writes` with `on: true`, by a tap on the bus that costs run speed (see the plan's "DBG1 as built"); it is not installed otherwise, and breakpoints and the steps need none. The record lasts until `track_writes` with `on: false`. The PC an interrupt entry pushes is written by the vector's cell (`interrupt entry (vector 0x2012)`).

| Request | Fields | Returns |
|---|---|---|
| `break` | `addr` (required), `condition`, `log` (text with `{expression}` parts: a log point, which writes a line and goes on), `temporary` (removed when it stops a run), `ignore` (passes to let by) | the breakpoint: `addr`, `condition`, `log`, `temporary`, `ignore`, `hits` |
| `unbreak` | `addr` (default: all) | `removed` |
| `watch` | `addr` (required), `len` (default 1), `on` (`write` default, `change`, `read`, `access`), `condition` | the watchpoint: `addr`, `len`, `on`, `condition`, `hits` |
| `unwatch` | `addr` (default: all) | `removed` |
| `break_on` | `illegal`, `watchdog`, `interrupts` (interrupt numbers, 0-7 on an 8061 and 0-39 on an 8065, interrupt n's cell being 0x2010 + 2n; `[]` for none) | as `breakpoints` |
| `breakpoints` | none | `breakpoints`, `watchpoints`, `break_on` |
| `step` | `count` (default 1, at most 100000) | as `run`, plus `next` (the instruction now at PC) |
| `step_over`, `step_out` | `max_seconds` (default 10) | as `run` |
| `run_to` | `addr` (required), `max_seconds` (default 10) | as `run` |
| `stack` | none | `pc`, `sp`, `functions` holding PC, `frames` innermost first: `slot`, `ret`, `call`, `target`, `caller` (a return address the code pushed as a constant has no `call`). From the program database: words on the stack that are return addresses of its calls or addresses it pushes |
| `eval` | `expr` (required) | `expr`, `value` |
| `last_writer` | `addr` (required, below 0x2000), `len` (1-256) | `writes`: `addr`, `pc` (null if nothing wrote it since the record started), `time_s`, `instruction`, `functions` |
| `debug_log` | `last` | `count`, `dropped`, `lines`: `addr`, `time_s`, `text` |
| `track_writes` | `on` (required) | `on`; `false` drops the record |

A `stop` is `{"kind", "text", ...}`: `breakpoint` (`addr`), `watchpoint` (`addr`, `write`, `old`, `new`, `by`: the instruction), `illegal` (`addr`, `opcode`), `watchdog` (`addr`), `interrupt` (`source`, `vector`, `from`), `returned`, `reached` (`addr`), `condition_error` (`addr`, `error`), `unpowered`. A run that wrote debug log lines has `logged`.

```json
{"cmd":"plant","plant":"engine"}
{"cmd":"engine","mode":"crank","temperature":85}
{"cmd":"run","seconds":3}
{"cmd":"watch","addr":"0x029A","len":2,"on":"write"}
{"cmd":"run","seconds":1}
{"ok":true,"cmd":"run","instructions":3215,...,"pc":"0x2ACC","stop":{"kind":"watchpoint","text":"Write of 029A at 2AC8","addr":"0x029A","write":true,"old":87,"new":88,"by":"0x2AC8"}}
{"cmd":"last_writer","addr":"0x029A"}
{"ok":true,"cmd":"last_writer","addr":"0x029A","len":1,"writes":[{"addr":"0x029A","pc":"0x2AC8","time_s":3.0046388,"instruction":"stw   R54,[R74+1c]","functions":["0x2A4C"]}]}
{"cmd":"stack"}
{"ok":true,"cmd":"stack","pc":"0x2ACC","sp":"0x0068","functions":["0x2A4C"],"frames":[{"slot":"0x0068","ret":"0x29C8","call":"0x29C6","target":"0x2A4C","caller":["0x27CA"]},...]}
{"cmd":"step_out"}
{"ok":true,"cmd":"step_out","instructions":122,...,"pc":"0x29C8","stop":{"kind":"returned","text":"Returned"}}
{"cmd":"unwatch"}
{"cmd":"break","addr":"0x2AC8","log":"saftot {ram.saftot} deg, R54={R54}"}
{"cmd":"run","seconds":0.2}
{"ok":true,"cmd":"run",...,"logged":10}
{"cmd":"debug_log","last":1}
{"ok":true,"cmd":"debug_log","count":10,"dropped":0,"lines":[{"addr":"0x2AC8","time_s":3.1959978,"text":"saftot 23 deg, R54=92"}]}
```

On RUTH (8065), a breakpoint in task 54 and a watchpoint on the runner state:

```json
{"cmd":"break","addr":"8:0xE98F"}
{"cmd":"run","seconds":1}
{"ok":true,"cmd":"run",...,"pc":"8:0xE98F","stop":{"kind":"breakpoint","text":"Breakpoint at 8:E98F","addr":"8:0xE98F"}}
{"cmd":"watch","addr":"0x15C0","on":"write"}
{"ok":true,"cmd":"run",...,"pc":"8:0xECE3","stop":{"kind":"watchpoint","text":"Write of 15C0 at 8:ECDF","addr":"0x15C0","write":true,"old":0,"new":0,"by":"8:0xECDF"}}
```

### Hex workspace: regions, inspect, bookmark, unbookmark, bookmarks, notes, track_reads, read_heat, data_info, find, checksum

The hex workspace's commands (`docs/plans/analysis-workbench.md` Part 5, HX1 and HX2), the same the UI's Hex window runs on. Any 8061 or 8065 image; a verified ledger adds its entries. Addresses are banked on an 8065 as in the debugger (`1:0x2362`; below 0x2000 unbanked), and a range stays in one bank.

- **The region map** (`src/regions.rs`) says what every byte is: a ledger entry (`table`, `curve`, `scalar`, `flag`, `ram`, with the table's column count or a curve's pair size as its layout), a lookup a run recorded, or what the program database says (`code`, `args` after a call, `jump cell`, `vector`, `header`), else `fill` (long runs of 00 or FF; on an 8061 also repeating blocks above the checksum range) or `data`; below 0x2000 `sfr`, `register`, `zero register` or `memory`.
- **Bookmarks** are the strategy's notes, not its definition: nothing is gated on them. A front end keeps them in `notes.toml` beside the ledger file, else in its notes folder as `<strategy key>.toml` (`EEC_NOTES_DIR` overrides it); `notes` gives the text to save and takes one to load (at most 1 MiB and 10000 bookmarks; notes for another strategy are refused).
- **Read heat** counts the data reads of every location while `track_reads` is on (instruction fetches are not counted), kept by the session between runs and outside machine state: a snapshot does not carry it, and a load starts it again at zero. It costs run speed while on (the plan's "HX2 on main"). A census does not count heat.
- **Checksum** follows the image's own rule: on an 8061 the `2000, end` table found at load (A9L: 0x786A, 0x2000-0x9FFF), on an 8065 the sum loops in its code (`image::code_checksum`, each over one bank's range). The sum is of the ROM as it is now, edits included; `fix` is what to add to any one summed word to make it 0 (`fix_checksum` writes it on an 8065).

| Request | Fields | Returns |
|---|---|---|
| `regions` | `lo`, `hi` (required, one bank) | `count`, `regions`: `lo`, `hi`, `len`, `kind`, `entry`, `name`, `ledger`, `layout` (`cols`, `pair_bytes` or `element_bytes`) |
| `inspect` | `addr` (required) | `addr`, `u8`, `s8`, `binary`, `u16`, `s16` (this byte and the next, low first), `region`, `at` (`table.spark_base row 1 col 2`), `value` (in the entry's units, when the ledger gives a scale), `instruction` (starting there), `bookmarks`, `last_writer` (while the tap keeps writers), `reads` (while read heat is on) |
| `bookmark` | `name`, `addr` (required), `len` (default 1), `id` (default from the name), `comment`, `color`, `this_calibration` | the bookmark |
| `unbookmark` | `id` (required) | `removed` |
| `bookmarks` | none | `bookmarks` |
| `notes` | `text` (replaces the notes) | `text`, `bookmarks` (the count) |
| `track_reads` | `on` (required) | `on`; `false` drops the counts |
| `read_heat` | `lo` and `hi` (default everywhere), `undefined` (only the runs no ledger entry defines), `limit` (default 500, at most 20000) | `reads`, `bytes_read`, `in_entries`, `undefined_bytes`, `undefined_runs`, `count`, `more`, `runs`: `lo`, `hi`, `len`, `reads`, `kind`, `entry` |
| `data_info` | `lo`, `hi` (required, one bank), `window` (default from the length; at most 4096 windows) | `entropy` (bits per byte), `window`, `heat`, `histogram` (256 counts), `windows`: `lo`, `hi`, `entropy`, `class` (the kind most bytes are), `classes`, `reads`, `read_bytes` |
| `find` | one of `bytes` (`"12 ?? 3f"`), `value` (with `scale`, default 1, `width` 1 or 2, `signed`), `text` (ASCII), `code` (instruction text, `*` for any run, case-insensitive); `lo` and `hi` (default the image), `limit` (default 500, at most 20000) | `raw` (for a value), `count`, `more`, `found`: `addr`, `len`, `text`, `kind`, `entry` |
| `checksum` | `lo` and `hi` (a range to sum) | `edits`, `verdict`, `sha256` (the file: as loaded, or as last saved), `sha256_now`, `rule` (`table`, `code` or null), `ranges`, `sum`, `holds`, `fix`, `sum_at_load`, `table` (an 8061's), `selection`: `word_sum`, `byte_sum` |

```json
{"cmd":"inspect","addr":"0x9580"}
{"ok":true,"cmd":"inspect","addr":"0x9580","u8":112,"s8":112,"binary":"01110000","u16":31856,"s16":31856,"region":{"lo":"0x9574","hi":"0x95C3","len":80,"kind":"table","entry":"table.spark_base","name":"Base part-throttle spark","ledger":true,"layout":{"cols":10}},"at":"table.spark_base row 1 col 2","value":28.0,"instruction":null,"bookmarks":[]}
{"cmd":"poke_cal","addr":"0x9580","bytes":[127]}
{"cmd":"checksum"}
{"ok":true,"cmd":"checksum","edits":1,...,"rule":"table","ranges":[{"lo":"0x2000","hi":"0x9FFF"}],"sum":"0x000F","holds":false,"fix":"0xFFF1","sum_at_load":"0x0000","table":"0x786A"}
{"cmd":"find","code":"ad3w *,Rf6,4e"}
{"ok":true,"cmd":"find","raw":null,"count":1,"more":false,"found":[{"addr":"0x6350","len":4,"text":"ad3w  R30,Rf6,4e","kind":"code","entry":null}]}
{"cmd":"find","value":650,"scale":0.25,"width":2,"lo":"0x8000","hi":"0x9FFF"}
{"cmd":"track_reads","on":true}
{"cmd":"plant","plant":"engine"}
{"cmd":"routine","builtin":"city-drive"}
{"cmd":"read_heat","lo":"0x2000","hi":"0xFFFF","undefined":true}
```

On RUTH (8065), the background task table (jump cells its dispatch reads as data) and the instruction that indexes it:

```json
{"cmd":"regions","lo":"1:0x84A0","hi":"1:0x84C0"}
{"ok":true,"cmd":"regions","count":2,"regions":[{"lo":"1:0x8394","hi":"1:0x84B1","len":286,"kind":"data",...},{"lo":"1:0x84B2","hi":"1:0x857D","len":204,"kind":"jump cell",...}]}
{"cmd":"find","code":"84b2"}
{"ok":true,"cmd":"find",...,"found":[{"addr":"8:0x24F1","len":4,"text":"ad2w  R34,84b2","kind":"code","entry":null}]}
```

### Defining a strategy: census, probe, sweep, axis

The definition loop as commands (`src/census.rs`, `docs/plans/analysis-workbench.md` phase LW1): what the hand-made censuses of A9L, T4J1 and VET1 did with Python scripts (`research/05-hardware-io/*-definition/probes/`).

- **`census`** runs seven conditions on the bench with raw inputs, as `gen.py` did: `koeo` (5 s), `crank` (200 RPM), `idle` (800 RPM), `part` (2500 RPM, TP 380, MAF 230), `wot` (2500 then 4500 RPM, TP 920), `decel` (part load, then TP 180, MAF 60) and `cold` (ECT 820, ACT 780). With `plant: "engine"` (needs an engine profile), eleven conditions run on the engine simulator instead: `engine-crank`, `engine-idle`, `engine-idle-gear` (650 RPM held in first), `engine-part` (2500 RPM held, 25 % throttle), `engine-purge` (the same for 240 s: canister purge starts minutes after a start), `engine-wot`, `engine-decel`, `engine-cold` (a -7 °C start), `engine-drive` (the `city-drive` routine), `self-test` (`koeo`) and `engine-koer` (`koer`). `plant: "both"` runs all eighteen. Each runs in a session of its own on the loaded image and its edits (so a `poke_cal` that opens a calibration gate applies), and the session is left as it was; with `heat: true` each condition counts its data reads (`track_reads`) and the counts are added to the session's read heat (`read_heat`), so the Hex window's heat strip shows what the conditions read. A lookup belongs to a condition when its read count rises during the condition (not its setup). Every lookup call site the program database lists that no run returned through is a gated row; its table or curve address comes from a rule (`base+constant`: an `ad3w Rx,Rfn,#k` before the call; `inline base word`: the word after the call, Rf0 + 2 × bits 15-13, plus bits 12-0) that is used for a stub only when it gave the recorded address for every read lookup through that stub (or, for a stub no run used, every stub of the same kind and argument count). A gated call no verified rule decodes is a row with its call site and no address.
- **8065 images:** lookups, stubs and call sites are banked (`1:0x249A`, `8:0x26AA`, `0:0x667E`). The bench conditions drive raw A/D inputs, which an 8065 reads through its external converter, so on an 8065 the census asks for `plant: "engine"`. A lookup entry that pushes before the routine's hook (RUTH's `pushp` entries) leaves the caller's return address under the top of the stack; the census takes it from there when it is a lookup call's return address. Each return address is recorded with the bank it returns into: the program bank the lookup ran in for the top of the stack, and for a word under the PSW image a `pushp` entry left, that image's MB field (a `rombank n; call` changes MB only after the entry's `pushp`), and it is matched to a call in that bank. `lookup_details` and `axis` take their call sites from the same rule and decode them in their bank.
- **Wiring:** which A/D channel is VPWR, MAF, TP, ECT, ACT and EGO, and which HSI pin is BP and VSS, comes from the ledger's `[signals]`; give `wiring` for an image with no ledger, or a ledger with no `[signals]` (T4J1's channels: `{"vpwr":2,"maf":6,"tp":7,"ect":8,"act":9,"ego":11,"pips_per_rev":3,"bp":2,"vss":5}`).
- **`probe`** runs `seconds` from the machine as it is, then again from the same state after the `change` requests, and gives each `watch` expression in both runs and the difference; **`sweep`** steps an A/D channel and fits each watch expression to a line. Both leave the machine as they found it (state, edits, coverage).
- **`axis`** finds the curves that feed a table's row and column positions (the argument's source; or, when the position is read from RAM, the curves whose results the code stores there, chosen by which gives the position now) and inverts them at each whole row and column, in the curve's ledger units when it has an entry. `ambiguous` is true when another candidate gives the same position now (a probe of the curve would settle it).

| Request | Fields | Returns |
|---|---|---|
| `census` | `wiring`, `conditions` (default all of the plant's), `plant` (`bench`, `engine` or `both`; default `bench`), `heat` (default false) | `strategy`, `plant`, `heat_bytes` (with `heat`: bytes the conditions read), `conditions`, `read`, `gated`, `gated_unknown_address`, `rules` (`rule`, `stub`, `matches`, `mismatches`, `used`), `rows` (`addr`, `kind`, `dims`, `entry`, `read`, `conditions`, `returns`, `stubs`, `region` such as `Rf4+0x1E6`, `count`, `stores`, `call_sites`, `reason`), and `tsv`: the rows in the hand-made census.tsv columns plus `call_sites` (`hint` and `batch` left empty for the author) |
| `probe` | `change` (requests: `poke_cal`, `set_ad`, `set_ext`, `set_hsi`, `set_pip_rpm`, `set_hsi_wave`, `set_hsi_pulse`, `write_ram`, `engine`), `watch` (expressions), `seconds` (default 2) | `watch`: `expr`, `base`, `changed`, `delta` |
| `sweep` | `channel`, `from`, `to` (counts), `steps` (default 8), `watch`, `seconds` per step (default 1) | `counts`, `fits`: `expr`, `values`, `slope`, `intercept`, `max_residual` |
| `axis` | `addr` (a table read since the load; `bank:addr` on an 8065) | `rows`, `cols`, `axes`: `axis` (`row`, `column`), `normaliser`, `entry`, `candidates`, `ambiguous`, `y_per_index`, `position`, `normaliser_now`, `breakpoints_raw`, `breakpoints` (in the curve's units) |

```json
{"cmd":"census","wiring":{"vpwr":2,"maf":6,"tp":7,"ect":8,"act":9,"ego":11,"pips_per_rev":3,"bp":2,"vss":5}}
{"ok":true,"cmd":"census","strategy":"v3-e708e5b1cf7b8d36",...,"read":142,"gated":76,"gated_unknown_address":12,"rules":[{"rule":"base+constant","stub":"0x75FD","matches":14,"mismatches":0,"used":true},...],"rows":[...],"tsv":"address\tkind\tdims\tentry\tread\t..."}
{"cmd":"probe","change":[{"cmd":"poke_cal","addr":"0x9574","bytes":"..."},{"cmd":"poke_cal","addr":"0x95C4","bytes":"..."}],"watch":["ram.saftot","sword[0x29A]"],"seconds":1}
{"ok":true,"cmd":"probe","seconds":1.0,"watch":[{"expr":"ram.saftot","base":37.5,"changed":38.5,"delta":1.0},{"expr":"sword[0x29A]","base":150.0,"changed":154.0,"delta":4.0}]}
{"cmd":"axis","addr":"0x9574"}
{"ok":true,"cmd":"axis","addr":"0x9574","rows":8,"cols":10,"axes":[{"axis":"row","normaliser":"0x8CB2","candidates":["0x8CB2","0x8CFA"],"ambiguous":true,...,"breakpoints":[0.05,0.1,0.2,0.3,0.4,0.5,0.6,0.75]},{"axis":"column","normaliser":"0x8CDE","entry":"function.rpm_scale",...,"breakpoints":[500.0,700.0,900.0,1100.0,1300.0,1500.0,2000.0,2500.0,3000.0,4000.0]}]}

{"cmd":"census","plant":"engine","conditions":["engine-idle","engine-part"]}
{"ok":true,"cmd":"census","strategy":"v4-66746242c7de2640","plant":"engine","conditions":["engine-idle","engine-part"],"read":260,"gated":158,"gated_unknown_address":39,"rules":[{"rule":"inline base word","stub":"8:0x26AA","matches":20,"mismatches":0,"used":true},...,{"rule":"inline base word","stub":"8:0x271D","matches":92,"mismatches":0,"used":true},...],...}
```

The last two lines are RUTH (8065): every lookup read is in data bank 1 and is named by its ledger.

### Writing the ledger: draft, define, evidence, reverify

The ledger draft (`src/draft.rs`, `src/ledger_edit.rs`, `docs/plans/analysis-workbench.md` phase LW2): what was done by hand-editing `ledger.toml`, as commands. A draft is a ledger file and its edits; it writes only that file (the image's ledger, the strategy ledger an extends ledger names, or the file `path` names) and evidence logs in `evidence/` beside it. It needs no image (except `define_lookup` and measured evidence), stays open across loads, and is logged so a replay rebuilds it (except `draft_write`, and `attach_evidence` with `measured`, whose probe is not logged; the evidence keeps its own log).

- **Checked as it is made.** After every edit the whole draft is loaded as a ledger (the same loader the registry uses). An edit that adds a problem other than a missing key is refused and the draft stays as it was: an unknown key, a value of the wrong type, a reference to no entry, an entry something else needs (an axis a table uses, RAM a profile reads, the curve a capability needs). Missing keys are allowed while an entry is being written, and listed in `problems`; `draft_write` is refused until there are none.
- **Label rules.** Raising a label to FACT (the entry's, or a field's in `field_labels`) needs evidence on the entry of kind `rom`, `listing`, `static`, `lookup`, `probe`, `dynamic` or `test`; `research` and `xdf` evidence supports INFERENCE only. Labels the file already has are not re-judged.
- **In place.** The file is rewritten line by line: a key that did not change keeps its bytes, comments and alignment; a changed key keeps its `key   = ` prefix; a new key goes where its kind's key order puts it, aligned with its neighbours; a new entry goes after the last entry of its kind. Every GUFB, T4J1, VET1 and RUTH entry changed or dropped and then defined again from its values gives the file byte for byte (`tests/ledger_draft.rs`).
- **`define_lookup`** starts an entry from the run's lookup record (as `lookup_details` gives it): the address (banked on an 8065, `1:0x2182`; a bank the run did not read it in is refused), the call sites the run returned to (`0:0x9A4E`), and for a curve the width, input sign, output sign when the search showed it, and the ROM pairs, labelled FACT in `field_labels` by `lookup` evidence; the entry's own label is UNKNOWN. A table gets two axis entries to fill (`<id>_rows`, `<id>_cols`). The id defaults to `t_<addr>` or `f_<addr>` (ledger-format §2.1). Refused when the ledger or the draft already defines the address.
- **Measured evidence.** `attach_evidence` with `measured: true` takes the last `probe`, `sweep` or `axis` since the load, which must have run on the ledger's reference member: its command log (the session's state-changing commands since the load, without `load` and the draft's own, then the measuring request) is written with the ledger to `evidence/<kind>-<id>-<n>.jsonl` beside it, and the evidence gets `log`, `result` and `expect` (the result as `reverify` writes it, for example `probe: ram.saftot 37.25 -> 38.25 (1)`: base, changed and the difference). With `field`, FACT-kind evidence labels that field FACT (for the reference member, which the run used).
- **`reverify`** re-checks a ledger against its reference member: the image's size and hash; every curve's `reference` pairs as the lookup reads them (in its bank on an 8065) (and that the lookup stops at the last); every scalar's and flag's `reference`; every table inside the image; and every evidence `log` replayed in a fresh session on the image (each log once, in parallel), the last response compared with `expect` where the evidence has one. A hand-written log with no `expect` passes when it replays without an error; a relative `log` is found beside the ledger, or for an older ledger in the nearest folder above that has it. On an open draft, logs not yet written are replayed from the draft. The image is the reference member's file beside the ledger, read as it is (not the session's machine, which may carry a PATS route's patches). GUFB: 247 checks with its 28 probe logs, about 70 s; T4J1 134, VET1 99, RUTH 646 (they have no logs).

| Request | Fields | Returns |
|---|---|---|
| `draft_open` | `path` (a `ledger.toml`; default the ledger verified for the loaded image) | the status: `source`, `file`, `changes` (`entry`, `change`: new, changed, dropped), `valid`, `missing`, `problems` (`field`, `reason`), `logs` |
| `draft` | `entry` (optional `kind.id`) | the status, and with `entry` its keys as the draft has them |
| `define` | `entry` (`kind.id`: axis, table, function, scalar, flag, ram, relation, members), `fields` (object; null removes a key), `replace` (default false) | the status |
| `define_lookup` | `addr` (`bank:addr` on an 8065), `kind`, `id` | `entry` and the status |
| `set_label` | `entry`, `field` (optional), `label` (FACT, INFERENCE, UNKNOWN; for a field FACT or INFERENCE, absent to remove) | the status |
| `attach_evidence` | `entry`, `kind`, `src`, `label`, `result`, `field`, `measured` | the status |
| `drop_entry` | `entry` | the status |
| `draft_diff` | | `changes`, `diff` (unified hunks against the file, the file's line numbers) |
| `draft_write` | `path` (default the opened file) | `written` (the ledger and logs), and the status of the draft, which starts afresh from what was written |
| `draft_discard` | | `discarded`, `changes` |
| `reverify` | `path` (default the draft, else the image's ledger), `logs` (default true), `entries` (default all) | `ledger`, `member`, `checks`, `logs_replayed`, `passed`, `failed` and `all` (`entry`, `check`: size, sha256, reference, inside, log, expect; `ok`, `detail`) |

```json
{"cmd":"draft_open"}
{"ok":true,"cmd":"draft_open","source":".../GUFB/ledger.toml","file":".../GUFB/ledger.toml","changes":[],"valid":true,"missing":0,"problems":[],"logs":[]}
{"cmd":"probe","change":[{"cmd":"poke_cal","addr":"0x9574","bytes":"..."},{"cmd":"poke_cal","addr":"0x95C4","bytes":"..."}],"watch":["ram.saftot"],"seconds":1}
{"ok":true,"cmd":"probe","seconds":1.0,"watch":[{"expr":"ram.saftot","base":37.25,"changed":38.25,"delta":1.0}]}
{"cmd":"attach_evidence","entry":"table.spark_base","kind":"probe","field":"scale","measured":true}
{"ok":true,"cmd":"attach_evidence",...,"changes":[{"entry":"table.spark_base","change":"changed"}],"valid":true,"missing":0,"problems":[],"logs":["evidence/table-spark_base-1.jsonl"]}
{"cmd":"draft_diff"}
{"ok":true,"cmd":"draft_diff","changes":[...],"diff":"--- .../GUFB/ledger.toml\n+++ .../GUFB/ledger.toml (draft)\n@@ -364,3 +364,7 @@\n label     = \"FACT\"\n+field_labels = { scale = \"FACT\" }\n src       = \"a9l-tables-and-idle.md:54 ...\"\n+evidence  = [\n+  { kind = \"probe\", src = \"probe on openeec-a9l (A9L.bin)\", label = \"FACT\", log = \"evidence/table-spark_base-1.jsonl\", result = \"probe: ram.saftot 37.25 -> 38.25 (1)\", expect = \"probe: ram.saftot 37.25 -> 38.25 (1)\" },\n+]\n \n"}
{"cmd":"reverify","entries":["table.spark_base"]}
{"ok":true,"cmd":"reverify","ledger":".../GUFB/ledger.toml","member":"openeec-a9l","checks":2,"logs_replayed":1,"passed":true,"failed":[],"all":[{"entry":"table.spark_base","check":"inside","ok":true,"detail":"0x9574..0x95C3"},{"entry":"table.spark_base","check":"expect","ok":true,"detail":"evidence/table-spark_base-1.jsonl: probe: ram.saftot 37.25 -> 38.25 (1)"}]}
```

The probe ran after a warm start held at 2500 RPM and 20 % throttle (the `engine` and `run` requests before it are in the log the evidence keeps).
### readings

Also accepted as `a9l_readings` (its earlier name); the response echoes the name sent.

The strategy's own view of the engine, read from its RAM through the dashboard profile (needs one).
The GUFB (A9L) entries and their scalings are in its ledger, from the research corpus
(`research/05-hardware-io/engine-sim-a9l.md`).

| Response field | Meaning |
|---|---|
| `rpm` | Rpmx4 / 4 |
| `cranking`, `underspeed`, `synced` | status flags |
| `fuel_in_sync` | status flag; `null` when the profile maps no sequential-fuel flag (ANY1) |
| `ect_f`, `act_f` | °F |
| `vbat` | volts |
| `bp_inhg` | INFERENCE on the unit |
| `maf` | ROM airflow units |
| `spark_adv` | Saftot, ° BTDC |
| `pw_ms` | bank 1 pulse width including the offset |
| `lambse1` | desired air-fuel ratio relative to stoichiometric |
| `closed_loop` | the strategy is in closed loop (ANY1: the inverse of its open-loop flag) |
| `load` | fraction of a full cylinder |
| `lugtmr` | the load-management spark blend, 0-32 |
| `map_inhg`, `boost_duty` | the module's own manifold pressure (inHg) and boost solenoid duty (percent, its RAM word, not the pin the plant measures: `engine_status`' `boost_duty`), where its profile maps them (`[readings] map` and `boost_duty`, ANTI's boost loop); `null` otherwise |

```json
{"cmd":"readings"}
{"ok":true,"cmd":"readings","rpm":1498.0,"cranking":false,"underspeed":false,"synced":true,"fuel_in_sync":true,"ect_f":186.0,"act_f":178.0,"vbat":14.1875,"bp_inhg":30.0,"maf":89,"spark_adv":15.0,"pw_ms":3.1704,"lambse1":0.815,"closed_loop":false,"load":0.1027,"lugtmr":0,"map_inhg":null,"boost_duty":null,"ratio_learning":null}
```

`ratio_learning` is what the strategy has learned of its automatic's ratios, where its
`[readings]` declares `gear_ratios` (ledger-format §4.13): `{"gears":[...],"factor":...,"kept":...}`,
each gear's learned ratio 1st first and null until learned. On EXIT after a gentle drive:
`{"gears":[null,null,0.9527,0.9506],"factor":1.0,"kept":false}`.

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
`sti ground`, `answer prompts`, `wait`, `expect codes`, `expect codes pass`, `expect phase`, `expect phases`) also run on the bench;
`key start` needs the engine plant, as `start` does. `answer prompts` (in the built-in `koeo`)
answers the self-test's prompt where the ledger declares one (`[self_test] prompt`): at the
prompt it works the declared control for its hold time, on the engine plant through the driver's
controls and on the bench by closing the switch input `[plant.inputs] switches` maps to it. `key off` and `key acc` need a key-cycle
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
| `builtin` | a built-in routine by name: `cold-start`, `city-drive`, `highway`, `wot-pull`, `koeo`, `koer`, `dyno-sweep`, `hot-restart`, `stall`, `edis-los`, `key-start`, `cold-start-key`, `flood-clear`, `scan-codes` |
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

### ledgers, ledger, ledger_write

These three are answered beside `help` (`help` lists them under `ledger_commands`).

`ledgers` loads strategy ledgers: every `<dir>/*/ledger.toml` (each folder
named after its strategy, with its `code.sig` unless the ledger declares no capability or only `dcl`). Since
EEC-V V3c a library holds no group files; `groups` lists only old `group.toml` files, which are never
matched. They replace the session's ledgers. `dir` resolves like `load` paths; `null` or no `dir` gives none.
It is allowed only before the first `load` (otherwise "load ledgers before the image"), and every
later `load` logs it first. A bad file refuses the whole request, listing every problem.
`eec-bench --ledgers DIR` sends it before anything else, with `DIR` made absolute so the log
replays from any directory. The default folder (above) is logged the same way, and no ledgers
(`--no-ledgers`, an empty `EEC_LEDGERS_DIR`, or no folder found) as `{"cmd":"ledgers","dir":null}`.

```json
{"cmd":"ledgers","dir":"."}
{"ok":true,"cmd":"ledgers","ledgers":[{"key":"v3-2c550ab8f545f046","strategy":"GUFB","source":"././GUFB/ledger.toml","origin":"library"}],"groups":[]}
```

`ledger` returns the ledger verified for the image's strategy: `key`, `strategy`, `short_name`,
`source`, `origin` (`library`: read from a ledger folder), `match` (as `info.definition_match`), `related` (the key of a related ledger,
else `null`), `member` (the ledger's member image with this calibration id, or `null`),
`capabilities`, `conflicts` (`[entry, text]` pairs) and `file`, the whole ledger file as a tree in
file order with addresses and `"a/b"` scales as written. With no verified ledger every field is
`null` except `match` and `related`, and `capabilities` is `[]`. When the verified ledger is a
stub (no definition), `match` and `related` come from the related search over the other ledgers,
so a patched A9L2 shows its stub's `key` and GUFB as `related`.

```json
{"cmd":"ledger"}
{"ok":true,"cmd":"ledger","key":"v3-2c550ab8f545f046","strategy":"GUFB","short_name":"A9L","source":"/.../research/09-calibrations/GUFB/ledger.toml","origin":"library","match":{"kind":"verified",...},"related":null,"member":"openeec-a9l","capabilities":["definition","cal","labels","key_cycle","self_test","dashboard","bench","engine","phase"],"conflicts":[["ram.fmem","ignition-switch.md section 1.2 names b6 Efm (ECT) and b7 Cfm; ..."],...],"file":{"schema":"ledger/1","identity":{...},...}}
```

`ledger_write` writes a ledger beside the loaded image's file (`docs/plans/ledger-format.md`
§14.12): `<stem>.ledger.toml` that extends the session's ledger for the image's strategy key, else
a base ledger computed from the image's bytes, with its `<stem>.code.sig` (an 8065 image too since
EEC-V V3c). `force_base: true` writes a base ledger even when the
strategy is known. The load path is resolved against the bench's base folder; the request is
refused when that file is gone or no longer holds the loaded bytes, when a ledger is already
beside the image (its own file, even one that does not match, or a `ledger.toml` there that
matches it, so a repository image is always refused; `info.ledger_state` is then `beside` or
`mismatch`), and for an 8061 image whose identity verdict is not ok. It never overwrites a
file and is not logged. The session goes on with the ledgers it has.

```json
{"cmd":"load","path":"/tmp/roms/A9X.bin"}
{"cmd":"ledger_write"}
{"ok":true,"cmd":"ledger_write","path":"/tmp/roms/A9X.ledger.toml","form":"base","origin":"written"}
```

`form` is `base`, `group` or `extends`; `origin` is always `written`.

### strategies, strategy

These two are answered beside `help` (`help` lists them under `strategy_commands`). They describe
the strategies of the session's ledgers (the default folder's, or those `ledgers` loaded), for a
strategy browser. They need no image, work before and after `load`, and are not logged.

Every fact in their responses (a vehicle, a year range, an ECU feature) is
`{"v", "label", "src", "note"}`. The label is FACT, INFERENCE, UNKNOWN or CONFLICT. A CONFLICT
`v` gives each side as `A [src] | B [src]`, an UNKNOWN fact has no `v`, and `src` names the
ledger's `[sources]` ids (`S-MS, S-CT`). A missing fact is `null`.

`strategies` takes no fields. It lists the ledgers in registry order, then any old EEC-V group files:

| Response field | Meaning |
|---|---|
| `key` | the strategy key (`v3-...`), or an old group file's id (`eecv-...`) |
| `form` | `ledger`, or `group` for an old EEC-V group file (never matched to an image) |
| `strategy`, `short_name` | the ledger's folder name and short name |
| `family` | `EEC-IV` or `EEC-V` |
| `source`, `origin` | where the file was read from, and how (`library`: from a ledger folder) |
| `capabilities` | as in `info` (`[]` for a stub or a group) |
| `members` | the number of member images |
| `summary` | a short vehicle text |
| `vehicle`, `years`, `cylinders`, `ignition` | facts |

`strategy` takes `key` (required): a strategy key or a group id. An unknown one is refused with
"no strategy <key> in the session's ledgers". It returns `key`, `form`, `strategy`, `short_name`,
`name`, `source`, `origin`, `capabilities`, `identity` (its label and source), `reference` (the
reference member, `null` for a group), `members` (each image with its catch code, path, size,
sha256, calibration id, fingerprint and labels; a group's have no calibration id or fingerprint),
`applications` (the vehicles: each with the member ids it covers, a summary and its facts:
`vehicle`, `years`, `market`, `engine_code`, `displacement`, `valves`, `aspiration`,
`transmission`, and `engine`, the id of an engine definition in `emulator/definitions/engines/`),
`features` (ECU facts: `processor`, `banks`, `checksum`, `box_code`, `cylinders`, `ignition`,
`fuel_metering`, `dcl`, `duce`, `pats`, and `injection`, `transmission_control` and `lookups`
where recorded), `catalogue` (the strategy's entry in `strategy-catalog.md`), `sources` (`[id,
citation]` pairs) and `conflicts` (as in `ledger`).

```json
{"cmd":"ledgers","dir":"../research/09-calibrations"}
{"ok":true,"cmd":"ledgers","ledgers":[{"key":"v3-2c550ab8f545f046","strategy":"GUFB","source":"./../research/09-calibrations/GUFB/ledger.toml","origin":"library"},...],"groups":[{"group":"eecv-CCAQA","strategy":"CCAQA","source":"./../research/09-calibrations/CCAQA/group.toml"},...]}
{"cmd":"strategies"}
{"ok":true,"cmd":"strategies","strategies":[{"key":"v3-2c550ab8f545f046","form":"ledger","strategy":"GUFB","short_name":"A9L","family":"EEC-IV","source":"./../research/09-calibrations/GUFB/ledger.toml","origin":"library","capabilities":["definition","cal","labels","key_cycle","self_test","dashboard","bench","engine","phase"],"members":10,"summary":"Mustang 5.0 Fox, MAF, manual","vehicle":{"v":"Ford Mustang 5.0 (Fox body), MAF, manual; X3Z is the 1993 Mustang Cobra","label":"FACT","src":"S-MS, S-MX, S-MC","note":null},"years":{"v":"88-93 [MX][MC] | 89-93 [CT][XA][RD] | 88-92 [T]","label":"CONFLICT","src":"S-MX, S-MC, S-CT, S-XA, S-RD, S-T","note":null},...},...]}
{"cmd":"strategy","key":"eecv-CCAQA"}
{"ok":true,"cmd":"strategy","key":"eecv-CCAQA","form":"group","strategy":"CCAQA","short_name":"CCAQA","name":null,...,"capabilities":[],"reference":null,"members":[{"id":"eecanalyzer-a4x2","catch":"A4X2","image":"roms/A4X2.BIN","size":114688,...,"calibration":null,...},...],"applications":[{"id":"all","members":["eecanalyzer-a4x2","eecanalyzer-vml0"],"summary":"'94-95 Mustang 3.8 / T-Bird 4.6",...}],...}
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
| `dcl_attach` | | Plugs the host into the CART the board carries from the load: the module runs on undisturbed, and the host hears the wire from then. The load fits the CART at the profile's page and leaves the profile's self-test line open (X1L HSI3 high; CBAZA A/D channel 11 at 1023 counts, where the input's power-on value, 512, reads as a request); `set_hsi` or `set_ad` before the first `run` sets it otherwise. Response `sti`: `{"input", "level", "request", "label"}`. `reset` keeps the link, and the host starts again with the module |
| `dcl_detach` | | Unplugs the host; the CART stays on the board. The machine runs on |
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
{"ok":true,"cmd":"dcl_attach","link":{"page":"0x0900","mode":"cart","ccr":0,"baud":2400,"host_baud":2400,"blocks":0,"frames":0,"uart_bytes":0},"sti":{"input":"HSI3","level":"high","request":false,"label":"FACT"},"time_s":0.0}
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

### scan_links, scan_state, scan_connect, scan_disconnect, scan_live, scan_codes, scan_clear, scan_freeze, scan_self_test, scan_stop

A scan tool on the strategy's links (`docs/plans/scan-tool.md`): the DCL link (`[dcl]`), the SCP
bus (`[machine.scp]`; live data and codes with `[scan]`) and the self-test connector (STI and
STO). Every command but `scan_links` and `scan_state` starts a job, runs the machine in 50 ms
slices until it ends (at most `max_s`, default 150 s; a repeating live list runs `max_s`, default
2 s, and goes on until `scan_stop`) and answers with the job's state. The `dcl_*` and `scp_*`
commands stay as they are.

| Command | Fields | What it does |
|---|---|---|
| `scan_links` | | `links`: `[{"link", "ops"}]`, each operation `true` or the reason it is refused; `plugged`, `connected` |
| `scan_state` | | `state` `idle`, `busy` (`op`, `since_s`), `done` (`result`) or `failed` (`message`); a streaming live list's `values` |
| `scan_connect` | `link` (`dcl`, `scp`, `self_test`) | Plugs in and connects: DCL the handshake, or the rate of frames already coming; SCP the tester on the bus |
| `scan_disconnect` | | Unplugs the tool |
| `scan_live` | `pids`, `repeat` | SCP: the supported-PID maps, then each PID, decoded with the ledger's PID file; DCL: the profile's PIDs. `values`: `[{"pid", "name", "raw", "readings", "time_s"}]` |
| `scan_codes` | `class` (`stored`, `pending`) | `codes`: `[{"code", "class", "raw", "text", "label"}]`, each with its description |
| `scan_clear` | | OBD-II mode 04, or the DCL profile's `clear` command |
| `scan_freeze` | | OBD-II mode 02, frame 00 |
| `scan_self_test` | `test` (`koeo`, `koer`) | SCP: the ledger's `[self_test.link]` requests; DCL: command 25. `codes` as `scan_codes` |
| `scan_stop` | | Ends the job under way |

RUTH, from `eec-bench --ledgers ../research/09-calibrations RUTH.bin` at key-on (lists shortened):

```json
{"cmd":"scan_connect","link":"scp"}
{"ok":true,"cmd":"scan_connect","state":"done","result":{"result":"connected","link":"scp","baud":null,"echo":null},"time_s":2.000001833333333}
{"cmd":"scan_live","pids":[12,5]}
{"ok":true,"cmd":"scan_live","state":"done","result":{"result":"live","values":[{"pid":5,"name":"Coolant temperature","raw":[72],"readings":[{"name":"Coolant temperature","value":32.0,"unit":"°C"}],"time_s":2.100525833333333},{"pid":12,"name":"Engine speed",...}],"unanswered":[]},"time_s":2.15}
{"cmd":"scan_codes"}
{"ok":true,"cmd":"scan_codes","state":"done","result":{"result":"codes","codes":[]},"time_s":2.3000016666666667}
```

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

The routine key-cycles, grounds STI, waits 57 s, checks for the pass code (`expect codes pass`:
the latest fast block, its separator aside, is all 11, or all 111 on a strategy with three-digit
codes) and opens STI again. A9L sends 11 10 11. ANY1.bin (58665f2f) passes on its bench the same
way, with 111 10 111: its bench holds A/C (HSI 4) low and drives the IDM heartbeat on HSI 7. GUM0,
HAG0 and NAP2 pass too; the four automatic members (KIP0, LAG0, M3Y, RAT1) send 629 and 566,
because their output check also tests TCC (HSO 1) and SS 3-4 (LSO 4), which the bench does not follow.

### Does a table cell move an output? (a probe)

```json
{"cmd":"plant","plant":"engine"}
{"cmd":"engine","hold":true,"temperature":88,"rpm":2000,"throttle":15}
{"cmd":"run","seconds":1}
{"cmd":"engine","mode":"crank"}
{"cmd":"run","seconds":9}
{"cmd":"snapshot","name":"base"}
{"cmd":"run","seconds":0.5}
{"cmd":"readings","id":"stock"}
{"cmd":"snapshot","name":"stock"}
{"cmd":"restore","name":"base"}
{"cmd":"lookups"}
{"cmd":"read","addr":"0x95F2","len":1}
{"cmd":"read","addr":"0x95FC","len":1}
{"cmd":"poke_cal","addr":"0x95F2","bytes":[136]}
{"cmd":"poke_cal","addr":"0x95FC","bytes":[108]}
{"cmd":"run","seconds":0.5}
{"cmd":"readings","id":"edited"}
{"cmd":"diff","a":"stock"}
```

The steps:

1. The engine is held at 2000 RPM with 15 % throttle. The stock readings show
   `"spark_adv":31.0`, `"load":0.418` and `"lugtmr":32`, which means the load-management spark table at 0x95C4 is
   in full use.
2. `lookups` shows that table read at row 4.16, column 6.0. The cells with weight are therefore
   row 4 and row 5 of column 6: 0x95C4 + 4×10 + 6 = 0x95F2 and 0x95FC, holding 132 and 104.
3. Add 4 to each cell. The edited readings then show `"spark_adv":32.0`, one degree more, which
   matches the research's "° = cell / 4" for this table.
4. `diff` lists the 86 RAM bytes that moved, among them Saftot (0x029A) going from 124 to 128.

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

### A base ledger for an unknown strategy

An image no ledger knows can be given a ledger of its own, then filled from runs. Load it from
its own folder (not the repository) and write the base ledger:

```json
{"cmd":"load","path":"/tmp/roms/A9X.bin"}
{"cmd":"ledger_write"}
```

The file holds the image's identity, its member entry, what the bytes show (`[features]`
processor, banks, checksum and `lookups`, the lookup routines found), an UNKNOWN vehicle, no
capability, and a commented list of the 2-D table calls the code reaches. Then run the image and
collect what it reads:

```json
{"cmd":"set_pip_rpm","rpm":1500,"pips_per_rev":4}
{"cmd":"run","seconds":5}
{"cmd":"undefined","details":true}
{"cmd":"lookup_details","addr":"0x9bf0"}
```

Each lookup's details carry its call sites, the argument sources and a ledger entry template.
To see what a cell drives, compare two runs from one snapshot, one with the cell poked:

```json
{"cmd":"snapshot","name":"a"}
{"cmd":"run","seconds":3}
{"cmd":"outputs","last":50}
{"cmd":"restore","name":"a"}
{"cmd":"poke_cal","addr":"0x9bf0","bytes":[128]}
{"cmd":"run","seconds":3}
{"cmd":"outputs","last":50}
```

Add the entries to the base ledger by hand, with their labels (`docs/plans/ledger-format.md`
§3, §4), and a capability to `[profile]` once its entries are there (§6). To use them in a
session, load the image again: a `load` reads the ledger beside the image first (see `load`).

## Limits

| | |
|---|---|
| one `run` | 3600 emulated seconds, or 2,000,000,000 instructions |
| `read`, `write_ram`, `poke_cal` | 4096 bytes |
| `disassemble` | 1000 instructions |
| `table_cells` | 64 × 64 |
| snapshots | 64 |
| routine | 3600 emulated seconds (default 1200); 100,000 steps after `repeat` |
| HSI generators | 10,000 Hz; square waves or explicit high/low widths; phase not settable |
| output history | the last 16,384 LSO changes and 16,384 HSO commands |
| command log | 100,000 commands |
