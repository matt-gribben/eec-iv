# GTAS4 (1GAA) and BABY: the complete definition (2026-12-01)

The work that took the two BOA ledgers to `emulator/docs/agent-tools.md` §6, the definition of
done: every lookup, scalar and flag the code reads defined and traced, every input wired for
faults, every profile declared and proved. Labels as in [GTAS4.md](./GTAS4.md). The per-area
research is in [`fragments/`](./fragments/) (one `<package>.notes.md` per code area, each with its
evidence and its own blockers), the runs in [`runs/<package>/`](./runs/).

## 1. Method

1. **Read everything.** [`tools/sweep_all.py`](./tools/sweep_all.py) runs, each from a fresh
   load with read heat on, the census on the bench and on the engine and every built-in routine
   that applies (koeo, key-start, cold-start, hot-restart, dyno-sweep, koer, flood-clear,
   wire-fault-koeo; city-drive, highway, wot-pull, zero-to-sixty and stall with the gear steps
   given to the lever, since the car is an automatic; the census's long purge and idle in gear as
   routines), then `undefined` and `read_heat` with `undefined`. [`sweep_union.py`](./tools/sweep_union.py)
   joins them. Before: 109 lookups undefined on 1GAA (and 21 gated rows), 547 calibration reads
   outside every entry.
2. **Index with proposals.** [`lookup_index.py`](./tools/lookup_index.py) and
   [`scalar_index.py`](./tools/scalar_index.py) list each lookup and scalar with its read sites,
   the ANY1 and A9L instructions aligned with them ([`tools/align_a9l.py`](./tools/align_a9l.py),
   `align2.py`; the alignment files are regenerated into `align/`, not kept) and A9L's listing
   comment for the paired calibration byte. Proposals only: each name was confirmed in 1GAA's code.
3. **Packages by code area** ([`packages/`](./packages/)): p1 system and self-test
   (0x2000-0x5FFF), p2 inputs, air and load, p3a and p3b fuel, p4a EGR and the fuel helpers, p4b
   spark, p5a idle, p5b idle output and the converter clutch, p6a gearbox schedules and purge, p6b
   the rest; then p8, the self-test's calibration window through R7E (found when R7E was taught to
   the program database, §3), p9 the indexed tables the read heat still showed, p7 the DCL link,
   and the pins. Each package wrote a fragment, checked by
   [`tools/check_fragment.sh`](./tools/check_fragment.sh) (loads, reverifies every reference) and
   [`tools/lint_fragment.py`](./tools/lint_fragment.py) (the UI copy rules).
4. **Merge** ([`tools/merge_fragments.py`](./tools/merge_fragments.py),
   [`post_merge.py`](./tools/post_merge.py), [`finish_gtas4.py`](./tools/finish_gtas4.py),
   [`signed_refs.py`](./tools/signed_refs.py)): RAM entries naming one address kept once (road
   speed 0x00A9 in VSS frequency, 10/9 Hz a count, from the code: mph needs the car's pulses per
   mile, a vehicle-file PLACEHOLDER); Perload renamed for what it is in 1GAA (§4).
5. **Port to BABY** ([`tools/port_new.py`](./tools/port_new.py), [`port_fix.py`](./tools/port_fix.py),
   [`sites_dump.py`](./tools/sites_dump.py)): each new GTAS4 entry placed in BABY by the BABY
   lookup or calibration read at the aligned site, else by the byte alignment of the calibration
   areas; its reference re-read from BABY's bytes. Twelve placements were corrected by hand where
   the site misleads (tables read from one shared call site; BABY's alternate idle constants,
   BABY.md §3, read at the aligned instructions; a moved inline call), each checked in BABY's code.
   Then BABY's own additions were defined ([`fragments/baby-additions.notes.md`](./fragments/baby-additions.notes.md),
   [`fragments/baby-p9-fix.notes.md`](./fragments/baby-p9-fix.notes.md)).

## 2. Results

| | 1GAA before | 1GAA after | BABY before | BABY after |
|---|---|---|---|---|
| tables | 9 | 40 | 9 | 40 |
| curves | 18 | 115 | 18 | 122 |
| scalars | 41 | 787 | 41 | 844 |
| flags | 0 | 4 | 0 | 4 |
| RAM | 55 | 151 | 55 | 159 |
| axes | 7 | 29 | 7 | 29 |
| signals | 38, none wired | 44, 8 wired | 38, none wired | 44, 8 wired |
| DCL | none | [dcl], 17 commands, 16 error bits, 36 PIDs | none | the same at BABY's addresses |

BABY's extra curves, scalars and RAM are its own: the latched alternate mode (six curves, its
values and flags), the open-loop lambda floor 0xD7F0, and the inline-argument blocks of its
continuous self-test, which BABY's program database does not walk (1GAA's does, so there they
count as call arguments).

- **Undefined after every routine:** 0 on both images for all 17 conditions
  (`emulator/bench/tests/boa_complete.rs`, `no_lookup_is_undefined_after_any_routine`).
- **Read heat:** none left on either image outside the ROM checksum's pass in KOEO
  ([`tools/heat_left.py`](./tools/heat_left.py) on the sweep of every condition).
- **Census:** every row defined; three gated rows have no address because the code computes it in
  registers (1GAA 0x292A: the HEGO delay tables by bank, both defined; 0x7ED0/0x7EE3: a 2 x 2 copy
  of the KAM adaptive cells, RAM).
- **Calibration reads** (`cal_reads`, 707 on 1GAA with R7E): every one inside an entry.
- **Wire faults:** every `expect` code is set by its fault (`each_wire_fault_sets_its_code`),
  KOEO and continuous for ECT, ACT, TP, MAF, PFE, NDS; KOER for the oxygen sensors (§5).
- **reverify:** passes (951 checks on 1GAA, 1015 on BABY).

## 3. Generic changes this work needed

- **Program database:** a register set only by `ad3w Rx,Rbase,#k` is a base (1GAA's R7E =
  Rfe + 0xFF = 0xD7F1): 126 more calibration reads resolve (`a_base_plus_a_constant_is_a_base`).
- **Input class `switch`** for a two-state switch on an analogue pin (the neutral/drive switch).
- **Routine `codes-sent`** waits for a fast block holding a code (not a lone separator).
- **Self-test prompts:** `[self_test] prompt` declares a prompt the self-test sends and the driver
  control that answers it; the routine step `answer prompts` works it (built-in `koeo`).

## 4. Findings that change what the ledger said

- Perload (0x0348) in 1GAA is the throttle-air model's load over its full-throttle value
  ([0x013A], selected by [0xCBEE] = 2 at 0x6DF6-0x6E09), not A9L's load over peak load: the axis
  and curves on it are named "TP air relative to full throttle".
- The thermistor curve's two calls convert ACT (0x63E2) and ECT (0x6417), and Fmem bit 7 is ACT's,
  bit 5 ECT's (corrected).
- The NDS line open reads drive (522), and the unplugged gearbox opens it ([GEARBOX.md](./GEARBOX.md) §10).
- GEARBOX.md §5's 528 row cited bytes through an unsigned offset; corrected (0xD78C-0xD790).
- The A9L alignment's pairing of 0xC574/0xC576 with LAMMAX/LAMMIN is false: they clamp the idle
  spark's return rate (fragments/p5a-idle.notes.md).

## 5. Oxygen sensors

No wire fault on EGO1/EGO2 stores a continuous code: every CM entry 14-35 (171-178 among them)
has up count 0, so the fault filter 0x3603 never counts. KOER's EGO step reports a sensor that
never switched: a short to signal return 172 (bank 1) / 136 (bank 2), to VREF 173 / 137 (with
538). The short levels rest on the input stage inverting (INFERENCE); the open level is UNKNOWN
(fragments/p2-ego-monitor.notes.md).

## 6. Blockers

Each package's notes list its own with what was tried; the main ones:

1. **The lamp:** which of HSO 9 and port 0x092F bit 5 drives the dashboard lamp is harness
   ([GTAS4.md](./GTAS4.md) §16.4); `self_test.mil` not declared.
2. **Units carried from A9L** (INFERENCE, labelled per entry): the lb/min of every air value, the
   2^-24 lb air charge, inHg for Bp, A9L's XDF EGR units, the fuel mass of the acceleration fuel,
   the fuel-used output's count.
3. **Roles traced only mechanically** (names labelled INFERENCE, listed in each notes file): about
   30 in the self-test window (p8), the data-link bits 0xCBF2.2/0xCBF3, the type-2 ignition mode's
   seven scalars (p4b), the dwell model (p5a; never runs on EDIS), the IDM time 0x0456, HSO 0's
   use, the thermactor and fan entries (calibrated off).
4. **Not reachable on a real car as calibrated**, defined from the code with the gate in `src`:
   the lugging and speed-limiter lambda curves, the counter-test lambda, the dashpot minimum, the
   BP sensor path, the valve-position EGR branch, the thermostat, clutch and adaptive monitors.
5. **The heated-windscreen request** (0x03C8, [0xC006], [0xC008]) is defined from the code: what
   pulses the A/C line on the car is UNKNOWN (bob-plant-models.md Decision 6). The A/C request
   itself is closed (B1, 2026-12-01): HSI 4 is the driver's switch (`[plant.inputs] switches`
   `acc`) and LSO 6 the cut-out relay in series with it (`ac_cutout` `wac`, cut at 1; LSO 6 also
   carries the watchdog strobe, which the relay does not follow). Runs `runs/ac/` prove the engage
   side (the request's settle time, `scalar.ac_ct_engage_delay`, `scalar.ac_min_off_time`), the
   wide-open cut-out and its hold, the A/C idle adders' path (R3F bit 1) and KOEO's 539
   (`fragments/b1-ac.notes.md`, `emulator/tests/boa_ac.rs`).
6. **KAM layout:** the bank-2 adaptive cells' indices reach past 0x07FF (p3b); not traced whether
   those bytes survive a key cycle.
7. **The oxygen sensors' open level** (UNKNOWN) and their input polarity (INFERENCE).
8. **VCAL, VPWR, OCC** carry no wiring: inside the module, no harness wire to fault (a raw count
   on VPWR at 0 posts 513).
9. **Scan tool KOEO over DCL at 19200** needs 91 blocks against the session's bound of 60
   (`DEFAULT_DCL_KOEO_BLOCKS`); `dcl_koeo` with a larger bound and the scan tool at 9600 work.
10. **Pins whose role the code cannot settle** (fragments/pins.notes.md): what HSO 0 drives (both
    command paths calibrated off), which switches are on port 0x0930 bits 0, 2, 5 and port 0x092F
    bit 1, and the power-steering role of BIDI 0 (A9L's name; INFERENCE).
11. **HSO event records:** only each record's command byte is traced (p9, baby-p9-fix).
12. **BABY's latched mode:** what it is for is UNKNOWN (its mechanics are FACT); whether its VSS
    count 0x04C4-0x04C6 restarts at each key-on is INFERENCE; the second KAM-pair clear at 0x4870
    is not traced.
13. **BABY's program database does not walk its continuous self-test code** (1GAA's does, through
    a jump table): its inline-argument blocks show as data there and are defined as entries; the
    walk itself is not changed.
14. **Text of ported entries:** BABY's ported `src` texts have their addresses moved, but where a
    text gives base-plus-offset arithmetic the offsets are 1GAA's.

