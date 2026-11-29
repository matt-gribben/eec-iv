# RUTH's ignition hardware: what the documents say (2026-11-25)

Question: RUTH's code drives an EDIS-style SAW on HSO 8 and reads PIP on HSI 0 and IDM on HSI 7.
Is the receiver a separate EDIS-6 module or a stage inside the module?

## Sources

| Key | Source |
|---|---|
| WM97-IGN | Ford workshop manual, Mondeo 1997 (08.1996-09.2000), 303-07B Engine Ignition 2.5L, Description and Operation: https://workshop-manuals.com/ford/mondeo_1997_08.1996-09.2000/mechanical_repairs/3_powertrain/303_engine/303-07b_engine_ignition_2.5l/description_and_operation/engine_ignition/ |
| WM97-COIL | Same manual, 303-07B, Ignition Coil Pack, Removal and Installation |
| WM97-EEC | Same manual, 303-14 Electronic Engine Controls, Description and Operation |
| FB | fordbook.ru, Mondeo 1 and 2 (1993-2000), Ignition system, General information (a Haynes-derived text): https://www.fordbook.ru/en/mondeo/1/engine/ignition/general-information |

## What they say (quotes)

- **WM97-IGN** (the 2.5L section lists two components, item 1 "Powertrain Control Module (PCM)"
  and item 2 "Ignition coil"): "The ignition system comprises a Powertrain Control Module and
  ignition coils. The Powertrain Control Module provides ignition management by triggering pairs
  of connected coils at the required time. Each trigger pulse fires a coil to a spark plug in a
  cylinder which is on ignition and to one that is on exhaust."
- **WM97-COIL:** the coil pack has a "trigger multiplug" and a "filter multiplug", and a ground
  wire. No ignition module is named anywhere in 303-07B.
- **WM97-EEC:** "All variants utilise a 104 pin PCM (EEC V)". The crankshaft sensor "scans 36-1
  cast protrusions on the flywheel ... this gap is located at 90° before top dead centre ... The
  crankshaft position sensor sends an alternating voltage signal to the powertrain control module
  where it is converted and becomes the digital, profile ignition pick-up (PIP) signal." The
  camshaft sensor (inductive) feeds the PCM, "required only during starting".
- **FB:** "On models with automatic transmission, the ignition unit is a separate unit. On models
  with manual transmission, its functions are performed by the engine management system ECU."

## Reading

- **FACT (WM97):** on the 1997-2000 Mondeo 2.5, the 36-1 crank sensor and the cam sensor wire to
  the PCM, the PCM itself turns the crank signal into PIP, and the PCM triggers the wasted-spark
  coil pairs. There is no separate ignition module in the 2.5L ignition section.
- **INFERENCE:** the EDIS-6 function (36-1 decode, PIP, SAW decode, dwell, IDM) is a stage inside
  the PCM, and the 8065 talks to it over the EDIS signals: PIP in on HSI 0, SAW out on HSO 8, IDM
  back on HSI 7. This matches the emulator run, where the stage must count the last SAW pulse
  between reads (`[plant.ignition] saw_counter = "restart"`), unlike the EDIS patent's summing
  accumulator. RUTH is a manual (ledger: INFERENCE, moderate), which FB puts on the ECU-integrated
  side. It corrects ATAFF-v5r §2.3's "an external EDIS-6 module".
- **CONFLICT, to check:** WM97-EEC puts the gap at 90° BTDC. The paragraph is shared by every
  variant in 303-14 (Zetec-E, Duratec-VE, diesel), so it may be the four-cylinder figure; the
  plant's EDIS-6 uses 60° (`gap_btdc`). The PCM decodes the wheel, so RUTH's code never sees it.
- **Found 2026-11-29:** the coil and crank pins, from Ford's 1998 Contour 2.5 V6 ignition diagram
  (coils 26, 52, 78; CKP 21/22; [connector-c421.md](./connector-c421.md)). It shows the coil pack
  driven by the PCM directly, which agrees with an ignition stage inside the module.
- **Not found:** a Mondeo 2.5 PCM pinout of its own, and board
  photos. A 3.0 Duratec EEC-V teardown (steemit, "thegearheadjohn") reports six TO-220 high-current
  ignition driver chips on the board of a coil-on-plug PCM, which shows Ford placed coil drivers
  inside EEC-V PCMs; it is a different PCM.
