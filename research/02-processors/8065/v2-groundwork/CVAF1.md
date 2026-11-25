# CVAF1: interrupts, timers and HSO, traced from the images

V2-R item 1, 2026-11-25. Static only: the groundwork walker over a prebuilt `eec-dis`, byte reads and `python3 -I` scripts (`tools/v2r-fam-a/` in this folder). No emulator build or run. Labels as in GW: FACT (bank:addr with bytes, or a byte compare), INFERENCE (with the reason), UNKNOWN (only facts outside the ROM). Every claim is a row of [`CVAF1.tsv`](./CVAF1.tsv). No independent verifier has re-derived the rows yet, so every `verified` value is `follow-up`.

**Summary.**
1. CVAF1 has RZASA's interrupt design: handlers in bank 0, a task scheduler on the ALT stack, p31-34 as task switches that end in RET, a one-NOP window that opens HSO mask #2, a tick kick gated by a counter the dispatcher reloads, and a 0xE4 / 0x64 expander loopback in every tick (CVAF1-51).
2. Live vectors: p0-7, 9, 17, 18, 30, 31, 32, 33, 34, 39. Every other priority goes to the `pushp; popp; retei` stub 1:ac0d (CVAF1-05, -07).
3. Masks: I/O 0x04 (0x06 after the companion probe), HSO #1 0x02FF, HSO #2 0x8040, opened to 0x87C0 for the NOP at 8:2df0 (CVAF1-20, -26).
4. Taken in an idle run: p30 every 250 ticks, p39 every 2,000, p32 from the periodic list. p9 is unmasked but never raised. p31 and p34 are never armed. p33 has three arm sites behind data gates and is not asserted (CVAF1-16, -31, -34 to -38).
5. The tick period comes from one of three calibration tables, chosen by byte 1:273e. Each table gives a 1 ms tick at one crystal (18, 21 or 24 MHz). CVAF1 picks the 24 MHz table (CVAF1-15 to -17).

## Members

| Member | Path (under `research/09-calibrations/CVAF1/roms/`) | Catch code | Notes |
|---|---|---|---|
| DNL0 | `DNL0_256k.bin` | DNL0 | reference for addresses |
| BNQ0 | `Drosos_Stock.bin` | BNQ0 | automatic; 676 bank-1 bytes differ from DNL0 |
| MEZ0 | `Stock_Read_Cesar.bin` | MEZ0 | 13 bank-1 bytes differ from DNL0 |

- All three load as four 64 KB chunks in file order [0, 1, 8, 9] (CVAF1-01).
- Banks 0 and 8 are identical in the three, and bank 9 is identical below the VID block. So the walks are identical: 52,710 instructions, one stop (a call into RAM at 8:f80c) (CVAF1-02).
- Every bank-1 constant used below is the same in all three (and in JCOL) (CVAF1-03).

**Method.**
- The walker is the groundwork one (`v2-groundwork/tools/ptrstores.py`, imported unchanged; config in `tools/v2r-fam-a/walk.py`), seeded from reset, the 160 vector words, the task lists, the copy table and three dispatch tables, with 13 inline-argument callees (CVAF1-04).
- `tools/v2r-fam-a/sfr.py` lists every walked reference to 0x02-0x1F. An odd word-direct operand is bank-1 RAM (Table 6-6), not an SFR. Short-index displacements are signed (`[Rd6+a7]` with Rd6 = 0x0480 is 0x0427).
- The RAM bases are loaded at 8:23dc-8:2410: Rd2 0x0280, Rd4 0x0380, Rd6 0x0480, Re4 0x1280, Re6 0x1380.

## 1. Vector tables

| Prio | Source | Handler | Ends | Claims |
|---|---|---|---|---|
| 0-7 | HSO 0x00-0x07 | 0:4b35, 4b3a, 4b40, 4b46, 4b4c, 4b52, 4b58, 4b5e → `scall 4999` | `popp; retei` 0:4b70 | CVAF1-08 |
| 9 | HSO 0x09 | 0:2feb → 0:2f88 (writes 0x29 / 0x09) | via 0:2a1d | CVAF1-13, -31 |
| 17 | INT pin | 0:5462, gated by Ra4 bit 5 | `popp; retei` 0:558f | CVAF1-23 |
| 18 | HSI0 | 0:21b7 | `popp; retei` 0:21b5 when the FIFO is empty, else via 0:2a1d | CVAF1-12 |
| 30 | HSO 0x16 | 0:2272 (tick) | via 0:2a1d on odd R64 | CVAF1-14, -46 |
| 31-34 | HSO 0x17-0x1A | 0:20ff, 0:2119, 0:2133, 0:214d | `popp; ret` (no RETEI) | CVAF1-09 |
| 39 | HSO 0x1F | 0:2167 | `popp; retei` 0:21aa | CVAF1-10 |
| others | | 1:ac0d `pushp; popp; retei` | | CVAF1-07 |

- **Stubs.** Bank 0 uses plain jumps. Banks 1, 8 and 9 use `rombank 0; jump`. Default priorities use `rombank 1; jump ac0d` (CVAF1-06).
- **Shared exit.** 0:2a1d runs under DI: four `bank0; stw R0,[R0+1f00]`, then `popp; popp; retei` (CVAF1-13).
- **Task switches.** p31-34 save ASP in 0x02F4 and load their list from 0x02F6, 0x02F8, 0x02FA or 0x02FC. They set word R39 to 0x8040 (CVAF1-09). R35, R37 and R39 are odd word-direct registers, i.e. bank-1 RAM 0x0134, 0x0136 and 0x0138.
- **p39.** p39 defers if a p31-34 list is running (counting overruns in R37). Otherwise it switches ASP to the periodic list, whose pointer is word 0x02F0, seeded from 1:a89a (CVAF1-10, -11).

## 2. Interrupt enable

| Register | Writes | Gate | Claims |
|---|---|---|---|
| 0x08 I/O mask | 8:2476: 0x04; 8:247c: 0x06 if Ra4 bit 5; 0:55e1: `orb 2` | Ra4 bit 5 = the companion probe passed | CVAF1-20, -22 |
| 0x12 HSO mask #1 | 8:247f: 0x02FF | none | CVAF1-20 |
| 0x16 HSO mask #2 | 8:2483, 8:2df2: 0x8040; 8:2dec: word R39 (0x87C0 or 0x8040) | dispatcher NOP only | CVAF1-20, -26 |
| 0x09, 0x10, 0x14 pending | 8:2398, 8:239a, 8:239c: cleared once at boot | — | CVAF1-18, -25 |

- **Mask routine.** 8:23da runs at boot and on every main pass, from task 8:2fee (CVAF1-20).
- **Probe.** The values are RZASA's: register 0x54 = 2 and register 0x50 = 0x10 (CVAF1-22).
- **Boot.** EI comes at 8:23d8, after the first 0x96 is armed at timer + 3 (CVAF1-18).
- **Window.** 8:2def `ei`, 8:2df0 `nop`, 8:2df1 `di`. 0x87C0 adds p31, p32, p33 and p34 to p30 and p39 for that one NOP. The end-of-list task 8:2f23 re-opens it for the next pass (CVAF1-26, -27).
- **Nesting.** Only p17 can be nested, for one instruction, through the probe's EI at 0:55e4 (CVAF1-48).
- **Odd word-direct writes** to R9 (0:473b) and Rd (0:469d) are bank-1 RAM (CVAF1-25). A model that sends them to the SFRs would write the pending register and the HSO command.

## 3. HSO

| Command | Sites | Use | Claims |
|---|---|---|---|
| slot number (0x00-0x0E even, 0x11, 0x13, 0x15, 0x17) | 8:21d5 | boot reservation, once, no T | CVAF1-19 |
| 0x96 | 8:23b4, 0:227d | tick, every 250 ticks from entry | CVAF1-14, -16 |
| 0x9F | 8:2eb7, 0:21a7 | p39, every 2,000 ticks | CVAF1-10 |
| 0x98 | 9:53a5 | p32, from periodic-list task 8:fa23, at timer + 5,755 | CVAF1-34 |
| 0x99 | 0:2960, 9:53f4, 9:92c8 | p33, behind data gates | CVAF1-36 |
| 0x89 | 0:2f50 | never: behind [1:4778] = 0 | CVAF1-31 |
| 0xA0 + n | 0:4983, 0:498f (from R60) | injector-type start, raises p0-7 | CVAF1-29, -30 |
| 0x20 + n / n | 0:4ce9, 8:6b68 / 0:4856, 0:4a60, 0:4d17, 8:6afd, 9:36ed | start without T / close | CVAF1-29 |
| 0x29 or 0x2A, then 0x09 or 0x0A | 0:2bc6, 0:2bcb, 0:2bf7, 0:2bfc (slots 0x15 / 0x17) | ignition-type pulse (INFERENCE) | CVAF1-33 |
| 0x28 / 0x08 | 0:23e0 / 0:23f1 (tick), 0:390d, 0:3811, 0:3885, 0:392d | HSO8, no T | CVAF1-32 |

- No 0x97 or 0x9A is written, so p31 and p34 are never armed (CVAF1-38).
- No command sets the timer-select bit (CVAF1-39).

## 4. Timers, HSI and A/D

- **Master timer.** Never written. 24-bit reads use the 0x13/0x06/0x13 retry (CVAF1-40).
- **Periods.** Rce comes from the selector 1:273e = 6, giving table 1:a9ac. From it, tick 250, p39 2,000 and HSO8 250 ticks (CVAF1-15, -16).
- **Crystal (INFERENCE, strong).** The three tables are 1 ms ticks at 18, 21 and 24 MHz, so CVAF1 runs at 24 MHz, as NGIC9 does (CVAF1-17).
- **HSI.**
  - Mask 0x0C is 0xC1 and mode 0x1A is 0, rewritten on every pass (CVAF1-21).
  - The boot flush reads data only (CVAF1-18).
  - The tick polls the FIFO through p18's drain (CVAF1-47).
- **A/D.** Immediate only. No timed A/D. The alternate timer is unused (CVAF1-41).
- **Byte reads of word SFRs.** Byte reads of 0x10 and 0x18 are made, so H9 applies (CVAF1-42).

## 5. Watchdog

| Kind | Sites | Context |
|---|---|---|
| `incb R5` | 0:229c | tick, only while R77 survives `djnz` |
| `incb R5` | 0:48b0 | injector routine in the tick and p18 trees |
| `incb R5` | 0:2a3e, 8:24b1 | boot |
| `incb R5` | 8:770f | task 8:7335 |
| byte reads of 0x05 | 0:c556 (tick, when byte 0x0427 bit 5 is set, every 8th count), 0:dc16, 0:dc5c, 8:2f68 | A/D high byte |

- R77 is reloaded with 0xFF by the dispatcher on every pass, and only the tick decrements it.
- At 0 the tick flags byte 0x07D9 bit 7 and stops kicking (CVAF1-43, -44).

## 6. Expander loopback

- Every tick writes 0xE4 to LSO A and loops with I = 0 until LSI A reads 0x64 (1:923f, 1:9241). No tick path skips the loop.
- H1, or the H3 rule, answers it. The echo model hangs the first tick (CVAF1-45).
- R64 counts completed ticks after the loop (CVAF1-46).

## 7. V2 proof 2

- **HSO source.** p30 (and p39) with no stimulus.
- **HSI source.** p18 under H7, by count(18).
- **Timer source.** None is enabled (CVAF1-50).

## Rows for the GW README

- **§a live set.** Vectored handlers 0-7, 9, 17, 18, 30-34, 39. Can actually be taken: 0-7, 17, 18, 30, 32, 33, 39. p9 never. p31 and p34 never armed. p32 and p33 only on the NOP at 8:2df0.
- **§b.**
  - 0x08: 0x04 at 8:2476; 0x06 at 8:247c if Ra4.5; `orb R8,2` at 0:55e1.
  - 0x12: 0x02FF at 8:247f.
  - 0x16: 0x8040 at 8:2483 and 8:2df2; word R39 (0x87C0) at 8:2dec.
  - Pending clears: 8:2398, 239a, 239c.
  - First EI: 8:23d8.
  - Mask routine: 8:23da, boot 8:21f6 and task 8:2fee.
  - p17 gate: Ra4.5, set at 0:55dc.
- **§c.**
  - Injectors: 0xA0+n (T) from R60; 0x20+n; close n.
  - T on starts: always.
  - HSO8: 0x28 / 0x08, no T.
  - HSO9: 0x29 / 0x09 in slots 0x15 / 0x17; 0x89 never.
  - Software codes: 0x96 tick, 0x9F, 0x98, 0x99. No 0x97 or 0x9A.
  - Tick re-arm: entry + [Rce+26] = 250.
  - Reserved slots: 0x00-0x0E even, 0x11, 0x13, 0x15, 0x17 (12).
- **§d.**
  - Tick: 250 from entry. p39: 2,000.
  - Crystal: 24 MHz (INFERENCE, strong).
  - HSI mask: 0xC1. 0x1A: 0x00.
  - FIFO service: p18 and the tick (0:2401).
  - Byte reads of word SFRs: 0x10 and 0x18.
- **§e.**
  - Tick kick: 0:229c, gated by R77.
  - Other ISR-context references: 0:48b0, 0:c556.
  - Background: 8:770f, 0:dc16, 0:dc5c, 8:2f68.
  - Boot: 0:2a3e, 8:24b1.
- **§f.1.**
  - H1, H2, H3, H4, H6 (0xE002), H7, H8, H9 and H10 apply.
  - An H12-like condition may be needed once the p33 gates are traced (open point 1).
- **§f.2.**
  - Must with no stimulus: p30, gaps of 250 plus entry latency; p39, gaps of about 2,000 plus the handler's run time; p32 (INFERENCE). Every p31-34 entry stacks 8:2df1.
  - Must with a stimulus: p18 with H7; p0-7 with injector pulses; p17 after the probe.
  - Must never: every default priority, p8, p9, p31, p34.
  - p30 observable: R64 +1 per completed tick (0:24a4, needs H1). R77 below 0xFF shows only that the tick was entered.
  - HSI observable: count(18), or 0:21b7 with the 0x2A1D push.
  - The assertion rows are in [`oracle.tsv`](./oracle.tsv).

## Open points

**Decided by the ROM, trace still to finish (not UNKNOWN):**
1. **p33's three arm sites under an idle harness** (CVAF1-36, -37).
   - 0x0481 below 0x80 at 9:53cd. It is derived by 9:527c from words 0x046A and 0x049C.
   - R48 bit 0 and byte 0x047E below 0x80 at 0:2939. That byte comes from data-bank-1 RAM 0xF118-0xF123.
   - The HSI-tree site 9:92c8.
2. **How the periodic list 1:a7f2 is consumed** across p39 entries (control words 0x2F07 / 0x2EBC). This fixes the p32 gap (CVAF1-35).
3. **Data-bank-1 RAM at 0xF000-0xF4FF.** CVAF1 reads and writes it in the tick and HSI trees (CVAF1-52). The boot clear and the D8 counts are V2-R item 3.

**Outside the ROM (UNKNOWN):**
4. The crystal fitted. The ROM's selector says 24 MHz (CVAF1-17), against HWREF's 20 MHz maximum.
5. The LSI A reply to the tick loopback (CVAF1-45).
6. The 0x0F00 companion's registers 0x54 and 0x50 (CVAF1-22).
7. What a byte read of 0x10 or 0x18 returns (CVAF1-42).
8. Whether reserved CAM slots fire again on a timer wrap (CVAF1-19).

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2d (crystal key), K9 in eec-v.md | K9 gives crystals for the eight traced families; NGIC9 24 MHz is the only 24 MHz one | Add CVAF1, JCOL and MPAL6 at 24 MHz (INFERENCE, strong). Say the timebase table is chosen by a calibration selector (CVAF1 1:273e, MPAL6 1:25a2: 2 = 18 MHz, 4 = 21 MHz, 6 = 24 MHz), so the crystal key's default for these families is 24 MHz and the selector value is the evidence | CVAF1-15 to -17, MPAL6-12, -13 |
| V2-R item 1 follow-up for RZASA (README §d) | RZASA's period table is chosen by "cylinder byte [Rf4+4] = 8" (RZASA-47) | Re-check whether RZASA's selector is the same three-table clock selector CVAF1 uses (first words 0x5B8D / 0x6ACF / 0x7A12). If it is, RZASA's crystal row changes from "open" to the table chosen | CVAF1-17 |
| V2e / V2h (proof 2, §f.2) | rows for the eight traced families | Add the CVAF1 rows of `oracle.tsv`. p33 stays "count not asserted" until open point 1 is traced | CVAF1-34 to -38 |
| eec-v.md §3.3 P3 live sets | the eight traced families | CVAF1: vectored 0-7, 9, 17, 18, 30-34, 39; taken 0-7, 17, 18, 30, 32, 33, 39 | CVAF1-05, -31, -38 |
| V2a, M3 (data-bank-1 RAM) | RZASA alone named as using 0xF000-0xF4FF as RAM | CVAF1 uses data-bank-1 0xF000-0xF1xx as RAM in the tick and HSI trees; item 3 must count it | CVAF1-52 |
