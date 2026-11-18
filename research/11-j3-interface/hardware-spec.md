# J3 Bridge — Hardware & Firmware Specification (draft rev 0.1)

**Status:** design spec, not yet built. **Labels:** FACT (cited), INFERENCE (design reasoning), UNKNOWN.
**Inputs:** [`mbus-protocol.md`](./mbus-protocol.md) (protocol + measured timing), [`j3-connector-and-electrical.md`](./j3-connector-and-electrical.md) (pinout, levels), [`procedures.md`](./procedures.md) (operating sequences).

---

## 1. Goals and phases

| Phase | Function | Bus role | Timing class | Deliverable |
|---|---|---|---|---|
| **P1 Dump** | Read ROM (TSTSTB or test-equipment mode), read RAM via DAR | Master, CPU paused | Self-clocked, µs | `.bin` + sha256, verified twice |
| **P2 Snoop** | Passive capture of every MBus transfer while the engine runs. Shadow external RAM for live data. Golden traces for the emulator. | Listener only | Real time: STB every ≥200 ns (EEC-IV), ≥125 ns (EEC-V) | Live RAM shadow at ≥50 Hz. Trace files. |
| **P3 Emulate** | Replace onboard ROM (EPROMDIS low) and serve an image from SRAM. Live calibration edits. Patched code for extra logging. | Memory slave | Respond ≤150 ns (EEC-IV) | Engine runs on emulated image. Checksum OK. |

One board covers all three phases: the hardware is the same and only firmware differs. P1 has a cheap shortcut (§9).

## 2. Platform choice

| Candidate | 5 V I/O | Deterministic edge timing | Emulation (≤150 ns) | Host link | Verdict |
|---|---|---|---|---|---|
| **RP2350 (Pico 2 / RP2350B boards)** | **FACT:** GPIO0–25 (QFN-60) / GPIO0–39 (QFN-80) are FT, tolerant to 5.5 V *only while IOVDD = 3.3 V*. RP2040 is **not** 5 V tolerant. | **FACT:** PIO at 150 MHz (6.7 ns/instr): wait-on-pin, programmable sample delay, `MOV PINDIRS` bus turnaround | **INFERENCE:** ~35–50 ns STB→data with prefetch. PicoROM (RP2040) shows 70 ns full decode. One ROM / Pico2ROMEmu (RP2350 PIO) serve 5 V buses at 10–12 MHz. | USB FS (~1 MB/s) | **Chosen.** |
| STM32F411 (Black Pill) | FACT: FT pins to VDD+4 V (input mode only, VDD present) | Timer-triggered DMA of GPIO port. Strobe-to-sample latency/jitter not documented. | INFERENCE: software ISR too slow and jittery | USB FS | OK for P1. P2 only with an external 74LVC574 latch. Not P3. |
| STM32H7 | FT (internal pulls off >4 V); DCMI 8–14 bit @ ≤80 MHz (fixed edge) | DCMI/DMA | No | USB HS (ULPI board) | Overkill. Fixed-edge capture misses DI/IT-edge reads. |
| ESP32 / ESP32-S3 | **FACT:** not 5 V tolerant (3.6 V max) | S3 LCD_CAM 8–16 bit on external PCLK ≤40 MHz (fixed edge) | No | Wi-Fi / USB FS | **Not as bus engine.** Optional Wi-Fi/BLE companion (§8.4). |
| iCE40UP5K FPGA | **FACT:** 3.46 V VCCIO, 3.6 V abs max. Needs translators. | Fully deterministic | **FACT:** 128 KB SPRAM holds 2× 64 KB images | Via MCU | Rev B option for EEC-V (125 ns) or if RP2350 P3 margins prove thin. |

**Decision (INFERENCE):**
- An **RP2350** does all bus work in PIO.
- **SN74LVC8T245** dual-supply translators sit between it and J3. They give real 5 V CMOS outputs, Ioff, and VCC isolation (outputs Hi-Z if either supply is off).
- The translators solve the power-sequencing hazard. The RP2350's 5 V tolerance disappears when it is unpowered (3.63 V abs max at IOVDD = 0) while the ECU bus sits at 5 V.

Board choice:
- An **RP2350B module that breaks out all 48 GPIO and has PSRAM**, e.g. Pimoroni PGA2350 (INFERENCE: verify SKU). The full build needs 31 GPIO (§4), and PSRAM gives trace buffer space.
- Plain **Pico 2** only for the reduced EEC-IV-only build.

## 3. Block diagram

```
                ECU side (5 V, VCCB from J3-2)                       MCU side (3.3 V)
 J3 (2x17 IDC on ribbon)
  MB0..MB7  ──100R──┐  U1 SN74LVC8T245  B<->A ────────────── GP0..GP7   (PIO in/out, consecutive)
                    └─ DIR = U1_DIR (GP11), /OE = U1_OE (GP12, pulled up = Hi-Z)
  STB,IT,DI ──47R───┐  U2 SN74LVC8T245 (ONLY these 3 lanes; other lanes tied off)  ── GP8 IT, GP9 DI, GP10 STB
                    └─ DIR = U2_DIR (GP13, 10k pull-down = B->A listen); A->B only in MASTER (test-equipment) mode
                       /OE = U2_OE (GP14, 10k pull-up = Hi-Z)
  PAUSE  (J3-8)  ─┐
  RESET  (J3-10) ─┤   U3 74LVC06A x2 (INVERTING open-drain, outputs 5.5 V-tolerant, Ioff)  <── GP15..GP21
  MRESET (J3-12) ─┤      MCU pin HIGH = assert (pull line low); MCU pin LOW / floating / reset = RELEASED
  TSTSTB (J3-22) ─┤      10k pull-DOWN on every U3 input -> released while MCU is in reset or unpowered
  EPROMDIS (J3-16)┤      (RP2350 pads come out of reset with pull-downs; INFERENCE: verify, but the
  BS0   (J3-26)  ─┤       external pull-downs make the default independent of it)
  BS3   (J3-24)  ─┘      BS0/BS3 are driven ONLY from here (never via a translator)
  Readback: U4 SN74LVC244A @3.3 V, OE tied active, inputs 5.5 V-tolerant, Ioff; permanently ECU->MCU
            PAUSE, RESET, MRESET, EPROMDIS, BS0, BS3 (J3 side, through 10k)  ──> GP22..GP27
  J3-2 VCC  ── 10k/20k divider ──> GP28/ADC (presence + level monitor)
  J3-29/30 GND ── board GND
  J3-27/28 VPWR ── optional bench-feed jack via 1N5819 + 1 A PTC (default NOT fitted)
  TVS array (5 V working) on all J3 signal lines; 100 nF + 10 µF on VCCB
```

Pin numbers are illustrative. They must satisfy the PIO rules:
- `IN` base pins are consecutive: MB0–7, IT, DI, STB = GP0–GP10. One `in pins, 11` grabs everything.
- `OUT`/`SET` covers MB0–7.
- Side-set drives U1_DIR/U1_OE during bus turnaround.

## 4. Pin budget (RP2350)

| Group | Count |
|---|---|
| MB0–7 | 8 |
| IT, DI, STB | 3 |
| Translator DIR/OE ×2 | 4 |
| Open-drain controls (PAUSE, RESET, MRESET, TSTSTB, EPROMDIS, BS0, BS3) | 7 |
| Readback via U4 (PAUSE, RESET, MRESET, EPROMDIS, BS0, BS3) | 6 |
| VCC sense (ADC) | 1 |
| Status LED / button | 2 |
| **Total** | **31** |

- **Too many for a Pico 2**, which exposes 26 usable GPIO (GP0–22, 26–28). Use an **RP2350B (QFN-80, 48 GPIO) module that breaks out all GPIO**.
  - INFERENCE: e.g. the Pimoroni **PGA2350** (RP2350B + PSRAM, all GPIO on a pin-grid) or a WeAct RP2350B core board.
  - Verify the current SKU's pin breakout and PSRAM before layout. Don't assume the Pico-form-factor "Pico Plus 2" exposes the extra GPIO.
- **EEC-IV-only fallback on a Pico 2:** drop BS0/BS3 drive and readback, LED and button. That leaves 21 pins.

## 5. Bill of materials (core)

| Ref | Part | Qty | Notes |
|---|---|---|---|
| MCU | RP2350B module with all GPIO broken out + PSRAM (e.g. Pimoroni PGA2350), or Raspberry Pi Pico 2 for the EEC-IV-only reduced build | 1 | Verify breakout and PSRAM before layout |
| U1, U2 | **SN74LVC8T245** (TSSOP-24) | 2 | VCCA = 3.3 V (from MCU board), VCCB = J3-2 5 V. FACT: tpd A→B 4.4 ns, B→A 6.0 ns, OE 6.8 ns. |
| U3 | **SN74LVC06A** (hex *inverting* open-drain, outputs tolerate 5.5 V) ×2, or 7× 2N7002 (gate = assert, 100 k gate pull-down) | 2 | Inverting, so a low or floating MCU pin = line released. 10 k pull-down on each input. PAUSE/RESET need ≥5 mA sink (1 kΩ ECU pull-ups; FACT: I_IN up to −5 mA). **Do not use the non-inverting 74LVC07A**: RP2350 reset pull-downs would assert PAUSE/RESET/EPROMDIS. |
| U4 | **SN74LVC244A** @3.3 V | 1 | Permanent J3→MCU readback (PAUSE, RESET, MRESET, EPROMDIS, BS0, BS3) through 10 k series. Inputs 5.5 V-tolerant, Ioff. Never drives J3. |
| J1 | 2×17 0.1" box header + 2×17 IDC card-edge on ≤150 mm ribbon | 1 set | Card-edge mates J3 positions 3–32 (Timmermann layout) |
| R | 100 Ω ×8 (MB), 47 Ω ×5 (STB/IT/DI/BS) | 13 | Damping + contention limit. Add a 47–100 pF footprint on STB (March) |
| TVS | Low-cap 5 V ESD arrays (e.g. TPD4E05U06-class) | 4 | J3 side |
| R | 10 k pull-ups on U1/U2 /OE (to VCCA) → default Hi-Z. 10 k pull-down on DIR → B→A (listen) default. | 4 | Safe power-up state |
| Div | 10 k / 20 k for J3-2 sense | 1 | 5 V → 3.3 V into ADC |
| Opt | SN74LVC574A latch | 1 | Only for an STM32 variant (STB-clocked capture) |
| Opt | iCE40UP5K + 2× 8T245 | — | Rev B (EEC-V / hard-real-time emulation) |

## 6. Firmware architecture (RP2350, pico-sdk C)

INFERENCE throughout. These are design rules derived from the protocol and timing facts.

### 6.1 Safety state machine (core 0)

```
SAFE ──(cmd + VCC ok)──> ARMED_LISTEN ──(cmd)──> PAUSING ──(PAUSE low ≥100 µs, readback ok)──> DUMP_TSTB
  ^                           │                     └──(RESET low too)──> MASTER (test-equipment)
  └──── any fault / USB loss / VCC out of range / timeout ── release all open-drains, OE high ─┘
                              └──(cmd, EPROMDIS low)──> EMULATE
```

- **SAFE:** all open-drains released, U1/U2 OE high (Hi-Z). This is the power-on state, enforced by hardware pulls before firmware runs.
- **ARMED_LISTEN:** U1/U2 enabled B→A only (listen). Used for P2 snoop.
- **Driving MB/STB/IT/DI is allowed only in MASTER.** Entry requires:
  - PAUSE readback low ≥100 µs, and
  - RESET readback low, and
  - STB/IT/DI observed static (no strobes for 50 µs).
- **EMULATE:**
  - U2 stays B→A, because the CPU drives STB/IT/DI.
  - U1 DIR is toggled by PIO side-set per DI.
  - EPROMDIS is pulled low *only after* the image is loaded and verified.
- A watchdog drops to SAFE if the host is silent for more than N seconds during master modes.

### 6.2 P1 — dump (no PIO needed, but PIO gives clean pulses)

- **TSTSTB dump:** follows `procedures.md` §2, ≈1.5 µs/byte (56 KB in <0.1 s). Read each byte 3× and require agreement. Report any mismatch with its address.
- **Test-equipment dump:** follows `procedures.md` §3a, with the §3b fallback selectable by flag. Loop over banks for 8065.
- **DAR random read:** for RAM/KAM and spot checks.

### 6.3 P2 — snoop / RAM shadow

PIO SM0, conceptually:

```
.wrap_target
  wait 1 gpio STB          ; idle high
  wait 0 gpio STB          ; falling edge = sample point (FACT: CPU samples/latches on STB↓)
  nop [D]                  ; optional programmable delay (D cycles) for hold-margin tuning
  in pins, 11              ; MB0-7, IT, DI, STB
  push noblock
.wrap
```

- **Second SM:** samples on **DI↓ and IT↑ edges while (DI,IT) = (1,0)**. FACT: the second byte of a data-word read has no STB (HWREF App. A-2).
- **DMA:** ring buffer in SRAM. **Core 1** runs the memory-device state machine: SPC, DAR, mode, byte-pointer.
- **RAM shadow:** a 64 KB mirror. Every `WR [DAR]` and every `RD [DAR]` updates `mirror[DAR]`. The host polls `SHADOW_READ(addr,len)` at 20–100 Hz, which needs very little USB bandwidth. FACT: Moates' QH does the same. CPU registers 0x00–0xFF never appear (patch code needed; P3).
- **Trace mode:**
  - Log SPC loads (jumps), DAR loads, WR/RD data, with a 32-bit timestamp (PIO-counted or `timer`).
  - Instruction fetches are **not** logged. They are reconstructable from SPC loads plus the dumped ROM. In SD20 this cuts events by ~70%.
  - Destination: PSRAM. FACT (SD20): 1,092 non-fetch bus bytes in 1.64 ms ≈ 0.67 M/s. At ~4 B per logged byte that is ≈2.7 MB/s, so 8 MB holds ~3 s. Stream at USB FS with on-chip compression, or capture-then-upload.
- **Validation:**
  - Replay `captures/SD20.LA` samples through the core-1 decoder (unit test on host and target). It must reproduce `decode_la.py --trace` exactly.
  - On the car, the RAM shadow must show plausible RPM/ECT words once located via disassembly.

### 6.4 P3 — emulation

Image: 64 KB (or the 2000–FFFF window) in SRAM, double-buffered for live edits.

**Prefetch principle (INFERENCE from the MBus model):** the next byte the CPU can ask for is always known before it asks.

| Mode | Next byte | When it is known |
|---|---|---|
| (1,1) read-program | `img[SPC+1]` | After each STB↓ |
| (1,0) read-data | `img[DAR]`, then `img[DAR^1]` | DAR is complete ≥400 ns before DI↑ (measured) |
| Load SPC/DAR | Nothing to output | CPU drives the bus |

**Proposed split:**
- **PIO SM_EV:** detects STB↓ / DI / IT edges and pushes `(mode, MB)` to core 1.
- **Core 1, tight loop with no interrupts:**
  - Updates SPC/DAR.
  - Computes the two candidate bytes `next_prog = img[SPC]` and `next_data = img[DAR]`.
  - Writes them into SM_OUT's TX FIFO or a scratch register.
- **PIO SM_OUT:**
  - On DI↑ (memory owns the bus) with the address inside the emulated window: sets U1 DIR = A→B, enables the MB pindirs, and outputs `next_prog` or `next_data` according to IT.
  - On each STB↓ in read modes: outputs the following prefetched byte.
  - On DI↓: releases the bus *first* (pindirs in, U1 DIR B→A).

**Timing budget (EEC-IV):**
- Translator in (6 ns) + PIO sync (13 ns, or 0 with bypass) + 2–4 PIO instructions (≤27 ns) + translator out / OE (7 ns) ≈ **50 ns**.
- Deadline: ≈150 ns after STB↓ / DI↑.
- **The critical path is core 1 keeping prefetch ahead.** Prototype and scope this before trusting the engine with it (Q8).

**Hold rule (FACT, measured from captures with `decode_la.py`):** in read-program mode the genuine ROM changes MB **25–50 ns after STB↓**, usually before STB↑. This holds for SD20 (EEC-IV) and VFA2 (EEC-V). The CPU therefore samples at or very near STB↓.

**Emulator rule (INFERENCE):** after STB↓,
- keep the old byte for ≥20 ns (translator delay alone gives ~10 ns),
- present the next byte between STB↓+20 ns and the deadline. Switching on STB↑ (≈+67 ns EEC-IV) is a safe, simple choice.

**Window and address decode:**
- Emulate 2000–FFFF.
- Never drive for DAR addresses below 0x2000 (RAM / I/O).
- Never drive for the ROM-port addresses (0930/0934/0938/0F30) unless emulating them.

**Safe handover sequence:**
1. ECU off.
2. Plug in the bridge.
3. Load the image.
4. Arm EMULATE with EPROMDIS held low *before* ECU power-up.
5. Power the ECU.

Never switch the ROM source while the CPU is running.

**Live edits:**
- Host writes to the shadow image.
- Core 1 swaps bytes between CPU accesses.
- Same principle as the QH "realtime emulation".
- Keep the checksum valid, or patch out the check (`procedures.md` §6).

**EEC-V (8065):**
- Budget ≈90 ns, plus bank select (BS0/BS3 sensed).
- Move to Rev B (iCE40UP5K bus engine, RP2350 as host) if Rev A margins are below 2×.

## 7. Host protocol (USB CDC, COBS-framed, little-endian)

| Cmd | Args | Reply | Allowed state |
|---|---|---|---|
| `INFO` | — | fw version, board ID, VCC mV, state | any |
| `SAFE` | — | ok | any |
| `SELFTEST` | — | translator/open-drain loopback results (ECU unplugged) | SAFE |
| `DUMP_TSTB` | start, len, reads=3 | stream of data blocks + mismatch list | SAFE→DUMP_TSTB→SAFE |
| `DUMP_TE` | bank, start, len, variant(a/b) | stream | SAFE→MASTER→SAFE |
| `READ_DAR` | addr, len | data | MASTER |
| `SNOOP` | mode (shadow/trace), filters | ok, then async event blocks | ARMED_LISTEN |
| `SHADOW_READ` | addr, len | data + age stats | ARMED_LISTEN |
| `EMU_LOAD` | offset, data, crc | ok | SAFE |
| `EMU_ARM` | window lo/hi | ok (EPROMDIS low) | SAFE→EMULATE |
| `EMU_POKE` | addr, data | ok | EMULATE |

Host tool: Python CLI `j3` (`j3 dump --method tstb -o 1GAA.bin`, `j3 snoop --shadow`, `j3 emu load x.bin`). It runs `validate_bin.py`-style checks on every dump.

## 8. Variants and options

1. **Rev 0 "quick dumper" (fastest route to a first 1GAA dump):**
   - Hardware: an Arduino Mega 2560 or Uno (native 5 V I/O) with 220 Ω series resistors on MB/STB/IT/DI, 2N7002s for PAUSE/RESET/MRESET/TSTSTB, and ground and VCC taken from J3.
   - It only needs to do `procedures.md` §2/§3 at µs speeds.
   - FACT precedent: March's EECSucka was a parallel port plus 74HC157/373.
   - Limitation: P1 only. No translator OE, so the interlock is firmware-only.
   - Plug/unplug only with the ECU **unpowered**. Then power the ECU (engine stopped) to dump, per `procedures.md` §0.
   - **Connect ground only** between the Arduino and J3 (J3-29/30). Don't tie J3-2 (ECU +5 V) to a USB-powered Arduino's 5 V rail.
   - Put 100 k pull-downs on the 2N7002 gates so a resetting Arduino releases PAUSE/RESET.
2. **STM32F411 variant:** possible for P1 and P2 if a 74LVC574A latch clocked by STB feeds GPIO. It can't capture DI/IT-edge reads cleanly and can't do P3. Not recommended.
3. **Rev B (FPGA):** an iCE40UP5K holds the MBus state machine plus SPRAM image (128 KB = 2 banks). The RP2350 handles USB and control. Use it for EEC-V or hard-deterministic emulation.
4. **Wireless companion:** an ESP32-C3/S3 on UART to the RP2350 for Wi-Fi dashboards of the RAM shadow. It never touches J3.

## 9. Bring-up and test plan

1. **Bench harness:** EMA-100 on a fused, current-limited 12 V supply (pins 1, 37/57, ground 40/60). Confirm J3-2 = 5.0 V and J3-8 idle high (1 k pull-up).
2. **Passive first:** logic analyser on J3 (MB0–7, STB, IT, DI) with the engine off and key on. Decode with `captures/decode_la.py`-style logic. This verifies the pinout (Q2) without driving anything.
3. **Self-test fixture:** a second Pico 2 emulating an 8763 (SPC/DAR/TSTB) from a known image, e.g. A9L.
   - Develop all dump modes against it before touching a real ECU (cf. March's J3 simulator).
   - It also serves as a P3 rehearsal.
4. **P1 on the real ECU:** TSTSTB or test-equipment depending on the ROM marking (Q1). Two full dumps must be identical. `validate_bin.py` must pass (reset stub, vectors, checksum 0).
5. **P2:** compare snoop decode against simultaneous logic-analyser capture. Run the shadow at idle and confirm the RAM changes plausibly.
6. **P3:** scope DI↑→MB valid and STB↓→MB valid margins on the bench ECU with the *stock* image. The ECU must run identically (KOEO pass, no code 15) before any modified image is used.

## 10. Risks

| Risk | Mitigation |
|---|---|
| Bus contention damages the 8061 (FACT HWREF A-3) | Hi-Z default, translator OE, interlock, series resistors |
| Pin-1/pair offset on the card edge puts 12 V on logic | Keyed/blocked positions, clear marking, continuity check of 29/30 = GND before power |
| Back-power through I/O when one side is off | 8T245 Ioff + VCC isolation. VCCB from J3-2. |
| 87C66 board strobed on J3-22 (TSEN) → reads shadow array | Identify ROM first. Firmware refuses TSTB mode unless the user confirms the chip type. |
| Emulation latency margin | Prefetch design, scope verification, Rev B FPGA fallback |
| USB FS bandwidth for trace | Shadow mode for live data. Fetch-elided traces to PSRAM. |
