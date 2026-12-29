#!/bin/sh
# Prepares target/dev so the Godot client finds the simulation while developing.
set -e
cd "$(dirname "$0")"
cargo build --release -p server
mkdir -p target/dev/content
cp target/release/server target/dev/ship-sim
cp content/*.txt target/dev/content/
