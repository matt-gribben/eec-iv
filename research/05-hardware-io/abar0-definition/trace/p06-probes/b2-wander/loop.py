"""EXIT's EGR regulator (8:62DF-8:63F2, its coefficients 1:3B60-1:3B68) closed on a linear plant:
the valve's vacuum a first-order lag (time constant tau) behind the duty, the DPFE's drop a static
gain g (e counts per duty word) of the valve's state, the module's reading filter (8:28A8 with
1:3B84). Arithmetic, not a run: the closed-loop poles against tau and g, the module's pass T.

usage: loop.py [T_s]"""
import cmath
import math
import sys

A, B, C, K = 190 / 1024, 540 / 1024, 1485 / 1024, -1049 / 128   # 1:3B60, 1:3B64, 1:3B62, 1:3B68 / 128
T = float(sys.argv[1]) if len(sys.argv) > 1 else 0.056
TF = 11 / 1024                                                    # 1:3B84, the reading's filter, s


def polymul(p, q):
    r = [0j] * (len(p) + len(q) - 1)
    for i, x in enumerate(p):
        for j, y in enumerate(q):
            r[i + j] += x * y
    return r


def polyadd(p, q):
    n = max(len(p), len(q))
    p, q = [0] * (n - len(p)) + list(p), [0] * (n - len(q)) + list(q)
    return [x + y for x, y in zip(p, q)]


def roots(p):
    """Durand-Kerner on a polynomial, highest power first."""
    p = [x / p[0] for x in p]
    n = len(p) - 1
    z = [(0.4 + 0.9j) ** k for k in range(n)]
    for _ in range(2000):
        nz = []
        for i in range(n):
            num = sum(c * z[i] ** (n - k) for k, c in enumerate(p))
            den = 1
            for j in range(n):
                if j != i:
                    den *= z[i] - z[j]
            nz.append(z[i] - num / den)
        z = nz
    return z


def poles(tau, g, f=1.0):
    """f: where in the pass the A/D converts the reading the next pass uses, as a share of the pass
    after the duty is written (1: at the next pass; run g3250-48 shows about 0.6)."""
    pv, pf = math.exp(-T / tau), math.exp(-f * T / tau)
    kf = T / (TF + T)
    D = [1, -A, -(1 - A)]                      # u: z^2 - A z - (1 - A)
    N = [1, -C, B]                             # e: z^2 - C z + B
    # y(k+1) = pf x(k) + (1 - pf) u(k), x(k+1) = pv x(k) + (1 - pv) u(k): Y/U = (pf (1 - pv) + (1 - pf)(z - pv)) / (z (z - pv))
    lhs = polymul(polymul(polymul(D, [1, -pv]), [1, -(1 - kf)]), [1, 0])
    num = [(1 - pf), pf * (1 - pv) - (1 - pf) * pv]
    rhs = polymul(polymul([K * g * kf, 0], N), num)
    return roots(polyadd(lhs, [-x for x in rhs]))


if __name__ == "__main__":
    print("controller poles: 1 and %.4f; zeros %s" % (-(1 - A), [complex(round(r.real, 3), round(r.imag, 3)) for r in roots([1, -C, B])]))
    f = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
    for g in (0.0, 0.1, 0.2, 0.3, 0.4):
        for tau in (0.05, 0.10, 0.12, 0.13, 0.14, 0.20, 0.30, 0.50, 1.2):
            ps = poles(tau, g, f)
            worst = max(ps, key=abs)
            neg = [p for p in ps if p.real < 0]
            nyq = max(neg, key=abs) if neg else 0
            print("g %.2f tau %.2f: largest |pole| %.3f (%s), the alternating pole %.3f" % (g, tau, abs(worst), complex(round(worst.real, 3), round(worst.imag, 3)), abs(nyq)))
