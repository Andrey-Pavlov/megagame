extends RefCounted
## Plays the healer, to tune the fights. Styles: none, flash (only the quick expensive heal),
## new (slow, only reacts), good.

var style := "good"
var wait := 0.0
var goal := Vector2.INF   ## The safe place it is walking to.
var coaching := false
var knows := Callable()   ## As the coach: only talks about dangers the player already met.
var advice := {}      ## The first thing it would do now: {id, target}


func play(s, dt: float) -> void:
	s.walk = Vector2.ZERO
	if style == "none" or s.phase != "fight" or not s.me.alive:
		return
	if s.dungeon > 0 and s.in_zone(s.me.pos, 12) and s.zones.any(func(z): return z.warn < (1.5 if style == "good" else 0.9)):
		# Sticks to one way out, instead of turning around at every new circle.
		if goal == Vector2.INF or s.in_zone(goal, 12) or s.me.pos.distance_to(goal) < 8:
			goal = s.safe(s.me.pos)
		s.walk = goal - s.me.pos
	elif s.me.magic.has("bomb") and not s.clear(s.me):
		goal = Vector2.INF
		s.walk = s.lonely(s.me) - s.me.pos
	for z in s.zones if s.dungeon == 0 else []:
		if s.me.pos.distance_to(z.pos) < z.r + 12 and (z.warn < (1.3 if style == "good" else 0.5)):
			var away: Vector2 = s.me.pos - z.pos
			s.walk = away if away.length() > 1 else Vector2(-1, 0.3)
			if not s._inside(s.me.pos + s.walk.normalized() * 30).is_equal_approx(s.me.pos + s.walk.normalized() * 30):
				s.walk = s.walk.orthogonal()
	if s.healer.front() and style == "good" and s.walk == Vector2.ZERO and s.casting.is_empty() and s.foe and s.foe.alive:
		if s.me.pos.distance_to(s.foe.pos) > s.foe.radius + 95 and not s.zones.any(func(z): return s.me.pos.distance_to(z.pos) < z.r + 40):
			s.walk = s.foe.pos - s.me.pos
	if style == "good" and s.walk == Vector2.ZERO and s.casting.is_empty():
		var to: Vector2 = s.healer.spot(s)
		if to != Vector2.INF and s.me.pos.distance_to(to) > 30 and s.lowest().hp > s.lowest().max_hp * 0.55:
			s.walk = to - s.me.pos
	if s.casting and s.casting.spell.has("hold"):
		# A held breath: let go in the last stage.
		if s.casting.left < 0.1 or style != "good" and s.casting.left < 1.2:
			s.press(s.casting.spell.id)
		return
	if s.casting or s.gcd > 0:
		return
	wait -= dt
	if wait > 0:
		return
	if s.healer.beat() > 0 and style == "good" and s.healer.off(s) > 0.1:
		return
	# Without a pause after spells, the hands are the limit.
	var hands := 0.12 if s.healer.NAME == "Alchemist" else 0.0
	wait = hands + (0.0 if s.healer.beat() > 0 and style == "good" else s.rng.randf_range(0.05, 0.25) if style == "good" else s.rng.randf_range(0.35, 0.9))
	_choose(s)


## What a healer with a plan would do now, without doing it. main.gd shows it as the coach.
func advise(s) -> Dictionary:
	coaching = true
	advice = {}
	for z in s.zones:
		if s.me.pos.distance_to(z.pos) < z.r + 8:
			return {text = "Walk out of the red circle (W A S D)"}
	if s.me.magic.has("bomb") and aware("Living Bomb") and not s.clear(s.me):
		return {text = "You carry the bomb: walk away from your friends"}
	var place: String = s.healer.stand(s)
	if place and s.lowest().hp > s.lowest().max_hp * 0.55:
		return {text = place}
	_choose(s)
	var far: bool = s.foe and s.foe.alive and s.me.pos.distance_to(s.foe.pos) > s.foe.radius + 105
	if s.healer.front() and far and advice.get("id", "") in ["", "shock", "fol", "vivify", "mist"]:
		if s.party.all(func(p): return not p.alive or p.hp > p.max_hp * 0.6):
			return {text = "Walk next to the enemy, your strikes work only there"}
	if advice.is_empty():
		return {text = "Nobody needs a bottle now. Let them ripen" if s.own.has("belt") else "Everyone is fine. Wait, and save your mana"}
	return advice


func do(s, id: String, target = null) -> void:
	if not coaching:
		s.press(id, target)
	elif advice.is_empty():
		var on: String = s.spell(id).on
		advice = {id = id, target = target if target else (s.foe if on in ["foe", "both"] else s.me)}


func _choose(s) -> void:
	var low = null
	for p in s.party:
		if p.alive and (low == null or p.hp / p.max_hp < low.hp / low.max_hp):
			low = p
	var health: float = low.hp / low.max_hp
	var tank = s.party[0]
	if style == "flash":
		if health < 0.85:
			do(s, s.healer.SPELLS[0 if s.healer.NAME in ["Bard", "Bloodbinder", "Tarot Reader", "Tinker", "Alchemist"] else 1].id, low)
		return
	for p in s.party:
		if p.alive and p.magic and aware(p.magic.name) and (s.clear(p) or style == "new") and (health > 0.35 or p == low) and s.healer.cleanse(s, self, p):
			return
	if style != "good":
		s.healer.plan(s, self, low, tank)
		return
	# A plan only looks at health, so a wound that swallows healing counts as missing health,
	# and so does being below the line of a Verdict. Someone with Greed counts as healthy unless they would die.
	var line := 0.0
	for f in s.foes:
		if f.alive and f.cast and f.cast.kind == "judge" and aware(f.cast.name):
			line = f.cast.need
	var hidden := {}
	for p in s.party:
		if not p.alive:
			continue
		var part: float = p.hp / p.max_hp
		if p.swallow and aware(p.swallow.name):
			hidden[p] = minf(p.hp - 1, p.swallow.eats)
		elif part < line + 0.03 and part > 0.35:
			hidden[p] = p.hp - p.max_hp * 0.45 if part > 0.45 else 0.0
		elif p.greed and aware(p.greed.name) and part > 0.35:
			hidden[p] = p.hp - p.max_hp
		elif s.chain and p in [s.chain.a, s.chain.b] and aware(s.chain.name):
			var other = s.chain.b if p == s.chain.a else s.chain.a
			if other.hp / other.max_hp - part > 0.1 and part > 0.5:
				hidden[p] = p.hp - p.max_hp * 0.5
	for p in hidden:
		p.hp -= hidden[p]
	for p in s.party:
		if p.alive and p.hp / p.max_hp < low.hp / low.max_hp:
			low = p
	if low in hidden and hidden[low] < 0:
		low = s.lowest()
	s.healer.plan(s, self, low, tank)
	for p in hidden:
		if p.alive:
			p.hp = minf(p.max_hp, p.hp + hidden[p])


func ok(s, id: String, target) -> bool:
	return s.can_cast(s.spell(id), target) == ""


func aware(what: String) -> bool:
	return knows.is_null() or knows.call(what)


## Not walking, so spells with a cast time work.
func still(s) -> bool:
	return s.walk == Vector2.ZERO


## How many friends are below this part of their health.
func hurt(s, part: float) -> int:
	return s.party.filter(func(p): return p.alive and p.hp < p.max_hp * part).size()


## What enemies are casting: [heavy hit on the tank, seconds until everyone is hit, seconds until the heavy hit]
func coming(s) -> Array:
	var out := [false, 99.0, 99.0]
	for f in s.foes:
		if f.alive and f.cast and aware(f.cast.name):
			if f.cast.kind == "tank":
				out[0] = true
				out[2] = minf(out[2], f.cast.left)
			elif f.cast.kind == "all":
				out[1] = f.cast.left
	return out
