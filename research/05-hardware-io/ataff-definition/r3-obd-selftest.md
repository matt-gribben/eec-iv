# RUTH (ATAFF): OBD-II, the self-test and the code store over the EBC (RUTH full build R3, group C)

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at fc9ee7d. Labels: **FACT** =
code bytes at the address given, or a run; **INFERENCE** = reasoned, with what would confirm it;
**UNKNOWN** = hardware the code cannot show, or a ROM path this pass did not read (said which).
Addresses are `bank:addr`; image `research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration is
bank 1. Reading rules as `r2-fuel-air.md` section 2.4 (a short-indexed offset is a signed byte;
`cmp A,B` sets carry when A >= B).

Scope: everything **above** the bus controller. Group B traces the controller's register map
(helper 0:5A1D, the frame protocol) and builds the model; this note reads the controller only as
far as the diagnostic code uses it, and states what the model must provide (section 9). Where the
two notes differ on a register, group B's trace decides.

Tools: `tools/ruthdis.py` (listings that step over inline arguments), `tools/ruth_timers.py` (timer
units), and the probe `tools/probes/probe_r3c.rs` (copy to `emulator/tests/`, run
`cargo test --release --test probe_r3c -- --nocapture`; it reads the program counter and RAM only).

## Summary

- **There is no self-test pin.** KOEO, KOER and an output test are started only by a diagnostic
  request on the link: mode 0x31 with routine 0x81, 0x82 or 0x84 (0:5539), the only writers of
  the request bits R77.7, R77.5, R77.3 (FACT for the listings of banks 0, 8, 9).
- **The link is the EBC.** Requests are polled from the controller's receive register 0x0F02
  about every 66 ms (0:4E4E, task 8:25BB); answers go through a ten-entry queue at 0x0400 and 22
  message descriptors at 1:7EB6 (pointer table 1:7F52). The whole path is gated by R62 bit 5, which
  only the controller probe 0:496F sets, so **on today's silent stub no request can arrive and
  nothing is ever sent** (FACT, runs 1 to 4: 0:4E54 and 0:31CD never execute).
- **Two request classes** (FACT): functional OBD-II (receive index 1; modes 0x01, 0x02, 0x03,
  0x04, 0x06, 0x07, 0x08 at 0:4EBE; no 0x05 or 0x09) and physical Ford diagnostics (receive index 0;
  19 modes at 1:7F8A: 0x03, 0x13, 0x14, 0x22, 0x23, 0x25, 0x27, 0x2A, 0x2C, 0x30 to 0x34, 0x36, 0x37,
  0x3F, 0xB0, 0xB1). Index 2 is the PATS functional address (group B).
- **Code store** (FACT): 190 two-byte records at 0x0900-0x0A7B, code = word at 1:79DA +
  (record - 0x0900); byte 0 bit 5 = stored, bits 0-3 = the two-trip state, byte 1 = the age
  count and the on-demand mark. Records 0x0900-0x09EC are the emission (two-trip) class, counted
  in 0x0872; 0x09EE-0x0A7A the rest, counted in 0x086C. Same design as FTE1 (`stored-codes-v4r.md`).
  Run 3: three pending codes become stored on the second key cycle, 0x0872 = 3.
- **No malfunction lamp from codes on this calibration** (FACT): 1:6814 = 00 skips the lamp
  request (8:7757-8:775D). The lamp output R9B bit 3 is on only as a bulb check with the key on
  and the engine not turning (run 2: on from 0.26 s to 3.5 s, off with four stored codes in run 4).
  Mode 0x01 PID 0x1C answers 0x04 ("OBD I", 1:6848).
- **Freeze frame** (FACT): one frame at 0x0852-0x0862 and 0x08AB, taken by the first fault of the
  two-trip classes (0:8578-0:85CE), served by mode 0x02.
- **Clearing** (FACT): mode 0x04 or 0x14 sets 0x13B1 = 1; the diagnostic executive clears the
  records, counters, freeze frame and monitor states on its next pass (8:73CE-8:7410). A lost
  keep-alive signature runs the same clear (run 1).
- **Keep-alive memory**: the records, counters and freeze frame lie in 0x0800-0x0AFF. Run 3 keeps
  that range over a key cycle and the module accepts it (R58 bit 7 stays clear): the range is
  enough (FACT for these runs; that the board powers it is a host fact).

## 1. Runs

All on the engine plant with the session's own start (PATS route (c), as `tests/ruth.rs`). Nothing
writes the module's memory and no input is held. `hold` is the dyno. `KEYCYCLE` is the key turned
off and on with the battery connected: the emulator's own `harness::key_cycle` with the keep-alive
range 0x0800-0x0AFF, called from the probe because RUTH's ledger has no `profile.kam` yet (the
engine is stopped first). `fault cam-open on` is the cam sensor's connector pulled.

| Run | `PROBE_ROUTINES` | What it shows |
|---|---|---|
| 1 | `engine-temp 88;start;wait 90\|hold 2500;throttle 30;wait 30;hold off;throttle 0;wait 10` | Blank keep-alive memory: the clear path runs once (8:73E8, 8:7B9E, 8:7882 executed 1); P1000 (0x09EE) ends 0x2800, not stored; 0:4E4E and 0:49E0 run 1416 times in 94 s, 0:4E54, 0:4982, 0:31CD never; records P1518, P0443, P1309 pending (0x28C1), P0231 stored (0x80A0), P0500 pending after the hold; 0x086C = 5, 0x0872 = 0 |
| 2 | `engine-temp 88;wait 3;start;wait 8`, rows every 0.25 s | Key on, engine off: R70 = 0x14, R9B = 0x08 (lamp on) from 0.26 s to 3.5 s; 0x138C = 0 until 0x16CA passes 0x1000 (4.1 s), then 1; running: R70 = 0x08, R9B = 0x04; freeze frame taken at 4.5 s (0x0852 = 0x1309); monitor state 0x13B0 = 0x0D and R89 = 0x12 from 9.3 s |
| 3 | `engine-temp 88;start;wait 60;stop;wait 3\|KEYCYCLE\|start;wait 60;stop;wait 3\|KEYCYCLE\|wait 3;start;wait 60` | Cycle 1: three records pending, 0x0872 = 0. Cycle 2: P1518 and P0443 = 0x80F3, P1309 = 0x80B2, 0x0872 = 3, 0x1558 = 0x03, 0x08A7 = 0x86, 0x086A = 2; R58 bit 7 not set after the cycle; the lamp bit is set only before the start |
| 4 | `engine-temp 88;fault cam-open on;start;wait 60;hold 2500;throttle 30;wait 20;hold off;throttle 0;wait 5;stop;wait 3\|KEYCYCLE\|fault cam-open on;start;wait 60` | Cam sensor disconnected: **P0340** (0x0918) pending in cycle 1 (0x28C1), stored in cycle 2 (0x80F3); 0x0872 = 4, 0x1558 = 0x04, R9B bit 3 clear while running |
| 5 | `engine-temp 88;start;wait 90`, watching 0x1536-0x155D | The mode 0x01 data is kept current with the link down (section 4) |

Watched in every run (`PROBE_WATCH`): R62, R73, R70, R77, R78, R5A, R58, R60, R67, R89, R9B, RC7,
0x13B0, 0x13B1, 0x138C, 0x086C, 0x086D, 0x0872, 0x086A, 0x0852, 0x08A6-0x08A8, 0x1558, 0x09EE.

The codes of runs 1 and 3 come from inputs the plant does not model yet (`r2-io-monitors.md`
section 4.6 and "Plant inputs R4 must add"); they are used here as real faults of the store,
not as findings about the engine.

## 2. The link as the diagnostic code uses it

### 2.1 Gate, poll and interrupt (FACT)

- **R62 bit 5** is set only at 0:49D6, after the probe 0:496F read register 0x54 = 2 and read
  back 0x10 from register 0x50 (ATAFF-v5r section 1.6). Task 8:25BB calls 0:4E4E (receive) then
  0:49E0 (link housekeeping). 0:4E4F returns at once while the bit is clear; 0:49E1 calls the
  probe again on every pass while it is clear. Runs 1 to 4: 0:496F executes on every pass and
  0:4982 never.
- **Receive, 0:4E54-0:4EBA.** Word read of 0x0F02: the low byte is a status, the high byte
  (0x0F03) a data byte. Bit 5 clear ends the poll. A byte with bit 7 set and bit 6 clear starts a
  frame at 0x04DC; bytes with bits 7 and 6 clear follow; a byte with bit 6 set and bit 7 clear is
  the last one. The byte count goes to 0x138B. Each word read takes one byte.
- **The first byte is an index, not a header byte**: 0:4E8D-0:4EA8 multiplies it by 4 into the
  table 1:7F7E of `flags, address` pairs: index 0 -> 0:5037, 1 -> 0:4EBE, 2 -> 0:584F (flags 0x0002 =
  call). The table has three entries; the mode list follows at 1:7F8A.
- **Buffer**: 0x04DC = index, 0x04DD = the sender's address (stored to 0x1393 at 0:503B and used as
  the target of every physical answer), 0x04DE = mode, 0x04DF on = the mode's arguments.
  INFERENCE: the controller matches the frame's first two bytes (priority and type, target)
  against its address registers and hands over the match number in their place: the probe writes
  register 0x50 = 0x10 (the module's node address), 0x10 = 0x6A and 0x11 = 0x93 (two functional
  addresses), and the handlers behind indexes 0, 1, 2 are the physical modes, the OBD-II modes
  (0x6A is the OBD-II functional request address) and PATS. Group B's trace confirms or corrects it.
- **Transmit, 0:5A37 and 0:4D68.** 0:5A37 queues a message number (R46, even, 0x00-0x2A) as a
  word with bit 15 set in the ring 0x0400-0x0413 (head 0x1391, 0xFF = idle; tail 0x1392) and, when
  idle, starts it. 0:4D68 takes the descriptor from 1:7F52 + number, writes its first byte to
  0x0F00, then the header bytes and the data bytes to 0x0F01, and ends with register write 0xC0
  (word 0x0F00). RC7 bit 3 = transmission in progress.
- **Interrupt, priority 17, 0:31C7-0:32ED** (only with R62 bit 5): reads register 0x45, writes
  byte 0xFC to 0x0F00; bits 7 or 1 of 0x45 re-run the probe. Reads register 0x44, writes byte
  0xFA; bits 4 or 3 re-run the probe; otherwise the head entry is finished: with bit 7 its
  descriptor's callback is called (the PATS query's 0:35BE), without it register 0xC2 = 0x72 is
  written. The head moves on and the next pending entry is sent (0:3274-0:329E). So **each answer
  frame needs one priority-17 interrupt with register 0x44 bit 7 before the next can go**.

### 2.2 The message descriptors (FACT, 1:7EB6-1:7F51)

Format (0:4D9D-0:4E43): byte 0 goes to 0x0F00 (0x80 | (16 - frame bytes) in every descriptor);
byte 1 low nibble = header bytes in the descriptor, high nibble = offset of a callback entry;
then the header bytes; when the first header byte's low nibble is 4 the byte 0x1393 (the
requester) is sent after it; then a data count byte (high nibble = count, bit 0 = bytes, bit 7 =
indirect) and the RAM address of the data.

| No. | Descriptor | Frame as written to the controller | Use |
|---|---|---|---|
| 0x00 | `87 02 41 6B 71 F8 04` | 41 6B + 7 bytes at 0x04F8 | functional code list (modes 0x03, 0x07) |
| 0x02 | `8D 03 41 6B 44 00` | 41 6B 44 | mode 0x04 answer |
| 0x04, 0x06, 0x08 | `8B/8A/88 02 41 6B n1 E5 04` | 41 6B + 3, 4, 6 bytes at 0x04E5 | mode 0x01 answers |
| 0x0A | `87 03 41 6B 46 61 E5 04` | 41 6B 46 + 6 bytes at 0x04E5 | mode 0x06 answer |
| 0x0C | `87 01 C4 71 F8 04` | C4 tt + 7 bytes at 0x04F8 | physical code list (modes 0x13, 0x33) |
| 0x0E | `8D 02 C4 54 00` | C4 tt 54 | mode 0x14 answer |
| 0x10 | `87 02 C4 63 61 E5 04` | C4 tt 63 + 6 bytes | mode 0x23 answer |
| 0x12, 0x14, 0x20 | `8A/89/87 02 C4 62 n1 E5 04` | C4 tt 62 + 3, 4, 6 bytes | mode 0x22 answers |
| 0x16 | `88 02 C4 7F 51 EC 04` | C4 tt 7F + 5 bytes at 0x04EC | general response |
| 0x18, 0x2A | `87 02 C4 6A 61 F1 04`, `... E0 05` | C4 tt 6A + 6 bytes at 0x04F1 / 0x05E0 | mode 0x2A data packets |
| 0x1A, 0x1C, 0x1E | `8A/89/87 02 41 6B n1 E5 04` | 41 6B + 4, 5, 7 bytes | mode 0x02 answers |
| 0x22 | `8A 04 C4 67 01 00 01 7E 10` | C4 tt 67 01 00 + byte 0x107E | mode 0x27 seed |
| 0x24 | `8C 02 41 93 21 F5 08` | 41 93 + 2 bytes at 0x08F5 | PATS status (group B) |
| 0x26 | `8E 52 43 97 00 91 BE 35` | 43 97, callback 0:35BE | PATS query (group B) |
| 0x28 | `87 03 41 6B 48 61 4D 16` | 41 6B 48 + 6 bytes at 0x164D | mode 0x08 answer |

`tt` = byte 0x1393. No descriptor holds the module's own address 0x10 and no code appends a
checksum. INFERENCE (strong): the controller inserts the source byte after the two header bytes
and appends the checksum, so an OBD-II answer on the wire is `41 6B 10 41 pid data crc`, the
standard form. It rests on the mode byte following the header directly in every descriptor; a bus
capture or group B's register trace confirms it.

ATAFF-v5r calls the PATS query "0x28". By this table the query (`43 97`) is number 0x26 and 0x28
is the mode 0x08 answer; 0:5A16 queues 0x28. Flagged for group B to settle (who calls 0:5A15).

### 2.3 The general response (FACT, 0:58E7)

Five bytes are copied from a calibration row to 0x04EC; when RC7 bit 5 is set, the first
min(count - 2, 4) bytes are replaced by the request's mode and arguments (0x04DE on). Message 0x16
sends `C4 tt 7F` + the five bytes, so the answer is `7F mode a1 a2 a3 code`. Rows at
1:8013-1:8049, last byte = the code: 00 (done), 11 (mode not supported), 12 (sub-function or
format), 21, 22 (conditions not right), 31 (out of range), 33 (security: refused), 34 (security:
granted), 61, 62 (no codes to report), 64. Rows 1:804A-1:809E carry their own mode bytes for the
self-test answers (section 5). The meanings in brackets are INFERENCE from where each row is used.

## 3. Request dispatch

### 3.1 Functional OBD-II, index 1 (FACT, 0:4EBE-0:4FAA)

| Mode | Code | Behaviour |
|---|---|---|
| 0x00 | 0:4EC6 | ignored |
| 0x01 | 0:4ED0-0:4EED, 0:4FAB | PID looked up in 1:809F (22 rows of `pid, count, flags, address`); answer `41 pid data` |
| 0x02 | 0:4EE2 | PID looked up in 1:811D (11 rows); answer `42 pid 00 data` (frame 0) |
| 0x03 | 0:4EF1-0:4F02 | no answer when 0x0872 = 0; else RC7 bits 4 and 2, walk 0x0900-0x09EE, first byte 0x43 |
| 0x04 | 0:4F2E-0:4F3D | 0x13B1 = 1 (clear request), answer `44` |
| 0x06 | 0:4F42-0:4F6D, 0:59D1 | test id looked up in 1:868C+6..1:86EB (rows of 6: `tid, component, address, address`); answer `46 tid comp value limit`, one row per pass while the next row has the same id |
| 0x07 | 0:4F04-0:4F12 | R8C bit 2, walk 0x0900-0x09EE, first byte 0x47 |
| 0x08 | 0:4F75-0:4FA6 | six request bytes copied to 0x164D-0x1652; the answer 0x28 is queued elsewhere (not read) |
| other | 0:4F78 | ignored (no mode 0x05, no 0x09) |

A PID or test id that is not in its table gets no answer (0:4FD3, 0:4F6F), as OBD-II requires of
a functional request.

### 3.2 Physical, index 0 (FACT, 0:5037-0:5078 and the list 1:7F8A, 19 rows of `mode, address`)

The sender goes to 0x1393. Mode 0x7F is ignored. A mode not in the list gets `7F mode ... 11`.

| Mode | Handler | Behaviour |
|---|---|---|
| 0x03 | 0:5079 | as functional 0x03 but answered physically; `7F .. 62` when 0x0872 = 0 |
| 0x13 | 0:50A8 | all codes: `7F .. 62` when 0x086C = 0; else RC7 bit 7, walk 0x0900-0x0A7C, first byte 0x53 |
| 0x14 | 0:50D7 | exactly three bytes: 0x13B1 = 1, answer `54`; else `7F .. 12` |
| 0x22 | 0:50F9 | PID by number: high byte 0x01, 0x02, 0x11, 0x16 or 0xE1 picks a table (1:8154, 1:815C, 1:8164 with 49 rows, 1:8228 with 70 rows, 1:8340) of `low byte, address, flags` (0x80 = word, 0x40 = four bytes); answer `62 hi lo data`; unknown `7F .. 12` |
| 0x23 | 0:51AF | four bytes of memory at an address; the bank byte picks bank 0, 1, 8 or 9 ROM or RAM; answer `63 hi lo d0-d3` |
| 0x25 | 0:5237 | stops the data packets (RC7 bit 0), `7F 25 .. 00` |
| 0x27 | 0:5245 | security: 01 gives a seed (0x107E, from the timers), 02 takes the key; key = low word of abs(2 s² - 253 s) (0:5862); 0x107F = 2 when open |
| 0x2A, 0x2C | 0:52D9, 0:5372 | data packets: 0x2C defines up to 15 packets of five pointers at 0x0414 + 10 (n - 1); 0x2A switches them on (bit map 0x1382); sent from the tick (0:2788, message 0x18) and after each transmit (0:32A1, message 0x2A) |
| 0x30 | 0:5482 | output or parameter override by local id (20 rows at 1:7FC3 into 0x1080-0x1098); needs security open and a live tester |
| 0x31, 0x32, 0x33 | 0:5539, 0:5586, 0:55F6 | **start, stop and results of a self-test routine** (section 5) |
| 0x34, 0x36, 0x37 | 0:5655, 0:56B0, 0:56FF | download to RAM (state 0x138D, address 0x137C, count 0x137E) |
| 0x3F | 0:572B | tester present: R78 bit 0, timer 0x1750 = 0, `7F 3F .. 00` |
| 0xB0 | 0:5757 | R58 bit 2, timer 0x17AF = 0 (role not read) |
| 0xB1 | 0:575F | commands by word: 0x0025 = output-test state (section 5.4); 0x0047 = an override with security; 0x8002 / 0x8102 = run the downloaded routine (0x137A, with 0xAA written to 0x0F1F around the call, 0:5A7C, 0:4A6F); 0x8010 with the engine not turning = clear the keep-alive signature 0x0886 (the module then re-initialises its keep-alive memory, 8:265B) |

The tester session ends when timer 0x1750 (1/8 s) passes 1:3708 = 72, i.e. 9 s without mode
0x3F or a seed request: R78 bit 0, RC7 bit 0 and the download state are cleared (0:4A08-0:4A1F).

## 4. Data the OBD-II modes read

Mode 0x01 (1:809F): PIDs 00, 01, 03-09, 0C-15, 18, 19, 1C. Sources: 00 = words 0x1536, 0x1538;
01 = 0x1558-0x155B; 03 = bytes 0x155C and 0x0000; 04-09 = 0x1540, 0x1542, 0x1544, 0x1546, 0x1548,
0x154A; 0C = word 0x0176 (RPM x 4); 0D = 0x1554; 0E = 0x1556; 0F = 0x1557; 10 = word 0x153E; 11 =
0x154C; 12 = 0x03BC; 13 = 0x154D; 14 = 0x154E, 0x1544; 15 = 0x154F-0x1550; 18 = 0x1551, 0x1548; 19
= 0x1552-0x1553; 1C = calibration 1:6848 = **0x04**. Mode 0x02 (1:811D): 00 = 0x153A, 0x153C; 02
= word 0x0852; 03 = 0x155D; 04-09 = 0x1541, 0x1543, 0x1545, 0x1547, 0x1549, 0x154B; 0C = word
0x085E; 0D = 0x1555. (FACT, table bytes.)

Run 5, warm idle at 711 rpm, 88 °C (FACT): PID 00 = BF 9F B1 10 (PIDs 01, 03-09, 0C-11, 13, 14, 18,
1C; 12, 15 and 19 are in the table but not in the map); PID 01 = 00 06 00 00 (no lamp, no
codes; fuel-system and component monitors only, which is the monitor mask 1:6816 = 0x12 of
`r2-io-monitors.md` section 4.1); PID 05 = 0x81 (89 °C); PID 0C = 0x0B1C (711 rpm); PID 10 =
0x01A7 (4.23 g/s); PID 13 = 0x11; mode 0x02 PID 00 = 7F 98 00 00.

Mode 0x22 PIDs worth a ledger reading (FACT, 1:8164 and 1:8228): 0x1101-0x1107 and 0x110C = the
status bytes 0x163F-0x1643, 0x163B-0x163D that 0:4AC8-0:4D4A packs (the "still open" item of
`r2-io-monitors.md`: they are the switch and output read-backs for these PIDs); 0x1127 = 0x089B
(barometric); 0x1165 = RPM word 0x0176; 0x1172 = the supply byte 0x1239; 0x0200 / 0x0202 = the
counters 0x086C / 0x086D; 0x0100 / 0x0101 = 0x0869 / word 0x086A; 0xE100 = word 0x1384.

## 5. The self-test

### 5.1 Entry (FACT)

Mode 0x31 (0:5539-0:5585): the routine number 0x81 sets R77 bit 7, 0x82 bit 5, 0x84 bit 3 (and
clears 0x156B) and is kept in 0x138E. It is refused with `7F 31 nn .. 22` when the status byte
0x138C is 0 or 2, and with code 12 for any other number.

0x138C (0:4A28-0:4A4D, every pass): 0 until the 1/1024 s timer 0x16CA passes 0x1000 (4 s after
power-up; run 2: 4.1 s); 2 while R73 bit 7 (a test is running); 3 while R67 bit 5 (results
ready); else 1.

The diagnostic executive 8:7333 (8:739D-8:754E) acts on the request bits on its next pass:

| Request | Allowed when | Then | Answer |
|---|---|---|---|
| R77.7 (0x81, engine off) | R70 bit 4: the crank flag R5F bit 7 is set, i.e. the engine is not turning (9:6459-9:645C) | state 0x13B0 = 0x0B, R70 bit 7, 8:7BDE, R67 bit 5 cleared | `7F 31 81 00 00 00` (1:8068); refused `7F 31 81 00 00 22` (1:806D) |
| R77.5 (0x82, engine running) | R70 bit 3: neither the crank flag nor the underspeed flag R5F bit 2 (0:69BC-0:69C2) | 0x13B0 = 0x0A, R70 bit 6, 8:7BDE | `7F 31 82 00 00 00` (1:8072) / `... 22` (1:8077) |
| R77.3 (0x84, output test) | R70 bit 2: the crank flag set (0:6B75-0:6B78) | 0x13B0 = 0x0C, R70 bit 5, 8:7BDE | `7F 31 84 00 00 00` (1:807C) / `... 22` (1:8081) |

Run 2: R70 = 0x14 with the key on and the engine stopped, 0x08 running (FACT). While 0x13B0 is
0x0A, 0x0B or 0x0C, R73 bit 7 is set (8:754B) and the monitor scheduler is skipped. 8:76F3
clears R89 on each change, so the normal monitors stop for the test.

KOEO and KOER are INFERENCE as names for routines 0x81 and 0x82: one needs the engine stopped
and the other running, and the on-demand codes they set are Ford's (P1001 "KOER not able to
complete" at 0:6988). The numbers are Ford's published routine ids (general knowledge; no document
in the repository is cited for it).

### 5.2 Routine 0x81, engine off (FACT, 9:641A-9:64ED; state byte 0x1569)

0 -> 0x0A (R65 bit 1) -> 0x0B, written by the memory test 8:7C6D-8:7CB2: with interrupts off it
tests RAM 0x0400-0x0BFF and 0x1000-0x17FF (8:7DFA; a failure never returns: the loop 8:7CB7 holds
the lamp bit on), then the ROM checksum 8:7E41 (P0605, record 0x09F4) and the keep-alive error
flag R6F bit 0 (P0603, 0x09F6) -> 0x14 (R77 bit 1, R65 bits 2-7 = 0xA8, timer 0x176F = 0) -> 0x15
after 1:6825 = 36 (4.5 s) -> 0x32 (R65 bits 2-7 = 0x54) -> 0x33 after 1:6826 = 68 (8.5 s) -> 0x5F
(R65 bits 2-7 = 0xA8, R77 bit 1 cleared) -> 0 with **R5A bit 1** set. The executive then sets R67
bit 5 and returns 0x13B0 to 0 (8:74F2-8:7513). It ends early when the crank flag clears
(9:644E-9:6454). R77 bit 1 is the "outputs driven for the test" flag that some sixty circuit
tests ask (for example 8:42E7, 8:CEDE); which outputs each R65 bit switches was not read
(UNKNOWN, ROM-decidable). INFERENCE: the two R65 patterns are the outputs driven on, then off, so
that each driver's read-back is seen in both states.

### 5.3 Routine 0x82, engine running (FACT, 0:68E7-0:6B61; state byte 0x1568)

Checks made first, each setting an on-demand code and ending the test (0:6904-0:6942, 0:69AE-0:69BA):
P1705 (0x0A44) when R73 bit 4 with 1:36F4 below 3 (here 02); P1501 (0x0A6A) when the speed byte
0x1019 is above 1:6831 = 10; P1101 (0x09FE) when R68 bit 4; and the underspeed flag.

States: 0 -> 1 (R65 bit 0, R76 bits 0xB0, 0x1567 = 1:682B, 0x155E = 1:6830, 0x1562 = 0x1564 =
1:682E) -> 2 (R76 bit 0) -> 3 after 1:6827 = 200 (25 s) -> 4 when word 0x037E is above 1:682C =
0x1450, else P0505 (0x09F2) and 0x5A -> 0x0A -> 0x0B (written at 0:7990, the idle-speed part) -> 0x0C
(R76 bit 5) -> 0x14 after 1:6828 = 64 (8 s) (R76 bit 6) -> 0x15 (written at 0:5B10 and 0:603C, the
HO2S part) -> 0x1E, or 0x33 when one of P1131, P1132, P1151, P1152 has reported (0x09C4-0x09CC bit
7) -> 0x1F (written at 8:2B93, the secondary-air part) -> 0x32 -> 0x33 (written at 8:8304 and
8:8A82, the EVAP part) -> 0x3C -> 0x3D after 1:6829 = 80 (10 s) (R76 bit 2) -> 0x3E after 1:682A =
48 (6 s) -> 0x5A -> 0x5F -> 0 with **R5A bit 4** set. A 1 s timer 0x17AE reaching 1:6832 = 180 sets
P1001 (0x0A6E) and ends the test (0:697A-0:698D).

R76 bits 0 and 1 are the "test mode" bits `r2-io-monitors.md` section 4.1 found on the EGR and
misfire monitors: they are this routine's (FACT). What each sub-test checks is not read here
(UNKNOWN, ROM-decidable; each is behind its R76 bit).

### 5.4 Routine 0x84, output test (FACT, 0:6B62-0:6C23)

With R70 bit 5 and the crank flag: the tester sends mode 0xB1 command 0x0025 with a state byte
(0:57A1-0:57C1; needs 0x138E = 0x84 and 0x138C = 2). States 0-4 load R65 bits 2-7 from 1:836C =
00 A8 98 68 64 and are answered `7F B1 00 25 state 00`; a state above 4 is answered with code
12. It ends when the 1 s timer 0x1794 passes 1:683C = 600 (10 minutes) or on stop.

### 5.5 Stop and results (FACT)

- Mode 0x32 (0:5586): the number must equal 0x138E; `32 81 01` sets R77 bit 6, `32 82 01` bit 4,
  `32 84` bit 2 (a second byte of 0 is answered with code 21, another value with 12). Answers from the executive: `7F 32 81 00 00 64` (1:8090), `7F 32 82 00 00 64`
  (1:8095), `7F 32 84 00 00 61` (1:809A). Refused with code 22 when no test is selected, 61 when
  the results are ready, 64 when none is running.
- Mode 0x33 (0:55F6): needs the number = 0x138E and 0x138C = 3, else `7F 33 .. 22`. R67 bit 5 is
  cleared. With 0x086D = 0 the answer is `73 00 00 00 00 00` in message 0x0C (pass; the frame's
  seventh byte is whatever 0x04FE held); else RC7
  bit 6 and a walk of 0x0900-0x0A7C sending every record whose byte 1 bits 0-6 are 0, three
  codes per frame after the byte 0x73.

### 5.6 On-demand codes (FACT, 8:7A32-8:7A87, 8:7A94-8:7B0B, 8:7BDE)

While R73 bit 7 is set the fault helpers do not touch the stored bit. 8:7BDE (test start) zeroes
0x086D and moves every record whose byte 1 bits 0-6 are 0 to 1. A fault during the test zeroes
those bits and counts 0x086D; a pass during the test counts them up again and takes the code
back out of 0x086D. So "byte 1 bits 0-6 = 0" is the on-demand list and 0x086D its length.

## 6. The code store

### 6.1 Records and helpers (FACT)

190 words, 0x0900-0x0A7B; code = word at 1:79DA + (record - 0x0900) (0:5984-0:598D, 8:7A97,
0:853A). 1:79DA holds 190 words, from P0112 to P1260 (1:7B52) and U1451 (1:7B54).

| Bits | Meaning | Evidence |
|---|---|---|
| byte 0 bits 0-3 | two-trip state: 0 none, 1 failed in one key cycle (pending), 3 failed in a second (stored); 2, 4, 5 on the ageing paths | 0:8770-0:87D1 |
| byte 0 bit 4 | set with the confirm; it holds the age count at 0 (8:7B4C) | 0:87C0 |
| byte 0 bit 5 | **stored** | 8:7A62; cleared 8:7ADD |
| byte 0 bit 6 | failed in this key cycle | 0:87CB; cleared for all at boot 8:7BC2 (from 8:2204) |
| byte 0 bit 7 | the test reported a fault this pass | 0:8534, 8:7A83; cleared by a pass 8:7C08 |
| byte 1 bits 0-6 | 40 after a clear; 0 when stored; counts warm-ups up to 39, then the code is erased; 0 = on-demand mark in a test | 8:7B08, 8:7A7E, 8:7B17-8:7B9A |
| byte 1 bit 7 | set with the stored bit | 8:7A80 |

- **8:7A23** (inline record word): store at once. Records 0x0900-0x09EC count into 0x0872 (to
  0x7F), the others into 0x086C. Byte 1 = 0x80.
- **0:8525** (inline record word and a class byte 1-10): the two-trip path. The first fault moves
  state 0 to 1 and counts 0x086C; class 0x0A stores at once. A record in state 1 whose bit 6 is
  clear (a new key cycle) goes to state 3 with bits 4 and 5 through 8:7A32 and sets the class's
  bit in 0x08A7 or 0x08A8 (0:85D2-0:8666). Classes 8 and 9 (records 0x09CE-0x09EC: misfire and
  fuel system) have their own counters (0:888A, 0:88ED; not read).
- **8:7A88** (inline record word): clear a record: stored bit off, byte 1 = 40, counters down, and
  the freeze frame dropped when it belongs to this code (8:7AA3-8:7AA9).
- **8:7C08**: clears bit 7 only (the test passed this time).
- **Ageing, 8:7B17-8:7B9A**: once per key cycle (R77 bit 0), when ECT has risen 20 counts (40 °F)
  above the start value 0x02DF and is at least 80 counts (160 °F) (R8B bit 6): each of the 119
  records from 0x0900 and the 71 from 0x09EE counts byte 1 up; at 39 the record is cleared
  (8:7A97). This is the OBD-II warm-up cycle and its 40-cycle erase (INFERENCE for the name; the
  constants are FACT). Not reached in the runs (hot starts).
- **Counters**: 0x0872 = stored two-trip codes, the count in mode 0x01 PID 01 (0x1558 = 0x0872 &
  0x7F, 8:777F-8:7789); 0x086C = records with a state plus stored others (mode 0x13's "any
  codes"); 0x086D = on-demand codes; word 0x086A = key cycles with a start since the clear
  (8:734B-8:736D; run 3: 1, 2, 3); 0x0869 = cycles in which every enabled monitor finished
  (8:77D1-8:77EE).

Run 3 (FACT): cycle 1 P1518, P0443, P1309 = 0x28C1; cycle 2 P1518, P0443 = 0x80F3, P1309 =
0x80B2 (class 8 or 9 path), 0x0872 = 3, 0x08A7 = 0x86. Run 4: P0340 the same way with the cam
sensor disconnected. P0231 (0x0A06) is stored at once (0x80A0) and drops to 0x8020 when the engine
stops.

### 6.2 The report walk (FACT, 0:5925-0:59D0, called from 0:4D5A each pass)

Cursor 0x1376, end 0x1378, first byte 0x1390; buffer 0x04F8: the byte, then up to three code
words high byte first, zero filled; message 0x00 (functional) when RC7 bit 2, else 0x0C. One
frame per pass (about 66 ms) until the cursor reaches the end.

| Request | Flag | Range | A record is sent when |
|---|---|---|---|
| mode 0x03 | RC7 bit 4 | 0x0900-0x09EC | byte 0 bit 5 |
| mode 0x07 | R8C bit 2 | 0x0900-0x09EC | bit 5 clear and the state not 0 |
| mode 0x13 | RC7 bit 7 | 0x0900-0x0A7A | bit 5; or, up to 0x09EC, the state not 0 |
| mode 0x33 | RC7 bit 6 | 0x0900-0x0A7A | byte 1 bits 0-6 = 0 |

### 6.3 Freeze frame (FACT, 0:855B-0:85CE, 8:7C1B)

Taken when 0x0852 is 0 (or, once, for class 8 or 9 over another class: 0x08AB bit 6), outside a
self-test: 0x0852 = the code, 0x085E = RPM x 4, 0x085C = word 0x10F8, 0x0860 = word 0x14CC (the
ECT converter value / 8), 0x0862 = the speed byte 0x1019, 0x08AB bits 0-4 = R5B bits 0-4 (the
fuel-loop state), 0x0858 / 0x085A = words 0x120C / 0x120E, 0x0854 / 0x0856 = words 0x0890 / 0x0892
(PIDs 0x1158, 0x1159, 0x1156, 0x1157: the short and long trims, INFERENCE for the names). 8:7C1B
empties it. Run 2: taken at 4.5 s for P1309, 0x085E = 0x0A63 (665 rpm). Mode 0x02 answers from the
copies 0x1541-0x1555, whose builder was not read.

### 6.4 Clearing (FACT, 8:739D-8:7410)

A request (0x13B1 = 1, from mode 0x04 or 0x14) or a lost keep-alive signature (R58 bit 7) runs,
once: 0x13B0 = 0; 8:76F3; 0:8747 (monitor results, 0x08A6 bit 7); 8:7C1B (freeze frame); 8:7882
(0x08A6 |= 0x6D, the counters 0x0864-0x0869, P1000 set); 8:7B9E (0x0872, 0x086C, 0x086D = 0, every
record's bits 5 and 7 off and byte 1 = 40); 0x08AA bit 6 off; word 0x086A = 0; 0:6EF8; R67 bit 5
off. 0x13B1 is zeroed on the following pass (R73 bit 6 handshake). R60 bit 1 is set during the
clear, with the signature lost, and in KOER states 01 / 0x5F and KOEO states 0x0A / 0x5F: it
blocks tests that ask it (for example 8:7904).

P1000 (0x09EE): set by the clear, then cleared as soon as 0x08A6 & 0x6D is 0 (8:786E-8:787F). On
RUTH 8:78B1 drops every one of those bits at once because the monitor mask 1:6816 = 0x12 has
none of them, so **P1000 never stays** (run 1: 0x09EE = 0x2800, 0x08A6 = 0).

### 6.5 The malfunction lamp (FACT)

8:7755-8:77BC builds the request R28 bit 7 by 1:6814: 00 = never; 02 = when 0x086C is not 0
(unless P1000 is the only one); other = from 0x08A6 bit 7. **1:6814 = 00.** It is ORed into
0x1558 bit 7 (the lamp bit of PID 01) and drives R9B bit 3 (8:77B2-8:77B9). Independently, R9B bit
3 is set while the crank flag is set, 1:6812 is not 0 (it is 01) and R5C bit 4 is clear
(8:77A5-8:77B5): the bulb check. The flash path (8:778D-8:77A2, 8:77BD) needs 1:6815 bit 7 (it is
00). Runs 2 to 4 agree: 0x08 before the start, 0x04 running, 0x1558 bit 7 never set.

R9B bit 3 is channel 0 bit 3 of the 0x0C82 device (`r2-io-monitors.md` section 3.1); that the
pin is the lamp is INFERENCE from this code. What sets R5C bit 4 (it ends the bulb check 0.5 s
after cranking begins in run 2) was not read (UNKNOWN, ROM-decidable).

### 6.6 Keep-alive memory

The records, counters, freeze frame and monitor bytes lie in 0x0852-0x0A7B, inside 0x0800-0x0AFF
(ATAFF-v5r section 2.1: INFERENCE from the boot clears and the three signatures 0x0886, 0x08C7,
0x0A7C). Run 1: blank memory sets R58 bit 7 and the signatures are written (0xAA, 0xC6, 0x75). Run
3: with 0x0800-0x0AFF kept the flag stays clear and the records carry over. The data packet
table at 0x0414, the queue at 0x0400 and the "similar conditions" store at 0x0BAC (8:7987) are
outside it.

## 7. Proposed `[self_test]` and ledger changes

For the lead to merge; nothing here is in the ledger. `self_test.sto` and `sti` do not apply
(no such pins: section 5.1), so the `self_test` capability, which needs both, is **not**
proposed; the stored codes are the `obd` capability, as CDAN4-1ade4466.

```toml
[profile]
capabilities = ["definition", "bench", "engine", "pats", "obd", "key_cycle"]
kam          = { v = ["0x0800..0x0AFF"], label = "INFERENCE", src = "research/02-processors/8065/v2-groundwork/ATAFF-v5r.md section 2.1: the boot clears skip it and the signatures 0x0886, 0x08C7, 0x0A7C guard it; research/05-hardware-io/ataff-definition/r3-obd-selftest.md run 3: kept over a key cycle, R58 bit 7 stays clear and the code records carry over. That the board powers exactly this range is a host fact" }

[scalar.code_table]
name   = "Trouble code table"
addr   = "1:0x79DA"
width  = "word"
signed = false
count  = 190
scale  = 1
unit   = ""
label  = "FACT"
src    = "research/05-hardware-io/ataff-definition/r3-obd-selftest.md section 6.1: code = word at 1:79DA + (record - 0x0900) (0:5984-0:598D, 8:7A97, 0:853A); 190 words to U1451 at 1:7B54, one per record of 0x0900-0x0A7B"

[ram.stored_codes]
name   = "Trouble code records"
addr   = "0x0900"
width  = "word"
signed = false
count  = 190
scale  = 1
unit   = ""
label  = "FACT"
src    = "research/05-hardware-io/ataff-definition/r3-obd-selftest.md section 6.1: records 0x0900-0x0A7B, set through 8:7A23 and 0:8525, cleared through 8:7A88 and 8:7B9E; runs 3 and 4"

[self_test]
code_table          = "scalar.code_table"
stored_codes        = "ram.stored_codes"
stored_layout       = { v = "records", label = "FACT", src = "r3-obd-selftest.md section 6.1: one 2-byte record per table word, in table order" }
stored_record_bytes = { v = 2, label = "FACT", src = "r3-obd-selftest.md section 6.1" }
stored_mask         = { v = 32, label = "FACT", src = "r3-obd-selftest.md section 6.1: byte 0 bit 5 is the stored bit (set 8:7A62, cleared 8:7ADD); the walk for modes 0x03 and 0x13 tests it (0:5970). Runs 3 and 4: 0x28C1 pending, 0x80F3 stored" }
code_format         = { v = "obd2", label = "FACT", src = "r3-obd-selftest.md section 6.1: the table words are sent as OBD-II codes (0x0340 = P0340, 0xD451 = U1451)" }
# mil: not proposed. The lamp is R9B bit 3 = dev:0x0C82.0.3 (INFERENCE, section 6.5) and
# self_test.mil takes an lso pin only; it needs a generic extension to a dev pin. On this
# calibration the lamp is a bulb check only (1:6814 = 00).

[signals]
mil = { pin = "dev:0x0C82.0.3", display = "MIL", label = "INFERENCE", src = "r3-obd-selftest.md section 6.5: R9B bit 3 from the lamp request R28 bit 7 and the bulb check (8:7755-8:77B9); channel 0 of the 0x0C82 device under r2-io-monitors.md's device_select; that the pin is the lamp is INFERENCE. Needs [machine] device_select first" }

[ram.dtc_count]
name  = "Stored emission codes"
addr  = "0x0872"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 6.1: counted at 8:7A45-8:7A50 for records 0x0900-0x09EC, bits 0-6 of mode 0x01 PID 01 (8:777F-8:7789); run 3: 0, then 3"

[ram.dtc_any_count]
name  = "Codes with a state"
addr  = "0x086C"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 6.1: 0:878C, 8:7A56; mode 0x13 answers 'none' when it is 0 (0:50A8)"

[ram.on_demand_count]
name  = "On-demand self-test codes"
addr  = "0x086D"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 5.6: 8:7A6D, zeroed at test start 8:7BDE; mode 0x33 answers pass when it is 0 (0:5613)"

[ram.freeze_frame_code]
name  = "Freeze frame code"
addr  = "0x0852"
width = "word"
label = "FACT"
src   = "r3-obd-selftest.md section 6.3: written 0:857E, mode 0x02 PID 02 (1:8122); run 2: 0x1309"

[ram.diag_state]
name  = "Diagnostic executive state"
addr  = "0x13B0"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 5.1: 0x0A engine-running test, 0x0B engine-off test, 0x0C output test (8:7434-8:754E); 0x0D in normal running (runs 1-4); 1-8 the monitor grants (r2-io-monitors.md section 4.1)"

[ram.self_test_status]
name  = "Self-test status for the link"
addr  = "0x138C"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 5.1: 0 for 4 s after power-up, 1 idle, 2 running, 3 results ready (0:4A28-0:4A4D); run 2"

[ram.koeo_step]
name  = "Engine-off self-test step"
addr  = "0x1569"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 5.2 (9:641A-9:64ED)"

[ram.koer_step]
name  = "Engine-running self-test step"
addr  = "0x1568"
width = "byte"
label = "FACT"
src   = "r3-obd-selftest.md section 5.3 (0:68E7-0:6B61)"

[ram.link_up]
name  = "Bus controller answered the probe"
addr  = "0x0062"
bit   = 5
label = "FACT"
src   = "r3-obd-selftest.md section 2.1: set only at 0:49D6; gates the receive poll 0:4E4F and the interrupt 0:31C8"

[scalar.mil_mode]
name   = "Malfunction lamp rule"
addr   = "1:0x6814"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-obd-selftest.md section 6.5: 00 = no lamp from codes (8:7757-8:775D), 02 = lamp while 0x086C is not 0, other = from 0x08A6 bit 7; RUTH 00"

[scalar.obd_type]
name   = "OBD requirement byte (mode 0x01 PID 1C)"
addr   = "1:0x6848"
width  = "byte"
signed = false
scale  = 1
unit   = ""
label  = "FACT"
src    = "r3-obd-selftest.md section 4: row 1:8108; RUTH 04"
```

Not a ledger key today, and needed for a session to drive the link generically (to design with
group B's model, not strategy-specific): the node address 0x10, the functional addresses 0x6A and
0x93 (all three are written by the ROM into the controller, so the model can take them from the
registers), and the tester's address (0xF5 by Ford convention, INFERENCE; the ROM answers whoever
asked).

## 8. Runs to repeat once the bus-controller model exists

1. Link up: R62 bit 5 sets on the first pass of task 8:25BB; 0:4982 executes.
2. Functional `61 6A F1 01 00`: answer `41 6B 10 41 00 BF 9F B1 10`; PID 0C against the plant's rpm;
   PID 1C = 04; an unsupported PID gets no answer.
3. With the run 3 state: mode 0x07 in cycle 1 lists P1518, P0443, P1309; mode 0x03 in cycle 1
   gets no answer and in cycle 2 lists three codes in one frame; PID 01 = 03 06 00 00.
4. Mode 0x02 PID 02 = 13 09 after run 2's freeze frame.
5. Mode 0x04: the records return to 0x2800 / 0x0000 on the next pass, 0x0872 = 0, 0x0852 = 0;
   the faults that are still present come back as pending.
6. Physical `C4 10 F5 13`: all codes including P0231; `C4 10 F5 14` clears.
7. Engine off, later than 4 s after key-on: `31 81` -> `7F 31 81 00 00 00`, 0x13B0 = 0x0B, 0x1569
   steps to 0x5F in about 13 s plus the memory test, then 0x138C = 3; `33 81` lists the on-demand
   codes (or `73 00 ...`). The same request while running is refused with 22.
8. Engine running, warm: `31 82`, the 0x1568 sequence of section 5.3 and its codes; with the car
   on rollers above 10 on byte 0x1019, P1501.
9. `31 84` and `B1 00 25 01..04`: R65 bits and the driver bytes R9B-R9F.
10. No tester-present for 9 s: R78 bit 0 clears.
11. Cam sensor disconnected (run 4) read back through modes 0x07 and 0x03.

## 9. Requirements on the bus-controller model

Each row is what RUTH's diagnostic code does to the controller (FACT for the code) and what the
model must therefore do; the device semantics are INFERENCE until group B's trace.

| # | The code does | The model must |
|---|---|---|
| 1 | Probe 0:496F: word 0x80C2, read register 0x54 = 2, write 0x50 = 0x10 and read it back, then registers 0x10 = 0x6A, 0x11 = 0x93, 0x51 = 0x12, 0x52 = 0x12, 0x47 = 0xFF, 0x41 = 0xF9, 0x42 = 0x72 | Register read = byte write of the number to 0x0F00, then a byte read of 0x0F01; register write = 0x80 \| number to 0x0F00 with the value in 0x0F01; 0x54 reads 2 after the 0x42 = 0x80 write; registers read back |
| 2 | Uses 0x50 as its node address and 0x10, 0x11 as two functional addresses | Accept a frame whose target is the node address (physical type) or one of the functional addresses; ignore the rest |
| 3 | Polls word 0x0F02 at about 15 Hz; needs status bit 5 = a byte is waiting, bit 7 = first byte of a frame, bit 6 = last byte; the data byte in 0x0F03; one byte per read | A receive queue read through 0x0F02 / 0x0F03 holding whole frames until read (a request waits up to 66 ms) |
| 4 | Treats the first byte as 0, 1 or 2 and the second as the sender; never sees the priority byte, the target or a checksum | Deliver `match index, source, data...`: index 0 = node address, 1 = register 0x10, 2 = register 0x11; check and strip the checksum |
| 5 | Writes 0x80 \| (16 - n) to 0x0F00, then n bytes to 0x0F01 (two header bytes, data), then register 0x40 | A 16-byte transmit buffer filled upward to its end through 0x0F01 with auto-increment; register 0x40 starts the frame from the given offset; insert the source (register 0x50) after the two header bytes and append the checksum |
| 6 | Waits for priority 17; reads 0x45 then 0x44; writes bytes 0xFC and 0xFA to 0x0F00; bit 7 of 0x44 = sent, bits 3 and 4 = error (re-probe), 0x45 bits 7 and 1 = error (re-probe) | Raise the external interrupt once per completed frame with 0x44 bit 7; clear 0x45 on 0xFC and 0x44 on 0xFA; keep both 0 otherwise, or the code re-probes |
| 7 | Sends the next queued frame from inside the interrupt; a code list sends one frame per 66 ms pass | Complete a frame in well under 66 ms of machine time (a 9-byte frame at 41.6 kbit/s is about 2.5 ms on the wire, general knowledge) and before the next register 0x40 write |
| 8 | Header `43 97` with no data, then reads register 0x00 in the callback | For a type-3 header take the responder's in-frame byte into the buffer's first register (the PATS module; group B) |
| 9 | Writes register 0x3F = 0 while the keep-alive flag R58 bit 7 is set (0:4AC2), 0x42 = 0x72 / 0x52 / 0x32 before a type-3 frame (0:4D7C-0:4D9A), 0x42 = 0x72 after a frame that did not complete (0:323F) | Accept them; meaning UNKNOWN (group B) |
| 10 | Writes 0xAA and 0x00 to 0x0F1F around a downloaded routine (0:4A6F, 0:5A84) | Accept the write; meaning UNKNOWN |
| 11 | Nothing in the diagnostic path reads the wire's level or timing | A frame-level model is enough for OBD and the self-test; a tester is another node that queues request frames (target 0x10 or 0x6A, source 0xF5) and collects the answers |

## Still open

ROM-decidable, not read in this pass:

- Which outputs the R65 bits switch in the engine-off and output tests, and what each
  engine-running sub-test checks (sections 5.2-5.4); the memory test 8:7C6D-8:7EFD in detail.
- The class 8 and 9 counters (0:888A, 0:88ED), the "similar conditions" store 0x0BAC, and the
  monitor-completion bytes 0x0864-0x0868 (8:77F2-8:786C).
- The builder of the mode 0x01 and 0x02 bytes 0x1536-0x155D and of the mode 0x06 results
  (0x0D7A-0x0DCC, 1:868C); who queues the mode 0x08 answer (message 0x28, 0:5A15) and what the
  six bytes 0x164D-0x1652 command.
- R5C bit 4 (the end of the bulb check); mode 0xB0's flag R58 bit 2; the overrides 0x1080-0x1098
  of mode 0x30 and where they are applied; the download path's use.
- General-response codes 21, 61, 62, 64 by name (used as described; the names are INFERENCE).
- The PATS query's message number (0x26 by the descriptor table, 0x28 in ATAFF-v5r).

Needs the bus-controller model (UNKNOWN until it runs): everything in section 8; the source-byte
and checksum insertion (section 2.2); the receive status bits and the match index (section 2.1);
registers 0x3F, 0x41, 0x42, 0x47, 0x51, 0x52 and 0x0F1F.

Hardware, UNKNOWN: the diagnostic connector's wiring to the bus, the tester's address, that the
lamp is on driver channel 0 bit 3, and which supply keeps 0x0800-0x0AFF.

Plant and profile points for R4: `profile.kam` and `key_cycle` (section 7) make the two-trip
behaviour testable from a routine; the plant inputs of `r2-io-monitors.md` remove P0231, P1518,
P0443, P1309 and P0500, after which a clean run should hold no record and a named fault (the cam
sensor, run 4) exactly one.
