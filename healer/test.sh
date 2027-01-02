#!/bin/sh
# All tests: the quick ones and the real game with keys and mouse, side by side. ./test.sh quick leaves the slow one out.
cd "$(dirname "$0")"
GODOT="${GODOT:-/opt/godot/Godot_v4.7.2-stable_linux.x86_64}"
out=$(mktemp -d)
HOME="$out" timeout 150 "$GODOT" --headless --path . -s res://test.gd > "$out/test" 2>&1 &
[ "$1" = quick ] || HOME="$out/check" timeout 150 "$GODOT" --headless --path . -s res://check.gd > "$out/check.txt" 2>&1 &
wait
grep -hE "WRONG|^All|wrong$|SCRIPT ERROR|Parse Error" "$out"/test "$out"/check.txt 2>/dev/null
# Each has to say that all is fine.
grep -qE '^All .*fine$' "$out/test" && { [ "$1" = quick ] || grep -qE '^All .*fine$' "$out/check.txt"; }
