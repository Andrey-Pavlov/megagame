extends SceneTree
## Plays with real key presses and mouse clicks and checks what happens:
## godot --headless --path healer -s res://check.gd

const Sim := preload("res://sim.gd")
var main
var bad := 0


func _init() -> void:
	_run.call_deferred()


func _ok(what: String, good: bool) -> void:
	print("ok    " if good else "WRONG ", what)
	bad += int(not good)


func _key(k: int, down := true) -> void:
	var e := InputEventKey.new()
	e.physical_keycode = k
	e.keycode = k
	e.pressed = down
	Input.parse_input_event(e)
	await _wait(3)
	if down and k not in [KEY_A, KEY_D]:
		await _key(k, false)


func _mouse(at: Vector2, click := false) -> void:
	var m := InputEventMouseMotion.new()
	m.position = at
	m.global_position = at
	root.push_input(m, true)
	await _wait(2)
	if click:
		for down in [true, false]:
			var b := InputEventMouseButton.new()
			b.button_index = MOUSE_BUTTON_LEFT
			b.pressed = down
			b.position = at
			b.global_position = at
			root.push_input(b, true)
		await _wait(2)


func _wait(n: int) -> void:
	for i in n:
		await physics_frame
		await process_frame


func _run() -> void:
	main = load("res://main.tscn").instantiate()
	root.add_child(main)
	await _wait(3)
	main.teach = false
	await _lessons()
	await _journal()
	_hours()
	_bottles()
	await _mouse(Vector2(200, 397), false)
	main._play("Normal")
	await _wait(2)
	var s = main.sim
	await _key(KEY_SPACE)
	_ok("Space starts the fight", s.phase == "fight")
	await _mouse(main._frame(2).get_center())
	await _key(KEY_1)
	_ok("Shield goes to the friend under the mouse", s.party[2].shield > 0 and s.party[0].shield == 0)
	_ok("Shield gives Atonement and costs mana", s.party[2].atonement > 14 and s.mana < 1000)
	await _mouse(main._frame(3).get_center(), true)
	_ok("A click selects a friend", s.selected == s.party[3])
	await _mouse(Vector2(640, 300))
	await _wait(80)
	await _key(KEY_1)
	_ok("Without pointing, the selected friend is used", s.party[3].atonement > 14)
	await _key(KEY_F1)
	_ok("F1 selects the tank", s.selected == s.party[0])
	var old = s.foe
	await _key(KEY_TAB)
	_ok("Tab changes the enemy", s.foe != old)
	await _wait(80)
	await _key(KEY_E)
	_ok("Smite starts a cast", not s.casting.is_empty() and s.casting.spell.id == "smite")
	await _key(KEY_D)
	_ok("Walking stops the cast", s.casting.is_empty() and s.me.pos.x > s.me.home.x)
	await _key(KEY_D, false)
	s.party[2].hp = 500.0
	s.party[2].atonement = 10.0
	s.my_damage(s.foe, 100.0)
	_ok("Damage heals through Atonement", s.party[2].hp > 540)
	await _wait(80)
	var button := Vector2(main.sim_left() + 27 + 62 * 6, 665)
	await _mouse(button, true)
	_ok("Clicking a spell casts it", not s.casting.is_empty() and s.casting.spell.id == "smite")
	await _wait(20)
	_ok("The coach says something", main.advice.size() > 0 or not s.casting.is_empty())
	await _key(KEY_H)
	await _wait(20)
	_ok("H switches the coach off", main.advice.is_empty())
	_ok("Later spells are locked", s.can_cast(s.spell("radiance"), s.me) != "")
	await _key(KEY_ESCAPE)
	var t: float = s.fight_time
	await _wait(10)
	_ok("Esc pauses", main.paused and s.fight_time == t)
	await _key(KEY_ESCAPE)
	s.me.hp = 1.0
	s._hurt(s.me, 50.0, "Toll")
	await _wait(3)
	_ok("Dying loses the fight, with a report", s.phase == "lost" and s.deaths[-1].hits.size() > 0)
	await _key(KEY_SPACE)
	_ok("Space tries again with everyone alive", s.phase == "ready" and s.me.alive and s.mana == 1000)
	for i in 3:
		await _key(KEY_SPACE)
		for f in s.foes:
			f.hp = 0
			f.alive = false
		await _wait(3)
		_ok("Fight %d can be won" % (i + 1), s.phase == "won" and s.pull == i)
		await _key(KEY_SPACE)
		if s.phase == "won" and main.sim:
			await _key(KEY_SPACE)   # The first one only turned the loot.
	_ok("After the last fight comes the menu", main.sim == null)
	for id in main.Sim.HEALERS:
		main.class_id = id
		main._play("Relaxed")
		main.sim.pull = 2
		main.sim._prepare()
		main.sim.start()
		for sp in main.sim.healer.SPELLS:
			main.sim.holy = 5
			main.sim.gcd = 0.0
			main.sim.stop_cast()
			main.sim.me.magic = {name = "Rot", left = 9.0, tick = 1.0, damage = 1.0, grow = 0.0}
			main.sim.foe.pos = main.sim.me.pos + Vector2(60, 0)
			for p in main.sim.party:
				p.hp = p.max_hp * 0.5
				p.took = [[main.sim.fight_time, 200.0]]
			main.sim.mana = 1000.0
			main.sim.me.weak = 0.0
			if id == "evoker":
				main.sim.own.echo = []
			if id == "bard":
				main.sim.own.notes = ["warm", "ward", "sharp"]
			if id == "alchemist":
				main.sim.own.belt = ["draught", "steam", "sap", "powder", "glass", "haze"].map(func(x): return {id = x, age = 0.0}) if sp.has("bottle") or sp.id == "uncork" else []
				main.sim.own.mix = ""
			if id == "hourkeeper":
				main.sim.own.sand = 500.0
			if id == "tinker":
				main.sim.own.heat = 50.0
			if id == "threadweaver":
				main.sim.own.tied = [main.sim.party[0], main.sim.party[3]]
			main.sim.foe.cast = {name = "Smash", left = 2.0, total = 2.0, target = main.sim.party[0], damage = 10, kind = "tank"}
			var friend = main.sim.party[2]
			friend.magic = main.sim.me.magic.duplicate()
			if sp.id == "swiftmend":
				main.sim.hot(friend, "rejuv", "Rejuvenation", 9.0, 1.0)
			var target = main.sim.foe if sp.on == "foe" else friend if sp.on != "self" else main.sim.me
			_ok("%s: %s can be cast" % [id, sp.name], main.sim.can_cast(sp, target) == "")
			main.sim.press(sp.id, friend)
			main.sim.kit.pieces = 3
			var box: Rect2 = main._tip_box(sp)
			var words: Array = main._tip_words(sp)
			var need: Vector2 = main.font.get_multiline_string_size(words[1], HORIZONTAL_ALIGNMENT_LEFT, box.size.x - 32, 16)
			var title: float = main.font.get_string_size(words[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x
			_ok("%s: the tooltip of %s fits" % [id, sp.name], Rect2(0, 0, 1280, 720).encloses(box) and need.y + 42 <= box.size.y and need.x <= box.size.x - 32 and title <= box.size.x - 30)
			_ok("%s has an explanation" % sp.name, main.sim.healer.why(main.sim, sp.id, friend) != "" and main.Icons.COLORS.has(main.sim.healer.face(main.sim, sp)[0]))
			await _wait(1)
	main.class_id = "evoker"
	main._play("Relaxed")
	s = main.sim
	s.start()
	await _key(KEY_3)
	await _wait(125)
	await _key(KEY_3)
	_ok("A held breath is let go in the third stage", s.casting.is_empty() and s.own.stage == 3)
	main.class_id = "bloodbinder"
	main._play("Relaxed")
	s = main.sim
	# Without the random gear of earlier tests, which changes the numbers.
	s.equip({fx = [], relic = "", hp = 0.0})
	s.start()
	s.press("transfuse", s.party[0])
	_ok("The Bloodbinder pays with health", s.me.hp < s.me.max_hp - 80 and s.mana == 1000)
	# The later dungeons and their new kinds of trouble.
	main.class_id = "holy"
	for which in [1, 2]:
		main.dungeon = which
		main._play("Relaxed")
		s = main.sim
		_ok("All spells are known in dungeon %d" % (which + 1), s.can_cast(s.spell("sanctify"), s.me) == "")
		for i in 3:
			await _key(KEY_SPACE)
			for k in s.foes:
				for m in k.moves:
					s._land(k, m.merged({target = s.party[3]}))
			await _wait(2)
			_ok("%s: every enemy spell works" % s.fight().name, s.phase == "fight")
			for f in s.foes:
				f.hp = 0
				f.alive = false
			s.storm = {}
			await _wait(3)
			_ok("%s can be won" % s.fight().name, s.phase == "won" and s.pull == i)
			await _key(KEY_SPACE)
			if s.phase == "won" and main.sim:
				await _key(KEY_SPACE)
	main.dungeon = 1
	main._play("Relaxed")
	s = main.sim
	s.start()
	var w = s.party[3]
	w.hp = 400.0
	w.swallow = {name = "Barnacles", left = 9.0, total = 9.0, eats = 300.0, most = 300.0, damage = 0}
	s.heal_exact(w, 200.0, "test")
	_ok("A wound swallows healing", w.hp == 400 and w.swallow.eats == 100)
	s.heal_exact(w, 200.0, "test")
	_ok("A closed wound lets the rest through", w.hp == 500 and w.swallow.is_empty())
	w.magic = {name = "Living Bomb", left = 9.0, tick = 1.0, damage = 1.0, grow = 0.0, bomb = 300}
	s.party[4].pos = w.pos + Vector2(40, 0)
	var before: float = s.party[4].hp
	_ok("A bomb next to friends says wait", not s.clear(w) and main.alerts().any(func(x): return x.has("wait")))
	s.clean(w)
	_ok("A bomb hurts who is near", s.party[4].hp < before)
	main.dungeon = 0
	# What the screen warns about.
	for id in main.Sim.HEALERS:
		main.class_id = id
		main._play("Relaxed")
		s = main.sim
		s.pull = 2
		s._prepare()
		s.start()
		s.party[3].magic = {name = "Grave Mark", left = 9.0, tick = 1.0, damage = 1.0, grow = 0.0}
		s.holy = 5
		if id == "alchemist":
			s.own.belt = [{id = "steam", age = 0.0}]
		for kind in ["tank", "all"]:
			s.foe.cast = {name = "Blow", left = 2.0, total = 2.0, target = s.party[0] if kind == "tank" else null, damage = 10, kind = kind}
			var rows: Array = main.alerts()
			_ok("%s: warns of a hit on %s, with a key" % [id, kind], rows.any(func(x): return x.kind == kind and x.key != ""))
			_ok("%s: says whom to clean" % id, rows[0].kind == "magic" and main.sim.party[3].name in rows[0].text and (rows[0].key != "" or rows[0].stuck and "can't" in s.healer.CURE))
	main.class_id = "threadweaver"
	main._play("Relaxed")
	s = main.sim
	s.start()
	s.press("knot", s.party[0])
	s.me.pos = s.party[0].pos - Vector2(340, 0)
	_ok("A long thread is tight", s.healer.tight(s, s.party[0]) > 0.7)
	s.me.pos = Vector2(100, 260)
	s.healer.tick(s, 0.01)
	_ok("Too long a thread snaps", s.own.tied.is_empty())
	main.class_id = "shepherd"
	main._play("Relaxed")
	s = main.sim
	s.start()
	s.healer.tick(s, 15.0)
	var grown: float = s.healer.size(s, "hare")
	s.press("hare", s.party[3])
	_ok("Animals grow, and start small after a move", grown == 1.0 and s.healer.size(s, "hare") == 0.0)
	for id in main.Sim.HEALERS:
		for sp in main.Sim.HEALERS[id].SPELLS:
			var key: int = sp.key
			if main.Sim.HEALERS[id].SPELLS.filter(func(x): return x.key == key).size() != 1:
				_ok("%s: every spell has its own key" % id, false)
	_progress()
	await _screens()
	print("All fine" if bad == 0 else "%d wrong" % bad)
	quit(bad)


## Loot without a screen.
func _progress() -> void:
	var Loot = main.Loot
	var l = Loot.new()
	l.rng.seed = 4
	_ok("Without gear you start on Relaxed", l.score() == 0 and l.fitting() == 0)
	var longest := 0
	var since := 0
	for i in 400:
		var got: Dictionary = l.reward("bard", 1, i % 3, true, true)
		since += 1
		if got.drops.any(func(d): return d.has("relic")):
			longest = maxi(longest, since)
			since = 0
	_ok("400 bosses give every relic once", l.relics.size() == 20 and Loot.RELICS.keys().all(func(r): return l.relics.count(r) == (0 if Loot.RELICS[r].has("epic") else 1)))
	_ok("Never more than 15 bosses without a relic (it was %d)" % longest, longest <= 15)
	_ok("The bag never overflows", l.bag.size() <= Loot.BAG)
	_ok("Your own relic is carried at once", l.relic_of("bard") != "")
	l.use_relic("valve", "bard")
	_ok("The relic of another class can't be used", l.relic_of("bard") != "valve")
	l.worn = {}
	for s in Loot.SLOTS:
		l.worn[s] = {slot = s, level = 2, rarity = 1, fx = "", name = "Test"}
	_ok("Gear score adds up, and gear chooses the difficulty", l.score() == 72 and l.fitting() == 1)
	l.worn.staff.level = 3
	_ok("Better gear moves it up", l.fitting() == 2)
	for s in Loot.SLOTS:
		l.worn[s].level = 9
	_ok("Never beyond what you opened", l.fitting() == 2)
	l.clear_dungeon(1, 2, "Bard")
	_ok("Clearing Brutal opens Depth 1", l.highest() == 3 and l.fitting() == 3)
	l.worn.staff.level = 2
	l.dust = 30
	_ok("Dust makes an item stronger", l.upgrade(l.worn.staff) and l.worn.staff.level == 3 and l.dust == 0 and not l.upgrade(l.worn.staff))
	_ok("Level 2 at 100 experience, never above 20", _level(l, 99) == 1 and _level(l, 100) == 2 and _level(l, 300) == 3 and _level(l, 9999999) == 20)
	for n in range(1, 20):
		if _level(l, Loot.xp_at(n)) != n:
			_ok("Level %d starts where the bar says" % n, false)
	l.bounty = {who = "bard", dungeon = 2}
	var paid: Dictionary = l.reward("bard", 1, 2, true, true, true)
	_ok("A bounty gives an epic item", paid.bounty and paid.drops[0].item.rarity == 2)
	_ok("No bounty in the middle of a dungeon", not l.reward("bard", 1, 2, true, true).bounty)

	# Sets: three pieces for every class, each from its own dungeon.
	var owner = Loot.new()
	owner.rng.seed = 9
	_ok("No piece in the wrong dungeon", owner.missing("hourkeeper", 2).is_empty() and owner.piece_chance("hourkeeper", 1, 2) == 0)
	var runs := 0
	while owner.found("hourkeeper").size() < 3 and runs < 40:
		runs += 1
		owner.reward("hourkeeper", 1, 1 if owner.missing("hourkeeper", 1) else 0, true, true, true)
	_ok("A set takes some runs, but not forever (%d)" % runs, runs >= 3 and runs <= 12)
	_ok("Only its own class wears it", owner.kit("hourkeeper").pieces == 3 and owner.kit("disc").pieces == 0)
	owner.reward("disc", 1, 3, true, true, true)
	_ok("The epic dungeon always has a piece", owner.found("disc").size() == 1)
	owner.reward("disc", 1, 0, true, true)
	_ok("Only the last boss carries pieces", owner.found("disc").size() == 1)
	l.pieces = owner.pieces

	# Saving, and a save that broke.
	var path := "user://test_progress.json"
	_ok("Saves", l.save(path) and l.save(path))
	var b = Loot.new()
	_ok("Loads the same again", b.load_from(path) and b.score() == l.score() and b.bag == l.bag and b.relics == l.relics and b.xp == l.xp and b.cleared == l.cleared and b.dust == l.dust and b.bounty == l.bounty and b.active == l.active and b.found("hourkeeper").size() == 3)
	FileAccess.open(path, FileAccess.WRITE).store_string("{\"dust\": 3, \"ba")
	var c = Loot.new()
	_ok("A broken save falls back to the copy", c.load_from(path) and c.score() == l.score())
	FileAccess.open(path, FileAccess.WRITE).store_string(JSON.stringify({dust = "x", bag = [3, {slot = "hat"}, {slot = "ring", level = -4, rarity = 99, fx = "nope"}], worn = [], relics = ["valve", "junk", 7], pieces = {hourkeeper = ["hat", "ring", "ring"], disc = 3}, dry = [], xp = 5, cleared = {"0": 1}, bounty = {who = 3}, active = {bard = 4}}))
	var e = Loot.new()
	_ok("Nonsense in a save is left out", e.load_from(path) and e.dust == 0 and e.bag.size() == 1 and e.bag[0].level == 1 and e.bag[0].rarity == 2 and e.relics == ["valve"] and e.found("hourkeeper") == ["ring"] and e.found("disc").is_empty() and e.highest() == 2)
	for p in [path, path + ".old"]:
		DirAccess.remove_absolute(p)

	# What gear does in a fight.
	var Sim = main.Sim
	for k in Loot.TWISTS:
		if not range(3, 20).any(func(r): return k in Loot.twists(r, 0)):
			_ok("Twist %s is somewhere" % k, false)
	var s = Sim.new(1, "Depth 1", "holy", 0, {hp = 0.1, fx = ["ward"], relic = "phoenix"})
	_ok("Robes give health", is_equal_approx(s.party[0].max_hp, 2310))
	s.start()
	s._hurt(s.party[3], 5000.0, "Test")
	s._hurt(s.party[3], 5000.0, "Test")
	_ok("The Phoenix Feather saves one friend, once", s.phoenix and not s.party[3].alive)
	# Every relic has to make a difference for its class.
	for id in Loot.RELICS:
		if Loot.RELICS[id].who and id != "endless_echo":
			_ok("%s changes a fight" % Loot.RELICS[id].name, _healed(id, "") != _healed(id, id))

	s = Sim.new(1, "Normal", "evoker", 0, {relic = "endless_echo"})
	s.start()
	s.own.echo = [s.party[0], s.party[2]]
	var first: int = s.healer._echoes(s, s.party[3]).size()
	_ok("Echoes work twice with the relic", first == 2 and s.healer._echoes(s, s.party[3]).size() == 2 and s.own.echo.is_empty())


func _level(l, xp: int) -> int:
	l.xp.test = xp
	return l.level_of("test")


## All healing of half a minute with fixed luck.
func _healed(id: String, relic: String) -> float:
	var who: String = main.Loot.RELICS[id].who
	var s = main.Sim.new(5, "Normal", who, 0, {relic = relic})
	s.pull = 2
	s._prepare()
	s.start()
	s.level = 1.15
	var b = main.Bot.new()
	for i in 1500:
		b.play(s, 1.0 / 30)
		if who == "tinker" and i == 900:
			s.own.heat = 99.0
			s.healer._warm(s, 5.0)
		s.step(1.0 / 30)
		s.events.clear()
	return s.stats.healing + s.stats.absorbed + s.stats.damage


## Menu, gear screen and the reveal, with the mouse.
func _screens() -> void:
	main._home()
	main.loot = main.Loot.new()
	main.treasure = main.Treasure.new(main, main.loot)
	main.loot.next_bounty(main.Sim.HEALERS.keys())
	main._fit(true)
	await _wait(2)
	_ok("The menu starts on Relaxed", main.rung == 0)
	await _mouse(Vector2(503, 575), true)
	_ok("The arrow goes one step up", main.rung == 1)
	await _mouse(Vector2(600, 686), true)
	_ok("A click on the bounty chooses it", main.class_id == main.loot.bounty.who and main.dungeon == main.loot.bounty.dungeon)
	await _mouse(Vector2(750, 575), true)
	_ok("Play starts on that step", main.sim != null and main.sim.rung == 1)
	var s = main.sim
	s.pull = 2
	s._prepare()
	await _key(KEY_SPACE)
	for f in s.foes:
		f.alive = false
	s._check_end()
	await _wait(3)
	_ok("A boss drops something, and you wear it", main.treasure.got.drops.size() >= 1 and main.loot.score() > 0)
	_ok("The dungeon counts as cleared", main.loot.cleared.size() == 1)
	_ok("A new bounty is waiting", main.treasure.got.bounty and main.loot.bounty.who != s.class_id)
	await _key(KEY_SPACE)
	_ok("Space first turns all cards", main.sim != null and main.treasure.done())
	await _key(KEY_G)
	_ok("G opens the gear", main.gear_open)
	var item: Dictionary = main.loot.roll_item(4, 0, true, true)
	main.loot.bag = [item]
	await _mouse(Vector2(448, 142), true)
	await _mouse(Vector2(900, 336), true)
	_ok("Wearing an item with the mouse", is_same(main.loot.worn[item.slot], item))
	await _key(KEY_ESCAPE)
	await _key(KEY_SPACE)
	_keys()
	await _seals()
	_ok("Back in the menu", main.sim == null and not main.gear_open)


## Changing keys.
func _keys() -> void:
	var K = main.Keys
	var Sim = main.Sim
	for id in Sim.HEALERS:
		var h: GDScript = Sim.HEALERS[id]
		_ok("%s: Q is only for magic, and every key has a slot" % id, h.SPELLS.all(func(s): return K.SLOTS.has(s.key) and (s.has("cleans") or s.has("cures")) == (s.key == KEY_Q)))
		var first = Sim.new(1, "Relaxed", id, 0)
		first.start()
		first.party[3].magic = {name = "Rot", left = 9.0, tick = 1.0, damage = 1.0, grow = 0.0}
		# Presses what the game tells it to, like a beginner would.
		var took := 0.0
		while first.party[3].magic and took < 9.0:
			took += 0.1
			first.party[3].magic.left = 9.0
			var c: Dictionary = h.cure(first, first.party[3])
			if c.id and c.left <= 0 and first.gcd <= 0 and not first.casting:
				first.press(c.id, first.foe if first.spell(c.id).on == "foe" else first.party[3])
			first.step(0.1)
		_ok("%s: gets rid of magic in the very first fight, in %.1f s" % [id, took], first.party[3].magic.is_empty() and took < 7) if "can't" not in h.CURE else _ok("%s: says that it can't remove magic" % id, h.cure(first, first.party[3]).id == "")
		_ok("%s: has all spells at once after a whole dungeon" % id, Sim.new(1, "Relaxed", id, 0, {all = true}).learned == 2)
		# Every key named in a text belongs to the spell before it.
		var all: Array = h.SPELLS.map(func(s): return OS.get_keycode_string(s.key))
		var re := RegEx.create_from_string("\\(([1-5QERFT])\\)")
		for list in h.TIPS + [h.HINTS.values()] if "HINTS" in h.get_script_constant_map() else h.TIPS:
			for t in list:
				for hit in re.search_all(t):
					if hit.get_string(1) not in all:
						_ok("%s: no spell on %s" % [id, hit.get_string()], false)
	# Nothing is locked: every class can win every fight on Normal without gear, some with more trouble.
	for id in Sim.HEALERS:
		var m: Array = main.Matches.LEVELS[id]
		var marks := range(12).map(func(i): return main.Matches.of(id, i / 3, i % 3))
		_ok("%s: can win everywhere, suits some fights and is challenged in others" % id, m.size() == 11 and m.slice(0, 8).min() >= 1.05 and m.min() >= 1.0 and 1 in marks and -1 in marks)
	var groups := {}
	for i in 60:
		var g = Sim.new(1, "Normal", "disc", 1)
		g.hire(i)
		groups[g.quality()] = true
		if absi(g.quality()) > Sim.SPREAD or g.party[1].name != "You" or g.party[1].skill != 0 or g.party[3].name == g.party[4].name:
			_ok("Teammates stay within bounds", false)
	_ok("Teammates differ from run to run", groups.size() >= 5)
	main._play("Normal")
	var names: Array = main.sim.party.map(func(p): return [p.name, p.skill, p.gear])
	main.sim.phase = "won"
	main.sim.go_on()
	_ok("The same group stays for the whole dungeon", names == main.sim.party.map(func(p): return [p.name, p.skill, p.gear]))
	main._home()
	var Icons = main.Icons
	for id in Sim.HEALERS:
		for s in Sim.HEALERS[id].SPELLS:
			if (s.has("cleans") or s.has("cures")) != (Icons.kind(s.id) == "magic") or s.has("guards") and Icons.kind(s.id) != "protect" or s.on == "foe" and Icons.kind(s.id) != "attack":
				_ok("%s: the icon of %s says what it does" % [id, s.name], false)
	var k = K.new(main)
	_ok("Texts stay as they are with normal keys", k.text("Shield (1)") == "Shield (1)")
	k.waiting = KEY_Q
	_ok("Walking keys are refused", not k.take(KEY_W) and k.waiting == KEY_Q)
	_ok("A mouse button works", k.take(K.MOUSE + MOUSE_BUTTON_XBUTTON1) and k.of(KEY_Q) == "Mouse 4")
	k.waiting = KEY_R
	k.take(KEY_1)
	_ok("A used key trades places", k.code(KEY_R) == KEY_1 and k.code(KEY_1) == KEY_R)
	k.waiting = KEY_F
	k.take(KEY_2 | KEY_MASK_SHIFT)
	_ok("Texts show your keys", k.text("Flash (1), then press Q, 1+2, Hymn (F)") == "Flash (R), then press Mouse 4, R+2, Hymn (Shift+2)")
	var e := InputEventKey.new()
	e.physical_keycode = KEY_2
	_ok("2 alone is still 2", k.slot_of(e) == KEY_2)
	e.shift_pressed = true
	_ok("Shift+2 is the other spell", k.slot_of(e) == KEY_F)
	e.physical_keycode = KEY_E
	_ok("Shift+E is still E", k.slot_of(e) == KEY_E)
	k.save("user://test_keys.cfg")
	var again = K.new(main)
	again.load_from("user://test_keys.cfg")
	_ok("Keys are saved", again.mine == k.mine)
	DirAccess.remove_absolute("user://test_keys.cfg")


## You only read about a danger after you met it.
func _journal() -> void:
	var D = main.Sim.Dungeons
	var used := {}
	for d in D.DUNGEONS.size():
		for f in D.DUNGEONS[d].fights:
			_ok("%s: the journal page fits the screen" % f.name, f.learn.size() <= 6)
			for x in f.learn:
				used[x] = true
				_ok("%s has a lesson" % x, D.LESSONS.has(x))
			for kind in f.foes:
				for k in D.ENEMIES[kind].get("moves", []):
					if k.name not in f.learn:
						_ok("%s is on the page of %s" % [k.name, f.name], false)
	_ok("No lesson without a fight", used.size() == D.LESSONS.size())
	_ok("At first you know nothing", main.journal.unread() > 30)
	main._play("Normal")
	var s = main.sim
	s.pull = 2
	s._prepare()
	s.start()
	s.party[3].magic = {name = "Grave Mark", left = 9.0, tick = 9.0, damage = 1.0, grow = 0.0}
	s.foe.cast = {name = "Toll", left = 2.0, total = 2.0, target = null, damage = 10, kind = "all"}
	_ok("A new danger shows, but not what to do about it", main.alerts().size() == 2 and main.alerts().all(func(x): return x.key == ""))
	s._land(s.foe, s.foe.cast)
	s.foe.cast = {}
	_ok("Nothing is explained during the fight", not main.journal.knows("Toll"))
	var xp: int = main.loot.xp.get("disc", 0)
	s.me.hp = 0.0
	s.me.alive = false
	await _wait(4)
	_ok("After a wipe the journal opens with what was new", s.phase == "lost" and main.journal.open and "Toll" in main.journal.fresh and main.journal.knows("Toll"))
	_ok("What you did not meet stays secret", not main.journal.knows("The last bell"))
	_ok("A wipe pays experience", main.loot.xp.disc > xp)
	await _key(KEY_SPACE)
	_ok("Space closes the journal first", not main.journal.open and s.phase == "lost")
	await _key(KEY_SPACE)
	_ok("And then tries again", s.phase == "ready")
	s.start()
	s.foe.cast = {name = "Toll", left = 2.0, total = 2.0, target = null, damage = 10, kind = "all"}
	_ok("The next time it says what to press", main.alerts().any(func(x): return x.kind == "all" and x.key != ""))
	main.loot.save("user://test_known.json")
	var again = main.Loot.new()
	_ok("What you know is saved", again.load_from("user://test_known.json") and again.known == main.loot.known)
	again._take({cleared = {"0": {"1": "Druid"}}})
	_ok("An old save knows the dungeons it cleared", "Toll" in again.known and "Ashfall" not in again.known)
	DirAccess.remove_absolute("user://test_known.json")
	main._home()
	main.loot.xp.clear()
	main.loot.known = D.LESSONS.keys()


## Seals, the epic dungeon and The Wager.
func _seals() -> void:
	var Sim = main.Sim
	var Loot = main.Loot
	main._home()
	main.loot = Loot.new()
	main.loot.known = Sim.Dungeons.LESSONS.keys()
	main.treasure = main.Treasure.new(main, main.loot)
	main.loot.next_bounty(Sim.HEALERS.keys())
	main.class_id = "disc"
	main.rung = 1
	var l = main.loot
	l.reward("disc", 1, 0, true, true)
	_ok("A boss pays seals", l.seals == Loot.earns(1, true) and l.seals >= 4)
	_ok("A challenge pays more", Loot.earns(3, true, 0.0, true) > Loot.earns(3, true))
	# The epic dungeon.
	main.dungeon = 3
	l.seals = 39
	main._go()
	_ok("Without enough seals the epic dungeon stays shut", main.sim == null and l.seals == 39 and l.open.is_empty())
	l.seals = 45
	main._go()
	_ok("Opening it costs seals once", main.sim != null and l.seals == 5)
	main._home()
	main._go()
	_ok("It stays open until you win", main.sim != null and l.seals == 5)
	var s = main.sim
	s.start()
	s.party[2].hp = s.party[2].max_hp * 0.6
	s._land(s.foe, {name = "Verdict", kind = "judge", damage = 300.0, need = 0.7})
	_ok("Verdict only hits who is below the line", s.party[2].hp < s.party[2].max_hp * 0.5 and s.party[3].hp == s.party[3].max_hp)
	s.chain = {a = s.party[3], b = s.party[4], name = "Chains", left = 9.0, total = 9.0, tick = 0.0, damage = 50.0}
	s._moon(0.01)
	_ok("Chains do nothing while both are equal", s.party[3].hp == s.party[3].max_hp)
	s.party[4].hp *= 0.5
	s.chain.tick = 0.0
	s._moon(0.01)
	_ok("Chains hurt both when they are far apart", s.party[3].hp < s.party[3].max_hp)
	var before: float = s.party[3].hp
	s.party[4].greed = {name = "Greed", left = 5.0, total = 5.0}
	s.heal(s.party[4], 300.0, "Flash Heal")
	_ok("Healing under Greed hurts the others", s.party[3].hp < before)
	before = s.party[3].hp
	s.absorb(s.party[4], 300.0, 9.0)
	_ok("Shields under Greed are fine", s.party[3].hp == before)
	s.pull = 2
	s._prepare()
	_ok("A new fight starts clean", s.chain.is_empty() and s.party[4].greed.is_empty() and s.dark == 0)
	s.start()
	for f in s.foes:
		f.alive = false
	s._check_end()
	await _wait(3)
	_ok("The last epic boss drops an epic relic", l.relics.any(func(r): return Loot.RELICS[r].get("epic", false)))
	_ok("Once beaten, it closes again", l.open.is_empty() and l.cleared.has("3"))
	# Buying a relic.
	l.seals = 130
	_ok("You can buy a relic", ("mirror" in l.relics or l.buy_relic("mirror", "disc")) and "mirror" in l.relics)
	_ok("But not an epic one, and not twice", not l.buy_relic("crown", "disc") and not l.buy_relic("mirror", "disc"))
	# The Wager.
	main._home()
	main.dungeon = 4
	l.seals = 14
	main._go()
	_ok("No bet without enough seals", main.sim == null and l.seals == 14)
	for how in ["take", "leave", "wipe"]:
		l.seals = 20
		main._go()
		s = main.sim
		_ok("A try costs the bet", l.seals == 20 - Loot.STAKE and s.rounds.size() == 5)
		for round in 2:
			s.start()
			for f in s.foes:
				f.alive = false
			s._check_end()
			await _wait(3)
			_ok("The pot is not yours yet", l.seals == 5 and s.phase == "won")
			if round == 0:
				await _key(KEY_SPACE)
				_ok("Space risks it", s.pull == 1 and s.phase == "ready")
		if how == "take":
			main._cash()
			main._cash()
			_ok("Taking the pot pays it once", l.seals == 5 + Loot.pot(s.rung, 2).seals)
			main._home()
			_ok("And not again on the way out", l.seals == 5 + Loot.pot(s.rung, 2).seals)
		elif how == "leave":
			main._home()
			_ok("Leaving between rounds takes the pot too", l.seals == 5 + Loot.pot(s.rung, 2).seals)
		else:
			main._next()
			s.start()
			s.me.alive = false
			s._check_end()
			await _wait(3)
			if main.journal.open:
				main.journal.close()
			_ok("A wipe loses the pot", s.phase == "lost" and l.seals == 5)
			await _key(KEY_SPACE)
			_ok("There is no second try", main.sim == null and l.seals == 5)
	l.open = {"3": true}
	l.save("user://test_seals.json")
	var again = Loot.new()
	_ok("Seals and open dungeons are saved", again.load_from("user://test_seals.json") and again.seals == 5 and again.open.has("3"))
	DirAccess.remove_absolute("user://test_seals.json")
	var seen := {}
	for i in 30:
		var g = Sim.new(1, "Normal", "disc", 4)
		g.draw(i)
		for r in g.rounds:
			seen[r] = true
		if g.rounds.any(func(r): return r[0] == 3) or range(5).any(func(k): return g.rounds.count(g.rounds[k]) > 1):
			_ok("Rounds are different, and no epic ones before you beat them", false)
	_ok("The Wager draws all bosses", seen.size() == 5)
	main._home()


## The Hourkeeper's past self and deaths that are taken back.
func _hours() -> void:
	var s := Sim.new(5, "Relaxed", "hourkeeper", 0, {})
	s.pull = 2
	s._prepare()
	s.start()
	var u = s.party[3]
	u.took = [[s.fight_time, 500.0]]
	u.hp = 100.0
	s.press("hrewind", u)
	_ok("A Rewind fills the hourglass, a deep one twice", s.own.sand > 800)
	var deep: float = u.hp
	s.press("repeat")
	u.hp = 100.0
	u.took = [[s.fight_time, 500.0]]
	s.gcd = 0.0
	s.press("hrewind", u)
	var once: float = u.hp
	for i in 40:
		s.healer.tick(s, 1.0 / 30)
	_ok("The past self heals along, one second later", u.hp > once + 150 and deep > 400)
	u.hp = 900.0
	s.press("anchor", u)
	_ok("Anchor saves a moment and costs no wait yet", s.own.anchor == u and s.charges.anchor == 1)
	u.hp = 300.0
	s.press("anchor", s.party[2])
	_ok("Pressed again it brings the saved friend back, wherever you point", u.hp > 890 and s.own.anchor == null and s.charges.anchor == 0)
	s.cds.anchor = 0.0
	s.charges.anchor = 1
	s.press("anchor", u)
	s._hurt(u, 9999.0, "a test")
	_ok("It saves from death by itself", u.alive and u.hp > 800)
	u.past = [700.0]
	s._die(u, "a test")
	s.gcd = 0.0
	s.press("back")
	_ok("Turn Back takes a death back", u.alive and u.hp >= 690)
	s._die(u, "a test")
	u.died = s.fight_time - 6
	s.cds.back = 0.0
	s.charges.back = 1
	s.gcd = 0.0
	s.press("back")
	_ok("But not an old one", not u.alive)


## The Alchemist never waits between two presses.
func _bottles() -> void:
	var s := Sim.new(5, "Relaxed", "alchemist", 0, {})
	s.pull = 2
	s._prepare()
	s.start()
	var u = s.party[3]
	u.hp = 100.0
	for id in ["dew", "dew", "ember", "ember", "draught"]:
		s.press(id, u)
	_ok("Five presses at once all count, and you choose the bottle", u.hp > 400 and s.own.belt.size() == 1 and s.own.belt[0].id == "glass")
	_ok("A bottle you don't have says what to mix", "Ember + Dew" in s.can_cast(s.spell("steam"), s.me) or "Dew + Ember" in s.can_cast(s.spell("steam"), s.me))
	for i in 7:
		s.press("moss")
	_ok("Ten ingredients, then the pouch is empty", s.own.pouch < 1 and s.own.belt.size() == 4)
	var fresh: float = s.own.belt[0].age
	s.healer.tick(s, 7.0)
	s.press("glass", u)
	_ok("A bottle that waited is stronger", fresh < 1 and u.shield > 340 * s.strength * 1.4)


## The first time something happens, the fight stops until the right key is pressed.
func _lessons() -> void:
	main.teach = true
	main.class_id = "hourkeeper"
	main._play("Relaxed")
	var s = main.sim
	s.start()
	s.party[3].hp = 500.0
	s.party[3].took = [[s.fight_time, 400.0]]
	await _wait(3)
	_ok("A lesson stops the fight", main.lesson.get("id", "") == "hrewind" and main.lesson.target == s.party[3])
	var t: float = s.fight_time
	await _wait(10)
	await _key(KEY_2)
	_ok("Time stands still, and other keys do nothing", s.fight_time == t and main.lesson.get("id", "") == "hrewind" and s.casting.is_empty())
	await _key(KEY_1)
	_ok("The right key finds the friend and goes on", main.lesson.is_empty() and s.party[3].hp > 750)
	await _wait(3)
	_ok("Each lesson comes once, and time goes on", s.fight_time > t and "hourkeeper:rewind" in main.loot.taught)
	s.party[2].hp = s.party[2].max_hp * 0.5
	s.party[2].took = []
	await _wait(100)
	_ok("An old wound is the next lesson", main.lesson.get("id", "") == "mend")
	await _key(KEY_SPACE)
	_ok("Space skips a lesson", main.lesson.is_empty() and not main.paused)
	# Every lesson has a key that exists, and says it in a few words.
	for id in main.Sim.HEALERS:
		for sp in main.Sim.HEALERS[id].SPELLS:
			if sp.get("since", 0) == 0 and sp.has("bottle") and main.Sim.HEALERS[id].recipe(sp.id).is_empty():
				_ok("%s has a recipe" % sp.name, false)
	main.teach = false
	main.class_id = "disc"
	main._home()
