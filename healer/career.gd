extends SceneTree
## An automatic healer plays dungeon after dungeon, wears what it finds and goes up the ladder:
## godot --headless --path healer -s res://career.gd -- disc 25   (class, dungeon runs, and "other" for another seed)

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")
const Loot := preload("res://loot.gd")


func _init() -> void:
	var words := OS.get_cmdline_user_args()
	var who := words[0] if words else "disc"
	var runs := words[1].to_int() if words.size() > 1 else 25
	var loot := Loot.new()
	loot.rng.seed = hash(words)
	var time := 0.0
	var line := who + ": "
	var tries := {}
	var wins := {}
	var deep := 0
	for n in runs:
		# One step above what fits every third time, like a curious player.
		var rung: int = mini(loot.highest(), loot.fitting() + int(n % 3 == 2))
		var d := loot.rng.randi() % 3
		var s := Sim.new(n + 1, Loot.rung_name(rung), who, d, loot.kit(who))
		s.hire(n + 1)
		var bot := Bot.new()
		bot.style = "good"
		var lost := 0
		while true:
			s.equip(loot.kit(who))
			s.start()
			while s.phase == "fight" and s.fight_time < 400:
				bot.play(s, 1.0 / 30)
				s.step(1.0 / 30)
				s.events.clear()
			time += s.fight_time + 20
			tries[rung] = tries.get(rung, 0) + 1
			if s.phase == "won":
				wins[rung] = wins.get(rung, 0) + 1
				loot.reward(who, rung, d, s.foes.any(func(f): return f.boss), s.party.all(func(p): return p.alive), s.finished(), s.extra())
				_dress(loot)
				if s.finished():
					loot.clear_dungeon(d, rung, who)
					break
			else:
				lost += 1
				if lost == 3:
					break
			s.go_on()
		line += "%s%d%s " % ["RNB"[rung] if rung < 3 else "D", maxi(0, rung - 2), "" if lost < 3 else "x"]
	print(line)
	var rates := tries.keys().map(func(r): return "%s %d/%d" % [Loot.rung_name(r), wins.get(r, 0), tries[r]])
	print("   %d min, score %d, level %d, relics %d, set %d of 3, dust %d, seals earned %d | fights won: %s" % [time / 60, loot.score(), loot.level_of(who), loot.relics.size(), loot.found(who).size(), loot.dust, loot.seals, ", ".join(rates)])
	quit()


func _dress(loot: Loot) -> void:
	for i in loot.bag.duplicate():
		if Loot.item_score(i) > (Loot.item_score(loot.worn[i.slot]) if loot.worn.has(i.slot) else 0):
			loot.wear(i)
	for i in loot.bag.duplicate():
		loot.scrap(i)
	var on: Array = loot.worn.values()
	on.sort_custom(func(a, b): return a.level < b.level)
	for i in on:
		while loot.upgrade(i):
			pass
