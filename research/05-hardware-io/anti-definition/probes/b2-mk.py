# Writes def-2.toml (ANTI batch 2) from compact rows.
import json,sys
S=sys.argv[1]; T='anti-definition/trace-2.md'
out=["# ANTI (GHAJ0) census batch 2 \"fuel-and-transient\": 46 lookups. Evidence: "+T+".",""]
def q(v):
    if isinstance(v,str): return json.dumps(v,ensure_ascii=False)
    if isinstance(v,bool): return 'true' if v else 'false'
    if isinstance(v,dict): return '{ '+', '.join(f'{k} = {q(x)}' for k,x in v.items())+' }'
    if isinstance(v,list): return '['+', '.join(q(x) for x in v)+']'
    return str(v)
def ent(kind,id,**kv):
    out.append(f'[{kind}.{id}]')
    w=max(len(k) for k in kv)
    for k,v in kv.items(): out.append(f'{k.ljust(max(w,10))} = {q(v)}')
    out.append('')
def ax(id,name,unit,values,src,label='INFERENCE',source=None):
    d=dict(name=name,unit=unit,values=values)
    if source: d['source']=source
    d.update(label=label,src=T+' '+src); ent('axis',id,**d)
def fn(id,addr,name,group,width,xs,ys,xn,xsc,xu,ysc,yu,yd,label,src,fl=None,**extra):
    d=dict(addr=addr,name=name,group=group,width=width,x_signed=xs,y_signed=ys,x_name=xn,x_scale=xsc,x_unit=xu,y_scale=ysc,y_unit=yu,y_decimals=yd)
    d.update(extra); d['label']=label
    if fl: d['field_labels']=fl
    d['src']=T+' '+src; ent('function',id,**d)
def tb(id,addr,name,group,rows,cols,used,label,src,scale=1,unit='',dec=0,fl=None):
    d=dict(addr=addr,name=name,group=group,signed=False,scale=scale,unit=unit,decimals=dec,rows=rows,cols=cols,used_when=used,label=label)
    if fl: d['field_labels']=fl
    d['src']=T+' '+src; ent('table',id,**d)
ECT=('ECT (0x00A7)',2,'°F'); ACT=('ACT (0x00A8)',2,'°F'); RPM=('RPM (0x00A4)',0.25,'rpm')
TPI=('TP above closed (0x0090)','1/64','A/D counts')
XL={'x_scale':'INFERENCE'}
# ---- axes
ax('boost_tp10','TP above closed','A/D counts',[0,50,100,150,200,250,350,450,575,700],'B1 (0xC294 breakpoints / 64)',source='function.boost_tp_row')
ax('boost_rpm11','RPM','rpm',[750,1162,1575,1988,2400,3050,3700,4350,5000,5700,6700],'B1 (column 0x0530 from 0xD6CC on RPM x 4 at 0x247E; breakpoints x 0.25, columns between breakpoints interpolated)')
ax('boost_acc9','Boost-time accumulator (0x02DC)','',[0,8192,16384,24576,32768,40960,49152,57344,65536],'B5 (row = 0x02DC >> 5, /256 at 0x7CA5; 9 rows: 0xC71F - 0xC6BC = 99 = 9 x 11)',label='FACT')
ax('tpl_rpm10','RPM','rpm',[750,1138,1525,1912,2300,3200,4100,5000,5700,6700],'A1 (0xC2D0 breakpoints x 0.25)',source='function.tpl_rpm_scale')
ax('tpl_row10','TP above closed','A/D counts',[0,50,100,150,200,250,350,450,575,700],'A1 (0xC274 breakpoints / 64)',source='function.tpl_row_scale')
ax('air_col11','Air term (0x00B0)','',[0,3277,6554,9830,13107,16384,19661,22938,26214,29491,32768],'A2 (0xC300: 0..32768 to columns 0..10)',source='function.air_col_scale')
ax('air_row9','Air term (0x054E)','',[0,4096,8192,12288,16384,20480,24576,28672,32768],'A2 (0xC2EC: 0..32768 to rows 0..8)',source='function.air_row_scale')
ax('as_temp5','ECT/ACT blend','°F',[170,200,230,242,254],'A3 (0xCE3E breakpoints x 2)',source='function.as_temp_scale')
ax('as_act5','Byte 0x0417','°F',[170,200,230,242,254],'A3 (0xCE3E breakpoints x 2; 0x0417 not traced, ACT-copy shape as VET1 0x041D)',source='function.as_temp_scale')
ax('as_time5','After-start input (0x0141)','',[30,60,90,172.5,255],'A3 (0xCE72)',source='function.as_time_scale')
ax('as_load5','After-start input (0x0098)','',[5120,10240,20480,26560,32640],'A3 (0xCE5A)',source='function.as_load_scale')
ax('cr_col8','Crank column index (0x030F via 0xCE8A)','',[0,1,2,3,4,5,6,7],'A4 (8-byte rows; 0xCE8A gives columns 0..4 for 0x030F 0, 5, 10, 15, 255; columns 5-7 not reached)',label='FACT')
ax('cr_row5','ACT','°F',[-40,0,100,150,200],'A4 (0xCEB2 breakpoints x 2)',source='function.cr_row_scale')
# ---- boost control (0x7915-0x7DA8)
fn('map_freq','0xD2D2','Boost sensor transfer (HSI2 frequency)','sensor','word',False,False,'HSI2 frequency (0x065B9AAB / period)','1/256','Hz',1,'counts',0,'FACT','B2; 0x7EA2-0x7EB4 -> 0x02F8; poke Y/2 moved 0x02F8 2570->1285 (ab.out); HSI2 100/140/180/220 Hz gave 0x02F8 2570/11024/22305/30980 (ab2.out), matching X = Hz x 256',fl={'name':'INFERENCE'},note='Below 115 Hz (X 29412) the output sits on the floor 2570. Unit of Y not traced.')
fn('boost_meas','0xC5C4','Boost to controller units (0x02F0)','air','word',False,False,'Boost (0x02F8, or filtered 0x041C)',1,'counts',1,'counts',0,'FACT','B2; input R3C at 0x7D78, result stored 0x02F0 at 0x7935; follows the 0xD2D2 poke (3294->1644)',fl={'name':'INFERENCE'})
fn('boost_tp_row','0xC294','TP to row (boost tables)','air','word',False,False,*TPI,'1/256','row',2,'FACT','B1; 0x79B1 and 0x7AD5, rows of 0xC5E0 and 0xC64E',fl={'name':'INFERENCE'})
fn('boost_tgt_ect','0xC504','Boost target multiplier vs ECT','air','byte',True,False,*ECT,'1/128','×',3,'FACT','B1; << 8 at 0x79D6, product -> 0x02E4',fl={'x_scale':'INFERENCE','name':'INFERENCE'})
fn('boost_tgt_act','0xC512','Boost target multiplier vs ACT','air','byte',True,False,*ACT,'1/128','×',3,'FACT','B1; << 8 x ECT term at 0x79E3-0x79E6 -> 0x02E4',fl={'x_scale':'INFERENCE','name':'INFERENCE'})
fn('boost_tgt_bp','0xC52A','Boost target multiplier vs BP (0x0757)','air','byte',False,False,'BP (0x0757)',1,'counts','1/128','×',3,'FACT','B1; << 8 x at 0x7A0C; flat 128',fl={'x_name':'INFERENCE','name':'INFERENCE'})
fn('boost_int_tp','0xC782','TP threshold vs RPM (boost integral limits)','air','word',False,False,*RPM,1,'counts',0,'FACT','B3; compared with TP 0x0090 at 0x7A7A: picks limits [Rf2+336]/[Rf2+334] or [Rf2+332]/[Rf2+330] of the integral 0x02E2',fl={'x_scale':'INFERENCE','name':'INFERENCE'})
fn('boost_duty_act','0xC51E','Wastegate duty multiplier vs ACT','air','byte',True,False,*ACT,'1/128','×',3,'INFERENCE','B3; x the 0xC64E cell at 0x7B12-0x7B15, then + PI term -> duty 0x02E0 (FACT listing); wastegate role INFERENCE',fl=XL)
fn('boost_acc_decay','0xC53C','Boost-time accumulator decay vs boost','air','word',False,False,'Boost (0x02F0)',1,'counts',1,'counts',0,'FACT','B5; divisor at 0x7C8C of the decrement of 0x02DC; flat 32; poke 32->64 at boost moved nothing (accumulator path not active on the bench)',fl={'name':'INFERENCE'})
# ---- TP-load / air (VET1 shape)
fn('tpl_rpm_scale','0xC2D0','RPM to column (TP-load tables)','air','word',False,False,*RPM,'1/256','column',2,'FACT','A1; 0x81B7 and 0x8665; as VET1 tpl_rpm_scale 0xC160',fl=XL)
fn('tpl_row_scale','0xC274','TP to row (TP-load tables)','air','word',False,False,*TPI,'1/256','row',2,'FACT','A1; 0x81C4; as VET1 tpl_row_scale 0xC124')
fn('air_col_scale','0xC300','0x00B0 to column (0xC3DC)','air','word',False,False,'0x00B0',1,'','1/256','column',2,'FACT','A2; 0x8207; as VET1 air_col_scale 0xC190 (0x00B2 there)')
fn('air_row_scale','0xC2EC','0x054E to row (0xC3DC)','air','word',False,False,'0x054E',1,'','1/256','row',2,'FACT','A2; 0x8211; as VET1 air_row_scale 0xC17C')
fn('air_act_mult','0xC2B4','Air-charge multiplier vs ACT','air','word',True,False,*ACT,'1/32768','×',3,'INFERENCE','F1; input Ra8 through R18/R30/R42 (FACT, 0x35A7, 0x85FC, 0x8692); role as VET1 air_act_mult 0xC144',fl=None)
fn('wot_tp_rpm','0xC892','TP threshold vs RPM (R94.0)','fuel','word',False,False,*RPM,'1/64','A/D counts',0,'FACT','F2; compared with TP 0x0090 at 0x85B0, sets R94.0; flat 65535 (never set)',fl=XL)
fn('fuel_ect_03d0','0xD068','Multiplier vs ECT (0x03D0)','fuel','byte',True,False,*ECT,'1/128','×',3,'FACT','F3; x R14 >> 7 -> 0x03D0 at 0x86C1-0x86CF; flat 128; as VET1 fn_cb28 (0x03C8 there)',fl=XL)
fn('load_thresh_2c','0xD302','Load threshold vs RPM (R2C.1)','fuel','word',False,False,*RPM,1,'counts',0,'FACT','F4; compared with load 0x031C at 0x8055',fl=XL)
# ---- crank/run thresholds, sensors
fn('crank_run_rpm','0xDAAA','Crank-to-run RPM vs ECT','fuel','word',True,False,*ECT,0.25,'rpm',0,'INFERENCE','F5; -> 0x03F6, compared with RPM x 4 at 0x80D3 (FACT); flat 1100 (275 rpm); as VET1 crank_run_rpm 0xD74E',fl=XL)
fn('run_rpm_ect_812f','0xDAC2','RPM threshold vs ECT (0x812F)','fuel','word',True,False,*ECT,0.25,'rpm',0,'INFERENCE','F5; compared with RPM x 4 at 0x812F, then with [Rfa+16] hysteresis (FACT); flat 1200 (300 rpm); role not traced',fl=XL)
fn('maf','0xC020','MAF transfer','sensor','word',False,False,'MAF signal','1/4096','V',0.3168,'kg/h',1,'FACT','F6; edis-native/GHAJ0-ANTI.md s6 (Rf0+0x20, inline search at 0x8B8B)',fl={'y_scale':'INFERENCE','y_unit':'INFERENCE','x_scale':'INFERENCE'},role='maf.curve',axes='as_role',reference=[[65535,2951],[20480,2951],[18432,2104],[17408,1821],[15565,1357],[14746,1175],[13926,1025],[13107,892],[12288,763],[11469,649],[10650,553],[9830,468],[9011,392],[8602,358],[8192,321],[7782,290],[6963,235],[6554,210],[6144,187],[5734,163],[5325,144],[4915,128],[4096,98],[3277,70],[2458,49],[1229,26],[410,21],[0,0]])
fn('thermistor','0xC1B0','ECT / ACT thermistor','sensor','byte',False,True,'Sensor input',4,'A/D counts',2,'°F',0,'FACT','F7; returns 0x841D (ECT) and 0x8452 (ACT), input byte 0x0031; edis-native/GHAJ0-ANTI.md s6',role='thermistor.curve',axes='through_input_network',y_si='degF',reference=[[255,236],[232,236],[224,251],[209,10],[184,23],[73,67],[37,90],[20,111],[13,127],[0,127]],note='Same bytes as GUFB, T4J1 and VET1 function.thermistor.')
fn('injector_offset','0xCD6C','Injector offset vs battery','fuel','byte',False,False,'Battery (VPWR 0x0337)','1/16','V',0.03125,'ms',3,'FACT','F8; edis-native/GHAJ0-ANTI.md s6 (inline 0x45CE at 0x889F; x 0x0D06 at 0x88AF -> 0x0306); as VET1 injector_offset',fl={'x_scale':'INFERENCE','y_scale':'INFERENCE'},role='injectors.dead_time',axes='as_role',reference=[[255,16],[240,16],[224,20],[208,23],[160,39],[128,59],[112,88],[0,88]])
fn('fn_d8fa','0xD8FA','Multiplier vs 0x0757 (0x0329)','fuel','byte',False,False,'BP (0x0757)',1,'','1/128','×',3,'FACT','F8; -> 0x0329 at 0x88BE; same points as VET1 fn_d59e',fl={'x_name':'INFERENCE'})
fn('ect_mult_0384','0xD04C','ECT multiplier (0x0384, 0x0386)','fuel','word',True,False,*ECT,'1/2048','×',3,'FACT','F9; R14 x Y >> 11 in scall 0x8E9C (FACT); as VET1 ect_mult_0374',fl=XL)
fn('load_term_0384','0xC862','Term vs load (0x0384)','fuel','word',False,False,'Load (0x031C)',1,'counts',1,'',0,'FACT','F9; scall 0x8E9C then 0x0384; as VET1 load_term_0374')
fn('load_term_0386','0xC87A','Term vs load (0x0386)','fuel','word',False,False,'Load (0x031C)',1,'counts',1,'',0,'FACT','F9; scall 0x8E9C then 0x0386; flat 13107; as VET1 load_term_0376')
fn('rpm_term_0312','0xD3D2','Term vs RPM (0x0312)','fuel','byte',False,False,'RPM / 32 (R42)',32,'rpm',128,'counts',0,'FACT','F10; << 7 + [Rf8+38] -> 0x0312 at 0x6C30; flat 0; gated by R60.7',fl=XL)
fn('rpm_term_0314','0xD3AE','Term vs RPM (0x0314)','fuel','word',False,False,*RPM,1,'counts',0,'FACT','F10; + [Rf8+3A] -> 0x0314 at 0x6C42',fl=XL)
fn('rpm_term_c6','0xD3A2','Term vs RPM (byte Rc6)','fuel','byte',False,False,'RPM / 32 (R42)',32,'rpm',1,'counts',0,'FACT','F10; -> Rc6 at 0x6C51',fl=XL)
# ---- after-start (0x90AE-0x910C)
fn('as_temp_scale','0xCE3E','Temperature to index (after-start table)','fuel','word',True,False,'ECT/ACT blend (R3E) or byte 0x0417',2,'°F','1/256','index',2,'FACT','A3; 0x90BC (blend from 0x7855(ECT, ACT, [Rf4+69E])) and 0x90CA; as VET1 as_temp_scale 0xC930',fl=XL)
fn('as_time_scale','0xCE72','0x0141 to column (0xCED2)','fuel','word',False,False,'byte 0x0141',1,'','1/256','column',2,'FACT','A3; 0x90E6; as VET1 as_time_scale 0xC964 (0x013D there)')
fn('as_load_scale','0xCE5A','0x0098 to row (0xCED2)','fuel','word',False,False,'0x0098',1,'','1/256','row',2,'FACT','A3; 0x90F0; as VET1 as_load_scale 0xC94C')
# ---- cranking (0x98ED-0x998D)
fn('crank_ect_cd5a','0xCD5A','Cranking term vs ECT (0xCD5A)','fuel','byte',True,False,*ECT,1,'',0,'INFERENCE','A4; read only when Rda.2 (else 0x40), ml3b R1C,R40,R38 at 0x98FA; as VET1 crank_ect_c880',fl=None)
fn('cr_col_scale','0xCE8A','Crank term to column (0xCF04)','fuel','word',False,False,'byte 0x030F',1,'','1/256','column',2,'FACT','A4; 0x993E; as VET1 cr_col_scale 0xC97C (0x030B there)',fl={'name':'INFERENCE'})
fn('cr_row_scale','0xCEB2','ACT to row (0xCF04)','fuel','word',True,False,*ACT,'1/256','row',2,'FACT','A4; input R3E = Ra8 at 0x9948 (FACT); as VET1 cr_row_scale 0xC994',fl={'x_scale':'INFERENCE','name':'INFERENCE'})
fn('crank_pw','0xC8D6','Cranking pulse width vs ECT','fuel','word',True,False,*ECT,1,'',0,'INFERENCE','A4; x the 0xCF04 cell at 0x996F, then x 0xC902 -> 0x0382 (FACT); as VET1 crank_pw 0xC4B2',fl=XL)
fn('crank_bp','0xC902','Cranking multiplier vs BP (0x0757)','fuel','byte',True,False,'BP (0x0757)',1,'','1/64','×',3,'INFERENCE','A4; signed-byte stub 0x7768 on 0x0757, x at 0x9981 -> 0x0382 (FACT); 64 at 239 (run); scale from the table 0xCF04 use',fl=None)
# ---- tables
tb('boost_target','0xC5E0','Boost target (TP x RPM)','air','boost_tp10','boost_rpm11','All running. Cell << 8 x ECT, ACT, BP and 0x02EA multipliers -> target 0x02E4 of the HSO 6 controller','FACT','T1; poke +40 moved 0x02E4 26992->36992 at part, 52220->63157 at boost (ab.out)',fl={'scale':'INFERENCE','name':'INFERENCE','used_when':'INFERENCE'})
tb('boost_duty_base','0xC64E','Wastegate base duty (TP x RPM)','air','boost_tp10','boost_rpm11','Running, with 0xC71F instead when R24.0 and 0x02DC != 0xFFFF. Cell x ACT term + PI term -> duty 0x02E0 (HSO 6 / 7 PWM)','INFERENCE','T2; listing 0x7AD5-0x7B37 (FACT); all 0 in the seen row; wastegate role INFERENCE')
tb('boost_mult','0xC6BC','Boost target multiplier (accumulator x RPM)','air','boost_acc9','boost_rpm11','When R24.0. Cell << 8 -> 0x02EA (else 0x4000 = 1.0), multiplies the boost target','FACT','T3; poke all 128 at boost moved 0x02EA 17920->32768 and 0x02E4 52220->65535 (clamped)',scale='1/64',unit='×',dec=3,fl={'name':'INFERENCE','used_when':'INFERENCE'})
tb('tp_load','0xC314','TP-load (throttle air) table','air','tpl_row10','tpl_rpm10','All. Cell << 8 to 0x0544 less the subtractor; row 9 read as the WOT reference (0x054A, 0x03D0)','FACT','T4; poke +20 moved 0x0544 23296->28416 (91->111 x 256), 0x054A, 0x03D0; as VET1 tp_load 0xC1A4',fl={'scale':'INFERENCE'})
tb('tp_load_sub','0xC378','TP-load subtractor table','air','tpl_row10','tpl_rpm10','All. x [R6c+0x96] / 40, subtracted from the 0xC314 cell','INFERENCE','T4; poke +20 at part moved nothing; as VET1 tp_load_sub 0xC208')
tb('air_c3dc','0xC3DC','Air term table (0x0548)','air','air_row9','air_col11','All. Cell << 8 to 0x0548','FACT','T5; poke +20 moved 0x0548 8448->12544; as VET1 air_c26c',fl={'scale':'INFERENCE'})
tb('afterstart_temp','0xCEEB','After-start term vs temperature','fuel','as_act5','as_temp5','All. x 0xCED2 cell -> 0x0414','FACT','T6; poke both tables 64 at cold moved 0x0414 0->4096; as VET1 afterstart_temp 0xC9C9',fl={'scale':'INFERENCE'})
tb('afterstart_time','0xCED2','After-start weight (0x0414)','fuel','as_load5','as_time5','All. x 0xCEEB cell -> 0x0414','FACT','T6; as VET1 afterstart_time 0xC9B0',fl={'scale':'INFERENCE'})
tb('crank_mult','0xCF04','Cranking multiplier','fuel','cr_row5','cr_col8','Crank (read also at part and decel; a poke there did not move 0x0382). x cranking pulse width 0xC8D6 -> 0x0382','FACT','T7; poke all 128 at crank doubled 0x0382 721->1442, at 2500 rpm no change (ab2.out p_cf04); as VET1 crank_mult 0xC9E2',scale='1/64',unit='×',dec=3,fl={'name':'INFERENCE','used_when':'INFERENCE'})
open(S+'/def-2.toml','w').write("\n".join(out))
