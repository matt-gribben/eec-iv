# 2003 Ford F-150 | ODAL1

The owner identified a **2003 Ford F-150** as the source of the ODAL1 BIN
on 2026-12-31. The application is a 5.4 L 2WD automatic. The EEC-V 8065
image carries `ODAL1FA` at `9:FF06` and `3L3ALC` at `9:FF14`.

## Controller identification

The owner confirmed hardware **MPC-204**. The
[3L3A-12A650-LC catalog entry](https://www.obdtester.com/ford-ecu-update/f_series_(crew_cab)/5.4l_2v/2003/3L3A-12A650-LC)
matches the ROM shorthand, lists the same hardware and gives catch code
**LGA2**. The catch code is a catalog match pending a donor-label check.

## Which image to use

The [reset checks](../8065-image-checks.md#reset-observations),
[SAD evidence](../sad-4.14/ODAL1FA/ODAL1FA-evidence.md) and
[charge profile](charge.toml) refer to R6, the 216 KiB stock export with
calibration ID `968d52029ac206e0`. The [plant tests](../ODAL1FA-observations.md)
use the controller's selected cylinder charge, not an assumed donor engine output.

## What the truck identification resolves

The year and model match the [C175 wiring comparison](../sad-4.14/ODAL1FA/hardware-interface.md).
The comparison manual covers a SuperCrew VIN L two-valve application. The
simulation uses a 5.4 L SOHC three-valve V8. Keep those descriptions separate:
the donor identification does not confirm the cab, VIN, head design, gearbox
model or exact wiring. Check the build details and PCM label before treating
the [cavity map](../sad-4.14/ODAL1FA/pin-map.csv) as vehicle-specific.

[Calibration index](../README.md#bin-donor-vehicles)
