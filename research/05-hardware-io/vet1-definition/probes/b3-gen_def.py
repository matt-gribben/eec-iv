import sys
T="trace-3.md"
out=[]
def q(s): return '"'+s.replace('"','\\"')+'"'
def val(v):
    if isinstance(v,bool): return 'true' if v else 'false'
    if isinstance(v,(int,float)): return str(v)
    if isinstance(v,list): return '['+', '.join(val(x) for x in v)+']'
    if isinstance(v,dict): return '{ '+', '.join(f'{k} = {val(x)}' for k,x in v.items())+' }'
    return q(v)
def ent(kind,id,**kw):
    out.append(f'[{kind}.{id}]')
    w=max(len(k) for k in kw)
    for k,v in kw.items():
        if v is None: continue
        out.append(f'{k.ljust(w)} = {val(v)}')
    out.append('')
RPM=dict(x_name="RPM (Ra4)",x_scale=0.25,x_unit="rpm")
LOAD=dict(x_name="Load (0x0312)",x_scale="1/32768",x_unit="Load")
ECT=dict(x_name="ECT (Ra7)",x_scale=2,x_unit="°F")
ACT=dict(x_name="ACT (Ra8)",x_scale=2,x_unit="°F")
ECTL=dict(x_name="ECT latched at start (Ra6)",x_scale=2,x_unit="°F")
def fn(id,addr,name,group,width,xs,ys,X,ysc,yu,yd,note,label,sec,rets,fl=None,**extra):
    d=dict(addr=addr,name=name,group=group,width=width,x_signed=xs,y_signed=ys)
    d.update(X); d.update(y_scale=ysc,y_unit=yu,y_decimals=yd); d.update(extra)
    d.update(note=note,label=label)
    if fl: d['field_labels']=fl
    d['src']=f"vet1/{T} section {sec}; return {rets}"
    ent('function',id,**d)
def tb(id,addr,name,group,scale,unit,dec,rows,cols,used,note,label,sec,rets,fl=None):
    d=dict(addr=addr,name=name,group=group,signed=False,scale=scale,unit=unit,decimals=dec,rows=rows,cols=cols,used_when=used,note=note,label=label)
    if fl: d['field_labels']=fl
    d['src']=f"vet1/{T} section {sec}; return {rets}"
    ent('table',id,**d)
def ax(id,name,unit,values,src,source=None):
    ent('axis',id,name=name,unit=unit,values=values,source=source,label="INFERENCE",src=f"{src}; vet1/{T} section 0")
N={"name":"INFERENCE"}
NX={"name":"INFERENCE","x_scale":"INFERENCE"}
out.append('# VET1 (50a1cbf8) batch 3 "idle-air-and-other": 49 census rows. Evidence: vet1/trace-3.md.')
out.append('')
# axes
ax("ect10_c7a4","ECT (0xC7A4 columns)","°F",[-20,10,40,70,90,110,130,160,190,220],"C7A4 breakpoints ECT -10 -> 0, 35 -> 3, 65 -> 6, 110 -> 9 (x16), 2 °F per count","function.ect_col10")
ax("load8_cb4e","Load (0xCB4E rows)","Load",[0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8],"CB4E breakpoints 3277 -> 0, 26214 -> 7 (8.8), Load 1/32768","function.load_row8_a")
ax("rc0_8","Rc0 (0xC01A rows)","counts",[0,3,6,15,25,35,60,255],"C01A (not in this batch) breakpoints Rc0 0 -> 0, 6 -> 2, 15 -> 3, 35 -> 5, 60 -> 6, 255 -> 7 (x16 at 0x9779)")
ax("rpm10_c054","RPM (0xC054 columns)","rpm",[750,1000,1250,1500,2000,2500,3000,3500,4000,4500],"C054 breakpoints Ra4 3000 -> 0, 6000 -> 3, 18000 -> 9 (8.8, used as 4.4 after shrw 4)","function.rpm_col10")
ax("load8_c818","Load (0xC818 rows)","Load",[0.1,0.15,0.2,0.3,0.4,0.5,0.6,0.7],"C818 breakpoints 3277 -> 0, 6554 -> 2, 22938 -> 7 (4.4)","function.load_row8_44")
ax("ect7_cd16","ECT (0xCD16 columns)","°F",[-20,16,26,63,100,135,170],"CD16 (not in this batch) breakpoints ECT -10 -> 0, 8 -> 1, 13 -> 2, 50 -> 4, 85 -> 6 (x16 at 0xA2CA)")
ax("r13d_6","Byte 0x013D (0xCD02 rows)","counts",[0,5,10,35,60,255],"CD02 (not in this batch) breakpoints 0 -> 0, 10 -> 2, 60 -> 4, 255 -> 5; input [R6a+bd] = 0x013D at 0xA2CD")
ax("isc_flow10","Idle-air demand 0x0316 (0xCD44 columns)","counts",[0,66,524,1147,1905,2560,3359,6144,7987,9830],"CD44 breakpoints, one per column","function.isc_col_0316")
ax("w03da_6","Word 0x03DA (0xCD24 rows)","counts",[6554,8192,9830,13107,16384,32768],"CD24 breakpoints 6554 -> 0, 9830 -> 2, 16384 -> 4, 32768 -> 5","function.isc_row_03da")
# tables
tb("table_03e6","0xCB96","Load x ECT table (to 0x03E6)","air",1,"counts",0,"load8_cb4e","ect10_c7a4","When R16 >= [0x023A] (0x9747); else 0xCBE6","8 x 10 (0x50 to 0xCBE6). Cell x [Rf4+5f] >> 2 to 0x03E6 (0x9766-0x976E), read at 0x6DF0. A/B: all cells 200 moved 0x03E6 142 -> 200. Same place as T4J1 table.table_05ae.","FACT",1,"0x9766",N)
tb("table_03e6_alt","0xCBE6","Load x ECT table (to 0x03E6), alternate","air",1,"counts",0,"load8_cb4e","ect10_c7a4","When R16 < [0x023A] (0x9747); read off idle in the census","8 x 10. Same call 0x9763 as 0xCB96.","FACT",1,"0x9766",N)
tb("table_04f6","0xCC36","Rc0 x ECT table (to 0x04F6)","air",1,"counts",0,"rc0_8","ect10_c7a4","When R16 >= [0x023A] (0x9747); else 0xCC86","8 x 10. Rows 0xC01A(Rc0) x 16, columns ECT. Cell x the 0xA110 x Rb4 term to 0x04F6 (0x978B-0x97A2), read at 0x6E0E. A/B: all cells 20 moved 0x04F6 273 -> 910. Same place as T4J1 table.isc_multiplier, but cells are 6-9, not 64.","FACT",1,"0x978B",N)
tb("table_04f6_alt","0xCC86","Rc0 x ECT table (to 0x04F6), alternate","air",1,"counts",0,"rc0_8","ect10_c7a4","When R16 < [0x023A] (0x9747); read off idle in the census","8 x 10. Same call 0x9788 as 0xCC36.","FACT",1,"0x978B",N)
tb("table_04f0","0xC7C8","Load x ECT table (to 0x04F0)","air",1,"counts",0,"load8_cb4e","ect10_c7a4","Running","8 x 10 (to 0xC818). Cell x [Rf4+60] x 0xC7B0 (RPM, flat 0.5), returned in R14:R16 by 0x97A7; R16 stored to 0x04F0 at 0x971A. Same place as T4J1 table.table_05a0. A/B not confirmed (0x04F0 not read).","FACT",1,"0x97CC",N)
tb("table_98be","0xC830","Load x RPM table at 0x98BE","air",1,"counts",0,"load8_c818","rpm10_c054","Running, when R26.6 is clear and the 0x9886 tests pass","8 x 10 (4.4 lookup). Cell to R3e, then x [Rf4+6e] + [Rf4+6c], clamped 0..0x2D00, << 2, compared with [Rf4+74] (0x98BE-0x98E4). Use not traced yet. Same place as T4J1 table.table_9810. A/B not confirmed (destination not read).","INFERENCE",3,"0x98BE")
tb("isc_air_crank","0xCE6E","Idle-air base vs ECT and byte 0x013D, crank","air",1,"counts",0,"r13d_6","ect7_cd16","When R18.1 (0xA2DE), KOEO/crank/cold","6 x 7 (0xCE6E + 42 = 0xCE98). Cell x 0xCDBC(R1a) >> 2 to R20 (0xA301), the idle-air demand that becomes 0x0316. Same place as T4J1 table.table_a236.","FACT",6,"0xA2E9",N)
tb("isc_air_run","0xCE98","Idle-air base vs ECT and byte 0x013D, run","air",1,"counts",0,"r13d_6","ect7_cd16","When R18.1 is clear (0xA2DE), running","6 x 7. Cell x 0xCDAA(R1a) >> 2 to R20 (0xA301). A/B: all cells 200 moved 0x0316 3873 -> 13324 and Rb2 21760 -> 32640.","FACT",6,"0xA2FA",N)
tb("isc_duty","0xCEC2","Idle-air valve duty vs demand (ISC transfer)","air","1/256","duty",2,"w03da_6","isc_flow10","Running","6 x 10 (to 0xCEFE). Cell x [Rf4+a2] + [Rf4+a4], clamped to 0x8000, to Rb2 (0xA7EA-0xA805), read at 0x468B, 0x4D22, 0x4D29. A/B: all cells 128 moved Rb2 21760 -> 16384 (Rb2 = cell x 128). Rb2 is also loaded by 0xCDEA at crank. Duty 0x8000 = 100% is INFERENCE.","FACT",9,"0xA7EA",{"name":"INFERENCE","unit":"INFERENCE","scale":"INFERENCE"})
# functions
fn("thermistor","0xC0E0","ECT / ACT thermistor","sensor","byte",False,True,dict(x_name="Sensor input",x_scale=4,x_unit="A/D counts"),2,"°F",0,"Same bytes as GUFB and T4J1 function.thermistor. Input byte 0x0031 (A/D / 4); Ra7 = 97 at ad8 130 and Ra8 = 41 at ad9 560 by run.","FACT","0","0x7BD3, 0x7C08",None,role="thermistor.curve",axes="through_input_network",y_si="degF",reference=[[255,236],[232,236],[224,251],[209,10],[184,23],[73,67],[37,90],[20,111],[13,127],[0,127]])
fn("adapt_row_load","0xBFA8","Adaptive cell row vs Load","fuel","word",False,False,LOAD,"1/256","row",2,"Inline input 0x0312. Y + 0x80 to byte 0x0237 (0x92FD). As T4J1 function.adapt_row_load (0xDA8C).","FACT","0","0x92EF, 0x95BD",NX)
fn("adapt_col_rpm","0xBFC8","Adaptive cell column vs RPM","fuel","word",False,False,RPM,"1/256","column",2,"Inline input Ra4. Y + 0x80 to byte 0x0236 (0x9319), read at 0x9447. As T4J1 function.adapt_col_rpm (0xDAAC).","FACT","0","0x930B, 0x95B3",N)
fn("ect_term_04f8","0xCB6E","ECT term (to 0x04F8)","air","word",True,False,ECT,1,"counts",0,"Input R1a = ldsbw Ra7 (0x971E). Flat 0. R18 x Y, high word to 0x04F8 (0x9728-0x972B), read at 0x6D9A/0x6DAB.","FACT",1,"0x9728",NX)
fn("load_row8_a","0xCB4E","Load row normaliser (8 rows)","air","word",False,False,LOAD,"1/256","row",2,"Rows of 0xCB96/0xCBE6/0xCC36 group (0x9741) and of 0xC7C8 (0x97BB). As T4J1 function.load_row8_a.","FACT",1,"0x9741, 0x97BB",{"x_scale":"INFERENCE"})
fn("ect_col10","0xC7A4","ECT column normaliser (10 columns)","air","byte",True,False,ECT,"1/16","column",2,"Y << 4 to R9e, the column of 0xCB96, 0xCBE6, 0xCC36, 0xCC86 and 0xC7C8. As T4J1 function.ect_col10.","FACT",1,"0x97AE",{"x_scale":"INFERENCE"})
fn("rpm_mult_04f0","0xC7B0","RPM multiplier on the 0x04F0 term","air","word",False,False,RPM,"1/32768","×",3,"Flat 16384 (0.5). Multiplies the 0xC7C8 term (0x97DB). As T4J1 function.rpm_mult_05a0.","INFERENCE",1,"0x97D8")
fn("cold_ect_step","0xC4A6","ECT step term (0 above 20 °F, -30 at or below 0 °F)","air","byte",True,True,ECT,1,"counts",0,"ldsbw to R42 (0x9861). As T4J1 function.cold_ect_step (0xDF0E).","INFERENCE",2,"0x9861")
fn("rpm_col10","0xC054","RPM column normaliser (10 columns)","air","word",False,False,RPM,"1/256","column",2,"Y >> 4 to R30, the 4.4 column of 0xC830. As T4J1 function.rpm_col10.","FACT",3,"0x98A3")
fn("load_row8_44","0xC818","Load row normaliser for 0xC830 (8 rows, 4.4)","air","word",False,False,LOAD,"1/16","row",2,"Row of 0xC830. As T4J1 function.load_row8_44.","FACT",3,"0x98B0",{"x_scale":"INFERENCE"})
fn("start_ect_022e","0xBEA8","Start-ECT term (to 0x022E)","spark","byte",True,False,ECTL,1,"counts",0,"Run only when [Rfa+6] bit 0 (0x9AAC). Y to 0x022E (0x9ACC); when Rdc.7, [0x022E] x 4 is compared with word 0x022C (0x9AD9-0x9AE0). Use not traced yet.","INFERENCE",4,"0x9ACC",{"x_scale":"INFERENCE"})
fn("bp_factor","0xD66A","BP factor vs BP (0x0757)","air","byte",False,False,dict(x_name="BP (0x0757)",x_scale="1/8",x_unit="inHg"),1,"counts",0,"Y to R41, Y << 7 to R40, the divisor of the 0xD674 term (0x9DE8-0x9E03); the result goes to R40 (0x0040), read in spark code 0x2BBC. 0x0757 held 224 in every run (VET1 has no BP input). As T4J1 function.bp_factor (0xF0AE).","INFERENCE",5,"0x9DE8",{"x_scale":"INFERENCE"})
fn("air_term_9df7","0xD674","Airflow term at 0x9DF7","air","word",False,False,dict(x_name="Airflow (0x0098)",x_scale=1,x_unit="counts"),1,"counts",0,"Flat 0. As T4J1 function.air_adder_9d5f.","FACT",5,"0x9DF7",N)
fn("start_ect_rb2","0xCDEA","Start-ECT idle-air duty (to Rb2)","air","byte",True,False,ECTL,"1/128","duty",2,"KOEO/crank/cold. Y << 8 to Rb2 (0xA09F-0xA0B0), the ISC duty word that 0xCEC2 writes when running. Flat 127. As T4J1 function.start_ect_rbe.","INFERENCE",7,"0xA09F",{"x_scale":"INFERENCE"})
fn("ect_adder_r40","0xBFE4","ECT adder (R40 sum at 0xA136)","air","byte",True,False,ECT,1,"counts",0,"First term of the R40 sum (0xA136); the sum is clamped by [Rfa+5a]. A/B: Y 100 moved 0x0316 3873 -> 4240 and Rb2 21760 -> 22144. As T4J1 function.ect_adder_r40.","FACT",8,"0xA136",NX)
fn("act_adder_r40","0xBFF4","ACT adder (R40 sum at 0xA140)","air","byte",True,False,ACT,1,"counts",0,"Added to R40 (0xA140). As T4J1 function.act_adder_r40.","FACT",8,"0xA140",NX)
fn("adder_041f","0xD6FC","Adder vs byte 0x041F (R40 sum at 0xA150)","air","byte",False,False,dict(x_name="Byte 0x041F",x_scale=1,x_unit="counts"),1,"counts",0,"Added to R40 when Re4.2 (0xA150). 0x041F read 0 in every run. As T4J1 function.adder_0145.","FACT",8,"0xA150",N)
fn("start_ect_adder_r40","0xCD6C","Start-ECT adder (R40 sum at 0xA189)","air","byte",True,False,ECTL,1,"counts",0,"Added to R40 when Rc0 < [Rf6+b0] (0xA17B). As T4J1 function.start_ect_adder_r40.","FACT",8,"0xA189",NX)
fn("isc_mult_crank","0xCDBC","Idle-air table multiplier vs R1a, crank","air","byte",False,False,dict(x_name="R1a (0xA2B2)",x_scale=1,x_unit="counts"),"1/128","×",3,"Multiplies the 0xCE6E cell (>> 2 at 0xA305). R1a = R40 >> 1, clamped to 255 (0xA2B2-0xA2BD); its source not traced yet. As T4J1 function.curve_a1fc.","INFERENCE",6,"0xA2F0")
fn("isc_mult_run","0xCDAA","Idle-air table multiplier vs R1a, run","air","byte",False,False,dict(x_name="R1a (0xA2B2)",x_scale=1,x_unit="counts"),"1/128","×",3,"Multiplies the 0xCE98 cell (>> 2 at 0xA305).","INFERENCE",6,"0xA301")
fn("rpm_act_isc","0xCDF6","RPM factor on the ACT idle-air term","air","word",False,False,RPM,"1/1024","×",3,"Y to R30, × the 0xCE0E output >> 7, added to R20 (0xA315-0xA325).","INFERENCE",6,"0xA315")
fn("act_isc_term","0xCE0E","ACT idle-air term","air","byte",True,False,ACT,1,"counts",0,"× the 0xCDF6 output >> 7, added to R20 (0xA31F-0xA325).","FACT",6,"0xA31F",NX)
fn("decel_0152","0xCDCE","Decel term vs word 0x0152","air","word",False,False,dict(x_name="Word 0x0152",x_scale=1,x_unit="counts"),1,"counts",0,"Subtracted from word 0x0152 (R6a+d2) into R1c, floored at 0 (0xA45B-0xA46E). As T4J1 function.decel_0152.","FACT",10,"0xA45B",N)
fn("rpm_err_term","0xCEFE","Term vs RPM above R40","air","word",False,False,dict(x_name="RPM above R40 (R14)",x_scale=0.25,x_unit="rpm"),1,"counts",0,"Input R14 = Ra4 - R40 (7118 at 2500 rpm, so R40 = 2880). × 0xCF1A >> 7, clamped to 0x1FD7 (0xA4A3-0xA4AF). As T4J1 function.rpm_err_term.","FACT",10,"0xA499",NX)
fn("vss_mult","0xCF1A","VSS multiplier on the 0xCEFE term","air","byte",False,False,dict(x_name="VSS (0x0257)",x_scale=1,x_unit="counts"),"1/128","×",3,"0x0257 read 99 at hsi5 110 Hz. As T4J1 function.vss_mult.","FACT",10,"0xA4A3",{"name":"INFERENCE","y_scale":"INFERENCE"})
fn("rpm_err_adder","0xC8BC","Adder vs RPM above R40 (to R1c)","air","word",False,False,dict(x_name="RPM above R40 (R14)",x_scale=0.25,x_unit="rpm"),1,"counts",0,"Y + R3e to R1c, capped by the 0xCEFE term (0xA4C3-0xA4CC). As T4J1 function.rpm_err_adder.","FACT",10,"0xA4C3",NX)
fn("limit_0152","0xCE1A","Limit on R1c (to 0x0152)","air","word",False,False,dict(x_name="R3c",x_scale=1,x_unit="counts"),1,"counts",0,"min(R1c, Y) to word 0x0152 (0xA52C-0xA534); 0x0152 read 3636 at part load. As T4J1 function.limit_0152.","FACT",10,"0xA52C",N)
fn("isc_term_0478","0xCD92","Idle-air term vs word 0x014C (to 0x0478)","air","word",True,True,dict(x_name="Word 0x014C",x_scale=1,x_unit="counts"),1,"counts",0,"Flat 0. Y to 0x0478 and R42, added to R20 (0xA747-0xA764).","FACT",11,"0xA747",N)
fn("isc_term_047a","0xCD7A","Idle-air term vs 0x0476 - 0x014C (to 0x047A)","air","word",True,True,dict(x_name="Word 0x0476 - word 0x014C",x_scale=1,x_unit="counts"),1,"counts",0,"Flat 0. Y to 0x047A, added with 0xCD92's to R20, clamped 0..0x7FFF (0xA75D-0xA776).","FACT",11,"0xA75D",N)
fn("isc_bp_term","0xCE66","Idle-air term vs BP (0x0757)","air","byte",False,False,dict(x_name="BP (0x0757)",x_scale="1/8",x_unit="inHg"),16,"counts",0,"Flat 0. Y << 4 subtracted from R20 (0xA787-0xA78A); the result, less [Rf6+82], scaled by 0xA809 and capped by [Rf6+84], goes to 0x0316 (0xA7A9).","FACT",11,"0xA787",NX)
fn("isc_col_0316","0xCD44","Idle-air demand column normaliser for 0xCEC2","air","word",False,False,dict(x_name="Idle-air demand (0x0316)",x_scale=1,x_unit="counts"),"1/256","column",2,"Column of 0xCEC2 (0xA7D2). 0x0316 read 3838 at idle and moved with the 0xCE98 and 0xBFE4 pokes.","FACT",9,"0xA7D2",N)
fn("isc_row_03da","0xCD24","Word 0x03DA row normaliser for 0xCEC2","air","word",False,False,dict(x_name="Word 0x03DA",x_scale=1,x_unit="counts"),"1/256","row",2,"Row of 0xCEC2 (0xA7DC). 0x03DA read 5188 at idle MAF 110, 8250 at MAF 160 and 4995 at part load.","FACT",9,"0xA7DC",N)
fn("air_term_0410","0xDA9A","Airflow term (to 0x0410)","air","word",False,False,dict(x_name="Airflow (0x0098)",x_scale=1,x_unit="counts"),1,"counts",0,"Y << 5 + airflow is the divisor of airflow / 2; result to 0x0410 (0xA942-0xA958).","FACT",12,"0xA942",N)
fn("act_d71e","0xD71E","ACT term at 0xAAAE","air","word",True,False,ACT,1,"counts",0,"Input R42 = ACT (41 recorded). Flat 40960. Compared with words 0x0324/0x0326 (0xAAB6-0xAABF). As T4J1 function.act_f192.","INFERENCE",12,"0xAAAE",{"x_scale":"INFERENCE"})
fn("rpm_thresh_0134","0xD10E","RPM threshold vs byte 0x0134 (R24.1)","air","byte",False,False,dict(x_name="Byte 0x0134",x_scale=1,x_unit="counts"),8,"rpm",0,"Y << 5 + [Rf6+32] is compared with Ra4; R24.1 set when RPM is below it, hysteresis [Rf6+34] (0xAF30-0xAF45).","FACT",13,"0xAF30",{"name":"INFERENCE"})
fn("load_thresh_e9","0xCFDA","Load threshold vs RPM (Re9.7)","air","word",False,False,RPM,"1/32768","Load",3,"Flat 0. Compared with Load 0x0312 (0xAFD7); sets Re9.7.","FACT",13,"0xAFD7",{"name":"INFERENCE","y_scale":"INFERENCE"})
fn("thresh_0314_ect","0xC4EC","Threshold on word 0x0314 vs ECT (Re4.7)","air","word",True,False,ECT,1,"counts",0,"Input R3c = ldsbw Ra7 (0xB006). Compared with word 0x0314 (0xB010); Re4.7, hysteresis [Rf4+40].","FACT",13,"0xB010",NX)
fn("thresh_0314_rpm","0xC508","Threshold on word 0x0314 vs RPM (Rdd.6)","air","word",False,False,RPM,1,"counts",0,"Compared with word 0x0314 (0xB02F); Rdd.6, hysteresis [Rf4+40].","FACT",13,"0xB02F",N)
fn("load_thresh_dd5","0xC524","Load threshold vs RPM (Rdd.5)","air","word",False,False,RPM,"1/32768","Load",3,"Flat 0. Compared with Load 0x0312 (0xB05A); Rdd.5, hysteresis [Rf4+46].","FACT",13,"0xB05A",{"name":"INFERENCE","y_scale":"INFERENCE"})
fn("curve_b529","0xD791","Curve at 0xB529 (input R1c)","air","byte",False,False,dict(x_name="R1c",x_scale=1,x_unit="counts"),1,"counts",0,"Flat 1. Y to R17 (0xB529). Use not traced yet.","FACT",14,"0xB529",N)
open(sys.argv[1],'w').write('\n'.join(out))
