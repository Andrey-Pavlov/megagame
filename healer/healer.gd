extends RefCounted
## What every healer class can do. A class extends this and has to offer:
## NAME, ABOUT, TIPS (per fight), HINTS (after a death), ANSWER (to big hits), WHY (the coach) and SPELLS.
## SPELLS hold what makes sense for the class, no more.
## CURE tells how the class deals with purple magic. Some can't remove it at all: see cure().
## GOOD and BAD tell what the class is made for and what it fears; MATCH in matches.gd is measured.
## STRENGTH scales all healing; numbers in {braces} in texts are scaled along.
## A spell's `on` is friend, foe, self or both (friend when you point at one, otherwise foe).
## `sim.own` holds whatever a class has to remember during one fight.

static func start(_sim) -> void:
	pass

## Does what a spell does, or one part of it when it is channelled.
static func effect(_sim, _id: String, _u) -> void:
	pass

## Why a spell can't be cast now, or nothing.
static func blocked(_sim, _id: String, _u) -> String:
	return ""

static func tick(_sim, _dt: float) -> void:
	pass

## Called at every key press, before the spell waits for its turn.
static func pressed(_sim, _id: String) -> void:
	pass

## Multiplies healing.
static func power(_sim, _u, _from: String) -> float:
	return 1.0

static func healed(_sim, _u, _amount: float, _from: String) -> void:
	pass

## A heal over time ended with its bloom.
static func bloomed(_sim, _u) -> void:
	pass

static func damaged(_sim, _amount: float) -> void:
	pass

## Changes a hit on a friend before shields.
static func incoming(_sim, _u, amount: float) -> float:
	return amount

static func was_hurt(_sim, _u) -> void:
	pass

## A friend is about to die. True when the class prevents it.
static func saves(_sim, _u) -> bool:
	return false

## Where an automatic healer wants to stand, or INF.
static func spot(_sim) -> Vector2:
	return Vector2.INF

## What the coach says about where you stand, or nothing.
static func stand(_sim) -> String:
	return ""

## The next step to get rid of the purple effect on this friend: {id} is a spell to cast, or "" when it is on its way,
## then `say` tells how. `left` is the time until it works.
static func cure(sim, _u) -> Dictionary:
	for s in sim.healer.SPELLS:
		if s.has("cleans") or s.has("cures"):
			return {id = s.id, left = sim.cds[s.id] if sim.charges[s.id] < 1 else 0.0}
	return {id = "", left = 0.0, say = "heal through it"}


## What an automatic healer does about it. True when it did something.
static func cleanse(sim, bot, u) -> bool:
	var c: Dictionary = sim.healer.cure(sim, u)
	if c.id == "" or not bot.ok(sim, c.id, u) or sim.healer.cast_time(sim, sim.spell(c.id)) > 0 and not bot.still(sim):
		return false
	bot.do(sim, c.id, u)
	return true


## Spells that help against a hit on one friend ("heavy") or on everyone ("all"), best first.
static func answers(sim, kind: String) -> Array:
	return sim.healer.ANSWER[kind]

## Small pictures on a party frame: [{id, part}], part is the time left from 1 to 0.
static func marks(_sim, _u) -> Array:
	return []

## A counter next to the spells: {name, most, colors} or {name, most, icons}
static func pips(_sim) -> Dictionary:
	return {}

static func pause() -> float:
	return 1.2

static func my_health() -> float:
	return 1000.0

static func cast_time(_sim, s: Dictionary) -> float:
	return s.cast

## What a key shows now: [picture, name, text]
static func face(_sim, s: Dictionary) -> Array:
	return [s.id, s.name, s.text]

## Shown big on a party frame: the spell this friend needs now, or nothing.
static func prompt(_sim, _u) -> String:
	return ""

## The game stops for a moment the first time one of these happens, and shows what to press:
## [{name, id, target, text}], id "" only explains. `knows` tells if the player has met a danger.
static func lessons(_sim, _knows: Callable) -> Array:
	return []

## A small number on a key, or nothing.
static func badge(_sim, _id: String) -> String:
	return ""

## What the coach says about a spell. %s becomes the friend's name.
static func why(sim, id: String, _u) -> String:
	return sim.healer.WHY[id]

## The long bar above the spells.
static func bar(sim) -> Dictionary:
	return {text = "%d mana" % sim.mana, part = sim.mana / sim.MANA, color = Color("3f74d6")}

## Seconds between two beats, for a class that plays to a rhythm.
static func beat() -> float:
	return 0.0

## Wants to stand next to the enemy.
static func front() -> bool:
	return false

## What an automatic healer and the coach do: call bot.do once.
static func plan(_sim, _bot, _low, _tank) -> void:
	pass


## The part that most classes share: protect the tank from a heavy hit.
static func guard_tank(sim, bot, tank, id: String) -> void:
	if bot.style == "good" and bot.coming(sim)[0] and tank.alive and bot.ok(sim, id, tank):
		bot.do(sim, id, tank)
