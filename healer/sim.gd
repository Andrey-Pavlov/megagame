extends RefCounted
## The fight, without any graphics. main.gd draws it, bot.gd can play it.
## Same seed and same commands give the same result.

const Healer := preload("res://disc_priest.gd")
const GCD := 1.2
const QUEUE := 0.35  ## A key pressed this long before you are free still counts.
const ARENA := Rect2(70, 90, 1140, 350)
const MANA := 1000.0
const DIFFICULTY := {"Relaxed": 0.56, "Normal": 1.0, "Brutal": 1.1}

const PULLS := [
	{name = "The crypt stairs", foes = ["skeleton", "skeleton", "skeleton", "cultist"],
		brief = ["Skeletons chew on the tank. The cultist shoots at random friends.",
			"Put Shield on whoever gets hit, then Penance and Smite the enemy.",
			"Your damage heals everyone who has Atonement, the gold bar under their health."]},
	{name = "The bone yard", foes = ["warlock", "brute", "brute", "warlock"],
		brief = ["Warlocks cast Rot, a magic effect. Remove it with Purify (Q).",
			"Brutes wind up a Smash on the tank. Shield the tank before it lands."]},
	{name = "The Bell Keeper", foes = ["boss"],
		brief = ["Toll hits everyone. Have Atonement on the whole party first (Radiance), then deal damage.",
			"Crushing Blow nearly kills the tank. Use Shield or Pain Suppression (R).",
			"Grave Mark grows until you Purify it (Q). Walk out of red circles.",
			"Help arrives at 60% health. Below 30% the bell never stops, so save Evangelism (F)."]},
]

class Unit:
	var id := 0
	var name := ""
	var role := ""
	var kind := ""
	var friend := true
	var hp := 1.0
	var max_hp := 1.0
	var pos := Vector2.ZERO
	var home := Vector2.ZERO
	var radius := 18.0
	var alive := true
	var shield := 0.0
	var shield_t := 0.0
	var weak := 0.0       ## Can't be shielded again yet.
	var atonement := 0.0
	var atonement_max := 15.0
	var guard := 0.0      ## Pain Suppression.
	var magic := {}       ## {name, left, tick, damage, grow}
	var burn := 0.0       ## Searing Word.
	var burn_tick := 0.0
	var swing := 0.0
	var every := 1.5
	var hit := 0.0
	var cast := {}        ## {name, left, total, target, damage, kind}
	var moves := []       ## Abilities of an enemy: {name, next, every, cast, damage, kind}
	var dodge_at := -1.0
	var dodge_to := Vector2.ZERO
	var hits := []        ## The latest hits, for the death report.

var rng := RandomNumberGenerator.new()
var level := 1.0
var time := 0.0
var fight_time := 0.0
var pull := 0
var phase := "ready"      ## ready, fight, won, lost
var party: Array[Unit] = []
var foes: Array[Unit] = []
var me: Unit
var selected: Unit        ## Friend you clicked.
var foe: Unit             ## Enemy you attack.
var mana := MANA
var gcd := 0.0
var cds := {}
var charges := {}
var casting := {}         ## {spell, left, total, target, bolts}
var queued := {}
var walk := Vector2.ZERO
var evangelism := 0.0
var fiend := 0.0
var fiend_tick := 0.0
var fiend_foe: Unit
var zones := []           ## Circles on the ground: {pos, r, warn, left, tick}
var summoned := false
var bell := 0.0
var bell_hits := 0
var events := []          ## For the screen and the sounds. main.gd empties it.
var deaths := []
var why := ""
var stats := {}
var next_id := 0


func _init(seed_number: int, difficulty := "Normal") -> void:
	rng.seed = seed_number
	level = DIFFICULTY[difficulty]
	stats = {healing = 0.0, over = 0.0, absorbed = 0.0, atonement = 0.0, damage = 0.0, deaths = 0, purified = 0, wipes = 0, time = 0.0}
	party = [
		_friend("Bram", "tank", 2100, Vector2(590, 260), 1.5, 40),
		_friend("You", "healer", 1000, Vector2(330, 285), 0, 0),
		_friend("Sable", "melee", 1150, Vector2(640, 345), 1.2, 74),
		_friend("Wren", "ranged", 950, Vector2(400, 180), 1.8, 96),
		_friend("Odo", "ranged", 950, Vector2(420, 380), 2.0, 104),
	]
	me = party[1]
	selected = party[0]
	_prepare()


func _friend(n: String, role: String, hp: float, home: Vector2, every: float, hit: float) -> Unit:
	var u := Unit.new()
	u.id = next_id
	next_id += 1
	u.name = n
	u.role = role
	u.hp = hp
	u.max_hp = hp
	u.home = home
	u.pos = home
	u.every = every
	u.hit = hit
	return u


func _enemy(kind: String, pos: Vector2) -> Unit:
	var u := Unit.new()
	u.id = next_id
	next_id += 1
	u.friend = false
	u.kind = kind
	u.home = pos
	u.pos = pos
	match kind:
		"skeleton":
			u.name = "Skeleton"
			u.hp = 1500
			u.hit = 52
			u.every = 1.7
		"cultist", "mourner":
			u.name = "Cultist" if kind == "cultist" else "Mourner"
			u.hp = 1700 if kind == "cultist" else 1500
			u.moves = [{name = "Shadow Bolt", next = 1.5, every = 3.6, cast = 1.8, damage = 190, kind = "random"}]
		"brute":
			u.name = "Bone Brute"
			u.hp = 3100
			u.hit = 68
			u.every = 2.0
			u.radius = 25
			u.moves = [{name = "Smash", next = rng.randf_range(5, 11), every = 13.0, cast = 2.6, damage = 620, kind = "tank"}]
		"warlock":
			u.name = "Warlock"
			u.hp = 2100
			u.moves = [{name = "Rot", next = rng.randf_range(2, 7), every = 10.0, cast = 1.5, damage = 38, kind = "magic"},
				{name = "Shadow Bolt", next = 3.0, every = 4.2, cast = 1.8, damage = 170, kind = "random"}]
		"boss":
			u.name = "The Bell Keeper"
			u.hp = 29000
			u.hit = 96
			u.every = 1.6
			u.radius = 44
			u.moves = [{name = "Toll", next = 13.0, every = 24.0, cast = 3.0, damage = 370, kind = "all"},
				{name = "Crushing Blow", next = 22.0, every = 21.0, cast = 2.6, damage = 860, kind = "tank"},
				{name = "Grave Mark", next = 7.0, every = 17.0, cast = 1.2, damage = 24, kind = "magic"},
				{name = "Falling Stones", next = 17.0, every = 14.0, cast = 0.8, damage = 260, kind = "zone"}]
	u.max_hp = u.hp
	u.swing = rng.randf_range(0.5, 1.5)
	return u


## Everyone back on their feet, next group of enemies waiting.
func _prepare() -> void:
	phase = "ready"
	fight_time = 0.0
	mana = MANA
	gcd = 0.0
	cds = {}
	charges = {}
	for s in Healer.SPELLS:
		cds[s.id] = 0.0
		charges[s.id] = s.get("charges", 1)
	casting = {}
	queued = {}
	evangelism = 0.0
	fiend = 0.0
	zones = []
	summoned = false
	bell = 0.0
	bell_hits = 0
	for u in party:
		u.alive = true
		u.hp = u.max_hp
		u.pos = u.home
		u.shield = 0.0
		u.weak = 0.0
		u.atonement = 0.0
		u.guard = 0.0
		u.magic = {}
		u.cast = {}
		u.hits = []
		u.dodge_at = -1.0
		u.swing = rng.randf_range(0.3, 1.3)
	foes = []
	var kinds: Array = PULLS[pull].foes
	for i in kinds.size():
		foes.append(_enemy(kinds[i], Vector2(800 + 70 * (i % 2), 265 + (i - (kinds.size() - 1) / 2.0) * 78)))
	foe = foes[0]


func start() -> void:
	if phase == "ready":
		phase = "fight"
		events.append({t = "start"})


func go_on() -> void:
	if phase == "won" and pull < PULLS.size() - 1:
		pull += 1
		_prepare()
	elif phase == "lost":
		_prepare()


func finished() -> bool:
	return phase == "won" and pull == PULLS.size() - 1


func spell(id: String) -> Dictionary:
	for s in Healer.SPELLS:
		if s.id == id:
			return s
	return {}


## The player presses a spell. `point` is the friend under the mouse, or null.
func press(id: String, point: Unit = null) -> void:
	if phase != "fight" or not me.alive:
		return
	var s := spell(id)
	var target: Unit = null
	match s.on:
		"friend":
			target = point if point else selected
		"foe":
			target = foe
		"both":
			target = point if point else foe
		"self":
			target = me
	var busy: float = maxf(gcd, casting.left if casting else 0.0)
	if s.get("off_gcd", false):
		busy = 0.0
	if busy > QUEUE:
		return
	if busy > 0.0:
		queued = {id = id, target = target}
		return
	_begin(s, target)


func can_cast(s: Dictionary, target: Unit) -> String:
	if target == null or not target.alive:
		return "No target"
	if charges[s.id] < 1:
		return "Not ready"
	if mana < s.mana:
		return "Not enough mana"
	if s.id == "shield" and target.weak > 0:
		return "Shielded too recently"
	if s.id == "purify" and target.magic.is_empty():
		return "Nothing to purify"
	if s.cast > 0 and walk != Vector2.ZERO and not s.get("mobile", false):
		return "Stand still to cast"
	return ""


func _begin(s: Dictionary, target: Unit) -> void:
	var no := can_cast(s, target)
	if no:
		events.append({t = "no", text = no})
		return
	if not s.get("off_gcd", false):
		gcd = GCD
	if s.cast > 0:
		casting = {spell = s, left = s.cast, total = s.cast, target = target, bolts = 0}
		if s.has("channel"):
			_pay(s)
		events.append({t = "cast"})
	else:
		_pay(s)
		_effect(s, target)


func _pay(s: Dictionary) -> void:
	mana -= s.mana
	if s.cd > 0:
		charges[s.id] -= 1
		if cds[s.id] <= 0:
			cds[s.id] = s.cd


func stop_cast() -> void:
	casting = {}
	queued = {}


func _atone(u: Unit, seconds: float) -> void:
	if seconds > u.atonement:
		u.atonement = seconds
		u.atonement_max = seconds


func _effect(s: Dictionary, u: Unit) -> void:
	events.append({t = "spell", id = s.id, unit = u})
	match s.id:
		"shield":
			u.shield = 300.0
			u.shield_t = 15.0
			u.weak = 6.0
			_atone(u, 15.0)
		"flash":
			_atone(u, 15.0)
			_heal(u, 340.0, "Flash Heal")
		"penance":
			if u.friend:
				_heal(u, 200.0, "Penance")
			else:
				_my_damage(u, 120.0)
		"smite":
			_my_damage(u, 95.0)
		"radiance":
			for p in party:
				if p.alive:
					_atone(p, 9.0)
					_heal(p, 120.0, "Radiance")
		"purify":
			stats.purified += 1
			u.magic = {}
		"pain":
			u.burn = 16.0
			u.burn_tick = 1.0
		"suppress":
			u.guard = 8.0
		"evangelism":
			evangelism = 7.0
			for p in party:
				if p.alive and p.atonement > 0:
					p.atonement += 7.0
					p.atonement_max = maxf(p.atonement_max, p.atonement)
		"fiend":
			fiend = 12.0
			fiend_tick = 1.0
			fiend_foe = u


func _heal(u: Unit, amount: float, from: String) -> void:
	if not u.alive:
		return
	amount *= rng.randf_range(0.95, 1.05)
	var big := rng.randf() < 0.15
	if big:
		amount *= 1.5
	var real := minf(amount, u.max_hp - u.hp)
	u.hp += real
	stats.healing += real
	stats.over += amount - real
	if from == "Atonement":
		stats.atonement += real
	if real >= 1:
		events.append({t = "heal", unit = u, amount = real, big = big, from = from})


func _my_damage(u: Unit, amount: float) -> void:
	if not u.alive:
		return
	stats.damage += amount
	_hurt(u, amount, "You")
	for p in party:
		if p.alive and p.atonement > 0:
			_heal(p, amount * Healer.ATONEMENT * (1.5 if evangelism > 0 else 1.0), "Atonement")


func _hurt(u: Unit, amount: float, from: String) -> void:
	if not u.alive:
		return
	if u.friend:
		amount *= level * rng.randf_range(0.94, 1.06)
		if u.guard > 0:
			amount *= 0.5
		var soaked := minf(u.shield, amount)
		u.shield -= soaked
		amount -= soaked
		stats.absorbed += soaked
		u.hits.append({time = fight_time, from = from, amount = amount, soaked = soaked, left = maxf(0, u.hp - amount)})
		if u.hits.size() > 5:
			u.hits.pop_front()
		if soaked > 0:
			events.append({t = "soak", unit = u, amount = soaked})
	u.hp -= amount
	if amount >= 1:
		events.append({t = "hurt", unit = u, amount = amount, from = from})
	if u.hp <= 0:
		_die(u, from)


func _die(u: Unit, from: String) -> void:
	u.hp = 0
	u.alive = false
	u.cast = {}
	u.shield = 0
	u.atonement = 0
	u.magic = {}
	u.burn = 0
	events.append({t = "death", unit = u})
	if u.friend:
		stats.deaths += 1
		deaths.append({unit = u.name, from = from, pull = pull, hits = u.hits.duplicate(), hint = _hint(from), time = fight_time})
	elif u.kind == "boss":
		# Its helpers fall with it.
		for f in foes:
			if f.alive:
				f.alive = false


func _hint(from: String) -> String:
	match from:
		"Rot", "Grave Mark":
			return "Purify (Q) removes it. The longer you wait, the more it hurts."
		"Smash", "Crushing Blow":
			return "It shows on the party frame before it lands. Shield (1) or Pain Suppression (R) first."
		"Toll":
			return "Watch the list on the right. Cast Radiance (5) just before it, then Penance and Smite."
		"Falling Stones":
			return "Walk out of the red circle with W A S D."
		"The last bell":
			return "It gets worse every ring. Save Evangelism (F) and mana for the last 30%."
		"Shadow Bolt":
			return "The cast shows who it is aimed at. A Shield (1) in time absorbs most of it."
	return "Keep Shield and Atonement on the tank, and use Flash Heal (2) in an emergency."


func step(dt: float) -> void:
	time += dt
	if phase != "fight":
		return
	fight_time += dt
	stats.time += dt
	_my_turn(dt)
	for u in party:
		_friend_turn(u, dt)
	for u in foes.duplicate():
		_foe_turn(u, dt)
	_zones(dt)
	_check_end()


func _my_turn(dt: float) -> void:
	mana = minf(MANA, mana + 4.5 * dt)
	gcd = maxf(0, gcd - dt)
	evangelism = maxf(0, evangelism - dt)
	for s in Healer.SPELLS:
		if cds[s.id] > 0:
			cds[s.id] -= dt
			if cds[s.id] <= 0:
				charges[s.id] += 1
				cds[s.id] = s.cd if charges[s.id] < s.get("charges", 1) else 0.0
	if not me.alive:
		casting = {}
		return
	if foe == null or not foe.alive:
		foe = _first(foes)
	if walk != Vector2.ZERO:
		me.pos = _inside(me.pos + walk.normalized() * 185 * dt)
		if casting and not casting.spell.get("mobile", false):
			stop_cast()
			events.append({t = "no", text = "Moving stopped your cast"})
	if casting:
		var s: Dictionary = casting.spell
		casting.left -= dt
		if not casting.target.alive:
			if casting.target.friend or foe == null:
				stop_cast()
				return
			casting.target = foe
		if s.has("channel"):
			var due := int((casting.total - casting.left) / casting.total * s.channel + 0.001)
			while casting.bolts < mini(due, s.channel):
				casting.bolts += 1
				_effect(s, casting.target)
		if casting.left <= 0:
			var target: Unit = casting.target
			casting = {}
			if not s.has("channel"):
				if mana >= s.mana:
					_pay(s)
					_effect(s, target)
	if queued and gcd <= 0 and casting.is_empty():
		var q := queued
		queued = {}
		_begin(spell(q.id), q.target if q.target and q.target.alive else (foe if q.target and not q.target.friend else null))
	if fiend > 0:
		fiend -= dt
		fiend_tick -= dt
		if fiend_tick <= 0:
			fiend_tick += 1.2
			if fiend_foe == null or not fiend_foe.alive:
				fiend_foe = foe
			if fiend_foe and fiend_foe.alive:
				_my_damage(fiend_foe, 40.0)
				mana = minf(MANA, mana + 26)
				events.append({t = "bite", unit = fiend_foe})


func _first(list: Array[Unit]) -> Unit:
	for u in list:
		if u.alive:
			return u
	return null


func _inside(p: Vector2) -> Vector2:
	return p.clamp(ARENA.position, ARENA.end)


## Your party fights the casters and the helpers first.
func focus() -> Unit:
	var best: Unit = null
	for f in foes:
		if f.alive and (best == null or f.kind in ["cultist", "warlock", "mourner"] and best.kind not in ["cultist", "warlock", "mourner"]):
			best = f
	return best


func _friend_turn(u: Unit, dt: float) -> void:
	if not u.alive:
		return
	u.weak = maxf(0, u.weak - dt)
	u.atonement = maxf(0, u.atonement - dt)
	u.guard = maxf(0, u.guard - dt)
	u.shield_t -= dt
	if u.shield_t <= 0:
		u.shield = 0
	if u.magic:
		var m := u.magic
		m.left -= dt
		m.tick -= dt
		if m.tick <= 0:
			m.tick += 1.0
			_hurt(u, m.damage, m.name)
			m.damage += m.grow
		if m.left <= 0:
			u.magic = {}
		if not u.alive:
			return
	if u == me:
		return
	# Walking: out of circles after a moment to react, otherwise to the own place.
	var goal := u.home
	if u.role == "melee":
		var f := focus()
		if f:
			goal = f.pos + Vector2(-f.radius - 30, 26)
	if u.dodge_at >= 0:
		goal = u.pos if fight_time < u.dodge_at else u.dodge_to
		if zones.is_empty():
			u.dodge_at = -1.0
	u.pos = u.pos.move_toward(goal, 170 * dt)
	u.swing -= dt
	if u.swing <= 0:
		u.swing += u.every
		var f := focus()
		if u.role == "tank":
			f = _first(foes)
		if f and (u.role != "melee" or u.pos.distance_to(f.pos) < f.radius + 70):
			events.append({t = "attack", unit = u, target = f})
			_hurt(f, u.hit * rng.randf_range(0.9, 1.1), u.name)


func _victim() -> Unit:
	if party[0].alive:
		return party[0]
	for i in [2, 1, 3, 4]:
		if party[i].alive:
			return party[i]
	return null


func _random_friend(spare_tank := true) -> Unit:
	var list := party.filter(func(p): return p.alive and not (spare_tank and p.role == "tank"))
	if list.is_empty():
		return _victim()
	return list[rng.randi() % list.size()]


func _foe_turn(u: Unit, dt: float) -> void:
	if not u.alive:
		return
	if u.burn > 0:
		u.burn -= dt
		u.burn_tick -= dt
		if u.burn_tick <= 0:
			u.burn_tick += 1.0
			_my_damage(u, 16.25)
			if not u.alive:
				return
	var victim := _victim()
	if victim == null:
		return
	if u.hit > 0 and u.cast.is_empty():
		var away := u.pos - victim.pos
		var spread := Vector2(u.radius + 34, (u.home.y - 265) * 0.55)
		u.pos = u.pos.move_toward(victim.pos + spread, 150 * dt)
		u.swing -= dt
		if u.swing <= 0 and away.length() < u.radius + 110:
			u.swing = u.every
			events.append({t = "attack", unit = u, target = victim})
			_hurt(victim, u.hit, u.name)
	if u.kind == "boss":
		_boss(u, dt)
	for m in u.moves:
		m.next -= dt
	if u.cast:
		u.cast.left -= dt
		if u.cast.target and not u.cast.target.alive:
			u.cast.target = victim if u.cast.kind == "tank" else _random_friend()
		if u.cast.left <= 0:
			var c := u.cast
			u.cast = {}
			_land(u, c)
		return
	var ready = null
	for m in u.moves:
		if m.next <= 0 and (ready == null or m.next < ready.next):
			ready = m
	if ready:
		ready.next = ready.every
		var target: Unit = null
		match ready.kind:
			"tank":
				target = victim
			"random":
				target = _random_friend()
			"magic":
				var clean := party.filter(func(p): return p.alive and p.magic.is_empty() and p.role != "tank")
				target = clean[rng.randi() % clean.size()] if clean else null
				if target == null:
					return
		u.cast = {name = ready.name, left = ready.cast, total = ready.cast, target = target, damage = ready.damage, kind = ready.kind}
		events.append({t = "foe_cast", name = ready.name, kind = ready.kind, boss = u.kind == "boss"})


func _land(u: Unit, c: Dictionary) -> void:
	match c.kind:
		"all":
			events.append({t = "toll", unit = u})
			for p in party:
				_hurt(p, c.damage, c.name)
		"tank", "random":
			if c.target:
				events.append({t = "bolt" if c.kind == "random" else "smash", unit = u, target = c.target})
				_hurt(c.target, c.damage, c.name)
		"magic":
			if c.target and c.target.alive:
				c.target.magic = {name = c.name, left = 14.0, tick = 1.0, damage = float(c.damage), grow = 6.0 if u.kind == "boss" else 1.0}
				events.append({t = "magic", unit = c.target})
		"zone":
			# One under you, one under someone else.
			for p in [me, _random_friend()]:
				if p and p.alive:
					_zone(p.pos, 74.0, c.damage)


func _zone(at: Vector2, r: float, damage: float) -> void:
	zones.append({pos = at, r = r, warn = 2.0, left = 4.5, tick = 0.0, damage = damage})
	for p in party:
		if p != me and p.alive and p.role != "tank" and p.pos.distance_to(at) < r + 15:
			var away := p.pos - at
			if away.length() < 5:
				away = Vector2(-1, rng.randf_range(-0.6, 0.6))
			p.dodge_at = fight_time + rng.randf_range(0.4, 1.7)
			p.dodge_to = _inside(at + away.normalized() * (r + 35))


func _zones(dt: float) -> void:
	for z in zones:
		if z.warn > 0:
			z.warn -= dt
			if z.warn <= 0:
				events.append({t = "stones", pos = z.pos, r = z.r})
			continue
		z.left -= dt
		z.tick -= dt
		if z.tick <= 0:
			for p in party:
				if p.alive and p.role != "tank" and p.pos.distance_to(z.pos) < z.r:
					_hurt(p, z.damage if z.tick > -0.5 and z.left > 4.3 else z.damage * 0.35, "Falling Stones")
			z.tick = 1.0
	zones = zones.filter(func(z): return z.left > 0)


func _boss(u: Unit, dt: float) -> void:
	if not summoned and u.hp < u.max_hp * 0.6:
		summoned = true
		for y in [150, 390]:
			foes.append(_enemy("mourner", Vector2(1010, y)))
		events.append({t = "help"})
	if u.hp < u.max_hp * 0.3:
		if bell_hits == 0 and bell == 0.0:
			events.append({t = "last"})
			bell = 2.0
		bell -= dt
		if bell <= 0:
			bell = 2.0
			bell_hits += 1
			for p in party:
				_hurt(p, 36.0 + 4.0 * bell_hits, "The last bell")


func _check_end() -> void:
	if _first(foes) == null:
		phase = "won"
		stop_cast()
		zones = []
		events.append({t = "won"})
	elif not me.alive or party.filter(func(p): return p.alive).size() < 2:
		phase = "lost"
		stats.wipes += 1
		why = "You died" if not me.alive else "Your party died"
		events.append({t = "lost"})


## What the enemies do next, soonest first: [{name, left}]
func upcoming() -> Array:
	var list := []
	for f in foes:
		if f.alive and f.kind in ["boss", "brute"]:
			for m in f.moves:
				if f.cast.get("name", "") != m.name:
					list.append({name = m.name, left = maxf(0, m.next), kind = m.kind})
	list.sort_custom(func(a, b): return a.left < b.left)
	return list
