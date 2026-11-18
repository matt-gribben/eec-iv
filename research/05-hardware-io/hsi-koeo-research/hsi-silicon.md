# 8061 High-Speed Input (HSI) unit: register map, FIFO, interrupts and emulator spec

**The short version:**
- The 8061 HSI captures **every transition, rising or falling,** on any pin enabled in 0x0C. There is no per-pin edge selection; that feature belongs to the 8065.
- Each capture stores two things in an 11-deep FIFO: the state of **all 8 pins** and a 16-bit master I/O timer tag.
- Software reads the time (0x0E/0x0F, word) and then the data (0x0D, byte). In the emulator, the read of 0x0D should be what releases the next entry.
- The HSI0 and HSI1 interrupts come **straight from the pins**. The 0x0C mask does not gate them.
- **For the KOEO self-test, A9L never puts STI (HSI3) into the FIFO.** It polls STI as bit 3 of the sample register 0x0B, and the emulator currently returns 0 for 0x0B.

**Sources and how they are cited:**
- **SM** = EEC-IV_Software_Manual.pdf. Its Ford page 5-N is PDF page 232+N in chapter 5.
- **HWREF** = EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf. Its Ford page 5-N is PDF page 56+N.
- **EEC-IV_Custom_IC_Architecture.pdf** gives the same text dump as HWREF.
- **Cloud** = ford_eectch98_cloud_1998.pdf.
- **A9L** = emulator/testdata/A9L_lst.txt. "@xxxx" means a listing address.
- Quotes are verbatim and keep the OCR errors.

---

## 1. Register map and what each register does

### 0x0A I/O status (8061)
- **Access.** FACT, SM 5-8 (PDF 240) and HWREF 5-41 (PDF 97): "Bits 6 and 7 are not used and are always read as "one's". Bits 4 … and 5 … can be read and written; however, writing these bits is not recommended. Writing data to bits 0 thru 3 and bits 6 and 7 will not affect status conditions in the register. Following an 8061 reset, bits 3, 6, and 7 are set and all other bits are cleared." It is byte-access only (HWREF Table 5-2, 5-12, PDF 68).
- **Reset value.** FACT: 11001000b = 0xC8 (SM Table 5-7, 5-35, PDF 267).
- **b0, HSO stack or holding buffer full.** Not an HSI bit, so not covered here.
- **b1, HSI FIFO potential overflow.** FACT, SM Table 5-3 (5-9, PDF 241) and HWREF 5-43: "If there are eight or more data items in the stack, this bit is set … If the stack becomes full, subsequent input data to the port is lost. This bit is cleared when the stack contains seven or less data items."
  - HWREF 5-3.7.3 (5-24, PDF 80) says the same thing another way: "three or less empty locations".
  - INFERENCE: the count is of the 11 FIFO slots only and does **not** include the holding buffer. HWREF 5-3.7.5 (5-25, PDF 81) speaks of "the input holding registers and FIFO slots #1 thru #8 contain data".
  - Reading 0x0A has no side effects. No source mentions read-to-clear, unlike the 8096's IOS1.
- **b2, HSI input data available.** FACT, SM Table 5-3: "Whenever the stack loads data into the buffer, this bit is set … Reading the buffer will clear this bit and allow the loading of the next data word, if any … Until new data is loaded, this bit remains cleared and old data remains in the buffer."
- **b3** = A/D idle/done. **b4** = in interrupt service. **b5** = the level of the interrupt being serviced (1 = high). FACT, SM Table 5-3.
- A9L labels the bits the same way: "0 HSO_OVF 1 HSI_OVF 2 HSI_Ready 3 AD_Ready 4 INT_Service" (A9L header, line 82).

### 0x0B HSI sample register (byte read-only; a write is not stored)
- FACT, HWREF 5-3.7.1 (5-23, PDF 79): "The HSI sample register is a temporary data holding register that is continuously updated with the state of all eight input signals whenever a transition occurs on any HSI regardless of whether or not the channel is enabled or disabled in the transition mask register … The internal timing of the HSI port is such that any incoming transitions will not be lost if they occur during the reading of the register."
- Bit n = pin HSIn, 1 = high (SM Fig 5-6, 5-13, PDF 245).
- Latency: "The minimum and maximum latency times for data in the input sample register to reflect HSI signal states after the occurrence of a state-change is 2 and 16 machine states" (HWREF 5-25).
- Reading it has no side effects (INFERENCE: no source mentions any).
- Reset: "Indeterminate — Contents dependent upon HSIs" (SM Table 5-7).

### 0x0C HSI transition mask (byte read/write)
- **It is an enable mask only. There is no edge selection.** FACT, SM 5-11 (5-12, PDF 244): "A transition in either direction on any one of the port's eight software-enabled inputs (HSI0 thru HSI7) allows the port to capture the state of all inputs". Also: "A masked input inhibits the port from capturing input data when a transition occurs on that input."
- Bit n = 1 enables HSIn (HWREF 5-23).
- It reads back the value written (byte read/write, HWREF Table 5-2).
- Reset value is 0: "all high-speed inputs are disabled (masked)" (SM 5-15, PDF 247).
- The corpus file `research/08-emulator-notes/interrupt-and-timer-model.md:56` says "Programmable for rising/falling per pin (via HSI mask 0x0C…)". **That is wrong for the 8061.** It describes the 8065 edge/mode register or Cloud's account (see §6).

### 0x0D HSI data holding register (byte read-only; a write goes to the HSO command register)
- It holds the pin-state byte of the oldest captured event: "it loads the current state of all HSIs along with the transition time from the master I/O timer into the FIFO" (SM 5-13, PDF 245).
- Masked pins are included, with their **real levels**. INFERENCE, from "current state of all HSIs" and from A9L:
  - @255c ANDs the changed bits with HSI_Mask, which only makes sense if masked bits can change in this byte.
  - @3bf2 reads brake (BOO) state from bit 4 of Last_HSI. Last_HSI is loaded from 0x0D, and bit 4 is never in the mask.
  - The 8065 loads 0 for masked channels instead (§6).
- **Reading 0x0D is destructive, and that includes a read-modify-write.** FACT, SM CLRB page (3-49, PDF 91): "Actual hardware operation of CLRB is to first read data from the "B" operand location and then write zeros to that location … Do not use CLRB to clear the HSO Command Holding register … otherwise, data in the HSI data holding register (read at address location '^000D) will be lost."
- Reset value is 0 (SM Table 5-7: "Input Holding Reg. — Cleared").

### 0x0E/0x0F HSI time holding register (word read-only; a write goes to the HSO time register)
- It holds the 16-bit master-timer tag of the event currently in the holding buffer. It is "(WORD READ ONLY)" (SM Fig 5-6) and marked W in HWREF Table 5-2.
- FACT, HWREF 5-3.2 (5-12, PDF 68) and SM 5-4 (PDF 236): "Word reads at "Byte Read-Only" locations return data ^FFFF while byte reads at "Word Read-Only" locations return data ^FF."
  - So a **byte** read of 0x0E or 0x0F returns 0xFF.
  - A **word** read at 0x0C or 0x0D returns 0xFFFF. UNKNOWN whether that word read pops the FIFO.
- Reading it has no side effects. INFERENCE: every source puts the advance on the 0x0D read.

## 2. FIFO

- **Depth.** FACT: an "11x24-bit word FIFO stack" plus a separate "24-bit input holding buffer" (SM 5-13; HWREF 5-22, PDF 78).
  - INFERENCE: up to 12 events can be held (11 slots plus the holding buffer). The SM text "can store up to eleven input events" speaks of the FIFO alone. Whether the true total is 11 or 12 is **UNKNOWN**.
- **Entry contents.** FACT (SM 5-14, PDF 246): "Data stored in the FIFO stack occupies three bytes; one byte for all input states and two bytes for the transition time."
- **What triggers an entry.** Any transition, in either direction, on a pin whose bit is set in 0x0C.
- **Read sequence.** FACT (SM 5-14): "The correct manner of reading the HSI data and transition time from the port is to first read the transition time from the time holding register ('^000E-'^000F) using any word read instruction, and then read the HSI data from the data holding register ('^000D) using any byte read instruction. Upon reading the registers, bit 2 in the I/O status register is cleared and the next oldest FIFO stack time, if any, is transferred into the input holding buffer, at which time, an interrupt is generated and bit 2 is set again … If there is no data in the stack, then old data remains in the registers and bit 2 remains cleared … Data will not transfer from the FIFO stack into the buffer until both registers have been read by software."
- **Which read advances the FIFO: the sources conflict.**
  - SM, above, and HWREF 5-3.7.4 (5-25) both say "until both registers have been read by software".
  - HWREF 5-3.7.4 puts the trigger on 0x0D: "Upon reading the data holding register, bit 2 in the I/O status register is cleared and the next oldest data item in the stack, if any, is transferred".
  - HWREF 5-3.7.5 times the next entry as "2 machine states after the HSI data holding register is read".
  - The CLRB warning also points to the 0x0D read as the destructive one.
  - A9L @20f2–20f9 flushes the FIFO by reading **only** 0x0D (`ldb R0,Rd; nop; sjmp`) until b2 clears, and never reads 0x0E.
  - A9L Read_hsi @2544/@2553 follows the documented order: a word read of 0x0E (`sb3w …,Re`), then `ldb R83,Rd`.
  - **Model decision, INFERENCE:** a byte read of 0x0D clears b2 and triggers the transfer whether or not 0x0E was read first. A 0x0E read has no side effect. Every piece of well-behaved code works under this model. The strict "both registers" reading would leave A9L's flush loop with the FIFO not drained, and the next transfer would never happen. Optionally, log a 0x0D read that was not preceded by a 0x0E read.
- **Overflow.** FACT (SM 5-15, PDF 247): "If the stack becomes full, subsequent FIFO load requests are ignored resulting in the loss of input data until one or more slots in the stack are emptied." The **newest** event is dropped. There is no overflow interrupt on the 8061, only status bit b1.
- **Reading an empty FIFO.** FACT: "old data remains in the registers and bit 2 remains cleared". A read returns the stale values and causes no transfer.
- **Resolution.** FACT (HWREF 5-21, PDF 77): the master I/O timer counts "once every twelve machine states … 36 divided by the 8061's crystal frequency". That is 2.4 µs at 15 MHz, which is the A9L header value.
- **Time-tag offset.** FACT (SM 5-13): "The transition time loaded into the FIFO may be 1 or 2 counts greater than the actual time the input transition occurred".
  - Fig 5-7 (worst case), SM 5-14 and HWREF Fig 5-12: "1. Transition occurs in master I/O timer tick 'n'. 2. … Time is now 'n+1'. Start of transition validation. 3. Transition validated. Input sample register updated. 4. … 'n+2'. 5. End of FIFO stack load. Time loaded into stack with transition is 'n+2'."
  - A9L @2548 compensates: `R84 += 2; # add propogation delay ?`.
  - Stated resolution: "+2.0 to +4.0 microsecond" at 18 MHz (SM 5-14).
- **Latencies.** FACT, HWREF 5-3.7.5 (5-25):
  - "requires a minimum of 2 machine states for data to transfer from one 24-bit word slot to the next … up to 24 machine states for HSI data to propagate through the stack and into the registers."
  - "The minimum and maximum latency time for generation of the "Input Data Available" interrupt and status bit from the occurrence of an HSI transition is 42 to 58 machine states, respectively, if the FIFO stack and input holding registers are empty or 2 machine states after the HSI data holding register is read if the stack contains data."
  - "The minimum time interval for successive HSI port reads is 12 machine states." SM 5-14 gives the same figure.

## 3. Interrupts

- **Bit assignments.** FACT, HWREF Table 5-7 (5-39, PDF 95). This was checked against the rendered page image, because the OCR reads "2010" for HSI1. The mask register 0x08 and pending register 0x09 share the same layout: bit 7 HSI0 → 0x201E, bit 6 HSI1 → 0x201C, bit 5 HSO1 → 0x201A, bit 4 EXT → 0x2018, **bit 3 HSI data available → 0x2016**, bit 2 A/D → 0x2014, bit 1 timer overflow → 0x2012, bit 0 HSO2 → 0x2010. Bits 7–5 are high-level priority. Cloud Table 14 (p.17–18) agrees.
  - **Ford error:** HWREF 5-3.7.7 (5-25) says "Bits 4(Input Data Available),6(HSI1), and 7(HSI0) may be set in the interrupt pending register". Bit 4 there is a typo for bit 3. The table, Cloud, the A9L vectors @2016 and the emulator's `irq::HSI_DATA = 3` all agree on bit 3.
- **HSI0 and HSI1 are driven directly by the pins, regardless of 0x0C.**
  - FACT (SM 5-15): "Any transition on HSI0 or HSI1 will set a corresponding interrupt pending bit in the interrupt controller even if the input is disable (masked) in the HSI port."
  - FACT (SM Table 5-5, 5-27, PDF 259): "it is generated when a transition in either direction occurs on the HSI0 pin … HSI port operations have no effect on the pin's interrupt capabilities."
  - HWREF 5-3.7.6 (5-25): "These inputs are directly fed to the interrupt controller".
- **Which edge sets HSI0/HSI1 pending: the sources conflict, so this is UNKNOWN.**
  - Table 5-5 says "either direction".
  - HWREF 5-3.11.1 (5-39) says "The transition detector in the interrupt controller detects the rising-edge of an interrupt input signal".
  - The mask-register restriction (SM 5-34, PDF 266; HWREF 5-38) names only "any low-to-high signal transition occurring on either the HSI0 pin or the HSI1 pin".
  - INFERENCE: the controller's rising-edge detector probably sees an internal pulse that the HSI front end generates on each pin transition. Model both edges, behind a config flag.
  - A9L does not settle it. @3534–3537 tests pending b7 together with sample b0. The PIP edges themselves are handled from FIFO data (@27e0), which captures both edges either way.
- **HSI data available (bit 3).** FACT: it is raised **on every transfer** from the FIFO into the holding buffer, not just the first one.
  - SM Table 5-5: "generated by the HSI port whenever data transfers from the FIFO stack to the input hold register."
  - SM 5-15: "Since an interrupt is generated each time the buffer is loaded, the interrupt routine needs to read the buffer only once."
- **Masking and pending (general rules).** FACT (SM 5-28, PDF 260): "Masking an interrupt source request does not prevent it from setting an interrupt request bit in the pending register." A pending bit clears when the CPU vectors to the interrupt, or when software clears it. Pending and mask are "Not Cleared" at reset (SM Table 5-7).
- **A9L setup.**
  - @20fe sets INT_Mask to 0xA1 (HSI0, HSO1, HSO2). HSI data available and HSI1 vector to `I_Ignore`.
  - The HSI0 interrupt routine @272b calls Read_hsi only `if (HSI_Ready = 1)`. The periodic HSO1 path @2699/26a1/26b8 also drains the FIFO.
  - Read_hsi loops while b2 is set (@25b3).
  - So the 42–58 state delay between the HSI0 pending bit and b2 matters for how faithful the emulation is, but not for whether the firmware works.

## 4. Edge detection rules

- **Both edges capture**, with no programmable choice of edge on the 8061 (SM 5-12; HWREF 5-22, PDF 78).
- **Minimum pulse.** FACT (HWREF 5-24): "The HSI port does not recognize any input signal shorter than two machine states, and it does not provide any filtering or conditioning for the input signal." Inputs have 200 mV hysteresis.
- **Maximum capture rate.** FACT (HWREF 5-24): "one event every 16 machine states".
- **Simultaneous transitions.** UNKNOWN; Ford says nothing.
  - INFERENCE: validation is tied to the timer tick (Fig 5-7), so enabled transitions in the same tick or validation window probably merge into **one** entry. That entry carries the pin byte as it stands at load time.
  - INFERENCE: a pin that toggles twice inside one window may produce an entry that shows no net change. The A9L code (XOR with the previous state) would then see no change.
- No source says whether unmasking a pin, or writing 0x0C at all, creates an entry. INFERENCE: it does not.

## 5. Sample register versus data register, and restrictions

- **0x0B** is the **live** pin state. It updates 2–16 states after any transition on any pin, enabled or not, and is never queued.
- **0x0D** is a **snapshot** of all 8 pins taken when a FIFO entry was loaded. It is queued and is destructive to read.
- A9L:
  - initialises `Last_HSI = HSI_Sample` @20fb;
  - samples 0x0B every cycle @26ce (Input_image);
  - **reads STI live:** @3bf8–3bfe sets `Stiflg = 1`, then `if (B3_HSI_Sample = 1) Stiflg = 0`.
  - The HSI mask is 0x87, OR 0x20 and 0x40 when those sensors are fitted (@2101–211c, @2592–25ad). **Bit 3 (STI) is never enabled.**
  - INFERENCE: STI is active-low, meaning the self-test connector grounds it.
- **Restrictions that touch the HSI:**
  - **Interrupt mask register (SM 5-34).** "Interrupt service must be disabled when accessing the interrupt mask register. If … not disabled … any low-to-high signal transition occurring on either the HSI0 pin or the HSI1 pin will produce a hardware anomaly during execution of the first return (RET or RETI) instruction". The emulator does not need to reproduce the anomaly, but it could log the case.
  - **CLRB on 0x0D.** It destroys the HSI data (§1). Any RMW (ORB/ANDB/XORB on 0x0D) must count as a read.
  - **ML3W long-indexed addressing (SM 5-34).** A displacement high byte of 0x02–0x0F reaches an SFR, "causing the SFR to perform an unknown operation". Treat it as a normal read or write of that SFR.
  - **Several readers (HWREF 5-25).** "If the registers are read by more than one software routine … each port read must be protected by disable/enable interrupt instructions".
- **Reset (SM Table 5-7; HWREF 5-3.7.7).** The FIFO is emptied. 0x0C, 0x0D and 0x0E/0x0F are cleared. b1 and b2 are cleared. Pending bits 3, 6 and 7 "may be set". **Pause mode does not stop capture**: "any transition occurring on any enabled input will be captured".

## 6. Where other chips differ (do not import their behaviour)

- **8065** (HWREF 6-5.8, PDF 159ff; SM 6-10):
  - It has an edge/mode register at 0x1A/0x1F (the OCR is inconsistent) that selects rising-edge or either-edge per pin.
  - Its FIFO has 15 slots.
  - It has a "50% Full" interrupt that sets pending bit 7.
  - **Masked channels load 0** into the FIFO data byte.
  - It samples in a 32-state window, with sample latency of 6–38 states.
  - SM 6-10 says "Reading the entire buffer … clears this bit".
  - **None of this applies to the 8061.**
- **Cloud, p.8:** "It can be programmed to look at selected inputs for positive and negative transitions and can be programmed to generate an interrupt to the CPU when the first entry is made into the FIFO or when the next entry would cause the FIFO to overflow."
  - This contradicts the Ford 8061 manuals and matches the 8096 scheme (IOC1.7 data-available / FIFO-full). INFERENCE: Cloud mixed in 8096 material. Do not implement it.
- **8096 family.** Note that `8096_user_manual.pdf` is the 8XC196Kx manual, which has an EPA and no HSI unit. The citations here are the 80C196KB User's Guide §8 (PDF p.43–44) and AP-248 "Using the 8096" §2.3.2 (p.11–12).
  - 4 HSI pins.
  - An HSI_MODE register at 0x03 with four modes per pin (every 8th positive edge, positive, negative, every transition).
  - IOC0 enables the pins.
  - A 7-entry FIFO plus a holding register, giving 8 events in total.
  - The status/pin byte HSI_STATUS at 0x06 is read **first**, then HSI_TIME at 0x04. **Reading HSI_TIME pops the FIFO**, the reverse of the 8061, where the data read at 0x0D comes last and releases the entry.
  - The data byte shows **which pins triggered**, not pin levels.
  - Read-to-clear status (IOS1).
  - Interrupts on FIFO-full or FIFO-4.
  - The HSI.0 interrupt is on the rising edge only.
  - 1 state of sampling resolution and 8 states between reads.
  - Do not use any of these on the 8061.

---

## Emulator model spec (8061)

**State**
- `pins: u8` is the external level of each pin, set by the harness. `sample: u8` follows `pins` after a delay of 2–16 states; it is fine to model it as equal to `pins` at the next state.
- `hsi_mask: u8` (0x0C).
- `fifo: VecDeque<(u8 data, u16 time)>` holding at most 11 entries.
- `hold_data: u8`, `hold_time: u16`, `hold_valid: bool` (this is I/O status b2).
- Optionally `time_read_since_load: bool`, used only for diagnostics.
- A pending-capture latch, if you model the timing to the tick: `capture_pending: Option<n_tick>`.

**Pin edge** (harness `set_hsi(pin, level)` at the current state count)
1. If the level did not change, do nothing. Otherwise update `pins`, then update `sample`.
2. If `pin == 0`, set pending b7. If `pin == 1`, set pending b6. Do both edges by default and keep a config flag for rising-only. This ignores both `hsi_mask` and the 0x08 mask.
3. If `hsi_mask & (1 << pin)` is set and no capture is already pending in this tick, schedule a capture at timer tick n+2, where n is the timer value at the edge.
   - Tag = the timer value at load, which is n+2. Ford allows n+1 or n+2; how the timer phase picks between them is UNKNOWN, so n+2 is a reasonable fixed choice.
   - Data = `sample` at load time (all 8 pins, masked ones included).
   - Merge further enabled edges in the same window into that one capture (INFERENCE).
4. At load: if `fifo.len() < 11`, push the entry; otherwise drop it.

**Transfer** (whenever `!hold_valid && !fifo.is_empty()`, evaluated each step)
- Pop the front entry into `hold_*`. Set `hold_valid` (b2). Set pending **b3** on every transfer.
- Latency to model, optional: 42–58 states from the edge when the FIFO was empty, or 2 states after a 0x0D read. Doing it instantly is acceptable for A9L.

**Reads** (only in `read_sfr`; `peek_sfr` must have no side effects)
- **0x0A:** `0xC0 | (b5 b4 from the interrupt state) | (b3 A/D idle) | (hold_valid << 2) | ((fifo.len() >= 8) << 1) | (b0 HSO)`. No side effect.
- **0x0B:** `sample`. No side effect. **This is the one KOEO needs:** it must reflect STI on bit 3. The emulator currently returns 0.
- **0x0C:** `hsi_mask`.
- **0x0D, byte read:** returns `hold_data`. Then, if `hold_valid`, clear it, which triggers a transfer if the FIFO is non-empty. If `!hold_valid`, it returns stale data and nothing happens. This applies to **any** read access, including the dummy read in CLR/CLRB and RMW instructions. **Today `UnOp::Clr` in `cpu.rs` does not read first, so it must be changed to read.**
- **0x0E/0x0F, word read:** `hold_time`, no side effect. Optionally set `time_read_since_load`.
- **Access-width rule** (FACT, HWREF 5-12): a byte read at 0x0E or 0x0F returns 0xFF. A word read at a byte-only location (0x0A–0x0D) returns 0xFFFF. UNKNOWN whether that word read pops.

**Writes**
- **0x0A:** only b4 and b5 are writable. The rest is ignored. Today the code writes bits 0–3 and 6–7.
- **0x0B:** ignored.
- **0x0C:** set `hsi_mask`. Do not touch the FIFO and do not create an entry.
- **0x0D, 0x0E, 0x0F:** these go to HSO (command and time latch) and have no HSI effect.

**Reset**
- Empty the FIFO. Set `hold_data = 0`, `hold_time = 0`, `hold_valid = false`, `hsi_mask = 0`.
- I/O status = 0xC8. Today the emulator resets it to 0.
- Leave pending and mask as they are, since Ford says they are not cleared. Leave `sample` equal to `pins`.
- Pause mode does not stop HSI capture.

**Open UNKNOWNs**
- Whether 0x0D alone advances the FIFO on silicon, or whether 0x0E must also be read (§2 conflict). The spec above chooses 0x0D alone.
- Whether HSI0/HSI1 pending is set on both edges or rising only (§3 conflict).
- Total capacity of 11 or 12 events, and whether b1 counts the holding buffer.
- How n+1 versus n+2 is chosen for the tag.
- Whether simultaneous or same-window edges merge into one entry.
- Whether a word read touching 0x0D pops.
- Byte reads of 0x0E/0x0F: the general rule says 0xFF, but no HSI-specific text confirms it.

**Other emulator problems seen while reading the code**
- `io_status` resets to 0.
- 0x0B returns 0.
- `read_sfr` has no side effects.
- CLR writes without reading first.
- `hso_cam` is limited to 8 entries, but Ford gives 12 for the 8061 (SM 5-16). This is HSO, outside this topic.

Scratch text dumps are in `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-hsi/`, which includes the Cloud, 80C196KB and AP-248 dumps and rendered HWREF pages `hw68-068.png` and `hw95-095.png`.