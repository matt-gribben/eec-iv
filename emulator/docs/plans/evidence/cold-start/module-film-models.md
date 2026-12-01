# The modules' own port-film models, and what they imply for the plant (research, 2026-12-01)

Written for the cold-start build held on `worktree-agent-a5f1f3f4a7aea60cc` (`exit-cold-stall.md`
§6, `stored-fuel-return.md` there). With Ma's pulse-mass saturation in, the 5.0 (A9L) stalls at
−7 and −20 °C: the module commands λ ≈ 0.5 after start with its film compensation off, and the
plant's film leans that to λ ≈ 1.2 while it fills (§6.9 there). The plant's cold film curves come
from small I-4 research engines (Ma 2005, Darnton, Colechin) and are straight lines between −15 and
25 °C. Each Ford module carries Ford's own transient-fuel (wall-wetting) model for its engine. This
note traces that model in A9L, EXIT and RUTH, decodes it into SI, and works out what it implies for
the plant's `v`, `tau` and `u`.

Nothing in the plant, the engine files or the tests was changed. The runs are read-only logs of key
starts from a soak (`cold_start_log`, and `eec-bench` reading the module's RAM). One labelled
EXPERIMENT ran the plant on a temporary copy of the 5.0's engine file (§1.6); the copy was deleted.
Logs and scripts are in `module-film-models/`.

Labels: **FACT** (the code, the ROM bytes, or a run), **INFERENCE** (reasoned, with the evidence and
what would confirm it), **UNKNOWN**, **EXPERIMENT** (a labelled diagnostic, not a fix).

The plant's law (`engine.rs` `Port`, `defs.rs` `FuelFilm`), per port: of each gram delivered, `v`
joins the next charge and `1 − v` wets the wall; the film flows out at film / `tau`, and `u` of the
outflow reaches the cylinder unburned. At a steady fuel flow ṁ a port's film settles at
`(1 − v) · ṁ · tau`. On the held branch the saturation term also takes U(m + g) − U(m) of each
delivery to a sink that never returns.

## 0. Result in brief

- **All three modules carry the same kind of model**: a whole-engine wall-film estimate that relaxes
  to an equilibrium mass set by load and coolant (not by the fuel flow), with the film's rate of
  change added to the fuel. A9L integrates it every background pass in seconds; EXIT and RUTH every
  PIP, also in seconds. **All three switch it off through the crank and the first seconds after
  start (A9L 3 s, EXIT 1 s after underspeed, RUTH 5 s), and all three then set the film to its
  equilibrium**: Ford assumed the crank and after-start fuel had filled it. All three hold it (no
  fuel term) at a cold idle.
- **Ford's cold film is much smaller than the plant's.** At each module's own after-start idle
  flow the plant's equilibrium film is larger by:

| Engine (module) | −20 °C, main / held | −7 °C, main / held | 0 °C | 20 °C | Module's cold film a port | Module's cold time constant (as the plant's tau) |
|---|---|---|---|---|---|---|
| 5.0 V8 (A9L) | 12-16× / 7-10× | 4-6× / 3-5× | 3× | 1.4× / 1.0-1.2× | 160-205 mg (105-221 with load) | 2.9-3.3 s (τ_module 2.49 s) |
| 2.9 V6 (EXIT) | 43× / 28× | 31× / 23× | 14-16× | 8-11× | 36-41 mg | 0.5 s (fill; emptying 2-5× slower) |
| 2.5 V6 (RUTH) | 5-7× / 3-5× | 2-3.6× / 1.7-2.8× | 1.4-1.7× | 0.5-1.4× | 180-355 mg | 1.4-1.9 s |

- In the plant's terms (INFERENCE; the compensator inverts x-tau, so `X = R / (1 + R)`,
  `tau = τ_module (1 + R)`, `R = M_eq / (ṁ τ_module)`), the modules imply below 0 °C **v ≈ 0.76-0.88**
  (A9L), 0.70-0.76 (EXIT), 0.35-0.58 (RUTH), against the plant's 0.08-0.17 (main) and 0.19-0.33
  (held). The v is not one number per temperature: it moves with the enrichment at a fixed M_eq.
- **The crank-fuel check closes the other way.** In each module's own film model nearly all the crank
  fuel reaches the cylinder: λ 0.08-0.16 (A9L), 0.05-0.07 (EXIT), 0.07-0.27 (RUTH), and λ 0.27-0.64
  after start. For Ford's start to burn, 85-97 % of the crank fuel and about 40-80 % of the
  after-start fuel must not burn and not return as film. That is Ma's first-cycle and UFF20 burned
  shares and DAR's unaccounted fuel, which the modules carry in their enrichment, not in their film.
  The plant gets a burnable start instead by storing that fuel in a film 3-40 times the module's,
  which is why A9L's after-start goes lean while that film fills (held branch §6.9).
- **The module's v cannot go into the plant alone**: a labelled EXPERIMENT with A9L's film in the 5.0's
  file (§1.6) floods the crank at λ 0.08-0.17 and never starts. The plant has no path for fuel that
  reaches the cylinder directly and does not burn (`u` acts only on the film's outflow).
- **Recommendation (§4)**: change the cold film and the cold loss together, not the film alone.


## 1. A9L (GUFB, the 5.0 HO V8, 8061)

Sources: `emulator/testdata/A9L_lst.txt` (one bank, unbanked addresses), the GUFB ledger,
`research/05-hardware-io/a9l-definition/trace-2.md` B8 and B10 (earlier probes of the same
routine), `research/05-hardware-io/a9l-tables-and-idle.md` §3.

### 1.1 The model (FACT, listing)

Sub29 (4f8d-50ed), called from the fuel calculation every background pass (4b55), after Lambse and
before the pulse width. RAM bases (205c-2060): R72 = 0x180, R74 = 0x27E, R76 = 0x37A, short
offsets signed.

| Step | Code | What it does |
|---|---|---|
| Off | 4f91-4fa2 | While Cranking (Ra1.7) or Undsp (Ra1.2), or until Atmr1 ≥ Tfctm [0x9010] (`cmpb Rc8,[Tfctm]; jc`): Efflg1 (R28.3) = 0, Eftr = 0, no fuel term. |
| Axes | 4fa4-4fce | Column: fn8CD2 of Sub14's blend `(Alpha · ACT + (128 − Alpha) · ECT) / 128`, Alpha [0x9000] = 0 in A9L, so ECT; columns at −30, 0, … 240 °F. Row: fn8CFA(Load 0x25C) >> 4; rows at Load 0.05, 0.10, 0.20 … 0.60, 0.75. Load = Archg / (4 · Engdisp) (4063-406f), so Load 1.0 = 0.7555 g of air a cylinder. |
| Time constant | 4fd4-4fdc | R40 = T9D38(row, col) (its whole part, R3b) · Mteftc [0x9012]. |
| Target | 4fea-4ff7 | target = T9CE8(row, col) · Mteisf [0x9011] / 2, counts of 2⁻¹⁶ lb. |
| First pass | 4ffa-5027 | When Efflg1 is clear: Aisf (0x294) = target if Tfcisw [0x9013] bit 0 is set, else 0; Aisfl (0x292) = 0; Eftr = 0; Efflg1 = 1. |
| Fuel cut | 4ffd-501e | While Dfsflg (R27.1, set when the decel multiplier fn9DE8 is 0, 4ee7-4ef0): Aisf = target · [0x9AC2] / 128 each pass, Eftr 0. |
| Integrate | 5029-5049 | Aisf:Aisfl (32 bits) += Eftr · ((IO_Timer − Deltim) · 0x2844 >> 16). An IO tick is 2.4 µs, so the step is in 1/65536 s and Aisf moves Eftr counts a second. |
| Rate | 50a0-50c7 | Eftr (0x9E) = Kft [0x900C] · 2 · (target − Aisf) / R40, sign kept, at most 0x7FFF. So d(Aisf)/dt = (target − Aisf) / τ with τ = T9D38 · Mteftc / (2 · Kft) s. |
| Fuel term gate | 504d-509c | M = 0 unless Refflg (Rec.3) is clear, Iscflg ≤ 0 (and with Iscflg < 0, Rpmx4 − Dsdrpm · 64 ≥ Tfsmn [0x900E]), and \|target − Aisf\| · 256 / target > Tfcded [0x9016]. Then M = Meftra [0x9014] while target ≥ Aisf, Meftrd [0x9015] below. |
| Fuel term | 50ca-50e9 | Eftrff (0x188) = Eftr · M · 240 >> 16 (1/512 lb/min); Aeftrff:Aeftrffl (0x3A2) = Eftrff / 2 + Aefuel / 2 (1/256 lb/min). |
| Into the pulse | 4ba7, 4c7f-4c87, 4bb0-4bcf | Sub22 adds Aeftrff to the fuel-flow word after AM / (14.64 · Lambse1) · Kamrf1. The result, Fuelflow1 (0x234, 1/8192 lb/min), is divided by PIPsC · rpm / 2 injections a minute for the mass of one injection. |

Consequences (FACT from the code):
- **It is Aquino's film written as a compensator**: the module keeps an estimate of the film (Aisf),
  lets it relax to an equilibrium mass with one time constant, and adds the film's rate of change
  (times 1.20 filling, 1.00 emptying) to the fuel flow. It never models the share that burns.
- **It is the whole engine's film.** The added flow goes into the whole-engine fuel flow that every
  injection shares (4bb5-4bcf), so Aisf is the sum over the eight ports; one port's share is 1/8.
- **It runs in time, not in engine events**: dt from the IO timer every background pass, τ in
  seconds, no rpm term anywhere (the table rows are load only).
- **Its equilibrium is a function of load and coolant, not of the fuel flow.** At a fixed load the
  film it expects does not grow with rpm or with enrichment.
- **The module assumes the film is full when its model starts.** Tfcisw = 1, so at Atmr1 = 3 s it
  sets Aisf to the target and adds no filling fuel. Whatever the 5.0's film holds by then came from
  the crank and after-start fuel, which carry no film term.

### 1.2 The calibration in SI (FACT, ROM bytes; units FACT through the fuel chain)

The mass unit: Fuelflow1 is 1/8192 lb/min of the whole engine's fuel. Run a9l-module-m7 at 10.3 s
reads 2268 against Archg / (14.64 · Lambse1) · 8 · rpm / 120 = 2265 from the same row, and the plant
delivers that fuel (43.5 mg a charge at 3.4-3.9 s against 43.6 mg asked). From it Aeftrff is
1/256 lb/min and one Aisf count is 2⁻¹⁶ lb = 6.92 mg (trace-2.md B8 for the chain).

| Item | Address | Raw | SI |
|---|---|---|---|
| Alpha (ACT share of the column temperature) | 0x9000 | 0 | 0: the column is ECT |
| Kft (rate gain) | 0x900C | 77 | 0.602 |
| Tfsmn (minimum speed above desired idle, dashpot only) | 0x900E | 800 | 200 rpm |
| Tfctm (start delay) | 0x9010 | 3 | 3 s of Atmr1 (2.5-3 s after the crank flag clears, runs) |
| Mteisf (target multiplier) | 0x9011 | 2 | 0.0625: a 0x9CE8 cell is 6.92 mg for the engine, 0.865 mg a port |
| Mteftc (time-constant multiplier) | 0x9012 | 16 | 0.5: τ = cell · 0.104 s |
| Tfcisw (start at the target) | 0x9013 bit 0 | 1 | the film is taken to be full at the start delay |
| Meftra / Meftrd | 0x9014 / 0x9015 | 154 / 128 | 1.20 filling / 1.00 emptying |
| Tfcded (deadband) | 0x9016 | 26 | 0.102 of the target |
| Surface fuel in a fuel cut | 0x9AC2 | 128 | 1.0: held at the target |

**0x9CE8, equilibrium surface fuel, mg a port** (cell · 0.865; the whole engine is 8×). Columns °F
(°C): −30 (−34.4), 0 (−17.8), 30 (−1.1), 60 (15.6), 90 (32.2), 120 (48.9), 150 (65.6), 180 (82.2),
210 (98.9), 240 (115.6). Rows Load (air a cylinder at Load 1.0 = 755.5 mg).

| Load (air mg) | −30 | 0 | 30 | 60 | 90 | 120 | 150 | 180 | 210 | 240 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.05 (38) | 117 | 117 | 111 | 105 | 97 | 78 | 40 | 2 | 2 | 2 |
| 0.10 (76) | 127 | 127 | 121 | 114 | 106 | 86 | 45 | 3 | 3 | 3 |
| 0.20 (151) | 141 | 141 | 133 | 125 | 116 | 94 | 50 | 4 | 3 | 3 |
| 0.30 (227) | 155 | 155 | 146 | 137 | 126 | 104 | 58 | 7 | 6 | 5 |
| 0.40 (302) | 169 | 169 | 160 | 150 | 138 | 115 | 67 | 10 | 8 | 7 |
| 0.50 (378) | 184 | 184 | 174 | 164 | 151 | 128 | 80 | 16 | 11 | 8 |
| 0.60 (453) | 200 | 200 | 190 | 179 | 166 | 144 | 101 | 23 | 16 | 10 |
| 0.75 (567) | 221 | 221 | 209 | 196 | 182 | 165 | 132 | 35 | 25 | 14 |

**0x9D38, time constant**: every row the same; 24 (2.49 s) from −30 to 120 °F (−34 to 49 °C), 32
(3.32 s) at 150 °F (66 °C), 48 (4.99 s) from 180 °F (82 °C). Only the cell's whole part is used, so
between 120 and 180 °F τ steps by 0.104 s. Run tf (trace-2.md B10) measured 5.4 s against 4.99 s at
a warm idle.

Two things stand out:
- the film Ford expects of the 5.0 is nearly flat from −34 to 16 °C (105-221 mg a port with load),
  falls by half by 66 °C and is almost nothing from 82 °C (2-35 mg);
- its time constant **rises** with temperature, 2.5 s cold to 5 s warm, the opposite of S-COL96's
  measured fall (0.87 s at 30 °C to 0.57 s at 80 °C). Warm, the film it compensates is 2-35 mg a
  port, so the time constant moves at most a few mg/s; INFERENCE: Ford's warm τ is a smoothing
  choice on a negligible film, not a measured film time constant. Below 49 °C, where the film is
  large, the module's τ is 2.49 s.

### 1.3 What the module does at a cold start (FACT, runs `a9l-module-*`)

`eec-bench` key start from a soak, the engine plant on this branch (main's film, no saturation term),
the module's RAM read every 0.1 s (0.25 s warm). Times are from the soak's start; the key turns at
0.3 s. Scripts `a9l_module_log_gen.py` and `a9l_module_log_parse.py`.

| Run | Crank flag clears | Efflg1 sets (Atmr1 3) | Aisf set to | Load there | After: Eftr | Lambse1 at the after-start idle | Fuel a cylinder |
|---|---|---|---|---|---|---|---|
| m20, −20 °C | about 2.2 s | 5.3 s | 1620 mg (202 a port) | 0.63 | 0 to −14 mg/s | 0.26 at 2.3 s, 0.29 at 5.3 s, 0.36 at 10 s, 0.47 at 20 s | 131, 111, 92, 58 mg |
| m7, −7 °C | about 1.8 s | 4.3 s | 1350 mg (169) | 0.44 | 0 to −7 | 0.44 at 1.8 s, 0.535 at 4.3 s, 0.60 at 10 s, 0.67 at 20 s | 64, 42, 36, 30 mg |
| p0, 0 °C | | 4.2 s | 1260 mg (158) | 0.39 | 0 to −7 | 0.63, 0.66, 0.71 | 32, 29, 25 mg |
| p20, 20 °C | | 4.2 s | 1059 mg (132) | 0.29 | 0 to −7 | 0.74, 0.75, 0.79 | 20, 19, 17 mg |
| p50, 50 °C (hot restart) | | | 706 mg (88) | 0.19 | 0 | 0.77 | 12.9 mg |
| p70, 70 °C | | | 277 mg (35) | 0.18 | 0 | 0.79 | 12.0 mg |
| w90, 90 °C | | | 35 mg (4.3) | 0.17 | 0 | 0.81 | 10.7 mg |

- The target at −6.2 °C, Load 0.44 is cell 194.7 by the table, 1347 mg: the module's own lookup
  agrees with §1.2 to 3 mg.
- Aeftrff stays 0 in every run. The idle gates (Refflg, Iscflg) keep the fuel term off and the
  target moves less than Tfcded: **at a cold idle the model adds no fuel at any time.** Its only
  effect on the start is the assumption at the start delay.
- The rich command is the open-loop table less the startup enrichment (a9l-tables-and-idle.md §3.1):
  at −20 °C Lambse1 0.26-0.36 asks for 3-4 times stoichiometric fuel for the first 10 s.

### 1.4 The model in the plant's terms (INFERENCE)

**Mapping.** Both laws are Aquino's: a film that relaxes with one time constant toward an
equilibrium. The plant's equilibrium is `(1 − v) · ṁ · tau` a port; the module's is a mass from
its table. The module is the inverse of the plant's law: it injects the desired flow plus the film's
rate of change. Put that flow into an x-tau film (dM/dt = X ṁ_inj − M / tau) and the film moves as
dM/dt = (X tau ṁ_des − M) / (tau (1 − X)): its target is X tau ṁ and its time constant is
tau (1 − X), not tau. (The RUTH trace, §3, made this point; the first draft of this section used
tau = τ_module, which overstates X.) So, with the holdup `H = M_eq,port / ṁ_port` (seconds of the
port's fuel flow) and `R = H / τ_module`:

  `X = 1 − v = R / (1 + R)`,  `tau = τ_module · (1 + R)`.

The laws are not one-to-one: the module's M_eq does not scale with the fuel flow, so the v it implies
depends on the operating point (rpm and enrichment). The defensible points are the module's own:
its after-start and warm-up idle, read from the runs above (`a9l_implied_v_tau.py`). ṁ_port is the
fuel a cylinder × rpm / 120.

| Run, time | ECT °C | rpm | Fuel a cyl, mg | ṁ_port mg/s | M_eq a port, mg | τ_module s | H s | **v / tau implied** | main v / tau | main film, mg (× module) | held v / tau | held film, mg (× module) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| m20, 5.4 s | −18.9 | 623 | 111.4 | 578 | 202 | 2.49 | 0.35 | **0.88 / 2.84** | 0.082 / 6.00 | 3185 (15.7) | 0.193 / 4.44 | 2073 (10.2) |
| m20, 10.3 s | −17.5 | 604 | 91.9 | 463 | 205 | 2.49 | 0.44 | **0.85 / 2.94** | 0.085 / 6.00 | 2539 (12.4) | 0.198 / 4.44 | 1648 (8.0) |
| m20, 20.3 s | −14.3 | 785 | 58.4 | 382 | 192 | 2.49 | 0.50 | **0.83 / 2.99** | 0.093 / 5.83 | 2020 (10.5) | 0.211 / 4.38 | 1321 (6.9) |
| m7, 4.3 s | −6.2 | 840 | 42.4 | 297 | 169 | 2.49 | 0.57 | **0.81 / 3.06** | 0.134 / 4.17 | 1073 (6.4) | 0.272 / 3.74 | 809 (4.8) |
| m7, 10.3 s | −4.4 | 866 | 36.2 | 261 | 168 | 2.49 | 0.64 | **0.80 / 3.14** | 0.143 / 3.89 | 871 (5.2) | 0.285 / 3.60 | 672 (4.0) |
| m7, 20.3 s | −1.7 | 842 | 29.5 | 207 | 161 | 2.49 | 0.78 | **0.76 / 3.27** | 0.157 / 3.47 | 605 (3.8) | 0.305 / 3.38 | 487 (3.0) |
| p0, 10.2 s | 2.3 | 884 | 29.1 | 214 | 157 | 2.49 | 0.73 | **0.77 / 3.22** | 0.177 / 3.02 | 533 (3.4) | 0.335 / 3.06 | 437 (2.8) |
| p20, 10.2 s | 22.1 | 1071 | 18.9 | 169 | 132 | 2.49 | 0.78 | **0.76 / 3.28** | 0.250 / 1.48 | 188 (1.4) | 0.482 / 1.49 | 130 (1.0) |
| p50, 10 s | 51.1 | 817 | 12.9 | 88 | 88 | 2.60 | 1.00 | **0.72 / 3.60** | 0.339 / 0.62 | 36 (0.4) | same as main | |
| p70, 10 s | 71.0 | 829 | 12.0 | 83 | 35 | 3.84 | 0.42 | **0.90 / 4.26** | 0.434 / 0.53 | 25 (0.7) | | |
| w90, 10 s | 90.7 | 753 | 10.7 | 67 | 4.3 | 4.99 | 0.06 | **0.99 / 5.05** | 0.470 / 0.57 | 20 (4.7) | | |

(Plant values read at the run's coolant from the engine file's curves; film = the plant's
equilibrium `(1 − v) · ṁ · tau` at the module's own flow.)

What it says (INFERENCE on the FACT rows):
- **Below 25 °C the module expects a far smaller film than the plant holds**: at −20 °C the plant's
  film settles 12-16 times the module's (main) or 7-10 times (held refit); at −7 °C 4-6 (main) or 3-5
  (held); at 0 °C about 3; at 20 °C the held refit agrees (1.0-1.2) and main is 1.4.
- In seconds of flow: the module's holdup H is 0.35-0.8 s from −20 to 20 °C; the plant's (1 − v) tau
  is 5.5 s (main) and 3.6 s (held) at −20 °C, 3.7 and 2.8 s at −7 °C.
- **Its time constant is shorter cold**: the plant-equivalent tau is 2.8-3.0 s at −20 °C
  (τ_module 2.49 s) against 6.0 (main) and 4.44 s (held), and 3.1-3.3 s at −7 °C against 3.5-4.2
  and 3.4-3.7 s.
- From 50 to 70 °C the module expects more film than S-COL96's curve gives (2.4 and 1.4 times); from
  82 °C it expects almost none (0.2 times). The warm plant values are S-COL96's measurements on a
  1.8 L Zetec head; the module's warm film is too small for its own fuel term to matter (§1.2).
- Read as a v(T) for the plant at the module's idles: **v ≈ 0.83-0.88 and tau ≈ 2.9 s at
  −20 °C, v 0.76-0.81 and tau 3.1-3.3 s at −7 °C, v 0.77 / 3.2 s at 0 °C, v 0.76 / 3.3 s at
  20 °C**. That is 3-10 times the v of either plant curve below 0 °C. v falls a little as the
  enrichment comes off (−7 °C: 0.81 at 4 s, 0.76 at 20 s), because M_eq is fixed while the fuel
  flow falls.

### 1.5 The crank and after-start fuel as a check (INFERENCE on FACT runs)

Runs `a9l-m7-main.tsv` and `a9l-m20-main.tsv` (`cold_start_log`, this branch, times from the key):
each port gets one injection a PIP while the module cranks, 35.6 mg at −7 °C and 61.5 mg at −20 °C
(0x987A, cranking pulse against ECT), so a port's charge carries up to 8 pulses: 285 mg at −7 °C into
530-550 mg of air, 505 mg at −20 °C into 540-580 mg. After the crank flag clears the module asks for
λ 0.44-0.55 at −7 °C (39-64 mg a cylinder) and λ 0.26-0.29 at −20 °C (105-131 mg).

The module's model applied to those deliveries, per port and event (`a9l_module_film_check.py`: the
Aquino form with X = M_eq / (ṁ · τ) from §1.2 at each event's load and flow, τ 2.49 s, dry ports at
the key):
- **The film can hold at most M_eq, 170-220 mg a port.** It takes 80-100 mg of the first crank
  charges and then about 5 % of each. Everything else the module delivers reaches the cylinder.
- So the mixture reaching the cylinder in the module's own model is λ 0.11-0.16 in the crank charges
  at −7 °C and λ 0.08 at −20 °C; λ 0.53-0.64 at −7 °C and 0.27-0.29 at −20 °C after start. Summed to
  4 s at −7 °C: 10.2 g of fuel against 53.7 g of air, λ 0.36.
- **For the start Ford calibrated to work, most of that fuel must not burn.** The burned share s
  that puts the charge at λ_burn is λ_cylinder / λ_burn:

| Phase | λ reaching the cylinder (module's model) | s for λ_burn 0.6 / 0.9 / 1.6 | Non-burning share at λ_burn 0.9 | Sources for the same temperature |
|---|---|---|---|---|
| Crank, −7 °C | 0.11-0.16 | 0.22 / 0.15 / 0.08 | 0.85 | first-cycle delivery under 10 % cold (S-LAN04, Ma p. 17 puts it at about −5 °C) |
| Crank, −20 °C | 0.08 | 0.13 / 0.09 / 0.05 | 0.91 | Ma's first-cycle burned share 0.033-0.048 at −20 °C (flagged by its author) |
| After start, −7 °C | 0.53-0.64 | 0.9 / 0.62 / 0.35 | 0.38 | UFF20 between Ma's 0.37-0.44 at −15 °C and 0.63-0.67 at 10 °C; DAR's unaccounted 33-45 % at −15 °C on an EEC-IV strategy |
| After start, −20 °C | 0.27-0.29 | 0.47 / 0.31 / 0.18 | 0.69 | Ma's UFF20 0.35-0.36 at −20 °C (loss 0.64) |

- **The check holds**: Ford's crank and after-start fuel give a burnable mixture if, and only if,
  85-90 % of the crank fuel and 40 % (−7 °C) to 70 % (−20 °C) of the after-start fuel does not burn
  and does not come back as film. The figures it needs are the cold-start literature's (Ma, Lang,
  DAR), which the module never states but its enrichment carries. The λ_burn Ford aimed at is not in
  the ROM (UNKNOWN); 0.6 to 1.6 is the plant's burnable band, 0.9 its peak.
- **What the plant does instead.** Main burns the crank charges at λ 0.58-0.7 and the after-start at
  λ 0.9-1.4 (−7 °C) because its film stores the excess: 530-600 mg a port at crank exit, 777 at 4 s
  (6.2 g for the engine against the module's 1.1-1.35 g), returned later. At −20 °C main stores
  1.9 g a port by 5 s and burns λ 0.65-0.9. The held refit takes 47 % of each crank charge to its
  sink (§6.9 there) and its film is 300 mg at crank exit, still filling: λ 1.2 after start at −7 °C.
  Both plants put the crank excess into the film the module says is small, and the held one then
  has to fill that large film from the after-start pulses.
- The module's model says the after-start charges get all of the commanded fuel (the film is full),
  so the plant's lean phase (§6.9 there) is a film the module does not believe in. With the module's
  film, and the held branch's steady losses, a 45 mg after-start pulse at −7 °C into 320 mg of air
  would burn about 38 mg (saturation 9 %, then u 0.26 on the 11 mg the full film passes on): λ 0.58,
  rich and burnable (arithmetic; not run, because §1.6 shows the crank needs a loss first).

### 1.6 EXPERIMENT: the module's film alone in the plant

A temporary copy of `ford-302-ho-1989.toml` with `fuel_vapour_share` 0.82, 0.74, 0.71, 0.69 at −20,
−7, 0, 20 °C and `fuel_film_tau` 2.49 s from −20 to 20 °C (the first draft's mapping, tau = τ_module;
the corrected mapping of §1.4 gives a v 0.03-0.07 higher, so the flood below would be worse) (main's curves from 30 °C, u unchanged),
run with `cold_start_log … ford-302-ho-1989-exp-module-film` and deleted after. Logs
`a9l-m7-exp-module-film.tsv`, `a9l-m20-exp-module-film.tsv`.

- **FACT (runs):** neither starts in 6 s. Once the crank charges carry their full eight pulses,
  at −7 °C they take 219-261 mg of vapour into 545-551 mg of air, λ 0.14-0.17, and at −20 °C
  315-468 mg into 580 mg, λ 0.08-0.13; mixture efficiency 0. The first charges burn (λ 1.45 at
  −7 °C, 0.39 at −20 °C) and nothing after. The engine cranks
  at 121 rpm (89 at −20 °C) to the end of the log.
- So the module's film cannot go into the plant on its own. In the plant's law the share `v` both
  skips the film and burns; in the module's model the share that skips the film is large and most of
  it does not burn (§1.5). The plant has no path for fuel that reaches the cylinder directly and
  does not burn: `u` acts only on the film's outflow, and the held branch's saturation removes 9-14 %
  of a running pulse and 47 % of a −7 °C crank charge, not the 85-90 % the check needs at crank.

### 1.7 What A9L implies (INFERENCE)

1. **The 5.0's returning wall film is small and fairly fast in Ford's estimate**: 105-221 mg a port
   below 16 °C (with load), τ_module 2.49 s (2.8-3.3 s as a plant tau), full by 3 s after start.
   The plant's cold film is 3-16 times larger at the module's own idle flows and slower (3.4-6.0 s).
2. **Most of the 5.0's cold fuel is a loss that does not return in the start's time window**:
   85-90 % at crank, 40-70 % after start. That is the role the held branch's non-returning sink
   plays, at a larger share, and it agrees with Ma p. 49 (the excess is "stored temporally …
   not in the time window of interest") and `stored-fuel-return.md`'s recommendation not to build a
   return.
3. The disagreement is not a straight-line artefact between −15 and 25 °C only: at −20 °C, where
   Ma's traces exist, the plant's film is 8-16 times the module's. Ma's engine is an I-4 of unknown
   size; the 5.0's module is Ford's calibration of the 5.0.

### 1.8 Still UNKNOWN (A9L)

- The burned λ Ford aimed at after a cold start (the ROM gives the command, not the target burn).
- Whether Ford's M_eq is the port film alone or port plus cylinder-wall film that returns within
  seconds; the model has one store.
- Whether Ford's warm time constant (5 s at 82 °C and above) is a measured film property; the film
  it acts on there is 2-35 mg a port.
- How the module's model behaves above the idle: the fuel term only acts off idle (Refflg clear,
  Iscflg ≤ 0), and no drive-away run was logged here.

## 2. EXIT (ABAR0, the BOB 2.9 24V, 8065)

Image `research/09-calibrations/ABAR0/roms/EXIT.bin`, ledger `research/09-calibrations/ABAR0/ledger.toml`, engine files
`ford-cosworth-bob-2.9-24v.toml` and `-vis-switch`. Addresses are `bank:addr`. RAM below 0x2000 is unbanked, and a word
access to an odd register n is RAM 0x100 + (n − 1): R21 = 0x0120, R25 = 0x0124, R27 = 0x0126, R2D = 0x012C,
R7D/R7F = 0x017C/0x017E. The earlier trace is `research/05-hardware-io/abar0-definition/trace/p05.md` §4. This section
closes its film-unit blocker and corrects which table pair is the filling one and which the emptying one.

Runs (eec-bench, read-only except where marked, logs and scripts in `module-film-models/`, `exit_*`):
- **exit-m7**, **exit-m20**: cold-soaked key start at −7 and −20 °C (`exit_gen_start.py`, the `cold_start_log` start:
  ambient and engine at the temperature, key held until it runs). On this branch (no B4) both stall, rich, at 1.6 s
  and 2.0 s. They are used for the crank and underspeed fuel only.
- **exit-0**, **exit-20**: the same start at 0 and 20 °C. Both run, and the film model is read at idle for 12 s.
- **exit-88**: hot restart at 88 °C, warm idle.
- **exit-tip**: EXPERIMENT (a dyno condition, labelled): 88 °C, dyno held at 2000 rpm, throttle 8 → 35 → 8 %, read every
  20 ms. Nothing is poked.
- From the held branch (not merged): `exit-cold-stall/exit-m7-b4.tsv` and `exit-m7-base.tsv` (B4 and before), read
  with `git show`.

### 2.1 The model (FACT, code and runs)

EXIT carries a whole-engine wall-film model with a separate filling and emptying time constant. The film is moved once
per PIP, and the compensating fuel goes into each injection.

| Piece | Where | What it does |
|---|---|---|
| Enable | 8:5A71-8:5AB5 | Underspeed (0x00DD bit 2) clears the timer 0x16CB. Below 1:2506 = 1 s on that timer, the transient term 0x017C:0x017E is zeroed and the per-PIP model is off (0x0067 bit 5 clear). So the model is off through crank, underspeed and the first second after underspeed. |
| Initial film | 8:5A9B-8:5AB1 | On the first pass after the delay, the film 0x1108:0x110A is set to the steady film when 1:2505 ≠ 0. EXIT has 1, so **the module assumes the film is already full** when the model comes on. |
| Idle | 8:5AD6-8:5B0D | With 1:2500 = 1, whenever the idle state byte 0x0281 > 0 the film is **held at its target** and the term is zeroed. Runs exit-0 and exit-20: film = target and rate 0 throughout the idle. |
| Decel cut | 8:5ABF-8:5AD4 | Film = 1:2501/128 (= 1.0) × the steady film. The term is zeroed. |
| Steady film | 8:5BB3-8:5BFE | 0x0126 = 1:2C1C[row 1:2B7C(load), col 1:2B70(ECT)] × 1:2504 (3) × 2 × 1:2BC4(rpm)/65536. Load 0x01A4 = air per intake 0x0120 × 32768 / 1:24BC (5541 = 0.599 g, a full cylinder). |
| Anticipation | 1:7907-1:792C, 8:5B22-8:5B2F | Target' 0x0128 = 0x0126 + (0x0120 − 0x012A) × 0x012E >> 16, where 0x012E = 1:2BC4(rpm) × 1:2B9C(ECT). This is the change of the charge since the background pass. |
| Time constant | 8:5B3C-8:5B78 | 0x0124 = cell × 1:2503 (7) × rpm curve >> 16, in 1/256 s. When the target is at or above the film (filling), 1:2C6C with 1:2BFC(rpm). When the target is below the film (emptying), 1:2CBC with 1:2BDC(rpm). Gains 1:2D0C (filling) and 1:2D5C (emptying). |
| Rate | 1:793E-1:795A | 0x029E = (target' − film) × 256 / 0x0124, signed: film counts a second. |
| Film | 1:799E-1:79D6 | Film += rate × PIP period (0x00AE, 5.333 µs ticks) × 0xB2F4 >> 17. That is gap × period/τ, so **dM/dt = (M_target − M)/τ**, integrated per PIP. |
| Fuel | 1:7963-1:799B, 1:717C-1:71CE | Transient term = rate × gain 0x012C << 4, where 0x012C = gain cell × 0xB2F4 × PIP period / 2^22. It is added to f/a × air before the << 4 that makes the injection mass (2^-25 lb). So each injection gets cell/64 × the film's change over one PIP. The term is dropped when its middle word is at or below 1:24FE (23). |

**Correction to the ledger and p05 (FACT).**
- At 8:5B46, `cmpw R26,[R92+8a]; jnc 5b56` keeps the default pair 1:2CBC / 1:2D5C (and 1:2BDC) when the target is
  below the film, and takes 1:2C6C / 1:2D0C (and 1:2BFC) otherwise. p05 and the ledger had them the other way round.
- Run exit-tip: 0x0124 = 28 (0.109 s = 16 × 7 × 0.25 / 256) while the rate is positive after the tip-in, and at
  steady idle. It is 36 (0.141 s = 70 × 7 × 0.075 / 256) while the rate is negative after the tip-out.
- The ledger names are fixed.

**Mass unit (INFERENCE, strong; was p05 Blocker 1).**
- By the code, the fuel added per injection is 512 fuel counts per film count × gain/64. The fuel count is 2^-25 lb:
  the slopes and pulse were checked against the HSO (`r1-air-charge.md`).
- Run exit-tip (FACT): the fuel added over the tip-in sums to +130 mg against the film's 0 → 132 mg rise. Over the
  tip-out it is −127 mg against the 132 → 7 mg fall.
- So with every gain cell at 64, the compensating fuel equals the film's change when a film count is 2^-16 lb
  (6.92 mg). That equality is what a wall-film compensator means. GUFB's sibling model uses the same 2^-16 lb unit.
- The film is the **whole engine's**. The term goes to each injection (one per PIP), and the film integrates over
  every PIP.
- p05 called 200 mg "implausible". At 2600 rpm and load 0.72 that is 33 mg a port, inside the plant's own warm film at
  that point.
- What would confirm it is a gain cell other than 64 in another calibration of this code, or Ford documentation.

### 2.2 The calibration in SI (FACT bytes; SI by §2.1, INFERENCE for the mass unit)

Axes: the columns are ECT −30, 3.3, 36.7, 70, 98.7, 127.3, 156, 174, 192, 210 °F (−34.4, −15.9, 2.6, 21.1, 37.1, 52.9,
68.9, 78.9, 88.9, 98.9 °C). The rows are load 0.2, 0.3, 0.4, 0.5, 0.625, 0.75, 0.875, 1.0.

- **Steady film 1:2C1C** is the same pattern in every column: about 285 × (load − 0.2) cells in the cold columns
  (228 at load 1.0). It is identical from −34 to +3 °C (−30 to 37 °F), 0.82 of that at 21 °C, 0.56 at 53 °C, 0.28 at
  69-79 °C and 0.17 at 89-99 °C. Row 0 (load 0.2) is 0.
- **rpm factor 1:2BC4 × 1:2504 × 2**: 0.75 at or below 800 rpm, 0.90 at 1000, 1.2 at 3000, 1.8 from 5000 rpm. A cell is
  therefore 5.2 mg (engine) at idle speed and 8.3 mg at 3000 rpm.
- **Filling τ, 1:2C6C** = 35, 33, 32, 49, 43, 40, 24, 19, 16, 16, × 7 × 1:2BFC: 0.75 at 0 rpm, 0.5 at 800, 0.4375 at
  850-900, 0.375 at 950, 0.25 from 1000 rpm.
- **Emptying τ, 1:2CBC** = 205, 208, 204, 230, 165, 138, 118, 80, 70, 67, × 7 × 1:2BDC: 0.375 at or below 800 rpm, 0.25
  at 900, 0.15 at 1000, 0.125 at 1100, 0.075 from 1200 rpm.
- All rows are equal.
- **Gains** 1:2D0C and 1:2D5C: 64 = 1.0 everywhere.
- **Scalars**: 1:2500 = 1 (held in idle), 1:2501 = 128, 1:2503 = 7, 1:2504 = 3, 1:2505 = 1 (start full), 1:2506 = 1 s,
  1:2508 = 0, 1:24FE = 23.

| ECT °C | Film, engine, mg (load 0.35, 900 rpm) | a port | τ fill s (900 rpm) | τ empty s (900 rpm) | a port at load 0.6, 2000 rpm | τ fill / empty s at 2000 rpm |
|---|---|---|---|---|---|---|
| −34.4 | 246 | 40.9 | 0.42 | 1.40 | 131 | 0.24 / 0.42 |
| −15.9 | 243 | 40.4 | 0.40 | 1.42 | 130 | 0.23 / 0.43 |
| 2.6 | 220 | 36.6 | 0.38 | 1.39 | 118 | 0.22 / 0.42 |
| 21.1 | 203 | 33.8 | 0.59 | 1.57 | 108 | 0.34 / 0.47 |
| 52.9 | 154 | 25.7 | 0.48 | 0.94 | 74 | 0.27 / 0.28 |
| 68.9 | 69 | 11.4 | 0.29 | 0.81 | 37 | 0.16 / 0.24 |
| 88.9 | 43 | 7.1 | 0.19 | 0.48 | 22 | 0.11 / 0.14 |

These come from `exit_model.py`. It reproduces the runs: 0x0126 = 221 mg at 0 °C, 865 rpm, load 0.36 (exit-0); 118 mg at
20 °C, 1090 rpm, load 0.28 (exit-20); 0 at warm idle, load 0.18 (exit-88). 0x0124 = 0.383 s at 0 °C idle (exit-0).

### 2.3 Mapping to the plant's v and τ (INFERENCE)

- The plant's law is film' = (1 − v) ṁ − film/τ, with equilibrium (1 − v) ṁ τ a port. EXIT's law is
  dM/dt = (M_eq − M)/τ_dir, where M_eq comes from the table and does not depend on the injected flow.
- EXIT's model is a compensator: it injects the film's change, the inverse of an x-tau film. The plant's film fed with
  that fuel moves with time constant τ (1 − X) toward X τ ṁ (§1.4). So, with R = M_eq,port / (ṁ_port τ_fill) at the
  module's own operating point, 1 − v = X = R / (1 + R) and τ = τ_fill (1 + R). (The fork's first draft took
  1 − v = R and τ = τ_fill; the table below is corrected.)
- They cannot agree on emptying too, because EXIT empties 2-5 times slower than it fills. The v column with τ_empty is
  given for reference.
- ṁ_port is the injected mass a cycle × rpm/120:
  - exit-0 and exit-20: from the module's 0x0366;
  - −7 °C: the held B4 run's injected mass at its idle, 3-5 s (40 mg, 880 rpm, 205 mg air);
  - −20 °C: the same operating point, because no −20 °C idle run exists on this branch (INFERENCE).

| Point | M_eq a port, mg | τ fill s | ṁ a port, mg/s | **module v / τ (τ fill)** | v (τ empty) | main v / τ | held v / τ | plant film a port at equilibrium, main / held, mg | ratio to the module |
|---|---|---|---|---|---|---|---|---|---|
| −20 °C idle, 880 rpm | 37.7 | 0.40 | 293 | **0.76 / 0.53** | 0.93 | 0.08 / 6.0 | 0.189 / 4.44 | 1617 / 1055 | 43× / 28× |
| −7 °C idle, 880 rpm | 35.9 | 0.39 | 293 | **0.76 / 0.51** | 0.93 | 0.13 / 4.3 | 0.266 / 3.80 | 1096 / 817 | 31× / 23× |
| 0 °C idle, 865 rpm, 2.5-4.5 s | 38.0 | 0.38 | 234 | **0.70 / 0.54** | 0.91 | 0.165 / 3.2 | 0.318 / 3.25 | 625 / 519 | 16× / 14× |
| 20 °C idle, 1090 rpm, 2.5-4.5 s | 19.6 | 0.33 | 168 | **0.74 / 0.45** | 0.87 | 0.25 / 1.65 | 0.467 / 1.66 | 208 / 149 | 11× / 7.6× |
| 88 °C, 2000 rpm, load 0.62 | 23.1 | 0.109 | 455 | **0.68 / 0.16** | 0.74 | 0.827 / 0.40* | same | 31 | 1.4× |
| 88 °C warm idle, load 0.18 | 0 | (0.19) | 57 | **1.0** (no film) | 1.0 | 0.827 / 0.80 | same | 8 | – |

\* The BOB file's τ is held in engine cycles above 1000 rpm: 0.80 s × 1000/2000.

Readings (INFERENCE unless marked):
- **Warm, off idle, the module and the BOB file agree on the film's size.** The equilibrium mass (the product
  (1 − v) τ ṁ) is 23 mg a port in the module against 31 mg in the plant. The plant splits it differently: small X,
  long τ (0.17, 0.40 s) against the module's 0.32, 0.16 s. The module says there is no film at warm idle below load 0.2.
- **Cold, the module's film is 7-43 times smaller than the plant's.**
  - The module's film is about 36-41 mg a port at the after-start idle load from −34 to +3 °C, and it fills in about
    0.4 s.
  - The plant's (Ma 2005 refit or not) is 0.5-1.6 g a port, filling over 3-6 s.
  - EXIT's cold cells look extrapolated, not measured. They are flat from −30 to 37 °F, and every column is exactly
    linear in (load − 0.2).
  - The model is off where a cold start is decided: crank, underspeed, the first second after it, and any idle.
  - So Ford never relied on these cells being the physical cold film. What would confirm this is the same table in
    another BOB / 2.9 calibration, or a cold port-film measurement on the engine.
- The module v of 0.68-0.76 is not one number against temperature. At fixed M_eq it falls as the after-start enrichment
  decays: at 0 °C, 0.70 at 3 s and 0.63 at 11.5 s, as the injected mass falls from 32 to 21 mg. A single v(T) cannot
  carry this model.

### 2.4 Crank and after-start fuel check

Facts from runs exit-m7 / exit-m20 (module words) and the held logs (plant):

| | −7 °C | −20 °C |
|---|---|---|
| Crank injection (0x0366), one per PIP | 517-530 mg, from the 2nd crank injection on | 775 mg |
| Air per intake at crank | 470-479 mg | 479 mg |
| λ injected | 0.061 | 0.042 |
| Underspeed after crank exit (λ cmd 0x016C) | 280-293 mg, λ 0.12 | 247-372 mg, λ 0.10 |
| Idle after underspeed, held B4 run | 39-40 mg into 205 mg air (λ injected 0.35) | – |
| 0 °C idle, exit-0, λ cmd | 0.41-0.47 at 1.5-4.5 s, 0.64 at 11.5 s | |

- **What Ford's crank fuel implies (INFERENCE).**
  - For a crank charge to burn on the plant's mixture law (λ 0.5-1.6, best near 0.9), the share of the crank shot that
    reaches the charge as vapour must be 474/(14.64 λ × 517) = **0.04-0.125 at −7 °C** (0.07 at λ 0.9).
  - At −20 °C it must be **0.027-0.084** (0.046 at λ 0.9).
  - That is Ma's measured first-cycle share, 0.027-0.065 at −15 to −25 °C (`film-sources.md` §6.2).
- **What the module's own film model would give (INFERENCE).**
  - The film can hold at most M_eq ≈ 124 mg a port at −7 °C and 130 mg at −20 °C (crank load 0.79, rpm factor 0.75).
  - At crank speed τ_fill is 0.61-0.63 s, so it takes about 79 mg in the first cycle.
  - Everything else would reach the charge: λ ≈ 474 / (14.64 × (517 − 79)) = **0.074 at −7 °C** and **0.047 at −20 °C**.
    That cannot burn.
  - The module's film model therefore cannot account for its own crank fuel, and Ford switches it off through crank and
    underspeed (FACT, 8:5A71). The crank calibration assumes a cold first-cycle delivery loss that the film model does
    not carry.
- **The plant (FACT, held logs).**
  - Before B4, the crank charges at −7 °C burned 74-98 mg of 517-530 mg (share 0.14-0.18, λ 0.32-0.43). The engine
    stalled rich, as exit-m7 does on this branch.
  - With B4 (Ma's saturation), they burn 52-59 mg (share 0.10, λ 0.54-0.79) and the engine runs.
  - **B4's crank delivery is inside the window Ford's crank fuel implies. Before B4 it was not.**
- **After start (INFERENCE).**
  - At idle the module's film is held at its target, so the module expects no film transient. By its model the film
    (about 38 mg a port) is full well before idle, because the crank and underspeed fuel delivered many times that.
  - Its command is λ 0.35 (−7 °C, on the plant's air) and 0.41-0.47 (0 °C, its own air). To burn near λ 0.9-1.0,
    about half the fuel must not burn. On the plant, at 0 °C, the steady loss is (1 − v) u ≈ 0.19 (main) or
    0.11 + 0.08 saturation (held), so the plant burns it at λ 0.52-0.58 (exit-0: 0.52).
  - With the module's smaller film the held −7 °C idle would be slightly richer, about λ 0.50 against 0.55-0.58. EXIT's
    after-start richness is not a film effect. It stays with the air-charge open item in `exit-cold-stall.md` §6.3.

### 2.5 Recommendation for the BOB engine files (INFERENCE)

1. **Warm (from about 60 °C).** EXIT confirms the BOB file's warm film size: 23 against 31 mg a port at 88 °C, 2000 rpm.
   If one figure is to change, the module's time constant is 2-4 times shorter than the file's 0.80 s (at 1000 rpm)
   with a larger X. Keeping the equilibrium mass and taking τ ≈ 0.2 s at 1000 rpm with v ≈ 0.5 would follow the
   module (corrected mapping: v ≈ 0.68 and τ ≈ 0.16 s at 2000 rpm, about 0.3 s at 1000 rpm in the file's cycle
   scaling). It is a small effect warm, and not needed for any current blocker.
2. **Cold (below about 25 °C).** Do not move the BOB's cold v and τ to the module's values (v 0.70-0.76, τ 0.45-0.54 s).
   - The module's cold cells are not evidence of the physical cold film (§2.3).
   - The module's model is off through crank, underspeed and idle.
   - With v 0.76 the plant's one v would also apply to the crank shot. With B4's saturation (U(517) ≈ 187 mg used at
     γ ≈ 330 mg) the crank charge would take about 142 mg: λ ≈ 0.23, a rich stall again.
   - The crank check supports keeping B4's low first-cycle delivery for EXIT.
3. **The plant needs two things the single (v, τ) law does not have.** EXIT's own model treats the crank and the
   running film separately (off at crank; full at enable; filling τ shorter than emptying τ), and Ford's crank fuel
   implies a cold first-cycle share of 0.03-0.1. Ma's saturation term already gives the first.
   - The second is a running film whose equilibrium is a mass set by load and coolant, not by the injected flow.
   - If engine files are to carry a module's film, the defensible generic form is that law: M_eq(T, load, rpm),
     τ_fill(T, rpm), τ_empty(T, rpm).
   - EXIT's numbers give its warm part. Its cold part is UNKNOWN for the BOB.

### 2.6 Still UNKNOWN

- That the gain cell 64 means 1.0, so the film count is 2^-16 lb. It is INFERENCE from the compensator's definition and
  the sibling model; no calibration of this code with another gain was read.
- Whether EXIT's cold film cells were measured or extrapolated (§2.3).
- 1:2B9C (film change per charge change against ECT): its unit is not settled, though its role is traced (anticipation,
  0x012E = 914 at q3).
- A small residual: in exit-tip the film stopped at 1 count (7 mg) above a zero target, with rate 0, from 11.9 s. The
  cause is not traced (perhaps the 8:5B46 comparison or the deadband on the rate path).
- The module's operating point at −20 °C idle on a running plant: this branch stalls at −20 °C. The −7 °C point was
  used.
- The module's air per intake against the plant's air at the cold idle (the open item of `exit-cold-stall.md` §6.3).

Ledger changes (ABAR0):
- `table.t_2c1c`: scale 2 × 2^-16 lb a cell, unit g, with a note on the SI values in this calibration.
- `table.t_2c6c` / `t_2cbc`, `table.t_2d0c` / `t_2d5c`, `function.f_2bdc` / `f_2bfc`: filling and emptying corrected,
  with run evidence.
- `ram.r_110a`, `r_0126`: 2^-16 lb (g). `ram.r_029e`: g/s.
- New `ram.r_0124` (Fuel film time constant, 1/256 s), `r_0128` (Fuel film target, anticipated, g) and `r_017e`
  (Transient fuel per injection, 2^-21 lb).
- `scalar.s_2654` (rate limit) in g/s.
- `p05.md` §4 and Blocker 1 annotated.


## 3. RUTH (ATAFF, Duratec 2.5 V6, 8065)

Image `research/09-calibrations/ATAFF/roms/RUTH.bin`; engine file `ford-duratec-2.5-24v-v6.toml`.
Listings by `research/05-hardware-io/ataff-definition/tools/ruthdis.py` over `eec-dis`; runs by
`eec-bench` scripts made by `module-film-models/ruth_gen_start.py` (key start from a soak, the
module's RAM read every 50 ms) and `ruth_gen_step.py` (dyno throttle step, read every 10 ms),
parsed by `ruth_parse.py`; plant-side logs by `examples/cold_start_log.rs` (crank flag 0x5F).
Everything below is on this branch's plant (main's film curves). The runs only read RAM and drive
the plant's controls (key, dyno, throttle): labelled EXPERIMENT logs, nothing written to the module.

| Run | What | Log |
|---|---|---|
| ruth-m7, ruth-t-20, ruth-t0, ruth-t20 | key start from a soak at -7, -20, 0, 20 degC, 12 s | `ruth-m7.tsv`, `ruth-t-20.tsv`, `ruth-t0.tsv`, `ruth-t20.tsv` |
| ruth-t88 | hot restart at 88 degC in 20 degC air, 12 s | `ruth-t88.tsv` |
| ruth-s88, ruth-s-7, ruth-s20, ruth-s-20 | started at the temperature, 8 s idle, dyno 1500 rpm at 6 % throttle, step to 20 % | `ruth-s88.tsv`, `ruth-s-7.tsv`, `ruth-s20.tsv`, `ruth-s-20.tsv` |
| ruth-m7-plant, ruth-t-20-plant | `cold_start_log` per intake event, -7 and -20 degC | `ruth-m7-plant.tsv`, `ruth-t-20-plant.tsv` |

The step runs asked for `warmup 0`; the coolant still rose (-7 to -4.5, -20 to -16.4, 20 to 22 degC
by the step). The temperatures below are the ones logged.

### 3.1 The model (FACT, code, confirmed by runs)

RUTH has a Ford surface-fuel compensator of the same family as A9L's (`Aisf`), built per PIP.

**Background, task 46 (8:58DA, 8:5928-8:5B48).**
- Target 0x13B2:0x13B4 (32 bits) = cell(1:2840) x 2^17 x (1:27AF / 4) x (R41 / 128) x
  cell(1:29D0) / 128 x fn 1:2828(RPM) / 16384 (8:5AC5-8:5B48, normalised by two `norm`s). R41 is
  0x80 on the first pass and the high byte of 0x15C2 (the intake-runner multiplier, 1.0 closed,
  1.5 open, r15-imrc-air.md) after it. Here 1:27AF = 4, 1:29D0 all 128, 1:2828 flat 16384, so
  **target = cell x 2^17** (run ruth-m7: target / 2^17 = 140-185 at coolant byte 10-11, load
  0.27-0.53, the cells at that column and row).
- Then x (1 - 1:27AC x 0x111A / 2^23), the share of the fuel from the canister purge (0x111A =
  purge fuel / injection fuel x 65536, 9:8851-9:886D); 1:27AC = 0, no reduction (8:59F4-8:5A14).
- Axes: columns fn 1:27B8 of the coolant byte Rc5 (2 degF a count): -30, 0, 30, 60, 80, 100, 120,
  150, 180, 210 degF. Rows fn 1:27C4 of the load 0x1314 (air charge / 1:3004, 0.5194 g = 1.0): 0.1
  to 0.8 in 0.1 steps.
- Constants per pass: time-constant divisors 0x13C6 = round(cell 1:2890) x 1:27AE >> 2 (filling)
  and 0x13C8 from 1:28E0 (emptying), 1:27AE = 14; gains 0x13BE = round(cell 1:2930) x H / 64 and
  0x13C0 from 1:2980, H = [1:8586] x PIP period >> 16 = 45812 x period / 65536; air-change gain
  0x13C2 = fn 1:2800(ECT) x fn 1:2828 / 65536.

**Per PIP, 0:35F7-0:3712**, called from the PIP handler 0:28D5 (0:2AFB, 0:2C4F) while R61 bit 5 is set:
- target' = target + (air charge 0x019A - its value at the background pass 0x13BA) x 0x13C2
  (0:35FD-0:3637): the target follows the air at once.
- rate 0x02CC = (target' - film) / 256 / divisor, the divisor by sign (0:3642-0:368B).
- film 0x1204:0x1206 += rate x ([1:8586] x period >> 17) (0:36D4-0:3712). With the 187500 Hz tick
  (r3-fuel-scaling.md section 3), 45812 / 65536 x ticks = seconds x 2^17, so the film moves
  rate x 2^16 counts a second: **d film / dt = (target - film) / tau_m, tau_m = divisor / 256 s =
  cell x 14 / 1024 s**. Run ruth-s88 (88 degC, 1500 rpm step): divisor 133, rate about 100, film
  +5.8e6 counts a second against 6.6e6 predicted at rate 100 (the rate falls inside the window).
- adder 0x033A:0x033C = rate x gain x 16, zeroed unless its size is above 1:2A00 x 4096 (0:3691-0:36D0).
  Run ruth-s88: rate 104, gain 709, adder 1179776 = 104 x 709 x 16 exactly; gain 709 = cell 26 x H / 64
  with H for a 13.33 ms PIP (1500 rpm, three PIPs a revolution).
- The fuel per injection = fuel word x air charge + adder - purge, << 4, high word -> 0x0304 in
  2^-25 lb (0:3713-0:3780; r3-fuel-scaling.md). So the adder is in 2^-37 lb (3.300 ng). Run
  ruth-s88: 0x0304 33.13 mg against 29.26 mg from air 354.7 mg at commanded lambda 0.828, the
  difference 3.87 mg = 1179776 x 3.300 ng.
- **Per PIP the fuel added is cell / 2 times the film's change over that PIP** (adder / film step =
  (cell x H / 4) / (H / 2)). One injector fires each PIP (r3-fuel-scaling.md section 1), so over a
  cycle every port's injection carries one sixth of the film's change: the film is the whole
  engine's, and the fuel injected to move it by D is cell / 2 x D x 2^-37 lb.

**When it runs (8:5928-8:59E9):**
- Off, with film, rate and adder cleared, until the 1 s timer 0x17BF reaches 1:27B1 = **5 s**; the
  timer is cleared while the underspeed flag R5F bit 2 is set (8:5929-8:593E). Run ruth-m7: first
  fire 0.67 s, out of underspeed by about 1.3 s, model on at 6.35 s.
- At the first pass, 1:27B0 = 1: **the film is set to the target** (8:5956-8:5987). The module
  takes the film as full when its model starts, as A9L does with Tfcisw.
- Decel fuel cut (Rc3 bit 7): film = 1:27AD / 128 x target = target, model off (8:5995-8:59AC).
- Closed throttle (Rca bit 7) in the decel mode (0x0286 negative, 1:27B2 = 1), or in closed-loop
  idle (0x0286 above 0) with RPM less than 1:27B6 = 50 rpm above the desired idle: film = target,
  model off (8:59AE-8:59DE). In every key-start run the model stayed held through the cold idle
  (R61 bit 5 clear at 920-1700 rpm, 6-12 s). RUTH's transient fuel acts only off idle.
- 1:27B4 = 0 scales a first-pulse advance from the target (8:5A27-8:5A3B -> 0x03CE); off here.

### 3.2 The calibration in SI (FACT values; mass scale INFERENCE)

Mass scale: a target cell is 2^17 counts of 2^-37 lb = **0.4326 mg** of film for the engine at unit
gain; the fuel the module injects to fill it from empty is that times the gain (cell / 2). The gain
cells are 21-57 and 10-39, so the gain is never near 1: the table and the gain only make a mass
together. What the module puts into or takes out of the port walls is target x gain, and that
product is the module's film below (INFERENCE: the reading under which the compensator conserves
the fuel; §3.4 gives the other reading).

| ECT | tau_m fill, load <= 0.4 (s) | tau_m fill, load >= 0.5 (s) | tau_m empty (s) | gain fill | gain empty | target at unit gain, load 0.3 / 0.6 (mg, engine) | module's film at load 0.3 / 0.6 (mg a port, fill gain) | the same, empty gain |
|---|---|---|---|---|---|---|---|---|
| -30 °F (-34 °C) | 0.96 | 1.07 | 1.71 | 26.0 | 19.5 | 68 / 93 | 294 / 401 | 221 / 301 |
| 0 °F (-18 °C) | 0.66 | 0.88 | 1.41 | 25.0 | 17.5 | 68 / 93 | 283 / 386 | 198 / 270 |
| 30 °F (-1 °C) | 0.62 | 0.77 | 1.26 | 24.0 | 15.0 | 60 / 80 | 239 / 320 | 149 / 200 |
| 60 °F (16 °C) | 0.44 | 0.55 | 1.07 | 28.5 | 14.5 | 49 / 74 | 232 / 351 | 118 / 179 |
| 80 °F (27 °C) | 0.42 | 0.52 | 1.05 | 27.0 | 11.0 | 42 / 68 | 189 / 306 | 77 / 125 |
| 100 °F (38 °C) | 0.40 | 0.49 | 1.03 | 26.0 | 10.0 | 30 / 58 | 129 / 253 | 50 / 97 |
| 120 °F (49 °C) | 0.42 | 0.55 | 1.09 | 21.0 | 8.5 | 23 / 52 | 82 / 182 | 33 / 74 |
| 150 °F (66 °C) | 0.44 | 0.60 | 1.03 | 16.0 | 8.0 | 15 / 36 | 39 / 97 | 20 / 48 |
| 180 °F (82 °C) | 0.41 | 0.57 | 0.83 | 14.5 | 7.5 | 13 / 25 | 31 / 60 | 16 / 31 |
| 210 °F (99 °C) | 0.30 | 0.44 | 0.70 | 10.5 | 5.0 | 11 / 17 | 19 / 30 | 9 / 14 |

- Time constants: cell x 0.01367 s. The film fills in 0.3-1.1 s and empties in 0.7-1.7 s, longest
  cold; the gain rows (time since start) are all equal.
- Scalars: start delay 5 s; film at equilibrium at the start (1); cut hold 1.0; idle band 50 rpm;
  adder minimum 34 x 2^-25 lb = 0.46 mg an injection; purge reduction 0; time-constant multiplier
  14 (0.0137 s a cell); target multiplier 1.0.
- Air-change gain fn 1:2800: Y / 4 target counts per air count, Y x 2^-17 g of film (unit gain) per
  g of air: 0.131 at 0 degF and below, 0.051 at 60, 0.019 at 120, 0.005 at 180 degF and above.

### 3.3 What it implies for the plant (INFERENCE)

**The mapping.** For an x-tau port film, dM/dt = X m_inj - M / tau, the charge gets m_inj - dM/dt.
A compensator that injects m_inj = m_want + dM/dt makes the charge m_want, and then
dM/dt (1 - X) = X m_want - M / tau, i.e. dM/dt = (M_eq - M) / (tau (1 - X)) with M_eq = X m_want tau.
That is RUTH's law with **tau_m = tau (1 - X)** and its film M (target x gain). So, per port,
R = M_eq / (m_dot tau_m), **X = R / (1 + R), v = 1 - X, tau = tau_m (1 + R)**, where m_dot is the
port's fuel flow (fuel per injection x rpm / 120). The module's film is a function of load and
coolant, not of fuel flow, so v and tau depend on the operating point. (This also applies to
A9L's Aisf: tau_m there is tau (1 - X), not tau; §1.4 uses it.)

At the module's own operating points (fuel per injection 0x0304, rpm and target from the runs;
fill time constant; idle points are the 6-12 s mean of the key-start runs, the model held there
but its target computed):

| Point | Coolant | Module film, fill / empty gain (mg a port) | tau_m (s) | v fill / empty gain | tau fill / empty gain (s) | Main v / tau (s) | Held v / tau (s) | Plant film at the point, main / held (mg a port) |
|---|---|---|---|---|---|---|---|---|
| -20 soak, idle 1237 rpm, 39.8 mg | -17.6 | 355 / 248 | 0.83 | 0.49 / 0.58 | 1.69 / 1.43 | 0.085 / 4.85 | 0.197 / 3.59 | 1821 / 1182 |
| -7 soak, idle 1217 rpm, 22.2 mg | -5.4 | 282 / 178 | 0.68 | 0.35 / 0.46 | 1.93 / 1.47 | 0.138 / 3.33 | 0.278 / 3.02 | 646 / 491 |
| 0 soak, idle 1186 rpm, 19.8 mg | 1.4 | 250 / 153 | 0.58 | 0.31 / 0.43 | 1.86 / 1.37 | 0.172 / 2.61 | 0.328 / 2.64 | 421 / 347 |
| 20 soak, idle 1178 rpm, 13.0 mg | 21.1 | 199 / 92 | 0.43 | 0.22 / 0.37 | 2.00 / 1.16 | 0.25 / 1.33 | 0.475 / 1.33 | 127 / 89 |
| warm idle 818 rpm, 6.6 mg | 88.5 | 15.5 / 7.7 | 0.38 | 0.53 / 0.69 | 0.73 / 0.55 | 0.827 / 0.79 | 0.827 / 0.79 | 6 / 6 |
| dyno 1500 rpm, load 0.94, 71 mg | -16.0 | 452 / 316 | 0.88 | 0.63 / 0.71 | 1.38 / 1.23 | 0.088 / 4.0 | 0.203 / 2.96 | 3238 / 2095 |
| dyno 1500 rpm, load 0.88, 56 mg | -4.3 | 408 / 263 | 0.79 | 0.58 / 0.68 | 1.38 / 1.17 | 0.144 / 2.58 | 0.286 / 2.39 | 1549 / 1196 |
| dyno 1500 rpm, load 0.80, 41 mg | 22.0 | 420 / 191 | 0.53 | 0.39 / 0.59 | 1.36 / 0.91 | 0.25 / 0.99 | 0.482 / 1.0 | 380 / 264 |
| dyno 1500 rpm, load 0.78, 36 mg | 89.0 | 66 / 33 | 0.52 | 0.78 / 0.88 | 0.67 / 0.59 | 0.828 / 0.52 | 0.828 / 0.52 | 41 / 41 |

(`ruth_implied_v_tau.py`; plant tau is the file's held in cycles above 1000 rpm.)

- **Cold, the module's film is 2-7 times smaller than the plant's**, on both curves: at the -7 degC
  idle 180-280 mg a port against 646 (main) and 491 (held); at -18 degC 250-355 against 1821 and 1182.
  The module's v at -20 to 0 degC is 0.31-0.58 (main 0.085-0.17, held 0.20-0.33) and its tau
  1.4-1.9 s (main 2.6-4.9 s, held 2.6-3.6 s).
- **At 20 degC** the module's v is 0.22-0.37 at idle and 0.39-0.59 at load, tau 0.9-2.0 s; the main
  curve's 0.25 / 1.33 s sits inside at idle; the held curve's 0.48 (its straight line from -15 to
  25 degC) sits at the module's load value.
- **Warm (88 degC)** the module gives v 0.53-0.69 at idle and 0.78-0.88 at load, tau 0.55-0.73 s;
  the file (r7-decel-stall.md section 4) has 0.83 and 0.52-0.79 s. The module's v falls with fuel
  flow (its film follows load only); the file's does not.
- The plant's tau is several times the module's cold. The module expects its film to settle in
  about 1.5-2 s at -7 degC; the plant's takes 3-5 s.

**The same thing on the dyno (FACT, runs; the module compensating by its own model):**

| Step 6 -> 20 % at 1500 rpm | Coolant | Commanded lambda | Plant lambda, peak | Plant lambda 1.4 s after the step |
|---|---|---|---|---|
| ruth-s88 | 89 | 0.83 | 1.23 at 0.08 s | 0.78 (back to 0.83 by 0.35 s) |
| ruth-s20 | 22 | 0.70-0.73 | 1.16 | 0.74 |
| ruth-s-7 | -4.5 | 0.58-0.68 | 1.38 | 0.97 |
| ruth-s-20 | -16.4 | 0.47-0.48 | 0.98 | 0.88 |

Warm, the module's adder and the plant's film agree within about 0.3 s. Cold, the plant runs lean of
the command for more than 1.4 s, about twice the command's lambda at -16 degC: the plant's film takes
the extra fuel the module adds for a film one third its size and keeps taking it.

### 3.4 The other reading (INFERENCE, rejected)

r7-decel-stall.md section 4 read the target as a per-port film in the fuel unit (target / 4096 over
0x0304) and took tau as the film's 63 % rise after a throttle step. That leaves out the gain, which
is 5-28 times the film change and is the only place the module's film meets the fuel; with it the
whole-engine film is target x gain / 2, one sixth of it a port. The two readings meet warm (cell / 12
= 1.2-2.4 there; the r7 warm values stay within the spread of the table above) and part cold (cell /
12 = 4 at 0 degF). r7's tau also held the target's own lag behind the air (one background pass) and
is the compensated tau_m, not tau. The file's warm values (35-100 degC) are not wrong by much, but
their basis should cite this section.

### 3.5 Crank and after-start fuel (check)

**What the module delivers (FACT, runs ruth-m7, ruth-t-20 and the plant logs).**
- Crank: one pulse a PIP into every port's draw window: 42.7 mg a pulse at -7 degC, 65.3 mg at
  -20 degC, six a cycle, so 256 and 391 mg a port a cycle against 385 and 405 mg of air
  (delivered lambda 0.10 and 0.071).
- After start: 0x0304 35-37 mg at -7 degC (commanded lambda 0.38, air 190-210 mg) and 62-92 mg at
  -20 degC (0.21-0.31, 272-281 mg) for 2-4 s; the command rises to 0.62 and 0.46 by 12 s.
- The film model is off until 5 s after underspeed, and starts with the film full.

**What the module's own model expects (INFERENCE; `ruth_module_mixture.py`, port 0).** The module's
equations from a dry port (film toward its target with tau_m, charge = injected - film change, no
loss: the module has no unburned share), on the fuel and air the plant logged:

| Cycle | -7 degC, module lambda (fill / empty gain) | plant lambda | -20 degC, module lambda (fill / empty) | plant lambda |
|---|---|---|---|---|
| first fuelled draw | no fuel (film takes it) | 4.53 | no fuel | 5.03 |
| 2 | 0.27 / 0.16 | 0.58 | 0.13 / 0.10 | 0.62 |
| 3 | 0.10 / 0.10 | 0.54 | 0.08 / 0.07 | 0.60 |
| 4-6 | 0.25-0.40 / 0.23-0.37 | 0.87-1.09 | 0.12-0.21 | 0.83-1.07 |
| 1.5-3 s | 0.33-0.42 | 0.62-0.79 | 0.20-0.27 | 0.65-0.93 |

- By the module's own film alone, the crank and after-start fuel give lambda 0.1-0.4 at the
  cylinder from the second cycle to 3 s: too rich to burn (the plant's law gives nothing below 0.3
  and 0.81 at 0.5). RUTH's film model cannot account for its start fuel. Ford's start calibration
  therefore counts on most of the crank and after-start fuel not burning and not staying on the
  port wall: to burn at lambda 0.8-1.0 only 35-50 % (-7 degC) and 20-35 % (-20 degC) of the fuel the
  module sends past its own film may burn. That is a loss term (the plant's u, the held branch's
  pulse saturation), not port film.
- Once the model starts (5 s), it assumes its film is at its target, 180-280 mg a port at -7 degC.
  The plant's film then holds 780-810 mg (ruth-m7-plant at 6 s; main curves), three times the module's.
- The plant reaches lambda 0.54-1.1 in those cycles by sending 87 % (main v 0.13) of the fuel to a
  film that grows to 650-1100 mg a port by 1.5 s: it gets a burnable mixture by storing what Ford's
  calibration implies is lost. That film then drains rich (plant lambda 0.50-0.68 at the -7 degC idle
  at 6 s against a command of 0.56) and takes up extra fuel lean on every tip-in (§3.3).

### 3.6 Recommendation for the Duratec engine file (INFERENCE; not built)

1. Take v and tau below 30 degC from RUTH's own model, as the file already does above 35 degC, at the
   module's cold idle operating points: about **v 0.45 (0.35-0.58) and tau 1.6 s (1.4-1.9 s) at -20 to -7 degC; v 0.37
   (0.31-0.43) and tau 1.6 s (1.4-1.9 s) at 0 degC; v 0.3 (0.22-0.37) and tau 1.6 s (1.2-2.0 s) at
   20 degC**, the fill and empty readings
   bracketing each value. Label it INFERENCE (the module's compensator as an x-tau film; mass by
   the gain).
2. A smaller film removes the plant's own way of getting a burnable start mixture (§3.5). It must
   come with a loss term for the crank and after-start fuel, which the module's calibration
   implies (50-80 % of the fuel past the film not burning in the first seconds) and the held
   branch's pulse saturation provides in form. Changing v and tau without it would make the
   -7 and -20 degC starts flood on the plant. Prove both together with the RUTH cold-start test and
   the tip-in steps above (the plant's lambda following the command within about 0.5 s).
3. Re-cite the warm values (35-100 degC) to §3.3 (whole-engine film x gain, tau = tau_m (1 + R)):
   the numbers stand within the table's spread, the basis in r7 section 4 does not.
4. Hold v and tau in seconds (not cycles) below 1000 rpm as now: the module's model is in seconds
   (the PIP period scales both the film step and the gain).

### 3.7 Still UNKNOWN

- Which gain is the film's mass: the fill gain (1.3-2.6 times the empty one) or the empty gain. The
  module adds more fuel filling than it takes back draining; the excess may be its own loss term.
  A tip-in and tip-out on a real Duratec with a fast lambda sensor would settle it.
- The 187500 Hz tick (and so seconds in tau_m) rests on r3-fuel-scaling.md section 3 (INFERENCE,
  strong); the 2^-37 lb unit of the adder on the same anchor.
- 8:5B93 (the first-pulse advance from the target) not followed; off in this calibration.
- The plant's RUTH hunts at a cold idle (920-1700 rpm at -7 degC, 6-12 s) in every key-start run;
  not traced here.
- Whether the module's after-start loss is in the cylinder, crevices, oil or the exhaust: the module
  cannot say. stored-fuel-return.md lists the measurements.


## 4. Recommendation for the engine files (INFERENCE; nothing built)

1. **Do not change any engine file's v or tau on its own.** All three modules imply a smaller, faster
   cold film, and all three imply a non-returning loss of most of the cold crank and after-start fuel.
   The plant's law carries the loss only on the film's outflow (`u`) and, on the held branch, in the
   pulse-mass saturation (9-14 % of a running pulse, 47 % of a −7 °C crank charge). A module's v
   without a larger loss floods the crank (§1.6; EXIT §2.5 item 2; RUTH §3.6 item 2).
2. **The plant change the modules point to is generic and has two parts**, to be planned and proved
   as one step:
   - a cold loss on the fuel that reaches the cylinder (the direct share and the film's outflow
     alike), sized from the sources (Ma's first-cycle shares and UFF20, DAR's unaccounted fuel,
     `stored-fuel-return.md`) and cross-checked against each module's commanded λ (§1.5, §2.4, §3.5),
     or the held saturation term refitted to carry that share; and
   - the film below about 25 °C from the engine's own module: the 5.0 v ≈ 0.85 / tau ≈ 2.9 s at
     −20 °C, 0.80 / 3.1 s at −7 °C, 0.77 / 3.2 s at 0 °C, 0.76 / 3.3 s at 20 °C; the Duratec v ≈ 0.45 /
     1.6 s at −20 to −7 °C, 0.37 at 0 °C, 0.3 at 20 °C (§3.6); the BOB's cold cells look extrapolated
     (flat from −34 to +3 °C, exactly linear in load) and are not a basis for its cold film (§2.5).
   Each file's `src` would cite the module (bank:addr and runs here) and label the mapping INFERENCE.
3. **Proofs** for that step: A9L, EXIT, RUTH and FTE1 start from −7 and −20 °C soaks with each
   module's own sync gap and commands unchanged; the after-start burned λ inside the plant's burnable
   band; RUTH's dyno tip-in λ follows the command within about 0.5 s cold (§3.3); every run at or
   above 30 °C bit-identical or within the warm film's present spread.
4. **Warm (above about 60 °C)** the modules and the files roughly agree on the film's size (EXIT 23
   against 31 mg a port at 88 °C; RUTH inside the file's spread; A9L expects almost none). Re-cite
   RUTH's warm values to §3.3; leave the 5.0's and the BOB's S-COL96 warm curves.
5. **For the held B4 build**: the A9L stall at −7 and −20 °C is the plant's film being 3-10 times the
   5.0's module estimate while the crank excess goes to the sink. Re-fitting v and tau to Ma's I-4
   between −15 and 25 °C does not close it; the module evidence says the film should be smaller and
   the loss larger. That is the next step to plan, not a constant to tune.

## 5. Still UNKNOWN

- The burned λ each module aims at after a cold start; the ROMs give commands, not targets.
- Whether each module's equilibrium mass is the port film alone or port plus a fast cylinder film.
- Which gain carries the film's mass where filling and emptying differ (A9L 1.20 / 1.00, RUTH
  fill 1.3-2.6 times empty, EXIT 1.0 / 1.0).
- EXIT: whether its cold cells were measured; the unit of 1:2B9C; its −20 °C idle point (it stalls
  there on this branch).
- RUTH: the 187500 Hz tick behind its seconds and its 2⁻³⁷ lb adder (INFERENCE, strong).
- A9L: whether Ford's warm 5 s time constant is a measured film property.
- For every engine: a measured cold port film or burned-against-injected trace on that engine
  (`stored-fuel-return.md` §6 lists the measurements).



## 6. Build B5: the module films and the cold loss in the plant (2026-12-01)

> **Held off main (owner, 2026-12-01).** The plant code and engine-file values this section describes are on branch `worktree-agent-a2181282392c835ee (B5)`, not on main: they start EXIT, RUTH and FTE1 cold but leave the 5.0 (A9L) stalling at -7 and -20 °C (`bob-plant-models.md` answers 10-14). The findings and runs here stand as evidence.


The owner's answer 13 (`bob-plant-models.md`): one generic step, (1) a cold loss on all the fuel
reaching the cylinder and (2) each engine's cold port film from its own module where the trace
supports it. Built on `ledgers-complete` with build B4 merged (branch `worktree-agent-a5f1f3f4a7aea60cc`).

### 6.1 The mechanism chosen, and why (INFERENCE on FACT fits)

Three placements of the cold loss were fitted to Ma's printed traces (cycles 3 on, as B4's refit) with
each engine's module film fixed and u 0, the loss's one parameter free
(`exit-cold-stall/refit_gamma_b5_law.py`, output `refit_gamma_b5.txt`):

| Placement | A9L film: gamma or L at -25 / -20 / -15 °C, rms mg | RUTH film | Ma's first two cycles (measured 13-46 mg) |
|---|---|---|---|
| Saturation on the delivery (B4's place) | 57 / 65 / 77 mg; 1.8 / 1.9 / 3.2 | 71 / 90 / 99 mg; 2.7 / 2.9 / 5.4 | 24-41 mg |
| **Saturation on the charge** (what reaches the cylinder) | **51 / 56 / 67 mg; 2.0 / 1.8 / 3.1** | **51 / 57 / 65 mg; 1.9 / 1.8 / 3.8** | 32-43 mg |
| Ma's gamma (500/500/400 mg) on the delivery with a constant share L lost at the cylinder (Eq. 2.18's UFF20) | L 0.71 / 0.67 / 0.62; 9.3 / 7.1 / 8.6 | L 0.65 / 0.59 / 0.54; 5.4 / 4.0 / 4.0 | 45-80 mg |

- **Taken: the saturation on the charge** (`fuel_pulse_saturation_on = "charge"`, a generic key): of the
  c grams reaching the cylinder in a charge (the deliveries' vapour share and the film's outflow) it burns
  U(c) = c (1 − (2/π) atan(c / γ)); the rest goes to the non-returning sink (Ma p. 49). It is the loss on
  all fuel reaching the cylinder that answer 13 asks for, in the held B4 term's form, refitted.
- Why: (a) it fits Ma's data as well as or better than either other placement with both films; (b) it
  gives **the same γ with either film** (51-57 mg at −25 to −20 °C, 65-67 at −15 °C), which the other two
  do not, so it describes Ma's burned mass and not the film split; (c) its asymptote (2/π) γ, 36 mg at
  −20 °C, is Ma's own observation that 585-882 mg first pulses burn 27-32 mg (pp. 52-54); (d) the film
  then fills from every gram injected, as all three modules assume when they set their film to its target
  at the model's start (A9L Tfcisw, RUTH 1:27B0, EXIT 1:2505): with the saturation on the delivery A9L's
  film was 15-35 mg a port at 1.6-2.2 s, against the module's 170-205 mg; on the charge it is 110-170 mg.
- A constant share (Ma's UFF20 factor) was built first and rejected: it fits Ma's traces 2-4 times worse
  with these films, over-predicts his first cycles 2-3 times, and left A9L's −20 °C crank charges at λ 0.45
  (too rich to run up against the cold friction) while its −7 °C after-start ran at λ 1.2-1.3.
- Overlap removed: in the two files the saturation carries the whole cold loss, so u is 0 below 16 °C
  (u stays the line to its 31 °C point from 16 to 30 °C so warm runs do not move: at most 0.06 of the
  outflow there). Ma's model has no u (his film conserves mass).

### 6.2 Values (all INFERENCE unless marked; each in its file's `src`)

| File | v below 30 °C | tau (s) | γ (mg) on the charge | u |
|---|---|---|---|---|
| `ford-302-ho-1989` (A9L) | 0.85 at −17.5, 0.80 at −4.4, 0.77 at 2.3, 0.76 at 22.1 °C | 2.94, 3.14, 3.22, 3.51 (3.28 s at 1071 rpm, in cycles) | 51 at −25, 56 at −20, 67 at −15, 82 at 10, 535 at 25 °C | 0 below 16 °C |
| `ford-duratec-2.5-24v-v6` (RUTH) | 0.535 at −17.6, 0.405 at −5.4, 0.37 at 1.4, 0.295 at 21.1 °C | 1.93, 2.07, 1.92, 1.86 (the mapped 1.56-1.70 s at its 1178-1237 rpm idles) | 51, 57, 65, 94, 136 | 0 below 16 °C |

- v and tau: §1.4 and §3.3's mapping (R = M_eq / (ṁ τ_m), X = R/(1+R), v = 1 − X, tau = τ_m (1+R)) at
  **the module's own after-start idle**: A9L the runs' 10 s point (604-1071 rpm, injected flow from its
  RAM); RUTH the 6-12 s mean of its key starts, v and tau the mean of the fill-gain and empty-gain
  readings. Held below the coldest point; the line to S-COL96's 0.25 / 0.87 s at 30 °C, which both files
  keep, so every value at and above 30 °C is as before.
- γ at 10 °C (no trace printed): Ma's measured UFF20 0.65 there, with the cycle-20 pulse on the line
  between his −15 and 25 °C ones (45 mg; 30-60 mg gives 49-120 mg for A9L, 49-152 for RUTH). At 25 °C one
  coarse trace that wants almost no loss (flat from about 300 mg up for A9L).
- RUTH's warm values (35-100 °C) are unchanged and re-cited to §3.3-3.4.
- The BOB (EXIT's cold cells are extrapolated, §2.3), the BOA 2.9, 4.0, 3.8 SC, YB and 4.6 keep B4's film,
  Ma's γ on the delivery and B4's u (their files say so through the unchanged `src`).

### 6.3 The modules' commands as a check (INFERENCE, arithmetic; FACT runs)

| | Crank: not burned / λ burned | After start: not burned / λ burned | Ford's calibration needs (§1.5, §3.5) |
|---|---|---|---|
| A9L −7 °C (285 mg charges, 45 mg pulses) | 92 % / 0.8 | 36 % / 0.8-1.0 | 85 % and 40 % |
| A9L −20 °C (505 mg, 111 mg) | 94 % / 1.1 | 70 % / 0.9-1.0 | 91 % and 69 % |
| RUTH −7 °C (256 mg, 36 mg) | about 0.65 burned λ | 29 % / 0.5 | 50-65 % after start |
| RUTH −20 °C (391 mg, 77 mg) | about 0.8 | 59 % / 0.5-0.75 | 65-80 % |

Runs (FACT, `cold_start_log`, logs `module-film-models/b5-*.tsv`): A9L's charges burn at λ 0.64-0.99
through crank and run-up at −7 °C, 0.88-1.21 at −20 °C, and λ 0.80-0.91 after start at both, mixture
efficiency 0.92-1.00. The lean after-start of B4 (λ 1.2-1.3, §6.9 of `exit-cold-stall.md`) is gone. RUTH
burns at λ 0.5-0.83 at −7 °C and 0.6-0.74 at −20 °C: rich, as its smaller after-start loss says.

### 6.4 Starts (FACT, runs and tests)

| Engine | −7 °C | −20 °C |
|---|---|---|
| A9L (5.0) | **stalls 1.89 s** | **stalls 2.35 s** (also stalls at 0 °C, 1.69 s; runs at 20 °C, 1104 rpm) |
| EXIT (BOB, film unchanged) | runs (914 rpm at 10 s; built-in routine passes) | runs (886 rpm at 10 s) |
| RUTH (Duratec) | runs (1215 rpm at 10 s; routine passes) | runs (1497 rpm at 10 s) |
| FTE1 (4.6, unchanged) | runs | runs (−30 to 90 °C test passes) |

**A9L: the cause (FACT, runs `b5-a9l-m7`, `b5-a9l-m20`, `b5-a9l-0`).** The mixture is right, and two
things the film and the loss do not decide stop it:
1. After the crank flare the speed falls at best mixture: at −7 °C from 906 to 730 rpm at λ 0.80-0.82
   (mixture efficiency 0.99), combustion 190-200 N·m against 205-214 N·m of loss on 300-330 mg of air a
   charge. At −20 °C it holds about 600 rpm (combustion 270-277 against 275-281 N·m).
2. A9L's sequential-sync gap (`exit-cold-stall.md` §6.5: the module's own scheduling, FACT) then gives 4-6
   successive charges 0-21 mg of new fuel (at 1.68-1.86 s at −7 °C, 2.18-2.26 s at −20 °C, 1.43-1.56 s at
   0 °C). The film, now near the module's own size (110-120 mg a port at −7 °C, 150-170 at −20 °C), returns
   6-10 mg a charge: λ 3.1-4.1, misfire, stall within 0.2 s.
- INFERENCE: Ford's own film estimate (170-205 mg a port, τ_module 2.49 s) would return at most about
  9-14 mg a charge at those speeds, so no film of the size the module believes bridges the gap. Before B4
  the 0.6-1.2 g film bridged it, a film all three modules say is not there.
- Open, and what would settle it: why the 5.0 loses speed after the flare at a mixture that burns fully
  (its cold friction at 700-900 rpm, 205-214 N·m, against the idle air A9L sets), and whether the sync gap
  happens on a real 5.0 at that point of a cold start (a scope on the injectors of a cold-soaked 5.0
  through the first 3 s) or the real engine rides through a cycle of misfires. Neither is a film or loss
  question, and nothing was tuned.

### 6.5 RUTH's cold tip-in (FACT, `module_film_starts::ruths_cold_tip_in_follows_its_command`)

From a −7 °C soak, an 8 s idle, the dyno holding 1500 rpm at 6 % throttle, then 20 %: λ peaks 1.32 and
falls to 0.95, against a command of 0.59-0.62 (the ratio settles at 1.55-1.56, the cold loss the command
carries). The ratio is back within 10 % of its settled value at **1.12 s** after the step; the band set
before the run was 1 s (the module's filling τ_m at load, 0.77-0.88 s from −1 to −18 °C, §3.2; 10 % of λ
costs under 1 % of torque on the plant's law). Main's film peaked at λ 1.38 and was 0.97 at 1.4 s (§3.3).
Cause (INFERENCE): the file's v is the module's at its idle point (0.42 at −7 °C), while at this load
the module implies 0.58-0.68 (§3.3, the dyno rows): the plant's film takes more of the tip-in than the
module compensates and gives it back over the plant's tau. A single v(T) cannot carry the module's
flow-dependent law (§2.5 item 3, §2.3). The test stays failing as the blocker; the band was not widened.

### 6.6 Tests that moved

`cargo test --release -p eec-emu --no-fail-fast`: 1460 passed, 7 failed; `-p eec-bench` and `-p eec-ui`
pass. Every failure:

| Test | On the merged B4 baseline | With B5 | Why |
|---|---|---|---|
| `engine_a9l::a9l_starts_on_combustion_from_the_key_at_minus_20` | fails (lean after-start, stall 2.47 s) | **fails**, stalls 2.35 s | §6.4: sync gap; the mixture is now λ 0.9 |
| `routines_a9l::cold_start`, `cold_start_key` | fail (−7 °C stall) | **fail**, stall 1.89 s | §6.4 |
| `key_a9l::clear_flood_at_wot_cranking`, `phase_follows_a9l_flags_through_a_cold_start` | fail (crank 161 rpm < 171 at 20 °C) | fail, same flicker | not this build's (`exit-cold-stall.md` §4.4) |
| `exit_cold_start::exit_leaves_crank_within_the_measured_run_up` | fails, 8 / 15 events (breathing build) | fails, 8 / 15 | EXIT's file is unchanged; re-checked on the breathing build's friction: leaves crank after 8 events (inside Ma's 3-8), 1000 rpm after 15 |
| `module_film_starts::ruths_cold_tip_in_follows_its_command` (new) | – | **fails**, 1.12 s against 1 s | §6.5 |

Moved and passing: `defs_files::every_engine_file_carries_mas_pulse_saturation` (A9L and RUTH carry
the refit), `every_engine_files_steady_cold_loss_is_darntons` (now the seven files that keep B4's
film; DAR's figures against the refit: A9L 31 / 28 / 9 % at −15 / 1 / 16 °C on 36 mg pulses, RUTH
32 / 26 / 20 %, against DAR's 33 / 19 / 9.5 %), `ledger_gufb::engine_config_matches_the_golden`
(golden rewritten: the 5.0's film curves and `on_charge`). New and passing:
`defs_files::module_film_engines_take_their_cold_film_from_their_module`,
`engine::tests::on_the_charge_the_cylinder_burns_a_saturated_share`,
`module_film_starts::exit_starts_from_a_minus_20_soak`, `ruth_starts_from_a_minus_20_soak`. Warm: every
value at and above 30 °C is unchanged in both files (asserted), the delivery path is bit for bit
B4's, and the `engine_natural` pins, VET1, ANY1, T4J1, ANTI, the BOA, RUTH's routines and FTE1's
−30 to 90 °C starts all pass.

### 6.7 Still open

- A9L's start at −20, −7 and 0 °C: the post-flare speed loss at best mixture and the sequential-sync
  gap (§6.4). Blocker for `a9l_starts_on_combustion_from_the_key_at_minus_20` and `routines_a9l`
  `cold_start` / `cold_start_key`.
- RUTH's tip-in: a film law with the module's M_eq(T, load) in place of one v(T) (§2.5 item 3).
  Blocker for `ruths_cold_tip_in_follows_its_command`.
- RUTH's after-start loss (29 % at −7 °C) is below what its calibration implies (50-65 %): its
  after-start runs rich (λ 0.5-0.8). Whether γ scales with the port (both fits are Ma's I-4) is UNKNOWN.
- γ between −15 and 10 °C and from 10 to 25 °C is a straight line; Ma's −10, −5 and 0 °C starts
  are not printed.
- The BOB (EXIT's cold cells extrapolated), the BOA 2.9, 4.0, 3.8 SC, YB and 4.6 have no module film
  trace and keep B4's film; all that run cold tests start.
