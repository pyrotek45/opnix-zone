#!/usr/bin/env bash
# Cross-compiles the Windows builds from Linux into dist/:
# OpnixZone.exe with every game in it; IronTown.exe, Slipstone.exe, Nightpatch.exe, Reflex.exe,
# Ledge.exe, Starbreak.exe, Ripcord.exe, Hush.exe, Gapworks.exe and Sluice.exe; and a zip of each, with its dedicated server if it has one.
#   packaging/build-windows.sh            # every game
#   packaging/build-windows.sh slipstone  # just one
# Needs: rustup target add x86_64-pc-windows-gnu, and the MinGW-w64 compiler
# (apt install gcc-mingw-w64-x86-64). On Windows itself, plain
# `cargo build --release -p iron_town` gives the same exe.
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
mkdir -p dist
for pair in opnix_zone:OpnixZone: iron_town:IronTown:iron_server slipstone:Slipstone: nightpatch:Nightpatch: reflex:Reflex: ledge:Ledge: starbreak:Starbreak: faultline:Faultline: ripcord:Ripcord: hush:Hush: gapworks:Gapworks: sluice:Sluice:; do
  IFS=: read -r game name server <<< "$pair"
  if [ $# -gt 0 ] && [[ " $* " != *" $game "* ]]; then continue; fi
  cargo build --release --target $TARGET -p "$game" --bins
  out="target/$TARGET/release"
  x86_64-w64-mingw32-strip "$out/$game.exe" ${server:+"$out/$server.exe"} || true
  cp "$out/$game.exe" "dist/$name.exe"
  stage="target/windows-zip/$name"
  rm -rf "$stage"; mkdir -p "$stage"
  cp "$out/$game.exe" "$stage/$name.exe"
  if [ -n "$server" ]; then cp "$out/$server.exe" "$stage/$name-Server.exe"; fi
  (cd target/windows-zip && rm -f "../../dist/$name-windows.zip" && zip -qr "../../dist/$name-windows.zip" "$name")
  echo "built dist/$name.exe and dist/$name-windows.zip"
done
