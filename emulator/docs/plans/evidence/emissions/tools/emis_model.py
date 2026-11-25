"""Reference emissions model for the EEC-IV plant (python3 -I only; no third-party imports).

Every coefficient below is INFERENCE unless the comment names a source. This file is the
executable form of model/notes.md: run it to reproduce the magnitude checks quoted there.
"""
import math

# ---------------------------------------------------------------- fuel (one fuel throughout)
MW_C, MW_H, MW_O2, MW_N2 = 12.011, 1.008, 31.998, 28.014
MW_CO, MW_CO2, MW_NO2 = 28.010, 44.009, 46.006
N2_PER_O2 = 3.773           # molar, dry air
STOICH = 14.64              # engine.rs EngineConfig::stoich
DENSITY_KG_L = 0.745        # INFERENCE: typical gasoline 0.72-0.775 kg/L at 15 C

def afr_for_y(y):
    air = (1 + y / 4) * (MW_O2 + N2_PER_O2 * MW_N2)
    return air / (MW_C + MW_H * y)

def solve_y(stoich):
    lo, hi = 1.0, 3.0
    for _ in range(80):
        mid = (lo + hi) / 2
        if afr_for_y(mid) < stoich: lo = mid
        else: hi = mid
    return (lo + hi) / 2

Y = solve_y(STOICH)                         # H/C of a CH_y fuel with the plant's stoich
CWF = MW_C / (MW_C + MW_H * Y)              # carbon weight fraction
MW_FUEL_C1 = MW_C + MW_H * Y                # g per mole of carbon

# ---------------------------------------------------------------- CO by water-gas equilibrium
K_WGS = 3.5   # 40 CFR 1065.655 Table 1: "you may use 3.5" (x_CO x_H2O / (x_CO2 x_H2))

def co_mol_per_molC(lam, y=Y):
    """Rich: C-H-O balance plus water-gas shift equilibrium (Heywood ch.4 method). Lean: 0."""
    if lam >= 1.0:
        return 0.0
    o = 2 * lam * (1 + y / 4)             # O atoms per C supplied
    # unknowns a=CO2, b=CO, c=H2O, d=H2 ; a+b=1, c+d=y/2, 2a+b+c=o, K = b c / (a d)
    # a = 1-b ; c = o - 2 + b ; d = y/2 - c
    # K (1-b)(y/2 - o + 2 - b) = b (o - 2 + b)
    A = K_WGS - 1.0
    B = -K_WGS * (1 + (y / 2 - o + 2)) - (o - 2)
    C = K_WGS * (y / 2 - o + 2)
    disc = B * B - 4 * A * C
    for b in ((-B - math.sqrt(disc)) / (2 * A), (-B + math.sqrt(disc)) / (2 * A)):
        if 0 <= b <= 1 and (o - 2 + b) >= 0 and (y / 2 - (o - 2 + b)) >= 0:
            return b
    raise ValueError(lam)

SIGMA_LAM = 0.03   # INFERENCE: cycle-to-cycle and cylinder-to-cylinder mixture spread (0.02-0.05)
CO_LEAN_FLOOR = 0.003  # INFERENCE: mol CO per mol C left by kinetics when lean (0.1-0.5 % CO)

def co_g_per_g_fuel(lam):
    # average the equilibrium CO over a Gaussian spread of lambda (7-point quadrature)
    pts = [(-3, 0.006), (-2, 0.061), (-1, 0.242), (0, 0.382), (1, 0.242), (2, 0.061), (3, 0.006)]
    b = sum(w * co_mol_per_molC(max(0.5, lam + k * SIGMA_LAM)) for k, w in pts) / sum(w for _, w in pts)
    b = max(b, CO_LEAN_FLOOR * math.exp(-max(0.0, lam - 1.0) / 0.1))
    return b * MW_CO / MW_FUEL_C1

# ---------------------------------------------------------------- HC and NOx emission indices
HC_EI_BASE = 0.015   # INFERENCE: g HC per g fuel, warm, lambda 1.1, MBT, mid load (0.010-0.025)
NOX_EI_BASE = 0.045  # INFERENCE: g NOx (as NO2) per g fuel at the NOx peak, MBT, full load, no EGR (0.015-0.045)
NOX_PEAK_LAM = 1.075 # Heywood-Keck 1973 Fig. 6 (viewed): predicted peak near equivalence ratio 0.93

def hc_factor_lambda(lam):
    # minimum slightly lean (Heywood-Keck 1973: minimum near A/F 18 in their engine), rising rich,
    # rising steeply toward the lean misfire limit
    f = 1.0 + 30.0 * max(0.0, 1.1 - lam) ** 2
    if lam > 1.3:
        f += 80.0 * (lam - 1.3) ** 2
    return f

def hc_ei(lam, adv, mbt, map_ratio, cold):
    f_spark = max(0.6, 1.0 - 0.012 * max(0.0, mbt - adv))   # retard: more post-flame oxidation
    f_load = 1.0 + 0.6 * (1.0 - map_ratio)                    # low load: residual, slow burn
    f_cold = 1.0 + 0.8 * cold                                 # cold walls: thicker quench layers
    return HC_EI_BASE * hc_factor_lambda(lam) * f_spark * f_load * f_cold

def nox_ei(lam, adv, mbt, map_ratio, egr, cold):
    # read off Heywood-Keck Fig. 6 (WOT, CR 7, 1200 rpm, 30 BTC), as a fraction of the peak:
    # rich: ~0.7 at lam 1.0, ~0.35-0.4 at 0.91, ~0.18 at 0.83 -> exponential, scale 0.16
    # lean: ~0.55 at lam 1.25, ~0.2 at 1.33 -> Gaussian, width 0.22
    d = lam - NOX_PEAK_LAM
    f_lam = math.exp(d / 0.16) if d < 0 else math.exp(-(d / 0.22) ** 2)
    f_spark = math.exp(0.035 * max(-25.0, min(10.0, adv - mbt)))  # advance raises peak temperature
    f_load = 0.5 + 0.5 * map_ratio
    f_egr = math.exp(-egr / 0.08)            # ~15 % EGR cuts NOx by ~85 % here
    f_cold = 1.0 - 0.3 * cold
    return NOX_EI_BASE * f_lam * f_spark * f_load * f_egr * f_cold

def egr_fraction(evr_duty):
    return 0.15 * min(1.0, max(0.0, (evr_duty - 0.12) / 0.6))  # INFERENCE: EVP cracks at 12 % duty

# ---------------------------------------------------------------- exhaust and catalyst
CP_GAS = 1100.0          # J/kg/K exhaust gas
LHV_HC = 43_000.0        # J/g (fuel lower heating value ~43 MJ/kg)
DH_CO = 10_100.0         # J/g CO -> CO2

def air_max_kgh(displacement_l=5.0, ve=0.8, max_rpm=6400.0, rho=1.2):
    # the profile engine's own full-load airflow (EngineConfig geometry, ve, max_rpm)
    return rho * displacement_l * 1e-3 * ve * max_rpm / 120.0 * 3600.0

def t_port(air_kgh, rpm, lam, adv, mbt, ect_c, air_max=None):
    load = min(1.0, air_kgh / (air_max or air_max_kgh()))
    t = 280.0 + 0.06 * rpm + 400.0 * math.sqrt(load) + 4.0 * max(0.0, mbt - adv)
    if lam < 1.0:
        t -= 500.0 * (1.0 - lam)      # rich: unburned fuel and CO carry energy away
    if lam > 1.0:
        t -= 300.0 * (lam - 1.0)
    return t - 0.6 * max(0.0, 80.0 - ect_c)

class Catalyst:
    """Pipe and front-brick lumped thermal masses, one oxygen-storage state (Brandt et al. 1999
    structure: a limited integrator on the excess-oxygen flow), static windows vs lambda."""
    # per converter (one per bank by default). INFERENCE: pipe 1.5 kg steel, hA 4 W/K gas-side;
    # m_brick is the front zone that lights first (a lumped whole brick lights far too late)
    def __init__(self, amb, m_pipe=1.5, ha_pipe=4.0, ua_pipe_amb=1.5, m_brick=0.25, osc_g=0.6):
        self.t_pipe = amb; self.t_cat = amb; self.theta = 0.5
        self.m_pipe, self.ha_pipe, self.ua_amb, self.m_brick, self.osc_g = m_pipe, ha_pipe, ua_pipe_amb, m_brick, osc_g

    @staticmethod
    def light(t, t50, w=18.0):
        return 1.0 / (1.0 + math.exp(-(t - t50) / w))

    @staticmethod
    def win(lam):
        lam = min(1.2, max(0.8, lam))
        n = 0.98 / (1.0 + math.exp((lam - 1.012) / 0.003))
        c = 0.98 / (1.0 + math.exp(-(lam - 0.988) / 0.003))
        h = 0.30 + 0.66 / (1.0 + math.exp(-(lam - 0.985) / 0.004))
        return h, c, n

    def step(self, dt, amb, air_gps, fuel_gps, lam_fg, t_port_c, hc_gps, co_gps, nox_gps):
        m_exh = (air_gps + fuel_gps) / 1000.0              # kg/s
        # pipe: gas gives heat to the pipe, pipe loses to ambient
        eff_pipe = 1.0 - math.exp(-self.ha_pipe / max(m_exh * CP_GAS, 1e-3))
        q_pipe = m_exh * CP_GAS * (t_port_c - self.t_pipe) * eff_pipe
        self.t_pipe += (q_pipe - self.ua_amb * (self.t_pipe - amb)) / (self.m_pipe * 500.0) * dt
        t_fg = t_port_c - (t_port_c - self.t_pipe) * eff_pipe
        # oxygen storage (active only once lit)
        lit_o = self.light(self.t_cat, 300.0)
        # lam_fg = math.inf: running with no fuel (overrun cut), pure air fills the store
        excess_o2 = 0.232 * air_gps * (1.0 - 1.0 / lam_fg) if lam_fg > 0 else 0.0   # g/s O2
        if excess_o2 > 0:
            r = lit_o * min(1.0, 4.0 * (1.0 - self.theta))      # f_L: falls to 0 when full
        else:
            r = lit_o * min(1.0, 4.0 * self.theta)              # f_R: falls to 0 when empty
        stored = r * excess_o2
        self.theta = min(1.0, max(0.0, self.theta + stored * dt / self.osc_g))
        left = excess_o2 - stored
        frac = left / (0.232 * air_gps) if air_gps > 0 else 0.0
        lam_tp = min(4.0, 1.0 / (1.0 - frac)) if frac < 0.75 else 4.0
        # conversion
        wh, wc, wn = self.win(lam_tp)
        eh = wh * self.light(self.t_cat, 340.0)   # Brandt: light-off (50 % HC) ~ 650 F = 343 C
        ec = wc * self.light(self.t_cat, 320.0)
        en = wn * self.light(self.t_cat, 330.0)
        q_exo = eh * hc_gps * LHV_HC + ec * co_gps * DH_CO
        q_gas = m_exh * CP_GAS * (t_fg - self.t_cat) * 0.9
        self.t_cat += (q_gas + q_exo - 0.6 * (self.t_cat - amb)) / (self.m_brick * 1000.0) * dt
        return dict(hc=hc_gps * (1 - eh), co=co_gps * (1 - ec), nox=nox_gps * (1 - en),
                    eta=(eh, ec, en), t_fg=t_fg, t_cat=self.t_cat, lam_tp=lam_tp)

# ---------------------------------------------------------------- engine-out at a point
def engine_out(air_kgh, lam, adv, mbt, map_ratio, ect_c, evr=0.0, cold_loss=0.3, cold_ref=-7.0, warm=80.0):
    air_gps = air_kgh / 3.6
    cold = min(1.0, max(0.0, (warm - ect_c) / (warm - cold_ref)))
    burned_frac = 1.0 - cold_loss * cold
    fuel_burn = air_gps / (STOICH * lam)              # plant: lambda is of the burned fuel
    fuel_del = fuel_burn / burned_frac
    lost = fuel_del - fuel_burn
    K_WALL_HC = 0.2   # INFERENCE: share of the plant's cold-lost fuel that leaves as HC (0.1-0.3)
    hc = hc_ei(lam, adv, mbt, map_ratio, cold) * fuel_burn + K_WALL_HC * lost
    co = co_g_per_g_fuel(lam) * fuel_burn
    nox = nox_ei(lam, adv, mbt, map_ratio, egr_fraction(evr), cold) * fuel_burn
    return dict(air=air_gps, fuel_del=fuel_del, fuel_burn=fuel_burn, lost=lost, hc=hc, co=co, nox=nox)

def co2_carbon_balance(fuel_carbon_out_g, hc_g, co_g):
    c_co2 = fuel_carbon_out_g - CWF * hc_g - co_g * MW_C / MW_CO
    return c_co2 * MW_CO2 / MW_C

# ---------------------------------------------------------------- checks
def run_converter(cat, seconds, dt, banks, amb, sched):
    """sched(t) -> (air_kgh_total, rpm, lam, adv, mbt, map_ratio, ect_c). One converter per bank;
    the check runs bank 1's converter on its share of the flow (banks are symmetric here)."""
    t = 0.0; out = None; lit_at = None; ect_trace = None
    while t < seconds:
        air, rpm, lam, adv, mbt, mr, ect = sched(t)
        a_b = air / banks
        if lam is None:     # fuel cut: air only
            o = cat.step(dt, amb, a_b / 3.6, 0.0, math.inf, t_port(air, rpm, 1.5, adv, mbt, ect) - 250, 0, 0, 0)
        else:
            e = engine_out(air_kgh=a_b, lam=lam, adv=adv, mbt=mbt, map_ratio=mr, ect_c=ect)
            o = cat.step(dt, amb, e["air"], e["fuel_burn"], lam, t_port(air, rpm, lam, adv, mbt, ect),
                         e["hc"], e["co"], e["nox"])
        if lit_at is None and o["eta"][0] >= 0.5:
            lit_at = t
        out = o
        t += dt
    return out, lit_at

def main():
    print(f"fuel CH_y with stoich {STOICH}: y = {Y:.3f}, CWF = {CWF:.4f} (CH1.85 gives {MW_C/(MW_C+1.85*MW_H):.4f}, AFR {afr_for_y(1.85):.2f})")
    print(f"R101 Rev.3 petrol(E5) form FC=(0.118/D)[0.848 HC+0.429 CO+0.273 CO2]: 0.1/0.848 = {0.1/0.848:.4f};"
          f" this fuel -> 0.1/CWF = {0.1/CWF:.4f}; 12.011/28.010 = {MW_C/MW_CO:.4f}; 12.011/44.009 = {MW_C/MW_CO2:.4f}")
    gal_us, gal_uk, mile = 3.785411784, 4.54609, 1.609344
    k_us, k_uk = 100 * gal_us / mile, 100 * gal_uk / mile
    print(f"mpg(US) = {k_us:.3f} / (L/100km); mpg(UK) = {k_uk:.3f} / (L/100km)")
    print(f"EPA 8,887 g CO2/gal check: this fuel gives {CWF*DENSITY_KG_L*gal_us*1000*MW_CO2/MW_C:.0f} g CO2 per US gal at {DENSITY_KG_L} kg/L")

    # round trip over one mile: fuel -> tailpipe CO2 -> both regulation forms
    fuel_g = 120.0; hc = 0.3; co = 3.0
    co2 = co2_carbon_balance(CWF * fuel_g, hc, co)
    fc_l100 = (0.1 / CWF) / DENSITY_KG_L * (CWF * hc / mile + MW_C / MW_CO * co / mile + MW_C / MW_CO2 * co2 / mile)
    l100_direct = fuel_g / 1000 / DENSITY_KG_L / mile * 100
    nhv_btu_lb = 43.0e6 / 2326.0          # 43 MJ/kg in BTU/lb (1 BTU/lb = 2326 J/kg)
    sg = DENSITY_KG_L / 0.999
    mpg_600 = (5174e4 * CWF * sg) / ((CWF * hc + 0.429 * co + 0.273 * co2) * (0.6 * sg * nhv_btu_lb + 5471))
    print(f"round trip, 1 mile: {fuel_g} g fuel -> CO2 {co2:.1f} g/mi; R101 form {fc_l100:.3f} L/100km vs direct {l100_direct:.3f};"
          f" 600.113-12(h)(1) with NHV {nhv_btu_lb:.0f} BTU/lb, SG {sg:.3f}: {mpg_600:.2f} mpg vs direct {k_us/l100_direct:.2f} mpg")

    print("\nCO (mol/mol C, g/g fuel) by water-gas equilibrium, then with spread:")
    for lam in (0.75, 0.85, 0.9, 0.95, 0.98, 1.0, 1.02, 1.05, 1.1):
        print(f"  lam {lam:.2f}: eq {co_mol_per_molC(lam):.4f}  g/g {co_g_per_g_fuel(lam):.4f}")
    print("NOx lambda factor:", " ".join(f"{l}:{nox_ei(l, 30, 30, 1.0, 0, 0)/NOX_EI_BASE:.2f}" for l in (0.8, 0.85, 0.9, 0.95, 1.0, 1.075, 1.15, 1.25, 1.35)))

    pts = [
        ("idle warm", 700, dict(air_kgh=25, lam=1.0, adv=15, mbt=25 + 15 * 0.7, map_ratio=0.3, ect_c=90), 0.0),
        ("cruise 60 mph", 1900, dict(air_kgh=71, lam=1.0, adv=36, mbt=25 + 15 * 0.55, map_ratio=0.45, ect_c=90, evr=0.5), 26.8),
        ("cruise no EGR", 1900, dict(air_kgh=71, lam=1.0, adv=36, mbt=25 + 15 * 0.55, map_ratio=0.45, ect_c=90, evr=0.0), 26.8),
        ("WOT 5000 rich", 5000, dict(air_kgh=700, lam=0.85, adv=28, mbt=25, map_ratio=0.97, ect_c=95), None),
        ("cold idle -7C", 1200, dict(air_kgh=30, lam=0.95, adv=10, mbt=25 + 15 * 0.7, map_ratio=0.3, ect_c=-7), 0.0),
    ]
    print(f"\nengine-out (g/s, whole engine) and EI (g/kg fuel burned); air_max {air_max_kgh():.0f} kg/h:")
    for name, rpm, kw, v in pts:
        e = engine_out(**kw)
        tp = t_port(kw["air_kgh"], rpm, kw["lam"], kw["adv"], kw["mbt"], kw["ect_c"])
        s = (f"  {name:15s} fuel {e['fuel_del']:.3f} g/s  HC {e['hc']:.4f}  CO {e['co']:.3f}  NOx {e['nox']:.4f}"
             f"  | EI HC {1000*e['hc']/e['fuel_burn']:.0f} CO {1000*e['co']/e['fuel_burn']:.0f} NOx {1000*e['nox']/e['fuel_burn']:.1f}  Tport {tp:.0f} C")
        if v:
            km_s = v / 1000
            l100 = e["fuel_del"] / 1000 / DENSITY_KG_L / km_s * 100
            s += (f"\n      per mile: HC {e['hc']/km_s*mile:.2f} CO {e['co']/km_s*mile:.2f} NOx {e['nox']/km_s*mile:.2f} g/mi;"
                  f" {l100:.1f} L/100km = {k_us/l100:.1f} mpg US / {k_uk/l100:.1f} mpg UK")
        print(s)

    banks = 2
    print(f"\nconverter per bank ({banks} banks; masses and OSC are per converter)")
    print("warm converter, cruise flow per bank, 1 Hz square wave lambda 0.98/1.02 (assumed limit cycle):")
    a_b = 71 / banks
    e_r = engine_out(air_kgh=a_b, lam=0.98, adv=36, mbt=33, map_ratio=0.45, ect_c=90)
    e_l = engine_out(air_kgh=a_b, lam=1.02, adv=36, mbt=33, map_ratio=0.45, ect_c=90)
    for osc in (1e-6, 0.6):
        for bias in (0.0, 0.005, -0.005):
            cat = Catalyst(amb=20, osc_g=osc); cat.t_cat = cat.t_pipe = 600.0
            tot = dict(hc=0, co=0, nox=0, hc_in=0, co_in=0, nox_in=0)
            dt = 0.01
            for i in range(int(40 / dt)):
                rich = (i * dt) % 1.0 < 0.5
                lam = (0.98 if rich else 1.02) + bias
                e = engine_out(air_kgh=a_b, lam=lam, adv=36, mbt=33, map_ratio=0.45, ect_c=90)
                o = cat.step(dt, 20, e["air"], e["fuel_burn"], lam, 650, e["hc"], e["co"], e["nox"])
                cat.t_cat = 600.0
                if i * dt >= 20:
                    for k in ("hc", "co", "nox"):
                        tot[k] += o[k] * dt; tot[k + "_in"] += e[k] * dt
            eff = {k: 1 - tot[k] / tot[k + "_in"] for k in ("hc", "co", "nox")}
            print(f"  OSC {osc:g} g, mean bias {bias:+.3f}: conversion HC {eff['hc']:.3f} CO {eff['co']:.3f} NOx {eff['nox']:.3f}  theta {cat.theta:.2f}")

    print("\ncold start (20 C): fast idle 1200 rpm with retard for 60 s, then light load 1800 rpm:")
    def sched(t):
        if t < 60:
            return (30, 1200, 0.9 if t < 20 else 1.0, 10, 35, 0.3, 20 + t * 0.1)
        return (60, 1800, 1.0, 30, 33, 0.4, 26 + (t - 60) * 0.15)
    cat = Catalyst(amb=20)
    for stop in (30, 60, 90, 120, 180):
        c2 = Catalyst(amb=20)
        o, lit = run_converter(c2, stop, 0.1, banks, 20, sched)
        print(f"  t {stop:4d} s  Tfg {o['t_fg']:4.0f}  Tcat {o['t_cat']:4.0f}  etaHC {o['eta'][0]:.2f}")
    o, lit = run_converter(cat, 300, 0.1, banks, 20, sched)
    print(f"  HC 50 % conversion at t = {lit} s (Brandt Fig. 18, a 1990s Ford in FTP Bag 1: brick passes 650 F at roughly 40-50 s)")

    print("\nsteady state from lit (500 C), 20 C ambient, 15 min: does it stay lit?")
    for name, row in (("warm idle 700", (25, 700, 1.0, 15, 35.5, 0.3, 90)), ("cruise 1900", (71, 1900, 1.0, 36, 33.25, 0.45, 90)),
                      ("overrun fuel cut 2000", (20, 2000, None, 10, 40, 0.15, 90))):
        c3 = Catalyst(amb=20); c3.t_cat = c3.t_pipe = 500.0
        o, _ = run_converter(c3, 900, 0.1, banks, 20, lambda t, r=row: r)
        print(f"  {name:22s} Tfg {o['t_fg']:4.0f}  Tcat {o['t_cat']:4.0f}  eta HC/CO/NOx {o['eta'][0]:.2f}/{o['eta'][1]:.2f}/{o['eta'][2]:.2f}  theta {c3.theta:.2f}")

if __name__ == "__main__":
    main()
