# Tool-gap audit: why agents write their own scripts, and what the tools should do instead

Written 2026-12-01 as a backlog job (owner). The owner noticed agents writing their own Rust and
Python to examine ROMs and drive the emulator. AGENTS.md says research goes through the session's
tools (`emulator/docs/agent-tools.md`). This job finds out why it hasn't, and turns the answer into
a ranked plan for the tools.

## What prompted it

The BOB plant-model work of 2026-12-01 (`bob-plant-models.md`) left about 205 scripts in agents'
scratch folders and a handful committed. A first look sorted them into two groups.

**Outside the tools' job** (fine as scripts):
- text extraction from PDFs of papers and manuals;
- fitting literature data, for example `evidence/cold-start/exit-cold-stall/refit_ma05.py`;
- the coordinator's `git bisect` drivers.

**Covering for a missing tool:**
1. **Loops, sweeps and aggregation.** Python that writes `eec-bench` JSONL, then parses the
   output. For example, `p12-adsweep`: step each A/D channel, `find_value` the RAM that moves, and
   tabulate. `sweep` covers calibration tables, not input or operating-point grids.
2. **Plant-parameter overrides for a run.** `trace/p06-probes/b2-response/sweep.py` wrote variant
   engine files into `emulator/definitions/engines/` to sweep the EGR response and valve area,
   which left `zz-b2-*.toml` files in the tree.
3. **Plant-internal observability.** `emulator/examples/cold_start_log.rs` logs per intake event
   each port's injected fuel, saturation loss, film, vapour and charge lambda. The session exposes
   none of these. The vacuum chain, the EGR path and the throttle area are just as hidden.
4. **Scenarios with checks and logs.** Throwaway Rust tests (`zz_p0500.rs`, `zz_p1518.rs`,
   `zz_cold_diag.rs`) drive `Session` directly through drives, gear sequences and routines, with
   mid-run assertions and logging the routine language can't express.
5. **Cross-image alignment.** `boa-definition/tools/align_a9l.py`, a copy of
   `edis-native/tools/align.py`, aligns one image's walked listing with A9L's annotated listing to
   carry names across. The program database has no image-to-image alignment command.

## The audit

**Inputs:**
- every script under the session scratch folders
  (`/private/tmp/claude-501/<project>/*/scratchpad/`, while they last);
- every `*.py`, `*.sh` and `examples/*.rs` committed under `research/` and `emulator/` in the last
  month (`git log --diff-filter=A --name-only --since=...`);
- the throwaway tests in agent worktrees (`.claude/worktrees/agent-*`, untracked `zz_*.rs`);
- the `eec-bench` JSONL runs the scripts generated, which show the commands they drove.

**For each script, record:**
- what question it answered, and which research note or commit used it;
- its category: outside the tools' job, or a missing tool. If a missing tool, which gap, using the
  five above or a new one;
- whether an existing tool could have answered it. If so, the gap is documentation or habit, not
  a tool: name the tool and the doc section that should have pointed at it;
- the commands and APIs it used, and what it had to compute or hold itself;
- any harm it did, for example a file written into `definitions/`, a stale path, or results not
  reproducible from the commit.

**Output:** `emulator/docs/plans/evidence/tool-gaps/audit.md`, containing:
- a table of every script with the fields above;
- the gaps ranked by how many scripts hit each one, and how much research time it cost;
- for each gap, a tool proposal: the command names and fields in the `eec-bench` JSON-lines
  form, what the UI shows for it, and the test that proves it;
- the documentation fixes for gaps an existing tool already covers.

## Rules the proposals must keep

- **One session layer:** every new tool lives in the core session or runtime layer, so the bench,
  the UI and any future MCP server get it together (AGENTS.md, single source of truth).
- **General-purpose:** no strategy, ROM or engine names in commands or fields.
- **Overrides belong to the run:** a plant-parameter override is a run setting. It never writes
  into `definitions/` or a ledger, and it shows in the run's record so the result can be
  reproduced.
- **Probes observe, never steer:** plant-state probes are read-only. Anything that changes the
  plant is an experiment and is labelled as one (AGENTS.md, simulation rule 5).
- **Bounded I/O:** batch runs and sweeps have explicit limits on size, duration and output.

## The `agent-tools.md` change

Whatever the tool plan, add a rule to `emulator/docs/agent-tools.md`:
- when no tool answers a question, the agent records the gap in its report and asks before
  scripting around it;
- scripts never write into `emulator/definitions/` or the ledgers;
- a script that produced evidence is committed beside the evidence, with the command that ran it.

## Order

1. The audit and the ranked plan, as research. No code.
2. The owner picks which tools to build. The documentation fixes go in at once.
3. Each tool is built as its own step through the plan-steps runner, with its test, and
   `agent-tools.md` updated to point at it.
