# Plan: ECU connector pinout view

**Status:** the read-only view is built (EEC-V build plan V4h, 2026-11-26: the Pinout tab, faces in
`definitions/connectors/`, `[signals] <id>.connector`); driving inputs from the face (the pin API
below) is not. Written 2026-11-18, recorded 2026-11-19.

**Update 2026-11-19:** the self-test now works without this view, and some of what this plan
assumed has changed:
- The HSI switches, STI ground and PIP slider drive the core through `Machine::set_inputs`
  (`ui/src/machine.rs`), and the trouble-code panel decodes STO. The "retire the placeholders"
  step below is done.
- The vehicle side is a choice of plant: none, the A9L bench, or the engine simulator
  (`src/engine.rs`). Each plant declares the HSI pins and A/D channels it drives
  (`InputModel::owned_hsi` / `owned_ad`). The pin API's "who drives an input" should be built on
  that ownership, with "Release" handing a pin back to the plant, not a separate mechanism.
- HSO output pins now keep per-channel records (`Periph::hso_records`: last set/clear time,
  counts, total high time), which covers the "small per-channel change log" this plan asked for.
- The A9L HSI, HSO, A/D and LSO assignments are researched in
  `research/05-hardware-io/engine-sim-a9l.md`; only the connector pin numbers remain for Phase 0.
**Scope:** `eec-emu` core (`src/`), `eec-ui` front-end (`ui/`), and one research note in `research/05-hardware-io/`.

## Goal

Add a view of the 60-pin ECU plug that shows the live state of every pin and lets you drive the input pins.

- **Layout:** the plug face as you'd probe it. It has 3 rows × 2 banks of 10, with pins 60–41 on the top row down to 20–1 on the bottom. This is the Equiptech face map already used by `cossie-eeciv-diagnostics/js/pin-diagram.js` (`layoutPins()`).
- **Live state:** each pin shows its state while the emulator runs.
- **Pin detail:** clicking a pin shows what it is, which 8061 resource it connects to, how sure we are of that mapping, and controls to drive it if it's an input.

Example: click pin 48 (STI), choose "Grounded" and run. The ECU enters KOEO, and pin 17 (STO) flashes the trouble codes. (The pin numbers here come from the BOA table. The A9L numbers are confirmed in Phase 0.)

## Pin mappings are per vehicle

Each pin needs two facts:

1. **What the pin is** (e.g. 48 = STI). Ford kept most 60-pin assignments common across EEC-IV. The diagnostics app has the full BOA list (`cossie-eeciv-diagnostics/js/tech-data.js`).
2. **Which 8061 resource is behind it** (e.g. STI = HSI bit 3, read through SFR 0x0B). Each strategy's hardware and code decide this.

The emulator can only run A9L (Mustang 5.0), because no Cosworth ROM is public. So there are two connector profiles:

| Profile | Pin functions | 8061 mapping | Live? |
|---|---|---|---|
| **A9L (Mustang 5.0 SFI-MA)** | Needs research; there is no sourced A9L pin table yet (a 60-pin map of a 1987 EEC-IV board, not A9L's, is transcribed in `research/05-hardware-io/boards/eec-iv/schematic-xsk-e7rf-3458.md`) | From the A9L listing and code. Most of it is already known: A/D channels, HSI bits, LSO/BIDI bits, external ports 0x092F/0x0930, HSO channels. Since 2026-11-20 each signal's resource is recorded in the GUFB ledger's `[signals]` (`ledger-format.md` §4.11) | Yes |
| **EMA-100 BOA Cosworth** | Known: the Equiptech table in the diagnostics app | UNKNOWN until a GTAS4 dump exists. Any mapping shown is labelled "assumed from Ford conventions" | Display only, until a J3 dump exists |

## Phase 0: research (read-only workflow)

- **A9L 60-pin table, with sources:**
  - The GUFB strategy book (1989 SFI-MA, the A9L family) is in the corpus at `research/10-sources/pdfs/GUFB-strategy-book.txt`.
  - Check it, Ford EVTM pages and community pinouts.
  - Cross-check against the A9L listing's I/O map (`testdata/A9L_lst.txt`).
- **Map every pin to one resource, verified in the emulator:**
  - an A/D channel;
  - an HSI bit;
  - an LSO or BIDI bit;
  - a 0x092F/0x0930 bit;
  - an HSO channel (injector banks, SPOUT);
  - or supply/ground.
- **Electrical conventions, each labelled FACT, INFERENCE or UNKNOWN:**
  - Outputs are low-side drivers: bit = 1 pulls the pin to about 0 V. The Equiptech data supports this ("FP driver pin 22: ≤1.25 V when pump on").
  - STI and the digital inputs have pull-ups.
  - VREF is 5 V.
  - The A/D scale is volts = counts × 5 / 1023.
  - The VPWR divider ratio is unknown.
- **Output:** `research/05-hardware-io/connector-pinouts.md`, holding both profiles.

## Phase 1: core (`eec-emu`, no GUI code)

- **New `src/pinout/` module:**
  - `PinDef`, with fields: number, name, function, `Signal`, direction, confidence label, source.
  - `Signal`, with variants `Hsi(bit)`, `Ad(ch)`, `Lso(bit)`, `Bidi(bit)`, `Hso(ch)`, `ExtIn { addr, bit }`, `ExtOut { addr, bit }`, `Supply`, `Ground` and `NotConnected`.
  - Profiles `a9l()` and `boa()`, plus the face layout.
- **Read API:** `read(cpu, pin) -> PinState`. It returns the module-side logic value and an estimated pin voltage, each with its confidence label.
  - For outputs it also reports activity: the frequency and duty cycle of LSO and HSO pins over a recent window.
  - LSO activity comes from the existing change log (`Periph::lso_log`, `src/periph.rs`).
  - HSO pins need a small per-channel change log, which is new work.
- **Write API:** `set(cpu, pin, PinInput)`, where `PinInput` is one of:
  - `Level(bool)`;
  - `Volts(f32)`;
  - `SquareWave { hz }`;
  - `Release`, which hands the pin back to its bench model.
- **Who drives an input:** each input has one source: Manual, Generator or Bench model. A manual setting overrides the A9L bench model (`A9lBench` OCC/FPM in `src/harness.rs`) for that pin only.
- **Tests:**
  - every profile defines pins 1–60 exactly once;
  - for each signal kind, a value set through the pin API reads back unchanged;
  - **end to end:** grounding pin 48 through the pin API gives the same KOEO codes (11/10/11) as the existing harness test (`tests/a9l_koeo.rs`).

## Phase 2: UI (`eec-ui`)

- **A "Pinout" view:**
  - the plug face, with pins coloured by group and filled by state (high/low, analog level, pulsing when active);
  - unused pins dimmed;
  - hover tooltips;
  - a searchable table of all 60 pins beside it.
- **Pin inspector:**
  - the pin's resource and its confidence label;
  - the live value, in volts and as logic;
  - controls that depend on the pin kind:
    - a toggle for digital inputs;
    - a volts slider for A/D pins;
    - a frequency field for BP/VSS/PIP-type inputs;
    - read-only activity for outputs;
    - "Release to bench".
- **Profile selector:** A9L (live) or BOA (display-only, marked as such).
- **Retire the placeholders:** done (2026-11-19) without the pin API; see the update at the top.
  The pin view should drive inputs through the same `Machine::set_inputs` path.
- **Check:** take screenshots with the scratch `shot.sh`/`click` tools the UI agents built. Click pin 48 → Grounded, run, and confirm the codes appear on pin 17 and in the codes panel.

## Phase 3: review

An adversarial review covering four areas, as before:

- the pin data against its sources;
- the electrical labels;
- UI behaviour and speed. Pin rendering must not slow down Max, which already reaches only about 9.8× real time in the UI because each redraw takes about 10 ms, against about 20× in the CLI runner;
- whether the tests would catch real bugs.

## Open decisions (recommendation first)

1. **Where the view lives:** a tab in the bottom panel (`ui/src/panels/bottom.rs`), with an optional pop-out window later. The alternative is a separate window from the start.
2. **Ship the BOA profile now as display-only:** recommended. It shows the Cosworth plug with the Equiptech values and limits, and it can go live once a dump exists.
3. **Electrical detail:** show both the logic value and the estimated pin voltage, labelled. Logic only would be simpler, but less useful when you're at a real plug.

## Next step

Start Phase 0 (research) once the decisions above are confirmed or changed.
