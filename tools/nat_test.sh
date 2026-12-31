#!/usr/bin/env bash
# Do join codes get through real routers? Builds a small internet on this computer (network
# namespaces, two houses with a router each, a phone book in the middle) and has one join the other.
#
#   sudo tools/nat_test.sh             every case; needs Linux, root, iproute2 and iptables
#   sudo tools/nat_test.sh house       just one of: house plain forwarded guest host
#   sudo tools/nat_test.sh game coldstart [case]   the game itself: its tests need a `one_side_of_two_houses`
#
# house      both behind one router that does not lead back in, and broadcasts do not arrive
# plain      two houses, ordinary routers
# forwarded  both routers give every line another port, but the host's has the game's port opened by hand
# guest      the guest's router gives every line another port, nothing is opened (phones, many providers)
# host       the same with the host's
# (Two such routers and nothing opened cannot be got through without a computer in between.)
#
#   sudo OZ_GAME=target/release/faultline DISPLAY=:7 tools/nat_test.sh guest
#
# With OZ_GAME two copies of a whole game play each other from the two houses instead, over a slow line that
# loses packets (OZ_LINE="40 8 2": milliseconds each way, give or take, percent lost), as the scripts OZ_HOST and OZ_GUEST say (CODE stands for
# the code). OZ_TROUBLE="40:cut 60:port": after so many seconds the guest's line is dead for ten,
# or their router forgets who was talking and gives out other ports. Their logs land in OZ_LOGS.
set -u
jobs=()
cd "$(dirname "$0")/.."
# The program with the tests of a crate in it: which crate, and more words for cargo.
tests_of() { local want=$1; shift; cargo test -p "$want" "$@" --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4; }
play_with=
if [ "${1:-}" = game ]; then play_with=${NAT_GAME:-$(tests_of "$2" --test doors)}; shift 2; [ -x "$play_with" ] || { echo "that game has no tests/doors.rs that builds"; exit 1; }; fi
bin=${NAT_BIN:-$(tests_of oz_net --lib)}
[ -x "$bin" ] || { echo "the tests of oz_net do not build"; exit 1; }
cases=("$@"); [ $# -gt 0 ] || cases=(house plain forwarded guest host)
work=$(mktemp -d)
spaces="ozslow oznet ozr1 ozr2 ozhost ozguest"
# (Every case has an internet of its own, so that they can run side by side.)
clear_up() { for c in "${cases[@]}"; do for n in $spaces; do ip netns pids "$n-$c" 2>/dev/null | xargs -r kill 2>/dev/null; ip netns del "$n-$c" 2>/dev/null; done; done; }
trap 'clear_up; rm -rf "$work"' EXIT
within() { local n=$1; shift; ip netns exec "$n-$case" "$@"; }

# A cable between two rooms: cable room address room address
cable() {
    local a="v$RANDOM$RANDOM" b="w$RANDOM$RANDOM"
    ip link add "$a" type veth peer name "$b"
    ip link set "$a" netns "$1-$case"; ip link set "$b" netns "$3-$case"
    within "$1" ip addr add "$2" dev "$a"; within "$1" ip link set "$a" up
    within "$3" ip addr add "$4" dev "$b"; within "$3" ip link set "$b" up
    last=$b; first=$a
}

# The guest's way to the internet, by way of slow_line.py.
slow_cable() {
    cable oznet 12.0.0.1/24 ozslow 0.0.0.0/32; local near=$last d n
    cable ozslow 0.0.0.0/32 ozr2 12.0.0.2/24
    within ozslow python3 tools/slow_line.py "$near" "$first" ${OZ_LINE:-40 8 2} & sleep 0.5
}
# (Every sum has to be right in a frame that a program carries.)
honest() { local n d; for n in $spaces; do for d in $(within "$n" ip -o link | grep -o '[vw][0-9]*@' | tr -d @); do within "$n" ethtool -K "$d" tx off rx off gso off gro off tso off; done; done >/dev/null 2>&1; }

# router name outside-address extra-iptables-words
router() { within "$1" sysctl -qw net.ipv4.ip_forward=1; within "$1" iptables -t nat -A POSTROUTING -o "$2" -j MASQUERADE ${3:-}
    # Nobody comes in who was not called.
    within "$1" iptables -A FORWARD -i "$2" -m conntrack --ctstate ESTABLISHED,RELATED,DNAT -j ACCEPT
    within "$1" iptables -A FORWARD -i "$2" -j DROP
    # (Nor does the router take it for itself: it would then hold that port, and give us another.)
    within "$1" iptables -A INPUT -i "$2" -j DROP; }

one() {
    case=$1; work=$work/$case; mkdir "$work"
    for n in $spaces; do ip netns add "$n-$case"; within $n ip link set lo up; done
    within oznet sysctl -qw net.ipv4.ip_forward=1
    within oznet ip addr add 9.9.9.9/32 dev lo
    cable oznet 11.0.0.1/24 ozr1 11.0.0.2/24; router ozr1 "$last" "$([[ $case = forwarded || $case = host ]] && echo --random-fully)"; out=$last
    within ozr1 ip route add default via 11.0.0.1
    if [ "$case" = house ]; then
        # One router with a room each for the two: they reach each other, but calls to all do not.
        cable ozr1 192.168.1.1/24 ozhost 192.168.1.20/24; within ozhost ip route add default via 192.168.1.1
        cable ozr1 192.168.2.1/24 ozguest 192.168.2.30/24; within ozguest ip route add default via 192.168.2.1
    else
        cable ozr1 192.168.1.1/24 ozhost 192.168.1.20/24; within ozhost ip route add default via 192.168.1.1
        if [ -n "${OZ_GAME:-}" ]; then slow_cable; else cable oznet 12.0.0.1/24 ozr2 12.0.0.2/24; fi; last_out=$last; router ozr2 "$last" "$([[ $case = forwarded || $case = guest ]] && echo --random-fully)"
        within ozr2 ip route add default via 12.0.0.1
        cable ozr2 192.168.7.1/24 ozguest 192.168.7.30/24; guest_end=$last; within ozguest ip route add default via 192.168.7.1
        # (The port of the test, and the one the games open.)
        [ "$case" = forwarded ] && for port in 27681 27650; do within ozr1 iptables -t nat -A PREROUTING -i "$out" -p udp --dport $port -j DNAT --to 192.168.1.20; done
    fi
    rm -f "$work/nodes"
    play() { local n=$1 test=$2; shift 2; mkdir -p "$work/$n/opnix-zone"; cp "$work/nodes" "$work/$n/opnix-zone/dht-nodes.txt" 2>/dev/null
        within "$n" env XDG_CACHE_HOME="$work/$n" "$@" "$bin" --ignored --nocapture "$test"; }
    play oznet a_phone_book_for_others OZ_SWARM=9.9.9.9 OZ_NODES="$work/nodes" >/dev/null 2>&1 &
    until [ -s "$work/nodes" ]; do sleep 0.1; done
    [ -n "${OZ_GAME:-}" ] && { honest; game; return; }
    bin=${play_with:-$bin}; play ozhost one_side_of_two_houses OZ_SIDE=host > "$work/host.log" 2>&1 &
    sleep 2
    play ozguest one_side_of_two_houses OZ_SIDE=guest > "$work/guest.log" 2>&1
    [ -n "${NAT_SHOW:-}" ] && sed "s/^/$case host: /" "$work/host.log" && sed "s/^/$case guest: /" "$work/guest.log"
    said=$(grep -ohE "GUEST: .*|NOT THROUGH.*" "$work/guest.log" | head -1)
        printf '%-10s %s\n' "$case" "${said:-$(tail -2 "$work/guest.log")}"
    [[ $said == GUEST* ]]
}

# A whole game in place of the test.
game() {
    local logs=${OZ_LOGS:-$work} n t what
    mkdir -p "$logs"
    start() { local n=$1; shift; mkdir -p "$work/$n/opnix-zone"; cp "$work/nodes" "$work/$n/opnix-zone/dht-nodes.txt"
        within "$n" env OZ_REAL=1 WAYLAND_DISPLAY= OPNIX_HOME="$work/$n" XDG_CONFIG_HOME="$work/$n" XDG_CACHE_HOME="$work/$n" OZ_SHOTS="$logs" OZ_SIZE="${OZ_SIZE:-640x360}" OZ_SCRIPT="$1" timeout "${OZ_TIME:-150}" "$OZ_GAME" > "$logs/$n-$case.log" 2>&1; }
    start ozhost "$OZ_HOST" & local host=$!
    local code=
    for t in $(seq 120); do sleep 0.5; code=$(grep -a "^ROOM" "$logs/ozhost-$case.log" | cut -d' ' -f2); [ -n "$code" ] && break; done
    start ozguest "${OZ_GUEST//CODE/$code}" & local guest=$!
    for t in ${OZ_TROUBLE:-}; do ( sleep "${t%%:*}"; what=${t#*:}
        case $what in
            cut) within ozguest ip link set "$guest_end" down; sleep ${OZ_CUT:-10}
                 within ozguest ip link set "$guest_end" up; within ozguest ip route add default via 192.168.7.1;;
            port) within ozr2 iptables -t nat -F POSTROUTING; within ozr2 iptables -t nat -A POSTROUTING -o "$last_out" -j MASQUERADE --random-fully; within ozr2 conntrack -F 2>/dev/null || echo "NO CONNTRACK TOOL";;
        esac ) & done
    wait $host $guest
    echo "$case: played, logs in $logs"
}

clear_up
for c in "${cases[@]}"; do ( trap - EXIT; one "$c" ) & jobs+=($!); done
failed=0
for j in "${jobs[@]}"; do wait "$j" || failed=1; done
exit $failed
