"""INFERENCE arithmetic: plant v and tau implied by A9L's surface-fuel model at the module's own idle
points (bench logs parsed by parse.py), against the plant curves of main and the held refit."""
import sys

def lin(xs, ys, x):
    if x <= xs[0]:
        return ys[0]
    if x >= xs[-1]:
        return ys[-1]
    for i in range(len(xs) - 1):
        if xs[i] <= x <= xs[i + 1]:
            return ys[i] + (ys[i + 1] - ys[i]) * (x - xs[i]) / (xs[i + 1] - xs[i])

MAIN_V = ([-30, -20, -15, -10, -7, 0, 16, 30, 40, 50, 60, 70, 80], [0.055, 0.08, 0.09, 0.115, 0.13, 0.165, 0.25, 0.25, 0.27, 0.33, 0.41, 0.43, 0.47])
MAIN_T = ([-30, -20, -15, -10, -7, 0, 30, 40, 50, 60, 70, 80], [6.0, 6.0, 6.0, 4.8, 4.3, 3.2, 0.87, 0.68, 0.62, 0.64, 0.52, 0.57])
HELD_V = ([-25, -20, -15, 25, 30, 40, 50, 60, 70, 80], [0.106, 0.189, 0.206, 0.504, 0.25, 0.27, 0.33, 0.41, 0.43, 0.47])
HELD_T = ([-25, -15, 25, 30, 40, 50, 60, 70, 80], [4.44, 4.44, 1.26, 0.87, 0.68, 0.62, 0.64, 0.52, 0.57])
TAU_CELL = {24: 24 * 16 / 154, 36: 36 * 16 / 154, 48: 48 * 16 / 154}

def tau_mod(ect_c):
    f = ect_c * 9 / 5 + 32; col = (f + 30) / 30
    cells = [24, 24, 24, 24, 24, 24, 32, 48, 48, 48]
    c0 = min(int(col), 8); fr = col - c0
    v = cells[c0] + (cells[c0 + 1] - cells[c0]) * fr
    return int(v) * 16 / 154

print("run\tt_s\tECT\trpm\tfuel_mg_cyl\tlambse\tport_flow_mg_s\tMeq_port_mg\ttau_mod_s\tX_mod\tv_mod\ttau_plant_s\tH_mod_s\tv_main\ttau_main\tfilm_main_mg\tratio_main\tv_held\ttau_held\tfilm_held_mg\tratio_held")
for path, times in [(a.split(":")[0], [float(x) for x in a.split(":")[1].split(",")]) for a in sys.argv[1:]]:
    rows = [l.rstrip("\n").split("\t") for l in open(path)]
    hdr = rows[0]; rows = rows[1:]
    ix = {h: i for i, h in enumerate(hdr)}
    for t in times:
        r = min(rows, key=lambda r: abs(float(r[ix["t_s"]]) - t))
        ect = float(r[ix["ect_c"]]); rpm = float(r[ix["rpm"]]); fuel = float(r[ix["fuel_cyl_mg"]])
        meq = float(r[ix["aisf_port_mg"]]); lam = float(r[ix["lambse1"]])
        flow = fuel * rpm / 120
        tau = tau_mod(ect)
        # The module injects the film's rate of change (a compensator), the inverse of an x-tau
        # film: its time constant is tau (1 - X), its target X tau m_dot. So R = H / tau_m,
        # X = R / (1 + R), tau = tau_m (1 + R).
        rr = meq / (flow * tau)
        x = rr / (1 + rr)
        tau_p = tau * (1 + rr)
        vm, tm = lin(*MAIN_V, ect), lin(*MAIN_T, ect)
        vh, th = lin(*HELD_V, ect), lin(*HELD_T, ect)
        fm = (1 - vm) * flow * tm; fh = (1 - vh) * flow * th
        print(f"{path.split('/')[-1]}\t{float(r[ix['t_s']]):.1f}\t{ect:.1f}\t{rpm:.0f}\t{fuel:.1f}\t{lam:.3f}\t{flow:.0f}\t{meq:.0f}\t{tau:.2f}\t{x:.3f}\t{1-x:.2f}\t{tau_p:.2f}\t{meq/flow:.2f}\t{vm:.3f}\t{tm:.2f}\t{fm:.0f}\t{fm/meq:.1f}\t{vh:.3f}\t{th:.2f}\t{fh:.0f}\t{fh/meq:.1f}")
