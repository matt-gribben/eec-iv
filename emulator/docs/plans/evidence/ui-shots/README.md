# Screenshot recipe for eec-ui

How the `ui-before-5287289/` and `ui-after/` sets are built and captured (UI polish spec §7 S0).

## Build

Build into a scratch target directory, never the shared `emulator/target` (a build there replaces
the repository binary), and always pass the ROM path on the command line:

```sh
SCRATCH=/private/tmp/.../scratchpad/uipolish      # any scratch folder
cd emulator
CARGO_TARGET_DIR=$SCRATCH/target cargo build -p eec-ui --release
```

## Capture

```sh
cd emulator/docs/plans/evidence/ui-shots
SCRATCH=$SCRATCH \
ROM=/Users/matthew/Development/Personal/EEC-IV-Stuff/research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.BIN \
OUT=$PWD/../ui-after TARGETS=targets-after.sh zsh shoot.sh
```

- `drive.swift` (compiled into `$SCRATCH/drive` on first use) lists the eec-ui windows with their
  ids and bounds (CoreGraphics window list), and posts mouse clicks, moves and scroll-wheel events.
  Keys go through `osascript` (System Events). The terminal running it needs the Accessibility
  and Screen Recording permissions.
- `lib.sh` wraps it: `launch` starts the binary (with `EEC_ROUTINES_DIR` pointing into the scratch
  folder, so the user's saved routines are never touched), raises it and clicks its title bar so
  the window is key; `c X Y [WINDOW]` clicks a window-relative point; `sc X Y LINES` scrolls; `shot
  NAME [WINDOW]` moves the mouse away and captures the window with `screencapture -o -l<window id>`
  (no shadow, 1x on the non-Retina capture display: 1280x852 for the main window with its title
  bar, 1240x792 for Instruments); `snap` captures without moving the mouse (hover and tooltip
  shots). Clicks are refused when the window is not found or the point is outside it, and keys
  when eec-ui is not the frontmost process.
- `shoot.sh` drives the 24 views in order, using the click targets of one layout
  (`targets-*.sh`; `targets-s2.sh` for the layout after S2d). `SHOTS="01 12"` keeps only those
  files, to retake part of the set. Targets move when the layout changes (tab labels, toolbar), so each layout
  has its own targets file.

**The harness drives the live desktop.** It raises eec-ui, posts mouse clicks and keystrokes at
screen coordinates and captures windows. Run it only on a machine nobody is using: a click that
misses the window lands in whatever is under it. `launch` stops only the copy it started (its PID
in `$SCRATCH/ui.pid`), never another running eec-ui. The targets assume the window opens at
1280x820 points; check the window list (`$SCRATCH/drive windows eec-ui`) first on another display.

### Theme and layout probe

- `THEME=modern|retro` (default modern): `launch` writes `theme = $THEME` to
  `$SCRATCH/ui-settings` and points `EEC_UI_SETTINGS` at it, so the user's own settings file is
  never read or written. Retro shots go to `../ui-retro/`.
- `launch` also sets `EEC_UI_BOUNDS=$SCRATCH/bounds.txt`. The app then writes the window bounds of
  each probed panel (toolbar, status, cpu, disasm, periph, bottom, bottom-tabs; Instruments:
  ins-tabs, ins-body) to that file, and `snap` copies it to `$OUT/bounds/NAME.txt` beside each
  shot. Two themes have the same layout when `diff -r ui-after/bounds ui-retro/bounds` is empty.

## The 24 views

| Shot | How |
|---|---|
| 01 | Launch with the A9L ROM, paused, Memory tab |
| 02 | Trace on, Run at 1x, 12 s later (the HSO log and the trace are full) |
| 03, 04 | HSO log tab, Trace tab |
| 05 | Engine tab, vehicle not Engine |
| 06-08 | Right panel scrolled down 3 wheel ticks, 3 more, then to the end |
| 09 | Left panel scrolled to the end |
| 10 | Vehicle set to Engine from the Engine tab, engine stopped |
| 11 | Start clicked, captured at once (the engine leaves cranking within a fraction of a second) |
| 12 | 8 s later, running |
| 13 | Engine tab scrolled to the end |
| 14 | Routines tab |
| 15 | "Cold start and warm-up" run, 6 s later |
| 16-18 | Instruments: Dashboard, Tables, Curves, while that routine runs |
| 19 | Curves: "Closed-throttle spark vs RPM" (read, live cursor) |
| 20 | Tables: "Open-loop fuel (λ)" (live cursor) |
| 21 | The same table shown as AFR |
| 22 | The first undefined table (9CE8) |
| 23 | A fresh launch: Run, then "Stall and restart" run at 10x, 25 s later (finished) |
| 24 | Launch with `/nonexistent/rom.bin` |
