extends "res://healer.gd"
## The Holy Paladin: stands at the front, earns Holy Power and spends it on big heals.

const NAME := "Holy Paladin"
const ABOUT := "Fight at the front to earn Holy Power, then spend it on free heals. Your Beacon copies healing to the tank."
const STRENGTH := 1.13  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const BEACON := 0.4    ## Part of every heal that also reaches the friend with the Beacon.
const MAX_POWER := 5
const GOOD := "damage to one friend, above all the tank"
const BAD := "damage to everyone at once"
## How this class deals with purple magic.
const CURE := "Cleanse (Q) removes it and earns 1 Holy Power."
const TIPS := [
	["1.  Earn: Hammer Strike (E) next to the enemy and Holy Shock (1) earn Holy Power, the gold diamonds.", "2.  Spend: three diamonds pay for Word of Glory (3), a big free heal.", "The tank also gets 40% of every heal you cast on someone else."],
	["New: Blessing (R) blocks one heavy hit completely. Use it when a Smash is coming.", "New: Beacon (4) moves your Beacon, for when someone else needs it more than the tank."],
	["New: Light of Dawn (5) heals everyone for three diamonds. Have them ready when Toll lands.", "New: Lay on Hands (F) fills one friend completely, once in a while.", "New: Avenging Wrath (T) doubles the Holy Power you earn for 10 s."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Blessing (R) blocks it completely, Lay on Hands (F) undoes it.",
	all = "Watch the list on the right. Save three Holy Power, and cast Light of Dawn (5) right after it.",
	last = "It gets worse every ring. Save Light of Dawn (5) and Lay on Hands (F) for the last 30%.",
	bolt = "Holy Shock (1) is instant and makes up for it.",
	other = "Use Holy Shock (1) and Word of Glory (3) in an emergency.",
}
## What the coach says. %s is the target.
const ANSWER := {heavy = ["blessing", "glory"], all = ["dawn"]}
const WHY := {
	beacon = "Beacon on %s: gets a share of every heal",
	wrath = "Avenging Wrath: you need a lot of Holy Power now",
	shock = "Holy Shock: instant, and earns Holy Power",
	fol = "Flash of Light on %s: low health, heal now",
	glory = "Word of Glory on %s: big free heal",
	hammer = "Hammer Strike: stand next to the enemy, earns Holy Power",
	dawn = "Light of Dawn: several friends are hurt",
	cleanse = "Cleanse %s: removes the purple effect",
	blessing = "Blessing on %s: a heavy hit is coming",
	hands = "Lay on Hands on %s: nearly dead",
}
const SPELLS := [
	{id = "shock", name = "Holy Shock", key = KEY_1, on = "both", cast = 0.0, mana = 22, cd = 5.5,
		text = "Heals {300} when you point at a friend, otherwise 170 damage. Earns 1 Holy Power."},
	{id = "fol", name = "Flash of Light", key = KEY_2, on = "friend", cast = 1.3, mana = 34, cd = 0.0,
		text = "Heals {350}. Earns 1 Holy Power."},
	{id = "glory", name = "Word of Glory", key = KEY_3, on = "friend", cast = 0.0, mana = 0, cd = 0.0, power = 3,
		text = "Costs 3 Holy Power. Heals {700} at once."},
	{id = "beacon", name = "Beacon of Light", key = KEY_4, since = 1, on = "friend", cast = 0.0, mana = 8, cd = 0.0,
		text = "Moves your Beacon. Its owner gets 40% of every heal you cast on someone else."},
	{id = "dawn", since = 2, name = "Light of Dawn", key = KEY_5, on = "self", cast = 0.0, mana = 0, cd = 0.0, power = 3,
		text = "Costs 3 Holy Power. Heals the whole party for {110}."},
	{id = "cleanse", name = "Cleanse", key = KEY_Q, on = "friend", cast = 0.0, cleans = true, mana = 12, cd = 7.0,
		text = "Removes a purple effect and earns 1 Holy Power."},
	{id = "hammer", name = "Hammer Strike", key = KEY_E, on = "foe", cast = 0.0, mana = 4, cd = 3.0, reach = 110.0,
		text = "200 damage. Earns 1 Holy Power. You have to stand next to the enemy."},
	{id = "blessing", since = 1, name = "Blessing", key = KEY_R, on = "friend", cast = 0.0, mana = 0, cd = 30.0, off_gcd = true, guards = true,
		text = "Waits for 12 s. The next heavy hit on the friend does nothing at all, and earns you 2 Holy Power."},
	{id = "hands", since = 2, name = "Lay on Hands", key = KEY_F, on = "friend", cast = 0.0, mana = 0, cd = 150.0, off_gcd = true,
		text = "Heals a friend completely."},
	{id = "wrath", name = "Avenging Wrath", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 0, cd = 60.0, off_gcd = true,
		text = "For 10 s you earn twice as much Holy Power and heal 20% more."},
]


static func front() -> bool:
	return true


static func pips(sim) -> Dictionary:
	var colors := []
	colors.resize(sim.holy)
	colors.fill(Color("f0c35a"))
	return {name = "Holy Power", colors = colors, most = MAX_POWER}


static func start(sim) -> void:
	sim.beacon = sim.party[0]
	sim.own = {wrath = 0.0, blessed = null}


static func power(sim, _u, _from: String) -> float:
	return 1.2 if sim.own.wrath > 0 else 1.0


static func tick(sim, dt: float) -> void:
	sim.own.wrath -= dt


static func incoming(sim, u, amount: float) -> float:
	if u != sim.own.blessed or u.guard <= 0 or amount < u.max_hp * 0.12:
		return amount
	u.guard = 0.0
	sim.own.blessed = null
	sim.holy = mini(MAX_POWER, sim.holy + 2)
	sim.events.append({t = "spell", id = "blessing", unit = u})
	return 0.0


static func blocked(sim, id: String, u) -> String:
	return "Already has the Beacon" if id == "beacon" and sim.beacon == u else ""


static func healed(sim, u, amount: float, from: String) -> void:
	if from not in ["Beacon", "Lay on Hands"] and sim.beacon and sim.beacon != u and sim.beacon.alive:
		sim.heal(sim.beacon, amount * BEACON, "Beacon")


static func effect(sim, id: String, u) -> void:
	match id:
		"beacon":
			sim.beacon = u
		"wrath":
			sim.own.wrath = 10.0
		"shock":
			_earn(sim)
			if u.friend:
				sim.heal(u, 300.0, "Holy Shock")
			else:
				sim.my_damage(u, 170.0)
		"fol":
			_earn(sim)
			sim.heal(u, 350.0, "Flash of Light")
		"glory":
			sim.heal(u, 700.0, "Word of Glory")
			sim.holy += int(sim.wears(3))
		"hammer":
			_earn(sim)
			sim.my_damage(u, 200.0)
			if sim.wears(2):
				sim.sooner("shock", 1.5)
			if sim.relic == "sun_hammer":
				sim.heal(sim.lowest(), 130.0, "Sunforged Hammer")
		"dawn":
			sim.holy += int(sim.wears(3))
			for p in sim.party:
				# The Beacon gets its own share once, not a copy of every ray.
				sim.heal(p, 110.0, "Light of Dawn", false)
		"cleanse":
			sim.clean(u)
			_earn(sim)
		"blessing":
			# The guard only shows it, incoming() does the work.
			sim.guard(u, 12.0, 0.0)
			sim.own.blessed = u
		"hands":
			sim.heal(u, u.max_hp, "Lay on Hands", false)


static func _earn(sim) -> void:
	sim.holy = mini(MAX_POWER, sim.holy + (2 if sim.own.wrath > 0 else 1))


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var coming: Array = bot.coming(sim)
	if good and coming[0] and tank.alive and bot.ok(sim, "blessing", sim.me):
		bot.do(sim, "blessing", tank)
	if health < 0.25 and bot.ok(sim, "hands", sim.me):
		bot.do(sim, "hands", low)
	if bot.hurt(sim, 0.7) >= 3 and bot.ok(sim, "wrath", sim.me):
		bot.do(sim, "wrath")
	if sim.beacon and not sim.beacon.alive and bot.ok(sim, "beacon", low):
		bot.do(sim, "beacon", low)
		return
	if sim.holy >= 3:
		if bot.hurt(sim, 0.82 if good else 0.65) >= 3 and bot.ok(sim, "dawn", sim.me):
			bot.do(sim, "dawn")
			return
		if health < (0.65 if good else 0.5) or sim.holy == 5 and coming[1] > 5:
			bot.do(sim, "glory", low)
			return
	if health < 0.85 and bot.ok(sim, "shock", low):
		bot.do(sim, "shock", low)
	elif health < 0.5 and sim.walk == Vector2.ZERO:
		bot.do(sim, "fol", low)
	elif bot.ok(sim, "hammer", sim.foe):
		bot.do(sim, "hammer")
	elif bot.ok(sim, "shock", sim.foe):
		bot.do(sim, "shock")
	elif health < (0.75 if good else 0.6) and sim.walk == Vector2.ZERO:
		bot.do(sim, "fol", low)
