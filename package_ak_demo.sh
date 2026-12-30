#!/bin/sh
# Builds dist/ak-demo-windows.zip. Needs the same tools as package.sh.
set -e
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
OUT="$PWD/dist/AK demo"
rm -rf "$OUT"
mkdir -p "$OUT/content"
cargo build --release -p server --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/server.exe "$OUT/ship-sim.exe"
cp content/*.txt "$OUT/content/"
"$GODOT" --headless --path client --export-release "AK demo" "$OUT/AK demo.exe"
cd dist
python3 -c "import shutil; shutil.make_archive('ak-demo-windows', 'zip', '.', 'AK demo')"
