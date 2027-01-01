extends SceneTree
## Plays with real key presses and mouse clicks and checks what happens:
## godot --headless --path healer -s res://check.gd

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
	await _key(KEY_4)
	_ok("Smite starts a cast", not s.casting.is_empty() and s.casting.spell.id == "smite")
	await _key(KEY_D)
	_ok("Walking stops the cast", s.casting.is_empty() and s.me.pos.x > s.me.home.x)
	await _key(KEY_D, false)
	s.party[2].hp = 500.0
	s.party[2].atonement = 10.0
	s.my_damage(s.foe, 100.0)
	_ok("Damage heals through Atonement", s.party[2].hp > 540)
	await _wait(80)
	var button := Vector2(main.sim_left() + 27 + 62 * 3, 665)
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
				main.sim.own.belt = ["draught", "steam"]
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
			s.own.belt = ["steam"]
		for kind in ["tank", "all"]:
			s.foe.cast = {name = "Blow", left = 2.0, total = 2.0, target = s.party[0] if kind == "tank" else null, damage = 10, kind = kind}
			var rows: Array = main.alerts()
			_ok("%s: warns of a hit on %s, with a key" % [id, kind], rows.any(func(x): return x.kind == kind and x.key != ""))
			_ok("%s: says whom to clean" % id, rows[0].kind == "magic" and "Wren" in rows[0].text and rows[0].key != "")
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
	print("All fine" if bad == 0 else "%d wrong" % bad)
	quit(bad)
