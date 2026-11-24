# Plan: make the implicit state machines explicit

**Status:** planned 2026-11-24. X1-X7 built on branch `claude/admiring-ramanujan-9f8a6c` (§2.5, §3.6, §4.4, §5.4, §6.1); X8 examined and left as it is, with its reasons (§6.1).

Scope: places where a component's state is spread across several `bool` / `Option` fields (or across call sites), so that
impossible combinations can be represented and the transition rules are not written down in one place. Each item turns
that into an enum (or an `Option` of a grouped struct) with its transitions in one function. No behaviour changes: every
item is a refactor, and the existing tests are the oracle.

Labels, as in the other plans:
- **FACT**: `file:line` as read on 2026-11-24 (merge `f5d7b00`).
- **INFERENCE**: reasoned, with the reason given.
- **UNKNOWN**: not established.

---

## 0. Summary

| Item | Where | Today | Target | Size | Value |
|---|---|---|---|---|---|
| X1 | `ui/src/app.rs` | `running: bool` + `stop: Option<StopReason>` | `RunState { Paused, Running, Stopped(StopReason) }` | S | High |
| X2 | `src/engine.rs` (+ 39 writes in tests and UI) | `ctl.mode` written from 17 sites; `prev_mode` detects outside writes; `stalled`, crank counters loose | Mode private to `EngineSim`; one `enter` with per-transition entry actions | L | Highest |
| X3 | `src/session.rs`, `ui/src/machine.rs` | `image` / `state` (and ~8 `Machine` fields) are `Some` together by convention | `Option<Loaded { .. }>` | M | Medium |
| X4 | `src/ignition.rs` `EdisModel` | sync and LOS/SAW timing in 10 loose fields; `lose_sync` copies 8 counters across a rebuild | `Sync` and `Timing` enums, `EdisStats` | M | Medium |
| X5 | `src/power.rs` `ModulePower` | `key` + `hold: Option<Hold>` kept in step by hand | private `Key::Start(Hold)` | S | Low-medium |
| X6 | `src/cart.rs` | `uart_mode` duplicates `Phase::Stopped`; slot-direction fields loose; dead `Frame.collided` | `Mode { Uart, Cart }`; `SlotIo { Tx, Rx }` | M | Low-medium |
| X7 | `src/dcl.rs` `DclHost` | `current` + `active` replaced together | `Receiver { Preamble, Block{..} }` | S | Low |
| X8 | `src/periph.rs`, `ui/src/machine.rs` | `hsi_hold` + `hsi_hold_valid`; `resume_pc` + `skip_bp_at` | `Option<HsiEvent>`; optional `Resume` enum | XS | Low |

Order: X1 (proves the pattern on a small, well-tested piece), X2, X3, X4, then X5-X8 as cleanups. Each item is its own
commit (or short series) and leaves `cargo test` green; none depends on another.

**Not in scope (decided, 2026-11-24):**
- `src/phase.rs` `PhaseTracker`: it records what the strategy's RAM says each millisecond. Enforcing legal transitions
  would hide real strategy behaviour. It stays an observer.
- `src/routine.rs`: `RunStatus` + `Pending` are already explicit. They are the model for this plan.
- The watchdog (`periph.rs` `wd_age` / `watchdog_expired`), `TfiModel::los`, and the CART UART's `tbe` / `rbf` /
  `overrun`: simple latches, or mirrors of hardware register bits that the CPU reads as bits.
- The menu's `can_*` booleans (`ui/src/menus.rs`): derived snapshots, not state.

---

## 1. Rules for every item

R1. **Refactor only.** No test changes their expected values. A test that has to change does so only because the field it
poked became private (mechanical rewrite to the new method), and the commit says so.

R2. **Transitions in one function.** Each state type gets one `enter` / `set` that performs the entry and exit work.
Nothing outside the owning module assigns the state field.

R3. **Readers keep a cheap view.** Where the old field is read widely (`ctl.mode`: 128 reads), keep a `fn mode(&self) ->
EngineMode`-style accessor returning the old public tag, so readers change by `s/.ctl.mode/.mode()/`.

R4. **Snapshots and replay keep working.** `Session` snapshots clone `State` and the plant, and a command log must replay to
the same machine. The new types must be `Clone` and carry exactly the information the old fields did.

R5. **Docs.** Doc comments move to the variant they describe; `README.md`'s Layout table changes only if a file's role does.

---

## 2. X1: the UI's run state (`ui/src/app.rs`)

### 2.1 Today (FACT)

- `EecApp::running: bool` (app.rs:344) and `EecApp::stop: Option<StopReason>` (app.rs:360). The doc on `stop` says
  "Run, Step, Reset, Key cycle and Open clear it".
- Writers: `open` path (app.rs:689-691: both), `start_run` (744, 748: both), `pause` (756), `step_once` (825-826: both),
  `reset` (847: `stop` only, a run in progress keeps running), `after_key_cycle` (871: `stop` only), `stopped`
  (1122-1123: both).
- `run_chip(has_rom, running, stop)` (app.rs:275) matches `(true, true, _)`: running with a stop reason is representable,
  and the test at app.rs:1632 asserts the chip hides it ("a run in progress shows no old stop").
- Readers: the toolbar (`toolbar.rs:111,117,310`), the CPU and disassembly panels (`shown_pc`, `pc_row_fill`), the run
  loop (app.rs:1302), the speed meter (1369), the lamps (1405, 1485), the Instruments snapshot (`instruments.rs:249-250`
  copies both into its own `running` / `stop` fields), and the screenshot harness (`shots.rs`, 8 reads).

### 2.2 Target

```rust
/// What the emulator is doing, as the run chip shows it.
pub enum RunState {
    /// Not running; nothing stopped it (load, pause, a step that stopped nowhere, reset while paused).
    Paused,
    Running,
    /// Not running: it stopped by itself, for this reason.
    Stopped(StopReason),
}
```

- `EecApp::run: RunState` replaces both fields. `fn running(&self) -> bool` keeps the many boolean readers short.
- Transitions:
  - `start_run`: → `Running`.
  - `pause`, a step that does not stop, open: → `Paused`.
  - `stopped(r)`, a step that stops: → `Stopped(r)`.
  - `reset` and `after_key_cycle`: `Stopped(_)` → `Paused`; `Running` stays `Running` (FACT: reset keeps a run going,
    app.rs:840-843).
- `run_chip(has_rom, &RunState)`: one arm per state, no wildcard over the running flag.
- `Instruments` snapshots `RunState` (it is `Copy`) instead of the pair.

### 2.3 Tests

- `run_chip`'s unit test (app.rs:1630-1637): the `(true, true, Some)` case is no longer constructible; it is dropped,
  and the other six cases are rewritten against `RunState`.
- The screenshot harness (`shots.rs`, feature `shots`, macOS only for its platform crate) reads `a.running` and `a.stop`:
  moved to `a.running()` and `a.run`.

### 2.4 Acceptance

`cargo test -p eec-ui` passes; no `running:` or `stop:` field left on `EecApp` or the Instruments snapshot.

### 2.5 Built (2026-11-24)

- `RunState` and `run_chip(has_rom, RunState)` in `ui/src/app.rs`; `EecApp::run` replaces `running` and `stop`;
  `EecApp::running()` and the private `clear_stop()` (Reset, Key cycle) carry the transitions above. `pause()` changes
  only `Running`, so a stop stays shown, as before.
- `run_chip_view(has_rom, RunState, probe)`; the Instruments snapshot carries `run: RunState`.
- `cargo test -p eec-ui` on Linux: 169 passed, 1 failed, the same as before the change. The failure,
  `read_only_folder_keeps_the_ledger_in_memory`, comes from the container running as root, which ignores the read-only
  folder the test makes (FACT: it fails the same way on the unchanged tree).
- UNKNOWN: the screenshot harness (`--features shots`) was not built. Its platform crate is macOS-only
  (`ui/Cargo.toml:23-24`), so `shots.rs`'s eight edits were checked by reading only. Run `cargo test -p eec-ui --features
  shots` on a Mac.

---

## 3. X2: the engine's mode (`src/engine.rs`)

### 3.1 Today (FACT)

- `EngineMode { Off, Crank, Run }` (engine.rs:411) lives in `EngineControls::mode` (engine.rs:482): the struct of what
  the *user* sets. The simulator rewrites it:

  | Site | Transition |
  |---|---|
  | `key_off` (738) | any → Off (with `rpm = 0`, `mode_s = 0`, `prev_mode = Off`) |
  | `run_mode` (873-874) | Off → Crank while the key is in Start |
  | `run_mode` (889) | Crank → Run on `auto_start` once fuel and spark arrived and `mode_s >= 0.5` |
  | `physics` (1212-1213) | Run → Off when `stalled` |
  | `update` (1259) | any → Off when the CPU was rebuilt |
  | `update` (1266) | any → Off while the ignition is off |
  | `set_supply` (1298, 1302, 1305) | ignition off → Off (and `stalled = false`); Start edge → Crank unless Run; leaving Start while Crank → Off |

- Writers outside `engine.rs`: `routine.rs:820` (Crank unless Run), `routine.rs:832` (Off), `session.rs:3525` (the
  `engine` command's `mode`), `ui/src/machine.rs:2129`, `ui/src/panels/engine.rs:736`, `ui/src/copy_lint.rs:357,358,390`
  (a stub host). Plus **39** writes in tests (`tests/{edis,session,details,tables,key,engine}_a9l.rs`, `identity.rs`,
  `snapshot.rs`, `ledger_gufb.rs`, `tfi_golden.rs`, and the UI files above).
- **`prev_mode`** (engine.rs:553) exists only so `run_mode` can see "an entry to Crank from any other mode, whoever made
  it" (engine.rs:877-881) and zero `mode_s`. It is a workaround for writes that skip entry logic. Design
  `ignition-switch.md` §0 item 3 records the bug it fixed.
- **Entry actions are per transition, not per state** (FACT, engine.rs:877-880): only an entry into Crank zeroes `mode_s`;
  Crank → Run zeroes it too (890); "other mode changes keep their time, so a direct Off to Run gets no starter help"
  (the starter assists while `firing && mode_s < 0.8`, engine.rs:1157).
- "Crank unless already Run" is written three times: `set_supply` (1301), `routine.rs:819`, `copy_lint.rs:357`.
- `stalled` (engine.rs:576): set in `physics` (1165) when firing, `mode_s > 1` and RPM below stall; consumed at 1212
  (Run → Off); cleared on Crank (887, 891) and on ignition off (1299). After a stall it stays `true` through Off: it is
  the *reason* the engine is off, and the UI shows it (`instruments.rs:112`).
- `fuel_since_crank` / `sparks_since_crank` (engine.rs:634-635): meaningful only in Crank; zeroed every step outside it
  (894-895).
- `mode_s` is shown by the UI as time in the mode (`panels/engine.rs:153-154`).

### 3.2 Target

- `EngineSim` owns the mode; `EngineControls` loses `mode`. Read with `fn mode(&self) -> EngineMode` (R3).
- One transition function:

  ```rust
  fn enter(&mut self, to: EngineMode, why: Why)
  ```

  It performs exactly today's entry work, keyed on (from, to):
  - → Crank from Off or Run: `mode_s = 0`, crank counters zeroed, `stalled = false`.
  - Crank → Run: `mode_s = 0`, `stalled = false`.
  - Run → Off by stall: `stalled` stays `true`.
  - → Off by key off, rebuild or ignition: `rpm` handling as today; `stalled = false` only where today clears it
    (`set_supply`'s ignition-off branch, 1299).
  - Off → Run (hosts and tests): `mode_s` kept (no starter help).
  - Same mode: nothing.
- Requests from outside go through named methods that hold the guards once:
  - `crank()`: Crank unless Run (the routine's `start`, the stub host, the Start edge in `set_supply`).
  - `stop()`: Off (the routine's `stop`).
  - `set_mode(m)`: the `engine` command's raw `mode`, and the mechanical replacement for test writes; it goes through
    `enter`, so it gets the entry work `prev_mode` used to supply.
- `prev_mode` is deleted. `fuel_since_crank` / `sparks_since_crank` move into a `CrankProgress` that `enter` resets.
  Whether `stalled` becomes `Off { stalled }` or stays a field set only by `enter` is decided at build time (D-X2a):
  INFERENCE, a field is simpler because `EngineState` is a public, `Clone`d record the UI reads whole.

### 3.3 Equivalence argument

Today an outside write takes effect at the next `run_mode`, which zeroes `mode_s` *before* adding `dt`
(engine.rs:878-879: "zeroing before the add keeps a crank set before the first step at `dt`"). With `set_mode` the zeroing
happens at the write, and the next step adds `dt`: the same `mode_s` at the end of that step. One difference is
possible: a write of Crank then Off then Crank between two steps. Today `prev_mode` sees Crank → Crank and keeps
`mode_s`; with `enter` it is zeroed. INFERENCE: no test or host does that, and the new behaviour is the documented intent
("an entry to Crank … starts the mode time again"). It is recorded as D-X2b if a test shows otherwise.

### 3.4 Steps

1. Add `mode()`, `enter`, `crank()`, `stop()`, `set_mode()`; route the in-file sites through `enter`; delete `prev_mode`.
   `ctl.mode` still exists as a private mirror for this step only, so readers compile.
2. Move readers to `mode()` (mechanical, 128 reads).
3. Move outside writers: `routine.rs`, `session.rs`, UI, stub host.
4. Move the 39 test writes to `set_mode` (mechanical). Remove `EngineControls::mode`.
5. Update the doc on `key_off` (engine.rs:732-736), which tells callers to set `ctl.mode = Off`.

### 3.5 Acceptance

`cargo test` (root and `-p eec-ui`) green with no expected value changed; `grep 'ctl.mode'` finds nothing;
`prev_mode` gone.

### 3.6 Built (2026-11-24)

What differs from §3.2, and why:
- **The mode lives in `EngineState`** as a private field (`EngineSim::mode()` reads it). `EngineState` is the record the
  session's refusal tests print whole (`tests/session_a9l.rs`, "nothing changed"), so a refused command that touched the
  mode would still show there. D-X2a: `stalled` stays a field, written only by `enter`, the stall rule in `physics`, and
  `set_supply` (below).
- **`enter(to, cause)` keys its side work on the cause as well as (from, to)**, because two of today's rules depend on
  who made the change (FACT, read from the code before the change):
  - Crank → Run zeroes `mode_s` only when the engine catches (`auto_start`). A host's Crank → Run (`engine` command,
    `set_mode`) keeps the crank time, so the starter's help after the catch (`mode_s < 0.8`) is shorter. Kept: D-X2d.
  - Off → Run keeps `stalled`, so after a stall a host's `mode: run` is stopped again at the next step by the stall rule.
    Kept: D-X2e.

  The causes are `Host`, `Key`, `Caught`, `Stall` and `PowerLost`; the table is on `EngineSim::enter`.
- **The crank's fuel and spark counts are not reset by `enter`.** They count from the last step that was not cranking,
  and that window includes the firings `apply_ignition` adds after that step's `run_mode` (FACT, `step`: `measure`,
  `run_mode`, then the ignition). Resetting them at the entry to Crank would drop firings the 0.5 s gate counts today.
  They stay as they were, reset in `run_mode`.
- **Losing the ignition forgets a stall at the call** (`set_supply`), not in `enter`: today it does so even when the
  engine is already Off, which is no mode change.
- `key_off` and a rebuilt CPU keep their own work at the call (`rpm = 0`; `key_off` also zeroes `mode_s`).
- Callers: the routine's `start` and the stub host call `crank()` (the "Crank unless Run" guard, once), the routine's
  `stop` calls `stop()`, and the session's `engine` command and every other write call `set_mode()`. 36 writes and 62
  reads moved mechanically; no expected value changed.
- One test change beyond the mechanical: `engine_crank_refused_with_ignition_off` printed `ctl` alone to show nothing
  was applied, and now prints the mode beside it.
- New unit test `engine::tests::mode_changes_follow_the_transition_table` pins the table without a ROM, including D-X2d
  and D-X2e, so changing either is a visible test edit.

Differences from before, all INFERENCE, none seen in a test:
- D-X2b: Crank, then another mode, then Crank again between two steps now restarts `mode_s`. Before, `prev_mode` saw
  Crank at both ends and kept it.
- D-X2c: an entry to Crank clears `stalled` at once; before, it was cleared at the next step. Between the two, the
  plant-only phase fallback (`phase::read` with no profile) could report Stalling for up to one step (1 ms) after a
  host cranked a stalled engine.

Verification:
- `cargo test --workspace --exclude eec-ui --no-fail-fast`: 568 passed, 3 ignored, 0 failed in 40 binaries, before and
  after, with the same outcome for every test by name. `cargo test --lib`: 138 passed (the new table test added).
- `cargo test -p eec-ui`: 169 passed, 1 failed, as before X1 (the read-only folder test fails when run as root, §2.5).
  `shots.rs`'s one changed read was checked by reading only: the `shots` feature still needs macOS. `ui/shoot-linux.sh`
  is a separate tool that drives the release app.
- Screenshots on Linux (`ui/shoot-linux.sh`), A9L, Vehicle tab, Engine: Off → Start → running → Stall → off → Start
  again. The same sequence of mode texts and phases before and after. The strategy's crank time (the Crank chip) varied
  from run to run by as much with the old binary as between old and new (0.60 / 0.63 s, then 1.20 / 1.30 s; new
  0.63 / 1.34 s), because the harness clicks on the wall clock while the app runs at about half real time.

---

## 4. X3: "a ROM is loaded" (`src/session.rs`, `ui/src/machine.rs`)

### 4.1 Today (FACT)

- `Session::image: Option<Image>` and `Session::state: Option<State>` (session.rs:1140-1141) are set together in `load`
  (1489, 1512); nothing can fail between them. `img()` relies on it:
  `expect("an image is loaded whenever there is a state")` (1415). `st()` / `st_mut()` `expect` too (1406-1411).
- `load` reads `self.kam()` from the *new* image while `state` is still the *old* one (1504-1508). Harmless today;
  INFERENCE, a trap for whoever next adds a read of `state` there.
- `ledgers` refuses once an image is loaded (`check(self.image.is_none(), ..)`, 1191): the session's only other phase.
- UI `Machine` (machine.rs:481-562): `cpu`, `rom`, `model`, `walk`, `ledger`, `strategy`, `definition`,
  `phase_profile`, `verdict_ok` are all set by a load and meaningless without one.

### 4.2 Target

- `Session { loaded: Option<Loaded>, .. }` with `struct Loaded { image: Image, state: State }`. `load` builds the whole
  `Loaded` and assigns once. `dispatch`'s `NO_IMAGE` check becomes one `let Some(l) = &mut self.loaded`.
- `Machine` groups its load-time fields the same way. D-X3a, at build time: whether `cpu` joins the group (it is `pub`,
  and the UI reads `machine.cpu.as_ref()` in many places) or stays separate for this item.

### 4.3 Acceptance

`cargo test` green; no `expect` left that encodes "image iff state".

### 4.4 Built (2026-11-24)

**Session.** `loaded: Option<Loaded>`, `Loaded { image, state }`:
- `load` builds the `Image`, then the `State` from it, and assigns them together once. The KAM range and the default PIPs
  per revolution, which `load` used to read through `self` after replacing only the image, now come from the new `Image`
  directly (`Session::kam_of`, `Session::need_of`, `Image::pips_per_rev`, `Image::sto_bit`).
- `st()`, `st_mut()` and `img()` go through one `loaded()` / `loaded_mut()`, whose `expect("checked by execute")` is the
  same check as before: `dispatch` refuses every command but `load` with `NO_IMAGE` until an image is loaded. Passing
  `&mut Loaded` into the command handlers instead would remove that `expect` too, but the handlers also use the log,
  the snapshots and the registry on `self`; not done (no invariant is lost: the check and the `expect` are one test of
  one field now).
- Accessors that work before a load (`cpu`, `engine`, `power`, `phase`, `readings`, `set_sti`, `ledger_value`,
  `write_ledger`) read `Option<&Image>` / `Option<&State>` from the one field.
- The `Gate: CONSUMERS[engine] "session set_pip_rpm default"` comment moved with the fallback to `Image::pips_per_rev`
  (`tests/ledger_format.rs` checks the set of gate comments).

**Machine.** D-X3a: `cpu` joins. `loaded: Option<Loaded>`, `Loaded { rom, cpu, code, identity }`:
- These four are the only fields that exist exactly when a ROM is loaded. `load` sets them together; `reset` rebuilds
  `cpu` from `rom` in place.
- The ledger-side fields (`ledger`, `strategy`, `found`, `definition`, `phase_profile`, `labels`, `verdict_ok`) stay
  outside. With no ROM they hold values (`None`, `Found::default()`, the default labels, `false`) that are also valid
  for a loaded ROM with no ledger, so grouping them would move fields without removing an impossible combination.
- `pub cpu` and `pub rom` became `cpu()`, `cpu_mut()`, `rom()` and `has_rom()` (the same types as `cpu.as_ref()` and
  so on), a mechanical change at 99 sites. Inside `Machine`, where a method holds other fields mutably at the same
  time (the run loop, the key cycle, the plant swap), the code borrows the field
  (`self.loaded.as_mut().map(|l| &mut l.cpu)`) instead of calling the accessor.
- The `walk: Option<(CodeMap, Identity)>` field is gone: `lookup_details` no longer checks three `Option`s for one fact.
- Test helper `a9l_engine` moved the ROM out of a machine (`rom.take()`); it uses the new test-only `into_rom()`.

Verification:
- `cargo test --workspace --exclude eec-ui --no-fail-fast`: 569 passed, 3 ignored, 0 failed. That is the X2 run's
  outcome for every test by name, plus X2's table test.
- `cargo test -p eec-ui`: 169 passed, 1 failed, as before (the read-only folder test under root, §2.5). `shots.rs`'s
  nine changed lines are all `machine.cpu.as_ref()` to `machine.cpu()` (the same type), checked by reading only.
- Screenshots on Linux, X2 build against X3 build: the app opened A9L, the identity card showed the same rows, and Reset
  restarted the machine's time in both.

---

## 5. X4: EDIS sync and timing (`src/ignition.rs`)

### 5.1 Today (FACT)

- `EdisModel` (ignition.rs:700-745) holds two state machines in loose fields:
  - **Sync:** engine stopped, with the key-on IDM heartbeat (`koeo_next: Option`, set by `idle` 977-990) → looking for
    the missing tooth (`sync_at: Some`, `synced: false`) → synced (`synced: true`, plus `next_read_k`,
    `pending_reads`, `last_read_state`, `first_decided_k`, `decisions`, `next_fire_k`, which mean nothing before
    sync). `schedule` clears `koeo_next` (914); `idle` clears sync (978-980).
  - **Timing:** LOS or SAW-controlled with hysteresis (`measure`, 836-883): `los`, `bad_reads` / `good_reads`
    (`los_after`, `los_exit_after`), `msd` (forced off on entering LOS), `latched` (kept and updated through LOS; used only
    out of it, `decision_now` 794-799), `msd_enabled` (a latch until sync is lost).
- `lose_sync` (787-791) rebuilds the struct from `new` and copies 8 counters plus `fired` and `idm_rest_sent` across:
  the reset is "everything but the statistics", which the type does not separate.
- `synced`, `los`, `msd`, `msd_enabled`, `latched` are `pub` and feed `IgnitionStatus` (1088-1118).

### 5.2 Target

```rust
enum Sync { Stopped { koeo_next: Option<u64> }, Hunting { at: (f64, u64) }, Synced(SyncCursor) }
enum Timing { Los { good_reads: u32 }, Saw { msd: bool, bad_reads: u32 } }
struct EdisStats { rejects, missing, incomplete, coil_fires, los_fires, misses, idm_pulses, cto_pulses }
```

`latched` and `msd_enabled` stay as fields beside `Timing` (both outlive a LOS entry). `lose_sync` becomes three
assignments. Public readers get accessors (`synced()`, `los()`, `msd()`).

### 5.3 Acceptance

`tests/edis_a9l.rs`, `tests/tfi_golden.rs` and the `ignition.rs` unit tests green, unchanged.

### 5.4 Built (2026-11-24)

```rust
enum SyncState { Stopped { koeo_next: Option<u64> }, Hunting { at: (f64, u64) }, Synced { at: (f64, u64), run: SyncRun } }
struct SyncRun { next_read_k, pending_reads, last_read_state, first_decided_k, decisions, next_fire_k, saw: SawDecode }
struct SawDecode { los: bool, streak: Streak, latched, msd, msd_enabled, last_width_us, last_read }
enum Streak { None, Good(u32), Bad(u32) }
```

What differs from §5.2, and why:
- **The SAW decode lives inside `Synced`.** FACT, from the code before the change: the decode fields move off their
  starting values only in `measure`, which reads nothing until sync (no read points are scheduled before it), and every
  way out of sync goes through `lose_sync`, which reset them. So they belong to one sync. A module with no sync reports
  the starting decode (`SAW_START`: in LOS, nothing latched), as before.
- **`lose_sync` is one assignment** (`sync = Stopped { koeo_next: None }`), so the eight counts need no struct of
  their own to survive it: no `EdisStats`. They stay `pub` fields, and no reader changed.
- **No `Timing { Los, Saw }` enum.** It would have changed what the module reports: the bad-read run and `msd` keep
  updating while in LOS (FACT, `measure`), and `IgnitionStatus::bad_reads` shows the run in LOS (the UI's Engine tab
  shows it). The invariant the old fields kept by hand is that the good and bad runs are never both counting: that is
  `Streak`. LOS stays a flag with hysteresis over it.
- `schedule` collects the cylinder events it fires, then fires them in order after the cursors have moved on, because
  firing borrows the whole model (counts, outputs) while the cursors are borrowed from `Synced`. Firing reads nothing
  the cursors change, so the order and the output are the same.
- `synced`, `los`, `msd`, `msd_enabled`, `latched`, `bad_reads`, `good_reads`, `last_width_us` and `last_read` were
  `pub` fields; readers outside `ignition.rs` used none of them (they read `IgnitionStatus`). They are now private,
  with `synced()`, `sync_at()`, `los()` and `last_read()` (`last_read` had no reader; kept as an accessor so nothing the
  old API showed is lost). `los_adv_at` moved to `EdisParams` (the model's method stays and forwards).

Verification:
- `cargo test --lib ignition`: 27 passed, unchanged, including the multi-spark test (enable code, then +2048 µs SAWs,
  3 sparks per event) and the sync tests, which now call `sync_at()` and `synced()`.
- Differential run, old binary against new (`eec-bench --script`, byte for byte): A9L with Hphidres 0x9449 = 1 and
  PIPsC 0x9E61 = 8, 6 and 4 (A9L itself drives an EDIS-8, -6 and -4), and A9L forced to EDIS-4, -6, -8 and TFI. Each
  script goes through the heartbeat at key on, start on LOS, sync, LOS exit on valid reads, a forced LOS (spark output
  disconnected: 42-83 bad reads in a row) and its exit, an open coil, a stop (sync lost), a restart, a power cycle and a
  crank, with the engine and ignition status after each step and the module's outputs and phase history at the end.
  All seven outputs are identical (1.4 MB in all).
- `cargo test --workspace --exclude eec-ui --no-fail-fast`: 569 passed, 3 ignored, 0 failed, the X3 outcome for every
  test by name. `cargo test -p eec-ui`: 169 passed, 1 failed, as before (§2.5). No screenshots: the Engine tab shows
  the same `IgnitionStatus` the differential runs compare.

---

## 6. X5-X8: smaller items

**X5, key and START hold (`power.rs`).** FACT: `hold.is_some()` iff `key == Start`, maintained by `set_key` (285-301),
`spring_return` (351-362) and `rebuilt` (272-280). Target: a private `enum Key { Off, Acc, On, Start(Hold) }`;
`key()` and `hold()` keep their signatures, so no caller changes.

**X6, CART mode and slots (`cart.rs`).**
- FACT: `uart_mode` and `frame.phase == Phase::Stopped` are set together in the CCR write (441, 448-458) and nowhere
  else. Target: one source of truth, `enum Mode { Uart(Uart), Cart(Frame) }`: `uart.paused` is meaningful only in UART
  mode and `Phase::Paused` only in CART mode.
- FACT: `Frame::transmit` / `tx_word` (transmit slot) and `sampled` / `rx_word` (receive slot) are set by `start_phase`
  (914-933) and read by `slot_event` (955-1010). Target: `Phase::Slot { n, io: SlotIo }`,
  `SlotIo::Tx { word } | Rx(Rx::Waiting | Rx::Received(u16) | Rx::Silent)`.
- FACT: `Frame::collided` is only assigned `false` (447, 922) and never read; the collision is a local in `slot_event`
  (990). Delete it.

**X7, DCL host receiver (`dcl.rs`).**
- FACT: `current: Option<BlockRec>` (`None` = preamble) and `active: Option<(u64, Plan)>` are replaced together in
  `frame_number` (643-654); `BlockRec::plan` repeats `active`'s sequence number. Target:
  `enum Receiver { Preamble, Block { rec: BlockRec, plan: Option<(u64, Plan)> } }`.

**X8, two value-plus-flag pairs.**
- `periph.rs`: `hsi_hold: HsiEvent` + `hsi_hold_valid: bool` (264-265) → `Option<HsiEvent>`, as `hso_hold_cmd` already
  is.
- `ui/src/machine.rs`: `resume_pc` + `skip_bp_at` (531-534) form a three-state latch (fresh / resting at a PC / armed to
  skip it) cleared in four places. Optional; do it only if X1-X3 leave the file in a state where it reads clearly.

### 6.1 Built (2026-11-24)

**X5** as planned: `enum Key { Off, Acc, On, Start(Hold) }`, private to `power.rs`. A START pressed again replaces
its hold, as before.

**X6**, two of the three targets:
- One source for the mode, but not `Mode { Uart(Uart), Cart(Frame) }`: the UART state is not UART-only. A host
  character on the wire (`uart.rx`) exists in CART mode too (it occupies the line until its end and is lost as
  `LostReason::CartMode`), and the pause latch is checked after it. So `uart_mode` is gone and `Phase::Stopped`,
  documented as UART mode, is `Phase::Uart`; `uart_mode()` reads the phase. `Cart::new` used to pair `uart_mode: false`
  with the UART phase until its first reset; that pair no longer exists.
- `Phase::Slot { n, io: SlotIo }` as planned. `PauseAt` became `FramePos` (Idle, Sync, slot n): where `start_phase`
  starts and where a pause resumes.
- `Frame::collided` deleted.

**X7** as planned: `Receiver { Preamble, Block { rec, plan } }`. The public field `DclHost::current` became the
accessor `current()`, the same type as `current.as_ref()`; `tests/dcl_link.rs` reads it twice.

**X8: neither change made.**
- `hsi_hold` + `hsi_hold_valid` is not a value with a validity flag but the hardware's data holding register and its
  status bit (I/O status bit 2). FACT (`peek_sfr`, `read_sfr`): when the register empties it keeps its last capture,
  and reads of 0x0D-0x0F return it. `Option<HsiEvent>` would read back zeros instead. A9L reads the time (0x0E,
  `2544`) before the pins (0x0D, `2553`), and its warm-reboot flush reads 0x0D into R0 (`20f5`), so A9L would not
  notice; other strategies might. The fields now say so in their docs.
- `resume_pc` + `skip_bp_at` are not three exclusive states: `begin_run` copies `resume_pc` into `skip_bp_at` and keeps
  it, so both are set until `run` takes the second. An enum would need a "resting and armed" variant and read worse than
  the two documented fields.

Verification, each item against the commit before it: `eec-bench` scripts through the old and new binaries, byte for
byte, all identical after each item. They cover:
- X1L and ZA0 over DCL: handshake, faults, PIDs, baud changes, KOEO, a command that restarts the link, a pause, a reset
  and detach;
- A9L: every key position and START release, the refusals, a reset with START held, a key cycle and KOEO;
- the X4 EDIS and TFI scripts.

The tests of each module ran after each item. After all four:
`cargo test --workspace --exclude eec-ui --no-fail-fast` 569 passed, 3 ignored, 0 failed, the X4 outcome for every
test by name; `cargo test -p eec-ui` 169 passed, 1 failed, as before (§2.5).

---

## 7. Decisions log

| ID | Question | Status |
|---|---|---|
| D-X2a | `stalled` as a field set only by `enter`, or `Off { stalled }` | field (§3.6) |
| D-X2b | Crank → Off → Crank between two steps now restarts `mode_s` | accepted (§3.6) |
| D-X2c | An entry to Crank clears `stalled` at once, not at the next step | accepted (§3.6) |
| D-X2d | A host's Crank → Run keeps the crank time (less starter help than an `auto_start` catch) | kept as is; owner: intended? |
| D-X2e | A host's Off → Run after a stall is stopped again at the next step | kept as is; owner: intended? |
| D-X3a | Does `Machine::cpu` join the loaded group | joins (§4.4) |
