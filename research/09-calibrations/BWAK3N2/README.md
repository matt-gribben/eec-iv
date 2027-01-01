# 2003 Mercury Sable | BWAK3

The owner identified a **2003 Mercury Sable** as the source of the BWAK3
application BIN on 2026-12-31. The stock EEC-V 8065 image identifies itself
as `BWAK3N2` at `9:FF06`. The donor year comes from the owner, not that field.

## Controller identification

The stock ROM reads `1F1FGE` at `9:FF14`. The
[1F1F-12A650-GE catalog entry](https://obdtester.com/ford-ecu-update/taurus/3.0l_4v/2000/1F1F-12A650-GE)
pairs catch code **JQP4** with hardware **MP2-191**. This is a cross-reference,
not a donor-label reading. The catalog lists an earlier Taurus; the
[other listings](../sad-4.14/BWAK3N2/hardware-interface.md) disagree on year
and hardware. The owner identifies the donor as a 2003 Sable with the
**3.0 L Duratec DOHC 24-valve V6**.

## Which image to use

Use the 216 KiB stock export (R2, calibration ID `0233d5ba1598f3d4`) for
the [charge profile](charge.toml) and [SAD notes](../sad-4.14/BWAK3N2/research.md).
The two race exports and the 256 KiB full export are separate calibrations.
All four reached the same [reset write](../worked-bin-validation.md#eec-v-six-reset-replays);
only R2 ran the [V6 plant](../BWAK3N2-observations.md).

## Wiring and simulation

- **Wiring:** The [C175 cross-check](../sad-4.14/BWAK3N2/hardware-interface.md)
  compares 2000 and 2001 Taurus drawings. The 2001 coil pairing matches the
  diagnostic grouping, but neither drawing proves a 2003 Sable terminal assignment.
- **Board:** The [JQP4 catalog and photograph](../../05-hardware-io/boards/eec-v/photo-identification.md#jqp4)
  are comparison evidence. The BIN's donor does not establish which vehicle
  supplied the photographed module or whether the calibration was factory-installed.
- **Engine:** The [Duratec 30 definition](../../../emulator/definitions/engines/ford-duratec-3.0-24v-v6.toml)
  supplies mechanical geometry. The stock strategy still supplies cylinder
  charge at `0:4FE7`. See the [updated dyno results](../charge-campaign/README.md).

[Calibration index](../README.md#bin-donor-vehicles)
