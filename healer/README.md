# Healer

Three single-player dungeons where you heal four computer-played friends, in the style of an MMO. You pick targets, you never aim.
It is a Godot project of its own and does not need the Rust simulation. Open this folder in Godot 4.7 and press F5.

| Key | |
|---|---|
| Mouse over a friend + key | Cast on that friend; without pointing, on the friend you clicked (or F1 to F5) |
| 1 2 3 4 5, Q E R F T | Spells. Hover over one to read what it does. You start with four and learn the rest in fights 2 and 3 |
| H | Coach on or off: it shows what to press now, and why |
| Tab, or click an enemy | Change the enemy you attack |
| W A S D | Walk, out of red circles |
| Space | Start a fight, or stop a cast |
| Esc | Pause |

Colours mean one thing everywhere: purple can be removed (Q), red is a heavy hit on one friend, orange hits everyone, green is a wound that swallows healing, brown circles are for walking out of. Each class lists its answers to big hits in `ANSWER`.

- `dungeons.gd` every dungeon, fight and enemy spell; a new boss is mostly a new entry there
- `loot.gd` gear, relics, gear score, the ladder of difficulties, bounties and the save file; `treasure.gd` draws the reveal and the gear screen
- `sim.gd` the fight and its numbers, without graphics
- `healer.gd` what a healer class can do, and one file per class: seven known from WoW and eight of our own
- `main.gd`, `icons.gd`, `sounds.gd` screen, pictures and sound, all made in code
- `bot.gd` automatic healers, also used by the coach; `./tune.sh`, or `./tune.sh Normal quick druid` for one class, lets them play every fight on every level to check the difficulty
- `godot --headless --path healer -s res://career.gd -- disc 12` lets a healer play 12 dungeon runs with loot and shows how fast it climbs; most fights should be won, and a run should open about one step. `./balance.sh relic` measures every class with its relic
- `./balance.sh` finds for every class how hard the boss may hit before a healer with a plan loses half of the tries. Change `STRENGTH` in the class file to move it; aim for 1.2 to 1.3 on the Bell Keeper. `./balance.sh fight2.3 fight3.3` measures the third fight of dungeons 2 and 3, aim for 1.05 or more; `DUNGEON=dungeon2 ./tune.sh` plays a whole dungeon
- `check.gd` plays with real keys and clicks: `godot --headless --path healer -s res://check.gd`
- `./package.sh` builds the Windows zip

Aim for the boss: on Normal a healer with a plan nearly always wins and one who only reacts mostly loses; on Relaxed both win; on Brutal even the one with a plan loses now and then.
