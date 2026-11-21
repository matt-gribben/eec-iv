# DCL part 2: the research that settled what was left open (2026-11-21)

Five reports, written on branch `dcl-2` (at `5131def` and `86a6ead`), settle what the first DCL
profile left open. The emulator's DCL plan, [`emulator/docs/plans/dcl.md`](../../../../emulator/docs/plans/dcl.md)
§3, and the `[dcl]` profiles of X1L (`research/09-calibrations/b35a6967/ledger.toml`) and CBAZA
(`research/09-calibrations/CBAZA/ledger.toml`) cite them.

| Report | What it settles |
|---|---|
| [`koeo19200.md`](koeo19200.md) | KOEO (command 25) and code reads (26) at every CART rate on X1L and ZA0; why frames lose their number during the self-test's interrupts-off RAM test; what the CART handler does with each host word in such a frame; the host rule that completes in every phase |
| [`koer.md`](koer.md) | KOER (command 25 with the engine running): the dispatcher, the engine flags, the KOER step tables, the codes, what dropping 25 does, and the "blocked until power-on" rule |
| [`commands.md`](commands.md) | Every command code (meaning, arguments, reply), command 46 (input override), commands 43/45 (RAM execute and its lock), command 80 (pause) and how the link comes back, command 81's parameter, every bit of the error word, ZA0's UART command 05 |
| [`pids.md`](pids.md) | PID names, units and scales of X1L (36 entries) and ZA0 (57 entries), from the code and from runs |
| [`verify.md`](verify.md) | A re-derivation of the four reports. **It overrides them where they disagree** (its §0, §4 and §6) |

What `verify.md` changes in the others:
- ZA0's self-test line is A/D channel 11. The model's default of 512 counts on every channel
  reads as the line requested (below 559 counts), so every ZA0 KOEO result in `koeo19200.md`
  was measured with the self-test already running from power-up. With the line open (1023
  counts), ZA0 also loses frame numbers (at 19200 nibble 4 and E, and at 9600 nibble 4). It also
  re-initialises once command 25 stops, so its `koeo_release` is `"restart"`, as X1L's is.
- Counting the numberless frame as a frame number fails on ZA0 (21 of 101 phases at 19200
  nibble 4). The hold rule completes in every phase run: arm frame N + 1 (N = the last frame
  number seen) and do not count the frame.
- Channel 11 on ZA0 carries two binary signals: the self-test request, and the Rea.7 bit that X1L
  takes from its own channel 11 (verify §2).
- koer's "send one block of 26 first" remedy for the stale list is wrong by the code (verify
  §3.2). The stop rule keys on the self-test step instead.

## Files

The report files keep their names; their run logs keep the folder layout the reports cite. The
reports named their evidence by absolute paths into a scratchpad folder that is now gone; the
copies have that prefix removed (other scratch locations read `<scratchpad>/`), so read the paths
as relative to this folder.

| Folder or file | What |
|---|---|
| `koeo19200-runs/*.tsv` | Probe sweeps (101 boot phases: 2 s + k × 7.919 ms) per strategy, rate and length nibble |
| `koeo19200-trace-*.txt` | Frame-by-frame traces of each timing class |
| `koeo19200-bench/`, `koeo19200-bench-*.txt` | `eec-bench` scripts and responses at every rate |
| `koeo19200-x1l-4059-4240.txt`, `koeo19200-x1l-selftest.txt`, `koeo19200-za0-handler.txt` | Listing excerpts: the CART handler and the self-test entry |
| `koer-runs/S*.jsonl` | KOER session runs through `eec-bench` |
| `commands/runs/*.txt` | The command probe runs (one file per scenario, `*-stiopen` with A/D 11 = 1023) |
| `pids/*.txt` | PID cross-reference and value runs |
| `verify/runs/*.tsv`, `verify/runs/trace-*.txt`, `verify/bench/*.jsonl` | verify's sweeps with channel 11 = 1023, its traces and its session runs |

Not copied: the build folders, the harness and tool sources, full listings, and every log over
100 KB. Those are the full-image listings (`koeo19200-*-full.txt`, `koer-logs/*-raw.txt`,
`commands/*.lst`, `pids/*.lst`, `verify/*.lst`), the KOER tracer logs (`koer-runs/` letters A-Y,
1-16 MB each), `commands/runs/r2a80-X1L.txt`, the four ZA0 `koeo19200-bench/ZA0-*.out.jsonl`, the
three `koeo19200-runs/policy-X1L-*.tsv` (their tables are in `koeo19200.md` §5), and verify's four
`za0-sti1023-{19200,9600}-{4,E}.tsv` (their table is `verify.md` §1.2). The emulator's tests
(`emulator/tests/dcl_link.rs`, `emulator/tests/dcl_session.rs`) re-run the cases those files
record.
