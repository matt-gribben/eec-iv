import json,sys
PRE=[{"cmd":"set_hsi_wave","pin":2,"hz":100},
{"cmd":"set_ad","channel":1,"counts":512},{"cmd":"set_ad","channel":2,"counts":700},
{"cmd":"set_ad","channel":8,"counts":130},{"cmd":"set_ad","channel":9,"counts":560},
{"cmd":"set_ad","channel":7,"counts":180},{"cmd":"set_ad","channel":6,"counts":130},
{"cmd":"set_ad","channel":11,"counts":200},
{"cmd":"set_pip_rpm","rpm":900,"pips_per_rev":2},{"cmd":"run","seconds":10},
{"cmd":"set_pip_rpm","rpm":2500,"pips_per_rev":2},{"cmd":"set_hsi_wave","pin":5,"hz":110},
{"cmd":"set_ad","channel":7,"counts":380},{"cmd":"set_ad","channel":6,"counts":300},
{"cmd":"run","seconds":15},{"cmd":"snapshot","name":"p"}]
def w(fn,lines):
    open(fn,'w').write('\n'.join(json.dumps(l) for l in lines)+'\n')
def le(v): return [v&255,v>>8]
