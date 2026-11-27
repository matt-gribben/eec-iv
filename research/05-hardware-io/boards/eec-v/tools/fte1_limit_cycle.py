"""Limit-cycle figures from a swing probe trace: python3 -I cycle.py <trace> [from_s]"""
import sys

rows = []
for line in open(sys.argv[1]):
    f = line.split()
    if len(f) < 23 or f[0] == 't':
        continue
    try:
        rows.append((float(f[0]), int(f[1]), int(f[3]), int(f[4]), float(f[5]), float(f[6]), float(f[7]), float(f[9]), int(f[11]), int(f[12])))
    except ValueError:
        continue
t0 = float(sys.argv[2]) if len(sys.argv) > 2 else 0.0
closed = [r for r in rows if r[3] == 0 and r[0] >= t0]
if not closed:
    print('never closed')
    sys.exit()
print('loop closed from window t = %.3f s' % next(r[0] for r in rows if r[3] == 0))
# skip the first 4 s of closed loop
c = [r for r in closed if r[0] >= closed[0][0] + 4.0]
lam = [r[1] / 32768 for r in c]
print('LAMBSE min %.4f max %.4f swing %.4f mean %.4f' % (min(lam), max(lam), max(lam) - min(lam), sum(lam) / len(lam)))
for name, k in (('plant lambda', 4), ('exhaust lambda', 5), ('post lambda', 6)):
    v = [r[k] for r in c]
    print('%s min %.4f max %.4f swing %.4f mean %.4f' % (name, min(v), max(v), max(v) - min(v), sum(v) / len(v)))
pw = [r[7] for r in c]
print('pulse ms min %.4f max %.4f swing %.2f %%' % (min(pw), max(pw), 100 * (max(pw) - min(pw)) / (sum(pw) / len(pw))))
# switches of the rich flag
sw = [c[i][0] for i in range(1, len(c)) if c[i][2] != c[i - 1][2]]
if len(sw) > 2:
    print('rich-flag switches %d, period %.3f s' % (len(sw), 2 * (sw[-1] - sw[0]) / (len(sw) - 1)))
# jumps and ramps of LAMBSE
jumps, ramps = [], []
dt = c[1][0] - c[0][0]
for i in range(1, len(c)):
    d = c[i][1] - c[i - 1][1]
    if abs(d) > 400:
        jumps.append(d)
    elif d != 0:
        ramps.append(abs(d))
if jumps:
    print('jumps: %d, mean |jump| %.0f counts = %.4f lambda' % (len(jumps), sum(abs(j) for j in jumps) / len(jumps), sum(abs(j) for j in jumps) / len(jumps) / 32768))
total = sum(ramps)
print('ramp: %.0f counts/s = %.4f lambda/s (steps %d, mean step %.0f)' % (total / (c[-1][0] - c[0][0]), total / (c[-1][0] - c[0][0]) / 32768, len(ramps), total / max(1, len(ramps))))
tfc = [r[8] for r in c if r[8] != 0]
print('transient term 0x0256 nonzero in %d of %d samples; values %s' % (len(tfc), len(c), sorted(set(tfc))[:12]))
