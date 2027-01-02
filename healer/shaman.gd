extends "res://healer.gd"
## The Restoration Shaman: heals that jump between friends, and totems that work alone.

const NAME := "Restoration Shaman"
const ABOUT := "Chain Heal jumps from friend to friend. Totems heal by themselves while you do the rest."
const STRENGTH := 0.99  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const REACH := 240.0
const GOOD := "damage to everyone, friends who stand together"
const BAD := "one friend who is hit hard"
## How this class deals with purple magic.
const CURE := "Cleansing Totem (Q) removes one effect every 2.5 s by itself. Put it down early."
const TIPS := [
	["1.  Put down a Healing Stream Totem (3) whenever it is ready.", "2.  Riptide (1) on someone hurt, then Chain Heal (4) on the same friend: it is stronger there.", "Chain Heal jumps to the nearest friends, so start with one who stands close to others."],
	["New: Stone Totem (R) takes half of every hit. Put it down when a Smash is coming.", "New: Lightning Bolt (E) in quiet moments brings back mana."],
	["New: Healing Rain (5) heals everyone who stands in it. Good on the tank and the fighter next to them.", "New: Healing Tide (F) is a totem that heals everyone. Put it down right after Toll.", "New: Ancestral Winds (T), then Chain Heal (4): instant, and for everyone."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Stone Totem (R) takes half of it.",
	all = "Watch the list on the right. Cast Chain Heal (4) right after it, or Healing Tide (F).",
	last = "It gets worse every ring. Save Healing Tide (F) and mana for the last 30%.",
	bolt = "Riptide (1) is instant and makes up for it.",
	other = "Keep a totem (3) down and Riptide (1) on the tank, and use Healing Surge (2) in an emergency.",
}
const ANSWER := {heavy = ["stone", "surge"], all = ["swift", "chain"]}
const WHY := {
	bolt = "Lightning Bolt: hurts the enemy and brings back mana",
	swift = "Ancestral Winds: the next Chain Heal is instant and reaches everyone",
	riptide = "Riptide on %s: heals, and makes the next Chain Heal there stronger",
	surge = "Healing Surge on %s: low health, heal now",
	stream = "Healing Stream Totem: heals by itself",
	chain = "Chain Heal on %s: several friends are hurt",
	rain = "Healing Rain under %s: heals everyone who stands in it",
	spirit = "Cleansing Totem: removes purple effects by itself",
	stone = "Stone Totem: a heavy hit is coming",
	tide = "Healing Tide: everyone is hurt",
}
const SPELLS := [
	{id = "riptide", name = "Riptide", key = KEY_1, on = "friend", cast = 0.0, mana = 20, cd = 5.0,
		text = "Heals {130}, and {264} more over 12 s. Chain Heal on this friend is 30% stronger."},
	{id = "surge", name = "Healing Surge", key = KEY_2, on = "friend", cast = 1.3, mana = 38, cd = 0.0,
		text = "Heals {230}. While one of your totems stands, it also heals the next weakest friend for {110}."},
	{id = "stream", name = "Healing Stream Totem", key = KEY_3, on = "self", cast = 0.0, mana = 18, cd = 16.0,
		text = "A totem for 12 s. Every 1.5 s it heals the friend with the lowest health for {80}."},
	{id = "chain", name = "Chain Heal", key = KEY_4, on = "friend", cast = 1.6, mana = 42, cd = 0.0,
		text = "Heals {300} and jumps to the three nearest friends, 15% weaker each time."},
	{id = "rain", name = "Healing Rain", key = KEY_5, since = 2, on = "friend", cast = 1.3, mana = 40, cd = 12.0,
		text = "Rain for 10 s where the friend stands now. Heals everyone inside for {42} a second."},
	{id = "spirit", name = "Cleansing Totem", key = KEY_Q, on = "self", cast = 0.0, cures = true, mana = 22, cd = 12.0,
		text = "A totem for 10 s. Every 2.5 s it removes one purple effect from the party, the worst first."},
	{id = "bolt", name = "Lightning Bolt", key = KEY_E, since = 1, on = "foe", cast = 1.2, mana = 0, cd = 0.0,
		text = "90 damage, and it jumps to three more enemies for 130 each. Brings back 12 mana."},
	{id = "stone", name = "Stone Totem", key = KEY_R, since = 1, on = "self", cast = 0.0, mana = 10, cd = 45.0, off_gcd = true,
		text = "A totem for 12 s that takes half of every hit on anyone, until it has taken {750}."},
	{id = "tide", name = "Healing Tide Totem", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 20, cd = 70.0,
		text = "A totem for 10 s. Every 2 s it heals the whole party for {150}."},
	{id = "swift", name = "Ancestral Winds", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 0, cd = 35.0, off_gcd = true,
		text = "Your next Chain Heal is instant, reaches everyone at any distance, and does not get weaker."},
]


static func start(sim) -> void:
	sim.own = {totems = [], swift = false}


## Totems and rain. main.gd draws them.
static func tick(sim, dt: float) -> void:
	for t in sim.own.totems:
		t.left -= dt
		t.tick -= dt
		if t.tick > 0:
			continue
		t.tick += t.every
		match t.id:
			"stream":
				var low = sim.lowest()
				sim.heal(low, 80.0, "Healing Stream")
				var next = sim.lowest(low)
				if sim.wears(2) and next:
					sim.heal(next, 80.0, "Healing Stream")
			"tide":
				sim.heal_all(150.0, "Healing Tide")
			"spirit":
				var worst = null
				for p in sim.party:
					if p.alive and p.magic and sim.clear(p) and (worst == null or p.magic.damage > worst.magic.damage):
						worst = p
				if worst:
					sim.events.append({t = "jump", from = t, unit = worst, id = "spirit"})
					sim.clean(worst)
				else:
					t.tick = 0.3   # Ready for the next one.
			"rain":
				for p in sim.party:
					if p.pos.distance_to(t.pos) < t.r:
						sim.heal(p, 42.0, "Healing Rain")
	sim.own.totems = sim.own.totems.filter(func(t): return t.left > 0)


static func cure(sim, _u) -> Dictionary:
	for t in sim.own.totems:
		if t.id == "spirit":
			return {id = "", left = maxf(0, t.tick), say = "your totem removes it"}
	return {id = "spirit", left = sim.cds.spirit}


static func effect(sim, id: String, u) -> void:
	match id:
		"riptide":
			sim.heal(u, 130.0, "Riptide")
			sim.hot(u, id, "Riptide", 12.0, 22.0)
		"surge":
			sim.heal(u, 230.0, "Healing Surge")
			var next = sim.lowest(u)
			if sim.own.totems and next:
				sim.heal(next, 110.0, "Healing Surge")
				sim.events.append({t = "jump", from = sim.own.totems[0], unit = next, id = id})
		"stream":
			_put(sim, id, sim.me.pos + Vector2(-34, 20), 12.0, 1.5)
		"tide":
			_put(sim, id, sim.me.pos + Vector2(34, 20), 10.0, 2.0)
		"rain":
			_put(sim, id, u.pos, 10.0, 1.0, 125.0)
		"chain":
			var amount := 300.0 * (1.3 if u.hots.has("riptide") else 1.0)
			var done := []
			var at = u
			while at and done.size() < (5 if sim.own.swift else 4):
				sim.heal(at, amount, "Chain Heal")
				done.append(at)
				amount *= 1.05 if sim.wears(3) else 1.0 if sim.own.swift else 0.85
				var next = null
				for p in sim.party:
					if p.alive and p not in done and (sim.own.swift or p.pos.distance_to(at.pos) < REACH):
						if next == null or p.pos.distance_to(at.pos) < next.pos.distance_to(at.pos):
							next = p
				if next:
					sim.events.append({t = "jump", from = at, unit = next, id = id})
				at = next
			sim.own.swift = false
			if sim.relic == "stormcaller":
				for t in sim.own.totems:
					if t.id not in ["stone", "spirit"]:
						t.tick = 0.0
		"spirit":
			_put(sim, id, sim.me.pos + Vector2(0, 34), 10.0, 2.5)
			sim.own.totems[-1].tick = 0.3
		"stone":
			_put(sim, id, sim.me.pos + Vector2(70, -10), 12.0, 1.0)
			sim.own.totems[-1].wall = 750.0 * sim.strength
		"bolt":
			sim.my_damage(u, 90.0)
			var next: Array = sim.foes.filter(func(f): return f.alive and f != u)
			next.sort_custom(func(a, b): return a.pos.distance_to(u.pos) < b.pos.distance_to(u.pos))
			var from = u
			for f in next.slice(0, 3):
				sim.events.append({t = "jump", from = from, unit = f, id = id})
				sim.my_damage(f, 130.0)
				from = f
			sim.mana = minf(sim.MANA, sim.mana + 12)
		"swift":
			sim.own.swift = true


static func cast_time(sim, s: Dictionary) -> float:
	return 0.0 if s.id == "chain" and sim.own.swift else s.cast


static func incoming(sim, _u, amount: float) -> float:
	for t in sim.own.totems:
		if t.id == "stone" and t.wall > 0:
			var took: float = minf(amount * 0.5, t.wall)
			t.wall -= took
			if t.wall <= 0:
				t.left = 0.0
			return amount - took
	return amount


static func _put(sim, id: String, at: Vector2, seconds: float, every: float, r := 0.0) -> void:
	sim.own.totems = sim.own.totems.filter(func(t): return t.id != id)
	sim.own.totems.append({id = id, pos = at, left = seconds, total = seconds, tick = every, every = every, r = r})


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	if good and bot.coming(sim)[0] and bot.ok(sim, "stone", sim.me):
		bot.do(sim, "stone")
	if bot.hurt(sim, 0.65) >= 4 and sim.mana > 60 and bot.ok(sim, "swift", sim.me):
		bot.do(sim, "swift")
	if sim.own.swift:
		bot.do(sim, "chain", low)
		return
	if bot.hurt(sim, 0.6 if good else 0.45) >= 3 and bot.ok(sim, "tide", sim.me):
		bot.do(sim, "tide")
	elif health < 0.55 and bot.ok(sim, "riptide", low):
		bot.do(sim, "riptide", low)
	elif health < 0.4 and bot.still(sim):
		bot.do(sim, "surge", low)
	elif health < 0.95 and bot.ok(sim, "stream", sim.me):
		bot.do(sim, "stream")
	elif bot.hurt(sim, 0.8 if good else 0.65) >= 3 and bot.still(sim):
		bot.do(sim, "chain", low)
	elif good and health > 0.75 and bot.still(sim) and sim.foes.filter(func(f): return f.alive).size() >= 4:
		bot.do(sim, "bolt")
	elif good and bot.hurt(sim, 0.9) >= 2 and tank.alive and bot.ok(sim, "rain", tank):
		bot.do(sim, "rain", tank)
	elif tank.alive and not tank.hots.has("riptide") and tank.hp < tank.max_hp * 0.95 and bot.ok(sim, "riptide", tank):
		bot.do(sim, "riptide", tank)
	elif health < (0.7 if good else 0.6) and bot.still(sim):
		bot.do(sim, "surge", low)
	elif health < 0.8 and bot.ok(sim, "riptide", low):
		bot.do(sim, "riptide", low)
	elif bot.still(sim):
		bot.do(sim, "bolt")
