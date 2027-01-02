extends "res://healer.gd"
## The Spirit Shepherd: three animals grow while they stay with a friend. Moving one makes it small again.

const NAME := "Spirit Shepherd"
const ABOUT := "Your animals grow strong while they stay with a friend. Move one, and it starts small again: is it worth it?"
const STRENGTH := 0.76  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const GOOD := "damage to one friend, groups"
const BAD := "waves of damage on everyone"
## How this class deals with purple magic.
const CURE := "No cleanse. Send the Hare (1) there: it eats the effect in 2 s, but starts small again."
const TIPS := [
	["1.  Hare (1) heals its friend, Tortoise (2) takes part of their damage, Owl (3) saves them below half health.", "2.  They grow for 16 s while they stay, up to four times as strong. Sending one away makes it small again.", "3.  So move them rarely. Stroke (4) heals, and feeds the animals with that friend: they grow 4 s."],
	["New: The Fox (E) bites the enemy and brings back mana.", "New: Into the Shell (R) halves damage. The Tortoise runs there and stays as big as it is."],
	["New: Herd Call (5): every animal heals the whole party, big ones far more. Use it right after Toll.", "New: The Great Bear (F) heals part of every hit for 10 s. Call it just before Toll."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Into the Shell (R) halves it, and the Tortoise (2) takes more.",
	all = "Watch the list on the right. Herd Call (5) right after it, or the Great Bear (F) just before.",
	last = "It gets worse every ring. Save the Great Bear (F) for the last 30%.",
	bolt = "Stroke (4) is enough for a bolt. Leave your big animals where they are.",
	other = "Let Hare and Tortoise grow up with the tank. Use Stroke (4) for everyone else.",
}
const ANSWER := {heavy = ["shell", "tortoise"], all = ["bear", "herd"]}
const GROWN := 16.0   ## Seconds until an animal is fully grown.
const MEAL := 2.0     ## Seconds the Hare needs to eat a purple effect.
const WHY := {
	hare = "Send the Hare to %s: heals them all the time",
	tortoise = "Send the Tortoise to %s: takes part of their damage",
	owl = "Send the Owl to %s: saves them when it gets bad",
	stroke = "Stroke %s: heals, and feeds the animals with them",
	herd = "Herd Call: everyone is hurt",
	fox = "Send the Fox: bites the enemy and brings back mana",
	shell = "Into the Shell with %s: a heavy hit is coming",
	bear = "The Great Bear: everyone needs protection",
}
const SPELLS := [
	{id = "hare", name = "Hare", key = KEY_1, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "Stays with a friend and heals them every second: {30} when it has just arrived, up to {105} when it is fully grown. Eats a purple effect in 2 s."},
	{id = "tortoise", name = "Tortoise", key = KEY_2, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "Stays with a friend and takes part of their damage: 15% when it has just arrived, up to 45% when it is fully grown."},
	{id = "owl", name = "Owl", key = KEY_3, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "Stays with a friend and heals them once when they drop below half health: {300}, or up to {780} when it is fully grown. Then it starts small again."},
	{id = "stroke", name = "Stroke", key = KEY_4, on = "friend", cast = 1.3, mana = 26, cd = 0.0,
		text = "Heals {310}. Every animal with that friend grows as if 4 s had passed."},
	{id = "herd", name = "Herd Call", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 40, cd = 11.0,
		text = "Heals the whole party for {80}, and up to {130} more when all three animals are fully grown."},
	{id = "fox", name = "Fox", key = KEY_E, since = 1, on = "foe", cast = 0.0, mana = 0, cd = 16.0,
		text = "The Fox bites for 12 s. It grows while it stays with the same enemy: 35 to 120 damage a second. Every bite brings back 4 mana."},
	{id = "shell", name = "Into the Shell", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true, guards = true,
		text = "The Tortoise runs to the friend without getting smaller, and they take half damage for 8 s."},
	{id = "bear", name = "The Great Bear", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 20, cd = 70.0,
		text = "For 10 s the Bear licks every wound: whoever is hit is healed for 45% of it at once."},
]


static func pause() -> float:
	return 0.9


static func start(sim) -> void:
	sim.own = {hare = sim.party[0], tortoise = sim.party[0], owl = sim.party[3], age = {hare = 4.0, tortoise = 4.0, owl = 4.0}, tick = 1.0, fox = 0.0, bear = 0.0, meal = 0.0, bites = 0.0, bitten = null}


static func blocked(sim, id: String, u) -> String:
	return "Already there" if id in ["hare", "tortoise", "owl"] and sim.own[id] == u else ""


static func with(sim, u) -> Array:
	return ["hare", "tortoise", "owl"].filter(func(a): return sim.own[a] == u)


## From 0, just arrived, to 1, fully grown.
static func size(sim, animal: String) -> float:
	return sim.own.age[animal] / GROWN


static func tick(sim, dt: float) -> void:
	var own: Dictionary = sim.own
	own.tick -= dt
	own.bear -= dt
	for a in own.age:
		own.age[a] = minf(GROWN, own.age[a] + dt * (1.4 if sim.relic == "old_collar" else 1.0)) if own[a].alive else 0.0
	if own.owl.alive and own.age.owl > 2 and own.owl.hp < own.owl.max_hp * 0.5:
		var much := lerpf(300.0, 780.0, size(sim, "owl"))
		own.age.owl = 0.0
		sim.events.append({t = "spell", id = "owl", unit = own.owl})
		sim.heal(own.owl, much, "Owl")
	# The Hare eats purple effects, once it sat there for a moment.
	own.meal = own.meal + dt if own.hare.alive and own.hare.magic else 0.0
	if own.meal >= MEAL and sim.clear(own.hare):
		sim.events.append({t = "spell", id = "hare", unit = own.hare})
		sim.clean(own.hare)
		own.meal = 0.0
	if own.tick > 0:
		return
	own.tick += 1.0
	sim.heal(own.hare, lerpf(30.0, 105.0, size(sim, "hare")), "Hare")
	var next = sim.lowest(own.hare)
	if sim.wears(3) and own.age.hare >= GROWN and next:
		sim.heal(next, 52.0, "Hare")
	if own.fox > 0:
		own.fox -= 1.0
		if sim.foe and sim.foe.alive:
			# It grows too, as long as it bites the same enemy.
			own.bites = minf(1, own.bites + 0.04) if own.bitten == sim.foe else 0.0
			own.bitten = sim.foe
			sim.my_damage(sim.foe, lerpf(35.0, 120.0, own.bites))
			sim.mana = minf(sim.MANA, sim.mana + 4)


static func was_hurt(sim, u) -> void:
	if sim.own.bear > 0 and u.alive and u.took:
		sim.heal(u, u.took[-1][1] * 0.45, "Great Bear")


static func incoming(sim, u, amount: float) -> float:
	return amount * (1.0 - lerpf(0.15, 0.45, size(sim, "tortoise"))) if sim.own.tortoise == u else amount


static func cure(sim, u) -> Dictionary:
	if sim.own.hare == u:
		return {id = "", left = maxf(0, MEAL - sim.own.meal), say = "the Hare is eating it"}
	return {id = "hare", left = 0.0}


static func why(_sim, id: String, u) -> String:
	return "Send the Hare to %s: it eats the purple effect" if id == "hare" and u.magic else WHY[id]


static func effect(sim, id: String, u) -> void:
	if id in ["hare", "tortoise", "owl", "shell"]:
		var who := "tortoise" if id == "shell" else id
		if sim.own[who] != u:
			sim.events.append({t = "jump", from = sim.own[who], unit = u, id = who})
			if id != "shell":
				sim.own.age[who] *= 0.5 if sim.relic == "old_collar" else 0.0
		sim.own[who] = u
	match id:
		"stroke":
			sim.heal(u, 310.0, "Stroke")
			for a in with(sim, u):
				sim.own.age[a] = minf(GROWN, sim.own.age[a] + 4.0)
			if sim.wears(2):
				for a in sim.own.age:
					sim.own.age[a] = minf(GROWN, sim.own.age[a] + 2.0)
		"herd":
			sim.heal_all(80.0 + 130.0 * (size(sim, "hare") + size(sim, "tortoise") + size(sim, "owl")) / 3.0, "Herd Call")
		"fox":
			sim.own.fox = 12.0
		"shell":
			sim.guard(u, 8.0, 0.5)
		"bear":
			sim.own.bear = 10.0


static func marks(sim, u) -> Array:
	return with(sim, u).map(func(a): return {id = a, part = maxf(0.15, size(sim, a))})


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "shell")
	if (bot.hurt(sim, 0.55 if good else 0.45) >= 3 or good and bot.coming(sim)[1] < 1.0 and bot.hurt(sim, 0.8) >= 2) and bot.ok(sim, "bear", sim.me):
		bot.do(sim, "bear")
	elif bot.hurt(sim, 0.8 if good else 0.65) >= 3 and bot.ok(sim, "herd", sim.me):
		bot.do(sim, "herd")
	elif health < 0.5 and bot.still(sim):
		bot.do(sim, "stroke", low)
	elif tank.alive and sim.own.tortoise != tank and tank.guard <= 0:
		bot.do(sim, "tortoise", tank)
	elif tank.alive and sim.own.hare != tank and sim.own.hare.magic.is_empty() and (not good or not sim.own.hare.alive or sim.own.hare.hp >= sim.own.hare.max_hp):
		bot.do(sim, "hare", tank)
	elif good and low != tank and health < 0.75 and sim.own.owl != low and (not sim.own.owl.alive or size(sim, "owl") < 0.4):
		bot.do(sim, "owl", low)
	elif bot.ok(sim, "fox", sim.foe):
		bot.do(sim, "fox")
	elif health < (0.8 if good else 0.65) and bot.still(sim):
		bot.do(sim, "stroke", low)
	elif good and bot.still(sim) and sim.mana > 500 and tank.alive and size(sim, "hare") < 0.9:
		bot.do(sim, "stroke", tank)
