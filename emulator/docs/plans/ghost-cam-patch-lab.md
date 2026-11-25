# Ghost-cam idle and a patch lab: plan (for later)

Status: **plan only, not scheduled.** The owner asked (2026-11-25) whether a strategy such as A9L
or RUTH could be edited to give a "ghost cam" idle, and asked for a plan to come back to.
Nothing here is built. Queue position: after the emissions build. The A9L half needs only what is
on main after the E4 merge; the RUTH half needs EEC-V V4 and V5.

Labels: FACT (code or bytes, cited), INFERENCE (reason given), UNKNOWN. Every step follows
AGENTS.md: the patch lab is generic. A ghost-cam patch is **data** (a patch file beside a ROM),
never code compiled into the emulator, and no type, API or CLI name carries a strategy name.

## 1. What a ghost-cam idle is

A big cam idles lumpily because valve overlap makes combustion uneven from cycle to cycle.
Tuners fake it on stock engines with three changes:
- **An idle spark pattern:** some firing events lose 10-20 degrees of advance, or the advance
  swings a few times a second.
- **A lower idle speed,** with extra idle air so the engine holds it.
- **Often a richer idle mixture.**

Commercial versions (LS and Coyote tuning tools) are added code, not a stock calibration setting
(INFERENCE, general knowledge). There are two levels:
- **Calibration-only "lope":** a slow hunt made by detuning the idle loops. It is crude and fights
  the strategy's own stability logic.
- **Code patch:** a per-firing retard pattern applied only at warm idle. This is the real ghost cam.

## 2. What exists today (FACT; line numbers are on branch edis-e4 at 7409aa7)

- **Any byte of the loaded image can be edited.** `Session::poke_cal`
  (emulator/src/session.rs:2017) writes any address inside the loaded image, code included, and
  records each edit with its old and new bytes (`edits`, `undo_edits`). `diff` counts the ROM bytes
  that differ between two sessions (session.rs:2106-2129).
- **A patched image still opens.** The ledger is an optional overlay (AGENTS.md rule 5). An
  image whose code is close to a ledger's strategy is reported as a patched copy
  (session.rs:37, `Registry::refusal`).
- **A9L's checksum:** words 0x2000-0x9FFE sum to zero, checked by the routine at 0x786A
  (GUFB ledger `[features] checksum`, FACT). A poked image reports self-test code 15, the ROM
  checksum code (a9l-definition/trace-4.md:262; GUFB ledger probe p23). So a patch must restore
  the sum with a correction word, or code 15 sets.
- **A9L's ignition:** TFI, with SPOUT on HSO 5. The SAW code is present but turned off by
  calibration (Hphidres 0x9449 = 0) (GUFB `[features] ignition`). One spark per PIP, so a pattern
  can be applied per firing.
- **A9L's idle spark:** idle spark multipliers against rpm error for neutral (0x92F2) and drive
  (0x92D6), and the dashpot multiplier (GUFB ledger l.1324-1347, 1587-1600). The spark-for-idle
  feedback can be detuned by calibration alone.
- **The engine simulation already responds per firing.** `engine.rs` (around l.1487-1505)
  computes spark efficiency as the mean over the latest firings: a quarter of the cylinders, at
  least one, capped at `RECENT_SPARKS` = 4 (engine.rs:54). Each firing counts at its own advance
  against a load-dependent MBT. On the V8, retarding every fourth firing lowers torque for about
  two firings in four, so a per-firing pattern produces a torque ripple and, through inertia, an
  rpm ripple. Whether that ripple looks like a real ghost cam (amplitude and frequency) is
  unchecked: step G5 checks it.
- **What is missing:**
  - an assembler: `eec-dis` disassembles, but nothing encodes 8061 or 8065 instructions;
  - a patch file format;
  - a "patched" state shown on the identity card beyond the near-match refusal text;
  - an A/B comparison of two runs.

## 3. Decisions (each has a default the build follows unless the owner answers)

- **D1. A patch is a data file.** Default: `<rom>.patch.toml` beside the image, in the style of
  the ledger beside the ROM. It holds, in order:
  - byte edits, each with its expected old bytes;
  - code to place in free space, with an origin;
  - the hook, a call or jump overwriting given bytes at a given address;
  - parameters, such as degrees and a pattern, written into the patch's own constant area;
  - the checksum rule (range and correction-word address).

  Applying the patch checks every old byte first. A mismatch refuses, and the refusal names the
  address.
- **D2. Encoding.** Default: a small assembler for the 8061/8065 subset a patch needs (loads,
  stores, compares, conditional jumps, add and subtract, bit tests, call and return). It lives in
  the core and is tested by round trip: encode, then `eec-dis` decodes to the same text.
  Alternative: hand-assembled bytes with a round-trip check only.
- **D3. Where the patch runs.**
  - Default: hook the spark path where the per-PIP advance is final, before it is turned into a
    SPOUT (or SAW) time. The pattern is then exact per firing.
  - Alternative: hook the background loop that writes the advance. Simpler, but it can only
    swing the advance at the background rate, a slow lope.
  - G0 traces both sites.
- **D4. When it is active.** Default: warm, closed throttle, vehicle stopped, below an rpm
  ceiling, not cranking, not in self-test, not in limp mode. Each condition reads a RAM flag or
  value the strategy already keeps, named by the patch's parameters (data, not code constants).
- **D5. Pattern.** Default: retard R degrees on every Nth firing (an N-bit mask that rotates),
  with an optional slow swing (period T seconds). Defaults: R = 15, a 1-in-4 mask, no swing.
  Range checks clamp the advance to the strategy's own minimum.
- **D6. Idle air and fuel.** Default: done by calibration edits in the same patch file (D1):
  desired idle lowered by about 100 rpm, idle air raised to hold it, and optional idle
  enrichment. Values are found by G5's runs, not guessed.
- **D7. RUTH and OBD-II.** RUTH's misfire monitor (crank acceleration, P0300-P0306) may read a
  deliberate retard pattern as misfire.
  - Default: keep the pattern below the monitor's detection threshold, which G7 traces.
  - Alternative, only on the owner's say: disable the misfire and catalyst monitors at idle.
  - Either way, docs note that tampering with emissions controls on a road vehicle is regulated
    (US Clean Air Act, UK and EU type-approval and MOT rules). This goes in docs only; no UI text
    beyond one glossary tooltip.

## 4. Steps

### G0 (research). A9L spark path, free space and checksum

Static traces plus bench runs. Output: `research/05-hardware-io/patch-lab/a9l.md`.
- **The spark path:** where the final advance is written per PIP (RAM address and routine), where
  it becomes the SPOUT time on HSO 5, and the background routine that computes it. Note which of
  them runs in the PIP interrupt.
- **Hook candidates:** for each, the bytes overwritten, the registers free at that point and the
  stack depth.
- **Idle-state flags:** closed throttle, vehicle speed, ECT, crank and run phases, self-test,
  FMEM.
- **Free space:** runs of 0xFF inside 0x2000-0x9FFE that no code or data reaches. Checked against
  the census and the listing, not assumed.
- **The checksum routine at 0x786A:** its range and step, and a correction-word location.
- **Time budget:** states used by the hooked routine at idle against the PIP period. The patch
  must not push the interrupt past its window. Use io-timing.md's instruction costs.

### G1. The patch file and its application

- **Format** (D1), with a loader that has bounded size and depth (AGENTS.md).
- **`Session::apply_patch`:**
  - verify every old byte, write the edits, place the code, write the hook, then fix the
    checksum;
  - record everything as edits, so `undo_edits` reverts the patch;
  - give the same entry point to eec-bench, eec-run and the UI (one session layer).
- **Identity card:** shows the image as patched, with the patch file named and its edit count.
  It is still matched to its ledger for definitions where the bytes are unchanged.
- **Tests:**
  - a byte-identical round trip: apply, then undo, gives the original sha256;
  - a refusal on a wrong old byte;
  - after the fix, the checksum is zero and KOEO no longer reports code 15 on A9L.

### G2. The patch assembler (D2)

- **Encoder:** for the subset, with addressing modes as the 8061 decodes them (decode.rs is the
  reference).
- **Tests:** round trip through `eec-dis` for every opcode and mode in the subset, plus
  relative-jump range errors.
- **Banked addresses:** 8065 support is left for G7 (after V3).

### G3. Calibration-only lope on A9L

A patch file that only edits calibration (D6), with no code:
- detuned idle spark feedback (0x92F2 and 0x92D6);
- aggressive idle air loop gains;
- a lower desired idle.

Run it on the engine plant and record whether it hunts, at what frequency, and whether the
adaptive idle air (KAM) learns it away over a few minutes.

### G4. Ghost-cam code patch on A9L

- The routine at the G0 hook: D4's conditions, then D5's pattern on the final advance, then the
  original instructions the hook overwrote.
- Parameters in the patch's constant area, so changing R, N or T needs no reassembly.
- **Tests on the bench plant:**
  - with the patch inactive (above idle), SPOUT timing is identical to stock;
  - at warm idle, every Nth SPOUT is retarded by R degrees, measured on HSO 5;
  - no code 15;
  - no watchdog reset over 10 minutes at idle.

### G5. Measuring the lope; plant fidelity

- **An `idle-lope` routine:** warm start, settle, then 60 s at idle. It records:
  - rpm mean and standard deviation, and the dominant ripple frequency;
  - MAP swing;
  - lambda swing per bank;
  - the spark actually fired.
- **A/B runs:** the stock image against the patched image from the same snapshot. Results go in
  the routine log, and the UI shows two runs side by side, gated on there being two runs.
- **Plant fidelity:**
  - compare the ripple with what a real ghost-cam idle shows (sourced videos or logs, labelled
    INFERENCE);
  - if the `RECENT_SPARKS` mean smooths the pattern too much, make combustion torque per firing
    event in the plant;
  - that change belongs in the plant area, keeps every golden result, and follows AGENTS.md (no
    engine constants in code);
  - cross-check with the boost plan's B1 (manifold pressure as a state), which changes the same
    torque path.

### G6. Emissions A/B (after the emissions build)

- **Idle tests:** run the in-service idle tests (UK MOT natural and fast idle, US two-speed idle)
  and the type-approval cycles on stock against patched, and report the HC, CO and lambda cost.
- **Defeat-device check:** the emissions build's E6 comparison should flag the patch, because it
  behaves differently at idle than elsewhere. That makes it a positive control for E6.

### G7. RUTH (after EEC-V V4 and V5)

- **Research:** RUTH's spark path (the SAW width per PIP on HSO 8), its free space per bank, the
  four-bank checksum (its loops are traced in the ataff-definition evidence), and the misfire
  monitor (enable bytes, crank-acceleration threshold, counters, the P030x codes).
- **G2 for the 8065:** banked call and return, the bank-select byte, banked addresses in the
  patch file.
- **Patch:**
  - D7's default: the pattern bounded below the misfire threshold;
  - test that no P030x code sets over the idle routine;
  - repeat G5 and G6 on RUTH's Duratec.

### G8. Docs

- **A how-to in `emulator/docs/`:**
  - write a patch file;
  - apply and undo it;
  - read the A/B results.
- **Legal and emissions note** (D7).
- **`ledger-format.md`:** a section for the patch file format.

## 5. Risks

- **Interrupt timing.** Added states in the PIP path can push spark scheduling late at high rpm.
  D4 limits the patch to idle, but the hook itself costs a few states on every PIP. G0 sizes this.
- **Adaptive learning.** Idle air and fuel trims stored in keep-alive memory may learn the lope
  away. G3 and G5 measure it. A patch may need to freeze or bound that learning, which is another
  edit.
- **Free space.** "0xFF" runs can be data read by indirect code. G0 proves each run unreferenced
  before it is used.
- **Plant fidelity.** The simulated lope may not look like a real one until per-event torque
  exists (G5).
- **RUTH.** The misfire and catalyst monitors, the four-bank checksum and banked code make RUTH
  much harder than A9L. Do A9L first.

## 6. For the owner

1. **Patch format.** A patch file beside the ROM (D1), rather than saving a modified .bin. A
   patched .bin can still be exported from the session.
2. **Assembler.** A small one, round-trip tested (D2), rather than hand-assembled bytes.
3. **RUTH's misfire monitor.** Keep the pattern under it (D7), rather than disabling it.
4. **Order.** A9L first (G0-G6), RUTH after EEC-V V5 (G7).
