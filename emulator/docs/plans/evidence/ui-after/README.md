# eec-ui after S0 to S8 (Modern theme)

The views of `../ui-before-5287289/` and the extra checks, taken headlessly by the harness in
`ui/src/shots.rs` (`../ui-shots/shoot.sh`; how each view is reached is in `../ui-shots/README.md`).
The Retro set of the same views, from the same run, is `../ui-retro/shots/`.

- Each PNG is the window's content at 1280x820 points (Instruments 1240x760), with no title bar.
- `bounds/NAME.txt` holds the probed panel bounds of that shot (`name x y w h`, window points).
- The run is reproducible: emulated time advances in fixed frames, so the same build gives the
  same machine state in every shot (only the overlay scrollbars, which fade on the wall clock, can
  differ between two runs).

All 45 views come from one run of the harness on 2026-11-21, after the definition tooltips
(ce3dc26) and the A9L definition (f11f35f) merged (both themes, identical panel bounds; see
`../ui-retro/shots/bounds-compare.txt`).

| Shot | What it checks (spec §7) |
|---|---|
| 01 | S2a-S2d: accent on Run and the selected speed, no SFR tint, 12 px toolbar, one header bar per column. S4: the toolbar groups, the status bar at the bottom edge. S8: no theme control in the toolbar (View > Theme) |
| 02 | S2c: the status line while running in fixed slots. S6: under 20 % of register bytes lit, the PC row at 40 % accent clear of the gutter |
| 03, 04 | S4: fixed tab labels, counts in the tab header, the Record checkbox on Trace |
| 05, 10-13, 25, 30 | S5: one Vehicle selector, the PIP control in Manual only, the Engine controls and readouts inside the panel, ECU against Engine in WARN; §5.3 indicators while a routine drives (25) or the engine drives the pins (30) |
| 06-09 | S5: State, Inputs and Codes, each one click; S6: the pinned CPU block |
| 14, 15 | S4: the panel height does not change with the tab or a running routine; S7: the routine list keys |
| 16 | S7: one lamp row, dials sized from the window, the caption above the hub and the readout below it clear of the numerals, ECT from -40 °F; the run chip, Run and Step in the tab bar |
| 17, 18 | S7: each group heads the list once, `section()` headers, then Undefined |
| 19 | S7: the plot on round steps with every grid line labelled; the sentinel end X values muted |
| 20-22 | S7: the axis titles above the grid, `used_when` on one line under the title; λ and AFR |
| 23 | A routine run to its end at 10x; the user's sliders back afterwards |
| 24, 26 | S1a: the no-ROM empty state; S1e: the Open ROM tooltip with its definition and binding |
| 27-29 | S1b: another strategy (GUF1 `A9P.BIN`, no ledger): the gated controls disabled; their tooltips give the definition, then the profile note |
| 31-33 | S3: the stop reason in the run chip, the inline go-to error, a routine result as a toast; no banner |
| 34 | S4: the split dragged; S6: the register grid scrolls under the pinned block |
| 35, 37 | S4: the Break on menu; S6: a selected disassembly row and F9 |
| 36 | S5: Run KOEO from Codes, finished with codes on the STO line |
| 38-45 | Definition tooltips from `ui/src/glossary.rs`: a register (38), a pin (39), a Vehicle readout (40), an A/D meter the engine drives (41), a dashboard lamp (42), a status counter at the window's corner (43), a driven pin and its rate (44, 45) |

The menu bar (S8) is native and is not in any shot; the harness checks it through the platform's
menu list and the keys it binds.

Notes:
- 11: the engine leaves cranking within a fraction of a second at 1x, so the shot shows it
  running.
- 23 runs at 10x.
