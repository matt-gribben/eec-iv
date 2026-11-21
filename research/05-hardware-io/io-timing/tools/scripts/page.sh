#!/bin/bash
# usage: page.sh file.txt N [M] -> print pdf pages N..M
awk -v a="$2" -v b="${3:-$2}" 'BEGIN{RS="\f"} NR>=a && NR<=b {print "=== PDF PAGE " NR " ==="; print}' "$1"
