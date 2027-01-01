extends "res://healer.gd"
## The Alchemist: mixes two ingredients into a bottle, and keeps bottles ready on the belt.

const NAME := "Alchemist"
const ABOUT := "Two ingredients make a bottle. Fill your belt in quiet moments, throw the right bottle when it counts."
const STRENGTH := 1.56  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const BELT := 4
## Ingredients in the order of the alphabet.
const RECIPES := {
	"ember+ember": "draught", "dew+dew": "glass", "moss+moss": "sap",
	"dew+ember": "steam", "dew+moss": "haze", "ember+moss": "powder",
}
const TITLES := {draught = "Red Draught", glass = "Glass Skin", sap = "Slow Sap", steam = "Steam", haze = "Green Haze", powder = "Blast Powder"}
const GOOD := "damage to everyone, when you had time to prepare"
const BAD := "groups, and one friend who is hit hard"
## How this class deals with purple magic.
const CURE := "No cleanse. A Slow Sap (3+3) washes it off while it heals."
const TIPS := [
	["1.  Press two ingredients: Ember (1), Dew (2), Moss (3). The bottle goes to your belt, left of the spells.", "2.  Throw (4) the first bottle at a friend.   1+1 big heal    2+2 absorbs    3+3 heals over time", "For everyone:   1+2 heals the party    2+3 heals the party over time.   And 1+3 explodes among the enemies."],
	["New: Next Bottle (E) turns the belt.", "Throw a Glass Skin (2+2) at the tank when a Smash is coming."],
	["New: Uncork All (5) uses the whole belt at once. Fill it with Steam (1+2) before Toll.", "New: Philosopher's Stone (F): for 10 s, bottles for one friend also reach everyone else."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Throw a Glass Skin (2+2) before it does.",
	all = "Watch the list on the right. Have two Steam (1+2) on the belt when it lands.",
	last = "It gets worse every ring. Save Uncork All (5) and the Stone (F) for the last 30%.",
	bolt = "Keep a Red Draught (1+1) on the belt for hits like this.",
	other = "Never stand with an empty belt: mix whenever nothing needs you.",
}
const ANSWER := {heavy = ["dew"], all = ["uncork"]}
const WHY := {
	ember = "Ember: for %s",
	dew = "Dew: for %s",
	moss = "Moss: for %s",
	throw = "Throw it to %s",
	uncork = "Uncork All: everyone is hurt, use the whole belt",
	turn = "Next Bottle: a better one is waiting behind it",
	philo = "Philosopher's Stone: bottles now reach everyone",
}
const SPELLS := [
	{id = "ember", name = "Ember", key = KEY_1, on = "self", cast = 0.0, mana = 11, cd = 0.0,
		text = "Ember + Ember: heals {430}.\nEmber + Dew: heals the whole party for {170}.   Ember + Moss: 260 damage to every enemy."},
	{id = "dew", name = "Dew", key = KEY_2, on = "self", cast = 0.0, mana = 11, cd = 0.0,
		text = "Dew + Dew: absorbs {340} damage.\nDew + Ember: heals the whole party for {170}.   Dew + Moss: heals the whole party for {175} over 7 s."},
	{id = "moss", name = "Moss", key = KEY_3, on = "self", cast = 0.0, mana = 11, cd = 0.0,
		text = "Moss + Moss: heals {552} over 12 s and washes off a purple effect.\nMoss + Dew: heals the whole party for {175} over 7 s.   Moss + Ember: 260 damage to every enemy."},
	{id = "throw", name = "Throw", key = KEY_4, on = "friend", cast = 0.0, mana = 0, cd = 0.0,
		text = "Uses the first bottle on your belt. Costs nothing, and works while you walk."},
	{id = "uncork", name = "Uncork All", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 0, cd = 20.0,
		text = "Uses every bottle on your belt at once, 30% stronger. Each goes to whoever is lowest."},
	{id = "turn", name = "Next Bottle", key = KEY_E, since = 1, on = "self", cast = 0.0, mana = 0, cd = 0.0, off_gcd = true,
		text = "Moves the first bottle on your belt to the end."},
	{id = "philo", name = "Philosopher's Stone", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 65.0, off_gcd = true,
		text = "For 10 s, a bottle for one friend also works on everyone else, at 45%."},
]


static func pause() -> float:
	return 0.65


static func start(sim) -> void:
	sim.own = {mix = "", belt = [], stone = 0.0}


static func blocked(sim, id: String, _u) -> String:
	if id in ["ember", "dew", "moss"] and sim.own.belt.size() >= BELT:
		return "The belt is full"
	if id in ["throw", "uncork", "turn"] and sim.own.belt.is_empty():
		return "The belt is empty"
	return ""


static func tick(sim, dt: float) -> void:
	sim.own.stone -= dt


static func cure(sim, _u) -> Dictionary:
	var belt: Array = sim.own.belt
	if belt and belt[0] == "sap":
		return {id = "throw", left = 0.0}
	if "sap" in belt and sim.learned > 0:
		return {id = "turn", left = 0.0}
	# The first bottle has to go when nothing else fits on the belt.
	return {id = "throw" if belt.size() >= BELT or sim.learned == 0 and "sap" in belt else "moss", left = 0.0}


static func cleanse(sim, bot, u) -> bool:
	if sim.lowest().hp < sim.lowest().max_hp * 0.5 and "sap" not in sim.own.belt:
		return false
	var c := cure(sim, u)
	sim.own.wish = "sap"
	# A bottle that is only in the way goes to whoever is hurt.
	bot.do(sim, c.id, sim.lowest() if c.id == "throw" and sim.own.belt[0] != "sap" else u)
	return true


static func effect(sim, id: String, u) -> void:
	match id:
		"ember", "dew", "moss":
			if sim.own.mix == "":
				sim.own.mix = id
			else:
				var two := [sim.own.mix, id]
				two.sort()
				sim.own.belt.append(RECIPES["+".join(two)])
				sim.own.mix = ""
		"throw":
			var bottle: String = sim.own.belt.pop_front()
			_use(sim, bottle, u, 1.0)
			sim.own.thrown = sim.own.get("thrown", 0) + 1
			if sim.relic == "bottomless" and sim.own.thrown % 3 == 0:
				sim.own.belt.append(bottle)
		"turn":
			sim.own.belt.append(sim.own.belt.pop_front())
		"uncork":
			var belt: Array = sim.own.belt
			sim.own.belt = []
			for b in belt:
				_use(sim, b, sim.lowest(), 1.3)
		"philo":
			sim.own.stone = 10.0


static func _use(sim, bottle: String, u, strong: float) -> void:
	sim.events.append({t = "jump", from = sim.me, unit = sim.foe if bottle == "powder" and sim.foe else u, id = bottle})
	match bottle:
		"steam":
			sim.heal_all(170.0 * strong, "Steam")
		"haze":
			for p in sim.party:
				sim.hot(p, "haze", "Green Haze", 7.0, 25.0 * strong)
		"powder":
			if sim.foe and sim.foe.alive:
				for f in sim.foes:
					sim.my_damage(f, 260.0 * strong)
		_:
			for p in sim.party:
				var part := strong if p == u else strong * 0.45
				if p != u and sim.own.stone <= 0 or not p.alive:
					continue
				match bottle:
					"draught":
						sim.heal(p, 430.0 * part, "Red Draught")
					"glass":
						sim.absorb(p, 340.0 * part, 14.0)
					"sap":
						sim.hot(p, "sap", "Slow Sap", 12.0, 46.0 * part)
						sim.wash(p)


static func pips(sim) -> Dictionary:
	var title: String = "Your belt" if sim.own.mix == "" else sim.own.mix.capitalize() + " + ..."
	return {name = title, icons = sim.own.belt, most = BELT}


static func why(sim, id: String, _u) -> String:
	if id in ["ember", "dew", "moss"]:
		return WHY[id] % TITLES[sim.own.get("wish", "draught")]
	return WHY[id]


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var coming: Array = bot.coming(sim)
	var belt: Array = sim.own.belt
	var many: int = bot.hurt(sim, 0.8 if good else 0.65)
	if many >= 3 and belt.size() >= 2 and bot.hurt(sim, 0.6) >= 3:
		if bot.ok(sim, "philo", sim.me):
			bot.do(sim, "philo")
		if bot.ok(sim, "uncork", sim.me):
			bot.do(sim, "uncork")
			return
	# The most useful bottle now, and whom it is for.
	var wish := ""
	var target = low
	if many >= 3 and "steam" in belt:
		wish = "steam"
	elif health < (0.68 if good else 0.55) and "draught" in belt:
		wish = "draught"
	elif good and coming[0] and "glass" in belt and tank.alive:
		wish = "glass"
		target = tank
	elif health < 0.6 and "glass" in belt:
		wish = "glass"
	elif many >= 3 and "haze" in belt:
		wish = "haze"
	elif tank.alive and tank.hp < tank.max_hp * 0.9 and not tank.hots.has("sap") and "sap" in belt:
		wish = "sap"
		target = tank
	elif health < 0.45 and belt and belt[0] != "powder":
		wish = belt[0]
	elif "powder" in belt and health > 0.7 and sim.foes.filter(func(f): return f.alive).size() >= 3:
		wish = "powder"
	elif belt.size() == BELT and health > 0.85:
		wish = "powder" if "powder" in belt else ""
	if wish:
		if belt[0] != wish and sim.learned > 0:
			bot.do(sim, "turn")
			return
		bot.do(sim, "throw", target)
		return
	if belt.size() >= BELT:
		return
	# Otherwise fill the belt with what is missing.
	var need := "powder"
	if health < 0.5:
		need = "draught"
	elif belt.count("steam") < (2 if sim.learned == 2 else 0) or many >= 3:
		need = "steam"
	elif health > 0.85 and "glass" in belt and sim.foes.filter(func(f): return f.alive).size() >= 3:
		need = "powder"
	elif "glass" not in belt:
		need = "glass"
	elif "draught" not in belt:
		need = "draught"
	elif "sap" not in belt and not tank.hots.has("sap"):
		need = "sap"
	elif sim.mana < 400:
		return
	var parts: Array = RECIPES.find_key(need).split("+")
	var next: String = parts[0]
	if sim.own.mix in parts:
		parts.erase(sim.own.mix)
		next = parts[0]
	sim.own.wish = need
	bot.do(sim, next)
