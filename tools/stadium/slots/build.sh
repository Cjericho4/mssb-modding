#!/bin/sh
# Assemble menu.s and park.s (used twice) into extra_pages.txt (Gecko lines). $1 = number of extra pages, 1 to 3: extra looks, no hazards, more hazards. Needs the decomp's binutils.
set -eu
cd "$(dirname "$0")"
B=${BINUTILS:-"$HOME/repos/mssb-dtk/build/binutils"}
M=${1:-3}
case "$M" in 1|2|3) ;; *) echo "Choose 1, 2 or 3 pages." >&2; exit 1;; esac
T=$(mktemp -d)
trap 'rm -r -- "$T"' EXIT
python3 hazards.py > "$T/hazards.inc"
cp menu.s park.s "$T/"
assemble_page() {
    "$B/powerpc-eabi-as" -mgekko --defsym MAXPAGE="$M" --defsym STOCK=0 --defsym PROPS="$3" -o o "$1.s"
    "$B/powerpc-eabi-objcopy" -O binary -j .text o "$2"
}
(
    cd "$T"
    assemble_page menu menu 0
    assemble_page park park 0
    assemble_page park props 1
)
python3 - "$T" <<'P' > "$T/extra_pages.txt"
import sys
def c2(addr,orig,b):
    if len(b)%8==0: b+=bytes.fromhex('60000000')
    b+=bytes(4)
    print('20%06X %s'%(addr&0xFFFFFF,orig)); print('C2%06X %08X'%(addr&0xFFFFFF,len(b)//8))      # only while that module is loaded and unpatched
    for i in range(0,len(b),8): print(b[i:i+4].hex().upper(),b[i+4:i+8].hex().upper())
    print('E0000000 80008000')
r=lambda n:open(sys.argv[1]+'/'+n,'rb').read()
c2(0x8065055C,'548307BD',r('menu')); c2(0x8064506C,'7F83E378',r('park')); c2(0x806F8E80,'7FC3F378',r('props'))
P
cp "$T/hazards.inc" hazards.inc
cp "$T/extra_pages.txt" extra_pages.txt
wc -l < extra_pages.txt
