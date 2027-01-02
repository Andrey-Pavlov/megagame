#!/bin/sh
# Downloads the sound library that lets walls muffle and rooms echo: Steam Audio (Valve, Apache 2.0)
# in the Godot addon Nexus Resonance (MIT). Always the same version, checked by its fingerprint.
# It is not kept in Git because it is large. Without it the game works and sounds as before.
set -e
cd "$(dirname "$0")/.."
WANTED=5769023aad0136a9731c1255c90533bfe48c429962adf4586f433b39e69ed652
TO=client/addons/nexus_resonance
[ "$(cat $TO/.sum 2>/dev/null)" = "$WANTED" ] && exit 0
ZIP="$(mktemp)"
trap 'rm -rf "$ZIP" "$ZIP.d"' EXIT
curl -sSfL -o "$ZIP" https://github.com/undomick/godot-nexus-resonance/releases/download/v1.2.0/nexus_resonance-v1.2.0.zip
echo "$WANTED  $ZIP" | sha256sum -c - >/dev/null
mkdir "$ZIP.d"
unzip -q "$ZIP" 'addons/nexus_resonance/*' -d "$ZIP.d"
rm -rf "$TO"
mkdir -p client/addons
mv "$ZIP.d/addons/nexus_resonance" client/addons/
# Only what a PC needs.
rm -rf $TO/bin/ios $TO/bin/android $TO/bin/macos
echo "$WANTED" > $TO/.sum
