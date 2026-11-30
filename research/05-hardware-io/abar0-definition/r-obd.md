# ABAR0 (EXIT): trouble records, the lamp, the SCP diagnostic link and the keep-alive memory

Thread of `README.md` (the ABAR0 definition). Labels FACT / INFERENCE / UNKNOWN; addresses `bank:addr`, RAM unbanked.
Short-indexed offsets 0x80-0xFF are signed: `[R8a+a0]` is 0x0880 - 0x60 = 0x0820. Runs are `probes/o*.jsonl`,
run with eec-bench on a ledger that holds `proposed-obd.toml` (the session needs `[machine.scp]`, already in the
ledger, and the `[self_test]`/`[scan]`/`kam` entries for the stored-code and key-cycle commands). The proof is
`emulator/tests/exit_obd.rs`.

## 1. Records and the code table

- FACT: the code table is 1:5878, 166 words, P0106 (1:5878) to P1121 (1:59C2); the A/D list 1:59C4 follows. A record
  0x0900 + 2n belongs to word n: `sb3w R46,R2a,900; ad2w R46,5878; ldw [R46]` at 8:76A2-8:76AB and 8:8142-8:814B.
  Records 0x0900-0x0A4B.
- FACT: the reporter takes the record as inline bytes after `call 8:768F` and an action byte (`06 09 01` at 8:31DE is
  0x0906 = P0117; `02 09 01` at 8:303F), as FTE1's 8:708D (`boards/eec-v/stored-codes-v4r.md` §1). 8:80D7 and 8:827E
  take inline records too (the fuel pump codes at 8:8DA9-8:8E67).
- FACT (run o1-records): every record is 0x2800 after the KAM is initialised (byte 1 = 0x28, FTE1's count-down);
  a failed test gives 0x28C1 (byte 0: bit 7 reported, bit 6 failed this cycle, state 1); some codes store at once as
  0x00A0 (bits 7 and 5).
- FACT (run o9-twotrip, the cam sensor's connector pulled): P0340 (0x0938) is 0x28C1 in the first key cycle; after
  the key off and on it is 0x2801 (state 1 kept, bits 6-7 cleared); in the second cycle 0x00F3 (state 3, bits 4-7:
  stored). A third key cycle leaves 0x0033. So byte 0 bit 5 is the stored bit, state 1 pending: FTE1's layout
  (stored_layout `records`, 2 bytes, mask 0x20, code_format `obd2`).

## 2. Counts and what mode 03 lists

- FACT: 0x0820 (`[R8a+a0]`) counts the stored emission codes: mode 03 answers only while it is not 0 (1:7F4E-1:7F52)
  and walks the records 0x0900 up to the bound 0x09C4 (1:7F5A-1:7F66, the walk 1:89DD), the first 98 table words
  (P0106 to P0175). PID 01 byte A is 0x0820 in bits 0-6 with the lamp request R28 bit 7 (8:7875-8:787F into 0x0449).
- FACT (run o1-records): records past 0x09C4 take the stored bit too (P1000, P0231, P1754, P1270 0x00A0 at once,
  P1479 0x0020), but no generic request lists them; physical mode 0x13 lists every record with a state (runs o6-scan,
  o9-twotrip).
- So `[self_test] stored_count` is 98 (FACT): the session's stored codes are mode 03's (test
  `a_cam_fault_is_stored_over_two_key_cycles_and_cleared_by_mode_04`).
- FACT: 0x081A (`[R8a+9a]`) counts codes for the lamp (11-12 in runs o9), read only under lamp mode 2 (§3).

## 3. The lamp and the pump

- FACT: the lamp output is R61 bit 1 (set 8:78A4, cleared 8:78A8 and 8:8E76); R61 goes to the expander's LSO A each
  tick (1:6419-1:6423, `ldb R15,R49`). The lamp request R28 bit 7 is cleared at 8:784B and set only by the lamp mode
  byte [Rfe+1AC] = 1:577A: 2 lights it by the count 0x081A (8:7855-8:7872), another non-zero value by 0x083A bit 7
  (8:786F). In EXIT 1:577A = 00 (and the flash byte 1:577B = 00, 1:5778 = 00): **this calibration never lights the lamp
  for a code** (FACT; run o9-twotrip: six stored codes, PID 01 byte A 0x06 with bit 7 clear, R61 bit 1 clear).
  INFERENCE: a 1994 European calibration with no MIL duty.
- Not mapped: the ledger has no pin kind for an expander LSO A bit (`port_out` is limited to 0x0900-0x09FF and a read
  of 0x15 gives LSI A). A generic `expander output` pin would be needed; with the lamp never requested it changes no
  check, so `[self_test] mil` is left out.
- FACT, for the engine/bench thread: R60 bit 3 goes to the LSO port 0x02 (1:6419-1:6420) and is the fuel pump relay:
  set/cleared at 8:8D78-8:8D7D, with the pump-circuit records P0230/P0231/P0232 (0x09C6-0x09CA) set beside it
  (8:8DA9-8:8E67); on at key-on and off 1.2 s later with no engine (prime), on while it runs (runs p1-boot, e1-start).
  The pump monitor is Rab bit 6, the debounced LSI A byte (1:6452-1:6470, `ldb R49,R15`): with no monitor driven
  P0231 stores at once (run o1-records). The ledger has no pin kind for an LSI A bit either (`port_in:0x0017` is LSI B).

## 4. Keep-alive memory

- FACT: the boot clears 0x0034-0x0363, 0x0366-0x06FF, 0x1000-0x17FF, 0x0700-0x0714, 0x071E-0x0736 and 0x0740-0x0743
  (8:20CC-8:2107 through 8:232B, which stores words while R30 < R2e) and nothing else below 0x0C00 (0x0C00 up is the
  device window).
- FACT: 8:2724 checks 0x0829 = AA, 0x0866 = C6, 0x0A4C = 75 and the word 0x0826 within 1:424A-1:424C ([Rfc+2da], [Rfc+2dc]); on a miss it
  sets R58 bit 7 (KAM lost), writes the signatures and initialises (8:2754-8:279A, 8:FE69).
- FACT: the code references 0x071A and 0x073C (the islands the clears leave) and 0x0BAC-0x0BB0 (`ram_vars`, run o2).
- INFERENCE: KAM = 0x0715-0x071D, 0x0737-0x073F and 0x0744-0x0BFF (the uncleared spans below the device window; that
  the board keeps exactly these is hardware). Run o9-twotrip and the test: a key cycle keeps the signatures (R58 bit 7
  stays clear) and P0340's first trip.

## 5. The scan link

- FACT: the bus controller probe (README §8) configures functions 0x6A and 0x93 (registers 0x10, 0x11) and node 0x10.
  Functional requests 61 6A F1 are answered 41 6B 10 (runs o6-scan, o7-modes).
- FACT: the functional dispatch 1:7F16: mode 01 and 02 by the PID tables 1:5E06 and 1:5E7F (entries PID, size, kind,
  RAM address); mode 03 (§2); mode 04 clears (1:7F76, answered 44, test); mode 05 (1:7F91, O2 test results by TID;
  not run); nothing else: 06, 07, 08, 09 are not answered (run o7-modes).
- FACT (run o7-modes, warm): mode 01 answers PIDs 01, 03-09, 0C-15, 18, 19 (0C the engine speed x 4, 05 the coolant
  + 40, 10 the air in g/s x 100 = 0x114A x 45360 / 11453, README §5); PID 02, 0A, 0B, 16, 17 and above 19 are not
  answered. PID 00 answers 41 00 00 00 00 00: **no PID is announced** (its table entry 00 02 02 26 04 at 1:5E06; that it reads RAM 0x0426, never written in the runs, is INFERENCE).
- FACT (run o7-modes): physical requests to node 0x10 from 0xF5: 13 answers 53 and the codes, three a frame; 14 answers
  54 (with arguments 7F .. 12); 22 answers 62 for PID 11 00 (12 for 00 00); 23 answers 63; 25 and 3F answer
  7F .. 00; 31, 32, 33, 27, 36, 37, B1 refuse 22 at idle; 30 answers 31; 2A, 2C, 34 answer 12; the rest 11
  (not supported).
- Generic gaps (not EXIT's): the scan tool's live list reads the PID 00 map first, so it reads nothing on EXIT
  (run o12-scantool: `values` empty); its code read needs mode 07, which EXIT does not answer ("the strategy's answer
  to mode 07 is not traced"). Its self-test works (run o13-scanselftest). A scan tool that asks the PIDs without the map,
  and reads mode 03 alone, would serve this 1994 module.

## 6. The self-test over the bus

- FACT (runs o10-koeo, o11-selftest): physical 31 81 with the engine stopped is refused 7F 31 81 00 00 22 in the first
  seconds after key-on (at 0.5 s and 1 s) and accepted 7F 31 81 00 00 00 from about 2 s; 33 81 answers 7F 33 81 00 00
  22 until the results are ready, 18-20 s after the start, then 73 and the on-demand codes, three a frame, and 22 again
  on a second read; refused with the engine running (o7-modes, test). 31 82 at warm idle is accepted and its results
  are ready at the first read 2 s later (o11); refused engine off. 32 81 refused 22. RUTH's shapes
  (`ataff-definition/r3-obd-runs.md` runs 7-8); why EXIT's engine-running test ends in 2 s is UNKNOWN.
- The on-demand codes engine off (o10, o13): P1747, P0743, P0750, P0755, P0760 (the transmission's solenoids), P0135,
  P0141, P0155, P0161 (HEGO heaters), P1409, P1000, P0230, P0603 (the KAM initialised at this first power-up), P1754,
  P1124, P1101, P1460, P1474, P1479, P1705 (range not in P or N): pins the plant does not model (heaters,
  transmission, fans, the A/C cut-out, the range sensor), and P1124/P1101 at the plant's resting TP and MAF.

## 7. Code descriptions

- FACT (families `ford-obd2`, `sae-obd2-generic`): of the first 98 entries P0746, P0760, P0761, P0765, P1364, P1366,
  P1367, P1368 and P1403 have no description; of the others P1352-P1355, P1360-P1363, P1365, P1754, P1761, P1701,
  P1749 and P1769. `tests/code_descriptions.rs` lists only the images it names; the test `the_codes_with_no_description
  _are_these` holds EXIT's nine (the session's table is the first 98 entries). Adding EXIT to code_descriptions.rs'
  TABLES with these nine gaps is the parent's choice. The family is labelled INFERENCE (Ford's US book for a 1994
  European module).

## 8. UNKNOWN

- What each record byte 0 state above 3 means (FTE1: ageing paths); byte 1 reads 0x00 on a stored record here (FTE1
  0x80).
- The meaning of physical modes 22, 23, 25, 3F beyond their answers; mode 05's TIDs; the PID 00 map's RAM (0x0426,
  never written in the runs).
- The board's KAM ranges (hardware).
