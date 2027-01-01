extends "res://healer.gd"
## The Spirit Shepherd: three animals look after friends. You decide who sits where.

const NAME := "Spirit Shepherd"
const ABOUT := "Three spirit animals help whoever they sit with. Send them to the right friend at the right time."
const STRENGTH := 0.94  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const TIPS := [
	["1.  Hare (1) heals its friend all the time.  Tortoise (2) takes 30% of their damage.", "2.  Owl (3) watches: when its friend drops below half, it saves them with a big heal.", "3.  Send them where they are needed. Stroke (4) heals more for every animal with that friend."],
	["New: Lick Clean (Q) removes the purple effect. The Fox (E) bites the enemy and brings back mana.", "New: Into the Shell (R) halves damage and calls the Tortoise. Use it when a Smash is coming."],
	["New: Herd Call (5): every animal heals the whole party. Use it right after Toll.", "New: The Great Bear (F) heals part of every hit for 10 s. Call it just before Toll."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Into the Shell (R) halves it, and the Tortoise (2) takes more.",
	all = "Watch the list on the right. Herd Call (5) right after it, or the Great Bear (F) just before.",
	last = "It gets worse every ring. Save the Great Bear (F) for the last 30%.",
	bolt = "Send the Hare (1) after them. The Owl (3) saves the one who is weakest.",
	other = "Hare and Tortoise belong with the tank, unless someone else needs them more.",
}
const WHY := {
	hare = "Send the Hare to %s: heals them all the time",
	tortoise = "Send the Tortoise to %s: takes 30% of their damage",
	owl = "Send the Owl to %s: saves them when it gets bad",
	stroke = "Stroke %s: heal now",
	herd = "Herd Call: everyone is hurt",
	lick = "Lick Clean %s: removes the purple effect",
	fox = "Send the Fox: bites the enemy and brings back mana",
	shell = "Into the Shell with %s: a heavy hit is coming",
	bear = "The Great Bear: everyone needs protection",
}
const SPELLS := [
	{id = "hare", name = "Hare", key = KEY_1, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "Heals {80} on arrival, then {42} every second for as long as it stays."},
	{id = "tortoise", name = "Tortoise", key = KEY_2, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "Absorbs {90} on arrival, and takes 30% of the friend's damage for as long as it stays."},
	{id = "owl", name = "Owl", key = KEY_3, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "When its friend drops below half health, it heals them for {380}. Then it rests for 12 s."},
	{id = "stroke", name = "Stroke", key = KEY_4, on = "friend", cast = 1.3, mana = 30, cd = 0.0,
		text = "Heals {290}, and 20% more for every animal with that friend."},
	{id = "herd", name = "Herd Call", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 45, cd = 14.0,
		text = "All three animals call: heals the whole party for {210}."},
	{id = "lick", name = "Lick Clean", key = KEY_Q, since = 1, on = "friend", cast = 0.0, mana = 12, cd = 7.0, cleans = true,
		text = "Removes a magic effect, shown in purple on the party frame."},
	{id = "fox", name = "Fox", key = KEY_E, since = 1, on = "foe", cast = 0.0, mana = 0, cd = 16.0,
		text = "The Fox bites the enemy for 12 s, 45 damage a second. Every bite brings back 4 mana."},
	{id = "shell", name = "Into the Shell", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true, guards = true,
		text = "The Tortoise runs to the friend, and they take half damage for 8 s."},
	{id = "bear", name = "The Great Bear", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 20, cd = 70.0,
		text = "For 10 s the Bear licks every wound: whoever is hit is healed for 45% of it at once."},
]


static func pause() -> float:
	return 0.9


static func start(sim) -> void:
	sim.own = {hare = sim.party[0], tortoise = sim.party[0], owl = sim.party[3], tired = 0.0, tick = 1.0, fox = 0.0, bear = 0.0}


static func blocked(sim, id: String, u) -> String:
	return "Already there" if id in ["hare", "tortoise", "owl"] and sim.own[id] == u else ""


static func with(sim, u) -> Array:
	return ["hare", "tortoise", "owl"].filter(func(a): return sim.own[a] == u)


static func power(sim, u, from: String) -> float:
	return 1.0 + 0.2 * with(sim, u).size() if from == "Stroke" else 1.0


static func tick(sim, dt: float) -> void:
	sim.own.tired -= dt
	sim.own.tick -= dt
	sim.own.bear -= dt
	if sim.own.owl.alive and sim.own.tired <= 0 and sim.own.owl.hp < sim.own.owl.max_hp * 0.5:
		sim.own.tired = 12.0
		sim.events.append({t = "spell", id = "owl", unit = sim.own.owl})
		sim.heal(sim.own.owl, 380.0, "Owl")
	if sim.own.tick > 0:
		return
	sim.own.tick += 1.0
	sim.heal(sim.own.hare, 42.0, "Hare")
	if sim.own.fox > 0:
		sim.own.fox -= 1.0
		if sim.foe and sim.foe.alive:
			sim.my_damage(sim.foe, 45.0)
			sim.mana = minf(sim.MANA, sim.mana + 4)


static func was_hurt(sim, u) -> void:
	if sim.own.bear > 0 and u.alive and u.took:
		sim.heal(u, u.took[-1][1] * 0.45, "Great Bear")


static func incoming(sim, u, amount: float) -> float:
	return amount * 0.7 if sim.own.tortoise == u else amount


static func effect(sim, id: String, u) -> void:
	if id in ["hare", "tortoise", "owl", "shell"]:
		var who := "tortoise" if id == "shell" else id
		if sim.own[who] != u:
			sim.events.append({t = "jump", from = sim.own[who], unit = u, id = who})
		sim.own[who] = u
	match id:
		"hare":
			sim.heal(u, 80.0, "Hare")
		"tortoise":
			sim.absorb(u, 90.0, 10.0)
		"stroke":
			sim.heal(u, 290.0, "Stroke")
		"herd":
			sim.heal_all(210.0, "Herd Call")
		"lick":
			sim.clean(u)
		"fox":
			sim.own.fox = 12.0
		"shell":
			sim.guard(u, 8.0, 0.5)
		"bear":
			sim.own.bear = 10.0


static func marks(sim, u) -> Array:
	return with(sim, u).map(func(a): return {id = a, part = 1.0 if a != "owl" else 1.0 - maxf(0, sim.own.tired) / 12.0})


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "shell")
	if (bot.hurt(sim, 0.55 if good else 0.45) >= 3 or good and bot.coming(sim)[1] < 1.0 and bot.hurt(sim, 0.8) >= 2) and bot.ok(sim, "bear", sim.me):
		bot.do(sim, "bear")
	elif bot.hurt(sim, 0.8 if good else 0.65) >= 3 and bot.ok(sim, "herd", sim.me):
		bot.do(sim, "herd")
	elif good and bot.coming(sim)[0] and tank.alive and sim.own.tortoise != tank:
		bot.do(sim, "tortoise", tank)
	elif health < 0.62 and sim.own.tired <= 0 and sim.own.owl != low:
		bot.do(sim, "owl", low)
	elif health < 0.55 and bot.still(sim):
		bot.do(sim, "stroke", low)
	elif health < 0.8 and sim.own.hare != low and sim.own.hare.hp > sim.own.hare.max_hp * minf(0.95, health + 0.2):
		bot.do(sim, "hare", low)
	elif not sim.own.tortoise.alive and tank.alive:
		bot.do(sim, "tortoise", tank)
	elif bot.ok(sim, "fox", sim.foe):
		bot.do(sim, "fox")
	elif health < (0.8 if good else 0.65) and bot.still(sim):
		bot.do(sim, "stroke", low)
