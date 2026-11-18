# MBus Protocol (as seen on J3)

**Labels:** FACT / INFERENCE / UNKNOWN (corpus convention). "HWREF" = Ford *EEC-IV Custom ICs Architecture & Hardware Reference* (`../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`). "SD20 capture" / "VFA2 capture" = logic-analyser captures in [`captures/`](./captures/).

---

## 1. Signals

| Signal | Driven by | Meaning |
|---|---|---|
| MB0–MB7 | CPU or memory (bidirectional) | Multiplexed address bytes, data bytes, instruction bytes. MB0 = LSB. |
| STB\\ (ST, STROBE) | CPU | Active-low pulse ≈ 1 crystal period wide. Its **falling edge** is the bus event: it latches CPU→memory bytes, and it is when the CPU samples memory→CPU bytes. It is not continuous; there is no bus clock. |
| IT | CPU | 1 = program (SPC) traffic, 0 = data (DAR) traffic. |
| DI | CPU | 1 = memory drives MB, 0 = CPU drives MB. When DI changes, both sides float MB briefly to avoid contention. |

**FACT (HWREF App. A-5):**
- DI and IT rise only after φ1 falls and never together with a STB pulse.
- They can fall with or without a STB.
- The bus is "asynchronous"; STB is the de-facto clock.

## 2. Memory-device state machine (what an emulator must implement)

Each memory chip holds:
- a 16-bit **SPC** (slave program counter, auto-increments),
- a 16-bit **DAR** (data address register),
- a byte-pointer bit (low/high) for each.

**FACT (HWREF Table 10-3, App. A-2; verified against the SD20 decode below):**

| DI | IT | Mode | On each STB↓ |
|---|---|---|---|
| 0 | 1 | Load SPC | 1st ↓: MB → SPC low byte. 2nd ↓: MB → SPC high byte (= a jump/call/return/interrupt). |
| 1 | 1 | Read program | Byte @SPC is on MB. ↓ = CPU samples it, then SPC += 1 and the next byte is output. |
| 0 | 0 | Load DAR, then write | 1st ↓: DAR low. 2nd ↓: DAR high. With DI/IT unchanged: 3rd ↓ writes MB → [DAR], toggling A0; 4th ↓ writes the other byte. |
| 1 | 0 | Read data | Byte @DAR is output as soon as the mode is entered. ↓ = CPU samples it, A0 toggles, the other byte is output. For a word, the CPU reads the 2nd byte on the **next DI↓ / IT↑ edge, not a STB**. |

Rules:
- **FACT:** Both address bytes are always sent, low byte first.
- **FACT:** Data words are aligned (low byte at the even address).
- **FACT:** Only one word can be read before the DAR must be reloaded.
- **FACT:** A memory device answers only for addresses inside its range (Table 10-1 options). Each chip compares independently, so a mis-designed add-on can fight the onboard ROM or RAM (Cloud notes, p.52).
- **FACT (HWREF App. A-2):** After the opcode at a new jump target, the CPU waits one machine state before the next fetch. This "wait state" gives the memory time to restart its pipeline.
- **FACT (HWREF §8-2.3):** Internal array access time is ≈300 ns. The ROM hides this with a 2-byte prefetch latch, so a sequential fetch is fast and the first byte after a jump is slow.
- **FACT (March, J3 adaptor notes):** With the Timmermann 74HC adaptor, loading the SPC "clobbers" the DAR. This is harmless because the 8061 always reloads the DAR before a data access.

### Reference implementation in discrete logic

**FACT** (`reference/march-j3-adaptor-epld.pdf`, Kevin Timmermann design as built by Andrew March, 1998):
- **SPC:** 4× 74HC161 counters, loaded from MB nibbles by `RPC-LD\` (DI=0, IT=1) and clocked by `RPC-CLK` (STB & IT).
- **DAR:** 2× 74HC574 latches, cascaded so successive bytes shift through, clocked by `DAR-CLK` (STB & !IT & !DI).
- **Address select:** 4× 74HC157 muxes choose SPC vs DAR by IT.
- **A0 for data reads:** an XOR (`D0-INV`) toggles A0 on each strobe in read-data mode.
- **Memory:** 27C512, with OE gated by DI and an address-window decode. A jumper selects C000–FFFF, 2000–FFFF, or "EPROM disable".
- **Override:** `EPR-DIS` goes to J3-16.
- **Board-level note:** March added 100 Ω + 47–100 pF on STB to stop ringing over ribbon cable.

## 3. Measured timing (decoded from the archived captures)

Decoder: `captures/decode_la.py` (see [`captures/README.md`](./captures/README.md)). Sample-quantised: ±1 sample.

| Quantity | EEC-IV SD20 (8061), 50 ns/sample | EEC-V VFA2 (8065), 25 ns/sample |
|---|---|---|
| STB low width | 50–100 ns (≈67 ns) | 25–50 ns |
| Minimum STB→STB spacing | **200 ns** | **125 ns** |
| Sequential fetch STB→STB (common) | 250 ns (also 500 ns) | 125–150 ns (also 275–300 ns) |
| DI↑ → next STB↓ (memory must have data valid) | **200–250 ns** | **125–150 ns** |
| DI↑ (IT=0, data read) → STB↓ | 200–250 ns | 125–150 ns |
| DI↓ → next STB↓ (CPU drives address) | 400–450 ns | 225–250 ns |
| ROM changes MB after STB↓ (read-program; = data hold seen by CPU) | **25–50 ns**, usually before STB↑ | 25–50 ns |
| Strobes in capture | 3,667 in 1.64 ms | 2,729 in 0.82 ms |

**What a responder has to meet** (INFERENCE from the table):

| Event | Must do | Deadline |
|---|---|---|
| STB↓ in read-program mode | Put the byte @SPC+1 on MB, after setup and translator delay | ≈150 ns (EEC-IV) / ≈90 ns (EEC-V) |
| DI↑ (enter a read mode) | Put the first byte on MB | ≈150 ns (EEC-IV) / ≈90 ns (EEC-V) |

- Sequential fetches can be **prefetched**: the next byte is always SPC+1, known one cycle ahead.
- The DI↑ case is the hard one for random data reads. The DAR became known at the previous STB↓, so there are ≥400 ns from DAR-high-byte to DI↑. The lookup can start then, and only the output enable has to happen on DI↑.

**Sanity check of the decode (FACT, SD20):** `SPC←394C` followed by `c3 01 14 02 34` → `DAR←0214`, `WR 00 00`.
- That is the 8061 `stw R34,[R0+214]`, and the bus shows exactly the expected DAR load plus a 2-byte write.
- Earlier, `a3 01 0c 02 30` → `DAR←020C`, `RD` = `ldw R30,[R0+20C]`.
- There are 187 SPC loads (jumps) in the capture.

## 4. CPU bus-drive modes (how an external device takes the bus)

**FACT (HWREF App. A-3, Table A-3):**

| PAUSE\\ (J3-8) | RESET\\ (J3-10) | Mode | CPU MB0-7 | CPU STB/DI/IT | Use |
|---|---|---|---|---|---|
| H | H | Normal | active | active | **Monitor only.** Driving the bus here "will result in damage to the microprocessor". |
| H | L | Reset | Hi-Z | STB free-runs; DI/IT indeterminate | — |
| L | H | ROM dump | Hi-Z | **held HIGH** (= read-program mode) | 8762/8763: clock with TSTSTB (J3-22). |
| L | L | Test equipment | Hi-Z | **Hi-Z** (and BS0–3 on 8063/8065) | External device is bus master. |

**FACT (HWREF §5-4.2):**
- Pause takes effect at the end of the current instruction (≤42 states ≈ 7.2 µs @18 MHz).
- In pause, the watchdog is cleared and halted and the CPU executes NOPs.
- There is no "paused" output. Wait ≥10 µs (INFERENCE: use 100 µs).

**FACT:** J3-10 RESET also goes to the 81C61 RAM-I/O pin 9 (Cloud Table 15). Test-equipment mode therefore resets the RAM's control logic too.

## 5. Memory devices on the bus (8061 EEC-IV)

| Device | Size / range | Notes |
|---|---|---|
| 8762 EPROM | 16 KB | Opt0 2000–5FFF / opt1 6000–9FFF. ROM port 0930/0934. |
| 8763 EPROM | 32 KB | Opt0 2000–9FFF / opt1 A000–FFFF (24 KB usable). ROM port 0930/0938. Two 8763s = 56 KB. |
| 87C66 / 87F66 | 56 KB, 2000–FFFF | Plus 4 KB shadow at 2000–2FFF when TSEN=0. Port 0930 (mask A) / 0F30 (mask D). 87F66 = flash. |
| 8361 | 8 KB mask ROM + 128 B RAM | Early/small modules. |
| 81C61 RAM-I/O | 2 K × 8 + 5-bit port | Off-chip RAM, KAM. |

**FACT:** All are TTL-compatible, +5 V ±10%, and fully static. They need no clock, so a dumper may run arbitrarily slowly (HWREF ch.10).
