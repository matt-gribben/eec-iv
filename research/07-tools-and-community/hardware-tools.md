# Hardware Tools — J3 Ecosystem, Logging, Dumping

**Cross-links:** [`../05-hardware-io/`](../05-hardware-io/), [`../06-diagnostics/`](../06-diagnostics/), [definition-formats.md](./definition-formats.md).

---

## 1. Why J3 dominates EEC-IV tuning hardware

**FACT (Cloud technical notes intro; Moates guides):**

- EEC modules expose a **J3 service/test port** with the microcontroller’s multiplexed address/data bus and a **PROM disable** line.
- Aftermarket modules hang off J3, **disable internal PROM**, and substitute external memory image (chip or emulator).
- This is how TwEECer, Moates F3/QH, Destiny, TI J3 chips, and older “chip” products operate.

**Emulator relevance:**

- Modeling **PROM disable + external ROM** is the hardware-accurate way to inject alternate calibrations without re-flashing soldered ROMs.
- Realtime QH “emulation” is **memory substitution**, not CPU emulation.

---

## 2. Safety and physical prep

**FACT (Moates getting-started):**

1. **Keys out / power off** before connecting or removing J3 devices—risk of fried EEC and adapter.  
2. Clean J3 fingers thoroughly: disassemble case, remove coating, mild Scotchbrite crosshatch (do **not** grind to bare copper), solvent wipe.  
3. Early boxes may need components gently bent for QH clearance.

---

## 3. Moates product stack

### 3.1 QuarterHorse (QH)

**FACT sources:** Moates product page; BE Help §5.2; Moates getting-started.

| Capability | Detail |
|------------|--------|
| Mount | J3 like a chip |
| Realtime cal changes | “Bumpless” while engine runs |
| Datalog | High rate possible; software typically ~20 Hz; def patch for internal RAM |
| Read stock | Supported on QH fw ≥1.6 with EEC powered in vehicle |
| Memory | Battery-backed (download without key-on) |
| Modes | 0–5 (factory pass-through, multi single-bank, 2-bank, 4-bank, switch variants) |
| Recommended modes (BE) | Mode 2 single-bank; 3 dual-bank; 4 four-bank |

**Patch model FACT (BE Help):**

- QH can snoop **external** RAM free.
- Logging **internal** CPU addresses (≤`0xFF` EEC-IV / ≤`0x1FF` multi-bank class) requires patch code so CPU copies values to external RAM (`DatalogOffset`).

**Emulator:** QH does not implement 8061 instruction set; it is an external memory + USB bridge. Useful as **reference behavior** for bus substitution, not as CPU golden model.

### 3.2 F3 chip modules

**FACT:** Static J3 EEPROM/flash module; disables internal tune; programmed via Jaybird or Burn2+F2A. Optional multi-position switch. No RT / no log.

### 3.3 Jaybird

**FACT:** Mini USB reader/writer for F3 only. No EEC box read, no emulation, no log.

### 3.4 Burn2 + F2A + F2E

**FACT:** General programmer; F2A for F3; F2E adds ability to **read EEC boxes**. No RT/log.

### 3.5 Destiny / F8

**FACT (BE Help §5.3):** Up to 8 four-bank tunes; **cannot read back** (encrypted); in-situ programming with Destiny programmer; switchable on the fly.

### 3.6 Rotary switch

**FACT:** Multi-program select; documented as EEC-IV oriented for some QH multi single-bank modes.

---

## 4. TwEECer

**FACT (tweecer.com; community + BE Help):**

- J3 adapter for (classic marketing) 87–95 Mustang EEC-IV class; broader strategy support claimed with caveats.
- Substitutes external EEPROM content for internal (E)EPROM when connected.
- **CalEdit** (edit) + **CalCon** (log) free downloads.
- Logging: up to 16 parameters or 32-byte payload modes depending on patch; BE documents TwEECer patch worksheet.
- **Strategy lock:** Community consensus—cannot run a GUFB tune on a GUF1 host EEC (strategy code must match hardware host).

**Contrast with QH:** TwEECer is older RT/logging model; QH is dominant modern Moates path. Both are **not** CPU emulators.

---

## 5. TI Performance J3

**FACT (BE Help §6):** J3 chip + USB programmer supported by Binary Editor; bank size rules same as Moates section.

---

## 6. Dumping ROM images (research acquisition)

| Method | Hardware | Notes |
|--------|----------|-------|
| QH read | QH in vehicle, powered | Stock or active cal harvest |
| Burn2+F2E | Bench / harness | Moates path for box read |
| Chip desolder / clip | Lab | Early OTP/EPROM modules |
| Community bin share | None | Catch-code libraries (copyright) |

**Bank size rule of thumb** (BE Help): 56K (1 bank 86–95), 88/112K (2 bank 96–98), 216/224K (4 bank 99+), with exceptions.

---

## 7. Diagnostic hardware (non-J3)

### 7.1 Classic OBD-I self-test

- **STI / STO** (Self Test Input/Output) for KOEO/KOER codes.  
- Many code readers / simple Arduino projects.  
- See [`../06-diagnostics/`](../06-diagnostics/).

### 7.2 DCL (Data Communications Link)

**FACT (babroval README):**

- Present on **some** EEC-IV; pins **18 and 19** of 60-pin connector.
- **Not** on many mono, distributor-only, diesel modules.
- Protocol similar to RS-485 with Ford timing quirks; plain USB-RS485 often fails sync—AVR “buffer” used.
- Experimental command map: `DCL_communication_map.pdf` (local under `../10-sources/pdfs/`).

**Related projects:**

- `babroval/ford-eec-iv-diagnostic` — Java + ATmega128, MIT  
- `flxkrmr/eec-iv-reader-*` — GUI + Arduino  
- Commercial: FCOM DCL/CART examples (OBDTester)

### 7.3 ELM / OBD-II

**FACT (BE feature lists):** ELM327-class and J2534 support appear in later BE for **OBD-II era** vehicles—not the primary EEC-IV self-test path.

---

## 8. Wideband and external loggers

**FACT (Moates + BE):** Innovate LC-1/LM-x, PLX, Zeitronix, DATAQ, etc. can log alongside QH/TwEECer. Analog can be wired into unused EEC inputs (e.g. EGR pin tricks on A9L)—strategy-specific.

**Emulator:** External wideband is irrelevant to CPU accuracy; useful for **closed-loop fuel model validation** only if HEGO/WBO2 inputs are stimulated correctly.

---

## 9. Hardware for emulator development (community ideas)

| Idea | Source | Status |
|------|--------|--------|
| QH as external ROM for real EEC | Moates product | Production; not a soft emulator |
| BBB PRU ROM substitute for 8061/5 | BeagleBoard forum 2018 | Concept thread; needs RE of ROM interface timing |
| Full soft 8061 core | mercury64 PocketSim (Java, public); this repo | Built in this repo: `../../emulator/` |

---

## 10. Emulator I/O checklist derived from tools

1. **Reset vector and interrupt priorities** — from Cloud/MCS-96 + SAD.  
2. **Internal register file 0x00–0xFF (and 8065 extensions)** — QH patch boundary.  
3. **External memory map** — J3 bus + bank selects.  
4. **PROM disable semantics** — when external image supersedes internal.  
5. **HSI/HSO / TFI-PIP timing** — not provided by tuning tools; needs silicon docs + scope.  
6. **KAM / battery-backed RAM** — LTMTB addresses in BE Config; survival across reset.  
7. **Checksum on external image** — tools rewrite; MCU may verify.

---

## 11. Cost ballpark (historical Moates docs; verify live)

| Item | Approx. USD (era ~2010–2021 docs) |
|------|-----------------------------------|
| BE base | ~80 |
| EA companion | ~50 |
| QH | ~249 |
| F3 | ~60 |
| Jaybird | ~75 |
| Burn2 | ~85 |
| F2A / F2E | ~10 each |
| TunerPro RT donation | ~30–39 |
| EEC Editor GUFB+DLM | ~45 |
| Fenwick strategy | ~25 each |

Prices change; use for planning only.
