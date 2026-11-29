# Scan tool: one panel for the diagnostic links (DCL, SCP with OBD-II)

Written 2026-11-28 from the owner's request: "a plan for a combined DCL scan-tool / OBD-II / SCP
panel". It is the roadmap's "DCL scan-tool panel (no plan yet)" (`ROADMAP.md` §2 item 6) and the
"Later" of `dcl.md` §6 ("link panel, PID list, codes over DCL"). Not started. Nothing here is
built; every address and byte below is quoted from the note named beside it.

AGENTS.md binds every step. The rules that carry most weight here:
- **Architecture 1-6:** no strategy, mode table, node address or PID list in production code. The
  panel is driven by what the loaded strategy's ledger declares and by what the module answers.
  Names are generic (`Scan tool`, `LinkKind`, `scan_codes`), never a strategy's.
- **Single source of truth:** the panel, `eec-bench` and the routines call the same session
  functions. No protocol state machine lives in `ui/`.
- **Simulation rule:** the panel does only what a tool plugged into a real car does: it sends
  requests on the wire and reads the answers. It never reads or writes the module's RAM to fill a
  field, and a check waits for the state it means to test (a list read twice across a steady
  count, as `tests/ruth_obd.rs` `steady` does).
- **Research rule:** a PID's name, unit and scale, a request's bytes and a code's format are
  traced and labelled in the ledger's `src`; what is not traced is not shown as if it were.
- **Typed contracts, bounded I/O:** the new layer returns enums and structs, not
  `Result<Value, String>`; every list, log and wait has a stated cap.

## 1. Background: the protocols

The owner asked whether SCP was the EEC-IV data protocol. **It was not.** EEC-IV's serial data
link is DCL; SCP is the EEC-V network, and OBD-II's modes ride on it.

| Link | What it is | Label and where the repo documents it |
|---|---|---|
| **STI / STO** | The self-test input (grounded to ask for a test) and output (the CHECK ENGINE line): codes as timed pulses, read by counting flashes or by a STAR tester. No live data. Every classic EEC-IV has it. | FACT: `research/06-diagnostics/technical-notes.md` §3.1-3.5 (pins 48, 17, 46). Core: `src/sto.rs`, `[self_test] sto, sti` (`ledger-format.md` §4.14) |
| **DCL** | Data Communication Link: EEC-IV's streaming diagnostic link on the modules that have the CART chip. A differential pair (RS-485 class), a UART phase at 2400 baud (Echo Module ID, Go CART), then CART frames in blocks of 16 at 2400 to 19200 baud: command tokens, status bytes, PID values, codes, KOEO and KOER by command 25. It adds to STI / STO and does not replace it. | FACT for the protocol as the strategies' code runs it: `technical-notes.md` §14, `dcl-research/cart-register-map.md`, `dcl-research/resolved/`, `dcl.md` §2-3. Pins 18 / 19 are confidence B and CONFLICT with charts that print DATA+/DATA- or SCP+/- (§14.2). UNKNOWN: Ford's own interface document (§14.9 item 1) |
| **SCP** | Standard Corporate Protocol: Ford's SAE J1850 PWM network, 41,600 bits a second, on EEC-V. The module's bus chip is the EBC of the 81C66. Frames carry a type byte, a target (a function or a node), the sender, data and a checksum. | FACT that SCP is the J1850 network: `research/06-diagnostics/scp-flash-and-debug.md` §2 (the CDAN2 strategy book, 1995). FACT for what RUTH's code does with the chip, INFERENCE for the chip-side meaning: `src/scp.rs` header, `r3-ebc-pats.md`. INFERENCE for the wire form (sender third, the checksum): `r3-obd-runs.md` §3; a bus capture would confirm it. `technical-notes.md` §14.1: "SCP: later Ford differential serial; not identical to classic DCL" |
| **OBD-II on SCP** | The legislated modes are requests to the functional address 0x6A, answered on 0x6B (FACT for RUTH: descriptors `41 6B ..`, `r3-obd-selftest.md` §2.2, §3.1). RUTH answers modes 01, 02, 03, 04, 07 by run (06 and 08 are in its dispatch, not run). Ford's own diagnostics are physical requests to the module's node: 0x13 (all codes), 0x22 / 0x23 (data and memory), 0x31 / 0x32 / 0x33 (start, stop and results of a routine), 0x3F (tester present), 0xB1 (output test). | FACT: `r3-obd-selftest.md` §3-§6, `r3-obd-runs.md` runs 2-11, `tests/ruth_obd.rs`. The tester's defaults (address 0xF1, type bytes 0x61 and 0xC4) are SAE J1979's figures in `src/scp.rs`; the standard is in the corpus since 2026-11-28 (`research/10-sources/sae-j1979-apr2002.pdf`, J1979 APR2002, a scan read by page image), so SC0 checks them against it |
| **Self-test on the bus** | RUTH has no STI or STO pin. KOEO, KOER and the output test start only by mode 0x31 routines 0x81 / 0x82 / 0x84; the on-demand codes come back by mode 0x33. | FACT: `r3-obd-selftest.md` Summary and §5; `r3-obd-runs.md` runs 7-9. The ledger form is the scheduled RUTH step R10 (`ruth-full-build.md`) |

Not settled by the corpus, and said so in the panel's research (step SC0):
- **Whether any EEC-IV module carried SCP: UNKNOWN.** No source in the repository says one did;
  the DCL scan (`dcl-research/window-scan.md`) looked for CART windows, not for a bus controller.
  INFERENCE that none did: the two families traced with the bus-controller helper (RUTH and
  CDAN4) are EEC-V; SC0 scans the EEC-IV images to confirm it.
- **DCL outside the 8061:** P3M (an 8065 image) carries the DCL command table (FACT, static only:
  `dcl-research/dcl-by-strategy.md` §1). DCL follows the strategy family and the board, not the
  model year (M0M2 1990 and X1L 1991 have it switched on).
- **The diagnostic link of the other EEC-V families** (NGIC9, RZAU1, FTE1 / CDAN4): they declare
  `obd` (stored codes read from RAM) and no `[machine.scp]`. Their bus is not traced; CDAN4 has the
  same EBC helper as RUTH (`src/scp.rs` header, `pats.md` §3.4).

### 1.1 Who speaks what in the library (by ledger, 2026-11-28)

| Declares | Strategies | A scan tool can |
|---|---|---|
| `dcl` (`[dcl]`) | CBAZA (9 members, 9600), X1L `b35a6967` (19200) | all of §2 on DCL |
| `[machine.scp]` and `obd` | RUTH (ATAFF) | all of §2 on SCP |
| `obd` only | FTE1 (CDAN4-1ade4466), NGIC9, RZAU1 | nothing on a link yet; Codes keeps its Stored row |
| `self_test` (STI / STO) | GUFB, ANY1, VET1, T4J1, ANTI | flash codes in the Codes pane, as today |

DCL code that is switched on in the ROM with no `[dcl]` in the ledger: ANTI (GHAJ0, the CBAZA
design) and the other 24 strategies of `dcl-by-strategy.md`. Each needs its own traced profile
(a research task per strategy, outside this plan).

### 1.2 What the core has, and what is missing

| Have (all on `main`) | Where |
|---|---|
| CART model and DCL host, a `Clone` state machine serviced with the machine | `src/cart.rs`, `src/dcl.rs` (`DclHost::service`; `runtime.rs` services an attached host on every instruction) |
| Ten DCL session commands, decoded through `[dcl]`, `[dcl.commands]`, `[dcl.error_bits]`, `[dcl.pids]` | `src/session/dcl_link.rs`; `Capability::Dcl` and its ten `CONSUMERS` sites |
| SCP bus controller, a tester node, a request and its paired answers | `src/scp.rs` (`Request`, `Target`, `Exchange`, `Controller::request`); `scp_request`, `scp_frames` in `src/session/scp_link.rs` |
| Routine steps `tester`, `scan functional|physical`, `expect scan` through `RoutineHost::scp_send` / `scp_exchange` | `src/routine.rs` |
| Stored codes read from RAM, and code formats `decimal`, `bcd`, `obd2` | `ledger.rs` `StoredCodes`, `CodeFormat`; `stored_codes` |
| The same commands over JSON | `bench/src/lib.rs` catalogue |
| UI: a DCL tick on the identity card (shot 58); the Codes pane (STO codes, the Stored row, Run KOEO / KOER by routine) | `ui/src/gates.rs`, `ui/src/panels/periph.rs` |

| Missing | Why the panel needs it |
|---|---|
| A link-neutral layer: "read codes", "live data", "clear" mean a different wire exchange per link, and today each front end would have to know which | one typed API for the UI, bench and routines (SC1) |
| Requests that do not block: `dcl_pids`, `dcl_faults`, `dcl_koeo` and `scp_request` run the machine inside the call (KOEO up to `MAX_DCL_KOEO_BLOCKS` = 2000 blocks); the UI's run loop owns time (`Session::advance_with`) | a job the session advances and a front end polls (SC1) |
| OBD-II decode: the session returns answer bytes; nothing turns `41 0C 0B 67` into 730 rpm, or `43 15 18 04 43 13 09` into three codes | PID data and a code-list reader (SC3, SC4) |
| A ledger statement of what a tester may ask on the bus, each with its run | gating with reasons (SC0, SC3) |
| Unplugging the SCP tester (it stays until a load: `r3-obd-runs.md` "Still open") | Disconnect (SC2) |
| `dcl_attach` powers the module on again, because the CART is fitted only then (FACT, `dcl_link.rs` `dcl_attach`). A real module has its CART on the board from the factory, and plugging a tester in does not reset it | Connect as a real tool (SC2, question 3) |
| Self-test on the bus as a profile | R10, not this plan (§4) |
| Any panel | SC5-SC8 |

## 2. Scope: the panel as a scan tool on a real car

What a technician does with a tool on the diagnostic connector, in the order they do it:

1. **Connect.** Choose the link when the strategy has more than one, plug in, and see the link
   come up: on DCL the Echo Module ID answer and the rate Go CART selects; on SCP the first answer
   to a functional request and the node address it came from (read from the answer's sender byte,
   as a tool learns it; not from the ledger). Disconnect unplugs the tool.
2. **Live data.** The PIDs the module offers, chosen from a list, each with its name, value, unit
   and raw bytes, refreshed while the engine runs. Units follow View > Units (`ui/src/units.rs`).
3. **Codes.** Read stored codes; read pending codes where the strategy keeps them; clear, with a
   confirmation, then read again. Codes in the strategy's own format (two or three digits, or
   P / C / B / U).
4. **Freeze frame**, where the strategy keeps one.
5. **Self-tests** over the link, engine off and engine running, with the tool's view of progress
   and the result list. The entry is the session's KOEO / KOER (R10 for the bus; command 25 on
   DCL), the same one the Codes pane's Run KOEO / KOER use.
6. **Frame log.** The wire as a bus monitor shows it: time, direction, bytes, and the decoded
   meaning where the profile gives one. Copy as text.
7. **Raw request**, for the expert: a DCL command token with its parameter, or SCP data bytes to a
   functional or physical target. It is what `dcl_command` and `scp_request` already take.

Out of scope, each for a reason:
- **Writes to the module over a link:** DCL commands 43 / 45 (write and run RAM), 46 (A/D
  overrides) and ZA0's UART command 05; SCP modes 0x23, 0x27, 0x30, 0x34-0x37 and the download
  and execute path (`scp-flash-and-debug.md`). A real tool can send them, so the raw request does
  not block them, but the panel has no button for them and no test uses them (simulation rule 1).
  A reflash or patch workflow is its own plan.
- **The output test** (mode 0x31 routine 0x84 with 0xB1, run 9): after R10, as a follow-up, when
  the driver bytes it switches are traced (`r3-obd-runs.md` "Still open").
- **Modes not run on any strategy yet** (06, 08, 0x14, 0x22 over the bus, 0x2A / 0x2C packets):
  a mode appears in the panel when a ledger lists it with a run (§3.2).
- **New `[dcl]` profiles** for the strategies of §1.1 that have DCL in the ROM, and the bus of
  FTE1, NGIC9 and RZAU1: research per strategy; the panel lights up for each when its ledger does.
- **A bridge to a real adapter or car.** `dcl.rs` and `scp.rs` are host-side models that could
  drive one; not here.

## 3. Design

### 3.1 One layer in the core: `src/session/scan.rs`

A front end never chooses wire bytes for a named operation. It asks the session, and the session
picks the exchange from the link and the ledger. Shapes (names are proposals; all in `eec-emu`):

```rust
pub enum LinkKind { Dcl, Scp, SelfTest }             // the links a ledger can declare; SelfTest = STI / STO
pub struct LinkOffer { kind: LinkKind, ops: Vec<(ScanOp, Result<(), ScanRefusal>)> }
pub enum ScanOp { Live, StoredCodes, PendingCodes, ClearCodes, FreezeFrame, SelfTest(SelfTestKind), Raw }
pub enum ScanRequest {
    Connect(LinkKind), Disconnect,
    Live { pids: Vec<PidRef>, repeat: bool },         // repeat: keep streaming until stopped
    Codes(CodeClass),                                 // Stored, Pending, OnDemand
    Clear, FreezeFrame, Stop,
    Raw(RawRequest),                                  // DclCommand{..} | Scp(scp::Request)
}
pub enum ScanState { Idle, Busy { op: ScanOp, since_s: f64 }, Done(ScanResult), Failed(ScanError) }
pub enum ScanResult { Connected(LinkStatus), Live(Vec<LiveValue>), Codes(Vec<ScanCode>), Cleared, Frame(Vec<LiveValue>), Raw(RawReply) }
pub struct LiveValue { pid: PidRef, name: Arc<str>, raw: Vec<u8>, value: Option<f64>, unit: Option<Arc<str>>, label: Label, at_s: f64 }
pub struct ScanCode { code: String, class: CodeClass, raw: u16 }
pub enum ScanError { NoLink, NotConnected, Unpowered, Lacks(Capability), NotOffered(ScanOp, ScanRefusal), Busy, NoAnswer { after_s: f64 }, Negative { bytes: Vec<u8> }, Dcl(DclError), Scp(RequestError), Bounds(&'static str) }
```

- **A job, not a call.** `Session::scan_start(ScanRequest) -> Result<(), ScanError>` arms the
  job; the job advances inside the session's own stepping (where `runtime.rs` already services
  the DCL host and the SCP controller); `Session::scan_state()` is a query. One job at a time
  (`ScanError::Busy`). Each job has a time limit in emulated seconds from the profile or a stated
  default, after which it is `NoAnswer`. A key-off, a reset or a load ends the job and says why.
- **The blocking commands become start + advance + read** over the same job, in one helper, so
  `dcl_pids`, `dcl_faults`, `dcl_koeo` and `scp_request` keep their JSON byte for byte
  (`tests/dcl_session.rs`, `tests/ruth_obd.rs` unchanged) and there is one implementation.
- **DCL back end:** the plans the blocking client builds today (`Dcl::read_pid_values`,
  `read_faults`, `trigger_self_test_until`) become steps of the job over `DclHost`'s block
  records. The session's existing rules stay where they are: the hold rule for frames with no
  frame number, the KOER list taken only at the code-output step, the link's fall back to UART
  mode after command 25 (`dcl.md` §3.1). The panel shows that state; it does not hide it.
- **SCP back end:** `Controller::request` and `exchange()` are already non-blocking. A code list
  is read until the module stops sending frames for that request (a list is one frame per pass,
  three codes a frame: `r3-obd-runs.md` runs 3 and 6), bounded by a stated cap on frames per
  request and by the controller's `LOG_LIMIT`.
- **`RoutineHost`** gains `scan_start` / `scan_state` with default refusals, as `scp_send` has,
  so the UI's routines get them from the same session.
- **Errors:** `ScanError` implements `Display` once; the bench's `message` and the panel's banner
  print the same text. `ScanRefusal` is the "why not" of an operation (§3.3).

### 3.2 Data: what the ledger and the definitions give

Nothing below names a strategy in code. Existing sections are read as they are; one section is
new.

| Need | DCL | SCP |
|---|---|---|
| The link exists | `Capability::Dcl`, `[dcl]` | `[machine.scp]` plus the new `[scan]` |
| Live data list | `[dcl.pids]` (name, unit, scale, offset, signed, bits, labels), up to `pid_count`, `row_limit` per frame row | supported set from the module's own answers to mode 01 PID 00 / 20 / ..; names, units and scales from a definitions file (below); Ford's own PIDs from `[scan.pids]` |
| Stored / pending codes | command 26; `[dcl] faults` lists the rates with a run | `[scan] modes` holding 3 / 7 |
| Clear | `[dcl.commands]` entry whose traced meaning is the clear (CBAZA `c02`: "clear the stored-code bitmap"); the profile must mark it (a new optional `[dcl] clear = "c02"`, labelled, or the op is refused as not traced) | `[scan] modes` holding 4 |
| Freeze frame | none (refused: "This link has no freeze frame") | `[scan] modes` holding 2 |
| Self-test | `[dcl] koeo`, `koer` (rates with a run), through the session's KOEO / KOER | R10's `[self_test.link]` |
| Code format | `dcl::Dtc::number` (hex digits as decimal), as `dcl_faults` prints today | `[self_test] code_format` (`CodeFormat::Obd2`) |

**`[scan]` (new, Form B, capability `scan`).** What a tester may ask the module on the machine's
bus, each with the run behind it, in the way `[dcl] faults` lists rates with a run:

```toml
[scan]
bus      = "scp"                                   # a bus of [machine]; the section is refused without it
protocol = { v = "j1979-pwm", label = "...", src = "..." }   # the request and answer framing the generic reader uses
modes    = { v = [1, 2, 3, 4, 7], label = "FACT", src = "r3-obd-runs.md runs 2-5" }
physical = { v = [19], label = "FACT", src = "r3-obd-runs.md run 6" }   # modes asked of the node itself
[scan.pids]                                        # the manufacturer's own PIDs, as [dcl.pids] rows
# p1127 = { v = "barometric pressure, learned", mode = 34, unit = "inHg", scale = ..., label = ..., src = "r3-obd-selftest.md section 4: 1:8164; RAM 0x089B" }
```

- No node address in the section: the tool reads it from the first answer. The functional
  request and answer addresses and the tester's address are the protocol's (already constants in
  `scp.rs`), with an optional override key if a strategy is found to differ.
- `ledger-format.md` gets a section for it (built as §4.22, §4.20 being taken) and a §6.1 row; `CONSUMERS` gets `Capability::Scan` with
  its sites, held by `consumers_match_the_gate_sites`.
- **The J1979 PID table is a definitions file,** `emulator/definitions/obd/j1979-pids.toml`: PID,
  name, bytes, scale, offset, unit, bit names, each row with its `src`. It is a standard's data,
  not a strategy's, and it is read at run time through the bounded TOML reader, as the cycle and
  engine files are. Each row cites SAE J1979 APR2002 by page (`research/10-sources/
  sae-j1979-apr2002.pdf`), and each PID a strategy answers is confirmed against that
  strategy's ROM in its ledger research (RUTH: `r3-obd-selftest.md` §4 gives the RAM behind each
  PID; `ruth_obd.rs` checks 0C against RUTH's own word and the plant, and runs 2 and 5 read 05
  and 10). A PID with no row shows its raw
  bytes and no value, never a guessed scale.
- **RAW requests need no `[scan]`:** an SCP frame needs only `[machine.scp]`, as `scp_request`
  does today, so an unknown or modified EEC-V image whose user-supplied ledger gives the bus can
  still be probed (architecture rule 5).

### 3.3 The panel: a tab of the Instruments window (`ui/src/scan_tool.rs`)

**Scan tool** is a tab of the Instruments window (owner, 2026-11-28, question 2), after Engine bay
(and after Dyno once `dyno.md` D3 lands): the window has its own 10 Hz timer, room for the live
list and the frame log, and suits a second monitor beside the main window.

**Links** (owner, 2026-11-28, question 1): the selector offers every link the strategy has: DCL,
SCP (OBD-II), and the **self-test connector** (STI / STO) for a strategy with a `self_test`
profile. On the self-test connector the panel shows the flash codes as a tool on that connector
reads them (the STO blocks the session decodes, fast and slow, through the same row component the
Codes pane uses) and grounds STI for KOEO / KOER; live data, freeze frame and the raw request are
disabled there with their reasons (a flash-code connector carries none). The Codes pane keeps its
rows.

**Flash codes** (owner, 2026-11-28) are also a tab of their own in the Instruments window, for a
strategy with a `self_test` profile: the codes as the CHECK ENGINE lamp flashes them (the lamp
drawn pulsing in step with STO, the digit being counted, then the code list), each with its
description (§3.5), and the KOEO / KOER buttons that ground STI. It drives the same session
decoder as the scan tool's self-test connector; it is a view, not a second decoder.

```
[ Link: DCL v ] [ Connect ]   9600 baud · CART mode · block 412            (status line)
( Live data | Codes | Self-test | Frames )                                  (segments)
```

- **It adapts by data.** The link selector lists `Session::scan_links()`; with one link there is
  no selector. Each segment and button asks one pure function in `gates.rs`:
  `scan_gate(op, offer, connected, powered) -> Result<(), &'static str>`, tested without a window
  as `gate` and `lacks` are. Every control stays visible and disabled with its reason, never
  hidden (`ledger-format.md` §6.6).
- **Reasons** (copy-linted; each a new `gates.rs` constant or `tooltip` arm): `No diagnostic link
  for this strategy` (no `dcl`, no `scan`); the existing `No DCL profile for this strategy`;
  `Not connected`; `The ECU is unpowered`; `This link has no freeze frame`; `No run of this request
  on this strategy` (the op is in the protocol but not in the ledger's list); `No self-test over
  this link for this strategy`; `Unknown strategy` as `lacks` gives it today.
- **`Control` gains** `ScanLink`, `ScanLive`, `ScanCodes`, `ScanClear`, `ScanFreeze`,
  `ScanSelfTest`, each mapped to `Capability::Dcl` or `Capability::Scan` by the selected link.
  `Control::ALL` and the gate tests grow with them.
- **`Machine`** (`ui/src/machine/`) gets thin calls: `scan_links()`, `scan_start()`,
  `scan_state()`, `scan_frames()`. They record in the command log like every state-changing
  command. The panel keeps only view state (the segment, the chosen PIDs, the last result).
- **Live data** is a table: name, value, unit, raw, with the row's label shown as the Pinout tab
  shows confidence. A bitmap PID lists its named bits. The selection is remembered per strategy
  key in the UI settings (bounded: at most the profile's `pid_count`, or 64).
- **Codes** shows Stored, Pending and On demand as rows through the row component the Codes pane
  uses (`periph.rs` code rows are moved to a shared function, not copied). Clear asks first.
- **Frames** lists the last frames from `dcl_frames` / `scp_frames` (their existing caps:
  `MAX_DCL_FRAMES` blocks, the controller's `LOG_LIMIT` and `HEARD_LIMIT`), newest last, in the monospace face.
- **Glossary:** entries `scan.*` for every term on the panel (DCL, CART, SCP, OBD-II, PID, Echo
  Module ID, Go CART, block, functional, physical, pending, stored, freeze frame, tester
  present), each with the corpus file it rests on in its comment, as `glossary.rs` requires.
- **The Codes pane is unchanged** apart from sharing the row function. Its Stored row (RAM, the
  datalogger's view) and the panel's Stored (the wire, the tool's view) can be compared: that is
  a test (SC4), not a UI feature.

### 3.4 Bench and routines

- **`eec-bench`:** catalogue entries `scan_links`, `scan_connect`, `scan_disconnect`,
  `scan_live`, `scan_codes`, `scan_clear`, `scan_freeze`, `scan_state`, mapped to `ScanRequest`
  in `bench/src/lib.rs` beside `scp_request`. The `dcl_*` and `scp_*` commands stay (their gate
  sites and tests are unchanged).
- **Routines:** `scan connect [dcl|scp]`, `scan disconnect`, `scan read codes|pending|freeze`,
  `scan clear`, `scan live NAME ...`, and `expect scan codes CODE ...|none`, `expect scan value
  NAME LO..HI`. The second word tells them from today's `scan functional|physical`, which stay.
  A built-in `scan-codes.routine` (connect, read, expect none) is strategy-neutral.

### 3.5 Code descriptions (owner, 2026-11-28: every code gets one)

Every code the UI shows (a flash code, a DCL code, an OBD-II code, a stored code in the Codes
pane) shows its human description beside it: `P0340  Camshaft position sensor circuit`, `21  ECT
out of self-test range`. A description is data with a source, never code:

- **Code families as definitions files**, `emulator/definitions/codes/<family>.toml`, one entry a
  code: the code, its description, `label` and `src` (a service manual page, SAE J2012, a cited
  chart). Families: Ford EEC-IV two-digit and three-digit flash codes (their meanings vary by
  vehicle line, so a family file names its line, or a strategy overrides), SAE generic OBD-II
  codes (P0, P2, C0, B0, U0), Ford's manufacturer codes (P1, C1, B1, U1).
- **The ledger names its families**, `[codes] families = ["..."]` (built so, not under
  `[self_test]`: a DCL-only ledger has no `[self_test]`), and may give a per-code entry
  (`[codes.text] "P1518" = { v = "...", label, src }`, or `{ label = "UNKNOWN", src }` where no
  family's words apply) where its own line differs. The lookup is the strategy's entry, then its
  families in order (ledger-format §4.23).
- **Coverage is a test:** every code each strategy can set (the codes its ledger traces to the
  ROM tests that set them, as VET1's 172, 129 and 536) has a description, so a code the module can send never shows
  bare. Gaps are research to close (sources sought, cited), not a placeholder string: the copy
  rules forbid text about what is missing (`ui-polish.md` §8 item 5).
- **Sources:** SAE J2012 (the DTC definitions standard) is not in the corpus; the owner may have
  it, as with J1979. Ford's EEC-IV and OBD-II code lists from the service manuals (WM97 for
  RUTH, the 1989-93 Mustang manuals for A9L); secondary charts (Ranger Station, already cited in
  `research/06-diagnostics/tables.md` §8-9) as INFERENCE until checked against a primary list.
  Where a ROM decides a code's meaning (the code set where a monitor fails), the trace confirms
  the description (RUTH's monitors in the R2 and R3 notes).

## 4. Order: R10, the roadmap and this plan

- **R10 first for the self-test.** R10 designs `[self_test.link]` and makes the session's KOEO
  and KOER run on RUTH's bus and the Codes pane's Run KOEO / KOER enable for RUTH. This plan does
  not define that key or a second entry. SC6 only (a) adds the panel's Self-test segment on the
  entry R10 leaves, and (b) makes the DCL strategies' command 25 a second provider of the same
  entry, so Run KOEO / KOER enable for CBAZA and X1L too.
- **One overlap to settle with R10's design** (question 4): R10's proposal puts `bus` and `node`
  in `[self_test.link]`; `[scan]` also names the bus. Default: `[scan]` owns the bus,
  `[self_test.link]` holds only the test's requests and refers to it, and the node is read from
  the wire. If R10 lands before SC3, SC3 makes that move with RUTH's ledger in the same commit.
- **SC0-SC5 and SC7 do not wait for R10.** They can be built before or after it.
- **Roadmap:** item 6, after the emissions routines unless the owner moves it (question 6). No
  dependency on the faults build or the library view. `ROADMAP.md` item 6 and `dcl.md` §6 get a
  pointer to this file when the owner accepts the plan (not edited by this document's author).

## 5. Steps

Each step is built on a branch, committed and checked with the owner before the next. Every step
ends with the full suite, `cargo clippy --all-targets` clean, and (for UI steps) `copy_lint` and
the glossary tests (`every_drawn_item_has_a_definition` and its siblings) passing.

| Step | What | Done when |
|---|---|---|
| SC0 | **Research note** `research/06-diagnostics/scan-tool-links.md` (and, for §3.5, `research/06-diagnostics/code-descriptions.md`: every code each strategy's code table holds, with a sourced description or the source still sought): the protocol table of §1 with every row's evidence; RUTH's functional and physical modes with the run behind each; which DCL command clears codes on CBAZA and X1L, traced from the handler (CBAZA `c02`; X1L's to read); the lifetime of a DCL PID stream (what the strategy does when the host stops sending command 21); what the strategy does when a tool unplugs mid-list on each link; the SCP question of §1 (any EEC-IV with a bus controller: scan the 113 public EEC-IV images for the EBC probe pattern with the existing scan tools). The tester figures and the PID rows SC3 needs cited from SAE J1979 APR2002 (`research/10-sources/sae-j1979-apr2002.pdf`) by page. | The note, with FACT / INFERENCE / UNKNOWN on every row and `bank:addr` or run numbers; the open items listed; no code changed |
| SC1 | **The scan layer** (§3.1): `src/session/scan.rs` with the types, the job, `scan_links`, Connect / Disconnect / Raw on both links; the blocking `dcl_*` and `scp_request` commands re-seated on the job. | New `tests/scan_session.rs`: a job advanced in slices of any size gives the same result as one blocking call (DCL handshake and command; SCP request), on CBAZA, X1L and RUTH. `tests/dcl_session.rs`, `dcl_link.rs`, `ruth_obd.rs` pass unchanged. A unit test per `ScanError` variant; bounds tests (one job, the time limit, the list caps). No `String` error in the new API |
| SC2 | **Connect as a real tool.** (a) The CART is on the machine from the load when the ledger declares `dcl` (a `[machine]`-level fact; `dcl_attach` then only plugs the host in and no longer powers the module on again), subject to question 3. (b) `scan_disconnect` removes the SCP tester node and detaches the DCL host; a tester left silent is seen to time out as the strategy decides (RUTH: `tester_timeout`, 6 s, run 10). (c) `scp_frames` times across a key-off (the "Still open" item). | A test connects and disconnects on each link with the engine idling where the strategy has a plant (RUTH), and the module's run is undisturbed (no reset, restarts count unchanged). Every golden that moves for (a) is named with its reason; the EEC-IV strategies with no `dcl` are byte-identical |
| SC3 | **Live data.** `[scan]`, `[scan.pids]`, `Capability::Scan` and its `CONSUMERS`; `ledger-format.md` §4.20 and §6.1; RUTH's ledger gains `[scan]` from runs 2-6. `definitions/obd/j1979-pids.toml` with its loader and bounds. `ScanRequest::Live`, single and repeating, on both links; supported PIDs discovered from the module on SCP. | `tests/scan_live.rs`: on RUTH at a warm idle every PID the module's map offers that has a definition row decodes, and rpm, coolant and air flow agree with the dashboard readings and the plant within stated bands, read after the loop closes; an unmapped PID gets no answer and shows none. On CBAZA and X1L each `[dcl.pids]` value equals `dcl_pids`' today. `tests/defs_files.rs` names the new file. Ledger tests: `[scan]` without `[machine.scp]` refused, each key's errors, the gate test for `scan` |
| SC4 | **Codes and freeze frame.** `ScanRequest::Codes`, `Clear`, `FreezeFrame`; the optional `[dcl] clear`; multi-frame lists; `ScanCode` in the strategy's format. Code descriptions (§3.5): the `definitions/codes/` families, the `[self_test] code_descriptions` key and `[codes]` overrides, the lookup in the core, shown beside every code in the scan tool, the Flash codes tab and the Codes pane. | `tests/scan_codes.rs`, as a technician would: a real fault (RUTH: the cam sensor's connector pulled, as `ruth_obd.rs`), pending in the first key cycle, stored after the second, the wire's list equal to `stored_codes` (RAM) read twice across a steady count; freeze frame served; clear, then the fault returns as pending. Every code each ledger traces has a description (`tests/code_descriptions.rs`). On CBAZA: KOEO's codes read by command 26 equal the list in RAM; clear refused with its reason until `[dcl] clear` is traced, then seen to empty the list. No test writes RAM or calibration |
| SC5 | **The panel, part 1** (§3.3): the tab, the link line with Connect / Disconnect, Live data, Frames, the raw request; `scan_gate`, the new `Control`s and reasons; `Machine`'s calls; glossary `scan.*`. | `ui/src/gates.rs` tests: every op x {no link, not connected, unpowered, not offered, ok} gives its reason, for a DCL-only, an SCP and an STO-only profile (the self-test connector offered, its live data refused with its reason) and an unknown strategy. `ui/src/machine/tests.rs`: connect and one live read on CBAZA and RUTH through `Machine`, equal to the session's. `copy_lint` and the glossary test pass with no new allow-list entry. Shots (below) read |
| SC6 | **Codes and Self-test segments.** Codes with Clear's confirmation and the shared row function; Self-test on the session's KOEO / KOER (after R10): progress from the status the profile names, the on-demand list at the end; DCL command 25 as a provider of that entry (`[dcl] koeo`, `koer`), with the link's fall back to UART mode shown and Connect offered again. | Run KOEO from the panel and from the Codes pane give the same codes on RUTH (as `ruth_obd.rs`'s engine-off test) and on CBAZA (as `dcl_session.rs`); KOER on RUTH with the engine running; a refusal (engine running for KOEO, RUTH's `7F 31 81 .. 22`) shows the module's own answer. The built-in `koeo` and `koer` routines pass on RUTH and are re-pinned in `tests/ruth.rs` with the reason |
| SC7 | **Bench and routines** (§3.4): the catalogue entries, the routine steps, `scan-codes.routine`, `bench/README.md`. | Bench tests: each new command's JSON pinned; refusals use the §6.4 template. `routine.rs`: the steps parse, bad forms fail with their usage line, a host with no link fails them. The routine passes on RUTH and CBAZA and is copy-linted as a built-in |
| SC8 | **Shots and docs.** Linux harness (`ui/shoot-linux.sh`) in both themes, read by eye; numbered macOS shots from 152 added to `ui/src/shots.rs` and marked owed to a Mac run if none is at hand. `README` section "Scan tool"; `dcl.md` §6, `ROADMAP.md`, `ledger-format.md` §6.6 updated. | Shots listed below exist in Modern and Retro and were read; the docs point here; a two-lens review and one fix round, as the step runner does |

Shots (each in both themes): the self-test connector on an STO-only strategy (A9L) with its flash codes after KOEO;
DCL not connected; DCL connected with a live list (CBAZA or X1L, engine stopped: they have no
plant, and the shot says so); SCP live data on RUTH at idle; Codes with a pending and a stored
code on RUTH; the Clear confirmation; Self-test running and its result (after SC6); the frame
log on each link; the unpowered state.

## 6. Open questions for the owner (the default stands unless answered)

1. **STI / STO in the panel?** Answered (owner, 2026-11-28): yes, as a third link kind, the
   self-test connector (§3.3).
2. **Tab or window?** Answered (owner, 2026-11-28): a tab of the Instruments window (§3.3).
3. **The CART fitted from the load** for a strategy that declares `dcl` (SC2a). Default: yes; it
   is what the real board has, and Connect stops power-cycling the module. Cost: CBAZA's and
   X1L's runs with no tool attached change (the CCR writes land on a chip), and `dcl.md` §1's
   "a session that never attaches the link runs exactly as before" is given up for those two.
   Alternative: keep `dcl_attach`'s power-on and say so on the Connect button.
4. **`bus` and `node` between `[scan]` and R10's `[self_test.link]`** (§4). Default: `[scan]`
   owns the bus; the node comes from the wire; `[self_test.link]` keeps only the test's requests.
5. **Code descriptions.** Answered (owner, 2026-11-28): every flash code and every error code
   shown gets its human description, in the scan tool and in the Codes pane alike (§3.5).
6. **Order.** Answered (owner, 2026-11-28): now, SC0 to SC8 in order, committed as they go;
   R10 built where SC6 needs it. (Was: after the emissions routines (roadmap item 5), SC0-SC5 and SC7 before or
   after R10, SC6 after R10.)
7. **Live refresh.** Default: the rate the link gives (one DCL block of 16 frames per row set;
   one SCP request per PID in turn), shown as it arrives, with no host-side interpolation.

## 7. Risks and unknowns

- **The J1979 PID table** is cited from SAE J1979 APR2002 (`research/10-sources/sae-j1979-apr2002.pdf`,
  added 2026-11-28; a scan with no text layer, so each row is read from its page image and cited by
  page). A row is FACT for the standard once cited, and a strategy's use of a PID is FACT only
  where confirmed against its ROM in that strategy's research. J1979 APR2002 is the 2002 edition;
  RUTH (1997) was built to an earlier one (the 2002 text supersedes SEP1997, p. 3), so a PID or format the 2002 text adds
  is checked against RUTH's answers, not assumed. RUTH's map offers 18 PIDs (run 2: `BF 9F B1 10`); `ruth_obd.rs` checks one
  (0C) against the plant today, and the runs read 05 and 10.
- **One SCP strategy.** `[scan]` and the SCP reader are shaped by RUTH alone. The physical type
  byte 0xC4 and the 6 s session limit are RUTH's (three codes a frame is J1979's own format for
  modes 03 and 07, `scan-tool-links.md` §8); the reader takes them from the answers and the
  ledger, but a second family (CDAN4, PYAF2; CDAN4 writes four functional addresses where RUTH
  writes two) may show a field the shape lacks.
- **The wire form on SCP is INFERENCE** (sender third, checksum; register 0x44 bit 5 against 6
  is a PLACEHOLDER: `r3-obd-runs.md` §3). The frame log shows the model's wire and its glossary
  entry says so. A bus capture would settle it.
- **RUTH's codes on a clean bench.** Runs 3, 7 and 8 return P1518, P0443, P1309, P0231, P1650
  from plant inputs not modelled yet (R9). Until R9, SC4's and SC6's tests ask for a named fault's
  code among the list, not for an empty list, and the shots show those codes with a caption.
- **DCL stream lifetime and timing.** Frames with no frame number at 19200 and 9600 during KOEO
  (`dcl.md` §3.1-3.2) are handled by the hold rule, a host choice labelled INFERENCE. A repeating
  PID stream across a self-test start is not run yet (SC0, SC1).
- **Re-seating the blocking commands** (SC1) risks moving DCL results that are pinned frame for
  frame. The tests stay unchanged as the guard; if one cannot hold, the step stops and reports.
- **CBAZA and X1L have no plant.** Their live data is the engine-stopped set, and KOER over DCL in
  the panel needs PIP from the Inputs pane, as `dcl_session.rs` gives it. An engine profile for a
  DCL strategy (ANTI has the plant and DCL in its ROM, with no `[dcl]` yet) would show the panel
  at its best; that is the research task of §1.1.
- **Hardware fit is UNKNOWN** for every DCL strategy (the CART chip, transceiver and pins:
  `dcl-by-strategy.md` §1). The panel says what the ROM does on the model, and the identity
  card's DCL row keeps that wording.
- **UI cost.** A live list redrawn at the link's rate must not slow Max (`pinout-view.md` phase
  3 notes about 10 ms a redraw). The panel reads the job's last result on the run loop's own
  tick and draws only when it changes.

## Status

- 2026-11-28: written. Owner answers to §6 questions 1, 2, 5 and 6 recorded; started the same
  day at the owner's request ("SC0 to SC8, commit as you go").
- **SC0 done** (`research/06-diagnostics/scan-tool-links.md`). What it changes downstream:
  - SC2: a DCL PID stream ends one block after the host's last command-21 block; a silent host
    left the link in CART mode for 62 s, so a tool that reconnects needs no handshake (the
    connect reads the rate instead, as SC1 built). RUTH finishes a code list with no tool
    acknowledging.
  - SC3: the "unmapped PID" check uses 0B or 20; RUTH answers 12, 15 and 19 though its map does
    not offer them. PID 03 is stale on RUTH (INFERENCE, single writer 9:718D): never compared
    with the phase. The reader stops at J1979's 100 ms response window, since mode 03 with no
    codes is not answered at all.
  - SC4: DCL command 02 clears the code bitmap on CBAZA (ZA0 `5b10`) and X1L (`4330`), FACT from
    the handlers; a run cannot yet show a list emptied (the model's KAM fails its check at every
    power-up and neither ledger has a key-cycle profile), so `[dcl] clear` carries the handler
    with no run of its effect until then. RUTH's mode 07 leaves out codes once stored, and its
    `7F` answers end in a status byte where 00 means done.
  - No EEC-IV image carries the SCP bus controller (115 images scanned); all 76 EEC-V images do.
- **SC1 done.** The DCL client is a resumable task (`src/dcl/task.rs`): every exchange (UART,
  handshake, blocks, command, rate change, PIDs, codes, self-test) runs as stages that the
  blocking `Dcl` methods run to the end and the session's run (`Runtime::advance_with`) polls
  after every slot, so the `dcl_*` commands and a scan job are one implementation (the session's
  old `Stepper` is gone). `src/session/scan.rs`: `scan_links`, `scan_link`, `scan_start`,
  `scan_state`, Connect / Disconnect / Raw / Stop on DCL, SCP and the self-test connector, typed
  `ScanError` and `AttachError` (`dcl_attach` prints them). A restore drops the job.
  `tests/scan_session.rs`: the DCL connect and a command on X1L and ZA0 and an OBD-II request
  on RUTH give the blocking answer in slices of 997 instructions to 0.25 s (the command in single instructions too); every refusal typed;
  `dcl_session.rs`, `dcl_link.rs`, `ruth_obd.rs` unchanged and passing.
- **SC2 done** (question 3's default). (a) A DCL strategy's board carries the CART from the load
  (`Image::dcl_fit`; a reset keeps it), and its self-test line is at the level an open connector
  leaves it (the profile's `sti`); `dcl_attach` and a DCL connect only plug the host in (the
  module runs on; the host hears the wire from then), `dcl_detach` and a disconnect unplug it
  and leave the CART. Goldens moved, each for this reason (`tests/dcl_session.rs`):
  `attach_handshake_and_detach` (attach no longer powers on; detach leaves the CART),
  `cbaza_sti_default_starts_koeo` (no `opened` field; the line open from the load), and the
  paused message's ways back (a power-on is a reset; detach and attach no longer power-cycle) in
  `a_failure_after_running_is_logged_with_its_outcome`, `pause_after_koeo_needs_a_power_on`,
  `pause_with_the_engine_running`. (b) An SCP disconnect takes the tester node off the bus; a
  key-off or a power-on ends a job (`EndReason::Unpowered`, `Restart`). (c) The bus chip's count
  keeps the machine's time while the module is off (`Controller::idle`), so a frame's time
  holds across a key-off (before: it moved by the unpowered time). `tests/scan_connect.rs`: an
  SCP tool on RUTH idling and a DCL tool on X1L and ZA0 plug in and out with no reset or power-on
  and the engine still idling; RUTH closes a silent tester's session 5.9-6.6 s after the last
  0x3F (run 10: 6.18 s); a strategy with no DCL has no CART; the key-off and frame-time cases.
- **SC3 done.** `[scan]` (ledger-format §4.22) and capability `scan`; RUTH's section from the
  SC0 runs (modes 01, 02, 03, 04, 07; physical 03, 13, 31-33, 3F, B1). `definitions/obd/
  j1979-pids.toml` (PIDs 00-20 with their J1979 pages) read by `src/obd.rs` (bounded; a PID with
  no row shows raw). `src/scan_scp.rs`: the J1979 reader on the SCP bus (the maps, then each
  PID; P2 = 100 ms), polled after every slot of the session's run as the DCL task is.
  `ScanRequest::Live` once or repeating on SCP and DCL (`[dcl.pids]`; the DCL task restarts
  itself when repeating), `Session::scan_live` the latest values. `[scan.pids]` (Ford's own
  PIDs) is left for when one is traced: none is yet. `tests/scan_live.rs`: RUTH at a warm idle
  answers every PID its map offers, each decodes, and speed, coolant and air flow agree with the
  dashboard and the plant; 0B gets no answer; a repeating list re-reads until stopped; on X1L
  and ZA0 the DCL live values equal `dcl_pids`'; the PID file against SCP-1's hand decodes and
  its refusals. `tests/ledger_scan.rs`: RUTH's section, and a refusal per rule.
- **SC4 done.** `ScanRequest::Codes` (stored, pending), `Clear`, `FreezeFrame` on SCP (modes 03,
  07, 04, 02 frame 00, each offered only where `[scan] modes` traces it) and DCL (command 26; the
  new `[dcl] clear`, CBAZA's and X1L's command 02 from the handlers; no pending list, no freeze
  frame). `ScanCode` carries the code as the strategy writes it and its description. Code
  descriptions (§3.5): `research/06-diagnostics/code-descriptions.md` (every code each strategy
  can set, the EEC-V tables in full from ROM) and four family files in `definitions/codes/`;
  `src/codes.rs`; `[codes]` (ledger-format §4.23) on every ledger with codes, with the per-strategy
  entries the note proposes; `Session::code_text`; descriptions in `stored_codes`, `codes` and the
  Codes pane (each code on its own line with its words). Found and fixed on the way: A9L's code
  table is BCD bytes, not decimal (the module flashes 0x51 as 51; the session showed 81), and
  only its first 37 entries are codes (A9L 0x70C4-0x70FA); `code_format = "bcd"` now takes bytes
  or words. `tests/scan_codes.rs`: RUTH's cam sensor fault pending, then stored after a key
  cycle, the wire's list equal to RAM across a steady count, every code described, the freeze
  frame naming the code that stored it, the clear, the fault back as pending; CBAZA's command 26
  list equal to `dcl_faults`', its clear acknowledged. `tests/code_descriptions.rs`: every code in
  each ledger's table described or a named gap (EDIS coil codes 228-237, a dozen three-digit
  codes, ANTI's European codes, FTE1's U1256; the note gives the source that would close each).
  Open: a run that shows a DCL list emptied by the clear needs a key-cycle profile for CBAZA and
  X1L (their KAM is not traced).
- **SC5 done** (with SC6's Codes segment, the core being ready from SC4). The Instruments window's
  **Scan tool** tab (`ui/src/scan_tool.rs`, `Instruments::render_scan`): the link line (the links
  the strategy has, Connect or Disconnect, the status), and the segments Live data (Read once,
  Stream until Stop; PID, name, value with unit), Codes (Stored, Pending, Clear, Freeze frame; each
  code with its description), Frames (the last 24 on the link: SCP frames with who sent them and
  when, DCL frame records) and Raw (SCP: the target then the data, functional or physical; DCL:
  command, nibble, parameter). Disabled with no scan link ("No scan link for this strategy").
  `gates::scan_gate` (each op against no link, not connected, unpowered, not offered, busy) with
  `scan_gate_gives_each_reason`; `Machine::scan_*`; glossary `scan.*` and `ins.Scan tool`
  (`drawn_keys` lists them). `machine::tests::the_scan_tool_reads_through_the_machine`: connect
  and a live read on CBAZA (DCL) and RUTH (SCP) through `Machine`, equal to the session's. Linux
  shots read (modern theme): RUTH live data at key-on (18 PIDs decoded), its codes (none stored),
  the frame log; CBAZA live data over DCL (its ledger's PID names) and its CART frames. Retro and
  the numbered macOS shots wait for SC8.
- **SC6 done, with R10's bus self-test** (ledger and scan layer). `[self_test.link]` (ledger-format
  §4.14; RUTH's `31 81`, `31 82`, `33` from r3-obd-runs.md runs 7 and 8). `ScanRequest::SelfTest`
  on SCP (the J1979 reader learns the node from PID 00's answer, starts the test, polls the
  results once a second up to two minutes; a refusal is `ScanError::Refused` with the module's own
  answer) and DCL (command 25, the same request `dcl_koeo` sends: `dcl_self_test_request` serves
  both). The panel's Self-test segment (Run KOEO, Run KOER; on the self-test connector the
  session's KOEO and KOER routines, as the Codes pane runs them, and the STO blocks), Clear asking
  first, and the Instruments window's **Flash codes** tab (owner, 2026-11-28): the CHECK ENGINE
  lamp lit with STO, the pulses of the digit being flashed (`Machine::sto_counting`, the STO
  timings of `eec_emu::sto`), Run KOEO and Run KOER, and the fast and slow blocks with each code's
  description. `tests/scan_selftest.rs`: RUTH's engine-off test from the tool, refused first when
  too early with `7F 31 81 00 00 22`, then as many codes as RUTH counts (0x086D), each described;
  its engine-running test idling warm, KOEO refused while running; CBAZA's from the tool equal to
  `dcl_koeo`'s. Shots read: A9L's Flash codes tab before and after KOEO (11 Pass, fast and slow).
  Moved to SC7: the built-in `koeo` and `koer` routines on a bus strategy (RUTH), which need a
  routine step for the bus self-test.
- **SC7 done.** eec-bench: `scan_links`, `scan_state`, `scan_connect`, `scan_disconnect`,
  `scan_live`, `scan_codes`, `scan_clear`, `scan_freeze`, `scan_self_test`, `scan_stop` (session
  `Command::Scan`, which starts the job and runs the machine in 50 ms slices until it ends;
  `bench/README.md` documents them). Routine steps (`src/routine.rs` header): `scan connect
  [dcl|scp|self-test]` (with no link, the first that offers codes), `scan disconnect`, `scan read
  codes|pending|freeze`, `scan clear`, `scan live [PID ...]`, `scan self-test koeo|koer`, `expect
  scan codes CODE ...|none`, `expect scan value PID LO..HI`; the routine waits for each job and
  logs its result with the codes' descriptions. A bus strategy's self-test runs in a routine as
  `scan self-test koeo|koer` (RUTH); the STI and STO routines `koeo` and `koer` are unchanged, so
  they stay refused on RUTH (no STI or STO pin), with the bus form beside them. Built-in
  `scan-codes.routine` (connect, read, disconnect: the codes logged with their descriptions; no
  expectation, since CBAZA's KAM code is a real one). `bench/tests/bench_scan.rs` (each command's
  JSON on RUTH and CBAZA, the refusals; after CBAZA's self-test the link restarts and the tool
  connects again before the clear, as its `koeo_release` says), `tests/scan_routines.rs` (the
  steps parse and refuse bad forms; scan-codes on RUTH and CBAZA; live data, codes and the
  self-test in a RUTH routine; A9L refuses an SCP connect), and the bench's every-command round
  trip with the new samples.
- **SC8 done** (shots, docs, a two-lens review and its fix round). Fixed from the review:
  - *One exchange at a time, ended by a restart.* A DCL exchange starts only through
    `DclLink::begin` (which sets or clears its repeat and result) and ends through `stop_task`;
    a power-on or a snapshot restore ends the link's exchange and the bus reader, so a job reads
    `Ended(Restart)` instead of staying busy or running on. The blocking `dcl_*` commands refuse
    while a scan job holds the link. The bus reader ends a list with nothing to read.
  - *The self-test.* `[self_test.link]` gains `started` (the start answer's last byte when the
    test runs; RUTH 0, FACT) and `deadline_s` (RUTH 120 s, INFERENCE from run 8's 80 s); each
    request is a mode below 0x40 and in `[scan] physical`. DCL's one command is refused, typed,
    when the strategy's flags would start no test (`NoSelfTestNow`) or the other one
    (`WrongTest`). A refused mode 04 reads as the module's refusal.
  - *Bench and routines.* `scan_raw` (a DCL command or an SCP frame) and class `on_demand`
    round-trip; on-demand codes from `scan_codes` are refused (they are the self-test's). A
    command's run stops when its job ends, a stream included; a routine's scan timeout stops the
    job.
  - *Descriptions.* `[codes] families` labelled INFERENCE caps each family description at
    INFERENCE: ANTI (a European car), T4J1 (no Thunderbird text) and X1L (the 1989 Mustang's
    book on a 1991 truck). The STO separator has no description.
  - *Flash codes.* A line still being sent counts its last code only once a code gap of quiet
    follows it (`sto::decode_at`): before, A9L's slow block showed the first pulse of its memory
    11 as code 10 while it was being flashed. The digit counter is `sto::digit_count`.
  - *The panel.* A new image clears what the tool read of the last one; Disconnect shows while
    the tool is plugged in, connected or not; pending codes are gated by the session's link offer
    (`LinkOffer::pending`); the Clear button hides while its confirmation shows; errors are the
    window's own short words (`scan_tool::error_text`); a raw functional request listens on 0x6B
    only for J1979's 0x6A; the hex field takes ASCII hex only; the connector's KOEO and KOER wait
    while a routine runs; the Frames view is `Session::scan_frames` (newest first, bounded). A
    bitmap PID on DCL reads as its set bits alone.
  - Recorded, not changed: a job the window starts is not in the session log (the window's runs
    are not logged).
  Linux shots read in Modern and Retro: RUTH (not connected, live data, the Clear confirmation,
  the engine-off test's three codes, the frames), CBAZA (not connected, live data over DCL, codes
  with the Pending tooltip "No pending codes on this link", the self-test's nine codes, the CART
  frames, KOER refused "Start the engine for KOER"), A9L (the self-test connector, KOEO's fast and
  slow blocks, Live data refused "The self-test connector carries flash codes"). **Owed to a Mac
  run:** the numbered macOS shots from 152 (`ui/src/shots.rs` builds only on macOS, its text
  system being the Mac's, so they are not written blind here). Known: the UI test
  `read_only_folder_keeps_the_ledger_in_memory` fails when the suite runs as root (root writes a
  read-only folder); it passes as a normal user.

- 2026-11-29: `scan start JOB` and `scan wait` (the owner's request, after RUTH on BOB B5). A scan
  step waits for its job, so a routine could not operate the steering-pressure and brake switches
  during an engine-running self-test, as a technician does; RUTH reported P1650 and P1703 for it.
  `scan start` leaves the job running while the next steps act; its result is logged on its own line
  when it ends, a routine does not finish before it, and `scan wait` waits for it. On RUTH,
  turning the wheel and pressing the brake during `scan start self-test koer` gives no code
  (`tests/ruth.rs`, `ruths_engine_running_self_test_wants_the_wheel_and_the_brake`).
