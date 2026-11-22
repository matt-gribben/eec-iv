# CCAQA: interrupts, timers and HSO, traced from the images

**Summary**

1. Live interrupts: HSO pins p0-p7 (injectors) and p9 (HSO9), the HSO software code 0x16 tick (p30), the HSI0 pin (p18), and the INT pin (p17) only after a companion-chip check passes. Every other priority, p39 included, is a lone RETEI in both banks (CCAQA-13 to CCAQA-16).
2. The masks are 0x02FF / 0x0040 for HSO, and 0x04 (or 0x06) for I/O. They match the live vectors exactly and are rewritten on every background pass (CCAQA-31, CCAQA-32, CCAQA-39).
3. The HSO is a fixed-slot design. At boot, 20 slots are reserved (0x00-0x0F, 0x11, 0x13, 0x15, 0x17). Injector n uses slots 2n and 2n+1; HSO8 and HSO9 use the odd slots above 0x10. Only 0x96 (tick), 0x89 (HSO9) and n|0xA0 (injector) carry T. The alternate timer, timed A/D and event counters are never used (CCAQA-41 to CCAQA-51).
4. The watchdog has ten 0x05 sites. The tick's kick is gated by a software watchdog (R6f) that the background loop must reload (CCAQA-62, CCAQA-63).
5. V2 proof 2 for this strategy: p30 (HSO, observable R5b) and p18 (HSI0, which needs a harness edge on HSI0). No timer source is ever enabled (CCAQA-69 to CCAQA-71).

Labels: FACT, INFERENCE and UNKNOWN as in the claim table [`CCAQA.tsv`](./CCAQA.tsv). Each number or address below carries the claim id that backs it. The table's `verified` column records independent re-derivation from the bytes: 74 rows confirmed, 17 corrected, before the follow-up of 2026-11-22 (the README's claim-count table has the current totals). One verifier point, that p30 reaches an EI through 1:5c57, is disputed in the CCAQA-27 evidence: that path reaches 1:8137 only with R3a = 0xC0, which takes the write path (CCAQA-29).

Short-index displacements are signed, so `[Rd2+82]` with Rd2 = 0x0280 is 0x0202. RAM addresses in this note follow that rule.

## Members

| Member | Size | sha256 (first 16) | Cylinders (1:30af) | Firing order (1:2daf) | HSI mask | HLOS count | Code differences |
|---|---|---|---|---|---|---|---|
| `eec-v/eecanalyzer/CCAQA/A4X2.BIN` | 114,688 | 4b8564c78fad1342 | 6 | 1-4-2-5-3-6 | 0xE1 | 0x29AB | reference |
| `eec-v/eecanalyzer/CCAQA/VML0.BIN` | 114,688 | 0307ec6c9d5263a5 | 8 | 1-3-7-2-6-5-4-8 | 0xE9 | 0x29B5 | one immediate, 8:21c0 (0x8235 vs 0x8234) |

- **Bank map used** (CCAQA-01). File 0x00000-0x0DFFF is bank 1 at 0x2000-0xFFFF; file 0x0E000-0x1BFFF is bank 8 at 0x2000-0xFFFF (file order [1, 8]). eec-dis states the same map, and its code checksum sums to 0.
- **Same code in both members** (CCAQA-08). The 21,732 reachable instructions, both vector tables, the dispatch tables and the SFR reference list are byte-identical, apart from 8:21c0. The members differ only in calibration (CCAQA-09), and three calibration bytes change interrupt-relevant behaviour (CCAQA-33, CCAQA-50).

**Method** (CCAQA-03 to CCAQA-07)

- A scratch recursive walker over the prebuilt `eec-dis`, which decodes one bank:address at a time. It starts from:
  - reset;
  - all 80 vector entries;
  - the 60 entries of the background task table at 1:5908;
  - the two SCP message-type handlers and the 16 SCP ID handlers of 1:563a (CCAQA-89, CCAQA-90);
  - the push-immediate continuations.
- It models 26 inline-argument entry points, 22 of which are called by walked code. Missing these is what produced the illegal stops and the "BANK3" sites in the earlier census (CCAQA-04, CCAQA-05).
- All reachable code runs in register bank 0, so every R00-R23 operand is an SFR access (CCAQA-06).
- No ALT stack use exists (CCAQA-07).
- `eec-run` was used only as a reachability hint (CCAQA-87).
- Coverage check (CCAQA-91). Bank 8 has 644 bytes outside the walk, 284 of them not 0xFF. Each piece is classified (header, tables, uncalled library entries, skipped bytes). Bank 1 from 0x5980 is fully walked up to 1:8628; after that it is 0xFF except for the ID bytes.
- Linear-sweep leads were each confirmed or rejected against the walk (CCAQA-84 to CCAQA-86).

## 1. Vector tables

The bank-1 table holds the handlers. In bank 8, each live entry is a 5-byte `rombank 1; jump` trampoline to the same bank-1 handler. Both tables are the same in both members (CCAQA-13, CCAQA-14).

| Prio | Source | Bank 1 vector -> handler | Bank 8 vector -> handler | Kind |
|---|---|---|---|---|
| 0-7 | HSO pins 0-7 | 1:6e89, 6e8e, 6e94, 6e9a, 6ea0, 6ea6, 6eac, 6eb2 | 8:2073-2096 -> same bank-1 addresses | live |
| 8 | HSO pin 8 | 1:5980 RETEI | 8:2072 RETEI | lone RETEI |
| 9 | HSO pin 9 | 1:7262 | 8:209b -> 1:7262 | live (trampoline in bank 8) |
| 10-16 | HSO A-F, HSI FIFO half | 1:5980 | 8:2072 | lone RETEI |
| 17 | INT pin | 1:5981: `jb B5,Rb1` -> 1:7274, else RETEI | 8:20aa: `jb B5,Rb1` -> `rombank 1; jump 7274`, else RETEI | live, gated by Rb1.5 (CCAQA-15) |
| 18 | HSI0 pin | 1:5990 | 8:20a0 -> 1:5990 | live |
| 19-29 | HSI data, HSI1, A/D, alt timer, HSO 0x10-0x15 | 1:5980 | 8:2072 | lone RETEI |
| 30 | HSO 0x16 (software) | 1:5a26 | 8:20a5 -> 1:5a26 | live |
| 31-39 | HSO 0x17-0x1F | 1:5980 | 8:2072 | lone RETEI (p39 too, CCAQA-16) |

**Entry and exit** (CCAQA-17)

- Every live bank-1 handler starts with PUSHP; the bank-8 trampolines have none.
- INFERENCE: the PUSHP saves the interrupted program bank, because PSW.MB changes one instruction after the ROMBANK jump. POPP then RETEI returns to that bank.

| Handler | Services | SFRs | Schedules next | Re-arms itself | 0x05 | EI inside | Ends |
|---|---|---|---|---|---|---|---|
| p0-p7, 1:6e89-6ebd -> 1:6dad | injector n: close event after an open with T | reads 0x06, 0x13; writes 0x1F, 0x0E, 0x0D | close of channel n, slot 2n+1, command n; a close 65,536 or more ticks ahead is left to the tick (R98 bit 5) (CCAQA-18) | no. T comes from the next open, only when a close is still pending (CCAQA-19) | no | no | POPP; RETEI |
| p9, 1:7262 | HSO9 pulse, deferred request | 0x06, 0x13, IOS b7, 0x1F, 0x0E, 0x0D | 0x29 in slot 0x15, then 0x09 in slot 0x17 at + [Re6+10] (CCAQA-22) | no. 0x89 is issued only when a new request comes more than 6 ticks before the running pulse ends (CCAQA-23) | no | no | RET -> 1:5c8b |
| p17, 1:7274 | companion-chip interrupt | companion 0x0F00/0x0F01 only; may write 0x08 (1:73fa) | none | n/a | no | **yes**, 1:814c and 1:73fd, so nesting is possible (CCAQA-24) | pops; POPP; RETEI |
| p18, 1:5990 | HSI FIFO: HSI0, 3, 5, 6, 7 (and the HSI1 flag) | IOS b2, 0x06, 0x13, 0x0E (word), 0x0D, 0x0C; A/D 0x04/0x05; HSO for HSO8, HSO9 and injectors | spark/HSO8, HSO9, injector events (CCAQA-25, CCAQA-26) | n/a (pin source) | 1:5fe3, 1:644f (reads), 1:6af5 (incb) | no | POPP; RETEI (empty FIFO), else RET -> 1:5c8b |
| p30, 1:5a26 | 1 ms tick | see §2-§6 | 0x96 at entry + 0xBB (CCAQA-27, CCAQA-28) | yes, every pass | 1:5a44 (gated), 8:f225, plus the HSI-path sites | no on its paths (CCAQA-29) | 1:5c8b |

**Common epilogue** (CCAQA-30). 1:5c8b runs PUSHP; DI; then two `bank0; stw R0,[R0+1f00]`; POPP; POPP; RETEI.

## 2. Interrupt enable

**Mask writes**

| Site | Write | Value | Condition | Label |
|---|---|---|---|---|
| 8:22ec | byte 0x08 | 0x04 (HSI0 pin) | always | FACT (CCAQA-31) |
| 8:22f2 | byte 0x08 | 0x06 (adds INT pin) | Rb1 bit 5 set | FACT (CCAQA-31) |
| 8:22f5 | word 0x12 | 0x02FF (p0-p7, p9) | always | FACT (CCAQA-31) |
| 8:22f9 | word 0x16 | 0x0040 (code 0x16, p30) | always | FACT (CCAQA-31) |
| 1:73fa | byte 0x08 | 0x06 | companion check passed; under DI, then EI | FACT (CCAQA-35) |
| 8:225b / 225d / 225f | 0x09 byte / 0x10 word / 0x14 word | 0 | boot only | FACT (CCAQA-37) |

**When the masks are written**

- The routine 8:2283 runs at boot (8:2165) and again in background task 5 (8:399e) on every loop (CCAQA-32). It also writes:
  - the HSI mask 0x0C, which is 0xE1 on A4X2 and 0xE9 on VML0 (CCAQA-33);
  - 0x1A = 0x20;
  - 0x1B = 0.

**Rb1 bit 5 and the INT pin**

- Rb1 bit 5 is 0 at the first mask write (CCAQA-34).
- Only 1:73f5 sets it. That happens after three companion registers give the right values (CCAQA-35):
  - register 0x54 reads 2;
  - after 0x10 is written with address byte 0xD0, register 0x50 reads 0x10;
  - (register 0x53 & 0x70) == 0x70.
- 1:7361, which runs the check, has three callers: 1:7403 (background task 0x19), 1:7420 and 1:72aa (p17). The last two run only once bit 5 is set, so the first enable can come only from task 0x19 (CCAQA-35).
- Whether the chip returns those values is UNKNOWN (CCAQA-36).

**EI and DI in the boot path** (CCAQA-38)

- I = 0 from reset; there is a DI at 8:2001 and another at 8:20b3.
- The mask writes run under PUSHP/DI/POPP.
- **The first EI is 8:2281**, the last instruction of init.
- The DI ... EI block in 8:fd82 is skipped at boot (R9a bit 4).

**Sources enabled in a normal run** (CCAQA-39)

- Enabled: p0-p7, p9, p18 and p30; p17 only after the companion check.
- Never enabled: p16, p19-p23 (no HSI data-available, A/D-done or alternate-timer interrupt), p8, p10-p15, p24-p29 and p31-p39.

## 3. HSO

**The 21 command writes** (CCAQA-40). Each one follows a time write to 0x0E.

| Site | Slot / mode | Time | Command | Decoded | Purpose | Claim |
|---|---|---|---|---|---|---|
| 8:2145 | manual, reserve, slots 0x17, 0x15, 0x13, 0x11, 0x0F...0x00 | timer+3 | = slot number | 0x00-0x0F pin low; 0x11 alt timer reset; 0x13, 0x15 counter #2, #4 stop; 0x17 software, no T | boot reservation | CCAQA-41, CCAQA-42 |
| 8:2233, 8:2240 | auto | timer+3 | 0x2B, 0x2F | HSOB, HSOF high | boot outputs | CCAQA-49 |
| 8:2277 | auto | timer+3 | 0x96 | T, code 0x16 | first tick | CCAQA-28, CCAQA-45 |
| 1:5b47 | auto | entry + 0xBB | 0x96 | T, code 0x16 | tick re-arm | CCAQA-27, CCAQA-45 |
| 1:5a8e | auto | timer+3 | 0x0A / 0x2A | HSOA low/high | tick output | CCAQA-49 |
| 1:5b1c | auto | timer+4 | 0x0C / 0x2C | HSOC low/high | tick output | CCAQA-49 |
| 8:36cb (helper 8:36c0) | auto | timer+3 | 0x07/0x27, 0x0B/0x2B, 0x0D/0x2D, 0x0F/0x2F | on/off | background outputs; HSO7 only when [Rfa+6] != 0x0100 (A4X2) | CCAQA-49, CCAQA-50 |
| 1:6ca6 + 1:6cd8 | manual, slots 2n and 2n+1 | computed | n\|0x20, n | injector open and close together | injection | CCAQA-46 |
| 1:6da3 | manual, slot 2n | computed | n\|0x20 or n\|0xA0 | open, T when the close is still pending | injection | CCAQA-19, CCAQA-46 |
| 1:6e1c, 1:5ad6 | manual, slot 2n+1 | computed, or timer+4 | n | injector close | injection | CCAQA-18, CCAQA-46 |
| 1:6420 | manual, slot 0x11 | computed start | 0x28 | HSO8 high | spark/HSO8 (INFERENCE) | CCAQA-47, CCAQA-53 |
| 1:6441 | manual, slot 0x13 | start + [Rd2+86] | 0x08 | HSO8 low | spark/HSO8 | CCAQA-47 |
| 1:63a1, 1:63fe, 8:5593 | manual, slot 0x13 | timer+2 | 0x08 | HSO8 low now | forced end | CCAQA-47 |
| 1:7235 | manual, slot 0x15 | computed | 0x29 | HSO9 high | HSO9 pulse | CCAQA-48 |
| 1:725b | manual, slot 0x17 | start + [Re6+10] | 0x09 | HSO9 low | HSO9 pulse | CCAQA-48 |
| 1:71db | manual, slot 0x17 | running pulse end | 0x89 | HSO9 low + T | raises p9 | CCAQA-23, CCAQA-48 |

**Injector channels** (CCAQA-20, CCAQA-21)

- n runs from 0 to cylinders-1, taken from the firing-order table: HSO0-5 on A4X2 and HSO0-7 on VML0.
- That these channels drive the injectors is INFERENCE.

**By purpose**

- **Injectors:** n|0x20 (open), n|0xA0 (open with T), n (close) (CCAQA-46).
- **Spark/HSO8:** 0x28 and 0x08, never with T, so p8 never fires (CCAQA-47).
- **HSO9:** 0x29, 0x09 and 0x89 (CCAQA-48).
- **Periodic tick:** 0x96 (CCAQA-45).
- **Software codes 0x16-0x1F:** 0x16 with T; 0x17 once at boot without T; 0x18-0x1F never.
- **Timed A/D start 0x10:** never.
- **Alternate timer reset 0x11:** once, at boot.
- **Counters 0x12-0x15:** 0x13 and 0x15 (stop) at boot only (CCAQA-42, CCAQA-51).
- **Timer-select bit:** never set (CCAQA-51).

**Manual-load registers** (CCAQA-52)

- 0x1F is written at 35 sites.
- 0x1B is written at 8:2148 (reserve on), 8:215c (reserve off) and 8:2283 (cleared).
- 0x1B is also read, by the read-modify-write at 8:2148 and 8:215c, but bit 6 (watchdog-reset flag) is never tested. HWREF says a read of 0x1B clears that flag; whether these reads do is silicon behaviour (UNKNOWN), so the V2 model should apply the read side effect there.
- Never touched: 0x1E, 0x1C, word 0x18, and slots 30/31. 0x1D and 0x19 are read only as LSI D and LSI C.

**Reserved slots** (CCAQA-41, CCAQA-43, CCAQA-44)

- Reserved: 0x00-0x0F, 0x11, 0x13, 0x15 and 0x17.
- Auto-load commands are written with 0x1F cleared, so the ROM never picks their slot. By hardware allocation they share the other 10 usable slots (INFERENCE, CCAQA-44).
- On A4X2 (6 cylinders) slots 0x0C-0x0F are never written again after boot. Only VML0 uses all 16 injector slots (CCAQA-43).

## 4. Timers, HSI and A/D

**Master timer** (CCAQA-54)

- Word 0x06 is read at 49 sites and byte 0x13 at 29. Event times are 24-bit.
- Neither is written.

**Alternate timer** (CCAQA-55). Never used.

**HSI edge/mode 0x1A** (CCAQA-56, CCAQA-57)

- Written only at 8:22e7, value 0x20, at boot and on each background pass. It is never read.
- With pocket polarity (1 = rising), HSI5 is rising-only. The HSI5 dispatch tests the level bit, which fits that reading (INFERENCE, conflict C23).

**HSI FIFO** (CCAQA-58)

- The time word (0x0E) is read before the data byte (0x0D), at 1:599d and 1:59ab.
- The loop is shared by p18 and the tick (1:5b5a).
- At boot the FIFO is flushed by data reads only, and the sample register 0x0B is read once.

**A/D** (CCAQA-59)

- Immediate conversions only: channel 6 on HSI0 changes and in task 5; a table scan in task 4; channels 0x0B and 0x04 every 4th tick.
- The tick scan runs only while [Rec+a9] bit 5 is set. Task 0x22 sets that bit only after engine-run, vehicle-speed and steady-state tests; it is never set in an idle run (CCAQA-h4-4 to -h4-18).
- Completion is polled on IOS bit 3.
- Timed A/D and the A/D interrupts are never used.

**Tick period** (CCAQA-60, CCAQA-61)

- The tick re-arms at 0xBB = 187 ticks after the entry time stored at 0x0202 ([Rd2+82]; the short-index displacement is signed).
- At 18 MHz (io-timing §1.3.1) that is 997 µs, plus the entry latency each period.
- R5b divides it further: the DUCE/HLOS refresh runs every 8th tick, and 1:5c57 runs once in every 8 ticks.

## 5. Watchdog

| Site | Kind | Context | Claim |
|---|---|---|---|
| 8:2170 | incb | init, once | CCAQA-62 |
| 8:2327 | incb | RAM-clear loop, each word | CCAQA-62 |
| 1:5a44 | incb | tick, only while R6f has not counted down to zero | CCAQA-62, CCAQA-63 |
| 1:6af5 | incb | cylinder-event path (p18 and p30 trees), with the HLOS refresh | CCAQA-62, CCAQA-76 |
| 8:99f2 | incb | CPU self-test, task 0x38 | CCAQA-62 |
| 1:5fe3, 1:644f | A/D high-byte read | HSI path (p18 and p30 trees) | CCAQA-62 |
| 8:3617 | A/D high-byte read | background task 4 | CCAQA-62 |
| 8:3fee | A/D high-byte read | background task 5 | CCAQA-62 |
| 8:f225 | A/D high-byte read | tick, every 4th, while [Rec+a9] bit 5 is set; never in an idle run | CCAQA-62, CCAQA-h4-3, CCAQA-h4-18 |

**Software watchdog** (CCAQA-63, CCAQA-64)

- The dispatcher reloads R6f = 0xFF before each task (8:235b).
- The tick decrements R6f and stops kicking once it reaches zero, then records the stuck task index.
- The tick itself keeps running after that. About 255 ms of background stall leads to a hardware reset roughly 21 ms after the last 0x05 reference, unless one still runs: the tick's 8:f225 read, the HSI-path sites, or a stuck task's own read (INFERENCE, CCAQA-64).

**Other cases**

- The dispatcher overrun 8:236e (DI; loop) ends in a watchdog reset (CCAQA-65, INFERENCE).
- A failed self-test parks in 8:98a1, which keeps R6f full, so the tick keeps the module alive (CCAQA-66).

**What a V2 health check can conclude**

- "Watchdog serviced" alone does not show that the tick ran, because background tasks 4 and 5 and the HSI path also reference 0x05.
- Use R5b instead (CCAQA-69).

## 6. I/O expander

- **Boot** (CCAQA-67)
  - 8:20b4 sets 0x11 = 0x81, then 8:20b7 sets IOS bit 4 (expansion on).
  - Init leaves R54 = 0x08 and R55 = 0x01.
  - The first tick writes these values to LSO (0x02) and LSO A (0x15).
  - LSO B, C and D are never written.
- **Reads** (CCAQA-68)
  - LSI D, C, B and A are read every tick and debounced.
  - LSI B bits 2-3 are read on the HSI path.
  - LSI A bit 5 is read in a timed wait inside self-test task 0x38.
- **No boot stall:** no code waits on an LSI value at boot. The expected boot values are only the LSO values above; the LSI responses are external (UNKNOWN, as for every strategy).

## 7. V2 proof 2 sources

| Proof source | Priority / vector | Handler | Taken when | Observable |
|---|---|---|---|---|
| HSO-sourced | p30, HSO code 0x16; 1:204C and 8:204C | 1:5a26 (via 8:20a5 in bank 8) | always: armed at boot (8:2277), re-armed every pass | R5b (0x5B) +1 per entry, written only at 1:5bc3; word 0x0202 = timer at the latest entry (boot seeds it with the first tick time) (CCAQA-69) |
| HSI-sourced | p18, HSI0 pin; 1:2034 and 8:2034 | 1:5990 (via 8:20a0) | on HSI0 edges only | count vector entries: the FIFO loop is shared with the tick, so R60/R62/R66 are not proof. Secondary: 0x020A/0x020C hold the time of the last accepted HSI0 change to 1 (CCAQA-70) |
| Timer-sourced | none | n/a | never enabled | n/a (CCAQA-39) |
| Optional extra | p17, INT pin | 1:7274 | only if the companion model passes 1:7361-73cb | I/O mask 0x08 becomes 0x06; Rb1 bit 5 set (CCAQA-35) |

**What the harness needs** (CCAQA-71). Without edges on HSI0, a correct emulator takes only p30. The harness must drive HSI0. HSI0 is the input whose changes start an A/D conversion. An accepted change to 1 records the event time that spark and fuel are scheduled from, so the edges must include rising data (CCAQA-25, CCAQA-59, CCAQA-70).

**Optional HSO evidence.** HSO p0-p7 and p9 occur only when events on one channel overlap (CCAQA-19, CCAQA-23). They can appear in an engine run, but they are not needed for the proof.

## 8. Contradictions and refinements

| # | Statement elsewhere | What CCAQA shows | Claim |
|---|---|---|---|
| 1 | eec-v.md §3.3 P3: live vectors in the 112 KB images include 39 | p39 is a lone RETEI in both banks | CCAQA-78 |
| 2 | eec-v.md §3.4 and P9: every banked image stalls polling LSI_EXP_A at boot | no boot LSI poll; LSI is read only in the tick and the self-test | CCAQA-79 |
| 3 | scan-all.txt `BANKn {0: 4, 3: 3}`, `illegal stops=13`; eec-v.md §4 row 1c "BANK3" | no BANK3 in reachable code; the census decoded inline-argument and operand bytes | CCAQA-80 |
| 4 | io-timing.md §2.8: HLOS writers are P3M, CDAN4, RZASA, NGIC9 | CCAQA writes the HLOS count too: 0x29AB / 0x29B5 at 0x0F61 | CCAQA-81 |
| 5 | io-timing.md §1.3.1: the tick ISR kicks the watchdog | only while R6f has not run out (software watchdog) | CCAQA-82 |
| 6 | eec-v.md §5 V2 proof 2: an HSI or timer source in a 2M-instruction run | CCAQA needs an HSI0 stimulus; it has no timer source | CCAQA-83 |
| 7 | sfrscan-8065.txt (linear sweep) CCAQA leads | 3 of 14 are real; the rest are data or operand bytes | CCAQA-84 |

No conflict with tables.md §5b. The CCAQA bank-8 stubs differ in form from its "typical stub" (no PUSHP), which that table does not exclude (CCAQA-17).

## Open points

1. **Companion responses for the INT pin.** What does the companion at 0x0F00/0x0F01 return for registers 0x54, 0x50 and 0x53? This decides whether p17 is ever enabled (UNKNOWN, CCAQA-36).
2. **0x1F00.** What is at 0x1F00? The code writes 0 there from the tick epilogue, the HSI path and the last background task, each time preceded by BANK0 (UNKNOWN, CCAQA-75).
3. **RAM hooks.** RAM content at 0x0D01 decides the 0x1800 hook, so the V2 model must not power up with 0x3B there. The 1:E002 write probe must see ROM (CCAQA-72, CCAQA-73).
4. **Channel purposes.** HSO8 as spark, HSO9's function, and the expander pins A, B, C, D, F and HSO7 are read from code shape only (INFERENCE, CCAQA-21, CCAQA-53).
5. **Further strategy behaviour, outside this note's scope:**
   - the 1:5632 SCP dispatch: the type byte has no bound check, so only types 0 and 1 are assumed (INFERENCE, CCAQA-90);
   - the RAM-pointer jumps at 1:74a8 and 1:8197, gated by a key and address received through SCP ID 0xB1 (CCAQA-12, CCAQA-74).

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- Both members, both banks: every vector resolves to the handlers above; p17 enters through a gate stub in each bank (8:20AA, 1:5981) (CCAQA-c1).

## Follow-up traces (2026-11-22)

Rows CCAQA-h4-1 to -h4-20; CCAQA-88 is superseded. See the README's follow-up section.

- **Tick A/D scan gate (byte 0x1629 = [Rec+a9], bit 5).** Shut for the whole of an idle run in both members, whatever the A/D inputs are. Bit 5 is set only at 8:f016, reached only through 8:ef98 (R89 bit 5). R89 bit 5 is set only at 8:7a82, once the engine-running flag (Ra4 bit 2 clear) has been clear for a total of at least 4 s since power-up; Ra4 is 0x84 from the boot OR table, and clearing bit 2 needs engine speed (word 0x017E) from HSI0 edges. The gate also needs [Rec+a4] bit 3, which needs vehicle speed (word 0x1202) from HSI5 pulses (CCAQA-h4-4 to -h4-10, -h4-12, -h4-18).
- **What the gate changes.** Only one immediate A/D conversion every 4th tick, alternating channels 0x0B and 0x04, and a read of 0x05. No HSO, mask or pending write (CCAQA-h4-1 to -h4-3).
- **The limits [Rf4+12c..13a]** are windows and change limits on filtered load (0x1372), engine speed (word 0x017E) and vehicle speed (word 0x1202), not on an A/D channel. The ECT and ACT tests sit in the 8:f450 entry test (CCAQA-h4-12 to -h4-16). The stimulus that would open the gate is in the README's §f notes.
- **Scaling (INFERENCE at 187,500 ticks per second).** Word 0x017E is about rpm x 4, and word 0x1202 about mph x 512 (CCAQA-h4-8, -h4-11).
- **Run-time RAM test.** Task 0x38's RAM test (8:99e4) writes and reads back 0x1000-0x17FF under DI and restores each word (CCAQA-h4-19).
