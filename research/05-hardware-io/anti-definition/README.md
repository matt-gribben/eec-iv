# ANTI definition: lookup census and traces

The evidence behind the definition entries in
`research/09-calibrations/GHAJ0/ledger.toml` (format:
`emulator/docs/plans/ledger-format.md`). Image: `eecanalyzer/GHAJ0/ANTI.bin`, key
`v3-39262206ff495d80`. Pin map and inputs: [`../edis-native/GHAJ0-ANTI.md`](../edis-native/GHAJ0-ANTI.md).

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reasoned, reason given),
**CONFLICT** (two traces disagree), **UNKNOWN**. Each ledger entry carries its own label,
`field_labels` and `src`.

## Status

| Item | Count |
|---|---|
| Lookups read by the census runs (137 hooked, plus the MAF curve 0xC020) | 138 |
| Gated rows read later by the open-items runs (trace-4 to trace-7, conditions or pokes) | 33 |
| Census rows with a ledger entry | 178 of 190 (139 functions, 39 tables) |
| Gated rows with an entry from the listing but never read | 7 (0xDDFA, 0xC9F2, 0xCA0E, 0xD396, 0xD1E6, 0xC43F, 0xC91C) |
| Rows with no entry (gated; gate traced, not driven) | 12 |
| Tables with an entry and no census row | 2: 0xC71F (address set by `ad3w` at 0x7B01) and 0xCCF2 (read once in a decel run) |
| Axes | 39 |
| Scalars and RAM variables (open items) | 18 scalars, 42 RAM entries |

The gated list is still a lower bound (see Rows with no entry).

The entries apply: the GHAJ0 ledger declares `definition` with `identity.name` and a
`code.sig` (EDIS E4 step S1b), so a session or the UI that opens the image serves the
definition (ledger-format §6.1). `emulator/tests/ledger_definitions.rs` checks that the image
looks up every defined table it reads with the defined column count under the part-load run
of this census. The names the UI shows are plain words; each entry's `note` keeps the ROM's
own terms ("In the ROM's terms: ...").

The spark code is VET1's (50a1cbf8) routine for routine, at shifted addresses, and much of the
fuel and idle-air code follows VET1 too. Many entry names come from the 50a1cbf8 ledger; each
`src` cites the ANTI trace and, where a name was borrowed, the VET1 entry. The boost controller
(0x7915-0x7E2E) has no VET1 counterpart.

## Files

| File | What it holds |
|---|---|
| `census.tsv` | One row per lookup target. Read rows: address, kind, layout, conditions that read it, return addresses, lookup stub, base register and offset, read count, stores after the call, hint, batch, and `entry` (the ledger entry). Rows with an empty `entry` give an `undefined_reason`. |
| `trace-1.md` | Batch 1, spark and ignition (44 rows): base spark A and B, spark limit and its adders, ceiling, MBT, torque terms, N/V weights, the 0xCB82 air accumulator. |
| `trace-2.md` | Batch 2, fuel and transient (46 rows): the boost controller, TP-load and air terms, after-start and cranking fuel, MAF, thermistor and injector offset. |
| `trace-3.md` | Batch 3, idle, boost and other (48 rows): open-loop λ, transient fuel, BP terms, idle air into Rb0, load-threshold flags. Its row and column sources are swapped; trace-7 §1 corrects them. |
| `trace-4.md` | Open items 1, boost loop and HSI2: what HSI2 measures and where BP comes from, the closed loop and its gains, the overboost fuel cut, Re6.4, the Rb0 pin, 0xC902, the gated boost and knock lookups, the HSO 4 table 0xC20A. |
| `trace-5.md` | Open items 2, spark and load inputs: 0x0216 (EGR), 0x0538, 0x031E, 0x0260, 0x0528, 0x052F, 0x042E, Rbe; the gates R24.0, R60.7, Rda.2, R27.3, R27.0; 0xDAC2, 0xD302; the boost axis; 0xD5B8, 0xD802; the background lists (§8). |
| `trace-6.md` | Open items 3, fuel and transient consumers: the timer table 0xBA73, the EGO switch-rate test, HSO 9, R2C.1, the open-loop entry flags, transient fuel, the injection angle 0x0304 (0xC223), 0xCD5A, the cranking names and the 0x5149 software restart. |
| `trace-7.md` | Open items 4, census gaps: the batch-3 row and column swap and breakpoints, the KAM adaptive caller, the post-start standstill latch, and the gated rows with their gates. |
| `probes/*.jsonl` | eec-bench request scripts. `koeo`, `crank`, `idle`, `part`, `wot`, `decel` and `cold` are the census runs; `idle-stop` checks why reads stop at idle with no VSS. `b1-ab1`, `b1-ab2`, `b2-ab` and `b2-ab2` are the batch pokes and sweeps the traces cite. `g1-*` to `g4-*` are the open-items runs of trace-4 to trace-7; `g1v-*`, `g2v-*`, `g3v-*` and `g4v-*` are the second-pass checks. |
| `probes/*.py` | `gen.py` writes the run scripts; `merge.py` and `census.py` build the census; `stubs.py` and `inl.py` decode the inline lookup arguments; `vars.py` and `idle-var.py` find the RAM inputs and the idle gate; `gated.py` is the static scan behind `gated.tsv`. `b1-gen.py`, `b2-ab_gen.py` and `b3-ab3.py` make the batch pokes (batch 3 runs eec-bench directly, so it has no `.jsonl`); `b2-fdis.py` and `b3-sdis.py` are listing helpers; `b2-dump.py` and `b3-dump.py` dump reference pairs; `b1-mkdef.py`, `b2-mk.py` and `b3-gen3.py` wrote the entry drafts. |
| `profile-trace.md` | The engine profile (the ledger's `[signals]` to `[phase]`): the static trace, corrected by the runs of its section 11. |
| `runs/`, `tools/` | The profile's run logs and the scripts that take them (`tools/runs.sh` re-takes every log). |
| `probes/gated.tsv` | The static scan of lookups no run read: kind, address, call sites. |
| `probes/g*.py`, `probes/v3_*.py`, `probes/*.sh` | Generators and helpers of the open-items runs: `g1-gen.py`, `g1gen.py`, `g1v-gen.py`, `g1v-gen2.py`; `g2-lib.py`, `g2v-mk*.py`, `g2v-gen.py`; `g3_mk.py`, `g3-mk.py`, `v3_*.py`; `g4lib.py`, `g4vlib.py` and the `g4-*.py` / `g4v-*.py` drivers. Listing helpers: `g1-lst.py`, `g3-list.py`, `g3-annot.py`, `g4full.py`, `g4dis.py`; timer table decoder `g3-timers.py`. The single-step scripts `g3v-hsi5d`, `g3v-hsi5e` and `g3v-hsi5f` were too large to keep; `v3_hsi5d.py`, `v3_hsi5e.py` and `v3_hsi5f.py` write them. |

Paths in the traces that name `b1/`, `b2/`, `b3/`, `ab*.out`, `L*.txt`, `dump.txt`, `*.lst`, `*.ann`
or `*.txt` are the scratch workspace of the runs. Only the files above were kept. The run outputs
(`*.out`) were not kept. Absolute paths in the scripts were made relative to the repo root; some
generators write their scripts and outputs into the current directory, so run them from a scratch
folder and pass the bench and ROM paths as the scripts expect.

## How the census was made

- Seven conditions on a stock `eec-bench` with no plant (the bench plant refuses ANTI): KOEO,
  crank (200 rpm), idle (900 rpm), part load (2500 rpm), WOT (4500 rpm), decel and a cold start.
  `probes/gen.py` gives the inputs (A/D counts, PIP rate, VSS frequency). Every run drives HSI2
  at 100 Hz, without which ANTI does not fuel (GHAJ0-ANTI.md §4).
- Each run calls `undefined` before and after its condition. A lookup belongs to a condition
  when its read count rose between the two calls.
- `lookup_details` gave the return addresses and the inline arguments of each call.
- The rows were split into three batches by calling code. Each batch was traced in the listing
  (`eec-dis`) and checked by A/B pokes.
- The open items left by the batches were traced in four groups (trace-4 to trace-7). A second
  pass re-ran the main claims of each group; each trace ends with its verdicts.
- **Caveat for idle reads.** Every census run held ad11 at 512 counts, below 559: a self-test
  request (profile-trace.md section 0.1). So the module ran KOEO at key-on, and about 6.2 s after
  the engine started with road speed 0x04EF at or below [0xCFB8] = 4 it entered KOER (R2a.5, A9L's
  Self_test bit; first entered here as a "post-start standstill latch"), whose background list
  0x226A skips the spark block, EGR and the Rda.2/crank routine 0x80BF (trace-5 §8, trace-7 §5). The
  census runs with no HSI5 wave therefore read stale spark words, 0x050C and 0x042E at idle after
  that point. Starting HSI5 later ended KOER with its exit reboot 0x5149, which clears RAM
  0x0016-0x0691 and passes through crank mode again (trace-6 §2); that is where the part and decel
  runs got their cranking reads.

## Rows with no entry

| `undefined_reason` | Rows |
|---|---|
| Gated: not read by any run; gate traced in trace-7 §6-§7, flag setter not traced back to an input | 12: 0xDDB2, 0xC0A6, 0xCA38, 0xC8B2, 0xC8BE, 0xC190, 0xC182, 0xC19A, 0xDA28, 0xCD96, 0xC4B4, 0xC490 |

The 40 gated rows that now have entries carry `trace-4`, `trace-5` or `trace-7` in `batch`. Their
`read` and `conditions` columns still describe the census runs.

The gated list is a lower bound. The scan (`probes/gated.py`) finds long calls to the function
stubs and calls to the table stubs that follow an `ad3w`; it misses short calls to the function
stubs and table calls whose address is set earlier than that `ad3w`. `gated.tsv` has one line per
call site no run returned from, so it also lists unread call sites of lookups that were read
(marked `ADDR-SEEN`). Table 0xC71F (the WOT boost duty table of the first seconds of boost,
address set by `ad3w` at 0x7B01) is in neither the census nor the gated list; it has the entry
`table.boost_duty_wot`. So does 0xCCF2 (`table.tf_tau_rise`), read once in a trace-7 decel run.

0xC020 (`function.maf`) is read by an inline search at 0x8B8B, not a hooked stub, so
`undefined` never lists it. Its row says so in `hint`.

## Census hints the traces replaced

The `hint` column is the census's first guess and is left as written. Where a trace found
otherwise, the trace wins:

| Hint | Trace finding | Label |
|---|---|---|
| 0xD7C4, 0xD80C: input word 0x0336, read as VPWR (its high byte 0x0337 is VPWR) | RPM / road speed (N/V), a gear indicator: 102, 51, 25 at HSI5 55, 110, 220 Hz; 255 with no VSS (trace-1) | FACT |
| 0xD2B6: input RAM 0x04EF, role not given | Road speed: 49, 98, 197 at HSI5 55, 110, 220 Hz; 0 with no VSS (trace-1) | FACT |
| 0xD854: cold-only read, a cold spark term | Read only when RPM is high for the road speed (standing or near it); the cold run had no VSS. Cells 240 sit above the 220 cap (trace-1) | FACT |
| 0xCB82: batched with spark (batch spark-and-ignition) | Feeds an accumulator at 0x04B8; entered as group "air" (trace-1) | FACT |
| Inputs "RAM 0x0014, 0x0018, 0x001C, 0x0030, 0x003C, 0x003E, 0x0042" | Scratch registers loaded just before each call; the real input per site is in trace-2 §0 and trace-3 §0 | FACT |
| HSI2 is BP | HSI2 is a frequency MAP sensor; BP 0x0757 is its key-on, engine-stopped sample (Conflicts) | FACT |
| 0xC20A: in the HSO 6/7 output routine, a boost/wastegate or ISC candidate | An ECT switch-on table for HSO 4 (load x RPM), gated by 0xC1CD = 2 and Re9.2 (trace-4 §7) | FACT |
| 0xD3D2, 0xD3AE, 0xD3A2: read in the first 10 s at 900 rpm, then not at stationary warm idle | The stop is KOER (R2a.5), entered because the census held ad11 in the self-test band; 0xD3D2 and 0xD3AE set the HSO 9 delay and width (trace-6 §1, trace-7 §5) | FACT |

## Conflicts

Both conflicts the batches left are settled. One new disagreement, on when 0xCB82 is read, is
under Open items.

| Question | Batch 2 (trace-2 §B) | Batch 3 (trace-3 §4) and earlier docs | Settled by |
|---|---|---|---|
| What drives HSO 6 | Boost duty 0x02E0, through HSO table 0x5422 (ch6), or 0x5432 (ch7) when Re6.4 | Rb0, the idle-air (ISC) duty (census hint, INFERENCE): ruled out | Run `probes/hso6.jsonl`: ch6 at 51.0 %, 0x02E0 = 16712 (51.0 %), Rb0 19968. Closed-loop runs (trace-4 §2) match 0x02E0 / 32768 at every point. Re6.4 is set only when byte 0xD878 = 14 (13 here) and moves the duty to HSO 7 (trace-4 §4, run). Rb0 drives the DUCE DCO0 width 0x0942 = Rb0 x 1736 / 32768 (trace-4 §5, run); that DCO0 is the ISC valve is INFERENCE from the HWREF pin name. FACT |
| What HSI2 measures | Boost (MAP): the measured value 0x02F0 of the pressure loop | BP (GHAJ0-ANTI.md §4, A9L's BP handler shape) | Both views were half right: HSI2 is one frequency MAP sensor (byte 0xC4D8 = 1). Running, it is the measured value of the boost loop. At key-on with the engine stopped, the code samples it (0x7ECE) and latches 0x041C << 2 into BP word 0x0756, so BP 0x0757 = 0x02F8 / 64 (runs at 140-157 Hz). The sample needs the key on for 5 s before the engine turns; a start sooner, a sample out of range (the census's 100 Hz) or an unstable first period leaves the default [0xD048] = 239, which is why 0x0757 never moved in the census (trace-4 §1, §10; trace-7 §6). FACT. The 1/512 inHg scale and the sensor part are INFERENCE |

## Turbo and engine clues

None of the entries bounds the displacement. The vehicle cells in the ledger are unchanged.

| Clue | Value | Label |
|---|---|---|
| Spark RPM axes | Run to 6700 rpm (VET1 stops at 5000) | FACT (bytes) |
| Spark load axes | Run to 55706 counts; the boost run reached 53451. At VET1's 32768 = 1.0 the top rows are about 1.7: boost | INFERENCE |
| Spark limit 0xD5CC | Falls to 0-8° in the top load rows; at boost it set the final spark to 7.7°. Knock or boost limit | FACT (run); role INFERENCE |
| 0xD586 | 2° off the spark limit when BP 0x0757 < 208 counts (26 inHg on the 1/8 inHg reading) | FACT (bytes); altitude role INFERENCE |
| Open-loop λ 0x032E | 25344 at WOT, about λ 0.77 at 32768 = 1.0: rich, as a turbo engine runs | INFERENCE |
| HSI2 | A frequency MAP sensor: 115 Hz = 5 inHg abs to 255 Hz = 84 inHg abs on the 1/512 inHg reading; sea level about 154 Hz | FACT (code, runs); scale INFERENCE |
| Boost controller 0x7915-0x7E2E | Target 0x02E4 = 0xC5E0 (TP x RPM) x knock, ECT, ACT, BP and 0x02EA terms; PI loop (P 0xC4FC, I 0xC4F2) to duty 0x02E0 on HSO 6; base duty 0xC71F for the first ~8 s of WOT boost, then 0xC64E | FACT (code, pokes); wastegate INFERENCE |
| Boost target | WOT target 52220 = 59.5 inHg abs, about 1 bar boost; part throttle 45.1 inHg abs | Arithmetic FACT; inHg scale INFERENCE |
| Fixed duty | 16712 (51 %) while the error is above 5734: every census run, because 100 Hz on HSI2 is below the 0xD2D2 range. Part throttle closes from 160 Hz, WOT from 190 Hz | FACT (run) |
| Overboost | Above 0xC584 (24576) at WOT the code logs fault 0x43; with the error below -4260 and the fault count past 250 it cuts fuel (Reb.6 -> Rae.0 -> Re5.2, from 236 Hz in the runs). Load above 0xD302(RPM) logs fault 0x0A and turns the boost loop off (R92.7) | FACT (code, runs); overboost name INFERENCE |
| EGR | The desired-EGR multiplier byte 0xD894 = 0: no EGR, as a turbo YB has no EGR valve | FACT (byte, runs); EGR name INFERENCE |
| Knock | HSI1 knock input off (0xD35F = 0) and its ECT window empty (0xD352 = 127) | FACT (bytes, runs) |
| N/V weights | 0x0336 weights the spark adder 0xD7D6 and the torque term: both depend on gear and are zero in neutral | FACT (curve bytes) |

These are also in the ledger's `[catalogue] notes`.

## How to rerun

From the repo root, with a release build of `eec-bench`:

```sh
B=emulator/target/release/eec-bench
ROM=research/09-calibrations/GHAJ0/roms/ANTI.bin
$B --ledgers research/09-calibrations $ROM --script research/05-hardware-io/anti-definition/probes/idle.jsonl
```

Each census script ends with `undefined`. Send `{"cmd":"ledger"}` to see the entries loaded.

- To see the boost loop work, drive HSI2 at 160-220 Hz instead of 100 Hz.
- To get a BP sample, leave HSI2 off at reset, turn it on (about 154 Hz for sea level) after a
  few milliseconds, and keep PIP off for 5 s. Whether the bench accepts the sample depends on the
  wave's phase (trace-4 §10).
- To keep the normal background list at idle, drive HSI5 (VSS) from key-on, or before the 6 s
  mark (trace-5 §8).

## Open items

What is left, and why:

- **Capability.** The ledger declares every capability but DCL: the engine profile is in
  `profile-trace.md`.
- **Trouble-code numbers** of fault slots 0x0A (load limit), 0x10 and 0x21 (EGO switch rate) and
  0x43 (overboost): they need the code table, which was not traced. The EGO test entry (0x3335)
  was not driven.
- **Knock accumulator 0x03EE:** its adder is an indirect store; only the subtract (0x6C74) and the
  clear (0x6D38) are direct. That it is the HSI1 handler is INFERENCE.
- **Flags with no traced reader or writer:** what reads Rad.3 (set at 0x7FFB); what writes Re8.6
  and Re8.7 (they follow A/D 10 and A/D 11 in runs; not found in the linear listing).
- **The R2a.5 latch:** settled: it is KOER (A9L's Self_test bit), entered because the census
  held ad11 below 559 counts; R2a.6 is KOEO (profile-trace.md sections 0.2, 5 and 11).
- **KAM retention** of 0x0744/0x0756 across a key cycle: settled by `tests/ledger_anti.rs`
  (KAM 0x0694-0x07FF kept, the BP flag 0x0744.7 kept).
- **Injection angle 0x0304:** start or end of injection needs cylinder-1 sync (R2e.4), which the
  bench PIP does not give. The degree unit is INFERENCE.
- **Code reading only:** 0x0312 as the HSO 9 delay fraction; the 0xC782 integral-limit gate; the
  0xD878 = 12 output configuration; the R40 loop of trace-4 §8.
- **EGR valve feedback:** 0x022C is input word 0x0110 filtered (trace-4 §8, listing); 0x0110 is
  A/D 12 (scan table 0x53E0, profile-trace.md section 3); what 0x0742 learns was not traced. EGR
  is calibrated out here.
- **12 gated rows still unread** (Rows with no entry): each needs its flag setter traced back to an
  input. 0xC9F2, 0xCA0E and 0xD396 cannot be read as calibrated (trace-7 §7).
- **No fuel without HSI2 edges:** which test stops the injectors when HSI2 has no edges was not
  traced (GHAJ0-ANTI.md §4).
- **BP sample limits:** [0xD2C6] ([Rf6+392]), the second stability limit of the key-on sample, is
  not decoded.
- **0xCB82 read condition:** trace-5 §2 and trace-6 §1 read 0x30D6-0x30D9 differently (every pass
  except with R27.3 and R27.0 both set, against only when R27.3 is set). No run tested it; the
  ledger takes trace-5's reading, labels it INFERENCE and records the conflict.
- **Bench oddity:** [0x041C] is not monotonic below 110 Hz (90 Hz reads 15296 against 2570 at
  100-110 Hz). Below the BP sample range, so it does not change BP.
- **Outputs not traced to an actuator:** 0x0224, 0x03C8/0x03DA, R2E.0, Re6.7. The Re9.6 term
  (0x033A) drives DUCE duty output 2 (trace-7 §10); what that pin drives is a vehicle fact.
- **Hardware (UNKNOWN by rule):** what HSO 4, HSO 9, DCO0, port 0x0930 bit 3 (Rc9.7), the
  input behind Rc9.4 and A/D 10 connect to; the MAP sensor part.
