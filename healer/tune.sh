#!/bin/sh
# Automatic healers play every fight on every level, at the same time.
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
for level in Relaxed Normal Brutal; do
	"$GODOT" --headless --path . -s res://tune.gd -- $level | grep '|' &
done
wait
