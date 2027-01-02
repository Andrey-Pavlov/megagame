#!/bin/sh
# Builds dist/space-ships-windows.zip. Needs the same tools as package.sh.
set -e
cd "$(dirname "$0")"
# The log of every run says which version it was.
export GAME_VERSION="$(git describe --always --dirty)"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
OUT="$PWD/dist/Space ships"
rm -rf "$OUT"
mkdir -p "$OUT/content"
cargo build --release -p server --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/server.exe "$OUT/ship-sim.exe"
cp content/*.txt "$OUT/content/"
"$GODOT" --headless --path client --export-release "Space ships" "$OUT/Space ships.exe"
cp client/street/voices/LICENSE-freedoom.txt crates/rigid/LICENSES-libraries.txt "$OUT/"
cd dist
python3 -c "import shutil; shutil.make_archive('space-ships-windows', 'zip', '.', 'Space ships')"
