# CDAN4: interrupts, timers and HSO, traced from the images (V2 groundwork)

**Summary**
1. Thirteen vector slots are live: 0-7, 9, 17, 18, 30 and 39. Bank 8 sends each one to bank 1 with a bare `ROMBANK 1; JUMP`, and the bank-1 handler does the PUSHP. Every other slot is a lone RETEI (CDAN4-10 to 16).
2. The masks enable exactly those slots: HSO #1 0x02FF, HSO #2 0x8040, I/O 0x04 (0x06 once the 0x0F00 device answers). They are rewritten once per cycle of the background task table, and the first EI is 8:23ff (CDAN4-34 to 39).
3. The tick is HSO code 0x16 (priority 30), every 187 timer ticks from its entry time. It services the watchdog only while each background task finishes within 255 ticks (CDAN4-26 to 29).
4. HSO use: injectors on HSO0-7 (HSO0-5 in V6 builds) in reserved slots 2n, a one-pulse output on HSO8, and HSO9, whose interrupt arm is reachable only in CCA1 and LLX4. There is no timed A/D, no alternate timer and no event counter (CDAN4-42 to 51).
5. V2 proof 2: use priority 30 for the HSO source and priority 18 (HSI0) for the second. HSI0 needs edges from the harness, because no timer-class source is ever enabled. The tick's expander check defeats the §3.4 echo model, but a fixed reply rule meets every check (CDAN4-66, 67, 70 to 72).
6. Nesting: only priority 17 opens a window, at 1:88d4. The EI at 1:993a is undone at once by POPP (CDAN4-90).

Every number and address below traces to a row of [`CDAN4.tsv`](./CDAN4.tsv) (ids CDAN4-01 to CDAN4-95, critic rows CDAN4-c1 and -c2, and follow-up rows CDAN4-h5-1 to -h5-23 of 2026-11-22).

## Members

The 40-entry vector tables of both banks are byte-identical in all 23 members (CDAN4-73). The SFR access sites (address and instruction text) are the same in 21 members. CCA1 and LLX4 add 7 sites, the HSO9 arm (CDAN4-74). The members differ in build switches, which are `cmpb R0,#k` jumps with a fixed outcome (CDAN4-06, 77), and in the cylinder count (CDAN4-75).

| Member | Switch group | Cylinders | HSI mask | HSO9 arm reachable | Walked insns | Switch outcomes unlike BBS4 |
|---|---|---|---|---|---|---|
| BBS4 (reference) | A | 8 | 0xC1 | no | 28,350 | 0 |
| DDX3 | A | 8 | 0xC1 | no | 28,350 | 0 |
| DDX4 | A | 8 | 0xC1 | no | 28,350 | 0 |
| JZP4 | A | 8 | 0xC1 | no | 28,350 | 0 |
| KFF4 | A | 8 | 0xC1 | no | 28,350 | 0 |
| CCA1 | B | 8 | **0xC3** | **yes** | 29,261 | 37 |
| LLX4 | B | 8 | **0xC3** | **yes** | 29,261 | 37 |
| FTE1 | C | 8 | 0xC1 | no | 28,247 | 14 |
| LJC1 | C | 8 | 0xC1 | no | 28,247 | 14 |
| GGL4 | D | 8 | 0xC1 | no | 28,293 | 12 |
| HPP4 | D | 8 | 0xC1 | no | 28,293 | 12 |
| PCL4 | D | 8 | 0xC1 | no | 28,293 | 12 |
| ZXA4 | D | 8 | 0xC1 | no | 28,293 | 12 |
| GLS0 | E | 6 | 0xC1 | no | 28,154 | 18 |
| HDD0 | E | 6 | 0xC1 | no | 28,154 | 18 |
| HYY1 | F | 6 | 0xC1 | no | 28,206 | 22 |
| KZA1 | F | 6 | 0xC1 | no | 28,206 | 22 |
| JJT0 | G | 6 | 0xC1 | no | 28,082 | 25 |
| NYC0 | G | 6 | 0xC1 | no | 28,082 | 25 |
| JPA1 | H | 6 | 0xC1 | no | 28,278 | 15 |
| NNC1 | H | 6 | 0xC1 | no | 28,278 | 15 |
| RCX5 | I | 6 | 0xC1 | no | 28,214 | 14 |
| SPP5 | I | 6 | 0xC1 | no | 28,214 | 14 |

The member walks use the same roots as BBS4 except the message handlers (1:73c5 from table 1:5dd4; 1:8f41, 8dfc, 9719 and 973c from table 1:5e02; CDAN4-h5-2, -h5-5), which add no SFR access. With them, BBS4 walks 28,527 instructions (CDAN4-04). Counts and switch differences: CDAN4-92.

- **Cylinders.** V6 builds have `ldzbw R58,6` at 1:7063 and 1:7f76, where the V8 builds have 8, and firing order 1,4,2,5,3,6 (CDAN4-75).
- **CCA1 and LLX4.** They flip three interrupt-relevant switches: 8:243e (HSI mask), 1:64f3 (HSI1 action) and 1:8395 (HSO9 arm) (CDAN4-76).
- **Code bytes.** Where walked code bytes differ from BBS4 they are RAM addresses, displacements or switch immediates, never SFR operands. DDX3, JZP4 and KFF4 differ in 4 bytes, DDX4 in none (CDAN4-78).
- **Byte-identical regions.** These are the same in all 23: the tick handler, the other handler entries, the trampolines, the expander bytes, the pointer table and the dispatch tables. The only interrupt-relevant byte differences are the switches above, the V6 channel count and firing table, and the LSO_C value sent at boot (CDAN4-63, 93).

## Method and bank map

- **Bank map.** File slots [1,8], each 56 KB chunk mapped 0x2000-0xFFFF. eec-dis detects this and the code checksum sums to zero (CDAN4-01).
- **Walk.** A recursive descent over eec-dis output, run from:
  - the reset vector;
  - all 80 vector entries;
  - the 72 background tasks of the dispatcher at 8:24ba (table 1:6426, data bank 1);
  - the bank-1 dispatch tables 1:62be and 1:62d2;
  - the message tables;
  - every pushed return address (CDAN4-03, 04).
- **Inline arguments.** Thirteen callees take inline arguments, plus nine wrappers of 8:94d2 that take a counted block. The walk skips them; without that, data decodes as code (CDAN4-05, 81).
- **Flags.** ADC/SBB set Z from their own result, as in the emulator. The injector code only makes sense under that rule (CDAN4-94).
- **Fixed jumps.** The 103 jumps fixed by `cmpb R0,#k` are followed one way only (CDAN4-06).
- **Register bank.** Only BANK0 occurs, so every direct reference to 0x00-0x23 is an SFR access (CDAN4-07). There is no ALT and no alternate-SP use (CDAN4-08).
- **Addresses.** Short-index displacements are signed: `[Rd4+82]` is 0x202. Rf0-Rfe come from the table at 8:2060 (CDAN4-09).
- **eec-run.** It was used only for hints; nothing below rests on it.

## 1. Vector tables

Bank 1 (1:2010-205f) and bank 8 (8:2010-205f), all 40 priorities (CDAN4-10, 11):

| Prio | Source | Bank 8 entry | Bank 1 entry | Real handler | Kind |
|---|---|---|---|---|---|
| 0-7 | HSO pins 0-7 | 8:2073, 2078, 207d, 2082, 2087, 208c, 2091, 2096 (trampolines) | 1:7fef, 7ff4, 7ffa, 8000, 8006, 800c, 8012, 8018 | stub, then 1:7e6a with R58 = n | live |
| 8 | HSO pin 8 | 8:2072 | 1:64b6 | — | lone RETEI |
| 9 | HSO pin 9 | 8:209b (trampoline) | 1:848c | 1:848c | live |
| 10-16 | HSO A-F, HSI FIFO half | 8:2072 | 1:64b6 | — | lone RETEI |
| 17 | INT pin | 8:20af (`jb B5,Ra8` then trampoline, else RETEI) | 1:64b7 (same test) | 1:8724 | live, conditional |
| 18 | HSI0 pin | 8:20a0 (trampoline) | 1:64c9 | 1:64c9 | live |
| 19-29 | HSI, A/D, alt timer, HSO 0x10-0x15 | 8:2072 | 1:64b6 | — | lone RETEI |
| 30 | HSO 0x16 (software) | 8:20a5 (trampoline) | 1:6513 | 1:6513 | live: the tick |
| 31-38 | HSO 0x17-0x1E | 8:2072 | 1:64b6 | — | lone RETEI |
| 39 | HSO 0x1F (software) | 8:20aa (trampoline) | 1:7fea | 1:7fea, then 1:7f6b | live |

Every trampoline is a bare `10 01 e7 ..` with no PUSHP in bank 8. The bank-1 target starts with PUSHP and ends with POPP and RETEI (CDAN4-13, 15). This saves the interrupted bank, because PSW.MB changes one instruction after the jump (CDAN4-16).

**Live handlers**

| Prio | Handler | What it services | Schedules next | Re-arms itself | 0x05 | Ends |
|---|---|---|---|---|---|---|
| 0-7 | 1:7fef-801f, then 1:7e6a | Injector n has opened. Reads the per-cylinder pulse word, the 24-bit timer (0x13, 0x06) and the output state (0x18) | Writes the closing command 0x00+n into slot 2n. If the end is 65,536 or more ticks away, arms 0x9F instead | No (the next opening comes from the injector scheduler) | no | `popp; retei` 1:801e-801f (CDAN4-17, 18) |
| 9 | 1:848c | HSO9 pulse. Reads the timer | 0x29 into slot 0x15 and 0x09 into slot 0x17, neither with T | No. The 0x89 arm is reachable only in CCA1 and LLX4, and only when word 0x1370 is non-zero | no | exit 1:6a4f (CDAN4-20, 21, 95) |
| 17 | 1:8724 | Device at 0x0F00 (registers 0x44, 0x45), message dispatch through 1:5dd4, whose only target for the ids the ROM queues is 1:73c5 (CDAN4-h5-2). Dismissed at once when Ra8 bit 5 is clear | — | — | no | `popp; retei` 1:8848-8849; may run with I = 1 after 1:88d4 (CDAN4-22, 90) |
| 18 | 1:64c9 | HSI FIFO: time 0x0E, then data 0x0D, masked with 0x0C. HSI0 to 1:6b25, HSI7 to 1:6a75, HSI6 to 1:707b. Also runs the HSO8 and injector schedulers | HSO8 and injector commands | — | 1:7b9c (conditional) | exit 1:6a4f, or `popp; retei` 1:64c7 if the FIFO is empty (CDAN4-24, 61) |
| 30 | 1:6513 | Tick. Entry time to 0x202. Watchdog. LSO port 0x02. HSI FIFO (`scall 64d0`). Expander exchange. Byte 0x62 + 1. Sub-tasks on R62 bits (DUCE at 0x0F40, device at 0x0C00-0x0C91) | 0x96 at [0x202] + 0xBB | Yes, at 1:662f | 1:6531 (gated by R77) | exit 1:6a4f (CDAN4-26 to 28, 91) |
| 39 | 1:7fea, then 1:7f6b | Long injector pulses. Reads byte 0x18 and byte 0x10 | Calls 1:7e6a for each channel that is high and not pending | No | no | `popp; retei` 1:7fed-7fee (CDAN4-19) |

**Common exit 1:6a4f.** It runs `pushp; di`, then `bank0; stw R0,[R0+1f00]` twice, then `popp; popp; retei` (CDAN4-25).

**ALT.** No handler uses the alternate stack (CDAN4-08).

**Nesting.** Two EI sites are reachable from a vector (CDAN4-23, 90):
- 1:88d4, in priority 17. 1:875f `scall 884a` can reach 1:88cf `di; nop; ldb R8,6; ei; ret`. The handler then runs with I = 1 until `popp` at 1:8848. This is a real nesting window.
- 1:993a, inside 1:9923, in priorities 17 and 30. 1:9923 starts with `pushp`, and the EI is followed at once by `popp`, which restores the caller's I. EI, POPP and the instruction after each are not serviced (io-timing §2.7), so this opens no window.

So the only nesting window is 1:88d4 to 1:8848 in priority 17. 1:993a opens no window in the tick or in priority 17 (CDAN4-90).

## 2. Interrupt enable

**Boot order (8:20b8-8:2400)**
1. `di`, then four SFR writes:
   - 0x0B = 0;
   - 0x11 = 0x11;
   - IOS |= 0x10, expansion on (the only write to 0x0A);
   - HSI mask 0x0C = 0.

   (CDAN4-31)
2. The register clear 0x34-0x171 leaves Ra8 = 0 (CDAN4-32).
3. The HSO reservation loop: 12 slots, one placeholder command each (CDAN4-33).
4. `scall 2401`, the mask set-up (CDAN4-34).
5. Clear the pending registers: 0x09, 0x10 and 0x14 (CDAN4-37).
6. Drain the FIFO, write 0x96 at timer + 3, then `ei` at 8:23ff (CDAN4-38).

That EI is the first on the boot path. The EI at 8:fe87 is skipped because R91 bit 4 is set first. The EI at 1:993a is not reached while 1:6a60 holds Rc2 bit 3, and it would open no window anyway (CDAN4-39, 90).

**Mask writes.** The routine 8:2401 runs at boot and then once per cycle of the 72-entry task table, from bg05 at 8:30d7. The dispatcher runs one task per loop (CDAN4-03, 34):

| Register | Value | Site | Condition |
|---|---|---|---|
| 0x08 I/O mask | 0x04 (HSI0) | 8:244e | always |
| 0x08 I/O mask | 0x06 (HSI0 + INT) | 8:2454, 1:88d1 | Ra8 bit 5. It is set only at 1:88cc, after device register 0x54 reads 2 and register 0x50 reads 0x10 (CDAN4-36) |
| 0x0C HSI mask | 0xC1 (HSI0, HSI6, HSI7) | 8:2446 | 21 members (8:243e `cmpb R0,0`) |
| 0x0C HSI mask | 0xC3 (adds HSI1) | 8:2446 | CCA1 and LLX4 (8:243e `cmpb R0,1`) |
| 0x12 HSO mask #1 | 0x02FF | 8:2457 | always |
| 0x16 HSO mask #2 | 0x8040 | 8:245b | always |
| 0x09, 0x10, 0x14 pending | 0 | 8:23d9, 23db, 23dd | boot only |

The masks enable exactly the live vectors (CDAN4-35). I/O mask bits 0 and 3-7 are never set (CDAN4-40).

**In a normal run:**
- 30 fires every tick.
- 0-7 (0-5 on V6) fire at injector openings.
- 39 fires after a far-future injector end.
- 18 fires on HSI0 edges.
- 17 fires only after the device handshake.
- 9 can fire only in CCA1 and LLX4, once word 0x1370 is non-zero (CDAN4-95).

(CDAN4-41)

## 3. HSO

**Command sites.** The command sites are listed in CDAN4-42. All values are decoded with the 8065 command byte layout (io-timing §3.2).

| Purpose | Command(s) | Channel, S/R, timer, T | Slot | Sites |
|---|---|---|---|---|
| Periodic tick | 0x96 | 0x16, S/R 0, master, T | auto-load | 8:23f5, 1:662f (CDAN4-43) |
| Injector open | 0xA0+n, or 0x20+n when the pulse word < 0x96 | n (0-7), S/R 1, master, T or no T | auto-load or 2n | 1:7e4f, 1:7e5b, 1:7d3d (CDAN4-47) |
| Injector close | 0x00+n | n, S/R 0, no T | 2n | 1:7f2a, 1:7d6c (CDAN4-18, 47) |
| Long-pulse re-check | 0x9F | 0x1F, T, at timer + 0x2710 | auto-load | 1:7f45 (CDAN4-49) |
| HSO8 pulse | 0x28, then 0x08 | 8, S/R 1 then S/R 0, no T | 0x11, then 0x13 | 1:739d, 1:73be; force-low 0x08 at 1:731e and 1:737b (CDAN4-45) |
| HSO9 pulse | 0x29, then 0x09 | 9, S/R 1 then S/R 0, no T | 0x15, then 0x17 | 1:845f, 1:8485 (CDAN4-20) |
| HSO9 arm | 0x89 | 9, S/R 0, T | 0x17 | 1:83ef. Reachable only in CCA1 and LLX4, gated by word 0x1370 and a time test (CDAN4-21, 95) |
| Boot placeholders | equal to the slot: 0x17, 0x15, 0x13, 0x11, 0x0E-0x00 even | S/R 0, no T | the same slot | 8:212c (CDAN4-44) |

**Injector channels.** The channel is (cylinder - 1), taken from the firing table at 1:2e65. HSO0-7 are the injectors (CDAN4-30, INFERENCE).

**HSO8.** It carries one high pulse per event, like an ignition-timing output to an external module (CDAN4-46, INFERENCE).

**Not used** (CDAN4-51):
- timed A/D start 0x10;
- alternate-timer reset 0x11, except as a placeholder;
- counters 0x12-0x15;
- the alternate timer (bit 6);
- expander pins 0x0A-0x0F, except as placeholders.

**Manual load.**
- Write sequence: `0x1F = 0x40+slot; time; command; 0x1F |= 0x80`.
- Auto-load uses `clrb R1f`.
- A slot is cleared with 0x1F bit 5 before it is rewritten (CDAN4-48, 50).
- Reserved slots: 0x00-0x0E even (injectors), 0x11 and 0x13 (HSO8), 0x15 and 0x17 (HSO9) (CDAN4-33, 50).
- 0x1B is used only for the boot reservation and `clrb` in 8:2401. Its bit 6 (watchdog cause) is never tested.
- 0x1E and the 0x1C/0x1D time read are never used (CDAN4-52).
- Output state 0x18 and pending #1 0x10 are read as bytes (CDAN4-53).

## 4. Timers, HSI and A/D

**Master timer.** 47 byte reads of 0x13 and 35 word reads of 0x06. The read pattern is `ldb Rx,R13; ldw Ry,R6; cmpb Rx,R13; jne`. There are no writes (CDAN4-54). The alternate timer is unused (CDAN4-55).

**HSI.**
- Mask 0x0C = 0xC1: HSI0, HSI6 and HSI7. It is 0xC3 in CCA1 and LLX4 (CDAN4-34, 76).
- Edge/mode 0x1A = 0x00, written at 8:2449 at boot and once per task-table cycle (CDAN4-56). That is either edge, if the pocket-guide polarity holds (CDAN4-57).
- FIFO reads take time first, then data (1:64d0, 1:64d6). The boot drain reads data only (CDAN4-58).
- The FIFO is serviced from priority 18 and from the tick (CDAN4-24, 28).

**A/D.** Immediate conversions only, in bg04: table 1:5ade, poll IOS bit 3, results from 0x04 and 0x05. There is no timed A/D and no A/D interrupt (CDAN4-59).

**Tick.** 0xBB = 187 ticks from the timer value read on entry. So the true period is 187 ticks plus the entry latency (CDAN4-27). At 18 MHz that is 0.997 ms plus latency (CDAN4-60). This agrees with io-timing §1.3.1.

## 5. Watchdog

Byte references to 0x05 (CDAN4-61):

| Site | Context |
|---|---|
| 1:6531 | Tick ISR, while R77 has not counted down to 0. R77 = 0xFF before every background task (CDAN4-26, 29) |
| 1:7b9c | Priority 18/30 injector path, when a 0-7 counter is odd. Followed by the DUCE HLOS key (CDAN4-62) |
| 1:6a64 | Init (1:6a60) |
| 8:215a | Init |
| 8:2489 | Init register clear |
| 8:3044 | bg04 A/D read (`ldb R39,R5`, a read reference) |
| 8:9422 | bg66 RAM test. Followed by the DUCE HLOS key |

So in a running engine the tick does the servicing. A background task that runs for 255 ticks stops the kicks (CDAN4-29).

## 6. I/O expander (boot, §3.4)

**Boot writes.** Helper 8:2491 writes LSO A, D, C, B, then A again with bit 7 dropped. It is called with LSO_A = 0xEE/0x6E, 0xE8/0x68, 0xE9/0x69 and 0xE5/0x65. The LSO_C byte of the second call is 0xFE, 0xFF or 0xBE by build (CDAN4-63).

**What each check needs.** The calibration index is 1 at every site.

| Site | Context | Last LSO_A write | LSI_A needed | If not met |
|---|---|---|---|---|
| 8:21c6-21e5 | boot loopback | 0xE5 | (LSI_A and 0x7F) = 0x65 | retries for ever (CDAN4-64) |
| 8:3072, 1:a488, 1:711f | bg04, bg05, tick polls | c \| 0x40 (bitwise OR), with c = 1, 2, 3, 4, 5, 8, 9 or 0x0D (bit 7 clear) | first leave (LSI_A and 0xE0) = 0x40, then equal c \| 0xC0 (bit 7 set) | retries for ever (CDAN4-65, 67) |
| 1:6641-6660 | tick | 0xE4 | exactly 0x64 (bit 7 clear) | retries for ever, with interrupts off (CDAN4-66) |
| 1:6eb9 | HSI0 path, R60 bit 0 clear | 0xE7 (1:6b30) | 0x67 | sets Raa bit 7 only (CDAN4-68) |
| 1:741a-7426 | HSI0 path, either branch | 0xE1 (1:6d1f or 1:6eeb) | 0xE1; waits while 0x61 | anything else rewrites 0xE1 and retries (CDAN4-68) |

The compares at 1:6cf9 and 1:6d05 never run. 1:6cd2 loads R50 = 0xAF, so 1:6cd5 always jumps to 1:6ce7, and 1:6ce7 always jumps to 1:6d1a (bit 4 of 0xAF is 0) (CDAN4-68).

**What the table shows.**
- Under the echo model the tick exchange never finishes (CDAN4-67).
- Each written byte needs one reply, and no written byte needs two. So a fixed function of the last LSO_A byte can meet every row. One such rule is: LSI_A = (LSO_A and 0x7F), with bit 7 set unless (LSO_A and 0x84) = 0x84. A lookup table of the five cases works too (CDAN4-67).
- What the real chip returns is outside the ROM (CDAN4-69).

## 7. V2 proof 2 sources

**HSO source: priority 30 (HSO code 0x16).** Path: vector 8:204c, then trampoline 8:20a5, then handler 1:6513. It is armed at 8:23f5 and re-armed at 1:662f. What shows it was taken (CDAN4-70):
- byte 0x62 rises by 1 per tick (1:66a9);
- word 0x202 holds the timer value at entry;
- R77 never reaches 0.

**HSI source: priority 18 (HSI0 pin).** Path: vector 8:2034, then trampoline 8:20a0, then handler 1:64c9. Its mask bit is set unconditionally at 8:244e. It needs HSI0 edges from the harness. What shows it was taken (CDAN4-71): only the per-priority vector count, or execution at 1:64c9 or 8:20a0. Byte 0x60 (1:64d6) and the LSO_A = 0xE7 write (1:6b30) also happen when the tick drains the FIFO (1:663f `scall 64d0`), so they only support it.

**No timer source.** No timer-class source is ever enabled. A run without an HSI0 stimulus can only take HSO interrupts (CDAN4-72).

## 8. Contradictions and flags

| # | Document says | ROM shows | Rows |
|---|---|---|---|
| F1 | tables.md §4/§5b and io-timing §7.1: 0x10-0x11 and 0x18-0x19 are word only | Byte `jb`/`jnb`/`ldb` of 0x10 and 0x18 in reachable ISR code (1:7e41, 1:7f80-7fd0). The ROM needs the low bytes. What silicon returns is not in the ROM | CDAN4-53, 79 |
| F2 | eec-v.md §3.4: "echo the low 7 bits, bit 7 = 1" gets past the expander | It passes boot, but the tick ISR then waits for LSI_A = 0x64 after writing 0xE4 and never gets it. No uniform bit-7 rule passes; the fixed rule in §6 meets every check | CDAN4-65 to 68 |
| F3 | tables.md §5b: typical banked stub = PUSHP + ROMBANK/JUMP + POPP/RETEI | CDAN4's bank-8 stubs are bare ROMBANK/JUMP; the bank-1 handler does PUSHP | CDAN4-13, 15, 80 |
| F4 | scan-all.txt: BBS4 "BANKn {0: 4, 2: 1}", 20 illegal stops | The BANK2 is byte 8:729f inside `cmpb R0,[Rf6+62]`, reached because inline arguments were decoded. With inline handling there is no BANK2 and no illegal stop | CDAN4-05, 81 |
| F5 | eec-v.md §3.8, §10 q13: CDAN4 is the 4.6 V8 | 10 of 23 members are V6 builds | CDAN4-75, 82 |
| F6 | eec-v.md §3.3 P3: CDAN4 live vectors 0-7, 9, 17, 18, 30, 39 | Confirmed, with two notes. 9's arm is reachable only in CCA1 and LLX4. 17 is dismissed until Ra8 bit 5 is set | CDAN4-14, 21, 36, 95 |
| F7 | eec-v.md §3.3 P3: "Entry ... clears I. There is no in-service level" | Priority 17 executes EI at 1:88d4 and runs with I = 1 until 1:8848, so V2 must allow nesting. The EI at 1:993a (priorities 17 and 30) is undone at once by POPP and opens no window | CDAN4-90 |
| F8 | eec-v.md §10 q8 asks about bank-0 ROMBANKs in two-bank images (CQAB1) | CDAN4 has one too: 1:9a80 `rombank 0; ldw [0:8000]`, on the KAM re-initialise path | CDAN4-83, 84 |

## Open points

1. **Expander chip.** What does the expander return on LSI A-D? The §6 table lists every check the ROM makes. The fixed rule in §6 meets them all, so V2 can use it without state or timing. Whether the real chip behaves that way is not in the ROM (CDAN4-64 to 69).
2. **Byte reads of word SFRs.** Does the 8065 return the low byte for byte reads of 0x10 and 0x18? The ROM's priority-39 logic and the injector scheduler depend on it (CDAN4-79).
3. **Device at 0x0F00.** Which device answers at 0x0F00/0x0F01, and does it return register 0x54 = 2 and 0x50 = 0x10? That decides whether priority 17 is ever enabled (CDAN4-36).
4. **Writes to 0x1F00 and 0x1FFF.** What do these write-only addresses do on the board (CDAN4-87, 88)?
5. **Bank-0 read.** What does a bank-0 read return on a two-bank module (CDAN4-84)?
6. **HSO8 and the ignition topology.** Is HSO8 the ignition-timing output to an external module? The single-pulse shape suggests it, and no per-coil HSO outputs exist (CDAN4-46).
7. **Code outside the walk.** Three kinds of code fall outside it:
   - RAM-resident code at 0x1F1C (CDAN4-85);
   - the RAM-pointer jumps at 1:89c6 and 1:9992 (CDAN4-86);
   - the 0x0F00 device's message handlers beyond the five tabled ones (CDAN4-04). Resolved in the follow-up: see below (CDAN4-h5-1 to -h5-23).

   None of the reached handlers touches an SFR, but RAM-supplied code could, and so can host data on the 0x0F00 message paths (CDAN4-h5-10, -h5-18 to -h5-21).

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- All 23 members, both banks: every vector resolves to the same handlers; p17 enters through gate stubs 8:20AF / 1:64B7 (CDAN4-c1).
- The SFR census has no 0x1C or 0x1E reference (CDAN4-c2).

## Follow-up traces (2026-11-22)

Rows CDAN4-h5-1 to -h5-23; CDAN4-04 and -86 are superseded. See the README's follow-up section.

- **Two dispatch tables.** p17 dispatches the queued message id through 1:5dd4. Of its 23 records only id 0x28's has a handler, 1:73c5, which writes no SFR (CDAN4-h5-1 to -h5-4). The other four tabled handlers (1:8f41, 8dfc, 9719, 973c) are entries 0-3 of a second table, 1:5e02, dispatched by frame byte 0 in the receive routine 1:8d8c, which bg27 and bg70 call. 1:8f41 is a diagnostic dispatcher for 18 services at 1:5e12 (CDAN4-h5-5, -h5-6). Everything runs behind Ra8 bit 5, so under H4 none of it runs (CDAN4-h5-15).
- **ROM-fixed code.** A walk from the 24 message roots reaches 1,004 bank-1 instructions with no SFR write and every I change paired (CDAN4-h5-7, -h5-8).
- **Host-driven writes.** The ROM does not validate device or tester data. Services 0x34/0x36 write any address, service 0xB1 sets the RAM jump word 0x1004, frame byte 0 of 4 or more indexes 1:5e02 out of range (0xAE writes 0x0011/0x0012; 0xB7 plants a queue entry), the bg27 resend at 1:892b reuses the last 0x0F02 word as a 1:5dd4 index, frames over 36 bytes run on past 0x0600, and a service 0x2A request of 16 bytes or more overwrites its own loop counter and pointer. Any of these can reach masks, pending registers or 0x0D/0x0E (CDAN4-h5-9 to -h5-13, -h5-18 to -h5-21). The safe limits are in README §f.1 H4 (CDAN4-h5-23).
- **Members.** These findings hold for all 23 members and for CDAN6 (CDAN4-h5-17).
