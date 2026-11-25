import tb as vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
def routine(name, plant, text=None, builtin=None, pre=[], post=[{"cmd":"codes"}], maxs=600):
    c = {"cmd":"routine","max_seconds":maxs}
    if text: c["text"]=text
    else: c["builtin"]=builtin
    cmds = [{"cmd":"plant","plant":plant}] + pre + [c] + post
    r = vb.run(cmds, log=R+name+".log")
    return r
if __name__=="__main__":
    name, plant, b = sys.argv[1:4]
    r = routine(name, plant, builtin=b)
    for x in r:
        if x['cmd']=='routine':
            print(x['status'], x.get('reason'), 'passed',x['passed'],'failed',x['failed'])
            for l in x['log']:
                if l['kind'] in ('fail','pass','info'): print('  ',round(l['t'],1), l['kind'], l['text'][:200])
        elif x['cmd']=='codes':
            for b in x['blocks']: print('  block',b['class'],round(b['start_s'],1),b['codes'])
        elif not x.get('ok'): print(x)
