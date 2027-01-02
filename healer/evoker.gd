extends "res://healer.gd"
## The Preservation Evoker: breath that grows while you hold it, and echoes that repeat heals.

const NAME := "Preservation Evoker"
const ABOUT := "Put Echoes on friends, and your next heal reaches them too. Hold your breath longer for a bigger heal."
const STRENGTH := 1.28  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const ECHO := 0.7
const GOOD := "big waves of damage on everyone"
const BAD := "groups, and steady damage on one friend"
## How this class deals with purple magic.
const CURE := "Cauterize (Q) burns it away and heals. The stronger it has grown, the bigger the heal."
const TIPS := [
	["1.  Echo (4) on a friend or two. Your next Living Flame (2) or Reversion (1) on someone else also heals them.", "2.  Dream Breath (3): press once to breathe in, press again to let go. Three stages, the longer the stronger.", "Living Flame (2) hurts an enemy when you don't point at a friend."],
	["New: Time Dilation (R) spreads the damage of a heavy hit over 10 s. Use it when a Smash is coming.", "New: Verdant Embrace (E): fly to a friend and heal them."],
	["New: Emerald Blossom (5) opens after 2 s and heals everyone. Plant it while Toll is coming.", "New: Dream Flight (F) heals everyone and puts an Echo on all. Follow it with Living Flame (2)."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Time Dilation (R) spreads it over 10 s.",
	all = "Watch the list on the right. Plant Emerald Blossom (5) just before it, then Dream Breath (3).",
	last = "It gets worse every ring. Save Dream Flight (F) and Dream Breath (3) for the last 30%.",
	bolt = "An Echo (4) on friends who are often hit makes your heals reach them too.",
	other = "Keep Reversion (1) on the tank, and use Living Flame (2) in an emergency.",
}
const ANSWER := {heavy = ["dilation", "embrace"], all = ["blossom", "breath"]}
const WHY := {
	reversion = "Reversion on %s: heals over time",
	flame = "Living Flame on %s: everyone with an Echo is healed along",
	breath = "Dream Breath: hold it, and press again in the third stage",
	echo = "Echo on %s: your next heal on someone else reaches them too",
	blossom = "Emerald Blossom: opens after 2 s, for everyone",
	natural = "Cauterize %s: burns the purple effect away and heals",
	dilation = "Time Dilation on %s: a heavy hit is coming",
	embrace = "Verdant Embrace: fly to %s and heal them",
	flight = "Dream Flight: heals everyone and puts Echoes on all",
}
const SPELLS := [
	{id = "reversion", name = "Reversion", key = KEY_1, on = "friend", cast = 0.0, mana = 18, cd = 0.0,
		text = "Heals {288} over 12 s. Instant."},
	{id = "flame", name = "Living Flame", key = KEY_2, on = "both", cast = 1.3, mana = 23, cd = 0.0,
		text = "Heals {260} when you point at a friend, otherwise 130 damage, and it gives back its mana."},
	{id = "breath", name = "Dream Breath", key = KEY_3, on = "self", cast = 2.4, mana = 28, cd = 14.0, hold = true,
		text = "Press once to breathe in, and again to breathe out. Heals the whole party for {90}, {220} or {370}: the longer you wait, the more."},
	{id = "echo", name = "Echo", key = KEY_4, on = "friend", cast = 0.0, mana = 10, cd = 0.0,
		text = "Marks this friend. Your next Living Flame or Reversion on someone else also heals them, at 70%."},
	{id = "blossom", name = "Emerald Blossom", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 28, cd = 11.0,
		text = "A flower that opens after 2 s and heals the whole party for {280}."},
	{id = "natural", name = "Cauterize", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 16, cd = 7.0,
		text = "Burns a purple effect away and heals for six times its damage per second. The effect gets worse with time, so this heals more if you wait."},
	{id = "embrace", name = "Verdant Embrace", key = KEY_E, since = 1, on = "friend", cast = 0.0, mana = 20, cd = 14.0,
		text = "You fly to the friend and heal them for {330}. Leaves an Echo on both of you. Also gets you out of a red circle."},
	{id = "dilation", name = "Time Dilation", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true,
		text = "For 8 s, this friend takes only 35% of each hit at once. The rest follows bit by bit over the next 10 s, so you have time to heal it."},
	{id = "flight", name = "Dream Flight", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 30, cd = 60.0,
		text = "Heals the whole party for {220} and puts an Echo on everyone. Your next heal then reaches all of them."},
]


static func start(sim) -> void:
	sim.own = {echo = [], stage = 1, flowers = [], later = null, later_t = 0.0, debts = []}


static func cast_time(sim, s: Dictionary) -> float:
	return s.cast * (0.75 if s.id == "breath" and sim.wears(2) else 1.0)


static func blocked(sim, id: String, u) -> String:
	return "Already has an Echo" if id == "echo" and u in sim.own.echo else ""


static func incoming(sim, u, amount: float) -> float:
	if u == sim.own.later and sim.own.later_t > 0:
		sim.own.debts.append({unit = u, each = amount * 0.065, times = 10, tick = 1.0})
		return amount * 0.35
	return amount


static func tick(sim, dt: float) -> void:
	sim.own.later_t -= dt
	for d in sim.own.debts:
		d.tick -= dt
		if d.tick <= 0 and d.unit.alive:
			d.tick += 1.0
			d.times -= 1
			sim.lose(d.unit, d.each, "Delayed damage")
	sim.own.debts = sim.own.debts.filter(func(d): return d.times > 0 and d.unit.alive)
	for i in range(sim.own.flowers.size() - 1, -1, -1):
		sim.own.flowers[i] -= dt
		if sim.own.flowers[i] <= 0:
			sim.own.flowers.remove_at(i)
			sim.heal_all(280.0, "Emerald Blossom")
			sim.events.append({t = "spell", id = "blossom", unit = sim.me})


static func effect(sim, id: String, u) -> void:
	match id:
		"reversion":
			sim.hot(u, id, "Reversion", 12.0, 24.0)
			for p in _echoes(sim, u):
				sim.hot(p, id, "Reversion", 12.0, 24.0 * ECHO)
		"flame":
			if u.friend:
				sim.heal(u, 260.0, "Living Flame")
				for p in _echoes(sim, u):
					sim.heal(p, 260.0 * ECHO, "Echo")
			else:
				sim.my_damage(u, 130.0)
				sim.mana = minf(sim.MANA, sim.mana + sim.spell(id).mana)
		"breath":
			sim.heal_all([90.0, 220.0, 370.0][sim.own.stage - 1], "Dream Breath")
			if sim.wears(3) and sim.own.stage == 3:
				var weak: Array = sim.party.filter(func(p): return p.alive and p not in sim.own.echo)
				weak.sort_custom(func(a, b): return a.hp / a.max_hp < b.hp / b.max_hp)
				sim.own.echo.append_array(weak.slice(0, 2))
		"echo":
			sim.own.echo.append(u)
		"blossom":
			sim.own.flowers.append(2.0)
		"natural":
			var burn: float = u.magic.damage * 6.0
			sim.clean(u)
			sim.heal(u, burn, "Cauterize")
		"dilation":
			sim.own.later = u
			sim.own.later_t = 8.0
		"embrace":
			sim.move(sim.me, u.pos + Vector2(-34, 12) if u != sim.me else u.pos)
			sim.heal(u, 330.0, "Verdant Embrace")
			for p in [u, sim.me]:
				if p not in sim.own.echo:
					sim.own.echo.append(p)
		"flight":
			sim.heal_all(220.0, "Dream Flight")
			sim.own.echo = sim.party.filter(func(p): return p.alive)


static func _echoes(sim, u) -> Array:
	var list: Array = sim.own.echo.filter(func(p): return p != u and p.alive)
	var stay := []
	if sim.relic == "endless_echo":
		# The first use only wears it out.
		stay = list.filter(func(p): return p not in sim.own.get("worn", []))
		sim.own.worn = stay
	sim.own.echo = sim.own.echo.filter(func(p): return p == u) + stay
	for p in list:
		sim.events.append({t = "jump", from = u, unit = p, id = "echo"})
	return list


static func marks(sim, u) -> Array:
	var list := [{id = "echo", part = 1.0}] if u in sim.own.echo else []
	if u == sim.own.later and sim.own.later_t > 0:
		list.append({id = "dilation", part = sim.own.later_t / 8.0})
	return list


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "dilation")
	if bot.hurt(sim, 0.65 if good else 0.5) >= 3 and bot.ok(sim, "flight", sim.me):
		bot.do(sim, "flight")
	elif health < 0.5 and bot.ok(sim, "embrace", low) and (not sim.zones.any(func(z): return low.pos.distance_to(z.pos) < z.r + 40)):
		bot.do(sim, "embrace", low)
	elif sim.own.echo.size() >= 3 and bot.still(sim) and health < 0.85:
		bot.do(sim, "flame", low)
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
	elif bot.still(sim):
		bot.do(sim, "flame")
