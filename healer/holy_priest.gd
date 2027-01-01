extends "res://healer.gd"
## The Holy Priest: small heals bring the big Holy Words back sooner.

const NAME := "Holy Priest"
const ABOUT := "Two huge Holy Words with long waits. Every normal heal you cast brings one back sooner."
const TIPS := [
	["1.  Prayer of Mending (3) waits on a friend, heals when they are hit, and jumps on. Keep it going.", "2.  Serenity (1) is your huge heal. Every Flash Heal (2) brings it back 5 s sooner.", "Prayer of Healing (4) heals everyone a little."],
	["New: Purify (Q) removes the purple effect.", "New: Guardian Spirit (R) halves damage, and saves a friend who would die."],
	["New: Sanctify (5) is the huge heal for everyone. Prayer of Healing (4) brings it back sooner.", "New: Divine Hymn (F) heals everyone for 4 s. Stand still for it."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Guardian Spirit (R) halves it and prevents one death.",
	all = "Watch the list on the right. Keep Sanctify (5) ready and cast it right after.",
	last = "It gets worse every ring. Save Divine Hymn (F) and Sanctify (5) for the last 30%.",
	bolt = "Prayer of Mending (3) heals such hits by itself.",
	other = "Keep Prayer of Mending (3) going, and use Serenity (1) in an emergency.",
}
const WHY := {
	serenity = "Serenity on %s: a huge heal at once",
	hflash = "Flash Heal on %s: and Serenity is back sooner",
	mending = "Prayer of Mending on %s: heals when they are hit, then jumps",
	prayer = "Prayer of Healing: several friends are hurt",
	sanctify = "Sanctify: a huge heal for everyone",
	hpurify = "Purify %s: removes the purple effect",
	guardian = "Guardian Spirit on %s: a heavy hit is coming",
	hymn = "Divine Hymn: everyone is low, stand still",
}
const SPELLS := [
	{id = "serenity", name = "Holy Word: Serenity", key = KEY_1, on = "friend", cast = 0.0, mana = 20, cd = 22.0,
		text = "Heals 620 at once. Every Flash Heal brings it back 5 s sooner."},
	{id = "hflash", name = "Flash Heal", key = KEY_2, on = "friend", cast = 1.3, mana = 32, cd = 0.0,
		text = "Heals 340. Serenity is back 5 s sooner."},
	{id = "mending", name = "Prayer of Mending", key = KEY_3, on = "friend", cast = 0.0, mana = 18, cd = 8.0,
		text = "Waits on a friend. The next hit on them heals 170, then it jumps to another friend. Five times."},
	{id = "prayer", name = "Prayer of Healing", key = KEY_4, on = "self", cast = 1.6, mana = 46, cd = 0.0,
		text = "Heals the whole party for 150. Sanctify is back 6 s sooner."},
	{id = "sanctify", name = "Holy Word: Sanctify", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 30, cd = 30.0,
		text = "Heals the whole party for 300 at once. Every Prayer of Healing brings it back 6 s sooner."},
	{id = "hpurify", name = "Purify", key = KEY_Q, since = 1, on = "friend", cast = 0.0, mana = 12, cd = 7.0, cleans = true,
		text = "Removes a magic effect, shown in purple on the party frame."},
	{id = "guardian", name = "Guardian Spirit", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 50.0, off_gcd = true,
		text = "For 8 s the friend takes half damage. If they would die, they get 40% health instead."},
	{id = "hymn", name = "Divine Hymn", key = KEY_F, since = 2, on = "self", cast = 4.0, mana = 40, cd = 75.0, channel = 5,
		text = "Five waves that heal the whole party for 140 each. Stand still for 4 s."},
]


static func start(sim) -> void:
	sim.own = {on = null, jumps = 0, angel = null}


static func effect(sim, id: String, u) -> void:
	match id:
		"serenity":
			sim.heal(u, 620.0, "Serenity")
		"hflash":
			sim.heal(u, 340.0, "Flash Heal")
			sim.sooner("serenity", 5.0)
		"mending":
			sim.own.on = u
			sim.own.jumps = 5
		"prayer":
			sim.heal_all(150.0, "Prayer of Healing")
			sim.sooner("sanctify", 6.0)
		"sanctify":
			sim.heal_all(300.0, "Sanctify")
		"hpurify":
			sim.clean(u)
		"guardian":
			u.guard = 8.0
			sim.own.angel = u
		"hymn":
			sim.heal_all(140.0, "Divine Hymn")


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
	elif bot.hurt(sim, 0.55 if good else 0.4) >= 3 and bot.still(sim) and bot.ok(sim, "hymn", sim.me):
		bot.do(sim, "hymn")
	elif health < 0.45 and bot.still(sim):
		bot.do(sim, "hflash", low)
	elif bot.hurt(sim, 0.82 if good else 0.65) >= 3 and bot.still(sim):
		bot.do(sim, "prayer")
	elif health < (0.72 if good else 0.6) and bot.still(sim):
		bot.do(sim, "hflash", low)
