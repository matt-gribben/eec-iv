# Plan: strategy engineering (verified C, extending a strategy, and a custom ROM)

**Status:** future work, written 2026-11-19. Nothing below is implemented. It builds on the
[definition workbench](./definition-workbench.md) (identity, discovery, probes, ledger, remap) and the
[ignition plan](./ignition-edis.md) (TFI and EDIS-4/6/8 with any cylinder count).

## Goal

Go past calibration in three steps, each useful on its own:

1. **Lift a strategy to C** that is proven to behave like the original, routine by routine. This is
   for understanding and documentation, and it is how the strategy's logic becomes reusable.
2. **Extend a strategy** the way aftermarket ECUs are extended: new features in free ROM, hooked
   into Ford's code, tested in the emulator before a car sees them.
3. **Write our own strategy** and run it on EEC-IV hardware: an EEC-IV turned into an open
   engine controller.

The emulator is what makes this practical. Every step can be checked against the original code
running in the same machine, from the same snapshot, with the same inputs.

## Track A: lifting a strategy to C, checked against the emulator

**What "done" means for a routine:** its C version, run on the host from many recorded entry
states, writes the same RAM and registers and returns the same way as the emulator running the
original. That makes the routine's C a FACT, by the same standard the rest of the research uses.

### How

- **Units:** routines between call boundaries, taken from the identity walk's code map and call graph (`src/identity.rs`). Names and units come from the strategy's ledger.
- **Lifter:** decoded 8061 instructions, then a small intermediate form with explicit flags (carry, overflow, sticky), then C. Fixed-point idioms (`sml2w`, `divw`, 32-bit shifts, saturation) become named helpers, so the C reads as arithmetic and not as flag juggling.
- **Entry states:** recorded during the built-in routines (cold start, city drive, WOT, …). At each call to the routine the hook snapshots the registers and RAM it reads. That needs the caller records from workbench phase 2. Random inputs then extend the coverage:
  - inputs in each variable's observed range;
  - the edges of that range;
  - signed boundaries.
- **Harness:** a separate crate (it may use a C compiler through `cc`; the emulator core stays dependency-free). For each case it does two things:
  - runs the emulator from the snapshot until the routine returns;
  - runs the C function on a copy of the same memory.

  It then compares every byte written. A mismatch reports the input, the first differing address, and the instruction where the emulator wrote it.

### Hard parts, and what to do about them

| Problem | Handling |
|---|---|
| Hand-written assembly: shared exits, jumps into the middle of routines, inline call arguments (`#args`), jump tables | Lift at the level the code is written. A shared tail becomes a helper; an inline argument becomes a C argument. The identity walk already finds argument counts |
| Interrupts, HSO scheduling, PIP capture, timer reads | Keep these as a **driver layer** described, not lifted: C calls intrinsics (`hso_schedule(ch, time)`, `timer_now()`) whose behaviour the emulator defines |
| Background-loop timing (a routine whose result depends on when it ran) | Test such routines in whole-loop context, not alone |
| Compiling the C back to 8061 | Not part of this track. No public C compiler targets the 8061. Lifted C explains the strategy and seeds Track C; it does not rebuild the ROM |

**Proof:** A9L's spark path (Saftot from its inputs, through tables 0x9574/0x95C4 and their modifiers) lifted, readable, and matching the emulator on every entry recorded in the built-in routines plus 100,000 random cases.

## Track B: extending a strategy (aftermarket-style)

### Mechanism

- **An 8061 assembler** (`src/asm.rs`), the inverse of the decoder.
  - **Proof:** re-assembling every instruction the identity walk reaches in all 113 public images gives the original bytes.
- **Patches as text files:**
  - the hook sites, each with the original bytes expected there (the patch refuses an image that differs);
  - the new code in assembly;
  - the RAM and ROM it claims.

  A patch is applied as a set of edits to the loaded image, never to the source file, using the workbench remap layer. The checksum is fixed the same way, and the result is exported as a new image.
- **Distribution:** a patch file holds our code and hook addresses, not Ford's bytes. It can be shared without the ROM and applied to the user's own dump.
- **Resource budget**, measured in the emulator before writing a feature:

  | Resource | How it is found |
  |---|---|
  | Free ROM | Unreached, fill-like regions from the identity walk |
  | Spare RAM | Addresses never written across all routines. INFERENCE only, so claims are checked by running |
  | CPU time | The background loop's period and idle margin under load (WOT at red line is the worst case) |
  | Spare pins | Unused HSO and LSO channels and A/D inputs from the strategy's plant profile, checked on the board's pinout |

### Candidate features (roughly easiest first)

1. **TFI to EDIS conversion on a TFI strategy.** On GUFB/A9L this is two calibration bytes (Hphidres 0x9449, PIPsC 0x9E61) plus CID for sequential fuel. It is already shown in the emulator ([ignition-by-strategy.md](../../../research/09-calibrations/ignition-by-strategy.md)), and it is directly useful for EDIS cars. It enables A9L's dormant EDIS mode, which sends no SAW while cranking ([ignition-edis.md, "Two kinds of EDIS strategy"](./ignition-edis.md#two-kinds-of-edis-strategy)); whether cars were converted this way in practice is not sourced.
2. **Spark and fuel cuts:** rev-limiter style, launch control, flat shift.
3. **Wideband closed loop** on a spare A/D input, with a λ target table.
4. **Boost control** on a spare output driver.
5. **A speed-density fuel model** as an alternative to MAF.
6. **Data logging:** a stream of chosen RAM variables over the diagnostic link or J3.
7. **Replacing a subsystem:** for example the idle controller, written in Track C's language and called from Ford's background loop.

**Proof:**
- A feature patch (launch control, say) runs through a routine in the emulator and passes the strategy's own checksum.
- With the feature inactive, an A/B run against the stock image matches byte for byte, apart from the patch's own RAM.

## Track C: our own strategy on EEC-IV hardware

### Toolchain

- **Language.** Choose after Track A shows which idioms the code needs. In order of effort:
  1. assembly with macros (Track B's assembler);
  2. a small compiled language or a C subset aimed at the 8061;
  3. an LLVM back end.

  Recommendation: 1 to start, with 2 for the logic layer once its shape is known.
- **Development loop:** build, run in the emulator against the engine simulator and the routines, then on a real module via a J3 ROM emulator ([`research/11-j3-interface/`](../../../research/11-j3-interface/), the J3 Bridge).

### Start as a fork, then replace

1. **Fork.** Keep Ford's reset, interrupt, HSO and A/D driver code, which is the hardest to get right and the most dangerous to get wrong. Replace the strategy logic above it.
   - A fork contains Ford's code, so it is for the owner's own module only and cannot be published.
2. **Clean-room drivers.** Write each driver from the research notes and from observed behaviour, never from Ford's code, and document how it was written. Each one is swapped in and checked against the original in the emulator. When the last one is replaced, the ROM is entirely ours and can be shared.

### Milestones

| Milestone | Delivers | Proof |
|---|---|---|
| M0 | Boots, services the watchdog, toggles an output | Runs in the emulator, then on a bench module |
| M1 | Reads PIP, computes RPM, drives SAW at a fixed advance (EDIS) or SPOUT (TFI); no fuel | The EDIS model fires at the commanded angle across the RPM range |
| M2 | Open-loop fuel from tables (MAF or speed-density), spark tables | Matches a target AFR on the engine simulator across the routines |
| M3 | Closed loop, idle control, warm-up and cranking enrichment | Cold-start and city-drive routines pass |
| M4 | Diagnostics, logging, a live-tuning protocol | A front end (the workbench UI) tunes it live |
| M5 | Runs a car | Bench HIL first, then a supervised engine run with fail-safes (rev and injector cut, LOS-safe spark) |

### What the hardware sets

- **Pins and drivers** are fixed by the board: injector drivers, the SPOUT/SAW driver, the low-side drivers, and the A/D channels it brings out.
- **CPU and RAM.** The 8061 is slow and has little RAM, so budget every feature (Track B's measurements).
- **Board knowledge** is needed per module (the A9L box, the EMA-100):
  - the pin map;
  - the custom ICs' behaviour;
  - keep-alive memory;
  - J3.

  Much is in the corpus. The rest comes from watching Ford's code use the hardware in the emulator, and from the bench.
- **Emulator timing fidelity** matters wherever our code depends on timing; the real module is the final word.

### Idea for later: hardware in the loop

The engine simulator could drive a real module's inputs (PIP, A/D, IDM) through a stimulator
board and read its outputs. Our ROM, or Ford's, would then run on real silicon against a simulated
engine before it runs a real one.

## Order and dependencies

| Work | Needs |
|---|---|
| Track A | Workbench phase 2 (caller records) and the ledger names (phase 4) |
| Track B | Workbench phase 5 (edit, checksum, export) and the assembler |
| Track C | Track B's assembler, the ignition plan's E1-E3, and the J3 Bridge for real hardware |
| TFI-to-EDIS conversion (Track B feature 1) | Only the ignition plan's E3. It can come first |

## Rules that carry over

- **Never touch the source image.** Patches and new ROMs are exports.
- **Every claim carries evidence.** A lifted routine, a patch's "no change when inactive" and a custom ROM's behaviour are each backed by a reproducible emulator run.
- **Safety:** nothing runs an engine before it has passed the emulator routines and a bench test. A custom ROM ships with fail-safes enabled by default.
