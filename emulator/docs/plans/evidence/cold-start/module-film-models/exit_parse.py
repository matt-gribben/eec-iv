"""Parse the eec-bench output of gen_exit.py into a TSV of the module's film model (SI)."""
import json, sys
LB = 453.59237  # g
rows = []
cur = None
for line in open(sys.argv[1]):
    d = json.loads(line)
    c = d.get("cmd")
    if c == "run":
        cur = {"t": d["time_s"]}
        rows.append(cur)
    elif c == "engine" and cur is not None:
        cur.update(rpm=d["rpm"], lam=d["lambda"][0], ect=d["ect_c"], mode=d["mode"])
    elif c == "read" and cur is not None:
        b = d["bytes"]; a = int(d["addr"], 16)
        w = lambda i: b[i] | (b[i + 1] << 8)
        sw = lambda i: w(i) - 65536 if w(i) >= 32768 else w(i)
        if a == 0xDD: cur["crank"] = (b[0] >> 7) & 1; cur["under"] = (b[0] >> 2) & 1
        elif a == 0xB1: cur["tse"] = b[0]
        elif a == 0x67: cur["on"] = (b[0] >> 5) & 1
        elif a == 0x120: cur["air"] = w(0)
        elif a == 0x16C: cur["fa"] = w(0)
        elif a == 0x124:
            cur["tau"] = w(0); cur["ss"] = w(2); cur["tgt"] = w(4); cur["airbg"] = w(6); cur["gain"] = w(8); cur["k"] = w(10)
        elif a == 0x17C: cur["tr"] = (w(0) | (w(2) << 16)); cur["tr"] -= (1 << 32) if cur["tr"] >= 1 << 31 else 0
        elif a == 0x1108: cur["film"] = w(2) + w(0) / 65536
        elif a == 0x29E: cur["rate"] = sw(0)
        elif a == 0xAE: cur["pip"] = w(0)
        elif a == 0x366: cur["mass"] = w(0)
        elif a == 0x16CB: cur["tmr"] = b[0]
cnt = 2 ** -16 * LB * 1000  # mg per film count
print("t_s\trpm\tmode\tcrank\tunder\tmodel_on\ttse_s\tect_c\tair_mg\tlambda_cmd\tfuel_mg_inj\tss_film_mg\ttarget_mg\tfilm_mg\tfilm_mg_port\ttau_s\trate\ttrans_mg_inj\tpip_ms\tplant_lambda")
for r in rows:
    if "air" not in r: continue
    air_mg = r["air"] * 2 ** -22 * LB * 1000
    lam = 32768 / r["fa"] / 14.64 * 14.64 / 14.64 if r["fa"] else 0
    lam = (32768 / 14.64) / r["fa"] if r["fa"] else 0
    fuel = r["mass"] * 2 ** -25 * LB * 1000
    trans = r["tr"] * 16 / 65536 * 2 ** -25 * LB * 1000
    print(f"{r['t']:.3f}\t{r['rpm']:.0f}\t{r['mode']}\t{r['crank']}\t{r['under']}\t{r['on']}\t{r['tse']}\t{r['ect']:.1f}\t{air_mg:.0f}\t{lam:.3f}\t{fuel:.1f}\t{r['ss']*cnt:.0f}\t{r['tgt']*cnt:.0f}\t{r['film']*cnt:.0f}\t{r['film']*cnt/6:.1f}\t{r['tau']/256:.3f}\t{r['rate']}\t{trans:.2f}\t{r['pip']*5.333e-3:.1f}\t{r['lam']:.2f}")
