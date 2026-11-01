#!/bin/bash
# Runs inside the mssb-dolphin-check image: boots $1 (an ISO, or sys/main.dol of an extracted
# disc) in Dolphin (OpenGL on Mesa llvmpipe, in Xvfb), types the key script $2 and dumps every
# frame as /out/frames/framedump_N.png. Key script lines: "sleep SECONDS" or "key KEYSYM".
set -u
Xvfb :99 -screen 0 1024x768x24 >/dev/null 2>&1 &
sleep 2
export DISPLAY=:99
USERDIR=/out/user
mkdir -p "$USERDIR/Config"
cat > "$USERDIR/Config/Dolphin.ini" <<'INI'
[Core]
GFXBackend = OGL
CPUThread = False
SIDevice0 = 6
SIDevice1 = 0
SIDevice2 = 0
SIDevice3 = 0
EnableCustomRTC = True
CustomRTCValue = 0x386D4380
[Movie]
DumpFrames = True
[Input]
BackgroundInput = True
[Interface]
ConfirmStop = False
[Analytics]
PermissionAsked = True
Enabled = False
INI
cat > "$USERDIR/Config/GFX.ini" <<'INI'
[Settings]
DumpFramesAsImages = True
InternalResolution = 1
INI
# Controller 1 on the keyboard: X = A, Z = B, Return = Start, arrows = stick
cat > "$USERDIR/Config/GCPadNew.ini" <<'INI'
[GCPad1]
Device = XInput2/0/Virtual core pointer
Buttons/A = X
Buttons/B = Z
Buttons/X = C
Buttons/Y = S
Buttons/Z = D
Buttons/Start = Return
Main Stick/Up = Up
Main Stick/Down = Down
Main Stick/Left = Left
Main Stick/Right = Right
Main Stick/Modifier/Range = 50.0
Triggers/L = Q
Triggers/R = W
INI
/usr/games/dolphin-emu-nogui -p x11 -u "$USERDIR" -e "$1" > /out/dolphin.log 2>&1 &
PID=$!
while read -r cmd arg; do
  arg=${arg%$'\r'}   # tolerate a CRLF copy of the key script
  cmd=${cmd%$'\r'}
  case "$cmd" in
    sleep) sleep "$arg" ;;
    key) xdotool keydown "$arg"; sleep 0.15; xdotool keyup "$arg" ;;
  esac
done < "$2"
kill -INT $PID; sleep 3; kill -9 $PID 2>/dev/null
mv "$USERDIR/Dump/Frames" /out/frames
echo "$(ls /out/frames | wc -l) frames"
if [ "$(ls /out/frames | wc -l)" -lt 1000 ]; then
  echo "Dolphin stopped early; /out/dolphin.log:"; tail -20 /out/dolphin.log; exit 1
fi
