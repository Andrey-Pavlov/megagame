extends SceneTree
## How a class plays, second by second, when a healer with a plan plays it on Normal:
## how often a key is pressed, how much of the time nothing can be pressed, and which spells are never used.
## godot --headless --path healer -s res://playcheck.gd -- disc alchemist
## A number such as 1.25 makes the fights harder. "no:hymn" forbids a spell, to see what it is worth.

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")
const ROUNDS := 4
const FIGHTS := [[0, 2], [1, 0], [1, 2], [2, 1], [2, 2], [3, 0]]


func _init() -> void:
	var level := 1.0
	var no := ""
	for w in OS.get_cmdline_user_args():
		if w.is_valid_float():
			level = w.to_float()
		if w.begins_with("no:"):
			no = w.substr(3)
	for id in OS.get_cmdline_user_args():
		if not Sim.HEALERS.has(id):
			continue
		var time := 0.0
		var busy := 0.0
		var mana := 0.0
		var won := 0
		var used := {}
		var by := {}
		var over := 0.0
		var healing := 0.0
		for f in FIGHTS:
			for i in ROUNDS:
				var s := Sim.new(i + 1, "Normal", id, f[0], {})
				s.pull = f[1]
				s.level = level
				s._prepare()
				if no:
					s.cds[no] = 9999.0
					s.charges[no] = 0
				s.start()
				var bot := Bot.new()
				while s.phase == "fight" and s.fight_time < 400:
					bot.play(s, 1.0 / 30)
					s.step(1.0 / 30)
					busy += 1.0 / 30 if s.gcd > 0 or s.casting else 0.0
					for e in s.events:
						if e.t == "spell":
							used[e.id] = used.get(e.id, 0) + 1
					s.events.clear()
				time += s.fight_time
				mana += s.mana / 1000.0
				won += int(s.phase == "won")
				over += s.stats.over
				healing += s.stats.healing
				for k in s.stats.by:
					by[k] = by.get(k, 0.0) + s.stats.by[k]
		var presses := 0
		for k in used:
			presses += used[k]
		print("%-12s won %d/%d, %d presses a minute, busy %d%%, overheal %d%%, mana left %d%%" % [id + (" without " + no if no else ""), won, FIGHTS.size() * ROUNDS, presses * 60 / time, busy / time * 100, over / (over + healing) * 100, mana / FIGHTS.size() / ROUNDS * 100])
		print("   a minute: ", ", ".join(Sim.HEALERS[id].SPELLS.map(func(x): return "%s %.1f" % [x.name, used.get(x.id, 0) * 60 / time])))
		print("   healing: ", ", ".join(by.keys().map(func(k): return "%s %d%%" % [k, by[k] / healing * 100])))
	quit()
