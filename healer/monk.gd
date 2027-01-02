extends "res://healer.gd"
## The Mistweaver Monk: spreads mist, heals through it, and kicks to keep it going.

const NAME := "Mistweaver Monk"
const ABOUT := "Mist wanders between friends. Heal through all of it at once, and fight up close to keep it going."
const STRENGTH := 1.05  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const GOOD := "damage to everyone, two enemies side by side"
const BAD := "one friend who is hit hard"
## How this class deals with purple magic.
const CURE := "Detox (Q) removes it from a friend, and from everyone who has your mist."
const TIPS := [
	["1.  Renewing Mist (1) whenever it is ready. It moves on by itself to friends who are hurt.", "2.  Vivify (2) heals your target, and everyone who has mist.", "3.  Next to the enemy: Rising Sun Kick (3) makes all mist last longer, Tiger Palm (E) heals whoever is lowest."],
	["New: Life Cocoon (R) absorbs a heavy hit. Use it when a Smash is coming.", "New: Thunder Tea (4), then Vivify (2): instant, free and stronger."],
	["New: Jade Wave (5) gives everyone mist. Cast it before Toll, then Vivify.", "New: Revival (F) heals everyone at once and removes all magic.", "New: Roll (T) gets you out of a red circle, or back to the enemy."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Life Cocoon (R) absorbs most of it.",
	all = "Watch the list on the right. Jade Wave (5) before it, then Vivify (2) heals everyone with mist.",
	last = "It gets worse every ring. Save Revival (F) and Jade Wave (5) for the last 30%.",
	bolt = "Mist wanders to whoever was hit. Vivify (2) does the rest.",
	other = "Keep mist (1) going and use Vivify (2) in an emergency.",
}
const ANSWER := {heavy = ["cocoon", "vivify"], all = ["wave", "revival"]}
const WHY := {
	tea = "Thunder Tea: the next Vivify is instant and stronger",
	roll = "Roll: get out of here",
	mist = "Renewing Mist on %s: keep it going on as many as you can",
	vivify = "Vivify on %s: also heals everyone with mist",
	kick = "Rising Sun Kick: all mist lasts longer",
	palm = "Tiger Palm: heals whoever is lowest",
	wave = "Jade Wave: gives everyone mist",
	detox = "Detox %s: removes the purple effect",
	cocoon = "Life Cocoon on %s: a heavy hit is coming",
	revival = "Revival: heals everyone at once",
}
const SPELLS := [
	{id = "mist", name = "Renewing Mist", key = KEY_1, on = "friend", cast = 0.0, mana = 16, cd = 6.0, charges = 2,
		text = "Heals {375} over 15 s. When the friend is healthy, it drifts to someone who is hurt. Two charges."},
	{id = "vivify", name = "Vivify", key = KEY_2, on = "friend", cast = 1.3, mana = 34, cd = 0.0,
		text = "Heals {290}, and everyone with your mist for {110}."},
	{id = "kick", name = "Rising Sun Kick", key = KEY_3, on = "foe", cast = 0.0, mana = 8, cd = 7.0, reach = 110.0,
		text = "300 damage. All your mist lasts 5 s longer. You have to stand next to the enemy."},
	{id = "tea", name = "Thunder Tea", key = KEY_4, since = 1, on = "self", cast = 0.0, mana = 0, cd = 25.0, off_gcd = true,
		text = "Your next Vivify is instant, free and 50% stronger."},
	{id = "wave", name = "Jade Wave", key = KEY_5, since = 2, on = "self", cast = 1.3, mana = 50, cd = 16.0,
		text = "Heals the whole party for {70} and gives everyone Renewing Mist for 8 s."},
	{id = "detox", name = "Detox", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 14, cd = 8.0,
		text = "Removes a purple effect from the friend, and from everyone who has your mist."},
	{id = "palm", name = "Tiger Palm", key = KEY_E, on = "foe", cast = 0.0, mana = 3, cd = 0.0, reach = 110.0,
		text = "80 damage, and heals the friend with the lowest health for {140}. Next to the enemy."},
	{id = "cocoon", name = "Life Cocoon", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 40.0, off_gcd = true,
		text = "Absorbs {650} damage within 10 s."},
	{id = "revival", name = "Revival", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 30, cd = 80.0,
		text = "Heals the whole party for {330} at once and removes every magic effect."},
	{id = "roll", name = "Roll", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 0, cd = 8.0, off_gcd = true,
		text = "Roll quickly the way you walk, or towards the enemy when you stand still."},
]


static func front() -> bool:
	return true


static func start(sim) -> void:
	sim.own = {tea = false}


static func cast_time(sim, s: Dictionary) -> float:
	return 0.0 if s.id == "vivify" and sim.own.tea else s.cast


static func tick(sim, _dt: float) -> void:
	for p in sim.party:
		if p.alive and p.hots.has("mist") and p.hp > p.max_hp * 0.97:
			var to = null
			for q in sim.party:
				if q.alive and not q.hots.has("mist") and q.hp < q.max_hp * 0.9 and (to == null or q.hp / q.max_hp < to.hp / to.max_hp):
					to = q
			if to:
				to.hots.mist = p.hots.mist
				p.hots.erase("mist")
				sim.events.append({t = "jump", from = p, unit = to, id = "mist"})


static func effect(sim, id: String, u) -> void:
	match id:
		"tea":
			sim.own.tea = true
		"roll":
			var to: Vector2 = sim.walk if sim.walk != Vector2.ZERO else (sim.foe.pos - sim.me.pos if sim.foe else Vector2.RIGHT)
			sim.move(sim.me, sim.me.pos + to.normalized() * 150)
		"mist":
			sim.hot(u, id, "Renewing Mist", 15.0, 25.0)
		"vivify":
			var strong := 1.5 if sim.own.tea else 1.0
			if sim.own.tea:
				sim.mana += sim.spell(id).mana
			sim.own.tea = false
			sim.heal(u, 290.0 * strong, "Vivify")
			for p in sim.party:
				if p != u and p.hots.has("mist"):
					sim.heal(p, 110.0 * strong, "Vivify")
		"kick":
			sim.my_damage(u, 300.0)
			if sim.wears(2):
				sim.hot_weakest("mist", "Renewing Mist", 8.0, 25.0)
			for p in sim.party:
				if p.hots.has("mist"):
					if sim.relic == "jade_serpent":
						sim.heal(p, 60.0, "Renewing Mist")
					p.hots.mist.left += 5.0
					p.hots.mist.total = maxf(p.hots.mist.total, p.hots.mist.left)
		"palm":
			sim.my_damage(u, 80.0)
			sim.heal(sim.lowest(), 140.0, "Tiger Palm")
			if sim.wears(3):
				for p in sim.party:
					if p.hots.has("mist"):
						sim.heal(p, 30.0, "Tiger Palm")
		"wave":
			sim.heal_all(70.0, "Jade Wave")
			for p in sim.party:
				if not p.hots.has("mist") or p.hots.mist.left < 8:
					sim.hot(p, "mist", "Renewing Mist", 8.0, 20.0)
		"detox":
			sim.clean(u)
			for p in sim.party:
				if p.hots.has("mist"):
					sim.wash(p)
		"cocoon":
			sim.absorb(u, 650.0, 10.0)
		"revival":
			sim.heal_all(330.0, "Revival")
			for p in sim.party:
				if p.magic:
					sim.clean(p)


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "cocoon")
	var misty: int = sim.party.filter(func(p): return p.hots.has("mist")).size()
	if health < 0.5 and bot.ok(sim, "tea", sim.me):
		bot.do(sim, "tea")
		if sim.own.tea:
			bot.do(sim, "vivify", low)
			return
	if bot.hurt(sim, 0.5 if good else 0.4) >= 3 and bot.ok(sim, "revival", sim.me):
		bot.do(sim, "revival")
	elif misty < 3 and (bot.hurt(sim, 0.8) >= 3 or good and bot.coming(sim)[1] < 2.5) and bot.still(sim) and bot.ok(sim, "wave", sim.me):
		bot.do(sim, "wave")
	elif health < 0.45 and bot.still(sim):
		bot.do(sim, "vivify", low)
	elif not low.hots.has("mist") and bot.ok(sim, "mist", low):
		bot.do(sim, "mist", low)
	elif misty > 0 and bot.ok(sim, "kick", sim.foe):
		bot.do(sim, "kick")
	elif health < (0.68 if good else 0.6) and bot.still(sim):
		bot.do(sim, "vivify", low)
	elif bot.ok(sim, "palm", sim.foe):
		bot.do(sim, "palm")
	elif health < 0.8 and bot.still(sim):
		bot.do(sim, "vivify", low)
