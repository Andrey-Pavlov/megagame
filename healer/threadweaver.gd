extends "res://healer.gd"
## The Threadweaver: threads run from you to your friends. Where you stand decides how well they heal.

const NAME := "Threadweaver"
const ABOUT := "Threads run from you to your friends. Pull them tight to heal more, and through the enemy to cut it."
const STRENGTH := 1.24  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const MOST := 3
const SLACK := 110.0   ## A thread this short does almost nothing.
const SNAP := 400.0    ## A thread this long breaks.
const SAW := 34.0      ## Damage a second of one tight thread that runs through an enemy.
const GOOD := "steady damage on one to three friends"
const BAD := "it can't remove magic, fights with much walking"
## How this class deals with purple magic.
const CURE := "You can't remove it. Tie whoever has it (1) and stand far away: a tight thread outheals it."
const TIPS := [
	["1.  Knot (1) ties a friend to you. Three can be tied. Every thread heals its friend once a second.", "2.  Walk away from them (W A S D): a tight thread heals five times as much. Past the white ring it snaps!", "3.  A thread that runs through an enemy cuts it, the tighter the deeper. So stand on the other side of it."],
	["New: Silk (4): for 8 s all threads are tight and can't snap.", "New: Lifeline (R) shares the tank's damage between everyone. Use it when a Smash is coming."],
	["New: Web (5) ties the whole party for 10 s. Cast it just before or after Toll.", "New: Cut (F) turns every thread into one heal, huge when it is tight."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Lifeline (R) shares it between everyone.",
	all = "Web (5) right after it, then Silk (4) makes every thread tight.",
	last = "It gets worse every ring. Save Web (5), Silk (4) and Cut (F) for the last 30%.",
	bolt = "Stitch (2) heals most on a tight thread, so stand far away from whoever is tied.",
	other = "Keep the tank tied (1), and stand so far away that the white ring just holds them.",
}
const ANSWER := {heavy = ["lifeline"], all = ["web", "silk"]}
const WHY := {
	knot = "Knot %s: a thread heals them all the time",
	stitch = "Stitch %s: stronger on a tight thread",
	tug = "Tug %s: pull them in, out of danger",
	needle = "Needle: hurts the enemy and mends everyone who is tied",
	web = "Web: ties the whole party",
	silk = "Silk: several friends are hurt, make all threads tight",
	lifeline = "Lifeline for %s: a heavy hit is coming",
	cut = "Cut: every thread becomes a huge heal",
}
const SPELLS := [
	{id = "knot", name = "Knot", key = KEY_1, on = "friend", cast = 0.0, mana = 16, cd = 0.0,
		text = "Heals {110} and ties this friend to you, three friends at most. The thread heals them for {13} a second, and up to {65} when you stand far away.\nEnemies that the thread runs through take damage."},
	{id = "stitch", name = "Stitch", key = KEY_2, on = "friend", cast = 1.3, mana = 30, cd = 0.0,
		text = "Heals {250}, and up to {450} along a tight thread."},
	{id = "tug", name = "Tug", key = KEY_3, on = "friend", cast = 0.0, mana = 12, cd = 7.0,
		text = "Pulls a friend next to you and heals {170}, up to {380} along a tight thread. Gets them out of a red circle."},
	{id = "silk", name = "Silk", key = KEY_4, since = 1, on = "self", cast = 0.0, mana = 14, cd = 24.0, off_gcd = true,
		text = "For 8 s all threads count as tight, wherever you stand, and can't snap."},
	{id = "web", name = "Web", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 36, cd = 20.0,
		text = "Heals the whole party for {210}. For 10 s everyone is tied, and no thread can snap."},
	{id = "needle", name = "Needle", key = KEY_E, on = "foe", cast = 1.2, mana = 3, cd = 0.0,
		text = "80 damage. Every needle that is already in the same enemy adds 20, up to 200. All your threads heal once at once."},
	{id = "lifeline", name = "Lifeline", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 40.0, off_gcd = true,
		text = "For 8 s, 60% of the friend's damage is shared out between everyone who is alive."},
	{id = "cut", name = "Cut", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 60.0,
		text = "Cuts all threads. Each heals its friend for {260}, up to {560} when it was tight."},
]


static func start(sim) -> void:
	sim.own = {pins = 0, pinned = null, tied = [], web = 0.0, silk = 0.0, line = null, line_t = 0.0, tick = 1.0, spot = Vector2.INF, look = 0.0}


static func blocked(sim, id: String, u) -> String:
	if id == "knot" and u == sim.me:
		return "You hold the threads yourself"
	return "Nobody is tied" if id in ["silk", "cut"] and tied(sim).is_empty() else ""


static func tied(sim) -> Array:
	return sim.party.filter(func(p): return p.alive and p != sim.me and (sim.own.web > 0 or p in sim.own.tied))


## How tight the thread to this friend is, from 0 to 1.
static func tight(sim, u) -> float:
	if u not in tied(sim):
		return 0.0
	return 1.0 if sim.own.silk > 0 else clampf((sim.me.pos.distance_to(u.pos) - SLACK) / (SNAP - 40 - SLACK), 0, 1)


static func tick(sim, dt: float) -> void:
	var own: Dictionary = sim.own
	own.web -= dt
	own.silk -= dt
	own.line_t -= dt
	own.look -= dt
	own.tick -= dt
	own.tied = own.tied.filter(func(p): return p.alive)
	if own.web <= 0 and own.silk <= 0:
		for p in own.tied.duplicate():
			if sim.me.pos.distance_to(p.pos) > SNAP:
				own.tied.erase(p)
				sim.events.append({t = "no", text = "The thread to %s snapped" % p.name})
	if own.tick <= 0:
		own.tick += 1.0
		_pull(sim)


## Every thread heals once.
static func _pull(sim) -> void:
	var more := 1.5 if sim.wears(3) and (sim.own.web > 0 or sim.own.silk > 0) else 1.0
	var all := tied(sim)
	for f in sim.foes:
		var cuts := 0.0
		for p in all:
			if f.alive and sim.me.alive and crosses(sim.me.pos, p.pos, f):
				cuts += tight(sim, p)
		if cuts > 0.1:
			sim.my_damage(f, SAW * cuts)
	for p in all:
		sim.heal(p, lerpf(13.0, 65.0, tight(sim, p)) * more, "Threads")
	if all and sim.me.alive:
		# You feel every thread a little.
		sim.heal(sim.me, 10.0 * all.size(), "Threads")


static func crosses(from: Vector2, to: Vector2, foe) -> bool:
	return Geometry2D.get_closest_point_to_segment(foe.pos, from, to).distance_to(foe.pos) < foe.radius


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
			if sim.own.tied.size() > (4 if sim.relic == "spider_heart" else MOST):
				sim.own.tied.pop_front()
			sim.heal(u, 110.0, "Knot")
		"stitch":
			sim.heal(u, lerpf(250.0, 450.0, tight(sim, u)), "Stitch")
			if sim.wears(2):
				_pull(sim)
		"tug":
			var much := lerpf(170.0, 380.0, tight(sim, u))
			sim.events.append({t = "jump", from = sim.me, unit = u, id = id})
			if u != sim.me:
				sim.move(u, sim.me.pos + Vector2(36, 14))
			sim.heal(u, much, "Tug")
		"needle":
			# Needles stay in the same enemy.
			sim.own.pins = mini(6, sim.own.pins + 1) if sim.own.pinned == u else 0
			sim.own.pinned = u
			sim.my_damage(u, 80.0 + 20.0 * sim.own.pins)
			_pull(sim)
		"web":
			sim.own.web = 10.0
			for p in sim.party:
				sim.events.append({t = "jump", from = sim.me, unit = p, id = id})
				sim.heal(p, 210.0, "Web")
		"silk":
			sim.own.silk = 8.0
		"lifeline":
			sim.own.line = u
			sim.own.line_t = 8.0
		"cut":
			for p in tied(sim):
				sim.heal(p, lerpf(260.0, 560.0, tight(sim, p)), "Cut")
			sim.own.tied = []
			sim.own.web = 0.0


static func marks(sim, u) -> Array:
	return [{id = "knot", part = maxf(0.2, tight(sim, u))}] if u in tied(sim) else []


## The best place: as far from everyone who is tied as the threads allow, and out of the circles.
static func spot(sim) -> Vector2:
	var own: Dictionary = sim.own
	if own.silk > 0 or own.tied.is_empty():
		return Vector2.INF
	if own.look > 0:
		return own.spot
	own.look = 1.0
	var best := -1.0
	for x in 8:
		for y in 5:
			var p := Vector2(90 + x * 155, 105 + y * 80)
			if sim.zones.any(func(z): return p.distance_to(z.pos) < z.r + 30):
				continue
			var good: float = -p.distance_to(sim.me.pos) / 700.0
			for u in own.tied:
				var far: float = p.distance_to(u.pos)
				var k := (far - SLACK) / (SNAP - 40 - SLACK)
				good += k if far < SNAP - 35 else -1.5
				if far < SNAP - 35 and sim.foes.any(func(f): return f.alive and crosses(p, u.pos, f)):
					good += 0.35 * maxf(0, k)
			if good > best:
				best = good
				own.spot = p
	return own.spot if best > 0 else Vector2.INF


static func stand(sim) -> String:
	if sim.own.web > 0 or sim.own.silk > 0:
		return ""
	var sum := 0.0
	for p in sim.own.tied:
		if sim.me.pos.distance_to(p.pos) > SNAP - 25:
			return "Step back towards %s: the thread is about to snap!" % p.name
		sum += tight(sim, p)
	if sim.own.tied.size() >= 2 and sum / sim.own.tied.size() < 0.4:
		return "Walk away from your friends: the threads are slack"
	return ""


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var most := 4 if sim.relic == "spider_heart" else 3
	guard_tank(sim, bot, tank, "lifeline")
	var all := tied(sim)
	if all.size() >= 2 and bot.hurt(sim, 0.7) >= 2 and bot.ok(sim, "silk", sim.me):
		bot.do(sim, "silk")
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
	elif health < 0.45 and bot.still(sim):
		bot.do(sim, "stitch", low)
	elif tank.alive and tank not in all:
		bot.do(sim, "knot", tank)
	elif low not in all and low != sim.me and health < 0.9 and (all.size() < most or health < 0.6):
		bot.do(sim, "knot", low)
	elif health < (0.78 if good else 0.6) and bot.still(sim):
		bot.do(sim, "stitch", low)
	elif good and all.size() < most:
		for p in sim.party:
			if p.alive and p != sim.me and p not in all:
				bot.do(sim, "knot", p)
				return
	elif bot.still(sim):
		bot.do(sim, "needle")
