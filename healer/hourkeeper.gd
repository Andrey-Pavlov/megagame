extends "res://healer.gd"
## The Hourkeeper: does not heal wounds but takes them back. Strong when you know what just
## happened, and what is about to.

const NAME := "Hourkeeper"
const ABOUT := "You take hits back. First the hit, then Rewind, within 4 s. What you take back, you can throw at the enemy."
const STRENGTH := 0.9  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const WINDOW := 4.0
const LOOP := 8.0      ## So long your past self stays.
const BEHIND := 1.0    ## It does everything this much later than you.
const COPY := 0.6      ## How strong its spells are.
const KEPT := 15.0     ## So long an Anchor remembers a moment.
const SAND := 1000.0   ## The hourglass holds this much.
const DEEP := 0.35     ## A Rewind of this part of their health is a deep one.
const GOOD := "huge sudden hits on one friend"
const BAD := "damage to everyone, slow purple magic"
## How this class deals with purple magic.
const CURE := "Hurry (Q) makes all its time pass at once: it hurts, then it is over. Rewind (1) the wound."
const TIPS := [
	["1.  Somebody was hit? Rewind (1) them within 4 s. This is your main heal: the bigger the hit, the more it heals.", "2.  The bright part of a health bar is what Rewind gives back. It runs out quickly, so be fast!", "3.  No bright part left? Then the wound is too old. Use Mend (2).", "That is all you need for this fight."],
	["New: Anchor (3) before a big hit saves this moment of a friend. Press it again after the hit, and they are back in it.", "New: Past Self (4): a ghost of you heals along for 8 s. Press it when it gets hectic, then just go on healing.", "New: Payback (E): every Rewind puts sand into your hourglass. Pour it over the enemy."],
	["New: Shared Hour (5) is a Rewind for everyone at once. Use it right after Toll.", "New: Turn Back (F): everyone returns to the health of 5 s ago. Whoever died since then lives again!", "New: Slow Time (T) makes enemies slow for 6 s. Stasis (R): nothing can hurt the friend for 3 s."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Save the tank with Anchor (3) before it, press Anchor again after it. Or use Stasis (R) in the last second.",
	all = "Watch the list on the right. Right after it, Shared Hour (5) or Turn Back (F), and call your Past Self (4) just before you heal.",
	last = "It gets worse every ring. Use Slow Time (T) and Turn Back (F) for the last 30%.",
	bolt = "Rewind (1) right after it takes back most of it.",
	other = "Rewind (1) only helps in the first 4 s after a hit. Later, use Mend (2).",
}
const ANSWER := {heavy = ["anchor", "stasis"], all = ["hour", "back", "repeat"]}
const WHY := {
	payback = "Payback: your hourglass is full enough, give it back to the enemy",
	hrewind = "Rewind %s: they were just hit, take it back",
	mend = "Mend %s: older wounds need a normal heal",
	anchor = "Anchor on %s",
	repeat = "Past Self: much to heal, call a second you to help",
	hour = "Shared Hour: everyone was just hit, take it back",
	slow = "Slow Time: enemies act at half speed",
	undo = "Hurry on %s: ends the purple effect now, then rewind the wound",
	stasis = "Stasis on %s: nothing can hurt them for 3 s",
	back = "Turn Back: everyone returns to 5 s ago, even the dead",
}
const SPELLS := [
	{id = "hrewind", name = "Rewind", key = KEY_1, on = "friend", cast = 0.0, mana = 17, cd = 0.0,
		text = "Gives back 85% of the damage this friend took in the last 4 s. The sand on their frame shows how much that is now.\nDeep Rewind: when that is 35% of their health or more, it is free and gives twice the sand."},
	{id = "mend", name = "Mend", key = KEY_2, on = "friend", cast = 1.3, mana = 29, cd = 0.0,
		text = "Heals {185} now, and {185} again after 3 s. For wounds that are too old to rewind."},
	{id = "anchor", name = "Anchor", key = KEY_3, since = 1, on = "friend", cast = 0.0, mana = 14, cd = 22.0, off_gcd = true,
		text = "Press it before a hit: it saves how healthy this friend is now.\nPress it again within 15 s: they are that healthy again, at once. If they would die, it happens by itself. It only has to recharge after you used it."},
	{id = "repeat", name = "Past Self", key = KEY_4, since = 1, on = "self", cast = 0.0, mana = 18, cd = 20.0, off_gcd = true,
		text = "For 8 s a ghost of you stays one step behind and heals along: every Rewind, Mend, Shared Hour and Payback you cast happens once more, at 60%. If the friend is healthy by then, it helps whoever needs it most.\nPress it, then just go on healing."},
	{id = "hour", name = "Shared Hour", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 34, cd = 20.0,
		text = "Gives everyone back 35% of the damage they took in the last 4 s."},
	{id = "undo", name = "Hurry", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 8, cd = 5.0,
		text = "Ends a purple effect at once. The friend takes 30% of the damage that was still to come, but can't die from it. You can rewind that damage."},
	{id = "payback", name = "Payback", key = KEY_E, since = 1, on = "foe", cast = 0.0, mana = 0, cd = 0.0,
		text = "Pours your sand over the enemy: 125 damage for every 100 sand. Rewind and Shared Hour fill the hourglass."},
	{id = "stasis", name = "Stasis", key = KEY_R, since = 2, on = "friend", cast = 0.0, mana = 0, cd = 40.0, off_gcd = true,
		text = "Nothing can hurt the friend for 3 s."},
	{id = "back", name = "Turn Back", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 20, cd = 70.0,
		text = "Everyone returns to the health they had 5 s ago, if that was more. Friends who died in those 5 s live again.\nThe golden lines on the party frames show that health."},
	{id = "slow", name = "Slow Time", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 22, cd = 28.0,
		text = "All enemies act at half speed for 6 s."},
]


## How far back Rewind reaches.
static func window(sim) -> float:
	return 5.5 if sim.wears(2) else WINDOW


static func copy(sim) -> float:
	return 1.0 if sim.wears(3) else COPY


static func start(sim) -> void:
	sim.own = {anchor = null, left = 0.0, health = 0.0, last = 0.0, still = null, still_t = 0.0, ahead = [], sand = 0.0,
		trail = [], walk = 0.0, ghost = {}}


static func blocked(sim, id: String, u) -> String:
	if id == "hrewind" and sim.recent(u, window(sim)) < 20:
		return "Nothing to take back"
	if id == "payback" and sim.own.sand < 150:
		return "Not enough sand"
	return ""


static func tick(sim, dt: float) -> void:
	sim.own.still_t -= dt
	sim.own.walk -= dt
	if sim.own.walk <= 0:
		sim.own.walk = 0.25
		sim.own.trail.append(sim.me.pos)
		if sim.own.trail.size() > 8:
			sim.own.trail.pop_front()
	_ghost(sim, dt)
	for a in sim.own.ahead:
		a.left -= dt
		if a.left <= 0:
			sim.heal(a.unit, 185.0, "Mend")
	sim.own.ahead = sim.own.ahead.filter(func(a): return a.left > 0)
	if sim.own.anchor:
		sim.own.left -= dt
		if sim.own.left <= 0 or not sim.own.anchor.alive:
			sim.own.anchor = null


## Your past self does what you did a moment ago.
static func _ghost(sim, dt: float) -> void:
	var g: Dictionary = sim.own.ghost
	if g.is_empty():
		return
	g.left -= dt
	if sim.own.trail:
		g.pos = g.pos.move_toward(sim.own.trail[0] + Vector2(-26, 20), 240 * dt)
	for l in g.todo:
		l.wait -= dt
	while g.todo and g.todo[0].wait <= 0:
		var l: Dictionary = g.todo.pop_front()
		if l.id == "payback":
			if sim.foe and sim.foe.alive:
				sim.events.append({t = "jump", from = g, unit = sim.foe, id = l.id})
				sim.my_damage(sim.foe, l.list[0][1] * copy(sim))
			continue
		for h in l.list:
			var u = h[0]
			if not u.alive or u.hp > u.max_hp * 0.95:
				u = sim.lowest()
			if u:
				sim.events.append({t = "jump", from = g, unit = u, id = l.id})
				sim.heal(u, h[1] * copy(sim), "Past Self")
	if g.todo.is_empty() and g.left <= 0:
		sim.own.ghost = {}


static func _note(sim, id: String, list: Array) -> void:
	if sim.own.ghost and sim.own.ghost.left > 0:
		sim.own.ghost.todo.append({wait = BEHIND, id = id, list = list})


## What the saved moment would give back now.
static func saved(sim) -> float:
	return maxf(0, sim.own.health - sim.own.anchor.hp) if sim.own.anchor else 0.0


static func _return(sim) -> void:
	var u = sim.own.anchor
	sim.own.anchor = null
	# Only now it has to recharge.
	sim.charges.anchor = 0
	sim.cds.anchor = sim.spell("anchor").cd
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
		"payback":
			sim.my_damage(u, sim.own.sand * 1.25)
			_note(sim, id, [[u, sim.own.sand * 1.25]])
			sim.own.sand = 0.0
		"hrewind":
			sim.own.last = sim.recent(u, window(sim)) * 0.85
			u.took.clear()
			var deep: bool = sim.own.last >= u.max_hp * DEEP
			_fill(sim, minf(sim.own.last, u.max_hp - u.hp) * (2.0 if deep else 1.0))
			if deep:
				sim.mana = minf(sim.MANA, sim.mana + sim.spell(id).mana)
				sim.events.append({t = "praise", unit = u, text = "Deep Rewind"})
			sim.heal(u, sim.own.last, "Rewind")
			_note(sim, id, [[u, sim.own.last]])
			if sim.relic == "broken_glass":
				var most = null
				for p in sim.party:
					if p.alive and p != u and sim.recent(p, window(sim)) > (sim.recent(most, window(sim)) if most else 20.0):
						most = p
				if most:
					sim.heal(most, sim.recent(most, window(sim)) * 0.85 * 0.6, "Rewind")
					sim.events.append({t = "jump", from = u, unit = most, id = id})
					most.took.clear()
		"mend":
			_note(sim, id, [[u, 370.0]])
			sim.heal(u, 185.0, "Mend")
			# The other half is sent a moment ahead.
			sim.own.ahead.append({unit = u, left = 3.0})
		"anchor":
			if saved(sim) > sim.me.max_hp * 0.05:
				_return(sim)
			else:
				sim.own.anchor = u
				sim.own.left = KEPT
				sim.own.health = u.hp
				sim.charges.anchor = 1
				sim.cds.anchor = 0.0
		"repeat":
			sim.own.ghost = {left = LOOP, pos = sim.me.pos, todo = []}
		"slow":
			sim.slowed = 6.0
		"hour":
			var all := []
			for p in sim.party:
				var lost: float = sim.recent(p, window(sim)) * 0.35
				if p.alive and lost > 1:
					p.took.clear()
					_fill(sim, lost)
					sim.heal(p, lost, "Shared Hour")
					all.append([p, lost])
			if all:
				_note(sim, id, all)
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
				if not p.alive and p.past and sim.fight_time - p.died < 5:
					sim.revive(p, maxf(p.past[0], p.max_hp * 0.3))
				elif p.alive and p.past:
					sim.heal_exact(p, p.past[0] - p.hp, "Turn Back")


static func _fill(sim, sand: float) -> void:
	sim.own.sand = minf(SAND, sim.own.sand + sand)


static func face(sim, s: Dictionary) -> Array:
	if s.id == "anchor" and sim.own.anchor:
		return [s.id, "Anchor: go back", "%s was at %d health when you saved them, now it is %d. Press it, and they are back there at once.\nThe moment fades in %d s." % [sim.own.anchor.name, sim.own.health, sim.own.anchor.hp, sim.own.left]]
	return [s.id, s.name, s.text]


static func back_now(sim, u) -> float:
	return minf(sim.recent(u, window(sim)) * 0.85, u.max_hp - u.hp)


static func prompt(sim, u) -> String:
	if not u.alive:
		return ""
	if u == sim.own.anchor and saved(sim) > u.max_hp * 0.3:
		return "anchor"
	if back_now(sim, u) > u.max_hp * 0.12:
		return "hrewind"
	return "mend" if u.hp < u.max_hp * 0.65 and not sim.own.ahead.any(func(a): return a.unit == u) else ""


static func why(sim, id: String, u) -> String:
	if id == "anchor":
		return "Anchor again: bring %s back to the saved moment" if sim.own.anchor else "Anchor %s: save this moment before the hit"
	return WHY[id]


static func lessons(sim, knows: Callable) -> Array:
	var list := []
	var fresh: Array = sim.party.filter(func(p): return p.alive and back_now(sim, p) > p.max_hp * 0.2)
	for p in sim.party:
		if not p.alive:
			continue
		if back_now(sim, p) > p.max_hp * 0.15:
			list.append({name = "rewind", id = "hrewind", target = p, text = "%s was just hit. The bright part of the health bar is what you can take back, and it runs out within 4 s."})
		elif p.hp < p.max_hp * 0.7 and back_now(sim, p) < p.max_hp * 0.08:
			list.append({name = "mend", id = "mend", target = p, text = "%s is hurt, but there is little or nothing bright on the health bar: this wound is too old to take back. Mend heals it."})
		if p.magic and knows.call(p.magic.name) and sim.clear(p):
			list.append({name = "hurry", id = "undo", target = p, text = "Purple magic eats %s's health. Hurry ends it at once. It hurts a little, and that you can rewind."})
	for f in sim.foes:
		if f.alive and f.cast and f.cast.kind == "tank" and f.cast.target.alive and knows.call(f.cast.name) and f.cast.target.hp > f.cast.target.max_hp * 0.6:
			list.append({name = "save", id = "anchor", target = f.cast.target, text = "A heavy hit is coming for %s. Anchor saves how healthy they are now. Press it again after the hit, and they are that healthy again."})
	if sim.own.anchor and saved(sim) > sim.own.anchor.max_hp * 0.25:
		list.append({name = "load", id = "anchor", target = sim.own.anchor, text = "That was the hit. The blue line is the moment you saved. Press Anchor again to bring %s back to it."})
	if sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.8).size() >= 2:
		list.append({name = "ghost", id = "repeat", target = sim.me, text = "Two friends need you at once. Call your past self: for 8 s it heals along with you. Then just go on healing."})
	if sim.own.sand > 400:
		list.append({name = "payback", id = "payback", target = sim.foe, text = "Your hourglass is filling up. Everything you took back can hit the enemy instead."})
	if fresh.size() >= 3:
		list.append({name = "hour", id = "hour", target = sim.me, text = "Everybody was just hit. Shared Hour rewinds all of them at once."})
	if sim.party.any(func(p): return not p.alive and p.died > sim.fight_time - 4):
		list.append({name = "back", id = "back", target = sim.me, text = "A friend just died. Turn Back brings everyone to where they were 5 s ago, and they live again!"})
	return list


static func badge(sim, id: String) -> String:
	if id == "repeat" and sim.own.ghost:
		return "%d s" % ceili(maxf(0, sim.own.ghost.left))
	if id == "anchor" and sim.own.anchor:
		return "+%d" % (roundi(saved(sim) / 10) * 10) if saved(sim) > 100 else "saved"
	return ""


static func marks(sim, u) -> Array:
	var list: Array = sim.own.ahead.filter(func(a): return a.unit == u).slice(0, 1).map(func(a): return {id = "mend", part = a.left / 3.0})
	if sim.own.anchor == u:
		list.append({id = "anchor", part = sim.own.left / KEPT})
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
			var gain: float = minf(sim.recent(p, window(sim)) * 0.85, p.max_hp - p.hp)
			if gain > best:
				best = gain
				most = p
	var fresh: int = sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.8 and sim.recent(p, window(sim)) > p.max_hp * 0.2).size()
	if bot.hurt(sim, 0.75 if good else 0.6) >= 2 and bot.ok(sim, "repeat", sim.me):
		bot.do(sim, "repeat")
	if sim.own.anchor:
		var a = sim.own.anchor
		if saved(sim) > a.max_hp * (0.3 if a.hp > a.max_hp * 0.5 else 0.2) and bot.ok(sim, "anchor", a):
			bot.do(sim, "anchor", a)
	elif coming[0] and tank.alive and tank.hp > tank.max_hp * 0.6 and bot.ok(sim, "anchor", tank):
		bot.do(sim, "anchor", tank)
	if sim.party.any(func(p): return not p.alive and p.died > sim.fight_time - 4.8) and bot.ok(sim, "back", sim.me):
		bot.do(sim, "back")
	elif fresh >= 3 and bot.ok(sim, "hour", sim.me):
		bot.do(sim, "hour")
	elif back > (1.3 if good else 1.8) and bot.ok(sim, "back", sim.me):
		bot.do(sim, "back")
	elif health < 0.4 and sim.recent(low, window(sim)) > 250:
		bot.do(sim, "hrewind", low)
	elif health < 0.4 and bot.still(sim):
		bot.do(sim, "mend", low)
	elif good and sim.foe and sim.foes.size() > 0 and bot.hurt(sim, 0.75) >= 2 and bot.ok(sim, "slow", sim.me):
		bot.do(sim, "slow")
	elif most and best > (190 if good else 260) and bot.ok(sim, "hrewind", most):
		bot.do(sim, "hrewind", most)
	elif health < (0.78 if good else 0.6) and bot.still(sim):
		bot.do(sim, "mend", low)
	elif sim.own.sand > (500 if good else 800) and bot.ok(sim, "payback", sim.foe):
		bot.do(sim, "payback")
