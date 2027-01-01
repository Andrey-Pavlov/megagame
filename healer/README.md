# Healer

A single-player dungeon where you heal four computer-played friends, in the style of an MMO. You pick targets, you never aim.
It is a Godot project of its own and does not need the Rust simulation. Open this folder in Godot 4.7 and press F5.

| Key | |
|---|---|
| Mouse over a friend + key | Cast on that friend; without pointing, on the friend you clicked (or F1 to F5) |
| 1 2 3 4 5, Q R F | Spells. Hover over one to read what it does. You start with four and learn the rest in fights 2 and 3 |
| H | Coach on or off: it shows what to press now, and why |
| Tab, or click an enemy | Change the enemy you attack |
| W A S D | Walk, out of red circles |
| Space | Start a fight, or stop a cast |
| Esc | Pause |

- `sim.gd` the fight and its numbers, without graphics
- `healer.gd` what a healer class can do, and one file per class: seven known from WoW, and the Hourkeeper, the Bloodbinder and the Bard
- `main.gd`, `icons.gd`, `sounds.gd` screen, pictures and sound, all made in code
- `bot.gd` automatic healers, also used by the coach; `./tune.sh`, or `./tune.sh Normal quick druid` for one class, lets them play every fight on every level to check the difficulty
- `check.gd` plays with real keys and clicks: `godot --headless --path healer -s res://check.gd`
- `./package.sh` builds the Windows zip

Aim for the boss: on Normal a healer with a plan wins at least three times out of four and one who only reacts mostly loses (the Bard is easier); on Relaxed the one who only reacts nearly always wins.
