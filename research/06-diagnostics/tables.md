# EEC-IV Diagnostics — Tables

Companion to [technical-notes.md](./technical-notes.md).  
**Last updated:** 2026-11-21 (§3 A9L ROM timing; §17 part-2 updates); 2026-11-20 (§17: CART register map and DCL by strategy, from the ROM scan in [dcl-research/](./dcl-research/README.md)); 2026-08-03 (DCL tables §13–16 added)

**Caveat:** DTC definitions vary by year, engine, and market. Lists below are **composite service/enthusiast charts** for research orientation — always prefer the vehicle’s PCED / catch-code-specific chart for repair.

---

## 1. PCM diagnostic-related pinout (typical 60-pin EEC-IV)

Source: Tom Cloud *Technical Notes on the EEC-IV MCU* harness table (A9L + F-series columns); consistent for these signals.

| Pin | Signal | Notes |
|-----|--------|-------|
| 1 | KAPWR | Keep-alive power (KAM) |
| 2 | BOO | Brake On/Off (many apps) |
| 17 | STO / MIL | Self-test output / check engine lamp |
| 20 | CSE GND | Case ground |
| 26 | VREF | 5 V sensor reference |
| 37 | VPWR | Switched power |
| 40 | PWR GND | Power ground |
| 46 | SIG RTN | Signal return / STI jumper return at DLC |
| 48 | STI | Self-test input from STI connector |
| 56 | PIP | Profile ignition pickup |
| 57 | VPWR | Switched power (second feed) |
| 60 | PWR GND | Power ground |

---

## 2. Under-hood Self-Test connector (logical)

| Function | Location / method |
|----------|-------------------|
| STI | Separate single-wire pigtail or STI cavity |
| SIG RTN | Pin in multi-pin DLC (often cited as pin **4** on 6-pin style diagrams in tech tips) |
| STO | Pin in multi-pin DLC (often cited as pin **2** / STO cavity on 6-pin style diagrams) |
| Activation | Jumper **STI → SIG RTN** |
| VOM read | Meter **+** → battery +; meter **−** → **STO** |

**Note:** Physical cavity numbering differs by platform (Fox Mustang, F-series VIP, Ranger, etc.). Identify by wire function, not only cavity number. See Standard Motor diagram in `../10-sources/pdfs/self_test_standard_motor_1998.pdf`.

---

## 3. Slow-code pulse timing

| Event | Typical timing (service consensus) |
|-------|--------------------------------------|
| Pulse (digit mark) width | ~0.5 s |
| Pause between digits | ~2 s |
| Pause between codes | ~4 s (some texts: “longer pause”) |
| Code repeat | Usually output twice |
| Gap before separator | 6–9 s after last hard KOEO code |
| Separator pulse | Single ~0.5 s pulse |
| Gap after separator | 6–9 s |
| Continuous Memory codes | Then same slow format |
| Fast codes | Same content, ~100× rate, **before** slow codes |

**FACT (A9L ROM, [../05-hardware-io/hsi-sti-sto.md](../05-hardware-io/hsi-sti-sto.md) §4.6):** cell 0.5 s slow / 5 ms fast; gaps 1 cell within a digit, 4 between digits (2 s), 8 between codes (4 s), 18 before the separator (9 s; fast 12) and 11 after it (5.5 s). Other strategies: not traced yet.

### Example: code 23 (2-digit)

`pulse pulse` — 2 s — `pulse pulse pulse` — (long pause) — repeat.

### Pass codes

| Format | Pass |
|--------|------|
| 2-digit | **11** |
| 3-digit | **111** |

### Separator on STAR

Often displayed as **10** (not a fault).

---

## 4. KOER Engine ID pulse count

| Engine | ID pulses |
|--------|-----------|
| 4-cylinder gasoline | 2 |
| 6-cylinder gasoline | 3 |
| 8-cylinder gasoline | 4 |
| 7.3L diesel (service note) | 5 |

Rule (gasoline): **ID = cylinders / 2**.

---

## 5. Quick Test sequence (summary)

| Step | Action |
|------|--------|
| 1 | Visual check & vehicle prep |
| 2 | Equipment hookup (STAR / VOM / MIL jumper) |
| 3 | KOEO Self-Test (hard + separator + Continuous) |
| 4 | Computed timing check (many PCEDs) |
| 5 | KOER Self-Test |
| 6 | Interpret Continuous; DTMs as needed |
| 7 | Pinpoint tests |
| 8 | Repair; rerun Quick Test |
| 9 | Clear Continuous / KAM as appropriate |

---

## 6. How to enter DTMs

| DTM | Entry (summary) |
|-----|-----------------|
| KOEO Wiggle | Key on; activate → deactivate → reactivate Self-Test |
| KOER Wiggle | Engine running; activate → deactivate → reactivate (don’t kill engine) |
| Output State | After KOEO code output done, Self-Test still active; brief WOT toggles outputs |
| Continuous clear | During KOEO code **output**, deactivate Self-Test |
| Full KAM clear | Battery negative disconnect ≥ 5 minutes |
| Cylinder balance (SFI) | Within 2 min after KOER codes, depress/release throttle; repeat for stricter levels |

---

## 7. Cylinder balance (Ford service algorithm)

| Level | Example threshold | Meaning if only this level failed |
|-------|-------------------|-----------------------------------|
| 1 | max_drop × **65%** | Weak cylinder if fails only L1 |
| 2 | max_drop × **43%** | Very weak if fails L1–L2, passes L3 |
| 3 | max_drop × **20%** | Non-contributing if fails all |
| Pass all | Code **90** (Ford text) | OK |
| Fail cylinder N | Code **N0** style (e.g. 30 = cyl 3) | See service list |

Percentages are **examples from Ford service text** — actual scalars are calibration-specific.

---

## 8. Selected 2-digit DTC list (composite)

Mode tags: **O** = KOEO, **R** = KOER, **M** = Continuous Memory.

| Code | Definition (condensed) |
|------|------------------------|
| 11 | System pass (O,R,M) |
| 12 | ISC/rpm low control (R) |
| 13 | ISC no response (O); rpm high (R); ISC/TP sticky (M) |
| 14 | PIP erratic (M) |
| 15 | ROM/KAM power/test fail (O); KAM interrupted (M) |
| 16 | Idle set / IDM issues (app-specific) |
| 18 | Timing/IDM (R/M) |
| 19 | No VPWR / bad PCM (O); erratic idle (R) |
| 21 | ECT out of self-test range |
| 22 | MAP/BARO out of range |
| 23 | TP out of range / throttle high |
| 24 | IAT/ACT/VAT out of range |
| 25 | Knock not tested (R) |
| 26 | MAF/VAF or TOT out of range |
| 29 | VSS problem |
| 31–35 | EGR EVP/EVR/PFE family (see system type) |
| 41 | System lean (R); was lean (M) |
| 42 | System rich (R); was rich (M) |
| 44–46 | AIR / thermactor |
| 51 | ECT high |
| 53 | TP high |
| 54 | IAT high |
| 56 | MAF/VAF high |
| 61 | ECT low |
| 63 | TP low |
| 64 | IAT low |
| 66 | MAF/VAF low |
| 67 | PNP / MLP fault |
| 74 | BOO not depressed / open |
| 77 | Goose not performed |
| 79 | A/C on during test |
| 81–89 | Solenoid / circuit output family (app-specific) |
| 87 | Fuel pump circuit (O/M) |
| 91–96 | Bank 2 fuel / AIR / pump (dual HO2S apps) |
| 98 | Did not pass KOEO / FMEM (R) |
| 99 | ISC needs learn (R) / other app uses |

Full expanded chart: [Ranger Station 2-digit](https://www.therangerstation.com/tech/obd-i-diagnostic-trouble-code-dtc-applications-2-digit-ford-codes/).

---

## 9. Selected 3-digit DTC list (composite)

| Code | Definition (condensed) |
|------|------------------------|
| 111 | System pass |
| 112–114 | IAT low / high / out of range |
| 116–118 | ECT out of range / low / high |
| 121–125 | TP out of range / high / low / in-range fuel-control |
| 126–129 | MAP/BARO range; vacuum hose; goose MAP |
| 136–139, 144 | HO2S not switching / bank-specific |
| 157–159 | MAF low / high / out of range |
| 167 | TP change insufficient during goose |
| 171–183 | Adaptive limits / lean / rich / slow HO2S (bank-specific) |
| 184–187 | MAF vs expected / injector PW in-range |
| 211–226 | PIP, IDM, SPOUT, coil, knock family |
| 311–314 | Secondary air |
| 326–337 | PFE/EVP/EGR family |
| 411–412 | ISC cannot control low/high RPM (KOER) |
| 452 | VSS insufficient |
| 511 | ROM test failure (KOEO) |
| 512 | KAM test / power interrupt |
| 513 | PCM internal voltage (KOEO) |
| 522 | Not in park/neutral (KOEO) |
| 536 | BOO circuit / not actuated |
| 538 | Insufficient RPM change / goose |
| 539 | A/C on during KOEO |
| 542–543, 556 | Fuel pump circuits |
| 552–553 | AIRB/AIRD solenoids (KOEO) |
| 558 | EVR circuit |
| 565 | Canister purge |
| 617–619 | Shift errors |
| 621–629 | Shift solenoids / EPC / TCC |
| 632 | TCS not cycled (KOER) |
| 998 | Hard fault present / FMEM / KOEO not passed |

Full expanded chart: [Ranger Station 3-digit](https://www.therangerstation.com/tech/obd-i-diagnostic-trouble-code-dtc-applications-ford-3-digit-codes/); partial Ford list also in FTE service excerpt.

---

## 10. Continuous Memory vs KAM clear

| Goal | Method | Side effects |
|------|--------|--------------|
| Erase Continuous DTCs only | Deactivate Self-Test **while KOEO codes display** | Adapts retained (ideal after intermittent verify) |
| Erase all KAM (codes + adaptive) | Battery − disconnect ≥ 5 min | Driveability relearn; stores KAM-power Continuous code |
| After emission component replace | Often full KAM clear recommended by service | Relearn drive cycle |

**Do not** use battery disconnect as the casual “clear codes” method if adapts should be kept.

---

## 11. FMEM / HLOS / LOS comparison

| Mode | Type | Self-test DTCs | MIL | Behavior |
|------|------|----------------|-----|----------|
| Normal | Software strategy | Available | Off (after PIP) if OK | Full control |
| FMEM | Software alternate | 98/998 + fault codes | On while active | Substituted sensor values |
| HLOS (service) | Severe limited | **Not output** | On | Minimal operation |
| LOS (hardware, Cloud) | Watchdog / VPWR hardware | STO forced ON path | — | Fixed injector PW from PIP; pump on; many outs off |

---

## 12. Emulator STO state checklist

| Check | Expected |
|-------|----------|
| Key on, no STI, engine not cranking | MIL on (bulb check) |
| PIP present, no faults | MIL off |
| STI low (active), KOEO | Actuator chatter; fast codes; slow hard codes; separator; Continuous |
| Pass path | 11 or 111 |
| STI released mid-output | Continuous cleared |
| KAPWR loss then restore | Continuous KAM interrupt code |
| KOER enter | ID pulses; optional goose prompt; dynamic codes |

---

## 13. DCL physical / link parameters

Companion to [technical-notes.md §14](./technical-notes.md). Reliability **B** (open-source RE + tool docs), not OEM ICD.

| Parameter | Value | Source |
|-----------|-------|--------|
| Bus name | DCL (Data Communication Link) / CART mode | FCOM, GEARS, open tools |
| Topology | Half-duplex differential (RS-485-class transceiver) | babroval, doncreat0r |
| PCM pins (claimed) | 18 / 19 on 60-pin header | babroval README — **verify per vehicle** |
| Transceiver examples | 75ALS176, MAX485 | open firmware |
| UART (init / echo) | 2400 baud, 8 data, **2 stop**, no parity | DCL map header; AVR code |
| CART working bauds | 2400, 4800, 9600, 19200 (1 stop typical); some paths 38400 | doncreat0r probe; babroval columns |
| Word size | 16-bit slots with vertical parity nibble | doncreat0r `VPARITY` |
| VP formula | `hi_nibble = lo_nib(lo) ⊕ hi_nib(lo) ⊕ lo_nib(hi) ⊕ 0xA` | `tables.h` |
| Frames | 0x0–0xF IDs; multi-slot blocks after zero sync | doncreat0r |
| Live-data buffer (babroval tool) | 32 bytes per update | `StartController` (`data.length()==64` hex chars) |
| DIY host link | 38400 to AVR bridge (not ECU baud) | babroval `ConnectionPool` |

### 13.1 Session skeleton (bytes)

| Step | Direction | Bytes / action |
|------|-----------|----------------|
| Echo Module ID | Host → PCM @ 2400 8N2 | `00 00 00 00 00 01 82 00 00 00 83` |
| ID response | PCM → Host | contains `0x01` (tool-dependent full length) |
| Go CART | Host → PCM @ 2400 | `00 00 00 00 00 01 04 00 00 00 05` |
| Baud switch | Both | enter CART rate (app default) |
| CART sync | PCM-dominant | zero words + frame ID w/ VP |
| Mode command | Host in cmd slots | 2-byte token from §14 table |
| Data / faults | PCM in data slots | PID words or DTC-packed words |

---

## 14. DCL diagnostic command tokens

From doncreat0r `cmdData[]` (index = ASCII cmd − `'A'`). Tokens shown as stored lo/hi; VP applied when loaded into stream.

| Cmd | Token | Function |
|-----|-------|----------|
| A | `03 81` | Get status |
| B | `26 0E` | Read fault codes |
| C | `02 91` | Clear codes |
| D | `25 3E` | Run KOEO / KOER |
| E | `41 96` | Transmit PID map |
| F | `00 5E` | Read PID map |
| G | `21 F6` | Read PID values (live) |
| H | `01 A1` | Clear DCL error/flag |
| I | `42 A6` | Transmit DMR map |
| J | `24 2E` | Read DMR map |
| K | `22 C6` | Read DMR / address |
| L | `27 1E` | Read PID + DMR |
| M | `81 74` | Baud switch |
| Q | `41 1E` | Stop PID flow / idle |
| R | `FF 5F` | Idle block |

Babroval map shows related mid-stream patterns: `A0 01 B0`, `B1 FF 5F`, `82 … F6` (PID read class), `93 00 A0`.

---

## 15. Default DCL PID codes (FDS/WDS-oriented)

From doncreat0r `PIDMap` comments (first occurrence of each code). **Not** exhaustive; app may ignore unsupported PIDs.

| PID | Label (tool/strategy-ish) |
|-----|---------------------------|
| 0x01 | N (RPM) |
| 0x02 | MAP |
| 0x03 | BP (baro) |
| 0x04 | SAFTOT (spark total) |
| 0x05 | IACT |
| 0x06 | IECT |
| 0x07 | IEGR |
| 0x08 | IEGO1 (O2) |
| 0x09 | ITP (TP-related) |
| 0x0B | IVCAL / VREF class |
| 0x0C | FUELPW1 |
| 0x0D | LAMBSE1 |
| 0x0E | APT |
| 0x0F | ACT (IAT/ACT) |
| 0x10 | ECT |
| 0x11 | VBAT |
| 0x12 | MAP_FREQ |
| 0x13 | EGRDC |
| 0x15 | ISCDTY |
| 0x17 | VSBAR |
| 0x18 | VS |
| 0x1A | BITMAP_0 |
| 0x1B | BITMAP_1 |
| 0x24 | FMEM_FLAGS |
| 0x25 | FMEM_FLAG2 |
| 0x26 | MAF slot (app) |
| 0x27 | LOAD |
| 0x28 | KAMRF1 |
| 0x2A | DSDRPM |
| 0x2B | RATCH |
| 0x2D–0x32 | Timers / ISC / gear cmd family |
| 0x35–0x38 | Trans ETV / pressure family |

### 15.1 babroval live-data UI parameters (decode targets)

| # | Name |
|---|------|
| 1 | Engine speed (RPM) |
| 2 | Fuel correction (%) |
| 3 | Heated oxygen sensor (mV) |
| 4 | HEGO circuit mode |
| 5 | Air flow meter (mV) |
| 6 | Injection pulse (µs) |
| 7 | Throttle position (mV) |
| 8 | Throttle position mode |
| 9 | Ignition timing (deg) |
| 10 | Supply voltage (V) |
| 11 | Coolant temperature (°C) |
| 12 | Intake air temperature (°C) |
| 13 | Idle air control valve (%) |
| 14 | Power steering pressure mode |
| 15 | Fuel tank vapor valve mode |
| 16 | Automatic transmission mode |
| 17 | Brake pedal position |

Formulas: experimental — see babroval `ParameterServiceImpl.java`. Post-1995 column reorder noted on DCL map PDF.

---

## 16. DCL vs STI/STO (comparison)

| Path | Medium | Universal? | Content |
|------|--------|------------|---------|
| STI/STO Self-Test | Digital pin pulse / MIL | Yes (classic EEC-IV) | On-demand + Continuous DTCs; DTMs |
| DCL/CART | Differential serial | **No** — late / equipped only | Live PIDs, DTC read/clear, optional KOEO/KOER trigger, DMR |
| OBD-II | J1850 / ISO 9141 / CAN | 1996+ federal | Legal diagnostic path |

Emulator: implement STI/STO first; add DCL only when targeting CART-equipped dumps.

---

## 17. CART register map and DCL by strategy (ROM scan, 2026-11-20)

Read from the strategy code of X1L (19200-baud design), CBAZA ZA0 (9600-baud design) and DC (2400-baud broadcast design), and from Ford's HWREF chapter 16. Full evidence, addresses and run logs: [dcl-research/cart-register-map.md](./dcl-research/cart-register-map.md) (register map) and [dcl-research/dcl-by-strategy.md](./dcl-research/dcl-by-strategy.md) (per strategy). Labels as in [technical-notes.md](./technical-notes.md). DCL part 2 (2026-11-21) decoded every command, the error word and the PIDs of X1L and ZA0: [dcl-research/resolved/](./dcl-research/resolved/README.md).

### 17.1 CART registers as the strategies use them (page 09 on every 8061 image in the corpus)

| Addr | HWREF name | What the strategy does | Label |
|---|---|---|---|
| 0900-01 | IW0 (UART: 0901 = transmit buffer) | UART: writes 0x01 to 0901 in reply to Echo Module ID. CART: frame-ID word every frame (low byte a coarse engine speed, high byte parity nibble + frame number) | FACT |
| 0902-03 | IW1 (UART: 0903 = receive buffer) | UART: every received byte. CART: host command words in frames 0-3, ECU status bytes in frames 4-B | FACT |
| 0904-091D | IW2-IWE | Data slots: PID and DMR values, map read-back, fault codes; host maps, memory-write data, execute address | FACT |
| 091F | EER (RAM-chip register) | 0xAA before calling a RAM address set by command 45, 0 after | FACT |
| 0920-21 | TCR | Word written every frame: bit s = 1 makes slot s a transmit slot | FACT |
| 0922-26 | TVESR, RESR, SCR | Not read on any reached path | FACT |
| 0927 | FLR | Slots per frame = command length nibble + 1 (DC: 8) | FACT |
| 0928 | CSR (read only) | Read only in UART mode: bit 0 receive full, bit 5 overrun | FACT |
| 0929 | CCR (write only) | Written by a word store to 0928 with equal bytes (X1L, ZA0 and 55 other images) or a byte store to 0929 (DC/LUX0) | FACT (code); FACT, HWREF Figure 16-7 note 2 (high byte lands on 0929; cart-register-map.md §14.7) |
| 092A | TMCR (supplier test) | 0xA2 when the frame is shorter than 8 slots (19200 group and VET1) | FACT (code); INFERENCE (lifts the 8-slot minimum of first-level 81C62 parts) |

### 17.2 CCR values written

| Value | When | Meaning (HWREF Table 16-3) |
|---|---|---|
| 0x98 | Start-up, DCL enabled | Reset + interrupt + UART + 2400 |
| 0x90 | Start-up, calibration says start in CART mode (DZA1) | Reset + interrupt + CART + 2400 |
| 0x18 | Every UART byte | Interrupt + UART + 2400 |
| 0x93 / 0x92 | Go CART (19200 group / 9600 group) | Reset + interrupt + CART + 19200 / 9600 |
| 0x10 \| baud (+0x20) | Every CART frame (+ test-mode request in the 19200 group for short frames) | Interrupt + CART + current baud |
| 0x40 | Command 0x80 | Pause, interrupt off |
| 0x10 | DC/LUX0 start-up (switched off by calibration in all six images) | Interrupt + CART + 2400 |

### 17.3 DCL commands in the ROM table (17 entries; handler addresses in cart-register-map.md §7)

| Code | doncreat0r | Function | Code | doncreat0r | Function |
|---|---|---|---|---|---|
| 01 | H | Clear DCL error word | 27 | L | PID + DMR values |
| 02 | C | Clear stored codes | 41 | E (Q = nibble E) | Receive PID map |
| 03 | A | Status (no action; status goes out in frames 4-B) | 42 | I | Receive DMR map |
| 21 | G | PID values | 43 | - | Memory write |
| 22 | K | DMR values | 45 | - | Set RAM address to call (EER 0xAA) |
| 23 | - | PID map read-back | 46 | - | A/D input override (resolved/commands.md §3) |
| 24 | J | DMR map read-back | 80 | - | Pause (CCR 0x40) |
| 25 | D | KOEO/KOER | 81 | M | Set baud (parameter = CCR bits 0-1) |
| 26 | B | Read codes | | | |

### 17.4 DCL by strategy (113 public EEC-IV images, 53 strategies)

| Group | Strategies (catch-code folders) | Images | DCL |
|---|---|---|---|
| 9600-baud design (DUCE, no 092F; probably 81C65) | CBAZA, CBAZ0 ×2, AHACA ×2, AHACB/VEX1, BIGBERTHA, GHAJ0/ANTI, VET1, CZAW0 ×2, CZAJL | 23 | Switched on: handshake, then 9600. CZAJL/DZA1 starts in CART mode at 2400 |
| 19200-baud design (092F, no DUCE; probably 81C61/81C62) | GSALI, GSALC, ANY1, C1A1, LHBL0 ×2, LHBL1, LHBL2, ELK1, KID2 BAN1/A1C/JOY0/SUB2, X1L, M0M2 | 34 | Switched on: handshake, then 19200 |
| 2400-baud broadcast | DC, LUX0 | 6 | Code present, switched off by calibration (byte 0x95C6 = 0) |
| 8065 image in the EEC-IV rows | KID2/P3M | 1 | Code present on page 0F (command table, CCR start-up); not run (no 8065 interrupts); "unclear" by the scan rule |
| No CART code | GUFB/A9L, A9L2, GUF1, GUFA, GURE, VP1, KID2 300M/E290 and L2L, dantob Falcons, PE (3 keys), LA3 (3 keys), LA, LB2, AA, SD8A | 49 | None |

Totals: 63 images (29 strategies) by the scan rule, 64 (30) counting P3M; 57 images (27 strategies) switched on. Strategy keys, vehicles, years and evidence per strategy: [dcl-research/dcl-by-strategy.md](./dcl-research/dcl-by-strategy.md) §2.
