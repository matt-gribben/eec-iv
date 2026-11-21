# HSI, STI and STO on the 8061, and A9L's KOEO self-test

**Date:** 2026-11-18. **Labels:** FACT / INFERENCE / UNKNOWN. **Status:** implemented in the emulator.

This is the consolidated spec the emulator's HSI, STI and STO support was built from. It was written by an adversarial cross-check of four independent research reports, which are kept in [`hsi-koeo-research/`](hsi-koeo-research/):

| Report | Topic |
|---|---|
| [`hsi-silicon.md`](hsi-koeo-research/hsi-silicon.md) | 8061 HSI unit from the Software Manual and HWREF |
| [`ports-sto-path.md`](hsi-koeo-research/ports-sto-path.md) | LSO / BIDI / off-chip ports, the STO path, HSO command format |
| [`a9l-selftest.md`](hsi-koeo-research/a9l-selftest.md) | A9L's HSI handling and KOEO code, from the listing and emulation |
| [`sto-format.md`](hsi-koeo-research/sto-format.md) | Ford self-test procedure and STO code format |

Emulator run logs referred to below are in [`hsi-koeo-research/runs/`](hsi-koeo-research/runs/).

## Implementation status (`../../emulator`)

| Spec section | Emulator | Test |
|---|---|---|
| §4.0 ADC/SBB Z from the result alone; CLR reads first; RETI runs one instruction before the next interrupt (SM 5-31) | `src/cpu.rs` | `adc_sbb_zero_flag_is_from_result_alone`, `clrb_of_hsi_data_register_pops_the_fifo`, `reti_runs_one_instruction_before_the_next_interrupt` |
| §4.1 HSI: sample 0x0B, mask 0x0C, 11-deep FIFO + holding register, pop on 0x0D read, HSI0/HSI1 pin interrupts, data-available interrupt, I/O status bits, square-wave pin generators | `src/periph.rs` | `periph::tests::{hsi_fifo_order_pop_on_data_read_and_overflow, hsi0_hsi1_interrupt_regardless_of_mask_and_masked_pins_do_not_capture, hsi_data_interrupt_on_each_transfer, io_status_live_bits_and_writes_ignored, reset_clears_hsi_hso_but_not_pins_or_generators, square_wave_generator_makes_captures, generator_time_tag_is_two_counts_after_the_edge}` |
| §4.2 STI = HSI3, 0 = self-test requested | `src/harness.rs` (`a9l_pins`) | `tests/a9l_koeo.rs` |
| §4.3 LSO latch with a change log; BIDI bits 0-1 only, reset low | `src/periph.rs` | BIDI: `io_status_reset_value_and_bidi_read`, `hso_pin_clear_bidi_input_and_ad_ground_channels`. The LSO log is exercised by `tests/a9l_koeo.rs` (decoded codes) |
| §4.4 HSO: `cmd & 0x3F`, 12-deep file plus holding register, channel rules, HSO pins 0-9 | `src/periph.rs` | `hso_channel_rules`, `hso_holding_buffer_takes_the_13th_command`, `hso_pin_clear_bidi_input_and_ad_ground_channels`, `io_status_live_bits_and_writes_ignored` (b0) |
| §4.5 A9L bench: BP square wave, in-range A/D, OCC and FPM models, KAM kept over a key cycle | `src/harness.rs` (`A9lBench`, `a9l_koeo_inputs`, `key_cycle`); external input ports in `src/bus.rs` | `tests/a9l_koeo.rs` |
| §4.6 STO decoder | `src/sto.rs` | `sto::tests::*` |
| §4.7 acceptance vectors | — | `tests/a9l_koeo.rs`: clean pass 11/10/11 fast and 11 11/10/11 11 slow; default inputs 22 23 34 67 79 81 82 85 87 84 / 10 / 15; STI open gives no codes |

`eec-run <rom> --a9l-koeo --prerun 3 --seconds 57` runs the clean KOEO and prints the decoded codes.

**Choices and known deviations:**
- External port 0x0930 is modelled only for A9L benches, and only bit 2 (FPM) is driven. Its other bits read 0, matching the validated runs; their real idle levels are UNKNOWN.
- A key cycle clears RAM outside KAM (0x0700-0x07FF on A9L). Real RAM is indeterminate at power-up.
- HSI0/HSI1 interrupt on both edges by default (`Periph::hsi_irq_rising_only` switches to rising only), because the polarity is UNKNOWN (C5).
- The FIFO holds 11 entries plus the holding register: 12 events in all, FACT (HWREF 5-3.7.5, PDF 81: 11 × 2 + 2 = 24 states to fill; [`io-timing.md`](./io-timing.md) §2.3). Row C20 below is this page's own numbering, not `io-timing.md`'s C20.
- Writes to I/O status (0x0A) are all ignored and counted (`io_status_writes`). Ford says b4/b5 can be written but advises against it; A9L never writes 0x0A.
- A reset keeps the interrupt mask and pending registers, as Ford's Table 5-7 says; only power-on (`Periph::new`) starts them at 0.
- A/D channels 13-15 read 0 (analog ground).

The review that checked this implementation (2026-11-18) also found and fixed: HSI capture tags from the pin generators were taken at the end of the instruction instead of at the edge; the HSO holding register was missing; and the STO decoder could be fed a silently truncated LSO log.

**What this does not prove.** All code lists come from the emulator running A9L's own code. They agree with the listing and with Ford's published code meanings, but nobody has compared them with a real module on a bench. The OCC model in particular is a bench invention that makes the output tests pass; it is not a description of the real OCC circuit.

---

# Adversarial cross-check: HSI/STI/STO for A9L KOEO (8061)

> **Pre-implementation record.** Sections 0-3 describe the emulator as it was *before* this work: "today" and "the repo" there mean the old code (an 8-entry HSO CAM, 0x0B reading 0, side-effect-free SFR reads, 0x0930 as plain RAM, sticky ADC/SBB Z). Every gap listed in §3 is now closed; see the Implementation status table above.

Citation key: **SM** = EEC-IV_Software_Manual.pdf, **HWREF** = EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf, **GUFB** = research/10-sources/pdfs/GUFB-strategy-book.txt (cited by text line), **SMP** = self_test_standard_motor_1998, **CL98** = research/10-sources/pdfs/ford_eectch98_cloud_1998.pdf (cited by PDF page), **LST @xxxx** = emulator/testdata/A9L_lst.txt, **ROM** = A9L.bin (file offset = address − 0x2000).

**On the emulator runs.** Every timing or code list marked EMU is something the emulator produced. It is not a hardware fact. Both scratch harnesses (the A9L one is kept as `hsi-koeo-research/runs/scratch_koeo_harness.rs.txt`) share the repo CPU core, so the fact that they agree does not validate that core.

## 0. Summary

1. **The ADC/SBB Z-flag rule in the CPU is the only thing that stops KOEO completely.** I re-checked it.
   - Ford contradicts itself. SM Table 3-4 (PDF 56, Ford 3-14) says the Z flag is the result ANDed with the previous Z. The SBBB and SBBW pages (PDF 170 and 172, Ford 3-128 and 3-130) and the ADCB and ADCW pages (PDF 60 and 62, Ford 3-18 and 3-20) all say "One if result is zero; else zero."
   - I scanned A9L for every ADC/SBB followed by a Z-dependent jump (je, jne, jgtu, jleu, jgt, jle) before the next flag-setting instruction. There are exactly three: @23db→23e1, @2660→2666 and @3481→3484.
   - All three are `sbbb hi; [jb B7]; jne; cmpw lo,thr`. That code only makes sense if Z comes from the SBBB result alone. No site in A9L needs the ANDed rule.
   - Resolution: **INFERENCE (strong): SBB sets Z from its own result.** For ADC it is UNKNOWN, because A9L has no ADC site where Z decides a branch. Use the result-only rule for ADC too, since that is what the instruction pages say.
2. **The 0x0B HSI sample register returned 0 before this change.** For A9L that means STI is permanently grounded, so every boot enters KOEO at about 13 ms (EMU, two harnesses).
3. **Once those two are fixed, a clean pass also needs these external inputs:**
   - a BP square wave on HSI2;
   - an OCC voltage on A/D channel 3 that follows the actuator outputs;
   - FPM on bit 2 of 0x0930, following the pump output (LSO bit 7);
   - correct A/D values on channels 7, A and C;
   - KAM 0x700–0x7FF kept across emulated key cycles.

   The HSI FIFO itself is only needed to feed BP.
4. **None of the open silicon UNKNOWNs affects A9L KOEO.** That covers the HSI0 edge polarity, whether the FIFO holds 11 or 12 events, the n+1 vs n+2 time tag, and HSO codes A–E without bit 5 (section 5).

## 1. Contradictions and how I resolved them

| # | Topic | Side A | Side B | Re-check | Resolution |
|---|---|---|---|---|---|
| C1 | ADC/SBB Z | SM Table 3-4 (PDF 56): *"…set to the "Zero-Condition" of the result ANDed with the previous Z-Flag."* The repo followed this before the §4.0 change; it now uses result-only Z. | Instruction pages (PDF 60, 62, 170, 172): *"One if result is zero; else zero."* | Scan of A9L as in §0. Under the ANDed rule @3484 falls through only if the whole 24-bit difference is 0, so the STO stalls. EMU in both harnesses: result-only Z produces full code trains. | **INFERENCE (strong): result-only for SBB.** ADC: UNKNOWN; use result-only. |
| C2 | What advances the HSI FIFO | SM 5-14 (PDF 246) and HWREF 5-25 (PDF 81) say the same thing: *"Data will not transfer from the [FIFO] stack into the [buffer/registers] until both registers have been read by software."* | HWREF 5-3.7.4 (PDF 81): *"Upon reading the data holding register, bit 2 in the I/O status register is cleared and the next oldest data item in the stack, if any, is transferred"*. | **New evidence:** the flush loop @20f2–20f9 (`jnb B2,Ra; ldb R0,Rd; nop; sjmp`, reading 0x0D only) also runs on the warm-reboot path. 8440 does `call 2032` (Reset_All), and Reset_All falls through to 20f0–20f9 with no `ret` in between (FACT, LST). That reboot happens on KOEO exit, while BP entries may still be queued. Under the strict "both registers" reading, the 0x0D read would clear b2 without a transfer. Read_hsi only runs when b2=1, so HSI input would then be dead until the next hard reset. | **INFERENCE (strong): a byte read of 0x0D alone clears b2 and triggers the transfer.** An optional strict mode can log a 0x0D read that was not preceded by a 0x0E read. |
| C3 | HSI read order, Ford vs A9L | Ford: read time (0x0E word) first, then data (0x0D byte). | A9L Read_hsi: @2544 `sb3w R84,R8c,Re` (word read of 0x0E), then @2553 `ldb R83,Rd`. | **No conflict.** The 8096 order (status, then time; the time read pops) is a different chip. | FACT |
| C4 | Which pins raise HSI0/HSI1 interrupts | a9l-selftest scratch model: any **enabled** edge sets pending bit 7. Its "25,471 bit-7 interrupts" were BP edges. | hsi-silicon: the HSI0/HSI1 **pins only**, regardless of 0x0C. | SM 5-15 (PDF 247): *"Any transition on HSI0 or HSI1 will set a corresponding interrupt pending bit … even if the input is disable (masked)"*. SM Table 5-5 (PDF 259, 5-27): HSI#1 is *"generated only when a transition occurs on the HSI1 pin"*. HWREF 5-3.7.6 (PDF 81): *"directly fed to the interrupt controller"*. | **FACT: pin 0 → pending bit 7, pin 1 → pending bit 6, nothing else.** The a9l model was wrong. Its `run_nohsiirq.txt` shows KOEO passes on polling alone (EMU). |
| C5 | HSI0/HSI1 edge polarity | Table 5-5: *"transition in either direction occurs on the HSI0 pin"*. | HWREF 5-3.11.1 (PDF 95): *"The transition detector … detects the rising-edge"*. | Not settled by any source. | **UNKNOWN.** Default to both edges behind a flag. Not relevant to KOEO: no PIP edges, and pending bit 7 is only consulted together with HSI_Sample.0 @3534. |
| C6 | Pending bit for HSI data available | HWREF 5-3.7.7 (PDF 81): *"Bits 4(Input Data Available),6(HSI1), and 7(HSI0) may be set"*. | Table 5-5: "priority 3". ROM vector at 0x2016 (= 0x2750, I_Ignore). Repo `irq::HSI_DATA = 3`. | ROM bytes at 0x2010–0x201F: 2751 273d 2750 2750 2750 25b9 2750 272b. | **FACT: bit 3.** "Bit 4" in HWREF is a typo. |
| C7 | A9L HSI mask | hsi-silicon: "0x87, OR 0x20/0x40" (leaves out the Kihp branch). | a9l-selftest: 0xC5. | @2101 0x87; @210a 0x85 if Kihp=0; @2113 \|0x20 if Hpcid≠0; @211c \|0x40 if Vstype≠0. ROM: Kihp[0x947A]=00, Hpcid[0x9E66]=00, Vstype[0x8EA1]=01. | **FACT: 0xC5** (PIP, BP, VSS, IDM). STI (bit 3) is never enabled, so it never makes FIFO entries. |
| C8 | STI logic level | Listing comments at 6e7a, 6e9b and 6eb8 ("STI input is low/high") are inverted. | Code @3bf8–3bfe: `orb R2b,20; jnb B3,Rb,3c01; an2b R2b,df`. GUFB l.57107: *"STIFLG = Flag indicating the state of STI (1 -> low, Self-Test requested; 0 -> high, Self-Test not requested)."* | All four reports agree on the code. | **FACT: Stiflg = NOT 0x0B bit 3. Self-test requested ⇔ 0x0B.3 = 0.** Pin low = connector grounded is INFERENCE (GUFB's "low"; SMP p.1 "connect this terminal to a good ground"). |
| C9 | LSO address, STO bit, polarity | — | — | SM 5-22 (PDF 254): *"memory-mapped at address location ^0002 … When a bit is set to "1", the corresponding output is set high"*. Bit 5 = Sto_state, from @3521 `orb R46,20` (comment "MIL ON") and @25fe `ldb R2,R50`. | **FACT: SFR 0x02 bit 5; 1 = STO active / MIL on.** Lamp lit = STO wire pulled low: INFERENCE (SMP p.2 voltmeter from B+ to STO). The driver circuit is UNKNOWN. |
| C10 | List of LSO writers | ports-sto-path: bit 6 is touched only at 26fb, 2703 and 272c. | — | Also `xorb R2,40` at @3151, @3158, @83aa and @83b2. | Minor correction. These all touch bit 6 only, so the "bit 5 changes only at @25fe" conclusion stands (FACT). |
| C11 | Gap before and after the separator | SMP p.2: *"A pause of approximately 5 to 7 seconds followed by a single flash"*. CORPUS: 6–9 s. | A9L: 18 cells (9.0 s) before, 11 cells (5.5 s) after. | EMU `run_clean_kam_70s.txt`: last on-demand pulse ends 23.874 s, separator at 32.874 s (9.0 s), separator ends 33.374 s, next pulse at 38.874 s (5.5 s). Fast block: 60 ms and 55 ms. | **A9L listing governs. FACT for the cell counts (LST); EMU for the times.** |
| C12 | Emulated default code list | ports-sto-path: "22, 23, 34, 67, **77**, 81, 8x". | a9l-selftest: "22 23 34 67 **79** 81 82 85 87 84 \| 10 \| 15". | I re-decoded the ports log `run_nonsticky_long.txt`. Fast block: `22 23 34 67 79 81 82 85 87 84 1(0) 15`. | **The ports report's "77" is a decoding error. The list is 79.** 77 is a KOER-only code (GUFB 24-2). |
| C13 | When the fast block starts | ports: "102 ms – 7.36 s fast burst". | a9l: fast block at 9.63 s. | The ports log has the hyper burst at 102–108 ms and the fast block at 5.672–7.358 s; the report merged them. The 4 s difference: in the default-input run, code 87 is set, and @79b4 `jnb B0,Rc4` → @79b7 skips Sub68/Sub69 (2 × 2 s pump test). | **Explained. FACT (LST) and EMU.** |
| C14 | KOEO step index R38 | sto-format: Test1 = 2, Sub45 = 7. | a9l-selftest: Test1 = 3, Sub45 = 8. | The table at @7168 is a word table and @716c is the parameter word of Sub102 (Sub102 does R38 += 2). The a9l log shows `Test1 R38=03` and `Sub45 R38=08`. | **a9l-selftest is right.** sto-format is off by one from Test1 onward. |
| C15 | Cause of the STO stall and the "time column suspect" claim | sto-format offered three candidate causes, and said Vip_enable was set at about 2 s in the ports sticky run. | — | The sticky run (`run_grounded.txt`, 2.0 s long) ends with R2a=04. In the result-only-Z runs the timeline matches a 4.0 s Vip_enable (a9l log: Sub102 at 4.0099 s; ports: fast block at 5.67 s). | **Stall cause: the Z rule (EMU, two harnesses).** The early Vip_enable under sticky Z is probably the same bug distorting Putmr (INFERENCE, not traced). |
| C16 | MAF (channel 6) as a KOEO input | sto-format lists channel 6 among the required A/D values. | a9l-selftest: not sampled while cranking. | @3531 `jb B7,Ra1,3541` skips MAF_rd_calc when Cranking=1. | **FACT: channel 6 does not matter in KOEO.** EMU: ch6=0x3FF gives no code. |
| C17 | BP interval unit | sto-format: left open. | — | @257b calls Bap_inth on every entry where bit 2 changed. @3593–3598: BAP_Intvl = Event_time − Last_bap. Every edge makes an entry (C4, §4.1). GUFB l.48231: *"Set MDELTA = Time since last transition"*. | **FACT: the interval is a half period.** Window 1200–1783 ticks (ROM 0x8F5C/0x8F5E) = 2.88–4.28 ms between edges. |
| C18 | Vbpmax | sto-format: "154 ms". | a9l-selftest: 0x9A in 1/1024 s. | @7899 `cmpb R42,[Rf2+116]` is a byte compare; Rf2 = 0x8E5A (ROM @2024), so 0x8F70 = 0x9A = 154. | 154 counts ≈ **150 ms** if Baptmr counts in 1/1024 s (unit is INFERENCE from a9l). |
| C19 | HSO channels A–E | Fig 5-9 (PDF 249): *"Unassigned, but If coded In a command with bit 5 set, an 'Output Interrupt #1' will be generated at specified time."* | Text, Ford 5-18 (PDF 250): *"…will generate "Output Interrupt #1" (high priority) if written to the port"*. Table 5-5 (PDF 259): *"…if an output command is written … with any channel selected between channels 10 thru 14."* | — | **UNKNOWN. Has no effect on A9L**, which always uses 0x2A (bit 5 set) @2124, @25c2, @3490. |
| C20 | FIFO depth | a9l-selftest: "at least 6". | hsi-silicon: 11 FIFO slots plus a holding buffer. | SM 5-12 (PDF 244): *"can temporarily store up to eleven input events"*. SM Table 5-3 (PDF 241): "11x24-bit FIFO stack". | **FACT: 11 slots** plus the holding buffer, **12 events in all** (HWREF 5-3.7.3, 5-3.7.5, PDF 80-81; [`io-timing.md`](./io-timing.md) §2.3, where C20 is a different item). EMU worst case in KOEO: about 5 entries (17 ms with interrupts off @827d at 318 edges/s). |
| C21 | Names of codes 81/82 | GUFB 26-18 vs GUFB 30-3 (they swap AM1/AM2). | — | — | Use the port bits: 81 = R47 b4, 82 = R47 b3 (LST). |
| C22 | Cloud HSI description | CL98 p.8: per-pin edge selection, interrupt on first entry or FIFO-full. | Ford 8061 manuals. | — | **Do not use Cloud here (INFERENCE: 8096 material).** hsi-silicon's resolution stands. |

## 2. FACT claims whose citation did not check out (corrected or downgraded)

**a9l-selftest**
- Table 3-4 is SM **PDF 56** (Ford 3-14), not PDF 54.
- SBBB is **PDF 170** (Ford 3-128 is right).
- ADCB and ADCW are **Ford 3-18 and 3-20 (PDF 60 and 62)**, not 3-110 and 3-112. The quoted wording is correct.

**ports-sto-path**
- CL98 LOS "Self test output ON" is at **PDF p.25** (research/10-sources/pdfs/ford_eectch98_cloud_1998.pdf), not "~53".
- The list of LSO writers was incomplete (C10).
- The code "77" is wrong (C12).
- "Fast burst 102 ms – 7.36 s" is two separate events (C13).

**sto-format**
- R38 numbering is off by one (C14).
- MAF is not a KOEO input (C16).
- "Vbpmax = 154 ms" is 154 counts ≈ 150 ms (C18).
- Its RUN-based stall analysis is superseded (C15).

**hsi-silicon**
- The mask list leaves out the Kihp branch (C7).
- "SM 5-16" for the 12-deep HSO file: the sentence I found is on **SM 5-17 (PDF 249)**: *"a 12x24-bit word output command file"*.

**Confirmed verbatim**
- SM PDF 240, 241, 244, 246, 247, 249, 250, 254, 259, 266, 267 (Table 5-7: I/O Status "11001000", LSO "Cleared — All outputs set low", HSI FIFO "Emptied", Transition Mask "Cleared", Interrupt Mask "Not Cleared", BIDI "111111XX … Outputs set low").
- SM PDF 91 (CLRB note).
- HWREF PDF 68 (width rule), PDF 80 (overflow "three or less empty"), PDF 81 (5-3.7.4 to 5-3.7.7), PDF 95 (rising edge).
- HWREF PDF 34: *"^0930 — Hardware Calibration Select Port"*, *"^092F — Bidirectional Off-Chip I/O Port"*. PDF 27 also lists 0930/0931 as the 8762/8763 ROM PORT.
- GUFB STIFLG (l.57107), "SEND TWO 2MS PULSES ON STO / 2MS BETWEEN PULSES" (l.60121), MDELTA (l.48231, 55130).
- SMP: "good ground", "approximately four-seconds", "5 to 7 seconds", voltmeter wording.
- All listing addresses quoted in §1, and the ROM calibration bytes (0x947A, 0x9E66, 0x8EA1, 0x8F5C/5E, 0x8F70, 0x8EAC, 0x8EBE/C0, 0x8ECD/CE, 0x947B, 0x941C/D, 0x9E65, 0x9E61, 0x9E5C).
- ROM word checksum of 0x2000–0x9FFE = 0x0000.

**Not re-checked (keep their labels; nothing in the spec depends on them)**
- HWREF Table 5-7 page image, Cloud Table 14, the 8096/80C196 citations, CL98/CL97 pin numbers, HB p.41, the DUCE tables, the CC glossary "MDELTA" entry.

## 3. Gaps that would block HSI + STI + STO + decoder + A9L KOEO, with best answers

1. **Z rule.** Set ADC/SBB Z = (result == 0). Note in the code that this contradicts SM Table 3-4. *Blocker.*
2. **0x0B returns 0.** Make 0x0B return the live pin byte from the harness.
   - Default 0xFF for a normal key-on (STI open).
   - Use 0xF7 to request KOEO (EMU: 0xF7 and 0x00 both pass, provided PIP/VSS/IDM stay static).
   - *Blocker.*
3. **SFR reads had no side effects before this change** (`read_sfr` = `peek_sfr`).
   - The 0x0D pop must live only in `read_sfr`. The disassembler and trace must use `peek`.
   - The CPU must actually perform the source read even when the destination is R0 (@20f5 `ldb R0,Rd`).
   - CLR/CLRB must do a dummy read first (SM PDF 91). A9L never CLRBs 0x0D, so this does not block A9L.
4. **Word reads of 0x0E/0x0F.**
   - `bus.read16` splits into two `read8` calls. That is fine as long as the "byte read of a word-only SFR returns 0xFF" rule (HWREF PDF 68) is **not** applied per byte. If you implement that rule, route word accesses to SFRs as a single width-aware call.
   - A scan of A9L found **no** width-mismatched SFR accesses: 0 hits, with a positive control on 0x0D returning 9 hits. You can leave the rule out for now.
5. **HSI FIFO.** It is needed only to deliver BP edges, so a simple model is enough (§4.1).
   - A9L drains the FIFO by polling Read_hsi every 1 ms (@269c, @26a4, @26bb; each guarded by IO_Status b2).
   - Interrupt bit 3 is masked (INT_Mask 0xA1 @20fe) and vectors to `reti`.
6. **BP stimulus on HSI2.** Otherwise code 22. Use an edge every 2.88–4.28 ms; EMU used 15,700 states = 3.14 ms (159 Hz square wave).
7. **A/D values and OCC.** Otherwise codes 23/53/63, 31–35, 67/79 and 81/82/85/87/84.
   - OCC (channel 3) must change by ≥ 0x0780 left-justified (30 counts) when each tested output toggles.
   - That includes the software-PWM'd LSO b2 (EVR) and LIO b1 (CANP).
8. **0x0930 was plain RAM before this change and read 0**, which gives code 96.
   - Map 0x0930 as an input byte. Bit 2 = FPM = LSO latch bit 7 (pump).
   - It is the HWREF "Hardware Calibration Select Port" / ROM port. That FPM is wired to it is INFERENCE from @26bd–26e9 and EMU.
   - Bits 5–7 are UNKNOWN; return 1. (Superseded: the implementation drives only bit 2 and reads the rest as 0, matching the validated runs; see "Choices and known deviations".)
   - Writes to 0x092F can stay as RAM; A9L only writes it.
9. **KAM persistence.** Keep 0x700–0x7FF across emulated key cycles.
   - With an invalid signature (0x700=AA, 0x7B0=C6, 0x7E2=75 checked @235d–2392), the continuous section reads 15 instead of 11.
   - Ford GUFB 30-2 says 15 in continuous memory means "ROM TEST FAILED/KAM IN CONTINUOUS".
10. **ISR timing during STO.** The STO compare (@347d–3484) only fires when the remaining time is between 0 and 0x4E3 ticks (3 ms).
    - If the 1 ms HSO tick slips by more than about 3 ms while a code is being sent, the 24-bit difference goes negative (hi8 = 0xFF, so `jne` is taken). STO then freezes until Sto_time comes round again on the 24-bit timer (about 40 s). This is FACT from the code.
    - So the HSO CAM must not drop or delay channel-0xA events. Matching only when `time == now` is fine as long as every timer tick is evaluated.
11. **Two concurrent 0x2A entries in the HSO CAM** (periodic + STO-timed). The repo's 8-entry CAM already handled this. Depth 12 and the 0x0A b0 full flag were correctness items, not blockers (both now implemented).
12. **STO observation.** Log every change of bit 5 of the 0x02 latch with the state count.
    - Time = states / 5 MHz: a 15 MHz crystal and 3 clocks per state. The timer counts *"once every twelve machine states"* (HWREF 5-21, PDF 77), which gives 2.4 µs.
    - In A9L only @25fe changes bit 5.
13. **Harness STI hold.** Releasing STI (0x0B.3 → 1) while in KOEO reboots via @8440. If codes are being sent at that moment, KAM codes are cleared first (@6e6b–6e74 → 77a0). Keep STI grounded for at least 60 s.
14. **Keep PIP static.** Cranking (Ra1.7) must stay 1. It is cleared only by RPM/PIP-count conditions (@37a1), and KOEO aborts if it clears (@6e66).

## 4. Consolidated emulator spec (8061, A9L KOEO)

### 4.0 CPU
- **ADC and SBB, byte and word: Z = (result == 0).** INFERENCE (strong) for SBB, from C1. ADC: UNKNOWN, set to match.
- **CLR/CLRB:** read then write zero. FACT, SM PDF 91.
- **Every RMW on an SFR counts as a read**, e.g. @3449 `an2b R8,7f`, @2113 `orb Rc,20`, @26fb `xorb R2,40`. FACT, the instructions themselves.

### 4.1 HSI (SFRs 0x0A–0x0F)

**State**
- `pins: u8`, set by the harness. `sample` = `pins`; latency of 2–16 states can be ignored (HWREF PDF 81).
- `mask` (0x0C).
- `fifo`, capacity 11, holding entries of (u8 pins, u16 time).
- `hold_data`, `hold_time`, `hold_valid`.

**Pin edge**
- Pin 0 → pending bit 7; pin 1 → pending bit 6. This ignores 0x0C and the 0x08 mask. FACT (SM PDF 247, 259; HWREF PDF 81). Both edges by default; the polarity is UNKNOWN (C5).
- If `mask & (1<<pin)`: capture (sample, timer + 2).
  - Both edges capture. FACT, SM PDF 244: *"A transition in either direction … allows the port to capture the state of all inputs"*.
  - The tag is 1–2 counts late. FACT, SM 5-13 / Fig 5-7. Use +2 (choice); A9L subtracts 2 @2548.
  - Data byte = all 8 pin levels, including masked ones. FACT, SM 5-13 (PDF 245): *"loads the current state of all HSIs"*. (The 8065 stores 0 for masked channels; do not use that here.)
  - If the FIFO already holds 11 entries, drop the new one. FACT, HWREF PDF 80: *"subsequent FIFO load requests are ignored"*.

**Transfer** (whenever `!hold_valid` and the FIFO is not empty)
- Pop into `hold_*`, set `hold_valid`, and set pending bit 3 on every transfer. FACT, SM PDF 246/259.
- An instant transfer is acceptable (latency 42–58 states from empty, 2 states after a read; HWREF PDF 81).

**0x0A read**
- `0xC0 | b5,b4 (interrupt in service, level) | b3 A/D idle | hold_valid<<2 | (fifo.len()>=8)<<1 | HSO-full`. No side effect. FACT, SM PDF 240–241.
- Reset value 0xC8. FACT, Table 5-7.
- Writes affect only b4/b5. FACT, PDF 240. A9L never writes it. Emulator: ignores all 0x0A writes and counts them.

**Other registers**
- **0x0B read:** `sample`. No side effect. Writes are ignored. FACT, HWREF PDF 79; SM PDF 247 for reset.
- **0x0C:** read/write mask, reset 0. Writing it creates no entry (INFERENCE).
- **0x0D byte read:** returns `hold_data`. If `hold_valid`, clear it, which allows the next transfer. If not valid, the stale value stays and nothing happens. Resolution of C2: INFERENCE (strong).
- **0x0D write:** HSO command.
- **0x0E/0x0F word read:** `hold_time`. No side effect. Writes go to the HSO time latch.

**Reset**
- FIFO emptied; 0x0C, 0x0D and 0x0E cleared; b1 and b2 cleared. FACT, SM PDF 247.
- Pending and mask "Not Cleared". FACT, Table 5-7. A9L clears pending itself @20f0. Emulator: `reset()` keeps them; power-on starts them at 0.

### 4.2 STI
- **Input:** HSI3 level, read only through 0x0B bit 3. FACT @3bfb.
- **Logic:** 0 = self-test requested, 1 = open. FACT @3bf8–3bfe and GUFB l.57107.
- **Not in the FIFO for A9L:** the mask is 0xC5 (C7). FACT.
- **Timing:**
  - No debounce for KOEO entry. Entry happens on the first background pass with Cranking=1, Stiflg=1 and Disable_nostart=0 (@6ec0 → @6f0c → @6f12). FACT. EMU: entry at 12.7–12.9 ms.
  - KOER needs Tsstil ≥ 8 (1 s). FACT @6ecb.
- **Harness:** default 1 (INFERENCE: on-board pull-up). The KOEO scenario drives 0.

### 4.3 LSO / STO
- **LSO = SFR 0x02.** Byte read/write latch; reading returns the latch; RMW is allowed; reset 0x00. FACT, SM PDF 254 and Table 5-7.
- **STO = bit 5.** 1 = STO active / MIL on. FACT (@3521/@3527 and comments; GUFB "STO high").
- **Pin and wire level:**
  - Pin high when the bit is 1: FACT, SM PDF 254.
  - Connector pulled to ground when active: INFERENCE (SMP p.2).
  - The driver in between: UNKNOWN.
- **Where the pin changes:** only @25fe, inside the 1 ms HSO-1 ISR. R46.5 can toggle within one pass without reaching the pin (@3521→3527). FACT. Mask bit 6, which is the CPU_OK/LOS pulse.
- **BIDI = SFR 0x03.** Bits 0–1 only. Read = `0xFC | (latch & ext & 3)`. Reset: outputs low. FACT, SM PDF 252–253 and Table 5-7. The emulator matches (0x03 reads 0xFC after reset).

### 4.4 HSO command interrupt rule (8061)
- Command at 0x0D (byte), time at 0x0E/0x0F (word). Fires when the time equals the master timer. FACT, SM PDF 249.
- Bits 6–7 are not stored ("DONT CARE (DATA NOT STORED)"), so use `cmd & 0x3F`. FACT, Fig 5-9.
- **Channels 0–9:** pin = bit 4. If bit 5 is set → pending bit 5 (0x201A). FACT.
- **Channels 0xA–0xE:** no output. With bit 5 set → pending bit 5 at the specified time. FACT for the bit-5 case; without bit 5 it is UNKNOWN (C19).
- **Channel 0xF:** pending bit 0 (0x2010), plus bit 5 if bit 5 is set. FACT, SM PDF 250, 259. Not used in A9L KOEO; the only command executed is 0x2A (EMU histogram).
- **File depth 12;** set 0x0A b0 when full. FACT, SM PDF 249/241.

### 4.5 A9L inputs for a clean KOEO pass

Limits are FACT from ROM and LST. "Values used" are EMU (a9l-selftest). A/D values below are 10-bit counts.

- **STI:** 0x0B = 0xF7 (bit 3 = 0). Leave PIP, VSS and IDM static.
- **BP (HSI2):** an edge every 2.88–4.28 ms. Edge spacing is checked against 1200–1783 ticks (half period). Baptmr ≤ 0x9A.
- **TP (channel 7):** 100–250 (window 0x1900–0x3E80 left-justified). Used: 0x0B0.
- **ECT and ACT (channels 8, 9):** 63–717. Default 0x200 is fine.
- **EVP (channel C):** 60–138. Used: 0x060.
- **NDS/A3C (channel A):** 556–951, and stable within 0x280 between samples. Used: 0x2C0.
- **KeyPwr (channel 2):** ≥ 200.
- **OCC (channel 3):** EMU model = 0x100 + 0x30 × (number ON among LSO b7, LSO b2, LIO b4, LIO b3, LIO b1). Code 81/82/85/87/84 is posted if |ΔOCC| < 30 counts. Limit at 0x8F86 + selector.
- **FPM:** [0x0930] bit 2 = LSO bit 7. Otherwise 96 (pump on, FPM 0) or 95 (pump off, FPM 1), @79c6 and @79d3. The check runs only if V_fpmflg=1 (ROM 0x8ECD=01) and code 87 is not set.
- **KAM:** keep 0x700–0x7FF across runs (EMU prerun gives 11; a fresh KAM gives 15).

### 4.6 STO decoder timing

Source: FACT from LST constants @34e8–34ff and encoder Sub46 / Sub45; observed in EMU.

**Cell lengths**

| Mode | Ticks | Cell | Pulse |
|---|---|---|---|
| Slow | 0x32DCD | 0.5000 s | 1 ON cell |
| Fast (Rd6.4) | 0x823 | 5.0 ms | 1 ON cell |
| Hyper (R2C.4) | 0x341 | 2.0 ms | 1 ON cell |

**Gaps** (OFF time, falling edge to next rising edge)

| Gap | Cells | Slow | Fast |
|---|---|---|---|
| Between pulses within a digit | 1 | 0.5 s | 5 ms |
| Between digits | 4 | 2.0 s | 20 ms |
| Between codes | 8 | 4.0 s | 40 ms |
| Before the separator | 18 slow / 12 fast | 9.0 s | 60 ms |
| After the separator | 11 | 5.5 s | 55 ms |
| Fast block to slow block | — | ≥ 4.06 s | — |

Edges land on Sto_time or up to about 1 ms late. Gaps can only stretch.

**Stream**
1. Hyper "5": ON 2 ms / OFF 2 ms / ON 2 ms, only if the ROM checksum passed.
2. Fast block: hard[] ×1, separator "10", cont[] ×1.
3. Slow block: hard[] ×2, "10", cont[] ×2.
4. Output-state test: STO toggles together with outputs on TP > 0x6400 then < 0x5780.

Hard codes come out in detection order; continuous codes are sorted ascending. FACT, LST @6f93, @7122.

**Classifier** (sto-format §5, kept)

| Pulse width | Class |
|---|---|
| 1.0–3.5 ms | H |
| 3.5–40 ms | F |
| 0.25–1.2 s | S |
| ≥ 1.2 s | LEVEL |

| Gap | Same digit | Next digit | Next code |
|---|---|---|---|
| F | < 12 ms | 12–30 ms | ≥ 30 ms |
| S | < 1.25 s | 1.25–3.0 s | ≥ 3.0 s |

- A change of class ends the current block.
- A single-group code reads as group×10, so the separator reads "10".
- If STO stays ON for more than 1.2 s, report LEVEL_ON. That covers the HW_Check failure hang @781c and the output-state test.

### 4.7 Acceptance vectors (EMU, result-only Z)

**Clean** (`hsi-koeo-research/runs/run_clean_kam_70s.txt`): inputs as in §4.5, KAM valid.

| Block | ON times (s) | Width | Decodes to |
|---|---|---|---|
| Hyper | 0.1061, 0.1104 | 2 ms | ROM OK |
| Fast | 9.6339, 9.6590, 9.7240, 9.7840, 9.8090 | 5 ms | 11 / 10 / 11 |
| Slow | 13.874, 16.374, 20.874, 23.374, 32.874, 38.874, 41.374, 45.874, 48.374 | 0.5 s | 11 11 / 10 / 11 11 |

Then quiet, and Sub76 (output-state test) from about 57.9 s.

**Default repo inputs** (`hsi-koeo-research/runs/run_nonsticky_long.txt`): 0x0B=0x00, all A/D 0x200, no BP, no OCC model, [0x0930]=0, fresh KAM.

| Block | Timing | Decodes to |
|---|---|---|
| Hyper | 102.07 ms and 106.25 ms (2.1 ms and 2.0 ms wide) | ROM OK |
| Fast | 5.672–7.358 s | 22 23 34 67 79 81 82 85 87 84 / 10 / 15 |
| Slow | from 11.433 s | the same list, each half repeated |

There is no pump test because code 87 is set.

## 5. Open UNKNOWNs and their effect on A9L KOEO

| Unknown | Effect on A9L KOEO |
|---|---|
| HSI0/HSI1 edge polarity | None. No PIP; KOEO runs on polling. |
| FIFO total of 11 or 12; does b1 count the holding buffer | None. At most about 5 entries in KOEO. |
| Time tag n+1 vs n+2 | None. BAP uses differences between tags. |
| Whether same-window edges merge | None. A single BP source. |
| Strict "both registers" pop | None for Read_hsi, which reads 0x0E first. It matters only for the warm-reboot flush loop, which argues for popping on 0x0D alone (C2). |
| HSO A–E without bit 5 | None; A9L always sends 0x2A. |
| ADC Z rule | None. No ADC site in A9L where Z decides a branch. |
| STI/STO electrical inversion at the connector | None inside the emulator. Model logic levels at the 8061 pins. |
| [0x0930] bits 5–7 and power-on defaults | None. A9L uses bits 0 and 2. |
| KAM erase threshold (GUFB: "20 warm-ups" vs ">= 40"; A9L value not read) | Not exercised in KOEO. |

The STO log decoder used to re-check the code lists above is kept as `hsi-koeo-research/runs/sto_log_decoder.py`. The scratch listing helper was not kept.
