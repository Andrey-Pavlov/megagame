extends RefCounted
## Plays the healer, to tune the fights. Styles: none, flash (only Flash Heal), new (slow, no plan), good.

var style := "good"
var wait := 0.0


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
	if s.casting or s.gcd > 0:
		return
	wait -= dt
	if wait > 0:
		return
	wait = s.rng.randf_range(0.05, 0.25) if style == "good" else s.rng.randf_range(0.35, 0.9)
	var low = null
	for p in s.party:
		if p.alive and (low == null or p.hp / p.max_hp < low.hp / low.max_hp):
			low = p
	var health: float = low.hp / low.max_hp
	var tank = s.party[0]
	if style == "flash":
		if health < 0.85:
			s.press("flash", low)
		return
	for p in s.party:
		if p.alive and p.magic and _ok(s, "purify", p):
			s.press("purify", p)
			return
	if health < (0.35 if style == "good" else 0.6) and s.walk == Vector2.ZERO:
		if low.weak <= 0 and _ok(s, "shield", low):
			s.press("shield", low)
		elif style == "good" and _ok(s, "penance", low):
			s.press("penance", low)
		else:
			s.press("flash", low)
		return
	if style == "new":
		if tank.alive and _ok(s, "shield", tank):
			s.press("shield", tank)
		elif health < 0.75 and _ok(s, "radiance", low) and s.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.75).size() > 2:
			s.press("radiance", low)
		elif _ok(s, "penance", s.foe):
			s.press("penance")
		else:
			s.press("smite")
		return
	var toll := 99.0
	var heavy := false
	for f in s.foes:
		if f.alive and f.cast and f.cast.kind == "tank":
			heavy = true
		if f.alive and f.cast and f.cast.kind == "all":
			toll = f.cast.left
	if heavy and tank.alive:
		if tank.weak <= 0 and _ok(s, "shield", tank):
			s.press("shield", tank)
			return
		if s.charges.suppress > 0 and tank.guard <= 0:
			s.press("suppress", tank)
	var covered: int = s.party.filter(func(p): return p.atonement > 2).size()
	var hurt: int = s.party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.7).size()
	if covered >= 4 and hurt >= 3 and s.charges.evangelism > 0:
		s.press("evangelism")
		return
	if (toll < 2.2 or hurt >= 3) and covered < 4 and _ok(s, "radiance", tank):
		s.press("radiance", tank)
		return
	if s.mana < 650 and s.charges.fiend > 0:
		s.press("fiend")
		return
	if tank.alive and tank.atonement < 1 and _ok(s, "shield", tank):
		s.press("shield", tank)
		return
	if s.foe and s.foe.burn <= 0 and s.foe.hp > 600:
		s.press("pain")
	elif health < 0.7 and low.atonement <= 0 and _ok(s, "shield", low):
		s.press("shield", low)
	elif _ok(s, "penance", s.foe):
		s.press("penance")
	else:
		s.press("smite")


func _ok(s, id: String, target) -> bool:
	return s.can_cast(s.spell(id), target) == ""
