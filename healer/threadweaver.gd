extends "res://healer.gd"
## The Threadweaver: ties friends together, so that healing one heals the others.

const NAME := "Threadweaver"
const ABOUT := "Tie friends together. Half of every heal on one of them runs along the threads to the others."
const STRENGTH := 1.06  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const THREAD := 0.5
const MOST := 3
const TIPS := [
	["1.  Knot (1) heals a little and ties a friend. Three can be tied; a fourth cuts the oldest thread.", "2.  Stitch (2) someone who is tied: the other two get half of it.", "3.  Tug (3) pulls a friend to you, out of danger. Needle (4) in quiet moments."],
	["New: Unpick (Q) removes the purple effect. With Tighten (E), threads carry all of the healing for 7 s.", "New: Lifeline (R) shares the tank's damage between everyone. Use it when a Smash is coming."],
	["New: Web (5) ties the whole party for 10 s. Cast it just before or after Toll.", "New: Cut (F) snaps all threads, and each one is a huge heal. Best while the Web is up."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Lifeline (R) shares it between everyone.",
	all = "Watch the list on the right. Web (5) first, then every Stitch (2) heals everyone.",
	last = "It gets worse every ring. Save Web (5) and Cut (F) for the last 30%.",
	bolt = "Keep those who were hit tied, so they are healed along.",
	other = "Keep the tank tied (1), and heal whoever is tied and lowest.",
}
const WHY := {
	knot = "Knot %s: ties them to the others",
	stitch = "Stitch %s: everyone who is tied is healed along",
	tug = "Tug %s: they stand in the circle, pull them out",
	needle = "Needle: hurts the enemy, mends everyone who is tied",
	web = "Web: ties the whole party",
	unpick = "Unpick %s: removes the purple effect",
	tighten = "Tighten: several tied friends are hurt, let all healing through",
	lifeline = "Lifeline for %s: a heavy hit is coming",
	cut = "Cut: every thread becomes a huge heal",
}
const SPELLS := [
	{id = "knot", name = "Knot", key = KEY_1, on = "friend", cast = 0.0, mana = 18, cd = 0.0,
		text = "Heals {130} at once and ties the friend. Up to three friends are tied."},
	{id = "stitch", name = "Stitch", key = KEY_2, on = "friend", cast = 1.3, mana = 34, cd = 0.0,
		text = "Heals {300}."},
	{id = "tug", name = "Tug", key = KEY_3, on = "friend", cast = 0.0, mana = 12, cd = 7.0,
		text = "Pulls a friend next to you and heals {190}. Gets them out of a red circle."},
	{id = "needle", name = "Needle", key = KEY_4, on = "foe", cast = 1.2, mana = 4, cd = 0.0,
		text = "90 damage, and heals everyone who is tied for {50}."},
	{id = "web", name = "Web", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 40, cd = 20.0,
		text = "Heals the whole party for {120}. For 10 s, everyone is tied."},
	{id = "unpick", name = "Unpick", key = KEY_Q, since = 1, on = "friend", cast = 0.0, mana = 12, cd = 7.0, cleans = true,
		text = "Removes a magic effect, shown in purple on the party frame."},
	{id = "tighten", name = "Tighten", key = KEY_E, since = 1, on = "self", cast = 0.0, mana = 16, cd = 18.0, off_gcd = true,
		text = "For 7 s, threads carry all of the healing instead of half."},
	{id = "lifeline", name = "Lifeline", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 40.0, off_gcd = true,
		text = "For 8 s, 60% of the friend's damage is shared out between everyone who is alive."},
	{id = "cut", name = "Cut", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 60.0,
		text = "Cuts all threads. Everyone who was tied is healed for {420}."},
]


static func start(sim) -> void:
	sim.own = {tied = [], web = 0.0, tight = 0.0, line = null, line_t = 0.0}


static func blocked(sim, id: String, _u) -> String:
	return "Nobody is tied" if id in ["tighten", "cut"] and tied(sim).is_empty() else ""


static func tied(sim) -> Array:
	return sim.party.filter(func(p): return p.alive and (sim.own.web > 0 or p in sim.own.tied))


static func tick(sim, dt: float) -> void:
	sim.own.web -= dt
	sim.own.tight -= dt
	sim.own.line_t -= dt
	sim.own.tied = sim.own.tied.filter(func(p): return p.alive)


static func healed(sim, u, amount: float, _from: String) -> void:
	var all := tied(sim)
	if u in all:
		for p in all:
			if p != u:
				sim.heal(p, amount * (1.0 if sim.own.tight > 0 else THREAD), "Threads", false)


static func incoming(sim, u, amount: float) -> float:
	if u != sim.own.line or sim.own.line_t <= 0:
		return amount
	var others: Array = sim.party.filter(func(p): return p.alive)
	for p in others:
		if p != u:
			sim.lose(p, amount * 0.6 / others.size(), "Lifeline")
	return amount * (0.4 + 0.6 / others.size())


static func effect(sim, id: String, u) -> void:
	match id:
		"knot":
			sim.own.tied.erase(u)
			sim.own.tied.append(u)
			if sim.own.tied.size() > MOST:
				sim.own.tied.pop_front()
			sim.heal(u, 130.0, "Knot")
		"stitch":
			sim.heal(u, 300.0, "Stitch")
		"tug":
			sim.events.append({t = "jump", from = sim.me, unit = u, id = id})
			sim.move(u, sim.me.pos + Vector2(36, 14))
			sim.heal(u, 190.0, "Tug")
		"needle":
			sim.my_damage(u, 90.0)
			for p in tied(sim):
				sim.heal(p, 50.0, "Needle", false)
		"web":
			sim.own.web = 10.0
			for p in sim.party:
				sim.events.append({t = "jump", from = sim.me, unit = p, id = id})
				sim.heal(p, 120.0, "Web", false)
		"unpick":
			sim.clean(u)
		"tighten":
			sim.own.tight = 7.0
		"lifeline":
			sim.own.line = u
			sim.own.line_t = 8.0
		"cut":
			for p in tied(sim):
				sim.heal(p, 420.0, "Cut", false)
			sim.own.tied = []
			sim.own.web = 0.0


static func marks(sim, u) -> Array:
	return [{id = "knot", part = 1.0 if u in sim.own.tied else sim.own.web / 10.0}] if u in tied(sim) else []


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "lifeline")
	var all := tied(sim)
	if all.size() >= 3 and low in all and bot.hurt(sim, 0.72) >= 2 and bot.ok(sim, "tighten", sim.me):
		bot.do(sim, "tighten")
	if bot.ok(sim, "tug", tank):
		for p in sim.party:
			if p.alive and p != sim.me and p.role != "tank" and sim.zones.any(func(z): return p.pos.distance_to(z.pos) < z.r and z.warn < 1.0) and not sim.zones.any(func(z): return sim.me.pos.distance_to(z.pos) < z.r + 50):
				bot.do(sim, "tug", p)
				return
	if all.size() >= 3 and bot.hurt(sim, 0.5 if good else 0.4) >= 3 and bot.ok(sim, "cut", sim.me):
		bot.do(sim, "cut")
	elif (bot.hurt(sim, 0.75 if good else 0.6) >= 3 or good and bot.coming(sim)[1] < 1.2) and bot.ok(sim, "web", sim.me):
		bot.do(sim, "web")
	elif health < 0.4 and bot.ok(sim, "tug", low) and low != sim.me:
		bot.do(sim, "tug", low)
	elif low not in all and health < 0.9 and all.size() < 5:
		bot.do(sim, "knot", low)
	elif tank.alive and tank not in all:
		bot.do(sim, "knot", tank)
	elif health < (0.78 if good else 0.6) and bot.still(sim):
		bot.do(sim, "stitch", low)
	elif bot.still(sim):
		bot.do(sim, "needle")
	elif health < 0.8:
		bot.do(sim, "knot", low)
