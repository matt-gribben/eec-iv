# Build B5 (plan bob-plant-models.md answer 13; module-film-models.md section 6): the cold loss
# refitted to Ma 2005's per-cycle traces with an engine's own module film in. Run beside
# refit_gamma_b5.py (which holds Ma's traces and the files' module films): python3 refit_gamma_b5_law.py
#
# The plant's law per cylinder and cycle from a dry port, v and N fixed at the engine file's module
# film at Ma's coolant (N = tau / 0.12 s: Ma's cycles 3 on run above 1000 rpm, where the file holds
# tau in cycles from fuel_film_ref_rpm), u = 0, fitted by least squares to MBFM over cycles 3 on
# (Ma p. 131 footnote 26: cycles 1-2 poorly measured). Three placements of the loss:
#   delivery: the port uses U(RINJ), U(m) = m (1 - (2/pi) atan(m / gamma)) (build B4's term, Ma's
#             Eq. 2.18 arctan on the raw injected mass); the used mass splits into v and the film.
#   charge:   RINJ splits into v and the film; what reaches the cylinder in the charge, c = v RINJ +
#             the film's return, burns U(c); the rest is lost.
#   Ma:       Ma's own gamma (Fig. 5.6) on delivery with a constant share L of what reaches the
#             cylinder lost (Eq. 2.18's UFF20 factor), L fitted.
import io
import contextlib
import math

with contextlib.redirect_stdout(io.StringIO()):
    import refit_gamma_b5 as base

data, interp, ENGINES, U, gamma_ma = base.data, base.interp, base.ENGINES, base.U, base.gamma_ma


def sim(rinj, v, N, g, where, L=0.0):
    F = 0.0
    out = []
    for r in rinj:
        ret = F / N
        F -= ret
        if where == 'charge':
            out.append(U(v * r + ret, g))
            F += (1 - v) * r
        else:
            c = U(r, g)
            out.append((1 - L) * (v * c + ret))
            F += (1 - v) * c
    return out


def err(T, v, N, g, where, L=0.0):
    e = n = 0
    for rinj, m in data[T]:
        s = sim(rinj, v, N, g, where, L)
        for k in range(2, len(m)):
            e += (s[k] - m[k]) ** 2
            n += 1
    return math.sqrt(e / n)


def gamma_for(share, c, m):
    """gamma with U(c) / m = share."""
    lo, hi = 1.0, 20000.0
    for _ in range(100):
        g = (lo + hi) / 2
        if U(c, g) / m < share:
            lo = g
        else:
            hi = g
    return g


for name, (xs, vs, taus) in ENGINES.items():
    print(name)
    for T in (-25, -20, -15, 25):
        v, tau = interp(xs, vs, T), interp(xs, taus, T)
        N = tau / 0.12
        line = f"  {T:>4} degC: v {v:.3f} tau {tau:.2f} s (N {N:.1f})"
        for where in ('delivery', 'charge'):
            g = min(range(5, 3000), key=lambda g: err(T, v, N, g, where))
            c12 = [[round(x) for x in sim(r, v, N, g, where)[:2]] for r, m in data[T]]
            line += f" | {where}: gamma {g} mg, rms {err(T, v, N, g, where):.2f} mg, cycles 1-2 {c12}"
        L = min((x / 1000 for x in range(0, 990)), key=lambda L: err(T, v, N, gamma_ma[T], 'Ma', L))
        line += f" | Ma gamma {gamma_ma[T]} + L {L:.3f}: rms {err(T, v, N, gamma_ma[T], 'Ma', L):.2f}"
        line += f" | measured cycles 1-2 {[m[:2] for r, m in data[T]]}"
        print(line)
    # 10 degC: no trace printed; Ma's measured UFF20 there (the burned share at cycle 20, Figs 2.13
    # and 5.5) is 0.63-0.67. Cycle-20 pulse m20 on the line between Ma's -15 degC (86 mg, the two
    # tests' mean) and 25 degC (17.5 mg) cycle-20 pulses: 45 mg (INFERENCE; 30-60 mg bracket). The
    # charge at cycle 20 is f m20, f from a dry port on constant pulses (the film still filling, a
    # lower bound) to 1 (the film full from the crank pulses).
    v, tau = interp(xs, vs, 10), interp(xs, taus, 10)
    N = tau / 0.12
    f_dry = v + (1 - v) * (1 - (1 - 1 / N) ** 19)
    rows = [(m, round(gamma_for(0.65, f_dry * m, m)), round(gamma_for(0.65, m, m))) for m in (30, 45, 60)]
    mid = (gamma_for(0.65, f_dry * 45, 45) + gamma_for(0.65, 45, 45)) / 2
    print(f"    10 degC, charge: v {v:.3f} N {N:.1f} f_dry {f_dry:.3f}; (m20, gamma at f_dry, gamma at f 1) {rows}; mid at 45 mg {mid:.0f}")
