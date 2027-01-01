#!/bin/sh
# Automatic healers of every class play every fight on every level, three at a time.
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
for class in ${1:-disc druid paladin}; do
	for level in Relaxed Normal Brutal; do
		"$GODOT" --headless --path . -s res://tune.gd -- $level $class | grep '|' &
	done
	wait
done
