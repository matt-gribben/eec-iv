# Review check of the revised D8 idle rule: one closed-throttle area (leakage + idle valve) fitted on
# a pass-through to the legacy divider at 800 rpm warm idle, then the same area on a 3000 rpm
# closed-throttle overrun against the divider there. Prototype Roots geometry (3.8 L) with the
# blower replaced by a pass-through, as review_d8.py does.
import sys, math
sys.path.insert(0, sys.argv[1])
import model_proto as mp

def legacy(rpm, thr, valve):
    area = 0.01 + 0.10 * valve + 2.0 * thr ** 1.5
    return area / (area + 1.6e-4 * rpm)

def passthrough(a_closed, rpm):
    m = mp.Roots(0.99)
    m.a_leak, m.a_thr = a_closed, 0.0
    m.ratio, m.a_bp = 0.0, 0.1
    m.p_open, m.p_close = 1e9, 2e9
    x = m.init()
    for _ in range(8000):
        m.step(x, dict(rpm=rpm, thr=0.0), 1e-3, 'implicit')
        x['x_bp'] = 1.0
    return x['p_im']

for valve in (0.2, 0.3, 0.5):
    target = legacy(800, 0.0, valve) * mp.PA
    lo, hi = 1e-7, 1e-3
    for _ in range(50):
        mid = math.sqrt(lo * hi)
        if passthrough(mid, 800.0) < target:
            lo = mid
        else:
            hi = mid
    a = math.sqrt(lo * hi)
    p800, p3000 = passthrough(a, 800.0), passthrough(a, 3000.0)
    print('valve %.1f: area %.3e m2; 800 rpm p_im %.1f kPa (divider %.1f); 3000 rpm overrun p_im %.1f kPa (divider %.1f), gap %+.1f kPa' % (
        valve, a, p800 / 1e3, target / 1e3, p3000 / 1e3, legacy(3000, 0.0, valve) * mp.PA / 1e3,
        (p3000 - legacy(3000, 0.0, valve) * mp.PA) / 1e3))
