# io-timing run logs

Logs cited by [`../../io-timing.md`](../../io-timing.md), made on 2026-11-21 against main `3ac0a0a`.
Paths inside the logs are shortened: `<repo>` is the repository root, `<work>` and `<scratch>` were
the research working directories. The first line of every `sw-*` profiler log is its exact command
(tool: [`../tools/iotiming/`](../tools/iotiming/)); the `*_trap.txt` logs start at the trapped PC
instead, and were made with the sweep command plus `--trap <pc>`.

| Path | Contents |
|---|---|
| `sw-<image>_idle.txt`, `sw-<image>_load6000.txt` | idle and 6000 RPM load runs (A9L, ANY1, X1L, ZA0, DZA1, DC, ANTI); `sw-ANTI_load4500.txt`; `sw-A9L_load6000_rising.txt` (HSI0/HSI1 interrupt on rising edges only) |
| `sweep/` | 2000, 3000, 4000, 5000 RPM for each image |
| `lists/` | which background list ran (task markers only in list A or only in list C) |
| `sw-<image>_idle_dcl.txt` / `.err` | DCL handshake and CART frames (ANY1, X1L, ZA0) |
| `sw-DZA1_3000_trap.txt`, `sw-DZA1_3000_gate.txt`, `sw-DZA1_6000_trap.txt` | DZA1 watchdog resets and re-initialisation |
| `pass-summary.txt` | background pass table (`../tools/scripts/pass.py`) |
| `sw-P3M_eec-run_2s.txt` | `eec-run --seconds 2` on P3M (8065) |
| `p3m-intmask-listing.txt`, `p3m-hsi-listing.txt` | P3M vector table, interrupt mask set-up, HSI handler, HSO slot reservations |
| `sfrscan-8065.txt` | `../tools/scripts/sfrscan.py` over 40 8065 images |
| `eecv-crystal.txt` | crystal features of the 8065 images: tick re-arm listings (`eec-dis`), ticks-per-second constants (`tps.py`), HLOS counts, calibration pointers (`regpeek`) |
| `p3m-kick-pcs.txt` | `kickpc` on P3M, same steps as `sw-P3M_eec-run_2s.txt`: watchdog references by PC |
| `scan-8065-c24-c4-c3.txt` | `disall.sh` scans of the 40 8065 images for 0x1C reads, HSO mask #2 values and LSU writes, with how each match was checked |
| `sfr100-xls-columns.txt` | the sfr-0x100 v002 module logs read with `xls_dump.py` / `xls_seq.py` |
| `mutation/` | emulator constant mutations: `M*.diff` (the change), `summary-w1..3.txt` (failing tests per mutation), `baseline-test.log`, `ledger-unmutated.log`, `M2-ledger-rerun.log` (environmental failures). The full per-mutation test logs were not kept |
