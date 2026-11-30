# N9XL1: the HSO0 pile-up that fills its CAM on a bare boot

Written 2026-11-30, after the CAM write reservation was built (branch `cam-reservation`,
`research/08-emulator-notes/audit-2026-11-30-traces.md` §1.4 "Status"). A follow-up job: find why
N9XL1 queues injector-off commands with no engine turning, and whether its watchdog reset is
real behaviour, an input the bare run lacks, or an emulator bug.

## What happens (FACT, traced in the emulator 2026-11-30)

`tests/eec_v_verdict.rs` boots every 8065 image bare, with no plant, for 2M instructions.
N9XL1 (`research/09-calibrations/N9XL1/roms/WANA AU1 (N9XL1N6).bin`, AU Falcon, catch code
WANA) now ends `watchdog-reset`. Before the reservation it ended `hlos-entered`, so it was
unhealthy then too.

1. **It reserves 15 of the CAM's 30 slots.** Each reservation runs under `pushp; di`: it waits
   for IOS b7, selects the slot in manual-load mode, sets 0x1B b7 and writes the slot.
   - `8:2894-28b2` (boot): slots 2-13.
   - `8:31bc-31d7` (the tick, command 0x96): slot 0.
   - `8:4c49-`: slot 1.
   - `8:741f-`: slot 18.
2. **The other 15 fill up.** By about step 249,000 they hold:
   - 12 commands 0x00, which drive HSO0 low, at times spread over the whole 16-bit master-timer
     turn (about 0.42 s; e.g. 20116 ... 61726 with the timer at 3905);
   - three HSOF expander commands (0x0F, 0x0F, 0x2F).
3. **The next command waits in the holding buffer**, because no slot is free and unreserved.
4. **The tick spins.** It opens with `jb B7,Ra,31bc` and waits for the buffer to drain. Nothing
   frees a slot before the 8065 watchdog runs out, so the module resets.

The reservations are the ROM's own, so the earlier 30-slot result was the wrong one. This job is
about step 2.

## What is already known around it

- In this family HSO0-5 are the injector channels (`research/05-hardware-io/boards/eec-v/
  rom-evidence.md` §1, GW §c). So the pile-up is "injector 1 off" events with no crank turning.
  NGIC9, NGICA and N9XJ6 also use HSO0-5 and have no firing table in a common encoding.
- PATS is on in N9XL1: cal byte `1:20BE = 01`. It uses the NGIC9 PATS code, and in that code an
  immobilised module drops PIP edges (ledger `[features] pats`, INFERENCE by code likeness).
- The sibling images NGIC9, NGICA2Z and N9XJ6D7 pass the same bare verdict (`OK`) with the same
  kind of reservations. They are the controls.
- `hlos-entered` before the change means the DUCE's limp-home countdown ran out. That is a separate
  sign that the bare run sends N9XL1 down a path its siblings do not take.

## Questions

1. Which code writes the 0x00 commands, and from what state: a scheduler, an injector-off
   routine, a PATS path, or the DUCE/HLOS path?
2. What times does it compute, and from which inputs? Are they offsets from a PIP period that is
   0 or stale on a bare boot?
3. Do the siblings run the same code and stop short, and if so, at which test?
4. Would a real WANA module on a bench, with power and no crank, do the same? This is settled by
   the ROM's own logic, not by a guess.
5. Is anything in the emulator wrong on this path? Candidates: an input read (A/D, LSI, PATS
   transponder), timer arithmetic, or the CAM's order or timing (manual writes land at the 0x1F
   write, not when the carousel reaches the slot).

## Steps

1. **Find the writers.** Log every 0x0D write with a 0x00 command, with `bank:pc`, the time word
   and the master timer. Use the debugger's write breakpoint on 0x0D (`src/debug.rs`) or a probe
   test in research. Disassemble each site with `eec-dis`.
2. **Trace the time.** Follow each site's time word back to its inputs, and label them FACT /
   INFERENCE / UNKNOWN as AGENTS.md asks.
3. **Diff against N9XJ6D7.** It is the closest sibling and passes. Run both to the same point and
   find the first branch that differs.
4. **Check PATS.** Find whether N9XL1 is immobilised on the bare run, which input decides it, and
   whether that leads to the pile-up.
5. **Decide.** One of the following, written into the research note and the ledger's `src`:
   - **The ROM's own behaviour with no engine.** The verdict stays, and the ledger says why. If a
     real bench condition would avoid it (for example a PATS key present), name that condition and
     test it.
   - **An input the bare run lacks.** Give the ledger the generic setting a real bench provides
     (`[machine]` or `[plant]` keys), not a hold.
   - **An emulator bug.** Fix it in the core with a test, and regenerate the evidence files.

## Rules

- AGENTS.md's research and simulation rules apply.
- No pokes, patched images or held inputs as the fix. They are allowed as labelled experiments
  only.
- The verdict and census evidence change only with the cause written down.
- Do not tune the CAM to make N9XL1 pass. The reservations are FACT from its own code.

## Done when

- The writer of the HSO0 commands and the inputs to their times are traced and labelled.
- N9XL1's bare verdict is explained in the ledger (`[catalogue] emulator_support`) and in the
  research note, or fixed at its cause.
- Any emulator fix has a test.
