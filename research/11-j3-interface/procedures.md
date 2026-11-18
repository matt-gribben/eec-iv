# J3 Procedures: dump, read RAM/KAM, verify, checksum

**Labels:** FACT / INFERENCE / UNKNOWN. Read [`mbus-protocol.md`](./mbus-protocol.md) first. Pin numbers are J3 pins; see [`j3-connector-and-electrical.md`](./j3-connector-and-electrical.md).

---

## 0. Preconditions (every procedure)

1. **Key off / ECU unpowered** when plugging or unplugging anything on J3. **FACT:** Moates gives this as the "golden rule"; HWREF warns that bus contention damages the CPU.
2. Interface powered, **all J3-facing outputs Hi-Z**.
3. Power the ECU. On the bench that means 12 V to VPWR and ground, either via the 60-pin connector or via J3-27/28 (VPWR) and J3-29/30 (GND). **FACT:** EECSucka/Son of EECSucka feed bench 12 V into J3-27/28 through a 1N4001 and take their own logic supply from J3-2 (+5 V VCC).
4. Check that J3-2 reads 5.0 V ±0.5 V before going further.
5. Engine **stopped**. These procedures halt the CPU.

## 1. Identify the ROM device first

Open the module and read the chip markings. **FACT:** HWREF Table 10-2 shows EPROM pin 1 and pin 19 change meaning by chip type.

| ROM marking | Dump method | Do NOT |
|---|---|---|
| 8762 / 8763 (one or two) | §2 TSTSTB dump (Ford's documented method) | — |
| 87C66 / 87F66 | §3 test-equipment dump | Don't pull J3-22 low: on these it is **TSEN**, which swaps in the 4 KB factory shadow memory. |
| 8361 mask ROM | §3 (INFERENCE: the 8361 has a TSTB pin per HWREF ch.9, so §2 may also work) | — |
| 8065 CPU with BS0/BS3 used (EEC-V, some late EEC-IV) | §3 for each bank | — |

**INFERENCE:** If you can't open the box, try §3 first. It uses only the documented STB/IT/DI protocol, which every MBus memory implements.

## 2. Dump by TSTSTB: 8762/8763 ("ROM dump mode")

**FACT:** HWREF §8-2.4 + App. A-3. Andrew March's original EECSucka used this method on EEC-IV (pins from the EECSucka v2.00 schematic).

```
drive  PAUSE (J3-8)  = 0        ; CPU tri-states MB0-7, holds STB/DI/IT HIGH
wait   >= 100 us                ; pause entered at end of current instruction
leave  RESET (J3-10) = 1 (Hi-Z / pulled up)
leave  EPROMDIS (J3-16) = 1
leave  STB/DI/IT (J3-21/25/23) UNDRIVEN   <- the CPU is driving them high
pulse  MRESET (J3-12) = 0 for >= 1 us, then release   ; SPC := 0x2000
wait   >= 1 us                  ; array access ~300 ns
for addr in 0x2000 .. 0xFFFF:
    byte[addr] = read MB0-7 (J3-5,7,9,11,13,15,17,19)
    pulse TSTSTB (J3-22) low >= 200 ns
    wait >= 500 ns              ; generous; device spec ~300 ns
release PAUSE                   ; CPU resumes (or power-cycle)
```

- **FACT:** The SPC wraps from 0xFFFF to 0x0000.
- **FACT:** On a single 8763 (opt 0), bytes above 0x9FFF read as 0xFF (EECSucka notes). Andrew March recommends always dumping the full 0x2000–0xFFFF (56 KB) in case code lives there.
- **FACT (grade C):** Someone in Tom Cloud's notes reported reads "clamming up" after about 300 bytes. **UNKNOWN cause.** Mitigations:
  - Hold PAUSE solidly. J3-8 has only a 1 kΩ pull-up, so drive it with ≥5 mA sink.
  - Re-sync with MRESET and re-read the failing block.
  - Always double-read and compare.

## 3. Dump in test-equipment mode: 87C66/87F66, 8065 banks, or anything

**INFERENCE** (HWREF App. A-2/A-3, Table 10-3) for the pure-protocol form below. **FACT (grade C, Son of EECSucka v5.00 source, `reference/son-of-eecsucka-EECSUCKA.C.txt`)** for the field-proven variant in §3b.

### 3a. Protocol form (preferred first attempt)

```
drive PAUSE (J3-8) = 0 ; drive RESET (J3-10) = 0   ; CPU fully off the bus
wait >= 100 us
drive STB=1, IT=1, DI=1 ; MRESET=1 ; MB = Hi-Z
[8065 only] set BS0 (J3-26), BS3 (J3-24) for the bank
; --- load SPC = 0x2000 ---
DI=0 ; IT=1                         ; Load-SPC mode, interface owns MB
MB=0x00 ; pulse STB low (>=100 ns)  ; low byte
MB=0x20 ; pulse STB low             ; high byte
MB=Hi-Z ; wait 50 ns ; DI=1          ; Read-program mode, ROM drives MB
wait >= 1 us
for addr in 0x2000..0xFFFF:
    byte = read MB
    pulse STB low ; wait >= 500 ns
```

**Random access via the DAR** (for spot checks, and for RAM/KAM in §4):

```
DI=0 ; IT=0 ; MB=lo ; STB pulse ; MB=hi ; STB pulse   ; DAR := addr (addr even)
MB=Hi-Z ; DI=1                                        ; Read-data mode
wait >= 1 us ; even byte = read MB
STB pulse ; wait ; odd byte = read MB                 ; A0 toggled
```

### 3b. Field-proven variant (Son of EECSucka, EEC-V, 2000)

**FACT (grade C):** This sequence is from the source code. PAUSE and RESET are hard-wired to ground.

```
idle: MRESET=1, DI=1, IT=1, ST=1, MB Hi-Z (MB0-4,6,7 via 10k pull-downs; MB5 via 10k from a latch)
select bank: BS0/BS3 = (0,1) bank0, (1,0) bank1, (0,0) bank2, (1,1) bank3
MRESET=0 ; DI=0 ; MB5=0 -> MB=0x00 ; ST pulse
                  MB5=0 -> MB=0x00 ; ST pulse
                  MB5=1 -> MB=0x20 ; ST pulse          (three pulses; author unsure why)
DI=1 ; MRESET=1 ; delay 1 ms                           ; byte @0x2000 now on MB
loop 56 KB: read MB ; ST pulse
```

**INFERENCE:** The extra pulse is consistent with HWREF's note that the 87C66 sets SPC=0x2000 "if two STB pulses are applied while RST is low". If 3a gives garbage, use 3b exactly.

## 4. Reading RAM / KAM

**INFERENCE:** The 81C61 RAM-I/O answers DAR reads in its address range like any MBus memory, so the §3a DAR read should work for it.

- **UNKNOWN:** whether the RAM answers while J3-10 RESET is low. RESET goes to RAM pin 9 and resets its machine-state logic.
- **UNKNOWN:** whether that loses KAM contents.

Recommended experiment order:
1. Snapshot with the **passive snooper** (no bus driving). Every external RAM write while running reconstructs the RAM image over time. It also records every RAM read value, which reveals locations that were written before capture started.
2. Then try PAUSE+RESET with DAR reads. PAUSE-only mode is no use here, because the CPU holds DI/IT high, so only SPC/TSTSTB reads are possible.
3. Before trusting step 2, compare its RAM image with the step-1 snapshot. Also check whether KAM-dependent codes or adaptive values survive the session.

## 5. Verifying a dump

1. **Double-read:** dump twice (power-cycle between) and require byte-identical results.
2. **Reset stub:** 0x2000 should be an 8061 entry sequence. For example, A9L begins `FF FA 21 45` (`nop; di; sjmp`) and 0x2010–0x201F holds interrupt vectors pointing inside the ROM.
3. **Checksum = 0** (§6).
4. **Disassemble** with SAD or Ghidra-806x. Code should flow without hitting `FF` fill in executed regions.
5. Record sha256, catch code, 12A650 part number, ROM chip markings and dump method in `../09-calibrations/roms/MANIFEST.md`.

## 6. ROM checksum

**FACT (A9L disassembly, `Do_Csum` @0x7844):**
- A table of `(start, end)` word pairs at 0x786A, terminated by a zero start word.
- `sum16(words in each range) == 0`, else KOEO code **15**. A9L has one range, 0x2000–0x9FFE.
- A filler word near 0x2004 is adjusted to zero the sum. Setting the start word to 0 skips the test.

**INFERENCE:** Other strategies follow the same pattern at different addresses. Locate the routine by searching for a 16-bit-add loop that compares the sum to zero and calls the trouble-code routine with 15.

Fixing a modified image:

```
s = sum of all 16-bit little-endian words over every range (mod 0x10000)
filler = (filler - s) mod 0x10000
```

## 7. Modifying calibration/code

**Recommended route: emulation, not in-circuit reprogramming.** See [`hardware-spec.md`](./hardware-spec.md) §6.

1. Pull **EPROMDIS (J3-16) low**. **FACT:** the onboard ROM tri-states its outputs and keeps tracking SPC/DAR. Kevin Timmermann's / March's J3 adaptor drives exactly this line ("EPR-DIS").
2. The interface answers reads from SRAM inside a chosen window, e.g. all of 2000–FFFF, or only the calibration region.
3. Keep the checksum at zero, or patch the check.
4. 87F66 parts *can* be electrically erased and programmed:
   - **FACT (HWREF §10-11.2):** VPP (pin 18) and ERS (pin 23) at +12.75 V, a ≥10 ms erase pulse, and a security unlock first.
   - **FACT:** The full algorithm is in a separate Ford "Functional and Electrical Engineering Specification" that is not in the corpus.
   - **UNKNOWN:** whether J3-14/J3-20 reach those pins on a given board.
   - Treat this as out of scope.
