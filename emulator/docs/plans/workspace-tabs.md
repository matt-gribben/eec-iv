# Plan: workspace tabs (one window of tabs, any tab torn off into its own window)

Written 2026-11-30 from the owner's direction, while CE1 of `constants-editor.md` was starting:
"I don't think any of this should be in instruments… we should have a set of tabs where the grey
top bar is now on the main window, instruments window should be exactly what it is… It should
also be one of the top bar tabs and you should be able to drag them off into their own window."

## Decided (owner, 2026-11-30)

- The main window gets a **tab strip above the toolbar**. The toolbar (Open ROM, Run/Pause, Step,
  Reset, the key, speed) stays under it and serves every tab: run, key and speed belong to the
  machine, not to one view.
- **Labels stay in Authoring.** The tabs show no FACT/INFERENCE marks; evidence is shown in the
  Authoring tab only (the existing rule, `ledger::Meta`, `authoring_window.rs`).
- **Tabs:** Emulator (today's main view: CPU, disassembly, the right column and the bottom panel),
  Instruments, Tables, Curves, Constants, Edits, Hex, Authoring.
- **Instruments stays what it is**, minus Tables and Curves, which become tabs of their own
  (editable once `constants-editor.md` CE4 lands). Instruments keeps Dashboard, Engine bay, Scan
  tool and Flash codes.
- **Constants and Edits** are the calibration editor's new tabs (constants-editor.md CE1).
- **Hex and Authoring**, today separate windows, become tabs like the rest.
- **Any tab can be dragged off into a window of its own.**

## Already in place

- Each view is its own GPUI entity built from the app: `Instruments::new(app, window, cx)`,
  `HexWindow::new(..)`, `AuthoringWindow::new(..)`. They read the one `Machine` and change it
  only through its session commands (AGENTS.md: one source of truth), so a view can be built in
  whichever window holds it.
- gpui-component 0.8.1's dock (`DockArea`, `TabPanel`) drags tabs between groups and splits in one
  window and persists a layout. It has **no tear-off into a native window**. That part is ours.

## Design

### 1. The strip

- One tab per view, in the order above, at the top of the main window. A tab with nothing to show
  is disabled with its reason (today's gates): Instruments, Tables, Curves, Hex, Authoring need a
  ROM; Constants needs a ledger with scalars or flags; Tables and Curves list found tables without
  one, as today.
- The View menu's items select the tab (Cmd-I Instruments, as today), or bring its window to the
  front when it is torn off.
- Tabs are reordered by dragging along the strip; the order is kept in the settings.

### 2. Tearing off and docking back

- **Off:** drag a tab out of the strip and release it over the window's content (or outside the
  window): the view opens in its own window at the release point, its tab leaves the strip and the
  strip selects its neighbour. While dragging, the content shows a "release to open in its own
  window" overlay so the gesture is visible.
- **Back:** a torn-off window has a "Dock" button at the right of its own strip line, and
  Window > Dock *name*. Closing it docks it back too (decision W-D1).
- Cross-window drag back onto the main strip is not offered: GPUI drags do not cross windows.
- **One view per kind** at a time: a tab is in the strip or in its own window, never both.
- **State across a move:** the view is rebuilt in the new window; what a user chose (the selected
  table or curve, the Dashboard's AFR toggle, the Hex segment and selection, Authoring's selected
  row) is carried over through a small `ViewState` the view gives up and takes back. Focus and
  scroll positions start fresh.
- **Persistence:** the settings keep the strip order, which tabs are torn off, and each torn-off
  window's bounds; a launch restores them (a window off-screen comes back on the main screen).

### 3. Window chrome

- A torn-off window's title is the view's name and the ROM's (`Instruments — A9L.BIN`), as today's
  Instruments window. Its toolbar line carries the transport (run chip, Run/Pause, Step) as
  Instruments' tab bar does today, so a torn-off view can run the machine without the main window.
- The main window's title and menus are unchanged; the menu bar acts on the focused window's view
  as now (`forward_app_actions`).

## Phases

| Phase | Delivers | Proof |
|---|---|---|
| **W1** The strip | Tabs above the toolbar; Emulator, Instruments, Hex and Authoring as tabs (docked only); the separate Instruments, Hex and Authoring windows become tabs; the View menu selects tabs; disabled tabs with reasons | The shots harness: every existing shot of Instruments, Hex and Authoring retaken as a tab of the main window (the harness picks the tab, not a window); the strip in both themes. UI tests: a menu item selects its tab; a disabled tab says why |
| **W2** Tear off and dock | Drag off to a window; Dock button, Window > Dock, close to dock; reorder by drag; `ViewState` carried; settings restore | UI tests: a torn-off view lists the same table as before; closing docks it; a relaunch restores the torn-off window. Shots: a torn-off Instruments window beside the main one |
| **W3** Tables and Curves out of Instruments | The two tab views (today's Instruments code moved, unchanged in behaviour) | Their shots retaken as tabs; Instruments' remaining tabs unchanged |
| then **CE1** | Constants and Edits tabs (`constants-editor.md`) | As that plan says |

W1 changes no behaviour of a view, only where it is drawn; every existing view test and shot
check must pass unchanged in substance.

## Decisions (owner, 2026-11-30: the defaults stand)

| # | Decision | Default | Alternative |
|---|---|---|---|
| W-D1 | Closing a torn-off window | Docks it back into the strip | Closes the view; the View menu brings it back docked |
| W-D2 | Can a tab be closed (hidden)? | No: the set is fixed, disabled when it has nothing to show | Close buttons, with View menu items to reopen |
| W-D3 | Where a torn-off window opens | At the release point, at its last size | Always centred |
| W-D4 | The torn-off window's transport | Run chip, Run/Pause, Step on its own line, as Instruments has today | No transport: run from the main window only |

## Risks

- **The tear-off gesture.** GPUI reports a drag's moves and drops inside the window that started
  it; whether it reports a release outside the window on every platform is to be proved in W2. The
  overlay drop target inside the content works either way, so tearing off never depends on it.
- **Rebuilding a view** in a new window drops anything the view holds bound to its old window
  (focus handles, text inputs): `ViewState` must carry everything a user would miss.
- **The shots** of Instruments, Hex and Authoring are all retaken in W1 (new window sizes and
  positions); the evidence folders' numbered shots keep their numbers.

## Status

**W1 built (2026-11-30, branch `workspace-tabs`).**
- **The strip:** `ui/src/panels/view_tabs.rs` with `app::ViewTab` and `app::Views`.
  - Emulator, Instruments, Hex and Authoring are tabs above the toolbar.
  - A tab's view is built in the main window the first time it shows, outside the app's update (a view's constructor reads the app), and is kept.
  - The tabs are disabled with no ROM.
  - Cmd-I, View > Hex and View > Authoring select tabs; a bottom-panel or right-column item of the View menu brings the Emulator back.
- **Instruments, docked:** it draws no transport of its own, and its dials and engine bay size to its measured body, not the window.
- **The toolbar's Instruments button** is gone: the tab replaces it, and the narrowest toolbar fits on one row again.
- **The bottom panel's default height** grows by the engine and car file row (`PLANT_FILES_H`), so the engine controls are above the fold again.
- **Proof:**
  - UI tests pass.
  - In the shots harness, Instruments' checks run on the tab, and a new `view_tabs` section adds shots 180 (Hex) and 181 (Authoring) and checks the shortcuts and the no-ROM gate in both themes.
  - The harness helpers that act on the Emulator's panels bring its tab forward.

**W2 built (2026-11-30, same branch).** (Shot 182 became the torn-off Tables tab in W3.)
- **Tearing off:** drag a tab (not the Emulator) out of the strip and release it over the content. A note says "Release here to open the tab in its own window" during the drag. The tab opens in its own window (`ui/src/torn_window.rs`) at the release point, at its last size; the first time, at the size its old window had.
- **The torn-off window:** a line with Dock, the run chip, Run/Pause and Step, then the view, which is built in that window from the state the tab carried (`InstrumentsState`, `HexState`, `AuthoringState`).
- **Docking back:** Dock, Cmd-W, the window's close button and Window > Dock *name* all close the window. Its release docks the tab with its state, so every way of closing behaves the same. While the app quits, the tab stays torn off for the next launch.
- **Reordering:** dropping a tab on another tab reorders the strip.
- **Selecting a torn-off tab** (its menu item or shortcut) brings its window to the front.
- **Settings** (`tabs =`, `torn =` lines) keep the order and each torn-off window's bounds as it moves. The windows reopen on the first draw with a ROM, at launch or when a ROM is opened later.
- **Focus:** the main window takes the focus back after a tear or a dock, so its keys and menu actions route again.
- **Proof:** the harness's `torn_tabs` section, in both themes:
  - a tear keeps the table and AFR chosen (shot 182, the torn-off window);
  - the settings record and drop the window;
  - reordering works;
  - Window > Dock and Cmd-W dock with the state;
  - a real mouse drag of the tab onto the content tears it off;
  - a relaunch reopens the window where it was.
  - Settings round-trip in a unit test.
- **Not offered:** dragging a window's tab back onto the main strip (GPUI drags do not cross windows; Dock does it).

**W3 built (2026-11-30, same branch).**
- **New tabs:** Tables and Curves are tabs of their own, in the strip between Instruments and Hex.
- **One view type, three modes:** each of the three tabs is an `Instruments` view in a mode (`InsMode`).
  - Instruments shows Dashboard, Engine bay, Scan tool and Flash codes. A disabled tab gives way to the first enabled one, and a strategy with none says so.
  - Tables and Curves show their one view with no tab bar.
  - The table, curve, live-cursor, copy and 3-D code is unchanged.
- **Saved orders:** a saved strip order from before W3 gains Tables and Curves after Instruments, where they belong.
- **Focus:** selecting a tab gives the window the focus back, so its keys act after a tab change made with a menu or a shortcut, not only after a click.
- **Proof:**
  - The harness's table and curve shots (17-22, 151) are taken on the Tables and Curves tabs, and the L13 list keys run there.
  - The tear-off test now tears off Tables, keeping its table and AFR (shot 182, `182-torn-tables`).
  - All of these lay out the same in both themes.
  - A unit test covers the order migration.

**The shots harness does not finish on `main` either.** These failures predate W1; they were found while running W1's shots and are left for their own fix:
1. **The Vehicle tab's readout table is longer than the bottom panel.** It reaches 1025 at the default height against the panel's 798, against the check that every readout row is above the fold. Its rows grew after the check was written.
2. **"Stall and restart" no longer has the engine in gear after 5 s.** That is plant timing.
3. **Shots 60 and 73-75 expect every identity-card capability but DCL to be ✓.** The card has since gained PATS, OBD, HLOS and Scan rows, which A9L, VET1, T4J1 and ANTI do not declare.
4. **The two themes lay out the Vehicle tab's header differently.** The engine-sound, transponder and vehicle selectors sit at text-width-dependent positions, so 41 shots "differ between the themes".

The committed evidence PNGs are not retaken until the harness finishes.
