import subprocess, sys
DIS=__import__('os').environ.get('EEC_DIS', 'eec-dis')
rom, bank, out = sys.argv[1], sys.argv[2], sys.argv[3]
p = subprocess.run([DIS, rom, '%s:2000' % bank, '70000'], capture_output=True, text=True).stdout.splitlines()
res=[p[0]]; prev=-1
for l in p[1:]:
    try: a=int(l.split(':')[1],16)
    except Exception: continue
    if a<prev: break
    prev=a; res.append(l)
open(out,'w').write('\n'.join(res)+'\n')
