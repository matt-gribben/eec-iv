# Large source files

The two Ford manuals are larger than GitHub's 100 MB file limit, so they are stored in **Git LFS**
(since 2026-11-30). Each was scanned once and is kept under every name the corpus cites it by;
the copies of one file are a single LFS object, stored and downloaded once.

| Path (relative to this folder) | Bytes | sha256 |
|---|---|---|
| `8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` | 228,696,860 | `d77e23da7edfc0c1a90f461f371b354ea65095646865165f048e3c2f1a33e3a1` |
| `EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` | same file | same |
| `EEC-IV_Custom_IC_Architecture.pdf` | same file | same |
| `8065/EEC-IV-Software-Manual.pdf` | 173,317,856 | `40c83919cb69bfc5c784a8839ac925e8702f11191ee0a93f2df22c350b162f16` |
| `EEC-IV_Software_Manual.pdf` | same file | same |

- **Hardware Reference** ("EEC-IV Custom Integrated Circuits Architecture and Hardware Reference",
  534 pp.) is cited as **HWREF** / **ARCH** across the corpus.
- **Software Manual** (490 pp.) is cited as **SM** / **SWMAN**.

## Getting them

With [Git LFS](https://git-lfs.com) installed (`brew install git-lfs`, then `git lfs install`
once per machine), a clone checks the PDFs out in full. In a clone made without LFS the five
paths hold small pointer files instead; fetch the PDFs with:

```bash
git lfs install
git lfs pull --include "research/10-sources/**/*.pdf"
shasum -a 256 research/10-sources/8065/*.pdf   # matches the table above
```

Text search: `pdftotext -layout` (from `brew install poppler`) reads the scans' OCR layer; where
OCR drops symbols (SWMAN Table 10-4 lost its character column), read the page image
(`pdftoppm -f <page> -l <page> -png`).

## Restoring them from the web

Both come from <https://github.com/OpenEEC-Project/Useful-Docs> (also in Git LFS there, served
through media.githubusercontent.com; see [`8065/README.md`](8065/README.md)). Direct URLs (both
worked 2026-11-30):

- <https://media.githubusercontent.com/media/OpenEEC-Project/Useful-Docs/master/EEC-IV%20Custom%20Integrated%20Circuits%20Architecture%20and%20Hardware%20Reference.pdf>
- <https://media.githubusercontent.com/media/OpenEEC-Project/Useful-Docs/master/EEC-IV%20Software%20Manual.pdf>

Check the sha256 values above, then copy each one to all of its paths.

## History

From 2026-11-28 to 2026-11-30 the Software Manual was in git as two plain parts
(`split/EEC-IV-Software-Manual.pdf.part0` and `.part1`, joined by a `join-large-files.sh`), and
the Hardware Reference was gitignored and kept locally. Commits from that period still carry the
parts.
