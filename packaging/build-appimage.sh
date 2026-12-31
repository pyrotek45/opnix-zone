#!/usr/bin/env bash
# Builds self-contained AppImages into dist/: OpnixZone with every game in it, and one per game.
#   packaging/build-appimage.sh            # all of them
#   packaging/build-appimage.sh opnix_zone # just the one with every game
#   packaging/build-appimage.sh iron_town  # just one
# Needs: cargo, curl, mksquashfs (squashfs-tools) and the ALSA, udev and
# Wayland headers (libasound2-dev libudev-dev libwayland-dev).
#
# An AppImage is the AppImage runtime (a small static launcher) followed by a
# squashfs image of the app folder; we assemble exactly that.
# Portability: with cargo-zigbuild installed (`pip install ziglang
# cargo-zigbuild`) the games link against glibc 2.31, so the AppImages run on
# any distro from about 2020 on (Ubuntu 20.04, Debian 11, SteamOS). Without
# it they need a glibc as new as the build machine's.
set -euo pipefail
cd "$(dirname "$0")/.."
packaging/latest.sh # stops when a game would be an old one
GAMES=("${@:-opnix_zone iron_town slipstone nightpatch reflex ledge starbreak faultline ripcord hush coldstart gapworks gos-engine sluice}")
read -ra GAMES <<< "${GAMES[*]}"
mkdir -p dist target/appimage
BUILT=${CARGO_TARGET_DIR:-target} # where cargo puts what it builds

RUNTIME=target/appimage/runtime-x86_64
if [ ! -s "$RUNTIME" ]; then
  curl -fsSL -o "$RUNTIME" https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
fi

for game in "${GAMES[@]}"; do
  kind="Game;ActionGame;"
  case "$game" in
    # (Servers: "AppImage iron_town server ...", which the program does itself.)
    opnix_zone)  title="Opnix Zone";  name=OpnixZone;  server="";           blurb="Every Opnix Zone game in one program" ;;
    iron_town)   title="Iron Town";   name=IronTown;   server=iron_server;  blurb="Retro robot team deathmatch with bots and online play" ;;
    # (No server: rooms are hosted from inside the game.)
    slipstone)   title="Slipstone";   name=Slipstone;  server="";           blurb="Marble racing against the clock, with a level editor and peer-to-peer rooms" ;;
    nightpatch)  title="Nightpatch";  name=Nightpatch; server="";           blurb="A music studio to build, patch and play in together" ;;
    reflex)      title="REFLEX";      name=Reflex;     server="";           blurb="Turn their light back on eighteen keepers, first person, alone or together" ;;
    ledge)       title="LEDGE";       name=Ledge;      server="";           blurb="Late for work over the roofs, first person, up to eight players" ;;
    starbreak)   title="STARBREAK";   name=Starbreak;  server="";           blurb="Ten skies and ten bosses, third person, up to four pilots" ;;
    faultline)   title="FAULTLINE";   name=Faultline;  server="";           blurb="Real-time strategy: five peoples, bots, build orders and a map maker" ;;
    # (No server: whoever opens a game is one of its players.)
    ripcord)     title="RIPCORD";     name=Ripcord;    server="";           blurb="A town that settles everything with spinning tops, up to eight players" ;;
    hush)        title="Hush";        name=Hush;       server="";           blurb="A dark first-person roguelike under a town that does not dream" ;;
    coldstart)   title="Cold Start";  name=ColdStart;  server="";           blurb="Loot, drive and board up in an endless world without a sun" ;;
    gapworks)    title="Gapworks";    name=Gapworks;   server="";           blurb="Build machines from bricks and drive them over the gap, alone or with friends" ;;
    gos-engine)  title="GOS-ENGINE";       name=GosEngine;      server="";           blurb="Make your own games, and play them with friends" ;;
    sluice)      title="Sluice";      name=Sluice;     server="";           blurb="Share files with friends, straight from computer to computer" ;;
    *) echo "unknown game: $game" >&2; exit 1 ;;
  esac
  if [ "$game" = gos-engine ]; then kind="Development;Game;"; fi
  if [ "$game" = sluice ]; then kind="Network;FileTransfer;"; fi
  if command -v cargo-zigbuild >/dev/null; then
    # Only the sonames of ALSA / udev / wayland are linked; the player's own copies load at run time.
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-Wl,--allow-shlib-undefined" \
      cargo zigbuild --locked --release --target x86_64-unknown-linux-gnu.2.31 -p "$game" --bins
    bin=$BUILT/x86_64-unknown-linux-gnu/release
  else
    cargo build --locked --release -p "$game" --bins
    bin=$BUILT/release
  fi
  dir="target/appimage/$name.AppDir"
  rm -rf "$dir"; mkdir -p "$dir/usr/bin"
  cp "$bin/$game" ${server:+"$bin/$server"} "$dir/usr/bin/"
  strip "$dir/usr/bin/"* || true
  cp "packaging/$game.png" "$dir/$game.png"
  ln -sf "$game.png" "$dir/.DirIcon"
  cat > "$dir/$game.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$title
Comment=$blurb
Exec=$game
Icon=$game
Categories=$kind
Terminal=false
DESKTOP
  # Runs the game; "AppImage server ..." runs the dedicated server instead, if it has one.
  cat > "$dir/AppRun" <<APPRUN
#!/bin/sh
here="\$(dirname "\$(readlink -f "\$0")")"
if [ "\$1" = "server" ] && [ -n "$server" ]; then shift; exec "\$here/usr/bin/$server" "\$@"; fi
exec "\$here/usr/bin/$game" "\$@"
APPRUN
  chmod +x "$dir/AppRun"
  image="target/appimage/$name.squashfs"
  rm -f "$image"
  mksquashfs "$dir" "$image" -root-owned -noappend -comp zstd -quiet
  cat "$RUNTIME" "$image" > "dist/$name-x86_64.AppImage"
  # Which files its gos-engine can play, where gos-engine looks for it: inside the image it is squeezed (see gos-engine/editor/src/export.rs).
  grep -aoE -m1 'GOS-PLAYS-FILE:[0-9]{4};' "$dir/usr/bin/$game" | head -n1 | tr -d '\n' >> "dist/$name-x86_64.AppImage" || true
  chmod +x "dist/$name-x86_64.AppImage"
  echo "built dist/$name-x86_64.AppImage"
done
