# AOL3: acquisition, charge and fuel service boundaries

Use the [pinned AOL3 image](./sources.md#pinned-sources), not LAQ2. These are
observations of unmodified software on the [bench](../../../emulator/bench/README.md).
They are not a pin assignment, a hardware validation or a change to the ledger.
Addresses are hex. Counts and run lengths are decimal.

## ADC acquisition

**FACT, A1 and A2.** The main acquisition path starts at 8:32BD. The
internal scanner at 8:32C1 takes a channel and a little-endian destination
per entry. Its terminator advances to the AICE scanner at 8:32EB. The
short-list selector at 8:3347 is called at 8:4370. It acquires samples;
it does not compute sensor volts. The stock path enters 8:32EB directly.

Start two fresh, stopped-shaft runs with write tracking enabled. Set
internal channel 0 to 324 then 610 counts in separate runs and external
channel 4 to 12032 then 19328. The other inputs in A1 and A2 were internal
channel 3 at 166 and 415, external channel 2 at 1824 and 8768, and external
channel 3 at 6144 and 12800. After 200000 instructions, check both bytes
of each word with the last-writer query. The word at 016E follows the first
input multiplied by 64, last written at 8:32E4. The word at 015A follows the
second input unchanged, last written at 8:3334. This is a result for these
bench inputs, not a specification of physical ADC resolution.

## Air and fuel

**FACT, F1 and F2.** On this image 0:3E1E starts the integration block.
It updates the interval and sample history before the edge decision.
0:3E66 returns; 0:3E67 tests the alternate edge, not the start of integration.
At 0:3E6A the truncated mean of the two raw MAF samples is multiplied by
the sum of two intervals. The product is shifted right nine bits before
the measured charge is stored at 02A0. This is not yet the
[published cylinder charge](./charge.md).

The three calls to 0:4035 in this block are filter steps. The first updates
the current estimate; the other two approach the bounded prediction formed
from twice the current charge minus the previous charge. Across 64
publications the experiment covered three timer wraps and one prediction
clipped at zero. An upper clip was not observed.

**FACT, F1 and F2.** Fuel service enters at 0:43C3. The simultaneous
countdown at 0:43D6 and the due check at 0:43F1 are not interchangeable:
reaching the latter does not guarantee scheduling. Sequential service
starts at 0:4435, iterates banks at 0:4621 and returns at 0:462B.
0:462C is a separate scheduling path. In each run 17 simultaneous
visits preceded 48 sequential visits and 96 bank visits.

To repeat F1 and F2, use the same 7000000 states/s load as A1 and A2,
with no ledger or plant. Run 200000 instructions from reset. Set external
channel 1 to 24576, then supply 1200 or 3000 rpm at four PIPs per
revolution. Use a synchronized HSI 6 pulse with high and low state
counts of 735000000/rpm and 105000000/rpm. Stop after each write at
0:4031 to 01A0. After the eighth write, step the external input to 32768
or 16384 respectively. Count through the 32nd write. These are diagnostic
input experiments, not measured flows, temperatures or engine outputs.

**UNKNOWN, D1 and D2.** A separate input step did not exercise positive dynamic
makeup fitting at 0:499F. The sampled previous widths were all at the
unsigned word maximum. The ratio gate rejected every observed candidate.
This does not establish the cause of the previous-width value or that
the fitting path is unreachable in service. To repeat, use the F1 and F2
initial conditions with internal channel 3 at 166. After 1600000 more
instructions change internal channel 3 to 448 and external channel 1 to
40960. Count 0:4990 and 0:499F for a further 1200000 instructions.
