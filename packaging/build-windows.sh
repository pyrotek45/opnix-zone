#!/usr/bin/env bash
# Cross-compiles the Windows builds from Linux into dist/:
# OpnixZone.exe with every game in it; IronTown.exe, Slipstone.exe, Nightpatch.exe, Reflex.exe,
# Ledge.exe, Starbreak.exe, Ripcord.exe, Hush.exe, ColdStart.exe, Gapworks.exe, GosEngine.exe and Sluice.exe; and a zip of each, with its dedicated server if it has one.
#   packaging/build-windows.sh            # every game
#   packaging/build-windows.sh slipstone  # just one
# Needs: rustup target add x86_64-pc-windows-gnu, and the MinGW-w64 compilers for C and,
# for the scripts of gos-engine, C++ (apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64). On Windows itself, plain
# `cargo build --release -p iron_town` gives the same exe.
set -euo pipefail
cd "$(dirname "$0")/.."
packaging/latest.sh # stops when a game would be an old one
TARGET=x86_64-pc-windows-gnu
mkdir -p dist target/windows-static
# The C++ of gos-engine's scripts goes into the program: its library is on no Windows, and a program that
# wants it does not even start. In this folder there is only the static kind, and it is looked in first.
STATIC=$PWD/target/windows-static
for lib in libstdc++.a libwinpthread.a; do
  cp "$(x86_64-w64-mingw32-g++ -print-file-name=$lib)" "$STATIC/" 2>/dev/null || true
done
# (It has the name of the compiler: by that rustc knows how to speak to it.)
LINKER=$STATIC/x86_64-w64-mingw32-gcc
printf '#!/bin/sh\nexec "%s" -L"%s" "$@"\n' "$(command -v x86_64-w64-mingw32-gcc)" "$STATIC" > "$LINKER"
chmod +x "$LINKER"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$LINKER
# (Else the C++ compiler is looked for beside that linker.)
export CXX_x86_64_pc_windows_gnu=${CXX_x86_64_pc_windows_gnu:-x86_64-w64-mingw32-g++}
for pair in opnix_zone:OpnixZone: iron_town:IronTown:iron_server slipstone:Slipstone: nightpatch:Nightpatch: reflex:Reflex: ledge:Ledge: starbreak:Starbreak: faultline:Faultline: ripcord:Ripcord: hush:Hush: coldstart:ColdStart: gapworks:Gapworks: gos-engine:GosEngine: sluice:Sluice:; do
  IFS=: read -r game name server <<< "$pair"
  if [ $# -gt 0 ] && [[ " $* " != *" $game "* ]]; then continue; fi
  cargo build --release --target $TARGET -p "$game" --bins
  out="target/$TARGET/release"
  if x86_64-w64-mingw32-objdump -p "$out/$game.exe" | grep -iE "libstdc|libgcc|winpthread"; then
    echo "$game.exe wants a library that Windows does not have" >&2; exit 1
  fi
  x86_64-w64-mingw32-strip "$out/$game.exe" ${server:+"$out/$server.exe"} || true
  cp "$out/$game.exe" "dist/$name.exe"
  stage="target/windows-zip/$name"
  rm -rf "$stage"; mkdir -p "$stage"
  cp "$out/$game.exe" "$stage/$name.exe"
  if [ -n "$server" ]; then cp "$out/$server.exe" "$stage/$name-Server.exe"; fi
  (cd target/windows-zip && rm -f "../../dist/$name-windows.zip" && zip -qr "../../dist/$name-windows.zip" "$name")
  echo "built dist/$name.exe and dist/$name-windows.zip"
done
