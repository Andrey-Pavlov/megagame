# Ship crew game

- `docs/` design, technical plan and roadmap
- `content/` materials, ammo and weapons as text files
- `crates/mechanics` reusable parts, listed in `MECHANICS.md`
- `crates/sim` the simulation, `crates/server` its invisible program, `crates/range` the text window version
- `protocol/messages.txt` every message between simulation and screen
- `client/` the Godot 4.7 project

Text window: `cargo run --release --bin range six`, or `range 50 0.2` for one shot (gel cm, wobble degrees).
Tests: `cargo test --release`. Speed test: `cargo run --release --bin range speed`.
Godot: run `./dev.sh`, then open `client/`. Windows zip: `./package.sh`.

Street scene with the AK: open `client/street/street.tscn` in Godot and run that scene (after `./dev.sh`).
Its speed test: `cargo run --release --bin street_speed`. Its Windows zip: `./package_ak_demo.sh`.
Check without a player: add `-- --selftest`. Film: `-- --film`. Pictures: `-- --stills` with a folder in STILLS.
