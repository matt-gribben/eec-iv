"""INFERENCE arithmetic: RUTH's surface-fuel model (cells as read, operating points from the runs)
mapped onto the plant's v and tau. Compensator inverse of an x-tau film: tau_m = tau (1 - X),
M_eq = X mdot tau, so R = M_eq / (mdot tau_m), X = R / (1 + R), tau = tau_m (1 + R).
"""
G = 453.59237 / 2**37 * 1e3  # mg per 2^-37 lb
gf = [52, 50, 48, 57, 54, 52, 42, 32, 29, 21]
ge = [39, 35, 30, 29, 22, 20, 17, 16, 15, 10]


def col(x):  # Rc5 byte (2 degF a count) to column, fn 1:27B8
    if x <= -15:
        return 0.0
    if x <= 30:
        return (x + 15) / 15
    if x <= 60:
        return 3 + (x - 30) / 10
    return min(9.0, 6 + (x - 60) / 15)


def interp(row, c):
    i = min(int(c), 8)
    return row[i] + (row[i + 1] - row[i]) * (c - i)


def lerp(xs, ys, x):
    if x <= xs[0]:
        return ys[0]
    for i in range(len(xs) - 1):
        if x <= xs[i + 1]:
            return ys[i] + (ys[i + 1] - ys[i]) * (x - xs[i]) / (xs[i + 1] - xs[i])
    return ys[-1]


main_v = ([-30, -20, -15, -10, -7, 0, 16, 30, 35, 50, 65, 75, 88, 100], [0.055, 0.08, 0.09, 0.115, 0.13, 0.165, 0.25, 0.25, 0.414, 0.567, 0.662, 0.733, 0.827, 0.834])
main_t = ([-30, -20, -15, -10, -7, 0, 30, 35, 50, 65, 75, 88, 100], [6.0, 6.0, 6.0, 4.8, 4.3, 3.2, 0.87, 0.48, 0.68, 0.72, 0.74, 0.80, 0.62])
held_v = ([-25, -20, -15, 25, 30, 35, 50, 65, 75, 88, 100], [0.106, 0.189, 0.206, 0.504, 0.25, 0.414, 0.567, 0.662, 0.733, 0.827, 0.834])
held_t = ([-25, -15, 25, 30, 35, 50, 65, 75, 88, 100], [4.44, 4.44, 1.26, 0.87, 0.48, 0.68, 0.72, 0.74, 0.80, 0.62])

# name, coolant degC (run), Rc5, rpm, fuel mg per injection, target32, 0x13C6
pts = [
    ("-20 soak, idle 6-12 s", -17.6, 0, 1237, 39.79, 25776054, 212),
    ("-7 soak, idle 6-12 s", -5.4, 11, 1217, 22.20, 20907607, 173),
    ("0 soak, idle 6-12 s", 1.4, 17, 1186, 19.76, 18547033, 149),
    ("20 soak, idle 6-12 s", 21.1, 35, 1178, 12.98, 12925697, 111),
    ("88 warm idle", 88.5, 95, 818, 6.62, 2163196, 98),
    ("-20 dyno 1500, load 0.94", -16.0, 1, 1500, 71.0, 32849418, 224),
    ("-7 dyno 1500, load 0.88", -4.3, 12, 1500, 56.0, 30866985, 203),
    ("20 dyno 1500, load 0.80", 22.0, 36, 1500, 40.8, 27786840, 136),
    ("88 dyno 1500, load 0.78", 89.0, 96, 1500, 36.0, 9285490, 133),
]
print("point\tT\tcol\tMeq_fill_mg_port\tMeq_empty_mg_port\tmdot_mg_s\ttau_m_s\tX_fill\tv_fill\ttau_fill_s\tX_empty\tv_empty\ttau_empty_s\tmain_v\tmain_tau\theld_v\theld_tau\tplant_film_main_mg\tplant_film_held_mg")
for name, t, x, rpm, fuel, tgt, tcf in pts:
    c = col(x)
    cgf, cge = round(interp(gf, c)), round(interp(ge, c))
    mf = cgf / 2 * tgt * G / 6
    me = cge / 2 * tgt * G / 6
    mdot = fuel * rpm / 120
    tm = tcf / 256
    out = [name, t, round(c, 2)]
    out += [round(mf, 1), round(me, 1), round(mdot, 0), round(tm, 3)]
    for m in (mf, me):
        R = m / (mdot * tm)
        X = R / (1 + R)
        out += [round(X, 3), round(1 - X, 3), round(tm * (1 + R), 2)] if m is mf else [round(X, 3), round(1 - X, 3), round(tm * (1 + R), 2)]
    mtau = lerp(*main_t, t) * (1000 / max(rpm, 1000))
    htau = lerp(*held_t, t) * (1000 / max(rpm, 1000))
    mv, hv = lerp(*main_v, t), lerp(*held_v, t)
    out += [round(mv, 3), round(mtau, 2), round(hv, 3), round(htau, 2), round((1 - mv) * mdot * mtau, 0), round((1 - hv) * mdot * htau, 0)]
    print("\t".join(str(o) for o in out))
