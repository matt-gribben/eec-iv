# 8061 pinout and packages

Primary: Ford pocket guide **K3** (68-pin PLCC / plastic flatpack diagrams).  
Supporting: eectch98 Table 4 (68-pin list); Wikipedia (process/packages).

---

## Packages

**FACT**:

| Package | Use |
|---------|-----|
| 68-pin plastic flatpack (PLFP) | Common production EEC-IV |
| 68-pin ceramic / CLFP | Engineering / alternate |
| 68-pin PLCC | Also pictured for 8065; 8061 variants exist |
| 40-pin DIP | Reduced I/O (subset of analog, HSO, no EXTINT) |

**FACT** (Wikipedia): 3 µm N-MOS silicon-gate process (original 8061). CMOS derivatives (8063 unreleased, 8065 production) later.

**Second sources**: Intel; Toshiba **6126 / 6127**; Motorola (timing quirks reported at high temp / 15–18 MHz).

---

## 68-pin 8061 signal groups (Ford K3 + eectch98)

### Power / analog

| Signal | Function |
|--------|----------|
| VCC | Digital supply |
| VSS / GND | Digital ground |
| AVCC | Analog supply |
| AVSS | Analog ground |
| VBB | Substrate / bias (eectch98 pin 46) |
| NC | No connect |

### Clock

| Signal | Function |
|--------|----------|
| XTAL1 / X1 (IN) | Crystal / clock in |
| XTAL2 / X2 (OUT) | Crystal out |

### Reset / control

| Signal | Function |
|--------|----------|
| /RESET | External reset (active low) |
| /PAUSE | Pause processor (J3 accessible) |
| EXT INT | External interrupt input (not on 40-pin) |

### M-Bus (external memory interface)

| Signal | Function |
|--------|----------|
| MB0–MB7 | Multiplexed address/data (8-bit M-Bus) |
| IT | Instruction transfer control |
| DI | Direction indicator |
| /ST or STB | Strobe |

**FACT**: M-Bus is the 8061’s distinctive interface (vs 8096 multiplexed AD bus). Companion ROM/RAM chips implement **slave program counters**.

### High-speed outputs (HSO0–HSO9)

10 channels, dedicated pins (not shared with HSI). Used for injector/spark timing events via HSO CAM.

### High-speed inputs (HSI0–HSI7)

8 channels for edge capture into HSI FIFO (crank PIP, etc.).

### Low-speed outputs (LSO0–LSO7)

8 general digital outputs (relays, solenoids, etc.).

### Bidirectional I/O

| Signal | Notes |
|--------|-------|
| I/O0, I/O1 | Port at SFR `0003`; special open-drain / read-as-ones write protocol |

### Analog inputs

A0–A12 (13 channels) on 68-pin; **A7–A12 only** on 40-pin (Ford A5 note).

---

## eectch98 Table 4 — 68-pin list (community reconstruction)

> Reliability: community; cross-check against Ford K3 diagram when implementing hardware.

| Pin | Signal | Pin | Signal |
|-----|--------|-----|--------|
| 1 | unused | 35 | A4 |
| 2 | unused | 36 | A5 |
| 3 | /RESET | 37 | A7 |
| 4 | HSO9 | 38 | A6 |
| 5 | HSO8 | 39 | A2 |
| 6 | HSO7 | 40 | A0 |
| 7 | HSO6 | 41 | A1 |
| 8 | HSO5 | 42 | A3 |
| 9 | HSO4 | 43 | AVCC |
| 10 | HSO3 | 44 | VSS |
| 11 | HSO2 | 45 | NC |
| 12 | HSO1 | 46 | VBB |
| 13 | HSO0 | 47 | HSI0 |
| 14 | GND VSS | 48 | HSI1 |
| 15 | xtal2 | 49 | HSI2 |
| 16 | xtal1 | 50 | HSI3 |
| 17 | LSO7 | 51 | HSI4 |
| 18 | LSO6 | 52 | HSI5 |
| 19 | LSO5 | 53 | HSI6 |
| 20 | LSO4 | 54 | HSI7 |
| 21 | LSO3 | 55 | VCC |
| 22 | LSO2 | 56 | NC |
| 23 | LSO1 | 57 | DI |
| 24 | LSO0 | 58 | IT |
| 25 | I/O1 | 59 | /ST |
| 26 | I/O0 | 60 | /PAUSE |
| 27 | EXT INT | 61 | MB0 |
| 28 | VCC | 62 | MB1 |
| 29 | AVSS | 63 | MB2 |
| 30 | A10 | 64 | MB3 |
| 31 | A11 | 65 | MB4 |
| 32 | A9 | 66 | MB5 |
| 33 | A8 | 67 | MB6 |
| 34 | A12 | 68 | MB7 |

**Note**: Ford K3 plastic-flatpack numbering differs slightly in presentation (two concentric rings for PLCC vs flatpack). Use diagram images in `research/10-sources/EEC-IV_hbook/EEC-IV-hr_41-m.jpg` for layout geometry.

---

## J3 service / test port (module edge connector)

**FACT**: 30-pin card-edge on EEC-IV case brings out M-Bus + control for calibration consoles and aftermarket “chips.”

Key signals (eectch98 Table 15 / Ford K2):

| J3 role | Connected to |
|---------|----------------|
| MB0–MB7 (D0–D7) | CPU M-Bus |
| IT, DI, STB | CPU memory control |
| /EPROMDISABLE | Forces internal PROM off so external substitute ROM can drive M-Bus |
| /RAMDISABLE | RAM disable (where wired) |
| /RESET, /MRESET, /PAUSE | Control |
| /TSTSTB | Test strobe |
| EXTINT | External interrupt |
| KAPWR / VREF / grounds | Power |

**Emulator note**: Functional ROM emulator does not need full pin electrical model, but **ROM substitution projects** (J3 dongles, PRU M-Bus slaves) must implement slave-PC protocol correctly.

---

## Companion chip pin roles (context)

| Chip | M-Bus pins | Notable |
|------|------------|---------|
| 8763 EPROM | MB0–7, IT, DI, STB | Slave PC, /EPROMDIS, ROM ports RP0– |
| 81C61 RAM-I/O | MB0–7, control | Off-chip ports OCP0–4, KAM |
| 8361 ROM (early) | similar | Mask ROM generation |

See also [../../05-hardware-io/](../../05-hardware-io/) for module-level wiring.

---

## 40-pin reduced feature set

**FACT** (Ford notes on A4–A6):

- No external interrupt pin.
- Reduced A/D channel set (A7–A12).
- Reduced HSO availability (exact subset: **VERIFY** — pocket-guide wording “only HSO5–HSO9 on 40-pin”).

**INFERENCE**: Most performance Ford EEC-IV modules use 68-pin CPUs for full HSI/HSO/ADC.

---

## Related images

- Pocket guide cover / packages: `EEC-IV_hbook/EEC-IV-hr_01-m.jpg`, `…_02-m.jpg`
- CPU pin diagrams: `…_41-m.jpg` (K2–K3)
