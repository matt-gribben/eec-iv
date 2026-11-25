ROM="research/09-calibrations/GHAJ0/roms/ANTI.bin"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
W=lambda a: B(a)|B(a+1)<<8
def sw(v): return v-0x10000 if v&0x8000 else v
def sb(v): return v-0x100 if v&0x80 else v
def hx(a,n): return " ".join("%02x"%B(a+i) for i in range(n))
print("== scalars (Rf2=0xC1C4 block 0xC4D8-0xC503) ==")
names={0xC4D8:"MAP mode byte [Rf2+314]",0xC4DA:"target ramp step [Rf2+316]",0xC4DC:"fixed-duty hysteresis [Rf2+318]",0xC4DE:"fixed-duty error [Rf2+31A]",0xC4E0:"[Rf2+31C] alt fixed duty enter",0xC4E2:"fixed duty [Rf2+31E]",0xC4E4:"duty [Rf2+320] (Reb.4 band)",0xC4E6:"over/underboost error [Rf2+322]",0xC4E8:"over/underboost RPMx4 min [Rf2+324]",0xC4EA:"over/underboost TP min [Rf2+326]",0xC4EC:"boost enable byte [Rf2+328]",0xC4EE:"cut hysteresis [Rf2+32A]",0xC4F0:"cut error [Rf2+32C]",0xC4F2:"I gain [Rf2+32E]",0xC4F4:"I min (TP>C782) [Rf2+330]",0xC4F6:"I max (TP>C782) [Rf2+332]",0xC4F8:"I min [Rf2+334]",0xC4FA:"I max [Rf2+336]",0xC4FC:"P gain [Rf2+338]",0xC4FE:"acc rise divisor [Rf2+33A]",0xC500:"acc threshold [Rf2+33C]",0xC502:"PWM period [Rf2+33E]"}
for a in range(0xC4D8,0xC504,2):
    print("0x%04X  %s  u=%5d s=%6d  %s"%(a,hx(a,2),W(a),sw(W(a)),names.get(a,"")))
print("== other scalars ==")
for a,n,w in [(0xD446,"fix target [Rf8+128]",2),(0xD448,"fix duty [Rf8+12A]",2),(0xD878,"output config byte",1),(0xD87A,"",2),(0xD87C,"WOT hyst [Rfa+A]",2),(0xD87E,"[Rfa+C]",2),(0xD880,"WOT TP [Rfa+E]",2),(0xD876,"ramp test [Rfa+4]",2),(0xD8D8,"MAP filter k [Rfa+66]",2),(0xD048,"BP default/MAP fault [Rf6+114]",1),(0xD049,"fault hysteresis [Rf6+115]",1),(0xD04A,"[Rf6+116]",2),(0xD2C2,"BP filter k [Rf6+38E]",2),(0xD2C4,"BP stable band [Rf6+390]",2),(0xD2C6,"BP peak margin [Rf6+392]",2),(0xD2C8,"steady hold ms [Rf6+394]",2),(0xD2CA,"steady RPM band [Rf6+396]",2),(0xD2CC,"steady RPM max [Rf6+398]",2),(0xD2CE,"steady RPM min [Rf6+39A]",2),(0xD2D0,"steady TP band [Rf6+39C]",2),(0xDC8A,"HSI2 period min [Rfe+136]",2),(0xDC8C,"HSI2 period max",2),(0xDC9C,"HSI2 no-edge limit [Rfe+148]",1),(0xC1E4,"MAP fault test enable [Rf2+20]",1),(0xDD41,"fault 0x43 threshold",1),(0xDD40,"fault 0x42 threshold",1),(0xDD08,"fault 0x0A threshold",1),(0xDD92,"fault 0x43 increment",1),(0xDD91,"fault 0x42 increment",1),(0xDD59,"fault 0x0A increment",1),(0xDD4A,"fault 0x09 threshold",1),(0xDD58,"fault 0x09 increment",1),(0xDE0E,"WOT MAP-BP band [Rfe+2BA]",2),(0xDE10,"7FFB enable [Rfe+2BC]",1),(0xDE12,"load-limit delay ms [Rfe+2BE]",2),(0xC1E0,"",2),(0xC1E2,"",2),(0xC208,"[Rf2+44] Re1.3 hold",1),(0xDC9A,"MAF range RPM [Rfe+146]",2),(0xDC96,"",2),(0xDC98,"",2),(0xDC94,"",2),(0xDC92,"",2)]:
    v=B(a) if w==1 else W(a)
    print("0x%04X  %s  u=%5d s=%6d  %s"%(a,hx(a,w),v,(sb(v) if w==1 else sw(v)),n))
