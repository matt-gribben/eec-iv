# KOEO self-test and STO trouble-code signalling for the A9L (8061, GUFB-family strategy): report and decoder spec

I worked out the STO waveform in two ways. The A9L listing gave the instruction-level behaviour and timer constants. Ford's GUFB strategy book (FoMoCo 1989), which I found in the corpus, gave the flowcharts and calibration meanings. The service sources fill in the technician view.

Two things matter most for the build:
- **Bit cells.** The ROM sends codes as a bit stream in fixed cells: 0.5 s slow, 5 ms fast, 2 ms "hyper". A pulse is one ON cell followed by one OFF cell.
- **A healthy run** gives `11` for on-demand and for continuous memory. The continuous section is `15` instead if the KAM signature bytes are not valid.

A9L runs a GUFB-family strategy. **INFERENCE**: the variable names in the listing match the book (STIFLG, VIPKAM, VIP_FP_OVERRIDE, VTAP5, V_FPMDLY, OCCDT), and the KOEO flowchart in GUFB §26-2/26-3 matches the listing step for step. The GUFB book's typical calibration values are not the A9L values. Where they differ, the A9L ROM bytes below govern.

## 0. Sources and how they are graded

| Tag | Source | Grade |
|---|---|---|
| LST | `emulator/testdata/A9L_lst.txt`, cited by ROM address. I trust the instructions; the community comments are often wrong, so I don't rely on them. | FACT for instruction semantics |
| ROM | `09-calibrations/.../A9L.bin` (32 KB, file offset = addr − 0x2000). I dumped the calibration bytes myself. | FACT |
| GUFB | `10-sources/pdfs/GUFB-strategy-book.txt`, Ford strategy book, "SELF-TEST VIP" chapters 24–31. Cited by Ford page; the page number is the footer printed after each page's text. | FACT for the GUFB strategy family |
| SMP | `pdfs/self_test_standard_motor_1998.pdf`, Standard Motor *Service Tips* 4Q 1998, pp. 1–3 | FACT, aftermarket service source |
| CC | `EEC-IV_CalibrationConsole_DAC_CourseText_1988.pdf`, glossary | FACT for definitions |
| CL98 / CL97 | Cloud, `ford_eectch98_cloud_1998.pdf` and `ford_eectec10_cloud_1997.pdf` | community compilation |
| HB | `EEC-IV_hbook` JPGs, Ford Custom IC Pocket Reference Guide (Jan 1991), OCR'd | FACT for hardware |
| CORPUS | `research/06-diagnostics/*.md` | secondary |
| RUN | `scratchpad/research-lso/run_grounded.txt`, another agent's emulator run with STI grounded | observation only |

Searched with no self-test content found: the 8061 Software Manual dump (no STO/STI/self-test text), HWREF (no hits), and HB except page 41.

Scratch model of the encoder: `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-selftest/sto_model.py`. It encodes my reading of the listing in code. It is **not** independent confirmation.

---

## 1. KOEO procedure

### 1.1 STI: how it is activated and what logic level the ECU sees

- **FACT (service).** The tech jumpers STI to SIG RTN, or to ground.
  - SMP p.1: "The single wire connector is designated as the STI or Self Test Input terminal. If you connect this terminal to a good ground, and turn the ignition to the 'ON' position, you will notice several events…"
  - Pins: STI = PCM pin 48, SIG RTN = 46, STO/MIL = 17 (CL98 Table, pdf p.20–21; CL97 pdf p.12; HB p.41 J1 pinout "17-STO … 48-STI").
- **FACT (GUFB 21-19).** "STIFLG = Flag indicating the state of STI (1 -> low, Self-Test requested; 0 -> high, Self-Test not requested)."
- **FACT (LST 3bf8–3bfe).** The code sets `Stiflg=1`, then clears it `if (B3_HSI_Sample = 1)`. So **Stiflg = NOT HSI_Sample(0x0B) bit 3**.
  - STI grounded: R0B.3 must read **0**.
  - STI open: R0B.3 reads **1**. **INFERENCE**: there is an on-board pull-up.
  - STI is **polled** from R0B in a background task. Self-test entry does not need an HSI interrupt or a FIFO entry.
  - Many listing comments ("STI input is high" at 6e7a, 6e9b, 6eb8) have the sense inverted. Ignore them.
- **FACT (LST 69f2).** `Tsstil` (0x1C8) is a 1/8-s timer counting while Stiflg=1. Only KOER entry uses it, and requires ≥ 8 counts, i.e. 1 s (6ecb). GUFB 25-2 agrees: "STI INPUT=LOW > 1 SEC".

### 1.2 Entry and exit conditions (A9L)

**KOEO entry: FACT (LST 6ec0, 6f0c–6f14).** All of these must hold:
- `Cranking=1` (Ra1.7). This is crank mode, which includes engine stopped. LST 37b5 sets it when RPM < 50.
- `Stiflg=1`.
- `Disable_nostart=0`.

There is **no STI time qualification** for KOEO.

GUFB 25-2 lists "TIME SINCE POWER-UP > 4 SEC". In the listing the 4-s wait happens *inside* Do_KOEO, after the hardware tests (§1.3).

**KOEO exit: FACT (LST 6e60–6e74; GUFB 25-4).** The ECU reboots (jump 8440) if either:
- STI is released (`Stiflg=0`), or
- the engine leaves crank mode.

If STI is released **while codes are being output** (`Sto_working=1 or Sto_trigger=1`), `clear_KAM` runs first (77a0 zeroes 0x7C4–0x7E0).
- GUFB 28-8: "IN ENGINE-OFF CODE OUTPUT MODE … AND SELF-TEST NOT REQUESTED … ERASE ALL KAM CODE … This means during the output of any codes in Engine-Off Self-Test; service codes, separator pulse, and continuous codes."
- SMP p.2: "remove the ground from the STI terminal while you're in the KOEO self test and the 'Check Engine' light is flashing codes."

**After exit: FACT (LST 8475–847b).** The ECU sets `Disable_nostart=1`, so KOEO cannot rerun until power-up (2149 clears R2a).
- Re-grounding STI with the engine off then sets `Wigflg` (6f0f → 6f4a). This is the wiggle/continuous-monitor DTM: STO stays on while a fault is present (LST 7695–769f; GUFB 24-2).

**No bulb check under STI. FACT (GUFB 21-20; LST 83dd).** "STIFLG = 1 — DO NOT DO MIL LOGIC."
- Do_KOEO turns STO off at entry (LST 7810; GUFB 26-2 "TURN STO OFF").
- SMP p.1: "The 'Check Engine' light (if equipped) will turn off, the fuel pump will run briefly, the cooling fan(s) will run briefly (if controlled by the ECM), and all of the other ECM-controlled actuators will be switched on and off one time."

### 1.3 Engine-off sequence (A9L procedure table at 0x7168, index R38)

GUFB 26-2/26-3 gives the flowchart. The LST addresses are below. All are **FACT**.

| R38 | Routine | Action |
|---|---|---|
| 0 | Do_KOEO 780d | First pass only (`Disable_eolt`): Reset_STO, then HW_Check 827d (ALU/mul/div/norm/stack tests, then RAM test writing AAAA/5555 over **0x100–0x8FE**), then Do_Csum 7844. Do_Csum sums words 0x2000–0x9FFE; a non-zero sum saves code **15**. If no code was saved, it sends the 2-ms "hyper" burst. After that it waits until **Pump=0 and Vip_enable=1**. Vip_enable needs Putmr ≥ 0x1000, about **4.0 s** (6e54–6e5d). |
| 1 | Sub102 808c, param 0x0008 | Waits until Vip_timer (1/8 s) > 8, i.e. **≈1.0–1.125 s**. |
| 2 | Test1 7870 | Checks ECT (61/51/21), BP (22) and MAF (56/26). |
| 3 | Test2 78d2 | Checks TP (63/53/23) via Sub67, then ACT (64/54/24), EVP (31/32/34/35), NDS (67), A/C (79), PSPS (52, skipped on A9L) and IVPWR (19). |
| 4 | Sub70 79e4 | Runs the OCC tests (§3.1), then sets `Kam_codes`, then **Sub99 sets High_speed, Low_speed and Lowspeed_repeat** (8079). |
| 5–6 | Sub68/Sub69 79ad/79ce | Fuel-pump circuit test (96/95), 2 × V_fpmdly. |
| 7 | Sub45 6f83 | Code output: fast, then slow (§2). |
| 8–9 | Sub75/Sub76 7b01/7b1b | Output State Test. Waits until `Sto_working=0`, then loops. |

GUFB 26-2 notes: "FUEL PUMP CKT TEST MUST BE PERFORMED AFTER OCC TEST".

**FACT (GUFB 26-2).** "SEND TWO 2MS PULSES ON STO, 2MS BETWEEN PULSES" happens after the ROM test passes, followed by "PUTMR > 4 SEC" and "FUEL PUMP TURNED OFF (TIMED OUT)".

**Abort path. FACT (LST 837e, 781c; GUFB 26-2).** If HW_Check fails, `Disable_nostart=1` and Do_KOEO loops on Set_STO. GUFB: "TURN STO ON CONTINUOUSLY AND EXIT". The result is **STO solid on, no codes**.

### 1.4 Time from STI to the first slow code pulse (A9L)

All INFERENCE: the sum of the listing delays plus my cell counts.

**(a) STI grounded before key-on:**

| Step | Time |
|---|---|
| Putmr wait | 4.0 s |
| Sub102 | ≈1.1 s |
| OCC: 5 outputs × 2 × 50 ms | ≈0.5 s |
| Fuel-pump test: 2 × (2.0–2.125 s) | ≈4.1 s |
| Fast block | ≈0.24 s |
| 8-cell slow lead-in | 4.0 s |
| **First slow pulse** | **≈14 s** after key-on |

The whole slow sequence for a healthy run ends about 35 s after that, so roughly 50 s total. SMP p.2 is consistent: "The KOEO test takes less than two minutes."

**(b) Key already on more than 4 s with the pump timed out, then STI grounded:**
- KOEO is entered on the next background pass, with no debounce.
- Total ≈ 0.1 + 1.1 + 0.5 + 4.1 + 0.24 + 4.0 ≈ **10 s**.

The pump prime timeout is "normally 1 sec" per the LST comment at Vip_fp_override (0xD9.0). It is not confirmed from the code.

### 1.5 Output order, repeats, pass code, separator, digit era

**Sequence. FACT (GUFB 24-2).** "If all sensors are within expected ranges, a '11' code is issued. Codes are repeated … After the service codes, a single pulse occurs to signal the technician that the next set of codes will be from the continuous test. Continuous test codes are issued using the same format as the service codes, and are also repeated. Finally, the test enters the 'output state test'…"

**Repeat structure. FACT (SMP p.2).** "the ECM will flash each code once, and will repeat the sequence a second time." The whole list repeats, not each code.

**FACT from the instructions (LST 6fa7–6fe1, 70b8–711b).** The full stream is:

| Block | Content |
|---|---|
| Fast | on-demand list ×1, then 4 zero cells, separator "10", continuous list ×1, then flush |
| Slow | 8-cell lead-in, on-demand list ×2, 10 zero cells, separator "10", continuous list ×2, then flush |
| After | Output State Test |

**Pass code. FACT (LST 6f86–6f8e; SMP p.2).**
- The pass code is `11`, inserted only when the hard-code table is empty.
- The continuous table defaults to `11` (70cd).
- The continuous section becomes `15` when `Vip_kam=1` (70c4–70ca).
- SMP: "pass code of 11 or 111, depending on the system".

**Separator. FACT (LST 70ba).** It is literally code `0x10` run through the normal code encoder: one pulse, then a zero-pulse second digit. That is why STAR shows "10". GUFB 26-25 uses the same convention: a single-pulse group shows as "Code 10", two pulses as "Code 20".

**Hard-code order. FACT (LST 6f93–6fa5, 7bb2).** Hard codes are output in **detection order** and are **not sorted**:
- 15, ECT, BP, MAF, TP, ACT, EVP, 67, 79, 52, 19, then the OCC codes 81/82/85/87/84, then 96/95.
- The table holds at most 19 entries.

**Continuous-code order. FACT (LST 7122).** Continuous codes are bubble-sorted ascending.

**2-digit vs 3-digit.**
- A9L is 2-digit. **FACT**: codes are BCD bytes and Sub46 encodes two nibbles.
- SMP p.2: codes "may be two or three digit codes, depending on the model year."
- **UNKNOWN**: the 3-digit encoder. No 3-digit listing is in the corpus. **INFERENCE**: the same cell scheme with three nibbles.

**Code 10 / goose (KOER only). FACT (GUFB 24-2).** "A single output pulse is sent to signal the test operator to 'goose' the throttle … If no RPM change is detected, a special code (code 77) will be sent."
- KOER ID: "(=no. of cylinders/2)".
- **FACT (LST 6f65)** for A9L: Vip_code = (0x5510 − PIPsC) >> (itself). PIPsC = 8 (ROM 0x9E61), giving **0x55, i.e. 4 pulses**.
- In GUFB 30-2 code "10" also means "CYL #1 LOW" in cylinder balance. That is KOER only, so in KOEO "10" is always the separator.

---

## 2. Exact STO signalling

### 2.1 Mechanism. FACT (LST 3440–352e, 6fe6–704f, 77ac–77bd)

**Encoder side (background coroutine):**
- The encoder runs inside the self-test background task. It packs bits into the 16-bit `Vip_code` (0xD4).
- Sub48 sets bit 15 (a "1"); Sub49 shifts right (a "0" if bit 15 was not set).
- After 16 bit-calls (R19 counts down from 0x10) it hands the word over: it sets `Sto_code` and `Sto_trigger` and yields.
- It builds the next word while the current one is being sent.

**Serializer side (1-ms ISR):**
- The software-timer ISR I_HSO_1 (25b9) uses HSO cmd 0x2A on channel 10, rescheduled every 0x1A1 ticks.
- It jumps to HSO_continued (33e1), which latches the word.
- It sends **LSB first**, one bit per cell: bit = 1 means `Sto_state` (0x46.5) = 1, i.e. STO active.
- At 25f7–25fe the ISR copies 0x46 to **LSO_Port (R2)**. The `xrw R50,0` there is an identity, so **R2.5 = Sto_state with no inversion**.

**Cell timing:**
- The cell length is 24-bit absolute time (Sto_time 0xDA plus Sto_high_time).
- It advances by a fixed delta per bit (3493), so there is no drift within a word.
- It re-anchors to the current time at each word start (3501–3513).
- When within 0x4E3 ticks (3.0 ms) of a cell end, the code schedules a precise HSO ch10 interrupt at Sto_time and sets `Sto_holdoff`. The next ISR sets `Sto_pending`; the one after outputs the bit.
- **INFERENCE**: edges land on Sto_time or up to about 1 ms late.

**Tap point.** Decode from **writes to R2 (LSO_Port) bit 5 at 25fe**, not from R46. RUN shows R46.5 going 1→0 inside one pass (3521, 3527) without any port write.

**Tick = 2.4 µs at 15 MHz.** FACT: HB p.3, "15 … 2.4"; LST header, "15Mhz Clock (2.4 uS HSI/HSO)".

| Mode (flag) | Delta loaded at 34e8–34ff | Cell |
|---|---|---|
| Slow | 0x3_2DCD = 208 333 ticks | **0.5000 s** |
| Fast (`Sto_fast` = D6.4, copied from High_speed D6.0 at 702a–7030) | 0x823 = 2083 ticks | **4.999 ms** |
| Hyper (`Sto_hyper` = 2C.4) | 0x341 = 833 ticks | **1.999 ms** |

The slow/fast ratio is exactly 100. **FACT**, and it matches the CORPUS claim "fast ~100× slow".

### 2.2 Code encoding in cells. INFERENCE from the instructions, executed in sto_model.py

Sub46 turns a code with tens digit T and ones digit U into this cell sequence:

`T × [1,0]` + `000` + `U × [1,0]` + `000` + `0000`

| Interval | Cells | Slow | Fast |
|---|---|---|---|
| Pulse ON | 1 | 0.5 s | 5 ms |
| OFF between pulses within a digit | 1 | 0.5 s | 5 ms |
| OFF between digits (falling edge to next rising edge) | 4 | **2.0 s** | 20 ms |
| OFF between codes | 8 | **4.0 s** | 40 ms |
| OFF before separator pulse | 8 + 10 = **18** | 9.0 s | 8 + 4 = 12 cells = 60 ms |
| OFF after separator pulse (empty second digit) | 1+3+3+4 = **11** | 5.5 s | 55 ms |
| Fast to slow transition | rest of the fast word + **8 slow zero cells** (R19=8 at 6fba) | ≥ 4.0 s | — |
| End | flush of the last partial word: up to 15 trailing zero cells | ≤ 7.5 s | — |

**Corroborated by documents:**
- 0.5 s pulses, ~2 s between digits, ~4 s between codes: SMP p.2, "A pause, approximately four-seconds in length occurs between codes"; CORPUS tables §3.
- The two 2-ms pulses: GUFB 26-2.

**CONFLICT on the separator gaps.**
- SMP p.2 says "A pause of approximately 5 to 7 seconds followed by a single flash."
- CORPUS (FTE-sourced, secondary) says 6–9 s before and after.
- The listing gives 9.0 s before and 5.5 s after.
- The A9L listing governs for the emulator. The decoder windows below cover all three.

**Gaps only get longer.** If the next word is not queued at a word boundary, the code goes to `3467 → 3527`: STO off until the next ISR latches it (LST 3461–3467). Pulse widths stay exact to within about 1 ms.

### 2.3 Hyper (EOLT) burst. FACT (LST 7826–7832; GUFB 26-2)

`Vip_code=5` with `Goose` set strips the leading zeros (LST 34d4–34e2). It sends cells **1,0,1,0 at 2 ms**: ON 2 ms, OFF 2 ms, ON 2 ms, then off.
- Sent only if the ROM checksum passed, on the first KOEO entry after reset.
- "EOLT" (End-Of-Line Test) is the listing's name for the flag `Disable_eolt`.
- This is not a trouble code.

### 2.4 Polarity

- **FACT (LST 77ac/3521 and comments).** `Sto_state=1` / R2.5=1 means "STO ON / MIL ON". GUFB 26-25 calls this state "STO high" ("With STO high, move throttle…").
- **INFERENCE (SMP p.2).** At the pin, an active STO pulls the line **low** through a low-side driver: "connect the positive lead to the battery positive terminal. Connect the negative lead to the STO … count either the meter's needle sweeps".
  - So: register 1 = lamp lit = STO pin near ground.
- **FACT (CL98 p.25, LOS).** When the hardware watchdog fails, the LOS table includes "Self test output ON", i.e. steady.

### 2.5 Other STO activity a decoder must not read as codes. FACT

- **Output State Test (LST 7b1b–7b9e; GUFB 26-25; SMP p.3):**
  - The ECU toggles STO together with outputs SCVAC, SCVNT, WAC, CANP, AM1 and IAC (xor 0x1A71 on R46/R47).
  - A toggle happens when TP rises above **Vtap5** and then falls below **Vtap6**. ROM 0x8EBE = 0x6400 (≈1.95 V) and 0x8EC0 = 0x5780 (≈1.71 V).
  - There is a 10-minute timeout (Outtmr > 0x258).
  - Fan-request feedback: if Fan_enble/Hedfhp = 1, holding the throttle Vlfntm/Vhfntm (80/120 eighths = 10/15 s) produces Sub42 "10" or Sub43 "20" slow single pulses. GUFB 26-25: "approx. 10 sec … approx. 15 sec". On A9L both enable bytes are 0 (ROM 0x941C/0x941D), so this does not occur.
- **HW-fail hang:** solid on (§1.3).
- **Wiggle mode:** solid on while a fault is present.
- **Normal MIL:** steady bulb check in crank mode until PIP if MILLIM ≠ 0. With an FMEM fault, MIL flashes with period MILTM1 after FMDTM (GUFB 21-18 to 21-20; LST 83dd–8432).
- **Knock:** CL98 p.25 says some systems pulse SES/STO to set knock threshold. **INFERENCE**: not on A9L, which uses KTS on HSO ch9 (LST header).

---

## 3. KOEO checks, VSN/OCC, and range codes for A9L

A/D values are left-justified 16-bit. The 10-bit count is raw >> 6, and V ≈ count/1023 × 5. Check: TAPMIN 0x0A00 = 40 counts and TAPMAX 0xF780 = 990 counts, exactly the GUFB 26-11 typical values.

### 3.1 Output Circuit Check (the VSN). FACT (GUFB 26-18 to 26-22; LST 79f9–7ad5)

GUFB 26-18: "The OCC uses special module hardware to test certain output channels for open circuits/shorted drivers. The hardware consists of a resistor-divider network which is fed back into an A/D channel. … Outputs are then turned on and off, one at a time, and the A/D channel is used to determine the change in voltage associated with each."

On A9L:
- The ECU reads **OCC = A/D ch 3** (OCC_Raw 0x10E) after a **50 ms** read loop (Sub73: 0x5161 = 20 833 ticks = 50.0 ms).
- It toggles the output, waits another 50 ms, and compares |ΔOCC| to the limit at 0x8F86 + signed offset.
- **All tested limits are 0x0780 = 30 counts ≈ 0.147 V.** The GUFB typical value is 25–30 counts.
- OCC_Raw is an instantaneous sample. **INFERENCE**: the real network has RC filtering, so the PWM-driven CANP/EVR (set to 0x80 duty during the test) give a mean shift.

| A9L test (order) | Output driven | Code | Limit address |
|---|---|---|---|
| 1 (only if Thrmhp=1; ROM 0x9E65 = 1) | R47 mask 0x10 | **81** | 0x8F7C |
| 2 (only if Thrmhp=1) | R47 mask 0x08 | **82** | 0x8F7E |
| 3 | Purge duty [0x12D] = 0x80 | **85** CANP | 0x8F84 |
| 4 | R46 mask 0x80 (fuel pump) | **87** FP | 0x8F86 |
| 5 (only if Vegrbp=0) | Egrdc high byte [0xD3] = 0x80 | **84** EVR | 0x8F82 |
| EDF/HEDF | skipped: Fan_enble = Hedfhp = 0 | (88/83) | — |

**CONFLICT on the names of 81/82.**
- GUFB 26-18 says OC1 = AM2 → 81 and OC2 = AM1 → 82.
- GUFB 30-3 says "81 AIR MANAGEMENT 1(AM1)" and "82 … AM2".
- The A9L listing header names R47 bit 3 AM1 and bit 4 AM2. Use the port bits above as the authority.

If code 87 is set, the fuel-pump test is skipped (7a1f–7a2e, 79b4).

### 3.2 Fuel-pump circuit test. FACT (GUFB 26-23; LST 79ad–79d9)

- The ECU turns the pump ON (Vip_fp_override) and waits **V_fpmdly**. A9L ROM 0x8ECE = 16 eighths = **2.0 s**. It then requires FPM = 1, else **96**.
- It turns the pump OFF and waits 2.0 s again. It then requires FPM = 0, else **95**.
- On A9L, V_fpmflg = 1 (ROM 0x8ECD), so the test runs.
- **FPM is Rdf bit 4**: the debounced Input_image high byte, built at 26bd–26e9 as `([0x930] << 2) | (R3 & 3)`.
  - **INFERENCE**: FPM = **bit 2 of the memory-mapped input byte at 0x930**. The emulator must make that bit follow the pump relay (R46.7).

### 3.3 Sensor and switch windows, A9L ROM values

Logic is from GUFB 26-6 to 26-17 and LST. The open/short check comes first; the range check runs only if no open/short code was set (`R32 == R30`, LST 7881).

| Input (A/D ch) | Code if… | A9L threshold (ROM addr) |
|---|---|---|
| ECT (8) | 61 if < min; 51 if > max; 21 if outside window | 0x0A00 / 0xE9C0 (0x8ED8 / 0x8EDA) = 0.196 / 4.570 V; window 0x0FC0–0xB340 (0x8F52 / 0x8F50) = **0.308–3.504 V** |
| ACT (9) | 64 / 54 / 24 | same values (0x8EC2 / 0x8EC4, 0x8F4A / 0x8F48) |
| TP (7) | 63 if < 0.196; 53 if > 0.0F780 = 4.839 V; 23 outside window | window 0x1900–0x3E80 (0x8EB6 / 0x8EB8) = **0.489–1.222 V** (closed throttle) |
| MAF (6, MAF_Raw 0x124) | 26 if ≥ Vmafo1; 56 if ≥ Maxmaf | **0x2D00 = 0.880 V** (0x8F62); 0xF500 = 4.790 V (0x8F68) |
| BP (HSI bit 2) | 22 if Baptmr > Vbpmax, or BAP_Intvl (0x10A) outside window | Vbpmax = 154 ms (0x8F70); window **1200–1783 ticks** (0x8F5C / 0x8F5E); test enabled by 0x947B = 1 |
| EVP (12), sonic EGR (Egr_type 0x97D9 = 0) | 31 if ≤ 0.196 V; 32 if < 0.293 V; 34 if > 0.674 V; 35 if ≥ 4.814 V | 0x8F0A / 0x8F0E / 0x8F10 / 0x8F0C |
| NDS/A3C (10), TRLOAD = 3 (manual, 0x9E5C) | 67 if Ndsflg = 1; 79 if A3C = 1 | need **2.72 V ≤ NDS < 4.65 V** (see notes) |
| IVPWR (2) | 19 if Key_Pwr < Vkypwr | 0x3200 = 200 counts (0x8EAC). GUFB 26-16: "RECOMMENDED VKYPWR VALUE: 200 COUNTS (5.47 VOLTS)" |
| PSPS | 52 | not tested: Pspshp = 0 (0x93BC) |

Notes on these rows:

- **MAF.** GUFB 26-13 checks "IMAF => VMAFO1 → (IMAF => VMAMAX ? 56 : 26)". The GUFB dictionary label "MAF ENG. OFF VIP LOW LIMIT" is misleading: the value is the engine-off *maximum*.
- **BP.** GUFB 26-10 compares "VPBDL1 <= MDELTA <= VBPDL2", in ticks (15 MHz). The GUFB defaults are 1200/1563, and its VBPMAX shows both "15 MS" and "0.15 SEC" (internal CONFLICT).
  - **INFERENCE**: CC glossary (pdf p.161) defines "MDELTA Latest SCAP half period". So the window is a half period of **2.88–4.28 ms**, i.e. **≈117–174 Hz**. A ~159 Hz BP square wave on HSI bit 2 passes.
  - I did not verify how the HSI handler writes BAP_Intvl. The HSI team should confirm the half-period units.
- **EVP thresholds.** EVP ≤ 0x0A00 (0.196 V) gives 31. Below 0x0F00 (0.293 V) gives 32. Above 0x2280 (0.674 V) gives 34. At or above 0xF640 (4.814 V) gives 35. So the pass window is **0.293–0.674 V**. GUFB 26-14, "SONIC" branch.
- **NDS/A3C (LST 3b09–3b5a).** The decode depends on how stable the reading is:
  - If |ΔNDS| between reads is ≤ 0x280, the flags are recomputed: below 2.01 V means A/C on and neutral; 2.01–2.72 V means A/C on and drive; 2.72–4.65 V means **A/C off and neutral**; 4.65 V and above means A/C off and drive. Ndsflg = Indflg.
  - If the reading moves more than that, the flags are not recomputed.
  - **INFERENCE**: this reading uses jc = jump-if-≥. SAD's printed comparator at 3b26 is backwards.

Related codes and checks:
- **Code 15. FACT (GUFB 26-6; LST 7844–7866, 786a).** "A specific location will contain checksum such that sum of correct ROM contents (including checksum)=0." A9L sums words 0x2000–0x9FFE; I computed the sum of the shipped A9L.bin = **0x0000**, so it passes. In continuous memory, 15 means KAM invalid (GUFB 30-2: "ROM TEST FAILED/KAM IN CONTINUOUS").
- **KAM qualification. FACT (GUFB 26-24; LST 235d–2392).**
  - KAMQA/B/C = 0xAA / 0xC6 / 0x75 at **0x700 / 0x7B0 / 0x7E2**. If they are wrong, the ECU sets VIPKAM, re-initializes KAM and writes the pattern.
  - GUFB: "VIPKAM INITIALIZED TO 0 ON POWER-UP."
  - A zeroed or fresh emulator KAM therefore gives continuous **15** on that power-up. The next key cycle, with KAM kept, gives 11.
- **Continuous codes cannot appear from an engine-off run. FACT (GUFB 25-3).** The continuous test needs "IN UNDERSPEED OR RUN MODE".
  - A continuous code table entry maps a KAM bit to a code via a table at 0x7143, indexed from 1. The bits are read MSB-first from bytes 0x7C4 onward:
    - 0x7C4: 51 54 61 64 53 – 63 87
    - 0x7C5: – 14 18 – 22 91 41 –
    - 0x7C6: 31 32 33 34 35 – – –
    - 0x7C7: 29 – – – – ff ff ff
    - 0x7C8 bits 7–3: 95 96 56 66 67
  - Code erase: GUFB 24-2 says "not recurred in 20 engine warm-up cycles"; GUFB 28-8 says "WARM-UP COUNTER(N) >= 40" (internal CONFLICT). The A9L counters are at 0x7C9+ (LST 76c5). The A9L threshold is **UNKNOWN**.
- **Not in A9L KOEO:** 98 ("HARD FAULT PRESENT", ER only, GUFB 30-4) and 52 (PSPS absent).

---

## 4. Emulator prerequisites (A9L)

| Requirement | Failure symptom if missing |
|---|---|
| RAM is read/write over 0x100–0x8FE, and the ALU, mul/div, norm and push/pop tests are correct | STO solid on, no codes |
| ROM image is unmodified | no 2-ms burst, hard 15 |
| HSO ch10 software-timer interrupt works: periodic 1 ms reschedule (25bd), plus an extra precise event at Sto_time, plus the Sto_holdoff → Sto_pending two-interrupt handshake | codes stall |
| Putmr and Vip_timer timebases are correct | wrong delays; KOEO may never start |
| R0B.3 tracks the STI pin live, low = grounded | no entry, or unexpected exit/clear |
| Fuel pump prime times out with no PIP | Do_KOEO waits forever |
| A/D channels 2, 3, 6, 7, 8, 9, 10, 12 are inside the §3.3 windows | 19, 81–87, 26/56, 23/53/63, 21/51/61, 24/54/64, 67/79, 31–35 |
| BP edges arrive at about 159 Hz | 22 |
| OCC (ch 3) moves ≥ 0.15 V per tested output | 81 82 85 87 84 |
| FPM (0x930 bit 2) follows the pump | 95/96 |
| KAM signature is valid | continuous 15 |

**What RUN shows (observation only; cause not established):**
- Reset_STO at 12.9 ms (labelled).
- One word started at 34c8; 3521 was hit twice.
- STO then stayed on with `Rd6=08` (Sto_working), `Rd4=4000`, `R2a=04`. That is the hyper word after leading-zero stripping, stuck on its first cell.
- **Candidate causes:**
  - the HSO ch10 event at Sto_time is not raised;
  - the second interrupt after holdoff never arrives;
  - the 24-bit Reftime/Sto_time comparison at 3469–348a is never satisfied.
- **The run's time column is suspect.** R2a=04 (Vip_enable) is set at about 2 s. Its only setter (6e5d) needs Putmr ≥ 0x1000, about 4 s. So either the ms column or the emulated Putmr rate is off by about 2×. Do not use that run's absolute times as evidence.

---

## 5. STO decoder spec

**Input.** Each write to LSO_Port (R2) and its emulated time; level = bit 5. Optionally a pin view with active = low; the logic below uses active = 1.

**Step 1: pulses.** On 0→1 record t_on. On 1→0 compute w = t − t_on and classify:

| Width w | Class | Meaning |
|---|---|---|
| 1.0 ms ≤ w < 3.5 ms | H | hyper/EOLT |
| 3.5 ms ≤ w < 40 ms | F | fast, unit u = 5 ms |
| 0.25 s ≤ w < 1.2 s | S | slow, u = 0.5 s |
| w ≥ 1.2 s | LEVEL | not a code: output test, hang, wiggle, bulb check, LOS |
| anything else | GLITCH | log and ignore |

If STO stays on for more than 1.2 s without falling, emit LEVEL_ON immediately. This catches the HW-fail hang.

**Step 2: gaps.** g = t_on(next) − t_off(prev), only between pulses of the **same class**. A class change F→S or S→F ends the current code and the current block.

| Gap meaning | F (absolute) | S (absolute) |
|---|---|---|
| Same digit (nominal 1u) | g < 12 ms | g < 1.25 s |
| Next digit (nominal 4u) | 12 ≤ g < 30 ms | 1.25 ≤ g < 3.0 s |
| Next code (nominal 8u, 11u, 18u) | g ≥ 30 ms | g ≥ 3.0 s |
| End of stream | g > 20 s | — |

Gaps only stretch, never shrink, so make lower bounds firm and upper bounds generous. The fast-mode windows are absolute to absorb the ~1 ms ISR quantization. Upper bounds are not used except for end of stream.

**Step 3: codes.** Digits are pulse counts. code = decimal concatenation of digit groups (2 groups on A9L; N in general). If a code has a single group, report it STAR-style as `group×10` and flag it `single_group`. The separator then reads `10` naturally.

**Step 4: KOEO parse.**
1. Optionally an H block of 2 pulses. GUFB: two 2-ms pulses, 2 ms apart (gap 1–4 ms). Its presence means ROM OK.
2. The F block: `hard[]`, then `10`, then `cont[]`, each once.
3. The S block, starting ≥ 4 s after the F block ends: `hard[] hard[]` `10` `cont[] cont[]`.
   - Split each half at the separator and require the two copies to match.
   - Note: if a list has odd length or does not match, report a stream error.
4. Cross-check: fast lists = slow lists, `hard` in detection order, `cont` ascending.
5. Validity: `hard==[11]` means on-demand pass; `cont==[11]` means no continuous codes; `cont==[15]` means KAM invalid or interrupted.
6. After the S block, the stream either goes quiet or shows LEVEL toggles (output test).
7. KOER (not needed now): the ID is a single S group of cyl/2 pulses (A9L: 4), then a single S pulse for goose, then codes.

**Step 5: output.**

`{eolt_ok, fast:{hard,cont}, slow:{hard,cont}, consistent, terminal_state (QUIET | LEVEL_ON | OUTPUT_TEST_TOGGLES), timings[]}`

---

## 6. Expected healthy A9L KOEO

Conditions: STI grounded before key-on, all §4 stimuli inside their windows, KAM signature valid.

1. Shortly after reset: H burst. ON 2 ms, OFF 2 ms, ON 2 ms.
2. About 10 s later (§1.4 (a)): the **F block**, times relative to its first edge:

| Edge | Time | Meaning |
|---|---|---|
| ON | 0–5 ms | |
| ON | 25–30 ms | `11` |
| ON | 90–95 ms | `10` separator |
| ON | 150–155 ms | |
| ON | 175–180 ms | `11` |

3. Then ≥ 4.06 s quiet.
4. **S block**, times relative to its first edge (each value is a minimum; gaps may stretch):

| Pulse ON | Meaning |
|---|---|
| 0–0.5 s, 2.5–3.0 s | `11` |
| 7.0–7.5 s, 9.5–10.0 s | `11` (list repeat) |
| 19.0–19.5 s | `10` separator |
| 25.0–25.5 s, 27.5–28.0 s | `11` |
| 32.0–32.5 s, 34.5–35.0 s | `11` (repeat) |

5. Then STO stays off (output test idle, flush tail ≤ 7.5 s). It toggles only on TP > 1.95 V followed by TP < 1.71 V.

**Decoded result:**
- `fast: hard=[11], cont=[11]`
- `slow: hard=[11,11], cont=[11,11]`
- `eolt_ok=true`

**Variant: fresh or zeroed KAM.** `cont=[15]` (fast) and `[15,15]` (slow). In slow mode the continuous section is 1 pulse, 2.0 s, 5 pulses.

**Variant: example faults** (model case "hard23_67_cont51"). If TP = 1.5 V and NDS = 5 V, the result is `hard=[23,67]` in that order. A KAM bit 0x7C4.7 adds `cont=[51]`.