"""Parse the bench output of gen.py into a TSV: one row per step."""
import json, sys

rows = []
cur = {}
for line in open(sys.argv[1]):
    try:
        r = json.loads(line)
    except Exception:
        continue
    c = r.get("cmd")
    if c == "read":
        b = r["bytes"]
        v = b[0] if len(b) == 1 else b[0] | (b[1] << 8)
        cur[r["addr"].upper().replace("0X", "0x")] = v
    elif c == "engine":
        cur["rpm"] = r["rpm"]; cur["mode"] = r["mode"]; cur["ect"] = r["ect_c"]; cur["lam"] = r["lambda"][0]
        cur["stalled"] = r["stalled"]; cur["kgh"] = r["airflow_kgh"]
        rows.append(cur); cur = {}
    elif c == "run":
        cur["t"] = r.get("time_s")
LB = 453.59237
print("t_s\trpm\tmode\tect_c\tlambda_plant\tcrank\tatmr1_s\tefflg1\tload\tarchg_mg\tlambse1\tfuel_cyl_mg\taisf_mg\taisf_port_mg\teftr_mg_s\taeftrff\tfuelflow1\tAM")
for r in rows:
    g = lambda a: r.get(a, 0)
    def s16(x):
        return x - 65536 if x >= 32768 else x
    archg = g("0x0252") * LB / 2**24 * 1000
    lam = g("0x020A") / 32768
    fuel = archg / (14.64 * lam) if lam > 0 else 0
    aisf = (g("0x0294") + g("0x0292") / 65536) * LB / 65536 * 1000
    eftr = s16(g("0x009E")) * LB / 65536 * 1000
    print(f"{r.get('t',0):.2f}\t{r['rpm']:.0f}\t{r['mode']}\t{r['ect']:.1f}\t{r['lam']:.2f}\t{(g('0x00A1')>>7)&1}\t{g('0x00C8')}\t{(g('0x0028')>>3)&1}\t{g('0x025C')/32768:.3f}\t{archg:.0f}\t{lam:.3f}\t{fuel:.1f}\t{aisf:.0f}\t{aisf/8:.1f}\t{eftr:.0f}\t{s16(g('0x03A2'))}\t{g('0x0234')}\t{g('0x00A2')}")
