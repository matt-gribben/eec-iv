import sys,re,subprocess,os
h2t=os.path.join(os.path.dirname(os.path.abspath(__file__)),'h2t.py')
out={}
for p in sys.argv[1:]:
    lines=[l.rstrip(' |').strip() for l in subprocess.run([sys.executable,'-I',h2t,p],capture_output=True,text=True).stdout.splitlines()]
    for i,l in enumerate(lines):
        if re.fullmatch(r'\d{1,3}',l) and 1<=int(l)<=104 and i+2<len(lines):
            n=int(l); a=lines[i+1]; b=lines[i+2]
            if re.fullmatch(r'(-{1,3}|–|(LT |DK )?[A-Z]{3}(/(LT |DK )?[A-Z]{3})?)',a):
                d=b if not re.fullmatch(r'\d{1,3}',b) else ''
                if a in('-','--','---','–') and re.fullmatch(r'\d{1,3}',b): d='---'
                out.setdefault(n,d or '---')
for n in sorted(out): print(f"{n}\t{out[n]}")
