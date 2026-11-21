# J3 Service Port — How It Works and How to Build an Interface

**Last updated:** 2026-11-18
**Labels (corpus convention):** **FACT** = stated in a cited source (grade noted where not Ford primary). **INFERENCE** = reasoning from sources, not directly stated. **UNKNOWN** = open; any claim given is a single secondary/forum report that is not yet confirmed.

> **Superseded in detail by [`../11-j3-interface/`](../11-j3-interface/)**, which has the full protocol, measured timing, connector, procedures and the J3 Bridge hardware spec. This page is kept as a one-page summary.

Primary source for most of this: Ford *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference* (local: `../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`, 534 pp, scanned). Section refs below are to that manual ("HWREF").

---

## 1. What J3 actually is

- **FACT:** J3 is a 15/30-way, 0.1" pitch card-edge on the module PCB (odd pins component side, even pins wiring side). It exposes the **MBus** — the 8061/8065 external memory bus — plus CPU/memory control lines. Ford's own name for it is the "MBus connector (J3)"; it was the attach point for the Ford Calibration Console / development tools (HWREF ch.3).
- **FACT:** The MBus is **8 data lines (MB0–MB7) + 3 control lines (STB, IT, DI)**. There is no address bus. Addresses and data are multiplexed over MB0–7 (HWREF App. A).
- **FACT:** Each memory chip (8763/87C66 EPROM, 81C61 RAM) holds its own **Slave Program Counter (SPC)** and **Data Address Register (DAR)**. The CPU only sends an address on a jump, interrupt or data reference. Otherwise each STB just advances the SPC in every chip in lockstep (HWREF App. A-2).

### MBus control truth table (HWREF Table 10-3, verified from page image)

| Mode | DIS | IT | DI | STB | Effect |
|---|---|---|---|---|---|
| Standby | 0 | x | x | x | chip's MBus outputs tri-stated |
| Load DAR | x | 0 | 0 | ↓ ↓ | 1st strobe = low byte, 2nd = high byte |
| Write data † | x | 0 | 0 | ↓ (↓) | follows Load DAR if IT/DI unchanged (RAM) |
| Read data | 1 | 0 | 1 | — / ↓ | byte at DAR appears; ↓ toggles A0 → other byte |
| Load SPC | x | 1 | 0 | ↓ ↓ | low byte, then high byte (jump) |
| Read program | 1 | 1 | 1 | ↓ | byte at SPC on bus; ↓ → SPC+1 |

† The "Write data" row comes from HWREF App. A-2 (text), not Table 10-3.

- **FACT:** Both bytes of an address must always be loaded (two STB pulses). Reads of data are word-aligned: low byte at even address, ↓STB gives the odd byte.
- **FACT:** The bus runs at crystal/3. That is 5 MB/s at 15 MHz, and the 8061 max is 6 MB/s at 18 MHz. STB is low for about one crystal period (~55–67 ns). Program memory access time is ~300 ns, and devices pipeline to keep up (HWREF §8-2.3, A-4, A-5).
- **FACT:** All MBus parts are +5 V, TTL-compatible I/O (HWREF ch.10, 8061 DC table).

## 2. J3 pinout (8061 EEC-IV)

**FACT (grade B, single unit):** This is Tom Cloud's table from one '87 Mustang (DA1) module. I found no J3 pin table in HWREF: I searched the text and read the ch.3 console sections, which describe the J3 "Remote Interface Box" but give no pinout. The Calibration Console course text (Useful-Docs) is still unchecked. Confirm with continuity to the CPU/EPROM pins (which ARE verified from HWREF) before driving anything.

| J3 | Signal | Goes to | J3 | Signal | Goes to |
|---|---|---|---|---|---|
| 1 | VREF +5 V | | 2 | VCC (+5) | |
| 3 | KA5V (keep-alive 5 V) | RAM p7 | 4 | **HLOS** (FACT: March schematics + capture trailer) | IC4 74001 p13 |
| 5 | MB0 | CPU61, EPROM17 | 6 | EXTINT | |
| 7 | MB1 | CPU62, EPROM16 | 8 | **PAUSE\\** | CPU60 (1k pull-up) |
| 9 | MB2 | CPU63, EPROM15 | 10 | **RESET\\** | CPU3, **RAM9** |
| 11 | MB3 | CPU64, EPROM14 | 12 | **MRESET\\** | EPROM9 (RST) |
| 13 | MB4 | CPU65, EPROM13 | 14 | ERASE | (87F66 p23 ERS) |
| 15 | MB5 | CPU66, EPROM12 | 16 | **EPROMDISABLE\\** | EPROM2 DIS (10k pull-up) |
| 17 | MB6 | CPU67, EPROM11 | 18 | RAMDISABLE\\ | |
| 19 | MB7 | CPU68, EPROM10 | 20 | PROGRAM | |
| 21 | STB\\ | CPU59, EPROM20 | 22 | **TSTSTB\\** | EPROM1 (1k pull-up) |
| 23 | IT | CPU58, EPROM21 | 24 | BS3 | |
| 25 | DI | CPU57, EPROM22 | 26 | BS0 | |
| 27 | VPWR (batt) | | 28 | VPWR | |
| 29 | PWR GND | | 30 | PWR GND | |

**FACT (HWREF Table 10-2, verified from page image):** The EPROM pin functions differ by chip type:

| EPROM pin | 8762 / 8763 (16K/32K) | 87C66 / 87F66 (56K) |
|---|---|---|
| 1 | **TSTB** test strobe (dump clock) | **TSEN** test enable — **LOW = selects 4K shadow memory, hides main array** |
| 2 | DIS (tri-state outputs) | DIS (Ford says use BS for chip select instead) |
| 19 | TEST (tie VDD) | **BS** bank select (low inhibits reads) |
| 23 | STM (TI only) / NC | ERS (87F66 erase) / NC |
| 9 | RST | RST (2× STB while RST low → SPC = 0x2000) |

So **the ROM chip marking decides the dump method.** Open the module and read the chip before you build anything.

## 3. CPU bus modes — the safety rules (HWREF App. A-3)

| PAUSE | RESET | Mode | CPU's MB0-7 | CPU's STB/DI/IT |
|---|---|---|---|---|
| H | H | Normal | driven by CPU | driven by CPU |
| H | L | Reset | Hi-Z | STB pulsing, DI/IT indeterminate |
| L | H | **ROM dump** | Hi-Z | **held HIGH by CPU** |
| L | L | **Test equipment** | Hi-Z | **Hi-Z** (BS0–3 too on 8063/8065) |

- **FACT:** "Attempting to gain control of the MBus interface in [normal] mode by the support equipment will result in damage to the microprocessor IC device." You may only *monitor* in normal mode.
- **FACT:** In ROM-dump mode the CPU actively drives STB/DI/IT high. **Do not drive those three.** Clock with TSTSTB only.
- **FACT:** Only with PAUSE **and** RESET low is every bus line Hi-Z and yours to drive.
- **FACT:** Pause mode is entered at the end of the current instruction (worst case 42 states ≈ 7.2 µs at 18 MHz). In pause the watchdog is cleared and halted and the CPU executes NOPs. There is no "I'm paused" output, so wait ≥10 µs after asserting PAUSE.
- **INFERENCE:** J3-10 RESET also resets the RAM's machine-state logic, so test-equipment mode stops the engine. It is a bench mode, not a live-data mode.

## 4. Dumping the ROM

### 4a. 8762/8763 modules — Ford's own "external memory dump" (HWREF §8-2.4, App. A-3)

1. Bench power: 12 V on VPWR/ground via the main connector (plus ignition feed as the module needs). Keep J3 lines Hi-Z until powered.
2. Pull **PAUSE (J3-8) low** and wait ≥10 µs. The CPU tri-states MB0–7 and holds STB/DI/IT high = "Read Program Memory".
3. Pulse **MRESET (J3-12) low** then release. EPROM SPC = 0x2000.
4. Read MB0–7 (byte @0x2000). Pulse **TSTSTB (J3-22) low**, wait ≥300 ns, read the next byte. Repeat.
   - 8763 = 32 KB (0x2000–0x9FFF). Two-8763 boards: the second chip is at 0xA000–0xFFFF (address option 1, Table 10-1).
5. Leave EPROMDISABLE (J3-16) high.

**FACT (grade C, one report):** A contributor in Tom Cloud's notes said this works ("hold J3-8 low, pulse J3-12, strobe J3-22"). He also reported reads "clamming up" after about 300 bytes. The cause is unknown: possibly an external watchdog or supervisor chip on the PCB, or PAUSE not held. Plan to re-sync (MRESET) and verify by double-reading.

### 4b. 87C66/87F66 modules — test-equipment mode (do **not** use TSTSTB: on these it is TSEN)

**INFERENCE:** I put this sequence together from HWREF App. A-2/A-3 and Table 10-3. No field report confirms it for 8061 EEC-IV.

1. PAUSE (J3-8) low, then RESET (J3-10) low. Everything is now Hi-Z.
2. Load the SPC: DI=0, IT=1; MB=0x00, ↓STB; MB=0x20, ↓STB. SPC = 0x2000.
3. Release MB0–7 (Hi-Z), then DI=1 (IT=1) = Read Program Memory. Wait ≥300 ns and read the byte.
4. ↓STB → next byte, read. Repeat to 0xFFFF (56 KB).
5. Alternative: random access via DAR (DI=0, IT=0, load low/high; then DI=1, read the even byte, ↓STB, read the odd byte). This is slower but self-checking.

**Fallback — the only field-proven sequence (FACT, grade C: Andrew March "Son of EECSucka", EEC-V/8065, quoted second-hand in eectuning t=23493):**

1. PAUSE and RESET are tied low before power-up. Idle state: MRST, DI, IT and ST high; MB tri-stated.
2. Set BS0/BS3 (J3-26/24) for the bank.
3. MRST low, then DI low.
4. Put 0x00, 0x00, 0x20 on MB, pulsing ST once for each (three pulses; March didn't know why).
5. DI high, then MRST high. The byte at 0x2000 is now on the bus.
6. ST pulse → next byte. Continue to 0xFFFF and repeat per bank.

This is consistent with the 87C66 "two STB while RST low → SPC = 0x2000" rule. If 4b fails, try this.

### 4c. Verifying a dump

- Read twice and compare.
- Expect a reset stub at 0x2000. For example, A9L starts `FF FA 21 45` (nop; di; sjmp).
- The ROM checksum (below) must come out to 0.

## 5. ROM checksum (FACT for A9L; algorithm generalises)

From `OpenEEC-Project/EEC-IV_A9L` listing, routine `Do_Csum` @0x7844:

- A table of (start, end) word pairs at 0x786A, terminated by a zero **start** word (0x786E = 0000, tested at 0x7850). A9L uses one range, 0x2000–0x9FFE.
- The 16-bit word sum over every range must be **0**, or it logs **code 15** (ROM fail) in KOEO.
- A "fix" word region at 0x2004 is used to bring the sum to zero. Setting the start address at 0x786A to 0 disables the check.
- The table location is strategy-specific. Find it in each binary with SAD or Ghidra-806x.

## 6. Modifying / running your own code — emulation via J3

- **FACT:** Pulling **DIS (J3-16) low** tri-states the internal EPROM's outputs. It does *not* stop its SPC/DAR tracking. Something else on J3 can then answer reads in that address space. HWREF App. A-3 gives the Ford Calibration Console as the example of this.
  - **FACT (Moates dev page):** The QH "overrides addresses on the bus", the same mechanism F3/F5/F8 chips use. The Moates pages name the BS0/BS3 lines, not EPROMDISABLE.
  - **FACT:** The Timmermann/March 74HC J3 adaptor drives `EPR-DIS` on J3-16 (`../11-j3-interface/reference/march-j3-adaptor-epld.pdf`).
  - **INFERENCE:** Commercial EEC-V products may use the BS lines instead.
- **To build one:** implement your own SPC (16-bit counter) + DAR (16-bit latch) + address-window compare, serving bytes from SRAM. It must follow the Table 10-3 state machine and put data on MB0–7 in time for the CPU's STB falling edge at 5–6 MB/s.
  - **INFERENCE:** That needs a CPLD/FPGA (commercial boards use a Cypress/Atmel PLD + 27C512), or possibly an RP2040/RP2350 PIO with 5 V level translation. A normal MCU in software is too slow.
  - Use DAR reads for calibration tables and SPC reads for code.
- **INFERENCE:** Starting point: emulate only the calibration window. Moates-style chips often switch only part of the space. Keep checksum = 0 or patch the check out.
- Alternatives: (a) socket + replace the EPROM with an adapter board (same MBus logic, in-socket); (b) 87F66 (flash EEPROM) boards could in principle be reprogrammed in circuit via J3 ERASE/PROGRAM pins (+12.75 V) — programming algorithm in HWREF ch.10, untested.

## 7. Live data — three routes

1. **Passive bus snoop on J3 (normal mode, monitor only).** Watch STB/IT/DI/MB, track the DAR, and record every external-RAM write.
   - **FACT (Moates):** This is how the QuarterHorse "shadows" external RAM, passively and without patching. Unpatched snooping therefore gives you everything the strategy keeps in **external** RAM.
   - **FACT (Moates):** CPU register-file values (0x00–0xFF on 8061) never appear on the bus. Those need patch code that copies them out.
   - Needs fast capture logic (FPGA/CPLD/PIO). A logic analyser is fine for experiments.
   - The same capture is the "golden J3 trace" that `../08-emulator-notes/readiness-report.md` milestone M9 asks for.
2. **DCL** (early-'90s EEC-IV with DCL lines on the diag connector). RS-485-style differential link, 2400 baud operational, 9600 used for the handshake. 16-slot frames, PID map request, values for RPM/MAP/spark/ECT, etc.
   - **Update 2026-11-21 (FACT, code and runs):** the strategy sets the rates. 56 of the 57 enabled images start in a 2400-baud UART handshake (CZAJL/DZA1 starts in CART mode at 2400) and switch on Go CART (ANY1, X1L 19200; ZA0, ANTI 9600); X1L and ZA0 answer KOEO, KOER and code reads at 19200, 9600, 4800 and 2400. Commands, PIDs and the error word are decoded. See [`../../emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md) §3 and [`../06-diagnostics/dcl-research/`](../06-diagnostics/dcl-research/README.md).
   - Reference implementation: `flxkrmr/eec-iv-reader-arduino` (self-described WIP), based on `babroval/ford-eec-iv-diagnostic`.
   - **UNKNOWN for EMA-100.** No BOA image exists to scan. The per-catch-code list for the public corpus is answered (FACT: 63 of 113 EEC-IV images carry DCL code, 57 switched on, A9L none): [`../06-diagnostics/dcl-research/dcl-by-strategy.md`](../06-diagnostics/dcl-research/dcl-by-strategy.md).
3. **STO serial patch.** Patch code that streams RAM out of STO (Tom Cloud notes). This makes the CEL flicker. It also needs ROM modification first.

## 8. Practical hardware notes

- **Keys out / power off** before plugging or unplugging anything on J3 (Moates; HWREF warns of CPU damage on bus contention).
- Clean the J3 fingers: remove the conformal coating gently and don't grind through the gold.
- **INFERENCE:**
  - Default every interface pin to Hi-Z at power-up.
  - Put 100–330 Ω series resistors on all J3 lines.
  - Firmware must assert PAUSE (and RESET for 4b) **before** driving anything.
  - **FACT (HWREF 5-65, page image):** 8061 MB0-7/PAUSE/RESET have V_IH min = 2.0 V, so 3.3 V logic can drive them. V_OH is 2.4 V min, ~3.6 V typ, but pull-ups (1k on PAUSE/TSTSTB, 10k on DIS) take lines to 5 V. **Reading needs 5 V-tolerant inputs.** PAUSE/RESET source up to 5 mA when pulled low.
  - Avoid auto-direction translators (TXB/TXS) on lines with 1k pull-ups. Use a 5 V MCU, or direction-controlled 74LVC245/74LVC8T245 parts plus open-drain drive for PAUSE/RESET/MRESET/TSTSTB.
- **Dumper tier:** any slow MCU (the dump is self-clocked; parts are fully static), e.g. Arduino Mega/Uno (5 V native).
- **Snoop/emulate tier:** CPLD/FPGA or PIO-class MCU + SRAM.
- An existing Arduino reader exists: ollopa's "EEC Slurper" (eectuning t=23493, Dec 2022). It was promised for GitHub, but no URL was found.

## 9. Open questions

- J3 pin table for **EMA-100** specifically (Cloud's is a US SD unit). Which ROM chip (8763 ×1/×2, 87C66, mask 8361?) does EMA-100 use? Does J3-22 reach EPROM pin 1 on it?
- Cause of the ~300-byte "clam up" in TSTSTB dumps.
- Whether KAM content survives test-equipment mode (RESET to RAM).

## Sources

- Ford, *EEC-IV Custom ICs Architecture & Hardware Reference*: §5-2 (8061 pins), §5-4.2 (pause), §8-2 (memory modes, pipelining, §8-2.4 external memory dump), ch.10 Tables 10-1/10-2/10-3, App. A-2…A-5. Local copy in `../10-sources/`; origin https://github.com/OpenEEC-Project/Useful-Docs
- Tom Cloud, *Technical Notes on the EEC-IV MCU* (eectch98): Table 15 J3 pinout, "External (Service Port) Control" pp.52–55. https://www.auto-diagnostics.info/pdf/ford_eectch98.pdf
- eectuning.org t=23493 (EECSucka / Son of EECSucka, EEC Slurper, TSTSTB debate), t=24188 (EEC-V SCP reads). https://eectuning.org/forums/viewtopic.php?t=23493
- OpenEEC A9L listing (checksum routine): https://github.com/OpenEEC-Project/EEC-IV_A9L/blob/master/A9L_lst.txt
- Moates QuarterHorse pages (RAM shadowing, patch code): https://shop.moates.net/pages/quarterhorse , https://shop.moates.net/pages/dev-making-new-datalogging-definitions-for-quarterhorse
- DCL implementation: https://github.com/flxkrmr/eec-iv-reader-arduino
- EECSucka archive: https://github.com/OpenEEC-Project/EECSucka-Archive · Ghidra 806x: https://github.com/OpenEEC-Project/Ghidra-EEC-806x · SAD: https://github.com/tvrfan/EEC-IV-disassembler
