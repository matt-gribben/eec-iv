# C421 evidence: Ford's 1998 Contour 2.5 V6 wiring diagrams

Copies of Ford EVTM pages for the US 1998 Ford Contour 2.5 V6 (Duratec 25, VIN L), the Mondeo
Mk2 2.5 V6's US twin. They were fetched on 2026-11-29 from Operation CHARM, whose pages are
images of Ford's own diagrams. The base page is
<https://charm.li/Ford/1998/Contour%20V6-153%202.5L%20DOHC%20VIN%20L%20SFI/Repair%20and%20Diagnosis/>.
The PCM is A147 and its connector is C421 (part 12A522), which are the names the Mondeo 1997
workshop manual also uses. Every image here was read by eye for
[`../../../ataff-definition/connector-c421.md`](../../../ataff-definition/connector-c421.md), except
the `tp-*` pages, which were read for the throttle sensor figures in
[`../../../ataff-definition/r5-engine-vehicle.md`](../../../ataff-definition/r5-engine-vehicle.md) section 4.

| File | Ford page | What it shows |
|---|---|---|
| `c421-connector-view.jpg` | Diagrams / Connector Views / Engine Control Module | The C421 face, with pin 1 at top left, 26 top right, 79 bottom left and 104 bottom right: four rows of 26, each split 13 and 13 by the centre bolt. It also gives the circuit on every pin |
| `test-pins-injectors.png` | Powertrain Management / … / Pinpoint Tests / H - Fuel Control / Injector Connector Pin Numbers and Test Pins | Cylinders 1-6 on breakout-box test pins 70, 96, 20, 95, 93, 94 |
| `test-pins-ho2s-heaters.png` | … / HO2S Connector and Test Pin Numbers | Heater grounds: HO2S-11 on 73, -12 on 100, -21 on 99, -22 on 101; heater power (VPWR) on 71 |
| `ec-evr-vss-cmp-supplies.png` | Electrical Diagrams / Manual (engine controls, 303-14B-00) | KAPWR 55; VPWR 97 and 71; EVR 47; VSS 58; CMP 85 (+) and 76 (return) |
| `ec-brake-vent-maf-purge-grounds.png` | the same series | Stop lamp switch 92; EVAP canister vent valve 67; MAF return 36 and signal 88; canister purge valve 56; grounds 25 (G19), 24, 103, 77, 51 |
| `ec-ho2s-downstream-knock.png` | the same series | HO2S #22 signal 61 and heater 101; knock sensor 1 on 57; HO2S #12 signal 35 and heater 100 |
| `ec-ho2s-upstream-fuel-gauge-ect.png` | the same series | HO2S #11 signal 60 and heater 73; HO2S #21 signal 87 and heater 99; fuel gauge sensor 12; ECT 38 |
| `ec-ftp-clutch-act.png` | the same series | Fuel tank pressure transducer 62; clutch pedal position switch 64; ACT 39 |
| `ec-isc-tach-ckp.png` | the same series | Idle speed control valve 83; tachometer 48; CKP 21 and 22 |
| `ec-tp-vref-dpfe-psp.png` | the same series | TP 89; VREF 90; exhaust pressure transducer (EGR feedback) 65; signal return 91; power-steering pressure switch 31 |
| `ec-fuel-pump.png` | the same series | Fuel pump relay K4 driven from 54; the relay's output back to 40 |
| `ec-mil-dlc-scp-pats-module.png` | the same series | MIL ("Check engine") 2; DLC pin 13 to 13; SCP 15 (−) and 16 (+), with the bus going on to a PATS module, so this is the variant with no PATS lines on the PCM |
| `ec-mil-dlc-pats-in-pcm-variant.png` | the same diagram family (the variant where PATS is in the PCM) | PATS lines on 82 (31S-MB36), 34 (8-MB37) and 17 (10-MB37). This variant does not apply to a module that queries a separate PATS unit |
| `ec-imrc.png` | the same series | IMRC module driven from 42; the module's switch back on 8 |
| `ac-wot-relay-request.png` | A/C diagram | A/C wide-open-throttle relay K32 from 69; A/C request from the dual pressure switch to 41 |
| `tp-signal-vs-angle.png` | Powertrain Management / … / Pinpoint Tests / DH - Throttle Position (TP) Sensor / Tables and Graphs (figure AA0491-A) | TP signal against throttle-shaft angle: idle band 0.650-1.250 V (0-15 degrees), nominal points 1.49 V at 28 to 3.69 V at 69 degrees, wide-open band to 3.910 V at 83 degrees (76-94 degrees). Read for the Duratec engine file's `tp_closed` and `tp_wot` |
| `tp-pinpoint-dh1-dh3.png` | the same test, steps DH1-DH3 | P1124: KOEO/KOER closed window 13.23-24.02 % (0.66-1.20 V); P1120: below the closed range 3.43-9.80 % (0.17-0.49 V) |
| `tp-pinpoint-dh11-dh13.png` | the same test, steps DH11-DH13 | P0122: below 3.43 % (0.17 V); the jumper check reads above 92.27 % (4.60 V); VREF 4.0-6.0 V; TP circuit to test pin 89 under 5.0 ohms |
| `tp-1999-graph-ccw-AA3325-B.png` | Mercury 1999 Cougar V6-153 2.5L DOHC VIN L SFI (the 1999 Contour 2.5 VIN L and VIN G carry the same images), Pinpoint Test DH / Tables and Graphs, figure AA3325-B | Ford's TP sensor graph, counter-clockwise rotation: idle 2.8 degrees = 0.95 V (19.0 %), about 1 V per 20 degrees, level at 4.65 V (93 %) from wide-open throttle at -76.8 degrees, +-3 % tolerance. Read for `tp_wot` |
| `tp-1999-graph-cw-AA3324-B.png` | the same page, figure AA3324-B | The clockwise version: idle 17.4 degrees = 0.96 V (19.3 %), level at 4.65 V (93 %) from 96.6 degrees |
| `tp-1999-pinpoint-dh18-dh22.png` | the same test (Cougar 1999), steps DH18-DH22 | P1121 low check below 4.82 % (0.24 V) with LOAD above 55 %; P1120 / P1125: the TP PID changing below the minimum 9.85 % (0.49 V) or above the maximum 93 % (4.65 V) |
| `cooling-fans.png` | Cooling 303-03B-00-1 | Engine cooling fan relay K45 from 45; high-speed fan relay K46 from 19; dual pressure switch high-pressure contact to 86 |
| `ignition-coils-ckp.png` | Ignition 303-07B-00-1 | The coil pack driven by the PCM: 26 (plugs 1 and 5), 52 (3 and 4), 78 (2 and 6); the CKP sensor to 21 and 22 |
