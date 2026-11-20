# eec-ui after the copy steps (S1a-S1e) and the tokens and primitives (S2a-S2d)

The 24 views of `../ui-before-5287289/`, retaken on the `ui-polish` branch after S1e, plus five
checks. Taken with `../ui-shots/shoot.sh`, `EXTRAS=1` and `../ui-shots/targets-after.sh`; the
recipe and how each of 01-24 is reached are in `../ui-shots/README.md`.

**Retaken after S2d** (01, 02, 12, 13, 16, 24, 25; the others are still the S1e views): the
release build of S2d HEAD, with

```sh
SCRATCH=... BIN=$SCRATCH/bin-s2d/eec-ui ROM=.../openeec-A9L/A9L.BIN OUT=$PWD/../ui-after \
TARGETS=targets-s2.sh SHOTS="01 02 12 16 24 25" EXTRAS=1 zsh shoot.sh
```

(`SHOTS` keeps only those files; the views are still driven in order.) 13 was taken by hand with
the same helpers: launch, Run, Engine tab, Use Engine, Start, 8 s, two wheel ticks down on the
Engine tab. 25 was taken while the full test suite ran on the same machine, so the status line
shows a low emulation speed.

| Shot | What it checks (spec §7) |
|---|---|
| 01 | S2a: Run, the selected speed segment and the checked boxes are the accent blue, not white. S2b: no SFR tint, a BORDER_STRONG rule under register row 00. S2c: toolbar 12 px (xsmall), status values in fixed mono slots. S2d: one header bar over each column |
| 02 | S2c: the status line while running; values sit in fixed right-aligned slots |
| 12 | S2d: Speed, Gear and Ignition as segmented controls (selected segment in the accent); Engine/ECU readouts right aligned with `--` muted |
| 13 | S2d: disabled sliders (RPM and Rollers without the dyno) dim at 35 % with a muted value, not white |
| 16 | S2b: off lamps are FAINT rings with readable MUTED text, needles and major ticks white, gauge text on the type scale |
| 24 | S2d: the no-ROM empty state (one title, one button), panes empty under their header bars |
| 25 | S2d driven-signal rule: while the routine drives the engine, sliders are meters, switches lamps with the INFO ring, Gear and Ignition show their value in the same footprint; Start and Stop disabled |

| Shot | How | What it checks |
|---|---|---|
| 01-24 | As in `../ui-shots/README.md`. 15 and 23 select Engine as the vehicle first (Run is disabled for a routine that drives the engine until then) | S1a-S1e copy |
| 25 | During 15, the Engine tab | Sliders and switches the routine drives are indicators (bar or lamp with an INFO dot) |
| 26 | The no-ROM launch of 24, mouse on Open ROM for 2.5 s | Tooltip from the binding: "Open ROM ⌘O" |
| 27 | Launch with GUF1 `A9P.BIN` (no ledger), Run, Engine tab | Use Engine and Key cycle disabled, MIL "--" |
| 28 | 27, mouse on Key cycle | "No key-cycle profile for this strategy" |
| 29 | 27, mouse on Use Engine | "No engine profile for this strategy" |

Spec §7 checks:
- S1a: 24 shows one "No ROM", one Open ROM button and no path; the path is the banner's tooltip.
  With no ROM, Cmd-R, Cmd-K and Cmd-I changed nothing (the window before and after the keys
  differed in 0 pixels; no Instruments window opened).
- S1b: 27-29; the A9L stays fully enabled under any file name (unit test
  `labels_follow_the_strategy_not_the_file_name`).
- S1c: 01, 06-08, 12-14 carry none of the cut strings.
- S1d: 17-22 have no research path, no "RPM (rpm)" and no "·" badge.
- S1e: 26; the spec's grep (`Coolant|Intake air|Idle air|Airflow|module|Function at|ended
  early|wanted` in `ui/src`) finds only identifiers.

Notes:
- 07 and 08 are the same view (the right panel ends after the second scroll), as at 5287289.
- 11: the engine leaves cranking within a fraction of a second at 1x, so the shot shows it
  running.
- 23 was taken at 10x.
