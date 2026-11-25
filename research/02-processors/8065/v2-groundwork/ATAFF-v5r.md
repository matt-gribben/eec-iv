# ATAFF (RUTH): the V2-R oracle trace and the V5-R engine-side facts

Image `research/09-calibrations/ATAFF/roms/RUTH.bin` (8065, 256 KB as padded, bank map [0, 1, 8, 9], code in
banks 0, 8 and 9, calibration in bank 1, VID at 9:FF06). Claim table: `ATAFF.tsv` (same folder, the five GW
columns; ids `ATAFF-v2-nn` and `ATAFF-v5-nn`). Oracle rows: `oracle.tsv` (family ATAFF, merged with the other passes' rows; README §f.2). Traced 2026-11-25, static only: linear listings from the
prebuilt `eec-dis` (sohc-roms release build, run read-only), byte reads, and `python3 -I` scripts in `tools/` (under `emulator/docs/plans/evidence/eec-v/research/v5r/`).
Nothing was run and no emulator was built. Sweep claims ("no other writer", "only reader", "no caller") were
checked against the recursive walk of the sibling V2-R run (`tools/v2r-fam-b/out/RUTH.walked.txt` in this folder, 36,531
instructions, 3 stops); where only a call scan was used, the text says so.

Labels: **FACT** (bank:addr with bytes or a listing line), **INFERENCE** (reason given), **UNKNOWN** (only
for host or hardware facts the code cannot show). `verified` in the TSV: `confirmed` where this pass re-derived
an `ataff-def` claim from the bytes, `corrected` where it re-derived one and found it different, `follow-up`
for a new row of this pass (GW's meaning: written by the tracer, no independent check yet).

**Address arithmetic.** Short-index displacements are signed (GW Method): `[Rd2+94]` with Rd2 = 0x0280 is
0x0214, `[Re2+9E]` with Re2 = 0x1280 is 0x121E, `[Rea+3E]` with Rea = 0x1680 is 0x16BE. The RAM base
registers are loaded at 8:23E6-241A (FACT): Rd2 0x0280, Rd4 0x0380, Rd6 0x0680, Rd8 0x0880, Rda 0x0980,
Rdc 0x0A80, Rde 0x1080, Re0 0x1180, Re2 0x1280, Re4 0x1380, Re6 0x1480, Re8 0x1580, Rea 0x1680, Rec 0x1780.
Calibration bases (8:F062 from 8:2062, `rombank 8` data reads, FACT, as `ataff-def`): Rf0 0x2060, Rf2 0x2348,
Rf4 0x25C8, Rf6 0x36DE, Rf8 0x3EE4, Rfa 0x4824, Rfc 0x4F56, Rfe 0x63F4, all read in data bank 1 (8:213B
`ldb R11,11`). Word operations on an odd register address RAM 0x100 + (n - 1) (R77 = 0x0176, Ra7 = 0x01A6).

**Inline arguments.** The linear sweep desynchronises after calls that take inline bytes: the lookups 8:26xx
and 8:27xx (4 bytes), 0:43CB (7 bytes, `ataff-def`), the fault-code helpers 0:8525, 8:7C08 and 8:7A23 (the
first inline word is the code word; 8:7C08 and 8:7A23 resume 4 bytes later at 8:70AF and 0:48B3, FACT from
a clean resume; 0:8525 takes 3 inline bytes, record word plus one byte: 8:70E4 `10 00 EF 3C 14 3A 09 01`
resumes at 8:70EC, FACT). Sites read below were checked for a clean resume; three
apparent writers of R94 (8:3939, 0:AA56, 0:AA91) are inline bytes of 8:7C08 and 8:271D, not code.

---

## 1. V2-R: interrupts, HSO, timers, watchdog (GW §a-§f form)

### 1.1 Live vectors

All 40 vector words of all four banks resolve to the same handlers (FACT, `tools/vectors.py`; stubs listed at
8:2072-2135, 0:2060-2109, 1:86EC-875E, 9:2060-2123). Bank 0 holds `jump`/`sjmp` to the handler; banks 1, 8
and 9 hold `rombank 0; jump`; every other vector goes to the default stub 1:8763 `pushp; popp; retei`.

| Prio | Source | Handler | Note |
|---|---|---|---|
| 0-7 | HSO 0x00-0x07 | 0:3FDC, 0:3FE1, 0:3FE7, 0:3FED, 0:3FF3, 0:3FF9, 0:3FFF, 0:4005 | each loads Rb2 = channel and calls 0:3E4F (injector close / re-arm) |
| 9 | HSO 0x09 | 0:2D5E | live vector; never raised in RUTH (1:3F04 = 00 turns the HSO9 routine off, §1.3) |
| 17 | INT pin | 0:31C7 | gated: `jb B5,R62` at 0:31C8, else exit at 0:32EC; mask bit set only after the companion probe |
| 18 | HSI0 pin | 0:2114 | `jnb B2,Ra` returns at once when IOS b2 is clear; else pushes 0:27B3 and drains the FIFO |
| 30 | HSO 0x16 | 0:21C0 | the tick |
| 39 | HSO 0x1F | 0:3FD7 | `scall 3F57`: the long-injector re-check (CDAN4 shape) |
| 8, 10-16, 19-29, 31-38 | | 1:8763 (d) | default stub |

RUTH has the RZASA layout (bank-0 handlers, a bank-1 default stub) with the CDAN4 set of live sources:
0-7, 9, 17, 18, 30, 39 vectored; 31-38 are default stubs, so there is no RZASA one-NOP dispatcher window.

### 1.2 Mask writes and cadence

| | RUTH |
|---|---|
| 0x08 I/O mask | **0x04** at 8:247F (`stb Ra9,R8`; Ra9 = 4, or 6 when R62 bit 5), and **0x06** at 0:49DB after the probe |
| 0x12 HSO mask #1 | **0x023F** at 8:2482 (p0-5 and p9), FACT |
| 0x16 HSO mask #2 | **0x8040** at 8:2486 (p30, p39), FACT |
| Pending clears | 8:23B0 `clrb R9`, 8:23B2 `clrw R10`, 8:23B4 `clrw R14` (boot only) |
| HSI mask 0x0C, mode 0x1A | 0x0C = **0xC1** at 8:246E (0xC1, ORed with 0x40 when 1:4D32 != 0 and 0x02 when 1:3F04 != 0; both are 00); 0x1A = 0 at 8:2471 |
| Routine and cadence | 8:23E4-24B2: boot (8:21E3 `scall 23E4`) and task 6 (8:33F8 `call 23E4`, task table 1:84B2 entry 6) every cycle of the 102-entry table; it also clears R1B (8:23E4) and reloads the base registers and Ree |
| First EI of the boot routine | 8:23E2 (`ei; ret` at the end of 8:213A-23E3, after the tick is armed). EIs inside callees of the boot were not walked (INFERENCE that none leaves I set earlier) |
| p17 gate | R62 bit 5, set only at 0:49D6 after the probe 0:496F: write 0x0F00 = 0x80C2, read reg 0x54 = 2, write reg 0x50 = 0x10, read it back 0x10, six more register writes; then `ldb R8,6` under DI at 0:49DB. Task 0:49E0 calls the probe while R62 bit 5 is clear |
| Other writers of 0x08/0x09/0x12/0x16 | none in code: 8:8052, 9:2195 and 9:2237 (`clrw R8`) are inline bytes of the lookup 8:271D, 8:500A/8:523B (`clrw R14`) likewise, 8:E04D is the DUCE period table 8:E048 |

No code writes a pending register except the boot clears (FACT for the listed sites; the 0x0F00 message
paths were not checked for host-driven writes, as CDAN4-h5-10 found in CDAN4).

### 1.3 HSO command usage

| Use | RUTH |
|---|---|
| Boot reservation | 8:21B3-21D5: slots 0x17, 0x15, 0x13, 0x11, then 0x0E down to 0x00 even (12 slots), command = slot number, at timer + 3, 0x1B bit 7 set, no T. So 0x11, 0x13, 0x15, 0x17 go out once at boot, as CDAN4 |
| Tick | boot 8:23BF-23CF: auto-load 0x96 at timer + 3; re-arm 0:22B4-22BD: 0x96 at [0x0214] + [Ree+20], where 0x0214 = timer at entry (0:21C1). [Ree+20] = 1:859E = 0x00BB = 187 ticks (Ree = 1:857E because 1:25CC = 02, 8:241E-2451) |
| Injectors | HSO0-5: start `0x20 + n` auto-load at 0:3D0B; close n in slot 2n at 0:3D33-3D3D; the PIP-timed start is 0xA0 + n (Rb7, set with interrupt) on both paths of 0:3E16-3E46: slot-locked (R1F = 2n + 0x40, bit 7) when the pulse width is 0x96 or more and HSO status R18 bit n is clear, otherwise unlocked (R1F = 0; width below 0x96 also sets R5D bit 6); PATS or fuel cut sends close n at timer + 4 instead (0:3B0D-3B14) |
| HSO8 (spark) | set 0x28 in slot 0x11 and clear 0x08 in slot 0x13 (0:3118-31C6), never T |
| HSO9 | 0x29 / 0x09, T form 0x89 (0:2CC7, 0:2D31, 0:2D57) only in the routine 0:2C73, which runs only when 1:3F04 != 0 (it is 00), so p9 is never raised (FACT path and byte) |
| HSO6 | 0x26 at timer + 3 then 0x06 at timer + [Ree+4] >> 3 = 0x05DC >> 3 = 187 ticks, every 10th tick while byte 0x03CB bit 0 is set (0:226C-22B1) |
| p39 | 0x9F at timer + 0x2710 (0:3F2C-3F34), only when an injector close is 65,536 or more ticks ahead and R5D bit 5 is clear |
| Timer select (b6), 0x10 timed A/D, 0x12-0x15 counters | never (no such command byte in the HSO writes listed in `ATAFF.tsv` ATAFF-v2-23) |

### 1.4 Timers, HSI and A/D

- **Master timer.** 24-bit `ldb R13; ldw R6; cmpb R13; jne` retry idiom (0:211B-2124, 0:21EE-21F7); never
  written (FACT, no write to 0x06/0x13 in the sweep).
- **Crystal.** 1:25CC = 02 selects the clock table 1:857E (tick 187, 125 ms = 23,437 ticks) of 1:857E / 85DA /
  8636 (187 / 218 / 250 ticks, 18 : 21 : 24). 18 MHz is INFERENCE (strong), as `ataff-def` read it (confirmed).
- **HSI.** Mask 0xC1: HSI0 to 0:28D5 (PIP: period into R67/Rce, edge time into 0x160C/0x160E, counter Rcc wraps at
  1:4834 = 6 in 0:2840-2878), HSI7 to 0:2879 (period into 0x162E, edge count 0x1620), HSI6 to the CID path
  0:218C-21B7 and 0:27E5. Dispatch from the FIFO entry at 0:2118-21B7 (changed bits ANDed with 0x0C). FIFO
  serviced from p18 and from the tick (0:22CA `jnb B2,Ra` / `scall 211B`). Boot flush 8:23B6-23BD reads only
  0x0D while IOS b2 (H8).
- **Internal A/D (task 4, 8:25D1).** For each entry of 1:7B82 (channel byte, RAM word): `ad3b R4,R0,[R34]` starts
  the conversion, `jnb B3,Ra` waits for IOS b3 with interrupts enabled, then the loop repeats until the low
  nibble of 0x04 equals the channel (8:25E0-25E7), and stores (0x04 & 0xF0) | (0x05 << 8). Map (FACT, 1:7B82):
  ch0 0x0364, ch1 0x0366, ch2 0x0368, ch3 0x0380/0x0382/0x0384/0x0386 (four times per scan), ch4 0x01B8, ch5
  0x036A, ch6 0x02DC, ch7 0x036C, ch8 0x036E, ch9 0x0370, ch11 0x01C2, ch12 0x0374, ch13 0x1130, ch14 0x1132,
  ch15 0x0372; ch10 is not scanned. **ECT is ch8** (0x036E read at 8:37BB into the 1:20C6 curve, the P0117/P0118
  path) and **ACT is ch9** (0x0370 at 8:35E9, the P0112/P0113 path) (FACT).
- **External converter on the expander.** The second half of task 4 (8:25FD-264B) writes LSO A = code | 0x40
  (1:7B63 = 0x40), waits while (LSI A & 0xE0) = 0x40, reads LSI C and LSI B, and accepts only LSI A = code |
  0xC0 (1:7B69 = 0xC0), else retries the same code. Codes and words (FACT, 1:7BB9): 02 to 0x01A0, 03 to 0x01A8,
  04 to 0x01A4, 05 to 0x01AC, 08 to 0x0378, 09 to 0x037A, 0A to 0x037C, 0F to 0x143E, 11 to 0x1440 (word =
  LSI B | LSI C << 8). **MAF** is read the same way: the PIP path writes LSO A = 1:7B6F = 0xE1 at 0:2991, and
  0:32EE-331C reads LSI C:B into 0x0376 after checking LSI A against 1:7B71; 0x0376 is walked through the MAF
  curve at 0:3320-3369 into 0x1312, and range-checked at 0:3371 (R68 bit 4). The only other writer of 0x0376
  is 8:32D4. The tick's fast scan (0:2EC1) takes this branch too, because 1:277E = 00 (0:2ECB), alternating codes
  02/03 (1:7C88) into the histories 0x10A8/0x10C8. So the MAF and every word of this list reach the strategy
  only through the expander frame (LSI B and C), never through SFR 0x04 (FACT for these writers).
- **Timed A/D, alternate timer.** Never used (no 0x07/0x0F access, no 0x10 or 0x11 command except the 0x11
  reservation at boot).

### 1.5 Watchdog service

| Site | What | Label |
|---|---|---|
| 0:21C5-21DE | tick kick `incb R5`, gated by `djnz Rd0`; Rd0 = 0xFF reloaded per task by the dispatcher (8:24EB) and per word by the checksum loop (8:7E47). The 255th tick inside one task stops the kicks: Rd0 is set back to 1, byte 0x08A9 bit 7 is set and the task index Rcf is stored in 0x0887 (0:21C8-21D8) | FACT |
| 0:27D4 | `incb R5` in 0:27D0 (boot call 8:21FA) | FACT |
| 0:3B71 | `incb R5` in the injector loop (0:3B5A), followed by the HLOS key 0xED to 0x0F62 | FACT |
| 8:21F5, 8:24D8 | boot; the RAM-clear loop 8:24D5 | FACT |
| 8:25ED | `ldb R39,R5` in task 4 (A/D high byte, also a kick) | FACT |
| 8:7E08 | the RAM test 8:7DFA (0xAAAA / 0x5555) | FACT |
| 0:2EE9 | `ldb R4f,R5` on the internal fast-scan branch, not taken in RUTH (1:277E = 00) | FACT |
| 8:CD98 | `stb R5,[R36+DB]` (a byte read of 0x05); context not traced | FACT (site) |

No reset-cause read of 0x1B bit 6 was found. The main loop stops the module on purpose when Rcf reaches 0xCC
(8:24E6-2516: `di; sjmp` to itself), which only a corrupt Rcf gives (INFERENCE).

### 1.6 Windows and devices the ROM touches

- **0x0C80-0x0C8B, a serial output driver.** Every fourth tick (R94 bits 0-1 = 0) with Rb1 bit 0 clear:
  0:2414-2483 reads [0x0C8A] bit 0 (set: skip), writes 0x0C8B from 1:7CBD + i and the word 0x0C82 from register
  0x9B + i masked with 1:7CB8 + i, **spins on [0x0C8A] bit 3 with I = 0** (0:243F-2444), writes 0x0C8B again,
  reads 0x0C82 back into 0xA0 + i, and retries once on a mismatch (R5E bit 1) for i = 0-4 (R97). So
  registers 0x9B-0x9F are output-driver bytes and 0xA0-0xA4 their read-back. With interrupts off in the tick,
  a busy bit that stays set stops the tick and so the kicks: **H13 applies to RUTH** (D8's 0x00 default meets it).
  Every tick with R63 bit 3 also writes 0x0C8B = 0xF7 and 0x0C82 = R9E & 0xFC (0:2217-222F). Boot calls the
  same code with Rb1 bit 0 set (0:27D0), which skips the bit-0 test.
- **0x0C84 / 0x0C85.** The CID path writes 0x0C85 = 2 and 0x0C84 = 2 or 0 with the cam level (0:27E5-283F), and the
  PIP counter writes 0x0C84 = 0 when Rcc = 3 (0:2858-285C). The tick reads 0x0C84, XORs bit 5 and debounces it into
  R96 (0:236E-2390). What the pins drive is UNKNOWN (hardware); the writes are FACT.
- **0x0C2C-0x0C2F, a counter.** Every second tick reads word 0x0C2C and byte 0x0C2D, then 0x0C2C/2E/2F until two
  reads agree (0:239B-23CB), and turns the change into word 0x1200 (clipped at 0xFA00, 0:23CD-2407). Reading it as
  the vehicle-speed counter is INFERENCE (no HSI pin carries VSS: the mask is 0xC1).
- **0x0F00-0x0F01 (EBC).** Helper 0:5A1D: bit 7 of the register byte set means a word write of 0x0F00; else a
  byte write of the register to 0x0F00 and a byte read of 0x0F01 under DI. Used by the probe, the p17 handler and
  the PATS query.
- **0x0F30.** The tick reads `rombank 8; ldb R48,[R0+F30]` (0:234C) and debounces it into R9F/Rc0, as RZASA.
- **0x0F40-0x0F6E (DUCE, HLOS).** Periods at 0x0F40 + 4k from 8:E048 (k = 0-3: 0x07CF, 0x0682, 0x0D04, 0x1A0A,
  minus 1; k = 4-7: 0), 8:E056-E075. Duty at 0x0F42 + 4k only for k = 2 (from word 0x1112, 9:8BA5-8BAC) and k = 3
  (from 0x1274, 8:CAE2-CAE9) through 8:E0BD. HLOS: keys 0xED to 0x0F62 and 0xCB to 0x0F6E, count word
  [1:6404] = **0x29AB** to 0x0F61 every fourth tick (0:248B-24A3), values 0x0F64-0x0F6A from 8:E0B6 (8:E083-E0B3),
  0x0F6A = 0x00C1 (0:24E8). The 0x29AB count is the CDAN4/CDAN6/CQAB1/A4X2 value of D15 (FACT).
- **0x1F00.** Four `bank0; stw R0,[0x1F00]` in a row end every odd tick and every p18 exit (0:27B3-27CF), and the boot
  (8:2518-2569 region). 0x1FFF = 0x0F at 8:2518. Device semantics UNKNOWN (hardware).
- **1:E002 (H6).** 8:F07F-F0A3 complements 0xE002 and calls RAM 0x1F1C if the write stuck and [0x1F1C] = 0xF2.
- **Data-bank-1 RAM.** RUTH's bank-1 bytes 0xF000-0xF4FF are all 0xFF (FACT), from the repository padding
  (`ATAFF/group.toml`), so D8's content rule matches. The linear sweep found no store to 0xF000-0xF4FF in banks 0,
  8 or 9 (INFERENCE: a sweep can miss an indexed store).

### 1.7 Harness conditions RUTH needs (GW §f.1 numbering)

| # | RUTH | Evidence |
|---|---|---|
| H1 | **needed.** The tick writes LSO A = 1:7B6B = 0xE4 and loops with I = 0 until LSI A = 1:7B6D = 0x64 (0:2331-234A; index (1:2062 = 02) >> 1 = 1). | ATAFF-v2-31 |
| H2 | **needed.** Boot: LSO A = 0xE5 until (LSI A & 0x7F) = 0x65 (8:22F2-2310); task 4: code | 0x40 gives code | 0xC0 (8:2606-263E). | ATAFF-v2-32, -33 |
| H3 | meets every RUTH check above (FACT by evaluating the rule on 0xE4, 0xE5 and code \| 0x40 for codes 02-11). Bit 7 of LSI A after 0xE5 decides a calibration path at 8:2317 (clear with H3). | ATAFF-v2-34 |
| H4 | keeps p17 masked (reg 0x54 never reads 2). | ATAFF-v2-12 |
| H6 | 1:E002 must not keep a write (8:F07F). | ATAFF-v2-55 |
| H7 | HSI0 edges are needed for p18, the injectors (p0-5) and p39. | ATAFF-v2-36 |
| H8 | boot flush 8:23B6-23BD. | ATAFF-v2-37 |
| H9 | the p39 body reads 0x18 and 0x10 as bytes (0:3F6D-3FBD), and the injector path reads 0x18 (0:3E26). | ATAFF-v2-38 |
| H13 | the tick spins on [0x0C8A] bit 3 with I = 0 (0:243F). | ATAFF-v2-45 |
| new, A/D | the immediate A/D must echo the channel in the low nibble of 0x04, or task 4 retries forever (interrupts on, so the tick kicks stop after 255 ticks and the watchdog resets). Same requirement as GW's CCAQA note. | ATAFF-v2-30 |

### 1.8 The §f.2 row for ATAFF

| Must be taken with no stimulus | Must be taken with a stimulus | Must never be taken | p30 observable (FACT) | HSI-side observable |
|---|---|---|---|---|
| p30: first entry at boot timer + 3; then gaps of 187 ticks plus entry latency (base = the timer read at entry, 0:21C1) | p18 with H7; p0-5 at every PIP-timed injector start (0xA0 + n); p39 after an injector close 65,536 or more ticks ahead; p17 after the probe (H4 lifted) | every `d` priority (8, 10-16, 19-29, 31-38); p9 (1:3F04 = 00); p6, p7 (vectored but masked: 0x12 = 0x023F) | word **0x0214** = timer at each entry (0:21C1, the only run-time writer; boot 8:23CF); byte **R94** +1 per completed loopback (0:2393, after 0:2331-234A, so it needs H1; the only writer) | count(18), or execution at 0:2114 / the push of 0x27B3 at 0:2118 |

The oracle rows are in `oracle.tsv`.

---

## 2. V5-R: RUTH's engine-side facts

### 2.1 PATS (V5-R item 1)

The switch is cal byte **1:2067 = 01** (PATS on), read at 8:238E (boot), 0:47D4 (task) and 0:3AEB (fuel gate)
(confirmed, `ataff-def`).

- **R60 bit 3 is the immobilised flag (FACT for the effect).** Its only reader besides the PATS code is the fuel
  gate 0:3AE5-3AF1: with 1:25F0 = 00 (no bypass), R60 bit 2 set, or R60 bit 3 set while 1:2067 != 0, sets R82
  bit 6 for this injection event; and 0:6C47 (a timer gate, not traced). No reader of R60 bit 3 or R82 bit 6 is in
  the spark path (FACT, every site listed in ATAFF-v5-03).
- **R82 bit 6 is the per-event fuel cut (FACT).** Cleared at 0:3AB7 for each event; when set, 0:3B05-3B44 sends
  the close command (channel n, no 0x20) at timer + 4 instead of scheduling the pulse, writes 0xFFFF to
  [0x0318 + 2n] and counts the cut into the shift word 0x0790. The injectors stay shut; spark still runs.
  Sources (0:3ABA-3AF1): with 1:25F0 ([Rf4+28]) != 0 the whole gate is skipped (it is 00); bit (firing index)
  of word **0x0780** set cuts that event (0:3AC0-3AC8; 0x0780's only writer is 9:2FEB, `[0x077C] | R26`, in the
  misfire-monitor region, role INFERENCE); the rev limit (PIP period R67 and [Rea+B2] against [0x07FC],
  0:3ACB-3AE3, only when Rce = 0); R60 bit 2; R60 bit 3 with 1:2067 != 0.
- **R58 bit 7 is the KAM-lost flag (FACT for the path).** Task 1 (8:265B) sets it when any of the signature bytes
  0x0886 = 0xAA, 0x08C7 = 0xC6, 0x0A7C = 0x75 is wrong, clears 0x0A7C and sets R6F bit 0 (8:2679-2694); the
  next pass writes the three signatures and clears the bit (8:2665-2677). The PATS task then sets state 0, R60 bit 3
  and the start counter 0x08F7 = 4 and clears 0x08AA bit 4 (0:47E8-4802), so a KAM loss starts immobilised.
- **0x08F7 survives reset (FACT); battery backing is INFERENCE.** The boot clears 0x34-0x165, 0x166-0x5E7,
  0x1000-0x17EB, 0x700-0x711, 0x71A-0x731, 0x73A-0x7C1, 0x600-0x6DE and 0xD00-0xEFF (8:2145-2194 via 8:24D5)
  and presets only the bytes of 1:7CCD (none in 0x0800-0x0CFF). The three signature bytes guard 0x0800-0x0AFF,
  the pages of Rd8, Rda and Rdc. So RUTH's KAM range is **0x0800-0x0AFF** (INFERENCE: the bytes the boot keeps
  and the signature guards; that the board keeps them powered is a host fact). 0x08F4-0x08F7 are inside it.
- **Boot (8:2381-23AC).** 0x08F6 = 0x80; R60 bit 3 clear; with 1:2067 != 0: set R60 bit 3 and, if 0x08F7 < 4,
  clear it again and count 0x08F7 up; 0x08F4 = 0 (PATS on) or 1 (PATS off).
- **The state machine (0:47D3-495E).** State 0x08F4, answer byte 0x08F6 (written by the query callback 0:35D3 from
  EBC register 0x00), verdict 0x08F5. R60 bit 3 and 0x08F7 are cleared (0:4859-485C) when: 0x08AA bit 4 is set and
  the state is 2; or 0x08F6 = 0x7F and the state is 0, or 3 with [0x16BE] < 0x400; or 0x08AA bit 4 is clear and the
  state is 1. Then 0x08F5 = 0x81 and the state becomes 1 or 2. R60 bit 3 is set (0:48A4) when 0x08F6 is 0 in state 0
  or 3, or 0x08F6 is 1 or 0x80 in state 3 with [0x16BE] >= 0x400; that path calls the fault helper 8:7A23 with
  0x0A7A (U1451, only when 0x08F6 is 1 or 0x80) and 0x0A78 (P1260) (FACT, inline words at 0:48AF and 0:48B8, codes
  from 1:79DA + (word - 0x900) = 1:7B54 / 1:7B52).
- **Time to immobilise with no transponder reply (V2-R item 10 shape).** The state goes 0 to 3 when the word
  0x16C8 passes 1:36F8 = 500; 0x16C8 is preset to 1:3706 = 45 at boot (8:235E) and counts up by R3C in the timer
  list 1:8394 (0:729D-7323), R3C = elapsed ticks x 128 / [Ree] = ticks x 128 / 23,437 (0:7234-7254), i.e. 1/1024 s
  per count at 18 MHz (unit INFERENCE). Then R60 bit 3 is set when 0x16BE reaches 0x400; 0x16BE is in the same
  list (word, R3C, up) and is cleared every pass while the underspeed flag R5F bit 2 is set (0:480A-4811). So with
  no answer the engine gets fuel at crank, runs, and loses fuel about 1 s (0x400 / 1024) after it first runs above
  underspeed, about 0.44 s or more after power-up (INFERENCE from the units). With 0x08F7 at 4 or more the boot
  leaves R60 bit 3 set and no fuel is given at all (FACT path).
- **Route.** **(c) is the default for V5a:** 1:2067 = 00 makes the boot leave R60 bit 3 clear (8:238E-2392), the
  task clear it each pass (0:47D4-47DA) and the fuel gate ignore it (0:3AEB); 1:2067 is inside the summed range
  1:2000-9FFF of the checksum loop 8:7E43, so the patch needs a balancing word (FACT for the range). **(b) is the
  alternative:** hold 0x08F6 = 0x7F (the boot and the callback rewrite it, so every pass) and 0x08F7 = 0; in state
  0 the task then clears R60 bit 3 (FACT path); that the hold also stops every later re-immobilise is INFERENCE
  until run (0:48A4 needs 0x08F6 in {0, 1, 0x80}).

### 2.2 Spark path (V5-R item 2, V4-R item 8's list)

| Item | RUTH | Label |
|---|---|---|
| Base spark tables | 1:426A (high barometric pressure) blended with 1:42CD by fn 1:4260, signed bytes, 11 x 9, 8.8 index, data bank 1, through the wrapper 8:634B (8:5F7D-5FA8); column [0x028A] = fn 1:45AC(R77), row [0x028C] = fn 1:4588(load 0x1314) | FACT (layout and site, `ataff-def` trace-3 §2, re-read 8:5F7D) |
| Final spark | [0x0298] = min(lowest of [0x0294] borderline 1:442B, [0x02A6] torque limit, [0x0290] base) + [0x02A4], capped at [0x029C] (8:6183-61C5); R81 (0x0180) = spark x 1:3F28 / 65536 + 1:3F20 = spark / 32 (8:5F3C-5F45); R81 = 0x28 at crank (8:5F19-5F75) | FACT (`ataff-def`, confirmed at the R81 consumer 0:2FB6) |
| **Commanded-advance word** | **0x121E** ([Re2+9E]) = R81 + the signed adders 0x110F/0x1110 (0:2F56-2FB6), capped at the knock clip 0x1356 (0:2FD0-3022), clipped to 1:3EF1 = 0xD8 (-40) .. 1:3EF2 = 0xDC (220) (0:3026-303D), stored at 0:3048; previous value in 0x1352. Unit 1/4 degree (INFERENCE, strong: the SAW slope below is 6.4 µs per count, 25.6 µs per degree) | FACT path, INFERENCE unit |
| **Spark HSO channel** | **HSO8**: 0x08 at timer + 2 in slot 0x13, 0x28 in slot 0x11 at R9D, 0x08 in slot 0x13 at R9D + width (0:3118-31C6) | FACT |
| SAW coding | 0:3079-30B3: width = 0x604 + (0x121E x 0xF999 >> 8) µs, i.e. 1540 - 6.4 x count; 0x504 when underspeed (R5F bit 2); clipped 0x44 (0x104 while R6C bit 6) to 0x704; ticks = width x [Ree+6] (0x3000) / 65536 = x 0.1875 (0:30EC-30F6) | FACT (constants), INFERENCE (µs: 0.1875 ticks per µs at 18 MHz) |
| Multi-spark block | 1:3EF0 = 01 switches it on (0:30B7). With the crank flag R5F bit 7, or R6C bit 6 clear and R77 < 1:3EEC = 0x0898: the word is exactly 0x0800 and R6C bit 6 is set; while R6C bit 6 is set and R77 < 1:3EEE = 0x1388: 0x0800 is added; otherwise R6C bit 6 is cleared. 0x0800 = 2048 µs is E4's multi-spark enable code and +2048 µs its offset (`src/ignition.rs` [P676]), so RUTH asks the module for multi-spark below 550 rpm and stops above 1250 rpm (INFERENCE, strong; R77 = rpm x 4) | FACT path, INFERENCE meaning |
| Pulse timing | below R6F bit 3 the SAW starts at once (timer + 4, 0:3126); R6F bit 3 is set above 1:3EE8 = 0x2710 (2500 rpm) and cleared below 1:3EEA = 0x2260 (2200 rpm) (0:304C-3060), and then the SAW is timed from the PIP edge 0x160C + [0x0218] (0:3175-3193) | FACT |
| Decode offset (for E4 S8's P1) | 1540 µs against the module's 1536 µs: fired = commanded - 0.156 degree, plus the width rounding to a tick (5.33 µs, ±0.10 degree) | INFERENCE (arithmetic on FACT constants and E4's 1536/25.6) |
| Selector and `edis_from` | none: RUTH has only the SAW output (no SPOUT or TFI path found), so `output = "saw"` with no selector | FACT for the paths read; "no other output" is INFERENCE (sweep) |
| PIPs per cycle | scalar **1:4834 = 06** ([Rfa+10]): the PIP counter Rcc wraps there (0:2861-2878), the CID sets Rcc to 6 or 3 (0:27E5-2839); so 3 PIPs per revolution | FACT |
| Callers | the SAW routine 0:2F56 is called from the PIP path (0:2ADF) and 0:2C33 | FACT |

### 2.3 Channels, crank input, ignition kind, cylinders (V5-R item 3)

- **Cylinders 6** (1:4834 = 06, 1:3716 = 06, 1:482A = 0x00C0; mask 0x023F), **firing order 1-4-2-5-3-6**
  (1:2BB0 and 1:2C3D), **groups** 1:2BBF = 00 00 00 02 02 02, group count 1:3717 = 02 (confirmed).
- **Injectors HSO0-5, channel = cylinder - 1**: 0:39F7-39FB reads the firing table, 0:3AF4 `decw Rb2`, the open at
  0:3D0B and the close at 0:3D3A (confirmed). Pulse width per group: word 0x1208 (cylinders 1-3) and 0x120A
  (4-6) (0:3AF6, `[R48+1208]` with R48 = group byte 0 or 2), or 0x02CA while cranking (0:3AFE-3B01) (FACT).
- **Crank input: PIP on HSI0**, 6 per cycle; **CID on HSI6**; **IDM on HSI7** (period word 0x162E, edge count
  byte 0x1620, flag R7E bit 3; compared with 1:6865 x 6 / 2 at 0:2BAC-2BCA). The edge polarity used by 0:2879 is not
  decided in the handler (it takes every IDM FIFO entry), so `idm_inverted` is a host choice (INFERENCE, as ANTI).
- **Corrected 2026-11-25:** the 1997-2000 Mondeo workshop manual has no separate ignition module on the
  2.5: the PCM decodes the 36-1 crank sensor into PIP and triggers the coil pairs (FACT, quotes in
  `research/05-hardware-io/ataff-definition/ignition-hardware.md`). The EDIS-6 function is inside the PCM
  and the 8065 drives it over PIP, SAW and IDM (INFERENCE). The original reading follows.
- **Ignition kind: an external EDIS-6 module, not integrated (D18 for ATAFF).** One spark output (HSO8 SAW),
  no per-coil HSO, no coil codes set through the helpers scanned (0:8525, 8:7C08: 183 sites, none P035x), the
  0x0C8x driver bytes 0x9B-0x9F not traced to coils. FACT for the outputs found, INFERENCE for "no coil driver".
- **Ignition on the 0x0C84 pin.** The CID path drives 0x0C84 bit 1 with the cam level; what it drives is UNKNOWN.

### 2.4 What else V5a needs to switch RUTH on

| V5a need | RUTH | Label |
|---|---|---|
| ECT, ACT | A/D ch8 (0x036E), ch9 (0x0370), curve 1:20C6 (/16, -63..127) | FACT (channel), INFERENCE (unit °C, `ataff-def`) |
| MAF | external converter, LSO A 0xE1 on each PIP, result in LSI C:B into 0x0376, curve 1:22A8 via [0x131C] into 0x1312 | FACT |
| HEGO | upstream sensors are expander codes **02** (word 0x01A0, bank 1) and **03** (word 0x01A8, bank 2), also fast-scanned by the tick (0:2EC1, 1:7C88 = 02 / 1:7C8A = 03) (v4r ATAFF-v4-14, re-read here at 1:7BB9 and 1:7C88). The downstream words 0x01A4 (code 04) and 0x01AC (code 05) are converted into 0x01A6 / 0x01AE by 9:8C1C (0:60B5-60F2): 0x01A6 only when 1:273A != 0 (it is 00, so 0x01A6 = 0), 0x01AE when 1:273A != 3 and 1:3717 bit 1 | FACT (codes, paths); INFERENCE (upstream/downstream naming, v4r) |
| TP | internal A/D **ch3**, four samples per scan (0x0380-0x0386) averaged into 0x0388 at 8:456C-8:4585; TP fault words 0x090E/0x0910/0x0912 (P1120/P0122/P0123) set R7C bit 2 (8:47BD-47D5) | FACT (channel, path; v4r ATAFF-v4 §2), INFERENCE (name) |
| Other inputs | int ch0 0x0364 (TFT by P0712/P0713), ch1 0x0366 (FTP by P0452/P0453), ext 06 knock (8:E315, P0325/P0326), ext 01 MAF (8:3294 and the PIP path) (v4r); ch2, 4-7, 11-15 and ext 08-0A, 0F, 11 have readers listed in v4r §2 but no fault code that names them; VBAT is not identified (no P0560-class record found by the helper scan) | FACT (sites), INFERENCE (names) |
| Vehicle speed | counter 0x0C2C-0x0C2F into 0x1200 (INFERENCE) and filtered 0x1018/0x1019 (`ataff-def`) | INFERENCE |
| **Idle air** | duty R73 (word 0x0172; 1:397E path, `ataff-def` trace-1 D) becomes byte **R9A** = R73 x 255 x 2 >> 16 in task 79 (8:7088-7092, table 1:84B2 entry 79 = 8:7088). R9A's only reader is the tick's second 0x0C80 driver loop (0:26FE-276B, ticks with R94 bit 1 set): for i = R98 in {0, 1} it writes 0x0C8B = 0xDF, word **0x0C82 = byte [0x99 + i] \| (i + 1) << 8**, spins on 0x0C8A bit 3, sets 0x0C8B bit 5, reads 0x0C82 back (retry once on mismatch, R5E bit 0) and keeps the read-back high byte & 0xFC in Ra5. So the idle-air duty leaves the 8065 as **channel 2 of the 0x0C80 device** (0x0C82 high byte 02); channel 1 carries R99 = R69 x 255 x 2 >> 16 (0:7515-7520, role not traced). The walk (v2r-fam-b `RUTH.walked.txt`) has no other R9A/R99 reader | FACT (path to the device); UNKNOWN (what the device drives: hardware) |
| **Idle-air fault (P1504)** | task 79 (8:7095-70F3), when 1:672E != 0 (01) and one of R89 bit 1, byte R76 bit 0, byte R77 bit 1 is set: fault byte 0x148C bit 7 is set when R73 > 1:6730 (0x199A) or the read-back status Ra5 bit 3 is set, and then cleared again (and timer 0x17D8 zeroed) unless Ra5 bit 3 or bit 2 is set; record 0x093A = **P1504** is set through 0:8525 when 0x17D8 > 1:672D (05; the pass wrote 01, corrected at integration from 8:70D9 `ldb R3c,[Rfe+339]`) and cleared through 8:7C08 otherwise. 0x17D8 is a timer-list byte (1:8394 list) conditioned on 0x148C bit 7. With D8's 0x00 default the read-back mismatches, loop B retries once and then stores Ra5 = 0 (0:2746-2754), so bits 2 and 3 stay clear, 0x148C bit 7 stays clear and P1504 is never set (FACT path; that the list holds 0x17D8 while bit 7 is clear is INFERENCE from the list's condition flag) | FACT / INFERENCE |
| DUCE | periods 8:E048 (DCO0-3 0x07CE, 0x0681, 0x0D03, 0x1A09); widths 0x135A + 2k written only by 8:E0BD, whose only callers are 9:8BAC (k = 2, duty word 0x1112, purge task) and 8:CAE9 (k = 3, duty word 0x1274, task 82); DCO0 and DCO1 widths have no writer in the walk, so they stay 0 | FACT (walk); INFERENCE (roles); corrects `ataff-def`'s 0x1212/0x1374 |
| Closed loop | see §2.7: open-loop flag **R60 bit 4**, chain at 9:7101 (task 38) | FACT |
| Injector timing | see §2.6 | FACT path, INFERENCE units |
| Self-test / OBD entry | no STI/STO: test modes come over the diagnostic link (R60 bit 1 set at 8:73A0 unless [0x13B1] != 0, R58 bit 7, or bytes 0x1568/0x1569 hold 01/5F or 0A/5F, 8:739D-73CB). **Stored codes:** one word per code at 0x0900-0x0A7B (inside the KAM range), the code at 1:79DA + (word - 0x900); the helpers take the record address inline: 8:7C08 clears bit 7 of the word (8:7C0D-7C16), 8:7A23 updates it through 8:7A32 (bit 5 and the counters [0x0872] ([Rd8+F2]) for records 0x0900-0x09ED, [0x086C] ([Rd8+EC]) for the rest, 8:7A39-7A5E). The MIL output was not identified (lead: the driver bytes 0x9B-0x9F through 0:2414) | FACT (gate, records, helpers); open (MIL bit) |
| Rev limit | [0x07FC] = (K / 1:6450) >> 2 at 9:24B3-24F6, K = 15,000,000 picked by [Rfa+6] = 1:482A = 0x00C0 (22.5 M for 0x80, 11.25 M otherwise, the clock table 1:857E+0C..16). The cut compares the PIP period R67 with [0x07FC] (0:3AD0-3AE3). 15e6 / (4 x 7000) = 535 ticks = 2.857 ms at 5.333 µs per tick = one PIP at 7000 rpm with 3 PIPs per revolution, so 1:6450 = 0x1B58 is **7000 rpm** (unit INFERENCE, strong; 1:6452 replaces it when byte R73 bit 4 is clear, also 7000) | FACT (arithmetic), INFERENCE (unit) |
| KAM range | 0x0800-0x0AFF, signatures 0x0886/0x08C7/0x0A7C | INFERENCE (§2.1) |
| HLOS values | count 0x29AB, values 0x0021, 0x0000, 0x0A28 from 8:E0B6 written to 0x0F64-0x0F68 (8:E083-E0B3) | FACT (bytes), roles open |
| Crank, underspeed | crank flag R5F bit 7 below 1:4838 = 1200 (R77 = rpm x 4, so 300 rpm); underspeed R5F bit 2 below fn 1:2AF4(ECT) (`ataff-def`). The two scalars use different units (1:6450 rpm, 1:4838 rpm x 4), both consistent with the code that reads them | FACT (sites), INFERENCE (units) |
| States per second | 18 MHz (INFERENCE, strong), so `states_per_second` = 9,000,000 if a state is two crystal periods as io-timing's P3M row (FACT that 23,437 ticks = 125 ms at 5.333 µs per tick) | INFERENCE |

### 2.5 The V5a ledger keys, with their source

| Key (E4 form) | Value for RUTH | Source | Label |
|---|---|---|---|
| `[plant.ignition] output` | `"saw"` | HSO8 SAW 0:3079-31C6 | FACT |
| `[plant.ignition] selector`, `edis_from` | absent | no other output kind | INFERENCE |
| `[plant.ignition] pips_per_cycle` | `scalar` 1:4834 (06) | 0:2861 | FACT |
| `[plant] pips_per_rev` | 3 | 6 per cycle | FACT |
| `[plant] driven_hsi` | pip (hsi:0), cid (hsi:6), idm (hsi:7) | HSI mask 0xC1 | FACT |
| `[plant] injector_banks` | [0, 0, 0, 1, 1, 1] | group bytes 1:2BBF | FACT (bytes), INFERENCE (banks) |
| `signal.inj1-6` | hso:0-5, cylinder = channel + 1 | 0:3AF4, 0:3D0B | FACT |
| `signal.saw` | hso:8 | 0:3118 | FACT |
| `signal.ect`, `signal.act` | ad:8, ad:9 | 1:7B82 table, 8:37BB, 8:35E9 | FACT |
| `signal.maf` | expander converter (LSO A 0xE1, LSI B/C) | 0:2991, 0:32EE-331C | FACT; no `ad:` pin exists for it (plan delta P1) |
| `[readings] spark_adv` | ram 0x121E (signed word, 0.25 degree) | 0:3048 | FACT / INFERENCE unit |
| `[readings] pw_ms` | ram 0x1208 (bank 1), 0x120A (bank 2) | 0:3AF6 | FACT (unit not traced) |
| `[readings] rpm` | ram R77 (0x0176, rpm x 4) | 8:4C88 | INFERENCE (unit) |
| `[phase] cranking`, `underspeed` | R5F bit 7, R5F bit 2 | 8:28DD, 8:2904 | FACT |
| `[profile.pats] immobilised` | R60 bit 3 | 0:3AE8 | FACT |
| `[profile.pats]` route (c) | 1:2067 = 00, checksum rebalanced | 8:238E, 0:47D4, 0:3AEB | FACT |
| `[profile] kam` | 0x0800..0x0AFF | §2.1 | INFERENCE |
| `[machine] states_per_second` | 18 MHz table | 8:241E-2451 | INFERENCE |
| `signal.isc` | 0x0C80 device, 0x0C82 word with high byte 02 (low byte = duty, 255 = full) | 0:26FE-276B, 8:7088-7092 | FACT; no `hso:`/`dco:` pin exists for it (plan delta) |
| `[phase] closed_loop` (open-loop flag) | R60 bit 4 set = open loop | 9:7124 / 9:7161, 8:4EC2 | FACT |
| `[phase] chain` | §2.7 | 9:7101-7161 | FACT order; reasons INFERENCE |
| `[readings] rev_limit` (if wanted) | scalar 1:6450 (word, rpm) | 9:24E0 | FACT / INFERENCE unit |

### 2.6 Injector timing (when each pulse starts)

FACT chain (sites below), INFERENCE for the units where marked.

1. **Angle target (task 46 path, 8:58E0 `rombank 9; call 80AB`).** 9:80AB looks up the byte table **1:2BE4**
   ([Rf4+61C], 10 columns, all 0x45 = 69 in RUTH) through 8:2802, clips it to 180 (9:81FF-8205), scales it by
   64 (9:8208-820D), applies 1:2600 (0x8000, x 1) and 1:25FE (0) (9:8114-811C), and, while [0x0780] != 0,
   takes away the pulse-width angle ([0x03CE] = [Rd4+4E] x 32 / R67 - 8, x 1:4828, against 0x5500) (9:8121-8176).
   Result: word **0x02C4** ([Rd2+44]), wrapped in steps of 0x2D00 and capped by 1:2606 (9:8178-81D5).
2. **Into PIP units.** 0x02D2 ([Rd2+52]) = ((0x02C4 + 0x0280) mod 0xB400) << 4 / [Rfa+4] (1:4828 = 0x01E0)
   (9:81D9-81F1). With 0xB400 = one engine cycle, the angle unit is 1/64 degree and 0x02D2 counts 1/256 of
   a PIP (120 degrees x 64 x 16 / 480 = 256): INFERENCE from the wrap constant and 1:4828, consistent with 3
   PIPs per revolution. The +0x0280 is 10 degrees.
3. **Per-bank slew.** For each group g, 0x0202 + 2g moves toward 0x02D2 by at most 0x100 (one PIP) per
   event and splits into a whole-PIP countdown [0x0210 + g] and a fraction [0x0206 + 2g] in 0x80-0x180
   (0:3873-3906, 0:3A3D-3A86). The countdown runs per PIP (0:3996-39A4).
4. **Pulse start.** 0:3D7E: start time = PIP edge [0x160C] + [0x0206 + 2g] x R67 / 256 (0:3D82-3D95); when
   the cylinder's previous pulse was cut ([0x0318 + 2n] = 0xFFFF) it is moved 2 x [0x03CE] earlier
   (0:3D99-3DB2); a time already past becomes now + 10 ticks (0:3DB4-3DD2). The command is **0xA0 + n**
   (set, with interrupt) at that time (0:3DD9, 0:3E2F-3E43; slot-locked to 2n + 0x40 when the width is 0x96 or
   more and R18 bit n is clear, else unlocked; the interrupt bit is set on both paths); the p0-5 handler (0:3E4F) then schedules the close at start + width ([0x1208 + group]).
5. **Asynchronous pulse.** 0:3B95 adds an extra pulse per cylinder outside the PIP schedule (width
   [0x0328] = [Rd4+A8], opened at 0x20 + n, 0:3D0B, closed at 0:3D3A) when R72 bit 7 and not underspeed;
   reading it as acceleration fuel is INFERENCE.

So the plant needs nothing beyond PIP edges and the HSO0-5 commands: the start angle is ROM-decided, and with
table 1:2BE4 flat at 69 the pulses start at a fixed PIP-relative angle once the slew settles.

### 2.7 Closed-loop chain (E4 `[phase] chain` form)

**The flag.** **R60 bit 4 set = open loop.** Writers: 9:7124 (`an2b R60,ef`, closed) and 9:7161 (`orb
R60,10`, open), both in 9:7101, called by task 38 (8:F1E8); the boot clears registers 0x34-0x165. Effects
(FACT): task 28 runs the limit cycle 8:539C only when R60 bit 4 and R5F bit 7 are clear (8:4E96-4E9C), so
the lambse words 0x120C/0x120E stop moving while it is set. A routine at 8:4EC2-4ED5 also writes 0x8000 to
0x1214/0x1216 and 0 to 0x1210/0x1212 when R60 bit 4 is set; no caller of it was found by a call scan of bank 8
(INFERENCE: reached from another bank or a list not scanned). Previous value kept in R6B bit 0 (9:7102-7108).

**The tests, in the ROM's order (9:7101-7161).** 1:3483 ([Rf4+EBB]) = 00 picks this branch; with 1:3483 != 0
the loop is open exactly when 1:3482 != 0 (1:3482 = 01).

| # | ROM | test (passes = keeps closed loop) | what feeds it (FACT sites) | `reason` (INFERENCE) |
|---|---|---|---|---|
| 0 | 9:7112 | `clear` R69 bit 6 | 9:700A-702E: R69 bit 6 = Rae bit 0 or R55 bit 2; Rae bit 0 = any of bits 5, 6, 7 of [0x06DB] (written 9:6F44-7004: bit 7 from byte R76 bit 7, [0x1577] bit 6, [0x0789] against 1:34C6, [0x175E] against 1:32E4 and the per-bank bytes [0x099E]/[0x099A]/[0x098E]/[0x098A] at 9:6F44-6FAD; bit 6 from [0x175E] against 1:32E2/1:32E3, R86 bit 1 and R69 bit 1 at 9:6FB0-6FD8; bit 5 from [0x17DC] against 1:37E6 and [0x17B9] against 1:32E5 at 9:6FE3-7001); R55 bit 2 = [0x074A] bit 2 or 3 (9:6F2E-6F41; those bits from signed compares of 0x115C/0x115E/0x1158 with 0x1152/0x1164 at 9:6EDD-6F29) | `warm_up` |
| 1 | 9:7115 | `clear` R5B bit 3 | 9:6E2A-6E53: R5B bit 3 is set at once when R70 bit 0 is set (9:6E35); otherwise when bank 1 is not ready (word [0x082A] bit 7, or byte R72 bit 1, or [0x17D2] != 0) and also bank 2 is not ready (1:3717 bit 0, or [0x082A] bit 15, or byte R73 bit 1, or [0x17D4] != 0); one ready bank keeps it clear | `air` |
| 2 | 9:7118 | `clear` R5B bit 0 | 9:6E56-6E5F: set when R5B bit 3 is clear and R69 bit 5 is clear; R69 bit 5 (9:6CB8-6CE5) is set when [0x1152] > 1:25E6 and the curve of [0x02DF] (8:270D) is below [0x173A], or when the check 9:806D on the 1:25DC block returns carry | `low_load` |

The E4 reason names are a fit, not a fact: RUTH's tests are composites of RAM bits, and the closest of E4's
ten reasons is given (INFERENCE). For V5a the three items can be ledger entries `clear = "ram.r69_b6"`,
`"ram.r5b_b3"`, `"ram.r5b_b0"` (each a byte RAM entry with a bit) with the reasons above.

---

## 3. Only by running (after V2-V4)

These are reachability and timing questions; the code paths above are traced.

1. Whether p30's measured gaps are 187 ticks plus entry latency on the V2 clock (proof 2 for ATAFF).
2. The PATS times: when state 3 is reached and when R60 bit 3 is set after a start with no transponder answer, in
   world time, on the 18 MHz rate (the counts are FACT; the 1/1024 s unit rests on the crystal).
3. Route (b): whether holding 0x08F6 = 0x7F and 0x08F7 = 0 every pass keeps R60 bit 3 clear through a whole run.
4. Whether the 0x0C8x driver read-back mismatch under D8's 0x00 default sets any fault code (the retry at 0:2466
   is FACT; what a failed read-back does later is not traced).
5. Fired advance against 0x121E on the E4 EDIS model, through the multi-spark band (550 to 1250 rpm).
6. Whether the immediate-A/D model's channel echo and the expander converter replies keep task 4 moving (the
   requirement is FACT; the model is V2f/V4's).
7. HLOS never entered in a V2 run (0x0F61 rewritten every fourth tick, FACT; the countdown model is D15's).
8. Closed loop reached on the plant: which of the three chain items (§2.7) holds the loop open longest
   after a warm start, and the time from start to R60 bit 4 clear (the sub-flags are traced; their order
   in time depends on the plant's ECT, HEGO and load).
9. The injection slew (§2.6 step 3) settling time from crank to run.
10. PYAF2: every item of `PYAF2-v5r.md` §6.

## 4. Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| D7 / V2a, V4b, V5a | "LSI B-D read 0 unless set" | Add an expander converter reply: when LSO A asks for a converter code (RUTH: code \| 0x40 in task 4, 0xE1 on PIP, codes 02/03 in the tick scan), LSI B/C carry the plant's value for that code and LSI A = code \| 0xC0 (H3 already gives that). Without it RUTH reads MAF = 0 and every expander word = 0 | ATAFF-v2-29, -v5-21 |
| V4-R item 7, V4g, V5a | plant inputs as `ad:` pins | Add a pin kind for expander converter codes (`lsi:<code>` or similar), so a ledger can map MAF, HEGO and the other expander words of RUTH; `[plant] driven_ad` cannot reach them | ATAFF-v5-21 |
| V2-R oracle, D9 | H1 and H13 family lists | Add ATAFF to H1 (tick loopback 0xE4/0x64 at 0:2331) and to H13 (0x0C8A bit 3 spin in the tick, 0:243F), and the A/D channel-echo requirement (task 4) to the A/D model's acceptance | ATAFF-v2-31, -45, -30 |
| D8 | "0x0C00-0x0C9F: device" | RUTH also reads 0x0C2C-0x0C2F as a counter and writes 0x0C84/0x0C85 from the CID path; keep the 0x00 default but log these as RUTH's census, and note a VSS stimulus would need a counter model there | ATAFF-v2-46, -47 |
| D12, V5a | "`ATAFF/roms/RUTH.bin` (V5-R)" | PYAF2 (`PYAF2/roms/2L2AAC_PYAF246.256k.bin`) is a 52nd banked image and a second V6; the "51 images" counts in D8, D10, V2h and the census grow by one, and V2-R needs a PYAF2 note (see `PYAF2-v5r.md`) | PYAF2.md |
| V5-R | "ATAFF from `ataff-def` if it has committed the rows" | `ataff-def` has committed (45eb955, cb894d0): engine Duratec 25 (INFERENCE) and draft definitions, but no V2 oracle rows; this pass supplies them | `ATAFF.tsv` |
| V5a | "`[profile.pats]` with V5-R item 1's flag and route" | flag R60 bit 3; route (c) by default (1:2067 = 00 with the checksum rebalanced in 1:2000-9FFF); route (b) as a tested alternative | §2.1 |
| V5a, V4b | engine row from E4 | RUTH's engine file exists on `ataff-def` (`emulator/definitions/engines/ford-duratec-2.5-24v-v6.toml`, vehicle `mondeo-2.5-v6-mtx75-1997.toml`); V5a takes them when that branch merges | `ataff-def` diff stat |
| V5a | "with an engine: ... `ruth_spark_follows_its_table`" | name the commanded word 0x121E (0.25 degree) and the decode offset (-0.156 degree, 1540 against 1536 µs), and exclude 550-1250 rpm (multi-spark band) from P1's sweep or model the +2048 µs offset there | §2.2 |
| D6 | crystal per family | ATAFF: 18 MHz, INFERENCE (strong), from 1:25CC = 02 picking the 187-tick table | ATAFF-v2-26 |
| D14 | "per-image external KAM range ... V2-R traces it" | ATAFF: 0x0800-0x0AFF (INFERENCE), signatures 0x0886/0x08C7/0x0A7C (FACT) | ATAFF-v5-05 |
| D15 | HLOS counts per family | ATAFF writes 0x29AB to 0x0F61 every fourth tick | ATAFF-v2-49 |
| D8, V2a, V4b, V5a | 0x0C00-0x0C9F device reads 0x00 by default; plant outputs are HSO, DCO or A/D pins | RUTH's idle-air valve is driven through the 0x0C80 device (word 0x0C82, high byte 02 = channel 2, low byte = duty, written with 0x0C8B = 0xDF then bit 5 set); the plant needs a signal kind for it (for example `dev:0c82:2`) and the window model must log 0x0C82 writes by channel. The read-back loop also needs 0x0C8A bit 3 clear (H13) and tolerates a mismatching read-back (one retry, 0:274B) | ATAFF-v5-29, -30 |
| D8, V5a | 0x0C00 window default 0x00 | keep it: under 0x00 RUTH's idle driver read-back gives Ra5 = 0 and P1504 stays clear (§2.4); a model that echoes the written word also keeps it clear; a model that returns status bits 2 or 3 in the high byte sets P1504 | ATAFF-v5-44 |
| V5a, E4 `[phase]` | the chain reasons are E4's ten names | RUTH's three items are composites (§2.7); V5a should accept them with the nearest reason and say so in `src`, or E4 should gain a generic reason (for example `strategy`) for composite flags | ATAFF-v5-33 to -36 |
| V5a | "`[plant.ignition]` from V5-R" | `output = "saw"`, no `selector`, no `edis_from` (E4 S2 makes `selector` optional and takes the kind from `output`); `pips_per_cycle = "scalar.<1:4834>"` (06, EDIS-6) | ATAFF-v5-19, -20 |
| V5a (plant) | the plant gives PIP and the injector pulses follow | nothing to add: the start angle is ROM-decided (§2.6), so the plant only needs PIP edges and the HSO0-5 commands; for checks, ram 0x02C4 (angle, 1/64 degree) and 0x02D2 (PIP/256) are readable | ATAFF-v5-32 |

## 4a. Conflicts with the V4-R pass ([`ATAFF-v4r.md`](./ATAFF-v4r.md))

| Item | v4r | This pass | Basis |
|---|---|---|---|
| p6, p7 | "unmasked but not raised" | masked: 0x12 = 0x023F has bits 0-5 and 9 only | 8:2482 `a1,3f,02,12` |
| "H13" | the expander converter data condition | the plan's H13 is the 0x0C8A read (V2-R item 3); the converter data is a separate D7/V2a delta here | build-plan V2-R item 3 |
| LSI B/C with no model | read 0xFF | read 0 (D7's text "LSI B-D read 0 unless set") | plan D7 |
| Pin kind for expander inputs | `ext:<ch>` | `lsi:<code>` or similar | naming only; either works |
| DCO2 duty word | 0x1112 | 0x1112 | agree (both correct `ataff-def`'s 0x1212) |

## 5. Open, ROM-decidable, not traced in this pass (leads)

Each item names the site where the trace stopped.

- **MIL bit.** The record helpers (8:7C08, 8:7A23) do not touch an output; the lamp is most likely one bit of
  the driver bytes 0x9B-0x9F (0:2414 loop, masked by 1:7CB8 + i). Which bit was not traced: stopped at the
  readers of 0x9B-0x9F (`orb R9b,8` at 8:77B5/8:7CB7 and `an2b R9b,f7` at 8:77B9/8:7C76 are the leads).
- **Byte R99's role** (0x0C82 channel 1): stopped at R69's writer 0:74CF (after the 0:43CB lookup).
- **The sub-flags of the chain below the first level** (§2.7 column 4 names their writers; the cal bytes they
  compare against are listed, their engineering meaning is not).
- The A/D roles of int ch2, 4-7, 11-15 and ext 08-0A, 0F, 11 (readers in v4r §2; no fault code names them).
- The time base of 0x16BE is the 1/1024 s list (FACT); the R3C unit rests on the crystal (INFERENCE).
- A full census of the fault-code helpers (0:8525 with 3 inline bytes, 8:7C08, 8:7A23 and any other).
- The first EI inside the boot's callees.
