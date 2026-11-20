# eec-ui after the copy steps (S1a-S1e)

The 24 views of `../ui-before-5287289/`, retaken on the `ui-polish` branch after S1e, plus five
checks. Taken with `../ui-shots/shoot.sh`, `EXTRAS=1` and `../ui-shots/targets-after.sh`; the
recipe and how each of 01-24 is reached are in `../ui-shots/README.md`. Tokens, primitives and
layout (S2 onwards) are not in this set.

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
