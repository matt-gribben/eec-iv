# eec-ui after S1 and S2 (Modern theme)

The views of `../ui-before-5287289/` and the extra checks, taken headlessly by the harness in
`ui/src/shots.rs` (`../ui-shots/shoot.sh`; how each view is reached is in `../ui-shots/README.md`).
The Retro set of the same views, from the same run, is `../ui-retro/shots/`.

- Each PNG is the window's content at 1280x820 points (Instruments 1240x760), with no title bar.
- `bounds/NAME.txt` holds the probed panel bounds of that shot (`name x y w h`, window points).
- The run is reproducible: emulated time advances in fixed frames, so the same build gives the
  same machine state in every shot (only the overlay scrollbars, which fade on the wall clock, can
  differ between two runs).

| Shot | What it checks (spec §7) |
|---|---|
| 01 | S2a: Run, the selected speed segment and the checked boxes in the accent. S2b: no SFR tint, a BORDER_STRONG rule under register row 00. S2c: 12 px toolbar, status values in fixed mono slots. S2d: one header bar over each column |
| 02 | S2c: the status line while running, values in fixed right-aligned slots |
| 01, 06-08, 12-14 | S1c: none of the cut strings |
| 12 | S2d: Speed, Gear and Ignition as segmented controls; Engine/ECU readouts right aligned with `--` muted. The engine switches in fixed cells, two to a row |
| 14 | The routine editor's text at T_UI (12 px) in the mono font |
| 13 | S2d: disabled sliders (RPM and Rollers without the dyno) dim, not white |
| 16 | S2b: off lamps are FAINT rings with readable MUTED text; needles and major ticks white |
| 17-22 | S1d: no research path, no "RPM (rpm)", no "·" badge |
| 24 | S1a, S2d: the no-ROM empty state (one title, one button), panes empty under their header bars. The disabled Run is drawn as the other disabled buttons (border, muted label), not as a faded accent |
| 25 | §5.3: while the routine drives the engine, sliders are meters, switches lamps in the switches' cells (the controls column has the same bounds as in 12; the harness asserts it), Gear and Ignition show their value; Start and Stop disabled |
| 26 | S1e: the Open ROM tooltip shows the binding |
| 27-29 | S1b: another strategy (GUF1 `A9P.BIN`, no ledger): Use Engine and Key cycle disabled with the profile tooltips, MIL `--` |
| 30 | §5.3: the HSI pins the engine drives are lamps with their frequency and duty in fixed mono slots, one pin to a row; values clear of the scrollbar |

Notes:
- 11: the engine leaves cranking within a fraction of a second at 1x, so the shot shows it
  running.
- 23 runs at 10x.
