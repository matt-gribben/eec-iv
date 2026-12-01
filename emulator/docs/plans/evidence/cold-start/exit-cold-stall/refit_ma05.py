# Refit of the plant's film law (v, N cycles) to Ma 2005 per-cycle traces (film-sources.md 6.2),
# with and without Eq. 2.18 on RINJ. u from the engine file (0.36 at -15 and below).
import math
data = {
 -20: [([660,678,360,175,152,133,110,102,95,92],[32,40.8,38,36,35,35.3,34.5,34,33.2,32.8]),
       ([668,405,225,140,128,113,103,97,93,88],[22,38.5,34,33.6,32,31.5,30.2,29.8,29,29]),
       ([882,440,187,157,138,110,103,96,92,92],[31,37.6,36,36.3,35.7,34.7,33.3,32.6,32,32.4]),
       ([585,458,262,137,130,115,103,95,90,88],[27,38.4,38,34.4,33.6,31.4,31,29.9,29.3,28.4])],
 -15: [([955,595,510,450,272,210,175,145,133,128,125,120,118,117,117,115,113,110,108,108],
        [30,30,43,50,48,45,45,42,42,40,40,38,40,40,39,39,39,38,38,38])],
 -25: [([480,485,305,265,193,158,138,120,113,106,101,99,97,95,93,91,89,87,85,84],
        [13,18,25,30,33,33,33,32,31,30,30,30,30,30,30,30,30,30,30,30])],
}
gam_fig = {-25:500,-20:500,-15:400}
def sim(rinj, v, N, u, gamma):
    F=0; out=[]
    for r in rinj:
        c = r*(1-2/math.pi*math.atan(r/gamma)) if gamma else r
        ret = F/N; F -= ret
        out.append(v*c + (1-u)*ret); F += (1-v)*c
    return out
def fit(T, gamma, u=0.36):
    best=None
    for vi in range(10,400):
        v=vi/1000
        for N in [x*0.5 for x in range(4,300)]:
            e=0;n=0
            for rinj,m in data[T]:
                s=sim(rinj,v,N,u,gamma)
                for k in range(2,len(m)):
                    e+=(s[k]-m[k])**2;n+=1
            r=math.sqrt(e/n)
            if best is None or r<best[0]: best=(r,v,N)
    return best
for T in (-25,-20,-15):
    for g in (None, gam_fig[T]):
        r,v,N=fit(T,g)
        # first-cycle predicted share against measured
        rinj,m=data[T][0]
        s=sim(rinj,v,N,0.36,g)
        print(f"T {T} gamma {g}: v {v:.3f} N {N:.1f} cycles (tau {N*0.12:.1f} s at 1000 rpm) rms {r:.2f} mg; cycle1 pred {s[0]:.1f} meas {m[0]}; cycle2 pred {s[1]:.1f} meas {m[1]}")
