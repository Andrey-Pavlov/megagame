extends RefCounted
## The Discipline Priest: numbers and texts. What a healer class must offer is listed in sim.gd.
## `on`: friend, foe, both (friend when you point at one, otherwise foe) or self.

const NAME := "Discipline Priest"
const ABOUT := "Mark friends with Atonement, then attack. Your damage heals everyone who is marked."
const ATONEMENT := 0.55  ## Part of your damage that heals everyone with Atonement.
const TIPS := [
	["1.  Mark: Shield (1) or Flash Heal (2) gives a friend Atonement, the gold bar.", "2.  Attack: Penance (3) when it is ready, otherwise Smite (4). Everyone with a gold bar is healed by it.", "That is the whole idea. Renew a gold bar when it runs out."],
	["New: Purify (Q) removes the purple effect.", "New: Pain Suppression (R) halves damage on the tank. Use it when a Smash is coming."],
	["New: Radiance (5) marks the whole party at once. Cast it while Toll is coming, then attack to heal everyone.", "New: Evangelism (F) makes the marks last longer and heal more. Use it right after Radiance."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Shield (1) or Pain Suppression (R) first.",
	all = "Watch the list on the right. Cast Radiance (5) just before it, then Penance and Smite.",
	last = "It gets worse every ring. Save Evangelism (F) and mana for the last 30%.",
	bolt = "The cast shows who it is aimed at. A Shield (1) in time absorbs most of it.",
	other = "Keep Shield and Atonement on the tank, and use Flash Heal (2) in an emergency.",
}
## What the coach says. %s is the target.
const WHY := {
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
		text = "Absorbs 330 damage and gives Atonement for 15 s. The same friend can't be shielded again for 6 s."},
	{id = "flash", name = "Flash Heal", key = KEY_2, on = "friend", cast = 1.4, mana = 38, cd = 0.0,
		text = "Heals 340 and gives Atonement for 15 s. Quick but expensive."},
	{id = "penance", name = "Penance", key = KEY_3, on = "both", cast = 1.6, mana = 16, cd = 9.0, channel = 3, mobile = true,
		text = "Three bolts of 145 damage, or 200 healing each when you point at a friend. You can walk during it."},
	{id = "smite", name = "Smite", key = KEY_4, on = "foe", cast = 1.3, mana = 5, cd = 0.0,
		text = "115 damage, nearly free. Cast it whenever nothing else is needed: more than half of it heals every friend with Atonement."},
	{id = "radiance", since = 2, name = "Radiance", key = KEY_5, on = "friend", cast = 1.6, mana = 60, cd = 16.0, charges = 2,
		text = "Heals the whole party for 120 and gives everyone Atonement for 9 s. Two charges."},
	{id = "purify", since = 1, name = "Purify", key = KEY_Q, on = "friend", cast = 0.0, mana = 12, cd = 7.0, cleans = true,
		text = "Removes a magic effect, shown in purple on the party frame."},
	{id = "suppress", since = 1, name = "Pain Suppression", key = KEY_R, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true,
		text = "The friend takes half damage for 8 s. Save it for a heavy hit."},
	{id = "evangelism", since = 2, name = "Evangelism", key = KEY_F, on = "self", cast = 0.0, mana = 0, cd = 50.0,
		text = "All active Atonements last 7 s longer, and your damage heals 50% more for 7 s."},
]


static func start(_sim) -> void:
	pass


static func blocked(_sim, id: String, u) -> String:
	if id == "shield" and u.weak > 0:
		return "Shielded too recently"
	return ""


static func power(_sim, _u, _from: String) -> float:
	return 1.0


static func healed(_sim, _u, _amount: float, _from: String) -> void:
	pass


static func damaged(sim, amount: float) -> void:
	for p in sim.party:
		if p.alive and p.atonement > 0:
			sim.heal(p, amount * ATONEMENT * (1.5 if sim.evangelism > 0 else 1.0), "Atonement")


static func _atone(u, seconds: float) -> void:
	if seconds > u.atonement:
		u.atonement = seconds
		u.atonement_max = seconds


static func effect(sim, id: String, u) -> void:
	match id:
		"shield":
			u.shield = 330.0
			u.shield_t = 15.0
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
			sim.my_damage(u, 115.0)
		"radiance":
			for p in sim.party:
				if p.alive:
					_atone(p, 9.0)
					sim.heal(p, 120.0, "Radiance")
		"purify":
			sim.clean(u)
		"suppress":
			u.guard = 8.0
		"evangelism":
			sim.evangelism = 7.0
			for p in sim.party:
				if p.alive and p.atonement > 0:
					p.atonement += 7.0
					p.atonement_max = maxf(p.atonement_max, p.atonement)

