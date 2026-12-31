#!/bin/bash
# Films a game and measures what flickers in it.
#   tools/playtest/record.sh OUT FRAMES PROGRAM [ARGUMENTS]
# OUT is a path without an ending, outside the repository. It becomes OUT.mp4 (the film), OUT.flick (for
# each frame: number, pixels that went away and came straight back, brightness, jump in brightness) and
# OUT.log. What the game is to do is said by variables of its own, for COLD START for instance:
#   COLDSTART_BOT=7 COLDSTART_SEED=44 COLDSTART_SHOW=title DISPLAY=:7 \
#     tools/playtest/record.sh /tmp/town 1200 target/debug/coldstart
# Needs ffmpeg and python3 with numpy, and a display (see AGENTS.md).
set -u
[ $# -ge 3 ] || { sed -n '2,10p' "$0"; exit 2; }
out=$1; frames=$2; shift 2
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$(dirname "$out")"; rm -f "$out".done "$out".mp4 "$out".flick
python3 "$here/flicker.py" watch "$out" "$frames" & watcher=$!
trap 'touch "$out.done"' EXIT
WAYLAND_DISPLAY= OPNIX_SHOT="$out.png" OPNIX_FRAMES=$(seq -s, 1 "$frames") OPNIX_SIZE=640x360 \
  timeout "${LIMIT:-600}" "$@" > "$out.log" 2>&1
touch "$out.done"; wait $watcher
grep -aE "ERROR|panicked" "$out.log" | head -20
echo "worst frames (number, pixels, brightness, jump):"; sort -k2 -n -r "$out.flick" | head -8
