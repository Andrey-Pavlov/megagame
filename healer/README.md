# Healer

Three single-player dungeons where you heal four computer-played friends, in the style of an MMO. You pick targets, you never aim.
It is a Godot project of its own and does not need the Rust simulation. Open this folder in Godot 4.7 and press F5.

| Key | |
|---|---|
| K | Shows all keys, and lets you change them (also to mouse buttons, or with Shift or Ctrl) |
| Mouse over a friend + key | Cast on that friend; without pointing, on the friend you clicked (or F1 to F5) |
| 1 2 3 4 5, Q E R F T | Spells. The same kind is on the same key in every class: 1 and 2 heal, 5 is for the whole party, Q removes magic, E attacks, R protects, F is the big rescue. Alt casts on yourself. Hover over one to read what it does. You start with five and learn the rest in fights 2 and 3; once you finished a dungeon with a class, it has all of them |
| J | Journal: what you know about every fight |
| H | Coach on or off: it shows what to press now, and why |
| Tab, or click an enemy | Change the enemy you attack |
| W A S D | Walk, out of red circles |
| Space | Start a fight, or stop a cast |
| Esc | Pause |

Colours mean one thing everywhere: purple is harmful magic, which every class handles in its own way (`CURE` and `cure()` in the class file; Bard, Threadweaver and Tinker can't remove it at all), red is a heavy hit on one friend, orange hits everyone, green is a wound that swallows healing, brown circles are for walking out of. Each class lists its answers to big hits in `ANSWER`.

- `keys.gd` what every key is for, and the screen to change them; `icons.gd` draws the spells: green heals, blue protects, red attacks, purple removes magic, gold makes you stronger, three heads mean the whole party. New spells go in `KIND` and `PARTY` there
- `dungeons.gd` every dungeon, fight and enemy spell; a new boss is mostly a new entry there
- `matches.gd` which fights suit which class, measured. Classes differ on purpose: some are made for damage to one friend, others for damage to everyone. `GOOD` and `BAD` in the class file say so. No fight is locked: on Normal, without gear and with the weakest teammates, every class must reach about 1.0 in every fight. `./balance.sh weak fight1.2 fight1.3` measures that, `./balance.sh one` and `./balance.sh all` measure a class with damage to only the tank or only everyone at once
- `hire()` in `sim.gd` picks the teammates of a run: name, skill (how fast they react and attack) and gear (health and damage). A weaker group gives more dust and experience
- `journal.gd` what the player knows. A danger is explained only after the fight in which it happened, won or lost; before that the screen shows ??? and gives no advice, and the coach stays silent about it. A new enemy spell needs a text in `LESSONS` and its name in `learn` of the fight, both in `dungeons.gd`; `check.gd` finds missing ones
- Every fight pays seals (`earns()` in `loot.gd`). They open an epic dungeon (`epic` in `dungeons.gd`, paid once, open until beaten), pay a try at The Wager (`wager`: five random bosses, take the pot or risk it after each), or buy a relic. The prices are `OPEN`, `STAKE` and `RELIC`, the pot is `POT`. `godot --headless --path healer -s res://wager.gd -- disc 1` shows how many rounds an automatic healer wins on a step of the ladder: on Normal about half of the tries should reach round 4
- `sets.gd` a set of three pieces for every class: where the last boss carries each piece, and what two and three pieces change. The class file asks `sim.wears(2)`. `./balance.sh set fight2.2` measures every class with its whole set, `pair` with two pieces
- `loot.gd` gear, relics, gear score, the ladder of difficulties, bounties and the save file; `treasure.gd` draws the reveal and the gear screen
- `sim.gd` the fight and its numbers, without graphics
- `healer.gd` what a healer class can do, and one file per class: seven known from WoW and eight of our own
- `main.gd`, `icons.gd`, `sounds.gd` screen, pictures and sound, all made in code
- `bot.gd` automatic healers, also used by the coach; `./tune.sh`, or `./tune.sh Normal quick druid` for one class, lets them play every fight on every level to check the difficulty
- `godot --headless --path healer -s res://playcheck.gd -- alchemist` shows how a class plays: presses a minute, how much of the time no key works, spells nobody uses. `-- --shots=DIR --play` takes pictures of the classes that work in their own way, `--lessons` of the short pauses that teach a class
- `godot --headless --path healer -s res://career.gd -- disc 12` lets a healer play 12 dungeon runs with loot and shows how fast it climbs; most fights should be won, and a run should open about one step. `./balance.sh relic` measures every class with its relic
- `./balance.sh` finds for every class how hard the boss may hit before a healer with a plan loses half of the tries. Change `STRENGTH` in the class file to move it; aim for 1.1 or more in every fight and about 1.25 to 1.45 on average. `./balance.sh fight2.3 fight3.3` measures the third fight of dungeons 2 and 3; `DUNGEON=dungeon2 ./tune.sh` plays a whole dungeon
- `check.gd` plays with real keys and clicks: `godot --headless --path healer -s res://check.gd`. `test.gd` checks the rules of every class and spell in about 10 s, without a window; `./test.sh` runs both, `./test.sh quick` only the fast one
- `./package.sh` builds the Windows zip

Aim for the boss: on Normal a healer with a plan nearly always wins and one who only reacts mostly loses; on Relaxed both win; on Brutal even the one with a plan loses now and then.
