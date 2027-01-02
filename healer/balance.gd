extends SceneTree
## Finds how hard a fight may hit before an automatic healer with a plan loses half of its tries.
## 1.0 is Normal. godot --headless --path healer -s res://balance.gd -- disc druid
## "new" measures the healer who only reacts. A number such as 1.1 tries that STRENGTH instead.
## Without more words it is the Bell Keeper; "fight2.1" is the second fight of the second dungeon.

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")
const TRIES := 12
const Loot := preload("res://loot.gd")
var kit := {}
## "one" and "all" keep only damage to the tank or to everyone, to see what a class is made for.
var probe := ""
## "weak" and "strong" try it with the worst and the best teammates a run can have.
var team := 0


func _init() -> void:
	var words := OS.get_cmdline_user_args()
	var style := "new" if "new" in words else "good"
	var fights := []
	for w in words:
		if w.begins_with("fight"):
			fights.append([int(w[5]) - 1, int(w[7]) - 1])
	team = -Sim.SPREAD if "weak" in words else Sim.SPREAD if "strong" in words else 0
	for w in ["one", "all"]:
		if w in words:
			probe = w
			fights = [[2, 1] if w == "one" else [1, 2]]
	if fights.is_empty():
		fights = [[0, 2]]
	for id in words:
		if not Sim.HEALERS.has(id):
			continue
		# "relic" wears the relic of the class, or name one: phoenix.
		kit = {}
		for r in Loot.RELICS:
			if r in words or "relic" in words and Loot.RELICS[r].who == id:
				kit = {relic = r}
		# "set" wears all three pieces of the class, "pair" two of them.
		if "set" in words or "pair" in words:
			var n := 3 if "set" in words else 2
			kit = {pieces = n, heal = n * Loot.Sets.EACH}
		for x in Loot.FX:
			if x in words:
				kit = {fx = [x]}
		var strength: float = Sim.HEALERS[id].STRENGTH
		for w in words:
			if w.is_valid_float():
				strength = w.to_float()
		var line := "%-12s %s strength %.2f%s breaks at" % [id, style, strength, " with %d set pieces" % kit.pieces if kit.has("pieces") else ""]
		for f in fights:
			var low := 0.5
			var high := 1.9
			if probe:
				high = 6.0
			for i in 7 if probe else 5:
				var middle := (low + high) / 2
				if _wins(id, style, middle, strength, f) * 2 >= TRIES:
					low = middle
				else:
					high = middle
			line += " %d.%d=%.2f" % [f[0] + 1, f[1] + 1, (low + high) / 2]
		print(line)
	quit()


func _wins(id: String, style: String, level: float, strength: float, f: Array) -> int:
	var won := 0
	for i in TRIES:
		var s := Sim.new(i + 1, "Normal", id, f[0], kit)
		s.level = level
		s.strength = strength
		s.pull = f[1]
		s._prepare()
		if team:
			s.hire(i + 1, team)
		if probe:
			for e in s.foes:
				e.info = e.info.duplicate()
				e.info.erase("helpers_at")
				e.hit = e.hit if probe == "one" else 0.0
				e.moves = e.moves.filter(func(m): return m.kind == ("tank" if probe == "one" else "all"))
		s.start()
		var bot := Bot.new()
		bot.style = style
		while s.phase == "fight" and s.fight_time < 400:
			bot.play(s, 1.0 / 30)
			s.step(1.0 / 30)
			s.events.clear()
		won += int(s.phase == "won")
		# No need to play on when the answer is known.
		if won * 2 >= TRIES or (i + 1 - won) * 2 > TRIES:
			break
	return won
