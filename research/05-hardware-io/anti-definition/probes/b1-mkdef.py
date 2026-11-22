import re, json
P={}
for l in open('b1/data.txt'):
    a,k=l.split()[:2]
    if k=='F': P[a]=json.loads(l[l.index('[['):])
def q(s): return json.dumps(s, ensure_ascii=False)
T="anti-definition/trace-1.md"
out=[]
def axis(id,name,unit,values,source,label,src):
    out.append(f"[axis.{id}]\nname   = {q(name)}\nunit   = {q(unit)}\nvalues = {json.dumps(values)}\nsource = {q(source)}\nlabel  = {q(label)}\nsrc    = {q(src)}\n")
def table(id,addr,name,signed,scale,unit,dec,rows,cols,used,label,src,note=None,fl=None,group="spark"):
    s=f"[table.{id}]\naddr      = {q(addr)}\nname      = {q(name)}\ngroup     = {q(group)}\nsigned    = {'true' if signed else 'false'}\nscale     = {scale}\nunit      = {q(unit)}\ndecimals  = {dec}\nrows      = {q(rows)}\ncols      = {q(cols)}\nused_when = {q(used)}\n"
    if note: s+=f"note      = {q(note)}\n"
    s+=f"label     = {q(label)}\n"
    if fl: s+=f"field_labels = {fl}\n"
    s+=f"src       = {q(src)}\n"; out.append(s)
def func(id,addr,name,width,xs,ys,xname,xscale,xunit,yscale,yunit,ydec,label,src,note=None,fl=None,group="spark"):
    ref=P[addr[2:]]
    fs=lambda v: q(v) if isinstance(v,str) else str(v)
    s=f"[function.{id}]\naddr       = {q(addr)}\nname       = {q(name)}\ngroup      = {q(group)}\nwidth      = {q(width)}\nx_signed   = {'true' if xs else 'false'}\ny_signed   = {'true' if ys else 'false'}\nx_name     = {q(xname)}\nx_scale    = {fs(xscale)}\nx_unit     = {q(xunit)}\ny_scale    = {fs(yscale)}\ny_unit     = {q(yunit)}\ny_decimals = {ydec}\nreference  = {json.dumps(ref)}\n"
    if note: s+=f"note       = {q(note)}\n"
    s+=f"label      = {q(label)}\n"
    if fl: s+=f"field_labels = {fl}\n"
    s+=f"src        = {q(src)}\n"; out.append(s)
V="VET1 (50a1cbf8)"
# ---- axes
axis("spk_rpm11","RPM","rpm",[750,1163,1575,1988,2400,3050,3700,4350,5000,5700,6700],"function.spark_rpm_col11","FACT",f"{T} §6 (breakpoints of 0xD6CC on RPM x 4: 3000 -> 0, 9600 -> 4, 20000 -> 8, 22800 -> 9, 26800 -> 10; columns between them interpolated; run ab1: 2500 rpm gives 0x0530 = 0x0427 = column 4.15)")
axis("spk_load9","Load","counts",[6554,9830,13107,19661,26214,32768,39322,47514,55706],"function.spark_load_row9","INFERENCE",f"{T} §6 (breakpoints of 0xD6A8 on the load word 0x031C: 6554 -> 0, 13107 -> 2, 39322 -> 6, 55706 -> 8, rows interpolated; run ab1: 10594 gives row 1.23)")
axis("spk_rpm6","RPM","rpm",[768,1536,2304,3648,4992,6720],"function.spark_rpm_col6","FACT",f"{T} §6 (breakpoints of 0xD6E8 on byte 0x00A5 = RPM/64: 12 -> 0, 36 -> 2, 78 -> 4, 105 -> 5; run ab1: 2500 rpm gives 0x0534 = 34 = column 2.13)")
axis("spk_load5","Load","counts",[19712,27072,34432,41792,49152],"function.spark_load_row5","INFERENCE",f"{T} §6 (breakpoints of 0xD6C0 on byte 0x031D: 77 -> 0, 192 -> 4, x 256 to the 0x031C word; run boost: 0x031D = 208 gives row 4)")
axis("spk_ect6","ECT","counts",[-25,5.4,35.8,66.2,96.6,127],"function.spark_ect_col6","INFERENCE",f"{T} §6 (breakpoints of 0xD44A on byte 0x00A7: -25 -> 0, 127 -> 5, linear)")
axis("spk_mod5","Spark modifier 0x0538","counts",[97,108,115,128,141],"function.spark_mod_row","FACT",f"{T} §6 (breakpoints of 0xD458; run ab1: 0x0538 = 125 gives 0x0536 = 44 = row 2.75)")
axis("ceil_ect7","ECT (0xD0A6 columns)","counts",[-10,10,30,40,57.5,75,95],"function.ceil_ect_col","INFERENCE",f"{T} §4 (breakpoints of 0xD0A6: -10 -> 0, 30 -> 2, 40 -> 3, 75 -> 5, 95 -> 6; columns 1 and 4 interpolated)")
axis("ceil_row6","Byte 0x0141 (0xD092 rows)","counts",[0,10,25,40,110,180],"function.ceil_row_0141","INFERENCE",f"{T} §4 (breakpoints of 0xD092, Y >> 4: 10 -> 1, 40 -> 3, 180 -> 5; rows 2 and 4 interpolated)")
axis("mbt_rpm6","RPM","rpm",[1025,1663,2300,3150,4000,6700],"function.mbt_rpm_col","FACT",f"{T} §3 (breakpoints of 0xDB2A on RPM x 4: 4100 -> 0, 9200 -> 2, 16000 -> 4, 26800 -> 5; columns 1 and 3 interpolated)")
axis("mbt_load6","Load","counts",[9830,19661,29491,36045,42598,49152],"function.mbt_load_row","INFERENCE",f"{T} §3 (breakpoints of 0xDB0E on 0x031C: 9830 -> 0, 29491 -> 2, 49152 -> 5)")
axis("cb82_rpm4","RPM","rpm",[1500,2500,3500,4500],"function.cb82_rpm_col","FACT",f"{T} §7 (breakpoints of 0xCB62 on RPM x 4: 6000 -> 0, 18000 -> 3)")
axis("cb82_load8","Load","counts",[4915,6554,9830,13107,16384,22938,29491,32768],"function.load_row8_c0f8","INFERENCE",f"{T} §7 (breakpoints of 0xC0F8 on 0x031C: 4915 -> 0, 6554 -> 1, 16384 -> 4, 29491 -> 6, 32768 -> 7; rows 2, 3, 5 interpolated)")
out.append("# --- tables\n")
table("spark_base_a","0xD478","Base spark A",1,0.5,"° BTDC",1,"spk_load9","spk_rpm11","Running. Blended with base spark B by the weight 0xD46E vs 0x0757",
      "FACT",f"{T} §1; call 0x2364 (wrapper 0x263C, carry set: signed 8.8, 11 columns, column 0x0530, row 0x0532), blend 0x7855, >> 2 (cell x 64) into 0x0504; probe ab1 D478+16: 0x0504 4032 to 5047. Same routine as {V} table.spark_base_a",
      note="Blend: B + (A - B) x weight 253/255. Spark words are 1/128 °. Rows run to load 55706 (boost; see the axis).")
table("spark_base_b","0xD4DB","Base spark B",1,0.5,"° BTDC",1,"spk_load9","spk_rpm11","Running. Weight 1 - blend weight vs 0x0757",
      "FACT",f"{T} §1; call 0x236F (wrapper 0x263C); probe ab1 D4DB+16: 0x0504 4032 to 4040 (weight 2/255). Same routine as {V} table.spark_base_b",
      note="Cells differ from table A at one cell only (row 5, column 6: 44 against 46).")
table("spark_base_ect","0xD53E","Base spark ECT adder",1,0.25,"°",1,"spk_load5","spk_ect6","Running. Added to base spark",
      "FACT",f"{T} §1; wrapper 0x2680 at 0x239A (column 0xD44A of ECT, row 0x0535, signed), cell x 32; probe ab1 D53E+16: 0x0504 +512. As {V} table.spark_base_ect", note="All cells 0.")
table("spark_base_mod","0xD55C","Base spark modifier adder",1,0.25,"°",1,"spk_mod5","spk_rpm6","Running. Added to base spark",
      "FACT",f"{T} §1; wrapper 0x2668 from 0x23D1 (row 0x0536, column 0x0534, signed), cell x 32, stored 0x0504 at 0x23D4; probe ab1 D55C+16: 0x0504 +416. As {V} table.spark_base_mod",
      note="Rows 0-2 hold -1, -1.5, -1.25 °, row 3 and up 0: retard when 0x0538 is low.")
table("spark_limit","0xD5CC","Spark limit",1,0.5,"° BTDC",1,"spk_load9","spk_rpm11","Running. The lower of this sum, 0x0516 and base spark is used",
      "FACT",f"{T} §2; call 0x23DE (wrapper 0x263C, signed), cell << 6 into 0x0506; probe ab1 D5CC+16: 0x0506 7129 to 7961 (cells 114 clip at 127); boost run: 0x0506 = 980 sets the final spark (reason 0x053A = 2). As {V} table.spark_limit",
      note="Spark = min(0x0506, 0x0516, base 0x0504) + 0x0514, capped by 0x050C (0x24C3-0x2506). Cells fall to 0-16 (0-8 °) in the top load rows (boost). That it is a knock limit is INFERENCE.")
table("spark_limit_trans","0xD689","Spark limit transient adder",0,0.5,"°",1,"spk_load5","spk_rpm6","Running. x weight 0xD58E vs 0x0139",
      "INFERENCE",f"{T} §2; call 0x23EC (wrapper 0x2654, unsigned), times 0xD58E / 2 at 0x23FB; cells and weight 0, probe ab1 D689+16 did not move 0x0506. As {V} table.spark_limit_trans")
table("spark_limit_mod","0xD66B","Spark limit modifier adder",1,0.25,"°",1,"spk_mod5","spk_rpm6","Running. Added to the spark limit",
      "FACT",f"{T} §2; wrapper 0x2668 from 0x240A, cell x 32; probe ab1 D66B+16: 0x0506 +416. As {V} table.spark_limit_mod")
table("spark_limit_ect","0xD62F","Spark limit ECT base",0,0.5,"°",1,"spk_load5","spk_rpm6","Running. x ECT weight 0xD59C / 2, added to the spark limit",
      "FACT",f"{T} §2; call 0x2420 (wrapper 0x2654, unsigned), sml2w with 0xD59C, asrdw 1; probe ab1 D62F+16: 0x0506 -16 (weight -2 at ECT 97). As {V} table.spark_limit_ect")
table("spark_limit_act","0xD64D","Spark limit ACT base",0,0.5,"°",1,"spk_load5","spk_rpm6","Running. x ACT weight 0xD5AA / 2, added to the spark limit",
      "FACT",f"{T} §2; call 0x243E (wrapper 0x2654), sml2w with 0xD5AA, asrdw 1; probe ab1 D64D+16: 0x0506 +40 (weight 5 at ACT 41); ACT 90 run: 0x0506 7129 to 5966. As {V} table.spark_limit_act")
table("spark_ceiling_ect","0xD712","Spark ceiling vs ECT",0,0.25,"° BTDC",1,"ceil_row6","ceil_ect7","Running. Summed with 0xD73C, capped, then caps the final spark",
      "FACT",f"{T} §4; call 0x2569 (0x78A1, 7 columns, unsigned 4.4); probe ab1 D712+16: 0x050C 8064 to 8160 (the cap 255 from 0xD6F6). As {V} table.spark_ceiling_ect",
      note="Sum with 0xD73C capped by byte 0xD32D (220 = 55 °), or by 0xD6F6 when R26.6 is clear, x 32 to 0x050C. Skipped (cap alone) when byte 0xD364 = 0 and Rce is not 0xFF (0xD364 = 1 here). Cold run: 0x050C = 5440 (42.5 °).")
table("spark_ceiling","0xD73C","Spark ceiling adder",0,0.25,"°",1,"spk_load5","spk_rpm6","Running. Added to the spark ceiling",
      "FACT",f"{T} §4; scall 0x2654 at 0x2574, added at 0x2579; probe ab1 D73C+16: 0x050C 8064 to 8160. As {V} table.spark_ceiling")
table("mbt_spark","0xD772","MBT spark",0,0.25,"° BTDC",1,"mbt_load6","mbt_rpm6","Running",
      "FACT",f"{T} §3; call 0x25C5 (0x78B0, 6 x 6, unsigned 8.8), cell x 32 (ml3b at 0x25C8) into 0x0510; probe ab1 D772+16: 0x0510 3712 to 4224. As {V} table.mbt_spark",
      note="MBT is INFERENCE: 0x0510 minus the spark in use indexes the torque-ratio curve 0xD81E.", fl='{ name = "INFERENCE" }')
table("mbt_spark_ect","0xD796","MBT ECT adder",1,0.125,"°",2,"spk_load5","spk_ect6","Running. Added to MBT spark",
      "FACT",f"{T} §3; wrapper 0x2680 at 0x25D1, cell x 16; probe ab1 D796+16: 0x0510 +256. As {V} table.mbt_spark_ect", note="All cells 0.", fl='{ name = "INFERENCE" }')
table("spark_adder_0336","0xD7D6","Spark adder (x weight vs 0x0336)",1,0.25,"°",1,"spk_load5","spk_rpm6","Running. x weight 0xD7C4 vs byte 0x0336, added to spark after the min",
      "FACT",f"{T} §5; call 0x2603 (wrapper 0x2652, signed), sml2w with 0xD7C4, asrdw 2 into 0x0514; probe ab1 D7D6+16: 0x0514 0 to 512, 0x0508 4032 to 4544. As {V} table.spark_adder_0328",
      note="All cells 0. Weight 128 (x 1) at N/V 0x0336 = 51. 0x0514 is added after the min but the result is capped at 0x0502 (0x22D8), so a positive adder cannot raise the SAW spark: probe ab1 moved 0x0508 but 0x0238 stayed at 126.")
table("spark_limit_high_rpm","0xD854","Spark limit at high RPM for road speed",0,0.25,"° BTDC",1,"spk_load5","spk_rpm6","Running, RPM x 4 above byte 0xD363 x road speed 0x04EF x 8 (product clamped to 0x1FFF): standing still or in neutral. One of the three terms of min 0x0516",
      "INFERENCE",f"{T} §5; call 0x2902 (wrapper 0x2654) after the compare at 0x28F8; read only in the census cold run. As {V} table.spark_limit_high_rpm",
      note="0x0516 = min(byte 0xD32D x 32, this table x 32 above the threshold, MBT + 0xD830(0x051E) floored 0xD37A). 0x04EF follows the HSI5 frequency (49, 98, 197 at 55, 110, 220 Hz; 0 with no VSS), so with 0xD363 = 255 the table is read only at road speed 0-2 (e.g. 1200 rpm standing still, the census cold run had no VSS). Cells all 240 (60 °), above the cap 220, so it has no effect in this calibration.", fl='{ name = "INFERENCE" }')
table("table_04b8","0xCB82","Load x RPM table to accumulator 0x04B8",0,1,"counts",0,"cb82_load8","cb82_rpm4","Running, when R27.3 or R27.0 is set (not at stationary warm idle)",
      "INFERENCE",f"{T} §7; call 0x30F8 (0x78B0, 4 columns, unsigned 8.8); cell x 0xF000 / (RPM x 4) summed into 0x04B8 (0x3183); probe ab1 CB82+16: 0x04B8 15186 to 18750",
      note="Cell x 0xF000 / RPM x 4 turns a per-revolution value into a per-time value. The sum 0x04B8 and its count 0x04BE are averaged into 0x04B0 and filtered into 0x04B2 (0x3105-0x3132); a second stream (R27.0, 0x04BA, 0x04C0) does the same. What the result is used for is not traced.", fl='{ name = "INFERENCE" }', group="air")
out.append("# --- functions\n")
func("spark_base_blend","0xD46E","Base spark blend weight (A over B)","byte",0,0,"Byte 0x0757 (BP)",1,"counts","1/255","",3,"FACT",
     f"{T} §1; inline call 0x2375, input 0x0757 (239 in every run), Y to R36:R37 for the blend 0x7855; probes ab1 D478+16 (+1015) and D4DB+16 (+8) match weight 253/255. As {V} function.spark_base_blend",
     note="253 everywhere: table A almost alone. That 0x0757 is BP from HSI2 is INFERENCE (GHAJ0-ANTI.md §4).", fl='{ x_name = "INFERENCE" }')
func("spark_base_load_adder","0xD464","Base spark adder vs load (x byte 0x0216)","byte",0,0,"Load high byte",256,"counts","1/128","° per count of 0x0216",3,"INFERENCE",
     f"{T} §1; inline call 0x23A5, input 0x031D, product with byte 0x0216 ([R6c+96]) at 0x23AC added to R14; 0x0216 = 0 in every run. As {V} function.spark_base_load_adder (byte 0x0214 there)",
     note="0x0216 is not traced.")
func("spark_mod_row","0xD458","Spark modifier to row (5-row modifier tables)","byte",0,0,"Byte 0x0538",1,"counts","1/16","row",2,"FACT",
     f"{T} §6; inline call 0x23C1, input 0x0538 (0x80, or byte 0x032F when Rdb.4, 0x23B3-0x23BD), stored 0x0536; run ab1: 0x0538 = 125, 0x0536 = 44. As {V} function.spark_mod_row",
     note="On the bench Rdb.4 is set and 0x0538 follows 0x032F: 125 warm, 114 at ACT 90, 80 cold, 101 at boost. What 0x032F holds is not traced.")
func("spark_limit_trans_weight","0xD58E","Spark limit transient weight vs 0x0139","byte",0,1,"Byte 0x0139",1,"counts","1/128","× 0xD689",3,"INFERENCE",
     f"{T} §2; inline call 0x23F2, input 0x0139 (16 on the bench); 0 everywhere. As {V} function.spark_limit_trans_weight (0x0135 there)")
func("spark_limit_load_adder","0xD57A","Spark limit adder vs load (x byte 0x0216)","byte",0,0,"Load high byte",256,"counts","1/128","° per count of 0x0216",3,"INFERENCE",
     f"{T} §2; inline call 0x240D, input 0x031D, product with byte 0x0216 at 0x2414; 0x0216 = 0 on the bench. As {V} function.spark_limit_load_adder")
func("spark_limit_ect_weight","0xD59C","Spark limit ECT weight","byte",1,1,"ECT",1,"counts","1/128","× 0xD62F",3,"FACT",
     f"{T} §2; inline call 0x2426, input 0x00A7 (97 at ad8 130, 127 at ad8 40, 4 at ad8 860); probe ab1 D62F+16 gives -16 (weight -2 at 97). As {V} function.spark_limit_ect_weight", fl='{ x_name = "INFERENCE" }')
func("spark_limit_act_weight","0xD5AA","Spark limit ACT weight","byte",1,1,"ACT",1,"counts","1/128","× 0xD64D",3,"FACT",
     f"{T} §2; inline call 0x2444, input 0x00A8 (41 at ad9 560, 90 at ad9 150); probe ab1 D64D+16 gives +40 (weight 5 at 41). As {V} function.spark_limit_act_weight", fl='{ x_name = "INFERENCE" }')
func("spark_limit_adder_0757","0xD586","Spark limit adder vs 0x0757 (BP)","byte",0,1,"Byte 0x0757 (BP)",1,"counts",0.25,"°",2,"FACT",
     f"{T} §2; inline call 0x2457, input 0x0757, Y sign-extended x 32 at 0x245E-0x2463 (1/128 ° word). As {V} function.spark_limit_adder_0757",
     note="-2 ° below 208 counts, 0 at 255; 0x0757 = 239 on the bench. A BP (altitude) retard is INFERENCE.", fl='{ name = "INFERENCE", x_name = "INFERENCE" }')
func("spark_rpm_col11","0xD6CC","RPM to column (11-column spark tables)","word",0,0,"RPM",0.25,"rpm","1/256","column",2,"FACT",
     f"{T} §6; inline call 0x247E, input 0x00A4 (RPM x 4: 10000 at 2500 rpm), stored 0x0530 (0x0427 at 2500 rpm, run ab1). As {V} function.spark_rpm_col11")
func("spark_rpm_col6","0xD6E8","RPM to column (6-column spark tables)","byte",0,0,"RPM",64,"rpm","1/16","column",2,"FACT",
     f"{T} §6; inline call 0x2489, input 0x00A5 (RPM/64), stored 0x0534 (34 at 2500 rpm, run ab1). As {V} function.spark_rpm_col6")
func("spark_load_row9","0xD6A8","Load to row (9-row spark tables)","word",0,0,"Load",1,"counts","1/256","row",2,"FACT",
     f"{T} §6; inline call 0x2494, input 0x031C, stored 0x0532 (0x013B at load 10594, 0x07B9 at 53451, runs ab1 and boost). As {V} function.spark_load_row9")
func("spark_load_row5","0xD6C0","Load to row (5-row spark tables)","byte",0,0,"Load high byte",256,"counts","1/16","row",2,"FACT",
     f"{T} §6; inline call 0x249F, input 0x031D, stored 0x0535 (0 at part load, 64 at boost). As {V} function.spark_load_row5")
func("spark_ect_col6","0xD44A","ECT to column (0xD53E, 0xD796)","byte",1,0,"ECT",1,"counts","1/16","column",2,"FACT",
     f"{T} §6; inline call 0x2680 (wrapper for the ECT x load tables), input 0x00A7; ab1 shows column 4.0 at ECT 97. As {V} function.spark_ect_col6", fl='{ x_name = "INFERENCE" }')
func("ceil_cap_0528","0xD6F6","Spark ceiling cap vs 0x0528 (R26.6 clear)","word",0,0,"Word 0x0528",1,"counts",0.25,"°",1,"FACT",
     f"{T} §4; inline call 0x252B behind jb B6,R26 at 0x2528; cap compare at 0x257F, x 32 to 0x050C; 0x0528 = 0 gives cap 255 (ab1 pokes: 0x050C stops at 8160). As {V} function.ceil_cap_0528",
     note="Replaces the fixed cap byte 0xD32D (220 = 55 °) when R26.6 is clear, as on the bench. What 0x0528 and R26.6 hold is not traced.")
func("ceil_ect_col","0xD0A6","ECT to column (spark ceiling 0xD712)","byte",1,0,"ECT",1,"counts","1/16","column",2,"FACT",
     f"{T} §4; inline call 0x2546, input 0x00A7, column for the 0x78A1 lookup at 0x2569. As {V} function.ceil_ect_col",
     note="Also read from 0xAAE6 (other batch; VET1 reads its twin from 0xA2C7).", fl='{ x_name = "INFERENCE" }')
func("ceil_row_0141","0xD092","Byte 0x0141 to row (spark ceiling 0xD712)","word",0,0,"Byte 0x0141",1,"counts","1/256","row",2,"FACT",
     f"{T} §4; inline call 0x2554, input R3c = byte 0x0141 ([R6a+c1], 0x2550), Y >> 4 to a 4.4 row at 0x255B; run ab1: 0x0141 = 15. As {V} function.ceil_row_013d",
     note="Also read from 0xAAF7 (other batch). What 0x0141 holds is not traced (15-19 in the runs).", fl='{ x_name = "INFERENCE" }')
func("mbt_rpm_col","0xDB2A","RPM to column (MBT spark)","word",0,0,"RPM",0.25,"rpm","1/256","column",2,"FACT",
     f"{T} §3; inline call 0x25A9, input 0x00A4, column for 0xD772. As {V} function.mbt_rpm_col")
func("mbt_load_row","0xDB0E","Load to row (MBT spark)","word",0,0,"Load",1,"counts","1/256","row",2,"FACT",
     f"{T} §3; inline call 0x25B3, input 0x031C, row for 0xD772. As {V} function.mbt_load_row")
func("mbt_load_adder","0xD768","MBT adder vs load (x byte 0x0216)","byte",0,0,"Load high byte",256,"counts","1/128","° per count of 0x0216",3,"INFERENCE",
     f"{T} §3; inline call 0x25DC, input 0x031D, product with byte 0x0216 at 0x25E3; 0x0216 = 0 on the bench. As {V} function.mbt_load_adder")
func("mbt_mod_adder","0xD75A","MBT adder vs spark modifier 0x0538","byte",0,1,"Byte 0x0538",1,"counts",0.25,"°",2,"FACT",
     f"{T} §3; inline call 0x25EA, Y sign-extended x 32 at 0x25F1-0x25F6, sum stored 0x0510 at 0x25F9. As {V} function.mbt_mod_adder")
func("torque_ratio_retard","0xD81E","Torque ratio vs spark retard from MBT","byte",0,0,"Retard from MBT",0.25,"°",  "1/128","ratio",3,"FACT",
     f"{T} §3; subroutine 0x2697 ((old MBT 0x050E - 0x0238 x 32) / 32 clamped 0-255, inline call 0x26A6 on R20), called from 0x25A3 (stored byte 0x0537) and 0x2918 (x word 0x051C >> 7 into 0x0500); run ab1: 0x0537 = 128 (at MBT), boost 122. As {V} function.torque_ratio_retard",
     fl='{ name = "INFERENCE" }')
func("retard_for_torque","0xD830","Spark retard from MBT vs torque ratio","word",0,1,"Torque ratio",  "1/32768","ratio","1/128","°",2,"FACT",
     f"{T} §3; inline call 0x26E1 (input R30 = 2 x (0x0524/2 + 0x0520/2 - 0x0522/2), clamped to 0x8000) added to MBT 0x0510, floor 0xD372 = 0, stored 0x050A; second call 0x298B (input 0x051E, skipped unless 0x051E is below 0xD37C = 24576) for the 0x0516 term. As {V} function.retard_for_torque",
     note="0x050A replaces 0x0508 as the spark in use when byte 0x042E is not 0 (0x22C7). Down to -30 ° at ratio 0.67.", fl='{ name = "INFERENCE", x_name = "INFERENCE" }')
func("spark_adder_weight","0xD7C4","Spark adder weight vs N/V (0x0336)","byte",0,0,"N/V ratio (byte 0x0336)",1,"counts","1/128","× 0xD7D6",3,"FACT",
     f"{T} §5; inline call 0x2609, input byte 0x0336 (51 at 2500 rpm and VSS 110 Hz, 102 at 55 Hz, 25 at 220 Hz, 90 at 4500 rpm and 110 Hz, 255 with no VSS: RPM over road speed, run ab2), sml2w with 0xD7D6, asrdw 2 into 0x0514; probe ab1 D7D6+16 gives 0x0514 = 512 (weight 128). As {V} function.spark_adder_weight (0x0328 there)",
     note="0x0336 is RPM over road speed (N/V, a gear indicator), not VPWR: run vpwr400 moved 0x0337 255 to 174 and left 0x0336 at 51. Weight 0 at N/V 200 and above (neutral, standing still), 1 at 113 and below.", fl='{ x_name = "INFERENCE" }')
func("spark_adder_split","0xD7B4","Share of 0x0514 vs 0x052F","byte",1,1,"Byte 0x052F",1,"counts","1/128","× 0x0514",3,"INFERENCE",
     f"{T} §5; inline call 0x261B, input 0x052F (0 on the bench), times 0x0514 >> 7, stored 0x0512. As {V} function.spark_adder_split",
     note="Flat 0. 0x0512 is added to the spark in use at 0x22D4; cleared while R9a.4 and byte 0xDCEF = 0.")
func("torque_term_weight","0xD80C","Torque term 0x051A weight vs N/V (0x0336)","byte",0,0,"N/V ratio (byte 0x0336)",1,"counts",1,"counts",0,"INFERENCE",
     f"{T} §5; inline call 0x2925, input byte 0x0336 (RPM over road speed, run ab2); product with 0xD7F4 and word 0x0260 / 16 at 0x2936-0x293D, stored 0x051A (saturated to 0xFFFF in every bench run). As {V} function.torque_term_weight")
func("torque_term_rpm","0xD7F4","Torque term 0x051A factor vs RPM","byte",0,0,"RPM",64,"rpm",1,"counts",0,"INFERENCE",
     f"{T} §5; inline call 0x292F, input 0x00A5 (RPM/64); flat 255. As {V} function.torque_term_rpm")
func("cb82_rpm_col","0xCB62","RPM to column (table 0xCB82)","word",0,0,"RPM",0.25,"rpm","1/256","column",2,"FACT",
     f"{T} §7; inline call 0x30DC, input 0x00A4, R30 for 0x78B0 at 0x30F8", group="air")
func("load_row8_c0f8","0xC0F8","Load to row (table 0xCB82; also 0x9D90)","word",0,0,"Load",1,"counts","1/256","row",2,"FACT",
     f"{T} §7; inline call 0x30E6, input 0x031C, R32 for 0x78B0 at 0x30F8; also read from 0x9D90 (not traced)", group="air")
hdr="""# Definition entries from the ANTI lookup census, batch "spark-and-ignition"
# (research/05-hardware-io/anti-definition/trace-1.md). The spark code is VET1's (50a1cbf8) routine
# for routine, shifted; names follow the VET1 ledger where the routine is the same.
# Scales: spark words are 1/128 °; 0x0238 (quarter degrees) is the SAW spark word.

"""
open('def-1.toml','w').write(hdr+"\n".join(out))
