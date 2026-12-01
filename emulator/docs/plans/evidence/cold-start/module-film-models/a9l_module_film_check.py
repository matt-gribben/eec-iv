"""INFERENCE arithmetic: A9L's own surface-fuel model applied per port to a plant run's injected fuel
and air (cold_start_log TSV). Usage: modfilm.py <tsv> <ect degC> <t_enable s>"""
import sys, math

T9CE8 = [[135,135,128,121,112,90,46,2,2,2],[147,147,140,132,122,99,52,4,4,4],[163,163,154,145,134,109,58,5,4,4],
         [179,179,169,158,146,120,67,8,7,6],[195,195,185,173,160,133,78,12,9,8],[213,213,201,189,175,148,93,18,13,9],
         [231,231,220,207,192,167,117,27,19,11],[255,255,242,227,210,191,152,41,29,16]]
T9D38 = [[24,24,24,24,24,24,32,48,48,48]] * 8
MTEISF, MTEFTC, KFT = 2, 16, 77
LB_MG = 453592.37
UNIT_MG = LB_MG / 65536          # one Aisf count
LOAD1_MG = 4 * 6986 * LB_MG / 2**24   # Load 1.0 in mg of air a cylinder (Archg / (4 Engdisp))
STOICH = 14.64

def col_of(ect_c):
    f = ect_c * 9 / 5 + 32
    return min(max((f + 30) / 30, 0), 9)

def row_of(load):
    # fn8CFA: 0.05 -> 0, 0.10 -> 1, 0.60 -> 6, 0.75 -> 7 (rows), linear between
    pts = [(0, 0), (0.05, 0), (0.10, 1), (0.60, 6), (0.75, 7), (2.0, 7)]
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        if load <= x1:
            return y0 + (y1 - y0) * (load - x0) / (x1 - x0) if x1 > x0 else y0
    return 7

def lu(t, r, c):
    r0 = min(int(r), 6); c0 = min(int(c), 8); fr = r - r0; fc = c - c0
    a = t[r0][c0] + (t[r0][c0 + 1] - t[r0][c0]) * fc
    b = t[r0 + 1][c0] + (t[r0 + 1][c0 + 1] - t[r0 + 1][c0]) * fc
    return a + (b - a) * fr

def meq_engine_mg(ect_c, load):
    return lu(T9CE8, row_of(load), col_of(ect_c)) * MTEISF / 2 * UNIT_MG

def tau_s(ect_c, load):
    return int(lu(T9D38, row_of(load), col_of(ect_c))) * MTEFTC / (2 * KFT)

if __name__ == "__main__":
    path, ect, t_en = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
    rows = [l.rstrip("\n").split("\t") for l in open(path)][1:]
    seen = set(); ev = []
    for r in rows:
        key = (r[0], r[1])
        if key in seen:
            continue
        seen.add(key); ev.append(r)
    film = {}; last_t = {}
    tot_inj = tot_air = tot_mod = tot_vap = 0.0
    print("t\tport\trpm\tinj\tair\tMeq_port\tM_mod\tcharge_mod\tlam_mod\tunburned_for_0.9\tlam_plant\tfilm_plant")
    for r in ev:
        t = float(r[0]); p = int(r[1]); inj = float(r[6]); air = float(r[9]); vap = float(r[7])
        if t > t_en:
            break
        load = air / LOAD1_MG
        meq = meq_engine_mg(ect, load) / 8; tau = tau_s(ect, load)
        m = film.get(p, 0.0); dt = t - last_t.get(p, t)
        if p not in last_t:
            dt = 0.25  # first event: the injections since the key
        rpm = float(r[2])
        mdot = inj * rpm / 120 if rpm > 0 else 0.0   # this port's fuel flow, mg/s
        x = min(meq / (mdot * tau), 1.0) if mdot > 0 else 0.0
        dm = x * inj - m * (1 - math.exp(-dt / tau))
        m += dm; film[p] = m; last_t[p] = t
        charge = inj - dm
        lam = air / (STOICH * charge) if charge > 0 else float("inf")
        unb = 1 - air / (0.9 * STOICH * charge) if charge > 0 else float("nan")
        if inj > 0:
            tot_inj += inj; tot_air += air; tot_mod += charge; tot_vap += vap
        print(f"{t:.3f}\t{p}\t{r[2]}\t{inj:.1f}\t{air:.0f}\t{meq:.0f}\t{m:.0f}\t{charge:.1f}\t{lam:.2f}\t{unb:.2f}\t{r[10]}\t{r[8]}")
    print(f"# to {t_en} s: injected {tot_inj:.0f} mg, air {tot_air:.0f} mg, module-model charge fuel {tot_mod:.0f} mg (mean lambda {tot_air/(STOICH*tot_mod):.2f}), plant burned vapour {tot_vap:.0f} mg (mean lambda {tot_air/(STOICH*tot_vap):.2f}); module film at the end {sum(film.values()):.0f} mg engine")
