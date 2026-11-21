"""Per-bank byte differences between V6 and V8 images of one EEC-V strategy, and the
sites where the V6 image holds 6 and the V8 image holds 8.
Two-bank 112 KB images: file slot 0 = bank 1, slot 1 = bank 8, each 0xE000 bytes at 0x2000.
usage: v6v8_banks.py <v6.bin> <v8.bin> [<v6b.bin> <v8b.bin> ...]  (pairs)"""
import sys
args = sys.argv[1:]
for v6p, v8p in zip(args[0::2], args[1::2]):
    a = open(v6p, 'rb').read(); b = open(v8p, 'rb').read()
    print(f'== {v6p.split("/")[-1]} (V6) vs {v8p.split("/")[-1]} (V8)')
    for name, s, e in (('bank 1', 0, 0xE000), ('bank 8', 0xE000, 0x1C000)):
        diff = sum(1 for i in range(s, e) if a[i] != b[i])
        six8 = [f'{0x2000 + i - s:04x}' for i in range(s, e) if a[i] == 6 and b[i] == 8]
        print(f'{name}: {diff} bytes differ; 6->8 sites: {len(six8)} {" ".join(six8[:40])}')
