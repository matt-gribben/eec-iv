# P3M: interrupts, timers and HSO, traced from the image

**Summary**

1. Live interrupts: HSO pins p0-p7 (eight injectors), the HSO software code 0x16 tick (p30), the HSI0 pin (p18), the INT pin (p17, a companion-chip link) and the console code 0x17 (p31). The other 28 priorities point at one lone RETEI, 8:2072 (P3M-10, P3M-11).
2. Masks: 0x08 = 0x06, 0x12 = 0x00FF, 0x16 = 0x00C0. They match the live vectors and are rewritten on every background pass (P3M-21 to P3M-23, P3M-27).
3. The HSO is a fixed-slot design for the injectors (slots 0-15 reserved at boot, injector n in slots 2n and 2n+1) plus auto-load commands for the tick (0x96), HSO8 (0x28, 0x88) and the console (0x97). The code can also emit HSO9 (0x29, 0x89), but cal byte 0xB6BA = 0 stops it in this image. The alternate timer, the timed A/D and the event counters are never used (P3M-30 to P3M-51, P3M-53, P3M-93).
4. The watchdog has eight 0x05 references. The running kick is in the tick ISR (8:4380), gated by a countdown that the background loop must reload. 8:5908 kicks only on PIP events in the low-speed state, and the HSI0-path A/D reads also count, so PIP edges keep servicing the watchdog even if the background stalls (INFERENCE). The ROM checksum loop has no 0x05 reference; it runs at key-on only when the A/D channel 11 level (or Re2.1) allows the self-test table (P3M-56 to P3M-72, P3M-84, P3M-89).
5. V2 proof 2 for this strategy: p30 (HSO, observable word 0x020C) and p18 (HSI0, which needs a harness edge on HSI0). No timer source is ever enabled. The harness should present neither 0x2A nor 0x3B at 0x0D01 (P3M-07, P3M-77 to P3M-79).

Labels: FACT, INFERENCE and UNKNOWN as in the claim table [`P3M.tsv`](./P3M.tsv). Each number or address below carries the claim id that backs it.

## Members

| Member | Size | sha256 (first 16) | Injectors / firing order | HSI mask 0x0C | I/O mask 0x08 |
|---|---|---|---|---|---|
| `eec-iv/mercury64/KID2/P3M.bin` | 57,344 | 9f71e2791b2c5e5c | 8 / 1-3-7-2-6-5-4-8 | 0xA1 | 0x06 |

- **Bank map used** (P3M-01, P3M-03). One 56 KB chunk: file 0x0000-0xDFFF is bank 8 at 0x2000-0xFFFF. eec-dis reports the same. Expansion is never enabled, 0x11 is never written and no ROMBANK is reachable, so only bank 8 exists and there is one vector table.
- **Layout** (P3M-05, P3M-06, P3M-08). Code ends at 8:A374; calibration starts at 0xA500 (RF0); 0xE000-0xFFFF is all 0xFF. The calibration pointers RF0-RFE are copied from 8:2062 at boot. With no console, [0x0D01] must read neither 0x2A (console path) nor 0x3B (call to 0x1000); what a bare module returns there is outside the ROM (P3M-07).
- **Register bank** (P3M-04). No BANK1-BANK3 opcode is reachable, so RB stays 0 and every reachable R00-R23 operand is an SFR.

**Method** (P3M-05, P3M-80, P3M-81)

- A scratch recursive walker over the prebuilt `eec-dis` (`/private/tmp/claude-501/p3m-v2/walk.py`, `ctx.py`, `gaps.py`). It starts from:
  - reset and all 40 vectors;
  - the 97 entries of the task table 0x2274;
  - the state tables 0x2716 (11) and 0x272C (42 entries, states 0x00-0x29; the state transitions are traced in P3M-05);
  - the INT command table 0x493E (17);
  - the queue records 0x3FA0-0x3FBF and 14 pushed return addresses.
- It skips the inline argument bytes that follow calls to the argument-reading helpers, with counts read from each helper: 0x3107 (2), 0x30F5 (4), 0x323F (4), 0x3418 (4), 0x341B (6), 0x3410 (6), 0x3457 (2), 0x5AD2-0x5ADD and 0x5B48-0x5B53 (4). 0x3226 copies the number of bytes given after its call site: 0x3560, 0x37EA and 0x3796/0x379B take 2, 0x3574 8, 0x38AF 10, and 0x3659 jumps to 0x3410 (6). SKIP continues at +2.
- None of the 307 helper call sites passes a pointer to an SFR, so the direct-operand census below is complete (P3M-92).
- Result: 10,366 reachable instructions, highest 8:A374, no invalid decode. One deliberate overlap: 8:7E34 jumps over the FE prefix at 8:7E39.
- Transfers out of the image's code (P3M-05, P3M-20):
  - call 0x1000 (8:A350) when [0x0D01] = 0x3B;
  - call 0x1F1C (8:A36E) when a write to 0xE002 sticks and [0x1F1C] = 0xF2;
  - push [0xA2D6] = 0xE012; ret (8:A30A) and the p31 chain to 0xE015, both only when [0x0D01] = 0x2A.
  - The two calls are skipped on the boot call of task 0xA2DE (Rde.4 set) but tested on every later pass.
- Every linear-sweep SFR write, EI, DI, RETEI or BANK hit that the walk does not reach was checked: 137 lie below 0xA500 and 256 lie in calibration data. Of the 340 unreached gaps in the code area, 313 are exactly the inline bytes after a helper call; the rest are data tables (including 0x5714 and the speed constant table 0x673C-0x6747, with words for 4, 6 and 8 cylinders; 0x6738-0x673B is code, 8:6738 an2b Re6,fd and 8:673B ret, P3M-h3-6), CPU self-test filler and five small unreferenced fragments with no SFR write: 0x3E27, 0x4DAB, 0x5C0E, 0x7E24, 0x9DF2 (P3M-80). The sfrscan-8065 rows are reconciled in P3M-81.

## 1. Vector tables

One bank, so one table at 8:2010-205F (P3M-10). There are no trampolines.

| Priority | Source | Vector | Target | Kind |
|---|---|---|---|---|
| 0-7 | HSO codes 0x00-0x07 (injector pins) | 8:2010-201E | 0x5A9D, 0x5AA2, 0x5AA8, 0x5AAE, 0x5AB4, 0x5ABA, 0x5AC0, 0x5AC6 | live: stub, then 0x59C6 |
| 8-16 | HSO 0x08-0x0F, HSI FIFO half full | 8:2020-2030 | 0x2072 | lone RETEI |
| 17 | INT pin | 8:2032 | 0x43E1 | live |
| 18 | HSI0 pin | 8:2034 | 0x40C3 | live |
| 19-29 | HSI data, HSI1, A/D, alternate timer, HSO 0x10-0x15 | 8:2036-204A | 0x2072 | lone RETEI |
| 30 | HSO 0x16 (software) | 8:204C | 0x4152 | live: tick |
| 31 | HSO 0x17 (software) | 8:204E | 0xA2AB | live: console hook |
| 32-39 | HSO 0x18-0x1F | 8:2050-205E | 0x2072 | lone RETEI |

**Live handlers**

| Priority | Services | SFRs | Re-arms itself | 0x05 | Exit |
|---|---|---|---|---|---|
| 0-7 (P3M-12, P3M-13) | Falling edge of injector R82: end = start + width; written to manual-load slot 2ch+1 as command ch (no T). If the end is past or under 3 ticks away it uses timer + 4; if 65,536 ticks or more away it is stored and R96.5 asks the tick ISR to load it later | reads 0x06, 0x13; writes 0x1F (0x41 + 2ch, then \| 0x80), 0x0E, 0x0D | No. A T start command (0xA0 + ch) comes from the PIP path only when the previous end is still pending (P3M-35) | none | popp; retei (8:5AD1) |
| 17 (P3M-14, P3M-15) | Byte link to a companion chip at 0x0F00-0x0F2A, with the command table 0x493E. Returns at once unless Re2.4 is set | none | n/a (external) | none | di; nop; popp; retei (8:45C9-45CC) |
| 18 (P3M-16 to P3M-18, P3M-93) | Waits for IOS b2 (3 NOPs, one retry, else RETEI at 8:40C2), then drains the HSI FIFO (0x40CA). HSI0 change runs the PIP path: A/D channel 6 to 0x03AA, HSO pin starts (injectors, INFERENCE) and, when R51.6 is set and R51.7 clear, HSO8 set-high recorded in descriptor 0x0212 | 0x0A b2, 0x06, 0x13, 0x0E, 0x0D, 0x0C, 0x04, 0x05; HSO writes through 0x4016 and 0x59B5 | n/a (external) | yes: 8:4B7E, 8:5463 (A/D reads), 8:5908 (kick, low-speed state only) | via pushed 0x43DF: popp; retei |
| 30 (P3M-33, P3M-34, P3M-38, P3M-59) | 1 ms tick: stamps the entry time, early or normal re-arm, injector end-event reload (when R96.5 is set and the 0x0383 counter has run out), LSO and LSSO A, HSI drain, queue walk (due within 0x2EE ticks or overdue), and every second entry LSSI D, kick and DUCE HLOS refresh | 0x06, 0x13, 0x1F, 0x0E, 0x0D, 0x0A, 0x02, 0x15, 0x1D, 0x05 | Yes: 0x96 at entry + 0xBC (8:42B6) or at an earlier target (8:4191) | 8:4380 | popp; retei (8:43DF-43E0) |
| 31 (P3M-19, P3M-20) | Console hook: without [0x0D01] = 0x2A it is popp; retei. With it, [0xA2DC] = 0xE015 (erased area of bank 8, console memory) is pushed under the saved PSW, so RETEI goes there with the original return beneath | none | No: armed by 0xA2DF only with a console | none | popp; retei (8:A2C3-A2C4) |

No handler uses ALT, and no handler executes EI, so interrupts never nest (P3M-26, P3M-90).

## 2. Interrupt enable

**Writes** (P3M-21 to P3M-24, P3M-28, P3M-29)

| Register | Site | Value | Condition |
|---|---|---|---|
| 0x08 (I/O mask, byte) | 8:6683 | 0x04, \| 0x02 if Re2.4 = **0x06** | Re2.4 = bit 1 of [RF6+0x14] = 0xB374 = 0x07 |
| 0x12 (HSO mask #1, word) | 8:6686 | 0x00FF | none |
| 0x16 (HSO mask #2, word) | 8:668A | 0x00C0 | none |
| 0x09 (I/O pending, byte) | 8:2166 | clrb | boot and soft restart |
| 0x10 (HSO pending #1, word) | 8:2168 | clrw | boot and soft restart |
| 0x14 (HSO pending #2, word) | 8:216A | clrw | boot and soft restart |
| 0x0C (HSI mask, byte) | 8:2075, 8:6671 | 0, then **0xA1** | 0x81, \| 0x02 if [RF8+0x68] != 0 (0x00), \| 0x40 if [RF6+6] != 0 (0x00), \| 0x20 if [RF2+2] != 0 (0x01) |
| 0x1A (HSI edge/mode, byte) | 8:6674 | 0x20 | none |

- The mask block 0x6677-0x668E is bracketed by pushp; di; nop ... popp.
- It lives in routine 0x65E2, which runs at boot (8:20FC) and as the first call of task 0x5F73, present in all three task lists. So the masks are rewritten once per background pass (P3M-23).
- Nothing reads 0x09, 0x10 or 0x14 (P3M-24).

**EI and DI in the boot path** (P3M-25)

- DI at 8:2001 and 8:2073.
- Masked blocks at 8:6645-664E and 8:6680-668E.
- The first EI is 8:21CE, just before ret into the main loop at 0x21D8. The console routine's EI (8:A330) is skipped at boot because Rde.4 is set at 8:20F6.

**Enabled in a normal run** (P3M-27): priorities 0-7, 17, 18, 30 and 31. In practice:

- p30 runs from boot.
- p18 needs HSI0 edges.
- p0-p7 need a running engine. T is only on injector starts, and only when the previous end is still pending and the new start is at or after it (P3M-35, P3M-79).
- p17 needs the external INT line.
- p31 is never armed without a console (P3M-43).

**Which task list runs** (P3M-67, P3M-69, P3M-70)

- The dispatcher at 8:21D8 runs one of three task lists from table 0x2274 (list 0 = indices 0x00-0x5C, list 1 = 0x5E-0x84, list 2 = 0x86-0xC0). Task 0x21F7 picks the next list from R92.6 and R92.5.
- List 0 is the reset default (R92 = 0). R92.6 is set only at 8:32C0, after state 0 of the 0x2716 table (RAM test and checksum), and R92.5 only on entry to the 0x272C table (8:2516).
- The boot OR table sets Re0.7 (0xE0 |= 0x84), so at key-on with the engine stopped the 0x2716 table is entered whenever Ree.7 is set and R92.4 is clear. Ree.7 is A/D channel 11 below 0x8BC0, or Re2.1 (INT command 0x25). So whether the module leaves list 0 after key-on depends on the channel 11 level, which is external (P3M-69, P3M-70).
- The 0x272C table needs Re0.7 clear (engine turning) and a list of further RAM and cal tests; it sets R92.5, which selects list 2 (P3M-70). List 2 lacks task 0x5CBC. The table's exit at 8:3EF4-3F1B (states 26 and 29, with Rd6.3 and R93.2 clear) resets SP, reruns the RAM clear 0x2073, clears R92.5 and R92.6, and jumps to the dispatcher at index 0 (P3M-h3-14, -h3-16).
- The mask refresh (task 0x5F73) and the A/D scan (task 0x3F4D) are in all three lists, so the conclusions above hold in every mode (P3M-23).

## 3. HSO

**Every command written to 0x0D** (P3M-45)

| Site | Value(s) | Decode | Mode and slot | Purpose |
|---|---|---|---|---|
| 8:20E1 | 0x00-0x0F | pin n low, no T | manual, slot n, reserved (P3M-30) | boot reservation of slots 0-15 |
| 8:21C1 | 0x96 | code 0x16, T | auto-load | first tick at timer + 3 (P3M-31, P3M-32) |
| 8:42BB | 0x96 | code 0x16, T | auto-load | tick re-arm, entry + 0xBC (P3M-33) |
| 8:4195 | 0x96 | code 0x16, T | auto-load | early tick, timer + 0x26-0x1D5 (P3M-34) |
| 8:59BC | 0x20-0x27 or 0xA0-0xA7 | pin ch high; T only when the previous end is still pending and the new start is at or after it | manual, slot 2ch | injector start (P3M-35, P3M-36) |
| 8:5A30 | 0x00-0x07 | pin ch low, no T | manual, slot 2ch+1 | injector end, from p0-p7 or the start path (P3M-13) |
| 8:42A2 | 0x00-0x07 | pin ch low, no T | manual, slot 2ch+1 | injector end reload in the tick (P3M-38) |
| 8:4046 | 0x28, 0x88 (0x29, 0x89 never in this image) | HSO8 high (no T) or low (T); HSO9 the same if cal byte 0xB6BA != 0 | auto-load, time - 1 | queue records (P3M-39 to P3M-42, P3M-93) |
| 8:A301 | 0x97 | code 0x17, T | auto-load | console interrupt, timer + 0x005D (P3M-43) |

- **Non-immediate commands.**
  - 8:4046 takes [R88+3] from the four records 0x3FA0 (0x29), 0x3FA8 (0x89), 0x3FB0 (0x28) and 0x3FB8 (0x88) (P3M-40). The HSO9 pair is reached only through 8:52A6, which returns at once because byte 0xB6BA = 0, so descriptor 0x021E is never armed (P3M-93).
  - 8:59BC takes ch + 0x20, plus 0x80. The channel comes from the firing table [RF4+0x695] = 1, 3, 7, 2, 6, 5, 4, 8, minus 1 (P3M-36).
  - 8:42A2 and 8:5A30 take R82, bounded by [RF6+0x16] = 8 (P3M-36).
- **T on 0x88 (and 0x89 if it were used).** It sets pending bit 8 (9) of word 0x10, which mask 0x00FF leaves off and nothing reads. Vectors 8 and 9 are the lone RETEI (P3M-41).
- **Never used.** No command has bit 6 set (alternate timer). No command uses codes 0x10-0x15 (timed A/D, alternate-timer reset, counters) or 0x18-0x1F.
- **Time-only write.** 8:34E1 writes Re alone, between DI and EI, in background code only. Every one of the nine command writes is directly preceded by its own Re write, and the background pairs run with interrupts off, so the stray time is overwritten before any command uses it (INFERENCE). What it does to a command still in the holding buffer is silicon behaviour (UNKNOWN) (P3M-44).
- **Manual load** (P3M-30, P3M-46).
  - Slots 0-15 are reserved at boot (0x1B bit 7 set, then cleared).
  - Injector n uses slots 2n (start) and 2n+1 (end); manual-load selects never name a slot above 15.
  - Every auto-load command is preceded by clrb 0x1F.
  - IOS b7 is polled at 8:20D5, 20EE, 42AA and A2EF.
  - Nothing writes 0x1E (last slot used) or reads the 0x1C time/count register.

**Purpose groups**

- Injectors: HSO0-7, sequential, Ford 4.6 V8 firing order (P3M-37, INFERENCE).
- Spark: HSO8 is scheduled from the HSI0 (PIP) edge path and from one background site (P3M-93, FACT); that it is a SPOUT-like spark output is INFERENCE (P3M-42). HSO9 is never scheduled in this image (P3M-93).
- Periodic tick: 0x96 (p30).
- Software interrupts: 0x16 (tick) and 0x17 (console).
- Not used: timed A/D start 0x10, alternate-timer reset 0x11, counters 0x12-0x15.

## 4. Timers, HSI and A/D

- **Master timer** (P3M-47, P3M-48). Word 0x06 is read in many places. Byte 0x13 is only read, 19 times. 18 of the reads follow a 0x06 read at once and form a 24-bit time (sums, differences or two snapshot stores), which fits 0x13 = bits 23-16. The 19th, 8:42D7, compares 0x13 with R24. R24 steps by one whenever its low byte differs from 0x13; the check runs at the start of each tick's queue walk and after each dispatched chain handler. Nothing reads R24.
- **Tick period** (P3M-49, P3M-50). 0xBC = 188 ticks = 6,016 states from the entry stamp: 1.0027 ms at 18 MHz (INFERENCE). The early-tick targets are 24-bit: 0x0124F8 (default), 0x0003AA (Rd6.4) and 0x000177 (R94.4, which wins): 400.0, 5.0 and 2.0 ms at 18 MHz, which agrees with the crystal reading in io-timing §1.3.1.
- **Alternate timer** (P3M-51). Not used.
- **HSI** (P3M-17, P3M-28, P3M-29, P3M-52).
  - Mask 0xA1 and edge/mode 0x20.
  - The drain reads word 0x0E (time) then byte 0x0D (data).
  - The boot flush 8:218D-2194 reads only 0x0D while IOS b2 is set.
  - 0x0B is read at 8:2196 and 8:7710.
  - The FIFO half-full (p16) and data-available (p19) interrupts are masked; the drain runs from p18 and from the tick.
- **A/D** (P3M-53, P3M-54). Immediate conversions only.
  - The background scan converts channels 1, 2, 3, 4, 7, 8, 9, 10, 11 and 12 from table 0x3F7E, with interrupts on while it waits and a retry when an ISR stole the converter.
  - HSI0 converts channel 6 (8:4A1E).
  - The self-test converts channel 6 (8:3366).
  - IOS b3 is polled. Byte 0x07, byte 0x0F and IOS b6 are never touched, so the timed A/D is unused.
- **IOS bits tested** (P3M-55): b0, b2, b3 and b7 only.

## 5. Watchdog

| Site | Reference | Context | Gate |
|---|---|---|---|
| 8:2084 | incb R5 | RAM clear in 0x2073 (boot 8:21D6, soft restart 8:3F03) | one per word, 0x0038-0x0163 and 0x0166-0x089D (P3M-57) |
| 8:3E3F | incb R5 | RAM test 0x3D1B (DI), self-test state 0 | first word, then every 256 words of 0x0400-0x0BFE (P3M-58) |
| 8:4380 | incb R5 | tick ISR (p30) | every second entry, and only while countdown 0x0269 is non-zero (P3M-59) |
| 8:5908 | incb R5 | PIP injector loop (p18 and the tick drain) | R96.3 set and odd event count; R96.3 is set only with Re0.7 (low speed) in this calibration (P3M-62, P3M-84) |
| 8:3370 | ldb R4B,R5 | self-test state (A/D channel 6) | each conversion |
| 8:3F6A | ldb R3D,R5 | background A/D scan | each conversion |
| 8:4B7E | ldb R59,R5 | PIP path (channel 6) | each HSI0 change |
| 8:5463 | ldb R5D,R5 | PIP path, second reader of channel 6 | as called |

- The main loop reloads 0x0269 with 0xFF before every task dispatch (P3M-60).
- A task that runs for about 0.51 s stops the tick kick and the background A/D read; when 0x0269 runs out, bit 7 of 0x094F is set and the task index goes to 0x0950 (P3M-59, P3M-61).
- The HSI0-path references (8:4B7E on each PIP edge, 8:5463, and 8:5908 at low speed) are not gated by 0x0269, so while PIP edges arrive the watchdog is still serviced (INFERENCE from the HWREF any-reference rule, P3M-61).
- 0x1B bit 6 is never tested (P3M-63).
- **ROM checksum** (P3M-64 to P3M-66, P3M-70, P3M-71).
  - 8:32F4-3319 sums words 0x2000-0xDFFE (the sum is 0x0000). Its loop 8:3305-330B has no 0x05 reference.
  - It is called only from 8:32B8 in state 0 of the 0x2716 table, after R94.5 clear, the RAM test (returns with EI, 8:3E7D) and R92.4 clear. So on a module the tick ISR's kick at 8:4380 covers it (P3M-65, P3M-89).
  - That table is the key-on engine-off self-test (INFERENCE, P3M-71). It is entered when Re0.7 is set (the boot OR table sets it. Re0.7 has hysteresis: once set, it stays set until Ra2 > 0x04B0 and the gates at 8:5CC8-5CD5 pass ([0x0436] >= 8 and Rab >= [RFA+0x1C]); once clear, it is set again when Ra2 < 0x00C8. Only task 0x5CBC updates it, and that task is in task lists 0 and 1 only, P3M-h3-14), Ree.7 is set (A/D channel 11 word 0x03A4 below 0x8BC0, or Re2.1 from INT command 0x25) and R92.4 is clear. So whether the checksum runs at key-on depends on the channel 11 level, which is external. The other state table, 0x272C, needs Re0.7 clear and selects task list 2 (P3M-70).
  - The 2 s eec-run log fits this path being taken at every boot with low A/D inputs (P3M-72).

## 6. I/O expander

- Byte write to 0x15 (LSSO A) once per tick (8:42C8).
- Byte read of 0x1D (LSSI D) every second tick (8:4334), debounced with [0x0F30] into RB4/RCA.
- No other expander register is used, and LSSI A is never polled (P3M-73).
- LSO 0x02 is written once per tick from R4E (P3M-74). At boot R4E = 0x80 (OR table) and R4F = 0x00.
- What LSSI D returns is outside the ROM (P3M-75).

## 7. V2 proof 2 sources

| Kind | Source | Vector | Observable |
|---|---|---|---|
| HSO | p30, code 0x16 tick | 8:204C -> 8:4152 | word 0x020C = timer at each entry; RC3 bit 3 toggles each entry; byte 0x0269 counts down every second entry and is refilled by the main loop; 0x05 written at 8:4380 (P3M-77) |
| HSI | p18, HSI0 pin | 8:2034 -> 8:40C3 | the per-vector count, or a PC hit at 8:40C3/40C6: only 8:40BC-40C7 is unique to p18. R7D, the write of 6 to 0x04 (8:4A1E) and word 0x03AA (8:4B81) also come from the tick's drain (8:42D1, 8:431F), so they only support it (P3M-78) |

No timer source is enabled: the alternate-timer overflow (p23) is masked and the 8065 master timer has no overflow interrupt. So the harness must drive HSI0 edges (PIP). p17 is enabled but is neither HSI nor timer (P3M-79).

## 8. Contradictions and refinements

| Doc | Statement | Finding |
|---|---|---|
| io-timing §1.3.1, runs/eecv-crystal.txt | [R6C+0x50]/[R6C+0x4E] are the HSI2 edge time and period (8:4132-413F) | HSI2 is masked (0x0C = 0xA1), so that code never runs in this image. The 18 MHz result still stands on the constant (P3M-82) |
| io-timing C23 | The handler dispatches on channels 0, 1, 2, 6, 7 | Only HSI0, HSI5 and HSI7 can change; the HSI1, HSI2 and HSI6 branches are dead in this calibration (P3M-83) |
| io-timing §8.2, §11.1, §12.2 | 8:4380 is the running kick | Confirmed. 8:5908 kicks only on PIP events in the low-speed state (R96.3 needs Re0.7 here), and the A/D high-byte reads 8:3F6A, 8:4B7E and 8:5463 also count as service (P3M-84) |
| io-timing §6.1 | Mask set-up at 0x6677-0x668A | Also runs on every background pass (P3M-85) |
| io-timing §3.3 | Slot reservation at 0x20C0-0x2100 | It is 0x20D2-0x20F1; 0x20C0-0x20D0 is the OR-table loop (P3M-86) |
| io-timing §2.3 | "Nothing moves in until both are read" | The boot flush reads 0x0D only and waits for IOS b2 to clear, so a data read alone must unload the entry in the V2 model (P3M-87, INFERENCE) |
| eec-v.md §3.4 / P9 | P3M never enables expansion and skips the stall | True, but it writes LSSO A every tick and reads LSSI D every second tick, so the LSI model must cover P3M (P3M-88) |
| eec-v.md line 11 | P3M resets in its checksum loop 8:3305 | Fits V1 (no 0x05 in the loop, no interrupts). In the ROM, EI has run and the tick kicks. The checksum runs only from state 0 of the 0x2716 table; Re0.7 is set at boot, so the harness's channel 11 level (or Re2.1), with R92.4 and R94.5 clear, decides whether it runs (P3M-89) |

## Open points

- What 0x0D01 reads on a bare module (host fact, P3M-07). V2 should present neither 0x2A nor 0x3B. Whether a write to 0xE002 sticks is also a host fact (P3M-20).
- What LSSI D returns, and which pins LSO and LSSO A drive (host facts, P3M-75).
- Whether HSO8 is SPOUT on this module (P3M-42; a connector map settles it). HSO9 is never driven by this calibration (P3M-93).
- Closed in the follow-up: Ra2 = 4 x rpm at 18 MHz (P3M-h3-5 to -9). The thresholds 0x00C8 and 0x04B0 are 50 and 300 rpm. The crystal and one PIP per firing are the INFERENCE parts.
- For V2: the HSI0 interrupt can arrive before its FIFO entry shows (38-70 states), and p18 gives up after one short retry. The tick drain then picks the entry up, so a model with a slow FIFO still works (P3M-16, P3M-17, P3M-91).

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- Vector table 8:2010-205F re-read from the file bytes: the same live set (P3M-c1).

## Follow-up traces (2026-11-22)

Rows P3M-h3-1 to -h3-17. See the README's follow-up section.

- **Ra2.** Task 0x6748 writes it at 8:67BA: Ra2 = ((K div hi16(P<<n)) << n) >> 16, with P the 24-bit time between accepted rising HSI0 edges (Rb8 with Rba), n the normalise count, and K = 0x00ABAC0F = 11,250,703 for 8 cylinders from the table at 0x673C. Its only other writers are the stall branch 8:6767 and the RAM clear 0x2073 (P3M-h3-1, -h3-4 to -h3-7). Ra2 is about 4.00025 x rpm at 18 MHz with 4 PIPs per revolution (INFERENCE, P3M-h3-8, -h3-9).
- **When Ra2 moves.** Task 0x6748 recomputes it on the pass after an accepted rising edge that came with R95.4 set, normally the second one after boot or a stall, with one race exception (P3M-h3-10, -h3-15). The stall branch clears it once word 0x060A reaches 0x333 units, about 0.80 s (P3M-h3-11). With no PIP, Ra2 = 0 and Re0.7 = 1 for the whole run (P3M-h3-12).
- **Thresholds in ticks** (model over every P from 172 to 200,000): Ra2 > 0x04B0 exactly for P <= 9,344; Ra2 < 0x00C8 exactly for P >= 56,254; Ra2 > 0x0708 exactly for P <= 6,222 (P3M-h3-13).
- **INT-link override.** Task 0x764C can copy a companion-supplied value into Ra2 (table 0x4992 entry 12); under H5 it stores nothing (P3M-h3-2).
