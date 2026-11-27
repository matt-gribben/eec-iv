#!/usr/bin/env python3
"""Reads VET1's cold-start calibration for cold-start-plant.md: Ford functions and byte tables.

usage: cs_rom.py VET1.BIN
  The image is 0x2000-0xFFFF (57344 bytes). A Ford function is pairs (x, y), x descending, ending at
  the lowest x; `sx` reads x signed, `byte` reads byte pairs.
"""
import struct
import sys

rom = open(sys.argv[1], 'rb').read()
B = 0x2000


def u8(a):
    return rom[a - B]


def u16(a):
    return struct.unpack_from('<H', rom, a - B)[0]


def fn(a, byte=False, sx=False, n=12):
    out = []
    for i in range(n):
        if byte:
            x, y = u8(a + 2 * i), u8(a + 2 * i + 1)
            if sx and x > 127:
                x -= 256
            low = -128 if sx else 0
        else:
            x, y = u16(a + 4 * i), u16(a + 4 * i + 2)
            if sx and x > 32767:
                x -= 65536
            low = -32768 if sx else 0
        out.append((x, y))
        if x == low or (i and x >= out[-2][0]):
            if i and x >= out[-2][0]:
                out.pop()
            break
    return out


def table(a, cols, rows):
    return [[u8(a + r * cols + c) for c in range(cols)] for r in range(rows)]


def show(name, rows):
    print(name)
    for r in rows:
        print('   ', ' '.join(f'{v:4d}' for v in r))


if __name__ == '__main__':
    print('crank fuel fn 0xC4B2 (ECT byte, signed, 2 F a count -> word):', fn(0xC4B2, sx=True))
    show('crank table 0xC9E2 5x5 (1/64):', table(0xC9E2, 5, 5))
    print('[0xCB73] byte', u8(0xCB73), ' [0xCB72] word', u16(0xCB72))
    print('ECT column fn 0xC048 (byte):', fn(0xC048, byte=True, sx=True))
    print('time row fn 0xC01A (Atmr1 s, byte):', fn(0xC01A, byte=True))
    print('load row fn 0xC08C (0x0314 word):', fn(0xC08C))
    show('open-loop lambda 0xC6D4 8 rows x 10 columns (1/128):', table(0xC6D4, 10, 8))
    show('after-start delta lambda 0xC684 8 rows x 10 columns (1/128):', table(0xC684, 10, 8))
    print('after-start multiplier start fn 0xC5FA (ECT -> 0x015A, 256 = 1):', fn(0xC5FA, sx=True))
    print('its step interval fn 0xC4DE (ECT):', fn(0xC4DE, byte=True, sx=True))
    print('underspeed fn 0xD74E (ECT -> rpm x 4):', fn(0xD74E, sx=True))
    print('[0xD522] underspeed hysteresis', u16(0xD522), ' crank in [0xD526]', u16(0xD526), ' crank out [0xD524]', u16(0xD524))
    print('idle-air: desired idle fn 0xBFE4 (ECT, rpm/8):', fn(0xBFE4, byte=True, sx=True), ' after-start adder 0xCD6C (Tcstrt):', fn(0xCD6C, byte=True, sx=True))
    print('rev limit pairs 0xD776 (rpm x 4):', [u16(0xD776 + 2 * i) for i in range(8)], ' [0xD78E]', u16(0xD78E))
    print('closed-loop gates: [0xCA17]', u8(0xCA17), ' [0xCA42..0xCA46]', [u8(0xCA42 + i) for i in range(5)])
