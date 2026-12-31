#!/usr/bin/env bash
# Do join codes get through real routers? Builds a small internet on this computer (network
# namespaces, two houses with a router each, a phone book in the middle) and has one join the other.
#
#   sudo tools/nat_test.sh             every case; needs Linux, root, iproute2 and iptables
#   sudo tools/nat_test.sh house       just one of: house plain forwarded
#   sudo tools/nat_test.sh game coldstart [case]   the game itself: its tests need a `one_side_of_two_houses`
#
# house      both behind one router that does not lead back in, and broadcasts do not arrive
# plain      two houses, ordinary routers
# forwarded  both routers give every line another port, but the host's has the game's port opened by hand
# (One such router and nothing opened cannot be got through without a computer in between.)
set -u
jobs=()
cd "$(dirname "$0")/.."
# The program with the tests of a crate in it: which crate, and more words for cargo.
tests_of() { local want=$1; shift; cargo test -p "$want" "$@" --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4; }
play_with=
if [ "${1:-}" = game ]; then play_with=${NAT_GAME:-$(tests_of "$2" --test doors)}; shift 2; [ -x "$play_with" ] || { echo "that game has no tests/doors.rs that builds"; exit 1; }; fi
bin=${NAT_BIN:-$(tests_of oz_net --lib)}
[ -x "$bin" ] || { echo "the tests of oz_net do not build"; exit 1; }
cases=("$@"); [ $# -gt 0 ] || cases=(house plain forwarded)
work=$(mktemp -d)
spaces="oznet ozr1 ozr2 ozhost ozguest"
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
    cable oznet 11.0.0.1/24 ozr1 11.0.0.2/24; router ozr1 "$last" "$([ "$case" = forwarded ] && echo --random-fully)"; out=$last
    within ozr1 ip route add default via 11.0.0.1
    if [ "$case" = house ]; then
        # One router with a room each for the two: they reach each other, but calls to all do not.
        cable ozr1 192.168.1.1/24 ozhost 192.168.1.20/24; within ozhost ip route add default via 192.168.1.1
        cable ozr1 192.168.2.1/24 ozguest 192.168.2.30/24; within ozguest ip route add default via 192.168.2.1
    else
        cable ozr1 192.168.1.1/24 ozhost 192.168.1.20/24; within ozhost ip route add default via 192.168.1.1
        cable oznet 12.0.0.1/24 ozr2 12.0.0.2/24; router ozr2 "$last" "$([ "$case" != plain ] && echo --random-fully)"
        within ozr2 ip route add default via 12.0.0.1
        cable ozr2 192.168.7.1/24 ozguest 192.168.7.30/24; within ozguest ip route add default via 192.168.7.1
        # (The port of the test, and the one the games open.)
        [ "$case" = forwarded ] && for port in 27681 27650; do within ozr1 iptables -t nat -A PREROUTING -i "$out" -p udp --dport $port -j DNAT --to 192.168.1.20; done
    fi
    rm -f "$work/nodes"
    play() { local n=$1 test=$2; shift 2; mkdir -p "$work/$n/opnix-zone"; cp "$work/nodes" "$work/$n/opnix-zone/dht-nodes.txt" 2>/dev/null
        within "$n" env XDG_CACHE_HOME="$work/$n" "$@" "$bin" --ignored --nocapture "$test"; }
    play oznet a_phone_book_for_others OZ_SWARM=9.9.9.9 OZ_NODES="$work/nodes" >/dev/null 2>&1 &
    until [ -s "$work/nodes" ]; do sleep 0.1; done
    bin=${play_with:-$bin}; play ozhost one_side_of_two_houses OZ_SIDE=host > "$work/host.log" 2>&1 &
    sleep 2
    play ozguest one_side_of_two_houses OZ_SIDE=guest > "$work/guest.log" 2>&1
    [ -n "${NAT_SHOW:-}" ] && sed "s/^/$case host: /" "$work/host.log" && sed "s/^/$case guest: /" "$work/guest.log"
    said=$(grep -ohE "GUEST: .*|NOT THROUGH.*" "$work/guest.log" | head -1)
        printf '%-10s %s\n' "$case" "${said:-$(tail -2 "$work/guest.log")}"
    [[ $said == GUEST* ]]
}

clear_up
for c in "${cases[@]}"; do ( trap - EXIT; one "$c" ) & jobs+=($!); done
failed=0
for j in "${jobs[@]}"; do wait "$j" || failed=1; done
exit $failed
