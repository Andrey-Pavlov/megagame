extends "res://healer.gd"
## The Tarot Reader: plays from a hand of three cards and has to make the best of them.

const NAME := "Tarot Reader"
const ABOUT := "You hold three cards and never know what comes next. Make the best of your hand."
const STRENGTH := 0.96  ## All healing and absorbing, set by balance.gd. {Numbers} in texts follow it.
const DECK := ["sun", "sun", "sun", "star", "star", "tower", "tower", "cups", "cups", "cups", "swords", "swords", "wheel", "hanged", "hanged"]
const CARDS := {
	sun = ["The Sun", "Heals {310}."],
	star = ["The Star", "Heals {480} over 12 s and takes a purple effect away."],
	tower = ["The Tower", "Absorbs {310} damage."],
	cups = ["Three of Cups", "Heals the whole party for {175}."],
	swords = ["Ace of Swords", "150 damage to every enemy, and heals the whole party for {70}."],
	hanged = ["The Hanged Man", "For 7 s the friend takes 60% less damage. Takes a purple effect away."],
	wheel = ["Wheel of Fortune", "Heals {240}, and you draw a whole new hand."],
}
const GOOD := "mixed damage, bosses with many tricks"
const BAD := "groups that hit hard from the first second"
## How this class deals with purple magic.
const CURE := "No cleanse. The Star and the Hanged Man take it away. None in your hand? Shuffle (4)."
const TIPS := [
	["1.  Keys 1, 2 and 3 play the cards you hold. The played card is replaced by a new one.", "2.  Sun: big heal.   Star: over time.   Tower: absorbs.   Cups: everyone.   Swords: damage.   Hanged Man: protects.", "3.  Bad hand? Shuffle (4) draws three new ones. Keep a Cups for when many are hurt."],
	["New: Omen (E) hurts the enemy and brings back mana.", "Keep a Hanged Man or a Tower for the tank when a Smash is coming."],
	["New: Fortune (5) always finds a Three of Cups. Double Fate (R): your next card works twice. Both for Toll.", "New: The World (F) plays your whole hand for everyone at once."],
]
const HINTS := {
	heavy = "It shows on the party frame before it lands. Keep a Hanged Man or a Tower for it.",
	all = "Watch the list on the right. Fortune (5) finds a Cups, and Double Fate (R) doubles it.",
	last = "It gets worse every ring. Save The World (F) and Double Fate (R) for the last 30%.",
	bolt = "Keep a Sun in your hand for hits like this.",
	other = "Don't wait for the perfect card. Shuffle (4) costs almost nothing.",
}
const ANSWER := {heavy = [], all = []}
const WHY := {
	card1 = "", card2 = "", card3 = "",
	shuffle = "Shuffle: you need better cards now",
	twice = "Double Fate: the next card works twice",
	fortune = "Fortune: several friends are hurt, find a Three of Cups",
	omen = "Omen: nobody needs a card, so hurt the enemy",
	world = "The World: your whole hand, for everyone",
}
const SPELLS := [
	{id = "card1", name = "Left card", key = KEY_1, on = "friend", cast = 0.0, mana = 24, cd = 0.0, text = ""},
	{id = "card2", name = "Middle card", key = KEY_2, on = "friend", cast = 0.0, mana = 24, cd = 0.0, text = ""},
	{id = "card3", name = "Right card", key = KEY_3, on = "friend", cast = 0.0, mana = 24, cd = 0.0, text = ""},
	{id = "shuffle", name = "Shuffle", key = KEY_4, on = "self", cast = 0.0, mana = 5, cd = 2.5,
		text = "Puts your hand back and draws three new cards."},
	{id = "fortune", name = "Fortune", key = KEY_5, since = 2, on = "self", cast = 0.0, mana = 0, cd = 16.0, off_gcd = true,
		text = "Your most useless card becomes a Three of Cups, which heals the whole party."},
	{id = "omen", name = "Omen", key = KEY_E, since = 1, on = "foe", cast = 1.2, mana = 0, cd = 0.0,
		text = "100 damage, and brings back 20 mana."},
	{id = "twice", name = "Double Fate", key = KEY_R, since = 2, on = "self", cast = 0.0, mana = 0, cd = 15.0, off_gcd = true,
		text = "Your next card works twice."},
	{id = "world", name = "The World", key = KEY_F, since = 2, on = "self", cast = 0.0, mana = 0, cd = 60.0,
		text = "Plays all three cards for every friend at once, and you draw a new hand."},
]


static func start(sim) -> void:
	sim.own = {deck = [], hand = [], twice = false}
	_fill(sim)


static func _fill(sim) -> void:
	while sim.own.hand.size() < 3:
		sim.own.hand.append(_draw(sim))


static func _draw(sim) -> String:
	if sim.own.deck.is_empty():
		sim.own.deck = DECK.duplicate()
	return sim.own.deck.pop_at(sim.rng.randi() % sim.own.deck.size())


## What a key shows now: [picture, name, text]
static func face(sim, s: Dictionary) -> Array:
	if s.id.begins_with("card"):
		var c: String = sim.own.hand[int(s.id[4]) - 1]
		return [c, CARDS[c][0], CARDS[c][1]]
	return [s.id, s.name, s.text]


static func answers(sim, kind: String) -> Array:
	var list := []
	for i in 3:
		if sim.own.hand[i] in (["hanged", "tower"] if kind == "heavy" else ["cups"]):
			list.append("card%d" % (i + 1))
	return list + (["shuffle"] if kind == "heavy" else ["fortune", "world"])


static func why(sim, id: String, _u) -> String:
	if id.begins_with("card"):
		var c: String = sim.own.hand[int(id[4]) - 1]
		return CARDS[c][0] + (": everyone is hurt" if c == "cups" else ": hurts the enemy" if c == "swords" else " for %s")
	return WHY[id]


static func cure(sim, _u) -> Dictionary:
	for c in ["star", "hanged"]:
		if c in sim.own.hand:
			return {id = "card%d" % (sim.own.hand.find(c) + 1), left = 0.0}
	return {id = "shuffle", left = sim.cds.shuffle}


static func cleanse(sim, bot, u) -> bool:
	var c := cure(sim, u)
	if not bot.ok(sim, c.id, u) or c.id == "shuffle" and (sim.lowest().hp < sim.lowest().max_hp * 0.6 or "cups" in sim.own.hand and bot.hurt(sim, 0.8) >= 3):
		return false
	bot.do(sim, c.id, u)
	return true


static func effect(sim, id: String, u) -> void:
	if id.begins_with("card"):
		var n := int(id[4]) - 1
		var card: String = sim.own.hand[n]
		sim.own.hand[n] = _draw(sim)
		var again: bool = sim.wears(3) and sim.own.get("last", "") == card
		# The third one in a row starts over.
		sim.own.last = "" if again else card
		if again and not sim.own.twice:
			sim.own.twice = true
			sim.events.append({t = "twice", unit = sim.me})
		for i in 2 if sim.own.twice else 1:
			_play(sim, card, u)
		sim.own.twice = false
		sim.own.played = sim.own.get("played", 0) + 1
		if sim.relic == "fool" and sim.own.played % 5 == 0:
			# It already worked on one friend, now on the others.
			if card in ["cups", "swords"]:
				_play(sim, card, sim.me)
			elif card != "wheel":
				for p in sim.party:
					if p.alive and p != u:
						_play(sim, card, p)
		return
	match id:
		"shuffle":
			sim.own.hand = []
			_fill(sim)
			if sim.wears(2) and "sun" not in sim.own.hand and "cups" not in sim.own.hand:
				sim.own.hand[0] = "sun" if sim.rng.randf() < 0.5 else "cups"
		"fortune":
			var worst := 0
			for c in ["cups", "sun", "hanged", "tower", "star", "wheel", "swords"]:
				if c in sim.own.hand:
					worst = sim.own.hand.find(c)
			sim.own.hand[worst] = "cups"
		"twice":
			sim.own.twice = true
		"omen":
			sim.my_damage(u, 100.0)
			sim.mana = minf(sim.MANA, sim.mana + 20)
		"world":
			var hand: Array = sim.own.hand
			sim.own.hand = []
			_fill(sim)
			for c in hand:
				if c in ["cups", "swords"]:
					_play(sim, c, sim.me)
					_play(sim, c, sim.me)
				else:
					for p in sim.party:
						if p.alive:
							_play(sim, c, p)


static func _play(sim, card: String, u) -> void:
	sim.events.append({t = "jump", from = sim.me, unit = sim.foe if card == "swords" and sim.foe else u, id = card})
	match card:
		"sun":
			sim.heal(u, 310.0, "The Sun")
		"star":
			# Played twice, it lasts twice as long.
			var more: float = u.hots.star.left if u.hots.has("star") and sim.own.twice else 0.0
			sim.hot(u, "star", "The Star", 12.0 + more, 40.0)
			sim.wash(u)
		"tower":
			sim.absorb_more(u, 310.0, 620.0, 15.0)
		"hanged":
			sim.guard(u, 14.0 if sim.own.twice else 7.0, 0.6)
			sim.wash(u)
		"cups":
			sim.heal_all(175.0, "Three of Cups")
		"swords":
			if sim.foe and sim.foe.alive:
				for f in sim.foes:
					sim.my_damage(f, 150.0)
			sim.heal_all(70.0, "Ace of Swords")
		"wheel":
			sim.heal(u, 240.0, "Wheel of Fortune")
			sim.own.hand = []
			_fill(sim)


static func plan(sim, bot, low, tank) -> void:
	var good: bool = bot.style == "good"
	var health: float = low.hp / low.max_hp
	var hand: Array = sim.own.hand
	var coming: Array = bot.coming(sim)
	var many: int = bot.hurt(sim, 0.82 if good else 0.65)
	if bot.hurt(sim, 0.55 if good else 0.4) >= 3 and bot.ok(sim, "world", sim.me) and (not good or "cups" in hand or "sun" in hand):
		bot.do(sim, "world")
		return
	if many >= 3 and "cups" not in hand and bot.ok(sim, "fortune", sim.me):
		bot.do(sim, "fortune")
		hand = sim.own.hand
	# [how much it helps, card, whom]
	var best := [0.0, -1, low]
	for i in 3:
		var use := 0.0
		var target = low
		match hand[i]:
			"sun":
				use = 1.0 - health + (0.1 if health < 0.65 else -0.25)
			"cups":
				use = 0.28 * many if many >= 3 else 0.0
			"star":
				if tank.alive and not tank.hots.has("star") and tank.hp < tank.max_hp * 0.92:
					use = 0.3
					target = tank
				elif health < 0.85 and not low.hots.has("star"):
					use = 0.25
			"tower":
				if good and coming[0] and tank.alive:
					use = 0.7
					target = tank
				elif health < 0.6:
					use = 0.45
			"hanged":
				if good and coming[0] and tank.alive:
					use = 0.8
					target = tank
				elif health < 0.4:
					use = 0.3
			"wheel":
				use = 0.9 - health
			"swords":
				use = 0.15 if many < 3 else 0.2
				if sim.foes.filter(func(f): return f.alive).size() >= 3:
					use += 0.15
		if use > best[0]:
			best = [use, i, target]
	if best[1] >= 0 and best[0] > 0.1 and (best[0] >= 0.2 or sim.mana > 500):
		if hand[best[1]] in ["cups", "sun"] and bot.hurt(sim, 0.7) >= 2 and bot.ok(sim, "twice", sim.me):
			bot.do(sim, "twice")
		if (health < 0.5 or many >= 3) and best[0] < 0.3 and bot.ok(sim, "shuffle", sim.me):
			bot.do(sim, "shuffle")
			return
		bot.do(sim, "card%d" % (best[1] + 1), best[2])
	elif health < 0.7 and bot.ok(sim, "shuffle", sim.me):
		bot.do(sim, "shuffle")
	elif bot.still(sim) and bot.ok(sim, "omen", sim.foe):
		bot.do(sim, "omen")
