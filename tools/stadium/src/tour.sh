#!/bin/sh
# Assemble tour.s and print the words for `CODE` in tour.rs. Needs the decompilation's binutils, or BINUTILS.
set -eu
B=${BINUTILS:-"$HOME/repos/mssb-dtk/build/binutils"}
T=$(mktemp -d)
trap 'rm -r -- "$T"' EXIT
"$B/powerpc-eabi-as" -mgekko -o "$T/o" "$(dirname "$0")/tour.s"
"$B/powerpc-eabi-objcopy" -O binary -j .text "$T/o" "$T/b"
od -An -v -tx1 -w4 "$T/b" | tr -d ' ' | sed 's/.*/0x&,/' | paste -sd' ' | fold -s -w 96
