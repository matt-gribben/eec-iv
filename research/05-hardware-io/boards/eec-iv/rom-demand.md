# What each public EEC-IV strategy requires of the board

**Status:** runs and scans of 2026-11-21 over the 113 EEC-IV images in
[`../../../09-calibrations/roms/public/catalog.tsv`](../../../09-calibrations/roms/public/catalog.tsv).
Labels: FACT (read from a ROM byte, the disassembly or a headless run), INFERENCE, UNKNOWN.
Strategy ids are identity scheme 3 keys, shortened to `v3-` and 8 hex digits, as in
[`ignition-by-strategy.md`](../../../09-calibrations/ignition-by-strategy.md).

This page is the strategy side of the board question. A strategy is fixed code. It decides:
- which crystal it expects;
- which HSO channels carry injectors and spark;
- which companion chip it talks to;
- what it reads from the EPROM's ROM port;
- how big a program store it checksums.

A board meets those needs or it does not. The board side is in [families.md](./families.md).

## Method

| Data | How it was made | File |
|---|---|---|
| 1 ms software tick | `boardscan demand 2 1500 4`: the run starts from reset, sends a 2-PIP/rev square wave at 1500 RPM for 4 s, and measures the median master-timer interval between events on HSO software channel 0xA over the last 2 s | [`data/demand_2pip_1500rpm_4s.tsv`](./data/demand_2pip_1500rpm_4s.tsv) |
| RPM-constant table | `tools/py/clock_scan.py`: finds Ford's K table (three hi words, then three lo words) for a 2.4, 2.0 or 3.0 µs tick | [`data/rpm_table_clock.tsv`](./data/rpm_table_clock.tsv) (offsets are file offsets; address = offset + 0x2000) |
| Injector channels | `tools/py/hso_demand.py` over the edis-research HSO sweeps, at PIPs/rev = cylinders/2 | [`data/hso_channels_by_cyl.tsv`](./data/hso_channels_by_cyl.tsv) |
| Companion windows, ROM port, RAM pages | the DCL window scan | [`../../../06-diagnostics/dcl-research/scan.tsv`](../../../06-diagnostics/dcl-research/scan.tsv), `accesses.tsv` |
| Number of calibrations | ROM byte 0x2021 (HWREF Table 2-4: 0x2020 "Number of Levels", 0x2021 "Number of Calibrations") | images |
| Checksum range | the catalogue's checksum check | `catalog.tsv` `validation` |
| Table | `tools/py/demand_table.py` joins the above. The table below is that output with four corrections, each marked | — |

The emulator runs a fixed 2.4 µs tick. Interval counts are in the strategy's own timer ticks, so
they show which tick the code was built for, whatever the emulator's tick.

## 1. Crystal: the master-timer tick each image is built for

- **Rule.** Tick = 36 / f_xtal (HWREF Table 5-4), so:
  - 2.4 µs at 15 MHz;
  - 2.0 µs at 18 MHz;
  - 3.0 µs at 12 MHz.
- **Two independent features of each image give the same answer.** FACT:
  - **The 1 ms background tick.** Software channel 0xA repeats every 0x1A1-0x1A7 ticks (2.4 µs),
    0x14F-0x151 ticks (3.0 µs) or 0x1F6-0x1F7 ticks (2.0 µs). The code adds the period with
    `ad3w Re,Rx,imm` (A9L: `ad3w Re,R54,1a1`). The immediate is 0x1A1, 0x14D or 0x1F4 in every
    image that has one.
  - **The RPM-constant table.** K for 4/6/8 cylinders is:
    - 50 M / 33.3 M / 25 M at 15 MHz;
    - ×1.2 at 18 MHz;
    - ×0.8 at 12 MHz (hi words `62 02 96 01 31 01`, lo words `00 5a aa e6 00 2d`).

| Built for | Strategies (FACT) |
|---|---|
| **12 MHz** (3.0 µs) | 87DA (7DAC, 7DBC), 90DA (0DBF), VP1, L2L, EFI-SD8A 8SD, DC/DE, LUX0 DA1/DB1. 0DDB carries the 12 MHz K values in a different layout (pair search); its channel-0xA period is 0x104, which is not a 1 ms tick |
| **15 MHz** (2.4 µs) | all others with a K table: GUFB/GUF1/GUFA, GURE, GSALC, GSALI, ANY1, X1L, M0M2, C1A1, LHBL0/1/2, ELK1, BAN1, A1C, SUB2, JOY0, 300M/E290, AHACA/AHACB, CBAZA, CBAZ0 P5X0, CZAW0 T4J1, VET1, GHAJ0 ANTI, 91DA, 93DA |
| **18 MHz** (2.0 µs) | CBAZ0 HUG2, CZAW0 W4D2, CZAJL DZA1 |
| not settled by either feature | T23A (PE family), T23B (LA3 family), LA, LB2, AA. None has a K table or a channel-0xA tick. What would settle it: find their RPM division and its constant in the listing |

- **DC and LUX0 carry both tables.** The 12 MHz K table is at 0x3CAE and the 15 MHz table at
  0x3CBA. FACT. The run uses the 12 MHz timing (channel 0xA every 0x14F ticks).
  - That fits the 1987 DA1 module that Cloud documents, and the 12 MHz crystal on the E7
    schematic. INFERENCE.
- **Same strategy, two crystals.** CBAZ0 (P5X0 at 15 MHz, HUG2 at 18 MHz) and CZAW0 (T4J1 at
  15 MHz, W4D2 at 18 MHz) each exist in both builds. FACT.
  - So one strategy family was built for two board clocks. Running an image on a board with the
    other crystal scales every time by 1.2: RPM, injector pulse widths, the spark angle and the
    1 ms tick. INFERENCE.

## 2. Injector and spark channels

| Pattern | Strategies | Injector HSO channels (FACT, run) | Spark |
|---|---|---|---|
| SEFI, 8 cyl, "GUFB map" | GUFB, GUF1, GUFA, DC, LUX0, VP1 | 0, 1, 2, 3, 4, 6, 7, 8 (A9L: INJ3, INJ4, INJ6, INJ7, INJ5, INJ1, INJ2, INJ8; [engine-sim-a9l.md §5.2](../../engine-sim-a9l.md)) | SPOUT ch5 |
| SEFI, 6 cyl on the GUFB map | GURE (C0S, L0E1) | **0, 1, 2, 4, 6, 7**: the GUFB map without ch3 and ch8 | SPOUT ch5 |
| SEFI, 8 cyl, "0-7 map" | CBAZA, CBAZ0 HUG2, AHACA, AHACB, CZAJL, GSALC E1X, GSALI X2P | 0-7 | ch8 (SPOUT, or SAW on CZAJL) |
| SEFI, 6 cyl, "0-7 map" | CBAZ0 P5X0, CZAW0, GSALC W1M, GSALI M2Y/X1A2/Z1Z2, VET1 | 0-5. On CBAZ0 P5X0 and CZAW0, ch6 and ch7 are commanded low on every tick (1,900 clears in 2 s). On GSAL 6-cylinder images ch6 is set about 50 times per second and never cleared, so ch6 has a different job there | ch8 |
| SEFI, 4 cyl | GHAJ0 ANTI | 0-3, set in the order 0, 2, 3, 1. Correction: the sweep shows none because ANTI injects only with edges on HSI2 ([edis-native/GHAJ0-ANTI.md](../../edis-native/GHAJ0-ANTI.md)) | SAW ch8 |
| Bank fire, 2 channels | ANY1 (6), X1L (6), C1A1/D1L1 (4), M0M2 (4), 8SD (4), AA (6), JOY0 (8), ELK1 (8), 300M/E290 (8), L2L, 87DA/90DA (6) | **6 and 7**. 87DA/90DA also pulse ch2 at twice that rate; INFERENCE: another output | ch5 (SAW on ANY1) |
| One bank channel pulses on the bench | LHBL0, LHBL1, LHBL2, BAN1, A1C, SUB2 | ch6 at 4 PIPs/rev, and ch7 (LHBL1, LHBL2, A1C) at 2 PIPs/rev. **Not traced in this pass:** why only one of the pair pulses with no CID input. The trace to do: the bank-select test in the injector scheduler | ch5 |
| Single simultaneous channel | T23A PE family, T23B LA3 family, LA, LB2 | **ch6**, one pulse per PIP. Correction: the sweep classifier put LA and PE ch6 under "spark" because of its rate. ch9 is not an injector (about 250 ms pulses) | SPOUT ch5 |
| No fuel or spark on the bench | 91DA, 93DA (1DCD, 1DKD, 3DAC, 3DBC), 0DDB | 91DA/93DA: none. 0DDB: ch6 and ch7 at twice per PIP with a 2.9 ms high time, plus ch2 | 91DA/93DA do not respond to PIP on the bench ([ignition-by-strategy.md](../../../09-calibrations/ignition-by-strategy.md)) |

- **Channels, not drivers.** A strategy decides which HSO pins pulse and when. How many driver
  stages hang on each pin is the board's business: two bank drivers can feed 4, 6 or 8 injectors.
- **The SEFI channel maps are not interchangeable.** On a GUFB-map board, ch5 is wired to the
  SPOUT stage and ch8 to an injector. A 0-7-map strategy puts an injector on ch5 and the spark on
  ch8. FACT (both sides from runs; A9L wiring from the A9L listing). INFERENCE: such a strategy on a
  GUFB-map board would send one cylinder's injector pulse to the ignition module, and its spark to
  injector 8.
- **6-cylinder calibrations of 8-cylinder code.** CBAZ0, GSALC and GSALI each run 6 and 8
  cylinders from one strategy (P5X0/HUG2, W1M/E1X, M2Y/X2P). FACT. The cylinder count is
  calibration. The 6-cylinder images still own ch6 and ch7: they hold them low, or use ch6 for
  something else. INFERENCE: the 6-cylinder modules need those two channels' driver positions
  either unpopulated or harmless.

## 3. Companion chip: off-chip port or DUCE

From the DCL window scan, FACT:

| Window | Strategies | Board must carry |
|---|---|---|
| Writes the DUCE/HLOS registers 0x0940-0x096E, never 0x092F | CBAZA, CBAZ0, AHACA, AHACB, CZAW0, CZAJL, VET1, GHAJ0 (and P3M, 8065) | an **81C65** (or 81C66). INFERENCE from HWREF Table 15-1: only those chips decode the DUCE |
| Writes the off-chip port 0x092F | GUFB family, GURE, GSALC, GSALI, ANY1, X1L, M0M2, C1A1, DC, LUX0, VP1, LHBL0/1/2, ELK1, BAN1, A1C, SUB2, JOY0, 300M, L2L, dantob 87DA-93DA, 0DDB | an **81C61 or 81C62** (only they have the OCP, HWREF §14-4.11) |
| Neither, RAM pages 01-02, 08 or 0B only | T23A (PE), T23B (LA3), LA, LB2, AA, 8SD | INFERENCE: a first-generation memory set (two 8361 ROM/RAMs + 6303 KAM, or the 8762 + 81C61 option-B alternate). HWREF Table 2-2 puts that RAM at 0100-01FF/0200-03FF and the KAM in 0800-0BFF |

- **What 0x092F carries.**
  - **A9L:** the high byte of its output image. Bits 0-4 are ShLight, AM1, AM2, Fan and Hi_fan.
    FACT ([`hsi-koeo-research/ports-sto-path.md`](../../hsi-koeo-research/ports-sto-path.md) §4).
    The 81C61's five OCP pins therefore drive output stages on GUFB boards.
  - **LHBL0, LHBL1, LHBL2, BAN1, A1C, SUB2:** a bit-banged serial byte. The loop at 0x2B96-0x2BD8
    (LHBL0 C3P1) shifts 8 bits out of `[Re8+d3]`, toggling R47 bits 4 and 5 (data and clock), and
    writes `R47 >> 2` to 0x092F after each edge. The byte was 0x00 in the bench run, every 16 ms.
    FACT.
    - INFERENCE: the board has a serial-in output driver or shift register on OCP bits 2-3, which
      adds up to 8 outputs. Its part is UNKNOWN; a photo of an LHBL-family board would settle it.
- **A strategy of one group on a board of the other.**
  - A DUCE strategy on an 81C61 board writes to plain RAM at 0x0940 (the 81C61 with mask option A puts RAM
    at 0x0100-0x08FF and its ports at 0x091F-0x092F; nothing at 0x0940; HWREF Table 2-1). Its PWM outputs (ISC, EGR
    and the like) never reach a pin. INFERENCE.
  - An OCP strategy on an 81C65 board writes to an address the 81C65 does not decode, and never
    feeds the HLOS count. The 81C65 drops into HLOS mode within at most 196.6 ms (at 18 MHz), and
    HLOS then drives the idle valve and injectors with its default pulses (HWREF §17-3.7, Table
    17-1). INFERENCE from FACT.

## 4. The ROM port (0x0930) and calibration-select straps

- **Every image with a 09xx window reads 0x0930.** FACT (scan.tsv). How the value is used differs:
  - **A9L family.** It reads 0x0930 in the HSO1 interrupt (`26bd ldb R51,[R0+930]`) as an input
    byte: bit 0 is Ecadi, bit 2 is the fuel-pump monitor. FACT (ports-sto-path.md). So on GUFB
    boards the EPROM's RP pins are wired to input circuits, not to straps.
  - **DC and LUX0.** At 0x2122 and again at 0x8700:
    - read 0x0930 (at 0x8700 it is first inverted with `xorb R16,1a`);
    - fold bits 1, 3 and 4 into a 3-bit index (`an3b R18,R16,2; an2b R16,18; shrb R18,1; shrb R16,2; orb R16,R18`);
    - compare it with `[0x2021] − 1` and use 0 if it is out of range;
    - multiply by `[0x2020]` (levels);
    - index the calibration-pointer table at 0x2022;
    - at 0x8726, write the index to 0xC000, the calibration console's "Hardport Address"
      (HWREF Table 2-4).

    FACT (disassembly).
- **This is Ford's hardware calibration select.** The board's RP straps choose which calibration
  in the image runs. The E7 schematic's "CALIB SELECT MODULE" jumpers on RP0-RP4 are the board end
  of it. INFERENCE (code + drawing).
- **Number of calibrations, byte 0x2021.** 1 in every image with the 0x2020 = 8 header, except
  **VP1 = 8**. FACT. VP1 holds eight calibrations, and the strap pattern on its board picks one.
  The run, with the port reading 0, used calibration 0.
- **Consequence.** A multi-calibration image on a board whose RP pins are wired as inputs (the
  GUFB style) selects its calibration from those inputs' levels. INFERENCE.

## 5. Program-store size the image checks

The checksum range is the program-store extent the strategy sums at start-up. FACT (catalogue
check):

| Range | Size | Strategies |
|---|---|---|
| 2000-5FFE | 16 KB | 8SD (EFI-SD8A) |
| 2000-9FFE | 32 KB (one 8763) | GUFB/GUF1, GURE, DC, VP1, 300M, L2L, dantob 87DA/90DA/93DA, 0DDB |
| 2000-BFFE | 40 KB | X1L, A1C |
| 2000-DFFE | 48 KB | ANY1, C1A1, GSALC, GSALI, LHBL0/1/2, BAN1, SUB2, JOY0, GHAJ0, VET1 |
| 2000-FFFC/FFFE | 56 KB | CBAZA, CBAZ0, CZAW0, CZAJL, AHACB |
| not found | — | PE, LA3, LA, LB2, AA, M0M2, LUX0, ELK1, 91DA, AHACA, some GUF\* (see catalogue) |

INFERENCE: anything above 0x9FFF needs an 87C66-class 56 KB store (or two 16 KB parts) on the
board. A J3 emulator (EPROMDIS) bypasses the board's store, so this limit applies only to the
on-board chip.

## 6. Program-space writes

The emulator counts writes into 0x2000-0xFFFF and drops them. FACT (`demand` run, column 6):
- 89 of 113 images write there;
- every last write is to 0xC000 or 0xE003.

In HWREF Table 2-4 those addresses are the calibration console's hardport (C000) and the
engineering console's utility memory (E000-EFFF). INFERENCE: these are development-console hooks,
not EEPROM or flash programming. No 8061 image showed a write pattern that would reprogram an
87F66.

## 7. Tools

[`tools/`](./tools/) holds:
- the `boardscan` crate, with binaries `demand` and `pcwatch`;
- the Python scripts in [`tools/py/`](./tools/py/).

To rebuild, from `research/05-hardware-io/boards/eec-iv/tools`:

```
CARGO_TARGET_DIR=<scratch>/target cargo build --release
<scratch>/target/release/demand 2 1500 4 > ../data/demand_2pip_1500rpm_4s.tsv      # about 12 s on 16 cores
<scratch>/target/release/pcwatch LHBL0/C3P1 4 1500 3 2ba0 54                      # §3 serial byte vs injector events
python3 -I py/clock_scan.py <repo> > ../data/rpm_table_clock.tsv
python3 -I py/hso_demand.py <repo> > ../data/hso_channels_by_cyl.tsv
python3 -I py/demand_table.py <repo>
```

Disassembly listings came from `../../../06-diagnostics/dcl-research/tools` (`listing`).
