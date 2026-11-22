T="vet1-definition/trace-2.md"
def q(v):
    if isinstance(v,bool): return "true" if v else "false"
    if isinstance(v,(int,float)): return repr(v)
    if isinstance(v,list): return "["+", ".join(q(x) for x in v)+"]"
    if isinstance(v,dict): return "{ "+", ".join(f"{k} = {q(x)}" for k,x in v.items())+" }"
    return '"'+str(v).replace('"','\\"')+'"'
out=["# VET1 (50a1cbf8) census batch fuel-and-transient: 39 functions, 17 tables, 22 axes. Evidence: "+T]
def ent(kind,id,**kw):
    out.append(f"\n[{kind}.{id}]")
    for k,v in kw.items(): out.append(f"{k:<10} = {q(v)}")
ECT=dict(x_name="ECT (0x00A7)",x_scale=2,x_unit="°F")
ACT=dict(x_name="ACT (0x00A8)",x_scale=2,x_unit="°F")
RPM=dict(x_name="RPM (0x00A4)",x_scale=0.25,x_unit="rpm")
def fn(id,addr,name,group,width,xs,ys,x,y_scale,y_unit,yd,label,src,fl=None,**extra):
    d=dict(addr=addr,name=name,group=group,width=width,x_signed=xs,y_signed=ys,**x,y_scale=y_scale,y_unit=y_unit,y_decimals=yd)
    d.update(extra); d["label"]=label
    if fl: d["field_labels"]=fl
    d["src"]=f"{T} {src}"
    ent("function",id,**d)
def tb(id,addr,name,group,signed,scale,unit,dec,rows,cols,used,label,src,fl=None):
    d=dict(addr=addr,name=name,group=group,signed=signed,scale=scale,unit=unit,decimals=dec,rows=rows,cols=cols,used_when=used,label=label)
    if fl: d["field_labels"]=fl
    d["src"]=f"{T} {src}"; ent("table",id,**d)
def ax(id,name,unit,values,source,src,label="INFERENCE"):
    ent("axis",id,name=name,unit=unit,values=values,source=source,label=label,src=f"{T} {src}")

# ---- axes
ax("tpl_rpm","RPM","rpm",[800,1000,1250,1500,1750,2000,2500,3000,4000,5000],"function.tpl_rpm_scale","A1 (fnC160 breakpoints x 0.25)")
ax("tpl_row","TP above closed","A/D counts",[0,40,80,120,160,200,250,300,400,750],"function.tpl_row_scale","A1 (fnC124 breakpoints / 64)")
ax("air_col","Air term (0x00B2)","",[0,9830,11469,13107,14746,16384,18022,19661,21299,22938,32768],"function.air_col_scale","A2 (fnC190)")
ax("air_row","Air term (0x054E)","",[3277,6554,9830,13107,16384,19661,22938,26214,31130],"function.air_row_scale","A2 (fnC17C)")
ax("hego_rpm","RPM","rpm",[750,1400,2000,2600],"function.hego_rpm_scale","A3 (fnC724 breakpoints x 0.25)")
ax("hego_load","Load (0x0312)","",[0.05,0.1,0.15,0.2,0.3,0.4,0.5,0.65],"function.hego_load_scale","A3 (fnC028 breakpoints / 32768)")
ax("ol_ect","ECT","°F",[-20,0,20,40,70,100,130,160,200,254],"function.ol_ect_scale","A4 (fnC048 breakpoints x 2)")
ax("ol_load","Load (0x0314)","",[0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.85],"function.ol_load_scale","A4 (fnC08C breakpoints / 32768)")
ax("se_time","Time since start (0x00C0)","s",[0,3,6,15,25,35,60,255],"function.se_time_scale","A4 (fnC01A)")
ax("as_temp","ECT/ACT blend","°F",[170,190,210,230,250],"function.as_temp_scale","A5 (fnC930 breakpoints x 2)")
ax("as_act","ACT copy (0x041D)","°F",[170,190,210,230,250],"function.as_temp_scale","A5 (fnC930 breakpoints x 2)")
ax("as_time","After-start input (0x013D)","",[0,5,10,50,250],"function.as_time_scale","A6 (fnC964)")
ax("as_load","After-start input (0x0098)","",[1536,3072,5120,7168,9216],"function.as_load_scale","A6 (fnC94C)")
ax("cr_col","Crank term (byte 0x030B)","",[0,12,208,210,240],"function.cr_col_scale","A7 (fnC97C)")
ax("cr_row","Crank row input (R3E)","",[-10,15,30,55,90],"function.cr_row_scale","A7 (fnC994, raw signed X)")
ax("b835_tp","TP above closed","A/D counts",[0,50,75,110,175,250,300,410,500,620],"function.b835_tp_scale","A8 (fnCFFA breakpoints / 64)")
ax("b835_load","Load (0x0420)","",[0,0.4,0.8,0.94,1.03],"function.b835_load_scale","A8 (fnD0EE breakpoints / 32768)")

# ---- normalisers
IDX=lambda s,u: (s,u)
fn("tpl_rpm_scale","0xC160","RPM to column (TP-load tables)","air","word",False,False,RPM,"1/256","column",2,"FACT","A1; as T4J1 tpl_rpm_scale 0xDC18",{"x_scale":"INFERENCE"})
fn("tpl_row_scale","0xC124","TP to row (TP-load tables)","air","word",False,False,dict(x_name="TP above closed (0x0090)",x_scale="1/64",x_unit="A/D counts"),"1/256","row",2,"FACT","A1; 0x0090 = (TP - closed) x 64, FACT run; as T4J1 0xDBDC")
fn("air_col_scale","0xC190","0x00B2 to column (0xC26C)","air","word",False,False,dict(x_name="0x00B2",x_scale=1,x_unit=""),"1/256","column",2,"FACT","A2; as T4J1 0xDC48")
fn("air_row_scale","0xC17C","0x054E to row (0xC26C)","air","word",False,False,dict(x_name="0x054E",x_scale=1,x_unit=""),"1/256","row",2,"FACT","A2; as T4J1 0xDC34")
fn("hego_rpm_scale","0xC724","RPM to column (HEGO tables)","fuel","word",False,False,RPM,"1/256","column",2,"FACT","A3; also read at 0x3136 (spark-side); as T4J1 0xE1C4")
fn("hego_load_scale","0xC028","Load to row (HEGO tables)","fuel","word",False,False,dict(x_name="Load (0x0312)",x_scale="1/32768",x_unit=""),"1/256","row",2,"FACT","A3; also read at 0x3140; as T4J1 0xDAEE",{"x_scale":"INFERENCE"})
fn("ol_ect_scale","0xC048","ECT to column (open-loop fuel)","fuel","byte",True,False,dict(x_name="ECT (byte 0x0030)",x_scale=2,x_unit="°F"),"1/16","column",2,"FACT","A4; read at 8A71 and 8AAE; as T4J1 0xDB0E",{"x_name":"INFERENCE","x_scale":"INFERENCE"})
fn("ol_load_scale","0xC08C","Load to row (open-loop fuel)","fuel","word",False,False,dict(x_name="Load (0x0314)",x_scale="1/32768",x_unit=""),"1/16","row",2,"FACT","A4; as T4J1 0xDB52",{"x_scale":"INFERENCE"})
fn("se_time_scale","0xC01A","Time since start to row (startup enrichment)","fuel","byte",False,False,dict(x_name="Time since start (0x00C0)",x_scale=1,x_unit="s"),"1/16","row",2,"FACT","A4; 0x00C0 counts seconds, FACT run; also read at 0x9779; as T4J1 0xDAE0")
fn("as_temp_scale","0xC930","Temperature to index (after-start table)","fuel","word",True,False,dict(x_name="ECT/ACT blend (R3E) or ACT copy (0x041D)",x_scale=2,x_unit="°F"),"1/256","index",2,"FACT","A5; as T4J1 0xE61A",{"x_scale":"INFERENCE"})
fn("as_time_scale","0xC964","0x013D to column (0xC9B0)","fuel","word",False,False,dict(x_name="byte 0x013D",x_scale=1,x_unit=""),"1/256","column",2,"FACT","A6; T4J1 0xE64E reads time since start here (not traced on VET1)")
fn("as_load_scale","0xC94C","0x0098 to row (0xC9B0)","fuel","word",False,False,dict(x_name="0x0098",x_scale=1,x_unit=""),"1/256","row",2,"FACT","A6; as T4J1 0xE636")
fn("cr_col_scale","0xC97C","Crank term to column (0xC9E2)","fuel","word",False,False,dict(x_name="byte 0x030B",x_scale=1,x_unit=""),"1/256","column",2,"FACT","A7; as T4J1 0xE666 (there a row)")
fn("cr_row_scale","0xC994","R3E to row (0xC9E2)","fuel","word",True,False,dict(x_name="R3E (not traced)",x_scale=1,x_unit=""),"1/256","row",2,"FACT","A7; X range -10..90 is ACT-shaped (T4J1 cr_act 0xE67E), not traced")
fn("b835_tp_scale","0xCFFA","TP to column (0xB835 tables)","air","word",False,False,dict(x_name="TP above closed (0x0090)",x_scale="1/64",x_unit="A/D counts"),"1/256","column",2,"FACT","A8")
fn("b835_load_scale","0xD0EE","0x0420 to row (0xB835 tables)","air","word",False,False,dict(x_name="Load (0x0420)",x_scale="1/32768",x_unit=""),"1/256","row",2,"FACT","A8",{"x_scale":"INFERENCE"})

# ---- curves
fn("maf","0xBE22","MAF transfer","sensor","word",False,False,dict(x_name="MAF signal",x_scale="1/4096",x_unit="V"),0.3168,"kg/h",1,"FACT","F1; edis-native/VET1.md s5 (Rf0+0x22 at 0x830C)",{"y_scale":"INFERENCE","y_unit":"INFERENCE"},
   role="maf.curve",axes="as_role",reference=[[65535,2983],[20480,2983],[18842,2416],[18022,2163],[17203,1930],[16384,1714],[15565,1515],[14746,1332],[13926,1165],[13107,1013],[12288,876],[11469,751],[10650,637],[9830,537],[9011,447],[8602,406],[8192,369],[7782,332],[7373,298],[6963,267],[6554,238],[6144,211],[5734,186],[5325,163],[4915,142],[4506,122],[4096,104],[3072,67],[2048,40],[0,0]])
fn("injector_offset","0xC892","Injector offset vs battery","fuel","byte",False,False,dict(x_name="Battery (VPWR 0x0329)",x_scale="1/16",x_unit="V"),0.03125,"ms",3,"FACT","F2; edis-native/VET1.md s5 (inline 0x452A at 0x80DF; x 0x0D06 at 0x80EF -> 0x0302)",{"x_scale":"INFERENCE","y_scale":"INFERENCE"},
   role="injectors.dead_time",axes="as_role",reference=[[255,16],[208,16],[192,22],[176,27],[160,36],[144,48],[128,66],[120,82],[112,104],[96,133],[0,133]])
fn("air_act_mult","0xC144","Air-charge multiplier vs ACT","air","word",True,False,ACT,"1/32768","×",3,"INFERENCE","F3; reads FACT (7AEC, 7F25, 3619); role from shape and use, as T4J1 0xDEF6")
fn("crank_run_rpm","0xD74E","Crank-to-run RPM vs ECT","fuel","word",True,False,ECT,0.25,"rpm",0,"INFERENCE","F4; compared with RPM x 4 at 7916 (FACT), crank/run meaning INFERENCE")
fn("fn_cb36","0xCB36","Term vs RPM (compared with Rc3)","fuel","word",False,False,RPM,1,"",0,"FACT","F5; WOT only; use not traced",{"x_scale":"INFERENCE"})
fn("fuel_act_7e87","0xC48E","Fuel correction vs ACT (0x7E87)","fuel","byte",True,True,ACT,1,"",0,"FACT","F6; all 0",{"x_scale":"INFERENCE"})
fn("fuel_ect_7e91","0xC49A","Fuel correction vs ECT (0x7E91)","fuel","byte",True,True,ECT,1,"",0,"FACT","F6; all 0",{"x_scale":"INFERENCE"})
fn("fn_cb28","0xCB28","Multiplier vs ECT (0x03C8)","fuel","byte",True,False,ECT,"1/128","×",3,"FACT","F7; x R14 >> 7 -> 0x03C8 at 7F4A-7F58",{"x_scale":"INFERENCE"})
fn("fn_be9a","0xBE9A","Threshold vs ECT (Rc4)","fuel","byte",True,False,ECT,1,"",0,"FACT","F8; compared with Rc4 at 7FCE",{"x_scale":"INFERENCE"})
fn("fn_d59e","0xD59E","Multiplier vs 0x0757 (0x031F)","fuel","byte",False,False,dict(x_name="byte 0x0757 (BP estimate?)",x_scale=1,x_unit=""),"1/128","×",3,"FACT","F9; 0x031F 0 at WOT, 128 otherwise (run); same shape as T4J1 fn_efe2",{"x_name":"INFERENCE"})
fn("ect_mult_0374","0xCB0C","ECT multiplier (0x0374, 0x0376)","fuel","word",True,False,ECT,"1/2048","×",3,"INFERENCE","F10; flat 2048; scale from the flat value",{"x_scale":"INFERENCE"})
fn("load_term_0374","0xC46E","Term vs Load (0x0374)","fuel","word",False,False,dict(x_name="Load (0x0312)",x_scale="1/32768",x_unit=""),1,"",0,"FACT","F10; scall 8620 then 0x0374",{"x_scale":"INFERENCE"})
fn("load_term_0376","0xC47E","Term vs Load (0x0376)","fuel","word",False,False,dict(x_name="Load (0x0312)",x_scale="1/32768",x_unit=""),1,"",0,"FACT","F10; scall 8620 then 0x0376",{"x_scale":"INFERENCE"})
fn("rpm_term_85d7","0xC432","Term vs RPM (0x85D7, 0xA7B4)","fuel","word",False,False,RPM,1,"",0,"FACT","F10; x [R74+95] / 0xEF at 85D7; also at A7B4 (-> 0x03DA)",{"x_scale":"INFERENCE"})
fn("ol_fuel_act","0xC570","Open-loop fuel multiplier vs ACT","fuel","byte",True,False,ACT,"1/64","× λ",3,"FACT","F11; multiplies the 0xC6D4 cell at 8A93; as T4J1 0xE00E / GUFB 0x9B48",{"x_scale":"INFERENCE","y_scale":"INFERENCE"})
fn("se_mult_ect","0xC5FA","Startup enrichment multiplier vs ECT (0x015A)","fuel","word",True,False,ECT,"1/256","×",3,"INFERENCE","F12; -> 0x015A at 8958, x Δλ at 8ACD-8AD7 (FACT); start value (read once at start) INFERENCE")
fn("se_step_ect","0xC4DE","Startup multiplier step interval vs ECT","fuel","byte",True,False,ECT,1,"",0,"INFERENCE","F12; compared with 0x0138 at 8963, then 0x015A +1 towards 256 (FACT); interval meaning INFERENCE")
fn("fuel_rpm_c57c","0xC57C","Fuel multiplier vs RPM (0xC57C)","fuel","word",False,False,RPM,"1/128","×",3,"INFERENCE","F13; flat 128; as T4J1 0xE01A")
fn("fuel_rpm_c594","0xC594","Fuel multiplier vs RPM (0xC594)","fuel","word",False,False,RPM,"1/128","×",3,"INFERENCE","F13; WOT only; -> R3C (8CE0-8CE8); as T4J1 0xE032")
fn("hego_vss","0xC628","HEGO bias multiplier vs speed","fuel","byte",False,False,dict(x_name="Vehicle speed (0x0257)",x_scale=1,x_unit=""),"1/128","×",3,"FACT","F14; x 0xC784 cell >> 7 -> 0x0304; 0x0257 follows VSS (run); as T4J1 0xE1E4",{"y_scale":"INFERENCE"})
fn("hego_ramp_mult","0xC0A8","HEGO multiplier vs bias / amplitude","fuel","byte",False,False,dict(x_name="R1C = 32 x R1E / amplitude",x_scale=1,x_unit=""),"1/128","×",3,"INFERENCE","F14; input built at 8E0C-8E22 (FACT); as T4J1 0xDB6E")
fn("crank_ect_c880","0xC880","Cranking term vs ECT (0xC880)","fuel","byte",True,False,ECT,1,"",0,"INFERENCE","F15; koeo/crank/cold only; as T4J1 0xE536")
fn("crank_pw","0xC4B2","Cranking pulse width vs ECT","fuel","word",True,False,ECT,1,"",0,"INFERENCE","F15; x the 0xC9E2 cell at 9039 -> 0x0372 (FACT); koeo/crank/cold only; as T4J1 crank_pw 0xDF1A")

# ---- tables
tb("tp_load","0xC1A4","TP-load (throttle air) table","air",False,1,"",0,"tpl_row","tpl_rpm","All. Cell<<8 to 0x0544 less the subtractor; row 9 read as the WOT reference (0x054A, 0x03C8)","FACT","T1; poke +20 moved 0x0544 61->81 (x256)",{"scale":"INFERENCE"})
tb("tp_load_sub","0xC208","TP-load subtractor table","air",False,1,"",0,"tpl_row","tpl_rpm","All. x [R6c+0x94] / 40, subtracted from the 0xC1A4 cell","INFERENCE","T1; poke +20 at part moved nothing")
tb("air_c26c","0xC26C","Air term table (0x0548)","air",False,1,"",0,"air_row","air_col","All. Cell<<8 to 0x0548","FACT","T2; poke +20 moved 0x0548 21760->25088",{"scale":"INFERENCE"})
tb("ol_lambda","0xC6D4","Open-loop fuel (λ)","fuel",False,"1/128","λ",3,"ol_load","ol_ect","Open loop. x the ACT multiplier 0xC570","INFERENCE","T3; shape as T4J1 0xE174 / GUFB ol_lambda; poke at part (closed loop) moved nothing")
tb("startup_enrichment","0xC684","Startup enrichment (Δλ)","fuel",False,"1/128","Δλ",3,"se_time","ol_ect","After start. Subtracted from λ (8AC6), x 0x015A","INFERENCE","T3; shape as T4J1 0xE124 / GUFB 0x9C40")
tb("hego_bias","0xC784","HEGO bias","fuel",True,1,"",0,"hego_load","hego_rpm","Closed loop (not WOT). x speed multiplier 0xC628 >> 7 -> 0x0304","INFERENCE","T4; order of use as T4J1 0xE230")
tb("hego_delay","0xC764","HEGO delay","fuel",False,1,"",0,"hego_load","hego_rpm","Closed loop (not WOT). To 0x0146","INFERENCE","T4; as T4J1 0xE210")
tb("hego_amplitude","0xC744","HEGO limit-cycle amplitude","fuel",False,1,"",0,"hego_load","hego_rpm","Running. Divides the ramp input (8E12); also read by spark-side code at 0x314B","INFERENCE","T4; as T4J1 0xE1F0")
tb("afterstart_temp","0xC9C9","After-start term vs temperature","fuel",False,1,"",0,"as_act","as_temp","All. x 0xC9B0 cell -> 0x0418","INFERENCE","T5; as T4J1 0xE6B3")
tb("afterstart_time","0xC9B0","After-start weight (0x0418)","fuel",False,1,"",0,"as_load","as_time","All. x 0xC9C9 cell -> 0x0418","INFERENCE","T5; as T4J1 0xE69A")
tb("crank_mult","0xC9E2","Cranking multiplier","fuel",False,"1/64","×",3,"cr_row","cr_col","Crank. x cranking pulse width 0xC4B2","INFERENCE","T6; as T4J1 crank_act 0xE6CC (axes swapped)")
for id,a,w in [("b835_d026","0xD026","All"),("b835_d058","0xD058","All"),("b835_d0bc","0xD0BC","All"),("b835_d08a","0xD08A","Part load and decel (alternate of 0xD026)"),("b853_bee0","0xBEE0","All. Stored to 0x0706 via [R40++]"),("b853_bf44","0xBF44","All. Stored to 0x0706 via [R40++]")]:
    tb(id,a,f"TP-scheduled table {a} (0x0706 set)","air",False,1,"",0,"b835_load","b835_tp",w+"; read back by 0x94B8","INFERENCE","T7; 5 rows from the 50-byte spacing; role not traced")
open("../def-2.toml","w").write("\n".join(out)+"\n")
