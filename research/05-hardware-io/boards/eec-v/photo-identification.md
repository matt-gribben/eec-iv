# Identifying seven Ford PCM boards from photographs

The [33 photographs](./images/README.md) identify seven assemblies. Six catch codes match a published strategy family and engineering number. **GSF5 has no verified strategy match.** The strongest revision-level leads are BLX3 (`CMAI6L3`) and JQP4 (`BWAK3N2`). Neither a connector label nor a catalog entry proves what a particular module runs today.

## Label and strategy cross-reference

**FACT** in the first three columns means a reading from the linked photo. The last two columns report [TwEECer's catch-code lookup](https://www.tweecer.com/ccode/) unless noted; enter the four characters in **Catch Code** and compare the strategy, part number and hardware columns. The lookup omits the common `12A650` base number. **INFERENCE:** the matched strategy is a candidate for the original application. **UNKNOWN:** installed software on all seven units. A module-specific calibration identification record or a provenance-linked readback would settle it.

| Catch code | Printed hardware | Ford engineering number | Catalog strategy | Application in the lookup |
|---|---|---|---|---|
| [BLX3](./images/blx3/blx3-case.jpg) | MLC-221 | F7LF-12A650-DD | `CMAI6` | 1997 Mark VIII, 4.6 L 4V |
| [VVE4](./images/vve4/vve4-case.jpg) | ML2-339 | F7AF-12A650-BE | `CDAP3` | 1997 Crown Victoria / Grand Marquis, 4.6 L 2V |
| [KRS0](./images/krs0/krs0-logic.jpg) | MLC-431H | 2U7A-12A650-BKA | `FEAI0` | Continental, 4.6 L 4V; MY99, MY00 and MY02 rows. Hardware suffix differs. |
| [GSF5](./images/gsf5/gsf5-board.jpg) | D186 / MD1-F1501 | 5F1A-12A650-GF | **UNKNOWN** | No lookup row. [Other catalogs](#gsf5) list 2005 Taurus / Sable, 3.0 L. |
| [LUA3](./images/lua3/lua3-board.jpg) | MP2-172 | 1F1F-12A650-DD | `BWAK3` | MY00 Taurus / Sable, 3.0 L FFV |
| [RXR1](./images/rxr1/rxr1-overview.jpg) | MP2-2B3 | 3F1A-12A650-RB | `FHAF8` | 2003 Taurus / Sable, 3.0 L 4V |
| [JQP4](./images/jqp4/jqp4-label.jpg) | MP2-191 | 1F1F-12A650-GE | `BWAK3` | MY00 Taurus / Sable, 3.0 L 4V |

The [2006 Ford Webflash list](https://www.scribd.com/doc/134812721/EEC-V-Calibration-List-2006-pdf) provides a second check on part numbers and hardware, not strategy names. Its printed pages 331, 332 and 334 pair JQP4, LUA3 and RXR1 with the three photographed MP2 codes. Where these differ from the [Ford TSP extraction](../../../09-calibrations/ford-tsp-calibrations.md), the notes keep both readings. The TSP catch-code column is inferred from the calibration ID, not transcribed from a physical label.

## Markings by module

Package strings below identify what can be read, not a pinout or a function. A slash separates lines on one package. Ellipses omit uncertain characters. Component locations refer to the full-board views with the harness connector at the top. The closer views sometimes face the other way.

### BLX3

- **FACT:** The [board](./images/blx3/blx3-board.jpg) and [logic detail](./images/blx3/blx3-logic-detail.jpg) show a Motorola `SC370673FN` / `N700013BFSCHFA` / `MEA701U01` at upper right and an Intel/FoMoCo `N70005FWCHCA` / `IBA491U01` near the card edge. A metal can below the Motorola part reads `12.000`.
- **FACT:** Smaller packages read `71012SE001` / `MCA61U01`, `710015FSE` / `MBA68M02` and `70068FB` / `885S03`. Compare the [reverse](./images/blx3/blx3-reverse.jpg) with VVE4 before assuming identical routing.
- **CONFLICT:** The [EECtuning template list](https://eectuning.org/forums/viewtopic.php?t=18369) pairs BLX3 with `CMAI6L3.HEX` under 1996. [OBDTester](https://www.obdtester.com/ford-ecu-update/mark_viii/4.6l_4v/1997/F7LF-12A650-DD) matches the tag, hardware and engineering number under 1997, as does TwEECer. Keep the template as a candidate, not a verified installed revision.

### VVE4

- **FACT:** The [case](./images/vve4/vve4-case.jpg) has two initial Vs, not a W. The handwritten Crown Victoria and `CDAP3` notes agree with the catalog. The [board](./images/vve4/vve4-board.jpg) carries the same Motorola `SC370673FN` / `N700013BFSCHFA` / `MEA701U01` as BLX3.
- **FACT:** In the [detail view](./images/vve4/vve4-logic-detail.jpg), the Intel/FoMoCo package near the card edge reads `N71965FTCHCA` / `IAB536U01`, not BLX3's `N70005FWCHCA`. The elongated metal can reads `18.0`. The [reverse](./images/vve4/vve4-reverse.jpg) provides the matching solder-side view.
- **UNKNOWN:** The can marking does not establish the CPU clock, and the case's bank-count annotation is not independent confirmation of memory organization.

### KRS0

- **FACT:** The [case](./images/krs0/krs0-case.jpg) and [logic side](./images/krs0/krs0-logic.jpg) show KRS followed by zero. The [other side](./images/krs0/krs0-power.jpg) has a handwritten 2002 Continental annotation. The catalog spelling is `FEAI0` (letter I, then zero).
- **FACT:** The [Intel close-up](./images/krs0/krs0-intel-detail.jpg) shows `N70005FWC002` / `SL5TR` and `MBA68M02` / `710015FSE`. The [second close-up](./images/krs0/krs0-companion-detail.jpg) shows `SC370753FN` / `…700018BFSCHFA` / `MBA492U02`; glare obscures part of the legend. The [power-side detail](./images/krs0/krs0-power-detail.jpg) shows `710014FSE` / `MDB67M02`, `71004SL` / `MAB17T03` and `70068FB` / `885S03`.
- **CONFLICT:** The sticker reads `MLC-431H`; the matching TwEECer entries and Webflash pp. 2-3 list `MLC-431` or `MLC-431A`. The H suffix is retained rather than silently equated to A. The part and catch code match, but hardware interchangeability is unverified.

### GSF5

- **FACT:** The [connector](./images/gsf5/gsf5-board.jpg) reads `D186`, `MD1-F1501` and `6FXA426A13-AC`. Unlike the other six stickers it does not say EEC-V. Webflash pp. 336 and 347 list GSF5 with `5F1A-GF` and `MD1-F1501`.
- **INFERENCE:** The central package in the [processor close-up](./images/gsf5/gsf5-processor-detail.jpg) appears to read `MPC555LF…ZP40`. The faint text and leadless appearance are consistent with an [MPC555](https://www.nxp.com/products/MPC555); [NXP's MPC555LFMZP40 entry](https://www.nxp.com/part/MPC555LFMZP40) describes a PowerPC MCU in a ball-grid package. The complete order code is not established. Treat this as a probable PowerPC crossover, not an identified 8065. A sharp, evenly lit macro of the first line would resolve the missing characters.
- **Part-number check:** [NXP erratum AR_1070](https://www.nxp.com/docs/en/errata/MPC555MCE.pdf) documents the extended markings `MPC555LF8MZP40` and `MPC555LF8CZP40`. This explains why the faint line may be longer than a catalog number; it does not establish a temperature grade for this specimen.
- **INFERENCE:** The lower-right IDT part in the [board overview](./images/gsf5/gsf5-board.jpg) reads `71V016` / `SA15PH…`. The [IDT 71V016SA datasheet](https://www.renesas.com/en/document/dst/71v016sa-datasheet) identifies 64K × 16 static RAM (128 KiB). Its position in the processor address space is **UNKNOWN**.
- **FACT:** A smaller package left of center reads `SC370741DW` / `ORION`. A [repair supplier](https://www.u-obd.com/product-category/ecu-chips/ignition-chip/page/5/) lists that part under ignition drivers. This is a low-confidence functional lead, not a confirmed connection to any coil.
- **CONFLICT:** [OBDTester](https://obdtester.com/ford-ecu-update/sable/3.0l_2v/2005/5F1A-12A650-GF) lists a 2005 Sable 3.0 L 2V; [Garrett Tuning](https://www.garretttuning.com/products/5f1a-12a650-gf-2005-taurus-3-0l-4v-gsf5) lists a 2005 Taurus 3.0 L 4V. Neither supplies a strategy identifier. Do not infer one from the hardware code, GSF5 tag or an update part number.

### LUA3

- **FACT:** The [connector angle](./images/lua3/lua3-connector-angle.jpg) shows the handwritten `BWAK3`; the [board](./images/lua3/lua3-board.jpg) shows printed `6BXF172A10-AC`. The tag and hardware match the FFV catalog entry.
- **FACT:** Visible devices include Intel/FoMoCo `N70005FWCHCA` near the card edge, Motorola `71016SB` / `MAA45U01` near the harness end, and `71003SR001` / `MDA51U01` toward the lower right. Compare the [left edge](./images/lua3/lua3-left-edge.jpg), [logic](./images/lua3/lua3-logic-detail.jpg) and [card edge](./images/lua3/lua3-edge-connector.jpg). Coating and reflections obscure the large package legends.
- **CONFLICT:** [TSP row 64](../../../09-calibrations/ford-tsp-calibrations.tsv#L64) has the same engineering number and FFV application, but 2001 and `MP2-121`. The photo and Webflash p. 332 support `MP2-172`. **UNKNOWN:** exact revision. The [template list](https://eectuning.org/forums/viewtopic.php?t=18369) names LUA2, not LUA3; neither that entry nor JQP4's suffix identifies LUA3's software.

### RXR1

- **FACT:** The [closer label view](./images/rxr1/rxr1-overview.jpg) reads `MP2-2B3`, with a B also present in `6CXC2B3A76-AB`. The [full board](./images/rxr1/rxr1-board.jpg) and close view show Intel/FoMoCo `N70005FWCHCA` / `IBA491U01`, `71016SB` and Motorola `MDA51U01` / `71003SR001`. The [edge view](./images/rxr1/rxr1-edge-detail.jpg) records the package population, not which load each drives.
- **CONFLICT:** [TSP row 794](../../../09-calibrations/ford-tsp-calibrations.tsv#L794) associates RXR1 with `MP2-283` and `3F1A-12A650-KA`. The photograph, Webflash p. 334 and TwEECer agree on `MP2-2B3` and the `-RB` suffix. The reason for the difference is **UNKNOWN**.

### JQP4

- **FACT:** The [dedicated label view](./images/jqp4/jqp4-label.jpg) shows `6BXM191A22-AE`. The [logic detail](./images/jqp4/jqp4-logic-detail.jpg) shows Intel/FoMoCo `N70005FWCHCA` / `IBA491U01`, Motorola `MDA51U01` / `71003SR001`, and `70068FB` / `885S03`. Compare the [edge packages](./images/jqp4/jqp4-edge-packages.jpg) with RXR1.
- **INFERENCE:** [EECtuning](https://eectuning.org/forums/viewtopic.php?t=18369) gives `JQP4 2000 BWAK3N2.HEX`, consistent with the catalog's `BWAK3` family. This makes the [BWAK3N2 research](../../../09-calibrations/BWAK3N2-observations.md) relevant for comparison. It does not tie any stock or modified image in that work to this physical module.
- **CONFLICT:** [TSP row 58](../../../09-calibrations/ford-tsp-calibrations.tsv#L58) matches the engineering number and 3.0 L 24-valve application but lists 2001 and `MPC-111`. The [board](./images/jqp4/jqp4-board.jpg) and Webflash p. 331 support `MP2-191`.

## What the packages establish

- **Shared parts, different strategies:** BLX3, LUA3, RXR1 and JQP4 share the `N70005FWCHCA` marking. An [EECtuning discussion of that exact device](https://eectuning.org/forums/viewtopic.php?t=23493) suggests custom program storage. This is an **INFERENCE**, not a verified capacity, bank count or alias for an 87F66. In particular, it is not a CPU identification.
- **Other flash candidate:** The [XDT2 board discussion](https://eectuning.org/forums/viewtopic.php?t=23504) identifies `N71965FTCHCA` as likely flash. VVE4 carries that marking. Transferring the function to this board is an **INFERENCE**, not a datasheet identification.
- **Ignition lead:** The [LUA3](./images/lua3/lua3-board.jpg) and [RXR1](./images/rxr1/rxr1-overview.jpg) `71016SB` / `MAA45U01` packages match a [repair supplier's coil-driver buffer listing](https://www.ecufixtool.com/products/maa45u01-71016sb-auto-ic-for-ford-ignition-coil-drivers-buffer-chip) and a [repair component table](https://www.scribd.com/document/407713171/Tabela-de-componentes-smd). **INFERENCE:** an ignition-control or buffer IC, not necessarily the final power switch. A circuit diagram or verified routing is needed to assign channels.
- **Processor versus companion:** BLX3 and VVE4 share the same Motorola marking, but their other large ICs and Intel markings differ. A [discussion of another board, XDT2](https://eectuning.org/forums/viewtopic.php?t=23504), describes competing interpretations of the smaller and larger packages. Size or a Motorola logo alone cannot distinguish a CPU, integrated controller or analog companion here.
- **Timing and outputs:** `12.000` and `18.0` are observed markings on different boards. The oscillator circuit and any clock multiplier remain **UNKNOWN**. No pictured package is assigned to AICE, DARC, DUCE, a memory window or a specific output channel without a documented part cross-reference or traced connection. See the [chipset notes](./chipset.md) for the separate architectural evidence.
