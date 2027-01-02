# Ship crew game

- `docs/` design, technical plan and roadmap
- `content/` materials, ammo and weapons as text files
- `crates/mechanics` reusable parts, listed in `MECHANICS.md`
- What a player can do is listed in `GAMEPLAY.md`
- `crates/sim` the simulation, `crates/server` its invisible program, `crates/range` the text window version
- `crates/crash` the car crash scene, `crates/ships` the space ships
- `protocol/messages.txt` every message between simulation and screen
- `client/` the Godot 4.7 project
- `crates/sketch` a second, plain screen without Godot. `./dev.sh`, then `cargo run --release -p sketch street picture.png` draws one picture
- `docs/new-renderer.md` how to replace Godot by another renderer

Text window: `cargo run --release --bin range six`, or `range 50 0.2` for one shot (gel cm, wobble degrees).
Car crash in a text window: `cargo run --release --bin crash`, or `crash 130 90 0 0` (km/h, skid degrees, spin, 1 = house slows the car). Speed test: `crash speed`.
Crash in Godot without the menu: add `-- --crash`. Recording: `--step --view=House --pace=4 --walls`. Self-test: `--selftest --step`.
Tests: `cargo test --release`. Speed test: `cargo run --release --bin range speed`.
Logs of every run: see `client/journal.gd`. Their check: `godot --headless --path client -s ../tools/check_logs.gd`.
Godot: run `./dev.sh`, then open `client/`. Windows zip: `./package.sh`.

Street scene with the AK: open `client/street/street.tscn` in Godot and run that scene (after `./dev.sh`).
Its speed test: `cargo run --release --bin street_speed`. Its Windows zip: `./package_ak_demo.sh`.
Check without a player: add `-- --selftest`. Film: `-- --film`. Pictures: `-- --stills` with a folder in STILLS.

Space ships: open `client/ships/ships.tscn` in Godot, or add `-- --ships`. Text window: `cargo run --release --bin ships`, or `ships 80 90 6` (m/s, degrees, seconds), `ships can 0.14` (grams).
Other attacks: `--hit=1` meteor, `2` shells, `3` rail shots, `4` explosive shells, `5` cannon shells, with `--level=0` to `2`; `--abandon` sounds the alarm. In a text window: `ships rescue 0 0.1 which level`, and the examples `attack`, `evacuate`, `armour` (with and without armour) and `review` (radio calls and the report) in `crates/ships`.
Speed test: `ships speed`. Windows zip: `./package_ships.sh`. Recording: `--ships --step --aim=Fuel --view=Both --cut=top`. Self-test: `--ships --selftest`. The game "Save the ship": add `--game`, and `--adviser` to let the computer play; `ships rescue 45 0.1` compares help with no help in a text window.

Sword that slices a car, in a text window: `cargo run --release --bin slice`, or `slice 100 90 0.3 0 0 85` (km/h, car angle, car position, blade tilt, blade height with 0 = upright, sharpness 0 to 100). It ends with the speed test.
In Godot without the menu: `-- --slice`. Recording: `--step --view=Blade --pace=10 --speed=100 --angle=90 --sharp=85 --lying`, and `--strokes` for blade mode. Self-test: `--selftest --step`.

## Voices

`client/street/voices` holds screams and shouts for the battle. `python3 tools/voices.py <folder with Freedoom sounds>` makes them again. They are partly made from recordings of the Freedoom project; its licence is next to them and goes into the zip.

Sound past real walls needs a library: `./tools/get_audio.sh` downloads it into `client/addons`. Without it the game sounds simpler, but works. `tools/television.py` makes what the television in the house plays.
