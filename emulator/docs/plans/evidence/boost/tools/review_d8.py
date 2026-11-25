# Review check of plan D8 "both": fit the throttle so a pass-through (no blower) meets the legacy
# divider at 3000 rpm WOT, then put that throttle in the prototype Roots and turbo models.
import sys, math
sys.path.insert(0, sys.argv[1])
import model_proto as mp

def legacy(rpm, thr=1.0, valve=0.3):
    area = 0.01 + 0.10 * valve + 2.0 * thr ** 1.5
    return area / (area + 1.6e-4 * rpm)

for rpm in (800, 3000, 4500, 5000):
    print('legacy divider WOT %4d rpm: %.3f baro = %.1f kPa' % (rpm, legacy(rpm), legacy(rpm) * 101.3))

# pass-through Roots: blower replaced by a pass-through = ratio ~0 and bypass fully open with big area
def roots_steady(a_thr, rpm, passthrough):
    m = mp.Roots(0.99)
    m.a_thr = a_thr
    if passthrough:
        m.ratio = 0.0
        m.a_bp = 0.1  # wide open path p_im <-> p_bi
        m.p_open, m.p_close = 1e9, 2e9  # x_bp = 1 always
    x = m.init()
    inp = dict(rpm=rpm, thr=1.0)
    for _ in range(6000):
        m.step(x, inp, 1e-3, 'implicit')
        if passthrough:
            x['x_bp'] = 1.0
    return x

target = legacy(3000) * 101.3e3
lo, hi = 1e-5, 1e-2
for _ in range(60):
    mid = math.sqrt(lo * hi)
    p = roots_steady(mid, 3000.0, True)['p_im']
    if p < target:
        lo = mid
    else:
        hi = mid
a_fit = math.sqrt(lo * hi)
print('pass-through throttle area meeting the divider at 3000 WOT: %.3e m2 (proto %.3e m2, 63 mm bore x0.8 = %.3e m2)' % (
    a_fit, mp.Roots().a_thr, 0.8 * math.pi / 4 * 0.063 ** 2))
for rpm in (2000.0, 3000.0, 4000.0, 5000.0):
    xp = roots_steady(a_fit, rpm, True)
    xa = roots_steady(a_fit, rpm, False)
    xb = roots_steady(mp.Roots().a_thr, rpm, False)
    print('  %4.0f rpm WOT: pass-through p_im %.1f kPa (divider %.1f); with M90, fitted throttle: p_bi %.1f p_im %.1f kPa; proto throttle: p_bi %.1f p_im %.1f kPa' % (
        rpm, xp['p_im'] / 1e3, legacy(rpm) * 101.3, xa['p_bi'] / 1e3, xa['p_im'] / 1e3, xb['p_bi'] / 1e3, xb['p_im'] / 1e3))
