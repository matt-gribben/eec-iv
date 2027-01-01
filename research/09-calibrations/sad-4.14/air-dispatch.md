# X3: secondary-air status versus normal processing

All three images publish a status before choosing the main evaluation path. Only CRAJ0 entered its normal secondary-air routine in the two stock checks here. A changing status value, a scheduled task or an output shadow is not proof of a pump, an energized pin or a successful flow test.

## Three control paths

| SAD site or observation | CRAJ0 | ODAL1FA | BWAK3N2 |
|---|---|---|---|
| Controller entry | 9:4AA6 | 9:5CF1 | 0:789A |
| Source bit for report / publication PC | 006C.5 / 9:4AB0 | 006A.6 / 9:5CFB | 00E0.6 / 0:78A4 |
| Reset gate / timer group | 9:4B47 / 4B76 | 9:5DA7 / 5DDA | 0:7953 / 7986 |
| Selector read and ROM byte address | 9:4BC7 at 1:3AAC | 9:5E2F at 1:4439 | 0:79DC at 1:3D6A |
| Short status call | 9:4BCE | 9:5E36 | 0:79E2 |
| Mode check on other branch | 9:4BD2 | 9:5E3A | 0:79E6 |
| Status-only bit 7 commit | 9:4CE5 | 9:5F38 | 0:7AE0 |
| Normal call or test entry checked | 9:4C1B | 9:59DB (test) | 0:7A2D |
| Reset: short / other branch | 0 / 57 | 47 / 0 | 18 / 0 |
| Seeded: short / other branch | 0 / 45 | 38 / 0 | 36 / 0 |

**FACT:** Each controller selects report code 1 or 4 before the reset gate. The reset blocks clear timer groups, clear a readiness latch and initialize front filter storage. They did not run at the rate of the report. In the reset check, the timer-initialization sites were reached 1, 9 and 7 times respectively. The two short paths executed the status-bit commit on every observed visit. Neither executed the listed normal/test probe. The CRAJ0 normal call count matched its selector count, but that does not establish the flow test ran.

**INFERENCE:** The common code layout, report encoding and split into normal and status-only paths support the secondary-air interpretation. Compare the supplied CRAI8 strategy book, PDF pp. 2173–2175 and 2178–2183, especially `sair_eam_control` and `THRMHP`. The same structure does not make the flag locations interchangeable. The BWAK3N2 report store addresses F30D, not a verified ordinary RAM variable.

## Reproduce

Build the release bench from `emulator/` with `cargo build --locked --release -p eec-bench`. From this directory use Python 3.11 or later with the matching unmodified local image:

```sh
python3 observe-air.py CRAJ0 "$AOL3_ROM"
python3 observe-air.py ODAL1FA "$ODAL1FA_ROM"
python3 observe-air.py BWAK3N2 "$BWAK3N2_ROM"
```

The first session starts at reset. The second uses only the existing strategy experiment's startup and seeded timing inputs, not a charge plant. Each observes two modeled seconds with nonstopping, bank-qualified counters. They are separate experiments, not adjacent parts of the same run. The clocks are profile assumptions. No result establishes an electrical connection, fitment, readiness, tailpipe behavior or road performance.
