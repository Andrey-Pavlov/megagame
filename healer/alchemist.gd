extends "res://healer.gd"
## The Alchemist: mixes two ingredients into a bottle, and throws every bottle with its own key.
## No spell has a pause after it. The pouch of ingredients is the limit instead, and bottles that waited are stronger.

const NAME := "Alchemist"
const ABOUT := "Mix two ingredients into a bottle, throw it with its own key. Bottles mixed ahead ripen and work much better."
const STRENGTH := 0.98  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const BELT := 4
const POUCH := 10
const GROW := 1.0      ## Seconds until the pouch gets one more ingredient.
const RIPE := 6.0      ## Seconds on the belt until a bottle is ripe.
const BETTER := 1.5    ## What a ripe bottle is worth.
const SHARE := 0.45    ## What others get of a bottle for one friend when everything is uncorked.
const HERBS := ["ember", "dew", "moss"]
## Ingredients in the order of the alphabet.
const RECIPES := {
	"ember+ember": "draught", "dew+dew": "glass", "moss+moss": "sap",
	"dew+ember": "steam", "dew+moss": "haze", "ember+moss": "powder",
}
const GOOD := "damage to everyone, when you had time to prepare"
const BAD := "groups, and one friend who is hit hard"
## How this class deals with purple magic.
const CURE := "Slow Sap (Q) washes it off while it heals. Mix it from Moss + Moss (3, 3)."
const TIPS := [
	["1.  Mix: press Ember (1) twice. Now you have a Red Draught. Throw it with (4): a big heal.", "2.  Every other bottle has its own key too. A key without a bottle shows what you need, like 1+2 for Steam (5).", "3.  A bottle that waits 6 s on your belt turns gold: it is ripe and half again as strong. So mix before you need it!"],
	["New: Glass Skin (R), from Dew + Dew. Have a ripe one ready when a Smash is coming.", "New: Blast Powder (E), from Ember + Moss, hits every enemy."],
	["New: Uncork All (F) uses the whole belt at once, and everyone gets a part of every bottle. Fill your belt for it.", "New: Green Haze (T), from Dew + Moss, heals everyone over time. Throw it before Toll."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Keep a ripe Glass Skin (R) for it.",
	all = "Watch the list on the right. Have two ripe Steam (5) on the belt when it lands.",
	last = "It gets worse every ring. Save Uncork All (F) with a full, ripe belt for the last 30%.",
	bolt = "Keep a ripe Red Draught (4) on the belt for hits like this.",
	other = "Never stand with an empty belt: mix whenever nobody needs you, so that bottles are ripe in time.",
}
const ANSWER := {heavy = ["dew"], all = ["steam"]}
const WHY := {
	ember = "Ember: for %s",
	dew = "Dew: for %s",
	moss = "Moss: for %s",
	draught = "Red Draught to %s: a big heal",
	steam = "Steam: heals everyone",
	sap = "Slow Sap to %s: heals for a long time",
	powder = "Blast Powder: hits every enemy",
	glass = "Glass Skin to %s: takes the next hit",
	haze = "Green Haze: heals everyone over time",
	uncork = "Uncork All: everyone is hurt, use the whole belt",
}
const SPELLS := [
	{id = "ember", name = "Ember", key = KEY_1, on = "self", cast = 0.0, mana = 0, herb = true, cd = 0.0, off_gcd = true,
		text = "An ingredient. Ember + Ember: Red Draught.\nEmber + Dew: Steam.\nEmber + Moss: Blast Powder."},
	{id = "dew", name = "Dew", key = KEY_2, on = "self", cast = 0.0, mana = 0, herb = true, cd = 0.0, off_gcd = true,
		text = "An ingredient. Dew + Dew: Glass Skin.\nDew + Ember: Steam.\nDew + Moss: Green Haze."},
	{id = "moss", name = "Moss", key = KEY_3, on = "self", cast = 0.0, mana = 0, herb = true, cd = 0.0, off_gcd = true,
		text = "An ingredient. Moss + Moss: Slow Sap.\nMoss + Dew: Green Haze.\nMoss + Ember: Blast Powder."},
	{id = "draught", name = "Red Draught", key = KEY_4, on = "friend", cast = 0.0, mana = 0, bottle = true, cd = 0.0, off_gcd = true,
		text = "Heals {430}. A ripe one heals {645}."},
	{id = "steam", name = "Steam", key = KEY_5, on = "self", cast = 0.0, mana = 0, bottle = true, cd = 0.0, off_gcd = true,
		text = "Heals the whole party for {170}. A ripe one heals {255}."},
	{id = "sap", name = "Slow Sap", key = KEY_Q, on = "friend", cast = 0.0, mana = 0, bottle = true, cures = true, cd = 0.0, off_gcd = true,
		text = "Removes a purple effect and heals {552} over 12 s. A ripe one heals {828}."},
	{id = "powder", name = "Blast Powder", key = KEY_E, since = 1, on = "foe", cast = 0.0, mana = 0, bottle = true, cd = 0.0, off_gcd = true,
		text = "260 damage to every enemy. A ripe one does 390."},
	{id = "glass", name = "Glass Skin", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, bottle = true, cd = 0.0, off_gcd = true,
		text = "Absorbs {340} damage. A ripe one absorbs {510}."},
	{id = "uncork", name = "Uncork All", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true,
		text = "Uses every bottle on your belt at once. Bottles for one friend go to whoever is lowest, and everyone else gets 45% of them too."},
	{id = "haze", name = "Green Haze", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 0, bottle = true, cd = 0.0, off_gcd = true,
		text = "Heals the whole party for {300} over 8 s. A ripe one heals {450}."},
]


static func ripens(sim) -> float:
	return 4.0 if sim.wears(2) else RIPE


static func belt_size(sim) -> int:
	return 5 if sim.wears(3) else BELT


static func start(sim) -> void:
	# belt: [{id, age}], the oldest first.
	sim.own = {mix = "", belt = [], pouch = float(POUCH)}


static func _makes(a: String, b: String) -> String:
	var two := [a, b]
	two.sort()
	return RECIPES["+".join(two)]


static func _name(bottle: String) -> String:
	return SPELLS.filter(func(s): return s.id == bottle)[0].name


static func recipe(id: String) -> Array:
	var r = RECIPES.find_key(id)
	var parts: Array = Array(r.split("+")) if r else []
	parts.sort_custom(func(a, b): return HERBS.find(a) < HERBS.find(b))
	return parts


static func has(sim, bottle: String) -> bool:
	return sim.own.belt.any(func(b): return b.id == bottle)


static func ripe(sim, bottle: String) -> bool:
	return sim.own.belt.any(func(b): return b.id == bottle and b.age >= ripens(sim))


static func blocked(sim, id: String, _u) -> String:
	if id in HERBS:
		if sim.own.belt.size() >= belt_size(sim):
			return "Your belt is full: throw a bottle"
		if sim.own.pouch < 1:
			return "Your pouch is empty"
		if sim.own.mix:
			var s: Dictionary = sim.spell(_makes(sim.own.mix, id))
			if s.get("since", 0) > sim.learned:
				return "You learn %s in fight %d" % [s.name, s.since + 1]
	elif id == "uncork":
		return "Your belt is empty" if sim.own.belt.is_empty() else ""
	elif not has(sim, id):
		return "No %s on your belt: mix %s" % [_name(id), " + ".join(recipe(id).map(_name))]
	return ""


static func tick(sim, dt: float) -> void:
	sim.own.pouch = minf(POUCH, sim.own.pouch + dt / GROW / (0.92 if "quick" in sim.kit.fx else 1.0))
	for b in sim.own.belt:
		b.age += dt


static func effect(sim, id: String, u) -> void:
	if id in HERBS:
		sim.own.pouch -= 1
		if sim.own.mix == "":
			sim.own.mix = id
		else:
			sim.own.belt.append({id = _makes(sim.own.mix, id), age = 0.0})
			sim.own.mix = ""
	elif id == "uncork":
		var belt: Array = sim.own.belt
		sim.own.belt = []
		for b in belt:
			_use(sim, b, sim.lowest(), true)
	else:
		# The oldest one of its kind goes first.
		for b in sim.own.belt:
			if b.id == id:
				sim.own.belt.erase(b)
				_use(sim, b, u, false)
				sim.own.thrown = sim.own.get("thrown", 0) + 1
				if sim.relic == "bottomless" and sim.own.thrown % 3 == 0:
					sim.own.belt.append({id = id, age = 0.0})
				break


static func _use(sim, b: Dictionary, u, all: bool) -> void:
	var strong := BETTER if b.age >= ripens(sim) else 1.0
	sim.events.append({t = "jump", from = sim.me, unit = sim.foe if b.id == "powder" and sim.foe else u, id = b.id})
	match b.id:
		"steam":
			sim.heal_all(170.0 * strong, "Steam")
		"haze":
			for p in sim.party:
				sim.hot(p, "haze", "Green Haze", 8.0, 37.5 * strong)
		"powder":
			if sim.foe and sim.foe.alive:
				for f in sim.foes:
					sim.my_damage(f, 260.0 * strong)
		_:
			for p in sim.party:
				var part := strong if p == u else strong * SHARE
				if p != u and not all or not p.alive:
					continue
				match b.id:
					"draught":
						sim.heal(p, 430.0 * part, "Red Draught")
					"glass":
						sim.absorb(p, 340.0 * part, 14.0)
					"sap":
						sim.hot(p, "sap", "Slow Sap", 12.0, 46.0 * part)
						sim.wash(p)


static func cure(sim, _u) -> Dictionary:
	if has(sim, "sap"):
		return {id = "sap", left = 0.0}
	# The belt is full of other things: one of them has to go.
	return {id = sim.own.belt[0].id if sim.own.belt.size() >= belt_size(sim) else "moss", left = 0.0}


static func cleanse(sim, bot, u) -> bool:
	var low = sim.lowest()
	if low.hp < low.max_hp * 0.5 and not has(sim, "sap"):
		return false
	var c := cure(sim, u)
	sim.own.wish = "sap"
	if sim.own.mix and c.id == "moss" and sim.own.mix != "moss" and not bot.ok(sim, "moss", sim.me):
		return false
	bot.do(sim, c.id, u if c.id == "sap" else sim.foe if c.id == "powder" else low)
	return true


static func answers(sim, kind: String) -> Array:
	if kind == "heavy":
		return ["glass"] if has(sim, "glass") else ["dew"]
	return (["steam"] if has(sim, "steam") else []) + (["haze"] if has(sim, "haze") else []) + (["uncork"] if sim.own.belt.size() > 2 else []) + ["ember"]


static func pips(sim) -> Dictionary:
	return {name = "Your belt" if sim.own.belt else "Your belt is empty", icons = sim.own.belt.map(func(b): return b.id),
		parts = sim.own.belt.map(func(b): return minf(1, b.age / ripens(sim))), most = belt_size(sim)}


## After the first ingredient, every ingredient shows the bottle it would make.
static func face(sim, s: Dictionary) -> Array:
	if s.id in HERBS and sim.own.mix:
		var bottle: Dictionary = sim.spell(_makes(sim.own.mix, s.id))
		return [bottle.id, "%s makes %s" % [s.name, bottle.name], bottle.text]
	if s.has("bottle"):
		var need: String = " + ".join(recipe(s.id).map(_name))
		return [s.id, s.name, s.text + ("\nReady, and it gets ripe after %d s on your belt." % ripens(sim) + "" if has(sim, s.id) and not ripe(sim, s.id) else "\nReady and ripe!" if ripe(sim, s.id) else "\nMix it first: %s." % need)]
	return [s.id, s.name, s.text]


static func badge(sim, id: String) -> String:
	var n: int = sim.own.belt.filter(func(b): return b.id == id).size()
	return "x%d" % n if n > 1 else ""


static func lessons(sim, knows: Callable) -> Array:
	var list := []
	var low = sim.lowest()
	var belt: Array = sim.own.belt
	if sim.fight_time > 0.8 and belt.is_empty() and sim.own.mix == "":
		list.append({name = "first", id = "ember", target = sim.me, text = "Two ingredients make a bottle. Start with an Ember."})
	if sim.own.mix == "ember":
		list.append({name = "second", id = "ember", target = sim.me, text = "Now your first three keys show what comes out. Another Ember makes a Red Draught, a big heal."})
	if ripe(sim, belt[0].id) if belt else false:
		list.append({name = "ripe", id = "", target = sim.me, text = "Your bottle turned gold: it is ripe, and half again as strong. That is why you mix before anyone is hurt. Four bottles fit on your belt."})
	if has(sim, "draught") and low.hp < low.max_hp * 0.7:
		list.append({name = "throw", id = "draught", target = low, text = "%s is hurt. Every bottle has its own key: throw the Red Draught."})
	if sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.8).size() >= 3 and sim.own.mix == "" and belt.size() < belt_size(sim):
		list.append({name = "steam", id = "ember", target = sim.me, text = "Several friends are hurt. Mix Ember and Dew into Steam: it heals everyone. The key of Steam shows its recipe."} if not has(sim, "steam") else
			{name = "steam", id = "steam", target = sim.me, text = "Several friends are hurt. Steam heals everyone at once."})
	for p in sim.party:
		if p.alive and p.magic and knows.call(p.magic.name) and sim.clear(p) and has(sim, "sap"):
			list.append({name = "sap", id = "sap", target = p, text = "Purple magic eats %s's health. Slow Sap washes it off."})
	return list


static func bar(sim) -> Dictionary:
	return {text = "%d ingredients" % sim.own.pouch, part = sim.own.pouch / POUCH, color = Color("6f9a3c")}


static func why(sim, id: String, _u) -> String:
	return WHY[id] % _name(sim.own.get("wish", "draught")) if id in HERBS else WHY[id]


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var coming: Array = bot.coming(sim)
	var belt: Array = sim.own.belt
	var many: int = bot.hurt(sim, 0.8 if good else 0.65)
	var crowd: bool = sim.foes.filter(func(f): return f.alive).size() >= 3
	if many >= 3 and belt.size() >= 3 and bot.hurt(sim, 0.6) >= 3 and bot.ok(sim, "uncork", sim.me):
		bot.do(sim, "uncork")
		return
	# The most useful bottle now, and whom it is for.
	var wish := ""
	var target = low
	if many >= 3 and has(sim, "steam"):
		wish = "steam"
	elif health < (0.68 if good else 0.55) and has(sim, "draught"):
		wish = "draught"
	elif good and coming[0] and has(sim, "glass") and tank.alive and tank.shield < 100:
		wish = "glass"
		target = tank
	elif health < 0.6 and has(sim, "glass"):
		wish = "glass"
	elif has(sim, "haze") and not low.hots.has("haze") and (bot.hurt(sim, 0.9) >= 3 or good and coming[1] < 2.0):
		wish = "haze"
	elif health < 0.45 and has(sim, "sap"):
		wish = "sap"
	elif tank.alive and tank.hp < tank.max_hp * 0.9 and not tank.hots.has("sap") and ripe(sim, "sap"):
		wish = "sap"
		target = tank
	elif has(sim, "powder") and health > 0.7 and (crowd or ripe(sim, "powder")):
		wish = "powder"
	if wish:
		bot.do(sim, wish, sim.foe if wish == "powder" else target)
		return
	if belt.size() >= belt_size(sim):
		return
	# Otherwise fill the belt with what is missing.
	var count := func(id): return belt.filter(func(b): return b.id == id).size()
	var need := "draught"
	if health < 0.5:
		need = "draught"
	elif many >= 3 or count.call("steam") < 1:
		need = "steam"
	elif sim.learned > 1 and not has(sim, "haze") and not low.hots.has("haze") and bot.hurt(sim, 0.9) >= 3:
		need = "haze"
	elif sim.learned > 0 and health > 0.85 and has(sim, "glass") and (crowd or belt.size() == 3):
		need = "powder"
	elif sim.learned > 0 and not has(sim, "glass"):
		need = "glass"
	elif not has(sim, "draught"):
		need = "draught"
	elif not has(sim, "sap") and not tank.hots.has("sap"):
		need = "sap"
	elif count.call("steam") < 2:
		need = "steam"
	var parts := recipe(need)
	var next: String = parts[0]
	if sim.own.mix in parts:
		next = parts[1] if sim.own.mix == parts[0] else parts[0]
	if not bot.ok(sim, next, sim.me):
		next = sim.own.mix if sim.own.mix else next
	sim.own.wish = need
	bot.do(sim, next)
