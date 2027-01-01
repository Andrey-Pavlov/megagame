#!/bin/sh
# Builds dist/healer-windows.zip. Needs Godot 4.7.2 with export templates.
set -e
cd "$(dirname "$0")/.."
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
mkdir -p dist/Healer
"$GODOT" --headless --path healer --export-release Windows "$PWD/dist/Healer/Healer.exe"
cd dist
python3 -c "import shutil; shutil.make_archive('healer-windows', 'zip', '.', 'Healer')"
