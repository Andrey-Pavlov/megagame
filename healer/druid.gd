extends "res://healer.gd"
## The Restoration Druid: heals that work over time, planted before the damage comes.

const NAME := "Restoration Druid"
const ABOUT := "Plant heals that work over time. Each one makes all your healing on that friend stronger."
const STRENGTH := 0.84  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const MASTERY := 0.12  ## Extra healing for every heal over time on the friend.
const GOOD := "steady damage on several friends, long fights"
const BAD := "sudden big hits on one friend"
## How this class deals with purple magic.
const CURE := "Nature's Cure (Q) turns it into a Rejuvenation."
const TIPS := [
	["1.  Plant: Lifebloom (4) on the tank, Rejuvenation (1) on whoever gets hurt. They heal by themselves.", "2.  Each running heal makes all your healing on that friend 12% stronger.", "3.  In trouble: Swiftmend (3), which needs a running heal. Then Regrowth (2)."],
	["New: Ironbark (R) protects the tank, more for every running heal. Use it when a Smash is coming.", "New: Wrath (E) in quiet moments. It hurts the enemy and your running heals last longer."],
	["New: Wild Growth (5) heals everyone. Cast it right after Toll.", "New: Tranquility (F) is your rescue when everyone is low. Stand still for it.", "New: Flourish (T) makes all running heals twice as fast. Plant many first."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Ironbark (R) softens it, more with heals running, Swiftmend (3) heals the rest.",
	all = "Watch the list on the right. Plant Rejuvenation (1) before it and cast Wild Growth (5) right after.",
	last = "It gets worse every ring. Save Tranquility (F) and mana for the last 30%.",
	bolt = "A running Rejuvenation (1) and a quick Swiftmend (3) make up for it.",
	other = "Keep Lifebloom (4) and Rejuvenation (1) on the tank, and use Swiftmend (3) in an emergency.",
}
## What the coach says. %s is the target.
const ANSWER := {heavy = ["ironbark", "swiftmend"], all = ["growth", "tranquility"]}
const WHY := {
	dwrath = "Wrath: keeps your running heals alive a little longer",
	flourish = "Flourish: many heals are running, speed them up",
	rejuv = "Rejuvenation on %s: heals while you do other things",
	regrowth = "Regrowth on %s: low health, heal now",
	swiftmend = "Swiftmend %s: big heal at once",
	lifebloom = "Lifebloom on %s: keep it running on the tank",
	growth = "Wild Growth: several friends are hurt",
	cure = "Nature's Cure on %s: removes the purple effect",
	ironbark = "Ironbark on %s: a heavy hit is coming",
	tranquility = "Tranquility: everyone is low, stand still",
}
const SPELLS := [
	{id = "rejuv", name = "Rejuvenation", key = KEY_1, on = "friend", cast = 0.0, mana = 24, cd = 0.0,
		text = "Heals {408} over 12 s. Instant, so you can plant it while walking."},
	{id = "regrowth", name = "Regrowth", key = KEY_2, on = "friend", cast = 1.3, mana = 40, cd = 0.0,
		text = "Heals {260}, and {120} more over 8 s. Quick but expensive."},
	{id = "swiftmend", name = "Swiftmend", key = KEY_3, on = "friend", cast = 0.0, mana = 14, cd = 9.0,
		text = "Heals {430} at once. The friend needs one of your heals over time, and keeps it."},
	{id = "lifebloom", name = "Lifebloom", key = KEY_4, on = "friend", cast = 0.0, mana = 14, cd = 0.0,
		text = "Heals {540} over 12 s, on one friend at a time. Heals {260} more when it ends, or when you renew it in the last 4 s."},
	{id = "growth", since = 2, name = "Wild Growth", key = KEY_5, on = "self", cast = 1.3, mana = 55, cd = 11.0,
		text = "Heals the whole party for {210} each over 7 s, most of it at the start."},
	{id = "cure", name = "Nature's Cure", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 14, cd = 7.0,
		text = "Turns a purple effect into 6 s of Rejuvenation, which heals {204}."},
	{id = "dwrath", name = "Wrath", key = KEY_E, since = 1, on = "foe", cast = 1.2, mana = 4, cd = 0.0,
		text = "90 damage, and all your running heals last 1 s longer."},
	{id = "ironbark", since = 1, name = "Ironbark", key = KEY_R, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true, guards = true,
		text = "For 8 s the friend takes 20% less damage, and 15% less for each of your running heals on them. At most 65%."},
	{id = "tranquility", since = 2, name = "Tranquility", key = KEY_F, on = "self", cast = 4.0, mana = 40, cd = 75.0, channel = 5,
		text = "Five waves that heal the whole party for {125} each, and every wave renews all your running heals. Stand still for 4 s."},
	{id = "flourish", name = "Flourish", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 0, cd = 60.0, off_gcd = true,
		text = "For 7 s, all your running heals work twice as fast."},
]


static func blocked(sim, id: String, u) -> String:
	if id == "swiftmend" and u.hots.is_empty():
		return "Needs a heal over time first"
	return ""


static func power(_sim, u, _from: String) -> float:
	return 1.0 + MASTERY * u.hots.size()


static func bloomed(sim, u) -> void:
	if sim.relic != "everbloom":
		return
	var list: Array = sim.party.filter(func(p): return p.alive and not p.hots.has("rejuv"))
	list.sort_custom(func(a, b): return a.hp / a.max_hp < b.hp / b.max_hp)
	for p in list.slice(0, 2):
		sim.hot(p, "rejuv", "Rejuvenation", 12.0, 34.0)
		sim.events.append({t = "jump", from = u, unit = p, id = "rejuv"})


static func effect(sim, id: String, u) -> void:
	match id:
		"dwrath":
			sim.my_damage(u, 90.0)
			for p in sim.party:
				for k in p.hots:
					p.hots[k].left = minf(p.hots[k].total, p.hots[k].left + 1.0)
		"flourish":
			sim.quick_hots = 7.0
		"rejuv":
			sim.hot(u, id, "Rejuvenation", 12.0, 34.0)
		"regrowth":
			sim.heal(u, 260.0, "Regrowth")
			sim.hot(u, id, "Regrowth", 8.0, 15.0)
		"swiftmend":
			sim.heal(u, 430.0, "Swiftmend")
			if sim.wears(2):
				sim.hot_weakest("rejuv", "Rejuvenation", 8.0, 34.0)
		"lifebloom":
			var others: Array = sim.party.filter(func(p): return p != u and p.hots.has(id))
			if sim.wears(3):
				# The fresher of the others may stay.
				others.sort_custom(func(a, b): return a.hots[id].left > b.hots[id].left)
				others = others.slice(1)
			for p in others:
				p.hots.erase(id)
			if u.hots.has(id) and u.hots[id].left <= 4.0:
				sim.heal(u, 260.0, "Lifebloom")
				bloomed(sim, u)
			sim.hot(u, id, "Lifebloom", 12.0, 45.0, 260.0)
		"growth":
			for p in sim.party:
				# 48, 42, 36 ... 12
				sim.hot(p, id, "Wild Growth", 7.0, 48.0, 0.0, 6.0)
		"cure":
			sim.clean(u)
			if u.alive and (not u.hots.has("rejuv") or u.hots.rejuv.left < 6):
				sim.hot(u, "rejuv", "Rejuvenation", 6.0, 34.0)
		"ironbark":
			sim.guard(u, 8.0, minf(0.65, 0.2 + 0.15 * u.hots.size()))
		"tranquility":
			for p in sim.party:
				sim.heal(p, 125.0, "Tranquility")
				for k in p.hots:
					p.hots[k].left = p.hots[k].total


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var coming: Array = bot.coming(sim)
	var still: bool = sim.walk == Vector2.ZERO
	if good and coming[0] and tank.alive and bot.ok(sim, "ironbark", sim.me):
		bot.do(sim, "ironbark", tank)
	if health < 0.5:
		if bot.ok(sim, "swiftmend", low):
			bot.do(sim, "swiftmend", low)
			return
	if still and bot.hurt(sim, 0.55 if good else 0.4) >= 3 and bot.ok(sim, "tranquility", sim.me):
		bot.do(sim, "tranquility")
		return
	if still and bot.hurt(sim, 0.8 if good else 0.65) >= 3 and bot.ok(sim, "growth", sim.me):
		bot.do(sim, "growth")
		return
	var running := 0
	for p in sim.party:
		running += p.hots.size()
	if running >= 5 and bot.hurt(sim, 0.65) >= 3 and bot.ok(sim, "flourish", sim.me):
		bot.do(sim, "flourish")
	if health < 0.45 and still:
		bot.do(sim, "regrowth", low)
		return
	if tank.alive and (not tank.hots.has("lifebloom") or good and tank.hots.lifebloom.left < 2.5):
		bot.do(sim, "lifebloom", tank)
		return
	if sim.wears(3) and low != tank and health < 0.85 and not sim.party.any(func(p): return p != tank and p.hots.has("lifebloom")):
		bot.do(sim, "lifebloom", low)
		return
	for p in sim.party:
		var wanted: bool = p.hp < p.max_hp * (0.88 if good else 0.7) or good and (coming[1] < 3 or p.magic)
		if p.alive and wanted and not p.hots.has("rejuv"):
			bot.do(sim, "rejuv", p)
			return
	if health < 0.7 and still:
		bot.do(sim, "regrowth", low)
	elif still:
		bot.do(sim, "dwrath")
