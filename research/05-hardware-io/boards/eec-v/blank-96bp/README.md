# Part number 96BP-12A650-AA, "P001", box MLE-126

**Status:** 2026-11-21; corrected 2026-11-24. Research on a part number only: no module of this number, or any other, is held here. Labels follow the corpus: FACT, INFERENCE, UNKNOWN, CONFLICT.

## What was reported (2026-11-21; origin of the report not known, not verified)

- Label: **96BP-12A650-AA** and **"P001"**.
- Box (hardware) code: **MLE-126**.
- Connector: **104 pins**.
- Described as a blank module that can be programmed with FDS2000.

## What that places it as

- **MLE-126 is a known box code.** The FoCOM list gives MLE-126 for the Galaxy 2.0 DOHC 8V EEC-V, 1995, alongside MLE-226 and MLE-236 ([`../data/focom-eecv-hw-codes.tsv`](../data/focom-eecv-hw-codes.tsv)). The FoCOM list is FACT as a list, and it admits errors.
- **Same family as BOB.** The MLE family also holds MLE-221A, the Scorpio 2.9 24V BOB module ([`../families.md`](../families.md), "European EEC-V, 104-pin").
- **104 pins and FDS2000 programming fit a flash-based EEC-V box** (INFERENCE). part.md §0 and programming.md §2 left the connector open, because they were written before the box code and pin count were reported. If the report is right, those two details settle it.
- **Likely four-cylinder** (INFERENCE from the listed 2.0 8V application). The 104-pin connector carries injectors 1-8 on the same pins at every cylinder count ([`../connector-104.md`](../connector-104.md)), so whether injector stages 5-8 are fitted or only pads is a board question. A module of this part number could answer it.
- **96BP and P001 are not found in any source** (UNKNOWN). The "P" is in no catalogued prefix. Whether P001 marks a service blank is INFERENCE, and weak.

## Files

| File | Contents |
|---|---|
| [part.md](./part.md) | The part number: Ford of Europe numbering, 96BP, P001, searches run |
| [programming.md](./programming.md) | How FDS2000 and WDS programmed blank modules: link (SCP on the DLC), what a blank contains, flash parts (87F66), powering one unprogrammed, programming one today (J3 emulators), risks (PATS) |
| [verify.md](./verify.md) | The verifier's findings on both reports. **Its corrections take precedence:** the FDS2000 reflash evidence is stronger than the reports say, and several labels are overstated |

## What a module of this part number could settle, if one is obtained

None of these are known for any European 104-pin box:
- board photos (both sides, parts legible): driver population (pads for injectors 5-8), flash part, crystal, companion chips;
- a J3 card edge, and if it has one, a J3 read: is the store erased, or is a resident loader present;
- what FDS2000 or WDS reports when connected.
