# eec-iv

An emulator, debugger, disassembler and assembler for Ford's EEC-IV and EEC-V engine computers, the modules
built around the Intel 8061 and 8065. It runs genuine ROM dumps on a simulated engine and car, so
you can watch what the code does and write down what you find.

**Website and guides: <https://matt-gribben.github.io/eec-iv/>**

## What it does

- **Runs the real code.** The 8061 and 8065 CPUs with their interrupts, timers, HSI and HSO, A/D
  converter, watchdog and diagnostic links. 112 of the 113 public EEC-IV images and 76 of 77
  EEC-V images boot cleanly from reset.
- **Puts an engine around the module.** A crank signal, sensors, an engine with its own torque
  balance, a gearbox, a car and a dyno. Six strategies start, idle and close the loop on their own
  engines: A9L (Mustang 5.0), ANY1 and VET1 (Explorer 4.0), T4J1 (Thunderbird 3.8 supercharged),
  ANTI (Escort RS Cosworth) and RUTH (Mondeo 2.5 V6, EEC-V).
- **Runs the self-tests.** Key on engine off and engine running, with the trouble codes decoded
  from the module's own output line, plus a scan tool on the DCL and SCP links.
- **Debugs.** Breakpoints, watchpoints, step over and out, the call stack, expressions in the
  ledger's names, and the last writer of any byte.
- **Analyses the code.** A program database built from the code alone and a hex workspace with
  read heat.
- **Disassembles and assembles.** `eec-dis --asm` prints source that `eec-asm` assembles back to
  the same bytes, for the 8061 and the 8065. Write your own program and run it like any ROM.
  Decompilation to pseudo-C is planned ([analysis-workbench.md](emulator/docs/plans/analysis-workbench.md)).
- **Maps strategies.** A census of every table the code reads, probes and sweeps to measure scales,
  and a ledger draft that records each finding with its evidence.

## Quick start

You need a Rust toolchain from [rustup.rs](https://rustup.rs). The desktop app runs on macOS and
Linux.

```bash
git clone https://github.com/matt-gribben/eec-iv.git
cd eec-iv/emulator
cargo build --release

# Does an image boot?
./target/release/eec-run ../research/09-calibrations/GUFB/roms/A9L.bin --steps 5000000

# Drive it with JSON lines (for scripts and AI agents)
echo '{"cmd":"run","seconds":2}' | ./target/release/eec-bench ../research/09-calibrations/GUFB/roms/A9L.bin

# Disassemble to source and assemble it back
./target/release/eec-dis ../research/09-calibrations/GUFB/roms/A9L.bin 2000 100000 --asm > a9l.s
./target/release/eec-asm a9l.s -o a9l.img --list a9l.lst

# The desktop app
cargo run --release -p eec-ui
```

## Repository layout

| Path | Contents |
|---|---|
| [`emulator/`](emulator/README.md) | The Rust workspace: the emulator core, `eec-run`, `eec-dis`, `eec-asm`, `eec-bench` ([bench/README.md](emulator/bench/README.md)) and the desktop app `eec-ui`. Its README has the status table and the known gaps |
| [`emulator/docs/`](emulator/docs/) | The [agent guide](emulator/docs/agent-tools.md) and the design plans |
| [`research/`](research/README.md) | The research corpus: processors, instruction set, memory map, hardware I/O, diagnostics, sources. Notes are labelled FACT, INFERENCE or UNKNOWN |
| [`research/09-calibrations/`](research/09-calibrations/) | One folder per strategy: its ledger, code signature and member ROM images |
| [`site/`](site/) | The website, plain HTML deployed to GitHub Pages by [`.github/workflows/pages.yml`](.github/workflows/pages.yml) |

## Guides

- [Install and run](https://matt-gribben.github.io/eec-iv/docs/getting-started.html)
- [The desktop app](https://matt-gribben.github.io/eec-iv/docs/desktop-app.html)
- [eec-bench](https://matt-gribben.github.io/eec-iv/docs/bench.html)
- [Routines](https://matt-gribben.github.io/eec-iv/docs/routines.html)
- [Debugging](https://matt-gribben.github.io/eec-iv/docs/debugging.html)
- [Ledgers](https://matt-gribben.github.io/eec-iv/docs/ledgers.html)
- [Have an AI agent write a ledger](https://matt-gribben.github.io/eec-iv/docs/ai-ledger.html)

## Working on it

Read [`AGENTS.md`](AGENTS.md) first, whether you are a person or an AI agent. Its rules:

- Production code stays general-purpose: no ROM, strategy or vehicle is named in it.
- Every behaviour is traced through the ROM before it is modelled.
- No check is made to pass by changing the ECU or holding the plant where a real engine could not be.

Run the tests with `cargo test` in `emulator/`. Many read the ROM images beside their ledgers in
`research/09-calibrations/`.

## Copyright

The ROM images and Ford's manuals in this repository are Ford Motor Company copyright. The images
were collected from public sources, listed in
[`research/09-calibrations/roms/public/catalog.tsv`](research/09-calibrations/roms/public/catalog.tsv).
Ford, EEC-IV, EEC-V and the vehicle names belong to their owners. This project is not affiliated
with Ford.
