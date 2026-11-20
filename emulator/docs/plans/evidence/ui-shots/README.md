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
EEC_UI_SETTINGS=$SCRATCH/shots-ui-settings EEC_SHOTS_ROM=$ROM EEC_SHOTS_OTHER_ROM=$OTHER_ROM \
    cargo test --release -p eec-ui --features shots shots -- --ignored --nocapture
```

- The build goes to the scratch target directory, never the shared `emulator/target`.
- `EEC_ROUTINES_DIR` and `EEC_UI_SETTINGS` must be set (the test refuses to run otherwise), so the
  user's saved routines and settings are never read or written. The harness selects the theme
  with `theme::apply`, never from the settings file.
- `ROM` defaults to `research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.BIN`,
  `OTHER_ROM` (a strategy with no ledger profile, shots 27-29) to `.../eecanalyzer/GUF1/A9P.BIN`.
- `SHOTS` keeps only those numbers (the views are still driven in order). `THEMES` is `modern`,
  `retro` or both (the default). Both themes take about 80 s.

## How it works

- Each launch is a fresh `HeadlessAppContext` with the main window at 1280x820 points (the
  Instruments window opens at its own 1240x760, as in the app). The test display is 2x; each PNG
  is the 2x render averaged down to 1x, so a shot is the window's size in points.
- Views are reached through the app's own entry points, not clicks: `select_tab`, `start_run`,
  `start_engine`, `set_inputs` (vehicle), `select_routine` and `run_routine`, `open_instruments`,
  and `Instruments::show` (tab, table, curve, λ or AFR). Scrolled views send real scroll-wheel
  events to the centre of the probed panel.
- Time passes in simulated wall time: `EecApp::run_for` runs the run loop's frame (`frame`, the
  body of the 16 ms timer tick) once per tick with a clock that stands still inside the frame, so
  every frame gets its full budget at the selected speed. Both themes see the same machine state
  at every shot, and the same run gives the same PNGs byte for byte.
- Tooltip shots (26, 28, 29) rest the mouse on a control and advance the test clock past the
  tooltip delay; that also wakes the app's timer task, so they are taken last in their launch.
- Each draw records the bounds of every probed panel (`theme::probe`: toolbar, status, cpu,
  disasm, periph, bottom, bottom-tabs; Instruments: ins-tabs, ins-body). `bounds/NAME.txt`
  beside each PNG holds `name x y w h` per panel in window points. With both themes in one run
  the harness writes `ui-retro/shots/bounds-compare.txt` and fails if any shot's panels differ.

## The views

| Shot | How |
|---|---|
| 01 | Launch with the A9L ROM, paused, Memory tab |
| 02 | Run at 1x, 12 s later (the HSO log is full) |
| 03, 04 | HSO log tab, Trace tab (1 s each) |
| 05 | Engine tab, vehicle not Engine |
| 06-08 | Right panel scrolled down 3 wheel lines, 3 more, then 30 more (to the end) |
| 09 | Right panel back to the top, left panel scrolled to the end |
| 10 | Vehicle set to Engine, 1 s, engine stopped |
| 11 | Start, captured at once |
| 12 | 8 s later, running |
| 30 | 12 with the right panel scrolled to the HSI inputs (driven by the engine) |
| 13 | 12 with the Engine tab scrolled to the end |
| 14 | Routines tab |
| 15 | "Cold start and warm-up" run, 6 s later |
| 25 | The Engine tab during 15 (the routine drives the engine) |
| 16-18 | Instruments while that routine runs: Dashboard, Tables, Curves |
| 19 | Curves: "Closed-throttle spark vs RPM" (live cursor) |
| 20 | Tables: "Open-loop fuel (λ)" (live cursor) |
| 21 | The same table as AFR |
| 22 | The first undefined table |
| 23 | A fresh launch: Run 12 s, vehicle Engine, "Stall and restart" run, 1 s, then 25 s at 10x (finished) |
| 24 | Launch with `/nonexistent/rom.bin` |
| 26 | 24 with the mouse on Open ROM (tooltip with the binding) |
| 27 | Launch with the other ROM, Run 3 s, Engine tab (gated controls disabled) |
| 28, 29 | 27 with the mouse on Key cycle, then on Use Engine (the profile tooltips) |

The `ui-before-5287289/` set predates this harness: it was taken by driving the app on the
desktop (`screencapture` of the window, 1280x852 with the title bar), so its shots are 32 points
taller than the harness's and its timings are wall-clock.
