# ANTI batch 3: writes def-3.toml from the entries below (lean; see trace-3.md).
import sys
S=sys.argv[1]; T="anti-definition/trace-3.md"
def q(s): return '"'+str(s).replace('\\','\\\\').replace('"','\\"')+'"'
out=["# GHAJ0/ANTI batch 3 'idle-boost-and-other' (48 lookups). Evidence: "+T,""]
AX=[ # id, name, n, source
 ("ol_row8","ECT/ACT blend row index (0xC118)",8,"function.ol_row_blend"),
 ("ol_col10","Word 0x031E column index (0xC15C)",10,"function.ol_col_031e"),
 ("ols_col10","Byte Rbe column index (0xC0EA)",10,"function.ols_col_rbe"),
 ("tf_row8","ECT row index (0xCBE2)",8,"function.tf_row_ect"),
 ("tf_col10","Load column index (0xC140)",10,"function.tf_col_load"),
 ("c223_row8","RPM row index (0xC124)",8,"function.rpm_row_c124"),
 ("c223_col10","Load column index (0xCD42)",10,"function.load_col_c223"),
 ("isc_row6","ECT row index (0xD0A6)",6,"function.isc_row_ect"),
 ("isc_col7","Byte 0x0141 column index (0xD092)",7,"function.isc_col_0141"),
 ("iscd_row6","Idle-air demand 0x0320 row index (0xD0D4)",6,"function.iscd_row_0320"),
 ("iscd_col10","Word 0x03A8 column index (0xD0B4)",10,"function.iscd_col_03a8"),
]
for i,n,c,src in AX:
    if src in ("function.isc_row_ect","function.isc_col_0141"): src=None
    out+=[f"[axis.{i}]",f"name   = {q(n)}",'unit   = "index"',f"values = {list(range(c))}"]
    if src: out.append(f"source = {q(src)}")
    out+=['label  = "INFERENCE"',f"src    = {q(T+' section 0 (index axis; breakpoints in the normaliser)')}",""]
# tables: id addr name group rows cols used note label sec ret
TB=[
 ("ol_lambda","0xCB12","Open-loop fuel (λ) vs ECT/ACT blend and word 0x031E","fuel","ol_row8","ol_col10","Open-loop path 0x939E (Re9.2 and R26.2 not both set)","8 x 10 (0xCAC2 + 0x50). Cell x 0xC9AE(ACT) << 2, less the 0xCAC2 cell, x word 0x0158, to 0x032E/0x0330 (0x9494). A/B: all cells 200 moved 0x032E 32000 to 50432 at idle, part and WOT. Same role as VET1 table.ol_lambda (0xC6D4).","FACT",1,"0x93C5"),
 ("ol_enrich","0xCAC2","Enrichment subtractor (Δλ) vs ECT/ACT blend and byte Rbe","fuel","ol_row8","ols_col10","Open-loop path 0x939E","8 x 10 (0xCB12 - 0x50). Cell subtracted from the 0xCB12 term at 0x9402 (floor 0). A/B: cells 0 moved 0x032E 32000 to 32768 (idle, part) and 25344 to 26112 (WOT). Rbe as time since start is INFERENCE (not traced).","FACT",1,"0x9402"),
 ("tf_target","0xCC52","Transient-fuel target (to 0x04E6) vs ECT and load","fuel","tf_row8","tf_col10","Every pass in the 0x9E5D routine","8 x 10 (0xCCA2 - 0x50). Cell x [Rf4+56] x 0xCBFA(RPM) << 1 to 0x04E6 ([R70+66], 0x9EAF); 0x04E6 - 0x0236 picks the rising (0xCCF2) or falling (0xCCA2) time-constant table at 0x9EE7. 0x04E6 read 21 idle, 27 part, 276 WOT. A/B: 0xCBE2 = 0 moved 0x04E6 21 to 171. Transient-fuel (wall-wetting) role INFERENCE.","FACT",2,"0x9E97"),
 ("tf_tau_fall","0xCCA2","Transient-fuel time constant, falling (to 0x04E4)","fuel","tf_row8","tf_col10","When 0x04E6 < 0x0236 (0x9EEC)","8 x 10 (0xCCF2 - 0x50). Rows and columns from R9E/Ra0 as set at 0x9E80/0x9E8A (INFERENCE). Cell x [Rf4+55] x 0xCC12(RPM) >> 14 to 0x04E4 ([R70+64], 0x9F38); then R1c = R20 << 8 / 0x04E4.","INFERENCE",2,"0x9F23"),
 ("air_c223","0xC223","Load x RPM table at 0xA0CF","fuel","c223_row8","c223_col10","When Re9.3 is clear or [Rf2+e] = 0 (0xA094)","8 x 10 (INFERENCE: the next lookup 0xC274 is 81 bytes on). Cell << 7 x [Rf2+c] + [Rf2+a], clamped 0..0x2D00, << 2, compared with [Rf2+12] (0xA0D4-0xA0F5). The same shape as VET1 table at 0x98BE (load x RPM). Use not traced; poking its row normaliser 0xC124 moved none of the words read.","INFERENCE",2,"0xA0CF"),
 ("isc_air_base","0xD20A","Idle-air base vs ECT and byte 0x0141 (R18.1 set)","air","isc_row6","isc_col7","When R18.1 is set (0xAAFD); else table 0xD234","6 x 7 (0xD234 - 42). Cell x 0xD14C(R30) >> 2 to R20 (0xAB0F-0xAB12), the idle-air sum stored as 0x014C (0xAFF7). Same shape as VET1 table.isc_air_crank (0xCE6E).","FACT",4,"0xAB0F"),
 ("isc_duty","0xD25E","ISC duty vs idle-air demand (to Rb0, HSO 6)","air","iscd_row6","iscd_col10","Every pass (idle, part, WOT, decel, cold)","6 x 10 (0xD234 + 42; the curve 0xD29A follows 60 bytes on). Rb0 = cell x [Rf4+88] + [Rf4+8a], capped 0x8000 (0xB063-0xB07E). A/B: cells 0 gave Rb0 0, cells 255 gave 32640 at idle, part and WOT. Rb0 is the duty word of the 40 Hz HSO 6 PWM (0x46FA-0x470D, 0x57CF-0x5806, census). Same place as VET1 table 0xCEC2 (ISC transfer to Rb2). Rb0 read 14720 idle, 19968 part, 32384 WOT.","FACT",4,"0xB063"),
]
for i,a,n,g,r,c,u,no,l,sec,ret in TB:
    out+=[f"[table.{i}]",f"addr      = {q(a)}",f"name      = {q(n)}",f"group     = {q(g)}","signed    = false","scale     = 1",'unit      = "counts"',"decimals  = 0",f"rows      = {q(r)}",f"cols      = {q(c)}",f"used_when = {q(u)}",f"note      = {q(no)}",f"label     = {q(l)}"]
    if l=="FACT": out.append('field_labels = { name = "INFERENCE" }')
    out+=[f"src       = {q(f'{T} section {sec}; return {ret}')}",""]
# functions: id addr name group width xs ys xname xunit yscale yunit note label sec ret
FN=[
 ("ol_step_ect","0xC90E","Open-loop multiplier step interval vs ECT (Re1.0 clear)","fuel","byte",True,False,"ECT (Ra7)","counts",1,"counts","Compared with counter byte 0x013C (0x9282); when the counter passes it, word 0x0158 steps by 1 toward 0x0100 (0x9288-0x929E); 0x0158 multiplies the open-loop λ (0x940C). Flat 50. 0xC91C when Re1.0 is set. Like VET1 function 'Startup multiplier step interval vs ECT'.","INFERENCE",1,"0x9279"),
 ("ol_row_blend","0xC118","ECT/ACT blend to row (open-loop fuel 0xCB12, 0xCAC2)","fuel","byte",True,False,"ECT/ACT blend (R30, 0x9628)","counts","1/16","row","Input R30 = (ACT x w + ECT x (128 - w)) >> 7, w = [Rf4+40] or [Rf4+41] (scall 0x9628). Called twice (0x93AD, 0x93EA).","FACT",1,"0x93AD"),
 ("ol_col_031e","0xC15C","Word 0x031E to column (open-loop fuel 0xCB12)","fuel","word",False,False,"Word 0x031E","counts","1/16","column","0x031E is also compared with the RPM/ECT thresholds at 0xB7BB-0xB7E9 (a load word, INFERENCE; not traced).","FACT",1,"0x93B7"),
 ("ol_mult_act","0xC9AE","Open-loop fuel multiplier vs ACT","fuel","byte",True,False,"ACT (Ra8)","counts","1/64","ratio","Multiplies the 0xCB12 cell (0x93CF) and the 0xCA2A term on the other path (0x945F). A/B: flat 128 moved 0x032E 32000 to 64512 (idle, part), 25344 to 51456 (WOT). As VET1 function 'Open-loop fuel multiplier vs ACT'.","FACT",1,"0x93CF"),
 ("ols_col_rbe","0xC0EA","Byte Rbe to column (0xCAC2)","fuel","byte",False,False,"Byte Rbe","counts","1/16","column","Rbe also gates the start-ECT idle-air adder (0xA950). Rbe as time since start: INFERENCE, not traced.","FACT",1,"0x93F4"),
 ("ol_mult_rpm_c9ba","0xC9BA","Open-loop multiplier vs RPM (R3c, 0x95C9 path)","fuel","word",False,False,"RPM x 4 (Ra4)","counts","1/128","ratio","Scall 0x9556 when Re3.1 is clear and Rce.7 set, with type byte <= 3 or R26.6 (0x95AD-0x95C2); R3c multiplies the open-loop λ (0x9409, 0x944B). Flat 128 (1.0). Census: read only in decel and cold.","INFERENCE",1,"0x95C9"),
 ("ol_mult_rpm_wot","0xC9D2","Open-loop multiplier vs RPM, WOT (R3c, 0x961C path)","fuel","word",False,False,"RPM x 4 (Ra4)","counts","1/128","ratio","When Rce.7 is clear, Rce.0 set and [Rf4+46] <= word 0x04F6 (0x9608-0x9613); high byte non-zero caps 0xFF. Flat 128 (1.0). Census: the only WOT-only read besides 0xC6BC.","INFERENCE",1,"0x961C"),
 ("rpm_row_c124","0xC124","RPM to row (0xC223; R9E at 0x9D86)","fuel","word",False,False,"RPM x 4 (Ra4)","counts","1/256","row","At 0xA0B4 >> 4 to the row of 0xC223; at 0x9D86 to R9E for the table wrapper 0x9FF3. A/B: Y = 0 moved none of the words read (destinations not read).","FACT",2,"0xA0B4"),
 ("tf_row_ect","0xCBE2","ECT to row (transient-fuel tables)","fuel","byte",True,False,"ECT (Ra7)","counts","1/16","row","<< 4 to R9E (0x9E7D), the row of 0xCC52 via wrapper 0x9FF3. A/B: flat 0 moved 0x04E6 21 to 171 (idle), 27 to 226 (part), 276 to 857 (WOT).","FACT",2,"0x9E7D"),
 ("tf_col_load","0xC140","Load to column (transient-fuel tables)","fuel","word",False,False,"Load (0x031C)","counts","1/256","column","To Ra0 (0x9E8A), the column of 0xCC52 via wrapper 0x9FF3.","FACT",2,"0x9E8A"),
 ("tf_mult_rpm","0xCBFA","RPM multiplier on the transient-fuel target","fuel","word",False,False,"RPM x 4 (Ra4)","counts","1/32768","ratio","x the 0xCC52 term (0x9EA3) to 0x04E6. 1.0 to 2250 rpm, 1.125 from 3200 rpm (scale INFERENCE).","FACT",2,"0x9EA3"),
 ("tf_tau_rpm","0xCC12","RPM multiplier on the falling time constant (0x04E4)","fuel","word",False,False,"RPM x 4 (Ra4)","counts","1/32768","ratio","Pushed, then x the 0xCCA2 term, >> 14 to 0x04E4 (0x9F10-0x9F38). 1.75 to 1200 rpm, 1.0 from 2250 rpm (scale INFERENCE).","FACT",2,"0x9F17"),
 ("ect_term_a072","0xC8CA","ECT term (R42 at 0xA072)","fuel","byte",True,True,"ECT (Ra7)","counts",1,"counts","To R42, then scall 0xA138 with the 0xC223 path (0xA072-0xA0A9). Flat 0.","INFERENCE",2,"0xA072"),
 ("load_col_c223","0xCD42","Load to column (0xC223)","fuel","word",False,False,"Load (0x031C)","counts","1/16","column","Byte to R32 (0xA0C1), the column of 0xC223.","FACT",2,"0xA0C1"),
 ("bp_div","0xD9C6","BP divisor vs BP (0x0757)","sensor","byte",False,False,"BP byte (0x0757)","counts",1,"counts","Y to R41, R40 = Y << 7 (0xA5DF-0xA5E4), the divisor of the 0xD9D0 term x 0xEF00 (239 x 256). 0x0757 = 239 in every run. Like VET1 function 'BP factor vs BP (0x0757)'.","INFERENCE",3,"0xA5DF"),
 ("bp_air_term","0xD9D0","Airflow term x BP ratio (R40 at 0xA5FA)","sensor","word",False,False,"Airflow (0x0098)","counts",1,"counts","Y x 0xEF00 / R40 (from 0xD9C6) to R40 (0xA5EE-0xA5FA). Flat 0, so R40 = 0 in ANTI. Use of R40 not traced.","INFERENCE",3,"0xA5EE"),
 ("start_ect_isc","0xD17A","Start-ECT ISC duty (to Rb0)","air","byte",True,False,"ECT at start (0x00A6)","counts","1/128","duty","Y << 8 to Rb0 (0xA868-0xA86D) when word 0x012E < 0x800 (0xA852); Rb0 is the HSO 6 duty word that 0xD25E writes when running. As VET1 function.start_ect_rb2 (Ra6, to Rb2). 0x00A6 as ECT latched at start: INFERENCE from VET1.","INFERENCE",3,"0xA868"),
 ("isc_ect_adder","0xC0B4","ECT idle-air adder (R40 sum at 0xA8F7)","air","byte",True,False,"ECT (Ra7)","counts",1,"counts","R40 = this + 0xC0C4(ACT) (0xA8F7-0xA901), + 0xDA58, + 0xD438, + 0xD0FC, capped [Rfa+58], filtered into 0x0156 (0xA9AA). A/B: flat +40 moved 0x0156 1536 to 6656, 0x014C 2560 to 3168, 0x0320 1864 to 2472, Rb0 14720 to 16384 (idle). As VET1 'ECT adder (R40 sum at 0xA136)'.","FACT",3,"0xA8F7"),
 ("isc_act_adder","0xC0C4","ACT idle-air adder (R40 sum at 0xA901)","air","byte",True,False,"ACT (Ra8)","counts",1,"counts","Added to the 0xC0B4 term (0xA901). Flat 0. A/B: flat +40 gave the same moves as 0xC0B4. As VET1 'ACT adder (R40 sum at 0xA140)'.","FACT",3,"0xA901"),
 ("isc_03ec_adder","0xDA58","Idle-air adder vs byte 0x03EC (R40 sum at 0xA911)","air","byte",False,False,"Byte 0x03EC","counts",1,"counts","x [Rf4+87] >> 7 unless R26.6 with type byte > 3, then + R40 (0xA911-0xA925). Flat 0. Like VET1 'Adder vs byte 0x041F (R40 sum at 0xA150)'.","INFERENCE",3,"0xA911"),
 ("isc_start_ect_adder","0xD0FC","Start-ECT idle-air adder (R40 sum at 0xA95E)","air","byte",True,False,"ECT at start (0x00A6)","counts",1,"counts","+ R40 when R2f.4 is clear and Rbe < [Rf6+a8] (0xA94D-0xA95E). A/B: flat +40 moved 0x0156 1536 to 5120, Rb0 14720 to 15872 (idle). As VET1 'Start-ECT adder (R40 sum at 0xA189)'.","FACT",3,"0xA95E"),
 ("isc_d438","0xD438","RPM threshold vs byte 0x0138 (R24.1); idle-air adder","air","byte",False,False,"Byte 0x0138","counts",1,"counts","At 0xB6D8: Y << 5 + [Rf6+30] compared with Ra4, sets R24.1. At 0xA932 (Re2.2): + R40. Flat 0. Like VET1 'RPM threshold vs byte 0x0134 (R24.1)'.","INFERENCE",4,"0xB6D8"),
 ("isc_base_mult","0xD14C","Idle-air base multiplier vs R30 (R18.1 set)","air","byte",False,False,"R30 (0xFF loaded at 0xAAC6 on this path)","counts",1,"counts","Y to R20, then x the 0xD20A cell >> 2 (0xAB0F). 0xD13A when R18.1 is clear. Like VET1 'Idle-air table multiplier vs R1a'.","INFERENCE",4,"0xAAD3"),
 ("isc_rpm_adder","0xD186","Idle-air adder vs RPM (to 0x0468)","air","word",False,False,"RPM x 4 (Ra4)","counts",1,"counts","When R18.0 (0xAB44): R1a = this + 0xD19E(ACT), + R20; R1a to 0x0468 ([R70+e8]). Flat 0. A/B: flat +400 moved 0x0468 144 to 544, 0x014C 2560 to 3360, Rb0 14720 to 17024 (idle).","FACT",4,"0xAB4E"),
 ("isc_act_term","0xD19E","ACT idle-air term (to 0x0468)","air","word",True,False,"ACT (Ra8, sign-extended to R1c)","counts",1,"counts","Added to R1a when Re4.2 is clear (0xAB54-0xAB5E); 0x0468 read 144. As VET1 'ACT idle-air term'.","INFERENCE",4,"0xAB5E"),
 ("decel_0150","0xD15E","Decel term vs word 0x0150","air","word",False,False,"Word 0x0150","counts",1,"counts","Flat 246. 0x0150 is the capped R1c written at 0xAD8B (0x0150 read 0 idle, 1851 part, 4331 WOT; moved with 0xC0B4 +40). Like VET1 'Decel term vs word 0x0152'.","INFERENCE",4,"0xACAE"),
 ("decel_rpm_mult","0xCDB6","RPM multiplier on the decel term (0xACDE)","air","word",False,False,"RPM x 4 (Ra4)","counts",1,"counts","x R3c (0xACDE). Flat 17333.","INFERENCE",4,"0xACDE"),
 ("decel_cap_rpm","0xD29A","Limit vs RPM above R40 (cap on 0x0150)","air","word",False,False,"Ra4 - R40 (R14)","counts",1,"counts","To R30 (0xACF0), the cap on R1c at 0xAD1E-0xAD23. Like VET1 'Term vs RPM above R40'.","INFERENCE",4,"0xACF0"),
 ("decel_04ef_mult","0xD2B6","Multiplier vs byte 0x04EF (0xACFA)","air","byte",False,False,"Byte 0x04EF","counts","1/128","ratio","Flat 128 (1.0). 0x04EF also feeds 0xC8B2/0xC8BE (0x92C0-0x92D0) and 0xCA58; not traced (VSS-like, INFERENCE weak).","INFERENCE",4,"0xACFA"),
 ("decel_rpm_adder","0xCDCA","Adder vs RPM above R40 (to R1c)","air","word",False,False,"Ra4 - R40 (R14)","counts",1,"counts","R1c = R3e + Y, capped by R30 (0xAD1A-0xAD23). Census: read in part and decel. As VET1 'Adder vs RPM above R40 (to R1c)'.","INFERENCE",4,"0xAD1A"),
 ("decel_cap_r3c","0xD1B6","Limit on R1c (to 0x0150)","air","word",False,False,"R3c","counts",1,"counts","R1c capped by Y, stored to 0x0150 (0xAD83-0xAD8B). As VET1 'Limit on R1c (to 0x0152)'.","INFERENCE",4,"0xAD83"),
 ("isc_term_014a","0xD122","Idle-air term vs word 0x014A (to 0x0464)","air","word",True,True,"Word 0x014A","counts",1,"counts","To 0x0464 ([R70+e4]) and R42; R20 += R42 (0xAFC3-0xAFE0). Flat 0. Like VET1 'Idle-air term vs word 0x014C (to 0x0478)'.","INFERENCE",4,"0xAFC3"),
 ("isc_term_diff","0xD10A","Idle-air term vs 0x0462 - 0x014A (to 0x0466)","air","word",True,True,"0x0462 - 0x014A (R30)","counts",1,"counts","To 0x0466 ([R70+e6]); added to R42 (0xAFCA-0xAFDD). Flat 0. Like VET1 'Idle-air term vs 0x0476 - 0x014C (to 0x047A)'.","INFERENCE",4,"0xAFD9"),
 ("isc_bp_term","0xD202","Idle-air term vs BP (0x0757)","air","byte",False,False,"BP byte (0x0757)","counts",16,"counts","Y << 4 subtracted from the idle-air sum R20 (0x014C), less [Rf6+7a], x 0xEF / [R74+97] (scall 0xB082), capped [Rf6+7c], to 0x0320 (0xB003-0xB022). Y = 0 at 239, so the A/B (flat 0) moved nothing. As VET1 'Idle-air term vs BP (0x0757)'.","INFERENCE",4,"0xB003"),
 ("isc_rpm_div","0xC846","RPM divisor (0x03A8 = load / f(RPM))","air","word",False,False,"RPM x 4 (Ra4)","counts",1,"counts","0x03A8 = (0x031C << 15) / Y, then scall 0xB082 (0xB02D-0xB040). 0x03A8 read 11947 idle, 7521 part, 37118 WOT.","FACT",4,"0xB02D"),
 ("iscd_row_0320","0xD0D4","Idle-air demand 0x0320 to row (ISC duty 0xD25E)","air","word",False,False,"Idle-air demand (0x0320)","counts","1/256","row","To R30 (0xB04B), the row of 0xD25E. 0x0320 read 1864 idle, 3714 part, 6194 WOT; moved with the 0xC0B4, 0xD0FC, 0xD186 pokes.","FACT",4,"0xB04B"),
 ("iscd_col_03a8","0xD0B4","Word 0x03A8 to column (ISC duty 0xD25E)","air","word",False,False,"Word 0x03A8","counts","1/256","column","To R32 (0xB055), the column of 0xD25E.","FACT",4,"0xB055"),
 ("load_thr_rpm_e7","0xD382","Load threshold vs RPM (Re7.7)","fuel","word",False,False,"RPM x 4 (Ra4)","counts",1,"counts","Compared with load 0x031C (0xB782); Re7.7 and byte 0x0139 follow. Flat 0.","INFERENCE",5,"0xB782"),
 ("load_thr_ect_e2","0xC92A","Load threshold vs ECT (Re2.7)","fuel","word",True,False,"ECT (Ra7, sign-extended to R3c)","counts",1,"counts","Word 0x031E <= Y sets Re2.7; hysteresis [Rf4+38] (0xB7BB-0xB7D0). Flat 62259.","INFERENCE",5,"0xB7BB"),
 ("load_thr_rpm_db6","0xC946","Load threshold vs RPM (Rdb.6)","fuel","word",False,False,"RPM x 4 (Ra4)","counts",1,"counts","Word 0x031E <= Y sets Rdb.6; hysteresis [Rf4+38] (0xB7DA-0xB7F2). Falls from 52429 below 2250 rpm to 24576 from 6500 rpm.","INFERENCE",5,"0xB7DA"),
 ("load_thr_rpm_db5","0xC962","Load threshold vs RPM (Rdb.5)","fuel","word",False,False,"RPM x 4 (Ra4)","counts",1,"counts","Compared with load 0x031C, sets Rdb.5; hysteresis [Rf4+3a] (0xB805-0xB81A). Flat 0.","INFERENCE",5,"0xB805"),
]
assert len(TB)+len(FN)==48, len(TB)+len(FN)
for i,a,n,g,w,xs,ys,xn,xu,ysc,yu,no,l,sec,ret in FN:
    out+=[f"[function.{i}]",f"addr         = {q(a)}",f"name         = {q(n)}",f"group        = {q(g)}",f"width        = {q(w)}",f"x_signed     = {str(xs).lower()}",f"y_signed     = {str(ys).lower()}",f"x_name       = {q(xn)}","x_scale      = 1",f"x_unit       = {q(xu)}",
          "y_scale      = "+(q(ysc) if isinstance(ysc,str) else str(ysc)),f"y_unit       = {q(yu)}","y_decimals   = "+("2" if isinstance(ysc,str) else "0"),f"note         = {q(no)}",f"label        = {q(l)}"]
    if l=="FACT": out.append('field_labels = { name = "INFERENCE" }')
    out+=[f"src          = {q(f'{T} section {sec}; return {ret}')}",""]
open(S+"/def-3.toml","w").write("\n".join(out))
