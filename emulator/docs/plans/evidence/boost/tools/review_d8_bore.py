# Review check of the revised D8: the Roots WOT throttle sized from the sourced 63 mm bore
# (x 0.8, INFERENCE discharge coefficient) at the drive-ratio bound 2.4 and 2.6.
import sys, math
sys.path.insert(0, sys.argv[1])
import model_proto as mp
a63 = 0.8 * math.pi / 4 * 0.063 ** 2
for ratio in (2.4, 2.6):
    for rpm in (2000.0, 3000.0, 4000.0, 5000.0):
        m = mp.Roots(0.99); m.a_thr = a63; m.ratio = ratio
        x = m.init()
        for _ in range(6000):
            m.step(x, dict(rpm=rpm, thr=1.0), 1e-3, 'implicit')
        print('ratio %.1f %4.0f rpm WOT, 63 mm x 0.8 throttle: p_bi %.1f p_im %.1f kPa' % (ratio, rpm, x['p_bi'] / 1e3, x['p_im'] / 1e3))
