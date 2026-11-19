# Hardware I/O — Open Questions

Items to resolve with better sources (silicon docs, EVTMs, strategy disassembly, bench measurement).  
Do not treat guesses below as facts in emulator code without verification.

---

## Silicon / on-chip peripherals

1. **Official 8061 datasheet** — No public marketing datasheet located; **Ford Architecture Hardware Reference** is the primary silicon doc in-tree. Remaining electrical Vih/Vil and some HSI edge-programming details still thin outside Architecture chapters.  
   *Next:* compare electricals to 8096 AP-248 carefully; Toshiba 6127 if found.

2. **A/D channel count** — Cloud states 13 channels; Wikipedia says “more than 8096.” Confirm package bonding (68-pin vs 40-pin reduced I/O).

3. **Master timer tick vs crystal** — **RESOLVED formula:** tick = 12 machine states = 36/f_xtal → **2.4 µs @ 15 MHz**, **2.0 µs @ 18 MHz** (Architecture Table 5-4). Fleet modules at other crystals still worth cataloguing.

4. **8065 HSI/HSO/DUCE/DARC** — Cloud quotes a claim of DUCE (8 PWM) and DARC (6 capture) companion chips; author questions whether that is EEC-V. Map which late EEC-IV boxes use 8065 + external PWM vs pure 8061 HSO.

5. **HSO CAM exact semantics** — **Largely RESOLVED 2026-08-03** from Architecture §5-3.8 (see `../02-processors/8061/tables.md` §7): 12-slot carousel, hold overwrite when full, pin batch after full scan, IRQ uncancellable, time-tag one tick early, ≥2-tick lead time. **Still open:** same-channel multi-match last-wins?, channels `0xA`–`0xE` with T=0, pre–level-E status-bit population.

---

## Vehicle pin maps

6. **Canonical HSO channel → injector mapping** — Not universal; differs bank-fire vs SEFI vs I4. Need per-strategy or per-hardware-code tables from disassembly (e.g., A9L, GUFB, BABY).

7. **Canonical A/D channel → sensor mapping** — Same issue. Cloud CPU pin labels (TP analog, MAP f-v) are incomplete for full 13 channels.

8. **60-pin vs early connectors** — Document earliest EEC-IV pinouts (Escort 1.6 1983) vs late 60-pin; note any 40-pin modules.

---

## Signal numbers needing verification

9. **PIP frequency @ 1000 RPM** — Cloud cites 45–55 Hz. Geometric formula for 8-cyl 4-stroke with 4 PIP/rev: **66.7 Hz**. Resolve: engine families, filtering, or Cloud approximation error.

10. **MAP Hz vs kPa transfer** — Service quotes ~100 Hz idle / ~150–160 Hz atmosphere are common but **sensor-specific**. Need OEM transfer graph or P07F-class bench data for emulator load scaling.

11. **TPS closed-throttle legal band** — Sources conflict between “set to 0.99 V” folklore and “0.49–1.2 V self-learn.” Capture actual self-test limits from a known strategy binary.

12. **ECT/ACT full OEM resistance tables** — Cloud ACT voltage table exists; resistance vs °C OEM charts vary. Prefer PC/ED for each platform.

13. **Injector driver type** — Peak-and-hold vs saturated vs hybrid per module family; flyback clamp voltage; max PW. Affects emulator only if modeling current sense (most strategies do not sense current).

14. **ISC hardware class per application** — Duty-cycle solenoid vs stepper vs throttle motor. GUFB talks duty cycle heavily; many 5.0s use duty ISC — confirm per catch code.

---

## Ignition

15. **SAW electrical levels and sample window** — Formula well established; exact EDIS sample point relative to PIP edge and invalid-width response need OEM or scope capture. *Update 2026-11-19:* Ford patents give the read point as about 10° ATDC and the GUFB/A9L code starts SAW 30° after the PIP rise; the scope list is now in [edis.md §10](./edis.md).

16. **CCD vs push-start TFI pin compatibility** — Documented in service lore; need definitive pin function matrix for gray vs black modules for harness emulator fixtures.

17. **Signature PIP exact duty and which edge is long** — Cloud ~35% on #1; confirm with scope on SEFI 5.0.

---

## Strategy / software interface

18. **PIP noise filter algorithm** — GUFB change log references documentation of PIP noise filter; extract algorithm from GUFB body or disassembly.

19. **Injector output algorithm** — GUFB “Revise injector output algorithm”; recover HSO scheduling rules (EOIT vs SOIT, bank pairing).

20. **STI/STO on HSI/HSO** — Cloud notes investigation that STI→HSI and STO→HSO for scan-tool style echo. Confirm in production code paths.

---

## Conflicting claims log

| Topic | Positions | Lean |
|-------|-----------|------|
| MAP is voltage vs frequency | Generic MAP lore vs Ford service | **Frequency** for classic EEC-IV Ford MAP |
| TPS 0.99 V mandatory | Magazines / parts sites vs eectuning | **Not mandatory**; self-learn |
| PIP Hz @ 1000 | Cloud 45–55 vs geometry | **Unresolved** |
| DUCE/DARC on EEC-IV | Cloud quote vs author doubt | **Likely EEC-V / late**; verify |

---

## Suggested next research actions

1. Disassemble one SEFI strategy (e.g., A9L or GUFB-linked) for A/D mux table and HSO channel constants → add `channel-map-A9L.md`.
2. Scope capture: PIP/SPOUT/IDM on TFI car; PIP/SAW/IDM on EDIS car; MAP frequency vs vacuum; store waveforms under `../10-sources/`.
3. Obtain SAE 820900 and Probst chapter scans legally; extract OEM block diagrams.
4. Read MCS-96 AP-248 A/D and HSO sections; annotate differences for 8061 emulator.
5. Cross-check GUFB PIP/ISC/injector modules against `../09-calibrations/` ROM symbols if available.
