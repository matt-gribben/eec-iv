# CRAJ0: AOL3 evidence and reproduction

## Pinned sources

The [technical notes](./technical-notes.md) use revision [`46409bf1bdde`](https://github.com/BillHeckel/eec-iv/commit/46409bf1bdde8904061780a17e1556e27592a903). All addresses refer to the 262,144-byte image, in four 64 KiB slots ordered `0, 1, 8, 9`. Use the file hash, not just the strategy name.

| Source | What to check |
|---|---|
| [AOL3.BIN](https://github.com/BillHeckel/eec-iv/blob/46409bf1bdde8904061780a17e1556e27592a903/research/09-calibrations/CRAJ0/roms/AOL3.BIN) and [ledger](https://github.com/BillHeckel/eec-iv/blob/46409bf1bdde8904061780a17e1556e27592a903/research/09-calibrations/CRAJ0/ledger.toml) | SHA-256 `d75a6b6c81ff3e64ad6d1d7773a7d52434f399395d50b843c83decfbd4802960`. LAQ2 is a different member. |
| [Image catalog](https://github.com/BillHeckel/eec-iv/blob/46409bf1bdde8904061780a17e1556e27592a903/research/09-calibrations/roms/public/catalog.tsv) | AOL3's original length and padding. Do not apply the padded file offsets to a compact dump. |
| [8065 bus](https://github.com/BillHeckel/eec-iv/blob/46409bf1bdde8904061780a17e1556e27592a903/emulator/src/bus65.rs#L1196-L1200) and [timer divider](https://github.com/BillHeckel/eec-iv/blob/46409bf1bdde8904061780a17e1556e27592a903/emulator/src/bus65.rs#L832) | `master_timer()` and `MASTER_TIMER_STATES` give the counter width and divider. |
| [Run summary](https://github.com/BillHeckel/eec-iv/blob/46409bf1bdde8904061780a17e1556e27592a903/emulator/src/bin/eec-run.rs#L400-L404) | Conversion from machine states to reported milliseconds and crystal MHz. |

## Reset runs

Start at `8:2000` without crank, cam or other external stimulus. From the repository root, check the image, selector, rearm instructions and default 2M run:

```sh
cd emulator
rom=../research/09-calibrations/CRAJ0/roms/AOL3.BIN
sha256sum "$rom"
cargo build --release -p eec-emu --bin eec-run --bin eec-dis
./target/release/eec-dis "$rom" 8:2410 16
./target/release/eec-dis "$rom" 0:2425 3
./target/release/eec-dis "$rom" 0:218B 2
./target/release/eec-run "$rom" --no-ledgers --steps 2000000
```

The CLI checks the run endpoint. To reproduce the per-site counts, run the same image through `machine_with_rom` with the default clock and again with `bus.periph.states_per_second = 7000000` before the first step. For each row, start a fresh machine. Both rates gave the endpoints shown.

| Steps from reset | Machine states | Final PC | Priority 30 / 39 interrupts |
|---:|---:|---|---:|
| 2,000,000 | 17,088,881 | `0:2425` | 2,416 / 301 |
| 10,000,000 | 85,401,196 | `0:4CEA` | 12,153 / 1,518 |

Sample **before** stepping each instruction. Use the fetch bank as well as the PC:

1. At `0:218B`, retain the low 16 bits of the live master timer for the background check.
2. At `0:2190` and `0:242D`, subtract the retained timer and RAM word `018C`, respectively, from the CAM time with 16-bit wraparound. Expect 1,750 and 218 ticks. Separately record the difference between master timer samples on consecutive visits to each site.
3. Start phase counting at the first visit to `0:2858`. At each service entry, count by `peek8(0x62) & 0x0F`. Exclude the pre-loop visits to `0:2AF0`, `0:2866`, `0:2C72` and `0:28DB`.

The 2M run stops just before one foreground rearm. It has 2,416 foreground entries but only 2,415 completed command-site checks.

## Isolated dispatch test

For each bank and slot, start a fresh machine with expansion enabled. Set the fetch bank, load PC from the local vector word at `0x2010 + 2 × slot`, execute the stub with its prefix, and compare the resulting bank and PC across banks. This tests all 160 vector paths without waiting for hardware interrupts.

For slots 0 through 7 only, after the stub set `SP = 0368` and the low byte of `R58` to `FF`. Step four more instructions and inspect the PC and `R58` at the common handler. This is a controlled entry test with supplied register state, separate from both reset runs.
