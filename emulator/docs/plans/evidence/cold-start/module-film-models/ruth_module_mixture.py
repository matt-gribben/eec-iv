"""INFERENCE arithmetic: the mixture RUTH's own surface-fuel model expects at each charge of one
port, from a dry port at the key, given the fuel the module delivered to that port (the plant
log's inj_mg) and the air it drew. Module law (8:5928-8:5B48, 0:35F7-0:3712): film -> M_eq with
time constant tau_m (fill or empty table), fuel to the charge = injected - film change. M_eq per
port = gain/2 x cell x 2^17 x 2^-37 lb / 6 (GAIN = fill or empty table). No loss term (the module
has none). Prints per charge: t, rpm, inj, air, M_eq, film, module-burned, lambda module, lambda plant.
usage: python3 -I crank_ruth.py PLANT_TSV RC5 PORT GAIN(fill|empty) [TMAX]
"""
import math, sys

T2840 = [[105, 105, 89, 71, 61, 36, 25, 18, 15, 14], [134, 134, 116, 98, 79, 60, 38, 25, 18, 18], [157, 157, 138, 113, 97, 69, 54, 34, 30, 25], [177, 177, 155, 129, 113, 96, 72, 44, 36, 28], [193, 193, 173, 155, 141, 108, 96, 69, 48, 32], [214, 214, 185, 171, 157, 135, 120, 84, 57, 39], [232, 232, 204, 189, 172, 159, 147, 108, 69, 49], [252, 252, 230, 220, 204, 165, 165, 129, 84, 53]]
TCF = [[70, 48, 45, 32, 31, 29, 31, 32, 30, 22]] * 4 + [[78, 64, 56, 40, 38, 36, 40, 44, 42, 32]] * 4
TCE = [[125, 103, 92, 78, 77, 75, 80, 75, 61, 51]] * 8
GF = [52, 50, 48, 57, 54, 52, 42, 32, 29, 21]
GE = [39, 35, 30, 29, 22, 20, 17, 16, 15, 10]
G = 453.59237 / 2**37 * 1e3  # mg


def col(x):
    if x <= -15:
        return 0.0
    if x <= 30:
        return (x + 15) / 15
    if x <= 60:
        return 3 + (x - 30) / 10
    return min(9.0, 6 + (x - 60) / 15)


def row(load):
    return min(7.0, max(0.0, (load - 0.1) / 0.1))


def bil(t, r, c):
    i, j = min(int(r), 6), min(int(c), 8)
    fr, fc = r - i, c - j
    a = t[i][j] + (t[i][j + 1] - t[i][j]) * fc
    b = t[i + 1][j] + (t[i + 1][j + 1] - t[i + 1][j]) * fc
    return a + (b - a) * fr


def lin(v, c):
    j = min(int(c), 8)
    return v[j] + (v[j + 1] - v[j]) * (c - j)


path, rc5, port, which = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
tmax = float(sys.argv[5]) if len(sys.argv) > 5 else 3.0
c = col(rc5)
g = round(lin(GF if which == "fill" else GE, c))
rows = [l.rstrip("\n").split("\t") for l in open(path)][1:]
M = 0.0
last_t = None
print("t\trpm\tinj_mg\tair_mg\tMeq_mg\tfilm_mg\tburn_mod_mg\tlam_mod\tlam_plant\tplant_film_mg")
for r in rows:
    t, p, rpm, inj, vap, film, air, lam = float(r[0]), int(r[1]), float(r[2]), float(r[6]), float(r[7]), float(r[8]), float(r[9]), r[10]
    if p != port or t > tmax:
        continue
    load = air / 519.4
    ro = row(load)
    meq = g / 2 * round(bil(T2840, ro, c)) * 2**17 * G / 6
    dt = 0.0 if last_t is None else t - last_t
    last_t = t
    if inj == 0 and M == 0:
        continue
    tau = (round(bil(TCF, ro, c)) if meq >= M else round(bil(TCE, ro, c))) * 14 / 4 / 256
    # the film over one cycle of this port, toward M_eq (the module's continuous law)
    newM = meq + (M - meq) * math.exp(-dt / tau) if dt > 0 else min(meq, inj)
    burn = max(0.0, inj - (newM - M))
    M = newM
    lm = air / (burn * 14.64) if burn > 0 else float("inf")
    print(f"{t:.3f}\t{rpm:.0f}\t{inj:.1f}\t{air:.0f}\t{meq:.0f}\t{M:.0f}\t{burn:.1f}\t{lm:.2f}\t{lam}\t{film}")
