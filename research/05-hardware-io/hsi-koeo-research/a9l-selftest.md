# A9L HSI, STI and KOEO self-test path: reverse-engineered from the A9L listing and emulator runs

## 0. Main result: the emulator cannot finish KOEO as it stands

- **FACT (repo emulator, unchanged CPU flag rules):** A9L enters KOEO at 13 ms. At about 0.102 s it starts the "hyper" code-5 STO word, LSO bit 5 goes high, and nothing changes after that. Sto_working (Rd6.3) stays at 1, No_start is never set, and no tests run.
  - Cause: the 1 ms ISR checks the time left before the next STO bit with a 24-bit subtract followed by `jne`.
    ```
    347a ldb  R56,R55        ; Sto_high_time
    347d sb3w R50,Rda,R8c    ; lo16 = Sto_time - Reftime
    3481 sbbb R56,R54        ; hi8
    3484 jne  34a2           ; intent: hi8 != 0 -> too early
    3486 cmpw R50,4e3 ; jgtu 34a2   ; low-word <= 3 ms -> schedule HSO at 348c
    ```
  - `src/cpu.rs` makes ADC/SBB Z sticky: `Z = prevZ AND (r==0)`. Under that rule `jne` falls through only when the whole 24-bit difference is exactly 0, so the low-word compare at 3486 can never matter and the STO stalls.
- **FACT (Ford manual contradicts itself):**
  - Table 3-4 (Ford p.3-14, PDF p.54) says sticky: *"For "Add with Carry"(ADC) and "Subtract with Borrow"(SBB) instructions, this flag is set to the "Zero-Condition" of the result ANDed with the previous Z-Flag."*
  - The instruction pages say non-sticky. ADCB (p.3-110), ADCW (p.3-112), SBBB (p.3-128, PDF p.168) and SBBW (p.3-130) all give Z as *"One if result is zero; else zero."*
- **FACT (listing):** the same idiom (`sb3w lo; ldb hi; sbbb hi; [jb B7] ; jne; cmpw lo,threshold`) also appears at 23db/23e1 (HSO queueing) and 2660/2666 (HSO slice queue). Each is followed by a low-word threshold compare that would be dead code under the sticky rule.
- **FACT (byte scan, `scan.py`):** the `48 .. b0 .. b8 .. [3x..] d7/df` pattern appears in 98 of 159 ROM files, e.g. DA1 26ba and T4J1 55c7, both followed by a `cmpw` on the low word.
- **INFERENCE:** the real 8061 SBBB sets Z from its own result, as the instruction pages say. With non-sticky SBB, everything below works.
- **UNKNOWN:** ADCB/ADCW/SBBW Z behaviour. It was not exercised; my patch switched all four forms.

Every STO and clean-pass result below comes from a scratch copy with `NONSTICKY=1`. The repo also returns `0x0B => 0`. HSI_Sample bit 3 = 0 means STI grounded, so an unmodified A9L boot always asks for KOEO (§2).

## 1. HSI interrupt service

**Vector table, FACT (ROM 0x2010-0x201F):**

| Vector | Target | Use |
|---|---|---|
| 2010 | 2751 | I_HSO_2 |
| 2012 | 273d | I_Timer_OVF |
| 2014 | 2750 | `reti` |
| 2016 (HSI data available) | 2750 | `reti` (I_Ignore) |
| 2018 | 2750 | `reti` |
| 201a | 25b9 | I_HSO_1 (1 ms tick and STO) |
| 201c (HSI 1) | 2750 | `reti` (I_Ignore) |
| 201e (HSI 0) | 272b | I_HSI_0 |

- INT_Mask is set to 0xA1 (bits 7, 5, 0) at 20fe and again at 274c.
- Other INT_Mask changes: 271d sets it to 0x02 (timer-overflow only) at the end of the HSO_1 ISR if INT_Pend.1 is set. The STO code clears bit 7 at 3449 and sets it again at 3457.

**I_HSI_0 at 272b, FACT:**
- `pushp`, then `orb R2,0`.
- Saves SP to [R74+48] = 0x2C6, then sets SP to 0x0072 (temporary stack).
- `jnb B2,Ra` (IO_Status bit 2 = HSI_Ready). If set, calls Read_hsi (2533).
- Exits via 2720: restore SP, 4×`nop`, `di`, `popp`, `reti`.

**Read_hsi at 2533, FACT. This is the evidence for read order and FIFO pop:**

1. 2533: if Sto_pending (Rd8.4) = 1, `ret` at once. Nothing is read; the FIFO is left for later.
2. 2537: `sb3w R84,R6,R8c`. Reads IO_Timer (0x06/0x07) and brings the 24-bit Reftime R8C/R8E (carry into R8E at 253e) up to date. Event_timeH R7C = R8E.
3. 2544: `sb3w R84,R8c,Re`. **Reads HSI_Time word 0x0E/0x0F first.** 2548 adds 2. 254c gives Event_time R7A = Reftime − (Reftime − HSI_Time + 2) = HSI_Time − 2, with the borrow taken into R7C (2550). In other words, a 2-tick (4.8 µs) delay is subtracted.
4. 2553: `ldb R83,Rd`. **Then reads HSI_Data 0x0D** into HSI_State R83.
5. 2556-255f:
   - New_irqs R87 = (Last_HSI R90 XOR R83) AND **HSI_Mask (reads 0x0C)**.
   - Last_HSI R90 = R83.
   - 2562 clears Flags_4C R4C.
6. 2569-258d: one handler per changed bit, highest bit first. Each handler clears its own bit in R87:

   | Bit | Handler | Line |
   |---|---|---|
   | 7 | 8485 | IDM |
   | 6 | 2a15 | VSS |
   | 5 | 29ce | CID |
   | 2 | 3590 | BP |
   | 1 | 6c8f | KI |
   | 0 | 27ca | PIP |

7. 258d: if R87 is still non-zero (an unexpected line), rebuild HSI_Mask = 0x87, then &~0x02 if Kihp=0, |0x20 if Hpcid, |0x40 if Vstype, and set Hsi_error (R4E.0).
8. 25b3: **re-test 0x0A bit 2; if set, loop back to 2533**, which re-checks Sto_pending and re-syncs Reftime for each entry.

Per entry, the emulator logged this SFR read order: `0A → 0E → 0F → 0D → 0C → 0A`. The two halves of the time word come low byte first (an emulator choice).

**FIFO pop evidence:**
- FACT: the flush loop at 20f2-20f9 is `jnb B2,Ra ; ldb R0,Rd ; nop ; sjmp 20f2`. It reads only 0x0D, so a read of 0x0D must advance the FIFO, or this loop would never end.
- FACT: 2544 reads the time before 2553 reads the data.
- INFERENCE: the pop happens on the 0x0D read; time and data refer to the head entry.

**HSI_Data contents:**
- FACT: software works out which lines changed by XOR with the previous byte, so HSI_Data is a state byte, not a which-line flag.
- FACT: Last_HSI is seeded from HSI_Sample (0x0B) at 20fb, so the two share a format.
- INFERENCE: HSI_Data is a snapshot of all 8 HSI pins at the transition.

**Both edges are reported, INFERENCE (strong):**
- Bap_inth (3590) runs on every change of bit 2 and stores BAP_Intvl = Event_time − Last_bap (0x10A).
- 39c6 drops odd edge counts ("disallow odd BP counts").
- Calibration Vbpdl1..2 = 0x04B0..0x06F7 ticks (2.88-4.28 ms) only fits a ~159 Hz Ford BP sensor if each half-period is one entry.
- Emulator: 159 Hz (3.14 ms per edge) passes; 83 Hz (6 ms per edge) gives code 22.

**HSI_Mask for A9L, FACT (calibration):** Kihp [0x947A]=0, Hpcid [0x9E66]=0, Vstype [0x8EA1]=1, so the mask is **0xC5** (PIP b0, BP b2, VSS b6, IDM b7). **STI (b3) is never in the mask, so STI never produces FIFO entries.**

**Read_hsi is also called by polling, FACT:** from the 1 ms HSO_1 ISR at 269c (per queue entry), 26a4 and 26bb, each time guarded by HSI_Ready.
- Emulator: with no HSI interrupt raised for BP edges at all, KOEO still passes (`run_nohsiirq.txt`). Polling alone is enough for KOEO.
- UNKNOWN: what raises INT bit 7 (vector 201E) on the 8061. 3449/3457 (mask during STO) and 3534-3537 (INT_Pend.7 checked with HSI_Sample.0) tie it to PIP. Note that my scratch model raised bit 7 on any masked edge, and the "25,471 bit-7 interrupts" in the clean run are just BP edges under that assumption.

**Interrupts disabled for a long time, FACT/measured:** HW_Check (827d, `di`) runs for about 17 ms (≈0.013 → 0.030 s). With BP at 159 Hz, 5 entries piled up in the FIFO.
- UNKNOWN: FIFO depth and overflow behaviour. The listing header says IO_Status b1 = HSI_OVF; that is community labelling.

**Other HSI-related RAM, FACT:**
- Last_HSI is changed outside Read_hsi: the PIP handler at 2815 (`an2b R90,fe`, "time too small - ignore") and 2925 (`orb R90,1`).
- 26ce-26ec, every 1 ms: R50 = HSI_Sample, R51 = ([0x930]<<2) | (LIO&3). This word is debounced into Input_image Rde/Rdf (a bit changes only after 2 matching samples 1 ms apart; previous sample in Post_image 0x342 = [R74+c4]).
- New_sti (R4E.5) and Tsstil are not involved in FIFO handling. New_sti is never referenced.

## 2. STI detection

- **FACT, 3bf8-3bfe (in Update_AD 384e, which runs every background pass in lists A, B and C):** `orb R2b,20 ; jnb B3,Rb,3c01 ; an2b R2b,df`. That is, **Stiflg (R2B.5) = NOT HSI_Sample(0x0B).bit3**, read straight from the sample register. There is no debounce and no FIFO involvement.
- **STI asserted = HSI3 pin reads 0.**
  - INFERENCE: with a grounded STI jumper the pin reads logic 0, assuming the input buffer does not invert.
  - FACT, repo behaviour: the repo returns 0 for 0x0B, so STI always reads as asserted.
- **Tsstil, 0x1C8, FACT:**
  - Timer struct at 69f2 `41,c8,01,20,2b`: byte, counts up in 1/8 s while R2B.5 (Stiflg) = 1.
  - 65d4-65d7 sets it to 0 whenever Stiflg = 0.
  - Used only by the KOER entry at 6ecb: Tsstil ≥ 8 (1 s), plus Vip_enable and Putmr ≥ 0x1800 (6 s).
  - **KOEO entry does not use Tsstil.**
- **FACT, 76c2:** warm-up KAM aging is skipped while Stiflg = 1.

## 3. KOEO entry and sequence

**Entry in Do_SelfTest 6e49 (list A slot 21d8, list B slot 21f6), FACT:**
- 6e51-6e5d: Vip_enable (R2A.2) is set once Putmr (0x134, units of 1/1024 s) ≥ 0x1000, i.e. 4.0 s after reset.
- With No_start (R2A.6), Self_test (R2A.5), Vscdt (R2A.0) and Vscst (R2A.1) all 0:
  - 6ec0: if Cranking (Ra1.7) = 1, go to 6f0c.
  - 6f0c: Stiflg = 1 and Disable_nostart (R2A.4) = 0 → 6f12 runs Sub40 and jumps through `[R3a+7168]` (list "BASE B").
  - There is **no timer or debounce on entry**. If STI is grounded at key-on, KOEO starts on the first background pass (measured 13 ms).
- Cranking (Ra1.7):
  - FACT: set by set_rpm_flgs at 37b5 when Rpmx4 < [97c4].
  - FACT: cleared only when RPM > 225 and PIP count > [97bc] (37a1).
  - FACT: Ra1 reads 0x84 after boot.
  - **With no PIP edges, Cranking stays 1.**
- Once No_start is set (6e60):
  - If Stiflg = 1 and Cranking = 1, continue at 6f12.
  - Otherwise (STI released, or engine started): 6e6b, then if Sto_working (Rd6.3) or Sto_trigger (R2B.2) call clear_KAM (77a0, which zeroes 0x7C4..0x7E0 = **continuous codes erased by pulling STI during code output**). Then 8440 reboots: Reset_All; 8475 clears No_start and sets Disable_nostart, so KOEO cannot run again until a true power-on (2149 clears R2A).
- Test index: R38, kept between passes in Vip_cnt_ex 0x1D7 by Get_diag_vals 7050 / Save_diag_vals 7075. Each step returns to the background loop and is re-entered on the next pass.
- **Timebase:**
  - FACT: 6913 converts IO ticks to 1/1024 s via ×128/0xCB73.
  - FACT: 25bd uses 0x1A1 for 1 ms.
  - So: **1 tick = 2.4 µs**, 1/8 s = 52083 ticks. Background timers count in 1/1024 s and in 1/8 s.

**KOEO list at 0x7168 (R38 = index), FACT from code, times measured (approximate, coarse emulator timing):**

| R38 | Routine | What it does | t (s) |
|---|---|---|---|
| 0 | Do_KOEO 780d | Disable_eolt=0 on first entry: Reset_STO; HW_Check 827d (CPU self-test, ~17 ms `di`; failure sets Disable_nostart → 781c **hangs with STO on**); Do_Csum 7844 (sum 0x2000-0x9FFE must be 0, else code 15); if no code yet (R30.0=0) emit **"hyper" code 5** (Sto_hyper R2C.4, Goose, 2 ms bits: 2 ms ON, 2 ms OFF, 2 ms ON at ~0.106 s). Then Disable_eolt=1, No_start=1; wait while Pump (R46.7)=1 or Vip_enable=0; then R38++ and Vip_timer_ex (0x1CA) = 0 | 0.013 → 4.0 |
| 1-2 | Sub102 808c with parameter word 8 at 716c | Wait until Vip_timer_ex (1/8 s) > 8, then R38 += 2. SAD labels the parameter "INT_Mask"; it is a constant | 4.0 → 5.13 |
| 3 | Test1 7870 | ECT 51/61/21, BP 22, MAF 26/56 | 5.13 |
| 4 | Test2 78d2 | TP (Sub67) 53/63/23, ACT 54/64/24, EVP 31/32/34/35, NDS 67, A/C 79, PS 52 (Pspshp=0, skipped), KeyPwr 19 | 5.14 |
| 5 | Sub70 79e4 | Sub74 (R46=0x00, R47=0x20, Egrdc=Iscdty=Purgdc=0), then output circuit checks (OCC), each ≈0.1 s (Sub73 = 0x5161 = 20833 ticks = **50 ms**, run twice; the "12.4 mS" in the listing comment is wrong). Then Kam_codes, and Sub99 sets Rd6 \|= 7 (High_speed, Lowspeed_repeat, Low_speed) | 5.14-5.66 |
| 6 | Sub68 79ad | If V_fpmflg [0x8ECD]=1 and no code 87: Pump=1 (R46.7), wait V_fpmdly [0x8ECE]=0x10 (2 s); code 96 if Fpm (Rdf.4)=0 | 5.67-7.63 |
| 7 | Sub69 79ce | Pump off (Vip_fp_override cleared each pass), wait 2 s; code 95 if Fpm=1 | 7.63-9.63 |
| 8 | Sub45 6f83 | Output the codes (§4) | 9.63 → |
| 9 | Sub75 7b01 | Waits for Sto_working=0; outputs off | |
| 10 | Sub76 7b1b | **Output state check**, runs until STI is released or Outtmr (0x1C2, seconds while No_start) > 0x258. When TP rises above Vtap5 0x6400 and then falls below Vtap6 0x5780, R46 ^= 0x71 / R47 ^= 0x1A (bit 5 of R46, i.e. STO, included), Egrdc=Iscdty=0x8000 | |

**Range checks.** Values are RAM words (left-justified A/D: 10-bit × 64). Limits are FACT from ROM.

| Code | Input | Check | Pass range |
|---|---|---|---|
| 61 / 51 / 21 | ECT ch8 → 0x112 | 61 if < Ectmin 0x0A00 [8ED8]; 51 if > Ectmax 0xE9C0 [8EDA]; 21 if outside Viect2..Viect1 0x0FC0..0xB340 [8F52]/[8F50] | **10-bit 63..717** |
| 64 / 54 / 24 | ACT ch9 → 0x114 | Same constants at 8EC2/8EC4/8F4A/8F48 | **63..717** |
| 63 / 53 / 23 | TP ch7 → 0x122 | Tapmin 0x0A00, Tapmax 0xF780; Vtap1..Vtap2 0x1900..0x3E80 [8EB6]/[8EB8] | **100..250** |
| 31 / 32 / 34 / 35 | EVP chC → 0x116 (ChkSensor 7ecf; Egr_type [0x97D9]=0 so Vegrbp=0, Pfehp=0) | < 0x0F00 [8F0E] → 31 if ≤ 0x0A00 [8F0A] else 32; > 0x2280 [8F10] → 34, or 35 if ≥ 0xF640 [8F0C] | **60..138** |
| 22 | BP (HSI2) | BP hardware [0x947B]=1: 22 if Baptmr (0x136, 1/1024 s since last edge) > Vbpmax 0x9A [8F70], else 22 if BAP_Intvl (0x10A) outside 0x04B0..0x06F7 | Edge spacing **2.88-4.28 ms** (117-174 Hz at 50 % duty) |
| 26 / 56 | MAF (`[R78+88]`/`[R78+8e]` are long-indexed) | If MAF_Raw (0x124) ≥ Vmafo1 0x2D00 [8F62]: 56 if ≥ Maxmaf 0xF500 [8F68] else 26 | MAF_Raw is only sampled when Cranking=0 (353e) or from PIP (28ae), so it stays below the limit in KOEO. Confirmed: ch6=0x3FF gave no code |
| 67 / 79 | NDS/A3C chA → 0x11A (decode 3b09-3b5a; flags change only if \|Δ\| ≤ 0x280 between samples) | ≥ 0xEE00: Indflg stays, A3C=0; 0x8B00-0xEDFF: A3C=0, Indflg=0 (**pass**); 0x6700-0x8AFF: A3C=1 and Indflg=1 → 67+79; < 0x6700: A3C=1 → 79. TRLOAD [0x9E5C]=3, so 67 = Ndsflg | **556..951** |
| 19 | KeyPwr ch2 → 0x10C | Pass if ≥ Vkypwr 0x3200 [8EAC] | **10-bit ≥ 200** |

**Output circuit checks.** Test_IO 7a76 toggles the bit in the output image; OpenCChk 7a91 writes 0x80 to a duty byte. Each check reads OCC (ch3 → 0x10E) before and after (50 ms of continuous A/D each), and posts the code if |ΔOCC| < limit. The limit is [0x8F86 + signed selector] = **0x0780 (30 counts of 10-bit)** for all five tested.

| Code | Output | Port bit |
|---|---|---|
| 81 | R47 b4 (AM2) | LIO b4 |
| 82 | R47 b3 (AM1) | LIO b3 |
| 85 | Purg_on_time 0x12D = 0x80, Purge_period 0x12E = 0x14 | CANP LIO b1, software PWM |
| 87 | R46 b7 (fuel pump) | LSO b7 (sets Code_87 Rc4.0, which then skips Sub68) |
| 84 | Egrdc hi R d3 = 0x80 | EVR LSO b2, PWM |

Codes 88 and 83 are skipped (Fan_enble [0x941C]=0, Hedfhp [0x941D]=0).

**FPM, FACT:** Fpm = Rdf.4 = Input_image bit 12 = **byte at 0x0930, bit 2** (26bd `ldb R51,[930]`, shifted left 2). 0x0930 is read every 1 ms. 0x092F is written every 1 ms with R47>>2 (2607).
- INFERENCE: 0x092F/0x0930 are an external memory-mapped I/O latch (write port / read port).
- Rdf.2 Ecadi = [0x930].0. Rdf.0/1 = LIO pins 0/1 (Psps_lvl = LIO b0).

## 4. Trouble-code queue and STO pulse train

**On-demand codes, FACT:**
- SaveTCode 7bb2 stores R1A into [0x342+R30] and increments R30, with at most 0x13 codes.
- In Sub45, if R30 = 0 then code **0x11 is stored first** (6f8b), then 0x00 as terminator (6f8f).
- Codes are 2-digit BCD bytes.

**Continuous codes, FACT:**
- updTCodes 76e0 has three inline bytes:
  - Byte 1: bits 0-2 = byte index into the KAM bit table at **0x7C4**; bits 3-7 = bit number + 1.
  - Byte 2: filter increment.
  - Byte 3: signed offset into the per-code tables: RAM filter counter **C14FIL = 0x1AA+off**, ROM thresholds [Rf2+0xC1+off] and [Rf2+0xD7+off], and KAM age counter **K14CNT = 0x7CA+off**.
- When the counter crosses its threshold, the KAM bit is set and K14CNT is zeroed. The Fmem_monitor bit 0x382 follows.
- 76c5-76dc: each warm-up cycle with Power_up and STI open increments 22 K14CNT bytes (they stop at 0xFF). Bits whose count is ≥ 0x28 (40) are cleared on the next update (7742-7751).
- At output time (70c4-7101): [0x356] = 0x15 if KAM is invalid (Vip_kam Rd8.6, set by check_KAM 2392 when the signature 0x700=AA, 0x7B0=C6, 0x7E2=75 is wrong). Otherwise it is 0x11, overwritten by the codes of each set bit in 0x7C4.., looked up via the table at **0x7143** (index starts at 1: `51 54 61 64 53 00 63 87 00 14 18 00 22 91 41 00 31 32 33 34 35 00 00 00 29 00 00 00 00 ff ff ff 95 96 56 66 67`), then bubble-sorted (7122).

**Building the pattern, FACT:**
- Vip_code (RD4, 16-bit) is built in the background:
  - Sub48 (700f) = a '1' bit (`orb Rd5,80`, then shift right).
  - Sub49 (7012) = a '0' bit (shift right).
  - R19 counts down from 16.
  - When the word is full, Sub51 (7026) sets Sto_code (Rd6.5) and Sto_trigger (R2B.2), saves state, and returns to the background loop (coroutine). It waits there while Sto_trigger=1 or (Onedigit_out and Sto_working).
- The bits go out LSB first, so the first bit built is the first bit sent.
- Per digit n (Sub46 6fe6): n × ('1','0'), then 3 × '0'. After the code's last digit, 4 more '0's (7006).
- Separator: R32 = 0x10 (70ba): one pulse.

**Bit output in the 1 ms ISR (HSO_continued 3440-352a, reached from 25f1, returns to 25f4 which writes R46 → LSO port 0x02), FACT:**
- Start of a word (34b4-352a): Sto_shift [0x386] = Vip_code; Sto_shift_cnt [0x38A] = 16 (with Goose Rd9.1, leading zeros are stripped first). The bit period Sto_delay [0x384] / Sto_high_delay [0x388] is:
  - **0x32DCD ticks = 0.5000 s** (slow)
  - **0x823 = 5.0 ms** if Sto_fast (Rd6.4, set from High_speed Rd6.0)
  - **0x341 = 2.0 ms** if Sto_hyper (R2C.4)
- Sto_time (RDA) and [0x389] hold now + period. Sto_trigger is cleared, so the background can build the next word (double buffering). **R46.5 = bit 0**; R46.5=1 means STO active.
- Every 1 ms: if hi8 = 0 and lo ≤ 0x4E3 (3 ms), program HSO at the exact time with `0x0E` = Reftime + remaining and `0x0D` = 0x2A (software timer, interrupt), advance Sto_time, and set Sto_holdoff (Rd8.0).
- The next ISR (25ba) skips the normal 1 ms re-arm while holdoff is set. At 3443: holdoff → Sto_pending (Rd8.4), INT_Mask &= 0x7F, holdoff cleared. **Two channel-10 HSO entries must therefore be pending together** (periodic + STO-timed).
- At the STO-timed interrupt: pending → INT_Mask |= 0x80, count--, shift right, output the new bit 0. When count reaches 0, Sto_working is cleared and the next word loads at once if Sto_trigger is set.

**Order of output, measured; logic FACT from Sub45:**
- Fast pass (High_speed): on-demand codes once, separator, continuous codes once.
- Then 4 s of zero bits, then the slow pass: on-demand list twice (Lowspeed_repeat), separator, continuous list twice.

**Measured slow timing (0.5 s per bit):**
- Pulse 0.5 s on.
- Within a digit: 0.5 s off.
- Between digits: 2.0 s off.
- Between codes: 4.0 s off.
- Last on-demand code to separator: **9.0 s off**.
- Separator to first continuous code: **5.5 s off**.
- Fast pass: same patterns ×1/100 (5 ms on/off, 20 ms between digits, 40 ms between codes; separator gaps measured at 60-65 ms start to start).

**Observable output for a clean pass with KAM valid** (`run_clean_kam_70s.txt`; times are approximate):
- 0.106 s: 2 ms ON, 2 ms OFF, 2 ms ON (hyper "5").
- 9.63-9.81 s: fast 11, 10, 11.
- Slow pulses (start times): 13.87, 16.37 (11); 20.87, 23.37 (11); 32.87 (10); 38.87, 41.37 (11); 45.87, 48.37 (11).
- Then the output-state-check mode.
- With fresh (invalid) KAM, continuous memory is **15** instead of 11.
- With the repo's default A/D values (all 0x200) and no BP/OCC/FPM modelling: 22 23 34 67 79 81 82 85 87 84 | 10 | 15.

## 5. Inputs needed for a clean pass (all verified in the emulator)

A/D values are 10-bit counts; the stored value is hi<<8 | lo&F0, i.e. 10-bit × 64.

| Channel | Input | Value used | Pass window |
|---|---|---|---|
| ch7 | TP | 0x0B0 | 100-250 |
| chA | NDS/A3C | 0x2C0, stable | 556-951 |
| chC | EVP | 0x060 | 60-138 |
| ch8 / ch9 | ECT / ACT | default 0x200 | 63-717 |
| ch2 | KeyPwr | default 0x200 | ≥ 200 |
| ch3 | OCC | changes with outputs (see below) | ≥ 30 counts of change |

- **OCC model used:** 0x100 + 0x30 × (number of ON outputs among LSO b7, LSO b2, LIO b4, LIO b3, LIO b1), tracked instantly. Dropping the PWM'd LSO b2 / LIO b1 from the model produces 84 and 85.
- **BP:** square wave on HSI bit 2, ~159 Hz at 50 % duty (an edge every 15700 states at 5 MHz).
- **STI:** HSI_Sample bit 3 = 0.
- **Other HSI pins:** PIP, VSS and IDM must not toggle (any static level works; 0xF7 and 0x00 both pass).
- **FPM:** [0x930] bit 2 = LSO bit 7 (fuel pump on).
- **KAM 0x700-0x7FF** must be kept across "key cycles" to get 11 rather than 15 in continuous memory.

## What the emulator must model for A9L KOEO

1. **Non-sticky Z for SBBB** (and probably ADC/SBB in general). Without this, KOEO hangs at 0.1 s.
2. **0x0B HSI_Sample** returning live pin levels. The default should be STI open (bit 3 = 1); the repo's 0 means "STI grounded".
3. **HSI FIFO:**
   - An entry of (8-bit pin snapshot, 16-bit timer) is created on each transition, both edges, of a line in 0x0C.
   - 0x0A bit 2 = not empty.
   - 0x0E/0x0F give the head entry's time; a read of 0x0D returns the state and pops.
   - Depth: at least 6 (17 ms of `di` with 318 edges/s).
4. A **BP frequency source** on HSI2.
5. Per-channel A/D inputs, and **OCC (ch3) as a function of the actuator outputs**, including the software-PWM'd LSO b2 and LIO b1.
6. **External I/O at 0x092F (write) / 0x0930 (read)**, with 0x930.2 = fuel pump monitor. Without it you get code 96 (or 95).
7. The HSO CAM must hold and fire **two pending cmd 0x2A entries**. The emulator already does.
8. Observable output: **LSO port 0x02 bit 5 = STO**, 1 = pulse. Written in the 1 ms ISR at 25fe.
9. KAM retention over resets.

## Open questions

- 8061 HSI FIFO depth and overflow behaviour (IO_Status bit 1).
- Which events raise INT bits 7 (201E), 3 (2016) and 6 (201C). A9L uses only 201E and also polls.
- Whether the time read latches a snapshot, and whether read order matters in hardware.
- Electrical polarity of STI and STO (pin vs connector).
- Whether HSI_Data includes pins outside the mask. A9L would only test this through Last_HSI.4 (BOO), and Bihp=0, so it is not exercised.
- ADC Z behaviour: SBBB is supported by the code, the other forms are untested.
- What 0x92F/0x930 actually is.

Files are in `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-a9l-koeo/`:
- `emu/` — scratch copy of the emulator with the switchable Z flag, HSI FIFO, OCC and FPM models, and the harness `emu/src/bin/koeo.rs`.
- `run_*.txt` — the run logs.
- `cal.py`, `decode.py`, `scan.py` — calibration decoder, pulse-train decoder, ROM idiom scan.

Example run: `NONSTICKY=1 FPM=1 BPHALF=15700 OCC=1 PULSES=1 koeo A9L.bin 70 f7 "7=0b0,a=2c0,c=060"`, with `PRERUN=3` for valid KAM.