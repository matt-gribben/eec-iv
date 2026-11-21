# Open Questions — Memory Map

Items to resolve with silicon, full factory manuals, or binary RE. Labeled by type.

---

## Conflicts to resolve

1. **KAM size (128 vs 512):** **LEAN RESOLVED 2026-08-03** — see [kam-and-adaptive.md](kam-and-adaptive.md) §3 and [tables.md](tables.md) §4.  
   - **FACT:** 128 B = physical **6303** / ES-N7700010 first-gen KAM chip.  
   - **FACT:** 512 B = address **window** `0A00–0BFF` (four 128 B slots; multi-6303 or map label).  
   - **FACT:** 2nd-gen **81C61** = up to **2 KiB** KAPWR-capable RAM (A9L-class).  
   - **Still open:** Exact mask option + which 2K bytes are KAPWR-retained on a **specific** A9L vs truck PCB (probe).  
   - *Emulator:* parameterize per profile; GUFB default high window through `0BFF` + QA cells.

2. **Base fuel A9L address:** Prose once says `76F0`; table listings and decimal `31728` → **`7BF0`**.  
   - *Prefer `7BF0`.* Confirm on A9L.bin.
   - **Settled (FACT, 2026-11-19):** `7BF0` is Cloud's file offset; the table is at CPU `0x9BF0` (open-loop λ) in A9L.bin ([`../05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §7).

3. **WOT fuel multiplier address:** Summary table `7B80` vs one prose `7680` vs `func:31616` → **`7B80`**.  
   - *Prefer `7B80`.* Confirm.
   - **Settled (FACT, 2026-11-19):** CPU `0x9B80`, applied only at WOT (same §7).

4. **Load scaling:** `6C62` vs `6CB2` (function base vs row pointer label).  
   - *Next:* Open GUFB def / disassemble FN load scaling.
   - **Settled (FACT, 2026-11-19):** CPU `0x8C62` is inside the shift-light function; the load normalisers are `0x8CB2` and `0x8CFA` (same §7; GUFB ledger `function.adapt_load_scale`, `function.load_scale`).

5. **External RAM “future use” `0400–09FF`:** Used on any production module? Open bus? Mirror?  
   - *UNKNOWN.* Probe with emulator logging + hardware bus traces if available.

6. **KAM historical base `0700–07FF` (EMR 7-371)** vs GUFB `0B80` cells: which production levels used `0700`?  
   - *Next:* Diff older GU strategy levels if available.

---

## Unknowns (search attempted; not found or incomplete)

| # | Question | Search attempts | Priority for emulator |
|---|----------|-----------------|----------------------|
| U1 | Official Intel **8061** datasheet SFR bit-exact definitions | Web search, Cloud refs only | High |
| U2 | Exact open-bus read value on unmapped regions | Not in public docs | Medium |
| U3 | Behavior of writes to R/O SFRs (timer, zero, HSI sample) | Not documented | Medium |
| U4 | Full flash control register map on late EEC-IV | Cloud TOC only | Low (classic EEC-IV) |
| U4b | EEC-V flash control registers + the flash write routine | CDAN2 points at an external "SBDS Flash procedure" but omits it. A static scan of the 39 public EEC-V images found no flash erase/program routine in them (INFERENCE, static; `../06-diagnostics/scp-flash-and-debug.md` §6 A-RESULT, `../06-diagnostics/scp-flash/tools/README.md`), which points to the writer being supplied by the tool; the live route (scp-flash-and-debug.md §6-B) remains. ID block address FACT: FF00h (112K) / 9F00h (88K), format byte at +13h | Medium (EEC-V reflash/emu) |
| U5 | Complete A9L **KAM adaptive fuel cell** absolute addresses (LTMTB base) | **Settled 2026-11-21 (FACT, listing and runs):** cells start at `0x0704` (bank 1) and `0x075A` (bank 2), selected through the cell map `0x9E00` (GUFB ledger `table.adaptive_cells`; [`../05-hardware-io/a9l-definition/trace-2.md`](../05-hardware-io/a9l-definition/trace-2.md) B12) | Medium |
| U6 | CBAZA RAM/KAM absolute map | Forum claims only | High for SN95 |
| U13 | Truck strategy KAM cell map (absolute) vs GUFB | Architecture 2K class only; no truck strategy book in corpus | High for truck emu |
| U14 | A9L PCB: 81C61 mask option A/B/C confirmation | Architecture tables; no board photo RE this pass | Medium |
| U7 | Short-index mechanism for external RAM (VIP EMR 7-560) | Mention only | Medium |
| U8 | Word-access bus timing exact for 8763/81C61 | Partial Cloud prose | High for cycle-accurate |
| U9 | Engineering/calibration console protocol & memory semantics | Names only | Low for production emu |
| U10 | Which strategies execute from RAM (copy-to-RAM claims on pcmhacking) | Anecdote | Medium |
| U11 | Exact dump file formats (offset 0 = `0000` vs `2000`) per community tool | Mixed practice | High for tooling |
| U12 | SAE 820900 memory map figures | Paywall | Medium |

---

## Verification plan (next actions)

1. **Binary check:** Load known A9L dump; verify bytes at `71CB`, `7574`, `7BF0`, `6DE2` match published scaled tables.  
2. **KAM QA:** Grep A9L dump / RAM init for stores of `0xAA`/`0xC6`/`0x75` at `0B80`/`0BC9`/`0BF6` (GUFB patterns documented).  
3. **Architecture Manual:** **Mined 2026-08-03** for KAM/6303/81C61 maps (`../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`). Still open: full Software Manual; mask-option tables B/C OCR cleanup.  
4. **MCS-96:** Map 8096 SFR names to 8061 Table 14 for any missing bit definitions.  
5. **CBAZA:** Extract RAM segment from def file / BE strategy package; document delta vs GUFB.  
6. **Hardware:** Optional logic analyzer on J3 during reset to confirm first fetches at `0x2000`.  
7. **Emulator test:** Run to first HSO spark schedule with stub sensors; compare interrupt vector targets to disassembly.

---

## Suspected myths (not treated as fact)

- “8061 holds the program on-chip ROM” — Cloud/Wesley: **no on-board program ROM**, external only.  
- “All EEC-IV are 56k” — multiple sizes (32k/56k/64k) documented.  
- Single universal spark table address across catch codes — **false**; strategy-bound.

---

## Good enough for emulator v0

- Unified 64K space, reset `@2000`, vectors `2010–201F`.  
- SFR map Table 14 with HSO write order.  
- Ext RAM `0100+`, KAM/KAPWR **profile-parameterized** (GUFB: high window `0A00–0BFF` + QA; prefer 2K physical image for A9L).  
- GUFB KAM QA addresses + patterns `AA/C6/75`.  
- A9L ROM table addresses for fuel/spark smoke tests.  

Defer: flash programming, console devices, full adaptive cell fidelity, cycle-accurate MBUS, truck-specific KAM cell maps.
