"""Writes the gearbox runs (runs/gearbox/*.jsonl and runs/gearbox/baby/). Each first line says what
the run is for. usage: python3 tools/gearbox_runs.py; then tools/run.sh IMAGE runs/gearbox/NAME.jsonl"""
import json
import os

here = os.path.join(os.path.dirname(__file__), "../runs/gearbox")


def w(name, about, lines):
    """Writes the run for 1GAA, and BABY's copy in baby/ (its Dsdrpm at 0x0176, BABY.md section 1;
    every other address read is a register, KAM or a word BABY keeps at 1GAA's address)."""
    os.makedirs(os.path.join(here, "baby"), exist_ok=True)
    for path, moved in [(os.path.join(here, name + ".jsonl"), False), (os.path.join(here, "baby", name + ".jsonl"), True)]:
        with open(path, "w") as f:
            f.write("# " + about + "\n")
            for l in lines:
                text = json.dumps(l, separators=(",", ":"))
                f.write((text.replace('"0x0172"', '"0x0176"') if moved else text) + "\n")


AUTO = "ford-scorpio-24v-auto-1991"
MANUAL = "ford-scorpio-24v-mt75-1995"
ENGINE = "ford-cosworth-boa-2.9-24v"


def plant(vehicle):
    return [{"cmd": "plant_files", "engine": ENGINE, "vehicle": vehicle}, {"cmd": "plant", "plant": "engine"}]


def unplug(on):
    return [{"cmd": "engine", "gearbox_unplugged": on}]


def koeo():
    # The self-test as a technician runs it with the engine stopped: a key cycle, STI grounded,
    # 45 s (the 576/577 step's prompt and wait included), nobody working the kickdown switch.
    return [
        {"cmd": "run", "seconds": 3},
        {"cmd": "routine", "text": "stop\nwait 2\nkey cycle\nsti ground\nwait 45\nsti open\n", "max_seconds": 80},
        {"cmd": "codes"},
    ]


def status_every(n, secs, reads=("0x0046", "0x00cb", "0x00a9")):
    out = []
    for _ in range(n):
        out.append({"cmd": "run", "seconds": secs})
        out.append({"cmd": "engine"})
        for a in reads:
            out.append({"cmd": "read", "addr": a, "len": 1})
    return out


def hot_idle(lever_or_gear):
    sel = "lever P\n" if lever_or_gear == "P" else "gear 0\n"
    return [
        {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\n" + sel + "start\nwait 10\n", "max_seconds": 60},
        {"cmd": "engine"},
        {"cmd": "readings"},
        {"cmd": "run", "seconds": 60},
        {"cmd": "engine"},
        {"cmd": "readings"},
        {"cmd": "phase"},
    ]


def stored():
    # The continuous-memory bits in KAM (GTAS4.md section 8: bit n of 0x0724 + n/8 is the code
    # table's entry n); all zero is no code stored.
    return [{"cmd": "read", "addr": "0x0724", "len": 10}]


# KOEO
w("koeo_auto_plugged", "KOEO on the engine plant, the 1991 Scorpio automatic in P, the gearbox connected (the baseline): key cycle, STI grounded 45 s, nobody works the kickdown switch", plant(AUTO) + koeo())
w("koeo_auto_unplugged", "KOEO on the engine plant, the 1991 Scorpio automatic in P, the gearbox connector unplugged: key cycle, STI grounded 45 s, nobody works the kickdown switch", plant(AUTO) + unplug(True) + koeo())
w("koeo_manual_unplugged", "KOEO on the engine plant, the module in the MT-75 manual Scorpio (neutral), the gearbox connector unplugged (nothing on the solenoid pins): key cycle, STI grounded 45 s, nobody works the kickdown switch", plant(MANUAL) + unplug(True) + koeo())

# Idle and codes
w("idle_auto_unplugged", "Hot start and 70 s idle in P on the 1991 Scorpio automatic with the gearbox connector unplugged: engine, readings, phase, then the stored codes", plant(AUTO) + unplug(True) + hot_idle("P") + stored())
w("idle_manual_unplugged", "Hot start and 70 s idle in neutral on the MT-75 manual Scorpio with the gearbox connector unplugged (the module in a manual car): engine, readings, phase, then the stored codes", plant(MANUAL) + unplug(True) + hot_idle("N") + stored())

# Road runs
road = [{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nlever OD\nwait 3\nthrottle 25\n", "max_seconds": 60}, {"cmd": "engine"}]
w("road_auto_unplugged", "Road run as road_auto_plugged (hot start in P, OD, 25 % throttle) with the gearbox connector unplugged: every 4 s the engine, R46 (LSO; bit 4 the 3-4 solenoid), Rcb (bit 3 the clutch command, bit 2 the 3rd-gear ratio seen with the 3-4 solenoid on), Ra9 (speed, 0.9 per Hz); then the stored codes", plant(AUTO) + unplug(True) + road + status_every(10, 4) + [{"cmd": "readings"}] + stored())
w("road_auto_plugged", "Road run on the 1991 Scorpio automatic, gearbox connected: hot start in P, OD after 8 s, 25 % throttle; every 4 s the engine (gearbox status), R46 (LSO; bit 4 the 3-4 solenoid), Rcb (bit 3 the clutch command), Ra9 (speed, 0.9 per Hz); then the readings and the stored codes", plant(AUTO) + road + status_every(10, 4) + [{"cmd": "readings"}] + stored())
kick = [
    {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nlever OD\nwait 3\nthrottle 25\nwait until mph >= 55 timeout 60\nthrottle 12\nwait 10\n", "max_seconds": 120},
    {"cmd": "engine"},
    {"cmd": "read", "addr": "0x0046", "len": 1},
    {"cmd": "read", "addr": "0x00cb", "len": 1},
    {"cmd": "read", "addr": "0x0930", "len": 1},
    {"cmd": "engine", "throttle": 100},
] + status_every(4, 0.5, ("0x0046", "0x00cb", "0x0930", "0x00e5")) + [{"cmd": "engine", "throttle": 12}] + status_every(3, 2, ("0x0046", "0x00cb", "0x0930", "0x00e5")) + stored()
w("kickdown_auto", "The 1991 Scorpio automatic, gearbox connected: cruise at 55 mph in 4th with the converter locked, then the pedal to the floor (the kickdown switch on port 0x0930 bit 3 closes) for 2 s, then back to 12 %: R46, Rcb, the port and Re5 (bit 2 the switch's flag) every 0.5 s", plant(AUTO) + kick)
manual_road = [
    {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\ngear 0\nstart\nwait 8\nthrottle 25\ngear 1\nwait 5\ngear 2\nwait 6\ngear 3\nwait 8\ngear 4\nwait 10\ngear 5\nwait 10\n", "max_seconds": 120},
    {"cmd": "engine"},
    {"cmd": "read", "addr": "0x0046", "len": 1},
    {"cmd": "read", "addr": "0x00cb", "len": 1},
    {"cmd": "read", "addr": "0x00a9", "len": 1},
]
w("road_manual_unplugged", "The module in the MT-75 manual Scorpio, the gearbox connector unplugged: hot start in neutral, 25 % throttle up through the five gears, then 10 s more at a time: the engine, R46, Rcb, Ra9; the readings and the stored codes", plant(MANUAL) + unplug(True) + manual_road + status_every(4, 5) + [{"cmd": "readings"}] + stored())

# The dyno: the module in the manual car at one operating point, connector plugged and unplugged,
# for spark, fuel and idle air to the count (a manual on the dyno: the rpm held, the rollers at the
# road speed of that rpm in 4th).
WORDS = [("0x0258", 1), ("0x035C", 2), ("0x0360", 2), ("0x00B2", 1), ("0x0046", 1), ("0x00CB", 1), ("0x00A9", 1), ("0x0114", 2), ("0x010E", 2)]


def reads():
    return [{"cmd": "read", "addr": a, "len": n} for a, n in WORDS]


dyno = [
    {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\ngear 0\nhold 700\nstart\nwait 5\nrollers 50\ngear 4\nhold 2550\nthrottle 25\nwait 40\n", "max_seconds": 120},
    {"cmd": "engine"},
    {"cmd": "readings"},
] + reads() + [{"cmd": "run", "seconds": 1}, {"cmd": "engine"}] + reads() + stored()
w("dyno_manual_plugged", "The module in the MT-75 manual Scorpio on the dyno, gearbox connector as built (the solenoid pins loaded as on the automatic): 2550 rpm held, rollers 50 mph, 4th, 25 % throttle, 40 s; spark word 0x0258, the bank-1 pulse 0x035C, Lambse1 0x0360, ISC Rb2, R46, Rcb, Ra9, the PFE and OCC inputs (0x0114, 0x010E), twice 1 s apart; the stored codes", plant(MANUAL) + dyno)
w("dyno_manual_unplugged", "As dyno_manual_plugged with the gearbox connector unplugged", plant(MANUAL) + unplug(True) + dyno)

# Drive away on the automatic: stand in OD on the brake, then go (the in-gear idle and the take-off).
drive = [
    {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 20\nbrake 100\nlever OD\nwait 20\n", "max_seconds": 80},
    {"cmd": "engine"},
    {"cmd": "readings"},
    {"cmd": "read", "addr": "0x0172", "len": 1},
    {"cmd": "routine", "text": "brake 0\nthrottle 15\nwait 30\nthrottle 0\nwait 20\nbrake 60\nwait until mph <= 1 timeout 30\nwait 10\n", "max_seconds": 120},
    {"cmd": "engine"},
    {"cmd": "readings"},
    {"cmd": "read", "addr": "0x0172", "len": 1},
] + stored()
w("drive_away_auto", "The 1991 Scorpio automatic, gearbox connected: warm idle in P, 20 s in OD on the brake (the in-gear idle, Dsdrpm 0x0172), away at 15 % for 30 s, coast 20 s, brake to a stand and idle 10 s in OD; the stored codes", plant(AUTO) + drive)
w("drive_away_auto_unplugged", "As drive_away_auto with the gearbox connector unplugged", plant(AUTO) + unplug(True) + drive)
