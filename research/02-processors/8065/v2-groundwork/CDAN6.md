# CDAN6: interrupts, timers and HSO, traced from the image

Summary:
1. Vectored priorities are 0-7, 9, 17, 18, 30 and 39. Both banks resolve to one set of bank-1 handlers; bank 8 holds 5-byte `rombank 1; jump` trampolines (CDAN6-12 to -16). Prio 9 is vectored and unmasked but never raised: its only raising command sits behind a compile-time switch that is off (CDAN6-25).
2. Init masks in exactly those sources (0x12 = 0x02FF, 0x16 = 0x8040, 0x08 = 0x04, or 0x06 once an external chip at 0x0F00 answers). The first EI is at 8:23ff. A background task rewrites the masks on every pass (CDAN6-38, -40, -43, -44). The sources that are raised in a normal run are prio 0-7, 18, 30 and 39, plus 17 if the device answers (CDAN6-48).
3. HSO: pins 0-7 are per-cylinder outputs (injectors, INFERENCE) in reserved slots 2n; pin 8 uses reserved slots 0x11 and 0x13; pin 9 is not driven in this build. The 1 ms tick is code 0x16 (`0x96`), and code 0x1F (`0x9F`) is a long-pulse timeout. The boot reservation issues codes 0x11, 0x13, 0x15 and 0x17 once, without T. After boot the alternate timer, the timed A/D and the event counters are unused (CDAN6-49 to -58, -63).
4. The tick's direct watchdog kick (1:6531) runs only while the background loop keeps reloading the software counter R77. The tick can also kick at 1:7b9c, through the HSI FIFO poll and the injector path, without R77 (CDAN6-32).
5. V2 proof 2 for CDAN6 is prio 30 (HSO code 0x16, no stimulus needed) plus prio 18 (HSI0 pin). Prio 18 needs HSI0 edges from the harness, and only the vector fetch proves it was taken. CDAN4 BBS4 has the same interrupt, timer and HSO structure and the same SFR references, at shifted addresses in a different build (CDAN6-75 to -84).

Every number and address below traces to a row of [`CDAN6.tsv`](./CDAN6.tsv) (ids in brackets). Labels: FACT, INFERENCE or UNKNOWN, as in the TSV.

## Members

| Member | Size | sha256 (prefix) | File order | Checksum | Reachable instructions |
|---|---|---|---|---|---|
| `eec-v/eecanalyzer/CDAN6/JJE1.BIN` | 114,688 | 1dce71a3d79d07b9 | [1, 8] | sums to 0 | 30,997 (bank 1: 12,618; bank 8: 18,379) |

Bank map (CDAN6-01, -02): file 0x00000-0x0DFFF is bank 1 at 0x2000-0xFFFF, and 0x0E000-0x1BFFF is bank 8 at 0x2000-0xFFFF. eec-dis's loader picks this map. Init sets 0x11 = 0x11 (8:20bb), so unprefixed indirect and indexed ROM reads, such as task tables, calibration and A/D lists, read bank 1.

**Method.** A recursive walk drives the prebuilt `eec-dis` one block at a time. It starts at the reset vector, all 80 vector slots, all 72 task-table entries and five computed-dispatch tables, and it follows `rombank n; call/jump` into bank n (CDAN6-03).

The walk has to model Ford's inline-argument calls (CDAN6-06): stubs entering 8:264e skip 4 bytes, stubs entering 8:7a5b skip 2, 8:4669 skips 7, and a `call 94ce; db N` wrapper makes its callers skip N bytes. Without this, data decodes as code; that explains the 23 illegal stops in the earlier census. With it, the walk has no illegal opcode and no overlapping decode.

**Coverage** (CDAN6-04, -05):
- The walk reaches every byte of bank 1 code from 1:64b6 to 1:fe01.
- In bank 8 it misses only the vector area, two inline-argument readers with no caller, four unused trampolines and the tail.
- A linear sweep finds no SFR write outside the walk that looks like code.

Scripts and listings are in `/private/tmp/claude-501/cdan6-v2/` (scratch).

**Register bank.** The only register-bank opcode reached is BANK0, at 20 sites; BANK1-3 are never reached. RB resets to 0 (documented reset value, INFERENCE), so RB = 0 throughout. Every byte reference and every even word-direct reference to 0x00-0x1F is a real SFR access. The one odd word-direct reference, 1:9a75 `ldw R34,R1`, reads RAM bank 1 word 0 (0x0100) under Table 6-6, not an SFR. R20-R23 are SP and ASP (CDAN6-07). There is no ALT prefix and no use of the ASP. ROMBANK is used for banks 1 and 8, plus one bank-0 data read at 1:9a80 on the KAM re-initialise path, as in CDAN4 (CDAN6-08).

**Background loop** (CDAN6-10, -11, -93, -94). 8:24ba sets R77 = 0xFF, then calls the bank-8 task whose address is at bank-1 `0x6426 + R63`, and steps R63 by 2. If R63 reaches 0x90 or more, the CPU stops at `di; sjmp self`. The table has 72 entries. A normal pass dispatches entries 0-69 (70 tasks); entry 69, 8:24f5, ends the pass and restarts the loop at R63 = 0.

Entries 70 (8:278c) and 71 (8:24f5) run only in a two-task loop. 8:24f5 sets it up when Rc2.7 = 1, R9b.7 or R9b.2 = 1, word 0x100A ([Re2+8a]) = 0x8102 and byte 0x101A >= 3. Only the handler for diagnostic service 0xB1 (1:9678) writes 0x8102 to 0x100A, and only when 0x101A = 3 and R9b.7 or R9b.2 is set. A normal run takes the full loop.

## 1. Vector tables

Both banks carry a full table. Bank 8's live slots are trampolines into bank 1 (CDAN6-12 to -14).

| Prio | Source | Bank 8 slot → | Bank 1 slot → | Real handler | Kind |
|---|---|---|---|---|---|
| 0-7 | HSO codes 0x00-0x07 (pins 0-7) | 8:2073 … 8:2096 → `rombank 1; jump` | 1:7fef … 1:8018 | 1:801c → 1:7e6a, channel n = prio | live |
| 8, 10-16 | HSO 0x08, 0x0A-0x0F, HSI FIFO half-full | 8:2072 | 1:64b6 | – | lone RETEI |
| 9 | HSO code 0x09 (pin 9) | 8:209b → 1:848c | 1:848c | 1:848c | vectored, never raised (CDAN6-25) |
| 17 | INT pin | 8:20af `jb B5,Ra8` → 8:20b3 → 1:8724, else RETEI | 1:64b7, same test → 1:8724 | 1:8724 | live, gated (CDAN6-15) |
| 18 | HSI0 pin | 8:20a0 → 1:64c9 | 1:64c9 | 1:64c9 | live |
| 19-29 | HSI data, HSI1, both A/D, alt timer, HSO 0x10-0x15 | 8:2072 | 1:64b6 | – | lone RETEI |
| 30 | HSO code 0x16 | 8:20a5 → 1:6513 | 1:6513 | 1:6513 (tick) | live |
| 31-38 | HSO 0x17-0x1E | 8:2072 | 1:64b6 | – | lone RETEI |
| 39 | HSO code 0x1F | 8:20aa → 1:7fea | 1:7fea | 1:7fea | live |

28 priorities go to a lone RETEI (CDAN6-16). CDAN4 BBS4's tables are byte-identical (CDAN6-17).

### Live handlers

| Prio | Entry and exit | Services | Schedules next | Re-arms itself | 0x05 | Evidence |
|---|---|---|---|---|---|---|
| 0-7 | `pushp; ldzbw R58,n` (prio 0: `clrw R58`) … `popp; retei` | reads 0x13/0x06 (24-bit time) | off event for channel n: slot 2n, command n (low, no T), not earlier than now + 4. If it is 65,536 or more ticks ahead, it writes no slot-2n event; unless R8d.5 is already set, it arms 0x9F at now + 0x2710 (auto-load) and sets R8d.5 | no (the on command with T is written by the scheduler) | no | CDAN6-18, -19 |
| 9 | `pushp; push 6a4f` … exit via 1:6a4f | 0x13/0x06, 0x1F, 0x0E, 0x0D, IOS b7 | pin 9 high (slot 0x15, 0x29), then low after [Re8+f0] (slot 0x17, 0x09) | no. The only 0x89 (with T) write, 1:83ef, is dead code behind `cmpb R0,0; je` at 1:8395, so this handler never runs | no | CDAN6-24, -25 |
| 17 | `pushp; jb B5,Ra8` … `popp; retei` | external device at 0x0F00/0x0F01 via 1:9923; message dispatch through 1:5dd4 → 1:73c5. On its device re-initialise path it writes 0x08 = 0x06 and executes **EI at 1:88d4**, so the rest of that run of the handler can be nested | – | – | no | CDAN6-26, -27 |
| 18 | `pushp`; IOS b2 test; `push 6a4f` … exit via 1:6a4f | HSI FIFO: time 0x0E then data 0x0D, repeated while IOS b2; mask 0x0C; per pin: HSI0 → 1:6b25, HSI7 → 1:6a75, HSI6 → 1:707b (HSI1 compiled out) | the HSI0 path drives pin 8 and the injector events, and writes LSO_A = 0xE7 | – | 1:7b9c on a sub-path | CDAN6-28 to -30 |
| 30 | `pushp; stw R6,[Rd4+82]` (word 0x0202) … exit via 1:6a4f | watchdog (gated), LSO 0x02, HSI FIFO poll, expander loopback, the 0x0C00 device, DUCE/HLOS at 0x0F40-0x0F6E | itself: auto-load, [0x0202] + 0xBB, command 0x96 | yes | 1:6531 while R77 ≠ 0; also 1:7b9c through the FIFO poll (IOS b2) and the injector path | CDAN6-31 to -33 |
| 39 | `pushp; scall 7f6b; popp; retei` | byte reads of 0x18 and 0x10 | calls 7e6a(n) for each pin n that is high with no pending bit | no | no | CDAN6-35 |

The common exit 1:6a4f is `pushp; di; bank0; stw R0,[0x1F00]` twice, then `popp; popp; retei` (CDAN6-34). No handler uses the ALT stack. Every handler ends in RETEI, and only prio 17 can run EI before its end (CDAN6-36).

## 2. Interrupt enable

Boot path (CDAN6-37 to -42):

| Step | Site | Action |
|---|---|---|
| 1 | 8:2001 | `di` (reset stub), then `jump 24b3`; SP = 0x176; `call 20b8` |
| 2 | 8:20b8 | `di` |
| 3 | 8:214d → 8:2401 | `pushp; di`; 0x08 = 0x04 (0x06 if Ra8.5); word 0x12 = 0x02FF; word 0x16 = 0x8040; `popp` |
| 4 | 8:23d9-23dd | `clrb R9; clrw R10; clrw R14`. These are the only pending writes |
| 5 | 8:23df-23e6 | drain the HSI FIFO (data reads while IOS b2) |
| 6 | 8:23eb-23f8 | auto-load the first tick: time = timer + 3, command 0x96 |
| 7 | 8:23ff | `ei` (the first one), then `ret` into the background loop |

The EI at 8:fe83 is skipped at boot because R91.4 is set at 8:2147. The EI inside 1:9923 sits between `pushp` and `popp`, so I comes back as 0 (CDAN6-41, -42).

Two points matter for an emulator:
- **The masks are rewritten on every background pass.** Background task 5 (8:30d7) calls 8:2401 first (CDAN6-43).
- **The INT source (prio 17) depends on hardware.** Ra8.5 is cleared by the boot RAM clear. Its only setter is 1:88cc, reached through 1:884a only when the device at 0x0F00 passes two checks: register 0x54 reads 2, and register 0x50 reads 0x10 after a write. Then 0x08 = 0x06 is written inside `di; nop … ei` (CDAN6-44 to -46).
  - 1:884a is reached from background task 27, which retries every pass until the device answers.
  - It is also reached from the prio-17 handler itself. That is the nesting path noted above.
  - The boot register-init table (1:5C04) never touches Ra8 or any SFR (CDAN6-93).

Enabled in a normal run (CDAN6-47, -48): prio 0-7, 9, 18, 30 and 39 always, and prio 17 once the 0x0F00 device answers. The mask bits match the vectored priorities exactly. Prio 9 is enabled but never raised, because no reachable command sets T on channel 9 (CDAN6-25).

## 3. HSO

**Boot reservation** (CDAN6-49, -50). In manual-load mode the strategy writes and reserves 12 slots: 0x17, 0x15, 0x13, 0x11, 0x0E, 0x0C, 0x0A, 0x08, 0x06, 0x04, 0x02, 0x00. Each gets command byte = slot number, time = timer + 3, and no T bit. So codes 0x17, 0x15, 0x13 and 0x11 are issued once here; 0x12, 0x14 and 0x18-0x1E never appear (CDAN6-53). When those commands execute they are inert or harmless (INFERENCE). After boot, the reserved slots are used exactly as follows (CDAN6-51):

| Group | Command(s) | Slot | Sites | Notes |
|---|---|---|---|---|
| Injectors, pins 0-7 (INFERENCE, CDAN6-22) | on `0xA0+n` (high, T) or `0x20+n` (high, no T, when width < 0x96); off `n` (low, no T) | 2n, or auto-load for some on events | 1:7e4f, 1:7e5b, 1:7d3d, 1:7d6c, 1:7f2a | channel n = cylinder n+1; firing order 1-3-7-2-6-5-4-8; n is 0-7 at every site (CDAN6-20, -21, -23) |
| Pin 8 (spark output, INFERENCE) | `0x28` high; `0x08` low | 0x11 high, 0x13 low | 1:739d; 1:731e, 1:737b, 1:73be | time from the last HSI0 edge + [Rd4+88], width [Rd4+86] (CDAN6-56) |
| Pin 9 | `0x89` low with T; `0x29` high; `0x09` low | 0x17 low, 0x15 high | 1:83ef; 1:845f; 1:8485 | never runs: 1:83ef is dead (1:8395 `cmpb R0,0; je 83b7` always returns), and 845f/8485 are reached only from the prio-9 handler (CDAN6-24, -25) |
| Periodic tick | `0x96` (code 0x16, T) | auto-load | 8:23f5 (first arm), 1:662f | 187 ticks after the ISR's entry time (CDAN6-31, -64) |
| Long-pulse timeout | `0x9F` (code 0x1F, T) | auto-load | 1:7f45 | now + 0x2710 (CDAN6-19, -66) |
| Timed A/D 0x10, alt timer 0x11, counters 0x12-0x15 | 0x11, 0x13, 0x15 once at boot (no T); none after boot; 0x10, 0x12, 0x14 never | boot only | 8:212c | CDAN6-53 |
| Software codes 0x17-0x1E | 0x17 once at boot (no T); 0x18-0x1E never | boot only | 8:212c | CDAN6-53 |

The 16 command sites are listed in CDAN6-52; three of them (pin 9) never run. No command sets b6, so every event uses the master timer (CDAN6-53).

**Manual-load registers** (CDAN6-54, -55):
- 0x1F is written at 28 sites: select (b6), start (b7) and clear (b5, at 1:7e06).
- 0x1B is used only by the boot reservation and by `clrb R1b` in 8:2401.
- 0x1E is never accessed, and nor is 0x1C-0x1D as the time/count read register. 0x1D appears only as LSI/LSO D.
- Slots 30 and 31 are never selected.
- Every manual write first waits for IOS b7 to clear.

## 4. Timers, HSI and A/D

**Master timer** (CDAN6-57). There are 37 word reads of 0x06 and 50 byte reads of 0x13, and no writes to either. Ford's idiom is `ldb Rx,R13; ldw Ry,R6; cmpb Rx,R13; jne`, which gives a 24-bit time, and the strategy compares times as 24-bit values. This confirms the high byte at 0x13. The diagnostic service 0x27 handler also reads the timer as a seed.

**Alternate timer** (CDAN6-58): unused.

**HSI** (CDAN6-59 to -61):
- The HSI mask is 0xC1 (HSI0, HSI6, HSI7). The HSI1 bit is compiled out.
- Edge/mode 0x1A = 0x00 (8:2449, byte write) is its only reference. Whether 0 means rising-only or both edges is a silicon fact (C23): UNKNOWN. The HSI service finds changes by XOR of old and new levels and branches on the new level, so the code handles both directions either way (INFERENCE, CDAN6-60).
- The FIFO is read time first, then data.
- The HSI sample register 0x0B is read at boot and in one background task.

**A/D** (CDAN6-62, -63):
- Only the immediate converter is used, by background task 8:3028. Its list (bank-1 0x5ADE) is channels 3, 0, 1, 2, 3, 5, 6, 7, 8, 3, 9, 12, 13, 3, 14, 15.
- The task waits for IOS b3 with interrupts enabled, then reads 0x04 and 0x05 under DI.
- The timed A/D is never used: 0x07 and 0x0F are not referenced and IOS b6 is not tested.

**Tick period** (CDAN6-64, -65). The tick period is 0xBB = 187 ticks from the ISR's entry time. At 18 MHz, the io-timing §1.3.1 reading (INFERENCE, strong), that is 0.997 ms. It is 1.197 ms at 15 MHz and 0.898 ms at 20 MHz. Because the base is the entry time, each period also gains the entry latency. The 187,496 constant is already in io-timing (CDAN6-67).

## 5. Watchdog

| Site | Instruction | Context | Claim |
|---|---|---|---|
| 1:6531 | `incb R5` | tick ISR, only while `djnz R77` stays non-zero | CDAN6-32 |
| 1:7b9c | `incb R5` | injector routine 1:7978, reached only through the HSI0 path 1:6b25 (prio-18 handler, or the tick's FIFO poll when it finds an HSI0 change); runs when R8d.3 is set and the per-cylinder counter is odd, with a DUCE key write; does not depend on R77 | CDAN6-32, -68 |
| 1:6a64 | `incb R5` | 1:6a60 device set-up (init 8:217d and background) | CDAN6-68 |
| 8:215a | `incb R5` | init | CDAN6-68 |
| 8:2489 | `incb R5` | boot RAM-clear loop | CDAN6-68 |
| 8:941e | `incb R5` | background RAM test, with a DUCE key write | CDAN6-68 |
| 8:3044 | `ldb R39,R5` | A/D result high, background task 4; it also counts as a service (INFERENCE) | CDAN6-68, -69 |

**Software watchdog.** The background loop reloads R77 = 0xFF before every task. The tick decrements it. If R77 reaches 0, the tick stops its direct kick at 1:6531 and records the stuck task index R63 in [Rd4+95]. The 1:7b9c kick can still happen while HSI0 edges arrive, because it is reached only through the HSI0 path 1:6b25; with the engine stopped there is no other kick from the tick (CDAN6-32, -87). The 0x1B bit 6 reset cause is never tested (CDAN6-70).

## 6. I/O expander at boot

| Site | Use | Values | Claim |
|---|---|---|---|
| 8:2182-21bd via 8:2491 | three LSO frames (A strobed with bit 7) | A 0xEE/0x6E, B 0x24; A 0xE8/0x68, B 0xAF, C 0xFE, D 0x03; A 0xE9/0x69, B 0x01 | CDAN6-71 |
| 8:21c6-21e5 | loopback, before EI | write 0xE5 to A; loop until (LSI_A & 0x7F) = 0x65 | CDAN6-72 |
| 8:3054-30a1 (task 4), 1:a461 | serial read handshake | A = code \| 0x40; poll while (LSI_A & 0xE0) = 0x40; need LSI_A = code \| 0xC0; codes 01-05, 08, 09, 0D | CDAN6-73 |
| 1:6641-6660 (tick) | loopback on every tick | write 0xE4; loop until LSI_A = 0x64 | CDAN6-33 |
| 1:6b30 (HSI0 edge) | LSO_A write | 0xE7 | CDAN6-30 |

The constants are byte-identical in BBS4 (CDAN6-74).

## 7. V2 proof 2 sources

| Role | Source | Vector path | Stimulus | Evidence that it was taken | Claim |
|---|---|---|---|---|---|
| HSO | prio 30, HSO code 0x16 | 8:204C → 8:20a5 → 1:6513 (bank 1: 1:204C → 1:6513) | none; armed by init | R62 increases by 1 per tick; after the boot RAM clear nothing else writes it; word 0x0202 = timer at each entry; 0x05 referenced at 1:6531 | CDAN6-75, -76, -79 |
| HSI | prio 18, HSI0 pin | 8:2034 → 8:20a0 → 1:64c9 (bank 1: 1:2034 → 1:64c9) | edges on HSI0 (crank reference) | only the vector fetch at 1:2034 or 8:2034, or execution at 1:64c9 or 8:20a0. R60, the edge count 0x0474 and the edge time 0x020A also move when the tick polls the FIFO, so they do not prove the interrupt | CDAN6-77, -78 |

No timer-sourced interrupt is available. The alternate-timer overflow is masked, and the 8065 master timer has no overflow interrupt. The only other non-HSO source is prio 17, which needs a model of the 0x0F00 device (CDAN6-80). So a V2 health run on CDAN6 must drive HSI0 edges and count prio-18 vector entries to meet proof 2.

## 8. Contradictions and refinements

| # | Document | What the ROM shows | Claim |
|---|---|---|---|
| 1 | io-timing §7.1 lists 0x10-0x11 and 0x18-0x19 as word-only; tables.md §5b lists 0x10-0x11 as word-only (it has no 0x18 entry) | the long-pulse handler and the injector scheduler read 0x18 and 0x10 **by byte** (17 sites). What the silicon returns for such a byte read is UNKNOWN; the code expects real per-bit values (INFERENCE) | CDAN6-85, -86 |
| 2 | io-timing §1.3.1: the tick ISR "kicks the watchdog" | the direct kick runs only while the software counter R77 survives; a second kick at 1:7b9c needs HSI data | CDAN6-87 |
| 3 | eec-v.md §3.4: the background E0/40 poll is the first expander stall | the boot loopback (8:21c6) comes first, and the tick repeats a loopback every tick inside the ISR. An LSI model that does not echo hangs boot, or later hangs the tick with interrupts off | CDAN6-88 |
| 4 | sfrscan-8065.txt lists 19 CDAN6 hits | 17 are not reachable code; only 8:212f and 8:2144 are real | CDAN6-89 |
| 5 | tables.md §5b: a typical stub is "PUSHP + ROMBANK/JUMP + POPP/RETEI" | the bank-8 stubs are a bare `rombank 1; jump`; PUSHP and POPP are in the bank-1 handlers | CDAN6-90 |
| 6 | io-timing §2.7: no nesting by hardware; software nests by masking and EI (agrees) | refinement: CDAN6 nests in one place only. The prio-17 handler can execute EI part-way through (1:88d4); no other handler does | CDAN6-26, -36 |

What agrees:
- eec-v.md §3.3 P3's census of vectored priorities (0-7, 9, 17, 18, 30, 39). Refinement: prio 9 is never raised in this build (CDAN6-25).
- P1's width rules: byte 0x11 = bank select, word 0x10 = pending, 0x15/0x17/0x19/0x1D = LSI/LSO by byte.
- io-timing §6.1 / Table 6-20 bit order. The enabled bits equal the vectored priorities.

Other points for V2:
- **Writes near 0x1F00.** Every store to 0x1F00 is preceded by BANK0: in the ISR exit, at 1:6e8c, and 16 times in task 8:24f5, which also writes 0x1FFF. Task 0 can call code in RAM at 0x1F1C (CDAN6-91, -92).
- **Stack moves.** The background RAM test moves SP to 0x50 and 0x400 under DI (CDAN6-95).
- **I/O status.** The only write to 0x0A is the expansion enable (CDAN6-96).
- **External devices.** The 0x0F00, 0x0C00-0x0C91 and 0x0F40-0x0F6E devices are outside the ROM (CDAN6-97).

### CDAN4 compared

| Item | CDAN6 JJE1 vs CDAN4 BBS4 | Claim |
|---|---|---|
| Build | different: 19,310 bytes differ in bank 1 and 43,286 in bank 8 | CDAN6-81 |
| Vector tables, handler addresses | identical | CDAN6-17, -83 |
| Tick | 1:662a, `ad3w Re,R48,bb` then `ldb Rd,96`, in both | CDAN6-83 |
| Masks, HSI mask, edge/mode, slot reservation, expander constants, HLOS count 10,667, pointer table, firing-order table, dispatch tables 1:5dd4-5e4f | identical | CDAN6-74, -82, -83 |
| SFR references | 284 at 280 instruction sites in each, with identical instruction text. Addresses are equal, except +3 for 3 bank-1 sites from 1:f9ed and +4 for 38 bank-8 sites from 8:53c1 | CDAN6-82 |
| Interrupt code 1:6400-1:8A00 | 98 bytes differ: the task table, five compile-time switches (`cmpb R0,0` vs `cmpb R0,1`), timing constants and two call targets | CDAN6-84 |
| Inline fetchers | 8:264e and 8:4669 at the same address; 8:7a5b and 8:94ce in CDAN6 are at 8:7a5f and 8:94d2 in BBS4 | CDAN6-82 |

So the V2 oracle for CDAN4 and CDAN6 is the same. Only the constants that tune behaviour differ.

## Open points

1. What does pin 8 drive: EDIS SAW or SPOUT? This links to eec-v.md §10 question 13 (CDAN4 ignition). CDAN6-56 is INFERENCE only. Pin 9 is not driven in this build (CDAN6-25).
2. What is the device at 0x0F00/0x0F01, and what does it answer to the probes of registers 0x54 and 0x50? This decides whether prio 17 is ever enabled in an emulator (CDAN6-44, -97).
3. What do the BANK0 + `stw R0,[0x1F00]` pairs and the 0x1FFF write do on a production board? Is 0xE002 ever writable, which would enable the RAM hook at 0x1F1C (CDAN6-91, -92)?
4. What does a byte read of the word-only SFRs 0x10 and 0x18 return on the 8065 (CDAN6-86)? This ROM expects the real low byte: with 0xFF from both, the prio-39 handler would never reschedule a channel.
5. What is the polarity of 0x1A = 0x00 (C23, CDAN6-60)? The ROM handles edges in both directions, so this changes when the HSI0 interrupt fires, not whether the code copes.
6. Is the 0x0C00-0x0C91 device the same part as CBR2's unknown 0x0C80-0x0C9F window (eec-v.md §10 question 3)? This belongs to the X1 census.

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- Both banks: every vector resolves to the CDAN4 handlers (CDAN6-c1).
- Pending registers are written only by the boot clears 8:23d9-23dd; no 0x1C or 0x1E reference (CDAN6-c2).
- Byte quotes corrected in CDAN6-20 and CDAN6-46 (the claims stand).

## Follow-up traces (2026-11-22)

- The CDAN4 follow-up on the 0x0F00 message paths holds for JJE1: its walked message, receive and timeout code is byte-identical to BBS4's apart from three rombank-8 helper call offsets and the shifted bank-8 inserts (CDAN4-h5-17). So prio 17's 1:5dd4 dispatch reaches only 1:73c5 for the ids the ROM queues, and host data on those paths can write masks, pending registers or 0x0D/0x0E (CDAN4-h5-1 to -h5-23; README §f.1 H4). This extends open point 2.
- CDAN6-94 reworded: the writers it names, 1:8966 and 1:9678, are those of word 0x100A, not of the init-table byte 0x110A (CDAN6-a-1).
