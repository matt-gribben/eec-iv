# Large source files

GitHub rejects files over 100 MB, and this repository's Git LFS budget is exhausted. The two Ford
manuals are larger than that, and each was scanned once and saved under several names. The full
PDFs are **gitignored**; everything that cites them (page numbers, quotes) works once they are in
place.

| Path (relative to this folder) | Bytes | sha256 |
|---|---|---|
| `8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` | 228,696,860 | `d77e23da7edfc0c1a90f461f371b354ea65095646865165f048e3c2f1a33e3a1` |
| `EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` | same file | same |
| `EEC-IV_Custom_IC_Architecture.pdf` | same file | same |
| `8065/EEC-IV-Software-Manual.pdf` | 173,317,856 | `40c83919cb69bfc5c784a8839ac925e8702f11191ee0a93f2df22c350b162f16` |
| `EEC-IV_Software_Manual.pdf` | same file | same |

- **Hardware Reference** ("EEC-IV Custom Integrated Circuits Architecture and Hardware Reference",
  534 pp.) is cited as **HWREF** / **ARCH** across the corpus. Kept locally only.
- **Software Manual** (490 pp.) is cited as **SM** / **SWMAN**. **In git as two parts** (added
  2026-11-28): `split/EEC-IV-Software-Manual.pdf.part0` and `.part1`, 86,658,928 bytes each, the
  original split byte for byte.

## Rebuilding the Software Manual from git

```bash
sh research/10-sources/join-large-files.sh
```

The script joins the parts, checks the sha256 above, and writes the PDF to both of its paths.
Text search: `pdftotext -layout` reads the scan's OCR layer; where OCR drops symbols (Table 10-4
lost its character column), read the page image (`pdftoppm -f <page> -l <page> -png`).

## Restoring them from the web

Both come from <https://github.com/OpenEEC-Project/Useful-Docs> (served through
media.githubusercontent.com; see [`8065/README.md`](8065/README.md)). Download them, check the
sha256 values above, then copy each one to all of its paths. The Software Manual's direct URL
(worked 2026-11-28): <https://media.githubusercontent.com/media/OpenEEC-Project/Useful-Docs/master/EEC-IV%20Software%20Manual.pdf>.

```bash
cd research/10-sources
shasum -a 256 8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf 8065/EEC-IV-Software-Manual.pdf
cp 8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf
cp 8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf EEC-IV_Custom_IC_Architecture.pdf
cp 8065/EEC-IV-Software-Manual.pdf EEC-IV_Software_Manual.pdf
```
