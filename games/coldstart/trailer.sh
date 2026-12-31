#!/bin/bash
# Films the trailer of COLD START and cuts it: games/coldstart/trailer.sh [folder] [shots...]
#
# Every shot is played by the game itself (src/client/film.rs) and written picture by picture, its sound
# with it, so it comes out the same on a slow machine. With names of shots only those are filmed again
# and the rest is kept; with `cut` none is. Needs ffmpeg, and a display (Xvfb will do) at least as large as SIZE.
#
#   SIZE=1920x1080  DETAIL=2  AT_ONCE=4
set -eu
to=$(realpath -m "${1:-target/trailer}"); shift || true
cd "$(dirname "$0")/../.."
export to SIZE="${SIZE:-1920x1080}" DETAIL="${DETAIL:-2}"
mkdir -p "$to"

# Two seconds are a bar of the music. Eight bars each: the dark, the fight, the road, friends, the night, all of it, the name.
cut="sun street face siren
title fight blade loot shells strider train
drive bike glass ash hotel vault mast
wheel dance goal race range five fireworks
build gear trade map revive camp
horde stand pit great1 great2 great3 great4 blast fire
end"

cargo build -p coldstart --bin coldstart --example trailer_music
target=$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')
export game="$to/coldstart"
cp "$target/debug/coldstart" "$game"
"$target/debug/examples/trailer_music" "$to/music.wav"

take() {
    local at="$to/takes/$1"
    rm -rf "$at"; mkdir -p "$at"
    COLDSTART_HOME="$at/home" COLDSTART_DETAIL=$DETAIL COLDSTART_FILM=$1 COLDSTART_FILM_TO="$at" OPNIX_SIZE=$SIZE "$game" > "$at/log" 2>&1 || true
    ffmpeg -v error -y -framerate 30 -i "$at/%05d.ppm" -f s16le -ar 32000 -ac 2 -i "$at/sound.raw" \
        -c:v libx264 -preset fast -crf 12 -pix_fmt yuv420p -c:a pcm_s16le "$to/$1.mkv" && echo "$1: $(find "$at" -name '*.ppm' | wc -l) pictures"
    rm -f "$at"/*.ppm
}
export -f take
again="${*:-$cut}"
[ "$again" = cut ] || printf '%s\n' $again | xargs -P "${AT_ONCE:-4}" -I{} bash -c 'take {}'

for s in $cut; do echo "file '$to/$s.mkv'"; done > "$to/cut.txt"
long=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$to/music.wav")
# The night is lifted a little, for screens in lit rooms. What happens is heard over the music, and nothing clips.
ffmpeg -v error -y -f concat -safe 0 -i "$to/cut.txt" -i "$to/music.wav" -filter_complex "
    [0:v]eq=gamma=1.22:contrast=1.06:saturation=1.18,fade=in:d=0.8,fade=out:st=$(awk "BEGIN{print $long-1.2}"):d=1.2[v];
    [0:a]acompressor=threshold=0.06:ratio=4:attack=3:release=180:makeup=2,volume=1.0,asplit[s][key]; [1:a]volume=1.05[m];
    [m][key]sidechaincompress=threshold=0.15:ratio=1.7:attack=8:release=200[low];
    [low][s]amix=inputs=2:normalize=0,volume=1.05,alimiter=limit=0.8:attack=4:release=80:level=0,aresample=48000,afade=in:d=0.4,afade=out:st=$(awk "BEGIN{print $long-2.5}"):d=2.5[a]" \
    -map '[v]' -map '[a]' -t "$long" -c:v libx264 -preset slow -crf "${CRF:-20}" -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart "$to/cold_start_trailer.mp4"
echo "$to/cold_start_trailer.mp4"
