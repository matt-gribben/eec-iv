# VET1 definition: lookup census and traces

The evidence behind the definition entries in
`research/09-calibrations/50a1cbf8/ledger.toml` (format:
`emulator/docs/plans/ledger-format.md`). Image: `eecanalyzer/VET1/VET1.BIN`, key
`v3-50a1cbf89b0f2180`.

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reasoned, reason given),
**UNKNOWN**. Each ledger entry carries its own label, `field_labels` and `src`.

## Status

| Item | Count |
|---|---|
| Lookups read by the census runs (145 hooked, plus the MAF curve 0xBE22) | 146 |
| Rows with a ledger entry | 146 (105 functions, 41 tables) |
| Axes written for the tables | 36 |
| Rows with no entry (gated, static scan) | 37, a lower bound |
| Lookups `undefined` lists after the idle run | 136 |

The entries apply: the VET1 ledger declares `definition` with `identity.name` and a
`code.sig` (EDIS E4 step S1b), so a session or the UI that opens the image serves the
definition (ledger-format §6.1). `emulator/tests/ledger_definitions.rs` checks that the image
looks up every defined table it reads with the defined column count under the part-load run
of this census. The names the UI shows are plain words; each entry's `note` keeps the ROM's
own terms ("In the ROM's terms: ...").

The spark, fuel and idle-air code has the same layout as T4J1 (CZAW0) almost routine for
routine, so many entry names come from the CZAW0-e708e5b1 ledger. Each `src` cites the VET1
trace and, where a name was borrowed, the T4J1 or GUFB address.

## Files

| File | What it holds |
|---|---|
| `census.tsv` | One row per lookup target. Read rows: address, kind, layout, conditions that read it, return addresses, lookup stub, base register and offset, read count, stores after the call, hint, batch, and `entry` (the ledger entry). Rows with an empty `entry` give an `undefined_reason`. |
| `trace-1.md` | Batch 1, spark and ignition (41 rows): base spark A and B, spark limit and its adders, ceiling, MBT, torque ratio and retard, normalisers. |
| `trace-2.md` | Batch 2, fuel and transient (56 rows): TP-load and air tables, open-loop lambda, start-up fuel, HEGO bias, delay and amplitude, after-start and cranking fuel, MAF and injector offset, the 0xB835 tables. |
| `trace-3.md` | Batch 3, idle air and other (49 rows): thermistor, adaptive cell, the 0x9715 group, BP factor, idle air (ISC), off-idle terms. |
| `probes/*.jsonl` | eec-bench request scripts. `koeo`, `crank`, `idle`, `part`, `wot`, `decel` and `cold` are the census runs. `b1-ab1`, `b1-ab2`, `b2-ab`, `b2-rd`, `b3-ab3` and `b3-vars` are the batch pokes and RAM reads the traces cite. |
| `probes/*.py` | `gen.py` writes the run scripts; `merge.py` and `census.py` build the census from the run outputs; `stubs.py` and the `b*-inl.py` scripts decode the inline lookup arguments; `gated.py` is the static scan behind `gated.tsv`; the other `b*-` scripts write the batch pokes and entry drafts. |
| `probes/gated.tsv` | The static scan of lookups no run read: kind, address, call sites. |
| `profile-trace.md` | The engine profile: the static trace (ignition, injectors, pins, A/D, outputs, readings, closed-loop chain and phase, self-test, limits, engine and vehicle) corrected by the runs, and the runs that closed its open items (section 14). The ledger's `[plant]`, `[readings]`, `[self_test]`, `[bench]` and `[phase]` cite it. |
| `runs/*.log` | The profile's eec-bench runs, requests then responses (`> ` and `< ` lines). |
| `tools/*.py` | The drivers that wrote them; `vb.py` runs `emulator/target/release/eec-bench` on the library image. |

Paths in the traces that start `vet1/` (for example `vet1/b3/`) name the scratch workspace of
the runs. Only the files above were kept. The run outputs (`*.out`) were not kept.

## How the census was made

- Seven conditions on a stock `eec-bench` with the bench plant (the engine plant refuses
  VET1): KOEO, crank, idle (900 rpm), part load (2500 rpm), WOT (4500 rpm), decel and a cold
  start. `probes/gen.py` gives the inputs (A/D counts, PIP rate, VSS frequency). VET1 has no
  BP input.
- Each run calls `undefined` before and after its condition. A lookup belongs to a condition
  when its read count rose between the two calls.
- `lookup_details` gave the return addresses and the inline arguments of each call.
- The rows were split into three batches by calling code. Each batch was traced in the listing
  (`eec-dis`) and checked by A/B pokes at idle or part load.

## Rows with no entry

| `undefined_reason` | Rows |
|---|---|
| Gated: no census run read it (from `probes/gated.tsv`) | 37 |

The gated list is a lower bound. The scan misses the 5-byte inline stub 0x8743, short calls,
and table calls whose address is set earlier than the `ad3w` just before the call.

0xBE22 (`function.maf`) is read by an inline search at 0x830C, not a hooked stub, so
`undefined` never lists it. Its row says so in `hint`.

## Engine-size and vehicle clues (INFERENCE)

None of the entries bounds the engine. The vehicle cells in the ledger stay UNKNOWN.

| Clue | Value |
|---|---|
| Load × RPM / airflow, idle and part load | about 23,970, against about 24,980 on T4J1 (ratio 0.96). Says something about displacement only if the airflow units match (not traced). |
| MAF curve top pair | [20480, 2983], against 3556 on T4J1 and 2637 on A9L. About 945 kg/h at T4J1's 0.3168 kg/h scale (INFERENCE). |
| BP | No BP sensor enabled. Byte 0x0757 held 224 in every run except WOT (210). It is a BP inferred from the load at full throttle, with byte 0xCB0A (224) as its default (trace-3 §16). |
| Injector dead-time multiplier 0x0D06 | Same constant as T4J1. |
| Axis ranges | Spark to 5000 rpm, MBT to 4500 rpm, TP-load to 5000 rpm, HEGO to 2600 rpm. |

These are also in the ledger's `[catalogue] notes`.

## How to rerun

From the repo root, with a release build of `eec-bench`:

```sh
B=emulator/target/release/eec-bench
ROM=research/09-calibrations/50a1cbf8/roms/VET1.BIN
$B --ledgers research/09-calibrations $ROM --script research/05-hardware-io/vet1-definition/probes/idle.jsonl
```

Each census script ends with `undefined`. Send `{"cmd":"ledger"}` to see the entries loaded.

## Open items

- **Capability.** The entries apply only once the ledger declares `definition` (Status above).
- **Input variables not traced:** 0x0135, 0x0214, 0x0328, 0x052F, 0x0528 and flag R26.6,
  byte 0x013D, Rc0, R3e before 0xA2A6, words 0x03DA and 0x0314. Traced in trace-3 §16: byte
  0x0757 (inferred BP), the R40 sum and R1a (the desired idle speed), byte 0x041F (low-battery
  time), R3c at 0xA4F5 (RPM above the idle target), R1c at 0xB4B2 (vehicle speed 0x0257) and
  base pointer R74 (0x07C2).
- **Consumers not traced:** the 0x0518/0x051E torque accumulator; the reader of 0x0512's gate
  byte; two callers of 0xD4B8; what 0xCB36, 0xBE9A, 0xC48E, 0xC49A, 0xCB28, 0xC46E, 0xC47E and
  0xC432 feed; the outputs 0x04F0, 0x04F6, 0x04F8, 0x03E6 and 0x0410 (R17 is the 0x0429 delay, trace-3 §16); the reader of R3e
  from 0xC830; what reads Rb2 at 0x468B and 0x4D22 (the ISC output pin); subroutine 0x8620 and
  0x0374 / 0x0376; the spark-side use of 0xC744 at 0x314E; 0xBEA8 / 0x022E against 0x022C;
  the caller of the 0xD10E RPM threshold.
- **Roles not traced:** the six 0xB835 / 0xB853 tables (INFERENCE candidate: transmission shift
  or lock-up speeds vs TP, not tested); which of 0x0312 and 0x0314 is the fuel Load.
- **Scales (INFERENCE):** Load 1/32768, ECT and ACT 2 °F per count, BP 1/8 inHg and MAF units are
  carried over from T4J1 and A9L. Rb2 as ISC duty with 0x8000 = 100%. Injector slope after the
  dead time. The 0xC208 multiplier byte and the 0xC9B0 / 0xC9C9 cells.
- **Row counts:** 0xBEE0 and 0xBF44 are taken as 5 rows, but they sit 100 bytes apart.
- **Weights 0 on the bench** (listing evidence only, INFERENCE): limit transient 0xD347, limit
  ECT base 0xD2ED, spark adder 0xD470, high-RPM limit 0xD4EE. No poke confirmed 0xC7C8 or
  0xC830: their outputs were never read.
- **Gate not opened:** 0xD49C (call 0x28D9, gated by R87.0) is a gated row. The second call to
  0xD4CA at 0x2995 is skipped because the threshold 0xCFD4 = 0.
