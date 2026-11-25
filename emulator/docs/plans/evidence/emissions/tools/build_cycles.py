"""Write emulator/definitions/cycles/: the 17 speed-trace CSVs with uniform headers and standards.toml.

usage: python3 -I build_cycles.py <emis research dir> <out dir>

Inputs (all produced and checked earlier, nothing executed from downloads):
  <emis>/traces/*.csv          the traces (built by tools/build_traces.py from the primary texts)
  <emis>/limits/limits.toml    the limit rows (built by tools/build_limits.py)
Only the data rows of the trace CSVs are copied; every header line is written here.
standards.toml is written in the emulator's TOML subset (src/toml.rs): no arrays of tables, no
dates, no dotted keys, single-line inline tables.
"""
import hashlib
import os
import sys
import tomllib

EMIS, OUT = sys.argv[1], sys.argv[2]

# ------------------------------------------------------------------------------------------------
# Sources (key -> (title, url)). The limits sources keep their keys from limits.toml.
# ------------------------------------------------------------------------------------------------
SOURCES = {
    "cfr86_appI": ("40 CFR 86 Appendix I, urban dynamometer schedules (UDDS (a), US06 (g), SC03 (h))",
                   "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/appendix-Appendix%20I%20to%20Part%2086"),
    "cfr600_appI": ("40 CFR 600 Appendix I, Highway Fuel Economy Driving Schedule",
                    "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-Q/part-600/appendix-Appendix%20I%20to%20Part%20600"),
    "cfr51S_appE": ("40 CFR 51 Subpart S Appendix E, Transient Test Driving Cycle (IM240)",
                    "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-51/subpart-S/appendix-Appendix%20E%20to%20Subpart%20S%20of%20Part%2051"),
    "epa_dds": ("EPA, Dynamometer Drive Schedules (the .txt renditions used as cross-checks)",
                "https://www.epa.gov/vehicle-and-fuel-emissions-testing/dynamometer-drive-schedules"),
    "epa_ssguide": ("EPA ssguide.txt, shift-schedule guidance (labelled Draft Guidance)",
                    "https://www.epa.gov/sites/default/files/2015-10/ssguide.txt"),
    "fueleconomy": ("fueleconomy.gov (DOE/EPA), Detailed Test Information",
                    "https://www.fueleconomy.gov/feg/fe_test_schedules.shtml"),
    "cfr1066_801": ("40 CFR 1066.801, applicability and general provisions (duty cycles)",
                    "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-1066/subpart-I/section-1066.801"),
    "cfr1066_425": ("40 CFR 1066.425, following the specified driving schedule (Cornell LII copy)",
                    "https://www.law.cornell.edu/cfr/text/40/1066.425"),
    "cfr1066_831": ("40 CFR 1066.831, exhaust emission test procedures for aggressive driving (US06)",
                    "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-1066/subpart-I/section-1066.831"),
    "cfr1066_835": ("40 CFR 1066.835, exhaust emission test procedure for SC03 emissions",
                    "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-1066/subpart-I/section-1066.835"),
    "cfr1066_840": ("40 CFR 1066.840, highway fuel economy test procedure",
                    "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-1066/subpart-I/section-1066.840"),
    "cfr86_115_78": ("40 CFR 86.115-78, EPA urban dynamometer driving schedules",
                     "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.115-78"),
    "cfr86_128_79": ("40 CFR 86.128-79, transmissions",
                     "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.128-79"),
    "cfr86_135_12": ("40 CFR 86.135-12, dynamometer procedure",
                     "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.135-12"),
    "cfr86_144_94": ("40 CFR 86.144-94, calculations; exhaust emissions (Cornell LII copy)",
                     "https://www.law.cornell.edu/cfr/text/40/86.144-94"),
    "cfr86_159_08": ("40 CFR 86.159-08, exhaust emission test procedures for US06 emissions",
                     "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.159-08"),
    "cfr86_160_00": ("40 CFR 86.160-00, exhaust emission test procedure for SC03 emissions",
                     "https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.160-00"),
    "carb_leviii_tp": ("CARB, California 2015 and Subsequent Model Criteria Pollutant Exhaust Emission Standards and Test Procedures (as amended 9 Sept 2021)",
                       "https://ww2.arb.ca.gov/sites/default/files/2022-04/ldtps_2015%2BCP&2017%2BGHG_MY_leviii_12_21_ac.pdf"),
    "epa_im240": ("EPA420-R-00-007 (April 2000), IM240 and Evap Technical Guidance (web archive)",
                  "https://webarchive.library.unt.edu/eot2008/20080925084134/http://epa.gov/otaq/regs/im/r00007.pdf"),
    "dieselnet_im240": ("DieselNet, IM240 (secondary source)", "https://dieselnet.com/standards/cycles/im240.php"),
    "un_r83": ("UN Regulation No 83 (06 series, Suppl. 1), OJ L 42, 15.2.2012",
               "https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:42012X0215(01)"),
    "uk_1151_sub1": ("Reg (EU) 2017/1151 Annex XXI Sub-Annex 1 (WLTC), UK retained version",
                     "https://www.legislation.gov.uk/eur/2017/1151/annex/Sub/1"),
    "uk_1151_sub2": ("Reg (EU) 2017/1151 Annex XXI Sub-Annex 2 (gear selection), UK retained version",
                     "https://www.legislation.gov.uk/eur/2017/1151/annex/Sub/2"),
    "uk_1151_sub6": ("Reg (EU) 2017/1151 Annex XXI Sub-Annex 6 (Type 1 test procedure), UK retained version",
                     "https://www.legislation.gov.uk/eur/2017/1151/annex/Sub/6"),
    "au_adr111": ("ADR 111/00, Advanced Emission Control for Light Vehicles (UN R154 text in Appendix A)",
                  "https://www.legislation.gov.au/F2024L00446/asmade/2024-04-15/text/original/epub/OEBPS/document_1/document_1.html"),
    "au_summary_2022": ("Dept of Infrastructure, Summary of emission requirements for new petrol passenger cars in Australia (Aug 2022)",
                        "https://www.infrastructure.gov.au/sites/default/files/documents/summary-of-emission-requirements-for-new-petrol-passenger-cars-in-australia-august2022.docx"),
}
LIMIT_SOURCE_TITLES = {
    "cfr_2001_A": "40 CFR 86 Subpart A, 7-1-01 edition (govinfo)",
    "cfr_2005_R": "40 CFR 86 Subpart R, 7-1-05 edition (govinfo)",
    "cfr_2005_S": "40 CFR 86 Subpart S, 7-1-05 edition (govinfo)",
    "cfr_86_1811_17": "40 CFR 86.1811-17, Tier 3 (Cornell LII)",
    "cfr_86_1811_27": "40 CFR 86.1811-27, Tier 4 (Cornell LII)",
    "epa_tier4_rule": "EPA final rule, multi-pollutant emissions standards MY2027 and later",
    "ccr_1960_1": "13 CCR 1960.1 (Cornell LII)",
    "ccr_1961": "13 CCR 1961, LEV II (Cornell LII)",
    "eu_83_351": "Council Directive 83/351/EEC",
    "eu_88_76": "Council Directive 88/76/EEC",
    "eu_89_458": "Council Directive 89/458/EEC",
    "eu_91_441": "Council Directive 91/441/EEC (Euro 1)",
    "eu_93_59": "Council Directive 93/59/EEC",
    "eu_94_12": "Directive 94/12/EC (Euro 2)",
    "eu_96_69": "Directive 96/69/EC",
    "eu_98_69": "Directive 98/69/EC (Euro 3 and 4)",
    "eu_715_2007": "Regulation (EC) No 715/2007 (Euro 5 and 6)",
    "eu_459_2012": "Commission Regulation (EU) No 459/2012",
    "eu_2017_1151": "Commission Regulation (EU) 2017/1151 (WLTP)",
    "eu_2024_1257": "Regulation (EU) 2024/1257 (Euro 7)",
    "uk_is19": "DfT/DVSA, In-service exhaust emission standards for road vehicles, 19th edition",
    "uk_mot_manual_s8": "DVSA MOT inspection manual, section 8 Nuisance",
    "au_summary_2024": "Dept of Infrastructure, Summary of noxious exhaust emission limits for new petrol passenger cars, 1972 to present (Jan 2024)",
    "au_circular_37_1_1": "Circular 37-1-1, certification procedure for ADR 37",
    "au_cves_2001": "DoTRS, Comparative Vehicle Emissions Study (Feb 2001)",
    "au_adr7900": "ADR 79/00 (F2005L04079)",
    "au_adr7901": "ADR 79/01 (F2005L04080)",
    "au_adr7902": "ADR 79/02 (F2005L04081)",
    "au_adr7903": "ADR 79/03 (F2011L02015)",
    "au_adr7904": "ADR 79/04 (F2011L02016)",
    "au_adr7905": "ADR 79/05 (F2024L00443)",
}

LIC_US = "US federal government work (17 U.S.C. 105): no copyright in the US."
LIC_EU = ("EUR-Lex: reuse with acknowledgement of the source (Commission Decision 2011/833/EU); the UNECE "
          "text is (c) United Nations, as published in OJ L 42, 15.2.2012.")
LIC_UK = ("legislation.gov.uk: Open Government Licence v3.0 (EU-derived text reused under Commission "
          "Decision 2011/833/EU).")

# ------------------------------------------------------------------------------------------------
# Traces. published: (quantity, value, tolerance, label, src, quoted text). A KNOWN entry gives the
# computed value it is pinned to (check.py fails if the trace moves off it).
# ------------------------------------------------------------------------------------------------
T = []


OPS = "the regulation defines this cycle as a list of operations; these rows are computed from it (see note)"


def trace(id, name, unit, src, lic, derived, cross_check=None, note=None, published=(), phases=(), built_from=None,
          label="FACT", derived_text=OPS):
    T.append(dict(id=id, name=name, unit=unit, src=src, lic=lic, derived=derived, cross_check=cross_check, note=note,
                  published=list(published), phases=list(phases), built_from=built_from, label=label,
                  derived_text=derived_text))


def pub(q, v, tol, label, src, text, known=None):
    d = {"q": q, "v": v, "tol": tol, "label": label, "src": src, "text": text}
    if known is not None:
        d["known"] = known
    return d


EPA = "https://www.epa.gov/sites/default/files/2015-10/"
trace("us_udds", "EPA Urban Dynamometer Driving Schedule (UDDS, LA-4)", "mph", "cfr86_appI", LIC_US, False,
      cross_check=EPA + "uddscol.txt",
      note="eCFR prints second 1318 where 1218 belongs; corrected (matches uddscol.txt). The table runs to 1372; uddscol.txt stops at 1369.",
      published=[pub("dist_mi", 7.5, 0.05, "FACT", "cfr1066_801", "about 7.5 miles"),
                 pub("dur_s", 1372, 0, "FACT", "cfr86_appI", "table t = 0..1372"),
                 pub("vmax_mph", 56, 1.0, "FACT", "fueleconomy", "top speed 56 mph")],
      phases=[{"name": "transient", "from_s": 0, "to_s": 505}, {"name": "stabilised", "from_s": 505, "to_s": 1369}])
trace("us_ftp75_drive", "FTP-75 driving: UDDS 0-1369 s, then UDDS 0-505 s (the 600 s engine-off soak is not in the file)",
      "mph", "cfr86_135_12", LIC_US, True, cross_check=EPA + "ftpcol.txt",
      derived_text="the UDDS seconds 0-1369 joined to the UDDS seconds 0-505 (40 CFR 86.135-12); see built_from",
      note="Built from the UDDS; identical to ftpcol.txt. The soak between t = 1369 and the hot start is the procedure's, never zero-speed rows.",
      published=[pub("dist_mi", 11, 0.5, "FACT", "fueleconomy", "11 mi"),
                 pub("dur_s", 1874, 0, "FACT", "fueleconomy", "UDDS 1369 s + 505 s (31.2 min with the 10 min soak)"),
                 pub("vavg_mph", 21.2, 0.05, "FACT", "fueleconomy", "21.2 mph")],
      phases=[{"name": "bag 1, cold transient", "from_s": 0, "to_s": 505},
              {"name": "bag 2, stabilised", "from_s": 505, "to_s": 1369},
              {"name": "bag 3, hot transient", "from_s": 1369, "to_s": 1874}],
      built_from=[{"trace": "us_udds", "from_s": 0, "to_s": 1369}, {"trace": "us_udds", "from_s": 0, "to_s": 505}])
trace("us_hwfet", "EPA Highway Fuel Economy Driving Schedule (HWFET)", "mph", "cfr600_appI", LIC_US, False,
      cross_check=EPA + "hwycol.txt",
      note="eCFR prints 446, 6.36 and 6.39 for seconds 466, 636 and 639; times taken from table position (matches hwycol.txt). t = 0 reads 'Sample On', t = 765 'Sample Off'.",
      published=[pub("dist_mi", 10.2, 0.05, "FACT", "cfr1066_801", "about 10.2 miles", known=10.2567),
                 pub("vavg_mph", 48.6, 0.05, "FACT", "cfr1066_801", "average speed of 48.6 mi/hr", known=48.2668),
                 pub("vmax_mph", 60.0, 0.05, "FACT", "cfr1066_801", "maximum speed of 60.0 mi/hr", known=59.9),
                 pub("dist_mi", 10.3, 0.05, "FACT", "fueleconomy", "10.3 mi"),
                 pub("vavg_mph", 48.3, 0.05, "FACT", "fueleconomy", "48.3 mph"),
                 pub("vmax_mph", 60, 0.5, "FACT", "fueleconomy", "top speed 60 mph"),
                 pub("dur_s", 765, 0, "FACT", "fueleconomy", "12.75 min")])
trace("us_us06", "US06 Supplemental FTP (aggressive driving)", "mph", "cfr86_appI", LIC_US, False,
      cross_check="https://www.epa.gov/system/files/other-files/2025-03/us06col.txt",
      published=[pub("dist_mi", 8.0, 0.05, "FACT", "cfr1066_801", "about 8.0 miles"),
                 pub("vmax_mph", 80, 0.5, "FACT", "fueleconomy", "top speed 80 mph"),
                 pub("dur_s", 600, 0, "FACT", "cfr86_159_08", "a single, 600 second test")],
      phases=[{"name": "city, first part", "from_s": 0, "to_s": 130}, {"name": "highway", "from_s": 130, "to_s": 495},
              {"name": "city, second part", "from_s": 495, "to_s": 596}])
trace("us_sc03", "SC03 Supplemental FTP (air conditioning)", "mph", "cfr86_appI", LIC_US, False,
      cross_check=EPA + "sc03col.txt",
      published=[pub("dist_mi", 3.6, 0.05, "FACT", "cfr1066_801", "about 3.6 miles"),
                 pub("vmax_mph", 54.8, 0.05, "FACT", "fueleconomy", "top speed 54.8 mph"),
                 pub("dur_s", 600, 0, "FACT", "cfr86_160_00", "a single, 600 second test")])
trace("us_im240", "IM240 transient inspection-and-maintenance cycle", "mph", "cfr51S_appE", LIC_US, False,
      cross_check=EPA + "im240col.txt",
      note="EPA420-R-00-007 gives no distance; the 1.96 mi figure is from a secondary source.",
      published=[pub("dur_s", 239, 0, "FACT", "cfr51S_appE", "table t = 0..239 (240 samples)"),
                 pub("dist_mi", 1.96, 0.005, "INFERENCE", "dieselnet_im240", "1.96 mile route (secondary source)"),
                 pub("vmax_mph", 56.7, 0.05, "INFERENCE", "dieselnet_im240", "max 56.7 mph (secondary source)")],
      phases=[{"name": "phase 1", "from_s": 0, "to_s": 93}, {"name": "phase 2", "from_s": 93, "to_s": 239}])
R83 = "un_r83"
trace("nedc_ece15", "ECE-15 elementary urban cycle (NEDC Part One unit), manual gearbox", "kmh", R83, LIC_EU, True,
      cross_check=EPA + "ececol.txt",
      note="DERIVED: Table 1's operations interpolated linearly between their cumulative times; gear changes hold speed. ececol.txt is the straight-line form and differs at 60 samples. Operation 3's printed duration (9 s) disagrees with its cumulative times (8 s); the cumulative column is used.",
      published=[pub("dur_s", 195, 0, "FACT", R83, "195 s"),
                 pub("dist_km", 1.013, 0.0005, "FACT", R83, "theoretical distance covered per cycle: 1,013 km", known=1.0183),
                 pub("vavg_kmh", 19, 0.5, "FACT", R83, "average speed 19 km/h")])
trace("nedc_eudc", "EUDC extra-urban cycle (NEDC Part Two), manual gearbox", "kmh", R83, LIC_EU, True,
      cross_check=EPA + "eudccol.txt",
      note="DERIVED from Table 2 as nedc_ece15; matches eudccol.txt to rounding (7 samples differ by 0.1 km/h).",
      published=[pub("dur_s", 400, 0, "FACT", R83, "400 s"), pub("dist_km", 6.955, 0.0005, "FACT", R83, "6,955 km"),
                 pub("vavg_kmh", 62.6, 0.05, "FACT", R83, "62,6 km/h"), pub("vmax_kmh", 120, 0, "FACT", R83, "120 km/h")])
trace("nedc_full", "NEDC Type I test from engine start (Euro 3 onward): 4 x ECE-15 + EUDC, manual gearbox", "kmh", R83, LIC_EU, True,
      derived_text="four nedc_ece15 then nedc_eudc, joined (R83 Annex 4a 6.1); see built_from",
      published=[pub("dur_s", 1180, 0, "FACT", R83, "19 minutes and 40 seconds"),
                 pub("dist_km", 11.007, 0.001, "FACT", R83, "4,052 + 6,955 km", known=11.0282)],
      phases=[{"name": "urban (Part One)", "from_s": 0, "to_s": 780}, {"name": "extra-urban (Part Two)", "from_s": 780, "to_s": 1180}],
      built_from=[{"trace": "nedc_ece15", "repeat": 4}, {"trace": "nedc_eudc"}])
trace("nedc_full_pre2000_40s", "NEDC with the 40 s idle after start-up (Euro 1, Euro 2): sampling starts at t = 40", "kmh",
      "eu_91_441", LIC_EU, True, derived_text="40 s at zero then nedc_full (91/441/EEC Annex III 6.2.2); see built_from",
      note="DERIVED: 40 s idle, then nedc_full. 91/441/EEC Annex III 6.2.2 and 7.1; deleted by 98/69/EC (new types from 1 January 2000).",
      published=[pub("dur_s", 1220, 0, "FACT", "eu_91_441", "40 s idle + 19 min 40 s"),
                 pub("dist_km", 11.007, 0.001, "FACT", "eu_91_441", "4,052 + 6,955 km", known=11.0282)],
      phases=[{"name": "idle (not sampled)", "from_s": 0, "to_s": 40}, {"name": "urban (Part One)", "from_s": 40, "to_s": 820},
              {"name": "extra-urban (Part Two)", "from_s": 820, "to_s": 1220}],
      built_from=[{"idle_s": 40}, {"trace": "nedc_full"}])
trace("nedc_ece15_auto", "ECE-15, automatic-gearbox form", "kmh", R83, LIC_EU, True, label="INFERENCE",
      note="DERIVED: R83 Annex 4a 6.1.3.2, a straight line from the end of each idle to the next steady speed; decelerations as Table 1 (INFERENCE: the text addresses accelerations only).",
      published=[pub("dur_s", 195, 0, "FACT", R83, "195 s"),
                 pub("dist_km", 1.013, 0.0005, "FACT", R83, "1,013 km is the manual-gearbox figure", known=1.0057)])
trace("nedc_eudc_auto", "EUDC, automatic-gearbox form", "kmh", R83, LIC_EU, True, label="INFERENCE",
      note="DERIVED as nedc_ece15_auto: 0 to 70 km/h in a straight line over t = 20..61.",
      published=[pub("dur_s", 400, 0, "FACT", R83, "400 s"), pub("vmax_kmh", 120, 0, "FACT", R83, "120 km/h")])
trace("nedc_full_auto", "NEDC from engine start, automatic-gearbox form", "kmh", R83, LIC_EU, True, label="INFERENCE",
      derived_text="four nedc_ece15_auto then nedc_eudc_auto, joined; see built_from",
      published=[pub("dur_s", 1180, 0, "FACT", R83, "19 minutes and 40 seconds")],
      phases=[{"name": "urban (Part One)", "from_s": 0, "to_s": 780}, {"name": "extra-urban (Part Two)", "from_s": 780, "to_s": 1180}],
      built_from=[{"trace": "nedc_ece15_auto", "repeat": 4}, {"trace": "nedc_eudc_auto"}])
trace("nedc_eudc_lowpower_epa", "EUDC for low-powered vehicles (90 km/h), EPA rendition", "kmh", "eu_91_441", LIC_US, False, label="INFERENCE",
      cross_check=EPA + "eudclcol.txt",
      note="The data rows are EPA's eudclcol.txt: Table III.1.4 of 91/441/EEC is an image. For vehicles of at most 30 kW and 130 km/h, 'limited to 90 km/h until 1 July 1994'; deleted by 98/69/EC.",
      published=[pub("dur_s", 400, 0, "FACT", "eu_91_441", "400 s"),
                 pub("dist_km", 6.594, 0.0005, "FACT", "eu_91_441", "6,594 km", known=6.6091),
                 pub("vavg_kmh", 59.3, 0.05, "FACT", "eu_91_441", "59,3 km/h", known=59.482),
                 pub("vmax_kmh", 90, 0, "FACT", "eu_91_441", "90 km/h")])
W_NOTE = ("Identical sample for sample to UN R154 Annex B1 as published in ADR 111/00. The base cycle: downscaling "
          "and capped-speed modifications (Sub-Annex 1 paras 8-9) depend on the vehicle and are not applied.")
for cid, cls, name, cks, vmax in [
    ("wltc_class3b", "3b", "WLTC Class 3b", [11140.3, 17121.2, 25782.2, 29714.9], 131.3),
    ("wltc_class3a", "3a", "WLTC Class 3a", [11140.3, 16995.7, 25646.0, 29714.9], 131.3),
    ("wltc_class2", "2", "WLTC Class 2", [11162.2, 17054.3, 24450.6, 28869.8], 123.1),
]:
    ph = []
    for (nm, a, b), ck in zip([("Low", 0, 589), ("Medium", 589, 1022), ("High", 1022, 1477), ("Extra High", 1477, 1800)], cks):
        d = {"name": nm, "from_s": a, "to_s": b}
        if ck is not None:
            d["checksum"] = ck
        ph.append(d)
    total = {"wltc_class3b": 83758.6, "wltc_class3a": 83496.9, "wltc_class2": 81536.9}[cid]
    pubs = [pub("dur_s", 1800, 0, "FACT", "uk_1151_sub1", "Low 589 + Medium 433 + High 455 + Extra High 323 s"),
            pub("checksum", total, 0.05, "FACT", "uk_1151_sub1", "Table A1/13 total")]
    if cid == "wltc_class3b":
        pubs.append(pub("vmax_kmh", vmax, 0, "FACT", "uk_1151_sub1", "Table A1/12 maximum"))
    trace(cid, name, "kmh", "uk_1151_sub1", LIC_UK, False, cross_check="ADR 111/00 Appendix A Tables A1/3-A1/12 (" +
          SOURCES["au_adr111"][1] + ")", note=W_NOTE, published=pubs, phases=ph)

# ------------------------------------------------------------------------------------------------
# TOML writing (the emulator's subset)
# ------------------------------------------------------------------------------------------------


def q(s):
    return '"' + str(s).replace("\\", "\\\\").replace('"', '\\"') + '"'


def val(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float):
        r = repr(v)
        return r if ("." in r or "e" in r) else r + ".0"
    if isinstance(v, str):
        return q(v)
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {val(x)}" for k, x in v.items()) + " }"
    if isinstance(v, (list, tuple)):
        if v and all(isinstance(x, dict) for x in v):
            return "[\n" + "".join(f"  {val(x)},\n" for x in v) + "]"
        return "[" + ", ".join(val(x) for x in v) + "]"
    raise TypeError(v)


def table(name, d, out):
    out.append(f"[{name}]")
    for k, v in d.items():
        if v is None:
            continue
        out.append(f"{k} = {val(v)}")
    out.append("")


# ------------------------------------------------------------------------------------------------
# CSVs
# ------------------------------------------------------------------------------------------------
def read_rows(path):
    rows = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#") or line.startswith("time_s"):
            continue
        t, v = line.split(",")
        rows.append((int(float(t)), v))
    return rows


def fmt_pub(p):
    s = f"{p['q']} {p['v']} ({p['label']}, {p['src']}: \"{p['text']}\")"
    if "known" in p:
        s += f"; this file gives {p['known']} (a known difference, see README.md)"
    return s


os.makedirs(OUT, exist_ok=True)
for t in T:
    rows = read_rows(os.path.join(EMIS, "traces", t["id"] + ".csv"))
    title, url = SOURCES.get(t["src"], (LIMIT_SOURCE_TITLES.get(t["src"]), None))
    if url is None:
        url = {"eu_91_441": "https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:31991L0441"}[t["src"]]
    hdr = [f"cycle trace {t['id']}: {t['name']}",
           f"unit: {'mph' if t['unit'] == 'mph' else 'km/h'}, 1 Hz, {len(rows)} samples, t = {rows[0][0]}..{rows[-1][0]} s",
           f"source: {title}: {url}"]
    if t["derived"]:
        hdr.append("derived: " + t["derived_text"])
    if t["cross_check"]:
        hdr.append(f"cross-check: {t['cross_check']}")
    for p in t["published"]:
        hdr.append("published: " + fmt_pub(p))
    if t["note"]:
        hdr.append("note: " + t["note"])
    hdr.append("licence: " + t["lic"])
    hdr.append("format and checks: README.md and check.py in this folder; metadata: standards.toml [trace." + t["id"] + "]")
    with open(os.path.join(OUT, t["id"] + ".csv"), "w") as f:
        for h in hdr:
            f.write("# " + h + "\n")
        f.write("time_s,speed_" + t["unit"] + "\n")
        for tt, v in rows:
            f.write(f"{tt},{v}\n")

# ------------------------------------------------------------------------------------------------
# standards.toml
# ------------------------------------------------------------------------------------------------
L = tomllib.load(open(os.path.join(EMIS, "limits", "limits.toml"), "rb"))
out = []
out += [
    "# Emissions type-approval tests for petrol light-duty vehicles: speed traces, test procedures and",
    "# pollutant limits. United States (federal and California), the EU and UNECE (which the UK applied",
    "# for type approval), and Australia. In-service tests (MOT, I/M, Smog Check, state tests) are in",
    "# inservice.toml. Format and conventions: README.md in this folder. Checked by check.py.",
    "#",
    "# Every row carries label = FACT (the source states it), INFERENCE (reasoned; the reason is in",
    "# note) or UNKNOWN (not established), and src = one or more keys of [sources] separated by \"; \".",
    "# Values are in the source's own unit. An absent pollutant key means no limit, never zero.",
    "# Written in the emulator's TOML subset (src/toml.rs): no arrays of tables, no dates (dates are",
    "# strings, YYYY or YYYY-MM-DD), single-line inline tables.",
    "",
    'schema = "standards/1"',
    "",
]
# sources
out.append("# ---------------------------------------------------------------------------------------- sources")
out.append("[sources]")
for k, (title, url) in SOURCES.items():
    out.append(f"{k} = {val({'title': title, 'url': url})}")
for k, url in L["sources"].items():
    out.append(f"{k} = {val({'title': LIMIT_SOURCE_TITLES[k], 'url': url})}")
out.append("")

out.append("# ---------------------------------------------------------------------------------------- traces")
out.append("# One per CSV in this folder. published: the source's own figures, checked by check.py; a")
out.append("# `known` value is a documented difference, pinned to the value the file gives. phases: on the")
out.append("# trace clock; a WLTC checksum is the sum of the samples with from_s < t <= to_s (the first")
out.append("# phase includes t = 0). built_from: the file equals these pieces joined end to end, each joint")
out.append("# sample shared (idle_s = N is N seconds at zero).")
out.append("")
for t in T:
    d = {"file": t["id"] + ".csv", "name": t["name"], "unit": t["unit"], "derived": t["derived"],
         "label": t["label"], "src": t["src"]}
    if t["derived"]:
        d["derived_from"] = t["derived_text"]
    d["rows_sha256"] = hashlib.sha256("".join(f"{tt},{v}\n" for tt, v in read_rows(os.path.join(EMIS, "traces", t["id"] + ".csv"))).encode()).hexdigest()
    d["published"] = t["published"]
    if t["phases"]:
        d["phases"] = t["phases"]
    if t["built_from"]:
        d["built_from"] = t["built_from"]
    table("trace." + t["id"], d, out)

PROC = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "procedures.toml.in")).read()
out.append(PROC.rstrip() + "\n")

out.append("# ---------------------------------------------------------------------------------------- limits")
out.append("# One per region x standard x class x durability x kind (limits notes, carried over). procedure")
out.append("# names a [procedure.*] (or \"unknown\"). limit_kind: cert, cop (conformity of production),")
out.append("# in_use or fleet_avg (a fleet average is not a pass/fail limit for one vehicle). date_kind:")
out.append("# model_year, new_types or all_new; date_optional = true where the law says Member States \"may\".")
out.append("# The UK MOT rows live in inservice.toml.")
out.append("")
for r in L["limit"]:
    if r["limit_kind"] == "in_service":
        continue
    d = {}
    for k, v in r.items():
        if k == "id":
            continue
        if k == "cycle":
            d["procedure"] = v
            continue
        d[k] = v
    table("limit." + r["id"], d, out)
out.append("# Euro 6 under WLTP: the same limits (459/2012 Annex I) on the WLTC from the 2017/1151 dates.")
out.append("")
WLTP_DATES = {"eu_euro6_m_n1i": ("2017-09-01", "2018-09-01"), "eu_euro6_n1ii": ("2018-09-01", "2019-09-01"),
              "eu_euro6_n1iii": ("2018-09-01", "2019-09-01")}
for base, (a, b) in WLTP_DATES.items():
    r = dict([x for x in L["limit"] if x["id"] == base][0])
    d = {k: v for k, v in r.items() if k not in ("id", "cycle", "note")}
    d["standard"] = r["standard"] + " (WLTP)"
    d["procedure"] = "wltc"
    d["date_from"], d["date_all"] = a, b
    d["src"] = "eu_459_2012; eu_2017_1151"
    d["locator"] = ("values 459/2012 Annex I (715/2007 Table 2, PI columns); WLTP dates from the recital of 2017/1151: new "
                    "type-approvals from 1 September 2017 (M1, M2, N1 class I) and 1 September 2018 (N1 class II, III, N2), new "
                    "vehicles one year later")
    d["note"] = "The UK retained 2017/1151 with the same dates (INFERENCE from the retained text's base, 02017R1151-20200125)."
    table("limit." + base.replace("eu_euro6", "eu_euro6_wltp"), d, out)
out.append("# ---------------------------------------------------------------------------------------- tier 2 bins")
out.append("# 40 CFR 86.1811-04 Tables S04-1 and S04-2 (procedure ftp75, g/mi).")
out.append("")
seen = set()
for r in L["tier2_bin"]:
    bid = f"bin{r['bin']}_{'full' if r['life'] == 'full' else 'int'}_{'ldv' if r['vehicle'].startswith('LDV') else 'hldt'}"
    assert bid not in seen, bid
    seen.add(bid)
    d = dict(r)
    d["procedure"] = "ftp75"
    table("tier2_bin." + bid, d, out)

with open(os.path.join(OUT, "standards.toml"), "w") as f:
    f.write("\n".join(out))
print("wrote", len(T), "traces and standards.toml to", OUT)
