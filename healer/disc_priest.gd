extends "res://healer.gd"
## The Discipline Priest: numbers and texts. What a healer class must offer is listed in sim.gd.
## `on`: friend, foe, both (friend when you point at one, otherwise foe) or self.

const NAME := "Discipline Priest"
const ABOUT := "Mark friends with Atonement, then attack. Your damage heals everyone who is marked."
const STRENGTH := 1.24  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const ATONEMENT := 0.55  ## Part of your damage that heals everyone with Atonement.
const GOOD := "damage you can see coming, to one friend or to everyone"
const BAD := "groups that hit one friend after another"
## How this class deals with purple magic.
const CURE := "Purify (Q) removes it at once. Two charges."
const TIPS := [
	["1.  Mark: Shield (1) or Flash Heal (2) gives a friend Atonement, the gold bar.", "2.  Attack: Penance (3) when it is ready, otherwise Smite (E). Everyone with a gold bar is healed by it.", "That is the whole idea. Renew a gold bar when it runs out."],
	["New: Pain Suppression (R) halves damage on the tank. Use it when a Smash is coming.", "New: Mind Blast (4) is a hard hit. Best while many friends have a gold bar."],
	["New: Radiance (5) marks the whole party at once. Cast it while Toll is coming, then attack to heal everyone.", "New: Evangelism (F) makes the marks last longer and heal more. Use it right after Radiance.", "New: Barrier (T) softens everything for 8 s. Good for a Toll when Radiance is not ready."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Shield (1) or Pain Suppression (R) first.",
	all = "Watch the list on the right. Cast Radiance (5) just before it, then Penance and Smite.",
	last = "It gets worse every ring. Save Evangelism (F) and mana for the last 30%.",
	bolt = "The cast shows who it is aimed at. A Shield (1) in time absorbs most of it.",
	other = "Keep Shield and Atonement on the tank, and use Flash Heal (2) in an emergency.",
}
## What the coach says. %s is the target.
const ANSWER := {heavy = ["suppress", "shield"], all = ["barrier", "radiance"]}
const WHY := {
	mindblast = "Mind Blast: your hardest hit, heals everyone with a gold bar",
	barrier = "Barrier: everyone is about to be hit hard",
	shield = "Shield %s: absorbs the next hits and gives the gold bar",
	flash = "Flash Heal %s: low health, heal now",
	penance = "Penance: your best attack, heals everyone with a gold bar",
	smite = "Smite: nothing urgent, so attack and heal through it",
	radiance = "Radiance: gives everyone the gold bar at once",
	purify = "Purify %s: removes the purple effect",
	suppress = "Pain Suppression on %s: a heavy hit is coming",
	evangelism = "Evangelism: everyone is marked and hurt, heal more now",
}
const SPELLS := [
	{id = "shield", name = "Shield", key = KEY_1, on = "friend", cast = 0.0, mana = 30, cd = 0.0,
		text = "Absorbs {330} damage and gives Atonement for 15 s. The same friend can't be shielded again for 6 s."},
	{id = "flash", name = "Flash Heal", key = KEY_2, on = "friend", cast = 1.4, mana = 38, cd = 0.0,
		text = "Heals {340} and gives Atonement for 15 s. Quick but expensive."},
	{id = "penance", name = "Penance", key = KEY_3, on = "both", cast = 1.6, mana = 16, cd = 9.0, channel = 3, mobile = true,
		text = "Three bolts of 145 damage, or {200} healing each when you point at a friend. You can walk during it."},
	{id = "mindblast", name = "Mind Blast", key = KEY_4, since = 1, on = "foe", cast = 1.3, mana = 18, cd = 11.0,
		text = "250 damage. Your hardest hit: best when many friends have Atonement."},
	{id = "radiance", since = 2, name = "Radiance", key = KEY_5, on = "friend", cast = 1.6, mana = 60, cd = 16.0, charges = 2,
		text = "Heals the whole party for {120} and gives everyone Atonement for 9 s. Two charges."},
	{id = "purify", name = "Purify", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 12, cd = 9.0, charges = 2,
		text = "Removes a purple effect at once. Two charges."},
	{id = "smite", name = "Smite", key = KEY_E, on = "foe", cast = 1.3, mana = 5, cd = 0.0,
		text = "115 damage, nearly free. Cast it whenever nothing else is needed: more than half of it heals every friend with Atonement."},
	{id = "suppress", since = 1, name = "Pain Suppression", key = KEY_R, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true, guards = true,
		text = "The friend takes half damage for 8 s. Save it for a heavy hit."},
	{id = "evangelism", since = 2, name = "Evangelism", key = KEY_F, on = "self", cast = 0.0, mana = 0, cd = 50.0,
		text = "All active Atonements last 7 s longer, and your damage heals 50% more for 7 s."},
	{id = "barrier", name = "Barrier", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 30, cd = 75.0,
		text = "Everyone takes 45% less damage for 8 s."},
]


static func blocked(_sim, id: String, u) -> String:
	if id == "shield" and u.weak > 0:
		return "Shielded too recently"
	return ""


static func damaged(sim, amount: float) -> void:
	var more := 1.25 if sim.wears(3) and sim.party.filter(func(p): return p.alive and p.atonement > 0).size() >= 4 else 1.0
	for p in sim.party:
		if p.alive and p.atonement > 0:
			sim.heal(p, amount * ATONEMENT * (1.5 if sim.evangelism > 0 else 1.0) * more, "Atonement")


static func _atone(u, seconds: float) -> void:
	if seconds > u.atonement:
		u.atonement = seconds
		u.atonement_max = seconds


static func effect(sim, id: String, u) -> void:
	match id:
		"mindblast":
			sim.my_damage(u, 250.0)
		"barrier":
			sim.cover = 8.0
		"shield":
			sim.absorb(u, 330.0, 15.0)
			u.weak = 6.0
			_atone(u, 15.0)
		"flash":
			_atone(u, 15.0)
			sim.heal(u, 340.0, "Flash Heal")
		"penance":
			if u.friend:
				sim.heal(u, 200.0, "Penance")
			else:
				sim.my_damage(u, 145.0)
		"smite":
			if sim.relic == "twin_flame":
				var bare: Array = sim.party.filter(func(p): return p.alive and p.atonement <= 0)
				bare.sort_custom(func(a, b): return a.hp / a.max_hp < b.hp / b.max_hp)
				if bare:
					_atone(bare[0], 10.0)
			sim.my_damage(u, 115.0)
			if sim.wears(2):
				sim.sooner("penance", 1.5)
		"radiance":
			for p in sim.party:
				if p.alive:
					_atone(p, 9.0)
					sim.heal(p, 120.0, "Radiance")
		"purify":
			sim.clean(u)
		"suppress":
			sim.guard(u, 8.0, 0.5)
		"evangelism":
			sim.evangelism = 7.0
			for p in sim.party:
				if p.alive and p.atonement > 0:
					p.atonement += 7.0
					p.atonement_max = maxf(p.atonement_max, p.atonement)


static func plan(sim, bot, low, tank) -> void:
	var health: float = low.hp / low.max_hp
	if health < (0.35 if bot.style == "good" else 0.6) and sim.walk == Vector2.ZERO:
		if low.weak <= 0 and bot.ok(sim, "shield", low):
			bot.do(sim, "shield", low)
		elif bot.style == "good" and bot.ok(sim, "penance", low):
			bot.do(sim, "penance", low)
		else:
			bot.do(sim, "flash", low)
		return
	if bot.style == "new":
		if tank.alive and bot.ok(sim, "shield", tank):
			bot.do(sim, "shield", tank)
		elif health < 0.75 and bot.ok(sim, "radiance", low) and sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.75).size() > 2:
			bot.do(sim, "radiance", low)
		elif bot.ok(sim, "penance", sim.foe):
			bot.do(sim, "penance")
		else:
			bot.do(sim, "smite")
		return
	var coming: Array = bot.coming(sim)
	var toll: float = coming[1]
	var heavy: bool = coming[0]
	if heavy and tank.alive:
		if tank.weak <= 0 and bot.ok(sim, "shield", tank):
			bot.do(sim, "shield", tank)
			return
		if bot.ok(sim, "suppress", sim.me) and tank.guard <= 0:
			bot.do(sim, "suppress", tank)
	var covered: int = sim.party.filter(func(p): return p.atonement > 2).size()
	var hurt: int = sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.7).size()
	if covered >= 4 and hurt >= 3 and bot.ok(sim, "evangelism", sim.me):
		bot.do(sim, "evangelism")
		return
	if toll < 0.9 and bot.ok(sim, "barrier", sim.me) or hurt >= 4 and covered < 3 and bot.ok(sim, "barrier", sim.me):
		bot.do(sim, "barrier")
		return
	if (toll < 2.2 or hurt >= 3) and covered < 4 and bot.ok(sim, "radiance", tank):
		bot.do(sim, "radiance", tank)
		return
	if tank.alive and tank.atonement < 1 and bot.ok(sim, "shield", tank):
		bot.do(sim, "shield", tank)
		return
	if health < 0.75 and low.atonement <= 0 and bot.ok(sim, "shield", low):
		bot.do(sim, "shield", low)
	elif covered >= 2 and hurt >= 1 and bot.ok(sim, "mindblast", sim.foe):
		bot.do(sim, "mindblast")
	elif bot.ok(sim, "penance", sim.foe):
		bot.do(sim, "penance")
	else:
		bot.do(sim, "smite")
