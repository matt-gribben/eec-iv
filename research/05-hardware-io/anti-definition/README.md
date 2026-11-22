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
| Rows with a ledger entry | 138 (106 functions, 32 tables) |
| Axes written for the tables | 36 |
| Rows with no entry (gated, static scan) | 52, a lower bound |

The entries load (`eec-bench --ledgers research/09-calibrations`, request `ledger`), but they
have no effect yet. The GHAJ0 ledger declares no capability, so the session applies no
definition from it (ledger-format §6.1, §14.7). Declaring `definition` needs `identity.name`,
a `code.sig` for this strategy (`identity.signature`), and an update to the stub assertions in
`emulator/tests/ledger_catalogue.rs`.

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
| `trace-3.md` | Batch 3, idle, boost and other (48 rows): open-loop λ, transient fuel, BP terms, idle air into Rb0, load-threshold flags. |
| `probes/*.jsonl` | eec-bench request scripts. `koeo`, `crank`, `idle`, `part`, `wot`, `decel` and `cold` are the census runs; `idle-stop` checks why reads stop at warm idle. `b1-ab1`, `b1-ab2`, `b2-ab` and `b2-ab2` are the batch pokes and sweeps the traces cite. |
| `probes/*.py` | `gen.py` writes the run scripts; `merge.py` and `census.py` build the census; `stubs.py` and `inl.py` decode the inline lookup arguments; `vars.py` and `idle-var.py` find the RAM inputs and the idle gate; `gated.py` is the static scan behind `gated.tsv`. `b1-gen.py`, `b2-ab_gen.py` and `b3-ab3.py` make the batch pokes (batch 3 runs eec-bench directly, so it has no `.jsonl`); `b2-fdis.py` and `b3-sdis.py` are listing helpers; `b2-dump.py` and `b3-dump.py` dump reference pairs; `b1-mkdef.py`, `b2-mk.py` and `b3-gen3.py` wrote the entry drafts. |
| `probes/gated.tsv` | The static scan of lookups no run read: kind, address, call sites. |

Paths in the traces that name `b1/`, `b2/`, `b3/`, `ab*.out`, `L*.txt` or `dump.txt` are the
scratch workspace of the runs. Only the files above were kept. The run outputs (`*.out`) were
not kept.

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

## Rows with no entry

| `undefined_reason` | Rows |
|---|---|
| Gated: no census run read it (from `probes/gated.tsv`) | 52 |

The gated list is a lower bound. The scan (`probes/gated.py`) finds long calls to the function
stubs and calls to the table stubs that follow an `ad3w`; it misses short calls to the function
stubs and table calls whose address is set earlier than that `ad3w`. `gated.tsv` has one line per
call site no run returned from, so it also lists unread call sites of lookups that were read
(marked `ADDR-SEEN`). Table 0xC71F (the alternative boost duty
table, address set by `ad3w` at 0x7B01) is in neither the census nor the gated list.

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
| HSI2 is BP | See Conflicts | CONFLICT |

## Conflicts

| Question | Batch 2 (trace-2 §B) | Batch 3 (trace-3 §4) and earlier docs | Evidence that weighs on it |
|---|---|---|---|
| What drives HSO 6 | **Settled: batch 2.** Boost duty 0x02E0, scheduled through HSO table 0x5422 (set and clear ch6), or 0x5432 (ch7) when Re6.4 (FACT, ROM bytes) | Rb0, the idle-air (ISC) duty (census hint, INFERENCE): ruled out | Run `probes/hso6.jsonl` (part load, 2500 rpm, HSI2 100 Hz): ch6 commands 0x16/0x06 alternate with 5312 of 10416 ticks in one state, 51.0 %. 0x02E0 read 16712 (51.0 %); Rb0 read 19968 (61 % on the census scale). So HSO 6 carries 0x02E0, not Rb0 (FACT, run). Which pin Rb0 drives is not traced. Re6.4 is not traced. |
| What HSI2 measures | Boost (MAP): it feeds the measured value 0x02F0 of the pressure loop; X = Hz × 256 (FACT, sweep 100-220 Hz). Boost sensor is INFERENCE | BP (GHAJ0-ANTI.md §4, §5: A9L's BP handler shape, INFERENCE) | 0x0757, the byte the code uses as BP, stayed at 239 through the HSI2 sweep (3 s per point). Where 0x0757 comes from is not traced. |

The HSI2 question is still open; both views keep their labels. The HSO 6 question is settled by
the run above; `table.isc_duty` (0xD25E) no longer names HSO 6.

## Turbo and engine clues

None of the entries bounds the displacement. The vehicle cells in the ledger are unchanged.

| Clue | Value | Label |
|---|---|---|
| Spark RPM axes | Run to 6700 rpm (VET1 stops at 5000) | FACT (bytes) |
| Spark load axes | Run to 55706 counts; the boost run reached 53451. At VET1's 32768 = 1.0 the top rows are about 1.7: boost | INFERENCE |
| Spark limit 0xD5CC | Falls to 0-8° in the top load rows; at boost it set the final spark to 7.7°. Knock or boost limit | FACT (run); role INFERENCE |
| 0xD586 | 2° off the limit when 0x0757 < 208 counts. BP (altitude) retard if 0x0757 is BP | FACT (bytes); role INFERENCE |
| Open-loop λ 0x032E | 25344 at WOT, about λ 0.77 at 32768 = 1.0: rich, as a turbo engine runs | INFERENCE |
| Boost controller 0x7915-0x7E2E | Target 0x02E4 = 0xC5E0 (TP × RPM) × ECT, ACT and BP terms × 0x02EA; PI loop to duty 0x02E0; overboost accumulator 0x02DC sets the row of 0xC6BC and so 0x02EA | FACT (code, pokes); wastegate INFERENCE |
| Fixed duty | 16712 (51 %) while the error is above 5734: every census run, because 100 Hz on HSI2 is below the 0xD2D2 range (115-255 Hz). At 220 Hz the loop closes | FACT (run) |
| N/V weights | 0x0336 weights the spark adder 0xD7D6 and the torque term: both depend on gear and are zero in neutral | FACT (curve bytes) |

These are also in the ledger's `[catalogue] notes`.

## How to rerun

From the repo root, with a release build of `eec-bench`:

```sh
B=emulator/target/release/eec-bench
ROM=research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin
$B --ledgers research/09-calibrations $ROM --script research/05-hardware-io/anti-definition/probes/idle.jsonl
```

Each census script ends with `undefined`. Send `{"cmd":"ledger"}` to see the entries loaded.
To see the boost loop work, drive HSI2 at 140-220 Hz instead of 100 Hz.

## Open items

- **Capability.** The entries apply only once the ledger declares `definition` (Status above).
- **Conflicts.** Which pin Rb0 drives, the role of Re6.4, and what HSI2 measures (Conflicts above).
- **Input variables not traced:** 0x0216 (multiplier on the three load adders, 0 in every run),
  0x032F and Rdb.4 (source of the spark modifier 0x0538), 0x0139, 0x0141, 0x0528 and R26.6,
  0x052F, 0x042E, 0x0757 (BP), word 0x0260, word 0x031E (likely load), byte Rbe (possibly time
  since start), word 0x012E, bytes 0x0417 and 0x030F; gates R24.0, R60.7, Rda.2, R27.3, R27.0.
- **Consumers not traced:** 0x04B0 and 0x04B2 (averages of the 0xCB82 accumulator); 0x0312,
  0x0314, R2C.1, R94.0; the flags Re2.7, Re7.7, Rdb.5, Rdb.6 and R24.1; 0x04E6, 0x0236 and
  0x04E4 after the transient-fuel code; 0xC223's result (0xA138 and the compare with
  [Rf2+12]); R40 from the BP block; the store of 0xCD5A at [R16+0x4EA].
- **Roles not traced:** 0xDAC2, 0xD302; the cranking names for the part and decel reads (a
  0xCF04 poke doubled 0x0382 at 200 rpm but not at 2500 rpm).
- **Scales:** units of 0x02F8 and 0x02E4 (raw counts); batch 3 axes are index axes (0..n-1),
  with the breakpoints in the normaliser curves; display scales beyond raw counts. The full
  decode of 0xC902 (signed-byte stub on unsigned 0x0757) needs a check.
- **Sizes:** 0xC223 taken as 8 × 10 from ROM spacing (INFERENCE).
- **Axes:** `axis.boost_rpm11` repeats `axis.spk_rpm11` (1162 against 1163 at column 1) and has
  no `source`; both read column 0x0530.
- **Callers outside the batches:** 0x9D90 (0xC0F8), 0xAAE6 (0xD0A6), 0xAAF7 (0xD092); the
  curves next to batch 3 lookups: 0xD13A, 0xC91C, 0xCA2A, 0xCCF2, 0xCC32, 0xCBEE.
- **Gated, not read:** 0xD5B8 (gated by byte 0xD362 = 0), 0xD802 (gated by R87.0, input road
  speed), 0xC560, 0xC5A8, 0xC584, 0xD3DC, table 0xD3E8, table 0xC20A (in the HSO 6/7 output
  routine 0xBE04, gate Re9.2) and the rest of `census.tsv`'s gated rows.
- **Warm-idle stop:** several lookups are read in the first 10 s at 900 rpm, then not at
  stationary warm idle (`probes/idle-stop.jsonl`). 0x04EF = 0 with no VSS may be the gate; not
  checked.
- **Pokes with no effect:** 0xC124 and 0xC9D2 (outputs not read); 0xD689 and 0xD4DB barely
  moved (weights 0 and 2/255).
