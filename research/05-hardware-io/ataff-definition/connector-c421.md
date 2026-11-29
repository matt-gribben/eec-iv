# RUTH's connector: the 104-pin C421 pin map

**Status:** written 2026-11-29. It answers the UNKNOWN in [README](./README.md) section 3 ("RUTH's pin
map is not traced") and in [ignition-hardware.md](./ignition-hardware.md) ("Not found: a Mondeo
2.5 PCM pinout"). Labels are FACT, INFERENCE and UNKNOWN, as the research rule of `AGENTS.md`
asks.

## 1. Sources and what they settle

1. **No published Mondeo 2.5 V6 pin chart was found.** A web search on 2026-11-29 covered the
   Mondeo 1997 workshop manual (all 108 diagnosis pages), PassionFord, LocostBuilders, Scribd,
   contour.org (its PDF attachments need a login) and web.archive.org (offline). What failed is
   listed in section 5.
2. **[CT98] Ford's own diagrams for the 1998 Contour 2.5 V6** (US, the Mondeo Mk2's twin, the
   same Duratec 25 and EEC-V). The PCM is A147 and its connector is C421 (12A522), the names the
   Mondeo manual uses. Copies are in
   [`../boards/eec-v/c421-contour-1998/`](../boards/eec-v/c421-contour-1998/README.md), each read
   by eye. They are **FACT for the 1998 Contour**.
3. **[WM97] The Mondeo 1997 (08.1996-09.2000) workshop manual names some C421 pins for petrol
   cars, and each one agrees with [CT98]:**
   - pin 15 is SCP− (circuit 5-PC28, to DLC pin 10) and pin 16 is SCP+ (4-PC28, to DLC pin 2).
     Source: 418-00 module communications network, pinpoint test G.
   - pin 41 takes the A/C dual pressure switch (14S-PC72). Source: 412-00 climate control.
   - pin 69 drives the A/C wide-open-throttle relay (91S-FA11). Source: 412-00 climate control.

   These are **FACT for the Mondeo**. The base URL is
   <https://workshop-manuals.com/ford/mondeo_1997_08.1996-09.2000/mechanical_repairs/>; the pages
   are under `4_electrical/418_…/communications_network/` and `4_electrical/412_…/climate_control_system/`.
4. **Which C421 variant RUTH's car has.**
   - FACT [WM97] 419-01B, anti-theft passive: petrol cars built before 05/98 have "SCP PATS",
     a separate module on the SCP bus; "Intergrated PATS" in the PCM came after 05/98.
   - FACT: RUTH's VIN field reads as built December 1996 (ledger `[application.all] years`).
   - FACT: its PATS is a query to a separate module (ledger `[features] pats`;
     [r3-ebc-pats.md](./r3-ebc-pats.md)).
   - So RUTH's car is the SCP PATS variant: no PATS lines on the PCM. That matches the [CT98]
     diagram `ec-mil-dlc-scp-pats-module.png`, where SCP goes on to a PATS module. It does not
     match the variant with PATS on pins 17, 34 and 82 (`ec-mil-dlc-pats-in-pcm-variant.png`).
   - This also matches "Layout A", the older circuit codes. The later Cougar charts (from 24 May
     1999) move the fans, PATS and starter pins.
5. **[CT98] FACT, the face itself:** pin 1 at top left, 26 top right, 79 bottom left and 104 bottom
   right; four rows of 26, each split 13 and 13 by the centre bolt (`c421-connector-view.jpg`).
   Whether the drawing shows the harness plug's mating face or its wire side is not said
   (UNKNOWN). This replaces the 104-pin face file's "four rows of 26 is not shown by any source".

**What the label on each RUTH pin means.** A pin is INFERENCE for RUTH unless [WM97] names it. The
chart is the US twin's, so the inference is that the European Mondeo of the same build
generation uses the same C421 map. Two things support that:
- every pin [WM97] names (15, 16, 41, 69) agrees with [CT98];
- [CT98]'s injectors are on 70, 96, 20, 95, 93, 94, which are not the US 104-pin injector pins
  (75, 101, 74, 100, 73, 99, [connector-104.md](../boards/eec-v/connector-104.md) section 2). That
  set is the Scorpio BOB's European PATS map [FSL].

A Mondeo EVTM page or continuity on a Mondeo loom would make the remaining pins FACT.

## 2. RUTH's signals on C421

Each signal's resource is the ledger's, traced in the notes it cites. This table adds only the
pin.

| Signal | Resource | Pin | [CT98] (circuit) | Why this signal is this pin |
|---|---|---|---|---|
| inj1-inj6 | hso:0-5 | 70, 96, 20, 95, 93, 94 | Ford's test pins for cylinders 1-6 (91S-PC45 … 91S-PC50) | Channel = cylinder − 1 (FACT, ATAFF-v5r §2.3) |
| cid | hsi:6 | 85 | CMP + (8-PC71) | The input that re-phases the cylinder count, the cam signal (ledger INFERENCE) |
| tp | ad:3 | 89 | Throttle position (8-PC64) | |
| ect | ad:8 | 38 | ECT (8-PC31) | |
| act | ad:9 | 39 | ACT (8-PC11) | |
| maf | ext:1 | 88 | MAF signal (8-PC8) | |
| ego1, ego2 | ext:2, ext:3 | 60, 87 | HO2S #11 (8-PC54), HO2S #21 (8-PC58) | ego1 is bank 1, cylinders 1-3 (`[plant] injector_banks`). Ford's HO2S-11 is bank 1 upstream |
| heater1, heater2 | dev 4.0, 4.1 | 73, 99 | HO2S-11 and HO2S-21 heater grounds (test pins) | The two heaters on at idle (R9F = 0x03, r2-io-monitors.md §3.1) go with the two fitted upstream sensors |
| isc | dev 0x0C82.7 | 83 | Idle speed control valve (91S-PC40) | |
| egr | dev 0x0C82.6 | 47 | EVR solenoid (91S-PB35) | |
| mil | dev 0.3 | 2 | "Check engine" lamp (91S-PC85) | |
| fan_low | dev 0.2 | 45 | Engine cooling fan relay K45 (91S-PA7) | |
| fan_high | dev 3.3 | 19 | High-speed fan relay K46 (91S-PA17) | |
| imrc | dev 1.3 | 42 | IMRC module control (91S-PB37) | |
| imrc_mon | ad:13 | 8 | The IMRC module's position switch (91S-PB38) | The monitor windows 1:2376-237A (r2-io-monitors.md §2) read a switched level |
| ac_cut | dev 3.2 | 69 | A/C WOT relay K32 (91S-CA11) | Pin FACT [WM97]; that dev 3.2 drives it is INFERENCE (P1460, set while the clutch is not commanded) |
| evap_vent | dev 3.4 | 67 | EVAP canister vent valve (91S-PB39) | Whether the European car has the valve is UNKNOWN |
| acp | ad:5 | 86 | Dual pressure switch, high-pressure contact (91S-PA17A) | RUTH's ad:5 switch path sets "pressure high" at a low reading (0:AC54-AC68), which is the switch closing to ground |
| psp | ad:6 | 31 | Power-steering pressure switch (8-CE6) | |
| dpfe | ad:7 | 65 | Exhaust pressure transducer, the EGR feedback (8-PC82) | |
| purge_mon | ad:15 | 56 | Canister purge solenoid valve (91S-PC14) | The monitor reads the valve's driven line. The drive is DCO2 (r2-io-monitors.md summary 4), which is not a ledger signal yet |
| fp | reg:0x0C4C | 54 | Fuel pump relay K4 (91S-PC35) | |
| fpm | port_in:0x0F30.0 | 40 | Fuel pump relay output (14S-PC74) | |
| knock | ext:6 | 57 | Knock sensor 1 (8-PC53) | |
| vss | cap:0x0C18 | 58 | VSS (8-PC89) | |
| cpp (new) | ad:2 | 64 | Clutch pedal position switch (8-BB6) | ad:2 is "the clutch input on a manual" (FACT path, r2-io-monitors.md §2), not read on RUTH because P0704 is off |

**On no pin (INFERENCE):**
- pip, saw and idm are the 8065's lines to the ignition stage inside the module
  ([ignition-hardware.md](./ignition-hardware.md)). The harness side of that stage is CKP (21, 22)
  and the coils (26, 52, 78).
- vpwr is the module's reading of its own supply; the feeds are the fixed VPWR pins 71 and 97.

## 3. Harness pins with no traced signal (`[connector]`)

| Pin | [CT98] function (circuit) | RUTH side |
|---|---|---|
| 13 | DLC pin 13 (8-PB9) | Ford's flash programming line is INFERENCE |
| 15, 16 | SCP − (5-PC28), SCP + (4-PC28) | FACT [WM97]. RUTH's SCP controller is `[machine.scp]` |
| 21, 22 | CKP + (8-PC19), CKP − (9-PC19) | Into the module's ignition stage |
| 25 | Ground (91-PC99 to G19) | Not in the face's fixed grounds, which only take what every chart agrees on |
| 26, 52, 78 | Coil, plugs 1 and 5 (9-PC78); 3 and 4 (9-PC79); 2 and 6 (9-PC80) | Driven by the ignition stage |
| 36 | MAF return (9-PC8) | |
| 41 | A/C request from the dual pressure switch (14S-PC72A) | FACT [WM97]. RUTH's A/C demand is expander LSSI B bit 4 (r2-io-monitors.md §2); no pin kind reads it yet |
| 48 | Tachometer (8-GB10) | Output resource not traced |
| 76 | CMP − (9-PC71) | |
| 90 | VREF (7-PC28) | |
| 91 | Signal return (9-PC28) | |
| 92 | Stop lamp switch (29S-PC73) | RUTH's brake input is expander LSSI B bit 3 (r2-io-monitors.md §2); no pin kind reads it yet |
| 12 | Fuel gauge sensor (8-GA6) | RUTH reads a fuel level on ext:15 against ext:17 (FACT path); whether the European car wires it is UNKNOWN |
| 62 | Fuel tank pressure transducer (8-PB33) | RUTH's ad:1 (FACT path); the EVAP monitor is off (1:6816 bit 2); likely not fitted |
| 35, 61 | HO2S #12 (8-PC81) and #22 (8-PC43), downstream | RUTH's ext:4 and ext:5 are switched off (1:273A = 00), and the Mondeo manual lists two sensors; likely not fitted |
| 100, 101 | HO2S #12 and #22 heater grounds | As above |
| 1, 27, 29, 37, 44, 79, 81, 84, 102 | Circuits shown in the connector view only (91S-PF24, 91S-PF23, 14S-PF21, 8-PF26, 91S-PB29, 8-PF28, 91S-PF17, 8-PF27, 91S-PF25) | UNKNOWN. INFERENCE (weak): the PF circuits are the automatic's, by their Layout B counterparts (37 transmission oil temperature, 81 pressure control, 84 turbine speed, 102 shift solenoid 3) |
| 74, 75, 80 | The connector view repeats injector or pump circuits on the US positions (91S-PC47, 91S-PC45; 91S-PC35 and 91S-PF20) with no diagram | UNKNOWN |

The pins with no circuit in the connector view are 3-7, 9-11, 14, 17, 18, 23, 28, 30, 32-34, 43,
46, 49, 50, 53, 59, 63, 66, 68, 72, 82, 98 and 104. They stay unmapped on the face.

## 4. Still open

- The European loom, pin for pin: a Mondeo Mk2 EVTM page or continuity on a Mondeo loom.
- The tachometer output's resource, and pin kinds for the expander's LSSI B inputs (brake, A/C
  demand) so those two become signals.
- Canister purge DCO2 as a signal. Pin 56 then carries both the drive and its monitor, so the
  ledger's one-signal-per-pin rule needs a decision first.

## 5. Searched without result

- PassionFord "Mk2 mondeo ecu wiring diagram 104 pin petrol": pin numbers without functions.
- LocostBuilders: Zetec only, and one thread refused the connection.
- Scribd "ford-pinout-104": unreadable.
- contour.org "PCM pinout" thread (2000 Contour SVT): its PDFs need a login.
- web.archive.org: offline.
- A Shopify "ford_pin-out_reference_chart.pdf": image only, unread.
- Not yet searched: fordforums.co.uk, mondeoman, the ST24/ST200 and Cougar clubs, and Autodata.
