import sys, re, glob
# Per-strategy extremes over the stable runs (main idle/load runs and sweeps), straight from the logs.
S = {'A9L': ['sw-A9L_idle.txt','sweep/sw-A9L_2000.txt','sweep/sw-A9L_3000.txt','sweep/sw-A9L_4000.txt','sweep/sw-A9L_5000.txt','sw-A9L_load6000.txt'],
     'ANY1': ['sw-ANY1_idle.txt']+[f'sweep/sw-ANY1_{r}.txt' for r in (2000,3000,4000,5000)]+['sw-ANY1_load6000.txt'],
     'X1L': ['sw-X1L_idle.txt']+[f'sweep/sw-X1L_{r}.txt' for r in (2000,3000,4000,5000)]+['sw-X1L_load6000.txt'],
     'ZA0': ['sw-ZA0_idle.txt']+[f'sweep/sw-ZA0_{r}.txt' for r in (2000,3000,4000,5000)]+['sw-ZA0_load6000.txt'],
     'DZA1': ['sw-DZA1_idle.txt']+[f'sweep/sw-DZA1_{r}.txt' for r in (2000,4000,5000)],
     'DC': ['sw-DC_idle.txt']+[f'sweep/sw-DC_{r}.txt' for r in (2000,3000,4000,5000)]+['sw-DC_load6000.txt'],
     'ANTI': ['sw-ANTI_idle.txt']+[f'sweep/sw-ANTI_{r}.txt' for r in (2000,3000,4000,5000)]+['sw-ANTI_load4500.txt','sw-ANTI_load6000.txt']}
for k, files in S.items():
    rows = []
    for f in files:
        t = open(f).read()
        occ = int(re.search(r'max occupancy (\d+)', t.split('## HSI')[1]).group(1))
        lost = int(re.search(r'lost (\d+)', t.split('## HSI')[1]).group(1))
        age = re.search(r'age at pop.*?p99 ([\d.]+) max ([\d.]+)', t)
        wd = re.search(r'^kicks \d+ +interval us min ([\d.]+) med ([\d.]+) max ([\d.]+)', t, re.M)
        tick = re.search(r'^HSO1 0x201A\s+\d+\s+([\d.]+)\s+([\d.]+)/\s*([\d.]+)/\s*([\d.]+)', t, re.M)
        ad6 = re.search(r'^ch  6: starts +\d+ rate +([\d.]+)/s.*pcs (\S+)', t, re.M)
        hsi0 = re.search(r'^HSI0 0x201E\s+\d+\s+([\d.]+)', t, re.M)
        rows.append((f.split('/')[-1][:-4], occ, lost, age.group(1) if age else '-', age.group(2) if age else '-', wd.groups() if wd else '-', tick.groups() if tick else '-', ad6.groups() if ad6 else '-', hsi0.group(1) if hsi0 else '-'))
    print('==', k)
    for r in rows: print('  ', r)
