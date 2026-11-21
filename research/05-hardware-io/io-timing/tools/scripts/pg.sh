#!/bin/bash
# usage: pg.sh file.txt regex  -> prints pdfpage:line
awk -v re="$2" 'BEGIN{p=1} { n=split($0,a,"\f"); if(n>1){p+=n-1} if (tolower($0) ~ tolower(re)) print "p" p ": " $0 }' "$1"
