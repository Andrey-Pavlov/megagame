#!/bin/sh
# Automatic healers of every class play every fight on every level, three at a time.
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
# For another dungeon: DUNGEON=dungeon2 ./tune.sh
# Or name what to play: ./tune.sh Normal quick druid
if [ $# -gt 0 ]; then
	exec "$GODOT" --headless --path . -s res://tune.gd -- "$@"
fi
for class in disc holy druid paladin shaman monk evoker hourkeeper bloodbinder bard threadweaver alchemist shepherd tarot tinker; do
	for level in Relaxed Normal Brutal; do
		echo "$level quick $DUNGEON $class"
	done
done | xargs -P 4 -L 1 "$GODOT" --headless --path . -s res://tune.gd -- 2>&1 | grep '|'
