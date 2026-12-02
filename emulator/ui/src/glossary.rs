//! Tooltip definitions: every term, abbreviation, register, bit, pin name and readout field on
//! screen has one, keyed by where it shows (`flag.Z`, `int.HSO2`, `sig.PIP`). Each text is the
//! expansion, then what the thing is or does, in one or two lines. The comment over each entry
//! names what it rests on: a corpus file (a path under `research/`) for a term of the hardware,
//! the strategy or the diagnostics, or the emulator source (`emulator/...`) for the emulator's own
//! controls and views. Where the corpus only infers a meaning the text says no more than the
//! inference, and where nothing is known the entry is left out and the screen shows the factual
//! identity alone.
//!
//! Pin and signal names are looked up by name (`sig.NAME`), so another strategy's pins get the
//! definition wherever the name matches; a name with no entry gets its port and bit only
//! ([`pin`]). Panels combine a definition with a state line (a gate, `Driven by ...`, a
//! shortcut) through [`with`]: the definition first, then the state.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Throttle angle rate: the signal (`sig.TAR`) and the axis named for it (`axis.Throttle rate (Tar)`).
const TAR: &str = "Throttle angle rate\nHow fast the throttle opens; arms acceleration enrichment.";

/// (key, text), one entry per key.
pub const TERMS: &[(&str, &str)] = &[
    // ------------------------------------------------------------------------------ CPU
    // 02-processors/8061/technical-notes.md (CPU core); 03-instruction-set/technical-notes.md
    ("cpu.CPU", "Central processing unit\nThe 8061's program counter, stack pointer, status word and registers."),
    // 03-instruction-set/technical-notes.md (PC-relative jumps and calls)
    ("cpu.PC", "Program counter\nAddress of the next instruction to run."),
    // 04-memory-map/tables.md §2 (10-11 STACK POINTER); 02-processors/8061/tables.md §2
    ("cpu.SP", "Stack pointer\nRegisters 10-11: the top of the stack that calls, pushes and interrupts use."),
    // 03-instruction-set/technical-notes.md §3.1 (8061 PSW); 02-processors/8061/technical-notes.md §2.5
    ("cpu.PSW", "Program status word\nFlags Z N V VT C N+Z C+Z ST in the low byte; interrupt enable I in bit 15."),
    // 03-instruction-set/technical-notes.md §3.1
    ("flag.Z", "Zero\nSet when a result is zero."),
    // 03-instruction-set/technical-notes.md §3.1
    ("flag.N", "Negative\nThe sign of a result."),
    // 03-instruction-set/technical-notes.md §3.1
    ("flag.V", "Overflow\nSet when a signed result does not fit."),
    // 03-instruction-set/technical-notes.md §3.1 (sticky; cleared by CLRVT)
    ("flag.VT", "Overflow trap\nSet with V and held until cleared (CLRVT)."),
    // 03-instruction-set/technical-notes.md §3.1
    ("flag.C", "Carry\nCarry out of an add, or borrow from a subtract."),
    // 03-instruction-set/technical-notes.md §3.1; emulator/src/cpu.rs (Shr / Asr: ST from the carry before the last step)
    ("flag.ST", "Sticky bit\nSet when a right shift moves a 1 out through the carry before its last step."),
    // 03-instruction-set/technical-notes.md §3.1; 00-index/GLOSSARY.md (EI / DI)
    ("flag.I", "Interrupt enable\nPSW bit 15: interrupts are taken while it is set."),
    // 02-processors/8061/tables.md §1 (one state = 3 / f_XTAL); 00-index/GLOSSARY.md (State time)
    ("cpu.States", "Machine states\nOne state is three crystal periods; instruction times are counted in states."),
    // 04-memory-map/tables.md §2
    ("cpu.Registers", "Register file 00-FF\nSpecial function registers at 02-0F, the stack pointer at 10-11, general registers above."),
    // 04-memory-map/tables.md §2
    ("cpu.col", "Register address, low digit"),
    // 04-memory-map/tables.md §2
    ("cpu.row", "Register address, high digit"),
    // 00-index/GLOSSARY.md (Zero register); 04-memory-map/tables.md §2
    ("cpu.zero", "Zero register\nAddresses 00-01 always read 0."),
    // emulator/ui/src/panels/cpu.rs (the register grid's highlight)
    ("cpu.Changed", "Changed bytes\nPaused: changed by the last run or step. Running: changed in the last 250 ms."),
    // -------------------------------------------------------------------- SFRs 02-0F
    // 05-hardware-io/technical-notes.md (LSO / low-speed ports); 00-index/GLOSSARY.md (LSO)
    ("cpu65.CPU", "Central processing unit\nThe 8065's program counter, stack pointers, status word and registers."),
    ("cpu65.SP", "Stack pointer\nRegisters 20-21: the stack calls, pushes and interrupts use."),
    ("cpu65.ASP", "Alternate stack pointer\nRegisters 22-23: the stack an ALT-prefixed instruction uses."),
    ("cpu65.PSW", "Program status word\nThe flags, the program bank (MB) and the register bank (RB)."),
    ("cpu65.MB", "Program bank\nThe 64 KB bank instructions are fetched from (PSW bits 10-13)."),
    ("cpu65.RB", "Register bank\nThe RAM bank byte-direct registers reach (PSW bits 8-9)."),
    ("cpu65.Register bank", "Which register bank the grid shows\nBank n is RAM n00-nFF; bank 0 holds the SFRs."),
    ("mem.Bank", "Which program bank the dump reads above 2000\nBelow 2000 every bank sees the same RAM and devices."),
    ("disasm.Bank", "The program bank of each address (b:XXXX)\nThe disassembly shows the bank instructions are fetched from."),
    ("sfr65.00", "Zero register, low byte\nReads 0."),
    ("sfr65.01", "Zero register, high byte\nReads 0."),
    ("sfr65.02", "Low-speed output port\nEight on/off outputs: relays, solenoids and the self-test output."),
    ("sfr65.03", "Bidirectional I/O port\nPort bits that are outputs or inputs."),
    ("sfr65.04", "Immediate A/D result, low byte (read); A/D command (write)"),
    ("sfr65.05", "Immediate A/D result, high byte (read); watchdog service\nA byte reference here restarts the watchdog."),
    ("sfr65.06", "Master I/O timer, low byte\nRead only; counts once every 32 machine states."),
    ("sfr65.07", "Master I/O timer, middle byte (word read);\ntimed A/D result low (byte read) and command (byte write)."),
    ("sfr65.08", "I/O interrupt mask\nOne enable bit per I/O interrupt source."),
    ("sfr65.09", "I/O interrupt pending\nOne bit per I/O interrupt source waiting to be serviced."),
    ("sfr65.0A", "I/O status and memory expansion\nHSO, HSI and A/D status; bit 4 enables the memory banks."),
    ("sfr65.0B", "HSI sample\nThe levels of the HSI pins, read only."),
    ("sfr65.0C", "HSI transition mask\nThe HSI pins whose edges are captured."),
    ("sfr65.0D", "HSI data hold (read); HSO command (write)"),
    ("sfr65.0E", "HSI time hold (read); HSO time (write), low byte"),
    ("sfr65.0F", "HSI time hold (read); HSO time (write), high byte;\ntimed A/D result high (byte read)."),
    ("sfr65.10", "HSO interrupt pending #1, low byte"),
    ("sfr65.11", "HSO interrupt pending #1, high byte (word);\nmemory bank select (byte): data bank low, stack bank high."),
    ("sfr65.12", "HSO interrupt mask #1, low byte"),
    ("sfr65.13", "HSO interrupt mask #1, high byte (word);\nmaster I/O timer, high byte (byte)."),
    ("sfr65.14", "HSO interrupt pending #2, low byte"),
    ("sfr65.15", "HSO interrupt pending #2, high byte (word);\nexpander input A (byte read), output A (byte write)."),
    ("sfr65.16", "HSO interrupt mask #2, low byte"),
    ("sfr65.17", "HSO interrupt mask #2, high byte (word);\nexpander input B (byte read), output B (byte write)."),
    ("sfr65.18", "HSO output state, low byte\nRead only; set through the HSO commands."),
    ("sfr65.19", "HSO output state, high byte (word);\nexpander input C (byte read), output C (byte write)."),
    ("sfr65.1A", "HSI edge and mode\nWhich edges each HSI pin captures."),
    ("sfr65.1B", "HSO slots used, and the reset cause\nBit 6: the last reset was the watchdog's."),
    ("sfr65.1C", "HSO time or count read, low byte"),
    ("sfr65.1D", "HSO time or count read, high byte (word);\nexpander input D (byte read), output D (byte write)."),
    ("sfr65.1E", "HSO last slot used"),
    ("sfr65.1F", "HSO slot select"),
    ("sfr65.20", "Stack pointer, low byte"),
    ("sfr65.21", "Stack pointer, high byte"),
    ("sfr65.22", "Alternate stack pointer, low byte"),
    ("sfr65.23", "Alternate stack pointer, high byte"),
    ("state.Expander", "I/O expander\nThe 8065's serial outputs (LSO A-D) and inputs (LSI A-D), 32 lines each."),
    ("state.Expander off", "Memory expansion is off (I/O status bit 4),\nso the expander does not shift."),
    ("state.LSO A", "Expander output byte A (register 15)"),
    ("state.LSO B", "Expander output byte B (register 17)"),
    ("state.LSO C", "Expander output byte C (register 19)"),
    ("state.LSO D", "Expander output byte D (register 1D)"),
    ("state.LSI A", "Expander input byte A (register 15)"),
    ("state.LSI B", "Expander input byte B (register 17)"),
    ("state.LSI C", "Expander input byte C (register 19)"),
    ("state.LSI D", "Expander input byte D (register 1D)"),
    ("state.LSI model", "What the expander inputs read: a host setting.\nloopback: input A follows output A by the rule the boot checks expect."),
    ("sfr.LSO", "Low-speed output port\nEight on/off outputs: relays, solenoids and the self-test output."),
    // 02-processors/8061/tables.md §2 (bidirectional I/O); §3 (reset value FC)
    ("sfr.BIDI", "Bidirectional I/O port\nPort bits that are outputs or inputs."),
    // 02-processors/8061/tables.md §2 (0004)
    ("sfr.A/D lo / cmd", "A/D result, low byte (read); A/D command, the channel to convert (write)"),
    // 02-processors/8061/tables.md §2 (0005); 02-processors/8061/technical-notes.md §4.4
    ("sfr.A/D hi / WD", "A/D result, high byte (read); watchdog service (write)\nA write here restarts the watchdog."),
    // 02-processors/8061/technical-notes.md §4.2 (1 count = 12 states = 36 crystal periods); emulator/src/periph.rs (TIMER_PRESCALE)
    ("sfr.Timer lo", "Master I/O timer, low byte\nRead only; counts once every 12 machine states (36 crystal periods)."),
    // 02-processors/8061/technical-notes.md §4.2
    ("sfr.Timer hi", "Master I/O timer, high byte\nRead only; counts once every 12 machine states (36 crystal periods)."),
    // 02-processors/8061/tables.md §2, §6
    ("sfr.Int mask", "Interrupt mask\nOne enable bit per interrupt source."),
    // 02-processors/8061/tables.md §2, §6
    ("sfr.Int pending", "Interrupt pending\nOne bit per interrupt source waiting to be serviced."),
    // 02-processors/8061/tables.md §5
    ("sfr.I/O status", "I/O status\nHSO, HSI and A/D status, and the interrupt service state."),
    // 02-processors/8061/technical-notes.md §6.3 (sample register shows live levels)
    ("sfr.HSI sample", "HSI sample\nThe levels of the eight HSI pins, read only."),
    // 02-processors/8061/technical-notes.md §6.3 (transition mask enables per-pin capture)
    ("sfr.HSI mask", "HSI transition mask\nThe HSI pins whose edges are captured."),
    // 02-processors/8061/tables.md §2, §7
    ("sfr.HSI data / HSO cmd", "HSI data hold (read); HSO command (write)"),
    // 02-processors/8061/tables.md §2, §7.3
    ("sfr.HSI/HSO time lo", "HSI time hold (read); HSO time (write), low byte"),
    // 02-processors/8061/tables.md §2, §7.3
    ("sfr.HSI/HSO time hi", "HSI time hold (read); HSO time (write), high byte"),
    // ------------------------------------------------------------------ disassembly
    // 03-instruction-set/README.md (the 8061 instruction set)
    ("disasm.Disassembly", "Disassembly\nThe program as 8061 instructions: address, bytes, mnemonic and operands."),
    // emulator/ui/src/theme.rs (goto_input)
    ("disasm.Go to", "Go to address\nA hex address to show; Enter goes there."),
    // emulator/ui/src/panels/disasm.rs
    ("disasm.Follow PC", "Follow PC\nKeeps the instruction at the program counter in view."),
    // emulator/ui/src/panels/disasm.rs; 02-processors/8061/technical-notes.md §4.4 (watchdog reset)
    ("disasm.Break on", "Break on\nWhat stops a run; the number is how many are on."),
    // emulator/ui/src/panels/disasm.rs (the gutter)
    ("disasm.gutter", "Breakpoint\nA click sets or clears one here; a red dot marks it, and a run stops on it."),
    // emulator/ui/src/panels/disasm.rs
    ("disasm.Clear breakpoints", "Clear breakpoints\nRemoves every breakpoint; the number is how many are set."),
    // emulator/ui/src/panels/disasm.rs
    ("break.Breakpoints", "Stop at a breakpoint"),
    // 03-instruction-set/tables.md (the opcode map)
    ("break.Illegal", "Stop on an opcode the 8061 does not define"),
    // 02-processors/8061/technical-notes.md §4.4
    ("break.Watchdog", "Stop when the watchdog resets the CPU"),
    // --------------------------------------------------------------------- toolbar
    // 09-calibrations/roms (program images)
    ("tb.Open ROM", "Open ROM\nLoads an EEC-IV program image."),
    // emulator/ui/src/run_loop.rs
    ("tb.Run", "Run\nRuns the emulator at the selected speed."),
    // emulator/ui/src/run_loop.rs
    ("tb.Pause", "Pause\nStops the emulator."),
    // emulator/ui/src/run_loop.rs
    ("tb.Step", "Step\nRuns one instruction."),
    // emulator/src/session/debugging.rs (step_over_goal, step_out_goal); ui/src/machine/mod.rs
    ("tb.Step over", "Step over\nRuns a call at the PC until it returns; any other instruction is one step."),
    ("tb.Step out", "Step out\nRuns until the routine at the PC returns to its caller."),
    ("menu.Step over", "Step over\nRuns a call at the PC until it returns; any other instruction is one step."),
    ("menu.Step out", "Step out\nRuns until the routine at the PC returns to its caller."),
    ("menu.Watchpoints", "Watchpoints\nA watched byte's read or write stops the run."),
    ("menu.Hex", "Hex\nThe image as hex, coloured by what each byte is."),
    // emulator/ui/src/hex_window.rs, hexmodel.rs; emulator/src/regions.rs, datainfo.rs, notes.rs
    // ------------------------------------------------------------------------------ Authoring window
    // emulator/ui/src/authoring_window.rs, emulator/src/draft.rs, emulator/src/census.rs
    ("auth.File", "Definition file\nThe strategy's definition file; Write saves the draft to it."),
    ("auth.Progress", "Progress\nLookups on the board with a definition; changes in the draft; problems to fix."),
    ("auth.Engine", "Engine\nAlso runs the census with the engine running. An 8065 runs only these."),
    ("auth.Heat", "Heat\nAdds the census's data reads to the Hex window's heat."),
    ("auth.Run census", "Run census\nRuns the image under standard conditions and lists every lookup and unreached call."),
    ("auth.To define only", "To define only\nShows only lookups with no definition, and drafted ones."),
    ("auth.Write", "Write\nSaves the draft to the definition file once nothing is missing or wrong."),
    ("auth.Discard", "Discard\nDrops the draft's changes and starts again from the file."),
    ("auth.Define", "Define\nStarts an entry from the run's record: address, layout, call sites, and the record as evidence."),
    ("auth.Show in Hex", "Show in Hex\nSelects the lookup's address in the Hex window."),
    ("auth.Set", "Set\nSets the key to the value (numbers, true or false, \"text\", [lists]); checked at once."),
    ("auth.Remove", "Remove\nRemoves the key from the entry."),
    ("auth.Label", "Label\nHow the entry is known: shown by the bytes, code or a run; worked out; or not established."),
    ("auth.Evidence", "Evidence\nWhat shows the entry: its kind and where to find it."),
    ("auth.Attach", "Attach\nAdds evidence of the chosen kind with this source to the entry."),
    ("auth.Drop entry", "Drop entry\nRemoves the entry from the draft; refused while something else needs it."),
    // ------------------------------------------------------------------------------ Program window
    // emulator/ui/src/program_window.rs, panels/disasm.rs; emulator/src/program.rs, slice.rs
    ("menu.Program", "Program\nThe code's functions, who calls whom, references, slices and a RAM value search."),
    ("menu.Coverage", "Coverage\nA strip beside the disassembly: how often each instruction ran since the load."),
    ("prog.Functions", "Functions\nEvery routine the code reaches: entered from reset, a vector or a call."),
    ("prog.Runs", "Runs\nHow often each function's blocks started since the image was loaded."),
    ("prog.Find function", "Find function\nAn address (8:271D on an image with banks); Enter selects the function it is in."),
    ("prog.Ran only", "Ran only\nShows only the functions that ran since the image was loaded."),
    ("prog.Call graph", "Call graph\nWho calls this function (left) and what it calls (right); click one to go to it."),
    ("prog.Called from", "Called from\nThe functions that call this one, and where."),
    ("prog.Calls", "Calls\nThe routines this function calls, and where."),
    ("prog.References", "References\nEvery instruction that calls, jumps to or names this entry."),
    ("prog.Blocks", "Blocks\nStraight runs of code, coloured by how often they ran."),
    ("prog.Slice", "Slice\nFrom a RAM variable or register back to the code and the calibration that feed it."),
    ("prog.Find a RAM value", "Find a RAM value\nStart, change something, then keep the locations that changed as it should."),
    ("prog.Byte", "Byte\nSearches every register and RAM byte."),
    ("prog.Word", "Word\nSearches every register and RAM word at an even address."),
    ("prog.Start", "Start\nEvery register and RAM location becomes a candidate, at its value now."),
    ("prog.Changed", "Changed\nKeeps the candidates whose value changed since the last step."),
    ("prog.Same", "Same\nKeeps the candidates whose value stayed the same."),
    ("prog.Up", "Up\nKeeps the candidates whose value rose."),
    ("prog.Down", "Down\nKeeps the candidates whose value fell."),
    ("prog.Times", "Times\nKeeps the values now about this many times what they were (within 3 %)."),
    ("prog.Equals", "Equals\nKeeps the values now equal to this."),
    ("hex.Overview", "Overview\nThe range coloured by region, reads on the right edge, the rows in view outlined. Click to go."),
    ("hex.Inspector", "Inspector\nThe byte at the cursor read every way, and the watchpoints."),
    ("hex.Definition", "Definition\nThe strategy's named tables, curves, scalars, flags and RAM values; values live."),
    ("hex.Bookmarks", "Bookmarks\nNamed ranges kept in the strategy's notes. Click one to go there."),
    ("hex.Data", "Data\nThe image's checksum, the bytes the code reads, entropy and classes."),
    ("hex.Find", "Find\nBytes, a number in units, text or instructions."),
    ("hex.Add bookmark", "Add bookmark\nKeeps the selection as a named range in the strategy's notes."),
    ("hex.Remove bookmark", "Remove bookmark"),
    ("hex.Fit rows to entry", "Fit rows to entry\nRows as wide as the table at the cursor, so each of its rows is one row."),
    ("hex.Selection", "Selection\nFirst and last address, the length, and what the cursor byte is."),
    ("hex.Bank", "Bank\nThis bank's 2000-FFFF."),
    ("hex.Unbanked", "Registers and RAM\nThe addresses below 2000, the same in every bank."),
    ("hex.ASCII", "ASCII\nEach byte as a character, a dot where it has none."),
    ("hex.Signed", "Signed\nEach byte as a signed number."),
    ("hex.Units", "Units\nTable cells in their units; other bytes as dots."),
    ("hex.at", "At\nThe entry and cell the byte is in, or what the code makes of it."),
    ("hex.u8", "Unsigned byte"),
    ("hex.s8", "Signed byte"),
    ("hex.binary", "Binary\nThe byte's bits, bit 7 first."),
    ("hex.u16", "Unsigned word\nThis byte and the next, low byte first."),
    ("hex.s16", "Signed word\nThis byte and the next, low byte first."),
    ("hex.hex", "Hex\nThe byte, then the word."),
    ("hex.value", "Value\nThe entry's value at this byte, in its units."),
    ("hex.instruction", "Instruction\nThe instruction that starts at this byte."),
    ("hex.reads", "Reads\nData reads of this byte since Count reads went on."),
    ("hexw.Watchpoints", "Watchpoints\nBytes whose access stops a run; the stop names the instruction."),
    ("hexw.Write", "Write\nStops after an instruction writes a watched byte."),
    ("hexw.Change", "Change\nStops after a write that changes a watched byte."),
    ("hexw.Read", "Read\nStops after an instruction reads a watched byte as data."),
    ("hexw.Access", "Access\nStops after a read or a write."),
    ("hexw.Watch selection", "Watch selection\nAdds a watchpoint of the chosen kind on the selected bytes."),
    ("hexw.Remove", "Remove watchpoint"),
    ("hexd.Checksum", "Checksum\nThe image's own word sum over its ranges, now, edits included. It holds at 0."),
    ("hexd.Read heat", "Read heat\nHow often the code read each byte as data since counting went on."),
    ("hexd.Count reads", "Count reads\nCounts every data read from now on; the overview's right edge shows where."),
    ("hexd.Read, not defined", "Read, not defined\nBytes the code reads that no named entry covers."),
    ("hexd.Over the range", "Over the range\nTop band: what each stretch is. Bars: entropy. Bottom band: reads. Click to go there."),
    ("hexd.Histogram", "Histogram\nHow often each byte value occurs in the selection, or the whole range."),
    ("hexd.Bytes", "Bytes\nHex pairs; ?? for any byte."),
    ("hexd.Value", "Value\nA number in units at the scale given (raw = value / scale)."),
    ("hexd.Text", "Text\nCharacters, as they are stored."),
    ("hexd.Code", "Code\nInstructions, as the disassembly writes them; * for anything."),
    ("hexd.Byte", "Byte\nThe number is one byte."),
    ("hexd.Word", "Word\nThe number is two bytes, low byte first."),
    ("hexd.Signed", "Signed\nThe number is stored signed."),
    ("hexd.In selection", "In selection\nSearch only the selected bytes."),
    ("hexd.Find", "Find\nLists every match. Click one to select it."),
    // 00-index/GLOSSARY.md (KAM); 04-memory-map/kam-and-adaptive.md
    ("tb.Reset", "Reset\nRestarts the CPU and clears KAM, the keep-alive memory of learned values and stored codes."),
    // 00-index/GLOSSARY.md (KAM, KAPWR)
    ("tb.Key cycle", "Key cycle\nIgnition off and on: restarts the CPU and keeps KAM, the keep-alive memory."),
    ("tb.Clear KAM", "Clear KAM\nDisconnects the battery: clears KAM, including the copy kept for this ROM between launches."),
    // emulator/src/power.rs (KeyPosition: no VPWR, no ignition; KAM is kept on KAPWR)
    ("key.Off", "Off\nNo VPWR and no ignition: the ECU is unpowered and keeps only KAM."),
    // emulator/src/power.rs (KeyPosition::accessory; no VPWR)
    ("key.Acc", "Accessory\nThe accessories are live; the ECU is unpowered, as in Off."),
    // emulator/src/power.rs (KeyPosition::vpwr, ignition)
    ("key.On", "On\nThe EEC power relay gives the ECU VPWR, and the ignition is live."),
    // emulator/src/power.rs (KeyPosition::starter; Hold, spring return to On)
    ("key.Start", "Start\nOn with the starter turning, while held; it springs back to On when let go."),
    // emulator/src/power.rs (VPWR from the EEC power relay in On and Start; brown-out)
    ("key.VPWR", "Vehicle power\nThe ECU's supply from the EEC power relay: lit while the ECU is powered."),
    // emulator/src/power.rs (KeyPosition)
    ("tb.Key", "Ignition key\nOff, Acc, On or Start; Start springs back to On when let go."),
    // emulator/ui/src/menus.rs (Run > Key off)
    ("menu.Key off", "Key off\nTurns the key to Off: the ECU loses VPWR."),
    // emulator/ui/src/menus.rs (Run > Key acc)
    ("menu.Key acc", "Key acc\nTurns the key to Acc: the ECU loses VPWR."),
    // emulator/ui/src/menus.rs (Run > Key on)
    ("menu.Key on", "Key on\nTurns the key to On: the ECU powers up."),
    // emulator/ui/src/app.rs (EecApp::crank: Start until the engine runs)
    ("menu.Crank (hold)", "Crank\nTurns the key to Start until the engine runs, then back to On."),
    // emulator/ui/src/run_loop.rs (Speed)
    ("speed.1x", "Real time\nOne emulated second per second."),
    // emulator/ui/src/run_loop.rs (Speed)
    ("speed.10x", "Ten times real time"),
    // emulator/ui/src/run_loop.rs (Speed)
    ("speed.Max", "As fast as the host runs"),
    // emulator/ui/src/instruments.rs
    ("torn.Dock", "Dock\nPuts this tab back in the main window's strip, as it is now."),
    ("view.Emulator", "Emulator\nThe ECU: CPU, disassembly, outputs and inputs, and the bottom panel."),
    ("view.Instruments", "Instruments\nThe dashboard, engine bay, scan tool and flash codes."),
    ("view.Tables", "Tables\nThe calibration's 2-D maps, with the cell in use."),
    ("view.Curves", "Curves\nThe calibration's 1-D functions, with the point in use."),
    ("view.Constants", "Constants\nThe strategy's defined scalars and flags, each editable on the running ECU."),
    ("view.Edits", "Edits\nEvery change from the file, with Revert and Undo."),
    ("cal.Apply", "Apply\nStores the value in the image now: Enter does the same."),
    ("cal.Revert", "Revert\nPuts the value back as it is in the file."),
    ("cal.Revert all", "Revert all\nPuts every change back as it is in the file, as one step."),
    ("cal.Undo", "Undo\nTakes back the last change, as many values as it made at once."),
    ("view.Hex", "Hex\nThe image as hex, each byte coloured by what it is."),
    ("view.Authoring", "Authoring\nThe census board and the draft of the strategy's definition file."),
    // 00-index/GLOSSARY.md (Strategy, Catch code)
    ("tb.rom", "Loaded ROM\nFile name, image size and strategy. Click for the strategy's details."),
    // ------------------------------------------------------------------- identity card
    // 00-index/GLOSSARY.md (Strategy); docs/plans/ledger-format.md §14.3
    ("id.Strategy", "Strategy\nThe program this ROM runs, found from its code, not its file name."),
    // docs/plans/ledger-format.md §14.4 (application summary)
    ("id.Vehicle", "Vehicle\nThe vehicle this strategy was fitted to, where that is on record."),
    // docs/plans/ledger-format.md §5.1, §14.12 (the file beside the ROM)
    ("id.Ledger", "Strategy file\nThe file that describes this strategy: beside the ROM, in a library folder, or this session's."),
    // docs/plans/ledger-format.md §1.6 (library folders)
    ("id.Library", "Library folders\nFolders of strategy files the app reads when it starts."),
    // docs/plans/ledger-format.md §6.6 (capabilities)
    ("id.Definition", "Definition\nNamed tables and curves for this strategy."),
    ("id.Dashboard", "Dashboard\nThe strategy's own readings in the Instruments window: RPM, load, spark and more."),
    ("id.Self-test", "Self-test\nTrouble codes, the STI switch and the KOEO and KOER tests."),
    ("id.Key cycle", "Key cycle\nIgnition off and on keeping KAM, and the key's Off and Acc."),
    ("id.Engine", "Engine\nThe simulated engine and the test bench for this strategy."),
    ("id.DCL", "DCL\nThe data communication link: diagnostic requests over the serial line."),
    // emulator/docs/plans/eec-v.md §3.7 (PATS routes)
    ("id.PATS", "PATS\nThe passive anti-theft system: how the strategy immobilises, and what stands in for the key."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4f (stored codes)
    ("id.OBD", "OBD\nStored trouble codes, read from the strategy's own code table in RAM."),
    // research/05-hardware-io/boards/eec-v/rom-evidence-v4r.md §3 (HLOS values)
    ("id.HLOS", "HLOS\nHardware limp-home: the idle and fuel the DUCE keeps up when the processor stops writing it."),
    ("id.Scan", "Scan\nThe requests a scan tool can make on the bus."),
    // emulator/ui/src/menus.rs (File)
    ("menu.Save", "Save\nWrites the edits to a file. It asks first whether to make a new file or overwrite the open one."),
    ("menu.Save As…", "Save as\nWrites the image with its edits to a new file."),
    ("menu.Add Library Folder…", "Add library folder\nA folder of strategy files: the app reads them now and at every start."),
    ("menu.Library Folders", "Library folders\nThe folders of strategy files the app reads. Choose one to stop reading it."),
    // ------------------------------------------------------------------- status bar
    // emulator/ui/src/app.rs (run_chip)
    ("run.No ROM", "No program image loaded"),
    // emulator/ui/src/app.rs (run_chip)
    ("run.Running", "Running\nThe emulator runs at the selected speed."),
    // emulator/ui/src/app.rs (run_chip)
    ("run.Paused", "Paused\nThe emulator is stopped; Run or Step goes on."),
    // emulator/ui/src/app.rs (run_chip); 02-processors/8061/technical-notes.md §4.4
    ("run.Stopped", "Stopped\nA breakpoint, an illegal opcode or a watchdog reset ended the run."),
    // emulator/src/power.rs (VPWR from the EEC power relay in On and Start; brown-out)
    ("status.No power", "No power\nThe ECU has no VPWR: the key is Off or Acc, or the battery is too low. Nothing executes."),
    // 02-processors/8061/tables.md §1 (machine states and crystal)
    ("status.Time", "Emulated time\nTime on the emulated clock."),
    // emulator/ui/src/run_loop.rs (effective speed)
    ("status.Speed", "Emulation speed\nEmulated time over wall time; the selected speed in brackets."),
    // 05-hardware-io/engine-sim-a9l.md §1 (PIP and RPM)
    ("status.rpm", "Engine speed\nRevolutions per minute of the emulated engine."),
    // 09-calibrations/GUFB/ledger.toml (ram.lambse1); 00-index/GLOSSARY.md (Closed loop)
    ("status.λ", "Lambda: engine / ECU target\nAir-fuel ratio over stoichiometric: the engine's, then the ECU's target."),
    // 09-calibrations/GUFB/ledger.toml (ram.saftot)
    ("status.Spark", "Spark advance\nThe ECU's spark advance, degrees before top dead centre."),
    // 09-calibrations/GUFB/ledger.toml (ram.load)
    ("status.Load", "Engine load\nThe ECU's load value, as a percentage."),
    // 00-index/GLOSSARY.md (Closed loop, Open loop)
    ("status.loop", "Fuel loop: CL closed, OL open\nClosed loop trims fuel by the exhaust oxygen sensors; open loop does not."),
    // 00-index/GLOSSARY.md (MIL); 06-diagnostics/technical-notes.md
    ("status.MIL", "Malfunction indicator lamp (check engine)\nThe dashboard lamp the ECU lights to report a fault."),
    // emulator/ui/src/panels/routines.rs
    ("status.routine", "Running routine\nIts name and step; a click shows the Routines tab."),
    // emulator/src/phase.rs (StartPhase)
    ("sb.Phase", "Start phase\nWhere the ECU is between key-on and closed loop."),
    // emulator/src/cpu.rs (instruction count)
    ("counter.Instructions", "Instructions executed"),
    // 02-processors/8061/technical-notes.md §4.4 (serviced by a write to 0005)
    ("counter.WD kicks", "Watchdog kicks\nWrites to the watchdog (05) that restart its timer."),
    // 02-processors/8061/technical-notes.md §4.4
    ("counter.WD resets", "Watchdog resets\nTimes the watchdog ran out and reset the CPU."),
    // 03-instruction-set/tables.md (the opcode map)
    ("counter.Illegal", "Illegal opcodes\nInstructions the 8061 does not define."),
    // 02-processors/8061/tables.md §6
    ("counter.Interrupts", "Interrupts taken, all sources"),
    // emulator/ui/src/panels/disasm.rs
    ("counter.Breakpoints", "Breakpoints set"),
    // ---------------------------------------------------------------- right column
    // emulator/ui/src/panels/periph.rs
    ("pane.State", "Peripheral state\nPorts, timer, interrupts, HSO and A/D."),
    // emulator/ui/src/panels/periph.rs
    ("pane.Inputs", "Inputs\nA/D channels, HSI pins and the self-test input."),
    // 06-diagnostics/technical-notes.md
    ("pane.Codes", "Trouble codes\nThe self-tests and the codes sent on the self-test output."),
    // 05-hardware-io/technical-notes.md (LSO / low-speed ports)
    ("state.Outputs", "Output ports\nLSO and BIDI, bit by bit."),
    // 02-processors/8061/tables.md §2 (0003 read and write)
    ("state.latch", "Latch: the levels the CPU wrote. Pins: the levels read back."),
    // 00-index/GLOSSARY.md (DUCE); emulator/src/ledger.rs (Pin::duce_duty: high time / (period + 1))
    ("state.DUCE", "Duty cycle expander\nEight pulse-width outputs; each shows its duty, the high time over the period."),
    // The State pane's LSO lamps, after the pin's own definition.
    ("state.lso lamp", "Lit while the bit is set, or was set since the last draw,\nso a short pulse shows. LSO (02) shows the latch now."),
    // 02-processors/8061/tables.md §1, §6
    ("state.Timer and interrupts", "Master I/O timer and interrupt controller"),
    // 02-processors/8061/technical-notes.md §4.2 (1 count = 12 states)
    ("state.Timer", "Master I/O timer (06-07)\nCounts once every 12 machine states; HSI and HSO times are in its counts."),
    // 02-processors/8061/technical-notes.md §7 (interrupt system); 02-processors/8061/tables.md §5 bit 4
    ("state.In service", "Interrupts in service\nHandlers entered and not returned from, nested."),
    ("int65.HSO 0", "HSO pin 0\nPriority 0: an HSO command for pin 0 with its interrupt bit set."),
    ("int65.HSO 1", "HSO pin 1\nPriority 1: an HSO command for pin 1 with its interrupt bit set."),
    ("int65.HSO 2", "HSO pin 2\nPriority 2: an HSO command for pin 2 with its interrupt bit set."),
    ("int65.HSO 3", "HSO pin 3\nPriority 3: an HSO command for pin 3 with its interrupt bit set."),
    ("int65.HSO 4", "HSO pin 4\nPriority 4: an HSO command for pin 4 with its interrupt bit set."),
    ("int65.HSO 5", "HSO pin 5\nPriority 5: an HSO command for pin 5 with its interrupt bit set."),
    ("int65.HSO 6", "HSO pin 6\nPriority 6: an HSO command for pin 6 with its interrupt bit set."),
    ("int65.HSO 7", "HSO pin 7\nPriority 7: an HSO command for pin 7 with its interrupt bit set."),
    ("int65.HSO 8", "HSO pin 8\nPriority 8: an HSO command for pin 8 with its interrupt bit set."),
    ("int65.HSO 9", "HSO pin 9\nPriority 9: an HSO command for pin 9 with its interrupt bit set."),
    ("int65.HSO A", "HSO expander pin A\nPriority 10: an HSO command for expander pin A with its interrupt bit set."),
    ("int65.HSO B", "HSO expander pin B\nPriority 11: an HSO command for expander pin B with its interrupt bit set."),
    ("int65.HSO C", "HSO expander pin C\nPriority 12: an HSO command for expander pin C with its interrupt bit set."),
    ("int65.HSO D", "HSO expander pin D\nPriority 13: an HSO command for expander pin D with its interrupt bit set."),
    ("int65.HSO E", "HSO expander pin E\nPriority 14: an HSO command for expander pin E with its interrupt bit set."),
    ("int65.HSO F", "HSO expander pin F\nPriority 15: an HSO command for expander pin F with its interrupt bit set."),
    ("int65.FIFO half", "HSI FIFO half full\nPriority 16 (I/O bit 0)."),
    ("int65.INT pin", "External INT pin\nPriority 17 (I/O bit 1): a rising edge on the INT pin."),
    ("int65.HSI0", "HSI pin 0\nPriority 18 (I/O bit 2): an edge on HSI0."),
    ("int65.HSI data", "HSI data available\nPriority 19 (I/O bit 3)."),
    ("int65.HSI1", "HSI pin 1\nPriority 20 (I/O bit 4): an edge on HSI1."),
    ("int65.A/D done", "Immediate A/D done\nPriority 21 (I/O bit 5)."),
    ("int65.Timed A/D done", "Timed A/D done\nPriority 22 (I/O bit 6)."),
    ("int65.Alt timer ovf", "Alternate I/O timer overflow\nPriority 23 (I/O bit 7)."),
    ("int65.Timed A/D start", "HSO code 10: timed A/D started\nPriority 24."),
    ("int65.Alt timer reset", "HSO code 11: alternate timer reset\nPriority 25."),
    ("int65.Counter 1", "HSO code 12: start or stop event counter 1\nPriority 26."),
    ("int65.Counter 2", "HSO code 13: start or stop event counter 2\nPriority 27."),
    ("int65.Counter 3", "HSO code 14: start or stop event counter 3\nPriority 28."),
    ("int65.Counter 4", "HSO code 15: start or stop event counter 4\nPriority 29."),
    ("int65.Soft 16", "HSO code 16: no hardware function\nPriority 30: a timed software interrupt."),
    ("int65.Soft 17", "HSO code 17: no hardware function\nPriority 31: a timed software interrupt."),
    ("int65.Soft 18", "HSO code 18: no hardware function\nPriority 32: a timed software interrupt."),
    ("int65.Soft 19", "HSO code 19: no hardware function\nPriority 33: a timed software interrupt."),
    ("int65.Soft 1A", "HSO code 1A: no hardware function\nPriority 34: a timed software interrupt."),
    ("int65.Soft 1B", "HSO code 1B: no hardware function\nPriority 35: a timed software interrupt."),
    ("int65.Soft 1C", "HSO code 1C: no hardware function\nPriority 36: a timed software interrupt."),
    ("int65.Soft 1D", "HSO code 1D: no hardware function\nPriority 37: a timed software interrupt."),
    ("int65.Soft 1E", "HSO code 1E: no hardware function\nPriority 38: a timed software interrupt."),
    ("int65.Soft 1F", "HSO code 1F: no hardware function\nPriority 39: a timed software interrupt."),
    ("ios65.CAM full", "HSO CAM or holding buffer full\nBit 0."),
    ("ios65.HSI ovf", "HSI FIFO near overflow\nBit 1: 3 or fewer of 15 entries free."),
    ("ios65.HSI rdy", "HSI data available\nBit 2."),
    ("ios65.A/D rdy", "Immediate A/D done\nBit 3."),
    ("ios65.Expansion", "Memory expansion enabled\nBit 4, the only writable bit: the memory banks are on."),
    ("ios65.HSO read", "HSO time or count read register full\nBit 5; reads 1 at idle on real modules."),
    ("ios65.Timed A/D", "Timed A/D done\nBit 6; reads 1 at idle on real modules."),
    ("ios65.HSO hold", "HSO output holding buffer full\nBit 7."),
    ("state.In service 8065", "The 8065 has no in-service level:\na handler that sets I again can be interrupted by any source."),
    ("state.Interrupts 8065", "The 40 interrupt sources, priority 0 highest:\neach source's pending (P) and mask (M) bits and the times it was taken."),
    // 02-processors/8061/tables.md §6
    ("state.Taken", "Interrupts taken\nCount per source; sources with none are left out."),
    // 00-index/GLOSSARY.md (HSO); 02-processors/8061/technical-notes.md §6.4
    ("state.HSO", "High-speed output\nPin changes at set timer values, from the event stack (CAM)."),
    // 02-processors/8061/tables.md §7.4 (12 x 24-bit stack); 00-index/GLOSSARY.md (CAM)
    ("state.CAM entries", "HSO event stack (CAM)\nPending events, of the stack's depth."),
    // 02-processors/8061/tables.md §7.1-7.3
    ("state.cam", "Pending HSO event\nTimer value it runs at; command: channel bits 0-3, level bit 4, interrupt bit 5."),
    // 02-processors/8061/tables.md §7.6 (match clears the slot)
    ("state.Fired", "HSO events fired\nEvents that reached their time, as the HSO log lists them."),
    // 02-processors/8061/tables.md §7.5 (a write to a full hold overwrites it)
    ("state.CAM overflows", "HSO overflows\nCommands written while the holding register was full, overwriting the one waiting."),
    // 02-processors/8061/technical-notes.md §6.4 (HSO0-HSO9)
    ("state.hso", "High-speed output pin, set and cleared by timed events"),
    // 02-processors/8061/technical-notes.md §4.4-4.5
    ("state.A/D and watchdog", "A/D converter and watchdog timer"),
    // 00-index/GLOSSARY.md (ADC); 02-processors/8061/technical-notes.md §4.5
    ("state.Last A/D", "Last A/D conversion\nChannel, its name, and the 10-bit result in decimal and hex."),
    ("state.HLOS", "DUCE limp-home countdown\nThe ROM rewrites it; if it runs out the DUCE takes over (HLOS)."),
    ("state.Timed A/D", "Last timed A/D conversion (07, 0F)\nStarted by an HSO command at a set time."),
    // 02-processors/8061/technical-notes.md §4.4; 00-index/GLOSSARY.md (Watchdog)
    ("state.Watchdog", "Watchdog timer\nResets the CPU unless serviced in time."),
    ("state.Watchdog 8065", "Watchdog timer\nStarted by the first write to 05; counts timer overflows and resets the CPU at 16."),
    ("state.Timer 8065", "Master I/O timer (06-07, 13)\n24 bits, one count every 32 machine states."),
    ("state.CAM entries 8065", "HSO command slots in use, of 30\nSlots 30 and 31 hold the alternate and master timers."),
    ("state.Alternate timer", "Alternate I/O timer\n16 bits; its overflow is interrupt priority 23."),
    // ---------------------------------------- interrupt sources (mask 08 / pending 09)
    // 02-processors/8061/tables.md §6
    ("int.HSO2", "HSO interrupt 2\nBit 0, lowest priority: an HSO command on channel F. Vector 2010."),
    // 02-processors/8061/tables.md §6
    ("int.TMR", "Timer overflow\nBit 1: the master I/O timer wrapped. Vector 2012."),
    // 02-processors/8061/tables.md §6
    ("int.A/D", "A/D complete\nBit 2: a conversion ended. Vector 2014."),
    // 02-processors/8061/tables.md §6
    ("int.HSI DAT", "HSI data available\nBit 3: an HSI event is in the holding register. Vector 2016."),
    // 02-processors/8061/tables.md §6
    ("int.EXT", "External interrupt\nBit 4. Vector 2018."),
    // 02-processors/8061/tables.md §6-7 (T bit)
    ("int.HSO1", "HSO interrupt 1\nBit 5, high priority: an HSO command with its interrupt bit. Vector 201A."),
    // 02-processors/8061/tables.md §6
    ("int.HSI1", "HSI pin 1 interrupt\nBit 6, high priority. Vector 201C."),
    // 02-processors/8061/tables.md §6
    ("int.HSI0", "HSI pin 0 interrupt\nBit 7, highest priority. Vector 201E."),
    // ------------------------------------------------------------ I/O status (0A)
    // 02-processors/8061/tables.md §5
    ("ios.HSO full", "HSO full\nBit 0: the HSO holding register or event stack is full."),
    // 02-processors/8061/tables.md §5
    ("ios.HSI ovf", "HSI overflow\nBit 1: the HSI FIFO may overflow."),
    // 02-processors/8061/tables.md §5
    ("ios.HSI rdy", "HSI data ready\nBit 2: HSI data is waiting."),
    // 02-processors/8061/tables.md §5
    ("ios.A/D rdy", "A/D done\nBit 3: the conversion has ended."),
    // 02-processors/8061/tables.md §5
    ("ios.In svc", "In service\nBit 4: set while an interrupt is serviced, clear at base level."),
    // 02-processors/8061/tables.md §5
    ("ios.Svc hi", "High priority\nBit 5: the interrupt in service is high priority."),
    // 02-processors/8061/tables.md §5 (6-7 read as ones)
    ("ios.b6", "I/O status bit 6\nReads as one."),
    // 02-processors/8061/tables.md §5
    ("ios.b7", "I/O status bit 7\nReads as one."),
    // ------------------------------------------------------------------ inputs pane
    // 00-index/GLOSSARY.md (ADC / A/D); 02-processors/8061/technical-notes.md §4.5
    ("inputs.A/D inputs", "Analog inputs\nA/D channels, 0-1023 counts for 0-5 V."),
    // 00-index/GLOSSARY.md (ADC / A/D, 10-bit)
    ("inputs.counts", "A/D counts (0-1023) and volts"),
    // 02-processors/8061/technical-notes.md §6.3; 00-index/GLOSSARY.md (HSI)
    ("inputs.HSI inputs", "High-speed inputs\nEight pins whose edges are time-stamped by the master I/O timer."),
    // 00-index/GLOSSARY.md (STI, SIG RTN); 06-diagnostics/technical-notes.md
    ("inputs.STI grounded", "Self-test input grounded\nSTI held to signal return, as for a self-test."),
    // 05-hardware-io/engine-sim-a9l.md §3 (pulse rows: activity, frequency and duty); emulator/src/periph.rs (HsoEdgeRing::rate)
    ("inputs.pulse", "Frequency and duty\nHow fast the pin switches and the share of each cycle it is high; the lamp is lit meanwhile."),
    // ------------------------------------------------------------------- codes pane
    // 06-diagnostics/technical-notes.md §2.3
    ("codes.Run KOEO", "Key on, engine off self-test\nRuns the on-demand test with the engine stopped."),
    // 06-diagnostics/technical-notes.md §2.4
    ("codes.Run KOER", "Key on, engine running self-test\nRuns the on-demand test with the engine running."),
    // 06-diagnostics/technical-notes.md; 00-index/GLOSSARY.md (DTC)
    ("codes.Trouble codes", "Diagnostic trouble codes\nDecoded from the self-test output since load, reset or key cycle."),
    // 05-hardware-io/hsi-sti-sto.md (fast block); 06-diagnostics/technical-notes.md §3
    ("codes.Fast", "Fast codes\nThe codes sent with short pulses, for scan tools."),
    // 06-diagnostics/technical-notes.md §3.5 (slow codes); 05-hardware-io/hsi-sti-sto.md
    ("codes.Slow", "Slow codes\nThe codes sent as countable pulses, each code twice."),
    // 06-diagnostics/technical-notes.md §2.1-2.3
    ("codes.codes", "On demand: faults found by this test. Memory: faults stored in KAM while running."),
    // 06-diagnostics/technical-notes.md §3.5 (code pulse format)
    ("codes.Sent", "When the block was sent, and its pulse count"),
    // emulator/src/sto.rs (the STO log)
    ("codes.Log full", "Self-test output log full\nPulses after this time are not recorded."),
    // ---------------------------------------------------------------- bottom tabs
    // emulator/ui/src/panels/bottom.rs
    ("tab.Memory", "Memory\nThe 64 KB address space in hex and ASCII."),
    // 02-processors/8061/technical-notes.md §6.4
    ("tab.HSO log", "HSO log\nEvery high-speed output event as it fired."),
    // emulator/ui/src/panels/bottom.rs
    ("tab.Trace", "Trace\nThe last instructions run."),
    // emulator/ui/src/panels/engine.rs
    ("tab.Vehicle", "Vehicle\nWhat drives the ECU's inputs, the engine's controls and its readouts."),
    // emulator/ui/src/routines.rs
    ("tab.Routines", "Routines\nScripts that drive the vehicle and check the ECU."),
    // emulator/ui/src/panels/faults.rs
    ("tab.Faults", "Faults\nWire faults on the ECU's sensor inputs, and the codes the ECU stores."),
    ("fault.Clear all", "Clear all\nMends every wire."),
    ("dash.FAULT", "FAULT\nA wire fault from the Faults tab is on a sensor behind this dial."),
    ("fault.Pin", "Pin\nThe ECU input the fault is on."),
    ("fault.Reads", "Reads\nWhat the ECU's converter reads now, in counts, and volts on an A/D channel."),
    ("fault.Sensor", "Sensor\nThe strategy's name for the input, or its pin for a raw channel."),
    ("fault.Wire", "Wire\nOK, or the wire open, shorted to ground or shorted to the 5 V reference."),
    ("fault.OK", "OK\nThe wire is mended: the sensor's own reading reaches the ECU."),
    ("fault.Open", "Open\nThe connector pulled or the wire broken: the input floats to its open level."),
    ("fault.Gnd", "Gnd\nThe signal wire shorted to ground."),
    ("fault.Vref", "Vref\nThe signal wire shorted to the 5 V reference."),
    ("fault.Fixed", "Fixed\nHolds the input at the slider's reading, as a stuck sensor or a bench supply would."),
    ("fault.Reading", "Reading\nThe reading Fixed holds, in counts. Move it while Fixed is on to change it."),
    ("fault.Raw channels", "Raw channels\nAlso lists the A/D and converter channels the strategy has no name for."),
    ("fault.Sensors", "Sensors\nThe strategy's analogue inputs. A wire fault needs a level in its wiring profile."),
    ("fault.Devices", "Devices\nThe strategy's pulse inputs, switches and outputs. Their faults come in later steps."),
    ("fault.State", "State\nPending until its start, active, then expired after its end."),
    ("fault.Stored codes", "Stored codes\nThe codes the ECU keeps in memory. The ECU decides these, not the fault."),
    // emulator/ui/src/panels/bottom.rs
    ("mem.Addr", "Address of the row's first byte"),
    // emulator/ui/src/panels/bottom.rs
    ("mem.cols", "Byte offset within the row; ASCII on the right"),
    // emulator/ui/src/panels/bottom.rs
    ("log.#", "Event number"),
    // 02-processors/8061/tables.md §1
    ("log.States", "Machine state count when it ran"),
    // 02-processors/8061/tables.md §1
    ("log.t ms", "Emulated time, ms"),
    // 02-processors/8061/tables.md §7.3 (time tag)
    ("log.Time", "Time tag: the master I/O timer value it ran at"),
    // 02-processors/8061/tables.md §7.1
    ("log.Cmd", "Command byte, hex"),
    // 02-processors/8061/tables.md §7.1-7.2
    ("log.Bits", "Command byte, binary: channel bits 0-3, level bit 4, interrupt bit 5"),
    // emulator/ui/src/panels/bottom.rs
    ("log.events", "HSO events logged"),
    // emulator/ui/src/panels/bottom.rs
    ("trace.#", "Instruction number"),
    // 03-instruction-set/technical-notes.md
    ("trace.PC", "Program counter: the instruction's address"),
    // 03-instruction-set/README.md
    ("trace.Instruction", "Mnemonic and operands"),
    // 04-memory-map/tables.md §2
    ("trace.SP", "Stack pointer"),
    // 03-instruction-set/technical-notes.md §3.1
    ("trace.PSW", "Program status word"),
    // 02-processors/8061/tables.md §1
    ("trace.States", "Machine state count"),
    // emulator/ui/src/machine.rs (trace ring)
    ("trace.Record", "Record trace\nKeeps the instructions as they run."),
    // emulator/ui/src/panels/bottom.rs
    ("trace.count", "Instructions recorded"),
    // ---------------------------------------------------------------- vehicle tab
    // emulator/ui/src/panels/engine.rs
    ("veh.Vehicle", "Vehicle\nWhat drives the ECU's inputs."),
    ("veh.Engine file", "Engine\nThe engine the ECU runs."),
    ("veh.Car file", "Car\nThe car the engine drives."),
    // emulator/ui/src/panels/engine.rs; emulator/ui/src/hsi_inputs.rs
    ("plant.Manual", "Manual\nYou set the inputs: A/D sliders, HSI switches and the PIP generator."),
    // 05-hardware-io/hsi-sti-sto.md §4.5 (KOEO windows); 09-calibrations/GUFB/ledger.toml [bench]
    ("plant.Bench", "Bench\nSteady sensor values and barometer signal, as on a test bench."),
    // 05-hardware-io/engine-sim-a9l.md
    ("plant.Engine", "Engine\nAn emulated engine and car drive the inputs and answer the outputs."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Start", "Start\nTurns the key to Start until the engine runs."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Stall", "Stall\nStops the engine; the key stays where it is."),
    ("veh.Sound", "Engine sound\nEach firing the ECU's spark makes, heard through a generic exhaust; plays at 1x only."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4d (the key input; eec-v.md §3.7)
    ("key.Transponder", "Transponder\nThe key's answer to the immobiliser. Valid lays the strategy's PATS route; else it decides."),
    ("transponder.Valid", "Valid key\nA key paired with this ECU: the strategy's PATS route is laid, so it runs."),
    ("transponder.Valid.switch", "Valid key\nThis calibration's immobiliser is switched off, as in a tune: the strategy does not check the key."),
    ("transponder.Valid.state", "Valid key\nThe strategy's key-accepted state is held in its memory: it does not check the key."),
    ("transponder.Valid.module", "Valid key\nThe immobiliser on the bus accepts the key: the strategy's own code authorises the start."),
    ("transponder.None.module", "No transponder\nThe immobiliser on the bus has no key to accept: the strategy immobilises the engine."),
    ("transponder.Wrong.module", "Wrong key\nThe immobiliser on the bus refuses the key: the strategy immobilises the engine."),
    ("transponder.None", "No transponder\nNo answer from the key: no route is laid and the strategy immobilises itself."),
    ("transponder.Wrong", "Wrong key\nA key not paired with this ECU: no route is laid and the strategy immobilises itself."),
    // emulator/ui/src/panels/engine.rs
    ("veh.mode", "Engine state\nOff, Stalled, Cranking or Running, and for how long."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.4 (CRANK / UNDERSPEED / RUN)
    ("ecu.Cranking", "Cranking\nThe ECU's crank mode: the engine turns on the starter."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.4 (re-entered when a running engine stumbles); 05-hardware-io/engine-sim-a9l.md §1.5
    ("ecu.Underspeed", "Underspeed\nThe ECU's low-RPM mode: set while cranking and whenever the engine falls below its underspeed RPM."),
    // 05-hardware-io/engine-sim-a9l.md §2 (cylinder 1 from the PIP)
    ("ecu.Synced", "Synced\nThe ECU has found cylinder 1 and knows the engine's position."),
    // 00-index/GLOSSARY.md (SEFI / SFI); 09-calibrations/GUFB/ledger.toml (ram.fuel_in_sync)
    ("ecu.Sequential", "Sequential fuel\nThe ECU fires each injector in turn, timed to its cylinder."),
    // 00-index/GLOSSARY.md (Closed loop)
    ("ecu.Closed loop", "Closed loop\nFuel trimmed by the exhaust oxygen sensors."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md D15, V4e (io-timing.md §2.10)
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4h, D16 (definitions/connectors/)
    ("tab.Pinout", "Pinout\nThe ECU's connector as you would probe it: each pin, what is on it and its state now."),
    ("pinout.Face", "Connector face\nThe connector's pins in rows, from its definitions file; its layout's label follows."),
    ("pinout.Unplaced", "Signals on no pin\nThe strategy's signals placed on no connector pin, with their state now."),
    ("conn.kapwr", "Keep-alive power\nThe battery feed that keeps the keep-alive memory while the key is off."),
    ("conn.vpwr", "Switched power\nThe ECU's supply with the key on."),
    ("conn.vref", "Reference voltage\nThe regulated 5 V the ECU feeds its sensors."),
    ("conn.ground", "Ground\nA power, signal or case ground."),
    ("conn.harness", "Harness pin\nThe wiring uses this pin, but no ECU signal is traced to it: a return, a supply, a bus or a coil."),
    ("conn.unmapped", "Unmapped pin\nNo signal of this strategy is known on this pin."),
    ("ecu.HLOS", "Limp-home (HLOS)\nThe DUCE's countdown ran out: it drives idle air and the injectors itself."),
    // 00-index/GLOSSARY.md (PIP); 05-hardware-io/engine-sim-a9l.md §1
    ("veh.PIP", "Profile ignition pickup\nThe crank position pulse; here a generator at this engine speed."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Throttle", "Throttle\nPedal position."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Gear", "Gear\nN neutral, 1-5; on an automatic, the lever (P, R, N, D and the rest)."),
    // emulator/ui/src/panels/engine.rs; docs/plans/automatics.md §2
    ("veh.Lock-up", "Converter lock-up\nHow far the converter clutch is applied; at 100 % engine and turbine turn together."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Clutch", "Clutch engagement"),
    // emulator/ui/src/panels/engine.rs; 00-index/GLOSSARY.md (BOO)
    ("veh.Brake", "Brake\nPedal pressure."),
    // emulator/ui/src/panels/engine.rs
    ("switch.Dyno", "Dyno\nHolds the engine at the RPM and the rollers at the speed set below."),
    // emulator/ui/src/panels/engine.rs; docs/plans/automatics.md §2
    ("switch.Rollers hold", "Rollers hold\nAn automatic on the rollers: the road speed held at the speed set below, the engine free."),
    // emulator/src/trans_connector.rs; docs/plans/automatics.md §6
    ("switch.Gearbox unplugged", "Gearbox unplugged\nThe plug at the gearbox is off: no current in its solenoids, no signal from its sensors."),
    ("switch.Runner solenoid held open", "Runner solenoid held open\nThe runner solenoid stays open and feeds the actuator vacuum whatever the ECU asks. Swaps do this."),
    ("switch.Runner vacuum hose off", "Runner vacuum hose off\nThe runner actuator's hose is off. No vacuum reaches it; its spring holds the runners at rest."),
    // 05-hardware-io/engine-sim-a9l.md §2 (narrow signature PIP marks cylinder 1)
    ("switch.Signature PIP", "Signature PIP\nOne narrow PIP pulse per engine cycle marks cylinder 1."),
    // emulator/ui/src/panels/engine.rs
    ("veh.RPM", "Engine speed the dyno holds"),
    // emulator/ui/src/panels/engine.rs
    ("veh.Rollers", "Roller speed\nRoad speed the dyno holds."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Ambient", "Ambient temperature\nOutside air; the engine warms from it."),
    // emulator/src/engine.rs (warmup_rate: the thermal model's time, warm-up and cool-down)
    ("veh.Warm-up", "Warm-up rate\nHow many times faster than real time the engine warms and cools."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Cold", "Cold\nPuts coolant and intake air back to ambient."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Hot", "Hot\nCoolant to running temperature, intake air above ambient."),
    // 05-hardware-io/edis.md; 00-index/GLOSSARY.md (TFI, EDIS)
    ("veh.Ignition", "Ignition system\nThe ignition the engine has."),
    // 05-hardware-io/edis.md (the ignition by strategy)
    ("ign.Auto", "Auto\nThe ignition the strategy is built for."),
    // 00-index/GLOSSARY.md (TFI / TFI-IV)
    ("ign.TFI", "Thick film ignition\nDistributor ignition: PIP to the ECU, SPOUT back."),
    // 00-index/GLOSSARY.md (EDIS); 05-hardware-io/edis.md
    ("ign.EDIS-4", "Electronic distributorless ignition, 4 cylinders\nWasted spark coil packs, timed by SAW."),
    // 00-index/GLOSSARY.md (EDIS); 05-hardware-io/edis.md
    ("ign.EDIS-6", "Electronic distributorless ignition, 6 cylinders\nWasted spark coil packs, timed by SAW."),
    // 00-index/GLOSSARY.md (EDIS); 05-hardware-io/edis.md
    ("ign.EDIS-8", "Electronic distributorless ignition, 8 cylinders\nWasted spark coil packs, timed by SAW."),
    // 00-index/GLOSSARY.md (SPOUT); 05-hardware-io/tables.md §4.1
    ("switch.SPOUT disconnected", "Spark output open\nThe SPOUT line from the ECU to the TFI is cut."),
    // 00-index/GLOSSARY.md (SAW); 05-hardware-io/edis.md §3.4 (missing SAW)
    ("switch.SAW disconnected", "Spark angle word open\nThe SAW line from the ECU to the EDIS is cut."),
    // emulator/docs/plans/boost-model.md D10 (the wastegate fault)
    ("switch.Wastegate stuck shut", "Wastegate stuck shut\nThe wastegate cannot open, so the turbo boosts on its turbine alone."),
    // emulator/docs/plans/boost-model.md D10 (the MAP fault)
    ("switch.MAP sensor unplugged", "MAP sensor unplugged\nThe manifold pressure sensor sends no signal."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4c (the cam line)
    ("switch.Cam open", "Cam open\nThe camshaft sensor sends no signal."),
    ("switch.A/C", "A/C\nThe driver asks for air conditioning. The ECU sees the request on its switch input."),
    ("switch.Steering", "Steering\nThe driver turns the wheel against a load. The pump loads the engine and its pressure switch closes."),
    ("switch.O/D cancel", "Overdrive cancel button\nThe button on an automatic's selector, held pressed. Each press turns overdrive off or back on."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md D15 (the HLOS count writes dropped)
    ("switch.HLOS writes stopped", "HLOS writes stopped\nThe DUCE ignores the ECU's countdown writes, so it falls into limp-home."),
    // 05-hardware-io/edis.md (coil packs)
    ("switch.Coil open", "Coil open\nThe coil's primary circuit is open, so it never fires."),
    // emulator/ui/src/panels/engine.rs
    ("veh.Engine", "The emulated engine's own values"),
    // 00-index/GLOSSARY.md (ECA / EEC / ECU / PCM)
    ("veh.ECU", "Engine control unit\nThe values in the ECU's RAM."),
    // 05-hardware-io/engine-sim-a9l.md §1
    ("readout.RPM", "Engine speed\nRevolutions per minute."),
    // 00-index/GLOSSARY.md (VSS)
    ("readout.Speed", "Road speed"),
    // 00-index/GLOSSARY.md (ECT)
    ("readout.ECT", "Engine coolant temperature"),
    // 00-index/GLOSSARY.md (ACT / IAT)
    ("readout.ACT", "Air charge temperature\nIntake air temperature."),
    // 00-index/GLOSSARY.md (MAF); 05-hardware-io/engine-sim-a9l.md §6.2
    ("readout.MAF", "Mass air flow\nAir into the engine; the ECU's value in its own counts."),
    // 00-index/GLOSSARY.md (MAP)
    ("readout.MAP", "Manifold absolute pressure"),
    // 09-calibrations/GUFB/ledger.toml (ram.lambse1, table.ol_lambda); emulator/src/engine.rs (lambda per bank, bank 1 first)
    ("readout.λ 1/2", "Lambda, bank 1 / bank 2\nAir-fuel ratio over stoichiometric; the ECU column is its target."),
    // 09-calibrations/GUFB/ledger.toml (ram.saftot)
    ("readout.Spark", "Spark advance\nDegrees before top dead centre."),
    // 09-calibrations/GUFB/ledger.toml (ram.pw_total)
    ("readout.Injector PW", "Injector pulse width\nHow long each injector is held open."),
    // emulator/src/engine.rs (EngineOutputs::inj_duty)
    // emulator/src/engine.rs (EngineOutputs::inj_pw_ms; EEC-V build plan V4b)
    ("readout.Pulse widths", "Injector pulse widths\nEach injector's latest pulse, ms, in injector order."),
    ("readout.Injector duty", "Injector duty\nThe busiest injector's open share of the engine cycle."),
    // 05-hardware-io/engine-sim-a9l.md §6.4 (VPWR, battery)
    ("readout.Battery", "Battery voltage"),
    // 05-hardware-io/engine-sim-a9l.md §6.5 (BP)
    ("readout.Baro", "Barometric pressure"),
    ("readout.Ratios learned", "Gear ratios learned\nThe forward gears whose road-speed-to-turbine ratio the ECU has learned from steady driving."),
    ("readout.Ratio factor", "Ratio factor\nThe road-speed-to-turbine factor the ECU adopted from its learned ratios; kept: held in KAM."),
    // 05-hardware-io/engine-sim-a9l.md
    ("readout.Torque", "Engine torque"),
    // 05-hardware-io/engine-sim-a9l.md
    ("readout.Fuel", "Fuel flow"),
    // 00-index/GLOSSARY.md (HEGO / HO2S)
    ("readout.EGO", "Exhaust gas oxygen sensors\nEach bank's sensor voltage."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4g (the downstream sensors' model)
    ("readout.λ 3/4", "Lambda after the catalyst, bank 1 / bank 2\nThe exhaust's, slowed by the catalyst's oxygen storage."),
    ("readout.EGO 3/4", "Downstream oxygen sensors\nEach bank's sensor after the catalyst, volts."),
    ("readout.EGR position", "EGR position\nThe EGR feedback input the plant drives, counts: closed, rising as the valve opens."),
    ("readout.Gear", "Gear\nThe gear the vehicle is in; N is neutral. On an automatic, the gear and the lever."),
    ("readout.Turbine speed", "Turbine speed\nThe torque converter's output, rpm; below the engine while the converter slips."),
    ("readout.Lock-up", "Converter lock-up\nHow far the converter clutch is applied; at 100 % engine and turbine turn together."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (ISC-BPA, 160 Hz duty)
    ("readout.ISC duty", "Idle speed control duty\nThe bypass air valve's duty cycle."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (EVR)
    ("readout.EGR duty", "EGR duty\nThe duty on the electronic vacuum regulator (EVR) that opens the EGR valve."),
    // 05-hardware-io/engine-sim-a9l.md
    ("readout.Thermostat", "Thermostat opening"),
    // emulator/docs/plans/boost-model.md (D12, D13); emulator/src/engine.rs (BoostOut)
    ("readout.Boost", "Boost\nManifold pressure above ambient; negative is vacuum."),
    ("readout.Blower speed", "Blower speed\nThe supercharger's belt-driven rotor speed."),
    ("readout.Bypass", "Blower bypass\nHow far the valve from the blower's outlet to its inlet is open."),
    ("readout.Turbo speed", "Turbocharger speed\nThe turbo shaft's speed, in thousands of rpm."),
    ("readout.Wastegate", "Wastegate\nHow far the valve that lets exhaust past the turbine is open."),
    ("readout.Charge temp", "Charge-air temperature\nAir into the cylinders, after the intercooler."),
    ("readout.Boost solenoid", "Boost solenoid duty\nThe output that vents the supercharger bypass or bleeds the wastegate."),
    // 00-index/GLOSSARY.md (TFI, EDIS)
    ("readout.Ignition", "Ignition system in use"),
    // 05-hardware-io/edis.md §3 (SAW width to advance); 00-index/GLOSSARY.md (SPOUT)
    ("readout.Spark output", "Spark command the ignition reads\nSAW width and its advance for EDIS; SPOUT for TFI."),
    // 05-hardware-io/edis.md §3.4 (LOS: 10° timing)
    ("readout.Ignition state", "Ignition faults\nNo sync, LOS (limp-home timing, 10° BTDC), bad SAW reads, multi-spark, misfires."),
    // 05-hardware-io/edis.md
    ("readout.Coil firings", "Sparks fired, per coil"),
    // ------------------------------------------------------------------ routines
    // emulator/ui/src/routines.rs
    ("routine.Built-in", "Built-in routines\nThey come with the emulator; Save as keeps an edited copy."),
    // emulator/ui/src/routines.rs
    ("routine.Saved", "Saved routines\nYour own."),
    // emulator/ui/src/routines.rs
    ("routine.Run", "Run\nRuns the routine in the editor."),
    // emulator/ui/src/routines.rs
    ("routine.Stop", "Stop\nEnds the routine now."),
    // emulator/ui/src/routines.rs
    ("routine.Save", "Save\nSaves the routine."),
    // emulator/ui/src/routines.rs
    ("routine.Save as", "Save as\nSaves a copy under the name in the editor."),
    // emulator/ui/src/routines.rs
    ("routine.New", "New\nA new routine from the template."),
    // emulator/ui/src/routines.rs
    ("routine.Revert", "Revert\nDiscards the edits."),
    // emulator/ui/src/routines.rs
    ("routine.Delete", "Delete\nDeletes the saved routine."),
    // emulator/ui/src/routines.rs
    ("routine.status", "Steps, and Engine when it drives the engine"),
    // emulator/ui/src/routines.rs
    ("routine.result", "Checks passed and failed, and the step"),
    // emulator/ui/src/routines.rs
    ("routine.log", "Time, script line, result and message"),
    // ---------------------------------------------------------------- instruments
    // emulator/ui/src/instruments.rs
    ("ins.Dashboard", "Dashboard\nDials and lamps from the engine and the ECU."),
    // 00-index/GLOSSARY.md (Table (cal))
    ("ins.Tables", "Tables\nThe calibration's 2-D maps, with the cell in use."),
    // 00-index/GLOSSARY.md (Function (cal))
    ("ins.Curves", "Curves\nThe calibration's 1-D functions, with the point in use."),
    // 00-index/GLOSSARY.md (MIL)
    ("lamp.CHECK ENGINE", "Check engine\nThe malfunction indicator lamp: the dashboard lamp the ECU lights to report a fault."),
    // 00-index/GLOSSARY.md (Closed loop)
    ("lamp.CLOSED LOOP", "Closed loop\nFuel trimmed by the exhaust oxygen sensors."),
    // 00-index/GLOSSARY.md (SEFI / SFI)
    ("lamp.SEQUENTIAL", "Sequential fuel\nEach injector fired in turn, timed to its cylinder."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.4
    ("lamp.CRANKING", "Cranking\nThe ECU's crank mode."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.4 (re-entered when a running engine stumbles); 05-hardware-io/engine-sim-a9l.md §1.5
    ("lamp.UNDERSPEED", "Underspeed\nThe ECU's low-RPM mode: set while cranking and whenever the engine falls below its underspeed RPM."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.4
    ("lamp.RUN", "Run\nThe ECU's run mode."),
    // 05-hardware-io/engine-sim-a9l.md
    ("lamp.STALLED", "Stalled\nThe emulated engine stopped by itself."),
    // 05-hardware-io/edis.md §3.4 (LOS); 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SPOUT, LOS)
    ("lamp.IGN LOS", "Ignition limp-home (LOS)\nNo valid spark command: the ignition fires at 10° BTDC."),
    // 00-index/GLOSSARY.md (STI / STO)
    ("lamp.SELF-TEST", "Self-test\nThe self-test input is grounded."),
    // emulator/ui/src/panels/engine.rs
    ("lamp.DYNO", "Dyno\nThe dyno holds RPM and road speed."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4e (the DUCE's HLOS state)
    ("lamp.HLOS", "Limp-home\nThe ECU stopped servicing the DUCE, which now runs idle air and fuel."),
    // ------------------------------------------------------------------- phase strip
    // emulator/src/phase.rs (read, step 1: no VPWR)
    ("phase.Unpowered", "Unpowered\nThe ECU has no VPWR; nothing runs."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Putmr against TKYON2, then the start ECT samples)
    ("phase.Power-up", "Power-up\nThe first moments after power-up, before the ECU samples its start coolant temperature."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Update_fpump: the pump on while Tslpip is under its timeout)
    ("phase.Prime", "Fuel pump prime\nThe pump runs for a set time after power-up, before any PIP."),
    // emulator/src/phase.rs (read, step 5: cranking with no PIP within Vpiptm)
    ("phase.Key-on", "Key on, engine off\nThe ECU waits in crank mode with no PIP coming."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Crank mode, crank fuelling)
    ("phase.Crank", "Crank\nThe starter turns the engine and the ECU fuels it from its crank tables."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Clear flood: cranking with Wot set, no fuel)
    ("phase.Clear flood", "Clear flood\nCranking at wide-open throttle: the injectors stay off to clear a flooded engine."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Underspeed: Undsp below 200 RPM, cleared above 300)
    ("phase.Underspeed", "Underspeed\nThe engine turns below its run speed after the crank, on underspeed fuel and spark."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Stall: Tslpip past the PIP timeout)
    ("phase.Stalling", "Stalling\nNo PIP within the ECU's PIP timeout: the engine has stopped turning."),
    // emulator/docs/plans/ignition-switch.md §1.2 (After-start enrichment, Fn018 of Atmr1)
    ("phase.After-start", "After-start enrichment\nExtra fuel after the start, tapering off as Atmr1 counts up."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Warm EGO latch, Check_Timers bands)
    ("phase.Warm-up", "Warm-up\nOpen loop until the warm-up timers and the EGO switch count are met."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: the first test that fails opens the loop)
    ("phase.Open loop", "Open loop\nFuel from the tables alone, with no oxygen-sensor trim."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry, Clflg)
    ("phase.Closed loop", "Closed loop\nFuel trimmed by the exhaust oxygen sensors."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Self-test: VIP_flags No_start)
    ("phase.KOEO", "Self-test, key on engine off\nThe ECU runs its key-on, engine-off self-test."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Self-test: VIP_flags Self_test)
    ("phase.KOER", "Self-test, engine running\nThe ECU runs its engine-running self-test."),
    // emulator/src/phase.rs (read, step 2: the engine's mode with no phase profile)
    ("phase.Running", "Running\nThe engine turns on its own."),
    // emulator/src/phase.rs (PhaseSource::Plant, PhaseSource::PowerOnly)
    ("phase.Estimated", "Estimated\nFrom the engine and the power, not the ECU's RAM: this strategy has no phase map."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Region: APT -1, 0, 1)
    ("region.Idle", "Closed throttle\nThe ECU sees the throttle closed: idle or deceleration."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Region: APT 0)
    ("region.Part", "Part throttle\nThe ECU sees the throttle between closed and wide open."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Region: APT 1)
    ("region.WOT", "Wide-open throttle\nThe ECU sees the throttle fully open."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Failure modes, Fmem_flags)
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4d ([profile.pats] immobilised)
    ("lamp.PATS", "PATS\nThe immobiliser: lit while the strategy's immobilised flag is set (no fuel or spark)."),
    // emulator/docs/plans/evidence/eec-v/build-plan.md V4f (research/05-hardware-io/boards/eec-v/stored-codes-v4r.md)
    ("codes.Stored", "Stored codes\nThe codes the ECU keeps in its memory now, read from RAM through its code table."),
    ("badge.FMEM", "Failure mode effects management\nThe ECU's failure-mode flags in hex. Each set bit's meaning is listed below."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Key-off: Kam_error after the KAM checks)
    ("badge.KAM", "KAM error\nThe keep-alive memory failed its check at power-up."),
    // emulator/docs/plans/ignition-switch.md §1.2 (OBD warm-up cycle, Warm_up)
    ("badge.Warm-up cycle", "Warm-up cycle counted\nThe engine warmed from cold since power-up, and the ECU counted it."),
    // emulator/src/engine.rs (starter_overrun: Start held over a second after the engine runs)
    ("badge.Starter overrun", "Starter overrun\nStart held more than a second after the engine runs."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Fuel pump prime)
    ("detail.Prime", "Prime time left\nSeconds of the fuel pump prime left."),
    // emulator/docs/plans/ignition-switch.md §1.2 (After-start enrichment ends where Fn018 reaches a zero row)
    ("detail.After-start", "After-start time left\nSeconds of after-start enrichment left."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Run timers, Check_Timers bands)
    ("detail.Atmr1", "Atmr1\nSeconds since the crank ended, against what this phase needs."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Run timers: Atmr2 runs once the coolant is warm)
    ("detail.Atmr2", "Atmr2\nSeconds since the coolant warmed up, against what the warm-up band needs."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Warm EGO latch, Egosss against EGOCL1)
    ("detail.EGO", "EGO switches\nRich-lean switches of the oxygen sensor, against the count closed loop needs."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry, Chkair; restarts with Atmr1)
    ("detail.Chkair", "Air check\nOn once the thermactor air timer lets the loop close."),
    // 05-hardware-io/a9l-tables-and-idle.md §6.5 (Iscflg)
    ("detail.Iscflg", "Idle speed control mode\nThe ECU's idle air mode flag."),
    // 05-hardware-io/a9l-tables-and-idle.md §6.5 (Iscflg 0)
    ("isc.0", "Idle speed control mode 0\nThe throttle is not closed: no idle speed control."),
    // 05-hardware-io/a9l-tables-and-idle.md §6.5 (Iscflg -1)
    ("isc.-1", "Idle speed control mode -1\nThe idle air is held."),
    // 05-hardware-io/a9l-tables-and-idle.md §6.5 (Iscflg 1)
    ("isc.1", "Idle speed control mode 1\nRPM closed loop, learning into KAM."),
    // 05-hardware-io/a9l-tables-and-idle.md §6.5 (Iscflg 2)
    ("isc.2", "Idle speed control mode 2\nRPM high and steady: the flare after a start, or a closed throttle above idle."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Qclol)
    ("reason.Low load", "Low load\nThe load is outside the closed-loop window."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Qtpclol)
    ("reason.Throttle", "Throttle\nThe throttle is outside the closed-loop window."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Wrmego)
    ("reason.Warm-up", "Warm-up\nThe warm-up timers or the EGO switch count are not met."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Ppctr against Pipnum)
    ("reason.PIPs", "PIP count\nThe PIP counter against the count the closed-loop test needs."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Chkair)
    ("reason.Air", "Air\nThe thermactor air check holds the loop open."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Hspflg)
    ("reason.Limiter", "Limiter\nThe high-speed limiter is on."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Ldflg)
    ("reason.Lugging", "Lugging\nHigh load at low RPM."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: the Ctntmr check at APT)
    ("reason.Closed throttle", "Closed throttle\nThe closed-throttle timer against its limit."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Mfa off)
    ("reason.Economy", "Economy\nThe economy mode holds the loop open."),
    // emulator/docs/plans/ignition-switch.md §1.2 (Closed-loop entry: Hltmr against Ol_time)
    ("reason.High load", "High load\nTime at high load against the open-loop time."),
    // emulator/src/phase.rs (OpenLoopReason::Other)
    ("reason.Other", "Other\nAnother closed-loop test holds the loop open, or the flag waits for the ECU's next pass."),
    // emulator/ui/src/panels/engine.rs
    ("ins.Engine bay", "Engine bay\nCylinders, sensors and parts."),
    // emulator/docs/plans/scan-tool.md §3.3
    ("ins.Scan tool", "Scan tool\nA tool on the strategy's diagnostic links."),
    // research/06-diagnostics/dcl-research/ (the CART link)
    ("scan.DCL", "Data communication link\nThe CART serial link: PIDs, codes and the self-test."),
    // research/06-diagnostics/scan-tool-links.md §1 (SCP, J1850 PWM)
    ("scan.SCP", "Standard Corporate Protocol\nFord's J1850 bus, which OBD-II requests ride."),
    // research/06-diagnostics/technical-notes.md §2 (STI, STO)
    ("scan.Self-test connector", "Self-test connector\nSTI starts a test; the codes flash on STO."),
    ("scan.Self-test", "Self-test\nKOEO and KOER, and the codes they find."),
    ("scan.Run KOEO", "Key on, engine off self-test\nThe test the ECU runs with the engine stopped."),
    ("scan.Run KOER", "Key on, engine running self-test\nThe test the ECU runs with the engine running."),
    ("scan.Cancel", "Cancel\nKeeps the stored codes."),
    // emulator/docs/plans/scan-tool.md §3.3 (Flash codes, owner 2026-11-28)
    ("ins.Flash codes", "Flash codes\nThe self-test output as the lamp flashes it, decoded."),
    // research/05-hardware-io/hsi-sti-sto.md §4.6 (STO pulses)
    ("flash.CHECK ENGINE", "CHECK ENGINE\nThe self-test output line, lit as it flashes."),
    ("flash.Counting", "Pulses of the digit being flashed"),
    ("flash.Run KOEO", "Key on, engine off self-test\nKey cycle, STI grounded, codes read."),
    ("flash.Run KOER", "Key on, engine running self-test\nSTI grounded with the engine running, codes read."),
    // emulator/docs/plans/scan-tool.md §3.3
    ("scan.Live data", "Live data\nThe values the ECU reports."),
    ("scan.Codes", "Trouble codes\nStored and pending codes, with their descriptions."),
    ("scan.Frames", "Frames\nThe last frames on the link."),
    ("scan.Raw", "Raw request\nA request written in hex."),
    ("scan.Connect", "Connect\nPlug the tool into the link."),
    ("scan.Disconnect", "Disconnect\nUnplug the tool."),
    ("scan.Read", "Read\nEvery value once."),
    ("scan.Stream", "Stream\nThe values, round and round until Stop."),
    ("scan.Stop", "Stop\nEnds the request under way."),
    // SAE J1979 APR2002 services $03 and $07
    ("scan.Stored", "Stored codes\nConfirmed faults."),
    ("scan.Pending", "Pending codes\nFaults seen in this or the last drive, before they are stored."),
    // SAE J1979 APR2002 services $04 and $02
    ("scan.Clear", "Clear codes\nThe ECU erases its stored codes."),
    ("scan.Freeze frame", "Freeze frame\nThe values kept when a code was stored."),
    // emulator/docs/plans/scan-tool.md §3.3
    ("scan.Send", "Send\nThe request in the field."),
    // SAE J1979 APR2002 Table 11 (functional request to 0x6A)
    ("scan.Functional", "Functional\nTo a function address, as OBD-II requests go."),
    ("scan.Physical", "Physical\nTo a node address."),
    ("bay.Cylinder", "Cylinder"),
    ("bay.Radiator", "Radiator"),
    ("bay.Thermostat", "Thermostat"),
    ("bay.Coolant sensor", "Coolant temperature sensor"),
    ("bay.Air filter", "Air filter"),
    ("bay.Intake air sensor", "Intake air temperature sensor"),
    ("bay.Mass air flow", "Mass air flow sensor"),
    ("bay.Throttle", "Throttle"),
    ("bay.Idle valve", "Idle air valve"),
    ("bay.MAP sensor", "Manifold pressure sensor"),
    ("bay.Crank sensor", "Crank position sensor"),
    ("bay.Cam sensor", "Cam position sensor"),
    ("bay.Intake runners", "Intake runners\nThe switched runners in the intake, moved by the ECU."),
    ("bay.A/C compressor", "A/C compressor\nDriven by the engine while its clutch is engaged."),
    ("bay.A/C pressure switch", "A/C pressure switch\nCloses when the refrigerant pressure is high."),
    ("bay.EDIS", "Electronic distributorless ignition"),
    ("bay.Distributor", "Distributor"),
    ("bay.Coil", "Ignition coil"),
    ("bay.EGR valve", "EGR valve"),
    ("bay.Boost valve", "Boost control valve"),
    ("bay.Exhaust oxygen", "Exhaust oxygen sensor"),
    ("bay.Battery", "Battery"),
    ("bay.ECU", "ECU"),
    ("dash.GEAR", "Gear\nThe gear engaged: P, R, N or its number. Under it, clutch or lock-up while it slips."),
    // 09-calibrations/GUFB/ledger.toml (ram.pw_total)
    ("dash.Injector PW", "Injector pulse width\nThe ECU's injector on-time."),
    // 00-index/GLOSSARY.md (MAF); 09-calibrations/GUFB/ledger.toml (ram.maf)
    ("dash.MAF", "Mass air flow\nThe ECU's air flow value."),
    // 09-calibrations/GUFB/ledger.toml (ram.lambse1, scalar.stoich)
    ("dash.Target AFR", "Target air-fuel ratio\nThe ECU's lambda target times stoichiometric."),
    // 00-index/GLOSSARY.md (ACT / IAT)
    ("dash.ACT", "Air charge temperature\nThe ECU's intake air temperature."),
    // emulator/ui/src/instruments.rs (the tachometer)
    ("dial.RPM × 1000", "Tachometer\nEngine speed, thousands of revolutions per minute."),
    // emulator/ui/src/instruments.rs (the speedometer)
    ("dial.mph", "Speedometer\nRoad speed, miles per hour."),
    // emulator/ui/src/instruments.rs (the speedometer)
    ("dial.km/h", "Speedometer\nRoad speed, kilometres per hour."),
    // 00-index/GLOSSARY.md (ECT)
    ("dial.ECT °F", "Engine coolant temperature"),
    // 00-index/GLOSSARY.md (ECT)
    ("dial.ECT °C", "Engine coolant temperature"),
    // 05-hardware-io/engine-sim-a9l.md §6.4
    ("dial.Battery V", "Battery voltage"),
    // 09-calibrations/GUFB/ledger.toml (table.ol_lambda: A/F = 14.64 x λ)
    ("dial.AFR", "Air-fuel ratio\nThe engine's, by mass. Blue rich, green within 3 % of stoichiometric, red lean."),
    // 09-calibrations/GUFB/ledger.toml (ram.saftot)
    ("dial.Spark °BTDC", "Spark advance\nDegrees before top dead centre: the ECU's, then the one fired."),
    // 09-calibrations/GUFB/ledger.toml (ram.load)
    ("dial.Load %", "Engine load\nThe ECU's load value."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (ISC-BPA)
    ("dial.ISC %", "Idle speed control\nThe bypass air valve's duty."),
    // emulator/docs/plans/boost-model.md B5 ([readings] map)
    ("dial.MAP kPa", "Manifold absolute pressure\nThe ECU's own reading, kPa: above baro is boost."),
    // emulator/docs/plans/boost-model.md B5 ([readings] map)
    ("dial.MAP inHg", "Manifold absolute pressure\nThe ECU's own reading, inHg: above baro is boost."),
    // emulator/docs/plans/boost-model.md B5 ([readings] boost_duty)
    ("dash.Boost solenoid", "Boost solenoid duty\nThe ECU's duty on its boost control solenoid."),
    // emulator/src/engine.rs (EngineOutputs::inj_duty)
    ("dash.Injector duty", "Injector duty\nThe busiest injector's open share of the engine cycle. Near 100 % it is static."),
    // 00-index/GLOSSARY.md (Function (cal), Table (cal))
    ("ins.Undefined", "Undefined\nLooked up by the strategy but not in the definition: address and size as read."),
    // emulator/src/tables.rs (the lookup hooks)
    ("ins.No lookup routine", "No lookup routine\nThe strategy's lookup routine is not found, so nothing is read."),
    // emulator/ui/src/instruments.rs
    ("ins.None read", "None read\nNo lookup since reset."),
    // emulator/ui/src/instruments.rs; 00-index/GLOSSARY.md (Table (cal))
    ("ins.found table", "Table not in the definition\nAddress, rows read so far × columns."),
    // emulator/ui/src/instruments.rs; 00-index/GLOSSARY.md (Function (cal))
    ("ins.found curve", "Curve not in the definition\nAddress, and whether it is looked up by byte or word."),
    // emulator/ui/src/instruments.rs
    ("ins.Live", "Live: read in the last second. Idle: not since."),
    // emulator/ui/src/instruments.rs
    ("ins.reads", "How long since the last read, and how many reads"),
    // emulator/ui/src/instruments.rs
    ("ins.addr", "Address in the image"),
    // 00-index/GLOSSARY.md (Table (cal))
    ("ins.size", "Rows × columns"),
    // emulator/ui/src/instruments.rs
    ("ins.unit", "Unit of the cells"),
    // emulator/ui/src/instruments.rs (an undefined table's cells)
    ("ins.u8", "Unsigned byte\nCells as read, 0-255."),
    // 09-calibrations/GUFB/ledger.toml (table.ol_lambda)
    ("ins.λ", "Lambda\nAir-fuel ratio over stoichiometric."),
    // 09-calibrations/GUFB/ledger.toml (table.ol_lambda)
    ("ins.AFR", "Air-fuel ratio\nLambda times stoichiometric."),
    ("ins.Grid", "Grid\nThe table as rows and columns of numbers, each cell coloured by its value."),
    ("ins.3D", "3D\nThe table as a surface: the two axes on the floor, the value as height."),
    ("ins.3D view", "3D surface\nDrag to turn it. The marked point is the ECU's lookup now."),
    ("ins.3D axes", "Axes\nBreakpoints are evenly spaced, as in the grid, whatever their values."),
    ("ins.3D height", "Height\nThe table's value, with its unit: the surface rises where the value does."),
    // emulator/ui/src/instruments.rs
    ("ins.Read with defined size", "Read with the size the definition gives"),
    // emulator/ui/src/instruments.rs
    ("ins.Read with other size", "Read with another column count than the definition gives"),
    // emulator/ui/src/instruments.rs
    ("ins.Read", "Read since reset"),
    // emulator/ui/src/instruments.rs; 00-index/GLOSSARY.md (Function (cal): X to Y)
    ("ins.x axis", "Input: the X the strategy looks up"),
    // emulator/ui/src/instruments.rs; 00-index/GLOSSARY.md (Function (cal))
    ("ins.y axis", "Output: the curve's Y in its unit"),
    // emulator/ui/src/instruments.rs
    ("ins.points", "Breakpoints in the curve"),
    // emulator/ui/src/instruments.rs (the definition's used_when)
    ("ins.used when", "When the strategy uses this table"),
    // emulator/ui/src/instruments.rs
    ("ins.X raw", "Input as read, raw"),
    // emulator/ui/src/instruments.rs
    ("ins.Y raw", "Output, raw"),
    // emulator/src/tables.rs (the lookup hooks)
    ("ins.lookup", "Last lookup\nThe input values the strategy looked up, then the value they give."),
    // emulator/ui/src/instruments.rs
    ("ins.row axis", "Row axis"),
    // emulator/ui/src/instruments.rs
    ("ins.col axis", "Column axis"),
    // emulator/ui/src/instruments.rs
    ("ins.Not read since reset", "Not read since reset\nThe strategy has not looked it up."),
    // emulator/src/details.rs (the lookup details bundle)
    ("ins.Copy details", "Copy details\nCopies what is known about it as text: layout, raw values, calling code, a definition to fill in."),
    // 09-calibrations/GUFB/ledger.toml (relation.lom_blend)
    ("ins.blend", "How this table is blended with another"),
    // 00-index/GLOSSARY.md (Table (cal), Function (cal))
    ("group.Spark", "Spark: advance tables and curves"),
    // 00-index/GLOSSARY.md
    ("group.Fuel", "Fuel: lambda, enrichment and injector tables and curves"),
    // 00-index/GLOSSARY.md (ISC)
    ("group.Air and idle", "Air and idle: air flow and idle speed control"),
    // 00-index/GLOSSARY.md
    ("group.Sensors", "Sensors: transfer curves from counts to units"),
    ("group.Transmission", "Transmission: an automatic gearbox's shift schedules, line pressure and converter clutch"),
    ("group.Diagnostics", "Diagnostics: the limits and timers of the on-board monitors and self-tests"),
    // ------------------------------------------ table and curve axes by name (axis.NAME)
    // 05-hardware-io/a9l-tables-and-idle.md §0.1 (Units: Load = air charge / a full cylinder of standard air)
    ("axis.Load", "Engine load\nAir charge per cylinder over a full cylinder of standard air."),
    // 10-sources/pdfs/GUFB-strategy-book.txt (PERLOAD = percent of peak load); 05-hardware-io/a9l-tables-and-idle.md §3.1
    // (Perload = Load / Peak_load, Peak_load from RPM and BP)
    ("axis.Perload", "Percent of peak load\nLoad as a share of the peak load for this RPM and barometric pressure."),
    // 05-hardware-io/a9l-tables-and-idle.md §1.3 (Atmr1 since crank exit); 05-hardware-io/engine-sim-a9l.md (Atmr3 since Undsp clears)
    ("axis.Time since start", "Time since start\nSeconds the ECU has counted since the engine began to run."),
    // 05-hardware-io/a9l-tables-and-idle.md §1.2 (Tar 0x29E); 05-hardware-io/engine-sim-a9l.md §6.7
    ("axis.Throttle rate (Tar)", TAR),
    // 05-hardware-io/a9l-tables-and-idle.md §6.4 (desired bypass air to the ISC duty)
    ("axis.Unidentified input", "Unidentified input\nAn input to this curve or table whose meaning has not been traced."),
    ("axis.Desired valve air", "Desired valve air\nThe air the ECU wants through the idle valve, around the throttle."),
    ("axis.Desired idle speed", "Desired idle speed\nThe engine speed the ECU aims for at idle."),
    ("axis.Air charge rate", "Air charge rate\nThe air the engine takes in each second, from the airflow per cylinder event and the RPM."),
    ("axis.Bypass air", "Bypass air\nThe air the ECU wants through the idle valve, around the throttle."),
    // 00-index/GLOSSARY.md (MAF); 05-hardware-io/engine-sim-a9l.md §6.2
    ("axis.MAF signal", "Mass air flow signal\nThe MAF sensor's voltage, before the curve turns it into air flow."),
    // 05-hardware-io/engine-sim-a9l.md §6.1 (the thermistor curve's input)
    ("axis.Sensor input", "Sensor input\nThe sensor's A/D reading, before the curve turns it into its unit."),
    // The axes below: 09-calibrations/GUFB/ledger.toml (the function or axis that names each, its
    // x_unit and note) and 05-hardware-io/a9l-definition/trace-1..4.md.
    ("axis.AM", "Air mass\nAir flow into the engine, in lb/min."),
    ("axis.Air mass × KAMRF1", "Air mass, adaptively corrected\nAir flow times the ECU's learned air flow correction."),
    ("axis.Adaptive row", "Adaptive row\nRows 0-7 are load rows; row 8 is the idle row, split by A/C and neutral."),
    // The axes of RUTH's (ATAFF) census definitions (EEC-V V3).
    ("axis.A/D channel 12", "A/D channel 12\nThe ECU's analogue input 12, read raw. What is wired to it is not traced."),
    ("axis.A/D channel 5", "A/D channel 5\nThe ECU's analogue input 5, read raw. What is wired to it is not traced."),
    ("axis.Air per intake event", "Air per intake event\nThe air the ECU computes for each cylinder's intake stroke."),
    ("axis.Barometric pressure", "Barometric pressure\nAmbient air pressure, which corrects fuel and spark for altitude."),
    ("axis.Bias / amplitude", "Bias or amplitude\nA signal's offset or swing that shapes a correction. Its source is not traced."),
    ("axis.Blended start temperature", "Blended start temperature\nA mix of coolant and air temperature at start, used for cold-start fuel."),
    ("axis.Captured RPM", "Captured RPM\nEngine speed held from a recent event, such as the moment the throttle closed."),
    ("axis.Column", "Column\nThe table column the lookup lands on, after the column normaliser."),
    ("axis.Column index", "Column index\nThe table column number the routine picks."),
    ("axis.Dashpot air", "Dashpot air\nExtra idle air added when the throttle closes and then bled off, so the engine does not stall."),
    ("axis.Delay input", "Delay input\nA timer or count that delays a change. Its source is not traced."),
    ("axis.Desired idle RPM", "Desired idle RPM\nThe idle speed the ECU aims for."),
    ("axis.Difference input", "Difference input\nThe difference between two values the ECU compares. Their sources are not traced."),
    ("axis.ECT/ACT blend", "Coolant and air temperature blend\nA weighted mix of coolant and intake air temperature."),
    ("axis.Engine speed (transmission block)", "Engine speed (gearbox control)\nEngine speed as the gearbox control code reads it."),
    ("axis.Engine speed at shift event", "Engine speed at a shift\nEngine speed held when a gear change starts."),
    ("axis.Error input", "Error input\nThe gap between a target and its measured value, which a control loop works to close."),
    ("axis.Idle timer", "Idle timer\nTime the engine has spent at idle."),
    ("axis.Idle-air valve duty", "Idle-air valve duty\nThe share of time the idle-air valve is driven open."),
    ("axis.Index", "Index\nA step number the routine picks. Its source is not traced."),
    ("axis.Lambda", "Lambda\nAir-fuel ratio relative to stoichiometric: 1.0 is stoichiometric, below 1 is rich."),
    ("axis.Limiter index", "Limiter index\nThe step of a limit the ECU applies, such as a speed or torque limit."),
    ("axis.Load relative to the RPM curve", "Load relative to the RPM curve\nEngine load as a share of the load the ECU expects at this engine speed."),
    ("axis.MBT minus spark", "Spark retard from best torque\nHow far the spark is retarded from the advance that gives the most torque."),
    ("axis.Modulation input", "Modulation input\nA signal that modulates an output. Its source is not traced."),
    ("axis.Power-steering input", "Power-steering input\nThe power-steering pressure signal, which raises idle air under steering load."),
    ("axis.Pressure signal", "Pressure signal\nA pressure sensor's reading. Which pressure is not traced."),
    ("axis.RPM / speed ratio", "Engine to road speed ratio\nEngine speed over vehicle speed, which tells the ECU the gear."),
    ("axis.RPM above desired idle", "RPM above idle target\nHow far engine speed is above the idle target."),
    ("axis.RPM above target idle", "RPM above idle target\nHow far engine speed is above the idle target."),
    ("axis.Ratio", "Ratio\nA ratio of two values the ECU computes. Their sources are not traced."),
    ("axis.Relative throttle", "Relative throttle\nThrottle position above the learned closed-throttle position."),
    ("axis.Row", "Row\nThe table row the lookup lands on, after the row normaliser."),
    ("axis.Row index", "Row index\nThe table row number the routine picks."),
    ("axis.Selected constant", "Selected constant\nOne of several calibration constants, picked by a mode or a switch."),
    ("axis.Stoichiometric ratio", "Stoichiometric ratio\nThe air-fuel ratio by mass at which the fuel burns completely: 14.64 for petrol."),
    ("axis.Spark retard from MBT", "Spark retard from best torque\nHow far the spark is retarded from the advance that gives the most torque."),
    ("axis.Speed byte", "Speed\nA speed held as one byte. Whether engine or road speed is not traced."),
    ("axis.Speed ratio (turbine / engine)", "Turbine to engine speed ratio\nTorque converter turbine speed over engine speed: how much the converter slips."),
    ("axis.TP above closed, high byte", "Throttle above closed\nThrottle position above the closed-throttle position, in coarse steps."),
    ("axis.TP air relative to full throttle", "Throttle air relative to full throttle\nThe air the throttle passes as a share of its wide-open flow."),
    ("axis.TP rate", "Throttle rate\nHow fast the throttle position is changing."),
    ("axis.TP-air ratio", "Throttle air ratio\nThe air the throttle passes relative to a reference air flow."),
    ("axis.Temperature", "Temperature\nA temperature input. Which sensor is not traced."),
    ("axis.Temperature blend", "Temperature blend\nA weighted mix of two temperatures."),
    ("axis.Test difference", "Test difference\nThe value a self-test or monitor compares with its limit."),
    ("axis.Thermistor A/D", "Thermistor A/D\nA temperature sensor's raw A/D reading, before the curve turns it into degrees."),
    ("axis.Transmission fluid temperature", "Transmission fluid temperature\nThe automatic gearbox's oil temperature."),
    ("axis.Transmission fluid temperature at start", "Transmission fluid temperature at start\nThe gearbox oil temperature when the engine started."),
    ("axis.Turbine speed", "Turbine speed\nThe torque converter turbine's speed: the gearbox input speed."),
    ("axis.Untraced input", "Untraced input\nAn input the static census has not followed to its source. The entry's note gives the RAM it reads."),
    ("axis.Valve air", "Valve air\nThe air the idle-air valve passes."),
    ("axis.Atmr1", "Time since crank exit\nSeconds since the engine left cranking."),
    // The axes of the BOA strategies' complete definitions (GTAS4, 7af4e252): each named for
    // what the code feeds the table or curve (research/05-hardware-io/boa-definition/fragments/).
    ("axis.Accel fuel peak", "Acceleration fuel peak\nThe largest acceleration fuel amount held while the throttle keeps opening."),
    ("axis.Load band", "Load band\nWhich side of a load threshold the engine is on: the first row below it, the last at or above."),
    ("axis.Lowest RPM above desired idle", "Lowest RPM above desired idle\nThe lowest engine speed since the throttle closed, less the desired idle speed."),
    ("axis.Atmr3", "Time since underspeed\nSeconds since the engine left underspeed."),
    ("axis.Time cranking", "Time cranking\nSeconds the engine has been cranking."),
    ("axis.BP frequency", "Barometric pressure sensor frequency\nThe BP sensor's output frequency, before the curve turns it into pressure."),
    ("axis.Ctntmr", "Closed-throttle neutral time\nSeconds at closed throttle out of gear."),
    ("axis.Closed-throttle neutral time (Ctntmr)", "Closed-throttle neutral time\nSeconds at closed throttle out of gear."),
    ("axis.Prgtmr", "Purge time\nSeconds of canister purge so far."),
    ("axis.Cprgtmr", "Purge ramp time\nSeconds since purge started; purge ramps in over this time."),
    ("axis.Daspot", "Dashpot air\nExtra idle air held after the throttle closes, bled down over time."),
    ("axis.Dashpot air (Daspot / 64)", "Dashpot air\nExtra idle air held after the throttle closes, bled down over time."),
    ("axis.Delpr", "EGR pressure drop\nPressure drop across the EGR orifice, the measure of EGR flow."),
    ("axis.Desired EGR flow", "Desired EGR flow\nThe EGR flow the ECU wants, before it becomes a pressure drop."),
    ("axis.Desired EGR flow (sea level)", "Desired EGR flow at sea level\nThe EGR flow the ECU wants, before it becomes a valve position."),
    ("axis.EGR error", "EGR error\nDesired minus measured EGR: valve position or pressure drop."),
    ("axis.EVP above closed", "EGR valve position above closed\nThe EGR valve position sensor's reading over its closed reading."),
    ("axis.Desired RPM", "Desired RPM\nThe idle speed the ECU is aiming for."),
    ("axis.Desired minus actual RPM", "Desired minus actual RPM\nHow far the engine is below the idle speed it is aiming for."),
    ("axis.RPM error", "RPM error\nThe gap between the idle speed aimed for and the engine speed."),
    ("axis.ECT (ACT-weighted)", "Weighted engine temperature\nCoolant temperature blended with intake air temperature."),
    ("axis.ECT at start (Tcstrt)", "Coolant temperature at start\nCoolant temperature when the engine was started."),
    ("axis.Start ECT (Tcstrt)", "Coolant temperature at start\nCoolant temperature when the engine was started."),
    ("axis.TP above closed", "Throttle above closed\nThe throttle position reading over its closed-throttle reading."),
    ("axis.Tar", TAR),
    ("axis.Vehicle speed", "Vehicle speed\nRoad speed from the vehicle speed sensor."),
    ("axis.|Bias| ÷ amplitude", "Oxygen sensor bias over amplitude\nThe fuel trim's offset as a share of its swing."),
    // The axes below: 09-calibrations/ABAR0/ledger.toml, traced in
    // 05-hardware-io/abar0-definition/trace/p*.md (2026-12-01).
    ("axis.Calculated load value", "Calculated load value\nThe engine load the ECU reports to a scan tool, 100 % at full load."),
    ("axis.Commanded gear code", "Commanded gear\nThe gear the gearbox control commands, as a code: 2 for 1st, 4 for 2nd, 6 for 3rd and 8 for 4th."),
    ("axis.Converter clutch apply command", "Converter clutch apply command\nHow firmly the slip control wants the converter clutch applied, before it becomes a duty."),
    ("axis.Coolant and air temperature at start", "Coolant and air temperature at start\nThe coolant temperature at start, moved towards the air temperature at start by a weight."),
    ("axis.Corrected load", "Corrected load\nThe engine load times the ECU's correction factor: 1.0 is a full cylinder of standard air."),
    ("axis.Downstream HEGO voltage", "Downstream oxygen sensor voltage\nThe reading of the oxygen sensor after the catalyst, filtered, in volts."),
    ("axis.EGR share of the charge", "EGR share of the charge\nThe recirculated exhaust as a percentage of the gas the cylinders take in."),
    ("axis.EGR valve pressure drop", "EGR valve pressure drop\nManifold vacuum plus the inferred exhaust back pressure: the pressure across the EGR valve."),
    ("axis.Expected turbine speed", "Expected turbine speed\nThe turbine speed the commanded gear gives at the present road speed."),
    ("axis.Held RPM above desired idle", "Held RPM above idle target\nEngine speed held from when the throttle closed, following it only downward, less the idle target."),
    ("axis.In-gear RPM above desired idle", "In-gear RPM above idle target\nThe engine speed the gearbox output turns the engine at in the current gear, less the idle target."),
    ("axis.Kept adaptive word", "Kept adaptive word\nA learned correction the ECU keeps in its keep-alive memory, one for each bank of cylinders."),
    ("axis.Line pressure demand", "Line pressure demand\nThe line pressure the gearbox control asks for at the present gear and load."),
    ("axis.Lowest air temperature since power-up", "Lowest intake air temperature\nThe coldest intake air temperature the ECU has read since it was switched on."),
    ("axis.Modulation phase", "Modulation phase\nWhere a test modulation of the mixture is within its half cycle, 0 to 180 degrees."),
    ("axis.Output shaft speed", "Output shaft speed\nThe automatic gearbox's output shaft speed, which road speed gives through the final drive."),
    ("axis.Purge time", "Purge time\nTime the canister purge has been on, counted only while it is on."),
    ("axis.Road acceleration, filtered", "Road acceleration\nHow fast the road speed is rising or falling, smoothed; negative while the car slows."),
    ("axis.Selector range code", "Selector range code\nThe selector position as a code: 2 for 1, 4 for 2, 8 for D, 10 for N, 12 for R, 14 for P."),
    ("axis.Shift progress", "Shift progress\nHow far a gear change has gone: the time into the shift over the time a shift takes."),
    ("axis.Spark limit timer", "Spark limit timer\nA count of seconds that limits an added spark advance after the engine has started."),
    ("axis.Throttle position word", "Throttle position\nThe throttle opening as the ECU holds it for the gearbox and air calculations."),
    ("axis.Throttle position, high byte", "Throttle position, coarse\nThe throttle opening in coarse steps, the input of the gearbox shift lines."),
    ("axis.Time since leaving underspeed", "Time running\nSeconds since the engine speed rose out of the cranking and stall range."),
    ("axis.Time since the power steering switch closed", "Time since the power steering switch closed\nSeconds since the power steering switch closed; the idle air it adds fades over this time."),
    ("axis.Tip-in time", "Tip-in time\nTime the throttle has been past the tip-in line, counted up then down after it."),
    ("axis.Vehicle speed, slow filter", "Vehicle speed, slow filter\nRoad speed through a slower filter than the main speed reading, two counts per mph."),
    ("axis.Zeroed speed word", "Zeroed speed word\nA word the road speed task clears on every pass, so the curve always reads it as zero."),
    // The axes below: 09-calibrations/{50a1cbf8,CZAW0-e708e5b1,GHAJ0}/ledger.toml (each entry's
    // src and note) and 05-hardware-io/{vet1,t4j1,anti}-definition/trace-*.md.
    ("axis.ACT at start", "Intake air temperature at start\nIntake air temperature when the engine was started."),
    ("axis.ECT at start", "Coolant temperature at start\nCoolant temperature when the engine was started."),
    ("axis.ECT or ACT", "Coolant or intake air temperature\nThe curve is read once with each."),
    ("axis.ECT (ACT-weighted) or ACT", "Weighted engine temperature or intake air temperature\nThe curve is read once with each."),
    ("axis.ECT (ACT-weighted) or ACT at start", "Weighted engine temperature or intake air temperature at start\nThe curve is read once with each."),
    ("axis.Airflow", "Airflow\nAir flow into the engine from the MAF, in the ECU's own units."),
    ("axis.Air term", "Air term\nAn air-charge value that rises with MAF air flow."),
    ("axis.Load term", "Load term\nA load value the air term table is read by, beside the air term."),
    ("axis.Second load", "Second load\nA second engine-load value kept beside load; it rises with load."),
    ("axis.Fuel load", "Fuel load\nThe engine load the fuel and load-flag code uses."),
    ("axis.Load over RPM", "Load over RPM\nLoad divided by a curve of engine speed."),
    ("axis.Boost", "Boost\nThe boost controller's measured value, from the MAP sensor."),
    ("axis.Boost time", "Boost time\nA count that rises while boost is over its limit at full throttle and decays below it."),
    ("axis.MAP frequency", "Manifold pressure sensor frequency\nThe MAP sensor's output frequency, before the curve turns it into pressure."),
    ("axis.Knock count", "Knock count\nHow many knock events the ECU has counted."),
    ("axis.Idle-air demand", "Idle-air demand\nThe air the ECU asks the idle valve to pass."),
    ("axis.Corrected idle-air demand", "Corrected idle-air demand\nThe idle-air demand corrected for barometric pressure."),
    ("axis.Idle-air demand difference", "Idle-air demand difference\nThe gap between two idle-air demand values."),
    ("axis.Decel air", "Decel air\nIdle air held as the engine comes off throttle, decaying over time."),
    ("axis.RPM above idle target", "RPM above idle target\nEngine speed over the idle speed the ECU sums from its temperature terms."),
    ("axis.RPM rate", "RPM rate\nHow fast engine speed is changing; negative when it falls."),
    ("axis.N/V ratio", "Engine to road speed ratio\nEngine speed over road speed, which follows the gear."),
    ("axis.Spark modifier", "Spark modifier\nA value that picks the spark modifier rows; the middle row adds nothing."),
    ("axis.Retard from MBT", "Retard from best-torque spark\nHow far the spark sits behind the spark that gives the most torque."),
    ("axis.Torque ratio", "Torque ratio\nTorque as a share of the torque at best-torque spark."),
    ("axis.PIPs since crank start", "PIPs since crank start\nPIP pulses counted since cranking began."),
    ("axis.Time since crank exit", "Time since crank exit\nSeconds since the engine left cranking."),
    ("axis.Time at high load", "Time at high load\nSeconds the engine has run above a load threshold."),
    ("axis.Time at idle", "Time at idle\nSeconds at idle with low air flow."),
    ("axis.Time stopped warm", "Time stopped warm\nSeconds the engine has been stopped while warm."),
    ("axis.EGO switch interval ratio", "Oxygen sensor switch interval ratio\nThe time between oxygen sensor switches over the time expected."),
    ("axis.EGR valve feedback", "EGR valve feedback\nThe filtered EGR valve position reading."),
    ("axis.Input frequency", "Input frequency\nA frequency the ECU measures from an input's period."),
    ("axis.Low-battery time", "Low-battery time\nSeconds the battery has been low at closed throttle; it counts back down once it recovers."),
    ("axis.Time since idle-air kick", "Time since idle-air kick\nTime since extra idle air was called for, a hot engine being one cause; the extra air fades."),
    ("axis.Analog input 0", "Analog input 0\nThe ECU's first analog input, in A/D counts; the vehicle decides what drives it."),
    ("axis.Inferred BP", "Inferred barometric pressure\nWorked out from the load at full throttle; a set default until then."),
    ("axis.Output 2 on time", "Output 2 on time\nSeconds duty output 2 has been on since the ECU powered up."),
    ("axis.Time since output 2 on", "Time since output 2 on\nTime since duty output 2 last switched on."),
    ("axis.Commanded lambda", "Commanded lambda\nThe air-fuel ratio the ECU asks for, over stoichiometric; 1.0 in closed loop."),
    // RUTH full build (the ATAFF ledger's axes, R2 and the naming pass after R4).
    ("axis.A/C pressure", "A/C pressure\nThe A/C refrigerant pressure as the ECU reads it from its pressure transducer."),
    ("axis.A/C pressure signal", "A/C pressure signal\nThe A/C pressure transducer's A/D reading, before its curve."),
    ("axis.ACT and ECT rise over the kept values", "Temperature rise since shutdown\nHow far intake air and coolant have risen above the values kept at shutdown."),
    ("axis.ACT x weight + ECT", "Weighted ACT plus ECT\nIntake air temperature times a weight, plus coolant temperature, in 2 °F counts."),
    ("axis.Air flow", "Air flow\nAir charge times cylinders times engine speed: the engine's air flow."),
    ("axis.Barometric pressure, scaled", "Barometric pressure, scaled\nThe learned barometric pressure on the scale the EGR flow correction takes."),
    ("axis.Battery voltage", "Battery voltage\nThe supply voltage as the ECU reads it."),
    ("axis.Blended temperature", "Blended start temperature\nThe start-up intake air and coolant temperatures, blended by a calibrated weight."),
    ("axis.Cam timing term", "Cam timing term\nA term written only by the variable cam timing block, which this calibration leaves off."),
    ("axis.Change of idle RPM error", "Change of idle RPM error\nHow far the idle speed error moved since the last pass: the rate term of idle control."),
    ("axis.Compensated pressure command", "Compensated pressure command\nThe transmission line pressure the ECU asks for, after its corrections."),
    ("axis.Crank PIP count", "Crank PIP count\nPIP edges counted while the engine cranks."),
    ("axis.Desired EGR mass", "Desired EGR mass\nThe exhaust gas recirculation flow the ECU wants."),
    ("axis.EGR feedback pressure x 2", "EGR feedback pressure\nThe EGR pressure sensor's filtered reading less its learned offset, doubled."),
    ("axis.EVAP test peak", "EVAP test peak\nThe largest purge flow seen during the evaporative leak test."),
    ("axis.Engine speed at engagement", "Engine speed at engagement\nEngine speed captured when a transmission range engages."),
    ("axis.Engine speed per road speed", "Engine speed per road speed\nEngine RPM over vehicle speed in mph: one value for each gear."),
    ("axis.Engine speed x 4", "Engine speed\nEngine RPM, stored as four counts per RPM."),
    ("axis.Engine-off time accumulator", "Engine-off time\nTime the engine has been off, kept across key cycles; read as minutes."),
    ("axis.Filtered TP above closed", "Filtered TP above closed\nThrottle position above its closed reading, smoothed."),
    ("axis.Filtered torque-model word", "Filtered torque-model value\nA smoothed value from the torque model that sizes an out-of-gear window."),
    ("axis.Fuel level", "Fuel level\nThe filtered fuel level, as a share of the sender's full reading."),
    ("axis.Fuel level (filtered)", "Fuel level\nThe filtered fuel level, as a share of the sender's full reading."),
    ("axis.Fuel level sender ratio", "Fuel level sender ratio\nThe ratio of the two fuel level inputs, corrected for supply voltage."),
    ("axis.Fuel tank pressure A/D word", "Fuel tank pressure signal\nThe fuel tank pressure sensor's A/D reading, before its curve."),
    ("axis.Gear-dependent dashpot input", "Gear-dependent dashpot input\nAn input of the gear-indexed dashpot term, which is flat in this calibration."),
    ("axis.Gear-dependent idle input", "Gear-dependent idle input\nAn input of the gear-indexed idle term. What writes it is not traced."),
    ("axis.Heater current signal", "O2 sensor heater current\nThe sensed current of the oxygen sensor heaters, one heater at a time."),
    ("axis.Idle RPM error", "Idle RPM error\nThe gap between the desired idle speed and the engine speed."),
    ("axis.Inferred ambient temperature", "Inferred ambient temperature\nThe ECU's estimate of outside air temperature, from intake air at start-up."),
    ("axis.Inferred catalyst temperature", "Inferred catalyst temperature\nThe ECU's model of catalyst temperature, from air flow and the start temperatures."),
    ("axis.Inferred exhaust temperature", "Inferred exhaust temperature\nThe ECU's model of exhaust temperature, from air flow and the start temperatures."),
    ("axis.Kept ACT x weight + kept ECT", "Weighted kept ACT plus kept ECT\nThe intake air and coolant temperatures kept at shutdown, weighted and summed."),
    ("axis.Lambda, byte form", "Lambda, byte form\nThe commanded air-fuel ratio as a byte: 128 is stoichiometric, lower is richer."),
    ("axis.Lambda, byte form, or 1.0", "Lambda, byte form, or 1.0\nThe lambda byte, or a fixed 128 (stoichiometric) on some passes of the model."),
    ("axis.Learned torque ratio", "Learned torque ratio\nA torque ratio the ECU learns against its expected torque table."),
    ("axis.Manifold vacuum", "Manifold vacuum\nThe filtered intake manifold vacuum."),
    ("axis.Mean commanded lambda", "Mean commanded lambda\nThe average of the two banks' commanded lambda."),
    ("axis.Measured EGR rate", "Measured EGR rate\nThe EGR rate from the pressure feedback sensor, filtered."),
    ("axis.Minus soak time over time constant", "Soak decay exponent\nEngine-off time over a cooling time constant, negated: the exhaust model's cool-down."),
    ("axis.Net drive term", "Net drive term\nDrive torque through the gear less road load: the shift schedule's acceleration input."),
    ("axis.PIPs since start", "PIPs since start\nPIP edges counted since the engine began to crank."),
    ("axis.Peak purge flow", "Peak purge flow\nThe largest purge flow seen during the evaporative leak test."),
    ("axis.Position between two limits", "Position between two limits\nA value placed between two calibrated limits, 0 to 255; read as an acceleration index."),
    ("axis.Power-steering pressure (filtered)", "Power-steering pressure\nThe filtered pressure sensor reading; unused where a pressure switch is fitted."),
    ("axis.RPM (with rate term)", "RPM with rate term\nEngine speed plus a term for how fast it is changing."),
    ("axis.Scaled vehicle speed", "Scaled vehicle speed\nVehicle speed times a ratio, as the shift schedule uses it."),
    ("axis.Shift word", "Shift word\nA value from the gear ratio that the shift event timing uses."),
    ("axis.Spark retard", "Spark retard\nHow far the spark is retarded from its base value."),
    ("axis.Start ACT", "Start ACT\nIntake air temperature at engine start."),
    ("axis.Start ECT", "Start ECT\nCoolant temperature at engine start."),
    ("axis.Steering pressure term", "Steering pressure term\nA power-steering input set against the idle speed error; unused with a pressure switch."),
    ("axis.Steering pressure, sensor path", "Steering pressure, sensor path\nThe power-steering pressure from the sensor path; unused with a pressure switch."),
    ("axis.TP air relative to wide-open air", "TP air over wide-open air\nThe air the throttle passes, as a share of the wide-open air at this RPM."),
    ("axis.Throttle above its filtered value", "Throttle step\nThrottle position less its smoothed value: the size of a throttle step."),
    ("axis.Throttle rise above its filtered value", "Throttle rise\nThrottle position above its smoothed value, for tip-in transients."),
    ("axis.Time at low supply voltage", "Time at low supply voltage\nSeconds at idle with the supply voltage low; the idle speed rises with it."),
    ("axis.Time at warm idle", "Time at warm idle\nSeconds at a warm, closed-throttle idle."),
    ("axis.Time since A/C engaged", "Time since A/C engaged\nSeconds since the A/C load came on."),
    ("axis.Time since crank (1/8 s)", "Time since crank\nTime since cranking ended, in eighths of a second."),
    ("axis.Time since purge start", "Time since purge start\nTime since canister purge began."),
    ("axis.Time since the command changed", "Time since the command changed\nTime since the intake runner command last changed."),
    ("axis.Time with purge on", "Time with purge on\nSeconds of canister purge."),
    ("axis.Torque path input", "Torque path input\nThe input of a torque curve this calibration never reads; nothing writes it."),
    ("axis.Torque ratio left after spark and cylinder cut", "Torque ratio left after cuts\nThe torque still asked for after spark retard and cylinder cut."),
    ("axis.Torque-limit source", "Torque-limit source\nWhich torque limit is lowest now: engine speed, vehicle speed, tip-in or another."),
    ("axis.VID fuel-grade letter", "VID fuel-grade letter\nThe fuel grade letter in the vehicle ID block, which picks the octane number."),
    ("axis.Vehicle speed, high byte", "Vehicle speed\nVehicle speed, two counts per mph."),
    // ------------------------------------------------------- signals by name (sig.NAME)
    // 05-hardware-io/engine-sim-a9l.md §6.7; 10-sources/pdfs/GUFB-strategy-book.txt (TAR)
    ("sig.TAR", TAR),
    // 05-hardware-io/engine-sim-a9l.md §6.7; 10-sources/pdfs/GUFB-strategy-book.txt (VCAL)
    ("sig.VCAL", "Calibration voltage\nThe reference the MAF and VPWR readings are scaled by."),
    // 00-index/GLOSSARY.md (VPWR); 05-hardware-io/engine-sim-a9l.md §6.4
    ("sig.VPWR", "Vehicle power\nSwitched battery voltage."),
    // 10-sources/pdfs/GUFB-strategy-book.txt (OUTPUT CIRCUIT CHECK); 05-hardware-io/engine-sim-a9l.md §9
    ("sig.OCC", "Output circuit check\nSenses the outputs as they switch, for the self-test."),
    // 10-sources/pdfs/GUFB-strategy-book.txt (VSCCS); 05-hardware-io/boards/eec-iv/schematic-xsk-e7rf-3458.md
    ("sig.SCCS", "Speed control command switches\nThe cruise control buttons, as one voltage."),
    // 00-index/GLOSSARY.md (HEGO); 05-hardware-io/engine-sim-a9l.md §6.6
    ("sig.EGO1", "Exhaust gas oxygen sensor 1\nRich or lean, for closed loop fuel."),
    // 00-index/GLOSSARY.md (HEGO); 05-hardware-io/engine-sim-a9l.md §6.6
    ("sig.EGO2", "Exhaust gas oxygen sensor 2\nRich or lean, for closed loop fuel."),
    // 00-index/GLOSSARY.md (HEGO / HO2S)
    ("sig.PFE", "Pressure feedback EGR sensor\nThe pressure across the EGR orifice, so the ECU can measure EGR flow."),
    ("sig.EGO", "Exhaust gas oxygen sensor\nRich or lean, for closed loop fuel."),
    // 00-index/GLOSSARY.md (HEGO / HO2S)
    ("sig.HEGO", "Heated exhaust gas oxygen sensor\nRich or lean, for closed loop fuel."),
    // 00-index/GLOSSARY.md (MAF); 05-hardware-io/engine-sim-a9l.md §6.2
    ("sig.MAF", "Mass air flow sensor\nVoltage for the air into the engine."),
    // 00-index/GLOSSARY.md (MAP)
    ("sig.MAP", "Manifold absolute pressure sensor"),
    // 00-index/GLOSSARY.md (TPS); 05-hardware-io/engine-sim-a9l.md §6.3
    ("sig.TP", "Throttle position sensor"),
    // 00-index/GLOSSARY.md (TPS)
    ("sig.TPS", "Throttle position sensor"),
    // 00-index/GLOSSARY.md (ECT)
    ("sig.ECT", "Engine coolant temperature sensor"),
    // 00-index/GLOSSARY.md (ACT / IAT)
    ("sig.ACT", "Air charge temperature sensor\nIntake air temperature."),
    // 00-index/GLOSSARY.md (NDS / CES); 05-hardware-io/engine-sim-a9l.md §6.7
    ("sig.NDS", "Neutral drive switch\nNeutral or in gear, with the A/C request, as one voltage."),
    // 00-index/GLOSSARY.md (EVR / EVP / PFE)
    ("sig.EVP", "EGR valve position sensor"),
    // 00-index/GLOSSARY.md (PIP)
    ("sig.PIP", "Profile ignition pickup\nCrank position pulse from the ignition; engine speed and timing."),
    // 10-sources/pdfs/GUFB-strategy-book.txt (KI = knock indicated)
    ("sig.KI", "Knock indicated\nSet when knock is above the noise level."),
    // 00-index/GLOSSARY.md (MAF / MAP: often frequency); 05-hardware-io/engine-sim-a9l.md §6.5
    ("sig.BP", "Barometric pressure sensor\nA frequency signal; about 159 Hz at sea level."),
    // 00-index/GLOSSARY.md (STI / STO)
    ("sig.STI", "Self-test input\nGrounded to start the self-test."),
    // 10-sources/pdfs/GUFB-strategy-book.txt (CID); 05-hardware-io/engine-sim-a9l.md §2
    ("sig.CID", "Cylinder identification\nCamshaft signal that marks cylinder 1."),
    // 00-index/GLOSSARY.md (VSS)
    ("sig.VSS", "Vehicle speed sensor"),
    // 00-index/GLOSSARY.md (IDM)
    ("sig.IDM", "Ignition diagnostic monitor\nCoil primary feedback from the ignition."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SCVAC)
    ("sig.SCVAC", "Speed control vacuum\nSolenoid that applies vacuum to the speed control servo."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (DOL)
    ("sig.DOL", "Data output link\nDigital signal to a trip computer or economy display."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (EVR)
    ("sig.EVR", "Electronic vacuum regulator\nSolenoid that sets the vacuum on the EGR valve by its duty."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (ISC-BPA)
    ("sig.ISC", "Idle speed control\nBypass air valve around the throttle, set by duty."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SCVNT)
    ("sig.SCVNT", "Speed control vent\nSolenoid that traps or vents the speed control servo's vacuum."),
    // 00-index/GLOSSARY.md (MIL, STO); 09-calibrations/GUFB/ledger.toml (signal sto)
    ("sig.MIL", "Malfunction indicator lamp (check engine)\nOften driven with the self-test output (STO)."),
    // 00-index/GLOSSARY.md (STI / STO)
    ("sig.STO", "Self-test output\nSends the trouble codes as pulses; drives the lamp."),
    // emulator/testdata/A9L_lst.txt 6437-647d (LSO bit 6 set clears Accflg, cleared sets it, after the WOT
    // and brake cutout timers); 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (WAC: a normally closed relay)
    ("sig.ACC/WD", "A/C cutout relay\nOn turns the A/C clutch off: at wide open throttle and the other A/C cutouts."),
    // 05-hardware-io/tables.md §4.1 (ACC / ACCS)
    ("sig.ACC", "A/C compressor clutch"),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (WAC)
    ("sig.WAC", "Wide open throttle A/C cutoff\nTurns the A/C off for a while at full throttle."),
    // 05-hardware-io/boa-definition/fragments/pins.notes.md (the BOA strategies' HSO 0: high above an engine speed when calibrated on)
    ("sig.RPM OUT", "Engine speed output\nAn output the ECU switches on above a calibrated engine speed. What it drives is not traced."),
    // 05-hardware-io/boa-definition/fragments/pins.notes.md (A9L's Psps_lvl at the aligned code)
    ("sig.PSPS", "Power steering pressure switch\nCloses when the steering pump works hard, so the ECU can add idle air."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (FP)
    ("sig.FP", "Fuel pump\nRelay that powers the electric fuel pump."),
    // 00-index/GLOSSARY.md (FPM)
    ("sig.FPM", "Fuel pump monitor"),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (CANP)
    ("sig.CANP", "Canister purge\nSolenoid that purges fuel vapour from the carbon canister."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SIL); 05-hardware-io/hsi-koeo-research/ports-sto-path.md
    ("sig.SHIFT", "Shift indicator light\nLamp that tells the driver when to shift gears."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SIL)
    ("sig.SIL", "Shift indicator light\nLamp that tells the driver when to shift gears."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (AM1); 05-hardware-io/tables.md §4.1 (thermactor air)
    ("sig.AM1", "Air management 1\nThermactor air bypass solenoid: off dumps the air, on sends it on."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (AM2)
    ("sig.AM2", "Air management 2\nThermactor air diverter solenoid: upstream or downstream, with AM1 on."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (TAB - Thermactor Air Bypass (AM1))
    ("sig.TAB", "Thermactor air bypass\nSolenoid that dumps the air pump's air or sends it on to the diverter."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (TAD - Thermactor Air Divert (AM2))
    ("sig.TAD", "Thermactor air diverter\nSolenoid that sends the air pump's air upstream or downstream."),
    // 05-hardware-io/hsi-koeo-research/ports-sto-path.md (Fan); 10-sources/pdfs/GUFB-strategy-book.txt (EDF)
    ("sig.FAN", "Cooling fan\nEngine cooling fan output."),
    // 05-hardware-io/hsi-koeo-research/ports-sto-path.md (Hi_fan); 10-sources/pdfs/GUFB-strategy-book.txt (HEDF)
    ("sig.FANHI", "High-speed cooling fan\nThe fan's second speed."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (EDF)
    ("sig.EDF", "Electro-drive fan\nEngine cooling fan."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (HEDF)
    ("sig.HEDF", "High-speed electro-drive fan\nThe cooling fan's second speed."),
    // 05-hardware-io/t4j1-definition/profile-trace.md §4 (HSO 7: Re8.6 running, Re8.5 in KOEO,
    // swapped with DUCE 3, beside the fan on HSO 6; a fan output by that routing, INFERENCE)
    ("sig.FAN2", "Second fan output\nAnother cooling-fan relay output."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (LUS)
    ("sig.LUS", "Lock-up solenoid\nLocks the transmission's torque converter."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SBS)
    ("sig.SBS", "Supercharger boost solenoid"),
    // 05-hardware-io/anti-definition/profile-trace.md §3 (HSO 6: the boost controller's duty
    // 0x02E0, trace-4 §2; the wastegate solenoid INFERENCE)
    ("sig.WGCV", "Wastegate control valve\nSolenoid that bleeds the turbo's wastegate, set by duty cycle."),
    // 10-sources/pdfs/GUFB-strategy-book.txt ch.3 (SPOUT)
    ("sig.SPOUT", "Spark output\nThe spark timing signal to the TFI ignition."),
    // 00-index/GLOSSARY.md (SAW)
    ("sig.SAW", "Spark angle word\nThe advance command to the EDIS ignition, as a pulse width."),
    // 00-index/GLOSSARY.md (BOO)
    ("sig.BOO", "Brake on/off switch"),
    // 00-index/GLOSSARY.md (TCC)
    ("sig.TCC", "Torque converter clutch"),
    // 05-hardware-io/tables.md §4.1 (KS)
    ("sig.KS", "Knock sensor"),
    // 05-hardware-io/edis-native/ANY1.md §8.4 (HSI 4: KOEO 539, A/C on during self-test)
    ("sig.A/C", "A/C request\nHigh while the driver asks for air conditioning."),
    // 05-hardware-io/edis-native/ANY1.md §8.3 (LSO 4, OCC 566)
    ("sig.SS 3-4", "3-4 shift solenoid\nShifts the automatic transmission between third and fourth gear."),
    // 05-hardware-io/a9l-definition/trace-4.md §3 and GUFB's ledger (KTS on time = PIP time + a
    // calibrated part of the period, for a calibrated window length); ANY1.md §8.3 (HSO 4)
    ("sig.KTS", "Knock window pulse\nOpens the knock circuit's listening window after each PIP."),
    // 05-hardware-io/edis-native/ANY1.md §8.6 (HSO 6, bank 1: all of it, bank fire);
    // 05-hardware-io/vet1-definition/profile-trace.md §3 (HSO 0, cylinder 1, sequential)
    ("sig.INJ1", "Injector output 1\nOpens injector 1, or on a bank-fire engine every injector of bank 1."),
    // 05-hardware-io/edis-native/ANY1.md §8.6 (HSO 7, bank 2); vet1-definition/profile-trace.md §3 (HSO 1)
    ("sig.INJ2", "Injector output 2\nOpens injector 2, or on a bank-fire engine every injector of bank 2."),
    // 05-hardware-io/vet1-definition/profile-trace.md §3 (cylinder n on HSO n-1)
    ("sig.INJ3", "Injector output 3\nOpens injector 3."),
    // 05-hardware-io/vet1-definition/profile-trace.md §3
    ("sig.INJ4", "Injector output 4\nOpens injector 4."),
    // 05-hardware-io/vet1-definition/profile-trace.md §3
    ("sig.INJ5", "Injector output 5\nOpens injector 5."),
    // 05-hardware-io/vet1-definition/profile-trace.md §3
    ("sig.INJ6", "Injector output 6\nOpens injector 6."),
    // The pins of 09-calibrations/ABAR0/ledger.toml (2026-12-01, 05-hardware-io/abar0-definition/trace/).
    ("sig.HEGO1", "Heated oxygen sensor, bank 1 front\nRich or lean before the catalyst, for closed loop fuel."),
    ("sig.HEGO2", "Heated oxygen sensor, bank 2 front\nRich or lean before the catalyst, for closed loop fuel."),
    ("sig.HEGO3", "Heated oxygen sensor, bank 1 rear\nThe oxygen left after the catalyst, for the catalyst and sensor tests."),
    ("sig.HEGO4", "Heated oxygen sensor, bank 2 rear\nThe oxygen left after the catalyst, for the catalyst and sensor tests."),
    ("sig.DPFE", "EGR pressure feedback sensor\nThe pressure difference across the EGR orifice, so the ECU can measure EGR flow."),
    ("sig.TOT", "Transmission oil temperature\nThe automatic gearbox's oil temperature sensor."),
    ("sig.TR", "Transmission range sensor\nWhich position the gear selector is in: P, R, N, D, 2 or 1."),
    ("sig.TSS", "Turbine speed sensor\nThe gearbox input shaft's speed, after the torque converter."),
    ("sig.SSD", "Shift solenoid D\nThe fourth shift solenoid of the automatic gearbox."),
    ("sig.EPCM", "Line pressure solenoid monitor\nThe voltage the ECU reads back from the gearbox's pressure control solenoid."),
    ("sig.FUEL", "Fuel used output\nPulses to the instrument cluster, one for each small amount of fuel injected."),
    ("sig.HTR11", "Front oxygen sensor heaters\nSwitches the heaters of the oxygen sensors before the catalysts."),
    ("sig.HTR12", "Rear oxygen sensor heaters\nSwitches the heaters of the oxygen sensors after the catalysts."),
    ("sig.FAN1", "Low-speed fan output\nRuns the cooling fan at low speed."),
];

fn map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| TERMS.iter().copied().collect())
}

/// The definition of `key`, when there is one.
pub fn def(key: &str) -> Option<&'static str> {
    map().get(key).copied()
}

/// The definition of `key` (empty when there is none; the tests require one for every key the
/// panels name).
pub fn text(key: &str) -> &'static str {
    def(key).unwrap_or("")
}

/// The definition of `key`, then `state` (a gate, `Driven by ...`, an identity) on a line of its
/// own; either may be empty.
pub fn with(key: &str, state: &str) -> String {
    join(text(key), state)
}

/// `a`, then `b` on a line of its own; either may be empty.
pub fn join(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a}\n{b}"),
    }
}

/// The definition of an axis, signal or reading named `name` (a table axis or a curve input:
/// "RPM", "Perload", "ECT"), when the glossary has one.
pub fn term(name: &str) -> Option<&'static str> {
    def(&format!("axis.{name}")).or_else(|| def(&format!("sig.{name}"))).or_else(|| def(&format!("readout.{name}")))
}

/// A port a pin belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// Low-speed output port, SFR 02.
    Lso,
    /// Bidirectional port, SFR 03.
    Bidi,
    /// High-speed input pins.
    Hsi,
    /// A/D channels.
    Ad,
    /// High-speed output channels.
    Hso,
    /// DUCE duty-cycle channels.
    Dco,
}

/// The port and bit of a pin: `LSO bit 5, SFR 02`, `A/D channel C`.
pub fn identity(port: Port, bit: usize) -> String {
    match port {
        Port::Lso => format!("LSO bit {bit}, SFR 02"),
        Port::Bidi => format!("BIDI bit {bit}, SFR 03"),
        Port::Hsi => format!("HSI pin {bit}"),
        Port::Ad => format!("A/D channel {bit:X}"),
        Port::Hso => format!("HSO channel {bit}"),
        Port::Dco => format!("DUCE channel {bit}"),
    }
}

/// A pin's tooltip: the definition of the signal named `name` (by name, so it follows the
/// strategy's own names), with the pin's port and bit after the expansion on its first line. A
/// name with no entry gets the port and bit only.
pub fn pin(port: Port, bit: usize, name: &str) -> String {
    let id = identity(port, bit);
    match def(&format!("sig.{name}")) {
        Some(d) => match d.split_once('\n') {
            Some((head, rest)) => format!("{head} ({id})\n{rest}"),
            None => format!("{d} ({id})"),
        },
        None => id,
    }
}

/// An SFR's tooltip: its definition, then its address.
pub fn sfr(addr: usize) -> String {
    let def = crate::labels::sfr_name(addr).and_then(|n| def(&format!("sfr.{n}"))).unwrap_or("");
    join(def, &format!("SFR {addr:02X}"))
}

/// An SFR's tooltip on a CPU of `kind`: an 8065's from its own table (`sfr65.XX`).
pub fn sfr_for(kind: eec_emu::CpuKind, addr: usize) -> String {
    match kind {
        eec_emu::CpuKind::I8061 => sfr(addr),
        eec_emu::CpuKind::I8065 => join(def(&format!("sfr65.{addr:02X}")).unwrap_or(""), &format!("SFR {addr:02X}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// One entry per key, none empty, each one or two lines, no line too long to read at a glance.
    #[test]
    fn entries_are_unique_and_short() {
        let mut seen = BTreeSet::new();
        for (k, t) in TERMS {
            assert!(seen.insert(*k), "duplicate key {k}");
            assert!(!k.is_empty() && !t.trim().is_empty(), "empty entry {k:?}");
            assert_eq!(t.trim(), *t, "{k}: stray whitespace");
            assert!(t.lines().count() <= 2, "{k}: more than two lines");
            for line in t.lines() {
                assert!(!line.trim().is_empty(), "{k}: an empty line");
                assert!(line.chars().count() <= 100, "{k}: a line of {} chars", line.chars().count());
            }
        }
        assert!(TERMS.len() >= 250, "{} entries", TERMS.len());
    }

    /// No strategy, catch code or calibration name in any tooltip (nothing on screen is labelled by
    /// strategy), and no word the copy rules ban (copy_lint checks these literals too; this names
    /// the entry).
    #[test]
    fn no_strategy_names() {
        let mut names = BTreeSet::new();
        for l in &crate::test_library::library().ledgers {
            names.insert(l.strategy.clone());
            names.insert(l.short_name.clone());
            names.extend(l.name.clone());
            for m in &l.members {
                names.extend(m.catch.clone());
            }
        }
        names.retain(|n| !n.trim().is_empty());
        assert!(names.contains("GUFB") && names.contains("A9L"), "{names:?}");
        for (k, t) in TERMS {
            for n in &names {
                let hit = t.split(|c: char| !c.is_alphanumeric()).any(|w| w == n);
                assert!(!hit, "{k}: names the strategy {n}");
            }
            for w in ["strategy book", "listing", "ledger", "corpus", "research", "inference", "unknown"] {
                assert!(!t.to_lowercase().contains(w), "{k}: {w:?}");
            }
        }
    }

    /// Every item on screen, as (where, the label shown, its glossary key). The inventory of the
    /// panels: each has a definition. Items built from data (pin names, readout rows, lamps,
    /// dials, segments) are also checked from the arrays the panels draw from, below.
    const INVENTORY: &[(&str, &str, &str)] = &[
        ("toolbar", "Open ROM", "tb.Open ROM"),
        ("toolbar", "Run", "tb.Run"),
        ("toolbar", "Pause", "tb.Pause"),
        ("toolbar", "Step", "tb.Step"),
        ("toolbar", "Reset", "tb.Reset"),
        ("toolbar", "Key cycle", "tb.Key cycle"),
        ("toolbar", "Clear KAM", "tb.Clear KAM"),
        ("toolbar", "Off", "key.Off"),
        ("toolbar", "Acc", "key.Acc"),
        ("toolbar", "On", "key.On"),
        ("toolbar", "Start", "key.Start"),
        ("toolbar", "1x", "speed.1x"),
        ("toolbar", "10x", "speed.10x"),
        ("toolbar", "Max", "speed.Max"),
        ("torn-off window", "Dock", "torn.Dock"),
        ("view tabs", "Emulator", "view.Emulator"),
        ("view tabs", "Instruments", "view.Instruments"),
        ("view tabs", "Tables", "view.Tables"),
        ("view tabs", "Curves", "view.Curves"),
        ("view tabs", "Constants", "view.Constants"),
        ("view tabs", "Edits", "view.Edits"),
        ("Constants", "Apply", "cal.Apply"),
        ("Constants", "Revert", "cal.Revert"),
        ("Edits", "Revert all", "cal.Revert all"),
        ("Edits", "Undo", "cal.Undo"),
        ("view tabs", "Hex", "view.Hex"),
        ("view tabs", "Authoring", "view.Authoring"),
        ("toolbar", "ROM name, size, strategy", "tb.rom"),
        ("identity card", "Strategy", "id.Strategy"),
        ("identity card", "Vehicle", "id.Vehicle"),
        ("identity card", "Ledger", "id.Ledger"),
        ("identity card", "Library", "id.Library"),
        ("identity card", "Definition", "id.Definition"),
        ("identity card", "Dashboard", "id.Dashboard"),
        ("identity card", "Self-test", "id.Self-test"),
        ("identity card", "Key cycle", "id.Key cycle"),
        ("identity card", "Engine", "id.Engine"),
        ("identity card", "DCL", "id.DCL"),
        ("identity card", "PATS", "id.PATS"),
        ("identity card", "OBD", "id.OBD"),
        ("identity card", "HLOS", "id.HLOS"),
        ("identity card", "Scan", "id.Scan"),
        ("status bar", "No ROM", "run.No ROM"),
        ("status bar", "Running", "run.Running"),
        ("status bar", "Paused", "run.Paused"),
        ("status bar", "Stopped  reason", "run.Stopped"),
        ("status bar", "Stopped  No power", "status.No power"),
        ("status bar", "Time", "status.Time"),
        ("status bar", "Speed", "status.Speed"),
        ("status bar", "N rpm", "status.rpm"),
        ("status bar", "λ", "status.λ"),
        ("status bar", "Spark", "status.Spark"),
        ("status bar", "Load", "status.Load"),
        ("status bar", "CL / OL", "status.loop"),
        ("status bar", "MIL", "status.MIL"),
        ("status bar", "routine, Step a/b", "status.routine"),
        ("status bar", "start phase", "sb.Phase"),
        ("phase strip", "Estimated", "phase.Estimated"),
        ("phase strip", "Prime n s", "detail.Prime"),
        ("phase strip", "After-start n s", "detail.After-start"),
        ("phase strip", "Atmr1 a/b", "detail.Atmr1"),
        ("phase strip", "Atmr2 a/b", "detail.Atmr2"),
        ("phase strip", "EGO a/b", "detail.EGO"),
        ("phase strip", "Chkair on / off", "detail.Chkair"),
        ("phase strip", "Iscflg n", "detail.Iscflg"),
        ("status bar", "Instructions", "counter.Instructions"),
        ("status bar", "WD kicks", "counter.WD kicks"),
        ("status bar", "WD resets", "counter.WD resets"),
        ("status bar", "Illegal", "counter.Illegal"),
        ("status bar", "Interrupts", "counter.Interrupts"),
        ("status bar", "Breakpoints", "counter.Breakpoints"),
        ("CPU", "CPU", "cpu.CPU"),
        ("CPU", "PC", "cpu.PC"),
        ("CPU", "SP", "cpu.SP"),
        ("CPU", "PSW", "cpu.PSW"),
        ("CPU", "Z", "flag.Z"),
        ("CPU", "N", "flag.N"),
        ("CPU", "V", "flag.V"),
        ("CPU", "VT", "flag.VT"),
        ("CPU", "C", "flag.C"),
        ("CPU", "ST", "flag.ST"),
        ("CPU", "I", "flag.I"),
        ("CPU", "States", "cpu.States"),
        ("CPU", "Registers", "cpu.Registers"),
        ("CPU", "0-F (columns)", "cpu.col"),
        ("CPU", "00-F0 (rows)", "cpu.row"),
        ("CPU", "00-01", "cpu.zero"),
        ("CPU", "10-11", "cpu.SP"),
        ("CPU", "XX Changed", "cpu.Changed"),
        ("disassembly", "Disassembly", "disasm.Disassembly"),
        ("disassembly", "Go to", "disasm.Go to"),
        ("disassembly", "Follow PC", "disasm.Follow PC"),
        ("disassembly", "Break on", "disasm.Break on"),
        ("disassembly", "Break on > Breakpoints", "break.Breakpoints"),
        ("disassembly", "Break on > Illegal", "break.Illegal"),
        ("disassembly", "Break on > Watchdog", "break.Watchdog"),
        ("disassembly", "Clear breakpoints", "disasm.Clear breakpoints"),
        ("disassembly", "breakpoint gutter", "disasm.gutter"),
        ("disassembly", "▶ (PC marker)", "cpu.PC"),
        ("disassembly", "No ROM: Open ROM", "tb.Open ROM"),
        ("right column", "State", "pane.State"),
        ("right column", "Inputs", "pane.Inputs"),
        ("right column", "Codes", "pane.Codes"),
        ("State", "OUTPUTS", "state.Outputs"),
        ("State", "LSO (02)", "sfr.LSO"),
        ("State", "BIDI (03) latch, pins", "sfr.BIDI"),
        ("State", "BIDI latch / pins", "state.latch"),
        ("State", "DUCE", "state.DUCE"),
        ("State", "TIMER AND INTERRUPTS", "state.Timer and interrupts"),
        ("State", "Timer", "state.Timer"),
        ("State", "In service", "state.In service"),
        ("State", "Mask (08)", "sfr.Int mask"),
        ("State", "Pending (09)", "sfr.Int pending"),
        ("State", "I/O status (0A)", "sfr.I/O status"),
        ("State", "HSI sample (0B)", "sfr.HSI sample"),
        ("State", "HSI mask (0C)", "sfr.HSI mask"),
        ("State", "Taken", "state.Taken"),
        ("State", "HSO", "state.HSO"),
        ("State", "CAM entries", "state.CAM entries"),
        ("State", "n: time cmd", "state.cam"),
        ("State", "Fired", "state.Fired"),
        ("State", "CAM overflows", "state.CAM overflows"),
        ("State", "HSO0-HSO9", "state.hso"),
        ("State", "Hz, %", "inputs.pulse"),
        ("State", "A/D AND WATCHDOG", "state.A/D and watchdog"),
        ("State", "Last A/D", "state.Last A/D"),
        ("State", "Watchdog", "state.Watchdog"),
        ("Inputs", "A/D INPUTS", "inputs.A/D inputs"),
        ("Inputs", "N.NNN V", "inputs.counts"),
        ("Inputs", "counts", "inputs.counts"),
        ("Inputs", "HSI INPUTS", "inputs.HSI inputs"),
        ("Inputs", "STI grounded", "inputs.STI grounded"),
        ("Codes", "Run KOEO", "codes.Run KOEO"),
        ("Codes", "Run KOER", "codes.Run KOER"),
        ("Codes", "MIL", "status.MIL"),
        ("Codes", "TROUBLE CODES", "codes.Trouble codes"),
        ("Codes", "Fast", "codes.Fast"),
        ("Codes", "Slow", "codes.Slow"),
        ("Codes", "On demand, Memory", "codes.codes"),
        ("Codes", "Sent a-b s, n pulses", "codes.Sent"),
        ("Codes", "Log full at", "codes.Log full"),
        ("bottom tabs", "Memory", "tab.Memory"),
        ("bottom tabs", "HSO log", "tab.HSO log"),
        ("bottom tabs", "Trace", "tab.Trace"),
        ("bottom tabs", "Vehicle", "tab.Vehicle"),
        ("bottom tabs", "Routines", "tab.Routines"),
        ("bottom tabs", "Faults", "tab.Faults"),
        ("Faults", "Clear all", "fault.Clear all"),
        ("Dashboard", "FAULT", "dash.FAULT"),
        ("Faults", "Pin", "fault.Pin"),
        ("Faults", "Reads", "fault.Reads"),
        ("Faults", "Sensor", "fault.Sensor"),
        ("Faults", "Wire", "fault.Wire"),
        ("Faults", "OK", "fault.OK"),
        ("Faults", "Open", "fault.Open"),
        ("Faults", "Gnd", "fault.Gnd"),
        ("Faults", "Vref", "fault.Vref"),
        ("Faults", "Fixed", "fault.Fixed"),
        ("Faults", "Reading", "fault.Reading"),
        ("Faults", "Raw channels", "fault.Raw channels"),
        ("Faults", "Sensors", "fault.Sensors"),
        ("Faults", "Devices", "fault.Devices"),
        ("Faults", "State", "fault.State"),
        ("Faults", "Stored codes", "fault.Stored codes"),
        ("Memory", "Addr", "mem.Addr"),
        ("Memory", "0 1 .. F", "mem.cols"),
        ("Memory", "Go to", "disasm.Go to"),
        ("HSO log", "#", "log.#"),
        ("HSO log", "States", "log.States"),
        ("HSO log", "t ms", "log.t ms"),
        ("HSO log", "Time", "log.Time"),
        ("HSO log", "Cmd", "log.Cmd"),
        ("HSO log", "Bits", "log.Bits"),
        ("HSO log", "n events", "log.events"),
        ("Trace", "#", "trace.#"),
        ("Trace", "PC", "trace.PC"),
        ("Trace", "Instruction", "trace.Instruction"),
        ("Trace", "SP", "trace.SP"),
        ("Trace", "PSW", "trace.PSW"),
        ("Trace", "States", "trace.States"),
        ("Trace", "Record", "trace.Record"),
        ("Trace", "n instructions", "trace.count"),
        ("Vehicle", "Vehicle", "veh.Vehicle"),
        ("Vehicle", "Engine", "veh.Engine file"),
        ("Vehicle", "Car", "veh.Car file"),
        ("Vehicle", "Start", "veh.Start"),
        ("Vehicle", "Stall", "veh.Stall"),
        ("Vehicle", "Sound", "veh.Sound"),
        ("Vehicle", "Transponder", "key.Transponder"),
        ("Vehicle", "HLOS", "ecu.HLOS"),
        ("Vehicle", "HLOS writes stopped", "switch.HLOS writes stopped"),
        ("Vehicle and Dashboard phase strip", "PATS", "lamp.PATS"),
        ("Vehicle", "VPWR", "key.VPWR"),
        ("Vehicle", "key, while a routine runs", "tb.Key"),
        ("Vehicle", "Off / Stalled / Cranking / Running", "veh.mode"),
        ("Vehicle", "PIP", "veh.PIP"),
        ("Vehicle", "Throttle", "veh.Throttle"),
        ("Vehicle", "Gear", "veh.Gear"),
        ("Vehicle", "Clutch", "veh.Clutch"),
        ("Vehicle", "Lock-up", "veh.Lock-up"),
        ("Vehicle", "Brake", "veh.Brake"),
        ("Vehicle", "RPM", "veh.RPM"),
        ("Vehicle", "Rollers", "veh.Rollers"),
        ("Vehicle", "Ambient", "veh.Ambient"),
        ("Vehicle", "Warm-up", "veh.Warm-up"),
        ("Vehicle", "Cold", "veh.Cold"),
        ("Vehicle", "Hot", "veh.Hot"),
        ("Vehicle", "Ignition", "veh.Ignition"),
        ("Vehicle", "Engine (column)", "veh.Engine"),
        ("Vehicle", "ECU (column)", "veh.ECU"),
        ("Routines", "BUILT-IN", "routine.Built-in"),
        ("Routines", "SAVED", "routine.Saved"),
        ("Routines", "Run", "routine.Run"),
        ("Routines", "Stop", "routine.Stop"),
        ("Routines", "Save", "routine.Save"),
        ("Routines", "Save as", "routine.Save as"),
        ("Routines", "New", "routine.New"),
        ("Routines", "Revert", "routine.Revert"),
        ("Routines", "Delete", "routine.Delete"),
        ("Routines", "n steps, Engine", "routine.status"),
        ("Routines", "n passed, n failed, Step", "routine.result"),
        ("Routines", "log line", "routine.log"),
        ("Instruments", "Dashboard", "ins.Dashboard"),
        ("Instruments", "Tables", "ins.Tables"),
        ("Instruments", "Curves", "ins.Curves"),
        ("Instruments", "Engine bay", "ins.Engine bay"),
        ("Instruments", "Scan tool", "ins.Scan tool"),
        ("Instruments", "Flash codes", "ins.Flash codes"),
        ("Instruments", "GEAR, Clutch, Lock-up", "dash.GEAR"),
        ("Instruments", "Injector PW", "dash.Injector PW"),
        ("Instruments", "MAF", "dash.MAF"),
        ("Instruments", "Target AFR", "dash.Target AFR"),
        ("Instruments", "ACT", "dash.ACT"),
        ("Instruments", "mph", "dial.mph"),
        ("Instruments", "km/h", "dial.km/h"),
        ("Instruments", "ECT °F", "dial.ECT °F"),
        ("Instruments", "ECT °C", "dial.ECT °C"),
        ("Tables", "UNDEFINED", "ins.Undefined"),
        ("Tables", "No lookup routine", "ins.No lookup routine"),
        ("Tables", "None read", "ins.None read"),
        ("Tables", "✓", "ins.Read with defined size"),
        ("Tables", "✗", "ins.Read with other size"),
        ("Tables", "address", "ins.addr"),
        ("Tables", "rows × columns", "ins.size"),
        ("Tables", "unit", "ins.unit"),
        ("Tables", "λ", "ins.λ"),
        ("Tables", "AFR", "ins.AFR"),
        ("Tables", "Grid", "ins.Grid"),
        ("Tables", "3D", "ins.3D"),
        ("Tables", "3D surface", "ins.3D view"),
        ("Tables", "Breakpoints evenly spaced", "ins.3D axes"),
        ("Tables", "height axis", "ins.3D height"),
        ("Tables", "used when", "ins.used when"),
        ("Tables", "Live / Idle", "ins.Live"),
        ("Tables", "RPM 1230, Load 0.275 -> 23.5", "ins.lookup"),
        ("Tables", "ago, n reads", "ins.reads"),
        ("Tables", "Read with n columns", "ins.Read with other size"),
        ("Tables", "Not read since reset", "ins.Not read since reset"),
        ("Tables", "blend", "ins.blend"),
        ("Tables", "row axis", "ins.row axis"),
        ("Tables", "column axis", "ins.col axis"),
        ("Curves", "✓", "ins.Read"),
        ("Curves", "input axis", "ins.x axis"),
        ("Curves", "output axis", "ins.y axis"),
        ("Curves", "X raw", "ins.X raw"),
        ("Curves", "Y raw", "ins.Y raw"),
        ("Curves", "n points", "ins.points"),
        ("Tables", "addr  rows+ × columns", "ins.found table"),
        ("Curves", "addr  byte / word", "ins.found curve"),
        ("Tables", "Copy", "ins.Copy details"),
        ("Curves", "Copy", "ins.Copy details"),
    ];

    #[test]
    fn every_inventoried_item_has_a_definition() {
        let missing: Vec<_> = INVENTORY.iter().filter(|(_, _, k)| def(k).is_none()).collect();
        assert!(missing.is_empty(), "no definition for {missing:?}");
    }

    /// The keys of the items the panels draw from data, as each panel looks them up.
    fn drawn_keys() -> Vec<String> {
        use crate::panels::engine::{ECU_LAMPS, PLANTS, readouts, switch_key};
        let mut keys: Vec<String> = Vec::new();
        let mut add = |prefix: &str, labels: &mut dyn Iterator<Item = String>| keys.extend(labels.map(|l| format!("{prefix}.{l}")));
        add("flag", &mut crate::panels::cpu::FLAGS.iter().map(|s| s.to_string()));
        add("sfr", &mut crate::labels::SFR_NAMES.iter().map(|s| s.to_string()));
        add("sfr65", &mut (0..crate::labels::SFR65_NAMES.len()).map(|a| format!("{a:02X}")));
        add("state", &mut ["LSO", "LSI"].iter().flat_map(|p| ["A", "B", "C", "D"].map(move |b| format!("{p} {b}"))));
        add("int", &mut crate::labels::INT_BITS.iter().map(|s| s.to_string()));
        add("ios", &mut crate::labels::IOS_BITS.iter().map(|s| s.to_string()));
        add("int65", &mut crate::labels::INT65_SOURCES.iter().map(|s| s.to_string()));
        add("ios65", &mut crate::labels::IOS65_BITS.iter().map(|s| s.to_string()));
        add("counter", &mut crate::panels::toolbar::COUNTERS.iter().map(|c| c.0.to_string()));
        add("tab", &mut crate::panels::bottom::TABS.iter().map(|t| t.0.to_string()));
        add("pane", &mut crate::app::RightPane::ALL.iter().map(|p| p.0.to_string()));
        add("plant", &mut PLANTS.iter().map(|p| p.1.to_string()));
        add("speed", &mut crate::run_loop::Speed::ALL.iter().map(|s| s.label().to_string()));
        add("key", &mut crate::key_switch::POSITIONS.iter().map(|p| p.1.to_string()));
        add("phase", &mut crate::phase_strip::PHASES.iter().map(|p| p.1.to_string()));
        add("region", &mut crate::phase_strip::REGIONS.iter().map(|r| r.1.to_string()));
        add("reason", &mut crate::phase_strip::REASONS.iter().map(|r| r.1.to_string()));
        add("isc", &mut crate::phase_strip::ISC_MODES.iter().map(|n| n.to_string()));
        add("ecu", &mut ECU_LAMPS.iter().map(|l| l.0.to_string()));
        add("lamp", &mut crate::instruments::DASH_LAMPS.iter().map(|s| s.to_string()));
        add("bay", &mut crate::engine_bay::PARTS.iter().chain(&["Cylinder", "Coil"]).map(|s| s.to_string()));
        add("codes", &mut crate::panels::periph::CODE_CLASSES.iter().map(|s| s.to_string()));
        add("scan", &mut crate::scan_tool::LINKS.iter().chain(&crate::scan_tool::SEGMENTS).chain(&crate::scan_tool::BUTTONS).map(|s| s.to_string()));
        add("flash", &mut crate::instruments::FLASH_LABELS.iter().map(|s| s.to_string()));
        add("ign", &mut eec_emu::engine::IgnitionChoice::ALL.iter().map(|&c| crate::controls::ignition_label(c)));
        let (a, b) = readouts(None, None);
        add("readout", &mut a.iter().chain(&b).map(|r| r.label.to_string()));
        let v = crate::instruments::DashValues { rpm: None, mph: None, ect: None, vbat: None, afr: None, spark: None, red_rpm: None, map_kpa: None, charged: false, stoich: None, spark_readout: String::new(), load: None, isc: None };
        let (tach, speedo, small) = crate::instruments::dash_gauges(&v, 200.0, 120.0);
        add("dial", &mut [tach.label, speedo.label].into_iter().chain(small.iter().map(|g| g.label)).map(String::from));
        for l in &crate::test_library::library().ledgers {
            if let Some(d) = &l.definition {
                add("group", &mut d.tables.iter().map(|t| t.group.name().to_string()).chain(d.functions.iter().map(|f| f.group.name().to_string())));
            }
        }
        // Every engine switch, on every library ledger's engine (GUFB's TFI, ANY1's EDIS-6), with
        // either ignition.
        let engines: Vec<_> = crate::test_library::library().ledgers.iter().filter_map(eec_emu::engine::EngineSim::for_ledger).collect();
        assert!(!engines.is_empty(), "an engine");
        for e in &engines {
            keys.extend(crate::controls::engine_switches(e).into_iter().map(|(_, l, _)| switch_key(&l)));
        }
        keys.extend(["Dyno", "Signature PIP", "SPOUT disconnected", "SAW disconnected", "Coil A open", "Coil H open"].map(switch_key));
        // The Vehicle tab's labelled rows look up `veh.LABEL`.
        keys.extend(["Throttle", "Gear", "Brake", "RPM", "Rollers", "Ambient", "Warm-up", "Ignition"].map(|l| format!("veh.{l}")));
        // The phase strip's badges, by key.
        keys.extend(crate::phase_strip::BADGES.iter().map(|b| b.1.to_string()));
        keys.extend(crate::key_switch::TRANSPONDERS.iter().map(|t| format!("transponder.{}", t.1)));
        for route in [eec_emu::ledger::PatsRoute::Variant, eec_emu::ledger::PatsRoute::State, eec_emu::ledger::PatsRoute::Switch, eec_emu::ledger::PatsRoute::Module] {
            keys.extend(crate::key_switch::TRANSPONDERS.iter().map(|t| crate::key_switch::transponder_key(t.1, Some(route))));
        }
        // The DUCE's lamp in the Vehicle header and its fault switch (V4e).
        keys.extend(["ecu.HLOS".to_string(), switch_key("HLOS writes stopped")]);
        keys
    }

    /// The items the panels draw from data: every one has a definition under the key the panel
    /// looks it up by.
    #[test]
    fn every_drawn_item_has_a_definition() {
        let keys = drawn_keys();
        let missing: Vec<_> = keys.iter().filter(|k| def(k).is_none()).collect();
        assert!(missing.is_empty(), "drawn items with no definition: {missing:?}");
        assert!(keys.len() > 100, "{} keys", keys.len());
    }

    /// Every axis a built-in table or curve names (a row or column axis, a curve's input) has a
    /// definition, which its axis title shows.
    #[test]
    fn every_axis_name_has_a_definition() {
        let mut names = BTreeSet::new();
        for l in &crate::test_library::library().ledgers {
            if let Some(d) = &l.definition {
                names.extend(d.tables.iter().flat_map(|t| [t.rows.name.clone(), t.cols.name.clone()]));
                names.extend(d.functions.iter().map(|f| f.x_name.clone()));
            }
        }
        names.retain(|n| !n.trim().is_empty());
        assert!(names.contains("Perload") && names.contains("RPM"), "{names:?}");
        let missing: Vec<_> = names.iter().filter(|n| term(n).is_none()).collect();
        assert!(missing.is_empty(), "axes with no definition: {missing:?}");
    }

    /// Every pin the built-in strategies name has a definition (another strategy's names that
    /// match get it too; a name with none shows its port and bit).
    #[test]
    fn every_named_pin_has_a_definition() {
        let generic = crate::labels::generic();
        let mut missing = Vec::new();
        for l in &crate::test_library::library().ledgers {
            let names = crate::labels::for_ledger(Some(l));
            let all = names
                .ad
                .iter()
                .zip(generic.ad.iter())
                .chain(names.hsi.iter().zip(generic.hsi.iter()))
                .chain(names.hso.iter().zip(generic.hso.iter()))
                .chain(names.lso.iter().zip(generic.lso.iter()))
                .chain(names.bidi.iter().zip(generic.bidi.iter()))
                .chain(names.dco.iter().zip(generic.dco.iter()));
            for (n, g) in all {
                if n != g && def(&format!("sig.{n}")).is_none() {
                    missing.push(n.to_string());
                }
            }
        }
        assert!(missing.is_empty(), "named pins with no definition: {missing:?}");
    }

    /// The ui crate's sources but this file and the copy lint, as (file name, text).
    fn sources() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut out = Vec::new();
        let mut dirs = vec![dir];
        while let Some(sub) = dirs.pop() {
            for e in std::fs::read_dir(&sub).expect("ui/src is readable").flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                if p.extension().is_none_or(|x| x != "rs") || name == "glossary.rs" || name == "copy_lint.rs" {
                    continue;
                }
                out.push((name, std::fs::read_to_string(&p).expect("source is readable")));
            }
        }
        assert!(out.len() > 20, "only {} sources", out.len());
        out
    }

    /// Every key the source names as a literal (`"veh.Start"`, `"ins.Live"`) has an entry: a
    /// tooltip that looks up a key with no entry would show nothing.
    #[test]
    fn every_key_the_source_names_has_an_entry() {
        let prefixes: BTreeSet<&str> = TERMS.iter().filter_map(|(k, _)| k.split_once('.').map(|(p, _)| p)).collect();
        let mut seen = 0;
        let mut missing = Vec::new();
        for (name, src) in sources() {
            for (lit, line) in crate::copy_lint::screen_strings(&src) {
                let Some((prefix, rest)) = lit.split_once('.') else { continue };
                if !prefixes.contains(prefix) || rest.is_empty() || lit.contains('{') {
                    continue;
                }
                seen += 1;
                if def(&lit).is_none() {
                    missing.push(format!("{name}:{line}: {lit}"));
                }
            }
        }
        assert!(missing.is_empty(), "keys with no entry:\n{}", missing.join("\n"));
        assert!(seen > 80, "only {seen} literal keys found");
    }

    /// Every literal key handed to a lookup (`theme::gloss("..")`, `glossary::text("..")`,
    /// `with`, `def`) has an entry, whatever its prefix: a mistyped prefix would show nothing.
    #[test]
    fn every_looked_up_literal_has_an_entry() {
        let mut seen = 0;
        let mut missing = Vec::new();
        for (name, src) in sources() {
            for needle in ["glossary::text(\"", "glossary::with(\"", "glossary::def(\"", "gloss(\""] {
                for (at, _) in src.match_indices(needle) {
                    let before = src[..at].chars().next_back();
                    if needle == "gloss(\"" && before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &src[at + needle.len()..];
                    let key = &rest[..rest.find('"').expect("a closed literal")];
                    seen += 1;
                    if def(key).is_none() {
                        let line = src[..at].lines().count();
                        missing.push(format!("{name}:{line}: {key}"));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "looked-up keys with no entry:\n{}", missing.join("\n"));
        assert!(seen > 80, "only {seen} looked-up literals found");
    }

    /// The prefixes a panel forms keys with from the label it shows (`format!("dash.{label}")`)
    /// where the labels are not in an array [`drawn_keys`] reads: the run state, the Break on
    /// items, the self-test buttons, the dashboard's readouts and its dials in either unit, and
    /// the Faults tab's wire choices.
    const FORMED: &[&str] = &["run", "break", "codes", "dash", "dial", "fault"];

    /// Every inventoried key is wired: the source names it as a literal, a panel looks it up from
    /// the data it draws ([`drawn_keys`]), or (for a [`FORMED`] prefix) a panel forms it from a
    /// label the source names. A tooltip taken off its element fails here.
    #[test]
    fn every_inventoried_key_is_wired() {
        let mut named = BTreeSet::new();
        let mut formed: BTreeSet<&str> = BTreeSet::new();
        for (_, src) in sources() {
            named.extend(crate::copy_lint::screen_strings(&src).into_iter().map(|(lit, _)| lit));
            formed.extend(FORMED.iter().copied().filter(|p| src.contains(&format!("format!(\"{p}.{{"))));
        }
        let drawn: BTreeSet<String> = drawn_keys().into_iter().collect();
        let wired = |k: &str| {
            let by_label = k.split_once('.').is_some_and(|(p, label)| formed.contains(&p) && named.iter().any(|l| l.starts_with(label)));
            named.contains(k) || drawn.contains(k) || by_label
        };
        let unwired: Vec<_> = INVENTORY.iter().filter(|(_, _, k)| !wired(k)).collect();
        assert!(unwired.is_empty(), "inventoried keys no panel looks up: {unwired:?}");
        assert_eq!(formed.len(), FORMED.len(), "a formed prefix no panel uses: {formed:?}");
    }

    #[test]
    fn pins_compose_the_definition_and_the_identity() {
        // The identity rides on the expansion's line, so a pin's definition stays two lines.
        assert_eq!(pin(Port::Bidi, 3, "AM1"), "Air management 1 (BIDI bit 3, SFR 03)\nThermactor air bypass solenoid: off dumps the air, on sends it on.");
        assert_eq!(pin(Port::Hsi, 0, "PIP").lines().count(), 2);
        assert_eq!(pin(Port::Ad, 3, "ECT"), "Engine coolant temperature sensor (A/D channel 3)");
        // A name with no entry (a generic name, or a strategy's own) gets the identity only.
        assert_eq!(pin(Port::Lso, 3, "LSO3"), "LSO bit 3, SFR 02");
        assert_eq!(pin(Port::Ad, 0xC, "XYZ"), "A/D channel C");
        assert_eq!(sfr(0x08), format!("{}\nSFR 08", text("sfr.Int mask")));
        assert_eq!(with("flag.Z", ""), text("flag.Z"));
        assert_eq!(with("no.such", "Driven by Engine"), "Driven by Engine");
        assert_eq!(join("a", "b"), "a\nb");
    }
}
