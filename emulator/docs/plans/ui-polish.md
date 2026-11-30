# eec-ui polish spec


**Status:** S0 to S8 implemented on branch `ui-polish` (2026-11-21), merged to main `7d3a207`. Built on main since: dashboard lamps show the ECU's own Crank / Underspeed / Run state (`4711ae9`); View > Units (Imperial, Metric, UK), remembered across launches (`0ac22df`, `units.rs`); a definition tooltip on every term, register, bit, pin and readout, from `glossary.rs` (`ce3dc26`). S0 to S8 covered copy, tokens and the Retro theme, message routing, layout L0 to L13, the native menu bar (L10) and the §5.4 shortcuts. The §6 homes of the ignition switch and the phase strip are built on branch `ignition-switch` (2026-11-22), as recorded in §6. The L14 identity chip popover is built on branch `ui-ledgers` (2026-11-23, `ledger-beside-rom.md` U6): Strategy, Vehicle, Ledger and Library rows, then a tick or `--` per capability. Not built: the other §6 homes (S9: each lands with its feature) and S10 (L15 workspaces). Before screenshots: [`evidence/ui-before/`](./evidence/ui-before/); after: [`evidence/ui-after/`](./evidence/ui-after/) (Modern) and [`evidence/ui-retro/shots/`](./evidence/ui-retro/shots/) (Retro), taken by the headless harness ([`evidence/ui-shots/`](./evidence/ui-shots/)).
**Basis:**
- Repo `/Users/matthew/Development/Personal/EEC-IV-Stuff`, main at `6b0f05f`, crate `emulator/ui` (eec-ui, gpui-kit / gpui-component 0.8.1).
- Merges four audits: copy, visual (24 screenshots in `evidence/ui-before/`), design system, and workflow/IA.

**Line references:**
- `file:line` refers to `6b0f05f`. Paths are relative to `emulator/ui/src/` unless they start with `emulator/src/` (the core).
- Other builds are editing the UI in worktrees, so line numbers will drift. **Every copy row quotes the old string. Use the string as the anchor and the line as a hint.**

Severity: **H** high, **M** medium, **L** low.

---

## 1. Design read and principles

**Reading this as:** a native engineering cockpit for people who already know Ford EEC-IV. It has three jobs: emulator and debugger, engine and vehicle simulator, and calibration viewer and tuner. The peers are HP Tuners, EFILive, WinOLS, TunerPro, IDA/Ghidra and Xcode Instruments.

- **Dials:** density 9, motion 1, dark only.
- **design-taste-frontend skill:** loaded. Its section 13 puts dense product UI out of scope, so only its consistency and copy rules apply:
  - one accent and one radius system
  - no em or en dashes
  - middle dot rationed
  - no decorative dots
  - no micro-meta sentences
  - one label per intent
  - full state cycles
  - contrast checks
  - the copy self-audit

**Principles** (the "never again" list in section 8 is the enforceable form):

1. **The UI states facts about the machine, not about the app.**
   - No text narrates the app's history ("now", "no longer", "new"), its future ("yet", "planned", "not supported yet"), its known gaps ("not known", "assumed", "no core getter") or its sources (research paths, docs, code identifiers).
   - A capability the loaded ROM lacks is shown by state: a disabled control whose tooltip names the requirement, or `--` in a readout. It is never explained in prose.
2. **Experts do not need instructions.** Cut how-to paragraphs, formula explainers and legends that restate a tooltip. A procedure belongs to a button (Run KOEO), not to a paragraph.
3. **One term per concept, one look per state, one home per value** (section 3.1, section 5).
4. **Things that update must not move.**
   - Fixed-width mono slots for every live number.
   - Tab labels do not change width.
   - Panels do not change height when you switch tab.
   - Messages do not push the layout.
5. **Colour carries meaning, once.**
   - One accent (blue) for selection, primary action and the PC.
   - Green = ok/on, amber = warning/MIL, red = error/breakpoint/fail, yellow = live cursor/changed.
   - Nothing decorative.
6. **Mono for every number. Sentence case everywhere** except dashboard lamps and `section()` headings.

---

### 1.1 Gates are capabilities, not strategy names

No control is gated on a strategy name. Each is enabled when the loaded strategy's profile provides what it needs:

| Control | Profile capability |
|---|---|
| Vehicle: Engine and Bench | Plant I/O map (HSI/HSO/A/D channels, sensor transfer curves, ignition kind, geometry) |
| Dashboard | RAM map (RPM, spark, load, sync, lambda target, etc.) |
| Key cycle | KAM range |
| Codes, Run KOEO/KOER | STO line and code table |

The profile is the strategy's ledger, read from beside its ROM (`[plant]`, `[ram]`, `[self_test]`, `[readings]`; ledger-format.md, ledger-beside-rom.md). Nothing is compiled in: GUFB (A9L) and ANY1 declare every capability, and other strategies what their ledgers give; which strategies those are never appears in the UI. A missing capability shows as a disabled control whose tooltip names the missing part in user terms (`Unknown strategy` when the identity verdict is Unknown):

| Control | Tooltip when missing |
|---|---|
| Vehicle: Engine, Bench; routines that need the engine | `No engine profile for this strategy` |
| Dashboard | `No dashboard profile for this strategy` |
| Key cycle | `No key-cycle profile for this strategy` |
| Codes, Run KOEO/KOER | `No self-test profile for this strategy` |

Parts of a capability the profile leaves out are drawn disabled the same way, each with its own note (`gates.rs`):

| Item | Note when missing |
|---|---|
| Identity card Definition row, for a member image its ledger withholds the definition from (ledger-format F14) | `No definition for this ROM` |
| CHECK ENGINE lamp, for a self-test profile that names no lamp output | `No lamp output for this strategy` |
| A dashboard lamp whose reading role the dashboard profile leaves out (the Sequential lamps without a fuel-in-sync flag), and a phase-strip value the phase profile has no flag for | `No such flag in this strategy` |
| Target AFR readout and the λ tables' AFR view, without `scalar.stoich` | `No stoichiometric ratio for this strategy` |

Pin names (A/D, HSI, HSO, LSO, BIDI) are the ledger's signal `display` names when it declares `labels` (ANY1's HSO 5 is `SAW`, HSO 9 `STO`), else the generic `HSO5` style (`labels::for_ledger`).

The identity chip (L14) shows what the loaded ROM supports: rows Strategy, Definition, Engine, Dashboard, Self-test, Key cycle, each a value, ✓ or `--`. It is the home for a later "Build profile" action. In code, gate on `profile.has(Capability::Plant)` etc., never on `a9l`/`labels.a9l_bench`.

## 2. Tokens

**Where they live:**
- All values go in `theme.rs`, in `pub mod c`, and are also pushed into the kit theme once.
- `Theme::update` exists at `gpui-component-0.8.1/src/theme/mod.rs:288`.
- The field names below were checked against `theme_color.rs` by the design-system audit.

### 2.1 Colour roles (final)

| Token | Value | Role | Contrast (measured) |
|---|---|---|---|
| `BG` | `#0B0C0E` | Window, dashboard, list panes | |
| `SURFACE` | `#121316` | Header bars, tab bar, plot area, status bar | |
| `RAISED` | `#1A1B1F` | Table header cells, readout tiles, gauge face, popovers | |
| `BORDER` | `#2A2B31` | Hairlines, grid, gauge rim (never the only carrier of state) | 1.3 on BG |
| `BORDER_STRONG` | `#3A3B41` | Separators, gauge hub, SFR boundary rule | |
| `TEXT` | `#ECECEF` | Primary text and values, gauge readout, gauge needle, major ticks | 16.6 on BG, 14.6 on RAISED |
| `TEXT_2` | `#B4B5BB` | Secondary values, gauge numerals | 9.6 on BG |
| `MUTED` | `#8E8F96` | Labels, captions, axes, off-lamp text, NO_VALUE | 6.1 on BG, 5.3 on RAISED |
| `FAINT` | `#6A6B72` | **Non-text only:** minor ticks, dim arc, off-lamp ring | 3.7 on BG |
| `ACCENT` | `#2A5EE8` | Primary button, checked, selected segment, PC row, chip on, focus ring, tab underline, slider fill | ON_ACCENT on it: 5.43 |
| `ON_ACCENT` | `#FFFFFF` | Text on ACCENT | |
| `SELECTED` | `#2A5EE847` | Selected list row | |
| `HOVER` | `#FFFFFF0F` | Hover on any row or cell | |
| `OK` | `#30D158` | On, pass, live state | 9.7 |
| `WARN` | `#FF9F0A` | MIL, warnings, CRANKING lamp, ECU vs Engine disagreement | 9.5 |
| `ERROR` | `#FF453A` | Breakpoint, fail, mismatch, red zone, STALLED lamp, invalid input | 5.7 |
| `LIVE` | `#FFD60A` | Live cursor (tables, curves), changed bytes (alias `CHANGED`) | 13.9 |
| `INFO` | `#64D2FF` | Informational lamps (SELF-TEST, DYNO) | 11.4 |
| `SERIES_1` | `#64D2FF` | Curve line and points. Same value as INFO, separate role | |
| `ON_STATUS` | `#0B0C0E` | Text on any lit lamp | at least 5.7 |
| `heat(t)` | moved from `instruments.rs:303-306` | Table heat ramp | floor 4.54 against TEXT. Keep the floor in a comment and a unit test |

**Conflicts resolved:**
- **Gauge needle: TEXT.** The design-system audit wanted LIVE and the visual audit wanted foreground or accent; this follows the visual audit.
  - An orange needle reads as a warning.
  - A yellow needle would dilute "yellow = the live cell or the changed byte".
  - White needles are the cluster convention.
- **Curve line: SERIES_1 (cyan),** not ACCENT. The accent means "selected or primary". A data series is not a selection.
- **SFR tint (`SFR_BG #2A2340`, purple): removed,** along with its legend swatch.
  - It is a second hue at 1.33:1, so it fails as a carrier of meaning.
  - Replacement: a 1 px BORDER_STRONG rule under register row 00. The cell tooltips keep the SFR names.
- **LAMP_OFF dot.** It is currently a `#3A3B41` fill (1.75:1). Off becomes a 1 px FAINT ring with no fill, and on becomes a filled role colour. On and off then differ in shape as well as colour (colour-blind safe, non-text 3.7:1).

**Kit override** (in `theme::install`, `theme.rs:22-24`, after `Theme::change`):

```rust
Theme::update(cx, |t| {
    let h = |v: u32| -> Hsla { rgb(v).into() };
    let a = |v: u32| -> Hsla { rgba(v).into() };
    t.background = h(c::BG); t.foreground = h(c::TEXT); t.muted_foreground = h(c::MUTED);
    t.border = h(c::BORDER); t.input = h(c::BORDER); t.tab_bar = h(c::SURFACE); t.popover = h(c::RAISED);
    t.primary = h(c::ACCENT); t.primary_foreground = h(c::ON_ACCENT);
    t.primary_hover = h(0x3A6CF0); t.primary_active = h(0x2352CC);
    t.ring = h(c::ACCENT); t.selection = a(0x2A5EE873);
    t.list_active = a(c::SELECTED); t.list_active_border = h(c::ACCENT); t.list_hover = a(c::HOVER);
    t.accent = a(c::HOVER); t.accent_foreground = h(c::TEXT);
    t.slider_bar = h(c::ACCENT); t.slider_thumb = h(c::TEXT);
    t.danger = h(c::ERROR); t.warning = h(c::WARN); t.success = h(c::OK); t.info = h(c::INFO);
    t.radius = px(4.); t.radius_lg = px(4.);
});
```

What the override achieves:
- `.primary()` buttons turn blue instead of white.
- Banners and toasts use the same status set as the rest of the app (no second, Tailwind-400 palette).
- Hover and selected stop sharing `#262626`.

Light mode: dark only, as an explicit product decision. Do not call `Theme::sync_system_appearance`. With every colour behind `theme::c`, a light set later is a data change.

### 2.2 Literal-to-token mapping

| Existing | Location(s) | Token |
|---|---|---|
| kit `background` `#0A0A0A`; `0x0C0C0E` | app.rs:833, instruments.rs:190, 294 | BG |
| `0x121316` | instruments.rs:660 | SURFACE |
| `0x16171B`, `0x1C1D22` | gauge.rs:104, instruments.rs:217, 474, 480, 677 | RAISED |
| kit `border` `#262626`; `0x2C2D33` | `theme::border`, gauge.rs:106, instruments.rs:208, 628 | BORDER (GRID at 628) |
| `LAMP_OFF 0x3A3B41` | theme.rs:16, 66, gauge.rs:131, periph.rs:129 | BORDER_STRONG for the hub. Lamp off becomes a FAINT ring (2.1) |
| `0x4A4B52` off-lamp text | instruments.rs:208 | MUTED (2.25:1 becomes 6.1:1) |
| `0x6A6B72` | gauge.rs:70 | FAINT |
| `0x6A6B72` "·" badge | instruments.rs:349, 542 | removed (blank badge column) |
| `0x8E8F96`; kit `muted_foreground #A3A3A3` | gauge.rs:141, instruments.rs:218, 265, 297; `theme::muted` | MUTED (one muted, not two) |
| `0xB8B9BF` | gauge.rs:125 | TEXT_2 |
| `0xD8D8DC`, `0xF2F2F5`, kit fg `#FAFAFA` | gauge.rs:69, 154, root | TEXT |
| `0xF2F2F5` in-use cell border | instruments.rs:490 | LIVE at 45 % alpha, 1 px. The nearest cell is LIVE, 2 px, regular weight |
| `0xFFFFFF` | theme.rs:57, disasm.rs:114 | ON_ACCENT |
| `rgba 0xFFFFFF14` | disasm.rs:125 | HOVER |
| `0x101010` | instruments.rs:208 | ON_STATUS |
| kit `accent` used as selected and hover | instruments.rs:309, 316-317, routines.rs:40, 59-60 | SELECTED / HOVER |
| `PC_BG 0x1F4FC4`, `CHIP_ON 0x2F6BFF` | theme.rs:12, 20 | ACCENT (delete both constants) |
| `SFR_BG 0x2A2340` | theme.rs:15, cpu.rs:59, 108 | removed |
| `BP_RED 0xFF453A` | theme.rs:13, gauge.rs:71, instruments.rs:253, 348, 448, routines.rs:91, 162, 191, disasm.rs:136 | ERROR |
| `MIL_ON`, `WARN 0xFF9F0A` | theme.rs:18-19, instruments.rs:249, periph.rs:106, 129 | WARN (delete `MIL_ON`) |
| `0xFF9F0A` tach needle | gauge.rs:90 | TEXT |
| `CHANGED 0xFFD60A` | cpu.rs:54, 82, 110 | LIVE (`CHANGED` alias allowed) |
| `0xFFD60A` | instruments.rs:645, 647 | LIVE |
| `0xFFD60A` CRANKING lamp | instruments.rs:252 | WARN (a state, not a cursor) |
| `0xFFD60A` clutch text | instruments.rs:267 | MUTED (a caption) |
| `LAMP_ON 0x30D158` | theme.rs:17, instruments.rs:250-251, 347, 444, 542, 666, routines.rs:161, 190, periph.rs:137, 140 | OK |
| `0x64D2FF` | instruments.rs:254-255 | INFO |
| `0x64D2FF` | instruments.rs:636, 640 | SERIES_1 |
| `hsla` heat | instruments.rs:303-306 | `theme::heat` |

### 2.3 Type scale

The UI has three steps plus a micro step. The dashboard has a separate display scale. Weights are Regular and Semibold only.

| Token | px | Use |
|---|---|---|
| `T_MICRO` | 10 | Axis ticks and curve point labels, **mono only** |
| `T_NOTE` | 11 | Captions, `section()` headings, status bar |
| `T_UI` | 12 | Body, all data, **all control labels** |
| `T_TITLE` | 14 | Pane titles (table and curve title), the disassembly empty-state title |
| `T_DISPLAY_S/M/L/XL` | 16 / 20 / 28 / 44 | Dashboard only: readout tile values, large-dial numerals, large-dial readout, gear |

**Conflict resolved: four UI steps, not three** (design system over visual). The 10 px step exists only for mono axis ticks, which need to be smaller than the data they label.

Changes:
- **H. All controls `.xsmall()`** (12 px label, 20 px high), replacing `.small()`.
  - Buttons: toolbar.rs:42-115, routines.rs:93, engine.rs:113, 132, 210.
  - Checkboxes: toolbar.rs:130-158, disasm.rs:33.
  - Switches: toolbar.rs:161, hsi_inputs.rs:54.
  - TabBars: bottom.rs:28, instruments.rs:170.
- **L. Off-scale sizes:**
  - 15 px (instruments.rs:417, 681, disasm.rs:80) becomes `T_TITLE`.
  - Literal 10 and 11 (instruments.rs:206, 218, 265, 267, 297, 473, 653, 657, 661, 676) become tokens.
  - 16 (instruments.rs:219) becomes `T_DISPLAY_S`.
- **L. Gauges** (gauge.rs:110, 140, 153): snap the computed sizes.
  - Large dial (290): numerals 20, label 12, readout 28.
  - Small dial (168): numerals 12, label 11, readout 16.
- **L. Weight:** `FontWeight::BOLD` (cpu.rs:54, 82, instruments.rs:207, 491) becomes SEMIBOLD. The nearest table cell goes to Regular, with its 2 px border carrying the state.
- **H. Mono for every number.**
  - Add `theme::mono(cx)` reading `cx.theme().mono_font_family`; it falls back to `MONO` ("Menlo").
  - Apply it at:
    - gauge.rs:116-126 (dial numerals)
    - instruments.rs:267, 368, 446, 561, 668
    - disasm.rs:50
    - engine.rs:84-88, 145
    - routines.rs:90, 154, 161-162
    - periph.rs:132, 190
    - toolbar.rs:20
    - every status-bar value

### 2.4 Spacing, rows, radii

**Radius** (one system, documented):

| Token | px | Use |
|---|---|---|
| `R` | 4 | Every control, row, tile and pill (kit `radius`) |
| `R_SM` | 2 | Flag and interrupt chips only |
| full | | Circular indicators only (lamps, gauge hub, breakpoint dot) |

Replace the 3 px literals (theme.rs:53, instruments.rs:314, routines.rs:55) and the 4 px literals (instruments.rs:204, 216).

**Conflict resolved:** the visual audit asked for 4 everywhere. The design-system audit's 4 + 2 stands, because an 11 px chip at 4 px radius reads as a pill.

**Spacing:** the rem steps 4/8/12/16 only.

| Token | px | Replaces |
|---|---|---|
| `HEADER_PY` | 6 | toolbar.rs:37, disasm.rs:27 |
| `CHIP_PAD` | 4 × 1 | theme.rs:51-52 (`px(5.)`) |
| `PAD_PANE` | 8 | All main-window panes |
| `PAD_PANE_INS` | 12 | Instruments content panes (instruments.rs:180-181 `p_4` becomes `p_3`) |

Two more alignment fixes:
- The tab header and the content use `px_2` (bottom.rs:64, 108).
- periph.rs:219 `pl(px(44.))` is derived from the label-width constant.

**Row heights:**

| Token | px | Use |
|---|---|---|
| `ROW_DENSE` | 16 | Register grid only |
| `ROW` | 18 | Every text or data row (engine.rs:283: 17 becomes 18) |
| `ROW_CTRL` | 22 | Any row with a slider, switch or button (periph.rs:47, routines.rs:54, engine.rs:151, 176: 20 or 24 become 22) |
| `CELL` | 24 | Heat-map and curve point cells (instruments.rs:676-677: 22 becomes 24) |

**Placeholder:** `pub const NO_VALUE: &str = "--";` rendered in MUTED.

**Conflict resolved: "--", not "-"** (design system over copy). Right-aligned numeric columns contain negative values (spark, curve Y). A lone "-" reads as a stray minus sign. Every "-" placeholder the audits proposed becomes `NO_VALUE`.

---

### 2.5 Retro theme (owner's request, 2026-11-20)

A second, optional theme for fun: the look of late-1990s / early-2000s dealer diagnostic PC software (the Windows 98/2000 era of Ford's service tools). It is a skin over the same layout and the same tokens, not a different UI.

- **Look:**
  - light grey window face (about #C0C0C0) with bevelled controls: a light top-left edge and a dark bottom-right edge, raised for buttons and panels, sunken for fields, lists and readouts;
  - title and section bars in a dark corporate blue with white text, with an optional horizontal gradient;
  - white data lists with a navy selection;
  - square corners everywhere (radius 0);
  - a plain system sans at 11-12 px (Tahoma or Verdana, both on macOS; no bundled font unless its licence is checked) and a fixed-pitch font for numbers;
  - gauges and bar graphs in flat VGA-style colours: green, amber and red bands on black or white;
  - lamps as round, flat-shaded indicators.
- **No logos and no trademarks.** No Ford oval, product names or splash screens. It evokes the era rather than copying a specific tool.
- **How:**
  - a `ThemeKind { Modern, Retro }` in `theme.rs`, selected from View > Theme (S8) and remembered in the UI settings;
  - Retro is a second value set for every token in §2.1-2.4 (colour roles, type scale, radii, row heights), plus one switch for bevel drawing in the shared primitives (§5.1: `header_bar`, `indicator`, buttons, inputs and panels). gpui borders take one colour per element, so a bevel is drawn as two nested borders (outer light/dark pair, inner pair);
  - the kit theme (`Theme::update`) gets the matching colours, so gpui-component widgets follow.
- **References first:** before building, collect period screenshots of dealer diagnostic software from public sources into `docs/plans/evidence/ui-retro/`, and pick the palette from them.
- **Rules still apply:** the UI text rules and the driven-signal rule (§5.3) hold in both themes, and the contrast-floor test runs on both value sets.
- **Proof:** a screenshot set of every main view in Retro next to Modern; no layout shift between the themes (same panel sizes at the same window size); `copy_lint` and the contrast test pass for both themes.

## 3. Copy

### 3.1 Terminology guide (final)

| Concept | Use | Never |
|---|---|---|
| What drives the ECU's inputs | **Vehicle** (the selector label), options **Manual / Bench / Engine** | plant, None, engine simulator, simulated engine, "the vehicle" in prose |
| The simulated engine as a data source | **Engine** (column header, mode) | Sim, simulated engine, engine simulator |
| The emulated controller as a data source | **ECU** | module, module (A9L RAM), A9L RAM |
| The loaded binary | **ROM** | ROM image, image, file |
| Code/calibration family | **Strategy**, shown only when known (for example "A9L") | labels, generic |
| A missing strategy capability | **No {engine, dashboard, self-test, key-cycle} profile for this strategy** (tooltip only, 1.1) | "models the A9L strategy only", "not known for this strategy" |
| Coolant / intake temperature | **ECT / ACT** | Coolant, Intake air |
| Mass air flow | **MAF** | Airflow, MAF (module) |
| Manifold pressure ratio | **MAP** | Manifold |
| Idle air control | **ISC** | Idle air |
| Injector pulse width | **Injector PW** | Inj. pulse |
| Battery voltage | **Battery** | Volts |
| Air/fuel ratio | **AFR** | A/F, AFR (wideband) |
| Lambda | **λ** | lambda |
| Commanded value | **target** | wanted |
| Barometric pressure | **Baro** | Barometer |
| RPM held by the dyno | **Dyno** | Hold RPM (dyno) |
| Vehicle speed | **Speed** (readout), **Rollers** (dyno control; matches the routine keyword `rollers`) | Road speed |
| Watchdog | **Watchdog**; **WD** only in compact counters | |
| Keep-Alive Memory | **KAM** | Keep-Alive Memory |
| A/D converter | **A/D** | AD |
| 1-D calibration | **Curve** | Function |
| 2-D calibration | **Table** | |
| A table or curve with no definition | **Undefined** | Found by lookup, not defined |
| A routine that stopped before its end | **Aborted** | ended early |
| Self-test input | **STI** | self-test (outside the dashboard lamp SELF-TEST) |
| Check-engine lamp | **MIL** in panels; CHECK ENGINE on the dashboard lamp | |
| Ignition key positions | **Off / Acc / On / Start** | Run (it collides with the Run transport button), I / II |

**Conflicts resolved:**
- **"Vehicle", not "Plant".** "Vehicle" is what the user sees today, two audits preferred it, and it names the Vehicle tab (section 4).
- **"Manual", not "None".** The inputs are not absent; they come from the manual controls.
- **"Engine / ECU", not "Sim / ECU".** One term for the engine data source everywhere.
- **"STI grounded", not "STI to ground".** The switch shows a state, not an action.

**Casing and format:**
- **Sentence case** for buttons, tabs, field labels, column headers, status values, empty states and messages.
- **Acronyms keep their case:** PC, SP, PSW, ECT, ACT, MAF, MAP, ISC, KAM, MIL, STI, PIP, SFR, HSO, HSI, LSO, BIDI.
- **All caps only** for dashboard lamps and `section()` headings (which upper-case automatically). `section()` is for fixed labels only, never data such as a definition name (instruments.rs:339, 535).
- **Errors** start with "Can't". No message ends with a period.
- **Units:**
  - A space between number and unit (`12.3 V`, `45 %`, `3.20 ms`, `190 °F`).
  - No space for angles (`12.5°`, `°BTDC`) or multipliers (`10x`).
  - Lower case: rpm, mph, ms, s, V, kg/h, g/s, inHg, N·m. "RPM" only as a quantity name.
- **Temperature: °F for everything the UI shows** (the ECU's own unit and the calibration axes).
  - Routine source text and its echo lines stay in °C, because they echo what the author typed.
  - **Open decision for the user:** °F is the default. Switching all chrome to °C is a one-place change if the user prefers it. This does not block any step.
- **Hex:** upper case, no `0x` or `$`, zero padded (bytes 2 digits, addresses 4). Go-to inputs still accept `0x` and `$`. bottom.rs:149 `{cmd:>3X}` becomes `{cmd:02X}`.
- **Counters:** thousands separators (`10,000`).
- **Plurals:** real plurals, never "(s)".
- **Separators:** at most one "·" per line. Prefer columns or `gap_3`. "→" is allowed for lookup results.
- **Shortcuts:** never typed into text. Tooltips come from `Button::tooltip_with_action(label, &Action, Some("EecUi"))` (gpui-component `button.rs:430`), which renders the real binding with ⌘ glyphs.
- **Ellipsis:** none on buttons. Native menu items that open a dialog use "…" (macOS HIG), and that is the only place it appears.
  - This overrides the copy audit, which banned it outright; the HIG convention applies to menus only.

**Message channels** (decided here, used by the copy table):

| Kind | Channel |
|---|---|
| Run state and stop reason | Status-bar run chip (`Running`, `Paused`, `Stopped` plus the reason) and the PC highlight. **No banner** |
| Input error | Inline on the field: ERROR border, tooltip, text kept selected, cleared on the next edit |
| Routine result, save | Toast |
| Load failure, ROM size notice | Banner. The banner is a one-line **chip in the toolbar's free space**, between the speed segment and Instruments. It never moves or covers the panels. A long message is cut short with an ellipsis; its tooltip has the whole text and the path. The close button always shows |
| Routine parse error | Inline in the editor only |

### 3.2 String changes, high and medium (every one)

"CUT" means remove the element.

The **Gate** column names the state change that must land in the **same commit** as the cut, so that no cut leaves a silent failure.

#### Rule breaks: paths, research, known gaps, future, tutorials, dashes (H)

| Ref | Old | New | Gate |
|---|---|---|---|
| disasm.rs:81 | "Open a ROM image with Open ROM... (Cmd-O) or pass it on the command line:" | CUT | Centre empty state is title `No ROM` (T_TITLE, MUTED) plus one primary button `Open ROM` |
| disasm.rs:82 | "eec-ui path/to/rom.bin" | CUT | |
| disasm.rs:84 | "Default looked for: {p}" (repo research path) | CUT | |
| instruments.rs:500 | "Definition: {name} ({source}). ✓ = the strategy has read this table with the defined column count." | CUT | Badge tooltips: ✓ `Read with defined size`, ✗ `Read with {n} columns` |
| emulator/src/tables.rs:642 | source "built in: research/05-hardware-io/a9l-tables-and-idle.md" | Not rendered by the UI | The core keeps `source` (session.rs:1505 emits it) |
| instruments.rs:496 with emulator/src/tables.rs:587-607 | long `used_when` research prose | Add a core field `notes` holding today's text; session.rs:1479 emits `notes` as well. `used_when` becomes the short line from 3.3 | UI renders `used_when` only |
| emulator/src/tables.rs:600 | "Throttle opening faster than Aetar (Tar 20). Relative units (the absolute scale is not traced)." | `used_when` "Throttle rate above Aetar" | |
| emulator/src/tables.rs:606 | "Idle logic, running: multiplies the desired idle air (raw; research §6.2)." | `used_when` "Idle, running. × desired ISC" | |
| app.rs:489 | "This routine drives the engine simulator, which models the A9L strategy only." | CUT | Routine Run is disabled when `needs_engine()` and no engine I/O map in the profile, tooltip from 1.1 |
| panels/engine.rs:36 | "The engine simulator models the A9L (Mustang 5.0) strategy; load an A9L image to use it." | CUT | Vehicle selector: Bench and Engine segments disabled, tooltip from 1.1 (section 4, L4). Until L4 lands, disable the Engine tab with the same tooltip |
| panels/engine.rs:34 | "The engine simulator is not the vehicle. Switch to it to start and drive a simulated 5.0 Mustang:" | CUT | The button stays until L4, relabelled `Use Engine`. L4 removes it |
| instruments.rs:280 | "The dashboard reads the engine simulator and A9L's RAM; this strategy has neither yet, so the gauges are empty. Its tables and curves still work." | CUT | Dashboard tab disabled when no RAM map in the profile, tooltip from 1.1. Instruments then opens on Tables |
| periph.rs:86 | "The STO output is not known for this strategy." | CUT | The Trouble codes section stays. MIL and every code field show `--`. The section header has the tooltip from 1.1 |
| machine.rs:391 | "the Keep-Alive Memory range is not known for this strategy" | CUT (unreachable once gated) | ⌘K is a no-op whenever Key cycle is disabled (app.rs:427). The Key cycle button tooltip when disabled: the 1.1 tooltip |
| periph.rs:133 | "self-test output / check engine (raw bit, polarity unknown)" | CUT | |
| periph.rs:170 | "Lamps show the output latch. The core models only b0-1 as pins (b2-7 read as 1)." | CUT | |
| periph.rs:199 | "watchdog age" / "n/a (no core getter)" | CUT the row | |
| periph.rs:94 | "None sent yet (decoding LSO bit {bit}). For KOEO: run a few seconds, key cycle (Cmd-K) so KAM is valid, ground STI and run. Codes start about 14 s later; 11 = pass." | `None` | Codes segment gets buttons `Run KOEO` and `Run KOER`, which run `koeo.routine` and `koer.routine` (section 4, L5) |
| hsi_inputs.rs:77 | "PIP square wave on HSI0, {PIPS_PER_REV} edges per rev assumed. Keep it at 0 for KOEO: the self-test aborts once the engine counts as running." | CUT | |
| hsi_inputs.rs:109 | "Bench: BP pulses on HSI2, OCC (A/D 3) and the fuel-pump monitor follow the outputs, ... Enough for KOEO; without it KOEO reports output-circuit codes." | CUT | |
| hsi_inputs.rs:110 | "Engine: a simulated 5.0 drives PIP, IDM, VSS, BP and every sensor. Start and drive it from the Engine tab below. With it stopped, KOEO runs as on the bench." | CUT | |
| bottom.rs:74 | "HSO commands as they fire (periph.hso_log)" | CUT. The tab header shows the count right-aligned: `{n} events` (mono, grouped) | |
| instruments.rs:403 | "No definition: raw unsigned cells. Rows shown are the ones the strategy has read so far (there may be more)." | CUT. Subtitle `{r}+ × {c}   u8`. The `+` appears only while more rows may exist; the same marker goes on the list row (instruments.rs:368) | |
| instruments.rs:685 | "No definition: raw X and Y, signed as the strategy's call asked for them; the scale is not known." | CUT | |
| instruments.rs:230 | U+2014 em dash placeholder | `NO_VALUE` | |
| instruments.rs:244 | U+2014 em dash gear placeholder | `NO_VALUE` | |
| emulator/src/bus.rs:66 | "unsupported image size {n} (multi-bank 8065 images not supported yet)" | "Unsupported ROM size: {n} bytes" | Shared with the CLI and session, which is fine |

#### Explanatory, duplicate, terminology (M)

| Ref | Old | New | Note |
|---|---|---|---|
| app.rs:427 | Banner "Can't key cycle: {e}" | CUT | ⌘K is a no-op when disabled (lands with machine.rs:391) |
| machine.rs:381 via app.rs:418 | "no ROM loaded" error banner from ⌘R | CUT | ⌘R is a no-op when Reset is disabled |
| app.rs:537 | "Routine \"{name}\" finished: {n} check(s) passed." | Toast `{name}: {n} passed` | Toast only when the Routines tab is not visible. Also shown in the status-bar routine segment |
| app.rs:538 | "Routine \"{name}\" finished: {p} passed, {f} failed." | Toast `{name}: {p} passed, {f} failed` | |
| app.rs:539 | "Routine \"{name}\" ended early: {why}" | Toast `{name} aborted: {why}` | |
| app.rs:586 | Banner "Stopped: {reason}" | CUT the banner | The status-bar run chip shows `Stopped` and the reason (machine.rs:68-71 below) |
| app.rs:742 | "{name} is only {size} bytes: the interrupt vectors at 2010-201F are not in the image, and the rest of 2000-FFFF reads FF" | Banner `{name}: {size} bytes, no interrupt vectors` | Update the test at app.rs:873 |
| app.rs:779 (via 216-219, 228-231) | Banner "Bad address {t:?}: {e}" | Inline error on the input: ERROR border, tooltip `Invalid address` | No banner |
| machine.rs:71 | "Watchdog reset after the instruction at {at:04X}; the CPU restarted at 2000" | `Watchdog reset at {at:04X}` | Status chip. Also machine.rs:68 "Breakpoint hit at {pc:04X}" becomes `Breakpoint at {pc:04X}`, and machine.rs:69 becomes `Illegal opcode {op:02X} at {addr:04X}` |
| toolbar.rs:20 | "{name}  ({size} bytes, labels: {labels.name})" | Identity chip: `{name}   {kb} KB   {strategy}` (strategy omitted when generic; size in bytes when not a whole KB; full path in the tooltip) | All mono except the name |
| toolbar.rs:81 | Tooltip "Power-on reset: reload the ROM image, Keep-Alive Memory is lost (Cmd-R)" | Tooltip `Reset, clears KAM` plus the kit binding | |
| toolbar.rs:93 | Tooltip "Key off and on: RAM is lost, Keep-Alive Memory is kept (Cmd-K)" | Tooltip `Key cycle, keeps KAM` plus the binding. Disabled: the 1.1 tooltip | |
| toolbar.rs:164 | Tooltip "Record the last 1000 instructions (slows Max)" | The control moves to the Trace tab header (section 4, L7). Label `Record`, tooltip `Last 1,000 instructions` | "(slows Max)" is a known-issue note |
| toolbar.rs:188 | "Load a ROM to start" | CUT (run chip shows `No ROM`) | |
| cpu.rs:111 | Legend "changed since the last run / step" | Legend `Changed` beside the LIVE swatch. The SFR swatch and its "SFR" label go (2.1) | |
| disasm.rs:80 | "No ROM loaded" | `No ROM` | The only no-ROM empty state with a body. Every other pane shows nothing or `NO_VALUE` |
| periph.rs:30 | "No ROM: outputs, timer, interrupts, HSO, A/D and watchdog show once a ROM is loaded." | CUT (the pane is empty) | |
| periph.rs:52 | "driven by the engine" / "driven by the bench" | The slider stays in place, disabled and following the live value, with the tooltip `Driven by Engine` / `Driven by Bench` (5.3) | |
| periph.rs:72 | "Volts assume a 5 V reference: value * 5 / 1023" | CUT | |
| periph.rs:107 | "LSO log full at {t:.1} s: later codes are not decoded. Key cycle to start again." | `Log full at {t:.1} s` in WARN | |
| periph.rs:132 | "MIL  LSO bit {b} = {0/1}" | `MIL` with a 10 px indicator, tooltip `LSO {b}` | The 26 px ringed circle (periph.rs:129) goes |
| bottom.rs:72 | "peek reads" | CUT | |
| bottom.rs:76 | "recording the last 1000 instructions" | CUT. Header count `{n} instructions` | |
| bottom.rs:78 | "switch Trace on in the toolbar to record" | Empty state `Trace off`, with the `Record` checkbox in the same header | |
| hsi_inputs.rs:35 | "Switch on = pin high. A pin a generator drives shows its live level." | CUT | |
| hsi_inputs.rs:74 | "PIP comes from the engine simulator (Engine tab below)." | CUT | The PIP generator moves to the Vehicle tab and shows only in Manual (L4) |
| hsi_inputs.rs:86 | Label "Vehicle" (right panel) | Moves to the Vehicle tab header. Options `Manual`, `Bench`, `Engine` (hsi_inputs.rs:81) | |
| hsi_inputs.rs:108 | "Nothing reacts to the outputs; every input is what the controls here say." | CUT | |
| panels/engine.rs:39 | Button "Use the engine simulator" | `Use Engine` until L4, then CUT | |
| panels/engine.rs:172 | "Ambient" "{:.0} °C" | `Ambient` "{:.0} °F" | Temperature rule (open decision) |
| panels/engine.rs:214 | "Dyno: RPM and road speed are held at the sliders; the engine ignores idle air and spark." | CUT | |
| panels/engine.rs:216 | "Free running: the module's idle air, spark and fuel set the torque; the gear and clutch couple it to a 1,550 kg car." | CUT | |
| panels/engine.rs:251 | "Coolant" | `ECT` | |
| panels/engine.rs:252 | "Intake air" | `ACT` | |
| panels/engine.rs:264 | "Idle air duty" | `ISC duty` | |
| panels/engine.rs:279 | Column "simulated engine" | `Engine` | |
| panels/engine.rs:280 | Column "module (A9L RAM)" | `ECU` | |
| panels/routines.rs:71 | "none yet: edit a routine and Save" | `None` | |
| panels/routines.rs:151 | "Run a routine to see its steps and checks here." | CUT (empty log) | |
| panels/routines.rs:156 | "ended early: {why}" | `Aborted: {why}` | |
| panels/routines.rs:251 | Banner "Saved as {full path}" | Toast `Saved {file name}` | |
| instruments.rs:237 | Gauge "Coolant °F" | `ECT °F` | |
| instruments.rs:242 | Gauge "Idle air %" | `ISC %` | |
| instruments.rs:274 | Readout "Inj. pulse (module)" | `Injector PW` | |
| instruments.rs:277 | Readout "Intake air" | `ACT` | |
| instruments.rs:282 | "The engine simulator is not the vehicle: gauges show what the module reads (switch Vehicle to Engine for speed, AFR and idle air)." | CUT (those gauges show `NO_VALUE`) | |
| instruments.rs:360, 552 | Section "Found by lookup, not defined" / "Found by lookup" | `Undefined` | One header style (L12) |
| instruments.rs:362 | "The table lookup routine was not found in this image." | `No lookup routine` | |
| instruments.rs:364 | "Run the emulator: tables appear as the strategy reads them." | `None read` | |
| instruments.rs:448 | "the strategy reads it with {n} columns: the definition does not fit this image" | `Read with {n} columns` (ERROR, with the ✗ badge) | |
| instruments.rs:451 | "Not read since the last reset (the strategy is not using it now)." | `Not read since reset` | |
| instruments.rs:555 | "The function lookup routines were not found in this image: defined curves show without a live cursor." | `No lookup routine` | |
| instruments.rs:557 | "Run the emulator: curves appear as the strategy reads them." | `None read` | |
| instruments.rs:580 | X label "{x_name} ({x_unit})", which renders "RPM (rpm)" | Use `axis_title()` as tables do, giving `RPM` | |
| instruments.rs:581 | "Function at {a:04X}", "X (raw)", "Y (raw)" | `Curve {a:04X}`, `X raw`, `Y raw` | |
| labels.rs:33 | BIDI names "?" (b0, b7) | `BIDI0`, `BIDI7` | |
| emulator/src/tables.rs:587 | used_when 9574 (long) | `Part throttle. Gives way to load-management spark above 1600 RPM` | The long text moves to `notes` |
| emulator/src/tables.rs:589 | used_when 95C4 (long) | `Part throttle. Takes over from base spark above 1600 RPM` | |
| emulator/src/tables.rs:595 | used_when 9BF0 (long) | `Open loop. × ACT and WOT multipliers, minus startup enrichment` | |
| emulator/src/routine.rs:574 | Log "needs the engine simulator (Vehicle: Engine)" | `Requires Engine vehicle` | Shared with the session's routine runner (session.rs:1617-1633). Agents read it too, which is fine |
| emulator/src/routine.rs:575 | Abort "this routine needs the engine simulator as the vehicle" | `Requires Engine vehicle` | In the UI, Run is also disabled when `needs_engine()` and Vehicle is not Engine, tooltip `Requires Engine vehicle` |

### 3.3 Low items, grouped

Apply all of these in the casing and terminology step (section 7, S1e).

- **app.rs:**
  - 212, 224: placeholder "Go to (hex)" becomes `Go to`.
  - 335: becomes `Can't load {name}: empty file`.
  - Abort reasons:
    - 338 becomes `ROM opened`.
    - 407 becomes `Reset`.
    - 424 becomes `Key cycle`.
    - 494 becomes `Replaced`.
  - 459: becomes `Can't open Instruments: {e}`, with `{e}` instead of `{e:#}`.
  - 476 and 483 banners: CUT. Run is already disabled with no ROM, and the parse error already shows inline.
  - 726: toast becomes `{n} watchdog resets ({total} total)`, with a proper singular.
  - 745: becomes `{name}: {size} bytes, first E000 mapped`. Update the test at app.rs:875.
  - 747: becomes `{name}: {size} bytes, unmapped reads FF`.
- **machine.rs:**
  - 40: `Can't open {file name}: {cause}` in plain words, with the full path in the banner tooltip. For example `Can't open rom.bin: file not found`, not `No such file or directory (os error 2)`.
  - 49: "(in memory)" becomes `Untitled`.
  - 363: becomes `Can't load {name}: {e}`.
- **toolbar.rs:**
  - 43: button "Open ROM..." becomes `Open ROM`.
  - 44, 57, 69, 105: tooltips become `tooltip_with_action` with the labels `Open ROM`, `Run` / `Pause` (dynamic), `Step` and `Instruments`.
    - main.rs:47-48: bind F10 after S, so that F10 is the binding shown.
  - 133, 143, 153: CUT the Break-on tooltips.
  - 190: `Running` / `Paused`.
  - 193: "measuring" becomes `NO_VALUE`.
  - 207-219: labels `Instructions`, `Time`, `Speed`, `WD kicks`, `WD resets`, `Illegal`, `Interrupts`, `Breakpoints`.
  - 208 with run_loop.rs:119: the value is `{:.3} s`.
  - 213: tooltip becomes `Emulated / wall, 1 s`.
  - 220: CUT "frame".
- **cpu.rs:**
  - 61: becomes `00-01 Zero register`.
  - 63: becomes `10-11 SP`.
  - 98: becomes `States`.
  - 99: "Register file 00-FF" becomes `Registers`.
  - 113: the "SFRs (peek)" section is CUT with its list (L6).
- **periph.rs:**
  - 57: becomes `{:.3} V`.
  - 71: becomes `A/D inputs`.
  - 84: becomes `Trouble codes`.
  - 97: `Slow` / `Fast`.
  - 147: becomes `Empty`.
  - 156: becomes `{n} (log full)`.
  - 165: becomes `LSO (02)`, value `{:02X}  {:08b}`.
  - 168: becomes `BIDI (03)`, value `latch {:02X}  pins {:02X}`.
  - Casing: 175 `Timer`, 176 `In service`, 178 `Mask (08)`, 180 `Pending (09)`.
  - 187: becomes `HSI sample (0B)`.
  - 190: one row, `Taken` with `NO_VALUE` or the list.
  - 194: becomes `Fired`.
  - 197: becomes `Last A/D`, value `{X} {name} = {v} ({hex})`.
  - 198: becomes `Watchdog`, `Enabled` / `Disabled`. The kick count is dropped because it duplicates the counter.
  - 217: becomes `On demand {..}   Memory {..}`.
- **bottom.rs:**
  - Tabs:
    - 49: `HSO log`.
    - 50: `Trace`.
    - 51: `Vehicle` once L4 lands, `Engine` before that.
    - 52: `Routines`. The running state moves to the status bar.
  - Headers:
    - 94: `Addr`.
    - 100: `#  States  t ms  Time  Cmd  Bits`.
    - 101: `#  PC  Instruction  SP  PSW  States`.
  - 116: empty states:
    - HSO log: `No events`.
    - Trace: `No instructions` when recording, `Trace off` otherwise.
    - No ROM: nothing.
- **hsi_inputs.rs:**
  - 42: drop the "~" suffix. Use a disabled switch with the tooltip `Driven by Engine` / `Driven by Bench`. An unnamed pin shows `HSI{i}`.
  - 55: becomes `STI grounded`.
  - 69, 71: becomes `PIP`, value `{:.0} rpm`.
- **panels/engine.rs:**
  - 84-87: `Stalled`, `Off`, `Cranking {s:.1} s`, `Running {s:.0} s`.
  - 101: becomes `Dyno`.
  - 116, 134: CUT the tooltips.
  - 166: becomes `Clutch {:.0} %`.
  - 192: tooltip becomes `Ambient`.
  - 202: tooltip becomes `194 °F`.
  - 249: becomes `Speed`.
  - 254-256: becomes `MAF`, values `{:.1} kg/h ({n})` / `{n}`.
  - 258: becomes `MAP` `{:.0} % baro`.
  - 260: becomes `λ L/R`, ECU value `{x} target`.
  - 261: becomes `EGO`.
  - 262: becomes `Spark` `{a:.1}°`.
  - 263: drop "(cyl 1)".
  - 267: becomes `Baro`.
  - 269: becomes `Flags`.
  - Placeholders at 225, 244 and 246 become `NO_VALUE`.
- **panels/routines.rs:**
  - 85: becomes `Untitled`.
  - 90: becomes `{n} steps, Engine`.
  - 112: CUT the tooltip.
  - 121-122: label `Save as` for built-ins, `Save` otherwise. CUT the tooltip.
  - 154: becomes `Step {a}/{b}`. The line already shows in the editor gutter, and this fixes the truncation in shot 15.
  - 155: becomes `Finished`.
  - 192: the info mark "·" becomes no glyph (blank column, same width).
  - 234: becomes `Discard changes?`.
  - 263: becomes `Delete "{name}"?`, with no detail line.
- **routines.rs:**
  - 8: becomes `name Untitled`.
  - 9: CUT the `about` line.
  - 111: becomes `Can't save: no home folder`.
  - 112: becomes `Can't create folder: {e}`.
  - 126, 133: `Can't delete {file name}: {e}` / `Can't save {file name}: {e}`.
- **instruments.rs:**
  - 180: CUT (unreachable, IA-14).
  - 181: CUT. The window has no no-ROM state because Instruments is disabled with no ROM.
  - Gauges and lamps:
    - 235: `mph`.
    - 238: `Battery V`.
    - 239: `AFR`.
    - 240: `Spark °BTDC`.
    - 251: `SEQUENTIAL`.
  - Readouts:
    - 267: `Clutch {:.0} %`.
    - 275: `MAF`.
  - List badges, 347-349 and 542: ✓ (OK), ✗ (ERROR) or blank.
  - Tables:
    - 394: `Table {a:04X}`.
    - 397-398: `Row` / `Col`.
    - 401: `u8`.
    - 407: `No table`.
    - 415: `AFR`.
    - 418: subtitle `{addr}   {r} × {c}   {unit}` as separate mono spans with `gap_3`, no "·". For an undefined table the title is already `Table {addr}`, so the subtitle drops `{addr}`: `{r}+ × {c}   u8` (fixes "Table at 9CE8   9CE8 · ...", shot 22).
    - 422: button "Show λ" / "Show A/F" becomes a segmented `λ | AFR`. The title unit follows the selection.
  - Live state:
    - 444, 666: indicator plus `Live` (OK) or `Idle` (MUTED). The dot is the shared indicator primitive, not a text glyph.
    - 446, 668: `{ago}, {n} reads` in mono.
    - 460: becomes `Blend  9574 {a} %  95C4 {b} %  Lugtmr {n}/32`.
  - Curves:
    - 582: `No curve`.
    - 669: `Not read since reset`.
    - 681: subtitle `{addr}   {n} points` as spans, no "·". For an undefined curve (title `Curve {addr}`) the subtitle is `{n} points` only.
- **labels.rs:**
  - **One pattern for unnamed inputs: the generic channel name.** 30: A/D "spare" (channels D-F) becomes `ADD`, `ADE`, `ADF`. 31: HSI "-" (pin 4) becomes `HSI4`. 33: BIDI "?" becomes `BIDI0` / `BIDI7` (3.2).
  - 41: `AD0`..`AD15` become `AD0`..`ADF`.
  - 56: `A/D`, `HSI DAT`.
  - 61: `HSO full`, `HSI ovf`, `HSI rdy`, `A/D rdy`, `In svc`, `Svc hi`, `b6`, `b7`.
  - 65-78: SFR names in sentence case with A/D:
    - `A/D lo / cmd`
    - `A/D hi / WD`
    - `Timer lo`
    - `Timer hi`
    - `Int mask`
    - `Int pending`
    - `HSI/HSO time lo`
    - `HSI/HSO time hi`
  - Update the test at labels.rs:95.
- **Core, emulator/src:**
  - tables.rs `used_when` (the long text moves to `notes`):
    - 591: `Part throttle. Weighted by barometric pressure`.
    - 592: `Part throttle. Scaled by EGR activity`.
    - 597: `Open loop. Subtracted from λ, fades over 45 s after start`.
    - 602: `Economy mode. Scaled by barometric pressure`.
    - Every `used_when` is plain words: no RAM, scalar or flag names (Lugtmr, Mfamul, Bp),
      addresses or ledger ids. The copy lint checks it (`used_when_lines_have_no_strategy_identifiers`).
    - 604: `Subtracted when stationary or above 510 rpm/mph`.
  - routine.rs:
    - 343, 424: `More than {N} steps`.
    - 603: "n/a" becomes `--`.
    - 604: `Timeout: {sig} {cmp} ({v})`.
    - 627: `Finished: {n} passed`.
    - 629: `Finished: {p} passed, {f} failed`.
    - 691: `Dyno {r} rpm` / `Dyno off`.
    - 742: `{sig} {cmp}: {v}`.
  - **`warmup_rate`** (engine.rs:353 `Control::name`) is also a session JSON key (session.rs:366, 1808; bench/src/lib.rs:143, 515), so **do not rename it**.
    - Instead, routine.rs parse errors use the DSL keyword `warmup` through a routine-local name.
    - Update the routine.rs:948-949 assertions.
- **Window titles:**
  - main.rs:70: the ROM file name, or `EEC-IV` with no ROM.
  - app.rs:451: `Instruments`.
- **Kept as is:** every row the copy audit marked KEEP, the routine DSL diagnostics, the step echoes, and the CLI text in app.rs:54-60 and main.rs:36, 77.

---

## 4. Layout and IA changes (prioritised)

**Conflict resolved: staged, not a big-bang workspace rewrite.**
- The workflow audit's five-workspace shell is the right long-term target. It is also a large refactor while other builds are editing the same files.
- L0 to L14 fix every reported problem inside today's three-column + bottom-panel + Instruments-window layout, and each one maps onto a future workspace.
- L15 is the optional move to workspaces after the incoming features land.

| # | Sev | Change | Files |
|---|---|---|---|
| L0 | H | **Strategy identity from the code, not the file name.** Today `labels::for_rom` (labels.rs:51-53, called at machine.rs:367) picks the A9L labels, bench, engine, KAM and MIL bit when the *file name* contains "A9L", while the table definition already comes from the code (`identity::identify(bus).strategy`, tables.rs:540). A renamed A9L file loses the Vehicle modes and Key cycle; a non-A9L file named "A9L" gains them. Pick `Labels` from `identity::identify(bus).strategy`, the same call the definition uses. **Every profile gate (1.1) depends on this, so it lands with or before S1b.** The identity chip (L7, L14) shows the same strategy. | labels.rs:50-53, machine.rs:360-372 |
| L1 | H | **One bottom-panel height, user resizable.** Replace the fixed `HEIGHT 210` (bottom.rs:16) and the Routines `HEIGHT 360` (routines.rs:17) with `v_resizable` (gpui-component `resizable.rs:34`) between the columns and the bottom panel. Default 300 (324 since the ignition switch: 300 plus the Vehicle tab's 24 px phase strip, `settings::BOTTOM_DEFAULT`; a settings file that saved 300 keeps 300), minimum 180, maximum 60 % of the window. Keep the size for the session (persist it once a settings file exists). This removes the 150 px jump between tabs (shots 12 vs 14) and the clipped Engine controls. | app.rs:799-840, panels/bottom.rs:54-66, panels/routines.rs:17 |
| L2 | H | **Fixed tab labels.** `Memory  HSO log  Trace  Vehicle  Routines`. Counts and state move into each tab's own header row, right aligned, mono, grouped: `10,000 events`, `1,000 instructions`. Routine running state goes to the status bar (L3). | panels/bottom.rs:47-52, 70-80 |
| L3 | H | **Status bar at the bottom edge, fixed slots.** Move `render_status` below the bottom panel (SURFACE, 22 px, T_NOTE). Details in the three rows below. | panels/toolbar.rs:181-221, app.rs:836-840 |
| | | Slots, left to right: run chip (fixed width; `No ROM`, `Running`, `Paused`, `Stopped  {reason}` in ERROR for breakpoint or illegal, WARN for watchdog and for the core debugger's other stops, worded as `eec-bench` words them: `Write of 029A at 2AC8`, `Read of 029A at 2AC8`, `Returned`, `Reached 2AC8`, `Interrupt 2 after 2AC8`, `Condition at 2AC8 failed`, banked as `8:E98F` on an 8065; the window has no control that sets those yet, DBG1); `Time`; `Speed`; then, when Vehicle is Engine, a vehicle strip `{rpm} rpm  λ {a}/{t}  Spark {s}°  Load {l} %  CL/OL`; `MIL` indicator; routine segment `{name}  Step {a}/{b}` while running (click opens Routines); then right aligned the debugger counters `Instructions  WD kicks  WD resets  Illegal  Interrupts  Breakpoints`. | |
| | | Every value is in a fixed-width, right-aligned mono slot (Instructions 13 ch, Time 11 ch). CUT `frame`. Gives the tuner a persistent engine summary next to the debugger (visual H). | |
| | | The banner becomes a message chip in the toolbar's free space: never over or pushing the panels. | |
| L4 | H | **Vehicle tab** (replaces the Engine tab and the right-panel Vehicle block). Layout in the four rows below. Removes the duplicate plant selector and the duplicate RPM control (IA-04). | panels/engine.rs, hsi_inputs.rs:66-113, panels/bottom.rs, machine.rs (Plant labels only) |
| | | Header row: `Vehicle` segmented `Manual | Bench | Engine` (Bench and Engine disabled with the 1.1 tooltip when there is no engine I/O map in the profile); in Engine mode, `Start` (primary) and `Stop` and the mode text (`Running 12 s`, mono). | |
| | | Left column (controls, `slider_row`, ROW_CTRL): Manual shows `PIP` (the generator, moved from hsi_inputs.rs:69). Engine shows Throttle, Gear, Clutch readout, Brake, Dyno, RPM, Rollers, Ambient, Warm-up, Cold/Hot, Signature PIP. Bench shows no controls. | |
| | | Right side: the readout table `Engine | ECU`, numbers right aligned in fixed columns, `NO_VALUE` muted. An ECU value differing from the Engine value beyond a per-row tolerance is drawn in WARN (RPM 50, ECT 3 °F, MAF 5 %, spark 2°, λ 0.03). Readouts sit in two side-by-side groups of 9 rows, so nothing hides below the fold at the default height. | |
| | | When Vehicle is not Engine, the Engine column header and values are `NO_VALUE`. Bench shows the ECU column only. | |
| L5 | H | **Right column split: segmented header `State | Inputs | Codes`.** Remembered per session. | panels/periph.rs:24-77, hsi_inputs.rs |
| | | State: Outputs, Timer and interrupts, HSO, A/D and watchdog. | |
| | | Inputs: A/D sliders, HSI switches, `STI grounded`. | |
| | | Codes: `Run KOEO` / `Run KOER` (xsmall; they run `koeo.routine` / `koer.routine` and switch the bottom panel to Routines), the MIL row, then Fast, Slow, On demand and Memory, plus the `Sent {a}-{b} s, {n} pulses` line. | |
| | | Codes are no longer below a scroll more than 1,000 px tall (IA-05). | |
| L6 | M | **CPU column.** Pin the PC/SP/PSW/flags/States block, and scroll only the register grid. CUT the SFR list (cpu.rs:113-114). It is duplicated by the grid tooltips and the State rows (IA-09). | panels/cpu.rs:47-115 |
| | | While running, the changed-byte highlight marks bytes changed in the last 250 ms window, with no fade animation (motion 1). Paused keeps the "since the last run or step" baseline. Fixes "60 % of the grid in yellow" (shots 02, 12). | |
| | | Cells get HOVER, so the tooltip target shows. | |
| L7 | M | **Toolbar regroup.** `[Open ROM] | [Run] [Step] [Reset] [Key cycle] | [1x 10x Max]  (spacer)  [Instruments] [identity chip]`. | panels/toolbar.rs:32-178 |
| | | `Break on` moves to the disassembly header as one xsmall menu button `Break on` with a count (`Break on 2`), listing Breakpoints, Illegal and Watchdog as check items. | |
| | | `Trace` moves to the Trace tab header as the `Record` checkbox. Both are also in the Run menu (L10). | |
| | | Instruments is disabled with no ROM, and ⌘I is a no-op then. | |
| | | Separators use one `theme::vsep()`. | |
| L8 | M | **Disassembly.** One header-bar primitive (28 px, SURFACE, bottom BORDER, 12 px semibold title, tools on the right), used by all three columns. | panels/disasm.rs:23-142, app.rs follow-PC |
| | | While running with Follow PC, re-centre at most 4 times a second and draw the PC row at 40 % ACCENT. Paused gets full ACCENT. | |
| | | Keep the 20 px gutter outside the PC fill, so the breakpoint dot always sits on BG (2.07:1 becomes 5.7:1). | |
| | | Row HOVER. A click selects a row (SELECTED), which gives F9 a target. | |
| L9 | H | **Instruments window gets transport and shortcuts.** Root `.key_context("EecUi")` and `on_action` handlers forwarding to `EecApp` through its `WeakEntity`. Space, S, F10, ⌘R, ⌘K, ⌘O and ⌘I then work there (today only ⌘Q does). | instruments.rs:168-194, main.rs:45-54 |
| | | The right end of its tab bar shows the run chip plus `Run`/`Pause` and `Step`. | |
| L10 | H | **Native menu bar** (`cx.set_menus`; gpui-component has `native_menu/macos.rs`). | main.rs |
| | | File: Open ROM… ⌘O, Close window ⌘W. | |
| | | Run: Run/Pause Space, Step F10, Reset ⌘R, Key cycle ⌘K, Speed (1x ⌃1, 10x ⌃2, Max ⌃3), Break on ▸ (Breakpoints, Illegal, Watchdog), Trace. | |
| | | View: Memory ⌘1, HSO log ⌘2, Trace ⌘3, Vehicle ⌘4, Routines ⌘5, State/Inputs/Codes (⌥⌘1-3), Go to address ⌘L, Toggle breakpoint F9, Instruments ⌘I. | |
| | | Window. | |
| | | Menu items render their bindings, which makes the shortcuts discoverable. | |
| L11 | M | **Dashboard.** One lamp row across the top. Gauges sized from the window width (no fixed 290/168). | instruments.rs:223-298, gauge.rs:131-145 |
| | | Caption above the hub (r - 0.35r), readout below it, so neither collides with the min/max ticks. | |
| | | The ECT scale runs -40 to 260 °F, so a cold engine no longer pins below the minimum (shot 16). | |
| | | Needle TEXT, red zone ERROR. | |
| L12 | M | **Tables and Curves.** Sort by group before building the list, so `Spark` appears once (shot 17). | instruments.rs:327-687 |
| | | One header style: definition name as a sentence-case header, groups as `section()`, then `Undefined`. | |
| | | Table corner label: the column axis title above the header row and the row axis title above the row labels, with no `\` corner (shot 20 clipping). | |
| | | Curve plot: snap the bounds to nice ticks and label every grid line (T_MICRO mono). The end sentinel X values (`-8192`, `8191.8`, `16383.8`) shown muted. | |
| | | The definition `used_when` shows under the title in MUTED, one line. | |
| L13 | M | **List behaviour** (Tables, Curves, Routines). HOVER differs from SELECTED. Arrow keys, Home and End move the selection. While a routine runs, the Routines list text is MUTED and not clickable. | instruments.rs:308-324, 337, 533, panels/routines.rs:40-60 |
| L14 | L | **Identity chip** (from L7). Click opens a popover with File, Size, Strategy and Definition rows, then Engine, Dashboard, Self-test and Key cycle (✓ or `--`; see 1.1). Data only, no prose. | panels/toolbar.rs:20 |
| L15 | L | **Optional, after the section 6 features land: workspaces.** Debugger (CPU, disassembly, State, plus Memory/HSO/Trace), Vehicle (L4 plus dashboard), Calibration (Tables/Curves with an inspector, and the home for table editing), Diagnostics (Codes, Faults, Inputs), Routines. ⌘1-⌘5 move from bottom tabs to workspaces. | new `workspace.rs`, app.rs |
| | | Every piece built in L1-L12 moves over unchanged. | |

**Not adopted or deferred** (from the audits, with the reason):

| Proposal | Decision | Reason |
|---|---|---|
| Five-workspace shell (workflow 5.1-5.2) | Deferred to L15 | Large refactor while other builds edit the same files. L1-L14 fix the same problems in place |
| Resizable side columns (IA-07) | Deferred | The bottom split (L1) fixes the reported jump. Side columns stay at 372/360 px until workspaces, where each split is resizable |
| Recent files and drag-and-drop on the empty state (workflow section 4) | Deferred | New features, not polish. The empty state has room for a recent list later without a layout change |
| Table and curve editing (IA-03) | Deferred to the Calibration workspace (L15) | A new feature with its own design (cell selection, typed entry, undo, write-back). No UI hint of it before it ships |
| Step over/out, run to cursor, Breakpoints tab, symbols in the disassembly (workflow P2) | Deferred | New debugger features. F9 and row selection (L8) are the only debugger additions here |
| Status bar at the top with an engine strip (visual) vs counters moved to a Debugger header (workflow) | Merged in L3 | Bottom status bar with both; counters move to the Debugger header only under L15 |
| Temperature preference setting (visual) | Not adopted | One unit (°F) app-wide is simpler; the open decision in 3.1 covers a switch to °C |
| Hiding unavailable sections (copy) | Not adopted | Rule in 5.3: disabled with a tooltip |

---

## 5. Component and state fixes

### 5.1 Shared primitives (in theme.rs)

| Primitive | Spec | Replaces |
|---|---|---|
| `indicator(label, state, role, size)` | Dot form (8 px, panels) and pill form (dashboard). Off is a FAINT ring with MUTED text. On is a filled role colour; pills carry ON_STATUS text. | `theme::lamp` (theme.rs:62-68), dashboard lamps (instruments.rs:200-210), the 26 px MIL (periph.rs:126-129), the "●" text glyphs (instruments.rs:444, 666) |
| `header_bar(title, tools)` | 28 px, SURFACE, bottom BORDER, 12 px semibold | Three different column headings (cpu.rs:23, 89; disasm.rs:23-30; periph.rs:29) |
| `empty(title, action)` | Centred, T_TITLE MUTED, one optional xsmall primary button | Used **only** in the disassembly pane. Lists use a one-word MUTED line (`None`, `None read`, `No events`, `Trace off`) |
| `slider_row(label, slider, value)` | Label 64 px MUTED, slider flex, value 56 px mono right-aligned TEXT, `ROW_CTRL` | Label widths 64/40/58, slider widths 180 vs flex, value widths 80/30/42/44 and MUTED vs TEXT values (engine.rs:77-79, periph.rs:50-56, hsi_inputs.rs:69-71, 86) |
| `table::{header_cell, row, num_cell, label_cell}` | Header on RAISED with MUTED 11 px; numbers mono right aligned | Engine readouts, curve points, heat-grid headers |
| `goto_input()` | Identical in disassembly and memory; inline error state | disasm.rs:31, bottom.rs:73 |
| `vsep()` | 1 px BORDER_STRONG, 16 px tall | toolbar.rs:112, 127 |

### 5.2 Controls

| Ref | Sev | Current | Fix |
|---|---|---|---|
| toolbar.rs:117, engine.rs:157, 182, hsi_inputs.rs:92, instruments.rs:422 | H | Exclusive choices use `.primary()`, which looks like the Run CTA | `ToggleGroup::new(..).segmented()` (gpui-component `button/toggle.rs`) for Speed, Gear, Warm-up, Vehicle, `λ | AFR`, State/Inputs/Codes. `.primary()` only for the single main action in a region: Run, Start, routine Run, `Open ROM` in the empty state |
| toolbar.rs:54-55 | M | Run is `.primary()` with a fixed 64 px width | Keep the fixed width (it stops label-change shift). It becomes ACCENT through the kit override |
| Checkbox vs Switch | L | No rule | **Switch** applies machine or vehicle state at once: HSI pins, STI grounded, Dyno, Signature PIP. **Checkbox** is a viewer or recording option: Break on items, Follow PC, Record |
| periph.rs:54, engine.rs:78 | H | A disabled slider renders as a solid white bar with no thumb, which looks more active than an enabled one (shots 24, 12) | Disabled: track and fill at 35 % opacity, no thumb, value text MUTED. A driven slider also follows the live value (5.3) |
| disasm.rs:48 | L | `.xsmall().ghost()` Clear breakpoints | Keep ghost; mono count; disabled at 0 (already) |
| routines.rs:104 | info | Stop routine `.danger()` | Keep |

### 5.3 Driven and disabled (one pattern)

**Driven by a model** (the same look for HSI, A/D and the Engine controls):
- **A switch or checkbox is only for state the user owns.** A value that the strategy, the engine model, a generator or a routine changes while running is never drawn as a switch, a checkbox or a moving slider thumb. (Owner's rule, 2026-11-20: a driven HSI pin drawn as a disabled `Switch` flaps at crank rate, hsi_inputs.rs:40-50.)
- When a source takes the value over, the control turns into an indicator of the same footprint, so the row does not shift:
  - a bit (HSI pin, STI, LSO, a flag) becomes a `theme::lamp`;
  - an analog value (A/D channel, RPM) becomes a read-only bar or meter with its number.
- A signal that switches faster than the display can show (PIP, the spark output, an HSO channel) is shown as activity, not level: a lamp lit while edges arrive, plus frequency and duty (for example `PIP  53.3 Hz  50 %`), from the edge log (`Periph::hsi_edge_log`, the HSO edge ring). A level lamp sampled at the frame rate aliases and is not used for these.
  - "While edges arrive" follows the signal: the lamp, frequency and duty are measured over 2.5 of the pin's latest periods (at least 0.5 s, at most 3 s). A slow signal (VSS at walking pace, PIP at the generator's lowest step, an injector fired once per engine cycle at a slow crank) stays lit with its numbers down to about 0.8 Hz. A lone pulse lights the lamp for 0.5 s with no numbers.
  - The MIL and the LSO bit lamps light for a bit that was high at any time since the last frame (the core's LSO change log), so a code pulse shorter than a frame, or one at 10x, still shows. The LSO (02) readout stays the latch.
- The indicator carries an INFO dot and the tooltip `Driven by Engine`, `Driven by Bench` or `Driven by Routine`. When the source lets go, the user's control returns with the user's last value.
- It is never replaced by prose (periph.rs:51-55 today swaps the slider out and shifts the row).
- Audit while running (S2d, S5): with the Engine vehicle running and a routine active, no switch, checkbox or slider thumb on screen changes state unless the user clicks it.

**Unavailable for this ROM:**
- The control stays visible and is disabled, with the tooltip from 1.1.
- Readouts with no source show `NO_VALUE`.
- No section is hidden and no prose is shown.
- **Conflict resolved:** the copy audit wanted silent hiding, the workflow audit wanted disabled controls with a reason, and the visual audit wanted visible "Not available" text. The rule is disabled with the reason in a tooltip only.
  - A hidden control looks like a missing feature.
  - Visible prose about a gap breaks the brief.
  - A tooltip that names a requirement is a fact, and it appears only on demand.

| Control | Disabled when | Tooltip |
|---|---|---|
| Run/Pause, Step, Reset | no ROM | none (no-op shortcuts) |
| Key cycle | no ROM, or no KAM range | the 1.1 tooltip (only when a ROM is loaded) |
| Instruments | no ROM | none |
| Vehicle: Bench, Engine | no engine I/O map in the profile | the 1.1 tooltip |
| Vehicle: Start | Vehicle not Engine, or no ROM | none |
| Vehicle: Stop | engine Off, or no ROM (today only `mode == Off`, engine.rs:136) | none |
| Dashboard tab | no RAM map in the profile | the 1.1 tooltip |
| Routine Run | no ROM; parse error; `needs_engine()` and no engine I/O map in the profile; `needs_engine()` and Vehicle is not Engine | the 1.1 tooltip (third case), `Requires Engine vehicle` (fourth case) |
| Run KOEO | no ROM, no STO line or code table in the profile, or a routine running | the 1.1 tooltip (the second case only) |
| Run KOER | as Run KOEO, plus Vehicle is not Engine (the routine needs the engine) | the 1.1 tooltip / `Requires Engine vehicle` |
| Clear breakpoints | 0 breakpoints | none |

**Tooltips on disabled controls:** gpui-component `Button` attaches its tooltip whatever the disabled state (button.rs:889-901), so the requirement tooltips work on buttons as is. Check `Tab` and `ToggleGroup` items in the running app; where a disabled item shows no tooltip, put the tooltip on a wrapping `div` with an id.

**Shortcuts never bypass a disabled control** (fixes app.rs:418 and app.rs:427):
- ⌘R, ⌘K and ⌘I are no-ops when their button is disabled.
- Space, S and F10 already are.

### 5.4 Empty, error, focus

- **Empty (no ROM):**
  - The disassembly shows `empty("No ROM", Open ROM)`.
  - The CPU, State, Inputs, Codes and bottom panes render nothing.
  - The run chip shows `No ROM`.
  - The toolbar identity chip is absent.
- **Empty (lists):** `None` (saved routines, codes), `None read` (tables, curves), `No events` (HSO log), `No instructions` / `Trace off` (Trace), `No table` / `No curve` (selection), `Empty` (HSO CAM).
- **Errors:**
  - Inline on the go-to inputs.
  - The routine parse error appears inline only, prefixed `line {n}:`. CUT the duplicate banner at app.rs:483.
  - Load errors use the toolbar banner, `Can't open {name}: {cause}`, with the path in the tooltip.
- **Focus:**
  - `ring = ACCENT`.
  - **Conflict resolved: one tab-order rule.** Every button, checkbox, switch, slider and segmented control is `tab_stop(false)`. Text inputs, lists and the routine editor stay focusable. Esc blurs any input and returns focus to the root.
  - **Trade-off, stated plainly:** this keeps Space and S safe for Run and Step everywhere. The transport, Key cycle, speed, Break on, Trace and the bottom tabs have menu items and shortcuts (L10). The panel controls (HSI switches, A/D and engine sliders, Gear, Warm-up, Vehicle segments, Dyno) do not: they are mouse-only, as the buttons are today. Making them keyboard-operable needs a focus scope that does not swallow Space; that is out of scope here.
  - Today Buttons skip the tab order while Checkboxes and Switches do not (toolbar.rs:130-168, hsi_inputs.rs:40-63, engine.rs:92).
- **New shortcuts:**
  - ⌘L focuses the disassembly go-to field.
  - F9 toggles a breakpoint at the selected row, or at the PC when none is selected.
  - ⌃1/⌃2/⌃3 set the speed.
  - ⌘1-⌘5 select bottom tabs.
  - Esc blurs.
- **Active state:** `.active(|s| s.bg(SELECTED))` on clickable rows (instruments.rs:315, routines.rs:60, disasm.rs:124).

---

## 6. Homes for upcoming features

**Rules for this section:**
- Homes are specified here only. **Nothing is rendered before its feature ships:** no placeholder tab, no disabled stub, no `Faults 0` segment.
- Where the plan docs in `emulator/docs/plans/` propose copy that breaks the rules, the replacement is given.

**Ignition switch** (`ignition-switch.md` section 3.6). **Built** (branch `ignition-switch`, 2026-11-22; shots 47 and 48) as specified here, except:
- The rotary in the Vehicle header is 24 px across, with no position labels and no spring arrow, because the 28 px header row cannot grow. Labels show from 32 px up, so only the dashboard's rotary has them. The toolbar control is the precise one.
- `[` and `]` step the key along Off, Acc, On (never into Start). The Run menu's Crank (hold) cannot be held, so it cranks until the engine runs (10 s at most), as the Vehicle tab's Start does.
- While a routine runs, the key is an indicator with the tooltip `Routine running`, and the Vehicle tab's Start is disabled for any routine.

As specified:
- **Home:**
  - A compact segmented control in the toolbar transport group: `Off | Acc | On | Start`. Start is momentary: held while the mouse is down, spring return on release or on window blur.
  - The full rotary `key_switch.rs` widget goes at the left of the Vehicle tab header, and at the left of the dashboard's top row (as the plan says).
  - Run menu: Key off, Key acc, Key on, Crank (hold).
  - ⌘K Key cycle stays as a command.
- **Labels:** `Off / Acc / On / Start`, not OFF / I / II / START. "Run" would collide with the Run transport button. ACC and ON are the real Ford switch labels.
- **Hold-to-crank key: C, not S.** S is Step (main.rs:48), so the plan's S would break stepping.
- **Plan copy rewrites:**
  - Locked tooltip "a routine is driving the key" becomes `Routine running`.
  - "Start (key)" becomes `Start`.
  - "Stall (fuel cut, key on)" becomes `Stall`. The engine button labelled Stop today is renamed once a key exists, because "Stop" then reads as key off.
  - The "VPWR" lamp is kept.
  - Starter overrun badge: `Starter overrun`.

**Phase strip** (`phase_strip.rs`). **Built** (branch `ignition-switch`, 2026-11-22; shots 49-51) as specified here, with these choices the spec left open:
- **Labels.** Each of the 15 phases has its own label and `phase.<label>` glossary key. The two self-test phases read `KOEO` and `KOER`, not `Self-test`. `Unpowered` shows in the status-bar segment while the ECU is off.
- **The chip an off-line phase takes.** Key-on, Clear flood, Underspeed and KOEO take Crank's (the engine is not yet running). Open loop, KOER and the estimate's Running take Closed loop's. Stalling takes the place of the last chip phase before it (After-start if none). Unpowered lights no chip and shows no times.
- **Passed times.** Prime reads about 0.89 s after a full prime from key-on, not 1.00 s: the pump's 1 s counts from power-up, and its first 0.11 s is Power-up.
- **Room.** The Vehicle tab's strip row is 24 px (the bottom panel's default grew to 324, L1). The status-bar segment takes only the room the counters leave, so it gives way before any counter. At the default 1280 px window it shows with the Engine vehicle and the MIL, but not with the MIL alone or while a routine runs.
- **A checklist item with no flag** (EDIS E4 S10, shots 89-91). A strategy whose phase profile has no EGO switch count (ANY1: `ego` None) still lists `EGO` in the warm-up detail, drawn in DISABLED with no value. Its tooltip is the item's definition, then the gate note `NO_FLAG` ("No such flag in this strategy"), the note the dashboard's lamps use for a missing reading role. A chain item whose ROM test has no named reason shows the reason chip `Other` (`reason.Other`).

As specified:
- **Home:** below the Vehicle tab header, full width, and in the dashboard's top row. The current phase also appears as a status-bar segment after the vehicle strip.
- **Chips:** `Power-up  Prime  Crank  After-start  Warm-up  Closed loop`.
  - Separated by `gap_2`, with no arrows.
  - The current phase is ACCENT. Passed phases are MUTED, with the duration in mono (`Prime 1.00 s`).
  - Off-line phases (Key-on, Underspeed, Stalling, Clear flood, Open loop, Self-test) replace the nearest chip's text in WARN.
- **Region chip:** `Idle`, `Part`, `WOT`.
- **Detail line:** data only, for example:
  - `Prime 0.42 s`
  - `After-start 12 s   Atmr1 33/45`
  - `Warm-up   Atmr1 64/100   EGO 0/1   Chkair off`
  - `Clear flood`
  - `Iscflg {n}`
- **Drop from the plan:**
  - the source label ("ECU" / "Engine")
  - the "INFERENCE" label on the ISC mode
  - the "(now 64)" phrasing
  - the "·" separators
- **Estimated phases** (no strategy profile) render in MUTED with the tooltip `Estimated`.

**Fault injection** (`faults.md` section 2.6):
- **Home:** one editor, in a bottom tab `Faults` placed after Routines. Under L15 it moves to Diagnostics.
- **Drop from the plan:**
  - the Instruments Faults tab
  - the mirrored bottom tab (there is only one)
  - the Engine-panel "faults on this engine" strip
- **Plus:**
  - a status-bar segment `Faults {n}`, shown only while n > 0
  - an `FMEM` dashboard lamp
  - gauge badges `FAULT` (WARN) and `FMEM` (ERROR)
- **Columns:** `#`, `Target`, `Pin`, `Kind`, `Schedule`, `State` (Pending / Active / Expired), `ECU` (FMEM bit, stored code).
- **Actions:** `Add`, `Clear`, `Clear all`, preset menu `Presets`, and a spec field with placeholder `ect open for 2`.
- **Plan copy rewrites:**
  - No "UNKNOWN" or "INFERENCE" labels on parameters.
  - A parameter with an assumed default shows its value only.
  - EDIS fault switches (SAW disconnected, coil open, VR lost) go here, not in the Vehicle tab.

**Controller status** (`controller.md` section 3.6):
- **Home:** one status-bar segment `Pad`, present only in builds with the controller feature.
  - Lit (OK indicator) when connected, MUTED when none.
  - The tooltip gives the device name and the active bindings. When unavailable, the reason is in the tooltip, never in the label.
  - Optional 2 px throttle and brake bars under the segment.
- **Toasts:** `{device} connected` / `{device} disconnected`.
- **Drop:**
  - the dashboard `PAD` lamp (it duplicates the segment)
  - the label text "Pad: none" / "Pad: unavailable (reason)"

**EDIS readouts** (`ignition-edis.md`, "UI and agents"):
- **Home:**
  - An `Ignition` group in the Vehicle tab readout table, shown only when the ignition kind is EDIS. Rows: `Kind`, `SAW`, `Advance cmd/fired`, `LOS`, `Multi-spark`, `Sync`, `Coils` (fire counts), `IDM`.
  - The firing strip is an Instruments tab `Firing`, because a 720° timeline needs width.
  - An `IGN LOS` dashboard lamp (ERROR when lit).
  - The spark gauge shows commanded and fired as two needles: TEXT for commanded, TEXT_2 for fired.
- **Drop** the plan's "shown as non-FACT in the UI" (`ignition-edis.md:158`). Provenance belongs in docs and session output, not on screen.

**Command log** (`controller.md` section 3.2 defines the log but gives it no view):
- **Home:** a bottom tab `Commands`, after Faults. Under L15 it becomes a console drawer.
- **Columns:** `Time` (emulated s, mono), `Source` (`UI`, `Pad`, `Routine`), `Command`.
- **Actions in the tab header:** `Copy`, `Save as`, `Clear`.
- **Count:** in the header, `{n} commands`.

**Bottom tab order** once everything ships: `Memory  HSO log  Trace  Vehicle  Routines  Faults  Commands`. ⌘1-⌘7 select them.

---

## 7. Implementation plan

Small, reviewable steps. Copy and tokens land first. Every gated cut lands with its gate.

**S0 setup:**
- **Screenshot build:**
  - Build into a scratch target directory, **never** the shared `emulator/target`. The visual audit's build replaced the repo binary and baked a deleted worktree into `DEFAULT_ROM` (app.rs:35).
  - For example: `CARGO_TARGET_DIR=$SCRATCH/uiux/target cargo build -p eec-ui --release`.
  - Always pass the ROM path explicitly.
- **Copy lint test:** add `ui/src/copy_lint.rs` (test only), in two parts.
  - **Source part:** scans string literals (not comments) in `ui/src/**/*.rs` only.
  - **Value part:** core strings are checked as rendered values, not as source, because the core legitimately keeps research text in `source` and `notes`. The test builds the A9L definition and lints every `used_when` and axis/unit name (never `source` or `notes`), and lints the routine log, abort and status strings produced by running each built-in routine against a stub host, plus the `bus.rs` load errors.
  - **Banned:** `—`, `–`, `…`, `...`, `(s)`, and the whole words `yet`, `TODO`, `planned`, `not supported`, `not known`, `assumed`, `research`, `docs/`, `.md`, `Cmd-`, `(Cmd`, `engine simulator`, `module`, `A/F`.
  - **Allowlist file** `copy_lint_allow.txt`, one `file:needle` per line, each with a reason: the CLI usage text (app.rs:54-60, main.rs:36, 77), the native menu "…", element ids and action names, key-binding strings, the go-to parser's `0x` / `$` prefixes, and font names.

| Step | Content | Verification |
|---|---|---|
| S1a | **No-ROM unification and leaked paths:** disasm.rs:80-84 (empty primitive with `Open ROM`), toolbar.rs:21, 188, periph.rs:30, cpu.rs:23, bottom.rs:116, instruments.rs:180-181, machine.rs:381 with the ⌘R no-op, Instruments disabled with no ROM. | Launch with a missing ROM path: shot 24 shows one `No ROM` and one button, and no path anywhere. ⌘R, ⌘K and ⌘I do nothing. `copy_lint` passes for these files |
| S1b | **L0 identity from the code, then the A9L gates plus their cuts, one commit:** labels picked by `identity::identify`; app.rs:489, engine.rs:34, 36, 39 (`Use Engine`), instruments.rs:280, 282 (Dashboard tab gate, Tables default), periph.rs:86 (`NO_VALUE` plus header tooltip), machine.rs:391 plus app.rs:427 (⌘K no-op, Key cycle tooltip). | A ROM of another strategy (or a synthetic image from the core tests): every gated control is disabled with the 1.1 tooltip, no prose appears, no shortcut raises a banner. A9L.bin renamed to x.bin: everything stays enabled. Unit tests: `Machine::load` picks A9L labels for a renamed A9L image and generic labels for a synthetic one; `Machine::key_cycle` is still refused for unknown KAM (machine.rs:1187) |
| S1c | **Tutorial and explanatory cuts:** periph.rs:72, 94, 107, 132-133, 170, 199; hsi_inputs.rs:35, 74, 77, 108-110; engine.rs:214, 216; cpu.rs:111; bottom.rs:72-78; routines.rs:71, 151. | Screenshots 01, 06-08, 12-14 retaken: none of the cut strings appear. `copy_lint` passes |
| S1d | **Instruments and core copy:** instruments.rs:230, 244, 360-364, 394-451, 500, 555-582, 669, 685; tables.rs gains a `notes` field (emitted by session.rs:1479 next to `used_when`) and gets the short `used_when` lines; bus.rs:66; routine.rs strings; app.rs:742-747 with the tests at app.rs:873-876; routine.rs:948-949. | `cargo test -p eec-emu -p eec-ui -p eec-bench` passes. Shots 17-22 retaken: no research path, no "RPM (rpm)", no "·" badge |
| S1e | **Terminology and casing pass:** every remaining row in 3.2 (M) and 3.3 (L), including labels.rs (update the test at labels.rs:95), the status-bar labels, the tab labels and window titles. Tooltips through `tooltip_with_action`. | `cargo test`. A grep of `ui/src` for `Coolant|Intake air|Idle air|Airflow|module|Function at|ended early|wanted` returns only identifiers and comments. Hovering Open ROM shows `Open ROM ⌘O` |
| S2a | **Tokens:** `theme::c`, the `Theme::update` override, `NO_VALUE`, `R`/`R_SM`, row and spacing tokens, `theme::heat` with a contrast-floor test, `theme::mono`. | Shot 01 retaken: Run, Start and selected segments are blue, not white. A unit test computes the WCAG ratio for every text token on BG/SURFACE/RAISED (≥ 4.5) and FAINT/ACCENT (≥ 3) |
| S2b | **Replace the literals** in gauge.rs, instruments.rs, cpu.rs (SFR tint out, BORDER_STRONG rule in), disasm.rs and periph.rs per the 2.2 mapping; delete `PC_BG`, `CHIP_ON`, `SFR_BG`, `MIL_ON`, `LAMP_OFF`. | `grep -n "rgb(0x\|rgba(0x" ui/src` lists only theme.rs. Shot 16: off lamps readable, the needle is white |
| S2c | **Type and controls:** everything `.xsmall()`, the type tokens, gauge text snapped, BOLD becomes SEMIBOLD, mono for every number (the 2.3 list). | Shot 02 vs the old 02: the toolbar is 12 px, and a status line recorded at 10 fps for 5 s shows no horizontal jitter |
| S2d | **Primitives:** `indicator`, `header_bar`, `empty`, `slider_row`, `table::*`, `goto_input`, `vsep`; lamps and badges migrated. | Shots 01, 12, 16: one lamp style. Disabled sliders are dim, not white (shot 24) |
| S2e | **Retro theme (§2.5):** references collected, `ThemeKind`, the Retro value set for every token, bevel drawing in the shared primitives, View > Theme (with S8; until S8 a settings toggle), the kit theme follows. | Retro and Modern screenshot sets of every main view; identical layout at the same window size; contrast and copy tests pass for both |
| S3 | **Message routing:** status run chip, toolbar banner, toasts for routine results and saves, inline go-to error. | Hit a breakpoint: the chip reads `Stopped  Breakpoint at XXXX` and no banner appears. Type `zz` in go-to: red border, no banner. Panels never move when a message appears |
| S4 | **L1 (resizable bottom panel), L2 (fixed tabs), L3 (status bar at the bottom), L7 (toolbar regroup, Break on menu, Record in Trace).** | Switching every tab never changes the panel height. Shots 03, 04 and 15: tab x-positions are identical while running. Drag the split, switch tabs, and the size holds |
| S5 | **L4 Vehicle tab and L5 State/Inputs/Codes.** | Shots 05, 07, 10-13 retaken: one Vehicle selector, one RPM control at a time, Ambient to Hot visible at height 300, ECU/Engine disagreement in WARN. Codes reachable in 1 click, and `Run KOEO` produces codes in the Codes segment |
| S6 | **L6 CPU and L8 disassembly.** | While running (shot 02): fewer than 20 % of cells are yellow, PC/SP/PSW never scroll away, the breakpoint dot on the PC row is visible. F9 toggles the selected row |
| S7 | **L9 Instruments transport and shortcuts, L11 dashboard, L12 tables and curves, L13 lists.** | In Instruments: Space runs and pauses, S steps. Shot 16: one lamp row, no caption/tick overlap, a cold ECT inside the scale. Shot 17: `Spark` appears once. Shot 19: every grid line is labelled. Arrow keys move list selection |
| S8 | **L10 native menus and the 5.4 shortcuts.** | Every menu item shows its binding. ⌘L focuses go-to, Esc returns focus, ⌘1-⌘5 switch tabs |
| S9 | **Section 6 homes, each with its feature** (ignition, phase strip, faults, pad, EDIS, command log). | Per feature: `copy_lint` passes on the new strings; no placeholder is visible before the feature ships |
| S10 | **Optional L15 workspaces.** | Separate proposal and review |

---

## 8. "Never again" checklist for UI text

Run it on every string that can reach the screen: labels, tooltips, placeholders, banners, toasts, log lines, window titles, and core strings the UI renders. `copy_lint` enforces the mechanical items.

1. **No dashes or ellipses.** No em dash (U+2014), no en dash (U+2013), no "…" or "..." except a native menu item that opens a dialog.
2. **No time words about the app.** Never "yet", "now" (as narration), "no longer", "new", "since" (about the app), "planned", "coming", "TODO", "not supported", "not known", "assumed", "about" (as a hedge).
3. **No sources.** No research notes, doc names, plan names, file paths (a user's own file path only in a tooltip), code identifiers, `snake_case`, or "FACT/INFERENCE/UNKNOWN" labels.
4. **No instructions or explanations.** No how-to sentences, formula explainers, or legends that restate a tooltip. If a procedure matters, make it a button.
5. **Gaps are states, not text.** A missing capability is a disabled control with a tooltip naming the missing profile part (1.1), or `--` in a readout. Never a sentence. No copy ever mentions a thing that does not exist (owner's hard rule, 2026-11-28): a feature or model the system lacks is not named at all, not as "not modelled" or "no model" (`copy_lint` bans those phrases). The engine bay's cylinder tooltip names knock only where the plant reports it.
6. **Glossary terms only** (3.1). Vehicle / Manual / Bench / Engine / ECU / ROM / Curve / Table / Undefined / Aborted / Off / Acc / On / Start.
7. **Case and wording.**
   - Sentence case.
   - Acronyms in caps.
   - Errors start with "Can't".
   - No trailing periods.
   - Real plurals, never "(s)".
8. **Numbers.**
   - Mono for every number.
   - A space before units (none before ° of angle or "x").
   - Hex upper case without "0x".
   - Grouped counters.
   - `--` for no value.
9. **Separators and symbols.**
   - At most one "·" per line.
   - No decorative dots. A dot appears only through `indicator()` and only for real state.
   - No glyphs without a meaning ("~", "?").
10. **Shortcuts come from the binding** (`tooltip_with_action`, menus), never typed.
11. **Placement.**
    - The string fits its slot at the minimum window size without truncation.
    - A live value has a fixed-width slot.
12. **Messages go to the right channel** (3.1 table). Nothing that updates or stops goes into a banner.
