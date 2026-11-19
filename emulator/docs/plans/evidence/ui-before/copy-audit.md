# EEC-IV UI copy audit (Audit 1)

Repo: /Users/matthew/Development/Personal/EEC-IV-Stuff @ 6b0f05f, crate `emulator/ui` (eec-ui). Nothing in the repo was edited or built.

## Scope and rules used

- **Covered:** every literal or `format!` in `emulator/ui/src` that reaches the screen: `.child()` text, labels, tooltips, button text, placeholders, window titles, prompts, toasts, banners, status-line values, empty states, tab titles, table and column headers, label tables in `labels.rs`, and `routines.rs` TEMPLATE.
- **Also covered, in section A.2:** strings defined in `emulator/src` that render in this UI:
  - `tables.rs`: the definition source, `used_when`, axis and unit names
  - `routine.rs`: log lines, parse errors and end status (grouped where they need no change)
  - `engine.rs`: `Control::name` inside parse errors
  - `bus.rs`: the ROM load error
- **CLI text** (usage, `eprintln!`) is listed separately as class C and kept.
- **Excluded:**
  - doc and line comments
  - `#[cfg(test)]` code
  - element ids
  - key-binding strings and font names
  - `session.rs` names, which do not reach the UI
- **`theme::section()` upper-cases its argument**, so section titles render in caps. The table gives the source text.
- **Path rule:**
  - Repo or research paths never appear: cut them.
  - The user's own file (an opened ROM, a saved routine) may appear only on demand, in a tooltip. Messages show the file name.
- **Design read:** a dense native ECU debugger and tuning cockpit for experts. Density 9, motion 1, dark only.
  - The design-taste-frontend skill was loaded. By its own section 13 it is out of scope for dense product UI.
  - Only its copy rules were applied: the em/en-dash ban, rationed middle dots, no decorative dots, no micro-meta sentences, the copy self-audit, and one label per intent.

Severity:
- **high:** breaks a stated rule (future/past/known gaps, docs or paths, em-dash, tutorial paragraphs).
- **med:** explanatory text, duplication, or a terminology clash.
- **low:** casing, units, polish.

## Headline findings

1. **The A9L-only and known-gap notes should go.** Gate the feature by state instead (hide or disable) and say nothing. Affected lines:
   - `engine.rs:34,36`
   - `app.rs:489`
   - `instruments.rs:280,282`
   - `periph.rs:86,133,170,199`
   - `hsi_inputs.rs:77,109,110`
   - `machine.rs:391`
   - `labels.rs:33` "?"
   - `bus.rs:66` "not supported yet" (core)
2. **A research doc path is on screen.** "built in: research/05-hardware-io/a9l-tables-and-idle.md" is rendered at `instruments.rs:500`, from `emulator/src/tables.rs:642`.
   - A second research path sits in the no-ROM empty state ("Default looked for: .../research/09-calibrations/...") at `disasm.rs:84`.
   - Also `tables.rs` "research §6.2" and "the absolute scale is not traced".
3. **A code identifier is shown:** "(periph.hso_log)" at `bottom.rs:74`.
4. **Em-dash placeholders:** `instruments.rs:230,244` use "—". Everything else uses "-".
5. **Six different no-ROM empty states** say the same thing:
   - "No ROM loaded" (`toolbar.rs:21`, `disasm.rs:80`)
   - "No ROM loaded." (`instruments.rs:181`)
   - "No ROM" (`cpu.rs:23`, `bottom.rs:116`)
   - "Load a ROM to start" (`toolbar.rs:188`)
   - "No ROM: outputs, timer, ... once a ROM is loaded." (`periph.rs:30`)
   - "no ROM loaded" error banner, from Cmd-R with no ROM (`machine.rs:381` via `app.rs:418`)

   Use one: "No ROM". The disassembly centre gets a single "Open ROM" button.
6. **Tutorial paragraphs to cut:**
   - KOEO how-to (`periph.rs:94`)
   - PIP explainer (`hsi_inputs.rs:77`)
   - Plant explainers (`hsi_inputs.rs:108-110`)
   - Dyno/free-run explainers (`engine.rs:214,216`)
   - Volts formula (`periph.rs:72`)
   - Switch semantics (`hsi_inputs.rs:35`)
   - Legend sentences (`cpu.rs:111`, `instruments.rs:500`)
7. **Terminology drift.** Each pair or set names one concept (resolved in Part B):
   - Vehicle / plant / engine simulator / simulated engine
   - module / ECU / strategy / image / ROM
   - Coolant / ECT
   - Intake air / ACT
   - Airflow / MAF
   - Idle air / ISC
   - Inj. pulse / Injector PW
   - Volts / Battery
   - A/F / AFR
   - MPH / mph
   - WD / watchdog
   - KAM / Keep-Alive Memory
   - wanted / target
   - ended early / Aborted
   - Function / Curve
   - °C (controls) / °F (readouts)
8. **Casing drift.** Status and field labels are lower-case ("instructions", "master timer", "events fired"), while buttons and headings are sentence case. Errors mix "can't load", "Can't key cycle" and "Bad address". Column headers mix "pc"/"sp"/"psw" with "PC"/"SP"/"PSW".
9. **Contrast** (hard-coded colours, WCAG AA 4.5:1). Off-lamp text 0x4A4B52 on 0x0C0C0E is 2.25:1 and the unconfirmed badge 0x6A6B72 is 3.68:1. Chip-on (white on 0x2F6BFF) is exactly 4.50:1. Everything else checked passes. See Part D.

---

## Part A. Full string inventory

Verdicts: KEEP, CUT, SHORTEN, REWORD.

### A.1 emulator/ui/src

#### main.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 70 | Window title "EEC-IV Emulator" | KEEP | | - | |

#### app.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 212 | Placeholder "Go to (hex)" (disassembly) | SHORTEN | "Go to" | low | Every address in the app is hex; "(hex)" states the obvious |
| 224 | Placeholder "Go to (hex)" (memory) | SHORTEN | "Go to" | low | Same as 212 |
| 335 | "can't load {name}: the file is empty (0 bytes)" | REWORD | "Can't load {name}: empty file" | low | Error casing; "(0 bytes)" repeats "empty" |
| 338 | Routine abort reason "a ROM was opened" | REWORD | "ROM opened" | low | Shown in the log and banner; terse noun form |
| 407 | Routine abort reason "the machine was reset" | REWORD | "Reset" | low | Same |
| 424 | Routine abort reason "the key was cycled" | REWORD | "Key cycle" | low | Same |
| 427 | Banner "Can't key cycle: {e}" | CUT | Make Cmd-K a no-op when the Key cycle button is disabled | med | Cmd-K bypasses the disabled button and then explains a known gap (machine.rs:391) |
| 451 | Window title "EEC-IV Instruments" | KEEP | | - | |
| 459 | "can't open the Instruments window: {e:#}" | REWORD | "Can't open Instruments: {e}" | low | Error casing; `{e:#}` dumps the anyhow chain |
| 476 | Banner "Load a ROM to run a routine." | CUT | None (Run is already disabled without a ROM, routines.rs:113) | low | Unreachable from the UI; instructional |
| 483 | Banner "Routine: {e}" | CUT | None | low | The parse error already shows inline (routines.rs:91) and Run is disabled |
| 489 | Banner "This routine drives the engine simulator, which models the A9L strategy only." | CUT | Disable Run when `needs_engine() && !a9l_bench`; the status line reads "{n} steps, engine" in the error colour | high | A9L-only note; use a disabled state |
| 494 | Abort reason "another routine started" | REWORD | "Replaced" | low | Terse |
| 537 | Banner "Routine \"{name}\" finished: {n} check(s) passed." | REWORD | `{name}: {n} passed` | med | "(s)" plural; the log header already shows the counts. Show this only as a toast when the Routines tab is not visible |
| 538 | Banner "Routine \"{name}\" finished: {p} passed, {f} failed." | REWORD | `{name}: {p} passed, {f} failed` | med | Same |
| 539 | Banner "Routine \"{name}\" ended early: {why}" | REWORD | `{name}: aborted, {why}` | med | One term: "Aborted" |
| 586 | Banner "Stopped: {reason}" | KEEP | | - | Reason text: see machine.rs |
| 619 | File prompt "Open ROM" | KEEP | | - | |
| 726 | Toast "{n} watchdog reset(s); {resets} in total" | REWORD | "{n} watchdog resets ({resets} total)", with proper singular | low | "(s)" plural; tighter |
| 742 | "{name} is only {size} bytes: the interrupt vectors at 2010-201F are not in the image, and the rest of 2000-FFFF reads FF" | SHORTEN | "{name}: {size} bytes, no interrupt vectors" | med | An explanatory sentence. Update the test at app.rs:873 |
| 745 | "{name} is {size} bytes; only the first 0xE000 were mapped at 2000" | SHORTEN | "{name}: {size} bytes, first E000 mapped" | low | Hex style (no 0x prefix); update the test at app.rs:875 |
| 747 | "{name} is {size} bytes (not 8K/16K/32K/56K/64K); the rest of 2000-FFFF reads FF" | SHORTEN | "{name}: {size} bytes, unmapped reads FF" | low | Explanatory |
| 779 | Banner "Bad address {t:?}: {e}" (shows Rust ParseIntError text) | REWORD | Show an inline error state on the input (red border plus tooltip "Invalid address"), with no banner | med | A raw Rust error plus a full-width banner for a typo |

#### panels/toolbar.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 20 | "{name}  ({size} bytes, labels: {labels.name})" | REWORD | `{name}   {size/1024} KB   {A9L}` (omit the strategy when generic; full path in the tooltip as now) | med | "labels:" is an implementation term; "generic" is lower-case noise |
| 21 | "No ROM loaded" | REWORD | "No ROM" | low | One empty-state string |
| 43 | Button "Open ROM..." | REWORD | "Open ROM" | low | No ellipsis (task rule) |
| 44 | Tooltip "Open a ROM image (Cmd-O)" | REWORD | "Open ROM  ⌘O" | low | Shortcut format; "ROM image" becomes "ROM" |
| 56 | Button "Pause" / "Run" | KEEP | | - | |
| 57 | Tooltip "Run / Pause  (Space)" | REWORD | "Run  Space" or "Pause  Space" (dynamic) | low | Shortcut format |
| 68 | Button "Step" | KEEP | | - | |
| 69 | Tooltip "Execute one instruction  (F10 or S)" | REWORD | "Step  F10" | low | Shortcut format; S is an alias |
| 80 | Button "Reset" | KEEP | | - | |
| 81 | Tooltip "Power-on reset: reload the ROM image, Keep-Alive Memory is lost (Cmd-R)" | SHORTEN | "Power-on reset, clears KAM  ⌘R" | med | Explanatory |
| 92 | Button "Key cycle" | KEEP | | - | |
| 93 | Tooltip "Key off and on: RAM is lost, Keep-Alive Memory is kept (Cmd-K)" | SHORTEN | "Key off/on, keeps KAM  ⌘K" | med | Explanatory |
| 104 | Button "Instruments" | KEEP | | - | |
| 105 | Tooltip "Dashboard, live tables and curves in a separate window (Cmd-I)" | SHORTEN | "Instruments  ⌘I" | low | Explanatory |
| 117 | Speed buttons "1x" "10x" "Max" (run_loop.rs:31-33) | KEEP | | - | |
| 128 | "Break on" | KEEP | | - | |
| 131 | Checkbox "Breakpoints" | KEEP | | - | |
| 133 | Tooltip "Stop when PC reaches a breakpoint" | CUT | None | low | States the obvious |
| 141 | Checkbox "Illegal" | KEEP | | - | Reads as "Break on Illegal" |
| 143 | Tooltip "Stop on an opcode the 8061 does not define" | CUT | None | low | Obvious |
| 151 | Checkbox "Watchdog" | KEEP | | - | |
| 153 | Tooltip "Stop when the watchdog resets the CPU" | CUT | None | low | Obvious |
| 162 | Switch "Trace" | KEEP | | - | |
| 164 | Tooltip "Record the last 1000 instructions (slows Max)" | SHORTEN | "Last 1,000 instructions" | med | "(slows Max)" is a known-issue note; digit grouping |
| 188 | Status line "Load a ROM to start" | CUT | An empty status line (the centre empty state carries "No ROM") | med | Duplicate empty state; instructional |
| 190 | "running" / "paused" | REWORD | "Running" / "Paused" | low | Value casing |
| 193 | "measuring" | REWORD | "-" | low | Placeholder standard |
| 194 | "-" | KEEP | | - | |
| 207 | Label "instructions" | REWORD | "Instructions" | low | Label casing |
| 208 | Label "emulated" with value "{:.6} s" (run_loop.rs:119) | REWORD | Label "Time", value "{:.3} s" | low | Six decimals is noise at a 4 Hz-readable status line |
| 212 | Label "speed" with value "{eff} ({1x})" | REWORD | "Speed" | low | Casing |
| 213 | Tooltip "Emulated time / wall time over the last second" | SHORTEN | "Emulated / wall, 1 s" | low | Explanatory |
| 215 | Label "WD kicks" | KEEP | | - | Status-bar abbreviation (see guide) |
| 216 | Label "WD resets" | KEEP | | - | |
| 217 | Label "illegal" | REWORD | "Illegal" | low | Casing |
| 218 | Label "interrupts" | REWORD | "Interrupts" | low | Casing |
| 219 | Label "breakpoints" | REWORD | "Breakpoints" | low | Casing |
| 220 | "frame" "{:.1} ms" | CUT | None (or behind a debug flag) | low | Host render-loop metric, not ECU data |

#### panels/cpu.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 23 | Section "CPU" | KEEP | | - | |
| 23 | "No ROM" | KEEP | | - | Standard empty state |
| 27 | Flag chips "Z" "N" "V" "VT" "C" "ST" "I" | KEEP | | - | |
| 37 | Column header 0-F | KEEP | | - | |
| 44 | Row header "{r}0" | KEEP | | - | |
| 58 | Tooltip "{a:02X} {name}" | KEEP | | - | |
| 61 | Tooltip "00-01 zero register" | REWORD | "00-01 Zero register" | low | Casing |
| 63 | Tooltip "10-11 stack pointer" | REWORD | "10-11 SP" | low | Use the term shown in the header |
| 93-95 | "PC" "SP" "PSW" | KEEP | | - | |
| 98 | Label "machine states" | REWORD | "States" | low | Casing; "machine" is redundant |
| 99 | Section "Register file 00-FF" | SHORTEN | "Registers" | low | The range is visible in the grid |
| 109 | Legend "SFR" | KEEP | | - | |
| 110 | Legend swatch "XX" | KEEP | | - | |
| 111 | Legend "changed since the last run / step" | SHORTEN | "Changed" | med | Explanatory |
| 113 | Section "SFRs (peek)" | SHORTEN | "SFRs" | low | "peek" is an implementation detail |

#### panels/disasm.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 30 | "Disassembly" | KEEP | | - | |
| 34 | Checkbox "Follow PC" | KEEP | | - | |
| 50 | Button "Clear breakpoints ({n})" | KEEP | | - | Disabled at 0 already |
| 80 | "No ROM loaded" | REWORD | "No ROM", plus a primary "Open ROM" button | med | One empty state; give it an action |
| 81 | "Open a ROM image with Open ROM... (Cmd-O) or pass it on the command line:" | CUT | The button from line 80 | high | Instructional sentence; duplicates the toolbar |
| 82 | "eec-ui path/to/rom.bin" | CUT | None | high | CLI help and a file path in the UI |
| 84 | "Default looked for: {p}" (repo research path) | CUT | None | high | Leaks a repo research path |
| 138 | PC marker "▶" | KEEP | | - | Functional (paired with the PC row fill) |

#### panels/periph.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 29 | Section "Peripherals" | KEEP | | - | |
| 30 | "No ROM: outputs, timer, interrupts, HSO, A/D and watchdog show once a ROM is loaded." | SHORTEN | "No ROM" | med | Explanatory; one empty state |
| 49 | Channel "{ch:X}" | KEEP | | - | |
| 52 | "driven by the engine" / "driven by the bench" | SHORTEN | "Engine" / "Bench" | med | Functional state; terse plant name |
| 56 | Raw value "{raw}" | KEEP | | - | |
| 57 | "{:.3}V" | REWORD | "{:.3} V" | low | Unit spacing |
| 71 | Section "A/D inputs (0-1023)" | SHORTEN | "A/D inputs" | low | The range is implied by the slider and value |
| 72 | "Volts assume a 5 V reference: value * 5 / 1023" | CUT | None | med | Formula explainer |
| 84 | Section "Trouble codes (STO)" | SHORTEN | "Trouble codes" | low | Redundant |
| 86 | "The STO output is not known for this strategy." | CUT | Hide the section when `mil_bit` is None | high | Known-gap note |
| 94 | "None sent yet (decoding LSO bit {bit}). For KOEO: run a few seconds, key cycle (Cmd-K) so KAM is valid, ground STI and run. Codes start about 14 s later; 11 = pass." | CUT | "None" | high | Tutorial paragraph; "yet" |
| 97 | Row labels "slow" / "fast" | REWORD | "Slow" / "Fast" | low | Casing |
| 107 | "LSO log full at {t:.1} s: later codes are not decoded. Key cycle to start again." | SHORTEN | "Log full at {t:.1} s" (warning colour) | med | Keep the state, drop the instruction |
| 132 | "MIL  LSO bit {b} = {0/1}" | SHORTEN | "MIL" | med | The bit is already a lamp in the LSO row; the lamp shows the state |
| 133 | "self-test output / check engine (raw bit, polarity unknown)" | CUT | None | high | Known-gap note |
| 137 | LSO lamp "{b} {name}" | KEEP | | - | |
| 140 | BIDI lamp "{b} {name}" | KEEP | | - | |
| 144 | "{INT} {count}" | KEEP | | - | |
| 147 | "(empty)" | REWORD | "Empty" | low | Empty-state style (no parentheses) |
| 152 | "{i}: time {:04X}  cmd {:02X} ({:08b})" | KEEP | | - | |
| 156 | "{n} (log full, capped at {cap})" | SHORTEN | "{n} (log full)" | low | The cap is noise |
| 164 | Section "Outputs" | KEEP | | - | |
| 165 | "LSO port (02)", value "{:02X}  {:08b}  raw" | REWORD | Label "LSO (02)", value "{:02X}  {:08b}" | low | "raw" and "port" are redundant |
| 168 | "BIDI port (03)", value "latch {:02X}  reads {:02X}  raw" | REWORD | Label "BIDI (03)", value "latch {:02X}  pins {:02X}" | low | Same |
| 170 | "Lamps show the output latch. The core models only b0-1 as pins (b2-7 read as 1)." | CUT | None | high | Known gap and implementation detail |
| 171 | Section "Timer and interrupts" | KEEP | | - | |
| 175 | "master timer" | REWORD | "Timer" | low | Casing |
| 176 | "in service" | REWORD | "In service" | low | Casing |
| 178 | "mask (08)" | REWORD | "Mask (08)" | low | Casing |
| 180 | "pending (09)" | REWORD | "Pending (09)" | low | Casing |
| 182 | "I/O status (0A)" | KEEP | | - | |
| 187 | "HSI pins (0B)" | REWORD | "HSI sample (0B)" | low | labels.rs names 0B "HSI sample" |
| 188 | "HSI mask (0C)" | KEEP | | - | |
| 190 | "interrupts taken: none" / "taken: {list}" | REWORD | One kv: "Taken" with "-" or "{list}" | low | The two variants use different prefixes |
| 191 | Section "HSO" | KEEP | | - | |
| 192 | "CAM entries" | KEEP | | - | |
| 194 | "events fired" | REWORD | "Fired" | low | Casing; terse |
| 195 | "CAM overflows" | KEEP | | - | |
| 196 | Section "A/D and watchdog" | KEEP | | - | |
| 197 | "last conversion", value "ch {X} {name}  = {v} ({hex})" | REWORD | Label "Last A/D", value "{X} {name} = {v} ({hex})" | low | Casing; stray double space |
| 198 | "watchdog", value "enabled  kicks {n}" | REWORD | Label "Watchdog", value "Enabled" / "Disabled" | low | Kicks duplicate "WD kicks" in the status line |
| 199 | "watchdog age" with "n/a (no core getter)" | CUT | Remove the row | high | Implementation gap shown to the user |
| 211 | "-" | KEEP | | - | |
| 217 | "on demand: {..}   memory: {..}" | REWORD | "On demand {..}   Memory {..}" | low | Casing |
| 220 | "sent {a}-{b} s, {n} pulses" | KEEP | | - | |

#### panels/bottom.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 48 | Tab "Memory" | KEEP | | - | |
| 49 | Tab "HSO log ({n})" | KEEP | | - | |
| 50 | Tab "Trace ({n})" | KEEP | | - | |
| 51 | Tab "Engine" | KEEP | | - | Behaviour: hide or disable the tab when `!a9l_bench`, which removes engine.rs:36 |
| 52 | Tab "Routines (running)" | REWORD | "Routines" plus an accent state dot while running | low | The dot carries real state |
| 72 | "peek reads" | CUT | None | med | Implementation detail |
| 74 | "HSO commands as they fire (periph.hso_log)" | CUT | None | high | Code identifier in the UI; explanatory |
| 76 | "recording the last 1000 instructions" | CUT | None | med | Duplicates the Trace switch state |
| 78 | "switch Trace on in the toolbar to record" | REWORD | Put a Trace switch in this tab header; empty state "Trace off" | med | Instructional |
| 94 | Hex header "addr" | REWORD | "Addr" | low | Header casing |
| 100 | HSO header "#" "state" "emulated ms" "time" "cmd" "bits" | REWORD | "#" "States" "t ms" "Time" "Cmd" "Bits" | low | Casing; "emulated" is redundant |
| 101 | Trace header "#" "pc" "instruction" "sp" "psw" "state" | REWORD | "#" "PC" "Instruction" "SP" "PSW" "States" | low | Register names are upper-case elsewhere |
| 116 | "(empty)" / "No ROM" | REWORD | "Empty" / "No ROM" ("Trace off" on Trace when off) | low | Empty-state style |

#### hsi_inputs.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 34 | Section "HSI inputs" | KEEP | | - | |
| 35 | "Switch on = pin high. A pin a generator drives shows its live level." | CUT | None | med | Explains the obvious |
| 42 | Switch label "{i} {name} ~" (generator-driven) | REWORD | "{i} {name}", disabled, tooltip "Generated" | low | The "~" glyph is undefined |
| 55 | Switch "STI grounded (self-test)" | SHORTEN | "STI grounded" | low | The target user knows STI |
| 69 | "PIP RPM" | REWORD | "PIP" | low | The unit belongs on the value |
| 71 | Value "{:.0}" | REWORD | "{:.0} rpm" | low | Unit on the value |
| 74 | "PIP comes from the engine simulator (Engine tab below)." | CUT | None (the slider is already disabled) | med | Explanatory |
| 77 | "PIP square wave on HSI0, {n} edges per rev assumed. Keep it at 0 for KOEO: the self-test aborts once the engine counts as running." | CUT | None | high | Hedge ("assumed") plus a tutorial |
| 81 | Plant options "None" "Bench" "Engine" | KEEP | | - | |
| 86 | Label "Vehicle" | REWORD | "Plant" | med | One term (see guide) |
| 108 | "Nothing reacts to the outputs; every input is what the controls here say." | CUT | None | med | Explanatory |
| 109 | "Bench: BP pulses on HSI2, OCC (A/D 3) and the fuel-pump monitor follow the outputs, and turning it on sets TP, NDS and EVP in range. Enough for KOEO; without it KOEO reports output-circuit codes." | CUT | None | high | A paragraph of behaviour notes and known limits |
| 110 | "Engine: a simulated 5.0 drives PIP, IDM, VSS, BP and every sensor. Start and drive it from the Engine tab below. With it stopped, KOEO runs as on the bench." | CUT | None | high | Same |

#### panels/engine.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 34 | "The engine simulator is not the vehicle. Switch to it to start and drive a simulated 5.0 Mustang:" | CUT | Empty state is the button alone | high | Explanatory |
| 36 | "The engine simulator models the A9L (Mustang 5.0) strategy; load an A9L image to use it." | CUT | Hide or disable the Engine tab when `!a9l_bench` (bottom.rs:51) | high | A9L-only note |
| 39 | Button "Use the engine simulator" | REWORD | "Use engine" | med | Terse; matches the Plant option |
| 84 | "stalled" | REWORD | "Stalled" | low | Casing |
| 85 | "stopped" | REWORD | "Off" | low | Matches EngineMode; avoids clashing with the Stop button |
| 86 | "cranking {s:.1} s" | REWORD | "Cranking {s:.1} s" | low | Casing |
| 87 | "running {s:.0} s" | REWORD | "Running {s:.0} s" | low | Casing |
| 101 | Switch "Hold RPM (dyno)" | REWORD | "Dyno" | low | One term; the Instruments lamp says DYNO |
| 102 | Switch "Signature PIP" | KEEP | | - | |
| 115 | Button "Start" | KEEP | | - | |
| 116 | Tooltip "Crank; it starts by itself once the module fires injectors and spark" | CUT | None | low | Explanatory |
| 133 | Button "Stop" | KEEP | | - | |
| 134 | Tooltip "Switch the engine off; it spins down with the module still powered" | CUT | None | low | Explanatory |
| 147 | "Throttle" "{:.0} %" | KEEP | | - | |
| 152 | "Gear" with N 1-5 (GEARS, line 18) | KEEP | | - | |
| 166 | "clutch {:.0} %" | REWORD | "Clutch {:.0} %" | low | Casing |
| 168 | "Brake" "{:.0} %" | KEEP | | - | |
| 170 | "RPM" "{:.0}" | KEEP | | - | |
| 171 | "Rollers" "{:.0} mph" | KEEP | | - | Dyno roller speed; the routine keyword is `rollers` |
| 172 | "Ambient" "{:.0} °C" | REWORD | Decision needed (see the temperature rule): (a) "{:.0} °F", or (b) keep °C here and switch the readouts to °C | med | Controls use °C, readouts °F |
| 177 | "Warm-up", rates "{r}x" | KEEP | | - | |
| 192 | "Cold", tooltip "Engine at ambient temperature" | SHORTEN | Tooltip "Ambient" | low | Terse |
| 202 | "Hot", tooltip "Engine at 90 °C" | REWORD | Follows the temperature decision: "194 °F" under (a), keep "90 °C" under (b) | low | Unit rule |
| 214 | "Dyno: RPM and road speed are held at the sliders; the engine ignores idle air and spark." | CUT | None | med | Explainer |
| 216 | "Free running: the module's idle air, spark and fuel set the torque; the gear and clutch couple it to a 1,550 kg car." | CUT | None | med | Explainer |
| 230-242 | Flags "cranking" "underspeed" "synced" "sequential" "closed loop" | KEEP | | - | Lower-case list values are fine; joined with ", " |
| 244, 225, 246 | "-" | KEEP | | - | |
| 248 | "RPM" | KEEP | | - | |
| 249 | "Road speed" "{:.1} mph" | REWORD | "Speed" | low | One term |
| 250 | "Torque" "{:.0} N·m" | KEEP | | - | SI unit dot, not decoration |
| 251 | "Coolant" | REWORD | "ECT" | med | One term (matches the calibration axes) |
| 252 | "Intake air" | REWORD | "ACT" | med | Same |
| 254-256 | "Airflow" "{kg/h} ({u} u)" / "{n} u" | REWORD | "MAF", values "{:.1} kg/h ({n})" / "{n}" | low | One term; "u" is an undefined unit |
| 258 | "Manifold" "{:.0} % of baro" | REWORD | "MAP" "{:.0} % baro" | low | Standard term |
| 259 | "Fuel" "{:.2} g/s" | KEEP | | - | |
| 260 | "λ (banks)" with "{x} wanted" | REWORD | "λ L/R", ECU column "{x} target" | low | "wanted" becomes "target" (matches Target AFR) |
| 261 | "EGO sensors" "{:.2} / {:.2} V" | SHORTEN | "EGO" | low | |
| 262 | "Spark advance" "{a:.1}° (SPOUT)" | REWORD | "Spark", "{a:.1}°" | low | "(SPOUT)" is source annotation |
| 263 | "Injector PW" "{:.2} ms (cyl 1)" | KEEP | | - | |
| 264 | "Idle air duty" | REWORD | "ISC duty" | med | One term (the LSO bit is ISC) |
| 265 | "EGR duty" | KEEP | | - | |
| 266 | "Battery" | KEEP | | - | |
| 267 | "Barometer" "29.9 inHg" | REWORD | "Baro" | low | Matches "% baro" |
| 268 | "Thermostat" "{:.0} % open" | KEEP | | - | |
| 269 | "Module flags" | REWORD | "Flags" | low | The column header carries "ECU" |
| 279 | Column "simulated engine" | REWORD | "Engine" | med | One term |
| 280 | Column "module (A9L RAM)" | REWORD | "ECU" | med | One term; no source annotation |

#### panels/routines.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 44 | Section "Built-in" | KEEP | | - | |
| 47, 70 | Section "Saved" | KEEP | | - | |
| 61 | Routine name list | KEEP | | - | |
| 71 | "none yet: edit a routine and Save" | REWORD | "None" | med | "yet" plus an instruction |
| 84 | "{name} (edited)" | KEEP | | - | |
| 85 | "New routine (not saved)" | REWORD | "Untitled" | low | Matches the library fallback name |
| 90 | "{n} steps, drives the engine simulator" | SHORTEN | "{n} steps, engine" | low | Terse |
| 91 | Parse error "line {n}: {msg}" | KEEP | | - | Messages: see A.2 |
| 104 | Button "Stop" | KEEP | | - | |
| 110 | Button "Run" | KEEP | | - | |
| 112 | Tooltip "Run the routine in the editor (saved or not)" | CUT | None | low | Obvious |
| 121 | Button "Save" | REWORD | "Save as" when the selection is built-in, otherwise "Save" | low | The label carries the behaviour, so the tooltip goes |
| 122 | Tooltip "Save as a new routine of your own" / "Save over this routine" | CUT | None | low | Replaced by the label |
| 126 | Button "New" | KEEP | | - | |
| 133 | Button "Revert" | KEEP | | - | |
| 139 | Button "Delete" | KEEP | | - | |
| 151 | "Run a routine to see its steps and checks here." | CUT | Empty log | med | Instructional |
| 154 | "running, step {a} of {b} (line {l})" | REWORD | "Step {a}/{b}  L{l}" | low | Terse; matches the L-prefix in the log |
| 155 | "finished" | REWORD | "Finished" | low | Casing |
| 156 | "ended early: {why}" | REWORD | "Aborted: {why}" | med | One term with the core RunStatus |
| 161 | "{n} passed" | KEEP | | - | |
| 162 | "{n} failed" | KEEP | | - | |
| 190-193 | Log marks "✓" "✗" "·" | KEEP | | - | Semantic; "·" marks info lines |
| 205 | Log row "{t:>7.2}s {L} {mark} {text}" | KEEP | | - | |
| 234 | Prompt "Discard your changes to this routine?" with "Discard" / "Cancel" | SHORTEN | "Discard changes?" | low | |
| 251 | Banner "Saved as {full path}" | REWORD | Toast "Saved {file name}" | med | Path rule; the banner is heavy for a success |
| 263 | Prompt "Delete the routine \"{name}\"?" with detail "Its file is removed." and "Delete" / "Cancel" | SHORTEN | "Delete \"{name}\"?", no detail | low | Detail states the obvious |

#### routines.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 8 | TEMPLATE "name My routine" | REWORD | "name Untitled" | low | Matches the fallback |
| 9 | TEMPLATE "about What it does." | CUT | Drop the line | low | Placeholder prose in the editor |
| 10-15 | TEMPLATE steps | KEEP | | - | |
| 111 | "no folder for saved routines (HOME is not set)" | REWORD | "Can't save: no home folder" | low | Casing; implementation detail |
| 112 | "can't create {dir}: {e}" | REWORD | "Can't create folder: {e}" | low | Path rule; casing |
| 125 | "built-in routines can't be deleted" | KEEP | | - | Unreachable (Delete is disabled) |
| 126 | "can't delete {path}: {e}" | REWORD | "Can't delete {file name}: {e}" | low | Path rule; casing |
| 133 | "can't save {path}: {e}" | REWORD | "Can't save {file name}: {e}" | low | Same |

#### machine.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 40 | "can't read {path}: {e}" | REWORD | "Can't read {file name}: {e}" | low | Path rule; casing |
| 49 | ROM name "(in memory)" | REWORD | "Untitled" | low | Only for in-memory images |
| 68 | "Breakpoint hit at {pc:04X}" | REWORD | "breakpoint at {pc:04X}" | low | Reads "Stopped: breakpoint at 2A3C" |
| 69 | "Illegal opcode {op:02X} at {addr:04X}" | REWORD | "illegal opcode {op:02X} at {addr:04X}" | low | Casing after "Stopped:" |
| 71 | "Watchdog reset after the instruction at {at:04X}; the CPU restarted at 2000" | SHORTEN | "watchdog reset at {at:04X}" | med | The restart vector is explanatory |
| 363 | "can't load {name}: {e}" | REWORD | "Can't load {name}: {e}" | low | Casing |
| 381 | "no ROM loaded" (reached by Cmd-R with no ROM; app.rs:418 shows it as an error banner) | CUT | Make Cmd-R a no-op when Reset is disabled | med | Bypasses the disabled button; a sixth no-ROM variant |
| 391 | "the Keep-Alive Memory range is not known for this strategy" | CUT | None (Cmd-K is a no-op when disabled, app.rs:427) | high | Known-gap note |
| 392 | "no ROM loaded" | KEEP | | - | Unreachable |

#### run_loop.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 31-33 | "1x" "10x" "Max" | KEEP | | - | |
| 119 | "{:.6} s" | REWORD | "{:.3} s" | low | Six decimals is noise |

#### instruments.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 160 | Relative time "now" / "{s:.1} s ago" | KEEP | | - | A timestamp, not narration |
| 176 | Tab "Dashboard" | KEEP | | - | Hide it when there is neither engine nor A9L RAM (see 280) |
| 177 | Tab "Tables" | KEEP | | - | |
| 178 | Tab "Curves" | KEEP | | - | |
| 180 | "The emulator window has closed." | CUT | None | low | Unreachable (the windows close together) |
| 181 | "No ROM loaded." | REWORD | "No ROM" | low | One empty state |
| 230 | Placeholder "—" | REWORD | "-" | high | Em-dash ban; app standard is "-" |
| 233 | Gauge "RPM × 1000" | KEEP | | - | Instrument convention |
| 235 | Gauge "MPH" | REWORD | "mph" | low | Unit casing |
| 237 | Gauge "Coolant °F" | REWORD | "ECT °F" | med | One term |
| 238 | Gauge "Volts" | REWORD | "Battery V" | low | One term |
| 239 | Gauge "AFR (wideband)" | SHORTEN | "AFR" | low | |
| 240 | Gauge "Spark ° BTDC" | REWORD | "Spark °BTDC" | low | Unit format |
| 241 | Gauge "Load %" | KEEP | | - | |
| 242 | Gauge "Idle air %" | REWORD | "ISC %" | med | One term |
| 244 | Gear placeholder "—" | REWORD | "-" | high | Em-dash ban |
| 249 | Lamp "CHECK ENGINE" | KEEP | | - | Cluster convention |
| 250 | Lamp "CLOSED LOOP" | KEEP | | - | |
| 251 | Lamp "FUEL SYNC" | REWORD | "SEQUENTIAL" | low | Matches the engine-tab flag "sequential" |
| 252-255 | Lamps "CRANKING" "STALLED" "SELF-TEST" "DYNO" | KEEP | | - | |
| 265 | "GEAR" | KEEP | | - | |
| 267 | "clutch {:.0} %" | REWORD | "Clutch {:.0} %" | low | Casing |
| 274 | Readout "Inj. pulse (module)" | REWORD | "Injector PW" | med | One term |
| 275 | Readout "MAF (module)" | REWORD | "MAF" | low | Drop the source annotation |
| 276 | Readout "Target AFR" | KEEP | | - | |
| 277 | Readout "Intake air" | REWORD | "ACT" | med | One term |
| 280 | "The dashboard reads the engine simulator and A9L's RAM; this strategy has neither yet, so the gauges are empty. Its tables and curves still work." | CUT | Hide the Dashboard tab and open Tables by default | high | Known gap plus "yet" |
| 282 | "The engine simulator is not the vehicle: gauges show what the module reads (switch Vehicle to Engine for speed, AFR and idle air)." | CUT | None (those gauges read "-") | med | Explanatory |
| 339 | Section "{definition name}" (e.g. "A9L (GUFB family)") | KEEP | | - | |
| 344, 540 | Group headings "Spark" "Fuel" "Air and idle" "Sensors" (core) | KEEP | | - | |
| 347-349 | Badges "✓" "✗" "·" | REWORD | "✓" "✗" or nothing; tooltips "Confirmed" / "Column mismatch" | low | The "·" is decorative; 0x6A6B72 fails contrast |
| 351, 543 | Table and curve names (core) | KEEP | | - | |
| 360, 552 | Section "Found by lookup, not defined" / "Found by lookup" | SHORTEN | "Undefined" / "Found" | med | Explanatory |
| 362 | "The table lookup routine was not found in this image." | SHORTEN | "No lookup routine" | med | |
| 364 | "Run the emulator: tables appear as the strategy reads them." | REWORD | "None" | med | Instructional |
| 368 | "{a:04X}  {r} × {c}" | KEEP | | - | |
| 394 | "Table at {a:04X}" | REWORD | "Table {a:04X}" | low | |
| 397-398 | Axis names "row" "column" | REWORD | "Row" "Col" | low | Casing |
| 401 | Unit "raw byte" | REWORD | "raw" | low | |
| 403 | "No definition: raw unsigned cells. Rows shown are the ones the strategy has read so far (there may be more)." | SHORTEN | Drop the sentence; mark the lower bound in the header dimensions as "{r}+ × {c}" (line 418) and in the list item (line 368) | high | Hedge prose; the row count is a real lower bound, so keep it as a compact marker |
| 407 | "Select a table." | REWORD | "No table" | low | Empty state |
| 415 | Unit "A/F" | REWORD | "AFR" | low | One term |
| 418 | "{addr}  ·  {r} × {c}  ·  {unit}" | REWORD | "{addr}   {r} × {c}   {unit}" | low | At most one middle dot per line |
| 422 | Button "Show λ" / "Show A/F" | REWORD | Segmented "λ" "AFR" | low | Shows state, not a verb; one term |
| 444 | "● not read lately" / "● in use" | REWORD | "● Idle" (muted) / "● Live" (green) | low | "lately" is vague; matches the curves' "Live" |
| 445 | "{row} {rv}, {col} {cv}  →  {v}" | KEEP | | - | |
| 446, 668 | "last read {ago}, {n} reads" | REWORD | "{ago}, {n} reads" | low | Terse; "now" is a timestamp, not narration |
| 448 | "the strategy reads it with {n} columns: the definition does not fit this image" | SHORTEN | "Column mismatch: ROM reads {n}" | med | Keep the error state, drop the explanation |
| 451 | "Not read since the last reset (the strategy is not using it now)." | SHORTEN | "Not read since reset" | med | The parenthetical repeats the first clause |
| 460 | "Part-throttle blend Lugtmr {n}/32: base 9574 {a} %, load-management 95C4 {b} %" | SHORTEN | "Blend Lugtmr {n}/32: 9574 {a} %, 95C4 {b} %" | low | |
| 473 | "{row} \\ {col}" | KEEP | | - | |
| 496 | `used_when` text (core) | REWORD | See A.2 | high | Holds research references and hedges |
| 500 | "No built-in definition matches this image's code." | SHORTEN | "No definition" | low | |
| 500 | "Definition: {name} ({source}). ✓ = the strategy has read this table with the defined column count." | CUT | None (badge tooltips carry the meaning) | high | Renders a research doc path and a legend sentence |
| 555 | "The function lookup routines were not found in this image: defined curves show without a live cursor." | SHORTEN | "No lookup routine" | med | Explanatory |
| 557 | "Run the emulator: curves appear as the strategy reads them." | REWORD | "None" | med | Instructional |
| 561 | "{a:04X}  word" / "byte" | KEEP | | - | |
| 580 | X label "{x_name} ({x_unit})", which renders "RPM (rpm)" | REWORD | Use `axis_title()` so it renders "RPM" | med | Visible duplicate |
| 581 | "Function at {a:04X}", "X (raw)", "Y (raw)" | REWORD | "Curve {a:04X}", "X raw", "Y raw" | med | One term: Curve |
| 582 | "Select a curve." | REWORD | "No curve" | low | |
| 666 | "● live" | REWORD | "● Live" | low | Casing |
| 667 | "{x_label} {x}  →  {y} {y_label}" | KEEP | | - | |
| 669 | "Not read since the last reset." | SHORTEN | "Not read since reset" | low | Matches 451 |
| 681 | "{addr}  ·  {n} points" | KEEP | | - | One dot |
| 685 | "No definition: raw X and Y, signed as the strategy's call asked for them; the scale is not known." | CUT | None | high | Known-gap note |

`theme.rs` and `listing.rs` contain no visible literals. `theme::section()` (`theme.rs:43`) upper-cases its titles.

#### gauge.rs
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 115, 142, 155 | Tick labels, gauge label, readout (data supplied by instruments.rs) | KEEP | | - | |

#### labels.rs (names shown in the CPU, peripheral, HSI and A/D panels and in the toolbar)
| Line | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| 29 | Preset name "A9L" | KEEP | | - | |
| 30 | A9L A/D names "TAR" ... "EVP" | KEEP | | - | |
| 30 | "spare" ×3 | REWORD | "-" | low | Matches the HSI "-"; casing |
| 31 | HSI names "PIP" "KI" "BP" "STI" "-" "CID" "VSS" "IDM" | KEEP | | - | |
| 32 | LSO names | KEEP | | - | |
| 33 | BIDI "?" (b0 and b7) | REWORD | "BIDI0" / "BIDI7" | med | "?" is a known-gap marker |
| 33 | BIDI "CANP" ... "FANHI" | KEEP | | - | |
| 40 | Preset name "generic" | REWORD | Not shown (toolbar.rs:20) | low | |
| 41 | "AD0" ... "AD15" | REWORD | "AD0" ... "ADF" | low | The row index beside it is hex |
| 42-44 | "HSI0-7", "LSO0-7", "BIDI0-7" | KEEP | | - | |
| 56 | INT_BITS "HSO2" "TMR" "AD" "HSIdat" "EXT" "HSO1" "HSI1" "HSI0" | REWORD | "AD" becomes "A/D"; "HSIdat" becomes "HSI DAT" | low | Matches the A/D term and casing |
| 61 | IOS_BITS "HSO full" "HSI ovf" "HSI rdy" "AD rdy" "in svc" "svc hi" "b6=1" "b7=1" | REWORD | "HSO full" "HSI ovf" "HSI rdy" "A/D rdy" "In svc" "Svc hi" "b6" "b7" | low | "=1" annotates a hardware quirk; casing |
| 65-78 | SFR names "LSO" "BIDI" "AD lo / cmd" "AD hi / WD" "timer lo" "timer hi" "int mask" "int pending" "I/O status" "HSI sample" "HSI mask" "HSI data / HSO cmd" "HSI time / HSO time lo" "HSI time / HSO time hi" | REWORD | "LSO" "BIDI" "A/D lo / cmd" "A/D hi / WD" "Timer lo" "Timer hi" "Int mask" "Int pending" "I/O status" "HSI sample" "HSI mask" "HSI data / HSO cmd" "HSI/HSO time lo" "HSI/HSO time hi" | low | Casing; A/D; shorter. Update labels.rs:95 test |

### A.2 Strings defined in emulator/src that render in this UI

| Location | Current | Verdict | Replacement | Sev | Reason |
|---|---|---|---|---|---|
| tables.rs:642 | Definition source "built in: research/05-hardware-io/a9l-tables-and-idle.md" (shown at instruments.rs:500) | CUT | Do not render the source | high | Research doc path |
| tables.rs:587 | used_when 9574 "Part throttle. Blended towards the load-management table by Lugtmr (0x145) / 32, which counts up whenever Load is above about 0.02 at 1600 RPM and over." | SHORTEN | "Part throttle. Weight 1 - Lugtmr/32." | med | Research prose; "about" |
| tables.rs:589 | used_when 95C4 "Part throttle, weight Lugtmr/32 (0x145): the table in use when cruising above 1600 RPM, 4 s after any light-load moment." | SHORTEN | "Part throttle. Weight Lugtmr/32." | med | Same |
| tables.rs:591 | used_when 9614 "As the sea-level table, weighted by barometric pressure (no weight at sea level)." | SHORTEN | "Part throttle. Weighted by baro." | low | |
| tables.rs:592 | used_when 9664 "Part throttle, times the EGR activity Egract (0x16E) / 64." | REWORD | "Part throttle. × Egract/64." | low | Hex style |
| tables.rs:593 | used_when 9710 "Part throttle, added to the base spark." | KEEP | | - | |
| tables.rs:595 | used_when 9BF0 "Open loop only. λ = cell/128 (A/F = 14.64 × λ), times the ACT and WOT multipliers, less the startup enrichment." | SHORTEN | "Open loop. × ACT and WOT multipliers, minus startup enrichment." | med | The scale formula is implementation detail |
| tables.rs:597 | used_when 9C40 "Open loop; subtracted from the open-loop λ, fading out over 45 s from the start (Atmr1, 0xC8)." | SHORTEN | "Open loop. Subtracted from λ, decays over 45 s (Atmr1)." | low | |
| tables.rs:598 | used_when 9160 "Running with sequential injection." | KEEP | | - | |
| tables.rs:600 | used_when 91CB "Throttle opening faster than Aetar (Tar 20). Relative units (the absolute scale is not traced)." | REWORD | "Throttle rate above Aetar." | high | Known-gap note |
| tables.rs:602 | used_when 96B4 "Economy (MFA) mode only; times barometric pressure and Mfamul (0 otherwise)." | SHORTEN | "MFA mode. × baro, Mfamul." | low | |
| tables.rs:604 | used_when 96C0 "Subtracted when stationary or above 510 RPM per MPH; all zero in A9L." | SHORTEN | "Subtracted when stationary or above 510 rpm/mph." | low | The cells already show zeros |
| tables.rs:606 | used_when 9366 "Idle logic, running: multiplies the desired idle air (raw; research §6.2)." | REWORD | "Idle, running. × desired idle air." | high | Research reference |
| tables.rs:607 | used_when 9BA0 "Always: multiplies the air charge measured each PIP." | KEEP | | - | |
| tables.rs:567 | Axis "Throttle rate (Tar)" | KEEP | | - | |
| tables.rs:560-571 | Axis units "rpm" against axis name "RPM" | KEEP | | - | `axis_title()` hides the duplicate on tables; curves need the same fix (instruments.rs:580) |
| tables.rs:634 | y_unit "% duty", "× λ", "× fuel", "A/D counts" | KEEP | | - | |
| tables.rs:641 | Definition name "A9L (GUFB family)" | KEEP | | - | |
| bus.rs:66 | "unsupported image size {n} (multi-bank 8065 images not supported yet)" (shown as "can't load {name}: ..." via machine.rs:363) | REWORD | "Unsupported ROM size ({n} bytes)" | high | Future-feature note ("not supported yet") |
| routine.rs:239-420 | Parse errors (grouped): "missing {what}", "{what}: '{s}' is not a finite number", "{what} must not be negative, not {v}", "{sig} needs a comparison, e.g. '>= 30' or '650..900'", "unknown comparison '{op}' (use <, <=, >, >=, == or A..B)", "unknown signal '{s}' (known: ...)", "unexpected '...' (expected 'over SECONDS')", "gear '{g}': use N or 1-5", "sti: use 'sti ground' or 'sti open'", "code '{w}' is not a number", "expect codes needs at least one code", "'not' only applies to flags; ...", "unknown step '{w}'" | KEEP | | - | Editor diagnostics for a DSL. Syntax hints are appropriate here; shown as "line N: ..." |
| routine.rs:603 | Shown value "n/a" (inside the timeout message) | REWORD | "-" | low | Placeholder standard |
| routine.rs:646-736 | Step echo lines (grouped): "start: cranking", "stop: engine off", "stop: no engine", "{control} {v} over {s} s", "gear N" / "gear {g}", "rollers {m} mph", "ambient {c} °C", "engine at {c} °C", "warm-up rate {r}x", "STI grounded" / "STI open", "key cycle", "wait {s} s", "wait until {sig} {cmp}" | KEEP | | - | Terse log echoes of the routine's own steps |
| routine.rs:343, 424 | "the routine expands to more than {N} steps (the limit for one routine; 'repeat' copies its block)" | SHORTEN | "More than {N} steps" | low | Explanatory |
| routine.rs:574 | Log "needs the engine simulator (Vehicle: Engine)" | REWORD | "Needs Engine plant" | med | Terminology |
| routine.rs:575 | Abort "this routine needs the engine simulator as the vehicle" | REWORD | "Needs Engine plant" | med | Same |
| routine.rs:604 | "timed out waiting for {sig} {cmp} (it is {v})" | REWORD | "Timeout: {sig} {cmp} ({v})" | low | |
| routine.rs:627 | "finished: {n} check(s) passed" | REWORD | "Finished: {n} passed" | low | "(s)" plural |
| routine.rs:629 | "finished: {p} passed, {f} FAILED" | REWORD | "Finished: {p} passed, {f} failed" | low | Shouting caps; red already flags it |
| routine.rs:742 | "{sig} {cmp}: it is {v}" | REWORD | "{sig} {cmp}: {v}" | low | |
| routine.rs:691 | "hold {r} RPM (dyno)" / "hold off: engine free" | REWORD | "Dyno {r} rpm" / "Dyno off" | low | One term |
| routine.rs:703, 709 | "ambient {c} °C", "engine at {c} °C" | KEEP | | - | Echoes the routine's own units (routine language is °C) |
| engine.rs:353 | `Control::name` "warmup_rate" (inside parse errors) | REWORD | "warmup" | low | Matches the routine keyword; no snake_case in UI text |
| routines/*.routine | Built-in `about` lines | KEEP | | - | User-editable routine source, not chrome. No dashes found |

### Class C: CLI text (not UI chrome), all KEEP
- `app.rs`: 54, 55, 57, 58, 60
- `main.rs`: 36, 77

---

## Part B. Terminology and format guide

### One term per concept

| Concept | Use | Do not use |
|---|---|---|
| The thing the ECU drives (None / Bench / Engine) | **Plant** (control label); options None, Bench, Engine | Vehicle, engine simulator, simulated engine |
| The simulated engine as a data source | **Engine** (column header, tab) | simulated engine, engine simulator |
| The emulated controller as a data source | **ECU** | module, module (A9L RAM), A9L RAM |
| The loaded binary | **ROM** | ROM image, image, file |
| The calibration/code family | **Strategy** (shown only when known, e.g. "A9L") | labels, generic |
| Coolant temperature | **ECT** | Coolant |
| Intake air temperature | **ACT** | Intake air |
| Mass air flow | **MAF** | Airflow |
| Manifold pressure ratio | **MAP** | Manifold |
| Idle air control | **ISC** | Idle air, idle-air |
| Injector pulse width | **Injector PW** | Inj. pulse |
| Battery voltage | **Battery** | Volts |
| Air/fuel ratio | **AFR** | A/F, AFR (wideband) |
| Lambda | **λ** | lambda |
| Commanded lambda/AFR | **target** | wanted |
| Barometric pressure | **Baro** | Barometer, barometric pressure |
| RPM held by a dyno | **Dyno** | Hold RPM (dyno), hold |
| Vehicle speed | **Speed** (readout), **Rollers** (dyno control only) | Road speed |
| Watchdog | **Watchdog**; **WD** only in the status bar | mixed |
| Keep-Alive Memory | **KAM** | Keep-Alive Memory (spelled out) |
| A/D converter | **A/D** | AD |
| Calibration 1-D function | **Curve** | Function |
| Calibration 2-D | **Table** | |
| A routine that stopped before its end | **Aborted** | ended early |
| Self-test input | **STI** | self-test (in labels); the dashboard lamp SELF-TEST is a cluster convention |
| Check-engine lamp | **MIL** (panels); CHECK ENGINE (dashboard lamp only) | |

### Casing
- **Sentence case** for buttons, tabs, field labels, column headers, status values, empty states and messages: "Running", "Instructions", "Last A/D", "Not read since reset".
- **Acronyms keep their case:** PC, SP, PSW, ECT, ACT, MAF, ISC, KAM, MIL, STI, PIP, SFR.
- **All caps** only for the Instruments dashboard lamps (cluster convention) and for `theme::section()` headings, which upper-case automatically. Do not hand-write caps elsewhere ("FAILED").
- **Errors** start with "Can't ..." and end without a period. Single-sentence messages also end without a period.

### Units and numbers
- A space separates the number from its unit: "12.3 V", "45 %", "1.20 s", "14.7 AFR".
  - Exception: degrees of angle attach to the number ("12.5°", "°BTDC").
- **Unit casing:** rpm, mph, ms, s, V, kg/h, g/s, inHg, N·m. RPM stays upper-case only as a quantity name ("RPM").
- **One temperature unit app-wide. The user must choose:**
  - **(a) °F everywhere on screen.** This matches the A9L RAM, the calibration axes (ECT °F) and the dashboard. The cost: routines set `ambient` and `engine-temp` in °C, drive the same Ambient slider and log in °C, so the editor and log would disagree with the controls.
  - **(b) °C for the plant (Ambient, Hot, engine readouts), °F only where the ECU's own calibration units are shown** (table and curve axes, the ECU column). This matches the routine language. The cost: two units remain, split by source.
  - Either way, each panel uses one unit and labels it.
- **Hex:** upper-case, no "0x" or "$" prefix, zero-padded to width: bytes as 2 digits ("3F"), addresses as 4 ("2A3C"). The go-to inputs still accept 0x and $.
- **Decimals:** group thousands with commas in counters ("1,234,567"). Show time with 3 decimals in the status bar and 1 decimal in relative times ("2.4 s ago").
- **Placeholder** for "no value": "-" (hyphen-minus) everywhere. Never "—", "n/a" or "(empty)".
- **Empty states:** "No ROM", "Empty", "None", "No table", "No curve", "Trace off". No parentheses, no instructions.
- **Shortcuts** in tooltips: "Label  ⌘K" (two spaces, macOS glyphs), never "(Cmd-K)".
- **Plurals:** pluralise properly; never "(s)".
- **Separators:** at most one "·" per line; otherwise columns or a triple space. "→" is fine for lookup results.
- **Banned:** "—", "–", "...", "…", "yet", "now" (as narration), "not known", "assumed", "about" (as a hedge), research or doc references, file paths outside tooltips, code identifiers.

---

## Part C. Counts

Inventory rows (A.1 + A.2), counting a grouped row as one:

| | KEEP | CUT | SHORTEN | REWORD | Total |
|---|---|---|---|---|---|
| A.1 emulator/ui/src | 117 | 44 | 37 | 130 | 328 |
| A.2 emulator/src rendered | 11 | 1 | 8 | 13 | 33 |
| **All** | **128** | **45** | **45** | **143** | **361** |

Severity of the 233 non-KEEP verdicts: **27 high**, 60 med, 146 low (A.1: 23 high, 55 med, 133 low; A.2: 4 high, 5 med, 13 low). 211 changes fall inside emulator/ui/src.

Rule hits:
- Em-dash: 2
- En-dash: 0
- Ellipsis: 1 ("Open ROM...")
- Research or doc file paths: 2 (disasm.rs:84, tables.rs:642 via instruments.rs:500), plus one "research §6.2"
- Code identifier: 1 (bottom.rs:74)
- "yet": 4 (periph.rs:94, routines.rs:71, instruments.rs:280, bus.rs:66)
- Known-gap, known-issue or hedge notes: 14 (app.rs:489; engine.rs:36; hsi_inputs.rs:77; instruments.rs:280, 403, 685; machine.rs:391; periph.rs:86, 133, 170, 199; toolbar.rs:164; tables.rs:600; bus.rs:66)
- No-ROM empty-state variants: 6, which become 1
- "(s)" plurals: 3

---

## Part D. Adjacent findings (not copy, but rule-relevant)

- **Contrast** (WCAG AA 4.5:1 for text):
  - `instruments.rs:208` off-lamp text 0x4A4B52 on 0x0C0C0E is **2.25:1**. Raise it to about 0x6E6F78 (4.5:1) or accept it as an inactive indicator.
  - `instruments.rs:349,542` "·" badge 0x6A6B72 is **3.68:1**. This goes away with the cut.
  - `theme.rs:57` chip-on, white on 0x2F6BFF, is **4.50:1**: borderline. Darken to 0x2A5FE6 for headroom.
  - Passing: PC row (7.06), changed-byte yellow on the SFR fill (10.5), BP red text (5.74), gauge and dashboard labels (5.6-9.2).
- **Accent drift.** The chip uses blue 0x2F6BFF, the PC row 0x1F4FC4, the curve line 0x64D2FF, and the cursor yellow 0xFFD60A. Pick one accent and keep yellow as the "live/changed" signal only.
- **Radius drift.** Chips use 3 px, list rows 3 px, dashboard lamps and readouts 4 px. Use one radius.
- **Hard-coded colours.** `instruments.rs` and `gauge.rs` bypass `theme.rs`; move them to theme tokens.
- **Disabled-state gaps:**
  - Cmd-K bypasses the disabled Key cycle button (app.rs:427).
  - Cmd-R with no ROM raises an error banner (app.rs:418, machine.rs:381); Space, S and F10 already no-op.
  - The Engine tab is reachable for non-A9L ROMs (bottom.rs:51).
  - The Dashboard tab stays reachable with no data source (instruments.rs:280).
  - The Gear group is disabled in Dyno, but Rollers/RPM show their disabled state only by muted label colour.
- **Tests to update with the copy (verified):**
  - app.rs:873-876 ("reads FF", "only the first 0xE000")
  - labels.rs:95 (SFR name "HSI time / HSO time hi")
  - Other test asserts (machine.rs, the core crate) were not checked against the new copy. Grep the strings before changing them.
