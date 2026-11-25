# T4J1 (CZAW0) definition: lookup census and traces

The evidence behind the definition entries in
`research/09-calibrations/CZAW0-e708e5b1/ledger.toml` (format:
`emulator/docs/plans/ledger-format.md`). Image: `eecanalyzer/CZAW0/T4J1.BIN`, key
`v3-e708e5b1cf7b8d36`.

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reasoned, reason given),
**UNKNOWN**. Each ledger entry carries its own label, `field_labels` and `src`.

## Status

| Item | Count |
|---|---|
| Lookups read by the census runs (census rows with a read) | 143 |
| Rows with a ledger entry | 143 (108 functions, 35 tables) |
| Axes written for the tables | 38 |
| Rows with no entry (gated or unread, static scan) | 82, a lower bound |
| `undefined` after a 5 s idle, before and after these entries | 116 and 116 |

The entries apply: the CZAW0 ledger declares `definition` with `identity.name` and a
`code.sig` (EDIS E4 step S1b), so a session or the UI that opens the image serves the
definition (ledger-format §6.1). `emulator/tests/ledger_definitions.rs` checks that the image
looks up every defined table it reads with the defined column count under the part-load run
of this census. The names the UI shows are plain words; each entry's `note` keeps the ROM's
own terms ("In the ROM's terms: ...").

## Files

| File | What it holds |
|---|---|
| `census.tsv` | One row per lookup target. Read rows: address, kind, layout, conditions that read it, return addresses, lookup stub, base register and offset, read count, stores after the call, hint, batch, and `entry` (the ledger entry). Rows with an empty `entry` give an `undefined_reason`. |
| `trace-1.md` | Batch 1, spark and ignition (44 rows): base spark, spark limit, MBT and torque ratio, spark ceiling and adders, normalisers, underspeed and crank gates. |
| `trace-2.md` | Batch 2, fuel and transient (51 rows): TP-load and air tables, open-loop lambda, start-up and WOT fuel, HEGO bias, delay and amplitude, cranking fuel, MAF and injector offset. |
| `trace-3.md` | Batch 3, idle air and other (48 rows): input variables, thermistor, idle air, EGR, injection timing, adaptive cells. |
| `probes/*.jsonl` | eec-bench request scripts. `koeo`, `crank`, `idle`, `part`, `wot`, `decel`, `cold` and their `*_details` twins are the census runs. `ab.jsonl` is the census A/B check. `b1-ab1`, `b1-p1`, `b2-ab_part`, `b3-ab3` and `b3-vars` are the batch pokes and RAM reads the traces cite. |
| `probes/*.py` | `gen.py` writes the run scripts; `merge.py` and `census.py` build the census from the run outputs; `args.py` and `stubs.py` decode the inline lookup arguments; `gated.py` is the static scan behind `gated.tsv`; `ab_gen.py` writes `ab.jsonl`. |
| `probes/gated.tsv` | The static scan of lookups no run read: kind, address, call sites. |
| `profile-trace.md` | The engine profile's ROM trace (ignition, A/D map, HSI, outputs, injectors, self-test, dashboard, phase, limits) and the runs that closed its open items (section 14). The ledger's profile sections cite it. |
| `runs/*.log` | The profile's eec-bench runs: requests (`>`) then responses (`<`). |
| `tools/` | The Python that took them (`tb.py` drives eec-bench; `runs.sh` re-takes every log). |

Paths in the traces that start `t4j1/` (for example `t4j1/b3/`) name the scratch workspace of
the runs. Only the files above were kept.

## How the census was made

- Seven conditions on a stock `eec-bench`, no plant hooks: KOEO, crank, idle, part load
  (2500 rpm), WOT (4500 rpm), decel and a cold start. `probes/gen.py` gives the inputs (A/D
  counts, BP and VSS frequencies, PIP rate).
- Each run calls `undefined` before and after its condition. A lookup belongs to a condition
  when its read count rose between the two calls.
- `lookup_details` gave the return addresses and the inline arguments of each call.
- The rows were split into three batches by calling code. Each batch was traced in the listing
  (`eec-dis`) and checked by A/B pokes at part load.

## Rows with no entry

| `undefined_reason` | Rows |
|---|---|
| Gated: no census run read it (from `probes/gated.tsv`) | 78 |
| Sibling of a defined lookup, not read by any run (0xE9A2, 0xE3DE, 0xE47E) | 3 |
| Launch table 0x66E2, indexed by PIPsC at 0x6803 (an indexed array, not a recorded lookup) | 1 |

0xDAE0 is read and defined (`function.se_time_scale`, batch 2). Batch 3 also uses it as the row
normaliser of `table.isc_multiplier` (call 0x96FC).

The gated list is a lower bound. The scan finds only long calls to the stubs 0x74AF-0x74BA and
0x7525-0x7530, and `ad3w R38,Rfx,imm` before a table stub. It misses short calls and the stubs
0xC664, 0xC6A1, 0xC6A3, 0x53AC, 0x7A11 and 0x2448. The 0xF17A-0xFB64 block (base Rfc) is never
read and may be a subsystem that is off on this bench, such as the transmission (INFERENCE).
The other indexed arrays are not in
the census.

## How to rerun

From the repo root, with a release build of `eec-bench`:

```sh
B=emulator/target/release/eec-bench
ROM=research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN
$B --ledgers research/09-calibrations $ROM --script research/05-hardware-io/t4j1-definition/probes/idle.jsonl
```

Each census script ends with `undefined`. Send `{"cmd":"ledger"}` to see the entries loaded.

## Open items

- **Capability.** The entries apply only once the ledger declares `definition` (Status above).
- **Input variables not traced:** 0x0130, 0x0131, 0x0139, 0x0320, 0x032D, 0x054F,
  0x058A / 0x02D9, the multiplier byte 0x041C, 0x00BE, 0x034E, 0x00A0, byte 0x030D and Rc7.
  Traced in trace-3 §17: R40 (the desired idle speed), byte 0x0145 (low-battery time), word
  0x0332 (idle-air kick time), word 0x0118 (A/D channel 0), word 0x0322 (the idle-air demand),
  R3c at 0xA449 (RPM above the idle target) and the inputs of 0xE9CC.
- **Consumers not traced:** 0x056A; flags R24.1, Red.7, Rec.6, Reb.2 and R29.0; 0x05A0, 0x05A6,
  0x05A8, 0x05AE, R3e, 0x0524, 0x0299, 0x0316, 0x02EA, 0x03BC, 0x05B2 and Rbe; the outputs of
  0xDF6E, 0xDA1E, 0xDF52, 0xE01A, 0xE032, 0xDEB2, 0xDEE6/0xDEDA, 0xDEC2 and 0xDAC8.
- **Not traced:** the purpose of each term of the decel cluster at 0xA389-0xA488; the 0x83xx block; the ECT/ACT blend routine 0x75A2; the
  writer of 0x056E (0x2A03); 0xEE06 (input 0x0570, called at 0x2660 when R26.6 is clear).
- **Scales (INFERENCE):** ECT and ACT 2 °F per count, Load 1/32768, BP 1/8 inHg; most fuel and
  HEGO table output scales; 0xDF1A cranking pulse width; VSS units. Load axes are raw counts.
- **Load coverage:** the bench never left spark load row 0. Table row counts come from the
  normaliser ranges and the table spacing.
- **No poke moved these** (listing evidence only): 0xEB89, 0xEC9F, 0xEE78, 0xED9A, 0xECB3,
  0xED5E, 0xECCF, 0xEEE6, 0xEED4, 0xEEC4, 0xEE22, 0xE886, 0xE872, 0xF140, 0xEAB6, 0xEA96,
  0xDF8A, 0xDFA6, 0xDFC2, 0xE932 and 0xF0AE.
- **Redo:** the 0xDAC8 A/B poke halved only the low byte of each Y.
- **Names to confirm:** "MBT", "torque ratio", "EGR" and "injection timing" are INFERENCE. 0x07E3
  is BP by run (trace-3) and the definers name it so; trace-2 reached it by elimination.
