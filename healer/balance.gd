extends SceneTree
## Finds how hard the boss may hit before an automatic healer with a plan loses half of its tries.
## 1.0 is Normal. godot --headless --path healer -s res://balance.gd -- disc druid
## "new" measures the healer who only reacts. A number such as 1.1 tries that STRENGTH instead.

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")
const TRIES := 12


func _init() -> void:
	var words := OS.get_cmdline_user_args()
	var style := "new" if "new" in words else "good"
	for id in words:
		if not Sim.HEALERS.has(id):
			continue
		var strength: float = Sim.HEALERS[id].STRENGTH
		for w in words:
			if w.is_valid_float():
				strength = w.to_float()
		var low := 0.6
		var high := 1.7
		for i in 5:
			var middle := (low + high) / 2
			if _wins(id, style, middle, strength) * 2 >= TRIES:
				low = middle
			else:
				high = middle
		print("%-12s %s strength %.2f breaks at %.2f" % [id, style, strength, (low + high) / 2])
	quit()


func _wins(id: String, style: String, level: float, strength: float) -> int:
	var won := 0
	for i in TRIES:
		var s := Sim.new(i + 1, "Normal", id)
		s.level = level
		s.strength = strength
		s.pull = 2
		s._prepare()
		s.start()
		var bot := Bot.new()
		bot.style = style
		while s.phase == "fight" and s.fight_time < 400:
			bot.play(s, 1.0 / 30)
			s.step(1.0 / 30)
			s.events.clear()
		won += int(s.phase == "won")
	return won
