# NGIC9: interrupts, timers and HSO, traced from the images (V2 groundwork)

**Summary**
1. Five vectors are live: 17 (INT pin, 8:ad51), 18 (HSI0, 8:2f7d), 30, 31 and 32 (HSO codes 0x16-0x18: 8:300e, 8:4c52, 8:76c9). Every other priority goes to `pushp; popp; retei` at 8:34ec. Banks 0, 1 and 9 trampoline into bank 8 with `ROMBANK 8; JUMP` (NGIC9-05 to 08).
2. Only priorities 30, 31 and 32 are enabled in a normal run. The I/O mask is only ever 0x00 or 0x02, so HSI0 (vector 18) is never taken and INT (17) only after the 0x0F00 companion chip answers (NGIC9-24, 28).
3. The tick is HSO code 0x16 in reserved manual-load slot 0, every 250 timer ticks (`ad2w Rb8,fa`). It polls the HSI FIFO itself and kicks the watchdog once every eighth body pass (NGIC9-33, 38, 40).
4. HSO use: injector pairs on HSO0-5 (slots 2-13), an HSO9 pulse from the HSI0 edge (slots 20-21), a bit stream on expander pin F, level outputs on HSO6 and HSO8, and three software interrupts. There is no timed A/D, no alternate timer and no event counter (NGIC9-53 to 66).
5. V2 proof 2 cannot pass as worded on NGIC9, because no HSI or timer interrupt is ever enabled. Bank-0 code is reached through twelve ROMBANK-0 stubs in the background task table, plus 8:AB27. One stub, 8:FCAC, runs only in a diagnostic task list chosen by a tester message. This settles eec-v.md §10 q9 (NGIC9-11, 80, 81).

Every number and address below traces to a row of [`NGIC9.tsv`](./NGIC9.tsv) (ids NGIC9-01 to NGIC9-94, plus critic rows NGIC9-c1 to -c5). The table's `verified` column records independent re-derivation from the bytes: 87 rows confirmed, 6 corrected (NGIC9-27, 30, 36, 40, 47, 59; 30, 47 and 59 in the synthesis check of 2026-11-22, which carried NGICA2Z's findings over), 1 disputed (NGIC9-11: the verifier missed the fourth task list at 8:2785). NGIC9-72 was corrected in an earlier round and was not listed in this one. The follow-up of 2026-11-22 added NGIC9-h2-1 to -h2-13 and NGIC9-h8-1 to -h8-21 and superseded NGIC9-84, -85, -c2 and -c4; the README's claim-count table has the current totals.

## Members

All nine use the same code. Banks 0 and 8 are byte-identical (sha256 prefixes 1edd26dd328c and bbfecb803969). The bank-1 tables that steer code flow are also identical (NGIC9-02, 03). Two calibration bytes change which code paths run (NGIC9-46, 68).

| Member | Bank 1 sha (survey) | Bank 9 sha (survey) | `[Rf8+6e6]` (HSI2 enabled) | `[Rfc+da]` (prio-32 path) |
|---|---|---|---|---|
| 12AF_NGIC9A5 (reference) | 52f46f0a | 33b19323 | 0 (no) | 0 (7c50) |
| 12BE_NGIC9B3 | 4b81eb80 | 21c52715 | 0 | 1 (787e) |
| 12BF_NGIC9BE | 4fb3a70f | e5c54b10 | 0 | 1 |
| 12CD_NGIC9CF | c54f3fca | 4f2c5900 | **1 (yes)** | 1 |
| 12FD_NGIC9F9 | 548999d3 | 0b46641a | 0 | 1 |
| 12VC_NGIC9V7 | 2b0adac6 | 0e04bdf3 | 0 | 1 |
| 12WD_NGIC9WG | b859d185 | f7783ffe | 0 | 0 |
| 12ZE_NGIC9Z4 | 1f5d5f55 | c0d41bd0 | **1** | 1 |
| 22AB_NGIC9AJ | f2c062d7 | aba65c61 | 0 | 0 |

Calibration values that gate interrupt, timer or HSO behaviour, and are the same in all nine: cylinder count `[Rf0+1f]` = 6; priority-31 periods `[Rf0+13e]` = 0x07D0 and `[Rf0+140]` = 0x1770; HSO9 gates `[Rf2+de4]` = 1, `[Rf2+873]` = 3, `[Rf2+de2]` = 1; `[Rf4+d82]` = 0; `[Rfe+e]` = 5; `[Rf0+65a]` = 0xFF; `[Rf0+2b]` = 0 (NGIC9-35, 41, 53, 55, 58, 59).

## Method and bank map

- **Map:** file chunks [0, 1, 8, 9], as eec-dis's loader detects (NGIC9-01). The calibration bases come from 8:2062: Rf0 = 0x2060, Rf2 = 0x26DC, Rf4 = 0x3518, Rf6 = 0x497E, Rf8 = 0x5178, Rfa = 0x58CA, Rfc = 0x5D2C, Rfe = 0x7ED6, all in data bank 1. RAM bases: R62 = 0x0680, R64 = 0x0780, R66 = 0x0880, R68 = 0x0980, R6A = 0x0A60, R6C = 0x0B4E, R6E = 0x0D94, R70 = 0x1080, R72 = 0x1180 (NGIC9-19, 88).
- **Walk:** recursive descent with the prebuilt `eec-dis`. Seeds are the reset vector, all 160 vectors, all 97 words of the background task table at 1:84b4, the bank-0 state tables at 0:3c98-0:3d1a, the priority-31 list routines (8:4E5C, 4E6A, 4E6D), the bit-stream coroutine (8:318C, 306F) and push-immediate return addresses. The walk follows ROMBANK-prefixed calls and jumps, and skips the inline argument bytes of the helpers in NGIC9-85. It reaches 28,122 instructions and 55,180 bytes of bank 8. What is left of bank 8 is 1,582 non-FF bytes in 221 gaps (NGIC9-89, 93). The follow-up corrected the bank-0 helper list: 0:42E5 takes 4 inline bytes, 0:4B0E and 0:4B13 take 2, 0:51CC takes 4, and 0:42E8 takes 6 at every reachable site (NGIC9-h2-5). With those lengths the walk also reaches 0:4BC2-0:5138, 0:51CC-0:51F8 and 0:536D-0:53AA, none of which has an SFR operand (NGIC9-h2-6, -h2-7).
- **Gaps:** every remaining bank-8 gap was byte-searched for the write encodings of the mask, pending, HSO, watchdog, A/D, edge/mode and expander registers. Outside 8:2E4D-2F7C the only hits are inline argument bytes (NGIC9-92). 8:2E4D-2F7C is a dormant HSO facility (§3, NGIC9-91).
- **Leads:** linear-sweep hits were used only as leads. Every one outside the walk was checked: all are inline data or false decodes (NGIC9-84, 86, 87).
- **Register bank:** RB is always 0. No BANK1-3 opcode and no ALT prefix occurs, so every direct reference below 0x24 is an SFR access (NGIC9-49).
- **Scripts:** scratch scripts in `/private/tmp/claude-501/ngic9/` (`walk.py`, `sfr.py`, `adtab.py`, `inittab.py`). Nothing in the emulator was built or run.

## 1. Vector tables

**Layout (NGIC9-05, 06):**
- **Bank 8:** priority p → 8:2072+3p, a plain `E7` ljmp.
- **Banks 0 and 9:** p → n:2060+5p.
- **Bank 1:** p → 1:86A4+5p.
- **Stub form:** every bank-0, 1 and 9 stub is `10 08 E7 lo hi` (`rombank 8; jump`). All 160 entries resolve to the same handler per priority.
- **Use:** only banks 8 and 0 ever execute, so the bank-1 and bank-9 tables are never fetched (NGIC9-10).

| Priority (source) | Bank 0 / 9 stub | Bank 1 stub | Bank 8 stub | Handler | Status |
|---|---|---|---|---|---|
| 0-15 (HSO 0x00-0x0F) | n:2060-n:20AB | 1:86A4-86EF | 8:2072-209F | 8:34EC | default; never enabled (mask #1 = 0) |
| 16 (HSI FIFO half) | n:20B0 | 1:86F4 | 8:20A2 | 8:34EC | default |
| **17 (INT pin)** | n:20B5 | 1:86F9 | 8:20A5 | **8:AD51** | live; enabled only after the 0x0F00 chip set-up |
| **18 (HSI0 pin)** | n:20BA | 1:86FE | 8:20A8 | **8:2F7D** | live code, never enabled |
| 19-23 | n:20BF-20D3 | 1:8703-8717 | 8:20AB-20B7 | 8:34EC | default |
| 24-29 (HSO 0x10-0x15) | n:20D8-20F1 | 1:871C-8735 | 8:20BA-20C9 | 8:34EC | default |
| **30 (HSO 0x16)** | n:20F6 | 1:873A | 8:20CC | **8:300E** | live, enabled: tick |
| **31 (HSO 0x17)** | n:20FB | 1:873F | 8:20CF | **8:4C52** | live, enabled: A/D and fast task |
| **32 (HSO 0x18)** | n:2100 | 1:8744 | 8:20D2 | **8:76C9** | live, enabled: slow task |
| 33-39 (HSO 0x19-0x1F) | n:2105-2123 | 1:8749-8767 | 8:20D5-20E7 | 8:34EC | default |

**The default handler is not a lone RETEI.** 8:34EC is `pushp; popp; retei`. All six handler targets start with PUSHP (NGIC9-07, 08). The stubs have no PUSHP of their own. The handler's PUSHP runs in the window after the ROMBANK jump, while PSW.MB still names the interrupted bank, so POPP + RETEI return to bank 0 correctly (NGIC9-09, INFERENCE).

**Live handlers**

| Prio | Handler | Services | Masks inside | Schedules next | 0x05 | Ends |
|---|---|---|---|---|---|---|
| 30 | 8:300E | Entry time → [R72+26]; `incw Rb6`; one HSO write (HSOF bit stream); the bit coroutine; lateness check; re-arm; then the tick body with I set. The tick body runs sub-rate tasks from Rb5 bits 0-3, polls the HSI FIFO, and keeps CPU-load figures (NGIC9-29 to 39) | 0x08 = 0, 0x12 = 0, 0x16 = 0x0040: only the tick can nest. A nested tick still runs the whole head (timestamps, Rb6, HSOF write, re-arm) and skips only the body, setting Rb4 bit 6 so the body reruns once (NGIC9-36) | itself: Rb8 += 0xFA, slot 0, command 0x96 (NGIC9-33) | yes: 8:3387 every 8th body pass; 8:2FB6/2FB8 per FIFO entry | 8:320C `retei` (nested tick) or 8:34EB `popp; retei` after mask restore. No ALT |
| 31 | 8:4C52 | `incw Rd4`; two immediate A/D conversions (ch 7, ch 6) and one expander read, each followed by a routine from 1:879B/1:87A6; body 50EB (NGIC9-41, 43) | 0x16 = 0x0040 (only the tick nests) | itself: [R72+2A] += 0x07D0 or 0x1770, slot 1, command 0x97 (NGIC9-42) | indirectly: 0x05 read as the A/D result (8:4D2B) | 8:4E09 `retei`. No ALT |
| 32 | 8:76C9 | Elapsed time → [R68+90]; 787E or 7C50 (by `[Rfc+da]`), then 73E5 (NGIC9-44) | 0x16 = 0x00C0 (tick and prio 31 nest) | itself: Re0 += 0x1388, slot 18, command 0x98 (NGIC9-45) | no | 8:77E9 `retei` |
| 17 | 8:AD51 | Returns at once unless R99 bit 7 is set. Otherwise it reads the 0x0F00 chip status, writes 0xFC/0xFA to 0x0F00, and may re-run the chip set-up 8:ACD7 (NGIC9-47) | no EI of its own, but its chip-read helper 8:AD3A runs `di ... ei; ret` without PUSHP, so after the first read (8:AD6E) it runs with I set and can be nested (NGIC9-47) | none | no | 8:AE70 `retei` |
| 18 | 8:2F7D | If IOS b2 is set, the HSI FIFO loop, the same body as the polled entry 8:2F88 (NGIC9-48) | tick-body masks (scall 3210) | none | yes (clrb R5 per entry) | through 8:34B5 |

## 2. Interrupt enable

**Mask and pending writes** (all walked writers; the linear sweep agrees, NGIC9-87):

| Register | Site | Value | Condition |
|---|---|---|---|
| 0x08 I/O mask (byte) | 8:2553 (in 2502), 8:AD1D | [R6C+12] (0x0B60) = 0x00, or 0x02 if R99 bit 7 | R99 bit 7 is set only at 8:AD18, after the 0x0F00 chip answers 0x02 to command 0x54 and 0x10 to command 0x50; the RAM clear and a failed answer clear it (NGIC9-21, 22) |
| 0x08 | 8:3227, 8:4C66, 8:76DC | 0x00 | handler entry |
| 0x08 | 8:34DE, 8:4DF9, 8:77D9 | restore of the copy saved at 8:3214, 8:4C5A, 8:76D0 | handler exit |
| 0x12 HSO mask #1 (word) | 8:2557; 8:3224, 8:4C68, 8:76DE | 0x0000 | always (NGIC9-25) |
| 0x16 HSO mask #2 (word) | 8:255B | 0x01C0 | boot and every background pass (NGIC9-26) |
| 0x16 | 8:3220, 8:4C6A / 8:76E0 | 0x0040 / 0x00C0 | inside the tick body and prio 31 / inside prio 32 |
| 0x09, 0x10, 0x14 pending | 8:2167, 8:2169, 8:216B | cleared | boot only. No software pending is ever set (NGIC9-17, 86) |

**Where the masks are written.** Routine 8:2502 writes the masks under PUSHP/DI. It runs once at boot (8:2176) and again at the end of every background list pass, through task 8:2639 → 8:275C. So a mask change made by the chip set-up takes effect on the next pass (NGIC9-19, 20).

**EI/DI on the boot path** (NGIC9-27):
- 8:2001 DI.
- 8:20EA DI, at the start of init.
- 8:254E DI, inside PUSHP/POPP; the POPP keeps I clear.
- One momentary EI. Routine 8:F2C7 starts `pushp; di` and its only exit is 8:F3AD `ei; popp; ret`. Init calls it at 8:2302, 2311, 2373, 240A and 242B, and 8:2302 is on every path. So an EI runs on every boot, and the POPP right after it restores I = 0.
- When F2C7 runs at boot, no interrupt can be pending (INFERENCE): the pending registers were cleared at 8:2167, the I/O mask is 0 (R99 bit 7 is clear after the RAM clear), and the only unmasked sources, codes 0x16-0x18, are not armed until 8:24DF.
- 8:24FA is the first EI that leaves I set, at the end of init. By then every HSO slot is armed (tick at timer+0x14, prio 31 at timer+0x14, prio 32 at timer+0x1388; NGIC9-34, 45).
- Two other EIs near init do not run. 8:4C45 sits in wait loop 4C40, but 8:2250 skips the call at 8:2255 because `[Rf4+d82]` = 0 in all nine. 8:F9FB in routine F9C7 is skipped because 8:2178 sets R80 bit 7 and 8:F9E1 jumps past it.

**Enabled in a normal run** (NGIC9-24, 28):
- Priorities 30, 31 and 32 are always enabled.
- Priority 17 is enabled only after the 0x0F00 companion chip answers.
- Nothing else. I/O mask bits 0, 2, 3, 4, 5, 6 and 7 are never set.

## 3. HSO

All writes to 0x0D in reachable code (NGIC9-29 to 62, 91, 92):

| Purpose | Site | Mode / slot | Time | Command(s) | Decode |
|---|---|---|---|---|---|
| Periodic tick (software interrupt) | 8:3237 | manual, slot 0, reserved | Rb8 (+0xFA per tick) | 0x96 | T 1, master timer, S 0, code 0x16 → prio 30 |
| Prio 31 task | 8:4E4B | manual, slot 1, reserved | [R72+2A] (+0x07D0 or +0x1770) | 0x97 | T 1, code 0x17 → prio 31 |
| Prio 32 task | 8:77F8 | manual, slot 18, reserved | Re0 (+0x1388) | 0x98 | T 1, code 0x18 → prio 32 |
| Injectors (INFERENCE, NGIC9-54) | 8:2858 (routines 2830/283C) | manual, slots 2-13 (on 2,4,...,12; off 3,5,...,13), reserved | Rc0 (edge time + 0x0F; end = + pulse width + [R64+D0]) | on 0x20-0x25, off 0x00-0x05 | channels HSO0-5, S 1 then S 0, no T. Table 8:286B allows HSO0-7 (slots 2-17), but every loop stops at `[Rf0+1f]` = 6 |
| HSO9 pulse from the HSI0 edge (spark output, INFERENCE, NGIC9-56) | 8:3670, 8:369F | manual, slots 20 and 21, reserved | edge time + [R6C+C0]; end + [R6C+C2] | 0x29, then 0x09 | HSO9 high then low. Runs only when `[Rf2+de4]` ≠ 0, `[Rf2+873]` = 3, `[Rf2+de2]` ≠ 0 (all true in all nine) and RAM R77.3, R80.5 allow it |
| Bit stream on expander pin F | 8:302A (in prio 30) | auto | Rb8 + 0x14 | [R68+D8] (0x0958) ∈ {0x2F, 0x0F}; 0x00 on every tick until Rb6 reaches 250 (NGIC9-30) | HSOF high/low, one bit per tick, no T. Suppressed (dummy writes to R0) while [R6C+3A] bit 4 is set, which the bank-0 self-test sets (NGIC9-31, 32) |
| HSO8 pulse | 8:38EC, 8:38F7 | auto, waits while IOS b0 | timer + 10, then + R4E | 0x28, 0x08 | HSO8 high then low |
| HSO6 level | 8:C200/C20E; 8:2A34/2A76 | auto | timer + 10; timer + 3 | 0x26 / 0x06 | HSO6 high/low; polarity R7B.0 XOR `[Rf0+2b]` (= 0) at C1F8 |
| Output set-low | 8:4C4D (routine 4C40) | auto, waits while IOS b0 | timer + 3 | R24: 0x0C from 8:2252 (skipped, `[Rf4+d82]` = 0); 0x2C or 0x0C (HSOC high or low) from task 8:BEEA at 8:BF86/8:BF90; from bank 0 0:41D1 the list 1:8498 → 0x07, 0x0C, 0x00-0x05 | pins low, no T |
| Bank-0 output test | 0:4280, 0:428D (helper 0:4258) | auto | timer + 3, then 12,500 ticks later | 0x20\|ch then 0x00\|ch, ch ∈ {06, 06, 07, 0C, 00, 01, 02, 03, 04, 05} | pins high then low |
| Event-driven outputs (dormant) | 8:2E98, 8:2F31, 8:2F3F, 8:2F4E, 8:2F5A, 8:2F68, 8:2F77 | auto | Rc0 (+2, +4, +7, +9, +11) | descriptor byte [Rcc+3] (+2, +4) | never runs: its dispatcher 8:2964 fires only when RAM 0x07B5 is non-zero, and that byte is cleared at init and written only inside the facility (NGIC9-91, INFERENCE) |

**Software interrupts:** only codes 0x16, 0x17 and 0x18 are used. No command sets bit 6, so the alternate timer is never used. None uses codes 0x10 (timed A/D start), 0x11 (alternate-timer reset) or 0x12-0x15 (counters) (NGIC9-61, 66).

**Manual-load sequence.** Every manual-load write follows the same steps (NGIC9-62):
1. Wait for IOS b7 to clear.
2. 0x1F = 0x40|slot; 0x1B = 0x80 (reserve).
3. Time to 0x0E, command to 0x0D.
4. 0x1F = 0xC0|slot.
5. Wait for IOS b7 to clear.
6. 0x1F = 0; 0x1B = 0.

Slots reserved this way: 0, 1, 2-13, 18, 20 and 21. Auto-load commands use the remaining free slots.

**Other HSO registers:**
- 0x1C/0x1D are never read as a CAM time; the byte reads of 0x1D are LSI D.
- HSO output state 0x18 is read once, at 8:BC2B (NGIC9-70).

## 4. Timers, HSI and A/D

- **Master timer.** Fourteen paired reads `ldb Rx,R13; ldw Ry,R6; cmpb Rx,R13; jne` confirm the high byte at 0x13 (for example 8:263D, 8:2F8D, 8:3652). 77 bank-8 sites read the low word 0x06 (NGIC9-64, 93).
- **Alternate timer:** unused (NGIC9-66).
- **HSI edge/mode 0x1A:** written 0x00 at 8:2550, on every call of 2502; never read (NGIC9-67).
- **HSI enable mask 0x0C** (NGIC9-68):
  - Starts at 0xFF.
  - Bit 2 (HSI2) is cleared unless `[Rf8+6e6]` = 1, which is true only in 12CD and 12ZE.
  - Bit 4 (HSI4) is cleared while R9E bit 7 is set; the tick body also edits bit 4.
- **HSI FIFO** (NGIC9-18, 38, 39):
  - Flushed at boot (8:216D).
  - In a run it is polled from the tick body: 8:3259, 8:3272, 8:27B6 and 8:2956 call 8:2F88.
  - The service reads time word 0x0E first, then status byte 0x0D, which pops the FIFO.
  - It dispatches on the pins that changed: b0 → 3536 (PIP-style edge, also schedules HSO9), b1 → 3AE2, b2 → 3503, b3 → 392D, b4 → 39A8, b5 → F9B8, b6 → 3AD2, b7 → 3A90.
- **HSI sample register 0x0B:** read at 8:24BC and 8:2E1E (NGIC9-69).
- **A/D** (NGIC9-65):
  - Immediate only: channel to 0x04 (8:4BBF background, 8:4C90/4D3B prio 31).
  - Done flag: IOS b3.
  - Result: 0x04 & 0xF0 and 0x05.
  - The timed A/D is unused: no reference to 0x07 or 0x0F, and no HSO code 0x10.
- **Tick period** (NGIC9-71, 72):
  - 250 timer ticks = 8,000 states: 1.60 / 1.33 / 1.20 / 1.00 ms at 15 / 18 / 20 / 24 MHz.
  - Other periods: prio 31 every 2,000 or 6,000 ticks; prio 32 every 5,000; bank-0 output-test step 12,500.
  - Sources: 250 at 8:31EE; 2,000 and 6,000 from cal words 1:219E/1:21A0 (all nine); 5,000 at 8:7748; 12,500 at 0:4206.
  - Within 15-24 MHz, all five are whole milliseconds together only at 24 MHz (1, 8, 24, 20, 50 ms). Any crystal that divides 24 MHz, such as 12 MHz, would also do this.
  - Single periods are round at other crystals: 5,000 = 32 ms and 12,500 = 80 ms at 15 MHz; 6,000 = 32 ms at 18 MHz; 5,000 = 24 ms and 12,500 = 60 ms at 20 MHz.
  - So the set leans towards 24 MHz but is not proof, and HWREF caps the 8065 at 20 MHz. io-timing §1.3.1 keeps NGIC9 at 15-20 MHz (INFERENCE). This run does not settle it.

## 5. Watchdog (0x05)

| Site | Context | Form |
|---|---|---|
| 8:2105 | init RAM clear (boot, DI) | `incb R5` per byte |
| 8:34F3 | boot routine 34EF (called at 8:2184) | `incb R5` |
| 8:3387 | tick body (prio 30), only when Rb5 bits 0-2 = 0: once per 8 body passes = 64,000 states. This is the only scheduled kick; the HSI FIFO service adds more whenever it drains data. Nested ticks collapse into one rerun, so with overruns more than 8 ticks can pass per kick (NGIC9-40) | `incb R5` |
| 8:2FB6, 8:2FB8 | HSI FIFO service, on every 2F88 call (tick body polls at 3259, 3272, 27B6, 2956; vector 18 if it were enabled) | `clrb R5` twice per entry |
| 8:F3B8 | wait loop of up to 5,000 ticks | `incb R5` |
| 8:4BD4, 8:4D2B | A/D-result reads (background task 4BB1; prio 31) | `ldb Rx,R5`: by HWREF's byte-reference rule this also kicks (NGIC9-74, INFERENCE) |
| 0:44E1 | bank-0 RAM test (DI) | `incb R5` |
| 0:4512, 4529, 4539, 4550 | bank-0 checksum, every word | `ldb R5,ff` |

Prio 17, 31 and 32 do not touch 0x05 directly (NGIC9-73).

## 6. I/O expander at boot (§3.4)

- **Configuration writes** (8:21A0-21E9, routine 4E17). Each call writes LSO A with bit 7 set, then LSO D, C and B, then LSO A with bit 7 clear (NGIC9-75):
  - First call: A = 0xEE then 0x6E, B = 0x24.
  - Second call: A = 0xE8 then 0x68, B = 0xBE, C = 0x5D, D = 0x00.
  - Third call: A = 0xE9 then 0x69, B = 0x3F, C = 0x5D, D = 0x00.
- **Loopback** (8:21F3-2212). Write LSO A = 0xE5, read LSI D, C, B and A, and repeat until (LSI A & 0x7F) = 0x65 (NGIC9-76).
- **Handshake poll.** Write a select byte | 0x40 to LSO A, then loop while (LSI A & 0xE0) = 0x40, in task 4BB1 and in prio 31. This matches the 0xE0/0x40 constants in eec-v.md §3.4 (NGIC9-77).
- **LSO port 0x02.** Written from the shadow byte RA2 at seven sites (NGIC9-78).

## 7. V2 proof 2 for this strategy

- **HSO source:** priority 30 (HSO code 0x16; vector n:204C → stub → 8:300E). Observables (NGIC9-79):
  - word **Rb6** (0x00B6) rises by 1 on every entry (8:301B);
  - byte **Rb5** (0x00B5) rises by 1 on every tick body (8:3322);
  - word **Rd4** rises by 1 per priority-31 entry (8:4C6E). This is a second HSO source, code 0x17, vector n:204E → 8:4C52.
- **HSI or timer source:** none. NGIC9 never enables an HSI or timer interrupt (NGIC9-24, 80). The HSI FIFO is polled inside the priority-30 interrupt. The matching observable is FIFO service from inside priority 30: byte reads of 0x0D at 8:2FAD, with R9F tracking the HSI pin state. A correct V2 emulator must *not* take vector 18 for this strategy.
- **The one non-HSO source:** INT (priority 17, 8:AD51). It is enabled only if a model of the 0x0F00 chip answers the 8:ACD7 handshake. Observable: R99 bit 7, then I/O mask 0x08 = 0x02.

## 8. Contradictions and corrections

| Document | Statement | NGIC9 evidence |
|---|---|---|
| eec-v.md §5, V2 proof 2 | "interrupts taken from at least one HSO source and one HSI or timer source" | NGIC9 never enables HSI or timer interrupts; the proof needs a per-strategy form, for example "HSI FIFO serviced" (NGIC9-80, 81) |
| eec-v.md K5 and §10 q9 | "How bank 0 code is called is UNKNOWN (INFERENCE: computed calls)" | Settled: twelve `rombank 0; call` stubs at 8:FC8E-FCD0 in the bank-1 task table, plus 8:AB27 in task 8:AA96. 8:FCAC (→ 0:32AA) sits only in the fourth list (0xBC), which runs after a diagnostic message (service byte 0xB1, word 0x8102). The checksum 0:450C is state 0 of the bank-0 table 0:3C98, reached from task 8:FCB8 (NGIC9-11, 12) |
| tables.md §5b | "typical stub = PUSHP + ROMBANK/JUMP into shared ISR body + POPP/RETEI" | NGIC9's stubs are `ROMBANK 8; JUMP` only; the PUSHP is the handler's first instruction (NGIC9-82) |
| io-timing.md §1.3.1 | column "Periodic tick ISR (HSO code 0x16, kicks the watchdog)" | The NGIC9 tick kicks only on every eighth body pass (8:3387), plus twice per HSI entry (NGIC9-83) |
| eec-v.md §3.3 P6 (HSO CAM) | HSO CAM modelled as 30 command slots with reservation | No contradiction, but V2 must model reserved slots and manual-load writes: NGIC9 keeps 18 slots reserved from boot (NGIC9-62) |

Also for the emulator (not contradictions):
- The bank-0 RAM test moves SP to 0x0054 and 0x0D14 under DI (NGIC9-50).
- R11 goes 0x81 → 0x11 after the first calibration lookup (NGIC9-51).
- The background scheduler hangs on purpose (DI loop at 8:2635) if its list index reaches 0xC2. It never does: every list ends with task 8:2639, which resets the index to 0x00, 0x5C, 0x84 or 0xBC (NGIC9-11, 14, 15).
- **Four task lists** (NGIC9-11). 8:27AC picks the next list start:
  - 0x00: the default list; the only one with tasks 8:AA96 (so 8:AB27) and 8:FCBE.
  - 0x5C: when R98 bit 4 or bit 1 is set (bank-0 code 0:38B9, 0:3999).
  - 0x84: when [R6C+3C] bit 3 is set (0:3901, 0:3AC9); the only list with 8:FCC4, FCCA and FCD0.
  - 0xBC (8:2785): tasks FCA0, FCAC, 2639. Chosen when [R6E+B0] bit 7 is set, R7D bit 7 or R76 bit 0 is set, [R6C+24] = 0x8102 and [R6C+2C] ≥ 3. [R6C+24] is set by 0:3077, the handler for service byte 0xB1 in the bank-0 diagnostic table at 1:844A. 0:32AA then writes 0xAA to 0x0F1F, calls the address the message supplied ([R6C+1E]), and clears 0x0F1F. Whether a tester sends this is outside the ROM.
  - The walk did not follow the two computed calls on this path (0:2339, 0:27D5). The code they reach, 0:2797-0:321E, has no SFR write and no 0x0Fxx reference in a linear sweep, so no finding above changes.

## Open points

1. **0x0F00 chip.** What the companion chip at 0x0F00/0x0F01 is (EBC or SCP controller?) and what it returns. It decides whether INT (priority 17) is ever enabled. The status is outside the ROM: UNKNOWN.
2. **Expander responses.** What the expander returns to the loopback and the 0xE0/0x40 handshake: UNKNOWN, as in eec-v.md §10 q1.
3. **Crystal.** It is still open. Within 15-24 MHz, NGIC9's periods are all round together only at 24 MHz, above HWREF's limit. Tracing the RPM constant (candidates 8:E2F8 `0x000D9038 / [Rf0+3ba]`, 8:A59D `0x1B206 / R3C`) to the PIP period could settle it (NGIC9-94). Update 2026-11-22: the same code holds two time constants that NGICA2Z.md traces, `8:E926 divw R40,7a12` (31,250 ticks, split 128 × 8) and `8:52F9 ml2w R24,431b` (2^32 × 4.0 µs). Both assume a 4 µs tick, i.e. 24 MHz (INFERENCE, strong; NGICA2Z-66, -67). The conflict with HWREF's 20 MHz limit stays open until a module is measured.
4. **Bank-0 helper 0:42E8.** It takes 6 inline bytes at all 28 reachable sites, and 0:42E5 takes 4 at its 26. R86 bit 6 is set only by 0:42E5 and inside task routine 0:4BA1. 0:513B always clears it before the next 0:42E8 call. With bit 6 clear on entry, the walk has no overlapping decodes. The one exception is the SKIP at 0:43DD: its skipped byte 0:43DE is still decoded, which is harmless. If bit 6 were set on entry, 10 sites would take 4 bytes. That base case (NGIC9-h2-8) is INFERENCE. The SFR-looking hits at 0:3D9F-0:3F93, 0:473D and 0:4BB2/4BBE were inline bytes. No finding above changes (NGIC9-h2-1 to -h2-13).
5. **First-ticks command.** Every tick writes HSO command 0x00 (HSO0 low) from the cleared [R68+D8] (0x0958) until Rb6 reaches 250, unless [R6C+3A] bit 4 is set. Confirm in V2 that this does not cut across the HSO0 injector slots (NGIC9-30).

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- All four banks, all nine members: every vector resolves to the handlers above (NGIC9-c1).
- **p31 period: 6,000 ticks, then 2,000.** Byte 0x0D44 bit 2 is set at 0:21cd on every pass of task 0:2128 while byte 0x0B77 <= cal 1:809D (0x30). 0x0B77 is a software timer in the RAM timer list 1:87B6 (task 8:E908): it starts at 0 and gains 1 per 31,250 ticks, so the period changes to 2,000 ticks about 1,531,250 ticks after reset (NGIC9-c2, -h8-12). The other run-time writers are 0:2797, the self-test warm restart 8:20f7 and service 0x36, all behind the companion (NGIC9-h8-1 to -3, -h8-10, -h8-15, -h8-16).
- The tick's HSO write is suppressed only by 0x0B88 bit 4, which only bank-0 self-test state 0 sets (NGIC9-c3).
- Open point 4 narrowed: calls to 0:42E5 take 4 inline bytes, and calls to 0:42E8 take 6 at every reachable site; the base case is INFERENCE (NGIC9-h2-2, -h2-4, -h2-8, -h2-10; NGIC9-c4 is superseded).
- No 0x1C or 0x1E reference (NGIC9-c5).

## Follow-up traces (2026-11-22)

Rows NGIC9-h2-1 to -h2-13 and NGIC9-h8-1 to -h8-21. See the README's follow-up section.

- **0:42E8 lengths** (open point 4 above). 54 bank-0 calls: 28 to 0:42E8, all 6 bytes, and 26 to 0:42E5, all 4 bytes, in task routine 0:4BA1. Every 0:42E5 result goes to 0:513B, which clears R86 bit 6 at 0:51C3 on every path. R86 bit 6 has 83 walked writers, not three: 0:4BA1 holds 39 `orb R86,40` and 40 `an2b R86,bf` (NGIC9-h2-4). The base case, bit 6 clear on entry to bank 0, is INFERENCE because some bank-8 pointer stores are not yet bounded away from 0x0086 (NGIC9-h2-8, -h2-12). Bank-0 pointer stores are all bounded (NGIC9-h2-11).
- **Host-driven edges** (outside the ROM). The diagnostic message index at 0:2320 has no range check; index 185 would really run the 0:4BB2 `ad3w R6` word write. The 0:22FB/0:2313 receive fill has no length bound. 0:32BA calls an address the tester supplies (NGIC9-h2-13).
- **Byte 0x0B77 and the p31 period.** Writers: the RAM clear 8:20f7 (reset, and the self-test warm restart 0:5262 -> 8:24fc -> 8:20ea), the timer list (8:e9da, +1 per 31,250 ticks, saturating), 0:2797 (0 on every companion message whose first byte is 0) and 0:2fe6 (service 0x36, any value). All but the timer list need R99 bit 7. So in a plain run p31 is 6,000 ticks for about 1,531,250 ticks, then 2,000 for the rest of the run (NGIC9-h8-1 to -h8-14). With the companion, the tester can bring back the 6,000 phase by a first-byte-0 message, a service-0x31 self-test ending in the warm restart (a partial phase only, depending on the master timer then), a 0x34/0x36 write, or a wrap after download mode (task list 0xBC), which freezes the timer list (NGIC9-h8-15 to -h8-21).
- **0x0D44 writers.** Bit 2 is decided only at 0:21D5. The other stores change bits 3-7 only: 0:2253, 0:27f4 (service 0x13), 0:2f43 (0x34), 0:3038 (0x3F), 0:306e (0xB0), 0:328c, 8:2781 and 8:278e (NGIC9-h8-18).
