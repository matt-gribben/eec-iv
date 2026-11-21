# boardscan: ROM-side board demand

A stand-alone Rust crate that depends on the emulator by path. It is not a workspace member, the
same pattern as `../../../edis-research/tools/` and `../../../../06-diagnostics/dcl-research/tools/`.
Build it into a target directory outside the repo:

```
CARGO_TARGET_DIR=<scratch>/target cargo build --release
```

| Binary / script | What it does |
|---|---|
| `demand <pips/rev> <rpm> <s> [filter]` | Runs every EEC-IV catalogue image from reset with a PIP square wave. Per image it prints: the median timer interval of each HSO software channel (0xA-0xF); set/clear counts per HSO pin channel (0-9); the LSO bits that toggled and their final value; the BIDI byte; the number of watchdog kicks; writes into program space. Covers the second half of the run |
| `pcwatch <filter> <pips/rev> <rpm> <s> <pc> <reg> [n]` | For one image: each time the CPU reaches `pc` in the last 0.1 s, prints a register byte, interleaved with HSO pin events |
| `py/clock_scan.py <repo>` | Finds Ford's RPM-constant table for a 2.4, 2.0 or 3.0 µs tick in every image |
| `py/hso_demand.py <repo>` | Injector and spark channel classes from the edis-research HSO sweeps, at PIPs/rev = cylinders/2 |
| `py/demand_table.py <repo>` | Joins the above with the DCL window scan, the checksum ranges and ROM byte 0x2021 into one table |

Outputs are in [`../data/`](../data/), and the results are explained in
[`../rom-demand.md`](../rom-demand.md). Run Python with `-I`.
