extends "res://healer.gd"
## The Tinker: has heat instead of mana. Hotter tools heal more, until they blow up.

const NAME := "Tinker"
const ABOUT := "No mana, but heat. The hotter your tools, the stronger you heal. At 100 they blow up in your face."
const STRENGTH := 1.14  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
## How this class deals with purple magic.
const CURE := "No cleanse. Vent (3) with 50 heat or more blows it off everyone."
const TIPS := [
	["1.  Weld (1) and Big Patch (2) heal and make your tools hotter. Hot tools heal up to 60% more.", "2.  Vent (3) lets all heat out as healing for the whole party. The hotter, the more.", "3.  Never reach 100: everyone is hurt and you can't act for 3 s. Rivet Gun (E) cools you down."],
	["New: Coolant (4) takes away 45 heat at once.", "New: Plating (R) protects the tank, better with hot tools. Use it when a Smash is coming."],
	["New: Repair Drone (T) heals by itself. Shield Generator (5) protects everyone before Toll.", "New: Overdrive (F): for 8 s your tools are as hot as can be and can't blow up.", "Arrive at Toll hot, then Vent."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Plating (R) softens it, better with hot tools.",
	all = "Watch the list on the right. Shield Generator (5) before it, Vent (3) with a lot of heat after it.",
	last = "It gets worse every ring. Save Overdrive (F) for the last 30%.",
	bolt = "Weld (1) is instant. Two of them make up for it.",
	other = "Work between 50 and 90 heat: that is where your heals are strongest.",
}
const ANSWER := {heavy = ["plating", "weld"], all = ["generator", "vent"]}
const HOT := 50.0     ## From here on, Vent removes magic.
const WHY := {
	weld = "Weld %s: quick heal",
	patch = "Big Patch for %s: big heal",
	vent = "Vent: lets the heat out as healing for everyone",
	rivet = "Rivet Gun: hurts the enemy and cools you down",
	drone = "Repair Drone: heals by itself",
	coolant = "Coolant: you are about to blow up",
	plating = "Plating for %s: a heavy hit is coming",
	overdrive = "Overdrive: full power for 8 s",
	generator = "Shield Generator: protects everyone from what is coming",
}
const SPELLS := [
	{id = "weld", name = "Weld", key = KEY_1, on = "friend", cast = 0.0, mana = 0, cd = 0.0,
		text = "Heals {175} at once. 14 more heat."},
	{id = "patch", name = "Big Patch", key = KEY_2, on = "friend", cast = 1.3, mana = 0, cd = 0.0,
		text = "Heals {300}. 19 more heat."},
	{id = "vent", name = "Vent", key = KEY_3, on = "self", cast = 0.0, mana = 0, cd = 7.0,
		text = "Needs 30 heat. Lets everything out: heals the whole party for up to {260} at full heat. From 50 heat on, the steam also blows off purple effects."},
	{id = "coolant", name = "Coolant", key = KEY_4, since = 1, on = "self", cast = 0.0, mana = 0, cd = 20.0, off_gcd = true,
		text = "45 less heat, at once."},
	{id = "generator", name = "Shield Generator", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 0, cd = 30.0,
		text = "Absorbs {170} on everyone for 10 s. 20 more heat."},
	{id = "rivet", name = "Rivet Gun", key = KEY_E, on = "foe", cast = 0.0, mana = 0, cd = 0.0,
		text = "80 damage. 9 less heat."},
	{id = "plating", name = "Plating", key = KEY_R, since = 1, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true, guards = true,
		text = "For 8 s the friend takes 30% less damage, up to 70% less when your tools are hot."},
	{id = "overdrive", name = "Overdrive", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 65.0, off_gcd = true,
		text = "For 8 s your heals are at full strength and you can't blow up. Ends with 50 heat."},
	{id = "drone", name = "Repair Drone", key = KEY_T, since = 2, on = "self", cast = 0.0, mana = 0, cd = 18.0,
		text = "For 14 s, heals whoever is lowest for {75} every 1.5 s. 10 more heat."},
]


static func start(sim) -> void:
	sim.own = {heat = 20.0, drive = 0.0, totems = []}


static func power(sim, _u, from: String) -> float:
	if from in ["Vent", "Repair Drone"]:
		return 1.0
	return 1.6 if sim.own.drive > 0 else 1.0 + 0.006 * sim.own.heat


static func blocked(sim, id: String, _u) -> String:
	return "Not hot enough" if id == "vent" and sim.own.heat < 30 else ""


static func _warm(sim, heat: float) -> void:
	if sim.own.drive > 0:
		return
	sim.own.heat = maxf(0, sim.own.heat + heat)
	if sim.own.heat >= 100:
		sim.own.heat = 30.0
		sim.gcd = 3.0
		sim.queued = {}
		sim.events.append({t = "stones", pos = sim.me.pos, r = 60.0})
		sim.events.append({t = "no", text = "Overheated!"})
		if sim.relic == "valve":
			sim.gcd = 1.2
			sim.heal_all(230.0, "Vent")
			return
		for p in sim.party:
			if p.alive:
				sim.lose(p, 90.0, "Your tools")


static func tick(sim, dt: float) -> void:
	if sim.own.drive > 0:
		sim.own.drive -= dt
		sim.own.heat = 95.0
		if sim.own.drive <= 0:
			sim.own.heat = 50.0
	sim.own.heat = maxf(0, sim.own.heat - 3.0 * dt)
	for t in sim.own.totems:
		t.left -= dt
		t.tick -= dt
		t.pos = t.pos.lerp(sim.me.pos + Vector2(-34, -26), minf(1, dt * 4))
		if t.tick <= 0:
			t.tick += t.every
			var low = sim.lowest()
			if low:
				sim.events.append({t = "jump", from = t, unit = low, id = "drone"})
				sim.heal(low, 75.0, "Repair Drone")
	sim.own.totems = sim.own.totems.filter(func(t): return t.left > 0)


static func cure(sim, _u) -> Dictionary:
	if sim.own.heat >= HOT or sim.cds.vent > 0:
		return {id = "vent", left = sim.cds.vent}
	return {id = "weld", left = 0.0}


static func cleanse(sim, bot, u) -> bool:
	if sim.cds.vent > 4:
		return false
	var c := cure(sim, u)
	if not bot.ok(sim, c.id, sim.lowest()):
		return false
	bot.do(sim, c.id, sim.lowest())
	return true


static func effect(sim, id: String, u) -> void:
	match id:
		"weld":
			sim.heal(u, 175.0, "Weld")
			_warm(sim, 14.0)
		"patch":
			sim.heal(u, 300.0, "Big Patch")
			_warm(sim, 19.0)
		"vent":
			sim.heal_all(2.6 * sim.own.heat, "Vent")
			if sim.own.heat >= HOT:
				for p in sim.party:
					sim.wash(p)
			if sim.own.drive <= 0:
				sim.own.heat = 0.0
		"rivet":
			sim.my_damage(u, 80.0)
			_warm(sim, -9.0)
		"drone":
			sim.own.totems = [{id = id, pos = sim.me.pos, left = 14.0, total = 14.0, tick = 1.0, every = 1.5, r = 0.0}]
			_warm(sim, 10.0)
		"coolant":
			_warm(sim, -45.0)
		"plating":
			sim.guard(u, 8.0, 0.3 + 0.004 * sim.own.heat)
		"overdrive":
			sim.own.drive = 8.0
		"generator":
			for p in sim.party:
				if p.alive:
					sim.absorb(p, 170.0, 10.0)
			_warm(sim, 20.0)


static func bar(sim) -> Dictionary:
	var h: float = sim.own.heat
	return {text = "%d heat" % h, part = h / 100.0, color = Color("d8a23c").lerp(Color("ff3a20"), clampf((h - 50) / 40, 0, 1))}


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var heat: float = sim.own.heat
	var free: bool = sim.own.drive > 0
	guard_tank(sim, bot, tank, "plating")
	if bot.hurt(sim, 0.6 if good else 0.45) >= 3 and bot.ok(sim, "overdrive", sim.me):
		bot.do(sim, "overdrive")
	if heat > 80 and not free and health < 0.7 and bot.ok(sim, "coolant", sim.me):
		bot.do(sim, "coolant")
		heat -= 45
	if bot.hurt(sim, 0.85 if good else 0.65) >= 3 and heat > (55 if good else 35) and bot.ok(sim, "vent", sim.me):
		bot.do(sim, "vent")
	elif (bot.coming(sim)[1] < 2.0 or bot.hurt(sim, 0.6) >= 3) and (heat < 78 or free) and bot.ok(sim, "generator", sim.me):
		bot.do(sim, "generator")
	elif health < 0.95 and (heat < 85 or free) and bot.ok(sim, "drone", sim.me):
		bot.do(sim, "drone")
	elif health < 0.5 and (heat < 84 or free):
		bot.do(sim, "weld", low)
	elif health < (0.8 if good else 0.65) and (heat < 79 or free) and bot.still(sim):
		bot.do(sim, "patch", low)
	elif health < 0.88 and (heat < 60 or free):
		bot.do(sim, "weld", low)
	elif heat > 75 and bot.ok(sim, "vent", sim.me) and health < 0.95:
		bot.do(sim, "vent")
	else:
		bot.do(sim, "rivet")
