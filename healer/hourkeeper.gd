extends "res://healer.gd"
## The Hourkeeper: does not heal wounds but takes them back. Strong when you know what just
## happened, and what is about to.

const NAME := "Hourkeeper"
const ABOUT := "You take hits back. Rewind right after a blow, or save a good moment before it and return to it."
const STRENGTH := 0.92  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const WINDOW := 4.0
const GOOD := "huge sudden hits on one friend"
const BAD := "damage to everyone, slow purple magic"
## How this class deals with purple magic.
const CURE := "Hurry (Q) makes all its time pass at once: it hurts, then it is over. Rewind (1) the wound."
const TIPS := [
	["1.  Rewind (1) gives back most of the damage a friend took in the last 4 s. Cast it right after a hit, not before.", "2.  Anchor (3) saves a friend's health. 6 s later, or when they would die, they return to it.", "So: Anchor when they are healthy and a hit is coming. Repeat (4) gives your last heal to everyone, a bit weaker."],
	["New: Stasis (R): nothing can hurt the friend for 3 s. Use it in the last second of a Smash.", "New: Hasten (E): your friends attack faster for 10 s. Use it in quiet moments."],
	["New: Slow Time (T): enemies act at half speed for 6 s.", "New: Shared Hour (5) rewinds a blow for everyone at once. Use it right after Toll.", "New: Turn Back (F): everyone returns to the health of 5 s ago. Your second answer to Toll."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Anchor (3) the tank, or use Stasis (R) in the last second.",
	all = "Watch the list on the right. Right after it, Shared Hour (5) or Turn Back (F), or Rewind (1) and then Repeat (4).",
	last = "It gets worse every ring. Use Slow Time (T) and Turn Back (F) for the last 30%.",
	bolt = "Rewind (1) right after it takes back most of it.",
	other = "Rewind (1) only helps in the first 4 s after a hit. Later, use Mend (2).",
}
const ANSWER := {heavy = ["anchor", "stasis"], all = ["hour", "back", "repeat"]}
const WHY := {
	hasten = "Hasten: nobody needs you, so let your friends hit faster",
	hrewind = "Rewind %s: they were just hit, take it back",
	mend = "Mend %s: older wounds need a normal heal",
	anchor = "Anchor %s: save this moment before the hit",
	repeat = "Repeat: your last heal, for everyone",
	hour = "Shared Hour: everyone was just hit, take it back",
	slow = "Slow Time: enemies act at half speed",
	undo = "Hurry on %s: ends the purple effect now, then rewind the wound",
	stasis = "Stasis on %s: nothing can hurt them for 3 s",
	back = "Turn Back: everyone returns to the health of 5 s ago",
}
const SPELLS := [
	{id = "hrewind", name = "Rewind", key = KEY_1, on = "friend", cast = 0.0, mana = 17, cd = 0.0,
		text = "Gives back 85% of the damage the friend took in the last 4 s. The sand on their frame shows how much."},
	{id = "mend", name = "Mend", key = KEY_2, on = "friend", cast = 1.3, mana = 29, cd = 0.0,
		text = "Heals {185} now, and {185} again 3 s from now. For wounds that are too old to rewind."},
	{id = "anchor", name = "Anchor", key = KEY_3, on = "friend", cast = 0.0, mana = 22, cd = 13.0,
		text = "Remembers the friend's health. After 6 s, or when they would die, they return to it."},
	{id = "repeat", name = "Repeat", key = KEY_4, on = "self", cast = 0.0, mana = 18, cd = 8.0,
		text = "Your last Rewind or Mend happens again for the whole party, at 42% strength."},
	{id = "hour", name = "Shared Hour", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 34, cd = 20.0,
		text = "Gives everyone back 35% of the damage they took in the last 4 s."},
	{id = "undo", name = "Hurry", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 8, cd = 5.0,
		text = "All the time of a purple effect passes at once: the friend takes 30% of what was left of it, and it is over. It can not kill. Rewind takes that back."},
	{id = "hasten", name = "Hasten", key = KEY_E, since = 1, on = "self", cast = 0.0, mana = 20, cd = 32.0,
		text = "Your friends attack 60% faster for 10 s. For moments when nobody needs you."},
	{id = "stasis", name = "Stasis", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 40.0, off_gcd = true,
		text = "Nothing can hurt the friend for 3 s."},
	{id = "back", name = "Turn Back", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 20, cd = 70.0,
		text = "Everyone who had more health 5 s ago gets it back."},
	{id = "slow", name = "Slow Time", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 22, cd = 28.0,
		text = "All enemies act at half speed for 6 s."},
]


static func start(sim) -> void:
	sim.own = {anchor = null, left = 0.0, health = 0.0, last = 0.0, still = null, still_t = 0.0, ahead = []}


static func blocked(sim, id: String, u) -> String:
	if id == "hrewind" and sim.recent(u, WINDOW) < 20:
		return "Nothing to take back"
	if id == "repeat" and sim.own.last < 1:
		return "Nothing to repeat yet"
	return ""


static func tick(sim, dt: float) -> void:
	sim.own.still_t -= dt
	for a in sim.own.ahead:
		a.left -= dt
		if a.left <= 0:
			sim.heal(a.unit, 185.0, "Mend")
	sim.own.ahead = sim.own.ahead.filter(func(a): return a.left > 0)
	if sim.own.anchor:
		sim.own.left -= dt
		if sim.own.left <= 0 or not sim.own.anchor.alive:
			_return(sim)


static func _return(sim) -> void:
	var u = sim.own.anchor
	sim.own.anchor = null
	if u.alive:
		sim.events.append({t = "spell", id = "anchor", unit = u})
		sim.heal_exact(u, sim.own.health - u.hp, "Anchor")


static func incoming(sim, u, amount: float) -> float:
	return 0.0 if sim.own.still == u and sim.own.still_t > 0 else amount


static func saves(sim, u) -> bool:
	if sim.own.anchor != u:
		return false
	u.hp = 1.0
	_return(sim)
	return true


static func effect(sim, id: String, u) -> void:
	match id:
		"hasten":
			sim.hurry = 10.0
		"hrewind":
			sim.own.last = sim.recent(u, WINDOW) * 0.85
			u.took.clear()
			sim.heal(u, sim.own.last, "Rewind")
			if sim.relic == "broken_glass":
				var most = null
				for p in sim.party:
					if p.alive and p != u and sim.recent(p, WINDOW) > (sim.recent(most, WINDOW) if most else 20.0):
						most = p
				if most:
					sim.heal(most, sim.recent(most, WINDOW) * 0.85 * 0.6, "Rewind")
					sim.events.append({t = "jump", from = u, unit = most, id = id})
					most.took.clear()
		"mend":
			sim.own.last = 345.0
			sim.heal(u, 185.0, "Mend")
			# The other half is sent a moment ahead.
			sim.own.ahead.append({unit = u, left = 3.0})
		"anchor":
			sim.own.anchor = u
			sim.own.left = 6.0
			sim.own.health = u.hp
		"repeat":
			sim.heal_all(minf(330.0, sim.own.last * 0.42), "Repeat")
		"slow":
			sim.slowed = 6.0
		"hour":
			for p in sim.party:
				var lost: float = sim.recent(p, WINDOW) * 0.35
				if p.alive and lost > 1:
					p.took.clear()
					sim.heal(p, lost, "Shared Hour")
		"undo":
			var rest: float = 0.0
			for i in ceili(u.magic.left):
				rest += u.magic.damage + u.magic.grow * i
			rest = minf(u.hp - 1, rest * 0.3 * sim.level)
			sim.clean(u)
			if u.alive and rest > 0:
				sim.lose(u, rest, "Hurry")
				u.took.append([sim.fight_time, rest])
		"stasis":
			sim.own.still = u
			sim.own.still_t = 3.0
		"back":
			for p in sim.party:
				if p.alive and p.past:
					sim.heal_exact(p, p.past[0] - p.hp, "Turn Back")


static func marks(sim, u) -> Array:
	var list: Array = sim.own.ahead.filter(func(a): return a.unit == u).slice(0, 1).map(func(a): return {id = "mend", part = a.left / 3.0})
	if sim.own.anchor == u:
		list.append({id = "anchor", part = sim.own.left / 6.0})
	if sim.own.still == u and sim.own.still_t > 0:
		list.append({id = "stasis", part = sim.own.still_t / 3.0})
	return list


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var coming: Array = bot.coming(sim)
	if good and coming[0] and coming[2] < 1.0 and tank.alive and sim.own.anchor != tank and bot.ok(sim, "stasis", tank):
		bot.do(sim, "stasis", tank)
	var back := 0.0
	var most = null
	var best := 0.0
	for p in sim.party:
		if p.alive:
			if p.past:
				back += maxf(0, p.past[0] - p.hp) / p.max_hp
			var gain: float = minf(sim.recent(p, WINDOW) * 0.85, p.max_hp - p.hp)
			if gain > best:
				best = gain
				most = p
	var fresh: int = sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.8 and sim.recent(p, WINDOW) > p.max_hp * 0.2).size()
	if fresh >= 3 and bot.ok(sim, "hour", sim.me):
		bot.do(sim, "hour")
	elif back > (1.3 if good else 1.8) and bot.ok(sim, "back", sim.me):
		bot.do(sim, "back")
	elif good and coming[0] and tank.alive and tank.hp > tank.max_hp * 0.6 and bot.ok(sim, "anchor", tank):
		bot.do(sim, "anchor", tank)
	elif health < 0.4 and sim.recent(low, WINDOW) > 250:
		bot.do(sim, "hrewind", low)
	elif health < 0.4 and bot.still(sim):
		bot.do(sim, "mend", low)
	elif sim.own.last > 200 and bot.hurt(sim, 0.8 if good else 0.65) >= 3 and bot.ok(sim, "repeat", sim.me):
		bot.do(sim, "repeat")
	elif good and sim.foe and sim.foes.size() > 0 and bot.hurt(sim, 0.75) >= 2 and bot.ok(sim, "slow", sim.me):
		bot.do(sim, "slow")
	elif most and best > (190 if good else 260) and bot.ok(sim, "hrewind", most):
		bot.do(sim, "hrewind", most)
	elif health < (0.78 if good else 0.6) and bot.still(sim):
		bot.do(sim, "mend", low)
	elif health > 0.6 and bot.ok(sim, "hasten", sim.me):
		bot.do(sim, "hasten")
