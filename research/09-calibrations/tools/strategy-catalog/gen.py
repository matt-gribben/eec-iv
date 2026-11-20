#!/usr/bin/env python3
"""Generate research/09-calibrations/strategy-catalog.{tsv,md} from data.py."""
import os, re, sys, collections

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from data import EEC4, EEC5, F, U, I, X, C, NA  # noqa

REPO = sys.argv[1]
CAL = os.path.join(REPO, "research/09-calibrations")
PUB = os.path.join(CAL, "roms/public")
LABELS = {X, I, U, C}

FIELDS = ["strategy_name", "catch_codes", "vehicle", "years", "market", "engine_code", "displacement_l",
          "cylinders", "valves", "aspiration", "fuel_metering", "transmission", "box_code", "processor",
          "banks", "checksum", "ignition", "dcl", "duce", "pats", "emulator_support"]

# ------------------------------------------------------------------ sources
# id: (kind, title, location, what it gives)
SRC = collections.OrderedDict()
def S(i, kind, title, loc, what):
    SRC[i] = (kind, title, loc, what)

# repo
S("GOLD", "repo", "Identity golden file", "emulator/tests/data/identity-golden.tsv", "Scheme 3 strategy key of each of the 113 EEC-IV images; verdict Unknown for P3M (8065 code). Used for the key and images columns.")
S("CAT", "repo", "ROM catalogue", "research/09-calibrations/roms/public/catalog.tsv", "File paths, sizes, the A9L-style zero-sum checksum search and flags. Every EEC-V row says '8065 multi-bank (not validated)'.")
S("RD", "repo", "Public ROM README", "research/09-calibrations/roms/public/README.md", "Sources and Validation sections: the OpenEEC and kvitek descriptions (e.g. '1988 Thunderbird 2.3 turbo', '1985 Granada 2.8 V6, 8 KB', kvitek 'Mustang 89-93, E9ZF-12A650-AA'), the kvitek checksum failure, dantob = Australian Falcons.")
S("ID", "repo", "Strategy identity", "research/09-calibrations/strategy-identity.md", "§3 the grouping (113 images, 53 ids), patched copies and instruction counts; §4 calibration ids and layouts; §5 why the A9L definition applies to GUFB only.")
S("IGN", "repo", "Ignition by strategy", "research/09-calibrations/ignition-by-strategy.md", "Classes A-D (EDIS SAW, SAW present but off, TFI, UNKNOWN), PIPsC cylinder counts (with research/05-hardware-io/edis-research/cyl.tsv), SAW channels and calibration bytes.")
S("SW", "repo", "PIP sweeps", "research/05-hardware-io/edis-research/sweep_3_1500.tsv", "HSO events per PIP per channel in the last second of a PIP-only run at 1500 RPM (files sweep_2/3/4_1500.tsv). Read as the bench injector pattern (method below).")
S("DCL", "repo", "DCL by strategy", "research/06-diagnostics/dcl-research/dcl-by-strategy.md", "§1-2 per-strategy DCL/CART code, Go CART CCR value and address, the 9600 (CCR 0x92, DUCE 0940-096E) and 19200 (CCR 0x93, port 092F, no DUCE) designs; scan.tsv and scan-8065.tsv beside it.")
S("WS", "repo", "Window scan", "research/06-diagnostics/dcl-research/window-scan.md", "Window accesses per image, including the 'EEC-V (8065) images' section (DUCE/HLOS 0F40-0F6E; CCAQA's 0F00/0F01 accesses).")
S("T", "repo", "Tools and community tables", "research/07-tools-and-community/tables.md", "§3 BE bank rule, §4 Moates 2018 snapshot, §5 catch code to strategy ('A9L … 88–92'), §6 TunerPro XDF list ('T23B.xdf LA3/LB3 2.3 Turbo', 'LUX0.xdf DA1, DB1', NVMG8 'AU Falcon 5.0').")
S("EMU", "repo", "Emulator README", "emulator/README.md", "Status table: M6 (112 of 113 images pass the health check), table discovery (2-D in 113, 1-D in 96), identity, the A9L-only engine simulator, routines and EDIS, 'Ignition … on A9L only'.")
S("ENG", "repo", "A9L engine simulator notes", "research/05-hardware-io/engine-sim-a9l.md", "§6.2: Maf (0x250) is interpolated from curve 0x8DE2 on every PIP rise; the meter is on A/D ch6; Outinj = 1 (sequential).")
S("BLD", "repo", "Emulator build files", "emulator/definitions/builds/a9l-stock.toml", "a9l-stock.toml (engine ford-302-ho-1989) and t4j1-on-boa.toml (T4J1 as the Mondeo/BOA stand-in, still refused by the loader).")
S("SOF", "repo", "Strategy on a foreign engine", "emulator/docs/plans/evidence/engine-physics/strategy-on-foreign-engine.md", "CZAW0/T4J1 as the stand-in for the Mondeo and BOA; sequential injection INFERENCE.")
S("EV", "repo", "EEC-V plan", "emulator/docs/plans/eec-v.md", "Status and Proofs 1-5 (V1 8065 core; all 39 EEC-V checksums sum to zero; boots to the I/O-expander poll; P3M main loop with the watchdog off); §1.1 targets; §1.3 BOB layout; §3.2 M4 bank orders; §4 reference images (CBR2 is RZAU1 by its VID; MPON's VID edited by a tuner); §10 open questions 8 and 13.")
S("EVT", "repo", "EEC-V targets report", "emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md", "§1.1-1.5 BOB (raw fordscorpio quotes: 'The new engine code is BOB …', external EDIS module, ABAR0/ABAT0, AMOK) and §2 Mondeo (Mk1 EEC-IV before 08/1996).")
S("EVC", "repo", "EEC-V census", "emulator/docs/plans/evidence/eec-v/scan-all.txt", "Census walk counts (instructions per bank, ROMBANK counts) from reset and the 40 vectors; per-slot sha256 prefixes in survey.txt beside it; the census crate is in census/.")
S("CALR", "repo", "Calibrations README", "research/09-calibrations/README.md", "BOA targets 1GAA/1GAB/BABY (91GB-12A650-AA/AB/AC, EMA-100, 91-93, GTAS4 for 1GAA); EXIT, AMOK, CARD/QUIK/COSY, 7GYA, 8GHB.")
S("G1", "repo", "1GAA notes", "research/09-calibrations/1GAA/technical-notes.md", "1GAA technical notes and sources.md beside it (S5 sailorbob GTAS4; S8 Retro Rides EDIS-6; S9 the fordscorpio thread); one field report (Retro Rides): neither the 1GAA nor the BABY car in it had PATS.")
S("G1B", "repo", "1GAB notes", "research/09-calibrations/1GAB/technical-notes.md", "CONFLICT: some repair lists give the OE suffix AA for 1GAB.")
S("CMP", "repo", "BOA comparison", "research/09-calibrations/comparison.md", "1GAA vs 1GAB vs BABY side by side; BABY hardware-interchangeable with 1GAA per a field report.")
S("EDS", "repo", "EDIS euro notes", "research/10-sources/edis/msns-findedis-euro.txt", "'EDIS6 module up to 1995ish Mondeo V6 automatic'; 'The V6 Mondeo has a 6 post coil'.")
# this survey
S("SCAN", "run", "Catalogue ROM runs (2026-11-20)", "this file, section 'How the ROM columns were measured'", "Static shape scan for MAF-shaped curves and the checksum-preserving curve-scaling test, run on main 089278d for this catalogue; also the strings search for VID blocks. The raw output is not in the repo.")
S("ROM", "run", "Image bytes read directly", "research/09-calibrations/roms/public/", "VID text at the top of the VID bank, per-bank SHA-256 and copyright years, read from the images for this catalogue.")
S("GK", "none", "General knowledge", "no fetched source", "A widely known fact that no fetched source states. Always labelled INFERENCE.")
# web
S("MS", "web", "Moates: Ford strategies supported", "https://shop.moates.net/pages/ford-strategies-supported", "Three lists (Binary Editor, Derek Fenwick's definitions, EEC Editor .def list), 'REASONABLY up to date as of 2020'. Quoted lines such as 'GUFB (Fox body MAF – manual)', 'CBAZ0 – ’94/95 5.0L trucks and 3.8L Thunderbirds', 'CDAN6 – ’96/97 4.6L Grand Marquis, Crown Victoria, Towncar'.")
S("MX", "web", "Moates: box code to strategy cross reference", "https://shop.moates.net/pages/ford-box-code-strategy-vehicle-cross-reference and https://support.moates.net/ford-box-code-strategy-cross-reference/", "'A9L = GUFB (88-93 'Fox body' V8 mustang 5-speed)', 'A9P = GUF1 (… auto)', 'T4M0 = CBAZA', 'LLX4 = CDAN4 (96-97 Cobra 4.6L 32v)', 'RCX5 = CDAN4 (97 Tbird 3.8L v6)', 'SLL4 = CTBAE (96 5.0 explorer ??? )'.")
S("MC", "web", "Moates Strategies-to-Bins chart", "http://web.archive.org/web/20180820113057/http://support.moates.net:80/wp-content/uploads/2013/01/Strategies-to-Bins-Chart.xls", "Sheet 'Strategy vs Calibration' (Strategy, Code, Year, Model, Trim, Engine, Transmission, Comments), about 5,300 rows, last saved 2007-10-22. Some year ranges look like spreadsheet fill.")
S("CT", "web", "CoreTuning strategy list", "https://www.coretuning.net/StrategyList/StrategyList.csv", "8,399 rows (Model, SubType, Year, Filename, Catchword, Strategy, Interface); data behind https://www.coretuning.net/index.php/strategy.")
S("XA", "web", "xanthefin 'EEC-IV Lista'", "https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09", "Catch code, software, part number, module type, model, engine, year, notes; includes the BOA, Mondeo and Escort Cosworth rows. The page says 'List can contain some errors'.")
S("FS1", "web", "FS1 product pages", "https://www.fs1inc.com/ (one page per catch code, e.g. …-1997-ford-mustang-f6zf-12a650-ee-ggl4.html)", "Year, model, engine, transmission, emissions, part number, hardware code, module type 'FD-F11/FD-F12 (EEC-V)' per catch code (catalogue search fs1inc.com/catalogsearch/result/?q=<code>). A product exists for every US EEC-V catch code in this catalogue (CDAN4, CDAN6, CCAQA, CQAB1, RZAU1, RZASA), e.g. GLS0 F6PF-12A650-VA, RCX5 F6SF-12A650-AF, JJE1 F6PF-12A650-DFB (1996 Town Car), MRA0 4U7A-12A650-FSA, JHM1 3U7A-12A650-AMB, CBR2 4W7A-12A650-ACC. No product for MPON, which is not a catch code.")
S("MCD", "web", "Moates CDAN4 page", "https://shop.moates.net/pages/96-97-mustang-3-8l-4-6l-2v-gt-4-6l-4v-cobra-town-car-thunderbird-etc-cdan4-strategy", "'… EDIS coil packs backed by a 36-1 crank trigger wheel, sequential injection for up to 8 injectors, MAF air metering and an electronically controlled 4R70W 4 speed automatic transmission or Tremec 5 speed manual'; coverage of 3.8 V6, 4.6 2V and 4.6 4V.")
S("EA", "web", "EEC Analyzer free strategies", "https://www.eecanalyzer.net/index.php/free-strategies-calibrations", "Strategy folder grouping of the eecanalyzer files (CCAQA, CDAN4, CDAN6, CQAB1 and the not-imported CRAI8, CRAIC, CRAJ0, CVAE7, CVAF1 …). No vehicle text.")
S("CDX", "web", "CDAN4 definition workbook", "https://www.eecanalyzer.net/index.php/free-strategies-calibrations (file 'CDAN4', 61.52 KB)", "Config sheet ChecksumStart8=2000, ChecksumEnd8=FFFF, ChecksumStart1=2000, ChecksumEnd1=FEFF, BankCount=2, PCMType=EEC_112K; scalars MAF_HI_ER/MAF_LO_ER; HEGO bank 2, IMRC and transmission tables.")
S("DT", "web", "dantob/aus-eec at 1027e80", "https://github.com/dantob/aus-eec/tree/1027e802715988f450380705a98b27036f38dcbb", "About: 'commented disassembly for Australian 6 cylinder falcon eec IV-V'. 87DA/7DBC_dir.txt and 7DBC_cmt.txt, 93DA/3DBC_dir.txt (VE table and MAP scaler), NGIC9/BIN-DECODER.txt (per catch code engine, transmission, axle, trim) and NGIC9_dir.txt; repo copies of the NGIC9 files in emulator/docs/plans/evidence/eec-v/web/dl-dantob/.")
S("SPUD", "web", "AU Falcon SPUD project: PCM catch codes", "https://digi-ron.github.io/AU-Falcon-SPUD-Project/PCMBCM/PCM/CatchCodes/CatchCodes.html", "Catch code to series, transmission, engine and notes; 'considered incomplete indefinitely'; unconfirmed rule that 1*** and 2*** codes are S2/3 PCMs (Smartshield); S1 is Smartlock.")
S("FM", "web", "fordmods Falcon catch codes", "https://www.fordmods.com/ecu-fuel-system-eec-f21/ecu-catch-codes-t30186-500.html", "Forum list: '7DAC EA Wagon 'S Pack' MPFI, Manual, 3.9', '7DBC EA 3.9 MPFI Auto', '0DBF - EB Auto 3.9 MPI', '1DCD EB 4Spd Auto', '3DBC ED GLi/Fairmont Sedan', '3DAC - 1994 ED Falcon, manual', '3DAC - 1994 XG 4.0L Manual. with Smartlock'.")
S("TI", "web", "TI Performance tuning files", "https://www.tiperformance.com.au/library/tuning-files", "Falcon definitions and binaries per engine and transmission ('EA Falcon: 6 Cyl Auto, definition 7DBC, binary 7DBC'; 'EB-ED Falcon: 6 Cyl Auto, definition 3DBC'; '6 Cyl Manual, definition 3DAC').")
S("OE-LA3", "web", "OpenEEC EEC-IV_LA3 README", "https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_LA3/master/README.md", "'1988 Ford Thunderbird (2.3T): Manual Transmission, VAF/VAM Strategy, Factory turbo'.")
S("OE-X1L", "web", "OpenEEC EEC-IV_X1L README", "https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_X1L/master/README.md", "'1991 Ford Ranger (3.0): EFI-MA35G, Manual Transmission, Alpha-N Strategy'.")
S("OE-M0M2", "web", "OpenEEC EEC-IV_M0M2 README", "https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_M0M2/master/README.md", "'1990 Ford Ranger: EFI-MA35C, Manual Transmission, 'California' MAF Strategy, Dual plug'.")
S("OE-SD8A", "web", "OpenEEC EEC-IV_SD8A README", "https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_SD8A/6-3-19/README.md", "'1988 Ford Ranger: EFI-SD8A, Manual Transmission 2.3, Speed Density Strategy, Single plug, distributor fired'.")
S("OE-AA", "web", "OpenEEC EEC-IV_AA README", "https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_AA/master/README.md", "'1985 Ford Granada 5 speed manual 2.8 V6 (cologne engine)'; 'The FIRST UK Ford to have EEC-IV (as far as I know)'; 'no feedback EGO, no KAM'.")
S("PF1", "web", "passionford: tuning the EEC-IV ECU", "https://passionford.com/forum/ford-escort-rs-cosworth/314517-tuning-the-eec-iv-ecu.html", "sailorbob: 'a GHAJ0 strategy definition file … and the code from a small turbo Escort Cosworth 'ANTI' ecu'; 'The GGR chip is based upon the CARD binary file'.")
S("PF2", "web", "passionford post 4421081", "https://passionford.com/forum/4421081-post3.html", "'The difference between COSY ecu and ANTI ecu is the ANTI ecu has fixed a bug in the original coding. The CARD ecu fixes the same problem and also changes only a few bytes in these tables' (wastegate).")
S("PF3", "web", "passionford: ECU gurus question", "https://passionford.com/forum/technical-help-q-and-a/403573-ecu-gurus-question.html", "sailorbob: 'There's also meant to be two more, QUIK and TCA5'.")
S("WP-ESC", "web", "Wikipedia: Ford Escort RS Cosworth", "https://en.wikipedia.org/wiki/Ford_Escort_RS_Cosworth", "'From June 1994, the second generation model was produced featuring a smaller Garrett T25 turbocharger … the original Weber-Marelli IAW P8 installation was replaced by Ford EEC IV'; production 'February 1992 – January 1996'; infobox 'transmission = 5-speed Ferguson MT-75 manual', body 'an uprated five-speed gearbox as used in the Sierra Cosworth' with permanent four-wheel drive; '1,993 cc Cosworth YBP turbo I4 (1994–1996)' and elsewhere 'YPT'; 'single coil per cylinder'.")
S("WP-AU", "web", "Wikipedia: Ford Falcon (AU)", "https://en.wikipedia.org/wiki/Ford_Falcon_(AU)", "Search summary (not re-read raw): series dates 1998-2002, Intech engines, HP 'recalibrated EEC V', E-Gas LPG mixer, BTR M93LE and T5 gearboxes.")
S("WP-MUS", "web", "Wikipedia: Ford Mustang (fourth generation)", "https://en.wikipedia.org/wiki/Ford_Mustang_(fourth_generation)", "Search summary: 1996 GT SOHC 2V, Cobra DOHC 4V, 1996 V6 'new power train control module (PCM), the EEC-V', T-45 five-speed.")
S("WP-MAR", "web", "Wikipedia: Mercury Marauder", "https://en.wikipedia.org/wiki/Mercury_Marauder", "Search summary: 2003 revival, 302 hp 4.6 DOHC V8, 4R70W for 2003 and 4R75W for 2004, built at St. Thomas, Ontario.")
S("WP-DUR", "web", "Wikipedia: Ford Duratec V6 engine", "https://en.wikipedia.org/wiki/Ford_Duratec_V6_engine", "Search summary: Duratec 25, 2544 cc, 60° V6, introduced 1994, 170 hp; sequential multi-port injection.")
S("VIN", "web", "Wikibooks: Ford VIN codes", "https://en.wikibooks.org/wiki/Vehicle_Identification_Numbers_(VIN_codes)/Ford/VIN_Codes", "Raw rows for WMI 2ME (Mercury car), model codes M74/M75, engine codes W (4.6 SOHC 2V) and V (4.6 DOHC 4V), plant X (St. Thomas). The VINs in the VID blocks were decoded offline against this table; the decode is INFERENCE.")
S("M64", "web", "mercury64/EEC-IV_8061_PocketSim", "https://github.com/mercury64/EEC-IV_8061_PocketSim/tree/c4102a76e1ad5d4974609e1bb76e5c6e3cb02034", "Source of the mercury64 images; RZASA folder with RZASA_210517.xdf (categories 'Mass Air', 'Fuel Injector', '4 BANK Definition File FOR 256K 4BANK FILE'); A9L2 folder with GUFX_220418.xdf; BIGBERTHA folder with AHAC2_211230.xdf.")
S("SN", "web", "Stangnet thread 'EEC-V'", "https://stangnet.com/mustang-forums/threads/eec-v.778485/?amp=1", "Search summary: 'most of the 94-95 mustangs run on the EEC-IV … only the 3.8s did in 94 and 95'.")
S("FSF", "web", "fordscorpio forum: BOB wiring, PATS bypass", "https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Advice;action=display;num=1311583536", "Raw replies by one owner: #2 'there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module'; #12 'Common BOA's are BABY, 1GAA and 1GAB / My BOB ECU is EXIT, (1996 year with separate PATS Module), and a 1998 I have as a spare (still with separate PATS Module), is TACK'.")
S("FOC-M", "web", "obdtester FoCOM: Mondeo control units", "http://www.obdtester.com/focom-eculist/ford/mondeo", "Raw rows '2.5 Duratec-VE (EEC-V) 1996-1997', '2.5 Duratec-VE EEC-V MLF-427 1997', '… MLF-4G7 1998', '1.6 Zetec-E EFI … EEC-V … 1995-1998', '2.0 Zetec EEC-V 1995-1997'.")
S("FOC-S", "web", "obdtester FoCOM: Scorpio control units", "http://www.obdtester.com/focom-eculist/ford/scorpio", "Raw rows '2.9 V6 24V (EEC-V,MLE-221A) 1995-1996' and '2.9 V6 24V (EEC-V) 1998'.")
S("TP", "web", "TunerPro bin definitions", "https://tunerpro.net/downloadBinDefs.htm", "Search summary: the CDAN4 XDF is for 'full' binaries, 'only 256k 0189 EEC-V files'.")
S("IATN", "web", "IATN tech help 59/4659", "https://www.iatn.net/techhelp/59/4659/item", "Search summary only: a 1988 Turbo Coupe with a vane air meter.")

REPO_LINK = {k: v[2] for k, v in SRC.items() if v[0] == "repo"}

TAG_RE = re.compile(r"\[([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*)\]")

# ------------------------------------------------------------------ load repo data
def read_tsv(path):
    rows = []
    with open(path) as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            rows.append(line.rstrip("\n").split("\t"))
    return rows

gold = read_tsv(os.path.join(REPO, "emulator/tests/data/identity-golden.tsv"))
cat = read_tsv(os.path.join(PUB, "catalog.tsv"))
cat_hdr, cat = cat[0], cat[1:]
catd = {r[1]: r for r in cat}

by_key = collections.OrderedDict()
for p, scheme, strat, *_ in gold:
    assert scheme == "3"
    by_key.setdefault("v3-" + strat, []).append(p)
assert len(gold) == 113, len(gold)
assert len(by_key) == 53, len(by_key)
for p in (q for ps in by_key.values() for q in ps):
    assert os.path.exists(os.path.join(PUB, p)), p
    assert p in catd, p

eecv_paths = [r[1] for r in cat if r[0] == "eec-v"]
assert len(eecv_paths) == 39

# ------------------------------------------------------------------ fill rows
def short(p):
    return p.split("/", 2)[2] if p.startswith("eec-iv/eecanalyzer/") else p.split("/", 1)[1]

def cks_summary(paths):
    res = collections.OrderedDict()
    for p in paths:
        v = catd[p][4]
        m = re.search(r"cksum-OK (\S+)@(\S+)", v)
        k = f"{m.group(1)} @{m.group(2)}" if m else ("not found; no FF FA stub / vector rule fails" if "NO-STUB" in v else "not found")
        res.setdefault(k, []).append(short(p))
    parts = []
    for k, ps in res.items():
        if k.startswith("not found"):
            parts.append(f"table {k} in {', '.join(ps)}")
        else:
            parts.append(f"{k} sums to zero in {len(ps)} of {len(paths)}")
    return "; ".join(parts)

def size_summary(paths):
    c = collections.Counter(int(catd[p][2]) for p in paths)
    def kb(n):
        return f"{n // 1024} KB" + (f"+{n % 1024} B" if n % 1024 else "")
    return ", ".join(f"{kb(n)}" + (f" x{k}" if len(c) > 1 else "") for n, k in sorted(c.items()))

rows = []
for r in EEC4:
    assert r["key"] in by_key, r["key"]
    paths = by_key[r["key"]]
    r["family"] = "EEC-IV"
    r["images"] = paths
    r.setdefault("processor", F("8061", X, "GOLD", "EMU"))
    r.setdefault("banks", F(f"1 ({size_summary(paths)} image)", X, "CAT", "T"))
    if "checksum" not in r:
        extra = ""
        if r["key"] == "v3-2c550ab8f545f046":
            extra = "; kvitek/A9L.BIN word sum 8D90, 2 bytes differ from the other A9L copies at 0x72C3"
        r["checksum"] = F(cks_summary(paths) + extra, X, "CAT", "RD")
    r.setdefault("pats", F("UNKNOWN: no VID block in the image and no PATS routine identified", U, "SCAN"))
    r.setdefault("engine_code", F(U, U, "MS", "MC", "CT"))
    r.setdefault("valves", F(U, U, "MS", "MC", "CT"))
    rows.append(r)
assert len(rows) == 53 and len({r["key"] for r in rows}) == 53

used = set()
for r in EEC5:
    paths = [p for p in eecv_paths if r["match"](p)]
    assert paths, r["key"]
    used.update(paths)
    r["family"] = "EEC-V"
    r["images"] = paths
    r.setdefault("processor", F("8065", X, "EV", "CAT"))
    r.setdefault("pats", F("UNKNOWN: VID block present; no PATS byte identified for 112 KB images", U, "SCAN", "EV"))
    r.setdefault("engine_code", F(U, U, "MS", "MC", "CT"))
    r.setdefault("valves", F(U, U, "MS", "CT"))
    rows.append(r)
assert used == set(eecv_paths) and sum(len(r["images"]) for r in EEC5) == 39

# ------------------------------------------------------------------ checks
for r in rows:
    for f in FIELDS:
        assert f in r, (r["key"], f)
        v, l, t = r[f]
        assert l in LABELS, (r["key"], f, l)
        assert v.strip(), (r["key"], f)
        assert "\t" not in v and "\n" not in v, (r["key"], f)
        assert t, ("no source", r["key"], f)
        for s in t + TAG_RE.findall(v):
            assert s in SRC, ("undefined source", r["key"], f, s)
        if l == U:
            assert "UNKNOWN" in v, ("UNKNOWN label without UNKNOWN text", r["key"], f, v)
        if l == C:
            assert "|" in v, ("CONFLICT without both sides", r["key"], f, v)
    for n in r.get("notes", []):
        for s in TAG_RE.findall(n):
            assert s in SRC, ("undefined source in note", r["key"], s)

# ------------------------------------------------------------------ TSV
COLS = ["key", "family"]
for f in FIELDS:
    if f == "catch_codes":
        COLS += [f, f + "_label", "images"]
    else:
        COLS += [f, f + "_label"]
COLS.append("sources")

HEADER = """# Strategy catalogue: one row per public strategy. EEC-IV rows are keyed by identity scheme 3 (v3-...);
# EEC-V rows by census group (eecv-<strategy>), because 8065 code has no scheme-3 identity yet.
# Generated together with strategy-catalog.md by tools/strategy-catalog/gen.py (edit data.py and tail.md there,
# then run: python3 research/09-calibrations/tools/strategy-catalog/gen.py .). The md holds the method, the
# per-strategy notes, the conflicts, the targets with no image, and the source table for every source id below.
# Each descriptive column <field> has a <field>_label: FACT (a source or a run states it), INFERENCE
# (reasoned, a search summary, or general knowledge), UNKNOWN (searched, not found) or CONFLICT (sources
# disagree; the cell gives each side as 'A [src] | B [src]'). Multi-valued cells use '; '.
# Columns:
#   key               v3-<16 hex> (emulator/tests/data/identity-golden.tsv) or eecv-<group>
#   family            EEC-IV or EEC-V
#   strategy_name     Ford strategy name (e.g. GUFB, CDAN4)
#   catch_codes       catch (box) codes of the images, normally the file stem
#   images            image paths relative to research/09-calibrations/roms/public/, joined by '; '
#   vehicle           make and model the strategy is for; per-image differences in the cell
#   years             model years
#   market            country or region
#   engine_code       Ford engine code or engine family
#   displacement_l    litres
#   cylinders         cylinder count
#   valves            valves per cylinder
#   aspiration        naturally aspirated, turbocharged or supercharged
#   fuel_metering     air metering (MAF, speed density, vane, Alpha-N, LPG) and the bench injector pattern
#   transmission      manual or automatic, type where known
#   box_code          Ford 12A650 part number and module (hardware) type; the catch code is in catch_codes
#   processor         8061 or 8065
#   banks             memory banks and image size or file bank order
#   checksum          catalogue checksum result (EEC-IV: range @ table address; EEC-V: whole-bank sum)
#   ignition          TFI (SPOUT) or EDIS (SAW), HSO channel and calibration byte
#   dcl               DCL/CART code: absent, present but off, or on (9600 or 19200 design, Go CART CCR)
#   duce              DUCE (or HLOS) window use
#   pats              immobiliser evidence
#   emulator_support  what eec-emu does with the strategy today
#   sources           <field>=<id>,<id>; ... : source ids per field, defined in strategy-catalog.md
"""

def cell(r, c):
    if c in ("key", "family"):
        return r[c]
    if c == "images":
        return "; ".join(r["images"])
    if c == "sources":
        return "; ".join(f"{f}=" + ",".join(dict.fromkeys(r[f][2] + TAG_RE.findall(r[f][0]))) for f in FIELDS)
    if c.endswith("_label"):
        return r[c[:-6]][1]
    return r[c][0]

tsv_lines = [HEADER.rstrip("\n"), "\t".join(COLS)]
for r in rows:
    vals = [cell(r, c) for c in COLS]
    assert len(vals) == len(COLS)
    for v in vals:
        assert "\t" not in v and "\n" not in v
    tsv_lines.append("\t".join(vals))
tsv = "\n".join(tsv_lines) + "\n"

# ------------------------------------------------------------------ counts
def count(rs, f):
    c = collections.Counter(r[f][1] for r in rs)
    return {l: c.get(l, 0) for l in (X, I, C, U)}

cnt_all = count(rows, "vehicle")
cnt4 = count(rows[:53], "vehicle")
cnt5 = count(rows[53:], "vehicle")

# ------------------------------------------------------------------ MD
here = os.path.join(REPO, "research/09-calibrations")
def link(path, text=None):
    full = os.path.join(REPO, path)
    assert os.path.exists(full), path
    rel = os.path.relpath(full, here)
    return f"[{text or path}]({rel})"

SECTIONS = collections.OrderedDict([
    ("eu", "European EEC-IV: Escort RS Cosworth and Granada"),
    ("fox", "Fox-body Mustang 5.0 MAF (GUFB, GUF1, GUFA)"),
    ("sd", "Mustang 5.0 speed density, 1987-88 (DC, LUX0)"),
    ("sn95", "1994-95 CBAZA and CBAZ0"),
    ("tbird", "Thunderbird, Cougar and Mark VIII"),
    ("truck", "F-series, Lightning and other trucks"),
    ("ranger", "Ranger and Explorer"),
    ("i4", "2.3 four-cylinder Mustang, Thunderbird and Merkur"),
    ("falcon", "Australian Falcon EEC-IV (dantob)"),
    ("unk", "Vehicle not identified, and P3M"),
    ("eecv", "EEC-V (8065) groups"),
])

FIELD_NAMES = {
    "strategy_name": "Strategy name", "catch_codes": "Catch codes", "vehicle": "Vehicle", "years": "Years",
    "market": "Market", "engine_code": "Engine code", "displacement_l": "Displacement (L)",
    "cylinders": "Cylinders", "valves": "Valves", "aspiration": "Aspiration", "fuel_metering": "Fuel metering",
    "transmission": "Transmission", "box_code": "Part no. / module", "processor": "Processor", "banks": "Banks",
    "checksum": "Checksum", "ignition": "Ignition", "dcl": "DCL / CART", "duce": "DUCE",
    "pats": "PATS", "emulator_support": "Emulator support",
}

def esc(s):
    return s.replace("|", "\\|")

def name_short(r):
    v = r["strategy_name"][0]
    s = re.split(r" \(| \[| \||;", v)[0]
    if s == "UNKNOWN":
        c = re.split(r" \(|,|;| \[", r["catch_codes"][0])[0].strip("'")
        s = f"UNKNOWN ({c})" if c != "UNKNOWN" else "UNKNOWN (MPON)"
    return s

def sum_ign(r):
    v = r["ignition"][0]
    for k in ("EDIS-4", "EDIS-6", "EDIS-8"):
        if v.startswith(k):
            return k
    if v.startswith("UNKNOWN"):
        return "UNKNOWN"
    if "vendor text" in v:
        return "EDIS + 36-1 (vendor)"
    if "SAW code present" in v or "SAW path" in v or "type byte" in v or "SAW guard" in v:
        return "SPOUT; SAW off"
    return "TFI"

def sum_dcl(r):
    v = r["dcl"][0]
    if v.startswith("9600"):
        return "9600"
    if v.startswith("19200"):
        return "19200"
    if v.startswith("none"):
        return "none"
    if v.startswith("CART code present, switched off"):
        return "off"
    if v.startswith("on;"):
        return "on (CART mode)"
    if v.startswith("code present"):
        return "code (not run)"
    if v.startswith("'unclear'"):
        return "unclear"
    return "no"

def sum_emu(r):
    v = r["emulator_support"][0]
    if v.startswith("full"):
        return "full"
    if v.startswith("EEC-V V1"):
        return "V1 core"
    return "load and run" + (" (2-D only)" if "2-D table discovery only" in v else "")

def sum_cyl(r):
    v, l, _ = r["cylinders"]
    s = re.sub(r"\s*\([^)]*\)", "", v)
    if l == C:
        s = "4 or 8"
    return f"{s} ({l[0] if l != C else 'C'})"

md = []
w = md.append
w("# Strategy catalogue: every public EEC-IV and EEC-V strategy")
w("")
w("**Date:** 2026-11-20, built on main 089278d. **Machine-readable copy:** [strategy-catalog.tsv](./strategy-catalog.tsv) (same rows, same values, same labels).")
w("")
w("This page gives one entry per strategy in the public ROM set: what car it is for, its engine, and what the ECU does (processor, banks, checksum, ignition, DCL, DUCE, PATS), with how far the emulator supports it. The user's own targets, which have no public image, are listed after the strategies.")
w("")
w("## Contents")
w("")
w("1. [Summary counts](#summary-counts)")
w("2. [How it was built](#how-it-was-built)")
w("3. [Summary table](#summary-table)")
w("4. [Strategies, one section each](#strategies)")
w("5. [Targets with no public image](#targets-with-no-public-image)")
w("6. [Conflicts](#conflicts)")
w("7. [Repo files this catalogue overtakes](#repo-files-this-catalogue-overtakes)")
w("8. [Still unknown](#still-unknown)")
w("9. [How the ROM columns were measured](#how-the-rom-columns-were-measured)")
w("10. [Sources](#sources)")
w("")
w("## Summary counts")
w("")
w(f"- **Rows:** {len(rows)}. {len(EEC4)} EEC-IV strategies (scheme-3 keys covering {sum(len(r['images']) for r in EEC4)} images) and {len(EEC5)} EEC-V groups (covering {sum(len(r['images']) for r in EEC5)} images).")
w("- **Vehicle known, by the label of the vehicle column:**")
w("")
w("  | Label | EEC-IV | EEC-V | All |")
w("  |---|---|---|---|")
for l in (X, I, C, U):
    w(f"  | {l} | {cnt4[l]} | {cnt5[l]} | {cnt_all[l]} |")
w(f"  | Total | {len(EEC4)} | {len(EEC5)} | {len(rows)} |")
w("")
w("- FACT means at least one source names the vehicle for this strategy. INFERENCE means the vehicle is reasoned (a patched copy or a file name) or rests on one forum list (0DBF). CONFLICT means sources disagree about the vehicle. UNKNOWN means no source names one.")
w("")
w("## How it was built")
w("")
w("- **Rows.**")
w(f"  - EEC-IV: one row per identity scheme 3 key in {link('emulator/tests/data/identity-golden.tsv', 'identity-golden.tsv')} (113 images, 53 keys). The key and image list come from that file; the checksum column comes from {link('research/09-calibrations/roms/public/catalog.tsv', 'catalog.tsv')}.")
w(f"  - EEC-V: 8065 code has no scheme-3 identity yet (identity on 8065 code is future work). The 39 EEC-V images are grouped as the EEC-V census groups them: the census walk counts in {link('emulator/docs/plans/evidence/eec-v/scan-all.txt', 'scan-all.txt')}, the bank hashes in {link('emulator/docs/plans/evidence/eec-v/survey.txt', 'survey.txt')}, and the VID text in each image. That gives 8 groups: the eecanalyzer and dantob folders, with two splits the ROM shows. 22VA_NGICA2Z has its own code banks and VID name, and the two mercury64 'RZASA' files differ in every bank and name different strategies in their VID.")
w("- **Inputs.** Three surveys of 2026-11-20, merged here:")
w("  - the repo and the ROMs (existing research files plus new ROM runs, [SCAN]);")
w("  - the web for EEC-IV (Moates, CoreTuning, xanthefin, OpenEEC, passionford, Falcon lists);")
w("  - the web and ROMs for EEC-V (FS1, Moates, dantob, SPUD, the VID blocks).")
w("  Where the surveys disagreed, the source text decides. Where a later source names a vehicle that an older repo file gives as UNKNOWN, the row uses the source and the older file is listed under [Repo files this catalogue overtakes](#repo-files-this-catalogue-overtakes).")
w("- **Labels.**")
w("  - **FACT:** a source states it (a quoted page, a repo file, the ROM bytes, or a run).")
w("  - **INFERENCE:** reasoned from facts. Also used for a web page seen only as a search summary (the cell or source says 'search summary') and for general knowledge (source GK).")
w("  - **UNKNOWN:** searched and not found. The sources of an UNKNOWN cell are the places searched.")
w("  - **CONFLICT:** sources disagree. The cell gives both sides as 'A [src] | B [src]'.")
w("- **What a label grades.**")
w("  - A label grades the row as a whole. In a row with several images, per-image differences are given in the cell. They make the label CONFLICT only when the sources disagree about the strategy as a whole. Per-image disagreements (WAY1, X2P, LLX4, DDX3, 22AB) are in [Conflicts](#conflicts).")
w("  - `fuel_metering`: the label grades the air-metering claim. The bench injector pattern in the same cell is always FACT for the bench and INFERENCE for the car (see [How the ROM columns were measured](#how-the-rom-columns-were-measured)).")
w("  - `catch_codes`: FACT when a list names the codes under this strategy; INFERENCE when the code is only a file stem. BERTHA, A9L2_220405, LA3_MAF, LA3_SD, 'PE MAF', PE_MAF, KID2 and MPON_200601b3b2 are file names, not catch codes. CBR2.bin's VID matches catch code MRA0, MPON's matches JHM1, and the DDX3 file's VID is DDX4's calibration; these readings are INFERENCE or CONFLICT as the cells say.")
w("- **Sources.** Each cell's sources are in the TSV `sources` column as `field=ID,ID`. Inline tags such as [MC] point to the same ids, which are defined in [Sources](#sources).")
w("- **Regenerating.** Both files are written by [tools/strategy-catalog/gen.py](./tools/strategy-catalog/gen.py) from the rows in `data.py` and the closing sections in `tail.md` beside it. Run `python3 research/09-calibrations/tools/strategy-catalog/gen.py .` from the repo root. It checks that there are 53 keys and 113 EEC-IV images, that the EEC-V groups cover all 39 images, that every image path exists, that every cell has a label and at least one defined source, and that every relative link resolves. Then `python3 research/09-calibrations/tools/strategy-catalog/check_tsv.py` reads the written TSV back, splitting on tabs only, and checks that every row has the header's 46 columns, that there are 61 unique keys (53 v3, 8 eecv), that every label cell is one of the four labels, and that the image lists total 113 and 39.")
w("- **Privacy.** Two EEC-V images carry a VIN in their VID block, and one carries a tuner's contact string. They were decoded offline and are not reproduced here.")
w("")
w("### Columns that are the same for every EEC-IV row")
w("")
w("- **Processor and banks:** 112 of 113 images are 8061 code in one bank and pass the `eec-run` health check (emulator README, M6). P3M is 8065 code in a 56 KB single-bank image. BE Help gives one bank for 1986-95 single-bank modules ([T] §3).")
w("- **PATS:** no EEC-IV image has a VID block (a strings search for `.HEX*` and 'Copyright Ford' over all 113 finds nothing, [SCAN]), and no PATS routine has been identified. So PATS is UNKNOWN in every EEC-IV row except where a list notes an immobiliser (ANTI, 3DAC). One field report says the 1GAA and BABY cars in it had no PATS ([G1]); that no 1991-93 BOA module had PATS is INFERENCE.")
w("- **Emulator support:**")
w("  - GUFB is the only strategy with the full plant.")
w("  - Every other 8061 strategy loads and runs. Generic 2-D table discovery works on all 113 images. 1-D curve discovery works on 96; it does not work on LA, LA3, LA3_MAF, LA3_SD, LB2, the PE family or aa.bin.")
w("  - The native EDIS strategies (GHAJ0, ANY1, VET1, CZAW0, CZAJL) have no plant profile: 'Ignition: TFI and EDIS-4/6/8 run on A9L only'.")
w("  - The A9L-only session commands refuse every other strategy, including the patched A9L2.")
w("")
w("## Summary table")
w("")
w("Labels in brackets: F = FACT, I = INFERENCE, U = UNKNOWN, C = CONFLICT. Ign. = ignition in the ROM; DCL = the design in [DCL].")
w("")
w("| # | Key | Strategy | Images | Vehicle (short) | Veh. label | Cyl. | Ign. | DCL | Emulator |")
w("|---|---|---|---|---|---|---|---|---|---|")
for n, r in enumerate(rows, 1):
    k = r["key"] if r["family"] == "EEC-V" else r["key"][:11]
    w(f"| {n} | [`{k}`](#{r['key'].lower()}) | {esc(name_short(r))} | {len(r['images'])} | {esc(r['vs'])} | {r['vehicle'][1]} | {sum_cyl(r)} | {sum_ign(r)} | {sum_dcl(r)} | {sum_emu(r)} |")
w("")
w("## Strategies")
w("")
for sec, title in SECTIONS.items():
    rs = [r for r in rows if r["sec"] == sec]
    assert rs, sec
    w(f"### {title}")
    w("")
    for r in rs:
        w(f"#### {r['key']}")
        w("")
        w(f"**{esc(name_short(r))}**, {r['family']}, {len(r['images'])} image{'s' if len(r['images']) != 1 else ''}: " +
          ", ".join(f"`{p}`" for p in r["images"]) + ".")
        if r.get("census"):
            w("")
            w(f"Census grouping (FACT, [EVC][ROM]): {r['census']}.")
        w("")
        w("| Field | Value | Label | Sources |")
        w("|---|---|---|---|")
        for f in FIELDS:
            v, l, t = r[f]
            srcs = ", ".join(dict.fromkeys(t + TAG_RE.findall(v)))
            w(f"| {FIELD_NAMES[f]} | {esc(v)} | {l} | {srcs} |")
        if r.get("extra"):
            for line in r["extra"].strip("\n").split("\n"):
                for t in TAG_RE.findall(line):
                    assert t in SRC, ("undefined source in table", r["key"], t)
            w("")
            w("Per catch code:")
            w(r["extra"].rstrip("\n"))
        if r.get("notes"):
            w("")
            for n in r["notes"]:
                w(f"- {n}")
        w("")

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tail.md")) as fh:
    tail = fh.read()
for s in TAG_RE.findall(tail):
    assert s in SRC, ("undefined source in tail", s)
w(tail.rstrip("\n"))
w("")
w("## Sources")
w("")
w("Ids used in the TSV `sources` column and in the inline tags. Repo paths are relative to the repo root. Web pages were fetched on 2026-11-20 and read as raw text unless the entry says 'search summary'.")
w("")
for kind, title in (("repo", "Repo files"), ("run", "Runs and bytes read for this catalogue"), ("none", "No source"), ("web", "Web")):
    w(f"### {title}")
    w("")
    w("| Id | Source | Where | What it gives |")
    w("|---|---|---|---|")
    for i, (k, t, loc, what) in SRC.items():
        if k != kind:
            continue
        if k == "repo":
            loc = link(loc, loc)
        elif k == "web":
            loc = " ".join(f"<{u}>" if u.startswith("http") else u for u in loc.split(" "))
        w(f"| {i} | {esc(t)} | {esc(loc)} | {esc(what)} |")
    w("")

out = "\n".join(md).rstrip("\n") + "\n"
# links in the tail
for m in re.finditer(r"\]\((\.{1,2}/[^)#]+)", out):
    p = os.path.normpath(os.path.join(here, m.group(1)))
    assert os.path.exists(p) or p.endswith("strategy-catalog.tsv") or "/tools/strategy-catalog/" in p, m.group(1)
BANNED = "load" + "-" + "bearing"  # a term the corpus does not use
for txt in (out, tsv):
    assert BANNED not in txt.lower()

with open(os.path.join(CAL, "strategy-catalog.tsv"), "w") as fh:
    fh.write(tsv)
with open(os.path.join(CAL, "strategy-catalog.md"), "w") as fh:
    fh.write(out)

print("rows", len(rows), "vehicle labels EEC-IV", cnt4, "EEC-V", cnt5, "all", cnt_all)
for f in FIELDS:
    print(f, count(rows, f))
