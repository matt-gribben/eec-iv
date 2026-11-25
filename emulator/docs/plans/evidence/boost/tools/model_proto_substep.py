# Explicit Euler at 0.2 / 0.1 ms against the 20 us reference (turbo case of model_proto.py).
import sys
sys.path.insert(0, sys.argv[1])
import model_proto as M
ref, _ = M.run_turbo('explicit', 2e-5, 0.99, T=12.0)
ref_ms = [r for r in ref if abs(r[0] * 1000 - round(r[0] * 1000)) < 1e-6]
for dt in (5e-4, 2e-4, 1e-4):
    out, st = M.run_turbo('explicit', dt, 0.99, T=12.0)
    if st != 'ok':
        print('explicit %.1f ms: %s' % (dt * 1e3, st)); continue
    o_ms = [r for r in out if abs(r[0] * 1000 - round(r[0] * 1000)) < 1e-6]
    print('explicit %.1f ms: max |err| p_im %.2f, p_c %.2f, p_em %.2f kPa' % (
        dt * 1e3, M.compare(ref_ms, o_ms, 2) / 1e3, M.compare(ref_ms, o_ms, 1) / 1e3, M.compare(ref_ms, o_ms, 3) / 1e3))
out, _ = M.run_turbo('implicit', 1e-3, 0.99, T=12.0)
print('implicit 1 ms: max |err| p_im %.2f, p_c %.2f, p_em %.2f kPa' % (
    M.compare(ref_ms, out, 2) / 1e3, M.compare(ref_ms, out, 1) / 1e3, M.compare(ref_ms, out, 3) / 1e3))
