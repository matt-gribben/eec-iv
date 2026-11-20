#!/bin/sh
# r.sh LST lo hi : print listing lines with address in [lo,hi]
awk -v lo=$((0x$2)) -v hi=$((0x$3)) '{a=substr($1,1,4); v=0; for(i=1;i<=4;i++){c=index("0123456789abcdef",substr(a,i,1))-1; v=v*16+c}; if(v>=lo && v<=hi) print}' $1
