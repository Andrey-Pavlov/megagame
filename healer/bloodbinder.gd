extends "res://healer.gd"
## The Bloodbinder: has no mana. Pays for every heal with own health and drinks it back from enemies.

const NAME := "Bloodbinder"
const ABOUT := "No mana. You pay for heals with your own health, and drain it back from enemies. Don't pay too much."
const STRENGTH := 1.16  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const TIPS := [
	["1.  Transfuse (1) gives a friend a big heal and costs you health. Your own health is your mana.", "2.  Drain (2) hurts the enemy and fills you up again.", "3.  Blood Brother (3) takes half a friend's damage onto you. Even Out (4) shares everyone's health equally."],
	["New: Draw Out (Q) removes the purple effect, and you drink it: it heals you.", "New: Scab (R) absorbs a heavy hit, for 150 of your health. Use it when a Smash is coming.", "New: Sacrifice (E) gives nearly all your health to a friend, doubled. Drain (2) right after it."],
	["New: Blood Rain (5) heals everyone else, for a lot of your health.", "New: Last Drop (F): for 8 s everything is free and you can't die. Use it when it gets bad."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Scab (R) absorbs most of it, Blood Brother (3) shares it.",
	all = "Watch the list on the right. Be full before it lands, then Blood Rain (5) and Drain (2).",
	last = "It gets worse every ring. Last Drop (F) makes everything free for 8 s.",
	bolt = "Keep enough health for yourself: a bolt may also hit you.",
	other = "Transfuse (1) as soon as someone drops, and Drain (2) in every quiet moment.",
}
const ANSWER := {heavy = ["scab", "brother"], all = ["brain", "even"]}
const WHY := {
	sacrifice = "Sacrifice for %s: nearly dead, give what you have",
	transfuse = "Transfuse %s: costs you health",
	drain = "Drain: fill yourself up again",
	brother = "Blood Brother with %s: you take half of their damage",
	even = "Even Out: everyone's health is shared equally",
	brain = "Blood Rain: heals everyone but you",
	draw = "Draw Out from %s: removes the purple effect and heals you",
	scab = "Scab on %s: a heavy hit is coming",
	drop = "Last Drop: everything is free for 8 s",
}
const SPELLS := [
	{id = "transfuse", name = "Transfuse", key = KEY_1, on = "friend", cast = 0.0, mana = 0, blood = 85, cd = 0.0,
		text = "Heals a friend for {330} at once."},
	{id = "drain", name = "Drain", key = KEY_2, on = "foe", cast = 1.2, mana = 0, cd = 0.0,
		text = "110 damage, and heals you for {235}."},
	{id = "brother", name = "Blood Brother", key = KEY_3, on = "friend", cast = 0.0, mana = 0, cd = 14.0,
		text = "For 8 s, half of the friend's damage goes to you, and only half of that hurts."},
	{id = "even", name = "Even Out", key = KEY_4, on = "self", cast = 1.2, mana = 0, cd = 11.0,
		text = "Heals everyone for {100}, then shares health so that everyone has the same part of it."},
	{id = "brain", name = "Blood Rain", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 0, blood = 185, cd = 7.0,
		text = "Heals everyone but you for {260}."},
	{id = "draw", name = "Draw Out", key = KEY_Q, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 7.0, cleans = true,
		text = "Removes a magic effect, shown in purple on the party frame, and heals you for {150}."},
	{id = "sacrifice", name = "Sacrifice", key = KEY_E, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 25.0,
		text = "Gives all your health but 15% to a friend: heals twice what you lose. Drain right after it!"},
	{id = "scab", name = "Scab", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, blood = 150, cd = 30.0, off_gcd = true,
		text = "Your blood hardens around a friend: absorbs {650} damage within 10 s."},
	{id = "drop", name = "Last Drop", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 75.0, off_gcd = true,
		text = "For 8 s your spells cost nothing, you can't die, and Drain heals everyone for {110}."},
]


static func my_health() -> float:
	return 1400.0


static func start(sim) -> void:
	sim.own = {brother = null, left = 0.0, drop = 0.0}


static func blocked(sim, id: String, u) -> String:
	if id in ["transfuse", "sacrifice"] and u == sim.me:
		return "For yourself, use Drain"
	if id == "brother" and u == sim.me:
		return "Choose someone else"
	return ""


static func tick(sim, dt: float) -> void:
	sim.own.left -= dt
	sim.own.drop -= dt
	# So that the sim lets you cast for free.
	sim.free_blood = sim.own.drop > 0


static func incoming(sim, u, amount: float) -> float:
	if u == sim.own.brother and sim.own.left > 0 and sim.me.alive:
		sim.lose(sim.me, amount * 0.25, "Blood Brother")
		return amount * 0.5
	return amount


static func saves(sim, u) -> bool:
	if u == sim.me and sim.own.drop > 0:
		u.hp = 1.0
		return true
	return false


static func effect(sim, id: String, u) -> void:
	match id:
		"sacrifice":
			var pay: float = maxf(0, sim.me.hp - sim.me.max_hp * 0.15)
			sim.me.hp -= pay
			sim.heal(u, pay * 2.0, "Sacrifice")
		"transfuse":
			sim.heal(u, 330.0, "Transfuse")
		"drain":
			sim.my_damage(u, 110.0)
			sim.heal(sim.me, 235.0, "Drain")
			var weak = sim.lowest(sim.me)
			if sim.relic == "chalice" and weak:
				sim.heal(weak, 110.0, "Crimson Chalice")
			if sim.own.drop > 0:
				sim.heal_all(110.0, "Last Drop")
		"brother":
			sim.own.brother = u
			sim.own.left = 8.0
		"even":
			sim.heal_all(100.0, "Even Out")
			var hp := 0.0
			var most := 0.0
			for p in sim.party:
				if p.alive:
					hp += p.hp
					most += p.max_hp
			for p in sim.party:
				if p.alive:
					p.hp = p.max_hp * hp / most
					sim.events.append({t = "jump", from = sim.me, unit = p, id = id})
		"brain":
			for p in sim.party:
				if p != sim.me:
					sim.heal(p, 260.0, "Blood Rain")
		"draw":
			sim.clean(u)
			sim.heal(sim.me, 150.0, "Draw Out")
		"scab":
			sim.absorb(u, 650.0, 10.0)
		"drop":
			sim.own.drop = 8.0


static func bar(sim) -> Dictionary:
	return {text = "%d of your own health" % sim.me.hp, part = sim.me.hp / sim.me.max_hp, color = Color("b8283a")}


static func marks(sim, u) -> Array:
	if u == sim.own.brother and sim.own.left > 0:
		return [{id = "brother", part = sim.own.left / 8.0}]
	if u == sim.me and sim.own.drop > 0:
		return [{id = "drop", part = sim.own.drop / 8.0}]
	return []


static func plan(sim, bot, _low, tank) -> void:
	var good: bool = bot.style == "good"
	guard_tank(sim, bot, tank, "scab")
	var me = sim.me
	var mine: float = me.hp / me.max_hp
	var low = sim.lowest(me)
	var health: float = low.hp / low.max_hp if low else 1.0
	var free: bool = sim.own.drop > 0
	var coming: Array = bot.coming(sim)
	# Never pay so much that the next hit for everyone kills.
	var keep := 0.62 if good and coming[1] < 4 else (0.38 if good else 0.3)
	if (mine < 0.42 or health < 0.35 and mine < 0.55) and bot.hurt(sim, 0.6) >= 2 and bot.ok(sim, "drop", me):
		bot.do(sim, "drop")
	if low and health < 0.25 and mine > 0.5 and coming[1] > 4 and bot.ok(sim, "sacrifice", low):
		bot.do(sim, "sacrifice", low)
	elif (mine > keep + 0.15 or free) and bot.hurt(sim, 0.78 if good else 0.6) >= 3 and bot.ok(sim, "brain", me):
		bot.do(sim, "brain")
	elif low and health < (0.72 if good else 0.55) and (mine > keep or free or health < 0.25 and mine > 0.2):
		bot.do(sim, "transfuse", low)
	elif bot.still(sim) and mine - health > 0.35 and bot.ok(sim, "even", me) or mine < 0.35 and bot.still(sim) and bot.ok(sim, "even", me):
		bot.do(sim, "even")
	elif good and tank.alive and mine > 0.7 and (coming[0] or tank.hp < tank.max_hp * 0.7) and bot.ok(sim, "brother", tank):
		bot.do(sim, "brother", tank)
	elif low and health < 0.88 and mine > 0.85:
		bot.do(sim, "transfuse", low)
	elif bot.still(sim):
		bot.do(sim, "drain")
