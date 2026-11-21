"""Find bytes that hold the cylinder count in CDAN4 V6 vs V8 images and show the
instruction (if any) that contains each one, using eec-dis.
usage: cyl_diff.py <eec-dis> <CDAN4 dir>"""
import sys, subprocess, collections
dis, d = sys.argv[1], sys.argv[2]
v6 = ['HYY1','KZA1','JJT0','NYC0','GLS0','HDD0','JPA1','NNC1','RCX5','SPP5']
v8 = ['BBS4','DDX3','DDX4','JZP4','KFF4','GGL4','HPP4','PCL4','ZXA4','CCA1','LLX4','FTE1','LJC1']
img = {n: open(f'{d}/{n}.BIN','rb').read() for n in v6+v8}
L = len(img['RCX5'])
def bank_addr(off): return (1 if off < 0xE000 else 8), 0x2000 + off % 0xE000
def insn_at(path, bank, addr):
    votes = collections.Counter()
    for back in range(4, 0x30):
        out = subprocess.run([dis, path, f'{bank}:{addr-back:x}', '24'], capture_output=True, text=True).stdout
        for line in out.splitlines():
            if not line.startswith(f'{bank}:'): continue
            a = int(line.split(':')[1], 16); n = len(line.split()[1].split(','))
            if a <= addr < a + n: votes[line.strip()] += 1; break
    return votes.most_common(1)[0][0] if votes else '(no decode)'
rows = []
for off in range(L):
    a = {img[n][off] for n in v6}; b = {img[n][off] for n in v8}
    if len(a) == 1 and len(b) == 1 and (a.pop(), b.pop()) == (6, 8):
        bank, addr = bank_addr(off)
        rows.append((bank, addr))
print(f'# bytes equal to 6 in all {len(v6)} V6 images and 8 in all {len(v8)} V8 images: {len(rows)}')
for bank, addr in rows:
    i8 = insn_at(f'{d}/FTE1.BIN', bank, addr)
    print(f'{bank}:{addr:04x}\t{i8}')
