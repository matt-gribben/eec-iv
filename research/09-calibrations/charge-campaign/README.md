# Cylinder-fill dynamometer: a bounded accessory load

These are controlled **simulations**, not dyno measurements. The stock strategy selects the air mass. An external engine definition supplies geometry and firing order, and the cell supplies hypothetical mixture, spark, temperatures, pressures and residuals. A shaft accessory takes work out of that same rotating system. Neither the engine model nor the accessory writes a fill, speed estimate, flag or calibration into the controller.

## Reproduce a paired experiment

Build the bench from `emulator/` with `cargo build --release --locked -p eec-bench`. Run the following from this directory with Python 3.11 or later. Each command uses a new session without ledgers and checks the image against the existing experiment and charge profile.

```sh
python3 run-dyno.py CRAJ0 "$AOL3_ROM" --watts 0
python3 run-dyno.py CRAJ0 "$AOL3_ROM"
python3 run-dyno.py ODAL1FA "$ODAL1FA_ROM" --watts 0
python3 run-dyno.py ODAL1FA "$ODAL1FA_ROM"
python3 run-dyno.py BWAK3N2 "$BWAK3N2_ROM" --watts 0
python3 run-dyno.py BWAK3N2 "$BWAK3N2_ROM"
```

For each image also try `--watts 2400 --cap 12` to exercise the torque cap, `--curve` for a speed-dependent brake or `--fixed` for independent timing inputs. Fixed timing does not hold the projected shaft speed. Feedback transfers the two seed waveforms to shaft timing at the first eligible rotating estimate, not at reset. Neither mode is a physical start procedure.

| Definition | Selected publication, bank:PC to RAM | Generator seed | Converter step | Constant brake | Stop after |
|---|---|---|---|---|---|
| [CRAJ0, 4.6 L 4V V8](../CRAJ0/charge.toml) | 0:4031 to 01A0 | 1200 rpm | External 1 after write 8 | 200 N m | 64 writes |
| [ODAL1FA, 5.4 L 3V V8](../ODAL1FA/charge.toml) | 0:50E1 to 10BA | 1200 rpm | External 1 after write 8 | 200 N m | 64 writes |
| [BWAK3N2, 3.0 L Duratec 24V V6](../BWAK3N2/charge.toml) | 0:4FE7 to 0156 | 1600 rpm | On-chip 8 after write 10 | 150 N m | 46 writes |

**FACT, experiment inputs:** The V8 external-converter step is 24576 to 32768 counts. The V6 on-chip step is 512 to 256 counts. It exercises the crank preparation path, not another MAF channel. The V6 profile admits only the positively identified source. A rejected publication is not replaced with a guessed estimate.

**INFERENCE:** The [mass scale](../8065-charge-scale.md), clocks and mechanical assumptions retain their existing uncertainty. The Sable uses the owner-identified Duratec 30; the ODAL1FA three-valve model is a simulation choice. Neither model establishes an injector, ignition or cylinder-to-connector assignment for the [candidate harnesses](../sad-4.14/README.md).

## What the model checks

The optional accessory is a positive shaft-power demand limited by a maximum resisting torque. The two are separate from the dynamometer command. At each sector start, torque is the smaller of the cap and power divided by angular speed in radians per second. Work is the held torque times angle, not requested watts times elapsed time. The default inertia is 1 kg m². The optional brake curve is linear from zero to the chosen brake at the seed rpm, then level.

The sector history records the publication and its producing instruction independently from the latest live sample. The replay checks the publication time, raw value, source, source time, writer, firing order, accumulated air and energy balance. One publication can feed more than one sector. A later publication cannot relabel an earlier sector. The output separates completed sector accessory work from total accessory work, which can include partial rotation.

## D1: same stopping event, different demand

**FACT, model output:** With feedback, the no-accessory control and 1.2 kW, 20 N m cap runs reached the same number of selected writes and completed sectors in each pair. Speeds are projections at the final monitored publication. They are not speed commands or observed road rpm.

| Image | Completed sectors | Control rpm | Loaded rpm | Total accessory work | Capped sectors at 2.4 kW, 12 N m |
|---|---:|---:|---:|---:|---:|
| CRAJ0 | 62 | 1652.51 | 1602.60 | 859.84 J | 62 of 62 |
| ODAL1FA | 59 | 2082.82 | 2049.32 | 664.95 J | 49 of 59 |
| BWAK3N2 | 41 | 2206.49 | 2184.19 | 522.29 J | 22 of 41 |

At 2.4 kW and 12 N m the transition is about 1910 rpm. The last column is a third run, not the 1.2 kW column. For a counterexample to an uninterrupted run use CRAJ0 with `--load 350` and the default feedback and accessory. Check the returned `end` and `status` rather than assuming every requested write occurred. A watch window can end without another publication, and a stale modeled shaft is not proof of a real stall. See each strategy's PIP return note in the [SAD index](../sad-4.14/README.md).

## D2: why a loaded projection can finish faster

**FACT, fixed timing experiment:** In the ODAL1FA pair the two sessions produced the same 64 firmware publications, including timestamps, sources, speed and raw mass. Both projections completed 65 sectors. The 1.2 kW case ended at 3442.21 rpm versus 3436.22 rpm without the accessory. This is not evidence that an accessory adds power.

The observer found seven sectors that selected a different publication but only **one** that selected a different mass. Sector 15 started 147 model states before publication 16 in the control, and 121 states after it with the load. The control therefore used the normal estimate at publication 15; the loaded case used the alternate estimate at 16. The latter projection integrated about 0.474 g more air. Total differences, including partial travel, reconcile: 648.14 J more brake work less 49.65 J more dynamometer work and 372.42 J of accessory demand leaves 226.07 J more kinetic energy.

**Controls:** CRAJ0 changed the selected publication twice but never the selected mass in the 57 common sectors. BWAK3N2 changed the publication four times without changing mass in the 49 common sectors, but the control completed one more sector. Do not equate equal publication counts with equal angular travel, or equal raw values with a common calculation time.

```sh
python3 compare-demand.py ODAL1FA "$ODAL1FA_ROM" --rpm 3000 --target 24576
python3 compare-demand.py CRAJ0 "$AOL3_ROM" --rpm 3000 --target 24576
python3 compare-demand.py BWAK3N2 "$BWAK3N2_ROM" --rpm 1600 --target 512
```

These use independent timing inputs and unchanged converter targets. The comparison rejects different publication sequences or an incomplete endpoint. It compares sector selection by publication time first and actual mass second. In feedback mode the shaft can change the timing seen by the firmware, so this fixed-input argument does not transfer.

**Endpoint accounting:** A no-store window can still complete mechanical travel. For the D1 CRAJ0 350 N m example, 40 accepted writes precede expiry, with 38 completed sectors at the final read, not 37. The earlier total at the last watchpoint is insufficient. The replay checks an empty or rejected observation before deciding whether to expect a fill, but drains the shaft history before it returns. The endpoint speed of a stale shaft is frozen, not an observation of the engine continuing to turn.

## D3: separating pumping loss from charge and wall temperature

**FACT, model checks:** Each set uses a fixed timing generator, the ordinary converter step and the same 1.2 kW accessory. The control and seven independent changes must have identical firmware publications and instruction totals. Only the external cycle conditions change. These are not simulated ECU temperature inputs or claims about the temperature sensors.

| Test engine | First sector, exhaust +5 kPa | Endpoint rpm change, exhaust +5 kPa | Fresh gas −15 / +15 K, rpm change | Wall −25 / +25 K, rpm change |
|---|---:|---:|---:|---:|
| CRAJ0 4.6 L | −2.877 J | −14.65 | +13.03 / −14.06 | −3.28 / +3.28 |
| ODAL1FA 5.4 L | −3.382 J | −15.00 | +12.25 / −12.84 | −3.04 / +2.84 |
| BWAK3N2 3.0 L | −2.473 J | −5.92 | +11.77 / −11.85 | −1.89 / +1.89 |

For a first sector at identical air and speed, the change in brake work must be the change in intake minus exhaust pressure times **one cylinder's swept volume**. The check uses bore and stroke from the external definition, not the rounded engine name. Dropping manifold pressure 5 kPa gave the same history as raising exhaust pressure 5 kPa. Raising both 5 kPa instead reproduced the complete control history and endpoint. This tests the pressure-difference term in [the cycle model](../../../emulator/src/cycle.rs), not a prediction of how a real intake changes air mass.

The initial fresh gas was 320 K and the wall 425 K. Temperature changes affect the cycle result, not the firmware's charge conversion. Do not multiply the first work difference by the final cylinder count: subsequent speed and charge selection can diverge. In the default ODAL1FA exhaust test, two overlapping sectors used a different mass despite identical publications. These differences are sensitivities under assumed boundaries, not corrections to the engine definitions.

```sh
python3 compare-cell.py CRAJ0 "$AOL3_ROM"
python3 compare-cell.py ODAL1FA "$ODAL1FA_ROM"
python3 compare-cell.py BWAK3N2 "$BWAK3N2_ROM"
```

For a second control append `--curve --rpm 2400 --inertia 1.5`. All three first-sector and equal-pressure checks held with the speed-dependent load as well. The table gives only the default straight-load experiments.
