# ATAFF (RUTH): channels, A/D through the expander, ignition, DUCE/HLOS, PATS and KAM (V4-R, with V2-R oracle rows)

Image `research/09-calibrations/ATAFF/roms/RUTH.bin` (256 KB, banks [0, 1, 8, 9]; code in 0, 8, 9; calibration
bank 1; data bank 1 from `8:213B b1,11,11`). Static only: `eec-dis` (prebuilt, copied read-only from the
`sohc-roms` worktree), byte reads and Python scans in `tools/` (paths `tools/...` and `out/...` in this note are under `emulator/docs/plans/evidence/eec-v/research/v4r/`). Nothing was run.
Labels: FACT (bank:addr with bytes), INFERENCE (reason given), UNKNOWN (host or hardware only).
Claim table: [ATAFF.tsv](./ATAFF.tsv) (ids `ATAFF-v4-n`, appended to the V2-R rows; `verified` = `follow-up`, no independent check yet).
The `ataff-def` branch (`cb894d0`, `research/05-hardware-io/ataff-definition/`) was used for leads only;
every row below was re-derived from the bytes. Where this note corrects ataff-def it says so.
Every code site cited is a walked instruction in the sibling V2-R walk (`tools/v2r-fam-b/out/RUTH.walked.txt` in this folder,
`tools/walkchk.py`) except the DTC record sites 8:3616, 8:3635, 8:3808, 8:3827, 8:7F62, 8:7F7E and 8:E3D9
(found by inline argument; reach not shown by the walk) and data tables.

Register bases (FACT, `8:23E6-8:241A`): Rd2 0x0280, Rd4 0x0380, Rd6 0x0680, Rd8 0x0880, Rda 0x0980,
Rdc 0x0A80, Rde 0x1080, Re0 0x1180, Re2 0x1280, Re4 0x1380, Re6 0x1480, Re8 0x1580, Rea 0x1680, Rec 0x1780.
Calibration bases (FACT, `8:F062` copies 8 words from `8:2062`): Rf0 2060, Rf2 2348, Rf4 25C8, Rf6 36DE,
Rf8 3EE4, Rfa 4824, Rfc 4F56, Rfe 63F4, all bank 1. Short-index displacements are signed.

## 1. Interrupt shape (V2-R oracle input)

RUTH is the CDAN design moved into bank 0 (FACT, vector walk `tools/vectors.py`): every bank's vectors reach
the same bank-0 handlers; bank 8 uses `rombank 0; jump` stubs, bank 1 `rombank 0; jump` stubs, bank 0 plain
`jump`/`sjmp`; unused priorities go to a default stub `pushp; popp; retei` at 1:8763 (FACT).

| Prio | Source | Handler | Live? |
|---|---|---|---|
| 0-7 | HSO0-7 | 0:3FDC, 3FE1, 3FE7, 3FED, 3FF3, 3FF9, 3FFF, 4005 | 0-5 raised by injector commands with T (§5a); 6-7 masked (0x12 = 0x023F has bits 6 and 7 clear), never taken (FACT) |
| 9 | HSO9 | 0:2D5E | unmasked (0x12 = 0x023F) but never raised: the HSO9 routine runs only when 1:3F04 != 0, and it is 00 |
| 17 | INT | 0:31C7 | gated: I/O mask bit 1 only when R62 bit 5 (8:2477-8:247A) |
| 18 | HSI0 pin | 0:2114 | yes, with HSI0 edges |
| 30 | HSO 0x16 tick | 0:21C0 | yes |
| 39 | HSO 0x1F | 0:3FD7 | yes, after an injector end far ahead (command 0x9F at 0:3F31, as CDAN4) |

Masks (FACT, block `8:2458-8:248A`, the CDAN re-run block): HSI mask 0x0C = 0xC1, plus 0x40 if 1:4D32 != 0
(00) and 0x02 if 1:3F04 != 0 (00); 0x1A = 0; I/O mask 0x08 = 0x04, 0x06 when R62 bit 5; HSO mask #1 0x12 =
0x023F; HSO mask #2 0x16 = 0x8040. So the live set is 0-5, 17 (gated), 18, 30, 39; 6 and 7 are vectored but masked; 9 is vectored and
unmasked but not raised (FACT). The tick's HSO6 commands 0x26/0x06 (`0:22A0`, `0:22B1`) carry no T, so the
mask is not tested by them: they are a burst of 5 pulses, one per 10 calls of the counter [Rec+9E], which stops
at 50 (`0:2273-0:2294`); what HSO6 drives is open (XF-v4-7).

**Tick (p30, 0:21C0).** Entry stores the timer in word 0x0214 (`0:21C1 c3,d2,94,06`); the re-arm is auto,
`Re = [0x0214] + [Ree+20]`, command 0x96 (`0:22B4-0:22BD`); Ree = the clock table picked by 1:25CC = 02, i.e.
1:857E, and [1:859E] = 0x00BB = 187 ticks (FACT). Watchdog gate: `djnz Rd0` before `incb R5`
(`0:21C5`, `0:21DE`), Rd0 reloaded to 0xFF per background task (`8:24EB`). After the expander loopback
(`0:232A-0:234A`: LSSO A = [1:7B6B] = 0xE4, wait 7, until LSSI A = [1:7B6D] = 0x64; this is GW H1) the tick
increments byte R94 (`0:2393 17,94`), and R94's bits divide the tick's sub-tasks (b0 0:2395, b1 0:240F,
b2 0:2486 the DUCE refresh, b3 0:24F4). Every 8th tick it calls the fast A/D scan 0:2EC1 (`0:2239-0:224B`).

## 2. A/D: the 8065 converter plus an external converter on the expander

RUTH reads analogue inputs two ways (FACT, routine `8:25D1`, background task 4 of the 102-entry table
1:84B2, dispatcher `8:24E6-8:24F8`; 1:84BA = D1 25):

1. **8065 A/D** (internal): for each list byte `ch` >= 0 it writes `ch` to 0x04 (`8:25D6 56,34,00,04`),
   polls 0x0A bit 3 (`8:25DC 33,0a,fd`), checks the low nibble of 0x04 equals `ch`, and stores
   `(0x04 & 0xF0) | 0x05 << 8` to the list's RAM word.
2. **External converter** after the first 0xFF: the channel goes to the expander (`8:25FF-8:264B`):
   - LSSO A (0x15) = `ch | [1:7B62 + col]` (col = [1:2062] >> 1 = 1, so 0x40 | ch), written under DI by
     `8:264E` with two `shrw R0,9` delays;
   - wait 3, then spin while `(LSSI A & [1:7B65]) == [1:7B67]`, i.e. `(A & 0xE0) == 0x40` (busy);
   - under DI read LSSI C (0x19, high byte), LSSI B (0x17, low byte), LSSI A;
   - accept only if LSSI A == `ch | [1:7B69]` = `ch | 0xC0`; else retry the same channel;
   - store the word C:B to the list's RAM word.

The command table 1:7B62-1:7B81 has two columns (col 0, col 1); [1:2062] = 02 picks col 1 (FACT; col 0 is
the start value 0x60 | ch with done 0xC0 | ch, which GW H3 would not satisfy: H3 returns 0xE0 | ch for it).
CDAN4, CDAN6 and CQAB1 hard-code col 1 (`ldzbw R46,2`), the 256 KB families read it from [Rf0+2] or
[Rf0+64A] and all hold 02 (cross-family note [XF.md](../../../05-hardware-io/boards/eec-v/rom-evidence-v4r.md), XF-v4-3).

**H3 is enough for the protocol.** For LSO A = 0x40 | ch (ch <= 0x1F) H3 gives LSI A = 0xC0 | ch, which ends the
busy spin and passes the echo check (INFERENCE, arithmetic on H3). What H3 does not give is the **result**:
LSSI B and LSSI C must carry the converted value of the channel named by the last LSSO A start command. With
the emulator's fixed LSI model they read 0xFF, so every external channel reads 0xFFFF (INFERENCE). This is a
new harness condition. It is tagged **Hx-AD** here (provisional: the plan's H13 is already the 0x0C80-0x0C9F
read condition of V2-R item 3, and the sibling V5-R note uses H13 for RUTH's tick spin on [0x0C8A] bit 3);
the LSI D echo below is **Hx-D**. Both are plan deltas for V2a/V2f, numbered when the plan is re-baselined.

**List 1:7B82** (FACT, `tools/adlist.py`; byte triples `ch, addr lo, addr hi`):

| Path | Ch | RAM word | Role | Label and evidence |
|---|---|---|---|---|
| int | 0 | 0x0364 | transmission fluid temperature (TFT) | P0712/P0713 range sites 8:C73B-8:C7C4 on the 1:20C6 thermistor output of [0x0364] (8:C71C); FACT path, INFERENCE name (manual gearbox still reads it) |
| int | 1 | 0x0366 | fuel tank pressure (FTP) | EVAP head 8:7F24 reads [0x0366]; P0452/P0453 sites 8:7F62, 8:7F7E; INFERENCE name |
| int | 2 | 0x0368 | not traced | readers 8:4958, 8:49B6, 8:4B0B, 9:65CF, 9:6657 compare it with 1:6400-pair limits [Rfe+3CE..3D2] |
| int | 3 (x4) | 0x0380, 0x0382, 0x0384, 0x0386 | throttle position (TP) | four samples per pass; 8:456C-8:4585 averages them into 0x0388, which feeds the closed-throttle ratchet R7D / [Rd8+66] (8:45B9-8:45F2) and 0x017A; INFERENCE |
| int | 4 | 0x01B8 | not traced | |
| int | 5 | 0x036A | not traced | function 1:385E at 8:3492 -> [0x1321]/[0x1322] (ataff-def trace-2) |
| int | 6 | 0x02DC | not traced | fn 1:3B90 at 8:42D6, off unless 1:36F1 != 0 (00) |
| int | 7 | 0x036C | not traced | also written at 9:6523 |
| int | 8 | 0x036E | engine coolant temperature (ECT) | P0117/P0118 sites 8:3808, 8:3827 in routine 8:37BA (reads [Rd4+ee] = 0x036E at 8:37BB); FACT path, INFERENCE name |
| int | 9 | 0x0370 | intake air temperature (IAT/ACT) | P0112/P0113 sites 8:3616, 8:3635 in routine 8:35C4 (reads 0x0370 at 8:35E9) |
| int | B | 0x01C2 | not traced | |
| int | C | 0x0374 | not traced | fn 1:3896 at 9:919D (no task reaches it statically) |
| int | D, E | 0x1130, 0x1132 | not traced | |
| int | F | 0x0372 | not traced | read at 9:8428 |
| ext | 2 | 0x01A0 (word Ra1) | upstream HO2S, bank 1 | also fast-scanned (below); INFERENCE |
| ext | 3 | 0x01A8 (word Ra9) | upstream HO2S, bank 2 | also fast-scanned; INFERENCE |
| ext | 4 | 0x01A4 (word Ra5) | downstream HO2S bank 1 (not fitted) | 0:60B5-0:60CF converts it through 9:8C1C only when 1:273A ([Rf4+172]) != 0; it is 00 |
| ext | 5 | 0x01AC (word Rad) | downstream HO2S bank 2 (not fitted) | 0:60D4-0:60EB, needs 1:273A != 3 and bit 1 of 1:3717 |
| ext | 8, 9, A | 0x0378, 0x037A, 0x037C | not traced | [0x037C] -> [0x1350] at 8:A490 |
| ext | F, 11 | 0x143E, 0x1440 | not traced | 0x143C-0x1442 feed the EVAP table 1:2DC8 (ataff-def trace-1) |

Channels read outside the list (FACT):
- **MAF on external channel 1.** `8:3294` sends 0x40 | 1 = 0x41 through 8:264E, the same busy/echo checks,
  and stores C:B to word 0x0376 ([Rd4+F6]), then looks up 1:22A8 (`8:32D8 call 271d`); ataff-def trace-1 names
  1:22A8 the MAF transfer. The interrupt side re-reads it with command 0xE1 (`0:2991`, `0:2B4F` on the HSI0
  path, then `0:32EE-0:331C` waits for LSSI A = [1:7B71] = 0xE1, retries on 0x61 = [1:7B73]) into the same
  0x0376. MAF out of range below 1:7832 = 0x12C0 sets R68 bit 4 (ataff-def; same limit as CBR2's flow
  input, [XF.md](../../../05-hardware-io/boards/eec-v/rom-evidence-v4r.md)). INFERENCE: MAF.
- **Knock on external channel 6.** `8:E315-8:E343` (the P0325/P0326 routine, sites 8:E3D0, 8:E3D9) starts
  0x46, waits `(A & 0xF0) == 0x40`, reads C:B, requires A == 0xC6; then sends 0xE6 and requires A = 0x66
  (`8:E345-8:E35C`), LSSI B bits 0-1 = 3. INFERENCE: knock intensity.
- **Fast scan 0:2EC1** (every 8th tick): with 1:277E = 00 it uses the external path on channels
  [1:7C88] = 02 and [1:7C8A] = 03 alternately, writing the latest to 0x10C8/0x10CA and a 16-word history at
  0x10A8 (FACT). With 1:277E != 0 it would use the 8065 converter on [1:7C8C]/[1:7C8E] = 02/03.

**Every other expander transaction** (FACT sites; the reply each needs; H3 = GW rule):

| Site | LSO A written | Reply checked | H3 meets it? |
|---|---|---|---|
| 8:22F2-8:2310 (boot) | 0xE5 | LSSI A & 0x7F = 0x65 | yes (GW H2) |
| 0:232A-0:234A (tick) | 0xE4 = [1:7B6B] | LSSI A = 0x64 = [1:7B6D] | yes (H1) |
| 8:25FF, 0:2EF8, 8:3294, 8:E315 | 0x40 \| ch | A & 0xE0 != 0x40, then A = 0xC0 \| ch; data in LSSI C:B | protocol yes; data no (Hx-AD) |
| 0:2991, 0:2B4F, 0:330C | 0xE1 = [1:7B6F] | A = 0xE1 (done) or 0x61 (busy); data C:B | yes; data Hx-AD (MAF) |
| 8:E345 | 0xE6 | A = 0x66, LSSI B & 3 = 3 | A yes; LSSI B is host data |
| 0:28E8 | 0xE7 = [1:7B7D] | 9:3386-9:33A8: A = 0x67 when [1:2063] bit 3 is clear | not run: 0:28D5 skips it because 1:64B4 = 01 |
| 9:4FE4-9:5065 | 0xED then 0x6D, LSSO D = 3, C = 3, B = [1:6555] = 0x1D | none (reads LSSI B into 0x11B0) | n/a |
| 9:5067-9:50E6, 9:5530-9:55C8, 9:5A28-9:5A83, 9:32A5-9:32E5 | 0xED/0x6D, 0xFA/0x7A or 0xA9/0x29 (bit 6 cleared when 1:655E != 0; it is 00), with an LSSO D sub-address | LSSI A & 0x7F = command, LSSI D & 0x7F (or & 0x1F) = the D written | A yes; **LSSI D echo is not in H3** (Hx-D) |
| 8:24B3 helper | A, D, C, B from the caller, then A ^= R35 | none | n/a |

The 0x7A/0xFA transactions with LSSO D = 0x40 + i (9:5B4C-9:5B7B) move the 36 words at 0x0800-0x0847
([1:6554] = 0x24) to and from a device behind the expander, word by word, and 9:5C76-9:5C9E checks their
sum against 0x07DC/0x07DE (mismatch sets 0x0E0C bit 3). INFERENCE: a serial non-volatile memory behind the
expander that backs the 0x0800 block. Its part is UNKNOWN (hardware; V4-R "stays UNKNOWN" list).

## 3. Injectors, spark, crank and cam (V4-R items 1, 2, 9)

| Item | Value | Label | Evidence |
|---|---|---|---|
| Cylinders | 6 | FACT (cal) | 1:4834 = 06 (firing-index wrap, read at 0:39A6); 1:3716 = 06 (rpm numerator select, 8:4C38); 1:482A = 0x00C0 |
| Firing order | 1-4-2-5-3-6 | FACT | 1:2BB0 = 01 04 02 05 03 06; copy 1:2C3D |
| Injector channel | HSO0-5, channel = cylinder - 1, sequential | FACT | open `0:3D0B 55,20,b2,0d` (0x20 + n), close `0:3D3A b0,b2,0d` in slot 2n; channel from the firing table (0:39F7-0:39FB) and `0:3AF4 05,b2` |
| Fuel cut flag | R82 bit 6: when set, the event commands channel n low (0x00 + n) at now + 4 instead of opening | FACT | `0:3B05 3e,82,05` -> `0:3B0D-0:3B14` |
| Spark output | one pulse per event on HSO8: set 0x28 slot 0x11, clear 0x08 slot 0x13 | FACT | `0:319F b1,28,0d`, `0:3120`/`0:317D`/`0:31C0 b1,08,0d` |
| Spark coding | width = SAW word (0x604 base, 1/4 degree counts, +0x800 at low speed) | FACT constants (ataff-def rom-scout 1b); INFERENCE: EDIS SAW |
| HSO9 | disabled (1:3F04 = 00) | FACT | 0:2C38-0:2C3E; commands 0x29/0x09/0x89 at 0:2D31, 0:2D57, 0:2CC7 |
| HSI0 | PIP: period into R67, edge counter Rcc wraps at [Rfa+10] = 6 | FACT path, INFERENCE name | 0:28D5-0:2A24 |
| HSI6 | CID-like: one level re-phases Rcc to 6, the other to 3 | FACT path, INFERENCE name | 0:27E5-0:283F |
| HSI7 | IDM-type ignition feedback | INFERENCE | 0:2879-0:289F |
| Coil-primary codes | P0351-P0360, P0350, P1351, P1356-P1359 are in the table 1:79DA; no genuine set site found by the inline-argument scan (`tools/dtcsites.py`) | FACT (table), INFERENCE (no set site: scan covers `call`/`scall` + inline word only) |
| **D18 verdict** | **external ignition module (EDIS-6)**: one SAW-coded pulse on HSO8, PIP and CID in, IDM-type feedback, no per-coil output from the 8065 or the expander | INFERENCE (strong) |

## 4. DUCE and HLOS (V4-R items 1, 3)

FACT, tick sub-task `0:248B-0:24EB` (ticks with R94 bit 2 clear) and tasks 8:E056 / 8:E079 (table 1:84B2
entries 93 and 94):

- HLOS count: keys 0xED at 0x0F62, 0xCB at 0x0F6E, then word [Rfe+10] = [1:6404] = **0x29AB** to 0x0F61
  (`0:2493-0:24A3`; also `8:7E0A-8:7E1C` in the RAM test and `0:3B73-0:3B85` on the injector path).
  At 18 MHz (3 µs per DUCE cycle) that is 32.0 ms (INFERENCE, crystal).
- DUCE control 0x0F6A = 0x00C1 (`0:24E8-0:24EB`).
- HLOS values (`8:E087-8:E0AF`, keys before each word): 0x0F64 HLOS ISC period = **0x0021**, 0x0F66 HLOS ISC
  width = **0x0000**, 0x0F68 HLOS injector width = **0x0A28** (2600 DUCE cycles, 7.8 ms at 18 MHz,
  INFERENCE), 0x0F6C default output = **0x00**; the words come from bank-8 table 8:E0B6 = 21 00 00 00 28 0A 00
  (FACT). So in HLOS the idle-air output is held off (width 0) and each PIP rising edge gives a 0x0A28 pulse.
  Task 8:E079 rewrites them when R5E bit 2 is set, or when byte 0x13 (timer bits 23-16) differs from the
  copy in [Re4+D8] (8:E079-8:E083); the entry 8:E076 sets R5E bit 2 first, so it always rewrites.
- DCO periods: `0:24BB` / `8:E05E` load period n = [8:E048 + 2n] - 1, floored at 0: 8:E048 = 07CF 0682 0D04
  1A0A 0000 0000 0000 40A1, so DCO0 0x07CE, DCO1 0x0681, DCO2 0x0D03, DCO3 0x1A09, DCO4-6 0, DCO7 0x40A0.
  ataff-def's "ch0, ch2, ch4, ch6" are byte offsets into this table: they are DCO0-DCO3.
- DCO widths: word 0x135A + 2n, set by 8:E0BD (width = period x duty). Its only callers: 9:8BAC (DCO2, duty
  [Re0+92] = word 0x1112, the purge path 9:82D2; INFERENCE canister purge) and 8:CAE9 (DCO3, duty [Re2+F4] =
  word 0x1274, task 82). DCO0, DCO1 and DCO7 widths have no writer in the sweep, so they stay 0 after the RAM
  clear (INFERENCE: linear sweep, not a walk). ataff-def's 0x1212 for DCO2's duty was an unsigned sum; it is
  0x1112.

## 5. PATS (V4-R item 5, V5-R item 1)

- Switch: 1:2067 = 01 ([Rf0+7]) turns the PATS paths on (group.toml; FACT bytes).
- **R82 bit 6 is the fuel cut.** The gate `0:3AE5-0:3AF1` sets R82 bit 6 when R60 bit 2 is set, or when R60
  bit 3 is set and 1:2067 != 0; the rev limiter sets it too (0:3AC0-0:3AE3, period [0x07FC]). The injector
  event then commands its channel low (section 3). FACT. So with PATS on, R60 bit 3 cuts every injector
  event: R60 bit 3 is the immobilised flag (INFERENCE, strong: it is the only PATS input to the cut gate).
- KAM: the boot clears 0x0034-0x0164, 0x0166-0x05E7, 0x0600-0x06DE, 0x0700-0x0711, 0x071A-0x0731,
  0x073A-0x07C1, 0x0D00-0x0EFF and 0x1000-0x17EB (`8:2145-8:2194`, helper 8:24D5 clears [R30, R2E) and
  kicks 0x05). Not cleared: 0x05E8-0x05FF, 0x06E0-0x06FF, 0x0712-0x0719, 0x0732-0x0739, 0x07C2-0x0BFF (minus
  the 0x0C00 window), 0x0CA0-0x0CFF, 0x17EC-0x1EFF. So **0x08F4-0x08F7 are not cleared at boot** (FACT): the
  start counter 0x08F7 survives a reset while the module keeps power, and the 4-start lock in group.toml can
  build up across resets (INFERENCE).
- Route for the emulator: (c) patch 1:2067 from 01 to 00 with the checksum rebalanced, or (b) hold 0x08F6 = 0x7F and
  0x08F7 = 0 (group.toml).
- **Cross-check with the independent V5-R note** ([`ATAFF-v5r.md`](./ATAFF-v5r.md) §2.1, same session, traced separately): it
  agrees on R60 bit 3 (immobilised), R82 bit 6 (per-event cut, 0:3B05-0:3B44), the boot clear ranges and route (c)
  as the default. It adds what this note left open: R58 bit 7 is the KAM-lost flag (task 1, 8:265B, signatures
  0x0886 = 0xAA, 0x08C7 = 0xC6, 0x0A7C = 0x75), a KAM loss starts immobilised (0:47E8-0:4802), and the KAM range
  is **0x0800-0x0AFF** (the signature-guarded pages inside the uncleared 0x07C2-0x0BFF; INFERENCE there). This
  note takes that range for ATAFF-v4-43 and does not repeat the state-machine trace.

## 5a. Interrupt sources raised by code (oracle input)

- p0-5: the long-pulse path builds Rb7 = 0xA0 + n (`0:3DD9 55,a0,b2,b7`) and writes it at `0:3E34` / `0:3E40`
  (`b0,b7,0d`); the short path writes 0x20 + n without T (`0:3D0B`). FACT. So p0-5 are taken only on long
  pulses, as CDAN4 (GW §c; the width threshold is not re-derived here).
- p39: command 0x9F at `0:3F31 b1,9f,0d` (injector path). p30: 0x96 at `0:22BD` and at boot `8:23CC`.
- p9: the only T command on channel 9 is 0x89 at `0:2CC7`, inside the HSO9 routine that 1:3F04 = 00 shuts.
- No 0x97-0x9E command appears in the linear sweep of banks 0, 8 and 9 (INFERENCE: sweep), and p31-38 go to the
  default stub, so p31-38 are never taken.
- The rows are in [oracle.tsv](./oracle.tsv) (family `ATAFF`).

## 6. Open (ROM-decided, with leads)

- Roles of int ch 2, 4, 5, 6, 7, B, C, D, E, F and ext ch 8, 9, A, F, 11 (consumers listed above).
- What the 0x6D/0x7A/0x29 device behind the expander is beyond the 0x0800 block copy (9:3230 on the PIP path).
- HSI7 role and the 0x0800 words of the SAW low-speed block (ataff-def open points).
- What the HSO6 burst drives (0:22A0) and the 0x0C8B/0x0C8D driver bytes (stored at boot and run time;
  `tools/c00.py`); neither is excluded as a coil or module line by this pass.

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2a (D7, H3) | the LSI model meets H1-H3 (LSI A only) | add two conditions, provisionally Hx-AD and Hx-D (H13 is taken): on LSO A = 0x40\|ch or 0xE1 the expander returns the analogue value of `ch` (ch 1 for 0xE1) in LSI C:B, and the LSI D echo (low 7 bits of the LSO D written) | ATAFF-v4-10 to -17 |
| V2f (D3) | `Periph::ad_sample(ch, states)` is called by `Ad65` for every conversion | the external converter calls the same `ad_sample` with an expander channel space (ext 0-0x1F) distinct from the 8065's 0-15, so the plant and F1 reach both | ATAFF-v4-10, XF-v4-3 |
| V4b/V4g (roles) | engine-row roles name 8065 A/D channels | a role names `int:<ch>` or `ext:<ch>`; RUTH's MAF is ext 1, HO2S ext 2/3, knock ext 6 | ATAFF-v4-14, -15, -18 |
| V5a | "`ataff-def` has no commits" | `ataff-def` is at cb894d0 (engine traced: Duratec 2.5 V6, 6 cylinders, firing 1-4-2-5-3-6, EDIS SAW on HSO8); V5-R takes its rows | git log main..ataff-def |
| V4e | HLOS values per image (V4-R item 3) | RUTH: count 0x29AB, ISC period 0x0021, ISC width 0, INJ PW 0x0A28, default output 0, control 0x00C1 | ATAFF-v4-30 to -33 |
| V4d / D14 | RUTH route (b) or (c) | route (c) patch 1:2067 from 01 to 00, or (b); KAM ranges as section 5; R82 bit 6 is the fuel cut | ATAFF-v4-40 to -43 |
