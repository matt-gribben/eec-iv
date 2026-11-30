# RUTH (ATAFF): what makes a `rombank 0; call 8525` run

2026-11-29. The question comes from DBG1 (`emulator/docs/plans/analysis-workbench.md`). A step over
a `rombank 0; call 8525` was proved only from the program database, because neither site DBG1 named
ran at a warm idle. This note traces what decides those sites and proves the step over at run time
at a site that a real fault reaches.

Labels as the other notes: FACT = code bytes or a run; INFERENCE = reasoned, with what would
confirm it; UNKNOWN. Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`.

Base registers, from the program database (`eec-bench program`; `tests/program_ruth.rs`):

| Register | Value |
|---|---|
| Re0 | 0x1180 |
| Rea | 0x1680 |
| Rec | 0x1780 |
| Rf2 | 1:2348 |
| Rfe | 1:63F4 |

A short index is signed: `[Re0+b0]` is 0x1130, and `[Rec+da]` is 0x175A.

## 1. 0:8525 and its arguments (FACT)

0:8525 is the two-trip fault-record helper (`r3-obd-selftest.md` §6.1). It takes an inline record
word and a class byte, so a call carries three argument bytes after the five-byte `rombank 0;
call` (`10 00` + `ef xx xx`). The first fault moves the record's state from 0 to 1 and sets bit 6
(failed in this key cycle) and bit 7 (reported this pass). The code is the word at
1:79DA + (record − 0x0900).

The program database lists 55 reached call sites (`eec-bench xrefs 0:0x8525`). With their
arguments read from the image, the two DBG1 named and the one used here are:

| Site | Record | Class | Code | Function |
|---|---|---|---|---|
| 8:EFC9 | 0x0942 | 1 | P1516 | 8:EF47 (runner monitor input) |
| 8:EFDE | 0x0944 | 1 | P1517 | 8:EF47 |
| 8:7156 | 0x0918 | 1 | P0340 | 8:70F4 (cam sensor monitor) |

The others include the sensor range codes: P0112/P0113 at 8:3614/8:3633, and P0117/P0118/P0125
at 8:3806/8:3825/8:39C5.

## 2. Why 8:EFC9 and 8:EFDE do not run (FACT, with one UNKNOWN)

8:EF47 is called once a pass from task 54 at 8:EA86 (it is fitted: 1:234B = 1).

**The sort.** It sorts the runner monitor's A/D word 0x1130 (channel 13) into two windows at
8:EFEF:
- 1:2374–1:2376, 0x51C0–0xFFC0: the pin high;
- 1:2378–1:237A, 0x0000–0x5180: the pin low.

A reading in either window clears the out-of-window byte timer 0x175A (`stb R0,[R36]`, 8:F00F).
0x175A is a free-running 1/8 s timer of the list at 1:8394 (`tools/r2_timers.py`).

**The decision.** At 8:EFBF the code compares that timer with 1:2372 = 255:
- below it: `call 7c08` with the record (pass);
- at 255: `rombank 0; call 8525` with record 0x0942 (P1516) at 8:EFC9. That is about 32 s out of
  window.

The second monitor is the same with 0x175B and record 0x0944 (P1517) at 8:EFDE.

- **8:EFDE cannot run.** The second monitor is not fitted (1:236D = 0), so 8:EF8C–8:EF95 clears
  0x175B on every pass, and it never reaches 255.
- **8:EFC9 needs a reading outside both windows for 32 s.**
  - RUTH's A/D scan (task at 8:25D1) stores each channel as `(high << 8) | (low & 0xF0)` (8:25E9).
    Bits 7–6 of the low byte are the result's two low bits, so a clean 10-bit reading is a
    multiple of 0x40.
  - The windows are 10-bit counts 0–326 and 327–1023 shifted left 6. They abut, and they reach
    full scale, so every multiple of 0x40 is in one of them.
  - A reading can fall outside only if bits 5–4 of the A/D low byte are non-zero. The emulator
    reads them as 0, as A9L's `Read_AD` at 0x222E does (`src/periph.rs`,
    `src/periph65.rs::low`). What real silicon puts there is UNKNOWN: Table 6-5's bit layout is
    not transcribed (`research/02-processors/8065/tables.md` §4).
  - INFERENCE: if those bits read 0 on the module, the calibration has P1516 and P1517 switched
    off by windows that tile the whole range. The result is the same either way: no input a car
    can give reaches 8:EFC9 in the emulator, and nothing here holds or pokes one to make it.

Run (FACT): RUTH at a warm idle on the Duratec plant. 0x1130 reads 0xA8C0 (675 counts × 64, the
plant's runner feedback at rest), and 0x175A stays at 0.

## 3. The cam sensor's site, 8:7156 (FACT, runs)

8:70F4 is the cam sensor (CID) monitor. In order:
1. It runs when 1:6867 is non-zero (it is 1), R7E bit 7 is clear, the byte 0x1602 is 0, and the
   engine speed R77 (rpm × 4) is between 1:6856 = 2712 and 1:6854 = 10000, that is 678 to 2500
   rpm (8:710E–8:712A).
2. It takes the word 0x1634, which the PIP input handler 0:28D5 counts up (0:2ABD–0:2AD3), and
   clears it (8:72C2).
3. 8:72C2 turns the two counts, with the factor 1:674A = 2, into a change of the error count at
   0x1603.
4. Past 1:6747 = 50, it calls `rombank 0; call 8525` with record 0x0918 (P0340) at 8:7156.
   Otherwise it calls `call 7c08` with the record (8:714F, pass).

The runs, warm idle on RUTH's own engine, then the cam sensor unplugged
(`engine cam_open: true`, the plant's wiring fault):

| Time (s) | What |
|---|---|
| 10.0–13.0 | The sensor connected. 0x1634 reads 0x0300 or 0x0200 at the monitor; 0x1603 stays 0; the breakpoint at 8:7156 does not fire. |
| 10.8 → | The sensor unplugged. 0x1634 reads 0x0002 or 0x0003. The count rises by 4–6 every pass (about 65 ms): 6, 12, 16, 22 … 48, 52 at 11.47 s. |
| 11.47 | The breakpoint at 8:7156 stops the run in fetch bank 8. Record 0x0918 reads 0x2800: state 0, warm-up count 40. |
| step over | 107 instructions later the run stops at **8:715E**, after the five instruction bytes and three argument bytes, where the program database says the call returns. Record 0x0918 reads 0x28C1: state 1 (pending), bit 6, bit 7. |
| 13.5 | The engine still runs (757–835 rpm). |

What each byte of 0x1634 counts (cam edges, PIP edges) is INFERENCE from the two states above,
not traced in 0:28D5. It does not change the proof.

A routine cannot hold the fault for the step: a routine puts back the faults it set when it ends,
and the debugger's stops act on `run` and the step commands, not inside `routine`. The fault is
set with the `engine` command, as an unplugged connector stays unplugged.

## 4. The proof in the test suite

`emulator/tests/debug_ruth_8525.rs`:
- `the_database_says_where_the_call_returns`: 8:7156 → 0:8525, five bytes, three arguments,
  returns to 8:715E.
- `step_over_the_cam_fault_call_lands_after_its_arguments`: the run of §3, through the session's
  `break`, `run`, `step_over` and `engine` commands.

## 5. Open

- **The A/D low byte's bits 5–4 on the 8065 (UNKNOWN).** A transcription of HWREF Table 6-5's
  bit layout, or a capture from a module, would settle whether P1516 can ever set on RUTH.
- **What each byte of 0x1634 counts** (INFERENCE above). Tracing 0:2ABD–0:2AD3 would settle it.
