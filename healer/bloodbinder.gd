extends "res://healer.gd"
## The Bloodbinder: has no mana. Pays for every heal with own health and drinks it back from enemies.

const NAME := "Bloodbinder"
const ABOUT := "No mana. You pay for heals with your own health, and drain it back from enemies. Don't pay too much."
const STRENGTH := 1.45  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const GOOD := "damage to one friend, small groups"
const BAD := "damage to everyone, you included"
## How this class deals with purple magic.
const CURE := "Draw Out (Q) takes it into your own blood. Cast it on yourself to burn it off."
const TIPS := [
	["1.  Transfuse (1) gives a friend a big heal and costs you health. Your own health is your mana.", "2.  Drain (E) hurts the enemy and fills you up again.", "3.  Blood Brother (3) takes half a friend's damage onto you. Even Out (4) shares everyone's health equally."],
	["New: Scab (R) absorbs a heavy hit, for 150 of your health. Use it when a Smash is coming.", "New: Sacrifice (2) gives nearly all your health to a friend, doubled. Drain (E) right after it."],
	["New: Blood Rain (5) heals everyone else, for a lot of your health.", "New: Last Drop (F): for 8 s everything is free and you can't die. Use it when it gets bad."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Scab (R) absorbs most of it, Blood Brother (3) shares it.",
	all = "Watch the list on the right. Be full before it lands, then Blood Rain (5) and Drain (E).",
	last = "It gets worse every ring. Last Drop (F) makes everything free for 8 s.",
	bolt = "Keep enough health for yourself: a bolt may also hit you.",
	other = "Transfuse (1) as soon as someone drops, and Drain (E) in every quiet moment.",
}
const ANSWER := {heavy = ["scab", "brother"], all = ["brain", "even"]}
const WHY := {
	sacrifice = "Sacrifice for %s: nearly dead, give what you have",
	transfuse = "Transfuse %s: costs you health",
	drain = "Drain: fill yourself up again",
	brother = "Blood Brother with %s: you take half of their damage",
	even = "Even Out: everyone's health is shared equally",
	brain = "Blood Rain: heals everyone but you",
	draw = "Draw Out on %s: you can carry the purple effect better",
	scab = "Scab on %s: a heavy hit is coming",
	drop = "Last Drop: everything is free for 8 s",
}
const SPELLS := [
	{id = "transfuse", name = "Transfuse", key = KEY_1, on = "friend", cast = 0.0, mana = 0, blood = 85, cd = 0.0,
		text = "Heals a friend for {390} at once."},
	{id = "sacrifice", name = "Sacrifice", key = KEY_2, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 25.0,
		text = "Gives this friend almost all of your health and heals them for twice as much. You keep 15%, so use Drain right after it."},
	{id = "brother", name = "Blood Brother", key = KEY_3, on = "friend", cast = 0.0, mana = 0, cd = 14.0,
		text = "For 8 s, half of this friend's damage goes to you instead, and hurts you only half as much."},
	{id = "even", name = "Even Out", key = KEY_4, on = "self", cast = 0.0, mana = 0, cd = 11.0,
		text = "Heals everyone for {100}, then shares health so that everyone has the same part of it."},
	{id = "brain", name = "Blood Rain", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 0, blood = 185, cd = 7.0,
		text = "Heals everyone but you for {215}."},
	{id = "draw", name = "Draw Out", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 0, cd = 5.0,
		text = "Takes a purple effect over from a friend. It hurts you half as much, and you are healed for {150}.\nOn yourself: removes the effect for 60 health."},
	{id = "drain", name = "Drain", key = KEY_E, on = "foe", cast = 1.2, mana = 0, cd = 0.0,
		text = "100 damage, 24 more every time in a row on the same enemy, up to 220. Heals you for {235}."},
	{id = "scab", name = "Scab", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, blood = 150, cd = 30.0, off_gcd = true,
		text = "Absorbs {650} damage on a friend for 10 s. Whatever is left of it then heals you."},
	{id = "drop", name = "Last Drop", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 75.0, off_gcd = true,
		text = "For 8 s your spells cost nothing, you can't die, and Drain heals everyone for {110}."},
]


static func my_health() -> float:
	return 1400.0


static func start(sim) -> void:
	sim.own = {brother = null, left = 0.0, drop = 0.0, bites = 0, bitten = null, scab = null, scab_t = 0.0}


static func blocked(sim, id: String, u) -> String:
	if id == "sacrifice" and u.greed:
		return "%s would kill you" % u.greed.name
	if id in ["transfuse", "sacrifice"] and u == sim.me:
		return "For yourself, use Drain"
	if id == "brother" and u == sim.me:
		return "Choose someone else"
	return ""


static func power(sim, u, _from: String) -> float:
	return 1.0 + 0.3 * (1.0 - sim.me.hp / sim.me.max_hp) if sim.wears(3) and u != sim.me else 1.0


static func tick(sim, dt: float) -> void:
	sim.own.left -= dt
	sim.own.drop -= dt
	if sim.own.scab:
		sim.own.scab_t -= dt
		if sim.own.scab_t <= 0:
			# What nobody needed flows back.
			if sim.own.scab.alive and sim.own.scab.shield > 1:
				sim.events.append({t = "jump", from = sim.own.scab, unit = sim.me, id = "scab"})
				sim.heal_exact(sim.me, sim.own.scab.shield, "Scab")
				sim.own.scab.shield = 0.0
			sim.own.scab = null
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


static func why(sim, id: String, u) -> String:
	return "Draw Out on %s: burns the purple effect off" if id == "draw" and u == sim.me else WHY[id]


static func cleanse(sim, bot, u) -> bool:
	# Not when you can't carry it, and your own first.
	if u != sim.me and (sim.me.hp < sim.me.max_hp * 0.45 or sim.me.magic):
		return false
	return super(sim, bot, u)


static func effect(sim, id: String, u) -> void:
	match id:
		"sacrifice":
			var pay: float = maxf(0, sim.me.hp - sim.me.max_hp * 0.15)
			sim.me.hp -= pay
			sim.heal(u, pay * 2.0, "Sacrifice")
		"transfuse":
			sim.heal(u, 390.0, "Transfuse")
			if sim.wears(2):
				sim.me.hp = minf(sim.me.max_hp, sim.me.hp + 20)
		"drain":
			sim.own.bites = mini(5, sim.own.bites + 1) if sim.own.bitten == u else 0
			sim.own.bitten = u
			sim.my_damage(u, 100.0 + 24.0 * sim.own.bites)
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
					sim.heal(p, 215.0, "Blood Rain")
		"draw":
			if u == sim.me:
				sim.clean(u)
				sim.lose(u, minf(60.0, u.hp - 1), "Draw Out")
			else:
				var m: Dictionary = u.magic
				u.magic = {}
				m.damage *= 0.5
				m.grow *= 0.5
				sim.me.magic = m
				sim.stats.purified += 1
				sim.events.append({t = "jump", from = u, unit = sim.me, id = id})
				sim.heal(sim.me, 150.0, "Draw Out")
		"scab":
			sim.absorb(u, 650.0, 10.0)
			sim.own.scab = u
			sim.own.scab_t = 9.9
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
	if good and low and low.greed and bot.aware(low.greed.name) and mine < 0.6:
		# Healing them would cost more blood than there is: fill up first, or help someone else.
		for p in sim.party:
			if p != me and p.alive and not p.greed and p.hp < p.max_hp * 0.72 and mine > 0.4:
				low = p
				health = p.hp / p.max_hp
		if low.greed:
			health = 1.0
	var free: bool = sim.own.drop > 0
	var coming: Array = bot.coming(sim)
	# Never pay so much that the next hit for everyone kills.
	var keep := 0.62 if good and coming[1] < 4 else (0.38 if good else 0.3)
	if (mine < 0.42 or health < 0.35 and mine < 0.55) and bot.hurt(sim, 0.6) >= 2 and bot.ok(sim, "drop", me):
		bot.do(sim, "drop")
	if low and health < 0.25 and mine > 0.5 and coming[1] > 4 and bot.ok(sim, "sacrifice", low):
		bot.do(sim, "sacrifice", low)
	elif (mine > keep + 0.15 or free) and bot.hurt(sim, 0.78 if good else 0.6) >= 3 and not sim.party.any(func(p): return p != me and p.alive and p.greed) and bot.ok(sim, "brain", me):
		bot.do(sim, "brain")
	elif low and health < (0.72 if good else 0.55) and (mine > keep or free or health < 0.25 and mine > 0.2):
		bot.do(sim, "transfuse", low)
	elif (mine - health > 0.35 or mine < 0.35) and not sim.party.any(func(p): return p.alive and p.greed) and bot.ok(sim, "even", me):
		bot.do(sim, "even")
	elif good and tank.alive and mine > 0.7 and (coming[0] or tank.hp < tank.max_hp * 0.7) and bot.ok(sim, "brother", tank):
		bot.do(sim, "brother", tank)
	elif low and health < 0.88 and mine > 0.85:
		bot.do(sim, "transfuse", low)
	elif bot.still(sim):
		bot.do(sim, "drain")
