#!/bin/bash
# Does every game come up? Starts each from the program with all games, on a display of its own, and takes a picture.
#   tools/playtest/start_all.sh OUT [GAME...]
# OUT is a folder outside the repository: GAME.png and GAME.log land in it. Fails when one of them stops by itself,
# panics, writes an ERROR or shows nothing. What compiles and passes its tests can still end at its first picture:
# plugins added twice, shaders, whatever is only there with a graphics card. Then look at the pictures.
# Needs Xvfb, xdotool, ImageMagick, a Vulkan driver (mesa-vulkan-drivers makes one in software), and a built program:
#   cargo build --workspace --bins
# SECONDS_EACH=45: how long each is given. AT_ONCE=2: how many side by side. KEYS="Return Return": pressed one after
# another once it is up, and the picture is of what comes after. SIZE=1280x800: another window.
set -u
[ $# -ge 1 ] || { sed -n '2,11p' "$0"; exit 2; }
out=$(mkdir -p "$1" && cd "$1" && pwd); shift
cd "$(dirname "$0")/../.."
program=${PROGRAM:-target/debug/opnix_zone}
[ -x "$program" ] || { echo "$program is not built"; exit 2; }
games=("$@"); [ $# -gt 0 ] || mapfile -t games < <(grep -oP '^\s+id: "\K[^"]+' games/opnix_zone/src/games.rs)

one() {
    local game=$1 display=$2 said=
    Xvfb ":$display" -noreset -screen 0 "${SIZE:-1280x720}x24" >/dev/null 2>&1 & local screen=$!
    sleep 1
    # (A home of its own, so that nobody's saves are touched.)
    mkdir -p "$out/home/$game"
    HOME="$out/home/$game" XDG_CONFIG_HOME="$out/home/$game" WAYLAND_DISPLAY= DISPLAY=":$display" "$program" "$game" > "$out/$game.log" 2>&1 & local run=$!
    for ((i = 0; i < ${SECONDS_EACH:-45}; i++)); do kill -0 $run 2>/dev/null || break; sleep 1; done
    export DISPLAY=":$display"
    for key in ${KEYS:-}; do
        xdotool search --onlyvisible --name . windowfocus 2>/dev/null
        xdotool keydown "$key"; sleep 0.4; xdotool keyup "$key"; sleep 6
    done
    import -window root "$out/$game.png"
    kill -0 $run 2>/dev/null || said="stopped by itself"
    [ "$(convert "$out/$game.png" -format '%[fx:standard_deviation>0.004]' info:)" = 1 ] || said="$said, shows nothing"
    grep -aqE 'ERROR|panicked' "$out/$game.log" && said="$said, $(grep -aE -A1 'ERROR|panicked' "$out/$game.log" | head -2 | cut -c1-300 | tr '\n' ' ')"
    # (The game first: one that loses its display says so as an ERROR.)
    kill $run 2>/dev/null; wait $run 2>/dev/null; kill $screen 2>/dev/null; wait $screen 2>/dev/null
    if [ -n "$said" ]; then echo "WRONG $game: ${said#, }"; return 1; fi
    echo "ok    $game"
}

bad=0 jobs=() display=40
for game in "${games[@]}"; do
    # (Counted up out here: inside a line that ends in `&` it would be counted in a copy, and all share one display.)
    display=$((display + 1))
    one "$game" "$display" & jobs+=($!)
    if [ ${#jobs[@]} -ge "${AT_ONCE:-2}" ]; then wait "${jobs[0]}" || bad=1; jobs=("${jobs[@]:1}"); fi
done
for job in "${jobs[@]}"; do wait "$job" || bad=1; done
# Two that look alike to the dot are one screen seen twice, and say nothing of the second game.
twice=$(for game in "${games[@]}"; do md5sum "$out/$game.png"; done 2>/dev/null | sort | uniq -D -w32 | awk '{n=$2; sub(".*/", "", n); printf "%s ", n}')
[ -z "$twice" ] || { echo "WRONG the same picture: $twice"; bad=1; }
exit $bad
