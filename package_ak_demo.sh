#!/bin/sh
# Builds dist/ak-demo-windows.zip. Needs the same tools as package.sh.
set -e
cd "$(dirname "$0")"
# The log of every run says which version it was.
export GAME_VERSION="$(git describe --always --dirty)"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
OUT="$PWD/dist/AK demo"
rm -rf "$OUT"
mkdir -p "$OUT/content"
# The version to hand out takes longer to build and runs quicker. Any processor
# since 2009 can run it.
CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 RUSTFLAGS="-C target-cpu=x86-64-v2" \
	cargo build --release -p server --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/server.exe "$OUT/ship-sim.exe"
cp content/*.txt "$OUT/content/"
./tools/get_audio.sh
"$GODOT" --headless --path client --import >/dev/null 2>&1
"$GODOT" --headless --path client --export-release "AK demo" "$OUT/AK demo.exe"
cp client/street/voices/LICENSE-freedoom.txt "$OUT/"
cp crates/rigid/LICENSES-libraries.txt "$OUT/"
cp client/street/LICENSES-sound.txt "$OUT/"
cd dist
python3 -c "import shutil; shutil.make_archive('ak-demo-windows', 'zip', '.', 'AK demo')"
