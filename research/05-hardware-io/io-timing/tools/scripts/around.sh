#!/bin/zsh
# around.sh IMAGE PC BEFORE AFTER  -> walked-code listing lines around PC
HERE=${0:A:h}
REPO=${REPO:-$HERE/../../../../..}
B=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR (the dcl-research tools build)}/release
L=${OUT:?set OUT}/lst
mkdir -p $L
key=${1//\//_}
if [ ! -s $L/$key.lst ]; then (cd $REPO/research/06-diagnostics/dcl-research/tools && $B/listing $1 2000 ffff > $L/$key.lst); fi
grep -n "^$2:" $L/$key.lst | head -1 | cut -d: -f1 | read n
[ -z "$n" ] && { echo "pc $2 not found"; exit; }
sed -n "$((n-$3)),$((n+$4))p" $L/$key.lst
