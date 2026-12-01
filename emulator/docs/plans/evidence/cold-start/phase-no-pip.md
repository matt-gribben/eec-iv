# A9L's own "no PIP yet" signal for the phase reader

Research note, 2026-12-01. Strategy GUFB (A9L), listing `emulator/testdata/A9L_lst.txt`, image
`research/09-calibrations/GUFB/roms/A9L.bin`. Labels as in `AGENTS.md`. Runs are `eec-bench`
scripts kept beside this note in `phase-no-pip/` (each replays the same).

Why: `v8-friction.md` §5 and §7 item 1. The GUFB ledger's phase reader tested "no PIP" as
Tslpip > Vpiptm. Vpiptm (0x8ED6, 90 ms) is the code-14 erratic-PIP limit, which A9L tests only at
Rpmx4 ≥ Vlorpm 500 rpm (7635-7651, `engine-sim-a9l.md` §1.6). A V8 (4 PIPs a revolution) cranking
under 60 / (4 × 0.088) = 171 rpm exceeds it between every PIP, so the reader went back to KeyOn
during the crank. Ford's normal crank for this car is 140-220 rpm (`v8-friction.md` §1a).

## 1. The signal: First_pip, R2D.4

| Fact | Where | Label |
|---|---|---|
| The PIP rising-edge handler, on an edge with First_pip clear, sets First_pip and seeds the eight-entry injector event table at 0x2C5 from InjTTab 0x22A6 with this edge's time; with it set it runs the normal handler | 27e5-2809 | FACT |
| Update_rpm's stall rule, Tslpip ≥ Tstall 0x333 (800 ms), clears R36 (stored to Rpmx4 at 3e16), First_pip, the injector PIP counts and the sync flags | 3dac-3dc6, 3e16 | FACT |
| The PIP falling-edge filter (a quarter of Min_pip_dly) is applied only with First_pip set | 291a-2928 | FACT |
| The KOEO no-start check skips the STO action when First_pip is set: the module's own "the engine has turned" test | 841e-842d | FACT |
| No other bit operation on R2D touches bit 4 (listing search for `R2d`: the bit-4 sites are 27e5, 27e8, 291a, 3db8 and 8421; whole-register writes, such as a RAM clear at reset, are not covered by the search) | listing | FACT for the search; R2D = 0x20 after power-up is run 1 |

So First_pip is the module's "a PIP has come since power-up or since the last stall", cleared by the
same rule that zeroes Rpmx4. Nothing in A9L reads Vpiptm for crank or start-up decisions.

## 2. Runs

**Run 1** (`run1-wot-crank-20c.jsonl`: soak 20 °C, key on 1 s, WOT, START held 1.5 s; log points at
27e8, 3db8, and 3dac when Tslpip > 0x5A):
- 0.1-1.0 s after power-up: R2D = 0x20 (First_pip clear). Rpmx4 = 1600 (400 rpm, the reset init
  list) until the stall rule zeroes it at 0.805 s after power-up (Tslpip 819).
- The first PIP (1.607 s) sets First_pip; Update_rpm runs before Tslpip is zeroed (Tslpip 1129) and
  the stall rule clears it again at 1.6095 s. The second PIP (1.699 s, Tslpip 90) sets it for good.
- Through the crank (163 rpm), Update_rpm sees Tslpip 91-92 (> Vpiptm) at 2.44, 2.62, 2.81 and
  2.99 s with First_pip = 1 and Rpmx4 652-653. The old reader showed KeyOn at each (its phase
  history: KeyOn at 1.794, 2.072, 2.161, 2.433, 2.617, 2.801, 2.984 s).

**Run 2** (`run2-crank-m7c.jsonl`: soak −7 °C, closed throttle): R2D = 0x20 at 0.1 s; the same
first-PIP set and undo (1.632 s), set for good at 1.750 s; then Tslpip 92-116 at every PIP gap at
127-139 rpm (Rpmx4 510-555) with First_pip = 1. The old reader flickered Crank/KeyOn six times.

## 3. The change and the tests

- GUFB `ledger.toml`: `[ram.first_pip]` (0x002D bit 4, FACT) and the `no_pip` predicates are now
  Rpmx4 = 0 (3db6/3e16) or First_pip clear (27e8/3db8). Rpmx4 = 0 is kept: it holds KeyOn from the
  first PIP's undone set until the module has a speed, so the first-PIP undo above does not show
  as a 2 ms flicker. The reader code is unchanged (the `clear` test already existed).
- `key_a9l::clear_flood_at_wot_cranking` now checks that ClearFlood, once entered, is the last
  change of the WOT crank. Result: KeyOn, then ClearFlood at 0.293 s, held to 1.5 s; Crank 6 ms
  after the throttle closes.
- `key_a9l::phase_follows_a9l_flags_through_a_cold_start` also failed for a second reason, found
  here (run 3, `run3-cold-start-m7c-x10.jsonl`, the test's own 10× thermal model): the module
  closed the loop at Atmr1 37 straight from after-start (cold band, Atmr2 3 at ECT 136 °F, reached
  at Atmr1 ≈ 35), inside A9L's 45 s after-start, so no WarmUp phase showed. That is the module
  following the plant: Atmr1 runs at real time and the 10× ECT does not, so the scaled warm-up
  cannot show the real order. The test now runs the thermal model at 1× (limit 900 s): Crank with
  no KeyOn after it, AfterStart to Atmr1 45, WarmUp from 48 s, ClosedLoop at 475 s (Atmr1 saturated
  at 255), cold band, Atmr2 need 3. It also asserts no KeyOn once Crank has shown.

## 4. The other ledgers with a Tslpip-timeout `no_pip`

| Ledger | Compared with | Value | Same flaw? |
|---|---|---|---|
| GTAS4, GHAJ0, 58665f2f (ANY1), 50a1cbf8 (VET1), 7af4e252 (BABY) | `scalar.vpiptm` | 875 (0.85 s), the IDM-handler compare | No for the crank: 0.85 s is longer than the 0.8 s stall time; a crank exceeds it only below about 18-35 rpm. The role (INFERENCE in their `src`) is the IDM handler's, not a no-PIP test, so it remains unproven as a no-PIP signal (UNKNOWN) |
| CZAW0-e708e5b1 (T4J1) | `scalar.vpiptm` | 100 (98 ms) | **Likely the same flaw** (INFERENCE): a short PIP-gap limit, so a slow crank passes it between PIPs. Not fixed: its own first-PIP or stall flag is not traced |
| ABAR0 | `scalar.s_8_4072` (0x333) | 800 ms, the stall time (8:4071) | No |
| ATAFF | `scalar.stall_time` | the stall time (8:4BE8) | No |

Open: trace T4J1's (and the EDIS strategies') first-PIP or stall flag and move their `no_pip` onto it.
