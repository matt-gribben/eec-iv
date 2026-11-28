#!/bin/sh
# Rebuild the Ford manuals that are kept in git as parts (each under GitHub's 100 MB limit),
# check each against its sha256, and copy it to every path the corpus cites it by.
# See LARGE-FILES.md. Run from anywhere: sh research/10-sources/join-large-files.sh
set -eu
cd "$(dirname "$0")"

sha() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
    else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

# join <parts prefix> <sha256> <path> [<path> ...]
join() {
    prefix=$1; want=$2; shift 2
    tmp="$1.joining"
    cat "$prefix".part* > "$tmp"
    got=$(sha "$tmp")
    if [ "$got" != "$want" ]; then
        rm -f "$tmp"
        echo "$prefix: sha256 $got, expected $want" >&2
        exit 1
    fi
    first=$1; shift
    mv "$tmp" "$first"
    for p in "$@"; do cp "$first" "$p"; done
    echo "$first: ok"
}

join split/EEC-IV-Software-Manual.pdf 40c83919cb69bfc5c784a8839ac925e8702f11191ee0a93f2df22c350b162f16 \
    8065/EEC-IV-Software-Manual.pdf EEC-IV_Software_Manual.pdf
