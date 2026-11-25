"""Re-runs a run log's requests on the current eec-bench and rewrites the log: python3 rerun.py NAME..."""
import json, sys
import vb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
for name in sys.argv[1:]:
    cmds = [json.loads(l[2:]) for l in open(R + name + ".log") if l.startswith("> ")]
    out = vb.run(cmds, log=R + name + ".log")
    print(name, len(cmds), "requests,", sum(1 for r in out if r.get("ok")), "ok")
