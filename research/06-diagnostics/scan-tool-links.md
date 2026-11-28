# Scan tool links: DCL, SCP and OBD-II, traced for the scan-tool panel (scan-tool plan step SC0)

2026-11-28, branch `claude/affectionate-albattani-xd77hv` at 7537818, for
`emulator/docs/plans/scan-tool.md` step SC0. Labels: **FACT** = code bytes at the address given,
a run, or a page of a document in the corpus; **INFERENCE** = reasoned, with what would confirm
it; **UNKNOWN** = not in the corpus or not decided by the code, bounded by what was searched.
Addresses are `bank:addr` for the 8065 (RUTH: `research/09-calibrations/ATAFF/roms/RUTH.bin`,
calibration bank 1) and plain `addr` for the 8061 images (X1L:
`research/09-calibrations/b35a6967/roms/X1L.bin`; CBAZA: `research/09-calibrations/CBAZA/roms/ZA0.BIN`).
No code, ledger or test was changed.

**The standard.** SAE J1979 APR2002, `research/10-sources/sae-j1979-apr2002.pdf`: a 97-page scan
with no text layer, read here from page images (`pdftoppm -r 110`). Pages are cited as **PDF page
(printed page)**. PDF pages 3-17 are printed 23.25-23.39 and PDF pages 18-97 are printed
23.42-23.121: **printed pages 23.40 and 23.41 are missing from the scan** (FACT: PDF 17 ends at
Table 29, PDF 18 starts at Table 37). They held §5.2.2.3 to §5.3.2.1: the J1850 service $02
read-PID-value tables, the $02 example and the functional description of service $03. Where the
J1850 text is lost, the ISO 15765-4 copy of the same service (§6) is cited and said so.

**Tools.** `emulator/target/release/eec-bench` (JSON lines; the session's own commands only) and
`emulator/target/release/eec-dis` (linear listings; for RUTH the bank prefix, e.g. `0:5925`).
The scan script of §7 is in the scratchpad (`sc0-ebcscan.py`); its patterns are given in full in
§7, so it can be rewritten from this note.

**Runs** (all through `eec-bench`; nothing writes the module's RAM, calibration or code, no
input is held, the image is as it is):

| Run | Image, plant | What was sent | Section |
|---|---|---|---|
| DCL-1 | X1L, no plant | `dcl_attach`, 2 s, `dcl_handshake`, `dcl_faults`, read 0x07C0 (44 bytes), `dcl_command` 02 (nibble 4), `dcl_faults`, read, `dcl_pids` [1,2,3], host silent 2 s and 62 s, `dcl_command` 03 | 5, 6 |
| DCL-2 | X1L, no plant | handshake, `dcl_pids` [1,3,4], then `dcl_send` words `[0x001, 0xFFF, 0x421, 0]` (command 21, nibble 4) for 3 blocks, host silent 0.5 s, `dcl_frames` last 8 | 6 |
| DCL-3 | ZA0, no plant | DCL-1 and DCL-2 together on ZA0 (read 0x0863, 72 bytes) | 5, 6 |
| SCP-1 | RUTH, engine | `engine-temp 88; start; wait until closed-loop timeout 60`; mode 01 PIDs 00-1C, 0B, 20 and mode 02 PIDs 00-0D (functional 0x6A, listen 0x6B, tester 0xF1, 0.5 s each, from 59.0 s); physical `3F` (tester 0xF5); R78 read 0.2, 5.8 and 6.4 s after it | 2.4, 4, 6 |
| SCP-2 | RUTH, engine | `engine-temp 88; fault cam-open on; start; wait 60`; modes 07, 03; key cycle (`stop; wait 3; key off; wait 3; key on; wait 3; fault cam-open on; start; wait 60`); modes 03, 07, 01 01, 02 02 00, physical 13; `stored_codes` | 4 |
| SCP-3 | RUTH, engine | warm start as SCP-1; `phase`; RAM 0x005B and 0x155C at 3, 58.5, 90 and 150 s | 2.4, 2.5 |
| SCP-4 | RUTH, engine | cycle 1 of SCP-2, then mode 07 with `listen` empty (the tester does not acknowledge 0x6B: a tool gone after its request); `scp_frames` | 6 |

## Summary

- **The protocol table of the plan's §1 holds**, with three corrections (§1): J1979 is now in
  the corpus and makes the tester's address 0xF1, the functional type byte 0x61, the target
  0x6A / 0x6B, the 41.6 kbit/s rate, the CRC and the in-frame response FACT for the standard;
  0xC4 is not a J1979 byte; and "three codes a frame" on the functional modes is J1979's fixed
  J1850 format, not RUTH's.
- **The PID rows SC3 needs: 23** (mode 01 / 02 PIDs 00-09, 0C-15, 18, 19, 1C), each cited by
  J1979 page and checked against RUTH's answer in SCP-1 (§2.4). RUTH's map `BF 9F B1 10` is
  PIDs 01, 03-09, 0C-11, 13, 14, 18, 1C (18 PIDs, PID 20 not supported). RUTH also answers 12,
  15 and 19, which its map does not offer (FACT, SCP-1), and its PID 03 is stale: "open loop"
  at a warm closed-loop idle (FACT, SCP-3).
- **DCL clear is command 02 on both strategies** (FACT, handlers ZA0 `5b10-5b27`, X1L
  `4330-4347`, entries of the command tables 0x5D6E and 0x452D). It zeroes only the stored-code
  bitmap the code list reads (ZA0 0x0863-0x086A, X1L 0x07C0-0x07C4), not the per-code age bytes
  the self-test-line clear also zeroes. A run cannot show a list being emptied: every model
  power-up fails the Keep-Alive Memory signature, and while that flag is set the list is 15 / 512
  alone (FACT, DCL-1, DCL-3); neither ledger has a key-cycle profile to keep KAM.
- **A DCL PID stream lasts one block after the host's last 21 block**, then the strategy's
  default block (no status, no data) runs for as long as the host is silent; the link stays in
  CART mode at its rate (62 s silent, then command 03 accepted with no new handshake: DCL-1,
  DCL-3). On SCP a code list goes out whole with nobody acknowledging (SCP-4); the 6 s session
  limit (SCP-1 re-confirms run 10) touches only the physical session's state, not OBD-II.
- **No EEC-IV image carries the bus controller.** 0 of the 115 `eec-iv` rows of
  `roms/public/catalog.tsv` have any of the three EBC patterns; all 76 `eec-v` rows have the
  probe (§7).

## 1. The protocol table, re-checked

| Link | Finding | Label and evidence |
|---|---|---|
| **STI / STO** | As the plan says: self-test input (grounded to request) and output (the CHECK ENGINE line), codes as timed pulses, no live data. PCM pins 48 (STI), 17 (STO / MIL), 46 (SIG RTN) on the 60-pin EEC-IV | FACT: `technical-notes.md` §3.1-3.5 (`../10-sources/ford_eectch98.pdf` Table 16 for the pins). Not re-run here |
| **DCL** | A UART phase at 2400 (Echo Module ID answered 1), then Go CART; CART blocks of 16 frames at the design rate: X1L 19200, ZA0 9600. Command tokens, status bytes in frames 4-B, PID values, codes, KOEO / KOER by command 25 | FACT: DCL-1 (echo 1, baud 19200, 16 frames a block), DCL-3 (echo 1, 9600); `dcl.md` §3.1; `dcl-research/resolved/commands.md` §1-2. Pins 18 / 19 stay confidence B with the CONFLICT of `technical-notes.md` §14.2; Ford's interface document stays UNKNOWN (§14.9 item 1) |
| **SCP** | Ford's J1850 network. J1979 pairs 41.6 kbit/s with SAE J1850 and gives the frame as three header bytes (priority/type, target, source), up to seven data bytes, a J1850 CRC (ERR) and an in-frame response (RSP) that is required at 41.6 kbit/s and is "the node address of the device transmitting the RSP" | FACT that SCP is J1850: `scp-flash-and-debug.md` §2 (CDAN2 book, 1995; ODU node address `Fxh`). FACT for the standard: J1979 Table 11 and §4.2.5, §4.2.8, PDF 13 (23.35); §4.2.2.1, PDF 11 (23.33). FACT that RUTH writes neither source nor CRC: `r3-obd-runs.md` §3. The wire form of the model (source third, CRC) is now the standard's form; that the 81C66 EBC inserts them stays INFERENCE until a bus capture |
| **OBD-II on SCP** | Functional requests `61 6A F1 ..`, answers `41 6B 10 ..` (RUTH node 0x10). RUTH answers modes 01, 02, 03, 04, 07 (06 and 08 in its dispatch, not run). Physical Ford modes to node 0x10 with type 0xC4: 13, 22 / 23, 31 / 32 / 33, 3F, B1 (and the rest of the 19 at 1:7F8A) | FACT: SCP-1, SCP-2 re-confirm runs 2, 3, 6, 10, 11 of `r3-obd-runs.md`; `r3-obd-selftest.md` §3. The header bytes 61 / 6A / F1 / 41 / 6B are J1979's (Table 11, PDF 13); 0xC4 is not (§3) |
| **Self-test on the bus** | RUTH has no STI / STO pin; KOEO, KOER and the output test start by physical mode 31 routines 81 / 82 / 84 and report by 33 | FACT: `r3-obd-selftest.md` §5, `r3-obd-runs.md` runs 7-9. Not re-run here |

Corrections to the plan's text:
1. §1 row OBD-II: "the tester's defaults ... are SAE J1979's figures" holds for 0xF1 and 0x61
   only; 0xC4 is RUTH's physical answer type (§3).
2. §7 "three codes a frame are RUTH's": on the functional modes 03 and 07 a fixed frame of three
   two-byte codes, 0x00-filled, is J1979's J1850 format (Table 39, PDF 18 (23.42); Table 77,
   PDF 27 (23.51)). RUTH-only is the same packing on its physical lists (0x53, 0x73) and the
   frame spacing (§8).
3. `src/scp.rs` says 41.6 kbit/s is "not in the corpus" and that the in-frame acknowledgement is
   INFERENCE: J1979 now gives both (Table 11 and §4.2.8, PDF 13). A doc fix for a later step;
   this note changes no code.

## 2. SAE J1979 APR2002, by page

### 2.1 Framing on J1850 (41.6 kbit/s)

| Item | J1979 | Page |
|---|---|---|
| Functional request header | `61 6A F1` (priority/type 0x61, target 0x6A, source 0xF1) | Table 11, PDF 13 (23.35) |
| Functional response header | `41 6B addr` (addr = the ECU's own address) | Table 11, PDF 13 |
| Tester address | "The external test equipment has the address $F1. Other service tools shall use addresses in the range from $F0 to $FD." The answer does not depend on the requester's address | §4.2.5, PDF 13 |
| ERR, RSP | CRC as in SAE J1850; in-frame response required in all request and response messages at 41.6 kbit/s, the RSP byte being the responder's node address | §4.2.8, PDF 13 |
| Message length | At most seven data bytes, request or response; for $01 / $02 the length follows from the PID | §4.2.2.1, PDF 11 (23.33) |
| Positive response | first data byte = request SID + 0x40 | Table 7, PDF 12 (23.34) |
| Not supported | On J1850 a functional request the ECU does not support gets **no** reject message | §4.1.4.1, PDF 9 (23.31) |
| Response time | P2_J1850 0-100 ms from the request (or the previous response) to the start of a response; a tool that does not know the number of responses waits at least P2 max after each | Table 4, PDF 6 (23.28); §4.1.3.2, PDF 7 (23.29) |
| Data not ready | Retry after 30 ± 1 s, stop after one minute | §4.1.4.3.3, PDF 10 (23.32) |
| Maximum value | A value above range is sent as $FF / $FFFF | §4.1.5, PDF 11 (23.33) |
| Manufacturer services | Services $00-$0F reserved for SAE / ISO; the document allows manufacturer-specific services alongside | §4.3, PDF 13 |
| Display | DTC as P / B / C / U and four hex digits, per SAE J2012 | Table 13, PDF 14 (23.36) |

### 2.2 Services $01-$04 and $07 on J1850

| Service | Request | Response | Notes | Page |
|---|---|---|---|---|
| $01 current data | `01 PID` | `41 PID A [B C D]` | PID $00 is mandatory for every ECU that answers $01; it is the supported-PID map (§2.3) | §5.1.1-5.1.2, Tables 14-17, PDF 14-15 (23.36-23.37) |
| $02 freeze frame | `02 PID frame#` | `42 PID frame# A [B C D]` | frame# $00 = the mandated freeze frame; PID $00 mandatory even with no freeze frame; with none stored PID $02 reports $0000 and other data "may not be valid" | §5.2.1, Tables 28-29, PDF 17 (23.39). The read-value tables are on the missing 23.40 |
| $03 stored DTCs | `03` | `43 D1hi D1lo D2hi D2lo D3hi D3lo` | "DTC#1, DTC#2, and DTC#3 are always present. If no valid DTC number is included the DTC values shall contain $00"; one or more frames; on J1850 an ECU with no DTC need not answer | Tables 38-39, PDF 18 (23.42); example Tables 44-48 and the note, PDF 19-20 (23.43-23.44) |
| $04 clear | `04` | `44` | Clears codes, freeze frame, monitor status and the counters listed; all ECUs shall answer key on engine off; an ECU that cannot clear with the engine running ignores the request on J1850 | §5.4.1-5.4.2, Tables 49-50, PDF 20-21 (23.44-23.45) |
| $07 pending DTCs | `07` | `47 D1hi .. D3lo` (as $03) | Current or last completed driving cycle; "independent of Service $03"; with no failures a response is permitted but not required on J1850 | §5.7, Tables 76-77, PDF 27 (23.51) |

**DTC packing (FACT for the standard, from the ISO 15765-4 copy):** two bytes per code; the
first two bits of the high byte give the system (Figure 14 shows 00 = P), the next two the first
digit 0-3, then three hex digits; $0143 is shown as P0143. §6.3.1 and Figure 14, PDF 44 (23.68);
the J1850 copy was on the missing 23.40-23.41. The values of C, B, U are SAE J2012's (cited by
J1979, not in the corpus): INFERENCE 01 = C, 10 = B, 11 = U, as `tests/ruth_obd.rs` decodes;
RUTH's code table holds 0xD451 (U1451, `r3-obd-selftest.md` §6.1).

### 2.3 Supported-PID maps (PID $00, $20, $40 ...)

PID $00 answers four bytes A-D: A bit 7 = PID $01, A bit 6 = $02, ... D bit 0 = PID $20; 1 =
supported. PID $20 covers $21-$40 the same way, $40 covers $41-$60, up to $E0. The tool keeps a
list per ECU and asks $20, $40, ... only while bit 0 of D of the previous map is set. FACT: Table
A1, PDF 60 (23.84); §5.1.1, PDF 14 (23.36); example Tables 18-22, PDF 15-16 (23.37-23.38). The
same maps serve $02 (Tables 28-29, PDF 17).

RUTH (FACT, SCP-1 = run 2): mode 01 PID 00 = `BF 9F B1 10`:

| Byte | Bits | PIDs offered |
|---|---|---|
| A = BF | 1011 1111 | 01, 03, 04, 05, 06, 07, 08 |
| B = 9F | 1001 1111 | 09, 0C, 0D, 0E, 0F, 10 |
| C = B1 | 1011 0001 | 11, 13, 14, 18 |
| D = 10 | 0001 0000 | 1C; bit 0 clear: no PID 20 map (PID 20 unanswered in SCP-1) |

Eighteen PIDs. Mode 02 PID 00 = `7F 98 00 00`: PIDs 02-08, 09, 0C, 0D (ten). Both maps equal
RUTH's tables 1:809F (22 rows) and 1:811D (11 rows) less the rows not offered: mode 01 rows 12,
15, 19 are in the table and not in the map (FACT, table bytes read 2026-11-28).

### 2.4 The PID rows for `definitions/obd/j1979-pids.toml`

Each row: J1979's definition (FACT for the standard, page given), RUTH's table row (FACT:
`pid, count, flags, address` at 1:809F / 1:811D; flags 0x01 byte, 0x02 word, 0x81 indirect list
at the address), and RUTH's answer in SCP-1 at a warm idle (59-70 s after the start, 88 °C) with
its decoding. "Map" = offered by PID 00.

| PID | J1979 name | Bytes | Scaling (J1979) | Range, unit | Page | RUTH row (1:809F) | RUTH answer, SCP-1 | Map |
|---|---|---|---|---|---|---|---|---|
| 00 | PIDs supported $01-$20 | 4 | bit-encoded, A7 = $01 ... D0 = $20 | — | A1, PDF 60 (23.84) | `00 02 02` words 0x1536, 0x1538 | `BF 9F B1 10` | — |
| 01 | Monitor status since DTCs cleared | 4 | A7 MIL (1 = on), A0-6 emission DTC count; B0-2 misfire / fuel / CCM supported, B4-6 their completion (0 = complete or n/a), B3 and B7 reserved 0; C0-7 catalyst, heated catalyst, EVAP, secondary air, A/C refrigerant, O2 sensor, O2 heater, EGR supported; D0-7 the same, completion (0 = complete) | — | B2, B3, PDF 61-62 (23.85-23.86) | `01 04 01` 0x1558-0x155B | `00 06 00 00`: MIL off, 0 codes, fuel system and CCM supported and complete, no non-continuous monitor (SCP-2 cycle 2: `04 06 00 00`, four stored) | yes |
| 02 | DTC that caused the freeze frame | 2 | J2012 DTC, $0000 = no freeze frame | — | B4, PDF 62 (23.86) | mode 02 only: `02 01 02` word 0x0852 | mode 02: `42 02 00 13 09` = P1309 | (02) |
| 03 | Fuel system status | 2 | A = system 1, B = system 2; one bit set: 0 OL (conditions not met), 1 CL, 2 OL (driving conditions), 3 OL (fault), 4 CL with an O2 fault; 5-7 reserved 0 | — | B5, PDF 62 | `03 02 81` list 1:810D = 0x155C, 0x0000 | `01 00`: system 1 "open loop, conditions not met", system 2 none (byte 2 is R0, always 0). **Stale**: see 2.5 | yes |
| 04 | Calculated load value | 1 | A × 100 / 255 | 0-100 % | B6, PDF 63 (23.87) | `04 01 01` 0x1540 | `57` = 34.1 % | yes |
| 05 | Engine coolant temperature | 1 | A − 40 | −40 to 215 °C | B6, PDF 63 | `05 01 01` 0x1542 | `80` = 88 °C (the routine's 88) | yes |
| 06 | Short term fuel trim, bank 1 (B: bank 3) | 1 or 2 | (A − 128) × 100 / 128 | −100 to 99.22 % | B7, PDF 63 | `06 01 01` 0x1544 | `83` = +2.3 % | yes |
| 07 | Long term fuel trim, bank 1 (B: bank 3) | 1 or 2 | as 06 | % | B7, PDF 63 | `07 01 01` 0x1546 | `80` = 0.0 % | yes |
| 08 | Short term fuel trim, bank 2 (B: bank 4) | 1 or 2 | as 06 | % | B7, PDF 63 | `08 01 01` 0x1548 | `81` = +0.8 % | yes |
| 09 | Long term fuel trim, bank 2 (B: bank 4) | 1 or 2 | as 06 | % | B7, PDF 63 | `09 01 01` 0x154A | `80` = 0.0 % | yes |
| 0C | Engine RPM | 2 | (256 A + B) / 4 | 0-16383.75 rpm | B8, PDF 64 (23.88) | `0C 01 02` word 0x0176 | `0B 62` = 728.5 rpm | yes |
| 0D | Vehicle speed | 1 | A | 0-255 km/h | B8, PDF 64 | `0D 01 01` 0x1554 | `00` = 0 km/h | yes |
| 0E | Ignition timing advance, cylinder 1 | 1 | A / 2 − 64 (0 at 128) | −64 to 63.5 ° | B8, PDF 64 | `0E 01 01` 0x1556 | `B3` = 25.5 ° | yes |
| 0F | Intake air temperature | 1 | A − 40 | −40 to 215 °C | B8, PDF 64 | `0F 01 01` 0x1557 | `5D` = 53 °C | yes |
| 10 | Air flow rate (MAF) | 2 | (256 A + B) / 100 | 0-655.35 g/s | B8, PDF 64 | `10 01 02` word 0x153E | `01 15` = 2.77 g/s | yes |
| 11 | Absolute throttle position | 1 | A × 100 / 255 | 0-100 % | B8, PDF 64 | `11 01 01` 0x154C | `2C` = 17.3 % | yes |
| 12 | Commanded secondary air status | 1 | one bit: 0 upstream, 1 downstream of first catalyst, 2 atmosphere / off; 3-7 reserved | — | B9, PDF 64 | `12 01 01` 0x03BC | `04` = off. **Answered although not in the map** | no |
| 13 | Location of O2 sensors (with PID 1D unsupported) | 1 | bit n: 0-3 = bank 1 sensors 1-4, 4-7 = bank 2 sensors 1-4 | — | B10, PDF 64 | `13 01 01` 0x154D | `11` = bank 1 sensor 1, bank 2 sensor 1 | yes |
| 14 | O2 sensor bank 1 sensor 1 (with PID 13) | 2 | A × 0.005 V; B = (B − 128) × 100 / 128 % short term trim of that sensor, $FF = not used in trim | 0-1.275 V | B11, PDF 65 (23.89) | `14 02 81` list 1:8111 = 0x154E, 0x1544 | `5D 74` = 0.465 V, −9.4 % | yes |
| 15 | O2 sensor bank 1 sensor 2 | 2 | as 14 | V, % | B11, PDF 65 | `15 02 01` 0x154F-0x1550 | `00 FF` = 0 V, not used in trim. **Answered although not in the map** | no |
| 18 | O2 sensor bank 2 sensor 1 | 2 | as 14 | V, % | B11, PDF 65 | `18 02 81` list 1:8115 = 0x1551, 0x1548 | `79 76` = 0.605 V, −7.8 % | yes |
| 19 | O2 sensor bank 2 sensor 2 | 2 | as 14 | V, % | B11, PDF 65 | `19 02 01` 0x1552-0x1553 | `00 FF`. **Answered although not in the map** | no |
| 1C | OBD requirements the vehicle is designed to | 1 | state-encoded: 01 OBD II (CARB), 02 OBD (EPA), 03 OBD and OBD II, 04 OBD I, 05 not OBD compliant, 06 EOBD, 07 EOBD and OBD II, 08 EOBD and OBD, 09 EOBD, OBD and OBD II, 0A JOBD, 0B JOBD and OBD II, 0C JOBD and EOBD, 0D JOBD, EOBD and OBD II, 0E-FF reserved | — | B13, PDF 66 (23.90) | `1C 01 01` cal 1:6848 = 04 | `04` = OBD I | yes |

Not offered and not answered (FACT, SCP-1): PID 0B (MAP, Table B8, PDF 64) and PID 20 (map
$21-$40). Mode 02 rows, SCP-1 (frame 00, the freeze frame RUTH took 4.5 s after the start for
P1309): PID 00 `7F 98 00 00`; 02 `13 09`; 03 `01 00`; 04 `70` = 43.9 %; 05 `7F` = 87 °C; 06
`A3` = +27.3 %; 07 `80`; 08 `A3`; 09 `80`; 0C `0E B6` = 941.5 rpm; 0D `00` (table 1:811D:
0x153A/0x153C, word 0x0852, list 1:8119 = 0x155D and 0x0000, 0x1541-0x154B odd, word 0x085E,
0x1555; the builder of the 0x154x copies is not read: `r3-obd-selftest.md` "Still open").

Two consistency checks in RUTH's table (FACT, table bytes): PID 14's trim byte is 0x1544, the
byte of PID 06 (bank 1 short term trim), and PID 18's is 0x1548, the byte of PID 08, as J1979
B11 means them (the trim the sensor drives).

For SC3 the PIDs 0A, 0B, 16, 17, 1A, 1B, 1D-1F and $20 up can be cited from the same tables
(B8 PDF 64, B11-B12 PDF 65, B14-B16 PDF 66) but no traced strategy offers them; a row without a
strategy run is FACT for the standard only.

### 2.5 Against RUTH, not assumed: where the 2002 edition may differ

FACT (PDF 3, 23.25): J1979 was approved December 1991, revised June 1994, completely revised July
1996 and revised September 1997; APR2002 supersedes SEP1997. Which edition RUTH's software
follows is UNKNOWN (no earlier edition in the corpus). RUTH against the 2002 text:

| Point | 2002 text | RUTH | Label |
|---|---|---|---|
| Header bytes | `61 6A F1` / `41 6B addr` | the same (SCP-1, SCP-2) | FACT |
| Seven data bytes at most | §4.2.2.1 | longest answer seven (`47 03 40 15 18 04 43`, SCP-2) | FACT |
| Three DTCs a frame, 0x00 fill | Tables 39, 77 | the same (SCP-2: `43 13 09 00 00 00 00`) | FACT |
| P2 ≤ 100 ms | Table 4 | answers 1.2-68 ms after the request; a list's second frame 66.8 ms after the first (SCP-1, SCP-2, SCP-4) | FACT |
| No reject for an unsupported functional request | §4.1.4.1 | PID 0B, PID 20 unanswered; modes 05, 09 ignored (0:4F78) | FACT |
| Mode 03 with no code | J1850: response optional | not answered (run 3 cycle 1; SCP-2 cycle 1) | FACT; a tool must stop at P2, not wait for an empty frame |
| PID 01 MIL during the bulb check | "shall indicate OFF during the key on, engine off bulb check" (B2) | 0x1558 bit 7 never set from the bulb check (`r3-obd-selftest.md` §6.5) | FACT |
| PID 1C values 06-0D (EOBD, JOBD) | listed | RUTH sends 04, in every edition's list | FACT; INFERENCE that 06-0D are post-1997 (EOBD dates from 2000, J1979 foreword PDF 3) |
| PID 04 | the 2002 page says manufacturers computed CLV "in a variety of ways" and gives a "more restrictive" definition | 34.1 % at a warm idle (SCP-1); RUTH's computation of 0x1540 not traced | UNKNOWN which definition RUTH follows |
| PIDs offered | the tool asks only PIDs of the map (Table 16 note "C") | RUTH answers 12, 15, 19, outside its map (SCP-1) | FACT; harmless to a tool that follows the map |
| Service $07 | "independent of Service $03" (§5.7.1) | RUTH's walk sends a record for 07 only when its stored bit is clear and its state is not 0 (0:5962-0:597F): a code that fails again after it is stored is in 03 and not in 07 (SCP-2 cycle 2: 07 unanswered with the cam sensor still open) | FACT for RUTH; UNKNOWN whether an earlier edition allowed it |
| PID 03 | the current fuel system state | `01` (open loop, conditions not met) at 59, 90 and 150 s while R5B = 0x02 (closed loop) and the phase profile reads closed-loop (SCP-3). The one writer found, 9:718D, stores R5B & 0x1F right after 9:7167 clears R5B bits 1 and 4, on the open-loop path | FACT for the answer and R5B; INFERENCE that 9:718D is the only writer (one hit in eec-dis linear listings of banks 0, 8, 9 for `[Re8+dc]` or 0x155C; a watch on 0x155C over a closed-loop entry and an exit would confirm) |

## 3. The tester defaults in `src/scp.rs` against J1979

| Constant | Value | Whose | Evidence |
|---|---|---|---|
| `TESTER_ADDRESS` | 0xF1 | **J1979** | §4.2.5, Table 11, PDF 13 (23.35) |
| `FUNCTIONAL_TYPE` | 0x61 | **J1979** (the byte); its bit meaning (priority 3, functional) is J1850's, not in the corpus | Table 11, PDF 13. INFERENCE for the bits |
| Functional target / answer function | 0x6A / 0x6B (not constants in `scp.rs`; given by the request and `listen`) | **J1979** | Table 11, PDF 13 |
| `PHYSICAL_TYPE` | 0xC4 | **RUTH / Ford**: the type byte of RUTH's own physical answers (descriptors 0x0C-0x22 at 1:7EB6) | `r3-obd-selftest.md` §2.2; J1979 defines no physical header, and "vehicle manufacturers shall not use the header bytes defined in SAE J1979 for any purpose other than diagnostic messages" (§4.2.5, PDF 13). What type byte a Ford tool puts on a physical request: UNKNOWN (runs used 0xC4; the model's filter reads only bit 2, `r3-obd-runs.md` §1) |
| `HEADER_PHYSICAL` | bit 2 | J1850's addressing bit (INFERENCE, as `scp.rs` says) | 0x61 and 0x41 have it clear, 0xC4 set: consistent |
| `DEFAULT_BIT_RATE` | 41 600 | **J1979** gives 41.6 kbit/s for SAE J1850 | Table 11, PDF 13 |
| `MAX_WIRE` | 11 (without the CRC) | J1850's twelve-byte frame (`scp.rs`); J1979 caps a diagnostic message at 3 + 7 = 10 before the CRC | §4.2.2.1, PDF 11. `MAX_REQUEST_DATA` = 8 lets a raw request exceed J1979's seven; harmless for raw Ford frames |
| The physical tester 0xF5 used in the runs and `tests/ruth_obd.rs` | 0xF5 | Ford's tool address is INFERENCE (`r3-obd-selftest.md` §7); J1979 puts other service tools in 0xF0-0xFD and CDAN2 gives the ODU as `Fxh` | §4.2.5, PDF 13; `scp-flash-and-debug.md` §2. RUTH answers whoever asked (0x1393 = sender, 0:503B) |
| In-frame response by the tester | its own address (`Node::listening`) | **J1979**: RSP = the responder's node address, required at 41.6 kbit/s | §4.2.8, PDF 13 (was INFERENCE in `scp.rs`) |

## 4. RUTH's modes, with the run behind each

Functional (receive index 1, 0:4EBE; requests `61 6A F1`, answers `41 6B 10`):

| Mode | RUTH | Run |
|---|---|---|
| 01 | PIDs of table 1:809F; unknown PID unanswered (0:4FD3) | run 2; SCP-1 (every row of §2.4) |
| 02 | PIDs of 1:811D, frame 00 | run 4; SCP-1, SCP-2 (`42 02 00 13 09`) |
| 03 | stored emission codes, three a frame; none: no answer (0:4EF1) | run 3, run 11; SCP-2 (`43 03 40 15 18 04 43`, `43 13 09 00 00 00 00`, 0x0872 = 4 before and after) |
| 04 | `44`, clear on the next pass (0x13B1 = 1, 8:739D) | run 5 |
| 07 | records not stored with a state, three a frame | run 3, run 11; SCP-2 (cycle 1 `47 03 40 15 18 04 43`, `47 13 09 00 ..`; cycle 2 none) |
| 06, 08 | in the dispatch (0:4F42, 0:4F75) | not run |
| 00, 05, 09, others | ignored | 0:4EC6, 0:4F78 (listing); not run |

Physical (receive index 0, 0:5037; requests `C4 10 F5`, answers `C4 F5 10`; the 19 modes of
1:7F8A; a mode not listed gets `7F mode 00 00 00 11`):

| Mode | RUTH | Run |
|---|---|---|
| 03 | as functional 03, answered physically; `7F .. 62` with none | run 6 |
| 13 | all codes (`53` + three a frame) | run 6; SCP-2 (`53 03 40 15 18 04 43`, `53 13 09 00 ..`) |
| 14 | clear (three bytes exactly) | listing 0:50D7; not run |
| 22, 23 | data by PID, memory | listing; not run |
| 31, 32, 33 | start, stop, results of routines 81 / 82 / 84 | runs 7, 8, 9 |
| 3F | tester present: R78 bit 0, timer 0x1750 = 0, `7F 3F 00 00 00 00` | run 10; SCP-1 (`7F 3F 00 00 00 00` +21 ms; R78 = 1 at +0.2 and +5.8 s, 0 at +6.4 s) |
| B1 | output-test state and other commands | run 9 |
| 99 (absent) | `7F 99 00 00 00 11` | run 6 |
| 25, 27, 2A, 2C, 30, 34, 36, 37, B0 | in the list | not run |

`stored_codes` (RAM through the ledger) after SCP-2: P0340, P1518, P0443, P1309, the same four
the wire gave by 03 and 13 (FACT).

## 5. DCL: the command that clears codes

Both strategies, traced from the command table to the handler and to the code list's reader:

| | CBAZA (ZA0; the same table and handlers in FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0: `dcl-research/runs/cmdtable.txt`) | X1L (`b35a6967`) |
|---|---|---|
| Table entry | 0x5D6E: `02 10 5B` → 0x5B10 | 0x452D: `02 30 43` → 0x4330 |
| Handler | `5b10 ldzbw R30,3e; divb R30,8; cmpb R31,R0; je; incb R30` → 8; `5b1d ldw R42,863; 5b21 stb R0,[R42++]; djnz` → zeroes 0x0863-0x086A; `ret` | `4330 ldzbw R30,24; divb; ...` → 5; `433d ldw R42,7c0; stb R0,[R42++]; djnz` → zeroes 0x07C0-0x07C4; `ret` |
| What the bitmap is | the 62-bit stored-code bitmap the 26 list builder reads (`2e06-2e5a`, `[R30+863]`, codes from 0x2AE8); index 0 sends 512 when Rde bit 6 (KAM failed) else 111 (`2e0e-2e1a`) | the 36-bit bitmap the builder reads (`2546-2573`, `[R1c++]` from 0x7C0, codes `[R1a+2299]`); first entry 15 when Rde bit 6 (`253d`) else 11 (`2540`) |
| Set and erase | set bit and zero the code's age `[R14+86d]` (`4051-405b`); age count and erase (`3e43-3e73`) | set bit, age `[R14+7c6]` = 0 (`2cd9-2ce3`; also `3a84-3a9f`); ages counted at `2bcb-2c05`, the bit cleared when an age reaches 0x50 = 80 |
| Other writers of the bitmap | `3e6e` (erase), `4056` (set), `407c` (the wide clear) | `2bf9` (erase), `2cde`, `3a9f` (set), `2d01` (the wide clear) |
| The self-test-line clear | `4079-4084` zeroes 0x0863-0x08AA (bitmap and ages), from the release path `2b95-2b9b` | `2cfe-2d09` zeroes 0x07C0-0x07E9, from `22ee-22f4` |
| Ledger | `[dcl.commands] c02` (FACT, ZA0 5b10) | `[dcl.commands] c02` (FACT, X1L 4330): already traced, the plan's "X1L's to read" is done |

FACT (handlers and the grep of each image's eec-dis linear listing 0x2000-0xFFFF for writes to the
bitmap): command 02 is the only command handler that writes the bitmap on either strategy, and
it clears the whole bitmap, i.e. every code 26 can report. It does not zero the age bytes; the
self-test-line clear does. INFERENCE (from the writers above): the leftover ages do not matter,
because setting a code zeroes its age (ZA0 `405b`, X1L `2ce3`, `3a84`). Command 02 touches only
the continuous-memory bitmap, not the self-test lists command 25 sends (ZA0 words at 0x072A, X1L
0x0382: `commands.md` §2); INFERENCE that each test rebuilds its own list.

Runs (FACT): DCL-1 (X1L): 26 → [15]; 02 echoed in frames 4 and 5, handler 0x4330, reply status;
26 → [15]; 0x07C0-0x07EB all zero before and after. DCL-3 (ZA0): 26 → [512]; 02 handler 0x5B10;
26 → [512]; 0x0863-0x08AA all zero.

**Why no run shows a list emptied (FACT, with its bound).** On every model power-up the KAM
signature check fails (X1L `3b97-3bc2`, ZA0 `5258-5270` set Rde bit 6), the bitmap reads empty
after it (DCL-1, DCL-3), and 26 sends 15 / 512 alone (`dcl_session.rs`
`faults_and_koeo_at_every_rate`; DCL-1, DCL-3). A bitmap code needs a second power-up with KAM
kept: `key_cycle` needs a key-cycle profile and neither ledger declares one (`capabilities =
["dcl"]`; the KAM range of each is not traced). Pokes would fake it and are excluded (AGENTS.md
simulation rule 1). Which faults set continuous codes with no plant is also not traced.

## 6. Lifetime of a stream, and a tool unplugged mid-list

### 6.1 DCL

| Case | What the strategy does | Label |
|---|---|---|
| Host stops sending 21 | A command sent in block N runs in block N + 1 (`commands.md` §2). In DCL-2 the host sent 21 in blocks 5, 6, 7: PID data came in blocks 6, 7, 8 (block 8's host slots silent). In block 9 the default block ran: FLR 2 (nibble = cal `[Rf6+9]` = 1), TCR 1 (only IW0), no status bytes, no data. DCL-3 the same on ZA0 (21 in 17-19, data in 18-20, default from 21). So the stream ends **one block** after the host's last 21: about 80 ms at 19200 (X1L, 12.5 blocks a second in DCL-1) and 160 ms at 9600 (ZA0, 6.25 a second) | FACT: DCL-2, DCL-3; default block X1L `412e-4150`, ZA0 `58f7-591a` |
| Host silent for long (a tool unplugged, the module powered) | Every block is the default block; the CART stays in CART mode at the rate Go CART set; no timeout returns it to UART mode. After 62 s silent, command 03 ran at once with no Echo Module ID or Go CART (X1L block 792, ZA0 block 401) | FACT: DCL-1, DCL-3 (60 s each). FACT that no CCR writer is a silence counter: ZA0's writers are power-on `216a`, Go CART `58a1`, the per-frame rate `59bc`, the pause `5a10` (`commands.md` §5). ZA0 counts 15 silent blocks only to drop the 46 arm byte (`58be-58ea`) |
| Unplugged during a code list (26) | The list stops with the next default block; X1L's list-ready flag (R49 bit 2) stays set, and error bit 14 stays after 26 stops | FACT: `dcl.md` §3.1 row "A list left from a code read" (X1L `4506-4517`, `22c3-22ce`); `commands.md` §7 bit 14 |
| Unplugged during KOEO / KOER (25 stops) | The module re-initialises 0.25-1.34 s after the last block that latched 25 (CART back in UART mode) and blocks that self-test until a power-on, unless the self-test line still requests | FACT: `dcl.md` §3.1 row "When command 25 stops"; `dcl_session.rs` `silent_host_restarts_the_module` |
| Unplugged during a 46 override or after 45 | 46: the table is zeroed in the block after the last 46 data; 45 then a silent block: bit 10 and the RAM-execute lock | FACT: `commands.md` §3, §4 |

### 6.2 SCP (RUTH)

| Case | What RUTH does | Label |
|---|---|---|
| A functional OBD-II request | No session: each request is answered alone; nothing times out | FACT: 0:4EBE dispatch reads no session flag (`r3-obd-selftest.md` §3.1) |
| Tool gone during a code list | The report walk sends one frame a pass until its cursor reaches the end; it reads only its cursor, end and the request flags (RC7, R8C copy), no tester state (0:5925-0:59D0). SCP-4: mode 07 with no acknowledging node: both frames went out, 66.8 ms apart, `acknowledged_by` null | FACT for the code and the model's run; the run rests on the model's unanswered status bit, which is a PLACEHOLDER (bit 6 against 5, `r3-obd-runs.md` §3); the code closes such a frame like an acknowledged one (0:3256-0:325D) |
| Physical session (after 3F or a seed) | Timer 0x1750 counts eighths; past 1:3708 = 0x30 (6 s) R78 bit 0, RC7 bit 0 (data packets) and the download state are cleared (0:4A08-0:4A1F). SCP-1: R78 = 1 at +5.8 s, 0 at +6.4 s | FACT: listing; SCP-1 re-confirms run 10. CDAN2 gives the ODU heartbeat as 3-5 s (`scp-flash-and-debug.md` §2), consistent |
| Self-test started on the bus, tool gone | Not run. The tests run to their end by the executive (`r3-obd-selftest.md` §5.2-5.3); results wait in 0x138C = 3 | INFERENCE from the code; a run with the tester removed needs SC2's disconnect |

## 7. SCP on an EEC-IV: the bus-controller scan

**Patterns** (byte regexes, address-free, so they match an EBC at any window; validated on RUTH
and CDAN4):

| Name | Bytes | Meaning | RUTH | FTE1 (CDAN4) |
|---|---|---|---|---|
| helper | `37 xx 07 c3 01 aa aa xx (0-2 bytes) f0 fa c7 01 aa aa xx` | `jnb B7,Rx` → `stw Rx,[abs]; ret` / `di; stb Rx,[abs]`: the register-access helper | 0:5A1E (in 0:5A1D) | file 0x7924 (1:9923) |
| reg54 | `b1 54 xx` then within 8 bytes `99 02` | `ldb Rx,54` ... `cmpb Ry,2`: read the chip-present register, expect 2 | 0:4976 | file 0x6851 |
| fn6A | `b1 90 xx b1 6a` | write register 0x10 = 0x6A, the J1979 functional address | 0:4997 | file 0x687B |

**Scope:** the rows of `research/09-calibrations/roms/public/catalog.tsv` by family: 115
`eec-iv` rows (115 distinct files by sha256: 103 of 56 KB, 10 of 32 KB, one of 57 360 bytes,
one of 8 KB; P3M, an 8065 image filed with them, included) and 76 `eec-v` rows as controls. The
four rows of family `unknown-layout` were not scanned. (The calibrations README counts 113
EEC-IV images; the catalogue's family column gives 115.)

**Result (FACT, static):**
- **`eec-iv`: 0 of 115 images match any pattern.** Also 0 of 115 hold a message descriptor of
  RUTH's form `[80-8F] [01-0F] 41 6B` (60 of 76 EEC-V images do).
- **`eec-v`: 76 of 76 match reg54**; CDAN4 (all members), CDAN6, CCAQA and CQAB1 also match
  fn6A; NGIC9 / NGICA / N9XJ6 / N9XL1 do not match the helper pattern, and their probe is the same
  sequence (NGIC9A5 8:ACD7: `ldw R3e,80c2`, register 0x54 = 2, node register 0x50 = 0x10). Every
  checked probe writes node address 0x10 (RUTH, FTE1, CBR2, PYAF2, BNQ0, NGIC9A5). FTE1 writes
  four functional addresses (registers 0x10-0x13 = 0x6A, 0x54, 0x93, 0x29) where RUTH writes two
  (0x6A, 0x93).

**Answer:** by these patterns no public EEC-IV image talks to an EBC. INFERENCE that no EEC-IV
module carried SCP: an 8061 strategy driving a different bus chip with different code would not
match, and the corpus has no BOA or Mondeo EEC-IV image (`technical-notes.md` §14.9 item 2).
The EEC-V side is now FACT for presence of the probe in every public image; what each family
does on the bus beyond RUTH is untraced.

## 8. RUTH-only in the SCP shape (so SC3 does not bake it in)

| Item | RUTH | J1979 or general |
|---|---|---|
| Physical type byte | 0xC4 on answers (and in the runs' requests) | not J1979; per strategy |
| Node address | 0x10 (0:4985) | per strategy; every probe checked writes 0x10, but the tool reads it from the answer's sender byte (plan §2) |
| Functional addresses | 0x6A and 0x93 (PATS) | 0x6A is J1979; CDAN4 accepts four |
| Session limit | 6 s (cal 1:3708 = 0x30 eighths) | a calibration value; J1979 has no session |
| General response | `7F mode a1 a2 a3 code`, six bytes, the code last; code 00 = done (a `7F` frame is not always a refusal: `7F 31 81 00 00 00` = started) | ISO 14230's negative response is three bytes, `7F SID code` (Table 9, PDF 12); J1850 OBD-II has none |
| Physical code lists | `53` / `73` + three codes a frame | Ford; the functional three-a-frame is J1979's |
| Frame spacing of a list | one frame per ~66 ms pass (0:4E4E task) | J1979 only bounds it by P2 = 100 ms |
| Service 07 | drops a code once stored (0:5962-0:597F) | 2002: independent of 03 |
| PIDs outside the map | 12, 15, 19 answered | J1979: the tool asks the map's PIDs |
| PID 03 | stale (§2.5) | current state |
| Freeze frames | one (frame 00) | J1979 mandates frame 00; more are optional |
| Self-test routines | 31 / 32 / 33 with 81, 82, 84; codes by 33 | Ford |
| Receive index 0, 1, 2 | the chip's match number in place of the header (1:7F7E) | model-internal; no front end sees it |
| Mode 04 with the engine running | accepted (run 5) | J1979 lets an ECU ignore it then |

## 9. Open items and UNKNOWNs

1. **J1979 printed pages 23.40-23.41** are missing from the scan (the J1850 service $02
   read-value tables and the $03 functional description). The ISO 15765-4 copy covers the DTC
   packing; a complete scan would close it.
2. **SAE J2012** (C / B / U bit values) and **SAE J1850** (header bit meanings, frame length) are
   cited by J1979 and not in the corpus: INFERENCE where used.
3. **The J1979 edition RUTH follows**: UNKNOWN; the 2002 points that could differ are in §2.5.
4. **RUTH PID 03 stale**: INFERENCE on its single writer 9:718D; confirm by a watch over a
   closed-loop entry and exit. SC3 must not compare PID 03 with the phase.
5. **RUTH PID 04's formula** (0x1540) and the builders of the 0x1536-0x155D copies: not traced
   (`r3-obd-selftest.md` "Still open").
6. **Mode 02 with no freeze frame**, mode 14, 06, 08, 22 over the bus: not run.
7. **DCL clear seen to empty a list**: needs a key-cycle profile (KAM range) for CBAZA and X1L,
   traced per strategy, and a fault that sets a continuous code on the bench. Until then
   `[dcl] clear` can carry FACT for the handler, with no run of its effect.
8. **When X1L and ZA0 count a code's age** (X1L `2bb0-2bc8`, ZA0 around `3e43`) and whether 80 is
   warm-ups: not traced.
9. **The physical request type a Ford tool sends** and its address (0xF5): UNKNOWN; a bus capture
   or a Ford tool document.
10. **The wire form** (source third, CRC by the chip) and register 0x44 bit 5 against 6: a bus
    capture (`r3-obd-runs.md` "Still open"); SCP-4's run rests on the PLACEHOLDER.
11. **The other EEC-V families' bus**: the probe is everywhere (§7); their receive dispatch,
    descriptors and modes are untraced, so `[scan]` stays per ledger with runs.
12. **An EEC-IV module with another bus chip**: outside these patterns; no image suggests one.

What this changes in the plan's later steps:
- **SC2:** a DCL disconnect leaves the module in CART mode with the default block; a reconnect
  while it stays powered needs no handshake (DCL-1, DCL-3), so Connect may probe with 03 before
  Echo Module ID. On SCP nothing on the OBD-II side times out; only the physical session does (6
  s). Unplugging mid-list does not stop RUTH's list.
- **SC3:** the 23 rows of §2.4 are the definitions file's first content. The "unmapped PID gets
  no answer" check must use a PID outside RUTH's table (0B or 20), not 12, 15 or 19. The SCP
  reader should stop a request at J1979's P2 (100 ms after the last frame), not wait for a count
  byte (J1850 has none) or an empty frame (03 with no code is not answered).
- **SC4:** three codes a frame is J1979's on 03 / 07; RUTH's 07 omits stored codes, which the
  plan's pending-then-stored test already fits. `7F` answers must be decoded by the profile (code
  in the last byte, 00 = done). `[dcl] clear = "c02"` is traced on both strategies; its run waits
  on item 7.
- **§7 of the plan:** "three codes a frame are RUTH's" should read as in §1 correction 2; the
  SCP-on-EEC-IV question of §1 is answered by §7 here.
