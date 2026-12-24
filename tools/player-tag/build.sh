#!/bin/sh
# Assemble universal.s and character.s into the .txt files. BINUTILS is the folder with powerpc-eabi-as, for example from an mssb-dtk checkout.
set -e
cd "$(dirname "$0")"
B=${BINUTILS:-../../../mssb-dtk/build/binutils}
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
for N in universal character; do
"$B/powerpc-eabi-as" -mgekko -o "$T/o" $N.s
"$B/powerpc-eabi-objcopy" -O binary -j .text "$T/o" "$T/b"
python3 - "$T/b" > $N.txt <<'PY'
import sys
b = open(sys.argv[1], "rb").read()
if len(b) % 8 == 0:
    b += bytes.fromhex("60000000")
b += bytes(4)
print("C2017814 %08X" % (len(b) // 8))
for i in range(0, len(b), 8):
    print(b[i:i + 4].hex().upper(), b[i + 4:i + 8].hex().upper())
PY
done
