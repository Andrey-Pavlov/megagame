extends "res://healer.gd"
## The Holy Priest: small heals bring the big Holy Words back sooner.

const NAME := "Holy Priest"
const ABOUT := "Two huge Holy Words with long waits. Every normal heal you cast brings one back sooner."
const STRENGTH := 0.94  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const GOOD := "damage to everyone at once"
const BAD := "one friend who is hit again and again"
## How this class deals with purple magic.
const CURE := "Mass Dispel (Q) removes it from everyone at once, but takes a second to cast."
const TIPS := [
	["1.  Prayer of Mending (3) waits on a friend, heals when they are hit, and jumps on. Keep it going.", "2.  Serenity (1) is your huge heal. Every Flash Heal (2) brings it back 5 s sooner.", "Prayer of Healing (4) heals everyone a little. Holy Fire (E) is for quiet moments."],
	["New: Guardian Spirit (R) halves damage, and saves a friend who would die.", "New: Lightwell (T). Put it down early, friends use it by themselves."],
	["New: Sanctify (5) is the huge heal for everyone. Prayer of Healing (4) brings it back sooner.", "New: Divine Hymn (F) heals everyone for 4 s. Stand still for it."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Guardian Spirit (R) halves it and prevents one death.",
	all = "Watch the list on the right. Keep Sanctify (5) ready and cast it right after.",
	last = "It gets worse every ring. Save Divine Hymn (F) and Sanctify (5) for the last 30%.",
	bolt = "Prayer of Mending (3) heals such hits by itself.",
	other = "Keep Prayer of Mending (3) going, and use Serenity (1) in an emergency.",
}
const ANSWER := {heavy = ["guardian", "serenity"], all = ["sanctify", "prayer"]}
const WHY := {
	well = "Lightwell: friends drink from it by themselves",
	holyfire = "Holy Fire: nobody needs you, so bring your Holy Words back sooner",
	serenity = "Serenity on %s: a huge heal at once",
	hflash = "Flash Heal on %s: and Serenity is back sooner",
	mending = "Prayer of Mending on %s: heals when they are hit, then jumps",
	prayer = "Prayer of Healing: several friends are hurt",
	sanctify = "Sanctify: a huge heal for everyone",
	hpurify = "Mass Dispel: removes purple effects from everyone",
	guardian = "Guardian Spirit on %s: a heavy hit is coming",
	hymn = "Divine Hymn: everyone is low, stand still",
}
const SPELLS := [
	{id = "serenity", name = "Holy Word: Serenity", key = KEY_1, on = "friend", cast = 0.0, mana = 20, cd = 22.0,
		text = "Heals {480} at once. Every Flash Heal brings it back 5 s sooner."},
	{id = "hflash", name = "Flash Heal", key = KEY_2, on = "friend", cast = 1.3, mana = 32, cd = 0.0,
		text = "Heals {270}. Serenity is back 5 s sooner."},
	{id = "mending", name = "Prayer of Mending", key = KEY_3, on = "friend", cast = 0.0, mana = 18, cd = 8.0,
		text = "Waits on a friend. The next hit on them heals {170}, then it jumps to another friend. Five times."},
	{id = "prayer", name = "Prayer of Healing", key = KEY_4, on = "self", cast = 1.6, mana = 46, cd = 0.0,
		text = "Heals the whole party for {190}. Sanctify is back 6 s sooner."},
	{id = "sanctify", name = "Holy Word: Sanctify", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 30, cd = 30.0,
		text = "Heals the whole party for {350} at once. Every Prayer of Healing brings it back 6 s sooner."},
	{id = "hpurify", name = "Mass Dispel", key = KEY_Q, on = "self", cast = 1.0, cures = true, mana = 24, cd = 9.0,
		text = "Removes purple effects from the whole party at once."},
	{id = "holyfire", name = "Holy Fire", key = KEY_E, on = "foe", cast = 1.3, mana = 0, cd = 0.0,
		text = "90 damage. Both Holy Words are back 2 s sooner."},
	{id = "well", name = "Lightwell", key = KEY_T, since = 1, on = "self", cast = 0.0, mana = 34, cd = 30.0,
		text = "A well with 8 portions. Friends below 75% health drink from it by themselves, one each second, and get {130}."},
	{id = "guardian", name = "Guardian Spirit", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 50.0, off_gcd = true, guards = true,
		text = "For 8 s the friend takes half damage. If they would die, they get 40% health instead."},
	{id = "hymn", name = "Divine Hymn", key = KEY_F, since = 2, on = "self", cast = 4.0, mana = 40, cd = 75.0, channel = 5,
		text = "Five waves for the whole party that swell from {60} to {260}. Stand still for 4 s: the last ones are worth the most."},
]


static func start(sim) -> void:
	sim.own = {on = null, jumps = 0, angel = null, totems = [], word = false}


static func blocked(sim, id: String, _u) -> String:
	if id == "hpurify" and not sim.party.any(func(p): return p.alive and p.magic and sim.clear(p)):
		return "Nothing to remove"
	return ""


static func cast_time(sim, s: Dictionary) -> float:
	return 0.0 if s.id in ["hflash", "prayer"] and sim.own.word else s.cast


## After Flash Heal and Prayer of Healing, for the set.
static func _both(sim) -> void:
	sim.own.word = false
	if sim.wears(2):
		sim.sooner("serenity", 2.0)
		sim.sooner("sanctify", 2.0)


static func effect(sim, id: String, u) -> void:
	match id:
		"well":
			sim.own.totems = [{id = id, pos = sim.me.pos + Vector2(40, 10), left = 8.0, total = 8.0, tick = 1.0, every = 1.0, r = 0.0}]
		"holyfire":
			sim.my_damage(u, 90.0)
			sim.sooner("serenity", 2.0)
			sim.sooner("sanctify", 2.0)
		"serenity":
			sim.heal(u, 480.0, "Serenity")
			sim.own.word = sim.wears(3)
			if sim.relic == "echoing_word":
				var others: Array = sim.party.filter(func(p): return p.alive and p != u)
				others.sort_custom(func(a, b): return a.hp / a.max_hp < b.hp / b.max_hp)
				for p in others.slice(0, 2):
					sim.heal(p, 250.0, "Echoing Word")
					sim.events.append({t = "jump", from = u, unit = p, id = id})
		"hflash":
			sim.heal(u, 270.0, "Flash Heal")
			sim.sooner("serenity", 5.0)
			_both(sim)
		"mending":
			sim.own.on = u
			sim.own.jumps = 5
		"prayer":
			sim.heal_all(190.0, "Prayer of Healing")
			sim.sooner("sanctify", 6.0)
			_both(sim)
		"sanctify":
			sim.heal_all(350.0, "Sanctify")
			sim.own.word = sim.wears(3)
		"hpurify":
			for p in sim.party:
				sim.wash(p)
		"guardian":
			sim.guard(u, 8.0, 0.5)
			sim.own.angel = u
		"hymn":
			# Starts softly and swells.
			sim.own.verse = 0 if sim.fight_time - sim.own.get("sung", -9.0) > 1.5 else sim.own.verse + 1
			sim.own.sung = sim.fight_time
			sim.heal_all([60.0, 95.0, 135.0, 185.0, 260.0][mini(4, sim.own.verse)], "Divine Hymn")


static func tick(sim, dt: float) -> void:
	for t in sim.own.totems:
		t.tick -= dt
		if t.tick <= 0:
			t.tick += 1.0
			var low = sim.lowest()
			if low and low.hp < low.max_hp * 0.75:
				sim.heal(low, 130.0, "Lightwell")
				sim.events.append({t = "jump", from = t, unit = low, id = "well"})
				t.left -= 1.0
	sim.own.totems = sim.own.totems.filter(func(t): return t.left > 0)


static func was_hurt(sim, u) -> void:
	if u != sim.own.on or not u.alive:
		return
	sim.own.jumps -= 1
	var others: Array = sim.party.filter(func(p): return p.alive and p != u)
	others.sort_custom(func(a, b): return a.hp / a.max_hp < b.hp / b.max_hp)
	sim.own.on = others[0] if sim.own.jumps > 0 and others else null
	sim.heal(u, 170.0, "Prayer of Mending")
	if sim.own.on:
		sim.events.append({t = "jump", from = u, unit = sim.own.on, id = "mending"})


static func saves(sim, u) -> bool:
	if sim.own.angel != u or u.guard <= 0:
		return false
	sim.own.angel = null
	u.hp = u.max_hp * 0.4
	return true


static func marks(sim, u) -> Array:
	return [{id = "mending", part = sim.own.jumps / 5.0}] if sim.own.on == u else []


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	guard_tank(sim, bot, tank, "guardian")
	if sim.own.on == null and bot.ok(sim, "mending", low):
		bot.do(sim, "mending", tank if tank.alive else low)
	elif health < 0.5 and bot.ok(sim, "serenity", low):
		bot.do(sim, "serenity", low)
	elif bot.hurt(sim, 0.7 if good else 0.6) >= 3 and bot.ok(sim, "sanctify", sim.me):
		bot.do(sim, "sanctify")
	elif health < 0.9 and sim.own.totems.is_empty() and bot.ok(sim, "well", sim.me):
		bot.do(sim, "well")
	elif bot.hurt(sim, 0.55 if good else 0.4) >= 3 and bot.still(sim) and bot.ok(sim, "hymn", sim.me):
		bot.do(sim, "hymn")
	elif health < 0.45 and bot.still(sim):
		bot.do(sim, "hflash", low)
	elif bot.hurt(sim, 0.82 if good else 0.65) >= 3 and bot.still(sim):
		bot.do(sim, "prayer")
	elif health < (0.72 if good else 0.6) and bot.still(sim):
		bot.do(sim, "hflash", low)
	elif bot.still(sim) and bot.ok(sim, "holyfire", sim.foe):
		bot.do(sim, "holyfire")
