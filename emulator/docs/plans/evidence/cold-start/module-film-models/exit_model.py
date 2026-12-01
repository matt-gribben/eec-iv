"""EXIT's transient-fuel model from its calibration (ROM bytes read with eec-bench), in SI.
Arithmetic from 8:5A71-8:5BFE and 1:7903 (see the note). INFERENCE: film count = 2^-16 lb."""
import math
LB = 453.59237
CNT = 2 ** -16 * LB * 1000  # mg per film count
SS = [[0]*10, [29,28,26,24,22,22,8,8,5,5], [57,57,51,47,45,32,16,16,10,10], [86,85,77,70,67,48,24,24,14,15],
      [114,113,102,94,89,64,32,32,19,20], [143,141,128,119,112,80,40,40,24,25], [171,170,154,143,134,96,48,48,29,30],
      [228,226,205,188,179,128,64,64,39,40]]
TF = [35,33,32,49,43,40,24,19,16,16]       # 1:2C6C, film below target (filling)
TE = [205,208,204,230,165,138,118,80,70,67]  # 1:2CBC, film above target (emptying)
def curve(pts, x):  # pts ascending (x, y)
    if x <= pts[0][0]: return pts[0][1]
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        if x <= x1: return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return pts[-1][1]
COL = [(-15, 0), (35, 48), (78, 96), (105, 144)]  # 1:2B70, X = degF/2, Y 1/16 col
ROW = [(6554, 0), (16384, 768), (32768, 1792)]    # 1:2B7C, load x 32768, Y 1/256 row
FSS = [(3200, 8192), (4000, 9830), (12000, 13107), (20000, 19661)]  # 1:2BC4, rpm x 4
FTF = [(0, 49152), (3200, 32768), (3400, 28672), (3600, 28672), (3800, 24576), (4000, 16384)]  # 1:2BFC
FTE = [(3200, 24576), (3600, 16384), (3800, 14746), (4000, 9830), (4400, 8192), (4800, 4915)]  # 1:2BDC
def interp1(row, c):
    i = min(int(c), 8); f = c - i
    return row[i] + (row[i+1] - row[i]) * f if i < 9 else row[9]
def table(c, r):
    i = min(int(r), 6); f = r - i
    return interp1(SS[i], c) + (interp1(SS[i+1], c) - interp1(SS[i], c)) * f
def col_of(ect_c):
    return curve(COL, (ect_c * 9 / 5 + 32) / 2) / 16
def model(ect_c, load, rpm):
    c = col_of(ect_c); r = curve(ROW, load * 32768) / 256
    ss = table(c, r) * 3 * 2 * curve(FSS, rpm * 4) / 65536
    tf = interp1(TF, c) * 7 * curve(FTF, rpm * 4) / 65536 / 256
    te = interp1(TE, c) * 7 * curve(FTE, rpm * 4) / 65536 / 256
    return ss * CNT, tf, te
if __name__ == "__main__":
    print("ECT degC | M_eq engine mg (load 0.35, 900 rpm) | per port | tau fill s | tau empty s || load 0.6 2000 rpm: M_eq/port, tau fill, tau empty")
    for f in [-30, 3.3, 36.7, 70, 98.7, 127.3, 156, 174, 192, 210]:
        c = (f - 32) * 5 / 9
        a = model(c, 0.35, 900); b = model(c, 0.6, 2000)
        print(f"{c:6.1f} | {a[0]:6.0f} | {a[0]/6:5.1f} | {a[1]:.3f} | {a[2]:.2f} || {b[0]/6:5.1f} | {b[1]:.3f} | {b[2]:.3f}")
    print("operating points (logged): ECT, load, rpm, injected mg/inj -> M_eq/port, tau_fill, X=M/(mdot tau_fill), v; X with tau_empty")
    for name, e, air, rpm, inj in [("-20 (the -7 point, INFERENCE)", -20, 205, 880, 40), ("-7 held B4 idle 3-5 s", -7, 205, 880, 40),
                                   ("0 main idle 2.5-4.5 s", 0.3, 215, 865, 32.4), ("0 main idle 11.5 s", 1.5, 201, 937, 21.4),
                                   ("20 main idle 2.5-4.5 s", 20.3, 166, 1090, 18.5), ("20 main idle 11.5 s", 21.3, 160, 926, 13.9),
                                   ("88 dyno 2000 rpm 35 %", 89.4, 375, 2000, 27.3), ("88 warm idle", 88.6, 107, 850, 8.0)]:
        m, tf, te = model(e, air / 599.0, rpm)
        mdot = inj * rpm / 120  # mg/s a port
        Xf = m / 6 / (mdot * tf); Xe = m / 6 / (mdot * te)
        print(f"{name:32s} M/port {m/6:5.1f} mg  tau_f {tf:.3f}  tau_e {te:.2f}  mdot {mdot:5.0f} mg/s  X_f {Xf:.2f} v {1-Xf:.2f} | X_e {Xe:.2f} v {1-Xe:.2f}")
