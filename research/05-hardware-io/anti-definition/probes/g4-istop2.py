import sys,json; sys.path.insert(0,'.'); from g4lib import *
v=float(sys.argv[1])
I=[{"cmd":"info"}]
cmds=BASE()+pip(900)+hz(5,v)+run(6)+[{"cmd":"snapshot","name":"a"}]+run(1)+[{"cmd":"diff","a":"a"}]+run(3)+I+run(0.001)+I+run(0.0013)+I+[{"cmd":"outputs","last":12}]
res=go("istop2-%g"%v,cmds)
for x in res:
    if x.get("cmd")=="info": print("pc",x.get("pc"),x.get("time_s"))
    if x.get("cmd")=="outputs": print(json.dumps(x)[:1500])
    if x.get("cmd")=="diff": print(json.dumps(x)[:1500])
