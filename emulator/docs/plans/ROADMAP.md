# Roadmap: what is done, what comes next, and the rules for the agents that build it

Written 2026-11-25 so the work can continue on another machine. This file and the plans it links
are the source of truth for the build order and the owner's decisions. Update it when either
changes.

## 1. Where things stand (2026-11-27)

Everything below is on `main`, except where marked.

- **EDIS E4: done.** ANY1 (58665f2f, 1993-94 Explorer/Ranger 4.0 OHV, EDIS-6) is a full engine
  profile in the core and the UI. It starts, idles, closes the loop, runs KOEO and KOER, and has a
  phase strip. Plan: `evidence/edis-e4/build-plan.md`.
- **Engine profiles: done.** Each has an engine file, a vehicle file, tests and shots, and was
  reviewed and fixed.
  - **VET1:** 50a1cbf8, 1994 Explorer 4.0 auto, EDIS-6.
  - **T4J1:** CZAW0-e708e5b1, 1994-95 Thunderbird SC 3.8, EDIS-6, with its Roots supercharger
    (boost B2).
  - **ANTI:** GHAJ0, Escort RS Cosworth small turbo, EDIS-4, closing its own boost loop on the
    turbo (boost B3-B4).
- **EEC-V V2 and V3: done** (merged 2026-11-25): RUTH boots, runs its main loop, opens with its
  definitions in the UI, and (started early) starts, idles and closes the loop on the engine plant.
- **Boost B0-B6: done** (merged 2026-11-26, `boost-model.md`): engine files read at run time,
  manifold pressure as a state, the induction solver, the Roots and turbo parts, the Dashboard's
  MAP dial, boost and injector duty bars. Open: spark and torque at boost wait for EP4 (the plan's
  open item 7); shots 142-151 and the Dashboard retakes are owed to the macOS harness.
- **N1, physical breathing for naturally aspirated engines: built** (2026-11-27,
  `na-breathing.md`): the five naturally aspirated engine files give their intake in `[induction]`
  and the plant breathes through `induction::Passthrough` on it (wide open 97 to 99 kPa, where the
  legacy divider gave 69 to 82); GUFB, ANY1, FTE1 and RUTH gained `[plant] isc_flow` from their own
  ROMs. RUTH's barometric learn settles at 29.89 inHg and its 0.75 load threshold is reached.
  Open: efficiency against engine speed (idle vacuum 21 to 22 inHg), bores still PLACEHOLDER.
- **EEC-V V4: done** (built on `eecv-v4` 2026-11-26, merged to `main` 2026-11-27): the `[machine]`
  keys and capabilities (V4a), FTE1 on the engine plant (V4b), EDIS recovery and the cam line (V4c),
  PATS routes, lamp and transponder (V4d), the DUCE on the 8065 and HLOS (V4e), stored codes from RAM
  (V4f), FTE1's extra inputs held in range (V4g) and the Pinout tab (V4h); each with Fable's design
  and review. Open: shots 128-141 owed to the macOS harness; FTE1's HEGO network (its downstream
  sensors wait for it), an automatic vehicle file (its range sensor), VSS/OSS capture and the
  8065's A/D 13-15; a Pinout shortcut. Build plan §V4a-V4h "Built" notes.
- **Cold-start plant: done** (merged to `main` 2026-11-27, with the fixes of `cold-start-fixes.md`; from
  `research/05-hardware-io/boards/eec-v/fte1-cold-start-v4r.md`): byte 0x18 reads the 8065 HSO pins
  (0f437ea); fuel by injector opening into ports, a port fuel film (v, tau, u curves and
  `fuel_film_ref_rpm` in the engine files), a starter torque curve and catch on combustion, per-charge
  air, `cid_rise` (4effc30..05305ed). Every engine-plant strategy starts on combustion from -30 to
  90 C. Items 1-5 of the open list were traced (FTE1, VET1, ANY1 and T4J1 research notes, 2026-11-27)
  and fixed on `claude/busy-gauss-4n3rk0` by `cold-start-fixes.md` F1-F11: the film is held in
  engine cycles only from `fuel_film_ref_rpm` up (its stretch below 1000 rpm was the cause of the
  slower FTE1 catch, the VET1 -30 C stall and the ANY1 Underspeed entry); the checks that read at
  an instant the module does not decide now read as a datalogger would (FTE1's swing window and
  spark bracket, VET1's open-loop and rev-limit samples, the cold-start routine's lambda after the
  loop closes, T4J1's cold idle as the ROM's own schedule and loop); the phase tracker holds a
  moment of open loop on the way into closed loop as it already did on the way out. **Still open:**
  1. v and tau below 0 C are now INFERENCE from Qi Ma 2005's measured cold starts (-25 to -15 C,
     the plant's film law fitted per cycle; `evidence/cold-start/film-sources.md` section 6); -30 C
     is carried 5 C past the coldest test, tau holds only with u 0.36, and the plant has no fall of
     v with injected mass (a cold crank shot's vapour about twice the measured). SAE 950067
     (Shayler, Teo and Scarisbrick, to -30 C and against speed) would close it; it is paywalled.
     The starter free speeds are set so each engine cranks at about 200 rpm (Ford spec 140-220); the
     film's speed law above 3000 rpm is unsourced.
  2. The plant terms the traces named (`cold-start-fixes.md`, "Not in this round"): the engine's
     inertia in the engine file, the idle-air split against the calibrations' closed-throttle air,
     cold friction and best-torque spark, cooling on a 0 mph dyno hold, a hot first-cycle vapour
     share, the dashboard's `closed_loop` with the tracker's debounce.
  3. Done 2026-11-27: FTE1's after-start tables (1:2B12, 1:2AC2, 1:2A72) with their normalisers,
     the crank function 1:28A0, the closed-loop delay 1:56C6 and RAM 0x1682 are in its ledger; the
     `[phase]` after-start timer waits for an FTE1 phase profile. The plant reads its inertia from
     the engine file (a named stand-in where the file says UNKNOWN).
  `engine_natural` pins a Linux and a macOS hash per run (2026-11-27); the macOS ones are not
  recorded yet: the test fails on a Mac once, printing the three values to paste beside the Linux ones.
- **Assembler A0-A4: done** (built on `claude/intelligent-heisenberg-75ba8u`, merged to `main` 2026-11-28)
  (`assembler.md`): `src/asm/`, `eec-asm`, `eec-dis --asm`. Every decodable form of both CPUs
  round-trips byte for byte, as do A9L, P3M, all four banks of NGIC9 and the `sfr-0x100` program;
  assembled programs run on both cores. Ford's own syntax was found in the Software Manual (ch. 3
  and 10) and recorded in the plan and `research/03-instruction-set/`. Open: A5 (a Ford-syntax
  mode, multi-bank images, local labels, macros, UI pane).
- **Analysis workbench port** (`analysis-workbench.md`, `strategy-compare.md`). The program
  database, debugger in the core, hex workspace with read heat, ledger drafting, call graph and
  strategy compare were built on `claude/youthful-pascal-u5s7u8` (22-23 Nov). That branch shares
  no history with `main` (restarted 27 Nov), so it is ported phase by phase in the plan's order:
  AN0 → DBG1 → HX1 (with CMP1) → LW1 → LW2 → HX2 → HX3 → AN1 → CMP2, CMP3. **AN0 ported
  2026-11-29**, with 8065 images (banked locations, jump tables in the wide banked walk); **DBG1
  ported 2026-11-29** (the debugger in the core, banked on an 8065, the UI on it); **HX1 and
  HX2 ported 2026-11-29** (region map, inspector, notes, read heat, data information, find and
  the image's checksum, banked; the Hex window; the UI's watchpoints, step over and step out; a
  faster tap); **LW1 and LW2 ported 2026-11-29** (the lookup census with heat, probes, sweeps
  and axes; the ledger draft written in place, `reverify`, the Authoring window; banked on an
  8065, proved on A9L, T4J1 and RUTH); **AN1 ported 2026-11-30** (backward slices, the RAM
  value search and the call graph in the session and eec-bench; the Program window, the
  references tooltip and the coverage strip; banked, proved on A9L and RUTH; lookup returns
  carry their bank, so `axis` and `lookup_details` work on RUTH and its stubs 8:26BA and 8:271D
  verify); CMP1 (the two-image compare) not yet, the rest open. The key walk's call sandbox now also runs with memory expansion on and the start-up's
  data bank (it had measured a `rombank n; call` in bank 8). The 8065 keys moved to scheme 4 and
  every 8065 ledger was re-keyed, 2026-11-29 (`strategy-identity.md` §7.1).
- **Explicit state machines X1-X8** (`explicit-state.md`), **AGENTS.md** and
  `code-quality-findings.md`. AGENTS.md was added from GitHub 2026-11-25 and is the owner's
  architecture rule.
- **Library additions:**
  - **PYAF2:** 2002 Explorer Sport Trac 4.0 SOHC, EEC-V.
  - **Sierra/Scorpio 2.0 DOHC:** 8BAB and 8BAC, EEC-IV, catalogue rows 54 and 55 (stubs). 8BAB passes
    the health check. 8BAC fails it: its boot finds memory at 0x1E00 in the emulator and jumps
    through an empty vector at 0x1FF2 (`roms/MANIFEST.md`). A setting for what answers at 0x1E00
    is open.
  - **RUTH/ATAFF static evidence:** Mondeo 2.5 V6, EEC-V, in
    `research/05-hardware-io/ataff-definition/`.
  - **The Scorpio 2.9 24v hunt report:** `research/09-calibrations/roms/wanted-scorpio-24v.md`.
    No public BOA or BOB image exists. The best lead is eectuning t=20345: the EXIT (BOB) and RUTH
    reads are attached there but need a login.
- **Plans written, not built:**
  - `evidence/eec-v/build-plan.md`: EEC-V V2-V5, **re-baselined 2026-11-25**. Its §0 holds the
    baseline, the build order, RUTH's acceptance in each phase, the research deltas and the
    AGENTS.md items. Its "Build order" list at the end of §3 gives the step ids.
  - The early research for V2-R..V5-R (`research/02-processors/8065/v2-groundwork/`,
    `evidence/eec-v/plan-deltas.md`).
  - `emissions-cycles.md`: E1-E6, with the regulation data in `emulator/definitions/cycles/`.
  - `ghost-cam-patch-lab.md`: G0-G8.
  - `library-view.md`: L1-L4.
  - `faults.md`.

## 2. Build order (owner, 2026-11-25)

1. **Re-baseline the EEC-V plan: done 2026-11-25** (branch `eecv-plan`).
   - It re-found the E4 pointers and adopted all 108 research delta rows (97 from the notes, 11
     from the research review fix), deciding between them where two conflicted.
   - It made RUTH the lead acceptance image, with PYAF2 second, and added the RUTH full build.
   - It assigned every AGENTS.md finding to a build: a new V2-0b for one runtime layer and the
     renames, and items in V2b, V3a-V3d, V4a-V4c, boost and emissions. The table is in
     `code-quality-findings.md`.
   - The boost and emissions plans were amended to match: data-driven engine, vehicle and exhaust
     data, and no compiled rows.
   - `.claude/workflows/eecv-plan-rebaseline.js` stays as the recipe if the plan has to be
     re-baselined again.
2. **EEC-V V2 then V3: done 2026-11-25** (branch `eecv-v2`):
   - V2: RUTH boots and stays in its main loop with no watchdog restart.
   - V3: RUTH's definitions load in the UI.
   - Started early at the owner's request: RUTH starts, idles and closes the loop on the engine
     plant, in the core and the UI (build plan §0.5, "Started early").
3. **Boost: done 2026-11-26** (`boost-model.md` B0-B6):
   - a turbo with ANTI's own wastegate loop;
   - a Roots supercharger for T4J1;
   - the engine constants move out of the code into definition files (AGENTS.md rule 2).
4. **EEC-V V4,** on the data-driven engines boost leaves. Then the **RUTH full build**: run-based
   tracing, the complete engine profile, and a comparison with the Cosworth 2.9 24v. Then **V5:**
   RUTH as a full profile in the UI. BOB waits for a dump. **RUTH full build R1-R8 and V5a done
   2026-11-28** (`ruth-full-build.md`; V5a's numbered macOS shots wait for a Mac run); its
   follow-ups R9-R13 are scheduled there.
   - **RUTH on a BOB engine** (`ruth-on-bob.md`, owner 2026-11-28): run RUTH on the Cosworth
     2.9 24v BOB engine as real swaps have, reproduce how badly it runs, trace why, then work out
     the tune (B0-B7). The end goal of the RUTH work. Order with R7 and R8: owner to decide.
5. **Emissions-test routines** (`emissions-cycles.md` E1-E6).
6. **Then:**
   - the faults build (`faults.md`);
   - the library view (`library-view.md`);
   - the scan-tool panel: DCL, and OBD-II over SCP (`scan-tool.md`, written 2026-11-28; SC0-SC8
     **built 2026-11-28** at the owner's request, with the Flash codes tab, every code's
     description and RUTH's bus self-test (R10); the numbered macOS shots wait for a Mac run);
   - the virtual dyno: power runs, torque and power graphs, A/B compare (`dyno.md`, re-baselined
     2026-11-28; D1 with D3, then D4; owner decisions 5 and 11-15 in its §10 before D1);
   - the ghost-cam patch lab (`ghost-cam-patch-lab.md`);
   - **Workspace tabs** (`workspace-tabs.md`, owner 2026-11-30): the main window's tab strip
     (Emulator, Instruments, Tables, Curves, Constants, Edits, Hex, Authoring), each tab
     torn off into its own window by a drag. W1-W3, before the editor's CE1.
   - **The calibration editor** (`constants-editor.md`, written 2026-11-30 with Fable's design,
     owner decisions D1-D10 taken): edit any value (constants, flags, tables, curves, raw bytes)
     on the running module, and File > Save / Save As… for the edited image. CE0 (the core edit
     layer) first; CE0-CE2 answer "where do I change a strategy's constants".
   - **N9XL1's HSO0 pile-up** (`n9xl1-hso-pileup.md`, written 2026-11-30): since the CAM write
     reservation, N9XL1's bare boot fills its 15 free slots with "injector 1 off" commands and
     resets on the watchdog. Trace why, against the passing N9XJ6D7.
   - **NGVC0 and NGVB5 full ledgers** (`ngv-ledgers.md`, written 2026-12-01): the AU2 Falcon XR8
     5.0 modules 22NA (automatic) and 22CA (manual), filed as stubs, traced into full ledgers with
     the forum definitions (`defs/`) as leads only. Neither image passes its own ROM checksum.
   - **Open issues after the Cosworth 24V plant work** (`open-issues-2026-12-01.md`, written
     2026-12-01): what the BOB engine, EGR, A/C, VIS and cold-start work left open, each with its
     evidence and what would settle it. First: the held cold-start build (A9L still stalls cold).
   - **Tool-gap audit** (`tool-gap-audit.md`, written 2026-12-01, owner): agents keep writing their
     own Rust and Python to drive the emulator and examine ROMs. Audit every such script, rank the
     missing `eec-bench` tools (sweeps and batch runs, plant-parameter overrides, plant-state
     probes, scenario checks, cross-image alignment), and tighten `agent-tools.md`. Research
     first; the owner picks the tools to build.
   - per-OS hashes for `tests/engine_natural.rs` (owner, 2026-11-27): **built 2026-11-27** (a
     Linux and a macOS pin per run, picked by `target_os`). The macOS values were recorded
     2026-11-30. Open: the Linux pins are stale (they predate 5c9a4f05, 4d12320b, a0e1efae and
     audit batch A) and must be re-recorded in the cloud sessions' Linux. Docker `rust:1.91` no
     longer reproduces them.

**The AGENTS.md decoupling is interleaved** (owner decision): each build fixes the violations in
the areas it touches, as step 1 assigns them. There is no separate refactor pass.

## 3. Owner decisions and open questions

Each plan lists its own questions with defaults; the defaults stand unless the owner answers.
The ones that matter most:

- **EEC-V:**
  - a crystal key in V2;
  - group files converted beside themselves on open, keeping `.group.toml.old`;
  - group images at 5 M states/s until V3c/V4a.
- **Boost:**
  - hardware data-driven (step 1 changes the old compiled-rows default);
  - T4J1's tests move by name;
  - a seventh Dashboard dial for MAP;
  - "Wastegate stuck shut" and "MAP sensor unplugged" fault switches.
- **Emissions:** nine defaults in §7 of its plan, for example: the driver at the 20 ms routine
  poll, vehicle data in each ledger, the standard picked from market and model year, and WLTP
  gears per UN R154.
- **Ghost cam:**
  - a patch file beside the ROM;
  - a small assembler;
  - RUTH's misfire monitor kept under its threshold;
  - A9L first.
- **Library view:** Q5, which file extensions to list (default `.bin` only).
- **EEC-V D11** (build-plan §6 question 4): one group with several identity keys (CDAN4 gives
  12). The default keeps today's identity scheme with a tie rule; the alternative masks immediate
  operands in 8065 keys, giving one key per group.
- **RUTH's ignition (settled by a run, 2026-11-25):** its owner describes "internal coil
  drivers (no EDIS module)"; the run shows an EDIS-6 SAW protocol with multi-spark on HSO 8,
  read by a stage that counts the last pulse (`saw_counter = "restart"`). The Mondeo workshop
  manual confirms it: the PCM decodes the 36-1 crank sensor into PIP and triggers the coil
  pairs, with no separate module (`research/05-hardware-io/ataff-definition/ignition-hardware.md`).
  The plant models it as EDIS-6 with that counter.

## 4. Rules for agents

These are the owner's standing rules. Every build or research prompt carries the ones that apply.

- **Architecture:** AGENTS.md, which is non-negotiable.
- **Reverse, don't refuse:** anything the ROM decides (messages accepted, replies, a bit, PID or
  scale's meaning, behaviour at another rate) is traced or run, never left UNKNOWN. UNKNOWN is only
  for host or hardware facts, bounded by the code and labelled INFERENCE. Label every value FACT,
  INFERENCE or UNKNOWN with its source.
- **Every strategy usable from the UI.** Never "UI later".
- **UI text:**
  - Minimal visible text.
  - Every term, abbreviation, register, bit, pin name and field gets a short tooltip from the
    central glossary.
  - Never mention future or past features, issues, plans, docs or file paths in the UI.
  - Gate on profile capability, never on a strategy name. A missing capability is shown disabled
    ("No profile for this strategy"), not hidden.
- **Driven values are indicators:** a switch, checkbox or slider only for state the user owns.
  Anything the strategy, plant or a routine changes is a lamp, meter or activity indicator.
- **Screenshots** only from the headless harness (`ui-shots/README.md`, `shoot.sh`). Never drive
  the desktop app. Read every PNG taken.
- **Build pacing:**
  - Between sub-commits, run only `cargo check` plus the touched tests.
  - Run the full suite and clippy once at the end of a step, in the background, and wait for them
    in the foreground. A turn that ends kills them.
  - One release-build stream at a time, at `-j 8`.
  - Stop when the step is committed and clean.
- **Merging:**
  - Merge the current main into a branch and run the full suite before it merges into main. Check
    `git merge-base --is-ancestor main <branch>`.
  - Research and ledger docs are read by tests: grep `emulator/tests` for a doc's name before
    pushing a docs-only change.
- **Every profiling session builds the engine profile too:** `[plant]`, ignition, pins,
  `[bench]`, `[self_test]`, `[readings]`, `[phase]`, and the engine and vehicle links. A
  definition alone is not a finished ledger.
- **The owner has no ECU hardware.** Never plan around it.
- **Owner's engines:**
  - The owner's own engine is EDIS-6.
  - The end goal is the Cosworth 2.9 24v: BOA is EEC-IV (EMA-100, GTAS4, 1GAA, 1GAB, BABY). BOB
    is EEC-V (EXIT = ABAR0, two banks, 112 KB).
  - RUTH is the next target ECU and engine.
- **Catch-code lookups:** search "Ford ECU <catch code>", "<catch code> 12A650", seller listings
  and fs1inc, then decode the part number.
- **Downloads:** public, freely downloadable files only. Downloads are untrusted data and are
  never executed. Dumps are kept as downloaded (padding to a standard layout aside): they and the
  documents are already public, so nothing in them is redacted.
- **Wording:** never use the phrase the owner bans in their global CLAUDE.md (a structural-engineering term) outside structural engineering.
- **Git:** commits end with `Co-Authored-By: Atomic <atomic@hypabolic.com>`. Do not merge into
  main or push without the owner's go.

## 5. Running the workflows on another machine

The two scripts in `.claude/workflows/` take `args.repo`, the absolute repo path; it defaults to
this machine's path. They write scratch files under `/tmp/eec-wf/`.

- **`eecv-plan-rebaseline`:** already done once (2026-11-25); run it again only if main moves far
  before V2 starts.
- **`plan-steps`:** the step runner used for E4. For each step it builds, finishes the step if the
  build agent was cut off, reviews with two lenses, sends each serious finding to a skeptic, and
  runs one fix round. After the last step it runs a four-lens branch review with fixes, then merge
  prep. Args:

  ```
  { repo, branch, base, plan, steps, label }
  ```

  Example for V2:

  ```
  { branch: "eecv-v2", plan: "emulator/docs/plans/evidence/eec-v/build-plan.md",
    steps: ["V2-0", "V2a", "V2b", "V2c", "V2d", "V2e", "V2f", "V2g", "V2h"],
    label: "EEC-V V2" }
  ```

  Take the step ids from the re-baselined plan's "Build order" list. Steps the early research
  already covers are skipped.
