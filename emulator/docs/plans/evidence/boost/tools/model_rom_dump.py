# Read-only dump of ANTI (GHAJ0) boost-related ROM bytes. Usage: python3 -I model_rom_dump.py ANTI.bin
import sys, struct
rom = open(sys.argv[1], 'rb').read()
BASE = 0x2000
def b(a): return rom[a - BASE]
def w(a): return struct.unpack_from('<H', rom, a - BASE)[0]
def sw(a): return struct.unpack_from('<h', rom, a - BASE)[0]
def raw(a, n): return ' '.join('%02X' % rom[a - BASE + i] for i in range(n))
print('len', len(rom))
print('0xD2D2 MAP curve (X Hz*256, Y inHg*512), word pairs:')
a = 0xD2D2
for i in range(16):
    x, y = w(a), w(a + 2)
    print('  %04X: %s  X=%5d (%.1f Hz)  Y=%5d (%.2f inHg, %.1f kPa)' % (a, raw(a, 4), x, x / 256, y, y / 512, y / 512 * 3.38639))
    a += 4
    if x == 0: break
print('0xC5C4 MAP->loop units curve:')
a = 0xC5C4
for i in range(8):
    x, y = w(a), w(a + 2)
    print('  %04X: %s  X=%5d (%.2f inHg) Y=%5d' % (a, raw(a, 4), x, x / 512, y)); a += 4
    if x == 0: break
for name, a, s in [('C4D8 MAP mode', 0xC4D8, 'b'), ('C4EC boost enable', 0xC4EC, 'b'), ('C4DE open-loop err', 0xC4DE, 'w'),
                   ('C4E2 fixed duty', 0xC4E2, 'w'), ('C4FC P gain', 0xC4FC, 'w'), ('C4F2 I gain', 0xC4F2, 'w'),
                   ('C4F6 I max (WOT)', 0xC4F6, 'sw'), ('C4F4 I min (WOT)', 0xC4F4, 'sw'), ('C4FA I max', 0xC4FA, 'sw'),
                   ('C4F8 I min', 0xC4F8, 'sw'), ('C500 boost-time thr', 0xC500, 'w'), ('C4E8 ob rpm*4', 0xC4E8, 'w'),
                   ('C4EA ob TP', 0xC4EA, 'w'), ('C4E6 ob err', 0xC4E6, 'w'), ('C4F0 cut err', 0xC4F0, 'sw'), ('C4EE cut hyst', 0xC4EE, 'w'),
                   ('DD41 fault43 thr', 0xDD41, 'b'), ('D880 WOT TP', 0xD880, 'w'), ('D87C WOT hyst', 0xD87C, 'w'),
                   ('D878 out cfg', 0xD878, 'b'), ('D048 BP default', 0xD048, 'b'), ('D446 fix target', 0xD446, 'w'), ('D448 fix duty', 0xD448, 'w')]:
    v = b(a) if s == 'b' else (w(a) if s == 'w' else sw(a))
    print('  %s @%04X bytes %s = %d' % (name, a, raw(a, 1 if s == 'b' else 2), v))
print('0xC584 overboost limit curve (RPM):')
a = 0xC584
for i in range(10):
    x, y = w(a), w(a + 2)
    print('  %04X: %s X=%5d Y=%5d (%.1f inHg abs)' % (a, raw(a, 4), x, y, (y + 1211) / 897.55)); a += 4
    if x == 0: break
def table(a, rows, cols, label):
    print('%s @%04X (%d x %d):' % (label, a, rows, cols))
    for r in range(rows):
        print('  ' + ' '.join('%3d' % b(a + r * cols + c) for c in range(cols)))
table(0xC5E0, 10, 11, '0xC5E0 boost target (bytes; row TP?, col RPM?)')
table(0xC64E, 10, 11, '0xC64E base duty')
table(0xC6BC, 9, 11, '0xC6BC boost mult')
table(0xC71F, 9, 11, '0xC71F WOT base duty (first ~8 s)')
def curve(a, label, xs=1.0, n=12):
    print('%s @%04X:' % (label, a))
    for i in range(n):
        x, y = w(a), w(a + 2)
        print('  %04X: %s X=%5d (%.1f) Y=%5d' % (a, raw(a, 4), x, x * xs, y)); a += 4
        if x == 0: break
curve(0xD302, '0xD302 load limit (X rpm*4 -> rpm)', 0.25)
curve(0xC294, '0xC294 TP-above-closed to row (Y/256)', 1.0)
curve(0xD6CC, '0xD6CC RPM*4 to column 0x0530 (Y/256)', 0.25)
print('0xDE12 deadline', w(0xDE12), raw(0xDE12, 2), ' 0xD049', b(0xD049))
