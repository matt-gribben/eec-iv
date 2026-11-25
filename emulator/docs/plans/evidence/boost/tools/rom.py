# Read-only ROM peek tool for T4J1 (mapped at 0x2000). Usage:
#   rom.py ROM b ADDR N        -> N bytes hex
#   rom.py ROM w ADDR N        -> N little-endian words (unsigned and signed)
#   rom.py ROM t ADDR ROWS COLS [s]  -> byte table (s = signed)
#   rom.py ROM f ADDR [N]      -> function pairs (x,y words) until x end or N pairs
import sys
rom = open(sys.argv[1], 'rb').read()
BASE = 0x2000
def b(a): return rom[a - BASE]
def w(a): return rom[a - BASE] | (rom[a - BASE + 1] << 8)
def sw(a):
    v = w(a); return v - 65536 if v & 0x8000 else v
cmd = sys.argv[2]; a = int(sys.argv[3], 16)
if cmd == 'b':
    n = int(sys.argv[4]); print(f"{a:04x}: " + ' '.join(f"{b(a+i):02x}" for i in range(n)))
elif cmd == 'w':
    n = int(sys.argv[4])
    for i in range(n): print(f"{a+2*i:04x}: {w(a+2*i):5d} 0x{w(a+2*i):04x} s{sw(a+2*i)}")
elif cmd == 't':
    r, c = int(sys.argv[4]), int(sys.argv[5]); s = len(sys.argv) > 6 and sys.argv[6] == 's'
    for i in range(r):
        row = [b(a + i*c + j) for j in range(c)]
        if s: row = [x - 256 if x > 127 else x for x in row]
        print(f"r{i} {a+i*c:04x}: " + ' '.join(f"{x:4d}" for x in row))
elif cmd == 'f':
    n = int(sys.argv[4]) if len(sys.argv) > 4 else 20
    for i in range(n):
        x, y = w(a+4*i), w(a+4*i+2)
        print(f"{a+4*i:04x}: x={x:5d} (0x{x:04x}) y={y:5d} (0x{y:04x}) sy={y-65536 if y&0x8000 else y}")
elif cmd == 'fb':
    n = int(sys.argv[4]) if len(sys.argv) > 4 else 20
    for i in range(n):
        x, y = b(a+2*i), b(a+2*i+1)
        print(f"{a+2*i:04x}: x={x:3d} y={y:3d}")
