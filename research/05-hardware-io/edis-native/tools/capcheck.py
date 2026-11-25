# Loads the ANY1 draft ledger with the emulator's own loader, one capability set at a time.
# usage: python3 capcheck.py LEDGERCHECK WORK DRAFT CAPS [CAPS ...]
#   LEDGERCHECK: the ledgercheck binary (ledgercheck.rs); WORK: a scratch folder holding
#   58665f2f/code.sig (made by mksig.rs: mksig <ANY1.bin> 58665f2f WORK/58665f2f/code.sig);
#   DRAFT: a draft of research/09-calibrations/58665f2f/ledger.toml (the draft file beside it was
#   removed in EDIS E4 S10, when the last of it moved into the ledger); CAPS: comma-separated
#   capabilities, e.g. definition,cal,labels,key_cycle. Lines marked "# proposed" are removed
#   first, and [profile] capabilities is replaced by CAPS; the copy is written to
#   WORK/58665f2f/ledger.toml.
import os
import re
import subprocess
import sys

check, work, draft = sys.argv[1:4]
base = '\n'.join(l for l in open(draft).read().split('\n') if '# proposed' not in l)
for caps in sys.argv[4:]:
    c = [x for x in caps.split(',') if x]
    t = re.sub(r'^capabilities = \[.*\]$', 'capabilities = [%s]' % ', '.join('"%s"' % x for x in c),
               base, flags=re.M)
    open(os.path.join(work, '58665f2f', 'ledger.toml'), 'w').write(t)
    r = subprocess.run([check, work], capture_output=True, text=True)
    print('== capabilities [%s] exit %d' % (caps, r.returncode))
    print(r.stdout.strip()[:3000])
    if r.stderr.strip():
        print(r.stderr.strip()[:500])
