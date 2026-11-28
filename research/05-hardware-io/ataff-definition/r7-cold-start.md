# RUTH (ATAFF) R7: the cold-start routine's warm-up

2026-11-28, branch `claude/affectionate-albattani-xd77hv`, RUTH full build step R7. Labels as the
other notes (FACT / INFERENCE / UNKNOWN).

## 1. The symptom

`cold-start.routine` (ambient and coolant -7 °C, warm-up 10x, start) failed on RUTH at L12
`wait until ect >= 80 timeout 120`: the coolant read 49.3 °C at the timeout. The checks after it
(the closed loop, λ 3 s later, the warm idle) were not the cause of the failure.

## 2. What RUTH does (FACT, runs)

Logged every 20 s at 10x after the start (plant rpm, coolant, air):

| t (s, 10x) | rpm | ECT (°C) | air (kg/h) |
|---|---|---|---|
| 5 | 1432 | -0.4 | 22.8 |
| 45 | 929 | 21.2 | 14.4 |
| 85 | 901 | 35.3 | 12.7 |
| 125 | 838 | 49.3 | 17.2 |
| 165 | 777 | 65.5 | 16.7 |
| 205 | 718 | 79.8 | 16.6 |
| 245 | 720 | 92.7 | 16.9 |

The fast idle comes down with the coolant as the strategy's schedule asks, λ is near 1, and
nothing in the module holds the engine back. The coolant reaches 80 °C at about 205 s (34 minutes
of idling), and the thermostat (92 / 106 °C, the manual) then holds it at 93 °C.

## 3. Why it is slow (FACT, code; INFERENCE where said)

- The plant's coolant is one lumped mass: `heat_in = 244 W x air kg/h` while running (about 30 %
  of the fuel's heat, INFERENCE in the code), less the radiator and the bay, over a heat capacity
  of 70 kJ/K (`engine.rs`, the coolant step). Both numbers are compiled in and the same for every
  engine; the 70 kJ/K was chosen to give "a 10-15 minute warm-up at idle" on the 5.0 (its doc
  comment). The engine files have no thermal mass yet (planned in `engine-physics.md`).
- So the warm-up time scales with the air the engine takes at idle. On the same routine and plant
  (runs): ANY1 110 s, A9L 124 s, VET1 135 s, T4J1 139 s, RUTH 205 s, ANTI 259 s to 80 °C. A9L idles
  on 19-42 kg/h cold, RUTH on 13-23.
- That a 2.5 L V6 at idle warms slower than a 5.0 V8 is physical in direction: it burns less fuel at
  idle, and its thermal mass is not proportionally smaller. Rough material estimate, INFERENCE:
  RUTH's car holds 9.5 L of coolant (MTX-75) and 5.5 L of oil at a filter change (the 1997 manual,
  303-01B specifications, S-WM97-25SPEC), about 36 kJ/K and 10 kJ/K; the block and heads are
  aluminium (twice cast iron's specific heat). No Duratec 25 engine mass was found, so its metal
  share is UNKNOWN; a lumped engine-coolant-oil model of a production engine put 77 % of the heat
  capacity in the block and 13 % in the coolant (Chalmers master's thesis, "Modelisation of the
  engine coolant warming-up behavior", section 3.8, publications.lib.chalmers.se record 152895).
- In real time (the routine runs at 10x): ANTI 43 minutes and RUTH 34 from -7 to 80 °C; from a
  20 °C start to about 88 °C (runs) ANTI about 32 minutes, RUTH 28, A9L 14. The owner's estimate for
  a Cosworth YB idling to 88 °C is about 10 minutes (an estimate, not a measurement): if near, the
  plant is about three times slow on the small engines, which points at the single lumped mass
  (with the thermostat shut a real engine heats the coolant in the head and block jackets ahead of
  the bulk metal, and the sensor reads that coolant) and at the heat share at idle, not at the
  strategies (ANTI idles at 865 rpm on 12 kg/h). To reach 88 °C in 10 minutes on the plant's 3 kW
  the effective capacity would be about 26 kJ/K. R11 (b).
- How long a real Duratec takes to reach 80 °C idling from -7 °C was not found measured; the web
  gives only unmeasured figures (10-15 minutes). So the plant's absolute warm-up time is
  unvalidated for every engine.

## 4. The change

The routine's 120 s was A9L's own time (80.7 °C at 125 s): VET1 (77.2 °C), T4J1 (79.5 °C) and ANTI
(50 °C) failed it too, pinned in their tests. L12 waits for the state the routine needs (a warm
engine, then the closed loop) and its timeout is a guard, not a measure: now 300 s at 10x, 50
minutes of idling, with a comment in the routine saying so. The checks after it are unchanged and
read the warm engine.

Results: RUTH 5 passed, 0 failed. ANTI L12 passes (259 s; L11 still fails at 1603 rpm), VET1 L12
passes (L11 still fails), T4J1 every check passes; ANY1 and A9L unchanged. The tests are re-pinned
with the times in their comments.

No plant constant was changed to make the check pass.

## 5. Open (scheduled in `emulator/docs/plans/ruth-full-build.md`, R11)

The plant's thermal model as data and physics: the thermal mass from the engine file (coolant,
oil and metal, each sourced), the heat to the coolant from the burn and the friction (at idle the
whole indicated work ends as friction heat, so a fixed 30 % of the fuel understates it there,
INFERENCE), checked against a measured warm-up curve of a production engine.
