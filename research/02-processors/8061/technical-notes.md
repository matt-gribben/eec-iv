# Intel 8061 — Deep Technical Notes

**Topic**: Intel 8061 (MCS-96 family / Ford EEC-IV CPU)  
**Goal**: Facts for reverse engineering and an instruction-accurate emulator of genuine EEC-IV ROM dumps.  
**Primary source**: Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide*, January 1991 (First Edition).  
**Supporting**: Tom Cloud *Technical Notes on the EEC-IV MCU* (eectch98, 1998); Intel AP-248 *Using the 8096*; Wikipedia 8061/MCS-96; community RE (SAD, EECTuning).

Convention in this document:

- **FACT** — stated in Ford official docs or clearly confirmed by multiple primary sources.
- **INFERENCE** — reasoned from FACT + code/hardware practice; labeled.
- **UNKNOWN** — not established; see [open-questions.md](open-questions.md).
- **CONFLICT** — sources disagree; preferred resolution given.

---

## 1. Identity and role in EEC-IV

### 1.1 What the 8061 is

**FACT**: The Intel **8061** is a 16-bit microcontroller designed specifically for Ford’s **EEC-IV** electronic engine control. The commercial **MCS-96** family (8096, 8x196, …) originated as a **derivative** of the 8061 core, not the other way around.

**FACT**: Second-sourced by **Toshiba** (part numbers **6126 / 6127**) and **Motorola**. Cloud notes Motorola units can “slip spec” and differ slightly in timing, especially at elevated temperature on 15/18 MHz parts.

**FACT**: Used across nearly all Ford vehicles with EEC-IV from introduction (**1983**, 1.6L Escort/Lynx/EXP/LN7) through late 1990s modules; later high-end / EEC-V paths move to **8065** and other cores.

### 1.2 Design goals (from EEC-IV literature)

**FACT** (SAE 820900 abstract only — full PDF **not local** as of 2026-08-03; DOI [10.4271/820900](https://doi.org/10.4271/820900)):

- EEC-IV planned for system capability, flexibility, and cost/reliability under Federal/consumer pressure on emissions, economy, and performance for Ford powertrains through the 1980s; paper reviews capabilities/features and future requirements within that envelope. First apps: 1983 1.6L EFI Escort/Lynx/EXP/LN7.

**FACT** (Cloud *Hardware* section — **not** verified as SAE 820900 text; Cloud 1997 lacked a 820900 copy and only referred readers to it):

Cloud lists the following as design goals for the custom microprocessor (8061 + companion memory):

1. I/O-intensive design with high-speed digital I/O (HSI/HSO co-processors).
2. Fast multi-channel on-chip A/D.
3. Hardware multiply and divide.
4. Multi-level prioritized interrupts.
5. Variable data types: bit, byte, word, double-word.
6. Watchdog timer.
7. Regular software architecture (register-to-register).
8. Large address space with minimized off-chip memory access overhead → **M-Bus + slave PC**.

**INFERENCE:** Items 1–8 match Ford silicon features documented elsewhere (pocket guide) and are likely aligned with SAE 820900’s “capabilities and features” section, but until the PDF is acquired they must be cited as **Cloud**, not as SAE 820900.

### 1.3 Relationship to 8096 / MCS-96

| Area | 8061 (Ford) | 8096 (commercial) |
|------|-------------|-------------------|
| Memory bus | **M-Bus** burst + slave PC in memory chips | Conventional multiplexed AD bus |
| HSI | **8** channels, dedicated | **4** HSI-style inputs (shared pins) |
| HSO | **10** dedicated outputs | **6** HSO outputs |
| ADC | **13** ch, 10-bit, non-sampling (WP) | Fewer channels; later parts sampling |
| On-chip ROM | **None** (external companion ROM) | Optional on-chip ROM variants |
| Reset vector | **`0x2000`** | Often **`0x2080`** after RST |
| Interrupt table | **`0x2010`–`0x201E`**, Ford sources | Different layout at `0x2000+` |
| `RETI` | **`F1` present** | Not the same; 8096 uses different ISR exit |
| `RST` opcode `FF` | **NOP** | System reset |
| Pinout | Custom 68/40 | 48/68 JEDEC-style MCS-96 |

**INFERENCE**: An emulator can reuse MCS-96 **instruction semantics** carefully, but must use **8061 SFR map, vectors, bus, and opcode differences**. Blind 8096 emulation will fail on real EEC dumps.

---

## 2. CPU organization

### 2.1 Major blocks

**FACT** (Ford + Cloud block diagrams):

- **RALU** (register arithmetic logic unit) — 16-bit, no accumulator; operates directly on register file.
- **Register file** + **SFR space** in low 256 bytes.
- **Control unit** — instruction register + decode / micro-sequencing.
- **Memory controller** — drives M-Bus; maintains **slave PC** concept for instruction stream.
- **Clock generator** — divides crystal by **3** → machine **state**.
- **Interrupt controller** — 8 sources, mask, pending, two-level priority.
- **HSI unit** — edge capture FIFO co-processor.
- **HSO unit** — timed output CAM co-processor.
- **A/D converter** — 10-bit successive approximation, multi-channel mux.
- **Watchdog timer**.
- **I/O ports** — LSO, bidirectional I/O.

Internal dual-bus structure: **A-bus** (address-oriented, 8-bit paths in diagrams) and **D-bus** (16-bit data path to RALU).

### 2.2 Register-to-register model

**FACT**: Any register-file location can be source/destination for most ops. Three-operand forms (`AD3W Ra,Rb,Rd` etc.) reduce temporary traffic.

**FACT**: Data types:

| Type | Size | Alignment rule (MCS-96 family) |
|------|------|--------------------------------|
| Byte | 8 | any |
| Word | 16 | even address |
| Double-word / long | 32 | typically 4-byte for multiplies/divides |

**VERIFY**: Hardware response to misaligned word access (trap vs mask LSB) — [open-questions.md](open-questions.md).

### 2.3 Zero register

**FACT**: Address **`0000`/`0001`** always reads as zero; writes discarded.

**FACT**: Enables “absolute” addressing via long-indexed mode with index = zero register (`LDW Rw, addr[0]`).

### 2.4 Stack pointer

**FACT**: Word at **`0010`–`0011`**. Grows downward (PUSH decrements SP by 2 before store — MCS-96 convention confirmed in Ford instruction ops: `SP ← SP-2; (SP) ← value`).

**FACT**: Stack may reside in on-chip register file **or** external RAM; instruction state times differ (internal vs external columns in Ford tables).

### 2.5 Program status word (PSW)

**FACT** (Ford A6):

```
15    14─8   7  6  5  4  3  2    1    0
I    ones    Z  N  V VT C N+Z  C+Z  ST
```

- **I**: global interrupt enable (`EI`/`DI`, also affected by `PUSHF`/`POPF`).
- **Z, N, V, VT, C, ST**: standard arithmetic/logic flags.
- **N+Z, C+Z**: composite flags for signed/unsigned condition codes (updated by compares/arithmetic).
- Bits 14–8 hardwired **1**.

Reset PSW = **`0x7F00`** → interrupts disabled, flags clear, fixed ones present.

`PUSHF`/`POPF` (`F2`/`F3`, Ford mnemonics PUSHP/POPP) transfer PSW to/from stack and clear flags on push path (MCS-96 style).

---

## 3. Address space and memory map

### 3.1 Logical space

**FACT**:

- Flat **64 KiB** unified program/data space.
- CPU can execute from any address (including RAM) in principle.
- **On-chip**: `0000`–`00FF` only.
- **Everything else**: external via M-Bus (ROM, RAM, KAM, console windows, peripherals).

### 3.2 Low 256 bytes (on-chip)

See [tables.md §2](tables.md). Summary:

| Range | Contents |
|-------|----------|
| 0000–0001 | Zero register |
| 0002–000F | SFRs (ports, A/D, timer, interrupt, HSI/HSO) |
| 0010–0011 | Stack pointer |
| 0012–00FF | General-purpose register file (238 bytes) |

**CONFLICT — “256 bytes RAM”**: Marketing and Cloud say 256 bytes internal RAM. Wikipedia says 240-byte file `0010`–`00FF`. Ford H2: **238** general registers + 18 bytes SFR/zero/SP region.  

**Resolution**: Implement entire `00xx` page with correct SFR side effects; do not assume all 256 bytes are ordinary RAM.

### 3.3 Reset and vectors

**FACT**:

| Item | Address |
|------|---------|
| Reset PC | **`0x2000`** |
| Interrupt vectors | **`0x2010`–`0x201E`** (8 × word) |

**FACT** (strategy map H2 special addresses near reset):

- `0x200C`–`0x200D` — SMP base (strategy)
- `0x200E`–`0x200F` — calibration console execution time field
- `0x2010`–`0x201F` — interrupt vectors
- `0x2020+` — calibration pointer structures (word-aligned)

**INFERENCE for ROM images**: Dumps are often stored as files starting at offset 0 = CPU address `0x0000` or as banked images with code at file offset matching `0x2000`. SAD uses `PCORG 0x2000`. Always document the load base of each BIN.

### 3.4 Typical external regions (2nd gen map)

**FACT** (Ford H2 — simplified):

| Region | Role |
|--------|------|
| `0x2000`–~`0xFFFF` | Strategy program ROM (majority of space) |
| Console windows `0xC000`–`0xFFFF` | Engineering/calibration console overlays when attached |
| `0x0100`–`0x0BFF` | External RAM (size mask-option dependent) |
| KAM | Battery-backed RAM for learned values (module-dependent base/size) |

**KAM** (Keep Alive Memory): retained on KAPWR while main VPWR may cycle. Critical for adaptive fuel/idle trims. Emulator must model separate non-volatile RAM region.

Details: [../../04-memory-map/](../../04-memory-map/).

---

## 4. Clocking and timing model

### 4.1 State time

**FACT**:

```
1 machine state = 3 oscillator periods
T_state = 3 / f_XTAL
```

At **15 MHz**: T_state = **200 ns**.  
At **12 MHz**: 250 ns.  
At **18 MHz**: ≈167 ns.

### 4.2 Master I/O timer

**FACT**:

- 16-bit free-running timer at SFR **`0006`–`0007`** (read-only).
- Increments **once every 12 machine states** (= 36 crystal periods / f_xtal).
- Overflow → interrupt (vector `0x2012`, pending bit 1).
- HSI timestamps and HSO match times use this timer.

**FACT**: Full period = 65,536 counts × 12 states.

At 15 MHz: count = 2.4 µs; full wrap ≈ 157.3 ms.

### 4.3 HSO time resolution (Architecture §5-3.8.5 — confirmed)

**FACT** (Architecture Manual): Stack outputs one CAM word per machine state to the comparator/decoder; full scan of **12** words = **12 machine states** = **one master I/O timer count**. HSO time resolution = 12 states (= **2.4 µs @ 15 MHz**, **2.0 µs @ 18 MHz**).

**FACT** (Cloud): Same model phrased as “CAM rotates one position per state time.”

**FACT** (Architecture): Named **Carousel Access Memory (CAM)** / dynamic output stack — not a marketing synonym for content-addressable search alone; match is sequential carousel compare, not parallel CAM lookup.

### 4.4 Watchdog

**FACT**:

- Serviced by **write to `0005`** (same address as A/D result hi on read — side-effect asymmetry). HWREF says any "reference" services it; whether a read does is **CONFLICT C26** ([io-timing.md](../../05-hardware-io/io-timing.md#10-conflicts)).
- Overflow forces CPU reinitialization (PC=`0x2000`). Reset sequence length: **CONFLICT C22** — 14 states after a watchdog reset per the pocket guide C10, 5 states per HWREF 5-4.1 (microcode `FD`); see [io-timing.md §10](../../05-hardware-io/io-timing.md#10-conflicts).
- Must be kicked within tabulated interval (~9.2–9.8 ms min/max at 15 MHz).

**Emulator note**: Strategies assume periodic WD service; hung code paths reset. Useful for detecting infinite loops in emulation.

### 4.5 A/D conversion time

**FACT**: **176 machine states** fixed.

At 15 MHz: 35.2 µs.

---

## 5. M-Bus (external memory interface)

**Primary source:** Ford *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference*, **Appendix A — Memory Bus (MBus™) Operations** (local `research/10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf`, also mirrored under `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`). Applies to **8061 / 8063 / 8065** unless noted. Extracted 2026-08-03.

Compact tables: [tables.md §17](tables.md#17-mbus-modes-and-electrical-timing-architecture-manual-appendix-a).

### 5.1 Concept

**FACT** (Arch. Manual App. A; Wikipedia *Intel 8061*; Cloud): The 8061 uses an **interruptible burst-mode 8-bit** multiplexed address/data bus branded **MBus / M-Bus** (**MB0–MB7**, MB0 = LSB) plus three µP-generated controls:

| Signal | Mnemonic | µP pin dir | Role |
|--------|----------|------------|------|
| Memory bus | MB0–MB7 | I/O | Multiplexed address / instruction / data |
| STROBE | STB (/ST) | Out | **Defacto bus clock.** Falling edge (H→L) defines when MBus data is **valid**. Low-level pulse width **nominally one crystal period**. |
| DATA IN | DI | Out | **Direction.** High = memory → µP; low = µP → memory. Falling edge of DI sometimes used *in lieu of* STB for a read sample. |
| INSTRUCTION TRANSFER | IT | Out | **Type.** High = program (instruction byte or program address byte); low = data (data byte or data address byte). Rising edge of IT sometimes used *in lieu of* STB for a read sample. |

**FACT** (App. A-4): Byte transfer rate = **f_XTAL / 3**.  
- 8061/8063 max **6 MB/s** at 18 MHz.  
- 8065 max **6.67 MB/s** at 20 MHz.  
At classic **15 MHz** EEC-IV: **5 MB/s** nominal peak (one byte per 200 ns state when STB is issued each state).

**FACT**: Each companion memory device maintains:

1. A **16-bit slave program counter (SPC / SRC)** — tracks instruction stream.  
2. A **16-bit data address register (DAR)** — for non-sequential data R/W and memory-mapped I/O.

**INFERENCE**: Companion ROMs are **not** JEDEC 27Cxxx drop-ins — they implement SPC + DAR + mode decode. J3 aftermarket chips either implement this protocol or hold **/EPROMDIS** (memory DIS) and drive MB* as the active program store.

### 5.2 Device operating modes (DI × IT)

**FACT** (Table A-2):

| Mode | DI | IT | What happens |
|------|----|----|--------------|
| **Load DAR** | 0 | 0 | First two STB↓ after DI&IT go low latch **address low then high** into DAR. Both bytes **must** be loaded in this mode. |
| **Write data memory** | 0 | 0 | Same control levels as Load DAR. After DAR load, additional STB↓ write data byte(s) into location addressed by DAR. Word = two STB pulses. DI/IT must **remain low** after DAR load. |
| **Read data memory** | 1 | 0 | After DAR load, device drives data. Byte ready after access time. For **word**: µP samples low byte concurrent with STB↓ (which toggles DAR A0 → high byte appears); high byte sampled on **IT↑** or **DI↓**, *not* a second STB (would re-toggle A0). Only **one word** per DAR load. |
| **Load slave PC (SPC)** | 0 | 1 | Two STB↓ latch program address **low then high** into SPC (same byte order as DAR). |
| **Read program memory** | 1 | 1 | Instruction bytes driven from SPC address. Each STB↓ samples a byte **and increments SPC** (and µP PC). |

**FACT** (App. A-2): Whenever DI changes state, MB0–MB7 are **momentarily floated** to avoid bus contention.

**FACT** (App. A-2): All external ROM/RAM arrays are organized as **16-bit words**. DAR/SPC **MSBs** select the word; **A0** selects low (A0=0) vs high (A0=1) byte. Word stores must be **address-aligned** (low on even). On data write, STB↓ **toggles A0** only — other DAR bits stay; so a **new DAR load is required for every new word address**.

### 5.3 Reset, branch, and sequential fetch

**FACT** (App. A-2, A-6.5 PAT cycle):

1. On **system reset**, µP loads **`0x2000`** into its PC **and** into all external SPCs via **Load SPC** mode (DI=0, IT=1): low byte `0x00`, then high `0x20`, each on STB↓.  
2. Then DI goes 0→1 → **Read program memory**; first opcode appears on MBus.  
3. Sequential instruction fetch: STB↓ samples byte and increments SPC (and µP PC). SPC increments **only** in Read Program Memory mode.  
4. **Branch / call / return / interrupt / reset vectoring** reloads SPC via **Program Address Transfer (PAT)** machine cycle: DI=0, IT=1, low then high address on two STB↓, then DI↑ to fetch new opcode.  
5. After the first opcode of a new stream (post-branch), the µP **waits one machine state without generating STB** so memory devices can prepare for pipelining — an internal **wait state**, not an external READY pin.

**FACT** (App. A-6): MBus timing sequences are composed of up to **six machine cycles** chosen from eleven types: Instruction Fetch/Decode, Data Address Transfer, Data Memory Read/Write, 3rd Operand Fetch, Program Address Transfer, Stack Address Transfer / Write / Read, Interrupt, Vector Address Transfer. A **machine state** is the interval between successive rising edges of internal **Φ1**; state count per instruction is in the Ford instruction tables.

**FACT** (App. A-5): Overall interface is described as **asynchronous** (no free-running external clock on the bus); STB is the de facto clock and is emitted **only when a transfer needs it**. STB falling always follows Φ1 high-to-low. DI/IT low→high transitions never coincide with a STB pulse; high→low may or may not.

### 5.4 Word data and community notes

**FACT** (App. A): For external data **writes**, sequence is Load DAR (lo, hi) then one or two data STB pulses with DI=IT=0. For **reads**, Load DAR then DI=1, IT=0; word high byte sampled on IT↑/DI↓ without second STB.

**Community** (Cloud quoting Mike Wesley): practical description matches — “low address, strobe, low data, strobe, high data, strobe”; high address optional in some mental models because A0 toggles, but **OEM still loads both DAR bytes** per Table A-2.

### 5.5 PAUSE / RESET drive modes (J3 / console relevance)

**FACT** (Table A-3):

| PAUSE | RESET | Mode | µP MBus outputs |
|-------|-------|------|-----------------|
| H | H | **Normal** | CPU owns STB, DI, IT, MB* |
| x | L | **Reset** | Continuous STB stream; DI/IT steady **indeterminate** H or L; MB* **Hi-Z** |
| L | H | **ROM dump** | STB=DI=IT=**H**; MB* **Hi-Z** → devices in Read Program Memory; support gear uses **/MRESET** then **/TSTSTB** to walk SPC from `0x2000` |
| L | L | **Test equipment** | STB, DI, IT, MB* **all Hi-Z** (and **BS0–BS3** on 8063/8065) — external gear fully drives bus |

**FACT**: Memory **/EPROMDIS** (DIS) low tri-states that device’s MBus drivers so an alternate image (calibration console / J3 chip) can respond at the same addresses. DIS does **not** stop DAR/SPC updates on many devices (DUCE text notes this explicitly).

**FACT** (App. A-11): PAUSE is sampled at **start of each opcode fetch**. If low, pause begins after current instruction completes (or after interrupt vectoring if IRQ was pending). In pause, µP executes internal NOPs until PAUSE rises, then finishes a 4-state NOP before resuming. Used for single-step and for relinquishing the bus.

### 5.6 Electrical timing (AC parameters)

**FACT** (App. A-13, Tables A-5…A-8, A-9; C_L = **60 pF**; Vcc = 5 V ±10%; T_A = −40…+100 °C):

Parameter definitions (Table A-9):

| Symbol (typical) | Meaning |
|------------------|---------|
| t_CYC | Time between successive STB **leading** (H→L) edges when STB trains occur. **Nominal = 3 × t_XTAL** (= one machine state). |
| t_SW | STB **low** pulse width. **Nominal = 1/3 t_CYC** (= one crystal period). |
| t_BIS / t_BOS | MBus input/output setup to STB |
| t_BIH / t_BOHS | MBus input hold / output hold from STB |
| t_DAR / t_IAR / t_SAR | Access times from DI / IT / STB address change to valid data on bus |
| t_DZW / t_DZR | DI-related bus turnaround to Hi-Z |
| t_DSS / t_DZZ | DISABLE select / deselect |

**CONFLICT:** several cells below (for example t_DAR "40 min / 45 max (µP)", t_BIS/t_BOS) differ from HWREF Tables A-5..A-8 as read from the page images; the re-read table for 12, 15, 18 and 20 MHz in [io-timing.md §7.3](../../05-hardware-io/io-timing.md#73-mbus-ac-parameters) is preferred.

**FACT** (Table A-6, **15 MHz** — dominant production class; µP column vs typical memory columns):

| Param | µP 8061/3/5 | Typical memory (8361/876x/81C6x class) | Unit | Notes |
|-------|-------------|----------------------------------------|------|-------|
| t_CYC | 200 min | 200 | ns | = 3/15e6 |
| t_SW | 55 min / 80 max | 50 min / 85 max | ns | STB width |
| t_SIT, t_SDI | 55 min | — (t_SW class on mem) | ns | STB→IT / STB→DI |
| t_DIS, t_ITS | 190 min | 185 min | ns | DI/IT → STB (read path) |
| t_DZW | — | 130 max | ns | DI low → mem Hi-Z (write turnaround) |
| t_BIH / t_BOHS | 0 min | 10 min | ns | Hold after STB |
| t_BIS / t_BOS | 40 min / 45 max (µP) | 45 class | ns | Setup to STB |
| t_BOS / t_BIS | 75 max (µP out) | 70 class | ns | |
| t_BOH / t_BIH | 40 min | 30 class | ns | |
| t_DAR | 40 min / 45 max (µP) | 160 max (mem access) | ns | DI-qualified access |
| t_IAR | — | 160 max | ns | IT-qualified instruction access |
| t_SAR | — | 155 max | ns | STB-address access |
| t_BOHI | — | 0 min / 40 max | ns | Hold from IT |
| t_DSS | — | 130 max | ns | DISABLE→select |
| t_DZZ | — | 130 max | ns | DISABLE→deselect |

Tables A-5 (12 MHz), A-7 (18 MHz), A-8 (20 MHz, **8065 only**) scale the same parameters. Full multi-device matrix is in the PDF (pp. A-55…A-58); re-check specific part columns from the scan when sizing a PRU/FPGA pad model.

**INFERENCE for J3 slave design:** At 15 MHz, a slave must present instruction/data within ~**155–185 ns** of the enabling edge (DI/IT/STB as applicable) and hold ≥ ~**10 ns** after STB↓. Turnaround budgets after DI flips are ~**130 ns** class. PRU @ 200 MHz has ~30–40 cycles per state — tight but historically considered feasible (Grey 2018).

### 5.7 Practical transfer notes (community)

Cloud quotes Mike Wesley on word writes (consistent with Table A-2 write path):

> put low address, strobe, low data, strobe, high data, strobe — high address optional because CPU increments.

OEM silicon still always loads **both** DAR bytes.

**BeagleBoard PRU proposal** (Chris Grey, 2018, eectuning admin): target 12–24 MHz crystals; 8-bit MBus at **1/3 clock**; 8 bidirectional data + 4 control inputs; goal was opcode substitution / strategy offload, not only cal replace. Thread does **not** publish a verified SLA timing capture — design intent only.

### 5.8 Emulator implication

For a **software-only ROM emulator** (run BIN on host):

- Model flat 64K (or banked 8065) memory array.
- No need for slave PC hardware **if** instruction stream is supplied from the image.
- Still need correct **state counts** if HSI/HSO co-simulate against wall-clock engine events.
- Optional: inject branch wait-state (+1 state without fetch) for closer bus-visible timing.

For a **hardware M-Bus slave** (J3 / FPGA / PRU / ROM substitute):

- Implement **SPC + DAR** with modes in §5.2.  
- Latch addresses and sample/drive data on **STB falling** (and alternate sample edges on DI/IT where specified).  
- Honor **float on DI change**, word A0 toggle, post-branch one-state idle.  
- Drive **/EPROMDIS** appropriately; optionally support PAUSE/ROM-dump for tools.  
- Meet Table A-6 (or target clock) access/hold numbers at 60 pF class loading.

---

## 6. Special function registers and I/O

Detailed bitfields: [tables.md](tables.md). Emulator-critical side effects:

### 6.1 Ports

| SFR | Function | Side effects |
|-----|----------|--------------|
| `0002` LSO | 8 outputs | Immediate pin level change |
| `0003` I/O | Bidirectional | Write-then-read protocol for inputs |
| HSO via CAM | Timed outputs | Deferred until timer match |
| HSI via FIFO | Timed inputs | Async to instruction stream |

### 6.2 A/D

**FACT**:

1. Write channel number to `0004` to start conversion (**FACT**, HWREF 5-3.10.1: the conversion starts and I/O status bit 3 clears 2 states after the write; a second write aborts and restarts).
2. Wait for I/O Status bit 3 or A/D EOC interrupt.
3. Read result from `0004`/`0005` (10-bit, channel echo).
4. Channels A0–A12 on 68-pin; A7–A12 on 40-pin.
5. Codes `1101`–`1111` ground the ADC input (self-test / offset).

**Emulator**: Provide host-side analog channel array; complete after 176 states; set pending bit 2 if unmasked.

### 6.3 HSI (High-Speed Input)

**FACT** (Ford A4 + Cloud):

- 8 input pins HSI0–HSI7.
- Transition mask `000C` enables per-pin capture.
- Sample register `000B` shows live levels.
- On enabled transition: push **{timer stamp, pin state vector}** into FIFO.
- CPU reads **time word first** (`000E`/`000F`), then **data byte** (`000D`).
- Interrupts: HSI0, HSI1 (per-pin high priority), and Data Available (FIFO→hold).

**Community depth**: **11-entry FIFO** (Cloud/Wikipedia).

**Use in EEC**: PIP (Profile Ignition Pickup) crank edges, vehicle speed, etc.

**Emulator**: Event queue keyed by simulated master timer; respect read order; model overflow flag (I/O Status bit 1).

### 6.4 HSO (High-Speed Output)

**FACT** (Ford Architecture Hardware Reference §5-3.8 — primary; pocket A5; Cloud consistent on depth):

**Structure**

- 10 outputs **HSO0–HSO9** (40-pin: only HSO5–HSO9 bonded).
- **24-bit holding buffer** (SFR `000D` cmd + `000E`/`000F` time) + **12 × 24-bit CAM stack**.
- Time comparator + command decoder; pin updates batch after a full 12-slot scan.

**Programming sequence**

1. Poll I/O Status (`000A`) **bit 0** until 0 (buffer empty and stack not full — post design-level E).
2. Write **16-bit time-tag** to `000E`/`000F` (**first**).
3. Write **8-bit command** to `000D` (**second**) → commits hold → transfer into first free CAM slot.
4. Prefer **DI … time … cmd … EI** (or always time-then-cmd in every ISR path) so interrupt nesting cannot cross-pair time and command.

Writing to a full hold **overwrites** the pending hold entry (silent event loss). Bit 0 stays set if the stack is full after a successful hold→stack transfer.

**Command encoding (bit-level)** — full table: [tables.md §7](tables.md)

| Bits | Name | Meaning |
|------|------|---------|
| 3–0 | Channel | `0`–`9` → HSO0–9; `A`–`E` unassigned (Int #1 path); `F` → HSO Int #2 only |
| 4 | **S** | 1 = pin high, 0 = pin low (pin channels only) |
| 5 | **T** | 1 = raise **HSO Output Interrupt #1** (`0x201A`) |
| 7–6 | — | Not stored |

Example: injector **open** = channel + S=1 at t_open; injector **close** = same channel + S=0 at t_close (two separate CAM entries). Community RE (mpaton / eectuning): 8061 strategies use discrete on/off commands, not a duration field.

**Match / CAM semantics**

- One CAM word inspected per **machine state**; full scan = **12 states** = **one master I/O timer tick**.
- On match: decode command, **free that slot**.
- All 12 slots scanned **before any pin changes** → multi-channel edges scheduled for the same tick update together.
- Pending **pin** level can be **cancelled** by scheduling the opposite S for that channel before match; **pending interrupts cannot be cancelled** once queued (even a later T=0 at the same time does not retract them).
- Program time-tag **one master-timer count earlier** than the desired pin edge; entry must be in hold ≥ **2** ticks before the desired edge (Architecture latency §5-3.8.4).

**Resolution / timer**

- Master I/O timer increments every **12 machine states** (= 36/f_xtal): **2.4 µs @ 15 MHz**, **2.0 µs @ 18 MHz**.
- HSO resolution equals one timer tick (same 12-state period). Cloud’s “CAM rotates one position per state time” matches Architecture.

**Reset / pause**

- Reset: hold + CAM cleared; all HSO pins forced **low**.
- Pause mode: HSO continues unaffected.

**Use in EEC**: Injector bank/SEFI edges, SPOUT (TFI), SAW (EDIS pulse-width coding as timed edges), timed software IRQs via channels `A`–`F`. Strategies have been observed to **exhaust 12 CAM slots** and invent software schedulers (Cloud / Taurus RE note).

**Emulator minimum**

1. 12-slot CAM + 1-deep hold; status bit 0 per Architecture (configurable pre-E “buffer-only” mode).
2. Enforce time-then-cmd; bit 0 set on cmd write; overwrite-if-full policy.
3. Scan 12 slots per timer tick (or one slot per state); free on match; apply pin batch at end of scan.
4. Decode S/T/channel; raise Int #1 / #2 pending bits; no cancel of queued IRQs.
5. Log `(timer, channel, level, irq_flags)` for golden plant tests.

### 6.5 Serial I/O

**FACT**: 8061 on-chip SFR map (A3) has **no** 8096-style SBUF/SP_CON.  
**FACT**: UART/CART live on **companion** ICs (81C62 etc.) mapped into external address space (`0x09xx` / `0x0Fxx` style windows).

**INFERENCE**: Do not implement MCS-96 UART inside 8061 core emulation unless module map shows on-die serial (later 8065 expander modes differ).

Wikipedia’s “custom serial port” likely refers to family members / expander modes, not base 8061 A-page SFRs.

---

## 7. Interrupt system

Full detail: [interrupt-vector.md](interrupt-vector.md).

**Emulator minimum**:

1. 8 pending bits + 8 mask bits + PSW.I.
2. Two-level priority groups (High: bits 7–5; Low: bits 4–0) per Ford table.
3. Vector fetch from `0x2010 + 2*n`.
4. `RETI` clears I/O Status.4 and restores priority state.
5. Service latency 21/23 states.

---

## 8. Instruction set architecture

### 8.1 Addressing modes (six)

**FACT** (Ford C14 / MCS-96):

| Mode | Ford source (SWMAN pp. 3-8, 3-16) | `eec-asm` | Notes |
|------|---------------|------|-------|
| Direct | `^2A` or a label | `R2a` | Register file / SFR only |
| Immediate | `=data` | `#data` | 8 or 16 bit |
| Indirect | `@Ra` | `[Ra]` | Ra even (word pointer) |
| Indirect + | `(Ra)+` | `[Ra++]` | Post-inc 1 or 2 |
| Short indexed | `offset(Ra)` | `[Ra+d]` | 8-bit signed offset |
| Long indexed | `offset(Ra)` | `[Ra+d]` | 16-bit offset; offset from R0 = absolute |

Mode selection uses low bit of the mode/register byte (even/odd) to distinguish indirect vs short-indexed and auto vs long-indexed pairs sharing opcodes.

### 8.2 Instruction classes

See Ford C2–C3 classification and [tables.md §12–13](tables.md).

Categories: arithmetic/logical, shifts, special (DI/EI/flags/SIGND/NORM/banks), branches, data move/stack.

### 8.3 8061-specific opcodes vs 8096

**FACT** (Ford C13 + Cloud cross-table, preferred Ford):

| Opcode | 8061 | 8096 |
|--------|------|------|
| `F1` | **RETI** | (unused / different) |
| `FF` | **NOP** | RST (reset) |
| `E3` | Unassigned | BR indirect |
| `10` | Unassigned on 8061 | (ROMBANK is 8065) |
| `F4`–`F6`, `FD` | Unassigned / 8065 BANK* | various |
| `FE` | **SIGND** / ALT prefix | signed mul/div prefix |

Unsigned mul/div use base `ML*`/`DIV*` opcodes; signed operations require **`FE` prefix** (or `S`/`SIGND` in assembly) adding 1 byte + 4 states.

### 8.4 Prefixes

| Prefix | Effect |
|--------|--------|
| `FE` SIGND | Next mul/div is signed |
| `FE` ALT (8065) | Alternate stack pointer ops |
| `10` ROMBANK (8065) | Select program bank for following op |

### 8.5 Conditional jumps and flags

**FACT**: Full set of flag-relative jumps (`JE`, `JNE`, `JC`, …) and bit tests `JBn`/`JNBn` on any register-file/SFR bit.

**FACT**: Taken conditional jump: **8** states; not taken: **4** states (2-byte instruction).

Compare instructions set Z/N/C/V/VT/composites; following Jcc uses those flags — see Ford C15 relational tables for signed vs unsigned pairings.

### 8.6 Store operand order

**FACT** (Ford note 16): Assembler syntax for `STB`/`STW` lists operands in reverse of machine order; machine code is `[opcode][Ra][Rb]` with store **to** address operand differently than other 2-op forms. Emulator decoders must match machine encoding, not ASM sugar.

### 8.7 Performance quotes

**FACT** (Cloud, 15 MHz):

- 16-bit add ≈ **0.8 µs** (matches ~4 states × 200 ns).
- 16×16 mul or 32/16 div ≈ **5.2 µs** (matches ~25–26 states).
- Typical mix ≈ 1–2 µs/instruction.

---

## 9. Reset and boot behavior

**FACT**:

1. /RESET asserted → clocks synchronized, outputs forced safe (LSO low, HSO low, etc.).
2. On release: PC ← **`0x2000`**, PSW ← **`0x7F00`**, timers restarted, interrupt masks **indeterminate** (software must init).
3. First fetches use M-Bus address broadcast of `0x2000` to slave PCs in ROM.
4. Strategy code at `0x2000` typically: initialize SP, clear registers, mask/setup HSI/HSO/A/D, enable interrupts, enter foreground loop + interrupt-driven engine control.

**Watchdog reset**: similar to external reset with 14-state entry; some SFR restart differences (**VERIFY**).

**Emulator boot**:

```
PC = 0x2000
PSW = 0x7F00
SP = indeterminate or strategy-known init value after first stores
clear pending optional; set masks per reset table
master_timer = 0
load ROM image with correct base
```

---

## 10. Packages, pinout, second sources

See [pinout.md](pinout.md).

**Emulator**: pin-level model only needed for co-sim with plant model (engine) or hardware-in-loop. Functional ISA emulator abstracts pins as:

- `hso[10]`, `hsi[8]`, `lso[8]`, `io[2]`, `adc_in[13]`, `extint`, `reset`.

---

## 11. Companion devices (system context)

The 8061 almost never stands alone in an EEC:

| Device | Role |
|--------|------|
| 8361 / 876x ROM | Strategy + calibration + slave PC |
| 81C61 RAM-I/O | Scratch RAM, off-chip ports, sometimes serial |
| 81C65/66 CART/DUCE | Later PWM / serial / expander |
| TFI / PIP chips | Ignition link (PIP in, SPOUT out) |
| Drivers (injector, fuel pump, ISC) | Power stage |

J3 allows **PROM disable** and bus takeover for calibration consoles and aftermarket memories.

---

## 12. Emulator relevance

### 12.1 Instruction-accurate core (minimum viable)

1. Full opcode decode per Ford C13 map (8061 subset).
2. Six addressing modes + alignment rules.
3. Register file `0012`–`00FF` + hardwired zero + SP.
4. SFR side effects for ports, timer RO, interrupt regs, HSI/HSO holds, A/D, watchdog.
5. PSW flag rules (especially C/ST on shifts, VT sticky overflow trap).
6. `RETI` vs `RET` distinction.
7. Interrupts: mask/pending/priority/vectors.
8. Master timer free-run + overflow IRQ.
9. HSI event queue + HSO match queue (even simplified).
10. Memory: 64K map with ROM + RAM + KAM regions.
11. State-time accounting from Ford tables (for timer/HSI/HSO coherence).

### 12.2 Cycle-accurate / hardware-faithful (later)

1. M-Bus slave PC protocol.
2. Prefetch queue / branch flush costs beyond table aggregates.
3. CAM rotation micro-sequence.
4. A/D SAR internal steps.
5. Wait states / EBC delays.

### 12.3 Undefined / fragile behaviors to sandbox

- Unassigned opcodes (map holes).
- Writing RO SFRs (timer, zero, HSI holds).
- HSO commands with reserved channel codes.
- A/D re-start mid-conversion.
- Misaligned word pointers.
- Stack under/overflow into SFRs.
- Simultaneous HSI multi-edge FIFO packing.

### 12.4 Testing strategy

1. Unit-test each opcode against Ford ST counts and flag results.
2. Run known ROM from reset through init until first idle loop (A9L, GUFB, etc.).
3. Trace interrupt entry/exit against strategy ISRs.
4. Drive synthetic PIP on HSI; expect HSO injector/spark schedules.
5. Compare against SAD disassembly and any existing simulators (deec02a, community).

### 12.5 Non-goals for pure 8061 mode

- 8065 bank prefixes, alt stack, 40 IRQ sources, I/O expander serial — gate behind `P8065` feature flag (as SAD does).

---

## 13. Differences worth memorizing (cheat sheet)

```
Reset          → PC=2000h, PSW=7F00h
Vectors        → 2010h–201Eh (not 2000h like 8096)
SP             → 0010h
Regs           → 0012h–00FFh
Timer tick     → every 12 states (36/f_xtal)
State          → 3/XTAL
A/D            → 176 states, 10-bit, 13ch
HSI            → 8 ch, FIFO 11
HSO            → 10 ch, CAM 12; cmd=ch/S/T
RETI           → F1 (8061)
NOP            → FF (not RST)
Bus            → M-Bus + slave PC
No on-chip ROM
```

---

## 14. Cross-links

- [tables.md](tables.md) — SFR, timing, opcodes  
- [interrupt-vector.md](interrupt-vector.md)  
- [pinout.md](pinout.md)  
- [sources.md](sources.md)  
- [open-questions.md](open-questions.md)  
- Sibling: [../8065/](../8065/), [../8096/](../8096/)  
- ISA folder: [../../03-instruction-set/](../../03-instruction-set/)  
- Emulator: [../../08-emulator-notes/](../../08-emulator-notes/)  

---

## 15. Change log

| Date | Change |
|------|--------|
| 2026-08-03 | Initial deep notes from Ford 1991 pocket guide scans, eectch98, MCS-96 secondary sources |
