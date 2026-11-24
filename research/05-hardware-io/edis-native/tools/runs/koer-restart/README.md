# KOER from a running ANY1: the restart and the air-charge step (EDIS E4 leftovers)

Logs of the traces behind ANY1.md section 11.14. Each came from a temporary instrumented copy of
`machine::tests::the_koer_routine_runs_on_a_running_any1_in_the_ui` (ANY1.bin on its own engine
in the UI's `Machine`: Engine, Start, 6 s, then the built-in `koer.routine`). The instrumented
tests were not committed; the logs are their output, with the cargo build lines removed.

All but `final-timing.txt` are on the earlier timing, before routines were polled on a fixed
grid: 100,000-state runs from wherever the last one stopped, the routine polled after each. Times
are emulated seconds since power-on (machine states / 5e6).

| File | What it shows |
|---|---|
| `restart-trace.txt` | Phase changes and large Archg (0x033A) steps through the routine; after STI opens, the trace ring (`TraceEntry`) at the breakpoint on 0x2032: the state-27 handler at 0x422B (`cmpb R18,20; jgtu 423a`), 0x423A `an2b Re9,df`, 0x44A3 `di; ldw R10,900; call 3b5a; clrw R46; call 2032`. Watchdog resets 0, power cycles 0 |
| `restart-state-27-count.txt` | After STI opens, sampled every 2000 states: R72 = 0x0180, the self-test state `[R72+0x79]` 23 → 27, the counter `[R72+0x62]` 0x00 to 0x21 at about 8 Hz, R2A, Re7 (02 → 00 as STI opens), Re9, Rd8; the breakpoint at 0x423A; the return stack 2465 21E2 |
| `archg-step-trace.txt` | The 400 instructions before Archg stepped 4661 → 12342 (single-stepped from 97.99 s): `ldw R38,[R76+c0]` at 0x66B3 and `stw R38,[R76+ba]` at 0x66CA |
| `archg-branch-per-pass.txt` | Every pass through 0x66CA from 96.0 s to 98.1 s: always the 0x66B3 branch; 0x0340, 0x033E (raw charge 4696 → 26609), 0x0342, the self-test state 20 → 21 |
| `air-sum-pip-stamps.txt` | Each entry to 0x5C67: R80 (the PIP time), the stamp 0x034C, their difference (64963 at 97.99556), 0x034E, MAF, the timer |
| `air-stamp-writes.txt` | Every write to 0x034C and R80 from 97.99 s, with the instruction: 0x5C87 writes 0x096E from the HSO1 handler's `call 5c59` (trace ring included), then R80 = 0x0731 at 0x48F5 |
| `hsi-edges.txt` | The HSI edge rings at 97.9957 s: the PIP (HSI 0) rose at state 489969235 |
| `hsi0-entries.txt` | Breakpoints on the HSI0 handler (0x48CD, 0x48D1, 0x48DF, 0x48E0), the HSO1 handler (0x4970, 0x4B4F) and 0x4C97: the HSI0 entry 15 µs after the edge takes the `ret` at 0x48DF with Rdb.0 set; the HSO1 handler clears Rdb.0 and Rd8.3; the capture is taken at 0x48E0 |
| `final-timing.txt` | The committed test on the grid-polled timing, with a temporary per-sample print after the restart: the routine log, the richest fuelled λ before the goose (0.320), and every 20 ms after STI opens from 4.06 s: Power-up, Crank up to 789 rpm, λ 0.10-0.17, the engine Off at 4.34 s |
