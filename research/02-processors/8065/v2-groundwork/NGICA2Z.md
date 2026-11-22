# NGICA2Z: interrupts, timers and HSO, traced from the image (V2 groundwork)

**Summary**
1. NGICA2Z is NGIC9's code with one 12-byte change in the prio-31 path (8:6622). Its interrupt, timer and HSO code is the same as NGIC9A5's, and the differences come from three calibration cells (NGICA2Z-06 to 10).
2. Five vectors have their own handler: 17 (INT pin, 8:ad5d), 18 (HSI0, 8:2f7d), 30, 31 and 32 (HSO codes 0x16-0x18: 8:300e, 8:4c52, 8:76d5). Every other priority goes to `pushp; popp; retei` at 8:34ec. Prio 18 can never fire (NGICA2Z-12 to 15).
3. Only prio 30-32 are enabled in a normal run. The I/O mask is only ever 0x00 or 0x02, so HSI0 is never taken, and INT only after the 0x0f00 companion answers a probe (NGICA2Z-37 to 42).
4. The tick is HSO code 0x16 in reserved slot 0 every 250 ticks. It polls the HSI FIFO and kicks the watchdog every eighth tick. HSO also drives six injectors, an HSO9 spark pulse, HSO6/HSO8/HSOC outputs and a bit stream on HSOF. There is no timed A/D, alternate timer or event counter (NGICA2Z-19, 21, 45-54, 70).
5. V2 proof 2 cannot pass as worded: no HSI or timer interrupt is ever enabled. The image's own time constants assume a 4 µs tick, i.e. 24 MHz, above HWREF's 20 MHz limit (NGICA2Z-66 to 68, 77).

Every number and address below traces to a row of [`NGICA2Z.tsv`](./NGICA2Z.tsv) (ids NGICA2Z-01 to NGICA2Z-88, plus critic rows NGICA2Z-c1 to -c3, and follow-up rows NGICA2Z-h2-1, -h8-1 and -h8-2 of 2026-11-22, which supersede NGICA2Z-c2). Its `verified` column records the independent byte check: before the follow-up of 2026-11-22 (the README's claim-count table has the current totals), 79 rows confirmed, 9 corrected (07, 15, 33, 36, 52, 55, 56, 80, 84; 07, 36 and 56 were re-corrected in the synthesis check of 2026-11-22, because the RAM addresses had been computed with unsigned displacements). The sibling note [`NGIC9.md`](./NGIC9.md) covers the same code from NGIC9A5. This note checks it against NGICA2Z and records where they differ (NGICA2Z-83).

## Members

| Member | Size | sha256 (start) | Bank map | Role |
|---|---|---|---|---|
| 22VA_NGICA2Z (dedicated LPG, AU Falcon ute) | 262,144 | cab1a16ffc75 | [0, 1, 8, 9] | the only member |
| 12AF_NGIC9A5 (comparison) | 262,144 | 5c265c415a0c | [0, 1, 8, 9] | NGIC9 reference |

**Code against NGIC9A5** (NGICA2Z-02, 06 to 08):
- **Walked code:** identical except 8:6622-8:6636 in NGICA2Z (21 bytes) against 8:6622-8:662a in NGIC9A5 (9 bytes).
- **Shift:** every NGICA2Z code address from 8:6637 up is NGIC9A5 + 0xC. So prio 17 is 8:ad5d here and 8:ad51 there, and prio 32 is 8:76d5 here and 8:76c9 there (NGICA2Z-16).
- **The change:** a window test on R42 now depends on the sign of word [R72+94] (0x1114). It sits in the prio-31 path, under the expander callback 8:4e6d (NGICA2Z-07).
- **SFR accesses:** the address-normalised lists (350 rows each) are identical.

**Calibration cells that steer this code** (NGICA2Z-09, 10):

| Cell (bank 1) | NGICA2Z | NGIC9A5 | Effect |
|---|---|---|---|
| `[Rf4+d82]` (1:429a) | 1 | 0 | HSO6 tick path on, 8:f4d7 path off, HSOC boot write, extra checks in task 8:bef6 (NGICA2Z-51, 52) |
| `[Rfc+da]` (1:5e06) | 1 | 0 | prio 32 calls 8:788a instead of 8:7c50; no SFR effect (NGICA2Z-32) |
| `[Rf0+3a]` (1:209a) | 0x9c40 | 0x5dc0 | threshold in the HSO6 background logic 8:c1e9 |
| `[Rf4+d86]`, `[Rf4+d88]` (1:429e, 1:42a0) | 0, 0 | 0x00c8, 0x3200 | times used by task 8:bef6 and 8:f4c5 |
| all others listed in NGICA2Z-09 | same | same | cylinders 6, prio-31 periods 0x07d0/0x1770, tick check 0x00fa, HSI2 off |

## Method and bank map

- **Map:** four 64 KB banks in file order [0, 1, 8, 9]. eec-dis detects this from the boot stub, the bank-1 header and the VID in bank 9, and the code checksum sums to 0 (NGICA2Z-01).
- **Bases:** 8:2502 copies the calibration bases from 8:2062: Rf0 = 0x2060, Rf2 = 0x26dc, Rf4 = 0x3518, Rf8 = 0x5178, Rfc = 0x5d2c, Rfe = 0x7ed6, all in data bank 1. RAM bases: R62 = 0x0680, R68 = 0x0980, R6c = 0x0b4e, R6e = 0x0d94, R72 = 0x1180 (NGICA2Z-11).
- **Walk:** recursive descent with the prebuilt `eec-dis`. Seeds:
  - the reset vector, and the six handler targets found by resolving all 160 vector entries;
  - the 97 background tasks at 1:84b4;
  - the bank-0 state table 0:3c98;
  - the 18 diagnostic services at 1:844a;
  - the prio-31 callbacks;
  - the EBC callback 8:ae7d;
  - the coroutine start 8:318c;
  - push-immediate return addresses.
- **Walk result:** it follows ROMBANK-prefixed calls and skips inline argument bytes (NGICA2Z-04). It reaches 17,511 bank-8 and 3,799 bank-0 instructions, and none in banks 1 or 9 (NGICA2Z-03).
- **Coverage and leads** (NGICA2Z-57, 84):
  - Unwalked: 1,691 non-FF bank-8 bytes in 223 gaps and 1,937 non-FF bank-0 bytes in 227 gaps. An independent walk with more seeds left 1,575 and 1,805, so the counts depend on the walker.
  - Every gap was decoded at three alignments and searched for SFR writes. The hits are inline argument bytes, table bytes, or the dormant block 8:2e4d-8:2f7c.
  - Two exceptions are real code, and neither changes the findings. The unreferenced block 8:558c-8:564d reads the timer (8:5597) and writes only RAM; 8:558a `sjmp 565a` means nothing falls into it. Routine 0:32c4 writes 0x11. Nothing in any bank points to it. Diagnostic service 0xb1 stores request bytes 5 and 6 at [0x0b6c] (0:30b6), and 0:32aa-0:32bc and 0:2214-0:223d jump to that word (`push R38; ret`). So 0:32c4 runs only if a tester sends its address (INFERENCE).
- **Register bank:** always 0. No BANK1-3 opcode or ALT prefix occurs, so every direct reference below 0x24 is an SFR access (NGICA2Z-05).
- **Scripts:** `/private/tmp/claude-501/ngica2z/` (`walk.py`, `ana.py`, `ea.py`, `mk_tsv.py`). Nothing in the emulator was built or run.

## 1. Vector tables

**Layout** (NGICA2Z-12, 13):
- **Bank 8:** priority p → 8:2072+3p, a plain `E7` ljmp.
- **Banks 0 and 9:** p → n:2060+5p.
- **Bank 1:** p → 1:86a4+5p.
- **Stub form:** every bank-0, 1 and 9 stub is `10 08 e7 lo hi` (`rombank 8; jump`) to the same bank-8 target as bank 8. The full per-priority stub list is NGICA2Z-88.

| Priority (source) | Bank 0 / 9 stub | Bank 1 stub | Bank 8 stub | Handler | Status |
|---|---|---|---|---|---|
| 0-16 | n:2060-n:20b0 | 1:86a4-1:86f4 | 8:2072-8:20a2 | 8:34ec | default, never enabled |
| **17 (INT pin)** | n:20b5 | 1:86f9 | 8:20a5 | **8:ad5d** | own handler; enabled only after the companion probe |
| **18 (HSI0 pin)** | n:20ba | 1:86fe | 8:20a8 | **8:2f7d** | own handler, never enabled: 0x08 bit 2 is never set |
| 19-29 | n:20bf-n:20f1 | 1:8703-1:8735 | 8:20ab-8:20c9 | 8:34ec | default |
| **30 (HSO 0x16)** | n:20f6 | 1:873a | 8:20cc | **8:300e** | live, enabled: tick |
| **31 (HSO 0x17)** | n:20fb | 1:873f | 8:20cf | **8:4c52** | live, enabled: A/D and expander task |
| **32 (HSO 0x18)** | n:2100 | 1:8744 | 8:20d2 | **8:76d5** | live, enabled: slow task |
| 33-39 | n:2105-n:2123 | 1:8749-1:8767 | 8:20d5-8:20e7 | 8:34ec | default |

**Notes on the table:**
- **Default handler:** 8:34ec is `f2 f3 f1` (`pushp; popp; retei`), not a lone RETEI (NGICA2Z-14).
- **PUSHP placement:** all five own handlers start with PUSHP. The stubs have none.
- **Return to bank 0:** bank-0 tasks run with interrupts enabled. An interrupt there returns to bank 0 only if PSW.MB still names bank 0 when the handler's PUSHP runs, one instruction after the ROMBANK jump (eec-v.md M1; NGICA2Z-17, INFERENCE).
- **Banks 1 and 9:** these tables are never fetched, because no code runs in those banks.

**Own handlers**

| Prio | Handler | Services | Masks inside | Schedules next | 0x05 | Ends |
|---|---|---|---|---|---|---|
| 30 | 8:300e | Entry time → 0x11a6; `incw Rb6`; one HSO write at Rb8+0x14 with command [0x0958] (the HSOF bit); two writes to 0x1f00; the coroutine step; re-arm; then the tick body with I set: HSI poll, injector scheduler, sub-rate work by Rb5 bits 0-2 (NGICA2Z-18 to 23) | body: 0x08 = 0, 0x12 = 0, 0x16 = 0x0040; a nested tick only sets Rb4 bit 6 (NGICA2Z-20) | itself: Rb8 += 0xfa, slot 0, command 0x96 (NGICA2Z-19) | 8:3387 every eighth tick; 8:2fb6/8:2fb8 per FIFO entry | 8:320c `retei` (nested) or 8:34eb after mask restore |
| 31 | 8:4c52 | `incw Rd4`; immediate A/D ch 7 → 0x0640 and ch 6 → 0x063e; expander read → 0x063c; callbacks 8:4e5c, 8:4e6a, 8:4e6d (NGICA2Z-25 to 27) | 0x08 = 0, 0x12 = 0, 0x16 = 0x0040; EI at 8:4c88 | itself: +2,000 or +6,000 ticks, slot 1, command 0x97 (NGICA2Z-28) | reads 0x05 as the A/D high byte (8:4d2b) | 8:4e09 `retei` |
| 32 | 8:76d5 | Re2 = timer; elapsed time; 8:788a (`[Rfc+da]` = 1) (NGICA2Z-30, 32) | 0x16 = 0x00c0; EI at 8:770c | itself: Re0 += 0x1388, slot 0x12, command 0x98 (NGICA2Z-31) | no | 8:77f5 `retei` |
| 17 | 8:ad5d | Returns at once unless R99 bit 7. Otherwise it reads the companion at 0x0f00/0x0f01 and may call the receive callback 8:ae7d from 1:821e. On some companion status values it re-runs the probe (8:ad97 → 8:ace3) (NGICA2Z-33) | the probe's success path reloads 0x08 from [0x0b60] (8:ad29), then EI; helper 8:ad46 runs DI … EI, so the handler runs with I set after the first read | none | no | 8:ae7c `retei` |
| 18 | 8:2f7d | If IOS b2, the HSI FIFO service 8:2f88. Never entered as an interrupt; 8:2f88 runs only as a polled call from the tick body (8:3259, 8:3272, 8:27b6, 8:2956) (NGICA2Z-15, 34, 35) | as prio 30 (scall 3210) | none | clrb R5 per entry | through 8:34b5 → 8:34eb |

## 2. Interrupt enable

| Register | Site | Value | Condition |
|---|---|---|---|
| 0x09, 0x10, 0x14 pending | 8:2167, 8:2169, 8:216b | cleared | in init 8:20ea: at reset (8:2613) and on the tester-driven software restart 0:5262; no handler writes them (NGICA2Z-36) |
| 0x08 I/O mask (byte) | 8:2553 (in 8:2502), 8:ad29 | [0x0b60] = 0x00, or 0x02 if R99 bit 7 | R99 bit 7 is set only at 8:ad24, when the companion probe 8:ace3 reads 0x02 from register 0x54 and 0x10 from register 0x50; otherwise 8:ad30 clears it (NGICA2Z-37, 40) |
| 0x08 | 8:3227, 8:4c66, 8:76e8 | 0x00 | handler entry |
| 0x08 | 8:34de, 8:4df9, 8:77e5 | saved copy | handler exit (NGICA2Z-39) |
| 0x12 HSO mask #1 (word) | 8:2557, 8:3224, 8:4c68, 8:76ea | 0x0000 | always (NGICA2Z-41) |
| 0x16 HSO mask #2 (word) | 8:255b | 0x01c0 | boot and every background pass |
| 0x16 | 8:3220, 8:4c6a / 8:76ec | 0x0040 / 0x00c0 | tick body and prio 31 / prio 32 |

**Where and when.**
- **The routine:** 8:2502 writes the masks under PUSHP/DI. It runs at boot (8:2176) and at the end of every background pass, through task 8:2639 at 8:275c. A mask change after the companion probe therefore lands on the next pass (NGICA2Z-38).
- **The probe:** it is called from bank 0 (0:212f, 0:2189, in task 0:2128 via 8:fc9a) and from prio 17 (8:ad97). On success it reloads 0x08 at 8:ad29, but from the old [0x0b60], so the new value 0x02 takes effect at the next 8:2502 pass.
- **Software restart:** task 0:3616 (via 8:fcc4) jumps to 0:5262 when one of its checks 0:3682, 0:36bd, 0:3703 returns carry. Each check can do so only while a flag set by a diagnostic routine start is set (service 0x31, routines 0x81, 0x82, 0x83), so the restart is tester-driven. It runs DI, routine 0:419e (HSO7, HSOC, HSO0-5 low), and all of init 8:20ea again: pending clear, FIFO drain, mask setup, HSOC boot write and slot re-arm, up to the EI at 8:24fa inside PUSHP/POPP. Then EI at 0:5273 and re-entry at 8:2616 (NGICA2Z-36).

**DI and EI on the boot path** (NGICA2Z-43, 44):
- DI at 8:2001 and 8:20ea.
- The first EI that leaves I set is 8:24fa. By then the tick (8:24df), prio 31 (8:24eb) and prio 32 (8:24f3) slots are armed.
- The EI at 8:f3b9 sits inside PUSHP/POPP.
- The EI at 8:fa07 is skipped at boot: 8:2178 sets R80 bit 7 and 8:f9ed jumps over it.
- Routine 8:4c40 can open a one-interrupt window (`ei; sjmp; di`) while IOS b0 shows the CAM full (INFERENCE).

**Enabled in a normal run** (NGICA2Z-42):
- Prio 30, 31 and 32 are always enabled.
- Prio 17 is enabled only once the 0x0f00 companion answers.
- Nothing else is ever unmasked: no HSO-pin, HSI, A/D or alternate-timer interrupt.

## 3. HSO

All writes to 0x0d in reachable code (NGICA2Z-18, 19, 23, 28, 31, 45 to 57):

| Purpose | Site | Mode / slot | Time | Command(s) | Decode |
|---|---|---|---|---|---|
| Tick (software interrupt) | 8:3237 | manual, slot 0, reserved | Rb8, +0xfa per tick | 0x96 | T 1, master timer, code 0x16 → prio 30 |
| Prio-31 task | 8:4e4b | manual, slot 1, reserved | [R72+2a], +2,000 or +6,000 | 0x97 | T 1, code 0x17 → prio 31 |
| Prio-32 task | 8:7804 | manual, slot 0x12, reserved | Re0, +0x1388 | 0x98 | T 1, code 0x18 → prio 32 |
| Injectors (INFERENCE) | 8:2858 (8:2830 / 8:283c) | manual, slots 2-13, reserved | start and end times per cylinder | 0x20-0x25 then 0x00-0x05 | HSO0-5 high then low, no T. The tables allow channels 0-7, but the loop stops at `[Rf0+1f]` = 6 |
| Spark pulse (INFERENCE) | 8:3670, 8:369f | manual, slots 0x14 and 0x15, reserved | HSI0 edge-based Rc0, end + [R6c+c2] | 0x29 then 0x09 | HSO9 high then low, from the HSI0 pin routine 8:3536 |
| HSO8 pulse | 8:38ec, 8:38f7 | auto | timer + 10, then + R4e | 0x28, 0x08 | HSO8 high then low, same routine |
| HSO6 level | 8:2a34 / 8:2a76 (tick, needs `[Rf4+d82]` ≠ 0); 8:c20c / 8:c21a (background); 8:f4d7 via 8:4c40 (needs `[Rf4+d82]` = 0, so not here) | auto | timer + 3 or + 10 | 0x26 / 0x06 | HSO6 high / low |
| HSOC level (expander pin C) | 8:4c4d (8:4c40), called with R24 = 0x0c at boot (8:2252), 0x2c / 0x0c from task 8:bef6 (8:bf92 / 8:bf9c) and 0x0c from routine 0:419e (0:41d1); also written straight by the bank-0 test helper 0:4258 | auto | timer + 3 | 0x0c, 0x2c | HSOC low / high (NGICA2Z-52) |
| HSOF bit stream (INFERENCE) | 8:302a (in prio 30) | auto | Rb8 + 0x14 | [0x0958] = 0x2f or 0x0f; 0x00 (HSO0 low) for the first 250 ticks after reset, until Rb6 reaches 250 or R9e bit 5 is set | one bit per tick, no T. Suppressed (writes to R0) while self-test flag 0x0b88 bit 4 is set (NGICA2Z-23, 24) |
| Bank-0 output test (self-test only) | 0:4280, 0:428d (helper 0:4258) | auto | timer + 3 | 0x20\|ch then ch, ch ∈ {06, 06, 07, 0c, 00-05} | (NGICA2Z-55, 56) |
| Bank-0 all-low routine 0:419e | 0:41d1 → 8:4c40 | auto | timer + 3 | list 1:8498 = 07, 0c, 00-05, each sent as ch + 0 | HSO7, HSOC, HSO0-5 low; runs from the self-test (0:3fcd) and the tester-driven software restart (0:5268) (NGICA2Z-52, 55) |
| Dormant event chain | 8:2e98, 8:2f31 … (8:2e4d-8:2f7c) | auto | Rc0 + 0 … 0xb | descriptor bytes | never runs: needs RAM 0x07b5 ≠ 0, written only inside it (NGICA2Z-57, INFERENCE) |

**General rules:**
- **Without a tester:** the commands sent are those of the rows from the tick down to the HSOF bit stream, less the bank-0 HSOC senders. Everything in bank 0 (0:419e, 0:4258) runs only in the self-test or the tester-driven restart (NGICA2Z-36, 52).
- **Codes:** only 0x16, 0x17 and 0x18 raise interrupts. No command sets bit 6, so the alternate timer is never used. No command uses codes 0x10-0x15 (timed A/D, timer reset, counters) or 0x19-0x1f (NGICA2Z-53).
- **Manual-load sequence** (NGICA2Z-45):
  1. Wait for IOS b7 to clear.
  2. 0x1f = 0x40|slot; 0x1b = 0x80 (reserve).
  3. Time to 0x0e, command to 0x0d.
  4. 0x1f = 0xc0|slot.
  5. Wait for IOS b7 to clear.
  6. 0x1f = 0; 0x1b = 0.
- **Reserved slots:** 0, 1, 0x12 and 2-13 from boot; 0x14 and 0x15 from the first HSO9 pulse (NGICA2Z-54).
- **Read-back registers:** 0x1e (last slot used) and word 0x1c (time/count read) are never accessed. 0x18 (output state) is read once, at 8:bc37.

**Coroutine for the HSOF bit** (NGICA2Z-23):
- It resumes with `push [R68+d2]; ret` (0x0952) at 8:306b and yields with `pop [R68+d2]` at 8:31ac.
- It writes 0x0958 at 8:31bd: 0x2f or 0x0f, by R5c bit 0 XOR `[Rf0+65a]` (= 0xff).
- Its start, 8:318c, is a stored pointer. That is why a plain walk misses it.
- It runs only once Rb6 ≥ `[Rf0+65e]` (250) or R9e bit 5 is set (8:304a-8:3054). Until then [0x0958] keeps its reset value 0, so each of the first 250 ticks sends command 0x00, HSO0 low, on an injector channel (NGICA2Z-23).

## 4. Timers, HSI and A/D

- **Master timer:** read as 24 bits with `ldb Rx,R13; ldw Ry,R6; cmpb Rx,R13; jne`, for example at 8:263d and 8:2f8d. There are 31 byte reads of 0x13 and 84 word reads of 0x06 (NGICA2Z-58).
- **Alternate timer:** unused (NGICA2Z-59).
- **HSI edge/mode 0x1a:** written with 0 at 8:2550 on every 8:2502 pass; never read (NGICA2Z-60).
- **HSI mask 0x0c** (NGICA2Z-61):
  - It starts at 0xff.
  - Bit 2 is cleared because `[Rf8+6e6]` = 0.
  - Bit 4 is cleared while R9e bit 7 is set, and the tick body edits it at 8:329a, 8:3319 and 8:331f.
  - Result: 0xfb or 0xeb.
- **HSI FIFO** (NGICA2Z-21, 35, 62):
  - Init 8:20ea drains it by reading 0x0d alone until IOS b2 clears (8:216d-8:2174), at reset and on the software restart (NGICA2Z-80).
  - In a run it is polled from the tick body (8:3259, 8:3272), the injector scheduler (8:27b6) and the record loop 8:294f (8:2956), all through 8:2f88.
  - Service order: time word 0x0e, then data byte 0x0d.
  - Dispatch: b0 → 8:3536, b1 → 8:3ae2, b2 → 8:3503, b3 → 8:392d, b4 → 8:39a8, b5 → 8:f9c4, b6 → 8:3ad2, b7 → 8:3a90.
  - 0x0b (HSI sample) is read at 8:24bc and 8:2e1e.
- **A/D** (NGICA2Z-26, 63, 64):
  - Immediate only: channel byte to 0x04, done flag IOS b3, result (0x04 & 0xf0) and byte 0x05.
  - The background task 8:4bb1 converts channels 0, 1, 2, 3, 5, 8, 9, 10, 12, 13, 15 and 11, and retries when prio 31 has taken the converter.
  - Prio 31 converts channels 7 and 6.
  - There is no access to 0x07, 0x0f, IOS b6 or HSO code 0x10.
- **Periods** (NGICA2Z-65): tick 250 ticks = 8,000 states; prio 31 every 2,000 or 6,000 ticks; prio 32 every 5,000. Background-pass time is measured in units of 250 ticks (timer delta × 256 / 0xfa00).
- **Time base** (NGICA2Z-66, 67):
  - 8:e918-8:e93d divides the 24-bit timer delta × 128 by 0x7a12 (31,250). It then counts 128 of those units and 8 of those, giving periods of 31,250 and 250,000 ticks.
  - 8:52f9 multiplies a timer delta by 0x431b (17,179 = 2^32 × 4.0 µs). 0x4316 does the same at 8:50b2, 8:601a, 8:6d14 and 0:4b33.
  - Both assume a 4.000 µs tick, i.e. 24 MHz at 96 clocks per tick (INFERENCE, strong).

| Crystal | Tick (250) | Prio 31 (2,000 / 6,000) | Prio 32 (5,000) | 250,000 ticks |
|---|---|---|---|---|
| 15 MHz | 1.6 ms | 12.8 / 38.4 ms | 32 ms | 1.6 s |
| 18 MHz | 1.333 ms | 10.67 / 32 ms | 26.67 ms | 1.333 s |
| 20 MHz | 1.2 ms | 9.6 / 28.8 ms | 24 ms | 1.2 s |
| 24 MHz | 1 ms | 8 / 24 ms | 20 ms | 1 s |

## 5. Watchdog (0x05)

| Site | Context | Form |
|---|---|---|
| 8:2105 | boot RAM clear | `incb R5` |
| 8:34f3 | boot (8:34ef, called at 8:2184) | `incb R5` |
| 8:f3c4 | boot wait routine (path through 8:f2d3) | `incb R5` |
| 8:3387 | tick body, only when Rb5 bits 0-2 are 0: every 8 ticks = 2,000 ticks = 64,000 states | `incb R5` |
| 8:2fb6, 8:2fb8 | HSI FIFO service (tick poll; prio 18 if it were enabled) | `clrb R5` twice per entry |
| 8:4bd4, 8:4d2b | A/D result high byte (background task 8:4bb1; prio 31) | `ldb Rx,R5`: a byte reference, so it also services the watchdog by HWREF's rule |
| 0:44e1; 0:4512, 0:4529, 0:4539, 0:4550 | bank-0 RAM test and checksum loops: self-test only | `incb R5`; `ldb R5,ff` |

Prio 17 and prio 32 never reference 0x05 (NGICA2Z-69).

**Margin:** the tick's kick period, 64,000 states, is inside the 122,880-state minimum window. Without prio 30 only the background A/D read would service it (NGICA2Z-70).

**Reset cause:** at reset, 8:25ee reads 0x1b bit 6. A watchdog reset increments word 0x0404; any other reset increments word 0x0402 and byte 0x040a (NGICA2Z-71).

## 6. I/O expander at boot (§3.4)

- **Bank select and expansion:** 8:20eb sets 0x11 = 0x81 and 8:20ee sets IOS bit 4. Helper 8:46b6 later moves 0x11 to the caller's bank and back to 0x11 (8:46c3, 8:46d2) (NGICA2Z-72).
- **Configuration writes** (8:21a0-8:21e9): routine 8:4e17 writes LSO A (bit 7 set), D, C and B, then LSO A with bit 7 toggled. The values come from 1:8179, 1:817b, 1:817d, 1:817f and `[Rf0+64b..64e]` (NGICA2Z-73).
- **Loopback** (8:21f3-8:2212): write LSO A = 0xe5, read LSI D, C, B and A, and repeat until (LSI A & 0x7f) = 0x65.
- **Handshake poll:** write select | 0x40 to LSO A, then loop while (LSI A & 0xe0) = 0x40 (1:8181, 1:8183, 1:8185). It runs in task 8:4bb1 for selects 0x08, 0x09 and 0x0b, and in prio 31 for select 0x02. This matches the 0xE0/0x40 constants of eec-v.md §3.4 (NGICA2Z-27, 74).
- **Other sites** (NGICA2Z-75):
  - LSI D/C/B/A are read at 8:d172-8:d17b.
  - LSO A/D/C/B are written from the HSI0 routine (8:3901-8:3913).
  - LSO port byte 0x02 is written at 8:2b43, 8:2b92 and 8:2c39 (tick) and at 8:f5d4, 8:f5d9, 8:f709 and 8:f970 (background).

## 7. V2 proof 2 for this strategy

- **HSO source:** prio 30 (HSO code 0x16; vector 8:204c → stub 8:20cc → 8:300e). Observables (NGICA2Z-76):
  - word Rb6 rises by 1 on every entry (8:301b);
  - Rb8 rises by 0xfa per entry (8:31ee);
  - byte Rb5 rises by 1 per tick-body pass (8:3322).
- **A second HSO source:** prio 31, with word Rd4 rising by 1 per entry (8:4c6e). It also writes fresh A/D results to 0x0640 and 0x063e; channels 7 and 6 are converted nowhere else.
- **HSI or timer source:** none can be met by an interrupt (NGICA2Z-77).
  - No HSI, A/D or alternate-timer interrupt is ever unmasked, and a correct V2 emulator must *not* take prio 18.
  - HSI is drained by polling inside prio 30. Observables: byte reads of 0x0d at 8:2fad, R9f tracking the pin state, and R7f bit 0 (8:3005).
- **The one non-HSO interrupt:** INT (prio 17). It needs a model of the 0x0f00 companion that passes the 8:ace3 probe. Observable: R99 bit 7 (8:ad24), then 0x08 = 0x02.

## 8. Contradictions and corrections

| Document | Statement | NGICA2Z evidence |
|---|---|---|
| eec-v.md §5, V2 proof 2 | "interrupts taken from at least one HSO source and one HSI or timer source" | No HSI or timer interrupt is ever enabled; the proof needs a per-strategy form, such as "HSI FIFO serviced from the tick" (NGICA2Z-42, 77) |
| eec-v.md §5, V2 proof 3 | the NGIC9 checksum 0:450C runs in the emulator | The checksum runs only in the bank-0 self-test. That starts only on diagnostic service 0x31 with routine id 0x81, in a session where [0x0b79] is not 0 or 2; the service sets 0x0d42 bit 7, and 0:388f then also needs R7d bit 7 (0:2db3 → 0:2e13 → 0:3896 → 0:38c6 → 0:3d28; FACT, NGICA2Z-56). A plain run will not reach it (NGICA2Z-79, INFERENCE) |
| eec-v.md K5 and §10 q9 | "How bank 0 code is called is UNKNOWN" | Settled: 12 `rombank 0; call` stubs at 8:fc9a-8:fcdc in the background task table, plus 8:ab33 (NGICA2Z-78) |
| io-timing.md §1.3.1 and C21 | NGIC9: "none found" for a ticks-per-second constant; crystal 15-20 MHz | 0x7a12 with the 128 × 8 split gives 250,000 ticks per period, and 0x431b scales ticks to 2^-16 s. Both assume a 4 µs tick, i.e. 24 MHz, which conflicts with HWREF's 20 MHz maximum (NGICA2Z-66 to 68). Not resolved here |
| io-timing.md §1.3.1 | column "Periodic tick ISR (HSO code 0x16, kicks the watchdog)" | The tick kicks only every eighth tick (8:3387), plus twice per FIFO entry (NGICA2Z-69) |
| NGIC9.md §1 and §3 | prio 17 "runs with I clear"; HSOC only as a skipped 0x0c; HSOF 0x00 "on the very first tick" | Helper 8:ad46 executes EI. Task 8:bef6 sends 0x2c / 0x0c in both images. The HSOF command stays 0x00 for the first 250 ticks, not one, because the coroutine waits for Rb6 ≥ 250 (NGICA2Z-23, 33, 52, 83). Reconciled 2026-11-22: NGIC9.md and its rows NGIC9-30, 47 and 59 now say the same |

**Also for the emulator** (not contradictions):
- **Lone data reads of the HSI FIFO:** init 8:20ea reads 0x0d alone until IOS b2 clears (8:216d-8:2174). This matches io-timing.md §2.3, where the data read pops. V2 must make a lone 0x0d read pop and clear IOS b2 when the FIFO empties. Otherwise the loop, which has no 0x05 reference, ends in a watchdog reset. At reset the FIFO is empty, so the loop runs zero times; on the tester-driven software restart entries may be queued. Whether the next entry loads without a time read is a silicon question (NGICA2Z-80, INFERENCE).
- **Writes to 0x1f00:** the tick and the FIFO service each write word 0 twice to external 0x1f00. The end-of-pass task writes it 16 times and writes 0x0f to 0x1fff. What sits there is UNKNOWN (NGICA2Z-22, 87).
- **RAM hook:** task 8:f9d3 calls code in external RAM at 0x1f1c when the byte there is 0xf2 (NGICA2Z-81).
- **Diagnostic timer reads:** diagnostic service 0x27 (0:29fd) reads the master timer (0:2a14, 0:2a24) (NGICA2Z-82).

## Open points

1. **The 0x0f00 companion:** what it is and what it returns. That decides whether INT (prio 17) is ever enabled. It is outside the ROM: UNKNOWN (NGICA2Z-85).
2. **Expander responses** to the loopback and the 0xE0/0x40 handshake: UNKNOWN, as in eec-v.md §10 q1 (NGICA2Z-86).
3. **Crystal:** the ROM's constants point to 24 MHz, and HWREF caps the 8065 at 20 MHz. A measured AU-Falcon module would settle it.
4. **Device at 0x1f00/0x1fff and code at 0x1f1c:** UNKNOWN; it may be RAM or a strobe (NGICA2Z-87).
5. **Bank-0 inline helpers:** the walk's choice of 6 bytes for 0:42e8 is right at every reachable site, on the same base case as NGIC9-h2-8 (R86 bit 6 clear on entry to bank 0, INFERENCE). 0:42e5 takes 4 (NGICA2Z-h2-1). None changes the findings above.
6. **First 250 ticks:** each sends HSO command 0x00 (HSO0 low) from the cleared [0x0958] while the HSOF coroutine waits for Rb6 ≥ 250. V2 should check that this does not cut across the HSO0 injector events in reserved slots 2 and 3 (NGICA2Z-23).

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- All four banks: every vector resolves to the handlers above (NGICA2Z-c1).
- p31 period: 6,000 ticks for about the first 1,531,250 ticks after reset, then 2,000, by the same code at 0:21c2-21d5 (stub 8:fc9a) and the same timer list (NGICA2Z-c2, -h8-1). The other run-time writers of 0x0B77 are 0:2797, the self-test warm restart 8:20f7 and service 0x36, all behind the companion, as in NGIC9 (NGIC9-h8-1 to -3, -h8-10, -h8-15, -h8-16; NGICA2Z-h8-2).
- No 0x1C or 0x1E reference (NGICA2Z-c3).

## Follow-up traces (2026-11-22)

Rows NGICA2Z-h2-1, -h8-1 and -h8-2. See NGIC9.md's follow-up section and the README's.

- Bank 0 differs from NGIC9A5 in 19 bytes, all rombank-8 call offsets raised by 0xC. The corrected walk gives the same 54 helper sites and lengths (0:42e8 6 bytes, 0:42e5 4 bytes) and the same 83 R86 writers (NGICA2Z-h2-1).
- The 0x0B77 writers, the R99 bit 7 gate, the warm restart 0:363a -> 0:5262 -> 8:24fc -> 8:20ea, the service-0x31 self-test gate and download mode (list 0xBC = fcac, fcb8, 2639) are as in NGIC9. NGICA2Z sites: stub 8:fcac -> 0:22e1, R99 bit 7 set at 8:ad24, timer-list store 8:e9e6, 0:3616 stub 8:fcc4 (NGICA2Z-h8-1, -h8-2).
