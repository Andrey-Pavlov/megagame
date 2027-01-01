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


func _init() -> void:
	var words := OS.get_cmdline_user_args()
	var style := "new" if "new" in words else "good"
	var fights := []
	for w in words:
		if w.begins_with("fight"):
			fights.append([int(w[5]) - 1, int(w[7]) - 1])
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
		for x in Loot.FX:
			if x in words:
				kit = {fx = [x]}
		var strength: float = Sim.HEALERS[id].STRENGTH
		for w in words:
			if w.is_valid_float():
				strength = w.to_float()
		var line := "%-12s %s strength %.2f breaks at" % [id, style, strength]
		for f in fights:
			var low := 0.5
			var high := 1.9
			for i in 5:
				var middle := (low + high) / 2
				if _wins(id, style, middle, strength, f) * 2 >= TRIES:
					low = middle
				else:
					high = middle
			line += " %.2f" % ((low + high) / 2)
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
