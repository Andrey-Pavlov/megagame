extends "res://healer.gd"
## The Preservation Evoker: breath that grows while you hold it, and echoes that repeat heals.

const NAME := "Preservation Evoker"
const ABOUT := "Put Echoes on friends, and your next heal reaches them too. Hold your breath longer for a bigger heal."
const ECHO := 0.7
const TIPS := [
	["1.  Echo (4) on a friend or two. Your next Living Flame (2) or Reversion (1) on someone else also heals them.", "2.  Dream Breath (3): press once to breathe in, press again to let go. Three stages, the longer the stronger.", "Living Flame (2) hurts an enemy when you don't point at a friend."],
	["New: Naturalize (Q) removes the purple effect.", "New: Time Dilation (R) halves damage on the tank. Use it when a Smash is coming."],
	["New: Emerald Blossom (5) opens after 2 s and heals everyone. Plant it while Toll is coming.", "New: Rewind (F) undoes half of all damage of the last 5 s. Use it right after Toll."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Time Dilation (R) halves it.",
	all = "Watch the list on the right. Plant Emerald Blossom (5) just before it, then Dream Breath (3).",
	last = "It gets worse every ring. Save Rewind (F) and Dream Breath (3) for the last 30%.",
	bolt = "An Echo (4) on friends who are often hit makes your heals reach them too.",
	other = "Keep Reversion (1) on the tank, and use Living Flame (2) in an emergency.",
}
const WHY := {
	reversion = "Reversion on %s: heals over time",
	flame = "Living Flame on %s: everyone with an Echo is healed along",
	breath = "Dream Breath: hold it, and press again in the third stage",
	echo = "Echo on %s: your next heal on someone else reaches them too",
	blossom = "Emerald Blossom: opens after 2 s, for everyone",
	natural = "Naturalize %s: removes the purple effect",
	dilation = "Time Dilation on %s: a heavy hit is coming",
	rewind = "Rewind: undoes half of the damage everyone just took",
}
const SPELLS := [
	{id = "reversion", name = "Reversion", key = KEY_1, on = "friend", cast = 0.0, mana = 18, cd = 0.0,
		text = "Heals 360 over 12 s. Instant."},
	{id = "flame", name = "Living Flame", key = KEY_2, on = "both", cast = 1.3, mana = 23, cd = 0.0,
		text = "Heals 320 when you point at a friend, otherwise 130 damage."},
	{id = "breath", name = "Dream Breath", key = KEY_3, on = "self", cast = 2.4, mana = 28, cd = 14.0, hold = true,
		text = "Press once to breathe in, again to let go. Heals the whole party for 90, 180 or 310, depending on the stage."},
	{id = "echo", name = "Echo", key = KEY_4, on = "friend", cast = 0.0, mana = 10, cd = 0.0,
		text = "Your next Living Flame or Reversion on someone else also works here, at 70%."},
	{id = "blossom", name = "Emerald Blossom", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 28, cd = 11.0,
		text = "A flower that opens after 2 s and heals the whole party for 230."},
	{id = "natural", name = "Naturalize", key = KEY_Q, since = 1, on = "friend", cast = 0.0, mana = 12, cd = 7.0, cleans = true,
		text = "Removes a magic effect, shown in purple on the party frame."},
	{id = "dilation", name = "Time Dilation", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true,
		text = "The friend takes half damage for 8 s. Save it for a heavy hit."},
	{id = "rewind", name = "Rewind", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 20, cd = 70.0,
		text = "Gives everyone back 60% of the damage they took in the last 5 s."},
]


static func start(sim) -> void:
	sim.own = {echo = [], stage = 1, flowers = []}


static func blocked(sim, id: String, u) -> String:
	return "Already has an Echo" if id == "echo" and u in sim.own.echo else ""


static func tick(sim, dt: float) -> void:
	for i in range(sim.own.flowers.size() - 1, -1, -1):
		sim.own.flowers[i] -= dt
		if sim.own.flowers[i] <= 0:
			sim.own.flowers.remove_at(i)
			sim.heal_all(230.0, "Emerald Blossom")
			sim.events.append({t = "spell", id = "blossom", unit = sim.me})


static func effect(sim, id: String, u) -> void:
	match id:
		"reversion":
			sim.hot(u, id, "Reversion", 12.0, 30.0)
			for p in _echoes(sim, u):
				sim.hot(p, id, "Reversion", 12.0, 30.0 * ECHO)
		"flame":
			if u.friend:
				sim.heal(u, 320.0, "Living Flame")
				for p in _echoes(sim, u):
					sim.heal(p, 320.0 * ECHO, "Echo")
			else:
				sim.my_damage(u, 130.0)
		"breath":
			sim.heal_all([90.0, 180.0, 310.0][sim.own.stage - 1], "Dream Breath")
		"echo":
			sim.own.echo.append(u)
		"blossom":
			sim.own.flowers.append(2.0)
		"natural":
			sim.clean(u)
		"dilation":
			u.guard = 8.0
		"rewind":
			for p in sim.party:
				sim.heal(p, sim.recent(p, 5.0) * 0.6, "Rewind")


static func _echoes(sim, u) -> Array:
	var list: Array = sim.own.echo.filter(func(p): return p != u and p.alive)
	sim.own.echo = sim.own.echo.filter(func(p): return p == u)
	for p in list:
		sim.events.append({t = "jump", from = u, unit = p, id = "echo"})
	return list


static func marks(sim, u) -> Array:
	return [{id = "echo", part = 1.0}] if u in sim.own.echo else []


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "dilation")
	var lost := 0.0
	for p in sim.party:
		lost += sim.recent(p, 5.0) / p.max_hp if p.alive else 0.0
	if lost > (1.3 if good else 2.0) and bot.hurt(sim, 0.65) >= 3 and bot.ok(sim, "rewind", sim.me):
		bot.do(sim, "rewind")
	elif (good and bot.coming(sim)[1] < 1.8 or bot.hurt(sim, 0.75) >= 3) and bot.ok(sim, "blossom", sim.me):
		bot.do(sim, "blossom")
	elif health < 0.4 and bot.still(sim):
		bot.do(sim, "flame", low)
	elif bot.hurt(sim, 0.8 if good else 0.65) >= 3 and bot.still(sim) and bot.ok(sim, "breath", sim.me):
		bot.do(sim, "breath")
	elif tank.alive and not tank.hots.has("reversion") and tank.hp < tank.max_hp * 0.95:
		bot.do(sim, "reversion", tank)
	elif good and bot.hurt(sim, 0.8) >= 2 and sim.own.echo.size() < 2:
		for p in sim.party:
			if p.alive and p != low and p.hp < p.max_hp * 0.8 and p not in sim.own.echo:
				bot.do(sim, "echo", p)
				return
	elif health < (0.75 if good else 0.6) and bot.still(sim):
		bot.do(sim, "flame", low)
	elif health < 0.88 and not low.hots.has("reversion"):
		bot.do(sim, "reversion", low)
	elif bot.still(sim) and sim.mana > 600:
		bot.do(sim, "flame")
