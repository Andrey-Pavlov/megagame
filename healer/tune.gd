extends SceneTree
## Lets automatic healers play every fight many times:
## godot --headless --path healer -s res://tune.gd -- Normal

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")


func _init() -> void:
	var rounds := 30
	var dungeon := 0
	# "quick" plays less, and only with healers who use all spells.
	var levels := OS.get_cmdline_user_args()
	var quick := levels.has("quick")
	if quick:
		levels.remove_at(levels.find("quick"))
		rounds = 10
	# The second or third dungeon: dungeon2, dungeon3
	for w in levels.duplicate():
		if w.begins_with("dungeon"):
			dungeon = w.trim_prefix("dungeon").to_int() - 1
			levels.remove_at(levels.find(w))
	# A level and a healer class, for example: Normal druid
	var level := levels[0] if levels.size() > 0 else "Normal"
	for id in levels.slice(1) if levels.size() > 1 else PackedStringArray(Sim.HEALERS.keys()):
		for style in ["new", "good"] if quick else ["none", "flash", "new", "good"]:
			var line := "%-8s %-12s %-6s" % [level, id, style]
			for pull in 3:
				var won := 0
				var time := 0.0
				var mana := 0.0
				var dead := 0
				var killers := {}
				for i in rounds:
					var s := Sim.new(i + 1, level, id, dungeon)
					s.pull = pull
					s._prepare()
					s.start()
					var bot := Bot.new()
					bot.style = style
					while s.phase == "fight" and s.fight_time < 600:
						bot.play(s, 1.0 / 30)
						s.step(1.0 / 30)
						s.events.clear()
					won += int(s.phase == "won")
					time += s.fight_time / rounds
					mana += s.mana / rounds
					dead += s.stats.deaths
					for d in s.deaths:
						killers[d.from] = killers.get(d.from, 0) + 1
				line += " | %3d%% %3ds mana %4d dead %.1f" % [won * 100 / rounds, time, mana, float(dead) / rounds]
				if pull == 2 and style in ["new", "good"]:
					line += " " + str(killers)
			print(line)
	quit()
