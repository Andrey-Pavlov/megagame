extends SceneTree
## How far an automatic healer comes in The Wager: how many of 12 tries win each round.
## godot --headless --path healer -s res://wager.gd -- disc 1      (class, and the step on the ladder)

const Sim := preload("res://sim.gd")
const Bot := preload("res://bot.gd")
const Loot := preload("res://loot.gd")


func _init() -> void:
	var words := OS.get_cmdline_user_args()
	var rung := int(words[1])
	# The gear that fits this step: three rare items.
	var loot := Loot.new()
	for s in Loot.SLOTS:
		if rung:
			loot.worn[s] = {slot = s, level = rung, rarity = 1, fx = "", name = ""}
	var won := [0, 0, 0, 0, 0]
	for n in 12:
		var s := Sim.new(n + 1, Loot.rung_name(rung), words[0], 4, loot.kit(words[0]))
		s.draw(n + 1)
		s.hire(n + 1)
		var bot := Bot.new()
		while true:
			s.start()
			while s.phase == "fight" and s.fight_time < 400:
				bot.play(s, 1.0 / 30)
				s.step(1.0 / 30)
				s.events.clear()
			if s.phase != "won":
				break
			won[s.pull] += 1
			if s.finished():
				break
			s.go_on()
	print("%-12s %-8s rounds won %s, pot %s" % [words[0], Loot.rung_name(rung), won, range(1, 6).map(func(i): return Loot.pot(rung, i).seals)])
	quit()
