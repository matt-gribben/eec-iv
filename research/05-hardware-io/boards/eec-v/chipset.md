# EEC-V board chipset: what is known about the parts on the board

**Status:** compiled 2026-11-21. Labels FACT / INFERENCE / UNKNOWN / CONFLICT with source ids from [sources.md](./sources.md).

**No datasheet for a Ford custom part is public**, except the Hardware Reference chapters already in the corpus. FACT [HPT]: "the markings on all the IC's are fords own criptic designators". FACT [STM]: the coil drivers carry "a Proprietary part number that I can't get a data-sheet for". Commodity part numbers are therefore rare in what follows.

## 1. Processor

The [photo inventory](./photo-identification.md) records markings by catch code. The Motorola `SC370673FN` is visible on both BLX3 and VVE4, but its function is not established by the marking alone. [GSF5](./photo-identification.md#gsf5) is a separate probable MPC555-family PowerPC example.

| Item | Finding | Label and source |
|---|---|---|
| Part | 8065: 68-lead plastic flatpack only, not pin-compatible with the 8061; HCMOS; KAVDD keeps the on-chip RAM alive | FACT [HW65] §2.2, §9 |
| Makers | "8065 appears as Intel and Motorola-marked dies in EEC-V modules" | FACT (repair forums) [HW65] §1.3. A second instance: FACT [DIAG], 2000 Cougar 2.5 V6, "the 8065 Motorola chip" |
| Clock | Manual maximum 20 MHz; community EEC-V figure 24 MHz | CONFLICT [HW65] §2.3. FACT: [BLX3](./images/blx3/blx3-board.jpg) has a can marked `12.000`; [VVE4](./images/vve4/vve4-logic-detail.jpg) has one marked `18.0`. The target circuit and CPU multiplier remain UNKNOWN. |
| Two 8065s in one box | "In 1994 … Ford used two Intel 8065 16-bit chips inside the controller" | Claim with no source [CHIPS]. UNKNOWN; no board photo shows two 68-lead flatpacks |
| PowerPC boxes sold as "EEC-V" | A 2003 Focus "EEC-V" captioned "Motorola MCP509 processor" [HPT]. MPC509 is a PowerPC microcontroller and Ford's PCM ran on one (search summary [MPC]). FoCOM calls every unit it reaches "EEC-V" [FOC] | FACT for the caption; INFERENCE that "MCP509" is the MPC509, so that Focus board is PowerPC, not 8065. INFERENCE: the label "EEC-V" does not by itself mean an 8065 board |

## 2. Program store, RAM and the bus

The [photographed Intel/FoMoCo packages](./photo-identification.md#what-the-packages-establish) include `N70005FWCHCA`, `N70005FWC002` and `N71965FTCHCA`. Keep the suffixes distinct. No capacity or bank count is assigned from those legends. The [GSF5 IDT marking](./photo-identification.md#gsf5) points to separate 64K × 16 SRAM.

| Part | Role | Label and source |
|---|---|---|
| 87C66 | 56K × 8 EPROM with a bank-select input | FACT [HW65] §7 |
| 87F66 | 56K × 8 EEPROM (electrically erasable program store) with bank select; its ERS pin goes to J3-14 "ERASE" | FACT [HW65] §7, [J3E] §2 |
| Flash on later boards | "most of the EEC-V (OBD-II supporting) EECs can be flashed" | FACT (forum) [EECT-J3]. A search summary names an AB28F400 (4 Mbit) flash on one batch of 512 KB units; not re-read, so INFERENCE |
| Bank selects | BS0 and BS3 on J3-26 and J3-24, "Ford only use the BS0 and BS3 bank select lines" | FACT [J3E] |
| 81C61 / 81C62 / 81C65 / 81C66 | 2 KiB RAM with, in order: I/O; I/O + CART; CART + DUCE; EBC + DUCE | FACT [HW65] §7 |
| Windows | CART or EBC at 0x0900-0x093F or 0x0F00-0x0F3F; DUCE at 0x0940-0x097F or 0x0F40-0x0F7F (mask option) | FACT HWREF Table 2-1, via [EVP] §3.5 |
| DUCE | 8 PWM outputs, serial outputs for variable-force solenoids, overvoltage cut-out, and the HLOS count register (a second watchdog that drops the outputs to HLOS mode, with HLOS idle and injector pulses timed from PIP) | FACT HWREF ch.17 via [EVP] §3.5 X2, X3 |
| EBC | SCP (J1850 PWM) network controller; chapter 18 is missing from the corpus manual | FACT [EVP] §3.5 X4 |
| I/O expander | The 8065's serial expander port drives external LSO/LSI chips; every banked public image polls it at boot | FACT [EVP] §3.4. The chip is UNKNOWN |

## 3. Later companion parts not in the Hardware Reference

**FACT [RUS-CHIP]:** a 2014 forum post quotes a Ford 8061/8065 pocket reference. It names:
- **SCP chip:** "handles external J1850 communications and flashing".
- **AICE:** "the analog conditioner chip … misfire detection, pip conditioning, EDIS diagnostic monitor and CID conditioning along with general purpose AD inputs … The AICE converts the MAF, HEGO1 and HEGO2 values on every PIP signal and places those values in special registers … 14 channels".
- **DARC:** "6 configurable parallel bidirectional digital I/Os … 12 configurable multiplexed parallel bidirectional digital I/Os … 8 programmable pulse-width modulated outputs (with configurable HLOS states) … 6 Delta-Time capture Inputs". It also "provides a Serial Peripheral Interface (SPI) port for communication of commanded output states and output fault data between the DARC and EEC-V module power output driver devices".
- **Driver devices:** "UNIVERSAL POWER OUTPUT DRIVER (UPOD)", "SIX SERIAL/PARALLEL OUTPUT DRIVER (SSPOD)", "SWITCHING CONSTANT CURRENT DRIVER (SCCD)", "INTELLIGENT MOSFET PRE-DRIVER (IMP)", "Injector and ignition drivers".

**FACT [HWREF]:** a text search of the Hardware Reference finds none of AICE, DARC, UPOD, SSPOD or SCCD.

**FACT [SCAN]:** the 8065 window scan splits the public images in two:
- **1994-95 CCAQA** (Mustang 3.8 and Thunderbird/Cougar 4.6, hardware ML1-1xx): uses the 81C6x windows at 0x09xx, 0x12xx and 0x0Fxx, and no access at 0x0C00-0x0C9F.
- **All 37 later images:**
  - CDAN4, CDAN6 and CQAB1 (hardware ML2-xxx);
  - RZASA (MPC-1xx);
  - the Australian NGIC9 (hardware id 1R23xx/2R23xx).

  They access 0x0C00-0x0C5D and 0x0C80-0x0C96, a window that is not on the Hardware Reference map ([EVP] §10 Q3). All of them except NGIC9 also use the DUCE window at 0x0F40.

The scan's dynamic accesses come from the V1 core, which takes no interrupts, so they cover background code only.

**INFERENCE (medium):** the 0x0C00/0x0C80 device is one of the later parts the pocket reference lists.

**Speculation (low):** AICE would fit 0x0C80-0x0C9F. 14 channels × 2 bytes = 28 bytes, and [EVP] records about 12,700 *reads* there on CBR2, which looks like a results-register block that the CPU only reads. Nothing ties the name to the address.

So there are at least two board chipset generations: ML1 (1994-95) and ML2 onward. Settling the device needs one of:
- a photo of a 1996-on board with the companion chips legible;
- the missing HWREF chapters;
- a trace of what the strategy does with the 0x0C80 values (V2 census).

## 4. Power drivers

The [71016SB identification](./photo-identification.md#what-the-packages-establish) on LUA3 and RXR1 is a lead for the ignition circuit. Neither that lead nor the number of edge-mounted packages establishes a wiring or driver-channel map.

| Item | Finding | Label and source |
|---|---|---|
| Coil drivers, 2002 Escape 3.0 (104-pin, coil on plug) | "the six driver chips … are in a modified TO-220 case and there are 8 pads on this EEC-V where they can be soldered to - and only 6 are present"; "all the (mosfet) driver chips had the same part number"; the board is bonded to the case with "thermal bridging silicone"; the bank's three coil wires "all go in along one edge of the PCM" | FACT for the observation, one person, boards "similar (but not identical)" to the patient's [STM]. "mosfet" is the author's guess. Whether that PCM is an 8065 board is UNKNOWN |
| Output control on late boards | The DARC talks SPI to the "power output driver devices", which return "output fault data" | FACT (forum quote of a Ford document) [RUS-CHIP]. INFERENCE: late EEC-V outputs are smart drivers with fault reporting, not bare transistors switched from HSO/LSO pins |
| Injector drivers | A vendor sells an "IRF7626" as a "Ford ECU" injector driver | FACT that the listing exists [ECF]; module family UNKNOWN |
| Injector drivers on EEC-V boards in general | No count, part or position found for any EEC-V board | UNKNOWN. Settled by a photo of one board per family with the parts legible, and continuity from pins 75, 101, 74, 100, 73, 99, 72 and 98 to the parts |
| Idle air, EGR, fuel pump relay, purge | Pin positions are FACT ([connector-104.md](./connector-104.md)); the driver type is UNKNOWN. DUCE PWM outputs are the obvious candidates for the PWM loads | INFERENCE for DUCE use |

## 5. KAM, EEPROM and immobiliser storage

- **KAM supply.** FACT: KAPWR is on pin 55 in every 104-pin chart read ([connector-104.md](./connector-104.md)). FACT [FSL], for BOB: "With the ignition off, voltage is present at pin 55 … to protect the data stored in memory".
- **KAM on the 8065.** FACT [EVP] §3.5 X6: the whole on-chip register file 0x24-0x3FF is keep-alive. External KAM is per module.
- **Separate configuration EEPROM.** UNKNOWN on any EEC-V board; nothing found mentions a serial EEPROM.
- **Immobiliser data.** FACT [PF-I]: on the 2000 Focus Zetec, "The immobilisor is inside the ECU". The keys must then be stored somewhere non-volatile on that board. INFERENCE: flash or a serial EEPROM. UNKNOWN which; a board photo settles it.
- **External PATS.** FACT [CAT]/[EVT]: the 1996 and 1998 BOB modules worked with a separate PATS module.
