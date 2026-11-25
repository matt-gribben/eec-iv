# MPAL6: interrupts, timers and HSO, traced from the image

V2-R item 1, 2026-11-25. Static only, with the same method and tools as [CVAF1.md](./CVAF1.md). Every claim is a row of [`MPAL6.tsv`](./MPAL6.tsv). Every `verified` value is `follow-up`, because no independent verifier has re-derived the rows yet.

**Summary.**
1. MPAL6 (HIA0, a 2000-01 F-150 5.4) has CVAF1's interrupt design, re-laid out. Every bank differs from every other public image in about 97 % of its bytes (group.toml) (MPAL6-38).
2. Live vectors: p0-9, 17, 18, 30, 31, 33, 34, 39. p32 has no handler. Every other priority goes to 1:b213 `pushp; popp; retei` (MPAL6-03, -04).
3. Masks: I/O 0x04 (0x06 after the probe), HSO #1 0x03FF, HSO #2 0x8040. The dispatcher opens HSO #2 to 0x86C0 for one NOP at 8:24d2 (MPAL6-16, -22).
4. In an idle run p30 is taken every 250 ticks and p39 every 2,000. p31, p33 and p34 each have arm sites behind data gates, and are not asserted. p8 and p9 are unmasked but need channels 8 and 9, which this 8-cylinder calibration never drives (MPAL6-13, -20, -24 to -27).
5. The tick increments R70 before the expander loopback, and the loopback runs one tick in four (MPAL6-30, -31).

## Member

| Member | Path | Notes |
|---|---|---|
| HIA0 | `research/09-calibrations/MPAL6/roms/Roger_Stock.bin` | 262,144 bytes, file order [0, 1, 8, 9], checksum zero (MPAL6-01) |

- The walk covers 53,434 instructions, with one stop, a call into RAM at 8:f5f6 (MPAL6-02).
- RAM bases are set at 8:23dc-8:2410: Rd2 0x0280, Rd4 0x0380, Rd6 0x0580, Rd8 0x0880, Re2 0x1280, Re8 0x1580.

## 1. Vector tables

| Prio | Handler | Ends | Claims |
|---|---|---|---|
| 0-9 | 0:4fec, 4ff2, 4ff9, 5000, 5007, 500e, 5015, 501c, 5023, 502a → `scall 4e4f` | `popp; retei` 0:5031 | MPAL6-05 |
| 17 | 0:a990, gated by Rc4 bit 4 | `popp; retei` 0:aabe | MPAL6-18 |
| 18 | 0:210b | `popp; retei` 0:2109, or via 0:2b17 | MPAL6-09, -10 |
| 30 | 0:2249 (tick) | via 0:2b17 | MPAL6-11, -30 |
| 31, 33, 34 | 0:2198, 0:21ce, 0:21e9 | `popp; ret` (no RETEI) | MPAL6-06 |
| 39 | 0:2204 | `popp; retei` 0:2247 | MPAL6-07 |
| others, p32 included | 1:b213 | stub | MPAL6-03, -04 |

- **Task switches.** p31, p33 and p34 keep their state in word Rdf (bank-1 RAM 0x01DE) and word Re3 (0x01E2, the window value). They save ASP in 0x05BC (MPAL6-06).
- **p39 list pointer.** p39 loads the periodic list from word-direct Rf5. The boot copy fills that word through an indexed store to 0x01F4. So this family assumes that indexed 0x0100-0x01FF and odd word-direct registers reach the same bank-1 RAM (INFERENCE, MPAL6-08).

## 2. Interrupt enable

| Register | Writes | Gate | Claims |
|---|---|---|---|
| 0x08 I/O mask | 8:246b: R72 = 0x04, or 0x06 if Rc4 bit 4; 0:ab10: `orb 2` | Rc4 bit 4 = probe passed | MPAL6-16, -18 |
| 0x12 HSO mask #1 | 8:246e: 0x03FF | none | MPAL6-16 |
| 0x16 HSO mask #2 | 8:2472, 8:24d4: 0x8040; 8:24ce: word Re3 (0x86C0) | dispatcher NOP | MPAL6-16, -22 |
| pending | 8:239a, 239c, 239e: boot clears only | — | MPAL6-14, -19 |

- **Mask routine.** 8:23da runs at boot and from task 8:2e56 on every pass.
- **Boot.** EI comes at 8:23d8.
- **Window.** 8:24d1 `ei`, 8:24d2 `nop`, 8:24d3 `di`. The end-of-list task 8:25f4 re-opens the window with 0x86C0 (MPAL6-22, -23).
- **Nesting.** Only p17, for one instruction (MPAL6-36).

## 3. HSO

| Command | Sites | Use | Claims |
|---|---|---|---|
| slot number: 0x1B, 0x19, 0x17, 0x15, 0x12-0x00 even | 8:21d5 | boot reservation, no T. It sends 0x10 (timed A/D start) and 0x12 once; 0x11 is not sent | MPAL6-15 |
| 0x96 | 8:23b9, 0:2255 | tick, every 250 ticks from entry | MPAL6-11, -13 |
| 0x9F | 8:2591, 0:2244 | p39, every 2,000 ticks | MPAL6-07, -13 |
| 0x97 | 0:3987 | p31, only when byte 0x1206 bit 7 is set | MPAL6-24 |
| 0x99 | 0:26be, 9:6b21 | p33 | MPAL6-25 |
| 0x9A | 8:e622, 8:f0de | p34. The second site is in p34's own list, at timer + 8,003 | MPAL6-26 |
| 0xA0 + n | 0:4e39, 0:4e45 (from R6b) | injector-type start with T; channels 0-7 in HIA0 | MPAL6-20, -34 |
| 0x20 + n / n | 0:475d, 8:31f7 / 0:478c, 0:4a52, 0:4f13, 8:318d, 9:645a | start without T / close | MPAL6-34 |
| 0x28 / 0x08 | 0:2355 / 0:2366 | HSO8 from the tick, no T | MPAL6-35 |
| 0x29, 0x2A, 0x09, 0x0A | 0:2db2-0:2de7 | ignition-type pulse, no T | MPAL6-35 |

- There is no 0x98, no 0x88 and no 0x89.
- No command sets b6 (MPAL6-21).

## 4. Timers, HSI and A/D

- **Periods.** Ree comes from the selector 1:25a2 = 6, giving table 1:ae18. From it, tick 250 and p39 2,000. These are the same three clock tables as CVAF1, so the crystal is 24 MHz (INFERENCE, strong) (MPAL6-12, -13).
- **HSI.**
  - Mask 0x0C is 0xC3, because [1:44e0] = 1. Mode 0x1A is 0 (MPAL6-17).
  - The tick polls the FIFO through p18's drain (MPAL6-32).
- **Master timer, A/D and alternate timer.** The master timer is never written. A/D is immediate only, and the alternate timer is unused (MPAL6-33).
- **Byte reads of word SFRs.** Byte reads of 0x10 and 0x18 are made, so H9 applies (MPAL6-19).

## 5. Watchdog

- **Tick kick.** The kick at 0:2271 is gated by R7c. The dispatcher and twelve bank-8 sites reload R7c, and only the tick decrements it. At 0 the tick flags byte 0x0891 bit 7 (MPAL6-28).
- **Other references** (MPAL6-29):
  - 0:4ab6, in the tick and p18 trees;
  - 0:2b38, 8:2215 and 8:24a0, at boot;
  - 8:64bc, in a task;
  - A/D high-byte reads at 0:a373 (in the tick, gated by byte 0x1550 bit 2, every 8th count), 8:2638, 8:f680 and 9:54ff.

## 6. Expander loopback

- The loopback writes 0xE4 to LSO A and waits with I = 0 for 0x64 (1:95db, 1:95dd).
- It runs only on ticks where R70 & 3 = 2. R70 is incremented on every tick before the loopback (MPAL6-30, -31).
- So in a run R70 counts tick entries, and it moves past 2 only if the loopback is answered.

## 7. V2 proof 2

- **HSO source.** p30 (and p39) with no stimulus.
- **HSI source.** p18 under H7, by count(18).
- **Timer source.** None is enabled (MPAL6-39).

## Rows for the GW README

- **§a live set.** Vectored 0-9, 17, 18, 30, 31, 33, 34, 39. Can be taken: 0-7, 17, 18, 30, 39, plus p31, p33 and p34 on the NOP at 8:24d2, behind data gates. p8 and p9 only with a 10-cylinder calibration.
- **§b.**
  - 0x08: 0x04, or 0x06 if Rc4.4, at 8:246b; `orb R8,2` at 0:ab10.
  - 0x12: 0x03FF at 8:246e.
  - 0x16: 0x8040 at 8:2472 and 8:24d4; word Re3 (0x86C0) at 8:24ce.
  - Pending clears: 8:239a, 239c, 239e.
  - First EI: 8:23d8.
  - Mask routine: 8:23da, boot 8:21f9 and task 8:2e56.
  - p17 gate: Rc4.4, set at 0:ab0b.
- **§c.**
  - Injectors: 0xA0+n (T) from R6b.
  - Software codes: 0x96, 0x97, 0x99, 0x9A, 0x9F.
  - Reserved slots: 0x00-0x12 even, 0x15, 0x17, 0x19, 0x1B (14).
  - Tick re-arm: entry + 250.
- **§d.**
  - Tick: 250. p39: 2,000.
  - Crystal: 24 MHz (INFERENCE, strong).
  - HSI mask: 0xC3. 0x1A: 0x00.
- **§e.** Tick kick 0:2271, gated by R7c.
- **§f.1.**
  - H1, H2, H3, H4, H6, H7, H8, H9 and H10 apply.
  - A new condition is needed: indexed 0x01F4 and word-direct Rf5 must be the same RAM (MPAL6-08).
- **§f.2.** See [`oracle.tsv`](./oracle.tsv).

## Open points

**Decided by the ROM, trace still to finish:**
1. **The p31, p33 and p34 gates under an idle harness** (MPAL6-24 to -27):
   - byte 0x1206 bit 7;
   - the paths to 0:26be and 9:6b21;
   - byte 0x031D, and the branches of 8:ef79 before its self re-arm.
2. **The channel range.** MPAL6-20 rests on the cylinder count 1:5c4a = 8 and the catch-up branch. A proof that no injector loop yields n = 8 or 9 under that count would make the p8/p9 must-not a FACT.

**Outside the ROM (UNKNOWN):**
3. The crystal fitted (MPAL6-13).
4. The LSI A reply (MPAL6-31).
5. The companion's registers (MPAL6-18).
6. Byte reads of 0x10 and 0x18 (MPAL6-19).

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2a (window defaults, M-rules) | odd word-direct registers go to bank-1 RAM (C4/K12) | Add a check that an indexed or indirect access to 0x0100-0x01FF and the odd word-direct register with the same word index reach the same bank-1 RAM. MPAL6's p39 reads its list pointer only that way | MPAL6-08 |
| V2e (HSO model) | the boot reservation sends 0x11, 0x13, 0x15 and 0x17 once (CDAN4, RZASA) | MPAL6 sends 0x1B, 0x19, 0x17, 0x15, 0x12 and 0x10 once without T. The model must accept a channel-0x10 (timed A/D start) command at boot with no timed-A/D set-up | MPAL6-15 |
| V2e / V2h, eec-v.md P3 | live sets of the eight traced families | MPAL6: vectored 0-9, 17, 18, 30, 31, 33, 34, 39; p8 and p9 need a 10-cylinder calibration | MPAL6-03, -20 |
| V2d crystal key, K9 | as CVAF1's delta | MPAL6 24 MHz (INFERENCE, strong), from selector 1:25a2 = 6 | MPAL6-12, -13 |
