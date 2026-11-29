# Ford Technical Service Publications DVD (2007/08, US and Canada)

**Status:** research only, 2026-11-29. Nothing in the emulator uses this.
**Labels:** FACT = the disk states it (quoted). INFERENCE = reasoned, basis given. UNKNOWN = says what would settle it.

## 1. The disk

The owner's disk image, mounted as volume `07_08` (it is not in the repo: about 7 GB).

- FACT: `Setup.ini` says `AppName=Technical Service Publications`. It is a Windows dealer viewer (InstallShield setup, Jet 4.0, MDAC).
- Content is in `content/useni4` (US English), `content/cneni4` (Canada English) and `content/cnfri4` (Canada French).
- FACT: the books and what they cover, from `data/<BOOK>/v_USEN.dbf` and from each archive's `.epl` `<type>`:

| Book | Archives (useni4) | Years covered |
|---|---|---|
| TSB (technical service bulletins) | 7,120 | 1988–2007 |
| RECALL (recalls, owner notification programs) | 326 | 1988–2002 |
| CALIB (calibration pages: calibration id, PCM and sensor part numbers, emission labels) | 321 | 1988–2005 |
| EVTM (wiring diagrams) | 25 | 2007–2008 only |
| SERVICE (workshop manual) | 23 | 2007–2008 only |
| PCED (powertrain control and emissions diagnosis) | 8 | 2007–2008 only |

- FACT: the disk has no Mondeo book. The word "Mondeo" appears once in all the extracted text, in TSB 99-20-01 (`TX2001`): "1998 MODEL YEAR MONDEO VEHICLES ARE NOT AUTHORIZED FOR THE SERVO CUSHION SPRING CHANGE".
- FACT: there are no Contour, Mystique or Cougar wiring diagrams or workshop manuals. The EVTM, SERVICE and PCED books cover only 2007–08 vehicles.
- What is useful for this project:
  - The CALIB book. It is extracted to [../../09-calibrations/ford-tsp-calibrations.tsv](../../09-calibrations/ford-tsp-calibrations.tsv) and described in [../../09-calibrations/ford-tsp-calibrations.md](../../09-calibrations/ford-tsp-calibrations.md).
  - TSB 99-04-03, out-of-vehicle reflashing through the 104-pin connector, plus the FEPS lines of the 2007 PC/ED. See [../../06-diagnostics/ford-tsp-out-of-vehicle-flash.md](../../06-diagnostics/ford-tsp-out-of-vehicle-flash.md).

## 2. File formats (read without the Windows viewer)

- **Indexes:** `data/<BOOK>/v_USEN.dbf` (year, model, qualifier, section code) and `s_USEN.dbf` with its memo file `s_USEN.fpt` (section title and target page) are FoxPro tables. Memo fields hold a 10-character ASCII block number. The `.fpt` block size is a big-endian uint16 at offset 6, and each block starts with a type and a length, both big-endian uint32. The TSB book uses `tbUSEN.dbf/.fpt` (year, booklet, article, titles memo, filename, date, superseded-by).
- **Archives:** `content/useni4/<code>.arc`. The `BAY POD` and `POD BAY` containers are described in `tools/baypod.py`. Every member is compressed with Ford's `IDICOMP` LZ scheme, documented and decoded in `tools/idicomp.py`.
  - Check: every GIF decoded ends with its `;` trailer, and every PDF ends with `%%EOF`.
  - The recall book's `POD BAY` archives scramble their name table. Their members are found by scanning for the IDICOMP header, so they come out without names.
- **Pages:** each archive has an `.epl` XML work-unit list (type, code, vehicles, and sections with their title and target page), a `.wcf` build note, and the HTML pages and GIF images. Some TSBs and recalls also carry a PDF.
- `volume.enc` (500 bytes, header `IDIC00000004761`) is encrypted. Nothing above needs it. UNKNOWN what it holds.

## 3. Tools

All of them are plain Python 3 with no third-party packages. Run them with `python3 -I`; the disk's files are untrusted input.

| Script | Does |
|---|---|
| `tools/baypod.py <arc>` | lists the members of a `BAY POD` archive; `scan()` decodes a `POD BAY` one |
| `tools/idicomp.py` | `decode(bytes)` → the original file |
| `tools/dbf.py <dbf> [n]`, `tools/fpt.py` | read the FoxPro index tables and memos |
| `tools/tsptext.py <dir> <outdir> <arc>...` | writes the text of every HTML and PDF member of each archive to `<outdir>/<arc>.txt` (GIFs skipped). Use it to search the whole disk. |
| `tools/extract_calib.py <dvd root> <out.tsv>` | rebuilds the calibration table |

Example: `cd /Volumes/07_08/content/useni4 && ls | xargs -n 50 -P 8 python3 -I <repo>/research/10-sources/ford-tsp/tools/tsptext.py . /tmp/tsp_text`. This takes a few minutes for all 8,748 archives.
