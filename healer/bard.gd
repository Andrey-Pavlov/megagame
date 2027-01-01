extends "res://healer.gd"
## The Bard: three notes make a tune, and the chorus plays that tune for everyone.
## Notes on the beat are stronger.

const NAME := "Bard"
const ABOUT := "Play three notes, then the Chorus repeats them for everyone. Press on the beat to play them stronger."
const STRENGTH := 0.68  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const BEAT := 1.0
const LATE := 0.14     ## This far from the beat still counts as on it.
const COLORS := {warm = Color("8ff08a"), ward = Color("fff0b0"), sharp = Color("ff9d6a")}
## How this class deals with purple magic.
const CURE := "No cleanse. A Chorus (3) with all three different notes washes it off everyone."
const TIPS := [
	["1.  Notes: Warm (1) heals, Ward (2) protects, Sharp (E) hurts the enemy and gives back mana.", "2.  After three notes, the Chorus (3) plays all three for the whole party. You choose the mix.", "3.  The lines above the party meet on every beat. A note pressed right then is 40% stronger."],
	["New: Dissonance (R) breaks an enemy spell: a Smash, a Rot or a Shadow Bolt.", "New: Fermata (4): the next Chorus is played twice."],
	["New: Lullaby (5): enemies hit 35% softer for 6 s. Sing it while Toll is coming.", "New: Encore (F): for 10 s every note is also heard by the whole party.", "Before Toll play three Ward notes and the Chorus, after it three Warm notes."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Dissonance (R) breaks it or halves it, Ward (2) absorbs some.",
	all = "Watch the list on the right. Lullaby (5) or a Chorus of three Ward notes before it, Warm notes after.",
	last = "It gets worse every ring. Save Encore (F) for the last 30%.",
	bolt = "A few Ward notes (2) in quiet moments absorb most of it.",
	other = "Play on the beat, and use the Chorus (3) after every third note.",
}
const ANSWER := {heavy = ["dissonance", "ward"], all = ["lullaby", "chorus"]}
const WHY := {
	warm = "Warm note for %s: heals",
	ward = "Ward note for %s: absorbs the next hit",
	chorus = "Chorus: your three notes, for everyone",
	sharp = "Sharp note: hurts the enemy and gives back mana",
	lullaby = "Lullaby: enemies hit softer",
	dissonance = "Dissonance: break that spell",
	fermata = "Fermata: the next Chorus is played twice",
	encore = "Encore: everyone hears every note",
}
const SPELLS := [
	{id = "warm", name = "Warm Note", key = KEY_1, on = "friend", cast = 0.0, mana = 20, cd = 0.0,
		text = "Heals {110}. In the Chorus: heals everyone for {42}."},
	{id = "ward", name = "Ward Note", key = KEY_2, on = "friend", cast = 0.0, mana = 17, cd = 0.0,
		text = "Absorbs {105}. In the Chorus: absorbs {36} on everyone."},
	{id = "chorus", name = "Chorus", key = KEY_3, on = "self", cast = 0.0, mana = 0, cd = 0.0,
		text = "Needs three notes. Plays all three again for the whole party, free of mana. Three different notes also wash off purple effects."},
	{id = "fermata", name = "Fermata", key = KEY_4, since = 1, on = "self", cast = 0.0, mana = 0, cd = 18.0, off_gcd = true,
		text = "Your next Chorus is played twice."},
	{id = "lullaby", name = "Lullaby", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 30, cd = 20.0,
		text = "All enemies hit 35% softer for 6 s."},
	{id = "sharp", name = "Sharp Note", key = KEY_E, on = "foe", cast = 0.0, mana = 0, cd = 0.0,
		text = "60 damage and gives back 11 mana. In the Chorus: 65 damage, and a little healing for everyone."},
	{id = "dissonance", name = "Dissonance", key = KEY_R, since = 1, on = "self", cast = 0.0, mana = 10, cd = 24.0, off_gcd = true,
		text = "Breaks the most dangerous spell an enemy is casting. A boss only falters: the spell hits half as hard."},
	{id = "encore", name = "Encore", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 65.0, off_gcd = true,
		text = "For 10 s, the whole party also gets 45% of every Warm and Ward note."},
]


static func pause() -> float:
	return 0.8


static func beat() -> float:
	return BEAT


static func start(sim) -> void:
	sim.own = {notes = [], on_beat = false, soft = 0.0, encore = 0.0, beat = 0, twice = false}


static func blocked(sim, id: String, _u) -> String:
	if id == "dissonance" and worst(sim) == null:
		return "Nobody is casting"
	return "Play three notes first" if id == "chorus" and sim.own.notes.size() < 3 else ""


## The enemy with the spell that hurts most.
static func worst(sim):
	var f = null
	for e in sim.foes:
		if e.alive and e.cast and e.cast.kind != "zone" and (f == null or _harm(e.cast) > _harm(f.cast)):
			f = e
	return f


static func _harm(c: Dictionary) -> float:
	return c.damage * (4 if c.kind == "all" else 8 if c.kind == "magic" else 1)


## Seconds to the nearest beat.
static func off(sim) -> float:
	var t: float = fmod(sim.fight_time, BEAT)
	return minf(t, BEAT - t)


static func pressed(sim, id: String) -> void:
	if id in ["warm", "ward", "sharp", "chorus"]:
		sim.own.on_beat = off(sim) <= LATE


static func tick(sim, dt: float) -> void:
	sim.own.soft -= dt
	sim.own.encore -= dt
	var n := int(sim.fight_time / BEAT)
	if n != sim.own.beat:
		sim.own.beat = n
		sim.events.append({t = "beat", strong = n % 4 == 0})


static func incoming(sim, _u, amount: float) -> float:
	return amount * 0.65 if sim.own.soft > 0 else amount


## Three different notes, then the Chorus.
static func cure(sim, _u) -> Dictionary:
	var notes: Array = sim.own.notes
	var last: Array = notes.slice(-2)
	if notes.size() == 3 and notes[0] != notes[1] and notes[1] != notes[2] and notes[0] != notes[2]:
		return {id = "chorus", left = 0.0}
	if last.size() == 2 and last[0] == last[1]:
		last.pop_front()
	for n in ["sharp", "ward", "warm"]:
		if n not in last:
			return {id = n, left = 0.0}
	return {id = "warm", left = 0.0}


static func cleanse(sim, bot, u) -> bool:
	var c := cure(sim, u)
	if not bot.ok(sim, c.id, sim.foe if c.id == "sharp" else u):
		return false
	# The notes may go to whoever needs them, only the mix counts.
	bot.do(sim, c.id, sim.foe if c.id == "sharp" else sim.lowest())
	return true


static func effect(sim, id: String, u) -> void:
	var strong := 1.4 if sim.own.on_beat else 1.0
	if id in ["warm", "ward", "sharp", "chorus"]:
		sim.events.append({t = "note", id = id, good = sim.own.on_beat, unit = u})
	if id in COLORS:
		sim.own.notes.append(id)
		if sim.own.notes.size() > 3:
			sim.own.notes.pop_front()
	match id:
		"warm":
			sim.heal(u, 110.0 * strong, "Warm Note")
			if sim.own.encore > 0:
				sim.heal_all(110.0 * strong * 0.45, "Encore")
		"ward":
			sim.absorb_more(u, 105.0 * strong, 420.0, 12.0)
			if sim.own.encore > 0:
				for p in sim.party:
					if p != u and p.alive:
						sim.absorb_more(p, 47.0 * strong, 420.0, 12.0)
		"sharp":
			sim.my_damage(u, 60.0 * strong)
			sim.mana = minf(sim.MANA, sim.mana + 11.0 * strong)
		"chorus":
			var notes: Array = sim.own.notes
			if sim.relic == "golden_lute" and notes.count(notes[0]) == 3:
				notes = notes + notes
			if sim.own.twice:
				notes = notes + notes
				sim.own.twice = false
			if "warm" in notes and "ward" in notes and "sharp" in notes:
				for p in sim.party:
					sim.wash(p)
			sim.own.notes = []
			for note in notes:
				match note:
					"warm":
						sim.heal_all(42.0 * strong, "Chorus")
					"ward":
						for p in sim.party:
							if p.alive:
								sim.absorb_more(p, 36.0 * strong, 420.0, 12.0)
					"sharp":
						if sim.foe and sim.foe.alive:
							sim.my_damage(sim.foe, 65.0 * strong)
						sim.heal_all(25.0 * strong, "Chorus")
		"lullaby":
			sim.own.soft = 6.0
		"dissonance":
			var f = worst(sim)
			sim.events.append({t = "jump", from = sim.me, unit = f, id = id})
			if f.boss:
				f.cast.damage *= 0.5
			else:
				f.cast = {}
		"fermata":
			sim.own.twice = true
		"encore":
			sim.own.encore = 10.0


static func pips(sim) -> Dictionary:
	return {name = "Your tune", colors = sim.own.notes.map(func(n): return COLORS[n]), most = 3}


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var coming: Array = bot.coming(sim)
	if good and bot.ok(sim, "dissonance", sim.me) and (coming[0] or coming[1] < 2 or not sim.foes.any(func(f): return f.boss)):
		bot.do(sim, "dissonance")
	if bot.hurt(sim, 0.6 if good else 0.45) >= 3 and bot.ok(sim, "encore", sim.me):
		bot.do(sim, "encore")
	if good and coming[1] < 2.0 and bot.ok(sim, "lullaby", sim.me):
		bot.do(sim, "lullaby")
	elif bot.ok(sim, "chorus", sim.me) and health > 0.3:
		if bot.hurt(sim, 0.85) >= 2 and bot.ok(sim, "fermata", sim.me):
			bot.do(sim, "fermata")
		bot.do(sim, "chorus")
	elif health < (0.8 if good else 0.65):
		bot.do(sim, "warm", low)
	elif good and coming[0] and tank.alive and tank.shield < 300:
		bot.do(sim, "ward", tank)
	elif good and coming[1] < 4:
		bot.do(sim, "ward", low)
	elif health < 0.9 and sim.mana > 500:
		bot.do(sim, "warm", low)
	elif good and sim.mana > 800 and tank.alive and tank.shield < 200:
		bot.do(sim, "ward", tank)
	else:
		bot.do(sim, "sharp")
