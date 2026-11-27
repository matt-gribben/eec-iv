# Cold-start plant: the fixes from the four traces

Written 2026-11-27 on `claude/busy-gauss-4n3rk0` (the cold-start plant of `eecv-v4`, 3752246, plus
the four research notes). It closes items 1-5 of ROADMAP.md's "Cold-start plant: built, not
finished" list from what the traces found. Sources:

- FTE1: `research/05-hardware-io/boards/eec-v/fte1-plant-regressions-v4r.md`
- VET1: `research/05-hardware-io/vet1-definition/cold-start-plant.md`
- ANY1: `research/05-hardware-io/edis-native/ANY1-cold-start-plant.md`
- T4J1: `research/05-hardware-io/t4j1-definition/cold-start-plant.md`

## The rule for every fix (owner, 2026-11-27)

A fix simulates real use of the module. A test does not change the ECU's calibration, RAM or code
to make a check pass, and does not hold a plant input at a value a real engine would not have. A
check observes the way a datalogger or a dyno operator would: it reads the engine, the module's RAM
and the image's bytes, and it waits for the state it means to test. A plant change is physical
modelling with its source or its PLACEHOLDER label. Pokes and holds stay legitimate as diagnostic
experiments in research, labelled as such, never as the fix. The tests' existing calibration
edits that are themselves the subject of the test (a tuner's change to a table, then the module
seen to follow it, as `fte1_spark_follows_its_base_table`'s P2 proof) are not workarounds and stay.

## What the traces found

One plant term was behind most of the side effects, and several checks read at an instant the
module itself does not decide:

- The film's time constant held in engine cycles (ae9b449: tau(T) x 1000 / rpm) was applied below
  1000 rpm, where its source (Locatelli 2004 on Simons, 1000-3000 rpm) says nothing; at a 200 rpm
  crank it stretched the warm 0.57 s to 2.8 s. FTE1's own film model holds its time constant in
  seconds from 700 to 4000 rpm (word 0x0272, 1:76FC). That stretch slowed FTE1's 90 C catch, stalled
  VET1 at -30 C, pushed ANY1's hot start past its Underspeed exit and, through FTE1's later catch,
  moved its loop closing a whole second.
- FTE1's swing window, VET1's open-loop sample and rev-limit sample, and ANY1's L15 read point
  were the read instant, not the module.

## The fixes, in order

| # | What | Kind | Verdict it rests on |
|---|---|---|---|
| F1 | Hold the film in engine cycles only at and above `fuel_film_ref_rpm`: tau(T) x ref / max(rpm, ref); seconds below. | Plant physics | FTE1 2.4, VET1 2.4 |
| F2 | `downstream_sensors_follow_the_catalyst`: sample the limit cycle once the module's closed-loop source bytes read 0 and 4 s more, and assert they stay 0 through the window. | Test observes | FTE1 1.6 |
| F3 | `fte1_spark_follows_its_base_table`: the bracket at steady state on the rollers (`rollers 100`, 180 s), tolerance back to 0.3, the module's ECT and ACT bytes unchanged through it. | Test observes | FTE1 3.3 |
| F4 | `vet1_starts_idles_and_closes_the_loop`: a sample counts as open loop only if it still reads open 2 ms later (the ROM rewrites a chain flag inside one pass); `open == 0` restored. | Test observes | VET1 1.5 |
| F5 | `vet1_rev_limit_in_neutral`: a sample with neither cut bit is read again 0.2 ms later (the PIP handler clears and sets them); `cuts + half == 80` restored; the low edge stated from the trace (5202 rpm less the coast over 8-12 PIPs), the high edge tightened to the peaks. | Test observes | VET1 3.1-3.2 |
| F6 | `cold-start.routine` L14-L15: `wait until closed-loop`, `wait 3`, then `expect lambda 0.95..1.05`; every strategy's routine test re-run. | Routine observes | ANY1 1.5 |
| F7 | `phase_follows_any1_through_a_hot_start`: Underspeed begun above its exit ends within 0.03 s (0x6406, 0x63C0-0x63FF); no Ra6 value pinned at the clear. With F1 the same start showed one 1 ms sample of OpenLoop on the way into closed loop: ANY1 sets Wrmego at 0x7215 and clears R98.2 at 0x7323 later in the same pass (ANY1.md), so `PhaseTracker` now holds a change into open loop as it holds a change out of closed loop, and closed loop following drops it. | Test, ROM rule; tracker | ANY1 2.4; ANY1.md |
| F8 | `any1_cranks_with_a_ten_degree_saw`: the first SAW's cause (the pre-sync "SAW low" refresh, 0x6D7F) in place of "Open:"; it is bounded by 1284 us, not pinned. | Test, ROM rule | ANY1 3 |
| F9 | `t4j1_desired_idle_is_the_roms`, cold half: the ROM's side asserted (after-start idle air from the image's tables, off its limits; the torque-ratio spark loop's identities; spark inside the loop's band); rpm printed, not margined. | Test, ROM rule | T4J1 5 |
| F10 | `t4j1_full_load_mixture_is_its_wot_table`: the film left on (the switch-off and its comment are stale since ae9b449). | Test | T4J1 6 |
| F11 | Re-pin what F1 moves, each with its cause; ROADMAP, engine-physics.md and the cold-start note's film table pairs corrected. | Docs | all |
| F12 | Found in verification: `routines_any1_wot_pull` L19 reads the banks' mean at the timeout, within a few PIPs of the engine first reaching 5202 rpm, where ANY1 stops bank 2 (R2f.2): F1 moved the pull 10 ms and the verdict flipped from fail (both banks 0.71) to pass (bank 2 lean, mean 0.87). The test runs to L19's instant and checks each fuelled bank against Lambse with its hot-air trim; L19's verdict is printed, not judged. | Test observes | ANY1.md §11.1, §11.3 |

F1 goes first: it moves the crank and idle numbers of every engine, and the test rewrites are
checked against it.

## Not in this round (open, need a source or more tracing)

- v(T) and tau(T) below 0 C: sourced since (Qi Ma 2005, INFERENCE, to -25 C; film-sources.md
  section 6), -30 C still extrapolated, so a VET1 -30 C free key start test still waits (VET1 2.4).
  Open: the tau / u split, v falling with injected mass (a generic plant term), SAE 950067.
- The film's rpm law above 3000 rpm is still unsourced (kept as ae9b449 has it: the T4J1 tip-out and
  ANY1's hot restart rest on it).
- A hot first-cycle vapour share (v 0.47 above 80 C makes the first hot charge lambda 1.7-1.8 where
  FTE1 supplies 0.90).
- The engine's inertia is compiled (0.25 kg m2), not in the engine file (AGENTS.md rule 2).
- The idle-air split between closed throttle and the valve (ANY1's [0xCC40]: the plant gives the
  valve about eight times the calibration's authority); the cause of ANY1's sag and of L11.
- The plant's friction has no coolant term and its best-torque spark is below the ROMs' cold
  reference (T4J1 4), which is why the cold engines run above their targets.
- A dyno hold at 0 mph has no cooling (FTE1 3.3: 121.8 C after 5 minutes at 3000 rpm).
- The dashboard's `closed_loop` reading is an instant; giving it the phase tracker's debounce
  (VET1 1.5) would fix every front end at once, not only F4's test.
