#!/bin/sh
# How hard a fight every class survives, four at a time. Words are passed on: ./balance.sh new, ./balance.sh 1.1
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
for class in disc holy druid paladin shaman monk evoker hourkeeper bloodbinder bard threadweaver alchemist shepherd tarot tinker; do
	echo $class $*
done | xargs -P 4 -L 1 "$GODOT" --headless --path . -s res://balance.gd -- 2>&1 | grep -E "breaks|ERROR"
