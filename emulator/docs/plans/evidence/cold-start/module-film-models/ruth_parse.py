"""Parse eec-bench output of gen_ruth.py into a TSV of the module's film words.
usage: python3 -I parse_ruth.py IN
Columns: t, rpm, ect_c, lambda_b1 (plant), Rc5 (ECT byte), Rc8 (s since start), t17BF, R5F, R61,
air R9B mg, load, target32, puddle32, adder32 (signed), fuel b1 mg (0x0304), lam_cmd (0x120C),
rate 0x02CC, tc_fill 0x13C6, gain_fill 0x13BE, tc_empty 0x13C8, gain_empty 0x13C0, air gain 0x13C2,
pip period R66 word, IMRC mult 0x15C2, PW 0x1208
"""
import json, sys

lines = [json.loads(l) for l in open(sys.argv[1])]
w = lambda b, i: b[i] | (b[i + 1] << 8)
sw = lambda v: v - 65536 if v >= 32768 else v
rows = []
cur = None
t = 0.0
print("t\trpm\tect_c\tlam_plant\tRc5\tRc8\tt17bf\tR5F\tR61\tair_mg\tload\ttarget32\tpuddle32\tadder32\tfuel_mg\tlam_cmd\trate\ttc_fill\tgain_fill\ttc_empty\tgain_empty\tair_gain\tpip\timrc\tpw\tidle")
for d in lines:
    c = d.get("cmd")
    if c == "run":
        t = d.get("time_s", t)
    elif c == "engine":
        cur = {"rpm": d["rpm"], "ect": d["ect_c"], "lam": d["lambda"][0], "t": t}
        reads = []
    elif c == "read" and cur is not None:
        reads.append(d["bytes"])
        if len(reads) == 16:
            r = reads
            tb = r[0]
            target = w(tb, 0) | (w(tb, 2) << 16)
            puddle = w(r[1], 0) | (w(r[1], 2) << 16)
            adder = w(r[2], 0) | (w(r[2], 2) << 16)
            if adder >= 2**31:
                adder -= 2**32
            row = [cur["t"], cur["rpm"], cur["ect"], cur["lam"], sw(r[6][0] | (0xFF00 if r[6][0] > 127 else 0)) if False else (r[6][0] - 256 if r[6][0] > 127 else r[6][0]), r[6][3], r[7][0], r[11][7], r[11][9],
                   w(r[4], 0) * 0.108145, w(r[8], 0) / 32768, target, puddle, adder, w(r[3], 0) * 0.0135181,
                   w(r[9], 0) / 32768, sw(w(r[10], 0)), w(tb, 0x14), w(tb, 0x0C), w(tb, 0x16), w(tb, 0x0E), w(tb, 0x10),
                   w(r[12], 0), w(r[13], 0), w(r[14], 0), r[15][0]]
            print("\t".join(f"{x:.3f}" if isinstance(x, float) else str(x) for x in row))
