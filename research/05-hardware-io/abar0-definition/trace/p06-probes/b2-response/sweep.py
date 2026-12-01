"""Build B2 (labelled experiments): the EGR valve response and area sweeps of research/08-emulator-notes/egr-and-bob-sensors.md section 8.
Driver: variant engine files (temporary, removed after), scripts, parallel runs, evaluation.
usage: sweep.py <tag> <taus comma> <bob_area_mm2> <boa_area_mm2> <jobs: exit-d2,exit-grid,gtas4-grid,baby-grid>"""
import os, re, subprocess, sys, concurrent.futures as cf

W = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *[".."] * 6))
ENG = W + "/emulator/definitions/engines/"
HERE = os.path.dirname(os.path.abspath(__file__))
tag, taus, a_bob, a_boa, jobs = sys.argv[1], [float(x) for x in sys.argv[2].split(",")], float(sys.argv[3]), float(sys.argv[4]), sys.argv[5].split(",")
EXIT_GRID = sys.argv[6] if len(sys.argv) > 6 else "grid:1750,2000,2500,3000,3500,4000:10,13,16,19,22,25,28,32,36,40,45"
BOA_GRID = "grid:1500,2000,2500,3000,3500,4000:10,14,18,22,26,30"
ROMS = {"exit": W + "/research/09-calibrations/ABAR0/roms/EXIT.bin", "gtas4": W + "/research/09-calibrations/GTAS4/roms/1GAA.bin", "baby": W + "/research/09-calibrations/7af4e252/roms/BABY.bin"}


def variant(base, eid, tau, area):
    t = open(ENG + base + ".toml").read()
    t = re.sub(r'^id     = "[^"]*"', f'id     = "{eid}"', t, count=1, flags=re.M)
    t = re.sub(r"^response     = \{ v = [0-9.]+,", f"response     = {{ v = {tau},", t, count=1, flags=re.M)
    t = re.sub(r"^y      = \[0\.0, 0\.0, [0-9.]+, [0-9.]+\]", f"y      = [0.0, 0.0, {area}, {area}]", t, count=1, flags=re.M)
    open(ENG + eid + ".toml", "w").write(t)


work = []
made = []
for tau in taus:
    s = f"{tag}-{int(round(tau * 1000)):04d}"
    bob, boa = f"zz-b2-bob-{s}", f"zz-b2-boa-{s}"
    variant("ford-cosworth-bob-2.9-24v", bob, tau, a_bob)
    variant("ford-cosworth-boa-2.9-24v", boa, tau, a_boa)
    made += [bob, boa]
    for j in jobs:
        mod, kind = j.split("-")
        module = "exit" if mod == "exit" else "boa"
        eng = bob if mod == "exit" else boa
        veh = "ford-scorpio-24v-auto-1995" if mod == "exit" else "ford-scorpio-24v-auto-1991"
        k = "d2" if kind == "d2" else (EXIT_GRID if mod == "exit" else BOA_GRID)
        js = f"{HERE}/sw-{s}-{j}.jsonl"
        subprocess.run([sys.executable, "-I", HERE + "/settle.py", "gen", module, ROMS[mod], eng, veh, js, k], check=True)
        work.append((tau, j, module, js))


def run(w):
    tau, j, module, js = w
    out = js.replace(".jsonl", ".out")
    with open(out, "w") as f:
        subprocess.run([W + "/emulator/target/release/eec-bench", "--script", js], stdout=f, stderr=subprocess.STDOUT)
    r = subprocess.run([sys.executable, "-I", HERE + "/settle.py", "eval", module, out], capture_output=True, text=True)
    return tau, j, r.stdout.strip()


try:
    with cf.ThreadPoolExecutor(10) as ex:
        for tau, j, res in sorted(ex.map(run, work)):
            print(f"tau {tau:5.3f} {j:11s} {res.split(': ', 1)[1]}", flush=True)
finally:
    for m in made:
        os.remove(ENG + m + ".toml")
