# RUTH (ATAFF) R8: RUTH in the UI

2026-11-28, branch `claude/affectionate-albattani-xd77hv`, RUTH full build step R8. Labels as the
other notes (FACT / INFERENCE / UNKNOWN). Shots from the Linux harness (`ui/shoot-linux.sh`), the
modern and retro themes, at key-on on the bench and after a start on the engine plant (Vehicle tab:
Engine, Start, 25-30 s at idle); they were read, not kept in the repository (the macOS harness
writes the evidence shots).

## 1. What opens

RUTH opens through its ledger: the chip and card name ATAFF; every capability it declares is on
(`definition`, `dashboard`, `bench`, `engine`, `phase`, `pats`, `key_cycle`, `obd`), and the
controls of the ones it lacks (self-test, DCL, HLOS) are refused with their reasons. The Vehicle
tab offers Manual, Bench and Engine; on the engine RUTH cranks, catches in 0.3 s and idles near
1070 rpm, the engine and ECU columns agreeing (RPM, ECT, ACT, MAF, battery, spark).

The phase strip reads power-up 0.13 s, prime 0.90 s, key-on, crank 0.30 s, after-start (R7,
`r7-phases.md`), and the Dashboard's lamps CHECK ENGINE and CRANKING at key-on, RUN and the
after-start phase once running.

## 2. Found in the shots and fixed (generic)

| Seen | Cause | Change |
|---|---|---|
| No CHECK ENGINE lamp | The lamp took an LSO bit under `self_test` only; RUTH's is a device bit (`dev:0x0C82.0.3`, R9B bit 3) and RUTH has stored codes but no self-test | `self_test.mil` may name any output; the lamp is `Profile::mil`, read with `self_test` or `obd`. RUTH: lit for the bulb check at key-on (8:7742-8:77CF, R9B = 0x08), out at a warm idle (ui test `ruths_check_engine_lamp_follows_its_device_bit`) |
| Battery 0.0 V on the bench | RUTH's supply is converter channel 8 (`ext:8`), which no A/D slider reaches, and the bench set none | `[bench] koeo_ad_counts` checks each count against its input (0-1023 A/D, 0-65535 converter) and RUTH's bench gives VPWR 12.4 V (29040 counts). INFERENCE: a bench at a battery's rest voltage |
| Target AFR disabled | RUTH's `scalar.stoich` is a calibration word (1:34C4 = 14991 / 1024 = 14.64, FACT), not a fixed value | `ScalarEntry::value_in` reads a scalar's value from the image when it has no fixed one; RUTH reads 10.2-10.6 target AFR open loop (λ 0.70-0.73 x 14.64) |
| Red zone at 6000 rpm, dial to 7000 | The red line read PIP-period scalars (ANY1's), RUTH keeps its cut in rpm; the dial stopped at 7000 | The red line also takes `scalar.rev_cut_rpm` in rpm (RUTH 1:6450 = 7000, FACT); the dial's scale reaches 500 rpm past the line (8000 for RUTH). ui test `ruths_red_line_is_its_fuel_cut` |

## 3. Read and left

- **FMEM 40** at key-on and running: R7C bit 6. RUTH sets it from R58 bit 7, which 8:265B sets
  when its keep-alive signature bytes (0x0886 = AA, 0x08C7 = C6, 0x0A7C = 75) do not match, a
  KAM loss (FACT, code); with it the barometric learn takes its default 1:3785 (27.0 inHg) and
  sets the bit (8:3326-8:333B); 8:33C0-8:33D5 clear it again once the learn's timer 0x13EE is
  under 1:5202 and R7C bits 3 and 2 are clear. A fresh load is a KAM loss, so the flag is RUTH's
  real state until a wide-open learn. INFERENCE: bit 6 is "barometric pressure defaulted", a
  status in the byte the profile maps as the sensor faults (`fmem`), not a sensor fault.
- **Baro** ECU 27.0 inHg against the plant's 29.9: the default above until the wide-open learn
  (`r4-profile.md` R4b).
- **Codes tab**: Stored reads RUTH's records (none after a clean start); the fast and slow STO rows
  read `--`, RUTH having no STO (its test is on the bus, R10).
- **Gauges refused for the strategy**: MAP and the boost solenoid (a MAF engine, no boost), drawn
  disabled with their reasons; SEQUENTIAL (no fuel-sync flag traced, R4b; since
  `r4-profile.md` R4f it reads R72 bit 6 and lights at a warm idle).

## 4. V5a shots (build plan V5a)

Taken the same day with the Linux harness in both themes and read: RUTH's identity card (strategy
ATAFF; vehicle "Mondeo Mk2 2.5 V6 (Duratec 25), manual (Europe, Genk-built 1996)"; Definition,
Dashboard, Key cycle, Engine, PATS and OBD ticked; Self-test, DCL and HLOS `--`, each with its
reason), a 10 s run on the State tab (no watchdog reset, no illegal opcode; the expander, LSI
model and HLOS rows live), and the Vehicle tab with the engine running (as section 1). The build
plan's shot numbers 142-144 were taken by the boost shots since, and the macOS evidence harness
does not build on Linux, so RUTH's numbered evidence set waits for a Mac run.
