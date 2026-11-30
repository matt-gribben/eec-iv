# Screenshot harness for eec-ui (headless)

The `ui-after/` (Modern) and `ui-retro/shots/` (Retro) sets are taken by an ignored test in the
ui crate, `ui/src/shots.rs`, built only with the `shots` feature. It runs the real app on GPUI's
test platform: windows are never shown, Metal renders each one offscreen
(`gpui_platform::current_headless_renderer`, `MetalHeadlessRenderer` on macOS) and CoreText
shapes the text (`AppleTextSystem`). Nothing is posted to the desktop, so it can run while the
machine is in use.

## Run

```sh
cd emulator/docs/plans/evidence/ui-shots
SCRATCH=/private/tmp/.../scratchpad/uipolish zsh shoot.sh             # both themes, every view
SCRATCH=... SHOTS="12 25 30" THEMES=modern zsh shoot.sh             # part of a set
```

`shoot.sh` runs

```sh
CARGO_TARGET_DIR=$SCRATCH/target EEC_ROUTINES_DIR=$SCRATCH/shots-routines \
EEC_UI_SETTINGS=$SCRATCH/shots-ui-settings EEC_LEDGER_INDEX=$SCRATCH/shots-ledger-index \
EEC_LEDGERS_DIR= EEC_SHOTS_LIBRARY=$LIBRARY EEC_SHOTS_DCL_ROM=$DCL_ROM \
EEC_SHOTS_ROM=$ROM EEC_SHOTS_OTHER_ROM=$OTHER_ROM \
EEC_SHOTS_EDIS_ROM=$EDIS_ROM EEC_SHOTS_DIFFERS_ROM=$DIFFERS_ROM EEC_SHOTS_DEF_ROMS=$DEF_ROMS \
    cargo test --release -p eec-ui --features shots shots -- --ignored --nocapture
```

- The build goes to the scratch target directory, never the shared `emulator/target`.
- `EEC_ROUTINES_DIR` and `EEC_UI_SETTINGS` must be set (the test refuses to run otherwise), so the
  user's saved routines and settings are never read or written. The harness selects the theme
  with `theme::apply`, never from the settings file.
- `EEC_LEDGER_INDEX` must be set too (the test refuses to run otherwise), so the user's own
  index of ledgers is never read or written. `shoot.sh` deletes it, and the copies of the ROM in
  `$SCRATCH/shots-beside/`, before each run.
- Each launch's settings file names one library folder, `LIBRARY` (default: the repository's
  `research/09-calibrations`), except shot 59's, which has none; `EEC_LEDGERS_DIR` is left empty
  so it adds none.
- `ROM` defaults to `research/09-calibrations/GUFB/roms/A9L.BIN`,
  `OTHER_ROM` (a strategy whose ledger declares no capability, shots 27-29 and 57) to
  `.../d444a58c/roms/A9P.BIN`, `DCL_ROM` (a strategy that declares DCL only, shot 58) to
  `.../b35a6967/roms/X1L.bin`, `EDIS_ROM` (the native EDIS-6 strategy ANY1, shots 63-67 and 76-91) to
  `.../58665f2f/roms/ANY1.bin`, and `DIFFERS_ROM` (a member its ledger withholds the definition
  from, shots 68-69) to `.../58665f2f/roms/KIP0.bin`, and `DEF_ROMS` (the native EDIS strategies
  whose definitions apply, colon-separated in shot order, shots 70-75) to
  `.../CZAW0-e708e5b1/roms/T4J1.BIN:.../50a1cbf8/roms/VET1.BIN:.../GHAJ0/roms/ANTI.bin`, and
  `VET1_ROM` (VET1 on its engine profile, shots 92-93) to `.../50a1cbf8/roms/VET1.BIN`, and
  `T4J1_ROM` (T4J1 on its engine profile, shots 94-95 and 142-143) to `.../CZAW0-e708e5b1/roms/T4J1.BIN`, and
  `ANTI_ROM` (ANTI on its engine profile, shots 96-97 and 145-148) to `.../GHAJ0/roms/ANTI.bin`. A shot
  whose variable names no file is skipped.
- `SHOTS` keeps only those numbers (the views are still driven in order). `THEMES` is `modern`,
  `retro` or both (the default). The test reports about 2 minutes for both themes (113 s and
  132 s on 2026-11-21); under heavy machine load the same run took 50 minutes of wall time.
- Two more variables pass through from the environment: `EEC_SHOTS_OUT` writes the sets under
  another folder instead of `evidence/` (the same `ui-after/` and `ui-retro/shots/` layout), and
  `EEC_SHOTS_UNITS` is `imperial` (the default), `metric` or `uk`.

## How it works

- Each launch is a fresh `HeadlessAppContext` with the main window at 1280x820 points (54 at
  the window's least width, 1100x820; the Instruments window opens at its own 1240x760, as in
  the app). The test display is 2x; each PNG
  is the 2x render averaged down to 1x, so a shot is the window's size in points.
- Views are reached through the app's own entry points, not clicks: `select_tab`, `start_run`,
  `start_engine`, `set_inputs` (vehicle), `select_routine` and `run_routine`, `open_instruments`,
  and `Instruments::show` (tab, table, curve, λ or AFR). Scrolled views send real scroll-wheel
  events to the centre of the probed panel.
- Time passes in simulated wall time: `EecApp::run_for` runs the run loop's frame (`frame`, the
  body of the 16 ms timer tick) once per tick with a clock that stands still inside the frame, so
  every frame gets its full budget at the selected speed. Each of those frames counts as drawn,
  so the MIL and LSO lamps at a shot light for what was high since that frame's start. Both
  themes see the same machine state
  at every shot, and two runs give the same PNGs but for the overlay scrollbars, which fade on the
  wall clock.
- Each launch turns on reduced motion (`cx.set_reduce_motion(true)`): the kit's springs (the tab
  bars' underline) read the test clock, which moves only when the harness advances it, so
  without it a shot would show the underline still under the previous tab.
- Every launch but one deletes the scratch settings file first, so each starts at the default
  split (the split launch's second half reads back what its first half saved).
- Tooltip shots (26, 28, 29, 38-45, 48 and 61) rest the mouse on the centre of the control's probe
  (`@tb-open`, `@tb-key-cycle`, the Engine segment of `vehicle-select`; `@mask-08`, `@bidi-3`,
  `@readout-ect`, `@ad-meter-8`, `@dash-lamp`, `@key-start`, `@rom-mark`; or a point inside `status-counters`
  or the `@hsi-0` row), advance the test clock past the tooltip delay and wait 0.5 s for the fade. The clock also
  wakes the app's timer task, so they are taken last in their launch, with the emulator paused. The harness binds the app's keys
  (`app::bind_keys`), so tooltips show the bindings.
- Checks the run makes (it fails otherwise): the Vehicle tab's controls column and fault switches
  have the same bounds with the user's controls (12) and with the routine's indicators (25); after
  "Stall and restart" the Engine sliders hold the values set before it (brake 5 %, rollers 3 mph)
  and the engine follows them; the same routine stopped mid-run (Stop) gives back gear N, the
  dyno off and those slider values on the very next draw; with no ROM, Cmd-I and Cmd-R do nothing; with the other ROM (no
  key-cycle profile), Cmd-K leaves a running routine running and the machine uncycled.
- Vehicle checks (05, 10, 12): Manual shows the PIP control and no RPM slider, Engine the RPM
  slider and no PIP control; Engine is chosen by a click in the Vehicle tab's selector; at the
  default height the controls (down to Hot), the fault switches and every readout row end inside
  the bottom panel.
- CPU and disassembly checks (02, 31, 34, 37): running, under 20 % of the register bytes are lit
  (those changed in the last 250 ms), and the PC row is in view with its fill starting after the
  breakpoint gutter (also on the breakpoint stop in 31); with the split dragged up (34) a scroll
  over the CPU column moves the register grid and leaves PC, SP, PSW, the flags and the states
  where they were; a click selects a row, F9 sets and clears a breakpoint there, and with no row
  selected F9 acts at the PC.
- Instruments checks (after 22, with the routine running): the dashboard's lamps are one row
  across the top; the tab bar has the run chip; Space pauses and runs, S and F10 step, and Cmd-I
  opens no second window, all pressed in the Instruments window; a click on the Tables list gives
  it the keys, and Down, End, Up and Home move its selection.
- Copy details checks (46, before the Instruments checks): a click on the Copy button of
  "Injector timing (end of injection)" (`@copy-details-table`) puts its lookup details on the
  clipboard (`# Table 0x9160`, with the ledger entry `[table.inj_timing]`) and raises one toast
  in the Instruments window; a click on the Copy button of "Closed-throttle spark vs RPM" on the
  Curves tab (`@copy-details-curve`) puts `# Curve 0x94AC` there. The first toast is dismissed
  before that click, as its timeout would (the test clock never runs it out, and it covers the
  button).
- Shortcut checks (a launch of their own, no shot): the menu bar is set with the app menu, File,
  Run, View and Window; Cmd-1 to Cmd-5 select the bottom tabs, Alt-Cmd-1 to 3 the right column's
  segments, Ctrl-1 to 3 the speed; Cmd-L puts the keys in go-to (Space there does not run), Esc
  gives them back to the window (Space runs again); View > Theme switches the theme and the menu
  marks it.
- Key checks (47): the toolbar's key and the Vehicle header's are drawn; a click on Off powers
  the ECU off and one on On back up; a pointer held on the toolbar's Start keeps the key at Start
  and let go outside the control springs it back to On; C down presses the starter and C up lets
  it go; `[` steps to Acc and `]` back to On; Start runs the engine and leaves the key at On.
- Checkbox checks (a launch of their own, no shot): in Retro the checked Follow PC box
  (`@follow`) is not the accent, its well has the sunken bevel's grey outer edge, five pixels on
  the tick are the text colour and a point inside the well clear of it the list colour, and the
  unchecked Record box (`@trace-record`) is the list colour, with no tick where the checked one
  has it; in Modern the checked box is the accent. A click on the box and one on the label each toggle Follow PC; a click on Record turns
  it on.
- Crank check (53): from the first Crank frame, a frame at a time, every HSO channel switching
  with a period up to 1.2 s is lit with its frequency and duty on every frame (A9L fires its
  injectors every PIP while cranking, 13.3 Hz at 200 rpm, so these are not slow signals).
- Slow pulse check (55): with no vehicle and the PIP generator at 50 rpm (3.3 Hz, a period over
  half the least window), HSI0 is lit with its frequency and duty on every frame across three
  periods; the run counts the frames where a fixed 0.5 s window would have had no rate, and fails
  if there are none.
- MIL check (56): KOEO with the Bench vehicle at 10x, a frame at a time until it finishes: the
  MIL lights in some frame whose pulse had already ended (the latch clear), which the lamp shows
  because it counts from the frame's start; the shot is that frame, running.
- Phase checks (49-51): from the key Off the phase is Unpowered; the dashboard's key row is
  drawn under its lamps; each shot is taken in the phase it names (Prime with under 0.5 s of the
  prime left, Crank, Warm-up past Atmr1 50); the Vehicle tab has its phase strip and the status
  bar its phase.
- Routine list check (14): a click on the selected routine gives the list the keys; Down, End and
  Home move the selection.
- Right column checks (07, 08, 36): Inputs and Codes are each one click on their segment.
- KOEO check (36): a click on Run KOEO with the Bench vehicle starts the built-in self-test and
  shows its log; at 10x it finishes with no failed check, and the STO line has codes to show.
- Message checks (31-33, 52, 54): a banner is a chip in the toolbar, raised as Open ROM raises it
  (a read of a file that is not there, while A9L runs). With a long error message it and
  its close button (`@banner`, `@banner-close`) lie inside the toolbar, no probed box meets it, no
  panel moves, a click on Inputs still works and the close button clears it; a breakpoint stop shows as
  `Stopped  Breakpoint at XXXX` in the run chip and raises no banner; `zz` in go-to marks the
  field, raises no banner, moves no panel and stays selected (typing replaces it, and that edit
  clears the mark); a routine that ends with its log out of view raises one toast and no banner.
  At the window's least width (1100 points) with A9L under a 54-character file name (54), the
  ROM chip's name is cut short, the toolbar stays one row, the banner is at least its least
  width with its close button inside it, all inside the toolbar, and no panel moves.
- Layout checks (03, 04, 14, 15): every tab, and a running routine, leave the bottom panel, the
  tab bar, the disassembly and the status bar where they were on the Memory tab; in 15 (the
  Engine vehicle, the MIL and a running routine) the status bar is the window's bottom 22 px and
  its counters sit inside the window, clear of the routine segment.
- Split checks (34): a 120 px drag of the split moves it 120 px; every tab keeps that height; a
  drag to the top stops at 60 % of the window; the settings hold the height, and the next launch
  opens with it.
- Break on check (35): a click opens the menu, and a click on its first row turns breaking on
  breakpoints off (the count drops to 2).
- A run of part of a set (`SHOTS`) updates only those shots' entries in `bounds-compare.txt`.
- Each draw records the bounds of every probed box (`theme::probe`: toolbar, status, run-chip,
  status-counters, status-routine, cpu, disasm, periph, right-select, bottom, bottom-tabs,
  vehicle-select, vehicle-readouts, engine-controls, engine-switches, pip-row, rpm-row, cpu-pinned,
  cpu-registers, pc-gutter, pc-fill; Instruments:
  ins-tabs, ins-body, ins-run-chip, dash-lamps; and the `@` hover targets, which are left out of the theme comparison
  because a button's width follows its label in the theme's face). `bounds/NAME.txt`
  beside each PNG holds `name x y w h` per panel in window points. With both themes in one run
  the harness writes `ui-retro/shots/bounds-compare.txt` and fails if any shot's panels differ.
- Same machine in both themes: the run is driven in simulated time only (`EecApp::now` is the
  frame's time inside `run_for`), so each main-window shot must have the same state count and the
  same PC shown in both themes. The harness fails otherwise, naming the shots.

## The views

| Shot | How |
|---|---|
| 01 | Launch with the A9L ROM, paused, Memory tab |
| 02 | Run at 1x, 12 s later (the HSO log is full) |
| 03 | HSO log tab, 1 s |
| 04 | Trace tab, 1 s |
| 05 | Vehicle tab, Manual chosen by a click (from the Bench at launch), 1 s |
| 06 | Right column, State, scrolled to the end |
| 07 | Right column, Inputs (a click on its segment) |
| 08 | Right column, Codes (a click on its segment) |
| 09 | Right column back on State, a scroll over the CPU column (at the default split the register grid fits, so nothing moves) |
| 10 | Engine chosen with a click in the Vehicle tab, 1 s, engine stopped |
| 11 | Start, captured at once |
| 12 | 8 s later, running |
| 30 | 12 with Inputs selected, scrolled to the end (the HSI inputs the engine drives) |
| 13 | 12 with the dyno on (RPM and Rollers in place of Brake) |
| 14 | Routines tab |
| 15 | "Cold start and warm-up" run, 6 s later |
| 25 | The Vehicle tab during 15 (the routine drives the engine) |
| 16 | Instruments while that routine runs: Dashboard |
| 17 | The same, Tables |
| 18 | The same, Curves |
| 19 | Curves: "Closed-throttle spark vs RPM" (live cursor) |
| 20 | Tables: "Open-loop fuel (λ)" (live cursor) |
| 21 | The same table as AFR |
| 22 | Tables with the first undefined table picked, as AFR; every A9L lookup is now defined (f11f35f), so none is read and the tab shows its first table |
| 46 | Tables: "Injector timing (end of injection)", after a click on its Copy button (the toast) |
| 23 | A fresh launch: Run 12 s, vehicle Engine, brake and rollers set, "Stall and restart" run, 1 s, then 25 s at 10x (finished) Retaken in the EDIS E4 leftovers: the routine is polled on its 20 ms grid (`RoutineClock`), so its steps sit on whole grid points (3.50 s, 7.50 s) and the engine went on slightly differently (867.6 rpm at L22) |
| 24 | Launch with `/nonexistent/rom.bin` |
| 26 | 24 with the mouse on Open ROM (tooltip with the binding) |
| 27 | Launch with the other ROM (A9P, beside its stub ledger: the chip reads "A9P"), Run 3 s, Vehicle tab (gated controls disabled: the stub declares no capability) |
| 28 | 27 paused, with the mouse on Key cycle (its definition and the stub's missing-profile tooltip) |
| 29 | 28 with the mouse on the Engine segment (its definition and the stub's missing-profile tooltip) |
| 31 | A fresh launch: Run 2 s, pause, a breakpoint at the PC, Run until it stops there (run chip) |
| 32 | 31 with `zz` entered in the disassembly go-to field (inline error) |
| 33 | 32 with a one-step routine run from the editor on the Memory tab, 3 s (its result as a toast) |
| 34 | A fresh launch, paused, the split between the columns and the bottom panel dragged 120 px up |
| 35 | A fresh launch, paused, a click on Break on in the disassembly header (its menu open) |
| 37 | 35, then a click on a disassembly row (selected) and F9 (a breakpoint on it) |
| 36 | A fresh launch: Run 3 s, Bench (a click), Codes (a click), a click on Run KOEO, then 10x until the routine passes; paused. Retaken in EDIS E4 S4: the routine's check reads `expect codes pass` and its log "codes pass" Retaken in the EDIS E4 leftovers (as 23): the same codes; the CPU panes differ |
| 38 | A fresh launch: Run 2 s, Engine (a click), Start, 6 s, paused; the mouse on the interrupt mask register (its definition tooltip) |
| 39 | 38 with the mouse on BIDI bit 3 (the pin by its signal name, then its port and bit) |
| 40 | 38 with the mouse on the ECT readout row in the Vehicle tab |
| 41 | 38 with Inputs selected (a click), the mouse on A/D meter 8 (the definition, then what drives it) |
| 43 | 41 with the mouse on the rightmost status counter (a tooltip at the window's bottom right corner) |
| 44 | 43 with the right column scrolled, the mouse on the name of HSI pin 0, PIP, which the engine drives (the definition with the pin, then the source) |
| 45 | 44 with the mouse on that pin's frequency and duty |
| 42 | Instruments opened from 45, Dashboard, the mouse on a lamp (taken last in this launch) Retaken in the EDIS E4 leftovers: the lamp's tooltip no longer says it is driven with the self-test output |
| 47 | A fresh launch: Run 2 s, Vehicle tab, Engine (a click); the key Off and On by clicks on the toolbar's key, Start held there and let go outside it, C down and up, `[` and `]`; Start, 6 s, running with the key back at On, paused (the rotary key and VPWR lamp at the left of the header) |
| 48 | 47 with the mouse on the rotary key's Start (its definition tooltip, with C) |
| 49 | A fresh launch: Run 2 s, Engine, Instruments on the Dashboard; the key Off, 0.5 s, On, run a frame at a time until the prime has under 0.5 s left, paused (the key row: the labelled rotary key, the strip with Power-up passed and Prime current) |
| 50 | 49, then Start (until running), run a frame at a time until the phase is Crank, paused |
| 53 | 50 with State scrolled to its end, run a frame at a time through the crank; 10 frames in, paused (the HSO lamps while cranking) |
| 51 | 53, then 10x until warm-up with Atmr1 past 50, paused (the warm-up checklist) |
| 52 | The launch of 31, before it: Run 2 s, Open ROM on a missing `base-tune.bin` (the error chip in the toolbar, A9L still running) |
| 54 | A fresh launch at 1100 x 820 with A9L copied to `shots-beside/long-names/12NC AU1 Ded LPG Sedan-FORD UPDATED maybe(NGIC9Z4).bin` (an extends ledger is written beside the copy; the chip still reads "A9L"): Run 2 s, Open ROM on a missing file with a long name (the ROM name cut short, the banner at its least width) |
| 55 | A fresh launch: Inputs (a click), no vehicle, PIP at 50 rpm, Run 1 s, then a frame at a time; half way, paused (HSI0 lit at 3.3 Hz with its duty) |
| 56 | A fresh launch: Run 3 s, Bench, Codes, Run KOEO, 10x, a frame at a time; the first frame whose MIL pulse had already ended, running (the status bar's MIL lit) Retaken in the EDIS E4 leftovers (as 23) |
| 57 | A fresh launch with the other ROM (A9P) and the identity card open: its stub, every capability `--` |
| 58 | A fresh launch with X1L, Run 3 s, paused, the identity card open: DCL ticked, every other capability `--` |
| 59 | A9L copied to `shots-beside/fresh/`, launched with no library folder and an empty index: a base ledger is written beside it; the card reads Strategy `2c550ab8`, Vehicle `--`, Ledger Written, Library 0 |
| 60 | A9L copied to `shots-beside/copy/`, launched with the library: an extends ledger is written; Vehicle tab (Engine enabled), the card reads A9L (GUFB), Ledger Written, GUFB's capabilities |
| 61 | A9L copied to `shots-beside/mismatch/` beside a copy of A9P's `ledger.toml`: the chip's mark, with the mouse on it ("Ledger does not match this ROM" and the file) |
| 62 | A9L copied to `shots-beside/read-only/`, a folder made read-only (0555), launched with the library: the "Ledger kept for this session" toast |
| 63 | A fresh launch with ANY1 (EDIS-6, beside its ledger), Run 3 s, paused, the identity card open: Strategy ANY1 (58665f2f), Ledger Beside ROM, Definition, Dashboard, Key cycle, Self-test and Engine ticked (checked), DCL `--`; the status bar's MIL drawn disabled (ANY1 names no lamp output). Retaken in EDIS E4 S3, in S4 (ANY1 has a bench, so it opens on the Bench and the 3 s run on it), in S5 (Dashboard ticked), and in S8 (Engine ticked: ANY1 declares engine) |
| 64 | 63 with the card closed, Manual, the A/D inputs of run `lookups_1500` (MAF 0x180, ECT 0x100, ACT 0x180; TP and NDS put back to 0x200 from the bench's KOEO presets), the PIP control at 1500 rpm (75 Hz at 3 PIPs per revolution), Inputs (a click), Vehicle tab, Run 10 s, paused, Inputs scrolled to its end: the last A/D channels and the HSI pins under ANY1's names (PIP lit at 75.0 Hz, KI, BP, STI, A/C, VSS, CID, IDM) and the STI switch enabled; the Vehicle tab's ECU column with the module's readings (RPM 1500) and its lamps, Sequential disabled. Retaken in EDIS E4 S3, in S4 (63's run on the Bench; the Vehicle selector's Bench enabled), in S5 (the ECU column and lamps on), and in S8 (the Vehicle selector's Engine enabled). Retaken in EDIS E4 S10: the Vehicle tab's phase strip is ANY1's own (Warm-up, mid band, Atmr1 9/50, Atmr2 9/50, the EGO item disabled), not an estimate |
| 65 | 64 with State (a click) scrolled to its HSO chips under ANY1's names (TCC, DOL, KTS, SAW, INJ1, INJ2, ISC, STO), the switching ones lit with their rates; the HSO count is every command fired, never "log full" (ANY1's STO is on HSO 9, so the machine keeps its HSO log from filling). Retaken in EDIS E4 S3, in S4, in S5 and in S8 (as 64). Retaken in EDIS E4 S10 (as 64) |
| 66 | Instruments from 65, Tables: "Load-management spark, sea level" (0xD0EE) with its live cursor and its confirmed badge (checked). Retaken in EDIS E4 S5 (the Dashboard tab enabled) |
| 67 | The same, Curves: the first defined curve the run has read, with its live input. Retaken in EDIS E4 S5 (as 66) |
| 68 | A fresh launch with KIP0 (a member ANY1's ledger withholds the definition from), Run 3 s, paused, the identity card with the mouse on the Definition row (`--`, "No definition for this ROM"); Self-test, Dashboard and Engine ticked. Retaken in EDIS E4 S3, in S4 (KIP0 opens on the Bench, its ledger's), in S5 (Dashboard ticked), and in S8 (Engine ticked) |
| 69 | Instruments from 68, Tables: the first table read, raw (no definition). Retaken in EDIS E4 S4 (as 68), and in S5 (the Dashboard tab enabled) |
| 70 | T4J1 (EDIS-6, beside its ledger) from 73 with the card closed, Manual, the census's warm A/D inputs (VCAL 512, VPWR 700, MAF 130, TP 180, ECT 130, ACT 560, EGO 200 counts), the PIP control at 1500 rpm (3 PIPs per revolution), Vehicle tab, Run 5 s, paused; Instruments, Tables: the first defined table the run looked up with its column count and confirmed (checked), Base spark A, with its live cursor (Load 4915, RPM 1500). Retaken in the T4J1 profile: Base spark A live at load 4915 counts, 1500 rpm, 35.0°, the same scene; T4J1 now has its engine profile, so the Vehicle selector would offer its Bench and Engine |
| 71 | 70 for VET1 (EDIS-6, 3 PIPs per revolution). Retaken in the VET1 profile: Base spark A live at load 4915 counts, 1500 rpm, 34.0°, the same scene; VET1 now has its engine profile, so the Vehicle selector would offer its Bench and Engine |
| 72 | 70 for ANTI (EDIS-4, 2 PIPs per revolution). Retaken in the ANTI profile: the same scene; ANTI now has its engine profile, so its bench and plant gates are open |
| 73 | A fresh launch with T4J1, Run 3 s, paused, the identity card: Ledger Beside ROM, Definition ticked, Dashboard, Self-test, Key cycle, Engine and DCL `--` (checked) Retaken in the EDIS E4 leftovers: T4J1's short name is its catch code, so the toolbar chip reads T4J1 and the card "T4J1 (CZAW0-e708e5b1)", as the Instruments window names its definition. Retaken in the T4J1 profile: the card reads '94-95 Thunderbird 3.8, Ledger Beside ROM, Library 1, and Definition, Dashboard, Self-test, Key cycle and Engine ticked, DCL `--` (checked: every capability but DCL); the State pane's DUCE row under the card |
| 74 | 73 for VET1. Retaken in the VET1 profile: the card reads 1994 Ford Explorer 4.0 OHV V6, automatic, Ledger Beside ROM, and Definition, Dashboard, Self-test, Key cycle and Engine ticked, DCL `--` (checked: every capability but DCL); the State pane's DUCE row under the card |
| 75 | 73 for ANTI. Retaken in the EDIS E4 leftovers (as 73): ANTI, "ANTI (GHAJ0)". Retaken in the ANTI profile: the card reads Escort RS Cosworth 2.0 turbo, Ledger Beside ROM, and Definition, Dashboard, Self-test, Key cycle and Engine ticked, DCL `--` (checked) |
| 76 | A fresh launch with ANY1, Vehicle tab, Manual (a click; MAF, TP and NDS put back to 0x200 from the bench's KOEO presets), Inputs scrolled to its end, STI grounded by a click on its switch, Codes (a click), Run at 10x past 70 s emulated and on to the end of the slow code being sent (79.2 s), paused: the fast block decoded from HSO 9 with its digits back in order, on demand 159 121 522 539 226 565 556, memory 512 on the next line (checked), the slow block 159 121 522 539 226; the MIL row and the status bar's MIL drawn disabled (checked: no lamp output). Retaken in EDIS E4 S4 (the Vehicle selector's Bench enabled), in S5 (the Vehicle tab's ECU column and lamps on, Sequential disabled), and in S8 (the Vehicle selector's Engine enabled). Retaken in EDIS E4 S10: the status bar's phase is ANY1's own, not an estimate |
| 77 | 76 with the mouse on the status bar's MIL ("No lamp output for this strategy"). Retaken in EDIS E4 S4, S5 and S8 (as 76). Retaken in EDIS E4 S10 (as 76) Retaken in the EDIS E4 leftovers: the MIL's definition no longer says it is driven with the self-test output, which "No lamp output for this strategy" contradicted |
| 78 | 76, HSO log tab: the latest commands (HSO 9's among them), the log not full (checked) |
| 79 | A fresh launch with ANY1, Vehicle tab, Bench (a click), Run 3 s, Codes (a click), a click on Run KOEO, then 10x until the routine ends; paused: fast and slow blocks on demand 111, memory 111 (checked: the fast block 111 10 111), the routine's log with "codes pass" and 1 passed (checked) Retaken in the EDIS E4 leftovers (as 23): the same codes |
| 80 | 79 with Inputs (a click) scrolled to the HSI pins: IDM (HSI 7) lit at 2000 Hz (checked) and A/C (HSI 4) unlit, held low (checked), both indicators driven by the bench (checked), BP lit at 159 Hz Retaken in the EDIS E4 leftovers (as 79) |
| 81 | A fresh launch with ANY1, Vehicle tab, Manual (a click), every A/D channel at 0x200 and then run `closed_loop`'s (OCC 0x100, EGO2 0x20, MAF 0xA0, TP 0xC0, ECT 0x8C, ACT 0x268, NDS 0x100, EGO1 0x20, EVP 0x60), A/C (HSI 4) low, the PIP control at 2000 rpm, 10x past 25 s emulated (26.4 s), paused; Instruments, Dashboard: the module's RPM 1998 (checked), CLOSED LOOP lit through the inverted open-loop flag (checked), SEQUENTIAL disabled (checked: the profile maps no `fuel_in_sync`), CHECK ENGINE disabled (no lamp output). Retaken in EDIS E4 S10: the key row's strip is ANY1's own (Closed loop, Warm-up 19.8 s), with no Estimated, so the key row's centred content moved 21 px left. Retaken in the EDIS E4 branch review: Target AFR has a value (ANY1's own stoichiometric 14.64, `scalar.stoich`) where it read -- Retaken in the EDIS E4 leftovers: the tachometer's red zone starts at ANY1's rev limit, 5202 rpm (its half-fuel PIP period, `scalar.rev_half_period`, at 3 PIPs per revolution), where it was 6000 for every strategy |
| 82 | 81 with the mouse on SEQUENTIAL: its definition, then "No such flag in this strategy". Retaken in EDIS E4 S10 (as 81). Retaken in the EDIS E4 branch review (as 81) Retaken in the EDIS E4 leftovers (as 81) |
| 83 | A fresh launch with ANY1, Vehicle tab, Engine (a click; enabled, ANY1 declares engine), Start, on to 8 s emulated (8.2 s), paused: the engine running at idle (1708 rpm, the module's 1708); the fault switches SAW disconnected and Coil A-C open (no Signature PIP) (checked); the engine column's Ignition EDIS-6, Spark output SAW 770.4 µs = 30.00°, Coil firings A, B and C (checked); Synced off (checked). Retaken in EDIS E4 S9: ANY1 runs on its own engine, the 4.0 OHV (Fuel 6.92 lb/h, λ 1.098 against the 0.875 target: the plant's generic cold-fuel loss at 20 °C), and in the S9 review (bank-fire fuel weighted by each pulse's age: Fuel 6.87 lb/h, λ 1.099). Retaken in EDIS E4 S10: the Vehicle tab's strip and the status bar's phase are ANY1's own |
| 84 | 83 with the dyno on at 2500 rpm, Run 3 s, paused, State (a click) scrolled to its HSO chips: SAW (124.9 Hz), INJ1 and INJ2 (41.7 Hz) and ISC (160.0 Hz) lit with their rates (checked), the module's RPM within 1 % of 2500 (checked). Retaken in EDIS E4 S9 (the 4.0 OHV: CAM entries 1, so the State scroll moves 18 px), and in the S9 review (the module's RPM 2496). Retaken in EDIS E4 S10 (as 83) |
| 85 | Instruments from 84, Dashboard: the Spark gauge with the commanded and fired advance (32.0 / 31.9; a fired advance checked), RPM 2500, DYNO lit. Retaken in EDIS E4 S9 (the 4.0 OHV: Injector PW 1.93 ms, MAF 88.0 lb/h), and in the S9 review (the same readings). Retaken in EDIS E4 S10: the key row's strip is ANY1's own. Retaken in the EDIS E4 branch review: Target AFR has a value (ANY1's own stoichiometric 14.64, `scalar.stoich`) where it read -- (13.50: Lambse1 × 14.64) Retaken in the EDIS E4 leftovers (as 81) |
| 86 | A fresh launch with ANY1, Vehicle tab, Engine (a click), Hot (a click), Start, 10x past 30 s emulated (31.2 s), paused: ANY1 idling on its own engine, the 4.0 OHV, at 872 rpm (checked: 650-1500, coolant above 85 °C), Closed loop lit (checked), the Engine and ECU columns (λ 1.012 / 1.009 against the 1.007 target, Injector PW 2.54 / 2.54 ms, ISC duty 33 %, Fuel 3.39 lb/h, SAW 1080.0 µs = 17.81°, Coil firings A, B and C). Retaken in the S9 review (bank-fire fuel weighted by each pulse's age). Retaken in EDIS E4 S10 (as 83) |
| 87 | A fresh launch with ANY1, Vehicle tab, Engine (a click), Start, 6 s, Codes (a click), a click on Run KOER, then 10x until the routine ends; paused (144.9 s): the routine's log with 2 passed, none failed (checked, as `engine_any1`'s `routines_any1_koer` pins it): L17 codes pass after the routine's dynamic-response goose (L12-L15, 60 % throttle for 1 s about 66 s after STI) and L18 the engine running when the routine ends (checked); the Codes column's fast block on demand 111 (checked) and the slow block 111. Retaken in the EDIS E4 branch review: before it the routine gave no goose (L12 failed on 538) and the engine stalled before L13 (a rich pulse pair about 62 s after STI, λ 0.49 for a cycle, under the plant's hard limit of λ 0.5; the plant now burns a rich charge partly once the engine runs). The status bar reads 0 rpm, Key-on: the shot is taken up to 10 s after the routine ends. Retaken in the EDIS E4 leftovers: the routine is polled on its 20 ms grid, so its log (30.02, 31.86, 95.86, 96.86, 131.86 s) is `the_koer_routine_runs_on_a_running_any1_in_the_ui`'s to the hundredth. About 4.1 s after the routine opens STI the strategy starts over by itself (self-test state 27, 0x422B, then 0x44A3; no watchdog reset or power cycle; ANY1.md section 11.14) and fuels as at a start while the engine still turns (Crank above 600 rpm, pinned by that test); the engine dies there, as in that test's run (`research/05-hardware-io/edis-native/tools/runs/koer-restart/final-timing.txt`: Off 0.3 s after the restart; the plant's rich limit, INFERENCE) |
| 88 | A fresh launch with ANY1, Vehicle tab, Engine (a click; the key on, the engine stopped, checked), Run 1 s, Codes (a click), a click on Run KOEO, then 10x until the routine ends; paused (60.4 s): the routine's log with L8 failed on 226 10 111 (checked, as `routines_any1_koeo` and `any1_koeo_with_the_engine_plant` pin it: ANY1 does not take the EDIS's key-on heartbeat as IDM), fast on demand 226, memory 111 (checked). Retaken in EDIS E4 S10 (as 87) Retaken in the EDIS E4 leftovers (as 23): the same codes |
| 89 | A fresh launch with ANY1, Vehicle tab, Engine (a click), Hot (a click), Instruments on the Dashboard, Start, a frame at a time to Warm-up with Atmr1 3 (3.0 s emulated), paused: the key row's strip, the strategy's own (not estimated, checked), Power-up 0.12 s, Prime 0.39 s and Crank 0.22 s passed (Underspeed came between Crank and Warm-up), After-start not reached (checked), Warm-up current; the detail line Atmr1 3/20 (the hot band), EGO drawn disabled with no value (checked: ANY1 has no EGO switch count; its tooltip ends "No such flag in this strategy"), Chkair on, Iscflg 2. Retaken in the EDIS E4 branch review: Target AFR has a value (ANY1's own stoichiometric 14.64, `scalar.stoich`) where it read -- (13.38) Retaken in the EDIS E4 leftovers (as 81) |
| 90 | 89 on at 10x to Closed loop (20.1 s emulated, Atmr1 20, checked), paused: the key row's strip with Warm-up 19.1 s passed and Closed loop current, CLOSED LOOP lit; 867 rpm. Retaken in the EDIS E4 branch review: Target AFR has a value (ANY1's own stoichiometric 14.64, `scalar.stoich`) where it read -- (13.83); CLOSED LOOP is the phase's closed loop (R98.2 clear with every chain item passing) Retaken in the EDIS E4 leftovers (as 81) |
| 91 | 90 with the dyno at 2500 rpm and the throttle at 60 % (the step of run `hltmr_step`), 10x until the loop opens (47.0 s emulated), paused, the main window's Vehicle tab: the strip's Open loop in WARN with the region Part and the reason High load 11.12/11 (checked: the reason, and the RPM window's timer at its 11 s limit), and the status bar's phase Open loop |
| 92 | A fresh launch with VET1 (`VET1_ROM`, the 1994 Explorer's sequential EDIS-6 strategy), Vehicle tab, Engine (a click), Hot (a click), Start, 10x until the module closes the loop and 40 s past it (60.2 s emulated), paused: 788 rpm (checked: idling in closed loop, 650-1500), Synced and Sequential lit (the plant drives CID; checked), the MIL off (checked: no stored code), the strip's Warm-up 19.4 s passed and Closed loop current; the readouts' ECU column (ECT, ACT, MAF 60, Spark 21.2°, Injector PW 4.08 ms, Battery 14.25 V, Baro 28.0 inHg, λ target 1.040) and Ignition EDIS-6 with the SAW; the State pane's LSO lamps under VET1's names (TAD, SS 3-4, TAB, STO, WAC, FP) and the DUCE row: ISC 60 % lit, EVR, CANP and TCC at 0 % (checked: the row is drawn). Retaken in the VET1 profile review: the idle-air valve flows by the ledger's `isc_flow`, so the key-alone Hot start idles on past the loop closing (it stopped about 3 s after it), and CID is driven (code 214 and the MIL are gone) |
| 93 | A fresh launch with VET1 on the Bench, Run 3 s, Codes (a click), a click on Run KOEO, 10x until the routine ends (62.4 s emulated): the routine's log with L8 `codes pass` passed (checked) and the trouble codes 111, separator, 111 in both the fast and slow blocks (checked: the fast block). STI is VET1's A/D line, ad11, held at its grounded counts by the switch |
| 94 | 92 for T4J1 (`T4J1_ROM`, the 1994-95 Thunderbird 3.8's sequential EDIS-6 strategy): Engine (a click), Hot (a click), State (a click), Start, 10x until the module closes the loop and 40 s past it (50.1 s emulated), paused: 720 rpm (checked: idling in closed loop, 650-1500, ISC above 5 %), Synced and Sequential lit (the plant drives CID; checked), STO low (checked: no stored code), the strip's After-start 8.71 s passed and Closed loop current with Idle; the readouts' ECU column (ECT 196 °F, ACT 94 °F, MAF 55, Spark 18.0°, Injector PW 2.49 ms, Battery 14.25 V, Baro 30.0 inHg, λ target 0.980) and Ignition EDIS-6 with the SAW; the State pane's LSO lamps under T4J1's names (STO, LSO6, FP) and the DUCE row: ISC 25 % and HEDF 100 % lit, EVR and CANP at 0 % (checked: the row is drawn) |
| 95 | 93 for T4J1 (62.4 s emulated): L8 `codes pass` passed (checked) and the trouble codes 111, separator, 111 in both the fast and slow blocks (checked: the fast block). STI is T4J1's A/D line, ad11, held below 559 counts by the switch; the bench's IDM line is the EDIS key-on pulse (64 µs low every 262 ms) and OCC follows the fan outputs on HSO 6 and 7 |
| 96 | 92 for ANTI (`ANTI_ROM`, the 1994-96 Escort RS Cosworth's sequential EDIS-4 strategy): Engine (a click), Hot (a click), State (a click), Start, 10x until the module closes the loop and 40 s past it (65.1 s emulated), paused: 870 rpm on the Engine and ECU columns (checked: idling in closed loop, 780-1500, ISC above 5 %), Synced and Sequential lit (the plant drives CID; checked), the MIL off (checked), the strip's Warm-up 19.2 s passed and Closed loop current with Idle (no after-start phase); the readouts (ECT 196 °F, MAF 40, Spark 13.5°, Injector PW 2.82 ms, Baro 28.6 inHg: the key-on MAP sample, λ target 1.106) and Ignition EDIS-4 with the SAW, coil firings on A and B; the State pane's LSO lamps under ANTI's names (STO, LSO6, FP) and the DUCE row: ISC 41 % lit, EVR, CANP at 0 % (checked: the row is drawn). Retaken when the ledger's fmem moved from Re0 to Rdc: the strip no longer shows an FMEM badge (Re0 reads 0x40 at hot idle; Rdc 0). Retake owed to the macOS harness (boost plan B4): ANTI now reads its MAP from the plant, so Baro reads the true baro (29.9 inHg), the MAP row gains the module's column and the engine runs with its turbo |
| 97 | 93 for ANTI (62.4 s emulated): L8 `codes pass` passed (checked) and the trouble codes 111, separator, 111 in both the fast and slow blocks (checked: the fast block). STI is ANTI's A/D line, ad11, held below 559 counts by the switch; the bench's IDM line is the EDIS key-on pulse, MAP on HSI 2 is at 152 Hz and OCC follows the pump, the wastegate valve on HSO 6 and the canister purge on DUCE 2 |
| 142 | T4J1 (`T4J1_ROM`) with its Roots supercharger (boost plan B2): Vehicle tab, Engine (a click), Hot (a click), State (a click), Start, 10x until it runs, the dyno at 3000 rpm and the throttle at 100 % from the sliders, 15 s, paused: the Boost group (checked: boost above 40 kPa, Bypass 0 % open, Boost solenoid above 90 %, LSO 4 set) with MAP in the Engine column, Blower speed and Charge temp; the State pane's LSO lamps with SBS lit. On Linux (`shoot-linux.sh`, 2026-11-26) the same view read MAP 54.1 inHg, Boost 24.2 inHg, Blower 7375 rpm at 2950 rpm, Charge 121.8 °F, 307 lb·ft |
| 143 | 142 with the throttle at 20 %, 10 s: MAP below baro (checked: boost below 0), Bypass open (checked: above 90 %), Boost solenoid 0 % (checked: below 10 %), SBS dark. On Linux: MAP 21.0 inHg, Bypass 100 % open |
| 144 | A naturally aspirated engine (`ROM`, A9L): Vehicle tab, Engine (a click), Hot (a click), Start, 10x until it runs, 3 s, paused: the Boost group's rows drawn muted with dashes, the mouse on Boost (its definition, then "Naturally aspirated: this engine has no supercharger or turbo") |
| 145 | ANTI (`ANTI_ROM`) closing its own boost loop (boost plan B4): Vehicle tab, Engine (a click), Hot (a click), State (a click), Start, 10x until it runs, the dyno at 4500 rpm from the sliders with the rollers at 60 mph (the `engine` settings), the throttle at 100 %, 15 s, paused: the MAP row with its Engine and ECU columns (checked: within 3 kPa of each other and within 10 kPa of the module's target 0x02E4), Boost, Turbo speed, Wastegate, Boost solenoid, Charge temp; no code stored (checked). Owed to the macOS harness. On Linux (the sliders put the dyno at 4250 rpm and the rollers at 48 mph, throttle 99 %): MAP 55.6 inHg on both the Engine and ECU columns, Boost 25.7 inHg, Turbo speed 121 krpm, Wastegate 36 % open, Charge temp 114.7 °F (the module's ACT 116 °F: it reads the charge air), Baro 29.9 inHg, the MIL off |
| 146 | 145 with the Inputs pane: HSI2 (BP, the MAP sensor) lit at its frequency. Owed to the macOS harness. On Linux the pane opens on its A/D rows (MAF 792, TP 893 counts); HSI2 is below them and the Linux script has no scroll step |
| 147 | Instruments from 145, Tables: the boost target (0xC5E0, "Boost target (TP x RPM)") with its live cursor at full throttle and 4500 rpm. Owed to the macOS harness. On Linux: Live, TP above closed 700 A/D counts at 4245.9 rpm, cell 189 (the 700 row, 4350 column) |
| 148 | 145 with "Wastegate stuck shut" on (the `engine` settings), the Codes pane, 10x until the overboost cut (Reb.6), 2 s more, paused: code 353 stored (checked: index 67 at 0x0760), as `anti_overboost_cuts_fuel` pins. Owed to the macOS harness. On Linux (`shoot-linux.sh`, 2026-11-26, Engine panel, the emulator at about 1.3x on the software renderer): the wastegate 0 % open, open loop, MAP 64.2 inHg on both columns (217 kPa) while the fuel cut cycles (the plant peaks at 274 kPa and the cut holds it about 219 kPa: a probe of the same hold); the Codes pane lists codes from a self-test's output, so 353 shows there only after one |
| 149 | Instruments from 145, Dashboard (boost plan B5): the seventh small dial, MAP (the ECU's `[readings] map`, inHg or kPa by View > Units, the charged scale 0-90 inHg), live, and in the centre column the boost solenoid's duty bar under its name, WGCV (checked: the dial and the bar are drawn). On Linux (`shoot-linux.sh`, 2026-11-26, 4250 rpm, 99 %): MAP 55.9 inHg, WGCV 45 %, spark 9.8 / 9.7 (ANTI's spark limit at this load: `trace-8.md` §9). Owed to the macOS harness. The centre column's sixth tile is now the injector duty bar (the busiest injector's open share of the engine cycle, measured on the plant's injector pins; warning colour from 85 %), beside WGCV: on Linux at 4250 rpm, 19.85 ms, 70 % (checked: 19.85 ms of a 28.2 ms cycle); A9L at idle 3 % with the boost bar dimmed. Every Dashboard shot is a retake owed |
| 150 | 149 with the mouse on the MAP dial: its definition ("Manifold absolute pressure", the ECU's own reading). Owed to the macOS harness (the Linux script's hover shows no tooltip in Instruments) |
| 151 | 21 as the 3-D surface (Grid / 3D, the default view): the open-loop fuel table in AFR, its breakpoints on the floor, the value as height, the axis names on the plot (Perload, ECT (°F), Open-loop fuel (AFR)), the live lookup marked on the surface; taken after 21, the shots after it see the grid again |
| 151 | 144, then Instruments, Dashboard, the mouse on the MAP dial: A9L maps no MAP reading, so the dial (the 0-35 inHg naturally aspirated scale) and the "Boost solenoid" bar are drawn dimmed with `--`, the tooltip "No such reading in this strategy". On Linux (A9L at idle): both dimmed with `--` as described. Owed to the macOS harness |
| 152 | The Hex window (View > Hex, HX1) on A9L at its open: one segment, 0x2000 (the reset vector) selected and scrolled into view, bytes coloured by region, the overview strip, the footer `2000 (1 byte)  code`; the Inspector tab (at, u8, s8, binary, u16, s16, hex, instruction `nop`) and the Watchpoints section (Write, Change, Read, Access; Watch selection; No watchpoints). Owed to the macOS harness. On Linux (`shoot-linux.sh`, `EEC_UI_OPEN=hex`, 2026-11-29): as described, both themes |
| 153 | 152, Definition tab, a click on "Base part-throttle spark": the tree (tables, curves, scalars, flags, RAM with live values) and spark_base selected; the hex rows fitted to its 10 columns from 0x9574 (checked: each table row one hex row), footer `9574 - 95C3 (0x50 \| 80 bytes)  table.spark_base row 7 col 9`. On Linux: as described |
| 154 | 153 with the decoded column on Units: the table's cells in degrees (0x70 → 28) beside its rows, other bytes as dots. On Linux: as described |
| 155 | 153, Bookmarks tab, Add bookmark: the selection kept as "Base part-throttle spark" with its range, saved in the strategy's notes. On Linux: the bookmark listed, its notes file written to the run's ledger folder copy |
| 156 | 153, Data tab, Count reads on, 6 s of the running module: Checksum (Range 2000-9FFF, table 786A; Sum 0000, holds), the selection's word and byte sums, SHA-256, strategy and calibration ids; Read (692 bytes, 144 in entries); Read, not defined (2020, 2022-2031, 225F-2283, ... with their reads); the plot over the range (classes band, entropy bars, reads band) and the histogram. On Linux (KOEO, no plant): as described |
| 157 | Find tab, Code, `ad3w *,Rf6,4e`: 1 found, 6350 `ad3w R30,Rf6,4e`. On Linux: as described |
| 158 | Data tab's first undefined read (2020) clicked, Inspector, Read, Watch selection: the watchpoint `2020 read` listed (reads 4271) |
| 159 | The main window after 158: the run stopped, the run chip `Stopped  Read of 2020 at 84F9`, the disassembly at 84F9 `ldb R1a,[R0+2020]`; the toolbar's Over and Out beside Step. On Linux: as described |
| 160 | RUTH (8065) in the Hex window at its open: the bank selector (0000-1FFF, Bank 0, Bank 1, Bank 8, Bank 9) on Bank 8, addresses printed `8:2000`. On Linux: as described, both themes |
| 161 | 160, Bank 1, Definition, the first table (sol_pattern_a, 1:2102, 6x8): the rows fitted to its 6 columns. On Linux: as described |
| 162 | 161, Data, Count reads, 8 s: Checksum (Range 8:2000-FFFF, 1:2000-9FFF, ... by the code's sum loops; 0000, holds); bank 1's reads and its read-not-defined runs. On Linux (KOEO): as described |
| 163 | Find, Code, `ad2w *84b2`: 1 found, 8:24F1 `ad2w R34,84b2` (the background task table's index); clicked, Bank 8 selected and the instruction's bytes shown. On Linux: as described |
| 164 | Bank 1, Data, the first undefined read clicked, Inspector, Read, Watch selection: `1:2069 read`; the main window's run chip `Stopped  Read of 1:2069 at 8:3B5C`. On Linux: as described |
| 165 | The Authoring window (View > Authoring, LW2) on A9L running (the app's `--run`), the third row (Curve 0x8CDE) clicked: the board of the 15 lookups the run has read, each with its entry (`function.rpm_scale`) and layout, `15 of 15 named, 0 changed, 0 to fix`; the define panel with the entry's keys as the definition file has them (addr `"0x8CDE"`, name, group, width, scales, `reference`, label `"FACT"`, src) and Show in Hex; Changes: No changes. The file is GUFB's `ledger.toml` (the ROM's own extends ledger names it). Owed to the macOS harness. On Linux (`shoot-linux.sh`, `EEC_UI_OPEN=authoring`, 2026-11-29): as described, both themes |
| 166 | 165, Show in Hex: the Hex window opens with 0x8CDE selected and centred, the rows fitted to the curve's word pairs (4 bytes), the footer `8CDE (1 byte)  function.rpm_scale point 0 x`. On Linux: as described |
| 167 | 165, Run census (bench), then the first row clicked: the six calls no run reached first (`Table at 0x49E2 ... Curve at 0x6381`, Not reached, the panel: "The call's table is chosen at run time"), then the read lookups with their conditions (`koeo crank idle part wot decel cold`), `113 of 113 named`, footer `Census: 113 of 113 named`. On Linux: as described, both themes |
| 168 | RUTH (8065) in the Authoring window, running, the third row clicked: banked rows (`Curve 1:0x2162`, `function.f_2162`), `172 of 172 named`, Engine checked and dimmed (an 8065 runs only the engine conditions), the panel's addr `"1:0x2162"`. On Linux: as described, both themes |
| 169 | 168, Run census: the calls no run reached with their banked call sites (`Table at 0:0x9C52`, `Table at 8:0x635E`, `Table at 9:0x37BC`), `357 of 357 named`. On Linux (about 4 minutes on the software renderer): as described, both themes |
| 170 | 168, Show in Hex: the Hex window on Bank 1 with 1:2162 selected, rows fitted to word pairs, footer `1:2162 (1 byte)  function.f_2162 point 0 x`. On Linux (Retro): as described |
| 171 | The Program window (View > Program, AN1) on A9L running (`--run`): `257 functions`, the list (entry, entered from, instructions, runs since the load: 2000 reset, 222E call, table, 25B9 vector 0x201A, ...), Find function, Ran only; below, Slice and Find a RAM value (Byte/Word, Start, Changed, Same, Up, Down, Value, Times, Equals). Owed to the macOS harness. On Linux (`shoot-linux.sh`, `EEC_UI_OPEN=program,coverage`, 2026-11-30): as described, both themes |
| 172 | 171, the row 2A4C clicked: `2A4C  170 instructions, 533 bytes`; the drawn call graph (27CA on the left, 2A4C selected in the middle, 24F9, 2A3E and 2C6E on the right, an edge to each); Called from 27CA at 28D4, 2900, 29C6; Calls; References (3 calls); Blocks. On Linux: as described, both themes (a level edge drew nothing until it became a 1 px bar; the selected row lost its fill under the pointer until hover was kept off it) |
| 173 | 172, Slice of 029A: `0x029A: 1072 instructions, 89 RAM bytes, 152 calibration addresses (67 tables and curves), 6 lookup calls with the address in a register`, the entries in a box of their own (table.spark_base, table.spark_lom_sea among them); then Start: `Step 1: 4084 candidates` with names (`0024=34816 ram.wot`). On Linux: as described (Modern) |
| 174 | The main window on A9L with View > Coverage (`EEC_UI_OPEN=coverage`): the coverage strip beside the gutter, coloured by runs; an address with references marked `2A4C ←`, and hovering 2A6E lists `1 reference to 2A6E / jump from 2A68`. On Linux: as described (Retro: the strip and arrows, not hovered) (the arrow ran into the bytes until the address cell was widened) |
| 175 | RUTH (8065) in the Program window, Find function `8:271D`: `1004 functions`, the list scrolled to `8:271D lookup word function`; the call graph with 12 callers in bank 0 (0:7107 ... 0:AA4C) and `69 more` in a row of its own, and the callee 8:276E; Called from `0:7107 at 0:71F2`. On Linux: as described, both themes (the `more` node overlapped the last caller until it got its own row) |
| 176 | 175, Slice of 121E: `0x121E: 7765 instructions, 890 RAM bytes, 747 calibration addresses (299 tables and curves), 28 lookup calls with the address in a register`, the list in a scrolling box of five rows (it filled the window until bounded); Start: `Step 1: 4078 candidates` from 0x0024. On Linux: as described, both themes |
| 177 | RUTH's main window after 175: the disassembly at `8:271D ←` with the coverage strip; hovering it: the bank definition, then `175 references to 8:271D`, `call from 0:71F2` ... `159 more`. On Linux: as described (Modern); Retro shows the strip and arrows |

The `ui-before-5287289/` set predates this harness: it was taken by driving the app on the
desktop (`screencapture` of the window, 1280x852 with the title bar), so its shots are 32 points
taller than the harness's and its timings are wall-clock.

## On Linux

`ui/shoot-linux.sh ROM OUT_DIR STEPS` drives the real app with no desktop:
- Xvfb gives it a display, and Mesa's software Vulkan (lavapipe) renders.
- xdotool clicks, hovers and types, and ImageMagick's `import` captures a window by its title.

It is for seeing a change on any Linux machine. The evidence shots stay with `shoot.sh`.

`EEC_UI_OPEN` (default `instruments`; also `hex`, `authoring` and `program`, comma-separated; `coverage` turns on the disassembly's coverage strip) opens windows at start, and `THEME` (`modern`, `retro`) sets the theme for the run. It stands in for the menu bar, which GPUI draws only on macOS. The script spreads the windows because there is no window manager.

Nothing of the user's or the repository's is written:
- The routines, the settings and the ledger index go to `OUT_DIR`.
- The library (`LIBRARY`, default the repository's) is given for that run only.
- The app opens a copy of the ROM in `OUT_DIR/rom/`, so a ledger written beside it lands there.

The step language (`wait`, `shot`, `screen`, `names`, `click`, `hover`, `type`, `key`) is in the script's header.

Off macOS the mono faces are DejaVu Sans Mono (Modern) and Liberation Mono (Retro). Without them GPUI fell back to a proportional face, and every column the UI lines up broke.

### HX3 on Linux (2026-11-30)

`ui/shoot-linux.sh` runs, not committed, with `EEC_UI_OPEN=hex,authoring`, Modern and Retro, A9L
and RUTH (four runs, 12 shots each pair of themes), to see the HX3 port:
- **Authoring, Text and Preview.** Text shows the session's draft (the ledger file) in place of
  the define panel, Preview on. A section typed at the end of the text (`[scalar.hx3_demo]` at
  0x9E5A on A9L, `1:0x2362` on RUTH, a screenshot demo, never written) is applied when typing
  pauses: the header reads "1 changed", and the console says "Loads". A line `bogus = 1` typed
  into it then gives "1 to fix" and, in the console, `line 4701: scalar.hx3_demo.bogus: unknown
  key 'bogus'` on A9L (`line 13663` on RUTH): the editor's own line numbers.
- **Hex, the preview.** On A9L the byte 0x9E5A takes the scalar colour and the Inspector reads
  `at scalar.hx3_demo`, with no reload, while the preview is on.
- **Hex, View tab.** A9L `table.adaptive_cells`, Signed: a 9 × 10 heat-coloured grid, "10 from
  the code" (the row stride; the bytes alone say 2). `function.crank_pw` as a Curve with word
  pairs and Signed: the plot (its ±32767 end points squash the middle) and the nine pairs, then
  as Words. RUTH, bank 1 (the hex view on Bank 1): `table.tp_air` 10 × 10 "10 from the run" and
  `table.hego_delay` 8 × 4 "4 from the run".
- Retro draws the same with its palette: the grid's cells keep dark text on the lighter heat
  colours.
