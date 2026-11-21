"""Map a file offset of an 8065 image to bank:address (56 KB single bank, 2-bank 112 KB, 4-bank 256 KB layouts)."""
import sys, os
p, off = sys.argv[1], int(sys.argv[2], 16)
n = os.path.getsize(p)
if n == 57344: print(f"8:{off+0x2000:04x}")
elif n == 114688: print(f"{[1,8][off//0xE000]:x}:{off%0xE000+0x2000:04x}")
else: print(f"{[0,1,8,9][off//0x10000]:x}:{off%0x10000:04x}")
