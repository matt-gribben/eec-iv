# Build B5: the pulse-mass saturation's gamma refitted to Ma 2005's per-cycle traces with an engine's
# own module film in (plan bob-plant-models.md answer 13; module-film-models.md section 6). This
# script holds the traces and the files' module films and fits the saturation on the delivery (build
# B4's placement); refit_gamma_b5_law.py imports it and compares that with the saturation on the
# charge, the placement the build took, and with Ma's gamma plus a constant share.
#
# The plant's law per cylinder and cycle, dry start (as refit_ma05_b4.py): used = U(RINJ), U(m) =
# m (1 - (2/pi) atan(m / gamma)) (Ma Eq. 2.18's arctan factor; the rest is lost); return = F / N;
# burned = v used + (1 - u) return; F gains (1 - v) used and loses the return. Here v and N are
# fixed from the engine file's module film at Ma's coolant (N = tau / 0.12 s: Ma's cycles 3 on run
# above 1000 rpm, where the file holds tau in cycles from fuel_film_ref_rpm), u = 0 (the film is
# Ma's mass-conserving one), and gamma alone is fitted by least squares to MBFM over cycles 3 on
# (Ma p. 131 footnote 26: cycles 1-2 poorly measured). For comparison: Ma's own gamma (Fig. 5.6)
# with a constant loss L on all that reaches the cylinder (Eq. 2.18's UFF20 factor) fitted instead.
import math

# Ma's per-cycle traces (film-sources.md 6.2), as refit_ma05_b4.py reads them.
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
gamma_ma = gamma


def interp(xs, ys, x):
    if x <= xs[0]:
        return ys[0]
    if x >= xs[-1]:
        return ys[-1]
    for i in range(1, len(xs)):
        if x <= xs[i]:
            return ys[i - 1] + (x - xs[i - 1]) * (ys[i] - ys[i - 1]) / (xs[i] - xs[i - 1])


ENGINES = {
    # The files' v and tau below and at 30 degC (module film, build B5).
    'ford-302-ho-1989 (A9L)': ([-17.5, -4.4, 2.3, 22.1, 30], [0.85, 0.80, 0.77, 0.76, 0.25], [2.94, 3.14, 3.22, 3.51, 0.87]),
    'ford-duratec-2.5-24v-v6 (RUTH)': ([-17.6, -5.4, 1.4, 21.1, 30], [0.535, 0.405, 0.37, 0.295, 0.25], [1.93, 2.07, 1.92, 1.86, 0.87]),
}


def U(m, g):
    return m * (1 - 2 / math.pi * math.atan(m / g)) if g else m


def sim(rinj, v, N, L, g):
    F = 0.0
    out = []
    for r in rinj:
        c = U(r, g)
        ret = F / N
        F -= ret
        out.append((1 - L) * (v * c + ret))
        F += (1 - v) * c
    return out


def err(T, v, N, L, g):
    e = n = 0
    for rinj, m in data[T]:
        s = sim(rinj, v, N, L, g)
        for k in range(2, len(m)):
            e += (s[k] - m[k]) ** 2
            n += 1
    return math.sqrt(e / n)


for name, (xs, vs, taus) in ENGINES.items():
    print(name)
    for T in (-25, -20, -15, 25):
        v, tau = interp(xs, vs, T), interp(xs, taus, T)
        N = tau / 0.12
        g = min(range(5, 1000), key=lambda g: err(T, v, N, 0.0, g))
        L = min((x / 1000 for x in range(0, 990)), key=lambda L: err(T, v, N, L, gamma_ma[T]))
        c12 = [[round(x, 1) for x in sim(r, v, N, 0.0, g)[:2]] for r, m in data[T]]
        c12L = [[round(x, 1) for x in sim(r, v, N, L, gamma_ma[T])[:2]] for r, m in data[T]]
        meas = [m[:2] for r, m in data[T]]
        print(f"  {T:>4} degC: v {v:.3f} tau {tau:.2f} s (N {N:.1f}) | gamma {g} mg rms {err(T, v, N, 0.0, g):.2f} mg, cycles 1-2 {c12}"
              f" | Ma gamma {gamma_ma[T]} with L {L:.3f}: rms {err(T, v, N, L, gamma_ma[T]):.2f}, cycles 1-2 {c12L} | measured {meas}")


# 10 degC: no trace printed, but Ma's measured UFF20 (burned share at cycle 20, Fig. 2.13 / 5.5):
# 0.63-0.67. With the cycle-20 pulse m20 on the line from -15 degC (86 mg, the two tests' mean) to
# 25 degC (17.5 mg), 45 mg (INFERENCE; 30-60 mg bracket), solve U(m20)/m20 x f = 0.65, f the share
# of the used fuel that burns at cycle 20 with the film still filling: f from a dry start on
# constant pulses (a lower bound) to 1 (the crank pulses having filled the film; an upper bound).
def gamma_for(share, m):
    lo, hi = 1.0, 5000.0
    for _ in range(100):
        g = (lo + hi) / 2
        if U(m, g) / m < share:
            lo = g
        else:
            hi = g
    return g


print('10 degC from UFF20 0.65:')
for name, (xs, vs, taus) in ENGINES.items():
    v, tau = interp(xs, vs, 10), interp(xs, taus, 10)
    N = tau / 0.12
    f_dry = v + (1 - v) * (1 - (1 - 1 / N) ** 19)
    rows = []
    for m in (30, 45, 60):
        rows.append((m, round(gamma_for(0.65 / f_dry, m)), round(gamma_for(0.65, m))))
    mid = (gamma_for(0.65 / f_dry, 45) + gamma_for(0.65, 45)) / 2
    print(f"  {name}: v {v:.3f} N {N:.1f} f_dry {f_dry:.3f}; (m20, gamma with f_dry, gamma with f 1): {rows}; mid at 45 mg {mid:.0f}")
