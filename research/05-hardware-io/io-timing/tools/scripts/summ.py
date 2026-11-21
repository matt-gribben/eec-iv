import sys, re
# Compact one-line summary of iotiming logs.
for f in sys.argv[1:]:
    t = open(f).read()
    def g(p, d='-'):
        m = re.search(p, t, re.M); return m.group(1) if m else d
    bg = g(r'base-level share: emu ([\d.]+)%')
    ratio = g(r'ratio ford/emu ([\d.]+)')
    def irq(name):
        m = re.search(r'^' + name + r'\S* \S+\s+(\d+)\s+([\d.]+)\s+([\d.]+)/\s*([\d.]+)/\s*([\d.]+)\s+([\d.]+)/\s*([\d.]+)/\s*([\d.]+)/\s*([\d.]+)\s+([\d.]+)/\s*([\d.]+)/\s*([\d.]+)/\s*([\d.]+)\s+([\d.]+)/\s*([\d.]+)/\s*([\d.]+)\s+([\d.]+)', t, re.M)
        if not m: return '-'
        x = m.groups()
        return f"{x[1]}/s iv {x[2]}/{x[3]}/{x[4]} dur emu {x[6]}/{x[8]} ford {x[10]}/{x[12]} lat {x[15]} load {x[16]}%"
    mark = g(r'^mark \S+: hits (\d+ +emu-wall \S+ +ford-bg-only \S+)')
    fifo = g(r'FIFO\+holding max occupancy (\d+ +lost \d+)')
    age = g(r'age at pop .*?max ([\d.]+) us')
    wd = g(r'^kicks \d+ +interval us (min [\d.]+ med [\d.]+ max [\d.]+)')
    inj = ','.join(f"{c}:{n}" for c, n in re.findall(r'^ch ([0-9a-f]): cmds +(\d+)', t, re.M))
    rpm = g(r'peek 00a[46a] = ([0-9a-f]+)')
    rpm = str(int(rpm, 16) // 4) if rpm != '-' else '-'
    print(f"{f.split('/')[-1][:-4]:22} bg {bg:5}% ratio {ratio} rpm {rpm}\n   HSO1 {irq('HSO1')}\n   HSI0 {irq('HSI0')}\n   pass {mark}  fifo {fifo} age-max {age}us  wd {wd}\n   hso cmds {inj}")
