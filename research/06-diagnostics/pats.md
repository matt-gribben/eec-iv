# PATS in the public EEC-V images

**Status:** 2026-11-22. A static trace of every public EEC-V image (39 files, then in `research/09-calibrations/roms/public/eec-v/`; each now sits beside its group file, as `research/09-calibrations/roms/MOVED.tsv` maps it). Each family was traced once and then checked by a second, independent pass. Where the check corrected or refuted a claim, this page gives the corrected version, and refuted claims are left out.

**Method:** `eec-dis` listings, dantob's SAD listing `NGIC9_lst.txt` (made from 12AF; its sha256 matches), byte reads of every image, and small scanners. [`pats/tools/patsscan.py`](./pats/tools/README.md) prints every per-image value on this page.

**Limits:** nothing here has run. The V1 8065 core has no interrupts, HSI, HSO or timers, so no PATS handler executes in `eec-run` yet. Every FACT is a ROM address or byte, not run output.

**Notation:** addresses are `bank:addr`. `R9E` is register 0x9E, and `R9E.b6` is its bit 6. `[0x11F3]` is the byte at RAM 0x11F3. Short-indexed operands such as `[Rdc+d6]` have a signed displacement (0x0880 - 0x2A = 0x0856).

**Labels:** **FACT** (a ROM address, a byte or disassembly), **INFERENCE**, **UNKNOWN**.

## 0. Short answer

| Family (images) | Design | On/off | Immobilised flag | What it stops | DTCs | Cheapest emulator route |
|---|---|---|---|---|---|---|
| **NGIC9** (12AF 12BE 12BF 12CD 12FD 12VC 12WD 12ZE 22AB) and **NGICA** (22VA), AU Falcon 4.0 | Challenge/response in the PCM. RX on HSI4, TX on HSO channel 0x0F, key and pairing in a serial EEPROM | cal byte **1:20C3** = 01 (on) in all 10 | `R9E.b6` | Every PIP edge is dropped, so no spark and no fuel | P1269, P1260, P1259 (self-test only) | Patch 1:20C3 to 00 (file offset 0x120C3) and rebalance the checksum |
| **RZASA** (MPON, RZASAM5) and **RZAU1** (CBR2, RZAU1BT), Marauder / Panther 4.6 | Key transceiver driven by the PCM over a bit-banged serial line with CRC-16 | always on (no calibration switch) | `0x1510.b7` | Injectors. It also drops output bit `R54.0` and sets a bank-9 limit input to 0 | B1213 B1342 B1600 B1601 B1602 B1681 B2103 B2431 | Hold `0x1510.b7`=0, `0x1045`=0x80 and `R54.0`=1 |
| **CDAN4** (23), **CDAN6** (JJE1), **CQAB1** (XDT2) | SCP query to a separate PATS module (message 0x28, header 43 97), answered in the in-frame response | three switch bytes in the code. 01 only in the 15 F6ZF/F7ZF Mustang images | `RA4.b0` | Injectors and fuel pump | P1260, U1451 | Use a switched-off image, or hold `[0x08E4]`=0x7F |
| **CCAQA** (A4X2, VML0), 1994-95 | none | (no PATS code) | none | nothing | none | nothing needed |

**The VID byte 9:FF13 (1:FF13 on 112 KB images) is not a PATS switch in any image** (FACT). It is 00 in every image that has a VID block, including all those that run PATS, and CCAQA has no VID block (FF). NGIC9 copies it once for SCP PID 0x1100. RZASA and CDAN never read it. The note in [`01-eec-iv-system/strategy-vs-calibration.md`](../01-eec-iv-system/strategy-vs-calibration.md) that the VID holds a PATS field describes the layout only.

**All three designs need the engine computer's agreement.** An external PATS module that only cuts the starter would leave no trace in the ROM. Each family here instead has a PCM-side flag that stops fuel, or both spark and fuel.

## 1. NGIC9 and NGICA (AU Falcon 4.0 I6, 256 KB, banks [0, 1, 8, 9])

### 1.1 Scope (FACT)

Banks 0, 8 and 9 (up to FF00) are byte-identical in the nine NGIC9 images. In 22VA (NGICA), bank 0 and 8:2F80-8:3B00 are at the same addresses. The bank-8 module from 8:C7A1 onwards, the KAM-loss path (8:AA80) and the EEPROM driver (8:F2C7) sit 0x0C higher: 8:CA6D becomes 8:CA79, and 8:AB78 becomes 8:AB84. The only other byte differences are call displacements. All the calibration addresses on this page are the same in all 10 images. Calibration pointer table: 8:2062 (`Rf0`=0x2060, data bank 1).

### 1.2 The VID byte (FACT)

9:FF13 = 00 in all 10. The only reader is the power-up init: 8:2499 `ldw R4a,[Rfe+1c0]` gives 0xFF00 from 1:8096. Then 8:249E `ad3w R38,R4a,13`, 8:24A3 `rombank 9; ldb R3a,[R38]`, and 8:24A8 stores it at 0x0B62, with 00 FF 09 at 0x0B63-0x0B65. Nothing reads 0x0B62-0x0B65 again except SCP mode 0x22 PID 0x1100 (table 1:8302 = `00 62 0b 40`, a 4-byte read). The only other `rombank 9` prefixes are the mode-0x23 memory read (0:29CE) and the code checksum (0:4553, 0:455E).

### 1.3 The enable switch (FACT)

**1:20C3** (`[Rf0+63]`, file offset 0x120C3) is 01 in all 10 images. It has exactly two readers: 8:328E in the tick and the manager at 8:CA6D (22VA: 8:CA79). Both are `cmpb R0,[Rf0+63]`.

When it is 0, the tick runs the disabled branch 8:3294-8:32C5 on every pass: `R9E.b6`=0, `b7`=1, `b5`=1, HSI4 masked, `0x11F3 |= 0x80` with b6 and b5 cleared, `[0x05DD]`=0, `[0x05E4]`=0, `[0x0209]`=0x99, `[0x0206]`=0. The manager returns at once (8:CA6D `jne`, else `sjmp CD9A`, which is a `ret`).

### 1.4 State in RAM (FACT)

| Where | Meaning |
|---|---|
| `R9E.b6` | **immobilised**: the bit the PIP handler tests |
| `R9E.b7` | unlocked, or PATS disabled |
| `R9E.b5` | the module's answer was received |
| `R9E.b3` | the challenge has been computed |
| `R9E.b0` | keep-running latch |
| `R9E.b4` | engine has run and is now stopped (drives the re-challenge timer, §1.7) |
| `0x11F3` | pairing status, loaded at boot from EEPROM 0x104 (8:2366-8:2373): b7 = paired, b6 = relearn requested, b5 = must unlock |
| `0x05E4` | power-ups without an unlock: incremented at every boot (8:242E-8:2437), cleared on unlock |
| `0x021A` | ticks since power-up (8:2D8F) |
| `R98.b7` | self-test override (§1.6) |

**The tick decision is a priority chain**, evaluated at 8:32D2-8:3316 in the HSO software-timer ISR (HSO command 0x96, channel 0x16, every 250 master-timer counts). In order:

1. `0x11F3.b7`=0 (not paired): immobilise (8:32D6).
2. `[0x0206]`=0x49: immobilise (8:32DC).
3. `R9E.b7`=1: clear b6 and stop (8:32E3).
4. `0x11F3.b5`=1: immobilise (8:32EA).
5. `[0x05DD]`≠0: immobilise (8:32ED).
6. `R9E.b0`=1: clear b6 and stop (8:32F4).
7. `[0x05E4]` > 1:20C5 (3): immobilise (8:32FC).
8. `[0x021A]` < 1:26B8 (2500 ticks): clear b6 (8:3307). Otherwise immobilise.

So "not paired" and 0x49 immobilise even when `R9E.b7`=1. `R9E.b7` overrides the later tests, and `R9E.b0` overrides only tests 7 and 8. Immobilising (8:330E) also clears `R98.b7`. Clearing is 8:3316 `an2b R9e,bf`.

**Unlock.** `R9E.b5` is set at 8:3A59 by the HSI4 decoder (§1.8) on a match, but only while `0x11F3.b6` (relearn) is clear. With b6 set, the match instead sets `R9E.b1` and `[0x0209]`=0x28 (a learn step, 8:3A56-8:3A72). In unpaired mode a 24-bit match only sets `R86.b4`. `R9E.b7` is set at 8:3094 once b5=1 and the TX frame count `[0x0205]` is above 1:26C0 (2) and at least 1:26C1 (10). The same step clears `[0x0222]`, `[0x05E4]` and `R98.b7`.

### 1.5 Challenge, key and relearn (FACT)

When paired, the manager builds a new 32-bit seed in 0x5E6/0x5E8 at each key-on (8:CB7C-8:CBB4: a multiply-add plus 0x76120005, saved to EEPROM 0x1EC). It mixes the seed with the stored key 0x5EA/0x5EC (EEPROM 0x1F0) in 10 XOR/nibble rounds (8:CBDF-8:CC3D). The result is the expected 24-bit answer, a word at 0x214 and a byte at 0x216 (8:CC41/8:CC46). It then sets `R9E.b3` (8:CC4B). The words sent (0x20A/0x20C/0x20E) carry the seed. Learn mode (`[0x0209]`=0x52) uses the fixed default key 0x52796073 (8:CAF1-8:CB08).

A tester starts a relearn over SCP. Service `B1 01 9C` opens a timed security wait: `[0x107A]` goes to 0x55, then to 0xAA once `[0x0224]` ≥ 1:26C4 (0x258) (0:31C9, 0:22AF-0:22D2). Service `B1 00 0B 20` then clears `0x11F3.b7`, sets b6, clears `R9E.b5` and b7, and sets `[0x0205]`=0 and `[0x0209]`=0x52 (0:31D4-0:3204, RAM only). Both need the engine stopped (`[0x0610]`=0) and `[0x0D44].b7`. The B1 handler is 0:3077, reached through the mode table at 1:844A.

### 1.6 What immobilised does (FACT)

The HSI dispatcher sends HSI0 (PIP) to 8:3536 and HSI4 to 8:39A8 (8:2FC1, 8:2FD3). At 8:3539, when `R9E.b6`=1 and `R98.b7`=0, the PIP handler returns before it processes the edge. Because 1:26B1 = 02 (not 1), it first calls Sub_8429B, which calls Sub_842DE, the stalled-engine output reset (`[0xBBF]`=3, `[0xBC0]`=0x1F, `[0xBC1]`). The PIP body (8:35B8, which sets `R9D.b7` for the scheduler at 8:325D) never runs, so there is no engine position and no spark or fuel. Sub_8427D also runs Sub_842DE while immobilised.

`R9E.b6` has five readers: 0:24D9 (copies it to `0x103E.b4`, SCP PID 0x160D), 8:3539, 8:4280, 8:429E and 8:CD5F. None drives a starter, pump or lamp output. INFERENCE: the pump stops after its prime as on any stall. The ROM does not touch the starter.

**Self-test override.** Sub_0:3C8C sets `R98.b7`. It is called from the self-test routines 0:36F4, 0:373E, 0:377C, 0:38E2 and 0:3932. While it is set, the PIP drop (8:353C) and Sub_842DE (8:4283, 8:42A1) are skipped even with b6=1.

**DTCs.** These are set only by on-demand self-test step 4 (0:3F9E, entry 4 of the step table 0:3C98). There is no continuous setter. P1269 if `0x11F3.b7`=0. Otherwise, if not unlocked: P1260 when `[0x05E4]` ≥ 1:7F5A (3), else P1259. DTC table 1:80A8, codes at 1:815A-1:815F. Records: 0x542 (P1259), 0x544 (P1260), 0x546 (P1269).

**Keep-running latch** (8:CCF8-8:CD51). An engine already above `[0x0208]` ≥ 1:20C6 (0x28) and `[0x0610]` ≥ 1:20C8 is not cut. It sets `[0x05E4]`=0xFF instead, and the latch clears when rpm reaches 0. INFERENCE: `[0x0208]` is vehicle speed and `[0x0610]` is rpm (PID 0x1165).

### 1.7 Re-challenge and lockout (FACT)

These are normal stock behaviour, and an emulator must model them.

- **Run-then-stop re-challenge.** Timer-table entry 1:87C8 (`83 22 02 10 9e`, walked by Sub_8E908) counts `[0x0222]` up while `R9E.b4`=1. `R9E.b4` is set at 8:CCF5 when `R92.b5` (has run: `[0x0610]` ≥ 1:49D8 or `[0x0208]` ≥ 1:20CA = 0x0A, 8:CCB6) is set and `[0x0610]`=0. At `[0x0222]` ≥ 1:20CE (0x3C), 8:CCC4-8:CCE2 clears `R9E.b7/b5/b4/b3`, `[0x0214]`, `[0x0216]`, `[0x0222]` and `[0x0205]`, then jumps to 8:CD6D. INFERENCE: 0x3C slow units is about 60 s.
- **Lockout** (8:CD5F-8:CD97). While `R9E.b6`=1 and `[0x05E4]` ≥ 1:20C5 (3), and also from the re-challenge path, 8:CD6D sets `0x11F3.b5` (and 0x11F4), writes EEPROM 0x104, sets `[0x05DD]`=0xFF and clears `R9E.b7` (8:CD97). 8:CD22-8:CD2D clears `0x11F3.b5` in RAM at the next unlock.
- **KAM loss** (8:AA96). The key is restored from EEPROM 0x1F0, `[0x05DD]`=0xFF (8:AB73), `0x11F3 |= 0x20` (8:AB7C), and EEPROM 0x104 is written.

### 1.8 The link to the module (FACT, except where marked)

**RX: HSI4.** An edge counts only when `(1:20D0 XOR HSI_Data).b4` = 0 (8:39B0). 1:20D0 = 00, and R9F holds the new pin level, so falling edges count. The interval T since the last counted edge (8:39BC), in master I/O timer counts, decodes as:

| T | Meaning |
|---|---|
| 467 ≤ T < 522 | bit 0 (1:20BE = 0x1D3, width 1:20C0 = 0x37) |
| 934 ≤ T < 1044 | bit 1 (window doubled, 8:39DE) |
| anything else | the register resets to all ones (8:3A7C) |

Bits shift in MSB-first (8:3A10) into 0x210/0x212. A match is 24 bits equal to `[0x0216]:[0x0214]` (paired), or 32 bits equal to `[0x05EC]:[0x05EA]` (learn mode). The decoder stops once `R9E.b5`=1 (8:39AB).

**TX: HSO channel 0x0F**, which HWREF Table 6-11 names "HSO #F (I/O Expander Output)". Command 0x2F drives it high and 0x0F drives it low. One bit goes out per channel-0x16 tick, inverted by 1:26BA = FF (8:31AF-8:31BD, 8:3025). The frames come from a coroutine at 8:306F-8:31AA. TX stays idle until `Rb6` ≥ 1:26BE (0xFA ticks) unless `R9E.b5` is already set (8:304D). When `[0x0B88].b4`=1 the command is sent to R0 instead, so nothing is transmitted (8:3021).

**No SCP traffic.** The EBC receive dispatch at 1:81D2 has one valid entry (0:2797, the diagnostic handler). SCP carries only the relearn (§1.5) and PIDs 0x1100 and 0x160D.

**Serial EEPROM** (Sub_8F2C7, window 0x0C80-0x0C8A). FACT: it uses SPI-EEPROM-style opcodes (03/0B read, 02/0A write, 06 write enable), and bit 3 of R3F selects address bit A8. PATS uses EEPROM addresses 0x104, 0x1EC, 0x1F0 and 0x1FB-0x1FF. INFERENCE: a 25x040-class part. **The busy poll at 8:F3F2 (`ldb R40,[c8a]; jb B3,R40,8F3F2`) has no time limit, runs with interrupts disabled, and is reached at every boot (8:2373).** Any emulator must return `[0x0C8A].b3`=0 there, whatever the PATS route.

**Real time** (INFERENCE). One master I/O count = 32 states × 3 clocks = 96/f_xtal. At 15 MHz: bit 0 = 2.99-3.33 ms, bit 1 = 5.98-6.68 ms, tick = 1.6 ms, grace window = 4.0 s. At 18 MHz each time is 5/6 of that. The crystal is UNKNOWN (eec-v.md K9).

### 1.9 Per-image values (FACT, `patsscan.py`)

All 10 images: 9:FF13 = 00, 1:20C3 = 01, 1:20C5 = 03, 1:26B8 = 09C4, 1:20BE = 01D3, 1:20C0 = 0037, 1:20D0 = 00, 1:26BA = FF, 1:26C0 = 02, 1:26C1 = 0A, 1:7F5A = 03, 1:26B1 = 02, 1:2659 = 00 (the "program the EEPROM from calibration" block is off), 1:26C4 = 0258, 1:20CE = 003C. The code checksum sums to 0000 in all 10.

| Image | 1:20C8 (keep-running rpm) | 1:49D8 (has-run rpm) | Readers of 1:20C3 |
|---|---|---|---|
| 12AF_NGIC9A5 | 1770 | 0AF0 | 8:328E, 8:CA6D |
| 12BE_NGIC9B3 | 0E10 | 0AF0 | 8:328E, 8:CA6D |
| 12BF_NGIC9BE | 0E10 | 0AF0 | 8:328E, 8:CA6D |
| 12CD_NGIC9CF | 0E10 | 0BB8 | 8:328E, 8:CA6D |
| 12FD_NGIC9F9 | 0E10 | 0AF0 | 8:328E, 8:CA6D |
| 12VC_NGIC9V7 | 0E10 | 0BB8 | 8:328E, 8:CA6D |
| 12WD_NGIC9WG | 1770 | 0BB8 | 8:328E, 8:CA6D |
| 12ZE_NGIC9Z4 | 0E10 | 0AF0 | 8:328E, 8:CA6D |
| 22AB_NGIC9AJ | 1770 | 0BB8 | 8:328E, 8:CA6D |
| 22VA_NGICA2Z | 0E10 | 0AF0 | 8:328E, 8:CA79 |

### 1.10 Emulator route

1. **(c) Calibration byte: the cheapest.** Patch 1:20C3 (file offset 0x120C3, every image) from 01 to 00. The ROM then holds `R9E.b7`=1 and `b6`=0 on every tick, masks HSI4, skips the manager, and self-test sets no PATS code. The code checksum (Sub_0:450C: bank 8 2000-FFFF, bank 1 2000-9FFF, bank 0 2000-FFFF, bank 9 2000-FEFF) then drops by 0x0100, because 20C3 is the high byte of the word at 1:20C2. That sets P0605 only (record 0x534, 0:4568). Add 0x0100 to another summed word, or accept P0605. The session cannot edit bank 1 yet, so patch the file before loading. **The EEPROM busy bit `[0x0C8A].b3` must still read 0** (§1.8). The data byte it returns does not matter, because the disabled branch overwrites 0x11F3.
2. **(b) RAM, no ROM change.** After boot init (8:2366-8:243C), and before cranking, set `0x11F3 |= 0x80`, `[0x0206]`=0 and `R9E |= 0x80`. **This holds only until the first stop after a run** (§1.7). Re-apply it on every tick, or hold `[0x0222]`=0 or `R9E.b4`=0.
3. **(d) Emulate the module.** Model HSI4 and an EEPROM whose byte 0x104 has b7=1 and b5=0 (boot clears b6 when b7 is set, 8:239E-8:23B0), and return `[0x0C8A].b3`=0. After `R9E.b3` is set, send the PCM's own expected answer (byte `[0x0216]` then word `[0x0214]`), 24 bits MSB-first, as falling edges spaced 467-521 counts (0) or 934-1043 counts (1). `R9E.b5` follows, then `R9E.b7` after 10 TX frames. Answer again at every re-challenge.

## 2. RZASA and RZAU1 (Marauder and Panther 4.6, 256 KB)

The two images name different strategies in their VID (RZASAM5 in MPON_200601b3b2, RZAU1BT in CBR2), but the PATS code, RAM layout, SCP descriptors and DTC set are the same. Bank 1 is relocated by about +0x90 (47 differing bytes in 1:B2C8-1:BD00 against 1:B358-1:BD90, all call or pointer operands). The bank-0 sites are at the same addresses in both images (FACT). Base registers (8:2388-8:23BC): `Rd4`=0x0380, `Rda`=0x0880, `Re0`=0x1080, `Rea`=0x1580.

| Item | CBR2 (RZAU1) | MPON (RZASA) |
|---|---|---|
| Background task list (contains the PATS task) | 1:A990 | 1:AA20 |
| PATS task (thunk 8:FED4) | 1:B2C8 | 1:B358 |
| SET helper (immobilise) | 1:B787 | 1:B817 |
| SET called from | 1:B545, B6DC, B894 | 1:B5D5, B76C, B924 |
| CLEAR helper (PATS OK) | 1:B79C | 1:B82C |
| CLEAR called from | 1:B383, B658, B66C, B75E | 1:B413, B6E8, B6FC, B7EE |
| PATS DTC words | 1:8CF2 | 1:8D7C |
| PATS status byte to 0x1757 | 1:C567 | 1:C5F7 |
| Link routine, fuel cut, SCP report | 0:21B6, 0:577C, 0:7B32 | same |
| 9:FF13 | 00 | 00 |
| DTC config 1:5430-5437 | 01 × 8 | 01 × 8 |

### 2.1 The VID byte and the enable (FACT)

No instruction reads 9:FF13. **No calibration byte turns PATS off.** The PATS task runs whenever the normal task list is active, that is, while `R9D.b1` is clear. The other list (CBR2 1:AAEC), chosen by `R9D.b1` at 8:30D7-8:30FA, has no PATS task, and in that mode 0:5779 `jb B1,R9d,5793` cuts fuel anyway. The F404 reply checks at 1:B36A-1:B37C have no effect, because R0 is the zero register and the branches after them (1:B31B, 1:B37E) are always taken. DTC config 1:5430-5437 only hides the eight B-codes (0:FA95).

**A KAM "PATS off" state** (FACT, the clearing writer UNKNOWN). The only live route to the CLEAR call at 1:B383, which forces PATS OK and clears all eight B-codes, is 1:B465/1:B468. It is taken on a non-init pass when `[0xF427].b4` is clear. F427 is restored from the KAM shadow 0x8EE-0x8F5 (1:C023, 1:C0A8). The init branch always sets b4 (1:B3DF). Other writers of F427 are 1:B780, 1:C26E and 1:C621.

### 2.2 State in RAM (FACT)

- **`0x1510.b7` (`[Rea+90]`) = immobilised.** SET (1:B787) does `0x1510 |= 0x80`, `R54.b0`=0, `[0x1045]`=0. CLEAR (1:B79C) does `0x1510 &= 0x7F`, `R54.b0`=1, `R45.b0`=0, `[0x1045]`=0x80. These two helpers are the only writers apart from the reset RAM clear at 8:215A (0x1000-0x17D9), which zeroes 0x1510 and 0x1045 on every reset. So at power-on, fuel is allowed (`0x1510.b7`=0) but `0x1045`=0 and `R54`=0 until a CLEAR runs.
- **State** in 0x8EC (`[Rda+6c]`), sub-states in F440 and F441 (jump tables 1:99F2, 1:9A04). Down-counters 0x14EE and 0x14F0 are loaded with 0x1E0, 0x18, 0x10 and 0x28. The received key code is F406-F408 plus 0x3FB. It is compared at 1:B720-1:B738 and 1:B851-1:B869 with the stored words 0x8E4-0x8EB.
- **KAM.** 0x770-0xC97 is not cleared at reset (8:2178-8:2182), so 0x8E4-0x8FD survives. On KAM loss (`Rb1.b4`, set at 8:7ED6 when the signature 0x6A5/0xB1C/0xBCA = AA/C6/75 fails), 1:B3E5-1:B449 wipes 0x8EC/0x8ED and 0x8E4-0x8EB and reseeds the challenge.
- **Inputs to the decision:** the transceiver link, the timers 0x14EE/0x14F0, and SCP diagnostic requests. The SCP dispatcher 0:7106 calls 0:7B79 for test IDs 0x19C, 0x19D, 0xF001, 0x38, 0x3B, 0x101, 0x50, 0xF010 and 0xF004, behind an unlock byte `[0x116F]`=0xAA (0:7CEB). It sets request bits in F443-F445, which the task reads at 1:B47A-1:B4B0. INFERENCE: key-programming services. Whether they reach SET or CLEAR is not traced. No SCP message writes 0x1510.

### 2.3 What immobilised does (FACT)

- **Injectors.** 0:577C `ldb Rc3,[Rea+90]`; 0:5780 `jb B7,Rc3,5793`. 0:5793 calls 0:5D3F (`stw R0,[R5c+660]`, which zeroes the cylinder's record) and skips 0:57AB `scall 5aff`, which loads the HSO injector command. INFERENCE: that this is the injector path (pulse width at `[R52+12C]`, HSO through Rd/Re).
- **A bank-9 limit.** 9:3407-9:34C2 takes the minimum of several limits, one of them `[0x1045]` (source id 0x0C). 0x80 means no limit, so 0 clamps the result `[0x0495]` to 0. Which actuator it limits is INFERENCE (throttle, torque or airflow).
- **Discrete outputs.** `R54` is the shadow of output port R2 (0:267B-0:2682, in the I/O refresh 0:2635). SET clears `R54.b0` and CLEAR sets it. Task 1:BE6F drives `R54.b1` steady or toggling with period `[Rce+1A]`. INFERENCE: b0 is a starter-enable relay and b1 is the theft lamp. Which pins they are is UNKNOWN (hardware).
- **DTCs.** Records 0x920-0x92E map to B2103, B1681, B1600, B1602, B1601, B1213, B1342 and B2431. They are set through 0:F886 from 1:BBBC-1:BC40 and cleared through 0:FA6B. There is no P1260 and no U1451 in these images.

### 2.4 The link to the transceiver (FACT)

The routine at 0:21B6 bit-bangs a serial line. TX: HSO commands 0x2A and 0x0A set and clear channel 0x0A (0:2203, 0:22F7). RX: bit 1 of 0x0C8C, a register of the 0x0C00 device (0:2234, 0:224E, 0:226B). The bit timing comes from the `Rce` table, chosen by cylinder count at 8:23C4-8:23DE (CBR2 1:ABD6 or 1:AC8E; not decoded). The reply is 11 bytes into F404-F40E under a CRC-16 with polynomial 0x8408 and init 0x3791 (0:2296, 0:22C8). A good frame sets `R36.b6` and a bad one sets `R36.b0`.

There are three TX frame types (0:23D1-0:2422):

| Command | When | Data |
|---|---|---|
| 0x13 | default | 7 bytes from 0x8F7 (`[0x8F7]`=3, then the challenge 0x8F8-0x8FD) |
| 0x0F | `F402.b6` set | 2 bytes from 0x2C |
| 0x11 | `F401.b7` set | 7 bytes from F42F, or F437 when `R2D.b2` (INFERENCE: key programming) |

The challenge is a pseudo-random state held in KAM, not a fresh value each pass. It is seeded from the timers only on KAM loss (1:B407-1:B449) or at 1:B966 (when F430-F434 are all zero). At each exchange, 0:2396-0:23C5 advances it one step through 1:B7B7 (multipliers 0x4615, 0x572D, 0xBEDD) and then calls 1:C66A. Whether 1:C66A computes an expected response is not traced.

**SCP reports, never decides.** A frame that passes EBC filter entry 0x0D (target 0x93) with first data byte 0xC6 makes 0:7B32 queue TX message 0x58: `41 93 06`, then 00 if immobilised or 7F if OK, then `[0x3FB]`-1 (descriptor CBR2 1:9854, MPON 1:98DE). 0:7B43 sends the same message once, called from trampoline 8:FBEC.

INFERENCE, if the emulator has no HSO or timer: 0:21B6 busy-waits on the HSO holding register (`jb B7,Ra`) and on timer deadlines. It needs at least a free-running timer and HSO-ready to time out, and with no reply it ends with a link error (`R36.b0`).

### 2.5 Emulator route

**(b) Hold RAM**, the same addresses in both images: `0x1510.b7`=0, `[0x1045]`=0x80 and `R54.b0`=1 (and `R54.b1` if the lamp is modelled). Re-assert them after every background pass, or trap the SET helper. Keep 0x770-0xC97 as KAM.

Code patches alone are not enough. Turning SET into a `ret` or removing the fuel-cut branch (0:5780 `3f c3 10` → `ff ff ff`) leaves `[0x1045]`=0 and `R54.b0`=0 from reset. A static patch that covers everything makes SET jump to CLEAR: `20 13` (`sjmp +0x13`) at CBR2 1:B787 (to 1:B79C) or MPON 1:B817 (to 1:B82C). INFERENCE, untested. It is outside bank 8, so it cannot be made through the session yet.

There is no non-PATS variant (a) and no enable calibration (c). Emulating the transceiver (d) needs HSO channel 0x0A, the 0x0C8C bit-1 line, the CRC, a key code matching the stored set, and probably the transponder cipher.

## 3. CDAN4, CDAN6, CQAB1 and CCAQA (112 KB, banks [1, 8])

Base registers (8:2413-8:2437): `Rdc`=0x0880, `Re2`=0x1080, `Re4`=0x1180, `Rec`=0x1580, `Ree`=0x1680. `Rf6`=0x32EA from 8:2062. CDAN4 addresses are given here. CDAN6 (JJE1) uses the same addresses. CQAB1 (XDT2, file order [8, 1]) uses state 0x08E6, response 0x08E8 and flags 0x0854.

### 3.1 The VID byte and the switch (FACT)

1:FF13 = 00 in all 23 CDAN4 images, in JJE1 and in XDT2. It is at file offset 0xDF13 in the [1, 8] images and 0x1BF13 in XDT2. No instruction uses FF06, FF12 or FF13 as an operand.

**PATS is switched by three bytes embedded in the code**, each the immediate of a `cmpb R0,#SW`. R0 is the zero register, so the PATS branch is taken only when SW=1. A byte-wise split of the 23 CDAN4 images finds exactly these three bytes and no others.

| Site | Instruction | Role |
|---|---|---|
| 1:8597 (XDT2 1:884E) | `pushp; cmpb R0,#SW; jne` | task head |
| 1:7B2C (XDT2 1:7B7A) | `jnb B0,Ra4; cmpb R0,#SW; je; orb R9a,80` | injector-cut gate |
| 8:23AC (XDT2 8:2389) | `cmpb R0,#SW; jne; ldb R46,1` | boot init |

| SW | Images |
|---|---|
| 01 | BBS4, CCA1, DDX3, DDX4, GGL4, HPP4, HYY1, JPA1, JZP4, KFF4, KZA1, LLX4, NNC1, PCL4, ZXA4 (every F6ZF/F7ZF Mustang image: 4.6, and 1997 3.8) |
| 00 | FTE1, LJC1 (F7SF Thunderbird/Cougar 4.6), GLS0, HDD0, JJT0, NYC0 (F6PF 1996 Mustang 3.8), RCX5, SPP5 (F6SF Thunderbird/Cougar 3.8), JJE1 (CDAN6), XDT2 (CQAB1) |

With SW=0 the task calls 1:8711 on every pass (clears `RA4.b0`, sets `[0x08E4]`=0x80, clears `[0x1696]` and `[0x160A]`) and sets the state to 1. Boot init sets the state to 1, and the fuel gate's `je` is always taken.

### 3.2 State in RAM (FACT)

| Where | Meaning |
|---|---|
| `[0x08E2]` (KAM) | state: 0 start, 2 authorised, 1 authorised then link lost (or switched off), 3 waiting after the query window, 4 immobilised |
| `[0x08E4]` | last module answer: 00, 01 or 7F from the SCP callback; 0x80 = no answer (8:23D2, 1:8717) |
| `[0x08E3]` | verdict sent on the bus: 0x81 OK, 0x01 fail (1:8671) |
| `RA4.b0` | **immobilised**: set only at 1:8657; cleared at 1:860D, 1:8636, 1:8711, 8:23D6 and by the boot clear of 0x34-0x176 |
| `[0x0856].b5` | link-fault latch |
| `[0x1141]`, `[0x1142]` | retry code and count |
| `[0x1608]`, `[0x160A]` | word up-timers: since boot (preload cal 1:330C = 45), and the timeout T |
| `[0x1696]` | poll-interval byte timer |

**Boot** (8:23AB). States 2, 3 and 4 become 0, with `[0x08E4]`=0x80 and `RA4.b0` cleared. States 0 and 1 survive. **KAM reset:** a failed KAM check (1:9A32-1:9A55: AA at 0x0800, C6 at 0x0ABE, 75 at 0x0BB2, and word `[0x0840]` within limits) sets `RBA.b4` at 1:9A57. No reached code clears it. Then 1:85A6-1:85B6 forces state 0 and calls 1:8711 on every pass, before `[0x08E4]` is read.

**Transitions** (task 1:8595; R26 = `[0x08E4]`, st = `[0x08E2]`, T = `[0x160A]`; T is held at 0 while `R9B.b2` is set, 1:85BE):

1. R26 = 7F, with st = 0, or with st = 3 and T < 0x400: **authorise**. `RA4.b0` is cleared, verdict 0x81, st = 2. (R26 = 7F with st = 3 and T ≥ 0x400 changes nothing.)
2. R26 = 00, with st = 0 or 3: **immobilise** at once. `RA4.b0` is set, verdict 0x01, st = 4, DTC 0x0A6A.
3. R26 = 01 or 80, with st = 0: once `[0x1608]` > cal 1:32FE (500), st = 3.
4. R26 = 01 or 80, with st = 3 and T ≥ 0x400 (1:8644): **immobilise**. The DTC is 0x0A6C if R26 = 0x80 (no answer), else 0x0A6A.
5. In st 0 or 3, once `[0x1608]` ≥ 500, query 0x28 is queued on **every** pass. The queue (1:993D, ring 0x0500-0x0513) does not dedupe, and drops entries when full.
6. In st 1 or 2: the first poll waits for `[0x1696]` ≥ 8. Each resend goes on the next pass while the TX builder holds code 72 or 52 and the frame-complete callback has not run. After the third send with no completed frame, DTC 0x0A6C is set, `[0x0856].b5` is latched and `[0x1142]` is cleared (1:8704). The latch moves state 2 to 1 on the next pass.
7. **In st 1 with the latch clear, any R26 authorises (1:8605-1:860B), including 00.** State 1 never sets `RA4.b0`, and it survives power cycles.

State 4 is terminal until a reset or KAM reset. The callback zeroes the retry state after every completed 0x28 frame, whatever its IFR value. So U1451 needs three frames whose completion never happens. A second clearer of the latch and `[0x1142]` is 1:89CE-1:89E2 in the SCP manager, run when `[0x1486]`≠0 or `RBA.b4` is set. The KAM-reset path 1:9A65 zeroes all of `[0x0856]`.

**The same design as Ford's CDAN2 strategy book** (FACT for the quotes, INFERENCE for the mapping). The CDAN2 book (source O06, [scp-flash-and-debug.md](./scp-flash-and-debug.md)) describes it, p.5-97 to 5-103: "The PCM performs a function read message directed at the offboard device", over SCP. Its message table has "Func Read 97h … ANTI_THEFT_STATUS" and "Broadcast 93h … ENGINE_PAT_STATUS". Its outputs are P1260 (theft, wait) and U1451 (no response), with a calibration switch SW_ANTI_THFT. Its STOP_ENGINE comes after "the PCM has been in run mode for more than 1 second". Its DISABLE state exists "to prevent stranding the vehicle operator" once the car has started. That maps to the CDAN4 states as 0 = DELAY, 1 = DISABLE, 2 = START_ENGINE, 3 = RETRY, 4 = STOP_ENGINE.

**Time base** (INFERENCE). The tick of `[0x1608]`/`[0x160A]` is (master-timer delta << 7) / 0x5B8D (1:C3C0-1:C40B), which is exactly 1/1024 s if the crystal is 18 MHz. Then the query goes out about 0.44 s after boot, the timeout is 1.0 s, and polling in states 1/2 is about 1 s. CDAN2's "more than 1 second" agrees with an 18 MHz crystal on this hardware.

### 3.3 What immobilised does (FACT)

- **Injectors.** In the per-cylinder scheduler, `RA4.b0`=1 with SW=1 sets `R9A.b7` at 1:7B30. 1:7B4D then skips the scheduler call 1:7DAF (event set-up through R0D/R0E/R1F at 1:7E4A-1:7E61) and writes 0xFFFF to `[R5A+10CC]` (1:7B78). That has the same effect as a zero pulse width. The 0F61/0F62/0F6E writes at 1:7B9C-1:7BB0 run on both paths, so they are not the pulse.
- **Fuel pump** (8:EB9B-8:EBCF). With `RBB.b7` set, the pump is off once `[0x163B]` ≥ 0x40, otherwise on. With `RBB.b6` set, it is off. With `RA4.b0` set, it is off. Otherwise it runs while the prime timer `[0x1610]` < 0x400. The duty goes to `[0x1554]` and a software PWM at 0x0380. The pump's DTC pair maps to P0231/P0232. INFERENCE: `RBB.b7` means the engine is turning, so during cranking the cut is injectors only.
- **DTCs** through 8:7A7E. 0x0A6A → 1:5AAC = 0x1260 (P1260). 0x0A6C → 1:5AAE = 0xD451 (U1451). The neighbour 0x0A68 (U1256) is never set by reached code. Whether either code lights the MIL is not traced.
- **Bus verdict.** Message 0x26 (descriptor 1:5DB5 = `8C 02 61 93 21 E3 08`) carries `[0x08E3]` and `[0x08E4]`.
- No spark or starter path reads `RA4.b0`, `R9A.b7` or `[0x08E2]`/`[0x08E3]`.

### 3.4 The link to the module (FACT, except the wire meaning)

SCP through the EBC: a register index is written to 0x0F00 (bit 7 = write), and the data goes through 0x0F01 (helper 1:9923). The EBC ISR is vector 8:2032 (priority 17), routed to 1:8724. Query message 0x28 is descriptor 1:5DBC = `8E 52 43 97 00 91 C5 73`: EBC command 0x8E, header `43 97`, no data. The header byte 0x43 ends in 3, which turns on retries: EBC register 0x42 is written 0x72, 0x52, then 0x32 on successive sends (1:8CB6-1:8CD9). The frame-complete callback 1:73C5 reads EBC register 0x00 and accepts only 0x00, 0x01 or 0x7F into `[0x08E4]`. Then it sets `R82.b7` and clears `[0x0856].b5`. There is no dedicated PATS pin.

UNKNOWN (outside the ROM): the EBC register semantics (HWREF chapter 18 is missing), and whether the EBC adds the source address. INFERENCE: register 0x00 is the in-frame response byte, read as 7F = key valid, 00 = invalid, 01 = not yet decided.

### 3.5 CCAQA has no PATS (FACT)

Neither A4X2 nor VML0 contains the P1260 or U1451 table words (`60 12`, `51 d4`), the query header `43 97` or descriptor `8E 52 43`, the retry cycler `b1 52 3b`, a `jnb B0,Ra4` gate (`30 a4`) or the callback compare `99 7f 3b`. BBS4, JJE1 and XDT2 have every one of them. CCAQA does have SCP/EBC code (1:7297-1:76C8) and a 35-code DTC table (1:4D00-1:4E80), so the absence is real. It has no VID block.

### 3.6 Emulator route

- **(a) Use a switched-off image:** FTE1, LJC1, GLS0, HDD0, JJT0, NYC0, RCX5, SPP5, JJE1 or XDT2. They need nothing. CCAQA needs nothing.
- **(c) Switch a Mustang image off:** patch 1:8597, 1:7B2C and 8:23AC from 01 to 00 (the factory "no PATS" form) and restore the zero code checksum. 8:23AC is in bank 8, so the session can make that edit. The other two are in bank 1, so patch the file.
- **(b) RAM, no ROM change.** Force every read of `[0x08E4]` to return 0x7F from boot init onwards. A one-off write is overwritten by 1:8711 in the same pass when `RBA.b4` is set. To avoid U1451 from the 1 s polling too, apply the callback's effect each time message 0x28 is queued (an 0x8E write to 0x0F00, then 43 and 97 written to 0x0F01): `[0x08E4]`=0x7F, `R82 |= 0x80`, `[0x0856] &= ~0x20`, `[0x1141]`=0, `[0x1142]`=0.
- **(b') KAM state 1.** `[0x08E2]`=1 with `[0x0856].b5` clear authorises on the first pass with no module at all, and never immobilises.
- **Blank KAM** (the emulator's default) sets `RBA.b4`, so a Mustang image neither immobilises nor authorises for that key cycle: the state alternates between 0 and 3 and the queries repeat. To exercise the immobiliser, seed valid KAM signatures. With valid KAM, a prior state of 0, 2, 3 or 4 and no answer, the injectors are cut about 1 s after boot (18 MHz) and U1451 is logged.
- **(d) Emulate the module:** answer the EBC register-0x00 read after each 0x28 frame with 0x7F and complete the frame (priority 17). This waits for the 8065 interrupt and EBC models.

## 4. What this says about the Scorpio BOB

There is no BOB image, so its link stays UNKNOWN. The public images show three Ford designs:

- **1996-97 US:** an SCP function read to a separate module.
- **2000-02 Australia:** a discrete challenge/response with a serial EEPROM.
- **2003-04 US:** a transceiver driven by the PCM itself.

INFERENCE: a 1996-98 BOB "with separate PATS Module" ([eec-v.md](../../emulator/docs/plans/eec-v.md) §3.7) is closest to the CDAN design. Its flash code "1:6 Faulty link between PATS module and EECV" points to a data link that the module monitors. Whether European modules use SCP is UNKNOWN.

## 4a. An EEC-IV start gate: dantob 91DA and 93DA (ED Falcon)

Not an EEC-V image, but the same kind of gate, found by the hardware-requirements runs ([`../09-calibrations/hw-requirements/README.md`](../09-calibrations/hw-requirements/README.md) item 8; [`../09-calibrations/ignition-by-strategy.md`](../09-calibrations/ignition-by-strategy.md) §C).

- **FACT (traced and run, 4 images):** the PIP handler (93DA 3DAC at 0x289A) ignores every PIP until a code has been received on HSI7. The HSI7 handler times rising edges (a 0 bit is 775-864 timer counts, a 1 bit twice that) into an 11-bit word and compares it with [Rf0+0x10] = 0x09B. With that code sent (`train7=09b:11:820`) the engine fuels and fires. The enable byte [Rf0+0x15] (0x01 in 3DAC) at 0 never gates.
- **INFERENCE:** a vehicle-security code receiver. A forum list in the catalogue gives 3DAC as '1994 XG 4.0L Manual. with Smartlock' (strategy-catalog.md, 93DA).
- **Emulator route:** send the code on HSI7 at key-on, or set [Rf0+0x15] to 0.

## 5. Still unknown

- **NGIC9:** what the serial-EEPROM part is, and what an unprogrammed or absent part returns. A stock image reads 0x11F3 from it at boot: 0x00 means not paired, so it immobilises at once. 0xFF has b5 set, so it also immobilises at once.
- **NGIC9:** the full TX framing on HSO #F (the coroutine 8:306F-8:31AA, words 0x20A/0x20C/0x20E and the 0x8060 idle word). No route needs it.
- **NGIC9:** whether HSI4 and HSO #F are one wire or two, and which connector pins they use (hardware).
- **NGIC9:** the per-PIP scheduling that is skipped (Sub_83AF0), walked instruction by instruction.
- **NGIC9:** the slow-timer unit, which would turn 0x3C into seconds.
- **RZASA:** how long after key-on the PCM immobilises with no transceiver reply.
- **RZASA:** whether 1:C66A computes an expected response, and the transponder cipher.
- **RZASA:** the stored key layout (F420-F43F, shadow 0x8EE-0x8F5) and what clears `[0xF427].b4` after init.
- **RZASA:** the `Rce` bit-timing tables.
- **RZASA:** what the bank-9 limit 0x495 limits.
- **RZASA:** the pins of HSO channel 0x0A, of 0x0C8C bit 1, and of `R54.b0`/`R54.b1`.
- **RZASA:** what the C6 request at target 0x93 means on the vehicle network.
- **CDAN:** what `R9B.b2` means (it holds the timeout at zero; perhaps "not cranking").
- **CDAN:** the EBC register semantics.
- **CDAN:** the J1850 meaning of headers `43 97` and `61 93`.
- **CDAN:** the MIL behaviour of P1260/U1451, and the task's rate.
- **CDAN:** XDT2's timer and output addresses.
- **All families:** the crystal frequency (eec-v.md K9), and confirmation on a run once the V2 interrupts, HSI and HSO exist.

## 6. Tools

[`pats/tools/patsscan.py`](./pats/tools/README.md) prints the per-image values in §1.9, §2 and §3.1 from the committed images. It finds the sites by byte pattern, so it also checks that the code at those addresses has not moved. The trace listings and one-off scripts stayed in scratch. dantob's SAD listing `NGIC9_lst.txt` is in the dantob/aus-eec repository. Its directives file `NGIC9_dir.txt` and `BIN-DECODER.txt` are copied in `emulator/docs/plans/evidence/eec-v/web/dl-dantob/`.
