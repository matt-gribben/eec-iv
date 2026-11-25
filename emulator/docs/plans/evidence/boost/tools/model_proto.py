# Boost-model prototype: mean-value turbo (wastegate, PWM bleed solenoid) and Roots blower (bypass)
# at a fixed step, to measure numerical behaviour. Generic parameters (INFERENCE), not fitted to a
# T25 or an M90. Run: python3 -I model_proto.py
import math

R, CP, G = 287.0, 1005.0, 1.4
RE, CPE, GE = 289.0, 1150.0, 1.33
XG = (G - 1) / G
PA, TA = 101300.0, 298.0


def psi0(pr, g=G):
    pr = max(pr, (2 / (g + 1)) ** (g / (g - 1)))
    return math.sqrt(max(2 * g / (g - 1) * (pr ** (2 / g) - pr ** ((g + 1) / g)), 0.0))


def psi_li(pr, pli, g=G):
    if pr <= pli:
        return psi0(pr, g)
    return psi0(pli, g) * (1 - pr) / (1 - pli)


def orifice(a_eff, pu, tu, pd, pli, r=R, g=G):
    """Compressible orifice, reverse flow by symmetry; returns mass flow u -> d (kg/s)."""
    if a_eff <= 0:
        return 0.0
    if pd <= pu:
        return a_eff * pu / math.sqrt(r * tu) * psi_li(pd / pu, pli, g)
    return -a_eff * pd / math.sqrt(r * tu) * psi_li(pu / pd, pli, g)


def drop(c, t, m, p):  # incompressible restriction drop (E02 eq. 1)
    return c * t * m * m / p


class Turbo:
    def __init__(s, pli=0.99):
        s.pli = pli
        s.vd, s.ve0, s.rc = 1.993e-3, 0.88, 8.0
        s.v_c, s.v_ic, s.v_im, s.v_em = 1.5e-3, 2.5e-3, 2.5e-3, 0.8e-3
        s.v_af, s.v_t = 3.0e-3, 3.0e-3
        s.D, s.a1, s.a2 = 0.056, 0.362, 0.90
        s.eta_max, s.phi_max, s.n_max = 0.72, 0.22, 2400.0
        s.c0, s.kt, s.etat_max, s.bsr_max, s.ct, s.rt = 2.6e-5, 2.27, 0.65, 0.65, 3.0, 0.026
        s.J, s.cf = 2.5e-5, 1e-6
        s.a_wg = 0.8 * 4.0e-4
        s.a_thr, s.a_leak = 0.8 * 2.4e-3, 1.5e-5
        s.c_af, s.c_ic, s.c_es = 7.0e7, 3.5e8, 1.6e8
        s.p_crack, s.p_full, s.u_min, s.k_b = 50e3, 90e3, 0.10, 2.5
        s.tau_act, s.tau_x = 0.10, 0.05
        s.c_r = 4.0e6  # restriction path through a slow compressor (Pa per (kg/s)^2 * K/Pa form)

    def init(s):
        return dict(p_af=PA, p_c=PA, p_ic=PA, p_im=PA, p_em=PA, p_t=PA, w=0.0, p_act=PA, x_wg=0.0)

    def comp_flow(s, p01, t01, p02, w):
        n = w / (2 * math.pi)
        u = w * s.D / 2
        rho = p01 / (R * t01)
        pr = p02 / p01
        wr = 0.0
        if pr < 1.0:  # restriction path below PR 1 (plant extension 2)
            dp = p01 - p02
            dl = 1000.0
            k = math.sqrt(p01 / (s.c_r * t01))
            wr = k * math.sqrt(dp) if dp >= dl else k * dp / math.sqrt(dl)
        if u < 1.0:
            return wr, 0.0
        psi = CP * t01 * (pr ** XG - 1) / (0.5 * u * u)
        sl = 0.95 * s.a2
        if psi <= 0:
            phi = s.a1
        elif psi < sl:
            phi = s.a1 * math.sqrt(1 - (psi / s.a2) ** 2)
        else:  # tangent line on the surge side (plant extension 1)
            f0 = s.a1 * math.sqrt(1 - 0.95 ** 2)
            d0 = -s.a1 * (sl / s.a2 ** 2) / math.sqrt(1 - 0.95 ** 2)
            phi = max(f0 + d0 * (psi - sl), 0.0)
        return max(phi * rho * n * s.D ** 3, wr), phi

    def eta_c(s, phi, w, t01):
        ncorr = w / (2 * math.pi) / math.sqrt(t01 / 298.0)
        e = s.eta_max * (1 - 10 * (phi - s.phi_max) ** 2) * (1 - 0.5 * ((ncorr - s.n_max) / s.n_max) ** 2)
        return min(max(e, 0.3), s.eta_max)

    NS = 5  # p_af, p_c, p_im, p_em, p_t

    def flows(s, x, inp, P):
        """All algebraic quantities and the pressure derivatives at P = (p_af, p_c, p_im, p_em, p_t).
        Every restriction sits between two volumes (E02/E07/S24 component structure), so no flow
        depends on the previous step's value."""
        p_af, p_c, p_ic, p_im, p_em, p_t = P
        rpm, thr = inp['rpm'], inp['thr']
        w = x['w']
        # air filter: incompressible restriction ambient -> p_af, linear below 1 kPa (E07 eq. 2)
        m_af = inc_flow(s.c_af, PA, TA, p_af)
        p01 = p_af
        m_c, phi = s.comp_flow(p01, TA, p_c, w)
        pr = p_c / p01
        eta = s.eta_c(phi, w, TA) if pr > 1 else 1.0
        t_c = TA * (1 + max(pr ** XG - 1, 0.0) / eta)
        p_cmp = m_c * CP * (t_c - TA)
        tau_c = p_cmp / w if (pr > 1 and w * s.D / 2 >= 1.0) else 0.0
        eps = max(0.8 - 0.25 * m_c / 0.15, 0.4)
        t_ic = t_c - eps * (t_c - TA)
        a = s.a_leak + s.a_thr * thr ** 1.5
        # intercooler core: incompressible restriction between V_c and V_ic (E02 eq. 3, quadratic term)
        m_icf = inc_flow(s.c_ic, p_c, t_c, p_ic)
        m_thr = orifice(a, p_ic, t_ic, p_im, s.pli)
        t_im = t_ic + 5.0
        n = rpm / 60.0
        pe_pm = max(p_em / p_im, 0.2)
        ve = s.ve0 * (s.rc - pe_pm ** (1 / G)) / (s.rc - 1)
        m_cyl = ve * s.vd * n / 2 * p_im / (R * t_im)
        lam = 0.85 if p_im > 110e3 else 1.0
        m_ex = m_cyl * (1 + 1 / (14.6 * lam))
        t_em = 650 + 550 * (1 - math.exp(-m_cyl / 0.05))
        pit = min(p_t / p_em, 1.0)
        lin = 0.98
        fpi = math.sqrt(max(1 - pit ** s.kt, 0.0)) if pit <= lin else math.sqrt(1 - lin ** s.kt) * (1 - pit) / (1 - lin)
        m_t = s.c0 * fpi * p_em / math.sqrt(t_em)
        m_w = orifice(s.a_wg * x['x_wg'], p_em, t_em, p_t, s.pli, RE, GE)
        t_t = t_em - 150.0
        m_es = inc_flow(s.c_es, p_t, t_t, PA)
        dhs = CPE * t_em * (1 - pit ** ((GE - 1) / GE))
        cs = math.sqrt(max(2 * dhs, 1e-9))
        bsr = w * s.rt / cs
        # E07 eq. 23 with c_t = 1/BSR_max^2: a parabola through the origin, so the torque
        # P_t / w = m * dhs * eta_max * (r/cs) * (2 BSR_max - BSR) / BSR_max^2 is finite at w = 0.
        tau_t = max(m_t * dhs * s.etat_max * (s.rt / cs) * (2 * s.bsr_max - bsr) / s.bsr_max ** 2, 0.0)
        p_tur = tau_t * w
        etat = p_tur / max(m_t * dhs, 1e-12)
        d = [R * TA / s.v_af * (m_af - m_c),
             R * t_c / s.v_c * (m_c - m_icf),
             R * t_ic / s.v_ic * (m_icf - m_thr),
             R * t_im / s.v_im * (m_thr - m_cyl),
             RE * t_em / s.v_em * (m_ex - m_t - m_w),
             RE * t_t / s.v_t * (m_t + m_w - m_es)]
        return d, dict(w=w, m_af=m_af, m_c=m_c, m_thr=m_thr, m_cyl=m_cyl, m_t=m_t, m_w=m_w, p_t=p_t, t_c=t_c,
                       t_ic=t_ic, t_em=t_em, p_cmp=p_cmp, p_tur=p_tur, eta=eta, phi=phi, pr=pr, tau_t=tau_t,
                       tau_c=tau_c, etat=etat)

    def step(s, x, inp, dt, scheme):
        keys = ('p_af', 'p_c', 'p_ic', 'p_im', 'p_em', 'p_t')
        P = [x[k] for k in keys]
        n = len(P)
        d, a = s.flows(x, inp, P)
        if scheme == 'explicit':
            Pn = [P[i] + dt * d[i] for i in range(n)]
        else:  # linearised-implicit: (I - dt J) dP = dt f, J by one forward difference per state
            Jm = [[0.0] * n for _ in range(n)]
            for j in range(n):
                h = max(abs(P[j]) * 1e-6, 1.0)
                Q = list(P); Q[j] += h
                dj, _ = s.flows(x, inp, Q)
                for i in range(n):
                    Jm[i][j] = (dj[i] - d[i]) / h
            A = [[(1.0 if i == j else 0.0) - dt * Jm[i][j] for j in range(n)] for i in range(n)]
            dP = solve3(A, [dt * v for v in d])
            Pn = [P[i] + dP[i] for i in range(n)]
        for k, v in zip(keys, Pn):
            x[k] = max(v, 5e3)
        # shaft: torque form, explicit (finite torques at w = 0); actuator: exact exponential
        x['w'] = max(x['w'] + dt * (a['tau_t'] - a['tau_c'] - s.cf * a['w']) / s.J, 0.0)
        duty = inp['duty']
        if inp.get('act') == 'flow':
            # chamber fed from p_c through A_in, bled to ambient through A_out while the pin is high:
            # dp/dt = R T / V (rho-flow in - pin * flow out); averaged over a PWM period the bleed is
            # duty * A_out, so the steady curve is 1 / (1 + (duty A_out/A_in)^2)
            rho = x['p_act'] / (R * 300.0)
            def qf(area, dp):
                dl = 500.0
                return area * (math.sqrt(2 * rho * dp) if dp >= dl else math.sqrt(2 * rho / dl) * dp) if dp > 0 else -area * math.sqrt(2 * rho / dl) * min(-dp, dl) if dp < 0 else 0.0
            a_in, a_out, v_act = 1.0e-6, 1.0e-6 * s.k_b, 5.0e-5
            mdot = qf(a_in, x['p_c'] - x['p_act']) - duty * qf(a_out, x['p_act'] - PA)
            x['p_act'] += R * 300.0 / v_act * mdot * dt
        else:
            g = 1.0 / (1 + (s.k_b * duty) ** 2) if inp.get('act') == 'static0' else (
                1.0 if duty <= s.u_min else 1.0 / (1 + (s.k_b * (duty - s.u_min)) ** 2))
            p_act_ss = PA + max(x['p_c'] - PA, 0.0) * g
            x['p_act'] += (p_act_ss - x['p_act']) * (1 - math.exp(-dt / s.tau_act))
        x_ss = min(max((x['p_act'] - PA - s.p_crack) / (s.p_full - s.p_crack), 0.0), 1.0)
        x['x_wg'] += (x_ss - x['x_wg']) * (1 - math.exp(-dt / s.tau_x))
        return a


def inc_flow(c, pu, tu, pd, dl=1000.0):
    """Incompressible restriction (E07 eq. 2), linear below dl, reverse by symmetry."""
    sgn = 1.0
    if pd > pu:
        pu, pd, sgn = pd, pu, -1.0
    dp = pu - pd
    k = math.sqrt(pu / (c * tu))
    return sgn * (k * math.sqrt(dp) if dp >= dl else k * dp / math.sqrt(dl))


def solve3(A, b):
    A = [row[:] + [b[i]] for i, row in enumerate(A)]
    n = len(A)
    for c in range(n):
        piv = max(range(c, n), key=lambda r: abs(A[r][c]))
        A[c], A[piv] = A[piv], A[c]
        for r in range(c + 1, n):
            f = A[r][c] / A[c][c]
            for k in range(c, n + 1):
                A[r][k] -= f * A[c][k]
    xs = [0.0] * n
    for r in range(n - 1, -1, -1):
        xs[r] = (A[r][n] - sum(A[r][k] * xs[k] for k in range(r + 1, n))) / A[r][r]
    return xs


class RomPI:
    """ANTI-like loop (INFERENCE gains from the ROM bytes and one run): fixed 51 % while MAP is more
    than 43.3 kPa under target; else base + P + I, I clamped +30/-20 % at WOT, 0 at part throttle."""
    def __init__(s, base=0.45, target=201.5e3):
        s.base, s.target, s.i = base, target, 0.0

    def duty(s, p_im, wot, dt):
        e = (s.target - p_im) / 1000.0
        if e > 43.3:
            s.i = 0.0
            return 16712 / 32768
        p = 0.00040 * e
        if wot:
            s.i = min(max(s.i + 0.0048 * e * dt, -0.20), 0.30)
        else:
            s.i = 0.0
        return min(max(s.base + p + s.i, 0.0), 1.0)


def run_turbo(scheme, dt, pli, T=12.0, tip_in=1.0, tip_out=8.0, rpm=4000.0, thr_lo=0.10, pi=True,
              fixed_duty=None, log_every=0.5, w0=0.0, quiet=False, pwm=False, act=None):
    m = Turbo(pli)
    x = m.init()
    x['w'] = w0
    inp = dict(rpm=rpm, thr=thr_lo, duty=0.0, act=act)
    ctl = RomPI()
    t, out, k_log = 0.0, [], 0
    nsteps = int(round(T / dt))
    pwm_t = 0.0
    for k in range(nsteps):
        thr = 1.0 if tip_in <= t < tip_out else thr_lo
        inp['thr'] = thr
        if fixed_duty is not None:
            d = fixed_duty
        elif pi:
            d = ctl.duty(x['p_im'], thr > 0.6, dt)
        else:
            d = 0.0
        # 40 Hz PWM: with pwm=True the plant sees the pin's high share over each step (0..1)
        if pwm:
            t0 = pwm_t
            t1 = t0 + dt
            on = max(0.0, min(t1, d * 0.025) - t0) + max(0.0, t1 - 0.025 - 0.0) * 0
            inp['duty'] = on / dt
            pwm_t = t1 % 0.025
        else:
            inp['duty'] = d
        a = m.step(x, inp, dt, scheme)
        t += dt
        out.append((t, x['p_c'], x['p_im'], x['p_em'], a['w'], x['x_wg'], d, a['m_c'], a['m_cyl'], a['t_c'], a['t_ic'], a['m_thr']))
        if not all(math.isfinite(v) for v in (x['p_c'], x['p_im'], x['p_em'], x['w'])):
            return out, 'nan'
    return out, 'ok'


def at(out, t):
    best = min(out, key=lambda r: abs(r[0] - t))
    return best


def summarise(name, out):
    print('--', name)
    print('   t     p_c   p_im   p_em  krpm  x_wg  duty  m_c g/s  m_cyl  T_c  T_ic')
    for tt in (0.5, 1.2, 1.5, 2.0, 3.0, 5.0, 7.9, 8.1, 8.5, 9.5, 11.9):
        r = at(out, tt)
        print('%5.1f %6.1f %6.1f %6.1f %5.0f %5.2f %5.2f %6.1f %6.1f %5.0f %5.0f' % (
            r[0], r[1] / 1e3, r[2] / 1e3, r[3] / 1e3, r[4] * 60 / (2 * math.pi) / 1e3, r[5], r[6],
            r[7] * 1e3, r[8] * 1e3, r[9] - 273, r[10] - 273))


def compare(ref, out, idx=2, t0=0.0, t1=99.0):
    rmap = {round(r[0], 6): r for r in ref}
    err = 0.0
    for r in out:
        if t0 <= r[0] <= t1:
            q = rmap.get(round(r[0], 6))
            if q:
                err = max(err, abs(q[idx] - r[idx]))
    return err


def turbo_cases():
    print('=== TURBO (generic 2.0, T25-class guesses) ===')
    dt_ref = 2e-5
    ref, st = run_turbo('explicit', dt_ref, 0.99, T=12.0)
    print('reference explicit 20 us, pli 0.99:', st)
    ref_ms = [r for r in ref if abs(r[0] * 1000 - round(r[0] * 1000)) < 1e-6]
    summarise('reference', ref_ms)
    for scheme, pli in (('explicit', 0.99), ('explicit', 0.95), ('explicit', 0.90), ('implicit', 0.99)):
        out, st = run_turbo(scheme, 1e-3, pli)
        if st != 'ok':
            print('%s 1 ms pli %.2f: %s at t=%.3f s' % (scheme, pli, st, out[-1][0]))
            continue
        e_wot = compare(ref_ms, out, 2, 3.0, 7.9)
        e_all = compare(ref_ms, out, 2)
        e_pc = compare(ref_ms, out, 1)
        e_pem = compare(ref_ms, out, 3)
        r = at(out, 7.9)
        osc = max(o[2] for o in out if 6.0 <= o[0] <= 7.9) - min(o[2] for o in out if 6.0 <= o[0] <= 7.9)
        print('%s 1 ms pli %.2f: max |p_im err| all %.2f kPa, steady WOT %.2f kPa; p_c %.2f; p_em %.2f; '
              'WOT p_im %.1f, p-p ripple 6-7.9 s %.2f kPa' % (scheme, pli, e_all / 1e3, e_wot / 1e3, e_pc / 1e3,
                                                             e_pem / 1e3, r[2] / 1e3, osc / 1e3))
    # throttle drop at steady WOT in the reference
    r = at(ref_ms, 7.9)
    print('reference steady WOT: throttle drop p_c - p_im = %.2f kPa (includes intercooler drop)' % ((r[1] - r[2]) / 1e3))
    # spool and fixed duty checks
    out, _ = run_turbo('implicit', 1e-3, 0.99, fixed_duty=16712 / 32768, T=8.0)
    print('fixed 51 %% duty, WOT 4000: p_im at 2/4/7.9 s = %.1f / %.1f / %.1f kPa; x_wg %.2f' % (
        at(out, 2)[2] / 1e3, at(out, 4)[2] / 1e3, at(out, 7.9)[2] / 1e3, at(out, 7.9)[5]))
    for d in (0.0, 0.3, 0.45, 0.55, 0.7, 1.0):
        out, _ = run_turbo('implicit', 1e-3, 0.99, fixed_duty=d, T=8.0)
        r = at(out, 7.9)
        print('  duty %.2f: steady WOT p_im %.1f kPa, x_wg %.2f, %.0f krpm' % (d, r[2] / 1e3, r[5], r[4] * 60 / (2 * math.pi) / 1e3))
    # 40 Hz PWM fed as the per-step pin share into the actuator ODE, against the averaged duty
    for d in (0.45, 0.51):
        o1, _ = run_turbo('implicit', 1e-3, 0.99, fixed_duty=d, T=8.0)
        o2, _ = run_turbo('implicit', 1e-3, 0.99, fixed_duty=d, T=8.0, pwm=True)
        rip = max(o[2] for o in o2 if 7.0 <= o[0] <= 7.9) - min(o[2] for o in o2 if 7.0 <= o[0] <= 7.9)
        print('  duty %.2f averaged vs 40 Hz pin share (static curve): steady p_im %.2f vs %.2f kPa, ripple %.2f kPa p-p' % (
            d, at(o1, 7.9)[2] / 1e3, at(o2, 7.9)[2] / 1e3, rip / 1e3))
        o3, _ = run_turbo('implicit', 1e-3, 0.99, fixed_duty=d, T=8.0, act='static0')
        o4, _ = run_turbo('implicit', 1e-3, 0.99, fixed_duty=d, T=8.0, pwm=True, act='flow')
        rip4 = max(o[2] for o in o4 if 7.0 <= o[0] <= 7.9) - min(o[2] for o in o4 if 7.0 <= o[0] <= 7.9)
        print('  duty %.2f static 1/(1+(k d)^2) on the averaged duty vs flow-based chamber on the pin share: %.2f vs %.2f kPa, ripple %.2f kPa p-p' % (
            d, at(o3, 7.9)[2] / 1e3, at(o4, 7.9)[2] / 1e3, rip4 / 1e3))
    # crank / idle from a stopped shaft
    for scheme in ('explicit', 'implicit'):
        out, st = run_turbo(scheme, 1e-3, 0.99, T=4.0, tip_in=99, tip_out=99, rpm=800.0, thr_lo=0.0, pi=False)
        r = at(out, 3.9)
        print('idle 800 rpm from w=0 (%s): %s p_c %.1f p_im %.1f p_em %.1f kPa, %.1f krpm, m_cyl %.2f g/s' % (
            scheme, st, r[1] / 1e3, r[2] / 1e3, r[3] / 1e3, r[4] * 60 / (2 * math.pi) / 1e3, r[8] * 1e3))
    # Jacobian time constants at idle and steady WOT (states settled with the implicit scheme)
    keys = ('p_af', 'p_c', 'p_ic', 'p_im', 'p_em', 'p_t')
    for label, rpm, thr, duty in (('idle 800', 800.0, 0.0, 0.0), ('WOT 4000', 4000.0, 1.0, 0.53)):
        m = Turbo(0.99)
        x = m.init()
        inp = dict(rpm=rpm, thr=thr, duty=duty)
        for _ in range(8000):
            m.step(x, inp, 1e-3, 'implicit')
        P = [x[k] for k in keys]
        d, a = m.flows(x, inp, P)
        Jm = [[0.0] * 6 for _ in range(6)]
        for j in range(6):
            h = max(abs(P[j]) * 1e-6, 1.0)
            Q = list(P); Q[j] += h
            dj, _ = m.flows(x, inp, Q)
            for i in range(6):
                Jm[i][j] = (dj[i] - d[i]) / h
        ev = qr_eig(Jm)
        print('%s: p_af,p_c,p_ic,p_im,p_em,p_t = %s kPa, %.0f krpm; eigenvalues (real parts) %s 1/s; '
              'explicit Euler needs dt < %.2f ms' % (
            label, ', '.join('%.1f' % (v / 1e3) for v in P), x['w'] * 60 / (2 * math.pi) / 1e3,
            ', '.join('%.0f' % e for e in ev), 2000.0 / max(-e for e in ev)))


def qr_eig(A, it=400):
    """Real parts of the eigenvalues by unshifted QR (modified Gram-Schmidt); fine for a check."""
    n = len(A)
    A = [r[:] for r in A]
    for _ in range(it):
        Q = [[0.0] * n for _ in range(n)]
        Rm = [[0.0] * n for _ in range(n)]
        V = [[A[i][j] for i in range(n)] for j in range(n)]  # columns
        for j in range(n):
            v = V[j][:]
            for k in range(j):
                q = [Q[i][k] for i in range(n)]
                Rm[k][j] = sum(q[i] * V[j][i] for i in range(n))
                v = [v[i] - Rm[k][j] * q[i] for i in range(n)]
            Rm[j][j] = math.sqrt(sum(c * c for c in v)) or 1e-300
            for i in range(n):
                Q[i][j] = v[i] / Rm[j][j]
        A = [[sum(Rm[i][k] * Q[k][j] for k in range(n)) for j in range(n)] for i in range(n)]
    return sorted(A[i][i] for i in range(n))


def eig3(J):
    """Real eigenvalues of a 3x3 by the characteristic cubic (enough for these near-triangular J)."""
    a = -(J[0][0] + J[1][1] + J[2][2])
    b = (J[0][0] * J[1][1] - J[0][1] * J[1][0] + J[0][0] * J[2][2] - J[0][2] * J[2][0] + J[1][1] * J[2][2] - J[1][2] * J[2][1])
    det = (J[0][0] * (J[1][1] * J[2][2] - J[1][2] * J[2][1]) - J[0][1] * (J[1][0] * J[2][2] - J[1][2] * J[2][0])
           + J[0][2] * (J[1][0] * J[2][1] - J[1][1] * J[2][0]))
    c = -det
    roots = []
    f = lambda z: z ** 3 + a * z ** 2 + b * z + c
    xs = [-1e6 * 1.2 ** i for i in range(0, 0)]
    grid = sorted([-(10 ** (k / 20.0)) for k in range(0, 141)])  # -1 .. -1e7
    for lo, hi in zip(grid[:-1], grid[1:]):
        if f(lo) * f(hi) <= 0:
            for _ in range(80):
                mid = (lo + hi) / 2
                if f(lo) * f(mid) <= 0:
                    hi = mid
                else:
                    lo = mid
            roots.append((lo + hi) / 2)
    return roots


# ---------------------------------------------------------------- Roots
class Roots:
    def __init__(s, pli=0.99):
        s.pli = pli
        s.vd, s.ve0, s.rc = 3.797e-3, 0.85, 8.5
        s.v_bi, s.v_im, s.v_af = 1.5e-3, 4.0e-3, 3.0e-3
        s.vdisp, s.ratio = 1.475e-3, 2.6
        s.cl = 1.2e-4  # leakage equivalent area x Cd, m^2
        s.eta_x = 0.72
        s.a_thr, s.a_leak = 0.8 * 3.3e-3, 2.0e-5
        s.a_bp = 0.8 * 7.0e-4
        s.p_open, s.p_close = 50e3, 95e3
        s.tau_bp = 0.05
        s.c_af, s.c_ic = 3.0e7, 1.2e8

    def init(s):
        return dict(p_af=PA, p_bi=PA, p_im=PA, x_bp=1.0)

    def flows(s, x, inp, P):
        p_af, p_bi, p_im = P
        rpm, thr = inp['rpm'], inp['thr']
        m_af = inc_flow(s.c_af, PA, TA, p_af)
        a = s.a_leak + s.a_thr * thr ** 1.5
        t_bi = TA
        m_thr = orifice(a, p_af, TA, p_bi, s.pli)
        nb = s.ratio * rpm / 60.0
        rho_bi = p_bi / (R * t_bi)
        m_geo = rho_bi * s.vdisp * nb
        pr = p_im / p_bi
        rho_im = p_im / (R * 330.0)
        m_leak = s.cl * math.sqrt(2 * rho_im * (p_im - p_bi)) if p_im > p_bi else -s.cl * math.sqrt(2 * rho_bi * (p_bi - p_im))
        m_b = m_geo - m_leak
        if pr > 1:
            eta_iso = (pr ** XG - 1) / (XG * (pr - 1))
            eta = eta_iso * s.eta_x
            t_b = t_bi * (1 + (pr ** XG - 1) / eta)
        else:
            eta, t_b = 1.0, t_bi
        p_bl = (max(m_b, 0.0) + max(m_leak, 0.0)) * CP * (t_b - t_bi)
        m_bp = orifice(s.a_bp * x['x_bp'], p_im, t_b, p_bi, s.pli)
        eps = max(0.75 - 0.2 * max(m_b, 0) / 0.25, 0.4)
        t_im = t_b - eps * (t_b - TA) + 5.0
        n = rpm / 60.0
        m_est = s.ve0 * s.vd * n / 2 * p_im / (R * t_im)
        p_em = PA + 15e3 * (m_est / 0.25) ** 2
        ve = s.ve0 * (s.rc - max(p_em / p_im, 0.2) ** (1 / G)) / (s.rc - 1)
        m_cyl = ve * s.vd * n / 2 * p_im / (R * t_im)
        d = [R * TA / s.v_af * (m_af - m_thr),
             R * t_bi / s.v_bi * (m_thr + m_bp - m_b),
             R * t_im / s.v_im * (m_b - m_bp - m_cyl)]
        return d, dict(m_af=m_af, m_thr=m_thr, m_b=m_b, m_bp=m_bp, m_cyl=m_cyl, t_b=t_b, t_im=t_im, p_bl=p_bl, pr=pr,
                       eta=eta, ve_b=m_b / max(m_geo, 1e-9), m_leak=m_leak)

    def step(s, x, inp, dt, scheme):
        keys = ('p_af', 'p_bi', 'p_im')
        P = [x[k] for k in keys]
        n = len(P)
        d, a = s.flows(x, inp, P)
        if scheme == 'explicit':
            Pn = [P[i] + dt * d[i] for i in range(n)]
        else:
            Jm = [[0.0] * n for _ in range(n)]
            for j in range(n):
                h = max(abs(P[j]) * 1e-6, 1.0)
                Q = list(P); Q[j] += h
                dj, _ = s.flows(x, inp, Q)
                for i in range(n):
                    Jm[i][j] = (dj[i] - d[i]) / h
            A = [[(1.0 if i == j else 0.0) - dt * Jm[i][j] for j in range(n)] for i in range(n)]
            dP = solve3(A, [dt * v for v in d])
            Pn = [P[i] + dP[i] for i in range(n)]
        for k, v in zip(keys, Pn):
            x[k] = max(v, 5e3)
        xs = min(max((s.p_close - x['p_im']) / (s.p_close - s.p_open), 0.0), 1.0)
        x['x_bp'] += (xs - x['x_bp']) * (1 - math.exp(-dt / s.tau_bp))
        return a


def run_roots(scheme, dt, pli, rpm=3000.0, T=6.0, tip_in=1.0, tip_out=4.0, thr_lo=0.03):
    m = Roots(pli)
    x = m.init()
    inp = dict(rpm=rpm, thr=thr_lo)
    out = []
    t = 0.0
    for k in range(int(round(T / dt))):
        inp['thr'] = 1.0 if tip_in <= t < tip_out else thr_lo
        a = m.step(x, inp, dt, scheme)
        t += dt
        out.append((t, x['p_bi'], x['p_im'], x['x_bp'], a['m_af'], a['m_b'], a['m_cyl'], a['t_b'], a['t_im'], a['p_bl'], a['eta'], a['ve_b']))
        if not all(math.isfinite(v) for v in (x['p_bi'], x['p_im'])):
            return out, 'nan'
    return out, 'ok'


def roots_cases():
    print('=== ROOTS (generic 3.8 + 1.475 L/rev blower, ratio 2.6 guessed) ===')
    ref, st = run_roots('explicit', 2e-5, 0.99)
    ref_ms = [r for r in ref if abs(r[0] * 1000 - round(r[0] * 1000)) < 1e-6]
    print('reference 20 us:', st)
    print('   t   p_bi   p_im  x_bp  MAF g/s  blower g/s  cyl g/s  T_b  T_im  P_bl kW  M_bl Nm  eta_ad  vol_eff')
    for tt in (0.9, 1.1, 1.5, 2.0, 3.9, 4.1, 4.5, 5.9):
        r = at(ref_ms, tt)
        M = r[9] / (0.95 * 3000 * math.pi / 30)
        print('%5.1f %6.1f %6.1f %5.2f %7.1f %9.1f %8.1f %5.0f %5.0f %7.1f %7.1f %6.2f %6.2f' % (
            r[0], r[1] / 1e3, r[2] / 1e3, r[3], r[4] * 1e3, r[5] * 1e3, r[6] * 1e3, r[7] - 273, r[8] - 273,
            r[9] / 1e3, M, r[10], r[11]))
    for scheme, pli in (('explicit', 0.99), ('explicit', 0.95), ('implicit', 0.99)):
        out, st = run_roots(scheme, 1e-3, pli)
        if st != 'ok':
            print('%s 1 ms pli %.2f: %s at t=%.3f' % (scheme, pli, st, out[-1][0]))
            continue
        print('%s 1 ms pli %.2f: max |p_im err| %.2f kPa, |p_bi err| %.2f kPa' % (
            scheme, pli, compare(ref_ms, out, 2) / 1e3, compare(ref_ms, out, 1) / 1e3))
    for rpm in (1500.0, 3000.0, 4400.0):
        out, _ = run_roots('implicit', 1e-3, 0.99, rpm=rpm, T=3.0, tip_in=0.5, tip_out=99)
        r = at(out, 2.9)
        M = r[9] / (0.95 * rpm * math.pi / 30)
        print('  WOT %4.0f rpm: p_im %.1f kPa (PR %.2f), T_b %.0f C, blower %.1f kW = %.1f Nm at the crank, vol eff %.2f, cyl %.1f g/s' % (
            rpm, r[2] / 1e3, r[2] / r[1], r[7] - 273, r[9] / 1e3, M, r[11], r[6] * 1e3))


if __name__ == '__main__':
    turbo_cases()
    roots_cases()
