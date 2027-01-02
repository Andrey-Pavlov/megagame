extends SceneTree
## Small, quick tests of the rules, without a window or key presses. They take a few seconds:
## godot --headless --path healer -s res://test.gd            all classes
## godot --headless --path healer -s res://test.gd -- druid   one class
## check.gd plays the real game with keys and mouse, balance.gd measures how hard it is.

const Sim := preload("res://sim.gd")
const Sets := preload("res://sets.gd")
const Bot := preload("res://bot.gd")
const Dungeons := preload("res://dungeons.gd")
const Loot := preload("res://loot.gd")
const Matches := preload("res://matches.gd")
const Icons := preload("res://icons.gd")
const STEP := 1.0 / 30
var count := 0
var bad := 0


func _init() -> void:
	var words := OS.get_cmdline_user_args()
	var ids: Array = Sim.HEALERS.keys().filter(func(id): return words.is_empty() or id in words)
	for id in ids:
		_kit(id)
		_sets(id)
		_casts(id)
		_numbers(id)
		_nonsense(id)
		_plays(id)
	if words.is_empty():
		_own_tricks()
		_world()
	print("All %d fine" % count if bad == 0 else "%d of %d WRONG" % [bad, count])
	quit(mini(bad, 1))


func _ok(what: String, good: bool) -> void:
	count += 1
	if not good:
		bad += 1
		print("WRONG ", what)


## A fight in which everything is learned and nobody is healthy. Without luck: heals never vary much or crit.
func _fight(id: String, number := 1) -> Sim:
	var s := Sim.new(number, "Normal", id, 1, {})
	s.pull = 0
	s._prepare()
	s.start()
	s.kit.crit = -1.0
	for p in s.party:
		p.hp = p.max_hp * 0.3
		p.took = [[0.0, 300.0]]
		p.past = [p.max_hp * 0.6]
	s.foe.pos = s.me.pos + Vector2(60, 0)
	return s


## Two and three pieces of a set both change what happens, and the words for them are there.
func _sets(id: String) -> void:
	var set: Dictionary = Sets.SETS[id]
	var ids: Array = Sim.HEALERS[id].SPELLS.map(func(x): return x.id)
	_ok("%s: three pieces with names and places" % id, set.names.size() == 3 and set.from.size() == 3 and set.from.all(func(d): return d in [0, 1, 2]))
	_ok("%s: the set lies in two dungeons" % id, set.from.min() != set.from.max())
	for x in [set.two, set.three]:
		_ok("%s: the set names real spells" % id, x[1].all(func(n): return n in ids or n.begins_with("card")))
	var sums := []
	for n in [0, 2, 3]:
		var s := Sim.new(5, "Normal", id, 1, {pieces = n, all = true})
		s.pull = 2
		s._prepare()
		s.level = 1.1
		s.start()
		var bot := preload("res://bot.gd").new()
		while s.phase == "fight" and s.fight_time < 70:
			bot.play(s, 1.0 / 20)
			s.step(1.0 / 20)
			s.events.clear()
		sums.append(s.stats.healing + s.stats.absorbed + s.stats.damage)
	_ok("%s: two pieces change the fight" % id, sums[0] != sums[1])
	if id == "bard":
		# The automatic healer never mixes its notes, so this one is tried by hand.
		sums = [0.0, 0.0, 0.0]
		for n in [2, 3]:
			var s := Sim.new(5, "Normal", id, 1, {pieces = n, all = true})
			s.start()
			s.own.notes = ["warm", "ward", "sharp"]
			for p in s.party:
				p.hp = p.max_hp * 0.3
			s.press("chorus")
			sums[n - 1] = s.stats.healing
		_ok("bard: a mixed Chorus heals more", sums[2] > sums[1] * 1.3)
	_ok("%s: the third piece changes it again" % id, sums[1] != sums[2])


## Brings about what a spell needs.
func _need(s: Sim, sp: Dictionary, friend) -> void:
	s.gcd = 0.0
	s.stop_cast()
	s.mana = 900.0
	s.holy = 5
	s.cds[sp.id] = 0.0
	s.charges[sp.id] = sp.get("charges", 1)
	if sp.has("cleans") or sp.has("cures"):
		friend.magic = {name = "Rot", left = 9.0, tick = 1.0, damage = 20.0, grow = 2.0}
	match sp.id:
		"evangelism":
			friend.atonement = 5.0
		"swiftmend":
			s.hot(friend, "rejuv", "Rejuvenation", 9.0, 1.0)
		"chorus":
			s.own.notes = ["warm", "ward", "sharp"]
		"dissonance":
			s.foe.cast = {name = "Smash", left = 2.0, total = 2.0, target = s.party[0], damage = 800, kind = "tank"}
		"draught", "steam", "sap", "powder", "glass", "haze", "uncork":
			s.own.belt = ["draught", "steam", "sap", "powder", "glass", "haze"].map(func(x): return {id = x, age = 0.0})
		"vent":
			s.own.heat = 60.0
		"payback":
			s.own.sand = 500.0
		"anchor":
			# The second press, which brings the friend back.
			s.own.anchor = friend
			s.own.health = friend.hp + 300
			s.own.left = 9.0
		"silk", "cut":
			s.own.tied = [s.party[0], s.party[3]]


func _target(s: Sim, sp: Dictionary, friend):
	return s.foe if sp.on == "foe" else s.me if sp.on == "self" else friend


## The list of spells is complete: keys, pictures, and words for the coach.
func _kit(id: String) -> void:
	var h = Sim.HEALERS[id]
	var s := _fight(id)
	var keys := {}
	var ids: Array = h.SPELLS.map(func(x): return x.id)
	for sp in h.SPELLS:
		_ok("%s: key of %s is used once" % [id, sp.name], not keys.has(sp.key))
		keys[sp.key] = true
		_ok("%s: %s has a picture" % [id, sp.name], Icons.COLORS.has(h.face(s, sp)[0]))
		_ok("%s: %s has a text" % [id, sp.name], h.face(s, sp)[2] != "")
		_ok("%s: the coach can explain %s" % [id, sp.name], h.why(s, sp.id, s.party[2]) != "")
		_ok("%s: braces in %s are closed" % [id, sp.name], sp.text.count("{") == sp.text.count("}"))
	for kind in ["heavy", "all"]:
		var list: Array = h.answers(s, kind)
		_ok("%s: knows a spell against %s" % [id, kind], not list.is_empty() and list.all(func(x): return x in ids))
	for what in ["heavy", "all", "last", "bolt", "other"]:
		_ok("%s: has a hint for %s" % [id, what], h.HINTS.get(what, "") != "")
	_ok("%s: three sets of tips" % id, h.TIPS.size() == 3)
	_ok("%s: something can be done in the first fight" % id, h.SPELLS.filter(func(x): return x.get("since", 0) == 0).size() >= 3)


## Every spell can be cast, costs what it says, has to wait as long as it says, and changes something.
func _casts(id: String) -> void:
	for sp in Sim.HEALERS[id].SPELLS:
		var s := _fight(id)
		var friend = s.party[2]
		_need(s, sp, friend)
		var target = _target(s, sp, friend)
		var no: String = s.can_cast(sp, target)
		_ok("%s: %s can be cast (%s)" % [id, sp.name, no], no == "")
		var before := _look(s)
		var mana: float = s.mana
		s.press(sp.id, friend if sp.on != "foe" else null)
		for i in 200:
			if s.casting.is_empty():
				break
			s._my_turn(STEP)
		_ok("%s: %s costs its mana" % [id, sp.name], s.mana <= mana - sp.mana + 30 and s.mana <= mana + 45)
		_ok("%s: %s has to wait" % [id, sp.name], sp.cd == 0 or s.cds[sp.id] > 0)
		_ok("%s: %s does something" % [id, sp.name], _look(s) != before)


func _look(s: Sim) -> String:
	return str([s.party.map(func(p): return [p.hp, p.shield, p.guard, p.hots.size(), p.magic.size(), p.pos, p.atonement]),
		s.foes.map(func(f): return [f.hp, f.cast.size()]), s.slowed, s.cover, s.quick_hots, s.beacon]) + str(s.own)


## A text that starts with "Heals {N}" or "N damage" tells the truth.
func _numbers(id: String) -> void:
	var heals := RegEx.create_from_string("^Heals \\{(\\d+)\\}(?! over|, and up)")
	var hurts := RegEx.create_from_string("^(\\d+) damage")
	for sp in Sim.HEALERS[id].SPELLS:
		var heal := heals.search(sp.text)
		var hurt := hurts.search(sp.text)
		if not heal and not hurt:
			continue
		var s := _fight(id)
		for p in s.party:
			p.max_hp = 9000.0
			p.hp = 1000.0
		var friend = s.party[2]
		_need(s, sp, friend)
		var f = s.foe
		var hp: float = friend.hp
		var fhp: float = f.hp
		if heal:
			var want: float = heal.get_string(1).to_float() * s.strength * s.healer.power(s, friend, sp.name)
			s.healer.effect(s, sp.id, friend)
			_ok("%s: %s heals %d, got %d" % [id, sp.name, want, friend.hp - hp], absf(friend.hp - hp - want) < want * 0.07)
		else:
			s.healer.effect(s, sp.id, f)
			var want := hurt.get_string(1).to_float()
			_ok("%s: %s does %d damage, got %d" % [id, sp.name, want, fhp - f.hp], absf(fhp - f.hp - want) < want * 0.07)


## Someone hits random keys. Nothing may break, and all numbers stay within their limits.
func _nonsense(id: String) -> void:
	var luck := RandomNumberGenerator.new()
	luck.seed = 7
	var s := Sim.new(3, "Relaxed", id, 2, {})
	s.pull = 1
	s._prepare()
	s.start()
	var sane := true
	for i in 1800:
		if s.phase != "fight":
			break
		if i % 9 == 0:
			s.press(s.healer.SPELLS[luck.randi() % s.healer.SPELLS.size()].id, s.party[luck.randi() % 5])
		if i % 60 == 0:
			s.walk = [Vector2.ZERO, Vector2.ZERO, Vector2.LEFT, Vector2.DOWN, Vector2(1, -1)][luck.randi() % 5]
		s.step(STEP)
		s.events.clear()
		for p in s.party + s.foes:
			sane = sane and is_finite(p.hp) and p.hp <= p.max_hp + 0.01 and (p.hp >= 0 or not p.alive) and p.shield >= 0 and p.pos.is_finite()
		sane = sane and s.mana >= 0 and s.mana <= Sim.MANA and s.holy >= 0 and s.holy <= 5
		for k in s.charges:
			sane = sane and s.charges[k] >= 0 and s.cds[k] >= 0
		if not sane:
			print("   after %.1f s, health %s, mana %.1f" % [s.fight_time, s.party.map(func(p): return [p.hp, p.max_hp]), s.mana])
			break
	_ok("%s: random keys break nothing" % id, sane)


## The coach wins an easy fight of every dungeon, the same way every time, and nobody wins without healing.
func _plays(id: String) -> void:
	for d in 4:
		_ok("%s: wins in %s" % [id, Sim.DUNGEONS[d].name], _run(id, d, "good").phase == "won")
	var a := _run(id, 0, "good")
	var b := _run(id, 0, "good")
	_ok("%s: the same start gives the same fight" % id, a.fight_time == b.fight_time and a.stats.healing == b.stats.healing)
	if id == "disc":
		_ok("Nobody wins a hard fight without a healer", _run(id, 1, "none").phase == "lost")


func _run(id: String, dungeon: int, style: String) -> Sim:
	var s := Sim.new(2, "Normal", id, dungeon, {})
	s.pull = s.many() - 1 if dungeon == 1 and style == "none" else 0
	s._prepare()
	s.level *= 1.0 if style == "none" else 0.75
	s.start()
	var bot := Bot.new()
	bot.style = style
	while s.phase == "fight" and s.fight_time < 300:
		bot.play(s, STEP)
		s.step(STEP)
		s.events.clear()
	return s


## What makes a class special.
func _own_tricks() -> void:
	var s := _fight("disc")
	s.party[2].atonement = 9.0
	s.my_damage(s.foe, 200.0)
	_ok("Disc: damage heals who has Atonement, and nobody else", s.party[2].hp > s.party[2].max_hp * 0.3 + 50 and s.party[3].hp == s.party[3].max_hp * 0.3)
	s = _fight("paladin")
	s.holy = 0
	s.healer.effect(s, "shock", s.party[2])
	_ok("Paladin: Holy Shock earns Holy Power and feeds the Beacon", s.holy == 1 and s.party[0].hp > s.party[0].max_hp * 0.3 + 50)
	s.healer.effect(s, "wrath", s.me)
	s.healer.effect(s, "hammer", s.foe)
	_ok("Paladin: Avenging Wrath doubles what you earn", s.holy == 3)
	s = _fight("holy")
	s.cds.serenity = 20.0
	s.cds.sanctify = 20.0
	s.healer.effect(s, "holyfire", s.foe)
	_ok("Holy: Holy Fire brings both Words back sooner", s.cds.serenity == 18 and s.cds.sanctify == 18)
	s = _fight("druid")
	s.hot(s.party[2], "rejuv", "Rejuvenation", 9.0, 1.0)
	s.party[2].hots.rejuv.left = 5.0
	s.healer.effect(s, "dwrath", s.foe)
	_ok("Druid: Wrath makes running heals last longer", s.party[2].hots.rejuv.left > 5.5)
	s = _fight("monk")
	s.hot(s.party[2], "mist", "Renewing Mist", 9.0, 1.0)
	s.party[2].hp = s.party[2].max_hp
	s.healer.tick(s, STEP)
	_ok("Monk: mist drifts from a healthy friend to a hurt one", not s.party[2].hots.has("mist") and s.party.any(func(p): return p.hots.has("mist")))
	s = _fight("evoker")
	s.healer.effect(s, "embrace", s.party[3])
	_ok("Evoker: Verdant Embrace leaves two Echoes", s.own.echo.size() == 2)
	var hp: float = s.party[3].hp
	s.healer.effect(s, "flame", s.party[2])
	_ok("Evoker: an Echo copies the next heal once", s.party[3].hp > hp + 150 and s.own.echo.is_empty())
	s = _fight("shaman")
	s.healer.effect(s, "stream", s.me)
	hp = s.lowest().hp
	for i in 60:
		s.healer.tick(s, STEP)
	_ok("Shaman: a totem heals by itself", s.party.any(func(p): return p.hp > p.max_hp * 0.3 + 40))
	s = _fight("bloodbinder")
	s.party[2].greed = {name = "Greed", left = 5.0, total = 5.0}
	_ok("Bloodbinder: no Sacrifice that would kill you", s.can_cast(s.spell("sacrifice"), s.party[2]) != "")
	s.healer.effect(s, "even", s.me)
	var parts: Array = s.party.map(func(p): return roundi(p.hp / p.max_hp * 100))
	_ok("Bloodbinder: Even Out makes everyone equal", parts.max() - parts.min() <= 1)
	s = _fight("bard")
	s.own.on_beat = true
	hp = s.party[2].hp
	s.healer.effect(s, "warm", s.party[2])
	var strong: float = s.party[2].hp - hp
	s.own.on_beat = false
	hp = s.party[2].hp
	s.healer.effect(s, "warm", s.party[2])
	_ok("Bard: on the beat is stronger", strong > (s.party[2].hp - hp) * 1.2)
	s = _fight("shepherd")
	s.healer.tick(s, 20.0)
	_ok("Shepherd: animals grow up", s.healer.size(s, "tortoise") == 1)
	s.healer.effect(s, "tortoise", s.party[2])
	_ok("Shepherd: an animal that moves is small again", s.healer.size(s, "tortoise") == 0 and s.healer.incoming(s, s.party[2], 100.0) < 90)
	s = _fight("tarot")
	s.own.hand = ["sun", "swords", "tower"]
	s.healer.effect(s, "fortune", s.me)
	_ok("Tarot: Fortune keeps the good cards", "cups" in s.own.hand and "sun" in s.own.hand)
	s = _fight("tinker")
	s.own.heat = 95.0
	s.healer.effect(s, "weld", s.party[2])
	_ok("Tinker: too much heat blows up", s.own.heat == 30 and s.gcd > 2)
	s.own.heat = 80.0
	s.healer.effect(s, "coolant", s.me)
	_ok("Tinker: Coolant cools and protects", s.own.heat == 35 and s.party.any(func(p): return p.shield > 200))
	s = _fight("threadweaver")
	s.own.tied = [s.party[0]]
	s.party[0].pos = Vector2(900, 260)
	s.me.pos = Vector2(560, 260)
	s.foe.pos = Vector2(730, 260)
	hp = s.foe.hp
	s.healer._pull(s)
	_ok("Threadweaver: a thread cuts who stands in it", s.foe.hp < hp)
	s.foe.pos = Vector2(730, 420)
	hp = s.foe.hp
	s.healer._pull(s)
	_ok("Threadweaver: but nobody else", s.foe.hp == hp)


## Dungeons, loot and the table of matches fit together.
func _world() -> void:
	var s := Sim.new(1, "Normal", "holy", 0, {})
	for d in Dungeons.DUNGEONS:
		for f in d.fights:
			for k in f.foes:
				_ok("%s: enemy %s exists" % [f.name, k], s._enemy(k, Vector2.ZERO) != null)
			for danger in f.get("learn", []):
				_ok("%s: %s can be learned" % [f.name, danger], Dungeons.LESSONS.has(danger))
	for id in Sim.HEALERS:
		_ok("%s: has been measured in every fight" % id, Matches.LEVELS.has(id) and Matches.LEVELS[id].size() == Matches.FIGHTS.size())
		_ok("%s: no fight is out of reach" % id, Matches.LEVELS[id].min() >= 1.0)
		var all := range(Matches.FIGHTS.size()).map(func(i): return Matches.of(id, int(Matches.FIGHTS[i][0]) - 1, int(Matches.FIGHTS[i][2]) - 1))
		_ok("%s: some fights suit it, some don't" % id, 1 in all and -1 in all)
	for r in Loot.RELICS:
		_ok("%s: belongs to a class that exists" % r, Loot.RELICS[r].who == "" or Sim.HEALERS.has(Loot.RELICS[r].who))
	# The Hollow King plays to a rhythm: Greed is over before the next Verdict ends.
	var moves: Array = s._enemy("king", Vector2.ZERO).moves
	var greed: Dictionary = moves.filter(func(m): return m.name == "Greed")[0]
	var verdict: Dictionary = moves.filter(func(m): return m.name == "Verdict")[0]
	_ok("Hollow King: Greed and Verdict never overlap", greed.every == verdict.every)
	# A key pressed a little early waits for its turn, and is not lost.
	s = _fight("holy")
	s.press("hflash", s.party[2])
	for i in 200:
		if s.casting.is_empty() or s.casting.left < 0.3:
			break
		s._my_turn(STEP)
	s.press("serenity", s.party[3])
	_ok("A key pressed early is kept", s.queued.get("id", "") == "serenity")
