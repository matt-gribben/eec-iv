# B4 refit of the plant's film law (v, N cycles) to Ma 2005's per-cycle traces with Eq. 2.18 in
# (film-sources.md 6.2 and 6.3; exit-cold-stall.md 4.3). Extends refit_ma05.py with the two
# coarse Fig. 2.12 traces (-15 degC second test, 25 degC) and a pooled fit: one N over -25 to
# -15 degC with v per temperature, the same pooling the no-term curve used (film-sources.md 6.6).
#
# The law, per cylinder and cycle, dry start: used = RINJ (1 - (2/pi) atan(RINJ / gamma)) (Eq. 2.18;
# the rest is lost to a sink); return = F / N; burned = v used + (1 - u) return; F gains (1 - v)
# used and loses the return. Fitted by least squares to MBFM over cycles 3 on (Ma p. 131,
# footnote 26: cycles 1-2 poorly measured). u from the engine files: 0.36 at -15 degC and below,
# 0.092 at 25 degC (the u curve between 16 and 31 degC). gamma from Ma Fig. 5.6 (p. 130).
#
# Fig. 2.12 traces print their first 7-10 cycles and then "x falling to y" (film-sources.md 6.2):
# the falling stretch is filled in a straight line to cycle 20 (INFERENCE, as refit_ma05.py did
# for -25 degC).
import math

def lin(a, b, n):
    return [a + (b - a) * k / (n - 1) for k in range(n)]

data = {
 -25: [([480,485,305,265,193,158,138,120,113,106,101,99,97,95,93,91,89,87,85,84],
        [13,18,25,30,33,33,33,32,31,30,30,30,30,30,30,30,30,30,30,30])],
 -20: [([660,678,360,175,152,133,110,102,95,92],[32,40.8,38,36,35,35.3,34.5,34,33.2,32.8]),
       ([668,405,225,140,128,113,103,97,93,88],[22,38.5,34,33.6,32,31.5,30.2,29.8,29,29]),
       ([882,440,187,157,138,110,103,96,92,92],[31,37.6,36,36.3,35.7,34.7,33.3,32.6,32,32.4]),
       ([585,458,262,137,130,115,103,95,90,88],[27,38.4,38,34.4,33.6,31.4,31,29.9,29.3,28.4])],
 -15: [([955,595,510,450,272,210,175,145,133,128,125,120,118,117,117,115,113,110,108,108],
        [30,30,43,50,48,45,45,42,42,40,40,38,40,40,39,39,39,38,38,38]),
       ([688,690,280,170,140,103,80] + lin(76, 64, 13),
        [45,46,42,38,37,35,34] + lin(33, 28, 13))],
 25:  [([103,80,33,35,28,24,21,20] + lin(19, 17.5, 12),
        [21,28,22,21,19,18,15,16,17] + lin(18, 16, 11))],
}
gamma = {-25: 500, -20: 500, -15: 400, 25: 200}
u_of = {-25: 0.36, -20: 0.36, -15: 0.36, 25: 0.092}

def sim(rinj, v, N, u, g):
    F = 0.0; out = []
    for r in rinj:
        c = r * (1 - 2 / math.pi * math.atan(r / g)) if g else r
        ret = F / N; F -= ret
        out.append(v * c + (1 - u) * ret); F += (1 - v) * c
    return out

def sse(T, v, N, g):
    e = 0.0; n = 0
    for rinj, m in data[T]:
        s = sim(rinj, v, N, u_of[T], g)
        for k in range(2, len(m)):
            e += (s[k] - m[k]) ** 2; n += 1
    return e, n

Ns = [x * 0.5 for x in range(4, 300)]
vs = [vi / 1000 for vi in range(10, 800)]

def fit(T, g):
    best = None
    for N in Ns:
        for v in vs:
            e, n = sse(T, v, N, g)
            if best is None or e < best[0]:
                best = (e, v, N, n)
    e, v, N, n = best
    return v, N, math.sqrt(e / n)

print("Per temperature (v and N free):")
for T in (-25, -20, -15, 25):
    for g in (None, gamma[T]):
        v, N, r = fit(T, g)
        print(f"  T {T:>4} gamma {str(g):>4}: v {v:.3f}  N {N:5.1f} cycles (tau {N*0.12:.2f} s at 1000 rpm)  rms {r:.2f} mg")

print("Pooled over -25 to -15 degC (one N, v per temperature), with the term:")
best = None
for N in Ns:
    tot = 0.0; cnt = 0; vbest = {}
    for T in (-25, -20, -15):
        bv = min(vs, key=lambda v: sse(T, v, N, gamma[T])[0])
        e, n = sse(T, bv, N, gamma[T])
        tot += e; cnt += n; vbest[T] = bv
    if best is None or tot < best[0]:
        best = (tot, N, vbest, cnt)
tot, N, vbest, cnt = best
print(f"  N {N:.1f} cycles (tau {N*0.12:.2f} s at 1000 rpm), rms {math.sqrt(tot/cnt):.2f} mg; " + ", ".join(f"v({T}) {vbest[T]:.3f}" for T in (-25, -20, -15)))
for T in (-25, -20, -15):
    e, n = sse(T, vbest[T], N, gamma[T])
    print(f"    T {T}: rms {math.sqrt(e/n):.2f} mg at the pooled N")
