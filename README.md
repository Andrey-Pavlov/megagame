# Ship crew game

- `docs/` design, technical plan and roadmap
- `content/` materials, ammo and weapons as text files
- `crates/mechanics` reusable parts, listed in `MECHANICS.md`
- `crates/sim` the simulation, `crates/server` its invisible program, `crates/range` the text window version
- `crates/crash` the car crash scene
- `protocol/messages.txt` every message between simulation and screen
- `client/` the Godot 4.7 project

Text window: `cargo run --release --bin range six`, or `range 50 0.2` for one shot (gel cm, wobble degrees).
Car crash in a text window: `cargo run --release --bin crash`, or `crash 130 90 0 0` (km/h, skid degrees, spin, 1 = house slows the car). Speed test: `crash speed`.
Crash in Godot without the menu: add `-- --crash`. Recording: `--step --view=House --pace=4 --walls`. Self-test: `--selftest --step`.
Tests: `cargo test --release`. Speed test: `cargo run --release --bin range speed`.
Godot: run `./dev.sh`, then open `client/`. Windows zip: `./package.sh`.
