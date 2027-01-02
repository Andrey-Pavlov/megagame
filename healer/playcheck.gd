extends SceneTree
## How a class plays, second by second, when a healer with a plan plays it on Normal:
## how often a key is pressed, how much of the time nothing can be pressed, and which spells are never used.
## godot --headless --path healer -s res://playcheck.gd -- disc alchemist

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")
const FIGHTS := [[0, 2], [1, 0], [1, 2], [2, 1], [2, 2], [3, 0]]


func _init() -> void:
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
			for i in 2:
				var s := Sim.new(i + 1, "Normal", id, f[0], {})
				s.pull = f[1]
				s._prepare()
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
		print("%-12s won %d/12, %d presses a minute, busy %d%%, overheal %d%%, mana left %d%%" % [id, won, presses * 60 / time, busy / time * 100, over / (over + healing) * 100, mana / 12 * 100])
		print("   a minute: ", ", ".join(Sim.HEALERS[id].SPELLS.map(func(x): return "%s %.1f" % [x.name, used.get(x.id, 0) * 60 / time])))
		print("   healing: ", ", ".join(by.keys().map(func(k): return "%s %d%%" % [k, by[k] / healing * 100])))
	quit()
