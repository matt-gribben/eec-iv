# RZASA: interrupts, timers and HSO, traced from the images

**Summary.**
1. Sixteen priorities are live, the same in all four banks and both members: 0-7, 17, 18, 30, 31-34 and 39. Every other priority goes to a `pushp; popp; retei` stub (RZASA-09, -11).
2. At rest the masks are: I/O 0x04 (0x06 once the 0x0F00 device answers), HSO #1 0x00FF, HSO #2 0x8040. A background task rewrites them on every pass. HSO #2 opens to 0x87C0 for exactly one NOP per dispatcher pass (RZASA-23, -24, -27, -28).
3. The tick is software interrupt 0x16 (prio 30), re-armed every 281 ticks. Its own watchdog kick runs only while the background loop is alive. Prio 39 (0x1F) runs every 2250 ticks (RZASA-17, -18, -21, -47).
4. The background is a task scheduler driven by the ALT stack from bank-1 lists. Prio 31-34 are task switches that end in RET, not RETEI. Prio 31-34 and 39 switch the ALT stack by rewriting ASP (RZASA-20, -68, -84).
5. For V2 proof 2: the HSO source is prio 30, and the HSI source is prio 18 (HSI0), which needs an HSI0 edge. No timer-sourced interrupt is enabled (RZASA-71, -72).
6. Every tick runs an expander loopback that writes 0xE4 to LSO A and waits for LSI A = 0x64. The §3.4 echo model returns 0xE4 and would hang the first tick (RZASA-78).
7. The HSO9 pulse in slots 0x15/0x17 takes its delay and width from two bank-1 tables (1:4626 and 1:45d6), which supports reading it as the ignition output (RZASA-38, -39).

Claims are in [`RZASA.tsv`](./RZASA.tsv), numbered RZASA-01 to RZASA-87, with critic rows RZASA-c1 to -c6 and follow-up rows RZASA-h1-*, -h6-*, -h7-* and -a-* (2026-11-22). The `verified` column records the independent check: confirmed or corrected, with the extra values the README defines for the later rows. Every number and address below traces to a row there. Addresses are CBR2 unless MPON is named.

## Members

| Member | Path (under `research/09-calibrations/roms/public/`) | Size | Bank map used | Notes |
|---|---|---|---|---|
| CBR2 | `eec-v/mercury64/RZASA/CBR2.bin` | 262,144 | file slots → banks 0, 1, 8, 9 | reference for addresses |
| MPON | `eec-v/mercury64/RZASA/MPON_200601b3b2.bin` | 262,144 | same | banks 1 and 9 shifted; one extra kick missing |

- Both images load as 4 × 64 KB, file order [0, 1, 8, 9], and the code checksum sums to zero (RZASA-01).
- No bank is byte-identical between the members (RZASA-02).
- Vectors, bank-0 handler entries and bank-8 code are at the same addresses in both. Bank 1 is shifted +0x90 and bank 9 +0xa4 (e.g. 9:6c0f = 9:6cb3). Bank-0 code shifts +3 from 0:d073 and +1 from 0:df5d to the end (RZASA-03).
- The only SFR-level code difference is CBR2's extra `incb R5` at 0:df5b (RZASA-04).

**Method.**
- **Walk.** The walk is a recursive descent with `eec-dis` as the decoder. It starts from reset, all 160 vector words and every task-list word. It follows ROMBANK transfers, `push imm; ret` and 12 inline-argument callees. It covers about 56,000 instructions per member (RZASA-05).
- **Computed jumps.** The `push Rxx; ret` jumps were walked separately (RZASA-06):
  - The message jump table 1:af30 adds 589 instructions. Its routine 0:66eb runs from the prio-32 task list (task fcfa) and from task fb56, and only once the 0x0F00 device has answered (Ra3 bit 5).
  - The 20 diagnostic service handlers behind 0:6922 add 977 more. Between them they add one window write (0:7389) and two timer reads (0:6aef, 0:6aff). They make no HSO, mask, expander or watchdog access.
  - The record jump at 0:6274 never fires.
  - The two jumps through the word at 0x1004 (0:64fe, 0:7386) go to an address that only service 0xB1 stores, from a tester's request. The ROM does not decide that target.
- **Register bank.** Every reference to 0x02-0x1F runs in register bank 0 (RZASA-07). Odd word-direct references such as `stw R0,R1b` go to RAM bank 1, not to the SFR (RZASA-08). Short-index displacements are signed, so `[Re0+84]` is 0x1004.
- **Linear leads.** The `sfrscan-8065.txt` linear leads were checked against the walk. 73 of 75 lie outside walked code, and the other two are the boot reservation writes to 0x1B (RZASA-83).

## 1. Vector tables

Every bank (0, 1, 8, 9) holds 40 vectors, and each one reaches its target in one hop (RZASA-09, -10):
- Live vectors use `jump`/`sjmp` in bank 0 and `rombank 0; jump` in banks 1, 8 and 9.
- Default vectors use `rombank 1; jump df06` in banks 0, 8 and 9, and a plain `jump df06` in bank 1.

Each live handler starts `pushp; bank0`. The PUSHP saves I = 0 and, by the M1 rule, the interrupted program bank (RZASA-12, -87).

| Prio | Source | Handler | Services | 0x05 ref | Ends |
|---|---|---|---|---|---|
| 0-7 | HSO codes 0x00-0x07 | 0:5f4a, 5f50, 5f57, 5f5e, 5f65, 5f6c, 5f73, 5f7a → 0:5f8d | channel n end time; writes command n (pin low, no T) to manual slot 2n | no | `popp; retei` 0:5f90 (RZASA-13) |
| 17 | INT pin | 0:61c5 | exits at once unless Ra3 bit 5; otherwise device at 0x0F00/0x0F01, may re-probe | no | `popp; retei` 0:62f4 (RZASA-14) |
| 18 | HSI0 pin | 0:24c2 | drains HSI FIFO (time 0x0E then data 0x0D), dispatches pins 0, 7, 6, 3; injector and pulse scheduling below it | yes, in its call tree (0:57dd kick, 0:4d90 read) | `popp; retei` 0:24c1 when empty; otherwise via 0:2d5b → `retei` 0:2d77 (RZASA-15, -16) |
| 30 | HSO 0x16 | 0:252b | tick: re-arms 0x96, conditional kick, HSI poll, LSO port, expander loopback, 0x0C84, 0x0F30/32 | yes, 0:2556 | 0:2d5b → `retei` 0:2d77 (RZASA-17, -19) |
| 31-34 | HSO 0x17-0x1A | 0:2103, 0:211e, 0:2139, 0:2154 | task switch: save ASP, load a priority list, R3f = 0x8040 | no | `popp; ret` (no RETEI) (RZASA-20) |
| 39 | HSO 0x1F | 0:216f | pre-empts to the periodic list; defers if a prio 31-34 task is active; otherwise counts an overrun; re-arms 0x9F | no | `popp; retei` 0:21b5 (RZASA-21) |
| all others | — | 1:df06 (MPON 1:df96) | `pushp; popp; retei` | no | stub (RZASA-11) |

- **Shared epilogue.** 0:2d5b runs under DI. It writes word 0x1F00 four times, then does two POPPs and a RETEI (RZASA-16).
- **ALT stack.** No handler pushes or pops on the ALT stack. The prio 31-34 and 39 handlers do switch the scheduler's ALT stack, by rewriting ASP (word 0x22) (RZASA-68, -84).
- **Register bank at exit.** Handler exits run with whatever register bank POPP restores. An interrupt taken inside a short BANK2/3 window in a task would run its RETEI with RB 2 or 3. This does not move SP (INFERENCE, RZASA-07).

## 2. Interrupt enable

| Register | Writes (site: value) | Gate | Label |
|---|---|---|---|
| 0x08 I/O mask (byte) | 8:2402: 0x04; 8:2408: 0x06; 0:6345: `orb 2` | Ra3 bit 5 = "0x0F00 device answered the probe" | RZASA-23, -24 |
| 0x12 HSO mask #1 (word) | 8:240b: 0x00FF | none | RZASA-27 |
| 0x16 HSO mask #2 (word) | 8:240f, 8:3051: 0x8040; 8:304b: word R3f (0x87C0 or 0x8040) | dispatcher window only | RZASA-28, -29 |
| 0x09, 0x10, 0x14 pending | 8:233c, 8:233e, 8:2340: cleared once at boot | — | RZASA-30 |

- The mask block 8:2400-2413 runs at boot and again on every background pass, from task 8:324c (RZASA-23, -70).
- Ra3 is cleared at reset, so the boot I/O mask is 0x04 (RZASA-25).
- I/O mask bit 1 (prio 17) is set only after the probe 0:62f5 finds register 0x54 = 2 and register 0x50 = 0x10 at the 0x0F00 device. The probe is called from task fb4a and from the prio 17 handler. If a later probe fails, the bit is cleared again on the next pass (RZASA-24, -26).
- **Pending #1 read-back.** Routine 0:5eb7 reads pending #1 (0x10) as status, but in RZASA only with byte bit tests: `jb Bn,R10` at 0:5ef1-0:5f3e, each after `jnb Bn,R18`. The word reads at 0:5ecc-5ee0 run only for a cylinder setting of 7 or above 8. HWREF lists pending #1 as word only. What a byte read returns on the 8065 is UNKNOWN. If it is 0xFF, as on the 8061, this catch-up code never fires (RZASA-30).
- **Boot path.** 8:2001 di, then 8:213a di. Masks, pending clear, HSI drain and the first tick follow. EI comes at 8:2384, and the tasks then run with I = 1 after each `reteialt` (RZASA-31).
- **Normal run (INFERENCE, RZASA-32).**
  - Prio 0-7, 18, 30 and 39 are taken whenever I = 1.
  - Prio 17 is taken only after a successful probe.
  - Prio 31-34 are taken only on the NOP at 8:304f.
  - Prio 34 is never armed in walked code (RZASA-33).

## 3. HSO

### 3.1 Every command written to 0x0D

There are 31 write sites in walked code. The computed-jump code in RZASA-06 adds none (RZASA-85).

| Command | Decode (ch, S/R, A, T) | Sites | Purpose | Claims |
|---|---|---|---|---|
| 0x17, 0x15, 0x13, 0x11, 0x0E, 0x0C, 0x0A, 0x08 … 0x00 | ch = value, S/R 0, master, no T | 8:21c2 (boot reservation of the same-numbered slots) | slot reservation; 0x11 resets the alternate timer once | RZASA-34, -35 |
| 0xA0 + n | ch n, high, master, T | 0:5b8b, 0:5b97 | injector-type pulse start, raises prio n | RZASA-36 |
| n | ch n, low, no T | 0:5e0d (prio 0-7), 0:5d1d, 0:61a2, 8:720d, 9:3d3b | pulse end in slot 2n | RZASA-13, -36 |
| 0x20 + n | ch n, high, no T | 0:6174, 8:7278 | pulse start without interrupt | RZASA-36 |
| 0x29 then 0x09 | HSO9 high then low, no T | 0:301c (slot 0x15), 0:304d (slot 0x17) | ignition pulse (INFERENCE): high at max(edge time + [0xF272], now + 4), low [0xF274] later. 0x2A/0x0A (0:3021, 0:3052) are used only for a 10-cylinder setting | RZASA-38, -39 |
| 0x2A / 0x0A | pin A high/low, no T | 0:2203, 0:2462, 0:249b, 0:22f7, 0:24b3, 1:b2ab | pin A pulse trains from tasks | RZASA-40 |
| 0x96 | code 0x16, T | 8:235b, 0:2537 | tick, prio 30 | RZASA-41 |
| 0x9F | code 0x1F, T | 8:3117, 0:21b1 | periodic, prio 39 | RZASA-41 |
| 0x97 / 0x98 / 0x99 | codes 0x17-0x19, T | 0:3786 / 9:5edb / 0:2c55, 9:5f22, 9:8e91 | deferred task lists, prio 31-33 | RZASA-41, -42 |
| 0x30 then 0x10 | ch 0x10, S/R 1 then 0, no T | 0:2667, 0:2678 | set/clear pair 281 ticks apart in the tick | RZASA-43, -80 |

- The variable command sites write channels 0-7 only. They come from loops bounded by the cylinder count 8, from the firing-order table at 1:2f74 minus 1, or from the handler number (RZASA-36).
- Channels 0-7 are the eight cylinders (INFERENCE, RZASA-37).
- No command 0x9A reaches 0x0D (RZASA-33).
- No event-counter (0x12-0x15) command is used, apart from the one-time reservation writes (RZASA-85).

### 3.2 Manual-load mode and reserved slots

- **Reserved slots.** Twelve slots are reserved at boot: 0x00-0x0E even, plus 0x11, 0x13, 0x15 and 0x17 (RZASA-34).
- **Slots 2n.** The injector-type channels use slots 2n: write at `R5c+0x40`, clear at `R5c+0x20` (RZASA-36, -44).
- **Slots 0x15 and 0x17.** The ignition pulse uses these two slots (RZASA-38).
- **Other CAM registers.** 0x1E is never referenced and 0x1C is never read. 0x1B is written three times; two of those writes are read-modify-write, but no code tests the value (RZASA-44).
- **Output state.** Byte 0x18 is read at 0:5b7d (is pin n still high?) and bit-tested at 0:5eee-5f3b. Word 0x18 is read at 9:3d26 in tasks. Nothing writes it (RZASA-45).

### 3.3 Where the ignition pulse timing comes from

| Value | Source | Claim |
|---|---|---|
| start time | edge time [0x1726] (stored at 0:2e1f) + delay [0xF272], or now + 4 if that is already past | RZASA-38 |
| R33 | the time between the previous and current HSI0 edge: R8f − [0x1726] (0:2e11) | RZASA-39 |
| delay [0xF272] | [0xF270] × R33 (0:3442-3457), raised to at least [0x1718]/4 + [Rf8+39] + [0xF279] when [Rf8+5] = 0 | RZASA-39 |
| width [0xF274] | [0xF26E] × R33 (0:345a-346f) | RZASA-39 |
| [0xF270] | task 8:fd2a, 9:7fc3: table 1:4626 (10 columns) at axes [0x171C]/[0x171E], + [Rf8+14] = 0 | RZASA-39 |
| [0xF26E] | task 8:fd2a, 9:7fe5: table 1:45d6 at the same axes, + [Rf8+16] = 0 | RZASA-39 |

Task 8:fd2a runs its body only when [Rf8+3c] ≠ 0 (1:44e6 = 1). It holds the only direct writes to [0xF270] and [0xF26E]. Reading the two tables as spark delay and dwell is an INFERENCE.

## 4. Timers, HSI and A/D

- **Master timer.**
  - The word at 0x06 is read at about 70 sites.
  - 24-bit time comes from a 0x13/0x06/0x13 retry loop.
  - Nothing writes 0x06 or 0x13 (RZASA-46).
- **Tick period.**
  - The period is [Rce+56].
  - Rce comes from the cylinder byte [Rf4+4] = 8, which selects 0xAC8E (MPON 0xAD1E).
  - That gives 281 ticks, and prio 39 runs every 2250 ticks (RZASA-47).
  - Rf0-Rfe are copied from 8:2062 by 8:f62b. This replaces the regpeek run value in io-timing §1.3.1 with a ROM trace (RZASA-48).
  - At 96 clocks per tick, 281 ticks is 1.80 / 1.50 / 1.35 ms at 15 / 18 / 20 MHz. This does not settle the crystal question in io-timing §1.3.1 (RZASA-49).
- **Alternate timer.** Not used (RZASA-50).
- **HSI set-up.**
  - Mask 0x0C = 0xCB (HSI0, 1, 3, 6 and 7, from calibration).
  - Edge/mode 0x1A = 0.
  - Both are rewritten on every pass (RZASA-51).
- **HSI FIFO.**
  - Each entry is read as time 0x0E, then data 0x0D.
  - At boot the FIFO is drained by reading data only, then the sample register 0x0B is read (RZASA-52).
  - The tick also drains the FIFO (RZASA-19).
  - The reset write `clrb Rb` (8:213b) goes to the IDDQ test-mode register, not the HSI sample (RZASA-52).
- **A/D.**
  - Only the immediate converter's registers are used (0x04 command, IOS bit 3, 0x05 high byte). No timed-A/D register is touched, though HSO channel 0x10 is still commanded (RZASA-53, -43).
  - The tick's own A/D site is dead code. The live sites are in the HSI pin-0 tree and in background tasks (RZASA-53).
  - A byte read of 0x06 at 1:bef9 has a silicon-dependent result (UNKNOWN, RZASA-54).

## 5. Watchdog

| Kind | Sites | Context |
|---|---|---|
| `incb R5` | 0:2556 | prio 30, only while R76 ≠ 0 (RZASA-17, -18) |
| `incb R5` | 0:57dd | prio 18 and prio 30 trees, only after an HSI pin-0 change; followed by DUCE writes 0x0F62/0x0F6E/0x0F61 (RZASA-55, -56) |
| `incb R5` | 0:2224, 0:2332, 1:be09, 1:c971, 8:8241 | background tasks (RZASA-55) |
| `incb R5` | 0:2d7c, 8:245c, 8:247e | boot and RAM clear (RZASA-55) |
| `incb R5` | 0:df5b | CBR2 only (RZASA-04) |
| byte reads of 0x05 | 0:2ce1 (never runs), 0:4d90, 0:d53f, 0:d587, 8:31c8, 9:448d, 9:b680 | A/D high byte reads in the tick, the HSI tree and tasks (RZASA-56) |

- R76 is reset by the dispatcher and by 12 sites in long tasks. Only the tick decrements it (RZASA-18).
- The A/D read at 0:2ce1 sits in the tick tree but never runs, because `cmpb R0,0; je` always skips it (RZASA-56).
- Every other watchdog reference in the tick tree needs an HSI pin-0 change first (RZASA-56).
- So if the background stops, R76 runs down, the tick stops kicking, and with no crank edges a watchdog reset follows (INFERENCE, RZASA-57).

## 6. I/O expander (§3.4)

- **Boot writes.** Routine 8:243a writes all four ports on each call: A, D, C, B, then A again. Three boot calls send:
  - A 0xEE→0x6E, B 0x24, C 0x00, D 0x08 (C and D are left in R37/R38 by 9:2128 from the boot call 8:21fb; RZASA-h1-8);
  - A 0xE8→0x68, B 0xAC, C 0xFE, D 0x03;
  - A 0xE9→0x69, B 0x01, with C/D sent again as 0xFE/0x03 (RZASA-58).
- **Task 8:31ac.** This task is first in the init list and also runs on every main pass.
  - It scans 20 A/D entries (16 distinct channels).
  - It then writes selector | 0x40 to LSO A for selectors 04, 05, 08, 09, 0D, 0F and 11.
  - It polls while (LSI A & 0xE0) = 0x40, then requires LSI A = selector | 0xC0, and repeats the selector until it gets it.
  - A second entry, 8:3236, runs only the expander part (RZASA-59).
- **Tick loopback.** Every tick writes 0xE4 to LSO A and loops until LSI A = 0x64 exactly, with I = 0. No tick path skips this loop (RZASA-78).
- **Echo models (INFERENCE).**
  - The §3.4 echo model ("low 7 bits, bit 7 = 1", as in `eec-run --lsi-echo`) passes 8:31ac. It returns 0xE4 in the tick, though, and hangs the first tick.
  - An echo with bit 7 inverted passes both checks.
  - LSI fixed at 0xFF stalls in 8:31ac.
  - What the real chip returns is UNKNOWN (RZASA-60, -78).
- **Run-time traffic.** At run time the expander is used by the tick, the HSI tree and several tasks (RZASA-61).

## 7. V2 proof 2 sources

| Need | Source | Vector | Observable | Claim |
|---|---|---|---|---|
| HSO-sourced | prio 30, command 0x96 every 281 ticks | n:204c → 0:252b | R64 counts completed ticks (only 0:272b increments it, after the loopback). R76 below 0xFF shows only that the tick was entered | RZASA-71, -86 |
| second HSO source | prio 39, command 0x9F every 2250 ticks | n:205e → 0:216f | R22/R3b switch to the periodic list | RZASA-21, -71, -86 |
| HSI-sourced | prio 18, HSI0 pin; the harness must give an HSI0 edge | n:2034 → 0:24c2 | no RAM-only observable (the tick drains the FIFO through the same code); count prio-18 entries, or see the PC at 0:24c2 or return address 0x2d5b on the stack | RZASA-72, -86 |
| timer-sourced | none enabled | — | — | RZASA-72 |

- **Expander precondition.** The tick only returns if LSI A reads 0x64 after the 0xE4 write. A proof run needs an LSI setting that gives this, for example the inverted-bit-7 echo. With the bit-7-forced echo the first tick never returns (RZASA-78).
- **HSO only without crank input.** The tick drains the FIFO itself. A proof run without HSI0 edges therefore sees only HSO-sourced interrupts, unless the 0x0F00 device answers the probe and the INT pin is asserted (prio 17) (RZASA-73).

## 8. Points that contradict or extend the plan and references

| # | Document | What the images show | Claim |
|---|---|---|---|
| 1 | eec-v.md P3 (census live set 0-7, 9, 17, 18, 30, 39 for 112 KB) | RZASA: 0-7, 17, 18, 30, 31-34, 39; prio 9 not live | RZASA-74 |
| 2 | eec-v.md P3 / io-timing §6.1 ("lone RETEI") | default stub is `pushp; popp; retei` | RZASA-11 |
| 3 | eec-v.md M3 (RAM only 0x0400-0x1FFF, common) | data-bank-1 0xF000-0xF4C1 is RAM too: cleared, initialised and used; the file holds 0xFF there | RZASA-75 |
| 4 | io-timing §2.7 "Polled" row; eec-v.md C6 | `ei; nop; di` at 8:304e needs an interrupt taken after the single NOP; this agrees with the EI-latency row but not with "the instruction after each" applied to EI | RZASA-76 |
| 5 | eec-v.md P3 ("Entry … RETEI") | prio 31-34 end with RET and leave I = 0 by design | RZASA-77 |
| 6 | eec-v.md §3.4 (0xE5 → 0x65 loopback, echo model passes) | task 8:31ac checks selector \| 0x40 → selector \| 0xC0. The tick has its own loopback, 0xE4 → 0x64, compared as a full byte, which the echo model fails | RZASA-59, -78 |
| 7 | eec-v.md V2 proof 4 ("8:3055 … with interrupts enabled") | 8:3055 runs with I = 0; I = 1 holds in tasks and on the one NOP | RZASA-79 |
| 8 | HWREF Table 6-11 (0x10 = timed A/D start) | the ROM uses ch 0x10 as a set/clear pair, with no timed-A/D set-up or read | RZASA-43, -80 |
| 9 | eec-v.md C4/K12 (odd word-direct) | RZASA writes odd word 0x09, 0x0D, 0x1B, 0x1F; a model that maps these to SFRs breaks HSO and the watchdog flag | RZASA-08 |
| 10 | io-timing §1.3.1 (RZASA tick from a run) | now traced to the ROM: Rf4 table at 8:2062, cylinder byte 1:26ea = 8 | RZASA-47, -48 |
| 11 | eec-v.md §10 Q3 (0x0C80-0x0C9F device) | used at 0x0C14-0x0C3F and 0x0C80-0x0C96 through a 0x0C00 base; 0x0C98 and above is cleared as RAM | RZASA-64, -65 |
| 12 | tables.md §5b (pending #1 0x10-0x11 "word only") | the ROM bit-tests pending #1 with byte access | RZASA-30 |
| 13 | tables.md §5 (0x1000-0x1FFF console buffers) | RZASA uses 0x1000-0x17D9 as RAM; only the 0x1F00 page acts as a device | RZASA-67 |
| 14 | HWREF Table 6-5 (0x0B write = IDDQ test mode) | reset writes 0 to 0x0B, i.e. to IDDQ test mode | RZASA-52 |

**Companion windows, by handler** (RZASA-62 to -67):

| Window | Users |
|---|---|
| 0x0F00/0x0F01 device | prio 17 (direct and through 0:7317), routine 0:6605 (boot, tick and many tasks), probe task fb4a |
| 0x0F02 | routine 0:66eb (prio-32 list task fcfa and task fb56), once the device has answered |
| 0x0F1F | tasks fb4a and fb5c, around the jumps through 0x1004 |
| 0x0F30/0x0F32 | tick |
| DUCE 0x0F40-0x0F7F | boot (0x0F64-0x0F6C), tick (every word 0x0F40-0x0F5F, plus 0x0F61/62/6E), the prio 18 tree and tasks |
| 0x0C00 page | tick, prio 18 tree, boot and tasks |
| 0x1F00 page | shared ISR epilogue (prio 18, 30) and end-of-list task 8:305a. A console hook at 0x1F1C is tried only on main-list passes, and only if 1:e002 is writable |

## Open points

All points are facts outside the ROM. The ROM traces still open are listed under the follow-up section below.

1. **Channel 0x10.** What does HSO channel 0x10 do on this board when the ROM writes 0x30 then 0x10 with no timed-A/D set-up (RZASA-80)?
2. **Reserved slots.** Does a command in a reserved CAM slot fire again on each timer wrap (RZASA-81)?
3. **Byte read of 0x06.** What does a byte read of 0x06 return on the 8065 (RZASA-54)?
4. **Byte read of 0x10.** What does a byte read of HSO pending #1 return on the 8065? The catch-up code at 0:5eb7 depends on it (RZASA-30).
5. **Expander replies.** What does the expander return on LSI A for the tick loopback (0xE4 written, 0x64 required) and for task 8:31ac (selector | 0x40 written, selector | 0xC0 required) (RZASA-59, -78)?
6. **0x0F00 device.** What register map lies behind 0x0F00/0x0F01? The probe needs register 0x54 = 2 and register 0x50 = 0x10 before prio 17 is enabled (RZASA-24).
7. **0x0C00 device.** What are the registers at 0x0C14-0x0C3F and 0x0C80-0x0C96 (RZASA-64)?
8. **Console page.** Is there anything at 0x1F00/0x1FFF on a production module (RZASA-67)?
9. **LSO3.** What does the counted LSO3 pulse train drive on the board (RZASA-82)?
10. **Power-up keep-alive RAM.** What does RAM that the boot neither clears nor presets hold at power-up: byte 0x07A1 (the gear at boot) and bit 7 of bytes 0x0A00, 0x0A04 and 0x0A06? A drive code on the first pass with a 0x07A1 above the first commanded gear would arm p33 from the tick; README §f.1 H12 is the harness choice (RZASA-h7-13, -h7-22).

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- All four banks, both members: every vector resolves to the handlers above (RZASA-c1).
- **p32 is armed with no stimulus.** The periodic list 0xAAF8 holds task 8:fcf4 twice (1:ab04, 1:ab3e); it calls 9:5eb2, which writes 0x98 at timer + 6,474 with no branch. So p32 is taken on a dispatcher NOP once the periodic schedule reaches those slices (INFERENCE, RZASA-c2).
- **p33** is armed in task 8:fcfa when byte 0x0482 < 0x80, at 0:2c55 at the end of the 0x0C00-device routine, and at 9:8e91 on the HSI0 path (RZASA-c3; superseded by the follow-up below).
- **p31** is armed only on the HSI0 path (0:2dde), and only while byte 0x0374 bit 7 is set. It is cleared at boot and this pass did not find what sets it (RZASA-c4; the setter was found in the follow-up below, RZASA-h6-1).
- The command value at each of the 31 0x0D write sites is listed in RZASA-c5. The 8-cylinder period table in use is round at 18 MHz (1.5 ms tick, 12.000 ms prio 39); the unused default table is round at 24 or 16 MHz (INFERENCE, weak, RZASA-c6).
- Open at the end of this pass (ROM trace): the writer of 0x0374, and what 9:5d1c computes into 0x0482 (README §h.2 #6, #7). Both are answered in the follow-up below.
- Byte quote corrected in RZASA-13 (0:5f52).

## Follow-up traces (2026-11-22)

Rows RZASA-h1-1 to -h1-10, -h6-1 to -h6-16, -h7-1 to -h7-22 and -a-1 to -a-4. RZASA-58, -c3 and -c4 are superseded. See the README's follow-up section.

- **First boot expander frame (8:221c).** It sends A 0xEE, then D 0x08, C 0x00, B 0x24, then A 0x6E, in both members. 0:c731 always calls 9:2128 (R34 = 3), which takes the bit-0 arm with [0xF310] = 0x01 from the init table; its unsigned DIVW overflows and sets V, so R34 = 0xFFFF. The last writers are 9:21c5 `decw R36` and 9:21c7 `shrdw R38,d`. 9:6c0f is not called at boot, because 9:6bbd clears byte 0x1049 first (RZASA-h1-1 to -h1-9). The D byte depends on data-bank-1 RAM keeping writes (0x08) and on DIVW setting V (0x0F without it); the current eec-run gives 0x0A (INFERENCE, RZASA-h1-10).
- **Byte 0x0374 bit 7 (the p31 gate).** Set only at 0:36e4 `orb R74,80` under BANK3, in the load-rise detector 0:3643. The detector runs only on HSI0 events that leave HSI0 at level 0 (1:319D = 1). It needs word 0x01A6 to rise at least 0x7E (MPON 0x93) above the reference 0x03DC that task 8:fe68 re-captures every main pass, byte 0xF220 = 3, and byte 0x063A non-zero, which needs signed R79 in 0x3D-0x7F (MPON 0x15-0x7F). Word 0x01A6 is an air quantity per HSI0 event (flow sum x period sum), not a speed. Task 8:fe44 clears the bit. So p31 is not taken with a steady HSI0 rate and steady analogue inputs (INFERENCE); a step up in the flow input at a fixed HSI0 rate should arm it (RZASA-h6-1 to -h6-16).
- **p33 in an idle run.** Never armed, so count(33) = 0, under H4 and README H12 (INFERENCE, RZASA-h7-16). 9:5f22 needs byte 0x0482 < 0x80; with engine-speed word R21 = 0, 9:5d1c stores 0x80 or more, and under H4 R93 bit 4 is never set either, because word timer 0x1540 is cleared only by a 0x0F00-device message of type 5 with byte 2 = 0x0C (handler 0:759f) (RZASA-h7-1 to -h7-7, -h7-17). 0:2c55 needs a downward change of the commanded gear [0x1288]; an upward one cannot arm while word 0x03F0 is 0. With selector code 0x0E the gear stays 2 from the first pass (RZASA-h7-8 to -h7-12, -h7-18 to -h7-22). 9:8e91 is on the HSI0 path only.
- **Address fix.** The 0:29e3-0:2b5c path reads word [Rd4+70] = 0x03F0, not 0x0370 (RZASA-a-1). Nothing else in this note carries an unsigned short-index sum (RZASA-a-2, -a-3).
- **Still open (ROM traces).** p33 with HSI0 edges: the gates of 9:8d49-9:8e91. p33 with a drive selector code (6, 8 or 0x0A): the desired-gear schedule 8:d2af / 9:6c0f / 8:d4ac at standstill, and the run-time writers of 0x0A00/0x0A04/0x0A06 and R91 bit 6 (README §h.2 #7). The scale of word 0x01A6 against the flow input and the period, the run-time values of the CBR2 clamp limits Ra1, [0x136E], [0x028C] and [0x0286] (RZASA-h6-14), and the triggers of R8c bit 3, byte 0x064F bit 3 and R9a bit 0, which also switch word 0x01A6 to [0x0296] (RZASA-h6-16; README §h.2 row 6).
