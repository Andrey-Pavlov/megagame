extends RefCounted
## Plays the healer, to tune the fights. Styles: none, flash (only the quick expensive heal),
## new (slow, only reacts), good.

var style := "good"
var wait := 0.0
var coaching := false
var advice := {}      ## The first thing it would do now: {id, target}


func play(s, dt: float) -> void:
	s.walk = Vector2.ZERO
	if style == "none" or s.phase != "fight" or not s.me.alive:
		return
	for z in s.zones:
		if s.me.pos.distance_to(z.pos) < z.r + 12 and (z.warn < (1.3 if style == "good" else 0.5)):
			var away: Vector2 = s.me.pos - z.pos
			s.walk = away if away.length() > 1 else Vector2(-1, 0.3)
			if not s._inside(s.me.pos + s.walk.normalized() * 30).is_equal_approx(s.me.pos + s.walk.normalized() * 30):
				s.walk = s.walk.orthogonal()
	if s.healer.NAME == "Holy Paladin" and style == "good" and s.walk == Vector2.ZERO and s.casting.is_empty() and s.foe and s.foe.alive:
		if s.me.pos.distance_to(s.foe.pos) > s.foe.radius + 95 and not s.zones.any(func(z): return s.me.pos.distance_to(z.pos) < z.r + 40):
			s.walk = s.foe.pos - s.me.pos
	if s.casting or s.gcd > 0:
		return
	wait -= dt
	if wait > 0:
		return
	wait = s.rng.randf_range(0.05, 0.25) if style == "good" else s.rng.randf_range(0.35, 0.9)
	_choose(s)


## What a healer with a plan would do now, without doing it. main.gd shows it as the coach.
func advise(s) -> Dictionary:
	coaching = true
	advice = {}
	for z in s.zones:
		if s.me.pos.distance_to(z.pos) < z.r + 8:
			return {text = "Walk out of the red circle (W A S D)"}
	_choose(s)
	var far: bool = s.foe and s.foe.alive and s.me.pos.distance_to(s.foe.pos) > s.foe.radius + 105
	if s.healer.NAME == "Holy Paladin" and far and advice.get("id", "") in ["", "shock", "fol"]:
		if s.party.all(func(p): return not p.alive or p.hp > p.max_hp * 0.6):
			return {text = "Walk next to the enemy to use Hammer Strike"}
	if advice.is_empty():
		return {text = "Everyone is fine. Wait, and save your mana"}
	return advice


func _do(s, id: String, target = null) -> void:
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
			_do(s, s.healer.SPELLS[1].id, low)
		return
	var clean: String = s.healer.SPELLS[5].id
	for p in s.party:
		if p.alive and p.magic and _ok(s, clean, p):
			_do(s, clean, p)
			return
	if s.healer.NAME == "Restoration Druid":
		_druid(s, low, tank)
		return
	if s.healer.NAME == "Holy Paladin":
		_paladin(s, low, tank)
		return
	if health < (0.35 if style == "good" else 0.6) and s.walk == Vector2.ZERO:
		if low.weak <= 0 and _ok(s, "shield", low):
			_do(s, "shield", low)
		elif style == "good" and _ok(s, "penance", low):
			_do(s, "penance", low)
		else:
			_do(s, "flash", low)
		return
	if style == "new":
		if tank.alive and _ok(s, "shield", tank):
			_do(s, "shield", tank)
		elif health < 0.75 and _ok(s, "radiance", low) and s.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.75).size() > 2:
			_do(s, "radiance", low)
		elif _ok(s, "penance", s.foe):
			_do(s, "penance")
		else:
			_do(s, "smite")
		return
	_disc(s, low, tank, health)


func _disc(s, low, tank, health: float) -> void:
	var toll := 99.0
	var heavy := false
	for f in s.foes:
		if f.alive and f.cast and f.cast.kind == "tank":
			heavy = true
		if f.alive and f.cast and f.cast.kind == "all":
			toll = f.cast.left
	if heavy and tank.alive:
		if tank.weak <= 0 and _ok(s, "shield", tank):
			_do(s, "shield", tank)
			return
		if _ok(s, "suppress", s.me) and tank.guard <= 0:
			_do(s, "suppress", tank)
	var covered: int = s.party.filter(func(p): return p.atonement > 2).size()
	var hurt: int = s.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.7).size()
	if covered >= 4 and hurt >= 3 and _ok(s, "evangelism", s.me):
		_do(s, "evangelism")
		return
	if (toll < 2.2 or hurt >= 3) and covered < 4 and _ok(s, "radiance", tank):
		_do(s, "radiance", tank)
		return
	if tank.alive and tank.atonement < 1 and _ok(s, "shield", tank):
		_do(s, "shield", tank)
		return
	if health < 0.75 and low.atonement <= 0 and _ok(s, "shield", low):
		_do(s, "shield", low)
	elif _ok(s, "penance", s.foe):
		_do(s, "penance")
	else:
		_do(s, "smite")


func _ok(s, id: String, target) -> bool:
	return s.can_cast(s.spell(id), target) == ""


## What is being cast right now: [heavy hit on the tank, seconds until everyone is hit].
func _coming(s) -> Array:
	var heavy := false
	var toll := 99.0
	for f in s.foes:
		if f.alive and f.cast:
			if f.cast.kind == "tank":
				heavy = true
			elif f.cast.kind == "all":
				toll = f.cast.left
	return [heavy, toll]


func _hurt(s, part: float) -> int:
	return s.party.filter(func(p): return p.alive and p.hp < p.max_hp * part).size()


func _druid(s, low, tank) -> void:
	var good := style == "good"
	var health: float = low.hp / low.max_hp
	var coming := _coming(s)
	var still: bool = s.walk == Vector2.ZERO
	if good and coming[0] and tank.alive and _ok(s, "ironbark", s.me):
		_do(s, "ironbark", tank)
	if health < 0.5:
		if _ok(s, "swiftmend", low):
			_do(s, "swiftmend", low)
			return
	if still and _hurt(s, 0.55 if good else 0.4) >= 3 and _ok(s, "tranquility", s.me):
		_do(s, "tranquility")
		return
	if still and _hurt(s, 0.8 if good else 0.65) >= 3 and _ok(s, "growth", s.me):
		_do(s, "growth")
		return
	if health < 0.45 and still:
		_do(s, "regrowth", low)
		return
	if tank.alive and (not tank.hots.has("lifebloom") or good and tank.hots.lifebloom.left < 2.5):
		_do(s, "lifebloom", tank)
		return
	for p in s.party:
		var wanted: bool = p.hp < p.max_hp * (0.88 if good else 0.7) or good and (coming[1] < 3 or p.magic)
		if p.alive and wanted and not p.hots.has("rejuv"):
			_do(s, "rejuv", p)
			return
	if health < 0.7 and still:
		_do(s, "regrowth", low)


func _paladin(s, low, tank) -> void:
	var good := style == "good"
	var health: float = low.hp / low.max_hp
	var coming := _coming(s)
	if good and coming[0] and tank.alive and _ok(s, "blessing", s.me):
		_do(s, "blessing", tank)
	if health < 0.25 and _ok(s, "hands", s.me):
		_do(s, "hands", low)
	if s.holy >= 3:
		if _hurt(s, 0.82 if good else 0.65) >= 3 and _ok(s, "dawn", s.me):
			_do(s, "dawn")
			return
		if health < (0.65 if good else 0.5) or s.holy == 5 and coming[1] > 5:
			_do(s, "glory", low)
			return
	if health < 0.85 and _ok(s, "shock", low):
		_do(s, "shock", low)
	elif health < 0.5 and s.walk == Vector2.ZERO:
		_do(s, "fol", low)
	elif _ok(s, "hammer", s.foe):
		_do(s, "hammer")
	elif _ok(s, "shock", s.foe):
		_do(s, "shock")
	elif health < (0.75 if good else 0.6) and s.walk == Vector2.ZERO:
		_do(s, "fol", low)
