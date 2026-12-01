# Pins of GTAS4 (1GAA) and BABY: every pin the code touches, and the signals it lacked

Task: agent-tools.md section 6.2.1 for the two BOA ledgers. Output: `pins-gtas4.toml` and
`pins-baby.toml` (plain signal lines for `[signals]`), this note. Addresses are 1GAA's unless
marked BABY. Listings: `align/1GAA.lst` (walked), `align/1GAA_linear.lst`, `align/BABY.lst`,
`align/1gaa_baby.ann` (BABY's listing with each aligned 1GAA instruction, "; A <addr> same").

New signals, the same six in both images:

| Signal | Pin | Label | Use on the image |
|---|---|---|---|
| rpm_output | hso:0 | FACT (code); role UNKNOWN | never commanded ([0xD4B1] = 0, ignition type 4) |
| psps | bidi:0 | INFERENCE (A9L's name) | read: KOER and the DCL status word; idle adder and KOEO check off |
| cold_idle_sw | port_in:0x0930.5 | FACT (code); role UNKNOWN | read into Rc7.7; its only reader is off ([0xCBEC] = 0) |
| cold_idle_sw2 | port_in:0x092F.1 | FACT (code); role UNKNOWN | the same Rc7.7, ORed |
| unread_sw0 | port_in:0x0930.0 | FACT; role UNKNOWN | read into Rc7.2, which nothing reads |
| unread_sw2 | port_in:0x0930.2 | FACT; role UNKNOWN | read into Rc7.4, which nothing reads |

Check: a scratch copy of each ledger (`emulator/target/fragcheck/p6bpins/<folder>/ledger.toml`)
with the lines inserted inside `[signals]`, before the "Not used by" comment, loads, reverifies
(GTAS4 951 checks, BABY 975, all passed) and its `ledger` answer lists the six signals.
Script: the scratchpad's `p6b/pincheck.py` (it rebuilds the copies from the current ledgers).

## 1. Method

The four greps below over the walked listing, then the linear listing for code the walk misses
(the OCC script's inline data), then the same over BABY's listing with each hit checked against
the alignment:

- A/D: the scan table the conversion loop 0x4694 walks, and every write of the A/D command
  register R4 (`ldb R4,...`).
- HSI: every write of the HSI mask Rc and the dispatch on the changed bits (0x48A5-0x48F1).
- HSO: every write of the HSO command register Rd, with the value it takes, and the command
  bytes of the event tables (0x46F2, 0x4702-0x4757) the queue code 0x47FC loads.
- LSO and BIDI: every write of R46 and R47 (the images) and of R2 and R3 (the SFRs); the ports
  0x092F and 0x0930: every `[R0+0x92F]` and `[R0+0x930]`; then every reader of Rc6 and Rc7.

Counts are equal in the two images (13 Rd writes, 45 R46/R47 writes, 10 Rc7 reads, 17
external-I/O accesses, 4 R4 writes, 7 R2/R3 accesses), and every BABY hit aligns with 1GAA's
instruction, but two: BABY's fuel-pump output 0x8328/0x832C (LSO 7, signal fp, with an extra
hold while Rdd.5 and [0xCC9E] > [0x015E]); the pin is the same.

## 2. A/D (FACT, bytes and code)

Scan table 0x46C5 (BABY 0x479B, identical bytes): channel and result address, ending 0xFF:
1 → 0x010E, 2 → 0x010A, 3 → 0x010C, 4 → 0x011A, 7 → 0x011E, 8 → 0x0110, 9 → 0x0112,
10 → 0x0116, 11 → 0x0118, 12 → 0x0114. Channel 6 is converted alone (`ldb R4,6` at 0x382A,
0x491C, 0x5290; BABY 0x3900, 0x49FA, 0x536E). No other write of R4. Channels 0, 5, 13, 14 and
15 are never converted. Every converted channel has a signal (vcal, vpwr, occ, ego2, maf, tp,
ect, act, nds, ego1, pfe).

## 3. HSO (FACT, code and bytes)

Command bytes written to Rd, by channel (low nibble):

| Ch | Commands and sites | Signal |
|---|---|---|
| 0 | 0x10/0x00 at 0x4ABC (type-2 path) and 0x4ADA (RPM path); see below | **rpm_output (new)** |
| 1 | 0x11/0x01 at 0x4B0C (Rcb.3); OCC 0x3B00, 0x3B86, and the OCC script's direct test (0x3A09 → 0x3A86, code 629, channel 1, with [0xD700] = 2) | tcc |
| 2 | 0x12/0x02 at 0x4A96 (Re4.4) | dol |
| 3 | none | (none) |
| 4 | 0x54/0xC4, event table 0x46F2 (loaded at 0xA66F) | kts |
| 5 | 0x55/0xC5, table 0x4702/0x470A | saw |
| 6, 7 | 0x16/0x06, 0x17/0x07, tables 0x4712-0x4741 | inj1, inj2 |
| 8 | 0x98/0x88, tables 0x4748/0x4750 | isc |
| 9 | 0x19/0x09 at 0x4A71 (R47.7), 0x4267 | sto |
| 10 | 0x2A at 0x2162, 0x49C1, 0x4B3F: the 1 ms software timer | not a pin |
| 15 | 0x0F at 0xA850 (console, gated), 0xFF in table 0x4742 | not a pin |

The emulator models HSO pins 0-9 (`periph.rs` `hso_pins`); 10-15 are timers. BABY: the same
bytes in its tables 0x47C8-0x482D and the same immediates at its aligned sites.

**HSO 0.** Two command sites, both off in 1GAA and BABY:
- 0x4AC2-0x4ADA (BABY 0x4BA0-0x4BB8): with [0xD4B1] (BABY [0xD5B7]) not 0, 0x10 while Re4.7
  is set, else 0x00. Re4.7 is set at RPM x 4 >= [0xD4B4] and cleared at or below [0xD4B2]
  (0x972E-0x9748; p5b-idle-tcc's `scalar.rpm_output_on/_off`, 7000 rpm). FACT.
- 0x4A99-0x4ABF (BABY 0x4B77-0x4B9D): with [0xD4B1] = 0 and ignition type [0xD6F4] = 2, each
  time R2F.7 is set, 0x10 or 0x00 from R2F.6, which 0x8D19-0x8D46 set from Tcstrt against
  [0xC017], ACT against [0xC016] and Re4 bits 0-2. FACT.
- [0xD4B1] = 0 and [0xD6F4] = 4 (BABY [0xD5B7] = 0, [0xD81C] = 4): never commanded. What the
  pin drives is UNKNOWN on both paths: no OCC code, no A9L or ANY1 name at the aligned code.

## 4. LSO (FACT, code)

R46 is written to R2 at 0x4B45-0x4B4C (no other R2 write but the watchdog `xorb R2,0x40` at
0x4385, 0x438D, 0x4C1A, 0x4C22). R46 bits written: 0 (am1), 2 (evr), 4 (ss34), 6 (wac), 7 (fp),
plus the OCC toggles `xrw R46,0xC255` (0x3B71) and `orw R46,0x4001` (0x3D87), which touch only
those bits and R47's. Bits 1, 3, 5 are only cleared (`clrw R46` at 0x3AF2, 0x4444): never
driven. Same in BABY.

## 5. BIDI, ports 0x092F and 0x0930, and Rc7 (FACT, code)

**Writes.** 0x4B42-0x4B58: R47 |= 0x09 (bits 0 and 3 set on every pass); BIDI (R3) =
R47 & 0xEB; port 0x092F = (R47 & 0xEB) >> 2. So port 0x092F bit 1 = R47.3 (always 1), bit 3 =
R47.5 (never set), bit 4 = R47.6 (am2), bit 5 = R47.7 (sto_port); bits 0 and 2 are masked to 0.
BIDI bit 0 = R47.0 (always 1), bit 1 = R47.1 (canp). Only BIDI bits 0 and 1 are pins
(ANY1.md section 8.3).

**Reads.** 0x4BCF-0x4BEA build the switch byte, debounced with the HSI levels into Rc6/Rc7 at
0x4BED-0x4C0B:

| Rc7 bit | Source | Readers | Signal |
|---|---|---|---|
| 0 | BIDI bit 0 (R3 & 3) | 0x6696 → R27.4; R27.4 read at 0x4151 (KOER, A9L Powon/Powoff), 0x7BEC (DCL word 0x0502 bit 1), 0x91CE (idle adder, [0xCBEF] = 0), 0x38D7 (KOEO, [0xCBEF] = 1) | **psps (new)** |
| 1 | BIDI bit 1, the purge output read back | none | canp (output) |
| 2 | port 0x0930 bit 0 | none | **unread_sw0 (new)** |
| 3 | port 0x0930 bit 1 | 0x38E6 (KOEO 341), 0x8995 (spark) | octane |
| 4 | port 0x0930 bit 2 | none | **unread_sw2 (new)** |
| 5 | port 0x0930 bit 3 | 0x6742 (Re5.2, [0xD4B0] = 1); 0x2705, 0x2738 and 0x398B, 0x3999 (pump checks, [0xD757] = 0) | trans_sw |
| 6 | port 0x0930 bit 4 | 0x6751 (Rea.1, [0xCBED] = 1) | boo |
| 7 | port 0x0930 bit 5 OR port 0x092F bit 1 | 0x918B (cold-air idle adders, [0xCBEC] = 0) | **cold_idle_sw, cold_idle_sw2 (new)** |

Port 0x0930 bits 6 and 7 are shifted out by `shlb R51,2` (0x4BD4): never read. Rc6 (HSI
levels) is read at 0x675D (bit 3, STI) and 0x7BF8 (bit 7, the IDM line, into the DCL word
0x0502 bit 4). No byte or word read of Rc7 other than the debounce. The linear listing's other
"Rc7" lines (0x28B7, 0x28BA, 0x67BF, 0x67D7, 0x89E1, 0xA9CC) are data the walk does not reach.

Correction to p5a-idle's notes and `scalar.cold_idle_port_enable`: Rc7.7 is port 0x092F bit 1
**or** port 0x0930 bit 5 (the left shift by 2 puts port bit 5 in bit 7 before `orb R51,0x80`).

Observation for the ledger's `trans_sw` (no change made): port 0x0930 bit 3 is also the input
of the fuel-pump checks (A9L's Vip_fpmtmr at 0x2701; KOEO 542/543 at 0x398B-0x399C), all off
with [0xD757] = 0 (BABY [0xD87F] = 0).

## 6. HSI (FACT, code)

Mask (0x2194-0x21B2): 0x85 (bits 0 PIP, 2 BP, 7 IDM), plus bit 1 with [0xCEAA] not 0 (KI),
bit 6 with [0xD6F7] not 0 (CID), bit 5 with [0xC2EE] not 0 (VSS). Bits 3 (STI) and 4 (A/C) are
read as levels from Rb into Rc6. Dispatch 0x48AA-0x48F1. All eight lines have signals. BABY:
0x21BA-0x21D8, the same.

## 7. Other external I/O (not ports for `[signals]`)

0x0900-0x0903, 0x091F, 0x0920, 0x0927, 0x0928 and 0x092A are read and written by the DCL
link code (0x2158, 0x4C83-0x4E23, 0x5099, 0x7B95-0x7BAF; BABY aligned): the serial link's
registers (p7-dcl's `[dcl]`), not switch or driver pins.

## 8. The "Not used by" comment, corrected

GTAS4's (and BABY's, which still says "1GAA"):

```
# Not used by 1GAA (FACT): ad0, ad5, ad13-15 (not converted); LSO 1, 3, 5 (never written);
# HSO 3 (never commanded); port 0x0930 bits 6-7 (shifted out at 0x4BD4); port 0x092F bits 0,
# 2 and 3 (always written 0: masked, or R47.5 never set). HSO 0 has a signal (rpm_output),
# calibrated off. HSO 10-15 are timers, not pins.
```

For BABY replace "1GAA" with "BABY" and 0x4BD4 with 0x4CB2.

## Blockers

1. **UNKNOWN: what HSO 0 drives** (rpm_output), on both of its paths. Tried: the two command
   sites and their gates, OCC (no test of channel 0), A9L and ANY1 alignment (no name). Both
   paths are calibrated off on both images, so no run can show it.
2. **UNKNOWN: the switches on port 0x0930 bits 0, 2 and 5 and port 0x092F bit 1.** Bits 0 and 2
   have no reader; bit 5 and 0x092F bit 1 feed only the cold-air idle adders, calibrated off.
   Harness or a Ford pin chart would settle them.
3. **INFERENCE: psps** is the power-steering pressure switch by A9L's names at the aligned code
   (Psps_lvl, Powsfg, Powon/Powoff); the KOEO and idle uses that would show it are off.
