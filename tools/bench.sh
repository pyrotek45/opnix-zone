#!/usr/bin/env bash
# How long a frame of each game takes at its best settings, without a graphics card or hands.
#
#   cargo build --release -p opnix_zone --features profile
#   tools/bench.sh OUT_DIR [game...]        shelf slipstone reflex ledge starbreak nightpatch
#                                           gapworks hush iron_town zombies coldstart faultline
#
# Prints milliseconds of work a frame (all processors together: with lavapipe that is the drawing
# too) and keeps a picture and the whole profile of each in OUT_DIR. The scripts play the same scene
# every time, so two builds can be compared. One at a time: they fight over the processors.
# Each stops once two readings agree within 3%. BENCH_SECONDS (24): how long it may take at most.
# coldstart has no picture: it is what the thread that makes the pictures has to do that is measured, driving and
# fighting (its rules, its land and its words), and what it would ask of a graphics card.
# BENCH_BIN: another program. BENCH_SIZE: 1280x720. BENCH_LEVEL: another level.
set -u
out=${1:?where the results go}; shift
games=("$@"); [ $# -gt 0 ] || games=(shelf slipstone reflex ledge starbreak nightpatch gapworks hush iron_town zombies coldstart faultline)
bin=${BENCH_BIN:-$(dirname "$0")/../target/release/opnix_zone}
seconds=${BENCH_SECONDS:-24}
display=${BENCH_DISPLAY:-:97}
mkdir -p "$out"
# A player's folder of its own: everything at its best, and nothing that lowers it by itself.
home=$(mktemp -d)
mkdir -p "$home/opnix-zone/nightpatch" "$home/opnix-zone/hush"
printf 'volume=0\nvsync=false\n' > "$home/opnix-zone/shared.txt"
printf 'look=99\ngraphics_chosen=true\nauto_resolution=false\nvsync=false\nvolume=0\n' > "$home/opnix-zone/settings.txt"
printf '{"quality":2}' > "$home/opnix-zone/nightpatch/settings.json"
printf 'detail=3\n' > "$home/opnix-zone/hush/options.txt"
Xvfb "$display" -noreset -screen 0 "${BENCH_SIZE:-1280x720}x24" >/dev/null 2>&1 &
screen=$!
trap 'kill $screen 2>/dev/null; rm -rf "$home"' EXIT
sleep 1
export DISPLAY=$display WAYLAND_DISPLAY= XDG_CONFIG_HOME=$home OPNIX_PROFILE=${OPNIX_PROFILE:-3}
forever=100000

play() {
    case $1 in
        shelf) "$bin" --shelf ;;
        slipstone) SLIPSTONE_SCRIPT="wait 1; key Enter; wait 1; key Enter; wait $forever" "$bin" slipstone ;;
        reflex | ledge | starbreak) OZ_SCRIPT="bot; begin; sky; bench all $forever" "$bin" "$1" ;;
        faultline) OZ_SCRIPT="wait 1; key Enter; wait .5; map 0; people 0 0; foe 1 3; seed 9; key Enter; wait 3; both; skip 500; wait 1; bench all $forever" "$bin" faultline ;;
        nightpatch) NIGHTPATCH_START=${BENCH_LEVEL:-1} NIGHTPATCH_SCRIPT="look -4.6 1.75 3.4 35 -4 80; wait $forever" "$bin" nightpatch ;;
        gapworks) GAPWORKS_SHOTS=$home GAPWORKS_STAY=1 "$bin" gapworks "${BENCH_LEVEL:-26}" ;;
        hush) HUSH_SHOW=walk:${BENCH_LEVEL:-3} "$bin" hush ;;
        iron_town) OPNIX_AUTOSTART=1 OZ_TOUR="0,14,0,30,2,30" "$bin" iron_town --solo --seed 7 --mode 8 ;;
        zombies) OPNIX_AUTOSTART=1 "$bin" iron_town --solo --seed 7 --mode 6 ;;
        *) echo "no game called $1" >&2; return 1 ;;
    esac
}

# The last two readings, after three for loading, are the same, and there is a world on the screen.
settled() {
    grep -a 'PROFILE' "$1" | awk '/frames,/ { seen = 0 } /main_opaque_pass_3d.elapsed_gpu/ { seen = $2 > 1 } END { exit !seen }' || return 1
    grep -a 'PROFILE.*frames,' "$1" | awk '{ was = now; now = $7; n++ } END { exit !(n > 4 && now > 0 && was / now < 1.03 && now / was < 1.03) }'
}

for game in "${games[@]}"; do
    log=$out/$game.log
    if [ "$game" = coldstart ]; then
        COLDSTART_GAUGE=${COLDSTART_GAUGE:-"stand,10;run,15;fight,25;drive,60"} "$bin" coldstart > "$log" 2>&1
        grep -a 'GAUGE [a-z]\|the main thread\|the card' "$log" | sed "s/GAUGE/$game/"
        continue
    fi
    play "$game" > "$log" 2>&1 &
    shell=$!
    began=$SECONDS
    until settled "$log" || [ $((SECONDS - began)) -ge "$seconds" ] || ! kill -0 $shell 2>/dev/null; do sleep 0.5; done
    died=; kill -0 $shell 2>/dev/null || died='   IT ENDED BY ITSELF'
    import -window root "$out/$game.png" 2>/dev/null
    pkill -P $shell 2>/dev/null; kill $shell 2>/dev/null; wait $shell 2>/dev/null
    printf '%-11s %s%s%s\n' "$game" "$(grep -a 'PROFILE.*frames,' "$log" | tail -1 | sed 's/PROFILE //')" "$(grep -aq ' ERROR ' "$log" && echo '   ERRORS IN THE LOG')" "$died"
done
