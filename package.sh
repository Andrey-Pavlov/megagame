#!/bin/sh
# Builds dist/gel-test-windows.zip. Needs mingw-w64 and Godot 4.7.2 with export templates.
set -e
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
OUT="$PWD/dist/Gel test"
mkdir -p "$OUT/content"
cargo build --release -p server --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/server.exe "$OUT/ship-sim.exe"
cp content/*.txt "$OUT/content/"
"$GODOT" --headless --path client --export-release Windows "$OUT/Gel test.exe"
cd dist
python3 -c "import shutil; shutil.make_archive('gel-test-windows', 'zip', '.', 'Gel test')"
