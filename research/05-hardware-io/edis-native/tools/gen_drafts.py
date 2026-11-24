# Generates the draft ledger fragments for the native EDIS strategies.
import os, sys
OUT = sys.argv[1]
# ad8 and ad9 both feed the thermistor curve (FACT, vary runs); which is coolant and which is air
# comes from A9L's layout (ECT ch8, ACT ch9), so the role split is INFERENCE.
ECT = ("ect", "ad:8", "INFERENCE", "ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout")
ACT = ("act", "ad:9", "INFERENCE", "ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout")
# GUFB (A9L) runs its CID handler on HSI5 and its VSS handler on HSI6. These strategies call the
# handler given the CID role on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listings).
HSI_NOTE = {
 "vss": "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is.",
 "cid": "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is.",
}
SAW_ALIAS_NOTE = "Alias spout: with the type byte at 0-3 the same pin carries a TFI-like output instead of the SAW (FACT, poke runs); what that output drives, and whether a TFI decode reads it as SPOUT, is UNKNOWN."
THERM = [[255, 236], [232, 236], [224, 251], [209, 10], [184, 23], [73, 67], [37, 90], [20, 111], [13, 127], [0, 127]]

S = {
 "ANY1": dict(key="v3-58665f2f", note="ANY1.md", image="eecanalyzer/ANY1/ANY1.bin", tick=None,
   sel=("0xD712", 4, "decode 0x25E3-0x2613; SAW branch 0x58CC; poke runs: 00-03 no SAW, 04, 05, FF SAW"),
   pipsc=("0xD71F", 6), ppr=3, saw="hso:5",
   maf=("0xC02A", "Rf0 + 0x2A at 0x20A2; Vmaf code 0x5D23-0x5D3C", [[65535, 2840], [20480, 2840], [18842, 2301], [18022, 2060], [17203, 1838], [16384, 1632], [15565, 1443], [14746, 1269], [13926, 1110], [13107, 965], [12288, 867], [11469, 715], [10650, 607], [9830, 511], [9011, 426], [8602, 387], [8192, 351], [7782, 316], [7373, 284], [6963, 262], [6554, 227], [6144, 201], [5734, 177], [5325, 155], [4915, 135], [4506, 116], [3584, 77], [3072, 64], [2048, 38], [0, 38]]),
   therm=("0xC2D8", "byte lookup returning to 0x64B4; ad8 and ad9 move its input"),
   dead=("0xCB78", "call 0x6853, inline 0x46B2; input 0x0366 = Vbat x 16; x 0x0D06 at 0x6863", [[255, 21], [224, 21], [208, 24], [192, 29], [176, 35], [160, 42], [128, 70], [120, 82], [112, 157], [96, 181], [0, 181]]),
   inj=["hso:6", "hso:7"], inj_src="two channels, each one pulse per revolution, set together (bank fire, INFERENCE)",
   banks=[0, 0], cyls=[3, 3],
   hsi=[("pip","hsi:0","FACT","dispatch bit 0 -> 0x531C"),("bp","hsi:2","INFERENCE","period handler 0x4951-0x4967, A9L's BP shape; base mask 0x85"),("vss","hsi:5","INFERENCE","rising-edge count and timestamp pairs 0x492B-0x4951, run on HSI bit 5; enabled by 0xC2EE = 1"),("cid","hsi:6","INFERENCE","handler 0x576B, called on HSI bit 6 (0x490A), tests PIPsC = 4 and the sync bits; disabled (0xD715 = 0)"),("idm","hsi:7","INFERENCE","handler 0x44CA measures edges when R4F.4 (EDIS) is set")],
   driven_hsi=["pip","bp","vss","idm"],
   ad=[("vcal","ad:1","INFERENCE","A9L layout; moves the MAF and Vbat results"),("vpwr","ad:2","FACT","Vbat x 16 byte 0x0366: 0x6F at 0x100 counts, 0xDF at 0x200"),("maf","ad:6","FACT","Vmaf = ad6 x 0x2800 / VCAL at 0x5D23"),("tp","ad:7","INFERENCE","A9L layout; moves the load-axis lookups"),ECT, ACT,("ego1","ad:11","INFERENCE","A9L layout")],
   no_ad="ad0 (TAR) and ad5 (EGO2) are not converted (FACT); ad3, ad4, ad10, ad12 and ad15 are converted, roles UNKNOWN"),
 "GHAJ0": dict(key="v3-39262206", note="GHAJ0-ANTI.md", image="eecanalyzer/GHAJ0/ANTI.bin", tick=None,
   sel=("0xCF36", 4, "0x5FFB-0x6007 cmpb R53,4 sets R93.2; SAW branch 0x667E; poke runs: 00-03 no SAW, 04, 05, FF SAW"),
   pipsc=("0xCF4A", 4), ppr=2, saw="hso:8",
   maf=("0xC020", "Rf0 + 0x20 at 0x8B8B; Vmaf code 0x6D73-0x6D84; fuel and spark follow ad6", [[65535, 2951], [20480, 2951], [18432, 2104], [17408, 1821], [15565, 1357], [14746, 1175], [13926, 1025], [13107, 892], [12288, 763], [11469, 649], [10650, 553], [9830, 468], [9011, 392], [8602, 358], [8192, 321], [7782, 290], [6963, 235], [6554, 210], [6144, 187], [5734, 163], [5325, 144], [4915, 128], [4096, 98], [3277, 70], [2458, 49], [1229, 26], [410, 21], [0, 0]]),
   therm=("0xC1B0", "byte lookup returning to 0x8452; ad8 and ad9 move its input"),
   dead=("0xCD6C", "call 0x889F, inline 0x45CE; input 0x0337 = Vbat x 16; x 0x0D06 at 0x88AF", [[255, 16], [240, 16], [224, 20], [208, 23], [160, 39], [128, 59], [112, 88], [0, 88]]),
   inj=["hso:0", "hso:1", "hso:2", "hso:3"], inj_src="sequential, set in the order 0, 2, 3, 1 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-4-2)",
   banks=[0, 0, 0, 0], cyls=None,
   hsi=[("pip","hsi:0","FACT","dispatch bit 0 -> 0x5FF8"),("bp","hsi:2","INFERENCE","period handler 0x65BA, A9L's BP shape; enabled by 0xC1E4 = 1; FACT: without edges here ANTI does not fuel"),("vss","hsi:5","INFERENCE","filtered period 0x654F, called on HSI bit 5 (0x5671); enabled by 0xC1C6 = 1"),("cid","hsi:6","INFERENCE","0x64EB, called on HSI bit 6 (0x566B), counts against PIPsC x 32; enabled by 0xCF3A = 1"),("idm","hsi:7","INFERENCE","0x5170 measures the edge when the type byte is 4")],
   driven_hsi=["pip","bp","vss","idm"],
   ad=[("vcal","ad:1","INFERENCE","A9L layout"),("vpwr","ad:2","FACT","Vbat x 16 byte 0x0337"),("maf","ad:6","FACT","Vmaf code 0x6D73"),("tp","ad:7","INFERENCE","A9L layout"),ECT, ACT,("ego1","ad:11","INFERENCE","A9L layout")],
   no_ad="ad0 and ad5 are not converted (FACT); ad3, ad4, ad10, ad12 and ad15 are converted, roles UNKNOWN"),
 "VET1": dict(key="v3-50a1cbf8", note="VET1.md", image="eecanalyzer/VET1/VET1.BIN", tick=None,
   sel=("0xC9FE", 4, "0x6006-0x6012 cmpb R53,4 sets R93.2; SAW branch 0x65EF; poke runs: 00-03 no SAW, 04, 05, FF SAW"),
   pipsc=("0xCA12", 6), ppr=3, saw="hso:8",
   maf=("0xBE22", "Rf0 + 0x22 at 0x830C; Vmaf code 0x6BBB-0x6BCC", [[65535, 2983], [20480, 2983], [18842, 2416], [18022, 2163], [17203, 1930], [16384, 1714], [15565, 1515], [14746, 1332], [13926, 1165], [13107, 1013], [12288, 876], [11469, 751], [10650, 637], [9830, 537], [9011, 447], [8602, 406], [8192, 369], [7782, 332], [7373, 298], [6963, 267], [6554, 238], [6144, 211], [5734, 186], [5325, 163], [4915, 142], [4506, 122], [4096, 104], [3072, 67], [2048, 40], [0, 0]]),
   therm=("0xC0E0", "byte lookup returning to 0x7C08; ad8 and ad9 move its input"),
   dead=("0xC892", "call 0x80DF, inline 0x452A; input 0x0329 = Vbat x 16; x 0x0D06 at 0x80EF", [[255, 16], [208, 16], [192, 22], [176, 27], [160, 36], [144, 48], [128, 66], [120, 82], [112, 104], [96, 133], [0, 133]]),
   inj=["hso:0","hso:1","hso:2","hso:3","hso:4","hso:5"], inj_src="sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)",
   banks=[0]*6, cyls=None,
   hsi=[("pip","hsi:0","FACT","dispatch bit 0 -> 0x6003"),("vss","hsi:5","INFERENCE","0x6543, called on HSI bit 5 (0x56DF): edge count, timer reset and timestamps, the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xC0F6 = 1"),("cid","hsi:6","INFERENCE","0x64DF, called on HSI bit 6 (0x56D9), counts against PIPsC x 32 as ANTI's; enabled by 0xCA02 = 1"),("idm","hsi:7","INFERENCE","0x51F0, ANTI's IDM shape")],
   driven_hsi=["pip","vss","idm"],
   ad=[("vcal","ad:1","INFERENCE","A9L layout"),("vpwr","ad:2","FACT","Vbat x 16 byte 0x0329"),("maf","ad:6","FACT","Vmaf code 0x6BBB"),("tp","ad:7","INFERENCE","A9L layout"),ECT, ACT,("ego1","ad:11","INFERENCE","A9L layout")],
   no_ad="ad0 and ad5 are not converted (FACT); no BP input: the HSI2 handler 0x6562 is disabled (0xC100 = 0)"),
 "CZAW0-T4J1": dict(key="v3-e708e5b1", note="CZAW0.md", image="eecanalyzer/CZAW0/T4J1.BIN", tick=None,
   sel=None, pipsc=("0xE6F6", 6), ppr=3, saw="hso:8",
   maf=("0xD9A6", "Rf0 + 0x14 at 0x20E3; Vmaf code 0x68FF-0x6910", [[65535, 3556], [20480, 3556], [19456, 3133], [18432, 2792], [17408, 2382], [16384, 2087], [15565, 1828], [14746, 1585], [13926, 1370], [13107, 1166], [12288, 1005], [11469, 853], [10650, 715], [9830, 588], [9011, 481], [8192, 384], [7373, 311], [6554, 249], [5734, 195], [4915, 148], [4096, 106], [3686, 89], [3277, 74], [1638, 32], [0, 0]]),
   therm=("0xDBA6", "byte lookup returning to 0x77AA; ad8 and ad9 move its input"),
   dead=("0xE548", "call 0x7C07, inline 0x47C0; input 0x032E = Vbat x 16; x 0x0D06 at 0x7C17", [[255, 26], [208, 35], [192, 40], [176, 46], [160, 54], [128, 83], [96, 240], [0, 240]]),
   inj=["hso:0","hso:1","hso:2","hso:3","hso:4","hso:5"], inj_src="sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)",
   banks=[0]*6, cyls=None,
   hsi=[("pip","hsi:0","FACT","dispatch bit 0 -> 0x6312"),("ki","hsi:1","INFERENCE","flag only; enabled by 0xEA6F = 1"),("bp","hsi:2","INFERENCE","period handler 0x66CA, A9L's BP shape; base mask 0x8D"),("sti","hsi:3","INFERENCE","0x570A, run only when R9C.2; base mask"),("vss","hsi:5","INFERENCE","0x66A8, called on HSI bit 5 (0x56AC), the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDBBC"),("cid","hsi:6","INFERENCE","0x665F, called on HSI bit 6 (0x56B2), counts against PIPsC x 16, the shape of A9L's HSI5 (CID) handler 0x29CE; always enabled"),("idm","hsi:7","INFERENCE","0x51F6, the EDIS IDM shape")],
   driven_hsi=["pip","bp","vss","idm"],
   ad=[("tar","ad:0","INFERENCE","A9L layout; converted"),("vcal","ad:1","INFERENCE","A9L layout"),("vpwr","ad:2","FACT","Vbat x 16 byte 0x032E"),("sccs","ad:4","INFERENCE","A9L layout"),("ego2","ad:5","INFERENCE","A9L layout"),("maf","ad:6","FACT","Vmaf code 0x68FF"),("tp","ad:7","INFERENCE","A9L layout"),ECT, ACT,("nds","ad:10","INFERENCE","A9L layout"),("ego1","ad:11","INFERENCE","A9L layout"),("evp","ad:12","INFERENCE","A9L layout")],
   no_ad="every channel 0-12 is converted (FACT); ad3 role UNKNOWN"),
}
S["CZAW0-W4D2"] = dict(S["CZAW0-T4J1"], key="v3-8c36ca25", image="eecanalyzer/CZAW0/W4D2.bin",
   tick=("2.0", "x0x8000 at 0x680F and x0x0FA0 at 0x7C17 where T4J1 has x0x6AAB and x0x0D06; every other difference from T4J1 is a timing constant x 1.2"),
   maf=("0xD9A6", "Rf0 + 0x14 at 0x20E3; Vmaf code 0x68FF-0x6910; Y is T4J1's / 1.2", [[65535, 2964], [20480, 2964], [19456, 2620], [18432, 2319], [17408, 1984], [16384, 1739], [15565, 1525], [14746, 1321], [13926, 1142], [13107, 971], [12288, 838], [11469, 711], [10650, 597], [9830, 490], [9011, 402], [8192, 320], [7373, 260], [6554, 208], [5734, 162], [4915, 123], [4096, 88], [3686, 74], [3277, 62], [1638, 26], [0, 0]]),
   dead=("0xE548", "call 0x7C07, inline 0x47C0; input 0x032E = Vbat x 16; x 0x0FA0 at 0x7C17 (2.0 us ticks)", [[255, 26], [208, 35], [192, 40], [176, 46], [160, 54], [128, 83], [96, 240], [0, 240]]))
S["CZAJL"] = dict(key="v3-ca477338", note="CZAJL-DZA1.md", image="eecanalyzer/CZAJL/DZA1.bin",
   tick=("2.0", "x0x8000 at 0x5FC4 and x0x0FA0 at 0x7170"),
   sel=None, pipsc=("0xE560", 8), ppr=4, saw="hso:8",
   maf=("0xD814", "Rf0 + 0x14 at 0x20D4; Vmaf code 0x60B4-0x60C5", [[65535, 3348], [20476, 3348], [19456, 2875], [18432, 2455], [17408, 2081], [16384, 1752], [15565, 1517], [14746, 1306], [13926, 1137], [13107, 983], [12288, 828], [10650, 574], [9830, 473], [9011, 370], [8602, 326], [7782, 260], [6554, 186], [5734, 145], [4915, 105], [4096, 74], [3686, 65], [3277, 51], [2867, 43], [2458, 32], [0, 32]]),
   therm=("0xD9FC", "byte lookup returning to 0x6E5E; ad8 and ad9 move its input"),
   dead=("0xE3B4", "call 0x7160, inline 0x47C2; input 0x032A; x 0x0FA0 at 0x7170", [[255, 19], [240, 19], [208, 25], [176, 33], [160, 39], [128, 57], [96, 105], [0, 105]]),
   inj=["hso:%d" % i for i in range(8)], inj_src="sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)",
   banks=[0] * 8, cyls=None,
   hsi=[("pip","hsi:0","FACT","dispatch bit 0 -> 0x5AE5"),("ki","hsi:1","INFERENCE","flag only; enabled by 0xE8B7 = 1"),("bp","hsi:2","INFERENCE","period handler 0x5E80; base mask 0x8D"),("sti","hsi:3","INFERENCE","0x4E00; base mask"),("vss","hsi:5","INFERENCE","0x5E5E, called on HSI bit 5 (0x4DB6), the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDA12 = 1"),("cid","hsi:6","INFERENCE","0x5E15, called on HSI bit 6 (0x4DBC), the shape of A9L's HSI5 (CID) handler 0x29CE; always enabled"),("idm","hsi:7","INFERENCE","0x48FC, the EDIS IDM shape")],
   driven_hsi=["pip","bp","vss","idm"],
   ad=S["CZAW0-T4J1"]["ad"][:2] + [("vpwr","ad:2","FACT","ad2 moves byte 0x032A, the dead-time input")] + S["CZAW0-T4J1"]["ad"][3:],
   no_ad="every channel 0-12 is converted (FACT); ad3 role UNKNOWN")
S["CZAJL"]["ad"] = [(n, p, l, s.replace("0x68FF", "0x60B4")) for (n, p, l, s) in S["CZAJL"]["ad"]]

def arr(v): return "[" + ", ".join("[%d, %d]" % (a, b) for a, b in v) + "]"
def q(s): return '"' + s.replace('"', "'") + '"'

for name, d in S.items():
    n = d["note"]
    src = lambda t: q("research/05-hardware-io/edis-native/%s: %s" % (n, t))
    L = []
    L.append("# Draft ledger entries for %s (strategy %s, reference image %s)." % (name, d["key"], d["image"]))
    L.append("# Not a ledger: [identity], [members.*], [profile] and the readings, bench and self-test")
    L.append("# sections are still to be written. Keys marked 'proposed' need the format change in")
    L.append("# emulator/docs/plans/ignition-edis.md, 'Proposal for E4'. reference arrays are raw ROM values.")
    L.append("")
    if d["sel"]:
        a, v, why = d["sel"]
        L += ["[scalar.ign_type]", 'name      = "Ignition type"', 'addr      = "%s"' % a, 'width     = "byte"', "signed    = false", "scale     = 1", 'unit      = ""', "reference = %d" % v, 'label     = "FACT"', "src       = " + src("section 1: " + why), ""]
    a, v = d["pipsc"]
    L += ["[scalar.pipsc]", 'name      = "PIPsC"', 'addr      = "%s"' % a, 'width     = "byte"', "signed    = false", "scale     = 1", 'unit      = ""', "reference = %d" % v, 'label     = "FACT"', "src       = " + src("section 2: PIPs per engine cycle; launch-table and RPM-constant index"), ""]
    a, why, ref = d["maf"]
    ys = "0.38016" if d["tick"] else "0.3168"
    L += ["[function.maf]", 'addr       = "%s"' % a, 'name       = "MAF transfer"', 'group      = "sensor"', 'width      = "word"', "x_signed   = false", "y_signed   = false", 'x_name     = "MAF signal"', 'x_scale    = "1/4096"', 'x_unit     = "V"', "y_scale    = %s" % ys, 'y_unit     = "kg/h"', "y_decimals = 1", 'role       = "maf.curve"', 'axes       = "as_role"', "reference  = " + arr(ref), 'label        = "FACT"', 'field_labels = { x_scale = "INFERENCE", y_scale = "INFERENCE", y_unit = "INFERENCE" }',
          "src          = " + src("section 5: " + why + ("; y_scale is A9L's 0.3168 x 1.2 for the 2.0 us tick, INFERENCE from W4D2's Y = T4J1's / 1.2" if d["tick"] else "; y_scale and unit are A9L's, INFERENCE")), ""]
    a, why = d["therm"]
    L += ["[function.thermistor]", 'addr       = "%s"' % a, 'name       = "ECT / ACT thermistor"', 'group      = "sensor"', 'width      = "byte"', "x_signed   = false", "y_signed   = true", 'x_name     = "Sensor input"', "x_scale    = 4", 'x_unit     = "A/D counts"', "y_scale    = 2", 'y_unit     = "°F"', "y_decimals = 0", 'role       = "thermistor.curve"', 'axes       = "through_input_network"', 'y_si       = "degF"', "reference  = " + arr(THERM), 'label        = "FACT"', 'field_labels = { y_scale = "INFERENCE", y_unit = "INFERENCE" }', "src          = " + src("section 5: " + why + "; the bytes are A9L's 0x8DB0, its scales INFERENCE here"), ""]
    a, why, ref = d["dead"]
    L += ["[function.injector_offset]", 'addr       = "%s"' % a, 'name       = "Injector offset vs battery"', 'group      = "fuel"', 'width      = "byte"', "x_signed   = false", "y_signed   = false", 'x_name     = "Battery"', 'x_scale    = "1/16"', 'x_unit     = "V"', "y_scale    = 0.03125", 'y_unit     = "ms"', "y_decimals = 3", 'role       = "injectors.dead_time"', 'axes       = "as_role"', "reference  = " + arr(ref), 'label        = "FACT"', 'field_labels = { x_scale = "INFERENCE" }', "src          = " + src("section 5: " + why + "; 31.25 us per count by that constant"), 'note         = "That this is the injector dead time is INFERENCE (A9L\'s injector offset has the same input, scale and shape)."', ""]
    L.append("[signals]")
    for (s_, p, l, w) in d["hsi"]:
        nt = ", note = %s" % q(HSI_NOTE[s_]) if s_ in HSI_NOTE else ""
        L.append("%-6s = { pin = %s, display = %s, label = %s, src = %s%s }" % (s_, q(p), q(s_.upper()), q(l), src("pin map: " + w), nt))
    sa = ', aliases = ["spout"]' if d["sel"] else ""
    sn = ", note = %s" % q(SAW_ALIAS_NOTE) if d["sel"] else ""
    L.append("%-6s = { pin = %s%s, label = %s, src = %s%s }" % ("saw", q(d["saw"]), sa, q("FACT"), src("section 3: SAW command table and runs"), sn))
    for i, p in enumerate(d["inj"]):
        L.append("%-6s = { pin = %s, label = %s, src = %s }" % ("inj%d" % (i + 1), q(p), q("FACT"), src("pin map: " + d["inj_src"])))
    for (s_, p, l, w) in d["ad"]:
        L.append("%-6s = { pin = %s, display = %s, label = %s, src = %s }" % (s_, q(p), q(s_.upper()), q(l), src("pin map: " + w)))
    L.append("# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). " + d["no_ad"] + ".")
    L.append("")
    L.append("[plant]")
    L.append("injector_banks = { v = %s, label = %s, src = %s }" % (d["banks"], q("INFERENCE"), src("fuel-side banks: " + ("one EGO channel converted (ad11; ad5 is not)" if "ego2" not in [x[0] for x in d["ad"]] else "ego1 and ego2 are converted, but which injectors feed which sensor is UNKNOWN, so one bank"))))
    if d["cyls"]:
        L.append("injector_cylinders = { v = %s, label = %s, src = %s }  # proposed" % (d["cyls"], q("INFERENCE"), src("two channels for six cylinders, each one pulse per revolution (FACT); three cylinders each")))
    L.append("driven_hsi     = { v = %s, label = %s, src = %s }" % (str(d["driven_hsi"]).replace("'", '"'), q("INFERENCE"), src("HSI mask (FACT); line roles from handler shapes")))
    dad = [x[0] for x in d["ad"]]
    L.append("driven_ad      = { v = %s, label = %s, src = %s }" % (str(dad).replace("'", '"'), q("INFERENCE"), src("A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT")))
    L.append("pips_per_rev   = { v = %d, label = %s, src = %s }" % (d["ppr"], q("FACT"), src("section 2: PIPsC %d" % d["pipsc"][1])))
    if d["tick"]:
        t, why = d["tick"]
        # The HSO tick is 12 states, so a 2.0 us tick is an 18 MHz crystal: a machine-wide quantity,
        # reserved as [machine] states_per_second (EEC-V V4), not a plant key.
        L.append("# Crystal: 18 MHz, a %s us HSO tick (FACT, research/05-hardware-io/edis-native/%s: %s). Not a key here:" % (t, n, why))
        L.append("# the crystal is [machine] states_per_second (EEC-V V4); [plant.ignition] hso_tick_us is refused.")
    L.append("")
    L.append("[plant.inputs]")
    L.append("maf_vcal_ratio = { v = 10240, label = %s, src = %s }" % (q("FACT"), src("Vmaf = MAF x 0x2800 / VCAL, as A9L")))
    L.append("# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)")
    L.append("# are A9L's network values and were not traced here; see the proposal's point (a).")
    L.append("")
    L.append("[plant.ignition]")
    if d["sel"]:
        a, v, why = d["sel"]
        L.append("output         = { v = %s, label = %s, src = %s }" % (q("saw"), q("FACT"), src("section 1: the reference image's ignition-type byte is %d, so it drives the SAW on %s" % (v, d["saw"]))))
        L.append('selector       = "scalar.ign_type"')
        L.append("edis_from      = { v = %d, label = %s, src = %s }" % (v, q("FACT"), src("section 1: " + why)))
    else:
        L.append("output         = { v = %s, label = %s, src = %s }" % (q("saw"), q("FACT"), src("section 1: no selector; the SAW table is loaded unconditionally before every call of the spark routine")))
    L.append('pips_per_cycle = "scalar.pipsc"')
    open(os.path.join(OUT, name + ".toml"), "w").write("\n".join(L) + "\n")
    print(name, len(L))
